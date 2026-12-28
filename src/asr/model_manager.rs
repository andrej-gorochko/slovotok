use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use crossbeam_channel::{Receiver, Sender, unbounded};
use flate2::read::GzDecoder;
use tinyasr::Models;

use crate::asr::catalog::{EMBEDDED_PACK_ID, all_packs, find_pack, pack_download_urls};
use crate::update::transport::download_file_with_progress;

pub fn pack_tzf_path(models_dir: &Path, pack_id: &str) -> PathBuf {
    models_dir.join(format!("{pack_id}.tzf"))
}

pub fn is_pack_installed(models_dir: &Path, pack_id: &str) -> bool {
    if pack_id == EMBEDDED_PACK_ID {
        return true;
    }
    let path = pack_tzf_path(models_dir, pack_id);
    fs::metadata(&path)
        .map(|m| m.is_file() && m.len() > 1_000_000)
        .unwrap_or(false)
}

/// Возвращает список ID установленных пакетов (встроенный `en-ru-uk` всегда первый).
pub fn installed_pack_ids(models_dir: &Path) -> Vec<String> {
    let mut out = vec![EMBEDDED_PACK_ID.to_string()];
    for pack in all_packs() {
        if pack.id == EMBEDDED_PACK_ID {
            continue;
        }
        if is_pack_installed(models_dir, pack.id) {
            out.push(pack.id.to_string());
        }
    }
    out
}

/// Возвращает пары `(pack_id, lang_code)` для всех языков установленных пакетов, без дублей.
pub fn installed_languages(models_dir: &Path) -> Vec<(String, String)> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for pack_id in installed_pack_ids(models_dir) {
        if let Some(spec) = find_pack(&pack_id) {
            for &lang in spec.langs {
                let key = lang.to_ascii_lowercase();
                if seen.insert(key) {
                    out.push((pack_id.clone(), lang.to_string()));
                }
            }
        }
    }
    out
}

pub enum ModelManagerCommand {
    DownloadPack {
        pack_id: String,
        cancel: Arc<AtomicBool>,
    },
    DeletePack {
        pack_id: String,
    },
    Shutdown,
}

#[derive(Clone, Debug)]
pub enum ModelManagerEvent {
    DownloadProgress {
        pack_id: String,
        received: u64,
        total: Option<u64>,
    },
    DownloadFinished {
        pack_id: String,
        result: Result<(), String>,
    },
    PackDeleted {
        pack_id: String,
        result: Result<(), String>,
    },
}

pub struct ModelManagerHandle {
    tx: Sender<ModelManagerCommand>,
    join: Option<JoinHandle<()>>,
}

impl ModelManagerHandle {
    pub fn spawn(
        models_dir: PathBuf,
        vad_path: PathBuf,
        on_event: Box<dyn Fn(ModelManagerEvent) + Send + Sync>,
    ) -> Self {
        let (tx, rx) = unbounded::<ModelManagerCommand>();
        let join = thread::Builder::new()
            .name("slovotok-model-manager".to_string())
            .spawn(move || {
                run_manager_loop(models_dir, vad_path, rx, on_event);
            })
            .expect("spawn model manager thread");
        Self {
            tx,
            join: Some(join),
        }
    }

    pub fn send(&self, cmd: ModelManagerCommand) {
        let _ = self.tx.send(cmd);
    }
}

