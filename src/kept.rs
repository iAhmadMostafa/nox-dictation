//! What is kept between days: a few choices and the list of somebody's own words, in the registry. Never a sound, and never
//! what was said.

use crate::{keys::Trigger, tongues::{self, Lang}, win};

pub const NAME: &str = "Nox Dictation";
pub const KEY: &str = r"Software\Nox Dictation";
pub const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// The language that is heard; `None` lets the engine tell from the voice.
pub fn lang() -> Option<Lang> {
    win::read(KEY, "Lang").and_then(|c| Lang::of(&c)).filter(|l| tongues::here(l.it().pack))
}

pub fn set_lang(l: Option<Lang>) {
    win::write(KEY, "Lang", l.map_or("auto", |l| l.it().code));
}

/// «My words», as they were typed.
pub fn words() -> String {
    win::read(KEY, "Words").unwrap_or_default()
}

pub fn set_words(s: &str) -> bool {
    win::write(KEY, "Words", s)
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
