//! The window. Each page is told as a list of things to draw and a list of things to touch; what can be touched is a real
//! Windows button, so the Tab key, the space bar and a screen reader all know it.

use crate::app::{self, News, app};
use crate::hear;
use crate::orb::{Orb, Pose};
use crate::paint::*;
use crate::tongues::{self, Lang, OWN, PACKS};
use crate::words::{arabic, set_arabic, t};
use crate::{kept, turn, win};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    UI::{Controls::{Dialogs::*, *}, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Paper,
    Settings,
    /// Which languages are heard, and bringing more.
    Tongues,
    /// Somebody's own words.
    Words,
    Setup,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// The one thing to do here.
    Full,
    /// The same with a round light before its words: this one listens.
    Record,
    Quiet,
    /// An arrow, back the way one came.
    Back,
    /// Words that are copied by a touch, with a small word at their end.
    Row,
    /// One of a few choices beside each other.
    Pick,
    /// What is chosen now, with a list behind it.
    List,
    Switch,
    /// The window's own two, in its corner.
    Small,
    Shut,
}

#[derive(Clone, PartialEq)]
struct Touch {
    id: u16,
    kind: Kind,
    text: String,
    end: String,
    /// What a screen reader says; the text itself when it is empty.
    name: String,
    r: Box2,
    on: bool,
    back: Rgb,
    /// The capsule a choice lies in, from its own corner: its edge shows through at the ends.
    under: Box2,
}

enum Draw {
    Text(String, Role, Box2, Rgb, Side, bool),
    Round(Box2, f32, Rgb),
    Ring(Box2, f32, Rgb),
    Logo(i32, i32, i32),
    /// The logo and «dictation» beside it, lighter: its middle, its top and its height.
    Name(i32, i32, i32),
    Orb(i32, i32, i32),
}

const FILE: u16 = 1001;
const SETTINGS: u16 = 1002;
const BACK: u16 = 1003;
const COPY: u16 = 1004;
const SAVE: u16 = 1005;
const STOP: u16 = 1006;
const KEY: u16 = 1007;
const TONGUES: u16 = 1008;
const WORDS_: u16 = 1009;
const HEARS: u16 = 1010;
const TRANSLATE: u16 = 1011;
const BEFORE: u16 = 1012;
const AFTER: u16 = 1013;
const KEEP: u16 = 1014;
const FACE: u16 = 1020;
const STARTS: u16 = 1030;
const LOOKS: u16 = 1031;
const UPDATE: u16 = 1032;
const SAID: u16 = 1040;
const INSTALL: u16 = 1050;
const RECORD: u16 = 1070;
const DONE: u16 = 1071;
const MORE: u16 = 1072;
const AS_SAID: u16 = 1073;
const IN_ENGLISH: u16 = 1074;
const ORIGINAL: u16 = 1075;
const TURNED: u16 = 1076;
const SECOND: u16 = 1077;
const GET: u16 = 1078;
const SMALL: u16 = 1060;
const SHUT: u16 = 1061;
/// One for each place in the list of languages: the same buttons stay while the list is turned.
const PACK: u16 = 1200;
const EDIT: usize = 1100;

/// Where the list of languages begins, and the room of one of them.
const LIST: f32 = 268.0;
const ROW: f32 = 58.0;

/// The strip at the top of every page: the logo, the window's two buttons, and room to take hold of it. There is no bar of
/// Windows above it, so the window is all one piece.
fn strip() -> i32 {
    s(38.0)
}

#[derive(Default)]
pub struct Face {
    h: Cell<usize>,
    page: Cell<Option<Page>>,
    touch: RefCell<Vec<(Touch, usize)>>,
    draw: RefCell<Vec<Draw>>,
    hot: Cell<usize>,
    edit: Cell<usize>,
    edit_lang: Cell<Option<(bool, bool)>>,
    /// Which part of the list of languages is shown.
    part: Cell<usize>,
    /// English was chosen while its files were not here yet: it is taken once they are.
    wait: Cell<bool>,
    /// The box is being filled by the program, not by somebody.
    filling: Cell<bool>,
    /// Which of the last words was just copied; or 9 for the whole paper.
    copied: Cell<Option<u16>>,
    note: RefCell<String>,
    orb: RefCell<Option<(i32, Vec<u32>)>>,
    brush: Cell<usize>,
    under: Cell<usize>,
}

/// Lays things from the side where reading begins.
struct Lay {
    w: i32,
    ar: bool,
    l: Look,
    draw: Vec<Draw>,
    touch: Vec<Touch>,
}

impl Lay {
    fn at(&self, x: i32, y: i32, w: i32, h: i32) -> Box2 {
        bx(if self.ar { self.w - x - w } else { x }, y, w, h)
    }

    fn text(&mut self, s: &str, r: Role, b: Box2) {
        self.draw.push(Draw::Text(s.into(), r, b, r.tone(&self.l), Side::Start, false));
    }

    fn lines(&mut self, s: &str, r: Role, b: Box2) {
        self.draw.push(Draw::Text(s.into(), r, b, r.tone(&self.l), Side::Start, true));
    }

    fn middle(&mut self, s: &str, r: Role, b: Box2) {
        self.draw.push(Draw::Text(s.into(), r, b, r.tone(&self.l), Side::Middle, true));
    }

    fn touch(&mut self, id: u16, kind: Kind, text: &str, r: Box2, on: bool, back: Rgb) -> &mut Touch {
        self.touch.push(Touch { id, kind, text: text.into(), end: String::new(), name: String::new(), r, on, back, under: Box2::default() });
        self.touch.last_mut().unwrap()
    }

    /// The room a button takes.
    fn room(&self, s: &str) -> i32 {
        wide(s, ACTION) + crate::paint::s(40.0)
    }

    /// A few choices in one capsule, one of them taken. Gives back its width.
    fn few(&mut self, x: i32, top: i32, name: &str, all: &[(u16, &str, bool)]) -> i32 {
        let ws: Vec<i32> = all.iter().map(|c| wide(c.1, ACTION) + s(26.0)).collect();
        let whole = Self::few_room(all);
        let (l, b) = (self.l, self.at(x, top, whole, s(40.0)));
        self.draw.push(Draw::Round(b, 99.0, l.card));
        self.draw.push(Draw::Ring(b, 99.0, l.line));
        let mut x = x + s(4.0);
        for (c, w) in all.iter().zip(ws) {
            let r = self.at(x, top + s(4.0), w, s(32.0));
            let k = self.touch(c.0, Kind::Pick, c.1, r, c.2, l.page);
            k.under = bx(b.x - r.x, b.y - r.y, b.w, b.h);
            k.name = format!("{name}: {}{}", c.1, if c.2 { t("، محدد", ", selected") } else { "" });
            x += w;
        }
        whole
    }

    fn few_room(all: &[(u16, &str, bool)]) -> i32 {
        all.iter().map(|c| wide(c.1, ACTION) + s(26.0)).sum::<i32>() + s(8.0)
    }

    /// A key as it looks on the keyboard. Gives back its width.
    fn cap(&mut self, name: &str, x: i32, y: i32) -> i32 {
        let (h, r) = (s(26.0), 7.0 * scale());
        let w = wide(name, TAG) + s(18.0);
        let b = self.at(x, y, w, h);
        self.draw.push(Draw::Round(b, r, self.l.line));
        self.draw.push(Draw::Round(bx(b.x + 1, b.y + 1, b.w - 2, b.h - 3), r - 1.0, self.l.card));
        self.draw.push(Draw::Text(name.into(), TAG, bx(b.x, b.y - 1, b.w, b.h), self.l.ink, Side::Middle, false));
        w
    }
}

impl Face {
    fn hwnd(&self) -> HWND {
        self.h.get() as HWND
    }

