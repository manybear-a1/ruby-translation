use crate::Storage;
use anyhow::Result;
use rusqlite::params;
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn compute_context_hash(context: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(context.as_bytes());
    format!("{:x}", hasher.finalize())
}

pub fn compute_cache_key(
    source_lang: &str,
    target_lang: &str,
    source_text: &str,
    context_hash: &str,
    kind: &str,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(source_lang.as_bytes());
    hasher.update(b"|");
    hasher.update(target_lang.as_bytes());
    hasher.update(b"|");
    hasher.update(kind.as_bytes());
    hasher.update(b"|");
    hasher.update(source_text.as_bytes());
    hasher.update(b"|");
    hasher.update(context_hash.as_bytes());
    format!("{:x}", hasher.finalize())
}

#[derive(Debug, Clone)]
pub struct CachedTranslation {
    pub translated_text: String,
    pub source_kind: String,
}

impl Storage {
    pub fn get_cached(
        &self,
        source_lang: &str,
        target_lang: &str,
        source_text: &str,
        context_hash: &str,
        kind: &str,
    ) -> Result<Option<CachedTranslation>> {
        let key = compute_cache_key(source_lang, target_lang, source_text, context_hash, kind);
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT translated_text, source_kind FROM translation_cache WHERE cache_key = ?1",
            )?;
            let mut rows = stmt.query(params![key])?;
            if let Some(row) = rows.next()? {
                Ok(Some(CachedTranslation {
                    translated_text: row.get(0)?,
                    source_kind: row.get(1)?,
                }))
            } else {
                Ok(None)
            }
        })
    }

    pub fn put_cached(
        &self,
        source_lang: &str,
        target_lang: &str,
        source_text: &str,
        context_hash: &str,
        kind: &str,
        translated_text: &str,
        source_kind: &str,
    ) -> Result<()> {
        let key = compute_cache_key(source_lang, target_lang, source_text, context_hash, kind);
        self.with_conn(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO translation_cache
                 (cache_key, source_lang, target_lang, source_text, context_hash, translated_text, source_kind, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    key,
                    source_lang,
                    target_lang,
                    source_text,
                    context_hash,
                    translated_text,
                    source_kind,
                    now_unix()
                ],
            )?;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dict::{DictEntry, IdiomEntry, WordFreq};

    #[test]
    fn test_dict_known_and_cache_roundtrip() {
        let store = Storage::open_in_memory().unwrap();
        store
            .upsert_dict_entry(&DictEntry {
                lemma: "ephemeral".into(),
                pos: "adj".into(),
                sense_count: 2,
                primary_gloss: "短命の".into(),
                glosses: vec!["短命の".into(), "はかない".into()],
                is_polysemous: true,
            })
            .unwrap();
        store
            .upsert_word_freq(&WordFreq {
                lemma: "ephemeral".into(),
                freq_rank: 18000,
                cefr_level: "C1".into(),
            })
            .unwrap();
        store
            .upsert_idiom(&IdiomEntry {
                phrase: "take for granted".into(),
                primary_gloss: "当然と思う".into(),
                glosses: vec!["当然と思う".into()],
                is_polysemous: false,
                cefr_level: "B1".into(),
            })
            .unwrap();

        let entry = store.lookup_word("Ephemeral").unwrap().unwrap();
        assert_eq!(entry.primary_gloss, "短命の");
        assert!(entry.is_polysemous);
        assert_eq!(store.lookup_freq("ephemeral").unwrap().unwrap().cefr_level, "C1");
        assert!(store.load_idiom_index().unwrap().contains_key("take for granted"));

        assert!(!store.is_known("ephemeral", "en").unwrap());
        store.set_known("Ephemeral", "en", true).unwrap();
        assert!(store.is_known("ephemeral", "en").unwrap());
        assert!(store.list_known("en").unwrap().contains("ephemeral"));
        store.set_known("ephemeral", "en", false).unwrap();
        assert!(!store.is_known("ephemeral", "en").unwrap());

        let ctx_hash = compute_context_hash("An ephemeral moment in life.");
        assert!(store
            .get_cached("en", "ja", "ephemeral", &ctx_hash, "word")
            .unwrap()
            .is_none());
        store
            .put_cached("en", "ja", "ephemeral", &ctx_hash, "word", "つかの間の", "plamo")
            .unwrap();
        let cached = store
            .get_cached("en", "ja", "ephemeral", &ctx_hash, "word")
            .unwrap()
            .unwrap();
        assert_eq!(cached.translated_text, "つかの間の");
        assert_eq!(cached.source_kind, "plamo");
    }
}
