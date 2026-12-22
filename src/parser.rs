//! Tokens to a syntax tree, by recursive descent.

use crate::ast::*;
use crate::lexer::{Tok, Token, lex};
use crate::span::{Diag, Result, Span, bail};
use std::rc::Rc;

pub struct Parsed {
    pub items: Vec<Item>,
    pub contracts: usize,
}

/// Parses a file whose spans start at `start`. A `.rt` file may have contracts.
pub fn parse(src: &str, start: u32, contracts: bool) -> Result<Parsed> {
    let lexed = lex(src, start, contracts)?;
    let mut p = Parser { tokens: lexed.tokens, at: 0, no_struct: false, scopes: Vec::new() };
    p.inner_attrs()?;
    let mut items = Vec::new();
    while p.tok() != &Tok::Eof {
        items.extend(p.item()?);
    }
    Ok(Parsed { items, contracts: lexed.contracts })
}

/// Parses the members of an impl that the compiler wrote, all placed at `span`.
pub fn parse_members(src: &str, span: Span) -> Result<Vec<AssocItem>> {
    let mut tokens = lex(src, 0, false)?.tokens;
    for token in &mut tokens {
        token.span = span;
    }
    Parser { tokens, at: 0, no_struct: false, scopes: Vec::new() }.assoc_items()
}

const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let",
    "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "static", "struct", "trait", "true", "type",
    "unsafe", "use", "where", "while", "async", "await", "dyn",
];

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    /// In a condition, where `x {` isn't a struct.
    no_struct: bool,
    /// The blocks with items of their own, in the item being parsed.
    scopes: Vec<ItemScope>,
}

impl Parser {
    // Tokens

    fn tok(&self) -> &Tok {
        &self.tokens[self.at].tok
    }

    fn nth(&self, n: usize) -> &Tok {
        &self.tokens[(self.at + n).min(self.tokens.len() - 1)].tok
    }

    fn span(&self) -> Span {
        self.tokens[self.at].span
    }

    fn prev(&self) -> Span {
        self.tokens[self.at.saturating_sub(1)].span
    }

    fn bump(&mut self) -> Token {
        let token = self.tokens[self.at].clone();
        if self.at + 1 < self.tokens.len() {
            self.at += 1;
        }
        token
    }

    fn is(&self, p: &str) -> bool {
        matches!(self.tok(), Tok::Punct(q) if *q == p)
    }

    fn nth_is(&self, n: usize, p: &str) -> bool {
        matches!(self.nth(n), Tok::Punct(q) if *q == p)
    }

    fn is_kw(&self, word: &str) -> bool {
        self.nth_kw(0, word)
    }

    fn nth_kw(&self, n: usize, word: &str) -> bool {
        matches!(self.nth(n), Tok::Ident(w) if **w == *word)
    }

    fn eat(&mut self, p: &str) -> bool {
        let yes = self.is(p);
        if yes {
            self.bump();
        }
        yes
    }

    fn eat_kw(&mut self, word: &str) -> bool {
        let yes = self.is_kw(word);
        if yes {
            self.bump();
        }
        yes
    }

    /// Takes `p` even from the front of a longer token, as `>` from `>>`.
    fn eat_split(&mut self, p: &'static str) -> bool {
        let Tok::Punct(whole) = *self.tok() else { return false };
        if whole == p {
            self.bump();
            return true;
        }
        let Some(rest) = whole.strip_prefix(p) else { return false };
        if !matches!(whole, ">>" | ">=" | ">>=" | "&&" | "||" | "<<") {
            return false;
        }
        let token = &mut self.tokens[self.at];
        token.tok = Tok::Punct(rest);
        token.span.lo += p.len() as u32;
        true
    }

    /// At a `<`, which may be the first half of a `<<`.
    fn is_open(&self) -> bool {
        self.is("<") || self.is("<<")
    }

    fn found(&self) -> String {
        match self.tok() {
            Tok::Ident(w) => format!("`{w}`"),
            Tok::Punct(p) => format!("`{p}`"),
            Tok::Eof => "the end of the file".into(),
            Tok::Str(_) => "a string".into(),
            Tok::Int(..) | Tok::Float(..) => "a number".into(),
            Tok::Lifetime(l) => format!("`'{l}`"),
            _ => "a literal".into(),
        }
    }

    fn expected<T>(&self, what: &str) -> Result<T> {
        Err(Diag::new(self.span(), format!("expected {what}, found {}", self.found())))
    }

    fn expect(&mut self, p: &'static str) -> Result<Span> {
        let span = self.span();
        if !self.eat_split(p) {
            if p == ";" {
                let at = Span { lo: self.prev().hi, hi: self.prev().hi + 1 };
                bail!(at, "expected `;`, found {}", self.found());
            }
            return self.expected(&format!("`{p}`"));
        }
        Ok(span)
    }

    fn expect_kw(&mut self, word: &str) -> Result<()> {
        if self.eat_kw(word) { Ok(()) } else { self.expected(&format!("`{word}`")) }
    }

    fn ident(&mut self) -> Result<Name> {
        match self.tok() {
            Tok::Ident(w) if !KEYWORDS.contains(&&**w) => {
                let w = w.clone();
                self.bump();
                Ok(w)
            }
            _ => self.expected("a name"),
        }
    }

    /// Items between `open`, which is already taken, and `close`.
    fn list<T>(&mut self, close: &'static str, mut one: impl FnMut(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        let mut out = Vec::new();
        while !self.is(close) {
            out.push(one(self)?);
            if !self.eat(",") {
                break;
            }
        }
        if !self.eat_split(close) {
            return self.expected(&format!("`,` or `{close}`"));
        }
        Ok(out)
    }

    // Attributes

    fn inner_attrs(&mut self) -> Result<()> {
        while self.is("#") && self.nth_is(1, "!") {
            self.bump();
            self.bump();
            self.attr_body()?;
        }
        Ok(())
    }

    fn attr_body(&mut self) -> Result<Attr> {
        let lo = self.expect("[")?;
        let name = match self.bump().tok {
            Tok::Ident(w) => w,
            _ => return self.expected("an attribute's name"),
        };
        let mut depth = 1;
        let mut args = Vec::new();
        while depth > 0 {
            match self.bump().tok {
                Tok::Punct("[" | "(" | "{") => depth += 1,
                Tok::Punct("]" | ")" | "}") => depth -= 1,
                Tok::Ident(w) => args.push(w),
                Tok::Eof => bail!(lo, "this attribute is never closed"),
                _ => {}
            }
        }
        Ok(Attr { name, args, span: lo.to(self.prev()) })
    }

