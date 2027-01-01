//! The program: hold the key, speak, let go, and the words are written where you were.

use crate::face::Face;
use crate::float::{Ball, Card, Does, End, Notice, Pair, Spot};
use crate::hear::Line;
use crate::job::{self, Ask};
use crate::keys::{self, Buttons, Raw, Shield, Trigger};
use crate::mic::{self, Mic, Said};
use crate::orb::State;
use crate::tongues::{self, ARABIC, Lang};
use crate::words::t;
use crate::{kept, setup, turn, update, win};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::{Arc, atomic::Ordering::Relaxed, mpsc::Sender};
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::*,
    System::{DataExchange::COPYDATASTRUCT, SystemInformation::GetLocalTime},
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const EVENT: u32 = WM_APP + 1;
pub const QUIT: u32 = WM_APP + 2;
const SHOW: u32 = WM_APP + 3;
const TRAY: u32 = WM_APP + 4;

const HOLD: usize = 1;
const WATCH: usize = 2;
const TAIL: usize = 3;
const PASTE: usize = 4;
const WEEK: usize = 5;
const NOTE: usize = 6;
const TYPED: usize = 7;
const LIST: usize = 8;
/// Reads from the left up to here. Taken out of what is copied or saved.
pub const MARK: char = '\u{200E}';
/// The files of the translation, where packs of languages are counted.
pub const TURN: usize = usize::MAX;

pub enum Event {
    Engine(job::Told),
    Update(update::Told),
    Setup(Option<f32>, Result<PathBuf, String>),
    /// A language on its way: how much of it is here, or how it ended.
    Tongue(usize, Result<f32, update::Why>),
}

/// What is told from another thread to the program's own.
#[derive(Clone, Copy)]
pub struct Post(usize);
impl Post {
    pub fn send(self, e: Event) {
        let p = Box::into_raw(Box::new(e));
        if unsafe { PostMessageW(self.0 as HWND, EVENT, 0, p as LPARAM) } == 0 {
            drop(unsafe { Box::from_raw(p) });
        }
    }
}

/// A recording on its way to words.
pub struct Paper {
    pub queue: VecDeque<PathBuf>,
    pub name: String,
    /// The words of the files before this one.
    before: String,
    pub text: String,
    pub done: f32,
    pub note: String,
    pub busy: bool,
    pub lang: Lang,
    /// With their times, for subtitles; of one recording only.
    pub lines: Vec<Line>,
    /// Being said into the window now, not read from a file.
    pub voice: bool,
    /// The same in the other language, and how far it is while it is being made.
    pub other: String,
    pub turning: Option<f32>,
    /// Which text the translation was last asked for.
    id: u32,
    began: Instant,
}

impl Paper {
    /// Which way it reads: as its first letter does.
    pub fn rtl(&self) -> bool {
        rtl(&self.text)
    }
}

fn rtl(s: &str) -> bool {
    s.chars().find(|c| c.is_alphabetic()).map_or_else(crate::words::arabic, |c| ('\u{0590}'..='\u{08FF}').contains(&c))
}

