import { useCallback, useEffect, useRef, useState } from "react";
import * as api from "../api";
import type {
  CefrLevel,
  Document,
  PipelineStats,
  RubyGloss,
  SentenceDecision,
  SpanDecision,
  SpeedMode,
  StreamEvent,
} from "../types";

function readInitialSpeedMode(): SpeedMode {
  try {
    const saved = localStorage.getItem("speed-mode");
    if (saved === "fast" || saved === "balanced" || saved === "accurate") {
      return saved;
    }
  } catch {
    // Ignore storage errors
  }
  return "balanced";
}

export interface UseRubyReaderState {
  document: Document | null;
  spanDecisions: Record<number, SpanDecision>;
  sentenceDecisions: Record<number, SentenceDecision>;
  wordGlosses: Record<number, RubyGloss>;
  sentenceGlosses: Record<number, RubyGloss>;
  knownWords: Set<string>;
  manualSentences: Set<number>;
  userLevel: CefrLevel;
  speedMode: SpeedMode;
  wordThreshold: number;
  sentenceThreshold: number;
  showSentences: boolean;
  isAnalyzing: boolean;
  scoredParagraphs: number;
  totalParagraphs: number;
  stats: PipelineStats | null;
  error: string | null;
  setUserLevel: (lvl: CefrLevel) => void;
  setSpeedMode: (mode: SpeedMode) => void;
  setWordThreshold: (th: number) => void;
  setSentenceThreshold: (th: number) => void;
  setShowSentences: (v: boolean) => void;
  startAnalysis: (text: string, startParagraph?: number) => Promise<void>;
  cancel: () => Promise<void>;
  markKnownWord: (lemma: string, known: boolean) => Promise<void>;
  retranslateSpan: (
    spanId: number,
    surface: string,
    lemma: string,
    sentence: string,
    forcePlamo: boolean
  ) => Promise<void>;
  translateSentence: (
    sentenceId: number,
    sentenceText: string,
    prevSentenceText: string | null,
    markManual?: boolean
  ) => Promise<void>;
  refreshKnownWords: () => Promise<void>;
}

