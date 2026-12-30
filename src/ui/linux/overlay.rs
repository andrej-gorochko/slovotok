use std::cell::{Cell, RefCell};
use std::f64::consts::FRAC_PI_2;
use std::rc::Rc;

use crossbeam_channel::Sender;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, CssProvider, DrawingArea, Label, Orientation, Window, cairo, gdk,
    pango,
};

use crate::asr::catalog::lang_badge;
use crate::i18n::{UiLanguage, tr};
use crate::ui::linux::WakeHandle;
use crate::ui::theme::OverlayWaveState;

const OVERLAY_CSS: &str = r#"
window.slovotok-overlay {
    background-color: transparent;
}
.slovotok-overlay-pill {
    background-color: rgba(23, 26, 33, 0.94);
    border: 1.5px solid rgba(51, 199, 158, 0.78);
    border-radius: 28px;
    padding: 8px 16px;
}
.slovotok-overlay-pill.status-accent {
    border-color: rgba(102, 166, 250, 0.80);
}
.slovotok-overlay-pill.status-error {
    background-color: rgba(61, 20, 23, 0.94);
    border-color: rgba(230, 89, 89, 0.88);
}
.slovotok-overlay-text {
    color: rgba(242, 245, 250, 1.0);
    font-size: 13.5px;
    font-weight: 400;
}
.slovotok-overlay-hint {
    color: rgba(168, 179, 199, 0.96);
    font-size: 12.5px;
    font-weight: 500;
}
.slovotok-overlay-badge {
    background-color: rgba(51, 199, 158, 0.22);
    color: rgba(133, 240, 204, 1.0);
    border-radius: 6px;
    padding: 2px 7px;
    font-size: 11px;
    font-weight: 600;
}
.slovotok-overlay-btn-stop {
    background-color: rgba(41, 199, 148, 0.24);
    border: 1px solid rgba(77, 224, 176, 0.72);
    color: rgba(230, 252, 242, 1.0);
    border-radius: 8px;
    min-width: 26px;
    min-height: 26px;
    padding: 0 4px;
    font-size: 11px;
}
.slovotok-overlay-btn-stop:hover {
    background-color: rgba(41, 199, 148, 0.42);
}
.slovotok-overlay-btn-cancel {
    background-color: rgba(255, 255, 255, 0.08);
    border: 1px solid rgba(255, 255, 255, 0.16);
    color: rgba(235, 240, 247, 0.92);
    border-radius: 8px;
    min-width: 26px;
    min-height: 26px;
    padding: 0 4px;
    font-size: 12px;
}
.slovotok-overlay-btn-cancel:hover {
    background-color: rgba(235, 87, 87, 0.34);
    border-color: rgba(242, 115, 115, 0.72);
}
"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayAction {
    StopAndFinalize,
    Cancel,
}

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

pub struct OverlayWindow {
    window: Window,
    pill: GtkBox,
    wave_area: DrawingArea,
    text_label: Label,
    badge_label: Label,
    stop_btn: Button,
    cancel_btn: Button,
    wave: Rc<RefCell<OverlayWaveState>>,
    is_error: Rc<Cell<bool>>,
    model: OverlayModel,
    ui_lang: UiLanguage,
}

