//! The microphones as Windows gives them: 16 kHz, one channel, 16 bits. Opened when speech is wanted, closed right after.
//! When none was chosen, the one Windows prefers is heard, and the others beside it: if that one brings nothing and another
//! brings a voice, the other is taken, with all that it heard from the beginning.

use crate::{com, kept, win::{self, Com, Held}};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed}};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use std::{mem::zeroed, ptr::{null, null_mut}};
use windows_sys::{Win32::{Foundation::CloseHandle, Media::Audio::*, System::{Com::*, Threading::*}}, core::GUID};

const BUFFERS: usize = 40;
const PIECE: usize = 800; // 50 ms
/// So many microphones are heard together, no more.
const MOST: usize = 4;

/// Lets Windows convert for a microphone that is named.
const WAVE_MAPPED_: u32 = 4;

/// One that can be heard now.
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    /// Its name for Windows, the same after it was pulled out and put back.
    pub id: String,
    pub name: String,
    /// It may be listened to unasked: a true microphone. Not one over Bluetooth, whose music would stop, nor the computer's own
    /// sound played back.
    open: bool,
    at: u32,
}

/// Those that are there now, the one that Windows prefers first.
pub fn inputs() -> Vec<Input> {
    const MANY: GUID = GUID::from_u128(0xBCDE0395_E52F_467C_8E3D_C4579291692E);
    const MANY_I: GUID = GUID::from_u128(0xA95664D2_9614_4F35_A746_DE8DB63617E6);
    let mut all = Vec::new();
    unsafe {
        let n = waveInGetNumDevs();
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let mut many = Held(null_mut());
        if CoCreateInstance(&MANY, null_mut(), CLSCTX_ALL, &MANY_I, &mut many.0) != 0 {
            many.0 = null_mut();
        }
        let first = preferred(many.0);
        for at in 0..n {
            let mut c: WAVEINCAPSW = zeroed();
            if waveInGetDevCapsW(at as usize, &mut c, size_of::<WAVEINCAPSW>() as u32) != 0 {
                continue;
            }
            let short = c.szPname;
            let id = endpoint(at);
            let (name, open) = about(many.0, &id);
            all.push(Input { name: name.unwrap_or_else(|| win::from_w(&short)), open, at, id });
        }
        all.sort_by_key(|i| Some(&i.id) != first.as_ref());
    }
    all
}

/// The id that the newer half of Windows' sound knows the same microphone by.
unsafe fn endpoint(at: u32) -> String {
    const SIZE: u32 = 0x812;
    const NAME: u32 = 0x811;
    unsafe {
        let mut n = 0u32;
        if waveInMessage(at as usize as HWAVEIN, SIZE, &mut n as *mut u32 as usize, 0) != 0 || n < 4 || n > 2048 {
            return format!("#{at}");
        }
        let mut b = vec![0u16; n as usize / 2 + 1];
        waveInMessage(at as usize as HWAVEIN, NAME, b.as_mut_ptr() as usize, n as usize);
        win::from_w(&b)
    }
}

unsafe fn text(p: *mut u16) -> String {
    unsafe {
        if p.is_null() {
            return String::new();
        }
        let n = (0..1024).take_while(|&i| *p.add(i) != 0).count();
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }
}

unsafe fn preferred(many: Com) -> Option<String> {
    unsafe {
        let mut d = Held(null_mut());
        if many.is_null() || com!(many, 4, (i32, i32, *mut Com), 1, 0, &mut d.0) != 0 {
            return None;
        }
        let mut p: *mut u16 = null_mut();
        if com!(d.0, 5, (*mut *mut u16), &mut p) != 0 {
            return None;
        }
        let s = text(p);
        CoTaskMemFree(p as _);
        Some(s)
    }
}

