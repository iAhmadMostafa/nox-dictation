//! Putting the program on a computer and taking it off again. The setup file is the program itself with the engine's models
//! laid after it; for this person only, so Windows asks for no administrator.

use crate::{com, kept::{KEY, NAME, RUN}, update::sha256, win::{self, Com, Held, w}};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::{Win32::{Foundation::*, System::{Com::*, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}}, core::GUID};

pub const EXE: &str = "NoxDictation.exe";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Nox Dictation";
const SIGN: &[u8; 8] = b"NOXPACK1";

/// What is laid after the program: each file's name, its size as it lies here (gzip when its name says so) and its hash.
pub struct Pack {
    file: File,
    program: u64,
    parts: Vec<(String, u64, String)>,
}

pub fn pack() -> Option<Pack> {
    open(&std::env::current_exe().ok()?).ok()?
}

fn open(p: &Path) -> io::Result<Option<Pack>> {
    let mut file = File::open(p)?;
    let end = file.seek(SeekFrom::End(0))?;
    let mut tail = [0u8; 24];
    if end < 24 {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(end - 24))?;
    file.read_exact(&mut tail)?;
    if &tail[16..] != SIGN {
        return Ok(None);
    }
    let n = |i: usize| u64::from_le_bytes(tail[i..i + 8].try_into().unwrap());
    let (program, list) = (n(0), n(8));
    let bad = || io::Error::other("a damaged setup file");
    if list > 1 << 16 || program + list + 24 > end {
        return Err(bad());
    }
    file.seek(SeekFrom::Start(end - 24 - list))?;
    let mut text = vec![0u8; list as usize];
    file.read_exact(&mut text)?;
    let mut parts = Vec::new();
    for l in String::from_utf8(text).map_err(|_| bad())?.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        let [name, size, hash] = f[..] else { return Err(bad()) };
        if name.contains("..") || name.starts_with(['/', '\\']) || name.contains(':') {
            return Err(bad());
        }
        parts.push((name.into(), size.parse().map_err(|_| bad())?, hash.into()));
    }
    if program + parts.iter().map(|p| p.1).sum::<u64>() + list + 24 != end {
        return Err(bad());
    }
    Ok(Some(Pack { file, program, parts }))
}

/// Used when the setup file is made: `program`, then each file.
pub fn make(program: &[u8], files: &[(String, Vec<u8>)], to: &mut impl Write) -> io::Result<()> {
    let mut list = String::new();
    to.write_all(program)?;
    for (name, b) in files {
        to.write_all(b)?;
        list += &format!("{name}\t{}\t{}\n", b.len(), sha256(b));
    }
    to.write_all(list.as_bytes())?;
    to.write_all(&(program.len() as u64).to_le_bytes())?;
    to.write_all(&(list.len() as u64).to_le_bytes())?;
    to.write_all(SIGN)
}

pub fn gunzip(b: &[u8]) -> io::Result<Vec<u8>> {
    let bad = || io::Error::other("a damaged file");
    if b.len() < 18 || b[..3] != [0x1F, 0x8B, 8] || b[3] & !8 != 0 {
        return Err(bad());
    }
    let start = if b[3] & 8 != 0 { 11 + b[10..].iter().position(|&c| c == 0).ok_or_else(bad)? } else { 10 };
    let size = u32::from_le_bytes(b[b.len() - 4..].try_into().unwrap()) as usize;
    let o = miniz_oxide::inflate::decompress_to_vec_with_limit(&b[start..b.len() - 8], size).map_err(|_| bad())?;
    if o.len() == size { Ok(o) } else { Err(bad()) }
}

pub fn home() -> PathBuf {
    folder(&FOLDERID_LocalAppData).join("Programs").join(NAME)
}

fn folder(id: &GUID) -> PathBuf {
    unsafe {
        let mut p = null_mut();
        let r = SHGetKnownFolderPath(id, 0, null_mut(), &mut p);
        let mut n = 0;
        while r == 0 && *p.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(if n > 0 { std::slice::from_raw_parts(p, n) } else { &[] });
        CoTaskMemFree(p as _);
        s.into()
    }
}

fn links() -> [PathBuf; 2] {
    [folder(&FOLDERID_Programs), folder(&FOLDERID_Desktop)].map(|d| d.join(format!("{NAME}.lnk")))
}

