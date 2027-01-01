//! The engine's own thread. It is woken when somebody begins to speak and lets everything go after twenty idle seconds:
//! nothing heavy stays while nobody speaks.

use crate::hear::{BIT, Engine, Line};
use crate::sound::Sound;
use crate::tongues::Lang;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

pub enum Ask {
    /// Somebody begins to speak, in a language if that was chosen; perhaps to have it in another.
    Wake(Option<Lang>, Option<Lang>),
    /// While hands free hears, its languages were changed.
    Heard(Option<Lang>, Option<Lang>),
    /// What was said, in which language if that was chosen, and in which it is wanted if not in its own.
    Clip(Vec<i16>, Option<Lang>, Option<Lang>),
    /// Hands free: from here on the microphone's sound comes piece by piece, and each sentence goes out as it is finished.
    /// `to`: in that language too. `patience`: after so many quiet seconds it ends by itself.
    Free { lang: Option<Lang>, to: Option<Lang>, patience: usize },
    More(Vec<i16>),
    /// A text that is already written, to be had in another language. Its number: an older one is given up.
    Turn { id: u32, text: String, from: Option<Lang>, to: Lang },
    /// Hands free is over; what was said last is still to be written.
    Enough,
    File(PathBuf, Option<Lang>),
    /// Stop writing a recording.
    Stop,
    /// A choice was changed (a language, somebody's words): what is loaded is read again.
    Anew,
}

/// A recording's words: all of them, the same in lines with their times, its language, its length and how long it took.
pub type Written = (String, Vec<Line>, Lang, f64, Duration);

pub enum Told {
    /// With `false`, an hour that was said is not in the translation.
    Clip(Result<(String, bool), String>),
    /// One sentence of hands free, and the same in the other language when that was asked for.
    Said(String, Option<String>),
    /// Of which text, how much of it is done, and what there is so far; or that it cannot be done.
    Turned(u32, Option<(f32, String)>),
    /// Hands free has ended: it was asked to, or nobody spoke for a while.
    Over,
    /// How much is done, 0 to 1, and the words so far.
    Part(f32, String, Lang),
    /// All of it; or, with `false`, what there was when it was stopped.
    File(Result<Written, String>, bool),
}

pub fn start(models: PathBuf, tell: impl Fn(Told) + Send + 'static) -> Sender<Ask> {
    let (to, asked) = channel();
    std::thread::Builder::new().name("engine".into()).stack_size(8 << 20).spawn(move || run(&models, &asked, &tell)).expect("a thread");
    to
}

fn run(models: &Path, asked: &Receiver<Ask>, tell: &dyn Fn(Told)) {
    let (mut held, mut free): (Option<Engine>, Option<Free>) = (None, None);
    loop {
        let a = match &held {
            None => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(_) => asked.recv_timeout(Duration::from_secs(20)),
        };
        match a {
            Err(RecvTimeoutError::Timeout) | Ok(Ask::Anew) => held = None,
            Err(_) => return,
            Ok(Ask::Stop) => {}
            Ok(Ask::File(f, l)) => {
                if file(held.get_or_insert_with(|| Engine::new(models)), &mut free, &f, l, asked, tell) {
                    held = None;
                }
            }
            Ok(a) => said(held.get_or_insert_with(|| Engine::new(models)), &mut free, a, tell),
        }
    }
}

/// What comes from the microphone; it goes before a recording that is being written.
fn said(e: &Engine, free: &mut Option<Free>, a: Ask, tell: &dyn Fn(Told)) {
    match a {
        Ask::Wake(lang, turn) => e.wake(lang, turn),
        Ask::Heard(l, t) => {
            if let Some(f) = free {
                (f.lang, f.to) = (l, t.filter(|_| f.to.is_some()));
            }
        }
        Ask::Clip(pcm, l, turn) => tell(Told::Clip(e.clip(&floats(&pcm), l).and_then(|parts| written(e, &parts, turn)))),
        Ask::Free { lang, to, patience } => *free = Some(Free { lang, to, patience: patience * SECOND, pcm: Vec::new(), looked: 0, still: 0 }),
        Ask::Turn { id, text, from, to } => {
            let r = e.turner().and_then(|t| t.turn_by_part(id, &text, from, to, &|d, s| tell(Told::Turned(id, Some((d, s.into()))))));
            tell(Told::Turned(id, r.map(|s| (1.0, s))));
        }
        Ask::More(pcm) => {
            if let Some(f) = free {
                f.pcm.extend(floats(&pcm));
                if !f.look(e, tell) {
                    *free = None;
                    tell(Told::Over);
                }
            }
        }
        Ask::Enough => {
            if let Some(mut f) = free.take() {
                f.write(e, tell);
                tell(Told::Over);
            }
        }
        _ => {}
    }
}

/// What was said, one stretch after another; all of it in the language `to` when there is one. And whether every
/// hour is still there.
fn written(e: &Engine, parts: &[(String, Lang)], to: Option<Lang>) -> Result<(String, bool), String> {
    let (mut out, mut sure) = (Vec::new(), true);
    for (s, l) in parts {
        if let Some(to) = to {
            let (s, whole) = e.turner().and_then(|t| t.turn(s, *l, to)).ok_or("no translation")?;
            sure &= whole;
            out.push(s);
        } else {
            out.push(s.clone());
        }
    }
    Ok((out.join(" "), sure))
}

