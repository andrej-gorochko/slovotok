use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};

use crate::app::single_instance::SingleInstanceGuard;
use crate::asr::catalog::EMBEDDED_PACK_ID;
use crate::asr::engine::AsrEngine;
use crate::asr::model_manager::{
    ModelManagerCommand, ModelManagerEvent, ModelManagerHandle, installed_languages,
    installed_pack_ids,
};
use crate::asr::worker::{AsrCommand, AsrUiEvent, AsrWorkerHandle};
use crate::audio::capture::{AudioCaptureHandle, CaptureOutcome};
use crate::audio::chime;
use crate::clipboard::live_typer::{LiveFinishOutcome, LiveTyper};
use crate::clipboard::paste::{
    PasteOutcome, WindowTarget, copy_text_to_clipboard, current_target, paste_text_and_restore,
};
use crate::hotkey::PlatformKeyboardHook;
use crate::hotkey::state::HotkeyCommand;
use crate::i18n::{
    fmt_active_pack, fmt_imp_recognizing, fmt_notice_input_mode, fmt_notice_language,
    fmt_notice_ui_language, fmt_pack_deleted, fmt_pack_error, fmt_pack_installed, tr,
};
use crate::storage::autostart::sync_autostart;
use crate::storage::config::{InsertMode, UserConfig};
use crate::storage::dictionary::DictionaryConfig;
use crate::storage::draft::DraftSession;
use crate::storage::history::HistoryStore;
use crate::storage::logger::{LogLevel, log_event};
use crate::storage::paths;
use crate::storage::recordings::{self, Recording};
use crate::ui::icon::IconState;
#[cfg(any(target_os = "windows", target_os = "linux"))]
use crate::ui::{OverlayAction, SettingsTab};
use crate::ui::{
    HOTKEY_CAPTURE_RX, ImportAction, ImportWindow, OverlayModel, OverlayPhase, OverlayWindow,
    SettingsAction, SettingsWindow, TrayAction, TrayController,
};

const HANDS_FREE_LIMIT: Duration = Duration::from_secs(15 * 60);

#[cfg(target_os = "windows")]
#[derive(Clone, Copy)]
struct WakeHandle(isize);

#[cfg(target_os = "windows")]
impl WakeHandle {
    fn post(self) {
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.0 as *mut _)),
                crate::ui::WM_APP_COORDINATOR_WAKE,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

#[cfg(target_os = "macos")]
use crate::ui::macos::WakeHandle;

#[cfg(target_os = "linux")]
use crate::ui::linux::WakeHandle;

fn spawn_wake_bridge<T: Send + 'static>(
    name: &str,
    rx: Receiver<T>,
    ev_tx: Sender<InternalEvent>,
    wake: WakeHandle,
    map: impl Fn(T) -> InternalEvent + Send + 'static,
) -> Result<(), String> {
    thread::Builder::new()
        .name(name.to_string())
        .spawn(move || {
            while let Ok(item) = rx.recv() {
                let _ = ev_tx.send(map(item));
                wake.post();
            }
        })
        .map(|_| ())
        .map_err(|e| format!("spawn {name}: {e}"))
}

enum InternalEvent {
    Hotkey(HotkeyCommand),
    Asr(AsrUiEvent),
    Model(ModelManagerEvent),
    Settings(SettingsAction),
    Import(ImportAction),
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    Tray(TrayAction),
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    Overlay(OverlayAction),
    #[cfg(target_os = "linux")]
    ShowSettings,
    PasteFinished {
        session_id: u64,
        outcome: PasteOutcome,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DictationState {
    Idle,
    Capturing,
    Stopping {
        cancelled: bool,
        paste_target: Option<WindowTarget>,
    },
    Recognizing {
        paste_target: Option<WindowTarget>,
    },
    Pasting,
}

pub fn run_application(
    engine: AsrEngine,
    instance_guard: &SingleInstanceGuard,
) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let _ = instance_guard;
        win32_runner::run(engine)
    }

    #[cfg(target_os = "macos")]
    {
        let _ = (engine, instance_guard);
        Err("В этой сборке настроен Windows-интерфейс Словоток.".into())
    }

    #[cfg(target_os = "linux")]
    {
        linux_runner::run(engine, instance_guard)
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = (engine, instance_guard);
        Err("Unsupported platform".into())
    }
}

pub(crate) struct AppCoordinator {
    #[cfg(target_os = "windows")]
    hwnd: windows::Win32::Foundation::HWND,
    wake: WakeHandle,

    config: UserConfig,
    dictionary: DictionaryConfig,
    history: HistoryStore,
    paused: bool,

    models_dir: PathBuf,
    installed_packs: Vec<String>,
    installed_langs: Vec<(String, String)>,
    pack_cancels: HashMap<String, Arc<AtomicBool>>,

    tray: TrayController,
    overlay: OverlayWindow,
    settings: SettingsWindow,
    import: ImportWindow,
    import_cancel: Option<Arc<AtomicBool>>,
    _hook: PlatformKeyboardHook,

    asr: AsrWorkerHandle,
    model_manager: ModelManagerHandle,
    active_audio: Option<AudioCaptureHandle>,
    mic_test_audio: Option<AudioCaptureHandle>,
    paste_worker: Option<thread::JoinHandle<()>>,
    live_typer: Option<LiveTyper>,

    event_tx: Sender<InternalEvent>,
    event_rx: Receiver<InternalEvent>,

    active_session_id: u64,
    active_cancel_flag: Option<Arc<AtomicBool>>,
    active_recording: Option<Arc<Recording>>,
    capture_started_at: Option<Instant>,
    capture_target: Option<WindowTarget>,
    draft_path: Option<PathBuf>,
    recovered_draft: bool,
    state: DictationState,
    asr_failed: bool,
    session_status: Option<OverlayPhase>,
    overlay_model: OverlayModel,
    error_hide_ticks: u32,
}

impl AppCoordinator {
    fn init_storage() -> (
        UserConfig,
        DictionaryConfig,
        HistoryStore,
        Option<PathBuf>,
        bool,
    ) {
        let config = UserConfig::load_default_location();
        let dictionary = DictionaryConfig::load_default_location();
        let mut history = if config.persist_history {
            HistoryStore::load_default_location()
        } else {
            HistoryStore::default()
        };
        let mut recovered_draft = false;
        let draft_path = if config.persist_history {
            paths::draft_file_path().ok().filter(|path| {
                match DraftSession::recover(path, &mut history, HistoryStore::save_default_location)
                {
                    Ok(recovered) => {
                        recovered_draft = recovered;
                        if recovered {
                            log_event(
                                LogLevel::Info,
                                "draft",
                                "Recovered a saved checkpoint into history",
                            );
                        }
                        true
                    }
                    Err(_) => {
                        log_event(
                            LogLevel::Warn,
                            "draft",
                            "Existing checkpoint preserved after failed recovery",
                        );
                        false
                    }
                }
            })
        } else {
            None
        };
        (config, dictionary, history, draft_path, recovered_draft)
    }

