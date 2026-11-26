import { Channel, invoke } from "@tauri-apps/api/core";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type {
  AppStatus,
  CefrLevel,
  DownloadProgress,
  ModelInfo,
  RubyGloss,
  SpeedMode,
  StreamEvent,
} from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function getAppStatus(): Promise<AppStatus> {
  if (!isTauriRuntime()) {
    return {
      laya_ready: false,
      plamo_ready: false,
      active_plamo_model: "plamo-3-translate-0.8b",
      memory_saver: false,
      default_speed_mode: "balanced",
      dict_entries: 0,
      models: [],
    };
  }
  return invoke<AppStatus>("get_app_status");
}

export async function listModels(): Promise<ModelInfo[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ModelInfo[]>("list_models");
}

export async function downloadModel(
  modelId: string,
  onProgress: (p: DownloadProgress) => void
): Promise<void> {
  const channel = new Channel<DownloadProgress>();
  channel.onmessage = onProgress;
  await invoke("download_model", { modelId, channel });
}

export async function selectPlamoModel(modelId: string): Promise<void> {
  await invoke("select_plamo_model", { modelId });
}

export async function setMemorySaver(enabled: boolean): Promise<void> {
  await invoke("set_memory_saver", { enabled });
}

export async function analyzeText(
  text: string,
  userLevel: CefrLevel,
  wordThreshold: number,
  sentenceThreshold: number,
  startParagraph: number,
  speedMode: SpeedMode,
  onEvent: (ev: StreamEvent) => void
): Promise<void> {
  const channel = new Channel<StreamEvent>();
  channel.onmessage = onEvent;
  await invoke("analyze_text", {
    text,
    userLevel,
    wordThreshold,
    sentenceThreshold,
    startParagraph,
    speedMode,
    channel,
  });
}

export async function cancelAnalysis(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("cancel_analysis");
}

export async function translateSpanOnDemand(
  surface: string,
  lemma: string,
  sentence: string,
  userLevel: CefrLevel,
  forcePlamo: boolean
): Promise<RubyGloss> {
  return invoke<RubyGloss>("translate_span_on_demand", {
    surface,
    lemma,
    sentence,
    userLevel,
    forcePlamo,
  });
}

export async function translateSentenceOnDemand(
  sentence: string,
  context: string | null,
  userLevel: CefrLevel
): Promise<RubyGloss> {
  return invoke<RubyGloss>("translate_sentence_on_demand", {
    sentence,
    context,
    userLevel,
  });
}

export async function toggleKnownWord(
  lemma: string,
  lang: string,
  known: boolean
): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("toggle_known_word", { lemma, lang, known });
}

export async function listKnownWords(lang: string): Promise<string[]> {
  if (!isTauriRuntime()) return [];
  return invoke<string[]>("list_known_words", { lang });
}

export async function pickAndReadTextFile(): Promise<{ name: string; content: string } | null> {
  if (!isTauriRuntime()) return null;
  const selected = await openDialog({
    multiple: false,
    filters: [{ name: "Text / Markdown", extensions: ["txt", "md", "markdown"] }],
  });
  if (!selected || Array.isArray(selected)) return null;
  const content = await invoke<string>("read_local_text_file", { path: selected });
  let decoded = selected;
  try {
    decoded = decodeURIComponent(selected);
  } catch {
    // Keep raw URI if malformed percent encoding
  }
  const parts = decoded.split(/[\\/:]/).filter(Boolean);
  return { name: parts[parts.length - 1] ?? decoded, content };
}

export async function consumePendingSharedText(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string | null>("consume_pending_shared_text");
}