impl OverlayWindow {
    pub fn create(actions: Sender<OverlayAction>) -> Result<Self, String> {
        ensure_overlay_css();

        let window = Window::builder()
            .decorated(false)
            .resizable(false)
            .focusable(false)
            .can_focus(false)
            .default_width(480)
            .default_height(64)
            .title("Slovotok Overlay")
            .build();
        window.add_css_class("slovotok-overlay");

        let pill = GtkBox::new(Orientation::Horizontal, 12);
        pill.add_css_class("slovotok-overlay-pill");
        pill.set_valign(Align::Center);
        pill.set_halign(Align::Fill);

        let wave = Rc::new(RefCell::new(OverlayWaveState::default()));
        let is_error = Rc::new(Cell::new(false));
        let wave_area = DrawingArea::new();
        wave_area.set_content_width(52);
        wave_area.set_content_height(36);
        wave_area.set_valign(Align::Center);
        {
            let wave_draw = wave.clone();
            let err_draw = is_error.clone();
            wave_area.set_draw_func(move |_area, cr, width, height| {
                draw_wave(cr, width as f64, height as f64, &wave_draw.borrow(), err_draw.get());
            });
        }

        let text_label = Label::new(None);
        text_label.set_xalign(0.0);
        text_label.set_hexpand(true);
        text_label.set_wrap(true);
        text_label.set_wrap_mode(pango::WrapMode::WordChar);
        text_label.set_max_width_chars(56);
        text_label.set_lines(2);
        text_label.add_css_class("slovotok-overlay-hint");

        let badge_label = Label::new(Some("AUTO"));
        badge_label.set_valign(Align::Center);
        badge_label.add_css_class("slovotok-overlay-badge");

        let s = tr(UiLanguage::Auto);
        let stop_btn = Button::with_label("■");
        stop_btn.set_valign(Align::Center);
        stop_btn.set_focusable(false);
        stop_btn.set_can_focus(false);
        stop_btn.set_focus_on_click(false);
        stop_btn.set_tooltip_text(Some(s.ov_btn_stop_tooltip));
        stop_btn.add_css_class("slovotok-overlay-btn-stop");
        {
            let tx = actions.clone();
            stop_btn.connect_clicked(move |_| {
                let _ = tx.send(OverlayAction::StopAndFinalize);
                WakeHandle.post();
            });
        }

        let cancel_btn = Button::with_label("✕");
        cancel_btn.set_valign(Align::Center);
        cancel_btn.set_focusable(false);
        cancel_btn.set_can_focus(false);
        cancel_btn.set_focus_on_click(false);
        cancel_btn.set_tooltip_text(Some(s.ov_btn_cancel_tooltip));
        cancel_btn.add_css_class("slovotok-overlay-btn-cancel");
        {
            let tx = actions;
            cancel_btn.connect_clicked(move |_| {
                let _ = tx.send(OverlayAction::Cancel);
                WakeHandle.post();
            });
        }

        pill.append(&wave_area);
        pill.append(&text_label);
        pill.append(&badge_label);
        pill.append(&stop_btn);
        pill.append(&cancel_btn);

        window.set_child(Some(&pill));
        window.set_visible(false);

        Ok(Self {
            window,
            pill,
            wave_area,
            text_label,
            badge_label,
            stop_btn,
            cancel_btn,
            wave,
            is_error,
            model: OverlayModel::default(),
            ui_lang: UiLanguage::Auto,
        })
    }

    pub fn update(&mut self, model: OverlayModel) {
        if model.phase == OverlayPhase::Hidden {
            self.hide();
            return;
        }
        self.model = model;
        self.wave.borrow_mut().step(self.model.level_rms);
        self.render();
        if !self.window.is_visible() {
            self.window.present();
        }
    }

    pub fn hide(&mut self) {
        self.model.phase = OverlayPhase::Hidden;
        self.model.live_text.clear();
        self.model.level_rms = 0.0;
        self.wave.borrow_mut().reset();
        self.window.set_visible(false);
    }

    pub fn set_ui_language(&mut self, lang: UiLanguage) {
        self.ui_lang = lang;
        let s = tr(lang);
        self.stop_btn.set_tooltip_text(Some(s.ov_btn_stop_tooltip));
        self.cancel_btn.set_tooltip_text(Some(s.ov_btn_cancel_tooltip));
        if self.model.phase != OverlayPhase::Hidden {
            self.render();
        }
    }