/// Its whole name, and whether it may be listened to unasked.
unsafe fn about(many: Com, id: &str) -> (Option<String>, bool) {
    #[repr(C)]
    struct Key(GUID, u32);
    #[repr(C)]
    struct Value {
        kind: u16,
        rest: [u16; 3],
        v: u64,
        w: u64,
    }
    const DEVICE: GUID = GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0);
    const FORM: GUID = GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e);
    unsafe {
        let (mut d, mut p) = (Held(null_mut()), Held(null_mut()));
        let w = win::w(id);
        if many.is_null() || com!(many, 5, (*const u16, *mut Com), w.as_ptr(), &mut d.0) != 0 || com!(d.0, 4, (u32, *mut Com), 0, &mut p.0) != 0 {
            return (None, false);
        }
        let ask = |k: GUID, n: u32| {
            let mut v = Value { kind: 0, rest: [0; 3], v: 0, w: 0 };
            let ok = com!(p.0, 5, (*const Key, *mut Value), &Key(k, n), &mut v) == 0;
            let words = (ok && v.kind == 31).then(|| {
                let s = text(v.v as *mut u16);
                CoTaskMemFree(v.v as _);
                s
            });
            (words, if ok && v.kind == 19 { v.v as u32 } else { u32::MAX })
        };
        let name = ask(DEVICE, 14).0.filter(|s| !s.is_empty());
        let over = ask(DEVICE, 24).0.unwrap_or_default().to_uppercase();
        // 4: a microphone; 5: a headset.
        let open = matches!(ask(FORM, 0).1, 4 | 5) && !over.starts_with("BTH") && over != "ROOT";
        (name, open)
    }
}

/// Windows keeps programs from every microphone.
pub fn blocked() -> bool {
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
    [KEY.to_string(), format!(r"{KEY}\NonPackaged")].iter().any(|k| win::read(k, "Value").as_deref() == Some("Deny"))
}

/// What one microphone brought.
#[derive(Default)]
struct Track {
    pcm: Mutex<Vec<i16>>,
    /// How loud each twentieth of a second was.
    loud: Mutex<Vec<f32>>,
    live: AtomicBool,
    failed: AtomicBool,
}

#[derive(Default)]
struct Shared {
    over: AtomicBool,
    live: AtomicBool,
    failed: AtomicBool,
    level: AtomicU32,
    /// Which one is taken now, and the names of all.
    now: AtomicUsize,
    names: Mutex<Vec<String>>,
}

pub struct Mic {
    s: Arc<Shared>,
    hears: JoinHandle<(Vec<i16>, bool)>,
}

/// Where the sound goes as it comes, when it is not to be kept until the end.
pub type To = Box<dyn Fn(Vec<i16>) + Send>;

/// Voices that stand in for microphones in tests, one for each.
pub type Said = Arc<Vec<Vec<i16>>>;

