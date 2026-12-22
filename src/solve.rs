//! Type variables, and which impl a type has.

use crate::ast::Name;
use crate::program::{AdtKind, Program};
use crate::span::Span;
use crate::types::*;
use std::rc::Rc;

#[derive(Clone, Debug)]
enum Var {
    Any,
    Int,
    Float,
    Is(Ty),
}

/// How a type gets a trait.
#[derive(Clone, Debug)]
pub enum Sel {
    /// By a bound, or by a rule of the language.
    Given,
    Impl(usize, Vec<Ty>),
    No,
    /// Not known until more types are.
    Maybe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tri {
    Yes,
    No,
    Maybe,
}

pub struct Solver<'a> {
    pub prog: &'a Program,
    /// The bounds in scope, with all that they imply.
    pub env: Vec<Pred>,
    vars: Vec<Var>,
    trail: Vec<(u32, Var)>,
    pub pending: Vec<(Pred, Span)>,
    pub at: Span,
}

pub struct Mark(usize, usize);

const DEPTH: u32 = 12;

impl<'a> Solver<'a> {
    pub fn new(prog: &'a Program, env: &[Pred]) -> Solver<'a> {
        let env = prog.elaborate(env);
        Solver { prog, env, vars: Vec::new(), trail: Vec::new(), pending: Vec::new(), at: Span::default() }
    }

    fn var(&mut self, var: Var) -> Ty {
        self.vars.push(var);
        Ty::Infer(self.vars.len() as u32 - 1)
    }

    pub fn fresh(&mut self) -> Ty {
        self.var(Var::Any)
    }

    pub fn fresh_int(&mut self) -> Ty {
        self.var(Var::Int)
    }

    pub fn fresh_float(&mut self) -> Ty {
        self.var(Var::Float)
    }

    pub fn fresh_for(&mut self, params: &[ParamDef]) -> Vec<Ty> {
        params.iter().map(|_| self.fresh()).collect()
    }

    /// The type, with a variable at its top replaced.
    pub fn shallow(&self, ty: &Ty) -> Ty {
        let mut ty = ty;
        while let Ty::Infer(v) = ty {
            match &self.vars[*v as usize] {
                Var::Is(to) => ty = to,
                _ => break,
            }
        }
        ty.clone()
    }

    /// The type, with every known variable replaced.
    pub fn resolve(&self, ty: &Ty) -> Ty {
        let ty = self.shallow(ty);
        ty.map(&mut |t| self.resolve(t))
    }

    pub fn is_int_var(&self, ty: &Ty) -> bool {
        matches!(self.shallow(ty), Ty::Infer(v) if matches!(self.vars[v as usize], Var::Int))
    }

    pub fn is_float_var(&self, ty: &Ty) -> bool {
        matches!(self.shallow(ty), Ty::Infer(v) if matches!(self.vars[v as usize], Var::Float))
    }

    /// A variable that may be any type.
    pub fn is_open(&self, ty: &Ty) -> bool {
        matches!(self.shallow(ty), Ty::Infer(v) if matches!(self.vars[v as usize], Var::Any))
    }

    pub fn is_int(&self, ty: &Ty) -> bool {
        matches!(self.shallow(ty), Ty::Int(_)) || self.is_int_var(ty)
    }

    pub fn is_float(&self, ty: &Ty) -> bool {
        matches!(self.shallow(ty), Ty::F32 | Ty::F64) || self.is_float_var(ty)
    }

    pub fn is_number(&self, ty: &Ty) -> bool {
        self.is_int(ty) || self.is_float(ty)
    }

    fn set(&mut self, v: u32, to: Var) {
        let old = std::mem::replace(&mut self.vars[v as usize], to);
        self.trail.push((v, old));
    }

    pub fn mark(&self) -> Mark {
        Mark(self.trail.len(), self.pending.len())
    }

    pub fn undo(&mut self, mark: Mark) {
        while self.trail.len() > mark.0 {
            if let Some((v, old)) = self.trail.pop() {
                self.vars[v as usize] = old;
            }
        }
        self.pending.truncate(mark.1);
    }

    /// Runs `f`, and takes back whatever it learned.
    pub fn probe<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let mark = self.mark();
        let out = f(self);
        self.undo(mark);
        out
    }

