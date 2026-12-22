//! Checks a function's body and writes it out with every type.

use crate::ast::{self, BinOp, ExprKind, Name, TyAst, UnOp};
use crate::hir::*;
use crate::parser::simple_path;
use crate::program::{AdtKind, Binding, Ctor, Holes, Parent, Program, Scope, closest};
use crate::solve::{Solver, Tri};
use crate::span::{Diag, Result, Span, bail};
use crate::types::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub fn check_fn(prog: &Program, id: usize) -> Result<Body> {
    let def = &prog.fns[id];
    let sig = prog.sig(id)?;
    let mut c = Checker::new(prog, prog.fn_scope(id)?);
    c.s.at = def.decl.span;
    // The function's own `impl Trait` results are unknowns that its body settles.
    let mut hidden: Vec<(usize, Ty)> = Vec::new();
    let output = c.open_opaques(&sig.output, id, &mut hidden);
    c.ret = c.s.norm(&output);
    let mut params = Vec::new();
    for ((pat, _), ty) in def.decl.params.iter().zip(&sig.inputs) {
        let ty = c.s.norm(ty);
        params.push(c.pattern(pat, &ty)?);
    }
    let Some(body) = &def.decl.body else { bail!(def.decl.span, "this function has no body") };
    let ret = c.ret.clone();
    let value = c.expr_to(body, &ret)?;
    let body = c.finish(params, value)?;
    let mut opaques = prog.opaques.borrow_mut();
    for (id, ty) in hidden {
        opaques[id].hidden = Some(c.s.resolve(&ty));
    }
    Ok(body)
}

pub fn check_const(prog: &Program, id: usize) -> Result<Body> {
    let def = &prog.consts[id];
    let mut c = Checker::new(prog, prog.parent_scope(def.module, def.parent).0);
    c.s.at = def.span;
    let ty = prog.const_ty(id)?;
    let ty = c.s.norm(&ty);
    let Some(value) = &def.value else { bail!(def.span, "this constant has no value") };
    let value = c.expr_to(value, &ty)?;
    c.finish(Vec::new(), value)
}

struct LoopCx {
    label: Option<Name>,
    id: usize,
    /// The type of `break`'s value, for a `loop` or a block.
    value: Option<Ty>,
    broken: bool,
    is_block: bool,
}

pub(crate) struct Checker<'a> {
    pub prog: &'a Program,
    pub s: Solver<'a>,
    pub scope: Scope,
    traits: Rc<HashSet<usize>>,
    pub locals: Vec<Local>,
    names: Vec<(Name, LocalId)>,
    /// What the pattern being checked has bound so far.
    pub bound: Option<HashMap<Name, LocalId>>,
    ret: Ty,
    loops: Vec<LoopCx>,
    next_label: usize,
}

struct BodyHoles<'c, 'a>(&'c mut Solver<'a>);

impl Holes for BodyHoles<'_, '_> {
    fn infer(&mut self, _: Span) -> Result<Ty> {
        Ok(self.0.fresh())
    }
    fn fills(&self) -> bool {
        true
    }
}

/// What a path in an expression names.
enum Val {
    Local(LocalId),
    Fn(FnRef),
    Ctor(usize, usize, Vec<Ty>),
    Const(FnRef, Ty),
    ConstParam(Ty),
}

/// One step from a pointer to what it points to.
#[derive(Clone)]
enum Step {
    Ref,
    Same,
    User(FnRef),
}

pub(crate) fn mk(kind: Kind, ty: Ty, span: Span) -> Expr {
    Expr { ty, span, kind: Box::new(kind) }
}

impl<'a> Checker<'a> {
    fn new(prog: &'a Program, scope: Scope) -> Checker<'a> {
        Checker {
            prog,
            s: Solver::new(prog, &scope.preds),
            traits: Rc::new(prog.traits_in_scope(scope.module)),
            scope,
            locals: Vec::new(),
            names: Vec::new(),
            bound: None,
            ret: Ty::unit(),
            loops: Vec::new(),
            next_label: 0,
        }
    }

    fn open_opaques(&mut self, ty: &Ty, owner: usize, hidden: &mut Vec<(usize, Ty)>) -> Ty {
        if let Ty::Opaque(id, _) = ty {
            let (this, bounds) = {
                let opaques = self.prog.opaques.borrow();
                if opaques[*id].owner != owner {
                    return ty.clone();
                }
                (opaques[*id].this, opaques[*id].bounds.clone())
            };
            let var = self.s.fresh();
            hidden.push((*id, var.clone()));
            for bound in &bounds {
                let bound = Subst(vec![(this, var.clone())]).pred(bound);
                let bound = match bound {
                    Pred::Trait(t, tr) => Pred::Trait(t, tr),
                    Pred::Proj(t, tr, n, is) => Pred::Proj(t, tr, n, self.open_opaques(&is, owner, hidden)),
                    Pred::Fn(t, p, r) => Pred::Fn(t, p, self.open_opaques(&r, owner, hidden)),
                };
                self.s.require(bound);
            }
            return var;
        }
        ty.map(&mut |t| self.open_opaques(t, owner, hidden))
    }

    /// Settles every type, and replaces the variables in the body.
    fn finish(&mut self, mut params: Vec<Pat>, mut value: Expr) -> Result<Body> {
        self.settle()?;
        while self.s.default_numbers() {
            self.settle()?;
        }
        if let Some((pred, at)) = self.s.pending.first().cloned() {
            let what = match &pred {
                Pred::Trait(ty, tr) => format!("{}: {}", self.show(ty), self.prog.show_trait(tr)),
                Pred::Proj(ty, _, name, _) | Pred::Fn(ty, _, Ty::Param(_, name)) => {
                    format!("{}::{name}", self.show(ty))
                }
                Pred::Fn(ty, ..) => self.show(ty),
            };
            return Err(Diag::new(at, format!("can't tell which type this is (`{what}`)"))
                .help("write the type, as in `let x: Vec<i32> = ..` or `collect::<Vec<_>>()`"));
        }
        let mut open = None;
        let s = &self.s;
        let mut fix = |ty: &mut Ty| *ty = s.resolve(ty);
        for p in &mut params {
            p.each_ty(&mut fix);
        }
        value.each_ty(&mut fix);
        for local in &mut self.locals {
            fix(&mut local.ty);
        }
        find_open(&mut value, &mut open);
        if let Some(span) = open {
            return Err(Diag::new(span, "can't tell which type this is").help("write it, as in `let x: Vec<i32> = ..`"));
        }
        self.check_literals(&mut value)?;
        let body = Body { locals: std::mem::take(&mut self.locals), params, value };
        crate::exhaust::check(self.prog, &body)?;
        Ok(body)
    }

    fn check_literals(&self, e: &mut Expr) -> Result<()> {
        if let (Kind::Lit(Lit::Int(n)), Ty::Int(t)) = (&*e.kind, &e.ty) {
            let (lo, hi) = t.range();
            if *n < lo || *n > hi {
                bail!(e.span, "`{n}` doesn't fit in `{}`, whose range is {lo} to {hi}", t.name());
            }
            if n.abs() > 1 << 53 {
                return Err(Diag::new(e.span, format!("Luau numbers can't hold `{n}` exactly"))
                    .help("whole numbers are exact up to 2^53, which is 9007199254740992"));
            }
        }
        let mut out = Ok(());
        e.children_mut(&mut |c| {
            if out.is_ok() {
                out = self.check_literals(c);
            }
        });
        out
    }

    fn settle(&mut self) -> Result<()> {
        match self.s.process() {
            Ok(()) => Ok(()),
            Err((pred, at)) => Err(self.unmet(&pred, at)),
        }
    }

    fn unmet(&mut self, pred: &Pred, at: Span) -> Diag {
        match pred {
            Pred::Trait(ty, tr) => {
                let name = self.prog.traits[tr.id].name.clone();
                let (ty_name, tr_name) = (self.show(ty), self.show_trait(tr));
                let diag = Diag::new(at, format!("`{ty_name}` doesn't implement `{tr_name}`"));
                let derivable = ["Clone", "Copy", "Debug", "Default", "PartialEq", "Eq", "PartialOrd", "Ord", "Hash"];
                let own = matches!(self.s.shallow(ty).strip_refs(), Ty::Adt(id, _)
                    if self.prog.mods[self.prog.adts[*id].module].root != self.prog.root("std"));
                match &*name {
                    "Display" => diag.help("implement `Display` for it, or print it with `{:?}`"),
                    n if own && derivable.contains(&n) => diag
                        .help(format!("add `#[derive({n})]` above `{}`", self.show(self.s.shallow(ty).strip_refs()))),
                    "Iterator" | "IntoIterator" => {
                        diag.help("only something like a range, a `Vec` or `.iter()` can be iterated")
                    }
                    _ => diag,
                }
            }
            Pred::Proj(ty, tr, name, is) => {
                let found = self.s.norm(&Ty::Proj(Rc::new(ty.clone()), tr.clone(), name.clone()));
                Diag::new(at, format!("expected `{name}` to be `{}`, found `{}`", self.show(is), self.show(&found)))
            }
            Pred::Fn(ty, params, ret) => {
                let want = self.show(&Ty::Fn(params.clone(), Rc::new(ret.clone())));
                Diag::new(at, format!("expected a function like `{want}`, found `{}`", self.show(ty)))
            }
        }
    }

    pub fn show(&self, ty: &Ty) -> String {
        if self.s.is_int_var(ty) {
            return "integer".into();
        }
        if self.s.is_float_var(ty) {
            return "float".into();
        }
        self.prog.show(&self.s.resolve(ty))
    }

    fn show_trait(&self, tr: &TraitRef) -> String {
        self.prog.show_trait(&TraitRef { id: tr.id, args: tr.args.iter().map(|t| self.s.resolve(t)).collect() })
    }

    pub fn lower(&mut self, ty: &TyAst) -> Result<Ty> {
        self.s.at = ty.span;
        let ty = self.prog.lower_ty(&self.scope, ty, &mut BodyHoles(&mut self.s))?;
        Ok(self.s.norm(&ty))
    }

    // Variables

    pub fn declare(&mut self, name: &Name, ty: Ty, mutable: bool, late: bool) -> LocalId {
        if let Some(bound) = &self.bound
            && let Some(id) = bound.get(name)
        {
            return *id;
        }
        let id = self.locals.len();
        self.locals.push(Local { name: name.clone(), ty, mutable, late });
        self.names.push((name.clone(), id));
        if let Some(bound) = &mut self.bound {
            bound.insert(name.clone(), id);
        }
        id
    }

    fn find_local(&self, name: &str) -> Option<LocalId> {
        self.names.iter().rev().find(|(n, _)| &**n == name).map(|(_, id)| *id)
    }

    fn scoped<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let depth = self.names.len();
        let out = f(self);
        self.names.truncate(depth);
        out
    }

    // Coercion

    pub fn expr_to(&mut self, e: &ast::Expr, ty: &Ty) -> Result<Expr> {
        let value = self.expr(e, Some(ty))?;
        self.coerce(value, ty)
    }

    pub fn coerce(&mut self, e: Expr, to: &Ty) -> Result<Expr> {
        let span = Self::value_span(&e);
        let from = e.ty.clone();
        match self.try_coerce(e, to) {
            Ok(e) => Ok(e),
            Err(_) => Err(self.mismatch(span, &from, to)),
        }
    }

    /// Where a value comes from: a block's is its last expression's.
    fn value_span(e: &Expr) -> Span {
        match &*e.kind {
            Kind::Block(_, Some(tail), _) => Self::value_span(tail),
            _ => e.span,
        }
    }

    fn mismatch(&mut self, span: Span, from: &Ty, to: &Ty) -> Diag {
        let (a, b) = (self.s.resolve(from), self.s.resolve(to));
        let diag = Diag::new(span, format!("expected `{}`, found `{}`", self.show(&b), self.show(&a)));
        let text = |t: &Ty| matches!(t.strip_refs(), Ty::Str);
        if self.prog.is_adt(&b, "String") && text(&a) {
            return diag.help("add `.to_string()`");
        }
        if self.prog.is_adt(&b, "Option") {
            let Ty::Adt(_, args) = &b else { return diag };
            if self.s.unify(&args[0], &a) {
                return diag.help("wrap it in `Some(..)`");
            }
        }
        if self.prog.is_adt(&a, "Option") || self.prog.is_adt(&a, "Result") {
            return diag.help("take the value out with `if let`, `?`, `.unwrap_or(..)` or `.unwrap()`");
        }
        if self.s.is_float(&b) && self.s.is_int_var(&a) {
            return diag.help("write a float, such as `1.0`");
        }
        if self.s.is_number(&a) && self.s.is_number(&b) {
            return diag.help(format!("convert it with `as {}`", self.show(&b)));
        }
        if a.is_unit() {
            return diag.help("a block's value is its last expression, with no `;`");
        }
        if let Ty::Ref(m, inner) = &b
            && self.s.unify(inner, &a)
        {
            return diag.help(format!("borrow it with `&{}`", if *m { "mut " } else { "" }));
        }
        if let Ty::Ref(_, inner) = &a
            && self.s.unify(inner, &b)
        {
            return diag.help("use `*` or `.clone()` to get the value");
        }
        diag
    }

    fn try_coerce(&mut self, e: Expr, to: &Ty) -> std::result::Result<Expr, Expr> {
        let (a, b) = (self.s.shallow(&e.ty), self.s.shallow(to));
        let span = e.span;
        if a == Ty::Never {
            return Ok(e);
        }
        if let (Ty::Ref(from_mut, x), Ty::Ref(to_mut, y)) = (&a, &b) {
            if *to_mut && !*from_mut {
                return Err(e);
            }
            if from_mut == to_mut && self.s.unify(x, y) {
                return Ok(e);
            }
            let y_now = self.s.shallow(y);
            if let Ty::Dyn(tr, _) = &y_now
                && !matches!(self.s.shallow(x), Ty::Dyn(..))
                && !self.s.is_open(x)
                && self.s.holds(&Pred::Trait((**x).clone(), tr.clone())) != Tri::No
            {
                self.require_dyn(x, &y_now);
                let inner = if from_mut == to_mut { e } else { self.reborrow(e, x, false) };
                return Ok(mk(Kind::Unsize(inner, (**x).clone()), b.clone(), span));
            }
            if from_mut == to_mut && self.is_fn_of(x, &y_now) {
                return Ok(mk(Kind::Retype(e), b.clone(), span));
            }
            let mut steps = vec![Step::Ref];
            let mut at = (**x).clone();
            loop {
                if self.s.unify(&at, y) {
                    let place = self.apply(e, &steps);
                    return Ok(mk(Kind::Borrow(*to_mut, place), b.clone(), span));
                }
                let Some((next, step)) = self.deref_ty(&at) else { return Err(e) };
                steps.push(step);
                at = next;
            }
        }
        for pointer in ["Box", "Rc"] {
            if let (Ty::Adt(i, x), Ty::Adt(j, y)) = (&a, &b)
                && i == j
                && *i == self.prog.adt(pointer)
                && self.is_fn_of(&x[0], &y[0])
            {
                return Ok(mk(Kind::Retype(e), b.clone(), span));
            }
            if let (Ty::Adt(i, x), Ty::Adt(j, y)) = (&a, &b)
                && i == j
                && *i == self.prog.adt(pointer)
                && let Ty::Dyn(..) = self.s.shallow(&y[0])
                && !matches!(self.s.shallow(&x[0]), Ty::Dyn(..))
                && !self.s.is_open(&x[0])
            {
                let dynamic = self.s.shallow(&y[0]);
                self.require_dyn(&x[0], &dynamic);
                return Ok(mk(Kind::Unsize(e, x[0].clone()), b.clone(), span));
            }
        }
        if self.s.unify(&a, &b) { Ok(e) } else { Err(e) }
    }

