//! Egyptian said plainly, for the translator: it learnt from written Arabic, and took «ماتبعتش» for «I haven't followed» and
//! «ستة إلا ربع» for midnight. Only what is said again and again is changed here; every other word goes as it is.

fn even(s: &str) -> String {
    s.chars()
        .filter(|c| !('\u{064B}'..='\u{0652}').contains(c) && *c != '\u{0640}')
        .map(|c| match c {
            'أ' | 'إ' | 'آ' => 'ا',
            'ة' => 'ه',
            'ى' => 'ي',
            c => c,
        })
        .collect()
}

/// Whole words. Two or three together are looked for first.
#[rustfmt::skip]
const SAID: &[(&str, &str)] = &[
    ("خلي بالك", "انتبه"), ("دمه خفيف", "ظريف"), ("دمها خفيف", "ظريفة"), ("يوم الحد", "يوم الأحد"), ("يوم التلات", "يوم الثلاثاء"), ("يوم الاربع", "يوم الأربعاء"),
    ("ايه رايك", "ما رأيك"), ("ولا لا", "أم لا"), ("اول ما", "عندما"), ("كل ما", "كلما"), ("غير لما", "إلا بعد أن"), ("قبل ما", "قبل أن"), ("بعد ما", "بعد أن"), ("بعدين", "ثم"), ("وبعدين", "ثم"), ("مش شغال", "لا يعمل"), ("مش شغاله", "لا تعمل"),
    ("مش فاهم", "لا أفهم"), ("مش عارف", "لا أعرف"), ("مش عايز", "لا أريد"), ("مش عاوز", "لا أريد"), ("مش عايزه", "لا أريد"), ("مش جاي", "لن يأتي"), ("مش جايه", "لن تأتي"), ("مش ممكن", "غير ممكن"), ("مش لازم", "ليس من الضروري"),
    ("يا ريت", "أرجو أن"), ("ياريت", "أرجو أن"), ("الاسبوع اللي فات", "الأسبوع الماضي"), ("الشهر اللي فات", "الشهر الماضي"), ("السنه اللي فاتت", "السنة الماضية"), ("الاسبوع الجاي", "الأسبوع القادم"), ("الشهر الجاي", "الشهر القادم"), ("كام مره", "كم مرة"), ("حلو اوي", "جيد جدا"), ("حلوه اوي", "جيدة جدا"),
    ("نص ساعه", "نصف ساعة"), ("عشر دقايق", "عشر دقائق"), ("خمس دقايق", "خمس دقائق"), ("علي طول", "فورا"), ("بتاعي", "الخاص بي"), ("بتاعك", "الخاص بك"), ("بتاعه", "الخاص به"), ("بتاعنا", "الخاص بنا"),
    ("مفيش", "لا يوجد"), ("مافيش", "لا يوجد"), ("معلش", "آسف"), ("معنديش", "ليس عندي"), ("ماعنديش", "ليس عندي"), ("معندناش", "ليس عندنا"), ("ماعندناش", "ليس عندنا"), ("محدش", "لا أحد"), ("ماحدش", "لا أحد"),
    ("امبارح", "أمس"), ("النهارده", "اليوم"), ("انهارده", "اليوم"), ("بكره", "غدا"), ("بكرا", "غدا"), ("دلوقتي", "الآن"), ("دلوقت", "الآن"), ("امتي", "متى"), ("فين", "أين"), ("منين", "من أين"), ("ليه", "لماذا"), ("ازاي", "كيف"), ("مين", "من"),
    ("احنا", "نحن"), ("اوي", "جدا"), ("قوي", "جدا"), ("كويس", "جيد"), ("كويسه", "جيدة"), ("وحش", "سيئ"), ("وحشه", "سيئة"), ("كده", "هذا"), ("كدا", "هذا"), ("حاجه", "شيء"), ("حاجات", "أشياء"), ("كمان", "أيضا"), ("برضو", "أيضا"), ("برضه", "أيضا"), ("بايظ", "معطل"), ("بايظه", "معطلة"), ("زهقت", "مللت"),
    ("اتنين", "اثنين"), ("تلاته", "ثلاثة"), ("تلات", "ثلاث"), ("تمانيه", "ثمانية"), ("تمن", "ثماني"), ("التاني", "الثاني"), ("تاني", "مرة أخرى"), ("التالت", "الثالث"), ("ميه", "مئة"), ("مايه", "مئة"), ("الفين", "ألفين"),
    ("المايك", "الميكروفون"), ("مايك", "ميكروفون"), ("اللينك", "الرابط"), ("لينك", "رابط"), ("البالطو", "معطف المختبر"), ("النت", "الإنترنت"), ("نت", "إنترنت"), ("العنوان", "العنوان"), ("الطياره", "الطائرة"), ("العربيه", "السيارة"), ("عربيه", "سيارة"), ("الفلوس", "المال"), ("فلوس", "مال"), ("الميعاد", "الموعد"), ("ميعاد", "موعد"),
    ("ابعت", "أرسل"), ("ابعتلي", "أرسل لي"), ("ابعتلنا", "أرسل لنا"), ("ابعتله", "أرسل له"), ("ابعته", "أرسله"), ("ابعتها", "أرسلها"), ("ابعتهولي", "أرسله لي"), ("ابعتهالي", "أرسلها لي"), ("بعتلك", "أرسلت لك"), ("بعتهولك", "أرسلته لك"), ("بعتهالك", "أرسلتها لك"), ("بعتلي", "أرسل لي"),
    ("جهزهولي", "جهزه لي"), ("جهزهالي", "جهزها لي"), ("هاتلي", "أحضر لي"), ("هات", "أحضر"), ("شوف", "تحقق"), ("بص", "انظر"), ("استني", "انتظر"), ("استناني", "انتظرني"), ("قولي", "قل لي"), ("قوله", "قل له"), ("قولها", "قل لها"), ("قولهم", "قل لهم"), ("كلمني", "اتصل بي"), ("كلمه", "اتصل به"), ("كلمتك", "تحدثت معك"), ("خد", "خذ"), ("خليه", "اجعله"), ("خليها", "اجعلها"), ("خلينا", "دعنا"), ("خليني", "دعني"), ("حط", "ضع"), ("شيل", "احذف"), ("دوس", "اضغط"), ("روح", "اذهب"), ("سيب", "اترك"), ("سيبه", "اتركه"), ("سيبها", "اتركها"), ("تعالي", "تعال"),
    ("قالي", "قال لي"), ("قالك", "قال لك"), ("قالتلي", "قالت لي"), ("قلتلك", "قلت لك"), ("قلتله", "قلت له"), ("اقولك", "أقول لك"), ("تقولي", "تقول لي"), ("يقولي", "يقول لي"), ("تبعتلي", "ترسل لي"), ("يبعتلي", "يرسل لي"), ("انزلك", "أنزل إليك"), ("اجي", "آتي"), ("هاجي", "سآتي"), ("ييجي", "يأتي"), ("تيجي", "تأتي"), ("نيجي", "نأتي"), ("راجعلك", "سأعود إليك"),
];