fn link(at: &Path, exe: &Path) {
    const SHELL_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
    const LINK_W: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
    const FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
    unsafe {
        CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        let (mut l, mut f) = (Held(null_mut()), Held(null_mut()));
        if CoCreateInstance(&SHELL_LINK, null_mut(), CLSCTX_INPROC_SERVER, &LINK_W, &mut l.0) == 0 {
            com!(l.0, 20, (*const u16), w(&exe.to_string_lossy()).as_ptr());
            com!(l.0, 9, (*const u16), w(&exe.parent().unwrap().to_string_lossy()).as_ptr());
            if com!(l.0, 0, (*const GUID, *mut Com), &FILE, &mut f.0) == 0 {
                com!(f.0, 6, (*const u16, i32), w(&at.to_string_lossy()).as_ptr(), 1);
            }
        }
    }
}

/// The program that is running now is asked to close, and waited for.
pub fn close_running() {
    unsafe {
        let h = FindWindowW(w("NoxDictation.Core").as_ptr(), null());
        if h.is_null() {
            return;
        }
        let mut id = 0;
        GetWindowThreadProcessId(h, &mut id);
        if id == GetCurrentProcessId() {
            return;
        }
        let p = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, id);
        PostMessageW(h, crate::app::QUIT, 0, 0);
        if !p.is_null() {
            if WaitForSingleObject(p, 6000) != WAIT_OBJECT_0 {
                TerminateProcess(p, 0);
                WaitForSingleObject(p, 2000);
            }
            CloseHandle(p);
        }
    }
}

pub fn put(to: &Path, b: &[u8]) -> io::Result<()> {
    if let Some(d) = to.parent() {
        fs::create_dir_all(d)?;
    }
    let new = to.with_extension("new");
    fs::write(&new, b)?;
    // An antivirus may hold the old one for a moment.
    for i in 0.. {
        match fs::rename(&new, to) {
            Err(e) if i == 20 => return Err(e),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(150)),
            Ok(()) => break,
        }
    }
    Ok(())
}

/// Everything in its place. `fresh`: installed by a person now, not a newer version over an old one.
pub fn install(p: &mut Pack, home: &Path, fresh: bool, starts: bool, tell: &dyn Fn(f32)) -> io::Result<PathBuf> {
    let all: u64 = p.program + p.parts.iter().map(|p| p.1).sum::<u64>();
    let mut done = 0;
    let mut next = |n: u64, file: &mut File| -> io::Result<Vec<u8>> {
        let mut b = vec![0u8; n as usize];
        file.read_exact(&mut b)?;
        done += n;
        tell(done as f32 / all as f32);
        Ok(b)
    };
    p.file.seek(SeekFrom::Start(0))?;
    let program = next(p.program, &mut p.file)?;
    close_running();
    // What is already here from the version before is not written again.
    let list = home.join("engine").join("files.txt");
    let had = fs::read_to_string(&list).unwrap_or_default();
    let mut have = String::new();
    for (name, size, hash) in &p.parts {
        let b = next(*size, &mut p.file)?;
        if sha256(&b) != *hash {
            return Err(io::Error::other("a damaged setup file"));
        }
        let to = home.join(name.strip_suffix(".gz").unwrap_or(name));
        let line = format!("{name}\t{hash}");
        if !(to.exists() && had.lines().any(|l| l == line)) {
            put(&to, &if name.ends_with(".gz") { gunzip(&b)? } else { b })?;
        }
        have += &format!("{line}\n");
    }
    put(&list, have.as_bytes())?;
    let exe = home.join(EXE);
    put(&exe, &program)?;
    let e = exe.to_string_lossy();
    for (k, v) in [("DisplayName", NAME), ("DisplayVersion", env!("CARGO_PKG_VERSION")), ("Publisher", "NOX"), ("DisplayIcon", &*e), ("InstallLocation", &home.to_string_lossy()), ("UninstallString", &format!("\"{e}\" --uninstall")), ("URLInfoAbout", crate::update::PAGE)] {
        win::write(REMOVE, k, v);
    }
    win::write_number(REMOVE, "NoModify", 1);
    win::write_number(REMOVE, "NoRepair", 1);
    win::write_number(REMOVE, "EstimatedSize", (home_size(home) / 1024) as u32);
    if fresh {
        for l in links() {
            link(&l, &exe);
        }
        if starts {
            win::write(RUN, NAME, &format!("\"{e}\" --quiet"));
        } else {
            win::forget(RUN, Some(NAME));
        }
    }
    Ok(exe)
}

