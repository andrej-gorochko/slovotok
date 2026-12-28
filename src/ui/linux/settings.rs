use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Mutex;

use crossbeam_channel::{Receiver, Sender, unbounded};
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, DropDown, DropTarget, Frame, Label, Notebook, Orientation,
    ProgressBar, ScrolledWindow, SearchEntry, Separator, StringList, Switch, TextView, Window,
    WrapMode, gdk, glib, pango,
};

use crate::asr::catalog::{
    ModelPackSpec, all_packs, lang_badge, lang_label_with_code, pack_display_name,
};
use crate::audio::capture::{AudioInputDeviceInfo, list_input_devices};
use crate::hotkey::binding::{HotkeyBinding, ModifierKey, TriggerMode, VK_ESCAPE, is_modifier_vk};
use crate::hotkey::linux_hook::LinuxKeyboardHook;
use crate::i18n::{UiLanguage, fmt_history_count, tr};
use crate::storage::config::{InsertMode, LanguagePreference, UserConfig};
use crate::storage::dictionary::{
    DictionaryConfig, parse_hotwords_lines, parse_replacements_lines,
};
use crate::storage::history::HistoryItem;
use crate::ui::linux::WakeHandle;
use crate::ui::theme::smooth_level;

pub static HOTKEY_CAPTURE_RX: Mutex<Option<Receiver<(u32, bool)>>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Dictation,
    Languages,
    Dictionary,
    History,
}

impl SettingsTab {
    fn index(self) -> u32 {
        match self {
            SettingsTab::Dictation => 0,
            SettingsTab::Languages => 1,
            SettingsTab::Dictionary => 2,
            SettingsTab::History => 3,
        }
    }
}

#[derive(Clone, Debug)]
pub enum SettingsAction {
    ConfigUpdated(UserConfig),
    DictionaryUpdated(DictionaryConfig),
    OpenDictionaryFile,
    DownloadPack(String),
    CancelDownloadPack(String),
    DeletePack(String),
    SelectPack(String),
    CopyHistoryItem(u64),
    DeleteHistoryItem(u64),
    ClearHistory,
    ToggleMicTest(bool),
    MinimizedToTray,
    ExitRequested,
    OpenImport,
    DroppedAudio(Result<std::path::PathBuf, String>),
}

struct SettingsState {
    action_tx: Sender<SettingsAction>,
    config: UserConfig,
    dictionary: DictionaryConfig,
    installed_packs: Vec<String>,
    installed_langs: Vec<(String, String)>,
    pack_downloads: HashMap<String, u8>,
    pack_filter: String,
    pack_status_msg: Option<String>,
    dict_status_msg: Option<String>,
    history: Vec<HistoryItem>,
    devices: Vec<AudioInputDeviceInfo>,
    mic_testing: bool,
    mic_level_smooth: f32,
    capturing_hotkey: bool,
    capture_held_mods: BTreeSet<ModifierKey>,
    capture_peak_mods: BTreeSet<ModifierKey>,
    capture_any_key_down: bool,
    suppress_signals: bool,
}

struct SettingsWidgets {
    window: Window,
    header_title: Label,
    ui_lang_dd: DropDown,
    notebook: Notebook,
    tab_lbl_dictation: Label,
    tab_lbl_languages: Label,
    tab_lbl_dictionary: Label,
    tab_lbl_history: Label,
    // Tab 0: Dictation
    sec_dictation: Label,
    lbl_hotkey: Label,
    hotkey_value: Label,
    btn_hotkey: Button,
    wayland_hint: Label,
    lbl_mode: Label,
    mode_dd: DropDown,
    lbl_insert: Label,
    insert_dd: DropDown,
    lbl_rec_lang: Label,
    rec_lang_dd: DropDown,
    sec_mic: Label,
    mic_dd: DropDown,
    lbl_level: Label,
    mic_level_bar: ProgressBar,
    btn_mic_test: Button,
    sec_system: Label,
    lbl_sw_live: Label,
    sw_live: Switch,
    lbl_sw_para: Label,
    sw_para: Switch,
    lbl_sw_sound: Label,
    sw_sound: Switch,
    lbl_sw_autostart: Label,
    sw_autostart: Switch,
    // Tab 1: Languages
    lbl_sw_auto_packs: Label,
    sw_auto_packs: Switch,
    search_langs: SearchEntry,
    pack_status_lbl: Label,
    pack_list_box: GtkBox,
    // Tab 2: Dictionary
    lbl_sw_context: Label,
    sw_context: Switch,
    lbl_boost: Label,
    boost_dd: DropDown,
    sec_hotwords: Label,
    hotwords_view: TextView,
    sec_replacements: Label,
    replacements_view: TextView,
    dict_status_lbl: Label,
    btn_open_json: Button,
    btn_save_dict: Button,
    // Tab 3: History
    hist_count_lbl: Label,
    btn_clear_hist: Button,
    hist_list_box: GtkBox,
    // Footer
    btn_import: Button,
    btn_exit: Button,
    btn_hide: Button,
}

pub struct SettingsWindow {
    widgets: Rc<SettingsWidgets>,
    state: Rc<RefCell<SettingsState>>,
}

