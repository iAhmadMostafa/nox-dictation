//! What floats over the taskbar: the orb alone while somebody speaks, and a few words only when something went wrong.
//! Neither takes the focus. The orb can be touched while it hears, and beside a translation a capsule over it says from which
//! language to which.

use crate::{orb::{Moment, Orb, State}, paint::*, win, words::arabic};
use std::cell::{Cell, RefCell};
use std::ptr::null_mut;
use std::time::Instant;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

const EX: u32 = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;

/// The mouse is over this window, and it is there.
fn over(h: HWND) -> bool {
    unsafe {
        let (mut p, mut r) = (POINT { x: 0, y: 0 }, std::mem::zeroed::<RECT>());
        GetCursorPos(&mut p);
        !h.is_null() && IsWindowVisible(h) != 0 && GetWindowRect(h, &mut r) != 0 && PtInRect(&r, p) != 0
    }
}

/// Of what floats and is touched: it never takes the focus from the program that is written in, and the mouse is a hand.
fn floats(m: u32) -> Option<LRESULT> {
    match m {
        WM_MOUSEACTIVATE => Some(MA_NOACTIVATE as LRESULT),
        WM_SETCURSOR => {
            unsafe { SetCursor(LoadCursorW(null_mut(), IDC_HAND)) };
            Some(1)
        }
        _ => None,
    }
}

/// The part of the screen in use that the taskbar leaves free.
fn screen() -> RECT {
    unsafe {
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
        GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut i);
        i.rcWork
    }
}

fn show(h: HWND, c: &Canvas, at: POINT, alpha: f32) {
    let (size, from) = (SIZE { cx: c.w, cy: c.h }, POINT { x: 0, y: 0 });
    let b = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: (alpha * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8 };
    unsafe { UpdateLayeredWindow(h, null_mut(), &at, &size, c.dc, &from, 0, &b, ULW_ALPHA) };
}

struct Drawn {
    canvas: Canvas,
    orb: Orb,
    moment: Moment,
    at: POINT,
    clock: Instant,
    slow: f32,
    every: u32,
}

pub struct Ball {
    h: HWND,
    level: fn() -> f32,
    d: RefCell<Option<Drawn>>,
    /// Its middle, when it stands in the window.
    place: Cell<Option<(i32, i32)>>,
}

thread_local!(static BALL: Cell<*const Ball> = const { Cell::new(std::ptr::null()) });

