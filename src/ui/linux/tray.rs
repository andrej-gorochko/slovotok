use std::sync::Arc;

use crossbeam_channel::Sender;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, MenuItem, StandardItem, SubMenu};
use ksni::{Icon, ToolTip, Tray};

use crate::asr::catalog::lang_label_with_code;
use crate::i18n::{UiLanguage, fmt_tray_press, tr};
use crate::storage::config::{InsertMode, LanguagePreference};
use crate::storage::history::HistoryItem;
use crate::storage::logger::{LogLevel, log_event};
use crate::ui::icon::{IconState, render_status_rgba};
use crate::ui::linux::WakeHandle;

#[derive(Clone, Debug)]
pub enum TrayAction {
    ToggleDictation,
    OpenSettings,
    OpenLanguages,
    OpenDictionary,
    OpenHistory,
    TogglePause,
    SetInsertMode(InsertMode),
    SetLanguage(LanguagePreference),
    SetUiLanguage(UiLanguage),
    CopyHistory(usize),
    OpenRecordings,
    RecoverRecording,
    ImportAudio,
    Exit,
}

fn truncate_preview(s: &str, max_chars: usize) -> String {
    let clean = s.replace(['\r', '\n'], " ");
    let mut chars = clean.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}...")
    } else {
        collected
    }
}

/// Converts a 32x32 non-premultiplied RGBA buffer into StatusNotifierItem ARGB32 (network byte order).
fn rgba_to_argb32(rgba: &[u8]) -> Vec<u8> {
    let mut argb = Vec::with_capacity(rgba.len());
    for px in rgba.as_chunks::<4>().0 {
        argb.push(px[3]); // A
        argb.push(px[0]); // R
        argb.push(px[1]); // G
        argb.push(px[2]); // B
    }
    argb
}

struct SlovotokTray {
    action_tx: Sender<TrayAction>,
    wake: WakeHandle,
    state: IconState,
    hotkey_label: String,
    ui_lang: UiLanguage,
    paused: bool,
    insert_mode: InsertMode,
    language_pref: LanguagePreference,
    installed_langs: Vec<(String, String)>,
    history: Vec<HistoryItem>,
    icon_idle: Arc<Vec<u8>>,
    icon_listening: Arc<Vec<u8>>,
    icon_paused: Arc<Vec<u8>>,
}

impl SlovotokTray {
    fn emit(&self, action: TrayAction) {
        let _ = self.action_tx.send(action);
        self.wake.post();
    }

    fn tooltip_text(&self) -> String {
        let s = tr(self.ui_lang);
        match self.state {
            IconState::Idle => {
                if self.hotkey_label.is_empty() {
                    s.tray_ready.to_string()
                } else {
                    fmt_tray_press(self.ui_lang, &self.hotkey_label)
                }
            }
            IconState::Listening => s.tray_listening.to_string(),
            IconState::Paused => s.tray_paused.to_string(),
        }
    }
}

impl Tray for SlovotokTray {
    fn id(&self) -> String {
        "slovotok".to_string()
    }

    fn title(&self) -> String {
        tr(self.ui_lang).app_name.to_string()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let data = match self.state {
            IconState::Idle => (*self.icon_idle).clone(),
            IconState::Listening => (*self.icon_listening).clone(),
            IconState::Paused => (*self.icon_paused).clone(),
        };
        vec![Icon {
            width: 32,
            height: 32,
            data,
        }]
    }

