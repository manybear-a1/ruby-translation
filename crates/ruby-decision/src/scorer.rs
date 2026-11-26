use crate::prompt::LayaQuestion;
use ruby_core::model::CefrLevel;
use ruby_core::pipeline::CandidateQuery;

pub fn build_sentence_difficulty_question(user_level: CefrLevel) -> LayaQuestion {
    let target_desc = match user_level {
        CefrLevel::A1 | CefrLevel::A2 => "CEFR A2",
        CefrLevel::B1 => "CEFR B1",
        CefrLevel::B2 => "CEFR B2",
        CefrLevel::C1 | CefrLevel::C2 => "CEFR C1",
    };
    LayaQuestion::score(
        format!("Sentence difficulty for a Japanese {target_desc} reader?"),
        &[
            "very easy everyday English",
            "moderate standard English",
            "challenging complex or idiomatic English",
            "very difficult academic or literary English",
        ],
    )
}

pub fn build_word_ruby_question(cand: &CandidateQuery, user_level: CefrLevel) -> LayaQuestion {
    let level = user_level.as_str();
    let kind_label = if cand.is_idiom { "idiom" } else { "word" };
    LayaQuestion::noul(format!(
        "CEFR {level} Japanese reader needs gloss for {kind_label} \"{}\"?",
        cand.surface
    ))
}

pub fn build_polysemy_question(cand: &CandidateQuery) -> LayaQuestion {
    LayaQuestion::noul(format!(
        "Is \"{}\" in a figurative or specialized sense here?",
        cand.surface
    ))
}

pub fn build_wsd_question(surface: &str, glosses: &[String]) -> LayaQuestion {
    let pairs: Vec<(&str, &str)> = glosses
        .iter()
        .take(6)
        .map(|g| (g.as_str(), g.as_str()))
        .collect();
    LayaQuestion::choice(
        format!("Which Japanese meaning fits \"{surface}\" in this sentence?"),
        &pairs,
    )
}
