pub mod prompt;
pub mod scorer;

use crate::prompt::{encode_question, pack_batch, softmax, EncodedItem, LayaQuestion};
use crate::scorer::{
    build_polysemy_question, build_sentence_difficulty_question, build_word_ruby_question,
    build_wsd_question,
};
use anyhow::{Context, Result};
use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;
use ruby_core::model::CefrLevel;
use ruby_core::pipeline::{
    CandidateQuery, CandidateScore, DecisionEngine, SentenceBatchDecision,
};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tokenizers::Tokenizer;

const MICRO_BATCH_SIZE: usize = 16;

static ORT_ENV: OnceLock<ort::environment::Environment> = OnceLock::new();

fn find_onnx_model_file(dir: &Path) -> Result<PathBuf> {
    if dir.is_file() {
        return Ok(dir.to_path_buf());
    }
    for name in [
        "laya-multilingual-int4-blk32.onnx",
        "model.onnx",
        "laya-multilingual.onnx",
    ] {
        let candidate = dir.join(name);
        if candidate.exists() {
            return Ok(candidate);
        }
    }
    anyhow::bail!("No ONNX model file found in {}", dir.display())
}

fn find_ort_dylib() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("ORT_DYLIB_PATH") {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return Some(pb);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let local = dir.join("onnxruntime.dll");
            if local.exists() {
                return Some(local);
            }
        }
    }
    #[cfg(target_os = "android")]
    {
        return Some(PathBuf::from("libonnxruntime.so"));
    }
    #[cfg(not(target_os = "android"))]
    {
        #[cfg(target_os = "windows")]
        {
            if let Ok(appdata) = std::env::var("APPDATA") {
                let py_base = PathBuf::from(appdata).join("Python");
                if let Ok(entries) = std::fs::read_dir(&py_base) {
                    for entry in entries.flatten() {
                        let cand = entry
                            .path()
                            .join("site-packages")
                            .join("onnxruntime")
                            .join("capi")
                            .join("onnxruntime.dll");
                        if cand.exists() {
                            return Some(cand);
                        }
                    }
                }
            }
        }
        None
    }
}

fn get_or_init_env(explicit_dylib: Option<&Path>) -> Result<&'static ort::environment::Environment> {
    if let Some(env) = ORT_ENV.get() {
        return Ok(env);
    }
    let env = if let Some(p) = explicit_dylib.map(Path::to_path_buf).or_else(find_ort_dylib) {
        ort::init_from(&p)
            .map_err(|e| anyhow::anyhow!("ort::init_from({}) failed: {e}", p.display()))?
            .with_name("ruby-decision")
            .build()
            .map_err(|e| anyhow::anyhow!("ort env build failed: {e}"))?
    } else {
        ort::init()
            .with_name("ruby-decision")
            .build()
            .map_err(|e| anyhow::anyhow!("ort::init failed: {e}"))?
    };
    let _ = ORT_ENV.set(env);
    Ok(ORT_ENV.get().expect("ORT_ENV initialized"))
}

pub struct LayaOnnxEngine {
    session: Mutex<Session>,
    tokenizer: Tokenizer,
    temperatures: [f32; 3],
}

impl LayaOnnxEngine {
    pub fn load(model_dir: impl AsRef<Path>, threads: usize) -> Result<Self> {
        Self::load_with_dylib(model_dir, None, threads)
    }