/// The verbs whose «I will» («هبعت») and «I am» («بحمل») are known by their stem, and how the stem is written.
#[rustfmt::skip]
const DOES: &[(&str, &str)] = &[
    ("بعت", "رسل"), ("عدي", "مر"), ("قدر", "ستطيع"), ("كلم", "كلم"), ("روح", "ذهب"), ("عمل", "فعل"), ("كتب", "كتب"), ("شوف", "رى"), ("قول", "قول"), ("جيب", "حضر"), ("ستني", "نتظر"), ("ستنا", "نتظر"), ("اخد", "أخذ"), ("شتغل", "عمل"), ("كون", "كون"), ("رجع", "عود"), ("نزل", "نزل"),
    ("وصل", "صل"), ("ضيف", "ضيف"), ("غير", "غير"), ("جرب", "جرب"), ("شتري", "شتري"), ("بدا", "بدأ"), ("خلص", "نهي"), ("قفل", "غلق"), ("فتح", "فتح"), ("حاول", "حاول"), ("فضل", "بقى"), ("ذاكر", "درس"), ("راجع", "راجع"), ("سافر", "سافر"), ("قابل", "قابل"), ("جهز", "جهز"), ("حجز", "حجز"), ("دفع", "دفع"),
    ("سيب", "ترك"), ("شرح", "شرح"), ("طلب", "طلب"), ("عرف", "عرف"), ("فهم", "فهم"), ("قعد", "جلس"), ("نسي", "نسى"), ("نسا", "نس"), ("حط", "ضع"), ("شيل", "حذف"), ("تصل", "تصل"), ("صلح", "صلح"), ("حمل", "حمّل"), ("نشر", "نشر"), ("بص", "نظر"), ("دوس", "ضغط"), ("تاخر", "تأخر"), ("نام", "نام"), ("سال", "سأل"), ("فكر", "فكر"), ("دور", "بحث"), ("هنج", "توقف عن العمل"),
];

