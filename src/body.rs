//! Writes one function's body as Luau statements.
//!
//! An expression comes out as text, after any statements that it needs. When a
//! later operand needs statements, the earlier ones are put in variables first, so
//! that everything still runs in the order that Rust runs it.

use crate::ast::BinOp;
use crate::check::is_place;
use crate::data::{self, To};
use crate::emit::*;
use crate::hir::*;
use crate::luau::*;
use crate::program::{AdtKind, Ctor, Parent};
use crate::span::{Diag, Result, Span, bail};
use crate::types::*;
use std::collections::HashSet;
use std::rc::Rc;

/// Something that holds a value.
#[derive(Clone, Debug)]
struct Place {
    base: Base,
    /// How many times the value is in its slot form, where `None` isn't `nil`.
    slots: u32,
    /// Nothing else refers to what is in here.
    fresh: bool,
}

#[derive(Clone, Debug)]
enum Base {
    Var(String),
    Slot(V, Key),
    /// What a `{ t = .., k = .. }` reference points to.
    Cell(V),
    Temp(V),
    /// A tuple that was never made.
    Parts(Vec<Place>),
    /// A `&mut` to the place.
    Ref(Box<Place>),
}

#[derive(Clone, Debug)]
enum Key {
    Field(String),
    /// Written between the brackets.
    Raw(String),
    /// A list's index from 0, which has to be checked.
    Elem(V),
}

impl Place {
    fn new(base: Base) -> Place {
        Place { base, slots: 0, fresh: false }
    }

    fn temp(v: V) -> Place {
        Place::new(Base::Temp(v))
    }
}

#[derive(Clone, Debug)]
enum How {
    None,
    Var(String),
    /// In a table of its own, as `x.v`, so that a reference can point to it.
    Boxed(String),
    At(Place),
}

#[derive(Clone, Debug)]
enum Dest {
    Drop,
    Return,
    Into(String),
}

struct NameEntry {
    name: String,
    block: usize,
    local: Option<LocalId>,
}

struct LoopCx {
    label: usize,
    dest: Dest,
    /// The variables that carry a `break` or `continue` to a loop further out.
    exits: Vec<Exit>,
}

#[derive(Clone, PartialEq)]
struct Exit {
    flag: String,
    target: usize,
    again: bool,
}

struct Bound {
    local: LocalId,
    place: Place,
    by_ref: Option<bool>,
    ty: Ty,
}

#[derive(Default)]
struct Test {
    conds: Vec<V>,
    binds: Vec<Bound>,
}

/// One stretch of a condition: the statements it needs, and what it tests.
#[derive(Default)]
struct Step {
    lines: Lines,
    test: Test,
}

struct Branch {
    cond: Option<V>,
    lines: Lines,
    names: Vec<NameEntry>,
    value: V,
    dead: bool,
}

pub struct FnCx<'e, 'a> {
    e: &'e mut Emitter<'a>,
    locals: Vec<Local>,
    how: Vec<How>,
    facts: Facts,
    out: Lines,
    indent: usize,
    /// After a `return` or the like, where nothing else may follow.
    dead: bool,
    names: Vec<NameEntry>,
    block: usize,
    blocks: usize,
    /// How many expressions wait for a later part.
    /// Inside a pattern, after a condition: nothing may be read ahead of it.
    unsure: bool,
    pending: usize,
    pinned: HashSet<String>,
    loops: Vec<LoopCx>,
    ret: Ty,
}

/// What a body does with each variable.
#[derive(Default)]
struct Facts {
    uses: Vec<u32>,
    boxed: Vec<bool>,
    /// The variable itself is given another value.
    assigned: Vec<bool>,
    /// A `&mut` that stands for a place, and the variable that this place is.
    stands: Vec<Option<Option<LocalId>>>,
    /// The `move` closure that alone uses a variable, which then needs no copy for it.
    only_in: Vec<Option<Span>>,
}

/// What can run code more than once, or later: a loop, or a closure with its body's place.
#[derive(Clone, Copy, PartialEq)]
enum Frame {
    Loop,
    Closure(Span, bool),
}

/// Finds the variables that only one closure uses, which is made once for each.
struct Owners {
    frames: Vec<Frame>,
    /// How many frames were around each variable's `let`.
    level: Vec<Option<usize>>,
    found: Vec<Option<Span>>,
    shared: Vec<bool>,
}

impl Owners {
    fn find(body: &Body) -> Vec<Option<Span>> {
        let n = body.locals.len();
        let mut o = Owners { frames: Vec::new(), level: vec![None; n], found: vec![None; n], shared: vec![false; n] };
        body.params.iter().for_each(|p| o.declare(p));
        o.visit(&mut body.value.clone());
        o.found.into_iter().zip(o.shared).map(|(f, shared)| f.filter(|_| !shared)).collect()
    }

    fn declare(&mut self, p: &Pat) {
        let mut all = Vec::new();
        binds_in(p, &mut all);
        for id in all {
            self.level[id] = Some(self.frames.len());
        }
    }

    fn visit(&mut self, e: &mut Expr) {
        let frame = match &mut *e.kind {
            Kind::Local(id) => {
                let at = self.level[*id].and_then(|level| self.frames.get(level));
                match at {
                    Some(Frame::Closure(span, true)) if self.found[*id].is_none_or(|f| f == *span) => {
                        self.found[*id] = Some(*span);
                    }
                    _ => self.shared[*id] = true,
                }
                None
            }
            Kind::Block(stmts, ..) => {
                for stmt in stmts.iter() {
                    if let Stmt::Let(p, ..) = stmt {
                        self.declare(p);
                    }
                }
                None
            }
            Kind::Loop(..) | Kind::While(..) | Kind::For { .. } => Some(Frame::Loop),
            Kind::Closure { body, is_move, .. } => Some(Frame::Closure(body.span, *is_move)),
            _ => None,
        };
        self.frames.extend(frame);
        e.children_mut(&mut |c| self.visit(c));
        if frame.is_some() {
            self.frames.pop();
        }
    }
}

/// Marks a variable's line that can go if nothing uses the variable.
const SPARE: char = '\u{1}';

fn tidy(lines: Lines) -> Lines {
    let mut out: Lines = Vec::with_capacity(lines.len());
    for (i, (depth, line)) in lines.iter().enumerate() {
        let Some(line) = line.strip_prefix(SPARE) else {
            out.push((*depth, line.clone()));
            continue;
        };
        let name = line.trim_start_matches("local ").split(' ').next().unwrap_or("");
        let scope = lines[i + 1..].iter().take_while(|(d, _)| d >= depth);
        if scope.into_iter().any(|(_, l)| mentions(l, name)) {
            out.push((*depth, line.into()));
        }
    }
    out
}

/// Whether a line may use a variable: its name in text or after a dot doesn't.
fn mentions(line: &str, name: &str) -> bool {
    // Text in backticks can hold code, so every word in it counts.
    let plain = !line.contains('`');
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let (mut from, mut quoted, mut escaped) = (0, false, false);
    for (i, c) in line.char_indices().chain([(line.len(), ' ')]) {
        if is_word(c) && !quoted {
            continue;
        }
        let before = &line[..from];
        let field = before.ends_with('.') && !before.ends_with("..");
        if !quoted && !field && &line[from..i] == name {
            return true;
        }
        if plain && c == '"' && !escaped {
            quoted = !quoted;
        }
        escaped = quoted && c == '\\' && !escaped;
        from = i + c.len_utf8();
    }
    false
}

