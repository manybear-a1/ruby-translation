use anyhow::{Context, Result};
use futures_util::StreamExt;
use reqwest::header::RANGE;
use ruby_storage::Storage;
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::ipc::Channel;
use tauri::Manager;

pub const MODEL_LAYA_ID: &str = "laya-multilingual-int4";
pub const MODEL_PLAMO_08B_ID: &str = "plamo-3-translate-0.8b";
pub const MODEL_PLAMO_08B_Q4_0_ID: &str = "plamo-3-translate-0.8b-q4_0";
pub const MODEL_PLAMO_2B_ID: &str = "plamo-3-translate-2b";

#[derive(Debug, Clone, Serialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub size_mb: u64,
    pub description: String,
    pub installed: bool,
    pub active: bool,
    pub local_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadProgress {
    pub model_id: String,
    pub file_name: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub done: bool,
}

pub struct RemoteFileSpec {
    pub rel_path: &'static str,
    pub url: &'static str,
}

pub struct ModelSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: &'static str,
    pub size_mb: u64,
    pub description: &'static str,
    pub subdir: &'static str,
    pub primary_candidates: &'static [&'static str],
    pub files: &'static [RemoteFileSpec],
}

pub const MODEL_CATALOG: &[ModelSpec] = &[
    ModelSpec {
        id: MODEL_LAYA_ID,
        name: "Laya Multilingual INT4",
        kind: "decision",
        size_mb: 197,
        description: "文・語彙のルビ要否をオンデバイス判定する高速 ONNX モデル (必須)",
        subdir: "laya-multilingual",
        primary_candidates: &["laya-multilingual-int4-blk32.onnx"],
        files: &[
            RemoteFileSpec {
                rel_path: "laya-multilingual-int4-blk32.onnx",
                url: "https://huggingface.co/androidli/laya-multilingual-onnx-int4/resolve/main/laya-multilingual-int4-blk32.onnx",
            },
            RemoteFileSpec {
                rel_path: "laya-multilingual-int4-blk32.onnx.data",
                url: "https://huggingface.co/androidli/laya-multilingual-onnx-int4/resolve/main/laya-multilingual-int4-blk32.onnx.data",
            },
            RemoteFileSpec {
                rel_path: "tokenizer/tokenizer.json",
                url: "https://huggingface.co/androidli/laya-multilingual-onnx-int4/resolve/main/tokenizer/tokenizer.json",
            },
            RemoteFileSpec {
                rel_path: "tokenizer/tokenizer_config.json",
                url: "https://huggingface.co/androidli/laya-multilingual-onnx-int4/resolve/main/tokenizer/tokenizer_config.json",
            },
            RemoteFileSpec {
                rel_path: "rl_agent_config.json",
                url: "https://huggingface.co/androidli/laya-multilingual-onnx-int4/resolve/main/rl_agent_config.json",
            },
        ],
    },
    ModelSpec {
        id: MODEL_PLAMO_08B_ID,
        name: "PLaMo 3 Translate 0.8B (Q4_K_M)",
        kind: "translation",
        size_mb: 547,
        description: "標準・省メモリ版。多義語・イディオム・難文を高精度にローカル翻訳",
        subdir: "plamo-3-translate",
        primary_candidates: &[
            "plamo-3-translate-0.8b-Q4_K_M.gguf",
            "plamo-3-translate-0.8b.gguf",
        ],
        files: &[RemoteFileSpec {
            rel_path: "plamo-3-translate-0.8b-Q4_K_M.gguf",
            url: "https://huggingface.co/pfnet/plamo-3-translate-0.8b-GGUF/resolve/main/plamo-3-translate-0.8b-Q4_K_M.gguf",
        }],
    },
    ModelSpec {
        id: MODEL_PLAMO_08B_Q4_0_ID,
        name: "PLaMo 3 Translate 0.8B (Q4_0 Arm推奨)",
        kind: "translation",
        size_mb: 550,
        description: "Android / Arm CPU 高速化向け Q4_0 版。スマホでの推論に最適",
        subdir: "plamo-3-translate",
        primary_candidates: &["plamo-3-translate-0.8b-Q4_0.gguf"],
        files: &[RemoteFileSpec {
            rel_path: "plamo-3-translate-0.8b-Q4_0.gguf",
            url: "https://huggingface.co/pfnet/plamo-3-translate-0.8b-GGUF/resolve/main/plamo-3-translate-0.8b-Q4_0.gguf",
        }],
    },
    ModelSpec {
        id: MODEL_PLAMO_2B_ID,
        name: "PLaMo 3 Translate 2B (Q4_K_M)",
        kind: "translation",
        size_mb: 1810,
        description: "PC 向け高精度版。文学・専門文のニュアンスまでさらに忠実に翻訳",
        subdir: "plamo-3-translate",
        primary_candidates: &[
            "plamo-3-translate-2b-Q4_K_M.gguf",
            "plamo-3-translate-2b.gguf",
        ],
        files: &[RemoteFileSpec {
            rel_path: "plamo-3-translate-2b-Q4_K_M.gguf",
            url: "https://huggingface.co/pfnet/plamo-3-translate-2b-GGUF/resolve/main/plamo-3-translate-2b-Q4_K_M.gguf",
        }],
    },
];