impl Ball {
    pub fn new(level: fn() -> f32) -> &'static Ball {
        let h = win::window("NoxDictation.Orb", Some(ball_proc), "", WS_POPUP, EX, (0, 0, 0, 0), null_mut());
        let b = Box::leak(Box::new(Ball { h, level, d: RefCell::new(None), place: Cell::new(None) }));
        BALL.set(b);
        b
    }

    pub fn place(&self, at: Option<(i32, i32)>) {
        self.place.set(at);
    }

    pub fn over(&self) -> bool {
        over(self.h)
    }

    pub fn hears(&self) -> bool {
        self.d.borrow().as_ref().is_some_and(|d| d.moment.state == State::Hear)
    }

    /// The middle of its upper edge, where a list or the capsule stands over it.
    pub fn top(&self) -> (i32, i32) {
        let n = crate::paint::s(132.0) & !1;
        let (x, y) = self.d.borrow().as_ref().map_or_else(
            || {
                let r = screen();
                ((r.left + r.right) / 2, r.bottom - n / 2 + crate::paint::s(8.0))
            },
            |d| self.place.get().unwrap_or((d.at.x + n / 2, d.at.y + n / 2)),
        );
        (x, y - crate::paint::s(54.0))
    }

    /// Away, unless it is already on its way after the last words.
    pub fn rest(&self) {
        let done = self.d.borrow().as_ref().is_some_and(|d| d.moment.state == State::Done);
        if !done {
            self.set(State::Away);
        }
    }

    pub fn set(&self, s: State) {
        let begins = {
            let mut d = self.d.borrow_mut();
            if d.is_none() {
                if !matches!(s, State::Hear | State::Think) {
                    return;
                }
                let n = crate::paint::s(132.0) & !1;
                *d = Some(Drawn { canvas: Canvas::new(n, n), orb: Orb::new(n as usize), moment: Moment::default(), at: POINT { x: 0, y: 0 }, clock: Instant::now(), slow: 0.0, every: 15 });
            }
            let d = d.as_mut().unwrap();
            let off = d.moment.state == State::Off;
            d.moment.set(s);
            let begins = off && d.moment.state != State::Off;
            if begins {
                let r = screen();
                d.at = POINT { x: (r.left + r.right - d.canvas.w) / 2, y: r.bottom - d.canvas.h + crate::paint::s(8.0) };
                d.clock = Instant::now();
                d.every = 15;
            }
            begins
        };
        if begins {
            self.draw();
            unsafe {
                ShowWindow(self.h, SW_SHOWNOACTIVATE);
                SetTimer(self.h, 1, 15, None);
            }
        }
    }

    fn draw(&self) {
        let mut guard = self.d.borrow_mut();
        let Some(d) = guard.as_mut() else { return };
        let dt = d.clock.elapsed().as_secs_f32().max(0.001);
        d.clock = Instant::now();
        let Some(pose) = d.moment.step(dt, (self.level)()) else {
            // What it was drawn with goes too: nothing of it stays while nobody speaks.
            *guard = None;
            drop(guard);
            unsafe {
                KillTimer(self.h, 1);
                ShowWindow(self.h, SW_HIDE);
            }
            return;
        };
        let n = d.orb.size;
        d.orb.draw(d.canvas.px(), n, pose);
        let at = self.place.get().map_or(d.at, |(x, y)| POINT { x: x - d.canvas.w / 2, y: y - d.canvas.h / 2 });
        show(self.h, &d.canvas, at, d.moment.alpha);
        // On a computer that takes long over a picture, half as many are drawn.
        d.slow += (d.clock.elapsed().as_secs_f32() * 1000.0 - d.slow) * 0.1;
        let want = if d.slow > 6.0 { 33 } else if d.slow < 2.0 { 15 } else { d.every };
        if want != d.every {
            d.every = want;
            unsafe { SetTimer(self.h, 1, want, None) };
        }
    }
}

unsafe extern "system" fn ball_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_TIMER {
        if let Some(b) = unsafe { BALL.get().as_ref() } {
            b.draw();
        }
        return 0;
    }
    if m == WM_LBUTTONUP {
        crate::app::app().orb_touched();
        return 0;
    }
    floats(m).unwrap_or_else(|| unsafe { DefWindowProcW(h, m, w, l) })
}

/// «Arabic, an arrow, English», over the orb while what is said is wanted in another language. Each of the three is touched.
pub struct Pair {
    h: HWND,
    /// How wide the first and the last are, as they stand from the side where reading begins.
    parts: Cell<(i32, i32)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End {
    From,
    Swap,
    To,
}

impl Pair {
    pub fn new() -> Pair {
        Pair { h: win::window("NoxDictation.Pair", Some(pair_proc), "", WS_POPUP, EX, (0, 0, 0, 0), null_mut()), parts: Cell::new((0, 0)) }
    }

    pub fn show(&self, from: &str, to: &str, at: (i32, i32)) {
        let (l, k, ar) = (look(), scale(), arabic());
        let (h, mid, pad) = (s(36.0), s(36.0), s(18.0));
        let (a, b) = (wide(from, ACTION) + pad + s(6.0), wide(to, ACTION) + pad + s(6.0));
        self.parts.set((a, b));
        let w = a + mid + b;
        let side = |x: i32, n: i32| bx(if ar { w - x - n } else { x }, 0, n, h);
        let mut c = Canvas::new(w, h);
        c.fill(l.card);
        c.text(from, ACTION, side(s(6.0), a - s(6.0)), l.ink, Side::Middle, false);
        c.text(to, ACTION, side(a + mid, b - s(6.0)), l.ink, Side::Middle, false);
        // The arrow goes the way reading does.
        let (d, x, y) = (if ar { -1.0 } else { 1.0 }, side(a, mid).x as f32 + mid as f32 / 2.0, h as f32 / 2.0);
        c.line((x - 7.0 * k * d, y), (x + 7.0 * k * d, y), 1.8 * k, l.blue);
        c.line((x + 7.0 * k * d, y), (x + 2.5 * k * d, y - 4.5 * k), 1.8 * k, l.blue);
        c.line((x + 7.0 * k * d, y), (x + 2.5 * k * d, y + 4.5 * k), 1.8 * k, l.blue);
        c.ring(bx(0, 0, w, h), h as f32 / 2.0, k.max(1.0), l.line);
        c.cut(bx(0, 0, w, h), h as f32 / 2.0);
        show(self.h, &c, POINT { x: at.0 - w / 2, y: at.1 - h }, 1.0);
        unsafe {
            SetWindowTextW(self.h, win::w(&format!("{from} ← {to}")).as_ptr());
            ShowWindow(self.h, SW_SHOWNOACTIVATE);
        }
    }

