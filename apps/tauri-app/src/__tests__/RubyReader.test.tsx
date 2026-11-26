import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { RubyReader } from "../components/RubyReader";
import type { Document, RubyGloss, SentenceDecision, SpanDecision } from "../types";

const sampleDoc: Document = {
  source_lang: "en",
  target_lang: "ja",
  raw_text: "The ephemeral beauty faded.",
  paragraphs: [
    {
      id: 0,
      start: 0,
      end: 27,
      text: "The ephemeral beauty faded.",
      sentences: [
        {
          id: 0,
          start: 0,
          end: 27,
          text: "The ephemeral beauty faded.",
          spans: [
            {
              id: 0,
              start: 0,
              end: 3,
              surface: "The",
              lemma: "the",
              kind: "Word",
              dict_entry: null,
              idiom_entry: null,
              cefr_level: "A1",
              freq_difficulty: 0.05,
              is_stopword: true,
              is_known: false,
              is_candidate: false,
            },
            {
              id: 1,
              start: 3,
              end: 4,
              surface: " ",
              lemma: "",
              kind: "Other",
              dict_entry: null,
              idiom_entry: null,
              cefr_level: "A1",
              freq_difficulty: 0,
              is_stopword: true,
              is_known: false,
              is_candidate: false,
            },
            {
              id: 2,
              start: 4,
              end: 13,
              surface: "ephemeral",
              lemma: "ephemeral",
              kind: "Word",
              dict_entry: null,
              idiom_entry: null,
              cefr_level: "C1",
              freq_difficulty: 0.9,
              is_stopword: false,
              is_known: false,
              is_candidate: true,
            },
            {
              id: 3,
              start: 13,
              end: 27,
              surface: " beauty faded.",
              lemma: "",
              kind: "Other",
              dict_entry: null,
              idiom_entry: null,
              cefr_level: "A1",
              freq_difficulty: 0,
              is_stopword: true,
              is_known: false,
              is_candidate: false,
            },
          ],
        },
      ],
    },
  ],
};

const spanDecisions: Record<number, SpanDecision> = {
  2: { span_id: 2, p_ruby: 0.95, p_non_basic_sense: 0.0, final_score: 0.88 },
};
const sentenceDecisions: Record<number, SentenceDecision> = {
  0: { sentence_id: 0, p_sentence: 0.72, rubric_score: 2.0 },
};
const wordGlosses: Record<number, RubyGloss> = {
  2: { text: "儚い", full_text: "短命の / はかない", source: "PlamoContext" },
};
const sentenceGlosses: Record<number, RubyGloss> = {
  0: { text: "その儚い美しさは消え去った。", full_text: null, source: "PlamoSentence" },
};

