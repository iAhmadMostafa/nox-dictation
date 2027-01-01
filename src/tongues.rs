//! The languages the engine can hear. Arabic and English come with the program; each other one is brought only when somebody
//! asks for it, from TinyASR's own page, checked against the hash written here, and then works with no internet.

use crate::{kept, setup, update::{self, Why, sha256}, words::arabic};
use std::path::{Path, PathBuf};

pub struct Tongue {
    pub code: &'static str,
    ar: &'static str,
    en: &'static str,
    pub rtl: bool,
    pub pack: usize,
}

/// One file of the engine; it holds a language or a few related ones.
pub struct Pack {
    pub file: &'static str,
    pub size: u64,
    sha256: &'static str,
}

/// A language, by its place in the list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lang(pub usize);

pub const ARABIC: Lang = Lang(0);
pub const ENGLISH: Lang = Lang(1);

#[rustfmt::skip]
pub const TONGUES: &[Tongue] = &[
    Tongue { code: "ar", ar: "العربية", en: "Arabic", rtl: true, pack: 0 },
    Tongue { code: "en", ar: "الإنجليزية", en: "English", rtl: false, pack: 1 },
    Tongue { code: "ru", ar: "الروسية", en: "Russian", rtl: false, pack: 1 },
    Tongue { code: "uk", ar: "الأوكرانية", en: "Ukrainian", rtl: false, pack: 1 },
    Tongue { code: "fr", ar: "الفرنسية", en: "French", rtl: false, pack: 2 },
    Tongue { code: "de", ar: "الألمانية", en: "German", rtl: false, pack: 2 },
    Tongue { code: "es", ar: "الإسبانية", en: "Spanish", rtl: false, pack: 3 },
    Tongue { code: "it", ar: "الإيطالية", en: "Italian", rtl: false, pack: 3 },
    Tongue { code: "pt", ar: "البرتغالية", en: "Portuguese", rtl: false, pack: 3 },
    Tongue { code: "tr", ar: "التركية", en: "Turkish", rtl: false, pack: 4 },
    Tongue { code: "az", ar: "الأذربيجانية", en: "Azerbaijani", rtl: false, pack: 4 },
    Tongue { code: "fa", ar: "الفارسية", en: "Persian", rtl: true, pack: 5 },
    Tongue { code: "hi", ar: "الهندية", en: "Hindi", rtl: false, pack: 6 },
    Tongue { code: "ur", ar: "الأردية", en: "Urdu", rtl: true, pack: 6 },
    Tongue { code: "mr", ar: "الماراثية", en: "Marathi", rtl: false, pack: 6 },
    Tongue { code: "zh", ar: "الصينية", en: "Chinese", rtl: false, pack: 7 },
    Tongue { code: "ja", ar: "اليابانية", en: "Japanese", rtl: false, pack: 8 },
    Tongue { code: "ko", ar: "الكورية", en: "Korean", rtl: false, pack: 9 },
    Tongue { code: "id", ar: "الإندونيسية", en: "Indonesian", rtl: false, pack: 10 },
    Tongue { code: "ms", ar: "الملايوية", en: "Malay", rtl: false, pack: 10 },
    Tongue { code: "pl", ar: "البولندية", en: "Polish", rtl: false, pack: 11 },
    Tongue { code: "cs", ar: "التشيكية", en: "Czech", rtl: false, pack: 11 },
    Tongue { code: "sk", ar: "السلوفاكية", en: "Slovak", rtl: false, pack: 11 },
    Tongue { code: "nl", ar: "الهولندية", en: "Dutch", rtl: false, pack: 12 },
    Tongue { code: "sv", ar: "السويدية", en: "Swedish", rtl: false, pack: 12 },
    Tongue { code: "no", ar: "النرويجية", en: "Norwegian", rtl: false, pack: 12 },
    Tongue { code: "da", ar: "الدنماركية", en: "Danish", rtl: false, pack: 12 },
    Tongue { code: "is", ar: "الآيسلندية", en: "Icelandic", rtl: false, pack: 12 },
    Tongue { code: "af", ar: "الأفريكانية", en: "Afrikaans", rtl: false, pack: 12 },
    Tongue { code: "el", ar: "اليونانية", en: "Greek", rtl: false, pack: 13 },
    Tongue { code: "ro", ar: "الرومانية", en: "Romanian", rtl: false, pack: 14 },
    Tongue { code: "sq", ar: "الألبانية", en: "Albanian", rtl: false, pack: 14 },
    Tongue { code: "he", ar: "العبرية", en: "Hebrew", rtl: true, pack: 15 },
    Tongue { code: "hu", ar: "المجرية", en: "Hungarian", rtl: false, pack: 16 },
    Tongue { code: "fi", ar: "الفنلندية", en: "Finnish", rtl: false, pack: 16 },
    Tongue { code: "et", ar: "الإستونية", en: "Estonian", rtl: false, pack: 16 },
    Tongue { code: "sr", ar: "الصربية", en: "Serbian", rtl: false, pack: 17 },
    Tongue { code: "hr", ar: "الكرواتية", en: "Croatian", rtl: false, pack: 17 },
    Tongue { code: "bg", ar: "البلغارية", en: "Bulgarian", rtl: false, pack: 17 },
    Tongue { code: "bs", ar: "البوسنية", en: "Bosnian", rtl: false, pack: 17 },
    Tongue { code: "sl", ar: "السلوفينية", en: "Slovenian", rtl: false, pack: 17 },
    Tongue { code: "mk", ar: "المقدونية", en: "Macedonian", rtl: false, pack: 17 },
    Tongue { code: "vi", ar: "الفيتنامية", en: "Vietnamese", rtl: false, pack: 18 },
    Tongue { code: "th", ar: "التايلاندية", en: "Thai", rtl: false, pack: 19 },
    Tongue { code: "lo", ar: "اللاوية", en: "Lao", rtl: false, pack: 19 },
    Tongue { code: "ku", ar: "الكردية", en: "Kurdish", rtl: true, pack: 20 },
    Tongue { code: "am", ar: "الأمهرية", en: "Amharic", rtl: false, pack: 21 },
    Tongue { code: "bn", ar: "البنغالية", en: "Bengali", rtl: false, pack: 22 },
    Tongue { code: "pa", ar: "البنجابية", en: "Punjabi", rtl: false, pack: 23 },
    Tongue { code: "gu", ar: "الغوجاراتية", en: "Gujarati", rtl: false, pack: 23 },
    Tongue { code: "si", ar: "السنهالية", en: "Sinhala", rtl: false, pack: 23 },
    Tongue { code: "or", ar: "الأوديا", en: "Odia", rtl: false, pack: 23 },
    Tongue { code: "as", ar: "الآسامية", en: "Assamese", rtl: false, pack: 23 },
    Tongue { code: "ta", ar: "التاميلية", en: "Tamil", rtl: false, pack: 24 },
    Tongue { code: "te", ar: "التيلوغو", en: "Telugu", rtl: false, pack: 24 },
    Tongue { code: "kn", ar: "الكانادا", en: "Kannada", rtl: false, pack: 24 },
    Tongue { code: "ml", ar: "المالايالامية", en: "Malayalam", rtl: false, pack: 24 },
    Tongue { code: "yue", ar: "الكانتونية", en: "Cantonese", rtl: false, pack: 25 },
    Tongue { code: "ka", ar: "الجورجية", en: "Georgian", rtl: false, pack: 26 },
    Tongue { code: "hy", ar: "الأرمنية", en: "Armenian", rtl: false, pack: 26 },
    Tongue { code: "kk", ar: "الكازاخية", en: "Kazakh", rtl: false, pack: 27 },
    Tongue { code: "ky", ar: "القيرغيزية", en: "Kyrgyz", rtl: false, pack: 27 },
    Tongue { code: "uz", ar: "الأوزبكية", en: "Uzbek", rtl: false, pack: 28 },
    Tongue { code: "tt", ar: "التترية", en: "Tatar", rtl: false, pack: 29 },
    Tongue { code: "ba", ar: "الباشكيرية", en: "Bashkir", rtl: false, pack: 29 },
    Tongue { code: "tg", ar: "الطاجيكية", en: "Tajik", rtl: false, pack: 30 },
    Tongue { code: "tk", ar: "التركمانية", en: "Turkmen", rtl: false, pack: 31 },
    Tongue { code: "be", ar: "البيلاروسية", en: "Belarusian", rtl: false, pack: 32 },
    Tongue { code: "lt", ar: "الليتوانية", en: "Lithuanian", rtl: false, pack: 33 },
    Tongue { code: "lv", ar: "اللاتفية", en: "Latvian", rtl: false, pack: 33 },
    Tongue { code: "mn", ar: "المنغولية", en: "Mongolian", rtl: false, pack: 34 },
    Tongue { code: "my", ar: "البورمية", en: "Burmese", rtl: false, pack: 35 },
    Tongue { code: "km", ar: "الخميرية", en: "Khmer", rtl: false, pack: 36 },
];

