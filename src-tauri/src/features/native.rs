use super::R;
use std::{ffi::OsStr, os::windows::ffi::OsStrExt, ptr::null_mut};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}
pub fn approve(text: &str) -> R<()> {
    let body = wide(text.as_ref());
    let title = wide(OsStr::new("Confirm Git operation"));
    // Both terminated strings remain live through the modal call.
    if unsafe {
        MessageBoxW(
            null_mut(),
            body.as_ptr(),
            title.as_ptr(),
            MB_OKCANCEL | MB_DEFBUTTON2 | MB_ICONWARNING,
        )
    } == IDOK
    {
        Ok(())
    } else {
        Err("Cancelled")
    }
}