impl SettingsWindow {
    pub fn create(
        config: UserConfig,
        dictionary: DictionaryConfig,
        installed_packs: Vec<String>,
        installed_langs: Vec<(String, String)>,
        history: Vec<HistoryItem>,
        action_tx: Sender<SettingsAction>,
    ) -> Result<Self, String> {
        let ui_lang = config.ui_language;
        let s = tr(ui_lang);
        let devices = list_input_devices();

        let window = Window::builder()
            .title(s.settings_title)
            .default_width(620)
            .default_height(600)
            .resizable(true)
            .build();

        let root = GtkBox::new(Orientation::Vertical, 10);
        root.set_margin_top(12);
        root.set_margin_bottom(12);
        root.set_margin_start(14);
        root.set_margin_end(14);

        // Header bar with app title + UI language selector
        let header = GtkBox::new(Orientation::Horizontal, 10);
        let header_title = Label::new(Some(s.settings_title));
        header_title.set_xalign(0.0);
        header_title.set_hexpand(true);
        header_title.add_css_class("title-3");
        let ui_lang_dd = DropDown::new(Some(build_ui_lang_list()), None::<gtk4::Expression>);
        ui_lang_dd.set_selected(ui_lang_index(ui_lang));
        ui_lang_dd.set_tooltip_text(Some(s.lbl_ui_lang));
        header.append(&header_title);
        header.append(&ui_lang_dd);

        let notebook = Notebook::new();
        notebook.set_vexpand(true);

        // === Tab 0: Dictation ===
        let tab0_box = GtkBox::new(Orientation::Vertical, 10);
        tab0_box.set_margin_top(12);
        tab0_box.set_margin_bottom(12);
        tab0_box.set_margin_start(12);
        tab0_box.set_margin_end(12);

        let sec_dictation = section_label(s.sec_dictation);
        let dict_frame = Frame::new(None);
        let dict_inner = GtkBox::new(Orientation::Vertical, 8);
        dict_inner.set_margin_top(10);
        dict_inner.set_margin_bottom(10);
        dict_inner.set_margin_start(12);
        dict_inner.set_margin_end(12);

        let hk_row = GtkBox::new(Orientation::Horizontal, 8);
        let lbl_hotkey = Label::new(Some(s.lbl_hotkey));
        lbl_hotkey.set_xalign(0.0);
        lbl_hotkey.set_hexpand(true);
        let hotkey_value = Label::new(Some(&config.hotkey.display_label_for(ui_lang)));
        hotkey_value.add_css_class("monospace");
        let btn_hotkey = Button::with_label(s.btn_change);
        hk_row.append(&lbl_hotkey);
        hk_row.append(&hotkey_value);
        hk_row.append(&btn_hotkey);

        let wayland_hint = Label::new(Some(s.wayland_hotkey_hint));
        wayland_hint.set_xalign(0.0);
        wayland_hint.set_wrap(true);
        wayland_hint.add_css_class("dim-label");

        let lbl_mode = Label::new(Some(s.lbl_mode));
        lbl_mode.set_xalign(0.0);
        lbl_mode.set_hexpand(true);
        let mode_dd = DropDown::new(Some(build_mode_list(ui_lang)), None::<gtk4::Expression>);
        mode_dd.set_selected(trigger_mode_index(config.trigger_mode));
        let mode_row = row_with(&lbl_mode, &mode_dd);

        let lbl_insert = Label::new(Some(s.lbl_insert));
        lbl_insert.set_xalign(0.0);
        lbl_insert.set_hexpand(true);
        let insert_dd = DropDown::new(Some(build_insert_list(ui_lang)), None::<gtk4::Expression>);
        insert_dd.set_selected(insert_mode_index(config.insert_mode));
        let insert_row = row_with(&lbl_insert, &insert_dd);

        let lbl_rec_lang = Label::new(Some(s.lbl_rec_lang));
        lbl_rec_lang.set_xalign(0.0);
        lbl_rec_lang.set_hexpand(true);
        let rec_lang_dd = DropDown::new(
            Some(build_rec_lang_list(&installed_langs, ui_lang)),
            None::<gtk4::Expression>,
        );
        rec_lang_dd.set_selected(selected_lang_index(&installed_langs, &config.language_preference));
        let rec_lang_row = row_with(&lbl_rec_lang, &rec_lang_dd);

        dict_inner.append(&hk_row);
        dict_inner.append(&wayland_hint);
        dict_inner.append(&mode_row);
        dict_inner.append(&insert_row);
        dict_inner.append(&rec_lang_row);
        dict_frame.set_child(Some(&dict_inner));

        // Mic section
        let sec_mic = section_label(s.sec_mic);
        let mic_frame = Frame::new(None);
        let mic_inner = GtkBox::new(Orientation::Vertical, 8);
        mic_inner.set_margin_top(10);
        mic_inner.set_margin_bottom(10);
        mic_inner.set_margin_start(12);
        mic_inner.set_margin_end(12);

        let mic_dd = DropDown::new(
            Some(build_mic_list(&devices, ui_lang)),
            None::<gtk4::Expression>,
        );
        mic_dd.set_selected(selected_mic_index(&devices, config.input_device_id.as_deref()));

        let lvl_row = GtkBox::new(Orientation::Horizontal, 8);
        let lbl_level = Label::new(Some(s.lbl_level));
        lbl_level.set_xalign(0.0);
        let mic_level_bar = ProgressBar::new();
        mic_level_bar.set_hexpand(true);
        mic_level_bar.set_valign(Align::Center);
        let btn_mic_test = Button::with_label(s.btn_mic_test);
        lvl_row.append(&lbl_level);
        lvl_row.append(&mic_level_bar);
        lvl_row.append(&btn_mic_test);

        mic_inner.append(&mic_dd);
        mic_inner.append(&lvl_row);
        mic_frame.set_child(Some(&mic_inner));

        // System section
        let sec_system = section_label(s.sec_system);
        let sys_frame = Frame::new(None);
        let sys_inner = GtkBox::new(Orientation::Vertical, 6);
        sys_inner.set_margin_top(10);
        sys_inner.set_margin_bottom(10);
        sys_inner.set_margin_start(12);
        sys_inner.set_margin_end(12);

        let (lbl_sw_live, sw_live, row_live) = switch_row(s.sw_live_text, config.show_live_text);
        let (lbl_sw_para, sw_para, row_para) =
            switch_row(s.sw_paragraphing, config.enable_paragraphing);
        let (lbl_sw_sound, sw_sound, row_sound) = switch_row(s.sw_sound_cues, config.sound_cues);
        let (lbl_sw_autostart, sw_autostart, row_auto) =
            switch_row(s.sw_autostart, config.autostart);
        sys_inner.append(&row_live);
        sys_inner.append(&row_para);
        sys_inner.append(&row_sound);
        sys_inner.append(&row_auto);
        sys_frame.set_child(Some(&sys_inner));

        tab0_box.append(&sec_dictation);
        tab0_box.append(&dict_frame);
        tab0_box.append(&sec_mic);
        tab0_box.append(&mic_frame);
        tab0_box.append(&sec_system);
        tab0_box.append(&sys_frame);

        let tab0_scroll = ScrolledWindow::builder().child(&tab0_box).vexpand(true).build();
        let tab_lbl_dictation = Label::new(Some(s.tab_dictation));
        notebook.append_page(&tab0_scroll, Some(&tab_lbl_dictation));

        // === Tab 1: Languages ===
        let tab1_box = GtkBox::new(Orientation::Vertical, 8);
        tab1_box.set_margin_top(12);
        tab1_box.set_margin_bottom(12);
        tab1_box.set_margin_start(12);
        tab1_box.set_margin_end(12);

        let (lbl_sw_auto_packs, sw_auto_packs, row_auto_packs) =
            switch_row(s.sw_auto_all_packs, config.auto_detect_all_packs);
        let search_langs = SearchEntry::new();
        search_langs.set_placeholder_text(Some(s.search_langs_placeholder));
        let pack_status_lbl = Label::new(None);
        pack_status_lbl.set_xalign(0.0);
        pack_status_lbl.set_wrap(true);
        pack_status_lbl.add_css_class("dim-label");

        let pack_list_box = GtkBox::new(Orientation::Vertical, 6);
        let pack_scroll = ScrolledWindow::builder()
            .child(&pack_list_box)
            .vexpand(true)
            .build();

        tab1_box.append(&row_auto_packs);
        tab1_box.append(&search_langs);
        tab1_box.append(&pack_status_lbl);
        tab1_box.append(&pack_scroll);

        let tab_lbl_languages = Label::new(Some(s.tab_languages));
        notebook.append_page(&tab1_box, Some(&tab_lbl_languages));

        // === Tab 2: Dictionary ===
        let tab2_box = GtkBox::new(Orientation::Vertical, 8);
        tab2_box.set_margin_top(12);
        tab2_box.set_margin_bottom(12);
        tab2_box.set_margin_start(12);
        tab2_box.set_margin_end(12);

        let (lbl_sw_context, sw_context, row_context) =
            switch_row(s.sw_context_biasing, dictionary.context_enabled);
        let lbl_boost = Label::new(Some(s.lbl_boost));
        lbl_boost.set_xalign(0.0);
        lbl_boost.set_hexpand(true);
        let boost_dd = DropDown::new(Some(build_boost_list(ui_lang)), None::<gtk4::Expression>);
        boost_dd.set_selected(boost_index(dictionary.context_score));
        let boost_row = row_with(&lbl_boost, &boost_dd);

        let sec_hotwords = section_label(s.sec_hotwords);
        let hotwords_view = TextView::builder()
            .wrap_mode(WrapMode::WordChar)
            .left_margin(6)
            .right_margin(6)
            .top_margin(6)
            .bottom_margin(6)
            .build();
        hotwords_view
            .buffer()
            .set_text(&dictionary.hotwords_to_lines().replace("\r\n", "\n"));
        let hotwords_scroll = ScrolledWindow::builder()
            .child(&hotwords_view)
            .vexpand(true)
            .min_content_height(100)
            .build();

        let sec_replacements = section_label(s.sec_replacements);
        let replacements_view = TextView::builder()
            .wrap_mode(WrapMode::WordChar)
            .left_margin(6)
            .right_margin(6)
            .top_margin(6)
            .bottom_margin(6)
            .build();
        replacements_view
            .buffer()
            .set_text(&dictionary.replacements_to_lines().replace("\r\n", "\n"));
        let replacements_scroll = ScrolledWindow::builder()
            .child(&replacements_view)
            .vexpand(true)
            .min_content_height(100)
            .build();

        let dict_status_lbl = Label::new(None);
        dict_status_lbl.set_xalign(0.0);
        dict_status_lbl.add_css_class("dim-label");

        let dict_btn_row = GtkBox::new(Orientation::Horizontal, 8);
        dict_btn_row.set_halign(Align::End);
        let btn_open_json = Button::with_label(s.btn_open_json);
        let btn_save_dict = Button::with_label(s.btn_save_dict);
        btn_save_dict.add_css_class("suggested-action");
        dict_btn_row.append(&btn_open_json);
        dict_btn_row.append(&btn_save_dict);

        tab2_box.append(&row_context);
        tab2_box.append(&boost_row);
        tab2_box.append(&sec_hotwords);
        tab2_box.append(&hotwords_scroll);
        tab2_box.append(&sec_replacements);
        tab2_box.append(&replacements_scroll);
        tab2_box.append(&dict_status_lbl);
        tab2_box.append(&dict_btn_row);

        let tab_lbl_dictionary = Label::new(Some(s.tab_dictionary));
        notebook.append_page(&tab2_box, Some(&tab_lbl_dictionary));

        // === Tab 3: History ===
        let tab3_box = GtkBox::new(Orientation::Vertical, 8);
        tab3_box.set_margin_top(12);
        tab3_box.set_margin_bottom(12);
        tab3_box.set_margin_start(12);
        tab3_box.set_margin_end(12);

        let hist_top = GtkBox::new(Orientation::Horizontal, 8);
        let hist_count_lbl = Label::new(Some(&fmt_history_count(ui_lang, history.len())));
        hist_count_lbl.set_xalign(0.0);
        hist_count_lbl.set_hexpand(true);
        let btn_clear_hist = Button::with_label(s.btn_clear_history);
        btn_clear_hist.add_css_class("destructive-action");
        hist_top.append(&hist_count_lbl);
        hist_top.append(&btn_clear_hist);

        let hist_list_box = GtkBox::new(Orientation::Vertical, 6);
        let hist_scroll = ScrolledWindow::builder()
            .child(&hist_list_box)
            .vexpand(true)
            .build();

        tab3_box.append(&hist_top);
        tab3_box.append(&hist_scroll);

        let tab_lbl_history = Label::new(Some(s.tab_history));
        notebook.append_page(&tab3_box, Some(&tab_lbl_history));

        // Footer
        let footer = GtkBox::new(Orientation::Horizontal, 8);
        let btn_import = Button::with_label(s.btn_import_audio);
        let spacer = GtkBox::new(Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        let btn_exit = Button::with_label(s.btn_exit);
        btn_exit.add_css_class("destructive-action");
        let btn_hide = Button::with_label(s.btn_hide_to_tray);
        btn_hide.add_css_class("suggested-action");
        footer.append(&btn_import);
        footer.append(&spacer);
        footer.append(&btn_exit);
        footer.append(&btn_hide);

        root.append(&header);
        root.append(&notebook);
        root.append(&Separator::new(Orientation::Horizontal));
        root.append(&footer);
        window.set_child(Some(&root));

        let state = Rc::new(RefCell::new(SettingsState {
            action_tx,
            config,
            dictionary,
            installed_packs,
            installed_langs,
            pack_downloads: HashMap::new(),
            pack_filter: String::new(),
            pack_status_msg: None,
            dict_status_msg: None,
            history,
            devices,
            mic_testing: false,
            mic_level_smooth: 0.0,
            capturing_hotkey: false,
            capture_held_mods: BTreeSet::new(),
            capture_peak_mods: BTreeSet::new(),
            capture_any_key_down: false,
            suppress_signals: false,
        }));

        let widgets = Rc::new(SettingsWidgets {
            window,
            header_title,
            ui_lang_dd,
            notebook,
            tab_lbl_dictation,
            tab_lbl_languages,
            tab_lbl_dictionary,
            tab_lbl_history,
            sec_dictation,
            lbl_hotkey,
            hotkey_value,
            btn_hotkey,
            wayland_hint,
            lbl_mode,
            mode_dd,
            lbl_insert,
            insert_dd,
            lbl_rec_lang,
            rec_lang_dd,
            sec_mic,
            mic_dd,
            lbl_level,
            mic_level_bar,
            btn_mic_test,
            sec_system,
            lbl_sw_live,
            sw_live,
            lbl_sw_para,
            sw_para,
            lbl_sw_sound,
            sw_sound,
            lbl_sw_autostart,
            sw_autostart,
            lbl_sw_auto_packs,
            sw_auto_packs,
            search_langs,
            pack_status_lbl,
            pack_list_box,
            lbl_sw_context,
            sw_context,
            lbl_boost,
            boost_dd,
            sec_hotwords,
            hotwords_view,
            sec_replacements,
            replacements_view,
            dict_status_lbl,
            btn_open_json,
            btn_save_dict,
            hist_count_lbl,
            btn_clear_hist,
            hist_list_box,
            btn_import,
            btn_exit,
            btn_hide,
        });

        let win = Self { widgets, state };
        win.connect_signals();
        rebuild_pack_list(&win.widgets, &win.state);
        rebuild_history_list(&win.widgets, &win.state);
        Ok(win)
    }

    fn connect_signals(&self) {
        let w = &self.widgets;
        let st_rc = &self.state;

        // Close request hides to tray
        {
            let st_rc = st_rc.clone();
            let w_rc = w.clone();
            w.window.connect_close_request(move |window| {
                stop_capture_and_mic(&w_rc, &st_rc);
                window.set_visible(false);
                let tx = st_rc.borrow().action_tx.clone();
                let _ = tx.send(SettingsAction::MinimizedToTray);
                WakeHandle.post();
                glib::Propagation::Stop
            });
        }

        // Drag-and-drop audio files
        let drop_target = DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        {
            let st_rc = st_rc.clone();
            drop_target.connect_drop(move |_target, value, _x, _y| {
                if let Ok(list) = value.get::<gdk::FileList>()
                    && let Some(path) = list.files().into_iter().find_map(|f| f.path())
                {
                    let tx = st_rc.borrow().action_tx.clone();
                    let _ = tx.send(SettingsAction::DroppedAudio(Ok(path)));
                    WakeHandle.post();
                    return true;
                }
                false
            });
        }
        w.window.add_controller(drop_target);

        // UI language dropdown (live instant relabel!)
        {
            let st_rc = st_rc.clone();
            let w_rc = w.clone();
            w.ui_lang_dd.connect_selected_notify(move |dd| {
                let updated = {
                    let mut st = st_rc.borrow_mut();
                    if st.suppress_signals {
                        return;
                    }
                    let lang = UiLanguage::all()
                        .get(dd.selected() as usize)
                        .copied()
                        .unwrap_or(UiLanguage::Auto);
                    if st.config.ui_language == lang {
                        return;
                    }
                    st.config.ui_language = lang;
                    (st.config.clone(), st.action_tx.clone())
                };
                apply_ui_language(&w_rc, &st_rc);
                let _ = updated.1.send(SettingsAction::ConfigUpdated(updated.0));
                WakeHandle.post();
            });
        }

        // Hotkey capture button
        {
            let st_rc = st_rc.clone();
            let w_rc = w.clone();
            w.btn_hotkey.connect_clicked(move |_| {
                let (capturing, ui_lang) = {
                    let mut st = st_rc.borrow_mut();
                    st.capturing_hotkey = !st.capturing_hotkey;
                    st.capture_held_mods.clear();
                    st.capture_peak_mods.clear();
                    st.capture_any_key_down = false;
                    (st.capturing_hotkey, st.config.ui_language)
                };
                if capturing {
                    let (tx, rx) = unbounded();
                    LinuxKeyboardHook::set_capture_channel(Some(tx));
                    if let Ok(mut guard) = HOTKEY_CAPTURE_RX.lock() {
                        *guard = Some(rx);
                    }
                    w_rc.btn_hotkey.set_label(tr(ui_lang).btn_press_keys);
                } else {
                    LinuxKeyboardHook::set_capture_channel(None);
                    if let Ok(mut guard) = HOTKEY_CAPTURE_RX.lock() {
                        *guard = None;
                    }
                    w_rc.btn_hotkey.set_label(tr(ui_lang).btn_change);
                }
            });
        }

        // Trigger mode
        {
            let st_rc = st_rc.clone();
            w.mode_dd.connect_selected_notify(move |dd| {
                emit_config_update(&st_rc, |cfg| {
                    cfg.trigger_mode = match dd.selected() {
                        1 => TriggerMode::PushToTalk,
                        2 => TriggerMode::Toggle,
                        _ => TriggerMode::Hybrid,
                    };
                });
            });
        }

        // Insert mode
        {
            let st_rc = st_rc.clone();
            w.insert_dd.connect_selected_notify(move |dd| {
                emit_config_update(&st_rc, |cfg| {
                    cfg.insert_mode = if dd.selected() == 1 {
                        InsertMode::LiveTyping
                    } else {
                        InsertMode::PasteOnFinish
                    };
                });
            });
        }

        // Recognition language
        {
            let st_rc = st_rc.clone();
            w.rec_lang_dd.connect_selected_notify(move |dd| {
                let updated = {
                    let mut st = st_rc.borrow_mut();
                    if st.suppress_signals {
                        return;
                    }
                    let sel = dd.selected();
                    st.config.language_preference = if sel == 0 || sel == gtk4::INVALID_LIST_POSITION
                    {
                        LanguagePreference::Auto
                    } else if let Some((_, code)) = st.installed_langs.get((sel - 1) as usize) {
                        LanguagePreference::Fixed(code.clone())
                    } else {
                        LanguagePreference::Auto
                    };
                    (st.config.clone(), st.action_tx.clone())
                };
                let _ = updated.1.send(SettingsAction::ConfigUpdated(updated.0));
                WakeHandle.post();
            });
        }

        // Microphone selector
        {
            let st_rc = st_rc.clone();
            w.mic_dd.connect_selected_notify(move |dd| {
                let updated = {
                    let mut st = st_rc.borrow_mut();
                    if st.suppress_signals {
                        return;
                    }
                    let sel = dd.selected();
                    st.config.input_device_id = if sel == 0 || sel == gtk4::INVALID_LIST_POSITION {
                        None
                    } else {
                        st.devices.get((sel - 1) as usize).map(|d| d.id.clone())
                    };
                    (st.config.clone(), st.action_tx.clone())
                };
                let _ = updated.1.send(SettingsAction::ConfigUpdated(updated.0));
                WakeHandle.post();
            });
        }

        // Mic test button
        {
            let st_rc = st_rc.clone();
            let w_rc = w.clone();
            w.btn_mic_test.connect_clicked(move |_| {
                let (testing, ui_lang, tx) = {
                    let mut st = st_rc.borrow_mut();
                    st.mic_testing = !st.mic_testing;
                    if !st.mic_testing {
                        st.mic_level_smooth = 0.0;
                    }
                    (st.mic_testing, st.config.ui_language, st.action_tx.clone())
                };
                let s = tr(ui_lang);
                w_rc.btn_mic_test
                    .set_label(if testing { s.btn_mic_stop } else { s.btn_mic_test });
                if !testing {
                    w_rc.mic_level_bar.set_fraction(0.0);
                }
                let _ = tx.send(SettingsAction::ToggleMicTest(testing));
                WakeHandle.post();
            });
        }

        // System switches
        connect_config_switch(&w.sw_live, st_rc, |cfg, v| cfg.show_live_text = v);
        connect_config_switch(&w.sw_para, st_rc, |cfg, v| cfg.enable_paragraphing = v);
        connect_config_switch(&w.sw_sound, st_rc, |cfg, v| cfg.sound_cues = v);
        connect_config_switch(&w.sw_autostart, st_rc, |cfg, v| cfg.autostart = v);
        connect_config_switch(&w.sw_auto_packs, st_rc, |cfg, v| {
            cfg.auto_detect_all_packs = v;
        });

        // Language search entry
        {
            let st_rc = st_rc.clone();
            let w_rc = w.clone();
            w.search_langs.connect_search_changed(move |entry| {
                st_rc.borrow_mut().pack_filter = entry.text().to_string();
                rebuild_pack_list(&w_rc, &st_rc);
            });
        }

        // Dictionary open JSON & save
        {
            let st_rc = st_rc.clone();
            w.btn_open_json.connect_clicked(move |_| {
                let tx = st_rc.borrow().action_tx.clone();
                let _ = tx.send(SettingsAction::OpenDictionaryFile);
                WakeHandle.post();
            });
        }
        {
            let st_rc = st_rc.clone();
            let w_rc = w.clone();
            w.btn_save_dict.connect_clicked(move |_| {
                let hot_buf = w_rc.hotwords_view.buffer();
                let hot_text = hot_buf.text(&hot_buf.start_iter(), &hot_buf.end_iter(), false);
                let rep_buf = w_rc.replacements_view.buffer();
                let rep_text = rep_buf.text(&rep_buf.start_iter(), &rep_buf.end_iter(), false);

                let (dict, tx) = {
                    let mut st = st_rc.borrow_mut();
                    st.dictionary.context_enabled = w_rc.sw_context.is_active();
                    st.dictionary.context_score = boost_score(w_rc.boost_dd.selected());
                    st.dictionary.hotwords = parse_hotwords_lines(hot_text.as_str());
                    st.dictionary.replacements = parse_replacements_lines(rep_text.as_str());
                    st.dictionary = st.dictionary.clone().sanitized();
                    (st.dictionary.clone(), st.action_tx.clone())
                };
                let _ = tx.send(SettingsAction::DictionaryUpdated(dict));
                WakeHandle.post();
            });
        }

        // Clear history
        {
            let st_rc = st_rc.clone();
            w.btn_clear_hist.connect_clicked(move |_| {
                let tx = st_rc.borrow().action_tx.clone();
                let _ = tx.send(SettingsAction::ClearHistory);
                WakeHandle.post();
            });
        }

        // Footer buttons
        {
            let st_rc = st_rc.clone();
            w.btn_import.connect_clicked(move |_| {
                let tx = st_rc.borrow().action_tx.clone();
                let _ = tx.send(SettingsAction::OpenImport);
                WakeHandle.post();
            });
        }
        {
            let st_rc = st_rc.clone();
            w.btn_exit.connect_clicked(move |_| {
                let tx = st_rc.borrow().action_tx.clone();
                let _ = tx.send(SettingsAction::ExitRequested);
                WakeHandle.post();
            });
        }
        {
            let st_rc = st_rc.clone();
            let w_rc = w.clone();
            w.btn_hide.connect_clicked(move |_| {
                stop_capture_and_mic(&w_rc, &st_rc);
                w_rc.window.set_visible(false);
                let tx = st_rc.borrow().action_tx.clone();
                let _ = tx.send(SettingsAction::MinimizedToTray);
                WakeHandle.post();
            });
        }
    }

    pub fn show(&self, config: &UserConfig) {
        self.sync_config(config);
        self.widgets.window.present();
    }

    pub fn show_tab(&self, config: &UserConfig, tab: SettingsTab) {
        self.sync_config(config);
        self.widgets.notebook.set_current_page(Some(tab.index()));
        self.widgets.window.present();
    }

    pub fn sync_config(&self, config: &UserConfig) {
        let lang_changed = {
            let mut st = self.state.borrow_mut();
            let changed = st.config.ui_language != config.ui_language;
            st.config = config.clone();
            st.suppress_signals = true;
            changed
        };

        let w = &self.widgets;
        if lang_changed {
            apply_ui_language(w, &self.state);
        }

        let (ui_lang, langs, devices, capturing) = {
            let st = self.state.borrow();
            (
                st.config.ui_language,
                st.installed_langs.clone(),
                st.devices.clone(),
                st.capturing_hotkey,
            )
        };
        let s = tr(ui_lang);

        w.ui_lang_dd.set_selected(ui_lang_index(ui_lang));
        w.hotkey_value
            .set_text(&config.hotkey.display_label_for(ui_lang));
        w.btn_hotkey
            .set_label(if capturing { s.btn_press_keys } else { s.btn_change });
        w.mode_dd
            .set_selected(trigger_mode_index(config.trigger_mode));
        w.insert_dd
            .set_selected(insert_mode_index(config.insert_mode));
        w.rec_lang_dd
            .set_selected(selected_lang_index(&langs, &config.language_preference));
        w.mic_dd
            .set_selected(selected_mic_index(&devices, config.input_device_id.as_deref()));
        w.sw_live.set_active(config.show_live_text);
        w.sw_para.set_active(config.enable_paragraphing);
        w.sw_sound.set_active(config.sound_cues);
        w.sw_autostart.set_active(config.autostart);
        w.sw_auto_packs.set_active(config.auto_detect_all_packs);

        self.state.borrow_mut().suppress_signals = false;
        rebuild_pack_list(w, &self.state);
    }

    pub fn set_ui_language(&self, lang: UiLanguage) {
        let prev_suppress = {
            let mut st = self.state.borrow_mut();
            if st.config.ui_language == lang {
                return;
            }
            st.config.ui_language = lang;
            let prev = st.suppress_signals;
            st.suppress_signals = true;
            prev
        };
        apply_ui_language(&self.widgets, &self.state);
        self.widgets.ui_lang_dd.set_selected(ui_lang_index(lang));
        self.state.borrow_mut().suppress_signals = prev_suppress;
    }

    pub fn hide(&self) {
        stop_capture_and_mic(&self.widgets, &self.state);
        self.widgets.window.set_visible(false);
    }

    pub fn set_installed_packs(
        &self,
        installed_packs: Vec<String>,
        installed_langs: Vec<(String, String)>,
    ) {
        let (ui_lang, pref) = {
            let mut st = self.state.borrow_mut();
            st.installed_packs = installed_packs;
            st.installed_langs = installed_langs.clone();
            st.suppress_signals = true;
            (st.config.ui_language, st.config.language_preference.clone())
        };
        let model = build_rec_lang_list(&installed_langs, ui_lang);
        self.widgets.rec_lang_dd.set_model(Some(&model));
        self.widgets
            .rec_lang_dd
            .set_selected(selected_lang_index(&installed_langs, &pref));
        self.state.borrow_mut().suppress_signals = false;
        rebuild_pack_list(&self.widgets, &self.state);
    }

    pub fn set_pack_download_progress(&self, pack_id: &str, pct: u8) {
        self.state
            .borrow_mut()
            .pack_downloads
            .insert(pack_id.to_string(), pct.min(100));
        rebuild_pack_list(&self.widgets, &self.state);
    }

    pub fn finish_pack_download(&self, pack_id: &str, msg: Option<String>) {
        {
            let mut st = self.state.borrow_mut();
            st.pack_downloads.remove(pack_id);
            st.pack_status_msg = msg.clone();
        }
        self.widgets
            .pack_status_lbl
            .set_text(msg.as_deref().unwrap_or(""));
        rebuild_pack_list(&self.widgets, &self.state);
    }

    pub fn set_pack_status(&self, msg: Option<String>) {
        self.state.borrow_mut().pack_status_msg = msg.clone();
        self.widgets
            .pack_status_lbl
            .set_text(msg.as_deref().unwrap_or(""));
    }

    pub fn set_dictionary(&self, dict: &DictionaryConfig, msg: Option<String>) {
        {
            let mut st = self.state.borrow_mut();
            st.dictionary = dict.clone();
            st.dict_status_msg = msg.clone();
            st.suppress_signals = true;
        }
        let w = &self.widgets;
        w.sw_context.set_active(dict.context_enabled);
        w.boost_dd.set_selected(boost_index(dict.context_score));
        w.hotwords_view
            .buffer()
            .set_text(&dict.hotwords_to_lines().replace("\r\n", "\n"));
        w.replacements_view
            .buffer()
            .set_text(&dict.replacements_to_lines().replace("\r\n", "\n"));
        w.dict_status_lbl.set_text(msg.as_deref().unwrap_or(""));
        self.state.borrow_mut().suppress_signals = false;
    }

    pub fn set_history(&self, items: Vec<HistoryItem>) {
        self.state.borrow_mut().history = items;
        rebuild_history_list(&self.widgets, &self.state);
    }

    pub fn set_mic_level(&self, level: f32) {
        let frac = {
            let mut st = self.state.borrow_mut();
            if !st.mic_testing {
                return;
            }
            st.mic_level_smooth = smooth_level(st.mic_level_smooth, level);
            st.mic_level_smooth as f64
        };
        self.widgets.mic_level_bar.set_fraction(frac.clamp(0.0, 1.0));
    }

    pub fn set_mic_test_stopped(&self) {
        let ui_lang = {
            let mut st = self.state.borrow_mut();
            st.mic_testing = false;
            st.mic_level_smooth = 0.0;
            st.config.ui_language
        };
        self.widgets.mic_level_bar.set_fraction(0.0);
        self.widgets
            .btn_mic_test
            .set_label(tr(ui_lang).btn_mic_test);
    }

    pub fn poll_hotkey_capture(&self, rx: &mut Option<Receiver<(u32, bool)>>) {
        let Some(receiver) = rx.as_ref() else {
            return;
        };
        let mut finished = false;
        let mut updated_binding: Option<(HotkeyBinding, UiLanguage)> = None;
        let mut cancelled_lang: Option<UiLanguage> = None;

        while let Ok((vk, is_down)) = receiver.try_recv() {
            let mut st = self.state.borrow_mut();
            if !st.capturing_hotkey {
                finished = true;
                break;
            }
            if is_down && vk == VK_ESCAPE {
                st.capturing_hotkey = false;
                cancelled_lang = Some(st.config.ui_language);
                finished = true;
                break;
            }
            if let Some(m) = ModifierKey::from_vk(vk) {
                if is_down {
                    st.capture_held_mods.insert(m);
                    st.capture_peak_mods.insert(m);
                    st.capture_any_key_down = true;
                } else {
                    st.capture_held_mods.remove(&m);
                    if st.capture_held_mods.is_empty() && st.capture_any_key_down {
                        let new_binding = HotkeyBinding {
                            modifiers: st.capture_peak_mods.iter().copied().collect(),
                            key: None,
                        }
                        .normalized();
                        if new_binding.is_valid() {
                            st.config.hotkey = new_binding.clone();
                            let _ = st
                                .action_tx
                                .send(SettingsAction::ConfigUpdated(st.config.clone()));
                            updated_binding = Some((new_binding, st.config.ui_language));
                        } else {
                            cancelled_lang = Some(st.config.ui_language);
                        }
                        st.capturing_hotkey = false;
                        finished = true;
                        break;
                    }
                }
            } else if is_down && !is_modifier_vk(vk) {
                let new_binding = HotkeyBinding {
                    modifiers: st.capture_held_mods.iter().copied().collect(),
                    key: Some(vk),
                }
                .normalized();
                if new_binding.is_valid() {
                    st.config.hotkey = new_binding.clone();
                    let _ = st
                        .action_tx
                        .send(SettingsAction::ConfigUpdated(st.config.clone()));
                    updated_binding = Some((new_binding, st.config.ui_language));
                } else {
                    cancelled_lang = Some(st.config.ui_language);
                }
                st.capturing_hotkey = false;
                finished = true;
                break;
            }
        }

        if finished {
            LinuxKeyboardHook::set_capture_channel(None);
            *rx = None;
            if let Some((binding, lang)) = updated_binding {
                self.widgets
                    .hotkey_value
                    .set_text(&binding.display_label_for(lang));
                self.widgets.btn_hotkey.set_label(tr(lang).btn_change);
                WakeHandle.post();
            } else if let Some(lang) = cancelled_lang {
                self.widgets.btn_hotkey.set_label(tr(lang).btn_change);
            }
        }
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        self.widgets.window.destroy();
    }
}

fn section_label(text: &str) -> Label {
    let lbl = Label::new(Some(text));
    lbl.set_xalign(0.0);
    lbl.add_css_class("heading");
    lbl
}

fn row_with(label: &Label, widget: &impl IsA<gtk4::Widget>) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 10);
    row.append(label);
    row.append(widget);
    row
}

