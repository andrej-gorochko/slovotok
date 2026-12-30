use crate::hotkey::binding::{
    VK_BACK, VK_CAPITAL, VK_ESCAPE, VK_F1, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MBUTTON,
    VK_PAUSE, VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SPACE, VK_TAB, VK_XBUTTON1,
    VK_XBUTTON2,
};

#[cfg(any(target_os = "linux", test))]
fn is_xi_button_down(buttons: &[u32], btn: usize) -> bool {
    buttons
        .get(btn / 32)
        .is_some_and(|word| (word & (1_u32 << (btn % 32))) != 0)
}

/// Extracts supported mouse buttons (middle = 2, side back = 8, side forward = 9) from an XI2 button mask.
#[cfg(any(target_os = "linux", test))]
pub fn xi_buttons_to_vks(buttons: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(3);
    if is_xi_button_down(buttons, 2) {
        out.push(VK_MBUTTON);
    }
    if is_xi_button_down(buttons, 8) {
        out.push(VK_XBUTTON1);
    }
    if is_xi_button_down(buttons, 9) {
        out.push(VK_XBUTTON2);
    }
    out
}

/// Translates an X11 keysym (`XK_*`) into the canonical virtual-key code used by `HotkeyStateMachine`.
#[cfg(any(target_os = "linux", test))]
pub fn x11_keysym_to_vk(keysym: u32) -> Option<u32> {
    let vk = match keysym {
        0xFFE3 => VK_LCONTROL,          // XK_Control_L
        0xFFE4 => VK_RCONTROL,          // XK_Control_R
        0xFFEB => VK_LWIN,              // XK_Super_L
        0xFFEC => VK_RWIN,              // XK_Super_R
        0xFFE9 => VK_LMENU,             // XK_Alt_L
        0xFFEA => VK_RMENU,             // XK_Alt_R
        0xFFE1 => VK_LSHIFT,            // XK_Shift_L
        0xFFE2 => VK_RSHIFT,            // XK_Shift_R
        0xFFE5 => VK_CAPITAL,           // XK_Caps_Lock
        0xFF1B => VK_ESCAPE,            // XK_Escape
        0x0020 => VK_SPACE,             // XK_space
        0xFF09 => VK_TAB,               // XK_Tab
        0xFF0D | 0xFF8D => VK_RETURN,   // XK_Return | XK_KP_Enter
        0xFF08 => VK_BACK,              // XK_BackSpace
        0xFF13 => VK_PAUSE,             // XK_Pause
        0x0030..=0x0039 => keysym,      // '0'..='9'
        0x0041..=0x005A => keysym,      // 'A'..='Z'
        0x0061..=0x007A => keysym - 32, // 'a'..='z' -> 'A'..='Z'
        0xFFBE..=0xFFD5 => VK_F1 + (keysym - 0xFFBE), // XK_F1..=XK_F24
        _ => return None,
    };
    Some(vk)
}

#[cfg(target_os = "linux")]
mod imp {
    use std::collections::BTreeSet;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use crossbeam_channel::Sender;
    use x11rb::connection::Connection;
    use x11rb::protocol::xinput;
    use x11rb::protocol::xproto::{ConnectionExt as _, KeyButMask};

    use super::{x11_keysym_to_vk, xi_buttons_to_vks};
    use crate::hotkey::binding::{HotkeyBinding, TriggerMode, VK_ESCAPE, VK_MBUTTON};
    use crate::hotkey::state::{DictationPhase, HotkeyCommand, HotkeyStateMachine, KeyInputEvent};
    use crate::storage::logger::{LogLevel, log_event};

    const POLL_INTERVAL: Duration = Duration::from_millis(15);

    static HOOK_STATE: Mutex<Option<HookShared>> = Mutex::new(None);

    struct HookShared {
        sm: HotkeyStateMachine,
        tx: Sender<HotkeyCommand>,
        t0: Instant,
        capture_tx: Option<Sender<(u32, bool)>>,
        external_active: bool,
    }

