use std::cell::RefCell;
use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crossbeam_channel::Sender;
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U;
use windows::Win32::Graphics::Direct2D::ID2D1HwndRenderTarget;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush,
    DEFAULT_CHARSET, DEFAULT_PITCH, DeleteObject, EndPaint, FF_DONTCARE, FW_NORMAL, HBRUSH, HDC,
    HFONT, InvalidateRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SetBkColor, SetTextColor,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CREATESTRUCTW, CW_USEDEFAULT, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyMenu, DestroyWindow, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, GWLP_USERDATA,
    GetCursorPos, GetWindowLongPtrW, HMENU, MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED,
    RegisterClassExW, SW_HIDE, SW_SHOW, SWP_NOMOVE, SWP_NOZORDER, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, TPM_LEFTALIGN, TPM_RETURNCMD,
    TPM_TOPALIGN, TrackPopupMenu, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_CREATE,
    WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DPICHANGED, WM_DROPFILES, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCDESTROY, WM_PAINT, WM_SETFONT,
    WM_SETTINGCHANGE, WM_SIZE, WNDCLASSEXW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN,
    WS_EX_CONTROLPARENT, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
    WS_VSCROLL,
};
use windows::core::{PCWSTR, PWSTR, w};

use super::canvas::{
    ButtonStyle, CanvasResources, IconKind, RectF, apply_dwm_window_theme, d2d_color,
    detect_windows_theme, draw_button, draw_card, draw_dropzone, draw_icon, draw_progress_bar,
    draw_selector, draw_text, request_mouse_leave, scaled_window_size,
};
use crate::asr::catalog::{lang_badge, lang_label_with_code};
use crate::asr::worker::FileTranscriptionResult;
use crate::i18n::{
    UiLanguage, fmt_imp_dialog_error, fmt_imp_done, fmt_imp_file_exists, fmt_imp_need_ext,
    fmt_imp_save_failed, tr,
};
use crate::storage::config::LanguagePreference;
use crate::ui::theme::{ImportLayoutMetrics, ThemePalette};

pub enum ImportAction {
    Choose,
    Drop(Result<PathBuf, String>),
    Cancel,
    Copy,
    SaveTxt,
    SaveSrt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ImportControlId {
    ChooseBtn,
    LangDropdown,
    CancelBtn,
    CopyBtn,
    SaveTxtBtn,
    SaveSrtBtn,
}

#[derive(Clone, Copy, Debug)]
struct ImportLayout {
    card_top: RectF,
    drop_zone: RectF,
    btn_choose: RectF,
    lang_dropdown: RectF,
    btn_cancel: RectF,
    progress_bar: RectF,
    status_label: RectF,
    card_result: RectF,
    edit_frame: RectF,
    edit_inner: RectF,
    btn_copy: RectF,
    btn_save_srt: RectF,
    btn_save_txt: RectF,
}

fn compute_import_layout() -> ImportLayout {
    let w = ImportLayoutMetrics::WIDTH;
    let pad = ImportLayoutMetrics::PAD_X;
    let cw = w - pad * 2.0;
    let inner_x = pad + 12.0;
    let inner_w = cw - 24.0;

    ImportLayout {
        card_top: RectF::xywh(pad, 14.0, cw, 154.0),
        drop_zone: RectF::xywh(inner_x, 26.0, inner_w, 60.0),
        btn_choose: RectF::xywh(inner_x + inner_w - 142.0, 40.0, 130.0, 32.0),
        lang_dropdown: RectF::xywh(inner_x + 48.0, 96.0, 260.0, 30.0),
        btn_cancel: RectF::xywh(inner_x + inner_w - 110.0, 96.0, 110.0, 30.0),
        progress_bar: RectF::xywh(inner_x, 134.0, inner_w, 4.0),
        status_label: RectF::xywh(inner_x, 142.0, inner_w, 18.0),

        card_result: RectF::xywh(pad, 180.0, cw, 262.0),
        edit_frame: RectF::xywh(inner_x, 210.0, inner_w, 176.0),
        edit_inner: RectF::xywh(inner_x + 8.0, 216.0, inner_w - 16.0, 164.0),
        btn_copy: RectF::xywh(inner_x + inner_w - 404.0, 398.0, 122.0, 32.0),
        btn_save_srt: RectF::xywh(inner_x + inner_w - 274.0, 398.0, 130.0, 32.0),
        btn_save_txt: RectF::xywh(inner_x + inner_w - 136.0, 398.0, 136.0, 32.0),
    }
}

fn hit_test_import(layout: &ImportLayout, x: f32, y: f32) -> Option<ImportControlId> {
    if layout.btn_choose.contains(x, y) {
        return Some(ImportControlId::ChooseBtn);
    }
    if layout.lang_dropdown.contains(x, y) {
        return Some(ImportControlId::LangDropdown);
    }
    if layout.btn_cancel.contains(x, y) {
        return Some(ImportControlId::CancelBtn);
    }
    if layout.btn_copy.contains(x, y) {
        return Some(ImportControlId::CopyBtn);
    }
    if layout.btn_save_srt.contains(x, y) {
        return Some(ImportControlId::SaveSrtBtn);
    }
    if layout.btn_save_txt.contains(x, y) {
        return Some(ImportControlId::SaveTxtBtn);
    }
    None
}

const IMPORT_FOCUS_ORDER: [ImportControlId; 6] = [
    ImportControlId::ChooseBtn,
    ImportControlId::LangDropdown,
    ImportControlId::CancelBtn,
    ImportControlId::CopyBtn,
    ImportControlId::SaveSrtBtn,
    ImportControlId::SaveTxtBtn,
];

struct ImportState {
    hwnd: HWND,
    dpi: u32,
    palette: ThemePalette,
    res: CanvasResources,
    rt: Option<ID2D1HwndRenderTarget>,
    layout: ImportLayout,
    edit: HWND,
    edit_font: HFONT,
    edit_brush: HBRUSH,
    actions: Sender<ImportAction>,