fn floats(pcm: &[i16]) -> Vec<f32> {
    pcm.iter().map(|&v| v as f32 / 32768.0).collect()
}

/// Hands free: the sound since the last sentence that was written.
struct Free {
    lang: Option<Lang>,
    to: Option<Lang>,
    patience: usize,
    pcm: Vec<f32>,
    /// How much of it there was when it was last looked at.
    looked: usize,
    /// How long nobody has spoken, in samples.
    still: usize,
}

const SECOND: usize = 16_000;
/// So long a silence ends a sentence: the breath inside one is shorter.
const REST: usize = SECOND * 11 / 10;
/// Longer than this without a rest, it is written up to the last breath.
const LONGEST: usize = SECOND * 25;

impl Free {
    /// Is a sentence finished? False when nobody has spoken for a while.
    fn look(&mut self, e: &Engine, tell: &dyn Fn(Told)) -> bool {
        if self.pcm.len() < self.looked + SECOND * 3 / 10 {
            return true;
        }
        let new = self.pcm.len() - self.looked;
        let said = e.speech(&self.pcm);
        self.looked = self.pcm.len();
        match said.last() {
            None => {
                self.still += new;
                // Half a second is kept, for the beginning of the next word.
                self.pcm.drain(..self.pcm.len().saturating_sub(SECOND / 2));
                self.looked = self.pcm.len();
            }
            Some(&(_, end)) if self.pcm.len() - end >= REST => {
                self.still = self.pcm.len() - end;
                self.write(e, tell);
            }
            Some(_) => {
                self.still = 0;
                if self.pcm.len() > LONGEST {
                    // The longest breath in its second half.
                    let cut = said.windows(2).filter(|w| w[0].1 > LONGEST / 2).max_by_key(|w| w[1].0 - w[0].1).map_or(self.pcm.len(), |w| (w[0].1 + w[1].0) / 2);
                    let rest = self.pcm.split_off(cut);
                    self.write(e, tell);
                    self.pcm = rest;
                }
            }
        }
        self.still < self.patience
    }

    fn write(&mut self, e: &Engine, tell: &dyn Fn(Told)) {
        let pcm = std::mem::take(&mut self.pcm);
        self.looked = 0;
        if pcm.len() > SECOND * 3 / 10 && !e.speech(&pcm).is_empty() {
            if let Ok(parts) = e.clip(&pcm, self.lang) {
                if let Ok((s, _)) = written(e, &parts, None) {
                    if !s.is_empty() {
                        let other = self.to.and_then(|_| written(e, &parts, self.to).ok()).map(|w| w.0);
                        tell(Told::Said(s, other));
                    }
                }
            }
        }
    }
}

/// A recording, a few seconds at each step, so that something dictated meanwhile goes in between.
/// True: a choice was changed meanwhile.
fn file(e: &Engine, free: &mut Option<Free>, path: &Path, lang: Option<Lang>, asked: &Receiver<Ask>, tell: &dyn Fn(Told)) -> bool {
    let mut anew = false;
    let began = Instant::now();
    let mut waiting = Vec::new();
    let r = (|| -> Result<(Written, bool), String> {
        let mut sound = Sound::open(path)?;
        let (mut left, mut over, mut count, mut told): (Vec<f32>, _, _, Option<Instant>) = (Vec::new(), false, 0usize, None);
        // Its language is asked of its first minute.
        while lang.is_none() && !over && left.len() < 12 * BIT {
            match sound.next()? {
                Some(p) => left.extend(p),
                None => over = true,
            }
        }
        let lang = lang.unwrap_or_else(|| e.spoken(&left));
        let mut paper = e.paper(lang)?;
        let done = |(text, lines): (String, Vec<Line>), count: usize| (text, lines, lang, count as f64 / SECOND as f64, began.elapsed());
        loop {
            while !over && left.len() < BIT {
                match sound.next()? {
                    Some(p) => left.extend(p),
                    None => over = true,
                }
            }
            while let Ok(a) = asked.try_recv() {
                match a {
                    Ask::Stop => return Ok((done((paper.now().into(), paper.lines()), count), false)),
                    Ask::Anew => anew = true,
                    Ask::File(..) => waiting.push(a),
                    a => said(e, free, a, tell),
                }
            }
            let n = left.len().min(BIT);
            if n == 0 {
                return Ok((done(paper.end(), count), true));
            }
            paper.push(&left[..n]);
            left.drain(..n);
            count += n;
            if told.is_none_or(|t| t.elapsed() > Duration::from_millis(500)) {
                told = Some(Instant::now());
                let done = if sound.length > 0.0 { (count as f64 / SECOND as f64 / sound.length).min(0.99) } else { 0.0 };
                tell(Told::Part(done as f32, paper.now().into(), lang));
            }
        }
    })();
    tell(match r {
        Ok((w, whole)) => Told::File(Ok(w), whole),
        Err(e) => Told::File(Err(e), true),
    });
    for a in waiting {
        if let Ask::File(f, l) = a {
            anew |= file(e, free, &f, l, asked, tell);
        }
    }
    anew
}
