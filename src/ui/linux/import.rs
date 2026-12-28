use std::cell::RefCell;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crossbeam_channel::Sender;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, DropTarget, FileDialog, FileFilter, Frame, Label, Orientation,
    ProgressBar, ScrolledWindow, StringList, TextView, Window, WrapMode, gdk, gio, glib,
};

use crate::asr::catalog::{lang_badge, lang_label_with_code};
use crate::asr::worker::FileTranscriptionResult;
use crate::i18n::{UiLanguage, fmt_imp_done, tr};
use crate::storage::config::LanguagePreference;
use crate::ui::linux::WakeHandle;

#[derive(Clone, Debug)]
pub enum ImportAction {
    Choose,
    Drop(Result<PathBuf, String>),
    Cancel,
    Copy,
    SaveTxt,
    SaveSrt,
}

struct ImportState {
    ui_lang: UiLanguage,
    language: LanguagePreference,
    installed_langs: Vec<(String, String)>,
    detected_lang: Option<String>,
    text: String,
    srt: String,
    busy: bool,
    suppress_signals: bool,
}

struct ImportWidgets {
    window: Window,
    drop_hint: Label,
    btn_choose: Button,
    lbl_lang: Label,
    lang_dropdown: gtk4::DropDown,
    btn_cancel: Button,
    progress_bar: ProgressBar,
    status_label: Label,
    result_header: Label,
    text_view: TextView,
    btn_copy: Button,
    btn_save_srt: Button,
    btn_save_txt: Button,
}

pub struct ImportWindow {
    widgets: Rc<ImportWidgets>,
    state: Rc<RefCell<ImportState>>,
    actions: Sender<ImportAction>,
}

