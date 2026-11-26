use crate::models::{
    default_plamo_model_id, list_catalog, resolve_laya_dir, resolve_plamo_file, ModelInfo,
};
use anyhow::Result;
use ruby_core::model::SpeedMode;
use ruby_decision::LayaOnnxEngine;
use ruby_storage::Storage;
use ruby_translate::plamo::PlamoEngine;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
pub struct AppStatus {
    pub laya_ready: bool,
    pub plamo_ready: bool,
    pub active_plamo_model: String,
    pub memory_saver: bool,
    pub default_speed_mode: String,
    pub dict_entries: usize,
    pub models: Vec<ModelInfo>,
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub models_dir: PathBuf,
    pub threads: usize,
    pub active_plamo_id: RwLock<String>,
    pub memory_saver: AtomicBool,
    laya: Mutex<Option<Arc<LayaOnnxEngine>>>,
    plamo: Arc<Mutex<Option<Arc<PlamoEngine>>>>,
    plamo_use_gen: Arc<AtomicU64>,
    active_cancel: Mutex<Option<Arc<AtomicBool>>>,
}

impl AppState {
    pub fn new(data_dir: PathBuf, db_path: PathBuf, models_dir: PathBuf) -> Self {
        let max_threads = if cfg!(target_os = "android") { 4 } else { 6 };
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, max_threads))
            .unwrap_or(4);
        let default_mem_saver = cfg!(target_os = "android");
        Self {
            data_dir,
            db_path,
            models_dir,
            threads,
            active_plamo_id: RwLock::new(default_plamo_model_id().to_string()),
            memory_saver: AtomicBool::new(default_mem_saver),
            laya: Mutex::new(None),
            plamo: Arc::new(Mutex::new(None)),
            plamo_use_gen: Arc::new(AtomicU64::new(0)),
            active_cancel: Mutex::new(None),
        }
    }

    pub fn open_storage(&self) -> Result<Storage> {
        Storage::open(&self.db_path)
    }

    pub fn status(&self) -> AppStatus {
        let active_id = self
            .active_plamo_id
            .read()
            .expect("active_plamo_id poisoned")
            .clone();
        let laya_ready = resolve_laya_dir(&self.models_dir).is_some();
        let plamo_ready = resolve_plamo_file(&self.models_dir, &active_id).is_some();
        let models = list_catalog(&self.models_dir, &active_id);
        let dict_entries = self
            .open_storage()
            .and_then(|s| s.dict_entry_count())
            .unwrap_or(0);
        AppStatus {
            laya_ready,
            plamo_ready,
            active_plamo_model: active_id,
            memory_saver: self.memory_saver.load(Ordering::Relaxed),
            default_speed_mode: SpeedMode::platform_default().as_str().to_string(),
            dict_entries,
            models,
        }
    }

    pub fn ensure_laya(&self) -> Result<Arc<LayaOnnxEngine>> {
        let mut guard = self.laya.lock().expect("laya mutex poisoned");
        if let Some(existing) = guard.as_ref() {
            return Ok(Arc::clone(existing));
        }
        let dir = resolve_laya_dir(&self.models_dir).ok_or_else(|| {
            anyhow::anyhow!("Laya モデルが未インストールです。設定画面からダウンロードしてください。")
        })?;
        let engine = Arc::new(LayaOnnxEngine::load(dir, self.threads)?);
        *guard = Some(Arc::clone(&engine));
        Ok(engine)
    }

    pub fn ensure_plamo(&self) -> Result<Arc<PlamoEngine>> {
        let active_id = self
            .active_plamo_id
            .read()
            .expect("active_plamo_id poisoned")
            .clone();
        let model_path = resolve_plamo_file(&self.models_dir, &active_id).ok_or_else(|| {
            anyhow::anyhow!(
                "PLaMo モデル ({active_id}) が未インストールです。設定画面からダウンロードしてください。"
            )
        })?;

        let mut guard = self.plamo.lock().expect("plamo mutex poisoned");
        if let Some(existing) = guard.as_ref() {
            if existing.model_path() != model_path {
                existing.set_model_path(&model_path);
            }
            return Ok(Arc::clone(existing));
        }
        let engine = Arc::new(PlamoEngine::new_lazy(model_path, self.threads));
        *guard = Some(Arc::clone(&engine));
        Ok(engine)
    }

    pub fn select_plamo_model(&self, model_id: &str) -> Result<()> {
        let model_path = resolve_plamo_file(&self.models_dir, model_id).ok_or_else(|| {
            anyhow::anyhow!("選択されたモデル {model_id} はまだダウンロードされていません。")
        })?;
        *self
            .active_plamo_id
            .write()
            .expect("active_plamo_id poisoned") = model_id.to_string();
        let guard = self.plamo.lock().expect("plamo mutex poisoned");
        if let Some(existing) = guard.as_ref() {
            existing.set_model_path(model_path);
        }
        Ok(())
    }

    pub fn set_memory_saver(&self, enabled: bool) {
        self.memory_saver.store(enabled, Ordering::Relaxed);
        if enabled {
            if let Some(engine) = self.plamo.lock().expect("plamo mutex poisoned").as_ref() {
                engine.unload();
            }
        }
    }

    pub fn mark_plamo_busy(&self) {
        self.plamo_use_gen.fetch_add(1, Ordering::Relaxed);
    }

    /// Schedules an idle unload 90 seconds after job completion when memory_saver is active,
    /// avoiding costly 2-3s reload stalls on consecutive slider drags or on-demand translations.
    pub fn maybe_unload_after_job(&self) {
        if !self.memory_saver.load(Ordering::Relaxed) {
            return;
        }
        let gen = self.plamo_use_gen.fetch_add(1, Ordering::Relaxed) + 1;
        let gen_ref = Arc::clone(&self.plamo_use_gen);
        let plamo_ref = Arc::clone(&self.plamo);
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(90)).await;
            if gen_ref.load(Ordering::Relaxed) == gen {
                if let Some(engine) = plamo_ref.lock().expect("plamo mutex poisoned").as_ref() {
                    engine.unload();
                }
            }
        });
    }

    pub fn replace_cancel_token(&self) -> Arc<AtomicBool> {
        let next = Arc::new(AtomicBool::new(false));
        let mut guard = self.active_cancel.lock().expect("cancel mutex poisoned");
        if let Some(prev) = guard.as_ref() {
            prev.store(true, Ordering::Relaxed);
        }
        *guard = Some(Arc::clone(&next));
        next
    }

    pub fn cancel_current(&self) {
        let guard = self.active_cancel.lock().expect("cancel mutex poisoned");
        if let Some(tok) = guard.as_ref() {
            tok.store(true, Ordering::Relaxed);
        }
    }
}