fn switch_row(text: &str, active: bool) -> (Label, Switch, GtkBox) {
    let lbl = Label::new(Some(text));
    lbl.set_xalign(0.0);
    lbl.set_hexpand(true);
    let sw = Switch::new();
    sw.set_active(active);
    sw.set_valign(Align::Center);
    let row = GtkBox::new(Orientation::Horizontal, 10);
    row.append(&lbl);
    row.append(&sw);
    (lbl, sw, row)
}

fn connect_config_switch(
    sw: &Switch,
    st_rc: &Rc<RefCell<SettingsState>>,
    apply: impl Fn(&mut UserConfig, bool) + 'static,
) {
    let st_rc = st_rc.clone();
    sw.connect_active_notify(move |s| {
        let active = s.is_active();
        emit_config_update(&st_rc, |cfg| apply(cfg, active));
    });
}

fn emit_config_update(st_rc: &Rc<RefCell<SettingsState>>, apply: impl FnOnce(&mut UserConfig)) {
    let (cfg, tx) = {
        let mut st = st_rc.borrow_mut();
        if st.suppress_signals {
            return;
        }
        apply(&mut st.config);
        (st.config.clone(), st.action_tx.clone())
    };
    let _ = tx.send(SettingsAction::ConfigUpdated(cfg));
    WakeHandle.post();
}

