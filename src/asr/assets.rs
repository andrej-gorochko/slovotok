use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;

use crate::storage::paths;

const EN_RU_UK_TZF_GZ: &[u8] = include_bytes!("../../assets/models/en-ru-uk.tzf.gz");
const SILERO_VAD_ONNX_GZ: &[u8] = include_bytes!("../../assets/models/silero_vad.onnx.gz");
const TINYLID_BIN_GZ: &[u8] = include_bytes!("../../assets/models/tinylid.bin.gz");
const TINYPAR_TPAR_GZ: &[u8] = include_bytes!("../../assets/models/tinypar.tpar.gz");

pub struct EmbeddedModelBytes {
    pub asr: Vec<u8>,
    pub vad: Vec<u8>,
    pub lid: Vec<u8>,
    pub para: Vec<u8>,
}

/// Распаковывает встроенные `.gz` модели в память (полностью офлайн).
pub fn decompress_embedded_models() -> Result<EmbeddedModelBytes, String> {
    let asr = gunzip(EN_RU_UK_TZF_GZ, "en-ru-uk.tzf.gz")?;
    let vad = gunzip(SILERO_VAD_ONNX_GZ, "silero_vad.onnx.gz")?;
    let lid = gunzip(TINYLID_BIN_GZ, "tinylid.bin.gz")?;
    let para = gunzip(TINYPAR_TPAR_GZ, "tinypar.tpar.gz")?;
    Ok(EmbeddedModelBytes {
        asr,
        vad,
        lid,
        para,
    })
}

/// Однократно сохраняет `silero_vad.onnx` и `tinypar.tpar` на диск,
/// чтобы внешние `.tzf`-пакеты могли загружаться потоково через `Models::load_file`.
pub fn ensure_aux_files_on_disk(
    models_dir: &Path,
    vad: &[u8],
    para: &[u8],
) -> Result<(PathBuf, PathBuf), String> {
    fs::create_dir_all(models_dir)
        .map_err(|e| format!("Не удалось создать папку моделей {}: {e}", models_dir.display()))?;

    let vad_path = models_dir.join("silero_vad.onnx");
    let para_path = models_dir.join("tinypar.tpar");

    write_if_changed(&vad_path, vad)?;
    write_if_changed(&para_path, para)?;

    Ok((vad_path, para_path))
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let up_to_date = fs::metadata(path)
        .map(|m| m.is_file() && m.len() == bytes.len() as u64)
        .unwrap_or(false);
    if !up_to_date {
        paths::atomic_write(path, bytes)
            .map_err(|e| format!("Не удалось сохранить {}: {e}", path.display()))?;
    }
    Ok(())
}

fn gunzip(compressed: &[u8], label: &str) -> Result<Vec<u8>, String> {
    let mut decoder = GzDecoder::new(compressed);
    let mut out = Vec::with_capacity(compressed.len().saturating_mul(2));
    decoder
        .read_to_end(&mut out)
        .map_err(|e| format!("Ошибка распаковки встроенной модели {label}: {e}"))?;
    Ok(out)
}
