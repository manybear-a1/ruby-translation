import React, { useId, useRef, useState } from "react";
import type {
  Document,
  PipelineStats,
  RubyGloss,
  Sentence,
  SentenceDecision,
  SpanDecision,
  TokenSpan,
} from "../types";

interface RubyReaderProps {
  document: Document;
  spanDecisions: Record<number, SpanDecision>;
  sentenceDecisions: Record<number, SentenceDecision>;
  wordGlosses: Record<number, RubyGloss>;
  sentenceGlosses: Record<number, RubyGloss>;
  knownWords: Set<string>;
  wordThreshold: number;
  sentenceThreshold: number;
  showSentences: boolean;
  manualSentences?: Set<number>;
  stats: PipelineStats | null;
  onMarkKnown: (lemma: string, known: boolean) => Promise<void>;
  onRetranslate: (
    spanId: number,
    surface: string,
    lemma: string,
    sentence: string,
    forcePlamo: boolean
  ) => Promise<void>;
  onTranslateSentence?: (
    sentenceId: number,
    sentenceText: string,
    prevSentenceText: string | null,
    markManual?: boolean
  ) => Promise<void>;
}

interface SelectedWord {
  span: TokenSpan;
  sentence: Sentence;
  prevSentenceText: string | null;
  gloss: RubyGloss | undefined;
  decision: SpanDecision | undefined;
}

function sourceLabel(src?: RubyGloss["source"]): string {
  switch (src) {
    case "Dictionary":
      return "辞書";
    case "IdiomDict":
      return "熟語";
    case "PlamoContext":
      return "PLaMo文脈訳";
    case "PlamoSentence":
      return "PLaMo文訳";
    case "Cache":
      return "キャッシュ";
    default:
      return "未訳";
  }
}

