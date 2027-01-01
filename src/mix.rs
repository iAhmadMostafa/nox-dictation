//! English words inside Arabic speech. The Arabic model hears them well and writes them in Arabic letters: «سيستمز». A word that
//! is not known in Arabic is heard again, with its neighbours, by the English model; what it says is written only where it sounds
//! like what was written. Everything else stays.

use tinyasr::Word;

/// Arabic words of letters that an English word could be written in too, and English words: made by .bequite/tools/measure/bloom.py
/// from the word counts of OpenSubtitles.
static AR: &[u8] = include_bytes!("../assets/ar.bloom");
static COMMON: &[u8] = include_bytes!("../assets/common.bloom");
static EN: &[u8] = include_bytes!("../assets/en.bloom");

/// «The», joined to what is before it.
const THE: [&str; 6] = ["ال", "وال", "بال", "فال", "كال", "لل"];
const BEFORE: [&str; 12] = ["ال", "وال", "بال", "فال", "كال", "لل", "و", "ف", "ب", "ل", "ك", "ه"];

/// What is joined to an Arabic word's end: «مديرون», «كاتبات».
const AFTER: [&str; 12] = ["ات", "ون", "ين", "وا", "ها", "هم", "كم", "نا", "ني", "ته", "ك", "ه"];

fn holds(list: &[u8], w: &str) -> bool {
    let hash = |seed: u64| {
        let x = w.chars().fold(0xcbf2_9ce4_8422_2325u64 ^ seed, |x, c| (x ^ c as u64).wrapping_mul(0x100_0000_01b3));
        x ^ (x >> 32)
    };
    let (a, c, n) = (hash(0), hash(0x9E37_79B9_7F4A_7C15) | 1, list.len() as u64 * 8);
    (0..6).all(|i: u64| {
        let j = a.wrapping_add(i.wrapping_mul(c)) % n;
        list[(j / 8) as usize] >> (j % 8) & 1 == 1
    })
}

/// A word with its spelling evened out, without signs.
fn even(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() && !('\u{064B}'..='\u{0652}').contains(c) && *c != 'ـ')
        .map(|c| match c {
            'أ' | 'إ' | 'آ' => 'ا',
            'ة' => 'ه',
            'ى' | 'ئ' => 'ي',
            'ؤ' => 'و',
            c => c,
        })
        .collect()
}

/// Can it be nothing but Arabic?
fn arabic(w: &str) -> bool {
    w.contains(['ح', 'خ', 'ع', 'غ', 'ق', 'ص', 'ض', 'ط', 'ظ', 'ة', 'ء']) || w.chars().any(|c| !('\u{0621}'..='\u{064A}').contains(&c) && c.is_alphanumeric())
}

/// An everyday Arabic word: it is never anything else, and no English reaches over it.
pub fn surely(w: &str) -> bool {
    let e = even(w);
    arabic(w) || holds(COMMON, &e) || ["و", "ف"].iter().any(|b| e.strip_prefix(b).is_some_and(|r| r.chars().count() >= 2 && holds(COMMON, r)))
}

/// As it is, or after the letters that are joined to an Arabic word.
pub fn known(e: &str, most: usize) -> bool {
    holds(AR, e) || (most > 0 && BEFORE.iter().any(|b| e.strip_prefix(b).is_some_and(|r| r.chars().count() >= 3 && known(r, most - 1))))
}

/// Written in letters an English word may have, and not known as Arabic.
pub fn strange(w: &str) -> bool {
    let e = even(w);
    e.chars().count() >= 3
        && !arabic(w)
        && !known(&e, 2)
        && !AFTER.iter().any(|a| e.strip_suffix(a).is_some_and(|r| r.chars().count() >= 3 && known(r, 2)))
}

/// Is this Arabic with some English in it, and not English that was written in Arabic letters?
pub fn is_arabic(words: &[Word]) -> bool {
    let n = words.iter().filter(|w| !even(&w.text).is_empty()).count();
    let sure = words.iter().filter(|w| surely(&w.text)).count();
    sure >= 2 && sure * 5 >= n * 2
}