    /// Whether a type stands for a function that a `dyn Fn` can hold as it is.
    fn is_fn_of(&mut self, ty: &Ty, to: &Ty) -> bool {
        let to = self.s.shallow(to);
        let (Ty::Fn(..), Ty::Param(..) | Ty::Opaque(..)) = (&to, self.s.shallow(ty)) else { return false };
        match self.s.fn_sig(ty) {
            Some((params, ret)) => self.s.unify(&Ty::Fn(params, Rc::new(ret)), &to),
            None => false,
        }
    }

    /// `T` has to have what `dyn Trait` promises.
    fn require_dyn(&mut self, ty: &Ty, dynamic: &Ty) {
        let Ty::Dyn(tr, assoc) = dynamic else { return };
        self.s.require(Pred::Trait(ty.clone(), tr.clone()));
        for (name, is) in assoc.iter() {
            if let Some(owner) = self.prog.assoc_owner(ty, tr, name) {
                self.s.require(Pred::Proj(ty.clone(), owner, name.clone(), is.clone()));
            }
        }
    }

    fn reborrow(&mut self, e: Expr, to: &Ty, mutable: bool) -> Expr {
        let span = e.span;
        let place = mk(Kind::Deref(e), to.clone(), span);
        mk(Kind::Borrow(mutable, place), Ty::reference(mutable, to.clone()), span)
    }

    fn deref_ty(&mut self, ty: &Ty) -> Option<(Ty, Step)> {
        let ty = self.s.shallow(ty);
        match &ty {
            Ty::Ref(_, to) => Some((self.s.shallow(to), Step::Ref)),
            Ty::Array(of, _) => Some((Ty::Slice(of.clone()), Step::Same)),
            Ty::Adt(id, args) => {
                if *id == self.prog.adt("Box") || *id == self.prog.adt("Rc") {
                    return Some((self.s.shallow(&args[0]), Step::Same));
                }
                if *id == self.prog.adt("Vec") {
                    return Some((Ty::Slice(Rc::new(args[0].clone())), Step::Same));
                }
                if *id == self.prog.adt("String") {
                    return Some((Ty::Str, Step::Same));
                }
                match self.prog.adts[*id].kind {
                    AdtKind::Class(up) => return up.map(|up| (Ty::Adt(up, Rc::from([])), Step::Same)),
                    AdtKind::Struct | AdtKind::Enum => {}
                }
                let tr = TraitRef { id: self.prog.tr("Deref"), args: Rc::from([]) };
                if !self.prog.impls_of.contains_key(&tr.id)
                    || self.s.holds(&Pred::Trait(ty.clone(), tr.clone())) != Tri::Yes
                {
                    return None;
                }
                let target = self.s.norm(&Ty::Proj(Rc::new(ty.clone()), tr, "Target".into()));
                Some((target, Step::User(FnRef { id: self.prog.trait_fn("Deref", "deref"), args: vec![ty] })))
            }
            _ => None,
        }
    }

    fn apply(&mut self, mut e: Expr, steps: &[Step]) -> Expr {
        for step in steps {
            let span = e.span;
            let Some((to, _)) = self.deref_ty(&e.ty) else { return e };
            e = match step {
                Step::Ref => mk(Kind::Deref(e), to, span),
                Step::Same => mk(Kind::Retype(e), to, span),
                Step::User(of) => {
                    let this = Ty::reference(false, e.ty.clone());
                    let arg = mk(Kind::Borrow(false, e), this, span);
                    let call = mk(Kind::Call(of.clone(), vec![arg]), Ty::reference(false, to.clone()), span);
                    mk(Kind::Deref(call), to, span)
                }
            };
        }
        e
    }

    /// Prepares a place to be changed, and refuses one that can't be.
    fn make_mut(&mut self, e: &mut Expr) -> Result<()> {
        let span = e.span;
        match &mut *e.kind {
            Kind::Local(id) => {
                let local = &self.locals[*id];
                if !local.mutable && !local.late && !matches!(self.s.shallow(&local.ty), Ty::Ref(true, _)) {
                    return Err(Diag::new(span, format!("`{}` can't be changed, since it isn't `mut`", local.name))
                        .help(if &*local.name == "self" {
                            "take `&mut self` or `mut self`".to_string()
                        } else {
                            format!("declare it with `mut {}`", local.name)
                        }));
                }
                Ok(())
            }
            Kind::Field(base, _) if matches!(self.s.shallow(&base.ty), Ty::Adt(id, _) if self.prog.adts[id].native) => {
                let name = self.show(&base.ty);
                Err(Diag::new(span, format!("a part of a `{name}` can't be changed in place"))
                    .help(format!("make a new one with `{name}::new(..)`, or use `+` and `*`")))
            }
            Kind::Field(base, _) | Kind::Index(base, _) => self.make_mut(base),
            Kind::Retype(base) => {
                if self.prog.is_adt(&self.s.shallow(&base.ty), "Rc") {
                    return Err(Diag::new(span, "what an `Rc` holds can't be changed")
                        .help("use `Rc<RefCell<T>>` and `.borrow_mut()`"));
                }
                self.make_mut(base)
            }
            Kind::IndexCall { base, of, .. } => {
                of.id = self.prog.trait_fn("IndexMut", "index_mut");
                let args = Rc::from(&of.args[1..]);
                let pred = Pred::Trait(of.args[0].clone(), TraitRef { id: self.prog.tr("IndexMut"), args });
                if self.s.holds(&pred) == Tri::No {
                    return Err(Diag::new(span, format!("`{}` can't be changed by an index", self.show(&base.ty)))
                        .help("for a map, use `insert`, `get_mut` or `entry`"));
                }
                self.make_mut(base)
            }
            Kind::Deref(inner) => match self.s.shallow(&inner.ty) {
                Ty::Ref(true, _) => Ok(()),
                _ => {
                    if let Kind::Call(of, args) = &mut *inner.kind
                        && of.id == self.prog.trait_fn("Deref", "deref")
                        && let Kind::Borrow(m, base) = &mut *args[0].kind
                    {
                        of.id = self.prog.trait_fn("DerefMut", "deref_mut");
                        *m = true;
                        self.make_mut(base)?;
                        args[0].ty = Ty::reference(true, base.ty.clone());
                        let Ty::Ref(_, to) = inner.ty.clone() else { return Ok(()) };
                        inner.ty = Ty::Ref(true, to);
                        return Ok(());
                    }
                    if let Kind::Call(of, _) = &*inner.kind
                        && of.id == self.prog.rt_fn("slice")
                    {
                        return Err(Diag::new(span, "RattleLuau can't change part of a slice")
                            .help("pass the whole slice with the range's bounds"));
                    }
                    Err(Diag::new(span, "this can't be changed, since it is behind a `&` reference")
                        .help("borrow it with `&mut` instead"))
                }
            },
            // A temporary.
            _ => Ok(()),
        }
    }

    // Expressions

    pub fn expr(&mut self, e: &ast::Expr, want: Option<&Ty>) -> Result<Expr> {
        let span = e.span;
        self.s.at = span;
        Ok(match &*e.kind {
            ExprKind::Lit(lit) => self.literal(lit, want, span)?,
            ExprKind::Path(path) => {
                let val = self.path(path)?;
                self.val(val, span)?
            }
            ExprKind::Unary(op, of) => self.unary(*op, of, want, span)?,
            ExprKind::Binary(op, a, b) => self.binary(*op, a, b, want, span)?,
            ExprKind::Assign(to, value) => {
                if matches!(&*to.kind, ExprKind::Path(p) if p.segs.len() == 1 && &*p.segs[0].name == "_") {
                    let value = self.expr(value, None)?;
                    let pat = Pat { ty: value.ty.clone(), span, kind: PatKind::Wild };
                    return Ok(mk(Kind::Block(vec![Stmt::Let(pat, Some(value), None)], None, None), Ty::unit(), span));
                }
                if matches!(&*to.kind, ExprKind::Tuple(_) | ExprKind::Array(_) | ExprKind::Struct(..)) {
                    return self.assign_parts(to, value, span);
                }
                let mut place = self.expr(to, None)?;
                self.make_mut(&mut place)?;
                if !is_place(&place) {
                    bail!(to.span, "this isn't something that can be assigned to");
                }
                let value = self.expr_to(value, &place.ty.clone())?;
                mk(Kind::Assign(place, value), Ty::unit(), span)
            }
            ExprKind::AssignOp(op, to, value) => self.assign_op(*op, to, value, span)?,
            ExprKind::Borrow(m, of) => {
                let inner = want.map(|t| self.s.shallow(t)).and_then(|t| match t {
                    Ty::Ref(_, to) => Some((*to).clone()),
                    _ => None,
                });
                let mut place = self.expr(of, inner.as_ref())?;
                if *m {
                    self.make_mut(&mut place)?;
                }
                let ty = Ty::reference(*m, place.ty.clone());
                mk(Kind::Borrow(*m, place), ty, span)
            }
            ExprKind::Call(f, args) => self.call(f, args, want, span)?,
            ExprKind::Method { recv, name, name_span, targs, args } => {
                let recv = self.expr(recv, None)?;
                self.method(recv, name, *name_span, targs, args, want, span)?
            }
            ExprKind::Field(of, name, at) => self.field(of, name, *at, span)?,
            ExprKind::Index(of, index) => self.index(of, index, span)?,
            ExprKind::Range(lo, hi, inclusive) => self.range(lo, hi, *inclusive, want, span)?,
            ExprKind::Struct(path, fields, base) => self.struct_literal(path, fields, base, want, span)?,
            ExprKind::Tuple(all) => {
                let wants = match want.map(|t| self.s.shallow(t)) {
                    Some(Ty::Tuple(w)) if w.len() == all.len() => w.to_vec(),
                    _ => Vec::new(),
                };
                let mut out = Vec::new();
                for (i, e) in all.iter().enumerate() {
                    let value = self.expr(e, wants.get(i))?;
                    out.push(match wants.get(i) {
                        Some(want) => self.try_coerce(value, want).unwrap_or_else(|e| e),
                        None => value,
                    });
                }
                let ty = Ty::Tuple(out.iter().map(|e| e.ty.clone()).collect());
                mk(Kind::Tuple(out), ty, span)
            }
            ExprKind::Array(all) => {
                let of = match want.map(|t| self.s.shallow(t)) {
                    Some(Ty::Array(of, _) | Ty::Slice(of)) => (*of).clone(),
                    _ => self.s.fresh(),
                };
                let mut out = Vec::new();
                for e in all {
                    out.push(self.expr_to(e, &of)?);
                }
                let n = Ty::Const(out.len() as u64);
                mk(Kind::Array(out), Ty::Array(Rc::new(of), Rc::new(n)), span)
            }
            ExprKind::Repeat(of, n) => {
                let want = match want.map(|t| self.s.shallow(t)) {
                    Some(Ty::Array(of, _)) => Some((*of).clone()),
                    _ => None,
                };
                let of = match &want {
                    Some(want) => self.expr_to(of, want)?,
                    None => self.expr(of, None)?,
                };
                let n = TyAst { kind: ast::TyKind::Const(Rc::new(n.clone())), span: n.span };
                let n = self.lower(&n)?;
                let ty = Ty::Array(Rc::new(of.ty.clone()), Rc::new(n.clone()));
                self.s.at = of.span;
                let copy = TraitRef { id: self.prog.tr("Copy"), args: Rc::from([]) };
                if !matches!(&*of.kind, Kind::Const(_)) {
                    self.s.require(Pred::Trait(of.ty.clone(), copy));
                }
                mk(Kind::Repeat(of, n), ty, span)
            }
            ExprKind::Block(block, None) => self.block(block, want)?,
            ExprKind::Block(block, Some(label)) => {
                let value = want.cloned().unwrap_or_else(|| self.s.fresh());
                let id = self.enter_loop(Some(label.clone()), Some(value.clone()), true);
                let inner = self.block(block, Some(&value))?;
                let inner = self.coerce(inner, &value)?;
                self.loops.pop();
                mk(Kind::Block(Vec::new(), Some(inner), Some(id)), value, span)
            }
            ExprKind::If(cond, then, els) => self.if_expr(cond, then, els.as_ref(), want, span)?,
            ExprKind::Let(pat, of) => {
                let of = self.expr(of, None)?;
                let pat = self.pattern(pat, &of.ty.clone())?;
                mk(Kind::Let(pat, of), Ty::Bool, span)
            }
            ExprKind::Match(on, arms) => {
                let on = self.expr(on, None)?;
                let mut merge = Merge::new(want);
                let mut out = Vec::new();
                for arm in arms {
                    out.push(self.scoped(|c| {
                        let pat = c.pattern(&arm.pat, &on.ty.clone())?;
                        let guard = arm.guard.as_ref().map(|g| c.expr_to(g, &Ty::Bool)).transpose()?;
                        let body = c.expr(&arm.body, merge.want())?;
                        let body = merge.add(c, body)?;
                        Ok(Arm { pat, guard, body })
                    })?);
                }
                mk(Kind::Match(on, out), merge.ty(), span)
            }
            ExprKind::Loop(body, label) => {
                let value = want.cloned().unwrap_or_else(|| self.s.fresh());
                let id = self.enter_loop(label.clone(), Some(value.clone()), false);
                let body = self.block(body, Some(&Ty::unit()))?;
                let body = self.coerce(body, &Ty::unit())?;
                let ty = if self.loops.pop().is_some_and(|l| l.broken) { value } else { Ty::Never };
                mk(Kind::Loop(body, id), ty, span)
            }
            ExprKind::While(cond, body, label) => self.scoped(|c| {
                let cond = c.expr_to(cond, &Ty::Bool)?;
                let id = c.enter_loop(label.clone(), None, false);
                let body = c.block(body, Some(&Ty::unit()))?;
                let body = c.coerce(body, &Ty::unit())?;
                c.loops.pop();
                Ok(mk(Kind::While(cond, body, id), Ty::unit(), span))
            })?,
            ExprKind::For(pat, over, body, label) => self.for_loop(pat, over, body, label, span)?,
            ExprKind::Break(label, value) => {
                let i = self.find_loop(label.as_ref(), true, span)?;
                self.loops[i].broken = true;
                let (id, ty) = (self.loops[i].id, self.loops[i].value.clone());
                let value = match (value, ty) {
                    (Some(value), Some(ty)) => Some(self.expr_to(value, &ty)?),
                    (Some(value), None) => {
                        return Err(Diag::new(value.span, "only `loop` can give a value to `break`")
                            .help("set a variable before `break`"));
                    }
                    (None, Some(ty)) => {
                        if !self.s.unify(&ty, &Ty::unit()) {
                            bail!(span, "this `break` needs a value of type `{}`", self.show(&ty));
                        }
                        None
                    }
                    (None, None) => None,
                };
                mk(Kind::Break(id, value), Ty::Never, span)
            }
            ExprKind::Continue(label) => {
                let i = self.find_loop(label.as_ref(), false, span)?;
                mk(Kind::Continue(self.loops[i].id), Ty::Never, span)
            }
            ExprKind::Return(value) => {
                let ret = self.ret.clone();
                let value = match value {
                    Some(value) => Some(self.expr_to(value, &ret)?),
                    None if self.s.unify(&ret, &Ty::unit()) => None,
                    None => bail!(span, "this `return` needs a value of type `{}`", self.show(&ret)),
                };
                mk(Kind::Return(value), Ty::Never, span)
            }
            ExprKind::Closure { params, ret, body, is_move } => {
                self.closure(params, ret.as_ref(), body, *is_move, want, span)?
            }
            ExprKind::Cast(of, ty) => self.cast(of, ty, span)?,
            ExprKind::Try(of) => self.try_expr(of, span)?,
            ExprKind::Macro(name, args) => self.macro_call(name, args, want, span)?,
            ExprKind::Matches(on, pat, guard) => {
                let on = self.expr(on, None)?;
                self.scoped(|c| {
                    let pat = c.pattern(pat, &on.ty.clone())?;
                    let guard = guard.as_ref().map(|g| c.expr_to(g, &Ty::Bool)).transpose()?;
                    let lit = |b| mk(Kind::Lit(Lit::Bool(b)), Ty::Bool, span);
                    let other = Pat { ty: on.ty.clone(), span, kind: PatKind::Wild };
                    let arms =
                        vec![Arm { pat, guard, body: lit(true) }, Arm { pat: other, guard: None, body: lit(false) }];
                    Ok(mk(Kind::Match(on, arms), Ty::Bool, span))
                })?
            }
        })
    }