    pub(crate) fn on_startup(&mut self) {
        if self.recovered_draft {
            let msg = tr(self.config.ui_language).notice_draft_recovered.to_string();
            self.show_status(OverlayPhase::Notice(msg));
        }
        if !self.config.first_run_completed {
            self.settings.show_tab(&self.config, SettingsTab::Dictation);
        }
    }

    fn apply_ui_language(&mut self) {
        let lang = self.config.ui_language;
        self.tray.set_ui_language(lang);
        self.overlay.set_ui_language(lang);
        self.settings.set_ui_language(lang);
        self.import.set_ui_language(lang);
        self.set_tray_state();
    }

    fn refresh_installed_packs(&mut self) {
        self.installed_packs = installed_pack_ids(&self.models_dir);
        self.installed_langs = installed_languages(&self.models_dir);
        if !self
            .installed_packs
            .iter()
            .any(|id| id == &self.config.active_pack_id)
        {
            self.config.active_pack_id = EMBEDDED_PACK_ID.to_string();
            let _ = self.config.save_default_location();
            self.push_runtime_settings_to_asr();
        }
        self.settings
            .set_installed_packs(self.installed_packs.clone(), self.installed_langs.clone());
        self.import
            .set_installed_languages(self.installed_langs.clone());
        self.sync_linux_tray_menu();
    }

    fn push_runtime_settings_to_asr(&self) {
        self.asr.send(AsrCommand::UpdateRuntimeSettings {
            active_pack_id: self.config.active_pack_id.clone(),
            auto_detect_all_packs: self.config.auto_detect_all_packs,
            enable_paragraphing: self.config.enable_paragraphing,
        });
    }

    fn on_ui_tick(&mut self) {
        self.drain_events();
        self.drain_audio();
        if let Ok(mut rx_guard) = HOTKEY_CAPTURE_RX.try_lock()
            && rx_guard.is_some()
        {
            self.settings.poll_hotkey_capture(&mut rx_guard);
        }
        if self.state == DictationState::Capturing {
            self.overlay.update(self.overlay_model.clone());
        } else if self.error_hide_ticks > 0 {
            self.error_hide_ticks -= 1;
            if self.error_hide_ticks == 0 && self.state == DictationState::Idle {
                self.overlay.hide();
            }
        }
        #[cfg(target_os = "windows")]
        self.overlay.maintain_z_order();
    }

    fn drain_events(&mut self) {
        while let Ok(ev) = self.event_rx.try_recv() {
            match ev {
                InternalEvent::Hotkey(cmd) => self.on_hotkey_command(cmd),
                InternalEvent::Asr(asrev) => self.on_asr_event(asrev),
                InternalEvent::Model(mev) => self.on_model_event(mev),
                InternalEvent::Settings(sact) => self.on_settings_action(sact),
                InternalEvent::Import(action) => self.on_import_action(action),
                #[cfg(any(target_os = "macos", target_os = "linux"))]
                InternalEvent::Tray(act) => self.on_tray_action(act),
                #[cfg(any(target_os = "windows", target_os = "linux"))]
                InternalEvent::Overlay(act) => self.on_overlay_action(act),
                #[cfg(target_os = "linux")]
                InternalEvent::ShowSettings => self.settings.show(&self.config),
                InternalEvent::PasteFinished {
                    session_id,
                    outcome,
                } => self.on_paste_finished(session_id, outcome),
            }
        }
    }

    #[cfg(any(target_os = "windows", target_os = "linux"))]
    fn on_overlay_action(&mut self, act: OverlayAction) {
        match act {
            OverlayAction::StopAndFinalize if self.state == DictationState::Capturing => {
                let target = current_target().or(self.capture_target);
                let was_listening = self.overlay_model.phase == OverlayPhase::Listening;
                self.stop_capture(target, false);
                chime::play_stop(self.config.sound_cues && was_listening);
            }
            OverlayAction::Cancel => self.cancel_dictation(),
            _ => {}
        }
    }

    fn on_tray_action(&mut self, act: TrayAction) {
        match act {
            TrayAction::ToggleDictation => {
                if self.state == DictationState::Idle && !self.paused {
                    self.stop_mic_test();
                    self.start_dictation();
                } else if self.state == DictationState::Capturing {
                    let target = current_target();
                    let was_listening = self.overlay_model.phase == OverlayPhase::Listening;
                    self.stop_capture(target, false);
                    chime::play_stop(self.config.sound_cues && was_listening);
                }
            }
            TrayAction::OpenSettings => self.settings.show_tab(&self.config, SettingsTab::Dictation),
            TrayAction::OpenLanguages => {
                self.settings.show_tab(&self.config, SettingsTab::Languages)
            }
            TrayAction::OpenDictionary => {
                self.settings.show_tab(&self.config, SettingsTab::Dictionary)
            }
            TrayAction::OpenHistory => self.settings.show_tab(&self.config, SettingsTab::History),
            TrayAction::SetInsertMode(mode) => {
                self.config.insert_mode = mode;
                let _ = self.config.save_default_location();
                self.settings.sync_config(&self.config);
                self.sync_linux_tray_menu();
                let msg = fmt_notice_input_mode(
                    self.config.ui_language,
                    mode.label(self.config.ui_language),
                );
                self.show_status(OverlayPhase::Notice(msg));
            }
            TrayAction::SetLanguage(pref) => {
                if let crate::storage::config::LanguagePreference::Fixed(code) = &pref
                    && let Some((pack, _)) = crate::asr::catalog::pack_for_lang(
                        code,
                        &self.installed_packs,
                        Some(&self.config.active_pack_id),
                    )
                {
                    self.config.active_pack_id = pack.id.to_string();
                }
                self.config.language_preference = pref;
                let _ = self.config.save_default_location();
                self.push_runtime_settings_to_asr();
                self.settings.sync_config(&self.config);
                self.sync_linux_tray_menu();
                let label = match &self.config.language_preference {
                    crate::storage::config::LanguagePreference::Auto => {
                        format!("{} (tinylid)", tr(self.config.ui_language).lang_auto_word)
                    }
                    crate::storage::config::LanguagePreference::Fixed(c) => {
                        crate::asr::catalog::lang_label_with_code(c)
                    }
                };
                self.show_status(OverlayPhase::Notice(fmt_notice_language(
                    self.config.ui_language,
                    &label,
                )));
            }
            TrayAction::SetUiLanguage(lang) => {
                self.config.ui_language = lang;
                let _ = self.config.save_default_location();
                self.apply_ui_language();
                self.show_status(OverlayPhase::Notice(fmt_notice_ui_language(
                    lang,
                    lang.short_label(),
                )));
            }
            TrayAction::ImportAudio => self.import.show(self.config.language_preference.clone()),
            TrayAction::TogglePause => self.toggle_pause(),
            TrayAction::CopyHistory(_) => {}
            TrayAction::OpenRecordings => self.open_recordings(),
            TrayAction::RecoverRecording => self.recover_recording(),
            TrayAction::Exit => self.request_exit(),
        }
    }

