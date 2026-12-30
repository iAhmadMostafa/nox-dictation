//! What the engine hears: cargo run --release --example words -- <folder of the models> [--free | --srt] <any sound>...
//! --free: as hands free hears it, a sentence at a time; --srt: as a recording, with its subtitles.
use nox::{hear::subtitles, job::{self, Ask, Told}};
use std::{sync::mpsc::channel, time::Instant};

fn sound(f: &str) -> Result<Vec<f32>, String> {
    let (mut s, mut pcm) = (nox::sound::Sound::open(f.as_ref())?, Vec::new());
    while let Some(p) = s.next()? {
        pcm.extend(p);
    }
    Ok(pcm)
}

fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let dir = a.remove(0);
    let (free, srt) = (a[0] == "--free", a[0] == "--srt");
    if free || srt {
        a.remove(0);
        let (to, told) = channel();
        let ask = job::start(dir.into(), move |t| drop(to.send(t)));
        for f in &a {
            println!("== {}", f.rsplit(['/', '\\']).next().unwrap());
            let t = Instant::now();
            if srt {
                ask.send(Ask::File(f.into(), None)).unwrap();
            } else {
                let mut pcm: Vec<i16> = sound(f).unwrap().iter().map(|v| (v * 32767.0) as i16).collect();
                pcm.extend(vec![3; 16_000 * 9]);
                ask.send(Ask::Free { lang: None, turn: false, patience: 8 }).unwrap();
                pcm.chunks(800).for_each(|p| ask.send(Ask::More(p.to_vec())).unwrap());
            }
            for x in &told {
                match x {
                    Told::Said(s, _) => println!("  {s}"),
                    Told::Over => break,
                    Told::File(r, _) => {
                        let (text, lines, lang, _, _) = r.unwrap();
                        println!("{:?}\n{text}\n--\n{}", lang.it().code, subtitles(&lines));
                        break;
                    }
                    _ => {}
                }
            }
            println!("  in {} ms", t.elapsed().as_millis());
        }
        return;
    }
    let t = Instant::now();
    let e = nox::hear::Engine::new(dir.as_ref());
    e.load(nox::tongues::ARABIC).unwrap();
    println!("woke in {} ms", t.elapsed().as_millis());
    for f in &a {
        let name = f.rsplit(['/', '\\']).next().unwrap();
        match sound(f) {
            Err(e) => println!("{name} | not a sound: {e}"),
            Ok(pcm) => {
                let t = Instant::now();
                let r = e.clip(&pcm, None);
                println!("{name} | {:.1} s in {} ms | {:?}", pcm.len() as f32 / 16000.0, t.elapsed().as_millis(), r.map(|r| r.into_iter().map(|p| (p.0, p.1.it().code)).collect::<Vec<_>>()));
            }
        }
    }
}