    pub fn open(&self) {
        unsafe {
            if self.h.get() == 0 {
                let setup = app().pack.borrow().is_some();
                // Opened again while a recording is being written, it opens on that.
                let page = if setup { Page::Setup } else if app().paper.borrow().busy { Page::Paper } else { Page::Home };
                self.page.set(Some(page));
                let (w, h) = if setup { (s(480.0), s(490.0)) } else { (s(560.0), s(760.0)) };
                let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN | if setup { 0 } else { WS_THICKFRAME | WS_MAXIMIZEBOX };
                let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
                AdjustWindowRectEx(&mut r, style, 0, 0);
                r.top = 0;
                let mut a: RECT = std::mem::zeroed();
                SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut a as *mut _ as _, 0);
                let (w, h) = ((r.right - r.left).min(a.right - a.left), (r.bottom - r.top).min(a.bottom - a.top));
                let h = win::window("NoxDictation.Window", Some(face_proc), kept::NAME, style, 0, ((a.left + a.right - w) / 2, (a.top + a.bottom - h) / 2, w, h), null_mut());
                self.h.set(h as usize);
                SetWindowPos(h, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
                DragAcceptFiles(h, !setup as i32);
            }
            let h = self.hwnd();
            self.dress();
            self.refresh();
            ShowWindow(h, if IsIconic(h) != 0 { SW_RESTORE } else { SW_SHOW });
            SetForegroundWindow(h);
        }
    }

    pub fn settings(&self) {
        self.go(Page::Settings);
    }

    /// How many languages fit, and how many parts that makes.
    fn parts(h: i32) -> (usize, usize) {
        let fit = ((h - s(24.0 + 40.0 + 14.0) - s(LIST)) / s(ROW)).max(1) as usize;
        (fit, (PACKS.len() - OWN).div_ceil(fit))
    }

    pub fn paper(&self) {
        self.open();
        self.go(Page::Paper);
    }

    fn go(&self, p: Page) {
        self.keep();
        self.note.borrow_mut().clear();
        self.copied.set(None);
        self.page.set(Some(p));
        self.refresh();
        // The first thing to touch is where the Tab key begins.
        let first = self.touch.borrow().first().map(|t| t.1);
        if let Some(b) = first {
            unsafe { SetFocus(b as HWND) };
        }
    }

    /// A line under the page about what was just asked.
    pub fn say(&self, s: &str) {
        *self.note.borrow_mut() = s.into();
    }

    /// Light or dark, as Windows is.
    fn dress(&self) {
        let l = look();
        let set = |what: u32, v: u32| unsafe { DwmSetWindowAttribute(self.hwnd(), what as _, &v as *const u32 as _, 4) };
        set(20, l.dark as u32);
        set(34, colorref(l.line));
    }

    fn build(&self, w: i32, h: i32) -> Lay {
        let mut y = Lay { w, ar: arabic(), l: look(), draw: Vec::new(), touch: Vec::new() };
        let (page, down) = (self.page.get(), strip());
        match page {
            Some(Page::Home) => self.home(&mut y, h - down),
            Some(Page::Paper) => self.recording(&mut y, h - down),
            Some(Page::Settings) => self.choices(&mut y, h - down),
            Some(Page::Tongues) => self.tongues(&mut y, h - down),
            Some(Page::Words) => self.mine(&mut y, h - down),
            Some(Page::Setup) => self.setup(&mut y, h - down),
            None => {}
        }
        for d in &mut y.draw {
            match d {
                Draw::Text(_, _, b, ..) | Draw::Round(b, ..) | Draw::Ring(b, ..) => b.y += down,
                Draw::Logo(_, y, _) | Draw::Name(_, y, _) | Draw::Orb(_, y, _) => *y += down,
            }
        }
        y.touch.iter_mut().for_each(|c| c.r.y += down);
        if page != Some(Page::Setup) {
            y.draw.push(Draw::Logo(s(32.0), s(17.0), s(15.0)));
        }
        let (bw, bh, back) = (s(38.0), s(30.0), y.l.page);
        y.touch(SMALL, Kind::Small, t("تصغير النافذة", "Minimise"), bx(w - s(14.0) - 2 * bw, s(9.0), bw, bh), false, back);
        y.touch(SHUT, Kind::Shut, t("إغلاق النافذة", "Close"), bx(w - s(12.0) - bw, s(9.0), bw, bh), false, back);
        y
    }

    fn home(&self, y: &mut Lay, h: i32) {
        let (pad, l, a) = (s(32.0), y.l, app());
        let inner = y.w - 2 * pad;
        let line = |y: &mut Lay, top: i32| y.draw.push(Draw::Round(bx(pad, top, inner, 1), 0.0, l.line));
        let coming = a.coming.get().filter(|c| c.0 == app::TURN).map(|c| format!("{} {}%", t("يجري تنزيل الترجمة…", "Downloading translation…"), (c.1 * 100.0) as u32));

        // Into the window
        let n = s(150.0);
        let o = y.at(pad - s(27.0), s(22.0), n, n);
        y.draw.push(Draw::Orb(o.x, o.y, n));
        let x = pad + s(118.0);
        let b = y.at(x, s(28.0), y.w - x - pad, s(38.0));
        y.text(t("تحدّث بدلًا من الكتابة", "Speak instead of typing"), DISPLAY, b);
        let b = y.at(x, s(68.0), y.w - x - pad, s(26.0));
        let note = self.note.borrow();
        if let Some(c) = &coming {
            y.draw.push(Draw::Text(c.clone(), NOTE, b, l.blue, Side::Start, false));
        } else if !note.is_empty() {
            y.draw.push(Draw::Text(note.clone(), NOTE, b, l.blue, Side::Start, false));
        } else {
            // Both languages are understood, one after the other; this is said where somebody is about to speak.
            let words = if a.wants.get() && turn::here(&tongues::folder()) {
                t("تحدّث بالعربية أو الإنجليزية، والنص بالإنجليزية.", "Speak Arabic or English. The text is English.")
            } else {
                t("تحدّث بالعربية أو الإنجليزية، أو بدّل بينهما.", "Speak Arabic or English, or switch between them.")
            };
            y.text(words, NOTE, b);
        }
        let word = t("تسجيل", "Record");
        let bw = y.room(word) + s(20.0);
        let r = y.at(x, s(108.0), bw, s(40.0));
        y.touch(RECORD, Kind::Record, word, r, false, l.page).name = t("تسجيل ملاحظة صوتية", "Record a voice note").into();
        let english = a.wants.get() && turn::here(&tongues::folder());
        y.few(x + bw + s(10.0), s(108.0), t("لغة النص", "Text language"), &[(AS_SAID, t("كما قيل", "As spoken"), !english), (IN_ENGLISH, t("مترجم", "Translated"), english)]);

        // Into any other program
        let mut top = s(184.0);
        let b = y.at(pad, top, inner, s(26.0));
        y.text(t("في أي برنامج آخر", "In any other app"), LABEL, b);
        top += s(30.0);
        let (own, second) = (a.trigger.get().name(), a.english.get().name());
        let twice = format!("{own} ×2");
        let rows = [
            (&own, t("اضغط مطوّلًا وتحدّث ليُكتب كما قيل", "Hold and speak to type what you say"), false),
            (&second, t("تحدّث بأي من اللغتين ليُكتب بالإنجليزية", "Speak either language to get English"), true),
            (&twice, t("ضغطتان لتسجيل متواصل دون ضغط", "Press twice to go hands-free"), false),
        ];
        let col = rows.iter().map(|r| wide(r.0, TAG)).max().unwrap_or(0) + s(18.0) + s(14.0);
        for (key, what, turned) in rows {
            line(y, top);
            y.cap(key, pad, top + s(8.0));
            let mut end = 0;
            if turned && !turn::here(&tongues::folder()) && coming.is_none() {
                let word = format!("{} · {} {}", t("تنزيل", "Get"), turn::size().div_ceil(1 << 20), t("م.ب", "MB"));
                end = y.room(&word) - s(12.0);
                let r = y.at(y.w - pad - end, top + s(5.0), end, s(32.0));
                y.touch(GET, Kind::Quiet, &word, r, false, l.page).name = format!("{} {word}", t("ملفات الترجمة إلى الإنجليزية:", "English translation files:"));
                end += s(8.0);
            }
            let b = y.at(pad + col, top + s(8.0), inner - col - end, s(26.0));
            y.text(what, NOTE, b);
            top += s(42.0);
        }

        // From a file
        top += s(10.0);
        let card = bx(pad, top, inner, s(76.0));
        y.draw.push(Draw::Round(card, 22.0 * scale(), l.card));
        y.draw.push(Draw::Ring(card, 22.0 * scale(), l.line));
        let pick = t("اختيار ملف", "Choose file");
        let bw = y.room(pick);
        let tw = inner - bw - s(60.0);
        let b = y.at(pad + s(22.0), card.y + s(11.0), tw, s(28.0));
        y.text(t("تحويل ملف إلى نص", "Turn a file into text"), ITEM, b);
        let b = y.at(pad + s(22.0), card.y + s(38.0), tw, s(26.0));
        y.text(t("اسحب ملف صوت أو فيديو إلى هنا.", "Drop an audio or video file here."), NOTE, b);
        let r = y.at(y.w - pad - s(18.0) - bw, card.y + s(18.0), bw, s(40.0));
        y.touch(FILE, Kind::Quiet, pick, r, false, l.card);

        // What was said last
        let foot = h - s(22.0) - s(40.0);
        top = card.y + card.h + s(16.0);
        let b = y.at(pad, top, inner, s(26.0));
        y.text(t("آخر النصوص", "Recent text"), LABEL, b);
        top += s(30.0);
        let said = a.said.borrow();
        if said.is_empty() {
            line(y, top);
            let b = y.at(pad, top + s(8.0), inner, NOTE.room() * 2 + s(6.0));
            y.lines(t("تظهر هنا آخر خمسة نصوص لنسخها عند الحاجة.\nلا تُحفظ على الجهاز، وتُمحى عند إنهاء البرنامج.", "Your last five texts appear here, ready to copy.\nThey are not saved, and are cleared when you quit."), NOTE, b);
        }
        for (i, (words, time)) in said.iter().enumerate() {
            if top + s(50.0) > foot - s(4.0) {
                break;
            }
            line(y, top);
            let copied = self.copied.get() == Some(i as u16);
            let r = bx(pad - s(10.0), top + s(3.0), inner + s(20.0), s(45.0));
            let c = y.touch(SAID + i as u16, Kind::Row, &words.replace("\r\n", " "), r, copied, l.page);
            c.end = if copied { t("تم النسخ", "Copied").into() } else { time.clone() };
            c.name = format!("{}: {words}", if copied { t("تم النسخ", "Copied") } else { t("نسخ", "Copy") });
            top += s(50.0);
        }
        let set = t("الإعدادات", "Settings");
        let bw = y.room(set);
        let r = y.at(y.w - pad - bw, foot, bw, s(40.0));
        y.touch(SETTINGS, Kind::Quiet, set, r, false, l.page);
        let b = y.at(pad, foot, inner - bw - s(12.0), s(40.0));
        y.text(t("تتم المعالجة بالكامل على هذا الجهاز.", "Everything runs on this computer."), NOTE, b);
    }

