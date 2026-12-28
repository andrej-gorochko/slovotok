use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;

use tinyasr::{Files, Models};

use crate::asr::assets::{decompress_embedded_models, ensure_aux_files_on_disk};
use crate::asr::catalog::EMBEDDED_PACK_ID;
use crate::asr::lid::LanguageDetector;
use crate::asr::model_manager::pack_tzf_path;
use crate::storage::paths;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AsrCpuProfile {
    pub logical_cores: usize,
    pub threads: usize,
    pub low_cpu: bool,
}

impl AsrCpuProfile {
    /// Использует до четырёх потоков и резервирует ядро, когда доступно больше одного.
    pub fn for_logical_cores(cores: usize) -> Self {
        let logical_cores = cores.max(1);
        let threads = logical_cores.saturating_sub(1).clamp(1, 4);
        let low_cpu = logical_cores <= 4;
        Self {
            logical_cores,
            threads,
            low_cpu,
        }
    }

    pub fn detect() -> Self {
        #[allow(unused_mut)]
        let mut cores = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        #[cfg(target_os = "windows")]
        {
            use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessAffinityMask};
            let mut process_mask = 0;
            let mut system_mask = 0;
            if unsafe {
                GetProcessAffinityMask(GetCurrentProcess(), &mut process_mask, &mut system_mask)
            }
            .is_ok()
                && process_mask != 0
            {
                cores = cores.min(process_mask.count_ones() as usize);
            }
        }
        Self::for_logical_cores(cores)
    }
}

struct CachedPack {
    pack_id: String,
    para_enabled: bool,
    models: Arc<Models>,
}

#[derive(Clone)]
pub struct AsrEngine {
    embedded_para: Arc<Models>,
    embedded_plain: Arc<Mutex<Option<Arc<Models>>>>,
    external_cache: Arc<Mutex<Option<CachedPack>>>,
    embedded_asr_bytes: Arc<Vec<u8>>,
    embedded_vad_bytes: Arc<Vec<u8>>,
    lid: LanguageDetector,
    models_dir: PathBuf,
    vad_path: PathBuf,
    para_path: PathBuf,
    cpu_profile: AsrCpuProfile,
}

impl AsrEngine {
    /// Загружает встроенные в `.exe` модели `en-ru-uk`, `Silero VAD`, `tinylid` и `tinypar`.
    pub fn load_embedded() -> Result<Self, String> {
        let bytes = decompress_embedded_models()?;
        let cpu_profile = AsrCpuProfile::detect();

        let mut models = Models::load(Files {
            asr: &bytes.asr,
            vad: &bytes.vad,
        })
        .map_err(|e| format!("Ошибка инициализации tinyasr: {e}"))?;
        models
            .set_para(Some(&bytes.para))
            .map_err(|e| format!("Ошибка инициализации tinypar: {e}"))?;
        models.set_threads(cpu_profile.threads);

        let lid = LanguageDetector::load(&bytes.lid, &bytes.vad, cpu_profile.threads)?;

        let models_dir = paths::models_dir()
            .unwrap_or_else(|_| std::env::temp_dir().join("Slovotok").join("models"));
        let (vad_path, para_path) =
            ensure_aux_files_on_disk(&models_dir, &bytes.vad, &bytes.para)?;

        Ok(Self {
            embedded_para: Arc::new(models),
            embedded_plain: Arc::new(Mutex::new(None)),
            external_cache: Arc::new(Mutex::new(None)),
            embedded_asr_bytes: Arc::new(bytes.asr),
            embedded_vad_bytes: Arc::new(bytes.vad),
            lid,
            models_dir,
            vad_path,
            para_path,
            cpu_profile,
        })
    }

    /// Возвращает встроенный пакет `en-ru-uk` с `tinypar`.
    pub fn models(&self) -> &Arc<Models> {
        &self.embedded_para
    }

    /// Возвращает `Arc<Models>` для любого установленного пакета (встроенного или скачанного).
    pub fn models_for_pack(
        &self,
        pack_id: &str,
        enable_paragraphing: bool,
    ) -> Result<Arc<Models>, String> {
        if pack_id == EMBEDDED_PACK_ID {
            if enable_paragraphing {
                return Ok(self.embedded_para.clone());
            }
            let mut plain = self.embedded_plain.lock().unwrap();
            if let Some(m) = plain.as_ref() {
                return Ok(m.clone());
            }
            let mut models = Models::load(Files {
                asr: &self.embedded_asr_bytes,
                vad: &self.embedded_vad_bytes,
            })
            .map_err(|e| format!("Ошибка инициализации tinyasr: {e}"))?;
            models.set_threads(self.cpu_profile.threads);
            let arc = Arc::new(models);
            *plain = Some(arc.clone());
            return Ok(arc);
        }

        let mut cache = self.external_cache.lock().unwrap();
        if let Some(entry) = cache.as_ref()
            && entry.pack_id == pack_id
            && entry.para_enabled == enable_paragraphing
        {
            return Ok(entry.models.clone());
        }

        let tzf_path = pack_tzf_path(&self.models_dir, pack_id);
        let mut models = Models::load_file(&tzf_path, &self.vad_path)
            .map_err(|e| format!("Не удалось загрузить пакет {pack_id}: {e}"))?;
        if enable_paragraphing {
            models
                .set_para_file(Some(&self.para_path))
                .map_err(|e| format!("Ошибка подключения tinypar к {pack_id}: {e}"))?;
        }
        models.set_threads(self.cpu_profile.threads);
        let arc = Arc::new(models);
        *cache = Some(CachedPack {
            pack_id: pack_id.to_string(),
            para_enabled: enable_paragraphing,
            models: arc.clone(),
        });
        Ok(arc)
    }

    pub fn evict_cached_pack(&self, pack_id: &str) {
        let mut cache = self.external_cache.lock().unwrap();
        if cache.as_ref().is_some_and(|c| c.pack_id == pack_id) {
            *cache = None;
        }
    }

    pub fn lid(&self) -> &LanguageDetector {
        &self.lid
    }

    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    pub fn vad_path(&self) -> &Path {
        &self.vad_path
    }

    pub fn cpu_profile(&self) -> AsrCpuProfile {
        self.cpu_profile
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_profile_reserves_core_and_enables_low_cpu_on_weak_machines() {
        let p1 = AsrCpuProfile::for_logical_cores(1);
        assert_eq!(p1.threads, 1);
        assert!(p1.low_cpu);

        let p2 = AsrCpuProfile::for_logical_cores(2);
        assert_eq!(p2.threads, 1);
        assert!(p2.low_cpu);

        let p4 = AsrCpuProfile::for_logical_cores(4);
        assert_eq!(p4.threads, 3);
        assert!(p4.low_cpu);

        let p5 = AsrCpuProfile::for_logical_cores(5);
        assert_eq!(p5.threads, 4);
        assert!(!p5.low_cpu);

        let p20 = AsrCpuProfile::for_logical_cores(20);
        assert_eq!(p20.threads, 4);
        assert!(!p20.low_cpu);
    }
}