pub fn default_plamo_model_id() -> &'static str {
    #[cfg(target_os = "android")]
    {
        MODEL_PLAMO_08B_Q4_0_ID
    }
    #[cfg(not(target_os = "android"))]
    {
        MODEL_PLAMO_08B_ID
    }
}

pub fn consume_pending_shared_text(data_dir: &Path) -> Option<String> {
    let mut candidates = vec![
        data_dir.join("pending_share.txt"),
        data_dir.join("files").join("pending_share.txt"),
    ];
    if let Some(parent) = data_dir.parent() {
        candidates.push(parent.join("pending_share.txt"));
        candidates.push(parent.join("files").join("pending_share.txt"));
    }
    for share_path in candidates {
        if !share_path.exists() {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&share_path) else {
            continue;
        };
        let _ = fs::remove_file(&share_path);
        let trimmed = raw.trim().to_string();
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }
    None
}

pub fn find_spec(model_id: &str) -> Option<&'static ModelSpec> {
    MODEL_CATALOG.iter().find(|m| m.id == model_id)
}

pub fn dev_workspace_root() -> Option<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir.parent()?.parent()?.parent()?.to_path_buf();
    if root.join("assets").exists() || root.join("crates").exists() {
        Some(root)
    } else {
        None
    }
}

pub fn model_search_roots(app_models_dir: &Path) -> Vec<PathBuf> {
    let mut roots = vec![app_models_dir.to_path_buf()];
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd.join("models"));
    }
    if let Some(ws) = dev_workspace_root() {
        roots.push(ws.join("models"));
    }
    roots
}

pub fn resolve_laya_dir(app_models_dir: &Path) -> Option<PathBuf> {
    let spec = find_spec(MODEL_LAYA_ID)?;
    for root in model_search_roots(app_models_dir) {
        let dir = root.join(spec.subdir);
        if dir.join("laya-multilingual-int4-blk32.onnx").exists()
            && dir.join("laya-multilingual-int4-blk32.onnx.data").exists()
            && dir.join("tokenizer/tokenizer.json").exists()
        {
            return Some(dir);
        }
    }
    None
}

pub fn resolve_plamo_file(app_models_dir: &Path, model_id: &str) -> Option<PathBuf> {
    let spec = find_spec(model_id)?;
    for root in model_search_roots(app_models_dir) {
        let dir = root.join(spec.subdir);
        for candidate in spec.primary_candidates {
            let p = dir.join(candidate);
            if p.exists() && fs::metadata(&p).map(|m| m.len() > 1024).unwrap_or(false) {
                return Some(p);
            }
        }
    }
    None
}

pub fn list_catalog(app_models_dir: &Path, active_plamo_id: &str) -> Vec<ModelInfo> {
    MODEL_CATALOG
        .iter()
        .map(|spec| {
            let resolved = if spec.id == MODEL_LAYA_ID {
                resolve_laya_dir(app_models_dir)
            } else {
                resolve_plamo_file(app_models_dir, spec.id)
            };
            ModelInfo {
                id: spec.id.to_string(),
                name: spec.name.to_string(),
                kind: spec.kind.to_string(),
                size_mb: spec.size_mb,
                description: spec.description.to_string(),
                installed: resolved.is_some(),
                active: if spec.id == MODEL_LAYA_ID {
                    resolved.is_some()
                } else {
                    spec.id == active_plamo_id
                },
                local_path: resolved.map(|p| p.display().to_string()),
            }
        })
        .collect()
}

