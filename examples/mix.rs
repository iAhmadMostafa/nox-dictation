//! What each language's model hears, word by word with its time and how sure it is.
use tinyasr::{Models, Transcription};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = std::path::PathBuf::from(&a[0]);
    let load = |l: &str| { let mut m = Models::load_file(nox::tongues::file(&d, nox::tongues::Lang::of(l).unwrap().it().pack), d.join("silero_vad.onnx")).unwrap(); m.set_threads(4); m };
    let (ar, en) = (load("ar"), load("en"));
    for f in &a[1..] {
        let b = std::fs::read(f).unwrap();
        let pcm: Vec<f32> = b[44..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
        println!("# {}", f.rsplit('/').next().unwrap());
        for (n, m, l) in [("ar", &ar, "ar-EG"), ("en", &en, "en")] {
            let t0 = std::time::Instant::now();
            let mut t = Transcription::new(m, l, 4).unwrap();
            t.push(&pcm); t.finish();
            let mut o = String::new();
            while let Some(ws) = t.next() { for w in ws { o += &format!(" {}[{:.2}-{:.2}]", w.text, w.start, w.end); } }
            println!("{n} {}ms{o}", t0.elapsed().as_millis());
        }
    }
}