    fn on_model_event(&mut self, ev: ModelManagerEvent) {
        match ev {
            ModelManagerEvent::DownloadProgress {
                pack_id,
                received,
                total,
            } => {
                let pct = match total {
                    Some(t) if t > 0 => ((received.saturating_mul(100)) / t).min(99) as u8,
                    _ => 0,
                };
                self.settings.set_pack_download_progress(&pack_id, pct);
            }
            ModelManagerEvent::DownloadFinished { pack_id, result } => {
                self.pack_cancels.remove(&pack_id);
                match result {
                    Ok(()) => {
                        self.refresh_installed_packs();
                        self.settings.finish_pack_download(
                            &pack_id,
                            Some(fmt_pack_installed(self.config.ui_language, &pack_id)),
                        );
                    }
                    Err(err) => {
                        self.settings.finish_pack_download(
                            &pack_id,
                            Some(fmt_pack_error(self.config.ui_language, &pack_id, &err)),
                        );
                    }
                }
            }
            ModelManagerEvent::PackDeleted { pack_id, result } => match result {
                Ok(()) => {
                    self.asr.send(AsrCommand::EvictPack(pack_id.clone()));
                    self.refresh_installed_packs();
                    self.settings
                        .set_pack_status(Some(fmt_pack_deleted(self.config.ui_language, &pack_id)));
                }
                Err(err) => {
                    self.settings.set_pack_status(Some(err));
                }
            },
        }
    }