    fn attrs(&mut self) -> Result<Vec<Attr>> {
        const IGNORED: &[&str] = &[
            "allow",
            "warn",
            "deny",
            "expect",
            "forbid",
            "inline",
            "must_use",
            "doc",
            "repr",
            "cold",
            "rustfmt",
            "clippy",
            "non_exhaustive",
            "track_caller",
            "deprecated",
            "total",
            "never_panics",
            "partial",
            "unconfined",
            "automatically_derived",
        ];
        let mut out = Vec::new();
        while self.is("#") {
            self.bump();
            let attr = self.attr_body()?;
            match &*attr.name {
                "derive" | "default" | "test" => out.push(attr),
                "cfg" if attr.args.len() == 1 && &*attr.args[0] == "test" => out.push(attr),
                name if IGNORED.contains(&name) => {}
                name => {
                    return Err(Diag::new(attr.span, format!("RattleLuau doesn't support the attribute `{name}`"))
                        .help("remove it, or leave this code out of the script"));
                }
            }
        }
        Ok(out)
    }

    // Items

    fn item(&mut self) -> Result<Option<Item>> {
        let attrs = self.attrs()?;
        let lo = self.span();
        // `pub(crate)` counts as private: it only matters for what a ModuleScript returns.
        let is_open = self.is_kw("pub") && !self.nth_is(1, "(");
        self.visibility()?;
        let skipped = attrs.iter().any(|a| matches!(&*a.name, "test" | "cfg"));
        let saved = std::mem::take(&mut self.scopes);
        let (name, kind) = self.item_kind()?;
        let scopes = std::mem::replace(&mut self.scopes, saved);
        let item = Item { attrs, is_pub: is_open, name, kind, span: lo.to(self.prev()), scopes };
        Ok((!skipped).then_some(item))
    }

    fn visibility(&mut self) -> Result<bool> {
        if !self.eat_kw("pub") {
            return Ok(false);
        }
        let limited = ["crate", "super", "self", "in"].iter().any(|w| self.nth_kw(1, w));
        if self.is("(") && limited {
            while !self.eat(")") {
                self.bump();
            }
        }
        Ok(true)
    }

    fn starts_item(&self) -> bool {
        let Tok::Ident(w) = self.tok() else { return false };
        match &**w {
            "fn" | "struct" | "enum" | "trait" | "impl" | "use" | "mod" | "static" | "type" | "pub" | "extern" => true,
            "macro_rules" | "thread_local" => self.nth_is(1, "!"),
            "const" => !self.nth_is(1, "{"),
            "unsafe" | "async" => self.nth_kw(1, "fn") || self.nth_kw(1, "impl") || self.nth_kw(1, "trait"),
            _ => false,
        }
    }

    fn item_kind(&mut self) -> Result<(Name, ItemKind)> {
        let span = self.span();
        let Tok::Ident(word) = self.tok().clone() else { return self.expected("an item, such as `fn` or `struct`") };
        match &*word {
            "fn" => {
                let decl = self.function()?;
                Ok((decl.name.clone(), ItemKind::Fn(Rc::new(decl))))
            }
            "const" if self.nth_kw(1, "fn") => {
                self.bump();
                self.item_kind()
            }
            "const" | "static" => {
                self.bump();
                if self.eat_kw("mut") {
                    return Err(Diag::new(span, "`static mut` isn't supported").help("keep the value in `main`"));
                }
                let name = self.ident()?;
                self.expect(":")?;
                let ty = self.ty()?;
                self.expect("=")?;
                let value = Rc::new(self.expr()?);
                self.expect(";")?;
                Ok((name, if &*word == "const" { ItemKind::Const(ty, value) } else { ItemKind::Static(ty, value) }))
            }
            "struct" => {
                self.bump();
                let name = self.ident()?;
                let mut generics = self.generics()?;
                self.where_clause(&mut generics)?;
                let fields = self.fields()?;
                self.where_clause(&mut generics)?;
                if !matches!(fields, Fields::Named(_)) {
                    self.expect(";")?;
                }
                Ok((name, ItemKind::Struct(generics, fields)))
            }
            "enum" => {
                self.bump();
                let name = self.ident()?;
                let mut generics = self.generics()?;
                self.where_clause(&mut generics)?;
                self.expect("{")?;
                let variants = self.list("}", |p| {
                    let attrs = p.attrs()?;
                    let name = p.ident()?;
                    let fields = p.fields()?;
                    let discriminant = if p.eat("=") { Some(Rc::new(p.expr()?)) } else { None };
                    let is_default = attrs.iter().any(|a| &*a.name == "default");
                    Ok(VariantDecl { name, fields, discriminant, is_default })
                })?;
                Ok((name, ItemKind::Enum(generics, variants)))
            }
            "trait" => {
                self.bump();
                let name = self.ident()?;
                let mut generics = self.generics()?;
                let supers = if self.eat(":") { self.bounds()? } else { Vec::new() };
                self.where_clause(&mut generics)?;
                let items = self.assoc_items()?;
                Ok((name, ItemKind::Trait(TraitDecl { generics, supers, items })))
            }
            "impl" => {
                self.bump();
                let mut generics = self.generics()?;
                if self.is("!") {
                    bail!(span, "negative impls aren't supported");
                }
                let first = self.ty()?;
                let (of, ty) = if self.eat_kw("for") {
                    let TyKind::Path(path) = first.kind else { bail!(first.span, "expected a trait before `for`") };
                    (Some(path), self.ty()?)
                } else {
                    (None, first)
                };
                self.where_clause(&mut generics)?;
                let items = self.assoc_items()?;
                Ok(("impl".into(), ItemKind::Impl(ImplDecl { generics, of, ty, items })))
            }
            "type" => {
                self.bump();
                let name = self.ident()?;
                let generics = self.generics()?;
                self.expect("=")?;
                let ty = self.ty()?;
                self.expect(";")?;
                Ok((name, ItemKind::Alias(generics, ty)))
            }
            "mod" => {
                self.bump();
                let name = self.ident()?;
                if self.eat(";") {
                    return Ok((name, ItemKind::Mod(None)));
                }
                self.expect("{")?;
                self.inner_attrs()?;
                let mut items = Vec::new();
                while !self.eat("}") {
                    if self.tok() == &Tok::Eof {
                        return self.expected("`}`");
                    }
                    items.extend(self.item()?);
                }
                Ok((name, ItemKind::Mod(Some(items))))
            }
            "use" => {
                self.bump();
                let mut out = Vec::new();
                self.eat("::");
                self.use_tree(&mut Vec::new(), &mut out)?;
                self.expect(";")?;
                Ok(("use".into(), ItemKind::Use(out)))
            }
            "class" if self.nth_is(1, "!") => {
                self.bump();
                self.bump();
                self.expect("(")?;
                let name = self.ident()?;
                let parent = if self.eat(":") { Some(self.path(false)?) } else { None };
                self.expect(")")?;
                self.expect(";")?;
                Ok((name, ItemKind::Class(parent)))
            }
            "enumeration" if self.nth_is(1, "!") => {
                self.bump();
                self.bump();
                self.expect("(")?;
                let name = self.ident()?;
                self.expect("{")?;
                let mut all = Vec::new();
                while !self.eat("}") {
                    let name = self.ident()?;
                    all.push(VariantDecl { name, fields: Fields::Unit, discriminant: None, is_default: false });
                    self.eat(",");
                }
                self.expect(")")?;
                self.expect(";")?;
                Ok((name, ItemKind::Enum(Generics::default(), all)))
            }
            "macro_rules" => Err(Diag::new(span, "RattleLuau doesn't support `macro_rules!` yet")
                .help("write a function, or repeat the code")),
            "thread_local" => Err(Diag::new(span, "RattleLuau doesn't support `thread_local!`")
                .help("make the value in `main`, in an `Rc<RefCell<_>>` if several functions change it")),
            "unsafe" => Err(Diag::new(span, "RattleLuau doesn't support `unsafe` code")
                .help("Luau has no raw memory; use safe Rust")),
            "async" => Err(Diag::new(span, "RattleLuau doesn't support `async`")
                .help("Roblox calls that wait simply return when they are done; use `task::spawn` to run code beside")),
            "extern" => bail!(span, "RattleLuau doesn't support `extern`"),
            _ => self.expected("an item, such as `fn` or `struct`"),
        }
    }

