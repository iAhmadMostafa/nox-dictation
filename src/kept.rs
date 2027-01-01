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

/// The language that is written when somebody wants another than the one that was said.
pub fn target() -> Lang {
    win::read(KEY, "To").and_then(|c| Lang::of(&c)).unwrap_or(tongues::ENGLISH)
}

pub fn set_target(l: Lang) {
    win::write(KEY, "To", l.it().code);
}

/// Which of the two the window was left on: `true`, the translation.
pub fn turning() -> bool {
    win::read(KEY, "Page").as_deref() == Some("turn")
}

pub fn set_turning(on: bool) {
    win::write(KEY, "Page", if on { "turn" } else { "say" });
}

/// The card with the keys was shown once.
pub fn seen() -> bool {
    win::read_number(KEY, "Seen") == Some(1)
}

pub fn set_seen() {
    win::write_number(KEY, "Seen", 1);
}

/// The microphone that was chosen; `None` takes the one that hears.
pub fn mic() -> Option<String> {
    win::read(KEY, "Mic").filter(|m| !m.is_empty())
}

pub fn set_mic(id: Option<&str>) {
    win::write(KEY, "Mic", id.unwrap_or(""));
}

/// English words inside Arabic in English letters; only for whoever asks for it.
pub fn mixed() -> bool {
    win::read(KEY, "Mixed").as_deref() == Some("yes")
}

pub fn set_mixed(on: bool) {
    win::write(KEY, "Mixed", if on { "yes" } else { "no" });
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

/// The key that writes Arabic in English: the right Ctrl, which few people use for anything.
pub fn english() -> Trigger {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_RCONTROL, VK_RMENU};
    win::read(KEY, "English").and_then(|s| Trigger::read(&s)).unwrap_or(Trigger::Alone(if trigger() == Trigger::Alone(VK_RCONTROL) { VK_RMENU } else { VK_RCONTROL }))
}

pub fn set_english(t: Trigger) {
    win::write(KEY, "English", &t.write());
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
