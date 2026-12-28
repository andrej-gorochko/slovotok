#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditDiff {
    pub backspaces: usize,
    pub insert: String,
}

/// Вычисляет минимальную замену хвоста строки `previous -> next` по символам Unicode.
pub fn compute_edit_diff(previous: &str, next: &str) -> EditDiff {
    let mut prev_chars = previous.chars();
    let mut next_chars = next.chars();
    let mut common_bytes = 0usize;
    loop {
        match (prev_chars.next(), next_chars.next()) {
            (Some(a), Some(b)) if a == b => {
                common_bytes += a.len_utf8();
            }
            _ => break,
        }
    }
    let backspaces = previous[common_bytes..].chars().count();
    let insert = next[common_bytes..].to_string();
    EditDiff { backspaces, insert }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveFinishOutcome {
    EmptySkipped,
    Completed,
    FallbackToClipboard,
    Failed(String),
}

#[cfg(target_os = "windows")]
mod imp {
    use std::mem::size_of;
    use std::thread;
    use std::time::{Duration, Instant};

    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        KEYEVENTF_UNICODE, SendInput, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN,
    };

    use super::{LiveFinishOutcome, compute_edit_diff};
    use crate::clipboard::paste::{WindowTarget, current_target};

    const PARTIAL_THROTTLE: Duration = Duration::from_millis(120);
    const MAX_MODIFIER_WAIT: Duration = Duration::from_millis(450);

    fn is_vk_down(vk: VIRTUAL_KEY) -> bool {
        unsafe { (GetAsyncKeyState(i32::from(vk.0)) as u16) & 0x8000 != 0 }
    }

    fn any_shortcut_modifier_held() -> bool {
        is_vk_down(VK_CONTROL)
            || is_vk_down(VK_MENU)
            || is_vk_down(VK_LWIN)
            || is_vk_down(VK_RWIN)
    }

    fn key_vk_input(vk: VIRTUAL_KEY, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: if up {
                        KEYEVENTF_KEYUP
                    } else {
                        Default::default()
                    },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn unicode_input(unit: u16, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: unit,
                    dwFlags: if up {
                        KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
                    } else {
                        KEYEVENTF_UNICODE
                    },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn send_inputs(inputs: &[INPUT]) -> Result<(), String> {
        if inputs.is_empty() {
            return Ok(());
        }
        // Отправляем батчами, чтобы не упираться в лимиты очереди ввода.
        for chunk in inputs.chunks(64) {
            let sent = unsafe { SendInput(chunk, size_of::<INPUT>() as i32) } as usize;
            if sent < chunk.len() {
                // Доотпускаем клавишу, если отправлен только key-down.
                if sent % 2 == 1 {
                    let release = [chunk[sent]];
                    let _ = unsafe { SendInput(&release, size_of::<INPUT>() as i32) };
                }
                return Err("Windows не приняла часть ввода при живой печати.".into());
            }
        }
        Ok(())
    }

    fn send_diff(backspaces: usize, insert: &str) -> Result<(), String> {
        let mut inputs = Vec::with_capacity(backspaces * 2 + insert.len() * 2);
        for _ in 0..backspaces {
            inputs.push(key_vk_input(VK_BACK, false));
            inputs.push(key_vk_input(VK_BACK, true));
        }
        for unit in insert.encode_utf16() {
            if unit == b'\r' as u16 {
                continue;
            }
            if unit == b'\n' as u16 {
                inputs.push(unicode_input(b'\r' as u16, false));
                inputs.push(unicode_input(b'\r' as u16, true));
                continue;
            }
            inputs.push(unicode_input(unit, false));
            inputs.push(unicode_input(unit, true));
        }
        send_inputs(&inputs)
    }

    /// Инкрементальный ввод распознаваемого текста прямо в целевое окно через `SendInput`.
    pub struct LiveTyper {
        target: Option<WindowTarget>,
        typed: String,
        last_emit: Option<Instant>,
        focus_lost: bool,
    }

    impl LiveTyper {
        pub fn new(target: Option<WindowTarget>) -> Self {
            Self {
                target,
                typed: String::new(),
                last_emit: None,
                focus_lost: target.is_none(),
            }
        }

        pub fn typed_any(&self) -> bool {
            !self.typed.is_empty()
        }

        pub fn apply_partial(&mut self, next_text: &str) {
            if self.focus_lost || next_text == self.typed {
                return;
            }
            if current_target() != self.target {
                self.focus_lost = true;
                return;
            }
            if any_shortcut_modifier_held() {
                // Не отправляем VK_BACK/Unicode, пока физически зажат Ctrl/Alt/Win (Push-to-Talk).
                return;
            }
            let now = Instant::now();
            if self
                .last_emit
                .is_some_and(|prev| now.duration_since(prev) < PARTIAL_THROTTLE)
            {
                return;
            }
            let diff = compute_edit_diff(&self.typed, next_text);
            if diff.backspaces == 0 && diff.insert.is_empty() {
                return;
            }
            if send_diff(diff.backspaces, &diff.insert).is_ok() {
                self.typed = next_text.to_string();
                self.last_emit = Some(now);
            } else {
                self.focus_lost = true;
            }
        }

        pub fn finish(&mut self, final_text: &str) -> LiveFinishOutcome {
            if final_text.trim().is_empty() && self.typed.is_empty() {
                return LiveFinishOutcome::EmptySkipped;
            }
            if self.focus_lost || self.typed.is_empty() {
                return LiveFinishOutcome::FallbackToClipboard;
            }
            let deadline = Instant::now() + MAX_MODIFIER_WAIT;
            while any_shortcut_modifier_held() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(12));
            }
            if any_shortcut_modifier_held() || current_target() != self.target {
                return if self.typed.is_empty() {
                    LiveFinishOutcome::FallbackToClipboard
                } else {
                    LiveFinishOutcome::Failed(
                        "Фокус окна изменился. Итоговая фраза сохранена в истории.".into(),
                    )
                };
            }
            let diff = compute_edit_diff(&self.typed, final_text);
            if diff.backspaces == 0 && diff.insert.is_empty() {
                return LiveFinishOutcome::Completed;
            }
            match send_diff(diff.backspaces, &diff.insert) {
                Ok(()) => {
                    self.typed = final_text.to_string();
                    LiveFinishOutcome::Completed
                }
                Err(err) => LiveFinishOutcome::Failed(err),
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::env;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use super::{LiveFinishOutcome, compute_edit_diff};
    use crate::clipboard::paste::{
        DisplayBackend, WindowTarget, current_target, detect_display_backend_from,
    };

    const PARTIAL_THROTTLE: Duration = Duration::from_millis(120);

    fn command_in_path(program: &str) -> bool {
        let Some(paths) = env::var_os("PATH") else {
            return false;
        };
        env::split_paths(&paths).any(|dir| dir.join(program).is_file())
    }

    fn detect_backend_and_availability() -> Option<DisplayBackend> {
        let wayland = env::var("WAYLAND_DISPLAY").ok();
        let x11 = env::var("DISPLAY").ok();
        let backend = detect_display_backend_from(wayland.as_deref(), x11.as_deref())?;
        let available = match backend {
            DisplayBackend::Wayland => command_in_path("wtype"),
            DisplayBackend::X11 => command_in_path("xdotool"),
        };
        available.then_some(backend)
    }

    fn send_diff(backend: DisplayBackend, backspaces: usize, insert: &str) -> Result<(), String> {
        let cleaned = insert.replace("\r\n", "\n").replace('\r', "\n");
        match backend {
            DisplayBackend::Wayland => {
                if backspaces > 0 {
                    let mut cmd = Command::new("wtype");
                    for _ in 0..backspaces {
                        cmd.args(["-k", "BackSpace"]);
                    }
                    let status = cmd
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status()
                        .map_err(|e| format!("Не удалось запустить wtype: {e}"))?;
                    if !status.success() {
                        return Err("wtype вернул ошибку при удалении символов.".into());
                    }
                }
                if !cleaned.is_empty() {
                    let status = Command::new("wtype")
                        .arg("--")
                        .arg(&cleaned)
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status()
                        .map_err(|e| format!("Не удалось запустить wtype: {e}"))?;
                    if !status.success() {
                        return Err("wtype вернул ошибку при вводе текста.".into());
                    }
                }
                Ok(())
            }
            DisplayBackend::X11 => {
                if backspaces > 0 {
                    let mut cmd = Command::new("xdotool");
                    cmd.args(["key", "--clearmodifiers", "--delay", "1"]);
                    for _ in 0..backspaces {
                        cmd.arg("BackSpace");
                    }
                    let status = cmd
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status()
                        .map_err(|e| format!("Не удалось запустить xdotool: {e}"))?;
                    if !status.success() {
                        return Err("xdotool вернул ошибку при удалении символов.".into());
                    }
                }
                if !cleaned.is_empty() {
                    let status = Command::new("xdotool")
                        .args(["type", "--clearmodifiers", "--delay", "1", "--"])
                        .arg(&cleaned)
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status()
                        .map_err(|e| format!("Не удалось запустить xdotool: {e}"))?;
                    if !status.success() {
                        return Err("xdotool вернул ошибку при вводе текста.".into());
                    }
                }
                Ok(())
            }
        }
    }

    /// Incremental UTF-8 typing on Linux via `wtype` (Wayland) or `xdotool` (X11).
    pub struct LiveTyper {
        backend: Option<DisplayBackend>,
        target: Option<WindowTarget>,
        typed: String,
        last_emit: Option<Instant>,
        focus_lost: bool,
    }

    impl LiveTyper {
        pub fn new(target: Option<WindowTarget>) -> Self {
            let backend = detect_backend_and_availability();
            Self {
                backend,
                target,
                typed: String::new(),
                last_emit: None,
                focus_lost: backend.is_none() || target.is_none(),
            }
        }

        pub fn typed_any(&self) -> bool {
            !self.typed.is_empty()
        }

        pub fn apply_partial(&mut self, next_text: &str) {
            let Some(backend) = self.backend else {
                return;
            };
            if self.focus_lost || next_text == self.typed {
                return;
            }
            if current_target() != self.target {
                self.focus_lost = true;
                return;
            }
            let now = Instant::now();
            if self
                .last_emit
                .is_some_and(|prev| now.duration_since(prev) < PARTIAL_THROTTLE)
            {
                return;
            }
            let diff = compute_edit_diff(&self.typed, next_text);
            if diff.backspaces == 0 && diff.insert.is_empty() {
                return;
            }
            if send_diff(backend, diff.backspaces, &diff.insert).is_ok() {
                self.typed = next_text.to_string();
                self.last_emit = Some(now);
            } else {
                self.focus_lost = true;
            }
        }

        pub fn finish(&mut self, final_text: &str) -> LiveFinishOutcome {
            if final_text.trim().is_empty() && self.typed.is_empty() {
                return LiveFinishOutcome::EmptySkipped;
            }
            let Some(backend) = self.backend else {
                return LiveFinishOutcome::FallbackToClipboard;
            };
            if self.focus_lost || self.typed.is_empty() {
                return LiveFinishOutcome::FallbackToClipboard;
            }
            if current_target() != self.target {
                return LiveFinishOutcome::Failed(
                    "Фокус окна изменился. Итоговая фраза сохранена в истории.".into(),
                );
            }
            let diff = compute_edit_diff(&self.typed, final_text);
            if diff.backspaces == 0 && diff.insert.is_empty() {
                return LiveFinishOutcome::Completed;
            }
            match send_diff(backend, diff.backspaces, &diff.insert) {
                Ok(()) => {
                    self.typed = final_text.to_string();
                    LiveFinishOutcome::Completed
                }
                Err(err) => LiveFinishOutcome::Failed(err),
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::LiveFinishOutcome;
    use crate::clipboard::paste::WindowTarget;

    pub struct LiveTyper;

    impl LiveTyper {
        pub fn new(_target: Option<WindowTarget>) -> Self {
            Self
        }

        pub fn typed_any(&self) -> bool {
            false
        }

        pub fn apply_partial(&mut self, _next_text: &str) {}

        pub fn finish(&mut self, final_text: &str) -> LiveFinishOutcome {
            if final_text.trim().is_empty() {
                LiveFinishOutcome::EmptySkipped
            } else {
                LiveFinishOutcome::FallbackToClipboard
            }
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
mod imp {
    use super::LiveFinishOutcome;
    use crate::clipboard::paste::WindowTarget;

    pub struct LiveTyper;

    impl LiveTyper {
        pub fn new(_target: Option<WindowTarget>) -> Self {
            Self
        }

        pub fn typed_any(&self) -> bool {
            false
        }

        pub fn apply_partial(&mut self, _next_text: &str) {}

        pub fn finish(&mut self, final_text: &str) -> LiveFinishOutcome {
            if final_text.trim().is_empty() {
                LiveFinishOutcome::EmptySkipped
            } else {
                LiveFinishOutcome::FallbackToClipboard
            }
        }
    }
}

pub use imp::LiveTyper;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_minimal_char_diff_for_streaming_updates() {
        let d = compute_edit_diff("", "Привет");
        assert_eq!(d.backspaces, 0);
        assert_eq!(d.insert, "Привет");

        let d = compute_edit_diff("привет мир", "Привет, мир.");
        assert_eq!(d.backspaces, 10);
        assert_eq!(d.insert, "Привет, мир.");

        let d = compute_edit_diff("Привет мир", "Привет, мир!");
        assert_eq!(d.backspaces, 4);
        assert_eq!(d.insert, ", мир!");

        let d = compute_edit_diff("Hello", "Hello");
        assert_eq!(d.backspaces, 0);
        assert_eq!(d.insert, "");

        let d = compute_edit_diff("Тест 🚀!", "Тест.");
        assert_eq!(d.backspaces, 3);
        assert_eq!(d.insert, ".");
    }
}
