use crate::Storage;
use anyhow::Result;
use rusqlite::params;
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Storage {
    pub fn is_known(&self, lemma: &str, lang: &str) -> Result<bool> {
        let key = lemma.to_lowercase();
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT 1 FROM known_words WHERE lemma = ?1 AND lang = ?2 LIMIT 1",
            )?;
            let exists = stmt.exists(params![key, lang])?;
            Ok(exists)
        })
    }

    pub fn set_known(&self, lemma: &str, lang: &str, known: bool) -> Result<()> {
        let key = lemma.to_lowercase();
        self.with_conn(|conn| {
            if known {
                conn.execute(
                    "INSERT OR REPLACE INTO known_words (lemma, lang, added_at) VALUES (?1, ?2, ?3)",
                    params![key, lang, now_unix()],
                )?;
            } else {
                conn.execute(
                    "DELETE FROM known_words WHERE lemma = ?1 AND lang = ?2",
                    params![key, lang],
                )?;
            }
            Ok(())
        })
    }

    pub fn list_known(&self, lang: &str) -> Result<HashSet<String>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached("SELECT lemma FROM known_words WHERE lang = ?1")?;
            let mut rows = stmt.query(params![lang])?;
            let mut set = HashSet::new();
            while let Some(row) = rows.next()? {
                set.insert(row.get::<_, String>(0)?);
            }
            Ok(set)
        })
    }
}
