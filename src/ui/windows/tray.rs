use crate::asr::catalog::lang_label_with_code;
use crate::clipboard::paste::copy_text_to_clipboard;
use crate::i18n::{UiLanguage, fmt_tray_press, tr};
use crate::storage::config::{InsertMode, LanguagePreference};
use crate::storage::history::HistoryItem;
use super::WM_APP_TRAY_CALLBACK;
use crate::ui::icon::{IconState, create_status_icon, create_status_icon_with_badge};
use crate::update::UpdateStatus;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CopyIcon, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, HICON, HMENU,
    MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, PostMessageW,
    SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TrackPopupMenu, WM_NULL,
};
use windows::core::PCWSTR;

pub const CMD_OPEN_SETTINGS: usize = 1001;
pub const CMD_TOGGLE_PAUSE: usize = 1002;
pub const CMD_EXIT: usize = 1003;
const CMD_OPEN_RECORDINGS: usize = 1004;
const CMD_RECOVER_RECORDING: usize = 1005;
const CMD_IMPORT_AUDIO: usize = 1006;
const CMD_OPEN_LANGUAGES: usize = 1008;
const CMD_OPEN_DICTIONARY: usize = 1009;
const CMD_OPEN_HISTORY: usize = 1010;
const CMD_MODE_PASTE: usize = 1011;
const CMD_MODE_LIVE: usize = 1012;
const CMD_LANG_AUTO: usize = 1013;
const CMD_TOGGLE_DICTATION: usize = 1014;
pub const CMD_HISTORY_BASE: usize = 2000;
const CMD_LANG_BASE: usize = 3000;
const CMD_UI_LANG_BASE: usize = 4000;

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

pub struct TrayController {
    hwnd: HWND,
    icon_idle: HICON,
    icon_idle_update: HICON,
    icon_listening: HICON,
    icon_paused: HICON,
    current_state: IconState,
    ui_lang: UiLanguage,
    installed: bool,
}

