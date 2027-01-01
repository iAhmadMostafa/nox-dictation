//! The window. Each page is told as a list of things to draw and a list of things to touch; what can be touched is a real
//! Windows button, so the Tab key, the space bar and a screen reader all know it.

use crate::app::{self, News, app};
use crate::hear;
use crate::float::{Card, CardLine, Spot};
use crate::mic::{self, Input};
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
    /// Speaking into the window: as it was said, or in another language beside it.
    Home,
    Settings,
    /// Which languages are heard, and bringing more.
    Tongues,
    /// Somebody's own words.
    Words,
    /// Which microphone is heard, and trying it.
    Mics,
    Setup,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// The one thing to do here.
    Full,
    /// The orb itself: a touch listens, another ends it.
    Orb,
    /// A small drawing in a round button.
    Icon,
    Quiet,
    /// An arrow, back the way one came.
    Back,
    /// One of several under each other, with a tick on the one that is taken.
    Choice,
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
const MIXED: u16 = 1036;
const UPDATE: u16 = 1032;
const INSTALL: u16 = 1050;
const RECORD: u16 = 1070;
const SAYS: u16 = 1071;
const TURNS: u16 = 1072;
const SWAP: u16 = 1073;
const COPY_OTHER: u16 = 1074;
const WIPE: u16 = 1075;
const KEYS: u16 = 1076;
const SECOND: u16 = 1077;
const GET: u16 = 1078;
const DROP: u16 = 1080;
const RECENT: u16 = 1079;
const MICS: u16 = 1081;
const TRY: u16 = 1082;
const ALLOW: u16 = 1083;
/// «Automatic», then one for each microphone.
const MIC: u16 = 1300;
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
    /// The boxes that can be written in or read from: what was said or typed, and the same in the other language.
    boxes: [Cell<usize>; 2],
    kinds: [Cell<Option<(Page, bool)>>; 2],
    /// Which part of the list of languages is shown.
    part: Cell<usize>,
    /// The box is being filled by the program, not by somebody.
    filling: Cell<bool>,
    /// Which of the last words was just copied; or 9 for the whole paper.
    copied: Cell<Option<u16>>,
    note: RefCell<String>,
    /// The microphones that are there, asked of Windows when the page opens and when one comes or goes.
    inputs: RefCell<Vec<Input>>,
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
                let page = if setup { Page::Setup } else { Page::Home };
                self.page.set(Some(page));
                let (w, h) = if setup { (s(480.0), s(490.0)) } else { (s(560.0), s(720.0)) };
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
            // The first time, the keys are shown by themselves.
            if self.page.get() == Some(Page::Home) && !kept::seen() {
                kept::set_seen();
                self.keys_card(None);
            }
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

    pub fn tongue_page(&self) {
        self.go(Page::Tongues);
    }

    pub fn mics(&self) {
        *self.inputs.borrow_mut() = mic::inputs();
        self.go(Page::Mics);
    }

    pub fn main(&self) {
        self.open();
        self.go(Page::Home);
    }

    fn go(&self, p: Page) {
        self.keep();
        self.hush();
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

    /// The microphone is tried no longer.
    fn hush(&self) {
        app().try_mic(false);
        unsafe { KillTimer(self.hwnd(), 2) };
    }

    fn build(&self, w: i32, h: i32) -> Lay {
        let mut y = Lay { w, ar: arabic(), l: look(), draw: Vec::new(), touch: Vec::new() };
        let (page, down) = (self.page.get(), strip());
        match page {
            Some(Page::Home) => self.home(&mut y, h - down),
            Some(Page::Settings) => self.choices(&mut y, h - down),
            Some(Page::Tongues) => self.tongues(&mut y, h - down),
            Some(Page::Mics) => self.microphones(&mut y, h - down),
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

    /// Where the two boxes of the first page are; the second only for the translation.
    fn halves(w: i32, h: i32, two: bool) -> [Box2; 2] {
        let (pad, top) = (s(32.0), s(if two { 118.0 } else { 66.0 }));
        let all = (h - s(if two { 124.0 } else { 162.0 }) - top).max(s(160.0));
        let one = if two { (all - s(12.0)) / 2 } else { all };
        [bx(pad, top, w - 2 * pad, one), bx(pad, top + one + s(12.0), w - 2 * pad, one)]
    }

    /// The part of a box that is written in; under it stand its buttons.
    fn inside(b: Box2) -> Box2 {
        // Whole lines only.
        let line = measure("م", WORDS, 0).h.max(1);
        let room = b.h - s(14.0 + 46.0);
        bx(b.x + s(18.0), b.y + s(14.0), b.w - s(26.0), (room / line * line).max(line))
    }

    fn home(&self, y: &mut Lay, h: i32) {
        let (pad, l, a) = (s(32.0), y.l, app());
        let inner = y.w - 2 * pad;
        let two = a.mode.get();
        // Its two uses, and what is needed now and then
        y.few(pad, s(12.0), t("وضع الاستخدام", "Mode"), &[(SAYS, t("إملاء", "Dictation"), !two), (TURNS, t("ترجمة", "Translate"), two)]);
        // The drawings, not their buttons, end where the boxes do.
        let mut x = y.w - pad - s(40.0) + s(10.0);
        for (id, name) in [(SETTINGS, t("الإعدادات", "Settings")), (RECENT, t("آخر النصوص", "Recent text")), (KEYS, t("اختصارات لوحة المفاتيح", "Keyboard shortcuts"))] {
            let r = y.at(x, s(12.0), s(40.0), s(40.0));
            y.touch(id, Kind::Icon, "", r, false, l.page).name = name.into();
            x -= s(44.0);
        }
        let (from, to) = (kept::lang(), kept::target());
        if two {
            let half = (inner - s(56.0)) / 2;
            let r = y.at(pad, s(66.0), half, s(40.0));
            let word = from.map_or(t("اكتشاف اللغة", "Detect language"), Lang::name);
            y.touch(HEARS, Kind::List, word, r, false, l.page).name = format!("{}: {word}", t("لغة التحدّث", "From"));
            let r = y.at(pad + half + s(8.0), s(66.0), s(40.0), s(40.0));
            y.touch(SWAP, Kind::Icon, "", r, false, l.page).name = t("تبديل اللغتين", "Swap languages").into();
            let r = y.at(pad + half + s(56.0), s(66.0), half, s(40.0));
            y.touch(TRANSLATE, Kind::List, to.name(), r, false, l.page).name = format!("{}: {}", t("لغة الترجمة", "To"), to.name());
        }
        let p = a.paper.borrow();
        let halves = Self::halves(y.w, h, two);
        for (i, b) in halves.iter().enumerate().take(1 + two as usize) {
            y.draw.push(Draw::Round(*b, 22.0 * scale(), l.card));
            y.draw.push(Draw::Ring(*b, 22.0 * scale(), l.line));
            let text = if i == 0 { &p.text } else { &p.other };
            let foot = b.y + b.h - s(44.0);
            let mut end = s(12.0);
            if !text.is_empty() {
                let done = self.copied.get() == Some(9 + i as u16);
                let word = if done { t("تم النسخ", "Copied") } else { t("نسخ", "Copy") };
                let r = y.at(b.x + b.w - end - s(32.0), foot, s(32.0), s(32.0));
                y.touch(if i == 0 { COPY } else { COPY_OTHER }, Kind::Icon, "", r, done, l.card).name = format!("{word}: {}", if i == 0 { t("النص", "text") } else { t("الترجمة", "translation") });
                end += s(38.0);
                if i == 0 && !p.busy {
                    let r = y.at(b.x + b.w - end - s(32.0), foot, s(32.0), s(32.0));
                    y.touch(WIPE, Kind::Icon, "", r, false, l.card).name = t("مسح النص", "Clear text").into();
                    end += s(38.0);
                }
            }
            // What is going on, in the box it is going on in
            let state = if i == 0 { p.note.clone() } else { p.turning.map_or_else(|| if p.other.is_empty() { String::new() } else { t("ترجمة آلية، راجعها قبل استخدامها", "Machine translation. Check it before use").into() }, |d| format!("{} {}%", t("يجري الترجمة…", "Translating…"), (d * 100.0) as u32)) };
            let r = y.at(b.x + s(20.0), foot, b.w - s(28.0) - end, s(32.0));
            y.text(&state, NOTE, r);
            let far = if i == 0 { (p.busy && !p.voice).then_some(p.done) } else { p.turning };
            if let Some(d) = far {
                let bar = bx(b.x + s(20.0), foot - s(8.0), b.w - s(40.0), s(3.0));
                y.draw.push(Draw::Round(bar, 9.0, l.line));
                let w = ((bar.w as f32 * d) as i32).max(s(3.0));
                let r = y.at(bar.x, bar.y, w, bar.h);
                y.draw.push(Draw::Round(r, 9.0, l.blue));
            }
        }
        // The files of these two languages are not here yet
        let lacks = if two { turn::missing(from, to) } else { 0 };
        if lacks > 0 {
            let b = halves[1];
            let mid = b.y + b.h / 2;
            if let Some((_, d)) = a.coming.get().filter(|c| c.0 == app::TURN) {
                y.middle(&format!("{} {}%", t("يجري تنزيل ملفات الترجمة…", "Downloading translation files…"), (d * 100.0) as u32), NOTE, bx(b.x, mid - s(34.0), b.w, s(28.0)));
                let bar = bx(b.x + b.w / 4, mid + s(4.0), b.w / 2, s(5.0));
                y.draw.push(Draw::Round(bar, 9.0, l.line));
                let r = y.at(bar.x, bar.y, ((bar.w as f32 * d) as i32).max(s(5.0)), bar.h);
                y.draw.push(Draw::Round(r, 9.0, l.blue));
            } else {
                let note = self.note.borrow();
                let words = if note.is_empty() { t("تُنزَّل ملفات اللغة مرة واحدة، ثم تعمل دون إنترنت.", "Download the language files once, then work offline.") } else { &note };
                y.middle(words, NOTE, bx(b.x + s(16.0), mid - s(44.0), b.w - s(32.0), s(28.0)));
                let word = format!("{} · {} {}", t("تنزيل", "Download"), lacks.div_ceil(1 << 20), t("م.ب", "MB"));
                let bw = y.room(&word);
                y.touch(GET, Kind::Full, &word, bx(b.x + (b.w - bw) / 2, mid - s(6.0), bw, s(40.0)), false, l.card);
            }
        }
        // What is spoken, over the orb; the translation has it above its boxes.
        if !two {
            let word = from.map_or(t("اكتشاف اللغة", "Detect language"), Lang::spoken);
            let w = wide(word, ACTION) + s(64.0);
            y.touch(HEARS, Kind::List, word, bx((y.w - w) / 2, h - s(152.0), w, s(34.0)), false, l.page).name = format!("{}: {word}", t("لغة التحدّث", "Spoken language"));
        }
        // The orb: a touch, and it listens
        let (cx, cy, n) = (y.w / 2, h - s(62.0), s(132.0) & !1);
        let listens = a.recording();
        if !listens {
            y.draw.push(Draw::Orb(cx - n / 2, cy - n / 2, n));
        }
        let name = if listens { t("إنهاء التسجيل", "Stop recording") } else { t("بدء التسجيل", "Start recording") };
        let d = s(92.0);
        if !(p.busy && !p.voice) {
            y.touch(RECORD, Kind::Orb, "", bx(cx - d / 2, cy - d / 2, d, d), listens, l.page).name = name.into();
        }
        let row = cy - s(20.0);
        if p.busy && !p.voice {
            let word = t("إيقاف", "Stop");
            let bw = y.room(word);
            let r = y.at(pad, row, bw, s(40.0));
            y.touch(STOP, Kind::Quiet, word, r, false, l.page);
        } else if !p.busy {
            let word = t("اختيار ملف", "Choose file");
            let bw = y.room(word);
            let r = y.at(pad, row, bw, s(40.0));
            y.touch(FILE, Kind::Quiet, word, r, false, l.page).name = t("تحويل ملف صوت أو فيديو إلى نص", "Turn an audio or video file into text").into();
            if !p.text.is_empty() {
                let word = t("حفظ في ملف", "Save to file");
                let bw = y.room(word);
                let r = y.at(y.w - pad - bw, row, bw, s(40.0));
                y.touch(SAVE, Kind::Quiet, word, r, false, l.page);
            }
        }
    }

    /// The keys, on a card over the window: under its button, or in the middle the first time.
    fn keys_card(&self, under: Option<u16>) {
        let a = app();
        let own = a.trigger.get().name();
        let line = |key: String, words: String| CardLine { key, words, end: String::new(), touch: false };
        let lines = vec![
            line(own.clone(), t("اضغط مطوّلًا وتحدّث ليُكتب كلامك", "Hold and speak to type").into()),
            line(a.english.get().name(), format!("{} {}", t("اضغط مطوّلًا ليُترجم إلى", "Hold and speak to type in"), kept::target().name())),
            line(format!("{own} ×2"), t("تسجيل متواصل، وضغطة لإنهائه", "Hands-free. Press once to stop").into()),
        ];
        let foot = t("تعمل في أي برنامج. ولتغيير اللغة أثناء الكلام، اضغط على الكرة.", "They work in any app. To change language while you speak, click the orb.");
        Card::open(self.hwnd(), t("اختصارات لوحة المفاتيح", "Keyboard shortcuts"), foot, lines, under.and_then(|id| self.below(id)));
    }

    fn recent_card(&self) {
        let lines: Vec<CardLine> = app().said.borrow().iter().map(|(w, time)| CardLine { key: String::new(), words: w.clone(), end: time.clone(), touch: true }).collect();
        let foot = if lines.is_empty() { t("لا توجد نصوص بعد. تظهر هنا آخر خمسة نصوص لنسخها، وتُمحى عند إنهاء البرنامج.", "Nothing yet. Your last five texts appear here to copy, and are cleared when you quit.") } else { "" };
        Card::open(self.hwnd(), t("آخر النصوص", "Recent text"), foot, lines, self.below(RECENT));
    }

    /// The corner under a button, on the screen, on the side where reading ends.
    fn below(&self, id: u16) -> Option<(i32, i32)> {
        let r = self.touch.borrow().iter().find(|c| c.0.id == id).map(|c| c.0.r)?;
        let all = self.touch.borrow().iter().filter(|c| c.0.id == SETTINGS).map(|c| c.0.r).next().unwrap_or(r);
        let mut p = POINT { x: if arabic() { all.x } else { all.x + all.w }, y: r.y + r.h + s(8.0) };
        unsafe { ClientToScreen(self.hwnd(), &mut p) };
        Some((p.x, p.y))
    }

    /// The live orb stands where the drawn one was.
    fn place(&self) {
        let at = if self.page.get() == Some(Page::Home) && app().recording() && self.h.get() != 0 && unsafe { IsIconic(self.hwnd()) } == 0 {
            self.touch.borrow().iter().find(|c| c.0.id == RECORD).map(|c| {
                let mut p = POINT { x: c.0.r.x + c.0.r.w / 2, y: c.0.r.y + c.0.r.h / 2 };
                unsafe { ClientToScreen(self.hwnd(), &mut p) };
                (p.x, p.y)
            })
        } else {
            None
        };
        app().place_ball(at);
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

    fn choices(&self, y: &mut Lay, h: i32) {
        let (pad, l, a) = (s(32.0), y.l, app());
        self.head(y, t("الإعدادات", "Settings"));
        let inner = y.w - 2 * pad;
        let mut top = s(74.0);
        let row = |y: &mut Lay, top: &mut i32, name: &str, under: &str, end: i32| {
            y.draw.push(Draw::Round(bx(pad, *top, inner, 1), 0.0, l.line));
            let w = inner - end - s(12.0);
            let b = y.at(pad, *top + s(if under.is_empty() { 17.0 } else { 5.0 }), w, s(26.0));
            y.text(name, ITEM, b);
            let b = y.at(pad, *top + s(30.0), w, s(24.0));
            y.text(under, NOTE, b);
            *top += s(61.0);
            *top - s(61.0) + s(10.0)
        };
        // The two keys
        let turns = format!("{} {}", t("اضغط مطوّلًا للترجمة إلى", "Hold to translate into"), kept::target().name());
        for (id, second, name, under, key) in [
            (KEY, false, t("مفتاح الإملاء", "Dictation key"), t("اضغط مطوّلًا وتحدّث", "Hold and speak"), a.trigger.get()),
            (SECOND, true, t("مفتاح الترجمة", "Translation key"), turns.as_str(), a.english.get()),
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
        let hears = kept::lang().map_or(t("تحديد تلقائي للغة", "Detected automatically"), Lang::spoken);
        let own = kept::mic().map(|m| self.inputs.borrow().iter().find(|i| i.id == m).map_or_else(|| t("الميكروفون المحدد غير موصول", "The chosen one is not connected").to_string(), |i| i.name.clone()));
        let own = own.unwrap_or_else(|| t("اختيار تلقائي", "Chosen automatically").into());
        for (id, name, under, word) in [
            (MICS, t("الميكروفون", "Microphone"), own.as_str(), t("إدارة", "Manage")),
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
            (MIXED, t("العربية الممزوجة بالإنجليزية", "Arabic mixed with English"), t("كتابة الكلمات الإنجليزية بحروفها عند التعرف عليها", "Writes the English words it recognizes in English letters"), kept::mixed()),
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

    fn microphones(&self, y: &mut Lay, h: i32) {
        let (pad, l, a) = (s(32.0), y.l, app());
        self.head(y, t("الميكروفون", "Microphone"));
        let inner = y.w - 2 * pad;
        let all = self.inputs.borrow();
        // One that was chosen and is not there now leaves the choice to the program until it is back.
        let chosen = kept::mic().and_then(|m| all.iter().position(|i| i.id == m));
        let mut top = s(74.0);
        let foot = h - s(150.0);
        let auto = t("اختيار تلقائي", "Automatic").to_string();
        let rows = std::iter::once((auto, t("يستخدم الميكروفون الذي يلتقط صوتك", "Uses the one that picks up your voice"))).chain(all.iter().map(|i| (i.name.clone(), "")));
        for (n, (name, under)) in rows.enumerate() {
            let tall = s(if under.is_empty() { 50.0 } else { 64.0 });
            if top + tall > foot {
                break;
            }
            y.draw.push(Draw::Round(bx(pad, top, inner, 1), 0.0, l.line));
            let on = chosen.map_or(0, |c| c + 1) == n;
            let c = y.touch(MIC + n as u16, Kind::Choice, &name, bx(pad - s(10.0), top + s(3.0), inner + s(20.0), tall - s(5.0)), on, l.page);
            c.end = under.into();
            c.name = format!("{name}{}", if on { t("، محدد", ", selected") } else { "" });
            top += tall;
        }
        y.draw.push(Draw::Round(bx(pad, top, inner, 1), 0.0, l.line));
        // Trying it: how loud it hears, and which one is heard
        let trying = a.trying.borrow();
        let (level, state) = match trying.as_ref() {
            Some((m, _)) if m.failed() && mic::blocked() => (0.0, t("ويندوز يمنع الوصول إلى الميكروفون.", "Windows is blocking the microphone.").to_string()),
            Some((m, _)) if m.failed() => (0.0, t("تعذّر تشغيل الميكروفون. تحقق من توصيله.", "The microphone could not start. Check that it is connected.").into()),
            Some((m, _)) => (m.level(), format!("{} {}", t("يستمع عبر:", "Listening through:"), m.name())),
            None if mic::blocked() => (0.0, t("ويندوز يمنع الوصول إلى الميكروفون.", "Windows is blocking the microphone.").into()),
            None if all.is_empty() => (0.0, t("لا يوجد ميكروفون متصل.", "No microphone is connected.").into()),
            None => (0.0, t("جرّب الميكروفون، وتحرّك المؤشر يعني أن صوتك مسموع.", "Try it. If the bar moves, you are heard.").into()),
        };
        let b = y.at(pad, foot + s(8.0), inner, s(26.0));
        y.text(&state, NOTE, b);
        let bar = bx(pad, foot + s(46.0), inner, s(8.0));
        y.draw.push(Draw::Round(bar, 99.0, l.line));
        // From a whisper to a loud voice, as the ear measures it.
        let far = ((20.0 * level.max(1e-5).log10() + 56.0) / 44.0).clamp(0.0, 1.0);
        if far > 0.0 {
            let b = y.at(pad, bar.y, ((inner as f32 * far) as i32).max(s(8.0)), bar.h);
            y.draw.push(Draw::Round(b, 99.0, l.blue));
        }
        let word = if trying.is_some() { t("إنهاء التجربة", "Stop") } else { t("تجربة الميكروفون", "Try it") };
        let bw = y.room(word);
        let r = y.at(pad, foot + s(76.0), bw, s(40.0));
        y.touch(TRY, if trying.is_some() { Kind::Quiet } else { Kind::Full }, word, r, false, l.page);
        if mic::blocked() {
            let word = t("فتح إعدادات ويندوز", "Open Windows settings");
            let w = y.room(word);
            let r = y.at(pad + bw + s(10.0), foot + s(76.0), w, s(40.0));
            y.touch(ALLOW, Kind::Quiet, word, r, false, l.page);
        }
    }

    fn tongues(&self, y: &mut Lay, h: i32) {
        let (pad, l, a) = (s(32.0), y.l, app());
        self.head(y, t("اللغات", "Languages"));
        let inner = y.w - 2 * pad;
        let hears = kept::lang();
        let mut top = s(78.0);
        for (id, name, under, word) in [
            (HEARS, t("لغة التحدّث", "Spoken language"), t("التلقائي يفهم التبديل بين اللغات", "Automatic follows you between languages"), hears.map_or(t("تلقائي", "Automatic"), Lang::spoken)),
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
        // The files of the translation
        {
            y.draw.push(Draw::Round(bx(pad, top, inner, 1), 0.0, l.line));
            let room = turn::room(&tongues::folder());
            let name = t("ملفات الترجمة", "Translation files");
            let under = if room > 0 { format!("{} {} {}", t("المساحة المستخدمة:", "Using"), room.div_ceil(1 << 20), t("م.ب", "MB")) } else { t("تُنزَّل من صفحة «ترجمة» عند الحاجة", "Get them on the Translate page").into() };
            let word = t("حذف", "Remove");
            let bw = if room > 0 { y.room(word) } else { 0 };
            let b = y.at(pad, top + s(11.0), inner - bw - s(12.0), s(26.0));
            y.text(name, ITEM, b);
            let b = y.at(pad, top + s(37.0), inner - bw - s(12.0), s(24.0));
            y.text(&under, NOTE, b);
            if room > 0 {
                let r = y.at(y.w - pad - bw, top + s(17.0), bw, s(40.0));
                y.touch(DROP, Kind::Quiet, word, r, false, l.page).name = format!("{word}: {name}");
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
        if self.filling.get() || self.page.get() != Some(Page::Home) || self.boxes[0].get() == 0 {
            return;
        }
        let was = {
            let mut p = app().paper.borrow_mut();
            if p.busy {
                return;
            }
            let was = p.text.is_empty();
            p.text = self.words(0);
            p.lines.clear();
            p.note.clear();
            was != p.text.is_empty() || self.kinds[0].get().is_some_and(|k| k.1 != p.rtl())
        };
        app().typed();
        // The buttons under it come with the first letter and go with the last.
        if was {
            self.refresh();
        }
    }

    /// Somebody's words are kept as soon as the page is left, too.
    fn keep(&self) {
        if self.page.get() == Some(Page::Words) && self.boxes[0].get() != 0 {
            let w = self.words(0);
            if w != kept::words() && kept::set_words(&w) {
                app().anew();
            }
        }
    }

    /// A list under what was touched, with the one that is chosen now; `pick` is told which is taken.
    fn list(&self, id: u16, all: &[(String, bool)], pick: impl FnOnce(usize) + 'static) {
        let Some(r) = self.touch.borrow().iter().find(|c| c.0.id == id).map(|c| c.0.r) else { return };
        let w = r.w.max(s(240.0));
        let mut c: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetClientRect(self.hwnd(), &mut c) };
        // Low in the window it opens upwards. It begins where the button does; over the middle of the page, in the middle.
        let up = r.y > c.bottom / 2;
        let left = if up { r.x + (r.w - w) / 2 } else if arabic() { r.x + r.w - w } else { r.x };
        let mut p = POINT { x: if arabic() { left } else { left + w }, y: if up { r.y - s(6.0) } else { r.y + r.h + s(6.0) } };
        unsafe { ClientToScreen(self.hwnd(), &mut p) };
        Card::list(self.hwnd(), all, if up { Spot::Over(p.x, p.y) } else { Spot::Under(p.x, p.y) }, w, move |i| {
            pick(i);
            app().face.refresh();
        });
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
        self.place();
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

    /// The boxes with words: real ones, so that what is in them can be mended, chosen and copied.
    fn edit(&self, w: i32, h: i32) {
        let page = self.page.get();
        let down = |mut b: Box2| {
            b.y += strip();
            b
        };
        let p = app().paper.borrow();
        let (home, mine, two) = (page == Some(Page::Home), page == Some(Page::Words), app().mode.get());
        let halves = Self::halves(w, h - strip(), two);
        let mut b = paper_box(w, h - strip());
        b = bx(b.x + s(18.0), b.y + s(16.0), b.w - s(26.0), b.h - s(32.0));
        let target = kept::target().it();
        let all: [Option<(Page, Box2, bool, bool, &str)>; 2] = [
            if home { Some((Page::Home, down(Self::inside(halves[0])), p.rtl(), p.busy, &p.text)) } else if mine { Some((Page::Words, down(b), arabic(), false, "")) } else { None },
            (home && two && (!p.other.is_empty() || turn::here(kept::lang(), kept::target()))).then(|| (Page::Home, down(Self::inside(halves[1])), target.rtl, true, p.other.as_str())),
        ];
        for (i, want) in all.into_iter().enumerate() {
            unsafe {
                let mut e = self.boxes[i].get() as HWND;
                let keep = want.as_ref().is_some_and(|x| self.kinds[i].get().is_some_and(|k| k.0 == x.0));
                if !e.is_null() && !keep {
                    self.boxes[i].set(0);
                    DestroyWindow(e);
                    e = null_mut();
                }
                let Some((page, b, rtl, still, text)) = want else { continue };
                let fresh = e.is_null();
                if fresh {
                    // English reads from the left, or its full stops stand on the wrong side.
                    let ex = if rtl { WS_EX_RTLREADING | WS_EX_RIGHT | WS_EX_LEFTSCROLLBAR } else { 0 };
                    let name = win::w(match (page, i) { (Page::Words, _) => t("كلمات مخصصة", "Custom words"), (_, 0) => t("النص", "Text"), _ => t("الترجمة", "Translation") });
                    e = CreateWindowExW(ex, win::w("EDIT").as_ptr(), name.as_ptr(), WS_CHILD | WS_TABSTOP | WS_VSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_NOHIDESEL | ES_WANTRETURN) as u32, b.x, b.y, b.w, b.h, self.hwnd(), (EDIT + i) as HMENU, win::instance(), std::ptr::null());
                    SendMessageW(e, EM_SETLIMITTEXT, 0, 0);
                    SendMessageW(e, WM_SETFONT, font(WORDS) as usize, 0);
                    SetWindowTheme(e, win::w(if look().dark { "DarkMode_Explorer" } else { "Explorer" }).as_ptr(), std::ptr::null());
                    SetWindowSubclass(e, Some(box_proc), 1, 0);
                    self.boxes[i].set(e as usize);
                    self.kinds[i].set(Some((page, rtl)));
                    self.filling.set(true);
                    SetWindowTextW(e, win::w(if page == Page::Words { kept::words() } else { String::new() }.as_str()).as_ptr());
                    self.filling.set(false);
                }
                // It turns to the way of what is in it, under somebody's hands too.
                if self.kinds[i].get().is_some_and(|k| k.1 != rtl) {
                    let side = (WS_EX_RTLREADING | WS_EX_RIGHT | WS_EX_LEFTSCROLLBAR) as i32;
                    let has = GetWindowLongW(e, GWL_EXSTYLE);
                    SetWindowLongW(e, GWL_EXSTYLE, if rtl { has | side } else { has & !side });
                    SetWindowPos(e, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
                    self.kinds[i].set(Some((page, rtl)));
                }
                MoveWindow(e, b.x, b.y, b.w, b.h, 1);
                if page == Page::Home {
                    SendMessageW(e, EM_SETREADONLY, still as usize, 0);
                    let has = self.words(i);
                    // What somebody mends by hand is taken at once by `take`, so a difference is something new to show.
                    if text != has {
                        self.filling.set(true);
                        if p.busy && !has.is_empty() && text.starts_with(&has) {
                            // Only what is new is added, so the place somebody reads does not jump.
                            let n = has.encode_utf16().count();
                            SendMessageW(e, EM_SETSEL, n, n as isize);
                            SendMessageW(e, EM_REPLACESEL, 0, win::w(&text[has.len()..]).as_ptr() as LPARAM);
                        } else {
                            SetWindowTextW(e, win::w(text).as_ptr());
                        }
                        self.filling.set(false);
                    }
                }
                let lines = SendMessageW(e, EM_GETLINECOUNT, 0, 0) as i32;
                ShowScrollBar(e, SB_VERT, (lines * measure("م", WORDS, 0).h > b.h) as i32);
                if fresh {
                    ShowWindow(e, SW_SHOWNA);
                }
            }
        }
    }

    /// The words in a box, as they are now.
    fn words(&self, i: usize) -> String {
        let e = self.boxes[i].get() as HWND;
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
            Kind::Orb => {
                // While it listens the live one stands here, over the window.
                if !c.on {
                    let n = s(132.0) & !1;
                    if let Some(o) = self.orb.borrow().as_ref().filter(|o| o.0 == n) {
                        p.over(&o.1, n, (w - n) / 2, (h - n) / 2);
                    }
                }
                if hot && !c.on {
                    p.ring(whole, r, k.max(1.0), l.line);
                }
            }
            Kind::Icon => {
                if hot || press {
                    p.round(whole, r, shade(if c.back == l.card { l.line } else { l.card }));
                }
                let (x, y, col, th) = (w as f32 / 2.0, h as f32 / 2.0, if hot { l.ink } else { l.muted }, 1.6 * k);
                let dot = |p: &mut Canvas, a: f32, b: f32, d: f32| p.round(bx((x + (a - d / 2.0) * k).round() as i32, (y + (b - d / 2.0) * k).round() as i32, (d * k).round() as i32, (d * k).round() as i32), 99.0, col);
                let ring = |p: &mut Canvas, a: f32, b: f32, d: f32| p.ring(bx((x + (a - d / 2.0) * k).round() as i32, (y + (b - d / 2.0) * k).round() as i32, (d * k).round() as i32, (d * k).round() as i32), 99.0, th, col);
                let line = |p: &mut Canvas, a: (f32, f32), b: (f32, f32)| p.line((x + a.0 * k, y + a.1 * k), (x + b.0 * k, y + b.1 * k), th, col);
                match c.id {
                    // Copied: a tick, for a moment
                    COPY | COPY_OTHER if c.on => {
                        p.line((x - 5.5 * k, y + 0.5 * k), (x - 1.5 * k, y + 4.5 * k), 2.0 * k, l.blue);
                        p.line((x - 1.5 * k, y + 4.5 * k), (x + 6.0 * k, y - 4.0 * k), 2.0 * k, l.blue);
                    }
                    COPY | COPY_OTHER => {
                        // One sheet over another: of the one behind only its corner is seen.
                        let sheet = |dx: f32, dy: f32| bx((x + dx * k).round() as i32, (y + dy * k).round() as i32, (11.0 * k).round() as i32, (11.0 * k).round() as i32);
                        p.ring(sheet(-3.0, -8.0), 3.0 * k, th, col);
                        let front = sheet(-8.0, -3.0);
                        let under = if hot || press { shade(l.line) } else { c.back };
                        p.round(bx(front.x - s(1.5), front.y - s(1.5), front.w + s(3.0), front.h + s(3.0)), 4.0 * k, under);
                        p.ring(front, 3.0 * k, th, col);
                    }
                    KEYS => {
                        ring(&mut p, 0.0, 0.0, 18.0);
                        dot(&mut p, 0.0, -4.0, 2.4);
                        line(&mut p, (0.0, -0.6), (0.0, 4.6));
                    }
                    RECENT => {
                        ring(&mut p, 0.0, 0.0, 18.0);
                        line(&mut p, (0.0, -4.8), (0.0, 0.4));
                        line(&mut p, (0.0, 0.4), (3.6, 2.4));
                    }
                    SETTINGS => {
                        for (dy, at) in [(-6.4, 3.4), (0.0, -3.4), (6.4, 2.2)] {
                            line(&mut p, (-8.5, dy), (8.5, dy));
                            // Hollow: the line does not pass through them.
                            let b = bx((x + (at - 3.2) * k).round() as i32, (y + (dy - 3.2) * k).round() as i32, (6.4 * k).round() as i32, (6.4 * k).round() as i32);
                            p.round(b, 99.0, if hot || press { shade(l.card) } else { c.back });
                            p.ring(b, 99.0, th, col);
                        }
                    }
                    SWAP => {
                        for (dy, d) in [(-3.6, 1.0), (3.6, -1.0)] {
                            line(&mut p, (-7.5, dy), (7.5, dy));
                            line(&mut p, (7.5 * d, dy), (4.0 * d, dy - 3.2));
                            line(&mut p, (7.5 * d, dy), (4.0 * d, dy + 3.2));
                        }
                    }
                    _ => {
                        line(&mut p, (-4.5, -4.5), (4.5, 4.5));
                        line(&mut p, (-4.5, 4.5), (4.5, -4.5));
                    }
                }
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
            Kind::Choice => {
                if hot || press || focus {
                    p.round(whole, 12.0 * k, shade(if l.dark { l.card } else { 0xEBEBEF }));
                }
                let (ar, pad, tick) = (arabic(), s(10.0), s(30.0));
                let line = |y: i32, h: i32| bx(if ar { pad + tick } else { pad }, y, w - 2 * pad - tick, h);
                if c.end.is_empty() {
                    p.text(&c.text, ITEM, line(0, h), l.ink, Side::Start, false);
                } else {
                    p.text(&c.text, ITEM, line(s(4.0), s(28.0)), l.ink, Side::Start, false);
                    p.text(&c.end, NOTE, line(s(30.0), s(24.0)), l.muted, Side::Start, false);
                }
                if c.on {
                    let (x, y) = (if ar { pad + s(8.0) } else { w - pad - s(8.0) } as f32, h as f32 / 2.0);
                    p.line((x - 6.0 * k, y), (x - 2.0 * k, y + 4.2 * k), 2.0 * k, l.blue);
                    p.line((x - 2.0 * k, y + 4.2 * k), (x + 6.5 * k, y - 4.6 * k), 2.0 * k, l.blue);
                }
            }
        }
        if focus {
            p.ring(whole, if c.kind == Kind::Choice { 12.0 * k } else { r }, 2.0 * k, l.blue);
        }
        unsafe { BitBlt(d.hDC, 0, 0, w, h, p.dc, 0, 0, SRCCOPY) };
    }

    fn pressed(&self, id: u16) {
        let a = app();
        match id {
            FILE => a.add(self.ask_files()),
            SETTINGS => {
                *self.inputs.borrow_mut() = mic::inputs();
                self.go(Page::Settings);
            }
            MICS => self.mics(),
            ALLOW => win::visit("ms-settings:privacy-microphone"),
            TRY => {
                let on = a.trying.borrow().is_none();
                a.try_mic(on);
                if on {
                    unsafe { SetTimer(self.hwnd(), 2, 70, None) };
                }
            }
            MIC..=1331 => {
                let id = (id - MIC).checked_sub(1).and_then(|i| self.inputs.borrow().get(i as usize).map(|i| i.id.clone()));
                kept::set_mic(id.as_deref());
                // What is being tried is the new one at once.
                if a.trying.borrow().is_some() {
                    a.try_mic(true);
                }
            }
            BACK | 2 => match self.page.get() {
                Some(Page::Settings) => {
                    if a.choosing.get() {
                        a.choose(false, false);
                    }
                    self.go(Page::Home);
                }
                Some(Page::Tongues | Page::Words | Page::Mics) => self.go(Page::Settings),
                _ => {}
            },
            STOP => a.stop_paper(),
            COPY => {
                if win::copy(self.hwnd(), &self.words(0).replace(app::MARK, "")) {
                    self.mark(9);
                }
            }
            COPY_OTHER => {
                if win::copy(self.hwnd(), &self.words(1).replace(app::MARK, "")) {
                    self.mark(10);
                }
            }
            WIPE => a.wipe(),
            KEYS => return self.keys_card(Some(KEYS)),
            RECENT => return self.recent_card(),
            SAYS | TURNS => a.switch(id == TURNS),
            SWAP => a.swap(),
            SAVE => self.save(),
            KEY | SECOND => {
                let same = a.second.get() == (id == SECOND);
                a.choose(!(a.choosing.get() && same), id == SECOND);
                self.say("");
            }
            RECORD => return if a.recording() { a.enough() } else { a.record() },
            GET => {
                self.say("");
                a.bring(app::TURN);
            }
            TONGUES => self.go(Page::Tongues),
            WORDS_ => self.go(Page::Words),
            HEARS => {
                let (now, all) = (kept::lang(), tongues::ready());
                let mut names = vec![(t("اكتشاف اللغة", "Detect language").to_string(), now.is_none())];
                names.extend(all.iter().map(|&l| (l.spoken().to_string(), now == Some(l))));
                names.push((t("لغات أخرى…", "More languages…").to_string(), false));
                self.list(id, &names, move |i| match i.checked_sub(1).map(|i| all.get(i)) {
                    None => app().hears(None),
                    Some(Some(&l)) => app().hears(Some(l)),
                    Some(None) if app().recording() => app().enough(),
                    Some(None) => app().face.go(Page::Tongues),
                });
            }
            TRANSLATE => {
                let (now, all) = (kept::target(), turn::all().collect::<Vec<_>>());
                let names: Vec<_> = all.iter().map(|&l| (l.name().to_string(), l == now)).collect();
                self.list(id, &names, move |i| {
                    app().face.say("");
                    app().wants(all[i]);
                });
            }
            DROP => {
                a.anew();
                turn::send_away(&tongues::folder());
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
            MIXED => {
                kept::set_mixed(!kept::mixed());
                a.anew();
            }
            LOOKS => kept::set_looks(!kept::looks()),
            // One touch for all of it: looks, downloads and puts it in place.
            // «Check now» only looks; a version that was found is brought by the next touch, on the button that says so.
            UPDATE => {
                let found = matches!(*a.news.borrow(), News::Found(..));
                a.update(found);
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
        let name = app().paper.borrow().name.clone();
        let name = PathBuf::from(if name.is_empty() { t("نص", "Text").to_string() } else { name }).with_extension("txt");
        let mut b = win::w(&name.to_string_lossy());
        b.resize(1024, 0);
        let subtitled = !app().paper.borrow().lines.is_empty();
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
            let what = if srt { hear::subtitles(&app().paper.borrow().lines) } else {
                let both: Vec<String> = (0..2).filter(|&i| self.boxes[i].get() != 0).map(|i| self.words(i).replace(app::MARK, "")).filter(|w| !w.is_empty()).collect();
                both.join("\r\n\r\n")
            };
            let ok = std::fs::write(to, format!("\u{FEFF}{what}")).is_ok();
            app().paper.borrow_mut().note = if ok { t("تم الحفظ.", "Saved.") } else { t("تعذّر الحفظ في هذا المجلد. اختر مجلدًا آخر.", "Could not save there. Choose another folder.") }.into();
        }
    }

    /// Tab, the arrows, the space bar and Escape, as in any window of Windows.
    pub fn keys(&self, m: &MSG) -> bool {
        self.h.get() != 0 && unsafe { IsDialogMessageW(self.hwnd(), m) != 0 }
    }
}

/// The one box of the page of words.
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

/// A box with nothing in it says what it is for.
unsafe extern "system" fn box_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        let r = DefSubclassProc(h, m, w, l);
        let f = &app().face;
        if m == WM_PAINT && f.page.get() == Some(Page::Home) && GetWindowTextLengthW(h) == 0 {
            let first = f.boxes[0].get() == h as usize;
            let busy = app().paper.borrow().busy;
            let words = match (first, busy, app().mode.get()) {
                (true, true, _) => t("تحدّث الآن.\nاضغط على الكرة مرة أخرى للإنهاء.", "Speak now.\nPress the orb again to stop."),
                (true, _, false) => t("اضغط على الكرة وتحدّث بالعربية أو الإنجليزية.\nولتحديد لغة بعينها، اخترها من أعلى الكرة.", "Press the orb and speak Arabic or English.\nTo fix one language, choose it above the orb."),
                (true, _, true) => t("تحدّث، أو اكتب هنا للترجمة.", "Speak, or type here to translate."),
                _ => t("تظهر الترجمة هنا.", "The translation appears here."),
            };
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(h, &mut r);
            let mut c = Canvas::new(r.right, r.bottom);
            c.fill(look().card);
            c.text(words, WORDS, bx(s(2.0), 0, r.right - s(4.0), r.bottom), look().muted, Side::Start, true);
            let dc = GetDC(h);
            HideCaret(h);
            BitBlt(dc, 0, 0, r.right, r.bottom, c.dc, 0, 0, SRCCOPY);
            ShowCaret(h);
            ReleaseDC(h, dc);
        }
        r
    }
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
            WM_MOVE => f.place(),
            WM_MOUSEWHEEL if f.page.get() == Some(Page::Tongues) => {
                f.turn(if (w >> 16) as i16 > 0 { -1 } else { 1 });
                f.refresh();
            }
            WM_GETMINMAXINFO => {
                let i = &mut *(l as *mut MINMAXINFO);
                (i.ptMinTrackSize.x, i.ptMinTrackSize.y) = (s(520.0), s(700.0));
            }
            WM_COMMAND if w >> 16 == 0 => f.pressed(w as u16),
            WM_COMMAND if w >> 16 == EN_CHANGE as usize && w & 0xFFFF == EDIT && f.page.get() == Some(Page::Home) => f.take(),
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
            WM_TIMER if w == 2 => {
                let over = app().trying.borrow().as_ref().is_none_or(|t| t.1.elapsed().as_secs() >= 30);
                if over {
                    f.hush();
                }
                f.refresh();
            }
            // A microphone came or went.
            WM_DEVICECHANGE if matches!(f.page.get(), Some(Page::Mics | Page::Settings)) => {
                let now = mic::inputs();
                if *f.inputs.borrow() != now {
                    *f.inputs.borrow_mut() = now;
                    f.refresh();
                }
            }
            WM_TIMER => {
                KillTimer(h, 1);
                f.copied.set(None);
                f.refresh();
            }
            WM_SETTINGCHANGE => {
                f.dress();
                for b in &f.boxes {
                    let e = b.replace(0) as HWND;
                    if !e.is_null() {
                        DestroyWindow(e);
                    }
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
                f.hush();
                // Closed, it waits beside the clock, and what it was drawn with is let go.
                f.h.set(0);
                f.touch.borrow_mut().clear();
                Card::close();
                if app().recording() {
                    app().enough();
                }
                f.boxes.iter().for_each(|b| b.set(0));
                *f.orb.borrow_mut() = None;
                DestroyWindow(h);
            }
            _ => return DefWindowProcW(h, m, w, l),
        }
        0
    }
}