    fn literal(&mut self, lit: &ast::Lit, want: Option<&Ty>, span: Span) -> Result<Expr> {
        let want = want.map(|t| self.s.shallow(t));
        Ok(match lit {
            ast::Lit::Int(n, suffix) => {
                let ty = match (suffix, &want) {
                    (Some(s), _) => Program::primitive(s)
                        .ok_or_else(|| Diag::new(span, format!("Luau numbers can't hold `{s}`")))?,
                    (None, Some(t @ Ty::Int(_))) => t.clone(),
                    _ => self.s.fresh_int(),
                };
                let Ok(n) = i128::try_from(*n) else { bail!(span, "this number is too large") };
                mk(Kind::Lit(Lit::Int(n)), ty, span)
            }
            ast::Lit::Float(text, suffix) => {
                let ty = match (suffix.as_deref(), &want) {
                    (Some("f32"), _) => Ty::F32,
                    (Some(_), _) => Ty::F64,
                    (None, Some(t @ (Ty::F32 | Ty::F64))) => t.clone(),
                    _ => self.s.fresh_float(),
                };
                let Ok(value) = text.parse() else { bail!(span, "this isn't a valid number") };
                mk(Kind::Lit(Lit::Float(value)), ty, span)
            }
            ast::Lit::Bool(b) => mk(Kind::Lit(Lit::Bool(*b)), Ty::Bool, span),
            ast::Lit::Char(c) => mk(Kind::Lit(Lit::Str(c.to_string().into())), Ty::Char, span),
            ast::Lit::Str(s) => mk(Kind::Lit(Lit::Str(s.clone())), Ty::reference(false, Ty::Str), span),
            ast::Lit::Bytes(bytes) => {
                let u8_ty = Ty::Int(IntTy::U8);
                let all: Vec<Expr> =
                    bytes.iter().map(|b| mk(Kind::Lit(Lit::Int(*b as i128)), u8_ty.clone(), span)).collect();
                let ty = Ty::Array(Rc::new(u8_ty), Rc::new(Ty::Const(all.len() as u64)));
                mk(Kind::Borrow(false, mk(Kind::Array(all), ty.clone(), span)), Ty::reference(false, ty), span)
            }
        })
    }

    // Paths

    fn targs(&mut self, seg: &ast::Seg) -> Result<Vec<Ty>> {
        seg.args.iter().map(|t| self.lower(t)).collect()
    }

    fn path(&mut self, path: &ast::Path) -> Result<Val> {
        self.s.at = path.span;
        let segs = &path.segs;
        let last = &segs[segs.len() - 1];
        if let Some(qself) = &path.qself {
            let this = self.lower(&qself.0)?;
            let targs = self.targs(last)?;
            let Some(of) = &qself.1 else { return self.assoc_val(&this, last, targs) };
            let tr = self.prog.lower_trait(&self.scope, &this, of, &mut BodyHoles(&mut self.s))?;
            return self.trait_val(&this, &tr, last, targs);
        }
        if segs.len() == 1 {
            if let Some(id) = self.find_local(&last.name) {
                return Ok(Val::Local(id));
            }
            if let Some((_, ty)) = self.scope.params.iter().find(|(n, _)| *n == last.name) {
                return Ok(Val::ConstParam(ty.clone()));
            }
            if &*last.name == "Self"
                && let Some(Ty::Adt(id, args)) = self.scope.self_ty.clone()
            {
                return Ok(Val::Ctor(id, 0, args.to_vec()));
            }
        }
        let names: Vec<Name> = segs.iter().map(|s| s.name.clone()).collect();
        let head = &*names[0];
        let generic = head == "Self" || self.scope.params.iter().any(|(n, _)| &**n == head);
        if !generic {
            match self.prog.lookup_names(self.scope.module, &names, true) {
                Some(Binding::Fn(id)) => {
                    let targs = self.targs(last)?;
                    return Ok(Val::Fn(self.fn_ref(id, Vec::new(), targs, last)?));
                }
                Some(Binding::Const(id)) => {
                    return Ok(Val::Const(FnRef { id, args: Vec::new() }, self.prog.const_ty(id)?));
                }
                Some(Binding::Variant(id, v)) => {
                    let mut targs = self.targs(last)?;
                    if targs.is_empty() && segs.len() > 1 {
                        targs = self.targs(&segs[segs.len() - 2])?;
                    }
                    let mut args = self.s.fresh_for(&self.prog.adts[id].params);
                    for (slot, ty) in args.iter_mut().zip(targs) {
                        *slot = ty;
                    }
                    return Ok(Val::Ctor(id, v, args));
                }
                _ => {}
            }
        }
        if segs.len() == 1 {
            let mut diag = Diag::new(path.span, format!("can't find `{head}`"));
            let locals: Vec<Name> = self.names.iter().map(|(n, _)| n.clone()).collect();
            if let Some(near) = self.prog.similar(self.scope.module, head, &locals) {
                diag = diag.help(format!("did you mean `{near}`?"));
            } else if self.prog.lookup(self.scope.module, head, false).is_some() {
                diag = diag.help(format!("`{head}` is a type; use `{head}::new(..)` or `{head} {{ .. }}`"));
            }
            return Err(diag);
        }
        // `Type::name` or `Trait::name`.
        let mut front = path.clone();
        front.segs.pop();
        let targs = self.targs(last)?;
        let front_names = &names[..names.len() - 1];
        if !generic && let Some(Binding::Trait(_)) = self.prog.lookup_names(self.scope.module, front_names, false) {
            let this = self.s.fresh();
            let tr = self.prog.lower_trait(&self.scope, &this, &front, &mut BodyHoles(&mut self.s))?;
            return self.trait_val(&this, &tr, last, targs);
        }
        let span = front.span;
        let this = self.lower(&TyAst { kind: ast::TyKind::Path(front), span })?;
        self.assoc_val(&this, last, targs)
    }

    /// `Type::name`
    fn assoc_val(&mut self, this: &Ty, seg: &ast::Seg, targs: Vec<Ty>) -> Result<Val> {
        let this = self.s.shallow(this);
        let name = &seg.name;
        if let Ty::Adt(id, args) = &this
            && self.prog.adts[*id].kind == AdtKind::Enum
            && let Some(v) = self.prog.adts[*id].variants.iter().position(|v| v.name == *name)
        {
            return Ok(Val::Ctor(*id, v, args.to_vec()));
        }
        let mut at = Some(this.clone());
        while let Some(ty) = at {
            for (imp, id) in self.prog.inherent.get(name).cloned().unwrap_or_default() {
                if let Some(args) = self.fit_self(imp, &ty) {
                    return Ok(Val::Fn(self.fn_ref(id, args, targs, seg)?));
                }
            }
            for (imp, id) in self.prog.inherent_consts.get(name).cloned().unwrap_or_default() {
                if let Some(args) = self.fit_self(imp, &ty) {
                    let subst = Subst::new(&self.prog.impls[imp].params, &args);
                    let of = subst.ty(&self.prog.const_ty(id)?);
                    let of = self.s.norm(&of);
                    return Ok(Val::Const(FnRef { id, args }, of));
                }
            }
            // `String::len` and `Vec::len` are the text's and the slice's.
            at = match self.prog.is_adt(&ty, "String") || self.prog.is_adt(&ty, "Vec") {
                true => self.deref_ty(&ty).map(|(to, _)| to),
                false => None,
            };
        }
        let mut candidates = Vec::new();
        for id in 0..self.prog.traits.len() {
            let def = &self.prog.traits[id];
            let has = def.fns.iter().chain(&def.consts).any(|(n, _)| n == name);
            if has && self.usable(id) {
                let args = self.s.fresh_for(&def.params[1..]);
                let tr = TraitRef { id, args: args.into() };
                if self.s.holds(&Pred::Trait(this.clone(), tr.clone())) != Tri::No {
                    candidates.push(tr);
                }
            }
        }
        if let Some(tr) = candidates.first() {
            return self.trait_val(&this, &tr.clone(), seg, targs);
        }
        let mut diag = Diag::new(seg.span, format!("`{}` has nothing named `{name}`", self.show(&this)));
        if let Some(why) = self.why_not(&this, name) {
            return Err(diag.help(why));
        }
        if &**name == "new"
            && let Ty::Adt(id, _) = &this
            && matches!(self.prog.adts[*id].kind, AdtKind::Class(_))
        {
            return Err(diag.help("Roblox doesn't let scripts create this class"));
        }
        let mut known: Vec<Name> = Vec::new();
        if let Ty::Adt(id, _) = &this {
            known.extend(self.prog.adts[*id].variants.iter().map(|v| v.name.clone()));
        }
        known.extend(self.method_names(&this));
        if let Some(read) = name.strip_prefix("set_")
            && known.iter().any(|n| &**n == read)
        {
            return Err(diag.help(format!("`{read}` can only be read")));
        }
        if let Some(near) = closest(name, known.iter().map(|n| &**n)) {
            diag = diag.help(format!("did you mean `{near}`?"));
        }
        Err(diag)
    }