#[derive(Clone, PartialEq)]
pub enum News {
    Quiet,
    Looking,
    Found(String, u64),
    Bringing(f32),
    Note(&'static str),
}

pub struct App {
    core: HWND,
    pub face: Face,
    ball: &'static Ball,
    notice: Notice,
    pair: Pair,
    engine: Sender<Ask>,
    test: Option<Said>,
    mic: RefCell<Option<Mic>>,
    /// What was said while the list of languages was still open: it is written once one is chosen.
    waits: RefCell<Option<Vec<i16>>>,
    /// Nothing came in last time that could be a voice.
    mute: Cell<bool>,
    /// A microphone that is only being tried, and since when.
    pub trying: RefCell<Option<(Mic, Instant)>>,
    shield: RefCell<Option<Shield>>,
    /// Follows the mouse, when one of its buttons is the key, or while a key is chosen.
    buttons: RefCell<Option<Buttons>>,
    pub trigger: Cell<Trigger>,
    /// The key that writes Arabic in English.
    pub english: Cell<Trigger>,
    /// Which of the two is being chosen: `true`, the second.
    pub second: Cell<bool>,
    /// Another key is being chosen: what is pressed now is the choice.
    pub choosing: Cell<bool>,
    alone: Cell<u16>,
    /// The modifiers held while choosing, followed one by one: asked of Windows later, a quick hand has let go of them.
    with: Cell<u32>,
    held: Cell<bool>,
    spoilt: Cell<bool>,
    /// Held long enough to be a wish to speak; and the orb is there.
    sure: Cell<bool>,
    shown: Cell<bool>,
    ending: Cell<bool>,
    /// Hands free: it hears with no key held. And when the key was last let go at once, to know two touches from one.
    free: Cell<bool>,
    /// And what it hears goes on the page of the window, not to another program.
    noting: Cell<bool>,
    /// The window's two uses: `true`, the translation.
    pub mode: Cell<bool>,
    /// The other key is held: what is said is wanted in English.
    turning: Cell<bool>,
    wanted: Cell<bool>,
    unsure: Cell<bool>,
    /// The window that was in front when somebody began to speak: the words go there or nowhere.
    target: Cell<usize>,
    tapped: Cell<Option<Instant>>,
    since: Cell<Instant>,
    tries: Cell<u32>,
    /// What was said since the program began, newest first. In memory only.
    /// What was said into the window since it began to listen.
    heard_now: RefCell<String>,
    pub said: RefCell<VecDeque<(String, String)>>,
    pub paper: RefCell<Paper>,
    pub news: RefCell<News>,
    tray: Cell<bool>,
    arrived: Cell<u32>,
    /// Set in the setup file: what it carries.
    pub pack: RefCell<Option<setup::Pack>>,
    pub starts: Cell<bool>,
    pub putting: Cell<Option<f32>>,
    /// The language that is being brought, and how much of it is here.
    pub coming: Cell<Option<(usize, f32)>>,
}

thread_local!(static APP: Cell<Option<&'static App>> = const { Cell::new(None) });

/// The program, from its own thread.
pub fn app() -> &'static App {
    APP.get().expect("the program's own thread")
}

fn level() -> f32 {
    app().mic.borrow().as_ref().map_or(0.0, |m| m.level())
}

pub struct Start {
    pub quiet: bool,
    pub settings: bool,
    pub files: Vec<PathBuf>,
    pub test: Option<PathBuf>,
    pub pack: Option<setup::Pack>,
}

/// Is it running already? Then it is only shown, and given the files.
fn other(s: &Start) -> bool {
    unsafe {
        let h = FindWindowW(win::w("NoxDictation.Core").as_ptr(), std::ptr::null());
        if h.is_null() {
            return false;
        }
        AllowSetForegroundWindow(u32::MAX);
        let all: Vec<String> = s.files.iter().map(|f| f.to_string_lossy().into_owned()).collect();
        let b = win::w(&all.join("\n"));
        let c = COPYDATASTRUCT { dwData: 1, cbData: b.len() as u32 * 2, lpData: b.as_ptr() as _ };
        SendMessageTimeoutW(h, WM_COPYDATA, 0, &c as *const _ as LPARAM, SMTO_ABORTIFHUNG, 3000, null_mut());
        true
    }
}

pub fn run(s: Start) {
    if s.pack.is_none() && other(&s) {
        return;
    }
    let class = if s.pack.is_some() { "NoxDictation.Setup" } else { "NoxDictation.Core" };
    let core = win::window(class, Some(core_proc), kept::NAME, WS_POPUP, WS_EX_TOOLWINDOW, (0, 0, 0, 0), null_mut());
    let post = Post(core as usize);
    // Voices in place of microphones: one file, or several with «;» between them.
    let test = s.test.map(|f| {
        let one = |f: &str| std::fs::read(f).map(|b| b[44.min(b.len())..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect()).unwrap_or_default();
        Arc::new(f.to_string_lossy().split(';').map(one).collect::<Vec<Vec<i16>>>())
    });
    let a: &'static App = Box::leak(Box::new(App {
        core,
        face: Face::default(),
        ball: Ball::new(level),
        notice: Notice::new(),
        pair: Pair::new(),
        waits: RefCell::new(None),
        mute: Cell::new(false),
        trying: RefCell::new(None),
        engine: job::start(tongues::folder(), move |t| post.send(Event::Engine(t))),
        test,
        mic: RefCell::new(None),
        buttons: RefCell::new(None),
        shield: RefCell::new(None),
        trigger: Cell::new(kept::trigger()),
        english: Cell::new(kept::english()),
        second: Cell::new(false),
        choosing: Cell::new(false),
        alone: Cell::new(0),
        with: Cell::new(0),
        held: Cell::new(false),
        spoilt: Cell::new(false),
        sure: Cell::new(false),
        shown: Cell::new(false),
        ending: Cell::new(false),
        free: Cell::new(false),
        noting: Cell::new(false),
        mode: Cell::new(kept::turning()),
        turning: Cell::new(false),
        wanted: Cell::new(false),
        unsure: Cell::new(false),
        target: Cell::new(0),
        tapped: Cell::new(None),
        since: Cell::new(Instant::now()),
        tries: Cell::new(0),
        heard_now: RefCell::default(),
        said: RefCell::default(),
        paper: RefCell::new(Paper { queue: VecDeque::new(), name: String::new(), before: String::new(), text: String::new(), done: 0.0, note: String::new(), busy: false, lang: ARABIC, lines: Vec::new(), voice: false, other: String::new(), turning: None, id: 0, began: Instant::now() }),
        news: RefCell::new(News::Quiet),
        tray: Cell::new(false),
        arrived: Cell::new(unsafe { RegisterWindowMessageW(win::w("TaskbarCreated").as_ptr()) }),
        pack: RefCell::new(s.pack),
        starts: Cell::new(true),
        putting: Cell::new(None),
        coming: Cell::new(None),
    }));
    APP.set(Some(a));
    if a.pack.borrow().is_some() {
        a.face.open();
    } else {
        keys::listen(core, false, true);
        a.ask_key(true);
        a.follow_mouse();
        a.put_tray();
        unsafe { SetTimer(core, WEEK, 5 * 60_000, None) };
        if !s.quiet || !s.files.is_empty() {
            a.face.open();
            if s.settings {
                a.face.settings();
            }
            a.add(s.files);
        }
    }
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            // While a key is being chosen, it is not also pressed on what is in front.
            if a.choosing.get() && matches!(m.message, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP | WM_CHAR | WM_SYSCHAR) {
                continue;
            }
            if !a.face.keys(&m) {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}

impl App {
    pub fn post(&self) -> Post {
        Post(self.core as usize)
    }

    fn timer(&self, id: usize, ms: u32) {
        unsafe { SetTimer(self.core, id, ms, None) };
    }

    fn stop(&self, id: usize) {
        unsafe { KillTimer(self.core, id) };
    }

    pub fn quit(&self) {
        self.tray_note(NIM_DELETE, |_| {});
        unsafe { PostQuitMessage(0) };
    }

    // ---- The key ----

    /// A key with others beside it is asked of Windows, which then keeps it from the program in front. False: somebody has it.
    fn ask_key(&self, on: bool) -> bool {
        let mut had = true;
        for (id, t) in [(1, self.trigger.get()), (2, self.english.get())] {
            unsafe {
                UnregisterHotKey(self.core, id);
                if let (Trigger::With(m, k), true) = (t, on) {
                    had &= RegisterHotKey(self.core, id, m | MOD_NOREPEAT, k as u32) != 0;
                }
            }
        }
        had
    }

    pub fn choose(&self, on: bool, second: bool) {
        self.choosing.set(on);
        self.second.set(second);
        self.alone.set(0);
        self.with.set(keys::beside(0) & !MOD_WIN);
        self.ask_key(!on);
        self.follow_mouse();
    }

    /// The mouse is followed only for whoever wants it.
    fn follow_mouse(&self) {
        let all = [VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2];
        if self.choosing.get() {
            Buttons::keep(all.into_iter());
        } else {
            Buttons::keep(all.into_iter().filter(|&k| [self.trigger.get(), self.english.get()].contains(&Trigger::Alone(k))));
        }
        let mut b = self.buttons.borrow_mut();
        if !Buttons::kept() {
            *b = None;
        } else if b.is_none() {
            *b = Buttons::new(self.core);
        }
    }

    fn chosen(&self, t: Trigger) {
        let second = self.second.get();
        let (this, other) = if second { (&self.english, &self.trigger) } else { (&self.trigger, &self.english) };
        let was = this.replace(t);
        self.choosing.set(false);
        if t.allowed() && t != other.get() && self.ask_key(true) {
            if second { kept::set_english(t) } else { kept::set_trigger(t) }
            self.face.say("");
        } else {
            let taken = t == other.get();
            this.set(was);
            self.ask_key(true);
            self.face.say(if taken {
                crate::words::t("مخصص للوظيفة الأخرى، اختر غيره", "Taken. Choose another key")
            } else if t.allowed() {
                crate::words::t("يستخدمه برنامج آخر، اختر غيره", "In use by another program")
            } else {
                crate::words::t("يُستخدم في الكتابة، أضف Ctrl أو Alt", "Used for typing. Add Ctrl or Alt")
            });
        }
        self.follow_mouse();
        self.face.refresh();
    }

