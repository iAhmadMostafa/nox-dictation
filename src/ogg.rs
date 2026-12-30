//! Voice notes (.ogg, .opus). Windows can play what is in them, but not the box they come in: so the sound is moved, untouched,
//! into a box that it opens (WebM), in memory.

/// The packets of the first stream of an Ogg file, with the place (in samples) that their page ends at.
fn packets(b: &[u8]) -> Option<Vec<(Vec<u8>, u64)>> {
    let (mut all, mut open, mut serial, mut at) = (Vec::new(), Vec::new(), None, 0);
    while let Some(h) = b.get(at..at + 27) {
        if &h[..4] != b"OggS" || h[4] != 0 {
            return None;
        }
        let place = u64::from_le_bytes(h[6..14].try_into().unwrap());
        let id = u32::from_le_bytes(h[14..18].try_into().unwrap());
        let sizes = b.get(at + 27..at + 27 + h[26] as usize)?;
        let mut p = at + 27 + sizes.len();
        let ours = *serial.get_or_insert(id) == id;
        for &n in sizes {
            // A file cut short still gives what it has.
            let Some(part) = b.get(p..p + n as usize) else { return Some(all) };
            p += n as usize;
            if ours {
                open.extend_from_slice(part);
                if n < 255 {
                    all.push((std::mem::take(&mut open), place));
                }
            }
        }
        at = p;
    }
    Some(all)
}

/// One element of Matroska: its name, its size, what is in it.
fn el(id: u32, body: &[u8]) -> Vec<u8> {
    let mut o: Vec<u8> = id.to_be_bytes().iter().copied().skip_while(|&x| x == 0).collect();
    o.extend(&((body.len() as u64) | 1 << 56).to_be_bytes());
    o.extend(body);
    o
}

fn num(id: u32, v: u64) -> Vec<u8> {
    el(id, &v.to_be_bytes())
}

fn real(id: u32, v: f64) -> Vec<u8> {
    el(id, &v.to_be_bytes())
}

/// How many samples, at 48 kHz, an Opus packet holds: its first byte says it (RFC 6716, 3.1).
fn opus_length(p: &[u8]) -> u64 {
    let Some(&t) = p.first() else { return 0 };
    let c = t >> 3;
    let frame = match c {
        0..12 => [480, 960, 1920, 2880][(c & 3) as usize],
        12..16 => [480, 960][(c & 1) as usize],
        _ => [120, 240, 480, 960][(c & 3) as usize],
    };
    frame * match t & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => (p.get(1).unwrap_or(&0) & 63) as u64,
    }
}

/// The same sound as WebM; `None` when it is not an Ogg file of Opus or Vorbis.
pub fn webm(b: &[u8]) -> Option<Vec<u8>> {
    let all = packets(b)?;
    let first = &all.first()?.0;
    let (codec, private, rate, channels, skip) = if first.starts_with(b"OpusHead") && first.len() >= 19 {
        ("A_OPUS", first.clone(), 48000, first[9], 2)
    } else if first.starts_with(b"\x01vorbis") && first.len() >= 30 && all.len() > 3 {
        // Its three headers together, the first two with their sizes before them.
        let mut p = vec![2];
        for h in &all[..2] {
            p.extend(std::iter::repeat_n(255, h.0.len() / 255));
            p.push((h.0.len() % 255) as u8);
        }
        all[..3].iter().for_each(|h| p.extend(&h.0));
        ("A_VORBIS", p, u32::from_le_bytes(first[12..16].try_into().unwrap()), first[11], 3)
    } else {
        return None;
    };
    if rate == 0 || channels == 0 || all.len() <= skip {
        return None;
    }
    let sound = &all[skip..];
    // When each packet begins: Opus says how long each is; for Vorbis, spread over its page.
    let mut starts = Vec::with_capacity(sound.len());
    let mut now = 0u64;
    let mut i = 0;
    while i < sound.len() {
        let n = sound[i..].iter().take_while(|p| p.1 == sound[i].1).count();
        for k in 0..n {
            starts.push(if codec == "A_OPUS" { now } else { now + sound[i].1.saturating_sub(now) * k as u64 / n as u64 });
            if codec == "A_OPUS" {
                now += opus_length(&sound[i + k].0);
            }
        }
        if codec != "A_OPUS" && sound[i].1 != u64::MAX {
            now = now.max(sound[i].1);
        }
        i += n;
    }
    let ms = |s: u64| s * 1000 / rate as u64;
    let audio = [real(0xB5, rate as f64), num(0x9F, channels as u64)].concat();
    let track = [num(0xD7, 1), num(0x73C5, 1), num(0x83, 2), el(0x86, codec.as_bytes()), el(0x63A2, &private), el(0xE1, &audio)].concat();
    let info = [num(0x2AD7B1, 1_000_000), real(0x4489, ms(now) as f64), el(0x4D80, b"nox"), el(0x5741, b"nox")].concat();
    let mut segment = [el(0x1549A966, &info), el(0x1654AE6B, &el(0xAE, &track))].concat();
    let mut i = 0;
    while i < sound.len() {
        let base = ms(starts[i]);
        let mut cluster = num(0xE7, base);
        while i < sound.len() && ms(starts[i]) - base < 5000 {
            let mut block = vec![0x81];
            block.extend(((ms(starts[i]) - base) as i16).to_be_bytes());
            block.push(0x80);
            block.extend(&sound[i].0);
            cluster.extend(el(0xA3, &block));
            i += 1;
        }
        segment.extend(el(0x1F43B675, &cluster));
    }
    let head = [num(0x4286, 1), num(0x42F7, 1), num(0x42F2, 4), num(0x42F3, 8), el(0x4282, b"webm"), num(0x4287, 4), num(0x4285, 2)].concat();
    Some([el(0x1A45DFA3, &head), el(0x18538067, &segment)].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(place: u64, parts: &[&[u8]]) -> Vec<u8> {
        let mut o = b"OggS\0\0".to_vec();
        o.extend(place.to_le_bytes());
        o.extend([7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let sizes: Vec<u8> = parts.iter().flat_map(|p| std::iter::repeat_n(255, p.len() / 255).chain([(p.len() % 255) as u8])).collect();
        o.push(sizes.len() as u8);
        o.extend(sizes);
        parts.iter().for_each(|p| o.extend(*p));
        o
    }

    #[test]
    fn a_voice_note_changes_its_box_only() {
        let long = [0x48u8; 600]; // 20 ms of speech
        let note = [page(0, &[b"OpusHead\x01\x01\0\0\x80\xbb\0\0\0\0\0"]), page(0, &[b"OpusTags"]), page(1920, &[&long, &[0x48, 1, 2]])].concat();
        let w = webm(&note).unwrap();
        assert!(w.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]));
        for part in [&long[..], b"A_OPUS", b"OpusHead", &[0x81, 0, 20, 0x80, 0x48, 1, 2]] {
            assert!(w.windows(part.len()).any(|x| x == part));
        }
        assert_eq!(opus_length(&long), 960);
    }

    #[test]
    fn what_is_not_one_is_left_alone() {
        assert!(webm(b"RIFF....WAVE").is_none() && webm(b"").is_none() && webm(b"OggS").is_none());
        assert!(webm(&page(0, &[b"\x80theora"])).is_none());
        for n in 0..60 {
            let _ = webm(&page(0, &[b"OpusHead\x01\x01\0\0\x80\xbb\0\0\0\0\0"])[..n.min(46)]);
        }
    }
}
