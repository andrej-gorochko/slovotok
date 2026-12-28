#[cfg(target_os = "windows")]
mod imp {
    use std::thread;
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, LPARAM, WPARAM,
    };
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, PostMessageW,
    };
    use windows::core::PCWSTR;

    use crate::ui::WM_APP_SHOW_SETTINGS;

    pub const CONTROLLER_WINDOW_CLASS: &str = "SlovotokControllerWnd";

    pub struct SingleInstanceGuard {
        handle: HANDLE,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.handle.is_invalid() {
                unsafe {
                    let _ = CloseHandle(self.handle);
                }
            }
        }
    }

    fn wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub enum InstanceCheck {
        Primary(SingleInstanceGuard),
        AlreadyRunning,
    }

    /// Проверяет, запущен ли уже экземпляр приложения; при наличии — просит его показать окно настроек.
    pub fn acquire_or_notify_existing() -> Result<InstanceCheck, String> {
        let name = wide_null("Local\\SlovotokSingleInstance");
        unsafe {
            let handle = CreateMutexW(None, false, PCWSTR(name.as_ptr()))
                .map_err(|error| format!("Не удалось проверить запуск Словотока. {error}"))?;

            if GetLastError() == ERROR_ALREADY_EXISTS {
                let class_w = wide_null(CONTROLLER_WINDOW_CLASS);
                let deadline = Instant::now() + Duration::from_secs(2);
                while Instant::now() < deadline {
                    if let Ok(hwnd) = FindWindowW(PCWSTR(class_w.as_ptr()), None) {
                        let mut pid = 0;
                        GetWindowThreadProcessId(hwnd, Some(&mut pid));
                        if pid != 0 {
                            let _ = AllowSetForegroundWindow(pid);
                        }
                        let _ = PostMessageW(Some(hwnd), WM_APP_SHOW_SETTINGS, WPARAM(0), LPARAM(0));
                        break;
                    }
                    thread::sleep(Duration::from_millis(40));
                }
                let _ = CloseHandle(handle);
                return Ok(InstanceCheck::AlreadyRunning);
            }

            Ok(InstanceCheck::Primary(SingleInstanceGuard { handle }))
        }
    }
}

#[cfg(any(unix, test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IpcCommand {
    ShowSettings,
    ToggleDictation,
    CancelDictation,
}

#[cfg(any(unix, test))]
pub fn parse_ipc_command(raw: &str) -> Option<IpcCommand> {
    match raw.trim() {
        "SHOW_SETTINGS" => Some(IpcCommand::ShowSettings),
        "TOGGLE_DICTATION" => Some(IpcCommand::ToggleDictation),
        "CANCEL_DICTATION" => Some(IpcCommand::CancelDictation),
        _ => None,
    }
}

#[cfg(unix)]
mod imp {
    use std::fs::{self, File, OpenOptions};
    use std::io::{ErrorKind, Read, Write};
    use std::os::fd::AsRawFd;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    use super::{IpcCommand, parse_ipc_command};
    use crate::storage::paths;

    type IpcHandler = Arc<dyn Fn(IpcCommand) + Send + Sync>;

    static IPC_CB: Mutex<Option<IpcHandler>> = Mutex::new(None);

    pub struct SingleInstanceGuard {
        _lock_file: File,
        sock_path: PathBuf,
        stop: Arc<AtomicBool>,
        join: Option<JoinHandle<()>>,
    }

    impl SingleInstanceGuard {
        /// Регистрирует обработчик IPC-команд (`SHOW_SETTINGS`, `TOGGLE_DICTATION`, `CANCEL_DICTATION`).
        pub fn set_ipc_handler(&self, handler: Arc<dyn Fn(IpcCommand) + Send + Sync>) {
            if let Ok(mut guard) = IPC_CB.lock() {
                *guard = Some(handler);
            }
        }

        /// Регистрирует обработчик активации настроек от повторного запуска приложения.
        pub fn set_show_settings_handler(&self, handler: Arc<dyn Fn() + Send + Sync>) {
            self.set_ipc_handler(Arc::new(move |cmd| {
                if cmd == IpcCommand::ShowSettings {
                    handler();
                }
            }));
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            let _ = UnixStream::connect(&self.sock_path);
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
            let _ = fs::remove_file(&self.sock_path);
            if let Ok(mut guard) = IPC_CB.lock() {
                *guard = None;
            }
        }
    }

