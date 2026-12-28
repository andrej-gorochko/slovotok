use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Mutex;

use crossbeam_channel::{Sender, unbounded};
use windows::Win32::Foundation::{
    COLORREF, D2DERR_RECREATE_TARGET, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U;
use windows::Win32::Graphics::Direct2D::ID2D1HwndRenderTarget;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, ClientToScreen, CreateFontW,
    CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH, DeleteObject, EndPaint, FF_DONTCARE,
    FW_NORMAL, HBRUSH, HDC, HFONT, InvalidateRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SetBkColor,
    SetTextColor,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::DragAcceptFiles;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CREATESTRUCTW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, EN_CHANGE, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_WANTRETURN,
    GWLP_USERDATA, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, HMENU, KillTimer,
    MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, RegisterClassExW, SW_HIDE, SW_SHOW,
    SWP_NOMOVE, SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW,
    SetWindowPos, SetWindowTextW, ShowWindow, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_TOPALIGN,
    TrackPopupMenu, WA_INACTIVE, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ACTIVATE, WM_CLOSE, WM_COMMAND,
    WM_CREATE, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DPICHANGED, WM_DROPFILES, WM_ERASEBKGND,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCDESTROY, WM_PAINT, WM_SETFONT,
    WM_SETTINGCHANGE, WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN,
    WS_EX_CONTROLPARENT, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VSCROLL,
};
use windows::core::{PCWSTR, w};

use super::canvas::{
    ButtonStyle, CanvasResources, IconKind, RectF, apply_dwm_window_theme, brush, d2d_color,
    detect_windows_theme, draw_button, draw_card, draw_icon, draw_keycaps, draw_progress_bar,
    draw_segmented, draw_selector, draw_switch, draw_text, draw_vu_meter, request_mouse_leave,
    scaled_window_size, segmented_rects, wide_null,
};
use crate::asr::catalog::{
    ModelPackSpec, all_packs, lang_badge, lang_label_with_code, pack_display_name,
};
use crate::audio::capture::{AudioInputDeviceInfo, list_input_devices};
use crate::hotkey::binding::{HotkeyBinding, ModifierKey, TriggerMode, VK_ESCAPE, is_modifier_vk};
use crate::hotkey::win32_hook::Win32KeyboardHook;
use crate::i18n::{
    UiLanguage, fmt_dict_saved, fmt_history_count, fmt_pack_downloading, fmt_packs_shown, tr,
};
use crate::storage::config::{InsertMode, LanguagePreference, UserConfig};
use crate::storage::dictionary::{
    DictionaryConfig, parse_hotwords_lines, parse_replacements_lines,
};
use crate::storage::history::HistoryItem;
use crate::ui::theme::{
    ThemePalette, hotkey_keycaps_for, smooth_level, trigger_mode_segment_label_for,
};
use crate::update::UpdateStatus;

const SETTINGS_CLASS: &str = "SlovotokSettingsWnd";
const TIMER_ANIM_ID: usize = 77;
const WIN_W: f32 = 600.0;
const WIN_H: f32 = 576.0;
const PAD_X: f32 = 16.0;
const CARD_R: f32 = 12.0;

const ID_EDIT_FILTER: isize = 301;
const ID_EDIT_HOTWORDS: isize = 302;
const ID_EDIT_REPLACEMENTS: isize = 303;

const LANG_ROW_H: f32 = 56.0;
const HIST_ROW_H: f32 = 62.0;

pub static HOTKEY_CAPTURE_RX: Mutex<Option<crossbeam_channel::Receiver<(u32, bool)>>> =
    Mutex::new(None);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Dictation,
    Languages,
    Dictionary,
    History,
}

impl SettingsTab {
    fn index(self) -> usize {
        match self {
            SettingsTab::Dictation => 0,
            SettingsTab::Languages => 1,
            SettingsTab::Dictionary => 2,
            SettingsTab::History => 3,
        }
    }

