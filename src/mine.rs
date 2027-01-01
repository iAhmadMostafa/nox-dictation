//! «My words»: names and terms somebody uses, one on a line. The engine is told to expect them, and what it then heard almost
//! right is written as they wrote it. «فارماكولوجي = Pharmacology» writes the second when the first is heard.

/// The engine leans to these words this much. Measured on 24 sentences: at 2 it mended six terms and harmed nothing; from 4 on
/// it began to hear the words where nobody had said them.
pub const LEAN: f32 = 2.0;
const MOST: usize = 200;

#[derive(Clone, Default, Debug)]
pub struct Mine {
    words: Vec<Word>,
    /// Only what is the very same: nobody chose these words.
    exact: bool,
}

#[derive(Clone, Debug)]
struct Word {
    /// As it is heard, and as it is written.
    heard: String,
    written: String,
    /// The first, with its spelling evened out and without spaces.
    even: Vec<char>,
    parts: usize,
}

fn is_arabic(c: char) -> bool {
    ('\u{0600}'..='\u{06FF}').contains(&c)
}

fn even(s: &str) -> Vec<char> {
    s.chars()
        .filter(|c| c.is_alphanumeric() && !('\u{064B}'..='\u{0652}').contains(c) && *c != '\u{0640}')
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'أ' | 'إ' | 'آ' => 'ا',
            'ة' => 'ه',
            'ى' => 'ي',
            c => c,
        })
        .collect()
}

/// How many letters differ; past `most` it does not matter by how many.
fn apart(a: &[char], b: &[char], most: usize) -> usize {
    if a.len().abs_diff(b.len()) > most {
        return most + 1;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let cost = (corner + (x != y) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            corner = std::mem::replace(&mut row[j + 1], cost);
        }
    }
    row[b.len()]
}

const BEFORE: [&str; 11] = ["", "ال", "وال", "بال", "فال", "كال", "لل", "و", "ب", "ل", "ف"];

impl Mine {
    pub fn read(text: &str) -> Mine {
        Mine::all(&text.lines().filter(|l| !l.trim().is_empty()).take(MOST).collect::<Vec<_>>().join("\n"))
    }

    /// Words that come with the program.
    pub fn terms(text: &str) -> Mine {
        Mine { exact: true, ..Mine::all(text) }
    }

    fn all(text: &str) -> Mine {
        let mut words = Vec::new();
        for l in text.lines() {
            let (heard, written) = l.split_once('=').map_or((l, l), |(a, b)| (a, b));
            let (heard, written) = (heard.trim(), written.trim());
            let e = even(heard);
            if e.len() >= 2 && !written.is_empty() {
                words.push(Word { heard: heard.into(), written: written.into(), even: e, parts: heard.split_whitespace().count() });
            }
        }
        // The longest first: «organic chemistry» before «chemistry».
        words.sort_by_key(|w| std::cmp::Reverse(w.even.len()));
        Mine { words, exact: false }
    }

    /// What the engine is told to expect: Arabic words for its Arabic, Latin ones for the rest.
    pub fn expected(&self, arabic: bool) -> Vec<&str> {
        let mut v: Vec<&str> = self.words.iter().flat_map(|w| [w.heard.as_str(), w.written.as_str()]).filter(|s| s.chars().any(is_arabic) == arabic).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// The same for words that have their times; what `first` has its own writing for is left to it.
    pub fn mend_words(&self, all: Vec<tinyasr::Word>, first: &Mine) -> Vec<tinyasr::Word> {
        let mut out: Vec<tinyasr::Word> = Vec::with_capacity(all.len());
        let (pairs, evens): (Vec<(&str, &str)>, Vec<Vec<char>>) = all.iter().map(|w| (("", w.text.as_str()), even(&w.text))).unzip();
        let mut i = 0;
        while i < all.len() {
            let n = self.at(&pairs, &evens, i).map_or(0, |a| a.0);
            let text = all[i..i + n].iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
            if n == 0 || first.mend(&text) != text {
                out.push(all[i].clone());
                i += 1;
            } else {
                out.push(tinyasr::Word { text: self.mend(&text), end: all[i + n - 1].end, ..all[i].clone() });
                i += n;
            }
        }
        out
    }

    /// The same words, with these written as they were asked for.
    pub fn mend(&self, text: &str) -> String {
        if self.words.is_empty() {
            return text.into();
        }
        // Words and what lies between them, kept apart so that lines and spaces stay as they are.
        let mut all: Vec<(&str, &str)> = Vec::new();
        let mut rest = text;
        while !rest.is_empty() {
            let gap = rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len());
            let end = rest[gap..].find(char::is_whitespace).map_or(rest.len(), |e| gap + e);
            all.push((&rest[..gap], &rest[gap..end]));
            rest = &rest[end..];
        }
        let evens: Vec<Vec<char>> = all.iter().map(|w| even(w.1)).collect();
        let (mut out, mut i) = (String::with_capacity(text.len()), 0);
        while i < all.len() {
            out.push_str(all[i].0);
            match self.at(&all, &evens, i) {
                Some((n, before, written)) => {
                    let (first, last) = (all[i].1, all[i + n - 1].1);
                    out.extend(first.chars().take_while(|c| !c.is_alphanumeric()));
                    out.push_str(before);
                    // «ال Pharmacology»: two scripts are not joined.
                    if !before.is_empty() && !written.starts_with(is_arabic) {
                        out.push(' ');
                    }
                    out.push_str(written);
                    let tail: String = last.chars().rev().take_while(|c| !c.is_alphanumeric()).collect();
                    out.extend(tail.chars().rev());
                    i += n;
                }
                None => {
                    out.push_str(all[i].1);
                    i += 1;
                }
            }
        }
        out
    }

