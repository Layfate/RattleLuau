//! Finds a value that no pattern covers.

use crate::check_pat::is_empty;
use crate::hir::*;
use crate::program::{AdtKind, Ctor, Program};
use crate::solve::Solver;
use crate::span::{Diag, Result};
use crate::types::*;

pub fn check(prog: &Program, body: &Body) -> Result<()> {
    let mut cx = Cx { solver: Solver::new(prog, &[]) };
    for p in &body.params {
        cx.irrefutable(p, "a parameter")?;
    }
    let mut value = body.value.clone();
    cx.expr(&mut value)
}

struct Cx<'a> {
    solver: Solver<'a>,
}

/// A pattern, cut down to what matters here.
#[derive(Clone, Debug)]
enum P {
    Any,
    Is(C, Vec<P>),
    Or(Vec<P>),
    /// Covers something, but not anything that can be counted on.
    Some,
}

#[derive(Clone, Debug, PartialEq)]
enum C {
    Only,
    Variant(usize),
    Bool(bool),
    Range(i128, i128),
    Text(String),
    /// A list of this many, or of at least this many.
    List(usize, bool),
    Other,
}

impl Cx<'_> {
    fn irrefutable(&mut self, p: &Pat, what: &str) -> Result<()> {
        if let Some(missing) = self.missing(vec![vec![lower(p)]], vec![p.ty.clone()]) {
            return Err(Diag::new(p.span, format!("this pattern doesn't cover `{}`", missing[0]))
                .help(format!("{what} has to match every value: use `let .. else {{ .. }}`, `if let` or `match`")));
        }
        Ok(())
    }

    fn expr(&mut self, e: &mut Expr) -> Result<()> {
        match &*e.kind {
            Kind::Match(on, arms) => {
                let rows = arms.iter().filter(|a| a.guard.is_none()).map(|a| vec![lower(&a.pat)]).collect();
                if let Some(missing) = self.missing(rows, vec![on.ty.clone()]) {
                    return Err(Diag::new(on.span, format!("this `match` doesn't cover `{}`", missing[0]))
                        .help("add an arm for it, or `_ => ..` for everything else"));
                }
            }
            Kind::Block(stmts, ..) => {
                for stmt in stmts {
                    if let Stmt::Let(p, Some(_), None) = stmt {
                        self.irrefutable(p, "`let`")?;
                    }
                }
            }
            Kind::For { pat, .. } => self.irrefutable(pat, "`for`")?,
            Kind::Closure { params, .. } => {
                for p in params {
                    self.irrefutable(p, "a parameter")?;
                }
            }
            _ => {}
        }
        let mut out = Ok(());
        e.children_mut(&mut |c| {
            if out.is_ok() {
                out = self.expr(c);
            }
        });
        out
    }

    /// An example, for each column, of values that no row matches.
    fn missing(&mut self, rows: Vec<Vec<P>>, types: Vec<Ty>) -> Option<Vec<String>> {
        let Some(first) = types.first() else {
            return rows.is_empty().then(Vec::new);
        };
        let first = self.solver.norm(first);
        let mut flat = Vec::new();
        for row in rows {
            spread(row, &mut flat);
        }
        if flat.iter().all(|row| matches!(row[0], P::Any)) && !is_empty(self.solver.prog, &first) {
            // No row looks inside, so one case stands for all. A recursive type has no end.
            let rest = flat.into_iter().map(|row| row[1..].to_vec()).collect();
            let mut found = self.missing(rest, types[1..].to_vec())?;
            found.insert(0, "_".into());
            return Some(found);
        }
        for ctor in self.ctors(&first, &flat) {
            let fields = self.fields(&first, &ctor);
            let n = fields.len();
            let narrowed: Vec<Vec<P>> = flat
                .iter()
                .filter_map(|row| {
                    let mut out = match &row[0] {
                        P::Any => vec![P::Any; n],
                        P::Is(c, inner) => narrow(c, inner, &ctor, n)?,
                        _ => return None,
                    };
                    out.extend_from_slice(&row[1..]);
                    Some(out)
                })
                .collect();
            let next = fields.into_iter().chain(types[1..].iter().cloned()).collect();
            if let Some(mut found) = self.missing(narrowed, next) {
                let rest = found.split_off(n);
                let mut out = vec![self.describe(&first, &ctor, &found)];
                out.extend(rest);
                return Some(out);
            }
        }
        None
    }

    fn ctors(&self, ty: &Ty, rows: &[Vec<P>]) -> Vec<C> {
        let used: Vec<&C> = rows
            .iter()
            .filter_map(|r| match &r[0] {
                P::Is(c, _) => Some(c),
                _ => None,
            })
            .collect();
        match ty {
            _ if is_empty(self.solver.prog, ty) => Vec::new(),
            Ty::Bool => vec![C::Bool(false), C::Bool(true)],
            Ty::Tuple(_) | Ty::Ref(..) => vec![C::Only],
            Ty::Adt(id, _) => match self.solver.prog.adts[*id].kind {
                AdtKind::Enum => {
                    let def = &self.solver.prog.adts[*id];
                    // Roblox adds items to its enums.
                    (0..def.variants.len()).map(C::Variant).chain(def.native.then_some(C::Other)).collect()
                }
                _ => vec![C::Only],
            },
            Ty::Int(t) => {
                let (lo, hi) = t.range();
                let mut cuts = vec![lo, hi + 1];
                for c in used {
                    if let C::Range(a, b) = c {
                        cuts.extend([*a, *b + 1]);
                    }
                }
                cuts.retain(|c| *c >= lo && *c <= hi + 1);
                cuts.sort();
                cuts.dedup();
                cuts.windows(2).map(|w| C::Range(w[0], w[1] - 1)).collect()
            }
            Ty::Array(_, n) => match &**n {
                Ty::Const(n) => vec![C::List(*n as usize, false)],
                _ => vec![C::Other],
            },
            Ty::Slice(_) => {
                let most = used.iter().map(|c| if let C::List(n, _) = c { *n } else { 0 }).max().unwrap_or(0);
                let mut out: Vec<C> = (0..=most).map(|n| C::List(n, false)).collect();
                out.push(C::List(most + 1, true));
                out
            }
            _ => {
                let mut out: Vec<C> = Vec::new();
                for c in used {
                    if !out.contains(c) {
                        out.push(c.clone());
                    }
                }
                out.push(C::Other);
                out
            }
        }
    }

    fn fields(&mut self, ty: &Ty, ctor: &C) -> Vec<Ty> {
        match (ty, ctor) {
            (Ty::Tuple(all), _) => all.to_vec(),
            (Ty::Ref(_, to), _) => vec![(**to).clone()],
            (Ty::Array(of, _) | Ty::Slice(of), C::List(n, _)) => vec![(**of).clone(); *n],
            (Ty::Adt(id, args), C::Variant(_) | C::Only) => {
                let def = &self.solver.prog.adts[*id];
                let v = if let C::Variant(v) = ctor { *v } else { 0 };
                let Some(variant) = def.variants.get(v) else { return Vec::new() };
                let subst = Subst::new(&def.params, args);
                variant.fields.iter().map(|(_, t)| self.solver.norm(&subst.ty(t))).collect()
            }
            _ => Vec::new(),
        }
    }

    fn describe(&self, ty: &Ty, ctor: &C, inner: &[String]) -> String {
        let all = inner.join(", ");
        match (ty, ctor) {
            (Ty::Tuple(_), _) => format!("({all})"),
            (Ty::Ref(..), _) => inner[0].clone(),
            (Ty::Adt(id, _), C::Variant(_) | C::Only) => {
                let def = &self.solver.prog.adts[*id];
                let Some(v) = def.variants.get(if let C::Variant(v) = ctor { *v } else { 0 }) else {
                    return "_".into();
                };
                match v.ctor {
                    Ctor::Unit => v.name.to_string(),
                    Ctor::Tuple => format!("{}({all})", v.name),
                    Ctor::Named if inner.iter().all(|i| i == "_") => format!("{} {{ .. }}", v.name),
                    Ctor::Named => {
                        let fields: Vec<String> =
                            v.fields.iter().zip(inner).map(|((n, _), i)| format!("{n}: {i}")).collect();
                        format!("{} {{ {} }}", v.name, fields.join(", "))
                    }
                }
            }
            (_, C::Bool(b)) => b.to_string(),
            (Ty::Int(t), C::Range(lo, hi)) if (*lo, *hi) == t.range() => "_".into(),
            (_, C::Range(lo, hi)) if lo == hi => lo.to_string(),
            (Ty::Int(t), C::Range(lo, hi)) if *hi == t.range().1 => format!("{lo}.."),
            (_, C::Range(lo, hi)) => format!("{lo}..={hi}"),
            (_, C::List(_, true)) if inner.is_empty() => "[..]".into(),
            (_, C::List(_, true)) => format!("[{all}, ..]"),
            (_, C::List(_, false)) => format!("[{all}]"),
            _ => "_".into(),
        }
    }
}