fn stop_capture_and_mic(w: &Rc<SettingsWidgets>, st_rc: &Rc<RefCell<SettingsState>>) {
    let (stopped_capture, stopped_mic, ui_lang, tx) = {
        let mut st = st_rc.borrow_mut();
        let sc = st.capturing_hotkey;
        st.capturing_hotkey = false;
        let sm = st.mic_testing;
        st.mic_testing = false;
        st.mic_level_smooth = 0.0;
        (sc, sm, st.config.ui_language, st.action_tx.clone())
    };
    if stopped_capture {
        LinuxKeyboardHook::set_capture_channel(None);
        if let Ok(mut guard) = HOTKEY_CAPTURE_RX.lock() {
            *guard = None;
        }
        w.btn_hotkey.set_label(tr(ui_lang).btn_change);
    }
    if stopped_mic {
        w.mic_level_bar.set_fraction(0.0);
        w.btn_mic_test.set_label(tr(ui_lang).btn_mic_test);
        let _ = tx.send(SettingsAction::ToggleMicTest(false));
        WakeHandle.post();
    }
}

fn apply_ui_language(w: &Rc<SettingsWidgets>, st_rc: &Rc<RefCell<SettingsState>>) {
    let (
        prev_suppress,
        ui_lang,
        hotkey,
        trigger_mode,
        insert_mode,
        rec_pref,
        langs,
        devices,
        mic_id,
        capturing,
        mic_testing,
        boost_score_val,
    ) = {
        let mut st = st_rc.borrow_mut();
        let prev = st.suppress_signals;
        st.suppress_signals = true;
        (
            prev,
            st.config.ui_language,
            st.config.hotkey.clone(),
            st.config.trigger_mode,
            st.config.insert_mode,
            st.config.language_preference.clone(),
            st.installed_langs.clone(),
            st.devices.clone(),
            st.config.input_device_id.clone(),
            st.capturing_hotkey,
            st.mic_testing,
            st.dictionary.context_score,
        )
    };
    let s = tr(ui_lang);

    w.window.set_title(Some(s.settings_title));
    w.header_title.set_text(s.settings_title);
    w.ui_lang_dd.set_tooltip_text(Some(s.lbl_ui_lang));
    w.tab_lbl_dictation.set_text(s.tab_dictation);
    w.tab_lbl_languages.set_text(s.tab_languages);
    w.tab_lbl_dictionary.set_text(s.tab_dictionary);
    w.tab_lbl_history.set_text(s.tab_history);

    w.sec_dictation.set_text(s.sec_dictation);
    w.lbl_hotkey.set_text(s.lbl_hotkey);
    w.hotkey_value.set_text(&hotkey.display_label_for(ui_lang));
    w.btn_hotkey
        .set_label(if capturing { s.btn_press_keys } else { s.btn_change });
    w.wayland_hint.set_text(s.wayland_hotkey_hint);
    w.lbl_mode.set_text(s.lbl_mode);
    w.mode_dd.set_model(Some(&build_mode_list(ui_lang)));
    w.mode_dd.set_selected(trigger_mode_index(trigger_mode));
    w.lbl_insert.set_text(s.lbl_insert);
    w.insert_dd.set_model(Some(&build_insert_list(ui_lang)));
    w.insert_dd.set_selected(insert_mode_index(insert_mode));
    w.lbl_rec_lang.set_text(s.lbl_rec_lang);
    w.rec_lang_dd
        .set_model(Some(&build_rec_lang_list(&langs, ui_lang)));
    w.rec_lang_dd
        .set_selected(selected_lang_index(&langs, &rec_pref));

    w.sec_mic.set_text(s.sec_mic);
    w.mic_dd
        .set_model(Some(&build_mic_list(&devices, ui_lang)));
    w.mic_dd
        .set_selected(selected_mic_index(&devices, mic_id.as_deref()));
    w.lbl_level.set_text(s.lbl_level);
    w.btn_mic_test
        .set_label(if mic_testing { s.btn_mic_stop } else { s.btn_mic_test });

    w.sec_system.set_text(s.sec_system);
    w.lbl_sw_live.set_text(s.sw_live_text);
    w.lbl_sw_para.set_text(s.sw_paragraphing);
    w.lbl_sw_sound.set_text(s.sw_sound_cues);
    w.lbl_sw_autostart.set_text(s.sw_autostart);

    w.lbl_sw_auto_packs.set_text(s.sw_auto_all_packs);
    w.search_langs
        .set_placeholder_text(Some(s.search_langs_placeholder));

    w.lbl_sw_context.set_text(s.sw_context_biasing);
    w.lbl_boost.set_text(s.lbl_boost);
    w.boost_dd.set_model(Some(&build_boost_list(ui_lang)));
    w.boost_dd.set_selected(boost_index(boost_score_val));
    w.sec_hotwords.set_text(s.sec_hotwords);
    w.sec_replacements.set_text(s.sec_replacements);
    w.btn_open_json.set_label(s.btn_open_json);
    w.btn_save_dict.set_label(s.btn_save_dict);

    w.btn_clear_hist.set_label(s.btn_clear_history);
    w.btn_import.set_label(s.btn_import_audio);
    w.btn_exit.set_label(s.btn_exit);
    w.btn_hide.set_label(s.btn_hide_to_tray);

    st_rc.borrow_mut().suppress_signals = prev_suppress;
    rebuild_pack_list(w, st_rc);
    rebuild_history_list(w, st_rc);
}

