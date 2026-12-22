//! Compiles code that has to be refused, and compares the messages.
//!
//! Each file in `tests/fail` holds several programs, after lines such as
//! `//# name`. `BLESS=1` writes the messages down instead.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn refuses_with_the_right_words() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fail");
    let work = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fail");
    std::fs::create_dir_all(&work).unwrap();
    let mut failed = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let name = path.file_name().unwrap().to_str().unwrap();
        let text = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        let cases: Vec<&str> = text.split("//# ").skip(1).collect();
        let answers: Vec<OnceLock<String>> = cases.iter().map(|_| OnceLock::new()).collect();
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(case) = cases.get(i) else { break };
                        answers[i].set(answer(&work.join(i.to_string()), name, case)).unwrap();
                    }
                });
            }
        });
        let got: String = answers.iter().map(|a| a.get().unwrap().as_str()).collect();
        let file = path.with_extension("out");
        if std::env::var("BLESS").is_ok() {
            std::fs::write(&file, &got).unwrap();
        } else if got != std::fs::read_to_string(&file).unwrap_or_default().replace("\r\n", "\n") {
            failed.push(format!("{name}:\n{got}"));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// What the compiler says about one case, in a folder of its own.
fn answer(work: &Path, name: &str, case: &str) -> String {
    let (title, code) = case.split_once('\n').unwrap();
    std::fs::create_dir_all(work).unwrap();
    std::fs::write(work.join(name), code).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rattleluau"))
        .args(["build", "--fast", "-o", "-", name])
        .current_dir(work)
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n");
    let error: Vec<&str> = error.lines().filter(|l| !l.starts_with("failed after")).collect();
    let verdict = if out.status.success() { "COMPILED!\n" } else { "" };
    format!("//# {title}\n{verdict}{}\n\n", error.join("\n").trim_end())
}
