/// PFML3 prompt builders and ruby gloss post-processing for PLaMo 3 Translate.

pub fn build_sentence_prompt(
    sentence: &str,
    context: Option<&str>,
    source_lang: &str,
    target_lang: &str,
    form: Option<&str>,
) -> String {
    let mut prompt = String::from("<|plamo:tag|>dataset<|plamo:msg|>translation");
    if let Some(ctx) = context {
        let trimmed = ctx.trim();
        if !trimmed.is_empty() {
            prompt.push_str("<|plamo:tag|>context<|plamo:msg|>");
            prompt.push_str(trimmed);
        }
    }
    prompt.push_str("<|plamo:tag|>input");
    if !source_lang.is_empty() {
        prompt.push_str("<|plamo:key|>lang<|plamo:val|>");
        prompt.push_str(source_lang);
    }
    prompt.push_str("<|plamo:msg|>");
    prompt.push_str(sentence.trim());
    prompt.push_str("<|plamo:tag|>output");
    if !target_lang.is_empty() {
        prompt.push_str("<|plamo:key|>lang<|plamo:val|>");
        prompt.push_str(target_lang);
    }
    if let Some(f) = form {
        if target_lang == "ja" {
            prompt.push_str("<|plamo:key|>form<|plamo:val|>");
            prompt.push_str(f);
        }
    }
    prompt.push_str("<|plamo:msg|>");
    prompt
}

/// Shared PFML3 prefix for contextual word/phrase glosses within one sentence.
/// Splitting prefix vs suffix allows reusing the evaluated KV cache across multiple words in a sentence.
pub fn build_word_context_prefix(
    containing_sentence: &str,
    source_lang: &str,
    target_lang: &str,
) -> String {
    let mut prompt = String::from("<|plamo:tag|>dataset<|plamo:msg|>translation");
    prompt.push_str("<|plamo:tag|>context<|plamo:msg|>");
    prompt.push_str("Gloss only the target word briefly in Japanese for this sentence: ");
    prompt.push_str(containing_sentence.trim());

    // Disjoint few-shot anchor in PFML3 (English -> Japanese) to enforce concise ruby-length glosses
    if source_lang == "en" && target_lang == "ja" {
        prompt.push_str("<|plamo:tag|>input<|plamo:key|>lang<|plamo:val|>en<|plamo:msg|>pitch");
        prompt.push_str("<|plamo:tag|>output<|plamo:key|>lang<|plamo:val|>ja<|plamo:key|>form<|plamo:val|>plain<|plamo:msg|>売り込む");
        prompt.push_str("<|plamo:tag|>input<|plamo:key|>lang<|plamo:val|>en<|plamo:msg|>put off");
        prompt.push_str("<|plamo:tag|>output<|plamo:key|>lang<|plamo:val|>ja<|plamo:key|>form<|plamo:val|>plain<|plamo:msg|>延期する");
    }
    prompt
}

/// Per-word suffix appended right after `build_word_context_prefix`.
pub fn build_word_context_suffix(
    word_or_phrase: &str,
    source_lang: &str,
    target_lang: &str,
) -> String {
    let mut prompt = String::from("<|plamo:tag|>input");
    if !source_lang.is_empty() {
        prompt.push_str("<|plamo:key|>lang<|plamo:val|>");
        prompt.push_str(source_lang);
    }
    prompt.push_str("<|plamo:msg|>");
    prompt.push_str(word_or_phrase.trim());
    prompt.push_str("<|plamo:tag|>output");
    if !target_lang.is_empty() {
        prompt.push_str("<|plamo:key|>lang<|plamo:val|>");
        prompt.push_str(target_lang);
    }
    if target_lang == "ja" {
        prompt.push_str("<|plamo:key|>form<|plamo:val|>plain");
    }
    prompt.push_str("<|plamo:msg|>");
    prompt
}

/// Builds a contextual word/phrase gloss prompt using PFML3 `context`.
pub fn build_word_context_prompt(
    word_or_phrase: &str,
    containing_sentence: &str,
    source_lang: &str,
    target_lang: &str,
) -> String {
    let mut prompt = build_word_context_prefix(containing_sentence, source_lang, target_lang);
    prompt.push_str(&build_word_context_suffix(word_or_phrase, source_lang, target_lang));
    prompt
}

/// Strips PFML control markers, newlines, surrounding quotes, and trims excessively long outputs.
pub fn sanitize_ruby_gloss(raw: &str, max_chars: usize) -> String {
    let cut = raw
        .split("<|plamo:")
        .next()
        .unwrap_or(raw)
        .lines()
        .next()
        .unwrap_or("")
        .trim();

    let unquoted = cut
        .trim_matches(|c: char| matches!(c, '"' | '\'' | '「' | '」' | '『' | '』' | '。' | '、' | ' ' | '\t'));

    let mut candidate = unquoted;
    for sep in ['。', '、', '（', '(', ';', '；'] {
        if let Some((head, _)) = candidate.split_once(sep) {
            let h = head.trim();
            if !h.is_empty() && h.chars().count() >= 2 {
                candidate = h;
            }
        }
    }

    let count = candidate.chars().count();
    if count <= max_chars {
        candidate.to_string()
    } else {
        let mut s: String = candidate.chars().take(max_chars.saturating_sub(1)).collect();
        s.push('…');
        s
    }
}

pub fn sanitize_sentence_translation(raw: &str) -> String {
    raw.split("<|plamo:")
        .next()
        .unwrap_or(raw)
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pfml3_sentence_prompt() {
        let p = build_sentence_prompt("The bank was muddy.", Some("Beside a river."), "en", "ja", Some("plain"));
        assert!(p.starts_with("<|plamo:tag|>dataset<|plamo:msg|>translation"));
        assert!(p.contains("<|plamo:tag|>context<|plamo:msg|>Beside a river."));
        assert!(p.contains("<|plamo:tag|>input<|plamo:key|>lang<|plamo:val|>en<|plamo:msg|>The bank was muddy."));
        assert!(p.ends_with("<|plamo:tag|>output<|plamo:key|>lang<|plamo:val|>ja<|plamo:key|>form<|plamo:val|>plain<|plamo:msg|>"));
    }

    #[test]
    fn test_sanitize_ruby_gloss() {
        assert_eq!(sanitize_ruby_gloss("「棚上げにする」<|plamo:tag|>", 14), "棚上げにする");
        assert_eq!(sanitize_ruby_gloss("つかの間の、短命の（文学的表現）", 14), "つかの間の");
        let long = "これは非常に長い説明文でありルビには収まらないテキストです";
        let trimmed = sanitize_ruby_gloss(long, 12);
        assert_eq!(trimmed.chars().count(), 12);
        assert!(trimmed.ends_with('…'));
    }
}
