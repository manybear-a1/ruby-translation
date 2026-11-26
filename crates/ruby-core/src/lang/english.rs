use crate::lang::{LanguagePlugin, RawToken};
use crate::model::SpanKind;
use ruby_storage::dict::IdiomEntry;
use std::collections::{HashMap, HashSet};

pub struct EnglishPlugin {
    stopwords: HashSet<&'static str>,
    irregular: HashMap<&'static str, &'static str>,
    abbreviations: HashSet<&'static str>,
}

impl Default for EnglishPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl EnglishPlugin {
    pub fn new() -> Self {
        let stopwords: HashSet<&'static str> = [
            "a", "an", "the", "and", "or", "but", "if", "of", "at", "by", "for", "with", "about",
            "to", "from", "in", "out", "on", "off", "over", "under", "into", "onto", "upon", "as",
            "is", "am", "are", "was", "were", "be", "been", "being", "have", "has", "had", "do",
            "does", "did", "will", "would", "shall", "should", "can", "could", "may", "might",
            "must", "i", "me", "my", "mine", "myself", "you", "your", "yours", "yourself", "he",
            "him", "his", "himself", "she", "her", "hers", "herself", "it", "its", "itself", "we",
            "us", "our", "ours", "ourselves", "they", "them", "their", "theirs", "themselves",
            "this", "that", "these", "those", "who", "whom", "whose", "which", "what", "when",
            "where", "why", "how", "not", "no", "yes", "so", "than", "too", "very", "just", "now",
            "then", "there", "here", "up", "down", "all", "some", "any", "each", "every", "more",
            "most", "other", "such", "only", "own", "same", "also", "well", "until", "without",
            "against", "before", "after", "while", "although", "though", "since", "between",
            "through", "during", "around", "among", "toward", "towards", "within", "across",
            "along", "behind", "beneath", "beside", "beyond", "despite", "except", "inside",
            "outside", "upon", "whether", "because", "however", "therefore", "already", "always",
            "never", "often", "sometimes", "usually", "today", "tomorrow", "yesterday", "month",
            "year", "years", "week", "day", "time", "next", "last", "first", "second", "new",
            "old", "good", "great", "small", "large", "long", "high", "low", "many", "much",
            "still", "even", "almost", "like", "one", "two", "three", "make", "take", "get",
            "give", "go", "come", "see", "know", "think", "say", "tell", "use", "find", "want",
            "work", "seem", "feel", "try", "leave", "call", "keep", "let", "begin", "help",
            "talk", "turn", "start", "might", "show", "hear", "play", "move", "live", "believe",
            "bring", "happen", "write", "provide", "sit", "stand", "lose", "pay", "meet",
            "include", "continue", "set", "learn", "change", "lead", "understand", "watch",
            "follow", "stop", "create", "speak", "read", "allow", "add", "spend", "grow",
            "open", "walk", "win", "offer", "remember", "love", "consider", "appear", "buy",
            "wait", "serve", "die", "send", "expect", "build", "stay", "fall", "cut", "reach",
            "kill", "remain", "please", "check", "decide",
        ]
        .into_iter()
        .collect();

