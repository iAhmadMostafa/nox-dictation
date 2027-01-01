//! Arabic with its English words in Arabic letters, and in their own: which is translated better?
use nox::{tongues::{ARABIC, ENGLISH}, turn::Turner};
fn main() {
    let t = Turner::load(std::env::args().nth(1).unwrap().as_ref(), 4).unwrap();
    for s in [
        ["أنا اشتغلت زمان في فوتوجرافي، يعني في شركة سياحة.", "أنا اشتغلت زمان في photography، يعني في شركة سياحة."],
        ["كنت بتعامل مع إير كرافت سيستمز، وإزاي الطيارات بالفانكشن والميكانيكال سيستم بتاعها.", "كنت بتعامل مع aircraft systems، وإزاي الطيارات بال function وال mechanical system بتاعها."],
        ["طيب، ممكن تحكيلنا عن الديلي روتين بتاعك؟", "طيب، ممكن تحكيلنا عن ال daily routine بتاعك؟"],
        ["محتاج تبعتلي الريبورت قبل الديدلاين.", "محتاج تبعتلي ال report قبل ال deadline."],
        ["عندي ميتنج بكرة الساعة 10 مع المانجر.", "عندي meeting بكرة الساعة 10 مع ال manager."],
        ["فإكسبيرينس رهيبة جدا، خسارة إن حد يفوتها.", "ف experience رهيبة جدا، خسارة إن حد يفوتها."],
    ] { for x in s { println!("{:?}", t.turn(x, ARABIC, ENGLISH).map(|r| r.0)); } println!(); }
}