    fn head(&self, y: &mut Lay, title: &str) {
        let (pad, l) = (s(32.0), y.l);
        let back = t("رجوع", "Back");
        let bw = s(56.0);
        let r = y.at(pad, s(18.0), bw, s(40.0));
        y.touch(BACK, Kind::Back, back, r, false, l.page);
        let b = y.at(pad + bw + s(16.0), s(18.0), y.w - 2 * pad - bw - s(16.0), s(40.0));
        y.text(title, TITLE, b);
    }

    fn recording(&self, y: &mut Lay, h: i32) {
        let (pad, l) = (s(32.0), y.l);
        let p = app().paper.borrow();
        self.head(y, &p.name);
        let inner = y.w - 2 * pad;
        // Arabic can be had in English, and gone back from.
        let still = !p.busy && p.turning.is_none();
        let mut end = 0;
        if still && p.arabic() {
            let all = [(ORIGINAL, t("الأصل", "Original"), !p.side), (TURNED, t("مترجم", "Translated"), p.side)];
            end = Lay::few_room(&all);
            y.few(y.w - pad - end, s(18.0), t("النص المعروض", "Text shown"), &all);
        }
        let b = y.at(pad, s(66.0), inner, s(26.0));
        let coming = app().coming.get().filter(|c| c.0 == app::TURN).map(|c| format!("{} {}%", t("يجري تنزيل الترجمة…", "Downloading translation…"), (c.1 * 100.0) as u32));
        let _ = end;
        match coming {
            Some(c) => y.draw.push(Draw::Text(c, NOTE, b, l.blue, Side::Start, false)),
            None => y.text(&p.note, NOTE, b),
        }
        let far = p.turning.or((p.busy && !p.voice).then_some(p.done));
        if let Some(d) = far {
            let bar = bx(pad, s(100.0), inner, s(5.0));
            y.draw.push(Draw::Round(bar, 9.0, l.line));
            let w = ((inner as f32 * d) as i32).max(s(5.0));
            let b = y.at(pad, bar.y, w, bar.h);
            y.draw.push(Draw::Round(b, 9.0, l.blue));
        }
        y.draw.push(Draw::Round(paper_box(y.w, h), 22.0 * scale(), l.card));
        let foot = h - s(24.0) - s(40.0);
        let mut x = pad;
        let copied = self.copied.get() == Some(9);
        let mut all: Vec<(u16, Kind, &str)> = Vec::new();
        if p.busy && p.voice {
            all.push((DONE, Kind::Full, t("إنهاء التسجيل", "Finish")));
        } else if p.busy {
            all.push((STOP, Kind::Quiet, t("إيقاف", "Stop")));
        } else if !p.shown().is_empty() && still {
            all.push((COPY, Kind::Full, if copied { t("تم النسخ", "Copied") } else { t("نسخ النص", "Copy text") }));
            all.push((SAVE, Kind::Quiet, t("حفظ في ملف", "Save to file")));
            if p.voice {
                all.push((MORE, Kind::Record, t("متابعة التسجيل", "Keep recording")));
            }
        } else if still && p.voice {
            all.push((RECORD, Kind::Record, t("تسجيل", "Record")));
        } else if still {
            all.push((FILE, Kind::Full, t("اختيار ملف", "Choose file")));
        }
        for (id, kind, words) in all {
            let bw = y.room(words) + if kind == Kind::Record { s(20.0) } else { 0 };
            let r = y.at(x, foot, bw, s(40.0));
            y.touch(id, if id == MORE { Kind::Quiet } else { kind }, words, r, false, l.page);
            x += bw + s(10.0);
        }
    }