    fn from_index(i: usize) -> Self {
        match i {
            1 => SettingsTab::Languages,
            2 => SettingsTab::Dictionary,
            3 => SettingsTab::History,
            _ => SettingsTab::Dictation,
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

#[derive(Clone, Debug, PartialEq, Eq)]
enum ControlId {
    UiLangDropdown,
    Tab(usize),
    // Tab 0
    HotkeyBtn,
    ModeSeg(usize),
    InsertSeg(usize),
    LangDropdown,
    MicSelector,
    MicTestBtn,
    SwitchLive,
    SwitchPara,
    SwitchSound,
    SwitchAutostart,
    // Tab 1
    SwitchAutoAllPacks,
    PackPrimaryBtn(usize),
    PackDeleteBtn(usize),
    // Tab 2
    SwitchContextEnabled,
    BoostSeg(usize),
    OpenDictJsonBtn,
    SaveDictBtn,
    // Tab 3
    HistCopyBtn(usize),
    HistDeleteBtn(usize),
    HistClearBtn,
    // Footer
    ImportBtn,
    ExitBtn,
    MinimizeBtn,
}

struct SettingsState {
    hwnd: HWND,
    dpi: u32,
    palette: ThemePalette,
    res: CanvasResources,
    rt: Option<ID2D1HwndRenderTarget>,
    action_tx: Sender<SettingsAction>,

    tab: SettingsTab,
    config: UserConfig,
    dictionary: DictionaryConfig,
    installed_packs: Vec<String>,
    installed_langs: Vec<(String, String)>,
    pack_downloads: HashMap<String, u8>,
    pack_filter: String,
    pack_status_msg: Option<String>,
    dict_status_msg: Option<String>,
    history: Vec<HistoryItem>,

    lang_scroll: f32,
    hist_scroll: f32,

    devices: Vec<AudioInputDeviceInfo>,
    mic_testing: bool,
    mic_level_smooth: f32,

    capturing_hotkey: bool,
    capture_held_mods: BTreeSet<ModifierKey>,
    capture_peak_mods: BTreeSet<ModifierKey>,
    capture_any_key_down: bool,

    edit_filter: HWND,
    edit_hotwords: HWND,
    edit_replacements: HWND,
    edit_font: HFONT,
    edit_brush: HBRUSH,
    suppress_edit_change: bool,

    hovered: Option<ControlId>,
    pressed: Option<ControlId>,
    tracking_mouse: bool,
}

fn ui_lang_pill_rect() -> RectF {
    RectF::xywh(WIN_W - PAD_X - 156.0, 22.0, 156.0, 26.0)
}

fn tab_bar_rect() -> RectF {
    RectF::xywh(PAD_X, 56.0, WIN_W - PAD_X * 2.0, 34.0)
}

fn footer_rects() -> (RectF, RectF, RectF) {
    let y = WIN_H - 46.0;
    (
        RectF::xywh(PAD_X, y, 176.0, 32.0),
        RectF::xywh(WIN_W - PAD_X - 220.0, y, 92.0, 32.0),
        RectF::xywh(WIN_W - PAD_X - 120.0, y, 120.0, 32.0),
    )
}

struct Tab0Rects {
    card_dict: RectF,
    btn_hotkey: RectF,
    seg_mode: RectF,
    seg_insert: RectF,
    lang_drop: RectF,
    card_mic: RectF,
    mic_sel: RectF,
    vu: RectF,
    btn_mic: RectF,
    card_sys: RectF,
    rows: [RectF; 4],
    switches: [RectF; 4],
}

// Tab 0 rects
fn t0_rects() -> Tab0Rects {
    let cw = WIN_W - PAD_X * 2.0;
    let ix = PAD_X + 14.0;
    let iw = cw - 28.0;
    Tab0Rects {
        card_dict: RectF::xywh(PAD_X, 102.0, cw, 186.0),
        btn_hotkey: RectF::xywh(ix + iw - 106.0, 128.0, 106.0, 28.0),
        seg_mode: RectF::xywh(ix + 100.0, 166.0, iw - 100.0, 30.0),
        seg_insert: RectF::xywh(ix + 100.0, 206.0, iw - 100.0, 30.0),
        lang_drop: RectF::xywh(ix + 100.0, 246.0, iw - 100.0, 30.0),
        card_mic: RectF::xywh(PAD_X, 298.0, cw, 92.0),
        mic_sel: RectF::xywh(ix, 324.0, iw, 30.0),
        vu: RectF::xywh(ix + 64.0, 366.0, iw - 172.0, 10.0),
        btn_mic: RectF::xywh(ix + iw - 98.0, 358.0, 98.0, 26.0),
        card_sys: RectF::xywh(PAD_X, 400.0, cw, 118.0),
        rows: [
            RectF::xywh(ix, 424.0, iw, 22.0),
            RectF::xywh(ix, 446.0, iw, 22.0),
            RectF::xywh(ix, 468.0, iw, 22.0),
            RectF::xywh(ix, 490.0, iw, 22.0),
        ],
        switches: [
            RectF::xywh(ix + iw - 38.0, 425.0, 38.0, 20.0),
            RectF::xywh(ix + iw - 38.0, 447.0, 38.0, 20.0),
            RectF::xywh(ix + iw - 38.0, 469.0, 38.0, 20.0),
            RectF::xywh(ix + iw - 38.0, 491.0, 38.0, 20.0),
        ],
    }
}

// Tab 1 rects
fn t1_rects() -> (RectF, RectF, RectF, RectF, RectF) {
    let cw = WIN_W - PAD_X * 2.0;
    let filter_frame = RectF::xywh(PAD_X, 102.0, 260.0, 30.0);
    let switch_row = RectF::xywh(PAD_X + 272.0, 102.0, cw - 272.0, 30.0);
    let switch_btn = RectF::xywh(PAD_X + cw - 38.0, 107.0, 38.0, 20.0);
    let list_card = RectF::xywh(PAD_X, 140.0, cw, 356.0);
    let status_bar = RectF::xywh(PAD_X, 500.0, cw, 18.0);
    (filter_frame, switch_row, switch_btn, list_card, status_bar)
}

// Tab 2 rects
fn t2_rects() -> (RectF, RectF, RectF, RectF, RectF, RectF, RectF, RectF, RectF) {
    let cw = WIN_W - PAD_X * 2.0;
    let ix = PAD_X + 14.0;
    let iw = cw - 28.0;
    let card_top = RectF::xywh(PAD_X, 102.0, cw, 82.0);
    let sw_ctx = RectF::xywh(ix + iw - 38.0, 114.0, 38.0, 20.0);
    let seg_boost = RectF::xywh(ix + 120.0, 144.0, iw - 120.0, 28.0);
    let card_hot = RectF::xywh(PAD_X, 194.0, cw, 128.0);
    let hot_frame = RectF::xywh(ix, 222.0, iw, 90.0);
    let card_rep = RectF::xywh(PAD_X, 330.0, cw, 144.0);
    let rep_frame = RectF::xywh(ix, 358.0, iw, 106.0);
    let btn_open = RectF::xywh(PAD_X, 484.0, 150.0, 30.0);
    let btn_save = RectF::xywh(WIN_W - PAD_X - 156.0, 484.0, 156.0, 30.0);
    (
        card_top, sw_ctx, seg_boost, card_hot, hot_frame, card_rep, rep_frame, btn_open, btn_save,
    )
}

// Tab 3 rects
fn t3_rects() -> (RectF, RectF) {
    let cw = WIN_W - PAD_X * 2.0;
    let list_card = RectF::xywh(PAD_X, 102.0, cw, 376.0);
    let btn_clear = RectF::xywh(WIN_W - PAD_X - 152.0, 486.0, 152.0, 30.0);
    (list_card, btn_clear)
}

fn filtered_packs(filter: &str) -> Vec<&'static ModelPackSpec> {
    let q = filter.trim().to_lowercase();
    if q.is_empty() {
        return all_packs().iter().collect();
    }
    all_packs()
        .iter()
        .filter(|p| {
            p.id.to_lowercase().contains(&q)
                || p.name_ru.to_lowercase().contains(&q)
                || p.name_en.to_lowercase().contains(&q)
                || p.langs.iter().any(|l| l.to_lowercase().contains(&q))
        })
        .collect()
}

fn pack_row_buttons(list_card: RectF, row_y: f32, has_delete: bool) -> (RectF, Option<RectF>) {
    let right = list_card.right - 14.0;
    if has_delete {
        let del = RectF::xywh(right - 74.0, row_y + 14.0, 74.0, 26.0);
        let prim = RectF::xywh(del.left - 8.0 - 94.0, row_y + 14.0, 94.0, 26.0);
        (prim, Some(del))
    } else {
        let prim = RectF::xywh(right - 98.0, row_y + 14.0, 98.0, 26.0);
        (prim, None)
    }
}

fn hist_row_buttons(list_card: RectF, row_y: f32) -> (RectF, RectF) {
    let right = list_card.right - 14.0;
    let del = RectF::xywh(right - 68.0, row_y + 18.0, 68.0, 26.0);
    let copy = RectF::xywh(del.left - 6.0 - 92.0, row_y + 18.0, 92.0, 26.0);
    (copy, del)
}

fn format_short_time(unix_ms: u64) -> String {
    let secs = (unix_ms / 1000) % 86_400;
    let h = secs / 3600;
    let m = (secs / 60) % 60;
    format!("{h:02}:{m:02} UTC")
}

fn truncate_one_line(s: &str, max_chars: usize) -> String {
    let clean = s.replace(['\r', '\n'], " ");
    let mut chars = clean.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

fn sync_child_controls(state: &Rc<RefCell<SettingsState>>) {
    let (scale, tab, edit_filter, edit_hotwords, edit_replacements) = {
        let Ok(st) = state.try_borrow() else {
            return;
        };
        (
            st.dpi.max(96) as f32 / 96.0,
            st.tab,
            st.edit_filter,
            st.edit_hotwords,
            st.edit_replacements,
        )
    };
    let place = |hwnd: HWND, r: RectF, show: bool| {
        if hwnd.0.is_null() {
            return;
        }
        let inner = r.inset(6.0, 4.0);
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                None,
                (inner.left * scale).round() as i32,
                (inner.top * scale).round() as i32,
                (inner.width() * scale).round() as i32,
                (inner.height() * scale).round() as i32,
                SWP_NOZORDER,
            );
            let _ = ShowWindow(hwnd, if show { SW_SHOW } else { SW_HIDE });
        }
    };
    let (filter_frame, _, _, _, _) = t1_rects();
    let (_, _, _, _, hot_frame, _, rep_frame, _, _) = t2_rects();

    // Без активного заимствования RefCell: ShowWindow/SetWindowPos шлют WM_CTLCOLOREDIT синхронно!
    place(edit_filter, filter_frame, tab == SettingsTab::Languages);
    place(edit_hotwords, hot_frame, tab == SettingsTab::Dictionary);
    place(
        edit_replacements,
        rep_frame,
        tab == SettingsTab::Dictionary,
    );
}

fn sync_dict_text_boxes(state: &Rc<RefCell<SettingsState>>) {
    let (edit_hotwords, edit_replacements, hot_lines, rep_lines) = {
        let Ok(mut st) = state.try_borrow_mut() else {
            return;
        };
        st.suppress_edit_change = true;
        (
            st.edit_hotwords,
            st.edit_replacements,
            st.dictionary.hotwords_to_lines(),
            st.dictionary.replacements_to_lines(),
        )
    };
    let hot_w = wide_null(&hot_lines);
    let rep_w = wide_null(&rep_lines);
    unsafe {
        if !edit_hotwords.0.is_null() {
            let _ = SetWindowTextW(edit_hotwords, PCWSTR(hot_w.as_ptr()));
        }
        if !edit_replacements.0.is_null() {
            let _ = SetWindowTextW(edit_replacements, PCWSTR(rep_w.as_ptr()));
        }
    }
    if let Ok(mut st) = state.try_borrow_mut() {
        st.suppress_edit_change = false;
    }
}

fn refresh_theme(state: &Rc<RefCell<SettingsState>>) {
    let (hwnd, palette, edits) = {
        let Ok(mut st) = state.try_borrow_mut() else {
            return;
        };
        st.palette = ThemePalette::for_mode(detect_windows_theme());
        st.recreate_edit_brush();
        (
            st.hwnd,
            st.palette,
            [st.edit_filter, st.edit_hotwords, st.edit_replacements],
        )
    };
    if !hwnd.0.is_null() {
        apply_dwm_window_theme(hwnd, &palette);
    }
    sync_child_controls(state);
    unsafe {
        for edit in edits {
            if !edit.0.is_null() {
                let _ = InvalidateRect(Some(edit), None, true);
            }
        }
        if !hwnd.0.is_null() {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

fn sync_localized_chrome(state: &Rc<RefCell<SettingsState>>) {
    let (hwnd, edit_filter, ui_lang) = {
        let Ok(st) = state.try_borrow() else {
            return;
        };
        (st.hwnd, st.edit_filter, st.config.ui_language)
    };
    let s = tr(ui_lang);
    let title_w = wide_null(s.settings_title);
    let ph_w = wide_null(s.search_langs_placeholder);
    const EM_SETCUEBANNER: u32 = 0x1501;
    unsafe {
        if !hwnd.0.is_null() {
            let _ = SetWindowTextW(hwnd, PCWSTR(title_w.as_ptr()));
        }
        if !edit_filter.0.is_null() {
            let _ = SendMessageW(
                edit_filter,
                EM_SETCUEBANNER,
                Some(WPARAM(1)),
                Some(LPARAM(ph_w.as_ptr() as isize)),
            );
        }
    }
}

fn invalidate_hwnd(state: &Rc<RefCell<SettingsState>>) {
    if let Ok(st) = state.try_borrow() {
        st.invalidate();
    }
}

impl SettingsState {
    fn invalidate(&self) {
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = InvalidateRect(Some(self.hwnd), None, false);
            }
        }
    }

    fn recreate_edit_brush(&mut self) {
        unsafe {
            if !self.edit_brush.0.is_null() {
                let _ = DeleteObject(self.edit_brush.into());
            }
            self.edit_brush = CreateSolidBrush(COLORREF(self.palette.subtle_bg.to_colorref()));
        }
    }

    fn sync_anim_timer(&self) {
        if self.hwnd.0.is_null() {
            return;
        }
        unsafe {
            if self.mic_testing {
                let _ = SetTimer(Some(self.hwnd), TIMER_ANIM_ID, 33, None);
            } else {
                let _ = KillTimer(Some(self.hwnd), TIMER_ANIM_ID);
            }
        }
    }

    fn selected_device_label(&self) -> String {
        if let Some(id) = &self.config.input_device_id
            && let Some(dev) = self.devices.iter().find(|d| &d.id == id)
        {
            return dev.name.clone();
        }
        tr(self.config.ui_language).mic_default.to_string()
    }
}

pub struct SettingsWindow {
    hwnd: HWND,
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
        unsafe {
            let hinst = GetModuleHandleW(None)
                .map_err(|e| format!("GetModuleHandleW failed: {e}"))?
                .into();
            let class_w = wide_null(SETTINGS_CLASS);
            let icon = crate::ui::icon::app_icon(hinst);
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(settings_wnd_proc),
                hInstance: hinst,
                hIcon: icon,
                hIconSm: icon,
                lpszClassName: PCWSTR(class_w.as_ptr()),
                ..Default::default()
            };
            RegisterClassExW(&wc);

            let title = wide_null(tr(config.ui_language).settings_title);
            let res = CanvasResources::new()?;
            let palette = ThemePalette::for_mode(detect_windows_theme());
            let state = Rc::new(RefCell::new(SettingsState {
                hwnd: HWND::default(),
                dpi: 96,
                palette,
                res,
                rt: None,
                action_tx,
                tab: SettingsTab::Dictation,
                config,
                dictionary,
                installed_packs,
                installed_langs,
                pack_downloads: HashMap::new(),
                pack_filter: String::new(),
                pack_status_msg: None,
                dict_status_msg: None,
                history,
                lang_scroll: 0.0,
                hist_scroll: 0.0,
                devices: list_input_devices(),
                mic_testing: false,
                mic_level_smooth: 0.0,
                capturing_hotkey: false,
                capture_held_mods: BTreeSet::new(),
                capture_peak_mods: BTreeSet::new(),
                capture_any_key_down: false,
                edit_filter: HWND::default(),
                edit_hotwords: HWND::default(),
                edit_replacements: HWND::default(),
                edit_font: HFONT::default(),
                edit_brush: HBRUSH::default(),
                suppress_edit_change: false,
                hovered: None,
                pressed: None,
                tracking_mouse: false,
            }));

            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
            let ex_style = WS_EX_CONTROLPARENT;
            let raw_ptr = Rc::into_raw(state.clone());
            let hwnd = CreateWindowExW(
                ex_style,
                PCWSTR(class_w.as_ptr()),
                PCWSTR(title.as_ptr()),
                style,
                200,
                120,
                620,
                610,
                None,
                None,
                Some(hinst),
                Some(raw_ptr as *const _),
            )
            .map_err(|e| {
                let _ = Rc::from_raw(raw_ptr);
                format!("CreateWindowExW settings failed: {e}")
            })?;

            Ok(Self { hwnd, state })
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn show(&self, config: &UserConfig) {
        let tab = self.state.borrow().tab;
        self.show_tab(config, tab);
    }

    pub fn sync_config(&self, config: &UserConfig) {
        let lang_changed = if let Ok(mut st) = self.state.try_borrow_mut() {
            let changed = st.config.ui_language != config.ui_language;
            st.config = config.clone();
            changed
        } else {
            false
        };
        if lang_changed {
            sync_localized_chrome(&self.state);
        }
        invalidate_hwnd(&self.state);
    }

    pub fn set_ui_language(&self, lang: UiLanguage) {
        if let Ok(mut st) = self.state.try_borrow_mut() {
            st.config.ui_language = lang;
        }
        sync_localized_chrome(&self.state);
        invalidate_hwnd(&self.state);
    }

    pub fn show_tab(&self, config: &UserConfig, tab: SettingsTab) {
        let devices = list_input_devices();
        let lang_changed = {
            let mut st = self.state.borrow_mut();
            let changed = st.config.ui_language != config.ui_language;
            st.config = config.clone();
            st.tab = tab;
            st.devices = devices;
            changed
        };
        if lang_changed {
            sync_localized_chrome(&self.state);
        }
        refresh_theme(&self.state);
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    pub fn hide(&self) {
        self.stop_capture_and_test();
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    pub fn set_installed_packs(
        &self,
        installed_packs: Vec<String>,
        installed_langs: Vec<(String, String)>,
    ) {
        let mut st = self.state.borrow_mut();
        st.installed_packs = installed_packs;
        st.installed_langs = installed_langs;
        st.invalidate();
    }

    pub fn set_pack_download_progress(&self, pack_id: &str, pct: u8) {
        let mut st = self.state.borrow_mut();
        st.pack_downloads.insert(pack_id.to_string(), pct.min(100));
        st.invalidate();
    }

    pub fn finish_pack_download(&self, pack_id: &str, msg: Option<String>) {
        let mut st = self.state.borrow_mut();
        st.pack_downloads.remove(pack_id);
        st.pack_status_msg = msg;
        st.invalidate();
    }

    pub fn set_pack_status(&self, msg: Option<String>) {
        let mut st = self.state.borrow_mut();
        st.pack_status_msg = msg;
        st.invalidate();
    }

    pub fn set_dictionary(&self, dict: &DictionaryConfig, msg: Option<String>) {
        {
            let mut st = self.state.borrow_mut();
            st.dictionary = dict.clone();
            st.dict_status_msg = msg;
        }
        sync_dict_text_boxes(&self.state);
        invalidate_hwnd(&self.state);
    }

    pub fn set_history(&self, items: Vec<HistoryItem>) {
        let mut st = self.state.borrow_mut();
        st.history = items;
        let max_scroll = ((st.history.len() as f32) * HIST_ROW_H - 360.0).max(0.0);
        st.hist_scroll = st.hist_scroll.min(max_scroll);
        st.invalidate();
    }

    pub fn set_mic_level(&self, level: f32) {
        let mut st = self.state.borrow_mut();
        if st.mic_testing {
            st.mic_level_smooth = smooth_level(st.mic_level_smooth, level);
            st.invalidate();
        }
    }

    pub fn set_mic_test_stopped(&self) {
        let mut st = self.state.borrow_mut();
        st.mic_testing = false;
        st.mic_level_smooth = 0.0;
        st.sync_anim_timer();
        st.invalidate();
    }

    pub fn set_update_status(&self, _status: &UpdateStatus) {}

    fn stop_capture_and_test(&self) {
        let mut st = self.state.borrow_mut();
        if st.capturing_hotkey {
            st.capturing_hotkey = false;
            Win32KeyboardHook::set_capture_channel(None);
            let _ = HOTKEY_CAPTURE_RX.lock().map(|mut g| *g = None);
        }
        if st.mic_testing {
            st.mic_testing = false;
            st.mic_level_smooth = 0.0;
            let _ = st.action_tx.send(SettingsAction::ToggleMicTest(false));
        }
        st.sync_anim_timer();
        st.invalidate();
    }

    pub fn poll_hotkey_capture(&self, rx: &mut Option<crossbeam_channel::Receiver<(u32, bool)>>) {
        let Some(receiver) = rx.as_ref() else {
            return;
        };
        let mut finished = false;
        while let Ok((vk, is_down)) = receiver.try_recv() {
            let mut st = self.state.borrow_mut();
            if !st.capturing_hotkey {
                finished = true;
                break;
            }
            if is_down && vk == VK_ESCAPE {
                st.capturing_hotkey = false;
                st.invalidate();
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
                            st.config.hotkey = new_binding;
                            let _ = st
                                .action_tx
                                .send(SettingsAction::ConfigUpdated(st.config.clone()));
                        }
                        st.capturing_hotkey = false;
                        st.invalidate();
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
                    st.config.hotkey = new_binding;
                    let _ = st
                        .action_tx
                        .send(SettingsAction::ConfigUpdated(st.config.clone()));
                }
                st.capturing_hotkey = false;
                st.invalidate();
                finished = true;
                break;
            }
        }
        if finished {
            Win32KeyboardHook::set_capture_channel(None);
            *rx = None;
        }
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn read_edit_text(hwnd: HWND) -> String {
    if hwnd.0.is_null() {
        return String::new();
    }
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..copied.max(0) as usize])
    }
}

fn create_edit_font(dpi: u32) -> HFONT {
    let height = -((9.5 * dpi.max(96) as f32) / 72.0).round() as i32;
    let face = wide_null("Segoe UI");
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

fn hit_test(st: &SettingsState, x: f32, y: f32) -> Option<ControlId> {
    if ui_lang_pill_rect().contains(x, y) {
        return Some(ControlId::UiLangDropdown);
    }
    let (btn_import, btn_exit, btn_min) = footer_rects();
    if btn_import.contains(x, y) {
        return Some(ControlId::ImportBtn);
    }
    if btn_exit.contains(x, y) {
        return Some(ControlId::ExitBtn);
    }
    if btn_min.contains(x, y) {
        return Some(ControlId::MinimizeBtn);
    }
    for (idx, r) in segmented_rects(tab_bar_rect(), 4).into_iter().enumerate() {
        if r.contains(x, y) {
            return Some(ControlId::Tab(idx));
        }
    }

    match st.tab {
        SettingsTab::Dictation => {
            let Tab0Rects {
                btn_hotkey: btn_hk,
                seg_mode,
                seg_insert: seg_ins,
                lang_drop,
                mic_sel,
                btn_mic,
                rows,
                ..
            } = t0_rects();
            if btn_hk.contains(x, y) {
                return Some(ControlId::HotkeyBtn);
            }
            for (i, r) in segmented_rects(seg_mode, 3).into_iter().enumerate() {
                if r.contains(x, y) {
                    return Some(ControlId::ModeSeg(i));
                }
            }
            for (i, r) in segmented_rects(seg_ins, 2).into_iter().enumerate() {
                if r.contains(x, y) {
                    return Some(ControlId::InsertSeg(i));
                }
            }
            if lang_drop.contains(x, y) {
                return Some(ControlId::LangDropdown);
            }
            if mic_sel.contains(x, y) {
                return Some(ControlId::MicSelector);
            }
            if btn_mic.contains(x, y) {
                return Some(ControlId::MicTestBtn);
            }
            let ids = [
                ControlId::SwitchLive,
                ControlId::SwitchPara,
                ControlId::SwitchSound,
                ControlId::SwitchAutostart,
            ];
            for (row, id) in rows.iter().zip(ids) {
                if row.contains(x, y) {
                    return Some(id);
                }
            }
        }
        SettingsTab::Languages => {
            let (_, sw_row, _, list_card, _) = t1_rects();
            if sw_row.contains(x, y) {
                return Some(ControlId::SwitchAutoAllPacks);
            }
            if list_card.contains(x, y) {
                let packs = filtered_packs(&st.pack_filter);
                for (idx, pack) in packs.iter().enumerate() {
                    let row_y = list_card.top + 8.0 + (idx as f32) * LANG_ROW_H - st.lang_scroll;
                    if row_y + LANG_ROW_H < list_card.top || row_y > list_card.bottom {
                        continue;
                    }
                    let installed = st.installed_packs.iter().any(|id| id == pack.id);
                    let downloading = st.pack_downloads.contains_key(pack.id);
                    let has_del = installed && !pack.embedded && !downloading;
                    let (prim, del) = pack_row_buttons(list_card, row_y, has_del);
                    if prim.contains(x, y) {
                        return Some(ControlId::PackPrimaryBtn(idx));
                    }
                    if del.is_some_and(|d| d.contains(x, y)) {
                        return Some(ControlId::PackDeleteBtn(idx));
                    }
                }
            }
        }
        SettingsTab::Dictionary => {
            let (card_top, _, seg_boost, _, _, _, _, btn_open, btn_save) = t2_rects();
            if RectF::xywh(card_top.left, card_top.top, card_top.width(), 38.0).contains(x, y) {
                return Some(ControlId::SwitchContextEnabled);
            }
            for (i, r) in segmented_rects(seg_boost, 3).into_iter().enumerate() {
                if r.contains(x, y) {
                    return Some(ControlId::BoostSeg(i));
                }
            }
            if btn_open.contains(x, y) {
                return Some(ControlId::OpenDictJsonBtn);
            }
            if btn_save.contains(x, y) {
                return Some(ControlId::SaveDictBtn);
            }
        }
        SettingsTab::History => {
            let (list_card, btn_clear) = t3_rects();
            if btn_clear.contains(x, y) {
                return Some(ControlId::HistClearBtn);
            }
            if list_card.contains(x, y) {
                for (idx, _) in st.history.iter().enumerate() {
                    let row_y = list_card.top + 8.0 + (idx as f32) * HIST_ROW_H - st.hist_scroll;
                    if row_y + HIST_ROW_H < list_card.top || row_y > list_card.bottom {
                        continue;
                    }
                    let (copy_r, del_r) = hist_row_buttons(list_card, row_y);
                    if copy_r.contains(x, y) {
                        return Some(ControlId::HistCopyBtn(idx));
                    }
                    if del_r.contains(x, y) {
                        return Some(ControlId::HistDeleteBtn(idx));
                    }
                }
            }
        }
    }
    None
}

fn show_ui_lang_popup(state: &Rc<RefCell<SettingsState>>) {
    let (hwnd, scale, current_lang) = {
        let Ok(st) = state.try_borrow() else {
            return;
        };
        (
            st.hwnd,
            st.dpi.max(96) as f32 / 96.0,
            st.config.ui_language,
        )
    };
    let pill = ui_lang_pill_rect();
    let mut pt = POINT {
        x: (pill.left * scale).round() as i32,
        y: ((pill.bottom + 2.0) * scale).round() as i32,
    };
    let langs = UiLanguage::all();
    let chosen = unsafe {
        let _ = ClientToScreen(hwnd, &mut pt);
        let Ok(menu) = CreatePopupMenu() else { return };
        for (idx, lang) in langs.iter().enumerate() {
            let checked = *lang == current_lang;
            let lbl_w = wide_null(&lang.menu_label());
            let _ = AppendMenuW(
                menu,
                MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED },
                100 + idx,
                PCWSTR(lbl_w.as_ptr()),
            );
        }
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
    if chosen >= 100
        && chosen - 100 < langs.len()
    {
        let selected = langs[chosen - 100];
        if let Ok(mut st) = state.try_borrow_mut() {
            st.config.ui_language = selected;
            let _ = st
                .action_tx
                .send(SettingsAction::ConfigUpdated(st.config.clone()));
        }
        sync_localized_chrome(state);
        invalidate_hwnd(state);
    }
}

fn show_mic_popup(state: &Rc<RefCell<SettingsState>>) {
    let devices = list_input_devices();
    let (hwnd, scale, current_id, ui_lang) = {
        let Ok(mut st) = state.try_borrow_mut() else {
            return;
        };
        st.devices = devices.clone();
        (
            st.hwnd,
            st.dpi.max(96) as f32 / 96.0,
            st.config.input_device_id.clone(),
            st.config.ui_language,
        )
    };
    let mic_sel = t0_rects().mic_sel;
    let mut pt = POINT {
        x: (mic_sel.left * scale).round() as i32,
        y: ((mic_sel.bottom + 2.0) * scale).round() as i32,
    };
    let chosen = unsafe {
        let _ = ClientToScreen(hwnd, &mut pt);
        let Ok(menu) = CreatePopupMenu() else { return };
        let def_w = wide_null(tr(ui_lang).mic_default);
        let _ = AppendMenuW(
            menu,
            MF_STRING
                | if current_id.is_none() {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                },
            1,
            PCWSTR(def_w.as_ptr()),
        );
        for (idx, dev) in devices.iter().enumerate() {
            let checked = current_id.as_deref() == Some(dev.id.as_str());
            let name_w = wide_null(&dev.name);
            let _ = AppendMenuW(
                menu,
                MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED },
                100 + idx,
                PCWSTR(name_w.as_ptr()),
            );
        }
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
            st.config.input_device_id = None;
            let _ = st
                .action_tx
                .send(SettingsAction::ConfigUpdated(st.config.clone()));
            st.invalidate();
        }
    } else if chosen >= 100
        && chosen - 100 < devices.len()
        && let Ok(mut st) = state.try_borrow_mut()
    {
        st.config.input_device_id = Some(devices[chosen - 100].id.clone());
        let _ = st
            .action_tx
            .send(SettingsAction::ConfigUpdated(st.config.clone()));
        st.invalidate();
    }
}

