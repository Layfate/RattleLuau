//! A folder of scripts: which ones there are, where they go, and what `cargo` says.

use crate::ast::{Item, ItemKind};
use crate::compile::{Kind, MARK, compile};
use crate::library;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Options {
    /// A project's folder, or one script.
    pub path: PathBuf,
    /// Where the Luau goes: `out` in the project, or next to the script.
    pub out: Option<PathBuf>,
    pub write: bool,
    /// Whether `cargo check` looks for ownership errors.
    pub cargo: bool,
}

/// What a build did, to show.
#[derive(Default)]
pub struct Report {
    pub errors: Vec<String>,
    pub notes: Vec<String>,
    pub written: Vec<String>,
    pub same: usize,
    pub removed: Vec<String>,
}

type Result<T> = std::result::Result<T, String>;

struct Job {
    file: PathBuf,
    kind: Kind,
    to: PathBuf,
}

fn is_source(file: &Path) -> bool {
    file.extension().is_some_and(|e| e == "rs" || e == "rt")
}

fn slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Every file in a folder, in order.
pub fn walk(folder: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut all: Vec<_> = fs::read_dir(folder)?.collect::<std::io::Result<_>>()?;
    all.sort_by_key(|e| e.file_name());
    for entry in all {
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            walk(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

/// The files that a file in `folder` may load with `mod name;`.
fn modules_of(items: &[Item], folder: &Path, out: &mut BTreeSet<PathBuf>) {
    for item in items {
        match &item.kind {
            ItemKind::Mod(Some(items)) => modules_of(items, &folder.join(&*item.name), out),
            ItemKind::Mod(None) => {
                for end in [".rs", "/mod.rs", ".rt", "/mod.rt"] {
                    out.insert(folder.join(format!("{}{end}", item.name)));
                }
            }
            _ => {}
        }
    }
}

/// The scripts of a project: every file that no other file names with `mod`.
fn roots(src: &Path, all: &[PathBuf], shared: Option<&Path>) -> Result<Vec<PathBuf>> {
    let mut inner: BTreeSet<PathBuf> = BTreeSet::new();
    for file in all.iter().filter(|f| is_source(f)) {
        let text = fs::read_to_string(file).map_err(|e| format!("can't read {}: {e}", slashes(file)))?;
        // A file that doesn't parse gives its errors later.
        let Ok(parsed) = crate::parser::parse(&text, 0, file.extension().is_some_and(|e| e == "rt")) else { continue };
        let folder = file.parent().unwrap_or(src);
        modules_of(&parsed.items, folder, &mut inner);
        modules_of(&parsed.items, &folder.join(file.file_stem().unwrap_or_default()), &mut inner);
    }
    let of_shared = |f: &Path| shared.is_some_and(|s| f.starts_with(s.parent().unwrap_or(s)));
    Ok(all.iter().filter(|f| is_source(f) && !inner.contains(*f) && !of_shared(f)).cloned().collect())
}

pub fn build(options: &Options) -> Result<Report> {
    let path = &options.path;
    if path.is_file() {
        return build_file(options);
    }
    let src = path.join("src");
    if !src.is_dir() {
        return Err(format!(
            "{} has no `src` folder\n  = help: `rattleluau new NAME` starts a project, and `rattleluau build FILE` builds one script",
            slashes(path)
        ));
    }
    let mut all = Vec::new();
    walk(&src, &mut all).map_err(|e| format!("can't read {}: {e}", slashes(&src)))?;
    let shared = ["shared/lib.rs", "shared/lib.rt"].map(|f| src.join(f)).into_iter().find(|f| f.is_file());
    let roots = roots(&src, &all, shared.as_deref())?;
    if roots.is_empty() {
        return Err(format!("{} has no scripts\n  = help: add one, such as src/server/main.server.rs", slashes(&src)));
    }
    let out = options.out.clone().unwrap_or_else(|| path.join("out"));
    let jobs: Vec<Job> = roots
        .into_iter()
        .map(|file| {
            let to = out.join(file.strip_prefix(&src).unwrap_or(&file)).with_extension("luau");
            Job { kind: Kind::of(&file), file, to }
        })
        .collect();
    let mut report = Report::default();
    let scripts = compile_all(&jobs, path, shared.as_deref(), &mut report);
    if report.errors.is_empty() && options.cargo {
        let sources: Vec<PathBuf> = all.into_iter().filter(|f| is_source(f)).collect();
        cargo_check(path, &src, &sources, &jobs, shared.as_deref(), &mut report)?;
    }
    if !report.errors.is_empty() || !options.write {
        return Ok(report);
    }
    for (job, text) in jobs.iter().zip(scripts) {
        put(path, &job.to, &text.unwrap_or_default(), &mut report)?;
    }
    // Scripts whose source is gone.
    let mut old = Vec::new();
    if out.is_dir() {
        walk(&out, &mut old).map_err(|e| format!("can't read {}: {e}", slashes(&out)))?;
    }
    for file in old {
        if file.extension().is_some_and(|e| e == "luau") && !jobs.iter().any(|j| j.to == file) && is_ours(&file) {
            fs::remove_file(&file).map_err(|e| format!("can't remove {}: {e}", slashes(&file)))?;
            report.removed.push(slashes(file.strip_prefix(path).unwrap_or(&file)));
        }
    }
    Ok(report)
}

fn build_file(options: &Options) -> Result<Report> {
    let file = &options.path;
    let folder = file.parent().unwrap_or(Path::new("")).to_path_buf();
    let to = options.out.clone().unwrap_or_else(|| file.with_extension("luau"));
    let kind = match Kind::of(file) {
        // Alone, a file with a `main` is a program.
        Kind::Module if fs::read_to_string(file).is_ok_and(|t| t.contains("fn main(")) => Kind::Plain,
        kind => kind,
    };
    let jobs = [Job { file: file.clone(), kind, to: to.clone() }];
    let mut report = Report::default();
    let scripts = compile_all(&jobs, Path::new(""), None, &mut report);
    if report.errors.is_empty() && options.cargo {
        // Its modules are next to it, so `cargo` reads it where it is.
        let full = fs::canonicalize(file).map_err(|e| e.to_string())?;
        let name = full.to_string_lossy().bytes().fold(5381u64, |h, b| h.wrapping_mul(33) ^ b as u64);
        let base = std::env::temp_dir().join(format!("rattleluau-{name:x}"));
        let mut all = Vec::new();
        for f in fs::read_dir(if folder.as_os_str().is_empty() { Path::new(".") } else { &folder })
            .into_iter()
            .flatten()
            .flatten()
        {
            if is_source(&f.path()) {
                all.push(folder.join(f.file_name()));
            }
        }
        cargo_check(&base, &folder, &all, &jobs, None, &mut report)?;
    }
    if let (true, true, [Some(text)]) = (report.errors.is_empty(), options.write, &scripts[..]) {
        if to == Path::new("-") {
            print!("{text}");
        } else {
            put(Path::new(""), &to, text, &mut report)?;
        }
    }
    Ok(report)
}

/// Compiles the scripts, several at once.
fn compile_all(jobs: &[Job], base: &Path, shared: Option<&Path>, report: &mut Report) -> Vec<Option<String>> {
    let done: Mutex<BTreeMap<usize, _>> = Mutex::new(BTreeMap::new());
    let next = AtomicUsize::new(0);
    let count = std::thread::available_parallelism().map_or(1, |n| n.get()).min(jobs.len()).min(8);
    std::thread::scope(|s| {
        for _ in 0..count {
            let work = || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(i) else { break };
                    let result = compile(&job.file, base, job.kind, shared);
                    done.lock().unwrap().insert(i, result);
                }
            };
            // Nested code makes the compiler call itself deeply.
            std::thread::Builder::new().stack_size(1 << 28).spawn_scoped(s, work).expect("a thread");
        }
    });
    let mut out = Vec::new();
    let mut contracts = BTreeMap::new();
    for (i, result) in done.into_inner().unwrap() {
        match result {
            Ok(script) => {
                if script.contracts > 0 {
                    contracts
                        .insert(slashes(jobs[i].file.strip_prefix(base).unwrap_or(&jobs[i].file)), script.contracts);
                }
                out.push(Some(script.luau));
            }
            Err(failed) => {
                for error in failed.errors {
                    // Every script that uses a shared file finds the same errors in it.
                    if !report.errors.contains(&error) {
                        report.errors.push(error);
                    }
                }
                out.push(None);
            }
        }
    }
    for (file, n) in contracts {
        let what = if n == 1 { "1 contract was".to_string() } else { format!("{n} contracts were") };
        report
            .notes
            .push(format!("{what} skipped for {file}: Rattle's proofs are about native code, not about this Luau"));
    }
    out
}

/// Whether RattleLuau wrote the file.
fn is_ours(file: &Path) -> bool {
    fs::read_to_string(file).is_ok_and(|t| t.lines().take(2).any(|l| l.contains(MARK)))
}

/// Writes a script, unless it is there already or something else would be lost.
fn put(base: &Path, to: &Path, text: &str, report: &mut Report) -> Result<()> {
    let shown = slashes(to.strip_prefix(base).unwrap_or(to));
    if let Ok(old) = fs::read_to_string(to) {
        if old == text {
            report.same += 1;
            return Ok(());
        }
        if !is_ours(to) {
            return Err(format!(
                "{shown} is there already, and RattleLuau didn't write it\n  = help: move it away, or choose another place with `--out`"
            ));
        }
    }
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder).map_err(|e| format!("can't create {}: {e}", slashes(folder)))?;
    }
    fs::write(to, text).map_err(|e| format!("can't write {shown}: {e}"))?;
    report.written.push(shown);
    Ok(())
}