    fn use_tree(&mut self, prefix: &mut Vec<Name>, out: &mut Vec<UseDecl>) -> Result<()> {
        let depth = prefix.len();
        let span = self.span();
        loop {
            if self.eat("*") {
                out.push(UseDecl { path: prefix.clone(), alias: None, span: span.to(self.prev()) });
                break;
            }
            if self.eat("{") {
                self.list("}", |p| p.use_tree(prefix, out))?;
                break;
            }
            let name = self.ident()?;
            if self.eat("::") {
                prefix.push(name);
                continue;
            }
            // `a::b::{self}` names `b` itself.
            let last =
                if &*name == "self" && !prefix.is_empty() { prefix[prefix.len() - 1].clone() } else { name.clone() };
            let mut path = prefix.clone();
            if last == name {
                path.push(name);
            }
            let alias = if self.eat_kw("as") { self.ident()? } else { last };
            out.push(UseDecl { path, alias: Some(alias), span: span.to(self.prev()) });
            break;
        }
        prefix.truncate(depth);
        Ok(())
    }

    fn fields(&mut self) -> Result<Fields> {
        if self.eat("{") {
            let all = self.list("}", |p| {
                p.attrs()?;
                p.visibility()?;
                let name = p.ident()?;
                p.expect(":")?;
                Ok((name, p.ty()?))
            })?;
            Ok(Fields::Named(all))
        } else if self.eat("(") {
            let all = self.list(")", |p| {
                p.attrs()?;
                p.visibility()?;
                p.ty()
            })?;
            Ok(Fields::Tuple(all))
        } else {
            Ok(Fields::Unit)
        }
    }

    fn assoc_items(&mut self) -> Result<Vec<AssocItem>> {
        self.expect("{")?;
        let mut out = Vec::new();
        while !self.eat("}") {
            let attrs = self.attrs()?;
            self.visibility()?;
            let span = self.span();
            let item = if self.eat_kw("type") {
                let name = self.ident()?;
                let bounds = if self.eat(":") { self.bounds()? } else { Vec::new() };
                let ty = if self.eat("=") { Some(self.ty()?) } else { None };
                self.expect(";")?;
                AssocItem::Type(name, bounds, ty, span)
            } else if self.is_kw("const") && !self.nth_kw(1, "fn") {
                self.bump();
                let name = self.ident()?;
                self.expect(":")?;
                let ty = self.ty()?;
                let value = if self.eat("=") { Some(Rc::new(self.expr()?)) } else { None };
                self.expect(";")?;
                AssocItem::Const(name, ty, value, span)
            } else {
                self.eat_kw("const");
                if self.is_kw("unsafe") || self.is_kw("async") {
                    self.item_kind()?;
                }
                if !self.is_kw("fn") {
                    return self.expected("`fn`, `type` or `const`");
                }
                AssocItem::Fn(Rc::new(self.function()?))
            };
            if !attrs.iter().any(|a| matches!(&*a.name, "cfg" | "test")) {
                out.push(item);
            }
        }
        Ok(out)
    }

    fn function(&mut self) -> Result<FnDecl> {
        self.expect_kw("fn")?;
        let span = self.span();
        let name = self.ident()?;
        let mut generics = self.generics()?;
        self.expect("(")?;
        let mut has_self = false;
        let params = self.list(")", |p| {
            p.attrs()?;
            if let Some(param) = p.self_param()? {
                has_self = true;
                return Ok(param);
            }
            let pat = p.pat()?;
            p.expect(":")?;
            Ok((pat, p.ty()?))
        })?;
        let ret = self.ret_ty()?;
        self.where_clause(&mut generics)?;
        let body = if self.eat(";") {
            None
        } else {
            let block = self.block()?;
            Some(block_expr(block))
        };
        Ok(FnDecl { name, generics, params, has_self, ret, body, span })
    }

    fn ret_ty(&mut self) -> Result<TyAst> {
        if self.eat("->") { self.ty() } else { Ok(TyAst { kind: TyKind::Tuple(Vec::new()), span: self.prev() }) }
    }

    /// `self`, `mut self`, `&self`, `&'a mut self` or `self: T`.
    fn self_param(&mut self) -> Result<Option<(Pat, TyAst)>> {
        let mut n = 0;
        let by_ref = self.is("&");
        if by_ref {
            n += 1;
            if matches!(self.nth(n), Tok::Lifetime(_)) {
                n += 1;
            }
        }
        let mutable = self.nth_kw(n, "mut");
        if mutable {
            n += 1;
        }
        if !self.nth_kw(n, "self") || self.nth_is(n + 1, "::") {
            return Ok(None);
        }
        for _ in 0..n {
            self.bump();
        }
        let span = self.bump().span;
        let this = TyAst { kind: TyKind::Path(simple_path("Self".into(), span)), span };
        let ty = if by_ref {
            TyAst { kind: TyKind::Ref(mutable, Rc::new(this)), span }
        } else if self.eat(":") {
            self.ty()?
        } else {
            this
        };
        let kind = PatKind::Bind { name: "self".into(), by_ref: None, mutable: mutable && !by_ref, sub: None };
        Ok(Some((Pat { kind, span }, ty)))
    }

