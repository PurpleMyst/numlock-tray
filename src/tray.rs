use std::ptr;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};

use crate::util;

// Hardcoded GUID for this app's tray icon – never generated at runtime.
const TRAY_GUID: GUID = GUID {
    data1: 0x4a7b3d2c,
    data2: 0x1e8f,
    data3: 0x4b6a,
    data4: [0x87, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde],
};

/// App-defined callback message for tray icon notifications.
pub const WM_TRAYICON: u32 = 0x0401; // WM_USER + 1

/// Command IDs for menu items (must not conflict with each other).
pub const CMD_QUIT: usize = 1001;

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// Return the correct `NOTIFYICONDATAW` size for `NOTIFYICON_VERSION_4`.
#[inline]
fn nid_size() -> u32 {
    std::mem::size_of::<NOTIFYICONDATAW>() as u32
}

fn make_nid_base(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = nid_size();
    nid.hWnd = hwnd;
    nid.guidItem = TRAY_GUID;
    nid
}

unsafe fn set_focus(hwnd: HWND) {
    let mut nid = make_nid_base(hwnd);
    nid.uFlags = NIF_GUID;
    Shell_NotifyIconW(NIM_SETFOCUS, &nid);
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Add a tray icon with the given icon handle and tooltip text.
///
/// Sets `*tray_added` to `true` on success. Also calls `NIM_SETVERSION`.
pub unsafe fn add_tray_icon(hwnd: HWND, hicon: HICON, tip: &str, tray_added: &mut bool) {
    let mut nid = make_nid_base(hwnd);
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP | NIF_GUID;
    nid.uCallbackMessage = WM_TRAYICON;
    nid.hIcon = hicon;
    util::copy_to_fixed_u16(tip, &mut nid.szTip);

    let ok = Shell_NotifyIconW(NIM_ADD, &nid) == TRUE;
    if ok {
        *tray_added = true;
        // Set version for modern behaviour
        nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &nid);
    } else {
        *tray_added = false;
    }
}

/// Modify the tray icon's icon and/or tooltip.
///
/// On failure, attempts to re-add the icon.
pub unsafe fn modify_tray_icon(hwnd: HWND, hicon: HICON, tip: &str, tray_added: &mut bool) {
    let mut nid = make_nid_base(hwnd);
    nid.uFlags = NIF_ICON | NIF_TIP | NIF_SHOWTIP | NIF_GUID;
    nid.hIcon = hicon;
    util::copy_to_fixed_u16(tip, &mut nid.szTip);

    if Shell_NotifyIconW(NIM_MODIFY, &nid) != TRUE {
        // NIM_MODIFY failed – try re-adding
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP | NIF_GUID;
        nid.uCallbackMessage = WM_TRAYICON;
        let ok = Shell_NotifyIconW(NIM_ADD, &nid) == TRUE;
        if ok {
            *tray_added = true;
            nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            Shell_NotifyIconW(NIM_SETVERSION, &nid);
        } else {
            *tray_added = false;
        }
    }
}

/// Delete the tray icon.
pub unsafe fn delete_tray_icon(hwnd: HWND) {
    let mut nid = make_nid_base(hwnd);
    nid.uFlags = NIF_GUID;
    Shell_NotifyIconW(NIM_DELETE, &nid);
    // Ignore failure – process is exiting
}

/// Show the right-click context menu.
///
/// This function blocks until the menu is dismissed.
pub unsafe fn show_context_menu(hwnd: HWND) {
    let hmenu = CreatePopupMenu();
    if hmenu.is_null() {
        return;
    }

    let quit_wide = util::to_u16s("Quit");

    if AppendMenuW(hmenu, MF_STRING, CMD_QUIT, quit_wide.as_ptr()) == 0 {
        DestroyMenu(hmenu);
        return;
    }

    let mut pt: POINT = std::mem::zeroed();
    if GetCursorPos(&mut pt) == 0 {
        DestroyMenu(hmenu);
        return;
    }

    // Get the monitor work area, excluding the taskbar.
    let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;

    if GetMonitorInfoW(monitor, &mut mi) != 0 {
        // If the click is on the taskbar, clamp the anchor point back into
        // the usable desktop area. This avoids the menu being placed under
        // the taskbar.
        pt.x = pt.x.clamp(mi.rcWork.left, mi.rcWork.right - 1);
        pt.y = pt.y.clamp(mi.rcWork.top, mi.rcWork.bottom - 1);
    }

    // Make the hidden owner temporarily topmost so the popup wins the Z-order
    // fight against the taskbar.
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
    );

    SetForegroundWindow(hwnd);

    TrackPopupMenu(
        hmenu,
        TPM_RIGHTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_WORKAREA,
        pt.x,
        pt.y,
        0,
        hwnd,
        ptr::null(),
    );

    PostMessageW(hwnd, WM_NULL, 0, 0);

    SetWindowPos(
        hwnd,
        HWND_NOTOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
    );

    DestroyMenu(hmenu);
    set_focus(hwnd);
}