    fn raw(&self, r: Raw) {
        match r {
            // On the orb, its capsule or its list: that is not for another program. Anywhere else, the list is only closed.
            Raw::Mouse if Card::over() || self.ball.over() || self.pair.over() => {}
            Raw::Mouse if Card::floating() => Card::close_floating(),
            Raw::Mouse if self.held.get() && !self.free.get() && matches!(self.current(), Trigger::Alone(k) if !keys::button(k)) => self.spoil(),
            Raw::Mouse => {}
            Raw::Key(vk, down) if self.choosing.get() => {
                let modifier = (VK_LSHIFT..=VK_RMENU).contains(&vk);
                if vk == VK_ESCAPE {
                    if down {
                        self.choose(false, false);
                        self.face.refresh();
                    }
                } else if modifier {
                    let bit = match vk {
                        VK_LMENU | VK_RMENU => MOD_ALT,
                        VK_LCONTROL | VK_RCONTROL => MOD_CONTROL,
                        _ => MOD_SHIFT,
                    };
                    self.with.set(if down { self.with.get() | bit } else { self.with.get() & !bit });
                    // Let go with nothing pressed beside it, it is wanted by itself.
                    if down {
                        self.alone.set(vk);
                    } else if self.alone.get() == vk {
                        self.chosen(Trigger::Alone(vk));
                    }
                } else if keys::button(vk) {
                    // When it is let go: the press that chose it is not also the first to speak with.
                    if !down {
                        self.chosen(Trigger::Alone(vk));
                    }
                } else if down && !matches!(vk, VK_LWIN | VK_RWIN) {
                    self.chosen(Trigger::With(self.with.get(), vk));
                }
            }
            Raw::Key(vk, down) => match {
                // Which of the two keys begins; while one is held, it stays that one.
                if down && !self.held.get() && !self.ending.get() {
                    if self.english.get() == Trigger::Alone(vk) {
                        self.turning.set(true);
                    } else if self.trigger.get() == Trigger::Alone(vk) {
                        self.turning.set(false);
                    }
                }
                self.current()
            } {
                Trigger::Alone(k) if vk == k => {
                    if !down {
                        self.up();
                    } else if !self.held.get() {
                        // The right Alt of some keyboards comes with a left Ctrl of its own.
                        let beside = keys::beside(k) & if k == VK_RMENU { !MOD_CONTROL } else { !0 };
                        self.down(beside != 0 || win::down(VK_LBUTTON) || win::down(VK_RBUTTON));
                    }
                }
                // Alt with another key is for another program; beside a button of the mouse, a key means nothing.
                Trigger::Alone(k) if down && self.held.get() && !keys::button(k) => {
                    if win::down(k) {
                        self.spoil();
                    } else {
                        self.held.set(false);
                        keys::listen(self.core, true, false);
                    }
                }
                Trigger::With(_, k) if vk == k && !down => self.up(),
                _ => {}
            },
        }
    }

    fn down(&self, spoilt: bool) {
        if self.free.get() {
            // One touch ends it; the touch itself is for nothing else.
            self.held.set(true);
            self.spoilt.set(true);
            if matches!(self.current(), Trigger::Alone(VK_LMENU | VK_RMENU)) {
                win::quiet_alt();
            }
            self.free_over();
            return;
        }
        self.held.set(true);
        self.spoilt.set(spoilt);
        if matches!(self.current(), Trigger::Alone(_)) {
            keys::listen(self.core, true, true);
        }
        if !spoilt && self.mic.borrow().is_none() {
            self.sure.set(false);
            self.shown.set(false);
            self.since.set(Instant::now());
            self.target.set(win::front());
            self.timer(HOLD, 30);
        }
    }

    fn up(&self) {
        if !self.held.replace(false) {
            return;
        }
        if !Card::floating() {
            keys::listen(self.core, true, false);
        }
        if self.sure.get() {
            self.let_go();
            return;
        }
        let spoilt = self.spoilt.get();
        self.leave();
        // Twice, quickly, and nothing else between: it hears with the hands free.
        let twice = self.tapped.take().is_some_and(|t| t.elapsed() < Duration::from_millis(600));
        if !spoilt && !self.turning.get() && !self.ending.get() && self.since.get().elapsed() < Duration::from_millis(340) {
            if twice {
                self.begin_free(false);
            } else {
                self.tapped.set(Some(Instant::now()));
            }
        }
    }

    /// Hears until the key is touched again, or until nobody has spoken for a while; each sentence is written as it ends.
    fn begin_free(&self, note: bool) {
        let to = (note && self.translates()).then(kept::target);
        self.noting.set(note);
        self.target.set(win::front());
        let _ = self.engine.send(Ask::Wake(kept::lang(), to));
        // Somebody thinking over a note is quiet for longer.
        let _ = self.engine.send(Ask::Free { lang: kept::lang(), to, patience: if note { 60 } else { 8 } });
        let to = self.engine.clone();
        *self.mic.borrow_mut() = Some(Mic::open(self.test.clone(), Some(Box::new(move |p| drop(to.send(Ask::More(p)))))));
        self.free.set(true);
        self.since.set(Instant::now());
        self.timer(HOLD, 30);
        self.timer(WATCH, 200);
    }

    /// The window is on the translation, and its files are here.
    pub fn translates(&self) -> bool {
        self.mode.get() && turn::here(kept::lang(), kept::target())
    }

    /// Records into the window, after what is there already.
    pub fn record(&self) {
        if self.free.get() || self.mic.borrow().is_some() || self.paper.borrow().busy {
            return;
        }
        {
            let mut p = self.paper.borrow_mut();
            (p.busy, p.voice, p.turning) = (true, true, None);
            p.lines.clear();
            p.began = Instant::now();
            p.note = t("يجري تشغيل الميكروفون…", "Starting the microphone…").into();
            *self.heard_now.borrow_mut() = String::new();
        }
        self.begin_free(true);
        self.timer(NOTE, 500);
        self.face.refresh();
    }

    pub fn recording(&self) -> bool {
        self.noting.get()
    }

    /// Enough was said into the window.
    pub fn enough(&self) {
        let was = self.free.get();
        self.free_over();
        if was && self.noting.get() {
            self.paper.borrow_mut().note = t("يجري إكمال النص…", "Finishing…").into();
            self.face.refresh();
        }
    }