    /// Why RattleLuau leaves out something that Rust has.
    fn why_not(&self, this: &Ty, name: &str) -> Option<&'static str> {
        const COUNTS: &[&str] = &[
            "strong_count",
            "weak_count",
            "get_mut",
            "make_mut",
            "try_unwrap",
            "into_inner",
            "unwrap_or_clone",
            "downgrade",
            "upgrade",
        ];
        let this = this.strip_refs();
        if self.prog.is_adt(this, "Rc") && COUNTS.contains(&name) {
            return Some(
                "Luau frees an `Rc` by itself and doesn't count its owners; put a `RefCell` inside to change it",
            );
        }
        if name == "capacity" {
            return Some("Luau's tables and strings grow by themselves and have no capacity");
        }
        const PARTS: &[&str] =
            &["split_at_mut", "split_first_mut", "split_last_mut", "chunks_mut", "chunks_exact_mut", "split_mut"];
        if PARTS.contains(&name) {
            return Some(
                "part of a list would be a copy in Luau, so changing it would be lost; change the list by index",
            );
        }
        if self.prog.is_adt(this, "RefCell") && name.starts_with("try_borrow") {
            return Some("RattleLuau doesn't track borrows while the game runs; use `borrow` or `borrow_mut`");
        }
        if matches!(this, Ty::Int(k) if k.bits() == 64) {
            if name == "MAX" || name == "MIN" {
                return Some("Luau's numbers are exact only up to 2^53; use an `Option`, or `i32::MAX` or `u32::MAX`");
            }
            return Some(
                "Luau's numbers are exact only up to 2^53, so this isn't there for 64-bit integers; use a 32-bit one",
            );
        }
        None
    }

    /// The names of the inherent functions of a type.
    fn method_names(&mut self, this: &Ty) -> Vec<Name> {
        let mut out = Vec::new();
        for (name, all) in &self.prog.inherent {
            if !name.starts_with("__") && all.iter().any(|(imp, _)| self.s.probe(|s| fit_self(s, *imp, this).is_some()))
            {
                out.push(name.clone());
            }
        }
        out.sort();
        out
    }

    fn fit_self(&mut self, imp: usize, this: &Ty) -> Option<Vec<Ty>> {
        fit_self(&mut self.s, imp, this)
    }

    fn trait_val(&mut self, this: &Ty, tr: &TraitRef, seg: &ast::Seg, targs: Vec<Ty>) -> Result<Val> {
        let name = &seg.name;
        let args: Vec<Ty> = std::iter::once(this.clone()).chain(tr.args.iter().cloned()).collect();
        let def = &self.prog.traits[tr.id];
        if let Some((_, id)) = def.fns.iter().find(|(n, _)| n == name) {
            return Ok(Val::Fn(self.fn_ref(*id, args, targs, seg)?));
        }
        if let Some((_, id)) = def.consts.iter().find(|(n, _)| n == name) {
            let ty = self.prog.trait_subst(this, tr).ty(&self.prog.const_ty(*id)?);
            self.s.require(Pred::Trait(this.clone(), tr.clone()));
            return Ok(Val::Const(FnRef { id: *id, args }, self.s.norm(&ty)));
        }
        for up in self.prog.elaborate(&[Pred::Trait(this.clone(), tr.clone())]) {
            if let Pred::Trait(ty, up) = up
                && ty == *this
                && up.id != tr.id
                && self.prog.traits[up.id].fns.iter().any(|(n, _)| n == name)
            {
                return self.trait_val(this, &up, seg, targs);
            }
        }
        Err(Diag::new(seg.span, format!("the trait `{}` has nothing named `{name}`", def.name)))
    }

    /// A function with its parent's arguments, and variables for the rest.
    fn fn_ref(&mut self, id: usize, mut args: Vec<Ty>, targs: Vec<Ty>, seg: &ast::Seg) -> Result<FnRef> {
        let sig = self.prog.sig(id)?;
        let own = sig.params.len() - sig.parent_count;
        if targs.len() > own {
            bail!(seg.span, "`{}` takes {own} generic arguments, but has {}", seg.name, targs.len());
        }
        let given = targs.len();
        args.extend(targs);
        args.extend(self.s.fresh_for(&sig.params[sig.parent_count + given..]));
        let subst = Subst::new(&sig.params, &args);
        for pred in &sig.preds {
            self.s.require(subst.pred(pred));
        }
        Ok(FnRef { id, args })
    }

    fn fn_types(&mut self, f: &FnRef) -> Result<(Vec<Ty>, Ty)> {
        let sig = self.prog.sig(f.id)?;
        let subst = Subst::new(&sig.params, &f.args);
        let inputs = sig.inputs.iter().map(|t| self.s.norm(&subst.ty(t))).collect();
        Ok((inputs, self.s.norm(&subst.ty(&sig.output))))
    }

    fn ctor_types(&mut self, id: usize, v: usize, args: &[Ty]) -> Vec<Ty> {
        let def = &self.prog.adts[id];
        let subst = Subst::new(&def.params, args);
        def.variants[v].fields.iter().map(|(_, t)| self.s.norm(&subst.ty(t))).collect()
    }

    fn val(&mut self, val: Val, span: Span) -> Result<Expr> {
        Ok(match val {
            Val::Local(id) => mk(Kind::Local(id), self.locals[id].ty.clone(), span),
            Val::Const(of, ty) => mk(Kind::Const(of), ty, span),
            Val::ConstParam(ty) => mk(Kind::ConstParam(ty), Ty::Int(IntTy::Usize), span),
            Val::Fn(f) => {
                let (inputs, output) = self.fn_types(&f)?;
                mk(Kind::Fn(f), Ty::Fn(inputs.into(), Rc::new(output)), span)
            }
            Val::Ctor(id, v, args) => {
                let def = &self.prog.adts[id].variants[v];
                let ty = Ty::Adt(id, args.clone().into());
                match def.ctor {
                    Ctor::Unit => mk(Kind::Adt { adt: id, variant: v, fields: vec![], base: None }, ty, span),
                    Ctor::Tuple => {
                        let inputs = self.ctor_types(id, v, &args);
                        mk(Kind::Ctor(id, v), Ty::Fn(inputs.into(), Rc::new(ty)), span)
                    }
                    Ctor::Named => {
                        return Err(Diag::new(span, format!("`{}` needs its fields", def.name))
                            .help(format!("write `{} {{ .. }}`", def.name)));
                    }
                }
            }
        })
    }

    // Calls

    fn call(&mut self, f: &ast::Expr, args: &[ast::Expr], want: Option<&Ty>, span: Span) -> Result<Expr> {
        if let ExprKind::Path(path) = &*f.kind {
            match self.path(path)? {
                Val::Fn(f) => {
                    let (inputs, output) = self.fn_types(&f)?;
                    let args = self.args(&inputs, args, &output, want, span)?;
                    return Ok(mk(Kind::Call(f, args), output, span));
                }
                Val::Ctor(id, v, targs) if self.prog.adts[id].variants[v].ctor == Ctor::Tuple => {
                    let inputs = self.ctor_types(id, v, &targs);
                    let ty = Ty::Adt(id, targs.into());
                    let args = self.args(&inputs, args, &ty, want, span)?;
                    let fields = args.into_iter().enumerate().collect();
                    return Ok(mk(Kind::Adt { adt: id, variant: v, fields, base: None }, ty, span));
                }
                val => {
                    let f = self.val(val, f.span)?;
                    return self.call_value(f, args, want, span);
                }
            }
        }
        // A closure that is called on the spot gives what the call should, as in
        // `let r: Result<i32, String> = (|| { .. })();`.
        let sig = match (&*f.kind, want) {
            (ExprKind::Closure { params, .. }, Some(want)) if !self.s.is_open(want) => {
                let inputs: Vec<Ty> = params.iter().map(|_| self.s.fresh()).collect();
                Some(Ty::Fn(inputs.into(), Rc::new(want.clone())))
            }
            _ => None,
        };
        let f = self.expr(f, sig.as_ref())?;
        self.call_value(f, args, want, span)
    }

    fn call_value(&mut self, mut f: Expr, args: &[ast::Expr], want: Option<&Ty>, span: Span) -> Result<Expr> {
        self.settle()?;
        while let Some(step) = match self.s.shallow(&f.ty) {
            Ty::Ref(..) => Some(Step::Ref),
            ty if self.prog.is_adt(&ty, "Box") || self.prog.is_adt(&ty, "Rc") => Some(Step::Same),
            _ => None,
        } {
            f = self.apply(f, &[step]);
        }
        if self.s.is_open(&f.ty) {
            let inputs: Vec<Ty> = args.iter().map(|_| self.s.fresh()).collect();
            let ret = self.s.fresh();
            self.s.unify(&f.ty.clone(), &Ty::Fn(inputs.into(), Rc::new(ret)));
        }
        let Some((inputs, output)) = self.s.fn_sig(&f.ty) else {
            bail!(f.span, "`{}` can't be called", self.show(&f.ty));
        };
        let output = self.s.norm(&output);
        let inputs: Vec<Ty> = inputs.iter().map(|t| self.s.norm(t)).collect();
        let args = self.args(&inputs, args, &output, want, span)?;
        Ok(mk(Kind::CallValue(f, args), output, span))
    }

    /// Checks arguments: closures last, once the others have settled their types.
    fn args(
        &mut self,
        inputs: &[Ty],
        args: &[ast::Expr],
        output: &Ty,
        want: Option<&Ty>,
        span: Span,
    ) -> Result<Vec<Expr>> {
        if inputs.len() != args.len() {
            let s = if inputs.len() == 1 { "" } else { "s" };
            bail!(span, "this takes {} argument{s}, but has {}", inputs.len(), args.len());
        }
        // What the arguments would be if the result were what is wanted.
        let mut hints: Vec<Ty> = Vec::new();
        if let Some(want) = want
            && !self.s.is_open(want)
        {
            hints = self.s.probe(|s| {
                if s.unify(output, want) { inputs.iter().map(|t| s.resolve(t)).collect() } else { Vec::new() }
            });
        }
        let mut out: Vec<Option<Expr>> = args.iter().map(|_| None).collect();
        for closures in [false, true] {
            if closures {
                self.settle()?;
            }
            for (i, arg) in args.iter().enumerate() {
                if matches!(&*arg.kind, ExprKind::Closure { .. }) != closures {
                    continue;
                }
                let formal = &inputs[i];
                let hint = hints.get(i).filter(|t| !matches!(t, Ty::Dyn(..)));
                let mut value = self.expr(arg, Some(hint.unwrap_or(formal)))?;
                if let Some(hint) = hint {
                    value = match self.try_coerce(value, hint) {
                        Ok(value) if matches!(value.ty, Ty::Never) => value,
                        Ok(mut value) => {
                            value.ty = hint.clone();
                            value
                        }
                        Err(value) => value,
                    };
                }
                self.s.at = arg.span;
                out[i] = Some(self.coerce(value, formal)?);
            }
        }
        self.settle()?;
        Ok(out.into_iter().flatten().collect())
    }

    /// Whether a trait's methods can be called here.
    fn usable(&self, id: usize) -> bool {
        self.traits.contains(&id)
            || self.s.env.iter().any(|p| matches!(p, Pred::Trait(_, tr) if tr.id == id))
            || &*self.prog.traits[id].name == "Class"
    }

    #[allow(clippy::too_many_arguments)]
    pub fn method(
        &mut self,
        recv: Expr,
        name: &Name,
        name_span: Span,
        targs: &[TyAst],
        args: &[ast::Expr],
        want: Option<&Ty>,
        span: Span,
    ) -> Result<Expr> {
        self.settle()?;
        self.s.at = name_span;
        if self.s.is_open(&recv.ty) {
            return Err(Diag::new(recv.span, format!("can't tell which type this is, to call `{name}`"))
                .help("write its type, as in `let x: Vec<i32> = ..` or `|x: i32| ..`"));
        }
        let targs = targs.iter().map(|t| self.lower(t)).collect::<Result<Vec<_>>>()?;
        let seg = ast::Seg { name: name.clone(), args: vec![], assoc: vec![], sig: None, span: name_span };
        let mut steps: Vec<Step> = Vec::new();
        let mut at = self.s.shallow(&recv.ty);
        loop {
            for autoref in [None, Some(false), Some(true)] {
                let this = match autoref {
                    None => at.clone(),
                    Some(m) => Ty::reference(m, at.clone()),
                };
                let Some((id, args_of)) = self.find_method(&this, name)? else { continue };
                let f = self.fn_ref(id, args_of, targs, &seg)?;
                let (inputs, output) = self.fn_types(&f)?;
                let mut recv = self.apply(recv, &steps);
                if let Some(m) = autoref {
                    if m {
                        self.make_mut(&mut recv)?;
                    }
                    let (at, ty) = (recv.span, Ty::reference(m, recv.ty.clone()));
                    recv = mk(Kind::Borrow(m, recv), ty, at);
                }
                self.s.unify(&inputs[0], &recv.ty);
                self.s.at = name_span;
                let mut all = vec![recv];
                all.extend(self.args(&inputs[1..], args, &output, want, span)?);
                return Ok(mk(Kind::Call(f, all), output, span));
            }
            let Some((next, step)) = self.deref_ty(&at) else { break };
            steps.push(step);
            at = next;
        }
        Err(self.no_method(&recv, name, name_span))
    }

    fn no_method(&mut self, recv: &Expr, name: &Name, span: Span) -> Diag {
        let ty = self.s.resolve(&recv.ty);
        let mut diag = Diag::new(span, format!("`{}` has no method `{name}`", self.show(&ty)));
        if let Some(why) = self.why_not(&ty, name) {
            return diag.help(why);
        }
        let mut known = Vec::new();
        let mut at = ty.clone();
        loop {
            if let Ty::Adt(id, _) = &at
                && let Some(v) = self.prog.adts[*id].variants.first()
                && self.prog.adts[*id].kind == AdtKind::Struct
                && v.fields.iter().any(|(n, _)| n == name)
            {
                return diag.help(format!("`{name}` is a field: write `x.{name}`, or `(x.{name})(..)` to call it"));
            }
            known.extend(self.method_names(&at));
            let Some((next, _)) = self.deref_ty(&at) else { break };
            at = next;
        }
        for id in self.traits.iter() {
            known.extend(self.prog.traits[*id].fns.iter().map(|(n, _)| n.clone()));
        }
        if self.prog.is_adt(ty.strip_refs(), "Option") {
            diag = diag.help("this may be `None`: use `if let Some(x) = ..`, `?` or `.unwrap()` first");
        }
        if let Some(read) = name.strip_prefix("set_")
            && known.iter().any(|n| &**n == read)
        {
            return diag.help(format!("`{read}` can only be read"));
        }
        if let Some(near) = closest(name, known.iter().map(|n| &**n)) {
            diag = diag.help(format!("did you mean `{near}`?"));
        } else if let Some(all) = self.prog.traits_with.get(name)
            && let Some(id) = all.iter().find(|id| !self.usable(**id))
        {
            let tr = &self.prog.traits[*id].name;
            diag = diag.help(format!("the trait `{tr}` has it, but isn't in scope: add a `use` for `{tr}`"));
        }
        diag
    }

    /// The function that `name` calls when `self` has exactly the type `this`.
    fn find_method(&mut self, this: &Ty, name: &Name) -> Result<Option<(usize, Vec<Ty>)>> {
        for (imp, id) in self.prog.inherent.get(name).cloned().unwrap_or_default() {
            if !self.prog.fns[id].decl.has_self || !self.quick_fit(imp, this) {
                continue;
            }
            let sig = self.prog.sig(id)?;
            let def = &self.prog.impls[imp];
            let args = self.s.fresh_for(&def.params);
            let subst = Subst::new(&def.params, &args);
            let input = subst.ty(&sig.inputs[0]);
            let mark = self.s.mark();
            if self.s.unify(&input, this) {
                let ok = def.preds.iter().all(|p| self.s.holds(&subst.pred(p)) != Tri::No);
                if ok {
                    return Ok(Some((id, args)));
                }
            }
            self.s.undo(mark);
        }
        let mut found: Vec<(usize, Vec<Ty>)> = Vec::new();
        for tr in self.prog.traits_with.get(name).cloned().unwrap_or_default() {
            if !self.usable(tr) && !self.has_dyn(this, tr) {
                continue;
            }
            let def = &self.prog.traits[tr];
            let Some((_, id)) = def.fns.iter().find(|(n, _)| n == name) else { continue };
            if !self.prog.fns[*id].decl.has_self {
                continue;
            }
            let sig = self.prog.sig(*id)?;
            let args = self.s.fresh_for(&def.params);
            let input = Subst::new(&def.params, &args).ty(&sig.inputs[0]);
            let fits = self.s.probe(|s| {
                s.unify(&input, this) && !s.is_open(&args[0]) && {
                    let tr = TraitRef { id: tr, args: args[1..].into() };
                    s.holds(&Pred::Trait(args[0].clone(), tr)) != Tri::No
                }
            });
            if fits {
                found.push((*id, args));
                self.s.unify(&input, this);
            }
        }
        if found.len() > 1 {
            let names: Vec<String> = found
                .iter()
                .filter_map(|(id, _)| match self.prog.fns[*id].parent {
                    crate::program::Parent::Trait(t) => Some(format!("`{}`", self.prog.traits[t].name)),
                    _ => None,
                })
                .collect();
            return Err(Diag::new(self.s.at, format!("`{name}` could be from {}", names.join(" or ")))
                .help("call it as `Trait::method(&value)`"));
        }
        Ok(found.pop())
    }

    fn has_dyn(&self, this: &Ty, tr: usize) -> bool {
        let this = self.s.resolve(this);
        match this.strip_refs() {
            Ty::Dyn(of, _) => {
                let bounds = self.prog.elaborate(&[Pred::Trait(this.strip_refs().clone(), of.clone())]);
                bounds.iter().any(|p| matches!(p, Pred::Trait(_, t) if t.id == tr))
            }
            Ty::Opaque(..) => {
                self.s.bounds_of(this.strip_refs()).iter().any(|p| matches!(p, Pred::Trait(_, t) if t.id == tr))
            }
            _ => false,
        }
    }

    fn quick_fit(&self, imp: usize, this: &Ty) -> bool {
        let Ty::Adt(of, _) = &self.prog.impls[imp].self_ty else { return true };
        let mut at = self.s.shallow(this);
        loop {
            // `self` may be a `&Self`, an `Rc<Self>` or a `&Rc<Self>`.
            at = match &at {
                Ty::Ref(_, to) => self.s.shallow(to),
                Ty::Adt(id, _) if id == of => return true,
                Ty::Adt(_, args) if self.prog.is_adt(&at, "Rc") || self.prog.is_adt(&at, "Box") => {
                    self.s.shallow(&args[0])
                }
                _ => return false,
            };
        }
    }

    // Places

    fn field(&mut self, of: &ast::Expr, name: &Name, at: Span, span: Span) -> Result<Expr> {
        let base = self.expr(of, None)?;
        self.settle()?;
        if self.s.is_open(&base.ty) {
            return Err(Diag::new(base.span, format!("can't tell which type this is, to read `{name}`"))
                .help("write its type, as in `|player: &Player| ..`"));
        }
        let mut steps = Vec::new();
        let mut ty = self.s.shallow(&base.ty);
        loop {
            match &ty {
                Ty::Adt(id, args) if self.prog.adts[*id].kind == AdtKind::Struct => {
                    let i = self.prog.adts[*id].variants[0].fields.iter().position(|(n, _)| n == name);
                    if let Some(i) = i {
                        let ty = self.ctor_types(*id, 0, args).swap_remove(i);
                        let base = self.apply(base, &steps);
                        return Ok(mk(Kind::Field(base, i), ty, span));
                    }
                }
                Ty::Tuple(all) => {
                    if let Some((i, ty)) = name.parse::<usize>().ok().and_then(|i| Some((i, all.get(i)?.clone()))) {
                        let base = self.apply(base, &steps);
                        return Ok(mk(Kind::Field(base, i), ty, span));
                    }
                }
                _ => {}
            }
            let Some((next, step)) = self.deref_ty(&ty) else { break };
            steps.push(step);
            ty = next;
        }
        let shown = self.show(&base.ty);
        let diag = Diag::new(at, format!("`{shown}` has no field `{name}`"));
        let base_ty = self.s.resolve(&base.ty);
        let mut is_method = false;
        let mut at_ty = base_ty.clone();
        while !is_method {
            is_method = self.method_names(&at_ty).iter().any(|n| n == name);
            let Some((next, _)) = self.deref_ty(&at_ty) else { break };
            at_ty = next;
        }
        if is_method || self.find_method(&Ty::reference(false, ty), name)?.is_some() {
            return Err(diag.help(format!("it is a method: write `.{name}()`")));
        }
        if let Ty::Adt(id, _) = base_ty.strip_refs()
            && self.prog.adts[*id].kind == AdtKind::Struct
        {
            let fields = &self.prog.adts[*id].variants[0].fields;
            if let Some(near) = closest(name, fields.iter().map(|(n, _)| &**n)) {
                return Err(diag.help(format!("did you mean `{near}`?")));
            }
            let names: Vec<String> = fields.iter().map(|(n, _)| format!("`{n}`")).collect();
            if !names.is_empty()
                && !matches!(self.prog.mods[self.prog.adts[*id].module].root, r if r == self.prog.root("std"))
            {
                return Err(diag.help(format!("its fields are {}", names.join(", "))));
            }
        }
        Err(diag)
    }

    fn index(&mut self, of: &ast::Expr, index: &ast::Expr, span: Span) -> Result<Expr> {
        let base = self.expr(of, None)?;
        self.settle()?;
        let mut steps = Vec::new();
        let mut ty = self.s.shallow(&base.ty);
        let usize_ty = Ty::Int(IntTy::Usize);
        loop {
            let list = match &ty {
                Ty::Array(of, _) | Ty::Slice(of) => Some((**of).clone()),
                Ty::Adt(id, args) if *id == self.prog.adt("Vec") => Some(args[0].clone()),
                _ => None,
            };
            let is_text = ty == Ty::Str || self.prog.is_adt(&ty, "String");
            if list.is_some() || is_text {
                let index = self.expr(index, list.is_some().then_some(&usize_ty))?;
                let ranged = matches!(self.s.shallow(&index.ty), Ty::Adt(..));
                let place = self.apply(base, &steps);
                if ranged {
                    let (rt, whole, args) = match list {
                        Some(of) => ("slice", Ty::Slice(Rc::new(of.clone())), vec![of, index.ty.clone()]),
                        None => ("str_slice", Ty::Str, vec![index.ty.clone()]),
                    };
                    let f = FnRef { id: self.prog.rt_fn(rt), args };
                    let sig = self.prog.sig(f.id)?;
                    for pred in &sig.preds {
                        self.s.require(Subst::new(&sig.params, &f.args).pred(pred));
                    }
                    let ty = Ty::reference(false, whole.clone());
                    let place = mk(Kind::Retype(place), whole.clone(), span);
                    let arg = mk(Kind::Borrow(false, place), ty.clone(), span);
                    let call = mk(Kind::Call(f, vec![arg, index]), ty, span);
                    return Ok(mk(Kind::Deref(call), whole, span));
                }
                let Some(of) = list else {
                    return Err(Diag::new(index.span, "text can't be indexed by a number")
                        .help("use `.chars().nth(i)`, or a range of bytes"));
                };
                let index = self.coerce(index, &usize_ty)?;
                return Ok(mk(Kind::Index(place, index), of, span));
            }
            let tr = self.prog.tr("Index");
            let key = self.s.fresh();
            let of = TraitRef { id: tr, args: Rc::from([key.clone()]) };
            if matches!(ty, Ty::Adt(..)) && self.s.holds(&Pred::Trait(ty.clone(), of.clone())) != Tri::No {
                let index = self.expr(index, None)?;
                self.s.unify(&key, &index.ty);
                self.s.require(Pred::Trait(ty.clone(), of.clone()));
                let output = self.s.norm(&Ty::Proj(Rc::new(ty.clone()), of, "Output".into()));
                let base = self.apply(base, &steps);
                let f = FnRef { id: self.prog.trait_fn("Index", "index"), args: vec![ty, key] };
                return Ok(mk(Kind::IndexCall { base, index, of: f }, output, span));
            }
            let Some((next, step)) = self.deref_ty(&ty) else { break };
            steps.push(step);
            ty = next;
        }
        Err(Diag::new(span, format!("`{}` can't be indexed", self.show(&base.ty))))
    }

    /// `(a, b) = (b, a)`, as a `let` with an assignment for each part.
    fn assign_parts(&mut self, to: &ast::Expr, value: &ast::Expr, span: Span) -> Result<Expr> {
        let mut parts = Vec::new();
        let pat = parts_pattern(to, &mut parts)?;
        let init = Some(value.clone());
        let mut stmts = vec![ast::Stmt::Let { pat, ty: None, init, els: None, span }];
        for (name, to) in parts {
            let value = ast::Expr { kind: Box::new(ExprKind::Path(simple_path(name, to.span))), span: to.span };
            let kind = Box::new(ExprKind::Assign(to.clone(), value));
            stmts.push(ast::Stmt::Expr(ast::Expr { kind, span: to.span }, true));
        }
        let block = ExprKind::Block(ast::Block { stmts, tail: None, span }, None);
        self.expr(&ast::Expr { kind: Box::new(block), span }, None)
    }

    // Operators

    fn unary(&mut self, op: UnOp, of: &ast::Expr, want: Option<&Ty>, span: Span) -> Result<Expr> {
        if op == UnOp::Deref {
            let e = self.expr(of, None)?;
            self.settle()?;
            let ty = self.s.shallow(&e.ty);
            let refused = Diag::new(span, format!("`{}` can't be dereferenced", self.show(&ty)));
            let can = match &ty {
                Ty::Ref(..) => true,
                Ty::Adt(id, _) => !matches!(self.prog.adts[*id].kind, AdtKind::Class(_)),
                _ => false,
            };
            let Some((_, step)) = self.deref_ty(&ty).filter(|_| can) else { return Err(refused) };
            return Ok(self.apply(e, &[step]));
        }
        let mut e = self.expr(of, want)?;
        self.settle()?;
        while matches!(self.s.shallow(&e.ty), Ty::Ref(..)) {
            e = self.apply(e, &[Step::Ref]);
        }
        let ty = self.s.shallow(&e.ty);
        if op == UnOp::Neg {
            if let Kind::Lit(Lit::Int(n)) = &mut *e.kind {
                *n = -*n;
                e.span = span;
                return Ok(e);
            }
            if let Ty::Int(t) = &ty
                && !t.signed()
            {
                bail!(span, "`{}` can't be negative", t.name());
            }
        }
        let builtin = if op == UnOp::Neg { self.s.is_number(&ty) } else { ty == Ty::Bool || self.s.is_int(&ty) };
        if builtin {
            let op = if op == UnOp::Neg { Un::Neg } else { Un::Not };
            return Ok(mk(Kind::Unary(op, e), ty, span));
        }
        let (tr, f) = if op == UnOp::Neg { ("Neg", "neg") } else { ("Not", "not") };
        self.op_call(tr, f, vec![e], span)
    }

    /// Calls an operator's trait.
    fn op_call(&mut self, tr: &str, f: &str, args: Vec<Expr>, span: Span) -> Result<Expr> {
        let types: Vec<Ty> = args.iter().map(|a| a.ty.clone()).collect();
        let of = TraitRef { id: self.prog.tr(tr), args: types[1..].into() };
        let pred = Pred::Trait(types[0].clone(), of.clone());
        self.s.at = span;
        if self.s.holds(&pred) == Tri::No {
            return Err(self.no_operator(tr, &types, span));
        }
        self.s.require(pred);
        let output = self.s.norm(&Ty::Proj(Rc::new(types[0].clone()), of, "Output".into()));
        let f = FnRef { id: self.prog.trait_fn(tr, f), args: types };
        self.settle()?;
        Ok(mk(Kind::Call(f, args), output, span))
    }

    fn no_operator(&mut self, tr: &str, types: &[Ty], span: Span) -> Diag {
        let shown: Vec<String> = types.iter().map(|t| self.show(t)).collect();
        if types.len() == 1 {
            return Diag::new(span, format!("`{}` doesn't implement `{tr}`", shown[0]));
        }
        let diag = Diag::new(span, format!("`{}` and `{}` don't work together here", shown[0], shown[1]));
        let numbers = types.iter().all(|t| self.s.is_number(t.strip_refs()));
        if numbers {
            return diag
                .help(format!("Rust never converts numbers by itself: use `as {}`", shown[0].trim_start_matches('&')));
        }
        if types.iter().any(|t| self.prog.is_adt(t, "Option")) {
            return diag.help("one of them may be `None`: take the value out first");
        }
        diag.help(format!("this needs `impl {tr}<{}> for {}`", shown[1], shown[0]))
    }

    fn binary(&mut self, op: BinOp, a: &ast::Expr, b: &ast::Expr, want: Option<&Ty>, span: Span) -> Result<Expr> {
        if matches!(op, BinOp::And | BinOp::Or) {
            let a = self.expr_to(a, &Ty::Bool)?;
            let b = self.expr_to(b, &Ty::Bool)?;
            return Ok(mk(Kind::Binary(op, a, b), Ty::Bool, span));
        }
        let compares = matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge);
        let shifts = matches!(op, BinOp::Shl | BinOp::Shr);
        // A wanted number type is a good guess for a number's operands.
        let want = want.map(|t| self.s.shallow(t)).filter(|t| !compares && matches!(t, Ty::Int(_) | Ty::F32 | Ty::F64));
        let left = self.expr(a, want.as_ref())?;
        self.settle()?;
        let peeled = self.s.resolve(&left.ty).strip_refs().clone();
        let guess = if shifts {
            None
        } else if self.s.is_number(&peeled) && (compares || !matches!(&*b.kind, ExprKind::Path(_))) {
            Some(peeled.clone())
        } else if compares {
            Some(self.s.shallow(&left.ty))
        } else {
            None
        };
        let guess = guess.filter(|t| !self.s.is_open(t));
        let right = self.expr(b, guess.as_ref())?;
        self.settle()?;
        if compares { self.compare(op, left, right, span) } else { self.arithmetic(op, left, right, span) }
    }

    fn peel(&mut self, mut e: Expr) -> Expr {
        while matches!(self.s.shallow(&e.ty), Ty::Ref(..)) {
            e = self.apply(e, &[Step::Ref]);
        }
        e
    }

    fn arithmetic(&mut self, op: BinOp, left: Expr, right: Expr, span: Span) -> Result<Expr> {
        let (l, r) = (self.s.resolve(&left.ty).strip_refs().clone(), self.s.resolve(&right.ty).strip_refs().clone());
        let shifts = matches!(op, BinOp::Shl | BinOp::Shr);
        let bits = matches!(op, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor);
        let both = |s: &Solver, f: fn(&Solver, &Ty) -> bool| f(s, &l) && (f(s, &r) || s.is_open(&r));
        if shifts && both(&self.s, |s, t| s.is_int(t)) {
            let (left, right) = (self.peel(left), self.peel(right));
            let ty = left.ty.clone();
            return Ok(mk(Kind::Binary(op, left, right), ty, span));
        }
        let builtin = if bits {
            both(&self.s, |s, t| s.is_int(t)) || both(&self.s, |s, t| s.shallow(t) == Ty::Bool)
        } else {
            !shifts && both(&self.s, |s, t| s.is_number(t))
        };
        if builtin || (self.s.is_open(&l) && self.s.is_number(&r)) {
            if !self.s.unify(&l, &r) {
                return Err(self.no_operator("Add", &[l, r], span));
            }
            let (left, right) = (self.peel(left), self.peel(right));
            return Ok(mk(Kind::Binary(op, left, right), l, span));
        }
        if self.s.is_open(&l) {
            return Err(Diag::new(left.span, "can't tell which type this is").help("write it, as in `|x: i32| ..`"));
        }
        let mut right = right;
        if op == BinOp::Add && self.prog.is_adt(&l, "String") {
            right = self.try_coerce(right, &Ty::reference(false, Ty::Str)).unwrap_or_else(|e| e);
        }
        let (tr, f) = op_trait(op);
        self.op_call(tr, f, vec![left, right], span)
    }

    fn compare(&mut self, op: BinOp, mut left: Expr, mut right: Expr, span: Span) -> Result<Expr> {
        let is_ref = |c: &Self, e: &Expr| matches!(c.s.shallow(&e.ty), Ty::Ref(..));
        let (l, r) = (self.s.resolve(&left.ty).strip_refs().clone(), self.s.resolve(&right.ty).strip_refs().clone());
        let text = |c: &Self, t: &Ty| *t == Ty::Str || c.prog.is_adt(t, "String");
        let scalar = |c: &Self, t: &Ty| c.s.is_number(t) || matches!(t, Ty::Bool | Ty::Char);
        let builtin = (text(self, &l) && text(self, &r))
            || ((scalar(self, &l) || scalar(self, &r)) && {
                let same_depth = depth(&self.s.resolve(&left.ty)) == depth(&self.s.resolve(&right.ty));
                if !same_depth && !self.s.is_open(&r) && !self.s.is_open(&l) {
                    let (a, b) = (left.ty.clone(), right.ty.clone());
                    return Err(Diag::new(span, format!("can't compare `{}` with `{}`", self.show(&a), self.show(&b)))
                        .help("add a `*` or a `&` so that both are values or both are references"));
                }
                self.s.unify(&l, &r)
            });
        if builtin {
            let (left, right) = (self.peel(left), self.peel(right));
            return Ok(mk(Kind::Binary(op, left, right), Ty::Bool, span));
        }
        while is_ref(self, &left) && is_ref(self, &right) {
            left = self.apply(left, &[Step::Ref]);
            right = self.apply(right, &[Step::Ref]);
        }
        let list = |c: &Self, t: &Ty| match c.s.shallow(t) {
            Ty::Array(of, _) | Ty::Slice(of) => Some((*of).clone()),
            Ty::Adt(id, args) if id == c.prog.adt("Vec") => Some(args[0].clone()),
            _ => None,
        };
        let borrow = |e: Expr| {
            let (ty, at) = (Ty::reference(false, e.ty.clone()), e.span);
            mk(Kind::Borrow(false, e), ty, at)
        };
        let equality = matches!(op, BinOp::Eq | BinOp::Ne);
        let (l, r) = (self.s.resolve(&left.ty), self.s.resolve(&right.ty));
        self.s.at = span;
        let call = if equality && let (Some(x), Some(y)) = (list(self, l.strip_refs()), list(self, r.strip_refs())) {
            let (left, right) = (self.peel(left), self.peel(right));
            let whole = |of: &Ty| Ty::Slice(Rc::new(of.clone()));
            let left = borrow(mk(Kind::Retype(left), whole(&x), span));
            let right = borrow(mk(Kind::Retype(right), whole(&y), span));
            let of = TraitRef { id: self.prog.tr("PartialEq"), args: Rc::from([y.clone()]) };
            self.s.require(Pred::Trait(x.clone(), of));
            mk(
                Kind::Call(FnRef { id: self.prog.rt_fn("list_eq"), args: vec![x, y] }, vec![left, right]),
                Ty::Bool,
                span,
            )
        } else {
            let tr = if equality { "PartialEq" } else { "PartialOrd" };
            let pred = Pred::Trait(l.clone(), TraitRef { id: self.prog.tr(tr), args: Rc::from([r.clone()]) });
            if self.s.holds(&pred) == Tri::No {
                if self.s.unify(&l, &r) {
                    return Err(self.unmet(&pred, span));
                }
                return Err(self.no_operator(tr, &[l, r], span));
            }
            self.s.require(pred);
            let f = match op {
                BinOp::Lt => "lt",
                BinOp::Le => "le",
                BinOp::Gt => "gt",
                BinOp::Ge => "ge",
                _ => "eq",
            };
            let f = FnRef { id: self.prog.trait_fn(tr, f), args: vec![l, r] };
            mk(Kind::Call(f, vec![borrow(left), borrow(right)]), Ty::Bool, span)
        };
        self.settle()?;
        Ok(if op == BinOp::Ne { mk(Kind::Unary(Un::Not, call), Ty::Bool, span) } else { call })
    }

    fn assign_op(&mut self, op: BinOp, to: &ast::Expr, value: &ast::Expr, span: Span) -> Result<Expr> {
        let mut place = self.expr(to, None)?;
        self.settle()?;
        self.make_mut(&mut place)?;
        let ty = self.s.shallow(&place.ty);
        let shifts = matches!(op, BinOp::Shl | BinOp::Shr);
        let want = (self.s.is_number(&ty) && !shifts).then(|| ty.clone());
        let value = self.expr(value, want.as_ref())?;
        self.settle()?;
        let r = self.s.resolve(&value.ty).strip_refs().clone();
        let text = self.prog.is_adt(&ty, "String") && op == BinOp::Add;
        if text && (r == Ty::Str || self.prog.is_adt(&r, "String")) && matches!(self.s.shallow(&value.ty), Ty::Ref(..))
        {
            let value = self.peel(value);
            return Ok(mk(Kind::AssignOp(op, place, value), Ty::unit(), span));
        }
        let scalar = self.s.is_number(&ty) || ty == Ty::Bool;
        let scalar_right = self.s.is_number(&r) || r == Ty::Bool || self.s.is_open(&r);
        if scalar && scalar_right {
            if !shifts && !self.s.unify(&ty, &r) {
                return Err(self.no_operator("Add", &[ty, r], span));
            }
            let value = self.peel(value);
            return Ok(mk(Kind::AssignOp(op, place, value), Ty::unit(), span));
        }
        let (tr, f) = op_trait(op);
        let (tr, f) = (format!("{tr}Assign"), format!("{f}_assign"));
        let types = vec![place.ty.clone(), value.ty.clone()];
        let pred = Pred::Trait(types[0].clone(), TraitRef { id: self.prog.tr(&tr), args: types[1..].into() });
        self.s.at = span;
        if self.s.holds(&pred) == Tri::No {
            return Err(self.no_operator(&tr, &types, span));
        }
        self.s.require(pred);
        let this = Ty::reference(true, place.ty.clone());
        let arg = mk(Kind::Borrow(true, place), this, span);
        let f = FnRef { id: self.prog.trait_fn(&tr, &f), args: types };
        Ok(mk(Kind::Call(f, vec![arg, value]), Ty::unit(), span))
    }

    fn cast(&mut self, of: &ast::Expr, ty: &TyAst, span: Span) -> Result<Expr> {
        let to = self.lower(ty)?;
        let e = self.expr(of, matches!(to, Ty::Int(_)).then_some(&to))?;
        self.settle()?;
        let from = self.s.shallow(&e.ty);
        let units = matches!(&from, Ty::Adt(id, _) if self.prog.adts[*id].is_units() && !self.prog.adts[*id].native);
        let ok = match &to {
            Ty::Int(_) => self.s.is_number(&from) || matches!(from, Ty::Bool | Ty::Char) || units,
            Ty::F32 | Ty::F64 => self.s.is_number(&from),
            Ty::Char => from == Ty::Int(IntTy::U8) || self.s.is_int_var(&from) || from == Ty::Char,
            Ty::Infer(_) => false,
            _ => return self.coerce(e, &to),
        };
        if !ok {
            let diag = Diag::new(span, format!("`{}` can't be cast to `{}`", self.show(&from), self.show(&to)));
            return Err(match (&from, &to) {
                (_, Ty::Char) => diag.help("use `char::from_u32(..)`"),
                (Ty::Ref(..), _) => diag.help("add a `*` to cast the value"),
                (f, _) if self.prog.is_adt(f, "String") => diag.help("use `.parse()`"),
                _ => diag,
            });
        }
        if to == Ty::Char {
            self.s.unify(&from, &Ty::Int(IntTy::U8));
        }
        Ok(mk(Kind::Cast(e), to, span))
    }

    fn range(
        &mut self,
        lo: &Option<ast::Expr>,
        hi: &Option<ast::Expr>,
        inclusive: bool,
        want: Option<&Ty>,
        span: Span,
    ) -> Result<Expr> {
        let name = match (lo.is_some(), hi.is_some(), inclusive) {
            (true, true, false) => "Range",
            (true, true, true) => "RangeInclusive",
            (true, false, _) => "RangeFrom",
            (false, true, false) => "RangeTo",
            (false, true, true) => "RangeToInclusive",
            (false, false, _) => "RangeFull",
        };
        let adt = self.prog.adt(name);
        let of = match want.map(|t| self.s.shallow(t)) {
            Some(Ty::Adt(id, args)) if id == adt && !args.is_empty() => args[0].clone(),
            Some(t @ Ty::Int(_)) => t,
            _ => self.s.fresh(),
        };
        let mut fields = Vec::new();
        for e in [lo, hi].into_iter().flatten() {
            let value = self.expr_to(e, &of)?;
            fields.push((fields.len(), value));
        }
        let args: Vec<Ty> = if fields.is_empty() { vec![] } else { vec![of] };
        Ok(mk(Kind::Adt { adt, variant: 0, fields, base: None }, Ty::Adt(adt, args.into()), span))
    }

    fn struct_literal(
        &mut self,
        path: &ast::Path,
        fields: &[(Name, ast::Expr, Span)],
        base: &Option<ast::Expr>,
        want: Option<&Ty>,
        span: Span,
    ) -> Result<Expr> {
        let (adt, variant, targs) = self.adt_path(path)?;
        let ty = Ty::Adt(adt, targs.clone().into());
        if let Some(want) = want {
            // A hint only: a mismatch shows where the value is used.
            self.s.unify(&ty, want);
        }
        let types = self.ctor_types(adt, variant, &targs);
        if self.prog.adts[adt].native {
            let name = &self.prog.adts[adt].name;
            return Err(Diag::new(span, format!("a `{name}` can't be written as a struct"))
                .help(format!("use `{name}::new(..)`, or another of its functions")));
        }
        let def = &self.prog.adts[adt].variants[variant];
        let mut out: Vec<(usize, Expr)> = Vec::new();
        for (name, value, at) in fields {
            let Some(i) = def.fields.iter().position(|(n, _)| n == name) else {
                let diag = Diag::new(*at, format!("`{}` has no field `{name}`", def.name));
                let near = closest(name, def.fields.iter().map(|(n, _)| &**n));
                return Err(match near {
                    Some(near) => diag.help(format!("did you mean `{near}`?")),
                    None => diag,
                });
            };
            if out.iter().any(|(j, _)| *j == i) {
                bail!(*at, "the field `{name}` is given twice");
            }
            out.push((i, self.expr_to(value, &types[i])?));
        }
        let base = match base {
            Some(base) => Some(self.expr_to(base, &ty)?),
            None => {
                let missing: Vec<String> = def
                    .fields
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !out.iter().any(|(j, _)| j == i))
                    .map(|(_, (n, _))| format!("`{n}`"))
                    .collect();
                if !missing.is_empty() {
                    let s = if missing.len() == 1 { "" } else { "s" };
                    bail!(path.span, "`{}` lacks the field{s} {}", def.name, missing.join(", "));
                }
                None
            }
        };
        Ok(mk(Kind::Adt { adt, variant, fields: out, base }, ty, span))
    }

    /// The struct or variant that a path names, with its type's arguments.
    pub fn adt_path(&mut self, path: &ast::Path) -> Result<(usize, usize, Vec<Ty>)> {
        let names: Vec<Name> = path.segs.iter().map(|s| s.name.clone()).collect();
        let generic = path.qself.is_some() || &*names[0] == "Self";
        if !generic && let Some(Binding::Variant(id, v)) = self.prog.lookup_names(self.scope.module, &names, false) {
            return Ok((id, v, self.s.fresh_for(&self.prog.adts[id].params)));
        }
        if generic && names.len() == 2 {
            let mut front = path.clone();
            front.segs.pop();
            let span = front.span;
            if let Ty::Adt(id, args) = self.lower(&TyAst { kind: ast::TyKind::Path(front), span })?
                && let Some(v) = self.prog.adts[id].variants.iter().position(|v| v.name == names[1])
            {
                return Ok((id, v, args.to_vec()));
            }
            bail!(path.span, "can't find the variant `{}`", names[1]);
        }
        if !generic && names.len() > 1 {
            // An alias of an enum, as in `type S = State; S::On { .. }`.
            let mut front = path.clone();
            front.segs.pop();
            let span = front.span;
            if let Ok(Ty::Adt(id, args)) = self.lower(&TyAst { kind: ast::TyKind::Path(front), span })
                && let Some(v) = self.prog.adts[id].variants.iter().position(|v| v.name == names[names.len() - 1])
            {
                return Ok((id, v, args.to_vec()));
            }
        }
        match self.lower(&TyAst { kind: ast::TyKind::Path(path.clone()), span: path.span })? {
            Ty::Adt(id, args) if self.prog.adts[id].kind == AdtKind::Struct => Ok((id, 0, args.to_vec())),
            ty => Err(Diag::new(path.span, format!("`{}` isn't a struct or a variant", self.show(&ty)))),
        }
    }

    // Control flow

    pub fn block(&mut self, block: &ast::Block, want: Option<&Ty>) -> Result<Expr> {
        let saved = (self.scope.module, self.traits.clone());
        if let Some(id) = self.prog.blocks.get(&block.span.lo) {
            self.scope.module = *id;
            self.traits = Rc::new(self.prog.traits_in_scope(*id));
        }
        let out = self.scoped(|c| {
            let mut stmts = Vec::new();
            let mut diverges = false;
            for stmt in &block.stmts {
                let stmt = c.stmt(stmt)?;
                diverges |= match &stmt {
                    Stmt::Expr(e) => c.s.shallow(&e.ty) == Ty::Never,
                    Stmt::Let(_, Some(e), _) => c.s.shallow(&e.ty) == Ty::Never,
                    _ => false,
                };
                stmts.push(stmt);
            }
            let tail = block.tail.as_ref().map(|e| c.expr(e, want)).transpose()?;
            let tail = match (tail, want) {
                (Some(tail), Some(want)) => Some(c.try_coerce(tail, want).unwrap_or_else(|e| e)),
                (tail, _) => tail,
            };
            let ty = match &tail {
                _ if diverges => Ty::Never,
                // A coercion doesn't change what a diverging tail is.
                Some(tail) => tail.ty.clone(),
                None => Ty::unit(),
            };
            Ok(mk(Kind::Block(stmts, tail, None), ty, block.span))
        });
        (self.scope.module, self.traits) = saved;
        out
    }

    fn stmt(&mut self, stmt: &ast::Stmt) -> Result<Stmt> {
        match stmt {
            ast::Stmt::Expr(e, semi) => {
                let value = self.expr(e, (!semi).then_some(&Ty::unit()))?;
                // Nothing says what `Err(..)?;` would give if it went on.
                if let ExprKind::Try(of) = &*e.kind
                    && let ExprKind::Call(f, _) = &*of.kind
                    && matches!(&*f.kind, ExprKind::Path(p) if p.segs.last().is_some_and(|s| &*s.name == "Err"))
                    && self.s.is_open(&value.ty)
                {
                    self.s.unify(&value.ty, &Ty::unit());
                }
                Ok(Stmt::Expr(if *semi { value } else { self.coerce(value, &Ty::unit())? }))
            }
            ast::Stmt::Let { pat, ty, init, els, span } => {
                let ty = ty.as_ref().map(|t| self.lower(t)).transpose()?;
                let Some(init) = init else {
                    let ast::PatKind::Path(path) = &pat.kind else {
                        let ast::PatKind::Bind { name, mutable, .. } = &pat.kind else {
                            bail!(*span, "a pattern needs a value");
                        };
                        let ty = ty.unwrap_or_else(|| self.s.fresh());
                        let local = self.declare(name, ty.clone(), *mutable, true);
                        let kind = PatKind::Bind { local, by_ref: None, sub: None };
                        return Ok(Stmt::Let(Pat { ty, span: pat.span, kind }, None, None));
                    };
                    let ty = ty.unwrap_or_else(|| self.s.fresh());
                    let local = self.declare(&path.segs[0].name, ty.clone(), false, true);
                    let kind = PatKind::Bind { local, by_ref: None, sub: None };
                    return Ok(Stmt::Let(Pat { ty, span: pat.span, kind }, None, None));
                };
                let value = match &ty {
                    Some(ty) => self.expr_to(init, ty)?,
                    None => self.expr(init, None)?,
                };
                let els = match els {
                    Some(els) => {
                        let els = self.block(els, None)?;
                        if self.s.shallow(&els.ty) != Ty::Never {
                            return Err(Diag::new(els.span, "this `else` has to leave the block")
                                .help("end it with `return`, `break`, `continue` or a panic"));
                        }
                        Some(els)
                    }
                    None => None,
                };
                let ty = ty.unwrap_or_else(|| value.ty.clone());
                let pat = self.pattern(pat, &ty)?;
                Ok(Stmt::Let(pat, Some(value), els))
            }
        }
    }

    fn enter_loop(&mut self, label: Option<Name>, value: Option<Ty>, is_block: bool) -> usize {
        self.next_label += 1;
        self.loops.push(LoopCx { label, id: self.next_label, value, broken: false, is_block });
        self.next_label
    }

    fn find_loop(&self, label: Option<&Name>, breaks: bool, span: Span) -> Result<usize> {
        let found = self.loops.iter().rposition(|l| match label {
            Some(label) => l.label.as_ref() == Some(label),
            None => !l.is_block,
        });
        match (found, label) {
            (Some(i), _) if self.loops[i].is_block && !breaks => bail!(span, "`continue` needs a loop, not a block"),
            (Some(i), _) => Ok(i),
            (None, Some(label)) => bail!(span, "there is no loop `'{label}` around this"),
            (None, None) => bail!(span, "this isn't in a loop"),
        }
    }

    fn if_expr(
        &mut self,
        cond: &ast::Expr,
        then: &ast::Expr,
        els: Option<&ast::Expr>,
        want: Option<&Ty>,
        span: Span,
    ) -> Result<Expr> {
        let unit = Ty::unit();
        let mut merge = Merge::new(if els.is_some() { want } else { None });
        if els.is_none() {
            merge.is = Some(unit.clone());
        }
        let (cond, then) = self.scoped(|c| {
            let cond = c.expr_to(cond, &Ty::Bool)?;
            let then = c.expr(then, merge.want())?;
            Ok((cond, merge.add(c, then)?))
        })?;
        let Some(els) = els else {
            return Ok(mk(Kind::If(cond, then, None), unit, span));
        };
        let els = self.expr(els, merge.want())?;
        let els = merge.add(self, els)?;
        Ok(mk(Kind::If(cond, then, Some(els)), merge.ty(), span))
    }

    fn for_loop(
        &mut self,
        pat: &ast::Pat,
        over: &ast::Expr,
        body: &ast::Block,
        label: &Option<Name>,
        span: Span,
    ) -> Result<Expr> {
        let over = self.expr(over, None)?;
        self.s.at = over.span;
        let into = TraitRef { id: self.prog.tr("IntoIterator"), args: Rc::from([]) };
        self.s.require(Pred::Trait(over.ty.clone(), into.clone()));
        self.settle()?;
        let iter = self.s.norm(&Ty::Proj(Rc::new(over.ty.clone()), into, "IntoIter".into()));
        let tr = TraitRef { id: self.prog.tr("Iterator"), args: Rc::from([]) };
        let item = self.s.norm(&Ty::Proj(Rc::new(iter.clone()), tr, "Item".into()));
        self.settle()?;
        let into = FnRef { id: self.prog.trait_fn("IntoIterator", "into_iter"), args: vec![over.ty.clone()] };
        let next = FnRef { id: self.prog.trait_fn("Iterator", "next"), args: vec![iter] };
        self.scoped(|c| {
            let pat = c.pattern(pat, &item)?;
            let label = c.enter_loop(label.clone(), None, false);
            let body = c.block(body, Some(&Ty::unit()))?;
            let body = c.coerce(body, &Ty::unit())?;
            c.loops.pop();
            Ok(mk(Kind::For { pat, over, item, into, next, body, label }, Ty::unit(), span))
        })
    }

    fn closure(
        &mut self,
        params: &[(ast::Pat, Option<TyAst>)],
        ret: Option<&TyAst>,
        body: &ast::Expr,
        is_move: bool,
        want: Option<&Ty>,
        span: Span,
    ) -> Result<Expr> {
        let sig = want.and_then(|w| self.expected_sig(w));
        let mut types = Vec::new();
        for (i, (_, ty)) in params.iter().enumerate() {
            let hint = sig.as_ref().and_then(|(p, _)| p.get(i).cloned());
            types.push(match (ty, hint) {
                (Some(ty), hint) => {
                    let ty = self.lower(ty)?;
                    if let Some(hint) = hint
                        && !self.s.unify(&ty, &hint)
                    {
                        let at = params[i].0.span;
                        return Err(self.mismatch(at, &ty, &hint));
                    }
                    ty
                }
                (None, Some(hint)) => hint,
                (None, None) => self.s.fresh(),
            });
        }
        if let Some((p, _)) = &sig
            && p.len() != params.len()
        {
            let s = if p.len() == 1 { "" } else { "s" };
            bail!(span, "this closure should take {} argument{s}, but takes {}", p.len(), params.len());
        }
        let ret = match (ret, sig) {
            (Some(ty), _) => self.lower(ty)?,
            (None, Some((_, ret))) => ret,
            (None, None) => self.s.fresh(),
        };
        let saved_ret = std::mem::replace(&mut self.ret, ret.clone());
        let saved_loops = std::mem::take(&mut self.loops);
        let out = self.scoped(|c| {
            let mut pats = Vec::new();
            for ((pat, _), ty) in params.iter().zip(&types) {
                pats.push(c.pattern(pat, ty)?);
            }
            let body = c.expr_to(body, &ret)?;
            if c.s.shallow(&body.ty) == Ty::Never && c.s.is_open(&ret) {
                c.s.unify(&ret, &Ty::unit());
            }
            Ok((pats, body))
        });
        self.ret = saved_ret;
        self.loops = saved_loops;
        let (params, body) = out?;
        let ty = Ty::Fn(types.into(), Rc::new(ret));
        Ok(mk(Kind::Closure { params, body, is_move }, ty, span))
    }

    /// What a closure is expected to take and give, from its type or a bound on it.
    fn expected_sig(&mut self, want: &Ty) -> Option<(Vec<Ty>, Ty)> {
        let want = self.s.shallow(want);
        if let Some((params, ret)) = self.s.fn_sig(&want) {
            return Some((params.iter().map(|t| self.s.norm(t)).collect(), self.s.norm(&ret)));
        }
        let Ty::Infer(_) = want else { return None };
        let found = self.s.pending.iter().find_map(|(p, _)| match p {
            Pred::Fn(ty, params, ret) if self.s.shallow(ty) == want => Some((params.clone(), ret.clone())),
            _ => None,
        })?;
        Some((found.0.iter().map(|t| self.s.norm(t)).collect(), self.s.norm(&found.1)))
    }

    fn try_expr(&mut self, of: &ast::Expr, span: Span) -> Result<Expr> {
        let e = self.expr(of, None)?;
        self.settle()?;
        let ty = self.s.shallow(&e.ty);
        let ret = self.s.shallow(&self.ret);
        let (option, result) = (self.prog.adt("Option"), self.prog.adt("Result"));
        match &ty {
            Ty::Adt(id, args) if *id == option => {
                let any = self.s.fresh();
                if !self.s.unify(&ret, &Ty::Adt(option, Rc::from([any]))) {
                    return Err(Diag::new(
                        span,
                        format!("this function returns `{}`, so `?` can't give `None`", self.show(&ret)),
                    )
                    .help("return an `Option`, or use `if let` or `.ok_or(..)?`"));
                }
                Ok(mk(Kind::Try { of: e, from: None }, args[0].clone(), span))
            }
            Ty::Adt(id, args) if *id == result => {
                let (ok, err) = (self.s.fresh(), self.s.fresh());
                if !self.s.unify(&ret, &Ty::Adt(result, Rc::from([ok, err.clone()]))) {
                    return Err(Diag::new(
                        span,
                        format!("this function returns `{}`, so `?` can't return the error", self.show(&ret)),
                    )
                    .help("return a `Result`, or handle the error with `match`"));
                }
                if self.s.is_open(&err) {
                    self.s.unify(&err, &args[1]);
                }
                let tr = TraitRef { id: self.prog.tr("From"), args: Rc::from([args[1].clone()]) };
                self.s.at = span;
                self.s.require(Pred::Trait(err.clone(), tr));
                let from = FnRef { id: self.prog.trait_fn("From", "from"), args: vec![err, args[1].clone()] };
                Ok(mk(Kind::Try { of: e, from: Some(from) }, args[0].clone(), span))
            }
            _ => Err(Diag::new(span, format!("`?` works on `Option` and `Result`, not on `{}`", self.show(&ty)))),
        }
    }

    // Macros

    fn rt_call(&mut self, name: &str, args: Vec<Expr>, ty: Ty, span: Span) -> Expr {
        mk(Kind::Call(FnRef { id: self.prog.rt_fn(name), args: Vec::new() }, args), ty, span)
    }

    fn macro_call(&mut self, name: &str, args: &[ast::MacroArg], want: Option<&Ty>, span: Span) -> Result<Expr> {
        let string = Ty::Adt(self.prog.adt("String"), Rc::from([]));
        Ok(match name {
            "vec" => self.vec_macro(&args[0].expr, want, span)?,
            "format" | "format_args" => self.format(args, "", span)?,
            "concat" => {
                let mut out = String::new();
                for arg in args {
                    match &*arg.expr.kind {
                        ExprKind::Lit(ast::Lit::Str(s)) => out.push_str(s),
                        ExprKind::Lit(ast::Lit::Char(c)) => out.push(*c),
                        ExprKind::Lit(ast::Lit::Bool(b)) => out.push_str(&b.to_string()),
                        ExprKind::Lit(ast::Lit::Int(n, _)) => out.push_str(&n.to_string()),
                        ExprKind::Lit(ast::Lit::Float(x, _)) => out.push_str(x),
                        _ => bail!(arg.expr.span, "`concat!` joins literals only"),
                    }
                }
                let str_ref = Ty::Ref(false, Rc::new(Ty::Str));
                mk(Kind::Lit(Lit::Str(out.into())), str_ref, span)
            }
            "print" | "eprint" | "println" | "eprintln" => {
                let text = if args.is_empty() { self.text("", span) } else { self.format(args, "", span)? };
                self.rt_call(name, vec![text], Ty::unit(), span)
            }
            "panic" | "unreachable" | "todo" | "unimplemented" => {
                let (alone, before) = match name {
                    "panic" => ("explicit panic", ""),
                    "unreachable" => {
                        ("internal error: entered unreachable code", "internal error: entered unreachable code: ")
                    }
                    "todo" => ("not yet implemented", "not yet implemented: "),
                    _ => ("not implemented", "not implemented: "),
                };
                let text = if args.is_empty() { self.text(alone, span) } else { self.format(args, before, span)? };
                self.rt_call("panic", vec![text], Ty::Never, span)
            }
            "assert" | "debug_assert" => {
                let Some(first) = args.first() else { bail!(span, "`{name}!` needs a condition") };
                let cond = self.expr_to(&first.expr, &Ty::Bool)?;
                let text = if args.len() > 1 {
                    self.format(&args[1..], "", span)?
                } else {
                    self.text(&format!("assertion failed: {}", self.prog.sources.text(first.expr.span)), span)
                };
                let fail = self.rt_call("panic", vec![text], Ty::Never, span);
                let not = mk(Kind::Unary(Un::Not, cond), Ty::Bool, span);
                mk(Kind::If(not, fail, None), Ty::unit(), span)
            }
            "assert_eq" | "assert_ne" | "debug_assert_eq" | "debug_assert_ne" => {
                self.assert_eq(name.ends_with("ne"), args, span)?
            }
            "write" | "writeln" => {
                let Some(to) = args.first() else { bail!(span, "`{name}!` needs somewhere to write") };
                let to = self.expr(&to.expr, None)?;
                let mut args = args[1..].to_vec();
                let line = name == "writeln";
                if args.is_empty() {
                    args.push(ast::MacroArg { name: None, expr: str_expr("", span) });
                }
                let text = self.format_with(&args, "", if line { "\n" } else { "" }, span)?;
                let (at, ty) = (span, Ty::reference(false, string.clone()));
                let text = mk(Kind::Borrow(false, text), ty, at);
                let out = self.method(to, &"write_str".into(), span, &[], &[str_expr("", span)], want, span)?;
                let Expr { kind, ty, .. } = out;
                let Kind::Call(f, mut all) = *kind else { bail!(span, "can't write to this") };
                all[1] = mk(Kind::Retype(text), Ty::reference(false, Ty::Str), span);
                mk(Kind::Call(f, all), ty, span)
            }
            _ => {
                return Err(Diag::new(span, "`luau!` has to be a function's whole body")
                    .help("write `fn name(x: f64) -> f64 { luau!(\"math.noise($x)\") }`, and call that"));
            }
        })
    }

    fn text(&mut self, text: &str, span: Span) -> Expr {
        let ty = Ty::Adt(self.prog.adt("String"), Rc::from([]));
        mk(Kind::Lit(Lit::Str(text.into())), ty, span)
    }

    fn vec_macro(&mut self, body: &ast::Expr, want: Option<&Ty>, span: Span) -> Result<Expr> {
        let vec = self.prog.adt("Vec");
        let of = match want.map(|t| self.s.shallow(t)) {
            Some(Ty::Adt(id, args)) if id == vec => args[0].clone(),
            _ => self.s.fresh(),
        };
        let ty = Ty::Adt(vec, Rc::from([of.clone()]));
        if let ExprKind::Repeat(value, n) = &*body.kind {
            let value = self.expr_to(value, &of)?;
            let n = self.expr_to(n, &Ty::Int(IntTy::Usize))?;
            let clone = TraitRef { id: self.prog.tr("Clone"), args: Rc::from([]) };
            self.s.at = value.span;
            self.s.require(Pred::Trait(of.clone(), clone));
            let f = FnRef { id: self.prog.rt_fn("from_elem"), args: vec![of] };
            return Ok(mk(Kind::Call(f, vec![value, n]), ty, span));
        }
        let slice = Ty::Slice(Rc::new(of));
        let array = self.expr(body, Some(&slice))?;
        Ok(mk(Kind::Retype(array), ty, span))
    }

    /// `assert_eq!`, as the `match` that Rust expands it to.
    fn assert_eq(&mut self, differ: bool, args: &[ast::MacroArg], span: Span) -> Result<Expr> {
        if args.len() < 2 {
            bail!(span, "this needs two values to compare");
        }
        let name = |n: &str| ast::Expr { kind: Box::new(ExprKind::Path(simple_path(n.into(), span))), span };
        let e = |kind: ExprKind| ast::Expr { kind: Box::new(kind), span };
        let pat = |n: &str| ast::Pat {
            kind: ast::PatKind::Bind { name: n.into(), by_ref: None, mutable: false, sub: None },
            span,
        };
        let op = if differ { "!=" } else { "==" };
        let same = ExprKind::Binary(
            if differ { BinOp::Eq } else { BinOp::Ne },
            e(ExprKind::Unary(UnOp::Deref, name("left__"))),
            e(ExprKind::Unary(UnOp::Deref, name("right__"))),
        );
        let mut text = format!("assertion `left {op} right` failed");
        let mut all = Vec::new();
        if args.len() > 2 {
            text.push_str(": {}");
            all.push(ast::MacroArg { name: None, expr: e(ExprKind::Macro("format".into(), args[2..].to_vec())) });
        }
        text.push_str("\n  left: {:?}\n right: {:?}");
        all.insert(0, ast::MacroArg { name: None, expr: str_expr(&text, span) });
        for side in ["left__", "right__"] {
            all.push(ast::MacroArg { name: None, expr: name(side) });
        }
        let fail = e(ExprKind::Macro("panic".into(), all));
        let borrow = |i: usize| e(ExprKind::Borrow(false, args[i].expr.clone()));
        let arm = ast::Arm {
            pat: ast::Pat { kind: ast::PatKind::Tuple(vec![pat("left__"), pat("right__")]), span },
            guard: None,
            body: e(ExprKind::If(
                e(same),
                e(ExprKind::Block(
                    ast::Block { stmts: vec![ast::Stmt::Expr(fail, true)], tail: None, span: Span::default() },
                    None,
                )),
                None,
            )),
        };
        self.expr(&e(ExprKind::Match(e(ExprKind::Tuple(vec![borrow(0), borrow(1)])), vec![arm])), None)
    }

    fn format(&mut self, args: &[ast::MacroArg], before: &str, span: Span) -> Result<Expr> {
        self.format_with(args, before, "", span)
    }

    fn format_with(&mut self, args: &[ast::MacroArg], before: &str, after: &str, span: Span) -> Result<Expr> {
        let ExprKind::Lit(ast::Lit::Str(text)) = &*args[0].expr.kind else {
            return Err(Diag::new(args[0].expr.span, "the first argument has to be text in quotes")
                .help("write `\"{}\", value`"));
        };
        let at = args[0].expr.span;
        let mut pieces = crate::format::parse(text, at)?;
        pieces.insert(0, crate::format::Piece::Text(before.into()));
        pieces.push(crate::format::Piece::Text(after.into()));
        let mut values: Vec<ast::Expr> = args[1..].iter().map(|a| a.expr.clone()).collect();
        let mut names: Vec<(Name, usize)> =
            args[1..].iter().enumerate().filter_map(|(i, a)| Some((a.name.clone()?, i))).collect();
        let given = values.len();
        let mut used = vec![false; given];
        let mut find = |which: &crate::format::Which| -> Result<usize> {
            let i = match which {
                crate::format::Which::At(i) => *i,
                crate::format::Which::Named(name) => match names.iter().find(|(n, _)| n == name) {
                    Some((_, i)) => *i,
                    None => {
                        values.push(ast::Expr {
                            kind: Box::new(ExprKind::Path(simple_path(name.clone(), at))),
                            span: at,
                        });
                        names.push((name.clone(), values.len() - 1));
                        values.len() - 1
                    }
                },
            };
            if i >= values.len() {
                bail!(at, "this text has more `{{}}` than there are values");
            }
            if let Some(used) = used.get_mut(i) {
                *used = true;
            }
            Ok(i)
        };
        let mut found = Vec::new();
        for piece in pieces {
            found.push(match piece {
                crate::format::Piece::Text(t) => Err(t),
                crate::format::Piece::Arg { which, kind, mut spec, width, precision } => {
                    let i = find(&which)?;
                    if let Some(w) = width {
                        spec.width = Some(Count::Arg(find(&w)?));
                    }
                    if let Some(p) = precision {
                        spec.precision = Some(Count::Arg(find(&p)?));
                    }
                    Ok((i, kind, spec))
                }
            });
        }
        if let Some(i) = used.iter().position(|u| !u) {
            return Err(Diag::new(values[i].span, "this value is never printed").help("add a `{}` for it to the text"));
        }
        let mut all = Vec::new();
        for value in &values {
            let place = self.expr(value, None)?;
            let ty = Ty::reference(false, place.ty.clone());
            let at = place.span;
            all.push(mk(Kind::Borrow(false, place), ty, at));
        }
        let mut out: Vec<Piece> = Vec::new();
        for piece in found {
            match piece {
                Err(text) => match out.last_mut() {
                    Some(Piece::Text(last)) => last.push_str(&text),
                    _ => out.push(Piece::Text(text)),
                },
                Ok((index, kind, spec)) => {
                    let Ty::Ref(_, ty) = all[index].ty.clone() else { continue };
                    for count in [&spec.width, &spec.precision] {
                        if let Some(Count::Arg(i)) = count {
                            let Ty::Ref(_, ty) = all[*i].ty.clone() else { continue };
                            if !self.s.unify(&ty, &Ty::Int(IntTy::Usize)) {
                                bail!(all[*i].span, "a width has to be a `usize`");
                            }
                        }
                    }
                    let (tr, of) = self.prog.format_trait(kind);
                    self.s.at = all[index].span;
                    self.s.require(Pred::Trait((*ty).clone(), TraitRef { id: tr, args: Rc::from([]) }));
                    out.push(Piece::Arg { index, spec, show: FnRef { id: of, args: vec![(*ty).clone()] } });
                }
            }
        }
        let ty = Ty::Adt(self.prog.adt("String"), Rc::from([]));
        Ok(mk(Kind::Format(all, out), ty, span))
    }
}