describe("RubyReader", () => {
  it("renders word ruby and interlinear sentence gloss and toggles cleanly", async () => {
    const onMarkKnown = vi.fn().mockResolvedValue(undefined);
    const onRetranslate = vi.fn().mockResolvedValue(undefined);

    const { rerender } = render(
      <RubyReader
        document={sampleDoc}
        spanDecisions={spanDecisions}
        sentenceDecisions={sentenceDecisions}
        wordGlosses={wordGlosses}
        sentenceGlosses={sentenceGlosses}
        knownWords={new Set()}
        wordThreshold={0.5}
        sentenceThreshold={0.48}
        showSentences={true}
        stats={null}
        onMarkKnown={onMarkKnown}
        onRetranslate={onRetranslate}
      />
    );

    expect(screen.getByText("儚い")).toBeTruthy();
    expect(screen.getByText("その儚い美しさは消え去った。")).toBeTruthy();

    // Density threshold raised above 0.88 hides ruby in 0ms
    rerender(
      <RubyReader
        document={sampleDoc}
        spanDecisions={spanDecisions}
        sentenceDecisions={sentenceDecisions}
        wordGlosses={wordGlosses}
        sentenceGlosses={sentenceGlosses}
        knownWords={new Set()}
        wordThreshold={0.92}
        sentenceThreshold={0.48}
        showSentences={false}
        stats={null}
        onMarkKnown={onMarkKnown}
        onRetranslate={onRetranslate}
      />
    );

    expect(screen.queryByText("儚い")).toBeNull();
    expect(screen.queryByText("その儚い美しさは消え去った。")).toBeNull();

    // Click word to open details and mark as known
    fireEvent.click(screen.getByText("ephemeral"));
    fireEvent.click(screen.getByText("知っている（今後非表示）"));
    expect(onMarkKnown).toHaveBeenCalledWith("ephemeral", true);
  });

  it("filters sentence translations selectively by difficulty threshold", () => {
    const twoSentDoc: Document = {
      source_lang: "en",
      target_lang: "ja",
      raw_text: "I ran home. The ephemeral beauty faded.",
      paragraphs: [
        {
          id: 0,
          start: 0,
          end: 39,
          text: "I ran home. The ephemeral beauty faded.",
          sentences: [
            {
              id: 0,
              start: 0,
              end: 11,
              text: "I ran home.",
              spans: [
                {
                  id: 100,
                  start: 0,
                  end: 11,
                  surface: "I ran home.",
                  lemma: "",
                  kind: "Other",
                  dict_entry: null,
                  idiom_entry: null,
                  cefr_level: "A1",
                  freq_difficulty: 0,
                  is_stopword: true,
                  is_known: false,
                  is_candidate: false,
                },
              ],
            },
            sampleDoc.paragraphs[0].sentences[0],
          ],
        },
      ],
    };
    const decs: Record<number, SentenceDecision> = {
      0: { sentence_id: 0, p_sentence: 0.22, rubric_score: 0.3 },
      ...sentenceDecisions,
    };
    decs[0] = { sentence_id: 0, p_sentence: 0.22, rubric_score: 0.3 };
    const twoSentDocFixed: Document = {
      ...twoSentDoc,
      paragraphs: [
        {
          ...twoSentDoc.paragraphs[0],
          sentences: [
            twoSentDoc.paragraphs[0].sentences[0],
            { ...sampleDoc.paragraphs[0].sentences[0], id: 1 },
          ],
        },
      ],
    };
    const decsFixed: Record<number, SentenceDecision> = {
      0: { sentence_id: 0, p_sentence: 0.22, rubric_score: 0.3 },
      1: { sentence_id: 1, p_sentence: 0.78, rubric_score: 2.2 },
    };
    const glossesFixed: Record<number, RubyGloss> = {
      0: { text: "私は家に走った。", full_text: null, source: "PlamoSentence" },
      1: { text: "その儚い美しさは消え去った。", full_text: null, source: "PlamoSentence" },
    };

    const { rerender } = render(
      <RubyReader
        document={twoSentDocFixed}
        spanDecisions={spanDecisions}
        sentenceDecisions={decsFixed}
        wordGlosses={wordGlosses}
        sentenceGlosses={glossesFixed}
        knownWords={new Set()}
        wordThreshold={0.48}
        sentenceThreshold={0.52}
        showSentences={true}
        stats={null}
        onMarkKnown={vi.fn()}
        onRetranslate={vi.fn()}
      />
    );

    expect(screen.queryByText("私は家に走った。")).toBeNull();
    expect(screen.getByText("その儚い美しさは消え去った。")).toBeTruthy();

    rerender(
      <RubyReader
        document={twoSentDocFixed}
        spanDecisions={spanDecisions}
        sentenceDecisions={decsFixed}
        wordGlosses={wordGlosses}
        sentenceGlosses={glossesFixed}
        knownWords={new Set()}
        wordThreshold={0.48}
        sentenceThreshold={0.20}
        showSentences={true}
        stats={null}
        onMarkKnown={vi.fn()}
        onRetranslate={vi.fn()}
      />
    );

    expect(screen.getByText("私は家に走った。")).toBeTruthy();
    expect(screen.getByText("その儚い美しさは消え去った。")).toBeTruthy();
  });
});