/// Splits a row whose first pattern has alternatives.
fn spread(mut row: Vec<P>, out: &mut Vec<Vec<P>>) {
    if let P::Or(all) = &row[0] {
        for p in all.clone() {
            row[0] = p;
            spread(row.clone(), out);
        }
    } else {
        out.push(row);
    }
}

/// A pattern's parts, if it matches everything that `ctor` makes.
fn narrow(c: &C, inner: &[P], ctor: &C, n: usize) -> Option<Vec<P>> {
    match (c, ctor) {
        (C::Range(a, b), C::Range(lo, hi)) => (a <= lo && hi <= b).then(Vec::new),
        (C::List(m, open), C::List(len, len_open)) => {
            if !(*m == *len && !len_open && !open || *open && m <= len) {
                return None;
            }
            // `inner` holds the front's patterns, a marker, and the back's.
            let front = inner.iter().position(|p| matches!(p, P::Some)).unwrap_or(inner.len());
            let mut out = vec![P::Any; n];
            out[..front].clone_from_slice(&inner[..front]);
            let back = &inner[(front + 1).min(inner.len())..];
            out[n - back.len()..].clone_from_slice(back);
            Some(out)
        }
        // A struct has one variant, and is matched as its only shape.
        (C::Variant(0), C::Only) => Some(padded(inner, n)),
        _ if c == ctor => Some(padded(inner, n)),
        _ => None,
    }
}

