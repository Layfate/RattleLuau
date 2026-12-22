//! Pieces of Luau text, and the templates of `luau!`.

use crate::span::{Diag, Result, Span};

/// What running an expression can do. The order matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Eff {
    /// The same whenever it is read.
    Const,
    /// Depends on what other code may change.
    Read,
    /// May fail, but changes nothing.
    Fail,
    /// May change something.
    Effect,
}

/// How tightly an expression holds together.
pub mod prec {
    pub const IF: u8 = 0;
    pub const OR: u8 = 1;
    pub const AND: u8 = 2;
    pub const COMPARE: u8 = 3;
    pub const CONCAT: u8 = 4;
    pub const ADD: u8 = 5;
    pub const MUL: u8 = 6;
    pub const UNARY: u8 = 7;
    pub const POW: u8 = 8;
    pub const LITERAL: u8 = 9;
    /// Something that can be called or indexed.
    pub const PATH: u8 = 10;
}

/// A Luau expression.
#[derive(Clone, Debug)]
pub struct V {
    pub s: String,
    pub prec: u8,
    pub eff: Eff,
    /// A whole number that is known.
    pub num: Option<i128>,
    /// A variable made for this value alone.
    pub owned: bool,
    /// The parts of a tuple that is written here.
    pub items: Option<std::rc::Rc<[V]>>,
}

impl V {
    pub fn new(s: impl Into<String>, prec: u8, eff: Eff) -> V {
        V { s: s.into(), prec, eff, num: None, owned: false, items: None }
    }

    pub fn name(s: impl Into<String>) -> V {
        V::new(s, prec::PATH, Eff::Const)
    }

    pub fn call(s: impl Into<String>) -> V {
        V::new(s, prec::PATH, Eff::Effect)
    }

    pub fn literal(s: impl Into<String>) -> V {
        V::new(s, prec::LITERAL, Eff::Const)
    }

    pub fn int(n: i128) -> V {
        let prec = if n < 0 { prec::UNARY } else { prec::LITERAL };
        V { num: Some(n), ..V::new(n.to_string(), prec, Eff::Const) }
    }

    pub fn nil() -> V {
        V::literal("nil")
    }

    /// The text, in parentheses if it is looser than `min`.
    pub fn at(&self, min: u8) -> String {
        if self.prec < min { format!("({})", self.s) } else { self.s.clone() }
    }

    /// Whether writing it twice costs nothing and means the same.
    pub fn repeats(&self) -> bool {
        self.eff <= Eff::Read
            && self.s.len() < 60
            && (self.prec == prec::LITERAL && !self.s.contains(['{', '\n'])
                || self.s.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.'))
                || self.prec == prec::UNARY && self.num.is_some())
    }

    pub fn is_call(&self) -> bool {
        self.prec == prec::PATH && self.s.ends_with(')') && !self.s.starts_with('(')
    }
}

/// Quotes text as a Luau string.
pub fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    escape(text, '"', &mut out);
    out + "\""
}

/// Writes text for the inside of a string that ends at `mark`.
pub fn escape(text: &str, mark: char, out: &mut String) {
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\\' => out.push_str("\\\\"),
            '{' if mark == '`' => out.push_str("\\{"),
            c if c == mark => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => out.push_str(&format!("\\u{{{:X}}}", c as u32)),
            c => out.push(c),
        }
    }
}

pub fn number(n: f64) -> V {
    if n.is_nan() {
        return V::new("0 / 0", prec::MUL, Eff::Const);
    }
    if n.is_infinite() {
        let s = if n > 0.0 { "math.huge" } else { "-math.huge" };
        return V::new(s, if n > 0.0 { prec::PATH } else { prec::UNARY }, Eff::Const);
    }
    if n == std::f64::consts::PI {
        return V::name("math.pi");
    }
    let plain = n.to_string();
    let short = format!("{n:e}");
    let s = if plain.len() > short.len() + 6 || n.abs() > 9007199254740992.0 { short } else { plain };
    V::new(s, if n.is_sign_negative() { prec::UNARY } else { prec::LITERAL }, Eff::Const)
}

const KEYWORDS: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local", "nil", "not", "or",
    "repeat", "return", "then", "true", "until", "while",
];

/// Names that generated code uses, and that no variable may hide.
const GLOBALS: &[&str] = &[
    "bit32",
    "buffer",
    "continue",
    "error",
    "export",
    "game",
    "getmetatable",
    "ipairs",
    "math",
    "next",
    "pairs",
    "pcall",
    "print",
    "rawequal",
    "rawget",
    "rawset",
    "require",
    "rt",
    "script",
    "select",
    "setmetatable",
    "string",
    "table",
    "task",
    "tonumber",
    "tostring",
    "type",
    "typeof",
    "utf8",
    "vector",
    "vtables",
    "warn",
    "workspace",
    "Instance",
    "Enum",
    "Vector3",
    "Vector2",
    "CFrame",
    "Color3",
    "UDim",
    "UDim2",
    "TweenInfo",
    "RaycastParams",
    "Random",
    "Ray",
    "Rect",
    "Region3",
    "NumberRange",
    "NumberSequence",
    "ColorSequence",
    "BrickColor",
    "DateTime",
    "NumberSequenceKeypoint",
    "ColorSequenceKeypoint",
    "OverlapParams",
    "PhysicalProperties",
    "Font",
    "Axes",
    "Faces",
    "os",
    "coroutine",
    "debug",
    "wait",
    "delay",
    "spawn",
    "shared",
    "plugin",
    "tick",
    "time",
    "_G",
];

