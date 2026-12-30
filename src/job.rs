//! The engine's own thread. It is woken when somebody begins to speak and lets everything go after twenty idle seconds:
//! nothing heavy stays while nobody speaks.

use crate::hear::{BIT, Engine, Lang, Paper};
use crate::sound::Sound;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

pub enum Ask {
    Wake,
    Clip(Vec<i16>, Option<Lang>),
    File(PathBuf, Option<Lang>),
    Stop,
}

pub enum Told {
    Clip(Result<String, String>),
    /// How much is done, 0 to 1, and the words so far.
    Part(f32, String, Lang),
    /// All of it; or, with `false`, what there was when it was stopped.
    File(Result<(String, Lang, f64, Duration), String>, bool),
}

pub fn start(models: PathBuf, tell: impl Fn(Told) + Send + 'static) -> Sender<Ask> {
    let (to, asked) = channel();
    std::thread::Builder::new().name("engine".into()).stack_size(8 << 20).spawn(move || run(&models, &asked, &tell)).expect("a thread");
    to
}

fn run(models: &Path, asked: &Receiver<Ask>, tell: &dyn Fn(Told)) {
    let mut held: Option<Engine> = None;
    loop {
        let a = match &held {
            None => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(_) => asked.recv_timeout(Duration::from_secs(20)),
        };
        match a {
            Err(RecvTimeoutError::Timeout) => held = None,
            Err(_) => return,
            Ok(Ask::Stop) => {}
            Ok(a) => {
                let e = held.get_or_insert_with(|| Engine::new(models));
                match a {
                    Ask::Wake => drop(e.load(Lang::Ar)),
                    Ask::Clip(pcm, l) => tell(clip(e, &pcm, l)),
                    Ask::File(f, l) => file(e, &f, l, asked, tell),
                    Ask::Stop => {}
                }
            }
        }
    }
}

fn clip(e: &Engine, pcm: &[i16], lang: Option<Lang>) -> Told {
    let f: Vec<f32> = pcm.iter().map(|&v| v as f32 / 32768.0).collect();
    Told::Clip(e.clip(&f, lang).map(|r| r.0))
}

/// A recording, a few seconds at each step, so that something dictated meanwhile goes in between.
fn file(e: &Engine, path: &Path, lang: Option<Lang>, asked: &Receiver<Ask>, tell: &dyn Fn(Told)) {
    let began = Instant::now();
    let mut waiting = Vec::new();
    let r = (|| -> Result<(String, Lang, f64, bool), String> {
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
        let mut paper = Paper::new(e.load(lang)?, lang)?;
        loop {
            while !over && left.len() < BIT {
                match sound.next()? {
                    Some(p) => left.extend(p),
                    None => over = true,
                }
            }
            while let Ok(a) = asked.try_recv() {
                match a {
                    Ask::Clip(pcm, l) => tell(clip(e, &pcm, l)),
                    Ask::Stop => return Ok((paper.text, lang, count as f64 / 16000.0, false)),
                    Ask::File(..) => waiting.push(a),
                    Ask::Wake => {}
                }
            }
            let n = left.len().min(BIT);
            if n == 0 {
                return Ok((paper.end(), lang, count as f64 / 16000.0, true));
            }
            paper.push(&left[..n]);
            left.drain(..n);
            count += n;
            if told.is_none_or(|t| t.elapsed() > Duration::from_millis(500)) {
                told = Some(Instant::now());
                let done = if sound.length > 0.0 { (count as f64 / 16000.0 / sound.length).min(0.99) } else { 0.0 };
                tell(Told::Part(done as f32, paper.text.clone(), lang));
            }
        }
    })();
    tell(match r {
        Ok((t, l, s, whole)) => Told::File(Ok((t, l, s, began.elapsed())), whole),
        Err(e) => Told::File(Err(e), true),
    });
    for a in waiting {
        if let Ask::File(f, l) = a {
            file(e, &f, l, asked, tell);
        }
    }
}