        let irregular: HashMap<&'static str, &'static str> = [
            ("am", "be"),
            ("is", "be"),
            ("are", "be"),
            ("was", "be"),
            ("were", "be"),
            ("been", "be"),
            ("being", "be"),
            ("has", "have"),
            ("had", "have"),
            ("having", "have"),
            ("does", "do"),
            ("did", "do"),
            ("done", "do"),
            ("doing", "do"),
            ("went", "go"),
            ("gone", "go"),
            ("going", "go"),
            ("took", "take"),
            ("taken", "take"),
            ("taking", "take"),
            ("ran", "run"),
            ("running", "run"),
            ("came", "come"),
            ("coming", "come"),
            ("saw", "see"),
            ("seen", "see"),
            ("knew", "know"),
            ("known", "know"),
            ("gave", "give"),
            ("given", "give"),
            ("got", "get"),
            ("gotten", "get"),
            ("made", "make"),
            ("said", "say"),
            ("told", "tell"),
            ("thought", "think"),
            ("brought", "bring"),
            ("bought", "buy"),
            ("caught", "catch"),
            ("taught", "teach"),
            ("fought", "fight"),
            ("found", "find"),
            ("held", "hold"),
            ("kept", "keep"),
            ("left", "leave"),
            ("felt", "feel"),
            ("fell", "fall"),
            ("fallen", "fall"),
            ("bore", "bear"),
            ("borne", "bear"),
            ("born", "bear"),
            ("broke", "break"),
            ("broken", "break"),
            ("spoke", "speak"),
            ("spoken", "speak"),
            ("wrote", "write"),
            ("written", "write"),
            ("chose", "choose"),
            ("chosen", "choose"),
            ("drove", "drive"),
            ("driven", "drive"),
            ("rose", "rise"),
            ("risen", "rise"),
            ("struck", "strike"),
            ("stricken", "strike"),
            ("built", "build"),
            ("sent", "send"),
            ("spent", "spend"),
            ("lost", "lose"),
            ("won", "win"),
            ("met", "meet"),
            ("led", "lead"),
            ("stood", "stand"),
            ("understood", "understand"),
            ("began", "begin"),
            ("begun", "begin"),
            ("grew", "grow"),
            ("grown", "grow"),
            ("drew", "draw"),
            ("drawn", "draw"),
            ("threw", "throw"),
            ("thrown", "throw"),
            ("wore", "wear"),
            ("worn", "wear"),
            ("children", "child"),
            ("men", "man"),
            ("women", "woman"),
            ("people", "person"),
            ("mice", "mouse"),
            ("teeth", "tooth"),
            ("feet", "foot"),
            ("geese", "goose"),
            ("phenomena", "phenomenon"),
            ("criteria", "criterion"),
            ("analyses", "analysis"),
            ("crises", "crisis"),
            ("theses", "thesis"),
            ("hypotheses", "hypothesis"),
            ("indices", "index"),
            ("matrices", "matrix"),
            ("better", "good"),
            ("best", "good"),
            ("worse", "bad"),
            ("worst", "bad"),
        ]
        .into_iter()
        .collect();

        let abbreviations: HashSet<&'static str> = [
            "mr.", "mrs.", "ms.", "dr.", "prof.", "sr.", "jr.", "vs.", "etc.", "e.g.", "i.e.",
            "u.s.", "u.k.", "inc.", "ltd.", "corp.", "fig.", "no.", "vol.", "st.", "al.",
        ]
        .into_iter()
        .collect();

        Self {
            stopwords,
            irregular,
            abbreviations,
        }
    }

    fn ends_with_abbreviation(&self, prefix: &str) -> bool {
        let trimmed = prefix.trim_end();
        let start = trimmed
            .rfind(|c: char| c.is_whitespace() || c == '(' || c == '"')
            .map(|i| i + 1)
            .unwrap_or(0);
        let tail = trimmed[start..].to_ascii_lowercase();
        if self.abbreviations.contains(tail.as_str()) {
            return true;
        }
        // Single uppercase initial like "J."
        if tail.len() == 2 && tail.ends_with('.') && tail.as_bytes()[0].is_ascii_alphabetic() {
            return true;
        }
        false
    }
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '\'' || c == '-'
}

