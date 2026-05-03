//! NumLock Tray – Lightweight Windows Num Lock tray indicator.
//!
//! This application runs in the notification area / system tray and shows the
//! current Num Lock state using a timer-based polling design.

#![windows_subsystem = "windows"]

mod app;
mod icons;
mod keyboard;
mod tray;
mod util;

use std::ptr;
use app::App;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;

const MUTEX_NAME: &str = "Local\\NumLockTray-4a7b3d2c-1e8f-4b6a-8712-3456789abcde";

fn main() {
    // Prevent duplicate instances using a named mutex.
    unsafe {
        let name = util::to_u16s(MUTEX_NAME);
        let handle = CreateMutexW(ptr::null_mut(), 0, name.as_ptr());
        if handle.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            // Another instance is already running, or creation failed.
            if !handle.is_null() {
                windows_sys::Win32::Foundation::CloseHandle(handle);
            }
            return;
        }
        // Handle intentionally leaked — closed by OS on process exit.
    }

    let mut app = App::new();
    app.run();
}
