//! Picks the helpers that a script uses, with those that they need.

use crate::types::IntTy;
use std::collections::BTreeSet;

const RT: &str = include_str!("../lib/rt.luau");

struct Helper {
    /// The names that it defines: `rt.name`, or a plain local name.
    names: Vec<String>,
    text: String,
}

fn helpers() -> Vec<Helper> {
    let mut out: Vec<Helper> = Vec::new();
    let mut comment = String::new();
    for line in RT.lines() {
        let starts = line.starts_with("function rt.") || line.starts_with("local ");
        if starts {
            let head = line.trim_start_matches("local ").trim_start_matches("function ");
            let names = head.split([' ', '(']).next().unwrap_or("");
            let mut names = vec![names.trim_end_matches(',').to_string()];
            if !line.contains("function")
                && let Some((left, _)) = head.split_once(" = ")
            {
                names = left.split(", ").map(str::to_string).collect();
            }
            out.push(Helper { names, text: std::mem::take(&mut comment) });
        } else if line.starts_with("--") {
            comment.push_str(line);
            comment.push('\n');
            continue;
        } else if line.is_empty() {
            // A comment with a gap after it is a heading.
            comment.clear();
        }
        if let Some(last) = out.last_mut() {
            last.text.push_str(line);
            last.text.push('\n');
        }
    }
    out
}

/// Every name in the text that could be a helper's.
fn words(text: &str) -> BTreeSet<&str> {
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
    let code = text.lines().filter(|l| !l.trim_start().starts_with("--"));
    code.flat_map(|l| l.split(|c: char| !is_word(c))).filter(|w| !w.is_empty()).collect()
}

/// The helpers' code for a script whose own code is `text`.
pub fn select(text: &str) -> String {
    let mut all = helpers();
    let mut wanted: BTreeSet<String> = BTreeSet::new();
    let mut queue: Vec<String> = words(text).into_iter().filter(|w| w.starts_with("rt.")).map(String::from).collect();
    while let Some(name) = queue.pop() {
        if !wanted.insert(name.clone()) {
            continue;
        }
        if let Some(text) = integer(&name)
            && !all.iter().any(|h| h.names.contains(&name))
        {
            all.push(Helper { names: vec![name.clone()], text });
        }
        let Some(helper) = all.iter().find(|h| h.names.contains(&name)) else {
            panic!("the runtime lacks `{name}`");
        };
        let found: Vec<String> = words(&helper.text)
            .into_iter()
            .filter(|w| w.starts_with("rt.") || all.iter().any(|h| h.names.iter().any(|n| n == w)))
            .map(String::from)
            .collect();
        queue.extend(found);
    }
    if wanted.is_empty() {
        return String::new();
    }
    let mut out = String::from("local rt = {}\n\n");
    for helper in &all {
        if helper.names.iter().any(|n| wanted.contains(n)) {
            out.push_str(helper.text.trim_end());
            out.push_str("\n\n");
        }
    }
    out
}

/// Arithmetic on one integer type, as `rt.add_i32`.
fn integer(name: &str) -> Option<String> {
    let (op, ty) = name.strip_prefix("rt.")?.rsplit_once('_')?;
    let ty = IntTy::ALL.into_iter().find(|t| t.name() == ty)?;
    let (lo, hi) = ty.exact_range();
    let wide = ty.small_bits().is_none();
    let bits = ty.bits();
    let (lo_test, hi_test) = (format!("x < {lo}"), format!("x > {hi}"));
    let overflow = |what: &str| format!("fail(\"attempt to {what} with overflow\")");
    // Past 2^53, a 64-bit number isn't an overflow in Rust, but isn't exact here.
    let checks = |what: &str| -> String {
        if !wide {
            return format!("\tif {lo_test} or {hi_test} then\n\t\t{}\n\tend\n", overflow(what));
        }
        if ty.signed() {
            return format!("\tif {lo_test} or {hi_test} then\n\t\tinexact()\n\tend\n");
        }
        let below = format!("\tif x < 0 then\n\t\t{}\n\tend\n", overflow(what));
        let above = format!("\tif {hi_test} then\n\t\tinexact()\n\tend\n");
        if what == "subtract" { below } else { above }
    };
    if op == "read" {
        return Some(format!(
            "function rt.read_{0}(x)\n\tif type(x) ~= \"number\" or x % 1 ~= 0 or {lo_test} or {hi_test} then\n\t\t\
             rt.bad(x, \"a whole number that fits `{0}`\")\n\tend\n\treturn x\nend\n",
            ty.name()
        ));
    }
    let binary = |value: &str, what: &str| {
        format!("function {name}(a, b)\n\tlocal x = {value}\n{}\treturn x\nend\n", checks(what))
    };
    let shift = |value: String, way: &str| {
        let test = format!("\tif b < 0 or b >= {bits} then\n\t\t{}\n\tend\n", overflow(&format!("shift {way}")));
        format!("function {name}(a, b)\n{test}\treturn {value}\nend\n")
    };
    Some(match op {
        "add" => binary("a + b", "add"),
        "sub" => binary("a - b", "subtract"),
        "mul" => binary("a * b + 0", "multiply"),
        "div" => {
            let zero = "\tif b == 0 then\n\t\tfail(\"attempt to divide by zero\")\n\tend\n";
            format!("function {name}(a, b)\n{zero}\tlocal x = rt.trunc(a / b)\n{}\treturn x\nend\n", checks("divide"))
        }
        "rem" => {
            let zero =
                "\tif b == 0 then\n\t\tfail(\"attempt to calculate the remainder with a divisor of zero\")\n\tend\n";
            let least = if wide {
                String::new()
            } else {
                let fail = overflow("calculate the remainder");
                format!("\tif b == -1 and a == {lo} then\n\t\t{fail}\n\tend\n")
            };
            format!("function {name}(a, b)\n{zero}{least}\treturn math.fmod(a, b) + 0\nend\n")
        }
        "neg" => format!("function {name}(a)\n\tlocal x = 0 - a\n{}\treturn x\nend\n", checks("negate")),
        "shl" if wide => shift("rt.exact(a * 2 ^ b)".into(), "left"),
        "shl" => shift(format!("rt.wrap(a * 2 ^ b, {bits}, {})", ty.signed()), "left"),
        "shr" => shift("a // 2 ^ b".into(), "right"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_what_is_used() {
        let text = select("rt.add_i32(1, 2)");
        assert!(text.contains("function rt.add_i32(a, b)"));
        assert!(text.contains("local function fail("));
        assert!(!text.contains("rt.sort_by"));
        assert_eq!(select("print(1)"), "");
    }

    #[test]
    fn no_two_helpers_share_a_name() {
        let mut names: Vec<String> = helpers().into_iter().flat_map(|h| h.names).collect();
        names.sort();
        let twice: Vec<_> = names.windows(2).filter(|w| w[0] == w[1]).collect();
        assert!(twice.is_empty(), "{twice:?}");
    }

    #[test]
    fn every_helper_finds_what_it_needs() {
        for helper in helpers() {
            select(&helper.names.iter().filter(|n| n.starts_with("rt.")).cloned().collect::<Vec<_>>().join(" "));
        }
    }
}
