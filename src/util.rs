use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

/// Convert a Rust string to a null-terminated UTF-16 vector.
pub fn to_u16s(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Copy a Rust string into a fixed-size `u16` buffer, null-terminated.
/// The buffer should have room for at least `s.len()` code units plus a null terminator.
/// If the string doesn't fit, it is truncated.
pub fn copy_to_fixed_u16(s: &str, buf: &mut [u16]) {
    let utf16: Vec<u16> = OsStr::new(s).encode_wide().collect();
    let max_len = buf.len().saturating_sub(1);
    let len = utf16.len().min(max_len);
    buf[..len].copy_from_slice(&utf16[..len]);
    buf[len] = 0;
}