    /// Does one of them begin here? Over how many words, after which letters, and how it is written.
    fn at(&self, all: &[(&str, &str)], evens: &[Vec<char>], i: usize) -> Option<(usize, &'static str, &str)> {
        // By how far it is off, so that the word itself wins over one that is only like it.
        let mut best: Option<(usize, (usize, &'static str, &str))> = None;
        for w in &self.words {
            // A long word may be off by a letter in seven; a short one must be the same.
            let most = if self.exact { 0 } else { w.even.len() / 7 };
            let widths = if most == 0 && !self.exact || w.parts == 1 && self.exact { w.parts..=w.parts } else { w.parts.saturating_sub(1).max(1)..=w.parts + 1 };
            for n in widths {
                if i + n > all.len() || all[i + 1..i + n].iter().any(|a| a.0.contains('\n')) {
                    continue;
                }
                // A sentence's end inside it: these are two things.
                if all[i..i + n - 1].iter().any(|a| a.1.ends_with(['.', '،', ',', '؟', '?', '!'])) {
                    continue;
                }
                let has: Vec<char> = evens[i..i + n].concat();
                for b in BEFORE {
                    let bn = b.chars().count();
                    if !has.iter().copied().take(bn).eq(b.chars()) || has.len() < bn {
                        continue;
                    }
                    // «بديلي» is its own word, not «ب daily».
                    if self.exact && bn == 1 && crate::mix::known(&has.iter().collect::<String>(), 0) {
                        continue;
                    }
                    let d = apart(&has[bn..], &w.even, most);
                    if d <= most && best.is_none_or(|x| d < x.0) {
                        best = Some((d, (n, b, &w.written)));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m() -> Mine {
        Mine::read("فارماكولوجي = Pharmacology\nبايوكيمستري\nأورجانيك كيمستري = Organic Chemistry\n\n = x\nكلينيكال فارماسي\nنوكس = NOX\n")
    }

    #[test]
    fn heard_almost_right_is_written_right() {
        for (a, b) in [
            ("محاضرة 3 فرماكولوجي.", "محاضرة 3 Pharmacology."),
            ("بايوكي مستري.", "بايوكيمستري."),
            ("عندي أورجاني كيموستري، بكرة", "عندي Organic Chemistry، بكرة"),
            ("كلينيكا الفرماسي.", "كلينيكال فارماسي."),
            ("في الفارماكولوجي والبايوكيمستري", "في ال Pharmacology والبايوكيمستري"),
            ("افتح نوكس", "افتح NOX"),
        ] {
            assert_eq!(m().mend(a), b);
        }
    }

    #[test]
    fn everything_else_stays_as_it_was() {
        for s in ["إن كنت عايز أقول كأن المحاضرة بكرة تأجلت للساعة عشرة الصبح.", "سطر\r\n\r\nوسطر  تاني ", "نوكيا", "", "فارما. كولوجي"] {
            assert_eq!(m().mend(s), s);
        }
        assert_eq!(Mine::read("").mend("زي ما هو"), "زي ما هو");
    }

    #[test]
    fn each_script_is_expected_where_it_belongs() {
        assert!(m().expected(true).contains(&"فارماكولوجي") && !m().expected(true).contains(&"NOX"));
        assert_eq!(m().expected(false), ["NOX", "Organic Chemistry", "Pharmacology"]);
    }
}
