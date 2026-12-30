//! Speech to words: TinyASR, its models read from the disk only while somebody speaks, and let go soon after.

use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use tinyasr::{Models, Transcription, lid};

/// Five seconds, the step a recording is read in.
pub const BIT: usize = 5 * 16_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Ar,
    En,
}

pub struct Engine {
    dir: PathBuf,
    ar: OnceCell<Models>,
    en: OnceCell<Models>,
    which: OnceCell<Option<lid::Model>>,
}

impl Engine {
    pub fn new(dir: &Path) -> Engine {
        Engine { dir: dir.into(), ar: OnceCell::new(), en: OnceCell::new(), which: OnceCell::new() }
    }

    /// Each language is loaded the first time it is spoken.
    pub fn load(&self, lang: Lang) -> Result<&Models, &'static str> {
        let (slot, file) = match lang {
            Lang::Ar => (&self.ar, "ar.tzf"),
            Lang::En => (&self.en, "en-ru-uk.tzf"),
        };
        if slot.get().is_none() {
            ahead(&self.dir.join(file));
            let mut m = Models::load_file(self.dir.join(file), self.dir.join("silero_vad.onnx"))?;
            m.set_threads(threads());
            let _ = slot.set(m);
        }
        slot.get().ok_or("not loaded")
    }

    /// Arabic or English? English only when it is clearly that: Arabic full of English terms is Arabic, and its model writes
    /// them. Measured: English speech 0.35 and more, an English term said among Arabic 0.04 and less.
    pub fn spoken(&self, pcm: &[f32]) -> Lang {
        let which = self.which.get_or_init(|| {
            let mut m = lid::Model::from_bytes(&std::fs::read(self.dir.join("tinylid.bin")).ok()?).ok()?;
            m.set_vad(&std::fs::read(self.dir.join("silero_vad.onnx")).ok()?).ok()?;
            m.set_threads(threads());
            Some(m)
        });
        match which.as_ref().and_then(|m| m.detect(pcm, &["ar", "en"])) {
            Some((code, sure)) if code == "en" && sure >= 0.2 => Lang::En,
            _ => Lang::Ar,
        }
    }

    /// Something short, said just now. Whole, at once: given in parts, the engine can lose the first word.
    pub fn clip(&self, pcm: &[f32], lang: Option<Lang>) -> Result<(String, Lang), String> {
        let lang = lang.unwrap_or_else(|| self.spoken(pcm));
        let mut p = Paper::new(self.load(lang)?, lang)?;
        p.push(pcm);
        Ok((p.end(), lang))
    }
}

/// Reads a file through once, in large steps, so that Windows has it at hand. The engine reads its model in thousands of small
/// steps, to hold little of it at a time: from a turning disk that took up to 19 seconds the first time (measured).
fn ahead(file: &Path) {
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

/// The words of one recording, as they come.
pub struct Paper<'m> {
    t: Transcription<'m>,
    pub text: String,
    end: f32,
    run: usize,
}

impl<'m> Paper<'m> {
    pub fn new(m: &'m Models, lang: Lang) -> Result<Paper<'m>, String> {
        let t = Transcription::new(m, if lang == Lang::En { "en" } else { "ar-EG" }, 4)?;
        Ok(Paper { t, text: String::new(), end: 0.0, run: 0 })
    }

    pub fn push(&mut self, pcm: &[f32]) {
        self.t.push(pcm);
        self.drain();
    }

    pub fn end(mut self) -> String {
        self.t.finish();
        self.drain();
        self.text
    }

    /// A new paragraph where the speaker was silent for more than two seconds after a whole sentence, or after a long one.
    fn drain(&mut self) {
        while let Some(words) = self.t.next() {
            for w in words {
                if !self.text.is_empty() {
                    let whole = self.text.ends_with(['.', '؟', '?', '!']);
                    if whole && (w.start - self.end > 2.0 || self.run > 500) {
                        self.text.push_str("\r\n\r\n");
                        self.run = 0;
                    } else if !w.join {
                        self.text.push(' ');
                    }
                }
                self.run += w.text.chars().count() + 1;
                self.text.push_str(&w.text);
                self.end = w.end;
            }
        }
    }
}
