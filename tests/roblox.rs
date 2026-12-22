//! Runs game scripts in a stand-in for Roblox, which knows the API and checks
//! every use of it: `LUAU=path/to/luau cargo test --test roblox`.
//!
//! `BLESS=1` writes down what the games print, instead of comparing it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/roblox");

fn luau() -> String {
    std::env::var("LUAU").unwrap_or_else(|_| "luau".into())
}

fn build(file: &Path) -> Result<String, String> {
    let out =
        Command::new(env!("CARGO_BIN_EXE_rattleluau")).args(["build", "--fast", "-o", "-"]).arg(file).output().unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).replace("\r\n", "\n");
    if out.status.success() { Ok(text(&out.stdout)) } else { Err(text(&out.stderr)) }
}

/// Runs a script, then the test's own steps beside it.
fn play(name: &str, script: &str, steps: &str) -> String {
    let read = |f: &str| std::fs::read_to_string(format!("{DIR}/{f}")).unwrap();
    let text = format!(
        "{}{}\nplay(function()\n{script}\nend, function()\n{steps}\nend)\n",
        read("api.luau"),
        read("mock.luau")
    );
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("roblox");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{name}.luau"));
    std::fs::write(&file, text).unwrap();
    let out = Command::new(luau()).arg(&file).output().expect("set LUAU to Luau's command line program");
    (String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr)).replace("\r\n", "\n")
}

