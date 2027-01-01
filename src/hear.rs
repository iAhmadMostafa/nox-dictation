//! Speech to words: TinyASR, its models read from the disk only while somebody speaks, and let go soon after.

use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use crate::kept;
use crate::mine::{LEAN, Mine};
use crate::mix;
use crate::tongues::{self, ARABIC, ENGLISH, Lang, PACKS};
use crate::turn::Turner;
use tinyasr::{Models, Transcription, Word, lid};

/// Five seconds, the step a recording is read in.
pub const BIT: usize = 5 * 16_000;

/// A rest between two stretches, and the least speech a language is told from.
const GAP: usize = 16_000 * 4 / 10;
const TELLS: usize = 16_000 * 12 / 10;

pub struct Engine {
    dir: PathBuf,
    models: Vec<OnceCell<Models>>,
    which: OnceCell<Option<lid::Model>>,
    turner: OnceCell<Option<Turner>>,
    apart: Vec<&'static str>,
    mine: Mine,
    terms: Mine,
    /// English words inside Arabic are looked for.
    mixed: bool,
}

impl Engine {
    pub fn new(dir: &Path) -> Engine {
        let models = PACKS.iter().map(|_| OnceCell::new()).collect();
        Engine { dir: dir.into(), models, which: OnceCell::new(), turner: OnceCell::new(), apart: tongues::told_apart(dir), mine: Mine::read(&kept::words()), terms: Mine::terms(if kept::mixed() { mix::TERMS } else { "" }), mixed: kept::mixed() }
    }