impl Mic {
    /// Opens on threads of its own: Windows takes from a tenth of a second to a half.
    pub fn open(said: Option<Said>, to: Option<To>) -> Mic {
        let s = Arc::new(Shared::default());
        let mine = s.clone();
        let hears = std::thread::spawn(move || listen(&mine, said, to));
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

    /// The one that is heard now.
    pub fn name(&self) -> String {
        self.s.names.lock().unwrap().get(self.s.now.load(Relaxed)).cloned().unwrap_or_default()
    }

    /// What was heard; and whether nothing came in that could be a voice.
    pub fn stop(self) -> (Vec<i16>, bool) {
        self.s.over.store(true, Relaxed);
        self.hears.join().unwrap_or_default()
    }

    /// Nothing of it is wanted.
    pub fn leave(self) {
        self.s.over.store(true, Relaxed);
    }
}

/// How loud somebody speaks here; 0 when nobody does. A voice rises and falls, word after word, well over what lies between. A
/// microphone with nothing plugged into it brings an even hiss, and a single knock as it opens, which dies away.
fn voice(loud: &[f32]) -> f32 {
    // Before it truly runs Windows gives bare nothing.
    let all: Vec<f32> = loud.iter().copied().skip_while(|&x| x < 1e-5).collect();
    // The knock is over in less than half a second.
    let v = &all[if all.len() >= 20 { 8 } else { 0 }..];
    if v.len() < 6 {
        return 0.0;
    }
    let mut by = v.to_vec();
    by.sort_by(f32::total_cmp);
    let (low, high) = (by[by.len() / 5] + 0.0001, by[by.len() * 19 / 20]);
    if high < 0.0035 || high < 2.5 * low {
        return 0.0;
    }
    let (mut rises, mut up) = (0, v[0] > 2.5 * low);
    for &x in v {
        if !up && x > 2.5 * low {
            (rises, up) = (rises + 1, true);
        } else if up && x < 1.6 * low {
            up = false;
        }
    }
    // Rises within a word count too: in a short clip there is little else.
    let falls = v.windows(3).filter(|w| w[1] > 2.0 * low && w[1] < 0.75 * w[0] && w[1] < 0.9 * w[2]).count();
    if rises + falls >= 2 { high } else { 0.0 }
}

/// The same of a whole sound.
pub fn voice_in(pcm: &[i16]) -> f32 {
    voice(&pcm.chunks(PIECE).map(loudness).collect::<Vec<_>>())
}

/// Which one to take: the one that is taken, for as long as it brings a voice; unless another hears it so much louder that this
/// one only catches it through the wall.
fn better(now: usize, loud: &[Vec<f32>]) -> usize {
    let mut all: Vec<f32> = loud.iter().map(|l| voice(l)).collect();
    if all.iter().all(|&v| v == 0.0) {
        // A word too short to be known for one: then the one that hears something, past its knock.
        let high = |l: &Vec<f32>| l.iter().skip(8).copied().fold(0.0, f32::max);
        all = loud.iter().map(high).map(|h| if h > 0.012 { h } else { 0.0 }).collect();
    }
    let (i, most) = all.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((now, 0.0));
    if most > 4.0 * all.get(now).copied().unwrap_or(0.0) { i } else { now }
}

fn loudness(piece: &[i16]) -> f32 {
    (piece.iter().map(|&v| (v as f32 / 32768.0).powi(2)).sum::<f32>() / piece.len().max(1) as f32).sqrt()
}

/// Which microphones to open: the chosen one alone; or the one that Windows prefers, and the others that may be heard.
fn wanted(all: Vec<Input>, chosen: Option<&str>) -> Vec<Input> {
    if let Some(one) = chosen.and_then(|c| all.iter().find(|i| i.id == c)) {
        return vec![one.clone()];
    }
    all.into_iter().enumerate().filter(|(n, i)| *n == 0 || i.open).map(|x| x.1).take(MOST).collect()
}

fn listen(s: &Arc<Shared>, said: Option<Said>, to: Option<To>) -> (Vec<i16>, bool) {
    let mut names = Vec::new();
    let mut threads = Vec::new();
    let mut tracks: Vec<Arc<Track>> = Vec::new();
    let mut add = |name: String, run: Box<dyn FnOnce(&Shared, &Track) + Send>| {
        let t = Arc::new(Track::default());
        let (s, mine) = (s.clone(), t.clone());
        names.push(name);
        tracks.push(t);
        threads.push(std::thread::spawn(move || run(&s, &mine)));
    };
    match said {
        Some(v) => (0..v.len()).for_each(|i| {
            let v = v.clone();
            add(format!("{}", i + 1), Box::new(move |s, t| pretend(s, t, &v[i])));
        }),
        None => {
            let all = wanted(inputs(), kept::mic().as_deref());
            if all.is_empty() {
                // None that is listed: whatever Windows itself would give.
                add(String::new(), Box::new(|s, t| unsafe { hear(s, t, WAVE_MAPPER) }));
            }
            for i in all {
                add(i.name, Box::new(move |s, t| unsafe { hear(s, t, i.at) }));
            }
        }
    }
    *s.names.lock().unwrap() = names;
    let (mut now, mut sent) = (0, 0);
    let mut any = false;
    loop {
        let over = s.over.load(Relaxed);
        if over {
            threads.drain(..).for_each(|t| drop(t.join()));
        } else {
            std::thread::sleep(Duration::from_millis(25));
        }
        // One that does not open is no reason to stop while another does.
        if tracks[now].failed.load(Relaxed) {
            if let Some(i) = tracks.iter().position(|t| !t.failed.load(Relaxed)) {
                (now, sent) = (i, from(&tracks[i], any));
            } else {
                s.failed.store(true, Relaxed);
            }
        }
        if tracks.len() > 1 {
            // Of a stream only its last seconds speak for it; of something short, all of it.
            let loud: Vec<Vec<f32>> = tracks.iter().map(|t| t.loud.lock().unwrap()).map(|l| l[l.len().saturating_sub(if to.is_some() { 60 } else { usize::MAX })..].to_vec()).collect();
            let b = better(now, &loud);
            if b != now {
                (now, sent) = (b, from(&tracks[b], any));
            }
        }
        s.now.store(now, Relaxed);
        let t = &tracks[now];
        let last = t.loud.lock().unwrap().last().copied().unwrap_or(0.0);
        s.level.store(last.to_bits(), Relaxed);
        if t.live.load(Relaxed) {
            s.live.store(true, Relaxed);
        }
        if let Some(f) = &to {
            any |= voice(&t.loud.lock().unwrap()) > 0.0;
            {
                let p = t.pcm.lock().unwrap();
                if p.len() > sent {
                    f(p[sent..].to_vec());
                    sent = p.len();
                }
            }
            // What was sent is let go, and of the others only the last ten seconds are kept.
            for (i, t) in tracks.iter().enumerate() {
                let mut p = t.pcm.lock().unwrap();
                let most = if i == now { 0 } else { 160_000 };
                if p.len() > most + 16_000 {
                    let n = p.len() - most;
                    p.drain(..n);
                    if i == now {
                        sent = 0;
                    }
                }
                let mut l = t.loud.lock().unwrap();
                if l.len() > 1200 {
                    l.drain(..600);
                }
            }
        }
        if over {
            let silent = if to.is_some() { !any } else { voice(&t.loud.lock().unwrap()) == 0.0 };
            return (if to.is_some() { Vec::new() } else { std::mem::take(&mut *t.pcm.lock().unwrap()) }, silent);
        }
    }
}

/// Where a stream goes on when another microphone is taken: all that it heard, if nobody was heard before; else its last second.
fn from(t: &Track, any: bool) -> usize {
    if any { t.pcm.lock().unwrap().len().saturating_sub(16_000) } else { 0 }
}

fn heard(t: &Track, piece: &[i16]) {
    if piece.is_empty() {
        return;
    }
    t.pcm.lock().unwrap().extend_from_slice(piece);
    t.loud.lock().unwrap().push(loudness(piece));
    t.live.store(true, Relaxed);
}

unsafe fn hear(s: &Shared, t: &Track, at: u32) {
    unsafe {
        let came = CreateEventW(null(), 0, 0, null());
        let f = WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: 16000, nAvgBytesPerSec: 32000, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        let mut h: HWAVEIN = null_mut();
        // As it is; or, where it knows no such sound, through Windows' own converter.
        let how = [CALLBACK_EVENT, CALLBACK_EVENT | WAVE_MAPPED_];
        if !how.iter().any(|&how| waveInOpen(&mut h, at, &f, came as usize, 0, how) == 0) {
            t.failed.store(true, Relaxed);
            CloseHandle(came);
            return;
        }
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        let mut sound = vec![[0i16; PIECE]; BUFFERS];
        let mut heads: Vec<WAVEHDR> = sound.iter_mut().map(|b| WAVEHDR { lpData: b.as_mut_ptr() as _, dwBufferLength: PIECE as u32 * 2, ..zeroed() }).collect();
        let size = size_of::<WAVEHDR>() as u32;
        for i in 0..BUFFERS {
            waveInPrepareHeader(h, heads.as_mut_ptr().add(i), size);
            waveInAddBuffer(h, heads.as_mut_ptr().add(i), size);
        }
        t.failed.store(waveInStart(h) != 0, Relaxed);
        let (mut next, mut last) = (0, Instant::now());
        // Did anything come in?
        let mut take = |again: bool| {
            let mut any = false;
            for _ in 0..BUFFERS {
                let x = heads.as_mut_ptr().add(next);
                if std::ptr::read_volatile(&raw const (*x).dwFlags) & WHDR_DONE == 0 {
                    break;
                }
                any |= (*x).dwBytesRecorded > 0;
                heard(t, std::slice::from_raw_parts((*x).lpData as *const i16, (*x).dwBytesRecorded as usize / 2));
                (*x).dwFlags &= !WHDR_DONE;
                (*x).dwBytesRecorded = 0;
                if again {
                    waveInAddBuffer(h, x, size);
                }
                next = (next + 1) % BUFFERS;
            }
            any
        };
        while !s.over.load(Relaxed) && !t.failed.load(Relaxed) {
            WaitForSingleObject(came, 40);
            if take(true) {
                last = Instant::now();
            } else if last.elapsed() > Duration::from_millis(2500) {
                // Pulled out while it was heard: Windows says nothing, it only brings no more.
                t.failed.store(true, Relaxed);
            }
        }
        waveInReset(h);
        take(false);
        for i in 0..BUFFERS {
            waveInUnprepareHeader(h, heads.as_mut_ptr().add(i), size);
        }
        waveInClose(h);
        CloseHandle(came);
    }
}

/// A kept recording, heard at the speed it was said; what is left of it when the key is let go is heard at once.
fn pretend(s: &Shared, t: &Track, said: &[i16]) {
    let began = Instant::now();
    for (i, p) in said.chunks(PIECE).enumerate() {
        while !s.over.load(Relaxed) && began.elapsed() < Duration::from_millis(50 * (i as u64 + 1)) {
            std::thread::sleep(Duration::from_millis(5));
        }
        heard(t, p);
    }
    // After it, a quiet room.
    while !s.over.load(Relaxed) {
        std::thread::sleep(Duration::from_millis(50));
        heard(t, &[3i16; PIECE]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech(k: f32) -> Vec<f32> {
        (0..60).map(|i| if i % 7 < 2 { 0.0006 } else { k * (1.0 + (i % 3) as f32 / 3.0) }).collect()
    }

    #[test]
    fn the_one_with_a_voice_is_taken() {
        let (dead, hiss) = (vec![0.0; 60], vec![0.004; 60]);
        assert_eq!(better(0, &[dead.clone(), speech(0.03)]), 1);
        assert_eq!(better(0, &[hiss.clone(), dead.clone(), speech(0.01)]), 2);
        // Windows' own choice stays while it hears, though another is louder.
        assert_eq!(better(0, &[speech(0.02), speech(0.06)]), 0);
        // It catches only a shadow of what the other hears.
        assert_eq!(better(0, &[speech(0.004), speech(0.2)]), 1);
        assert_eq!(better(0, &[dead.clone(), hiss]), 0);
        assert_eq!(better(1, &[dead, Vec::new()]), 1);
        let mut word = vec![0.001; 24];
        word[14] = 0.05;
        assert_eq!(better(0, &[vec![0.0005; 24], word]), 1);
        // As the owner's empty socket was when it opened (2027-01-01): nothing, a knock, and the knock dying away.
        let knock = [-120, -120, -120, -120, -120, -120, -120, -120, -28, -41, -35, -35, -37, -41, -46, -55, -53, -51, -50, -50, -52, -51, -51, -51, -53, -53, -58, -59, -54, -53, -59, -64, -69, -67, -67, -70, -68, -70, -63, -69];
        let knock: Vec<f32> = knock.iter().map(|&d| if d == -120 { 0.0 } else { 10f32.powf(d as f32 / 20.0) }).collect();
        for n in 10..=knock.len() {
            assert_eq!(voice(&knock[..n]), 0.0, "{n}");
        }
    }

    #[test]
    fn which_are_opened() {
        let i = |id: &str, open| Input { id: id.into(), name: id.into(), open, at: 0 };
        let all = || vec![i("first", false), i("bluetooth", false), i("usb", true)];
        let ids = |v: Vec<Input>| v.into_iter().map(|i| i.id).collect::<Vec<_>>();
        assert_eq!(ids(wanted(all(), None)), ["first", "usb"]);
        assert_eq!(ids(wanted(all(), Some("bluetooth"))), ["bluetooth"]);
        // The chosen one is not there now.
        assert_eq!(ids(wanted(all(), Some("gone"))), ["first", "usb"]);
    }
}
