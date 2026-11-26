use crate::lang::{plugin_for_lang, LanguagePlugin};
use crate::model::{
    AnnotatedDocument, CefrLevel, Document, GlossSource, Paragraph, PipelineConfig,
    PolysemyStrategy, RubyGloss, Sentence, SentenceDecision, SpanDecision, SpanKind, SpeedMode,
    StreamEvent, TokenSpan,
};
use anyhow::Result;
use ruby_storage::cache::compute_context_hash;
use ruby_storage::dict::DictEntry;
use ruby_storage::Storage;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct CandidateQuery {
    pub span_id: usize,
    pub surface: String,
    pub lemma: String,
    pub is_idiom: bool,
    pub is_polysemous: bool,
}

#[derive(Debug, Clone)]
pub struct CandidateScore {
    pub span_id: usize,
    pub p_ruby: f32,
    pub p_non_basic_sense: f32,
}

#[derive(Debug, Clone)]
pub struct SentenceBatchDecision {
    pub p_sentence: f32,
    pub rubric_score: f32,
    pub candidate_scores: Vec<CandidateScore>,
}

pub trait DecisionEngine: Send + Sync {
    fn score_sentence(
        &self,
        sentence: &str,
        candidates: &[CandidateQuery],
        user_level: CefrLevel,
    ) -> Result<SentenceBatchDecision>;

    fn disambiguate_sense(
        &self,
        sentence: &str,
        surface: &str,
        glosses: &[String],
    ) -> Result<Option<String>>;
}

pub trait Translator: Send + Sync {
    fn translate_sentence(
        &self,
        sentence: &str,
        context: Option<&str>,
        source_lang: &str,
        target_lang: &str,
    ) -> Result<String>;

    fn translate_word_in_context(
        &self,
        word_or_phrase: &str,
        sentence: &str,
        source_lang: &str,
        target_lang: &str,
    ) -> Result<String>;

    /// Batch/prefix-KV-reused translation for multiple words inside the same sentence.
    fn translate_words_in_sentence_streaming(
        &self,
        words: &[&str],
        sentence: &str,
        source_lang: &str,
        target_lang: &str,
        on_word: &mut dyn FnMut(usize, String),
    ) -> Result<()> {
        for (idx, word) in words.iter().enumerate() {
            let tr = self.translate_word_in_context(word, sentence, source_lang, target_lang)?;
            on_word(idx, tr);
        }
        Ok(())
    }
}

pub fn is_core_polysemous(lemma: &str) -> bool {
    const CORE_POLYSEMES: &[&str] = &[
        "address", "apply", "arm", "article", "back", "balance", "bank", "bar", "base", "bat",
        "bay", "bear", "beat", "bill", "bind", "block", "board", "bond", "book", "bow", "box",
        "branch", "break", "bridge", "brush", "bug", "cabinet", "call", "capital", "case", "cast",
        "catch", "cell", "chair", "change", "channel", "character", "charge", "check", "chip",
        "claim", "class", "clear", "clip", "close", "club", "coach", "code", "cold", "column",
        "commit", "compact", "compound", "conduct", "console", "content", "contract", "cool",
        "count", "course", "court", "cover", "crane", "credit", "cross", "crown", "current", "cut",
        "date", "deal", "deck", "degree", "deliver", "deposit", "desert", "digest", "direct",
        "discharge", "discount", "dispatch", "draft", "draw", "drive", "drop", "due", "engage",
        "enter", "even", "execute", "exercise", "express", "extract", "face", "factor", "fair",
        "fall", "fan", "fast", "field", "figure", "file", "film", "filter", "fine", "fire", "firm",
        "fit", "fix", "flag", "flat", "fleet", "float", "floor", "flow", "flush", "fly", "fold",
        "foot", "force", "fork", "form", "forward", "foul", "frame", "free", "fresh", "function",
        "fund", "fuse", "game", "gauge", "gear", "general", "generosity", "grant", "grapple",
        "grave", "ground", "guard", "handle", "harbor", "hard", "hatch", "head", "hold", "host",
        "house", "import", "index", "initial", "input", "instance", "instrument", "interest",
        "issue", "jam", "joint", "judge", "jump", "key", "kind", "knot", "land", "lap", "last",
        "launch", "lay", "lead", "leaf", "lean", "leave", "left", "level", "leverage", "license",
        "lie", "lift", "light", "line", "link", "list", "live", "load", "loan", "lock", "lodge",
        "log", "long", "loose", "lot", "low", "major", "make", "margin", "mark", "market",
        "marshal", "mass", "master", "match", "material", "matter", "mean", "measure", "medium",
        "meet", "member", "memory", "mercury", "meter", "might", "mind", "mine", "minor", "mint",
        "minute", "miss", "model", "mold", "monitor", "mood", "motion", "mount", "move", "nail",
        "name", "native", "natural", "neck", "net", "neutral", "note", "notice", "novel",
        "number", "nurse", "object", "observe", "odd", "offer", "office", "open", "operate",
        "option", "order", "organ", "origin", "outline", "output", "pack", "pad", "page", "pair",
        "palm", "panel", "paper", "park", "part", "party", "pass", "passage", "paste", "patch",
        "patient", "pattern", "pay", "peak", "peer", "pen", "perform", "period", "permit", "phase",
        "pick", "piece", "pile", "pilot", "pin", "pipe", "pitch", "place", "plain", "plan",
        "plane", "plant", "plate", "platform", "play", "plea", "plot", "plug", "pocket", "point",
        "pole", "policy", "polish", "pool", "pop", "port", "position", "positive", "post", "pot",
        "pound", "power", "practice", "present", "press", "price", "prime", "principal", "print",
        "private", "prize", "process", "produce", "profile", "program", "project", "promise",
        "promote", "prompt", "proof", "proper", "property", "prospect", "protocol", "provision",
        "proxy", "public", "pull", "pulse", "pump", "punch", "pupil", "pure", "push", "put",
        "quarter", "race", "rack", "radical", "raise", "range", "rank", "rate", "raw", "reach",
        "read", "real", "rear", "reason", "recall", "receipt", "record", "recover", "reduce",
        "reference", "reflect", "reform", "regard", "register", "regular", "release", "relief",
        "remain", "remark", "remit", "render", "rent", "repair", "repeat", "report", "reserve",
        "reset", "resign", "resilient", "resolution", "resolve", "resort", "resource", "respect",
        "rest", "restore", "resume", "retail", "retire", "return", "reverse", "review", "rich",
        "ride", "right", "ring", "rise", "rock", "roll", "root", "rough", "round", "route", "row",
        "rule", "run", "rush", "safe", "sail", "sample", "sanction", "save", "saw", "scale",
        "scene", "scheme", "school", "scope", "score", "scratch", "screen", "seal", "season",
        "seat", "second", "secret", "section", "secure", "security", "seed", "seek", "sense",
        "sentence", "separate", "serial", "series", "serve", "server", "service", "session", "set",
        "settle", "shade", "shaft", "shake", "shape", "share", "sharp", "shed", "sheet", "shell",
        "shift", "ship", "shock", "shoot", "shop", "short", "shot", "shoulder", "show", "side",
        "sign", "signal", "simple", "single", "sink", "site", "size", "sketch", "skin", "skip",
        "slip", "slot", "slow", "smart", "snap", "soft", "soil", "solid", "solution", "sort",
        "sound", "source", "space", "span", "spare", "spark", "speak", "special", "spell",
        "spend", "spike", "spin", "spirit", "split", "spot", "spread", "spring", "square",
        "stable", "stack", "staff", "stage", "stake", "stamp", "stand", "standard", "star",
        "start", "state", "station", "status", "stay", "steady", "steam", "steel", "stem", "step",
        "stick", "stiff", "stifle", "still", "stock", "stone", "stop", "store", "storm", "story",
        "strain", "strap", "stream", "stress", "stretch", "strict", "strike", "string", "strip",
        "stroke", "strong", "structure", "stuck", "study", "stuff", "style", "subject", "submit",
        "subordinate", "substance", "substitute", "succeed", "suffer", "suit", "sum", "summary",
        "super", "supply", "support", "surface", "surge", "survey", "suspend", "sustain", "swap",
        "sweep", "swell", "swing", "switch", "symbol", "system", "table", "tackle", "tag", "tail",
        "take", "tap", "tape", "target", "task", "taste", "tax", "tear", "tender", "term",
        "terminal", "test", "text", "thick", "thin", "thread", "tie", "tight", "tip", "title",
        "token", "tone", "top", "touch", "tough", "tour", "trace", "track", "trade", "trail",
        "train", "transfer", "transport", "trap", "treat", "trial", "trick", "trigger", "trim",
        "trip", "trouble", "trust", "try", "tube", "tuck", "turn", "twist", "type", "underlying",
        "unit", "update", "upper", "upset", "use", "utility", "valid", "value", "variable",
        "vault", "venture", "version", "vessel", "view", "volume", "vote", "wage", "wait", "wake",
        "walk", "wall", "want", "ward", "warm", "warrant", "wash", "waste", "watch", "wave",
        "way", "wear", "weather", "web", "weight", "well", "whip", "whole", "wide", "wild", "will",
        "wind", "wing", "wire", "withdraw", "witness", "wood", "word", "work", "wrap", "yield",
        "zone",
    ];
    let lower = lemma.to_ascii_lowercase();
    CORE_POLYSEMES.binary_search(&lower.as_str()).is_ok()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PipelineStats {
    pub total_sentences: usize,
    pub total_words: usize,
    pub candidate_count: usize,
    pub laya_word_queries: usize,
    pub stage1_ms: f64,
    pub stage2_laya_ms: f64,
    pub stage3_ms: f64,
    pub dict_hits: usize,
    pub wsd_hits: usize,
    pub plamo_word_calls: usize,
    pub plamo_sentence_calls: usize,
    pub cache_hits: usize,
}

pub struct RubyPipeline<'a> {
    storage: &'a Storage,
    decision: &'a dyn DecisionEngine,
    translator: &'a dyn Translator,
}