    fn render(&self) {
        let s = tr(self.ui_lang);
        let status_message = matches!(
            self.model.phase,
            OverlayPhase::Notice(_) | OverlayPhase::Error(_)
        );
        let show_controls = matches!(
            self.model.phase,
            OverlayPhase::Starting | OverlayPhase::Listening
        );
        let compact = !self.model.show_live_text && !status_message;

        self.pill.remove_css_class("status-accent");
        self.pill.remove_css_class("status-error");
        match &self.model.phase {
            OverlayPhase::Error(_) => {
                self.pill.add_css_class("status-error");
                self.is_error.set(true);
            }
            OverlayPhase::Starting | OverlayPhase::Finalizing | OverlayPhase::Notice(_) => {
                self.pill.add_css_class("status-accent");
                self.is_error.set(false);
            }
            _ => {
                self.is_error.set(false);
            }
        }

        let display = match &self.model.phase {
            OverlayPhase::Error(msg) | OverlayPhase::Notice(msg) => tail_chars(msg, 120),
            OverlayPhase::Starting => s.ov_opening_mic.to_string(),
            OverlayPhase::Finalizing
                if !self.model.show_live_text || self.model.live_text.trim().is_empty() =>
            {
                s.ov_recognizing.to_string()
            }
            OverlayPhase::Listening if !self.model.show_live_text => s.ov_dictating.to_string(),
            _ if self.model.live_text.trim().is_empty() => s.ov_listening_hint.to_string(),
            _ => tail_chars(&self.model.live_text, 125),
        };

        let is_hint = self.model.live_text.trim().is_empty() && !status_message;
        self.text_label.set_text(&display);
        if is_hint {
            self.text_label.remove_css_class("slovotok-overlay-text");
            self.text_label.add_css_class("slovotok-overlay-hint");
        } else {
            self.text_label.remove_css_class("slovotok-overlay-hint");
            self.text_label.add_css_class("slovotok-overlay-text");
        }

        let show_badge = !status_message && !compact;
        self.badge_label.set_visible(show_badge);
        if show_badge {
            let badge = self
                .model
                .detected_language
                .as_deref()
                .map(lang_badge)
                .unwrap_or_else(|| "AUTO".to_string());
            self.badge_label.set_text(&badge);
        }

        self.stop_btn.set_visible(show_controls);
        self.cancel_btn.set_visible(show_controls);

        let (w, h) = if compact {
            (if show_controls { 280 } else { 240 }, 48)
        } else {
            (if show_controls { 540 } else { 480 }, 64)
        };
        self.window.set_default_size(w, h);
        self.wave_area.queue_draw();
    }
}

impl Drop for OverlayWindow {
    fn drop(&mut self) {
        self.window.destroy();
    }
}

fn ensure_overlay_css() {
    if let Some(display) = gdk::Display::default() {
        let provider = CssProvider::new();
        provider.load_from_string(OVERLAY_CSS);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn draw_wave(cr: &cairo::Context, width: f64, height: f64, wave: &OverlayWaveState, is_err: bool) {
    if is_err {
        cr.set_source_rgba(0.92, 0.38, 0.38, 0.95);
    } else {
        cr.set_source_rgba(0.25, 0.86, 0.68, 0.95);
    }

    let cy = height * 0.5;
    let max_bar_h = (height - 8.0).max(10.0);
    let bar_w = 4.0;
    let gap = 3.0;
    let total_w = 7.0 * bar_w + 6.0 * gap;
    let x0 = ((width - total_w) * 0.5).max(0.0);

    for (idx, &lvl) in wave.bars.iter().enumerate() {
        let bh = (5.0 + max_bar_h * lvl as f64).clamp(5.0, max_bar_h);
        let bx = x0 + (idx as f64) * (bar_w + gap);
        let by = cy - bh * 0.5;
        draw_rounded_rect(cr, bx, by, bar_w, bh, 2.0);
        let _ = cr.fill();
    }
}

fn draw_rounded_rect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let radius = r.min(w * 0.5).min(h * 0.5).max(0.0);
    cr.new_sub_path();
    cr.arc(x + w - radius, y + radius, radius, -FRAC_PI_2, 0.0);
    cr.arc(x + w - radius, y + h - radius, radius, 0.0, FRAC_PI_2);
    cr.arc(x + radius, y + h - radius, radius, FRAC_PI_2, std::f64::consts::PI);
    cr.arc(
        x + radius,
        y + radius,
        radius,
        std::f64::consts::PI,
        3.0 * FRAC_PI_2,
    );
    cr.close_path();
}

fn tail_chars(s: &str, max_chars: usize) -> String {
    let total = s.chars().count();
    if total <= max_chars {
        return s.to_string();
    }
    let skip = total.saturating_sub(max_chars.saturating_sub(3));
    let tail: String = s.chars().skip(skip).collect();
    if let Some(pos) = tail.find(' ')
        && pos < 16
    {
        return format!("...{}", tail[pos + 1..].trim_start());
    }
    format!("...{tail}")
}