impl ImportWindow {
    pub fn create(actions: Sender<ImportAction>) -> Result<Self, String> {
        let initial_lang = UiLanguage::Auto;
        let s = tr(initial_lang);

        let window = Window::builder()
            .title(s.import_title)
            .default_width(600)
            .default_height(480)
            .resizable(true)
            .build();

        let root = GtkBox::new(Orientation::Vertical, 12);
        root.set_margin_top(14);
        root.set_margin_bottom(14);
        root.set_margin_start(14);
        root.set_margin_end(14);

        // Top card: drop zone + language + cancel + progress + status
        let top_frame = Frame::new(None);
        let top_box = GtkBox::new(Orientation::Vertical, 10);
        top_box.set_margin_top(12);
        top_box.set_margin_bottom(12);
        top_box.set_margin_start(12);
        top_box.set_margin_end(12);

        let drop_row = GtkBox::new(Orientation::Horizontal, 10);
        let drop_hint = Label::new(Some(s.imp_drop_hint));
        drop_hint.set_xalign(0.0);
        drop_hint.set_hexpand(true);
        drop_hint.set_wrap(true);
        let btn_choose = Button::with_label(s.imp_choose_file);
        btn_choose.add_css_class("suggested-action");
        drop_row.append(&drop_hint);
        drop_row.append(&btn_choose);

        let ctrl_row = GtkBox::new(Orientation::Horizontal, 8);
        let lbl_lang = Label::new(Some(s.imp_lang));
        lbl_lang.set_valign(Align::Center);
        let default_langs = vec![
            ("en-ru-uk".to_string(), "en".to_string()),
            ("en-ru-uk".to_string(), "ru".to_string()),
            ("en-ru-uk".to_string(), "uk".to_string()),
        ];
        let lang_model = build_lang_string_list(&default_langs, initial_lang);
        let lang_dropdown = gtk4::DropDown::new(Some(lang_model), None::<gtk4::Expression>);
        lang_dropdown.set_hexpand(true);
        let btn_cancel = Button::with_label(s.imp_cancel);
        btn_cancel.set_sensitive(false);
        ctrl_row.append(&lbl_lang);
        ctrl_row.append(&lang_dropdown);
        ctrl_row.append(&btn_cancel);

        let progress_bar = ProgressBar::new();
        progress_bar.set_fraction(0.0);

        let status_label = Label::new(Some(s.imp_waiting));
        status_label.set_xalign(0.0);
        status_label.set_wrap(true);
        status_label.add_css_class("dim-label");

        top_box.append(&drop_row);
        top_box.append(&ctrl_row);
        top_box.append(&progress_bar);
        top_box.append(&status_label);
        top_frame.set_child(Some(&top_box));

        // Result card: header + read-only TextView + Copy/SRT/TXT buttons
        let res_frame = Frame::new(None);
        res_frame.set_vexpand(true);
        let res_box = GtkBox::new(Orientation::Vertical, 10);
        res_box.set_margin_top(12);
        res_box.set_margin_bottom(12);
        res_box.set_margin_start(12);
        res_box.set_margin_end(12);

        let result_header = Label::new(Some(s.imp_result_header));
        result_header.set_xalign(0.0);
        result_header.add_css_class("heading");

        let text_view = TextView::builder()
            .editable(false)
            .cursor_visible(true)
            .wrap_mode(WrapMode::WordChar)
            .left_margin(8)
            .right_margin(8)
            .top_margin(8)
            .bottom_margin(8)
            .build();
        let scrolled = ScrolledWindow::builder()
            .child(&text_view)
            .vexpand(true)
            .hexpand(true)
            .min_content_height(180)
            .build();

        let btn_row = GtkBox::new(Orientation::Horizontal, 8);
        btn_row.set_halign(Align::End);
        let btn_copy = Button::with_label(s.imp_copy);
        btn_copy.set_sensitive(false);
        let btn_save_srt = Button::with_label(s.imp_save_srt);
        btn_save_srt.set_sensitive(false);
        let btn_save_txt = Button::with_label(s.imp_save_txt);
        btn_save_txt.set_sensitive(false);
        btn_save_txt.add_css_class("suggested-action");
        btn_row.append(&btn_copy);
        btn_row.append(&btn_save_srt);
        btn_row.append(&btn_save_txt);

        res_box.append(&result_header);
        res_box.append(&scrolled);
        res_box.append(&btn_row);
        res_frame.set_child(Some(&res_box));

        root.append(&top_frame);
        root.append(&res_frame);
        window.set_child(Some(&root));

        let state = Rc::new(RefCell::new(ImportState {
            ui_lang: initial_lang,
            language: LanguagePreference::Auto,
            installed_langs: default_langs,
            detected_lang: None,
            text: String::new(),
            srt: String::new(),
            busy: false,
            suppress_signals: false,
        }));

        let widgets = Rc::new(ImportWidgets {
            window: window.clone(),
            drop_hint,
            btn_choose: btn_choose.clone(),
            lbl_lang,
            lang_dropdown: lang_dropdown.clone(),
            btn_cancel: btn_cancel.clone(),
            progress_bar,
            status_label,
            result_header,
            text_view,
            btn_copy: btn_copy.clone(),
            btn_save_srt: btn_save_srt.clone(),
            btn_save_txt: btn_save_txt.clone(),
        });

        // Hide instead of destroying on close request
        window.connect_close_request(|w| {
            w.set_visible(false);
            glib::Propagation::Stop
        });

        // Drag-and-drop audio files
        let drop_target = DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        {
            let tx = actions.clone();
            drop_target.connect_drop(move |_target, value, _x, _y| {
                if let Ok(list) = value.get::<gdk::FileList>()
                    && let Some(path) = list.files().into_iter().find_map(|f| f.path())
                {
                    let _ = tx.send(ImportAction::Drop(Ok(path)));
                    WakeHandle.post();
                    return true;
                }
                false
            });
        }
        window.add_controller(drop_target);

        // Choose file button
        {
            let tx = actions.clone();
            btn_choose.connect_clicked(move |_| {
                let _ = tx.send(ImportAction::Choose);
                WakeHandle.post();
            });
        }

        // Language dropdown selection
        {
            let st_rc = state.clone();
            lang_dropdown.connect_selected_notify(move |dd| {
                let mut st = st_rc.borrow_mut();
                if st.suppress_signals {
                    return;
                }
                let sel = dd.selected();
                st.language = if sel == 0 || sel == gtk4::INVALID_LIST_POSITION {
                    LanguagePreference::Auto
                } else {
                    match st.installed_langs.get((sel - 1) as usize) {
                        Some((_, code)) => LanguagePreference::Fixed(code.clone()),
                        None => LanguagePreference::Auto,
                    }
                };
            });
        }

        // Cancel button
        {
            let tx = actions.clone();
            btn_cancel.connect_clicked(move |_| {
                let _ = tx.send(ImportAction::Cancel);
                WakeHandle.post();
            });
        }

        // Copy button
        {
            let tx = actions.clone();
            btn_copy.connect_clicked(move |_| {
                let _ = tx.send(ImportAction::Copy);
                WakeHandle.post();
            });
        }

        // Save SRT button
        {
            let tx = actions.clone();
            btn_save_srt.connect_clicked(move |_| {
                let _ = tx.send(ImportAction::SaveSrt);
                WakeHandle.post();
            });
        }

        // Save TXT button
        {
            let tx = actions.clone();
            btn_save_txt.connect_clicked(move |_| {
                let _ = tx.send(ImportAction::SaveTxt);
                WakeHandle.post();
            });
        }

        Ok(Self {
            widgets,
            state,
            actions,
        })
    }