    pub fn hide(&self) {
        unsafe { ShowWindow(self.h, SW_HIDE) };
    }

    pub fn over(&self) -> bool {
        over(self.h)
    }

    /// Its upper edge, for a list over it.
    pub fn top(&self) -> Option<(i32, i32)> {
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            (IsWindowVisible(self.h) != 0 && GetWindowRect(self.h, &mut r) != 0).then(|| ((r.left + r.right) / 2, r.top))
        }
    }

    pub fn end(&self, x: i32) -> End {
        let (a, b) = self.parts.get();
        let x = if arabic() { a + s(36.0) + b - x } else { x };
        if x < a { End::From } else if x < a + s(36.0) { End::Swap } else { End::To }
    }
}

unsafe extern "system" fn pair_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_LBUTTONUP {
        crate::app::app().pair_touched(l as i16 as i32);
        return 0;
    }
    floats(m).unwrap_or_else(|| unsafe { DefWindowProcW(h, m, w, l) })
}

/// A capsule with a few words.
pub struct Notice(HWND);

/// What a touch on the notice does.
#[derive(Clone, Copy, PartialEq)]
pub enum Does {
    Nothing,
    /// Windows' own page where microphones are allowed.
    Allow,
    /// The program's page of microphones.
    Mics,
}

thread_local!(static DOES: Cell<Does> = const { Cell::new(Does::Nothing) });

impl Notice {
    pub fn new() -> Notice {
        Notice(win::window("NoxDictation.Notice", Some(notice_proc), "", WS_POPUP, EX, (0, 0, 0, 0), null_mut()))
    }

    pub fn say(&self, words: &str, ms: u32) {
        self.say_then(words, ms, Does::Nothing);
    }

    pub fn say_then(&self, words: &str, ms: u32, does: Does) {
        DOES.set(does);
        // With nothing to do on it, the mouse goes through.
        unsafe { SetWindowLongW(self.0, GWL_EXSTYLE, (EX | if does == Does::Nothing { WS_EX_TRANSPARENT } else { 0 }) as i32) };
        let (l, r) = (look(), screen());
        let (pad, h, dot) = (s(22.0), s(46.0), s(8.0));
        let w = (wide(words, ACTION) + pad * 2 + dot + s(12.0)).min(r.right - r.left - s(40.0));
        let mut c = Canvas::new(w, h);
        c.fill(l.card);
        c.ring(bx(0, 0, w, h), h as f32 / 2.0, scale().max(1.0), l.line);
        let ar = arabic();
        c.round(bx(if ar { w - pad - dot } else { pad }, (h - dot) / 2, dot, dot), dot as f32, l.blue);
        c.text(words, ACTION, bx(if ar { pad } else { pad + dot + s(12.0) }, 0, w - pad * 2 - dot - s(12.0), h), l.ink, Side::Start, false);
        c.cut(bx(0, 0, w, h), h as f32 / 2.0);
        show(self.0, &c, POINT { x: (r.left + r.right - w) / 2, y: r.bottom - h - s(22.0) }, 1.0);
        unsafe {
            ShowWindow(self.0, SW_SHOWNOACTIVATE);
            SetTimer(self.0, 1, ms, None);
        }
    }

    pub fn hide(&self) {
        unsafe { ShowWindow(self.0, SW_HIDE) };
    }
}

unsafe extern "system" fn notice_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_TIMER {
            KillTimer(h, 1);
            ShowWindow(h, SW_HIDE);
            return 0;
        }
        if m == WM_LBUTTONUP {
            ShowWindow(h, SW_HIDE);
            crate::app::app().notice_touched(DOES.get());
            return 0;
        }
        floats(m).unwrap_or_else(|| DefWindowProcW(h, m, w, l))
    }
}

