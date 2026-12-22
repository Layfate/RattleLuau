//! RattleLuau compiles Rattle's Rust dialect to readable Luau for Roblox.

mod ast;
mod body;
mod check;
mod check_pat;
mod compile;
mod data;
mod derive;
mod emit;
mod exhaust;
mod format;
mod hir;
mod lexer;
mod library;
mod luau;
mod parser;
mod program;
mod project;
mod runtime;
mod solve;
mod span;
mod types;

use project::{Options, Report};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime};

const HELP: &str = "\
RattleLuau compiles Rattle's Rust dialect to readable Luau for Roblox.

rattleluau new NAME       Start a project in a new folder
rattleluau build [PATH]   Compile a project's `src` to `out`, or one file
rattleluau check [PATH]   Look for errors, and write nothing
rattleluau watch [PATH]   Build again after each change

PATH is the current folder if it's left out.

Options:
  -o, --out PATH   Where the Luau goes; `-` prints one file's Luau
  --fast           Skip `cargo check`, which finds ownership errors
  -h, --help       Show this
  -V, --version    Show the version
";

struct Args {
    command: String,
    path: Option<PathBuf>,
    out: Option<PathBuf>,
    fast: bool,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut out = Args { command: String::new(), path: None, out: None, fast: false };
    while let Some(arg) = args.next() {
        match &*arg {
            "-h" | "--help" | "help" if out.command.is_empty() => out.command = "help".into(),
            "-h" | "--help" => out.command = "help".into(),
            "-V" | "--version" => out.command = "version".into(),
            "--fast" => out.fast = true,
            "-o" | "--out" => out.out = Some(args.next().ok_or("`--out` needs a path after it")?.into()),
            _ if arg.starts_with('-') && arg != "-" => return Err(format!("there is no option `{arg}`")),
            _ if out.command.is_empty() => out.command = arg,
            _ if out.path.is_none() => out.path = Some(arg.into()),
            _ => return Err(format!("`{arg}` is one argument too many")),
        }
    }
    Ok(out)
}

fn main() -> ExitCode {
    let args = match parse_args(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(why) => return fail(&why),
    };
    let options = |write| Options {
        path: args.path.clone().unwrap_or_else(|| ".".into()),
        out: args.out.clone(),
        write,
        cargo: !args.fast,
    };
    match &*args.command {
        "" | "help" => print!("{HELP}"),
        "version" => println!("rattleluau {}", env!("CARGO_PKG_VERSION")),
        "new" => {
            let Some(folder) = &args.path else { return fail("`new` needs a name, as in `rattleluau new my-game`") };
            match project::new(folder) {
                Ok(files) => {
                    for file in files {
                        println!("created {}/{file}", folder.display());
                    }
                    println!(
                        "\nNext:\n  cd {}\n  rattleluau watch\n  rojo serve   (in another terminal)",
                        folder.display()
                    );
                }
                Err(why) => return fail(&why),
            }
        }
        "build" | "check" => return once(&options(args.command == "build")),
        "watch" => watch(&options(true)),
        other => return fail(&format!("there is no command `{other}`")),
    }
    ExitCode::SUCCESS
}

fn fail(why: &str) -> ExitCode {
    eprintln!("error: {why}");
    if !why.contains("help:") {
        eprintln!("  = help: `rattleluau --help` lists the commands");
    }
    ExitCode::FAILURE
}

fn once(options: &Options) -> ExitCode {
    let start = Instant::now();
    match project::build(options) {
        Ok(report) => {
            show(&report, options, start.elapsed());
            if report.errors.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(why) => {
            eprintln!("error: {why}");
            ExitCode::FAILURE
        }
    }
}

/// Messages go to the error stream, so that `--out -` prints only Luau.
fn show(report: &Report, options: &Options, took: Duration) {
    for error in &report.errors {
        eprintln!("{error}");
    }
    for note in &report.notes {
        if note.starts_with("warning") { eprintln!("{note}\n") } else { eprintln!("note: {note}") }
    }
    for file in &report.written {
        eprintln!("wrote {file}");
    }
    for file in &report.removed {
        eprintln!("removed {file}, whose source is gone");
    }
    let seconds = took.as_secs_f64();
    if !report.errors.is_empty() {
        let kept = if options.write { "; the Luau stays as it was" } else { "" };
        eprintln!("failed after {seconds:.1} s{kept}");
    } else if !options.write {
        eprintln!("no errors, in {seconds:.1} s");
    } else if options.out.as_deref() != Some(Path::new("-")) {
        let same = if report.same > 0 { format!(", {} unchanged", report.same) } else { String::new() };
        eprintln!("{} written{same}, in {seconds:.1} s", report.written.len());
    }
}

/// Each source file with the time of its last change.
fn times(path: &Path) -> Vec<(PathBuf, Option<SystemTime>)> {
    let mut all = Vec::new();
    if path.is_file() {
        // Its modules may be next to it.
        let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
        all.extend(files.filter(|f| f.extension().is_some_and(|e| e == "rs" || e == "rt")));
    } else {
        let _ = project::walk(&path.join("src"), &mut all);
    }
    all.into_iter().map(|f| (f.clone(), f.metadata().and_then(|m| m.modified()).ok())).collect()
}

fn watch(options: &Options) {
    loop {
        let seen = times(&options.path);
        let _ = once(options);
        eprintln!("waiting for changes; press Ctrl+C to stop\n");
        while times(&options.path) == seen {
            std::thread::sleep(Duration::from_millis(200));
        }
        // An editor may still be writing.
        std::thread::sleep(Duration::from_millis(50));
    }
}