fn rebuild_pack_list(w: &Rc<SettingsWidgets>, st_rc: &Rc<RefCell<SettingsState>>) {
    clear_box(&w.pack_list_box);

    let (ui_lang, filter, installed, active_id, downloads, tx) = {
        let st = st_rc.borrow();
        (
            st.config.ui_language,
            st.pack_filter.trim().to_lowercase(),
            st.installed_packs.clone(),
            st.config.active_pack_id.clone(),
            st.pack_downloads.clone(),
            st.action_tx.clone(),
        )
    };
    let resolved = ui_lang.resolve();
    let s = tr(ui_lang);

    for pack in all_packs() {
        if !filter.is_empty() && !pack_matches_filter(pack, &filter) {
            continue;
        }
        let is_installed = installed.iter().any(|id| id == pack.id);
        let is_active = pack.id == active_id;
        let dl_pct = downloads.get(pack.id).copied();

        let frame = Frame::new(None);
        let row = GtkBox::new(Orientation::Horizontal, 10);
        row.set_margin_top(8);
        row.set_margin_bottom(8);
        row.set_margin_start(10);
        row.set_margin_end(10);

        let info = GtkBox::new(Orientation::Vertical, 2);
        info.set_hexpand(true);

        let title_row = GtkBox::new(Orientation::Horizontal, 6);
        let name = Label::new(Some(pack_display_name(pack, resolved)));
        name.set_xalign(0.0);
        name.add_css_class("heading");
        title_row.append(&name);

        if pack.embedded {
            title_row.append(&badge_label(s.badge_embedded));
        }
        if is_active {
            title_row.append(&badge_label(s.badge_active));
        } else if is_installed {
            title_row.append(&badge_label(s.badge_installed));
        }

        let subtitle_text = format!(
            "{} · {:.1} {} · {}",
            pack.id,
            pack.size_mb,
            s.unit_mb,
            pack.langs.join(", ")
        );
        let subtitle = Label::new(Some(&subtitle_text));
        subtitle.set_xalign(0.0);
        subtitle.set_wrap(true);
        subtitle.add_css_class("dim-label");

        info.append(&title_row);
        info.append(&subtitle);
        row.append(&info);

        if let Some(pct) = dl_pct {
            let pb = ProgressBar::new();
            pb.set_fraction((pct.min(100) as f64) / 100.0);
            pb.set_text(Some(&format!("{pct}%")));
            pb.set_show_text(true);
            pb.set_valign(Align::Center);
            row.append(&pb);

            let btn = Button::with_label(s.btn_cancel);
            btn.set_valign(Align::Center);
            let tx_c = tx.clone();
            let id = pack.id.to_string();
            btn.connect_clicked(move |_| {
                let _ = tx_c.send(SettingsAction::CancelDownloadPack(id.clone()));
                WakeHandle.post();
            });
            row.append(&btn);
        } else if is_installed {
            if !is_active {
                let btn = Button::with_label(s.btn_select);
                btn.set_valign(Align::Center);
                let tx_c = tx.clone();
                let id = pack.id.to_string();
                btn.connect_clicked(move |_| {
                    let _ = tx_c.send(SettingsAction::SelectPack(id.clone()));
                    WakeHandle.post();
                });
                row.append(&btn);
            }
            if !pack.embedded {
                let btn = Button::with_label(s.btn_delete);
                btn.set_valign(Align::Center);
                btn.add_css_class("destructive-action");
                let tx_c = tx.clone();
                let id = pack.id.to_string();
                btn.connect_clicked(move |_| {
                    let _ = tx_c.send(SettingsAction::DeletePack(id.clone()));
                    WakeHandle.post();
                });
                row.append(&btn);
            }
        } else {
            let btn = Button::with_label(s.btn_download);
            btn.set_valign(Align::Center);
            btn.add_css_class("suggested-action");
            let tx_c = tx.clone();
            let id = pack.id.to_string();
            btn.connect_clicked(move |_| {
                let _ = tx_c.send(SettingsAction::DownloadPack(id.clone()));
                WakeHandle.post();
            });
            row.append(&btn);
        }

        frame.set_child(Some(&row));
        w.pack_list_box.append(&frame);
    }
}

