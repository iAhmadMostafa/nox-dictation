#![windows_subsystem = "windows"]

use nox::{app, setup};
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args_os().skip(1).map(|s| s.to_string_lossy().into_owned()).collect();
    let has = |s: &str| a.iter().any(|x| x == s);
    let after = |s: &str| a.iter().position(|x| x == s).and_then(|i| a.get(i + 1)).map(PathBuf::from);
    if let Some(home) = after("--remove") {
        return setup::remove(&home);
    }
    if has("--uninstall") {
        return setup::uninstall();
    }
    let pack = setup::pack();
    if has("--update") {
        if let Some(Ok(exe)) = pack.map(|mut p| setup::install(&mut p, &setup::home(), false, false, &|_| {})) {
            let _ = std::process::Command::new(exe).arg("--settings").spawn();
        }
        return;
    }
    let test = after("--test-sound");
    app::run(app::Start {
        quiet: has("--quiet"),
        settings: has("--settings"),
        files: a.iter().filter(|s| !s.starts_with("--") && test.as_ref().is_none_or(|t| t.as_os_str() != s.as_str())).map(PathBuf::from).collect(),
        test,
        pack,
    });
}
