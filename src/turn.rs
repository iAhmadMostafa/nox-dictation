//! Arabic said, English written: TinyTranslate, on this computer. Its five files are brought once, when somebody asks for them.

use crate::{hear::ahead, plain, setup, tongues::folder, update::{self, Why, sha256}};
use std::path::Path;
use tinytranslate::{TranslateOptions, Translator};

#[rustfmt::skip]
const FILES: [(&str, u64, &str); 5] = [
    ("core", 25417297, "3c018c6c600e34404f85a8b31a82ffb93d2373e8672c84a063d5e667d8221d07"),
    ("ar", 3380796, "cc9a611be7574da3d8ea77ca47356e18e5be64ace3e485109c7b9d350c00bf50"),
    ("ar_in", 7006533, "b89ac1b625ec7430fa3131a6201799781b54f1763f7038e4132795b7c339b0d9"),
    ("en", 3379341, "86a555b72fd433fd9e113449ac5d7ba07de886238d8c4177b2783f7f8fbda34b"),
    ("en_out", 7479962, "ef7520183495692863a3308e9a60d87630ba10479b420b2e8e224f07fa6fc9a2"),
];
const FROM: &str = "/dkaraush/tinytranslate/7a5531ca12c0712394664dd7dc9f94d888c9a6c5/models/";

fn file(dir: &Path, name: &str) -> std::path::PathBuf {
    dir.join(format!("{name}.ttpack"))
}

pub fn size() -> u64 {
    FILES.iter().map(|f| f.1).sum()
}

pub fn here(dir: &Path) -> bool {
    FILES.iter().all(|f| file(dir, f.0).is_file())
}

/// What is already here and whole from a time it was cut short is not brought again.
pub fn bring(tell: impl Fn(f32)) -> Result<(), Why> {
    let (mut done, mut told) = (0u64, 0u64);
    for (name, size, hash) in FILES {
        let to = file(&folder(), name);
        if !to.is_file() {
            let mut b = Vec::with_capacity(size as usize);
            update::get("raw.githubusercontent.com", &format!("{FROM}{name}.ttpack.gz"), size, |c| {
                b.extend_from_slice(c);
                let now = done + b.len() as u64;
                if now - told > self::size() / 100 {
                    told = now;
                    tell(now as f32 / self::size() as f32);
                }
                true
            })?;
            if b.len() as u64 != size || sha256(&b) != hash {
                return Err(Why::Damaged);
            }
            setup::put(&to, &setup::gunzip(&b).map_err(|_| Why::Damaged)?).map_err(|_| Why::Damaged)?;
        }
        done += size;
    }
    Ok(())
}

pub fn send_away(dir: &Path) {
    for f in FILES {
        let _ = std::fs::remove_file(file(dir, f.0));
    }
}

pub struct Turner(Translator);

impl Turner {
    pub fn load(dir: &Path, threads: usize) -> Option<Turner> {
        let f = |n: &str| file(dir, n);
        FILES.iter().for_each(|n| ahead(&f(n.0)));
        let mut t = Translator::load_files(f("core"), f("ar"), f("ar_in"), f("en"), f("en_out")).ok()?;
        t.set_threads(threads);
        Some(Turner(t))
    }

    /// A long text, a line at a time, telling how far it is.
    pub fn turn_by_part(&self, arabic: &str, tell: &dyn Fn(f32, &str)) -> String {
        let (mut out, mut done, all) = (String::new(), 0, arabic.len().max(1));
        // Lines, and in a long line its sentences.
        for s in arabic.split_inclusive(['.', '؟', '?', '!', '\n']) {
            let end = s.trim_end_matches(['\r', '\n']);
            if end.chars().any(char::is_alphanumeric) {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push(' ');
                }
                out += &self.turn(end.trim()).0;
            }
            if s.ends_with('\n') {
                out += "\r\n";
            }
            done += s.len();
            tell(done as f32 / all as f32 * 0.99, &out);
        }
        out.trim_end().into()
    }

    /// In English; and whether every hour that was said is still there.
    pub fn turn(&self, arabic: &str) -> (String, bool) {
        let said = plain::plain(arabic);
        let mut out = String::new();
        // A sentence at a time, or a long one loses its end; the lines stay where they were.
        for (i, line) in said.lines().enumerate() {
            if i > 0 {
                out.push_str("\r\n");
            }
            let mut first = true;
            for s in line.split_inclusive(['.', '؟', '?', '!']).map(str::trim).filter(|s| s.chars().any(char::is_alphanumeric)) {
                if !first {
                    out.push(' ');
                }
                first = false;
                out += self.0.translate_with_options(s, TranslateOptions::default()).trim();
            }
        }
        let whole = plain::hours(&said) == plain::hours(&out);
        (out, whole)
    }
}
