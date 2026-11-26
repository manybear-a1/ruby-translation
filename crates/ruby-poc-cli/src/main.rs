use anyhow::Result;
use clap::{Parser, ValueEnum};
use ruby_core::model::{
    AnnotatedDocument, CefrLevel, GlossSource, PipelineConfig, PolysemyStrategy, SpanKind,
    SpeedMode,
};
use ruby_core::pipeline::{PipelineStats, RubyPipeline};
use ruby_decision::LayaOnnxEngine;
use ruby_storage::Storage;
use ruby_translate::plamo::PlamoEngine;
use ruby_translate::PlamoTranslator;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Debug, Clone, Copy, ValueEnum)]
enum LevelArg {
    A2,
    B1,
    B2,
    C1,
}

impl From<LevelArg> for CefrLevel {
    fn from(v: LevelArg) -> Self {
        match v {
            LevelArg::A2 => CefrLevel::A2,
            LevelArg::B1 => CefrLevel::B1,
            LevelArg::B2 => CefrLevel::B2,
            LevelArg::C1 => CefrLevel::C1,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum PolysemyArg {
    Plamo,
    Wsd,
    Hybrid,
}

impl From<PolysemyArg> for PolysemyStrategy {
    fn from(v: PolysemyArg) -> Self {
        match v {
            PolysemyArg::Plamo => PolysemyStrategy::PlamoContext,
            PolysemyArg::Wsd => PolysemyStrategy::LayaWsd,
            PolysemyArg::Hybrid => PolysemyStrategy::Hybrid,
        }
    }
}

#[derive(Parser, Debug)]
#[command(name = "ruby-poc-cli", about = "Phase 0 Ruby Translation PoC & Benchmark")]
struct Args {
    #[arg(long)]
    input: Option<PathBuf>,

    #[arg(long, value_enum, default_value = "b1")]
    level: LevelArg,

    #[arg(long, default_value_t = 0.48)]
    word_threshold: f32,

    #[arg(long, default_value_t = 0.52)]
    sentence_threshold: f32,

    #[arg(long, default_value = "balanced")]
    speed_mode: String,

    #[arg(long, value_enum, default_value = "plamo")]
    polysemy_mode: PolysemyArg,

    #[arg(long, default_value = "models/laya-multilingual")]
    laya_model: PathBuf,

    #[arg(long, default_value = "models/plamo-3-translate/plamo-3-translate-0.8b.gguf")]
    plamo_model: PathBuf,

    #[arg(long, default_value = "assets/en_ja_base.sqlite")]
    dict: PathBuf,

    #[arg(long, default_value = "poc_output/sample.html")]
    html_out: PathBuf,

    #[arg(long, default_value_t = 4)]
    threads: usize,

    #[arg(long)]
    benchmark: bool,

    #[arg(long)]
    laya_parity: bool,
}

#[cfg(target_os = "windows")]
fn peak_rss_mb() -> f64 {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct ProcessMemoryCounters {
        cb: u32,
        PageFaultCount: u32,
        PeakWorkingSetSize: usize,
        WorkingSetSize: usize,
        QuotaPeakPagedPoolUsage: usize,
        QuotaPagedPoolUsage: usize,
        QuotaPeakNonPagedPoolUsage: usize,
        QuotaNonPagedPoolUsage: usize,
        PagefileUsage: usize,
        PeakPagefileUsage: usize,
    }
    extern "system" {
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut core::ffi::c_void,
            ppsmemCounters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }
    unsafe {
        let mut pmc: ProcessMemoryCounters = std::mem::zeroed();
        pmc.cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
        if K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut pmc,
            pmc.cb,
        ) != 0
        {
            pmc.PeakWorkingSetSize as f64 / (1024.0 * 1024.0)
        } else {
            0.0
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn peak_rss_mb() -> f64 {
    0.0
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn source_tag(src: GlossSource) -> &'static str {
    match src {
        GlossSource::Dictionary => "dict",
        GlossSource::IdiomDict => "idiom",
        GlossSource::LayaWsd => "wsd",
        GlossSource::PlamoContext => "plamo",
        GlossSource::PlamoSentence => "sent",
        GlossSource::Cache => "cache",
    }
}

fn render_html(sections: &[(&str, &AnnotatedDocument, &PipelineStats)], cfg: &PipelineConfig) -> String {
    let mut body = String::new();
    for (title, ann, stats) in sections {
        let _ = writeln!(
            body,
            "<section class=\"doc-section\"><h2>{}</h2><div class=\"meta\">sentences: {}, words: {}, candidates: {}, stage1: {:.1}ms, laya: {:.1}ms, stage3: {:.1}ms (dict: {}, wsd: {}, plamo_w: {}, plamo_s: {}, cache: {})</div>",
            html_escape(title),
            stats.total_sentences,
            stats.total_words,
            stats.candidate_count,
            stats.stage1_ms,
            stats.stage2_laya_ms,
            stats.stage3_ms,
            stats.dict_hits,
            stats.wsd_hits,
            stats.plamo_word_calls,
            stats.plamo_sentence_calls,
            stats.cache_hits
        );

        for para in &ann.document.paragraphs {
            body.push_str("<div class=\"para\">");
            for sent in &para.sentences {
                body.push_str("<span class=\"sent-wrap\">");
                for sp in &sent.spans {
                    if matches!(sp.kind, SpanKind::Word | SpanKind::Idiom) {
                        if let Some(gloss) = ann.word_glosses.get(&sp.id) {
                            let score = ann
                                .span_decisions
                                .get(&sp.id)
                                .map(|d| d.final_score)
                                .unwrap_or(0.0);
                            let active = score >= cfg.word_threshold;
                            let _ = write!(
                                body,
                                "<ruby class=\"ruby-tok {}\" data-score=\"{:.3}\" data-src=\"{}\" title=\"lemma={} CEFR={} score={:.2} src={}\"><rb>{}</rb><rt>{}</rt></ruby>",
                                if active { "on" } else { "off" },
                                score,
                                source_tag(gloss.source),
                                html_escape(&sp.lemma),
                                sp.cefr_level.as_str(),
                                score,
                                source_tag(gloss.source),
                                html_escape(&sp.surface),
                                html_escape(&gloss.text)
                            );
                        } else {
                            body.push_str(&html_escape(&sp.surface));
                        }
                    } else {
                        body.push_str(&html_escape(&sp.surface));
                    }
                }
                if let Some(sg) = ann.sentence_glosses.get(&sent.id) {
                    let s_score = ann
                        .sentence_decisions
                        .get(&sent.id)
                        .map(|d| d.p_sentence)
                        .unwrap_or(0.0);
                    let active = s_score >= cfg.sentence_threshold;
                    let _ = write!(
                        body,
                        "<span class=\"sentence-gloss {}\" data-score=\"{:.3}\">{}</span>",
                        if active { "on" } else { "off" },
                        s_score,
                        html_escape(&sg.text)
                    );
                }
                body.push_str("</span> ");
            }
            body.push_str("</div>");
        }
        body.push_str("</section>");
    }

    format!(
        r#"<!DOCTYPE html>
<html lang="ja">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>Ruby Translation Phase 0 PoC</title>
<style>
  body {{ font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "Hiragino Kaku Gothic ProN", sans-serif; max-width: 860px; margin: 24px auto; padding: 0 16px; background: #fafafa; color: #1f2937; line-height: 2.5; }}
  .controls {{ position: sticky; top: 0; background: #ffffffeb; backdrop-filter: blur(8px); padding: 12px 16px; border: 1px solid #e5e7eb; border-radius: 10px; display: flex; gap: 20px; flex-wrap: wrap; align-items: center; z-index: 10; line-height: 1.4; }}
  .doc-section {{ background: #fff; padding: 20px 24px; margin-top: 20px; border-radius: 12px; border: 1px solid #e5e7eb; }}
  .meta {{ font-size: 12px; color: #6b7280; margin-bottom: 14px; line-height: 1.5; }}
  .para {{ margin-bottom: 18px; font-size: 18px; }}
  ruby {{ ruby-align: center; margin: 0 1px; }}
  ruby rt {{ font-size: 0.58em; color: #2563eb; font-weight: 500; }}
  ruby[data-src="plamo"] rt {{ color: #7c3aed; }}
  ruby[data-src="wsd"] rt {{ color: #059669; }}
  ruby[data-src="idiom"] rt {{ color: #d97706; }}
  ruby.off rt {{ display: none; }}
  .sentence-gloss {{ display: block; font-size: 13px; line-height: 1.5; color: #4b5563; background: #f3f4f6; padding: 4px 10px; border-left: 3px solid #93c5fd; margin: 4px 0 10px 0; border-radius: 4px; }}
  .sentence-gloss.off {{ display: none; }}
</style>
</head>
<body>
<div class="controls">
  <label>Word Ruby Threshold: <strong id="wval">{:.2}</strong>
    <input id="wslider" type="range" min="0.15" max="0.95" step="0.05" value="{:.2}" />
  </label>
  <label>
    <input id="stoggle" type="checkbox" checked /> Show Sentence Interlinear Gloss
  </label>
  <span style="font-size:12px;color:#6b7280;">Colors: <span style="color:#2563eb">Dict</span> / <span style="color:#059669">Laya-WSD</span> / <span style="color:#7c3aed">PLaMo</span> / <span style="color:#d97706">Idiom</span></span>
</div>
{}
<script>
const wslider = document.getElementById('wslider');
const wval = document.getElementById('wval');
const stoggle = document.getElementById('stoggle');
function applyFilters() {{
  const th = parseFloat(wslider.value);
  wval.textContent = th.toFixed(2);
  document.querySelectorAll('ruby.ruby-tok').forEach(el => {{
    const sc = parseFloat(el.dataset.score || '0');
    el.classList.toggle('on', sc >= th);
    el.classList.toggle('off', sc < th);
  }});
  const showS = stoggle.checked;
  document.querySelectorAll('.sentence-gloss').forEach(el => {{
    const sc = parseFloat(el.dataset.score || '0');
    const on = showS && sc >= {:.2};
    el.classList.toggle('on', on);
    el.classList.toggle('off', !on);
  }});
}}
wslider.addEventListener('input', applyFilters);
stoggle.addEventListener('change', applyFilters);
</script>
</body>
</html>"#,
        cfg.word_threshold, cfg.word_threshold, body, cfg.sentence_threshold
    )
}

const NEWS_PASSAGE: &str = "Central banks around the world are grappling with persistent inflation as supply chain bottlenecks continue to disrupt global trade. Yesterday, the committee decided to table the controversial stimulus proposal until lawmakers reach a bipartisan consensus. Although consumer spending has remained surprisingly resilient, economists warn that prolonged monetary tightening could eventually stifle capital investment and erode household savings.";

const TECH_PASSAGE: &str = "Modern edge inference runtimes leverage quantized neural networks to execute complex classification tasks directly on mobile devices without cloud round-trips. By separating non-autoregressive decision heads from generative decoders, developers can circumvent latency spikes and conserve battery life. However, deploying large vocabulary embeddings on constrained hardware still requires careful memory budgeting and rigorous empirical benchmarking.";

const LITERARY_PASSAGE: &str = "Beneath the pale autumn twilight, the ephemeral beauty of the courtyard garden seemed almost tangible. She paused beside the weathered stone lantern, reluctant to shatter the serene stillness that enveloped the ancient estate. Even though years of exile had hardened her resolve, memories of bygone summers lingered like faint echoes in the cool evening breeze.";

const POLYSEMY_SUITE: &str = "The committee decided to table the motion until next month. Please bear with me while I check the server logs. Prosecutors decided to press charges against the former executive. Unfortunately, we ran out of time before addressing the underlying issue. They took his extraordinary generosity for granted. The bank of the river was eroded by torrential rain. He will present his findings at the annual conference tomorrow. That minor discrepancy does not matter in the long run.";

fn print_annotated_summary(title: &str, ann: &AnnotatedDocument, stats: &PipelineStats, cfg: &PipelineConfig) {
    println!("\n=== {title} ===");
    println!(
        "Stats: sents={} words={} cands={} | stage1={:.1}ms laya={:.1}ms stage3={:.1}ms | dict={} wsd={} plamo_w={} plamo_s={} cache={}",
        stats.total_sentences,
        stats.total_words,
        stats.candidate_count,
        stats.stage1_ms,
        stats.stage2_laya_ms,
        stats.stage3_ms,
        stats.dict_hits,
        stats.wsd_hits,
        stats.plamo_word_calls,
        stats.plamo_sentence_calls,
        stats.cache_hits
    );
    for para in &ann.document.paragraphs {
        for sent in &para.sentences {
            let mut rubies = Vec::new();
            for sp in &sent.spans {
                if ann.should_show_word_ruby(sp.id, cfg.word_threshold) {
                    let g = &ann.word_glosses[&sp.id];
                    let sc = ann.span_decisions[&sp.id].final_score;
                    rubies.push(format!("{}[{}|{:.2}|{}]", sp.surface, g.text, sc, source_tag(g.source)));
                }
            }
            println!("  S{}: {}", sent.id, sent.text);
            if !rubies.is_empty() {
                println!("    Rubies: {}", rubies.join(", "));
            }
            if let Some(sg) = ann.sentence_glosses.get(&sent.id) {
                let p_s = ann.sentence_decisions[&sent.id].p_sentence;
                println!("    SentGloss (p={:.2}): {}", p_s, sg.text);
            }
        }
    }
}

fn run_laya_parity_check(laya: &LayaOnnxEngine, laya_model_dir: &PathBuf) -> Result<()> {
    use ruby_decision::prompt::{encode_question, pack_batch, LayaQuestion};
    use tokenizers::Tokenizer;

    let sent1 = "The committee decided to table the motion until next month.";
    let sent2 = "The ephemeral beauty of cherry blossoms captivated the tourists.";

    let q_table = LayaQuestion::noul(
        "Does a CEFR B1 Japanese learner of English need a Japanese gloss for the word \"table\" in this sentence?",
    );
    let q_the = LayaQuestion::noul(
        "Does a CEFR B1 Japanese learner of English need a Japanese gloss for the word \"the\" in this sentence?",
    );
    let q_wsd = LayaQuestion::choice(
        "Which Japanese meaning fits the word \"table\" in this sentence?",
        &[("テーブル", ""), ("表", ""), ("棚上げにする", ""), ("食卓", "")],
    );
    let q_score = LayaQuestion::score(
        "Rate the English reading difficulty of this sentence for a Japanese intermediate learner.",
        &["elementary", "intermediate", "advanced", "expert"],
    );
    let q_eph = LayaQuestion::noul(
        "Does a CEFR B1 Japanese learner of English need a Japanese gloss for the word \"ephemeral\" in this sentence?",
    );

    let qs1 = [q_table, q_the, q_wsd, q_score];
    let r1 = laya.predict_batch(sent1, &qs1)?;
    let r2 = laya.predict_batch(sent2, &[q_eph.clone()])?;
    println!("=== Laya Parity Probes ===");
    println!("table noul: {:?}", r1[0]);
    println!("the noul: {:?}", r1[1]);
    println!("table WSD: {:?}", r1[2]);
    println!("sent score: {:?}", r1[3]);
    println!("ephemeral noul: {:?}", r2[0]);

    // Dump exact tensors for Python ORT parity verification
    let tok_path = if laya_model_dir.is_file() {
        laya_model_dir.parent().unwrap().join("tokenizer").join("tokenizer.json")
    } else {
        laya_model_dir.join("tokenizer").join("tokenizer.json")
    };
    let tok = Tokenizer::from_file(&tok_path).map_err(|e| anyhow::anyhow!("{e}"))?;
    let enc1: Vec<_> = qs1.iter().map(|q| encode_question(&tok, sent1, q)).collect::<Result<_>>()?;
    let batch1 = pack_batch(&enc1);
    let enc2 = vec![encode_question(&tok, sent2, &q_eph)?];
    let batch2 = pack_batch(&enc2);

    let parity_json = serde_json::json!({
        "probes": [
            {
                "name": "sent1_4q",
                "batch_size": batch1.batch_size,
                "seq_len": batch1.seq_len,
                "num_markers": batch1.num_markers,
                "input_ids": batch1.input_ids,
                "attention_mask": batch1.attention_mask,
                "marker_pos": batch1.marker_pos,
                "marker_mask": batch1.marker_mask,
                "qtype": batch1.qtype,
                "active_counts": batch1.active_counts,
                "rust_probs": r1.iter().map(|v| v.iter().map(|(_, p)| *p).collect::<Vec<_>>()).collect::<Vec<_>>(),
            },
            {
                "name": "sent2_eph",
                "batch_size": batch2.batch_size,
                "seq_len": batch2.seq_len,
                "num_markers": batch2.num_markers,
                "input_ids": batch2.input_ids,
                "attention_mask": batch2.attention_mask,
                "marker_pos": batch2.marker_pos,
                "marker_mask": batch2.marker_mask,
                "qtype": batch2.qtype,
                "active_counts": batch2.active_counts,
                "rust_probs": r2.iter().map(|v| v.iter().map(|(_, p)| *p).collect::<Vec<_>>()).collect::<Vec<_>>(),
            }
        ]
    });
    std::fs::create_dir_all("poc_output")?;
    std::fs::write("poc_output/parity_probes.json", serde_json::to_string_pretty(&parity_json)?)?;
    Ok(())
}

fn main() -> Result<()> {
    let args = Args::parse();

    let storage = if args.benchmark {
        std::fs::create_dir_all("poc_output")?;
        let bench_db = PathBuf::from("poc_output/bench_dict.sqlite");
        std::fs::copy(&args.dict, &bench_db)?;
        Storage::open(&bench_db)?
    } else {
        Storage::open(&args.dict)?
    };
    let t_load = Instant::now();
    let laya = LayaOnnxEngine::load(&args.laya_model, args.threads)?;
    let laya_load_ms = t_load.elapsed().as_secs_f64() * 1000.0;

    if args.laya_parity {
        run_laya_parity_check(&laya, &args.laya_model)?;
        if !args.benchmark && args.input.is_none() {
            return Ok(());
        }
    }

    let t_plamo = Instant::now();
    let plamo_engine = PlamoEngine::load(&args.plamo_model, args.threads)?;
    let plamo_load_ms = t_plamo.elapsed().as_secs_f64() * 1000.0;
    let translator = PlamoTranslator::new(plamo_engine);
    let rss_both = peak_rss_mb();

    println!(
        "Models loaded: laya={:.1}ms, plamo={:.1}ms, Peak RSS (simultaneous)={:.1} MB",
        laya_load_ms, plamo_load_ms, rss_both
    );

    let mut cfg = PipelineConfig {
        user_level: args.level.into(),
        word_threshold: args.word_threshold,
        sentence_threshold: args.sentence_threshold,
        polysemy_strategy: args.polysemy_mode.into(),
        speed_mode: SpeedMode::from_str_lossy(&args.speed_mode),
        ..Default::default()
    };

    if args.benchmark {
        // Use an isolated in-memory copy of dictionary+freq+idioms for clean uncached benchmark timing
        let pipe = RubyPipeline::new(&storage, &laya, &translator);

        let (ann_news, st_news) = pipe.run(NEWS_PASSAGE, &cfg)?;
        let (ann_tech, st_tech) = pipe.run(TECH_PASSAGE, &cfg)?;
        let (ann_lit, st_lit) = pipe.run(LITERARY_PASSAGE, &cfg)?;

        // Polysemy suite: compare WSD vs PLaMo side by side
        let mut cfg_wsd = cfg.clone();
        cfg_wsd.polysemy_strategy = PolysemyStrategy::LayaWsd;
        let (ann_poly_wsd, st_poly_wsd) = pipe.run(POLYSEMY_SUITE, &cfg_wsd)?;

        let mut cfg_plamo = cfg.clone();
        cfg_plamo.polysemy_strategy = PolysemyStrategy::PlamoContext;
        let (ann_poly_plamo, st_poly_plamo) = pipe.run(POLYSEMY_SUITE, &cfg_plamo)?;

        print_annotated_summary("Genre 1: News", &ann_news, &st_news, &cfg);
        print_annotated_summary("Genre 2: Tech", &ann_tech, &st_tech, &cfg);
        print_annotated_summary("Genre 3: Literary", &ann_lit, &st_lit, &cfg);
        print_annotated_summary("Polysemy/Idiom Suite (Laya-WSD)", &ann_poly_wsd, &st_poly_wsd, &cfg_wsd);
        print_annotated_summary("Polysemy/Idiom Suite (PLaMo-Context)", &ann_poly_plamo, &st_poly_plamo, &cfg_plamo);

        // Sequential unload test
        translator.engine().unload();
        let rss_final = peak_rss_mb();
        println!("\nPeak RSS overall: {:.1} MB", rss_final);

        if let Some(parent) = args.html_out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let html = render_html(
            &[
                ("News Passage", &ann_news, &st_news),
                ("Technical Passage", &ann_tech, &st_tech),
                ("Literary Passage", &ann_lit, &st_lit),
                ("Polysemy & Idiom Suite (PLaMo-Context)", &ann_poly_plamo, &st_poly_plamo),
                ("Polysemy & Idiom Suite (Laya-WSD)", &ann_poly_wsd, &st_poly_wsd),
            ],
            &cfg,
        );
        std::fs::write(&args.html_out, html)?;
        println!("Wrote HTML demo to {}", args.html_out.display());
    } else if let Some(input_path) = &args.input {
        let text = std::fs::read_to_string(input_path)?;
        let pipe = RubyPipeline::new(&storage, &laya, &translator);
        let (ann, stats) = pipe.run(&text, &cfg)?;
        print_annotated_summary("Input Document", &ann, &stats, &cfg);
        if let Some(parent) = args.html_out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let html = render_html(&[("Input Document", &ann, &stats)], &cfg);
        std::fs::write(&args.html_out, html)?;
        println!("Wrote HTML demo to {}", args.html_out.display());
    } else {
        cfg.polysemy_strategy = PolysemyStrategy::Hybrid;
        let pipe = RubyPipeline::new(&storage, &laya, &translator);
        let (ann, stats) = pipe.run(NEWS_PASSAGE, &cfg)?;
        print_annotated_summary("Sample News", &ann, &stats, &cfg);
    }

    Ok(())
}