    fn note_over(&self) {
        self.stop(NOTE);
        if !self.noting.replace(false) {
            return;
        }
        let words = self.heard_now.take();
        {
            let mut p = self.paper.borrow_mut();
            (p.busy, p.voice) = (false, false);
            p.note = if !words.is_empty() { "" } else if self.mute.get() { t("الميكروفون لا يلتقط صوتًا. اختر ميكروفونًا آخر من الإعدادات.", "The microphone picks up no sound. Choose another in Settings.") } else { t("لم يُسمع أي كلام. تحدّث بالقرب من الميكروفون.", "No speech was heard. Move closer to the microphone.") }.into();
        }
        if !words.is_empty() {
            self.remember(words);
        }
        self.face.refresh();
    }

    fn remember(&self, s: String) {
        let time = unsafe {
            let mut n = std::mem::zeroed();
            GetLocalTime(&mut n);
            format!("{}:{:02}", n.wHour, n.wMinute)
        };
        let mut said = self.said.borrow_mut();
        said.push_front((s, time));
        said.truncate(5);
    }

    /// Nothing on the page.
    pub fn wipe(&self) {
        let mut p = self.paper.borrow_mut();
        if !p.busy {
            p.text.clear();
            p.other.clear();
            p.lines.clear();
            p.note.clear();
            p.turning = None;
            p.id = turn::LAST.fetch_add(1, Relaxed) + 1;
        }
    }

    /// The page in the other language, when that is what the window is on. An older asking is given up.
    pub fn turn(&self) {
        let ready = self.translates();
        let mut p = self.paper.borrow_mut();
        if p.busy {
            return;
        }
        p.id = turn::LAST.fetch_add(1, Relaxed) + 1;
        if !ready || !p.text.chars().any(char::is_alphanumeric) {
            p.other.clear();
            p.turning = None;
            return;
        }
        p.turning = Some(0.0);
        let _ = self.engine.send(Ask::Turn { id: p.id, text: p.text.replace(MARK, ""), from: kept::lang(), to: kept::target() });
    }

    /// Somebody typed: a moment after the last letter it is translated.
    pub fn typed(&self) {
        if self.mode.get() {
            self.timer(TYPED, 600);
        }
    }

    /// The other of the two uses.
    pub fn switch(&self, to: bool) {
        self.mode.set(to);
        kept::set_turning(to);
        self.turn();
    }

    /// The two languages change places, and so do the texts. When the first was not chosen, it is what was said last.
    pub fn swap(&self) {
        let (from, to) = (kept::lang(), kept::target());
        let mut p = self.paper.borrow_mut();
        if p.busy {
            return;
        }
        let was = from.unwrap_or_else(|| if p.text.trim().is_empty() { if to == ARABIC { tongues::ENGLISH } else { ARABIC } } else { turn::guess(&p.text) });
        // Said in the language it was wanted in: the other of the two that are spoken here takes its place, and the text stays.
        let same = was == to || !turn::all().any(|l| l == was);
        let was = if !same { was } else if to == ARABIC { tongues::ENGLISH } else { ARABIC };
        kept::set_target(was);
        // What cannot be heard on this computer is left to be told by itself.
        if from.is_some() {
            kept::set_lang(tongues::ready().contains(&to).then_some(to));
        }
        if !p.other.is_empty() && !same {
            p.text = std::mem::take(&mut p.other);
        }
        drop(p);
        self.anew();
        self.turn();
    }

    fn turned(&self, id: u32, r: Option<(f32, String)>) {
        let mut p = self.paper.borrow_mut();
        if p.id != id {
            return;
        }
        match r {
            Some((d, s)) => {
                p.other = s;
                p.turning = (d < 1.0).then_some(d);
            }
            None => {
                p.turning = None;
                p.note = t("تعذّرت الترجمة. أعد المحاولة.", "Could not translate. Try again.").into();
            }
        }
        drop(p);
        self.face.refresh();
    }

    /// The microphone closes; what was said last is still on its way.
    fn free_over(&self) {
        if !self.free.replace(false) {
            return;
        }
        self.stop(HOLD);
        if let Some(m) = self.mic.take() {
            self.mute.set(m.stop().1);
        }
        Card::close_floating();
        self.stop(WATCH);
        if self.shown.replace(false) {
            self.ball.set(State::Think);
        }
        let _ = self.engine.send(Ask::Enough);
    }

    /// The key that is held now: the one that writes what was said, or the one that writes it in English.
    fn current(&self) -> Trigger {
        if self.turning.get() { self.english.get() } else { self.trigger.get() }
    }

    /// The key was for something else (Alt + Tab, a menu, a click): nothing is heard.
    fn spoil(&self) {
        self.tapped.set(None);
        if self.free.get() {
            return;
        }
        self.spoilt.set(true);
        if !self.ending.get() {
            self.leave();
        }
    }

    fn leave(&self) {
        self.stop(HOLD);
        self.stop(WATCH);
        self.sure.set(false);
        self.shield.take();
        if let Some(m) = self.mic.take() {
            m.leave();
        }
        Card::close_floating();
        self.pair.hide();
        if self.shown.replace(false) {
            self.ball.set(State::Away);
        }
    }

    /// The key is down. The microphone opens after a moment (not at once: Alt + Tab would wake it each time), so that it hears
    /// before the first word; after a third of a second it is a wish to speak; and the orb shows only when sound is truly
    /// coming in.
    fn hold(&self) {
        if self.free.get() {
            return self.comes_in();
        }
        if !self.held.get() || self.spoilt.get() || !keys::down(self.current().vk()) {
            if !self.sure.get() {
                self.leave();
            }
            return;
        }
        let ms = self.since.get().elapsed().as_millis();
        if ms < 140 {
            return;
        }
        if self.mic.borrow().is_none() {
            if self.turning.get() && !turn::here(kept::lang(), kept::target()) {
                self.spoil();
                self.notice.say(t("ملفات الترجمة غير متوفرة. نزّلها من صفحة «ترجمة».", "Translation files are missing. Get them on the Translate page."), 3600);
                return;
            }
            let _ = self.engine.send(Ask::Wake(kept::lang(), self.turning.get().then(kept::target)));
            *self.mic.borrow_mut() = Some(Mic::open(self.test.clone(), None));
        }
        if ms < 340 {
            return;
        }
        if !self.sure.replace(true) {
            if let Some(k) = Some(self.current().vk()).filter(|&k| matches!(self.current(), Trigger::Alone(_)) && !keys::button(k)) {
                *self.shield.borrow_mut() = Some(Shield::new(k));
            }
            if win::down(VK_MENU) {
                win::quiet_alt();
            }
            self.timer(WATCH, 200);
        }
        self.comes_in();
    }

