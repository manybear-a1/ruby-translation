use crate::pfml3::{
    build_sentence_prompt, build_word_context_prefix, build_word_context_prompt,
    build_word_context_suffix, sanitize_ruby_gloss, sanitize_sentence_translation,
};
use anyhow::Result;
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::sampling::LlamaSampler;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, RwLock};

static LLAMA_BACKEND: OnceLock<LlamaBackend> = OnceLock::new();

fn get_backend() -> Result<&'static LlamaBackend> {
    if let Some(b) = LLAMA_BACKEND.get() {
        return Ok(b);
    }
    let backend = LlamaBackend::init().map_err(|e| anyhow::anyhow!("LlamaBackend init failed: {e}"))?;
    let _ = LLAMA_BACKEND.set(backend);
    Ok(LLAMA_BACKEND.get().expect("LLAMA_BACKEND initialized"))
}

pub struct PlamoEngine {
    model_path: RwLock<PathBuf>,
    threads: usize,
    n_ctx: u32,
    model: Mutex<Option<LlamaModel>>,
}

impl PlamoEngine {
    pub fn load(model_path: impl AsRef<Path>, threads: usize) -> Result<Self> {
        let path = model_path.as_ref().to_path_buf();
        let backend = get_backend()?;
        let model_params = LlamaModelParams::default();
        let model = LlamaModel::load_from_file(backend, &path, &model_params)
            .map_err(|e| anyhow::anyhow!("Failed loading PLaMo GGUF {}: {e}", path.display()))?;
        Ok(Self {
            model_path: RwLock::new(path),
            threads: threads.max(1),
            n_ctx: 768,
            model: Mutex::new(Some(model)),
        })
    }

    pub fn new_lazy(model_path: impl AsRef<Path>, threads: usize) -> Self {
        Self {
            model_path: RwLock::new(model_path.as_ref().to_path_buf()),
            threads: threads.max(1),
            n_ctx: 768,
            model: Mutex::new(None),
        }
    }

    pub fn is_loaded(&self) -> bool {
        self.model.lock().expect("plamo mutex poisoned").is_some()
    }

    pub fn set_model_path(&self, model_path: impl AsRef<Path>) {
        let mut guard = self.model.lock().expect("plamo mutex poisoned");
        *guard = None;
        *self.model_path.write().expect("plamo path lock poisoned") =
            model_path.as_ref().to_path_buf();
    }

    pub fn model_path(&self) -> PathBuf {
        self.model_path.read().expect("plamo path lock poisoned").clone()
    }

    pub fn unload(&self) {
        let mut guard = self.model.lock().expect("plamo mutex poisoned");
        *guard = None;
    }