fn is_ident(s: &str) -> bool {
    s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

fn is_path(s: &str) -> bool {
    s.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.'))
}

/// `if a then true else b` and the like, as `a or b`.
fn as_logic(cond: &V, yes: &V, no: &V) -> Option<V> {
    let eff = cond.eff.max(yes.eff).max(no.eff);
    let join =
        |a: &V, word: &str, b: &V, level| V::new(format!("{} {word} {}", a.at(level), b.at(level + 1)), level, eff);
    Some(match (&*yes.s, &*no.s) {
        ("true", "false") => cond.clone(),
        ("false", "true") => negate(cond),
        (_, "false") => join(cond, "and", yes, prec::AND),
        ("true", _) => join(cond, "or", no, prec::OR),
        ("false", _) => join(&negate(cond), "and", no, prec::AND),
        _ => return None,
    })
}

fn conj(all: &[V]) -> V {
    // `x ~= nil and x == 1` says the same as `x == 1`.
    let implied = |i: usize| {
        let tested = all[i].s.strip_suffix(" ~= nil");
        tested.is_some_and(|x| {
            let next = all.get(i + 1).and_then(|v| v.s.strip_prefix(x)?.strip_prefix(" == "));
            next.is_some_and(|to| to != "nil" && !to.contains(' '))
        })
    };
    if let Some(i) = (0..all.len()).find(|i| implied(*i)) {
        let mut rest = all.to_vec();
        rest.remove(i);
        return conj(&rest);
    }
    match all {
        [] => V::literal("true"),
        [one] => one.clone(),
        _ => {
            let eff = all.iter().map(|v| v.eff).max().unwrap_or(Eff::Const);
            let text: Vec<String> = all.iter().map(|v| v.at(prec::AND)).collect();
            V::new(text.join(" and "), prec::AND, eff)
        }
    }
}

fn negate(v: &V) -> V {
    let flips = [(" == ", " ~= "), (" ~= ", " == ")];
    if v.prec == prec::COMPARE {
        for (from, to) in flips {
            if v.s.matches(from).count() == 1 && !v.s.contains(to) {
                return V::new(v.s.replace(from, to), prec::COMPARE, v.eff);
            }
        }
    }
    if v.prec == prec::UNARY
        && let Some(rest) = v.s.strip_prefix("not ")
    {
        return V::new(rest, precedence(rest), v.eff);
    }
    match &*v.s {
        "true" => V::literal("false"),
        "false" => V::literal("true"),
        _ => V::new(format!("not {}", v.at(prec::LITERAL)), prec::UNARY, v.eff),
    }
}

fn shift(lines: Lines, by: isize) -> Lines {
    lines.into_iter().map(|(d, l)| (d.saturating_add_signed(by), l)).collect()
}

fn strip_retypes(e: &Expr) -> &Expr {
    match &*e.kind {
        Kind::Retype(inner) => strip_retypes(inner),
        _ => e,
    }
}

impl Facts {
    /// The variable that a place is, if it is one.
    fn root(&self, e: &Expr) -> Option<LocalId> {
        match &*e.kind {
            Kind::Local(id) => Some(*id),
            Kind::Retype(inner) => self.root(inner),
            Kind::Deref(inner) => match &*strip_retypes(inner).kind {
                Kind::Local(r) => self.stands[*r].flatten(),
                Kind::Borrow(_, inner) => self.root(inner),
                _ => None,
            },
            _ => None,
        }
    }

    fn assign(&mut self, e: &Expr) {
        if let Some(root) = self.root(e) {
            self.assigned[root] = true;
        }
    }

    /// The place needs a reference that can be passed on.
    fn cell(&mut self, e: &Expr) {
        match &*e.kind {
            Kind::Local(id) => {
                self.boxed[*id] = true;
                self.pass(*id);
            }
            Kind::Retype(inner) => self.cell(inner),
            Kind::Deref(inner) => match &*strip_retypes(inner).kind {
                Kind::Local(r) => self.pass(*r),
                Kind::Borrow(_, inner) => self.cell(inner),
                _ => {}
            },
            _ => {}
        }
    }

    /// A reference is used as a value, so what it stands for needs a table.
    fn pass(&mut self, id: LocalId) {
        if let Some(Some(root)) = self.stands[id]
            && !self.boxed[root]
        {
            self.boxed[root] = true;
            self.pass(root);
        }
    }

    fn scan(&mut self, e: &Expr, em: &mut Emitter, locals: &[Local]) -> Result<()> {
        match &*e.kind {
            Kind::Local(id) => {
                self.uses[*id] += 1;
                self.pass(*id);
            }
            Kind::Deref(inner) => {
                if let Kind::Local(id) = &*inner.kind {
                    self.uses[*id] += 1;
                    return Ok(());
                }
                if let Kind::Borrow(_, inner) = &*inner.kind {
                    return self.scan(inner, em, locals);
                }
                return self.scan(inner, em, locals);
            }
            Kind::Borrow(true, place) => {
                self.assign(place);
                if !em.is_table(&place.ty) {
                    self.cell(place);
                }
                return self.scan(place, em, locals);
            }
            Kind::Assign(place, _) | Kind::AssignOp(_, place, _) => self.assign(place),
            Kind::Call(f, args) if !args.is_empty() => {
                let set = match em.resolve(f, e.span)? {
                    Target::Fn(f) => em.template(f.id).is_some_and(|t| t.len() == 3),
                    _ => false,
                };
                if set {
                    match &*args[0].kind {
                        Kind::Borrow(true, place) => {
                            self.assign(place);
                            self.scan(place, em, locals)?;
                        }
                        Kind::Local(id) => self.uses[*id] += 1,
                        _ => self.scan(&args[0], em, locals)?,
                    }
                    return args[1..].iter().try_for_each(|a| self.scan(a, em, locals));
                }
            }
            Kind::Block(stmts, tail, _) => {
                for stmt in stmts {
                    match stmt {
                        Stmt::Let(pat, Some(init), els) => {
                            self.scan_init(pat, init, em, locals)?;
                            els.iter().try_for_each(|e| self.scan(e, em, locals))?;
                        }
                        Stmt::Let(..) => {}
                        Stmt::Expr(e) => self.scan(e, em, locals)?,
                    }
                }
                return tail.iter().try_for_each(|e| self.scan(e, em, locals));
            }
            Kind::Let(pat, on) => return self.scan_init(pat, on, em, locals),
            Kind::Match(on, arms) => {
                for (i, arm) in arms.iter().enumerate() {
                    if i == 0 {
                        self.scan_init(&arm.pat, on, em, locals)?;
                    } else {
                        self.stand(&arm.pat, on, em, locals);
                    }
                }
                if arms.is_empty() {
                    self.scan(on, em, locals)?;
                }
                for arm in arms {
                    arm.guard.iter().try_for_each(|g| self.scan(g, em, locals))?;
                    self.scan(&arm.body, em, locals)?;
                }
                return Ok(());
            }
            _ => {}
        }
        // `children_mut` is the one walk over children there is.
        let mut copy = e.clone();
        let mut out = Ok(());
        copy.children_mut(&mut |c| {
            if out.is_ok() {
                out = self.scan(c, em, locals);
            }
        });
        out
    }

    /// Notes which of a pattern's variables only stand for a place in `on`.
    fn stand(&mut self, pat: &Pat, on: &Expr, em: &Emitter, locals: &[Local]) -> bool {
        let (direct, place) = match &*on.kind {
            Kind::Borrow(true, place) => (true, place),
            _ => (false, on),
        };
        if direct && let PatKind::Bind { local, by_ref: None, sub: None } = &pat.kind {
            if locals[*local].mutable || em.is_table(&place.ty) {
                return false;
            }
            self.stands[*local] = Some(self.root(place));
            self.assign(place);
            return true;
        }
        let root = if em.is_table(&place.ty) { None } else { self.root(place) };
        let mut any = false;
        let mut pat = pat.clone();
        refs_in(&mut pat, &mut |local, ty| {
            if !em.is_table(ty) {
                self.stands[local] = Some(root);
                any = true;
            }
        });
        if any {
            self.assign(place);
        }
        any
    }

    fn scan_init(&mut self, pat: &Pat, on: &Expr, em: &mut Emitter, locals: &[Local]) -> Result<()> {
        if self.stand(pat, on, em, locals)
            && let Kind::Borrow(true, place) = &*on.kind
        {
            return self.scan(place, em, locals);
        }
        if let (Kind::Borrow(true, place), false) = (&*on.kind, matches!(pat.kind, PatKind::Bind { .. })) {
            // Taken apart, and never passed on whole.
            return self.scan(place, em, locals);
        }
        if let (Kind::Tuple(all), PatKind::Tuple(pats)) = (&*on.kind, &pat.kind) {
            return all.iter().zip(pats).try_for_each(|(e, p)| self.scan_init(p, e, em, locals));
        }
        self.scan(on, em, locals)
    }
}

/// Calls `f` on each variable that borrows its place with `&mut`.
fn refs_in(pat: &mut Pat, f: &mut dyn FnMut(LocalId, &Ty)) {
    if let PatKind::Bind { local, by_ref: Some(true), .. } = &pat.kind {
        f(*local, &pat.ty);
    }
    pat.children_mut(&mut |p| refs_in(p, f));
}

fn binds_in(pat: &Pat, out: &mut Vec<LocalId>) {
    if let PatKind::Bind { local, .. } = &pat.kind {
        out.push(*local);
    }
    pat.clone().children_mut(&mut |p| binds_in(p, out));
}

impl<'e, 'a> FnCx<'e, 'a> {
    pub fn new(e: &'e mut Emitter<'a>, body: &mut Body) -> Result<FnCx<'e, 'a>> {
        let n = body.locals.len();
        let mut facts = Facts {
            uses: vec![0; n],
            boxed: vec![false; n],
            assigned: vec![false; n],
            stands: vec![None; n],
            only_in: Owners::find(body),
        };
        facts.scan(&body.value, e, &body.locals)?;
        Ok(FnCx {
            e,
            locals: body.locals.clone(),
            how: vec![How::None; n],
            facts,
            out: Vec::new(),
            indent: 1,
            dead: false,
            names: Vec::new(),
            block: 0,
            blocks: 0,
            pending: 0,
            unsure: false,
            pinned: HashSet::new(),
            loops: Vec::new(),
            ret: Ty::unit(),
        })
    }

    pub fn function(mut self, name: &str, body: &Body, output: &Ty, typed: bool) -> Result<String> {
        self.ret = output.clone();
        let params = self.params(&body.params, typed)?;
        self.tail(&body.value, output)?;
        let mut out = String::new();
        if typed {
            let (file, line, _) = self.e.prog().sources.locate(body.value.span.lo);
            out.push_str(&format!("-- {file}:{line}\n"));
        }
        let ret = match output {
            _ if !typed => String::new(),
            Ty::Never => String::new(),
            ty if ty.is_unit() => ": ()".into(),
            ty => format!(": {}", self.e.luau_ty(ty)),
        };
        out.push_str(&format!("function {name}({}){ret}\n", params.join(", ")));
        out.push_str(&render(&tidy(self.out), 0));
        out.push_str("end\n");
        Ok(out)
    }

    /// The statements and the value of a constant.
    pub fn constant(&mut self, value: &Expr) -> Result<(Lines, V)> {
        self.indent = 0;
        let v = self.value(value)?;
        Ok((tidy(std::mem::take(&mut self.out)), v))
    }

    fn tail(&mut self, value: &Expr, output: &Ty) -> Result<()> {
        let dest = if output.is_unit() || *output == Ty::Never { Dest::Drop } else { Dest::Return };
        self.into(value, &dest)
    }

    fn params(&mut self, pats: &[Pat], typed: bool) -> Result<Vec<String>> {
        let mut names = Vec::new();
        let mut later = Vec::new();
        for pat in pats {
            let ty = if typed { format!(": {}", self.e.luau_ty(&pat.ty)) } else { String::new() };
            match &pat.kind {
                PatKind::Bind { local, by_ref: None, sub: None } => {
                    let name = self.declare(*local);
                    names.push(format!("{name}{ty}"));
                    if self.facts.boxed[*local] {
                        later.push((name.clone(), None));
                        self.how[*local] = How::Boxed(name);
                    } else {
                        self.how[*local] = How::Var(name);
                    }
                }
                PatKind::Wild => names.push(format!("_{ty}")),
                _ => {
                    let name = self.fresh("value");
                    names.push(format!("{name}{ty}"));
                    later.push((name, Some(pat)));
                }
            }
        }
        for (name, pat) in later {
            match pat {
                None => self.push(format!("local {name} = {{ v = {name} }}")),
                Some(pat) => {
                    let place = Place { fresh: true, ..Place::new(Base::Var(name)) };
                    let mut test = Test::default();
                    self.test(pat, &place, &mut test)?;
                    self.materialize(test.binds)?;
                }
            }
        }
        Ok(names)
    }

    // Statements and names

    fn push(&mut self, line: impl Into<String>) {
        if !self.dead {
            self.out.push((self.indent, line.into()));
        }
    }

    fn is_free(&self, name: &str) -> bool {
        !is_reserved(name) && !self.e.is_taken(name) && !self.names.iter().any(|n| n.name == name)
    }

    fn fresh_for(&mut self, base: &str, local: Option<LocalId>) -> String {
        let mut base = safe(base);
        if base == "_" || base.contains("__") {
            base = "value".into();
        }
        let mut name = base.clone();
        let mut n = 1;
        while !self.is_free(&name) {
            n += 1;
            name = format!("{base}_{n}");
        }
        self.names.push(NameEntry { name: name.clone(), block: self.block, local });
        name
    }

    fn fresh(&mut self, base: &str) -> String {
        self.fresh_for(base, None)
    }

    /// A name for a variable. One that hides an earlier one of the same block may
    /// take its name, as in Rust, if nothing still means the earlier one by it.
    fn declare(&mut self, id: LocalId) -> String {
        let name = self.locals[id].name.to_string();
        self.fresh_for(&name, Some(id))
    }

    fn shadows(&self, id: LocalId) -> Option<String> {
        if self.pending > 0 {
            return None;
        }
        let name = &self.locals[id].name;
        let old = self.names.iter().rev().find(|n| n.local.is_some_and(|l| self.locals[l].name == *name))?;
        let plain = matches!(&self.how[old.local?], How::Var(n) | How::Boxed(n) if *n == old.name);
        (plain && old.block == self.block && !self.pinned.contains(&old.name)).then(|| old.name.clone())
    }

    fn pin(&mut self, place: &Place) {
        let mut words = Vec::new();
        place_words(place, &mut words);
        self.pinned.extend(words);
    }

    fn spill(&mut self, v: V, hint: &str) -> V {
        if v.eff == Eff::Const && v.prec >= prec::PATH {
            return v;
        }
        let name = self.fresh(hint);
        self.push(format!("local {name} = {}", v.s));
        V { owned: true, num: v.num, ..V::name(name) }
    }

    /// Makes a value that can be written more than once.
    fn steady(&mut self, v: V, hint: &str) -> V {
        if v.repeats() || self.unsure { v } else { self.spill(v, hint) }
    }

    fn capture<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<(T, Lines)> {
        let saved = std::mem::take(&mut self.out);
        let out = f(self);
        let lines = std::mem::replace(&mut self.out, saved);
        Ok((out?, lines))
    }

    /// Evaluates operands in order. `f` gives the value of the one at an index.
    fn in_order(&mut self, n: usize, f: &mut dyn FnMut(&mut Self, usize) -> Result<V>) -> Result<Vec<V>> {
        let mut out: Vec<V> = Vec::new();
        self.pending += 1;
        for i in 0..n {
            let (v, lines) = self.capture(|c| f(c, i))?;
            if !lines.is_empty() {
                for v in &mut out {
                    if v.eff != Eff::Const {
                        *v = self.spill(v.clone(), "value");
                    }
                }
                self.out.extend(lines);
            }
            out.push(v);
        }
        self.pending -= 1;
        Ok(out)
    }

    fn values(&mut self, all: &[Expr]) -> Result<Vec<V>> {
        self.in_order(all.len(), &mut |c, i| c.value(&all[i]))
    }

    fn discard(&mut self, v: V) {
        if v.eff < Eff::Fail || v.owned {
            return;
        }
        if v.is_call() {
            self.push(v.s);
        } else {
            self.push(format!("local _ = {}", v.s));
        }
    }

    fn deliver(&mut self, v: V, ty: &Ty, dest: &Dest) {
        if self.dead {
            return;
        }
        if *ty == Ty::Never {
            if matches!(dest, Dest::Return) && v.is_call() {
                self.push(format!("return {}", v.s));
            } else {
                self.discard(v);
            }
            self.dead = true;
            return;
        }
        match dest {
            Dest::Drop => self.discard(v),
            Dest::Return => {
                self.push(format!("return {}", v.s));
                self.dead = true;
            }
            Dest::Into(_) if ty.is_unit() => self.discard(v),
            Dest::Into(name) => {
                if v.s != *name {
                    self.push(format!("{name} = {}", v.s));
                }
            }
        }
    }

    // Places

    fn read_place(&mut self, place: &Place, ty: &Ty) -> Result<V> {
        let nullable = self.e.is_nullable(ty);
        let mut v = match &place.base {
            Base::Var(name) => V::new(name.clone(), prec::PATH, Eff::Read),
            Base::Temp(v) => v.clone(),
            Base::Slot(t, Key::Field(k)) => {
                V::new(format!("{}.{k}", t.at(prec::PATH)), prec::PATH, t.eff.max(Eff::Read))
            }
            Base::Slot(t, Key::Raw(k)) => {
                V::new(format!("{}[{k}]", t.at(prec::PATH)), prec::PATH, t.eff.max(Eff::Read))
            }
            Base::Slot(t, Key::Elem(i)) => {
                let eff = Eff::Fail.max(t.eff).max(i.eff);
                let simple = t.repeats() && i.repeats() && !self.e.is_falsy(ty);
                if simple {
                    V::new(format!("{}[{}] or rt.oob({}, {})", t.s, one_more(i), t.s, i.s), prec::OR, eff)
                } else {
                    V::new(format!("rt.index({}, {})", t.s, i.s), prec::PATH, eff)
                }
            }
            Base::Cell(r) if nullable => V::new(format!("rt.load({})", r.s), prec::PATH, r.eff.max(Eff::Read)),
            Base::Cell(r) => {
                let r = self.steady(r.clone(), "ref");
                V::new(format!("{0}.t[{0}.k]", r.at(prec::PATH)), prec::PATH, Eff::Read)
            }
            Base::Parts(parts) => {
                let Ty::Tuple(types) = ty else { return Ok(V::nil()) };
                let parts = parts.clone();
                let types = types.clone();
                let all = self.in_order(parts.len(), &mut |c, i| c.read_place(&parts[i], &types[i]))?;
                return Ok(table(&all));
            }
            Base::Ref(inner) => {
                let Ty::Ref(m, to) = ty else { return Ok(V::nil()) };
                let (inner, to) = (inner.clone(), to.clone());
                return if *m { self.mut_ref(&inner, &to) } else { self.read_place(&inner, &to) };
            }
        };
        if nullable {
            for _ in 0..place.slots {
                v = V::new(format!("rt.unslot({})", v.s), prec::PATH, v.eff);
            }
        }
        Ok(v)
    }

    fn store(&mut self, place: &Place, ty: &Ty, mut v: V) {
        let nullable = self.e.is_nullable(ty);
        if nullable {
            for _ in 0..place.slots {
                v = self.slotted(v, ty);
            }
        }
        // A statement can't start with a parenthesis.
        let head = |c: &mut Self, t: &V| {
            if t.at(prec::PATH).starts_with('(') { c.spill(t.clone(), "item") } else { t.clone() }
        };
        let line = match &place.base {
            Base::Slot(t, k @ (Key::Field(_) | Key::Raw(_))) => {
                let waits = v.eff != Eff::Const && t.at(prec::PATH).starts_with('(');
                if waits {
                    v = self.spill(v, "value");
                }
                let t = head(self, t);
                match k {
                    Key::Raw(k) => format!("{}[{k}] = {}", t.at(prec::PATH), v.s),
                    Key::Field(k) => format!("{}.{k} = {}", t.at(prec::PATH), v.s),
                    Key::Elem(_) => return,
                }
            }
            Base::Var(name) => format!("{name} = {}", v.s),
            Base::Slot(t, Key::Elem(i)) => format!("rt.set({}, {}, {})", t.s, i.s, v.s),
            Base::Cell(r) if nullable => format!("rt.store({}, {})", r.s, v.s),
            Base::Cell(r) => {
                let r = self.steady(r.clone(), "ref");
                format!("{0}.t[{0}.k] = {1}", r.at(prec::PATH), v.s)
            }
            Base::Temp(t) => format!("rt.assign({}, {})", t.s, v.s),
            Base::Parts(_) | Base::Ref(_) => return,
        };
        self.push(line);
    }

    /// A `&mut` to a place: the table itself, or a table that says where it is.
    fn mut_ref(&mut self, place: &Place, ty: &Ty) -> Result<V> {
        if self.e.is_table(ty) {
            return self.read_place(place, ty);
        }
        let nullable = self.e.is_nullable(ty);
        let slots = if nullable { place.slots } else { 0 };
        let mark = if slots > 0 { format!(", s = {slots}") } else { String::new() };
        let cell = |t: &str, k: String, eff: Eff| {
            V::new(format!("{{ t = {t}, k = {k}{mark} }}"), prec::LITERAL, eff.max(Eff::Read))
        };
        Ok(match &place.base {
            Base::Slot(t, Key::Field(k)) => cell(&t.s, quote(k), t.eff),
            Base::Slot(t, Key::Raw(k)) => cell(&t.s, k.clone(), t.eff),
            Base::Slot(t, Key::Elem(i)) => {
                let t = self.steady(t.clone(), "list");
                cell(&t.s, format!("rt.at({}, {})", t.s, i.s), Eff::Fail.max(i.eff))
            }
            Base::Cell(r) if slots > 0 => V::new(format!("rt.deeper({}, {slots})", r.s), prec::PATH, r.eff),
            Base::Cell(r) => r.clone(),
            Base::Ref(_) | Base::Parts(_) | Base::Temp(_) => {
                let v = self.read_place(place, ty)?;
                cell(&format!("{{ v = {} }}", v.s), "\"v\"".into(), v.eff)
            }
            // The scan finds each variable that needs a table, so this is a copy of a value.
            Base::Var(name) => cell(&format!("{{ v = {name} }}"), "\"v\"".into(), Eff::Read),
        })
    }

    fn local_place(&self, id: LocalId) -> Place {
        match &self.how[id] {
            How::Var(name) => Place::new(Base::Var(name.clone())),
            How::Boxed(name) => Place::new(Base::Slot(V::name(name.clone()), Key::Field("v".into()))),
            How::At(place) => place.clone(),
            How::None => Place::temp(V::nil()),
        }
    }

    fn place(&mut self, e: &Expr) -> Result<Place> {
        Ok(match &*e.kind {
            Kind::Local(id) => self.local_place(*id),
            Kind::Retype(inner) if self.e.prog().is_adt(&inner.ty, "Rc") => Place::temp(self.read(inner)?),
            Kind::Retype(inner) => self.place(inner)?,
            Kind::Deref(inner) => {
                if let Kind::Borrow(_, of) = &*inner.kind {
                    return self.place(of);
                }
                if let Kind::Local(id) = &*inner.kind
                    && let Base::Ref(to) = self.local_place(*id).base
                {
                    return Ok(*to);
                }
                let v = self.read(inner)?;
                if matches!(inner.ty, Ty::Ref(true, _)) && !self.e.is_table(&e.ty) {
                    Place::new(Base::Cell(v))
                } else {
                    Place::temp(v)
                }
            }
            Kind::Field(base, i) => {
                let of = self.place(base)?;
                if let Base::Parts(parts) = &of.base {
                    return Ok(parts[*i].clone());
                }
                let t = self.read_place(&of, &base.ty)?;
                let key = match &base.ty {
                    Ty::Adt(id, _) => self.e.field_name(*id, 0, *i),
                    _ => None,
                };
                let key = key.map_or_else(|| Key::Raw((i + 1).to_string()), Key::Field);
                Place { fresh: of.fresh, ..Place::new(Base::Slot(t, key)) }
            }
            Kind::Index(base, i) => {
                let both = self.in_order(2, &mut |c, n| if n == 0 { c.read(base) } else { c.value(i) })?;
                let [t, i] = <[V; 2]>::try_from(both).expect("two operands");
                let slots = self.e.is_nullable(&e.ty) as u32;
                Place { slots, ..Place::new(Base::Slot(t, Key::Elem(i))) }
            }
            Kind::IndexCall { base, index, of } => {
                let changes = of.id == self.e.prog().trait_fn("IndexMut", "index_mut");
                let this = Ty::reference(changes, base.ty.clone());
                let arg = Expr { ty: this, span: base.span, kind: Box::new(Kind::Borrow(changes, base.clone())) };
                let ret = Ty::reference(changes, e.ty.clone());
                let v = self.call(of, &[arg, index.clone()], &ret, true, e.span)?;
                if changes && !self.e.is_table(&e.ty) { Place::new(Base::Cell(v)) } else { Place::temp(v) }
            }
            Kind::Const(_) => Place::temp(self.rvalue(e, None)?),
            _ => Place { fresh: true, ..Place::temp(self.value(e)?) },
        })
    }

    /// The place with parts that can be written more than once.
    fn steady_place(&mut self, place: Place, ty: &Ty, writes: bool) -> Result<Place> {
        let (slots, fresh) = (place.slots, place.fresh);
        let base = match place.base {
            Base::Slot(t, Key::Elem(i)) => {
                let t = self.steady(t, "list");
                if self.e.is_table(ty) || !writes {
                    let v = self.read_place(&Place { slots, fresh, base: Base::Slot(t, Key::Elem(i)) }, ty)?;
                    let v = self.spill(v, "item");
                    return Ok(Place { fresh, ..Place::temp(v) });
                }
                let k = self.spill(V::call(format!("rt.at({}, {})", t.s, i.s)), "at");
                Base::Slot(t, Key::Raw(k.s))
            }
            Base::Slot(t, k) => Base::Slot(self.steady(t, "of"), k),
            Base::Cell(r) => Base::Cell(self.steady(r, "ref")),
            Base::Temp(v) => Base::Temp(self.steady(v, "value")),
            Base::Ref(inner) => {
                let Ty::Ref(_, to) = ty else { return Ok(Place { base: Base::Ref(inner), slots, fresh }) };
                Base::Ref(Box::new(self.steady_place(*inner, to, true)?))
            }
            base => base,
        };
        Ok(Place { base, slots, fresh })
    }

    // Expressions

    /// The value for a look, which may still belong to its place.
    fn read(&mut self, e: &Expr) -> Result<V> {
        if is_place(e) || matches!(&*e.kind, Kind::Retype(_) | Kind::Field(..)) {
            let place = self.place(e)?;
            let v = self.read_place(&place, &e.ty)?;
            return Ok(self.settled(e, v));
        }
        self.rvalue(e, None)
    }

    /// A variable that never changes can be read at any time.
    fn settled(&self, e: &Expr, mut v: V) -> V {
        if let Kind::Local(id) = &*e.kind
            && !self.locals[*id].mutable
            && !self.locals[*id].late
            && matches!(&self.how[*id], How::Var(_))
        {
            v.eff = Eff::Const;
        }
        v
    }

    /// The value for keeps.
    fn value(&mut self, e: &Expr) -> Result<V> {
        self.value_as(e, None)
    }

    fn value_as(&mut self, e: &Expr, name: Option<&str>) -> Result<V> {
        if is_place(e) || matches!(&*e.kind, Kind::Retype(_) | Kind::Field(..)) {
            if let Kind::Retype(inner) = &*e.kind
                && !is_place(inner)
                && !matches!(&*inner.kind, Kind::Const(_))
            {
                return self.value_as(inner, name);
            }
            let place = self.place(e)?;
            let v = self.read_place(&place, &e.ty)?;
            let v = self.settled(e, v);
            if !place.fresh && self.e.needs_copy(&e.ty) {
                return self.copy(v, &e.ty, e.span);
            }
            return Ok(v);
        }
        if let Kind::Const(_) = &*e.kind {
            let v = self.rvalue(e, None)?;
            if self.e.is_table(&e.ty) && (!self.e.is_copy(&e.ty) || self.e.needs_copy(&e.ty)) {
                return Ok(V::new(format!("rt.deep({})", v.s), prec::PATH, Eff::Read));
            }
            return Ok(v);
        }
        self.rvalue(e, name)
    }

    fn copy(&mut self, v: V, ty: &Ty, span: Span) -> Result<V> {
        let eff = v.eff.max(Eff::Read);
        if self.e.copies_flat(ty) {
            return Ok(V::new(format!("table.clone({})", v.s), prec::PATH, eff));
        }
        let f = self.e.clone_value(ty, span)?;
        Ok(V::new(format!("{}({})", f.at(prec::PATH), v.s), prec::PATH, eff))
    }

    /// The form of a value in a list, a map or a `Some`.
    fn slotted(&self, v: V, ty: &Ty) -> V {
        if !self.e.is_nullable(ty) {
            return v;
        }
        V::new(format!("rt.slot({})", v.s), prec::PATH, v.eff)
    }

    fn unslotted(&self, v: V, ty: &Ty) -> V {
        if !self.e.is_nullable(ty) {
            return v;
        }
        V::new(format!("rt.unslot({})", v.s), prec::PATH, v.eff)
    }

    fn literal(&self, lit: &Lit, ty: &Ty) -> V {
        match lit {
            Lit::Int(n) if matches!(ty, Ty::F32 | Ty::F64) => number(*n as f64),
            Lit::Int(n) => V::int(*n),
            Lit::Float(n) if *ty == Ty::F32 => number(*n as f32 as f64),
            Lit::Float(n) => number(*n),
            Lit::Bool(b) => V::literal(b.to_string()),
            Lit::Str(s) => V::literal(quote(s)),
        }
    }

    fn rvalue(&mut self, e: &Expr, name: Option<&str>) -> Result<V> {
        let span = e.span;
        Ok(match &*e.kind {
            Kind::Lit(lit) => self.literal(lit, &e.ty),
            Kind::Const(c) => self.e.constant(c, span)?,
            Kind::ConstParam(ty) => match ty {
                Ty::Const(n) => V::int(*n as i128),
                _ => bail!(span, "can't tell this constant's value"),
            },
            Kind::Fn(f) => self.e.fn_value(f, span)?,
            Kind::Ctor(adt, variant) => {
                let Ty::Fn(params, ret) = &e.ty else { return Ok(V::nil()) };
                let names: Vec<String> = (1..=params.len()).map(|i| format!("a{i}")).collect();
                let fields: Vec<(usize, V)> = names.iter().map(|n| V::name(n.clone())).enumerate().collect();
                let made = self.make(*adt, *variant, fields, ret);
                V::literal(format!("function({})\n\treturn {}\nend", names.join(", "), made.s))
            }
            Kind::Unary(op, of) => self.unary(*op, of, span)?,
            Kind::Binary(op, a, b) => self.binary(*op, a, b, &e.ty, name, span)?,
            Kind::Call(f, args) => self.call(f, args, &e.ty, true, span)?,
            Kind::CallValue(f, args) => {
                let mut all =
                    self.in_order(args.len() + 1, &mut |c, i| if i == 0 { c.read(f) } else { c.value(&args[i - 1]) })?;
                let f = all.remove(0);
                let args: Vec<String> = all.into_iter().map(|v| v.s).collect();
                V::call(format!("{}({})", f.at(prec::PATH), args.join(", ")))
            }
            Kind::Adt { adt, variant, fields, base } => {
                let types = self.field_types(*adt, *variant, &e.ty)?;
                let all = self.in_order(fields.len(), &mut |c, i| c.value(&fields[i].1))?;
                let mut made: Vec<(usize, V)> = fields.iter().map(|(i, _)| *i).zip(all).collect();
                if let Some(base) = base {
                    for (_, v) in &mut made {
                        if v.eff == Eff::Effect {
                            *v = self.spill(v.clone(), "value");
                        }
                    }
                    let of = self.place(base)?;
                    let of = self.steady_place(of, &base.ty, false)?;
                    let t = self.read_place(&of, &base.ty)?;
                    for (i, ty) in types.iter().enumerate() {
                        if made.iter().any(|(j, _)| *j == i) {
                            continue;
                        }
                        let key = self.e.field_name(*adt, *variant, i);
                        let key = key.map_or_else(|| Key::Raw((i + 1).to_string()), Key::Field);
                        let mut v = self.read_place(&Place::new(Base::Slot(t.clone(), key)), ty)?;
                        if !of.fresh && self.e.needs_copy(ty) {
                            v = self.copy(v, ty, span)?;
                        }
                        made.push((i, v));
                    }
                }
                self.make(*adt, *variant, made, &e.ty)
            }
            Kind::Tuple(all) if all.is_empty() => V::nil(),
            Kind::Tuple(all) => {
                let all = self.values(all)?;
                V { items: Some(all.clone().into()), ..table(&all) }
            }
            Kind::Array(all) => {
                let values = self.values(all)?;
                let slots: Vec<V> = values.into_iter().zip(all).map(|(v, e)| self.slotted(v, &e.ty)).collect();
                table(&slots)
            }
            Kind::Repeat(of, n) => {
                let Ty::Const(n) = n else { bail!(span, "can't tell this array's length") };
                let v = self.value(of)?;
                let v = self.slotted(v, &of.ty);
                if !self.e.is_table(&of.ty) {
                    return Ok(V::new(format!("table.create({n}, {})", v.s), prec::PATH, v.eff.max(Eff::Read)));
                }
                let clone = match &*of.kind {
                    Kind::Const(_) => V::name("rt.deep"),
                    _ if self.e.needs_copy(&of.ty) => self.e.clone_value(&of.ty, span)?,
                    _ => V::nil(),
                };
                V::new(format!("rt.filled({}, {n}, {})", v.s, clone.s), prec::PATH, v.eff.max(Eff::Read))
            }
            Kind::Borrow(m, of) => {
                if !m {
                    return self.read(of);
                }
                let place = self.place(of)?;
                self.mut_ref(&place, &of.ty)?
            }
            Kind::Unsize(of, from) => self.unsize(of, from, &e.ty, span)?,
            Kind::Closure { params, body, is_move } => self.closure(params, body, *is_move, &e.ty)?,
            Kind::Cast(of) => self.cast(of, &e.ty, span)?,
            Kind::Try { of, from } => self.try_value(of, from.as_ref(), name, span)?,
            Kind::Format(args, pieces) => self.format(args, pieces, span)?,
            Kind::Block(stmts, tail, None) => {
                self.pending += 1;
                let saved = self.enter();
                self.stmts(stmts)?;
                let v = match tail {
                    Some(tail) => self.value_as(tail, name)?,
                    None => V::nil(),
                };
                self.block = saved;
                self.pending -= 1;
                v
            }
            Kind::If(..) | Kind::Match(..) if self.is_simple(e) => self.choose(e, name)?,
            Kind::If(..) | Kind::Match(..) | Kind::Loop(..) | Kind::Block(..) => {
                if e.ty.is_unit() || e.ty == Ty::Never {
                    self.into(e, &Dest::Drop)?;
                    return Ok(V::nil());
                }
                let name = match name {
                    Some(name) => name.to_string(),
                    None => self.fresh("value"),
                };
                self.push(format!("local {name}"));
                self.into(e, &Dest::Into(name.clone()))?;
                V { owned: true, ..V::name(name) }
            }
            _ => {
                self.into(e, &Dest::Drop)?;
                V::nil()
            }
        })
    }

    fn field_types(&mut self, adt: usize, variant: usize, ty: &Ty) -> Result<Vec<Ty>> {
        let Ty::Adt(_, args) = ty else { return Ok(Vec::new()) };
        let def = &self.e.prog().adts[adt];
        let subst = Subst::new(&def.params, args);
        def.variants[variant].fields.iter().map(|(_, t)| self.e.norm(&subst.ty(t))).collect()
    }

    fn make(&mut self, adt: usize, variant: usize, fields: Vec<(usize, V)>, ty: &Ty) -> V {
        let prog = self.e.prog();
        let def = &prog.adts[adt];
        let v = &def.variants[variant];
        let Ty::Adt(_, args) = ty else { return V::nil() };
        if adt == prog.adt("Option") {
            return match fields.into_iter().next() {
                Some((_, v)) => self.slotted(v, &args[0]),
                None => V::nil(),
            };
        }
        if def.is_units() {
            return V::literal(self.e.unit_text(adt, variant));
        }
        let eff = fields.iter().map(|(_, v)| v.eff).max().unwrap_or(Eff::Const).max(Eff::Read);
        let mut parts = Vec::new();
        if def.kind == AdtKind::Enum {
            parts.push(format!("tag = {}", quote(&v.name)));
        }
        if v.ctor == Ctor::Tuple && def.kind == AdtKind::Struct {
            // Trailing `nil`s are the same as nothing.
            let mut all: Vec<String> = fields.into_iter().map(|(_, v)| v.s).collect();
            while all.last().is_some_and(|v| v == "nil") {
                all.pop();
            }
            parts.extend(all);
        } else {
            for (i, v) in fields {
                if v.s != "nil" {
                    let name = self.e.field_name(adt, variant, i).unwrap_or_default();
                    parts.push(format!("{name} = {}", v.s));
                }
            }
        }
        V::new(braces(&parts), prec::LITERAL, eff)
    }

    fn unary(&mut self, op: Un, of: &Expr, span: Span) -> Result<V> {
        let v = self.read(of)?;
        Ok(match (op, &of.ty) {
            (Un::Not, Ty::Bool) => negate(&v),
            (Un::Neg, Ty::Int(t)) => match v.num {
                Some(n) if -n <= t.exact_range().1 => V::int(-n),
                _ => V::new(format!("rt.neg_{}({})", t.name(), v.s), prec::PATH, v.eff.max(Eff::Fail)),
            },
            (Un::Neg, _) => V::new(format!("-{}", v.at(prec::POW)), prec::UNARY, v.eff),
            (Un::Not, Ty::Int(t)) if t.signed() => V::new(format!("-1 - {}", v.at(prec::MUL)), prec::ADD, v.eff),
            (Un::Not, Ty::Int(t)) => match t.small_bits() {
                Some(_) => V::new(format!("{} - {}", t.range().1, v.at(prec::MUL)), prec::ADD, v.eff),
                None => {
                    return Err(Diag::new(
                        span,
                        format!("Luau numbers can't hold what `!` gives for a `{}`", t.name()),
                    )
                    .help("use a `u32`, or clear bits with `x - (x & mask)`"));
                }
            },
            _ => bail!(span, "RattleLuau can't use this operator here"),
        })
    }

    fn binary(&mut self, op: BinOp, a: &Expr, b: &Expr, ty: &Ty, name: Option<&str>, span: Span) -> Result<V> {
        if matches!(op, BinOp::And | BinOp::Or) {
            let left = self.value(a)?;
            self.pending += 1;
            let (right, lines) = self.capture(|c| {
                c.indent += 1;
                let v = c.value(b);
                c.indent -= 1;
                v
            })?;
            self.pending -= 1;
            let (word, level) = if op == BinOp::And { ("and", prec::AND) } else { ("or", prec::OR) };
            if lines.is_empty() {
                let text = format!("{} {word} {}", left.at(level), right.at(level));
                return Ok(V::new(text, level, left.eff.max(right.eff)));
            }
            // The right side only runs if the left one doesn't settle it.
            let name = match name {
                Some(name) => name.to_string(),
                None => self.fresh("both"),
            };
            self.push(format!("local {name} = {}", left.s));
            let test = if op == BinOp::And { name.clone() } else { format!("not {name}") };
            self.push(format!("if {test} then"));
            self.out.extend(lines);
            self.indent += 1;
            self.push(format!("{name} = {}", right.s));
            self.indent -= 1;
            self.push("end");
            return Ok(V { owned: true, ..V::name(name) });
        }
        let both = self.in_order(2, &mut |c, i| c.read(if i == 0 { a } else { b }))?;
        let [left, right] = <[V; 2]>::try_from(both).expect("two operands");
        let compare = match op {
            BinOp::Eq => "==",
            BinOp::Ne => "~=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            _ => return self.arith(op, ty, left, right, span),
        };
        if a.ty == Ty::Bool && !matches!(op, BinOp::Eq | BinOp::Ne) {
            return Err(Diag::new(span, "RattleLuau can't order two `bool`s").help("write it with `!` and `&&`"));
        }
        let level = prec::COMPARE + 1;
        let text = format!("{} {compare} {}", left.at(level), right.at(level));
        Ok(V::new(text, prec::COMPARE, left.eff.max(right.eff)))
    }

    fn arith(&mut self, op: BinOp, ty: &Ty, mut a: V, mut b: V, span: Span) -> Result<V> {
        let eff = a.eff.max(b.eff);
        let infix = |sign: &str, level: u8, a: &V, b: &V| {
            V::new(format!("{} {sign} {}", a.at(level), b.at(level + 1)), level, eff)
        };
        let call = |f: String, a: &V, b: &V, eff: Eff| V::new(format!("{f}({}, {})", a.s, b.s), prec::PATH, eff);
        match ty {
            Ty::Int(t) => {
                if let (Some(x), Some(y)) = (a.num, b.num) {
                    let folded = match op {
                        BinOp::Add => x.checked_add(y),
                        BinOp::Sub => x.checked_sub(y),
                        BinOp::Mul => x.checked_mul(y),
                        BinOp::Div => x.checked_div(y),
                        BinOp::Rem => x.checked_rem(y),
                        _ => None,
                    };
                    let (lo, hi) = t.exact_range();
                    if let Some(n) = folded.filter(|n| *n >= lo && *n <= hi) {
                        return Ok(V::int(n));
                    }
                }
                let fails = eff.max(Eff::Fail);
                let name = t.name();
                Ok(match op {
                    BinOp::Add => call(format!("rt.add_{name}"), &a, &b, fails),
                    BinOp::Sub => call(format!("rt.sub_{name}"), &a, &b, fails),
                    BinOp::Mul => call(format!("rt.mul_{name}"), &a, &b, fails),
                    BinOp::Div | BinOp::Rem if !t.signed() => {
                        let (sign, f) = if op == BinOp::Div { ("//", "rt.div") } else { ("%", "rt.rem") };
                        if b.num.is_some_and(|n| n > 0) {
                            infix(sign, prec::MUL, &a, &b)
                        } else {
                            call(f.into(), &a, &b, fails)
                        }
                    }
                    BinOp::Div => call(format!("rt.div_{name}"), &a, &b, fails),
                    BinOp::Rem => call(format!("rt.rem_{name}"), &a, &b, fails),
                    BinOp::Shl => call(format!("rt.shl_{name}"), &a, &b, fails),
                    BinOp::Shr => call(format!("rt.shr_{name}"), &a, &b, fails),
                    _ => {
                        let f = match op {
                            BinOp::BitAnd => "bit32.band",
                            BinOp::BitOr => "bit32.bor",
                            _ => "bit32.bxor",
                        };
                        match t.small_bits() {
                            None => V::new(
                                format!("rt.bits_wide({f}, {}, {}, {})", a.s, b.s, t.signed()),
                                prec::PATH,
                                fails,
                            ),
                            Some(_) if !t.signed() => call(f.into(), &a, &b, eff),
                            Some(bits) => {
                                // `bit32` reads a negative number as its two's complement.
                                let whole = |v: &V| {
                                    if v.num.is_some_and(|n| n >= 0) {
                                        v.s.clone()
                                    } else {
                                        format!("{} % 4294967296", v.at(prec::MUL))
                                    }
                                };
                                let text = format!("rt.wrap({f}({}, {}), {bits}, true)", whole(&a), whole(&b));
                                V::new(text, prec::PATH, eff)
                            }
                        }
                    }
                })
            }
            Ty::F32 | Ty::F64 => {
                let v = match op {
                    BinOp::Add => infix("+", prec::ADD, &a, &b),
                    BinOp::Sub => infix("-", prec::ADD, &a, &b),
                    BinOp::Mul => infix("*", prec::MUL, &a, &b),
                    BinOp::Div => infix("/", prec::MUL, &a, &b),
                    _ => call("math.fmod".into(), &a, &b, eff),
                };
                Ok(if *ty == Ty::F32 { V::new(format!("rt.f32({})", v.s), prec::PATH, eff) } else { v })
            }
            Ty::Bool => {
                if eff >= Eff::Fail && op != BinOp::BitXor {
                    // Both sides always run.
                    a = self.spill(a, "left");
                    b = self.spill(b, "right");
                }
                let pair =
                    |word: &str, level: u8| V::new(format!("{} {word} {}", a.at(level), b.at(level)), level, eff);
                Ok(match op {
                    BinOp::BitAnd => pair("and", prec::AND),
                    BinOp::BitOr => pair("or", prec::OR),
                    _ => infix("~=", prec::COMPARE, &a, &b),
                })
            }
            _ => bail!(span, "RattleLuau can't use this operator here"),
        }
    }

    fn cast(&mut self, of: &Expr, to: &Ty, span: Span) -> Result<V> {
        let v = self.read(of)?;
        let call = |s: String, eff: Eff| V::new(s, prec::PATH, v.eff.max(eff));
        let unsized_ok = |t: &IntTy| t.small_bits().is_none() && !t.signed();
        Ok(match (&of.ty, to) {
            (from, to) if from == to => v,
            (Ty::Int(from), Ty::Int(to)) => {
                let ((a, b), (lo, hi)) = (from.range(), to.range());
                if let Some(n) = v.num.filter(|n| *n >= lo && *n <= hi) {
                    return Ok(V::int(n));
                }
                match to.small_bits() {
                    _ if a >= lo && b <= hi => v,
                    Some(bits) => call(format!("rt.wrap({}, {bits}, {})", v.s, to.signed()), Eff::Read),
                    None if unsized_ok(to) => call(format!("rt.exact_unsigned({})", v.s), Eff::Fail),
                    None => v,
                }
            }
            (Ty::Int(_) | Ty::F64, Ty::F32) => call(format!("rt.f32({})", v.s), Eff::Const),
            (Ty::Int(_) | Ty::F32, Ty::F64) => v,
            (Ty::F32 | Ty::F64, Ty::Int(t)) => {
                let (lo, hi) = t.range();
                if t.small_bits().is_some() {
                    call(format!("rt.to_int({}, {lo}, {hi})", v.s), Eff::Const)
                } else {
                    call(format!("rt.to_wide({}, {})", v.s, t.signed()), Eff::Fail)
                }
            }
            (Ty::Bool, Ty::Int(_)) => V::new(format!("(if {} then 1 else 0)", v.s), prec::PATH, v.eff),
            (Ty::Char, Ty::Int(t)) => {
                let code = format!("utf8.codepoint({})", v.s);
                match t.small_bits() {
                    Some(bits) if bits < 32 => call(format!("rt.wrap(({code}), {bits}, {})", t.signed()), Eff::Const),
                    _ => call(format!("({code})"), Eff::Const),
                }
            }
            (Ty::Int(IntTy::U8), Ty::Char) => call(format!("utf8.char({})", v.s), Eff::Const),
            (Ty::Adt(id, _), Ty::Int(t)) => {
                let def = &self.e.prog().adts[*id];
                let (lo, hi) = t.range();
                let mut parts = Vec::new();
                for variant in &def.variants {
                    let mut n = variant.discriminant as i128;
                    if n < lo || n > hi {
                        n = n.rem_euclid(1 << t.bits());
                        n = if n > hi { n - (1 << t.bits()) } else { n };
                    }
                    parts.push(format!("{} = {n}", safe(&variant.name)));
                }
                call(format!("({})[{}]", braces(&parts), v.s), Eff::Const)
            }
            _ => bail!(span, "RattleLuau can't do this cast"),
        })
    }

    fn unsize(&mut self, of: &Expr, from: &Ty, to: &Ty, span: Span) -> Result<V> {
        let dynamic = match to {
            Ty::Ref(_, d) => (**d).clone(),
            Ty::Adt(_, args) => args[0].clone(),
            _ => bail!(span, "RattleLuau can't make this trait object"),
        };
        let v = self.value(of)?;
        let vtable = self.e.vtable(from, &dynamic, span)?;
        let this = if self.e.is_table(from) || matches!(of.ty, Ty::Ref(true, _)) {
            v.s
        } else {
            format!("{{ t = {{ v = {} }}, k = \"v\" }}", v.s)
        };
        Ok(V::new(format!("{{ self = {this}, vt = vtables.{vtable} }}"), prec::LITERAL, v.eff.max(Eff::Read)))
    }

    /// Puts a value in a function's own variable, if the function takes it with it.
    fn snapshots(&mut self, params: &[Pat], body: &Expr) -> Result<Vec<(LocalId, How)>> {
        let mut own = Vec::new();
        params.iter().for_each(|p| binds_in(p, &mut own));
        let mut used = Vec::new();
        locals_in(&mut body.clone(), &mut own, &mut used);
        let mut saved = Vec::new();
        for id in used {
            if own.contains(&id) || matches!(self.how[id], How::None) {
                continue;
            }
            let ty = self.locals[id].ty.clone();
            let changes = self.facts.assigned[id] || (self.e.needs_copy(&ty) && self.locals[id].mutable);
            if !changes || matches!(&self.how[id], How::At(p) if matches!(p.base, Base::Ref(_))) {
                continue;
            }
            if self.facts.only_in[id] == Some(body.span) && matches!(self.how[id], How::Var(_) | How::Boxed(_)) {
                continue;
            }
            let place = self.local_place(id);
            let mut v = self.read_place(&place, &ty)?;
            if self.e.needs_copy(&ty) {
                v = self.copy(v, &ty, body.span)?;
            }
            let name = self.declare(id);
            let how = if self.facts.boxed[id] {
                self.push(format!("local {name} = {{ v = {} }}", v.s));
                How::Boxed(name)
            } else {
                self.push(format!("local {name} = {}", v.s));
                How::Var(name)
            };
            saved.push((id, std::mem::replace(&mut self.how[id], how)));
        }
        Ok(saved)
    }

    fn closure(&mut self, params: &[Pat], body: &Expr, is_move: bool, ty: &Ty) -> Result<V> {
        let Ty::Fn(_, ret) = ty else { bail!(body.span, "this closure has no type") };
        let saved_how = if is_move { self.snapshots(params, body)? } else { Vec::new() };
        let ret = std::mem::replace(&mut self.ret, (**ret).clone());
        let loops = std::mem::take(&mut self.loops);
        let (indent, dead) = (std::mem::replace(&mut self.indent, 1), std::mem::take(&mut self.dead));
        let (mark, block) = (self.names.len(), self.enter());
        let pending = std::mem::take(&mut self.pending);
        let result = self.capture(|c| {
            let names = c.params(params, false)?;
            let output = c.ret.clone();
            c.tail(body, &output)?;
            Ok(names)
        });
        self.pending = pending;
        self.names.truncate(mark);
        (self.indent, self.dead, self.block) = (indent, dead, block);
        self.loops = loops;
        self.ret = ret;
        for (id, how) in saved_how {
            self.how[id] = how;
        }
        let (names, lines) = result?;
        let lines = tidy(lines);
        let mut text = format!("function({})\n{}end", names.join(", "), render(&lines, 0));
        if lines.is_empty() {
            text = format!("function({}) end", names.join(", "));
        }
        Ok(V::new(text, prec::LITERAL, Eff::Const))
    }

    fn try_value(&mut self, of: &Expr, from: Option<&FnRef>, name: Option<&str>, span: Span) -> Result<V> {
        let v = self.value(of)?;
        let Ty::Adt(_, args) = &of.ty else { bail!(span, "`?` needs an `Option` or a `Result`") };
        let hold = |c: &mut Self, v: V, name: Option<&str>, hint: &str| match name {
            Some(name) => {
                c.push(format!("local {name} = {}", v.s));
                V { owned: true, ..V::name(name) }
            }
            None if v.repeats() => v,
            None => c.spill(v, hint),
        };
        let Some(from) = from else {
            let name = name.filter(|_| !self.e.is_nullable(&args[0]));
            let v = hold(self, v, name, "value");
            self.push(format!("if {} == nil then", v.at(prec::COMPARE + 1)));
            self.indent += 1;
            self.push("return nil");
            self.indent -= 1;
            self.push("end");
            return Ok(self.unslotted(v, &args[0]));
        };
        let v = hold(self, v, None, "result");
        self.push(format!("if {}.tag == \"Err\" then", v.at(prec::PATH)));
        self.indent += 1;
        if from.args[0] == from.args[1] {
            self.push(format!("return {}", v.s));
        } else {
            let error = V::new(format!("{}._0", v.at(prec::PATH)), prec::PATH, Eff::Read);
            let error = self.call_with(from, vec![error], &from.args[0], true, span)?;
            self.push(format!("return {{ tag = \"Err\", _0 = {} }}", error.s));
        }
        self.indent -= 1;
        self.push("end");
        if args[0].is_unit() {
            return Ok(V::nil());
        }
        Ok(V::new(format!("{}._0", v.at(prec::PATH)), prec::PATH, Eff::Read))
    }

    // Text

    fn format(&mut self, args: &[Expr], pieces: &[Piece], span: Span) -> Result<V> {
        let mut all = self.in_order(args.len(), &mut |c, i| c.read(&args[i]))?;
        // Rust has every argument before it writes the first. That only shows if
        // one of them changes something that another one's text depends on.
        let used: Vec<usize> = pieces
            .iter()
            .filter_map(|p| match p {
                Piece::Arg { index, .. } => Some(*index),
                Piece::Text(_) => None,
            })
            .collect();
        let sorted = used.windows(2).all(|w| w[0] < w[1]) && used.len() == args.len();
        let plain = args.iter().all(|a| !self.e.is_table(a.ty.strip_refs()));
        if let Some(last) = all.iter().rposition(|v| v.eff == Eff::Effect)
            && args.len() > 1
            && !(sorted && plain)
        {
            for v in &mut all[..=last] {
                if v.eff != Eff::Const {
                    *v = self.spill(v.clone(), "value");
                }
            }
        }
        for (i, v) in all.iter_mut().enumerate() {
            let times = pieces
                .iter()
                .map(|p| match p {
                    Piece::Arg { index, spec, .. } => {
                        let counted = [&spec.width, &spec.precision];
                        (*index == i) as usize
                            + counted.iter().filter(|c| matches!(c, Some(Count::Arg(j)) if *j == i)).count()
                    }
                    Piece::Text(_) => 0,
                })
                .sum::<usize>();
            if times > 1 && !v.repeats() || v.s.starts_with('{') {
                *v = self.spill(v.clone(), "value");
            }
        }
        let mut eff = all.iter().map(|v| v.eff).max().unwrap_or(Eff::Const);
        let mut shown: Vec<std::result::Result<String, (V, bool)>> = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Text(text) => shown.push(Ok(text.clone())),
                Piece::Arg { index, spec, show } => {
                    let v = self.show(&all[*index], spec, show, &all, span)?;
                    eff = eff.max(v.0.eff);
                    shown.push(Err(v));
                }
            }
        }
        let only: Vec<_> = shown.iter().filter(|p| !matches!(p, Ok(t) if t.is_empty())).collect();
        match only[..] {
            [] => return Ok(V::literal("\"\"")),
            [Ok(text)] => return Ok(V::literal(quote(text))),
            [Err((v, true))] => return Ok(V { eff, ..v.clone() }),
            _ => {}
        }
        let mut out = String::from("`");
        for part in &shown {
            match part {
                Ok(text) => escape(text, '`', &mut out),
                Err((v, _)) => {
                    out.push('{');
                    out.push_str(&v.s);
                    out.push('}');
                }
            }
        }
        out.push('`');
        Ok(V::new(out, prec::LITERAL, eff))
    }

    /// A value as text. The flag says that it is a string by itself.
    fn show(&mut self, v: &V, spec: &Spec, show: &FnRef, all: &[V], span: Span) -> Result<(V, bool)> {
        let prog = self.e.prog();
        let mut ty = self.e.norm(&show.args[0])?;
        while let Ty::Ref(m, to) = &ty {
            if *m && !self.e.is_table(to) {
                break;
            }
            ty = (**to).clone();
        }
        let name = match prog.fns[show.id].parent {
            Parent::Trait(tr) => &*prog.traits[tr].name,
            _ => "",
        };
        let text = matches!(ty, Ty::Str | Ty::Char) || prog.is_adt(&ty, "String");
        let call = |s: String| V::new(s, prec::PATH, v.eff.max(Eff::Read));
        let bare = Spec { precision: None, ..spec.clone() } == Spec::default();
        if bare {
            let single = if ty == Ty::F32 { "true" } else { "" };
            match (name, &ty, &spec.precision) {
                ("Display", _, None) if text => return Ok((v.clone(), true)),
                ("Display" | "Debug", Ty::Int(_) | Ty::Bool, _) => return Ok((v.clone(), false)),
                ("Debug", Ty::Char, None) => return Ok((call(format!("rt.quote({}, \"'\")", v.s)), true)),
                ("Debug", _, None) if text => return Ok((call(format!("rt.quote({}, '\"')", v.s)), true)),
                ("Display" | "Debug", Ty::Adt(id, _), None) if prog.adts[*id].native && prog.adts[*id].is_units() => {
                    return Ok((call(format!("{}.Name", v.at(prec::PATH))), true));
                }
                ("Display" | "Debug", Ty::Adt(id, _), None)
                    if prog.adts[*id].native || matches!(prog.adts[*id].kind, AdtKind::Class(_)) =>
                {
                    return Ok((v.clone(), false));
                }
                ("Display", Ty::F64, None) => return Ok((call(format!("rt.float({})", v.s)), true)),
                ("Display", Ty::F32, None) => return Ok((call(format!("rt.float({}, false, {single})", v.s)), true)),
                ("Debug", Ty::F64, None) => return Ok((call(format!("rt.float({}, true)", v.s)), true)),
                ("Debug", Ty::F32, None) => return Ok((call(format!("rt.float({}, true, {single})", v.s)), true)),
                ("Display" | "Debug", Ty::F32 | Ty::F64, Some(Count::Is(n))) if *n <= 99 => {
                    return Ok((call(format!("rt.fixed({}, {n})", v.s)), true));
                }
                _ => {}
            }
        }
        let f = self.e.fn_value(show, span)?;
        let count = |c: &Count| match c {
            Count::Is(n) => n.to_string(),
            Count::Arg(i) => all[*i].s.clone(),
        };
        let mut parts = Vec::new();
        if let Some(fill) = spec.fill {
            parts.push(format!("fill = {}", quote(&fill.to_string())));
        }
        if let Some(align) = spec.align {
            parts.push(format!("align = \"{align}\""));
        }
        for (on, name) in [(spec.plus, "plus"), (spec.alt, "alt"), (spec.zero, "zero")] {
            if on {
                parts.push(format!("{name} = true"));
            }
        }
        if let Some(width) = &spec.width {
            parts.push(format!("width = {}", count(width)));
        }
        if let Some(precision) = &spec.precision {
            parts.push(format!("precision = {}", count(precision)));
        }
        let spec = if parts.is_empty() { String::new() } else { format!(", {}", braces(&parts)) };
        Ok((V::new(format!("rt.show({}, {}{spec})", v.s, f.s), prec::PATH, v.eff.max(Eff::Fail)), true))
    }

    // Calls

    fn call(&mut self, f: &FnRef, args: &[Expr], ty: &Ty, used: bool, span: Span) -> Result<V> {
        if let Target::Fn(g) = self.e.resolve(f, span)?
            && let Some(parts) = self.e.template(g.id)
            && let [kind, new, result] = &parts[..]
            && kind == "set"
        {
            return self.update(&g, new, result, args, ty, used, span);
        }
        let all = self.values(args)?;
        self.call_with(f, all, ty, used, span)
    }

    fn call_with(&mut self, f: &FnRef, mut all: Vec<V>, ty: &Ty, used: bool, span: Span) -> Result<V> {
        match self.e.resolve(f, span)? {
            Target::Same => Ok(all.remove(0)),
            Target::Dyn(name) => {
                if !all[0].repeats() {
                    for v in &mut all {
                        *v = self.spill(v.clone(), "object");
                    }
                }
                let object = all.remove(0);
                let mut text = format!("{0}.vt.{name}({0}.self", object.at(prec::PATH));
                for v in all {
                    text.push_str(", ");
                    text.push_str(&v.s);
                }
                Ok(V::call(text + ")"))
            }
            Target::Fn(g) => match self.e.template(g.id) {
                Some(parts) => self.expand(&g, &parts[0], all, ty, used, span),
                None => {
                    let name = self.e.instance(&g, span)?;
                    let args: Vec<String> = all.into_iter().map(|v| v.s).collect();
                    Ok(V::call(format!("{name}({})", args.join(", "))))
                }
            },
        }
    }

    /// Whether values of the type can't be changed by anything.
    fn is_fixed(&self, ty: &Ty) -> bool {
        match ty {
            Ty::Int(_) | Ty::F32 | Ty::F64 | Ty::Bool | Ty::Char | Ty::Str => true,
            Ty::Adt(id, _) => {
                let def = &self.e.prog().adts[*id];
                def.native && (def.is_units() || data::is_fixed(&def.name)) || self.e.prog().is_adt(ty, "String")
            }
            _ => false,
        }
    }

    /// The generic parameters that a template can name.
    fn template_scope(&mut self, g: &FnRef) -> Result<Vec<(String, Ty)>> {
        let prog = self.e.prog();
        let sig = prog.sig(g.id)?;
        let mut out: Vec<(String, Ty)> =
            sig.params.iter().map(|p| p.name.to_string()).zip(g.args.iter().cloned()).collect();
        if let Parent::Impl(id) = prog.fns[g.id].parent {
            let imp = &prog.impls[id];
            out.push(("Self".into(), self.e.norm(&Subst::new(&imp.params, &g.args).ty(&imp.self_ty))?));
        }
        Ok(out)
    }

    fn inputs(&mut self, g: &FnRef) -> Result<Vec<Ty>> {
        let sig = self.e.prog().sig(g.id)?;
        let subst = Subst::new(&sig.params, &g.args);
        sig.inputs.iter().map(|t| self.e.norm(&subst.ty(t))).collect()
    }

    fn param_names(&self, g: &FnRef) -> Vec<String> {
        let decl = &self.e.prog().fns[g.id].decl;
        decl.params
            .iter()
            .map(|(p, _)| match &p.kind {
                crate::ast::PatKind::Bind { name, .. } => name.to_string(),
                crate::ast::PatKind::Path(p) => p.segs[0].name.to_string(),
                _ => String::new(),
            })
            .collect()
    }

    fn expand(&mut self, g: &FnRef, text: &str, mut all: Vec<V>, ty: &Ty, used: bool, span: Span) -> Result<V> {
        if let Some(class) = text.strip_prefix("@service ") {
            return Ok(V::name(self.e.service(class)));
        }
        let text = match text.strip_prefix("@client ") {
            Some(text) => {
                self.e.client_only(g, span);
                text
            }
            None => text,
        };
        let (text, slot) = match text.strip_prefix("@slot ") {
            Some(text) => (text, true),
            None => (text, false),
        };
        let (text, rounds) = match text.strip_prefix("$round(").and_then(|t| t.strip_suffix(')')) {
            Some(text) => (text, *ty == Ty::F32),
            None => (text, false),
        };
        let parts = parse_template(text, self.e.prog().fns[g.id].decl.span)?;
        let names = self.param_names(g);
        let inputs = self.inputs(g)?;
        let index = |name: &str| names.iter().position(|n| n == name);
        // Which arguments the text names, in order.
        let mut order = Vec::new();
        for part in &parts {
            match part {
                Part::Arg(name, _) => order.extend(index(name)),
                Part::Fill(_, args) => order.extend(args.iter().filter_map(|a| index(a))),
                Part::Text(_) => {}
            }
        }
        for (i, v) in all.iter().enumerate() {
            if !order.contains(&i) && v.eff == Eff::Effect {
                let v = v.clone();
                self.discard(v);
            }
        }
        let plain: String = parts
            .iter()
            .map(|p| match p {
                Part::Text(t) => t.as_str(),
                _ => "",
            })
            .collect();
        let lazy = [" and ", " or ", "if ", "function("].iter().any(|w| plain.contains(w));
        let sorted = order.windows(2).all(|w| w[0] < w[1]);
        let risky = order.iter().collect::<HashSet<_>>().into_iter().filter(|i| all[**i].eff >= Eff::Fail).count();
        let mut last = None;
        for (i, v) in all.iter().enumerate() {
            let times = order.iter().filter(|j| **j == i).count();
            if times == 0 {
                continue;
            }
            let again = times > 1 && !v.repeats();
            if again || (v.eff >= Eff::Fail && ((lazy && times > 0) || (!sorted && risky > 1))) {
                last = Some(i);
            }
        }
        if let Some(last) = last {
            for i in 0..=last {
                if order.contains(&i) && (all[i].eff != Eff::Const || !all[i].repeats()) {
                    all[i] = self.spill(all[i].clone(), &names[i]);
                }
            }
        }
        let scope = self.template_scope(g)?;
        let out = self.fill(&parts, &names, &inputs, &all, &scope, ty, span)?;
        // One argument as it is.
        if let [Part::Arg(name, Mode::Plain)] = &parts[..]
            && let Some(i) = index(name)
        {
            return Ok(V { owned: false, ..all[i].clone() });
        }
        if ty.is_unit() {
            if !out.trim().is_empty() {
                self.push(out);
            }
            return Ok(V::nil());
        }
        let in_std = {
            let prog = self.e.prog();
            prog.mods[prog.fns[g.id].module].root == prog.root("std")
        };
        // Roblox's own values, such as `Vector3`, never change.
        let makes_value =
            matches!(ty, Ty::Adt(..)) && self.is_fixed(ty) && inputs.iter().all(|t| self.is_fixed(t.strip_refs()));
        let most = order.iter().map(|i| all[*i].eff).max().unwrap_or(Eff::Const);
        let calm =
            |t: &Ty| !t.any(&mut |t| matches!(t, Ty::Ref(true, _) | Ty::Fn(..)) || self.e.prog().is_adt(t, "Iter"));
        let eff = if *ty == Ty::Never {
            Eff::Effect
        } else if is_pure(&plain) {
            most.max(if plain.contains(['.', '[', '#', '{']) { Eff::Read } else { Eff::Const })
        } else if makes_value {
            most.max(Eff::Read)
        } else if in_std && inputs.iter().all(calm) {
            most.max(Eff::Fail)
        } else {
            Eff::Effect
        };
        let mut v = V::new(out.clone(), precedence(&out), eff);
        if rounds {
            v = V::new(format!("rt.f32({})", v.s), prec::PATH, eff);
        }
        if slot {
            v = self.unslotted(v, ty);
        }
        let _ = used;
        Ok(v)
    }

    #[allow(clippy::too_many_arguments)]
    fn fill(
        &mut self,
        parts: &[Part],
        names: &[String],
        inputs: &[Ty],
        all: &[V],
        scope: &[(String, Ty)],
        ret: &Ty,
        span: Span,
    ) -> Result<String> {
        let find = |name: &str| -> Result<Ty> {
            match scope.iter().find(|(n, _)| n == name) {
                Some((_, ty)) => Ok(ty.clone()),
                None => Err(Diag::new(span, format!("this `luau!` template names `${name}`, which isn't a parameter"))),
            }
        };
        let mut out = String::new();
        for (n, part) in parts.iter().enumerate() {
            match part {
                Part::Text(text) => out.push_str(text),
                Part::Arg(name, mode) => {
                    let Some(i) = names.iter().position(|p| p == name) else {
                        match find(name)? {
                            Ty::Const(n) => out.push_str(&n.to_string()),
                            _ => bail!(span, "this `luau!` template uses the type `{name}` as a value"),
                        }
                        continue;
                    };
                    let v = match (mode, &inputs[i]) {
                        (Mode::Plain, _) => all[i].clone(),
                        (mode, Ty::Fn(params, to)) => self.slot_fn(all[i].clone(), params, to, *mode == Mode::Slot),
                        (_, ty) => self.slotted(all[i].clone(), ty),
                    };
                    let before = out.trim_end().chars().last();
                    let after = match parts.get(n + 1) {
                        Some(Part::Text(t)) => t.trim_start().chars().next(),
                        Some(_) => Some('?'),
                        None => None,
                    };
                    let direct = match parts.get(n + 1) {
                        Some(Part::Text(t)) => t.chars().next(),
                        _ => None,
                    };
                    let open = matches!(before, None | Some('(' | '[' | '{' | ',' | '='))
                        && !out.trim_end().ends_with("==")
                        && !out.trim_end().ends_with("~=")
                        && !out.trim_end().ends_with("<=")
                        && !out.trim_end().ends_with(">=");
                    let shut = matches!(after, None | Some(')' | ']' | '}' | ','));
                    let min = if matches!(direct, Some('.' | '[' | ':' | '(')) {
                        prec::PATH
                    } else if open && shut {
                        prec::IF
                    } else {
                        prec::LITERAL
                    };
                    out.push_str(&v.at(min));
                }
                Part::Fill(name, args) => {
                    let text = self.fill_one(name, args, names, all, inputs, &find, ret, span)?;
                    if text.is_empty() {
                        out.truncate(out.trim_end_matches(", ").len());
                    }
                    out.push_str(&text);
                }
            }
        }
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    fn fill_one(
        &mut self,
        name: &str,
        args: &[String],
        names: &[String],
        all: &[V],
        inputs: &[Ty],
        find: &dyn Fn(&str) -> Result<Ty>,
        ret: &Ty,
        span: Span,
    ) -> Result<String> {
        let prog = self.e.prog();
        let value = |name: &str| names.iter().position(|n| n == name).map(|i| (all[i].clone(), inputs[i].clone()));
        let bad = || Diag::new(span, format!("this `luau!` template uses `${name}(..)` wrongly"));
        let to = |ty: &Ty| match ty {
            Ty::Ref(_, to) => (**to).clone(),
            ty => ty.clone(),
        };
        Ok(match name {
            "fn" => {
                let (tr, f) = args[0].split_once("::").ok_or_else(bad)?;
                let f = FnRef { id: prog.trait_fn(tr, f), args: vec![find(&args[1])?] };
                self.e.fn_value(&f, span)?.s
            }
            "clone" => self.e.clone_value(&find(&args[0])?, span)?.s,
            "nullable" => self.e.is_nullable(&find(&args[0])?).to_string(),
            "simple" => args[if self.e.is_simple_key(&find(&args[0])?) { 1 } else { 2 }].clone(),
            "bits" => match find(&args[0])? {
                Ty::Int(t) => t.bits().to_string(),
                _ => return Err(bad()),
            },
            "ref" => {
                let ((t, _), (k, _)) = (value(&args[0]).ok_or_else(bad)?, value(&args[1]).ok_or_else(bad)?);
                let of = to(ret);
                let slots = self.e.is_nullable(&of) as u32;
                self.mut_ref(&Place { slots, ..Place::new(Base::Slot(t, Key::Raw(k.s))) }, &of)?.s
            }
            "field" => {
                let (t, _) = value(&args[0]).ok_or_else(bad)?;
                self.mut_ref(&Place::new(Base::Slot(t, Key::Field(args[1].clone()))), &to(ret))?.s
            }
            "detach" => {
                let (v, ty) = value(&args[0]).ok_or_else(bad)?;
                let of = to(&ty);
                if self.e.is_table(&of) {
                    format!("table.clone({})", v.s)
                } else {
                    self.read_place(&Place::new(Base::Cell(v)), &of)?.s
                }
            }
            "ptr_eq" => {
                let ((a, _), (b, _)) = (value(&args[0]).ok_or_else(bad)?, value(&args[1]).ok_or_else(bad)?);
                match find(&args[2])? {
                    Ty::Dyn(..) => format!("{}.self == {}.self", a.at(prec::PATH), b.at(prec::PATH)),
                    ty if self.e.is_table(&ty) => format!("{} == {}", a.at(prec::LITERAL), b.at(prec::LITERAL)),
                    ty => {
                        return Err(Diag::new(
                            span,
                            format!("RattleLuau can't tell two `Rc<{}>`s apart", prog.show(&ty)),
                        )
                        .help("Luau has no pointers to plain values: put it in a struct"));
                    }
                }
            }
            "class" => {
                let ty = find(&args[0])?;
                match &ty {
                    Ty::Adt(id, _) if matches!(prog.adts[*id].kind, AdtKind::Class(_)) => quote(&prog.adts[*id].name),
                    _ => bail!(span, "`{}` isn't a Roblox class", prog.show(&ty)),
                }
            }
            "reader" => {
                let (ty, to) = (find(&args[0])?, To::parse(&args[1]).ok_or_else(bad)?);
                self.e.check_data(&ty, to, span)?;
                if !to.spreads() && self.e.is_nullable(&ty) && !matches!(&ty, Ty::Adt(id, _) if prog.adts[*id].native) {
                    return Err(Diag::new(span, format!("`{}` can't be told from a missing value", prog.show(&ty)))
                        .help("ask for the type inside: the call gives `None` if there is nothing"));
                }
                self.e.reader(&ty)?
            }
            // How many arguments a tuple goes as.
            "count" => match find(&args[0])? {
                Ty::Tuple(all) if !all.is_empty() => all.len().to_string(),
                _ => "nil".into(),
            },
            "writer" => {
                let (ty, to) = (find(&args[0])?, To::parse(&args[1]).ok_or_else(bad)?);
                self.e.check_data(&ty, to, span)?;
                self.e.writer(&ty)?.unwrap_or_else(|| "nil".into())
            }
            "send" => {
                let (v, _) = value(&args[0]).ok_or_else(bad)?;
                let (ty, to) = (find(&args[1])?, To::parse(&args[2]).ok_or_else(bad)?);
                self.e.check_data(&ty, to, span)?;
                match (&ty, to) {
                    (Ty::Tuple(all), to) if to.spreads() => {
                        let writers = all.iter().map(|t| self.e.writer(t)).collect::<Result<Vec<_>>>()?;
                        let parts: Vec<String> = match &v.items {
                            Some(items) if table(items).s == v.s => items.iter().map(|v| v.s.clone()).collect(),
                            _ if all.is_empty() => Vec::new(),
                            _ if v.repeats() => (1..=all.len()).map(|i| format!("{}[{i}]", v.at(prec::PATH))).collect(),
                            _ => {
                                let whole = self.e.writer(&ty)?.map_or(v.s.clone(), |w| format!("{w}({})", v.s));
                                return Ok(format!("table.unpack({whole}, 1, {})", all.len()));
                            }
                        };
                        let write =
                            |(text, w): (String, Option<String>)| w.map_or(text.clone(), |w| format!("{w}({text})"));
                        parts.into_iter().zip(writers).map(write).collect::<Vec<_>>().join(", ")
                    }
                    _ => match self.e.writer(&ty)? {
                        Some(write) => format!("{write}({})", v.s),
                        None => v.at(prec::OR),
                    },
                }
            }
            _ => return Err(bad()),
        })
    }

    /// A function that takes, and maybe gives, values as a container holds them.
    fn slot_fn(&mut self, f: V, params: &[Ty], ret: &Ty, both: bool) -> V {
        let slots: Vec<bool> = params.iter().map(|t| self.e.is_nullable(t)).collect();
        let out = both && !ret.is_unit() && self.e.is_nullable(ret);
        if !out && !slots.contains(&true) {
            return f;
        }
        let f = if f.s.contains('\n') { self.spill(V { prec: 0, ..f }, "f") } else { f };
        let names: Vec<String> = (1..=params.len()).map(|i| format!("a{i}")).collect();
        let args: Vec<String> =
            names.iter().zip(slots).map(|(n, s)| if s { format!("rt.unslot({n})") } else { n.clone() }).collect();
        let call = format!("{}({})", f.at(prec::PATH), args.join(", "));
        let call = if out { format!("rt.slot({call})") } else { call };
        V::literal(format!("function({})\n\treturn {call}\nend", names.join(", ")))
    }

    /// A method that gives a new value to the place that `self` borrows.
    #[allow(clippy::too_many_arguments)]
    fn update(
        &mut self,
        g: &FnRef,
        new: &str,
        result: &str,
        args: &[Expr],
        ty: &Ty,
        used: bool,
        span: Span,
    ) -> Result<V> {
        let place = match &*args[0].kind {
            Kind::Borrow(true, of) => self.place(of)?,
            _ => {
                let to =
                    Expr { ty: args[0].ty.strip_refs().clone(), span, kind: Box::new(Kind::Deref(args[0].clone())) };
                self.place(&to)?
            }
        };
        let of = match &args[0].ty {
            Ty::Ref(_, to) => (**to).clone(),
            ty => ty.clone(),
        };
        let place = self.steady_place(place, &of, true)?;
        let mut all = vec![V::nil()];
        all.extend(self.values(&args[1..])?);
        for v in &mut all {
            if v.eff == Eff::Effect && !matches!(place.base, Base::Var(_)) {
                *v = self.spill(v.clone(), "value");
            }
        }
        all[0] = self.read_place(&place, &of)?;
        let names = self.param_names(g);
        let inputs = self.inputs(g)?;
        let scope = self.template_scope(g)?;
        let at = self.e.prog().fns[g.id].decl.span;
        let (new, result) = (parse_template(new, at)?, parse_template(result, at)?);
        let mut out = V::nil();
        if used && !result.is_empty() {
            let text = self.fill(&result, &names, &inputs, &all, &scope, ty, span)?;
            out = self.spill(V::new(text.clone(), precedence(&text), Eff::Read), "old");
        }
        let text = self.fill(&new, &names, &inputs, &all, &scope, ty, span)?;
        if let Base::Var(name) = &place.base
            && let Some(rest) = text.strip_prefix(&format!("{name} .. "))
        {
            self.push(format!("{name} ..= {rest}"));
            return Ok(out);
        }
        self.store(&place, &of, V::new(text.clone(), precedence(&text), Eff::Read));
        Ok(out)
    }

    // Blocks

    fn enter(&mut self) -> usize {
        self.blocks += 1;
        std::mem::replace(&mut self.block, self.blocks)
    }

    fn stmts(&mut self, stmts: &[Stmt]) -> Result<()> {
        for stmt in stmts {
            if self.dead {
                break;
            }
            match stmt {
                Stmt::Expr(e) => self.into(e, &Dest::Drop)?,
                Stmt::Let(pat, init, els) => self.let_stmt(pat, init.as_ref(), els.as_ref())?,
            }
        }
        Ok(())
    }

    fn let_stmt(&mut self, pat: &Pat, init: Option<&Expr>, els: Option<&Expr>) -> Result<()> {
        if let PatKind::Bind { local, by_ref: None, sub: None } = &pat.kind {
            let id = *local;
            let Some(init) = init else {
                let name = self.declare(id);
                if self.facts.boxed[id] {
                    self.push(format!("local {name} = {{ v = nil }}"));
                    self.how[id] = How::Boxed(name);
                } else {
                    self.push(format!("local {name}"));
                    self.how[id] = How::Var(name);
                }
                return Ok(());
            };
            if self.facts.uses[id] == 0 && !self.facts.boxed[id] {
                self.how[id] = How::At(Place::temp(V::nil()));
                return self.into(init, &Dest::Drop);
            }
            if let Kind::Borrow(true, of) = &*init.kind
                && self.facts.stands[id].is_some()
                && !self.facts.boxed[id]
            {
                let place = self.place(of)?;
                let place = self.steady_place(place, &of.ty, true)?;
                self.pin(&place);
                self.how[id] = How::At(Place::new(Base::Ref(Box::new(place))));
                return Ok(());
            }
            return self.bind_value(id, init);
        }
        if let PatKind::Wild = &pat.kind {
            return init.map_or(Ok(()), |init| self.into(init, &Dest::Drop));
        }
        let Some(init) = init else { return Ok(()) };
        let place = self.scrutinee(init, &[pat])?;
        let mut test = Test::default();
        self.test(pat, &place, &mut test)?;
        if let Some(els) = els {
            let cond = conj(&test.conds);
            if !test.conds.is_empty() {
                let branch = self.branch(Some(negate(&cond)), |c| {
                    c.into(els, &Dest::Drop)?;
                    Ok(V::nil())
                })?;
                self.chain(vec![branch]);
            }
        }
        self.materialize(test.binds)
    }

    fn bind_value(&mut self, id: LocalId, init: &Expr) -> Result<()> {
        // What comes in pieces needs its variable first, which can't then hide one it reads.
        let pieces = matches!(
            &*init.kind,
            Kind::If(..)
                | Kind::Match(..)
                | Kind::Loop(..)
                | Kind::Block(..)
                | Kind::Try { .. }
                | Kind::Retype(_)
                | Kind::Binary(BinOp::And | BinOp::Or, ..)
        );
        let name = match self.shadows(id) {
            Some(name) if !pieces => {
                let v = self.value(init)?;
                self.names.push(NameEntry { name: name.clone(), block: self.block, local: Some(id) });
                self.finish_bind(id, name, v);
                return Ok(());
            }
            _ => self.declare(id),
        };
        let hint = (!self.facts.boxed[id]).then_some(&*name);
        let v = self.value_as(init, hint)?;
        self.finish_bind(id, name, v);
        Ok(())
    }

    fn finish_bind(&mut self, id: LocalId, name: String, v: V) {
        if self.facts.boxed[id] {
            self.push(format!("local {name} = {{ v = {} }}", v.s));
            self.how[id] = How::Boxed(name);
            return;
        }
        if !(v.owned && v.s == name) {
            self.push(format!("local {name} = {}", v.s));
        }
        self.how[id] = How::Var(name);
    }

    fn into(&mut self, e: &Expr, dest: &Dest) -> Result<()> {
        if self.dead {
            return Ok(());
        }
        match &*e.kind {
            Kind::Block(stmts, tail, None) => {
                let saved = self.enter();
                self.stmts(stmts)?;
                if let Some(tail) = tail {
                    self.into(tail, dest)?;
                }
                self.block = saved;
            }
            Kind::Block(_, tail, Some(label)) => {
                let Some(tail) = tail else { return Ok(()) };
                self.repeat(*label, dest, "repeat".into(), "until true", |c| c.into(tail, dest))?;
            }
            Kind::If(cond, then, els) => self.if_into(cond, then, els.as_ref(), dest)?,
            Kind::Match(on, arms) => self.match_into(on, arms, dest)?,
            Kind::Loop(body, label) => {
                self.repeat(*label, dest, "while true do".into(), "end", |c| c.into(body, &Dest::Drop))?;
                if e.ty == Ty::Never {
                    self.dead = true;
                }
            }
            Kind::While(cond, body, label) => self.while_loop(cond, body, *label)?,
            Kind::For { .. } => self.for_loop(e)?,
            Kind::Break(label, value) => {
                let Some(at) = self.loops.iter().position(|l| l.label == *label) else { return Ok(()) };
                if let Some(value) = value {
                    let dest = self.loops[at].dest.clone();
                    self.into(value, &dest)?;
                }
                self.jump(at, false);
            }
            Kind::Continue(label) => {
                let Some(at) = self.loops.iter().position(|l| l.label == *label) else { return Ok(()) };
                self.jump(at, true);
            }
            Kind::Return(value) => {
                let unit = self.ret.is_unit() || self.ret == Ty::Never;
                if let Some(value) = value {
                    self.into(value, if unit { &Dest::Drop } else { &Dest::Return })?;
                }
                if !self.dead {
                    self.push(if unit { "return" } else { "return nil" });
                    self.dead = true;
                }
            }
            Kind::Assign(place, value) => self.assign(place, value)?,
            Kind::AssignOp(op, place, value) => self.assign_op(*op, place, value, e.span)?,
            Kind::Call(f, args) if matches!(dest, Dest::Drop) => {
                let v = self.call(f, args, &e.ty, false, e.span)?;
                self.deliver(v, &e.ty, dest);
            }
            _ => {
                let v = self.value(e)?;
                self.deliver(v, &e.ty, dest);
            }
        }
        Ok(())
    }

    fn assign(&mut self, place: &Expr, value: &Expr) -> Result<()> {
        // A choice can go straight to a plain variable or field.
        if matches!(&*value.kind, Kind::If(..) | Kind::Match(..)) && !self.is_simple(value) {
            let (to, lines) = self.capture(|c| c.place(place))?;
            let direct = match &to.base {
                Base::Var(name) => Some(name.clone()),
                Base::Slot(t, Key::Field(k)) if is_path(&t.s) => Some(format!("{}.{k}", t.s)),
                _ => None,
            };
            if lines.is_empty()
                && let Some(name) = direct
                && (to.slots == 0 || !self.e.is_nullable(&place.ty))
            {
                return self.into(value, &Dest::Into(name));
            }
        }
        let mut v = self.value(value)?;
        self.pending += 1;
        let (to, lines) = self.capture(|c| c.place(place))?;
        self.pending -= 1;
        let busy = match &to.base {
            Base::Slot(t, Key::Elem(i)) => t.eff.max(i.eff) == Eff::Effect,
            Base::Slot(t, _) | Base::Temp(t) | Base::Cell(t) => t.eff == Eff::Effect,
            _ => false,
        };
        if v.eff != Eff::Const && (!lines.is_empty() || busy) {
            v = self.spill(v, "value");
        }
        self.out.extend(lines);
        self.store(&to, &place.ty, v);
        Ok(())
    }

    fn assign_op(&mut self, op: BinOp, place: &Expr, value: &Expr, span: Span) -> Result<()> {
        let mut v = self.read(value)?;
        self.pending += 1;
        let (to, lines) = self.capture(|c| {
            let to = c.place(place)?;
            let writes = !matches!(to.base, Base::Slot(_, Key::Elem(_)));
            if writes { c.steady_place(to, &place.ty, true) } else { Ok(to) }
        })?;
        self.pending -= 1;
        if v.eff != Eff::Const && !lines.is_empty() || v.eff == Eff::Effect && !matches!(to.base, Base::Var(_)) {
            v = self.spill(v, "value");
        }
        self.out.extend(lines);
        let mut to = to;
        if let Base::Slot(t, Key::Elem(i)) = to.base {
            // Read once with a check, and written without one.
            let (t, i) = (self.steady(t, "list"), self.steady(i, "at"));
            let old = self.read_place(&Place::new(Base::Slot(t.clone(), Key::Elem(i.clone()))), &place.ty)?;
            let new = self.arith_or_text(op, &place.ty, old, v, span)?;
            self.push(format!("{}[{}] = {}", t.at(prec::PATH), one_more(&i), new.s));
            return Ok(());
        }
        if let Base::Cell(r) = to.base {
            to.base = Base::Cell(self.steady(r, "ref"));
        }
        let old = self.read_place(&to, &place.ty)?;
        let sign = match op {
            BinOp::Add => "+=",
            BinOp::Sub => "-=",
            BinOp::Mul => "*=",
            BinOp::Div => "/=",
            _ => "",
        };
        if self.e.prog().is_adt(&place.ty, "String") {
            self.push(format!("{} ..= {}", old.s, v.s));
        } else if place.ty == Ty::F64 && !sign.is_empty() {
            self.push(format!("{} {sign} {}", old.s, v.s));
        } else {
            let new = self.arith_or_text(op, &place.ty, old, v, span)?;
            self.store(&to, &place.ty, new);
        }
        Ok(())
    }

    fn arith_or_text(&mut self, op: BinOp, ty: &Ty, old: V, v: V, span: Span) -> Result<V> {
        if self.e.prog().is_adt(ty, "String") {
            let text = format!("{} .. {}", old.at(prec::CONCAT), v.at(prec::CONCAT));
            return Ok(V::new(text, prec::CONCAT, old.eff.max(v.eff)));
        }
        self.arith(op, ty, old, v, span)
    }

    // Choices

    fn branch(&mut self, cond: Option<V>, f: impl FnOnce(&mut Self) -> Result<V>) -> Result<Branch> {
        let (dead, mark) = (std::mem::take(&mut self.dead), self.names.len());
        self.indent += 1;
        let out = self.capture(f);
        self.indent -= 1;
        let (value, lines) = out?;
        let names = self.names.drain(mark..).collect();
        let was_dead = std::mem::replace(&mut self.dead, dead);
        Ok(Branch { cond, lines, names, value, dead: was_dead })
    }

    /// Writes branches as one `if`. What follows a branch that leaves isn't nested.
    fn chain(&mut self, mut branches: Vec<Branch>) {
        if self.dead {
            return;
        }
        if branches.last().is_some_and(|b| b.cond.is_none() && b.lines.is_empty() && !b.dead) && branches.len() > 1 {
            branches.pop();
        }
        if branches.is_empty() {
            return;
        }
        let n = branches.len();
        let has_else = branches[n - 1].cond.is_none();
        let mut rest = None;
        if has_else && branches[..n - 1].iter().all(|b| b.dead) {
            rest = branches.pop();
        } else if has_else && n == 2 && (branches[1].dead || branches[0].lines.is_empty()) {
            let other = branches.pop();
            let first = branches.pop();
            if let (Some(mut other), Some(mut first)) = (other, first) {
                other.cond = first.cond.take().map(|c| negate(&c));
                branches.push(other);
                rest = Some(first);
            }
        }
        let all_dead = has_else && rest.is_none() && branches.iter().all(|b| b.dead);
        for (i, b) in branches.into_iter().enumerate() {
            match &b.cond {
                Some(cond) => self.push(format!("{} {} then", if i == 0 { "if" } else { "elseif" }, cond.s)),
                None => self.push("else"),
            }
            self.out.extend(b.lines);
            if i + 1 == n - rest.is_some() as usize {
                self.push("end");
            }
        }
        if let Some(rest) = rest {
            self.out.extend(shift(rest.lines, -1));
            self.names.extend(rest.names);
            self.dead = rest.dead;
        } else {
            self.dead = all_dead;
        }
    }

    /// Whether an expression most likely needs no statements, and is short.
    fn is_simple(&self, e: &Expr) -> bool {
        if e.ty == Ty::Never {
            return false;
        }
        match &*e.kind {
            Kind::Lit(_) | Kind::Local(_) | Kind::Const(_) | Kind::ConstParam(_) | Kind::Fn(_) => true,
            Kind::Unary(_, a) | Kind::Field(a, _) | Kind::Deref(a) | Kind::Borrow(false, a) => self.is_simple(a),
            Kind::Retype(a) | Kind::Cast(a) => self.is_simple(a),
            Kind::Binary(_, a, b) | Kind::Index(a, b) => self.is_simple(a) && self.is_simple(b),
            Kind::Call(_, args) => !e.ty.is_unit() && args.iter().all(|a| self.is_simple(a)),
            Kind::Tuple(all) | Kind::Format(all, _) => !all.is_empty() && all.iter().all(|a| self.is_simple(a)),
            Kind::Adt { fields, base: None, .. } => fields.iter().all(|(_, a)| self.is_simple(a)),
            Kind::Block(stmts, Some(tail), None) => stmts.is_empty() && self.is_simple(tail),
            Kind::If(cond, then, Some(els)) => {
                !e.ty.is_unit()
                    && self.is_simple(cond)
                    && self.is_simple(then)
                    && self.is_simple(els)
                    && !has_choice(then)
            }
            Kind::Match(on, arms) => {
                !e.ty.is_unit()
                    && arms.len() <= 3
                    && arms.len() > 1
                    && self.is_simple(on)
                    && arms.iter().all(|a| a.guard.is_none() && self.is_simple(&a.body) && !has_choice(&a.body))
            }
            _ => false,
        }
    }

    /// A choice as one expression, or as statements if it turns out to need them.
    fn choose(&mut self, e: &Expr, name: Option<&str>) -> Result<V> {
        self.pending += 1;
        let branches = match &*e.kind {
            Kind::If(cond, then, Some(els)) => {
                let cond = self.value(cond)?;
                let then = self.branch(Some(cond), |c| c.value(then))?;
                vec![then, self.branch(None, |c| c.value(els))?]
            }
            Kind::Match(on, arms) => {
                let pats: Vec<&Pat> = arms.iter().map(|a| &a.pat).collect();
                let place = self.scrutinee(on, &pats)?;
                let mut out = Vec::new();
                for (i, arm) in arms.iter().enumerate() {
                    let mut test = Test::default();
                    self.test(&arm.pat, &place, &mut test)?;
                    let last = i + 1 == arms.len() || test.conds.is_empty();
                    let cond = if last { None } else { Some(conj(&test.conds)) };
                    out.push(self.branch(cond, |c| {
                        c.alias(&test.binds);
                        // Written once at most, so each can stay where it is.
                        if test.binds.iter().any(|b| c.facts.uses[b.local] > 1 || c.facts.boxed[b.local]) {
                            c.materialize(test.binds)?;
                        }
                        c.value(&arm.body)
                    })?);
                    if last {
                        break;
                    }
                }
                out
            }
            _ => Vec::new(),
        };
        self.pending -= 1;
        let length: usize = branches.iter().map(|b| b.value.s.len() + b.cond.as_ref().map_or(0, |c| c.s.len())).sum();
        let clean = branches.iter().all(|b| b.lines.is_empty() && !b.value.s.contains('\n'));
        if clean && length < 100 {
            if let [only] = &branches[..] {
                return Ok(only.value.clone());
            }
            if let ([Branch { cond: Some(cond), value: yes, .. }, Branch { cond: None, value: no, .. }], Ty::Bool) =
                (&branches[..], &e.ty)
                && let Some(v) = as_logic(cond, yes, no)
            {
                return Ok(v);
            }
            let mut out = String::new();
            let mut eff = Eff::Const;
            for (i, b) in branches.iter().enumerate() {
                eff = eff.max(b.value.eff);
                match &b.cond {
                    Some(cond) => {
                        eff = eff.max(cond.eff);
                        let word = if i == 0 { "if" } else { " elseif" };
                        out.push_str(&format!("{word} {} then {}", cond.s, b.value.s));
                    }
                    None if b.value.prec == prec::IF && b.value.s.starts_with("if ") => {
                        out.push_str(&format!(" else{}", b.value.s));
                    }
                    None => out.push_str(&format!(" else {}", b.value.s)),
                }
            }
            return Ok(V::new(out, prec::IF, eff));
        }
        let name = match name {
            Some(name) => name.to_string(),
            None => self.fresh("value"),
        };
        self.push(format!("local {name}"));
        let mut done = Vec::new();
        for mut b in branches {
            b.lines.push((self.indent + 1, format!("{name} = {}", b.value.s)));
            done.push(b);
        }
        self.chain(done);
        Ok(V { owned: true, ..V::name(name) })
    }

    /// Splits a condition at its `&&`s, and tests each part in order.
    fn steps(&mut self, cond: &Expr) -> Result<Vec<Step>> {
        fn parts<'x>(e: &'x Expr, out: &mut Vec<&'x Expr>) {
            match &*e.kind {
                Kind::Binary(BinOp::And, a, b) if has_let(a) || has_let(b) => {
                    parts(a, out);
                    parts(b, out);
                }
                _ => out.push(e),
            }
        }
        let mut all = Vec::new();
        parts(cond, &mut all);
        let mut out = vec![Step::default()];
        for part in all {
            let (test, lines) = self.capture(|c| {
                let mut test = Test::default();
                if let Kind::Let(pat, on) = &*part.kind {
                    let place = c.scrutinee(on, &[pat])?;
                    c.test(pat, &place, &mut test)?;
                    c.alias(&test.binds);
                } else {
                    test.conds.push(c.value(part)?);
                }
                Ok(test)
            })?;
            let last = out.len() - 1;
            if !lines.is_empty() && !out[last].test.conds.is_empty() {
                out.push(Step { lines, test });
                continue;
            }
            out[last].lines.extend(lines);
            out[last].test.conds.extend(test.conds);
            out[last].test.binds.extend(test.binds);
        }
        Ok(out)
    }

    fn if_into(&mut self, cond: &Expr, then: &Expr, els: Option<&Expr>, dest: &Dest) -> Result<()> {
        let mark = self.names.len();
        let mut steps = self.steps(cond)?;
        let first = steps.remove(0);
        self.out.extend(first.lines);
        if steps.is_empty() {
            let cond = conj(&first.test.conds);
            let sure = first.test.conds.is_empty();
            let then = self.branch((!sure).then_some(cond), |c| {
                c.materialize(first.test.binds)?;
                c.into(then, dest)?;
                Ok(V::nil())
            })?;
            let mut all = vec![then];
            if !sure {
                all.push(self.branch(None, |c| {
                    if let Some(els) = els {
                        c.into(els, dest)?;
                    }
                    Ok(V::nil())
                })?);
            }
            self.chain(all);
            return Ok(());
        }
        // A later part needs statements, so the parts are nested.
        let flag = els.map(|_| self.fresh("matched"));
        if let Some(flag) = &flag {
            self.push(format!("local {flag} = false"));
        }
        let mut depth = 0;
        let mut test = first.test;
        let mut later = steps.into_iter();
        loop {
            self.push(format!("if {} then", conj(&test.conds).s));
            self.indent += 1;
            depth += 1;
            self.materialize(std::mem::take(&mut test.binds))?;
            let Some(step) = later.next() else { break };
            self.out.extend(shift(step.lines, depth));
            test = step.test;
        }
        if let Some(flag) = &flag {
            self.push(format!("{flag} = true"));
        }
        self.into(then, dest)?;
        self.dead = false;
        for _ in 0..depth {
            self.indent -= 1;
            self.push("end");
        }
        self.names.truncate(mark + flag.is_some() as usize);
        if let (Some(flag), Some(els)) = (flag, els) {
            let other = self.branch(Some(V::new(format!("not {flag}"), prec::UNARY, Eff::Read)), |c| {
                c.into(els, dest)?;
                Ok(V::nil())
            })?;
            self.chain(vec![other]);
        }
        Ok(())
    }

    fn match_into(&mut self, on: &Expr, arms: &[Arm], dest: &Dest) -> Result<()> {
        let pats: Vec<&Pat> = arms.iter().map(|a| &a.pat).collect();
        let place = self.scrutinee(on, &pats)?;
        if arms.is_empty() || self.dead {
            self.dead = true;
            return Ok(());
        }
        let mut tests = Vec::new();
        let mut plain = true;
        for arm in arms {
            let mut test = Test::default();
            self.test(&arm.pat, &place, &mut test)?;
            let mut guard = None;
            if let Some(g) = &arm.guard {
                self.alias(&test.binds);
                self.indent += 1;
                let captured = self.capture(|c| c.value(g));
                self.indent -= 1;
                let (v, lines) = captured?;
                plain &= lines.is_empty();
                guard = Some((v, lines));
            }
            tests.push((test, guard));
        }
        if plain {
            let mut out = Vec::new();
            for (i, ((mut test, guard), arm)) in tests.into_iter().zip(arms).enumerate() {
                test.conds.extend(guard.map(|(v, _)| v));
                let last = i + 1 == arms.len() || test.conds.is_empty();
                let cond = if last { None } else { Some(conj(&test.conds)) };
                out.push(self.branch(cond, |c| {
                    c.materialize(test.binds)?;
                    c.into(&arm.body, dest)?;
                    Ok(V::nil())
                })?);
                if last {
                    break;
                }
            }
            self.chain(out);
            return Ok(());
        }
        // A guard needs statements: each arm asks whether an earlier one was taken.
        let flag = self.fresh("matched");
        self.push(format!("local {flag} = false"));
        for (i, ((test, guard), arm)) in tests.into_iter().zip(arms).enumerate() {
            let mut conds = test.conds;
            if i > 0 {
                conds.insert(0, V::new(format!("not {flag}"), prec::UNARY, Eff::Read));
            }
            let sure = conds.is_empty();
            let branch = self.branch((!sure).then(|| conj(&conds)), |c| {
                let body = |c: &mut Self, binds: Vec<Bound>| {
                    c.push(format!("{flag} = true"));
                    c.materialize(binds)?;
                    c.into(&arm.body, dest)?;
                    Ok(V::nil())
                };
                let Some((v, lines)) = guard else { return body(c, test.binds) };
                c.out.extend(lines);
                let inner = c.branch(Some(v), |c| body(c, test.binds))?;
                c.chain(vec![inner]);
                Ok(V::nil())
            })?;
            self.chain(vec![branch]);
            self.dead = false;
        }
        Ok(())
    }

    // Patterns

    /// Finds or makes the place that patterns look at.
    fn scrutinee(&mut self, e: &Expr, pats: &[&Pat]) -> Result<Place> {
        let mut writes = false;
        for pat in pats {
            refs_in(&mut (*pat).clone(), &mut |_, _| writes = true);
        }
        let whole = pats.iter().any(|p| matches!(&p.kind, PatKind::Bind { .. }));
        match &*e.kind {
            Kind::Tuple(all) if !whole && !all.is_empty() => {
                let mut parts: Vec<Place> = Vec::new();
                self.pending += 1;
                for (i, part) in all.iter().enumerate() {
                    let inner: Vec<&Pat> = pats
                        .iter()
                        .filter_map(|p| match &p.kind {
                            PatKind::Tuple(all) => Some(&all[i]),
                            _ => None,
                        })
                        .collect();
                    let (place, lines) = self.capture(|c| c.scrutinee(part, &inner))?;
                    if !lines.is_empty() {
                        for (done, e) in parts.iter_mut().zip(all) {
                            if let Base::Ref(_) = done.base {
                                continue;
                            }
                            let v = self.read_place(done, &e.ty)?;
                            if v.eff != Eff::Const {
                                let v = self.spill(v, "value");
                                *done = Place { fresh: done.fresh, ..Place::temp(v) };
                            }
                        }
                        self.out.extend(lines);
                    }
                    parts.push(place);
                }
                self.pending -= 1;
                Ok(Place::new(Base::Parts(parts)))
            }
            Kind::Borrow(m, of) if !whole => {
                let place = self.place(of)?;
                let place = self.steady_place(place, &of.ty, *m)?;
                self.pin(&place);
                if *m && !self.e.is_table(&of.ty) {
                    return Ok(Place::new(Base::Ref(Box::new(place))));
                }
                Ok(Place { fresh: false, ..place })
            }
            _ if is_place(e) => {
                let place = self.place(e)?;
                let place = self.steady_place(place, &e.ty, writes)?;
                self.pin(&place);
                Ok(place)
            }
            _ => {
                let hint = pats.first().map_or("value".into(), |p| self.hint(p, &e.ty));
                let v = self.value(e)?;
                let v = if v.eff == Eff::Const && v.repeats() { v } else { self.spill(v, &hint) };
                self.pinned.insert(v.s.clone());
                Ok(Place { fresh: true, ..Place::temp(v) })
            }
        }
    }

    /// A name for a temporary, after the variable that it will most likely become.
    fn hint(&self, pat: &Pat, ty: &Ty) -> String {
        match (&pat.kind, ty) {
            (PatKind::Variant { fields, .. }, Ty::Adt(id, args)) if *id == self.e.prog().adt("Option") => {
                match fields.first().map(|(_, p)| &p.kind) {
                    Some(PatKind::Bind { local, .. }) if !self.e.is_nullable(&args[0]) => {
                        self.locals[*local].name.to_string()
                    }
                    _ => "option".into(),
                }
            }
            (_, Ty::Adt(id, _)) if *id == self.e.prog().adt("Result") => "result".into(),
            (PatKind::Bind { local, .. }, _) => self.locals[*local].name.to_string(),
            _ => "value".into(),
        }
    }

    /// What has to hold for a pattern to match, and where its variables are.
    fn test(&mut self, pat: &Pat, place: &Place, out: &mut Test) -> Result<()> {
        // Past the first condition, a part may only be read once that has held.
        let unsure = self.unsure;
        self.unsure |= !out.conds.is_empty();
        let result = self.test_part(pat, place, out);
        self.unsure = unsure;
        result
    }

    fn test_part(&mut self, pat: &Pat, place: &Place, out: &mut Test) -> Result<()> {
        let span = pat.span;
        match &pat.kind {
            PatKind::Wild => {}
            PatKind::Bind { local, by_ref, sub } => {
                out.binds.push(Bound { local: *local, place: place.clone(), by_ref: *by_ref, ty: pat.ty.clone() });
                if let Some(sub) = sub {
                    self.test(sub, place, out)?;
                }
            }
            PatKind::Lit(lit) => {
                let v = self.read_place(place, &pat.ty)?;
                out.conds.push(match lit {
                    Lit::Bool(true) => v,
                    Lit::Bool(false) => negate(&v),
                    lit => equals(&v, &self.literal(lit, &pat.ty)),
                });
            }
            PatKind::Const(c) => {
                if self.e.is_table(&c.ty) {
                    return Err(Diag::new(span, "RattleLuau can't match on a constant of this type")
                        .help("use a guard, as in `x if x == NAME`"));
                }
                let (v, c) = (self.read_place(place, &pat.ty)?, self.value(c)?);
                out.conds.push(equals(&v, &c));
            }
            PatKind::Range(lo, hi, inclusive) => {
                let v = self.read_place(place, &pat.ty)?;
                let v = self.steady(v, "value");
                let level = prec::COMPARE + 1;
                if let Some(lo) = lo {
                    let lo = self.literal(lo, &pat.ty);
                    out.conds.push(V::new(format!("{} >= {}", v.at(level), lo.s), prec::COMPARE, v.eff));
                }
                if let Some(hi) = hi {
                    let (sign, hi) = (if *inclusive { "<=" } else { "<" }, self.literal(hi, &pat.ty));
                    out.conds.push(V::new(format!("{} {sign} {}", v.at(level), hi.s), prec::COMPARE, v.eff));
                }
            }
            PatKind::Tuple(all) => {
                if let Base::Parts(parts) = &place.base {
                    for (p, part) in all.iter().zip(parts.clone()) {
                        self.test(p, &part, out)?;
                    }
                    return Ok(());
                }
                let t = self.read_place(place, &pat.ty)?;
                for (i, p) in all.iter().enumerate() {
                    let key = Key::Raw((i + 1).to_string());
                    let part = Place { fresh: place.fresh, ..Place::new(Base::Slot(t.clone(), key)) };
                    self.test(p, &part, out)?;
                }
            }
            PatKind::Variant { adt, variant, fields } => {
                let prog = self.e.prog();
                let def = &prog.adts[*adt];
                let v = self.read_place(place, &pat.ty)?;
                let name =
                    if def.is_units() { self.e.unit_text(*adt, *variant) } else { quote(&def.variants[*variant].name) };
                if *adt == prog.adt("Option") {
                    let test = if *variant == 0 { "==" } else { "~=" };
                    // The place's own value says whether it is `nil`, whatever is in it.
                    out.conds.push(V::new(format!("{} {test} nil", v.at(prec::COMPARE + 1)), prec::COMPARE, v.eff));
                    if let Some((_, p)) = fields.first() {
                        let inner = if self.e.is_nullable(&p.ty) {
                            Place { slots: place.slots + 1, ..place.clone() }
                        } else {
                            Place { slots: 0, ..place.clone() }
                        };
                        self.test(p, &inner, out)?;
                    }
                    return Ok(());
                }
                if def.is_units() {
                    if def.variants.len() > 1 {
                        out.conds.push(equals(&v, &V::literal(name)));
                    }
                    return Ok(());
                }
                if def.kind == AdtKind::Enum && def.variants.len() > 1 {
                    let tag = V::new(format!("{}.tag", v.at(prec::PATH)), prec::PATH, v.eff.max(Eff::Read));
                    out.conds.push(equals(&tag, &V::literal(name)));
                }
                for (i, p) in fields {
                    let key = self.e.field_name(*adt, *variant, *i);
                    let key = key.map_or_else(|| Key::Raw((i + 1).to_string()), Key::Field);
                    let part = Place { fresh: place.fresh, ..Place::new(Base::Slot(v.clone(), key)) };
                    self.test(p, &part, out)?;
                }
            }
            PatKind::Deref(p) => {
                let Ty::Ref(m, to) = &pat.ty else { return self.test(p, place, out) };
                let inner = match &place.base {
                    Base::Ref(inner) => (**inner).clone(),
                    _ if *m && !self.e.is_table(to) => {
                        let r = self.read_place(place, &pat.ty)?;
                        Place::new(Base::Cell(self.steady(r, "ref")))
                    }
                    _ => Place { fresh: false, ..place.clone() },
                };
                self.test(p, &inner, out)?;
            }
            PatKind::Or(all) => self.test_or(all, place, out, span)?,
            PatKind::Slice { before, rest, after } => {
                let t = self.read_place(place, &pat.ty)?;
                let t = self.steady(t, "list");
                let n = before.len() + after.len();
                let count = V::new(format!("#{}", t.at(prec::PATH)), prec::UNARY, Eff::Read);
                if !matches!(pat.ty, Ty::Array(..)) {
                    match rest {
                        None => out.conds.push(equals(&count, &V::int(n as i128))),
                        Some(_) if n > 0 => {
                            out.conds.push(V::new(format!("{} >= {n}", count.s), prec::COMPARE, Eff::Read));
                        }
                        Some(_) => {}
                    }
                }
                let slot = |c: &Self, p: &Pat, key: String| Place {
                    slots: c.e.is_nullable(&p.ty) as u32,
                    ..Place::new(Base::Slot(t.clone(), Key::Raw(key)))
                };
                for (i, p) in before.iter().enumerate() {
                    let part = slot(self, p, (i + 1).to_string());
                    self.test(p, &part, out)?;
                }
                for (i, p) in after.iter().enumerate() {
                    let back = after.len() - 1 - i;
                    let key = if back == 0 { count.s.clone() } else { format!("{} - {back}", count.s) };
                    let part = slot(self, p, key);
                    self.test(p, &part, out)?;
                }
                if let Some(Some(p)) = rest {
                    let end = if after.is_empty() { count.s } else { format!("{} - {}", count.s, after.len()) };
                    let v = V::new(format!("rt.slice({}, {}, {end})", t.s, before.len()), prec::PATH, Eff::Read);
                    self.test(p, &Place::temp(v), out)?;
                }
            }
        }
        Ok(())
    }

    fn test_or(&mut self, all: &[Pat], place: &Place, out: &mut Test, span: Span) -> Result<()> {
        let mut tests = Vec::new();
        for p in all {
            let mut test = Test::default();
            self.test(p, place, &mut test)?;
            tests.push(test);
        }
        if tests.iter().all(|t| !t.conds.is_empty()) {
            let eff = tests.iter().flat_map(|t| &t.conds).map(|v| v.eff).max().unwrap_or(Eff::Const);
            let text: Vec<String> = tests.iter().map(|t| conj(&t.conds).at(prec::AND)).collect();
            out.conds.push(V::new(text.join(" or "), prec::OR, eff));
        }
        let mut order: Vec<LocalId> = Vec::new();
        for bound in tests.iter().flat_map(|t| &t.binds) {
            if !order.contains(&bound.local) {
                order.push(bound.local);
            }
        }
        for local in order {
            let mut choices = Vec::new();
            for test in &tests {
                let Some(b) = test.binds.iter().find(|b| b.local == local) else { continue };
                choices.push((conj(&test.conds), b.place.clone(), b.by_ref, b.ty.clone()));
            }
            let mut text = Vec::new();
            let unsure = std::mem::replace(&mut self.unsure, true);
            for (_, place, _, ty) in &choices {
                text.push(self.read_place(place, ty)?.s);
            }
            self.unsure = unsure;
            let (_, first, by_ref, ty) = choices[0].clone();
            if text.windows(2).all(|w| w[0] == w[1]) {
                out.binds.push(Bound { local, place: first, by_ref, ty });
                continue;
            }
            if by_ref == Some(true) && !self.e.is_table(&ty) {
                return Err(Diag::new(
                    span,
                    "RattleLuau can't change a variable that comes from one of several places",
                )
                .help("write an arm for each pattern"));
            }
            let mut v = String::new();
            for (i, (cond, ..)) in choices.iter().enumerate() {
                if i + 1 < choices.len() {
                    v.push_str(&format!("{} {} then {} ", if i == 0 { "if" } else { "elseif" }, cond.s, text[i]));
                } else {
                    v.push_str(&format!("else {}", text[i]));
                }
            }
            let place = Place { fresh: first.fresh, ..Place::temp(V::new(v, prec::IF, Eff::Read)) };
            out.binds.push(Bound { local, place, by_ref, ty });
        }
        Ok(())
    }

    /// Lets variables stand for their places, until they are made.
    fn alias(&mut self, binds: &[Bound]) {
        for b in binds {
            let refers = b.by_ref == Some(true) && !self.e.is_table(&b.ty);
            let place = if refers { Place::new(Base::Ref(Box::new(b.place.clone()))) } else { b.place.clone() };
            self.how[b.local] = How::At(place);
        }
    }

    fn materialize(&mut self, binds: Vec<Bound>) -> Result<()> {
        for b in binds {
            let id = b.local;
            if self.facts.uses[id] == 0 && !self.facts.boxed[id] {
                continue;
            }
            let ty = self.locals[id].ty.clone();
            let steady = !self.locals[id].mutable && !self.facts.boxed[id];
            let refers = b.by_ref == Some(true) && !self.e.is_table(&b.ty);
            if steady && (refers || matches!(b.place.base, Base::Ref(_))) {
                self.pin(&b.place);
                let base = if refers { Base::Ref(Box::new(b.place)) } else { b.place.base };
                self.how[id] = How::At(Place::new(base));
                continue;
            }
            let mut v = if refers { self.mut_ref(&b.place, &b.ty)? } else { self.read_place(&b.place, &b.ty)? };
            if b.by_ref.is_none() && !b.place.fresh && self.e.needs_copy(&b.ty) {
                v = self.copy(v, &ty, Span::default())?;
            }
            let calm = match &b.place.base {
                Base::Temp(v) => v.eff == Eff::Const,
                _ => false,
            };
            if steady && calm && is_ident(&v.s) {
                self.how[id] = How::Var(v.s);
                continue;
            }
            if steady && b.by_ref == Some(false) && self.facts.uses[id] == 1 && v.repeats() {
                self.pin(&b.place);
                self.how[id] = How::At(Place { fresh: false, ..b.place });
                continue;
            }
            let name = self.declare(id);
            let calm = v.eff <= Eff::Read && !self.facts.boxed[id];
            self.finish_bind(id, name, v);
            // A guard may have had the only use.
            if calm
                && let Some((_, line)) = self.out.last_mut()
                && line.starts_with("local ")
            {
                line.insert(0, SPARE);
            }
        }
        Ok(())
    }

    // Loops

    fn repeat(
        &mut self,
        label: usize,
        dest: &Dest,
        head: String,
        foot: &str,
        body: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        self.loops.push(LoopCx { label, dest: dest.clone(), exits: Vec::new() });
        let branch = self.branch(None, |c| {
            body(c)?;
            Ok(V::nil())
        });
        let depth = self.loops.len() - 1;
        let done = self.loops.pop();
        let branch = branch?;
        let exits = done.map(|l| l.exits).unwrap_or_default();
        for exit in exits.iter().filter(|x| x.target + 1 == depth) {
            self.push(format!("local {} = false", exit.flag));
        }
        self.push(head);
        self.out.extend(branch.lines);
        self.push(foot);
        for exit in exits {
            self.push(format!("if {} then", exit.flag));
            let again = exit.again && exit.target + 1 == depth;
            self.indent += 1;
            self.push(if again { "continue" } else { "break" });
            self.indent -= 1;
            self.push("end");
        }
        Ok(())
    }

    fn jump(&mut self, target: usize, again: bool) {
        if self.dead {
            return;
        }
        if target + 1 < self.loops.len() {
            let known = self.loops[target + 1].exits.iter().find(|x| x.target == target && x.again == again);
            let exit = match known {
                Some(exit) => exit.clone(),
                None => {
                    let flag = self.fresh(if again { "next_outer" } else { "leave_outer" });
                    Exit { flag, target, again }
                }
            };
            for l in &mut self.loops[target + 1..] {
                if !l.exits.contains(&exit) {
                    l.exits.push(exit.clone());
                }
            }
            self.push(format!("{} = true", exit.flag));
            self.push("break");
        } else {
            self.push(if again { "continue" } else { "break" });
        }
        self.dead = true;
    }

    fn while_loop(&mut self, cond: &Expr, body: &Expr, label: usize) -> Result<()> {
        self.indent += 1;
        let mark = self.names.len();
        let steps = self.steps(cond);
        self.indent -= 1;
        let steps = steps?;
        let plain = steps.len() == 1 && steps[0].lines.is_empty() && steps[0].test.binds.is_empty();
        if plain {
            let head = format!("while {} do", conj(&steps[0].test.conds).s);
            return self.repeat(label, &Dest::Drop, head, "end", |c| c.into(body, &Dest::Drop));
        }
        let names: Vec<NameEntry> = self.names.drain(mark..).collect();
        self.repeat(label, &Dest::Drop, "while true do".into(), "end", |c| {
            c.names.extend(names);
            for step in steps {
                c.out.extend(step.lines);
                if !step.test.conds.is_empty() {
                    c.push(format!("if {} then", negate(&conj(&step.test.conds)).s));
                    c.indent += 1;
                    c.push("break");
                    c.indent -= 1;
                    c.push("end");
                }
                c.materialize(step.test.binds)?;
            }
            c.into(body, &Dest::Drop)
        })
    }

    fn for_loop(&mut self, e: &Expr) -> Result<()> {
        let Kind::For { pat, over, item, into, next, body, label } = &*e.kind else { return Ok(()) };
        let mark = self.names.len();
        if let Some((from, to, step)) = self.count(over)? {
            let name = self.loop_name(pat);
            let step = if step == 1 { String::new() } else { format!(", {step}") };
            let head = format!("for {name} = {}, {}{step} do", from.s, to.s);
            self.repeat(*label, &Dest::Drop, head, "end", |c| {
                c.bind_item(pat, Place { fresh: true, ..Place::temp(V::name(name)) })?;
                c.into(body, &Dest::Drop)
            })?;
            self.names.truncate(mark);
            return Ok(());
        }
        if let Some((list, of, changes, numbered)) = self.list_of(over)? {
            let owned = !matches!(over.ty, Ty::Ref(..)) && !numbered;
            let list = self.steady(list, "list");
            let slots = self.e.is_nullable(&of) as u32;
            let (index, value) = match (&pat.kind, numbered) {
                (PatKind::Tuple(both), true) => (Some(&both[0]), &both[1]),
                (_, true) => (None, pat),
                _ => (None, pat),
            };
            if !numbered || index.is_some() {
                let cells = changes && !self.e.is_table(&of);
                let at = match index {
                    Some(p) => {
                        let base = self.loop_name(p);
                        self.fresh(&format!("{base}_at"))
                    }
                    None if cells => self.fresh("at"),
                    None => "_".into(),
                };
                let name = if cells { String::new() } else { self.loop_name(value) };
                let head = if cells {
                    format!("for {at} = 1, #{} do", list.at(prec::PATH))
                } else {
                    format!("for {at}, {name} in ipairs({}) do", list.s)
                };
                self.repeat(*label, &Dest::Drop, head, "end", |c| {
                    if let Some(p) = index {
                        let v = V::new(format!("{at} - 1"), prec::ADD, Eff::Const);
                        c.bind_item(p, Place { fresh: true, ..Place::temp(v) })?;
                    }
                    let place = if cells {
                        let inner = Place { slots, ..Place::new(Base::Slot(list.clone(), Key::Raw(at.clone()))) };
                        Place::new(Base::Ref(Box::new(inner)))
                    } else {
                        Place { slots, fresh: owned, base: Base::Temp(V::name(name)) }
                    };
                    c.bind_item(value, place)?;
                    c.into(body, &Dest::Drop)
                })?;
                self.names.truncate(mark);
                return Ok(());
            }
        }
        if let Some(map) = self.map_of(over)?
            && let PatKind::Tuple(both) = &pat.kind
        {
            let (key, value) = (self.loop_name(&both[0]), self.loop_name(&both[1]));
            let head = format!("for {key}, {value} in {}.v do", map.at(prec::PATH));
            self.repeat(*label, &Dest::Drop, head, "end", |c| {
                c.bind_item(&both[0], Place::temp(V::name(key)))?;
                c.bind_item(&both[1], Place::temp(V::name(value)))?;
                c.into(body, &Dest::Drop)
            })?;
            self.names.truncate(mark);
            return Ok(());
        }
        let iter = self.value(over)?;
        let iter = self.call_with(into, vec![iter], &next.args[0], true, e.span)?;
        if self.e.prog().is_adt(&next.args[0], "Iter") {
            let slots = self.e.is_nullable(item) as u32;
            let name = self.loop_name(pat);
            let head = format!("for {name} in {}.next do", iter.at(prec::PATH));
            self.repeat(*label, &Dest::Drop, head, "end", |c| {
                c.bind_item(pat, Place { slots, fresh: true, base: Base::Temp(V::name(name)) })?;
                c.into(body, &Dest::Drop)
            })?;
        } else {
            let iter = if self.e.is_table(&next.args[0]) {
                self.spill(V { eff: Eff::Read, ..iter }, "iter")
            } else {
                // A `&mut` iterator or the like.
                self.steady(iter, "iter")
            };
            let option = Ty::Adt(self.e.prog().adt("Option"), Rc::from([item.clone()]));
            self.repeat(*label, &Dest::Drop, "while true do".into(), "end", |c| {
                let v = c.call_with(next, vec![iter], &option, true, e.span)?;
                let name = c.loop_name(pat);
                c.push(format!("local {name} = {}", v.s));
                c.push(format!("if {name} == nil then"));
                c.indent += 1;
                c.push("break");
                c.indent -= 1;
                c.push("end");
                let slots = c.e.is_nullable(item) as u32;
                c.bind_item(pat, Place { slots, fresh: true, base: Base::Temp(V::name(name)) })?;
                c.into(body, &Dest::Drop)
            })?;
        }
        self.names.truncate(mark);
        Ok(())
    }

    fn loop_name(&mut self, pat: &Pat) -> String {
        let mut at = pat;
        while let PatKind::Deref(inner) = &at.kind {
            at = inner;
        }
        match &at.kind {
            PatKind::Bind { local, .. } if self.facts.uses[*local] > 0 => {
                let name = self.locals[*local].name.to_string();
                self.fresh(&name)
            }
            PatKind::Wild | PatKind::Bind { .. } => "_".into(),
            _ => self.fresh("item"),
        }
    }

    fn bind_item(&mut self, pat: &Pat, place: Place) -> Result<()> {
        let mut test = Test::default();
        self.test(pat, &place, &mut test)?;
        // A plain name is the loop's own variable.
        if let [b] = &test.binds[..]
            && let Base::Temp(v) = &b.place.base
            && is_ident(&v.s)
            && b.place.slots == 0
            && !self.facts.boxed[b.local]
            && !(b.by_ref.is_none() && !b.place.fresh && self.e.needs_copy(&b.ty))
        {
            self.how[b.local] = How::Var(v.s.clone());
            return Ok(());
        }
        self.materialize(test.binds)
    }

    /// A loop that counts, as its first and last number and its step.
    fn count(&mut self, over: &Expr) -> Result<Option<(V, V, i64)>> {
        let prog = self.e.prog();
        let mut over = over;
        let mut back = false;
        if let Kind::Call(f, args) = &*over.kind
            && args.len() == 1
            && f.id == prog.trait_fn("Iterator", "rev")
        {
            back = true;
            over = &args[0];
        }
        let Kind::Adt { adt, fields, .. } = &*over.kind else { return Ok(None) };
        let inclusive = *adt == prog.adt("RangeInclusive");
        if !(inclusive || *adt == prog.adt("Range")) || !matches!(fields[0].1.ty, Ty::Int(_)) {
            return Ok(None);
        }
        let both = self.in_order(2, &mut |c, i| c.value(&fields[i].1))?;
        let [from, to] = <[V; 2]>::try_from(both).expect("two operands");
        let to = match to.num {
            _ if inclusive => to,
            Some(n) => V::int(n - 1),
            None => V::new(format!("{} - 1", to.at(prec::ADD)), prec::ADD, to.eff),
        };
        Ok(Some(if back { (to, from, -1) } else { (from, to, 1) }))
    }

    /// A loop over a whole list: the list, its items' type, whether it changes them,
    /// and whether it numbers them.
    fn list_of(&mut self, over: &Expr) -> Result<Option<(V, Ty, bool, bool)>> {
        let prog = self.e.prog();
        let element = |ty: &Ty| match ty {
            Ty::Array(of, _) | Ty::Slice(of) => Some((**of).clone()),
            Ty::Adt(id, args) if *id == prog.adt("Vec") => Some(args[0].clone()),
            _ => None,
        };
        let mut e = over;
        let mut numbered = false;
        if let Kind::Call(f, args) = &*e.kind
            && f.id == prog.trait_fn("Iterator", "enumerate")
        {
            numbered = true;
            e = &args[0];
        }
        let changes;
        if let Kind::Call(f, args) = &*e.kind
            && args.len() == 1
            && self.e.is_library(prog.fns[f.id].module)
            && matches!(&*prog.fns[f.id].decl.name, "iter" | "iter_mut")
            && let Ty::Ref(_, to) = &args[0].ty
            && matches!(**to, Ty::Slice(_))
        {
            changes = &*prog.fns[f.id].decl.name == "iter_mut";
            let Some(of) = element(to) else { return Ok(None) };
            return Ok(Some((self.value(&args[0])?, of, changes, numbered)));
        }
        if numbered {
            return Ok(None);
        }
        let (m, ty) = match &e.ty {
            Ty::Ref(m, to) => (*m, &**to),
            ty => (false, ty),
        };
        let Some(of) = element(ty) else { return Ok(None) };
        Ok(Some((self.value(e)?, of, m, false)))
    }

    /// A loop over a map whose keys and values are as Luau has them.
    fn map_of(&mut self, over: &Expr) -> Result<Option<V>> {
        let prog = self.e.prog();
        let mut e = over;
        if let Kind::Call(f, args) = &*e.kind
            && args.len() == 1
            && self.e.is_library(prog.fns[f.id].module)
            && &*prog.fns[f.id].decl.name == "iter"
        {
            e = &args[0];
        }
        let ty = match &e.ty {
            Ty::Ref(false, to) => &**to,
            _ => return Ok(None),
        };
        let Ty::Adt(id, args) = ty else { return Ok(None) };
        let def = &prog.adts[*id];
        if &*def.name != "HashMap" || !self.e.is_library(def.module) {
            return Ok(None);
        }
        if !self.e.is_simple_key(&args[0]) || self.e.is_nullable(&args[1]) {
            return Ok(None);
        }
        Ok(Some(self.value(e)?))
    }
}