/// The first two come with the program. The rest stand in the order most people would look for them.
#[rustfmt::skip]
pub const PACKS: &[Pack] = &[
    Pack { file: "ar", size: 31288180, sha256: "ab77dcb6a17fd2b4b0d0ecf1534f6b1147ab28dbabcd6e5a4c4340bdd5eeb4e3" },
    Pack { file: "en-ru-uk", size: 33400935, sha256: "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53" },
    Pack { file: "fr-de", size: 32274593, sha256: "bad824503ae2250abab9004e36e863746e540209e01200a2294314e185a6b226" },
    Pack { file: "en-es-it-pt", size: 32201841, sha256: "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20" },
    Pack { file: "tr-az", size: 31313496, sha256: "8c24de3262e4615cb0734a32be7ebf9e48eaddf60d9a9bfd4f95d16bb0691a78" },
    Pack { file: "fa", size: 35815690, sha256: "88dce8f9af55e337f325834222808017fe5764a35e5a8ac52375b4779808e71f" },
    Pack { file: "hi-mr-ur", size: 31845582, sha256: "e3e961db0dfb0fc7508b70015280a1e7aae97d5a458840ca08b7d475e59a94ed" },
    Pack { file: "zh", size: 37248428, sha256: "533cd1ccf30fc6f4e0308dfa81f80f0323bacc51a927c1850a24e7a8e176bb59" },
    Pack { file: "ja", size: 38764152, sha256: "a45ae9ceefd835f445129186d305162ee40a2c7603b2c8bd762e4a51cbb303d7" },
    Pack { file: "ko", size: 37771646, sha256: "90628502ceb88b0d06f7d47a0d01f2a2c5be7ff5df940050c8a58837396a24f0" },
    Pack { file: "id-ms", size: 31307736, sha256: "5f4dc3a9a59b4ffbac3dfcef3cbd487c1859cb3967f38c1400e7a85230ae7eac" },
    Pack { file: "pl-cs-sk", size: 31813763, sha256: "66ecf9a7b787e9dc77e8b1eb56357e38f309101ea8c531825b34961f8da891fd" },
    Pack { file: "nl-sv-no-da-is-af", size: 38278216, sha256: "f3953e13b986071c11fc333ae6d9ca973fc0a67e9364fb5203e4ac7082e8d234" },
    Pack { file: "el", size: 35845004, sha256: "d3f8672c1908d2bcc34c92ee33b32ea89deea0c0e94559b923d5b4a7f3cc2361" },
    Pack { file: "ro-sq", size: 36809390, sha256: "3ded1e7a2330cf38ebabbf1521d90f91ab6f3c32fbf01be009910fc190546d91" },
    Pack { file: "he", size: 37799563, sha256: "dcda824d137c690816796803af6dfccaab82beb3a1d9387e446803b12aa2d365" },
    Pack { file: "hu-fi-et", size: 37774766, sha256: "1a9748a89206e1dd0d34111d36e9c26e6ce81118da9258287601adcaaebca353" },
    Pack { file: "bg-sr-hr-bs-sl-mk", size: 36792910, sha256: "5a0818f88129b4ca15a6e5684901329a056661d9b8b8025d69ac8bb242d9d189" },
    Pack { file: "vi", size: 36794068, sha256: "57435cb0ccc03aabd571b15fe550dcb5474f7abc75d4e7f541aaa7d5cf6d25fe" },
    Pack { file: "th-lo", size: 36804870, sha256: "0293cfe94a3a344c308365e348570427d6436f7bcc737da961d69eedc4c2b7d8" },
    Pack { file: "ku", size: 36787158, sha256: "142e1985f19571e75761fecd7d40d27d67f6c21090e4245cdebbb28205b08ae8" },
    Pack { file: "am", size: 36730123, sha256: "51a75b6df8bdc1b1d220015c5a9849499dfe63b8e1c59b7e9d4fa5777f6bb827" },
    Pack { file: "bn", size: 35834382, sha256: "acf676cdf33b97072f83224a5af7af105f1a4d86d7e448b6a4afc5d387cba791" },
    Pack { file: "gu-bn-pa-si-or-as", size: 38290793, sha256: "5199fb8981ed019731d7baa1b078043607814b9c10ee76f0ef741a4583d9c83d" },
    Pack { file: "ta-te-kn-ml", size: 38749394, sha256: "650a602c38c3472f0edc7aed79419fa059dc1b8887dc2e49e2333503add04853" },
    Pack { file: "yue", size: 39728127, sha256: "8e7cce5aed5c546930259bb7f0eb5073b72194c2a403775b5b30e00c32fec29e" },
    Pack { file: "ka-hy", size: 36813389, sha256: "28977ea8f4dae34968e1bc8f717dc8c34773fdbad97e5991c4fa369e22e5d73b" },
    Pack { file: "kk-ky", size: 37766858, sha256: "9af0bc3bb49824d7c5e02a9f81118b19d5d8984af75479a8ab18e8e0ccc7bd12" },
    Pack { file: "uz", size: 34192838, sha256: "28593eb4d94907077162a508c3953913e25ee1ae7e1c49888812e86e4a955546" },
    Pack { file: "tt-ba", size: 37754681, sha256: "3417ec872ce7cd9fff0935534a01d788d05b66d5c3e1b6c84f2b46d020442052" },
    Pack { file: "tg", size: 36742394, sha256: "362f72d70df36b7c7dfeb78b440165d2c3035468dcb39eed0997aa371ebe2f69" },
    Pack { file: "tk", size: 36778359, sha256: "17c8a03f92f6a80f3d20536fea81b685b8fe801f7b2226c767cf0f27fb27c967" },
    Pack { file: "be", size: 36771925, sha256: "550c75a2e67f7d9a8f9a294a30d174ea3d4e6823035ce7905581f034c406f744" },
    Pack { file: "lt-lv", size: 36807639, sha256: "908d833e27a77289c20ff114b9567e45836d33eb7b79af037df649906b7d6991" },
    Pack { file: "mn", size: 36715471, sha256: "4ad0c074a4996f2e7de27a96504b5967fb53dc218b1c701c7c7b34d87f50f295" },
    Pack { file: "my", size: 35838550, sha256: "d0deec7b8c745e5f66424c3b98e745d300b0c5f881372a040216dfcbdffda7ce" },
    Pack { file: "en-km", size: 30127841, sha256: "3c967ecf85208ef859f8610084df306b844f01a82f072aeda1413f960774d590" },
];
pub const OWN: usize = 2;

