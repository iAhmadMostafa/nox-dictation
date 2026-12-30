//! What the engine hears: cargo run --release --example words -- <folder of the models> <any sound>...
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let t = Instant::now();
    let e = nox::hear::Engine::new(a[0].as_ref());
    e.load(nox::hear::Lang::Ar).unwrap();
    println!("woke in {} ms", t.elapsed().as_millis());
    for f in &a[1..] {
        let name = f.rsplit(['/', '\\']).next().unwrap();
        let mut pcm = Vec::new();
        let read = nox::sound::Sound::open(f.as_ref()).and_then(|mut s| {
            while let Some(p) = s.next()? {
                pcm.extend(p);
            }
            Ok(s.length)
        });
        let Ok(length) = read else {
            println!("{name} | not a sound: {}", read.unwrap_err());
            continue;
        };
        let t = Instant::now();
        let r = e.clip(&pcm, None);
        println!("{name} | {:.1} s (it says {length:.1}) in {} ms | {:?}", pcm.len() as f32 / 16000.0, t.elapsed().as_millis(), r);
    }
}