/// Which words to hear again: each stretch with a strange one in it, and up to three beside it that could be English too.
/// `told`: what it is in English is known already.
pub fn stretches(words: &[Word], told: impl Fn(&str) -> bool) -> Vec<(usize, usize)> {
    let could = |i: usize| !arabic(&words[i].text) && !even(&words[i].text).is_empty();
    let ends = |i: usize| words[i].text.ends_with(['.', '؟', '!', '?']);
    let open = |i: usize| !surely(&words[i].text) && !told(&words[i].text);
    let mut all: Vec<(usize, usize)> = Vec::new();
    for i in (0..words.len()).filter(|&i| strange(&words[i].text) && (!told(&words[i].text) || (i > 0 && open(i - 1)) || (i + 1 < words.len() && open(i + 1)))) {
        let (mut from, mut to) = (i, i + 1);
        while from > 0 && i - from < 3 && could(from - 1) && !ends(from - 1) {
            from -= 1;
        }
        while to < words.len() && to - i < 4 && could(to) && !ends(to - 1) {
            to += 1;
        }
        match all.last_mut() {
            Some(p) if from <= p.1 => p.1 = to.max(p.1),
            _ => all.push((from, to)),
        }
    }
    all
}

/// The sounds of a word, whichever letters it is in: consonants large, vowels small. `k`: its «ch» is that of «chemistry».
fn sounds(w: &str, k: bool) -> Vec<u8> {
    let latin = w.chars().any(|c| c.is_ascii_alphabetic());
    let c: Vec<char> = if latin { w.to_lowercase().chars().filter(char::is_ascii_alphabetic).collect() } else { even(w).chars().collect() };
    let mut o: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let next = c.get(i + 1).copied().unwrap_or(' ');
        let (s, n): (&[u8], usize) = if latin {
            match (c[i], next) {
                ('t', 'i') if matches!(c.get(i + 2), Some('o' | 'a')) && i > 0 => (b"H", 2),
                ('s', 'i') if c.get(i + 2) == Some(&'o') && i > 0 => (b"H", 2),
                ('c', 'i') if matches!(c.get(i + 2), Some('a' | 'o')) => (b"H", 2),
                ('t', 'u') if c.get(i + 2) == Some(&'r') || c.get(i + 2) == Some(&'a') => (b"TH", 1),
                ('p', 'h') => (b"F", 2),
                ('s', 'h') => (b"H", 2),
                ('c', 'h') if k => (b"K", 2),
                ('c', 'h') => (b"TH", 2),
                ('t', 'h') => (b"Z", 2),
                ('c', 'k') => (b"K", 2),
                ('g', 'h') if i > 0 => (b"", 2),
                ('k', 'n') | ('w', 'r') if i == 0 => (b"", 1),
                ('w', 'h') => (b"o", 2),
                ('c', 'e' | 'i' | 'y') => (b"S", 1),
                ('q', 'u') => (b"Ko", 2),
                ('e', ' ') if i > 1 => (b"", 1),
                (a, b) if a == b && !matches!(a, 'o' | 'e') => (b"", 1),
                ('b' | 'p', _) => (b"B", 1),
                ('c' | 'k' | 'q', _) => (b"K", 1),
                ('d', _) => (b"D", 1),
                ('f' | 'v', _) => (b"F", 1),
                ('g' | 'j', _) => (b"G", 1),
                ('h', _) => (b"h", 1),
                ('l', _) => (b"L", 1),
                ('m', _) => (b"M", 1),
                ('n', _) => (b"N", 1),
                ('r', _) => (b"R", 1),
                ('s' | 'z', _) => (b"S", 1),
                ('t', _) => (b"T", 1),
                ('x', _) => (b"KS", 1),
                ('a', _) => (b"a", 1),
                ('e' | 'i' | 'y', _) => (b"i", 1),
                _ => (b"o", 1),
            }
        } else {
            match c[i] {
                'ب' => (b"B", 1),
                'ك' | 'ق' => (b"K", 1),
                'د' | 'ض' => (b"D", 1),
                'ف' => (b"F", 1),
                'ج' | 'غ' => (b"G", 1),
                'ه' | 'ح' => (b"h", 1),
                'ل' => (b"L", 1),
                'م' => (b"M", 1),
                'ن' => (b"N", 1),
                'ر' => (b"R", 1),
                'س' | 'ص' | 'ز' => (b"S", 1),
                'ث' | 'ذ' => (b"Z", 1),
                'ت' | 'ط' => (b"T", 1),
                'ش' => (b"H", 1),
                'ا' => (b"a", 1),
                'ي' => (b"i", 1),
                'و' => (b"o", 1),
                _ => (b"", 1),
            }
        };
        for &x in s {
            // Two of one letter in Arabic are two sounds, in English one.
            if !latin || o.last() != Some(&x) {
                o.push(x);
            }
        }
        i += n;
    }
    o
}