    /// Global keyboard listener for Linux.
    ///
    /// Uses X11 `query_keymap` polling when an X11/XWayland connection is available, and falls back
    /// gracefully to IPC-only mode on pure Wayland or headless sessions.
    pub struct LinuxKeyboardHook {
        stop_flag: Arc<AtomicBool>,
        poll_thread: Option<JoinHandle<()>>,
    }

    impl LinuxKeyboardHook {
        pub fn install(
            binding: HotkeyBinding,
            mode: TriggerMode,
            hold_threshold_ms: u32,
            cmd_tx: Sender<HotkeyCommand>,
        ) -> Result<Self, String> {
            {
                let mut guard = HOOK_STATE.lock().unwrap_or_else(|e| e.into_inner());
                *guard = Some(HookShared {
                    sm: HotkeyStateMachine::new(binding, mode, hold_threshold_ms),
                    tx: cmd_tx,
                    t0: Instant::now(),
                    capture_tx: None,
                    external_active: false,
                });
            }

            let stop_flag = Arc::new(AtomicBool::new(false));
            let thread_stop = stop_flag.clone();
            let poll_thread = thread::Builder::new()
                .name("linux-hotkey-x11".into())
                .spawn(move || run_x11_poll_loop(thread_stop))
                .ok();
            if poll_thread.is_none() {
                log_event(
                    LogLevel::Warn,
                    "hotkey",
                    "Failed to spawn X11 hotkey thread; continuing in IPC-only mode",
                );
            }

            Ok(Self {
                stop_flag,
                poll_thread,
            })
        }

        pub fn update_config(binding: HotkeyBinding, mode: TriggerMode, hold_threshold_ms: u32) {
            if let Ok(mut guard) = HOOK_STATE.lock()
                && let Some(shared) = guard.as_mut()
            {
                shared.sm.set_config(binding, mode, hold_threshold_ms);
            }
        }

        pub fn set_paused(paused: bool) {
            if let Ok(mut guard) = HOOK_STATE.lock()
                && let Some(shared) = guard.as_mut()
            {
                shared.sm.set_paused(paused);
                if paused {
                    shared.sm.reset_pressed_keys();
                }
            }
        }

        pub fn mark_finalization_done() {
            if let Ok(mut guard) = HOOK_STATE.lock()
                && let Some(shared) = guard.as_mut()
            {
                shared.external_active = false;
                shared.sm.mark_finalization_done();
            }
        }

        pub fn hold_finalization() {
            if let Ok(mut guard) = HOOK_STATE.lock()
                && let Some(shared) = guard.as_mut()
            {
                shared.sm.hold_finalization();
            }
        }

        pub fn is_hands_free() -> bool {
            HOOK_STATE.lock().is_ok_and(|guard| {
                guard.as_ref().is_some_and(|shared| {
                    shared.external_active
                        || matches!(shared.sm.phase(), DictationPhase::RecordingHandsFree { .. })
                })
            })
        }

        pub fn abort_recording() {
            if let Ok(mut guard) = HOOK_STATE.lock()
                && let Some(shared) = guard.as_mut()
            {
                shared.external_active = false;
                shared.sm.abort_recording();
            }
        }

        pub fn set_capture_channel(tx: Option<Sender<(u32, bool)>>) {
            if let Ok(mut guard) = HOOK_STATE.lock()
                && let Some(shared) = guard.as_mut()
            {
                if tx.is_some()
                    && (shared.external_active
                        || !matches!(
                            shared.sm.phase(),
                            DictationPhase::Idle | DictationPhase::Finalizing
                        ))
                {
                    shared.external_active = false;
                    shared.sm.abort_recording();
                    let _ = shared.tx.send(HotkeyCommand::CancelRecording);
                }
                shared.sm.set_capturing(tx.is_some());
                shared.sm.reset_pressed_keys();
                shared.capture_tx = tx;
            }
        }