    pub fn load_with_dylib(
        model_dir: impl AsRef<Path>,
        dylib_path: Option<&Path>,
        threads: usize,
    ) -> Result<Self> {
        let dir = model_dir.as_ref();
        let onnx_path = find_onnx_model_file(dir)?;
        let tok_path = if dir.is_file() {
            dir.parent()
                .unwrap_or_else(|| Path::new("."))
                .join("tokenizer")
                .join("tokenizer.json")
        } else {
            dir.join("tokenizer").join("tokenizer.json")
        };

        let tokenizer = Tokenizer::from_file(&tok_path)
            .map_err(|e| anyhow::anyhow!("Failed loading tokenizer {}: {e}", tok_path.display()))?;

        let env = get_or_init_env(dylib_path)?;
        let opt_path = onnx_path.with_extension("opt.onnx");
        if opt_path.exists() && std::fs::metadata(&opt_path).map(|m| m.len() > 1024).unwrap_or(false)
        {
            let try_cached = || -> anyhow::Result<Session> {
                let s = Session::builder(env)
                    .map_err(|e| anyhow::anyhow!("{e}"))?
                    .with_optimization_level(GraphOptimizationLevel::Disable)
                    .map_err(|e| anyhow::anyhow!("{e}"))?
                    .with_intra_threads(threads.max(1))
                    .map_err(|e| anyhow::anyhow!("{e}"))?
                    .with_inter_threads(1)
                    .map_err(|e| anyhow::anyhow!("{e}"))?
                    .commit_from_file(&opt_path)
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
                Ok(s)
            };
            if let Ok(sess) = try_cached() {
                return Ok(Self {
                    session: Mutex::new(sess),
                    tokenizer,
                    temperatures: [1.0, 1.0, 1.0],
                });
            }
            let _ = std::fs::remove_file(&opt_path);
        }

        let mut builder = Session::builder(env)
            .map_err(|e| anyhow::anyhow!("ort session builder failed: {e}"))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| anyhow::anyhow!("ort opt level failed: {e}"))?
            .with_intra_threads(threads.max(1))
            .map_err(|e| anyhow::anyhow!("ort intra threads failed: {e}"))?
            .with_inter_threads(1)
            .map_err(|e| anyhow::anyhow!("ort inter threads failed: {e}"))?;

        let can_write_cache = onnx_path
            .parent()
            .and_then(|p| {
                let probe = p.join(".ort_write_probe");
                std::fs::OpenOptions::new()
                    .create(true)
                    .write(true)
                    .truncate(true)
                    .open(&probe)
                    .ok()
                    .map(|_| {
                        let _ = std::fs::remove_file(&probe);
                    })
            })
            .is_some();
        if can_write_cache {
            if let Ok(b) = builder.with_optimized_model_path(&opt_path) {
                builder = b;
            } else {
                // Re-create clean builder if path setting failed
                builder = Session::builder(env)
                    .map_err(|e| anyhow::anyhow!("ort session builder failed: {e}"))?
                    .with_optimization_level(GraphOptimizationLevel::Level3)
                    .map_err(|e| anyhow::anyhow!("ort opt level failed: {e}"))?
                    .with_intra_threads(threads.max(1))
                    .map_err(|e| anyhow::anyhow!("ort intra threads failed: {e}"))?
                    .with_inter_threads(1)
                    .map_err(|e| anyhow::anyhow!("ort inter threads failed: {e}"))?;
            }
        }
        let session = builder
            .commit_from_file(&onnx_path)
            .map_err(|e| anyhow::anyhow!("Failed loading ONNX session {}: {e}", onnx_path.display()))?;

        Ok(Self {
            session: Mutex::new(session),
            tokenizer,
            temperatures: [1.0, 1.0, 1.0],
        })
    }

    pub fn predict_batch(
        &self,
        state: &str,
        questions: &[LayaQuestion],
    ) -> Result<Vec<Vec<(String, f32)>>> {
        if questions.is_empty() {
            return Ok(Vec::new());
        }
        let encoded: Vec<EncodedItem> = questions
            .iter()
            .map(|q| encode_question(&self.tokenizer, state, q))
            .collect::<Result<_>>()?;

        // Sort by sequence length to minimize padding wasted inside each micro-batch, then restore order.
        let mut order: Vec<usize> = (0..encoded.len()).collect();
        order.sort_by_key(|&i| encoded[i].input_ids.len());
        let sorted_items: Vec<EncodedItem> = order.iter().map(|&i| encoded[i].clone()).collect();

        let mut sorted_probs = Vec::with_capacity(sorted_items.len());
        for chunk in sorted_items.chunks(MICRO_BATCH_SIZE) {
            let packed = pack_batch(chunk);
            let bs = packed.batch_size;
            let seq = packed.seq_len;
            let nm = packed.num_markers;

            let t_ids = Tensor::from_array(([bs, seq], packed.input_ids))
                .map_err(|e| anyhow::anyhow!("ort input_ids tensor error: {e}"))?;
            let t_mask = Tensor::from_array(([bs, seq], packed.attention_mask))
                .map_err(|e| anyhow::anyhow!("ort attention_mask tensor error: {e}"))?;
            let t_mpos = Tensor::from_array(([bs, nm], packed.marker_pos))
                .map_err(|e| anyhow::anyhow!("ort marker_pos tensor error: {e}"))?;
            let t_mmask = Tensor::from_array(([bs, nm], packed.marker_mask))
                .map_err(|e| anyhow::anyhow!("ort marker_mask tensor error: {e}"))?;
            let t_qtype = Tensor::from_array(([bs], packed.qtype.clone()))
                .map_err(|e| anyhow::anyhow!("ort qtype tensor error: {e}"))?;

            let mut sess = self.session.lock().expect("ort session mutex poisoned");
            let outputs = sess
                .run(ort::inputs![
                    "input_ids" => t_ids,
                    "attention_mask" => t_mask,
                    "marker_pos" => t_mpos,
                    "marker_mask" => t_mmask,
                    "qtype" => t_qtype,
                ])
                .map_err(|e| anyhow::anyhow!("ort session run error: {e}"))?;

            let logits_val = outputs
                .get("logits")
                .or_else(|| outputs.get("option_logits"))
                .context("ONNX output missing logits/option_logits")?;
            let (_shape, raw_logits) = logits_val
                .try_extract_tensor::<f32>()
                .map_err(|e| anyhow::anyhow!("ort extract logits error: {e}"))?;

            for b in 0..bs {
                let k = packed.active_counts[b];
                let start = b * nm;
                let slice = &raw_logits[start..start + k];
                let qt = packed.qtype[b].clamp(0, 2) as usize;
                let probs = softmax(slice, self.temperatures[qt]);
                let paired = packed.labels_per_item[b]
                    .iter()
                    .cloned()
                    .zip(probs.into_iter())
                    .collect();
                sorted_probs.push(paired);
            }
        }

        let mut all_probs = vec![Vec::new(); encoded.len()];
        for (sorted_pos, &orig_idx) in order.iter().enumerate() {
            all_probs[orig_idx] = std::mem::take(&mut sorted_probs[sorted_pos]);
        }
        Ok(all_probs)
    }
}