    fn tool_tip(&self) -> ToolTip {
        let s = tr(self.ui_lang);
        ToolTip {
            title: s.app_name.to_string(),
            description: self.tooltip_text(),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.emit(TrayAction::OpenSettings);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let s = tr(self.ui_lang);

        let mode_submenu = vec![
            CheckmarkItem {
                label: s.insert_paste_full.to_string(),
                checked: self.insert_mode == InsertMode::PasteOnFinish,
                activate: Box::new(|this: &mut Self| {
                    this.emit(TrayAction::SetInsertMode(InsertMode::PasteOnFinish));
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: s.insert_live_full.to_string(),
                checked: self.insert_mode == InsertMode::LiveTyping,
                activate: Box::new(|this: &mut Self| {
                    this.emit(TrayAction::SetInsertMode(InsertMode::LiveTyping));
                }),
                ..Default::default()
            }
            .into(),
        ];

        let mut lang_submenu: Vec<MenuItem<Self>> = Vec::new();
        lang_submenu.push(
            CheckmarkItem {
                label: s.lang_auto.to_string(),
                checked: self.language_pref.is_auto(),
                activate: Box::new(|this: &mut Self| {
                    this.emit(TrayAction::SetLanguage(LanguagePreference::Auto));
                }),
                ..Default::default()
            }
            .into(),
        );
        lang_submenu.push(MenuItem::Separator);
        for (_, code) in self.installed_langs.iter().take(40) {
            let code_owned = code.clone();
            let checked = self
                .language_pref
                .fixed_lang()
                .is_some_and(|f| f.eq_ignore_ascii_case(&code_owned));
            lang_submenu.push(
                CheckmarkItem {
                    label: lang_label_with_code(&code_owned),
                    checked,
                    activate: Box::new(move |this: &mut Self| {
                        this.emit(TrayAction::SetLanguage(LanguagePreference::Fixed(
                            code_owned.clone(),
                        )));
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }

        let ui_lang_submenu: Vec<MenuItem<Self>> = UiLanguage::all()
            .into_iter()
            .map(|lang| {
                CheckmarkItem {
                    label: lang.menu_label(),
                    checked: self.ui_lang == lang,
                    activate: Box::new(move |this: &mut Self| {
                        this.emit(TrayAction::SetUiLanguage(lang));
                    }),
                    ..Default::default()
                }
                .into()
            })
            .collect();

        let mut history_submenu: Vec<MenuItem<Self>> = Vec::new();
        if self.history.is_empty() {
            history_submenu.push(
                StandardItem {
                    label: s.tray_history_empty.to_string(),
                    enabled: false,
                    ..Default::default()
                }
                .into(),
            );
        } else {
            for (idx, item) in self.history.iter().enumerate().take(10) {
                history_submenu.push(
                    StandardItem {
                        label: truncate_preview(&item.text, 52),
                        activate: Box::new(move |this: &mut Self| {
                            this.emit(TrayAction::CopyHistory(idx));
                        }),
                        ..Default::default()
                    }
                    .into(),
                );
            }
            history_submenu.push(MenuItem::Separator);
            history_submenu.push(
                StandardItem {
                    label: s.tray_all_history.to_string(),
                    activate: Box::new(|this: &mut Self| {
                        this.emit(TrayAction::OpenHistory);
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }

        vec![
            StandardItem {
                label: s.tray_toggle_dictation.to_string(),
                activate: Box::new(|this: &mut Self| {
                    this.emit(TrayAction::ToggleDictation);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: s.tray_settings.to_string(),
                activate: Box::new(|this: &mut Self| {
                    this.emit(TrayAction::OpenSettings);
                }),
                ..Default::default()
            }
            .into(),
            SubMenu {
                label: s.tray_input_mode.to_string(),
                submenu: mode_submenu,
                ..Default::default()
            }
            .into(),
            SubMenu {
                label: s.tray_rec_lang.to_string(),
                submenu: lang_submenu,
                ..Default::default()
            }
            .into(),
            SubMenu {
                label: s.tray_ui_lang.to_string(),
                submenu: ui_lang_submenu,
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: s.tray_languages.to_string(),
                activate: Box::new(|this: &mut Self| {
                    this.emit(TrayAction::OpenLanguages);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: s.tray_dictionary.to_string(),
                activate: Box::new(|this: &mut Self| {
                    this.emit(TrayAction::OpenDictionary);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: s.tray_import_audio.to_string(),
                activate: Box::new(|this: &mut Self| {
                    this.emit(TrayAction::ImportAudio);
                }),
                ..Default::default()
            }
            .into(),
            SubMenu {
                label: s.tray_history.to_string(),
                submenu: history_submenu,
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: s.tray_open_recordings.to_string(),
                activate: Box::new(|this: &mut Self| {
                    this.emit(TrayAction::OpenRecordings);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: s.tray_recover_recording.to_string(),
                activate: Box::new(|this: &mut Self| {
                    this.emit(TrayAction::RecoverRecording);
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: s.tray_pause.to_string(),
                checked: self.paused,
                activate: Box::new(|this: &mut Self| {
                    this.emit(TrayAction::TogglePause);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: s.tray_exit.to_string(),
                activate: Box::new(|this: &mut Self| {
                    this.emit(TrayAction::Exit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub struct TrayController {
    handle: Option<Handle<SlovotokTray>>,
    ui_lang: UiLanguage,
}

impl TrayController {
    pub fn install(
        action_tx: Sender<TrayAction>,
        wake: WakeHandle,
        ui_lang: UiLanguage,
    ) -> Result<Self, String> {
        let tray = SlovotokTray {
            action_tx,
            wake,
            state: IconState::Idle,
            hotkey_label: String::new(),
            ui_lang,
            paused: false,
            insert_mode: InsertMode::PasteOnFinish,
            language_pref: LanguagePreference::Auto,
            installed_langs: Vec::new(),
            history: Vec::new(),
            icon_idle: Arc::new(rgba_to_argb32(&render_status_rgba(IconState::Idle))),
            icon_listening: Arc::new(rgba_to_argb32(&render_status_rgba(IconState::Listening))),
            icon_paused: Arc::new(rgba_to_argb32(&render_status_rgba(IconState::Paused))),
        };

        let handle = match tray.spawn() {
            Ok(h) => Some(h),
            Err(err) => {
                log_event(
                    LogLevel::Warn,
                    "tray",
                    format!(
                        "StatusNotifierItem tray unavailable; continuing without tray icon: {err}"
                    ),
                );
                None
            }
        };

        Ok(Self { handle, ui_lang })
    }

    pub fn set_state(&mut self, state: IconState, hotkey_label: &str) {
        let hk = hotkey_label.to_string();
        if let Some(handle) = &self.handle {
            let _ = handle.update(|tray| {
                tray.state = state;
                tray.hotkey_label = hk;
            });
        }
    }

    pub fn set_ui_language(&mut self, lang: UiLanguage) {
        self.ui_lang = lang;
        if let Some(handle) = &self.handle {
            let _ = handle.update(|tray| {
                tray.ui_lang = lang;
            });
        }
    }

    pub fn sync_menu_state(
        &mut self,
        paused: bool,
        insert_mode: InsertMode,
        language_pref: &LanguagePreference,
        installed_langs: &[(String, String)],
        history: &[HistoryItem],
        ui_lang: UiLanguage,
    ) {
        self.ui_lang = ui_lang;
        let pref = language_pref.clone();
        let langs = installed_langs.to_vec();
        let hist = history.to_vec();
        if let Some(handle) = &self.handle {
            let _ = handle.update(|tray| {
                tray.paused = paused;
                tray.insert_mode = insert_mode;
                tray.language_pref = pref;
                tray.installed_langs = langs;
                tray.history = hist;
                tray.ui_lang = ui_lang;
            });
        }
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.shutdown().wait();
        }
    }
}
