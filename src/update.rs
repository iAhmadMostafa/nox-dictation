//! A newer version, from the program's own page on GitHub. This, and a language somebody asks for, is all it ever
//! asks of the network.

use crate::win::{self, w};
use std::{path::PathBuf, ptr::{null, null_mut}};
use windows_sys::Win32::{Networking::WinHttp::*, Security::Cryptography::*};

pub const PAGE: &str = "https://github.com/iAhmadMostafa/nox-dictation";
const LATEST: &str = "/repos/iAhmadMostafa/nox-dictation/releases/latest";
const SETUP: &str = "NoxDictation-Setup.exe";

#[derive(Debug, PartialEq)]
pub enum Why {
    Net,
    Busy,
    Damaged,
}

pub enum Told {
    Newest,
    /// There is one: its number and its size.
    Found(String, u64),
    Part(f32),
    /// Here, checked, and ready to be run.
    Ready(PathBuf),
    Failed(Why),
}

#[derive(Debug, PartialEq)]
struct Release {
    tag: String,
    size: u64,
    sha256: String,
    path: String,
}

/// The value after a name, in the first place from `s` on.
fn field<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let i = s.find(&format!("\"{name}\""))? + name.len() + 2;
    let v = s[i..].trim_start().strip_prefix(':')?.trim_start();
    match v.strip_prefix('"') {
        Some(v) => v.split('"').next(),
        None => v.split([',', '}']).next().map(str::trim),
    }
}

fn release(json: &str) -> Option<Release> {
    let at = json.match_indices("\"name\"").map(|m| &json[m.0..]).find(|s| field(s, "name") == Some(SETUP))?;
    let sha256 = field(at, "digest")?.strip_prefix("sha256:")?.to_lowercase();
    let path = field(at, "browser_download_url")?.strip_prefix("https://github.com")?.to_string();
    let ours = PAGE.strip_prefix("https://github.com").unwrap();
    let whole = sha256.len() == 64 && path.starts_with(&format!("{ours}/releases/download/"));
    whole.then_some(Release { tag: field(json, "tag_name")?.to_string(), size: field(at, "size")?.parse().ok()?, sha256, path })
}

fn number(v: &str) -> Vec<u32> {
    v.trim_start_matches('v').split('.').map(|n| n.parse().unwrap_or(0)).collect()
}

struct H(*mut std::ffi::c_void);
impl Drop for H {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

/// A whole file of a known size. A line that breaks is taken up again from where it was: here lines break often.
pub fn fetch(host: &str, path: &str, size: u64, mut tell: impl FnMut(u64)) -> Result<Vec<u8>, Why> {
    let mut b: Vec<u8> = Vec::with_capacity(size as usize);
    let mut idle = 0;
    loop {
        let had = b.len() as u64;
        let r = get(host, path, had, size - had, |c| {
            b.extend_from_slice(c);
            tell(b.len() as u64);
            true
        });
        if b.len() as u64 == size {
            return Ok(b);
        }
        // Nothing came five times one after another: then there is truly no line.
        idle = if b.len() as u64 > had { 0 } else { idle + 1 };
        if idle >= 5 || matches!(r, Err(Why::Busy)) {
            return Err(r.err().unwrap_or(Why::Net));
        }
        std::thread::sleep(std::time::Duration::from_millis(400 << idle));
    }
}

/// `from`: the first byte that is wanted.
fn get(host: &str, path: &str, from: u64, most: u64, mut take: impl FnMut(&[u8]) -> bool) -> Result<(), Why> {
    unsafe {
        let s = H(WinHttpOpen(w("NoxDictation").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0));
        let c = H(WinHttpConnect(s.0, w(host).as_ptr(), 443, 0));
        let r = H(WinHttpOpenRequest(c.0, w("GET").as_ptr(), w(path).as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE));
        let range = w(&format!("Range: bytes={from}-"));
        let (head, n) = if from > 0 { (range.as_ptr(), range.len() as u32 - 1) } else { (null(), 0) };
        if r.0.is_null() || WinHttpSendRequest(r.0, head, n, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(r.0, null_mut()) == 0 {
            return Err(Why::Net);
        }
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), &mut code as *mut u32 as _, &mut n, null_mut());
        match code {
            200 if from == 0 => {}
            206 if from > 0 => {}
            403 | 429 => return Err(Why::Busy),
            _ => return Err(Why::Net),
        }
        let (mut b, mut all) = (vec![0u8; 1 << 16], 0u64);
        loop {
            let mut n = 0u32;
            if WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n) == 0 {
                return Err(Why::Net);
            }
            all += n as u64;
            if n == 0 {
                return Ok(());
            }
            if all > most || !take(&b[..n as usize]) {
                return Err(Why::Damaged);
            }
        }
    }
}

/// What git calls a file with this in it.
pub fn git_hash(b: &[u8]) -> String {
    let (mut h, mut o) = (null_mut(), [0u8; 20]);
    unsafe {
        BCryptCreateHash(BCRYPT_SHA1_ALG_HANDLE, &mut h, null_mut(), 0, null(), 0, 0);
        for p in [format!("blob {}\0", b.len()).as_bytes(), b] {
            BCryptHashData(h, p.as_ptr(), p.len() as u32, 0);
        }
        BCryptFinishHash(h, o.as_mut_ptr(), 20, 0);
        BCryptDestroyHash(h);
    }
    o.iter().map(|b| format!("{b:02x}")).collect()
}