    pub fn set_installed_languages(&self, langs: Vec<(String, String)>) {
        let (ui_lang, current_pref) = {
            let mut st = self.state.borrow_mut();
            st.installed_langs = langs.clone();
            st.suppress_signals = true;
            (st.ui_lang, st.language.clone())
        };

        let model = build_lang_string_list(&langs, ui_lang);
        self.widgets.lang_dropdown.set_model(Some(&model));
        let idx = selected_lang_index(&langs, &current_pref);
        self.widgets.lang_dropdown.set_selected(idx);

        self.state.borrow_mut().suppress_signals = false;
    }

    pub fn set_ui_language(&mut self, lang: UiLanguage) {
        let (langs, current_pref, detected) = {
            let mut st = self.state.borrow_mut();
            st.ui_lang = lang;
            st.suppress_signals = true;
            (
                st.installed_langs.clone(),
                st.language.clone(),
                st.detected_lang.clone(),
            )
        };

        let s = tr(lang);
        self.widgets.window.set_title(Some(s.import_title));
        self.widgets.drop_hint.set_text(s.imp_drop_hint);
        self.widgets.btn_choose.set_label(s.imp_choose_file);
        self.widgets.lbl_lang.set_text(s.imp_lang);
        self.widgets.btn_cancel.set_label(s.imp_cancel);
        self.widgets.btn_copy.set_label(s.imp_copy);
        self.widgets.btn_save_srt.set_label(s.imp_save_srt);
        self.widgets.btn_save_txt.set_label(s.imp_save_txt);

        let header = match detected {
            Some(code) => format!("{} · {}", s.imp_result_header, lang_badge(&code)),
            None => s.imp_result_header.to_string(),
        };
        self.widgets.result_header.set_text(&header);

        let model = build_lang_string_list(&langs, lang);
        self.widgets.lang_dropdown.set_model(Some(&model));
        self.widgets
            .lang_dropdown
            .set_selected(selected_lang_index(&langs, &current_pref));

        self.state.borrow_mut().suppress_signals = false;
    }

    pub fn show(&self, language: LanguagePreference) {
        let (langs, busy) = {
            let mut st = self.state.borrow_mut();
            if !st.busy {
                st.language = language.clone();
            }
            st.suppress_signals = true;
            (st.installed_langs.clone(), st.busy)
        };
        if !busy {
            self.widgets
                .lang_dropdown
                .set_selected(selected_lang_index(&langs, &language));
        }
        self.state.borrow_mut().suppress_signals = false;
        self.widgets.window.present();
    }

    pub fn language(&self) -> LanguagePreference {
        self.state.borrow().language.clone()
    }

    pub fn set_busy(&mut self, busy: bool) {
        let (has_text, has_srt) = {
            let mut st = self.state.borrow_mut();
            st.busy = busy;
            (!st.text.is_empty(), !st.srt.is_empty())
        };
        self.widgets.btn_choose.set_sensitive(!busy);
        self.widgets.lang_dropdown.set_sensitive(!busy);
        self.widgets.btn_cancel.set_sensitive(busy);
        self.widgets.btn_copy.set_sensitive(has_text);
        self.widgets.btn_save_txt.set_sensitive(has_text);
        self.widgets.btn_save_srt.set_sensitive(has_srt);
    }

    pub fn report(&self, text: &str) {
        self.widgets.status_label.set_text(text);
    }

    pub fn progress(&self, percent: u32) {
        let frac = (percent.min(100) as f64) / 100.0;
        self.widgets.progress_bar.set_fraction(frac);
    }

    pub fn finish(&mut self, result: Result<Option<FileTranscriptionResult>, String>) {
        let (status, header, body, frac) = {
            let mut st = self.state.borrow_mut();
            let ui_lang = st.ui_lang;
            let s = tr(ui_lang);
            match result {
                Ok(Some(res)) if !res.text.trim().is_empty() => {
                    let badge = lang_badge(&res.language);
                    st.text = res.text.clone();
                    st.srt = res.srt;
                    st.detected_lang = Some(res.language);
                    (
                        fmt_imp_done(ui_lang, &badge),
                        format!("{} · {badge}", s.imp_result_header),
                        Some(res.text),
                        1.0,
                    )
                }
                Ok(Some(_)) => (
                    s.imp_no_speech.to_string(),
                    s.imp_result_header.to_string(),
                    None,
                    1.0,
                ),
                Ok(None) => (
                    s.imp_cancelled.to_string(),
                    s.imp_result_header.to_string(),
                    None,
                    0.0,
                ),
                Err(error) => (error, s.imp_result_header.to_string(), None, 0.0),
            }
        };
        self.widgets.progress_bar.set_fraction(frac);
        self.widgets.status_label.set_text(&status);
        self.widgets.result_header.set_text(&header);
        if let Some(text) = body {
            self.widgets.text_view.buffer().set_text(&text);
        }
        self.set_busy(false);
    }

