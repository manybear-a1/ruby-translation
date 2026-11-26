use crate::Storage;
use anyhow::Result;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DictEntry {
    pub lemma: String,
    pub pos: String,
    pub sense_count: usize,
    pub primary_gloss: String,
    pub glosses: Vec<String>,
    pub is_polysemous: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WordFreq {
    pub lemma: String,
    pub freq_rank: u32,
    pub cefr_level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdiomEntry {
    pub phrase: String,
    pub primary_gloss: String,
    pub glosses: Vec<String>,
    pub is_polysemous: bool,
    pub cefr_level: String,
}

impl Storage {
    pub fn lookup_word(&self, lemma: &str) -> Result<Option<DictEntry>> {
        let key = lemma.to_lowercase();
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT lemma, pos, sense_count, primary_gloss, glosses_json, is_polysemous
                 FROM dict_entries WHERE lemma = ?1",
            )?;
            let mut rows = stmt.query(params![key])?;
            if let Some(row) = rows.next()? {
                let glosses_json: String = row.get(4)?;
                let glosses: Vec<String> = serde_json::from_str(&glosses_json).unwrap_or_default();
                Ok(Some(DictEntry {
                    lemma: row.get(0)?,
                    pos: row.get(1)?,
                    sense_count: row.get::<_, i64>(2)?.max(0) as usize,
                    primary_gloss: row.get(3)?,
                    glosses,
                    is_polysemous: row.get::<_, i64>(5)? != 0,
                }))
            } else {
                Ok(None)
            }
        })
    }

    pub fn batch_lookup_words(&self, lemmas: &[String]) -> Result<HashMap<String, DictEntry>> {
        let mut out = HashMap::new();
        if lemmas.is_empty() {
            return Ok(out);
        }
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT lemma, pos, sense_count, primary_gloss, glosses_json, is_polysemous
                 FROM dict_entries WHERE lemma = ?1",
            )?;
            for lemma in lemmas {
                let key = lemma.to_lowercase();
                if out.contains_key(&key) {
                    continue;
                }
                let mut rows = stmt.query(params![key])?;
                if let Some(row) = rows.next()? {
                    let glosses_json: String = row.get(4)?;
                    let glosses: Vec<String> =
                        serde_json::from_str(&glosses_json).unwrap_or_default();
                    let entry = DictEntry {
                        lemma: row.get(0)?,
                        pos: row.get(1)?,
                        sense_count: row.get::<_, i64>(2)?.max(0) as usize,
                        primary_gloss: row.get(3)?,
                        glosses,
                        is_polysemous: row.get::<_, i64>(5)? != 0,
                    };
                    out.insert(key, entry);
                }
            }
            Ok(out)
        })
    }

    pub fn lookup_freq(&self, lemma: &str) -> Result<Option<WordFreq>> {
        let key = lemma.to_lowercase();
        self.with_conn(|conn| {
            let mut stmt = conn.prepare_cached(
                "SELECT lemma, freq_rank, cefr_level FROM word_freq WHERE lemma = ?1",
            )?;
            let mut rows = stmt.query(params![key])?;
            if let Some(row) = rows.next()? {
                Ok(Some(WordFreq {
                    lemma: row.get(0)?,
                    freq_rank: row.get::<_, i64>(1)?.max(0) as u32,
                    cefr_level: row.get(2)?,
                }))
            } else {
                Ok(None)
            }
        })
    }

    pub fn load_idiom_index(&self) -> Result<HashMap<String, IdiomEntry>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT phrase, primary_gloss, glosses_json, is_polysemous, cefr_level FROM idioms",
            )?;
            let mut rows = stmt.query([])?;
            let mut map = HashMap::new();
            while let Some(row) = rows.next()? {
                let phrase: String = row.get(0)?;
                let glosses_json: String = row.get(2)?;
                let glosses: Vec<String> = serde_json::from_str(&glosses_json).unwrap_or_default();
                map.insert(
                    phrase.to_lowercase(),
                    IdiomEntry {
                        phrase,
                        primary_gloss: row.get(1)?,
                        glosses,
                        is_polysemous: row.get::<_, i64>(3)? != 0,
                        cefr_level: row.get(4)?,
                    },
                );
            }
            Ok(map)
        })
    }

    /// Inserts a dictionary entry (useful in unit tests).
    pub fn upsert_dict_entry(&self, entry: &DictEntry) -> Result<()> {
        let glosses_json = serde_json::to_string(&entry.glosses)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO dict_entries
                 (lemma, pos, sense_count, primary_gloss, glosses_json, is_polysemous)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    entry.lemma.to_lowercase(),
                    entry.pos,
                    entry.sense_count as i64,
                    entry.primary_gloss,
                    glosses_json,
                    if entry.is_polysemous { 1 } else { 0 }
                ],
            )?;
            Ok(())
        })
    }

    pub fn upsert_word_freq(&self, freq: &WordFreq) -> Result<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO word_freq (lemma, freq_rank, cefr_level) VALUES (?1, ?2, ?3)",
                params![freq.lemma.to_lowercase(), freq.freq_rank as i64, freq.cefr_level],
            )?;
            Ok(())
        })
    }

    pub fn upsert_idiom(&self, idiom: &IdiomEntry) -> Result<()> {
        let glosses_json = serde_json::to_string(&idiom.glosses)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT OR REPLACE INTO idioms (phrase, primary_gloss, glosses_json, is_polysemous, cefr_level)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    idiom.phrase.to_lowercase(),
                    idiom.primary_gloss,
                    glosses_json,
                    if idiom.is_polysemous { 1 } else { 0 },
                    idiom.cefr_level
                ],
            )?;
            Ok(())
        })
    }

    pub fn dict_entry_count(&self) -> Result<usize> {
        self.with_conn(|conn| {
            let count: i64 =
                conn.query_row("SELECT COUNT(*) FROM dict_entries", [], |r| r.get(0))?;
            Ok(count.max(0) as usize)
        })
    }
}