fn is_dir_writable(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".write_probe");
    match OpenOptions::new().create(true).write(true).truncate(true).open(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

pub fn resolve_data_dir(app: &tauri::AppHandle) -> Result<PathBuf> {
    if let Some(custom) = std::env::var_os("RUBY_TRANSLATE_DATA_DIR") {
        let p = PathBuf::from(custom);
        if !p.as_os_str().is_empty() {
            fs::create_dir_all(&p).with_context(|| {
                format!("failed creating RUBY_TRANSLATE_DATA_DIR {}", p.display())
            })?;
            return Ok(p);
        }
    }

    if let Ok(app_data_dir) = app.path().app_data_dir() {
        if is_dir_writable(&app_data_dir) {
            return Ok(app_data_dir);
        }
    }

    let fallback = std::env::temp_dir().join("ruby-translate");
    fs::create_dir_all(&fallback)
        .with_context(|| format!("failed creating fallback data dir {}", fallback.display()))?;
    Ok(fallback)
}

pub fn ensure_dictionary_populated(target_db: &Path, candidates: &[PathBuf]) -> Result<()> {
    let mut saved_known: Vec<String> = Vec::new();
    if target_db.exists() {
        if let Ok(existing) = Storage::open(target_db) {
            if existing.dict_entry_count().unwrap_or(0) > 0 {
                return Ok(());
            }
            if let Ok(known) = existing.list_known("en") {
                saved_known = known.into_iter().collect();
            }
        }
    }

    if let Some(parent) = target_db.parent() {
        fs::create_dir_all(parent)?;
    }

    for src in candidates {
        if !src.exists() || src == target_db {
            continue;
        }
        let has_entries = Storage::open(src)
            .map(|s| s.dict_entry_count().unwrap_or(0) > 0)
            .unwrap_or(false);
        if !has_entries {
            continue;
        }
        let tmp_db = target_db.with_extension("sqlite.tmp");
        let _ = fs::remove_file(&tmp_db);
        fs::copy(src, &tmp_db).with_context(|| {
            format!(
                "failed copying base dictionary {} -> {}",
                src.display(),
                tmp_db.display()
            )
        })?;
        if fs::rename(&tmp_db, target_db).is_err() {
            fs::copy(&tmp_db, target_db)?;
            let _ = fs::remove_file(&tmp_db);
        }
        if !saved_known.is_empty() {
            if let Ok(healed) = Storage::open(target_db) {
                for word in saved_known {
                    let _ = healed.set_known(&word, "en", true);
                }
            }
        }
        return Ok(());
    }

    Ok(())
}

pub fn initialize_database(app: &tauri::AppHandle) -> Result<PathBuf> {
    let data_dir = resolve_data_dir(app)?;
    let target_db = data_dir.join("ruby_app.sqlite");

    let mut candidates = vec![
        data_dir.join("en_ja_base.sqlite"),
        data_dir.join("files").join("en_ja_base.sqlite"),
        data_dir.join("files").join("ruby_app.sqlite"),
    ];
    if let Some(parent) = data_dir.parent() {
        candidates.push(parent.join("en_ja_base.sqlite"));
        candidates.push(parent.join("files").join("en_ja_base.sqlite"));
        candidates.push(parent.join("files").join("ruby_app.sqlite"));
    }
    if let Ok(res_dir) = app.path().resource_dir() {
        candidates.push(res_dir.join("en_ja_base.sqlite"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            candidates.push(exe_dir.join("en_ja_base.sqlite"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets/en_ja_base.sqlite"));
    }
    if let Some(ws) = dev_workspace_root() {
        candidates.push(ws.join("assets/en_ja_base.sqlite"));
    }

    if let Err(e) = ensure_dictionary_populated(&target_db, &candidates) {
        eprintln!(
            "warning: failed populating base dictionary {}: {e}",
            target_db.display()
        );
    }

    // Ensure schema exists even if base sqlite was absent
    Ok(target_db)
}

pub async fn download_model_files(
    app_models_dir: PathBuf,
    model_id: String,
    channel: Channel<DownloadProgress>,
) -> Result<()> {
    let spec = find_spec(&model_id)
        .ok_or_else(|| anyhow::anyhow!("Unknown model id: {model_id}"))?;
    let target_dir = app_models_dir.join(spec.subdir);
    fs::create_dir_all(&target_dir)?;

    let client = reqwest::Client::builder()
        .user_agent("ruby-translate-desktop/0.1")
        .build()?;

    let total_files = spec.files.len();
    for (idx, file_spec) in spec.files.iter().enumerate() {
        let dest_path = target_dir.join(file_spec.rel_path);
        if let Some(parent) = dest_path.parent() {
            fs::create_dir_all(parent)?;
        }
        if dest_path.exists() && fs::metadata(&dest_path).map(|m| m.len() > 0).unwrap_or(false) {
            let sz = fs::metadata(&dest_path)?.len();
            let _ = channel.send(DownloadProgress {
                model_id: model_id.clone(),
                file_name: file_spec.rel_path.to_string(),
                downloaded_bytes: sz,
                total_bytes: Some(sz),
                done: idx + 1 == total_files,
            });
            continue;
        }

        let part_path = dest_path.with_extension(format!(
            "{}part",
            dest_path
                .extension()
                .map(|e| format!("{}.", e.to_string_lossy()))
                .unwrap_or_default()
        ));
        let existing_len = fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);

        let mut req = client.get(file_spec.url);
        if existing_len > 0 {
            req = req.header(RANGE, format!("bytes={existing_len}-"));
        }
        let resp = req.send().await?;
        if !resp.status().is_success() && resp.status().as_u16() != 206 {
            anyhow::bail!(
                "Download failed for {} with HTTP {}",
                file_spec.url,
                resp.status()
            );
        }

        let is_partial = resp.status().as_u16() == 206;
        let start_offset = if is_partial { existing_len } else { 0 };
        let total_bytes = resp.content_length().map(|len| start_offset + len);

        let mut out_file = if is_partial {
            OpenOptions::new().create(true).append(true).open(&part_path)?
        } else {
            OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&part_path)?
        };

        let mut downloaded = start_offset;
        let mut last_reported = downloaded;
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let bytes = chunk?;
            out_file.write_all(&bytes)?;
            downloaded += bytes.len() as u64;
            if downloaded - last_reported >= 262_144 {
                last_reported = downloaded;
                let _ = channel.send(DownloadProgress {
                    model_id: model_id.clone(),
                    file_name: file_spec.rel_path.to_string(),
                    downloaded_bytes: downloaded,
                    total_bytes,
                    done: false,
                });
            }
        }
        out_file.flush()?;
        drop(out_file);
        fs::rename(&part_path, &dest_path)?;

        let _ = channel.send(DownloadProgress {
            model_id: model_id.clone(),
            file_name: file_spec.rel_path.to_string(),
            downloaded_bytes: downloaded,
            total_bytes: total_bytes.or(Some(downloaded)),
            done: idx + 1 == total_files,
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_catalog_discovers_workspace_models() {
        let dummy_models = std::env::temp_dir().join("ruby_translate_dummy_models_test");
        let catalog = list_catalog(&dummy_models, MODEL_PLAMO_08B_ID);
        assert_eq!(catalog.len(), 4);
        if let Some(ws) = dev_workspace_root() {
            if ws.join("models/laya-multilingual/laya-multilingual-int4-blk32.onnx").exists() {
                let laya = catalog.iter().find(|m| m.id == MODEL_LAYA_ID).unwrap();
                assert!(laya.installed);
            }
            if ws.join("models/plamo-3-translate/plamo-3-translate-0.8b.gguf").exists() {
                let plamo = catalog.iter().find(|m| m.id == MODEL_PLAMO_08B_ID).unwrap();
                assert!(plamo.installed);
                assert!(plamo.active);
            }
        }
    }

    #[test]
    fn consume_pending_shared_text_roundtrip() {
        let dir = std::env::temp_dir().join("ruby_translate_share_test");
        let _ = fs::create_dir_all(&dir);
        let p = dir.join("pending_share.txt");
        fs::write(&p, "  Ephemeral beauty faded. \n").unwrap();
        let got = consume_pending_shared_text(&dir);
        assert_eq!(got.as_deref(), Some("Ephemeral beauty faded."));
        assert!(!p.exists());
        assert_eq!(consume_pending_shared_text(&dir), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ensure_dictionary_populated_heals_empty_db_and_preserves_known_words() {
        let Some(ws) = dev_workspace_root() else {
            return;
        };
        let base_db = ws.join("assets/en_ja_base.sqlite");
        if !base_db.exists() {
            return;
        }
        let dir = std::env::temp_dir().join("ruby_translate_heal_db_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let target_db = dir.join("ruby_app.sqlite");
        {
            let empty = Storage::open(&target_db).unwrap();
            assert_eq!(empty.dict_entry_count().unwrap(), 0);
            empty.set_known("ephemeral", "en", true).unwrap();
        }
        ensure_dictionary_populated(&target_db, &[base_db]).unwrap();
        let healed = Storage::open(&target_db).unwrap();
        assert!(healed.dict_entry_count().unwrap() > 30_000);
        assert!(healed.list_known("en").unwrap().contains("ephemeral"));
        drop(healed);
        let _ = fs::remove_dir_all(&dir);
    }
}