    /// The orb, once sound is truly coming in; or a word about why it is not.
    fn comes_in(&self) {
        let (live, failed) = self.mic.borrow().as_ref().map_or((false, true), |m| (m.live(), m.failed()));
        if failed {
            if self.free.replace(false) {
                let _ = self.engine.send(Ask::Enough);
            }
            self.leave();
            self.no_mic();
        } else if live {
            self.stop(HOLD);
            self.shown.set(true);
            self.notice.hide();
            self.ball.set(State::Hear);
            self.show_pair();
        }
    }

    /// Why nothing can be heard, and a touch on it goes where that is mended.
    fn no_mic(&self) {
        if mic::blocked() {
            self.notice.say_then(t("ويندوز يمنع الوصول إلى الميكروفون. اضغط هنا للسماح به.", "Windows is blocking the microphone. Click here to allow it."), 6000, Does::Allow);
        } else {
            self.notice.say_then(t("لا يوجد ميكروفون متاح. اضغط هنا لاختيار ميكروفون.", "No microphone found. Click here to choose one."), 5000, Does::Mics);
        }
    }

    pub fn notice_touched(&self, d: Does) {
        match d {
            Does::Allow => win::visit("ms-settings:privacy-microphone"),
            Does::Mics => {
                self.face.open();
                self.face.mics();
            }
            Does::Nothing => {}
        }
    }

    // ---- The languages, from the orb ----

    /// The capsule over the orb: only while what is said is wanted in another language, and not over the program's own window.
    fn show_pair(&self) {
        if self.turning.get() && !self.free.get() && self.ball.hears() {
            let from = kept::lang().map_or(t("تلقائي", "Automatic"), Lang::name);
            self.pair.show(from, kept::target().name(), self.ball.top());
        } else {
            self.pair.hide();
        }
    }

    pub fn orb_touched(&self) {
        if !self.ball.hears() {
            return;
        }
        if self.noting.get() {
            // In the window the orb ends what it began.
            self.enough();
        } else if Card::floating() {
            Card::close_floating();
        } else {
            self.ask(End::From);
        }
    }

    pub fn pair_touched(&self, x: i32) {
        let end = self.pair.end(x);
        if Card::floating() {
            Card::close_floating();
        } else if end == End::Swap {
            let (from, to) = (kept::lang(), kept::target());
            let was = from.unwrap_or(if to == ARABIC { tongues::ENGLISH } else { ARABIC });
            let back = from.is_some().then_some(to).filter(|l| tongues::ready().contains(l));
            if was != to && turn::all().any(|l| l == was) && turn::here(back, was) {
                kept::set_lang(back);
                kept::set_target(was);
                self.changed();
            }
        } else {
            self.ask(end);
        }
    }

    /// A list over the orb, while somebody speaks: what is chosen holds for what is being said now, too.
    fn ask(&self, end: End) {
        let (from, to, turns) = (kept::lang(), kept::target(), self.turning.get() && !self.free.get());
        let at = self.pair.top().unwrap_or_else(|| self.ball.top());
        let at = Spot::Float(at.0, at.1 - crate::paint::s(8.0));
        let more = (t("لغات أخرى…", "More languages…").to_string(), false);
        keys::listen(self.core, true, true);
        if end == End::To {
            let all: Vec<Lang> = turn::all().filter(|&l| turn::here(from, l)).collect();
            let mut names: Vec<_> = all.iter().map(|&l| (l.name().to_string(), l == to)).collect();
            names.push(more);
            Card::list(null_mut(), &names, at, crate::paint::s(220.0), move |i| match all.get(i) {
                Some(&l) => app().wants(l),
                None => app().elsewhere(true),
            });
        } else {
            // Beside a translation, only those it can be made from.
            let all: Vec<Lang> = tongues::ready().into_iter().filter(|&l| !turns || l == to || turn::here(Some(l), to)).collect();
            let mut names = vec![(t("اكتشاف اللغة تلقائيًا", "Detect automatically").to_string(), from.is_none())];
            names.extend(all.iter().map(|&l| (l.spoken().to_string(), from == Some(l))));
            names.push(more);
            Card::list(null_mut(), &names, at, crate::paint::s(240.0), move |i| match i.checked_sub(1).map(|i| all.get(i)) {
                None => app().hears(None),
                Some(Some(&l)) => app().hears(Some(l)),
                Some(None) => app().elsewhere(false),
            });
        }
    }

    /// The language somebody speaks; `None` is told from the voice. It is never also the one that is wanted.
    pub fn hears(&self, l: Option<Lang>) {
        let to = kept::target();
        kept::set_lang(l);
        if l == Some(to) {
            kept::set_target(if to == ARABIC { tongues::ENGLISH } else { ARABIC });
        }
        self.changed();
    }

    /// The language that is written; what is spoken is then told from the voice, if it was the same.
    pub fn wants(&self, l: Lang) {
        kept::set_target(l);
        if kept::lang() == Some(l) {
            kept::set_lang(None);
        }
        self.changed();
    }

    /// The languages were changed: what hears now is told, and everything that shows them.
    pub fn changed(&self) {
        if self.free.get() {
            let _ = self.engine.send(Ask::Heard(kept::lang(), Some(kept::target())));
        }
        self.show_pair();
        self.turn();
        self.face.refresh();
    }

    /// More languages are brought in the window; what was being said is given up.
    fn elsewhere(&self, turning: bool) {
        self.waits.take();
        if self.free.get() {
            self.free_over();
        } else {
            self.spoil();
        }
        self.face.open();
        if turning {
            self.switch(true);
            self.face.main();
        } else {
            self.face.tongue_page();
        }
    }

    /// A microphone is tried: it is heard for a while, and nothing of it is kept.
    pub fn try_mic(&self, on: bool) {
        if let Some((m, _)) = self.trying.take() {
            m.leave();
        }
        if on {
            *self.trying.borrow_mut() = Some((Mic::open(self.test.clone(), Some(Box::new(|_| {}))), Instant::now()));
        }
    }

    /// Let go: it hears a moment longer, for the end of the last word.
    fn let_go(&self) {
        if self.mic.borrow().is_none() || self.ending.replace(true) {
            return;
        }
        self.stop(HOLD);
        self.shield.take();
        self.wanted.set(self.turning.get());
        self.timer(TAIL, 320);
    }

