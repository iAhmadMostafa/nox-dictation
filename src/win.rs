//! Small things asked of Windows in more than one place.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    System::{DataExchange::*, LibraryLoader::*, Memory::*, Registry::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

/// Text as Windows takes it.
pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn from_w(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())])
}

pub fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(null()) }
}

/// A function of a library that not every Windows has.
pub fn proc(dll: &str, name: &str) -> Option<unsafe extern "system" fn() -> isize> {
    let name: Vec<u8> = name.bytes().chain([0]).collect();
    unsafe {
        let m = LoadLibraryExW(w(dll).as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if m.is_null() { None } else { GetProcAddress(m, name.as_ptr()) }
    }
}

pub fn down(vk: u16) -> bool {
    unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 }
}

/// Marks the keys this program sends, so that it does not hear itself.
pub const MINE: usize = 0x4E4F5844;

fn send(keys: &[(u16, bool)]) {
    let all: Vec<INPUT> = keys
        .iter()
        .map(|&(vk, up)| {
            let mut i: INPUT = unsafe { std::mem::zeroed() };
            i.r#type = INPUT_KEYBOARD;
            i.Anonymous.ki = KEYBDINPUT {
                wVk: vk,
                wScan: unsafe { MapVirtualKeyW(vk as u32, 0) } as u16,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: MINE,
            };
            i
        })
        .collect();
    unsafe { SendInput(all.len() as u32, all.as_ptr(), size_of::<INPUT>() as i32) };
}

pub fn paste() {
    send(&[(VK_CONTROL, false), (b'V' as u16, false), (b'V' as u16, true), (VK_CONTROL, true)]);
}

/// A key that means nothing, sent while Alt is down: let go alone, Alt would open the menu of the program in front and take
/// the words' place away.
pub fn quiet_alt() {
    send(&[(0xE8, false), (0xE8, true)]);
}

pub fn copy(owner: HWND, text: &str) -> bool {
    let b = w(text);
    unsafe {
        if !(0..8).any(|i| {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            OpenClipboard(owner) != 0
        }) {
            return false;
        }
        EmptyClipboard();
        let m = GlobalAlloc(GMEM_MOVEABLE, b.len() * 2);
        let p = GlobalLock(m) as *mut u16;
        let mut ok = !p.is_null();
        if ok {
            std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
            GlobalUnlock(m);
            ok = !SetClipboardData(13, m).is_null();
        }
        CloseClipboard();
        ok
    }
}

/// The window somebody writes in now, and whether what they are in is a box for a password (as far as Windows itself knows).
pub fn front() -> usize {
    unsafe { GetForegroundWindow() as usize }
}

pub fn secret() -> bool {
    unsafe {
        let mut g: GUITHREADINFO = std::mem::zeroed();
        g.cbSize = size_of::<GUITHREADINFO>() as u32;
        if GetGUIThreadInfo(GetWindowThreadProcessId(GetForegroundWindow(), null_mut()), &mut g) == 0 || g.hwndFocus.is_null() {
            return false;
        }
        let mut b = [0u16; 32];
        GetClassNameW(g.hwndFocus, b.as_mut_ptr(), 32);
        from_w(&b).to_lowercase().contains("edit") && GetWindowLongW(g.hwndFocus, GWL_STYLE) as u32 & 0x20 != 0
    }
}

/// A value of the current user's registry.
pub fn read(key: &str, name: &str) -> Option<String> {
    let (key, name, mut n) = (w(key), w(name), 0u32);
    let ask = |b: *mut c_void, n: &mut u32| unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), b, n) };
    if ask(null_mut(), &mut n) != 0 {
        return None;
    }
    let mut b = vec![0u16; n as usize / 2 + 2];
    n = b.len() as u32 * 2;
    let r = ask(b.as_mut_ptr() as *mut c_void, &mut n);
    (r == 0).then(|| from_w(&b))
}

pub fn write(key: &str, name: &str, value: &str) -> bool {
    let v = w(value);
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, w(key).as_ptr(), w(name).as_ptr(), REG_SZ, v.as_ptr() as *const c_void, v.len() as u32 * 2) == 0 }
}

pub fn write_number(key: &str, name: &str, v: u32) {
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, w(key).as_ptr(), w(name).as_ptr(), REG_DWORD, &v as *const u32 as *const c_void, 4) };
}

pub fn read_number(key: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w(key).as_ptr(), w(name).as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut v as *mut u32 as *mut c_void, &mut n) };
    (r == 0).then_some(v)
}

pub fn forget(key: &str, name: Option<&str>) {
    unsafe {
        match name {
            Some(n) => RegDeleteKeyValueW(HKEY_CURRENT_USER, w(key).as_ptr(), w(n).as_ptr()),
            None => RegDeleteTreeW(HKEY_CURRENT_USER, w(key).as_ptr()),
        }
    };
}

/// A page of Windows' settings.
pub fn visit(page: &str) {
    unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(null_mut(), w("open").as_ptr(), w(page).as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

/// A window class, and a window of it.
pub fn window(class: &str, proc: WNDPROC, title: &str, style: u32, ex: u32, r: (i32, i32, i32, i32), parent: HWND) -> HWND {
    unsafe {
        let name = w(class);
        let c = WNDCLASSW {
            style: 0,
            lpfnWndProc: proc,
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance(),
            hIcon: LoadIconW(instance(), 1 as *const u16),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: name.as_ptr(),
        };
        RegisterClassW(&c);
        CreateWindowExW(ex, name.as_ptr(), w(title).as_ptr(), style, r.0, r.1, r.2, r.3, parent, null_mut(), instance(), null())
    }
}

pub type Com = *mut c_void;

/// The function at place `i` of a COM object's table.
#[macro_export]
macro_rules! com {
    ($o:expr, $i:expr, ($($t:ty),*), $($a:expr),*) => {{
        let f: unsafe extern "system" fn($crate::win::Com, $($t),*) -> i32 = std::mem::transmute(std::ptr::read((std::ptr::read($o as *const *const *const std::ffi::c_void)).add($i)));
        f($o, $($a),*)
    }};
}

/// A COM object, let go by itself.
pub struct Held(pub Com);

impl Drop for Held {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { com!(self.0, 2, (),) };
        }
    }
}