    /// Each language is loaded the first time it is spoken.
    pub fn load(&self, lang: Lang) -> Result<&Models, &'static str> {
        let slot = &self.models[lang.it().pack];
        if slot.get().is_none() {
            let file = tongues::file(&self.dir, lang.it().pack);
            ahead(&file);
            let mut m = Models::load_file(file, self.dir.join("silero_vad.onnx"))?;
            m.set_threads(threads());
            // Paragraphs in what is long. Without its file, only the speaker's own silences make them.
            let _ = m.set_para_file(Some(&self.dir.join("tinypar.tpar")));
            let _ = slot.set(m);
        }
        slot.get().ok_or("not loaded")
    }

    fn which(&self) -> Option<&lid::Model> {
        self.which
            .get_or_init(|| {
                let mut m = lid::Model::from_bytes(&std::fs::read(self.dir.join("tinylid.bin")).ok()?).ok()?;
                m.set_vad(&std::fs::read(self.dir.join("silero_vad.onnx")).ok()?).ok()?;
                m.set_threads(threads());
                Some(m)
            })
            .as_ref()
    }

    /// Which language? Arabic and English are weighed against each other, however unsure both are: a short sentence, or one said
    /// with an accent, leaves most of the weight to languages nobody speaks here. Measured on 35 Arabs speaking English, 1.5 to
    /// 8 seconds each: 95 of 101 told rightly (67 when it had to be surer), and one of 59 Arabic clips from six countries wrong.
    pub fn spoken(&self, pcm: &[f32]) -> Lang {
        let Some(m) = self.which() else { return ARABIC };
        let speech = m.speech(pcm).filter(|s| !s.is_empty());
        let p = m.predict_parallel(speech.as_deref().unwrap_or(pcm), lid::Mode::Fast);
        let of = |code: &str| m.languages().iter().zip(&p).filter(|l| l.0.split('-').next() == Some(code)).map(|l| *l.1).sum::<f32>();
        // One that was brought later only when it is clearly that.
        let other = self.apart.iter().skip(2).map(|c| (*c, of(c))).max_by(|a, b| a.1.total_cmp(&b.1));
        let (ar, en) = (of("ar"), of("en"));
        match other {
            Some((c, sure)) if sure >= 0.5 && sure > ar.max(en) => Lang::of(c).unwrap_or(ARABIC),
            // Arabic full of English words sounds like English: then the words tell.
            _ if en >= 2.0 * ar && en >= 0.02 && !(self.mixed && ar >= 0.01 * en && self.arabic(pcm)) => ENGLISH,
            _ => ARABIC,
        }
    }

    /// Are the words Arabic, as the Arabic model hears them?
    fn arabic(&self, pcm: &[f32]) -> bool {
        let heard = || -> Option<Vec<Word>> {
            let mut t = Transcription::new(self.load(ARABIC).ok()?, "ar-EG", 4).ok()?;
            t.push(&pcm[..pcm.len().min(15 * 16_000)]);
            t.finish();
            Some(std::iter::from_fn(|| t.next()).flatten().collect())
        };
        heard().is_some_and(|w| mix::is_arabic(&w))
    }

    /// Everything that will be wanted, side by side: read one after another from a slow disk, the first words waited.
    pub fn wake(&self, lang: Option<Lang>, turn: Option<Lang>) {
        let first = lang.unwrap_or(ARABIC);
        std::thread::scope(|s| {
            let t = (turn.is_some() && self.turner.get().is_none()).then(|| {
                let dir = self.dir.clone();
                s.spawn(move || Turner::load(&dir, threads()))
            });
            let _ = self.load(first);
            self.which();
            if let Some(t) = t {
                let _ = self.turner.set(t.join().ok().flatten());
            }
        });
        if let Some((t, to)) = self.turner.get().and_then(Option::as_ref).zip(turn).filter(|t| t.1 != first) {
            t.pair(first, to);
        }
    }

    /// What turns Arabic into English; nothing when it was never brought.
    pub fn turner(&self) -> Option<&Turner> {
        self.turner.get_or_init(|| Turner::load(&self.dir, threads())).as_ref()
    }

    /// Where somebody speaks in it: from, to.
    pub fn speech(&self, pcm: &[f32]) -> Vec<(usize, usize)> {
        self.which().and_then(|m| m.speech_ranges(pcm)).unwrap_or_default()
    }

    /// Arabic, then English, then Arabic: which stretches are in which. One stretch when it is all in one language, so that nothing
    /// said in one language is ever cut.
    fn stretches(&self, pcm: &[f32]) -> Vec<(usize, usize, Lang)> {
        let whole = |l| vec![(0, pcm.len(), l)];
        // What is said between two rests; what is too short to tell a language from goes with the one before it.
        let mut parts: Vec<(usize, usize)> = Vec::new();
        for (from, to) in self.speech(pcm) {
            match parts.last_mut() {
                Some(p) if from - p.1 < GAP || to - from < TELLS || p.1 - p.0 < TELLS => p.1 = to,
                _ => parts.push((from, to)),
            }
        }
        if parts.len() < 2 {
            return whole(self.spoken(pcm));
        }
        let mut all: Vec<(usize, usize, Lang)> = Vec::new();
        for (from, to) in parts {
            let l = self.spoken(&pcm[from..to]);
            match all.last_mut() {
                Some(p) if p.2 == l => p.1 = to,
                _ => all.push((from, to, l)),
            }
        }
        if let [one] = all[..] {
            return whole(one.2);
        }
        // Cut in the middle of each rest, so that no word loses its end.
        let cuts: Vec<usize> = all.windows(2).map(|w| (w[0].1 + w[1].0) / 2).collect();
        let n = all.len();
        all.iter().enumerate().map(|(i, p)| (if i == 0 { 0 } else { cuts[i - 1] }, if i + 1 == n { pcm.len() } else { cuts[i] }, p.2)).collect()
    }

    /// Something short, said just now, in each language it was said in. Each stretch whole, at once: given in parts, the engine
    /// can lose the first word.
    pub fn clip(&self, pcm: &[f32], lang: Option<Lang>) -> Result<Vec<(String, Lang)>, String> {
        let parts = lang.map_or_else(|| self.stretches(pcm), |l| vec![(0, pcm.len(), l)]);
        let mut all = Vec::new();
        for (from, to, l) in parts {
            let mut p = self.paper(l)?;
            p.push(&pcm[from..to]);
            let s = p.end().0.trim().to_string();
            if !s.is_empty() {
                all.push((s, l));
            }
        }
        Ok(all)
    }

    /// These words, heard by the English model.
    fn again(&self, pcm: &[f32], gone: usize, words: &[Word]) -> Option<Vec<Word>> {
        const BEFORE: usize = 3200;
        let at = |s: f32| ((s.max(0.0) * 16_000.0) as usize).saturating_sub(gone).min(pcm.len());
        let (from, to) = (at(words[0].start - 0.1), at(words[words.len() - 1].end + 0.1));
        let mut cut = vec![0.0; BEFORE];
        cut.extend_from_slice(&pcm[from..to]);
        cut.extend([0.0; 4800]);
        let mut t = Transcription::new(self.load(ENGLISH).ok()?, ENGLISH.it().code, 4).ok()?;
        t.push(&cut);
        t.finish();
        let late = (gone + from) as f32 / 16_000.0 - BEFORE as f32 / 16_000.0;
        let mut all = Vec::new();
        while let Some(w) = t.next() {
            all.extend(w.into_iter().filter(|w| !w.text.trim().is_empty()).map(|w| Word { start: w.start + late, end: w.end + late, ..w }));
        }
        if std::env::var_os("NOX_MIX").is_some() {
            let s = |w: &[Word]| w.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
            eprintln!("    [{}] -> [{}]", s(words), s(&all));
        }
        Some(all)
    }

    pub fn paper(&self, lang: Lang) -> Result<Paper<'_>, String> {
        let mut t = Transcription::new(self.load(lang)?, if lang == ARABIC { "ar-EG" } else { lang.it().code }, 4)?;
        t.set_context_phrases(&self.mine.expected(lang == ARABIC), LEAN);
        let other = (self.mixed && lang == ARABIC && tongues::file(&self.dir, ENGLISH.it().pack).exists()).then_some(self);
        Ok(Paper { t, mine: &self.mine, other, pcm: Vec::new(), gone: 0, text: String::new(), end: 0.0, run: 0, lines: Vec::new() })
    }
}