    fn choices(&self, y: &mut Lay, h: i32) {
        let (pad, l, a) = (s(32.0), y.l, app());
        self.head(y, t("الإعدادات", "Settings"));
        let inner = y.w - 2 * pad;
        let mut top = s(74.0);
        let row = |y: &mut Lay, top: &mut i32, name: &str, under: &str, end: i32| {
            y.draw.push(Draw::Round(bx(pad, *top, inner, 1), 0.0, l.line));
            let w = inner - end - s(12.0);
            let b = y.at(pad, *top + s(if under.is_empty() { 21.0 } else { 9.0 }), w, s(26.0));
            y.text(name, ITEM, b);
            let b = y.at(pad, *top + s(34.0), w, s(24.0));
            y.text(under, NOTE, b);
            *top += s(68.0);
            *top - s(68.0) + s(14.0)
        };
        // The two keys
        for (id, second, name, under, key) in [
            (KEY, false, t("مفتاح الإملاء", "Dictation key"), t("اضغط مطوّلًا وتحدّث", "Hold and speak"), a.trigger.get()),
            (SECOND, true, t("مفتاح الترجمة", "Translation key"), t("اضغط مطوّلًا للكتابة بالإنجليزية", "Hold to type in English"), a.english.get()),
        ] {
            let choosing = a.choosing.get() && a.second.get() == second;
            let word = if choosing { t("إلغاء", "Cancel") } else { t("تغيير", "Change") };
            let (bw, cap) = (y.room(word), key.name());
            let cw = if choosing { 0 } else { wide(&cap, TAG) + s(18.0) };
            let cy = row(y, &mut top, name, if choosing { t("اضغط المفتاح الجديد الآن", "Press the new key now") } else { under }, bw + cw + s(10.0));
            let r = y.at(y.w - pad - bw, cy, bw, s(40.0));
            y.touch(id, if choosing { Kind::Full } else { Kind::Quiet }, word, r, false, l.page).name = format!("{name}: {cap}. {word}");
            if !choosing {
                y.cap(&cap, y.w - pad - bw - s(10.0) - cw, cy + s(7.0));
            }
        }
        // What is heard, and somebody's own words
        let hears = kept::lang().map_or(t("تحديد تلقائي للغة", "Detected automatically"), Lang::name);
        for (id, name, under, word) in [
            (TONGUES, t("اللغات", "Languages"), hears, t("إدارة", "Manage")),
            (WORDS_, t("كلمات مخصصة", "Custom words"), t("أسماء ومصطلحات تُكتب كما تحددها", "Names and terms, spelled your way"), t("تعديل", "Edit")),
        ] {
            let bw = y.room(word);
            let cy = row(y, &mut top, name, under, bw);
            let r = y.at(y.w - pad - bw, cy, bw, s(40.0));
            y.touch(id, Kind::Quiet, word, r, false, l.page).name = format!("{name}: {word}");
        }
        // The program's own language
        let (name, all) = (t("لغة الواجهة", "App language"), [(FACE, "العربية", y.ar), (FACE + 1, "English", !y.ar)]);
        let whole = Lay::few_room(&all);
        let cy = row(y, &mut top, name, "", whole);
        y.few(y.w - pad - whole, cy, name, &all);
        for (id, name, under, on) in [
            (STARTS, t("التشغيل مع ويندوز", "Open with Windows"), t("يعمل في الخلفية بجوار الساعة", "Runs quietly beside the clock"), kept::starts()),
            (LOOKS, t("البحث عن التحديثات", "Check for updates"), t("مرة أسبوعيًا، ولا يُنزَّل شيء دون موافقتك", "Once a week. Nothing downloads without your OK"), kept::looks()),
        ] {
            let cy = row(y, &mut top, name, under, s(60.0));
            let r = y.at(y.w - pad - s(52.0), cy + s(4.0), s(52.0), s(32.0));
            y.touch(id, Kind::Switch, "", r, on, l.page).name = format!("{name}: {}", if on { t("مفعّل", "on") } else { t("متوقف", "off") });
        }
        // The version
        let news = a.news.borrow().clone();
        let look = t("البحث الآن", "Check now");
        let (word, under) = match &news {
            News::Found(v, size) => (t("تحديث", "Update"), format!("{} {v} · {} {}", t("يتوفر الإصدار", "Version"), size.div_ceil(1 << 20), t("م.ب", "MB available"))),
            News::Looking => ("", t("يجري البحث…", "Checking…").into()),
            News::Bringing(p) if *p >= 1.0 => ("", t("يجري التثبيت، وسيُعاد تشغيل البرنامج تلقائيًا…", "Installing. The app will reopen by itself…").into()),
            News::Bringing(p) => ("", format!("{} {}%", t("يجري التنزيل…", "Downloading…"), (p * 100.0) as u32)),
            News::Note(n) => (look, (*n).into()),
            News::Quiet => (look, String::new()),
        };
        let bw = if word.is_empty() { 0 } else { y.room(word) };
        let cy = row(y, &mut top, &format!("{} {}", t("الإصدار", "Version"), env!("CARGO_PKG_VERSION")), &under, bw);
        if bw > 0 {
            let r = y.at(y.w - pad - bw, cy, bw, s(40.0));
            y.touch(UPDATE, if matches!(news, News::Found(..)) { Kind::Full } else { Kind::Quiet }, word, r, false, l.page);
        }
        let note = self.note.borrow();
        if !note.is_empty() {
            let b = y.at(pad, (top + s(4.0)).min(h - s(56.0)), inner, s(56.0));
            y.draw.push(Draw::Text(note.clone(), ACTION, b, l.blue, Side::Start, true));
        }
    }

    fn tongues(&self, y: &mut Lay, h: i32) {
        let (pad, l, a) = (s(32.0), y.l, app());
        self.head(y, t("اللغات", "Languages"));
        let inner = y.w - 2 * pad;
        let hears = kept::lang();
        let mut top = s(78.0);
        for (id, name, under, word) in [
            (HEARS, t("لغة التحدّث", "Spoken language"), t("التلقائي يفهم التبديل بين اللغات", "Automatic follows you between languages"), hears.map_or(t("تلقائي", "Automatic"), Lang::name)),
        ] {
            y.draw.push(Draw::Round(bx(pad, top, inner, 1), 0.0, l.line));
            let bw = y.room(word) + s(16.0);
            let w = inner - bw - s(12.0);
            let b = y.at(pad, top + s(11.0), w, s(26.0));
            y.text(name, ITEM, b);
            let b = y.at(pad, top + s(37.0), w, s(24.0));
            y.text(under, NOTE, b);
            let r = y.at(y.w - pad - bw, top + s(17.0), bw, s(40.0));
            y.touch(id, Kind::List, word, r, false, l.page).name = format!("{name}: {word}");
            top += s(74.0);
        }
        // Speaking Arabic and writing English
        {
            y.draw.push(Draw::Round(bx(pad, top, inner, 1), 0.0, l.line));
            let (here, coming) = (turn::here(&tongues::folder()), a.coming.get().filter(|c| c.0 == app::TURN));
            let name = t("الترجمة إلى الإنجليزية", "Translate to English");
            let word = if here { t("حذف", "Remove") } else { t("تنزيل", "Download") };
            let under = match coming {
                Some((_, d)) => format!("{} {}%", t("يجري التنزيل…", "Downloading…"), (d * 100.0) as u32),
                None if here => t("جاهزة للاستخدام دون إنترنت", "Ready. Works without internet").into(),
                None => format!("{} {}", turn::size().div_ceil(1 << 20), t("م.ب، وتعمل دون إنترنت", "MB. Works without internet")),
            };
            let bw = if coming.is_some() { s(96.0) } else { y.room(word) };
            let w = inner - bw - s(12.0);
            let b = y.at(pad, top + s(11.0), w, s(26.0));
            y.text(name, ITEM, b);
            let b = y.at(pad, top + s(37.0), w, s(24.0));
            y.text(&under, NOTE, b);
            if let Some((_, d)) = coming {
                let b = y.at(y.w - pad - bw, top + s(34.0), bw, s(5.0));
                y.draw.push(Draw::Round(b, 9.0, l.line));
                let b = y.at(y.w - pad - bw, top + s(34.0), ((bw as f32 * d) as i32).max(s(5.0)), s(5.0));
                y.draw.push(Draw::Round(b, 9.0, l.blue));
            } else {
                let r = y.at(y.w - pad - bw, top + s(17.0), bw, s(40.0));
                y.touch(TRANSLATE, Kind::Quiet, word, r, false, l.page).name = format!("{word}: {name}");
            }
            top += s(74.0);
        }
        y.draw.push(Draw::Round(bx(pad, top, inner, 1), 0.0, l.line));
        let b = y.at(pad, top + s(12.0), inner, s(26.0));
        let note = self.note.borrow();
        if note.is_empty() {
            y.text(t("لغات إضافية تعمل دون إنترنت بعد تنزيلها", "More languages. Work offline once downloaded"), LABEL, b);
        } else {
            y.draw.push(Draw::Text(note.clone(), LABEL, b, l.blue, Side::Start, false));
        }
        let (fit, parts) = Self::parts(h);
        let part = self.part.get().min(parts - 1);
        top = s(LIST);
        for (place, p) in (OWN + part * fit..PACKS.len()).take(fit).enumerate() {
            y.draw.push(Draw::Round(bx(pad, top, inner, 1), 0.0, l.line));
            let names: Vec<&str> = tongues::all_of(p).map(Lang::name).collect();
            let (here, coming) = (tongues::here(p), a.coming.get().filter(|c| c.0 == p));
            let word = if here { t("حذف", "Remove") } else { t("تنزيل", "Download") };
            let size = format!("{} {}", PACKS[p].size.div_ceil(1 << 20), t("م.ب", "MB"));
            let bw = if coming.is_some() { s(96.0) } else { y.room(word) };
            let w = inner - bw - s(12.0);
            let whole = names.join(t("، ", ", "));
            let b = y.at(pad, top + s(5.0), w, s(26.0));
            y.text(&whole, ITEM, b);
            let state = match coming {
                Some((_, d)) => format!("{} {}%", t("يجري التنزيل…", "Downloading…"), (d * 100.0) as u32),
                None if here => t("تم التنزيل", "Downloaded").into(),
                None => size,
            };
            let b = y.at(pad, top + s(29.0), w, s(24.0));
            y.text(&state, NOTE, b);
            if let Some((_, d)) = coming {
                let b = y.at(y.w - pad - bw, top + s(26.0), bw, s(5.0));
                y.draw.push(Draw::Round(b, 9.0, l.line));
                let b = y.at(y.w - pad - bw, top + s(26.0), ((bw as f32 * d) as i32).max(s(5.0)), s(5.0));
                y.draw.push(Draw::Round(b, 9.0, l.blue));
            } else {
                let r = y.at(y.w - pad - bw, top + s(9.0), bw, s(40.0));
                y.touch(PACK + place as u16, Kind::Quiet, word, r, false, l.page).name = format!("{word}: {whole}");
            }
            top += s(ROW);
        }
        let foot = h - s(24.0) - s(40.0);
        let mut x = pad;
        for (id, word, on) in [(BEFORE, t("السابق", "Previous"), part > 0), (AFTER, t("التالي", "Next"), part + 1 < parts)] {
            if on {
                let bw = y.room(word);
                let r = y.at(x, foot, bw, s(40.0));
                y.touch(id, Kind::Quiet, word, r, false, l.page);
                x += bw + s(10.0);
            }
        }
        let count = format!("{} / {parts}", part + 1);
        let b = y.at(y.w - pad - s(80.0), foot, s(80.0), s(40.0));
        y.draw.push(Draw::Text(count, NOTE, b, l.muted, Side::End, false));
    }

