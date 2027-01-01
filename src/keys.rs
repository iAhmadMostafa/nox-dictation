//! The key that is held to speak. A modifier alone (the left Alt, to begin with) is followed through raw input, not a
//! keyboard hook: Windows takes a hook away without a word when the program is late once, and a hook makes all typing wait
//! for this program. A key with others beside it (Ctrl + Space), or F1 to F24, is asked of Windows as a hotkey, so the
//! program in front does not receive it too. A button of the mouse can be kept from the program in front by a hook alone (the
//! browser would go back a page each time somebody speaks): there is one only while such a button is the chosen key.

use crate::{win, words::t};
use std::sync::{Arc, atomic::{AtomicBool, AtomicIsize, AtomicU16, AtomicU8, Ordering::Relaxed}, mpsc::channel};
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::*,
    System::Threading::{GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST},
    UI::{Input::{KeyboardAndMouse::*, *}, WindowsAndMessaging::*},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trigger {
    /// A left or right Alt, Ctrl or Shift, or a button of the mouse, by itself.
    Alone(u16),
    /// A key, with these beside it (MOD_ALT, MOD_CONTROL, MOD_SHIFT).
    With(u32, u16),
}

impl Default for Trigger {
    fn default() -> Trigger {
        Trigger::Alone(VK_LMENU)
    }
}

/// A button of the mouse that may be the key: the wheel's, or one of the two at the side. Never those one clicks with.
pub fn button(vk: u16) -> bool {
    [VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2].contains(&vk)
}

/// Is it down? A button that is kept from everybody else is not down for Windows either.
pub fn down(vk: u16) -> bool {
    if button(vk) { DOWN.load(Relaxed) & 1 << vk != 0 } else { win::down(vk) }
}

/// Keys that write or move nothing, and so may be taken by themselves.
fn free_alone(vk: u16) -> bool {
    (VK_F1..=VK_F24).contains(&vk) || [VK_PAUSE, VK_SCROLL, VK_INSERT].contains(&vk)
}

impl Trigger {
    pub fn write(self) -> String {
        match self {
            Trigger::Alone(k) => format!("{k}"),
            Trigger::With(m, k) => format!("{m}+{k}"),
        }
    }

    pub fn read(s: &str) -> Option<Trigger> {
        let t = match s.split_once('+') {
            None => Trigger::Alone(s.parse().ok()?),
            Some((m, k)) => Trigger::With(m.parse().ok()?, k.parse().ok()?),
        };
        t.allowed().then_some(t)
    }

    /// Never a key that would stop somebody from writing.
    pub fn allowed(self) -> bool {
        match self {
            Trigger::Alone(k) => (VK_LSHIFT..=VK_RMENU).contains(&k) || button(k),
            Trigger::With(m, k) => m & !(MOD_ALT | MOD_CONTROL | MOD_SHIFT) == 0 && k > 6 && k < 255 && k != VK_ESCAPE && !(VK_SHIFT..=VK_MENU).contains(&k) && !(VK_LSHIFT..=VK_RMENU).contains(&k) && (free_alone(k) || m & (MOD_ALT | MOD_CONTROL) != 0),
        }
    }