impl LanguagePlugin for EnglishPlugin {
    fn lang_code(&self) -> &str {
        "en"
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
        let mut ranges = Vec::new();
        let bytes = paragraph.as_bytes();
        let mut sent_start = 0usize;
        let mut i = 0usize;

        while i < bytes.len() {
            let ch = paragraph[i..].chars().next().unwrap();
            let ch_len = ch.len_utf8();
            if ch == '.' || ch == '!' || ch == '?' {
                let next_idx = i + ch_len;
                // Check decimals like 3.14
                let prev_digit = i > 0 && bytes[i - 1].is_ascii_digit();
                let next_digit = next_idx < bytes.len() && bytes[next_idx].is_ascii_digit();
                if ch == '.' && prev_digit && next_digit {
                    i = next_idx;
                    continue;
                }
                // Consume trailing closing quotes/parens and repeated punctuation
                let mut end = next_idx;
                while end < bytes.len() {
                    let c2 = paragraph[end..].chars().next().unwrap();
                    if matches!(c2, '.' | '!' | '?' | '"' | '\'' | ')' | ']' | '”' | '’') {
                        end += c2.len_utf8();
                    } else {
                        break;
                    }
                }
                let is_boundary = end >= bytes.len() || bytes[end].is_ascii_whitespace();
                if is_boundary {
                    if ch == '.' && self.ends_with_abbreviation(&paragraph[sent_start..next_idx]) {
                        i = end;
                        continue;
                    }
                    let slice = &paragraph[sent_start..end];
                    let lead_ws = slice.len() - slice.trim_start().len();
                    let s = sent_start + lead_ws;
                    if end > s {
                        ranges.push((s, end));
                    }
                    // Advance sent_start past whitespace
                    sent_start = end;
                    while sent_start < bytes.len() && bytes[sent_start].is_ascii_whitespace() {
                        sent_start += 1;
                    }
                    i = sent_start;
                    continue;
                }
            }
            i += ch_len;
        }

        if sent_start < paragraph.len() {
            let tail = paragraph[sent_start..].trim();
            if !tail.is_empty() {
                let lead_ws = paragraph[sent_start..].len() - paragraph[sent_start..].trim_start().len();
                let s = sent_start + lead_ws;
                let e = s + tail.len();
                ranges.push((s, e));
            }
        }

        ranges
    }

