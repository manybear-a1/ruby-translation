import React from "react";
import type { CefrLevel } from "../types";

interface ControlBarProps {
  activeView: "reader" | "input";
  onChangeView: (view: "reader" | "input") => void;
  onOpenFile: () => void;
  onOpenSettings: () => void;
  userLevel: CefrLevel;
  onChangeLevel: (lvl: CefrLevel) => void;
  wordThreshold: number;
  onChangeWordThreshold: (th: number) => void;
  sentenceThreshold: number;
  onChangeSentenceThreshold: (th: number) => void;
  showSentences: boolean;
  onToggleSentences: (show: boolean) => void;
  isAnalyzing: boolean;
  scoredParagraphs: number;
  totalParagraphs: number;
  onCancel: () => void;
  hasDocument: boolean;
}

export const ControlBar: React.FC<ControlBarProps> = ({
  activeView,
  onChangeView,
  onOpenFile,
  onOpenSettings,
  userLevel,
  onChangeLevel,
  wordThreshold,
  onChangeWordThreshold,
  sentenceThreshold,
  onChangeSentenceThreshold,
  showSentences,
  onToggleSentences,
  isAnalyzing,
  scoredParagraphs,
  totalParagraphs,
  onCancel,
  hasDocument,
}) => {
  // Invert slider UX: higher density % -> lower score threshold (1.00 hides C2=0.98 at 0%)
  const densityPct = Math.round(((1.0 - wordThreshold) / (1.0 - 0.15)) * 100);
  const handleDensityChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const pct = Number(e.target.value);
    const th = 1.0 - (pct / 100) * (1.0 - 0.15);
    onChangeWordThreshold(Number(th.toFixed(2)));
  };

  // Sentence translation density: 0% -> 1.00 (off), 48% -> 0.52 (hard only), 100% -> 0.00 (all)
  const sentDensityPct = Math.round((1.0 - sentenceThreshold) * 100);
  const handleSentDensityChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const pct = Number(e.target.value);
    const th = 1.0 - pct / 100;
    if (!showSentences && pct > 0) {
      onToggleSentences(true);
    }
    onChangeSentenceThreshold(Number(th.toFixed(2)));
  };

  return (
    <header className="control-bar">
      <div className="control-group">
        <span className="brand-title">ルビ訳リーダー</span>
        <div className="segmented" role="group" aria-label="表示切替">
          <button
            type="button"
            className={activeView === "input" ? "seg-btn active" : "seg-btn"}
            onClick={() => onChangeView("input")}
          >
            入力
          </button>
          <button
            type="button"
            className={activeView === "reader" ? "seg-btn active" : "seg-btn"}
            onClick={() => onChangeView("reader")}
            disabled={!hasDocument}
          >
            リーダー
          </button>
        </div>
        <button type="button" className="btn-secondary" onClick={onOpenFile}>
          ファイルを開く
        </button>
      </div>

      <div className="control-group">
        <label className="control-label">
          <span>英語レベル</span>
          <select
            value={userLevel}
            onChange={(e) => onChangeLevel(e.target.value as CefrLevel)}
            aria-label="英語レベル"
          >
            <option value="A2">初級 (A2)</option>
            <option value="B1">中級 (B1)</option>
            <option value="B2">中上級 (B2)</option>
            <option value="C1">上級 (C1)</option>
          </select>
        </label>

        <label className="control-label slider-label">
          <span>単語ルビ: {densityPct}%</span>
          <input
            type="range"
            min={0}
            max={100}
            step={5}
            value={densityPct}
            onChange={handleDensityChange}
            style={{ "--progress": `${densityPct}%` } as React.CSSProperties}
            aria-label="ルビ密度"
          />
        </label>

        <label className="checkbox-label">
          <input
            type="checkbox"
            className="chk-input"
            checked={showSentences}
            onChange={(e) => onToggleSentences(e.target.checked)}
          />
          <span>文訳</span>
        </label>

        <label className="control-label slider-label">
          <span>文訳密度: {showSentences ? `${sentDensityPct}%` : "OFF"}</span>
          <input
            type="range"
            min={0}
            max={100}
            step={5}
            value={sentDensityPct}
            onChange={handleSentDensityChange}
            style={{ "--progress": `${sentDensityPct}%` } as React.CSSProperties}
            aria-label="文訳密度"
          />
        </label>
      </div>

      <div className="control-group">
        {isAnalyzing && (
          <div className="progress-chip">
            <span>
              解析中 {scoredParagraphs}/{totalParagraphs || "?"}
            </span>
            <button type="button" className="btn-link" onClick={onCancel}>
              停止
            </button>
          </div>
        )}
        <button type="button" className="btn-secondary" onClick={onOpenSettings}>
          設定・モデル
        </button>
      </div>
    </header>
  );
};
