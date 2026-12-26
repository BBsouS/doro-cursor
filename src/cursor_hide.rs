use crate::config::CursorMode;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command};
use windows_sys::Win32::Foundation::{CloseHandle, FALSE};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CopyIcon, CreateCursor, DestroyCursor, SetSystemCursor, SystemParametersInfoW, HCURSOR,
    OCR_APPSTARTING, OCR_CROSS, OCR_HAND, OCR_IBEAM, OCR_NO, OCR_NORMAL, OCR_SIZEALL,
    OCR_SIZENESW, OCR_SIZENS, OCR_SIZENWSE, OCR_SIZEWE, OCR_UP, OCR_WAIT, SPI_SETCURSORS,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Only standard arrow (`OCR_NORMAL` = 32512) and link hand (`OCR_HAND` = 32649).
/// Preserves text I-beam, resize handles, wait spinners, and crosshairs.
pub const POINTER_ONLY_CURSOR_IDS: &[u32] = &[OCR_NORMAL, OCR_HAND];

/// Full system cursor set.
pub const ALL_SYSTEM_CURSOR_IDS: &[u32] = &[
    OCR_NORMAL,
    OCR_IBEAM,
    OCR_WAIT,
    OCR_CROSS,
    OCR_UP,
    OCR_SIZENWSE,
    OCR_SIZENESW,
    OCR_SIZEWE,
    OCR_SIZENS,
    OCR_SIZEALL,
    OCR_NO,
    OCR_HAND,
    OCR_APPSTARTING,
];

pub fn cursor_ids_for_mode(mode: CursorMode) -> &'static [u32] {
    match mode {
        CursorMode::ShowDefault => &[],
        CursorMode::HidePointerOnly => POINTER_ONLY_CURSOR_IDS,
        CursorMode::HideAll => ALL_SYSTEM_CURSOR_IDS,
    }
}

/// Restores all Windows system cursors back to OS defaults.
pub fn restore_system_cursors() {
    unsafe {
        SystemParametersInfoW(SPI_SETCURSORS, 0, std::ptr::null_mut(), 0);
    }
}

/// Entrypoint for `--watch <parent_pid>` lightweight safety child process.
/// Blocks with 0% CPU on the parent process handle and immediately restores
/// system cursors the instant the parent exits or crashes.
pub fn run_watcher(parent_pid: u32) {
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, FALSE, parent_pid);
        if !handle.is_null() {
            WaitForSingleObject(handle, INFINITE);
            CloseHandle(handle);
        }
    }
    restore_system_cursors();
}

pub struct CursorHider {
    desired_mode: CursorMode,
    active_mode: CursorMode,
    suspended: bool,
    watcher: Option<Child>,
}

impl CursorHider {
    pub fn new() -> Self {
        Self {
            desired_mode: CursorMode::ShowDefault,
            active_mode: CursorMode::ShowDefault,
            suspended: false,
            watcher: None,
        }
    }

    pub fn desired_mode(&self) -> CursorMode {
        self.desired_mode
    }

    pub fn is_actively_hiding(&self) -> bool {
        self.active_mode.hides_pointer()
    }

    pub fn set_mode(&mut self, mode: CursorMode) -> bool {
        self.desired_mode = mode;
        if self.suspended {
            self.restore_only();
            return true;
        }
        self.apply_mode(mode)
    }

    /// Temporarily restores Windows cursors (e.g. during manual pause or fullscreen game)
    /// while preserving `desired_mode` so `resume()` can re-apply seamlessly.
    pub fn suspend(&mut self) {
        if !self.suspended {
            self.suspended = true;
            self.restore_only();
        }
    }

    pub fn resume(&mut self) {
        if self.suspended {
            self.suspended = false;
            let mode = self.desired_mode;
            let _ = self.apply_mode(mode);
        }
    }

    pub fn disable_hide(&mut self) {
        self.desired_mode = CursorMode::ShowDefault;
        self.suspended = false;
        self.restore_only();
    }

    fn ensure_watcher(&mut self) -> bool {
        if let Some(child) = self.watcher.as_mut() {
            if matches!(child.try_wait(), Ok(None)) {
                return true;
            }
            self.watcher = None;
        }
        let pid = std::process::id();
        let watcher = std::env::current_exe().ok().and_then(|exe| {
            Command::new(exe)
                .arg("--watch")
                .arg(pid.to_string())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .ok()
        });
        if watcher.is_some() {
            self.watcher = watcher;
            true
        } else {
            false
        }
    }

    fn stop_watcher(&mut self) {
        if let Some(mut child) = self.watcher.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn restore_only(&mut self) {
        if self.active_mode.hides_pointer() {
            restore_system_cursors();
            self.active_mode = CursorMode::ShowDefault;
        }
        self.stop_watcher();
    }

    fn apply_mode(&mut self, mode: CursorMode) -> bool {
        if self.active_mode == mode {
            return true;
        }

        if !mode.hides_pointer() {
            self.restore_only();
            return true;
        }

        // Always restore first so switching HideAll -> HidePointerOnly un-hides IBEAM/resize cursors!
        if self.active_mode.hides_pointer() {
            restore_system_cursors();
            self.active_mode = CursorMode::ShowDefault;
        }

        // Mandatory safety watcher BEFORE replacing any system cursor
        if !self.ensure_watcher() {
            return false;
        }

        let target_ids = cursor_ids_for_mode(mode);

        // Create a 32x32 completely transparent cursor (AND = 0xFF, XOR = 0x00).
        let and_mask = [0xFFu8; 32 * 4];
        let xor_mask = [0x00u8; 32 * 4];
        let base_cursor: HCURSOR = unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            CreateCursor(
                hinst,
                0,
                0,
                32,
                32,
                and_mask.as_ptr().cast(),
                xor_mask.as_ptr().cast(),
            )
        };
        if base_cursor.is_null() {
            self.stop_watcher();
            return false;
        }

        let mut applied_any = false;
        for &cid in target_ids {
            unsafe {
                let dup = CopyIcon(base_cursor);
                if !dup.is_null() {
                    if SetSystemCursor(dup, cid) != 0 {
                        applied_any = true;
                    } else {
                        DestroyCursor(dup);
                    }
                }
            }
        }
        unsafe {
            DestroyCursor(base_cursor);
        }

        if applied_any {
            self.active_mode = mode;
            true
        } else {
            restore_system_cursors();
            self.stop_watcher();
            false
        }
    }
}

impl Drop for CursorHider {
    fn drop(&mut self) {
        self.disable_hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cursor_ids_for_mode() {
        assert!(cursor_ids_for_mode(CursorMode::ShowDefault).is_empty());

        let ptr_only = cursor_ids_for_mode(CursorMode::HidePointerOnly);
        assert_eq!(ptr_only, &[32512, 32649]);
        assert!(!ptr_only.contains(&OCR_IBEAM));
        assert!(!ptr_only.contains(&OCR_SIZEWE));

        let all = cursor_ids_for_mode(CursorMode::HideAll);
        assert!(all.contains(&OCR_NORMAL));
        assert!(all.contains(&OCR_HAND));
        assert!(all.contains(&OCR_IBEAM));
        assert!(all.len() >= 13);
    }
}
