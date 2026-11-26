CREATE TABLE IF NOT EXISTS dict_entries (
    lemma TEXT PRIMARY KEY,
    pos TEXT NOT NULL DEFAULT '',
    sense_count INTEGER NOT NULL DEFAULT 1,
    primary_gloss TEXT NOT NULL,
    glosses_json TEXT NOT NULL,
    is_polysemous INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS word_freq (
    lemma TEXT PRIMARY KEY,
    freq_rank INTEGER NOT NULL,
    cefr_level TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS idioms (
    phrase TEXT PRIMARY KEY,
    primary_gloss TEXT NOT NULL,
    glosses_json TEXT NOT NULL,
    is_polysemous INTEGER NOT NULL DEFAULT 0,
    cefr_level TEXT NOT NULL DEFAULT 'B1'
);

CREATE TABLE IF NOT EXISTS known_words (
    lemma TEXT NOT NULL,
    lang TEXT NOT NULL,
    added_at INTEGER NOT NULL,
    PRIMARY KEY (lemma, lang)
);

CREATE TABLE IF NOT EXISTS translation_cache (
    cache_key TEXT PRIMARY KEY,
    source_lang TEXT NOT NULL,
    target_lang TEXT NOT NULL,
    source_text TEXT NOT NULL,
    context_hash TEXT NOT NULL,
    translated_text TEXT NOT NULL,
    source_kind TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_dict_lemma ON dict_entries(lemma);
CREATE INDEX IF NOT EXISTS idx_freq_lemma ON word_freq(lemma);
CREATE INDEX IF NOT EXISTS idx_idiom_phrase ON idioms(phrase);
CREATE INDEX IF NOT EXISTS idx_known_lang_lemma ON known_words(lang, lemma);
CREATE INDEX IF NOT EXISTS idx_cache_lookup ON translation_cache(source_lang, target_lang, source_text);