fn show_lang_popup(state: &Rc<RefCell<SettingsState>>) {
    let (hwnd, scale, current_pref, langs, ui_lang) = {
        let Ok(st) = state.try_borrow() else {
            return;
        };
        (
            st.hwnd,
            st.dpi.max(96) as f32 / 96.0,
            st.config.language_preference.clone(),
            st.installed_langs.clone(),
            st.config.ui_language,
        )
    };
    let lang_drop = t0_rects().lang_drop;
    let mut pt = POINT {
        x: (lang_drop.left * scale).round() as i32,
        y: ((lang_drop.bottom + 2.0) * scale).round() as i32,
    };
    let chosen = unsafe {
        let _ = ClientToScreen(hwnd, &mut pt);
        let Ok(menu) = CreatePopupMenu() else { return };
        let auto_label = format!("{} (tinylid)", tr(ui_lang).lang_auto_word);
        let auto_w = wide_null(&auto_label);
        let _ = AppendMenuW(
            menu,
            MF_STRING
                | if current_pref.is_auto() {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                },
            1,
            PCWSTR(auto_w.as_ptr()),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        for (idx, (_, code)) in langs.iter().enumerate() {
            let checked = current_pref
                .fixed_lang()
                .is_some_and(|f| f.eq_ignore_ascii_case(code));
            let label = wide_null(&lang_label_with_code(code));
            let _ = AppendMenuW(
                menu,
                MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED },
                100 + idx,
                PCWSTR(label.as_ptr()),
            );
        }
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
            st.config.language_preference = LanguagePreference::Auto;
            let _ = st
                .action_tx
                .send(SettingsAction::ConfigUpdated(st.config.clone()));
            st.invalidate();
        }
    } else if chosen >= 100
        && chosen - 100 < langs.len()
        && let Ok(mut st) = state.try_borrow_mut()
    {
        let (pack_id, code) = langs[chosen - 100].clone();
        st.config.active_pack_id = pack_id;
        st.config.language_preference = LanguagePreference::Fixed(code);
        let _ = st
            .action_tx
            .send(SettingsAction::ConfigUpdated(st.config.clone()));
        st.invalidate();
    }
}

