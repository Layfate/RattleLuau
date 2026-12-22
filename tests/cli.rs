//! Runs the commands on projects in a temporary folder.
//!
//! Needs `cargo`, and Luau's `luau` on the path or in `LUAU`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Project(PathBuf);

impl Project {
    fn new(name: &str) -> Project {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli").join(name);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Project(folder)
    }

    fn file(&self, path: &str, text: &str) -> &Project {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        self
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.0.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    fn has(&self, path: &str) -> bool {
        self.0.join(path).exists()
    }

    fn run(&self, args: &[&str]) -> (bool, String) {
        let out = rattleluau(&self.0, args);
        (out.status.success(), text(&out))
    }

    fn good(&self, args: &[&str]) -> String {
        let (ok, text) = self.run(args);
        assert!(ok, "{text}");
        text
    }

    fn bad(&self, args: &[&str]) -> String {
        let (ok, text) = self.run(args);
        assert!(!ok, "{text}");
        text
    }
}

fn rattleluau(folder: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rattleluau")).args(args).current_dir(folder).output().unwrap()
}

fn text(out: &Output) -> String {
    (String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr)).replace("\r\n", "\n")
}

#[track_caller]
fn contains(text: &str, part: &str) {
    assert!(text.contains(part), "`{part}` isn't in:\n{text}");
}

#[test]
fn a_new_project_builds() {
    let p = Project::new("new");
    contains(&p.good(&["new", "my-game"]), "created my-game/src/server/main.server.rs");
    contains(&p.bad(&["new", "my-game"]), "my-game is there already");
    let out = p.good(&["build", "my-game"]);
    contains(&out, "wrote out/client/main.client.luau");
    contains(&out, "wrote out/server/main.server.luau");
    assert!(!out.contains("note:") && !out.contains("warning"), "{out}");
    contains(&p.good(&["build", "my-game"]), "0 written, 2 unchanged");
    contains(&p.read("my-game/default.project.json"), "\"name\": \"my-game\"");
    contains(&p.read("my-game/Cargo.toml"), "path = \"src/server/main.server.rs\"");
}

#[test]
fn scripts_come_and_go() {
    let p = Project::new("scripts");
    p.file("src/a.server.rs", "mod parts;\nfn main() { parts::hello(); }")
        .file("src/parts.rs", "mod inner;\npub fn hello() { inner::hi(); }")
        .file("src/parts/inner.rs", "pub fn hi() { println!(\"hi\"); }")
        .file("src/deep/b.client.rs", "fn main() { println!(\"{}\", shared::N); }")
        .file("src/shared/lib.rs", "mod more;\npub use more::N;")
        .file("src/shared/more.rs", "pub const N: i32 = 7;")
        .file("out/mine.luau", "print('mine')");
    contains(&p.good(&["build", "--fast"]), "2 written");
    assert!(p.has("out/a.server.luau") && p.has("out/deep/b.client.luau") && !p.has("out/parts.luau"));
    contains(&p.read("out/a.server.luau"), "from src/a.server.rs");

    std::fs::remove_file(p.0.join("src/a.server.rs")).unwrap();
    std::fs::remove_file(p.0.join("src/parts.rs")).unwrap();
    std::fs::remove_dir_all(p.0.join("src/parts")).unwrap();
    contains(&p.good(&["build", "--fast"]), "removed out/a.server.luau");
    assert!(!p.has("out/a.server.luau") && p.has("out/mine.luau"));

    // Someone else's file stays.
    p.file("src/mine.server.rs", "fn main() {}").file("out/mine.server.luau", "print('mine')");
    contains(&p.bad(&["build", "--fast"]), "out/mine.server.luau is there already");
    assert_eq!(p.read("out/mine.server.luau"), "print('mine')");
}

#[test]
fn errors_keep_the_old_output() {
    let p = Project::new("errors");
    p.file("src/a.server.rs", "fn main() { println!(\"{}\", shared::f()); }").file("src/b.server.rs", "fn main() {}");
    p.file("src/shared/lib.rs", "pub fn f() -> i32 { 1 }").good(&["build", "--fast"]);
    let old = p.read("out/a.server.luau");
    p.file("src/shared/lib.rs", "pub fn f() -> i32 { true }");
    let out = p.bad(&["build", "--fast"]);
    contains(&out, "--> src/shared/lib.rs:1:21");
    assert_eq!(out.matches("error:").count(), 1, "{out}");
    assert_eq!(p.read("out/a.server.luau"), old);
}

#[test]
fn check_writes_no_luau() {
    let p = Project::new("check");
    p.file("src/a.server.rs", "fn main() {}");
    contains(&p.good(&["check", "--fast"]), "no errors");
    assert!(!p.has("out"));
}

#[test]
fn cargo_finds_ownership_errors() {
    let p = Project::new("ownership");
    p.file("src/a.server.rs", "fn main() {\n    let v = vec![1];\n    drop(v);\n    println!(\"{v:?}\");\n}\n");
    let out = p.bad(&["build"]);
    contains(&out, "borrow of moved value: `v`");
    contains(&out.replace('\\', "/"), "--> src/a.server.rs:4");
    assert!(!p.has("out"));
    p.file(
        "src/a.server.rs",
        "use roblox::*;\nfn main() {\n    let p = Part::new();\n    let q = p.clone();\n    println!(\"{p}{q}\");\n}\n",
    );
    p.good(&["build"]);
}