/// Not verbs, whatever they begin with.
#[rustfmt::skip]
const NOT: &[&str] = &["بيت", "بين", "بيان", "بيانات", "بيئه", "بيع", "بيض", "بيتزا", "بيتنا", "بيتي", "بيتك", "بيته", "بينا", "بينهم", "بينك", "بينه", "بيبي", "بتاع", "بتاعت", "بتوع", "بترول", "بتاعها", "بنت", "بنك", "بنات", "بناء", "بنزين", "بنتي", "بنطلون", "بنفس", "بنفسي", "بنفسك", "بتاعهم", "بنسبه", "بنجاح", "بتكلفه", "بتاريخ", "بيه", "بيها", "بيك", "بينما", "هنا", "هناك", "هيا", "هيئه", "هنيالك", "بعدي", "هتاف", "بيرو", "بيولوجي", "مشمش"];

const TO: [(&str, &str); 7] = [("لي", "لي"), ("لك", "لك"), ("لنا", "لنا"), ("لكم", "لكم"), ("لهم", "لهم"), ("لها", "لها"), ("له", "له")];

/// A verb's body after its first letter: its stem written plainly, and «...هولي» taken apart («ه لي»).
fn body(b: &str) -> String {
    let (mut b, mut to) = (b.to_string(), "");
    if b.chars().count() > 4 {
        for (e, w) in TO {
            if let Some(r) = b.strip_suffix(e) {
                // «يقول» and «يعمل» end so by themselves.
                if r.chars().count() >= 3 && !matches!(r, "قو" | "عم") {
                    (b, to) = (r.into(), w);
                    break;
                }
            }
        }
        if !to.is_empty() {
            for (e, w) in [("هو", "ه"), ("ها", "ها"), ("هم", "هم")] {
                if let Some(r) = b.strip_suffix(e) {
                    b = format!("{r}{w}");
                    break;
                }
            }
        }
    }
    if let Some((s, w)) = DOES.iter().find(|d| b.starts_with(d.0)) {
        let rest = &b[s.len()..];
        // «قولي»: say to me.
        let rest = if *s == "قول" && matches!(rest, "ي" | "ك" | "ه" | "ها" | "هم" | "نا") { format!(" ل{rest}") } else { rest.into() };
        b = format!("{w}{rest}");
    }
    if to.is_empty() { b } else { format!("{b} {to}") }
}

fn known(b: &str) -> bool {
    DOES.iter().any(|d| b.strip_prefix(d.0).is_some_and(|r| r.chars().count() <= 6))
}

/// One word that is not in the list. `not`: «مش» stood before it.
fn verb(e: &str, not: bool) -> Option<String> {
    if NOT.contains(&e) {
        return None;
    }
    let n = e.chars().count();
    let first = |s: &str| s.chars().next();
    let tail = |s: &str| s.chars().skip(1).collect::<String>();
    // ما...ش
    if n >= 5 && e.starts_with('م') && e.ends_with('ش') {
        let core = e.strip_prefix("ما").or(e.strip_prefix('م')).unwrap().strip_suffix('ش').unwrap();
        let (now, core) = core.strip_prefix('ب').filter(|r| r.starts_with(['ي', 'ت', 'ن', 'ا'])).map_or((false, core), |r| (true, r));
        let c = first(core)?;
        if now || matches!(c, 'ي' | 'ت') || c == 'ن' && !core.ends_with('ت') {
            return Some(format!("لا {c}{}", body(&tail(core))));
        }
        for (s, w) in [("قالي", "قال لي"), ("قالك", "قال لك"), ("قاله", "قال له"), ("قلتلي", "قلت لي"), ("قالتلي", "قالت لي")] {
            if core == s {
                return Some(format!("لم ي{}", w.replacen("قالت", "قل", 1).replacen("قال", "قل", 1).replacen("قلت", "قل", 1)));
            }
        }
        return Some(format!("ما {core}"));
    }
    // ه: what will be
    if let Some(r) = e.strip_prefix('ه').filter(|_| n >= 4) {
        let will = if not { "" } else { "س" };
        if known(r) {
            return Some(format!("{will}أ{}", body(r)));
        }
        if r.starts_with(['ي', 'ت', 'ن']) && n >= 5 {
            return Some(format!("{will}{}{}", first(r)?, body(&tail(r))));
        }
        // «هاني» is a name.
        if let Some(r) = r.strip_prefix('ا').filter(|r| known(r)) {
            return Some(format!("{will}أ{}", body(r)));
        }
    }
    // ب: what is
    if let Some(r) = e.strip_prefix('ب').filter(|_| n >= 4) {
        if known(r) && !r.starts_with(['ي', 'ت', 'ن']) {
            return Some(format!("أ{}", body(r)));
        }
        if r.starts_with(['ي', 'ت', 'ن']) && n >= 5 {
            return Some(format!("{}{}", first(r)?, body(&tail(r))));
        }
    }
    None
}

