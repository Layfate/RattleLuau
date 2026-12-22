//! Runs each program in `tests/run` twice, as native Rust and as Luau, and
//! compares what they print and how they end.
//!
//! Needs `rustc`, and `luau` and `luau-analyze` on the path or next to `LUAU`.
//! `ONLY=name` runs a part.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Ran {
    out: String,
    /// The panic's message, if it ended with one.
    panic: Option<String>,
}

fn luau() -> String {
    std::env::var("LUAU").unwrap_or_else(|_| "luau".into())
}

fn luau_analyze() -> PathBuf {
    let name = format!("luau-analyze{}", std::env::consts::EXE_SUFFIX);
    match std::env::var("LUAU") {
        Ok(luau) => Path::new(&luau).with_file_name(name),
        Err(_) => name.into(),
    }
}

/// What Luau's own checker says about a script. Rust's `let x = f(x)` makes
/// shadowed names, which are fine.
fn analyze(script: &Path) -> Result<(), String> {
    let ran = run(Command::new(luau_analyze()).arg(script))?;
    let all = text(&ran.stdout) + &text(&ran.stderr);
    let bad: Vec<&str> = all.lines().filter(|l| !l.is_empty() && !l.contains("LocalShadow")).collect();
    if bad.is_empty() { Ok(()) } else { Err(format!("luau-analyze says:\n{}", bad.join("\n"))) }
}

/// Runs a command with a time limit, so that an endless loop is a failure.
fn run(command: &mut Command) -> Result<std::process::Output, String> {
    use std::io::Read;
    use std::process::Stdio;
    let mut child =
        command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{command:?}: {e}"))?;
    let (mut o, mut e) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let out = std::thread::spawn(move || {
        let mut all = Vec::new();
        o.read_to_end(&mut all).map(|_| all)
    });
    let err = std::thread::spawn(move || {
        let mut all = Vec::new();
        e.read_to_end(&mut all).map(|_| all)
    });
    let start = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed().as_secs() > 60 {
            let _ = child.kill();
            return Err(format!("{command:?} took more than a minute"));
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let read = |t: std::thread::JoinHandle<std::io::Result<Vec<u8>>>| t.join().unwrap().unwrap_or_default();
    Ok(std::process::Output { status, stdout: read(out), stderr: read(err) })
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// Compiles with `rustc` once for each version of the file.
fn native(file: &Path, dir: &Path) -> Result<Ran, String> {
    let source = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    let name = file.file_stem().unwrap().to_string_lossy();
    let exe = dir.join(format!("{name}-{:x}{}", hash(&source), std::env::consts::EXE_SUFFIX));
    if !exe.exists() {
        let made = run(Command::new("rustc")
            .args(["--edition", "2024", "-C", "overflow-checks=on", "-C", "debuginfo=0", "-A", "warnings"])
            .args(["--crate-name", "test", "-o"])
            .arg(&exe)
            .arg(file))?;
        if !made.status.success() {
            return Err(format!("rustc refuses it:\n{}", text(&made.stderr)));
        }
    }
    let ran = run(&mut Command::new(&exe))?;
    let err = text(&ran.stderr);
    let panic = (!ran.status.success()).then(|| {
        let after = err.split_once("panicked at ").map_or("", |(_, rest)| rest);
        let after = after.split_once('\n').map_or("", |(_, rest)| rest);
        after.split("\nnote: ").next().unwrap_or("").trim_end().to_string()
    });
    Ok(Ran { out: text(&ran.stdout), panic })
}

fn translated(file: &Path, dir: &Path) -> Result<Ran, String> {
    let made = run(Command::new(env!("CARGO_BIN_EXE_rattleluau")).args(["build", "--fast", "-o", "-"]).arg(file))?;
    if !made.status.success() {
        return Err(format!("RattleLuau refuses it:\n{}", text(&made.stderr)));
    }
    let script = dir.join(file.with_extension("luau").file_name().unwrap());
    std::fs::write(&script, &made.stdout).map_err(|e| e.to_string())?;
    analyze(&script)?;
    let ran = run(Command::new(luau()).arg(&script))?;
    let err = text(&ran.stderr);
    let panic = (!ran.status.success()).then(|| {
        let first = err.split("\nstacktrace:").next().unwrap_or("");
        first.trim_end().to_string()
    });
    Ok(Ran { out: text(&ran.stdout), panic })
}

fn compare(file: &Path, dir: &Path) -> Result<(), String> {
    let want = native(file, dir)?;
    let got = translated(file, dir)?;
    if want.out != got.out {
        for (i, (a, b)) in want.out.lines().zip(got.out.lines()).enumerate() {
            if a != b {
                return Err(format!("line {} differs\n  Rust: {a}\n  Luau: {b}", i + 1));
            }
        }
        let (a, b) = (want.out.lines().count(), got.out.lines().count());
        let why = got.panic.unwrap_or_default();
        return Err(format!("Rust prints {a} lines, Luau prints {b}\n{why}"));
    }
    match (&want.panic, &got.panic) {
        (None, None) => Ok(()),
        // Luau puts the script's name and line first.
        (Some(a), Some(b)) if b == a || b.ends_with(&format!(": {a}")) => Ok(()),
        (a, b) => Err(format!("they end differently\n  Rust: {a:?}\n  Luau: {b:?}")),
    }
}

#[test]
fn programs_do_the_same_in_luau() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let only = std::env::var("ONLY").unwrap_or_default();
    let mut files: Vec<PathBuf> = std::fs::read_dir(root.join("tests/run"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|f| f.extension().is_some_and(|e| e == "rs") && f.to_string_lossy().contains(&only))
        .collect();
    files.sort();
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("run");
    std::fs::create_dir_all(&dir).unwrap();
    let next = AtomicUsize::new(0);
    let failed = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Err(why) = compare(file, &dir) {
                        let name = file.file_name().unwrap().to_string_lossy().into_owned();
                        failed.lock().unwrap().push(format!("{name}: {why}"));
                    }
                }
            });
        }
    });
    let mut failed = failed.into_inner().unwrap();
    failed.sort();
    assert!(failed.is_empty(), "{} of {} failed\n\n{}", failed.len(), files.len(), failed.join("\n\n"));
    assert!(!files.is_empty(), "no programs to run");
}
