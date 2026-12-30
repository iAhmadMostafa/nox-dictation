//! The orb: silk made of light, inside a ball. Drawn by hand, for the least a computer can spend on it: the silk is worked
//! out on a grid of 30 by 30, and each pixel only looks up its cell, its distance from the middle and its colour, in whole
//! numbers. Nothing of it runs while nobody speaks.

use std::f32::consts::{FRAC_PI_2, TAU};

const COVER: f32 = 1.12;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let x = ((x - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

struct Cell {
    u: f32,
    w: f32,
    r: f32,
    spot: f32,
}

pub struct Orb {
    pub size: usize,
    grid: usize,
    far: Vec<u16>,
    cells: Vec<Cell>,
    raw: Vec<f32>,
    silk: Vec<i32>,
    sine: Vec<f32>,
    fade: Vec<f32>,
    ramp: Vec<u32>,
    peak: f32,
}

/// How the ball stands at one moment.
#[derive(Clone, Copy, Default)]
pub struct Pose {
    /// The silk's own time.
    pub t: f32,
    /// The voice, 0 to 1.
    pub voice: f32,
    /// The ball's size, 1 at rest.
    pub grow: f32,
    /// How far it is wound; the middle more than the edge by `twist`.
    pub turn: f32,
    pub twist: f32,
    /// The moment the words are there.
    pub flash: f32,
}

impl Orb {
    pub fn new(size: usize) -> Orb {
        let grid = if size < 240 { 30 } else { 60 };
        let at = |i: usize| (i as f32 / (grid as f32 - 1.0) * 2.0 - 1.0) * COVER;
        let cells = (0..grid * grid)
            .map(|i| {
                let (u, w) = (at(i % grid), at(i / grid));
                let h = (1.0 - ((u + 0.36).powi(2) + (w + 0.46).powi(2)) * 3.2).max(0.0);
                Cell { u, w, r: u.hypot(w), spot: 0.18 * h * h }
            })
            .collect();
        let mid = size as f32 / 2.0 - 0.5;
        let far = (0..size * size).map(|i| (((i % size) as f32 - mid).hypot((i / size) as f32 - mid) * 64.0) as u16).collect();
        let stops: [(f32, [f32; 3]); 6] = [
            (0.0, [3.0, 11.0, 52.0]),
            (0.20, [10.0, 51.0, 184.0]),
            (0.42, [20.0, 128.0, 255.0]),
            (0.62, [92.0, 198.0, 255.0]),
            (0.80, [191.0, 230.0, 255.0]),
            (1.0, [255.0, 255.0, 255.0]),
        ];
        let ramp = (0..1024)
            .map(|i| {
                let x = i as f32 / 1023.0;
                let k = (0..5).rfind(|&k| x >= stops[k].0).unwrap();
                let m = (x - stops[k].0) / (stops[k + 1].0 - stops[k].0);
                (0..3).fold(0xFF, |c, b| c << 8 | (stops[k].1[b] + (stops[k + 1].1[b] - stops[k].1[b]) * m) as u32)
            })
            .collect();
        Orb {
            size,
            grid,
            far,
            cells,
            raw: vec![0.0; grid * grid],
            silk: vec![0; grid * grid],
            sine: (0..4096).map(|i| (i as f32 / 4096.0 * TAU).sin()).collect(),
            fade: (0..2048).map(|i| (-i as f32 / 256.0).exp()).collect(),
            ramp,
            peak: 0.8,
        }
    }

    /// One picture into `to`, `stride` pixels a line: colours already multiplied by how much they cover.
    pub fn draw(&mut self, to: &mut [u32], stride: usize, p: Pose) {
        let (size, g, v) = (self.size, self.grid, p.voice);
        let sine = |a: f32| self.sine[((a * 651.8986 + 4_096_000.0) as i32 & 4095) as usize];
        let fade = |x: f32| self.fade[((x * 256.0) as usize).min(2047)];
        let big = (size as f32 * 0.27 * (0.74 + 0.34 * v) * p.grow).max(2.0);
        let (t, warp, mut most) = (p.t, 0.30 + 0.16 * v, 0.0f32);
        for (cell, raw) in self.cells.iter().zip(self.raw.iter_mut()).filter(|(c, _)| c.r <= 1.2) {
            let th = p.turn + p.twist * (1.0 - cell.r);
            let (c, s) = (sine(th + FRAC_PI_2), sine(th));
            let (u, w) = (cell.u * c - cell.w * s, cell.u * s + cell.w * c);
            let (a, b) = (u + warp * sine(2.1 * w + t * 1.1), w + warp * sine(1.9 * u - t * 0.9 + 1.0));
            let (a2, b2) = (a + warp * sine(2.7 * b - t * 1.25 + 2.0), b + warp * sine(2.4 * a + t * 0.8 + 4.0));
            let r1 = (0.5 + 0.5 * sine(2.3 * a2 + 1.1 * b2 + t * 0.55)).powi(2);
            let r2 = (0.5 + 0.5 * sine(2.9 * b2 - 1.4 * a2 - t * 0.7 + 2.0)).powi(2);
            *raw = 0.10 + 0.24 * (0.5 + 0.5 * sine(1.5 * a - b + t * 0.5)) + 0.62 * r1 * r1 + 0.40 * r2 * r2 * r2;
            if cell.r < 0.8 {
                most = most.max(*raw);
            }
        }
        // The brightest fold is always bright: without this the silk was dull now and then, as its folds turned away.
        self.peak += (most - self.peak) * 0.12;
        let lift = (0.88 / self.peak.max(0.3)).min(1.7) * (0.90 + 0.26 * v);
        for ((silk, raw), cell) in self.silk.iter_mut().zip(&self.raw).zip(&self.cells) {
            let q = raw * lift + cell.spot + 0.26 * p.flash;
            let q = if q > 0.72 { 0.72 + (q - 0.72) / (1.0 + 2.6 * (q - 0.72)) } else { q };
            *silk = (q.clamp(0.0, 1.0) * 65535.0) as i32;
        }
        // What only the distance from the middle decides: 256 is the edge.
        let (soft, end, glow) = (1.3 / big, size as f32 * 0.5 / big, (0.30 + 0.55 * v + 0.5 * p.flash).min(1.0));
        let mut ring = [(0i32, 0u32, 0i32, 0i32); 512];
        for (i, o) in ring.iter_mut().enumerate() {
            let r = i as f32 / 256.0;
            let light = if r < 1.0 { 1.0 } else { fade((r - 1.0) * (5.2 - 2.2 * v)) };
            let a = (255.0 * (light * ((end - r) / (end - 1.0)).clamp(0.0, 1.0) * glow).clamp(0.0, 1.0)) as u32;
            *o = (
                (256.0 * (1.0 - smooth(1.0 - soft, 1.0, r))) as i32,
                a << 24 | (a * 26 >> 8) << 16 | (a * 138 >> 8) << 8 | a,
                (if r < 1.0 { fade((1.0 - r) * 11.0) } else { 1.0 } * (170.0 + 170.0 * v)) as i32,
                (256.0 * (1.0 - 0.42 * smooth(0.45, 0.97, r))) as i32,
            );
        }
        let near = (65536.0 * 4.0 / big) as u64;
        let scale = (g as f32 - 1.0) / (2.0 * COVER * big);
        let step = (scale * 65536.0) as i32;
        let first = (((g as f32 - 1.0) / 2.0 - (size as f32 / 2.0 - 0.5) * scale) * 65536.0) as i32;
        let top = ((g as i32 - 1) << 16) - 1;
        for y in 0..size {
            let gy = (first + step * y as i32).clamp(0, top);
            let (row, fy) = (&self.silk[(gy >> 16) as usize * g..][..2 * g], (gy & 65535) >> 8);
            let far = &self.far[y * size..][..size];
            for (x, (o, far)) in to[y * stride..][..size].iter_mut().zip(far).enumerate() {
                let q = (*far as u64 * near >> 16) as usize;
                let Some(&(cover, halo, rim, shade)) = ring.get(q) else {
                    *o = 0;
                    continue;
                };
                if cover == 0 {
                    *o = halo;
                    continue;
                }
                let gx = (first + step * x as i32).clamp(0, top);
                let (k, fx) = ((gx >> 16) as usize, (gx & 65535) >> 8);
                let l = row[k] + ((row[k + 1] - row[k]) * fx >> 8);
                let m = row[k + g] + ((row[k + g + 1] - row[k + g]) * fx >> 8);
                let z = self.ramp[(((l + ((m - l) * fy >> 8) >> 6) * shade >> 8) + rim).clamp(0, 1023) as usize];
                *o = if cover == 256 { z } else { mix(z, cover as u32, halo, 256 - cover as u32) };
            }
        }
    }
}

/// Two colours, each by so many parts of 256.
pub fn mix(a: u32, pa: u32, b: u32, pb: u32) -> u32 {
    let two = |m: u32| ((a & m) as u64 * pa as u64 + (b & m) as u64 * pb as u64 >> 8) as u32 & m;
    two(0x00FF_00FF) | (((a >> 8 & 0x00FF_00FF) as u64 * pa as u64 + (b >> 8 & 0x00FF_00FF) as u64 * pb as u64) as u64 & 0xFF00_FF00) as u32
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Off,
    Hear,
    Think,
    Done,
    Away,
}

/// What the orb does, moment by moment: somebody speaks, and it moves with the voice; they stop, and it shrinks and winds
/// round itself, thinking; the words are there, it flashes and goes.
pub struct Moment {
    pub state: State,
    pub alpha: f32,
    pose: Pose,
    speed: f32,
    since: f32,
}

impl Default for Moment {
    fn default() -> Moment {
        Moment { state: State::Off, alpha: 0.0, pose: Pose::default(), speed: 0.0, since: 0.0 }
    }
}

impl Moment {
    pub fn set(&mut self, s: State) {
        if self.state == State::Off {
            if matches!(s, State::Done | State::Away | State::Off) {
                return;
            }
            self.pose = Pose { grow: 0.2, t: self.pose.t, turn: self.pose.turn, ..Pose::default() };
            (self.speed, self.alpha) = (0.0, 0.0);
        }
        if s == self.state {
            return;
        }
        (self.state, self.since) = (s, 0.0);
        if s == State::Done {
            self.pose.flash = 1.0;
        }
    }

    /// `dt` seconds later. `None` when there is nothing left to show.
    pub fn step(&mut self, dt: f32, level: f32) -> Option<Pose> {
        if self.state == State::Off {
            return None;
        }
        let dt = dt.min(0.05);
        self.since += dt;
        let (think, done) = (self.state == State::Think, self.state == State::Done);
        let leave = self.state == State::Away || done && self.since > 0.16;
        let to = |a: f32, b: f32, rate: f32| b + (a - b) * (-rate * dt).exp();
        let p = &mut self.pose;
        let voice = match self.state {
            State::Hear => (level * 9.0).min(1.0).powf(0.75),
            State::Think => 0.10,
            State::Done => 0.35,
            _ => 0.0,
        };
        p.voice = to(p.voice, voice, if voice > p.voice { 22.0 } else { 7.0 });
        p.flash = to(p.flash, 0.0, 5.0);
        p.twist = to(p.twist, if think { 1.7 } else { 0.25 }, 5.0);
        let want = match self.state {
            _ if leave => 0.30,
            State::Think => 0.62 + 0.05 * (self.since * 5.5).sin(),
            State::Done => 1.12,
            _ => 1.0,
        };
        for _ in 0..4 {
            self.speed += ((want - p.grow) * 190.0 - self.speed * 19.0) * dt / 4.0;
            p.grow += self.speed * dt / 4.0;
        }
        p.t += dt * if think { 1.7 } else { 0.9 + 1.8 * p.voice };
        p.turn += dt * if think { 1.0 + 3.8 * (self.since * 3.0).min(1.0) } else { 0.25 };
        self.alpha = if leave { self.alpha - dt / if done { 0.26 } else { 0.16 } } else { (self.alpha + dt / 0.14).min(1.0) };
        if leave && self.alpha <= 0.0 {
            self.state = State::Off;
            return None;
        }
        Some(*p)
    }
}