// Cargo

const MANIFEST: &str = "# Kept up to date by RattleLuau, for rust-analyzer and `cargo check`.\n\
                        # Remove this comment to look after the file yourself.\n";

/// A manifest with each script as a program of its own.
fn manifest(name: &str, roblox: &str, jobs: &[Job], shared: Option<&Path>, place: &dyn Fn(&Path) -> String) -> String {
    let mut out = format!(
        "{MANIFEST}[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n\
         autobins = false\nautoexamples = false\n\n[workspace]\n\n[dependencies]\nroblox = {{ path = \"{roblox}\" }}\n"
    );
    if let Some(shared) = shared {
        out.push_str(&format!("\n[lib]\nname = \"shared\"\npath = \"{}\"\n", place(shared)));
    }
    for job in jobs {
        let path = place(&job.file);
        let name: String = path
            .trim_start_matches("src/")
            .trim_end_matches(".rs")
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        // A library that isn't the package's: only an example can be one.
        let (table, kind) = match job.kind {
            Kind::Module => ("example", "crate-type = [\"lib\"]\n"),
            _ => ("bin", ""),
        };
        out.push_str(&format!("\n[[{table}]]\nname = \"{name}\"\npath = \"{path}\"\n{kind}"));
    }
    out
}

/// Writes a file only if that changes it, so that `cargo` keeps its results.
fn refresh(file: &Path, text: &str) -> Result<()> {
    if fs::read_to_string(file).is_ok_and(|old| old == text) {
        return Ok(());
    }
    let failed = |e: std::io::Error| format!("can't write {}: {e}", slashes(file));
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    fs::write(file, text).map_err(failed)
}

