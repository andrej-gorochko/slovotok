use std::env;
use std::io;

#[cfg(target_os = "windows")]
pub fn sync_autostart(enabled: bool) -> io::Result<()> {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ, RegCloseKey, RegDeleteValueW,
        RegOpenKeyExW, RegSetValueExW,
    };
    use windows::core::PCWSTR;

    const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const VALUE_NAME: &str = "Slovotok";

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let subkey_w = to_wide_null(RUN_SUBKEY);
    let val_name_w = to_wide_null(VALUE_NAME);

    unsafe {
        let mut hkey = Default::default();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            Some(0),
            KEY_WRITE | KEY_READ,
            &mut hkey,
        );
        if status.is_err() {
            return Err(io::Error::other(format!(
                "Не удалось открыть ключ реестра автозапуска: {status:?}"
            )));
        }

        let res = if enabled {
            let exe = env::current_exe()?;
            let quoted = format!("\"{}\"", exe.display());
            let data_w = to_wide_null(&quoted);
            let bytes = std::slice::from_raw_parts(
                data_w.as_ptr() as *const u8,
                data_w.len() * std::mem::size_of::<u16>(),
            );
            let set_st = RegSetValueExW(
                hkey,
                PCWSTR(val_name_w.as_ptr()),
                Some(0),
                REG_SZ,
                Some(bytes),
            );
            if set_st.is_err() {
                Err(io::Error::other(format!(
                    "Ошибка записи значения автозапуска: {set_st:?}"
                )))
            } else {
                Ok(())
            }
        } else {
            let del_st = RegDeleteValueW(hkey, PCWSTR(val_name_w.as_ptr()));
            // ERROR_FILE_NOT_FOUND (2) при отключении уже отсутствующего ключа — норма.
            if del_st.is_ok() || del_st.0 == 2 {
                Ok(())
            } else {
                Err(io::Error::other(format!(
                    "Ошибка удаления значения автозапуска: {del_st:?}"
                )))
            }
        };

        let _ = RegCloseKey(hkey);
        res
    }
}

#[cfg(target_os = "macos")]
const LAUNCH_AGENT_LABEL: &str = "com.tinyasr.dictor";

#[cfg(any(target_os = "macos", test))]
fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(any(target_os = "macos", test))]
pub fn build_launch_agent_plist(exe_path: &std::path::Path) -> String {
    let escaped = escape_xml(&exe_path.to_string_lossy());
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>com.tinyasr.dictor</string>
	<key>ProgramArguments</key>
	<array>
		<string>{escaped}</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>KeepAlive</key>
	<false/>
</dict>
</plist>
"#
    )
}

/// Синхронизирует `~/Library/LaunchAgents/com.tinyasr.dictor.plist` для автозапуска при входе в macOS.
#[cfg(target_os = "macos")]
pub fn sync_autostart(enabled: bool) -> io::Result<()> {
    use std::fs;
    use std::path::PathBuf;

    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
    let plist_path = home
        .join("Library")
        .join("LaunchAgents")
        .join(format!("{LAUNCH_AGENT_LABEL}.plist"));

    if enabled {
        let exe = env::current_exe()?;
        let content = build_launch_agent_plist(&exe);
        crate::storage::paths::atomic_write(&plist_path, content.as_bytes())
    } else {
        match fs::remove_file(&plist_path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
}

#[cfg(any(target_os = "linux", test))]
fn escape_desktop_exec_arg(input: &str) -> String {
    // Field codes in Desktop Entry Exec values must double '%'.
    let cleaned = input.replace(['\r', '\n'], "").replace('%', "%%");
    let needs_quote = cleaned.is_empty()
        || cleaned.chars().any(|ch| {
            matches!(
                ch,
                ' ' | '\t'
                    | '"'
                    | '\''
                    | '\\'
                    | '>'
                    | '<'
                    | '~'
                    | '|'
                    | '&'
                    | ';'
                    | '$'
                    | '*'
                    | '?'
                    | '#'
                    | '('
                    | ')'
                    | '`'
            )
        });
    if !needs_quote {
        return cleaned;
    }
    let mut out = String::with_capacity(cleaned.len() + 2);
    out.push('"');
    for ch in cleaned.chars() {
        if matches!(ch, '"' | '`' | '$' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

#[cfg(any(target_os = "linux", test))]
pub fn build_linux_desktop_entry(exe_path: &std::path::Path) -> String {
    let exec = escape_desktop_exec_arg(&exe_path.to_string_lossy());
    format!(
        "[Desktop Entry]\n\
Type=Application\n\
Version=1.0\n\
Name=Slovotok\n\
Comment=Offline voice typing and audio transcription\n\
Exec={exec}\n\
Terminal=false\n\
Categories=AudioVideo;Utility;\n\
X-GNOME-Autostart-enabled=true\n"
    )
}

/// Синхронизирует `$XDG_CONFIG_HOME/autostart/slovotok.desktop` для автозапуска при входе в Linux.
#[cfg(target_os = "linux")]
pub fn sync_autostart(enabled: bool) -> io::Result<()> {
    use std::fs;
    use std::path::PathBuf;

    let config_dir = env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
    let desktop_path = config_dir.join("autostart").join("slovotok.desktop");

    if enabled {
        let exe = env::current_exe()?;
        let content = build_linux_desktop_entry(&exe);
        crate::storage::paths::atomic_write(&desktop_path, content.as_bytes())
    } else {
        match fs::remove_file(&desktop_path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
pub fn sync_autostart(_enabled: bool) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn builds_valid_launch_agent_plist() {
        let plist =
            build_launch_agent_plist(Path::new("/Applications/Dictor & Co.app/Contents/MacOS/dictor"));
        assert!(plist.contains("<string>com.tinyasr.dictor</string>"));
        assert!(plist.contains("<string>/Applications/Dictor &amp; Co.app/Contents/MacOS/dictor</string>"));
        assert!(plist.contains("<key>RunAtLoad</key>\n\t<true/>"));
    }

    #[test]
    fn builds_valid_linux_desktop_entry() {
        let simple = build_linux_desktop_entry(Path::new("/usr/bin/slovotok"));
        assert!(simple.contains("[Desktop Entry]\n"));
        assert!(simple.contains("Exec=/usr/bin/slovotok\n"));
        assert!(simple.contains("X-GNOME-Autostart-enabled=true\n"));

        let quoted = build_linux_desktop_entry(Path::new("/opt/My \"App\"/slovotok$100%"));
        assert!(quoted.contains("Exec=\"/opt/My \\\"App\\\"/slovotok\\$100%%\"\n"));
    }
}