    pub fn name(self) -> String {
        match self {
            Trigger::Alone(k) => match k {
                VK_LMENU => t("Alt الأيسر", "Left Alt"),
                VK_RMENU => t("Alt الأيمن", "Right Alt"),
                VK_LCONTROL => t("Ctrl الأيسر", "Left Ctrl"),
                VK_RCONTROL => t("Ctrl الأيمن", "Right Ctrl"),
                VK_LSHIFT => t("Shift الأيسر", "Left Shift"),
                VK_MBUTTON => t("عجلة الماوس", "Mouse wheel button"),
                VK_XBUTTON1 => t("زر الماوس 4", "Mouse button 4"),
                VK_XBUTTON2 => t("زر الماوس 5", "Mouse button 5"),
                _ => t("Shift الأيمن", "Right Shift"),
            }
            .into(),
            Trigger::With(m, k) => {
                let mut s: Vec<String> = [(MOD_CONTROL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Shift")].iter().filter(|x| m & x.0 != 0).map(|x| x.1.into()).collect();
                s.push(key_name(k));
                s.join(" + ")
            }
        }
    }

    /// The key whose letting go ends the speaking.
    pub fn vk(self) -> u16 {
        match self {
            Trigger::Alone(k) | Trigger::With(_, k) => k,
        }
    }
}

fn key_name(vk: u16) -> String {
    let plain = match vk {
        VK_SPACE => "Space",
        VK_TAB => "Tab",
        VK_RETURN => "Enter",
        VK_BACK => "Backspace",
        VK_INSERT => "Insert",
        VK_DELETE => "Delete",
        VK_HOME => "Home",
        VK_END => "End",
        VK_PRIOR => "Page Up",
        VK_NEXT => "Page Down",
        VK_UP => "↑",
        VK_DOWN => "↓",
        VK_LEFT => "←",
        VK_RIGHT => "→",
        VK_PAUSE => "Pause",
        VK_SCROLL => "Scroll Lock",
        VK_CAPITAL => "Caps Lock",
        VK_F1..=VK_F24 => return format!("F{}", vk - VK_F1 + 1),
        0x30..=0x39 | 0x41..=0x5A => return (vk as u8 as char).to_string(),
        _ => "",
    };
    if !plain.is_empty() {
        return plain.into();
    }
    let mut b = [0u16; 40];
    unsafe { GetKeyNameTextW((MapVirtualKeyW(vk as u32, 0) << 16) as i32, b.as_mut_ptr(), 40) };
    let s = win::from_w(&b);
    if s.is_empty() { format!("#{vk}") } else { s }
}

/// The modifiers that are down now, but for `own`.
pub fn beside(own: u16) -> u32 {
    let d = |a: u16, b: u16| (a != own && win::down(a)) || (b != own && win::down(b));
    (if d(VK_LMENU, VK_RMENU) { MOD_ALT } else { 0 }) | (if d(VK_LCONTROL, VK_RCONTROL) { MOD_CONTROL } else { 0 }) | (if d(VK_LSHIFT, VK_RSHIFT) { MOD_SHIFT } else { 0 }) | (if d(VK_LWIN, VK_RWIN) { MOD_WIN } else { 0 })
}

/// Raw input of the keyboard always, of the mouse only while the key is held.
pub fn listen(to: HWND, mouse: bool, on: bool) {
    let d = RAWINPUTDEVICE { usUsagePage: 1, usUsage: if mouse { 2 } else { 6 }, dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE }, hwndTarget: if on { to } else { null_mut() } };
    unsafe { RegisterRawInputDevices(&d, 1, size_of::<RAWINPUTDEVICE>() as u32) };
}

pub enum Raw {
    /// Which key, its left or right told apart, and whether it goes down.
    Key(u16, bool),
    /// A click or the wheel.
    Mouse,
}

pub fn raw(l: LPARAM) -> Option<Raw> {
    unsafe {
        let mut r: RAWINPUT = std::mem::zeroed();
        let mut n = size_of::<RAWINPUT>() as u32;
        if GetRawInputData(l as HRAWINPUT, RID_INPUT, &mut r as *mut _ as *mut _, &mut n, size_of::<RAWINPUTHEADER>() as u32) as i32 <= 0 {
            return None;
        }
        if r.header.dwType == RIM_TYPEMOUSE {
            return (r.data.mouse.Anonymous.Anonymous.usButtonFlags != 0).then_some(Raw::Mouse);
        }
        if r.header.dwType != RIM_TYPEKEYBOARD {
            return None;
        }
        let k = r.data.keyboard;
        if k.VKey == 0xFF || k.ExtraInformation == win::MINE as u32 {
            return None;
        }
        let right = k.Flags as u32 & RI_KEY_E0 != 0;
        let vk = match k.VKey {
            VK_MENU => if right { VK_RMENU } else { VK_LMENU },
            VK_CONTROL => if right { VK_RCONTROL } else { VK_LCONTROL },
            VK_SHIFT => if k.MakeCode == 0x36 { VK_RSHIFT } else { VK_LSHIFT },
            v => v,
        };
        Some(Raw::Key(vk, k.Flags as u32 & RI_KEY_BREAK == 0))
    }
}

/// While somebody speaks, the keyboard goes on repeating the key. Programs made like Claude (Electron) then take the letting
/// go of Alt for a wish to open their menu, and the pasted words go to the menu. So the repeats are kept back, only while the
/// microphone is open, on a thread that does nothing else.
pub struct Shield(Arc<AtomicBool>);

static HELD: AtomicU16 = AtomicU16::new(0);

impl Shield {
    pub fn new(vk: u16) -> Shield {
        let over = Arc::new(AtomicBool::new(false));
        let mine = over.clone();
        HELD.store(vk, Relaxed);
        std::thread::spawn(move || unsafe {
            let h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(repeat), win::instance(), 0);
            let timer = SetTimer(null_mut(), 0, 30, None);
            let mut m: MSG = std::mem::zeroed();
            while !mine.load(Relaxed) && GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&m);
            }
            KillTimer(null_mut(), timer);
            UnhookWindowsHookEx(h);
        });
        Shield(over)
    }
}

