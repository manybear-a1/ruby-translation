import React, { useEffect, useId, useRef, useState } from "react";
import * as api from "../api";
import type { AppStatus, DownloadProgress, SpeedMode } from "../types";

export type ThemeChoice = "system" | "light" | "dark" | "sepia";

interface SettingsDialogProps {
  open: boolean;
  onClose: () => void;
  appStatus: AppStatus | null;
  onRefreshStatus: () => Promise<void>;
  knownWords: string[];
  onRemoveKnownWord: (lemma: string) => Promise<void>;
  speedMode: SpeedMode;
  onChangeSpeedMode: (mode: SpeedMode) => void;
  fontSize: number;
  onChangeFontSize: (px: number) => void;
  theme: ThemeChoice;
  onChangeTheme: (t: ThemeChoice) => void;
}

export const SettingsDialog: React.FC<SettingsDialogProps> = ({
  open,
  onClose,
  appStatus,
  onRefreshStatus,
  knownWords,
  onRemoveKnownWord,
  speedMode,
  onChangeSpeedMode,
  fontSize,
  onChangeFontSize,
  theme,
  onChangeTheme,
}) => {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const titleId = useId();
  const [dlProgress, setDlProgress] = useState<Record<string, DownloadProgress>>({});
  const [dlError, setDlError] = useState<string | null>(null);
  const [busyModel, setBusyModel] = useState<string | null>(null);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    if (open && !dialog.open) {
      if (typeof dialog.showModal === "function") {
        dialog.showModal();
      } else {
        dialog.setAttribute("open", "");
      }
    } else if (!open && dialog.open) {
      if (typeof dialog.close === "function") {
        dialog.close();
      } else {
        dialog.removeAttribute("open");
      }
    }
  }, [open]);

  // Mandatory fallback for browsers without <dialog closedby="any">
  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    const handleClose = () => onClose();
    dialog.addEventListener("close", handleClose);

    let cleanupClick: (() => void) | undefined;
    if (!("closedBy" in HTMLDialogElement.prototype)) {
      const onClick = (event: MouseEvent) => {
        if (event.target !== dialog) return;
        const rect = dialog.getBoundingClientRect();
        const inside =
          rect.top <= event.clientY &&
          event.clientY <= rect.top + rect.height &&
          rect.left <= event.clientX &&
          event.clientX <= rect.left + rect.width;
        if (!inside && typeof dialog.close === "function") {
          dialog.close();
        }
      };
      dialog.addEventListener("click", onClick);
      cleanupClick = () => dialog.removeEventListener("click", onClick);
    }

    return () => {
      dialog.removeEventListener("close", handleClose);
      cleanupClick?.();
    };
  }, [onClose]);

  const handleDownload = async (modelId: string) => {
    setDlError(null);
    setBusyModel(modelId);
    try {
      await api.downloadModel(modelId, (p) => {
        setDlProgress((prev) => ({ ...prev, [modelId]: p }));
      });
      await onRefreshStatus();
    } catch (e) {
      setDlError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyModel(null);
    }
  };

  return (
    <dialog
      ref={dialogRef}
      className="settings-dialog"
      aria-labelledby={titleId}
      {...({ closedby: "any" } as Record<string, string>)}
    >
      <div className="dialog-header">
        <h2 id={titleId}>設定・ローカル AI モデル管理</h2>
        <button
          type="button"
          className="btn-secondary"
          onClick={() => {
            if (typeof dialogRef.current?.close === "function") {
              dialogRef.current.close();
            } else {
              onClose();
            }
          }}
        >
          閉じる
        </button>
      </div>

      <div className="dialog-body">
        <section className="settings-section">
          <h3>モデル管理（完全オンデバイス・オフライン推論）</h3>
          <p className="muted small">
            PLaMo 3 Translate は PLaMo Community License（個人・非商用無償）で提供されています。
            {appStatus && (
              <>
                {" "}
                / 辞書 DB: {appStatus.dict_entries.toLocaleString()} 語
              </>
            )}
          </p>
          {dlError && <div className="banner-warn">{dlError}</div>}

          <div className="model-list">
            {(appStatus?.models ?? []).map((m) => {
              const prog = dlProgress[m.id];
              const pct =
                prog && prog.total_bytes
                  ? Math.round((prog.downloaded_bytes / prog.total_bytes) * 100)
                  : null;
              return (
                <div key={m.id} className="model-card">
                  <div className="model-meta">
                    <div>
                      <strong>{m.name}</strong>{" "}
                      <span className="cefr-badge">{m.size_mb} MB</span>
                      {m.installed ? (
                        <span className="status-ok">導入済み</span>
                      ) : (
                        <span className="status-missing">未導入</span>
                      )}
                    </div>
                    <div className="muted small">{m.description}</div>
                    {prog && !prog.done && (
                      <div className="dl-progress">
                        <progress value={pct ?? undefined} max={100}>
                          {pct ?? 0}%
                        </progress>
                        <span className="small muted">
                          {prog.file_name}:{" "}
                          {(prog.downloaded_bytes / (1024 * 1024)).toFixed(1)} MB
                          {prog.total_bytes
                            ? ` / ${(prog.total_bytes / (1024 * 1024)).toFixed(1)} MB (${pct}%)`
                            : ""}
                        </span>
                      </div>
                    )}
                  </div>
                  <div className="model-actions">
                    {!m.installed && (
                      <button
                        type="button"
                        className="btn-primary"
                        disabled={busyModel !== null}
                        onClick={() => handleDownload(m.id)}
                      >
                        {busyModel === m.id ? "DL中..." : "ダウンロード"}
                      </button>
                    )}
                    {m.kind === "translation" && m.installed && (
                      <label className="radio-label">
                        <input
                          type="radio"
                          name="active-plamo"
                          checked={m.active}
                          onChange={async () => {
                            await api.selectPlamoModel(m.id);
                            await onRefreshStatus();
                          }}
                        />
                        <span>使用中</span>
                      </label>
                    )}
                  </div>
                </div>
              );
            })}
          </div>

          <label className="checkbox-label" style={{ marginTop: "12px" }}>
            <input
              type="checkbox"
              checked={appStatus?.memory_saver ?? false}
              onChange={async (e) => {
                await api.setMemorySaver(e.target.checked);
                await onRefreshStatus();
              }}
            />
            <span>メモリ節約モード（90秒アイドル後にモデルを自動解放して RAM を節約）</span>
          </label>

          <fieldset className="theme-fieldset" style={{ marginTop: "12px" }}>
            <legend>推論速度モード</legend>
            {(
              [
                ["fast", "高速（スマホ推奨）"],
                ["balanced", "バランス"],
                ["accurate", "高精度"],
              ] as const
            ).map(([val, lbl]) => (
              <label key={val} className="radio-label">
                <input
                  type="radio"
                  name="speed-mode"
                  value={val}
                  checked={speedMode === val}
                  onChange={() => onChangeSpeedMode(val)}
                />
                <span>{lbl}</span>
              </label>
            ))}
          </fieldset>
        </section>

        <section className="settings-section">
          <h3>表示設定</h3>
          <div className="display-controls">
            <fieldset className="theme-fieldset">
              <legend>カラーテーマ</legend>
              {(
                [
                  ["system", "システム設定"],
                  ["light", "ライト"],
                  ["dark", "ダーク"],
                  ["sepia", "セピア"],
                ] as const
              ).map(([val, lbl]) => (
                <label key={val} className="radio-label">
                  <input
                    type="radio"
                    name="reader-theme"
                    value={val}
                    checked={theme === val}
                    onChange={() => onChangeTheme(val)}
                  />
                  <span>{lbl}</span>
                </label>
              ))}
            </fieldset>

            <label className="control-label">
              <span>本文サイズ: {fontSize}px</span>
              <input
                type="range"
                min={15}
                max={24}
                step={1}
                value={fontSize}
                onChange={(e) => onChangeFontSize(Number(e.target.value))}
              />
            </label>
          </div>
        </section>

        <section className="settings-section">
          <h3>既知語リスト（{knownWords.length} 語）</h3>
          {knownWords.length === 0 ? (
            <p className="muted small">
              まだ登録された既知語はありません。リーダー上で単語をクリックして登録できます。
            </p>
          ) : (
            <div className="known-grid">
              {knownWords.map((w) => (
                <span key={w} className="known-chip">
                  <span>{w}</span>
                  <button
                    type="button"
                    aria-label={`${w} を既知語から削除`}
                    onClick={() => onRemoveKnownWord(w)}
                  >
                    ×
                  </button>
                </span>
              ))}
            </div>
          )}
        </section>
      </div>
    </dialog>
  );
};