#[rustfmt::skip]
const HOURS: &[(&str, u32)] = &[("واحده", 1), ("اتنين", 2), ("تلاته", 3), ("اربعه", 4), ("خمسه", 5), ("سته", 6), ("سبعه", 7), ("تمانيه", 8), ("تسعه", 9), ("عشره", 10), ("حداشر", 11), ("اتناشر", 12)];

/// After «الساعة»: which hour and minute, and over how many words it was said.
fn hour(w: &[String]) -> Option<(String, usize)> {
    let first = w.first()?;
    let h = HOURS.iter().find(|h| h.0 == first).map(|h| h.1).or_else(|| first.parse().ok().filter(|n| (1..=12).contains(n)))?;
    let before = |m: u32, n: usize| Some((format!("{}:{}", if h == 1 { 12 } else { h - 1 }, 60 - m), n));
    let after = |m: u32, n: usize| Some((format!("{h}:{m:02}"), n));
    let part = |s: &str| match s {
        "ربع" => Some(15),
        "تلت" => Some(20),
        "نص" => Some(30),
        "خمسه" => Some(5),
        "عشره" => Some(10),
        _ => None,
    };
    if let (Some("الا"), Some(m)) = (w.get(1).map(String::as_str), w.get(2).and_then(|s| part(s))) {
        return before(m, 3);
    }
    if let Some(m) = w.get(1).and_then(|s| part(s.strip_prefix('و')?)) {
        return after(m, 2);
    }
    if let (Some("و"), Some(m)) = (w.get(1).map(String::as_str), w.get(2).and_then(|s| part(s))) {
        return after(m, 3);
    }
    after(0, 1)
}