fn padded(inner: &[P], n: usize) -> Vec<P> {
    let mut out = inner.to_vec();
    out.resize(n, P::Any);
    out
}

fn lower(p: &Pat) -> P {
    match &p.kind {
        PatKind::Wild | PatKind::Bind { sub: None, .. } => P::Any,
        PatKind::Bind { sub: Some(p), .. } => lower(p),
        PatKind::Lit(Lit::Bool(b)) => P::Is(C::Bool(*b), Vec::new()),
        PatKind::Lit(Lit::Int(n)) => P::Is(C::Range(*n, *n), Vec::new()),
        PatKind::Lit(Lit::Str(s)) => P::Is(C::Text(s.to_string()), Vec::new()),
        PatKind::Range(lo, hi, inclusive) => {
            let Ty::Int(t) = &p.ty else { return P::Some };
            let (min, max) = t.range();
            let of = |l: &Option<Lit>, or: i128| match l {
                Some(Lit::Int(n)) => *n,
                _ => or,
            };
            let hi = of(hi, max + !inclusive as i128) - !inclusive as i128;
            P::Is(C::Range(of(lo, min), hi), Vec::new())
        }
        PatKind::Lit(_) | PatKind::Const(_) => P::Some,
        PatKind::Tuple(all) => P::Is(C::Only, all.iter().map(lower).collect()),
        PatKind::Deref(p) => P::Is(C::Only, vec![lower(p)]),
        PatKind::Or(all) => P::Or(all.iter().map(lower).collect()),
        PatKind::Variant { variant, fields, .. } => P::Is(C::Variant(*variant), fields_of(fields)),
        PatKind::Slice { before, rest, after } => {
            let mut all: Vec<P> = before.iter().map(lower).collect();
            if rest.is_some() {
                all.push(P::Some);
                all.extend(after.iter().map(lower));
            }
            P::Is(C::List(before.len() + after.len(), rest.is_some()), all)
        }
    }
}

fn fields_of(fields: &[(usize, Pat)]) -> Vec<P> {
    let mut out = Vec::new();
    for (i, p) in fields {
        while out.len() <= *i {
            out.push(P::Any);
        }
        out[*i] = lower(p);
    }
    out
}