    /// Makes two types equal, or changes nothing.
    pub fn unify(&mut self, a: &Ty, b: &Ty) -> bool {
        let mark = self.mark();
        let same = self.unify_in(a, b);
        if !same {
            self.undo(mark);
        }
        same
    }

    fn unify_in(&mut self, a: &Ty, b: &Ty) -> bool {
        let (a, b) = (self.shallow(a), self.shallow(b));
        if a == b {
            return true;
        }
        if let (Ty::Infer(x), Ty::Infer(y)) = (&a, &b) {
            return match (&self.vars[*x as usize], &self.vars[*y as usize]) {
                (Var::Any, _) => {
                    self.set(*x, Var::Is(b));
                    true
                }
                (_, Var::Any) | (Var::Int, Var::Int) | (Var::Float, Var::Float) => {
                    self.set(*y, Var::Is(a));
                    true
                }
                _ => false,
            };
        }
        match (&a, &b) {
            (Ty::Infer(v), to) | (to, Ty::Infer(v)) => {
                let fits = match &self.vars[*v as usize] {
                    Var::Any => !self.resolve(to).any(&mut |t| t == &Ty::Infer(*v)),
                    Var::Int => matches!(to, Ty::Int(_)),
                    Var::Float => matches!(to, Ty::F32 | Ty::F64),
                    Var::Is(_) => false,
                };
                if fits {
                    self.set(*v, Var::Is(to.clone()));
                }
                fits
            }
            (Ty::Tuple(x), Ty::Tuple(y)) => self.unify_all(x, y),
            (Ty::Adt(i, x), Ty::Adt(j, y)) => i == j && self.unify_all(x, y),
            (Ty::Opaque(i, x), Ty::Opaque(j, y)) => i == j && self.unify_all(x, y),
            (Ty::Array(x, n), Ty::Array(y, m)) => self.unify_in(x, y) && self.unify_in(n, m),
            (Ty::Slice(x), Ty::Slice(y)) => self.unify_in(x, y),
            (Ty::Ref(m, x), Ty::Ref(n, y)) => m == n && self.unify_in(x, y),
            (Ty::Fn(p, r), Ty::Fn(q, s)) => {
                self.unify_all(p, q) && (self.shallow(r) == Ty::Never || self.unify_in(r, s))
            }
            (Ty::Dyn(t, x), Ty::Dyn(u, y)) => {
                t.id == u.id
                    && self.unify_all(&t.args, &u.args)
                    && x.len() == y.len()
                    && x.iter().zip(y.iter()).all(|((n, a), (m, b))| n == m && self.unify_in(a, b))
            }
            (Ty::Proj(x, t, n), Ty::Proj(y, u, m)) => {
                n == m && t.id == u.id && self.unify_in(x, y) && self.unify_all(&t.args, &u.args)
            }
            _ => false,
        }
    }