fn place_words(place: &Place, out: &mut Vec<String>) {
    let mut add = |s: &str| {
        out.extend(s.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty()).map(String::from));
    };
    match &place.base {
        Base::Var(name) => add(name),
        Base::Slot(t, k) => {
            add(&t.s);
            match k {
                Key::Raw(k) => add(k),
                Key::Elem(i) => add(&i.s),
                Key::Field(_) => {}
            }
        }
        Base::Cell(v) | Base::Temp(v) => add(&v.s),
        Base::Parts(all) => all.iter().for_each(|p| place_words(p, out)),
        Base::Ref(inner) => place_words(inner, out),
    }
}

/// The variables that a closure uses, and in `own` those that it declares.
fn locals_in(e: &mut Expr, own: &mut Vec<LocalId>, used: &mut Vec<LocalId>) {
    let mut pats = |p: &Pat| binds_in(p, own);
    match &*e.kind {
        Kind::Local(id) if !used.contains(id) => used.push(*id),
        Kind::Block(stmts, ..) => stmts.iter().for_each(|s| {
            if let Stmt::Let(p, ..) = s {
                pats(p);
            }
        }),
        Kind::Let(p, _) | Kind::For { pat: p, .. } => pats(p),
        Kind::Match(_, arms) => arms.iter().for_each(|a| pats(&a.pat)),
        Kind::Closure { params, .. } => params.iter().for_each(pats),
        _ => {}
    }
    e.children_mut(&mut |c| locals_in(c, own, used));
}