const FROM: &str = "/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/";

impl Lang {
    pub fn of(code: &str) -> Option<Lang> {
        TONGUES.iter().position(|t| t.code == code).map(Lang)
    }

    pub fn it(self) -> &'static Tongue {
        &TONGUES[self.0]
    }

    /// As somebody is asked what they speak: its Arabic is not one country's.
    pub fn spoken(self) -> &'static str {
        if self == ARABIC { crate::words::t("العربية بلهجاتها", "Arabic, all dialects") } else { self.name() }
    }

    pub fn name(self) -> &'static str {
        if arabic() { self.it().ar } else { self.it().en }
    }
}

pub fn all_of(pack: usize) -> impl Iterator<Item = Lang> {
    (0..TONGUES.len()).filter(move |&i| TONGUES[i].pack == pack).map(Lang)
}

/// The engine's folder, beside the program.
pub fn folder() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("engine"))).unwrap_or_default()
}

pub fn file(dir: &Path, pack: usize) -> PathBuf {
    dir.join(format!("{}.tzf", PACKS[pack].file))
}

pub fn here(pack: usize) -> bool {
    pack < OWN || file(&folder(), pack).is_file()
}

/// What «Automatic» tells apart: Arabic, English and whatever was brought. Russian and Ukrainian lie in English's file and can
/// be chosen, but are not guessed at: nobody asked for them.
pub fn told_apart(dir: &Path) -> Vec<&'static str> {
    let mut v = vec!["ar", "en"];
    v.extend((OWN..PACKS.len()).filter(|&p| file(dir, p).is_file()).flat_map(all_of).map(|l| l.it().code));
    v
}

