//! Source files, positions and error messages.

use std::fmt::Write;

/// A range of bytes in the [`SourceMap`], whose files lie end to end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    pub lo: u32,
    pub hi: u32,
}

impl Span {
    /// Nowhere in a file.
    pub const NONE: Span = Span { lo: u32::MAX, hi: u32::MAX };

    pub fn to(self, end: Span) -> Span {
        Span { lo: self.lo, hi: end.hi.max(self.lo) }
    }
}

/// An error in the user's code, with what to do about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diag {
    pub message: String,
    pub span: Span,
    pub help: Option<String>,
}

pub type Result<T> = std::result::Result<T, Diag>;

impl Diag {
    pub fn new(span: Span, message: impl Into<String>) -> Diag {
        Diag { message: message.into(), span, help: None }
    }

    pub fn help(mut self, help: impl Into<String>) -> Diag {
        self.help = Some(help.into());
        self
    }
}

/// Returns early with an error at a span.
macro_rules! bail {
    ($span:expr, $($arg:tt)*) => { return Err($crate::span::Diag::new($span, format!($($arg)*))) };
}
pub(crate) use bail;

pub struct SourceFile {
    pub name: String,
    pub text: String,
    start: u32,
}

#[derive(Default)]
pub struct SourceMap {
    files: Vec<SourceFile>,
}

impl SourceMap {
    /// Adds a file, and gives the offset at which its spans start.
    pub fn add(&mut self, name: impl Into<String>, text: impl Into<String>) -> u32 {
        let start = self.files.last().map_or(0, |f| f.start + f.text.len() as u32 + 1);
        self.files.push(SourceFile { name: name.into(), text: text.into(), start });
        start
    }

    /// Whether any file has the word in it.
    pub fn mentions(&self, word: &str) -> bool {
        self.files.iter().any(|f| f.text.contains(word))
    }

    fn file(&self, pos: u32) -> Option<&SourceFile> {
        if pos == Span::NONE.lo {
            return None;
        }
        self.files.iter().rev().find(|f| f.start <= pos)
    }

    /// The file's name, and the line and the column in characters, from 1.
    pub fn locate(&self, pos: u32) -> (String, usize, usize) {
        let Some(file) = self.file(pos) else { return (String::new(), 0, 0) };
        let at = floor_boundary(&file.text, (pos - file.start) as usize);
        let before = &file.text[..at];
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        (file.name.clone(), before.matches('\n').count() + 1, before[line_start..].chars().count() + 1)
    }

    /// The code at a span.
    pub fn text(&self, span: Span) -> &str {
        let Some(file) = self.file(span.lo) else { return "" };
        file.text.get((span.lo - file.start) as usize..(span.hi - file.start) as usize).unwrap_or("")
    }

    /// The message as `rustc` lays it out.
    pub fn render(&self, diag: &Diag) -> String {
        let mut out = format!("error: {}\n", diag.message);
        if let Some(file) = self.file(diag.span.lo) {
            let (name, line, column) = self.locate(diag.span.lo);
            let text = file.text.lines().nth(line - 1).unwrap_or("");
            let gutter = line.to_string().len();
            let shown = text.replace('\t', "    ");
            let lead: usize = text.chars().take(column - 1).map(|c| if c == '\t' { 4 } else { 1 }).sum();
            let lo = (diag.span.lo - file.start) as usize;
            let hi = floor_boundary(&file.text, (diag.span.hi - file.start) as usize);
            let marked = file.text.get(lo..hi).unwrap_or("").lines().next().unwrap_or("").chars().count();
            let _ = writeln!(out, "{:gutter$}--> {name}:{line}:{column}", "");
            let _ = writeln!(out, "{:gutter$} |", "");
            let _ = writeln!(out, "{line} | {shown}");
            let _ = writeln!(out, "{:gutter$} | {:lead$}{}", "", "", "^".repeat(marked.max(1)));
            if let Some(help) = &diag.help {
                let _ = writeln!(out, "{:gutter$} = help: {help}", "");
            }
        } else if let Some(help) = &diag.help {
            let _ = writeln!(out, "  = help: {help}");
        }
        out
    }
}

fn floor_boundary(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}