/// Reads a file through once, in large steps, so that Windows has it at hand. The engine reads its model in thousands of small
/// steps, to hold little of it at a time: from a turning disk that took up to 19 seconds the first time (measured).
pub fn ahead(file: &Path) {
    use std::io::Read;
    if let Ok(mut f) = std::fs::File::open(file) {
        let mut b = vec![0u8; 4 << 20];
        while f.read(&mut b).is_ok_and(|n| n > 0) {}
    }
}

/// Half of what the computer has, four at most: more is no faster, and the rest stays for the person's own work.
fn threads() -> usize {
    (std::thread::available_parallelism().map_or(2, |n| n.get()) / 2).clamp(1, 4)
}

/// Words that are on the screen together, in a file of subtitles.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub from: f32,
    pub to: f32,
    pub text: String,
}

/// The words of one recording, as they come.
pub struct Paper<'m> {
    t: Transcription<'m>,
    mine: &'m Mine,
    /// Who hears the English inside Arabic, and the sound it is heard in: how much of it was let go, and the rest.
    other: Option<&'m Engine>,
    gone: usize,
    pcm: Vec<f32>,
    text: String,
    end: f32,
    run: usize,
    lines: Vec<Line>,
}

impl Paper<'_> {
    pub fn push(&mut self, pcm: &[f32]) {
        if self.other.is_some() {
            self.pcm.extend_from_slice(pcm);
        }
        self.t.push(pcm);
        self.drain();
    }

    /// The words so far.
    pub fn now(&self) -> &str {
        &self.text
    }

    pub fn lines(&self) -> Vec<Line> {
        let mut all: Vec<Line> = Vec::new();
        for l in &self.lines {
            match all.last_mut() {
                // A word or two left over from the line before go back to it.
                Some(p) if l.to - l.from < 1.2 && l.from - p.to < 0.8 && l.to - p.from < 8.0 && !p.text.ends_with(['.', '؟', '?', '!']) => {
                    p.text = format!("{} {}", p.text, l.text);
                    p.to = l.to;
                }
                _ => all.push(l.clone()),
            }
        }
        all.iter_mut().for_each(|l| l.text = self.mine.mend(&l.text));
        all
    }

    pub fn end(mut self) -> (String, Vec<Line>) {
        self.t.finish();
        self.drain();
        let l = self.lines();
        (self.text, l)
    }

    /// The same words, with the English among them written as English.
    fn mixed(&mut self, words: Vec<Word>) -> Vec<Word> {
        let Some(e) = self.other else { return words };
        let (mut out, mut at) = (Vec::with_capacity(words.len()), 0);
        // What is among the terms needs no second hearing.
        for (from, to) in mix::stretches(&words, |w| e.terms.mend(w) != w) {
            let these = &words[from..to];
            let text = these.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
            // What somebody asked to be written in one way is written so.
            if self.mine.mend(&text) != text {
                continue;
            }
            out.extend_from_slice(&words[at..from]);
            at = to;
            let first = e.again(&self.pcm, self.gone, these).map_or_else(|| these.to_vec(), |en| mix::joined(these, &en));
            // What is still strange, alone: beside others the model may have run two words together.
            for w in first {
                match (to - from > 1 && mix::strange(&w.text)).then(|| e.again(&self.pcm, self.gone, std::slice::from_ref(&w))).flatten() {
                    Some(en) => out.extend(mix::joined(&[w], &en)),
                    None => out.push(w),
                }
            }
        }
        out.extend_from_slice(&words[at..]);
        let mine = |w: &str| self.mine.mend(w) != w;
        let out = mix::rest(e.terms.mend_words(mix::whole(out, mine), self.mine), mine);
        // What comes next may begin a little before the last word's end.
        if let Some(w) = out.last() {
            let n = ((w.end - 1.0).max(0.0) * 16_000.0) as usize;
            let n = n.saturating_sub(self.gone).min(self.pcm.len());
            self.pcm.drain(..n);
            self.gone += n;
        }
        out
    }

    /// A new paragraph where the engine asks for one, or where the speaker was silent for more than two seconds after a whole
    /// sentence, or after a long one.
    fn drain(&mut self) {
        while let Some(words) = self.t.next() {
            let words = self.mixed(words);
            let mut piece = String::new();
            for w in words {
                let before = if piece.is_empty() { &self.text } else { &piece };
                let (none, fresh, whole) = (before.is_empty(), before.ends_with('\n'), before.ends_with(['.', '؟', '?', '!', '。', '।']));
                if w.text.trim().is_empty() {
                    if !none && !fresh {
                        piece.push_str(if w.text.contains("\n\n") { "\r\n\r\n" } else { "\r\n" });
                        self.run = 0;
                    }
                    continue;
                }
                if !none && !fresh {
                    if whole && (w.start - self.end > 2.0 || self.run > 500) {
                        piece.push_str("\r\n\r\n");
                        self.run = 0;
                    } else if !w.join {
                        piece.push(' ');
                    }
                }
                self.run += w.text.chars().count() + 1;
                piece.push_str(&w.text);
                match self.lines.last_mut() {
                    // Two short lines of a screen at most, for as long as they can be read.
                    Some(l) if !whole && w.start - l.to < 0.8 && w.end - l.from < 6.0 && l.text.chars().count() + w.text.chars().count() < 72 => {
                        if !w.join {
                            l.text.push(' ');
                        }
                        l.text.push_str(&w.text);
                        l.to = w.end;
                    }
                    _ => self.lines.push(Line { from: w.start, to: w.end, text: w.text.clone() }),
                }
                self.end = w.end;
            }
            self.text += &self.mine.mend(&piece);
        }
    }
}

/// A file of subtitles, as every player reads it.
pub fn subtitles(lines: &[Line]) -> String {
    let at = |t: f32| {
        let ms = (t.max(0.0) as f64 * 1000.0).round() as u64;
        format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
    };
    let mut o = String::new();
    for (i, l) in lines.iter().enumerate() {
        // Long enough to be read, and gone before the next.
        let to = l.to.max(l.from + 1.0).min(lines.get(i + 1).map_or(f32::MAX, |n| n.from.max(l.from + 0.1)));
        o += &format!("{}\r\n{} --> {}\r\n{}\r\n\r\n", i + 1, at(l.from), at(to), l.text);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtitles_as_players_read_them() {
        let l = |from, to, text: &str| Line { from, to, text: text.into() };
        assert_eq!(subtitles(&[l(0.5, 0.7, "أهلًا"), l(1.2, 3.0, "بيك"), l(3661.25, 3664.0, "x")]), "1\r\n00:00:00,500 --> 00:00:01,200\r\nأهلًا\r\n\r\n2\r\n00:00:01,200 --> 00:00:03,000\r\nبيك\r\n\r\n3\r\n01:01:01,250 --> 01:01:04,000\r\nx\r\n\r\n");
    }
}