    fn mine(&self, y: &mut Lay, h: i32) {
        let (pad, l) = (s(32.0), y.l);
        self.head(y, t("كلمات مخصصة", "Custom words"));
        let inner = y.w - 2 * pad;
        let b = y.at(pad, s(62.0), inner, NOTE.room() * 2);
        y.lines(t("اكتب كل اسم أو مصطلح في سطر مستقل.\nلكتابته بصيغة أخرى: فارماكولوجي = Pharmacology", "Put each name or term on its own line.\nTo write it differently: heard = written"), NOTE, b);
        y.draw.push(Draw::Round(paper_box(y.w, h), 22.0 * scale(), l.card));
        let foot = h - s(24.0) - s(40.0);
        let word = if self.copied.get() == Some(9) { t("تم الحفظ", "Saved") } else { t("حفظ", "Save") };
        let bw = y.room(word);
        let r = y.at(pad, foot, bw, s(40.0));
        y.touch(KEEP, Kind::Full, word, r, false, l.page);
    }

    /// The words of the page as somebody mends them, letter by letter.
    fn take(&self) {
        if !self.filling.get() && self.page.get() == Some(Page::Paper) && self.edit.get() != 0 {
            let mut p = app().paper.borrow_mut();
            if !p.busy && p.turning.is_none() {
                p.mended(self.words());
            }
        }
    }

    /// English was chosen before its files were here.
    pub fn waits(&self) -> bool {
        self.wait.replace(false)
    }

    /// Somebody's words are kept as soon as the page is left, too.
    fn keep(&self) {
        if self.page.get() == Some(Page::Words) && self.edit.get() != 0 {
            let w = self.words();
            if w != kept::words() && kept::set_words(&w) {
                app().anew();
            }
        }
    }

    /// Windows' own list, under what was touched: a number for each line, and which one is chosen now.
    fn list(&self, id: u16, all: &[(String, bool)]) -> Option<usize> {
        let r = self.touch.borrow().iter().find(|c| c.0.id == id).map(|c| c.0.r)?;
        let ar = arabic();
        unsafe {
            let m = CreatePopupMenu();
            for (i, (name, on)) in all.iter().enumerate() {
                AppendMenuW(m, if *on { MF_CHECKED } else { MF_STRING } | if ar { 0x2000 } else { 0 }, i + 1, win::w(name).as_ptr());
            }
            let mut p = POINT { x: if ar { r.x + r.w } else { r.x }, y: r.y + r.h + s(4.0) };
            ClientToScreen(self.hwnd(), &mut p);
            let c = TrackPopupMenu(m, TPM_RETURNCMD | if ar { TPM_LAYOUTRTL | TPM_RIGHTALIGN } else { 0 }, p.x, p.y, 0, self.hwnd(), std::ptr::null());
            DestroyMenu(m);
            (c > 0).then(|| c as usize - 1)
        }
    }

    fn setup(&self, y: &mut Lay, h: i32) {
        let (pad, l, a) = (s(36.0), y.l, app());
        let inner = y.w - 2 * pad;
        let n = s(190.0);
        y.draw.push(Draw::Orb((y.w - n) / 2, s(4.0), n));
        y.draw.push(Draw::Name(y.w / 2, s(178.0), s(26.0)));
        let words = t("اضغط مفتاحًا وتحدّث ليُكتب كلامك في أي برنامج.\nبالعربية والإنجليزية، ودون إنترنت.", "Hold a key and speak to type in any app.\nArabic and English, without internet.");
        y.middle(words, NOTE, bx(pad, s(220.0), inner, NOTE.room() * 2 + s(6.0)));
        let foot = h - s(28.0) - s(46.0);
        if let Some(p) = a.putting.get() {
            y.middle(t("يجري التثبيت…", "Installing…"), ACTION, bx(pad, foot - s(26.0), inner, ACTION.room()));
            let bar = bx(pad, foot + s(14.0), inner, s(6.0));
            y.draw.push(Draw::Round(bar, 9.0, l.line));
            let b = y.at(pad, bar.y, ((inner as f32 * p) as i32).max(s(6.0)), bar.h);
            y.draw.push(Draw::Round(b, 9.0, l.blue));
            return;
        }
        let name = t("التشغيل مع ويندوز", "Open with Windows");
        let top = s(298.0);
        let b = y.at(pad, top, inner - s(64.0), s(32.0));
        y.text(name, ITEM, b);
        let on = a.starts.get();
        let r = y.at(y.w - pad - s(52.0), top, s(52.0), s(32.0));
        y.touch(INSTALL, Kind::Full, t("تثبيت", "Install"), bx(pad, foot, inner, s(46.0)), false, l.page);
        y.touch(STARTS, Kind::Switch, "", r, on, l.page).name = format!("{name}: {}", if on { t("مفعّل", "on") } else { t("متوقف", "off") });
        let note = self.note.borrow();
        if !note.is_empty() {
            y.draw.push(Draw::Text(note.clone(), ACTION, bx(pad, foot - s(40.0), inner, s(36.0)), l.blue, Side::Middle, true));
        }
    }