impl Drop for Shield {
    fn drop(&mut self) {
        HELD.store(0, Relaxed);
        self.0.store(true, Relaxed);
    }
}

unsafe extern "system" fn repeat(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let going_down = matches!(w as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        if code >= 0 && going_down && (*(l as *const KBDLLHOOKSTRUCT)).vkCode == HELD.load(Relaxed) as u32 {
            return 1;
        }
        CallNextHookEx(null_mut(), code, w, l)
    }
}

/// The buttons of the mouse that are kept (a bit for each), those that are down, and who is told.
static KEPT: AtomicU8 = AtomicU8::new(0);
static DOWN: AtomicU8 = AtomicU8::new(0);
static TOLD: AtomicIsize = AtomicIsize::new(0);

/// Sent to the window that asked: which button, and whether it goes down.
pub const BUTTON: u32 = WM_APP + 9;

/// Follows the mouse, on a thread that does nothing else, so that the pointer never waits.
pub struct Buttons(u32);

impl Buttons {
    pub fn new(to: HWND) -> Option<Buttons> {
        TOLD.store(to as isize, Relaxed);
        let (say, said) = channel();
        std::thread::spawn(move || unsafe {
            let mut m: MSG = std::mem::zeroed();
            // Makes the thread one that can be written to, before its number is given.
            PeekMessageW(&mut m, null_mut(), 0, 0, PM_NOREMOVE);
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
            let h = SetWindowsHookExW(WH_MOUSE_LL, Some(click), win::instance(), 0);
            let _ = say.send((!h.is_null()).then(|| GetCurrentThreadId()));
            while !h.is_null() && GetMessageW(&mut m, null_mut(), 0, 0) > 0 {}
            UnhookWindowsHookEx(h);
            DOWN.store(0, Relaxed);
        });
        said.recv().ok().flatten().map(Buttons)
    }

    /// Only these are kept; the rest go where they went.
    pub fn keep(all: impl Iterator<Item = u16>) {
        KEPT.store(all.filter(|&k| button(k)).fold(0, |b, k| b | 1 << k), Relaxed);
    }

    pub fn kept() -> bool {
        KEPT.load(Relaxed) != 0
    }
}

impl Drop for Buttons {
    fn drop(&mut self) {
        unsafe { PostThreadMessageW(self.0, WM_QUIT, 0, 0) };
    }
}

unsafe extern "system" fn click(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 && w as u32 != WM_MOUSEMOVE {
            let side = || if (*(l as *const MSLLHOOKSTRUCT)).mouseData >> 16 == 1 { VK_XBUTTON1 } else { VK_XBUTTON2 };
            let what = match w as u32 {
                WM_MBUTTONDOWN => Some((VK_MBUTTON, true)),
                WM_MBUTTONUP => Some((VK_MBUTTON, false)),
                WM_XBUTTONDOWN => Some((side(), true)),
                WM_XBUTTONUP => Some((side(), false)),
                _ => None,
            };
            if let Some((vk, down)) = what {
                let bit = 1u8 << vk;
                // A button that was let through going down is let through coming up, and the other way round.
                let ours = if down { KEPT.load(Relaxed) & bit != 0 } else { DOWN.load(Relaxed) & bit != 0 };
                if ours {
                    if down { DOWN.fetch_or(bit, Relaxed) } else { DOWN.fetch_and(!bit, Relaxed) };
                    PostMessageW(TOLD.load(Relaxed) as HWND, BUTTON, vk as WPARAM, down as LPARAM);
                    return 1;
                }
            }
        }
        CallNextHookEx(null_mut(), code, w, l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_key_comes_back_the_same() {
        for t in [Trigger::default(), Trigger::Alone(VK_RCONTROL), Trigger::Alone(VK_XBUTTON1), Trigger::With(0, VK_F8), Trigger::With(MOD_CONTROL | MOD_SHIFT, VK_SPACE)] {
            assert_eq!(Trigger::read(&t.write()), Some(t));
        }
    }

    #[test]
    fn no_key_that_somebody_writes_with() {
        for t in ["65", "0+65", "0+32", "4+65", "0+13", "2+27", "91", "", "x", "2+18", "1", "2", "3", "7", "2+5"] {
            assert_eq!(Trigger::read(t), None, "{t}");
        }
    }
}
