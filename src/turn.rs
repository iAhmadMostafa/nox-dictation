//! One language said, another written: TinyTranslate, on this computer. Its files are brought when somebody asks for them: one
//! core for all, and for each language its words, what reads it and what writes it.

use crate::{hear::ahead, plain, setup, tongues::{self, ARABIC, ENGLISH, Lang, folder}, update::{self, Why, git_hash}};
use std::{cell::RefCell, collections::HashMap, path::{Path, PathBuf}, sync::Arc, sync::atomic::{AtomicU32, Ordering::Relaxed}};
use tinytranslate::{SharedCore, TranslateOptions, Translator};

const FROM: &str = "/dkaraush/tinytranslate/7a5531ca12c0712394664dd7dc9f94d888c9a6c5/models/";
const CORE: (u64, &str) = (25417297, "50403975f8e200331e5a5ee5c370956f3fa8d4ff");
/// A language's words, what reads it and what writes it: how large each file is, and its name in the maker's repository, which
/// is a hash of what is in it.
type Files = [(u64, &'static str); 3];
/// In the order most people would look for them.
#[rustfmt::skip]
const LANGS: &[(&str, Files)] = &[
    ("ar", [(3380796, "76c0ef08ebc974227a55fa675d0ac3fec9ab878e"), (7006533, "6815d4b0c0883412b7cc455689a504497ec231a8"), (7463199, "e334a5b798a3942cdca3d87d902562a1eafe9f3f")]),
    ("en", [(3379341, "899a8b25308821325e2ce0fa9db2f433e4cb7f9a"), (7045355, "22354445ca6dab2309506a553849c8fef42ed957"), (7479962, "1edd25a61a2d3fff63f07b470900439427f972d0")]),
    ("fr", [(3375121, "ee18ac12e536c851a8e7386ce50f07b48a45b409"), (7010033, "b1705e9b8bc3257e1fd4ff845c2282e142947852"), (7452482, "c0ed77885f8780dbbce1448eaac81b6dfacdf46d")]),
    ("de", [(3385888, "533a753a165f6112c5779dc76007e42ab1559fa4"), (7011897, "157e9f76d6d8078e2bb69eeff69ae2c188c81b76"), (7467510, "9567363e4a3c7abe3168d33765319e8df5c7b4bf")]),
    ("es", [(3374850, "e65607b7c7803eedfec46f1d19bf7c4746d33006"), (7002879, "0ddf0d323de4b42f52fb0fa2923da33aaf3ca088"), (7457022, "7de348e82ce52df621f4d2d48a5a657394beaf3b")]),
    ("it", [(3382260, "d58121768e8b08d88052f4735deb34bae5079762"), (7019381, "3372b40c2e5f43372dceda7828c966f0a9b16429"), (7459229, "cdac1972a31258b75e49d44a8fde2bb8b84813b4")]),
    ("pt", [(3380506, "39d2164df164d390acaf2e4fac4b245d33a1f1b9"), (7018898, "836ffc5fd4fbfb1cb35d4e606d6226fb8f4e55be"), (7459707, "c6db2ea242965e870e51385bdeb7cd645b084197")]),
    ("tr", [(3386264, "a127428ca3efd1ffea1fab11f2f4a07fd904b171"), (6998549, "4e959a55c5a57222f015f43dc7f717c3bfa1a38e"), (7404933, "042995334741c616691714446e0a62a651fff3d2")]),
    ("fa", [(3387800, "05258c8f8078f31419a20b33866bd6585c34110a"), (6999241, "fd26a318aa9af3d0bd58f196374dc55021b6d70d"), (7398815, "7b3e5294c7be9e76a493c5c8f0b32435b83f1eb6")]),
    ("hi", [(3403029, "9073a5249994cfc400659e9b0eb6a3f899ade1e6"), (7006245, "2541c972f1cc234e158e52ba4f22a9915f1607b7"), (7438581, "bf09d775884a0c625d78e38ea7fa576738fd8d4c")]),
    ("ur", [(3383618, "25270e3f9992b5c88e5f3a10d15588af2855f3ed"), (7011668, "bb5ede7c26bb5374dea290873ba95fd8a976a84c"), (7440682, "2cd4d50449274472af067d87439ec6f2dde527d8")]),
    ("ru", [(3397292, "e9bcefee2d9af13b1dda0a0dcb4a424c75a25312"), (7020295, "00420ea08d4709ed69427ebb484431b1db45a616"), (7472329, "2abfe5b18585b8218c0800f8a8bfdf8b1f25cf98")]),
    ("uk", [(3388325, "9c367e46ee15213c4f2e8b1cf9951c05ace10cb6"), (7006911, "d35da1fbb318f23a9e31df4742b8f054df25a35f"), (7438969, "3f2f5980f7509a3f5b30ad2f455e28d60cc0ce8d")]),
    ("zh", [(3374439, "38bcfa80f8bcbb900743f162d80c4e71c40ce1fb"), (7000540, "3618a9ec93545b9ebc980b99b252759f66f0d821"), (7429201, "98b531c0b4c1688eb8903f7589abfb86f215d048")]),
    ("ja", [(3390188, "74e21d19adcbcc61f361f218a2c763ac42827216"), (7017503, "3252a6f66086e28e3c95b67bf6da82365ae706a8"), (7403329, "041f3abbb7ec83a677df981d8f92735308dbea48")]),
    ("ko", [(3385690, "46031e1d77c778ee652a2a9e930fed7a4253ee16"), (6992363, "d62d9bf8d0a85afa4c7b4992cd5e7b4730c5b9ff"), (7397950, "50724efdb0109dd5ba045d654bb40ab10063c793")]),
    ("id", [(3374128, "91074b67707d02082ef6588fd6e5c7f6b262ebba"), (7006154, "cc761bc1716a2a1a8e5e36091777f518a5c9cde3"), (7401209, "5b40ace86b5ea5560dc0a589196a8c20e99d12e4")]),
    ("ms", [(3374283, "4beafca0bc0b0e43df86022daf8b27dac35e0f0d"), (7012281, "c96ee1874cb703f0353fb00a2f3521a7ce91242d"), (7399537, "7da60ace5a81c409622be69999d394e90c80b508")]),
    ("pl", [(3386460, "b5b8b7ae3ae9ac6514c9e324f9d0b7e7ac3a244d"), (7015779, "10deb9535877bba7948855637efd62c0ba827e69"), (7443220, "370bdee1c507cb2f558a33e47a111ec67d4996ca")]),
    ("nl", [(3381864, "368a7f04eafa29fbf225485f72ab639b3508d523"), (7014683, "dda9a082eca5471e57d299a20ea2237d3ed2c61a"), (7460399, "56f7e3f815ec0d735d7116f0f435c1034c17ad36")]),
    ("sv", [(3386586, "db813d9357296e7da1aa8ed5ba61dcf96d1954fd"), (7013392, "2f123a196b5b8ba1a5a02cb0bff88d892dfc8ef9"), (7459740, "f6e93082385c2f2c8e60c84d852806747e052186")]),
    ("el", [(3399769, "3130dab7aac6670c936d33f7f98a9ff096fe97d6"), (7019115, "8ee0cfb108f65fc632277b74f5cceee3852af024"), (7450839, "4dbe87b1591ad7e8785a73ff7bb958e235be3300")]),
    ("ro", [(3383101, "d03e3906a0a0514dbc8450d7c3fc1ccb540b0a6a"), (7017321, "dd78e7556135b70701809f05bb3b13768c814b47"), (7449489, "2f57f684a9bfb254a89fbf268e2385b60fc6cc62")]),
    ("he", [(3377565, "2c68f840060d22b2b81d6d94a37868f75be7ff83"), (7016354, "6005cdf6e63e88f2a68f50cdafd7911836455ff0"), (7461136, "9681d461ba345aeaedd94aacaa4710f3fb7ef65a")]),
    ("vi", [(3367444, "12f7d5ad94e39ae5f2bcafb57e3233a084033bf0"), (6990790, "efcbfe9681aa7fba0b03cc229a9295fec977dc34"), (7433852, "ae6b58ae639baaa568a6a44766b672e88f3dc63e")]),
    ("th", [(3412928, "65b636a4f36ded38bb6455a714a45dc02527afc4"), (7017665, "b38bc757e190aa71f0dcb9a65477b66851251cfe"), (7439551, "98cdcaf8a72cfc8c37517184241c63d77ae6fc60")]),
    ("ku", [(3394550, "ab1364f5d15619b190749531be6ee71302ae76ce"), (6996873, "225c7407ce23bc50743031d481404f1e36842ca1"), (7399638, "eb1475fb2a9d4d224b3d9844d4b1d80b7e39a634")]),
    ("bn", [(3404511, "7b8991c73217165a6b3af98a95d22c7e8eb5635f"), (7002511, "3206931d9b478cec665f57568ef3bdf89e34b03b"), (7400232, "5446db2f0bd7a1a4e9180fb739c7ba607f9afa60")]),
    ("am", [(3388488, "ad9abfae942c5a61b36ddc8cdedc3408b31922ef"), (7004920, "9d6235e36b1f1eec97446f6d28e0223ef85ab8e0"), (7455979, "fcd84c79d1bf0c6565407fe63c61c7a903ef201d")]),
    ("uz", [(3391899, "f8405a9eec9d9b6bc2c30ade64e1c9d595a49531"), (7009632, "d6120efbb597606d265ea7bf37e906a3fe8bac15"), (7408571, "9928c444182d60391b427ff20155e19e41f52423")]),
    ("hu", [(3393430, "d6e9d39e031fd50d9c81f6e02c4a30e9355b9e97"), (7015104, "676146a25fb76673a7f9ec99dcf72a6c2077b301"), (7460499, "603a544695fc704cce892086f6f1f2a3c995efd1")]),
    ("cs", [(3387294, "de216911a1daa2271bcfe8c2a36ed680a2b3274b"), (7015393, "23429d99d45266294e3a42340453189c68bbbd71"), (7442849, "75bd12a62572128b9fd1e462825493a65b6fd86b")]),
    ("da", [(3382438, "92baf02a7b443eb9fbfea4373068ff11b8bdd770"), (7010287, "b07fc34daa8a26afa8000b5177b6c9a5428fea4b"), (7458005, "c88ccb183189308d712f9bc06081eb7ea2382ab9")]),
    ("no", [(3380034, "bb461cf698c809d78aea7a348199ba747bbae9cc"), (7010545, "bee3ece4214d23ec02642f06208b1291d6b8d590"), (7458621, "99a2828fe95993b97ca9c7cb12a54ecd489fb63d")]),
    ("fi", [(3385707, "d4a0793b9a2f035705cc72239795adafdef703b7"), (7011030, "92fc7e7fc2cb89efdf52e575372031f117e439ff"), (7457436, "ebc6f896a5567d416964f2d01daeb41043729da7")]),
    ("bg", [(3399875, "67c6e367f00337ecf846704e8c51477be9c2e82a"), (7016825, "5f11d4bf71377b40dd97fa160d625e2f831b7869"), (7441896, "170eb480ce5513e76f35308577f479fe8b0fcb86")]),
    ("sr", [(3392950, "9e1ba06226070e7309e2c884ff765e770f63c6d4"), (7018944, "c8054c6984eca4818520bd8687ac3dbad40dd836"), (7453140, "9aac52eb752ab3a0451bbff0e630bda4ce49a917")]),
    ("hr", [(3382127, "3faf83ac87031d1691ec25bba380c9e8325a94cb"), (7006960, "de294be4e552d7d45ff867c8ae6f0847d8c30af3"), (7440552, "4bc2e97bcfb3bed6fdf56c49d253fd6f76665f5a")]),
    ("sk", [(3385979, "120cff22b81137b6a67349b196a69557c72f56b1"), (7013771, "43801adeffeafbcc4e10eaaf8b850ab4f7ed2c21"), (7441522, "1b742cbd7fb3e882b4bc02b7aa136ea793790dee")]),
    ("az", [(3396273, "38bfea28242df24a85d88d75b502bc09c97c7c44"), (7009167, "d1f795440852310a537c75f53a08f6dfa3ca6821"), (7399683, "686baa9872bc8effff60033a27b9395badec6d0c")]),
    ("ka", [(3402812, "04fa759518ecebc4d8ff70910c4375001f8f9957"), (6993384, "279cb1023d2185784fd80d7eb7f46de62fec6f09"), (7437504, "a559027e0d255b393d6e4999acb8767a55c7ca44")]),
    ("kk", [(3404135, "26f11049389d90453f2517bf49f371ea5bca734d"), (7006090, "34527bdc8de381ec5f96eac1d47205e6de81ff67"), (7400285, "9568a0223f149006b01653e8433c3546aa5073db")]),
];
const ENDS: [&str; 3] = ["", "_in", "_out"];

/// The languages that can be written.
pub fn all() -> impl Iterator<Item = Lang> {
    LANGS.iter().filter_map(|l| Lang::of(l.0))
}

fn files(l: Lang) -> Option<&'static Files> {
    LANGS.iter().find(|x| x.0 == l.it().code).map(|x| &x.1)
}

/// What may be said when no language was chosen: those that can be told apart on this computer.
fn sources(dir: &Path, from: Option<Lang>, to: Lang) -> Vec<Lang> {
    let all = from.map_or_else(|| tongues::told_apart(dir).into_iter().filter_map(Lang::of).collect(), |l| vec![l]);
    all.into_iter().filter(|&l| l != to && files(l).is_some()).collect()
}

struct Need {
    name: String,
    size: u64,
    hash: &'static str,
}

fn need(dir: &Path, from: Option<Lang>, to: Lang) -> Vec<Need> {
    let mut v = vec![Need { name: "core".into(), size: CORE.0, hash: CORE.1 }];
    let from = sources(dir, from, to);
    let mut add = |l: Lang, kinds: [usize; 2]| {
        if let Some(f) = files(l) {
            v.extend(kinds.map(|k| Need { name: format!("{}{}", l.it().code, ENDS[k]), size: f[k].0, hash: f[k].1 }));
        }
    };
    if !from.is_empty() {
        add(to, [0, 2]);
    }
    from.into_iter().for_each(|l| add(l, [0, 1]));
    v.retain(|n| !file(dir, &n.name).is_file());
    v
}

fn file(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.ttpack"))
}

/// How much is still to be brought; nothing when all of it is here.
pub fn missing(from: Option<Lang>, to: Lang) -> u64 {
    need(&folder(), from, to).iter().map(|n| n.size).sum()
}

pub fn here(from: Option<Lang>, to: Lang) -> bool {
    missing(from, to) == 0
}

/// What is already here and whole from a time it was cut short is not brought again.
pub fn bring(from: Option<Lang>, to: Lang, tell: impl Fn(f32)) -> Result<(), Why> {
    let dir = folder();
    let all = need(&dir, from, to);
    let whole = all.iter().map(|n| n.size).sum::<u64>().max(1);
    let (mut done, mut told) = (0u64, 0u64);
    for n in all {
        let b = update::fetch("raw.githubusercontent.com", &format!("{FROM}{}.ttpack.gz", n.name), n.size, |got| {
            if done + got - told > whole / 100 {
                told = done + got;
                tell(told as f32 / whole as f32);
            }
        })?;
        if git_hash(&b) != n.hash {
            return Err(Why::Damaged);
        }
        setup::put(&file(&dir, &n.name), &setup::gunzip(&b).map_err(|_| Why::Damaged)?).map_err(|_| Why::Damaged)?;
        done += n.size;
    }
    Ok(())
}

fn on_disk(dir: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "ttpack"))
}