/// Gives the branches of an `if` or a `match` one type.
struct Merge {
    want: Option<Ty>,
    is: Option<Ty>,
}

impl Merge {
    fn new(want: Option<&Ty>) -> Merge {
        Merge { want: want.cloned(), is: None }
    }

    fn want(&self) -> Option<&Ty> {
        self.is.as_ref().or(self.want.as_ref())
    }

    fn add(&mut self, c: &mut Checker, e: Expr) -> Result<Expr> {
        if c.s.shallow(&e.ty) == Ty::Never {
            return Ok(e);
        }
        if let Some(is) = &self.is {
            return c.coerce(e, is);
        }
        if let Some(want) = &self.want {
            match c.try_coerce(e, want) {
                Ok(e) => {
                    self.is = Some(want.clone());
                    return Ok(e);
                }
                Err(e) => {
                    self.is = Some(e.ty.clone());
                    return Ok(e);
                }
            }
        }
        self.is = Some(e.ty.clone());
        Ok(e)
    }

    fn ty(self) -> Ty {
        self.is.unwrap_or(Ty::Never)
    }
}

/// Whether what a trait asks of its types holds for an impl.
pub fn check_impl(prog: &Program, id: usize) -> Result<()> {
    let imp = &prog.impls[id];
    let Some(of) = &imp.of else { return Ok(()) };
    let tr = &prog.traits[of.id];
    let mut args = vec![imp.self_ty.clone()];
    args.extend(of.args.iter().cloned());
    let subst = Subst::new(&tr.params, &args);
    let mut s = Solver::new(prog, &imp.preds);
    let assoc = tr.assoc.iter().flat_map(|(_, bounds, _)| bounds);
    for pred in tr.supers.iter().chain(assoc) {
        let pred = subst.pred(pred);
        if s.holds(&pred) != Tri::No {
            continue;
        }
        let shown = |t: &Ty| prog.show(t);
        return Err(match &pred {
            Pred::Trait(ty, of) => {
                let need = prog.show_trait(of);
                let ty = shown(&s.norm(ty));
                Diag::new(imp.span, format!("`{}` needs `{ty}` to implement `{need}`", tr.name))
                    .help(format!("add `impl {need} for {ty}`, or derive it"))
            }
            Pred::Proj(ty, _, name, is) => {
                Diag::new(imp.span, format!("`{}` needs `{name}` of `{}` to be `{}`", tr.name, shown(ty), shown(is)))
            }
            Pred::Fn(ty, ..) => {
                Diag::new(imp.span, format!("`{}` needs `{}` to be another kind of function", tr.name, shown(ty)))
            }
        });
    }
    for (name, id) in &tr.consts {
        if prog.consts[*id].value.is_none() && !imp.consts.iter().any(|(n, _)| n == name) {
            return Err(Diag::new(imp.span, format!("this impl of `{}` lacks `const {name}`", tr.name)));
        }
    }
    Ok(())
}

