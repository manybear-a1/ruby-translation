import React, { useCallback, useEffect, useRef, useState } from "react";
import * as api from "./api";
import { ControlBar } from "./components/ControlBar";
import { InputPanel } from "./components/InputPanel";
import { RubyReader } from "./components/RubyReader";
import { SettingsDialog, type ThemeChoice } from "./components/SettingsDialog";
import { useRubyReader } from "./hooks/useRubyReader";
import type { AppStatus } from "./types";

function readInitialTheme(): ThemeChoice {
  try {
    const rt = localStorage.getItem("reader-theme");
    if (rt === "sepia") return "sepia";
    const cs = localStorage.getItem("color-scheme");
    if (cs === "light" || cs === "dark") return cs;
  } catch {
    // Ignore storage errors
  }
  return "system";
}

function applyThemeToDom(theme: ThemeChoice): void {
  const meta = document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]');
  if (theme === "sepia") {
    document.documentElement.dataset.theme = "sepia";
    if (meta) meta.content = "light";
  } else {
    delete document.documentElement.dataset.theme;
    if (meta) {
      meta.content = theme === "system" ? "light dark" : theme;
    }
  }
}

export const App: React.FC = () => {
  const reader = useRubyReader();
  const [activeView, setActiveView] = useState<"reader" | "input">("input");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [appStatus, setAppStatus] = useState<AppStatus | null>(null);
  const [fontSize, setFontSize] = useState<number>(18);
  const [theme, setTheme] = useState<ThemeChoice>(readInitialTheme);
  const [pendingInputText, setPendingInputText] = useState<string>("");
  const [fileError, setFileError] = useState<string | null>(null);

  const refreshStatus = useCallback(async () => {
    try {
      const st = await api.getAppStatus();
      setAppStatus(st);
      try {
        if (!localStorage.getItem("speed-mode") && st.default_speed_mode) {
          reader.setSpeedMode(st.default_speed_mode);
        }
      } catch {
        // Ignore storage errors
      }
      return st;
    } catch {
      // Ignore outside Tauri
      return null;
    }
  }, [reader.setSpeedMode]);

  useEffect(() => {
    void refreshStatus();
  }, [refreshStatus]);

  const handleIncomingSharedText = useCallback(
    async (rawText: string) => {
      const trimmed = rawText.trim();
      if (!trimmed) return;
      const st = appStatus ?? (await refreshStatus());
      const ready = st ? st.laya_ready && st.plamo_ready : false;
      setPendingInputText(trimmed);
      if (ready) {
        setActiveView("reader");
        await reader.startAnalysis(trimmed, 0);
      } else {
        setActiveView("input");
        setSettingsOpen(true);
      }
    },
    [appStatus, refreshStatus, reader]
  );

  const shareHandlerRef = useRef(handleIncomingSharedText);
  shareHandlerRef.current = handleIncomingSharedText;

  useEffect(() => {
    if (!api.isTauriRuntime()) return;

    const pollPending = async () => {
      try {
        const text = await api.consumePendingSharedText();
        if (text) {
          await shareHandlerRef.current(text);
        }
      } catch {
        // Ignore outside Tauri
      }
    };

    const onVisibility = () => {
      if (document.visibilityState === "visible") {
        void pollPending();
      }
    };

    const onCustomShare = (ev: Event) => {
      const detail = (ev as CustomEvent<string>).detail;
      if (typeof detail === "string" && detail.trim()) {
        void shareHandlerRef.current(detail);
      } else {
        void pollPending();
      }
    };

    void pollPending();
    window.addEventListener("focus", pollPending);
    document.addEventListener("visibilitychange", onVisibility);
    window.addEventListener("ruby-shared-text", onCustomShare);
    return () => {
      window.removeEventListener("focus", pollPending);
      document.removeEventListener("visibilitychange", onVisibility);
      window.removeEventListener("ruby-shared-text", onCustomShare);
    };
  }, []);

  useEffect(() => {
    applyThemeToDom(theme);
  }, [theme]);

  useEffect(() => {
    document.documentElement.style.setProperty("--reader-font-size", `${fontSize}px`);
  }, [fontSize]);

  useEffect(() => {
    const onStorage = () => {
      setTheme(readInitialTheme());
    };
    window.addEventListener("storage", onStorage);
    return () => window.removeEventListener("storage", onStorage);
  }, []);

  const handleChangeTheme = (next: ThemeChoice) => {
    setTheme(next);
    try {
      if (next === "system") {
        localStorage.removeItem("color-scheme");
        localStorage.removeItem("reader-theme");
      } else if (next === "sepia") {
        localStorage.setItem("reader-theme", "sepia");
        localStorage.removeItem("color-scheme");
      } else {
        localStorage.removeItem("reader-theme");
        localStorage.setItem("color-scheme", next);
      }
    } catch {
      // Ignore storage errors
    }
  };

  const handleOpenFile = async () => {
    setFileError(null);
    try {
      const loaded = await api.pickAndReadTextFile();
      if (!loaded) return;
      if (!loaded.content.trim()) {
        setFileError("選択したファイルが空のため読み込めませんでした。");
        return;
      }
      setPendingInputText(loaded.content);
      setActiveView("reader");
      await reader.startAnalysis(loaded.content, 0);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setFileError(`ファイルの読み込みに失敗しました: ${msg}`);
    }
  };

  const handleSubmitText = async (text: string) => {
    setFileError(null);
    setActiveView("reader");
    await reader.startAnalysis(text, 0);
  };

  const inTauri = api.isTauriRuntime();
  const modelsReady = !inTauri
    ? true
    : appStatus
      ? appStatus.laya_ready && appStatus.plamo_ready
      : true;

  return (
    <div className="app-shell">
      <ControlBar
        activeView={activeView}
        onChangeView={setActiveView}
        onOpenFile={handleOpenFile}
        onOpenSettings={() => setSettingsOpen(true)}
        userLevel={reader.userLevel}
        onChangeLevel={reader.setUserLevel}
        wordThreshold={reader.wordThreshold}
        onChangeWordThreshold={reader.setWordThreshold}
        sentenceThreshold={reader.sentenceThreshold}
        onChangeSentenceThreshold={reader.setSentenceThreshold}
        showSentences={reader.showSentences}
        onToggleSentences={reader.setShowSentences}
        isAnalyzing={reader.isAnalyzing}
        scoredParagraphs={reader.scoredParagraphs}
        totalParagraphs={reader.totalParagraphs}
        onCancel={reader.cancel}
        hasDocument={reader.document !== null}
      />

      <main className="main-content">
        {!inTauri && (
          <div className="banner-warn" style={{ marginBottom: 14 }}>
            <span>
              現在ブラウザプレビュー表示中です。ローカルモデルの読み込みとルビ推論は
              Tauri デスクトップウィンドウ（<code>npm --prefix apps/tauri-app run tauri dev</code>{" "}
              または <code>target\release\ruby-tauri-app.exe</code>）から実行してください。
            </span>
          </div>
        )}
        {fileError && <div className="banner-error">{fileError}</div>}
        {reader.error && <div className="banner-error">{reader.error}</div>}

        {activeView === "input" || !reader.document ? (
          <InputPanel
            initialText={pendingInputText || reader.document?.raw_text || ""}
            onSubmit={handleSubmitText}
            onOpenFile={handleOpenFile}
            modelsReady={modelsReady}
            onOpenSettings={() => setSettingsOpen(true)}
          />
        ) : (
          <RubyReader
            document={reader.document}
            spanDecisions={reader.spanDecisions}
            sentenceDecisions={reader.sentenceDecisions}
            wordGlosses={reader.wordGlosses}
            sentenceGlosses={reader.sentenceGlosses}
            knownWords={reader.knownWords}
            wordThreshold={reader.wordThreshold}
            sentenceThreshold={reader.sentenceThreshold}
            showSentences={reader.showSentences}
            manualSentences={reader.manualSentences}
            stats={reader.stats}
            onMarkKnown={reader.markKnownWord}
            onRetranslate={reader.retranslateSpan}
            onTranslateSentence={reader.translateSentence}
          />
        )}
      </main>

      <SettingsDialog
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        appStatus={appStatus}
        onRefreshStatus={async () => {
          await refreshStatus();
        }}
        knownWords={Array.from(reader.knownWords).sort()}
        onRemoveKnownWord={(lemma) => reader.markKnownWord(lemma, false)}
        speedMode={reader.speedMode}
        onChangeSpeedMode={reader.setSpeedMode}
        fontSize={fontSize}
        onChangeFontSize={setFontSize}
        theme={theme}
        onChangeTheme={handleChangeTheme}
      />
    </div>
  );
};

export default App;