        /// Triggers a toggle dictation action from CLI IPC or tray menu.
        pub fn trigger_external_toggle() {
            if let Ok(mut guard) = HOOK_STATE.lock()
                && let Some(shared) = guard.as_mut()
            {
                let active = shared.external_active
                    || matches!(
                        shared.sm.phase(),
                        DictationPhase::RecordingHoldPending { .. }
                            | DictationPhase::RecordingPushToTalk
                            | DictationPhase::RecordingHandsFree { .. }
                    );
                if active {
                    shared.external_active = false;
                    shared.sm.hold_finalization();
                    let _ = shared.tx.send(HotkeyCommand::StopAndFinalize);
                } else if shared.sm.phase() == DictationPhase::Idle {
                    shared.external_active = true;
                    let _ = shared.tx.send(HotkeyCommand::StartRecording);
                }
            }
        }

        /// Cancels an active dictation session from CLI IPC or tray menu.
        pub fn trigger_external_cancel() {
            if let Ok(mut guard) = HOOK_STATE.lock()
                && let Some(shared) = guard.as_mut()
            {
                shared.external_active = false;
                shared.sm.abort_recording();
                let _ = shared.tx.send(HotkeyCommand::CancelRecording);
            }
        }
    }

    impl Drop for LinuxKeyboardHook {
        fn drop(&mut self) {
            self.stop_flag.store(true, Ordering::Release);
            if let Some(handle) = self.poll_thread.take() {
                let _ = handle.join();
            }
            if let Ok(mut guard) = HOOK_STATE.lock() {
                *guard = None;
            }
        }
    }

    fn build_keycode_map<C: Connection + x11rb::protocol::xproto::ConnectionExt>(
        conn: &C,
    ) -> Result<Vec<(u8, u32)>, String> {
        let setup = conn.setup();
        let min_kc = setup.min_keycode;
        let max_kc = setup.max_keycode;
        let count = max_kc.saturating_sub(min_kc).saturating_add(1);
        let reply = conn
            .get_keyboard_mapping(min_kc, count)
            .map_err(|e| format!("get_keyboard_mapping send failed: {e}"))?
            .reply()
            .map_err(|e| format!("get_keyboard_mapping reply failed: {e}"))?;

        let per = reply.keysyms_per_keycode as usize;
        if per == 0 {
            return Ok(Vec::new());
        }

        let mut map = Vec::new();
        for i in 0..usize::from(count) {
            let start = i * per;
            let end = start.saturating_add(per).min(reply.keysyms.len());
            if start >= end {
                break;
            }
            let keycode = min_kc.saturating_add(i as u8);
            if let Some(vk) = reply.keysyms[start..end]
                .iter()
                .copied()
                .find_map(x11_keysym_to_vk)
            {
                map.push((keycode, vk));
            }
        }
        Ok(map)
    }

    fn keymap_to_vks(keys: &[u8; 32], keycode_map: &[(u8, u32)]) -> BTreeSet<u32> {
        let mut active = BTreeSet::new();
        for &(keycode, vk) in keycode_map {
            let byte_idx = (keycode / 8) as usize;
            let bit_mask = 1_u8 << (keycode % 8);
            if (keys[byte_idx] & bit_mask) != 0 {
                active.insert(vk);
            }
        }
        active
    }

    fn find_xi_master_pointer<C: Connection>(conn: &C) -> Option<u16> {
        let ver = xinput::xi_query_version(conn, 2, 0).ok()?.reply().ok()?;
        if ver.major_version < 2 {
            return None;
        }
        let devs = xinput::xi_query_device(conn, xinput::Device::ALL_MASTER)
            .ok()?
            .reply()
            .ok()?;
        devs.infos
            .into_iter()
            .find(|info| info.enabled && info.type_ == xinput::DeviceType::MASTER_POINTER)
            .map(|info| info.deviceid)
    }