fn rebuild_history_list(w: &Rc<SettingsWidgets>, st_rc: &Rc<RefCell<SettingsState>>) {
    clear_box(&w.hist_list_box);

    let (ui_lang, items, tx) = {
        let st = st_rc.borrow();
        (st.config.ui_language, st.history.clone(), st.action_tx.clone())
    };
    let s = tr(ui_lang);
    w.hist_count_lbl
        .set_text(&fmt_history_count(ui_lang, items.len()));
    w.btn_clear_hist.set_sensitive(!items.is_empty());

    if items.is_empty() {
        let empty = Label::new(Some(s.history_empty));
        empty.set_xalign(0.0);
        empty.add_css_class("dim-label");
        w.hist_list_box.append(&empty);
        return;
    }

    for item in items {
        let frame = Frame::new(None);
        let row = GtkBox::new(Orientation::Horizontal, 8);
        row.set_margin_top(8);
        row.set_margin_bottom(8);
        row.set_margin_start(10);
        row.set_margin_end(10);

        let text_col = GtkBox::new(Orientation::Vertical, 2);
        text_col.set_hexpand(true);
        let lbl = Label::new(Some(&item.text));
        lbl.set_xalign(0.0);
        lbl.set_wrap(true);
        lbl.set_wrap_mode(pango::WrapMode::WordChar);
        text_col.append(&lbl);

        if let Some(code) = &item.language {
            let meta = Label::new(Some(&lang_badge(code)));
            meta.set_xalign(0.0);
            meta.add_css_class("dim-label");
            text_col.append(&meta);
        }

        let btn_copy = Button::with_label(s.btn_copy);
        btn_copy.set_valign(Align::Center);
        {
            let tx_c = tx.clone();
            let id = item.id;
            btn_copy.connect_clicked(move |_| {
                let _ = tx_c.send(SettingsAction::CopyHistoryItem(id));
                WakeHandle.post();
            });
        }

        let btn_del = Button::with_label(s.btn_delete_item);
        btn_del.set_valign(Align::Center);
        btn_del.add_css_class("destructive-action");
        {
            let tx_c = tx.clone();
            let id = item.id;
            btn_del.connect_clicked(move |_| {
                let _ = tx_c.send(SettingsAction::DeleteHistoryItem(id));
                WakeHandle.post();
            });
        }

        row.append(&text_col);
        row.append(&btn_copy);
        row.append(&btn_del);
        frame.set_child(Some(&row));
        w.hist_list_box.append(&frame);
    }
}

