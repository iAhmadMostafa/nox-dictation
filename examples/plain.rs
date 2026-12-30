//! Egyptian said plainly, line by line, as the translator is given it: plain <a text file>
fn main() {
    for l in std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap().lines() {
        println!("{}", nox::plain::plain(l));
    }
}