    pub enum InstanceCheck {
        Primary(SingleInstanceGuard),
        AlreadyRunning,
    }

    /// Отправляет IPC-команду уже запущенному экземпляру.
    /// Возвращает `Ok(true)`, если команда доставлена, или `Ok(false)`, если экземпляр не запущен.
    pub fn send_ipc_command(cmd: &str) -> Result<bool, String> {
        let dir = paths::app_data_dir()
            .map_err(|e| format!("Не удалось определить каталог данных: {e}"))?;
        let sock_path = dir.join("slovotok.sock");
        let mut stream = match UnixStream::connect(&sock_path) {
            Ok(stream) => stream,
            Err(err)
                if matches!(
                    err.kind(),
                    ErrorKind::NotFound | ErrorKind::ConnectionRefused
                ) =>
            {
                return Ok(false);
            }
            Err(err) => {
                return Err(format!("Не удалось подключиться к IPC-сокету: {err}"));
            }
        };
        let _ = stream.set_write_timeout(Some(Duration::from_millis(300)));
        let payload = format!("{}\n", cmd.trim());
        stream
            .write_all(payload.as_bytes())
            .map_err(|e| format!("Не удалось отправить IPC-команду: {e}"))?;
        Ok(true)
    }

    /// Проверяет, запущен ли уже экземпляр приложения; при наличии — просит его показать окно настроек.
    pub fn acquire_or_notify_existing() -> Result<InstanceCheck, String> {
        let dir = paths::app_data_dir()
            .map_err(|e| format!("Не удалось определить каталог данных: {e}"))?;
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Не удалось создать каталог данных: {e}"))?;

        let lock_path = dir.join("slovotok.lock");
        let sock_path = dir.join("slovotok.sock");

        let lock_file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&lock_path)
            .map_err(|e| format!("Не удалось открыть lock-файл: {e}"))?;

        let rc = unsafe { libc::flock(lock_file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if rc != 0 {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() == Some(libc::EWOULDBLOCK) {
                let _ = send_ipc_command("SHOW_SETTINGS");
                return Ok(InstanceCheck::AlreadyRunning);
            }
            return Err(format!("Не удалось проверить запуск Словотока: {err}"));
        }

        let _ = fs::remove_file(&sock_path);
        let listener = UnixListener::bind(&sock_path)
            .map_err(|e| format!("Не удалось создать IPC-сокет: {e}"))?;
        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = stop.clone();

        let join = thread::Builder::new()
            .name("single-instance-ipc".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    if stop_clone.load(Ordering::Acquire) {
                        break;
                    }
                    let mut stream = stream;
                    let mut buf = [0_u8; 64];
                    if let Ok(n) = stream.read(&mut buf)
                        && let Ok(text) = std::str::from_utf8(&buf[..n])
                        && let Some(cmd) = parse_ipc_command(text)
                        && let Ok(guard) = IPC_CB.lock()
                        && let Some(cb) = guard.as_ref()
                    {
                        cb(cmd);
                    }
                }
            })
            .map_err(|e| format!("Не удалось запустить поток IPC: {e}"))?;

        Ok(InstanceCheck::Primary(SingleInstanceGuard {
            _lock_file: lock_file,
            sock_path,
            stop,
            join: Some(join),
        }))
    }
}

pub use imp::{InstanceCheck, SingleInstanceGuard, acquire_or_notify_existing};
#[cfg(target_os = "windows")]
pub use imp::CONTROLLER_WINDOW_CLASS;
#[cfg(unix)]
pub use imp::send_ipc_command;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_ipc_commands() {
        assert_eq!(
            parse_ipc_command("SHOW_SETTINGS\n"),
            Some(IpcCommand::ShowSettings)
        );
        assert_eq!(
            parse_ipc_command("  TOGGLE_DICTATION\r\n"),
            Some(IpcCommand::ToggleDictation)
        );
        assert_eq!(
            parse_ipc_command("CANCEL_DICTATION"),
            Some(IpcCommand::CancelDictation)
        );
        assert_eq!(parse_ipc_command("UNKNOWN"), None);
        assert_eq!(parse_ipc_command(""), None);
    }
}
