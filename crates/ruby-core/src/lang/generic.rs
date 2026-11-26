use crate::lang::{LanguagePlugin, RawToken};
use crate::model::SpanKind;
use ruby_storage::dict::IdiomEntry;
use std::collections::HashMap;
use unicode_segmentation::UnicodeSegmentation;

/// Generic Unicode-aware fallback plugin for non-English languages.
pub struct GenericUnicodePlugin {
    lang: String,
}

impl GenericUnicodePlugin {
    pub fn new(lang: &str) -> Self {
        Self {
            lang: lang.to_ascii_lowercase(),
        }
    }
}

impl LanguagePlugin for GenericUnicodePlugin {
    fn lang_code(&self) -> &str {
        &self.lang
    }

    fn split_paragraphs(&self, text: &str) -> Vec<(usize, usize)> {
        let mut ranges = Vec::new();
        let mut start: Option<usize> = None;
        let mut offset = 0;
        for line in text.split_inclusive('\n') {
            let line_end = offset + line.len();
            if line.trim().is_empty() {
                if let Some(s) = start.take() {
                    let trimmed_end = text[s..offset].trim_end_matches(['\r', '\n']).len() + s;
                    if trimmed_end > s {
                        ranges.push((s, trimmed_end));
                    }
                }
            } else if start.is_none() {
                start = Some(offset);
            }
            offset = line_end;
        }
        if let Some(s) = start {
            let trimmed_end = text[s..].trim_end_matches(['\r', '\n']).len() + s;
            if trimmed_end > s {
                ranges.push((s, trimmed_end));
            }
        }
        ranges
    }

    fn split_sentences(&self, paragraph: &str) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut offset = 0;
        for s in paragraph.split_sentence_bounds() {
            let end = offset + s.len();
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                let lead = s.len() - s.trim_start().len();
                out.push((offset + lead, offset + lead + trimmed.len()));
            }
            offset = end;
        }
        out
    }

    fn tokenize_with_idioms(
        &self,
        sentence: &str,
        _idioms: &HashMap<String, IdiomEntry>,
    ) -> Vec<RawToken> {
        let mut out = Vec::new();
        for (start, slice) in sentence.split_word_bound_indices() {
            let is_word = slice.chars().any(|c| c.is_alphanumeric());
            out.push(RawToken {
                start,
                end: start + slice.len(),
                surface: slice.to_string(),
                lemma: if is_word {
                    slice.to_lowercase()
                } else {
                    String::new()
                },
                kind: if is_word {
                    SpanKind::Word
                } else {
                    SpanKind::Other
                },
                idiom_entry: None,
            });
        }
        out
    }

    fn lemmatize(&self, surface: &str) -> String {
        surface.to_lowercase()
    }

    fn is_stopword(&self, _lemma: &str) -> bool {
        false
    }
}