impl<'a> RubyPipeline<'a> {
    pub fn new(
        storage: &'a Storage,
        decision: &'a dyn DecisionEngine,
        translator: &'a dyn Translator,
    ) -> Self {
        Self {
            storage,
            decision,
            translator,
        }
    }

    fn lookup_dict_with_fallback(
        &self,
        plugin: &dyn LanguagePlugin,
        surface: &str,
        lemma: &str,
    ) -> Result<(String, Option<DictEntry>)> {
        let lower = surface.to_ascii_lowercase();
        if let Some(entry) = self.storage.lookup_word(&lower)? {
            return Ok((lower, Some(entry)));
        }
        if let Some(entry) = self.storage.lookup_word(lemma)? {
            return Ok((lemma.to_string(), Some(entry)));
        }
        if let Some(stem) = lower.strip_suffix("ing") {
            let with_e = format!("{stem}e");
            if let Some(entry) = self.storage.lookup_word(&with_e)? {
                return Ok((with_e, Some(entry)));
            }
        }
        if let Some(stem) = lower.strip_suffix("ed") {
            let with_e = format!("{stem}e");
            if let Some(entry) = self.storage.lookup_word(&with_e)? {
                return Ok((with_e, Some(entry)));
            }
        }
        if let Some(stem) = lower.strip_suffix('s') {
            if let Some(entry) = self.storage.lookup_word(stem)? {
                return Ok((stem.to_string(), Some(entry)));
            }
        }
        Ok((plugin.lemmatize(surface), None))
    }

