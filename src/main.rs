#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use slovotok::app::coordinator::run_application;
use slovotok::app::single_instance::{InstanceCheck, acquire_or_notify_existing};
use slovotok::asr::engine::AsrEngine;
use slovotok::update::apply::{run_apply_update_mode, run_cleanup_update_mode};
use slovotok::i18n::{UiLanguage, tr};
use slovotok::update::{UpdateCliMode, parse_cli_mode};

#[cfg(target_os = "windows")]
fn show_error_box(msg: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    use windows::core::PCWSTR;

    let title: Vec<u16> = tr(UiLanguage::Auto)
        .error_title
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let body: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(body.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(target_os = "macos")]
fn show_error_box(msg: &str) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSAlert, NSAlertStyle};
    use objc2_foundation::NSString;

    let title = tr(UiLanguage::Auto).error_title;
    eprintln!("{title}: {msg}");
    if let Some(mtm) = MainThreadMarker::new() {
        let alert = NSAlert::new(mtm);
        alert.setAlertStyle(NSAlertStyle::Critical);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(msg));
        alert.runModal();
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn show_error_box(msg: &str) {
    let title = tr(UiLanguage::Auto).error_title;
    eprintln!("{title}: {msg}");
}

fn main() {
    #[cfg(target_os = "windows")]
    unsafe {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        use windows::Win32::UI::HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
        };
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let args: Vec<String> = std::env::args().collect();
    if args.iter().skip(1).any(|a| a == "--help" || a == "-h") {
        println!(
            "Slovotok {} — offline voice typing and audio transcription\n\n\
             Usage: slovotok [OPTIONS]\n\n\
             Options:\n\
               --toggle       Toggle dictation on the running instance (Unix)\n\
               --cancel       Cancel active dictation on the running instance (Unix)\n\
               --settings     Open settings on the running instance (Unix)\n\
               -V, --version  Print version information\n\
               -h, --help     Print this help message",
            env!("CARGO_PKG_VERSION")
        );
        return;
    }
    if args.iter().skip(1).any(|a| a == "--version" || a == "-V") {
        println!("slovotok {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    #[cfg(unix)]
    if let Some(ipc_cmd) = args.get(1).and_then(|flag| match flag.as_str() {
        "--toggle" => Some("TOGGLE_DICTATION"),
        "--cancel" => Some("CANCEL_DICTATION"),
        "--settings" => Some("SHOW_SETTINGS"),
        _ => None,
    }) {
        match slovotok::app::single_instance::send_ipc_command(ipc_cmd) {
            Ok(true) => return,
            Ok(false) => {
                eprintln!("Slovotok is not running.");
                std::process::exit(1);
            }
            Err(err) => {
                eprintln!("Failed to send IPC command {ipc_cmd}: {err}");
                std::process::exit(1);
            }
        }
    }

    match parse_cli_mode(&args) {
        Ok(UpdateCliMode::ApplyUpdate(apply_args)) => {
            std::process::exit(run_apply_update_mode(&apply_args));
        }
        Ok(UpdateCliMode::CleanupUpdate(cleanup_args)) => {
            run_cleanup_update_mode(&cleanup_args);
        }
        Ok(UpdateCliMode::Normal) => {}
        Err(error) => {
            show_error_box(&error);
            return;
        }
    }

    let instance_guard = match acquire_or_notify_existing() {
        Ok(InstanceCheck::Primary(guard)) => guard,
        Ok(InstanceCheck::AlreadyRunning) => return,
        Err(error) => {
            show_error_box(&error);
            return;
        }
    };

    let engine = match AsrEngine::load_embedded() {
        Ok(e) => e,
        Err(err) => {
            show_error_box(&err);
            return;
        }
    };

    if let Err(err) = run_application(engine, &instance_guard) {
        show_error_box(&err);
    }
}
