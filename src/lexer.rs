//! Text to tokens. In a `.rt` file it also drops contracts and proofs, which
//! are written in another language (AnTT) and never run.

use crate::span::{Diag, Result, Span, bail};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(Rc<str>),
    Lifetime(Rc<str>),
    Int(u128, Option<Rc<str>>),
    Float(Rc<str>, Option<Rc<str>>),
    Str(Rc<str>),
    Char(char),
    Byte(u8),
    ByteStr(Rc<[u8]>),
    Punct(&'static str),
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

pub struct Lexed {
    pub tokens: Vec<Token>,
    /// How many contracts and proofs were dropped.
    pub contracts: usize,
}

/// The text of a `.rt` file with spaces for its contracts and proofs, for `rustc`.
pub fn without_contracts(src: &str) -> String {
    let mut lexer = Lexer { src, at: 0, start: 0, tokens: Vec::new(), contracts: 0, dropped: Vec::new() };
    // What doesn't lex was reported before.
    while lexer.token(true).unwrap_or(false) {}
    let mut out = String::with_capacity(src.len());
    let mut at = 0;
    for (from, to) in lexer.dropped {
        out.push_str(&src[at..from]);
        out.extend(src[from..to].chars().map(|c| if c == '\n' { '\n' } else { ' ' }));
        at = to;
    }
    out + &src[at..]
}

// Longest first.
const PUNCTS: &[&str] = &[
    "<<=", ">>=", "...", "..=", "::", "->", "=>", "==", "!=", "<=", ">=", "&&", "||", "+=", "-=", "*=", "/=", "%=",
    "^=", "&=", "|=", "<<", ">>", "..", "+", "-", "*", "/", "%", "^", "!", "&", "|", "=", "<", ">", "@", ".", ",", ";",
    ":", "#", "$", "?", "(", ")", "[", "]", "{", "}", "~",
];

pub fn lex(src: &str, start: u32, contracts: bool) -> Result<Lexed> {
    let mut lexer = Lexer { src, at: 0, start, tokens: Vec::new(), contracts: 0, dropped: Vec::new() };
    if let Some(rest) = src.strip_prefix('\u{feff}') {
        lexer.at = src.len() - rest.len();
    }
    if lexer.rest().starts_with("#!") && !lexer.rest()[2..].trim_start().starts_with('[') {
        lexer.at += lexer.rest().find('\n').unwrap_or(lexer.rest().len());
    }
    while lexer.token(contracts)? {}
    let end = Span { lo: start + src.len() as u32, hi: start + src.len() as u32 };
    lexer.tokens.push(Token { tok: Tok::Eof, span: end });
    Ok(Lexed { tokens: lexer.tokens, contracts: lexer.contracts })
}

struct Lexer<'a> {
    src: &'a str,
    at: usize,
    start: u32,
    tokens: Vec<Token>,
    contracts: usize,
    /// Where the contracts were.
    dropped: Vec<(usize, usize)>,
}