    /// Stage 1: Segmentation, idiom merging, known-word & stopword filtering, dictionary/CEFR lookup.
    pub fn analyze_stage1(&self, text: &str, cfg: &PipelineConfig) -> Result<Document> {
        let plugin = plugin_for_lang(&cfg.source_lang);
        let idioms = self.storage.load_idiom_index()?;
        let known = self.storage.list_known(&cfg.source_lang)?;

        let para_ranges = plugin.split_paragraphs(text);
        let mut paragraphs = Vec::with_capacity(para_ranges.len());
        let mut next_sent_id = 0usize;
        let mut next_span_id = 0usize;

        for (p_idx, (p_start, p_end)) in para_ranges.into_iter().enumerate() {
            let p_text = &text[p_start..p_end];
            let sent_ranges = plugin.split_sentences(p_text);
            let mut sentences = Vec::with_capacity(sent_ranges.len());

            for (s_rel_start, s_rel_end) in sent_ranges {
                let s_start = p_start + s_rel_start;
                let s_end = p_start + s_rel_end;
                let s_text = &text[s_start..s_end];
                let raw_tokens = plugin.tokenize_with_idioms(s_text, &idioms);

                let mut spans = Vec::with_capacity(raw_tokens.len());
                for rt in raw_tokens {
                    let span_id = next_span_id;
                    next_span_id += 1;

                    let (resolved_lemma, dict_entry, cefr_level, is_stopword, is_known, is_candidate) =
                        match rt.kind {
                            SpanKind::Other => (
                                String::new(),
                                None,
                                CefrLevel::A1,
                                true,
                                false,
                                false,
                            ),
                            SpanKind::Idiom => {
                                let cefr = rt
                                    .idiom_entry
                                    .as_ref()
                                    .map(|e| CefrLevel::from_str_lossy(&e.cefr_level))
                                    .unwrap_or(CefrLevel::B2);
                                let is_kn = known.contains(&rt.lemma);
                                (rt.lemma.clone(), None, cefr, false, is_kn, !is_kn)
                            }
                            SpanKind::Word => {
                                let (lemma, entry) =
                                    self.lookup_dict_with_fallback(&*plugin, &rt.surface, &rt.lemma)?;
                                let is_sw = plugin.is_stopword(&lemma)
                                    || plugin.is_stopword(&rt.surface.to_ascii_lowercase());
                                let is_kn = known.contains(&lemma);
                                let freq = self
                                    .storage
                                    .lookup_freq(&lemma)?
                                    .or_else(|| {
                                        self.storage
                                            .lookup_freq(&rt.surface.to_ascii_lowercase())
                                            .ok()
                                            .flatten()
                                    });
                                let cefr = freq
                                    .as_ref()
                                    .map(|f| CefrLevel::from_str_lossy(&f.cefr_level))
                                    .unwrap_or(if entry.is_some() {
                                        CefrLevel::B2
                                    } else {
                                        CefrLevel::C2
                                    });
                                let is_poly = entry
                                    .as_ref()
                                    .map(|e| is_core_polysemous(&lemma) || e.sense_count >= 5)
                                    .unwrap_or(false);
                                let skip_easy = cefr < cfg.user_level && !is_poly;
                                let single_char = rt.surface.len() <= 1;
                                let candidate =
                                    !is_kn && !is_sw && !single_char && !skip_easy;
                                (lemma, entry, cefr, is_sw, is_kn, candidate)
                            }
                        };

                    let base_freq_diff = cefr_level.difficulty_prior(cfg.user_level);
                    let freq_difficulty = if rt.kind == SpanKind::Idiom {
                        base_freq_diff.max(0.68)
                    } else {
                        base_freq_diff
                    };
                    spans.push(TokenSpan {
                        id: span_id,
                        start: s_start + rt.start,
                        end: s_start + rt.end,
                        surface: rt.surface,
                        lemma: resolved_lemma,
                        kind: rt.kind,
                        dict_entry,
                        idiom_entry: rt.idiom_entry,
                        cefr_level,
                        freq_difficulty,
                        is_stopword,
                        is_known,
                        is_candidate,
                    });
                }

                sentences.push(Sentence {
                    id: next_sent_id,
                    start: s_start,
                    end: s_end,
                    text: s_text.to_string(),
                    spans,
                });
                next_sent_id += 1;
            }

            paragraphs.push(Paragraph {
                id: p_idx,
                start: p_start,
                end: p_end,
                text: p_text.to_string(),
                sentences,
            });
        }

        Ok(Document {
            source_lang: cfg.source_lang.clone(),
            target_lang: cfg.target_lang.clone(),
            raw_text: text.to_string(),
            paragraphs,
        })
    }

    fn should_query_laya_word(
        sp: &TokenSpan,
        user_level: CefrLevel,
        speed_mode: SpeedMode,
    ) -> (bool, bool) {
        if sp.kind == SpanKind::Idiom {
            return (false, false);
        }
        let is_core = is_core_polysemous(&sp.lemma);
        let high_sense_poly = sp
            .dict_entry
            .as_ref()
            .map(|e| e.sense_count >= 5)
            .unwrap_or(false);
        let is_poly = is_core || high_sense_poly;

        match speed_mode {
            SpeedMode::Fast => {
                // Mobile-fast: only query Laya word heads for genuine core polysemes at/around learner level.
                if is_core && sp.cefr_level <= user_level {
                    (true, true)
                } else {
                    (false, false)
                }
            }
            SpeedMode::Balanced => {
                if sp.cefr_level >= CefrLevel::C1 && !is_poly && user_level <= CefrLevel::B2 {
                    return (false, false);
                }
                let is_borderline = sp.cefr_level == user_level;
                let needs_poly_check = is_poly && sp.cefr_level <= user_level;
                (is_borderline || needs_poly_check, needs_poly_check)
            }
            SpeedMode::Accurate => {
                if sp.cefr_level >= CefrLevel::C1 && !is_poly && user_level <= CefrLevel::B2 {
                    return (false, false);
                }
                let rank_diff = sp.cefr_level.rank_index() - user_level.rank_index();
                let is_borderline = rank_diff == 0 || rank_diff == 1;
                let needs_poly_check = sp.cefr_level <= user_level && is_poly;
                (is_borderline || is_poly, needs_poly_check)
            }
        }
    }

    pub fn compute_sentence_difficulty(
        sent: &Sentence,
        span_decisions: &HashMap<usize, SpanDecision>,
        laya_p_sentence: f32,
        user_level: CefrLevel,
    ) -> f32 {
        let mut word_count = 0usize;
        let mut hard_span_count = 0usize;
        for sp in &sent.spans {
            if matches!(sp.kind, SpanKind::Word | SpanKind::Idiom) {
                word_count += 1;
                let is_hard = !sp.is_known
                    && (sp.kind == SpanKind::Idiom
                        || span_decisions
                            .get(&sp.id)
                            .map(|d| d.final_score >= 0.50)
                            .unwrap_or(false));
                if is_hard {
                    hard_span_count += 1;
                }
            }
        }

        if word_count <= 4 && hard_span_count == 0 {
            return (0.25 * laya_p_sentence).min(0.12);
        }

        let len_score = ((word_count as f32 - 8.0) / 18.0).clamp(0.0, 1.0);

        let punct_markers = sent
            .text
            .chars()
            .filter(|c| matches!(c, ',' | ';' | ':' | '—' | '–'))
            .count();
        const CLAUSE_WORDS: &[&str] = &[
            "although",
            "though",
            "whereas",
            "while",
            "unless",
            "despite",
            "because",
            "however",
            "nevertheless",
            "moreover",
            "furthermore",
            "until",
            "whether",
            "which",
            "whose",
            "whom",
            "therefore",
        ];
        let conj_markers = sent
            .spans
            .iter()
            .filter(|sp| {
                sp.kind == SpanKind::Word
                    && CLAUSE_WORDS.contains(&sp.surface.to_ascii_lowercase().as_str())
            })
            .count();
        let clause_score = ((punct_markers + conj_markers) as f32 * 0.25).min(1.0);

        let hard_ratio = hard_span_count as f32 / word_count.max(1) as f32;
        let lex_score = ((hard_span_count as f32 / 5.0).min(1.0) * 0.70
            + (hard_ratio * 2.5).min(1.0) * 0.30)
            .clamp(0.0, 1.0);

        let level_bias = match user_level {
            CefrLevel::A1 => 0.18,
            CefrLevel::A2 => 0.12,
            CefrLevel::B1 => 0.0,
            CefrLevel::B2 => -0.10,
            CefrLevel::C1 => -0.18,
            CefrLevel::C2 => -0.25,
        };

        (0.40 * laya_p_sentence
            + 0.30 * lex_score
            + 0.18 * len_score
            + 0.12 * clause_score
            + level_bias)
            .clamp(0.0, 1.0)
    }

