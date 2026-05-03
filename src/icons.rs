use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Load an icon from the module's embedded resources by numeric resource ID.
/// Uses the system small icon metrics for tray-appropriate sizing.
///
/// # Safety
/// `hinstance` must be a valid module handle.
pub unsafe fn load_icon(hinstance: HINSTANCE, resource_id: usize) -> HICON {
    let cx = GetSystemMetrics(SM_CXSMICON);
    let cy = GetSystemMetrics(SM_CYSMICON);
    LoadImageW(
        hinstance,
        resource_id as *const u16, // MAKEINTRESOURCEW
        IMAGE_ICON,
        cx,
        cy,
        0,
    ) as HICON
}

/// Destroy an icon handle that was loaded without `LR_SHARED`.
///
/// # Safety
/// The icon handle must not be in use after destruction.
pub unsafe fn destroy_icon(icon: HICON) {
    if !icon.is_null() {
        DestroyIcon(icon);
    }
}