/// A few lines on a card that floats over the window: the keys, or the last texts. A touch anywhere else, or Escape, closes it.
pub struct Card {
    h: Cell<usize>,
    lines: RefCell<Vec<CardLine>>,
    hot: Cell<Option<usize>>,
    title: RefCell<String>,
    foot: RefCell<String>,
    at: Cell<(i32, i32)>,
    wide: Cell<i32>,
    /// The first line that is seen, when there are more than fit.
    top: Cell<usize>,
    /// A list to choose from: what a choice does.
    pick: RefCell<Option<Pick>>,
    /// It stands over another program, and takes no focus from it.
    float: Cell<bool>,
}

/// Where a card stands.
#[derive(Clone, Copy)]
pub enum Spot {
    /// In the middle of its window.
    Middle,
    /// Under this corner, on the side where reading ends; or over it.
    Under(i32, i32),
    Over(i32, i32),
    /// Over this point, its middle over it, and over every window.
    Float(i32, i32),
}

type Pick = Box<dyn FnOnce(usize)>;

#[derive(Clone)]
pub struct CardLine {
    /// A key as it looks on the keyboard, before the words; or empty.
    pub key: String,
    pub words: String,
    /// What stands at the end, small.
    pub end: String,
    /// It can be touched: its words are copied.
    pub touch: bool,
}

thread_local!(static CARD: Card = const { Card { h: Cell::new(0), lines: RefCell::new(Vec::new()), hot: Cell::new(None), title: RefCell::new(String::new()), foot: RefCell::new(String::new()), at: Cell::new((0, 0)), wide: Cell::new(0), top: Cell::new(0), pick: RefCell::new(None), float: Cell::new(false) } });

const PAD: f32 = 22.0;
const HEAD: f32 = 56.0;
/// As many lines as are seen of a long list.
const SEEN: usize = 9;

impl Card {
    /// Over `owner`; `at`: its top corner on the side where reading ends, or `None` for the middle.
    pub fn open(owner: HWND, title: &str, foot: &str, lines: Vec<CardLine>, at: Option<(i32, i32)>) {
        Card::lay(owner, title, foot, lines, at.map_or(Spot::Middle, |p| Spot::Under(p.0, p.1)), s(436.0), 0, None);
    }

    /// A list to choose one from, `on` being the one that is chosen now. `at`: its top corner where reading ends.
    pub fn list(owner: HWND, names: &[(String, bool)], at: Spot, wide: i32, pick: impl FnOnce(usize) + 'static) {
        let lines: Vec<CardLine> = names.iter().map(|n| CardLine { key: String::new(), words: n.0.clone(), end: if n.1 { "✓" } else { "" }.into(), touch: true }).collect();
        let on = names.iter().position(|n| n.1).unwrap_or(0);
        Card::lay(owner, "", "", lines, at, wide, on, Some(Box::new(pick)));
    }

    /// A list is open over another program.
    pub fn floating() -> bool {
        CARD.with(|c| c.h.get() != 0 && c.float.get())
    }

    pub fn over() -> bool {
        Card::floating() && over(CARD.with(|c| c.h.get()) as HWND)
    }

