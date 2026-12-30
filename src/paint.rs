//! Drawing: a picture in memory, soft-edged round shapes worked out by hand, and Windows' own text.

use crate::{orb::mix, win, words::arabic};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::HiDpi::GetDpiForSystem};

pub type Rgb = u32;

/// The owner's NOX: black, graphite, silver, mist, and one blue for light and for what can be touched.
#[derive(Clone, Copy, PartialEq)]
pub struct Look {
    pub dark: bool,
    pub page: Rgb,
    pub card: Rgb,
    pub ink: Rgb,
    pub muted: Rgb,
    pub line: Rgb,
    pub blue: Rgb,
    pub on_ink: Rgb,
}

pub fn look() -> Look {
    if win::read_number(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") == Some(0) {
        Look { dark: true, page: 0x000000, card: 0x161617, ink: 0xF5F5F7, muted: 0xA6A6AC, line: 0x2A2A2C, blue: 0x2997FF, on_ink: 0x000000 }
    } else {
        Look { dark: false, page: 0xF5F5F7, card: 0xFFFFFF, ink: 0x1D1D1F, muted: 0x56565B, line: 0xDDDDE1, blue: 0x0066CC, on_ink: 0xFFFFFF }
    }
}

pub fn scale() -> f32 {
    thread_local!(static K: Cell<f32> = const { Cell::new(0.0) });
    if K.get() == 0.0 {
        K.set(unsafe { GetDpiForSystem() } as f32 / 96.0);
    }
    K.get()
}

pub fn s(v: f32) -> i32 {
    (v * scale()).round() as i32
}

pub fn colorref(c: Rgb) -> COLORREF {
    (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Weight {
    Light,
    Medium,
    Bold,
}
use Weight::*;

/// The one ladder of text. Every word on every page is one of these, so that the same kind of thing always has the same size,
/// weight and room; no page names a size of its own. Three weights, each with one meaning: bold names a place, medium names a
/// thing or an action, light explains.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Role {
    px: u8,
    weight: Weight,
    /// The room of one line.
    pub line: u8,
    quiet: bool,
}
const fn role(px: u8, weight: Weight, line: u8, quiet: bool) -> Role {
    Role { px, weight, line, quiet }
}
/// The one sentence of the first page.
pub const DISPLAY: Role = role(26, Bold, 40, false);
/// Where you are.
pub const TITLE: Role = role(20, Bold, 34, false);
/// A thing by its name.
pub const ITEM: Role = role(16, Medium, 28, false);
/// What was said.
pub const WORDS: Role = role(16, Light, 30, false);
/// What can be done, and what a list is.
pub const ACTION: Role = role(14, Medium, 26, false);
pub const LABEL: Role = role(14, Medium, 26, true);
/// What explains.
pub const NOTE: Role = role(14, Light, 26, true);
/// The smallest: a key's face, an hour.
pub const TAG: Role = role(13, Medium, 22, true);

impl Role {
    /// Its own colour: ink for what is named or said, mist for what explains.
    pub fn tone(self, l: &Look) -> Rgb {
        if self.quiet { l.muted } else { l.ink }
    }

    pub fn room(self) -> i32 {
        s(self.line as f32)
    }
}

/// The faces carried in the program. A family laid beside it in `fonts` (the owner's own) is taken instead.
fn faces() -> [(String, i32); 3] {
    thread_local!(static F: OnceCell<[(String, i32); 3]> = const { OnceCell::new() });
    F.with(|f| {
        f.get_or_init(|| {
            let dir = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("fonts")));
            let own = |n: &str| dir.as_ref().is_some_and(|d| unsafe { AddFontResourceExW(win::w(&d.join(n).to_string_lossy()).as_ptr(), FR_PRIVATE, null()) } > 0);
            if own("Loew-Medium.otf") && own("Loew-Light.otf") && own("Loew-Bold.otf") {
                return pick([&["LoewNextArabic-Light", "Loew Next Arabic Light"], &["LoewNextArabic-Medium", "Loew Next Arabic Medium"], &["LoewNextArabic-Bold", "Loew Next Arabic"]], "Loew Next Arabic");
            }
            let files: [&[u8]; 3] = [include_bytes!("../assets/fonts/ReadexPro-Light.ttf"), include_bytes!("../assets/fonts/ReadexPro-Medium.ttf"), include_bytes!("../assets/fonts/ReadexPro-SemiBold.ttf")];
            for b in files {
                let mut n = 0u32;
                unsafe { AddFontMemResourceEx(b.as_ptr() as _, b.len() as u32, null_mut(), &mut n) };
            }
            // The owner's face, when it is on the computer.
            let own = pick([&["LoewNextArabic-Light"], &["LoewNextArabic-Medium"], &["LoewNextArabic-Bold"]], "Loew Next Arabic");
            if own.iter().all(|f| f.0.starts_with("Loew")) {
                return own;
            }
            pick([&["Readex Pro Light"], &["Readex Pro Medium"], &["Readex Pro SemiBold"]], "Readex Pro")
        })
        .clone()
    })
}