pub fn plain(text: &str) -> String {
    text.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

fn line(text: &str) -> String {
    let letter = |c: char| c.is_alphanumeric() || ('\u{064B}'..='\u{0652}').contains(&c) || c == '\u{0640}';
    let words: Vec<&str> = text.split_whitespace().collect();
    // Each word: what stands before it, itself, what stands after it.
    let cut: Vec<(&str, &str, &str)> = words
        .iter()
        .map(|w| {
            let a = w.find(letter).unwrap_or(w.len());
            let b = w.rfind(letter).map_or(a, |i| i + w[i..].chars().next().unwrap().len_utf8());
            (&w[..a], &w[a..b], &w[b..])
        })
        .collect();
    let evens: Vec<String> = cut.iter().map(|c| even(c.1)).collect();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < cut.len() {
        let (n, s) = step(&cut, &evens, i);
        out.push(format!("{}{s}{}", cut[i].0, cut[i + n - 1].2));
        i += n;
    }
    out.join(" ")
}

/// What stands from the word `i` on: over how many words, and how it is written.
fn step(cut: &[(&str, &str, &str)], evens: &[String], i: usize) -> (usize, String) {
    // Words with a mark between them do not belong together.
    let whole = |n: usize| i + n <= cut.len() && cut[i..i + n - 1].iter().all(|c| c.2.is_empty());
    let e = evens[i].as_str();
    let (and, bare) = match e.strip_prefix(['و', 'ف']) {
        Some(r) if r.chars().count() >= 3 && !SAID.iter().any(|s| s.0 == e) => (&e[..'و'.len_utf8()], r),
        _ => ("", e),
    };
    if matches!(e, "الساعه" | "للساعه") && cut[i].2.is_empty() && i + 1 < cut.len() {
        let n = (1..=3).take_while(|&n| i + 1 + n <= cut.len() && cut[i + 1..i + n].iter().all(|c| c.2.is_empty())).last().unwrap_or(1);
        if let Some((t, n)) = hour(&evens[i + 1..i + 1 + n]) {
            return (n + 1, format!("{} {t}", if e == "الساعه" { "الساعة" } else { "إلى الساعة" }));
        }
    }
    let found = [3, 2, 1].into_iter().filter(|&n| whole(n)).find_map(|n| {
        let mut key = vec![bare];
        key.extend(evens[i + 1..i + n].iter().map(String::as_str));
        let key = key.join(" ");
        SAID.iter().find(|s| s.0 == key).map(|s| (n, s.1))
    });
    if let Some((n, s)) = found {
        return (n, format!("{and}{s}"));
    }
    // «الزرار ده»: this button.
    if whole(2) && bare.starts_with("ال") {
        let this = match evens[i + 1].as_str() {
            "ده" | "دا" => "هذا",
            "دي" => "هذه",
            "دول" => "هؤلاء",
            _ => "",
        };
        if !this.is_empty() {
            let noun = SAID.iter().find(|s| s.0 == bare).map_or(cut[i].1.strip_prefix(and).unwrap_or(cut[i].1), |s| s.1);
            return (2, format!("{and}{this} {noun}"));
        }
    }
    if e == "مش" && whole(2) {
        if let Some(v) = evens[i + 1].strip_prefix('ه').and_then(|_| verb(&evens[i + 1], true)) {
            return (2, format!("لن {v}"));
        }
    }
    let one = match bare {
        "ده" | "دا" => Some("هذا".into()),
        "دي" => Some("هذه".into()),
        "مش" => Some("ليس".into()),
        _ => verb(bare, false),
    };
    match one {
        Some(s) => (1, format!("{and}{s}")),
        None => (1, cut[i].1.into()),
    }
}

/// The hours in a text, to see that a translation kept them.
pub fn hours(s: &str) -> Vec<String> {
    let c: Vec<char> = s.chars().collect();
    let mut v: Vec<String> = (1..c.len().saturating_sub(2))
        .filter(|&i| c[i] == ':' && c[i - 1].is_ascii_digit() && c[i + 1].is_ascii_digit() && c[i + 2].is_ascii_digit())
        .map(|i| {
            let from = if i >= 2 && c[i - 2].is_ascii_digit() { i - 2 } else { i - 1 };
            c[from..i + 3].iter().collect::<String>().trim_start_matches('0').to_string()
        })
        .collect();
    v.sort();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn egyptian_said_plainly() {
        for (a, b) in [
            ("ماتبعتش الرسالة دي دلوقتي، استنى لما أقولك.", "لا ترسل هذه الرسالة الآن، انتظر لما أقول لك."),
            ("الاجتماع الساعة ستة إلا ربع بكرة.", "الاجتماع الساعة 5:45 غدا."),
            ("بتطلع الساعة تسعة وربع", "تطلع الساعة 9:15"),
            ("الساعة واحدة إلا تلت", "الساعة 12:40"),
            ("أنا مش هقدر آجي", "أنا لن أستطيع آتي"),
            ("هبعتهولك بكرة", "سأرسله لك غدا"),
            ("متدوسش على الزرار ده غير لما تاخد نسخة", "لا تضغط على هذا الزرار إلا بعد أن تاخد نسخة"),
            ("ماعرفتش أفتحه", "ما عرفت أفتحه"),
            ("ليه مابتقوليش الحقيقة؟", "لماذا لا تقول لي الحقيقة؟"),
        ] {
            assert_eq!(plain(a), b);
        }
    }

    #[test]
    fn plain_arabic_stays() {
        for s in ["البيت بين البنك والبحر.", "هنا بنت وهناك بيانات", "هدية من هاني", "محمد كتب التقرير، ثم سافر.\nسطر", "Please open the file"] {
            assert_eq!(plain(s), s);
        }
    }

    #[test]
    fn hours_are_found() {
        assert_eq!(hours("at 5:45 or 09:15, 12:00."), ["12:00", "5:45", "9:15"]);
        assert!(hours("a: 5, 3:1").is_empty());
    }
}
