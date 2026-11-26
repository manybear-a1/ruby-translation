use crate::models::{download_model_files, DownloadProgress, ModelInfo};
use crate::state::{AppState, AppStatus};
use ruby_core::model::{CefrLevel, PipelineConfig, RubyGloss, SpeedMode, StreamEvent};
use ruby_core::pipeline::RubyPipeline;
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::State;

fn map_err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn decode_utf8_text(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.strip_prefix('\u{feff}')
        .map(str::to_owned)
        .unwrap_or_else(|| text.into_owned())
}

#[tauri::command]
pub fn get_app_status(state: State<'_, Arc<AppState>>) -> AppStatus {
    state.status()
}

#[tauri::command]
pub fn list_models(state: State<'_, Arc<AppState>>) -> Vec<ModelInfo> {
    state.status().models
}

#[tauri::command]
pub async fn download_model(
    state: State<'_, Arc<AppState>>,
    model_id: String,
    channel: Channel<DownloadProgress>,
) -> Result<(), String> {
    let models_dir = state.models_dir.clone();
    download_model_files(models_dir, model_id, channel)
        .await
        .map_err(map_err)
}

#[tauri::command]
pub fn select_plamo_model(
    state: State<'_, Arc<AppState>>,
    model_id: String,
) -> Result<(), String> {
    state.select_plamo_model(&model_id).map_err(map_err)
}

#[tauri::command]
pub fn set_memory_saver(
    state: State<'_, Arc<AppState>>,
    enabled: bool,
) -> Result<(), String> {
    state.set_memory_saver(enabled);
    Ok(())
}

#[tauri::command]
pub async fn analyze_text(
    state: State<'_, Arc<AppState>>,
    text: String,
    user_level: String,
    word_threshold: f32,
    sentence_threshold: f32,
    start_paragraph: usize,
    speed_mode: Option<String>,
    channel: Channel<StreamEvent>,
) -> Result<(), String> {
    let state = Arc::clone(&*state);
    let cancel = state.replace_cancel_token();
    state.mark_plamo_busy();

    let state_bg = Arc::clone(&state);
    let join_res = tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        let storage = state_bg.open_storage()?;
        let laya = state_bg.ensure_laya()?;
        let plamo = state_bg.ensure_plamo()?;

        let resolved_speed = speed_mode
            .as_deref()
            .map(SpeedMode::from_str_lossy)
            .unwrap_or_else(SpeedMode::platform_default);

        let cfg = PipelineConfig {
            user_level: CefrLevel::from_str_lossy(&user_level),
            word_threshold,
            sentence_threshold,
            speed_mode: resolved_speed,
            ..Default::default()
        };

        let pipe = RubyPipeline::new(&storage, &*laya, &*plamo);
        let run_res = pipe.run_streaming(&text, &cfg, start_paragraph, &cancel, |ev| {
            let _ = channel.send(ev);
        });
        run_res?;
        Ok(())
    })
    .await;
    state.maybe_unload_after_job();
    join_res.map_err(map_err)?.map_err(map_err)
}

#[tauri::command]
pub fn cancel_analysis(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state.cancel_current();
    Ok(())
}

#[tauri::command]
pub async fn translate_span_on_demand(
    state: State<'_, Arc<AppState>>,
    surface: String,
    lemma: String,
    sentence: String,
    user_level: String,
    force_plamo: bool,
) -> Result<RubyGloss, String> {
    let state_bg = Arc::clone(&*state);
    state_bg.mark_plamo_busy();

    let res = tokio::task::spawn_blocking(move || -> anyhow::Result<RubyGloss> {
        let storage = state_bg.open_storage()?;
        let laya = state_bg.ensure_laya()?;
        let plamo = state_bg.ensure_plamo()?;

        let cfg = PipelineConfig {
            user_level: CefrLevel::from_str_lossy(&user_level),
            ..Default::default()
        };

        let pipe = RubyPipeline::new(&storage, &*laya, &*plamo);
        let gloss =
            pipe.translate_span_on_demand(&surface, &lemma, &sentence, &cfg, force_plamo)?;
        Ok(gloss)
    })
    .await
    .map_err(map_err)?;
    state.maybe_unload_after_job();
    res.map_err(map_err)
}

