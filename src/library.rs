//! The library's sources, which are compiled along with each script.

use crate::ast::Item;
use crate::program::Program;
use crate::span::Result;
use crate::types::IntTy;

pub const STD: &str = include_str!("../lib/std.rs");

const ROBLOX: [&str; 3] =
    [include_str!("../lib/roblox.rs"), include_str!("../lib/roblox_own.rs"), include_str!("../lib/roblox_api.rs")];

/// The crate `roblox` for `rustc`, whose functions only have types.
pub fn roblox_crate() -> String {
    expand(&[include_str!("../lib/roblox_macros.rs"), ROBLOX[0], ROBLOX[2]].concat())
}

pub fn roblox() -> String {
    ROBLOX.concat()
}

/// Repeats each part between `//@each T: a b` and `//@end`, once for each type.
pub fn expand(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    let mut each: Option<(Vec<&str>, String)> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(list) = trimmed.strip_prefix("//@each T: ") {
            each = Some((list.split(' ').collect(), String::new()));
        } else if trimmed == "//@end" {
            let (list, body) = each.take().unwrap_or_default();
            for ty in list {
                out.push_str(&fill(&body, ty));
            }
        } else {
            let to = each.as_mut().map_or(&mut out, |(_, body)| body);
            to.push_str(line);
            to.push('\n');
        }
    }
    out
}

fn fill(body: &str, ty: &str) -> String {
    let mut out = body.replace("__T", ty);
    if let Some(int) = IntTy::ALL.into_iter().find(|t| t.name() == ty) {
        let (lo, hi) = int.exact_range();
        out = out
            .replace("__MIN", &lo.to_string())
            .replace("__MAX", &hi.to_string())
            .replace("__BITS", &int.bits().to_string())
            .replace("__BYTES", &(int.bits() / 8).to_string())
            .replace("__SIGNED", &int.signed().to_string())
            .replace("__U", &format!("u{}", ty.trim_start_matches('i')).replace("usize", "usize"));
    }
    out
}

/// The impls that Rust has for tuples, up to 8 parts.
pub fn tuples() -> String {
    let mut out = String::from("mod __tuples {\n");
    out.push_str(
        "use crate::cmp::Ordering; use crate::fmt::{Debug, Formatter}; use crate::hash::{Hash, __Key, __join};\n",
    );
    for n in 1..=8 {
        let each = |f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<Vec<_>>().join(" ");
        let all = each(&|i| format!("T{i},"));
        let bound = |tr: &str| each(&|i| format!("T{i}: {tr},"));
        let (a, b) = (each(&|i| format!("a{i},")), each(&|i| format!("b{i},")));
        let mut add = |tr: &str, body: String| {
            out.push_str(&format!("impl<{}> {tr} for ({all}) {{ {body} }}\n", bound(tr)));
        };
        let same = (0..n).map(|i| format!("*a{i} == *b{i}")).collect::<Vec<_>>().join(" && ");
        let pair = format!("let ({a}) = self; let ({b}) = other;");
        let compare = |f: &str, equal: &str| {
            each(&|i| format!("let o = a{i}.{f}(b{i}); if !matches!(o, {equal}) {{ return o; }}"))
        };
        add(
            "Clone",
            format!("fn clone(&self) -> Self {{ let ({a}) = self; ({}) }}", each(&|i| format!("a{i}.clone(),"))),
        );
        add("PartialEq", format!("fn eq(&self, other: &Self) -> bool {{ {pair} {same} }}"));
        add("Eq", String::new());
        let steps = compare("partial_cmp", "Some(Ordering::Equal)");
        add(
            "PartialOrd",
            format!(
                "fn partial_cmp(&self, other: &Self) -> Option<Ordering> {{ {pair} {steps} Some(Ordering::Equal) }}"
            ),
        );
        let steps = compare("cmp", "Ordering::Equal");
        add("Ord", format!("fn cmp(&self, other: &Self) -> Ordering {{ {pair} {steps} Ordering::Equal }}"));
        add(
            "Hash",
            format!(
                "fn __key(&self) -> __Key {{ let ({a}) = self; __join(&[{}]) }}",
                each(&|i| format!("a{i}.__key(),"))
            ),
        );
        add("Default", format!("fn default() -> Self {{ ({}) }}", each(&|i| format!("T{i}::default(),"))));
        add(
            "Debug",
            format!(
                "fn fmt(&self, f: &mut Formatter) -> crate::fmt::Result {{ let ({a}) = self; f.debug_tuple(\"\"){}.finish() }}",
                each(&|i| format!(".field(a{i})"))
            ),
        );
    }
    out + "}\n"
}

/// Parses library code, whose errors would be bugs of this compiler.
pub fn parse(program: &mut Program, name: &str, text: &str) -> Result<Vec<Item>> {
    let mut text = expand(text);
    if name == "std.rs" {
        text.push_str(&tuples());
    }
    let start = program.sources.add(name, &*text);
    Ok(crate::parser::parse(&text, start, false)?.items)
}