    fn generics(&mut self) -> Result<Generics> {
        let mut generics = Generics::default();
        if !self.eat("<") {
            return Ok(generics);
        }
        let params = self.list(">", |p| {
            if matches!(p.tok(), Tok::Lifetime(_)) {
                p.bump();
                if p.eat(":") {
                    while matches!(p.tok(), Tok::Lifetime(_)) || p.is("+") {
                        p.bump();
                    }
                }
                return Ok(None);
            }
            let is_const = p.eat_kw("const");
            let name = p.ident()?;
            let mut bounds = Vec::new();
            if p.eat(":") {
                if is_const {
                    p.ty()?;
                } else {
                    bounds = p.bounds()?;
                }
            }
            let default = if p.eat("=") { Some(p.ty_arg()?) } else { None };
            Ok(Some(GenericParam { name, is_const, bounds, default }))
        })?;
        generics.params = params.into_iter().flatten().collect();
        Ok(generics)
    }

    fn where_clause(&mut self, generics: &mut Generics) -> Result<()> {
        if !self.eat_kw("where") {
            return Ok(());
        }
        while !self.is("{") && !self.is(";") && !self.is("=") {
            if matches!(self.tok(), Tok::Lifetime(_)) {
                while !self.is(",") && !self.is("{") && !self.is(";") {
                    self.bump();
                }
            } else {
                self.for_lifetimes()?;
                let ty = self.ty()?;
                self.expect(":")?;
                let bounds = self.bounds()?;
                generics.wheres.push((ty, bounds));
            }
            if !self.eat(",") {
                break;
            }
        }
        Ok(())
    }

    fn for_lifetimes(&mut self) -> Result<()> {
        if self.is_kw("for") && self.nth_is(1, "<") {
            self.bump();
            self.generics()?;
        }
        Ok(())
    }

    fn bounds(&mut self) -> Result<Vec<Path>> {
        let mut out = Vec::new();
        loop {
            if matches!(self.tok(), Tok::Lifetime(_)) {
                self.bump();
            } else if self.eat("?") {
                self.path(false)?;
            } else if self.eat("(") {
                out.extend(self.bounds()?);
                self.expect(")")?;
            } else if matches!(self.tok(), Tok::Ident(_)) || self.is("::") {
                self.for_lifetimes()?;
                out.push(self.path(false)?);
            } else {
                break;
            }
            if !self.eat("+") {
                break;
            }
        }
        Ok(out)
    }

    // Types

    fn ty(&mut self) -> Result<TyAst> {
        let lo = self.span();
        let kind = self.ty_kind()?;
        Ok(TyAst { kind, span: lo.to(self.prev()) })
    }

    fn ty_kind(&mut self) -> Result<TyKind> {
        if self.eat_split("&") {
            if matches!(self.tok(), Tok::Lifetime(_)) {
                self.bump();
            }
            let mutable = self.eat_kw("mut");
            return Ok(TyKind::Ref(mutable, Rc::new(self.ty()?)));
        }
        if self.eat("(") {
            let mut comma = false;
            let mut all = Vec::new();
            while !self.is(")") {
                all.push(self.ty()?);
                comma = self.eat(",");
                if !comma {
                    break;
                }
            }
            self.expect(")")?;
            return Ok(if all.len() == 1 && !comma { all.remove(0).kind } else { TyKind::Tuple(all) });
        }
        if self.eat("[") {
            let of = Rc::new(self.ty()?);
            let kind = if self.eat(";") { TyKind::Array(of, Rc::new(self.expr()?)) } else { TyKind::Slice(of) };
            self.expect("]")?;
            return Ok(kind);
        }
        if self.eat("!") {
            return Ok(TyKind::Never);
        }
        if self.is("*") {
            return Err(Diag::new(self.span(), "RattleLuau doesn't support raw pointers").help("use `&` or `&mut`"));
        }
        if self.eat_kw("_") {
            return Ok(TyKind::Infer);
        }
        self.for_lifetimes()?;
        if self.eat_kw("impl") {
            return Ok(TyKind::Impl(self.bounds()?));
        }
        if self.eat_kw("dyn") {
            return Ok(TyKind::Dyn(self.bounds()?));
        }
        if self.eat_kw("fn") {
            self.expect("(")?;
            let params = self.list(")", |p| {
                if matches!(p.tok(), Tok::Ident(_)) && p.nth_is(1, ":") {
                    p.bump();
                    p.bump();
                }
                p.ty()
            })?;
            return Ok(TyKind::Fn(params, Rc::new(self.ret_ty()?)));
        }
        if matches!(self.tok(), Tok::Ident(_)) || self.is_open() || self.is("::") {
            return Ok(TyKind::Path(self.path(false)?));
        }
        self.expected("a type")
    }

    fn ty_arg(&mut self) -> Result<TyAst> {
        let lo = self.span();
        if matches!(self.tok(), Tok::Int(..)) || self.is("{") {
            let value = if self.is("{") { block_expr(self.block()?) } else { self.primary()? };
            return Ok(TyAst { span: value.span, kind: TyKind::Const(Rc::new(value)) });
        }
        let ty = self.ty()?;
        Ok(TyAst { span: lo.to(self.prev()), ..ty })
    }

    /// A path. In an expression, generic arguments need `::` first.
    fn path(&mut self, in_expr: bool) -> Result<Path> {
        let lo = self.span();
        let mut qself = None;
        if self.eat_split("<") {
            let ty = self.ty()?;
            let of = if self.eat_kw("as") { Some(self.path(false)?) } else { None };
            self.expect(">")?;
            self.expect("::")?;
            qself = Some(Rc::new((ty, of)));
        } else {
            self.eat("::");
        }
        let mut segs = Vec::new();
        loop {
            let span = self.span();
            let mut seg = Seg { name: self.ident()?, args: Vec::new(), assoc: Vec::new(), sig: None, span };
            if (!in_expr && self.is_open()) || (self.is("::") && (self.nth_is(1, "<") || self.nth_is(1, "<<"))) {
                self.eat("::");
                self.eat_split("<");
                self.generic_args(&mut seg)?;
            } else if !in_expr && self.is("(") && matches!(&*seg.name, "Fn" | "FnMut" | "FnOnce") {
                self.bump();
                let params = self.list(")", |p| p.ty())?;
                seg.sig = Some(Rc::new((params, self.ret_ty()?)));
            }
            seg.span = span.to(self.prev());
            segs.push(seg);
            if !(self.is("::") && matches!(self.nth(1), Tok::Ident(_))) {
                break;
            }
            self.bump();
        }
        Ok(Path { qself, segs, span: lo.to(self.prev()) })
    }

    fn generic_args(&mut self, seg: &mut Seg) -> Result<()> {
        while !self.is(">") && !self.is(">>") && !self.is(">=") && !self.is(">>=") {
            if matches!(self.tok(), Tok::Lifetime(_)) {
                self.bump();
            } else if matches!(self.tok(), Tok::Ident(_)) && self.nth_is(1, "=") {
                let name = self.ident()?;
                self.bump();
                seg.assoc.push((name, self.ty()?));
            } else {
                seg.args.push(self.ty_arg()?);
            }
            if !self.eat(",") {
                break;
            }
        }
        self.expect(">")?;
        Ok(())
    }