pub fn is_keyword(name: &str) -> bool {
    KEYWORDS.contains(&name)
}

pub fn is_reserved(name: &str) -> bool {
    is_keyword(name) || GLOBALS.contains(&name)
}

/// The loosest operator outside of any brackets.
pub fn precedence(text: &str) -> u8 {
    let text = text.trim();
    if text.starts_with("if ") {
        return prec::IF;
    }
    if text.starts_with("function(") && text.ends_with("end") {
        return prec::LITERAL;
    }
    let mut depth = 0;
    let mut mark: Option<char> = None;
    let mut best = prec::PATH;
    let mut outside = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(m) = mark {
            if c == '\\' {
                chars.next();
            } else if c == m {
                mark = None;
            }
            continue;
        }
        match c {
            '"' | '\'' | '`' => {
                mark = Some(c);
                outside.push('\u{1}');
            }
            '(' | '[' | '{' => {
                if depth == 0 {
                    outside.push(c);
                }
                depth += 1;
            }
            ')' | ']' | '}' => depth -= 1,
            _ if depth == 0 => outside.push(c),
            _ => {}
        }
    }
    let levels: &[(&[&str], u8)] = &[
        (&[" or "], prec::OR),
        (&[" and "], prec::AND),
        (&[" == ", " ~= ", " < ", " > ", " <= ", " >= "], prec::COMPARE),
        (&[" .. "], prec::CONCAT),
        (&[" + ", " - "], prec::ADD),
        (&[" * ", " / ", " // ", " % "], prec::MUL),
    ];
    for (ops, level) in levels {
        if ops.iter().any(|op| outside.contains(op)) {
            best = best.min(*level);
        }
    }
    if outside.starts_with('-') || outside.starts_with('#') || outside.starts_with("not ") {
        best = best.min(prec::UNARY);
    }
    if outside.contains(" ^ ") {
        best = best.min(prec::POW);
    }
    if best == prec::PATH && outside.starts_with(['{', '\u{1}', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9']) {
        best = prec::LITERAL;
    }
    best
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Plain,
    /// As a container holds it. A function takes and gives such values.
    Slot,
    /// A function that takes such values.
    Args,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text(String),
    Arg(String, Mode),
    /// `$name(a, b)`, for what the compiler has to fill in.
    Fill(String, Vec<String>),
}

const FILLS: &[&str] = &[
    "fn", "clone", "nullable", "simple", "ref", "field", "detach", "ptr_eq", "bits", "class", "reader", "writer",
    "send", "count",
];

pub fn parse_template(text: &str, span: Span) -> Result<Vec<Part>> {
    let mut out = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('$') {
        plain.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix('$') {
            plain.push('$');
            rest = after;
            continue;
        }
        let end = rest.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(rest.len());
        let name = &rest[..end];
        if name.is_empty() {
            return Err(Diag::new(span, "expected a parameter's name after `$`"));
        }
        rest = &rest[end..];
        if !plain.is_empty() {
            out.push(Part::Text(std::mem::take(&mut plain)));
        }
        if FILLS.contains(&name) && rest.starts_with('(') {
            let mut depth = 0;
            let close = rest.char_indices().find(|(_, c)| {
                depth += match c {
                    '(' => 1,
                    ')' => -1,
                    _ => 0,
                };
                depth == 0
            });
            let Some((close, _)) = close else { return Err(Diag::new(span, "this `(` is never closed")) };
            let args = rest[1..close].split(", ").map(|a| a.trim().to_string()).collect();
            out.push(Part::Fill(name.into(), args));
            rest = &rest[close + 1..];
            continue;
        }
        let (mode, skip) = if rest.starts_with(":slot") {
            (Mode::Slot, 5)
        } else if rest.starts_with(":args") {
            (Mode::Args, 5)
        } else {
            (Mode::Plain, 0)
        };
        rest = &rest[skip..];
        out.push(Part::Arg(name.into(), mode));
    }
    plain.push_str(rest);
    if !plain.is_empty() {
        out.push(Part::Text(plain));
    }
    Ok(out)
}

/// Whether running the text can only compute, and not change anything or fail.
pub fn is_pure(text: &str) -> bool {
    let bytes = text.as_bytes();
    for (i, _) in text.match_indices('(') {
        let start = text[..i]
            .rfind(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '.' | ':'))
            .map_or(0, |j| j + text[j..].chars().next().map_or(1, char::len_utf8));
        let name = &text[start..i];
        let word = name.is_empty() || matches!(name, "and" | "or" | "not" | "if" | "then" | "else" | "elseif");
        let known = ["math.", "bit32.", "string."].iter().any(|p| name.starts_with(p));
        if !(word && (i == 0 || bytes[i - 1] != b')')) && !known {
            return false;
        }
    }
    true
}