fn activate_control(state: &Rc<RefCell<SettingsState>>, id: ControlId) {
    match id {
        ControlId::UiLangDropdown => show_ui_lang_popup(state),
        ControlId::Tab(idx) => {
            if let Ok(mut st) = state.try_borrow_mut() {
                st.tab = SettingsTab::from_index(idx);
            }
            sync_child_controls(state);
            invalidate_hwnd(state);
        }
        ControlId::LangDropdown => show_lang_popup(state),
        ControlId::MicSelector => show_mic_popup(state),
        ControlId::SaveDictBtn | ControlId::SwitchContextEnabled | ControlId::BoostSeg(_) => {
            let (edit_hotwords, edit_replacements) = {
                let Ok(mut st) = state.try_borrow_mut() else {
                    return;
                };
                match id {
                    ControlId::SwitchContextEnabled => {
                        st.dictionary.context_enabled = !st.dictionary.context_enabled;
                    }
                    ControlId::BoostSeg(i) => {
                        let scores = [0.9_f32, 1.3_f32, 1.8_f32];
                        if let Some(&s) = scores.get(i) {
                            st.dictionary.context_score = s;
                        }
                    }
                    _ => {}
                }
                (st.edit_hotwords, st.edit_replacements)
            };
            // Читаем текст дочерних EDIT без активного borrow_mut.
            let hot_text = read_edit_text(edit_hotwords);
            let rep_text = read_edit_text(edit_replacements);
            if let Ok(mut st) = state.try_borrow_mut() {
                st.dictionary.hotwords = parse_hotwords_lines(&hot_text);
                st.dictionary.replacements = parse_replacements_lines(&rep_text);
                if matches!(id, ControlId::SaveDictBtn) {
                    st.dict_status_msg = Some(fmt_dict_saved(
                        st.config.ui_language,
                        st.dictionary.hotwords.len(),
                        st.dictionary.replacements.len(),
                    ));
                }
                let _ = st
                    .action_tx
                    .send(SettingsAction::DictionaryUpdated(st.dictionary.clone()));
                st.invalidate();
            }
        }
        other => {
            let Ok(mut st) = state.try_borrow_mut() else {
                return;
            };
            match other {
                ControlId::HotkeyBtn => {
                    if st.capturing_hotkey {
                        st.capturing_hotkey = false;
                        Win32KeyboardHook::set_capture_channel(None);
                        let _ = HOTKEY_CAPTURE_RX.lock().map(|mut g| *g = None);
                    } else {
                        let (tx, rx) = unbounded();
                        st.capturing_hotkey = true;
                        st.capture_held_mods.clear();
                        st.capture_peak_mods.clear();
                        st.capture_any_key_down = false;
                        let _ = HOTKEY_CAPTURE_RX.lock().map(|mut g| *g = Some(rx));
                        Win32KeyboardHook::set_capture_channel(Some(tx));
                    }
                    st.invalidate();
                }
                ControlId::ModeSeg(i) => {
                    let modes = [
                        TriggerMode::Hybrid,
                        TriggerMode::PushToTalk,
                        TriggerMode::Toggle,
                    ];
                    if let Some(&m) = modes.get(i) {
                        st.config.trigger_mode = m;
                        let _ = st
                            .action_tx
                            .send(SettingsAction::ConfigUpdated(st.config.clone()));
                        st.invalidate();
                    }
                }
                ControlId::InsertSeg(i) => {
                    let modes = InsertMode::all();
                    if let Some(&m) = modes.get(i) {
                        st.config.insert_mode = m;
                        let _ = st
                            .action_tx
                            .send(SettingsAction::ConfigUpdated(st.config.clone()));
                        st.invalidate();
                    }
                }
                ControlId::MicTestBtn => {
                    st.mic_testing = !st.mic_testing;
                    if !st.mic_testing {
                        st.mic_level_smooth = 0.0;
                    }
                    st.sync_anim_timer();
                    let _ = st
                        .action_tx
                        .send(SettingsAction::ToggleMicTest(st.mic_testing));
                    st.invalidate();
                }
                ControlId::SwitchLive => {
                    st.config.show_live_text = !st.config.show_live_text;
                    let _ = st
                        .action_tx
                        .send(SettingsAction::ConfigUpdated(st.config.clone()));
                    st.invalidate();
                }
                ControlId::SwitchPara => {
                    st.config.enable_paragraphing = !st.config.enable_paragraphing;
                    let _ = st
                        .action_tx
                        .send(SettingsAction::ConfigUpdated(st.config.clone()));
                    st.invalidate();
                }
                ControlId::SwitchSound => {
                    st.config.sound_cues = !st.config.sound_cues;
                    let _ = st
                        .action_tx
                        .send(SettingsAction::ConfigUpdated(st.config.clone()));
                    st.invalidate();
                }
                ControlId::SwitchAutostart => {
                    st.config.autostart = !st.config.autostart;
                    let _ = st
                        .action_tx
                        .send(SettingsAction::ConfigUpdated(st.config.clone()));
                    st.invalidate();
                }
                ControlId::SwitchAutoAllPacks => {
                    st.config.auto_detect_all_packs = !st.config.auto_detect_all_packs;
                    let _ = st
                        .action_tx
                        .send(SettingsAction::ConfigUpdated(st.config.clone()));
                    st.invalidate();
                }
                ControlId::PackPrimaryBtn(idx) => {
                    let packs = filtered_packs(&st.pack_filter);
                    if let Some(pack) = packs.get(idx) {
                        let pack_id = pack.id.to_string();
                        if st.pack_downloads.contains_key(&pack_id) {
                            let _ = st
                                .action_tx
                                .send(SettingsAction::CancelDownloadPack(pack_id));
                        } else if st.installed_packs.iter().any(|id| id == pack.id) {
                            st.config.active_pack_id = pack_id.clone();
                            let _ = st.action_tx.send(SettingsAction::SelectPack(pack_id));
                        } else {
                            st.pack_downloads.insert(pack_id.clone(), 0);
                            st.pack_status_msg =
                                Some(fmt_pack_downloading(st.config.ui_language, pack.id));
                            let _ = st.action_tx.send(SettingsAction::DownloadPack(pack_id));
                        }
                        st.invalidate();
                    }
                }
                ControlId::PackDeleteBtn(idx) => {
                    let packs = filtered_packs(&st.pack_filter);
                    if let Some(pack) = packs.get(idx)
                        && !pack.embedded
                    {
                        let _ = st
                            .action_tx
                            .send(SettingsAction::DeletePack(pack.id.to_string()));
                    }
                }
                ControlId::OpenDictJsonBtn => {
                    let _ = st.action_tx.send(SettingsAction::OpenDictionaryFile);
                }
                ControlId::HistCopyBtn(idx) => {
                    if let Some(item) = st.history.get(idx) {
                        let _ = st.action_tx.send(SettingsAction::CopyHistoryItem(item.id));
                    }
                }
                ControlId::HistDeleteBtn(idx) => {
                    if let Some(item) = st.history.get(idx) {
                        let _ = st
                            .action_tx
                            .send(SettingsAction::DeleteHistoryItem(item.id));
                    }
                }
                ControlId::HistClearBtn => {
                    let _ = st.action_tx.send(SettingsAction::ClearHistory);
                }
                ControlId::ImportBtn => {
                    let _ = st.action_tx.send(SettingsAction::OpenImport);
                }
                ControlId::ExitBtn => {
                    let _ = st.action_tx.send(SettingsAction::ExitRequested);
                }
                ControlId::MinimizeBtn => {
                    let _ = st.action_tx.send(SettingsAction::MinimizedToTray);
                }
                ControlId::UiLangDropdown
                | ControlId::Tab(_)
                | ControlId::LangDropdown
                | ControlId::MicSelector
                | ControlId::SaveDictBtn
                | ControlId::SwitchContextEnabled
                | ControlId::BoostSeg(_) => unreachable!(),
            }
        }
    }
}