fn large(s: &[u8]) -> usize {
    s.iter().filter(|c| c.is_ascii_uppercase()).count()
}

/// How differently two words sound, for each consonant of the longer.
fn apart(a: &[u8], b: &[u8]) -> f32 {
    let lone = |c: u8| -> f32 { match c {
        b'h' => 0.3,
        c if c.is_ascii_uppercase() => 1.0,
        _ => 0.12,
    } };
    let cost = |x: u8, y: u8| match (x.min(y), x.max(y)) {
        (x, y) if x == y => 0.0,
        (b'D', b'T') | (b'S', b'Z') | (b'T', b'Z') | (b'D', b'Z') | (b'G', b'K') | (b'B', b'F') | (b'G', b'H') => 0.5,
        (b'H', b'S') | (b'M', b'N') => 0.6,
        (x, y) if x.is_ascii_lowercase() && y.is_ascii_lowercase() => 0.15,
        (x, y) => lone(x).max(lone(y)) + 0.1,
    };
    let mut row: Vec<f32> = std::iter::once(0.0).chain(b.iter().scan(0.0, |s, &c| { *s += lone(c); Some(*s) })).collect();
    for &x in a {
        let mut corner = row[0];
        row[0] += lone(x);
        for (j, &y) in b.iter().enumerate() {
            let d = (corner + cost(x, y)).min(row[j] + lone(y)).min(row[j + 1] + lone(x));
            corner = std::mem::replace(&mut row[j + 1], d);
        }
    }
    row[b.len()] / large(a).max(large(b)).max(1) as f32
}

/// Words that go together: these of the Arabic are those of the English, after these letters.
struct Same {
    ar: (usize, usize),
    en: (usize, usize),
    before: &'static str,
}

const MOST: f32 = 0.26;