    fn poll_mouse_vks<C: Connection + x11rb::protocol::xproto::ConnectionExt>(
        conn: &C,
        root: u32,
        master_pointer_id: Option<u16>,
        out: &mut BTreeSet<u32>,
    ) {
        if let Some(dev_id) = master_pointer_id
            && let Ok(cookie) = xinput::xi_query_pointer(conn, root, dev_id)
            && let Ok(reply) = cookie.reply()
        {
            for vk in xi_buttons_to_vks(&reply.buttons) {
                out.insert(vk);
            }
            return;
        }
        if let Ok(cookie) = conn.query_pointer(root)
            && let Ok(reply) = cookie.reply()
            && reply.mask.contains(KeyButMask::BUTTON2)
        {
            out.insert(VK_MBUTTON);
        }
    }

    fn run_x11_poll_loop(stop: Arc<AtomicBool>) {
        let (conn, screen_num) = match x11rb::connect(None) {
            Ok(pair) => pair,
            Err(err) => {
                log_event(
                    LogLevel::Warn,
                    "hotkey",
                    format_args!(
                        "X11 unavailable ({err}); global hotkeys disabled (IPC-only mode)"
                    ),
                );
                return;
            }
        };

        let root = conn.setup().roots[screen_num].root;
        let master_pointer_id = find_xi_master_pointer(&conn);

        let keycode_map = match build_keycode_map(&conn) {
            Ok(map) => map,
            Err(err) => {
                log_event(
                    LogLevel::Warn,
                    "hotkey",
                    format_args!("X11 keymap unavailable ({err}); continuing in IPC-only mode"),
                );
                return;
            }
        };

        let mut prev_vks = match conn.query_keymap().ok().and_then(|cookie| cookie.reply().ok()) {
            Some(reply) => keymap_to_vks(&reply.keys, &keycode_map),
            None => BTreeSet::new(),
        };
        poll_mouse_vks(&conn, root, master_pointer_id, &mut prev_vks);

        while !stop.load(Ordering::Acquire) {
            thread::sleep(POLL_INTERVAL);
            if stop.load(Ordering::Acquire) {
                break;
            }

            let reply = match conn.query_keymap() {
                Ok(cookie) => match cookie.reply() {
                    Ok(reply) => reply,
                    Err(err) => {
                        log_event(
                            LogLevel::Warn,
                            "hotkey",
                            format_args!("X11 query_keymap failed ({err}); stopping hook loop"),
                        );
                        break;
                    }
                },
                Err(err) => {
                    log_event(
                        LogLevel::Warn,
                        "hotkey",
                        format_args!("X11 query_keymap send failed ({err}); stopping hook loop"),
                    );
                    break;
                }
            };

            let mut curr_vks = keymap_to_vks(&reply.keys, &keycode_map);
            poll_mouse_vks(&conn, root, master_pointer_id, &mut curr_vks);

            if let Ok(mut guard) = HOOK_STATE.lock()
                && let Some(shared) = guard.as_mut()
            {
                let now_ms = shared.t0.elapsed().as_millis() as u64;

                for &vk in curr_vks.difference(&prev_vks) {
                    if let Some(cap_tx) = &shared.capture_tx {
                        let _ = cap_tx.send((vk, true));
                    } else if vk == VK_ESCAPE && shared.external_active {
                        shared.external_active = false;
                        shared.sm.abort_recording();
                        let _ = shared.tx.send(HotkeyCommand::CancelRecording);
                    } else {
                        let outcome = shared.sm.handle(KeyInputEvent {
                            vk,
                            is_down: true,
                            is_injected: false,
                            now_ms,
                        });
                        if let Some(cmd) = outcome.command {
                            let _ = shared.tx.send(cmd);
                        }
                    }
                }

                for &vk in prev_vks.difference(&curr_vks) {
                    if let Some(cap_tx) = &shared.capture_tx {
                        let _ = cap_tx.send((vk, false));
                    } else {
                        let outcome = shared.sm.handle(KeyInputEvent {
                            vk,
                            is_down: false,
                            is_injected: false,
                            now_ms,
                        });
                        if let Some(cmd) = outcome.command {
                            let _ = shared.tx.send(cmd);
                        }
                    }
                }

                shared.sm.on_tick(now_ms);
            }

            prev_vks = curr_vks;
        }
    }
}