fn paint_settings(st: &mut SettingsState) {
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
    let res = &st.res;
    let s = tr(st.config.ui_language);

    unsafe {
        rt.BeginDraw();
        rt.Clear(Some(&d2d_color(p.window_bg)));

        // Заголовок
        let badge = RectF::xywh(PAD_X, 12.0, 34.0, 34.0);
        if let Some(b) = brush(rt, p.accent) {
            rt.FillRoundedRectangle(&badge.rounded(9.0), &b);
        }
        draw_icon(rt, res, IconKind::Wave, badge.left + 17.0, badge.top + 17.0, 18.0, p.accent_fg);
        draw_text(
            rt,
            s.app_name,
            &res.fmt_title,
            RectF::xywh(PAD_X + 44.0, 10.0, 356.0, 20.0),
            p.text_primary,
        );
        draw_text(
            rt,
            s.settings_subtitle,
            &res.fmt_caption,
            RectF::xywh(PAD_X + 44.0, 30.0, 356.0, 16.0),
            p.text_secondary,
        );

        // Компактный переключатель языка интерфейса в шапке
        let pill = ui_lang_pill_rect();
        draw_text(
            rt,
            s.lbl_ui_lang,
            &res.fmt_caption,
            RectF::xywh(pill.left + 2.0, 6.0, pill.width(), 14.0),
            p.text_secondary,
        );
        let pill_hovered = st.hovered == Some(ControlId::UiLangDropdown);
        let pill_bg = if pill_hovered {
            p.subtle_hover_bg
        } else {
            p.subtle_bg
        };
        let pill_bd = if pill_hovered {
            p.border_strong
        } else {
            p.border
        };
        if let (Some(fill), Some(stroke)) = (brush(rt, pill_bg), brush(rt, pill_bd)) {
            let rr = pill.rounded(8.0);
            rt.FillRoundedRectangle(&rr, &fill);
            rt.DrawRoundedRectangle(&rr, &stroke, 1.0, None);
        }
        draw_text(
            rt,
            &st.config.ui_language.pill_label(),
            &res.fmt_body_trimmed,
            RectF {
                left: pill.left + 12.0,
                top: pill.top,
                right: pill.right - 26.0,
                bottom: pill.bottom,
            },
            p.text_primary,
        );
        draw_icon(
            rt,
            res,
            IconKind::ChevronDown,
            pill.right - 14.0,
            (pill.top + pill.bottom) * 0.5,
            10.0,
            p.text_secondary,
        );

        // Вкладки
        let tabs = [
            s.tab_dictation,
            s.tab_languages,
            s.tab_dictionary,
            s.tab_history,
        ];
        let hovered_tab = match st.hovered {
            Some(ControlId::Tab(i)) => Some(i),
            _ => None,
        };
        draw_segmented(rt, res, tab_bar_rect(), &tabs, st.tab.index(), hovered_tab, false, false, &p);

        match st.tab {
            SettingsTab::Dictation => paint_tab_dictation(rt, res, st, &p),
            SettingsTab::Languages => paint_tab_languages(rt, res, st, &p),
            SettingsTab::Dictionary => paint_tab_dictionary(rt, res, st, &p),
            SettingsTab::History => paint_tab_history(rt, res, st, &p),
        }

        // Подвал
        let (btn_import, btn_exit, btn_min) = footer_rects();
        draw_button(
            rt,
            res,
            btn_import,
            s.btn_import_audio,
            ButtonStyle::Secondary,
            st.hovered == Some(ControlId::ImportBtn),
            false,
            false,
            Some(IconKind::AudioFile),
            &p,
        );
        draw_button(
            rt,
            res,
            btn_exit,
            s.btn_exit,
            ButtonStyle::GhostDanger,
            st.hovered == Some(ControlId::ExitBtn),
            false,
            false,
            None,
            &p,
        );
        draw_button(
            rt,
            res,
            btn_min,
            s.btn_hide_to_tray,
            ButtonStyle::Primary,
            st.hovered == Some(ControlId::MinimizeBtn),
            false,
            false,
            None,
            &p,
        );

        let hr = rt.EndDraw(None, None);
        if hr == Err(D2DERR_RECREATE_TARGET.into()) {
            st.rt = None;
        }
    }
}

