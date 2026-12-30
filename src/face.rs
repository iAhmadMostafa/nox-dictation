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
                let (w, h) = if setup { (s(480.0), s(490.0)) } else { (s(560.0), s(700.0)) };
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
        y.touch(SMALL, Kind::Small, t("صغّر النافذة", "Minimise"), bx(w - s(14.0) - 2 * bw, s(9.0), bw, bh), false, back);
        y.touch(SHUT, Kind::Shut, t("اقفل النافذة", "Close"), bx(w - s(12.0) - bw, s(9.0), bw, bh), false, back);
        y
    }

    fn home(&self, y: &mut Lay, h: i32) {
        let (pad, l, a) = (s(32.0), y.l, app());
        let inner = y.w - 2 * pad;
        let n = s(150.0);
        let o = y.at(pad - s(27.0), s(22.0), n, n);
        y.draw.push(Draw::Orb(o.x, o.y, n));
        let x = pad + s(118.0);
        let b = y.at(x, s(52.0), y.w - x - pad, s(38.0));
        y.text(t("اتكلم، وهو يكتب", "Speak, and it writes"), DISPLAY, b);
        // «Hold [Alt] and speak, anywhere.»
        let (hold, then) = (t("اضغط", "Hold"), t("واتكلم في أي مكان.", "and speak, anywhere."));
        let (hy, hh, gap) = (s(95.0), s(26.0), s(7.0));
        let w1 = wide(hold, NOTE) + s(2.0);
        let b = y.at(x, hy, w1, hh);
        y.text(hold, NOTE, b);
        let w2 = y.cap(&a.trigger.get().name(), x + w1 + gap, hy);
        let x3 = x + w1 + w2 + gap * 2;
        let b = y.at(x3, hy, (y.w - x3 - s(8.0)).max(0), hh);
        y.text(then, NOTE, b);
        let b = y.at(x, s(123.0), y.w - x - pad, hh);
        y.text(t("سيبه لما تخلص، والكلام يتكتب.", "Let go, and the words are there."), NOTE, b);

        let card = bx(pad, s(176.0), inner, s(92.0));
        y.draw.push(Draw::Round(card, 22.0 * scale(), l.card));
        y.draw.push(Draw::Ring(card, 22.0 * scale(), l.line));
        let pick = t("اختار ملف", "Choose a file");
        let bw = y.room(pick);
        let tw = inner - bw - s(60.0);
        let b = y.at(pad + s(22.0), card.y + s(18.0), tw, s(28.0));
        y.text(t("عندك تسجيل؟", "Have a recording?"), ITEM, b);
        let b = y.at(pad + s(22.0), card.y + s(46.0), tw, s(26.0));
        y.text(t("ارمي هنا صوت أو فيديو، ويتكتب كله.", "Drop any sound or video here."), NOTE, b);
        let r = y.at(y.w - pad - s(20.0) - bw, card.y + (card.h - s(40.0)) / 2, bw, s(40.0));
        y.touch(FILE, Kind::Full, pick, r, false, l.card);

        let foot = h - s(28.0) - s(40.0);
        let mut top = s(292.0);
        let b = y.at(pad, top, inner, s(26.0));
        y.text(t("آخر كلامك", "Your last words"), LABEL, b);
        top += s(32.0);
        let said = a.said.borrow();
        if said.is_empty() {
            y.draw.push(Draw::Round(bx(pad, top, inner, 1), 0.0, l.line));
            let b = y.at(pad, top + s(10.0), inner, NOTE.room() * 2 + s(6.0));
            y.lines(t("اللي هتقوله هيبان هنا عشان تنسخه تاني.\nومش بيتحفظ على الجهاز.", "What you say appears here, to copy again.\nIt is not kept on the computer."), NOTE, b);
        }
        for (i, (words, time)) in said.iter().enumerate() {
            if top + s(50.0) > foot - s(8.0) {
                break;
            }
            y.draw.push(Draw::Round(bx(pad, top, inner, 1), 0.0, l.line));
            let copied = self.copied.get() == Some(i as u16);
            let r = bx(pad - s(10.0), top + s(3.0), inner + s(20.0), s(45.0));
            let c = y.touch(SAID + i as u16, Kind::Row, &words.replace("\r\n", " "), r, copied, l.page);
            c.end = if copied { t("اتنسخ", "Copied").into() } else { time.clone() };
            c.name = format!("{}: {words}", if copied { t("اتنسخ", "Copied") } else { t("انسخ", "Copy") });
            top += s(50.0);
        }
        let set = t("الإعدادات", "Settings");
        let bw = y.room(set);
        let r = y.at(y.w - pad - bw, foot, bw, s(40.0));
        y.touch(SETTINGS, Kind::Quiet, set, r, false, l.page);
        let b = y.at(pad, foot, inner - bw - s(12.0), s(40.0));
        y.text(t("كله بيحصل على جهازك.", "Everything stays on this computer."), NOTE, b);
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
        let b = y.at(pad, s(64.0), inner, s(26.0));
        y.text(&p.note, NOTE, b);
        if p.busy {
            let bar = bx(pad, s(98.0), inner, s(5.0));
            y.draw.push(Draw::Round(bar, 9.0, l.line));
            let w = ((inner as f32 * p.done) as i32).max(s(5.0));
            let b = y.at(pad, bar.y, w, bar.h);
            y.draw.push(Draw::Round(b, 9.0, l.blue));
        }
        y.draw.push(Draw::Round(paper_box(y.w, h), 22.0 * scale(), l.card));
        let foot = h - s(24.0) - s(40.0);
        let mut x = pad;
        let copied = self.copied.get() == Some(9);
        let mut all: Vec<(u16, Kind, &str)> = Vec::new();
        if p.busy {
            all.push((STOP, Kind::Quiet, t("وقّف", "Stop")));
        } else if !p.text.is_empty() {
            all.push((COPY, Kind::Full, if copied { t("اتنسخ", "Copied") } else { t("انسخ الكلام", "Copy the words") }));
            all.push((SAVE, Kind::Quiet, t("احفظ كملف", "Save as a file")));
        } else {
            all.push((FILE, Kind::Full, t("اختار ملف", "Choose a file")));
        }
        for (id, kind, words) in all {
            let bw = y.room(words);
            let r = y.at(x, foot, bw, s(40.0));
            y.touch(id, kind, words, r, false, l.page);
            x += bw + s(10.0);
        }
    }

    fn choices(&self, y: &mut Lay, h: i32) {
        let (pad, l, a) = (s(32.0), y.l, app());
        self.head(y, t("الإعدادات", "Settings"));
        let inner = y.w - 2 * pad;
        let mut top = s(78.0);
        let row = |y: &mut Lay, top: &mut i32, name: &str, under: &str, end: i32| {
            y.draw.push(Draw::Round(bx(pad, *top, inner, 1), 0.0, l.line));
            let w = inner - end - s(12.0);
            let b = y.at(pad, *top + s(if under.is_empty() { 24.0 } else { 11.0 }), w, s(26.0));
            y.text(name, ITEM, b);
            let b = y.at(pad, *top + s(37.0), w, s(24.0));
            y.text(under, NOTE, b);
            *top += s(74.0);
            *top - s(74.0) + s(17.0)
        };
        // The key
        let (change, choosing) = (t("غيّره", "Change"), a.choosing.get());
        let word = if choosing { t("إلغاء", "Cancel") } else { change };
        let (bw, cap) = (y.room(word), a.trigger.get().name());
        let cw = if choosing { 0 } else { wide(&cap, TAG) + s(18.0) };
        let under = if choosing { t("اضغط دلوقتي الزرار اللي عايزه", "Press the key you want now") } else { t("اضغطه وإنت بتتكلم، أو دوسه مرتين وسيبه", "Hold it, or tap it twice and let go") };
        let cy = row(y, &mut top, t("زرار الكلام", "The key"), under, bw + cw + s(10.0));
        let r = y.at(y.w - pad - bw, cy, bw, s(40.0));
        y.touch(KEY, if choosing { Kind::Full } else { Kind::Quiet }, word, r, false, l.page).name = format!("{}: {cap}. {word}", t("زرار الكلام", "The key"));
        if !choosing {
            y.cap(&cap, y.w - pad - bw - s(10.0) - cw, cy + s(7.0));
        }
        // What is heard, and the program's own language
        let few = |y: &mut Lay, top: &mut i32, name: &str, under: &str, first: u16, all: &[(&str, bool)]| {
            let ws: Vec<i32> = all.iter().map(|c| wide(c.0, ACTION) + s(26.0)).collect();
            let whole: i32 = ws.iter().sum::<i32>() + s(8.0);
            let cy = row(y, top, name, under, whole);
            let b = y.at(y.w - pad - whole, cy, whole, s(40.0));
            y.draw.push(Draw::Round(b, 99.0, l.card));
            y.draw.push(Draw::Ring(b, 99.0, l.line));
            let mut x = y.w - pad - whole + s(4.0);
            for (i, (c, w)) in all.iter().zip(ws).enumerate() {
                let r = y.at(x, cy + s(4.0), w, s(32.0));
                let k = y.touch(first + i as u16, Kind::Pick, c.0, r, c.1, l.page);
                k.under = bx(b.x - r.x, b.y - r.y, b.w, b.h);
                k.name = format!("{name}: {}{}", c.0, if c.1 { t("، مختار", ", chosen") } else { "" });
                x += w;
            }
        };
        let hears = kept::lang().map_or(t("تلقائي: بيعرف لوحده", "Automatic: it can tell"), Lang::name);
        for (id, name, under, word) in [
            (TONGUES, t("اللغات", "Languages"), hears, t("اختار", "Choose")),
            (WORDS_, t("كلماتي", "My words"), t("أسامي ومصطلحات تتكتب زي ما إنت عايز", "Names and terms, written your way"), t("افتحها", "Open")),
        ] {
            let bw = y.room(word);
            let cy = row(y, &mut top, name, under, bw);
            let r = y.at(y.w - pad - bw, cy, bw, s(40.0));
            y.touch(id, Kind::Quiet, word, r, false, l.page).name = format!("{name}: {word}");
        }
        few(y, &mut top, t("لغة البرنامج", "The program's language"), "", FACE, &[("العربية", y.ar), ("English", !y.ar)]);
        for (id, name, under, on) in [
            (STARTS, t("يفتح مع ويندوز", "Open with Windows"), t("بيستنى جنب الساعة من غير ما ياخد حاجة", "Waits beside the clock, taking almost nothing"), kept::starts()),
            (LOOKS, t("يدوّر على التحديثات", "Look for updates"), t("مرة في الأسبوع، ومابينزّلش غير بإذنك", "Once a week; nothing is downloaded unasked"), kept::looks()),
        ] {
            let cy = row(y, &mut top, name, under, s(60.0));
            let r = y.at(y.w - pad - s(52.0), cy + s(4.0), s(52.0), s(32.0));
            y.touch(id, Kind::Switch, "", r, on, l.page).name = format!("{name}: {}", if on { t("شغال", "on") } else { t("مقفول", "off") });
        }
        // The version
        let news = a.news.borrow().clone();
        let (word, under) = match &news {
            News::Found(v, size) => (t("حدّثه", "Update"), format!("{} {v} · {} {}", t("فيه نسخة", "Version"), size.div_ceil(1 << 20), t("ميجا", "MB"))),
            News::Looking => ("", t("بشوف…", "Looking…").into()),
            News::Bringing(p) if *p >= 1.0 => ("", t("بركّبها، وهفتح تاني لوحدي…", "Putting it in place; I will open again…").into()),
            News::Bringing(p) => ("", format!("{} {}%", t("بنزّلها…", "Downloading…"), (p * 100.0) as u32)),
            News::Note(n) => (t("شوف التحديثات", "Look now"), (*n).into()),
            News::Quiet => (t("شوف التحديثات", "Look now"), String::new()),
        };
        let bw = if word.is_empty() { 0 } else { y.room(word) };
        let cy = row(y, &mut top, &format!("{} {}", t("النسخة", "Version"), env!("CARGO_PKG_VERSION")), &under, bw);
        if bw > 0 {
            let r = y.at(y.w - pad - bw, cy, bw, s(40.0));
            y.touch(UPDATE, if matches!(news, News::Found(..)) { Kind::Full } else { Kind::Quiet }, word, r, false, l.page);
        }
        let note = self.note.borrow();
        if !note.is_empty() {
            let b = y.at(pad, (top + s(4.0)).min(h - s(60.0)), inner, s(56.0));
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
            (HEARS, t("بتتكلم", "You speak"), t("التلقائي بيعرف لوحده من صوتك", "Automatic tells from your voice"), hears.map_or(t("تلقائي", "Automatic"), Lang::name)),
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
            let name = t("اتكلم عربي، واكتب إنجليزي", "Speak Arabic, write English");
            let word = if here { t("امسحها", "Remove") } else { t("نزّلها", "Get it") };
            let under = match coming {
                Some((_, d)) => format!("{} {}%", t("بنزّلها…", "Downloading…"), (d * 100.0) as u32),
                None if here => t("اضغط Ctrl + Alt وإنت بتتكلم", "Hold Ctrl + Alt while you speak").into(),
                None => format!("{} {}", turn::size().div_ceil(1 << 20), t("ميجا، وبتشتغل بـ Ctrl + Alt", "MB, then hold Ctrl + Alt")),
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
            y.text(t("لغات تانية: تنزل مرة، وتشتغل من غير نت", "More languages: brought once, then no internet"), LABEL, b);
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
            let word = if here { t("امسحها", "Remove") } else { t("نزّلها", "Get it") };
            let size = format!("{} {}", PACKS[p].size.div_ceil(1 << 20), t("ميجا", "MB"));
            let bw = if coming.is_some() { s(96.0) } else { y.room(word) };
            let w = inner - bw - s(12.0);
            let whole = names.join(t("، ", ", "));
            let b = y.at(pad, top + s(5.0), w, s(26.0));
            y.text(&whole, ITEM, b);
            let state = match coming {
                Some((_, d)) => format!("{} {}%", t("بنزّلها…", "Downloading…"), (d * 100.0) as u32),
                None if here => t("موجودة على جهازك", "On this computer").into(),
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
        for (id, word, on) in [(BEFORE, t("اللي قبله", "Before"), part > 0), (AFTER, t("اللي بعده", "More"), part + 1 < parts)] {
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
        self.head(y, t("كلماتي", "My words"));
        let inner = y.w - 2 * pad;
        let b = y.at(pad, s(62.0), inner, NOTE.room() * 2);
        y.lines(t("كل كلمة في سطر، زي أسامي الناس والمواد.\nعايزها بالإنجليزي؟ اكتب: فارماكولوجي = Pharmacology", "One on each line: names, subjects, products.\nHeard one way and written another: heard = written"), NOTE, b);
        y.draw.push(Draw::Round(paper_box(y.w, h), 22.0 * scale(), l.card));
        let foot = h - s(24.0) - s(40.0);
        let word = if self.copied.get() == Some(9) { t("اتحفظت", "Saved") } else { t("احفظ", "Save") };
        let bw = y.room(word);
        let r = y.at(pad, foot, bw, s(40.0));
        y.touch(KEEP, Kind::Full, word, r, false, l.page);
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
        let words = t("اضغط زرار واتكلم، والكلام يتكتب مكانك.\nعربي وإنجليزي، وكله على جهازك.", "Hold a key and speak; the words are written.\nArabic and English, on your own computer.");
        y.middle(words, NOTE, bx(pad, s(220.0), inner, NOTE.room() * 2 + s(6.0)));
        let foot = h - s(28.0) - s(46.0);
        if let Some(p) = a.putting.get() {
            y.middle(t("بثبّته…", "Installing…"), ACTION, bx(pad, foot - s(26.0), inner, ACTION.room()));
            let bar = bx(pad, foot + s(14.0), inner, s(6.0));
            y.draw.push(Draw::Round(bar, 9.0, l.line));
            let b = y.at(pad, bar.y, ((inner as f32 * p) as i32).max(s(6.0)), bar.h);
            y.draw.push(Draw::Round(b, 9.0, l.blue));
            return;
        }
        let name = t("يفتح مع ويندوز", "Open with Windows");
        let top = s(298.0);
        let b = y.at(pad, top, inner - s(64.0), s(32.0));
        y.text(name, ITEM, b);
        let on = a.starts.get();
        let r = y.at(y.w - pad - s(52.0), top, s(52.0), s(32.0));
        y.touch(INSTALL, Kind::Full, t("ثبّته", "Install"), bx(pad, foot, inner, s(46.0)), false, l.page);
        y.touch(STARTS, Kind::Switch, "", r, on, l.page).name = format!("{name}: {}", if on { t("شغال", "on") } else { t("مقفول", "off") });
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
            let kind = (paper, if paper { app().paper.borrow().lang.it().rtl } else { arabic() });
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
            SendMessageW(e, EM_SETREADONLY, p.busy as usize, 0);
            let has = self.words();
            if p.text != has && (p.busy || has.is_empty() || p.text.starts_with(&has) || p.text.is_empty()) {
                if !has.is_empty() && p.text.starts_with(&has) {
                    // Only what is new is added, so the place somebody reads does not jump.
                    let n = has.encode_utf16().count();
                    SendMessageW(e, EM_SETSEL, n, n as isize);
                    SendMessageW(e, EM_REPLACESEL, 0, win::w(&p.text[has.len()..]).as_ptr() as LPARAM);
                } else {
                    SetWindowTextW(e, win::w(&p.text).as_ptr());
                }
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
                let end = if hot && !c.on { t("انسخ", "Copy") } else { &c.end };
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
                        a.choose(false);
                    }
                    self.go(Page::Home);
                }
                Some(Page::Tongues | Page::Words) => self.go(Page::Settings),
                Some(Page::Paper) => {
                    if a.paper.borrow().busy {
                        a.stop_paper();
                    }
                    self.go(Page::Home);
                }
                _ => {}
            },
            STOP => a.stop_paper(),
            COPY => {
                if win::copy(self.hwnd(), &self.words()) {
                    self.mark(9);
                }
            }
            SAVE => self.save(),
            KEY => {
                a.choose(!a.choosing.get());
                self.say("");
            }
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
        let kinds = format!("{}\0*.mp3;*.m4a;*.wav;*.ogg;*.oga;*.opus;*.aac;*.flac;*.wma;*.amr;*.mp4;*.mkv;*.mov;*.webm;*.avi;*.3gp\0{}\0*.*\0\0", t("صوت وفيديو", "Sound and video"), t("كل الملفات", "All files"));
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
        let subtitled = !app().paper.borrow().lines.is_empty();
        let kinds = format!("{}\0*.txt\0{}\0", t("نص", "Text"), if subtitled { format!("{}\0*.srt\0", t("ترجمة للفيديو (SRT)", "Subtitles (SRT)")) } else { String::new() });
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
            let what = if srt { hear::subtitles(&app().paper.borrow().lines) } else { self.words() };
            let ok = std::fs::write(to, format!("\u{FEFF}{what}")).is_ok();
            app().paper.borrow_mut().note = if ok { t("اتحفظ", "Saved") } else { t("ماعرفتش أحفظه هنا. جرّب مكان تاني", "It could not be saved there. Try another place") }.into();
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
                (i.ptMinTrackSize.x, i.ptMinTrackSize.y) = (s(520.0), s(640.0));
            }
            WM_COMMAND if w >> 16 == 0 => f.pressed(w as u16),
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
                    app().choose(false);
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