#[cfg(target_os = "linux")]
pub use imp::LinuxKeyboardHook;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotkey::binding::VK_F24;

    #[test]
    fn maps_modifiers_and_special_keys_from_x11_keysyms() {
        assert_eq!(x11_keysym_to_vk(0xFFE3), Some(VK_LCONTROL));
        assert_eq!(x11_keysym_to_vk(0xFFE4), Some(VK_RCONTROL));
        assert_eq!(x11_keysym_to_vk(0xFFEB), Some(VK_LWIN));
        assert_eq!(x11_keysym_to_vk(0xFFEC), Some(VK_RWIN));
        assert_eq!(x11_keysym_to_vk(0xFFE9), Some(VK_LMENU));
        assert_eq!(x11_keysym_to_vk(0xFFEA), Some(VK_RMENU));
        assert_eq!(x11_keysym_to_vk(0xFFE1), Some(VK_LSHIFT));
        assert_eq!(x11_keysym_to_vk(0xFFE2), Some(VK_RSHIFT));
        assert_eq!(x11_keysym_to_vk(0xFFE5), Some(VK_CAPITAL));
        assert_eq!(x11_keysym_to_vk(0xFF1B), Some(VK_ESCAPE));
        assert_eq!(x11_keysym_to_vk(0x0020), Some(VK_SPACE));
        assert_eq!(x11_keysym_to_vk(0xFF09), Some(VK_TAB));
        assert_eq!(x11_keysym_to_vk(0xFF0D), Some(VK_RETURN));
        assert_eq!(x11_keysym_to_vk(0xFF8D), Some(VK_RETURN));
        assert_eq!(x11_keysym_to_vk(0xFF08), Some(VK_BACK));
        assert_eq!(x11_keysym_to_vk(0xFF13), Some(VK_PAUSE));
    }

    #[test]
    fn maps_letters_digits_and_function_keys_from_x11_keysyms() {
        assert_eq!(x11_keysym_to_vk(b'a' as u32), Some(b'A' as u32));
        assert_eq!(x11_keysym_to_vk(b'z' as u32), Some(b'Z' as u32));
        assert_eq!(x11_keysym_to_vk(b'A' as u32), Some(b'A' as u32));
        assert_eq!(x11_keysym_to_vk(b'Z' as u32), Some(b'Z' as u32));
        assert_eq!(x11_keysym_to_vk(b'0' as u32), Some(b'0' as u32));
        assert_eq!(x11_keysym_to_vk(b'9' as u32), Some(b'9' as u32));
        assert_eq!(x11_keysym_to_vk(0xFFBE), Some(VK_F1));
        assert_eq!(x11_keysym_to_vk(0xFFD5), Some(VK_F24));
        assert_eq!(x11_keysym_to_vk(0x0000), None);
        assert_eq!(x11_keysym_to_vk(0xFFD6), None);
    }

    #[test]
    fn maps_xi2_mouse_buttons_ignoring_left_and_right() {
        assert_eq!(xi_buttons_to_vks(&[0]), Vec::<u32>::new());
        // Buttons 1 (left) and 3 (right) must never be mapped as hotkeys.
        assert_eq!(xi_buttons_to_vks(&[(1 << 1) | (1 << 3)]), Vec::<u32>::new());
        assert_eq!(xi_buttons_to_vks(&[1 << 2]), vec![VK_MBUTTON]);
        assert_eq!(xi_buttons_to_vks(&[1 << 8]), vec![VK_XBUTTON1]);
        assert_eq!(xi_buttons_to_vks(&[1 << 9]), vec![VK_XBUTTON2]);
        assert_eq!(
            xi_buttons_to_vks(&[(1 << 2) | (1 << 8) | (1 << 9)]),
            vec![VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2]
        );
    }
}