    fn request_exit(&self) {
        #[cfg(target_os = "windows")]
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::PostQuitMessage(0);
        }
        #[cfg(target_os = "linux")]
        linux_runner::request_quit();
    }

    fn drain_audio(&mut self) {
        if let Some(capture) = self.active_audio.as_ref() {
            if self.state == DictationState::Capturing {
                self.overlay_model.level_rms = capture.level();
                if self.overlay_model.phase == OverlayPhase::Starting && capture.has_started() {
                    self.capture_started_at = Some(Instant::now());
                    self.overlay_model.phase = OverlayPhase::Listening;
                    chime::play_start(self.config.sound_cues);
                }
            }
            if let Some(outcome) = capture.finished() {
                self.on_capture_finished(outcome);
            }
        }
        if self.state == DictationState::Capturing
            && self
                .capture_started_at
                .is_some_and(|start| start.elapsed() >= HANDS_FREE_LIMIT)
            && PlatformKeyboardHook::is_hands_free()
        {
            log_event(
                LogLevel::Info,
                "audio",
                "Hands-free capture reached the 15 minute limit",
            );
            self.session_status = Some(OverlayPhase::Notice(
                tr(self.config.ui_language)
                    .notice_hands_free_limit
                    .to_string(),
            ));
            self.stop_capture(self.original_target(), false);
            chime::play_stop(self.config.sound_cues);
        }
        if let Some(test) = self.mic_test_audio.as_ref() {
            self.settings.set_mic_level(test.level());
            if let Some(outcome) = test.finished() {
                self.stop_mic_test();
                if let Some(error) = outcome.failure {
                    self.show_status(OverlayPhase::Error(error));
                }
            }
        }
    }

    fn set_tray_state(&mut self) {
        let icon = if self.state == DictationState::Capturing {
            IconState::Listening
        } else if self.paused {
            IconState::Paused
        } else {
            IconState::Idle
        };
        self.tray.set_state(
            icon,
            &self.config.hotkey.display_label_for(self.config.ui_language),
        );
        self.sync_linux_tray_menu();
    }

    #[cfg(target_os = "linux")]
    fn sync_linux_tray_menu(&mut self) {
        self.tray.sync_menu_state(
            self.paused,
            self.config.insert_mode,
            &self.config.language_preference,
            &self.installed_langs,
            &self.history.items,
            self.config.ui_language,
        );
    }

    #[cfg(not(target_os = "linux"))]
    fn sync_linux_tray_menu(&mut self) {}

    fn sync_history_ui(&mut self) {
        self.settings.set_history(self.history.items.clone());
        self.sync_linux_tray_menu();
    }

    fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        PlatformKeyboardHook::set_paused(self.paused);
        if self.paused && self.state == DictationState::Capturing {
            self.cancel_dictation();
        }
        self.set_tray_state();
    }

    fn on_hotkey_command(&mut self, cmd: HotkeyCommand) {
        match cmd {
            HotkeyCommand::StartRecording if !self.paused && self.state == DictationState::Idle => {
                self.stop_mic_test();
                self.start_dictation();
            }
            HotkeyCommand::StopAndFinalize if self.state == DictationState::Capturing => {
                let target = current_target();
                let was_listening = self.overlay_model.phase == OverlayPhase::Listening;
                self.stop_capture(target, false);
                chime::play_stop(self.config.sound_cues && was_listening);
            }
            HotkeyCommand::CancelRecording => self.cancel_dictation(),
            _ => {}
        }
    }

    fn begin_asr(&mut self, recording: Arc<Recording>) {
        self.active_session_id = self.active_session_id.wrapping_add(1);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.active_cancel_flag = Some(cancel_flag.clone());
        self.active_recording = Some(recording.clone());
        self.asr_failed = false;
        self.session_status = None;
        self.error_hide_ticks = 0;
        self.asr.send(AsrCommand::StartSession {
            session_id: self.active_session_id,
            language_pref: self.config.language_preference.clone(),
            cancel_flag,
            recording,
            draft_path: self.draft_path.clone(),
        });
    }

    fn start_dictation(&mut self) {
        let result = recordings::folder()
            .map_err(|error| error.to_string())
            .and_then(|folder| {
                let recording = Recording::new(&folder);
                let audio = AudioCaptureHandle::start(
                    self.config.input_device_id.clone(),
                    Some(recording.clone()),
                )?;
                Ok((recording, audio))
            });
        let (recording, audio) = match result {
            Ok(session) => session,
            Err(error) => {
                PlatformKeyboardHook::abort_recording();
                self.show_status(OverlayPhase::Error(error));
                return;
            }
        };
        self.active_audio = Some(audio);
        self.capture_started_at = None;
        self.capture_target = current_target();
        self.live_typer = if self.config.insert_mode == InsertMode::LiveTyping {
            Some(LiveTyper::new(self.capture_target))
        } else {
            None
        };
        self.begin_asr(recording);
        self.state = DictationState::Capturing;
        self.set_tray_state();
        self.overlay_model = OverlayModel {
            phase: OverlayPhase::Starting,
            level_rms: 0.0,
            live_text: String::new(),
            show_live_text: self.config.show_live_text,
            detected_language: self
                .config
                .language_preference
                .fixed_lang()
                .map(|s| s.to_string()),
        };
        self.overlay.update(self.overlay_model.clone());
    }

    fn stop_capture(&mut self, paste_target: Option<WindowTarget>, cancelled: bool) {
        self.state = DictationState::Stopping {
            cancelled,
            paste_target,
        };
        PlatformKeyboardHook::hold_finalization();
        if let Some(capture) = self.active_audio.as_mut() {
            capture.request_stop();
        }
        self.set_tray_state();
        if cancelled {
            self.live_typer = None;
            self.overlay.hide();
        } else {
            self.overlay_model.phase = OverlayPhase::Finalizing;
            self.overlay_model.level_rms = 0.0;
            self.overlay.update(self.overlay_model.clone());
        }
    }

    fn cancel_dictation(&mut self) {
        if matches!(self.state, DictationState::Idle | DictationState::Pasting) {
            return;
        }
        PlatformKeyboardHook::abort_recording();
        self.live_typer = None;
        if let Some(flag) = self.active_cancel_flag.take() {
            flag.store(true, Ordering::Release);
        }
        self.asr.send(AsrCommand::CancelSession {
            session_id: self.active_session_id,
            draft_path: self.draft_path.clone(),
        });
        if self.active_audio.is_some() {
            self.stop_capture(None, true);
        } else {
            self.end_session();
        }
    }

    fn on_capture_finished(&mut self, outcome: CaptureOutcome) {
        drop(self.active_audio.take());
        let (cancelled, target) = match self.state {
            DictationState::Capturing => (false, self.original_target()),
            DictationState::Stopping {
                cancelled,
                paste_target,
            } => (cancelled, paste_target),
            _ => return,
        };
        if self.session_status.is_none()
            && let Some(mut warning) = outcome.warning()
        {
            if self
                .active_recording
                .as_ref()
                .is_some_and(|recording| recording.has_audio())
            {
                warning.push_str(tr(self.config.ui_language).err_audio_saved_suffix);
            }
            self.session_status = Some(OverlayPhase::Error(warning));
        }
        if cancelled || self.asr_failed {
            self.end_session();
            return;
        }
        let paste_target = if outcome.failure.is_some() {
            self.original_target()
                .filter(|window| target == Some(*window))
        } else {
            target
        };
        self.begin_finalization(paste_target);
    }

    fn original_target(&self) -> Option<WindowTarget> {
        self.capture_target
            .filter(|&target| current_target() == Some(target))
    }

    fn begin_finalization(&mut self, paste_target: Option<WindowTarget>) {
        self.state = DictationState::Recognizing { paste_target };
        PlatformKeyboardHook::hold_finalization();
        self.set_tray_state();
        self.overlay_model.phase = OverlayPhase::Finalizing;
        self.overlay_model.level_rms = 0.0;
        self.overlay.update(self.overlay_model.clone());
        self.asr.send(AsrCommand::FinishSession {
            session_id: self.active_session_id,
        });
    }

    fn recover_recording(&mut self) {
        if self.state != DictationState::Idle {
            return;
        }
        match recordings::latest_unfinished() {
            Ok(Some(recording)) => {
                self.live_typer = None;
                self.begin_asr(recording);
                self.overlay_model.live_text.clear();
                self.session_status = Some(OverlayPhase::Notice(
                    tr(self.config.ui_language)
                        .notice_recording_recovered
                        .to_string(),
                ));
                self.begin_finalization(None);
            }
            Ok(None) => {
                let msg = tr(self.config.ui_language).notice_no_unfinished.to_string();
                self.show_status(OverlayPhase::Notice(msg));
            }
            Err(error) => {
                let prefix = tr(self.config.ui_language).err_open_saved_recording;
                self.show_status(OverlayPhase::Error(format!("{prefix}: {error}")));
            }
        }
    }

    fn open_recordings(&mut self) {
        let path = recordings::folder().and_then(|folder| {
            fs::create_dir_all(&folder)?;
            Ok(folder)
        });
        match path {
            Ok(folder) => {
                let err_msg = tr(self.config.ui_language).err_open_recordings;
                self.open_shell_path(&folder, err_msg);
            }
            Err(error) => self.show_status(OverlayPhase::Error(error.to_string())),
        }
    }

    fn open_shell_path(&mut self, path: &std::path::Path, err_msg: &str) {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::ffi::OsStrExt;
            use windows::Win32::UI::Shell::ShellExecuteW;
            use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
            use windows::core::{PCWSTR, w};

            let wide: Vec<u16> = path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let result = unsafe {
                ShellExecuteW(
                    Some(self.hwnd),
                    w!("open"),
                    PCWSTR(wide.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                )
            };
            if result.0 as isize <= 32 {
                self.show_status(OverlayPhase::Error(err_msg.into()));
            }
        }
        #[cfg(target_os = "linux")]
        {
            if std::process::Command::new("xdg-open").arg(path).spawn().is_err() {
                self.show_status(OverlayPhase::Error(err_msg.into()));
            }
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            let _ = (path, err_msg);
        }
    }

    fn on_asr_event(&mut self, event: AsrUiEvent) {
        match event {
            AsrUiEvent::FileProgress(percent) => self.import.progress(percent),
            AsrUiEvent::FileFinished(result) => {
                self.import_cancel = None;
                self.import.finish(result);
            }
            AsrUiEvent::Partial {
                session_id,
                text,
                language,
            } => {
                if session_id == self.active_session_id
                    && matches!(
                        self.state,
                        DictationState::Capturing | DictationState::Recognizing { .. }
                    )
                {
                    if let Some(typer) = self.live_typer.as_mut()
                        && self.state == DictationState::Capturing
                    {
                        typer.apply_partial(&text);
                    }
                    self.overlay_model.live_text = text;
                    if let Some(lang) = language {
                        self.overlay_model.detected_language = Some(lang);
                    }
                    self.overlay.update(self.overlay_model.clone());
                }
            }
            AsrUiEvent::Completed {
                session_id,
                text,
                language,
            } => {
                if session_id != self.active_session_id {
                    return;
                }
                let DictationState::Recognizing { paste_target } = self.state else {
                    return;
                };
                let transcript_saved = self.active_recording.as_ref().is_some_and(|recording| {
                    recording.has_audio() && recording.save_text(&text).is_ok()
                });
                if !transcript_saved && !text.trim().is_empty() {
                    self.session_status = Some(OverlayPhase::Error(
                        tr(self.config.ui_language).err_save_txt_wav.to_string(),
                    ));
                }
                if text.trim().is_empty() {
                    self.live_typer = None;
                    if matches!(self.session_status, Some(OverlayPhase::Notice(_))) {
                        self.session_status = Some(OverlayPhase::Notice(
                            tr(self.config.ui_language)
                                .notice_recording_empty
                                .to_string(),
                        ));
                    }
                    self.end_session();
                    return;
                }
                self.history.push_phrase(&text, language);
                self.sync_history_ui();
                let history_saved =
                    !self.config.persist_history || self.history.save_default_location().is_ok();
                if transcript_saved
                    && history_saved
                    && let Some(path) = &self.draft_path
                {
                    let _ = DraftSession::clear(path);
                }

                // Если был активен режим живой печати — завершаем дифф прямо в окне.
                if let Some(mut typer) = self.live_typer.take() {
                    match typer.finish(&text) {
                        LiveFinishOutcome::EmptySkipped | LiveFinishOutcome::Completed => {
                            self.end_session();
                            return;
                        }
                        LiveFinishOutcome::Failed(err) => {
                            self.session_status = Some(OverlayPhase::Error(err));
                            self.end_session();
                            return;
                        }
                        LiveFinishOutcome::FallbackToClipboard => {
                            // Ничего не было напечатано на лету (например, зажат модификатор PTT) — вставляем через буфер.
                        }
                    }
                }

                let Some(target) = paste_target else {
                    self.end_session();
                    return;
                };
                self.overlay.hide();
                self.state = DictationState::Pasting;
                let tx = self.event_tx.clone();
                let wake = self.wake;
                match thread::Builder::new()
                    .name("clipboard-paste".into())
                    .spawn(move || {
                        let outcome = paste_text_and_restore(&text, target);
                        let _ = tx.send(InternalEvent::PasteFinished {
                            session_id,
                            outcome,
                        });
                        wake.post();
                    }) {
                    Ok(worker) => self.paste_worker = Some(worker),
                    Err(_) => {
                        self.on_paste_finished(
                            session_id,
                            PasteOutcome::Failed(
                                tr(self.config.ui_language).err_paste_spawn.to_string(),
                            ),
                        );
                    }
                }
            }
            AsrUiEvent::Failed { session_id, error } if session_id == self.active_session_id => {
                self.asr_failed = true;
                self.live_typer = None;
                let suffix = tr(self.config.ui_language).err_audio_in_recordings_suffix;
                let status = OverlayPhase::Error(format!("{error}{suffix}"));
                self.session_status = Some(status.clone());
                if self.active_audio.is_none() {
                    self.end_session();
                } else {
                    self.show_status(status);
                }
            }
            _ => {}
        }
    }

    fn on_paste_finished(&mut self, session_id: u64, outcome: PasteOutcome) {
        if session_id != self.active_session_id {
            return;
        }
        self.join_paste_worker();
        match outcome {
            PasteOutcome::Failed(error) => {
                self.session_status = Some(OverlayPhase::Error(error));
            }
            PasteOutcome::SentRestoreFailed => {
                self.session_status = Some(OverlayPhase::Notice(
                    tr(self.config.ui_language)
                        .notice_paste_restore_failed
                        .to_string(),
                ));
            }
            PasteOutcome::EmptySkipped
            | PasteOutcome::PastedRestored
            | PasteOutcome::SentWithoutClipboard
            | PasteOutcome::SentClipboardChanged => {}
        }
        self.end_session();
    }

    fn end_session(&mut self) {
        self.active_cancel_flag = None;
        self.active_recording = None;
        self.capture_started_at = None;
        self.capture_target = None;
        self.live_typer = None;
        self.state = DictationState::Idle;
        self.set_tray_state();
        PlatformKeyboardHook::mark_finalization_done();
        self.overlay.hide();
        if let Some(status) = self.session_status.take() {
            self.show_status(status);
        }
    }

    fn join_paste_worker(&mut self) {
        if let Some(worker) = self.paste_worker.take() {
            let _ = worker.join();
        }
    }

    fn show_status(&mut self, phase: OverlayPhase) {
        self.overlay_model = OverlayModel {
            phase,
            level_rms: 0.0,
            live_text: String::new(),
            show_live_text: true,
            detected_language: None,
        };
        self.overlay.update(self.overlay_model.clone());
        self.error_hide_ticks = 150;
    }

    fn on_settings_action(&mut self, action: SettingsAction) {
        match action {
            SettingsAction::OpenImport => self.import.show(self.config.language_preference.clone()),
            SettingsAction::DroppedAudio(path) => {
                self.import.show(self.config.language_preference.clone());
                self.on_import_action(ImportAction::Drop(path));
            }
            SettingsAction::ConfigUpdated(new_cfg) => {
                let ui_lang_changed = new_cfg.ui_language != self.config.ui_language;
                let autostart_changed = new_cfg.autostart != self.config.autostart;
                let device_changed = new_cfg.input_device_id != self.config.input_device_id;
                let hotkey_changed = new_cfg.hotkey != self.config.hotkey
                    || new_cfg.trigger_mode != self.config.trigger_mode
                    || new_cfg.hold_threshold_ms != self.config.hold_threshold_ms;
                if hotkey_changed && self.state == DictationState::Capturing {
                    self.cancel_dictation();
                }
                self.config = new_cfg.sanitized();
                let _ = self.config.save_default_location();

                PlatformKeyboardHook::update_config(
                    self.config.hotkey.clone(),
                    self.config.trigger_mode,
                    self.config.hold_threshold_ms,
                );
                self.overlay_model.show_live_text = self.config.show_live_text;
                self.push_runtime_settings_to_asr();
                if ui_lang_changed {
                    self.apply_ui_language();
                } else {
                    self.set_tray_state();
                }

                if autostart_changed && let Err(error) = sync_autostart(self.config.autostart) {
                    let prefix = tr(self.config.ui_language).err_autostart;
                    self.show_status(OverlayPhase::Error(format!("{prefix} {error}")));
                }
                if device_changed && self.mic_test_audio.is_some() {
                    self.start_mic_test();
                }
            }
            SettingsAction::DictionaryUpdated(dict) => {
                self.dictionary = dict.sanitized();
                let _ = self.dictionary.save_default_location();
                self.asr
                    .send(AsrCommand::UpdateDictionary(self.dictionary.clone()));
            }
            SettingsAction::OpenDictionaryFile => {
                if let Ok(path) = paths::dictionary_file_path() {
                    if !path.exists() {
                        let _ = self.dictionary.save_to(&path);
                    }
                    let err_msg = tr(self.config.ui_language).err_open_dict;
                    self.open_shell_path(&path, err_msg);
                }
            }
            SettingsAction::DownloadPack(pack_id) => {
                let cancel = Arc::new(AtomicBool::new(false));
                self.pack_cancels.insert(pack_id.clone(), cancel.clone());
                self.model_manager
                    .send(ModelManagerCommand::DownloadPack { pack_id, cancel });
            }
            SettingsAction::CancelDownloadPack(pack_id) => {
                if let Some(flag) = self.pack_cancels.get(&pack_id) {
                    flag.store(true, Ordering::Release);
                }
            }
            SettingsAction::DeletePack(pack_id) => {
                self.model_manager
                    .send(ModelManagerCommand::DeletePack { pack_id });
            }
            SettingsAction::SelectPack(pack_id) => {
                if self.installed_packs.iter().any(|id| id == &pack_id) {
                    self.config.active_pack_id = pack_id.clone();
                    // Если выбранный фиксированный язык не входит в новый пакет — переключаем на Auto.
                    if let crate::storage::config::LanguagePreference::Fixed(code) =
                        &self.config.language_preference
                        && crate::asr::catalog::find_pack(&pack_id)
                            .is_some_and(|p| crate::asr::catalog::pack_supports_lang(p, code).is_none())
                    {
                        self.config.language_preference =
                            crate::storage::config::LanguagePreference::Auto;
                    }
                    let _ = self.config.save_default_location();
                    self.push_runtime_settings_to_asr();
                    self.settings.sync_config(&self.config);
                    self.settings.set_pack_status(Some(fmt_active_pack(
                        self.config.ui_language,
                        &self.config.active_pack_id,
                    )));
                }
            }
            SettingsAction::CopyHistoryItem(id) => {
                if let Some(item) = self.history.items.iter().find(|i| i.id == id) {
                    let _ = copy_text_to_clipboard(&item.text);
                    let msg = tr(self.config.ui_language).notice_copied.to_string();
                    self.show_status(OverlayPhase::Notice(msg));
                }
            }
            SettingsAction::DeleteHistoryItem(id) => {
                if self.history.delete_by_id(id) {
                    let _ = self.history.save_default_location();
                    self.sync_history_ui();
                }
            }
            SettingsAction::ClearHistory => {
                self.history.clear();
                let _ = self.history.save_default_location();
                self.sync_history_ui();
            }
            SettingsAction::ToggleMicTest(enable) => {
                if enable {
                    self.start_mic_test();
                } else {
                    self.stop_mic_test();
                }
            }
            SettingsAction::MinimizedToTray => {
                self.stop_mic_test();
                if !self.config.first_run_completed {
                    self.config.first_run_completed = true;
                    let _ = self.config.save_default_location();
                }
                self.settings.hide();
            }
            SettingsAction::ExitRequested => {
                self.stop_mic_test();
                if !self.config.first_run_completed {
                    self.config.first_run_completed = true;
                    let _ = self.config.save_default_location();
                }
                self.request_exit();
            }
        }
    }

    fn on_import_action(&mut self, action: ImportAction) {
        match action {
            ImportAction::Choose => match self.import.choose() {
                Ok(Some(path)) => self.start_file_import(path),
                Ok(None) => {}
                Err(error) => self.import.report(&error),
            },
            ImportAction::Drop(Ok(path)) => self.start_file_import(path),
            ImportAction::Drop(Err(error)) => self.import.report(&error),
            ImportAction::Cancel => {
                if let Some(flag) = &self.import_cancel {
                    flag.store(true, Ordering::Release);
                    self.import.report(tr(self.config.ui_language).imp_cancelling);
                }
            }
            ImportAction::Copy => match self.import.copy() {
                Ok(()) => self.import.report(tr(self.config.ui_language).imp_copied),
                Err(error) => self.import.report(&error),
            },
            ImportAction::SaveTxt => match self.import.save_txt() {
                Ok(true) => self.import.report(tr(self.config.ui_language).imp_saved_txt),
                Ok(false) => {}
                Err(error) => self.import.report(&error),
            },
            ImportAction::SaveSrt => match self.import.save_srt() {
                Ok(true) => self.import.report(tr(self.config.ui_language).imp_saved_srt),
                Ok(false) => {}
                Err(error) => self.import.report(&error),
            },
        }
    }

    fn start_file_import(&mut self, path: PathBuf) {
        if self.import_cancel.is_some() {
            self.import.report(tr(self.config.ui_language).imp_busy);
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.import_cancel = Some(cancel.clone());
        self.import.progress(0);
        self.import.set_busy(true);
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy();
        self.import
            .report(&fmt_imp_recognizing(self.config.ui_language, &name));
        self.asr.send(AsrCommand::TranscribeFile {
            path,
            language: self.import.language(),
            cancel,
        });
    }

    fn start_mic_test(&mut self) {
        drop(self.mic_test_audio.take());
        if self.state != DictationState::Idle {
            self.settings.set_mic_test_stopped();
            return;
        }
        match AudioCaptureHandle::start(self.config.input_device_id.clone(), None) {
            Ok(h) => self.mic_test_audio = Some(h),
            Err(error) => {
                self.settings.set_mic_test_stopped();
                self.show_status(OverlayPhase::Error(error));
            }
        }
    }

    fn stop_mic_test(&mut self) {
        drop(self.mic_test_audio.take());
        self.settings.set_mic_test_stopped();
    }
}

