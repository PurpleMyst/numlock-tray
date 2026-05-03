use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_NUMLOCK};

/// Returns `true` if Num Lock is currently toggled ON.
///
/// Uses `GetKeyState` and checks only the low-order toggle bit.
/// This is the intended Win32 API path for toggle-key state, but the app
/// must still be manually tested while backgrounded.
pub fn is_numlock_on() -> bool {
    unsafe { (GetKeyState(VK_NUMLOCK as i32) & 1) != 0 }
}
