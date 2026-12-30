//! What is kept between days: a few choices in the registry. Never a sound and never a word.

use crate::{hear::Lang, keys::Trigger, win};

pub const NAME: &str = "Nox Dictation";
pub const KEY: &str = r"Software\Nox Dictation";
pub const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// The language that is heard; `None` lets the engine tell from the voice.
pub fn lang() -> Option<Lang> {
    match win::read(KEY, "Lang").as_deref() {
        Some("ar") => Some(Lang::Ar),
        Some("en") => Some(Lang::En),
        _ => None,
    }
}

pub fn set_lang(l: Option<Lang>) {
    win::write(KEY, "Lang", match l { Some(Lang::Ar) => "ar", Some(Lang::En) => "en", None => "auto" });
}

pub fn trigger() -> Trigger {
    win::read(KEY, "Key").and_then(|s| Trigger::read(&s)).unwrap_or_default()
}

pub fn set_trigger(t: Trigger) {
    win::write(KEY, "Key", &t.write());
}

/// Looking for a newer version once a week; asked nothing else of the network.
pub fn looks() -> bool {
    win::read(KEY, "Looks").as_deref() != Some("no")
}

pub fn set_looks(on: bool) {
    win::write(KEY, "Looks", if on { "yes" } else { "no" });
}

pub fn starts() -> bool {
    win::read(RUN, NAME).is_some()
}

pub fn set_starts(on: bool) {
    if on {
        if let Ok(exe) = std::env::current_exe() {
            win::write(RUN, NAME, &format!("\"{}\" --quiet", exe.display()));
        }
    } else {
        win::forget(RUN, Some(NAME));
    }
}