impl Drop for AppCoordinator {
    fn drop(&mut self) {
        for flag in self.pack_cancels.values() {
            flag.store(true, Ordering::Release);
        }
        if let Some(flag) = self.import_cancel.take() {
            flag.store(true, Ordering::Release);
        }
        if let Some(flag) = self.active_cancel_flag.take() {
            flag.store(true, Ordering::Release);
        }
        if let Some(audio) = self.active_audio.take() {
            audio.wait();
        }
        self.join_paste_worker();
    }
}

#[cfg(target_os = "windows")]
mod win32_runner {
    use std::collections::HashMap;
    use std::time::Instant;

    use crossbeam_channel::unbounded;
    use windows::Win32::Foundation::{HMODULE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        IsDialogMessageW, MSG, PostMessageW, PostQuitMessage, RegisterClassExW, SetTimer,
        TranslateMessage, WM_DESTROY, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER, WNDCLASSEXW,
    };
    use windows::core::{PCWSTR, w};

    use super::{AppCoordinator, DictationState, InternalEvent, WakeHandle, spawn_wake_bridge};
    use crate::app::single_instance::CONTROLLER_WINDOW_CLASS;
    use crate::asr::engine::AsrEngine;
    use crate::asr::model_manager::{ModelManagerHandle, installed_languages, installed_pack_ids};
    use crate::asr::worker::AsrWorkerHandle;
    use crate::hotkey::PlatformKeyboardHook;
    use crate::hotkey::state::HotkeyCommand;
    use crate::ui::icon::IconState;
    use crate::ui::{
        ImportWindow, OverlayModel, OverlayWindow, SettingsAction, SettingsWindow, TrayController,
        WM_APP_COORDINATOR_WAKE, WM_APP_SHOW_SETTINGS, WM_APP_SHOW_SETTINGS_POSTED,
        WM_APP_TRAY_CALLBACK, WM_APP_TRAY_POSTED,
    };

