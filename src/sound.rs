//! Opens any sound or video Windows itself can play, as 16 kHz mono: Media Foundation reads it, and a small resampler
//! brings it to the engine's rate. Media Foundation is asked for by name, since a few editions of Windows come without it.

use crate::{com, ogg, win, win::{Com, Held}};
use std::mem::transmute;
use std::path::Path;
use std::ptr::null_mut;
use windows_sys::{Win32::UI::Shell::SHCreateMemStream, core::GUID};

const fn sub(a: u32) -> GUID {
    GUID::from_u128((a as u128) << 96 | 0x0000_0010_8000_00aa00389b71)
}
const MAJOR: GUID = GUID::from_u128(0x48eba18e_f8c9_4687_bf11_0a74c9f96a8f);
const SUB: GUID = GUID::from_u128(0xf7e34c9a_42e8_4714_b74b_cb29d72c35e5);
const CHANNELS: GUID = GUID::from_u128(0x37e48bf5_645e_4c5b_89de_ada9e29b696a);
const RATE: GUID = GUID::from_u128(0x5faeeae7_0290_4c31_9e8a_c534f68d9dba);
const DURATION: GUID = GUID::from_u128(0x6c990d33_bb8e_477a_8598_0d5d96fcd88a);
const ATTRIBUTES: GUID = GUID::from_u128(0x2cd2d921_c447_44a7_a13c_4adabfc247e3);
const KIND: GUID = GUID::from_u128(0xfc358289_3cb6_460c_a424_b6681260375a);
const FIRST_AUDIO: u32 = 0xFFFF_FFFD;

pub struct Sound {
    reader: Held,
    channels: usize,
    to16: Resampler,
    over: bool,
    /// In seconds; 0 when the file does not say.
    pub length: f64,
}

/// A voice note, in a box that Windows opens.
fn note(file: &Path) -> Option<Vec<u8>> {
    let mut head = [0u8; 4];
    std::io::Read::read_exact(&mut std::fs::File::open(file).ok()?, &mut head).ok()?;
    if &head == b"OggS" { ogg::webm(&std::fs::read(file).ok()?) } else { None }
}

fn ok(hr: i32) -> Result<(), String> {
    if hr < 0 { Err(format!("{hr:#x}")) } else { Ok(()) }
}

impl Sound {
    pub fn open(file: &Path) -> Result<Sound, String> {
        unsafe {
            let get = |dll, name| win::proc(dll, name).ok_or("no Media Foundation");
            let start: unsafe extern "system" fn(u32, u32) -> i32 = transmute(get("mfplat.dll", "MFStartup")?);
            let new_type: unsafe extern "system" fn(*mut Com) -> i32 = transmute(get("mfplat.dll", "MFCreateMediaType")?);
            let new_reader: unsafe extern "system" fn(*const u16, Com, *mut Com) -> i32 = transmute(get("mfreadwrite.dll", "MFCreateSourceReaderFromURL")?);
            ok(start(0x20070, 1))?;
            let mut r = Held(null_mut());
            match note(file) {
                None => ok(new_reader(win::w(&file.to_string_lossy()).as_ptr(), null_mut(), &mut r.0))?,
                Some(b) => {
                    let on: unsafe extern "system" fn(Com, *mut Com) -> i32 = transmute(get("mfplat.dll", "MFCreateMFByteStreamOnStream")?);
                    let read: unsafe extern "system" fn(Com, Com, *mut Com) -> i32 = transmute(get("mfreadwrite.dll", "MFCreateSourceReaderFromByteStream")?);
                    let (s, mut m, mut a) = (Held(SHCreateMemStream(b.as_ptr(), b.len() as u32) as Com), Held(null_mut()), Held(null_mut()));
                    ok(on(s.0, &mut m.0))?;
                    if com!(m.0, 0, (*const GUID, *mut Com), &ATTRIBUTES, &mut a.0) == 0 {
                        com!(a.0, 25, (*const GUID, *const u16), &KIND, win::w("video/webm").as_ptr());
                    }
                    ok(read(m.0, null_mut(), &mut r.0))?;
                }
            }
            com!(r.0, 4, (u32, i32), 0xFFFF_FFFE, 0);
            ok(com!(r.0, 4, (u32, i32), FIRST_AUDIO, 1))?;
            let mut want = Held(null_mut());
            ok(new_type(&mut want.0))?;
            com!(want.0, 24, (*const GUID, *const GUID), &MAJOR, &sub(0x73647561));
            com!(want.0, 24, (*const GUID, *const GUID), &SUB, &sub(3));
            ok(com!(r.0, 7, (u32, Com, Com), FIRST_AUDIO, null_mut(), want.0))?;
            let (channels, rate) = shape(&r)?;
            let mut length = [0u64; 3];
            if com!(r.0, 12, (u32, *const GUID, *mut u64), 0xFFFF_FFFF, &DURATION, length.as_mut_ptr()) != 0 {
                length[1] = 0;
            }
            Ok(Sound { reader: r, channels, to16: Resampler::new(rate), over: false, length: length[1] as f64 / 1e7 })
        }
    }