/// The newest Rust that this needs, as 1.x.
const RUST: u32 = 88;

fn cargo() -> std::result::Result<(), String> {
    let missing = "ownership wasn't checked, since `cargo` isn't installed: get Rust from https://rustup.rs";
    let Ok(out) = Command::new("cargo").arg("--version").output() else { return Err(missing.into()) };
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let minor = text.split('.').nth(1).and_then(|n| n.parse::<u32>().ok());
    match minor {
        Some(minor) if minor >= RUST => Ok(()),
        Some(minor) => Err(format!(
            "ownership wasn't checked, since that needs Rust 1.{RUST} and this is 1.{minor}: run `rustup update`"
        )),
        None => Err(missing.into()),
    }
}

/// Has `cargo check` look for what RattleLuau doesn't: ownership, borrows and lifetimes.
fn cargo_check(
    base: &Path,
    src: &Path,
    sources: &[PathBuf],
    jobs: &[Job],
    shared: Option<&Path>,
    report: &mut Report,
) -> Result<()> {
    let own = base.join(".rattleluau");
    refresh(&own.join("roblox/Cargo.toml"), "[package]\nname = \"roblox\"\nversion = \"0.0.0\"\nedition = \"2024\"\n")?;
    refresh(&own.join("roblox/src/lib.rs"), &library::roblox_crate())?;
    let folder = fs::canonicalize(base).unwrap_or_else(|_| base.into());
    let name: String = folder
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let name = format!("{}{name}", if name.starts_with(|c: char| c.is_ascii_alphabetic()) { "" } else { "game-" });
    let is_project = src.starts_with(base);
    let has_rattle = sources.iter().any(|f| f.extension().is_some_and(|e| e == "rt"));
    let from_base = |f: &Path| slashes(f.strip_prefix(base).unwrap_or(f));
    let at_root = base.join("Cargo.toml");
    let ours = match fs::read_to_string(&at_root) {
        Ok(text) => text.starts_with(MANIFEST.lines().next().unwrap_or("")),
        Err(_) => is_project,
    };
    // `rustc` doesn't know contracts, so it reads a copy of `.rt` files without them.
    let mut copies: Vec<(String, String)> = Vec::new();
    let file = if is_project && !has_rattle && ours {
        refresh(&at_root, &manifest(&name, ".rattleluau/roblox", jobs, shared, &from_base))?;
        at_root
    } else {
        let copy = |f: &Path| {
            let inner = f.strip_prefix(src).unwrap_or(f);
            format!("src/{}", slashes(&inner.with_extension("rs")))
        };
        for f in sources {
            let text = fs::read_to_string(f).map_err(|e| format!("can't read {}: {e}", slashes(f)))?;
            let is_rattle = f.extension().is_some_and(|e| e == "rt");
            let text = if is_rattle { crate::lexer::without_contracts(&text) } else { text };
            refresh(&own.join(copy(f)), &text)?;
            copies.push((copy(f), from_base(f)));
        }
        let file = own.join("Cargo.toml");
        refresh(&file, &manifest(&name, "roblox", jobs, shared, &copy))?;
        file
    };
    if let Err(note) = cargo() {
        report.notes.push(note);
        return Ok(());
    }
    let folder = file.parent().unwrap_or(base);
    let out = Command::new("cargo")
        .args(["check", "--quiet", "--offline", "--bins", "--examples"])
        .args(shared.map(|_| "--lib"))
        .args(["--color", "never", "--target-dir"])
        .arg(fs::canonicalize(&own).unwrap_or(own).join("target"))
        .current_dir(folder)
        .env_remove("CARGO_TARGET_DIR")
        .output()
        .map_err(|e| format!("can't run `cargo check`: {e}"))?;
    let mut text = String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n");
    copies.sort_by_key(|(from, _)| std::cmp::Reverse(from.len()));
    for (from, to) in &copies {
        text = text.replace(&from.replace('/', std::path::MAIN_SEPARATOR_STR), to).replace(from, to);
    }
    let text = text.trim_end().to_string();
    if !out.status.success() {
        report.errors.push(format!("{text}\n"));
    } else if !text.is_empty() {
        report.notes.push(text);
    }
    Ok(())
}

