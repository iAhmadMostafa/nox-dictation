//! Every word the program shows, in Arabic and in English side by side.

use crate::{kept::KEY, win};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

static FACE: AtomicU8 = AtomicU8::new(0);

/// Is the program's face Arabic? As Windows' own, until it is chosen.
pub fn arabic() -> bool {
    if FACE.load(Relaxed) == 0 {
        let ar = match win::read(KEY, "Face").as_deref() {
            Some("ar") => true,
            Some("en") => false,
            _ => unsafe { GetUserDefaultUILanguage() & 0x3FF == 1 },
        };
        FACE.store(1 + ar as u8, Relaxed);
    }
    FACE.load(Relaxed) == 2
}

pub fn set_arabic(ar: bool) {
    win::write(KEY, "Face", if ar { "ar" } else { "en" });
    FACE.store(1 + ar as u8, Relaxed);
}

pub fn t(ar: &'static str, en: &'static str) -> &'static str {
    if arabic() { ar } else { en }
}