export function useRubyReader(): UseRubyReaderState {
  const [document, setDocument] = useState<Document | null>(null);
  const [spanDecisions, setSpanDecisions] = useState<Record<number, SpanDecision>>({});
  const [sentenceDecisions, setSentenceDecisions] = useState<Record<number, SentenceDecision>>({});
  const [wordGlosses, setWordGlosses] = useState<Record<number, RubyGloss>>({});
  const [sentenceGlosses, setSentenceGlosses] = useState<Record<number, RubyGloss>>({});
  const [knownWords, setKnownWords] = useState<Set<string>>(new Set());
  const [manualSentences, setManualSentences] = useState<Set<number>>(new Set());

  const [userLevel, setUserLevel] = useState<CefrLevel>("B1");
  const [speedMode, setSpeedModeState] = useState<SpeedMode>(readInitialSpeedMode);
  const [wordThreshold, setWordThresholdState] = useState<number>(0.48);
  const [sentenceThreshold, setSentenceThresholdState] = useState<number>(0.52);
  const [showSentences, setShowSentencesState] = useState<boolean>(true);

  const [isAnalyzing, setIsAnalyzing] = useState<boolean>(false);
  const [scoredParagraphs, setScoredParagraphs] = useState<number>(0);
  const [totalParagraphs, setTotalParagraphs] = useState<number>(0);
  const [stats, setStats] = useState<PipelineStats | null>(null);
  const [error, setError] = useState<string | null>(null);

  const pendingOnDemandRef = useRef<Set<number>>(new Set());
  const pendingSentRef = useRef<Set<number>>(new Set());
  const scoredParaSetRef = useRef<Set<number>>(new Set());
  const runIdRef = useRef<number>(0);

  const setSpeedMode = useCallback((mode: SpeedMode) => {
    setSpeedModeState(mode);
    try {
      localStorage.setItem("speed-mode", mode);
    } catch {
      // Ignore storage errors
    }
  }, []);

  const refreshKnownWords = useCallback(async () => {
    try {
      const list = await api.listKnownWords("en");
      setKnownWords(new Set(list.map((w) => w.toLowerCase())));
    } catch {
      // Ignore in browser preview
    }
  }, []);

  useEffect(() => {
    void refreshKnownWords();
  }, [refreshKnownWords]);

  const startAnalysis = useCallback(
    async (text: string, startParagraph = 0) => {
      const trimmed = text.trim();
      if (!trimmed) return;
      runIdRef.current += 1;
      const myRun = runIdRef.current;

      setError(null);
      setIsAnalyzing(true);
      setStats(null);
      setScoredParagraphs(0);
      setTotalParagraphs(0);
      setSpanDecisions({});
      setSentenceDecisions({});
      setWordGlosses({});
      setSentenceGlosses({});
      setManualSentences(new Set());
      pendingOnDemandRef.current.clear();
      pendingSentRef.current.clear();
      scoredParaSetRef.current.clear();

      const handleEvent = (ev: StreamEvent) => {
        if (runIdRef.current !== myRun) return;
        switch (ev.type) {
          case "document_initialized":
            setDocument(ev.document);
            setTotalParagraphs(ev.document.paragraphs.length);
            break;
          case "instant_glosses_ready":
            if (ev.span_decisions.length > 0) {
              setSpanDecisions((prev) => {
                const next = { ...prev };
                for (const d of ev.span_decisions) next[d.span_id] = d;
                return next;
              });
            }
            if (ev.instant_glosses.length > 0) {
              setWordGlosses((prev) => {
                const next = { ...prev };
                for (const [sid, g] of ev.instant_glosses) next[sid] = g;
                return next;
              });
            }
            break;
          case "paragraph_scored":
            scoredParaSetRef.current.add(ev.paragraph_id);
            setScoredParagraphs(scoredParaSetRef.current.size);
            setSpanDecisions((prev) => {
              const next = { ...prev };
              for (const d of ev.span_decisions) next[d.span_id] = d;
              return next;
            });
            setSentenceDecisions((prev) => {
              const next = { ...prev };
              for (const d of ev.sentence_decisions) next[d.sentence_id] = d;
              return next;
            });
            if (ev.instant_glosses.length > 0) {
              setWordGlosses((prev) => {
                const next = { ...prev };
                for (const [sid, g] of ev.instant_glosses) next[sid] = g;
                return next;
              });
            }
            break;
          case "gloss_patched":
            setWordGlosses((prev) => ({ ...prev, [ev.span_id]: ev.gloss }));
            break;
          case "sentence_gloss_patched":
            setSentenceGlosses((prev) => ({ ...prev, [ev.sentence_id]: ev.gloss }));
            break;
          case "completed":
            setStats(ev.stats);
            setIsAnalyzing(false);
            break;
          case "cancelled":
            setIsAnalyzing(false);
            break;
        }
      };

      try {
        await api.analyzeText(
          trimmed,
          userLevel,
          wordThreshold,
          showSentences ? sentenceThreshold : 1.0,
          startParagraph,
          speedMode,
          handleEvent
        );
      } catch (e) {
        if (runIdRef.current === myRun) {
          setError(e instanceof Error ? e.message : String(e));
          setIsAnalyzing(false);
        }
      }
    },
    [userLevel, wordThreshold, sentenceThreshold, showSentences, speedMode]
  );

  const cancel = useCallback(async () => {
    await api.cancelAnalysis();
    setIsAnalyzing(false);
  }, []);

  const retranslateSpan = useCallback(
    async (
      spanId: number,
      surface: string,
      lemma: string,
      sentence: string,
      forcePlamo: boolean
    ) => {
      if (pendingOnDemandRef.current.has(spanId)) return;
      pendingOnDemandRef.current.add(spanId);
      try {
        const gloss = await api.translateSpanOnDemand(
          surface,
          lemma,
          sentence,
          userLevel,
          forcePlamo
        );
        setWordGlosses((prev) => ({ ...prev, [spanId]: gloss }));
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
      } finally {
        pendingOnDemandRef.current.delete(spanId);
      }
    },
    [userLevel]
  );

  const setWordThreshold = useCallback(
    (th: number) => {
      setWordThresholdState(th);
      if (!document || !api.isTauriRuntime()) return;
      // Lazily translate any newly exposed spans lacking a gloss yet
      for (const para of document.paragraphs) {
        for (const sent of para.sentences) {
          for (const sp of sent.spans) {
            if (!sp.is_candidate) continue;
            if (knownWords.has(sp.lemma.toLowerCase())) continue;
            const dec = spanDecisions[sp.id];
            if (
              dec &&
              dec.final_score >= th &&
              !wordGlosses[sp.id] &&
              !pendingOnDemandRef.current.has(sp.id)
            ) {
              void retranslateSpan(sp.id, sp.surface, sp.lemma, sent.text, false);
            }
          }
        }
      }
    },
    [document, knownWords, spanDecisions, wordGlosses, retranslateSpan]
  );

  const translateSentence = useCallback(
    async (
      sentenceId: number,
      sentenceText: string,
      prevSentenceText: string | null,
      markManual = false
    ) => {
      if (markManual) {
        setManualSentences((prev) => {
          const next = new Set(prev);
          next.add(sentenceId);
          return next;
        });
      }
      if (sentenceGlosses[sentenceId] || pendingSentRef.current.has(sentenceId)) {
        return;
      }
      pendingSentRef.current.add(sentenceId);
      try {
        const gloss = await api.translateSentenceOnDemand(
          sentenceText,
          prevSentenceText,
          userLevel
        );
        setSentenceGlosses((prev) => ({ ...prev, [sentenceId]: gloss }));
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
      } finally {
        pendingSentRef.current.delete(sentenceId);
      }
    },
    [sentenceGlosses, userLevel]
  );

  const triggerPendingSentences = useCallback(
    (th: number) => {
      if (!document || !api.isTauriRuntime() || th >= 0.995) return;
      for (const para of document.paragraphs) {
        let prevText: string | null = null;
        if (para.id > 0) {
          const prevPara = document.paragraphs[para.id - 1];
          prevText = prevPara?.sentences[prevPara.sentences.length - 1]?.text ?? null;
        }
        for (const sent of para.sentences) {
          const dec = sentenceDecisions[sent.id];
          if (
            dec &&
            dec.p_sentence >= th &&
            !sentenceGlosses[sent.id] &&
            !pendingSentRef.current.has(sent.id)
          ) {
            void translateSentence(sent.id, sent.text, prevText, false);
          }
          prevText = sent.text;
        }
      }
    },
    [document, sentenceDecisions, sentenceGlosses, translateSentence]
  );

  const setSentenceThreshold = useCallback(
    (th: number) => {
      setSentenceThresholdState(th);
      if (showSentences) {
        triggerPendingSentences(th);
      }
    },
    [showSentences, triggerPendingSentences]
  );

  const setShowSentences = useCallback(
    (v: boolean) => {
      setShowSentencesState(v);
      if (v) {
        triggerPendingSentences(sentenceThreshold);
      }
    },
    [sentenceThreshold, triggerPendingSentences]
  );

  const markKnownWord = useCallback(async (lemma: string, known: boolean) => {
    const key = lemma.toLowerCase();
    setKnownWords((prev) => {
      const next = new Set(prev);
      if (known) next.add(key);
      else next.delete(key);
      return next;
    });
    await api.toggleKnownWord(key, "en", known);
  }, []);

  return {
    document,
    spanDecisions,
    sentenceDecisions,
    wordGlosses,
    sentenceGlosses,
    knownWords,
    manualSentences,
    userLevel,
    speedMode,
    wordThreshold,
    sentenceThreshold,
    showSentences,
    isAnalyzing,
    scoredParagraphs,
    totalParagraphs,
    stats,
    error,
    setUserLevel,
    setSpeedMode,
    setWordThreshold,
    setSentenceThreshold,
    setShowSentences,
    startAnalysis,
    cancel,
    markKnownWord,
    retranslateSpan,
    translateSentence,
    refreshKnownWords,
  };
}