    pub fn close_floating() {
        if Card::floating() {
            Card::close();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lay(owner: HWND, title: &str, foot: &str, lines: Vec<CardLine>, at: Spot, wide: i32, on: usize, pick: Option<Pick>) {
        Card::close();
        CARD.with(|c| {
            let float = matches!(at, Spot::Float(..));
            c.float.set(float);
            c.wide.set(wide);
            c.top.set(on.saturating_sub(SEEN / 2).min(lines.len().saturating_sub(SEEN)));
            *c.pick.borrow_mut() = pick;
            *c.title.borrow_mut() = title.into();
            *c.foot.borrow_mut() = foot.into();
            *c.lines.borrow_mut() = lines;
            c.hot.set(None);
            let all: String = std::iter::once(format!("{title}. ")).chain(c.lines.borrow().iter().map(|l| format!("{} {}. ", l.key, l.words))).chain([foot.to_string()]).collect();
            let h = win::window("NoxDictation.Card", Some(card_proc), &all, WS_POPUP, if float { EX } else { WS_EX_LAYERED | WS_EX_TOOLWINDOW }, (0, 0, 0, 0), owner);
            c.h.set(h as usize);
            let (w, hh) = c.size();
            let r = unsafe {
                let mut r: RECT = std::mem::zeroed();
                GetWindowRect(owner, &mut r);
                r
            };
            let corner = |x: i32| if arabic() { x } else { x - w };
            let place = match at {
                Spot::Under(x, y) => (corner(x), y),
                Spot::Over(x, y) => (corner(x), y - hh),
                Spot::Float(x, y) => (x - w / 2, y - hh),
                Spot::Middle => ((r.left + r.right - w) / 2, (r.top + r.bottom - hh) / 2),
            };
            c.at.set(place);
            c.draw();
            unsafe {
                if float {
                    ShowWindow(h, SW_SHOWNOACTIVATE);
                } else {
                    ShowWindow(h, SW_SHOW);
                    SetForegroundWindow(h);
                }
            }
        });
    }

    pub fn close() {
        let h = CARD.with(|c| c.h.replace(0));
        if h != 0 {
            unsafe { DestroyWindow(h as HWND) };
        }
    }

    fn row(&self) -> i32 {
        s(if self.pick.borrow().is_some() { 40.0 } else if self.lines.borrow().iter().any(|l| l.touch) { 46.0 } else { 52.0 })
    }

    fn head(&self) -> i32 {
        s(if self.title.borrow().is_empty() { 8.0 } else { HEAD })
    }

    fn seen(&self) -> usize {
        self.lines.borrow().len().min(SEEN)
    }

    fn size(&self) -> (i32, i32) {
        let end = if self.title.borrow().is_empty() { 8.0 } else { 12.0 };
        (self.wide.get(), self.head() + self.row() * self.seen() as i32 + if self.foot.borrow().is_empty() { s(end) } else { s(78.0) })
    }

    fn draw(&self) {
        let (l, ar, (w, h), row) = (look(), arabic(), self.size(), self.row());
        let mut c = Canvas::new(w, h);
        let pad = s(PAD);
        let at = |x: i32, y: i32, bw: i32, bh: i32| bx(if ar { w - x - bw } else { x }, y, bw, bh);
        c.fill(l.card);
        c.text(&self.title.borrow(), ITEM, at(pad, s(14.0), w - 2 * pad, s(30.0)), l.ink, Side::Start, false);
        let lines = self.lines.borrow();
        let col = lines.iter().map(|x| if x.key.is_empty() { 0 } else { wide(&x.key, TAG) + s(32.0) }).max().unwrap_or(0);
        let (top, list) = (self.top.get(), self.pick.borrow().is_some());
        for (i, x) in lines.iter().enumerate().skip(top).take(SEEN) {
            let y = self.head() + row * (i - top) as i32;
            if self.hot.get() == Some(i) && x.touch {
                c.round(at(pad - s(10.0), y + s(2.0), w - 2 * pad + s(20.0), row - s(4.0)), 12.0 * scale(), l.line);
            } else if !list {
                c.round(at(pad, y, w - 2 * pad, 1), 0.0, l.line);
            }
            if !x.key.is_empty() {
                let k = at(pad, y + (row - s(26.0)) / 2, wide(&x.key, TAG) + s(18.0), s(26.0));
                c.round(k, 7.0 * scale(), l.line);
                c.round(bx(k.x + 1, k.y + 1, k.w - 2, k.h - 3), 6.0 * scale(), l.page);
                c.text(&x.key, TAG, bx(k.x, k.y - 1, k.w, k.h), l.ink, Side::Middle, false);
            }
            let end = if x.end.is_empty() { 0 } else { wide(&x.end, TAG) + s(16.0) };
            c.text(&x.words, if list { ACTION } else if x.touch { WORDS } else { NOTE }, at(pad + col, y, w - 2 * pad - col - end, row), if x.touch { l.ink } else { l.muted }, Side::Start, false);
            if x.end == "✓" {
                // The one that is chosen now
                let e = at(w - pad - s(14.0), y, s(14.0), row);
                let (mx, my, k) = (e.x as f32 + e.w as f32 / 2.0, y as f32 + row as f32 / 2.0, scale());
                c.line((mx - 5.0 * k, my), (mx - 1.5 * k, my + 3.6 * k), 1.8 * k, l.blue);
                c.line((mx - 1.5 * k, my + 3.6 * k), (mx + 5.5 * k, my - 4.0 * k), 1.8 * k, l.blue);
            } else {
                c.text(&x.end, TAG, at(w - pad - end, y, end, row), l.muted, Side::End, false);
            }
        }
        if lines.len() > SEEN {
            // How far down the list this is
            let all = row * SEEN as i32;
            let (n, at_) = ((all * SEEN as i32 / lines.len() as i32), all * top as i32 / lines.len() as i32);
            c.round(at(w - s(8.0), self.head() + at_, s(3.0), n), 9.0, l.muted);
        }
        let foot = self.foot.borrow();
        if !foot.is_empty() {
            let y = self.head() + row * lines.len() as i32;
            c.round(at(pad, y, w - 2 * pad, 1), 0.0, l.line);
            c.text(&foot, NOTE, at(pad, y + s(10.0), w - 2 * pad, s(56.0)), l.ink, Side::Start, true);
        }
        c.ring(bx(0, 0, w, h), 22.0 * scale(), scale().max(1.0), l.line);
        c.cut(bx(0, 0, w, h), 22.0 * scale());
        let (x, y) = self.at.get();
        show(self.h.get() as HWND, &c, POINT { x, y }, 1.0);
    }

    fn under(&self, l: LPARAM) -> Option<usize> {
        let i = ((l >> 16) as i16 as i32 - self.head()).div_euclid(self.row());
        (0..self.seen() as i32).contains(&i).then_some(i as usize + self.top.get()).filter(|&i| self.lines.borrow().get(i).is_some_and(|x| x.touch))
    }

    fn turn(&self, by: isize) {
        let most = self.lines.borrow().len().saturating_sub(SEEN) as isize;
        let to = (self.top.get() as isize + by).clamp(0, most) as usize;
        if self.top.replace(to) != to {
            self.hot.set(None);
            self.draw();
        }
    }

    fn take(&self, i: usize) {
        let words = self.lines.borrow().get(i).filter(|x| x.touch).map(|x| x.words.clone());
        if let Some(w) = words {
            if win::copy(self.h.get() as HWND, &w) {
                self.lines.borrow_mut()[i].end = crate::words::t("تم النسخ", "Copied").into();
                self.draw();
            }
        }
    }
}

/// A line was touched: a choice closes the card and is told, a text is copied.
fn choose(i: usize) {
    let pick = CARD.with(|c| c.pick.borrow_mut().take());
    match pick {
        Some(f) => {
            Card::close();
            f(i);
        }
        None => CARD.with(|c| c.take(i)),
    }
}

unsafe extern "system" fn card_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    let mine = CARD.with(|c| c.h.get() == h as usize);
    if mine {
        match m {
            WM_MOUSEACTIVATE if CARD.with(|c| c.float.get()) => return MA_NOACTIVATE as LRESULT,
            WM_ACTIVATE if w & 0xFFFF == WA_INACTIVE as usize => {
                Card::close();
                return 0;
            }
            WM_MOUSEMOVE => CARD.with(|c| {
                let u = c.under(l);
                if c.hot.replace(u) != u {
                    c.draw();
                }
            }),
            WM_LBUTTONUP => {
                if let Some(i) = CARD.with(|c| c.under(l)) {
                    choose(i);
                }
                return 0;
            }
            WM_MOUSEWHEEL => CARD.with(|c| c.turn(if (w >> 16) as i16 > 0 { -3 } else { 3 })),
            WM_KEYDOWN => match w as u16 {
                VK_ESCAPE => {
                    Card::close();
                    return 0;
                }
                VK_UP | VK_DOWN => CARD.with(|c| {
                    let n = c.lines.borrow().iter().filter(|x| x.touch).count();
                    if n > 0 {
                        let i = c.hot.get().map_or(if w as u16 == VK_DOWN { 0 } else { n - 1 }, |i| (i + if w as u16 == VK_DOWN { 1 } else { n - 1 }) % n);
                        c.hot.set(Some(i));
                        let top = c.top.get();
                        c.top.set(if i < top { i } else if i >= top + SEEN { i + 1 - SEEN } else { top });
                        c.draw();
                    }
                }),
                VK_RETURN | VK_SPACE => {
                    let i = CARD.with(|c| c.hot.get());
                    match i {
                        Some(i) => choose(i),
                        None => Card::close(),
                    }
                    return 0;
                }
                _ => {}
            },
            _ => {}
        }
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}
