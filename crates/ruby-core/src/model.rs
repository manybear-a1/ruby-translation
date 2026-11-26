use crate::pipeline::PipelineStats;
use ruby_storage::dict::{DictEntry, IdiomEntry};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CefrLevel {
    A1,
    A2,
    B1,
    B2,
    C1,
    C2,
}

impl CefrLevel {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().as_str() {
            "A1" => Self::A1,
            "A2" => Self::A2,
            "B1" => Self::B1,
            "B2" => Self::B2,
            "C1" => Self::C1,
            _ => Self::C2,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::A1 => "A1",
            Self::A2 => "A2",
            Self::B1 => "B1",
            Self::B2 => "B2",
            Self::C1 => "C1",
            Self::C2 => "C2",
        }
    }

    pub fn rank_index(&self) -> i32 {
        match self {
            Self::A1 => 0,
            Self::A2 => 1,
            Self::B1 => 2,
            Self::B2 => 3,
            Self::C1 => 4,
            Self::C2 => 5,
        }
    }

    /// Returns prior difficulty score in [0.0, 1.0] for a word of `self` level
    /// given a learner targeting `user_level`.
    pub fn difficulty_prior(self, user_level: CefrLevel) -> f32 {
        let diff = self.rank_index() - user_level.rank_index();
        match diff {
            d if d <= -2 => 0.05,
            -1 => 0.15,
            0 => 0.35,
            1 => 0.72,
            2 => 0.90,
            _ => 0.98,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpanKind {
    Word,
    Idiom,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenSpan {
    pub id: usize,
    pub start: usize,
    pub end: usize,
    pub surface: String,
    pub lemma: String,
    pub kind: SpanKind,
    pub dict_entry: Option<DictEntry>,
    pub idiom_entry: Option<IdiomEntry>,
    pub cefr_level: CefrLevel,
    pub freq_difficulty: f32,
    pub is_stopword: bool,
    pub is_known: bool,
    pub is_candidate: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sentence {
    pub id: usize,
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub spans: Vec<TokenSpan>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Paragraph {
    pub id: usize,
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub sentences: Vec<Sentence>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Document {
    pub source_lang: String,
    pub target_lang: String,
    pub raw_text: String,
    pub paragraphs: Vec<Paragraph>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpanDecision {
    pub span_id: usize,
    pub p_ruby: f32,
    pub p_non_basic_sense: f32,
    pub final_score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentenceDecision {
    pub sentence_id: usize,
    pub p_sentence: f32,
    pub rubric_score: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GlossSource {
    Dictionary,
    IdiomDict,
    LayaWsd,
    PlamoContext,
    PlamoSentence,
    Cache,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RubyGloss {
    pub text: String,
    pub full_text: Option<String>,
    pub source: GlossSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolysemyStrategy {
    PlamoContext,
    LayaWsd,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeedMode {
    Fast,
    Balanced,
    Accurate,
}

impl SpeedMode {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "fast" => Self::Fast,
            "accurate" => Self::Accurate,
            _ => Self::Balanced,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Fast => "fast",
            Self::Balanced => "balanced",
            Self::Accurate => "accurate",
        }
    }

    pub fn platform_default() -> Self {
        #[cfg(target_os = "android")]
        {
            Self::Fast
        }
        #[cfg(not(target_os = "android"))]
        {
            Self::Balanced
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineConfig {
    pub user_level: CefrLevel,
    pub alpha: f32,
    pub word_threshold: f32,
    pub sentence_threshold: f32,
    pub polysemy_strategy: PolysemyStrategy,
    pub speed_mode: SpeedMode,
    pub source_lang: String,
    pub target_lang: String,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            user_level: CefrLevel::B1,
            alpha: 0.45,
            word_threshold: 0.48,
            sentence_threshold: 0.52,
            polysemy_strategy: PolysemyStrategy::PlamoContext,
            speed_mode: SpeedMode::platform_default(),
            source_lang: "en".into(),
            target_lang: "ja".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnnotatedDocument {
    pub document: Document,
    pub span_decisions: HashMap<usize, SpanDecision>,
    pub sentence_decisions: HashMap<usize, SentenceDecision>,
    pub word_glosses: HashMap<usize, RubyGloss>,
    pub sentence_glosses: HashMap<usize, RubyGloss>,
}

impl AnnotatedDocument {
    /// Returns true if the span should display a ruby gloss at `threshold` without re-running inference.
    pub fn should_show_word_ruby(&self, span_id: usize, threshold: f32) -> bool {
        if !self.word_glosses.contains_key(&span_id) {
            return false;
        }
        self.span_decisions
            .get(&span_id)
            .map(|d| d.final_score >= threshold)
            .unwrap_or(false)
    }

    pub fn should_show_sentence_gloss(&self, sentence_id: usize, threshold: f32) -> bool {
        if !self.sentence_glosses.contains_key(&sentence_id) {
            return false;
        }
        self.sentence_decisions
            .get(&sentence_id)
            .map(|d| d.p_sentence >= threshold)
            .unwrap_or(false)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent {
    DocumentInitialized {
        document: Document,
    },
    InstantGlossesReady {
        span_decisions: Vec<SpanDecision>,
        instant_glosses: Vec<(usize, RubyGloss)>,
    },
    ParagraphScored {
        paragraph_id: usize,
        span_decisions: Vec<SpanDecision>,
        sentence_decisions: Vec<SentenceDecision>,
        instant_glosses: Vec<(usize, RubyGloss)>,
    },
    GlossPatched {
        paragraph_id: usize,
        span_id: usize,
        gloss: RubyGloss,
    },
    SentenceGlossPatched {
        paragraph_id: usize,
        sentence_id: usize,
        gloss: RubyGloss,
    },
    Completed {
        stats: PipelineStats,
    },
    Cancelled,
}