    ui_lang: UiLanguage,
    language: LanguagePreference,
    installed_langs: Vec<(String, String)>,
    detected_lang: Option<String>,
    status_text: String,
    progress_pct: u8,
    text: String,
    srt: String,
    busy: bool,
    hovered: Option<ImportControlId>,
    pressed: Option<ImportControlId>,
    focused: Option<ImportControlId>,
    tracking_mouse: bool,
}

impl ImportState {
    fn invalidate(&self) {
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }

    fn recreate_edit_brush(&mut self) -> HWND {
        unsafe {
            if !self.edit_brush.0.is_null() {
                let _ = DeleteObject(self.edit_brush.into());
            }
            self.edit_brush = CreateSolidBrush(windows::Win32::Foundation::COLORREF(
                self.palette.subtle_bg.to_colorref(),
            ));
        }
        self.edit
    }
}

fn position_edit(state: &Rc<RefCell<ImportState>>) {
    let Ok(st) = state.try_borrow() else {
        return;
    };
    if st.edit.0.is_null() {
        return;
    }
    let edit = st.edit;
    let scale = st.dpi.max(96) as f32 / 96.0;
    let r = st.layout.edit_inner;
    drop(st);
    unsafe {
        let _ = SetWindowPos(
            edit,
            None,
            (r.left * scale).round() as i32,
            (r.top * scale).round() as i32,
            (r.width() * scale).round() as i32,
            (r.height() * scale).round() as i32,
            SWP_NOZORDER,
        );
    }
}

fn refresh_theme(state: &Rc<RefCell<ImportState>>) {
    let (hwnd, edit) = {
        let Ok(mut st) = state.try_borrow_mut() else {
            return;
        };
        st.palette = ThemePalette::for_mode(detect_windows_theme());
        let edit = st.recreate_edit_brush();
        (st.hwnd, edit)
    };
    if !hwnd.0.is_null() {
        let palette = state.try_borrow().map(|st| st.palette).ok();
        if let Some(p) = palette {
            apply_dwm_window_theme(hwnd, &p);
        }
        unsafe {
            if !edit.0.is_null() {
                let _ = InvalidateRect(Some(edit), None, true);
            }
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

pub struct ImportWindow {
    hwnd: HWND,
    state: Rc<RefCell<ImportState>>,
}

impl ImportWindow {
    pub fn create(actions: Sender<ImportAction>) -> Result<Self, String> {
        unsafe {
            let instance = GetModuleHandleW(None)
                .map_err(|error| error.to_string())?
                .into();
            let class = w!("SlovotokFileImport");
            let icon = crate::ui::icon::app_icon(instance);
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                hIcon: icon,
                hIconSm: icon,
                lpszClassName: class,
                ..Default::default()
            };
            RegisterClassExW(&wc);

            let res = CanvasResources::new()?;
            let palette = ThemePalette::for_mode(detect_windows_theme());
            let state = Rc::new(RefCell::new(ImportState {
                hwnd: HWND::default(),
                dpi: 96,
                palette,
                res,
                rt: None,
                layout: compute_import_layout(),
                edit: HWND::default(),
                edit_font: HFONT::default(),
                edit_brush: HBRUSH::default(),
                actions,
                ui_lang: UiLanguage::Auto,
                language: LanguagePreference::Auto,
                installed_langs: vec![
                    ("en-ru-uk".into(), "en".into()),
                    ("en-ru-uk".into(), "ru".into()),
                    ("en-ru-uk".into(), "uk".into()),
                ],
                detected_lang: None,
                status_text: tr(UiLanguage::Auto).imp_waiting.to_string(),
                progress_pct: 0,
                text: String::new(),
                srt: String::new(),
                busy: false,
                hovered: None,
                pressed: None,
                focused: None,
                tracking_mouse: false,
            }));

            let title = wide(tr(UiLanguage::Auto).import_title);
            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
            let ex_style = WS_EX_CONTROLPARENT;
            let raw_ptr = Rc::into_raw(state.clone());
            let hwnd = CreateWindowExW(
                ex_style,
                class,
                PCWSTR(title.as_ptr()),
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                610,
                495,
                None,
                None,
                Some(instance),
                Some(raw_ptr as *const _),
            )
            .map_err(|error| {
                let _ = Rc::from_raw(raw_ptr);
                format!("Не удалось открыть окно распознавания файла: {error}")
            })?;

            Ok(Self { hwnd, state })
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn set_ui_language(&self, lang: UiLanguage) {
        let title_w = wide(tr(lang).import_title);
        {
            let mut st = self.state.borrow_mut();
            let old_waiting = tr(st.ui_lang).imp_waiting;
            st.ui_lang = lang;
            if st.status_text == old_waiting {
                st.status_text = tr(lang).imp_waiting.to_string();
            }
        }
        unsafe {
            let _ = SetWindowTextW(self.hwnd, PCWSTR(title_w.as_ptr()));
        }
        self.state.borrow().invalidate();
    }

    pub fn set_installed_languages(&self, langs: Vec<(String, String)>) {
        let mut st = self.state.borrow_mut();
        st.installed_langs = langs;
        st.invalidate();
    }

    pub fn show(&self, language: LanguagePreference) {
        {
            let mut st = self.state.borrow_mut();
            if !st.busy {
                st.language = language;
            }
        }
        refresh_theme(&self.state);
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    pub fn language(&self) -> LanguagePreference {
        self.state.borrow().language.clone()
    }

    pub fn set_busy(&mut self, busy: bool) {
        let mut st = self.state.borrow_mut();
        st.busy = busy;
        st.invalidate();
    }

    pub fn report(&self, text: &str) {
        let mut st = self.state.borrow_mut();
        st.status_text = text.to_string();
        st.invalidate();
    }

    pub fn progress(&self, percent: u32) {
        let mut st = self.state.borrow_mut();
        st.progress_pct = percent.min(100) as u8;
        st.invalidate();
    }

    pub fn finish(&mut self, result: Result<Option<FileTranscriptionResult>, String>) {
        let text_to_set = {
            let mut st = self.state.borrow_mut();
            let ui_lang = st.ui_lang;
            let s = tr(ui_lang);
            match result {
                Ok(Some(res)) if !res.text.trim().is_empty() => {
                    st.text = res.text;
                    st.srt = res.srt;
                    st.detected_lang = Some(res.language.clone());
                    st.progress_pct = 100;
                    st.status_text = fmt_imp_done(ui_lang, &lang_badge(&res.language));
                    Some(st.text.replace('\n', "\r\n"))
                }
                Ok(Some(_)) => {
                    st.progress_pct = 100;
                    st.status_text = s.imp_no_speech.to_string();
                    None
                }
                Ok(None) => {
                    st.progress_pct = 0;
                    st.status_text = s.imp_cancelled.to_string();
                    None
                }
                Err(error) => {
                    st.progress_pct = 0;
                    st.status_text = error;
                    None
                }
            }
        };
        if let Some(lines) = text_to_set {
            let edit = self.state.borrow().edit;
            let wide_lines = wide(&lines);
            let _ = unsafe { SetWindowTextW(edit, PCWSTR(wide_lines.as_ptr())) };
        }
        self.set_busy(false);
    }

    pub fn choose(&self) -> Result<Option<PathBuf>, String> {
        let ui_lang = self.state.borrow().ui_lang;
        file_dialog(self.hwnd, SaveKind::Open, ui_lang)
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
        let Some(path) = file_dialog(self.hwnd, SaveKind::Txt, ui_lang)? else {
            return Ok(false);
        };
        save_with_ext(&path, &text, "txt", ui_lang)?;
        Ok(true)
    }

    pub fn save_srt(&self) -> Result<bool, String> {
        let (srt, ui_lang) = {
            let st = self.state.borrow();
            (st.srt.clone(), st.ui_lang)
        };
        if srt.is_empty() {
            return Ok(false);
        }
        let Some(path) = file_dialog(self.hwnd, SaveKind::Srt, ui_lang)? else {
            return Ok(false);
        };
        save_with_ext(&path, &srt, "srt", ui_lang)?;
        Ok(true)
    }
}

impl Drop for ImportWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[derive(Clone, Copy)]
enum SaveKind {
    Open,
    Txt,
    Srt,
}

fn create_edit_font(dpi: u32) -> HFONT {
    let height = -((9.5 * dpi.max(96) as f32) / 72.0).round() as i32;
    let face = wide("Segoe UI");
    unsafe {
        CreateFontW(
            height.min(-12),
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            PCWSTR(face.as_ptr()),
        )
    }
}

fn show_lang_popup(state: &Rc<RefCell<ImportState>>) {
    let (hwnd, ui_lang, current_lang, langs) = {
        let Ok(st) = state.try_borrow() else {
            return;
        };
        if st.busy {
            return;
        }
        (
            st.hwnd,
            st.ui_lang,
            st.language.clone(),
            st.installed_langs.clone(),
        )
    };
    let chosen = unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let auto_label = format!("{} (tinylid)", tr(ui_lang).lang_auto_word);
        let auto_w = wide(&auto_label);
        let _ = AppendMenuW(
            menu,
            MF_STRING
                | if current_lang.is_auto() {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                },
            1,
            PCWSTR(auto_w.as_ptr()),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        for (idx, (_, code)) in langs.iter().enumerate() {
            let checked = current_lang
                .fixed_lang()
                .is_some_and(|f| f.eq_ignore_ascii_case(code));
            let label = wide(&lang_label_with_code(code));
            let _ = AppendMenuW(
                menu,
                MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED },
                100 + idx,
                PCWSTR(label.as_ptr()),
            );
        }
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            Some(0),
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        cmd.0 as usize
    };
    if chosen == 1 {
        if let Ok(mut st) = state.try_borrow_mut() {
            st.language = LanguagePreference::Auto;
            st.invalidate();
        }
    } else if chosen >= 100
        && chosen - 100 < langs.len()
        && let Ok(mut st) = state.try_borrow_mut()
    {
        let code = langs[chosen - 100].1.clone();
        st.language = LanguagePreference::Fixed(code);
        st.invalidate();
    }
}

fn paint_import(st: &mut ImportState) {
    if st.rt.is_none() {
        let Ok(rt) = st.res.create_hwnd_target(st.hwnd, st.dpi as f32) else {
            return;
        };
        st.rt = Some(rt);
    }
    let Some(rt) = st.rt.as_ref() else {
        return;
    };

    let p = st.palette;
    let l = st.layout;
    let res = &st.res;
    let s = tr(st.ui_lang);

    unsafe {
        rt.BeginDraw();
        rt.Clear(Some(&d2d_color(p.window_bg)));

        draw_card(rt, l.card_top, ImportLayoutMetrics::CARD_RADIUS, &p);
        draw_dropzone(rt, res, l.drop_zone, false, &p);

        draw_icon(
            rt,
            res,
            IconKind::AudioFile,
            l.drop_zone.left + 26.0,
            (l.drop_zone.top + l.drop_zone.bottom) * 0.5,
            20.0,
            p.accent,
        );
        draw_text(
            rt,
            s.imp_drop_hint,
            &res.fmt_body_medium,
            RectF::xywh(l.drop_zone.left + 48.0, l.drop_zone.top + 10.0, 324.0, 20.0),
            p.text_primary,
        );
        draw_text(
            rt,
            "WAV, MP3, M4A, OGG, FLAC, OPUS, WEBM (tinylid + tinypar)",
            &res.fmt_caption,
            RectF::xywh(l.drop_zone.left + 48.0, l.drop_zone.top + 31.0, 336.0, 18.0),
            p.text_secondary,
        );
        draw_button(
            rt,
            res,
            l.btn_choose,
            s.imp_choose_file,
            ButtonStyle::Primary,
            st.hovered == Some(ImportControlId::ChooseBtn),
            st.focused == Some(ImportControlId::ChooseBtn),
            st.busy,
            None,
            &p,
        );

        draw_text(
            rt,
            s.imp_lang,
            &res.fmt_body,
            RectF::xywh(
                l.card_top.left + 12.0,
                l.lang_dropdown.top,
                44.0,
                l.lang_dropdown.height(),
            ),
            p.text_secondary,
        );
        let lang_label = match &st.language {
            LanguagePreference::Auto => format!("{} (tinylid)", s.lang_auto_word),
            LanguagePreference::Fixed(code) => lang_label_with_code(code),
        };
        draw_selector(
            rt,
            res,
            l.lang_dropdown,
            &lang_label,
            st.hovered == Some(ImportControlId::LangDropdown),
            st.focused == Some(ImportControlId::LangDropdown),
            &p,
        );
        draw_button(
            rt,
            res,
            l.btn_cancel,
            s.imp_cancel,
            ButtonStyle::Secondary,
            st.hovered == Some(ImportControlId::CancelBtn),
            st.focused == Some(ImportControlId::CancelBtn),
            !st.busy,
            None,
            &p,
        );

        draw_progress_bar(rt, l.progress_bar, st.progress_pct, &p);
        draw_text(
            rt,
            &st.status_text,
            &res.fmt_caption,
            l.status_label,
            p.text_secondary,
        );

        draw_card(rt, l.card_result, ImportLayoutMetrics::CARD_RADIUS, &p);
        let header = match &st.detected_lang {
            Some(code) => format!("{} · {}", s.imp_result_header, lang_badge(code)),
            None => s.imp_result_header.to_string(),
        };
        draw_text(
            rt,
            &header,
            &res.fmt_section,
            RectF::xywh(
                l.card_result.left + 12.0,
                l.card_result.top + 10.0,
                320.0,
                16.0,
            ),
            p.text_secondary,
        );

        if let (Some(fill), Some(stroke)) = (
            super::canvas::brush(rt, p.subtle_bg),
            super::canvas::brush(rt, p.border),
        ) {
            let rr = l.edit_frame.rounded(8.0);
            rt.FillRoundedRectangle(&rr, &fill);
            rt.DrawRoundedRectangle(&rr, &stroke, 1.0, None);
        }

        let has_text = !st.text.is_empty();
        let has_srt = !st.srt.is_empty();
        draw_button(
            rt,
            res,
            l.btn_copy,
            s.imp_copy,
            ButtonStyle::Secondary,
            st.hovered == Some(ImportControlId::CopyBtn),
            st.focused == Some(ImportControlId::CopyBtn),
            !has_text,
            Some(IconKind::Copy),
            &p,
        );
        draw_button(
            rt,
            res,
            l.btn_save_srt,
            s.imp_save_srt,
            ButtonStyle::Secondary,
            st.hovered == Some(ImportControlId::SaveSrtBtn),
            st.focused == Some(ImportControlId::SaveSrtBtn),
            !has_srt,
            Some(IconKind::Save),
            &p,
        );
        draw_button(
            rt,
            res,
            l.btn_save_txt,
            s.imp_save_txt,
            ButtonStyle::Primary,
            st.hovered == Some(ImportControlId::SaveTxtBtn),
            st.focused == Some(ImportControlId::SaveTxtBtn),
            !has_text,
            Some(IconKind::Save),
            &p,
        );

        let hr = rt.EndDraw(None, None);
        if hr == Err(D2DERR_RECREATE_TARGET.into()) {
            st.rt = None;
        }
    }
}

fn activate_import_control(state: &Rc<RefCell<ImportState>>, id: ImportControlId) {
    if id == ImportControlId::LangDropdown {
        show_lang_popup(state);
        return;
    }
    let Ok(st) = state.try_borrow() else {
        return;
    };
    match id {
        ImportControlId::ChooseBtn if !st.busy => {
            let _ = st.actions.send(ImportAction::Choose);
        }
        ImportControlId::CancelBtn if st.busy => {
            let _ = st.actions.send(ImportAction::Cancel);
        }
        ImportControlId::CopyBtn if !st.text.is_empty() => {
            let _ = st.actions.send(ImportAction::Copy);
        }
        ImportControlId::SaveSrtBtn if !st.srt.is_empty() => {
            let _ = st.actions.send(ImportAction::SaveSrt);
        }
        ImportControlId::SaveTxtBtn if !st.text.is_empty() => {
            let _ = st.actions.send(ImportAction::SaveTxt);
        }
        _ => {}
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_filter(pairs: &[(&str, &str)]) -> Vec<u16> {
    let mut out = Vec::new();
    for (label, pattern) in pairs {
        out.extend(label.encode_utf16());
        out.push(0);
        out.extend(pattern.encode_utf16());
        out.push(0);
    }
    out.push(0);
    out
}

fn file_dialog(hwnd: HWND, kind: SaveKind, ui_lang: UiLanguage) -> Result<Option<PathBuf>, String> {
    let mut buffer = vec![0u16; 32768];
    let s = tr(ui_lang);
    let (filter_buf, default_ext, save) = match kind {
        SaveKind::Open => (
            wide_filter(&[
                (
                    s.imp_filter_audio,
                    "*.wav;*.wave;*.mp3;*.m4a;*.mp4;*.aac;*.adts;*.opus;*.ogg;*.oga;*.flac;*.aif;*.aiff;*.aifc;*.caf;*.webm;*.mkv",
                ),
                (s.imp_filter_all, "*.*"),
            ]),
            PCWSTR::null(),
            false,
        ),
        SaveKind::Txt => {
            let initial = wide(s.imp_default_txt_name);
            buffer[..initial.len()].copy_from_slice(&initial);
            (wide_filter(&[(s.imp_filter_txt, "*.txt")]), w!("txt"), true)
        }
        SaveKind::Srt => {
            let initial = wide(s.imp_default_srt_name);
            buffer[..initial.len()].copy_from_slice(&initial);
            (wide_filter(&[(s.imp_filter_srt, "*.srt")]), w!("srt"), true)
        }
    };
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: PCWSTR(filter_buf.as_ptr()),
        lpstrFile: PWSTR(buffer.as_mut_ptr()),
        nMaxFile: buffer.len() as u32,
        lpstrDefExt: default_ext,
        Flags: OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if save {
                Default::default()
            } else {
                OFN_FILEMUSTEXIST | OFN_HIDEREADONLY
            },
        ..Default::default()
    };
    let selected = unsafe {
        if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    };
    if selected.as_bool() {
        let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        return Ok(Some(PathBuf::from(OsString::from_wide(&buffer[..len]))));
    }
    let error = unsafe { CommDlgExtendedError() };
    if error.0 == 0 {
        Ok(None)
    } else {
        Err(fmt_imp_dialog_error(ui_lang, error.0))
    }
}

fn save_with_ext(path: &Path, text: &str, ext: &str, ui_lang: UiLanguage) -> Result<(), String> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
    {
        return Err(fmt_imp_need_ext(ui_lang, ext));
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                fmt_imp_file_exists(ui_lang, ext)
            } else {
                fmt_imp_save_failed(ui_lang, ext, &error.to_string())
            }
        })?;
    file.write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|error| fmt_imp_save_failed(ui_lang, ext, &error.to_string()))
}

pub(super) fn dropped_file_for(wparam: WPARAM, ui_lang: UiLanguage) -> Result<PathBuf, String> {
    let drop = HDROP(wparam.0 as *mut _);
    unsafe {
        let count = DragQueryFileW(drop, u32::MAX, None);
        let path = if count == 1 {
            let length = DragQueryFileW(drop, 0, None);
            let mut data = vec![0; length as usize + 1];
            let read = DragQueryFileW(drop, 0, Some(&mut data));
            (read > 0).then(|| PathBuf::from(OsString::from_wide(&data[..read as usize])))
        } else {
            None
        };
        DragFinish(drop);
        path.ok_or_else(|| tr(ui_lang).imp_drop_single_error.into())
    }
}

#[cfg(test)]
pub(super) fn dropped_file(wparam: WPARAM) -> Result<PathBuf, String> {
    dropped_file_for(wparam, UiLanguage::Auto)
}

fn dip_coords(lparam: LPARAM, dpi: u32) -> (f32, f32) {
    let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
    let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let scale = dpi.max(96) as f32 / 96.0;
    (x_px / scale, y_px / scale)
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match message {
            WM_CREATE => {
                let cs = &*(lparam.0 as *const CREATESTRUCTW);
                let state_ptr = cs.lpCreateParams as *const RefCell<ImportState>;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

                let dpi = GetDpiForWindow(hwnd).max(96);
                let edit_font = create_edit_font(dpi);
                let edit = CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("EDIT"),
                    w!(""),
                    WINDOW_STYLE(
                        WS_CHILD.0
                            | WS_VISIBLE.0
                            | WS_VSCROLL.0
                            | WS_TABSTOP.0
                            | ES_MULTILINE as u32
                            | ES_READONLY as u32
                            | ES_AUTOVSCROLL as u32,
                    ),
                    0,
                    0,
                    100,
                    100,
                    Some(hwnd),
                    Some(HMENU(12 as *mut _)),
                    Some(cs.hInstance),
                    None,
                )
                .unwrap_or_default();
                if !edit.0.is_null() {
                    let _ = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                        edit,
                        WM_SETFONT,
                        Some(WPARAM(edit_font.0 as usize)),
                        Some(LPARAM(1)),
                    );
                }

                let state_rc = Rc::from_raw(state_ptr);
                let state_clone = state_rc.clone();
                let _ = Rc::into_raw(state_rc);
                let palette = {
                    let mut st = state_clone.borrow_mut();
                    st.hwnd = hwnd;
                    st.dpi = dpi;
                    st.edit = edit;
                    st.edit_font = edit_font;
                    let _ = st.recreate_edit_brush();
                    st.palette
                };
                position_edit(&state_clone);
                apply_dwm_window_theme(hwnd, &palette);
                DragAcceptFiles(hwnd, true);

                let style =
                    WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
                let (win_w, win_h) = scaled_window_size(
                    ImportLayoutMetrics::WIDTH,
                    ImportLayoutMetrics::HEIGHT,
                    style,
                    WS_EX_CONTROLPARENT,
                    dpi,
                );
                let _ = SetWindowPos(hwnd, None, 0, 0, win_w, win_h, SWP_NOMOVE | SWP_NOZORDER);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(hwnd, &mut ps);
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<ImportState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(mut st) = rc.try_borrow_mut()
                {
                    paint_import(&mut st);
                }
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<ImportState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(st) = rc.try_borrow()
                {
                    let hdc = HDC(wparam.0 as *mut _);
                    let _ = SetBkColor(
                        hdc,
                        windows::Win32::Foundation::COLORREF(st.palette.subtle_bg.to_colorref()),
                    );
                    let _ = SetTextColor(
                        hdc,
                        windows::Win32::Foundation::COLORREF(
                            st.palette.text_primary.to_colorref(),
                        ),
                    );
                    return LRESULT(st.edit_brush.0 as isize);
                }
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
            WM_SIZE => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<ImportState>;
                if !ptr.is_null() {
                    let rc = Rc::from_raw(ptr);
                    let clone = rc.clone();
                    let _ = Rc::into_raw(rc);
                    if let Ok(st) = clone.try_borrow() {
                        let w = (lparam.0 & 0xFFFF) as u32;
                        let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
                        if let Some(rt) = st.rt.as_ref()
                            && w > 0
                            && h > 0
                        {
                            let _ = rt.Resize(&D2D_SIZE_U {
                                width: w,
                                height: h,
                            });
                        }
                        st.invalidate();
                    }
                    position_edit(&clone);
                }
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<ImportState>;
                if !ptr.is_null() {
                    let rc = Rc::from_raw(ptr);
                    let clone = rc.clone();
                    let _ = Rc::into_raw(rc);
                    if let Ok(mut st) = clone.try_borrow_mut() {
                        let new_dpi = (wparam.0 & 0xFFFF) as u32;
                        st.dpi = new_dpi.max(96);
                        if let Some(rt) = st.rt.as_ref() {
                            rt.SetDpi(st.dpi as f32, st.dpi as f32);
                        }
                        st.invalidate();
                    }
                    position_edit(&clone);
                }
                LRESULT(0)
            }
            WM_SETTINGCHANGE => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<ImportState>;
                if !ptr.is_null() {
                    let rc = Rc::from_raw(ptr);
                    let clone = rc.clone();
                    let _ = Rc::into_raw(rc);
                    refresh_theme(&clone);
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<ImportState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(mut st) = rc.try_borrow_mut()
                {
                    if !st.tracking_mouse {
                        request_mouse_leave(hwnd);
                        st.tracking_mouse = true;
                    }
                    let (x, y) = dip_coords(lparam, st.dpi);
                    let next = hit_test_import(&st.layout, x, y);
                    if next != st.hovered {
                        st.hovered = next;
                        st.invalidate();
                    }
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<ImportState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(mut st) = rc.try_borrow_mut()
                {
                    st.tracking_mouse = false;
                    if st.hovered.is_some() || st.pressed.is_some() {
                        st.hovered = None;
                        st.pressed = None;
                        st.invalidate();
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<ImportState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(mut st) = rc.try_borrow_mut()
                {
                    let (x, y) = dip_coords(lparam, st.dpi);
                    st.pressed = hit_test_import(&st.layout, x, y);
                    st.focused = st.pressed;
                    st.invalidate();
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<ImportState>;
                if !ptr.is_null() {
                    let rc = Rc::from_raw(ptr);
                    let clone = rc.clone();
                    let _ = Rc::into_raw(rc);
                    let activated = if let Ok(mut st) = clone.try_borrow_mut() {
                        let (x, y) = dip_coords(lparam, st.dpi);
                        let released = hit_test_import(&st.layout, x, y);
                        let pressed = st.pressed.take();
                        st.invalidate();
                        match (pressed, released) {
                            (Some(p_id), Some(r_id)) if p_id == r_id => Some(r_id),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    if let Some(id) = activated {
                        activate_import_control(&clone, id);
                    }
                }
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<ImportState>;
                if !ptr.is_null() {
                    let rc = Rc::from_raw(ptr);
                    let clone = rc.clone();
                    let _ = Rc::into_raw(rc);
                    let vk = wparam.0 as u16;
                    if vk == VK_TAB.0 {
                        if let Ok(mut st) = clone.try_borrow_mut() {
                            let shift = (GetKeyState(VK_SHIFT.0 as i32) & (0x8000u16 as i16)) != 0;
                            let cur = st.focused.and_then(|f| {
                                IMPORT_FOCUS_ORDER.iter().position(|x| {
                                    std::mem::discriminant(x) == std::mem::discriminant(&f)
                                })
                            });
                            let next_idx = match (cur, shift) {
                                (None, false) => 0,
                                (None, true) => IMPORT_FOCUS_ORDER.len() - 1,
                                (Some(i), false) => (i + 1) % IMPORT_FOCUS_ORDER.len(),
                                (Some(0), true) => IMPORT_FOCUS_ORDER.len() - 1,
                                (Some(i), true) => i - 1,
                            };
                            st.focused = Some(IMPORT_FOCUS_ORDER[next_idx]);
                            st.invalidate();
                        }
                        return LRESULT(0);
                    } else if vk == VK_SPACE.0 || vk == VK_RETURN.0 {
                        let focused = clone.try_borrow().ok().and_then(|st| st.focused);
                        if let Some(fid) = focused {
                            activate_import_control(&clone, fid);
                            return LRESULT(0);
                        }
                    }
                }
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
            WM_CLOSE => {
                let _ = ShowWindow(hwnd, SW_HIDE);
                LRESULT(0)
            }
            WM_DROPFILES => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<ImportState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(st) = rc.try_borrow()
                {
                    let _ = st
                        .actions
                        .send(ImportAction::Drop(dropped_file_for(wparam, st.ui_lang)));
                }
                LRESULT(0)
            }
            WM_NCDESTROY => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<ImportState>;
                if !ptr.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    let rc = Rc::from_raw(ptr);
                    let st = rc.borrow();
                    if !st.edit_font.0.is_null() {
                        let _ = DeleteObject(st.edit_font.into());
                    }
                    if !st.edit_brush.0.is_null() {
                        let _ = DeleteObject(st.edit_brush.into());
                    }
                    drop(st);
                    drop(rc);
                }
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    use windows::Win32::UI::Shell::DROPFILES;
    use windows::Win32::UI::WindowsAndMessaging::SendMessageW;

    fn shell_drop(paths: &[&str]) -> WPARAM {
        let list: Vec<u16> = paths
            .iter()
            .flat_map(|path| wide(path))
            .chain([0])
            .collect();
        let offset = std::mem::size_of::<DROPFILES>();
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE, offset + list.len() * 2).unwrap();
            let ptr = GlobalLock(handle).cast::<u8>();
            assert!(!ptr.is_null());
            ptr.cast::<DROPFILES>().write(DROPFILES {
                pFiles: offset as u32,
                fWide: true.into(),
                ..Default::default()
            });
            ptr.add(offset)
                .cast::<u16>()
                .copy_from_nonoverlapping(list.as_ptr(), list.len());
            let _ = GlobalUnlock(handle);
            WPARAM(handle.0 as usize)
        }
    }

    #[test]
    fn import_layout_fits_bounds_and_hit_tests_cleanly() {
        let l = compute_import_layout();
        assert!(l.card_top.bottom < l.card_result.top);
        assert!(l.card_result.bottom < ImportLayoutMetrics::HEIGHT);
        assert!(l.btn_save_txt.bottom <= ImportLayoutMetrics::HEIGHT - 12.0);
        assert_eq!(
            hit_test_import(
                &l,
                (l.btn_choose.left + l.btn_choose.right) * 0.5,
                (l.btn_choose.top + l.btn_choose.bottom) * 0.5
            ),
            Some(ImportControlId::ChooseBtn)
        );
        assert_eq!(
            hit_test_import(
                &l,
                (l.lang_dropdown.left + l.lang_dropdown.right) * 0.5,
                (l.lang_dropdown.top + l.lang_dropdown.bottom) * 0.5
            ),
            Some(ImportControlId::LangDropdown)
        );
        assert_eq!(hit_test_import(&l, 1.0, 1.0), None);
    }

    #[test]
    fn drop_extracts_unicode_path_and_rejects_multiple_files() {
        let file = r"C:\Записи\Моя речь.wav";
        assert_eq!(
            dropped_file(shell_drop(&[file])).unwrap(),
            PathBuf::from(file)
        );
        assert!(dropped_file(shell_drop(&[file, file])).is_err());
    }

    #[test]
    fn import_window_routes_a_windows_file_drop_to_the_import_queue() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let window = ImportWindow::create(tx).unwrap();
        let file = r"C:\Записи\Моя речь.opus";
        unsafe {
            SendMessageW(window.hwnd(), WM_DROPFILES, Some(shell_drop(&[file])), None);
        }
        assert!(
            matches!(rx.try_recv().unwrap(), ImportAction::Drop(Ok(path)) if path == Path::new(file))
        );
    }

    #[test]
    fn save_txt_and_srt_preserve_existing_files() {
        let txt = std::env::temp_dir().join(format!("slovotok-utf8-{}.txt", std::process::id()));
        let srt = std::env::temp_dir().join(format!("slovotok-utf8-{}.srt", std::process::id()));
        save_with_ext(&txt, "Привет, мир!", "txt", UiLanguage::Ru).unwrap();
        assert!(save_with_ext(&txt, "replacement", "txt", UiLanguage::Ru).is_err());
        assert_eq!(std::fs::read_to_string(&txt).unwrap(), "Привет, мир!");
        save_with_ext(
            &srt,
            "1\n00:00:00,000 --> 00:00:01,000\nПривет\n",
            "srt",
            UiLanguage::Ru,
        )
        .unwrap();
        let _ = std::fs::remove_file(txt);
        let _ = std::fs::remove_file(srt);
    }
}