    fn tokenize_with_idioms(
        &self,
        sentence: &str,
        idioms: &HashMap<String, IdiomEntry>,
    ) -> Vec<RawToken> {
        let mut base_tokens = Vec::new();
        let mut idx = 0usize;
        let len = sentence.len();

        while idx < len {
            let c = sentence[idx..].chars().next().unwrap();
            if c.is_ascii_alphabetic() {
                let start = idx;
                idx += c.len_utf8();
                while idx < len {
                    let nc = sentence[idx..].chars().next().unwrap();
                    if is_word_char(nc) {
                        idx += nc.len_utf8();
                    } else {
                        break;
                    }
                }
                // Trim trailing apostrophes/hyphens back into Other
                let mut end = idx;
                while end > start {
                    let last = sentence[start..end].chars().next_back().unwrap();
                    if last == '\'' || last == '-' {
                        end -= last.len_utf8();
                    } else {
                        break;
                    }
                }
                idx = end;
                let surface = sentence[start..end].to_string();
                let lemma = self.lemmatize(&surface);
                base_tokens.push(RawToken {
                    start,
                    end,
                    surface,
                    lemma,
                    kind: SpanKind::Word,
                    idiom_entry: None,
                });
            } else {
                let start = idx;
                idx += c.len_utf8();
                while idx < len {
                    let nc = sentence[idx..].chars().next().unwrap();
                    if nc.is_ascii_alphabetic() {
                        break;
                    }
                    idx += nc.len_utf8();
                }
                base_tokens.push(RawToken {
                    start,
                    end: idx,
                    surface: sentence[start..idx].to_string(),
                    lemma: String::new(),
                    kind: SpanKind::Other,
                    idiom_entry: None,
                });
            }
        }

        if idioms.is_empty() {
            return base_tokens;
        }

        // Longest-match multi-word idiom merging across word tokens separated by single ASCII spaces
        let mut merged = Vec::with_capacity(base_tokens.len());
        let mut i = 0usize;
        while i < base_tokens.len() {
            if base_tokens[i].kind != SpanKind::Word {
                merged.push(base_tokens[i].clone());
                i += 1;
                continue;
            }

            let mut matched: Option<(usize, IdiomEntry)> = None;
            // Collect up to 5 consecutive words separated only by whitespace
            let mut word_indices = vec![i];
            let mut cursor = i + 1;
            while cursor + 1 < base_tokens.len() && word_indices.len() < 5 {
                let sep = &base_tokens[cursor];
                let nxt = &base_tokens[cursor + 1];
                if sep.kind == SpanKind::Other
                    && sep.surface.chars().all(|c| c.is_ascii_whitespace())
                    && nxt.kind == SpanKind::Word
                {
                    word_indices.push(cursor + 1);
                    cursor += 2;
                } else {
                    break;
                }
            }

            if word_indices.len() >= 2 {
                for count in (2..=word_indices.len()).rev() {
                    let slice_indices = &word_indices[..count];
                    // Try lemmatized head + surface tail, AND all-lemmatized
                    let all_surface: String = slice_indices
                        .iter()
                        .map(|&wi| base_tokens[wi].surface.to_ascii_lowercase())
                        .collect::<Vec<_>>()
                        .join(" ");
                    let head_lemma: String = slice_indices
                        .iter()
                        .enumerate()
                        .map(|(pos, &wi)| {
                            if pos == 0 {
                                base_tokens[wi].lemma.clone()
                            } else {
                                base_tokens[wi].surface.to_ascii_lowercase()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" ");

                    if let Some(entry) = idioms
                        .get(&all_surface)
                        .or_else(|| idioms.get(&head_lemma))
                    {
                        matched = Some((slice_indices[count - 1], entry.clone()));
                        break;
                    }
                }
            }

            if let Some((last_idx, entry)) = matched {
                let start = base_tokens[i].start;
                let end = base_tokens[last_idx].end;
                merged.push(RawToken {
                    start,
                    end,
                    surface: sentence[start..end].to_string(),
                    lemma: entry.phrase.clone(),
                    kind: SpanKind::Idiom,
                    idiom_entry: Some(entry),
                });
                i = last_idx + 1;
            } else {
                merged.push(base_tokens[i].clone());
                i += 1;
            }
        }

        merged
    }

    fn lemmatize(&self, surface: &str) -> String {
        let lower = surface.to_ascii_lowercase();
        let stripped = lower
            .strip_suffix("'s")
            .or_else(|| lower.strip_suffix("’s"))
            .unwrap_or(&lower);

        if let Some(&base) = self.irregular.get(stripped) {
            return base.to_string();
        }
        if stripped.len() <= 3 {
            return stripped.to_string();
        }
        if let Some(stem) = stripped.strip_suffix("ies") {
            if stem.len() >= 2 {
                return format!("{stem}y");
            }
        }
        if let Some(stem) = stripped.strip_suffix("ied") {
            if stem.len() >= 2 {
                return format!("{stem}y");
            }
        }
        if let Some(stem) = stripped.strip_suffix("ing") {
            if stem.len() >= 3 {
                let b = stem.as_bytes();
                if b.len() >= 2 && b[b.len() - 1] == b[b.len() - 2] {
                    return stem[..stem.len() - 1].to_string();
                }
                return stem.to_string();
            }
        }
        if let Some(stem) = stripped.strip_suffix("ed") {
            if stem.len() >= 3 {
                let b = stem.as_bytes();
                if b.len() >= 2 && b[b.len() - 1] == b[b.len() - 2] {
                    return stem[..stem.len() - 1].to_string();
                }
                return stem.to_string();
            }
        }
        if let Some(stem) = stripped.strip_suffix("es") {
            if stem.ends_with("sh")
                || stem.ends_with("ch")
                || stem.ends_with('x')
                || stem.ends_with('z')
                || stem.ends_with('s')
            {
                return stem.to_string();
            }
        }
        if let Some(stem) = stripped.strip_suffix('s') {
            if !stripped.ends_with("ss") && !stripped.ends_with("us") && !stripped.ends_with("is") {
                return stem.to_string();
            }
        }
        stripped.to_string()
    }

    fn is_stopword(&self, lemma: &str) -> bool {
        self.stopwords.contains(lemma.to_ascii_lowercase().as_str())
    }
}