    /// The next piece; `None` at the end.
    pub fn next(&mut self) -> Result<Option<Vec<f32>>, String> {
        unsafe {
            while !self.over {
                let (mut stream, mut flags, mut time, mut s) = (0u32, 0u32, 0i64, Held(null_mut()));
                ok(com!(self.reader.0, 9, (u32, u32, *mut u32, *mut u32, *mut i64, *mut Com), FIRST_AUDIO, 0, &mut stream, &mut flags, &mut time, &mut s.0))?;
                if flags & 1 != 0 {
                    return Err("damaged".into());
                }
                if flags & 0x20 != 0 {
                    let (c, r) = shape(&self.reader)?;
                    self.channels = c;
                    if r != self.to16.from {
                        self.to16 = Resampler::new(r);
                    }
                }
                self.over = flags & 2 != 0;
                if s.0.is_null() {
                    if self.over {
                        return Ok(Some(self.to16.end()));
                    }
                    continue;
                }
                let mut b = Held(null_mut());
                ok(com!(s.0, 41, (*mut Com), &mut b.0))?;
                let (mut p, mut max, mut n) = (null_mut::<f32>(), 0u32, 0u32);
                ok(com!(b.0, 3, (*mut *mut f32, *mut u32, *mut u32), &mut p, &mut max, &mut n))?;
                let all = std::slice::from_raw_parts(p, n as usize / 4);
                let one: Vec<f32> = all.chunks_exact(self.channels).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
                com!(b.0, 4, (),);
                return Ok(Some(self.to16.push(&one)));
            }
        }
        Ok(None)
    }
}

unsafe fn shape(r: &Held) -> Result<(usize, u32), String> {
    unsafe {
        let mut t = Held(null_mut());
        ok(com!(r.0, 6, (u32, *mut Com), FIRST_AUDIO, &mut t.0))?;
        let (mut c, mut rate) = (0u32, 0u32);
        ok(com!(t.0, 7, (*const GUID, *mut u32), &CHANNELS, &mut c))?;
        ok(com!(t.0, 7, (*const GUID, *mut u32), &RATE, &mut rate))?;
        if c == 0 || rate == 0 { Err("no sound".into()) } else { Ok((c as usize, rate)) }
    }
}

/// Any rate to 16 kHz, piece by piece, with a windowed sinc: what is above the new rate's half is taken out first, so it
/// does not come back as noise.
pub struct Resampler {
    pub from: u32,
    step: f64,
    scale: f64,
    half: f64,
    wing: Vec<f32>,
    held: Vec<f32>,
    /// Where `held` begins, and where the next sample is wanted, in samples of the source.
    begins: i64,
    at: f64,
}

const ZEROS: usize = 16;
const FINE: usize = 256;

impl Resampler {
    pub fn new(from: u32) -> Resampler {
        let scale = (16000.0 / from as f64).min(1.0) * 0.97;
        let half = (ZEROS as f64 / scale).ceil();
        let wing = (0..ZEROS * FINE + 2)
            .map(|i| {
                let x = i as f64 / FINE as f64;
                let p = std::f64::consts::PI * x;
                if i >= ZEROS * FINE { 0.0 } else { ((if i == 0 { 1.0 } else { p.sin() / p }) * (0.5 + 0.5 * (p / ZEROS as f64).cos())) as f32 }
            })
            .collect();
        Resampler { from, step: from as f64 / 16000.0, scale, half, wing, held: vec![0.0; half as usize], begins: -(half as i64), at: 0.0 }
    }

    pub fn push(&mut self, more: &[f32]) -> Vec<f32> {
        if self.from == 16000 {
            return more.to_vec();
        }
        self.held.extend_from_slice(more);
        let mut out = Vec::with_capacity((more.len() as f64 / self.step) as usize + 2);
        while self.at + self.half < (self.begins + self.held.len() as i64) as f64 {
            let (first, last) = ((self.at - self.half).ceil() as i64, (self.at + self.half).floor() as i64);
            let part = &self.held[(first - self.begins) as usize..=(last - self.begins) as usize];
            let sum: f64 = part
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let x = ((first + i as i64) as f64 - self.at).abs() * self.scale * FINE as f64;
                    let k = (x as usize).min(ZEROS * FINE);
                    v as f64 * (self.wing[k] as f64 + (self.wing[k + 1] - self.wing[k]) as f64 * (x - k as f64).min(1.0))
                })
                .sum();
            out.push((sum * self.scale) as f32);
            self.at += self.step;
        }
        let gone = ((self.at - self.half) as i64 - 1 - self.begins).clamp(0, self.held.len() as i64);
        self.held.drain(..gone as usize);
        self.begins += gone;
        out
    }

    pub fn end(&mut self) -> Vec<f32> {
        if self.from == 16000 { Vec::new() } else { self.push(&vec![0.0; self.half as usize + 1]) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f64, from: u32) -> f32 {
        let mut r = Resampler::new(from);
        let s: Vec<f32> = (0..from).map(|i| (i as f64 * hz * std::f64::consts::TAU / from as f64).sin() as f32).collect();
        let mut o: Vec<f32> = s.chunks(777).flat_map(|c| r.push(c)).collect();
        o.extend(r.end());
        assert!((o.len() as i64 - 16000).abs() < 4, "{} samples", o.len());
        let mid = &o[4000..12000];
        (mid.iter().map(|v| v * v).sum::<f32>() / mid.len() as f32 * 2.0).sqrt()
    }

    #[test]
    fn speech_passes_and_what_is_too_high_does_not() {
        for from in [8000, 22050, 44100, 48000] {
            assert!((tone(1000.0, from) - 1.0).abs() < 0.01, "1 kHz from {from}");
        }
        assert!(tone(10000.0, 44100) < 0.01);
        assert!(tone(12000.0, 48000) < 0.01);
    }
}
