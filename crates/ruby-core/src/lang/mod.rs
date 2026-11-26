pub mod english;
pub mod generic;

use crate::model::SpanKind;
use ruby_storage::dict::IdiomEntry;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct RawToken {
    /// Byte offset relative to the start of the sentence.
    pub start: usize,
    pub end: usize,
    pub surface: String,
    pub lemma: String,
    pub kind: SpanKind,
    pub idiom_entry: Option<IdiomEntry>,
}

pub trait LanguagePlugin: Send + Sync {
    fn lang_code(&self) -> &str;
    fn split_paragraphs(&self, text: &str) -> Vec<(usize, usize)>;
    fn split_sentences(&self, paragraph: &str) -> Vec<(usize, usize)>;
    fn tokenize_with_idioms(
        &self,
        sentence: &str,
        idioms: &HashMap<String, IdiomEntry>,
    ) -> Vec<RawToken>;
    fn lemmatize(&self, surface: &str) -> String;
    fn is_stopword(&self, lemma: &str) -> bool;
}

pub fn plugin_for_lang(lang: &str) -> Box<dyn LanguagePlugin> {
    match lang.to_ascii_lowercase().as_str() {
        "en" | "en-us" | "en-gb" => Box::new(english::EnglishPlugin::new()),
        _ => Box::new(generic::GenericUnicodePlugin::new(lang)),
    }
}