    fn try_instant_word_gloss(
        &self,
        sp: &TokenSpan,
        dec: &SpanDecision,
        sent_text: &str,
        sent_ctx_hash: &str,
        cfg: &PipelineConfig,
        stats: &mut PipelineStats,
    ) -> Result<Option<RubyGloss>> {
        if let Some(idiom) = &sp.idiom_entry {
            if !idiom.is_polysemous || cfg.polysemy_strategy == PolysemyStrategy::LayaWsd {
                let gloss_text = if idiom.is_polysemous && idiom.glosses.len() > 1 {
                    stats.wsd_hits += 1;
                    self.decision
                        .disambiguate_sense(sent_text, &sp.surface, &idiom.glosses)?
                        .unwrap_or_else(|| idiom.primary_gloss.clone())
                } else {
                    stats.dict_hits += 1;
                    idiom.primary_gloss.clone()
                };
                return Ok(Some(RubyGloss {
                    text: gloss_text,
                    full_text: None,
                    source: if idiom.is_polysemous {
                        GlossSource::LayaWsd
                    } else {
                        GlossSource::IdiomDict
                    },
                }));
            }
        }

        if let Some(entry) = &sp.dict_entry {
            let is_core = is_core_polysemous(&sp.lemma);
            let is_true_poly = is_core || entry.sense_count >= 5;
            let needs_plamo_wsd = is_true_poly
                && entry.glosses.len() > 1
                && (dec.p_non_basic_sense >= 0.45
                    || (cfg.speed_mode == SpeedMode::Fast && is_core && dec.final_score >= 0.45));
            let treat_as_basic = !needs_plamo_wsd;
            if treat_as_basic {
                stats.dict_hits += 1;
                return Ok(Some(RubyGloss {
                    text: entry.primary_gloss.clone(),
                    full_text: Some(entry.glosses.join(" / ")),
                    source: GlossSource::Dictionary,
                }));
            }

            match cfg.polysemy_strategy {
                PolysemyStrategy::LayaWsd => {
                    stats.wsd_hits += 1;
                    let picked = self
                        .decision
                        .disambiguate_sense(sent_text, &sp.surface, &entry.glosses)?
                        .unwrap_or_else(|| entry.primary_gloss.clone());
                    return Ok(Some(RubyGloss {
                        text: picked,
                        full_text: Some(entry.glosses.join(" / ")),
                        source: GlossSource::LayaWsd,
                    }));
                }
                PolysemyStrategy::Hybrid if dec.p_non_basic_sense < 0.70 => {
                    stats.wsd_hits += 1;
                    let picked = self
                        .decision
                        .disambiguate_sense(sent_text, &sp.surface, &entry.glosses)?
                        .unwrap_or_else(|| entry.primary_gloss.clone());
                    return Ok(Some(RubyGloss {
                        text: picked,
                        full_text: Some(entry.glosses.join(" / ")),
                        source: GlossSource::LayaWsd,
                    }));
                }
                _ => {}
            }
        }

        if let Some(cached) = self.storage.get_cached(
            &cfg.source_lang,
            &cfg.target_lang,
            &sp.surface,
            sent_ctx_hash,
            "word",
        )? {
            stats.cache_hits += 1;
            return Ok(Some(RubyGloss {
                text: cached.translated_text,
                full_text: sp.dict_entry.as_ref().map(|e| e.glosses.join(" / ")),
                source: GlossSource::Cache,
            }));
        }

        Ok(None)
    }

    pub fn translate_span_on_demand(
        &self,
        surface: &str,
        lemma: &str,
        sentence: &str,
        cfg: &PipelineConfig,
        force_plamo: bool,
    ) -> Result<RubyGloss> {
        let sent_ctx_hash = compute_context_hash(sentence);
        let dict_entry = self.storage.lookup_word(lemma)?;
        let full_text = dict_entry.as_ref().map(|e| e.glosses.join(" / "));

        if !force_plamo {
            if let Some(entry) = &dict_entry {
                if !entry.is_polysemous || entry.glosses.len() <= 1 {
                    return Ok(RubyGloss {
                        text: entry.primary_gloss.clone(),
                        full_text,
                        source: GlossSource::Dictionary,
                    });
                }
            }
            if let Some(cached) = self.storage.get_cached(
                &cfg.source_lang,
                &cfg.target_lang,
                surface,
                &sent_ctx_hash,
                "word",
            )? {
                return Ok(RubyGloss {
                    text: cached.translated_text,
                    full_text,
                    source: GlossSource::Cache,
                });
            }
        }

        let tr = self.translator.translate_word_in_context(
            surface,
            sentence,
            &cfg.source_lang,
            &cfg.target_lang,
        )?;
        let _ = self.storage.put_cached(
            &cfg.source_lang,
            &cfg.target_lang,
            surface,
            &sent_ctx_hash,
            "word",
            &tr,
            "plamo",
        );
        Ok(RubyGloss {
            text: tr,
            full_text,
            source: GlossSource::PlamoContext,
        })
    }

