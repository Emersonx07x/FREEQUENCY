//! Honor a direct tray restore request without changing the window's normal Z-order policy.
#![allow(unsafe_code)]

use std::ffi::c_void;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, IsIconic, IsWindowVisible, SetForegroundWindow,
};

/// Must be called on the UI thread, with the current live HWND of the GTK window,
/// immediately after a user-requested presentation. Windows may refuse the request;
/// never bypass that decision with topmost or synthetic keyboard input.
pub fn request_window_foreground(handle: *mut c_void) -> bool {
    if handle.is_null() {
        return false;
    }
    let window = HWND(handle);
    // SAFETY: GTK owns the HWND and the caller holds its surface during this call.
    // These Win32 functions do not dereference caller-provided memory.
    unsafe {
        if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
            return false;
        }
        GetForegroundWindow() == window || SetForegroundWindow(window).as_bool()
    }
}