    /// Works the page out again and brings the window to it.
    pub fn refresh(&self) {
        let h = self.hwnd();
        if h.is_null() {
            return;
        }
        let mut r: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetClientRect(h, &mut r) };
        if r.right == 0 {
            return;
        }
        let y = self.build(r.right, r.bottom);
        *self.draw.borrow_mut() = y.draw;
        let was = self.touch.take();
        let mut now = Vec::with_capacity(y.touch.len());
        for c in &y.touch {
            let name = win::w(if c.name.is_empty() { &c.text } else { &c.name });
            let old = was.iter().find(|o| o.0.id == c.id);
            let b = unsafe {
                match old {
                    Some((o, b)) => {
                        let b = *b as HWND;
                        if o.name != c.name || o.text != c.text {
                            SetWindowTextW(b, name.as_ptr());
                        }
                        if o.r != c.r {
                            MoveWindow(b, c.r.x, c.r.y, c.r.w, c.r.h, 0);
                        }
                        b
                    }
                    None => {
                        let b = CreateWindowExW(0, win::w("BUTTON").as_ptr(), name.as_ptr(), WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32, c.r.x, c.r.y, c.r.w, c.r.h, h, c.id as usize as HMENU, win::instance(), std::ptr::null());
                        SetWindowSubclass(b, Some(touch_proc), 1, 0);
                        b
                    }
                }
            };
            now.push((c.clone(), b as usize));
        }
        *self.touch.borrow_mut() = now;
        for (o, b) in was {
            if !y.touch.iter().any(|c| c.id == o.id) {
                unsafe { DestroyWindow(b as HWND) };
            }
        }
        self.edit(r.right, r.bottom);
        // A new button is shown only now, when it is known how it looks, and everything is painted at once: Windows showed it
        // white for a moment.
        unsafe {
            for (_, b) in self.touch.borrow().iter() {
                if IsWindowVisible(*b as HWND) == 0 {
                    ShowWindow(*b as HWND, SW_SHOWNA);
                }
            }
            RedrawWindow(h, std::ptr::null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW);
        }
    }

    /// The box with a recording's words: a real one, so that they can be mended, chosen and copied.
    fn edit(&self, w: i32, h: i32) {
        unsafe {
            let old = self.edit.get() as HWND;
            let page = self.page.get();
            let (paper, mine) = (page == Some(Page::Paper), page == Some(Page::Words));
            let kind = (paper, if paper { app().paper.borrow().rtl() } else { arabic() });
            if !old.is_null() && (!(paper || mine) || self.edit_lang.get() != Some(kind)) {
                self.edit.set(0);
                DestroyWindow(old);
            }
            if !(paper || mine) {
                return;
            }
            let mut b = paper_box(w, h - strip());
            b.y += strip();
            let (x, y, w, h) = (b.x + s(18.0), b.y + s(16.0), b.w - s(26.0), b.h - s(32.0));
            if self.edit.get() == 0 {
                // English reads from the left, or its full stops stand on the wrong side.
                let ex = if kind.1 { WS_EX_RTLREADING | WS_EX_RIGHT | WS_EX_LEFTSCROLLBAR } else { 0 };
                let e = CreateWindowExW(ex, win::w("EDIT").as_ptr(), std::ptr::null(), WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_NOHIDESEL | if mine { ES_WANTRETURN } else { 0 }) as u32, x, y, w, h, self.hwnd(), EDIT as HMENU, win::instance(), std::ptr::null());
                SendMessageW(e, EM_SETLIMITTEXT, 0, 0);
                SendMessageW(e, WM_SETFONT, font(WORDS) as usize, 0);
                SetWindowTheme(e, win::w(if look().dark { "DarkMode_Explorer" } else { "Explorer" }).as_ptr(), std::ptr::null());
                self.edit.set(e as usize);
                self.edit_lang.set(Some(kind));
                if mine {
                    SetWindowTextW(e, win::w(&kept::words()).as_ptr());
                }
            }
            let e = self.edit.get() as HWND;
            MoveWindow(e, x, y, w, h, 1);
            if mine {
                let lines = SendMessageW(e, EM_GETLINECOUNT, 0, 0) as i32;
                ShowScrollBar(e, SB_VERT, (lines * measure("م", WORDS, 0).h > h) as i32);
                return;
            }
            let p = app().paper.borrow();
            let (still, text) = (!p.busy && p.turning.is_none(), p.shown());
            SendMessageW(e, EM_SETREADONLY, !still as usize, 0);
            let has = self.words();
            // What somebody mends by hand is taken at once by `take`, so a difference is something new to show.
            if text != has {
                self.filling.set(true);
                if !has.is_empty() && text.starts_with(&has) {
                    // Only what is new is added, so the place somebody reads does not jump.
                    let n = has.encode_utf16().count();
                    SendMessageW(e, EM_SETSEL, n, n as isize);
                    SendMessageW(e, EM_REPLACESEL, 0, win::w(&text[has.len()..]).as_ptr() as LPARAM);
                } else {
                    SetWindowTextW(e, win::w(text).as_ptr());
                }
                self.filling.set(false);
            }
            let lines = SendMessageW(e, EM_GETLINECOUNT, 0, 0) as i32;
            ShowScrollBar(e, SB_VERT, (lines * measure("م", WORDS, 0).h > h) as i32);
        }
    }

    /// The words in the box, as they are now.
    fn words(&self) -> String {
        let e = self.edit.get() as HWND;
        unsafe {
            let mut b = vec![0u16; GetWindowTextLengthW(e) as usize + 1];
            GetWindowTextW(e, b.as_mut_ptr(), b.len() as i32);
            win::from_w(&b)
        }
    }

    fn paint(&self) {
        unsafe {
            let h = self.hwnd();
            let mut p: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut p);
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(h, &mut r);
            let (mut c, l) = (Canvas::new(r.right, r.bottom), look());
            c.fill(l.page);
            for d in self.draw.borrow().iter() {
                match d {
                    Draw::Text(t, r, b, col, side, lines) => c.text(t, *r, *b, *col, *side, *lines),
                    Draw::Round(b, r, col) => c.round(*b, *r, *col),
                    Draw::Ring(b, r, col) => c.ring(*b, *r, scale().max(1.0), *col),
                    Draw::Logo(x, y, h) => {
                        c.mark(include_bytes!("../assets/nox.mask"), *x, *y, *h, l.ink);
                    }
                    Draw::Name(x, y, h) => {
                        let m = include_bytes!("../assets/name.mask");
                        c.mark(m, x - Canvas::mark_width(m, *h) / 2, *y, *h, l.ink);
                    }
                    Draw::Orb(x, y, n) => {
                        let mut o = self.orb.borrow_mut();
                        if o.as_ref().is_none_or(|o| o.0 != *n) {
                            *o = Some((*n, still(*n)));
                        }
                        c.over(&o.as_ref().unwrap().1, *n, *x, *y);
                    }
                }
            }
            BitBlt(dc, 0, 0, c.w, c.h, c.dc, 0, 0, SRCCOPY);
            EndPaint(h, &p);
        }
    }

    fn touchable(&self, d: &DRAWITEMSTRUCT) {
        let all = self.touch.borrow();
        let Some((c, b)) = all.iter().find(|c| c.1 == d.hwndItem as usize) else { return };
        let (l, k) = (look(), scale());
        let (w, h) = (c.r.w, c.r.h);
        let (hot, press) = (self.hot.get() == *b, d.itemState & ODS_SELECTED != 0);
        let focus = d.itemState & ODS_FOCUS != 0 && d.itemState & ODS_NOFOCUSRECT == 0;
        let (whole, r) = (bx(0, 0, w, h), h as f32 / 2.0);
        let mut p = Canvas::new(w, h);
        p.fill(c.back);
        let shade = |c: Rgb| crate::orb::mix(c, if press { 200 } else if hot { 226 } else { 256 }, 0x808080, if press { 56 } else if hot { 30 } else { 0 });
        match c.kind {
            Kind::Full => {
                p.round(whole, r, shade(l.ink));
                p.text(&c.text, ACTION, whole, l.on_ink, Side::Middle, false);
            }
            Kind::Record => {
                p.round(whole, r, shade(l.ink));
                let (d, room) = (s(10.0), s(20.0));
                let ar = arabic();
                let tw = wide(&c.text, ACTION);
                let from = (w - tw - room) / 2;
                p.round(bx(if ar { w - from - d } else { from }, (h - d) / 2, d, d), 99.0, if l.dark { 0x0066CC } else { 0x2997FF });
                p.text(&c.text, ACTION, bx(if ar { from } else { from + room }, 0, tw, h), l.on_ink, Side::Middle, false);
            }
            Kind::Quiet => {
                if hot || press {
                    p.round(whole, r, shade(l.card));
                }
                p.ring(whole, r, k.max(1.0), l.line);
                p.text(&c.text, ACTION, whole, l.ink, Side::Middle, false);
            }
            Kind::Small | Kind::Shut => {
                if hot || press {
                    p.round(whole, r, shade(if l.dark { l.line } else { 0xE4E4E8 }));
                }
                let (x, y, n) = (w as f32 / 2.0, h as f32 / 2.0, 5.0 * k);
                let (c1, thick) = (if hot { l.ink } else { l.muted }, 1.4 * k);
                if c.kind == Kind::Small {
                    p.line((x - n, y), (x + n, y), thick, c1);
                } else {
                    p.line((x - n, y - n), (x + n, y + n), thick, c1);
                    p.line((x - n, y + n), (x + n, y - n), thick, c1);
                }
            }
            Kind::Back => {
                if hot || press {
                    p.round(whole, r, shade(l.card));
                }
                p.ring(whole, r, k.max(1.0), l.line);
                // Back is where reading comes from: the right in Arabic, the left in English.
                let (d, x, y, thick) = (if arabic() { 1.0 } else { -1.0 }, w as f32 / 2.0, h as f32 / 2.0, 1.8 * k);
                let (reach, wing) = (8.0 * k * d, 6.0 * k);
                p.line((x - reach, y), (x + reach, y), thick, l.ink);
                p.line((x + reach, y), (x + reach - wing * d, y - wing), thick, l.ink);
                p.line((x + reach, y), (x + reach - wing * d, y + wing), thick, l.ink);
            }
            Kind::Pick => {
                p.round(c.under, 99.0, l.card);
                p.ring(c.under, 99.0, k.max(1.0), l.line);
                if c.on {
                    p.round(whole, r, shade(l.ink));
                }
                p.text(&c.text, ACTION, whole, if c.on { l.on_ink } else if hot { l.ink } else { l.muted }, Side::Middle, false);
            }
            Kind::List => {
                if hot || press {
                    p.round(whole, r, shade(l.card));
                }
                p.ring(whole, r, k.max(1.0), l.line);
                // The words, and a small arrow down where reading ends.
                let (ar, room) = (arabic(), s(16.0));
                p.text(&c.text, ACTION, bx(if ar { room } else { 0 }, 0, w - room, h), l.ink, Side::Middle, false);
                let (x, y, n) = (if ar { s(20.0) } else { w - s(20.0) } as f32, h as f32 / 2.0, 4.0 * k);
                p.line((x - n, y - n / 2.0), (x, y + n / 2.0), 1.6 * k, l.muted);
                p.line((x, y + n / 2.0), (x + n, y - n / 2.0), 1.6 * k, l.muted);
            }
            Kind::Switch => {
                let t = bx(s(2.0), (h - s(28.0)) / 2, w - s(4.0), s(28.0));
                p.round(t, 99.0, shade(if c.on { l.blue } else { l.line }));
                let n = s(22.0);
                // On is where reading ends.
                let x = if c.on != arabic() { t.x + t.w - n - s(3.0) } else { t.x + s(3.0) };
                p.round(bx(x, t.y + s(3.0), n, n), 99.0, 0xFFFFFF);
            }
            Kind::Row => {
                if hot || press || focus {
                    p.round(whole, 12.0 * k, shade(if l.dark { l.card } else { 0xEBEBEF }));
                }
                let end = if hot && !c.on { t("نسخ", "Copy") } else { &c.end };
                let (pad, ew) = (s(10.0), wide(end, TAG) + s(4.0));
                let ar = arabic();
                let words = bx(if ar { pad + ew + s(12.0) } else { pad }, 0, w - 2 * pad - ew - s(12.0), h);
                p.text(&c.text, WORDS, words, l.ink, Side::Start, false);
                p.text(end, TAG, bx(if ar { pad } else { w - pad - ew }, 0, ew, h), if hot || c.on { l.blue } else { l.muted }, Side::End, false);
            }
        }
        if focus {
            p.ring(whole, if c.kind == Kind::Row { 12.0 * k } else { r }, 2.0 * k, l.blue);
        }
        unsafe { BitBlt(d.hDC, 0, 0, w, h, p.dc, 0, 0, SRCCOPY) };
    }

    fn pressed(&self, id: u16) {
        let a = app();
        match id {
            FILE => a.add(self.ask_files()),
            SETTINGS => self.go(Page::Settings),
            BACK | 2 => match self.page.get() {
                Some(Page::Settings) => {
                    if a.choosing.get() {
                        a.choose(false, false);
                    }
                    self.go(Page::Home);
                }
                Some(Page::Tongues | Page::Words) => self.go(Page::Settings),
                Some(Page::Paper) => {
                    if a.recording() {
                        a.enough();
                    } else if a.paper.borrow().busy {
                        a.stop_paper();
                    }
                    self.go(Page::Home);
                }
                _ => {}
            },
            STOP => a.stop_paper(),
            COPY => {
                if win::copy(self.hwnd(), &self.words().replace(app::MARK, "")) {
                    self.mark(9);
                }
            }
            SAVE => self.save(),
            KEY | SECOND => {
                let same = a.second.get() == (id == SECOND);
                a.choose(!(a.choosing.get() && same), id == SECOND);
                self.say("");
            }
            RECORD | MORE => return a.record(id == MORE),
            DONE => return a.enough(),
            AS_SAID => a.wants.set(false),
            IN_ENGLISH | GET => {
                if turn::here(&tongues::folder()) {
                    a.wants.set(true);
                } else {
                    self.wait.set(id == IN_ENGLISH);
                    a.bring(app::TURN);
                }
            }
            ORIGINAL | TURNED => a.turn(id == TURNED),
            TONGUES => self.go(Page::Tongues),
            WORDS_ => self.go(Page::Words),
            HEARS => {
                let (now, all) = (kept::lang(), tongues::ready());
                let mut names = vec![(t("تلقائي", "Automatic").to_string(), now.is_none())];
                names.extend(all.iter().map(|&l| (l.name().to_string(), now == Some(l))));
                if let Some(i) = self.list(id, &names) {
                    kept::set_lang(i.checked_sub(1).map(|i| all[i]));
                }
            }
            TRANSLATE => {
                self.say("");
                if turn::here(&tongues::folder()) {
                    turn::send_away(&tongues::folder());
                    a.anew();
                } else {
                    a.bring(app::TURN);
                }
            }
            BEFORE => self.turn(-1),
            AFTER => self.turn(1),
            KEEP => {
                self.keep();
                self.mark(9);
            }
            PACK..=1299 => {
                let mut r: RECT = unsafe { std::mem::zeroed() };
                unsafe { GetClientRect(self.hwnd(), &mut r) };
                let (fit, parts) = Self::parts(r.bottom - strip());
                let p = OWN + self.part.get().min(parts - 1) * fit + (id - PACK) as usize;
                if p >= PACKS.len() {
                    return;
                }
                self.say("");
                if tongues::here(p) {
                    tongues::send_away(p);
                    a.anew();
                } else {
                    a.bring(p);
                }
            }
            FACE | 1021 => set_arabic(id == FACE),
            STARTS if self.page.get() == Some(Page::Setup) => a.starts.set(!a.starts.get()),
            STARTS => kept::set_starts(!kept::starts()),
            LOOKS => kept::set_looks(!kept::looks()),
            // One touch for all of it: looks, downloads and puts it in place.
            UPDATE => a.update(true),
            SAID..=1049 => {
                let i = id - SAID;
                let words = a.said.borrow().get(i as usize).map(|s| s.0.clone());
                if words.is_some_and(|w| win::copy(self.hwnd(), &w)) {
                    self.mark(i);
                }
            }
            INSTALL => a.install(),
            SMALL => {
                unsafe { ShowWindow(self.hwnd(), SW_MINIMIZE) };
                return;
            }
            SHUT => {
                unsafe { PostMessageW(self.hwnd(), WM_CLOSE, 0, 0) };
                return;
            }
            _ => return,
        }
        self.refresh();
    }

    /// The next languages of the list, or those before.
    fn turn(&self, by: isize) {
        let mut r: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetClientRect(self.hwnd(), &mut r) };
        let (_, parts) = Self::parts(r.bottom - strip());
        self.part.set((self.part.get().min(parts - 1) as isize + by).clamp(0, parts as isize - 1) as usize);
    }

    fn mark(&self, i: u16) {
        self.copied.set(Some(i));
        unsafe { SetTimer(self.hwnd(), 1, 1400, None) };
    }

    fn ask_files(&self) -> Vec<PathBuf> {
        let kinds = format!("{}\0*.mp3;*.m4a;*.wav;*.ogg;*.oga;*.opus;*.aac;*.flac;*.wma;*.amr;*.mp4;*.mkv;*.mov;*.webm;*.avi;*.3gp\0{}\0*.*\0\0", t("ملفات الصوت والفيديو", "Audio and video"), t("كل الملفات", "All files"));
        let kinds: Vec<u16> = kinds.encode_utf16().collect();
        let mut b = vec![0u16; 32768];
        let got = unsafe {
            let mut o: OPENFILENAMEW = std::mem::zeroed();
            o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
            o.hwndOwner = self.hwnd();
            o.lpstrFilter = kinds.as_ptr();
            o.lpstrFile = b.as_mut_ptr();
            o.nMaxFile = b.len() as u32;
            o.Flags = OFN_EXPLORER | OFN_ALLOWMULTISELECT | OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR;
            GetOpenFileNameW(&mut o) != 0
        };
        if !got {
            return Vec::new();
        }
        // One file whole, or a folder and then the names in it.
        let all: Vec<String> = b.split(|&c| c == 0).take_while(|p| !p.is_empty()).map(String::from_utf16_lossy).collect();
        match &all[..] {
            [one] => vec![one.into()],
            [dir, names @ ..] => names.iter().map(|n| PathBuf::from(dir).join(n)).collect(),
            _ => Vec::new(),
        }
    }

    fn save(&self) {
        let name = PathBuf::from(&app().paper.borrow().name).with_extension("txt");
        let mut b = win::w(&name.to_string_lossy());
        b.resize(1024, 0);
        let subtitled = { let p = app().paper.borrow(); !p.lines.is_empty() && !p.side };
        let kinds = format!("{}\0*.txt\0{}\0", t("نص", "Text"), if subtitled { format!("{}\0*.srt\0", t("ملف ترجمة مرئية (SRT)", "Subtitles (SRT)")) } else { String::new() });
        let kinds: Vec<u16> = kinds.encode_utf16().collect();
        let ext = win::w("txt");
        let (got, mut srt) = unsafe {
            let mut o: OPENFILENAMEW = std::mem::zeroed();
            o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
            o.hwndOwner = self.hwnd();
            o.lpstrFilter = kinds.as_ptr();
            o.lpstrFile = b.as_mut_ptr();
            o.nMaxFile = b.len() as u32;
            o.lpstrDefExt = ext.as_ptr();
            o.Flags = OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_HIDEREADONLY | OFN_NOCHANGEDIR;
            let got = GetSaveFileNameW(&mut o) != 0;
            (got, subtitled && o.nFilterIndex == 2)
        };
        if got {
            let mut to = PathBuf::from(win::from_w(&b));
            // Windows puts «.txt» on a name whichever kind was chosen.
            if srt && to.extension().is_none_or(|e| !e.eq_ignore_ascii_case("srt")) {
                to.set_extension("srt");
            }
            srt = to.extension().is_some_and(|e| e.eq_ignore_ascii_case("srt")) && subtitled;
            let what = if srt { hear::subtitles(&app().paper.borrow().lines) } else { self.words().replace(app::MARK, "") };
            let ok = std::fs::write(to, format!("\u{FEFF}{what}")).is_ok();
            app().paper.borrow_mut().note = if ok { t("تم الحفظ.", "Saved.") } else { t("تعذّر الحفظ في هذا المجلد. اختر مجلدًا آخر.", "Could not save there. Choose another folder.") }.into();
        }
    }

    /// Tab, the arrows, the space bar and Escape, as in any window of Windows.
    pub fn keys(&self, m: &MSG) -> bool {
        self.h.get() != 0 && unsafe { IsDialogMessageW(self.hwnd(), m) != 0 }
    }
}