    // Patterns

    fn pat(&mut self) -> Result<Pat> {
        let lo = self.span();
        self.eat("|");
        let first = self.pat_one()?;
        if !self.is("|") {
            return Ok(first);
        }
        let mut all = vec![first];
        while self.eat("|") {
            all.push(self.pat_one()?);
        }
        Ok(Pat { kind: PatKind::Or(all), span: lo.to(self.prev()) })
    }

    fn pat_one(&mut self) -> Result<Pat> {
        let lo = self.span();
        let kind = self.pat_kind()?;
        Ok(Pat { kind, span: lo.to(self.prev()) })
    }

    fn pat_kind(&mut self) -> Result<PatKind> {
        if self.eat_kw("_") {
            return Ok(PatKind::Wild);
        }
        if self.is("..") {
            self.bump();
            return Ok(PatKind::Rest);
        }
        if self.eat("..=") {
            let hi = self.pat_bound()?;
            return Ok(PatKind::Range(None, Some(Box::new(hi)), true));
        }
        if self.eat_split("&") {
            self.eat_kw("mut");
            return Ok(PatKind::Ref(Box::new(self.pat_one()?)));
        }
        if self.eat("(") {
            let mut comma = false;
            let mut all = Vec::new();
            while !self.is(")") {
                all.push(self.pat()?);
                comma = self.eat(",");
                if !comma {
                    break;
                }
            }
            self.expect(")")?;
            let single = all.len() == 1 && !comma && !matches!(all[0].kind, PatKind::Rest);
            return Ok(if single { all.remove(0).kind } else { PatKind::Tuple(all) });
        }
        if self.eat("[") {
            return Ok(PatKind::Slice(self.list("]", |p| p.pat())?));
        }
        let literal = matches!(self.tok(), Tok::Int(..) | Tok::Float(..) | Tok::Str(_) | Tok::Char(_) | Tok::Byte(_));
        if literal || self.is("-") || self.is_kw("true") || self.is_kw("false") {
            let value = self.pat_bound()?;
            return self.pat_range(value);
        }
        if self.is_kw("ref") || self.is_kw("mut") {
            let by_ref = self.eat_kw("ref");
            let mutable = self.eat_kw("mut");
            let name = self.ident()?;
            let sub = if self.eat("@") { Some(Box::new(self.pat_one()?)) } else { None };
            return Ok(PatKind::Bind { name, by_ref: by_ref.then_some(mutable), mutable: mutable && !by_ref, sub });
        }
        if !matches!(self.tok(), Tok::Ident(_)) && !self.is_open() && !self.is("::") {
            return self.expected("a pattern");
        }
        let path = self.path(true)?;
        if self.eat("(") {
            return Ok(PatKind::TupleStruct(path, self.list(")", |p| p.pat())?));
        }
        if self.eat("{") {
            let mut rest = false;
            let mut fields = Vec::new();
            while !self.is("}") {
                if self.eat("..") {
                    rest = true;
                    break;
                }
                let span = self.span();
                if matches!(self.tok(), Tok::Int(..)) || self.nth_is(1, ":") {
                    let name = self.field_name()?.0;
                    self.expect(":")?;
                    fields.push((name, self.pat()?));
                } else {
                    let by_ref = self.eat_kw("ref");
                    let mutable = self.eat_kw("mut");
                    let name = self.ident()?;
                    let kind = PatKind::Bind {
                        name: name.clone(),
                        by_ref: by_ref.then_some(mutable),
                        mutable: mutable && !by_ref,
                        sub: None,
                    };
                    fields.push((name, Pat { kind, span: span.to(self.prev()) }));
                }
                if !self.eat(",") {
                    break;
                }
            }
            self.expect("}")?;
            return Ok(PatKind::Struct(path, fields, rest));
        }
        if self.is("..=") || (self.is("..") && !path.segs.is_empty()) {
            let value = Expr { span: path.span, kind: Box::new(ExprKind::Path(path)) };
            return self.pat_range(value);
        }
        if path.qself.is_none() && path.segs.len() == 1 && path.segs[0].args.is_empty() {
            let name = path.segs[0].name.clone();
            if self.eat("@") {
                let sub = Some(Box::new(self.pat_one()?));
                return Ok(PatKind::Bind { name, by_ref: None, mutable: false, sub });
            }
        }
        // Whether a lone name is a constant or a new variable is up to the checker.
        Ok(PatKind::Path(path))
    }

    fn pat_bound(&mut self) -> Result<Expr> {
        let lo = self.span();
        if self.eat("-") {
            let value = self.primary()?;
            return Ok(Expr { span: lo.to(self.prev()), kind: Box::new(ExprKind::Unary(UnOp::Neg, value)) });
        }
        self.primary()
    }

    fn pat_range(&mut self, lo: Expr) -> Result<PatKind> {
        let inclusive = self.is("..=");
        if !inclusive && !self.is("..") {
            return Ok(PatKind::Lit(Box::new(lo)));
        }
        self.bump();
        let open = !inclusive && [",", ")", "]", "}", "=>", "|", "="].iter().any(|p| self.is(p)) || self.is_kw("if");
        let hi = if open { None } else { Some(Box::new(self.pat_bound()?)) };
        Ok(PatKind::Range(Some(Box::new(lo)), hi, inclusive))
    }

    // Statements

    fn block(&mut self) -> Result<Block> {
        let lo = self.expect("{")?;
        let saved = std::mem::replace(&mut self.no_struct, false);
        self.inner_attrs()?;
        let mut stmts = Vec::new();
        let mut items = Vec::new();
        let mut tail = None;
        loop {
            if self.eat("}") {
                break;
            }
            if self.tok() == &Tok::Eof {
                bail!(lo, "this `{{` is never closed");
            }
            if self.eat(";") {
                continue;
            }
            let start = self.at;
            if self.is("#") {
                self.attrs()?;
            }
            if self.starts_item() {
                self.at = start;
                items.extend(self.item()?);
                continue;
            }
            if self.is_kw("let") {
                stmts.push(self.let_stmt()?);
                continue;
            }
            let expr = self.stmt_expr()?;
            if self.eat(";") {
                stmts.push(Stmt::Expr(expr, true));
            } else if self.is("}") {
                tail = Some(expr);
            } else if ends_with_block(&expr) {
                stmts.push(Stmt::Expr(expr, false));
            } else {
                self.expect(";")?;
            }
        }
        self.no_struct = saved;
        let span = lo.to(self.prev());
        if !items.is_empty() {
            self.scopes.push(ItemScope { span, items });
        }
        Ok(Block { stmts, tail, span })
    }