/// Whether a function in an impl has the signature that its trait asks for.
pub fn check_against_trait(prog: &Program, id: usize) -> Result<()> {
    let Parent::Impl(imp) = prog.fns[id].parent else { return Ok(()) };
    let imp = &prog.impls[imp];
    let Some(of) = &imp.of else { return Ok(()) };
    let tr = &prog.traits[of.id];
    let decl = &prog.fns[id].decl;
    let Some((name, wanted)) = tr.fns.iter().find(|(n, _)| *n == decl.name) else { return Ok(()) };
    let wanted_decl = &prog.fns[*wanted].decl;
    let (has, wants) = (prog.sig(id)?, prog.sig(*wanted)?);
    let differs =
        |what: String| Err(Diag::new(decl.span, format!("`{name}` differs from the trait `{}`: {what}", tr.name)));
    if decl.has_self != wanted_decl.has_self {
        return differs(format!("there it has {} `self`", if wanted_decl.has_self { "a" } else { "no" }));
    }
    if has.inputs.len() != wants.inputs.len() {
        let count = |n: usize| n - decl.has_self as usize;
        return differs(format!(
            "there it has {} parameters, not {}",
            count(wants.inputs.len()),
            count(has.inputs.len())
        ));
    }
    let (own, wanted_own) = (&has.params[has.parent_count..], &wants.params[wants.parent_count..]);
    if own.len() != wanted_own.len() {
        return differs(format!("there it has {} generic parameters, not {}", wanted_own.len(), own.len()));
    }
    let mut args = vec![imp.self_ty.clone()];
    args.extend(of.args.iter().cloned());
    args.extend(own.iter().map(ParamDef::ty));
    let subst = Subst::new(&wants.params, &args);
    let mut known = imp.preds.clone();
    // That the type has the trait is what this impl says; its own types come from here.
    let itself = |p: &Pred| matches!(p, Pred::Trait(ty, tr) if tr == of && *ty == imp.self_ty);
    known.extend(wants.preds.iter().map(|p| subst.pred(p)).filter(|p| !itself(p)));
    let mut s = Solver::new(prog, &known);
    let outputs = [(&has.output, &wants.output)];
    for (i, (a, b)) in has.inputs.iter().zip(&wants.inputs).chain(outputs).enumerate() {
        if b.any(&mut |t| matches!(t, Ty::Opaque(..))) {
            continue;
        }
        let (a, b) = (s.norm(a), s.norm(&subst.ty(b)));
        if !s.unify(&a, &b) {
            let what = if i == has.inputs.len() { "returns" } else { "takes" };
            return differs(format!(
                "there it {what} `{}`, not `{}`",
                prog.show(&s.resolve(&b)),
                prog.show(&s.resolve(&a))
            ));
        }
    }
    for pred in &has.preds {
        if s.holds(pred) == Tri::No {
            return differs("this one has a bound that the trait's doesn't have".into());
        }
    }
    Ok(())
}