/// The longest part of one that sounds like a part of the other; then the same of what is left on either side of it.
fn same(ar: &[Word], en: &[Word], a: (usize, usize), e: (usize, usize), all: &mut Vec<Same>) {
    let mut best: Option<(f32, Same)> = None;
    let bare = |s: &str| s.chars().filter(|c| c.is_alphanumeric() || *c == '\'').collect::<String>();
    for i in a.0..a.1 {
        for j in i + 1..=a.1.min(i + 7) {
            if surely(&ar[j - 1].text) {
                break;
            }
            let has = ar[i + 1..j].iter().fold(even(&ar[i].text), |s, w| s + &even(&w.text));
            if j > i + 1 && THE.iter().any(|b| even(&ar[j - 1].text).strip_prefix(b).is_some_and(|r| r.chars().count() > 3)) {
                break;
            }
            let the = THE.iter().any(|b| has.strip_prefix(b).is_some_and(|r| r.chars().count() > 3)) && strange(&ar[i].text);
            let odd = ar[i..j].iter().any(|w| strange(&w.text));
            for k in e.0..e.1 {
                // Said at the same moment.
                if en[k].start > ar[j - 1].end + 0.35 || en[k].end < ar[i].start - 0.35 {
                    continue;
                }
                let (mut said, mut hard) = (Vec::new(), Vec::new());
                for l in k + 1..=e.1.min(k + j - i + (j - i > 1) as usize) {
                    said.extend(sounds(&en[l - 1].text, false));
                    said.dedup();
                    hard.extend(sounds(&en[l - 1].text, true));
                    hard.dedup();
                    for b in std::iter::once("").chain(BEFORE) {
                        let Some(rest) = has.strip_prefix(b).filter(|_| !the || THE.contains(&b)) else { continue };
                        let s = sounds(rest, false);
                        let n = large(&s).min(large(&said));
                        if n < if odd { 2 } else { 3 } || (!b.is_empty() && n < 2) {
                            continue;
                        }
                        let d = apart(&s, &said).min(apart(&s, &hard)) + if b.is_empty() { 0.0 } else { 0.04 } + if l - k > j - i && j - i < 4 { 0.06 } else { 0.0 };
                        let known = en[k..l].iter().map(|w| bare(&w.text).to_lowercase()).all(|w| holds(EN, &w) || w.strip_suffix('s').is_some_and(|w| holds(EN, w)));
                        if !known || d > if !odd { MOST / 2.0 } else if n < 6 { MOST * 0.6 } else if l - k > 1 && n < 8 { MOST * 0.7 } else { MOST } {
                            continue;
                        }
                        let score = n as f32 * (1.0 - 1.8 * d);
                        if best.as_ref().is_none_or(|x| score > x.0) {
                            best = Some((score, Same { ar: (i, j), en: (k, l), before: b }));
                        }
                    }
                }
            }
        }
    }
    if let Some((_, mut s)) = best {
        // «I think»: a word of one vowel is too little to be known by itself, but not beside the one it belongs to.
        if s.before.is_empty() && s.ar.0 > a.0 && s.en.0 > e.0 && bare(&en[s.en.0 - 1].text) == "I" && even(&ar[s.ar.0 - 1].text) == "اي" {
            (s.ar.0, s.en.0) = (s.ar.0 - 1, s.en.0 - 1);
        }
        same(ar, en, (a.0, s.ar.0), (e.0, s.en.0), all);
        let (x, y) = (s.ar.1, s.en.1);
        all.push(s);
        same(ar, en, (x, a.1), (y, e.1), all);
    }
}

/// The Arabic words of a stretch, with what was English in them as the English model wrote it.
pub fn joined(ar: &[Word], en: &[Word]) -> Vec<Word> {
    let mut found = Vec::new();
    same(ar, en, (0, ar.len()), (0, en.len()), &mut found);
    let (mut out, mut at) = (Vec::new(), 0);
    for s in found {
        out.extend_from_slice(&ar[at..s.ar.0]);
        let (first, last) = (&ar[s.ar.0], &ar[s.ar.1 - 1]);
        let mut text = s.before.to_string();
        for (n, w) in en[s.en.0..s.en.1].iter().enumerate() {
            let t = w.text.trim_matches(|c: char| !c.is_alphanumeric());
            if !text.is_empty() {
                text.push(' ');
            }
            // A capital only because its sentence began there.
            let begins = s.en.0 + n == 0 || en[s.en.0 + n - 1].text.ends_with(['.', '?', '!']);
            if begins && t.chars().skip(1).any(char::is_lowercase) && !t.starts_with("I'") {
                text += &t.to_lowercase();
            } else {
                text += t;
            }
        }
        let tail: String = last.text.chars().rev().take_while(|c| !c.is_alphanumeric()).collect();
        text.extend(tail.chars().rev());
        out.push(Word { text, start: first.start, end: last.end, join: first.join });
        at = s.ar.1;
    }
    out.extend_from_slice(&ar[at..]);
    out
}

/// Words that everybody says in English, and that are also like Arabic ones, or too short to be heard alone.
pub static TERMS: &str = include_str!("../assets/terms.txt");

/// Words of everyday English, the commonest first.
static WORDS: &str = include_str!("../assets/en.txt");