fn paint_tab_dictation(
    rt: &ID2D1HwndRenderTarget,
    res: &CanvasResources,
    st: &SettingsState,
    p: &ThemePalette,
) {
    let Tab0Rects {
        card_dict,
        btn_hotkey,
        seg_mode,
        seg_insert: seg_ins,
        lang_drop,
        card_mic,
        mic_sel,
        vu,
        btn_mic,
        card_sys,
        rows,
        switches,
    } = t0_rects();
    let ix = card_dict.left + 14.0;
    let ui_lang = st.config.ui_language;
    let s = tr(ui_lang);

    draw_card(rt, card_dict, CARD_R, p);
    draw_text(rt, s.sec_dictation, &res.fmt_section, RectF::xywh(ix, card_dict.top + 8.0, 200.0, 16.0), p.text_secondary);

    draw_text(rt, s.lbl_hotkey, &res.fmt_body, RectF::xywh(ix, btn_hotkey.top, 92.0, btn_hotkey.height()), p.text_secondary);
    let caps = hotkey_keycaps_for(&st.config.hotkey, ui_lang);
    draw_keycaps(
        rt,
        res,
        RectF::xywh(ix + 100.0, btn_hotkey.top, btn_hotkey.left - (ix + 108.0), btn_hotkey.height()),
        &caps,
        st.capturing_hotkey,
        s.btn_press_keys,
        p,
    );
    draw_button(
        rt,
        res,
        btn_hotkey,
        if st.capturing_hotkey { s.btn_cancel } else { s.btn_change },
        ButtonStyle::Secondary,
        st.hovered == Some(ControlId::HotkeyBtn),
        false,
        false,
        None,
        p,
    );

    draw_text(rt, s.lbl_mode, &res.fmt_body, RectF::xywh(ix, seg_mode.top, 92.0, seg_mode.height()), p.text_secondary);
    let modes = [TriggerMode::Hybrid, TriggerMode::PushToTalk, TriggerMode::Toggle];
    let mode_labels = [
        trigger_mode_segment_label_for(modes[0], ui_lang),
        trigger_mode_segment_label_for(modes[1], ui_lang),
        trigger_mode_segment_label_for(modes[2], ui_lang),
    ];
    let mode_idx = modes.iter().position(|&m| m == st.config.trigger_mode).unwrap_or(0);
    let hov_mode = match st.hovered {
        Some(ControlId::ModeSeg(i)) => Some(i),
        _ => None,
    };
    draw_segmented(rt, res, seg_mode, &mode_labels, mode_idx, hov_mode, false, false, p);

    draw_text(rt, s.lbl_insert, &res.fmt_body, RectF::xywh(ix, seg_ins.top, 96.0, seg_ins.height()), p.text_secondary);
    let ins_labels = [s.insert_paste, s.insert_live];
    let ins_idx = if st.config.insert_mode == InsertMode::LiveTyping { 1 } else { 0 };
    let hov_ins = match st.hovered {
        Some(ControlId::InsertSeg(i)) => Some(i),
        _ => None,
    };
    draw_segmented(rt, res, seg_ins, &ins_labels, ins_idx, hov_ins, false, false, p);

    draw_text(rt, s.lbl_rec_lang, &res.fmt_body, RectF::xywh(ix, lang_drop.top, 92.0, lang_drop.height()), p.text_secondary);
    let lang_label = match &st.config.language_preference {
        LanguagePreference::Auto => s.lang_auto.to_string(),
        LanguagePreference::Fixed(code) => lang_label_with_code(code),
    };
    draw_selector(rt, res, lang_drop, &lang_label, st.hovered == Some(ControlId::LangDropdown), false, p);

    draw_card(rt, card_mic, CARD_R, p);
    draw_text(rt, s.sec_mic, &res.fmt_section, RectF::xywh(ix, card_mic.top + 8.0, 200.0, 16.0), p.text_secondary);
    draw_selector(
        rt,
        res,
        mic_sel,
        &st.selected_device_label(),
        st.hovered == Some(ControlId::MicSelector),
        false,
        p,
    );
    draw_text(rt, s.lbl_level, &res.fmt_caption, RectF::xywh(ix, vu.top - 4.0, 58.0, 18.0), p.text_secondary);
    draw_vu_meter(rt, vu, st.mic_level_smooth, st.mic_testing, p);
    draw_button(
        rt,
        res,
        btn_mic,
        if st.mic_testing { s.btn_mic_stop } else { s.btn_mic_test },
        if st.mic_testing { ButtonStyle::Primary } else { ButtonStyle::Secondary },
        st.hovered == Some(ControlId::MicTestBtn),
        false,
        false,
        None,
        p,
    );

    draw_card(rt, card_sys, CARD_R, p);
    draw_text(rt, s.sec_system, &res.fmt_section, RectF::xywh(ix, card_sys.top + 8.0, 200.0, 16.0), p.text_secondary);
    let items = [
        (s.sw_live_text, st.config.show_live_text, ControlId::SwitchLive),
        (s.sw_paragraphing, st.config.enable_paragraphing, ControlId::SwitchPara),
        (s.sw_sound_cues, st.config.sound_cues, ControlId::SwitchSound),
        (s.sw_autostart, st.config.autostart, ControlId::SwitchAutostart),
    ];
    for (idx, (label, on, cid)) in items.into_iter().enumerate() {
        draw_text(rt, label, &res.fmt_body, RectF::xywh(rows[idx].left, rows[idx].top, rows[idx].width() - 48.0, rows[idx].height()), p.text_primary);
        draw_switch(rt, switches[idx], if on { 1.0 } else { 0.0 }, st.hovered == Some(cid), false, p);
    }
}