#[test]
fn rattle_files_lose_their_contracts() {
    let p = Project::new("rattle");
    let add = "pub fn add(a: i32, b: i32) -> i32\n    requires { a < 100 && b < 100 }\n    ensures { result == a + b }\n{\n    a + b\n}\n";
    p.file("src/a.server.rt", &format!("{add}\nfn main() {{\n    println!(\"{{}}\", add(1, 2));\n}}\n"));
    let out = p.good(&["build"]);
    contains(&out, "2 contracts were skipped for src/a.server.rt");
    assert!(!p.has("Cargo.toml"));
    contains(&p.read("out/a.server.luau"), "function add(a: number, b: number): number");
    // Lines still fit.
    p.file(
        "src/a.server.rt",
        &format!("{add}\nfn main() {{\n    let v = vec![1];\n    drop(v);\n    println!(\"{{v:?}}\");\n}}\n"),
    );
    contains(&p.bad(&["build"]).replace('\\', "/"), "--> src/a.server.rt:11");
}

#[test]
fn a_module_can_be_required() {
    let p = Project::new("module");
    p.file(
        "src/shop.rs",
        "use std::collections::HashMap;\n\
         /// An item.\n#[derive(Clone, Debug)]\npub struct Item { pub name: String, pub price: i32, pub tag: Option<String> }\n\
         pub const TAX: f64 = 0.5;\n\
         pub fn total(items: &[Item]) -> i32 { items.iter().map(|i| i.price).sum() }\n\
         pub fn cheapest(items: Vec<Item>) -> Option<Item> { items.into_iter().min_by_key(|i| i.price) }\n\
         pub fn by_name(items: Vec<Item>) -> HashMap<String, Item> { items.into_iter().map(|i| (i.name.clone(), i)).collect() }\n\
         pub(crate) fn hidden<T>(x: T) -> T { x }\n\
         pub fn show(n: i32) { println!(\"{}\", hidden(n)); }\n",
    );
    p.good(&["build"]);
    p.file(
        "out/test.luau",
        "local shop = require(\"./shop\")\n\
         local items = { { name = \"hat\", price = 5 }, { name = \"pet\", price = 3, tag = \"new\" } }\n\
         print(shop.TAX, shop.total(items), shop.cheapest(items).name, shop.cheapest({}))\n\
         print(shop.by_name(items).pet.tag, shop.hidden)\n\
         shop.show(4)\n\
         print(pcall(shop.total, { { name = \"hat\", price = 1.5 } }))\n\
         print(pcall(shop.show))\n",
    );
    let luau = std::env::var("LUAU").unwrap_or_else(|_| "luau".into());
    let out = Command::new(luau).arg("test.luau").current_dir(p.0.join("out")).output().expect("set LUAU");
    let expected = "0.5\t8\tpet\tnil\nnew\tnil\n4\n\
                    false\titems: 0.price: expected a whole number that fits `i32`, got number\n\
                    false\tn: expected a whole number that fits `i32`, got nothing\n";
    let got: String = text(&out)
        .lines()
        .map(|l| match l.split_once(".luau:") {
            Some((_, rest)) => format!("false\t{}\n", rest.split_once(": ").unwrap().1),
            None => format!("{l}\n"),
        })
        .collect();
    assert_eq!(got, expected);
}

/// `luau!` in a script passes `cargo check` too.
#[test]
fn a_script_can_hold_luau() {
    let p = Project::new("luau");
    p.file(
        "src/a.server.rs",
        "use roblox::*;\n\
         #[allow(unused_variables)]\nfn wave(x: f64) -> f64 { luau!(\"math.sin($x) * 2\") }\n\
         fn main() { println!(\"{}\", wave(1.0)); }\n",
    );
    let out = p.good(&["build"]);
    assert!(!out.contains("warning"), "{out}");
    contains(&p.read("out/a.server.luau"), "math.sin(1) * 2");
}

#[test]
fn one_file_alone() {
    let p = Project::new("file");
    p.file("hi.rs", "fn main() { println!(\"hi\"); }");
    contains(&p.good(&["build", "hi.rs", "--fast", "-o", "-"]), "print(\"hi\")");
    p.good(&["build", "hi.rs"]);
    contains(&p.read("hi.luau"), "print(\"hi\")");
}

#[test]
fn explains_wrong_commands() {
    let p = Project::new("wrong");
    contains(&p.good(&[]), "rattleluau build [PATH]");
    contains(&p.bad(&["bild"]), "there is no command `bild`");
    contains(&p.bad(&["build", "--fats"]), "there is no option `--fats`");
    contains(&p.bad(&["build"]), "has no `src` folder");
    contains(&p.file("src/x.txt", "").bad(&["build"]), "src has no scripts");
}