/// The languages that can be chosen now.
pub fn ready() -> Vec<Lang> {
    (0..TONGUES.len()).map(Lang).filter(|l| here(l.it().pack)).collect()
}

/// Brings one, checks it, and lays it beside the others.
pub fn bring(pack: usize, tell: impl Fn(f32)) -> Result<(), Why> {
    let p = &PACKS[pack];
    let mut told = 0;
    let b = update::fetch("huggingface.co", &format!("{FROM}{}.tzf.gz", p.file), p.size, |got| {
        if got - told > p.size / 100 {
            told = got;
            tell(got as f32 / p.size as f32);
        }
    })?;
    if sha256(&b) != p.sha256 {
        return Err(Why::Damaged);
    }
    let whole = setup::gunzip(&b).map_err(|_| Why::Damaged)?;
    drop(b);
    setup::put(&file(&folder(), pack), &whole).map_err(|_| Why::Damaged)
}

pub fn send_away(pack: usize) {
    if pack >= OWN {
        let _ = std::fs::remove_file(file(&folder(), pack));
        if kept::lang().is_some_and(|l| l.it().pack == pack) {
            kept::set_lang(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_sound() {
        assert_eq!((ARABIC.it().code, ENGLISH.it().code), ("ar", "en"));
        for (i, t) in TONGUES.iter().enumerate() {
            assert_eq!(Lang::of(t.code), Some(Lang(i)), "{} is there twice", t.code);
        }
        for (i, p) in PACKS.iter().enumerate() {
            assert!(all_of(i).count() > 0 && p.sha256.len() == 64 && p.size > 1 << 20, "{}", p.file);
        }
    }
}