fn paint_tab_languages(
    rt: &ID2D1HwndRenderTarget,
    res: &CanvasResources,
    st: &SettingsState,
    p: &ThemePalette,
) {
    let (filter_frame, sw_row, sw_btn, list_card, status_bar) = t1_rects();
    let ui_lang = st.config.ui_language;
    let resolved = ui_lang.resolve();
    let s = tr(ui_lang);
    if let (Some(bg), Some(bd)) = (brush(rt, p.subtle_bg), brush(rt, p.border)) {
        unsafe {
            rt.FillRoundedRectangle(&filter_frame.rounded(8.0), &bg);
            rt.DrawRoundedRectangle(&filter_frame.rounded(8.0), &bd, 1.0, None);
        }
    }
    draw_text(
        rt,
        s.sw_auto_all_packs,
        &res.fmt_caption,
        RectF::xywh(sw_row.left, sw_row.top, sw_row.width() - 44.0, sw_row.height()),
        p.text_secondary,
    );
    draw_switch(
        rt,
        sw_btn,
        if st.config.auto_detect_all_packs { 1.0 } else { 0.0 },
        st.hovered == Some(ControlId::SwitchAutoAllPacks),
        false,
        p,
    );

    draw_card(rt, list_card, CARD_R, p);
    let packs = filtered_packs(&st.pack_filter);

    unsafe {
        rt.PushAxisAlignedClip(&list_card.inset(2.0, 2.0).to_d2d(), windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    }
    for (idx, pack) in packs.iter().enumerate() {
        let row_y = list_card.top + 8.0 + (idx as f32) * LANG_ROW_H - st.lang_scroll;
        if row_y + LANG_ROW_H < list_card.top || row_y > list_card.bottom {
            continue;
        }
        let installed = st.installed_packs.iter().any(|id| id == pack.id);
        let active = st.config.active_pack_id == pack.id;
        let dl_pct = st.pack_downloads.get(pack.id).copied();

        let status = if pack.embedded {
            s.badge_embedded
        } else if dl_pct.is_some() {
            s.badge_downloading
        } else if installed {
            s.badge_installed
        } else {
            "Hugging Face"
        };
        let langs_str = pack.langs.join(", ");
        let title_line = format!(
            "{}  ·  {:.1} {}  ·  {}",
            pack_display_name(pack, resolved),
            pack.size_mb,
            s.unit_mb,
            status
        );
        draw_text(
            rt,
            &title_line,
            &res.fmt_body_medium,
            RectF::xywh(list_card.left + 14.0, row_y + 6.0, 340.0, 20.0),
            if active { p.accent } else { p.text_primary },
        );
        draw_text(
            rt,
            &langs_str,
            &res.fmt_caption,
            RectF::xywh(list_card.left + 14.0, row_y + 27.0, 340.0, 16.0),
            p.text_secondary,
        );
        if let Some(pct) = dl_pct {
            draw_progress_bar(
                rt,
                RectF::xywh(list_card.left + 14.0, row_y + 46.0, 340.0, 4.0),
                pct,
                p,
            );
        }

        let has_del = installed && !pack.embedded && dl_pct.is_none();
        let (prim_r, del_r) = pack_row_buttons(list_card, row_y, has_del);
        let (prim_label, prim_style) = if dl_pct.is_some() {
            (s.btn_cancel, ButtonStyle::Secondary)
        } else if active {
            (s.badge_active, ButtonStyle::Primary)
        } else if installed {
            (s.btn_select, ButtonStyle::Secondary)
        } else {
            (s.btn_download, ButtonStyle::Primary)
        };
        draw_button(
            rt,
            res,
            prim_r,
            prim_label,
            prim_style,
            st.hovered == Some(ControlId::PackPrimaryBtn(idx)),
            false,
            false,
            None,
            p,
        );
        if let Some(dr) = del_r {
            draw_button(
                rt,
                res,
                dr,
                s.btn_delete,
                ButtonStyle::GhostDanger,
                st.hovered == Some(ControlId::PackDeleteBtn(idx)),
                false,
                false,
                None,
                p,
            );
        }
        if let Some(sep) = brush(rt, p.border.with_alpha(0.5)) {
            let line = RectF::xywh(list_card.left + 14.0, row_y + LANG_ROW_H - 1.0, list_card.width() - 28.0, 1.0);
            unsafe {
                rt.FillRectangle(&line.to_d2d(), &sep);
            }
        }
    }
    unsafe {
        rt.PopAxisAlignedClip();
    }

    let hint = st
        .pack_status_msg
        .clone()
        .unwrap_or_else(|| fmt_packs_shown(ui_lang, packs.len(), all_packs().len()));
    draw_text(rt, &hint, &res.fmt_caption, status_bar, p.text_secondary);
}

fn paint_tab_dictionary(
    rt: &ID2D1HwndRenderTarget,
    res: &CanvasResources,
    st: &SettingsState,
    p: &ThemePalette,
) {
    let (card_top, sw_ctx, seg_boost, card_hot, hot_frame, card_rep, rep_frame, btn_open, btn_save) =
        t2_rects();
    let ix = card_top.left + 14.0;
    let s = tr(st.config.ui_language);

    draw_card(rt, card_top, CARD_R, p);
    draw_text(
        rt,
        s.sw_context_biasing,
        &res.fmt_body_medium,
        RectF::xywh(ix, card_top.top + 12.0, 420.0, 22.0),
        p.text_primary,
    );
    draw_switch(
        rt,
        sw_ctx,
        if st.dictionary.context_enabled { 1.0 } else { 0.0 },
        st.hovered == Some(ControlId::SwitchContextEnabled),
        false,
        p,
    );
    draw_text(
        rt,
        s.lbl_boost,
        &res.fmt_body,
        RectF::xywh(ix, seg_boost.top, 114.0, seg_boost.height()),
        p.text_secondary,
    );
    let boost_labels = [s.boost_low, s.boost_med, s.boost_high];
    let boost_idx = if st.dictionary.context_score <= 1.05 {
        0
    } else if st.dictionary.context_score >= 1.6 {
        2
    } else {
        1
    };
    let hov_b = match st.hovered {
        Some(ControlId::BoostSeg(i)) => Some(i),
        _ => None,
    };
    draw_segmented(
        rt,
        res,
        seg_boost,
        &boost_labels,
        boost_idx,
        hov_b,
        false,
        !st.dictionary.context_enabled,
        p,
    );

    draw_card(rt, card_hot, CARD_R, p);
    draw_text(
        rt,
        s.sec_hotwords,
        &res.fmt_section,
        RectF::xywh(ix, card_hot.top + 8.0, card_hot.width() - 28.0, 16.0),
        p.text_secondary,
    );
    if let (Some(bg), Some(bd)) = (brush(rt, p.subtle_bg), brush(rt, p.border)) {
        unsafe {
            rt.FillRoundedRectangle(&hot_frame.rounded(8.0), &bg);
            rt.DrawRoundedRectangle(&hot_frame.rounded(8.0), &bd, 1.0, None);
        }
    }

    draw_card(rt, card_rep, CARD_R, p);
    draw_text(
        rt,
        s.sec_replacements,
        &res.fmt_section,
        RectF::xywh(ix, card_rep.top + 8.0, card_rep.width() - 28.0, 16.0),
        p.text_secondary,
    );
    if let (Some(bg), Some(bd)) = (brush(rt, p.subtle_bg), brush(rt, p.border)) {
        unsafe {
            rt.FillRoundedRectangle(&rep_frame.rounded(8.0), &bg);
            rt.DrawRoundedRectangle(&rep_frame.rounded(8.0), &bd, 1.0, None);
        }
    }

    draw_button(
        rt,
        res,
        btn_open,
        s.btn_open_json,
        ButtonStyle::Secondary,
        st.hovered == Some(ControlId::OpenDictJsonBtn),
        false,
        false,
        None,
        p,
    );
    if let Some(msg) = &st.dict_status_msg {
        draw_text(
            rt,
            msg,
            &res.fmt_caption,
            RectF::xywh(btn_open.right + 10.0, btn_open.top, btn_save.left - btn_open.right - 20.0, 30.0),
            p.accent,
        );
    }
    draw_button(
        rt,
        res,
        btn_save,
        s.btn_save_dict,
        ButtonStyle::Primary,
        st.hovered == Some(ControlId::SaveDictBtn),
        false,
        false,
        Some(IconKind::Save),
        p,
    );
}

fn paint_tab_history(
    rt: &ID2D1HwndRenderTarget,
    res: &CanvasResources,
    st: &SettingsState,
    p: &ThemePalette,
) {
    let (list_card, btn_clear) = t3_rects();
    let ui_lang = st.config.ui_language;
    let s = tr(ui_lang);
    draw_card(rt, list_card, CARD_R, p);

    if st.history.is_empty() {
        draw_text(
            rt,
            s.history_empty,
            &res.fmt_body_center,
            list_card.inset(24.0, 24.0),
            p.text_secondary,
        );
        return;
    }

    unsafe {
        rt.PushAxisAlignedClip(&list_card.inset(2.0, 2.0).to_d2d(), windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
    }
    for (idx, item) in st.history.iter().enumerate() {
        let row_y = list_card.top + 8.0 + (idx as f32) * HIST_ROW_H - st.hist_scroll;
        if row_y + HIST_ROW_H < list_card.top || row_y > list_card.bottom {
            continue;
        }
        let lang = item
            .language
            .as_deref()
            .map(lang_badge)
            .unwrap_or_else(|| "—".to_string());
        let meta = format!("{}  ·  {}", format_short_time(item.created_at_unix_ms), lang);
        draw_text(
            rt,
            &meta,
            &res.fmt_caption,
            RectF::xywh(list_card.left + 14.0, row_y + 8.0, 340.0, 16.0),
            p.text_secondary,
        );
        draw_text(
            rt,
            &truncate_one_line(&item.text, 64),
            &res.fmt_body,
            RectF::xywh(list_card.left + 14.0, row_y + 26.0, 355.0, 24.0),
            p.text_primary,
        );
        let (copy_r, del_r) = hist_row_buttons(list_card, row_y);
        draw_button(
            rt,
            res,
            copy_r,
            s.btn_copy,
            ButtonStyle::Secondary,
            st.hovered == Some(ControlId::HistCopyBtn(idx)),
            false,
            false,
            None,
            p,
        );
        draw_button(
            rt,
            res,
            del_r,
            s.btn_delete_item,
            ButtonStyle::GhostDanger,
            st.hovered == Some(ControlId::HistDeleteBtn(idx)),
            false,
            false,
            None,
            p,
        );
        if let Some(sep) = brush(rt, p.border.with_alpha(0.5)) {
            let line = RectF::xywh(list_card.left + 14.0, row_y + HIST_ROW_H - 1.0, list_card.width() - 28.0, 1.0);
            unsafe {
                rt.FillRectangle(&line.to_d2d(), &sep);
            }
        }
    }
    unsafe {
        rt.PopAxisAlignedClip();
    }

    draw_text(
        rt,
        &fmt_history_count(ui_lang, st.history.len()),
        &res.fmt_caption,
        RectF::xywh(PAD_X, btn_clear.top, 380.0, 30.0),
        p.text_secondary,
    );
    draw_button(
        rt,
        res,
        btn_clear,
        s.btn_clear_history,
        ButtonStyle::GhostDanger,
        st.hovered == Some(ControlId::HistClearBtn),
        false,
        false,
        None,
        p,
    );
}

fn dip_coords(lparam: LPARAM, dpi: u32) -> (f32, f32) {
    let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
    let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let scale = dpi.max(96) as f32 / 96.0;
    (x_px / scale, y_px / scale)
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_CREATE => {
                let cs = &*(lparam.0 as *const CREATESTRUCTW);
                let state_ptr = cs.lpCreateParams as *const RefCell<SettingsState>;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

                let dpi = GetDpiForWindow(hwnd).max(96);
                let font = create_edit_font(dpi);

                let make_edit = |id: isize, multiline: bool, placeholder: &str| -> HWND {
                    let style = if multiline {
                        WS_CHILD.0
                            | WS_TABSTOP.0
                            | WS_VSCROLL.0
                            | ES_MULTILINE as u32
                            | ES_AUTOVSCROLL as u32
                            | ES_WANTRETURN as u32
                    } else {
                        WS_CHILD.0 | WS_TABSTOP.0 | ES_AUTOHSCROLL as u32
                    };
                    let eh = CreateWindowExW(
                        WINDOW_EX_STYLE(0),
                        w!("EDIT"),
                        w!(""),
                        WINDOW_STYLE(style),
                        0,
                        0,
                        100,
                        24,
                        Some(hwnd),
                        Some(HMENU(id as *mut _)),
                        Some(cs.hInstance),
                        None,
                    )
                    .unwrap_or_default();
                    if !eh.0.is_null() {
                        let _ = SendMessageW(eh, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
                        if !multiline && !placeholder.is_empty() {
                            const EM_SETCUEBANNER: u32 = 0x1501;
                            let ph = wide_null(placeholder);
                            let _ = SendMessageW(eh, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(ph.as_ptr() as isize)));
                        }
                    }
                    eh
                };

                let edit_filter = make_edit(ID_EDIT_FILTER, false, "");
                let edit_hotwords = make_edit(ID_EDIT_HOTWORDS, true, "");
                let edit_replacements = make_edit(ID_EDIT_REPLACEMENTS, true, "");

                let rc = Rc::from_raw(state_ptr);
                let clone = rc.clone();
                let _ = Rc::into_raw(rc);
                let palette = {
                    let mut st = clone.borrow_mut();
                    st.hwnd = hwnd;
                    st.dpi = dpi;
                    st.edit_filter = edit_filter;
                    st.edit_hotwords = edit_hotwords;
                    st.edit_replacements = edit_replacements;
                    st.edit_font = font;
                    st.recreate_edit_brush();
                    st.palette
                };
                // Все синхронные Win32-вызовы строго вне RefCell::borrow_mut!
                sync_localized_chrome(&clone);
                sync_dict_text_boxes(&clone);
                sync_child_controls(&clone);
                apply_dwm_window_theme(hwnd, &palette);
                DragAcceptFiles(hwnd, true);

                let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
                let (win_w, win_h) = scaled_window_size(WIN_W, WIN_H, style, WS_EX_CONTROLPARENT, dpi);
                let _ = SetWindowPos(hwnd, None, 0, 0, win_w, win_h, SWP_NOMOVE | SWP_NOZORDER);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(hwnd, &mut ps);
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(mut st) = rc.try_borrow_mut()
                {
                    paint_settings(&mut st);
                }
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(st) = rc.try_borrow()
                {
                    let hdc = HDC(wparam.0 as *mut _);
                    let _ = SetBkColor(hdc, COLORREF(st.palette.subtle_bg.to_colorref()));
                    let _ = SetTextColor(hdc, COLORREF(st.palette.text_primary.to_colorref()));
                    return LRESULT(st.edit_brush.0 as isize);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_COMMAND => {
                let id = (wparam.0 & 0xFFFF) as isize;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                if id == ID_EDIT_FILTER && code == EN_CHANGE {
                    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                    if !ptr.is_null() {
                        let rc = Rc::from_raw(ptr);
                        let clone = rc.clone();
                        let _ = Rc::into_raw(rc);
                        let edit_filter = clone.try_borrow().ok().and_then(|st| {
                            (!st.suppress_edit_change).then_some(st.edit_filter)
                        });
                        if let Some(ef) = edit_filter {
                            let text = read_edit_text(ef);
                            if let Ok(mut st) = clone.try_borrow_mut() {
                                st.pack_filter = text;
                                st.lang_scroll = 0.0;
                                st.invalidate();
                            }
                        }
                    }
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xFFFF) as i16 as f32 / 120.0;
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(mut st) = rc.try_borrow_mut()
                {
                    match st.tab {
                        SettingsTab::Languages => {
                            let count = filtered_packs(&st.pack_filter).len() as f32;
                            let max_scroll = (count * LANG_ROW_H - 340.0).max(0.0);
                            st.lang_scroll = (st.lang_scroll - delta * LANG_ROW_H).clamp(0.0, max_scroll);
                            st.invalidate();
                        }
                        SettingsTab::History => {
                            let count = st.history.len() as f32;
                            let max_scroll = (count * HIST_ROW_H - 360.0).max(0.0);
                            st.hist_scroll = (st.hist_scroll - delta * HIST_ROW_H).clamp(0.0, max_scroll);
                            st.invalidate();
                        }
                        _ => {}
                    }
                }
                LRESULT(0)
            }
            WM_SIZE => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                if !ptr.is_null() {
                    let rc = Rc::from_raw(ptr);
                    let clone = rc.clone();
                    let _ = Rc::into_raw(rc);
                    if let Ok(st) = clone.try_borrow() {
                        let w = (lparam.0 & 0xFFFF) as u32;
                        let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
                        if let Some(rt) = st.rt.as_ref() && w > 0 && h > 0 {
                            let _ = rt.Resize(&D2D_SIZE_U { width: w, height: h });
                        }
                        st.invalidate();
                    }
                    sync_child_controls(&clone);
                }
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                if !ptr.is_null() {
                    let rc = Rc::from_raw(ptr);
                    let clone = rc.clone();
                    let _ = Rc::into_raw(rc);
                    let font_update = if let Ok(mut st) = clone.try_borrow_mut() {
                        let new_dpi = ((wparam.0 & 0xFFFF) as u32).max(96);
                        st.dpi = new_dpi;
                        if let Some(rt) = st.rt.as_ref() {
                            rt.SetDpi(st.dpi as f32, st.dpi as f32);
                        }
                        let new_font = create_edit_font(new_dpi);
                        let old_font = st.edit_font;
                        st.edit_font = new_font;
                        st.invalidate();
                        Some((
                            new_font,
                            old_font,
                            [st.edit_filter, st.edit_hotwords, st.edit_replacements],
                        ))
                    } else {
                        None
                    };
                    if let Some((new_font, old_font, edits)) = font_update {
                        for eh in edits {
                            if !eh.0.is_null() {
                                let _ = SendMessageW(eh, WM_SETFONT, Some(WPARAM(new_font.0 as usize)), Some(LPARAM(1)));
                            }
                        }
                        if !old_font.0.is_null() {
                            let _ = DeleteObject(old_font.into());
                        }
                    }
                    sync_child_controls(&clone);
                }
                LRESULT(0)
            }
            WM_SETTINGCHANGE => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                if !ptr.is_null() {
                    let rc = Rc::from_raw(ptr);
                    let clone = rc.clone();
                    let _ = Rc::into_raw(rc);
                    refresh_theme(&clone);
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(mut st) = rc.try_borrow_mut()
                {
                    if !st.tracking_mouse {
                        request_mouse_leave(hwnd);
                        st.tracking_mouse = true;
                    }
                    let (x, y) = dip_coords(lparam, st.dpi);
                    let next = hit_test(&st, x, y);
                    if next != st.hovered {
                        st.hovered = next;
                        st.invalidate();
                    }
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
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
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(mut st) = rc.try_borrow_mut()
                {
                    let (x, y) = dip_coords(lparam, st.dpi);
                    st.pressed = hit_test(&st, x, y);
                    st.invalidate();
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                if !ptr.is_null() {
                    let rc = Rc::from_raw(ptr);
                    let clone = rc.clone();
                    let _ = Rc::into_raw(rc);
                    let activated = if let Ok(mut st) = clone.try_borrow_mut() {
                        let (x, y) = dip_coords(lparam, st.dpi);
                        let released = hit_test(&st, x, y);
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
                        activate_control(&clone, id);
                    }
                }
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == TIMER_ANIM_ID => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(st) = rc.try_borrow()
                {
                    st.invalidate();
                }
                LRESULT(0)
            }
            WM_ACTIVATE if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(mut st) = rc.try_borrow_mut()
                    && st.capturing_hotkey
                {
                    st.capturing_hotkey = false;
                    Win32KeyboardHook::set_capture_channel(None);
                    let _ = HOTKEY_CAPTURE_RX.lock().map(|mut g| *g = None);
                    st.invalidate();
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_DROPFILES => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(st) = rc.try_borrow()
                {
                    let _ = st.action_tx.send(SettingsAction::DroppedAudio(
                        super::import::dropped_file_for(wparam, st.config.ui_language),
                    ));
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(st) = rc.try_borrow()
                {
                    let _ = st.action_tx.send(SettingsAction::MinimizedToTray);
                }
                LRESULT(0)
            }
            WM_NCDESTROY => {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<SettingsState>;
                if !ptr.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    let rc = Rc::from_raw(ptr);
                    let (edit_font, edit_brush) = {
                        let st = rc.borrow();
                        (st.edit_font, st.edit_brush)
                    };
                    if !edit_font.0.is_null() {
                        let _ = DeleteObject(edit_font.into());
                    }
                    if !edit_brush.0.is_null() {
                        let _ = DeleteObject(edit_brush.into());
                    }
                    drop(rc);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asr::catalog::EMBEDDED_PACK_ID;

    fn click_dip(hwnd: HWND, dpi: u32, x_dip: f32, y_dip: f32) {
        let scale = dpi.max(96) as f32 / 96.0;
        let x = (x_dip * scale).round() as i16 as u16 as usize;
        let y = (y_dip * scale).round() as i16 as u16 as usize;
        let lp = LPARAM(((y << 16) | x) as isize);
        unsafe {
            let _ = SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(lp));
            let _ = SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(0)), Some(lp));
        }
    }

    #[test]
    fn settings_window_switches_all_tabs_and_saves_dictionary_without_reentrancy_panic() {
        let (tx, rx) = unbounded();
        let cfg = UserConfig::default();
        let dict = DictionaryConfig {
            hotwords: vec!["TinyASR".into(), "Словоток".into()],
            ..Default::default()
        };
        let win = SettingsWindow::create(
            cfg.clone(),
            dict.clone(),
            vec![EMBEDDED_PACK_ID.into()],
            vec![
                (EMBEDDED_PACK_ID.into(), "ru".into()),
                (EMBEDDED_PACK_ID.into(), "en".into()),
            ],
            vec![HistoryItem {
                id: 1,
                text: "Тестовая запись.".into(),
                created_at_unix_ms: 1_700_000_000_000,
                language: Some("ru".into()),
            }],
            tx,
        )
        .expect("create settings window");

        // Bug 1 regression: show() previously borrowed Ref + borrow_mut() and aborted!
        win.show(&cfg);
        win.show_tab(&cfg, SettingsTab::Dictionary);
        win.show_tab(&cfg, SettingsTab::Languages);
        win.show_tab(&cfg, SettingsTab::History);
        win.show_tab(&cfg, SettingsTab::Dictation);

        let dpi = unsafe { GetDpiForWindow(win.hwnd()).max(96) };
        let tabs = segmented_rects(tab_bar_rect(), 4);
        assert!(ui_lang_pill_rect().bottom < tab_bar_rect().top);

        // Реальные Win32-клики по всем 4 вкладкам (включая «Словарь» -> WM_CTLCOLOREDIT)
        for tab_rect in [tabs[1], tabs[2], tabs[3], tabs[2]] {
            click_dip(
                win.hwnd(),
                dpi,
                (tab_rect.left + tab_rect.right) * 0.5,
                (tab_rect.top + tab_rect.bottom) * 0.5,
            );
        }

        // Обновление словаря, пакетов и истории + сообщения Win32
        win.set_dictionary(&dict, Some("ok".into()));
        win.set_installed_packs(
            vec![EMBEDDED_PACK_ID.into()],
            vec![(EMBEDDED_PACK_ID.into(), "ru".into())],
        );
        win.set_pack_download_progress("fr-de", 42);
        win.finish_pack_download("fr-de", None);

        unsafe {
            let _ = SendMessageW(win.hwnd(), WM_PAINT, Some(WPARAM(0)), Some(LPARAM(0)));
            let _ = SendMessageW(
                win.hwnd(),
                WM_SIZE,
                Some(WPARAM(0)),
                Some(LPARAM(((600usize << 16) | 600usize) as isize)),
            );
            let _ = SendMessageW(win.hwnd(), WM_SETTINGCHANGE, Some(WPARAM(0)), Some(LPARAM(0)));
            let _ = SendMessageW(
                win.hwnd(),
                WM_MOUSEWHEEL,
                Some(WPARAM((120i16 as u16 as usize) << 16)),
                Some(LPARAM(0)),
            );
        }

        // Клик по переключателю Context Biasing, бусту и кнопке «Сохранить словарь»
        let (card_top, _, seg_boost, _, _, _, _, _, btn_save) = t2_rects();
        click_dip(win.hwnd(), dpi, card_top.left + 40.0, card_top.top + 18.0);
        let b2 = segmented_rects(seg_boost, 3)[2];
        click_dip(
            win.hwnd(),
            dpi,
            (b2.left + b2.right) * 0.5,
            (b2.top + b2.bottom) * 0.5,
        );
        click_dip(
            win.hwnd(),
            dpi,
            (btn_save.left + btn_save.right) * 0.5,
            (btn_save.top + btn_save.bottom) * 0.5,
        );

        let mut saved_dict = None;
        while let Ok(act) = rx.try_recv() {
            if let SettingsAction::DictionaryUpdated(d) = act {
                saved_dict = Some(d);
            }
        }
        let saved = saved_dict.expect("DictionaryUpdated emitted");
        assert!(!saved.context_enabled);
        assert!((saved.context_score - 1.8).abs() < 1e-4);
        assert_eq!(saved.hotwords, vec!["TinyASR", "Словоток"]);

        // Switch across all 7 explicit UI languages and repaint without reentrancy panic.
        for lang in [
            UiLanguage::Ru,
            UiLanguage::En,
            UiLanguage::Uk,
            UiLanguage::De,
            UiLanguage::Fr,
            UiLanguage::Es,
            UiLanguage::Zh,
            UiLanguage::Auto,
        ] {
            win.set_ui_language(lang);
            unsafe {
                let _ = SendMessageW(win.hwnd(), WM_PAINT, Some(WPARAM(0)), Some(LPARAM(0)));
            }
        }
        win.hide();
    }
}