    pub fn choose(&self) -> Result<Option<PathBuf>, String> {
        let ui_lang = self.state.borrow().ui_lang;
        let s = tr(ui_lang);

        let filter = FileFilter::new();
        filter.set_name(Some(s.imp_filter_audio));
        for pat in [
            "*.wav", "*.wave", "*.mp3", "*.m4a", "*.mp4", "*.aac", "*.adts", "*.opus", "*.ogg",
            "*.oga", "*.flac", "*.aif", "*.aiff", "*.aifc", "*.caf", "*.webm", "*.mkv",
        ] {
            filter.add_pattern(pat);
        }
        let all_filter = FileFilter::new();
        all_filter.set_name(Some(s.imp_filter_all));
        all_filter.add_pattern("*");

        let filters = gio::ListStore::new::<FileFilter>();
        filters.append(&filter);
        filters.append(&all_filter);

        let dialog = FileDialog::builder()
            .title(s.imp_choose_file)
            .filters(&filters)
            .build();

        let tx = self.actions.clone();
        dialog.open(Some(&self.widgets.window), None::<&gio::Cancellable>, move |res| {
            if let Ok(file) = res
                && let Some(path) = file.path()
            {
                let _ = tx.send(ImportAction::Drop(Ok(path)));
                WakeHandle.post();
            }
        });
        Ok(None)
    }

    pub fn copy(&self) -> Result<(), String> {
        let text = self.state.borrow().text.clone();
        if text.is_empty() {
            return Ok(());
        }
        crate::clipboard::paste::copy_text_to_clipboard(&text)
    }

    pub fn save_txt(&self) -> Result<bool, String> {
        let (text, ui_lang) = {
            let st = self.state.borrow();
            (st.text.clone(), st.ui_lang)
        };
        if text.is_empty() {
            return Ok(false);
        }
        let s = tr(ui_lang);
        self.open_save_dialog(
            text,
            "txt",
            s.imp_default_txt_name,
            s.imp_filter_txt,
            s.imp_save_txt,
            s.imp_saved_txt,
        );
        Ok(false)
    }

    pub fn save_srt(&self) -> Result<bool, String> {
        let (srt, ui_lang) = {
            let st = self.state.borrow();
            (st.srt.clone(), st.ui_lang)
        };
        if srt.is_empty() {
            return Ok(false);
        }
        let s = tr(ui_lang);
        self.open_save_dialog(
            srt,
            "srt",
            s.imp_default_srt_name,
            s.imp_filter_srt,
            s.imp_save_srt,
            s.imp_saved_srt,
        );
        Ok(false)
    }

    fn open_save_dialog(
        &self,
        contents: String,
        ext: &'static str,
        initial_name: &str,
        filter_name: &str,
        title: &str,
        saved_msg: &'static str,
    ) {
        let filter = FileFilter::new();
        filter.set_name(Some(filter_name));
        filter.add_pattern(&format!("*.{ext}"));
        let filters = gio::ListStore::new::<FileFilter>();
        filters.append(&filter);

        let dialog = FileDialog::builder()
            .title(title)
            .initial_name(initial_name)
            .filters(&filters)
            .build();

        let status = self.widgets.status_label.clone();
        dialog.save(Some(&self.widgets.window), None::<&gio::Cancellable>, move |res| {
            if let Ok(file) = res
                && let Some(path) = file.path()
            {
                match save_with_ext(&path, &contents, ext) {
                    Ok(()) => status.set_text(saved_msg),
                    Err(err) => status.set_text(&err),
                }
            }
        });
    }
}

impl Drop for ImportWindow {
    fn drop(&mut self) {
        self.widgets.window.destroy();
    }
}

fn build_lang_string_list(langs: &[(String, String)], ui_lang: UiLanguage) -> StringList {
    let mut items: Vec<String> = Vec::with_capacity(langs.len() + 1);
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

fn save_with_ext(path: &Path, text: &str, ext: &str) -> Result<(), String> {
    let mut final_path = path.to_path_buf();
    if final_path.extension().is_none() {
        final_path.set_extension(ext);
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&final_path)
        .map_err(|e| format!("{}: {e}", final_path.display()))?;
    file.write_all(text.as_bytes())
        .map_err(|e| format!("{}: {e}", final_path.display()))?;
    Ok(())
}