#[tauri::command]
pub async fn translate_sentence_on_demand(
    state: State<'_, Arc<AppState>>,
    sentence: String,
    context: Option<String>,
    user_level: String,
) -> Result<RubyGloss, String> {
    let state_bg = Arc::clone(&*state);
    state_bg.mark_plamo_busy();

    let res = tokio::task::spawn_blocking(move || -> anyhow::Result<RubyGloss> {
        let storage = state_bg.open_storage()?;
        let laya = state_bg.ensure_laya()?;
        let plamo = state_bg.ensure_plamo()?;

        let cfg = PipelineConfig {
            user_level: CefrLevel::from_str_lossy(&user_level),
            ..Default::default()
        };

        let pipe = RubyPipeline::new(&storage, &*laya, &*plamo);
        let gloss =
            pipe.translate_sentence_on_demand(&sentence, context.as_deref(), &cfg)?;
        Ok(gloss)
    })
    .await
    .map_err(map_err)?;
    state.maybe_unload_after_job();
    res.map_err(map_err)
}

#[tauri::command]
pub fn toggle_known_word(
    state: State<'_, Arc<AppState>>,
    lemma: String,
    lang: String,
    known: bool,
) -> Result<(), String> {
    let storage = state.open_storage().map_err(map_err)?;
    storage.set_known(&lemma, &lang, known).map_err(map_err)
}

#[tauri::command]
pub fn list_known_words(
    state: State<'_, Arc<AppState>>,
    lang: String,
) -> Result<Vec<String>, String> {
    let storage = state.open_storage().map_err(map_err)?;
    let set = storage.list_known(&lang).map_err(map_err)?;
    let mut words: Vec<String> = set.into_iter().collect();
    words.sort();
    Ok(words)
}

#[tauri::command]
pub async fn read_local_text_file(
    app: tauri::AppHandle,
    path: String,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || -> anyhow::Result<String> {
        use std::io::Read;
        use std::str::FromStr;
        use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};

        let Ok(file_path) = FilePath::from_str(&path);
        let mut opts = OpenOptions::new();
        opts.read(true);
        let mut file = app.fs().open(file_path, opts)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(decode_utf8_text(&bytes))
    })
    .await
    .map_err(map_err)?
    .map_err(map_err)
}

#[tauri::command]
pub fn consume_pending_shared_text(state: State<'_, Arc<AppState>>) -> Option<String> {
    crate::models::consume_pending_shared_text(&state.data_dir)
}

#[cfg(test)]
mod tests {
    use super::decode_utf8_text;
    use std::str::FromStr;
    use tauri_plugin_fs::FilePath;

    #[test]
    fn file_path_parses_content_uris_and_local_paths() {
        assert!(matches!(
            FilePath::from_str(
                "content://com.android.externalstorage.documents/document/primary%3ADownload%2Ftest.txt"
            ),
            Ok(FilePath::Url(u)) if u.scheme() == "content"
        ));
        assert!(matches!(
            FilePath::from_str("file:///tmp/sample.txt"),
            Ok(FilePath::Url(u)) if u.scheme() == "file"
        ));
        assert!(matches!(
            FilePath::from_str(r"C:\Users\example\sample.txt"),
            Ok(FilePath::Path(_))
        ));
        assert!(matches!(
            FilePath::from_str("/data/local/tmp/sample.txt"),
            Ok(FilePath::Path(_))
        ));
    }

    #[test]
    fn decode_utf8_text_strips_bom() {
        let bytes = b"\xEF\xBB\xBFHello\nWorld";
        assert_eq!(decode_utf8_text(bytes), "Hello\nWorld");
    }
}