impl Drop for ModelManagerHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(ModelManagerCommand::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn run_manager_loop(
    models_dir: PathBuf,
    vad_path: PathBuf,
    rx: Receiver<ModelManagerCommand>,
    emit: Box<dyn Fn(ModelManagerEvent) + Send + Sync>,
) {
    while let Ok(cmd) = rx.recv() {
        match cmd {
            ModelManagerCommand::DownloadPack { pack_id, cancel } => {
                let res = download_and_install_pack(
                    &models_dir,
                    &vad_path,
                    &pack_id,
                    &cancel,
                    |received, total| {
                        emit(ModelManagerEvent::DownloadProgress {
                            pack_id: pack_id.clone(),
                            received,
                            total,
                        });
                    },
                );
                emit(ModelManagerEvent::DownloadFinished {
                    pack_id,
                    result: res,
                });
            }
            ModelManagerCommand::DeletePack { pack_id } => {
                let res = delete_pack(&models_dir, &pack_id);
                emit(ModelManagerEvent::PackDeleted {
                    pack_id,
                    result: res,
                });
            }
            ModelManagerCommand::Shutdown => break,
        }
    }
}

fn is_gzip_file(path: &Path) -> bool {
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut magic = [0_u8; 2];
    f.read_exact(&mut magic).is_ok() && magic == [0x1F, 0x8B]
}

fn download_and_install_pack<F>(
    models_dir: &Path,
    vad_path: &Path,
    pack_id: &str,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(u64, Option<u64>),
{
    if pack_id == EMBEDDED_PACK_ID {
        return Ok(());
    }
    let urls = pack_download_urls(pack_id)
        .ok_or_else(|| format!("Неизвестный языковой пакет: {pack_id}"))?;

    fs::create_dir_all(models_dir)
        .map_err(|e| format!("Не удалось создать папку моделей: {e}"))?;

    let gz_part = models_dir.join(format!("{pack_id}.tzf.gz.part"));
    let tzf_tmp = models_dir.join(format!("{pack_id}.tzf.tmp"));
    let tzf_final = pack_tzf_path(models_dir, pack_id);

    let mut last_err = String::new();
    let mut downloaded = false;
    for url in &urls {
        if cancel.load(Ordering::Acquire) {
            let _ = fs::remove_file(&gz_part);
            return Err("Загрузка отменена".into());
        }
        match download_file_with_progress(url, &gz_part, cancel, |rec, tot| {
            on_progress(rec, tot);
        }) {
            Ok(()) => {
                if !is_gzip_file(&gz_part) {
                    let _ = fs::remove_file(&gz_part);
                    last_err = "Загруженный файл не является корректным gzip-архивом".into();
                    continue;
                }
                downloaded = true;
                break;
            }
            Err(err) => {
                let _ = fs::remove_file(&gz_part);
                if cancel.load(Ordering::Acquire) {
                    return Err("Загрузка отменена".into());
                }
                last_err = err;
            }
        }
    }

    if !downloaded {
        return Err(format!("Не удалось скачать пакет {pack_id}: {last_err}"));
    }

    // Потоковая распаковка gzip -> .tzf.tmp
    let unpack_res = (|| -> Result<(), String> {
        let src = File::open(&gz_part)
            .map_err(|e| format!("Не удалось открыть архив пакета: {e}"))?;
        let mut decoder = GzDecoder::new(src);
        let mut dst = File::create(&tzf_tmp)
            .map_err(|e| format!("Не удалось создать временный файл модели: {e}"))?;
        io::copy(&mut decoder, &mut dst)
            .map_err(|e| format!("Ошибка распаковки пакета {pack_id}: {e}"))?;
        dst.sync_all()
            .map_err(|e| format!("Ошибка записи пакета {pack_id}: {e}"))?;
        Ok(())
    })();
    let _ = fs::remove_file(&gz_part);

    if let Err(err) = unpack_res {
        let _ = fs::remove_file(&tzf_tmp);
        return Err(err);
    }

    if cancel.load(Ordering::Acquire) {
        let _ = fs::remove_file(&tzf_tmp);
        return Err("Загрузка отменена".into());
    }

    // Проверка целостности модели перед установкой.
    if let Err(err) = Models::load_file(&tzf_tmp, vad_path) {
        let _ = fs::remove_file(&tzf_tmp);
        return Err(format!("Скачанная модель {pack_id} повреждена: {err}"));
    }

    if let Err(err) = fs::rename(&tzf_tmp, &tzf_final) {
        let _ = fs::remove_file(&tzf_tmp);
        return Err(format!("Не удалось сохранить пакет {pack_id}: {err}"));
    }

    Ok(())
}

fn delete_pack(models_dir: &Path, pack_id: &str) -> Result<(), String> {
    if pack_id == EMBEDDED_PACK_ID {
        return Err("Встроенный пакет en-ru-uk нельзя удалить.".into());
    }
    let path = pack_tzf_path(models_dir, pack_id);
    if path.exists() {
        fs::remove_file(&path)
            .map_err(|e| format!("Не удалось удалить пакет {pack_id}: {e}"))?;
    }
    Ok(())
}
