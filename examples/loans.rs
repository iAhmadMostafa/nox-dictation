//! Which of these Arabic spellings sound like an English word? For cleaning the list of Arabic words.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (of, n): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    for l in std::fs::read_to_string(&a[1]).unwrap().lines().skip(n).step_by(of) {
        if let Some(e) = nox::mix::by_sound(l, 4).filter(|e| !e.contains(' ')) { println!("{l} {e}"); }
    }
}
