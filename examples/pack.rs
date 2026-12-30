//! Finishes a build: pack <built exe> <folder of the engine's models, as TinyASR gives them> <folder to write to>.
//! Gives the program its icon, its version and its manifest, then makes the setup file: the program with the models after it.
use nox::win::w;
use std::{fs, path::Path, ptr::null_mut};
use windows_sys::Win32::System::LibraryLoader::*;

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
<compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility>
<application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings><dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true</dpiAware><longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware></windowsSettings></application>
</assembly>"#;

/// One block of a version resource: its size, its value's size, its kind, its name, then the value and what is in it.
fn block(name: &str, text: bool, value: &[u8], inside: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0u8; 6];
    let pad = |b: &mut Vec<u8>| while b.len() % 4 != 0 { b.push(0) };
    b.extend(w(name).iter().flat_map(|c| c.to_le_bytes()));
    pad(&mut b);
    b.extend(value);
    for i in inside {
        pad(&mut b);
        b.extend(i);
    }
    let n = b.len() as u16;
    b[..2].copy_from_slice(&n.to_le_bytes());
    b[2..4].copy_from_slice(&((if text { value.len() / 2 } else { value.len() }) as u16).to_le_bytes());
    b[4..6].copy_from_slice(&(text as u16).to_le_bytes());
    b
}

fn version() -> Vec<u8> {
    let v = env!("CARGO_PKG_VERSION");
    let n: Vec<u32> = v.split('.').map(|x| x.parse().unwrap()).collect();
    let (hi, lo) = (n[0] << 16 | n[1], n[2] << 16);
    let fixed: Vec<u8> = [0xFEEF04BD, 0x10000, hi, lo, hi, lo, 0x3F, 0, 0x40004, 1, 0, 0, 0].iter().flat_map(|x: &u32| x.to_le_bytes()).collect();
    let line = |k: &str, v: &str| block(k, true, &w(v).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>(), &[]);
    let lines = [line("CompanyName", "NOX"), line("FileDescription", "Nox Dictation"), line("FileVersion", v), line("LegalCopyright", "Apache-2.0"), line("OriginalFilename", "NoxDictation.exe"), line("ProductName", "Nox Dictation"), line("ProductVersion", v)];
    let table = block("StringFileInfo", true, &[], &[block("040904b0", true, &[], &lines)]);
    let var = block("VarFileInfo", true, &[], &[block("Translation", false, &[9, 4, 0xB0, 4], &[])]);
    block("VS_VERSION_INFO", false, &fixed, &[table, var])
}

fn dress(exe: &Path) {
    let ico = fs::read("assets/nox.ico").unwrap();
    let at = |i: usize, n: usize| ico[i..i + n].iter().rev().fold(0usize, |a, &b| a << 8 | b as usize);
    unsafe {
        let h = BeginUpdateResourceW(w(&exe.to_string_lossy()).as_ptr(), 0);
        assert!(!h.is_null());
        let put = |kind: usize, id: usize, b: &[u8]| assert!(UpdateResourceW(h, kind as _, id as _, 1033, b.as_ptr() as _, b.len() as u32) != 0);
        let n = at(4, 2);
        let mut group = ico[..6].to_vec();
        for i in 0..n {
            let e = 6 + i * 16;
            put(3, i + 1, &ico[at(e + 12, 4)..][..at(e + 8, 4)]);
            group.extend(&ico[e..e + 12]);
            group.extend((i as u16 + 1).to_le_bytes());
        }
        put(14, 1, &group);
        put(16, 1, &version());
        put(24, 1, MANIFEST.as_bytes());
        assert!(EndUpdateResourceW(h, 0) != 0);
        let _ = null_mut::<u8>();
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (models, out) = (Path::new(&a[1]), Path::new(&a[2]));
    fs::create_dir_all(out).unwrap();
    let exe = out.join(nox::setup::EXE);
    fs::copy(&a[0], &exe).unwrap();
    dress(&exe);
    let mut files: Vec<(String, Vec<u8>)> = ["ar.tzf.gz", "en-ru-uk.tzf.gz", "tinylid.bin.gz", "silero_vad.onnx.gz", "tinypar.tpar.gz"].iter().map(|n| (format!("engine/{n}"), fs::read(models.join(n)).unwrap())).collect();
    for (name, from) in [("LICENSE.txt", "LICENSE"), ("NOTICES.txt", "NOTICES.txt")] {
        files.push((name.into(), fs::read(from).unwrap()));
    }
    let mut f = std::io::BufWriter::new(fs::File::create(out.join("NoxDictation-Setup.exe")).unwrap());
    nox::setup::make(&fs::read(&exe).unwrap(), &files, &mut f).unwrap();
    drop(f);
    for n in [nox::setup::EXE, "NoxDictation-Setup.exe"] {
        let b = fs::read(out.join(n)).unwrap();
        println!("{n}  {} bytes  sha256 {}", b.len(), nox::update::sha256(&b));
    }
}
