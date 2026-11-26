export type CefrLevel = "A1" | "A2" | "B1" | "B2" | "C1" | "C2";
export type SpeedMode = "fast" | "balanced" | "accurate";
export type SpanKind = "Word" | "Idiom" | "Other";
export type GlossSource =
  | "Dictionary"
  | "IdiomDict"
  | "LayaWsd"
  | "PlamoContext"
  | "PlamoSentence"
  | "Cache";

export interface DictEntry {
  lemma: string;
  pos: string;
  sense_count: number;
  primary_gloss: string;
  glosses: string[];
  is_polysemous: boolean;
}

export interface IdiomEntry {
  phrase: string;
  primary_gloss: string;
  glosses: string[];
  is_polysemous: boolean;
  cefr_level: string;
}

export interface TokenSpan {
  id: number;
  start: number;
  end: number;
  surface: string;
  lemma: string;
  kind: SpanKind;
  dict_entry: DictEntry | null;
  idiom_entry: IdiomEntry | null;
  cefr_level: CefrLevel;
  freq_difficulty: number;
  is_stopword: boolean;
  is_known: boolean;
  is_candidate: boolean;
}

export interface Sentence {
  id: number;
  start: number;
  end: number;
  text: string;
  spans: TokenSpan[];
}

export interface Paragraph {
  id: number;
  start: number;
  end: number;
  text: string;
  sentences: Sentence[];
}

export interface Document {
  source_lang: string;
  target_lang: string;
  raw_text: string;
  paragraphs: Paragraph[];
}

export interface SpanDecision {
  span_id: number;
  p_ruby: number;
  p_non_basic_sense: number;
  final_score: number;
}

export interface SentenceDecision {
  sentence_id: number;
  p_sentence: number;
  rubric_score: number;
}

export interface RubyGloss {
  text: string;
  full_text: string | null;
  source: GlossSource;
}

export interface PipelineStats {
  total_sentences: number;
  total_words: number;
  candidate_count: number;
  laya_word_queries: number;
  stage1_ms: number;
  stage2_laya_ms: number;
  stage3_ms: number;
  dict_hits: number;
  wsd_hits: number;
  plamo_word_calls: number;
  plamo_sentence_calls: number;
  cache_hits: number;
}

export type StreamEvent =
  | { type: "document_initialized"; document: Document }
  | {
      type: "instant_glosses_ready";
      span_decisions: SpanDecision[];
      instant_glosses: [number, RubyGloss][];
    }
  | {
      type: "paragraph_scored";
      paragraph_id: number;
      span_decisions: SpanDecision[];
      sentence_decisions: SentenceDecision[];
      instant_glosses: [number, RubyGloss][];
    }
  | { type: "gloss_patched"; paragraph_id: number; span_id: number; gloss: RubyGloss }
  | {
      type: "sentence_gloss_patched";
      paragraph_id: number;
      sentence_id: number;
      gloss: RubyGloss;
    }
  | { type: "completed"; stats: PipelineStats }
  | { type: "cancelled" };

export interface ModelInfo {
  id: string;
  name: string;
  kind: "decision" | "translation";
  size_mb: number;
  description: string;
  installed: boolean;
  active: boolean;
  local_path: string | null;
}

export interface DownloadProgress {
  model_id: string;
  file_name: string;
  downloaded_bytes: number;
  total_bytes: number | null;
  done: boolean;
}

export interface AppStatus {
  laya_ready: boolean;
  plamo_ready: boolean;
  active_plamo_model: string;
  memory_saver: boolean;
  default_speed_mode: SpeedMode;
  dict_entries: number;
  models: ModelInfo[];
}