fn home_size(d: &Path) -> u64 {
    fs::read_dir(d).into_iter().flatten().flatten().map(|e| if e.path().is_dir() { home_size(&e.path()) } else { e.metadata().map_or(0, |m| m.len()) }).sum()
}

/// First step of taking it off: a program cannot delete itself, so a copy of it does, from the folder for passing files.
pub fn uninstall() {
    let ar = crate::words::arabic();
    let ask = if ar { "إزالة Nox Dictation من هذا الجهاز؟\r\nسيُحذف البرنامج وملفاته وإعداداته." } else { "Remove Nox Dictation from this computer?\r\nThe app, its files and its settings will be deleted." };
    let style = MB_OKCANCEL | MB_ICONQUESTION | if ar { MB_RTLREADING | MB_RIGHT } else { 0 };
    if unsafe { MessageBoxW(null_mut(), w(ask).as_ptr(), w(NAME).as_ptr(), style) } != IDOK {
        return;
    }
    let (Ok(me), to) = (std::env::current_exe(), std::env::temp_dir().join("nox-dictation-remove.exe")) else { return };
    if fs::copy(&me, &to).is_ok() {
        let _ = std::process::Command::new(&to).arg("--remove").arg(me.parent().unwrap()).spawn();
    }
}

/// Second step. Only what the setup put there is deleted: anything else in the folder is somebody's own, and stays.
pub fn remove(home: &Path) {
    close_running();
    std::thread::sleep(std::time::Duration::from_millis(500));
    if !home.join(EXE).exists() {
        return;
    }
    let list = home.join("engine").join("files.txt");
    for l in fs::read_to_string(&list).unwrap_or_default().lines() {
        let name = l.split('\t').next().unwrap_or("");
        if !name.is_empty() && !name.contains("..") && !name.contains(':') {
            let _ = fs::remove_file(home.join(name.strip_suffix(".gz").unwrap_or(name)));
        }
    }
    let _ = fs::remove_file(list);
    // The languages that were brought later are the program's too.
    for p in 0..crate::tongues::PACKS.len() {
        let _ = fs::remove_file(crate::tongues::file(&home.join("engine"), p));
    }
    crate::turn::send_away(&home.join("engine"));
    for _ in 0..20 {
        if fs::remove_file(home.join(EXE)).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    for d in [home.join("engine"), home.to_path_buf()] {
        let _ = fs::remove_dir(d);
    }
    for l in links() {
        let _ = fs::remove_file(l);
    }
    win::forget(RUN, Some(NAME));
    win::forget(KEY, None);
    win::forget(REMOVE, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setup_file_opens_as_it_was_made_and_a_damaged_one_does_not() {
        let dir = std::env::temp_dir().join(format!("nox-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (at, mut b) = (dir.join("setup.bin"), Vec::new());
        make(b"program", &[("engine/a.txt".into(), b"words".to_vec())], &mut b).unwrap();
        fs::write(&at, &b).unwrap();
        let p = open(&at).unwrap().unwrap();
        assert_eq!((p.program, p.parts[0].0.as_str(), p.parts[0].1), (7, "engine/a.txt", 5));
        fs::write(&at, &b[1..]).unwrap();
        assert!(open(&at).is_err());
        fs::write(&at, b"only a program, with nothing after it").unwrap();
        assert!(open(&at).unwrap().is_none());
        b.clear();
        make(b"program", &[("../a.txt".into(), vec![])], &mut b).unwrap();
        fs::write(&at, &b).unwrap();
        assert!(open(&at).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn gzip_is_opened() {
        let raw = b"night night night night";
        let mut b = vec![0x1F, 0x8B, 8, 8, 0, 0, 0, 0, 0, 0, b'n', 0];
        b.extend(miniz_oxide::deflate::compress_to_vec(raw, 9));
        b.extend([0; 4]);
        b.extend((raw.len() as u32).to_le_bytes());
        assert_eq!(gunzip(&b).unwrap(), raw);
        b.truncate(20);
        assert!(gunzip(&b).is_err());
    }
}