    fn write(&self) {
        self.stop(TAIL);
        self.stop(WATCH);
        self.ending.set(false);
        self.sure.set(false);
        self.shown.set(false);
        let Some(m) = self.mic.take() else { return };
        let (pcm, mute) = m.stop();
        self.mute.set(mute);
        self.pair.hide();
        if pcm.len() < 7200 {
            Card::close_floating();
            self.ball.set(State::Away);
            return;
        }
        self.ball.set(State::Think);
        *self.waits.borrow_mut() = Some(pcm);
        self.since.set(Instant::now());
        self.chosen_now();
    }

    /// What was said goes to the engine, once no list of languages is open over it.
    fn chosen_now(&self) {
        if Card::floating() && self.since.get().elapsed() < Duration::from_secs(8) {
            self.timer(LIST, 60);
            return;
        }
        self.stop(LIST);
        Card::close_floating();
        keys::listen(self.core, true, false);
        if let Some(pcm) = self.waits.take() {
            let _ = self.engine.send(Ask::Clip(pcm, kept::lang(), self.wanted.get().then(kept::target)));
        }
    }

    // ---- The words ----

    fn heard(&self, r: Result<String, String>, more: bool) {
        match r {
            Err(_) => self.fail(t("تعذّرت كتابة الكلام. أعد المحاولة.", "Something went wrong. Try again."), 3200),
            Ok(s) if s.trim().is_empty() && self.mute.get() && !self.shown.get() => {
                self.ball.set(State::Away);
                if mic::blocked() {
                    self.no_mic();
                } else {
                    self.notice.say_then(t("الميكروفون لا يلتقط صوتًا. اضغط هنا لاختيار آخر.", "The microphone picks up no sound. Click here to choose another."), 5000, Does::Mics);
                }
            }
            Ok(s) if s.trim().is_empty() => self.fail(t("لم يُسمع أي كلام.", "No speech was heard."), 1800),
            Ok(s) => {
                let s = s.trim().to_string();
                // The next sentence comes after it, not against it.
                let laid = if more { format!("{s} ") } else { s.clone() };
                let ok = win::copy(self.core, &laid);
                self.remember(s);
                self.face.refresh();
                if ok {
                    self.tries.set(0);
                    self.paste();
                } else {
                    self.fail(t("تعذّر النسخ. النص محفوظ في نافذة Nox Dictation.", "Could not copy. The text is in the Nox Dictation window."), 3400);
                }
            }
        }
    }

    /// Ctrl + V, once no other key is down to change what it means.
    fn paste(&self) {
        self.stop(PASTE);
        if self.held.get() || keys::beside(0) != 0 {
            if self.tries.replace(self.tries.get() + 1) < 60 {
                self.timer(PASTE, 50);
            } else {
                self.fail(t("تم نسخ النص. الصقه بالضغط على Ctrl + V.", "Text copied. Press Ctrl + V to paste it."), 3000);
            }
            return;
        }
        // Another window is in front than the one that was spoken to, or a box for a password: the words wait to be pasted by hand.
        if self.target.get() != 0 && win::front() != self.target.get() || win::secret() {
            self.target.set(if self.free.get() { win::front() } else { 0 });
            self.ball_away();
            if win::secret() {
                self.notice.say(t("لا يُكتب النص في حقول كلمة المرور. تم نسخه فقط.", "Text is not typed into password fields. It was copied instead."), 3400);
                return;
            }
            self.notice.say(t("تغيّرت النافذة، فتم نسخ النص. الصقه بالضغط على Ctrl + V.", "The window changed, so the text was copied. Press Ctrl + V to paste it."), 3400);
            return;
        }
        win::paste();
        if !self.shown.get() {
            self.ball.set(State::Done);
        }
        if self.unsure.replace(false) {
            self.notice.say(t("راجع المواعيد في الترجمة قبل استخدامها.", "Check the times in this translation before you use it."), 3400);
        }
    }

    fn ball_away(&self) {
        if !self.shown.get() {
            self.ball.set(State::Away);
        }
    }

    /// Something to say in words. If somebody is already speaking again, the orb stays with them.
    fn fail(&self, words: &str, ms: u32) {
        if !self.shown.get() {
            self.ball.set(State::Away);
            self.notice.say(words, ms);
        }
    }

    // ---- Recordings ----

    pub fn add(&self, files: Vec<PathBuf>) {
        let mut p = self.paper.borrow_mut();
        p.queue.extend(files.into_iter().filter(|f| f.is_file()));
        if p.busy || p.queue.is_empty() {
            return;
        }
        p.text.clear();
        p.other.clear();
        p.before.clear();
        p.lines.clear();
        p.voice = false;
        drop(p);
        self.next();
        self.face.main();
    }

    fn next(&self) {
        let mut p = self.paper.borrow_mut();
        let Some(f) = p.queue.pop_front() else {
            p.busy = false;
            return;
        };
        p.name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !p.queue.is_empty() || !p.before.is_empty() {
            let gap = if p.before.is_empty() { "" } else { "\r\n\r\n" };
            p.before = format!("{}{gap}{}\r\n\r\n", p.before, p.name);
        }
        p.busy = true;
        p.done = 0.0;
        p.note = t("يجري فتح الملف…", "Opening file…").into();
        p.began = Instant::now();
        let _ = self.engine.send(Ask::File(f, kept::lang()));
    }

    /// A choice about what is heard was changed.
    pub fn anew(&self) {
        let _ = self.engine.send(Ask::Anew);
    }

    /// A pack of languages, or the translation.
    pub fn bring(&self, pack: usize) {
        if self.coming.get().is_some() {
            return;
        }
        self.coming.set(Some((pack, 0.0)));
        self.face.say("");
        let (to, from, target) = (self.post(), kept::lang(), kept::target());
        std::thread::spawn(move || {
            let tell = |d: f32| to.send(Event::Tongue(pack, Ok(d.min(0.99))));
            let r = if pack == TURN { turn::bring(from, target, tell) } else { tongues::bring(pack, tell) };
            to.send(Event::Tongue(pack, r.map(|_| 1.0)));
        });
    }

    /// Where the orb stands while somebody speaks into the window; `None`, at the foot of the screen.
    pub fn place_ball(&self, at: Option<(i32, i32)>) {
        self.ball.place(at);
    }

    pub fn stop_paper(&self) {
        self.paper.borrow_mut().queue.clear();
        let _ = self.engine.send(Ask::Stop);
    }