/// The room its files take on the disk.
pub fn room(dir: &Path) -> u64 {
    on_disk(dir).filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum()
}

pub fn send_away(dir: &Path) {
    on_disk(dir).for_each(|p| drop(std::fs::remove_file(p)));
}

/// Which language something typed is in, by its letters. Latin ones are taken for English: that is what is most often typed here.
pub fn guess(s: &str) -> Lang {
    let n = |r: std::ops::RangeInclusive<char>| s.chars().filter(|c| r.contains(c)).count();
    let all = [
        (n('\u{0621}'..='\u{06FF}'), "ar"),
        (n('a'..='z') + n('A'..='Z') + n('\u{00C0}'..='\u{024F}'), "en"),
        (n('\u{0400}'..='\u{04FF}'), "ru"),
        (n('\u{3040}'..='\u{30FF}') * 3, "ja"),
        (n('\u{4E00}'..='\u{9FFF}'), "zh"),
        (n('\u{AC00}'..='\u{D7A3}'), "ko"),
        (n('\u{0370}'..='\u{03FF}'), "el"),
        (n('\u{0590}'..='\u{05FF}'), "he"),
        (n('\u{0900}'..='\u{097F}'), "hi"),
        (n('\u{0E00}'..='\u{0E7F}'), "th"),
    ];
    all.iter().rev().max_by_key(|x| x.0).filter(|x| x.0 > 0).and_then(|x| Lang::of(x.1)).unwrap_or(ENGLISH)
}