fn is_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_continue(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

impl<'a> Lexer<'a> {
    fn rest(&self) -> &'a str {
        &self.src[self.at..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn span(&self, from: usize) -> Span {
        Span { lo: self.start + from as u32, hi: self.start + self.at as u32 }
    }

    fn take_while(&mut self, keep: impl Fn(char) -> bool) -> &'a str {
        let rest = self.rest();
        let end = rest.find(|c| !keep(c)).unwrap_or(rest.len());
        self.at += end;
        &rest[..end]
    }

    fn skip_blank(&mut self) -> Result<()> {
        loop {
            self.take_while(char::is_whitespace);
            if self.rest().starts_with("//") {
                self.take_while(|c| c != '\n');
            } else if self.rest().starts_with("/*") {
                let from = self.at;
                let mut depth = 0;
                loop {
                    if self.rest().starts_with("/*") {
                        depth += 1;
                        self.at += 2;
                    } else if self.rest().starts_with("*/") {
                        depth -= 1;
                        self.at += 2;
                        if depth == 0 {
                            break;
                        }
                    } else if let Some(c) = self.peek() {
                        self.at += c.len_utf8();
                    } else {
                        let lo = self.start + from as u32;
                        bail!(Span { lo, hi: lo + 2 }, "this comment is never closed");
                    }
                }
            } else {
                return Ok(());
            }
        }
    }

    fn token(&mut self, contracts: bool) -> Result<bool> {
        self.skip_blank()?;
        let from = self.at;
        let Some(c) = self.peek() else { return Ok(false) };
        let tok = if c.is_ascii_digit() {
            self.number()?
        } else if c == '"' {
            self.at += 1;
            Tok::Str(self.string(from)?.into())
        } else if c == '\'' {
            self.quote()?
        } else if let Some(tok) = self.prefixed(from)? {
            tok
        } else if is_start(c) {
            let word = self.take_while(is_continue);
            if contracts && self.contract(word, from)? {
                return Ok(true);
            }
            Tok::Ident(word.into())
        } else if let Some(p) = PUNCTS.iter().find(|p| self.rest().starts_with(**p)) {
            self.at += p.len();
            Tok::Punct(p)
        } else {
            self.at += c.len_utf8();
            bail!(self.span(from), "unexpected character `{c}`");
        };
        self.tokens.push(Token { tok, span: self.span(from) });
        Ok(true)
    }

    /// Drops a clause such as `ensures { .. }`, a `ghost` item or a `prove!`.
    fn contract(&mut self, word: &str, from: usize) -> Result<bool> {
        let before = self.rest().trim_start();
        let skip = match word {
            "requires" | "ensures" | "invariant" | "decreases" => before.starts_with('{'),
            "prove" => before.starts_with('!'),
            "ghost" => true,
            _ => false,
        };
        if !skip {
            return Ok(false);
        }
        let Some(open) = self.rest().find('{') else {
            bail!(self.span(from), "expected `{{` after `{word}`");
        };
        self.at += open;
        let mut depth = 0usize;
        while let Some(c) = self.peek() {
            self.at += c.len_utf8();
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                break;
            }
        }
        if depth != 0 {
            bail!(self.span(from), "this `{word}` is never closed");
        }
        if matches!(word, "ghost" | "prove") {
            let gap = self.rest().len() - self.rest().trim_start().len();
            if self.rest()[gap..].starts_with([';', ',']) {
                self.at += gap + 1;
            }
        }
        self.contracts += 1;
        self.dropped.push((from, self.at));
        Ok(true)
    }

    fn prefixed(&mut self, from: usize) -> Result<Option<Tok>> {
        let rest = self.rest();
        let (bytes, body) = match rest.strip_prefix('b') {
            Some(body) => (true, body),
            None => (false, rest),
        };
        if bytes && body.starts_with('\'') {
            self.at += 1;
            let Tok::Char(c) = self.quote()? else { bail!(self.span(from), "expected a byte such as b'a'") };
            let Ok(byte) = u8::try_from(c as u32) else { bail!(self.span(from), "a byte literal holds one byte") };
            return Ok(Some(Tok::Byte(byte)));
        }
        if bytes && body.starts_with('"') {
            self.at += 2;
            let text = self.string(from)?;
            let all: Option<Vec<u8>> = text.chars().map(|c| u8::try_from(c as u32).ok()).collect();
            let Some(all) = all else { bail!(self.span(from), "a byte string holds only bytes") };
            return Ok(Some(Tok::ByteStr(all.into())));
        }
        let Some(raw) = body.strip_prefix('r') else { return Ok(None) };
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        if raw[hashes..].starts_with('"') {
            self.at += bytes as usize + 1 + hashes + 1;
            let close = format!("\"{}", "#".repeat(hashes));
            let Some(end) = self.rest().find(&close) else { bail!(self.span(from), "this string is never closed") };
            let text = &self.rest()[..end];
            self.at += end + close.len();
            return Ok(Some(if bytes { Tok::ByteStr(text.as_bytes().into()) } else { Tok::Str(text.into()) }));
        }
        if !bytes && hashes == 1 && raw[1..].starts_with(is_start) {
            self.at += 2;
            return Ok(Some(Tok::Ident(self.take_while(is_continue).into())));
        }
        Ok(None)
    }

    fn number(&mut self) -> Result<Tok> {
        let from = self.at;
        let radix = match self.rest().get(..2) {
            Some("0x") => 16,
            Some("0b") => 2,
            Some("0o") => 8,
            _ => 10,
        };
        if radix != 10 {
            self.at += 2;
        }
        let digits = self.take_while(|c| c == '_' || c.is_digit(radix)).replace('_', "");
        let mut float = false;
        let mut text = digits.clone();
        if radix == 10 {
            let after = self.rest().strip_prefix('.').map(|r| r.chars().next());
            if let Some(next) = after
                && !next.is_some_and(|c| c == '.' || is_start(c))
            {
                float = true;
                self.at += 1;
                text.push('.');
                text.push_str(&self.take_while(|c| c == '_' || c.is_ascii_digit()).replace('_', ""));
            }
            if self.rest().starts_with(['e', 'E']) {
                let exponent = self.rest()[1..].trim_start_matches(['+', '-']);
                if exponent.starts_with(|c: char| c.is_ascii_digit()) {
                    float = true;
                    let len = self.rest().len() - exponent.len();
                    text.push_str(&self.rest()[..len]);
                    self.at += len;
                    text.push_str(&self.take_while(|c| c == '_' || c.is_ascii_digit()).replace('_', ""));
                }
            }
        }
        let suffix = self.take_while(is_continue).trim_start_matches('_');
        let suffix = (!suffix.is_empty()).then(|| Rc::<str>::from(suffix));
        if let Some(s) = &suffix {
            const KNOWN: &[&str] = &[
                "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32", "f64",
            ];
            if !KNOWN.contains(&&**s) {
                bail!(self.span(from), "`{s}` isn't a number's suffix");
            }
        }
        if float || matches!(suffix.as_deref(), Some("f32" | "f64")) {
            return Ok(Tok::Float(text.into(), suffix));
        }
        match u128::from_str_radix(&digits, radix) {
            Ok(value) => Ok(Tok::Int(value, suffix)),
            Err(_) => Err(Diag::new(self.span(from), "this isn't a valid number")),
        }
    }

    /// A character or a lifetime.
    fn quote(&mut self) -> Result<Tok> {
        let from = self.at;
        self.at += 1;
        let mut chars = self.rest().chars();
        let (first, second) = (chars.next(), chars.next());
        if first.is_some_and(is_start) && second != Some('\'') {
            return Ok(Tok::Lifetime(self.take_while(is_continue).into()));
        }
        let c = match first {
            Some('\\') => self.escape(from)?,
            Some(c) => {
                self.at += c.len_utf8();
                Some(c)
            }
            None => None,
        };
        match (c, self.peek()) {
            (Some(c), Some('\'')) => {
                self.at += 1;
                Ok(Tok::Char(c))
            }
            _ => Err(Diag::new(self.span(from), "expected one character between quotes")
                .help("text of any other length goes in double quotes")),
        }
    }

    fn string(&mut self, from: usize) -> Result<String> {
        let mut out = String::new();
        loop {
            match self.peek() {
                None => {
                    self.at = from + 1;
                    bail!(self.span(from), "this string is never closed");
                }
                Some('"') => {
                    self.at += 1;
                    return Ok(out);
                }
                Some('\\') => {
                    let at = self.at;
                    out.extend(self.escape(at)?);
                }
                Some('\r') if self.rest().starts_with("\r\n") => self.at += 1,
                Some(c) => {
                    self.at += c.len_utf8();
                    out.push(c);
                }
            }
        }
    }

    /// An escape. It is `None` for a line's end, which writes nothing.
    fn escape(&mut self, from: usize) -> Result<Option<char>> {
        self.at += 1;
        let c = self.peek().unwrap_or(' ');
        self.at += c.len_utf8();
        Ok(Some(match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            '0' => '\0',
            '\\' | '\'' | '"' => c,
            '\n' | '\r' => {
                self.take_while(char::is_whitespace);
                return Ok(None);
            }
            'x' => {
                let hex = self.rest().get(..2).unwrap_or("");
                self.at += hex.len();
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => b as char,
                    Err(_) => bail!(self.span(from), "expected two hex digits after `\\x`"),
                }
            }
            'u' if self.rest().starts_with('{') => {
                self.at += 1;
                let hex = self.take_while(|c| c == '_' || c.is_ascii_hexdigit()).replace('_', "");
                let value = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32);
                if !self.rest().starts_with('}') || value.is_none() {
                    bail!(self.span(from), "this isn't a Unicode character");
                }
                self.at += 1;
                return Ok(value);
            }
            _ => bail!(self.span(from), "unknown escape `\\{c}`"),
        }))
    }
}
