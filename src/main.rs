#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod behavior;
mod config;
mod cursor_hide;
mod doro_model;
mod math;
mod outline;
mod overlay;
mod sheet;

use std::path::PathBuf;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // 1. Visual verification sheet dump mode: `--dump-sheet <out.png>`
    if let Some(pos) = args.iter().position(|a| a == "--dump-sheet") {
        let out = args
            .get(pos + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("doro_preview_sheet.png"));
        match sheet::dump_preview_sheet(&out) {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    }

    // 2. Cursor-restore safety watcher mode: `--watch <parent_pid>`
    if let Some(pos) = args.iter().position(|a| a == "--watch") {
        if let Some(pid_str) = args.get(pos + 1) {
            if let Ok(pid) = pid_str.parse::<u32>() {
                cursor_hide::run_watcher(pid);
                std::process::exit(0);
            }
        }
        std::process::exit(1);
    }

    // 3. Singleton mutex guard (`Local\DoroCursorSingletonMutex`)
    let mutex_name = config::to_wide_null("Local\\DoroCursorSingletonMutex");
    let mutex_handle = unsafe { CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr()) };
    if mutex_handle.is_null() {
        std::process::exit(1);
    }
    let already_running = unsafe { GetLastError() == ERROR_ALREADY_EXISTS };
    if already_running {
        unsafe {
            CloseHandle(mutex_handle);
        }
        std::process::exit(0);
    }

    overlay::run_overlay_app();

    unsafe {
        CloseHandle(mutex_handle);
    }
}