    pub fn translate_sentence_on_demand(
        &self,
        sentence: &str,
        context: Option<&str>,
        cfg: &PipelineConfig,
    ) -> Result<RubyGloss> {
        let ctx_key = context.unwrap_or("");
        let ctx_hash = compute_context_hash(ctx_key);
        if let Some(cached) = self.storage.get_cached(
            &cfg.source_lang,
            &cfg.target_lang,
            sentence,
            &ctx_hash,
            "sentence",
        )? {
            return Ok(RubyGloss {
                text: cached.translated_text,
                full_text: None,
                source: GlossSource::Cache,
            });
        }

        let tr = self.translator.translate_sentence(
            sentence,
            context,
            &cfg.source_lang,
            &cfg.target_lang,
        )?;
        let _ = self.storage.put_cached(
            &cfg.source_lang,
            &cfg.target_lang,
            sentence,
            &ctx_hash,
            "sentence",
            &tr,
            "plamo",
        );
        Ok(RubyGloss {
            text: tr,
            full_text: None,
            source: GlossSource::PlamoSentence,
        })
    }

    /// Viewport-first streaming pipeline with cancellation support.
    pub fn run_streaming<F>(
        &self,
        text: &str,
        cfg: &PipelineConfig,
        start_paragraph: usize,
        cancel: &AtomicBool,
        mut on_event: F,
    ) -> Result<(AnnotatedDocument, PipelineStats)>
    where
        F: FnMut(StreamEvent),
    {
        let mut stats = PipelineStats::default();
        let t1 = Instant::now();
        let doc = self.analyze_stage1(text, cfg)?;
        stats.stage1_ms = t1.elapsed().as_secs_f64() * 1000.0;

        on_event(StreamEvent::DocumentInitialized {
            document: doc.clone(),
        });

        let mut span_decisions = HashMap::new();
        let mut sentence_decisions = HashMap::new();
        let mut word_glosses = HashMap::new();
        let mut sentence_glosses = HashMap::new();

        let n_para = doc.paragraphs.len();
        let start_p = start_paragraph.min(n_para);
        let mut order: Vec<usize> = (start_p..n_para).collect();
        order.extend((0..start_p).rev());

        let precompute_floor = cfg.word_threshold.min(0.40);

        // Instant first-paint (<50ms): emit deterministic 0ms Dictionary / IdiomDict / Cache rubies before Laya runs
        if cfg.polysemy_strategy == PolysemyStrategy::PlamoContext {
            let mut instant_decs = Vec::new();
            let mut instant_pairs = Vec::new();
            for &p_idx in &order {
                let para = &doc.paragraphs[p_idx];
                for sent in &para.sentences {
                    let sent_ctx_hash = compute_context_hash(&sent.text);
                    for sp in &sent.spans {
                        if !sp.is_candidate {
                            continue;
                        }
                        let (ask_laya, _) =
                            Self::should_query_laya_word(sp, cfg.user_level, cfg.speed_mode);
                        if ask_laya {
                            continue;
                        }
                        let p_ruby = if sp.kind == SpanKind::Idiom {
                            0.85
                        } else {
                            sp.freq_difficulty
                        };
                        let final_score =
                            cfg.alpha * p_ruby + (1.0 - cfg.alpha) * sp.freq_difficulty;
                        let dec = SpanDecision {
                            span_id: sp.id,
                            p_ruby,
                            p_non_basic_sense: 0.0,
                            final_score,
                        };
                        if dec.final_score >= precompute_floor {
                            if let Some(instant) = self.try_instant_word_gloss(
                                sp,
                                &dec,
                                &sent.text,
                                &sent_ctx_hash,
                                cfg,
                                &mut stats,
                            )? {
                                span_decisions.insert(sp.id, dec.clone());
                                instant_decs.push(dec);
                                word_glosses.insert(sp.id, instant.clone());
                                instant_pairs.push((sp.id, instant));
                            }
                        }
                    }
                }
            }
            if !instant_pairs.is_empty() || !instant_decs.is_empty() {
                on_event(StreamEvent::InstantGlossesReady {
                    span_decisions: instant_decs,
                    instant_glosses: instant_pairs,
                });
            }
        }

        for p_idx in order {
            if cancel.load(Ordering::Relaxed) {
                on_event(StreamEvent::Cancelled);
                return Ok((
                    AnnotatedDocument {
                        document: doc,
                        span_decisions,
                        sentence_decisions,
                        word_glosses,
                        sentence_glosses,
                    },
                    stats,
                ));
            }

            let para = &doc.paragraphs[p_idx];
            let mut seen_lemmas: HashMap<String, (f32, f32)> = HashMap::new();
            let mut prev_sent: Option<String> = if p_idx > 0 {
                doc.paragraphs[p_idx - 1]
                    .sentences
                    .last()
                    .map(|s| s.text.clone())
            } else {
                None
            };

            // Sentence-by-sentence streaming: Laya -> UI instant update -> Prefix-KV PLaMo batch -> Sentence gloss
            for sent in &para.sentences {
                if cancel.load(Ordering::Relaxed) {
                    on_event(StreamEvent::Cancelled);
                    return Ok((
                        AnnotatedDocument {
                            document: doc,
                            span_decisions,
                            sentence_decisions,
                            word_glosses,
                            sentence_glosses,
                        },
                        stats,
                    ));
                }

                stats.total_sentences += 1;
                let t2 = Instant::now();
                let mut queries = Vec::new();
                let mut pending_lemma_keys: HashMap<usize, String> = HashMap::new();
                let mut queried_in_sent: HashSet<String> = HashSet::new();

                for sp in &sent.spans {
                    if matches!(sp.kind, SpanKind::Word | SpanKind::Idiom) {
                        stats.total_words += 1;
                    }
                    if sp.is_candidate {
                        stats.candidate_count += 1;
                        let (ask_laya, needs_poly) =
                            Self::should_query_laya_word(sp, cfg.user_level, cfg.speed_mode);
                        if ask_laya
                            && !seen_lemmas.contains_key(&sp.lemma)
                            && queried_in_sent.insert(sp.lemma.clone())
                        {
                            stats.laya_word_queries += 1;
                            pending_lemma_keys.insert(sp.id, sp.lemma.clone());
                            queries.push(CandidateQuery {
                                span_id: sp.id,
                                surface: sp.surface.clone(),
                                lemma: sp.lemma.clone(),
                                is_idiom: sp.kind == SpanKind::Idiom,
                                is_polysemous: needs_poly,
                            });
                        }
                    }
                }

                let batch_dec =
                    self.decision
                        .score_sentence(&sent.text, &queries, cfg.user_level)?;
                stats.stage2_laya_ms += t2.elapsed().as_secs_f64() * 1000.0;

                let mut score_map: HashMap<usize, CandidateScore> = HashMap::new();
                for cs in batch_dec.candidate_scores {
                    if let Some(lem) = pending_lemma_keys.get(&cs.span_id) {
                        seen_lemmas.insert(lem.clone(), (cs.p_ruby, cs.p_non_basic_sense));
                    }
                    score_map.insert(cs.span_id, cs);
                }

                let sent_ctx_hash = compute_context_hash(&sent.text);
                let mut sent_span_decs = Vec::new();
                let mut sent_instant_glosses = Vec::new();
                let mut sent_plamo_words: Vec<&TokenSpan> = Vec::new();

                for sp in &sent.spans {
                    if !sp.is_candidate {
                        continue;
                    }
                    let dec = if let Some(existing) = span_decisions.get(&sp.id) {
                        existing.clone()
                    } else {
                        let (p_ruby, p_non_basic) = if let Some(cs) = score_map.get(&sp.id) {
                            (cs.p_ruby, cs.p_non_basic_sense)
                        } else if let Some(&(pr, pn)) = seen_lemmas.get(&sp.lemma) {
                            (pr, pn)
                        } else if sp.kind == SpanKind::Idiom {
                            (0.85, 0.0)
                        } else {
                            (sp.freq_difficulty, 0.0)
                        };

                        let base_score =
                            cfg.alpha * p_ruby + (1.0 - cfg.alpha) * sp.freq_difficulty;
                        let final_score = if p_non_basic >= 0.42 {
                            base_score.max(p_non_basic * 0.92)
                        } else {
                            base_score
                        };
                        let d = SpanDecision {
                            span_id: sp.id,
                            p_ruby,
                            p_non_basic_sense: p_non_basic,
                            final_score,
                        };
                        span_decisions.insert(sp.id, d.clone());
                        d
                    };
                    sent_span_decs.push(dec.clone());

                    if dec.final_score >= precompute_floor && !word_glosses.contains_key(&sp.id) {
                        if let Some(instant) = self.try_instant_word_gloss(
                            sp,
                            &dec,
                            &sent.text,
                            &sent_ctx_hash,
                            cfg,
                            &mut stats,
                        )? {
                            word_glosses.insert(sp.id, instant.clone());
                            sent_instant_glosses.push((sp.id, instant));
                        } else if dec.final_score >= cfg.word_threshold {
                            sent_plamo_words.push(sp);
                        }
                    }
                }

                let sent_p = Self::compute_sentence_difficulty(
                    sent,
                    &span_decisions,
                    batch_dec.p_sentence,
                    cfg.user_level,
                );
                let s_dec = SentenceDecision {
                    sentence_id: sent.id,
                    p_sentence: sent_p,
                    rubric_score: batch_dec.rubric_score,
                };
                sentence_decisions.insert(sent.id, s_dec.clone());

                let mut need_plamo_sent = false;
                if cfg.sentence_threshold < 0.995 && s_dec.p_sentence >= cfg.sentence_threshold {
                    let ctx_key = prev_sent.as_deref().unwrap_or("");
                    let ctx_hash = compute_context_hash(ctx_key);
                    if let Some(cached) = self.storage.get_cached(
                        &cfg.source_lang,
                        &cfg.target_lang,
                        &sent.text,
                        &ctx_hash,
                        "sentence",
                    )? {
                        stats.cache_hits += 1;
                        let sg = RubyGloss {
                            text: cached.translated_text,
                            full_text: None,
                            source: GlossSource::Cache,
                        };
                        sentence_glosses.insert(sent.id, sg.clone());
                        on_event(StreamEvent::SentenceGlossPatched {
                            paragraph_id: para.id,
                            sentence_id: sent.id,
                            gloss: sg,
                        });
                    } else {
                        need_plamo_sent = true;
                    }
                }

                on_event(StreamEvent::ParagraphScored {
                    paragraph_id: para.id,
                    span_decisions: sent_span_decs,
                    sentence_decisions: vec![s_dec],
                    instant_glosses: sent_instant_glosses,
                });

                let t3 = Instant::now();
                if !sent_plamo_words.is_empty() {
                    let word_surfaces: Vec<&str> =
                        sent_plamo_words.iter().map(|sp| sp.surface.as_str()).collect();
                    let mut cancelled_mid_sent = false;
                    self.translator.translate_words_in_sentence_streaming(
                        &word_surfaces,
                        &sent.text,
                        &cfg.source_lang,
                        &cfg.target_lang,
                        &mut |idx, tr| {
                            if cancel.load(Ordering::Relaxed) {
                                cancelled_mid_sent = true;
                                return;
                            }
                            let sp = sent_plamo_words[idx];
                            stats.plamo_word_calls += 1;
                            let _ = self.storage.put_cached(
                                &cfg.source_lang,
                                &cfg.target_lang,
                                &sp.surface,
                                &sent_ctx_hash,
                                "word",
                                &tr,
                                "plamo",
                            );
                            let gloss = RubyGloss {
                                text: tr,
                                full_text: sp.dict_entry.as_ref().map(|e| e.glosses.join(" / ")),
                                source: GlossSource::PlamoContext,
                            };
                            word_glosses.insert(sp.id, gloss.clone());
                            on_event(StreamEvent::GlossPatched {
                                paragraph_id: para.id,
                                span_id: sp.id,
                                gloss,
                            });
                        },
                    )?;
                    if cancelled_mid_sent || cancel.load(Ordering::Relaxed) {
                        stats.stage3_ms += t3.elapsed().as_secs_f64() * 1000.0;
                        on_event(StreamEvent::Cancelled);
                        return Ok((
                            AnnotatedDocument {
                                document: doc,
                                span_decisions,
                                sentence_decisions,
                                word_glosses,
                                sentence_glosses,
                            },
                            stats,
                        ));
                    }
                }

                if need_plamo_sent {
                    if cancel.load(Ordering::Relaxed) {
                        stats.stage3_ms += t3.elapsed().as_secs_f64() * 1000.0;
                        on_event(StreamEvent::Cancelled);
                        return Ok((
                            AnnotatedDocument {
                                document: doc,
                                span_decisions,
                                sentence_decisions,
                                word_glosses,
                                sentence_glosses,
                            },
                            stats,
                        ));
                    }
                    stats.plamo_sentence_calls += 1;
                    let ctx_key = prev_sent.as_deref().unwrap_or("");
                    let ctx_hash = compute_context_hash(ctx_key);
                    let tr = self.translator.translate_sentence(
                        &sent.text,
                        prev_sent.as_deref(),
                        &cfg.source_lang,
                        &cfg.target_lang,
                    )?;
                    let _ = self.storage.put_cached(
                        &cfg.source_lang,
                        &cfg.target_lang,
                        &sent.text,
                        &ctx_hash,
                        "sentence",
                        &tr,
                        "plamo",
                    );
                    let gloss = RubyGloss {
                        text: tr,
                        full_text: None,
                        source: GlossSource::PlamoSentence,
                    };
                    sentence_glosses.insert(sent.id, gloss.clone());
                    on_event(StreamEvent::SentenceGlossPatched {
                        paragraph_id: para.id,
                        sentence_id: sent.id,
                        gloss,
                    });
                }
                stats.stage3_ms += t3.elapsed().as_secs_f64() * 1000.0;
                prev_sent = Some(sent.text.clone());
            }
        }

        on_event(StreamEvent::Completed {
            stats: stats.clone(),
        });

        Ok((
            AnnotatedDocument {
                document: doc,
                span_decisions,
                sentence_decisions,
                word_glosses,
                sentence_glosses,
            },
            stats,
        ))
    }