    fn part(&self, done: f32, text: String, lang: Lang) {
        let mut p = self.paper.borrow_mut();
        p.done = done;
        p.lang = lang;
        p.text = format!("{}{text}", p.before);
        p.note = if done > 0.01 {
            let left = p.began.elapsed().mul_f32((1.0 - done) / done);
            format!("{}% · {} {}", (done * 100.0) as u32, t("يتبقى نحو", "About"), long(left)) + t("", " left")
        } else {
            t("يجري الكتابة…", "Transcribing…").into()
        };
        drop(p);
        self.face.refresh();
    }

    fn filed(&self, r: Result<job::Written, String>, whole: bool) {
        let mut p = self.paper.borrow_mut();
        p.done = 1.0;
        p.note = match r {
            Err(_) => {
                p.text = p.before.clone();
                t("تعذّر فتح الملف. جرّب ملف صوت أو فيديو آخر.", "Could not open this file. Try another audio or video file.").into()
            }
            Ok((text, lines, lang, seconds, took)) => {
                // The times of two recordings one after the other would mean nothing.
                p.lines = if p.before.is_empty() { lines } else { Vec::new() };
                let empty = text.is_empty();
                p.lang = lang;
                p.before += &text;
                p.text = p.before.clone();
                if !whole {
                    t("تم الإيقاف. النص المكتوب حتى الآن محفوظ هنا.", "Stopped. The text so far is here.").into()
                } else if empty {
                    t("لا يوجد كلام مسموع في هذا الملف.", "No speech was found in this file.").into()
                } else {
                    format!("{} {} · {} {}", t("المدة", "Length"), long(Duration::from_secs_f64(seconds)), t("استغرقت الكتابة", "transcribed in"), long(took))
                }
            }
        };
        drop(p);
        self.next();
        self.turn();
        self.face.refresh();
    }

    // ---- A newer version ----

    pub fn update(&self, bring: bool) {
        if matches!(*self.news.borrow(), News::Looking | News::Bringing(_)) {
            return;
        }
        *self.news.borrow_mut() = News::Looking;
        self.face.refresh();
        let p = self.post();
        std::thread::spawn(move || update::look(bring, |t| p.send(Event::Update(t))));
    }

    fn told(&self, u: update::Told) {
        use update::{Told::*, Why};
        let n = match u {
            Newest => {
                update::looked();
                News::Note(t("هذا أحدث إصدار.", "You have the latest version."))
            }
            Found(v, size) => {
                update::looked();
                self.tray_note(NIM_MODIFY, |d| {
                    d.uFlags = NIF_INFO;
                    copy_w(&mut d.szInfoTitle, kept::NAME);
                    copy_w(&mut d.szInfo, t("يتوفر إصدار جديد. اضغط هنا لعرضه.", "A new version is available. Click to see it."));
                });
                News::Found(v, size)
            }
            Part(p) => News::Bringing(p),
            Ready(setup) => {
                // The new one closes this one, puts itself in its place and starts again.
                if std::process::Command::new(setup).arg("--update").spawn().is_ok() {
                    News::Bringing(1.0)
                } else {
                    News::Note(t("تعذّر بدء التحديث. أعد المحاولة.", "The update could not start. Try again."))
                }
            }
            Failed(Why::Net) => News::Note(t("تعذّر الاتصال بالإنترنت. تحقق من الاتصال ثم أعد المحاولة.", "No internet connection. Check it and try again.")),
            Failed(Why::Busy) => News::Note(t("الخادم مشغول حاليًا. أعد المحاولة بعد ساعة.", "The server is busy. Try again in an hour.")),
            Failed(Why::Damaged) => News::Note(t("لم يكتمل تنزيل التحديث. أعد المحاولة.", "The update did not download correctly. Try again.")),
        };
        *self.news.borrow_mut() = n;
        self.face.refresh();
    }

    // ---- Beside the clock ----

    fn tray_note(&self, what: u32, set: impl Fn(&mut NOTIFYICONDATAW)) {
        unsafe {
            let mut d: NOTIFYICONDATAW = std::mem::zeroed();
            d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            d.hWnd = self.core;
            d.uID = 1;
            set(&mut d);
            Shell_NotifyIconW(what, &d);
        }
    }

    fn put_tray(&self) {
        self.tray_note(NIM_ADD, |d| unsafe {
            d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            d.uCallbackMessage = TRAY;
            d.hIcon = LoadImageW(win::instance(), 1 as *const u16, IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), 0) as _;
            copy_w(&mut d.szTip, kept::NAME);
        });
        self.tray.set(true);
    }

    fn menu(&self) {
        let last = self.said.borrow().front().map(|s| s.0.clone());
        let ar = crate::words::arabic();
        unsafe {
            let m = CreatePopupMenu();
            let add = |id: usize, s: &str, off: bool| AppendMenuW(m, if off { MF_GRAYED } else { MF_STRING } | if ar { 0x2000 } else { 0 }, id, win::w(s).as_ptr());
            add(1, t("فتح Nox Dictation", "Open Nox Dictation"), false);
            add(2, t("نسخ آخر نص", "Copy last text"), last.is_none());
            add(5, t("تسجيل ملاحظة", "Record a note"), false);
            add(3, t("الإعدادات", "Settings"), false);
            AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
            add(4, t("إنهاء البرنامج", "Quit"), false);
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            SetForegroundWindow(self.core);
            let c = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | if ar { TPM_LAYOUTRTL } else { 0 }, p.x, p.y, 0, self.core, std::ptr::null());
            DestroyMenu(m);
            match c {
                1 => self.face.open(),
                2 => {
                    win::copy(self.core, &last.unwrap_or_default());
                }
                3 => {
                    self.face.open();
                    self.face.settings();
                }
                4 => self.quit(),
                5 => {
                    self.face.open();
                    self.record();
                }
                _ => {}
            }
        }
    }

    // ---- The setup file ----

    pub fn install(&self) {
        let Some(mut p) = self.pack.take() else { return };
        self.putting.set(Some(0.0));
        self.face.refresh();
        let (to, starts) = (self.post(), self.starts.get());
        std::thread::spawn(move || {
            let r = setup::install(&mut p, &setup::home(), true, starts, &|d| to.send(Event::Setup(Some(d), Err(String::new()))));
            to.send(Event::Setup(None, r.map_err(|e| e.to_string())));
        });
    }

    fn event(&self, e: Event) {
        match e {
            Event::Engine(job::Told::Clip(r)) => {
                self.unsure.set(r.as_ref().is_ok_and(|r| !r.1));
                self.heard(r.map(|r| r.0), false);
            }
            Event::Engine(job::Told::Said(s, other)) if self.noting.get() => {
                {
                    let mut p = self.paper.borrow_mut();
                    join(&mut p.text, &s);
                    if let Some(o) = other {
                        join(&mut p.other, &o);
                    }
                    join(&mut self.heard_now.borrow_mut(), &s);
                }
                self.face.refresh();
            }
            Event::Engine(job::Told::Said(s, _)) => self.heard(Ok(s), true),
            Event::Engine(job::Told::Turned(id, r)) => self.turned(id, r),
            Event::Engine(job::Told::Over) => {
                // By itself, after a silence; or after the last words.
                if self.free.replace(false) {
                    self.stop(HOLD);
                    if let Some(m) = self.mic.take() {
                        m.leave();
                    }
                    self.shown.set(false);
                }
                self.ball.rest();
                self.note_over();
            }
            Event::Tongue(p, r) => {
                self.coming.set(None);
                match r {
                    Ok(d) if d < 1.0 => self.coming.set(Some((p, d))),
                    Ok(_) => {
                        self.anew();
                        if p == TURN {
                            self.turn();
                        }
                    }
                    Err(update::Why::Damaged) => self.face.say(t("لم يكتمل التنزيل. أعد المحاولة.", "The download did not finish. Try again.")),
                    Err(_) => self.face.say(t("تعذّر الاتصال بالإنترنت. تحقق من الاتصال ثم أعد المحاولة.", "No internet connection. Check it and try again.")),
                }
                self.face.refresh();
            }
            Event::Engine(job::Told::Part(d, s, l)) => self.part(d, s, l),
            Event::Engine(job::Told::File(r, whole)) => self.filed(r, whole),
            Event::Update(u) => self.told(u),
            Event::Setup(Some(d), _) => {
                self.putting.set(Some(d));
                self.face.refresh();
            }
            Event::Setup(None, Ok(exe)) => {
                let _ = std::process::Command::new(exe).spawn();
                self.quit();
            }
            Event::Setup(None, Err(_)) => {
                self.putting.set(None);
                *self.pack.borrow_mut() = setup::pack();
                self.face.say(t("تعذّر التثبيت. تأكد من توفر مساحة كافية ثم أعد المحاولة.", "Could not install. Check your free space and try again."));
                self.face.refresh();
            }
        }
    }
}

