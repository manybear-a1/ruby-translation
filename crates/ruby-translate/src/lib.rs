pub mod pfml3;
pub mod plamo;

use crate::plamo::PlamoEngine;
use anyhow::Result;
use ruby_core::pipeline::Translator;

pub struct PlamoTranslator {
    engine: PlamoEngine,
}

impl PlamoTranslator {
    pub fn new(engine: PlamoEngine) -> Self {
        Self { engine }
    }

    pub fn engine(&self) -> &PlamoEngine {
        &self.engine
    }
}

impl Translator for PlamoEngine {
    fn translate_sentence(
        &self,
        sentence: &str,
        context: Option<&str>,
        source_lang: &str,
        target_lang: &str,
    ) -> Result<String> {
        self.translate_sentence_raw(sentence, context, source_lang, target_lang)
    }

    fn translate_word_in_context(
        &self,
        word_or_phrase: &str,
        sentence: &str,
        source_lang: &str,
        target_lang: &str,
    ) -> Result<String> {
        self.translate_word_raw(word_or_phrase, sentence, source_lang, target_lang)
    }

    fn translate_words_in_sentence_streaming(
        &self,
        words: &[&str],
        sentence: &str,
        source_lang: &str,
        target_lang: &str,
        on_word: &mut dyn FnMut(usize, String),
    ) -> Result<()> {
        self.translate_words_in_sentence_raw(words, sentence, source_lang, target_lang, on_word)
    }
}

impl Translator for PlamoTranslator {
    fn translate_sentence(
        &self,
        sentence: &str,
        context: Option<&str>,
        source_lang: &str,
        target_lang: &str,
    ) -> Result<String> {
        self.engine
            .translate_sentence_raw(sentence, context, source_lang, target_lang)
    }

    fn translate_word_in_context(
        &self,
        word_or_phrase: &str,
        sentence: &str,
        source_lang: &str,
        target_lang: &str,
    ) -> Result<String> {
        self.engine
            .translate_word_raw(word_or_phrase, sentence, source_lang, target_lang)
    }

    fn translate_words_in_sentence_streaming(
        &self,
        words: &[&str],
        sentence: &str,
        source_lang: &str,
        target_lang: &str,
        on_word: &mut dyn FnMut(usize, String),
    ) -> Result<()> {
        self.engine.translate_words_in_sentence_raw(
            words,
            sentence,
            source_lang,
            target_lang,
            on_word,
        )
    }
}