export const RubyReader: React.FC<RubyReaderProps> = ({
  document,
  spanDecisions,
  sentenceDecisions,
  wordGlosses,
  sentenceGlosses,
  knownWords,
  wordThreshold,
  sentenceThreshold,
  showSentences,
  manualSentences,
  stats,
  onMarkKnown,
  onRetranslate,
  onTranslateSentence,
}) => {
  const [selected, setSelected] = useState<SelectedWord | null>(null);
  const [retranslating, setRetranslating] = useState(false);
  const [translatingSent, setTranslatingSent] = useState(false);
  const popoverRef = useRef<HTMLDivElement | null>(null);
  const popoverId = useId();
  const anchorName = `--ruby-anchor-${popoverId.replace(/[^a-zA-Z0-9_-]/g, "")}`;

  const openPopoverFor = (
    span: TokenSpan,
    sentence: Sentence,
    prevSentenceText: string | null
  ) => {
    setSelected({
      span,
      sentence,
      prevSentenceText,
      gloss: wordGlosses[span.id],
      decision: spanDecisions[span.id],
    });
    const el = popoverRef.current;
    if (el && typeof el.showPopover === "function") {
      try {
        el.showPopover();
      } catch {
        // Ignore if already open or unsupported in test jsdom
      }
    }
  };

  const closePopover = () => {
    const el = popoverRef.current;
    if (el && typeof el.hidePopover === "function") {
      try {
        el.hidePopover();
      } catch {
        // Ignore
      }
    }
    setSelected(null);
  };

  const activeGloss = selected ? wordGlosses[selected.span.id] ?? selected.gloss : undefined;
  const activeIsKnown = selected
    ? knownWords.has(selected.span.lemma.toLowerCase())
    : false;

  return (
    <article className="reader-article">
      {document.paragraphs.map((para, pIdx) => {
        let prevSentText: string | null = null;
        if (pIdx > 0) {
          const prevPara = document.paragraphs[pIdx - 1];
          prevSentText = prevPara?.sentences[prevPara.sentences.length - 1]?.text ?? null;
        }
        return (
          <p
            key={para.id}
            className={pIdx >= 4 ? "reader-para para-deferred" : "reader-para"}
          >
            {para.sentences.map((sent) => {
              const sentDec = sentenceDecisions[sent.id];
              const sentGloss = sentenceGlosses[sent.id];
              const isManual = manualSentences?.has(sent.id) ?? false;
              const showSent =
                Boolean(sentGloss) &&
                (isManual ||
                  (showSentences && (sentDec ? sentDec.p_sentence >= sentenceThreshold : true)));
              const ctxForSent = prevSentText;
              prevSentText = sent.text;

              return (
                <span key={sent.id} className="sentence-block">
                  {sent.spans.map((sp) => {
                    if (sp.kind === "Other") {
                      return <React.Fragment key={sp.id}>{sp.surface}</React.Fragment>;
                    }

                    const isKnown = knownWords.has(sp.lemma.toLowerCase());
                    const dec = spanDecisions[sp.id];
                    const gloss = wordGlosses[sp.id];
                    const showRuby =
                      !isKnown &&
                      Boolean(gloss) &&
                      (dec ? dec.final_score >= wordThreshold : false);
                    const isSelected = selected?.span.id === sp.id;

                    return (
                      <button
                        key={sp.id}
                        type="button"
                        className={
                          isSelected
                            ? "word-btn selected"
                            : showRuby
                              ? "word-btn has-ruby"
                              : "word-btn"
                        }
                        style={
                          isSelected
                            ? ({ anchorName } as React.CSSProperties)
                            : undefined
                        }
                        onClick={() => openPopoverFor(sp, sent, ctxForSent)}
                      >
                        {showRuby && gloss ? (
                          <ruby data-src={gloss.source}>
                            {sp.surface}
                            <rt>{gloss.text}</rt>
                          </ruby>
                        ) : (
                          sp.surface
                        )}
                      </button>
                    );
                  })}
                  {showSent && sentGloss && (
                    <span className="sentence-gloss">
                      {sentDec && (
                        <span className="sentence-score">
                          難易度 {Math.round(sentDec.p_sentence * 100)}%
                        </span>
                      )}
                      {sentGloss.text}
                    </span>
                  )}
                  {" "}
                </span>
              );
            })}
          </p>
        );
      })}

      {stats && (
        <footer className="reader-stats">
          文: {stats.total_sentences} / 語: {stats.total_words} / Layaクエリ:{" "}
          {stats.laya_word_queries} ({Math.round(stats.stage2_laya_ms)}ms) / 翻訳:{" "}
          {Math.round(stats.stage3_ms)}ms (辞書 {stats.dict_hits}・PLaMo語{" "}
          {stats.plamo_word_calls}・PLaMo文 {stats.plamo_sentence_calls}・キャッシュ{" "}
          {stats.cache_hits})
        </footer>
      )}

      <div
        ref={popoverRef}
        id={popoverId}
        popover="auto"
        className="word-popover anchored-overlay"
        style={{ positionAnchor: anchorName } as React.CSSProperties}
        role="dialog"
        aria-label="単語の詳細"
      >
        {selected && (
          <div className="popover-inner">
            <div className="popover-header">
              <div>
                <strong className="popover-word">{selected.span.surface}</strong>
                <span className="popover-lemma"> ({selected.span.lemma})</span>
              </div>
              <span className="cefr-badge">{selected.span.cefr_level}</span>
            </div>

            <div className="popover-gloss-box">
              <div className="popover-main-gloss">
                {activeGloss ? activeGloss.text : "（ルビ未生成）"}
              </div>
              <div className="muted small">
                出典: {sourceLabel(activeGloss?.source)}
                {selected.decision
                  ? ` ・ 必要度スコア: ${selected.decision.final_score.toFixed(2)}`
                  : ""}
              </div>
              {activeGloss?.full_text && (
                <div className="popover-senses">{activeGloss.full_text}</div>
              )}
              {selected.span.idiom_entry && (
                <div className="popover-senses">
                  熟語: {selected.span.idiom_entry.glosses.join(" / ")}
                </div>
              )}
            </div>

            <div className="popover-actions">
              <button
                type="button"
                className="btn-secondary"
                onClick={async () => {
                  await onMarkKnown(selected.span.lemma, !activeIsKnown);
                }}
              >
                {activeIsKnown ? "既知語から外す" : "知っている（今後非表示）"}
              </button>
              <button
                type="button"
                className="btn-primary"
                disabled={retranslating}
                onClick={async () => {
                  setRetranslating(true);
                  try {
                    await onRetranslate(
                      selected.span.id,
                      selected.span.surface,
                      selected.span.lemma,
                      selected.sentence.text,
                      true
                    );
                  } finally {
                    setRetranslating(false);
                  }
                }}
              >
                {retranslating ? "翻訳中..." : "PLaMo で再翻訳"}
              </button>
              {onTranslateSentence && !sentenceGlosses[selected.sentence.id] && (
                <button
                  type="button"
                  className="btn-secondary"
                  disabled={translatingSent}
                  onClick={async () => {
                    setTranslatingSent(true);
                    try {
                      await onTranslateSentence(
                        selected.sentence.id,
                        selected.sentence.text,
                        selected.prevSentenceText,
                        true
                      );
                    } finally {
                      setTranslatingSent(false);
                    }
                  }}
                >
                  {translatingSent ? "文を翻訳中..." : "この文を訳す"}
                </button>
              )}
              <button type="button" className="btn-link" onClick={closePopover}>
                閉じる
              </button>
            </div>
          </div>
        )}
      </div>
    </article>
  );
};