    pub fn run(&self, text: &str, cfg: &PipelineConfig) -> Result<(AnnotatedDocument, PipelineStats)> {
        let cancel = AtomicBool::new(false);
        self.run_streaming(text, cfg, 0, &cancel, |_| {})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruby_storage::dict::{IdiomEntry, WordFreq};
    use std::sync::Mutex;

    struct MockDecision {
        queried_lemmas: Mutex<Vec<String>>,
    }
    impl MockDecision {
        fn new() -> Self {
            Self {
                queried_lemmas: Mutex::new(Vec::new()),
            }
        }
    }

    impl DecisionEngine for MockDecision {
        fn score_sentence(
            &self,
            _sentence: &str,
            candidates: &[CandidateQuery],
            _user_level: CefrLevel,
        ) -> Result<SentenceBatchDecision> {
            let mut ql = self.queried_lemmas.lock().unwrap();
            for c in candidates {
                ql.push(c.lemma.clone());
            }
            Ok(SentenceBatchDecision {
                p_sentence: 0.80,
                rubric_score: 2.4,
                candidate_scores: candidates
                    .iter()
                    .map(|c| CandidateScore {
                        span_id: c.span_id,
                        p_ruby: if c.is_polysemous { 0.85 } else { 0.25 },
                        p_non_basic_sense: if c.is_polysemous { 0.85 } else { 0.10 },
                    })
                    .collect(),
            })
        }

        fn disambiguate_sense(
            &self,
            _sentence: &str,
            _surface: &str,
            glosses: &[String],
        ) -> Result<Option<String>> {
            Ok(glosses.last().cloned())
        }
    }

    struct MockTranslator;
    impl Translator for MockTranslator {
        fn translate_sentence(
            &self,
            sentence: &str,
            _context: Option<&str>,
            _source_lang: &str,
            _target_lang: &str,
        ) -> Result<String> {
            Ok(format!("訳:{sentence}"))
        }

        fn translate_word_in_context(
            &self,
            word_or_phrase: &str,
            _sentence: &str,
            _source_lang: &str,
            _target_lang: &str,
        ) -> Result<String> {
            Ok(format!("文脈訳({word_or_phrase})"))
        }
    }

    fn setup_store() -> Storage {
        let store = Storage::open_in_memory().unwrap();
        store
            .upsert_dict_entry(&DictEntry {
                lemma: "ephemeral".into(),
                pos: "".into(),
                sense_count: 1,
                primary_gloss: "はかない".into(),
                glosses: vec!["はかない".into()],
                is_polysemous: false,
            })
            .unwrap();
        store
            .upsert_word_freq(&WordFreq {
                lemma: "ephemeral".into(),
                freq_rank: 19000,
                cefr_level: "C1".into(),
            })
            .unwrap();
        store
            .upsert_dict_entry(&DictEntry {
                lemma: "table".into(),
                pos: "".into(),
                sense_count: 3,
                primary_gloss: "テーブル".into(),
                glosses: vec!["テーブル".into(), "表".into(), "棚上げにする".into()],
                is_polysemous: true,
            })
            .unwrap();
        store
            .upsert_word_freq(&WordFreq {
                lemma: "table".into(),
                freq_rank: 600,
                cefr_level: "A1".into(),
            })
            .unwrap();
        store
            .upsert_idiom(&IdiomEntry {
                phrase: "run out of".into(),
                primary_gloss: "を使い果たす".into(),
                glosses: vec!["を使い果たす".into()],
                is_polysemous: false,
                cefr_level: "B1".into(),
            })
            .unwrap();
        store.set_known("ignoreme", "en", true).unwrap();
        store
    }

    #[test]
    fn test_pipeline_offsets_idioms_known_and_fast_path() {
        let store = setup_store();
        let text = "Dr. Smith tabled the ephemeral plan, and we ran out of ignoreme.";
        let dec = MockDecision::new();
        let tr = MockTranslator;
        let pipe = RubyPipeline::new(&store, &dec, &tr);
        let cfg = PipelineConfig {
            user_level: CefrLevel::B1,
            polysemy_strategy: PolysemyStrategy::PlamoContext,
            ..Default::default()
        };

        let (annotated, stats) = pipe.run(text, &cfg).unwrap();
        assert_eq!(stats.total_sentences, 1);

        let sent = &annotated.document.paragraphs[0].sentences[0];
        let reconstructed: String = sent.spans.iter().map(|s| s.surface.as_str()).collect();
        assert_eq!(reconstructed, text);

        // C1 non-polysemous "ephemeral" and idiom "ran out of" bypassed Laya word query!
        let queried = dec.queried_lemmas.lock().unwrap();
        assert!(!queried.contains(&"ephemeral".to_string()));
        assert!(!queried.contains(&"run out of".to_string()));
        assert!(queried.contains(&"table".to_string()));

        // Idiom guaranteed ruby
        let idiom_sp = sent.spans.iter().find(|s| s.kind == SpanKind::Idiom).unwrap();
        assert!(annotated.should_show_word_ruby(idiom_sp.id, 0.50));

        // Known word skipped
        let ign = sent.spans.iter().find(|s| s.lemma == "ignoreme").unwrap();
        assert!(ign.is_known);
        assert!(!ign.is_candidate);

        // C1 ephemeral got dictionary gloss & threshold slider works
        let eph = sent.spans.iter().find(|s| s.lemma == "ephemeral").unwrap();
        assert_eq!(annotated.word_glosses[&eph.id].text, "はかない");
        assert!(annotated.should_show_word_ruby(eph.id, 0.50));
        assert!(!annotated.should_show_word_ruby(eph.id, 0.99));

        // Polysemous "tabled" routed to PlamoContext
        let tab = sent.spans.iter().find(|s| s.lemma == "table").unwrap();
        assert_eq!(annotated.word_glosses[&tab.id].source, GlossSource::PlamoContext);
    }

    #[test]
    fn test_streaming_viewport_order_cancel_and_on_demand() {
        let store = setup_store();
        let text = "First paragraph.\n\nSecond ephemeral paragraph.\n\nThird paragraph.";
        let dec = MockDecision::new();
        let tr = MockTranslator;
        let pipe = RubyPipeline::new(&store, &dec, &tr);
        let cfg = PipelineConfig::default();

        // Viewport starts at paragraph 1 -> forward from viewport, then preceding backwards: [1, 2, 0]
        let mut scored_order = Vec::new();
        let cancel = AtomicBool::new(false);
        let mut saw_instant = false;
        pipe.run_streaming(text, &cfg, 1, &cancel, |ev| {
            match ev {
                StreamEvent::InstantGlossesReady { .. } => {
                    saw_instant = true;
                }
                StreamEvent::ParagraphScored { paragraph_id, .. } => {
                    if scored_order.last().copied() != Some(paragraph_id) {
                        scored_order.push(paragraph_id);
                    }
                }
                _ => {}
            }
        })
        .unwrap();
        assert!(saw_instant);
        assert_eq!(scored_order, vec![1, 2, 0]);

        // Cancel immediately -> emits Cancelled
        let cancel_now = AtomicBool::new(true);
        let mut saw_cancelled = false;
        pipe.run_streaming(text, &cfg, 0, &cancel_now, |ev| {
            if matches!(ev, StreamEvent::Cancelled) {
                saw_cancelled = true;
            }
        })
        .unwrap();
        assert!(saw_cancelled);

        // On-demand force_plamo bypasses dictionary
        let gloss = pipe
            .translate_span_on_demand("ephemeral", "ephemeral", "An ephemeral moment.", &cfg, true)
            .unwrap();
        assert_eq!(gloss.source, GlossSource::PlamoContext);
        assert_eq!(gloss.text, "文脈訳(ephemeral)");
    }

    #[test]
    fn test_sentence_difficulty_separates_easy_and_complex() {
        let store = setup_store();
        for w in ["ran", "home"] {
            store
                .upsert_word_freq(&WordFreq {
                    lemma: w.into(),
                    freq_rank: 400,
                    cefr_level: "A1".into(),
                })
                .unwrap();
        }
        let dec = MockDecision::new();
        let tr = MockTranslator;
        let pipe = RubyPipeline::new(&store, &dec, &tr);
        let cfg = PipelineConfig {
            user_level: CefrLevel::B1,
            sentence_threshold: 0.52,
            ..Default::default()
        };

        let easy = "I ran home.";
        let hard = "Although she was reluctant, she tabled the ephemeral motion, which complicated matters, because we ran out of time.";
        let combined = format!("{easy}\n\n{hard}");
        let (annotated, _) = pipe.run(&combined, &cfg).unwrap();

        let s_easy = &annotated.document.paragraphs[0].sentences[0];
        let s_hard = &annotated.document.paragraphs[1].sentences[0];
        let p_easy = annotated.sentence_decisions[&s_easy.id].p_sentence;
        let p_hard = annotated.sentence_decisions[&s_hard.id].p_sentence;
        assert!(p_easy < 0.35, "expected easy sentence < 0.35, got {p_easy}");
        assert!(p_hard > 0.60, "expected hard sentence > 0.60, got {p_hard}");
        assert!(!annotated.sentence_glosses.contains_key(&s_easy.id));
        assert!(annotated.sentence_glosses.contains_key(&s_hard.id));

        let g1 = pipe.translate_sentence_on_demand(easy, None, &cfg).unwrap();
        assert_eq!(g1.source, GlossSource::PlamoSentence);
        let g2 = pipe.translate_sentence_on_demand(easy, None, &cfg).unwrap();
        assert_eq!(g2.source, GlossSource::Cache);
    }

    #[test]
    fn test_speed_mode_query_reduction_and_threshold_skips_hidden_plamo() {
        let store = setup_store();
        store
            .upsert_word_freq(&WordFreq {
                lemma: "ephemeral".into(),
                freq_rank: 5000,
                cefr_level: "B1".into(),
            })
            .unwrap();
        // Make ephemeral B1 so its score stays < word_threshold (0.90), add an OOV word
        // "quuxword" (C2 = 0.98 -> PLaMo), and a B1 core-polysemous "table" (Laya -> ~0.88 < 0.90).
        let text = "We tabled the quuxword ephemeral.";
        let dec_fast = MockDecision::new();
        let tr = MockTranslator;
        let pipe_fast = RubyPipeline::new(&store, &dec_fast, &tr);
        let cfg_fast = PipelineConfig {
            user_level: CefrLevel::B1,
            speed_mode: SpeedMode::Fast,
            word_threshold: 0.90, // hides "tabled" (~0.88), so PLaMo should only run on "quuxword" (0.98), not "tabled"!
            ..Default::default()
        };
        let (ann_fast, stats_fast) = pipe_fast.run(text, &cfg_fast).unwrap();
        assert_eq!(stats_fast.laya_word_queries, 1); // only "table" (core polyseme), never "quuxword"
        assert_eq!(stats_fast.plamo_word_calls, 1); // only "quuxword", hidden "tabled" skipped!
        let quux = ann_fast.document.paragraphs[0].sentences[0]
            .spans
            .iter()
            .find(|s| s.lemma == "quuxword")
            .unwrap();
        assert_eq!(ann_fast.word_glosses[&quux.id].source, GlossSource::PlamoContext);
        let tab = ann_fast.document.paragraphs[0].sentences[0]
            .spans
            .iter()
            .find(|s| s.lemma == "table")
            .unwrap();
        assert!(!ann_fast.word_glosses.contains_key(&tab.id));
    }
}