/// The number of the last text that was asked for: an older one is given up, half way too.
pub static LAST: AtomicU32 = AtomicU32::new(0);

pub struct Turner {
    dir: PathBuf,
    threads: usize,
    core: Arc<SharedCore>,
    pairs: RefCell<HashMap<(usize, usize), Option<Arc<Translator>>>>,
}

impl Turner {
    pub fn load(dir: &Path, threads: usize) -> Option<Turner> {
        let core = file(dir, "core");
        ahead(&core);
        Some(Turner { dir: dir.into(), threads, core: Arc::new(SharedCore::from_file(&core).ok()?), pairs: RefCell::default() })
    }

    /// From one language to another; read the first time it is wanted.
    pub fn pair(&self, from: Lang, to: Lang) -> Option<Arc<Translator>> {
        if let Some(t) = self.pairs.borrow().get(&(from.0, to.0)) {
            return t.clone();
        }
        let f = |l: Lang, k: usize| file(&self.dir, &format!("{}{}", l.it().code, ENDS[k]));
        let all = [f(from, 0), f(from, 1), f(to, 0), f(to, 2)];
        all.iter().for_each(|p| ahead(p));
        let t = Translator::load_with_core(self.core.clone(), &all[0], &all[1], &all[2], &all[3]).ok().map(|mut t| {
            t.set_threads(self.threads);
            Arc::new(t)
        });
        self.pairs.borrow_mut().insert((from.0, to.0), t.clone());
        t
    }