    fn let_stmt(&mut self) -> Result<Stmt> {
        let lo = self.span();
        self.expect_kw("let")?;
        let pat = self.pat()?;
        let ty = if self.eat(":") { Some(self.ty()?) } else { None };
        let init = if self.eat("=") { Some(self.expr()?) } else { None };
        let els = if self.eat_kw("else") { Some(self.block()?) } else { None };
        self.expect(";")?;
        Ok(Stmt::Let { pat, ty, init, els, span: lo.to(self.prev()) })
    }

    /// An expression as a statement: one that ends with a block ends there.
    fn stmt_expr(&mut self) -> Result<Expr> {
        let starts_block = self.is("{")
            || matches!(self.tok(), Tok::Lifetime(_))
            || ["if", "match", "loop", "while", "for"].iter().any(|w| self.is_kw(w));
        if starts_block {
            let expr = self.primary()?;
            if self.is(".") || self.is("?") {
                let expr = self.postfix(expr)?;
                return self.binary_from(expr, 0);
            }
            return Ok(expr);
        }
        self.expr()
    }

    // Expressions

    pub fn expr(&mut self) -> Result<Expr> {
        let lo = self.span();
        if self.is("..") || self.is("..=") {
            let inclusive = self.bump().tok == Tok::Punct("..=");
            let hi = if self.starts_expr() { Some(self.binary(1)?) } else { None };
            return Ok(self.finish(lo, ExprKind::Range(None, hi, inclusive)));
        }
        let left = self.binary(0)?;
        self.expr_rest(lo, left)
    }

    fn expr_rest(&mut self, lo: Span, left: Expr) -> Result<Expr> {
        if self.is("..") || self.is("..=") {
            let inclusive = self.bump().tok == Tok::Punct("..=");
            let hi = if self.starts_expr() { Some(self.binary(0)?) } else { None };
            return Ok(self.finish(lo, ExprKind::Range(Some(left), hi, inclusive)));
        }
        if self.eat("=") {
            let right = self.expr()?;
            return Ok(self.finish(lo, ExprKind::Assign(left, right)));
        }
        let op = match self.tok() {
            Tok::Punct("+=") => BinOp::Add,
            Tok::Punct("-=") => BinOp::Sub,
            Tok::Punct("*=") => BinOp::Mul,
            Tok::Punct("/=") => BinOp::Div,
            Tok::Punct("%=") => BinOp::Rem,
            Tok::Punct("&=") => BinOp::BitAnd,
            Tok::Punct("|=") => BinOp::BitOr,
            Tok::Punct("^=") => BinOp::BitXor,
            Tok::Punct("<<=") => BinOp::Shl,
            Tok::Punct(">>=") => BinOp::Shr,
            _ => return Ok(left),
        };
        self.bump();
        let right = self.expr()?;
        Ok(self.finish(lo, ExprKind::AssignOp(op, left, right)))
    }

    fn finish(&self, lo: Span, kind: ExprKind) -> Expr {
        Expr { kind: Box::new(kind), span: lo.to(self.prev()) }
    }

    fn starts_expr(&self) -> bool {
        match self.tok() {
            Tok::Punct(p) => {
                matches!(*p, "(" | "[" | "-" | "!" | "*" | "&" | "&&" | "|" | "||" | "<")
                    || (*p == "{" && !self.no_struct)
            }
            Tok::Ident(w) => {
                !KEYWORDS.contains(&&**w)
                    || matches!(&**w, "if" | "match" | "loop" | "true" | "false" | "move" | "return")
            }
            Tok::Eof => false,
            _ => true,
        }
    }

    fn binop(&self) -> Option<(BinOp, u8)> {
        let Tok::Punct(p) = self.tok() else { return None };
        Some(match *p {
            "||" => (BinOp::Or, 1),
            "&&" => (BinOp::And, 2),
            "==" => (BinOp::Eq, 3),
            "!=" => (BinOp::Ne, 3),
            "<" => (BinOp::Lt, 3),
            "<=" => (BinOp::Le, 3),
            ">" => (BinOp::Gt, 3),
            ">=" => (BinOp::Ge, 3),
            "|" => (BinOp::BitOr, 4),
            "^" => (BinOp::BitXor, 5),
            "&" => (BinOp::BitAnd, 6),
            "<<" => (BinOp::Shl, 7),
            ">>" => (BinOp::Shr, 7),
            "+" => (BinOp::Add, 8),
            "-" => (BinOp::Sub, 8),
            "*" => (BinOp::Mul, 9),
            "/" => (BinOp::Div, 9),
            "%" => (BinOp::Rem, 9),
            _ => return None,
        })
    }

    fn binary(&mut self, min: u8) -> Result<Expr> {
        let left = self.unary()?;
        self.binary_from(left, min)
    }