    fn ensure_loaded<'a>(
        &self,
        guard: &'a mut Option<LlamaModel>,
    ) -> Result<&'a LlamaModel> {
        if guard.is_none() {
            let backend = get_backend()?;
            let model_params = LlamaModelParams::default();
            let path = self.model_path();
            let model = LlamaModel::load_from_file(backend, &path, &model_params).map_err(|e| {
                anyhow::anyhow!("Failed reloading PLaMo GGUF {}: {e}", path.display())
            })?;
            *guard = Some(model);
        }
        Ok(guard.as_ref().expect("model loaded"))
    }

    fn new_context_for<'a>(
        &self,
        backend: &'a LlamaBackend,
        model: &'a LlamaModel,
    ) -> Result<llama_cpp_2::context::LlamaContext<'a>> {
        let ctx_params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(self.n_ctx))
            .with_n_batch(self.n_ctx)
            .with_n_threads(self.threads as i32)
            .with_n_threads_batch(self.threads as i32)
            .with_flash_attention_policy(llama_cpp_sys_2::LLAMA_FLASH_ATTN_TYPE_ENABLED);
        model
            .new_context(backend, ctx_params)
            .map_err(|e| anyhow::anyhow!("llama new_context failed: {e}"))
    }

    fn decode_tokens(
        ctx: &mut llama_cpp_2::context::LlamaContext<'_>,
        batch: &mut LlamaBatch<'_>,
        tokens: &[llama_cpp_2::token::LlamaToken],
        start_pos: i32,
    ) -> Result<i32> {
        let n = tokens.len();
        if n == 0 {
            return Ok(start_pos);
        }
        batch.clear();
        for (i, &tok) in tokens.iter().enumerate() {
            batch
                .add(tok, start_pos + i as i32, &[0], i == n - 1)
                .map_err(|e| anyhow::anyhow!("batch add prompt error: {e}"))?;
        }
        ctx.decode(batch)
            .map_err(|e| anyhow::anyhow!("llama decode prompt error: {e}"))?;
        Ok(start_pos + n as i32)
    }

    fn sample_until_stop(
        ctx: &mut llama_cpp_2::context::LlamaContext<'_>,
        vocab: &llama_cpp_2::vocab::LlamaVocab,
        batch: &mut LlamaBatch<'_>,
        mut pos: i32,
        max_tokens: usize,
        stop_on_gloss_end: bool,
    ) -> Result<String> {
        let mut sampler = LlamaSampler::greedy();
        let mut out_bytes: Vec<u8> = Vec::with_capacity(max_tokens * 4);
        let mut is_first = true;

        for _ in 0..max_tokens {
            let sample_idx = if is_first {
                is_first = false;
                (batch.n_tokens() - 1).max(0)
            } else {
                0
            };
            let next_tok = sampler.sample(ctx, sample_idx);
            if vocab.is_eog(next_tok) {
                break;
            }
            let piece = vocab.token_to_piece(next_tok, true, None);
            out_bytes.extend_from_slice(&piece);

            let lossy = String::from_utf8_lossy(&out_bytes);
            if lossy.contains("<|plamo:") {
                break;
            }
            if stop_on_gloss_end {
                let s = lossy.as_ref();
                if s.contains('\n')
                    || s.contains('。')
                    || s.contains('、')
                    || s.contains('（')
                    || s.contains('(')
                {
                    break;
                }
            }

            batch.clear();
            batch
                .add(next_tok, pos, &[0], true)
                .map_err(|e| anyhow::anyhow!("batch add step error: {e}"))?;
            pos += 1;
            ctx.decode(batch)
                .map_err(|e| anyhow::anyhow!("llama decode step error: {e}"))?;
        }

        Ok(String::from_utf8_lossy(&out_bytes).into_owned())
    }

    pub fn generate(&self, prompt: &str, max_tokens: usize, stop_on_gloss_end: bool) -> Result<String> {
        let backend = get_backend()?;
        let mut guard = self.model.lock().expect("plamo mutex poisoned");
        let model = self.ensure_loaded(&mut guard)?;
        let vocab = model.vocab();

        let mut tokens = vocab.tokenize(prompt.as_bytes(), true, true);
        if !vocab.should_add_bos() && tokens.first().copied() != Some(vocab.bos()) {
            tokens.insert(0, vocab.bos());
        }

        let n_prompt = tokens.len();
        if n_prompt + 8 >= self.n_ctx as usize {
            anyhow::bail!("Prompt too long for n_ctx={}: {} tokens", self.n_ctx, n_prompt);
        }

        let mut ctx = self.new_context_for(backend, model)?;
        let mut batch = LlamaBatch::new(self.n_ctx as usize, 1);
        let pos = Self::decode_tokens(&mut ctx, &mut batch, &tokens, 0)?;
        Self::sample_until_stop(&mut ctx, &vocab, &mut batch, pos, max_tokens, stop_on_gloss_end)
    }

    /// Evaluates the sentence prefix KV cache ONCE and decodes multiple target words from the same sentence.
    pub fn translate_words_in_sentence_raw(
        &self,
        words: &[&str],
        sentence: &str,
        source_lang: &str,
        target_lang: &str,
        on_word: &mut dyn FnMut(usize, String),
    ) -> Result<()> {
        if words.is_empty() {
            return Ok(());
        }
        let backend = get_backend()?;
        let mut guard = self.model.lock().expect("plamo mutex poisoned");
        let model = self.ensure_loaded(&mut guard)?;
        let vocab = model.vocab();

        let prefix = build_word_context_prefix(sentence, source_lang, target_lang);
        let mut prefix_tokens = vocab.tokenize(prefix.as_bytes(), true, true);
        if !vocab.should_add_bos() && prefix_tokens.first().copied() != Some(vocab.bos()) {
            prefix_tokens.insert(0, vocab.bos());
        }

        if prefix_tokens.len() + 48 >= self.n_ctx as usize {
            drop(guard);
            for (idx, word) in words.iter().enumerate() {
                let g = self.translate_word_raw(word, sentence, source_lang, target_lang)?;
                on_word(idx, g);
            }
            return Ok(());
        }

        let mut ctx = self.new_context_for(backend, model)?;
        let mut batch = LlamaBatch::new(self.n_ctx as usize, 1);
        let prefix_len = Self::decode_tokens(&mut ctx, &mut batch, &prefix_tokens, 0)?;

        for (idx, word) in words.iter().enumerate() {
            if idx > 0 {
                let _ = ctx.clear_kv_cache_seq(Some(0), Some(prefix_len as u32), None);
            }
            let suffix = build_word_context_suffix(word, source_lang, target_lang);
            let suffix_tokens = vocab.tokenize(suffix.as_bytes(), false, true);
            if prefix_len as usize + suffix_tokens.len() + 16 >= self.n_ctx as usize {
                let prompt = build_word_context_prompt(word, sentence, source_lang, target_lang);
                let mut full_toks = vocab.tokenize(prompt.as_bytes(), true, true);
                if !vocab.should_add_bos() && full_toks.first().copied() != Some(vocab.bos()) {
                    full_toks.insert(0, vocab.bos());
                }
                if full_toks.len() + 16 >= self.n_ctx as usize {
                    on_word(idx, String::new());
                    continue;
                }
                ctx.clear_kv_cache();
                let end_pos = Self::decode_tokens(&mut ctx, &mut batch, &full_toks, 0)?;
                let raw = Self::sample_until_stop(&mut ctx, &vocab, &mut batch, end_pos, 14, true)?;
                on_word(idx, sanitize_ruby_gloss(&raw, 14));
                ctx.clear_kv_cache();
                let _ = Self::decode_tokens(&mut ctx, &mut batch, &prefix_tokens, 0)?;
                continue;
            }
            let end_pos = Self::decode_tokens(&mut ctx, &mut batch, &suffix_tokens, prefix_len)?;
            let raw = Self::sample_until_stop(&mut ctx, &vocab, &mut batch, end_pos, 14, true)?;
            on_word(idx, sanitize_ruby_gloss(&raw, 14));
        }

        Ok(())
    }

    pub fn translate_sentence_raw(
        &self,
        sentence: &str,
        context: Option<&str>,
        source_lang: &str,
        target_lang: &str,
    ) -> Result<String> {
        let prompt = build_sentence_prompt(sentence, context, source_lang, target_lang, Some("plain"));
        let raw = self.generate(&prompt, 192, false)?;
        Ok(sanitize_sentence_translation(&raw))
    }

    pub fn translate_word_raw(
        &self,
        word_or_phrase: &str,
        sentence: &str,
        source_lang: &str,
        target_lang: &str,
    ) -> Result<String> {
        let prompt = build_word_context_prompt(word_or_phrase, sentence, source_lang, target_lang);
        let raw = self.generate(&prompt, 14, true)?;
        Ok(sanitize_ruby_gloss(&raw, 14))
    }
}