fn fit_self(s: &mut Solver, imp: usize, this: &Ty) -> Option<Vec<Ty>> {
    let def = &s.prog.impls[imp];
    let args = s.fresh_for(&def.params);
    let subst = Subst::new(&def.params, &args);
    let mark = s.mark();
    if s.unify(&subst.ty(&def.self_ty), this) && def.preds.iter().all(|p| s.holds(&subst.pred(p)) != Tri::No) {
        return Some(args);
    }
    s.undo(mark);
    None
}

fn depth(ty: &Ty) -> usize {
    match ty {
        Ty::Ref(_, to) => 1 + depth(to),
        _ => 0,
    }
}

fn op_trait(op: BinOp) -> (&'static str, &'static str) {
    match op {
        BinOp::Add => ("Add", "add"),
        BinOp::Sub => ("Sub", "sub"),
        BinOp::Mul => ("Mul", "mul"),
        BinOp::Div => ("Div", "div"),
        BinOp::Rem => ("Rem", "rem"),
        BinOp::BitAnd => ("BitAnd", "bitand"),
        BinOp::BitOr => ("BitOr", "bitor"),
        BinOp::BitXor => ("BitXor", "bitxor"),
        BinOp::Shl => ("Shl", "shl"),
        _ => ("Shr", "shr"),
    }
}

