//! The text of `format!` and its like.

use crate::ast::Name;
use crate::hir::{Count, Spec};
use crate::span::{Diag, Result, Span, bail};

pub enum Which {
    At(usize),
    Named(Name),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Display,
    Debug,
    Hex,
    UpperHex,
    Binary,
    Octal,
}

pub enum Piece {
    Text(String),
    Arg { which: Which, kind: Show, spec: Spec, width: Option<Which>, precision: Option<Which> },
}

pub fn parse(text: &str, span: Span) -> Result<Vec<Piece>> {
    let mut out = Vec::new();
    let mut lit = String::new();
    let mut next = 0;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        if (c == '{' || c == '}') && rest.starts_with(c) {
            lit.push(c);
            rest = &rest[1..];
        } else if c == '{' {
            let Some(end) = rest.find('}') else { return Err(unclosed(span)) };
            let arg = &rest[..end];
            rest = &rest[end + 1..];
            if !lit.is_empty() {
                out.push(Piece::Text(std::mem::take(&mut lit)));
            }
            out.push(argument(arg, &mut next, span)?);
        } else if c == '}' {
            return Err(Diag::new(span, "this text has a `}` with no `{` before it").help("write `}}` for a brace"));
        } else {
            lit.push(c);
        }
    }
    if !lit.is_empty() {
        out.push(Piece::Text(lit));
    }
    Ok(out)
}

fn unclosed(span: Span) -> Diag {
    Diag::new(span, "this text has a `{` that is never closed").help("write `{{` for a brace")
}

fn which(text: &str, span: Span) -> Result<Which> {
    if let Ok(i) = text.parse() {
        return Ok(Which::At(i));
    }
    let mut chars = text.chars();
    let starts = chars.next().is_some_and(|c| c == '_' || c.is_alphabetic());
    if starts && chars.all(|c| c == '_' || c.is_alphanumeric()) {
        return Ok(Which::Named(text.into()));
    }
    Err(Diag::new(span, format!("`{{{text}}}` isn't a name"))
        .help("only a variable's name goes in the braces; pass anything else after the text"))
}

fn argument(text: &str, next: &mut usize, span: Span) -> Result<Piece> {
    let (name, spec_text) = text.split_once(':').unwrap_or((text, ""));
    let auto = |next: &mut usize| {
        *next += 1;
        Which::At(*next - 1)
    };
    let mut spec = Spec::default();
    let mut rest: Vec<char> = spec_text.trim_end().chars().collect();
    let is_align = |c: Option<&char>| matches!(c, Some('<' | '^' | '>'));
    if is_align(rest.get(1)) {
        spec.fill = Some(rest[0]);
        spec.align = Some(rest[1]);
        rest.drain(..2);
    } else if is_align(rest.first()) {
        spec.align = Some(rest.remove(0));
    }
    let eat = |rest: &mut Vec<char>, c: char| {
        let yes = rest.first() == Some(&c);
        if yes {
            rest.remove(0);
        }
        yes
    };
    spec.plus = eat(&mut rest, '+');
    spec.alt = eat(&mut rest, '#');
    if rest.first() == Some(&'0') && rest.get(1) != Some(&'$') {
        spec.zero = true;
        rest.remove(0);
    }
    let mut width = None;
    let mut precision = None;
    match count(&mut rest, span)? {
        Some(Ok(n)) => spec.width = Some(Count::Is(n)),
        Some(Err(w)) => width = Some(w),
        None => {}
    }
    if eat(&mut rest, '.') {
        if eat(&mut rest, '*') {
            precision = Some(auto(next));
        } else {
            match count(&mut rest, span)? {
                Some(Ok(n)) => spec.precision = Some(Count::Is(n)),
                Some(Err(p)) => precision = Some(p),
                None => bail!(span, "expected a number after `.` in `{{{text}}}`"),
            }
        }
    }
    let kind = match rest.iter().collect::<String>().as_str() {
        "" => Show::Display,
        "?" => Show::Debug,
        "x" => Show::Hex,
        "X" => Show::UpperHex,
        "b" => Show::Binary,
        "o" => Show::Octal,
        other => bail!(span, "RattleLuau doesn't know the format `{other}` in `{{{text}}}`"),
    };
    let which = if name.trim().is_empty() { auto(next) } else { which(name.trim(), span)? };
    Ok(Piece::Arg { which, kind, spec, width, precision })
}

/// A number, or an argument that holds one, as in `width$`.
fn count(rest: &mut Vec<char>, span: Span) -> Result<Option<std::result::Result<usize, Which>>> {
    if let Some(end) = rest.iter().position(|c| *c == '$')
        && rest[..end].iter().all(|c| *c == '_' || c.is_alphanumeric())
        && end > 0
    {
        let name: String = rest.drain(..=end).take(end).collect();
        return Ok(Some(Err(which(&name, span)?)));
    }
    let end = rest.iter().position(|c| !c.is_ascii_digit()).unwrap_or(rest.len());
    if end == 0 {
        return Ok(None);
    }
    let digits: String = rest.drain(..end).collect();
    match digits.parse() {
        Ok(n) if n <= 65535 => Ok(Some(Ok(n))),
        _ => Err(Diag::new(span, "this width is too large")),
    }
}
