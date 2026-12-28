use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::asr::catalog::EMBEDDED_PACK_ID;
use crate::hotkey::binding::{HotkeyBinding, TriggerMode};
use crate::i18n::{UiLanguage, tr};
use crate::storage::paths;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum InsertMode {
    #[default]
    PasteOnFinish,
    LiveTyping,
}

impl InsertMode {
    pub fn label_ru(self) -> &'static str {
        match self {
            InsertMode::PasteOnFinish => "Вставка по завершении",
            InsertMode::LiveTyping => "Печать на лету",
        }
    }

    pub fn label(self, lang: UiLanguage) -> &'static str {
        let s = tr(lang);
        match self {
            InsertMode::PasteOnFinish => s.insert_paste_full,
            InsertMode::LiveTyping => s.insert_live_full,
        }
    }

    pub fn all() -> [InsertMode; 2] {
        [InsertMode::PasteOnFinish, InsertMode::LiveTyping]
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LanguagePreference {
    #[default]
    Auto,
    Fixed(String),
}

impl LanguagePreference {
    pub fn is_auto(&self) -> bool {
        matches!(self, LanguagePreference::Auto)
    }

    pub fn fixed_lang(&self) -> Option<&str> {
        match self {
            LanguagePreference::Auto => None,
            LanguagePreference::Fixed(code) => Some(code.as_str()),
        }
    }
}

/// Устаревшее поле из старых конфигов Dictor — используется только для миграции при загрузке.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum LegacyLanguageMode {
    #[serde(alias = "AutoAll", alias = "Uk")]
    Auto,
    Ru,
    En,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserConfig {
    pub version: u32,
    pub first_run_completed: bool,
    pub hotkey: HotkeyBinding,
    pub trigger_mode: TriggerMode,
    pub hold_threshold_ms: u32,
    pub input_device_id: Option<String>,
    pub insert_mode: InsertMode,
    pub active_pack_id: String,
    pub language_preference: LanguagePreference,
    #[serde(default)]
    pub ui_language: UiLanguage,
    pub auto_detect_all_packs: bool,
    pub enable_paragraphing: bool,
    pub show_live_text: bool,
    pub sound_cues: bool,
    pub autostart: bool,
    pub persist_history: bool,
    pub auto_check_updates: bool,
    pub last_update_check_unix_ms: u64,
    #[serde(skip_serializing, rename = "language_mode")]
    legacy_language_mode: Option<LegacyLanguageMode>,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            version: 2,
            first_run_completed: false,
            hotkey: HotkeyBinding::default(),
            trigger_mode: TriggerMode::Hybrid,
            hold_threshold_ms: 300,
            input_device_id: None,
            insert_mode: InsertMode::PasteOnFinish,
            active_pack_id: EMBEDDED_PACK_ID.to_string(),
            language_preference: LanguagePreference::Auto,
            ui_language: UiLanguage::Auto,
            auto_detect_all_packs: true,
            enable_paragraphing: true,
            show_live_text: true,
            sound_cues: true,
            autostart: false,
            persist_history: true,
            // В форке отключаем автообновление из upstream, чтобы бинарник не перезаписался оригинальным dictor.exe.
            auto_check_updates: false,
            last_update_check_unix_ms: 0,
            legacy_language_mode: None,
        }
    }
}

impl UserConfig {
    pub fn sanitized(mut self) -> Self {
        if let Some(legacy) = self.legacy_language_mode.take()
            && self.version < 2
        {
            self.language_preference = match legacy {
                LegacyLanguageMode::Auto => LanguagePreference::Auto,
                LegacyLanguageMode::Ru => LanguagePreference::Fixed("ru".into()),
                LegacyLanguageMode::En => LanguagePreference::Fixed("en".into()),
            };
        }
        self.version = 2;
        self.hold_threshold_ms = self.hold_threshold_ms.clamp(150, 1000);
        self.hotkey = self.hotkey.normalized();
        if !self.hotkey.is_valid() {
            self.hotkey = HotkeyBinding::default();
        }
        if self.active_pack_id.trim().is_empty() {
            self.active_pack_id = EMBEDDED_PACK_ID.to_string();
        }
        if let LanguagePreference::Fixed(code) = &mut self.language_preference {
            let trimmed = code.trim();
            if trimmed.is_empty() {
                self.language_preference = LanguagePreference::Auto;
            } else {
                *code = trimmed.to_string();
            }
        }
        self
    }