/// How long, in words a person would use.
fn long(d: Duration) -> String {
    let n = d.as_secs().max(1);
    match n {
        0..60 => format!("{n} {}", t("ثانية", "s")),
        60..3600 => format!("{}:{:02} {}", n / 60, n % 60, t("دقيقة", "min")),
        _ => format!("{}:{:02} {}", n / 3600, n / 60 % 60, t("ساعة", "h")),
    }
}

/// What was said goes after what is there.
fn join(to: &mut String, s: &str) {
    if !to.is_empty() && !to.ends_with(char::is_whitespace) {
        // Another script begins on a line of its own: in one line their full stops stand on the wrong side.
        to.push_str(if rtl(s) != rtl(&to.chars().rev().find(|c| c.is_alphabetic()).unwrap_or('a').to_string()) { "\r\n" } else { " " });
    }
    to.push_str(s);
    // English among Arabic: this mark, which nobody sees, keeps its full stop at its end.
    if rtl(to) && !rtl(s) {
        to.push(MARK);
    }
}

fn copy_w(to: &mut [u16], s: &str) {
    for (o, c) in to.iter_mut().zip(win::w(s)) {
        *o = c;
    }
}

unsafe extern "system" fn core_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(a) = APP.get() else { return unsafe { DefWindowProcW(h, m, w, l) } };
    match m {
        EVENT => a.event(*unsafe { Box::from_raw(l as *mut Event) }),
        QUIT => a.quit(),
        SHOW => a.face.open(),
        WM_INPUT => {
            if let Some(r) = keys::raw(l) {
                a.raw(r);
            }
            return unsafe { DefWindowProcW(h, m, w, l) };
        }
        keys::BUTTON => a.raw(Raw::Key(w as u16, l != 0)),
        WM_HOTKEY if !a.held.get() => {
            if !a.ending.get() {
                a.turning.set(w == 2);
            }
            a.down(false);
        }
        WM_TIMER => match w {
            HOLD => a.hold(),
            TAIL => a.write(),
            PASTE => a.paste(),
            TYPED => {
                a.stop(TYPED);
                a.turn();
                a.face.refresh();
            }
            NOTE => {
                if a.noting.get() && a.free.get() && a.shown.get() {
                    {
                        let mut p = a.paper.borrow_mut();
                        let n = p.began.elapsed().as_secs();
                        p.note = format!("{} · {}:{:02}", t("يجري الاستماع", "Listening"), n / 60, n % 60);
                    }
                    a.face.refresh();
                }
            }
            LIST => a.chosen_now(),
            WATCH if a.free.get() => {
                // The one microphone that was chosen was pulled out.
                if a.mic.borrow().as_ref().is_some_and(|m| m.failed()) && a.shown.get() {
                    a.enough();
                    a.no_mic();
                }
            }
            WATCH => {
                if a.sure.get() && !a.ending.get() && (!keys::down(a.current().vk()) || a.since.get().elapsed() > Duration::from_secs(300)) {
                    a.held.set(false);
                    a.let_go();
                }
            }
            WEEK => {
                std::thread::spawn(update::tidy);
                a.timer(WEEK, 6 * 3_600_000);
                if kept::looks() && update::a_week_has_passed() {
                    a.update(false);
                }
            }
            _ => {}
        },
        TRAY => match l as u32 {
            WM_LBUTTONUP => a.face.open(),
            WM_RBUTTONUP => a.menu(),
            NIN_BALLOONUSERCLICK => {
                a.face.open();
                a.face.settings();
            }
            _ => {}
        },
        WM_COPYDATA => {
            let c = unsafe { &*(l as *const COPYDATASTRUCT) };
            if c.dwData == 1 && !c.lpData.is_null() {
                let s = win::from_w(unsafe { std::slice::from_raw_parts(c.lpData as *const u16, c.cbData as usize / 2) });
                unsafe { PostMessageW(h, SHOW, 0, 0) };
                a.add(s.lines().map(PathBuf::from).collect());
            }
            return 1;
        }
        WM_ENDSESSION if w != 0 => a.tray_note(NIM_DELETE, |_| {}),
        _ if m == a.arrived.get() && a.tray.get() => a.put_tray(),
        _ => return unsafe { DefWindowProcW(h, m, w, l) },
    }
    0
}
