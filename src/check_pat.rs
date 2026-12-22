//! Checks patterns, with Rust's rules for matching through references.

use crate::ast::{self, ExprKind, UnOp};
use crate::check::Checker;
use crate::hir::*;
use crate::program::{AdtKind, Binding, Ctor};
use crate::span::{Diag, Result, Span, bail};
use crate::types::*;
use std::collections::HashMap;
use std::rc::Rc;

impl Checker<'_> {
    /// Checks a pattern and declares its variables.
    pub fn pattern(&mut self, pat: &ast::Pat, ty: &Ty) -> Result<Pat> {
        self.s.at = pat.span;
        let saved = self.bound.replace(HashMap::new());
        let out = self.pat(pat, ty, None);
        self.bound = saved;
        out
    }

    fn pat(&mut self, pat: &ast::Pat, ty: &Ty, mode: Option<bool>) -> Result<Pat> {
        let span = pat.span;
        let ty = self.s.shallow(ty);
        let done = |kind: PatKind, ty: Ty| Ok(Pat { ty, span, kind });
        let peels = !matches!(
            &pat.kind,
            ast::PatKind::Wild
                | ast::PatKind::Rest
                | ast::PatKind::Bind { .. }
                | ast::PatKind::Ref(_)
                | ast::PatKind::Or(_)
        );
        let peels = peels && !matches!(&pat.kind, ast::PatKind::Path(p) if self.binds(p));
        if peels && let Ty::Ref(m, to) = &ty {
            let mode = Some(*m && mode != Some(false));
            let inner = self.pat(pat, to, mode)?;
            return done(PatKind::Deref(Box::new(inner)), ty.clone());
        }
        match &pat.kind {
            ast::PatKind::Wild => done(PatKind::Wild, ty),
            ast::PatKind::Rest => Err(Diag::new(span, "`..` only goes inside a tuple, a struct or a slice pattern")),
            ast::PatKind::Bind { name, by_ref, mutable, sub } => {
                let by_ref = by_ref.or(mode);
                let sub = sub.as_ref().map(|p| self.pat(p, &ty, mode)).transpose()?.map(Box::new);
                self.bind(name, by_ref, *mutable, sub, ty, span)
            }
            ast::PatKind::Path(path) if self.binds(path) => self.bind(&path.segs[0].name, mode, false, None, ty, span),
            ast::PatKind::Path(path) => {
                let names: Vec<ast::Name> = path.segs.iter().map(|s| s.name.clone()).collect();
                let found =
                    if path.qself.is_none() { self.prog.lookup_names(self.scope.module, &names, true) } else { None };
                let is_const = matches!(found, Some(Binding::Const(_)));
                if !is_const && let Ok((adt, variant, args)) = self.adt_path(path) {
                    let def = &self.prog.adts[adt].variants[variant];
                    if def.ctor != Ctor::Unit {
                        let fields = if def.ctor == Ctor::Tuple { "(..)" } else { " { .. }" };
                        return Err(Diag::new(span, format!("`{}` has fields", def.name))
                            .help(format!("write `{}{fields}`", def.name)));
                    }
                    self.same(&Ty::Adt(adt, args.into()), &ty, span)?;
                    return done(PatKind::Variant { adt, variant, fields: vec![] }, ty);
                }
                let e = ast::Expr { kind: Box::new(ExprKind::Path(path.clone())), span };
                let value = self.expr(&e, Some(&ty))?;
                self.same(&value.ty, &ty, span)?;
                if !matches!(&*value.kind, Kind::Const(_)) {
                    bail!(span, "expected a constant or a variant here");
                }
                done(PatKind::Const(value), ty)
            }
            ast::PatKind::Lit(e) => {
                let lit = self.pat_lit(e, &ty)?;
                done(PatKind::Lit(lit), ty)
            }
            ast::PatKind::Range(lo, hi, inclusive) => {
                let lo = lo.as_ref().map(|e| self.pat_lit(e, &ty)).transpose()?;
                let hi = hi.as_ref().map(|e| self.pat_lit(e, &ty)).transpose()?;
                done(PatKind::Range(lo, hi, *inclusive), ty)
            }
            ast::PatKind::Tuple(all) => {
                let rest = all.iter().position(|p| matches!(p.kind, ast::PatKind::Rest));
                let types = match &ty {
                    Ty::Tuple(types) => types.to_vec(),
                    _ if self.s.is_open(&ty) && rest.is_none() => {
                        let types: Vec<Ty> = all.iter().map(|_| self.s.fresh()).collect();
                        self.s.unify(&ty, &Ty::Tuple(types.clone().into()));
                        types
                    }
                    _ => bail!(span, "expected `{}`, found a tuple", self.show(&ty)),
                };
                let fields = self.positions(all, &types, mode, span)?;
                let mut out: Vec<Pat> =
                    types.iter().map(|t| Pat { ty: t.clone(), span, kind: PatKind::Wild }).collect();
                for (i, p) in fields {
                    out[i] = p;
                }
                done(PatKind::Tuple(out), ty)
            }
            ast::PatKind::TupleStruct(path, all) => {
                let (adt, variant, args) = self.adt_path(path)?;
                let this = Ty::Adt(adt, args.clone().into());
                self.same(&this, &ty, span)?;
                let def = &self.prog.adts[adt].variants[variant];
                if def.ctor != Ctor::Tuple {
                    bail!(span, "`{}` isn't matched with parentheses", def.name);
                }
                let types = self.field_types(adt, variant, &args);
                let fields = self.positions(all, &types, mode, span)?;
                done(PatKind::Variant { adt, variant, fields }, ty)
            }
            ast::PatKind::Struct(path, fields, rest) => {
                let (adt, variant, args) = self.adt_path(path)?;
                self.same(&Ty::Adt(adt, args.clone().into()), &ty, span)?;
                let types = self.field_types(adt, variant, &args);
                let def = &self.prog.adts[adt].variants[variant];
                let mut out = Vec::new();
                for (name, p) in fields {
                    let Some(i) = def.fields.iter().position(|(n, _)| n == name) else {
                        let names: Vec<String> = def.fields.iter().map(|(n, _)| format!("`{n}`")).collect();
                        return Err(Diag::new(p.span, format!("`{}` has no field `{name}`", def.name))
                            .help(format!("its fields are {}", names.join(", "))));
                    };
                    out.push((i, self.pat(p, &types[i], mode)?));
                }
                let missing: Vec<String> = def
                    .fields
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !out.iter().any(|(j, _)| i == j))
                    .map(|(_, (n, _))| format!("`{n}`"))
                    .collect();
                if !rest && !missing.is_empty() {
                    return Err(Diag::new(span, format!("this pattern leaves out {}", missing.join(", ")))
                        .help("add `..` to ignore the other fields"));
                }
                done(PatKind::Variant { adt, variant, fields: out }, ty)
            }
            ast::PatKind::Ref(inner) => {
                let to = match &ty {
                    Ty::Ref(_, to) => (**to).clone(),
                    _ if self.s.is_open(&ty) => {
                        let to = self.s.fresh();
                        self.s.unify(&ty, &Ty::reference(false, to.clone()));
                        to
                    }
                    _ => {
                        return Err(Diag::new(span, format!("expected `{}`, found a reference", self.show(&ty)))
                            .help("remove the `&`"));
                    }
                };
                let inner = self.pat(inner, &to, None)?;
                done(PatKind::Deref(Box::new(inner)), ty)
            }
            ast::PatKind::Or(all) => {
                let mut out = Vec::new();
                let mut names: Option<Vec<ast::Name>> = None;
                for p in all {
                    out.push(self.pat(p, &ty, mode)?);
                    let mut here = Vec::new();
                    self.pat_names(p, &mut here);
                    here.sort();
                    if names.as_ref().is_some_and(|n| *n != here) {
                        return Err(Diag::new(p.span, "each side of `|` has to declare the same variables"));
                    }
                    names = Some(here);
                }
                done(PatKind::Or(out), ty)
            }
            ast::PatKind::Slice(all) => {
                let of = match &ty {
                    Ty::Array(of, _) | Ty::Slice(of) => (**of).clone(),
                    _ => {
                        return Err(Diag::new(span, format!("expected `{}`, found a slice", self.show(&ty)))
                            .help("match on `.as_slice()`"));
                    }
                };
                let is_rest = |p: &ast::Pat| match &p.kind {
                    ast::PatKind::Rest => true,
                    ast::PatKind::Bind { sub: Some(sub), .. } => matches!(sub.kind, ast::PatKind::Rest),
                    _ => false,
                };
                let at = all.iter().position(is_rest);
                let mut before = Vec::new();
                for p in &all[..at.unwrap_or(all.len())] {
                    before.push(self.pat(p, &of, mode)?);
                }
                let mut rest = None;
                let mut after = Vec::new();
                if let Some(at) = at {
                    rest = Some(None);
                    if let ast::PatKind::Bind { name, .. } = &all[at].kind {
                        if mode == Some(true) {
                            bail!(all[at].span, "RattleLuau can't change part of a slice");
                        }
                        let whole = Ty::Slice(Rc::new(of.clone()));
                        let bound = self.bind(name, Some(false), false, None, whole, all[at].span)?;
                        rest = Some(Some(Box::new(bound)));
                    }
                    for p in &all[at + 1..] {
                        after.push(self.pat(p, &of, mode)?);
                    }
                }
                done(PatKind::Slice { before, rest, after }, ty)
            }
        }
    }

    /// Whether a lone name is a new variable, and not a constant or a variant.
    fn binds(&self, path: &ast::Path) -> bool {
        path.qself.is_none()
            && path.segs.len() == 1
            && path.segs[0].args.is_empty()
            && !matches!(
                self.prog.lookup(self.scope.module, &path.segs[0].name, true),
                Some(Binding::Const(_) | Binding::Variant(..))
            )
    }

    fn pat_names(&self, pat: &ast::Pat, out: &mut Vec<ast::Name>) {
        match &pat.kind {
            ast::PatKind::Bind { name, sub, .. } => {
                out.push(name.clone());
                sub.iter().for_each(|p| self.pat_names(p, out));
            }
            ast::PatKind::Path(p) if self.binds(p) => out.push(p.segs[0].name.clone()),
            ast::PatKind::Tuple(all) | ast::PatKind::TupleStruct(_, all) | ast::PatKind::Slice(all) => {
                all.iter().for_each(|p| self.pat_names(p, out));
            }
            ast::PatKind::Struct(_, fields, _) => fields.iter().for_each(|(_, p)| self.pat_names(p, out)),
            ast::PatKind::Ref(p) => self.pat_names(p, out),
            ast::PatKind::Or(all) => self.pat_names(&all[0], out),
            _ => {}
        }
    }

    fn bind(
        &mut self,
        name: &ast::Name,
        by_ref: Option<bool>,
        mutable: bool,
        sub: Option<Box<Pat>>,
        ty: Ty,
        span: Span,
    ) -> Result<Pat> {
        let local_ty = match by_ref {
            Some(m) => Ty::reference(m, ty.clone()),
            None => ty.clone(),
        };
        let local = self.declare(name, local_ty.clone(), mutable, false);
        let known = self.locals[local].ty.clone();
        self.same(&local_ty, &known, span)?;
        Ok(Pat { ty, span, kind: PatKind::Bind { local, by_ref, sub } })
    }

    fn same(&mut self, found: &Ty, want: &Ty, span: Span) -> Result<()> {
        if self.s.unify(found, want) {
            return Ok(());
        }
        let (found, want) = (self.show(found), self.show(want));
        let diag = Diag::new(span, format!("this pattern is a `{found}`, but the value is a `{want}`"));
        Err(if want.starts_with("Box<") { diag.help("match on `*value`") } else { diag })
    }

    fn field_types(&mut self, adt: usize, variant: usize, args: &[Ty]) -> Vec<Ty> {
        let def = &self.prog.adts[adt];
        let subst = Subst::new(&def.params, args);
        def.variants[variant].fields.iter().map(|(_, t)| self.s.norm(&subst.ty(t))).collect()
    }

    /// Patterns by position, where a `..` may stand for any number.
    fn positions(
        &mut self,
        all: &[ast::Pat],
        types: &[Ty],
        mode: Option<bool>,
        span: Span,
    ) -> Result<Vec<(usize, Pat)>> {
        let rest = all.iter().position(|p| matches!(p.kind, ast::PatKind::Rest));
        let given = all.len() - rest.is_some() as usize;
        if given > types.len() || (rest.is_none() && given < types.len()) {
            return Err(Diag::new(span, format!("this pattern has {given} parts, but the value has {}", types.len()))
                .help("use `_` for a part to ignore, or `..` for the rest"));
        }
        let mut out = Vec::new();
        for (i, p) in all.iter().enumerate() {
            let at = match rest {
                Some(r) if i == r => continue,
                Some(r) if i > r => types.len() - (all.len() - i),
                _ => i,
            };
            out.push((at, self.pat(p, &types[at], mode)?));
        }
        Ok(out)
    }

    fn pat_lit(&mut self, e: &ast::Expr, ty: &Ty) -> Result<Lit> {
        let (inner, negative) = match &*e.kind {
            ExprKind::Unary(UnOp::Neg, of) => (of, true),
            _ => (e, false),
        };
        if let ExprKind::Path(path) = &*inner.kind {
            // A constant as a range's bound.
            let names: Vec<ast::Name> = path.segs.iter().map(|s| s.name.clone()).collect();
            if let Some(Binding::Const(id)) = self.prog.lookup_names(self.scope.module, &names, true)
                && let Some(value) = &self.prog.consts[id].value
            {
                let of = self.prog.const_ty(id)?;
                self.same(&of, ty, e.span)?;
                return Ok(Lit::Int(self.prog.eval_const(self.prog.consts[id].module, value, 0)?));
            }
        }
        let value = self.expr(inner, Some(ty))?;
        let found = match &*value.kind {
            Kind::Lit(lit) => lit.clone(),
            Kind::Const(c) => {
                let def = &self.prog.consts[c.id];
                if let Some(of) = &def.value
                    && let Ok(n) = self.prog.eval_const(def.module, of, 0)
                {
                    self.same(&value.ty.clone(), ty, e.span)?;
                    return Ok(Lit::Int(if negative { -n } else { n }));
                }
                return Err(
                    Diag::new(e.span, "RattleLuau can't use this constant in a pattern").help("write the number")
                );
            }
            _ => bail!(e.span, "expected a literal"),
        };
        let mut lit_ty = value.ty.clone();
        if *ty == Ty::Str
            && let Ty::Ref(_, to) = &lit_ty
        {
            lit_ty = (**to).clone();
        }
        if self.prog.is_adt(ty, "String") {
            return Err(Diag::new(e.span, "a `String` can't be matched with text").help("match on `.as_str()`"));
        }
        self.same(&lit_ty, ty, e.span)?;
        Ok(match (found, negative) {
            (Lit::Int(n), true) => Lit::Int(-n),
            (Lit::Float(n), true) => Lit::Float(-n),
            (lit, _) => lit,
        })
    }
}

/// Whether an enum has no variants, so that no value of it exists.
pub fn is_empty(prog: &crate::program::Program, ty: &Ty) -> bool {
    match ty {
        Ty::Never => true,
        Ty::Ref(_, to) => is_empty(prog, to),
        Ty::Tuple(all) => all.iter().any(|t| is_empty(prog, t)),
        Ty::Adt(id, _) => prog.adts[*id].kind == AdtKind::Enum && prog.adts[*id].variants.is_empty(),
        _ => false,
    }
}
