//! The microphone as Windows gives it: 16 kHz, one channel, 16 bits. Opened when speech is wanted, closed right after.

use std::sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use std::{mem::zeroed, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::CloseHandle, Media::Audio::*, System::Threading::*};

const BUFFERS: usize = 40;
const PIECE: usize = 800; // 50 ms

#[derive(Default)]
struct Shared {
    over: AtomicBool,
    live: AtomicBool,
    failed: AtomicBool,
    level: AtomicU32,
}

pub struct Mic {
    s: Arc<Shared>,
    hears: JoinHandle<Vec<i16>>,
}

/// Where the sound goes as it comes, when it is not to be kept until the end.
pub type To = Box<dyn Fn(Vec<i16>) + Send>;

impl Mic {
    /// Opens on a thread of its own: Windows takes from a tenth of a second to a half. `said` stands in for a voice in tests.
    pub fn open(said: Option<Arc<Vec<i16>>>, to: Option<To>) -> Mic {
        let s = Arc::new(Shared::default());
        let mine = s.clone();
        let hears = std::thread::spawn(move || match said {
            Some(v) => pretend(&mine, &v, &to),
            None => unsafe { hear(&mine, &to) },
        });
        Mic { s, hears }
    }

    /// Sound is truly coming in.
    pub fn live(&self) -> bool {
        self.s.live.load(Relaxed)
    }

    /// There is no microphone to hear with.
    pub fn failed(&self) -> bool {
        self.s.failed.load(Relaxed)
    }

    pub fn level(&self) -> f32 {
        f32::from_bits(self.s.level.load(Relaxed))
    }

    pub fn stop(self) -> Vec<i16> {
        self.s.over.store(true, Relaxed);
        self.hears.join().unwrap_or_default()
    }

    /// Nothing of it is wanted.
    pub fn leave(self) {
        self.s.over.store(true, Relaxed);
    }
}

fn heard(s: &Shared, piece: &[i16], all: &mut Vec<i16>, to: &Option<To>) {
    if piece.is_empty() {
        return;
    }
    match to {
        Some(f) => f(piece.to_vec()),
        None => all.extend_from_slice(piece),
    }
    let sum: f32 = piece.iter().map(|&v| (v as f32 / 32768.0).powi(2)).sum();
    s.level.store((sum / piece.len() as f32).sqrt().to_bits(), Relaxed);
    s.live.store(true, Relaxed);
}

unsafe fn hear(s: &Shared, to: &Option<To>) -> Vec<i16> {
    let mut all = Vec::new();
    unsafe {
        let came = CreateEventW(null(), 0, 0, null());
        let f = WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: 16000, nAvgBytesPerSec: 32000, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        let mut h: HWAVEIN = null_mut();
        if waveInOpen(&mut h, WAVE_MAPPER, &f, came as usize, 0, CALLBACK_EVENT) != 0 {
            s.failed.store(true, Relaxed);
            CloseHandle(came);
            return all;
        }
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        let mut sound = vec![[0i16; PIECE]; BUFFERS];
        let mut heads: Vec<WAVEHDR> = sound.iter_mut().map(|b| WAVEHDR { lpData: b.as_mut_ptr() as _, dwBufferLength: PIECE as u32 * 2, ..zeroed() }).collect();
        let size = size_of::<WAVEHDR>() as u32;
        for i in 0..BUFFERS {
            waveInPrepareHeader(h, heads.as_mut_ptr().add(i), size);
            waveInAddBuffer(h, heads.as_mut_ptr().add(i), size);
        }
        s.failed.store(waveInStart(h) != 0, Relaxed);
        let mut next = 0;
        let mut take = |again: bool, all: &mut Vec<i16>| {
            for _ in 0..BUFFERS {
                let x = heads.as_mut_ptr().add(next);
                if std::ptr::read_volatile(&raw const (*x).dwFlags) & WHDR_DONE == 0 {
                    break;
                }
                heard(s, std::slice::from_raw_parts((*x).lpData as *const i16, (*x).dwBytesRecorded as usize / 2), all, to);
                (*x).dwFlags &= !WHDR_DONE;
                (*x).dwBytesRecorded = 0;
                if again {
                    waveInAddBuffer(h, x, size);
                }
                next = (next + 1) % BUFFERS;
            }
        };
        while !s.over.load(Relaxed) && !s.failed.load(Relaxed) {
            WaitForSingleObject(came, 40);
            take(true, &mut all);
        }
        waveInReset(h);
        take(false, &mut all);
        for i in 0..BUFFERS {
            waveInUnprepareHeader(h, heads.as_mut_ptr().add(i), size);
        }
        waveInClose(h);
        CloseHandle(came);
    }
    all
}

/// A kept recording, heard at the speed it was said; what is left of it when the key is let go is heard at once.
fn pretend(s: &Shared, said: &[i16], to: &Option<To>) -> Vec<i16> {
    let (mut all, began) = (Vec::new(), Instant::now());
    for (i, p) in said.chunks(PIECE).enumerate() {
        while !s.over.load(Relaxed) && began.elapsed() < Duration::from_millis(50 * (i as u64 + 1)) {
            std::thread::sleep(Duration::from_millis(5));
        }
        heard(s, p, &mut all, to);
    }
    // After it, a quiet room.
    let hush = [3i16; PIECE];
    while !s.over.load(Relaxed) {
        s.level.store(0, Relaxed);
        std::thread::sleep(Duration::from_millis(50));
        if let Some(f) = to {
            f(hush.to_vec());
        }
    }
    all
}