// New projects

const FILES: [(&str, &str); 7] = [
    ("src/shared/lib.rs", include_str!("../lib/new/shared.rs")),
    ("src/server/main.server.rs", include_str!("../lib/new/server.rs")),
    ("src/client/main.client.rs", include_str!("../lib/new/client.rs")),
    ("default.project.json", include_str!("../lib/new/project.json")),
    (".gitignore", "/.rattleluau\n/target\n/out\n"),
    (".vscode/extensions.json", "{\n\t\"recommendations\": [\"rust-lang.rust-analyzer\", \"evaera.vscode-rojo\"]\n}\n"),
    ("README.md", include_str!("../lib/new/README.md")),
];

/// Starts a project in a new folder.
pub fn new(folder: &Path) -> Result<Vec<String>> {
    if fs::read_dir(folder).is_ok_and(|mut d| d.next().is_some()) || folder.is_file() {
        return Err(format!("{} is there already", slashes(folder)));
    }
    let name = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if name.is_empty() || name.contains(['"', '\\']) {
        return Err("a project needs a plain name, such as `rattleluau new my-game`".into());
    }
    let mut out = Vec::new();
    for (file, text) in FILES {
        refresh(&folder.join(file), &text.replace("{name}", &name))?;
        out.push(file.to_string());
    }
    Ok(out)
}