fn paper_box(w: i32, h: i32) -> Box2 {
    let top = s(118.0);
    bx(s(32.0), top, w - s(64.0), (h - s(24.0 + 40.0 + 18.0) - top).max(s(60.0)))
}

/// The orb at rest, for a page.
fn still(n: i32) -> Vec<u32> {
    let mut o = Orb::new(n as usize);
    let mut p = vec![0u32; (n * n) as usize];
    for _ in 0..12 {
        o.draw(&mut p, n as usize, Pose { t: 2.6, voice: 0.34, grow: 0.92, turn: 0.4, twist: 0.5, flash: 0.0 });
    }
    p
}

unsafe extern "system" fn touch_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        let f = &app().face;
        match m {
            WM_MOUSEMOVE if f.hot.get() != h as usize => {
                f.hot.set(h as usize);
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
                InvalidateRect(h, std::ptr::null(), 0);
            }
            WM_MOUSELEAVE => {
                f.hot.set(0);
                InvalidateRect(h, std::ptr::null(), 0);
            }
            WM_SETCURSOR => {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                return 1;
            }
            WM_ERASEBKGND => return 1,
            // Enter does what the space bar does.
            WM_GETDLGCODE if l != 0 && (*(l as *const MSG)).wParam == VK_RETURN as usize => return DLGC_WANTMESSAGE as LRESULT,
            WM_KEYDOWN if w == VK_RETURN as usize => {
                SendMessageW(h, BM_CLICK, 0, 0);
                return 0;
            }
            _ => {}
        }
        DefSubclassProc(h, m, w, l)
    }
}