    const TIMER_UI_TICK_ID: usize = 1;

    fn wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn run(engine: AsrEngine) -> Result<(), String> {
        unsafe {
            let hinst: HMODULE =
                GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
            let class_w = wide_null(CONTROLLER_WINDOW_CLASS);
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(controller_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: PCWSTR(class_w.as_ptr()),
                ..Default::default()
            };
            RegisterClassExW(&wc);

            let hwnd = CreateWindowExW(
                Default::default(),
                PCWSTR(class_w.as_ptr()),
                w!("Slovotok Controller"),
                Default::default(),
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinst.into()),
                None,
            )
            .map_err(|e| format!("CreateWindowExW controller failed: {e}"))?;

            let _ = SetTimer(Some(hwnd), TIMER_UI_TICK_ID, 33, None);

            let mut app = new_windows_coordinator(hwnd, engine)?;
            app.on_startup();

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if handle_win32_message(&mut app, &msg) {
                    continue;
                }
                if IsDialogMessageW(app.settings.hwnd(), &msg).as_bool()
                    || IsDialogMessageW(app.import.hwnd(), &msg).as_bool()
                {
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            drop(app);
            let _ = DestroyWindow(hwnd);
        }
        Ok(())
    }

    fn new_windows_coordinator(hwnd: HWND, engine: AsrEngine) -> Result<AppCoordinator, String> {
        let (config, dictionary, history, draft_path, recovered_draft) =
            AppCoordinator::init_storage();
        let (event_tx, event_rx) = unbounded::<InternalEvent>();
        let wake = WakeHandle(hwnd.0 as isize);

        let models_dir = engine.models_dir().to_path_buf();
        let vad_path = engine.vad_path().to_path_buf();
        let installed_packs = installed_pack_ids(&models_dir);
        let installed_langs = installed_languages(&models_dir);

        let (hk_tx, hk_rx) = unbounded::<HotkeyCommand>();
        spawn_wake_bridge("hk-bridge", hk_rx, event_tx.clone(), wake, InternalEvent::Hotkey)?;

        let hook = PlatformKeyboardHook::install(
            config.hotkey.clone(),
            config.trigger_mode,
            config.hold_threshold_ms,
            hk_tx,
        )?;

        let ev_tx_asr = event_tx.clone();
        let asr = AsrWorkerHandle::spawn(
            engine,
            config.active_pack_id.clone(),
            config.auto_detect_all_packs,
            config.enable_paragraphing,
            dictionary.clone(),
            Box::new(move |ev| {
                let _ = ev_tx_asr.send(InternalEvent::Asr(ev));
                wake.post();
            }),
        );

        let ev_tx_mm = event_tx.clone();
        let model_manager = ModelManagerHandle::spawn(
            models_dir.clone(),
            vad_path,
            Box::new(move |ev| {
                let _ = ev_tx_mm.send(InternalEvent::Model(ev));
                wake.post();
            }),
        );

        let (set_tx, set_rx) = unbounded::<SettingsAction>();
        spawn_wake_bridge(
            "settings-bridge",
            set_rx,
            event_tx.clone(),
            wake,
            InternalEvent::Settings,
        )?;

        let mut tray = TrayController::install(hwnd)?;
        tray.set_ui_language(config.ui_language);
        tray.set_state(
            IconState::Idle,
            &config.hotkey.display_label_for(config.ui_language),
        );

        let (overlay_tx, overlay_rx) = unbounded::<crate::ui::OverlayAction>();
        spawn_wake_bridge(
            "overlay-bridge",
            overlay_rx,
            event_tx.clone(),
            wake,
            InternalEvent::Overlay,
        )?;
        let mut overlay = OverlayWindow::create(overlay_tx)?;
        overlay.set_ui_language(config.ui_language);
        let settings = SettingsWindow::create(
            config.clone(),
            dictionary.clone(),
            installed_packs.clone(),
            installed_langs.clone(),
            history.items.clone(),
            set_tx,
        )?;
        let (import_tx, import_rx) = unbounded();
        spawn_wake_bridge(
            "import-bridge",
            import_rx,
            event_tx.clone(),
            wake,
            InternalEvent::Import,
        )?;
        let import = ImportWindow::create(import_tx)?;
        import.set_ui_language(config.ui_language);
        import.set_installed_languages(installed_langs.clone());

        Ok(AppCoordinator {
            hwnd,
            wake,
            overlay_model: OverlayModel {
                show_live_text: config.show_live_text,
                ..Default::default()
            },
            config,
            dictionary,
            history,
            paused: false,
            models_dir,
            installed_packs,
            installed_langs,
            pack_cancels: HashMap::new(),
            tray,
            overlay,
            settings,
            import,
            import_cancel: None,
            _hook: hook,
            asr,
            model_manager,
            active_audio: None,
            mic_test_audio: None,
            paste_worker: None,
            live_typer: None,
            event_tx,
            event_rx,
            active_session_id: 0,
            active_cancel_flag: None,
            active_recording: None,
            capture_started_at: None,
            capture_target: None,
            draft_path,
            recovered_draft,
            state: DictationState::Idle,
            asr_failed: false,
            session_status: None,
            error_hide_ticks: 0,
        })
    }