fn has_let(e: &Expr) -> bool {
    match &*e.kind {
        Kind::Let(..) => true,
        Kind::Binary(BinOp::And, a, b) => has_let(a) || has_let(b),
        _ => false,
    }
}

fn has_choice(e: &Expr) -> bool {
    match &*e.kind {
        Kind::If(..) | Kind::Match(..) => true,
        Kind::Block(_, Some(tail), None) => has_choice(tail),
        _ => false,
    }
}

fn equals(a: &V, b: &V) -> V {
    let level = prec::COMPARE + 1;
    V::new(format!("{} == {}", a.at(level), b.at(level)), prec::COMPARE, a.eff.max(b.eff))
}

/// A list's index in Luau, which counts from 1.
fn one_more(i: &V) -> String {
    match i.num {
        Some(n) => (n + 1).to_string(),
        None => match i.s.strip_suffix(" - 1") {
            Some(rest) if is_ident(rest) => rest.to_string(),
            _ => format!("{} + 1", i.at(prec::ADD)),
        },
    }
}

fn braces(parts: &[String]) -> String {
    let line = parts.join(", ");
    if parts.is_empty() {
        "{}".into()
    } else if line.len() < 80 && !line.contains('\n') {
        format!("{{ {line} }}")
    } else {
        let lines: String = parts.iter().map(|p| format!("\t{},\n", indent(p, 1))).collect();
        format!("{{\n{lines}}}")
    }
}

fn table(all: &[V]) -> V {
    let eff = all.iter().map(|v| v.eff).max().unwrap_or(Eff::Const).max(Eff::Read);
    let mut parts: Vec<String> = all.iter().map(|v| v.s.clone()).collect();
    while parts.last().is_some_and(|p| p == "nil") {
        parts.pop();
    }
    let v = braces(&parts);
    V::new(v, prec::LITERAL, eff)
}

#[cfg(test)]
mod tests {
    use super::mentions;

    #[test]
    fn finds_uses_of_a_name() {
        for line in [
            "path",
            "f(path)",
            "x = path.y",
            "\"a\" .. path",
            "a..path",
            "`no {path}`",
            "`\"{path}\"`",
            "f(\"\\\"\", path)",
        ] {
            assert!(mentions(line, "path"), "{line}");
        }
        for line in ["paths", "x.path", "f(\"no path\")", "f(\"\\\" path\")", "\"\\\\ path\"", "my_path", ""] {
            assert!(!mentions(line, "path"), "{line}");
        }
    }
}