    fn binary_from(&mut self, mut left: Expr, min: u8) -> Result<Expr> {
        let lo = left.span;
        while let Some((op, level)) = self.binop() {
            if level < min.max(1) {
                break;
            }
            let at = self.bump().span;
            let right = self.binary(level + 1)?;
            left = self.finish(lo, ExprKind::Binary(op, left, right));
            if level == 3 && self.binop().is_some_and(|(_, next)| next == 3) {
                return Err(Diag::new(at.to(self.span()), "comparisons can't be chained").help("join two with `&&`"));
            }
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Expr> {
        let lo = self.span();
        if self.is_kw("let") {
            self.bump();
            let pat = self.pat()?;
            self.expect("=")?;
            let value = self.binary(3)?;
            return Ok(self.finish(lo, ExprKind::Let(pat, value)));
        }
        let op = match self.tok() {
            Tok::Punct("-") => UnOp::Neg,
            Tok::Punct("!") => UnOp::Not,
            Tok::Punct("*") => UnOp::Deref,
            Tok::Punct("&" | "&&") => {
                self.eat_split("&");
                let mutable = self.eat_kw("mut");
                let of = self.unary()?;
                return Ok(self.finish(lo, ExprKind::Borrow(mutable, of)));
            }
            _ => {
                let mut e = self.primary()?;
                e = self.postfix(e)?;
                return self.casts(lo, e);
            }
        };
        self.bump();
        let of = self.unary_operand()?;
        let e = self.finish(lo, ExprKind::Unary(op, of));
        self.casts(lo, e)
    }

    /// The operand of a prefix operator, which binds tighter than `as`.
    fn unary_operand(&mut self) -> Result<Expr> {
        if ["-", "!", "*", "&", "&&"].iter().any(|p| self.is(p)) {
            let lo = self.span();
            if self.is("&") || self.is("&&") {
                self.eat_split("&");
                let mutable = self.eat_kw("mut");
                let of = self.unary_operand()?;
                return Ok(self.finish(lo, ExprKind::Borrow(mutable, of)));
            }
            let op = match self.bump().tok {
                Tok::Punct("-") => UnOp::Neg,
                Tok::Punct("!") => UnOp::Not,
                _ => UnOp::Deref,
            };
            let of = self.unary_operand()?;
            return Ok(self.finish(lo, ExprKind::Unary(op, of)));
        }
        let e = self.primary()?;
        self.postfix(e)
    }

    fn casts(&mut self, lo: Span, mut e: Expr) -> Result<Expr> {
        while self.eat_kw("as") {
            let ty = self.ty()?;
            e = self.finish(lo, ExprKind::Cast(e, ty));
        }
        Ok(e)
    }

    fn postfix(&mut self, mut e: Expr) -> Result<Expr> {
        let lo = e.span;
        loop {
            if self.eat("?") {
                e = self.finish(lo, ExprKind::Try(e));
            } else if self.eat("(") {
                let args = self.args(")")?;
                e = self.finish(lo, ExprKind::Call(e, args));
            } else if self.eat("[") {
                let saved = std::mem::replace(&mut self.no_struct, false);
                let index = self.expr()?;
                self.no_struct = saved;
                self.expect("]")?;
                e = self.finish(lo, ExprKind::Index(e, index));
            } else if self.is(".") {
                self.bump();
                let span = self.span();
                // `pair.0.1` reaches here as `pair` `.` `0.1`.
                if let Tok::Float(text, None) = self.tok().clone() {
                    self.bump();
                    for part in text.split('.') {
                        e = self.finish(lo, ExprKind::Field(e, part.into(), span));
                    }
                    continue;
                }
                if self.is_kw("await") {
                    bail!(span, "RattleLuau doesn't support `await`");
                }
                let (name, name_span) = self.field_name()?;
                let mut seg = Seg { name: name.clone(), args: vec![], assoc: vec![], sig: None, span: name_span };
                if self.is("::") {
                    self.bump();
                    self.expect("<")?;
                    self.generic_args(&mut seg)?;
                }
                if self.eat("(") {
                    let args = self.args(")")?;
                    let kind = ExprKind::Method { recv: e, name, name_span, targs: seg.args, args };
                    e = self.finish(lo, kind);
                } else {
                    e = self.finish(lo, ExprKind::Field(e, name, name_span));
                }
            } else {
                return Ok(e);
            }
        }
    }

    fn field_name(&mut self) -> Result<(Name, Span)> {
        let span = self.span();
        if let Tok::Int(n, None) = self.tok() {
            let name = n.to_string().into();
            self.bump();
            return Ok((name, span));
        }
        Ok((self.ident()?, span))
    }

    fn args(&mut self, close: &'static str) -> Result<Vec<Expr>> {
        let saved = std::mem::replace(&mut self.no_struct, false);
        let out = self.list(close, |p| p.expr());
        self.no_struct = saved;
        out
    }

    fn condition(&mut self) -> Result<Expr> {
        let saved = std::mem::replace(&mut self.no_struct, true);
        let out = self.expr();
        self.no_struct = saved;
        out
    }

    fn primary(&mut self) -> Result<Expr> {
        let lo = self.span();
        let lit = match self.tok().clone() {
            Tok::Int(v, s) => Some(Lit::Int(v, s)),
            Tok::Float(v, s) => Some(Lit::Float(v, s)),
            Tok::Str(s) => Some(Lit::Str(s)),
            Tok::Char(c) => Some(Lit::Char(c)),
            Tok::Byte(b) => Some(Lit::Int(b as u128, Some("u8".into()))),
            Tok::ByteStr(b) => Some(Lit::Bytes(b)),
            Tok::Ident(w) if matches!(&*w, "true" | "false") => Some(Lit::Bool(&*w == "true")),
            _ => None,
        };
        if let Some(lit) = lit {
            self.bump();
            return Ok(self.finish(lo, ExprKind::Lit(lit)));
        }
        if let Tok::Lifetime(label) = self.tok().clone() {
            self.bump();
            self.expect(":")?;
            return self.labeled(lo, Some(label));
        }
        if self.eat("(") {
            let saved = std::mem::replace(&mut self.no_struct, false);
            let mut comma = false;
            let mut all = Vec::new();
            while !self.is(")") {
                all.push(self.expr()?);
                comma = self.eat(",");
                if !comma {
                    break;
                }
            }
            self.no_struct = saved;
            self.expect(")")?;
            if all.len() == 1 && !comma {
                return Ok(all.remove(0));
            }
            return Ok(self.finish(lo, ExprKind::Tuple(all)));
        }
        if self.eat("[") {
            let kind = self.array_body("]")?;
            return Ok(self.finish(lo, kind));
        }
        if self.is("|") || self.is("||") || self.is_kw("move") {
            return self.closure();
        }
        if self.is_open() || self.is("::") {
            let path = self.path(true)?;
            return Ok(self.finish(lo, ExprKind::Path(path)));
        }
        let Tok::Ident(word) = self.tok().clone() else {
            if self.is("{") {
                return self.labeled(lo, None);
            }
            return self.expected("an expression");
        };
        match &*word {
            "if" => {
                self.bump();
                let cond = self.condition()?;
                let then = block_expr(self.block()?);
                let els = if self.eat_kw("else") {
                    Some(if self.is_kw("if") { self.primary()? } else { block_expr(self.block()?) })
                } else {
                    None
                };
                Ok(self.finish(lo, ExprKind::If(cond, then, els)))
            }
            "match" => {
                self.bump();
                let on = self.condition()?;
                self.expect("{")?;
                let saved = std::mem::replace(&mut self.no_struct, false);
                let mut arms = Vec::new();
                while !self.eat("}") {
                    self.attrs()?;
                    let pat = self.pat()?;
                    let guard = if self.eat_kw("if") { Some(self.expr()?) } else { None };
                    self.expect("=>")?;
                    let body = self.stmt_or_expr()?;
                    let done = self.eat(",") || ends_with_block(&body);
                    if !done && !self.is("}") {
                        return self.expected("`,` or `}` after this arm");
                    }
                    arms.push(Arm { pat, guard, body });
                }
                self.no_struct = saved;
                Ok(self.finish(lo, ExprKind::Match(on, arms)))
            }
            "loop" | "while" | "for" => self.labeled(lo, None),
            "break" => {
                self.bump();
                let label = self.label();
                let value = if self.starts_expr() { Some(self.expr()?) } else { None };
                Ok(self.finish(lo, ExprKind::Break(label, value)))
            }
            "continue" => {
                self.bump();
                let label = self.label();
                Ok(self.finish(lo, ExprKind::Continue(label)))
            }
            "return" => {
                self.bump();
                let value =
                    if self.starts_expr() || (self.is("{") && !self.no_struct) { Some(self.expr()?) } else { None };
                Ok(self.finish(lo, ExprKind::Return(value)))
            }
            "unsafe" | "async" => {
                self.item_kind()?;
                self.expected("an expression")
            }
            "const" if self.nth_is(1, "{") => {
                self.bump();
                self.labeled(lo, None)
            }
            w if KEYWORDS.contains(&w) => self.expected("an expression"),
            _ if self.nth_is(1, "!") && !self.nth_is(1, "!=") => self.macro_call(),
            _ => {
                let path = self.path(true)?;
                if self.is("!") && path.segs.len() > 1 {
                    bail!(path.span, "macros with a path aren't supported");
                }
                if self.is("{") && !self.no_struct {
                    return self.struct_literal(lo, path);
                }
                Ok(self.finish(lo, ExprKind::Path(path)))
            }
        }
    }

    fn stmt_or_expr(&mut self) -> Result<Expr> {
        let lo = self.span();
        if self.is("{") {
            let e = self.primary()?;
            if self.is(".") || self.is("?") {
                let e = self.postfix(e)?;
                let e = self.binary_from(e, 0)?;
                return self.expr_rest(lo, e);
            }
            return Ok(e);
        }
        self.expr()
    }

    fn label(&mut self) -> Option<Name> {
        let Tok::Lifetime(label) = self.tok().clone() else { return None };
        self.bump();
        Some(label)
    }

    fn labeled(&mut self, lo: Span, label: Option<Name>) -> Result<Expr> {
        let kind = if self.eat_kw("loop") {
            ExprKind::Loop(self.block()?, label)
        } else if self.eat_kw("while") {
            let cond = self.condition()?;
            ExprKind::While(cond, self.block()?, label)
        } else if self.eat_kw("for") {
            let pat = self.pat()?;
            self.expect_kw("in")?;
            let over = self.condition()?;
            ExprKind::For(pat, over, self.block()?, label)
        } else {
            ExprKind::Block(self.block()?, label)
        };
        Ok(self.finish(lo, kind))
    }

    fn array_body(&mut self, close: &'static str) -> Result<ExprKind> {
        let saved = std::mem::replace(&mut self.no_struct, false);
        let kind = if self.eat(close) {
            ExprKind::Array(Vec::new())
        } else {
            let first = self.expr()?;
            if self.eat(";") {
                let count = self.expr()?;
                self.expect(close)?;
                ExprKind::Repeat(first, count)
            } else {
                let mut all = vec![first];
                if self.eat(",") {
                    all.extend(self.list(close, |p| p.expr())?);
                } else {
                    self.expect(close)?;
                }
                ExprKind::Array(all)
            }
        };
        self.no_struct = saved;
        Ok(kind)
    }

    fn closure(&mut self) -> Result<Expr> {
        let lo = self.span();
        let is_move = self.eat_kw("move");
        let mut params = Vec::new();
        if !self.eat("||") {
            self.expect("|")?;
            params = self.list("|", |p| {
                let pat = p.pat_one()?;
                let ty = if p.eat(":") { Some(p.ty()?) } else { None };
                Ok((pat, ty))
            })?;
        }
        let ret = if self.eat("->") { Some(self.ty()?) } else { None };
        let body = if ret.is_some() { block_expr(self.block()?) } else { self.expr()? };
        Ok(self.finish(lo, ExprKind::Closure { params, ret, body, is_move }))
    }

    fn struct_literal(&mut self, lo: Span, path: Path) -> Result<Expr> {
        self.expect("{")?;
        let mut base = None;
        let mut fields = Vec::new();
        while !self.is("}") {
            if self.eat("..") {
                base = Some(self.expr()?);
                break;
            }
            let (name, span) = self.field_name()?;
            let value = if self.eat(":") {
                self.expr()?
            } else {
                Expr { kind: Box::new(ExprKind::Path(simple_path(name.clone(), span))), span }
            };
            fields.push((name, value, span));
            if !self.eat(",") {
                break;
            }
        }
        self.expect("}")?;
        Ok(self.finish(lo, ExprKind::Struct(path, fields, base)))
    }

    fn macro_call(&mut self) -> Result<Expr> {
        const KNOWN: &[&str] = &[
            "println",
            "print",
            "eprintln",
            "eprint",
            "format",
            "panic",
            "assert",
            "assert_eq",
            "assert_ne",
            "debug_assert",
            "debug_assert_eq",
            "debug_assert_ne",
            "unreachable",
            "todo",
            "unimplemented",
            "write",
            "writeln",
            "luau",
            "format_args",
            "concat",
        ];
        let lo = self.span();
        let name = self.ident()?;
        self.bump();
        let close = match self.tok() {
            Tok::Punct("(") => ")",
            Tok::Punct("[") => "]",
            Tok::Punct("{") => "}",
            _ => return self.expected("`(` after the macro's name"),
        };
        self.bump();
        if &*name == "vec" {
            let kind = self.array_body(close)?;
            let array = self.finish(lo, kind);
            return Ok(self.finish(lo, ExprKind::Macro(name, vec![MacroArg { name: None, expr: array }])));
        }
        if &*name == "matches" {
            let on = self.expr()?;
            self.expect(",")?;
            let pat = self.pat()?;
            let guard = if self.eat_kw("if") { Some(self.expr()?) } else { None };
            self.eat(",");
            self.expect(close)?;
            return Ok(self.finish(lo, ExprKind::Matches(on, pat, guard)));
        }
        if !KNOWN.contains(&&*name) {
            let near = crate::program::closest(&name, KNOWN.iter().copied().filter(|n| *n != "luau"));
            return Err(Diag::new(lo.to(self.prev()), format!("RattleLuau doesn't know the macro `{name}!`")).help(
                match near {
                    Some(near) => format!("did you mean `{near}!`?"),
                    None => {
                        "it has the usual ones, such as `println!`, `format!`, `vec!`, `assert!` and `matches!`".into()
                    }
                },
            ));
        }
        let saved = std::mem::replace(&mut self.no_struct, false);
        let args = self.list(close, |p| {
            let name = if matches!(p.tok(), Tok::Ident(_)) && p.nth_is(1, "=") {
                let name = p.ident()?;
                p.bump();
                Some(name)
            } else {
                None
            };
            Ok(MacroArg { name, expr: p.expr()? })
        })?;
        self.no_struct = saved;
        Ok(self.finish(lo, ExprKind::Macro(name, args)))
    }
}

pub fn simple_path(name: Name, span: Span) -> Path {
    Path { qself: None, segs: vec![Seg { name, args: vec![], assoc: vec![], sig: None, span }], span }
}

fn block_expr(block: Block) -> Expr {
    Expr { span: block.span, kind: Box::new(ExprKind::Block(block, None)) }
}

fn ends_with_block(e: &Expr) -> bool {
    matches!(
        &*e.kind,
        ExprKind::If(..)
            | ExprKind::Match(..)
            | ExprKind::Loop(..)
            | ExprKind::While(..)
            | ExprKind::For(..)
            | ExprKind::Block(..)
    )
}