    /// The same in another language; and whether every hour that was said is still there. Nothing: it cannot be done.
    pub fn turn(&self, text: &str, from: Lang, to: Lang) -> Option<(String, bool)> {
        if from == to {
            return Some((text.into(), true));
        }
        let t = self.pair(from, to)?;
        let said = if from == ARABIC { plain::plain(text) } else { text.into() };
        let mut out = String::new();
        // A sentence at a time, or a long one loses its end.
        for s in said.split_inclusive(ENDINGS).map(str::trim).filter(|s| s.chars().any(char::is_alphanumeric)) {
            if !out.is_empty() {
                out.push(' ');
            }
            out += t.translate_with_options(s, TranslateOptions::default()).trim();
        }
        let whole = plain::hours(&said) == plain::hours(&out);
        Some((out, whole))
    }

    /// A long text, telling how far it is. Each sentence is taken for what its letters say when no language was chosen. Nothing:
    /// it cannot be done, or a newer text is waiting.
    pub fn turn_by_part(&self, id: u32, text: &str, from: Option<Lang>, to: Lang, tell: &dyn Fn(f32, &str)) -> Option<String> {
        let (mut out, mut done, all) = (String::new(), 0, text.len().max(1));
        for s in text.split_inclusive(['.', '؟', '?', '!', '。', '\n']) {
            if LAST.load(Relaxed) != id {
                return None;
            }
            let end = s.trim();
            if end.chars().any(char::is_alphanumeric) {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push(' ');
                }
                out += &self.turn(end, from.unwrap_or_else(|| guess(end)), to)?.0;
            }
            if s.ends_with('\n') {
                out += "\r\n";
            }
            done += s.len();
            tell(done as f32 / all as f32 * 0.99, &out);
        }
        Some(out.trim_end().into())
    }
}

const ENDINGS: [char; 5] = ['.', '؟', '?', '!', '。'];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_tell_a_language() {
        for (s, c) in [("محتاج الملخص بكرة", "ar"), ("Send it tomorrow", "en"), ("Привет", "ru"), ("明日は雨です", "ja"), ("محاضرة Pharmacology بكرة الصبح", "ar"), ("123", "en")] {
            assert_eq!(guess(s).it().code, c, "{s}");
        }
    }

    #[test]
    fn every_language_has_a_name() {
        assert_eq!(all().count(), LANGS.len());
        assert!(LANGS.iter().all(|l| l.1.iter().all(|f| f.0 > 1 << 20 && f.1.len() == 40)));
    }
}