fn badge_label(text: &str) -> Label {
    let lbl = Label::new(Some(text));
    lbl.add_css_class("caption");
    lbl.add_css_class("dim-label");
    lbl
}

fn clear_box(container: &GtkBox) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn pack_matches_filter(pack: &ModelPackSpec, query: &str) -> bool {
    pack.id.to_lowercase().contains(query)
        || pack.name_ru.to_lowercase().contains(query)
        || pack.name_en.to_lowercase().contains(query)
        || pack.langs.iter().any(|l| l.to_lowercase().contains(query))
}

fn build_ui_lang_list() -> StringList {
    let labels: Vec<String> = UiLanguage::all().into_iter().map(UiLanguage::menu_label).collect();
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    StringList::new(&refs)
}

fn ui_lang_index(lang: UiLanguage) -> u32 {
    UiLanguage::all()
        .iter()
        .position(|&l| l == lang)
        .unwrap_or(0) as u32
}

fn build_mode_list(ui_lang: UiLanguage) -> StringList {
    let s = tr(ui_lang);
    StringList::new(&[s.mode_hybrid_full, s.mode_ptt_full, s.mode_toggle_full])
}

fn trigger_mode_index(mode: TriggerMode) -> u32 {
    match mode {
        TriggerMode::Hybrid => 0,
        TriggerMode::PushToTalk => 1,
        TriggerMode::Toggle => 2,
    }
}