/// A weight is a family of its own in some font files and a weight of the family in others: what Windows truly gives is asked.
fn pick(names: [&[&str]; 3], family: &str) -> [(String, i32); 3] {
    let gives = |name: &str, weight: i32| unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let f = make(name, 20, weight);
        let old = SelectObject(dc, f as _);
        let mut b = [0u16; 64];
        GetTextFaceW(dc, 64, b.as_mut_ptr());
        SelectObject(dc, old);
        DeleteObject(f as _);
        DeleteDC(dc);
        win::from_w(&b).eq_ignore_ascii_case(name)
    };
    let mut i = 0;
    names.map(|n| {
        let w = [300, 500, 600][i];
        i += 1;
        n.iter().find(|n| gives(n, 400)).map(|n| (n.to_string(), if n.ends_with("Arabic") { 700 } else { 400 })).unwrap_or_else(|| (if gives(family, w) { family } else { "Segoe UI" }.to_string(), w))
    })
}

fn make(name: &str, px: i32, weight: i32) -> HFONT {
    unsafe { CreateFontW(-px, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as _, OUT_DEFAULT_PRECIS as _, CLIP_DEFAULT_PRECIS as _, CLEARTYPE_QUALITY as _, 0, win::w(name).as_ptr()) }
}

pub fn font(r: Role) -> HFONT {
    thread_local!(static MADE: RefCell<HashMap<(i32, Weight), usize>> = RefCell::default());
    let key = (s(r.px as f32), r.weight);
    if let Some(f) = MADE.with(|m| m.borrow().get(&key).copied()) {
        return f as HFONT;
    }
    let (name, weight) = faces()[r.weight as usize].clone();
    let f = make(&name, key.0, weight);
    MADE.with(|m| m.borrow_mut().insert(key, f as usize));
    f
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Box2 {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub fn bx(x: i32, y: i32, w: i32, h: i32) -> Box2 {
    Box2 { x, y, w, h }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Start,
    Middle,
    End,
}

fn flags(side: Side, lines: bool) -> u32 {
    let ar = arabic();
    let side = match (side, ar) {
        (Side::Middle, _) => DT_CENTER,
        (Side::Start, true) | (Side::End, false) => DT_RIGHT,
        _ => DT_LEFT,
    };
    side | DT_NOPREFIX | if ar { DT_RTLREADING } else { 0 } | if lines { DT_WORDBREAK } else { DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS }
}

/// How wide a line is.
pub fn wide(t: &str, r: Role) -> i32 {
    measure(t, r, 0).w
}

/// The room some lines take, no wider than `max`; one line when it is 0.
pub fn measure(t: &str, r: Role, max: i32) -> Box2 {
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let old = SelectObject(dc, font(r) as _);
        let mut r = RECT { left: 0, top: 0, right: max, bottom: 0 };
        let mut b = win::w(t);
        DrawTextW(dc, b.as_mut_ptr(), -1, &mut r, DT_CALCRECT | DT_NOPREFIX | if arabic() { DT_RTLREADING } else { 0 } | if max > 0 { DT_WORDBREAK } else { DT_SINGLELINE });
        SelectObject(dc, old);
        DeleteDC(dc);
        bx(0, 0, r.right - r.left, r.bottom - r.top)
    }
}

/// How far a word in the middle of a button is moved so that its letters stand in the middle, not the room Windows keeps for
/// them: that room counts the tails under the line, and the words lay three pixels low.
fn settle(dc: HDC, key: (i32, Weight), arabic: bool) -> i32 {
    thread_local!(static BY: RefCell<HashMap<(i32, Weight, bool), i32>> = RefCell::default());
    if let Some(v) = BY.with(|m| m.borrow().get(&(key.0, key.1, arabic)).copied()) {
        return v;
    }
    let v = unsafe {
        let (mut t, mut g): (TEXTMETRICW, GLYPHMETRICS) = (std::mem::zeroed(), std::mem::zeroed());
        GetTextMetricsW(dc, &mut t);
        let one = FIXED { fract: 0, value: 1 };
        let none = FIXED { fract: 0, value: 0 };
        let same = MAT2 { eM11: one, eM12: none, eM21: none, eM22: one };
        let tall = if arabic { 'ا' } else { 'H' } as u32;
        if GetGlyphOutlineW(dc, tall, GGO_METRICS, &mut g, 0, null_mut(), &same) == u32::MAX || g.gmptGlyphOrigin.y <= 0 {
            0
        } else {
            // Arabic goes under its line more than it stands over it, so it is held a little higher.
            let lift = if arabic { key.0 as f32 * 0.07 } else { 0.0 };
            (g.gmptGlyphOrigin.y as f32 / 2.0 - lift - (t.tmAscent - t.tmDescent) as f32 / 2.0).round() as i32
        }
    };
    BY.with(|m| m.borrow_mut().insert((key.0, key.1, arabic), v));
    v
}

pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub dc: HDC,
    map: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Canvas {
        let (w, h) = (w.max(1), h.max(1));
        unsafe {
            let mut i: BITMAPINFO = std::mem::zeroed();
            i.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
            let dc = CreateCompatibleDC(null_mut());
            let mut bits = null_mut();
            let map = CreateDIBSection(dc, &i, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bits.is_null(), "no room for a picture");
            let old = SelectObject(dc, map as _);
            SetBkMode(dc, TRANSPARENT as _);
            Canvas { w, h, dc, map, old, bits: bits as *mut u32 }
        }
    }

    pub fn px(&mut self) -> &mut [u32] {
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize)
        }
    }

    pub fn fill(&mut self, c: Rgb) {
        self.px().fill(c | 0xFF00_0000);
    }

    /// Every pixel near a round box, with how far it is from its edge: less than 0 is inside.
    fn near(&mut self, b: Box2, r: f32, mut f: impl FnMut(&mut u32, f32)) {
        let (w, h) = (self.w, self.h);
        let (hw, hh) = (b.w as f32 / 2.0, b.h as f32 / 2.0);
        let r = r.min(hw).min(hh);
        let px = self.px();
        for y in (b.y - 1).max(0)..(b.y + b.h + 1).min(h) {
            for x in (b.x - 1).max(0)..(b.x + b.w + 1).min(w) {
                let dx = ((x - b.x) as f32 + 0.5 - hw).abs() - hw + r;
                let dy = ((y - b.y) as f32 + 0.5 - hh).abs() - hh + r;
                let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
                if d < 0.5 {
                    f(&mut px[(y * w + x) as usize], d);
                }
            }
        }
    }

    pub fn round(&mut self, b: Box2, r: f32, c: Rgb) {
        self.near(b, r, |p, d| {
            let a = ((0.5 - d).clamp(0.0, 1.0) * 256.0) as u32;
            *p = mix(c | 0xFF00_0000, a, *p, 256 - a);
        });
    }

    pub fn ring(&mut self, b: Box2, r: f32, thick: f32, c: Rgb) {
        self.near(b, r, |p, d| {
            let a = ((0.5 - d).clamp(0.0, 1.0) * (d + thick + 0.5).clamp(0.0, 1.0) * 256.0) as u32;
            *p = mix(c | 0xFF00_0000, a, *p, 256 - a);
        });
    }

    /// Only what is inside the round box stays; the rest is see-through.
    pub fn cut(&mut self, b: Box2, r: f32) {
        let mut kept = Vec::with_capacity((b.w * b.h) as usize);
        let first = self.bits;
        self.near(b, r, |p, d| {
            let a = ((0.5 - d).clamp(0.0, 1.0) * 256.0) as u32;
            kept.push((unsafe { (p as *mut u32).offset_from(first) } as usize, mix(*p | 0xFF00_0000, a, 0, 0)));
        });
        let px = self.px();
        px.fill(0);
        for (i, c) in kept {
            px[i] = c;
        }
    }

    pub fn text(&mut self, t: &str, r: Role, b: Box2, c: Rgb, side: Side, lines: bool) {
        unsafe {
            let old = SelectObject(self.dc, font(r) as _);
            SetTextColor(self.dc, colorref(c));
            let said = r == WORDS;
            let by = if side == Side::Middle && !lines { settle(self.dc, (s(r.px as f32), r.weight), t.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c))) } else { 0 };
            let mut r = RECT { left: b.x, top: b.y + by, right: b.x + b.w, bottom: b.y + b.h + by };
            // What somebody said reads its own way, whichever way the window does.
            let own = if said { t.chars().find(|c| c.is_alphabetic()).map(|c| ('\u{0590}'..='\u{08FF}').contains(&c)) } else { None };
            let how = flags(side, lines);
            let how = own.map_or(how, |rtl| if rtl { how | DT_RTLREADING } else { how & !DT_RTLREADING });
            DrawTextW(self.dc, win::w(t).as_mut_ptr(), -1, &mut r, how);
            SelectObject(self.dc, old);
        }
    }

    /// A line with round ends.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), thick: f32, c: Rgb) {
        let (w, h, r) = (self.w, self.h, thick / 2.0);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let px = self.px();
        for y in 0..h {
            for x in 0..w {
                let (u, v) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                let k = ((u * dx + v * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                let cover = ((r + 0.5 - (u - k * dx).hypot(v - k * dy)).clamp(0.0, 1.0) * 256.0) as u32;
                let p = &mut px[(y * w + x) as usize];
                *p = mix(c | 0xFF00_0000, cover, *p, 256 - cover);
            }
        }
    }

    /// How wide a drawing is at a height.
    pub fn mark_width(m: &[u8], h: i32) -> i32 {
        let at = |i: usize| u32::from_le_bytes([m[i], m[i + 1], m[i + 2], m[i + 3]]) as i32;
        at(0) * h / at(4)
    }

    /// A drawing kept as how much each point covers, brought to a height and given a colour.
    pub fn mark(&mut self, m: &[u8], x: i32, y: i32, h: i32, c: Rgb) -> i32 {
        let at = |i: usize| u32::from_le_bytes([m[i], m[i + 1], m[i + 2], m[i + 3]]) as usize;
        let (mw, mh, m) = (at(0), at(4), &m[8..]);
        let k = mh as f32 / h as f32;
        let w = (mw as f32 / k) as i32;
        let (cw, ch) = (self.w, self.h);
        let px = self.px();
        for j in 0..h {
            for i in 0..w {
                let (x0, x1) = ((i as f32 * k) as usize, (((i + 1) as f32 * k).ceil() as usize).min(mw));
                let (y0, y1) = ((j as f32 * k) as usize, (((j + 1) as f32 * k).ceil() as usize).min(mh));
                let sum: u32 = (y0..y1).flat_map(|b| m[b * mw + x0..b * mw + x1].iter()).map(|&v| v as u32).sum();
                let a = sum / ((x1 - x0) * (y1 - y0)).max(1) as u32;
                if a > 0 && x + i < cw && y + j < ch {
                    let p = &mut px[((y + j) * cw + x + i) as usize];
                    *p = mix(c | 0xFF00_0000, a + (a >> 7), *p, 256 - a - (a >> 7));
                }
            }
        }
        w
    }

    /// Lays a picture (colours already multiplied by how much they cover) over this one.
    pub fn over(&mut self, pic: &[u32], n: i32, x: i32, y: i32) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for (i, &c) in pic.iter().enumerate() {
            let (a, b) = (x + i as i32 % n, y + i as i32 / n);
            if c != 0 && a >= 0 && b >= 0 && a < w && b < h {
                let p = &mut px[(b * w + a) as usize];
                let under = mix(*p, 256 - (c >> 24) - (c >> 31), 0, 0);
                let add = |s: u32| ((c >> s & 255) + (under >> s & 255)).min(255) << s;
                *p = 0xFF00_0000 | add(0) | add(8) | add(16);
            }
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.map as _);
            DeleteDC(self.dc);
        }
    }
}