#[test]
fn games() {
    let mut failed = Vec::new();
    for entry in std::fs::read_dir(DIR).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let name = path.file_name().unwrap().to_str().unwrap().split('.').next().unwrap().to_string();
        let steps = std::fs::read_to_string(format!("{DIR}/{name}.play.luau")).unwrap();
        let got = match build(&path) {
            Ok(script) => play(&name, &script, &steps),
            Err(why) => why,
        };
        failed.extend(differs(&name, &got));
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Compares what a game printed with what it should print.
fn differs(name: &str, got: &str) -> Option<String> {
    let file = format!("{DIR}/{name}.out");
    if std::env::var("BLESS").is_ok() {
        std::fs::write(&file, got).unwrap();
        return None;
    }
    let want = std::fs::read_to_string(&file).unwrap_or_default().replace("\r\n", "\n");
    (got != want).then(|| format!("{name} printed:\n{got}"))
}

/// Plays `examples/crystal-mine`, the server and a client together.
#[test]
fn the_example_game() {
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("crystal-mine");
    let game = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/crystal-mine");
    let made = Command::new(env!("CARGO_BIN_EXE_rattleluau"))
        .args(["build", "--fast", game, "--out"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    let read = |f: PathBuf| std::fs::read_to_string(f).unwrap();
    let steps = read(Path::new(DIR).join("crystal-mine.play.luau"));
    let steps = steps.replace("--[[client]]", &read(out.join("client/main.client.luau")));
    let got = play("crystal-mine", &read(out.join("server/main.server.luau")), &steps);
    if let Some(why) = differs("crystal-mine", &got) {
        panic!("{why}");
    }
}

/// Plays the game that `rattleluau new` makes, the server and a client together.
#[test]
fn the_starter_game() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("starter");
    let _ = std::fs::remove_dir_all(&folder);
    for args in [vec!["new"], vec!["build", "--fast"]] {
        let out = Command::new(env!("CARGO_BIN_EXE_rattleluau")).args(args).arg(&folder).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }
    let read = |f: &str| std::fs::read_to_string(folder.join(f)).unwrap();
    let steps = format!(
        r#"
        local ann = join("Ann", 1)
        state[game:GetService("Players")].props.LocalPlayer = ann
        task.spawn(function() {} end)
        step(1)
        local gui = instance("PlayerGui")
        gui.Name = "PlayerGui"
        gui.Parent = ann
        step(1)
        ann.Character = instance("Model")
        local foot = instance("Part")
        foot.Parent = ann.Character
        local label = gui.Coins:FindFirstChildOfClass("TextLabel")
        print(label.Text)
        for _, coin in workspace:GetChildren() do
            fire(coin, "Touched", foot)
            print(label.Text)
        end
        print(#workspace:GetChildren())"#,
        read("out/client/main.client.luau")
    );
    let got = play("starter", &read("out/server/main.server.luau"), &steps);
    let mut want = "10 coins are waiting\nFind the coins!\n".to_string();
    for n in 1..=10 {
        want += &format!("to Ann:\t{{_0={n} tag=Coins}}\n");
        if n == 10 {
            want += "to all:\t{seconds=2 tag=AllFound}\n";
        }
        want += &match n {
            1 => "1 coin\n".to_string(),
            10 => "All found in 2.0 s\n".to_string(),
            n => format!("{n} coins\n"),
        };
    }
    assert_eq!(got, want + "0\n");
}

/// A value of a type that the generated library takes.
fn sample(ty: &str, enums: &HashMap<String, String>) -> Option<String> {
    if let Some(of) = ty.strip_prefix("Option<").and_then(|t| t.strip_suffix('>')) {
        return Some(format!("Some({})", sample(of, enums)?));
    }
    if let Some(name) = ty.strip_prefix("Enum::") {
        return Some(format!("Enum::{name}::{}", enums.get(name)?));
    }
    Some(match ty {
        "f64" => "1.5".into(),
        "i32" | "i64" => "3".into(),
        "bool" => "true".into(),
        "&str" => "\"a\"".into(),
        "Vector3" | "Vector2" => format!("{ty}::zero()"),
        "CFrame" => "CFrame::identity()".into(),
        "Color3" => "Color3::from_rgb(1, 2, 3)".into(),
        "UDim" => "UDim::new(0.0, 1)".into(),
        "UDim2" => "UDim2::from_scale(0.5, 0.5)".into(),
        "BrickColor" => "BrickColor::new(\"Bright red\")".into(),
        "NumberRange" => "NumberRange::new(0.0, 1.0)".into(),
        "NumberSequence" => "NumberSequence::new(0.0)".into(),
        "ColorSequence" => "ColorSequence::new(Color3::new(0.0, 0.0, 0.0))".into(),
        "Font" => "Font::from_enum(Enum::Font::Arial)".into(),
        "Rect" => "Rect::new(Vector2::zero(), Vector2::zero())".into(),
        "Ray" => "Ray::new(Vector3::zero(), Vector3::one())".into(),
        "Region3" => "Region3::new(Vector3::zero(), Vector3::one())".into(),
        "Vector3int16" => "Vector3int16::new(1, 2, 3)".into(),
        "Region3int16" => "Region3int16::new(Vector3int16::new(1, 2, 3), Vector3int16::new(1, 2, 3))".into(),
        "PhysicalProperties" => "PhysicalProperties::new(1.0, 1.0, 1.0)".into(),
        "Faces" => "Faces::new(&[Enum::NormalId::Top])".into(),
        "Axes" => "Axes::new(&[Enum::Axis::X])".into(),
        "TweenInfo" => "TweenInfo::new(1.0)".into(),
        "DateTime" => "DateTime::from_unix_timestamp(5)".into(),
        "Content" => "Content::from_uri(\"a\")".into(),
        "&RaycastParams" => "&RaycastParams::new()".into(),
        "&OverlapParams" => "&OverlapParams::new()".into(),
        "Dictionary" => "Dictionary::new()".into(),
        "&Dictionary" => "&Dictionary::new()".into(),
        "Variant" => "Variant::new(1)".into(),
        "&Variant" => "&Variant::new(1)".into(),
        _ if ty.starts_with("&[") => match ty {
            "&[String]" => "&[\"a\".to_string()]".into(),
            "&[Variant]" => "&[Variant::new(1)]".into(),
            "&[Vector3]" => "&[Vector3::zero()]".into(),
            _ => format!("&[any::<{}>(\"any {}\")]", &ty[2..ty.len() - 1], &ty[2..ty.len() - 1]),
        },
        _ => {
            let class = ty.strip_prefix('&')?;
            class.chars().all(char::is_alphanumeric).then(|| format!("&any::<{class}>(\"any {class}\")"))?
        }
    })
}

/// Splits at the commas that aren't in brackets.
fn split(list: &str) -> Vec<&str> {
    let (mut out, mut depth, mut from) = (Vec::new(), 0, 0);
    for (i, c) in list.char_indices() {
        match c {
            '(' | '<' | '[' => depth += 1,
            ')' | '>' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(list[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(list[from..].trim());
    out.retain(|p| !p.is_empty());
    out
}

/// Calls every generated function once, and checks each call against the dump.
#[test]
fn every_call_fits_the_api() {
    let api = include_str!("../lib/roblox_api.rs");
    let mut enums = HashMap::new();
    for line in api.lines() {
        if let Some((name, items)) = line.trim().strip_prefix("enumeration!(").and_then(|l| l.split_once(" { ")) {
            enums.insert(name.to_string(), items.split([',', ' ']).next().unwrap().to_string());
        }
    }
    let mut out = String::from(
        "use roblox::*;\nfn any<T: Class>(name: &str) -> T { workspace().wait_for::<T>(name) }\n\
         fn attempt<F: FnOnce()>(what: &str, f: F) { if let Err(why) = pcall(f) { println!(\"{what}: {why}\"); } }\n",
    );
    let (mut class, mut fns, mut calls, mut skipped) = (String::new(), Vec::new(), 0, Vec::new());
    for line in api.lines() {
        if let Some(name) = line.strip_prefix("impl ").and_then(|l| l.strip_suffix(" {")) {
            class = if name.starts_with("Signal") { String::new() } else { name.to_string() };
            continue;
        }
        if line == "}" && !class.is_empty() {
            out.push_str("}\n");
            class.clear();
            continue;
        }
        let Some((head, _)) = line.strip_prefix("    pub fn ").and_then(|l| l.split_once(" { luau!")) else { continue };
        if class.is_empty() || head.contains('<') && head.find('<') < head.find('(') {
            continue;
        }
        if fns.last() != Some(&class) {
            let is_service = head.starts_with("service()");
            let get =
                if is_service { format!("{class}::service()") } else { format!("any::<{class}>(\"any {class}\")") };
            out.push_str(&format!("fn test_{class}() {{\n    let x = {get};\n"));
            fns.push(class.clone());
            if is_service {
                continue;
            }
        }
        let (name, rest) = head.split_once('(').unwrap();
        let (params, ret) = rest
            .rsplit_once(')')
            .map_or((rest, ""), |(p, r)| if r.is_empty() || r.starts_with(" ->") { (p, r) } else { (rest, "") });
        // A `)` in the result's type belongs to it.
        let (params, ret) = match rest.split_once(") -> ") {
            Some((p, r)) => (p, r),
            None => (params, ret),
        };
        let params = split(params);
        let of_self = params.first() == Some(&"&self");
        let args: Option<Vec<String>> =
            params.iter().skip(of_self as usize).map(|p| sample(p.split_once(": ").unwrap().1, &enums)).collect();
        let Some(args) = args else {
            skipped.push(format!("{class}.{head}"));
            continue;
        };
        let call = if of_self {
            format!("x.{name}({})", args.join(", "))
        } else {
            format!("{class}::{name}({})", args.join(", "))
        };
        let call = match ret.strip_prefix("Signal<") {
            Some(of) => {
                let n = split(of.trim_end_matches('>').trim_start_matches('(').trim_end_matches(')')).len();
                format!("{call}.connect(|{}| {{}})", vec!["_"; n].join(", "))
            }
            None => call,
        };
        out.push_str(&format!("    attempt(\"{class}.{name}\", move || {{ let _r = {call}; }});\n"));
        calls += 1;
    }
    out.push_str("fn main() {\n");
    for class in &fns {
        out.push_str(&format!("    test_{class}();\n"));
    }
    out.push_str("}\n");
    let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("every_call.rs");
    std::fs::write(&file, out).unwrap();
    let script = build(&file).unwrap_or_else(|why| panic!("{}", why.lines().take(60).collect::<Vec<_>>().join("\n")));
    let got = play("every_call", &format!("MAKE_RESULTS = true\n{script}"), "");
    assert!(
        got.is_empty(),
        "{} problems:\n{}",
        got.lines().count(),
        got.lines().take(80).collect::<Vec<_>>().join("\n")
    );
    assert!(skipped.is_empty(), "not called:\n{}", skipped.join("\n"));
    println!("{calls} calls");
    assert!(calls > 6000, "only {calls} calls");
}