fn copy_wide_slice(dst: &mut [u16], text: &str) {
    dst.fill(0);
    for (i, unit) in text
        .encode_utf16()
        .take(dst.len().saturating_sub(1))
        .enumerate()
    {
        dst[i] = unit;
    }
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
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

impl TrayController {
    pub fn install(hwnd: HWND) -> Result<Self, String> {
        let icon_idle = unsafe {
            GetModuleHandleW(None)
                .and_then(|instance| CopyIcon(crate::ui::icon::app_icon(instance.into())))
        }
        .ok()
        .map_or_else(|| create_status_icon(IconState::Idle), Ok)?;
        let icon_idle_update = create_status_icon_with_badge(IconState::Idle, true)?;
        let icon_listening = create_status_icon(IconState::Listening)?;
        let icon_paused = create_status_icon(IconState::Paused)?;

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_APP_TRAY_CALLBACK,
            hIcon: icon_idle,
            ..Default::default()
        };
        let ui_lang = UiLanguage::Auto;
        copy_wide_slice(&mut nid.szTip, tr(ui_lang).tray_ready);

        unsafe {
            if !Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                let _ = DestroyIcon(icon_idle);
                let _ = DestroyIcon(icon_idle_update);
                let _ = DestroyIcon(icon_listening);
                let _ = DestroyIcon(icon_paused);
                return Err("Failed to add tray icon".into());
            }
        }

        Ok(Self {
            hwnd,
            icon_idle,
            icon_idle_update,
            icon_listening,
            icon_paused,
            current_state: IconState::Idle,
            ui_lang,
            installed: true,
        })
    }

    pub fn set_ui_language(&mut self, lang: UiLanguage) {
        self.ui_lang = lang;
    }

    pub fn set_state(&mut self, state: IconState, hotkey_label: &str) {
        if !self.installed {
            return;
        }
        self.current_state = state;
        let s = tr(self.ui_lang);
        let (hicon, tip) = match state {
            IconState::Idle => (self.icon_idle, fmt_tray_press(self.ui_lang, hotkey_label)),
            IconState::Listening => (self.icon_listening, s.tray_listening.to_string()),
            IconState::Paused => (self.icon_paused, s.tray_paused.to_string()),
        };
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP,
            hIcon: hicon,
            ..Default::default()
        };
        copy_wide_slice(&mut nid.szTip, &tip);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn set_update_status(&mut self, _status: &UpdateStatus, hotkey_label: &str) {
        self.set_state(self.current_state, hotkey_label);
    }

    pub fn show_context_menu(
        &self,
        paused: bool,
        insert_mode: InsertMode,
        language_pref: &LanguagePreference,
        installed_langs: &[(String, String)],
        history: &[HistoryItem],
    ) -> Option<TrayAction> {
        unsafe {
            let s = tr(self.ui_lang);
            let menu: HMENU = CreatePopupMenu().ok()?;
            let sub_mode: HMENU = CreatePopupMenu().ok()?;
            let sub_lang: HMENU = CreatePopupMenu().ok()?;
            let sub_ui_lang: HMENU = CreatePopupMenu().ok()?;
            let sub_history: HMENU = CreatePopupMenu().ok()?;

            // Подменю режима ввода
            let paste_w = wide_null(s.insert_paste);
            let live_w = wide_null(s.insert_live);
            let _ = AppendMenuW(
                sub_mode,
                MF_STRING
                    | if insert_mode == InsertMode::PasteOnFinish {
                        MF_CHECKED
                    } else {
                        MF_UNCHECKED
                    },
                CMD_MODE_PASTE,
                PCWSTR(paste_w.as_ptr()),
            );
            let _ = AppendMenuW(
                sub_mode,
                MF_STRING
                    | if insert_mode == InsertMode::LiveTyping {
                        MF_CHECKED
                    } else {
                        MF_UNCHECKED
                    },
                CMD_MODE_LIVE,
                PCWSTR(live_w.as_ptr()),
            );

            // Подменю языка распознавания
            let auto_label = format!("{} (tinylid)", s.lang_auto_word);
            let auto_w = wide_null(&auto_label);
            let _ = AppendMenuW(
                sub_lang,
                MF_STRING
                    | if language_pref.is_auto() {
                        MF_CHECKED
                    } else {
                        MF_UNCHECKED
                    },
                CMD_LANG_AUTO,
                PCWSTR(auto_w.as_ptr()),
            );
            let _ = AppendMenuW(sub_lang, MF_SEPARATOR, 0, PCWSTR::null());
            let langs_shown: Vec<String> = installed_langs
                .iter()
                .take(40)
                .map(|(_, l)| l.clone())
                .collect();
            for (idx, code) in langs_shown.iter().enumerate() {
                let checked = language_pref
                    .fixed_lang()
                    .is_some_and(|f| f.eq_ignore_ascii_case(code));
                let lbl_w = wide_null(&lang_label_with_code(code));
                let _ = AppendMenuW(
                    sub_lang,
                    MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED },
                    CMD_LANG_BASE + idx,
                    PCWSTR(lbl_w.as_ptr()),
                );
            }

            // Подменю языка интерфейса
            let ui_langs = UiLanguage::all();
            for (idx, lang) in ui_langs.iter().enumerate() {
                let checked = *lang == self.ui_lang;
                let lbl_w = wide_null(&lang.menu_label());
                let _ = AppendMenuW(
                    sub_ui_lang,
                    MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED },
                    CMD_UI_LANG_BASE + idx,
                    PCWSTR(lbl_w.as_ptr()),
                );
            }

            // Подменю истории
            if history.is_empty() {
                let empty_w = wide_null(s.tray_history_empty);
                let _ = AppendMenuW(
                    sub_history,
                    MF_STRING | MF_GRAYED,
                    0,
                    PCWSTR(empty_w.as_ptr()),
                );
            } else {
                for (idx, item) in history.iter().enumerate().take(10) {
                    let preview = truncate_preview(&item.text, 52);
                    let label_w = wide_null(&preview);
                    let _ = AppendMenuW(
                        sub_history,
                        MF_STRING,
                        CMD_HISTORY_BASE + idx,
                        PCWSTR(label_w.as_ptr()),
                    );
                }
                let _ = AppendMenuW(sub_history, MF_SEPARATOR, 0, PCWSTR::null());
                let all_hist_w = wide_null(s.tray_all_history);
                let _ = AppendMenuW(
                    sub_history,
                    MF_STRING,
                    CMD_OPEN_HISTORY,
                    PCWSTR(all_hist_w.as_ptr()),
                );
            }

            let toggle_w = wide_null(s.tray_toggle_dictation);
            let open_w = wide_null(s.tray_settings);
            let langs_w = wide_null(s.tray_languages);
            let dict_w = wide_null(s.tray_dictionary);
            let mode_w = wide_null(s.tray_input_mode);
            let lang_w = wide_null(s.tray_rec_lang);
            let ui_lang_w = wide_null(s.tray_ui_lang);
            let import_w = wide_null(s.tray_import_audio);
            let hist_w = wide_null(s.tray_history);
            let recordings_w = wide_null(s.tray_open_recordings);
            let recovery_w = wide_null(s.tray_recover_recording);
            let pause_w = wide_null(s.tray_pause);
            let exit_w = wide_null(s.tray_exit);

            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_TOGGLE_DICTATION,
                PCWSTR(toggle_w.as_ptr()),
            );
            let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN_SETTINGS, PCWSTR(open_w.as_ptr()));
            let _ = AppendMenuW(
                menu,
                MF_POPUP,
                sub_mode.0 as usize,
                PCWSTR(mode_w.as_ptr()),
            );
            let _ = AppendMenuW(
                menu,
                MF_POPUP,
                sub_lang.0 as usize,
                PCWSTR(lang_w.as_ptr()),
            );
            let _ = AppendMenuW(
                menu,
                MF_POPUP,
                sub_ui_lang.0 as usize,
                PCWSTR(ui_lang_w.as_ptr()),
            );
            let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN_LANGUAGES, PCWSTR(langs_w.as_ptr()));
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_OPEN_DICTIONARY,
                PCWSTR(dict_w.as_ptr()),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, CMD_IMPORT_AUDIO, PCWSTR(import_w.as_ptr()));
            let _ = AppendMenuW(
                menu,
                MF_POPUP,
                sub_history.0 as usize,
                PCWSTR(hist_w.as_ptr()),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_OPEN_RECORDINGS,
                PCWSTR(recordings_w.as_ptr()),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_RECOVER_RECORDING,
                PCWSTR(recovery_w.as_ptr()),
            );
            let pause_flag = if paused { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(
                menu,
                MF_STRING | pause_flag,
                CMD_TOGGLE_PAUSE,
                PCWSTR(pause_w.as_ptr()),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, CMD_EXIT, PCWSTR(exit_w.as_ptr()));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);

            let cmd = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                pt.x,
                pt.y,
                Some(0),
                self.hwnd,
                None,
            );
            let _ = PostMessageW(
                Some(self.hwnd),
                WM_NULL,
                Default::default(),
                Default::default(),
            );
            let _ = DestroyMenu(menu);

            let chosen = cmd.0 as usize;
            match chosen {
                CMD_TOGGLE_DICTATION => Some(TrayAction::ToggleDictation),
                CMD_OPEN_SETTINGS => Some(TrayAction::OpenSettings),
                CMD_OPEN_LANGUAGES => Some(TrayAction::OpenLanguages),
                CMD_OPEN_DICTIONARY => Some(TrayAction::OpenDictionary),
                CMD_OPEN_HISTORY => Some(TrayAction::OpenHistory),
                CMD_MODE_PASTE => Some(TrayAction::SetInsertMode(InsertMode::PasteOnFinish)),
                CMD_MODE_LIVE => Some(TrayAction::SetInsertMode(InsertMode::LiveTyping)),
                CMD_LANG_AUTO => Some(TrayAction::SetLanguage(LanguagePreference::Auto)),
                CMD_IMPORT_AUDIO => Some(TrayAction::ImportAudio),
                CMD_TOGGLE_PAUSE => Some(TrayAction::TogglePause),
                CMD_OPEN_RECORDINGS => Some(TrayAction::OpenRecordings),
                CMD_RECOVER_RECORDING => Some(TrayAction::RecoverRecording),
                CMD_EXIT => Some(TrayAction::Exit),
                id if id >= CMD_UI_LANG_BASE && id < CMD_UI_LANG_BASE + ui_langs.len() => {
                    Some(TrayAction::SetUiLanguage(ui_langs[id - CMD_UI_LANG_BASE]))
                }
                id if id >= CMD_LANG_BASE && id < CMD_LANG_BASE + langs_shown.len() => {
                    let code = langs_shown[id - CMD_LANG_BASE].clone();
                    Some(TrayAction::SetLanguage(LanguagePreference::Fixed(code)))
                }
                id if id >= CMD_HISTORY_BASE && id < CMD_HISTORY_BASE + history.len().min(10) => {
                    let idx = id - CMD_HISTORY_BASE;
                    if let Some(item) = history.get(idx) {
                        let _ = copy_text_to_clipboard(&item.text);
                    }
                    Some(TrayAction::CopyHistory(idx))
                }
                _ => None,
            }
        }
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        if self.installed {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                ..Default::default()
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
        }
        unsafe {
            let _ = DestroyIcon(self.icon_idle);
            let _ = DestroyIcon(self.icon_idle_update);
            let _ = DestroyIcon(self.icon_listening);
            let _ = DestroyIcon(self.icon_paused);
        }
    }
}