pub fn is_place(e: &Expr) -> bool {
    match &*e.kind {
        Kind::Local(_) | Kind::Deref(_) | Kind::IndexCall { .. } => true,
        Kind::Field(base, _) | Kind::Retype(base) => is_place(base),
        Kind::Index(..) => true,
        _ => false,
    }
}

fn str_expr(text: &str, span: Span) -> ast::Expr {
    ast::Expr { kind: Box::new(ExprKind::Lit(ast::Lit::Str(text.into()))), span }
}

fn find_open(e: &mut Expr, open: &mut Option<Span>) {
    if e.ty.any(&mut |t| matches!(t, Ty::Infer(_))) && open.is_none() {
        *open = Some(e.span);
    }
    e.children_mut(&mut |c| find_open(c, open));
}

/// The pattern that takes a value apart like the places in `to`, each with a name.
fn parts_pattern<'x>(to: &'x ast::Expr, parts: &mut Vec<(Name, &'x ast::Expr)>) -> Result<ast::Pat> {
    use ast::PatKind as P;
    let span = to.span;
    let mut all =
        |list: &'x [ast::Expr]| -> Result<Vec<ast::Pat>> { list.iter().map(|e| parts_pattern(e, parts)).collect() };
    let kind = match &*to.kind {
        ExprKind::Tuple(list) => P::Tuple(all(list)?),
        ExprKind::Array(list) => P::Slice(all(list)?),
        ExprKind::Path(p) if p.segs.len() == 1 && &*p.segs[0].name == "_" => P::Wild,
        ExprKind::Range(None, None, false) => P::Rest,
        ExprKind::Call(f, args) if matches!(&*f.kind, ExprKind::Path(_)) => {
            let ExprKind::Path(path) = &*f.kind else { bail!(span, "expected a pattern") };
            P::TupleStruct(path.clone(), all(args)?)
        }
        ExprKind::Struct(path, fields, None) => {
            let mut out = Vec::new();
            for (name, value, _) in fields {
                out.push((name.clone(), parts_pattern(value, parts)?));
            }
            P::Struct(path.clone(), out, false)
        }
        _ => {
            // No name in a program has a `#`.
            let name: Name = format!("value#{}", parts.len()).into();
            parts.push((name.clone(), to));
            P::Bind { name, by_ref: None, mutable: false, sub: None }
        }
    };
    Ok(ast::Pat { kind, span })
}
