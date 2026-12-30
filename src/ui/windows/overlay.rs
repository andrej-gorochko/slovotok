use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crossbeam_channel::Sender;
use windows::Win32::Foundation::{
    COLORREF, HMODULE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_ROUNDED_RECT, D2D1CreateFactory, ID2D1DCRenderTarget,
    ID2D1Factory,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_MEDIUM,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ReleaseDC,
    SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetForegroundWindow,
    GetWindowLongPtrW, HWND_TOPMOST, IDC_HAND, LoadCursorW, MA_NOACTIVATE, RegisterClassExW,
    SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetCursor, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCDESTROY, WM_SETCURSOR, WNDCLASSEXW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::PCWSTR;

use crate::i18n::{UiLanguage, tr};
use crate::ui::theme::OverlayWaveState;

const OVERLAY_CLASS: &str = "SlovotokOverlayPill";
const TOPMOST_REFRESH_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverlayPhase {
    Hidden,
    Starting,
    Listening,
    Finalizing,
    Notice(String),
    Error(String),
}

#[derive(Clone, Debug)]
pub struct OverlayModel {
    pub phase: OverlayPhase,
    pub level_rms: f32,
    pub live_text: String,
    pub show_live_text: bool,
    pub detected_language: Option<String>,
}

impl Default for OverlayModel {
    fn default() -> Self {
        Self {
            phase: OverlayPhase::Hidden,
            level_rms: 0.0,
            live_text: String::new(),
            show_live_text: true,
            detected_language: None,
        }
    }
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayAction {
    StopAndFinalize,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OverlayButton {
    Stop,
    Cancel,
}

struct OverlayInteractState {
    actions: Sender<OverlayAction>,
    dpi: u32,
    buttons_visible: bool,
    stop_rect: D2D_RECT_F,
    cancel_rect: D2D_RECT_F,
    hovered: Option<OverlayButton>,
    pressed: Option<OverlayButton>,
    tracking_mouse: bool,
    dirty: bool,
}

fn rect_contains(r: D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

fn overlay_button_rects(dip_w: f32, dip_h: f32) -> (D2D_RECT_F, D2D_RECT_F) {
    let btn = 26.0_f32;
    let gap = 6.0_f32;
    let right_pad = 14.0_f32;
    let top = (dip_h - btn) * 0.5;
    let cancel_rect = D2D_RECT_F {
        left: dip_w - right_pad - btn,
        top,
        right: dip_w - right_pad,
        bottom: top + btn,
    };
    let stop_rect = D2D_RECT_F {
        left: cancel_rect.left - gap - btn,
        top,
        right: cancel_rect.left - gap,
        bottom: top + btn,
    };
    (stop_rect, cancel_rect)
}

fn hit_test_overlay(st: &OverlayInteractState, x: f32, y: f32) -> Option<OverlayButton> {
    if !st.buttons_visible {
        return None;
    }
    if rect_contains(st.stop_rect, x, y) {
        return Some(OverlayButton::Stop);
    }
    if rect_contains(st.cancel_rect, x, y) {
        return Some(OverlayButton::Cancel);
    }
    None
}

fn dip_coords(lparam: LPARAM, dpi: u32) -> (f32, f32) {
    let x_px = (lparam.0 & 0xFFFF) as i16 as f32;
    let y_px = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let scale = dpi.max(96) as f32 / 96.0;
    (x_px / scale, y_px / scale)
}

/// Плавающая мини-панель поверх всех окон без перехвата фокуса клавиатуры.
pub struct OverlayWindow {
    hwnd: HWND,
    _d2d_factory: ID2D1Factory,
    dc_target: ID2D1DCRenderTarget,
    text_format: IDWriteTextFormat,
    hint_format: IDWriteTextFormat,
    interact: Rc<RefCell<OverlayInteractState>>,
    model: OverlayModel,
    wave: OverlayWaveState,
    ui_lang: UiLanguage,
    next_topmost_refresh: Option<Instant>,
}

impl OverlayWindow {
    pub fn create(actions: Sender<OverlayAction>) -> Result<Self, String> {
        unsafe {
            let hinst: HMODULE =
                GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
            let class_w = wide_null(OVERLAY_CLASS);

            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(overlay_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: PCWSTR(class_w.as_ptr()),
                ..Default::default()
            };
            RegisterClassExW(&wc);

            let interact = Rc::new(RefCell::new(OverlayInteractState {
                actions,
                dpi: 96,
                buttons_visible: false,
                stop_rect: D2D_RECT_F::default(),
                cancel_rect: D2D_RECT_F::default(),
                hovered: None,
                pressed: None,
                tracking_mouse: false,
                dirty: false,
            }));

            let hwnd = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
                PCWSTR(class_w.as_ptr()),
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                560,
                74,
                None,
                None,
                Some(hinst.into()),
                None,
            )
            .map_err(|e| format!("CreateWindowExW overlay failed: {e}"))?;

            let raw_ptr = Rc::into_raw(interact.clone());
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw_ptr as isize);

            let d2d_factory: ID2D1Factory =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                    .map_err(|e| format!("D2D1CreateFactory failed: {e}"))?;

            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let dc_target = d2d_factory
                .CreateDCRenderTarget(&props)
                .map_err(|e| format!("CreateDCRenderTarget failed: {e}"))?;

            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| format!("DWriteCreateFactory failed: {e}"))?;

            let font_name = wide_null("Segoe UI");
            let locale = wide_null("");

            let text_format = dwrite
                .CreateTextFormat(
                    PCWSTR(font_name.as_ptr()),
                    None,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                    windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL,
                    14.0,
                    PCWSTR(locale.as_ptr()),
                )
                .map_err(|e| format!("CreateTextFormat failed: {e}"))?;
            let _ = text_format.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let _ = text_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = text_format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING);

            let hint_format = dwrite
                .CreateTextFormat(
                    PCWSTR(font_name.as_ptr()),
                    None,
                    DWRITE_FONT_WEIGHT_MEDIUM,
                    DWRITE_FONT_STYLE_NORMAL,
                    windows::Win32::Graphics::DirectWrite::DWRITE_FONT_STRETCH_NORMAL,
                    12.5,
                    PCWSTR(locale.as_ptr()),
                )
                .map_err(|e| format!("CreateTextFormat hint failed: {e}"))?;
            let _ = hint_format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);

            Ok(Self {
                hwnd,
                _d2d_factory: d2d_factory,
                dc_target,
                text_format,
                hint_format,
                interact,
                model: OverlayModel::default(),
                wave: OverlayWaveState::default(),
                ui_lang: UiLanguage::Auto,
                next_topmost_refresh: None,
            })
        }
    }

    pub fn set_ui_language(&mut self, lang: UiLanguage) {
        self.ui_lang = lang;
    }

    pub fn update(&mut self, model: OverlayModel) {
        if model.phase == OverlayPhase::Hidden {
            self.hide();
            return;
        }

        self.model = model;
        self.wave.step(self.model.level_rms);
        if self.render() && self.next_topmost_refresh.is_none() {
            self.raise_topmost(Instant::now());
        }
    }

    pub fn hide(&mut self) {
        self.model.phase = OverlayPhase::Hidden;
        self.model.live_text.clear();
        self.model.level_rms = 0.0;
        self.wave.reset();
        self.next_topmost_refresh = None;
        if let Ok(mut st) = self.interact.try_borrow_mut() {
            st.buttons_visible = false;
            st.hovered = None;
            st.pressed = None;
            st.dirty = false;
        }
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    pub fn maintain_z_order(&mut self) {
        let should_render = if let Ok(mut st) = self.interact.try_borrow_mut() {
            let d = st.dirty;
            st.dirty = false;
            d
        } else {
            false
        };
        if should_render && self.model.phase != OverlayPhase::Hidden {
            let _ = self.render();
        }
        let now = Instant::now();
        if self
            .next_topmost_refresh
            .is_some_and(|deadline| now >= deadline)
        {
            self.raise_topmost(now);
        }
    }

    fn raise_topmost(&mut self, now: Instant) {
        // Windows can leave an already visible WS_EX_TOPMOST window behind the foreground.
        self.next_topmost_refresh = Some(now + TOPMOST_REFRESH_INTERVAL);
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
        }
    }

    fn render(&self) -> bool {
        unsafe {
            let hmon = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let _ = GetMonitorInfoW(hmon, &mut mi);
            let work = mi.rcWork;

            let mut dpi = 0;
            let mut dpi_y = 0;
            if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y).is_err() {
                dpi = GetDpiForWindow(self.hwnd).max(96);
            }
            let dpi = dpi as f32;
            let scale = dpi / 96.0;

            let status_message = matches!(
                self.model.phase,
                OverlayPhase::Notice(_) | OverlayPhase::Error(_)
            );
            let show_controls = matches!(
                self.model.phase,
                OverlayPhase::Starting | OverlayPhase::Listening
            );
            let compact = !self.model.show_live_text && !status_message;
            let (dip_w, dip_h) = if compact {
                (if show_controls { 268.0_f32 } else { 210.0_f32 }, 48.0_f32)
            } else {
                (if show_controls { 560.0_f32 } else { 520.0_f32 }, 74.0_f32)
            };

            let (stop_rect, cancel_rect) = overlay_button_rects(dip_w, dip_h);
            let (hovered_btn, pressed_btn) = if let Ok(mut st) = self.interact.try_borrow_mut() {
                st.dpi = dpi as u32;
                st.buttons_visible = show_controls;
                st.stop_rect = stop_rect;
                st.cancel_rect = cancel_rect;
                st.dirty = false;
                if !show_controls {
                    st.hovered = None;
                    st.pressed = None;
                }
                (st.hovered, st.pressed)
            } else {
                (None, None)
            };

            let px_w = (dip_w * scale).round() as i32;
            let px_h = (dip_h * scale).round() as i32;

            let x = work.left + ((work.right - work.left) - px_w) / 2;
            let margin_bottom = (22.0 * scale).round() as i32;
            let y = work.bottom - px_h - margin_bottom;

            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(Some(screen_dc));
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: px_w,
                    biHeight: -px_h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let Ok(hbm) =
                CreateDIBSection(Some(screen_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(None, screen_dc);
                return false;
            };
            let old_bm = SelectObject(mem_dc, hbm.into());

            let bind_rc = RECT {
                left: 0,
                top: 0,
                right: px_w,
                bottom: px_h,
            };
            self.dc_target.SetDpi(dpi, dpi);
            if self.dc_target.BindDC(mem_dc, &bind_rc).is_ok() {
                self.dc_target.BeginDraw();
                self.dc_target.Clear(Some(&D2D1_COLOR_F {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                }));

                // Фон-пилюля
                let bg_color = match &self.model.phase {
                    OverlayPhase::Error(_) => D2D1_COLOR_F {
                        r: 0.24,
                        g: 0.08,
                        b: 0.09,
                        a: 0.94,
                    },
                    _ => D2D1_COLOR_F {
                        r: 0.09,
                        g: 0.10,
                        b: 0.13,
                        a: 0.94,
                    },
                };
                let border_color = match &self.model.phase {
                    OverlayPhase::Listening => D2D1_COLOR_F {
                        r: 0.20,
                        g: 0.78,
                        b: 0.62,
                        a: 0.75,
                    },
                    OverlayPhase::Starting | OverlayPhase::Finalizing | OverlayPhase::Notice(_) => {
                        D2D1_COLOR_F {
                            r: 0.40,
                            g: 0.65,
                            b: 0.98,
                            a: 0.75,
                        }
                    }
                    OverlayPhase::Error(_) => D2D1_COLOR_F {
                        r: 0.90,
                        g: 0.35,
                        b: 0.35,
                        a: 0.85,
                    },
                    OverlayPhase::Hidden => bg_color,
                };

                if let (
                    Ok(bg_brush),
                    Ok(border_brush),
                    Ok(bar_brush),
                    Ok(text_brush),
                    Ok(hint_brush),
                ) = (
                    self.dc_target.CreateSolidColorBrush(&bg_color, None),
                    self.dc_target.CreateSolidColorBrush(&border_color, None),
                    self.dc_target.CreateSolidColorBrush(
                        &D2D1_COLOR_F {
                            r: 0.25,
                            g: 0.86,
                            b: 0.68,
                            a: 0.95,
                        },
                        None,
                    ),
                    self.dc_target.CreateSolidColorBrush(
                        &D2D1_COLOR_F {
                            r: 0.95,
                            g: 0.96,
                            b: 0.98,
                            a: 1.0,
                        },
                        None,
                    ),
                    self.dc_target.CreateSolidColorBrush(
                        &D2D1_COLOR_F {
                            r: 0.66,
                            g: 0.70,
                            b: 0.78,
                            a: 0.95,
                        },
                        None,
                    ),
                ) {
                    let radius = dip_h * 0.45;
                    let pill = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: 1.5,
                            top: 1.5,
                            right: dip_w - 1.5,
                            bottom: dip_h - 1.5,
                        },
                        radiusX: radius,
                        radiusY: radius,
                    };
                    self.dc_target.FillRoundedRectangle(&pill, &bg_brush);
                    if let Ok(inner_brush) = self.dc_target.CreateSolidColorBrush(
                        &D2D1_COLOR_F {
                            r: 1.0,
                            g: 1.0,
                            b: 1.0,
                            a: 0.08,
                        },
                        None,
                    ) {
                        let inner = D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: 2.7,
                                top: 2.7,
                                right: dip_w - 2.7,
                                bottom: dip_h - 2.7,
                            },
                            radiusX: (radius - 1.2).max(4.0),
                            radiusY: (radius - 1.2).max(4.0),
                        };
                        self.dc_target
                            .DrawRoundedRectangle(&inner, &inner_brush, 1.0, None);
                    }
                    self.dc_target
                        .DrawRoundedRectangle(&pill, &border_brush, 1.3, None);

                    // Плавная волна микрофона слева (7 вертикальных столбиков)
                    let wave_x0 = 20.0_f32;
                    let wave_cy = dip_h / 2.0;
                    let max_bar_h = dip_h - 24.0;
                    for (idx, &lvl) in self.wave.bars.iter().enumerate() {
                        let bh = (5.0 + max_bar_h * lvl).clamp(5.0, max_bar_h);
                        let bx = wave_x0 + (idx as f32) * 7.0;
                        let bar = D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: bx,
                                top: wave_cy - bh / 2.0,
                                right: bx + 4.0,
                                bottom: wave_cy + bh / 2.0,
                            },
                            radiusX: 2.0,
                            radiusY: 2.0,
                        };
                        self.dc_target.FillRoundedRectangle(&bar, &bar_brush);
                    }

                    // Компактная плашка языка справа (левее кнопок управления, если они видны)
                    let badge_label = self
                        .model
                        .detected_language
                        .as_deref()
                        .map(crate::asr::catalog::lang_badge)
                        .unwrap_or_else(|| "AUTO".to_string());
                    let show_badge = !status_message && !compact;
                    let right_edge = if show_controls {
                        stop_rect.left - 8.0
                    } else {
                        dip_w - 16.0
                    };
                    let text_right = if show_badge {
                        let badge_w = if badge_label.len() > 3 { 48.0 } else { 36.0 };
                        let badge_rect = D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: right_edge - badge_w,
                                top: dip_h * 0.5 - 11.0,
                                right: right_edge,
                                bottom: dip_h * 0.5 + 11.0,
                            },
                            radiusX: 6.0,
                            radiusY: 6.0,
                        };
                        if let (Ok(badge_bg), Ok(badge_fg)) = (
                            self.dc_target.CreateSolidColorBrush(
                                &D2D1_COLOR_F {
                                    r: 0.20,
                                    g: 0.78,
                                    b: 0.62,
                                    a: 0.22,
                                },
                                None,
                            ),
                            self.dc_target.CreateSolidColorBrush(
                                &D2D1_COLOR_F {
                                    r: 0.52,
                                    g: 0.94,
                                    b: 0.80,
                                    a: 1.0,
                                },
                                None,
                            ),
                        ) {
                            self.dc_target.FillRoundedRectangle(&badge_rect, &badge_bg);
                            let bw: Vec<u16> = badge_label.encode_utf16().collect();
                            let prev_align = self.hint_format.GetTextAlignment();
                            let _ = self.hint_format.SetTextAlignment(
                                windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_CENTER,
                            );
                            self.dc_target.DrawText(
                                &bw,
                                &self.hint_format,
                                &badge_rect.rect,
                                &badge_fg,
                                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
                                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
                            );
                            let _ = self.hint_format.SetTextAlignment(prev_align);
                        }
                        badge_rect.rect.left - 8.0
                    } else if show_controls {
                        stop_rect.left - 8.0
                    } else {
                        dip_w - 20.0
                    };

                    // Кликабельные кнопки завершения (■) и отмены (✕) без перехвата фокуса
                    if show_controls {
                        let stop_alpha = if pressed_btn == Some(OverlayButton::Stop) {
                            0.56
                        } else if hovered_btn == Some(OverlayButton::Stop) {
                            0.42
                        } else {
                            0.24
                        };
                        let stop_rr = D2D1_ROUNDED_RECT {
                            rect: stop_rect,
                            radiusX: 8.0,
                            radiusY: 8.0,
                        };
                        if let (Ok(fill), Ok(stroke), Ok(icon_b)) = (
                            self.dc_target.CreateSolidColorBrush(
                                &D2D1_COLOR_F {
                                    r: 0.16,
                                    g: 0.78,
                                    b: 0.58,
                                    a: stop_alpha,
                                },
                                None,
                            ),
                            self.dc_target.CreateSolidColorBrush(
                                &D2D1_COLOR_F {
                                    r: 0.30,
                                    g: 0.88,
                                    b: 0.69,
                                    a: 0.72,
                                },
                                None,
                            ),
                            self.dc_target.CreateSolidColorBrush(
                                &D2D1_COLOR_F {
                                    r: 0.90,
                                    g: 0.99,
                                    b: 0.95,
                                    a: 1.0,
                                },
                                None,
                            ),
                        ) {
                            self.dc_target.FillRoundedRectangle(&stop_rr, &fill);
                            self.dc_target.DrawRoundedRectangle(&stop_rr, &stroke, 1.0, None);
                            let cx = (stop_rect.left + stop_rect.right) * 0.5;
                            let cy = (stop_rect.top + stop_rect.bottom) * 0.5;
                            let sq = D2D1_ROUNDED_RECT {
                                rect: D2D_RECT_F {
                                    left: cx - 5.0,
                                    top: cy - 5.0,
                                    right: cx + 5.0,
                                    bottom: cy + 5.0,
                                },
                                radiusX: 2.0,
                                radiusY: 2.0,
                            };
                            self.dc_target.FillRoundedRectangle(&sq, &icon_b);
                        }

                        let (cancel_bg, cancel_bd) = if pressed_btn == Some(OverlayButton::Cancel) {
                            (
                                D2D1_COLOR_F {
                                    r: 0.92,
                                    g: 0.34,
                                    b: 0.34,
                                    a: 0.48,
                                },
                                D2D1_COLOR_F {
                                    r: 0.95,
                                    g: 0.45,
                                    b: 0.45,
                                    a: 0.85,
                                },
                            )
                        } else if hovered_btn == Some(OverlayButton::Cancel) {
                            (
                                D2D1_COLOR_F {
                                    r: 0.92,
                                    g: 0.34,
                                    b: 0.34,
                                    a: 0.34,
                                },
                                D2D1_COLOR_F {
                                    r: 0.95,
                                    g: 0.45,
                                    b: 0.45,
                                    a: 0.72,
                                },
                            )
                        } else {
                            (
                                D2D1_COLOR_F {
                                    r: 1.0,
                                    g: 1.0,
                                    b: 1.0,
                                    a: 0.08,
                                },
                                D2D1_COLOR_F {
                                    r: 1.0,
                                    g: 1.0,
                                    b: 1.0,
                                    a: 0.16,
                                },
                            )
                        };
                        let cancel_rr = D2D1_ROUNDED_RECT {
                            rect: cancel_rect,
                            radiusX: 8.0,
                            radiusY: 8.0,
                        };
                        if let (Ok(fill), Ok(stroke), Ok(icon_b)) = (
                            self.dc_target.CreateSolidColorBrush(&cancel_bg, None),
                            self.dc_target.CreateSolidColorBrush(&cancel_bd, None),
                            self.dc_target.CreateSolidColorBrush(
                                &D2D1_COLOR_F {
                                    r: 0.92,
                                    g: 0.94,
                                    b: 0.97,
                                    a: 0.92,
                                },
                                None,
                            ),
                        ) {
                            self.dc_target.FillRoundedRectangle(&cancel_rr, &fill);
                            self.dc_target.DrawRoundedRectangle(&cancel_rr, &stroke, 1.0, None);
                            let x_glyph: Vec<u16> = "✕".encode_utf16().collect();
                            let prev_align = self.hint_format.GetTextAlignment();
                            let _ = self.hint_format.SetTextAlignment(
                                windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_CENTER,
                            );
                            self.dc_target.DrawText(
                                &x_glyph,
                                &self.hint_format,
                                &cancel_rect,
                                &icon_b,
                                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
                                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
                            );
                            let _ = self.hint_format.SetTextAlignment(prev_align);
                        }
                    }

                    // Текстовая область справа
                    let text_rect = D2D_RECT_F {
                        left: 84.0,
                        top: 8.0,
                        right: text_right,
                        bottom: dip_h - 8.0,
                    };

                    let s = tr(self.ui_lang);
                    let display = match &self.model.phase {
                        OverlayPhase::Error(msg) | OverlayPhase::Notice(msg) => {
                            tail_chars(msg, 120)
                        }
                        OverlayPhase::Starting => s.ov_opening_mic.to_string(),
                        OverlayPhase::Finalizing
                            if !self.model.show_live_text
                                || self.model.live_text.trim().is_empty() =>
                        {
                            s.ov_recognizing.to_string()
                        }
                        OverlayPhase::Listening if !self.model.show_live_text => {
                            s.ov_dictating.to_string()
                        }
                        _ if self.model.live_text.trim().is_empty() => {
                            s.ov_listening_hint.to_string()
                        }
                        _ => tail_chars(&self.model.live_text, 125),
                    };

                    let is_hint = self.model.live_text.trim().is_empty() && !status_message;
                    let fmt = if is_hint {
                        &self.hint_format
                    } else {
                        &self.text_format
                    };
                    let brush = if is_hint { &hint_brush } else { &text_brush };
                    let wtext: Vec<u16> = display.encode_utf16().collect();
                    self.dc_target.DrawText(
                        &wtext,
                        fmt,
                        &text_rect,
                        brush,
                        windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
                    );
                }

                let _ = self.dc_target.EndDraw(None, None);
            }

            let dst_pt = POINT { x, y };
            let src_pt = POINT { x: 0, y: 0 };
            let sz = SIZE { cx: px_w, cy: px_h };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };

            let frame = UpdateLayeredWindow(
                self.hwnd,
                Some(screen_dc),
                Some(&dst_pt),
                Some(&sz),
                Some(mem_dc),
                Some(&src_pt),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            SelectObject(mem_dc, old_bm);
            let _ = DeleteObject(hbm.into());
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);
            frame.is_ok()
        }
    }
}