/// A strange word the English model would not hear alone: the English word that sounds the very same, when it is long enough to
/// leave no doubt.
/// `least`: how many consonants it must have.
pub fn by_sound(w: &str, least: usize) -> Option<String> {
    let e = even(w);
    let mut best: Option<(f32, &str, &str)> = None;
    for b in std::iter::once("").chain(THE).chain(["و"]) {
        let Some(rest) = e.strip_prefix(b) else { continue };
        let s = sounds(rest, false);
        let n = large(&s);
        if n < least {
            continue;
        }
        let extra = if b.is_empty() { 0.0 } else { 0.02 };
        for l in WORDS.lines().filter(|l| l.len() + 4 > rest.chars().count()) {
            let t = sounds(l, false);
            if large(&t) != n && !l.contains("ch") {
                continue;
            }
            let d = apart(&s, &t).min(if l.contains("ch") { apart(&s, &sounds(l, true)) } else { 9.0 }) + extra;
            if d < ALIKE && best.is_none_or(|x| d < x.0) {
                best = Some((d, b, l));
            }
        }
    }
    best.map(|(_, b, l)| {
        let tail: String = w.chars().rev().take_while(|c| !c.is_alphanumeric()).collect();
        format!("{b}{}{l}{}", if b.is_empty() { "" } else { " " }, tail.chars().rev().collect::<String>())
    })
}

const ALIKE: f32 = 0.065;

fn latin(w: &Word) -> bool {
    w.text.chars().any(|c| c.is_ascii_alphabetic())
}

/// One word that was heard as two: «سكولر شيب». `mine`: what somebody has his own writing for.
pub fn whole(words: Vec<Word>, mine: impl Fn(&str) -> bool) -> Vec<Word> {
    let open = |w: &Word| !latin(w) && !surely(&w.text) && !mine(&w.text);
    let mut out: Vec<Word> = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        let w = &words[i];
        if let Some(n) = words.get(i + 1).filter(|n| open(w) && open(n) && w.text.ends_with(char::is_alphanumeric)) {
            if let Some(t) = by_sound(&format!("{}{}", w.text, n.text), if strange(&w.text) || strange(&n.text) { 5 } else { 6 }).filter(|_| !THE.iter().any(|b| even(&n.text).starts_with(b))) {
                out.push(Word { text: t, end: n.end, ..w.clone() });
                i += 2;
                continue;
            }
        }
        out.push(w.clone());
        i += 1;
    }
    out
}

/// Every word that is still strange, by its sound alone; then the words beside English ones, which are likely to be English too:
/// «turning بوينت».
pub fn rest(mut out: Vec<Word>, mine: impl Fn(&str) -> bool) -> Vec<Word> {
    let open = |w: &Word| !latin(w) && !surely(&w.text) && !mine(&w.text);
    for w in &mut out {
        if open(w) && strange(&w.text) {
            if let Some(t) = by_sound(&w.text, 4) {
                w.text = t;
            }
        }
    }
    let ends = |w: &Word| !w.text.ends_with(char::is_alphanumeric);
    for back in [false, true] {
        for n in 1..out.len() {
            let (i, from) = if back { (out.len() - 1 - n, out.len() - n) } else { (n, n - 1) };
            if latin(&out[from]) && open(&out[i]) && !ends(&out[i.min(from)]) {
                if let Some(t) = by_sound(&out[i].text, 3) {
                    out[i].text = t;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<Word> {
        s.split(' ').enumerate().map(|(i, t)| Word { text: t.into(), start: i as f32 * 0.1, end: i as f32 * 0.1 + 0.1, join: false }).collect()
    }
    fn mixed(a: &str, e: &str) -> String {
        joined(&w(a), &w(e)).into_iter().map(|w| w.text).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn english_is_written_as_english() {
        assert_eq!(mixed("إير كرافت سيستمز يعني", "Aircraft systems in here."), "aircraft systems يعني");
        assert_eq!(mixed("بالفانكشن والميكانيكال سيستم بتاعها.", "Bit function will mechanical system..."), "بال function وال mechanical system بتاعها.");
        assert_eq!(mixed("أو انترنشيبس، وأنت", "Our internships went..."), "أو internships، وأنت");
    }

    #[test]
    fn arabic_stays() {
        for (a, e) in [("مثلا شفتك", "Muslims shut back."), ("بتستنى إيه", "But is Tanya here"), ("بتوترك", "Be to work.")] {
            assert_eq!(mixed(a, e), a);
        }
        for a in ["مديرون", "كاتبات", "المحاضرة", "مكان", "والناس", "بتاعتي", "كده"] {
            assert!(!strange(a), "{a}");
        }
        for a in ["سيستمز", "بالفانكشن", "انترنشيبس،", "سيتويشن", "ستودنت؟"] {
            assert!(strange(a), "{a}");
        }
    }
}
