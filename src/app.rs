//! Core application state, window procedure, and message loop.

use std::mem;
use std::ptr;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::{icons, keyboard, tray, util};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

#[allow(dead_code)]
const APP_NAME: &str = "NumLock Tray";
const POLL_INTERVAL_MS: u32 = 1000;
const TIMER_ID: usize = 1;

/// Resource IDs (must match resources/app.rc).
const IDI_NUMLOCK_ON: usize = 100;
const IDI_NUMLOCK_OFF: usize = 101;

// ---------------------------------------------------------------------------
// App state stored in GWLP_USERDATA
// ---------------------------------------------------------------------------

struct AppState {
    #[allow(dead_code)]
    hwnd: HWND,
    taskbar_created_msg: u32,
    icon_on: HICON,
    icon_off: HICON,
    last_numlock_state: Option<bool>,
    tray_added: bool,
}

// ---------------------------------------------------------------------------
// App public API
// ---------------------------------------------------------------------------

pub struct App {
    #[allow(dead_code)]
    hwnd: HWND,
}

impl App {
    pub fn new() -> Self {
        Self {
            hwnd: ptr::null_mut(),
        }
    }

    /// Create the hidden window and run the message loop.
    /// Does not return until the window is destroyed.
    pub fn run(&mut self) {
        unsafe {
            let hinstance = GetModuleHandleW(ptr::null());
            if hinstance.is_null() {
                std::process::exit(1);
            }

            // Register window class
            let class_name = util::to_u16s("NumLockTrayWndClass");
            let wc = WNDCLASSEXW {
                cbSize: mem::size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: ptr::null_mut(),
                hCursor: ptr::null_mut(),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: ptr::null_mut(),
            };

            if RegisterClassExW(&wc) == 0 {
                std::process::exit(1);
            }

            // Create the hidden top-level window
            let window_name = util::to_u16s(APP_NAME);
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                window_name.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                0,
                0,
                ptr::null_mut(), // no parent
                ptr::null_mut(), // no menu
                hinstance,
                ptr::null(),
            );

            if hwnd.is_null() {
                std::process::exit(1);
            }

            self.hwnd = hwnd;

            // Message loop
            let mut msg: MSG = mem::zeroed();
            loop {
                let ret = GetMessageW(&mut msg, ptr::null_mut(), 0, 0);

                if ret == -1 {
                    std::process::exit(1);
                }

                if ret == 0 {
                    break;
                }

                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// State helpers
// ---------------------------------------------------------------------------

unsafe fn get_state_ptr(hwnd: HWND) -> *mut AppState {
    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState
}

unsafe fn get_state(hwnd: HWND) -> &'static mut AppState {
    let ptr = get_state_ptr(hwnd);
    debug_assert!(!ptr.is_null(), "get_state called before WM_CREATE");
    &mut *ptr
}

unsafe fn free_state(hwnd: HWND) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    if ptr != 0 {
        let _ = Box::from_raw(ptr as *mut AppState);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    }
}

// ---------------------------------------------------------------------------
// Window procedure
// ---------------------------------------------------------------------------

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Handle TaskbarCreated first (before WM_CREATE we can't use the helper)
    if msg > 0 {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        if ptr != 0 {
            let state = &mut *(ptr as *mut AppState);
            if msg == state.taskbar_created_msg {
                // Explorer restarted – re-add tray icon
                state.tray_added = false;
                let is_on = keyboard::is_numlock_on();
                let hicon = if is_on { state.icon_on } else { state.icon_off };
                let tip = if is_on {
                    "Num Lock: ON"
                } else {
                    "Num Lock: OFF"
                };
                tray::add_tray_icon(hwnd, hicon, tip, &mut state.tray_added);
                state.last_numlock_state = Some(is_on);
                return 0;
            }
        }
    }

    match msg {
        WM_CREATE => on_create(hwnd, lparam),
        WM_TIMER => on_timer(hwnd, wparam),
        tray::WM_TRAYICON => on_tray_icon(hwnd, wparam, lparam),
        WM_COMMAND => on_command(hwnd, wparam),
        WM_DESTROY => on_destroy(hwnd),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ---------------------------------------------------------------------------
// Message handlers
// ---------------------------------------------------------------------------

unsafe fn on_create(hwnd: HWND, lparam: LPARAM) -> LRESULT {
    let hinstance = {
        // Extract hInstance from CREATESTRUCTW, or fall back to GetModuleHandleW
        let cs = &*(lparam as *const CREATESTRUCTW);
        cs.hInstance
    };

    // Register TaskbarCreated system message
    let taskbar_msg_name = util::to_u16s("TaskbarCreated");
    let taskbar_msg = RegisterWindowMessageW(taskbar_msg_name.as_ptr());
    if taskbar_msg == 0 {
        return -1;
    }

    // Load embedded icons
    let icon_on = icons::load_icon(hinstance, IDI_NUMLOCK_ON);
    let icon_off = icons::load_icon(hinstance, IDI_NUMLOCK_OFF);

    if icon_on.is_null() || icon_off.is_null() {
        return -1;
    }

    let state = Box::new(AppState {
        hwnd,
        taskbar_created_msg: taskbar_msg,
        icon_on,
        icon_off,
        last_numlock_state: None,
        tray_added: false,
    });

    // Store state in window user data
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

    // Now the helper works
    let state = get_state(hwnd);

    // Initial Num Lock state
    let is_on = keyboard::is_numlock_on();
    let hicon = if is_on { state.icon_on } else { state.icon_off };
    let tip = if is_on {
        "Num Lock: ON"
    } else {
        "Num Lock: OFF"
    };

    // Add tray icon
    tray::add_tray_icon(hwnd, hicon, tip, &mut state.tray_added);
    state.last_numlock_state = Some(is_on);

    // Start the polling timer
    if SetTimer(hwnd, TIMER_ID, POLL_INTERVAL_MS, None) == 0 {
        return -1;
    }

    0
}

unsafe fn on_timer(hwnd: HWND, wparam: WPARAM) -> LRESULT {
    // Ignore timer messages with a different ID
    if wparam != TIMER_ID {
        return 0;
    }

    let state = get_state(hwnd);
    let current = keyboard::is_numlock_on();

    let hicon = if current {
        state.icon_on
    } else {
        state.icon_off
    };
    let tip = if current {
        "Num Lock: ON"
    } else {
        "Num Lock: OFF"
    };

    if !state.tray_added {
        tray::add_tray_icon(hwnd, hicon, tip, &mut state.tray_added);
        state.last_numlock_state = Some(current);
        return 0;
    }

    let changed = state
        .last_numlock_state
        .map(|prev| prev != current)
        .unwrap_or(true);

    if changed {
        state.last_numlock_state = Some(current);
        tray::modify_tray_icon(hwnd, hicon, tip, &mut state.tray_added);
    }

    0
}

unsafe fn on_tray_icon(hwnd: HWND, _wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let event = (lparam as u32) & 0xFFFF;

    match event {
        WM_RBUTTONUP | WM_CONTEXTMENU => {
            tray::show_context_menu(hwnd);
        }
        _ => {}
    }

    0
}

unsafe fn on_command(hwnd: HWND, wparam: WPARAM) -> LRESULT {
    let cmd = wparam & 0xFFFF;

    match cmd {
        tray::CMD_QUIT => {
            DestroyWindow(hwnd);
        }
        _ => {}
    }

    0
}

unsafe fn on_destroy(hwnd: HWND) -> LRESULT {
    let state_ptr = get_state_ptr(hwnd);

    if !state_ptr.is_null() {
        let state = &mut *state_ptr;

        KillTimer(hwnd, TIMER_ID);

        if state.tray_added {
            tray::delete_tray_icon(hwnd);
        }

        icons::destroy_icon(state.icon_on);
        icons::destroy_icon(state.icon_off);

        free_state(hwnd);
    }

    PostQuitMessage(0);
    0
}