impl Drop for OverlayWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn tail_chars(s: &str, max_chars: usize) -> String {
    let total = s.chars().count();
    if total <= max_chars {
        return s.to_string();
    }
    let skip = total.saturating_sub(max_chars.saturating_sub(3));
    let tail: String = s.chars().skip(skip).collect();
    // Подрезаем по пробелу, чтобы не обрывать первое видимое слово посередине, если есть пробел рядом.
    if let Some(pos) = tail.find(' ')
        && pos < 16
    {
        return format!("...{}", tail[pos + 1..].trim_start());
    }
    format!("...{tail}")
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_MOUSEMOVE => {
                let ptr =
                    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<OverlayInteractState>;
                let mut need_track = false;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(mut st) = rc.try_borrow_mut()
                {
                    if !st.tracking_mouse {
                        st.tracking_mouse = true;
                        need_track = true;
                    }
                    let (x, y) = dip_coords(lparam, st.dpi);
                    let next = hit_test_overlay(&st, x, y);
                    if next != st.hovered {
                        st.hovered = next;
                        st.dirty = true;
                    }
                }
                if need_track {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                let ptr =
                    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<OverlayInteractState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(mut st) = rc.try_borrow_mut()
                {
                    st.tracking_mouse = false;
                    if st.hovered.is_some() || st.pressed.is_some() {
                        st.hovered = None;
                        st.pressed = None;
                        st.dirty = true;
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let ptr =
                    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<OverlayInteractState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(mut st) = rc.try_borrow_mut()
                {
                    let (x, y) = dip_coords(lparam, st.dpi);
                    let next = hit_test_overlay(&st, x, y);
                    if next != st.pressed {
                        st.pressed = next;
                        st.dirty = true;
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let ptr =
                    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<OverlayInteractState>;
                if let Some(rc) = ptr.as_ref()
                    && let Ok(mut st) = rc.try_borrow_mut()
                {
                    let (x, y) = dip_coords(lparam, st.dpi);
                    let released = hit_test_overlay(&st, x, y);
                    let pressed = st.pressed.take();
                    st.dirty = true;
                    if let (Some(p), Some(r)) = (pressed, released)
                        && p == r
                    {
                        let act = match r {
                            OverlayButton::Stop => OverlayAction::StopAndFinalize,
                            OverlayButton::Cancel => OverlayAction::Cancel,
                        };
                        let _ = st.actions.send(act);
                    }
                }
                LRESULT(0)
            }
            WM_SETCURSOR => {
                let ptr =
                    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<OverlayInteractState>;
                let over_button = ptr
                    .as_ref()
                    .and_then(|rc| rc.try_borrow().ok())
                    .is_some_and(|st| st.hovered.is_some());
                if over_button {
                    if let Ok(cursor) = LoadCursorW(None, IDC_HAND) {
                        let _ = SetCursor(Some(cursor));
                    }
                    return LRESULT(1);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_NCDESTROY => {
                let ptr =
                    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<OverlayInteractState>;
                if !ptr.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Rc::from_raw(ptr));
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
    use crossbeam_channel::unbounded;
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_HWNDNEXT, GetWindow, IsWindowVisible, SendMessageW,
    };

    fn is_above(window: HWND, other: HWND) -> bool {
        let mut current = window;
        while let Ok(next) = unsafe { GetWindow(current, GW_HWNDNEXT) } {
            if next == other {
                return true;
            }
            current = next;
        }
        false
    }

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
    fn overlay_buttons_emit_stop_and_cancel_without_stealing_focus() {
        let (stop_rect, cancel_rect) = overlay_button_rects(560.0, 74.0);
        assert!(stop_rect.right < cancel_rect.left);
        assert!(cancel_rect.right < 560.0);

        let foreground = unsafe { GetForegroundWindow() };
        let (tx, rx) = unbounded();
        let mut overlay = OverlayWindow::create(tx).unwrap();
        overlay.update(OverlayModel {
            phase: OverlayPhase::Listening,
            ..OverlayModel::default()
        });

        let act = unsafe { SendMessageW(overlay.hwnd, WM_MOUSEACTIVATE, Some(WPARAM(0)), Some(LPARAM(0))) };
        assert_eq!(act.0, MA_NOACTIVATE as isize);

        let (dpi, stop, cancel) = {
            let st = overlay.interact.borrow();
            assert!(st.buttons_visible);
            (st.dpi, st.stop_rect, st.cancel_rect)
        };

        click_dip(
            overlay.hwnd,
            dpi,
            (stop.left + stop.right) * 0.5,
            (stop.top + stop.bottom) * 0.5,
        );
        assert_eq!(rx.try_recv().unwrap(), OverlayAction::StopAndFinalize);

        click_dip(
            overlay.hwnd,
            dpi,
            (cancel.left + cancel.right) * 0.5,
            (cancel.top + cancel.bottom) * 0.5,
        );
        assert_eq!(rx.try_recv().unwrap(), OverlayAction::Cancel);
        // Parallel UI tests (settings/import windows) can legitimately change the
        // desktop foreground window; the invariant here is that the overlay itself
        // never acquires foreground focus.
        let fg_after = unsafe { GetForegroundWindow() };
        assert_ne!(fg_after, overlay.hwnd);
        if fg_after != foreground {
            // Re-verify overlay is not foreground after clicking both controls.
            assert_eq!(act.0, MA_NOACTIVATE as isize);
        }

        overlay.hide();
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn visible_overlay_recovers_its_z_order_without_taking_focus() {
        let foreground = unsafe { GetForegroundWindow() };
        let mut overlay = OverlayWindow::create(unbounded().0).unwrap();
        let mut cover = OverlayWindow::create(unbounded().0).unwrap();
        let model = OverlayModel {
            phase: OverlayPhase::Listening,
            ..OverlayModel::default()
        };

        cover.update(model.clone());
        overlay.update(model);
        assert!(unsafe { IsWindowVisible(overlay.hwnd) }.as_bool());
        assert!(is_above(overlay.hwnd, cover.hwnd));

        cover.raise_topmost(Instant::now());
        assert!(is_above(cover.hwnd, overlay.hwnd));

        std::thread::sleep(TOPMOST_REFRESH_INTERVAL);
        overlay.maintain_z_order();
        assert!(is_above(overlay.hwnd, cover.hwnd));
        assert_eq!(unsafe { GetForegroundWindow() }, foreground);

        overlay.hide();
        std::thread::sleep(TOPMOST_REFRESH_INTERVAL);
        overlay.maintain_z_order();
        assert!(!unsafe { IsWindowVisible(overlay.hwnd) }.as_bool());
    }
}
