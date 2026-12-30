//! What floats over the taskbar: the orb alone while somebody speaks, and a few words only when something went wrong.
//! Neither takes the focus, and the mouse goes through both.

use crate::{orb::{Moment, Orb, State}, paint::*, win, words::arabic};
use std::cell::{Cell, RefCell};
use std::ptr::null_mut;
use std::time::Instant;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

const EX: u32 = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;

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
}

thread_local!(static BALL: Cell<*const Ball> = const { Cell::new(std::ptr::null()) });

impl Ball {
    pub fn new(level: fn() -> f32) -> &'static Ball {
        let h = win::window("NoxDictation.Orb", Some(ball_proc), "", WS_POPUP, EX, (0, 0, 0, 0), null_mut());
        let b = Box::leak(Box::new(Ball { h, level, d: RefCell::new(None) }));
        BALL.set(b);
        b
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
        show(self.h, &d.canvas, d.at, d.moment.alpha);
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
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// A capsule with a few words.
pub struct Notice(HWND);

impl Notice {
    pub fn new() -> Notice {
        Notice(win::window("NoxDictation.Notice", Some(notice_proc), "", WS_POPUP, EX, (0, 0, 0, 0), null_mut()))
    }

    pub fn say(&self, words: &str, ms: u32) {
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
        DefWindowProcW(h, m, w, l)
    }
}