    fn handle_win32_message(app: &mut AppCoordinator, msg: &MSG) -> bool {
        if msg.hwnd != app.hwnd {
            return false;
        }
        match msg.message {
            WM_APP_COORDINATOR_WAKE => {
                app.drain_events();
                true
            }
            WM_APP_SHOW_SETTINGS | WM_APP_SHOW_SETTINGS_POSTED => {
                app.settings.show(&app.config);
                true
            }
            WM_APP_TRAY_CALLBACK | WM_APP_TRAY_POSTED => {
                let mouse_msg = msg.lParam.0 as u32;
                if mouse_msg == WM_LBUTTONUP {
                    app.settings.show(&app.config);
                } else if mouse_msg == WM_RBUTTONUP
                    && let Some(act) = app.tray.show_context_menu(
                        app.paused,
                        app.config.insert_mode,
                        &app.config.language_preference,
                        &app.installed_langs,
                        &app.history.items,
                    )
                {
                    app.on_tray_action(act);
                }
                true
            }
            WM_TIMER if msg.wParam.0 == TIMER_UI_TICK_ID => {
                let _ = Instant::now();
                app.on_ui_tick();
                true
            }
            _ => false,
        }
    }

    unsafe extern "system" fn controller_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe {
            match msg {
                WM_APP_TRAY_CALLBACK => {
                    let _ = PostMessageW(Some(hwnd), WM_APP_TRAY_POSTED, wparam, lparam);
                    LRESULT(0)
                }
                WM_APP_SHOW_SETTINGS => {
                    let _ = PostMessageW(Some(hwnd), WM_APP_SHOW_SETTINGS_POSTED, wparam, lparam);
                    LRESULT(0)
                }
                WM_DESTROY => {
                    PostQuitMessage(0);
                    LRESULT(0)
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod linux_runner {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use crossbeam_channel::{Receiver, Sender, unbounded};
    use gtk4::gio::prelude::*;
    use gtk4::{Application, gio, glib};

    use super::{AppCoordinator, DictationState, InternalEvent, WakeHandle, spawn_wake_bridge};
    use crate::app::single_instance::{IpcCommand, SingleInstanceGuard};
    use crate::asr::engine::AsrEngine;
    use crate::asr::model_manager::{ModelManagerHandle, installed_languages, installed_pack_ids};
    use crate::asr::worker::AsrWorkerHandle;
    use crate::hotkey::PlatformKeyboardHook;
    use crate::hotkey::linux_hook::LinuxKeyboardHook;
    use crate::hotkey::state::HotkeyCommand;
    use crate::ui::icon::IconState;
    use crate::ui::{
        ImportWindow, OverlayModel, OverlayWindow, SettingsAction, SettingsWindow, TrayAction,
        TrayController,
    };

    thread_local! {
        static GTK_APP: RefCell<Option<Application>> = const { RefCell::new(None) };
    }

    pub fn request_quit() {
        let app = GTK_APP.with(|slot| slot.borrow().clone());
        if let Some(app) = app {
            app.quit();
        }
    }

    pub fn run(engine: AsrEngine, instance_guard: &SingleInstanceGuard) -> Result<(), String> {
        let app = Application::builder()
            .application_id("io.github.andrej_gorochko.slovotok")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();

        GTK_APP.with(|slot| {
            *slot.borrow_mut() = Some(app.clone());
        });

        let (event_tx, event_rx) = unbounded::<InternalEvent>();
        let wake = WakeHandle;

        {
            let tx_ipc = event_tx.clone();
            instance_guard.set_ipc_handler(Arc::new(move |cmd| match cmd {
                IpcCommand::ShowSettings => {
                    let _ = tx_ipc.send(InternalEvent::ShowSettings);
                    wake.post();
                }
                IpcCommand::ToggleDictation => LinuxKeyboardHook::trigger_external_toggle(),
                IpcCommand::CancelDictation => LinuxKeyboardHook::trigger_external_cancel(),
            }));
        }

        let engine_slot = Rc::new(RefCell::new(Some(engine)));
        let events_slot = Rc::new(RefCell::new(Some((event_tx, event_rx))));
        let coordinator: Rc<RefCell<Option<AppCoordinator>>> = Rc::new(RefCell::new(None));
        let hold_guard: Rc<RefCell<Option<gio::ApplicationHoldGuard>>> =
            Rc::new(RefCell::new(None));
        let timer_id: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
        let init_err: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));

        {
            let engine_slot = engine_slot.clone();
            let events_slot = events_slot.clone();
            let coordinator = coordinator.clone();
            let hold_guard = hold_guard.clone();
            let timer_id = timer_id.clone();
            let init_err = init_err.clone();

            app.connect_activate(move |gtk_app| {
                let Some(engine) = engine_slot.borrow_mut().take() else {
                    return;
                };
                let Some((event_tx, event_rx)) = events_slot.borrow_mut().take() else {
                    return;
                };

                *hold_guard.borrow_mut() = Some(gtk_app.hold());

                match new_linux_coordinator(engine, event_tx, event_rx) {
                    Ok(mut coord) => {
                        coord.sync_linux_tray_menu();
                        coord.on_startup();
                        coord.drain_events();
                        *coordinator.borrow_mut() = Some(coord);

                        let coord_wake = coordinator.clone();
                        crate::ui::linux::install_wake_callback(move || {
                            if let Ok(mut guard) = coord_wake.try_borrow_mut()
                                && let Some(app_coord) = guard.as_mut()
                            {
                                app_coord.drain_events();
                            }
                        });

                        let coord_tick = coordinator.clone();
                        let src = glib::timeout_add_local(Duration::from_millis(33), move || {
                            if let Ok(mut guard) = coord_tick.try_borrow_mut()
                                && let Some(app_coord) = guard.as_mut()
                            {
                                app_coord.on_ui_tick();
                            }
                            glib::ControlFlow::Continue
                        });
                        *timer_id.borrow_mut() = Some(src);
                    }
                    Err(err) => {
                        *init_err.borrow_mut() = Some(err);
                        gtk_app.quit();
                    }
                }
            });
        }

        {
            let coordinator = coordinator.clone();
            let hold_guard = hold_guard.clone();
            let timer_id = timer_id.clone();
            app.connect_shutdown(move |_| {
                crate::ui::linux::clear_wake_callback();
                if let Some(id) = timer_id.borrow_mut().take() {
                    id.remove();
                }
                drop(coordinator.borrow_mut().take());
                drop(hold_guard.borrow_mut().take());
                GTK_APP.with(|slot| {
                    *slot.borrow_mut() = None;
                });
            });
        }

        let _ = app.run_with_args::<&str>(&[]);

        if let Some(err) = init_err.borrow_mut().take() {
            return Err(err);
        }
        Ok(())
    }

    fn new_linux_coordinator(
        engine: AsrEngine,
        event_tx: Sender<InternalEvent>,
        event_rx: Receiver<InternalEvent>,
    ) -> Result<AppCoordinator, String> {
        let (config, dictionary, history, draft_path, recovered_draft) =
            AppCoordinator::init_storage();
        let wake = WakeHandle;

        let models_dir = engine.models_dir().to_path_buf();
        let vad_path = engine.vad_path().to_path_buf();
        let installed_packs = installed_pack_ids(&models_dir);
        let installed_langs = installed_languages(&models_dir);

        let (hk_tx, hk_rx) = unbounded::<HotkeyCommand>();
        spawn_wake_bridge("hk-bridge", hk_rx, event_tx.clone(), wake, InternalEvent::Hotkey)?;

        let hook = PlatformKeyboardHook::install(
            config.hotkey.clone(),
            config.trigger_mode,
            config.hold_threshold_ms,
            hk_tx,
        )?;

        let ev_tx_asr = event_tx.clone();
        let asr = AsrWorkerHandle::spawn(
            engine,
            config.active_pack_id.clone(),
            config.auto_detect_all_packs,
            config.enable_paragraphing,
            dictionary.clone(),
            Box::new(move |ev| {
                let _ = ev_tx_asr.send(InternalEvent::Asr(ev));
                wake.post();
            }),
        );

        let ev_tx_mm = event_tx.clone();
        let model_manager = ModelManagerHandle::spawn(
            models_dir.clone(),
            vad_path,
            Box::new(move |ev| {
                let _ = ev_tx_mm.send(InternalEvent::Model(ev));
                wake.post();
            }),
        );

        let (set_tx, set_rx) = unbounded::<SettingsAction>();
        spawn_wake_bridge(
            "settings-bridge",
            set_rx,
            event_tx.clone(),
            wake,
            InternalEvent::Settings,
        )?;

        let (tray_tx, tray_rx) = unbounded::<TrayAction>();
        spawn_wake_bridge(
            "tray-bridge",
            tray_rx,
            event_tx.clone(),
            wake,
            InternalEvent::Tray,
        )?;

        let mut tray = TrayController::install(tray_tx, wake, config.ui_language)?;
        tray.set_state(
            IconState::Idle,
            &config.hotkey.display_label_for(config.ui_language),
        );

        let (overlay_tx, overlay_rx) = unbounded::<crate::ui::OverlayAction>();
        spawn_wake_bridge(
            "overlay-bridge",
            overlay_rx,
            event_tx.clone(),
            wake,
            InternalEvent::Overlay,
        )?;
        let mut overlay = OverlayWindow::create(overlay_tx)?;
        overlay.set_ui_language(config.ui_language);

        let settings = SettingsWindow::create(
            config.clone(),
            dictionary.clone(),
            installed_packs.clone(),
            installed_langs.clone(),
            history.items.clone(),
            set_tx,
        )?;

        let (import_tx, import_rx) = unbounded();
        spawn_wake_bridge(
            "import-bridge",
            import_rx,
            event_tx.clone(),
            wake,
            InternalEvent::Import,
        )?;
        let mut import = ImportWindow::create(import_tx)?;
        import.set_ui_language(config.ui_language);
        import.set_installed_languages(installed_langs.clone());

        Ok(AppCoordinator {
            wake,
            overlay_model: OverlayModel {
                show_live_text: config.show_live_text,
                ..Default::default()
            },
            config,
            dictionary,
            history,
            paused: false,
            models_dir,
            installed_packs,
            installed_langs,
            pack_cancels: HashMap::new(),
            tray,
            overlay,
            settings,
            import,
            import_cancel: None,
            _hook: hook,
            asr,
            model_manager,
            active_audio: None,
            mic_test_audio: None,
            paste_worker: None,
            live_typer: None,
            event_tx,
            event_rx,
            active_session_id: 0,
            active_cancel_flag: None,
            active_recording: None,
            capture_started_at: None,
            capture_target: None,
            draft_path,
            recovered_draft,
            state: DictationState::Idle,
            asr_failed: false,
            session_status: None,
            error_hide_ticks: 0,
        })
    }
}