fn build_insert_list(ui_lang: UiLanguage) -> StringList {
    let s = tr(ui_lang);
    StringList::new(&[s.insert_paste_full, s.insert_live_full])
}

fn insert_mode_index(mode: InsertMode) -> u32 {
    match mode {
        InsertMode::PasteOnFinish => 0,
        InsertMode::LiveTyping => 1,
    }
}

fn build_rec_lang_list(langs: &[(String, String)], ui_lang: UiLanguage) -> StringList {
    let mut items = Vec::with_capacity(langs.len() + 1);
    items.push(tr(ui_lang).lang_auto.to_string());
    for (_, code) in langs {
        items.push(lang_label_with_code(code));
    }
    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
    StringList::new(&refs)
}

fn selected_lang_index(langs: &[(String, String)], pref: &LanguagePreference) -> u32 {
    match pref {
        LanguagePreference::Auto => 0,
        LanguagePreference::Fixed(code) => langs
            .iter()
            .position(|(_, c)| c.eq_ignore_ascii_case(code))
            .map(|i| (i + 1) as u32)
            .unwrap_or(0),
    }
}

fn build_mic_list(devices: &[AudioInputDeviceInfo], ui_lang: UiLanguage) -> StringList {
    let mut items = Vec::with_capacity(devices.len() + 1);
    items.push(tr(ui_lang).mic_default.to_string());
    for dev in devices {
        items.push(dev.name.clone());
    }
    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
    StringList::new(&refs)
}

fn selected_mic_index(devices: &[AudioInputDeviceInfo], id: Option<&str>) -> u32 {
    let Some(target) = id else {
        return 0;
    };
    devices
        .iter()
        .position(|d| d.id == target)
        .map(|i| (i + 1) as u32)
        .unwrap_or(0)
}

fn build_boost_list(ui_lang: UiLanguage) -> StringList {
    let s = tr(ui_lang);
    StringList::new(&[s.boost_low, s.boost_med, s.boost_high])
}

fn boost_index(score: f32) -> u32 {
    if score < 1.05 {
        0
    } else if score < 1.65 {
        1
    } else {
        2
    }
}

fn boost_score(index: u32) -> f32 {
    match index {
        0 => 0.8,
        2 => 2.0,
        _ => 1.3,
    }
}