    fn unify_all(&mut self, a: &[Ty], b: &[Ty]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| self.unify_in(a, b))
    }

    /// Replaces each associated type by what it is. One that isn't known yet
    /// becomes a variable with a predicate to settle it later.
    pub fn norm(&mut self, ty: &Ty) -> Ty {
        self.norm_at(ty, 0)
    }

    fn norm_at(&mut self, ty: &Ty, depth: u32) -> Ty {
        let ty = self.shallow(ty);
        if !ty.any(&mut |t| matches!(t, Ty::Proj(..))) {
            return ty;
        }
        let mapped = ty.map(&mut |t| self.norm_at(t, depth));
        let Ty::Proj(this, tr, name) = &mapped else { return mapped };
        match self.project(this, tr, name, depth) {
            Some(ty) => ty,
            None => {
                let var = self.fresh();
                let pred = Pred::Proj((**this).clone(), tr.clone(), name.clone(), var.clone());
                self.pending.push((pred, self.at));
                var
            }
        }
    }

    /// What `<this as tr>::name` is, if that can be told.
    fn project(&mut self, this: &Ty, tr: &TraitRef, name: &Name, depth: u32) -> Option<Ty> {
        if depth > DEPTH {
            return None;
        }
        let this = self.shallow(this);
        for pred in self.bounds_of(&this) {
            if let Pred::Proj(ty, of, n, is) = &pred
                && n == name
                && of.id == tr.id
                && self.unify(ty, &this)
                && of.args.iter().zip(tr.args.iter()).all(|(a, b)| self.unify(a, b))
            {
                return Some(self.norm_at(is, depth + 1));
            }
        }
        match self.select(&this, tr, depth) {
            Sel::Given => Some(Ty::Proj(Rc::new(this), tr.clone(), name.clone())),
            Sel::Impl(id, args) => {
                let def = &self.prog.impls[id];
                let ty = match def.assoc.iter().find(|(n, _)| n == name) {
                    Some((_, ty)) => Subst::new(&def.params, &args).ty(ty),
                    None => {
                        let assoc = &self.prog.traits[tr.id].assoc;
                        let default = assoc.iter().find(|(n, ..)| n == name)?.2.clone()?;
                        self.prog.trait_subst(&this, tr).ty(&default)
                    }
                };
                Some(self.norm_at(&ty, depth + 1))
            }
            Sel::No | Sel::Maybe => None,
        }
    }

    /// The bounds that are given for a type, by its scope or by the type itself.
    pub fn bounds_of(&self, ty: &Ty) -> Vec<Pred> {
        match ty {
            Ty::Param(..) | Ty::Proj(..) => self.env.clone(),
            Ty::Opaque(id, args) => {
                let opaques = self.prog.opaques.borrow();
                let def = &opaques[*id];
                let mut subst = Subst::new(&def.params, args);
                subst.0.push((def.this, ty.clone()));
                let bounds: Vec<Pred> = def.bounds.iter().map(|p| subst.pred(p)).collect();
                self.prog.elaborate(&bounds)
            }
            Ty::Dyn(tr, assoc) => {
                let mut bounds = vec![Pred::Trait(ty.clone(), tr.clone())];
                for (name, is) in assoc.iter() {
                    if let Some(owner) = self.prog.assoc_owner(ty, tr, name) {
                        bounds.push(Pred::Proj(ty.clone(), owner, name.clone(), is.clone()));
                    }
                }
                self.prog.elaborate(&bounds)
            }
            _ => Vec::new(),
        }
    }

    pub fn select(&mut self, this: &Ty, tr: &TraitRef, depth: u32) -> Sel {
        let this = self.shallow(this);
        if depth > DEPTH {
            return Sel::Maybe;
        }
        let prog = self.prog;
        if self.is_open(&this) {
            return Sel::Maybe;
        }
        // Bounds come before impls.
        let given: Vec<(Ty, TraitRef)> = self
            .bounds_of(&this)
            .into_iter()
            .filter_map(|p| match p {
                Pred::Trait(ty, of) if of.id == tr.id => Some((ty, of)),
                _ => None,
            })
            .collect();
        let fits = |s: &mut Self, (ty, of): &(Ty, TraitRef)| s.unify(ty, &this) && s.unify_all(&of.args, &tr.args);
        let matching: Vec<_> = given.into_iter().filter(|g| self.probe(|s| fits(s, g))).collect();
        if let [only] = &matching[..] {
            fits(self, only);
            return Sel::Given;
        }
        if !matching.is_empty() {
            return if matching.iter().any(|(_, of)| self.probe(|s| s.same_args(&of.args, &tr.args))) {
                Sel::Given
            } else {
                Sel::Maybe
            };
        }
        let name = &*prog.traits[tr.id].name;
        let (copy, clone) = (tr.id == prog.tr("Copy"), tr.id == prog.tr("Clone"));
        match &this {
            Ty::Fn(..) | Ty::Never if copy || clone => return Sel::Given,
            Ty::Never => return Sel::Given,
            Ty::Tuple(all) if copy => {
                let all = all.clone();
                return self.every(&all, tr, depth);
            }
            // The rest is in the impls for `T: Class` and `T: __Item`.
            Ty::Adt(id, _) if name == "Class" => {
                return if matches!(prog.adts[*id].kind, AdtKind::Class(_)) { Sel::Given } else { Sel::No };
            }
            Ty::Adt(id, _) if name == "__Item" => {
                return if prog.adts[*id].native && prog.adts[*id].is_units() { Sel::Given } else { Sel::No };
            }
            Ty::Adt(id, _) if copy && matches!(prog.adts[*id].kind, AdtKind::Class(_)) => return Sel::Given,
            Ty::Adt(id, _) if copy && prog.adts[*id].native && prog.adts[*id].is_units() => return Sel::Given,
            _ if name == "Class" || name == "__Item" => return Sel::No,
            _ => {}
        }
        let none = Vec::new();
        let mut found: Vec<(usize, Tri)> = Vec::new();
        for id in prog.impls_of.get(&tr.id).unwrap_or(&none) {
            if !self.may_fit(&prog.impls[*id].self_ty, &this) {
                continue;
            }
            let fit = self.probe(|s| match s.fit_impl(*id, &this, tr, depth) {
                Some(args) => s.nested(*id, &args, depth),
                None => Tri::No,
            });
            if fit != Tri::No {
                found.push((*id, fit));
            }
        }
        match found[..] {
            [] => Sel::No,
            [(id, _)] => match self.fit_impl(id, &this, tr, depth) {
                Some(args) => Sel::Impl(id, args),
                None => Sel::No,
            },
            _ => Sel::Maybe,
        }
    }

    fn same_args(&mut self, a: &[Ty], b: &[Ty]) -> bool {
        a.iter().zip(b).all(|(a, b)| self.resolve(a) == self.resolve(b))
    }

    fn every(&mut self, all: &[Ty], tr: &TraitRef, depth: u32) -> Sel {
        let mut out = Sel::Given;
        for ty in all {
            match self.select(ty, tr, depth + 1) {
                Sel::No => return Sel::No,
                Sel::Maybe => out = Sel::Maybe,
                _ => {}
            }
        }
        out
    }

    /// A quick test of the types' heads.
    fn may_fit(&self, of: &Ty, this: &Ty) -> bool {
        match (of, this) {
            (Ty::Param(..) | Ty::Proj(..), _) | (_, Ty::Infer(_)) => true,
            (Ty::Adt(a, _), Ty::Adt(b, _)) => a == b,
            _ => std::mem::discriminant(of) == std::mem::discriminant(this),
        }
    }

    fn fit_impl(&mut self, id: usize, this: &Ty, tr: &TraitRef, depth: u32) -> Option<Vec<Ty>> {
        let def = &self.prog.impls[id];
        let args = self.fresh_for(&def.params);
        let subst = Subst::new(&def.params, &args);
        let of = subst.trait_ref(def.of.as_ref()?);
        let self_ty = self.norm_at(&subst.ty(&def.self_ty), depth + 1);
        if !self.unify(&self_ty, this) {
            return None;
        }
        for (a, b) in of.args.iter().zip(tr.args.iter()) {
            let a = self.norm_at(a, depth + 1);
            if !self.unify(&a, b) {
                return None;
            }
        }
        Some(args)
    }

    /// Whether an impl's own bounds hold.
    fn nested(&mut self, id: usize, args: &[Ty], depth: u32) -> Tri {
        let def = &self.prog.impls[id];
        let subst = Subst::new(&def.params, args);
        let mut out = Tri::Yes;
        for pred in &def.preds {
            match self.holds_at(&subst.pred(pred), depth + 1) {
                Tri::No => return Tri::No,
                Tri::Maybe => out = Tri::Maybe,
                Tri::Yes => {}
            }
        }
        out
    }

    pub fn holds(&mut self, pred: &Pred) -> Tri {
        self.probe(|s| s.holds_at(pred, 0))
    }

    /// Whether a predicate holds. It may learn types on the way.
    fn holds_at(&mut self, pred: &Pred, depth: u32) -> Tri {
        if depth > DEPTH {
            return Tri::Maybe;
        }
        match pred {
            Pred::Trait(ty, tr) => {
                let ty = self.norm_at(ty, depth + 1);
                let tr = TraitRef { id: tr.id, args: tr.args.iter().map(|t| self.norm_at(t, depth + 1)).collect() };
                match self.select(&ty, &tr, depth + 1) {
                    Sel::No => Tri::No,
                    Sel::Maybe => Tri::Maybe,
                    Sel::Given => Tri::Yes,
                    Sel::Impl(id, args) => self.nested(id, &args, depth + 1),
                }
            }
            Pred::Proj(ty, tr, name, is) => {
                let ty = self.norm_at(ty, depth + 1);
                if self.is_open(&ty) {
                    return Tri::Maybe;
                }
                match self.project(&ty, tr, name, depth + 1) {
                    Some(found) => {
                        let is = self.norm_at(is, depth + 1);
                        if self.unify(&found, &is) { Tri::Yes } else { Tri::No }
                    }
                    None => Tri::Maybe,
                }
            }
            Pred::Fn(ty, params, ret) => {
                let ty = self.norm_at(ty, depth + 1);
                match self.fn_sig(&ty) {
                    Some((p, r)) => {
                        let params: Vec<Ty> = params.iter().map(|t| self.norm_at(t, depth + 1)).collect();
                        let ret = self.norm_at(ret, depth + 1);
                        let same =
                            self.unify_all(&p, &params) && (self.shallow(&r) == Ty::Never || self.unify(&r, &ret));
                        if same { Tri::Yes } else { Tri::No }
                    }
                    None if self.is_open(&ty) => Tri::Maybe,
                    None => Tri::No,
                }
            }
        }
    }

    /// The parameters and the result of something that can be called.
    pub fn fn_sig(&self, ty: &Ty) -> Option<(Rc<[Ty]>, Ty)> {
        match self.shallow(ty) {
            Ty::Fn(params, ret) => Some((params, (*ret).clone())),
            Ty::Ref(_, to) => self.fn_sig(&to),
            Ty::Adt(id, args) if id == self.prog.adt("Box") || id == self.prog.adt("Rc") => self.fn_sig(&args[0]),
            ty @ (Ty::Param(..) | Ty::Opaque(..) | Ty::Proj(..)) => {
                self.bounds_of(&ty).into_iter().find_map(|p| match p {
                    Pred::Fn(of, params, ret) if of == ty => Some((params, ret)),
                    _ => None,
                })
            }
            _ => None,
        }
    }

    pub fn require(&mut self, pred: Pred) {
        self.pending.push((pred, self.at));
    }

    /// Settles what can be settled. An error is a predicate that can't hold.
    #[allow(clippy::result_large_err)]
    pub fn process(&mut self) -> Result<(), (Pred, Span)> {
        loop {
            let mut progress = false;
            for (pred, at) in std::mem::take(&mut self.pending) {
                let saved = std::mem::replace(&mut self.at, at);
                let mark = self.mark();
                match self.settle(&pred) {
                    Tri::Yes => progress = true,
                    Tri::No => return Err((pred, at)),
                    Tri::Maybe => {
                        self.undo(mark);
                        self.pending.push((pred, at));
                    }
                }
                self.at = saved;
            }
            if !progress {
                return Ok(());
            }
        }
    }

    /// Commits to the one way that a predicate can hold, and queues what that needs.
    fn settle(&mut self, pred: &Pred) -> Tri {
        let Pred::Trait(ty, tr) = pred else { return self.holds_at(pred, 0) };
        let ty = self.norm(ty);
        let tr = TraitRef { id: tr.id, args: tr.args.iter().map(|t| self.norm(t)).collect() };
        match self.select(&ty, &tr, 0) {
            Sel::No => Tri::No,
            Sel::Maybe => Tri::Maybe,
            Sel::Given => Tri::Yes,
            Sel::Impl(id, args) => {
                let def = &self.prog.impls[id];
                let subst = Subst::new(&def.params, &args);
                for nested in &def.preds {
                    self.require(subst.pred(nested));
                }
                Tri::Yes
            }
        }
    }

    /// Gives numbers of no particular type their usual one.
    pub fn default_numbers(&mut self) -> bool {
        let mut any = false;
        for v in 0..self.vars.len() {
            let to = match self.vars[v] {
                Var::Int => Ty::Int(IntTy::I32),
                Var::Float => Ty::F64,
                _ => continue,
            };
            self.set(v as u32, Var::Is(to));
            any = true;
        }
        any
    }
}
