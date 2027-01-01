//! Words from a file, one on a line: which of them would the built-in terms change?
fn main() {
    let t = nox::mine::Mine::terms(nox::mix::TERMS);
    for l in std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap().lines() {
        let mut m = t.mend(l);
        if m == l {
            let w = l.split(' ').map(|t| tinyasr::Word { text: t.into(), start: 0.0, end: 0.0, join: false }).collect();
            m = nox::mix::rest(nox::mix::whole(w, |_| false), |_| false).iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
        }
        if m != l { println!("{l} -> {m}"); }
    }
}
