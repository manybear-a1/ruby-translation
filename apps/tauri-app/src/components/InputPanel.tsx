import React, { useEffect, useState } from "react";

const SAMPLES: { label: string; text: string }[] = [
  {
    label: "ニュース記事",
    text: `Central banks around the world are grappling with persistent inflation as supply chain bottlenecks continue to disrupt global trade. Yesterday, the committee decided to table the controversial stimulus proposal until lawmakers reach a bipartisan consensus.

Although consumer spending has remained surprisingly resilient, economists warn that prolonged monetary tightening could eventually stifle capital investment and erode household savings.`,
  },
  {
    label: "技術解説",
    text: `Modern edge inference runtimes leverage quantized neural networks to execute complex classification tasks directly on mobile devices without cloud round-trips.

By separating non-autoregressive decision heads from generative decoders, developers can circumvent latency spikes and conserve battery life. However, deploying large vocabulary embeddings on constrained hardware still requires careful memory budgeting and rigorous empirical benchmarking.`,
  },
  {
    label: "文学・エッセイ",
    text: `Beneath the pale autumn twilight, the ephemeral beauty of the courtyard garden seemed almost tangible. She paused beside the weathered stone lantern, reluctant to shatter the serene stillness that enveloped the ancient estate.

Even though years of exile had hardened her resolve, memories of bygone summers lingered like faint echoes in the cool evening breeze.`,
  },
];

interface InputPanelProps {
  initialText: string;
  onSubmit: (text: string) => void;
  onOpenFile: () => void;
  modelsReady: boolean;
  onOpenSettings: () => void;
}

export const InputPanel: React.FC<InputPanelProps> = ({
  initialText,
  onSubmit,
  onOpenFile,
  modelsReady,
  onOpenSettings,
}) => {
  const [text, setText] = useState<string>(initialText || SAMPLES[0].text);
  const [isDragging, setIsDragging] = useState(false);

  useEffect(() => {
    if (initialText.trim()) {
      setText(initialText);
    }
  }, [initialText]);

  const handleDrop = async (e: React.DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setIsDragging(false);
    const file = e.dataTransfer.files?.[0];
    if (!file) return;
    if (!/\.(txt|md|markdown)$/i.test(file.name)) return;
    const content = await file.text();
    setText(content);
  };

  return (
    <section
      className={isDragging ? "input-panel dragging" : "input-panel"}
      onDragOver={(e) => {
        e.preventDefault();
        setIsDragging(true);
      }}
      onDragLeave={() => setIsDragging(false)}
      onDrop={handleDrop}
    >
      {!modelsReady && (
        <div className="banner-warn">
          <span>
            ローカル AI モデル（Laya / PLaMo 3 Translate）が未ロードです。初回はモデル管理からダウンロードしてください。
          </span>
          <button type="button" className="btn-secondary" onClick={onOpenSettings}>
            モデル管理を開く
          </button>
        </div>
      )}

      <div className="sample-row">
        <span className="muted">サンプル文:</span>
        {SAMPLES.map((s) => (
          <button
            key={s.label}
            type="button"
            className="btn-chip"
            onClick={() => setText(s.text)}
          >
            {s.label}
          </button>
        ))}
        <button type="button" className="btn-chip" onClick={onOpenFile}>
          TXT / MD 読込
        </button>
      </div>

      <textarea
        className="text-input"
        value={text}
        onChange={(e) => setText(e.target.value)}
        placeholder="ここに英語テキストを貼り付けるか、.txt / .md ファイルをドロップしてください..."
        rows={12}
      />

      <div className="input-actions">
        <span className="muted">
          {text.trim() ? `${text.trim().split(/\s+/).length} 語` : "0 語"}
        </span>
        <button
          type="button"
          className="btn-primary"
          disabled={!text.trim()}
          onClick={() => onSubmit(text)}
        >
          ルビ訳を開始
        </button>
      </div>
    </section>
  );
};