unsafe extern "system" fn face_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let f = &app().face;
        if f.h.get() != h as usize {
            return DefWindowProcW(h, m, w, l);
        }
        match m {
            WM_PAINT => f.paint(),
            WM_ERASEBKGND => return 1,
            // The page reaches the very top; the sides and the bottom stay as Windows has them.
            WM_NCCALCSIZE if w != 0 => {
                let p = &mut *(l as *mut NCCALCSIZE_PARAMS);
                let top = p.rgrc[0].top;
                let r = DefWindowProcW(h, m, w, l);
                p.rgrc[0].top = top + if IsZoomed(h) != 0 { GetSystemMetrics(SM_CYSIZEFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER) } else { 0 };
                return r;
            }
            // And its top is what the window is taken by.
            WM_NCHITTEST => {
                let r = DefWindowProcW(h, m, w, l);
                let mut p = POINT { x: l as i16 as i32, y: (l >> 16) as i16 as i32 };
                ScreenToClient(h, &mut p);
                if r == HTCLIENT as LRESULT && p.y < strip() + s(12.0) {
                    let sized = GetWindowLongW(h, GWL_STYLE) as u32 & WS_THICKFRAME != 0 && IsZoomed(h) == 0;
                    return if sized && p.y < s(6.0) { HTTOP } else { HTCAPTION } as LRESULT;
                }
                return r;
            }
            WM_SIZE => f.refresh(),
            WM_MOUSEWHEEL if f.page.get() == Some(Page::Tongues) => {
                f.turn(if (w >> 16) as i16 > 0 { -1 } else { 1 });
                f.refresh();
            }
            WM_GETMINMAXINFO => {
                let i = &mut *(l as *mut MINMAXINFO);
                (i.ptMinTrackSize.x, i.ptMinTrackSize.y) = (s(520.0), s(700.0));
            }
            WM_COMMAND if w >> 16 == 0 => f.pressed(w as u16),
            WM_COMMAND if w >> 16 == EN_CHANGE as usize && w & 0xFFFF == EDIT => f.take(),
            WM_DRAWITEM => {
                f.touchable(&*(l as *const DRAWITEMSTRUCT));
                return 1;
            }
            WM_CTLCOLORBTN => {
                DeleteObject(f.under.replace(CreateSolidBrush(colorref(look().page)) as usize) as _);
                return f.under.get() as LRESULT;
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                let k = look();
                SetTextColor(w as HDC, colorref(k.ink));
                SetBkColor(w as HDC, colorref(k.card));
                DeleteObject(f.brush.replace(CreateSolidBrush(colorref(k.card)) as usize) as _);
                return f.brush.get() as LRESULT;
            }
            WM_TIMER => {
                KillTimer(h, 1);
                f.copied.set(None);
                f.refresh();
            }
            WM_SETTINGCHANGE => {
                f.dress();
                let e = f.edit.replace(0) as HWND;
                if !e.is_null() {
                    DestroyWindow(e);
                }
                f.refresh();
            }
            WM_DROPFILES => {
                let d = w as HDROP;
                let n = DragQueryFileW(d, u32::MAX, null_mut(), 0);
                let all = (0..n)
                    .map(|i| {
                        let mut b = vec![0u16; DragQueryFileW(d, i, null_mut(), 0) as usize + 1];
                        DragQueryFileW(d, i, b.as_mut_ptr(), b.len() as u32);
                        PathBuf::from(win::from_w(&b))
                    })
                    .collect();
                DragFinish(d);
                app().add(all);
            }
            WM_CLOSE => {
                if f.page.get() == Some(Page::Setup) {
                    if app().putting.get().is_none() {
                        app().quit();
                    }
                    return 0;
                }
                if app().choosing.get() {
                    app().choose(false, false);
                }
                f.keep();
                // Closed, it waits beside the clock, and what it was drawn with is let go.
                f.h.set(0);
                f.touch.borrow_mut().clear();
                f.edit.set(0);
                f.edit_lang.set(None);
                *f.orb.borrow_mut() = None;
                DestroyWindow(h);
            }
            _ => return DefWindowProcW(h, m, w, l),
        }
        0
    }
}