pub struct Sha256(BCRYPT_HASH_HANDLE);

impl Default for Sha256 {
    fn default() -> Sha256 {
        let mut h = null_mut();
        unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut h, null_mut(), 0, null(), 0, 0) };
        Sha256(h)
    }
}

impl Sha256 {
    pub fn add(&mut self, b: &[u8]) {
        for b in b.chunks(1 << 30) {
            unsafe { BCryptHashData(self.0, b.as_ptr(), b.len() as u32, 0) };
        }
    }

    pub fn end(self) -> String {
        let mut o = [0u8; 32];
        unsafe { BCryptFinishHash(self.0, o.as_mut_ptr(), 32, 0) };
        o.iter().map(|b| format!("{b:02x}")).collect()
    }
}

impl Drop for Sha256 {
    fn drop(&mut self) {
        unsafe { BCryptDestroyHash(self.0) };
    }
}

pub fn sha256(b: &[u8]) -> String {
    let mut h = Sha256::default();
    h.add(b);
    h.end()
}

/// Looks for a newer version, and with `bring` downloads it and checks that it is whole.
pub fn look(bring: bool, tell: impl Fn(Told)) {
    tell((|| -> Result<Told, Why> {
        let mut json = Vec::new();
        get("api.github.com", LATEST, 0, 1 << 20, |b| {
            json.extend_from_slice(b);
            true
        })?;
        let r = release(&String::from_utf8_lossy(&json)).ok_or(Why::Damaged)?;
        if number(&r.tag) <= number(env!("CARGO_PKG_VERSION")) {
            return Ok(Told::Newest);
        }
        if !bring {
            return Ok(Told::Found(r.tag.trim_start_matches('v').into(), r.size));
        }
        let dir = std::env::temp_dir().join(format!("nox-dictation-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|_| Why::Damaged)?;
        let to = dir.join(SETUP);
        let mut told = 0;
        let got = fetch("github.com", &r.path, r.size, |n| {
            if n - told > r.size / 100 {
                told = n;
                tell(Told::Part(n as f32 / r.size as f32));
            }
        });
        if got.as_ref().is_ok_and(|b| sha256(b) == r.sha256 && std::fs::write(&to, b).is_ok()) {
            return Ok(Told::Ready(to));
        }
        let _ = std::fs::remove_dir_all(&dir);
        Err(got.err().unwrap_or(Why::Damaged))
    })()
    .unwrap_or_else(Told::Failed));
}

/// The setup file of the last update has done its work.
pub fn tidy() {
    for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with("nox-dictation-") && e.path().join(SETUP).is_file() {
            let _ = std::fs::remove_file(e.path().join(SETUP));
            let _ = std::fs::remove_dir(e.path());
        }
    }
}

/// Days since 1970, to know when it was last asked.
fn today() -> u32 {
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) / 86400) as u32
}

pub fn a_week_has_passed() -> bool {
    today() >= win::read_number(crate::kept::KEY, "Looked").unwrap_or(0) + 7
}

pub fn looked() {
    win::write_number(crate::kept::KEY, "Looked", today());
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn json(url: &str, digest: &str) -> String {
        format!(r#"{{"url":"x","tag_name": "v1.2.0","name":"Nox Dictation 1.2","assets":[{{"name":"other.zip","size":3,"digest":"sha256:00","browser_download_url":"x"}},{{"url":"y","name": "{SETUP}","label":null,"uploader":{{"login":"a"}},"size": 77,"digest":"{digest}","browser_download_url":"{url}"}}]}}"#)
    }

    #[test]
    fn a_release_is_read() {
        let r = release(&json(&format!("{PAGE}/releases/download/v1.2.0/{SETUP}"), &format!("sha256:{HASH}"))).unwrap();
        assert_eq!((r.tag.as_str(), r.size, r.sha256.as_str()), ("v1.2.0", 77, HASH));
        assert!(number(&r.tag) > number("1.1.9") && number("1.10.0") > number("1.9.0") && number("v1.2.0") <= number("1.2.0"));
    }

    #[test]
    fn a_file_from_elsewhere_or_without_its_hash_is_not() {
        assert_eq!(release(&json("https://github.com/someone/else/releases/download/v1/x.exe", &format!("sha256:{HASH}"))), None);
        assert_eq!(release(&json("https://example.com/x.exe", &format!("sha256:{HASH}"))), None);
        assert_eq!(release(&json(&format!("{PAGE}/releases/download/v1.2.0/{SETUP}"), "")), None);
        assert_eq!(release("{}"), None);
    }

    #[test]
    fn hashes() {
        assert_eq!(sha256(b"abc"), HASH);
        assert_eq!(git_hash(b"hello\n"), "ce013625030ba8dba906f756967f9e9ca394464a");
    }
}