    pub fn load_default_location() -> Self {
        match paths::config_file_path() {
            Ok(path) => Self::load_from(&path),
            Err(_) => Self::default(),
        }
    }

    pub fn save_default_location(&self) -> io::Result<()> {
        let path = paths::config_file_path()?;
        self.save_to(&path)
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str::<Self>(&raw)
            .map(Self::sanitized)
            .unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        let sanitized = self.clone().sanitized();
        let json = serde_json::to_vec_pretty(&sanitized)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        paths::atomic_write(path, &json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("slovotok_test_{nanos}"))
            .join(name)
    }

    #[test]
    fn defaults_and_sanitization() {
        let cfg = UserConfig {
            hold_threshold_ms: 20,
            active_pack_id: "   ".into(),
            hotkey: HotkeyBinding {
                modifiers: vec![],
                key: None,
            },
            ..Default::default()
        };
        let s = cfg.sanitized();
        assert_eq!(s.hold_threshold_ms, 150);
        assert_eq!(s.hotkey, HotkeyBinding::default());
        assert_eq!(s.trigger_mode, TriggerMode::Hybrid);
        assert_eq!(s.active_pack_id, EMBEDDED_PACK_ID);
        assert!(!s.auto_check_updates);
    }

    #[test]
    fn roundtrip_save_and_load() {
        let path = temp_path("config.json");
        let mut cfg = UserConfig {
            first_run_completed: true,
            language_preference: LanguagePreference::Fixed("ru".into()),
            insert_mode: InsertMode::LiveTyping,
            sound_cues: false,
            ..Default::default()
        };
        cfg.save_to(&path).expect("save config");
        cfg.language_preference = LanguagePreference::Fixed("en".into());
        cfg.save_to(&path).expect("replace config");

        let loaded = UserConfig::load_from(&path);
        assert_eq!(loaded, cfg);

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn migrates_legacy_language_mode() {
        let json_ru = r#"{"version":1,"language_mode":"Ru","sound_cues":false,"first_run_completed":true}"#;
        let cfg: UserConfig = serde_json::from_str(json_ru).unwrap();
        let cfg = cfg.sanitized();
        assert_eq!(cfg.language_preference, LanguagePreference::Fixed("ru".into()));
        assert!(!cfg.sound_cues);
        assert!(cfg.first_run_completed);

        let json_auto = r#"{"version":1,"language_mode":"AutoAll"}"#;
        let cfg: UserConfig = serde_json::from_str(json_auto).unwrap();
        let cfg = cfg.sanitized();
        assert_eq!(cfg.language_preference, LanguagePreference::Auto);
        assert_eq!(cfg.ui_language, UiLanguage::Auto);
    }

    #[test]
    fn ui_language_roundtrip_and_backward_compat() {
        let path = temp_path("config_ui_lang.json");
        let cfg = UserConfig {
            ui_language: UiLanguage::Zh,
            ..Default::default()
        };
        cfg.save_to(&path).expect("save config");
        let loaded = UserConfig::load_from(&path);
        assert_eq!(loaded.ui_language, UiLanguage::Zh);
        let _ = fs::remove_dir_all(path.parent().unwrap());

        let legacy_json = r#"{"version":2,"sound_cues":true}"#;
        let parsed: UserConfig = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(parsed.sanitized().ui_language, UiLanguage::Auto);
    }
}
