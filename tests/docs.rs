//! Builds every example in the documents, and compares the Luau and the
//! errors that they show.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The blocks of code in a document: what is after the backticks, and the code.
fn blocks(text: &str) -> Vec<(&str, String)> {
    let (mut out, mut open) = (Vec::new(), None);
    for line in text.lines() {
        match (line.strip_prefix("```"), &mut open) {
            (Some(kind), None) => open = Some((kind, String::new())),
            (Some(_), Some(_)) => out.extend(open.take()),
            (None, Some((_, code))) => {
                code.push_str(line);
                code.push('\n');
            }
            (None, None) => {}
        }
    }
    out
}

#[test]
fn the_examples_build() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("docs");
    // `cargo` keeps its results in here from the last time, which saves a while.
    let _ = std::fs::remove_dir_all(folder.join("src"));
    let _ = std::fs::remove_dir_all(folder.join("out"));
    std::fs::create_dir_all(folder.join("src")).unwrap();
    let mut shown = Vec::new();
    let mut count = 0;
    for file in ["README.md", "docs/LANGUAGE.md"] {
        let text = std::fs::read_to_string(root.join(file)).unwrap().replace("\r\n", "\n");
        let mut last = String::new();
        for (kind, mut code) in blocks(&text) {
            let end = match kind {
                "rust" => ".server.rs",
                "rust,module" => ".rs",
                "rust,rattle" => ".server.rt",
                "luau" => {
                    shown.push((last.clone(), code));
                    continue;
                }
                _ => continue,
            };
            count += 1;
            let name = format!("example_{count}{end}");
            if end != ".rs" && !code.contains("fn main()") {
                code.push_str("\nfn main() {}\n");
            }
            std::fs::write(folder.join("src").join(&name), code).unwrap();
            last = name;
        }
    }
    let out = Command::new(env!("CARGO_BIN_EXE_rattleluau")).arg("build").arg(&folder).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(count > 9 && !shown.is_empty());
    for (from, luau) in shown {
        let made = std::fs::read_to_string(folder.join("out").join(&from).with_extension("luau")).unwrap();
        assert!(made.contains(&luau), "{from} doesn't become\n{luau}\nbut\n{made}");
    }
}

/// Each example that is refused is followed by its error.
#[test]
fn the_errors_are_real() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap();
    let text = text.replace("\r\n", "\n");
    let blocks = blocks(&text);
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("docs_refused");
    std::fs::create_dir_all(folder.join("src/server")).unwrap();
    let mut count = 0;
    for pair in blocks.windows(2).filter(|p| p[0].0 == "rust,refused") {
        std::fs::write(folder.join("src/server/main.server.rs"), &pair[0].1).unwrap();
        let args = ["check", "--fast"];
        let out = Command::new(env!("CARGO_BIN_EXE_rattleluau")).args(args).arg(&folder).output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n");
        assert!(!out.status.success() && said.contains(&pair[1].1), "not\n{}\nbut\n{said}", pair[1].1);
        count += 1;
    }
    assert!(count > 0);
}

/// Links between the documents, and to files and headings in them.
#[test]
fn the_links_lead_somewhere() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |f: &Path| std::fs::read_to_string(f).unwrap().replace("\r\n", "\n");
    for file in ["README.md", "CONTRIBUTING.md", "docs/LANGUAGE.md"] {
        let file = root.join(file);
        let text = read(&file);
        let markdown = text.split("](").skip(1).filter_map(|t| t.split(')').next());
        let html = text.split("href=\"").skip(1).filter_map(|t| t.split('"').next());
        for link in markdown.chain(html) {
            if link.starts_with("http") {
                continue;
            }
            let (path, heading) = link.split_once('#').unwrap_or((link, ""));
            let to = if path.is_empty() { file.clone() } else { file.parent().unwrap().join(path) };
            assert!(to.exists(), "{link} in {}", file.display());
            let named = |line: &str| {
                let kept = |c: &char| c.is_alphanumeric() || *c == ' ' || *c == '-';
                let title: String = line.trim_start_matches('#').trim().to_lowercase().chars().filter(kept).collect();
                line.starts_with('#') && title.replace(' ', "-") == heading
            };
            assert!(heading.is_empty() || read(&to).lines().any(named), "{link} in {}", file.display());
        }
    }
}
