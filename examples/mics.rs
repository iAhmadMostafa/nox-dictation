//! Which microphones Windows gives, and how loud each hears for two seconds. Nothing is kept.
use nox::mic::{Mic, inputs};
use std::{thread::sleep, time::Duration};
fn main() {
    // With sounds after it: in how many of them is a voice, as they are and much quieter?
    let files: Vec<String> = std::env::args().skip(1).collect();
    if !files.is_empty() {
        for quiet in [1.0, 0.3, 0.1] {
            let mut none = Vec::new();
            for f in &files {
                let b = std::fs::read(f).unwrap();
                let pcm: Vec<i16> = b[44..].chunks_exact(2).map(|c| (i16::from_le_bytes([c[0], c[1]]) as f32 * quiet) as i16).collect();
                if nox::mic::voice_in(&pcm) == 0.0 {
                    none.push(f.rsplit('/').next().unwrap().to_string());
                }
            }
            println!("x{quiet}: no voice in {} of {}: {:?}", none.len(), files.len(), &none[..none.len().min(8)]);
        }
        return;
    }
    let was = nox::kept::mic();
    for i in inputs() {
        nox::kept::set_mic(Some(&i.id));
        let m = Mic::open(None, None);
        let mut v = Vec::new();
        for _ in 0..40 {
            sleep(Duration::from_millis(50));
            v.push(20.0 * m.level().max(1e-6).log10());
        }
        let (name, failed) = (m.name(), m.failed());
        let (pcm, silent) = m.stop();
        println!("{}", v.iter().map(|x| format!("{x:.0}")).collect::<Vec<_>>().join(" "));
        // The same as a stream, as the page of microphones hears it.
        let t = Mic::open(None, Some(Box::new(|_| {})));
        sleep(Duration::from_millis(1500));
        println!("as a stream: {:.0} dB", 20.0 * t.level().max(1e-6).log10());
        t.leave();
        v.sort_by(f32::total_cmp);
        println!("{i:?}\n  heard through {name}, failed {failed}, {} samples, no voice {silent}, dB low {:.0} middle {:.0} high {:.0}", pcm.len(), v[2], v[20], v[38]);
    }
    nox::kept::set_mic(was.as_deref());
}
