use std::ptr;
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE},
    System::Threading::CreateMutexW,
    UI::WindowsAndMessaging::{
        FindWindowW, GetSystemMetrics, SetForegroundWindow, ShowWindow, SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_RESTORE,
    },
};

const MUTEX_NAME: &str = "Local\\NotepadOfExileMini.SingleInstance";
const WINDOW_TITLE: &str = "Notepad of Exile Mini";

pub struct SingleInstance(HANDLE);

impl SingleInstance {
    pub fn acquire() -> Result<Option<Self>, String> {
        let name = wide(MUTEX_NAME);
        let handle = unsafe { CreateMutexW(ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(format!("CreateMutexW failed: {}", unsafe { GetLastError() }));
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(handle) };
            return Ok(None);
        }
        Ok(Some(Self(handle)))
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub fn focus_existing() {
    let title = wide(WINDOW_TITLE);
    let window = unsafe { FindWindowW(ptr::null(), title.as_ptr()) };
    if !window.is_null() {
        unsafe {
            ShowWindow(window, SW_RESTORE);
            SetForegroundWindow(window);
        }
    }
}

pub fn position_is_visible(x: f32, y: f32, width: f32, height: f32) -> bool {
    let left = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) } as f32;
    let top = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) } as f32;
    let right = left + unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) } as f32;
    let bottom = top + unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) } as f32;
    x + width > left + 32.0
        && x < right - 32.0
        && y + height > top + 24.0
        && y < bottom - 24.0
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