impl DecisionEngine for LayaOnnxEngine {
    fn score_sentence(
        &self,
        sentence: &str,
        candidates: &[CandidateQuery],
        user_level: CefrLevel,
    ) -> Result<SentenceBatchDecision> {
        let mut questions = Vec::with_capacity(1 + candidates.len() * 2);
        questions.push(build_sentence_difficulty_question(user_level));

        let mut poly_map = Vec::with_capacity(candidates.len());
        for cand in candidates {
            let word_idx = questions.len();
            questions.push(build_word_ruby_question(cand, user_level));
            let poly_idx = if cand.is_polysemous {
                let idx = questions.len();
                questions.push(build_polysemy_question(cand));
                Some(idx)
            } else {
                None
            };
            poly_map.push((cand.span_id, word_idx, poly_idx));
        }

        let results = self.predict_batch(sentence, &questions)?;

        // Score rubric expectation + challenging/difficult mass -> calibrated p_sentence in [0.0, 1.0]
        let sent_probs = &results[0];
        let rubric_score: f32 = sent_probs
            .iter()
            .enumerate()
            .map(|(i, (_, p))| i as f32 * *p)
            .sum();
        let p_challenging: f32 = sent_probs.iter().skip(2).map(|(_, p)| *p).sum();
        let rubric_norm = ((rubric_score - 0.5) / 2.2).clamp(0.0, 1.0);
        let p_sentence = (0.55 * rubric_norm + 0.45 * p_challenging).clamp(0.0, 1.0);

        let mut candidate_scores = Vec::with_capacity(candidates.len());
        for (span_id, w_idx, p_idx) in poly_map {
            let p_ruby = results[w_idx]
                .iter()
                .find(|(lbl, _)| lbl == "true")
                .map(|(_, p)| *p)
                .unwrap_or(0.5);
            let p_non_basic_sense = match p_idx {
                Some(idx) => results[idx]
                    .iter()
                    .find(|(lbl, _)| lbl == "true")
                    .map(|(_, p)| *p)
                    .unwrap_or(0.0),
                None => 0.0,
            };
            candidate_scores.push(CandidateScore {
                span_id,
                p_ruby,
                p_non_basic_sense,
            });
        }

        Ok(SentenceBatchDecision {
            p_sentence,
            rubric_score,
            candidate_scores,
        })
    }

    fn disambiguate_sense(
        &self,
        sentence: &str,
        surface: &str,
        glosses: &[String],
    ) -> Result<Option<String>> {
        if glosses.is_empty() {
            return Ok(None);
        }
        if glosses.len() == 1 {
            return Ok(Some(glosses[0].clone()));
        }
        let q = build_wsd_question(surface, glosses);
        let res = self.predict_batch(sentence, &[q])?;
        let best = res[0]
            .iter()
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(lbl, _)| lbl.clone());
        Ok(best)
    }
}
