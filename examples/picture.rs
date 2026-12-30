//! The orb as a picture, for the icon and the page: picture <size> <t> <voice> <turn> <twist> <flash> <file> (raw BGRA, multiplied).
use nox::orb::{Orb, Pose};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let f = |i: usize| a[i].parse::<f32>().unwrap();
    let n = f(0) as usize;
    let (mut o, mut p) = (Orb::new(n), vec![0u32; n * n]);
    for _ in 0..40 {
        o.draw(&mut p, n, Pose { t: f(1), voice: f(2), grow: 1.0, turn: f(3), twist: f(4), flash: f(5) });
    }
    std::fs::write(&a[6], p.iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
}
