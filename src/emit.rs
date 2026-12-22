//! Turns checked items into one Luau script: each function once for each set of
//! types it is used with, and nothing that isn't used.

use crate::ast::{ExprKind, FnDecl, Lit as AstLit, Name};
use crate::body::FnCx;
use crate::check::{check_against_trait, check_const, check_fn, check_impl};
use crate::hir::*;
use crate::luau::*;
use crate::program::*;
use crate::solve::{Sel, Solver, Tri};
use crate::span::{Diag, Result, Span};
use crate::types::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// What a call reaches, once every type is known.
#[derive(Clone, Debug)]
pub enum Target {
    Fn(FnRef),
    /// A trait object's function, by its name in the vtable.
    Dyn(String),
    /// A clone that is the value itself.
    Same,
}

/// How many names there can be at the top before the rest goes into a table.
const MOST_LOCALS: usize = 140;
const MORE: &str = "__more";

/// Where a function goes in the script.
#[derive(Clone, Copy, PartialEq)]
pub enum Section {
    Library,
    Data,
    Own,
}

pub struct Func {
    pub name: String,
    /// A function on a table, as `Player.heal`, needs no declaration.
    pub is_local: bool,
    pub text: String,
    pub part: Section,
}

#[derive(Default)]
pub struct Emitter<'a> {
    program: Option<&'a Program>,
    bodies: HashMap<usize, Rc<Body>>,
    consts: HashMap<FnRef, V>,
    names: HashMap<FnRef, String>,
    /// Functions being written, which only a cycle of calls can reach.
    open: HashSet<String>,
    /// Functions whose name was used before they were written.
    early: HashSet<String>,
    pub funcs: Vec<Func>,
    texts: HashMap<(String, String), String>,
    taken: HashSet<String>,
    tables: Vec<(String, String)>,
    members: HashSet<String>,
    const_lines: Vec<String>,
    late_consts: Vec<(String, String)>,
    vtables: Vec<(String, String)>,
    vtable_names: HashMap<(Ty, usize), String>,
    pub types: Vec<(String, String)>,
    type_names: HashMap<Ty, String>,
    copies: HashMap<Ty, bool>,
    templates: HashMap<usize, Option<Rc<Vec<String>>>>,
    /// The user's structs and enums that something changes in place.
    mutated: HashSet<usize>,
    tuples_mutated: bool,
    all_mutated: bool,
    depth: usize,
    /// Every function that was called, for the tests of the library.
    pub reached: HashSet<usize>,
    item_names: HashSet<String>,
    /// Functions that check values from outside, and that make them ready to send.
    pub readers: HashMap<Ty, String>,
    pub writers: HashMap<Ty, String>,
    /// Roblox's services that the script uses, by class.
    pub services: Vec<(String, String)>,
    /// Calls that fail on the server.
    pub client_calls: Vec<(Span, String)>,
}

/// The `luau!` templates that are a function's whole body.
pub fn template_of(decl: &FnDecl) -> Option<Vec<String>> {
    let mut e = decl.body.as_ref()?;
    loop {
        match &*e.kind {
            ExprKind::Block(b, None) => match (&b.stmts[..], &b.tail) {
                ([], Some(tail)) => e = tail,
                ([crate::ast::Stmt::Expr(only, _)], None) => e = only,
                _ => return None,
            },
            ExprKind::Macro(name, args) if &**name == "luau" => {
                // A value after the text is for the real crate.
                let texts = args.iter().map_while(|a| match &*a.expr.kind {
                    ExprKind::Lit(AstLit::Str(s)) => Some(s.to_string()),
                    _ => None,
                });
                return Some(texts.collect());
            }
            _ => return None,
        }
    }
}

impl<'a> Emitter<'a> {
    pub fn new(prog: &'a Program) -> Emitter<'a> {
        let mut e = Emitter { program: Some(prog), ..Emitter::default() };
        let std = prog.root("std");
        let user = |m: usize| prog.mods[m].root != std && &*prog.mods[prog.mods[m].root].name != "roblox";
        e.item_names.extend(prog.fns.iter().filter(|f| user(f.module)).map(|f| f.decl.name.to_string()));
        e.item_names.extend(prog.adts.iter().filter(|a| user(a.module)).map(|a| a.name.to_string()));
        e.item_names.extend(prog.mods.iter().filter(|m| user(m.root)).map(|m| m.name.to_string()));
        e.item_names.extend(prog.consts.iter().filter(|c| user(c.module)).map(|c| c.name.to_string()));
        // Each of the library's types and modules may get a table of functions.
        e.item_names.extend(prog.adts.iter().map(|a| a.name.trim_matches('_').to_string()));
        e.item_names.extend(prog.mods.iter().map(|m| m.name.trim_matches('_').to_string()));
        e.item_names
            .extend(["f32", "f64", "bool", "char", "str", "slice", "array", "tuple", "closure"].map(String::from));
        e.item_names.extend(IntTy::ALL.map(|t| t.name().to_string()));
        e
    }

    pub fn prog(&self) -> &'a Program {
        self.program.expect("an emitter has a program")
    }

    pub fn is_library(&self, module: usize) -> bool {
        let prog = self.prog();
        let root = prog.mods[module].root;
        root == prog.root("std") || (prog.has_crate("roblox") && root == prog.root("roblox"))
    }

    // Bodies

    pub fn body(&mut self, id: usize) -> Result<Rc<Body>> {
        if let Some(body) = self.bodies.get(&id) {
            return Ok(body.clone());
        }
        let body = Rc::new(check_fn(self.prog(), id)?);
        self.bodies.insert(id, body.clone());
        Ok(body)
    }

    pub fn template(&mut self, id: usize) -> Option<Rc<Vec<String>>> {
        let prog = self.prog();
        self.templates.entry(id).or_insert_with(|| template_of(&prog.fns[id].decl).map(Rc::new)).clone()
    }

    /// Checks every function and constant of a crate, used or not.
    pub fn check_crate(&mut self, root: usize) -> Vec<Diag> {
        let prog = self.prog();
        let mut errors = Vec::new();
        for id in 0..prog.fns.len() {
            if prog.mods[prog.fns[id].module].root != root || prog.fns[id].decl.body.is_none() {
                continue;
            }
            let result = match self.template(id) {
                Some(parts) => parts
                    .iter()
                    .try_for_each(|t| parse_template(t, prog.fns[id].decl.span).map(|_| ()))
                    .and_then(|()| prog.sig(id).map(|_| None)),
                None => self.body(id).map(Some),
            };
            let result = result.and_then(|body| check_against_trait(prog, id).map(|()| body));
            match result {
                Ok(Some(body)) => self.note_changes(&body),
                Ok(None) => {}
                Err(e) => errors.push(e),
            }
        }
        for id in 0..prog.impls.len() {
            if prog.mods[prog.impls[id].module].root == root
                && let Err(e) = check_impl(prog, id)
            {
                errors.push(e);
            }
        }
        for id in 0..prog.consts.len() {
            if prog.mods[prog.consts[id].module].root == root
                && prog.consts[id].value.is_some()
                && let Err(e) = check_const(prog, id)
            {
                errors.push(e);
            }
        }
        errors.sort_by_key(|e| e.span.lo);
        errors.dedup();
        errors
    }

    /// Finds the types whose values are changed in place, and so have to be copied.
    fn note_changes(&mut self, body: &Body) {
        let mut body = body.clone();
        for local in &body.locals {
            self.note_ty(&local.ty);
        }
        self.note_expr(&mut body.value);
    }

    fn note_ty(&mut self, ty: &Ty) {
        ty.any(&mut |t| {
            if let Ty::Ref(true, to) = t {
                match &**to {
                    Ty::Adt(id, _) => _ = self.mutated.insert(*id),
                    Ty::Tuple(_) | Ty::Array(..) | Ty::Slice(_) => self.tuples_mutated = true,
                    Ty::Proj(..) => self.all_mutated = true,
                    _ => {}
                }
            }
            false
        });
    }

    fn note_expr(&mut self, e: &mut Expr) {
        self.note_ty(&e.ty);
        if let Kind::Assign(place, _) | Kind::AssignOp(_, place, _) | Kind::Borrow(true, place) = &*e.kind {
            let mut at = place;
            while let Kind::Field(base, _) | Kind::Index(base, _) | Kind::Retype(base) = &*at.kind {
                match &base.ty {
                    Ty::Adt(id, _) => _ = self.mutated.insert(*id),
                    _ => self.tuples_mutated = true,
                }
                at = base;
            }
        }
        e.children_mut(&mut |c| self.note_expr(c));
    }

    // Types

    /// The type with nothing left to find out.
    pub fn norm(&mut self, ty: &Ty) -> Result<Ty> {
        let mut ty = ty.clone();
        for _ in 0..32 {
            let opaque = ty.any(&mut |t| matches!(t, Ty::Opaque(..)));
            let proj = ty.any(&mut |t| matches!(t, Ty::Proj(..)));
            if opaque {
                ty = self.reveal(&ty)?;
            } else if proj {
                let mut s = Solver::new(self.prog(), &[]);
                let next = s.norm(&ty);
                let _ = s.process();
                ty = s.resolve(&next);
            } else {
                break;
            }
        }
        Ok(ty)
    }

    fn reveal(&mut self, ty: &Ty) -> Result<Ty> {
        if let Ty::Opaque(id, args) = ty {
            let owner = self.prog().opaques.borrow()[*id].owner;
            self.body(owner)?;
            let opaques = self.prog().opaques.borrow();
            let def = &opaques[*id];
            let Some(hidden) = &def.hidden else {
                return Err(Diag::new(self.prog().fns[owner].decl.span, "can't tell what this `impl` type is"));
            };
            return Ok(Subst::new(&def.params, args).ty(hidden));
        }
        let mut failed = None;
        let out = ty.map(&mut |t| match self.reveal(t) {
            Ok(t) => t,
            Err(e) => {
                failed = Some(e);
                t.clone()
            }
        });
        failed.map_or(Ok(out), Err)
    }

    pub fn holds(&mut self, name: &str, ty: &Ty) -> bool {
        let prog = self.prog();
        let tr = TraitRef { id: prog.tr(name), args: Rc::from([]) };
        Solver::new(prog, &[]).holds(&Pred::Trait(ty.clone(), tr)) == Tri::Yes
    }

    pub fn is_copy(&mut self, ty: &Ty) -> bool {
        if let Some(known) = self.copies.get(ty) {
            return *known;
        }
        let copy = self.holds("Copy", ty);
        self.copies.insert(ty.clone(), copy);
        copy
    }

    /// A library type that Luau has no table of ours for, such as `String` or `Vector3`.
    fn is_handle(&self, id: usize) -> bool {
        let def = &self.prog().adts[id];
        def.native
            || matches!(def.kind, AdtKind::Class(_))
            || (def.kind == AdtKind::Struct && def.variants[0].ctor == Ctor::Unit && self.is_library(def.module))
    }

    /// Whether values of the type are tables that are changed in place.
    pub fn is_table(&self, ty: &Ty) -> bool {
        let prog = self.prog();
        match ty {
            Ty::Tuple(all) => !all.is_empty(),
            Ty::Array(..) | Ty::Slice(_) | Ty::Dyn(..) => true,
            Ty::Adt(id, args) => {
                if *id == prog.adt("Box") {
                    return self.is_table(&args[0]);
                }
                let def = &prog.adts[*id];
                *id != prog.adt("Option") && *id != prog.adt("Rc") && !self.is_handle(*id) && !def.is_units()
            }
            _ => false,
        }
    }

    /// Whether a value of the type may be `nil`.
    pub fn is_nullable(&self, ty: &Ty) -> bool {
        let prog = self.prog();
        match ty {
            Ty::Tuple(all) => all.is_empty(),
            Ty::Ref(false, to) => self.is_nullable(to),
            Ty::Adt(id, args) => {
                *id == prog.adt("Option")
                    || ((*id == prog.adt("Box") || *id == prog.adt("Rc")) && self.is_nullable(&args[0]))
                    || (&*prog.adts[*id].name == "Variant" && self.is_library(prog.adts[*id].module))
            }
            _ => false,
        }
    }

    /// Whether a value of the type may be `false` or `nil`.
    pub fn is_falsy(&self, ty: &Ty) -> bool {
        match ty {
            Ty::Bool => true,
            Ty::Ref(false, to) => self.is_falsy(to),
            Ty::Adt(id, args) if ["Option", "Box", "Rc"].iter().any(|n| self.prog().adt(n) == *id) => {
                self.is_falsy(&args[0])
            }
            Ty::Adt(id, _) => &*self.prog().adts[*id].name == "Variant" && self.is_handle(*id),
            _ => false,
        }
    }

    /// Whether a copy of the value has to be a table of its own.
    pub fn needs_copy(&mut self, ty: &Ty) -> bool {
        if !self.is_table(ty) || !self.is_copy(ty) {
            return false;
        }
        if self.all_mutated {
            return true;
        }
        let prog = self.prog();
        match ty {
            Ty::Tuple(all) => self.tuples_mutated || all.iter().any(|t| self.needs_copy(t)),
            Ty::Array(of, _) => self.tuples_mutated || self.needs_copy(of),
            Ty::Adt(id, _) if self.is_library(prog.adts[*id].module) => true,
            Ty::Adt(id, args) => {
                if self.mutated.contains(id) {
                    return true;
                }
                let def = &prog.adts[*id];
                let subst = Subst::new(&def.params, args);
                let fields: Vec<Ty> =
                    def.variants.iter().flat_map(|v| v.fields.iter().map(|(_, t)| subst.ty(t))).collect();
                fields.iter().any(|t| self.needs_copy(t))
            }
            _ => true,
        }
    }

    /// Whether every part that a copy shares with the original is safe to share.
    pub fn copies_flat(&mut self, ty: &Ty) -> bool {
        let parts: Vec<Ty> = match ty {
            Ty::Tuple(all) => all.to_vec(),
            Ty::Array(of, _) => vec![(**of).clone()],
            Ty::Adt(id, args) => {
                let def = &self.prog().adts[*id];
                let subst = Subst::new(&def.params, args);
                def.variants.iter().flat_map(|v| v.fields.iter().map(|(_, t)| subst.ty(t))).collect()
            }
            _ => Vec::new(),
        };
        !parts.iter().any(|t| {
            let inner = if let Ty::Adt(id, args) = t
                && *id == self.prog().adt("Option")
            {
                &args[0]
            } else {
                t
            };
            self.needs_copy(inner)
        })
    }

    /// Whether a clone is the value itself.
    pub fn clones_to_itself(&mut self, ty: &Ty) -> bool {
        let prog = self.prog();
        match ty {
            Ty::Int(_) | Ty::F32 | Ty::F64 | Ty::Bool | Ty::Char | Ty::Str | Ty::Never | Ty::Fn(..) => true,
            Ty::Ref(false, _) => true,
            Ty::Tuple(all) => all.is_empty(),
            Ty::Adt(id, args) => {
                *id == prog.adt("Rc")
                    || self.is_handle(*id)
                    || (*id == prog.adt("Option") && self.clones_to_itself(&args[0]))
                    || (prog.adts[*id].is_units() && self.is_copy(ty))
            }
            _ => false,
        }
    }

    /// Whether a key is its own hash key.
    pub fn is_simple_key(&self, ty: &Ty) -> bool {
        match ty {
            Ty::Int(_) | Ty::Bool | Ty::Char | Ty::Str => true,
            Ty::Ref(false, to) => self.is_simple_key(to),
            Ty::Adt(id, args) if *id == self.prog().adt("Box") || *id == self.prog().adt("Rc") => {
                self.is_simple_key(&args[0])
            }
            Ty::Adt(id, _) => {
                *id == self.prog().adt("String") || self.prog().adts[*id].is_units() || self.is_handle(*id)
            }
            _ => false,
        }
    }

    /// A field's name in Luau, or `None` for one with a number.
    pub fn field_name(&self, adt: usize, variant: usize, field: usize) -> Option<String> {
        let def = &self.prog().adts[adt];
        let v = &def.variants[variant];
        if v.ctor != Ctor::Named {
            // A list part and named keys in one table wouldn't get through a remote.
            return (def.kind == AdtKind::Enum).then(|| format!("_{field}"));
        }
        let name = v.fields[field].0.to_string();
        if def.native {
            return Some(pascal(&name));
        }
        let clash = is_keyword(&name) || (def.kind == AdtKind::Enum && name == "tag");
        Some(if clash { name + "_" } else { name })
    }

    /// A variant without fields, as Luau text.
    pub fn unit_text(&self, adt: usize, variant: usize) -> String {
        let def = &self.prog().adts[adt];
        let name = &def.variants[variant].name;
        if def.native { format!("Enum.{}.{name}", def.name) } else { quote(name) }
    }

    /// The type for a signature, for people and for Studio's checks.
    pub fn luau_ty(&mut self, ty: &Ty) -> String {
        let prog = self.prog();
        match ty {
            Ty::Int(_) | Ty::F32 | Ty::F64 => "number".into(),
            Ty::Bool => "boolean".into(),
            Ty::Char | Ty::Str => "string".into(),
            Ty::Never => "never".into(),
            Ty::Tuple(all) if all.is_empty() => "nil".into(),
            Ty::Tuple(all) => {
                let mut types: Vec<String> = all.iter().map(|t| self.luau_ty(t)).collect();
                types.dedup();
                if types.len() == 1 && types[0] != "nil" { format!("{{ {} }}", types[0]) } else { "{ any }".into() }
            }
            Ty::Array(of, _) | Ty::Slice(of) => self.list_ty(of),
            Ty::Ref(true, to) if !self.is_table(to) => "any".into(),
            Ty::Ref(_, to) => self.luau_ty(to),
            Ty::Fn(params, ret) => {
                let params: Vec<String> = params.iter().map(|t| self.luau_ty(t)).collect();
                let ret = if ret.is_unit() || **ret == Ty::Never { "()".into() } else { self.luau_ty(ret) };
                format!("({}) -> {ret}", params.join(", "))
            }
            Ty::Adt(id, args) => {
                if *id == prog.adt("Option") {
                    if self.is_nullable(&args[0]) {
                        return "any".into();
                    }
                    let inner = self.luau_ty(&args[0]);
                    return match &*inner {
                        "any" => inner,
                        _ if inner.contains("->") || inner.contains(" | ") => format!("({inner})?"),
                        _ => inner + "?",
                    };
                }
                if *id == prog.adt("Box") || *id == prog.adt("Rc") {
                    return self.luau_ty(&args[0]);
                }
                if *id == prog.adt("Vec") {
                    return self.list_ty(&args[0]);
                }
                if *id == prog.adt("String") {
                    return "string".into();
                }
                let def = &prog.adts[*id];
                if def.native {
                    return match &*def.name {
                        "Variant" => "any".into(),
                        "Dictionary" => "{ [string]: any }".into(),
                        "Signal" => "RBXScriptSignal".into(),
                        "Connection" => "RBXScriptConnection".into(),
                        "Thread" => "thread".into(),
                        "Function" => "(...any) -> ...any".into(),
                        "ReceiptInfo" => "{ [string]: any }".into(),
                        name if def.is_units() => format!("Enum.{name}"),
                        name => name.into(),
                    };
                }
                if self.is_library(def.module) {
                    return "any".into();
                }
                self.adt_ty(ty, *id, args)
            }
            _ => "any".into(),
        }
    }

    fn list_ty(&mut self, of: &Ty) -> String {
        if self.is_nullable(of) { "{ any }".into() } else { format!("{{ {} }}", self.luau_ty(of)) }
    }

    fn adt_ty(&mut self, ty: &Ty, id: usize, args: &[Ty]) -> String {
        if let Some(name) = self.type_names.get(ty) {
            return name.clone();
        }
        let prog = self.prog();
        let def = &prog.adts[id];
        let mut name = def.name.to_string();
        let mut n = 1;
        while self.type_names.values().any(|t| *t == name) {
            n += 1;
            name = format!("{}{n}", def.name);
        }
        self.type_names.insert(ty.clone(), name.clone());
        let subst = Subst::new(&def.params, args);
        let mut variants = Vec::new();
        for (v, variant) in def.variants.iter().enumerate() {
            if def.is_units() {
                variants.push(quote(&variant.name));
                continue;
            }
            let mut fields = Vec::new();
            if def.kind == AdtKind::Enum {
                fields.push(format!("tag: {}", quote(&variant.name)));
            }
            for (i, (_, field)) in variant.fields.iter().enumerate() {
                let Ok(field) = self.norm(&subst.ty(field)) else { continue };
                let shown =
                    if self.is_nullable(&field) && field.is_unit() { "any".into() } else { self.luau_ty(&field) };
                match self.field_name(id, v, i) {
                    Some(field) => fields.push(format!("{field}: {shown}")),
                    None if i == 0 => fields.push("[number]: any".into()),
                    None => {}
                }
            }
            variants.push(if fields.is_empty() { "{}".into() } else { format!("{{ {} }}", fields.join(", ")) });
        }
        let text = if variants.is_empty() { "never".into() } else { variants.join(" | ") };
        let text = if text.len() > 90 && variants.len() == 1 {
            text.replacen("{ ", "{\n\t", 1).replace(", ", ",\n\t").replace(" }", ",\n}")
        } else if text.len() > 90 {
            format!("\n\t{}", variants.join("\n\t| "))
        } else {
            text
        };
        self.types.push((name.clone(), text));
        name
    }

    // Functions

    /// Finds what a function's name means for these types.
    pub fn resolve(&mut self, f: &FnRef, span: Span) -> Result<Target> {
        let args = f.args.iter().map(|t| self.norm(t)).collect::<Result<Vec<Ty>>>()?;
        let prog = self.prog();
        self.reached.insert(f.id);
        let Parent::Trait(tr) = prog.fns[f.id].parent else {
            return Ok(Target::Fn(FnRef { id: f.id, args }));
        };
        let count = prog.traits[tr].params.len();
        let name = &prog.fns[f.id].decl.name;
        let this = &args[0];
        let of = TraitRef { id: tr, args: args[1..count].into() };
        if let Ty::Dyn(..) = this {
            let bounds = Solver::new(prog, &[]).bounds_of(this);
            if bounds.iter().any(|p| matches!(p, Pred::Trait(_, t) if t.id == tr))
                && prog.fns[f.id].decl.generics.params.is_empty()
                && prog.fns[f.id].decl.has_self
                && !(prog.fns[f.id].decl.name.starts_with("__"))
            {
                return Ok(Target::Dyn(self.dyn_name(this, tr, name)));
            }
        }
        let mut s = Solver::new(prog, &[]);
        match s.select(this, &of, 0) {
            Sel::Impl(id, impl_args) => {
                let def = &prog.impls[id];
                let subst = Subst::new(&def.params, &impl_args);
                for pred in &def.preds {
                    s.require(subst.pred(pred));
                }
                let _ = s.process();
                let Some((_, own)) = def.fns.iter().find(|(n, _)| n == name) else {
                    return Ok(Target::Fn(FnRef { id: f.id, args }));
                };
                let mut all: Vec<Ty> = impl_args.iter().map(|t| s.resolve(t)).collect();
                all.extend_from_slice(&args[count..]);
                let all = all.iter().map(|t| self.norm(t)).collect::<Result<Vec<Ty>>>()?;
                self.reached.insert(*own);
                Ok(Target::Fn(FnRef { id: *own, args: all }))
            }
            Sel::Given if tr == prog.tr("Clone") => Ok(Target::Same),
            Sel::Given if prog.fns[f.id].decl.body.is_some() => Ok(Target::Fn(FnRef { id: f.id, args })),
            _ => {
                let what = format!("{}: {}", prog.show(this), prog.show_trait(&of));
                Err(Diag::new(span, format!("can't tell which `{name}` this calls (`{what}`)")))
            }
        }
    }

    /// A function's name in a trait object. Two traits may share a name, as `fmt`.
    fn dyn_name(&self, this: &Ty, tr: usize, name: &str) -> String {
        let prog = self.prog();
        let same = Solver::new(prog, &[])
            .bounds_of(this)
            .into_iter()
            .filter(|p| matches!(p, Pred::Trait(_, t) if prog.traits[t.id].fns.iter().any(|(n, _)| &**n == name)));
        if same.count() > 1 { format!("{}_{name}", prog.traits[tr].name) } else { safe(name) }
    }

    /// The name of the table of functions for one type behind one `dyn Trait`.
    pub fn vtable(&mut self, ty: &Ty, dynamic: &Ty, span: Span) -> Result<String> {
        let prog = self.prog();
        let Ty::Dyn(main, _) = dynamic else { return Err(Diag::new(span, "this isn't a trait object")) };
        if let Some(name) = self.vtable_names.get(&(ty.clone(), main.id)) {
            return Ok(name.clone());
        }
        let base = format!("{}_{}", self.type_word(ty), prog.traits[main.id].name);
        let mut name = base.clone();
        let mut n = 1;
        while self.vtable_names.values().any(|v| *v == name) {
            n += 1;
            name = format!("{base}{n}");
        }
        self.vtable_names.insert((ty.clone(), main.id), name.clone());
        let mut entries = Vec::new();
        for pred in Solver::new(prog, &[]).bounds_of(dynamic) {
            let Pred::Trait(_, tr) = pred else { continue };
            for (method, id) in &prog.traits[tr.id].fns {
                let decl = &prog.fns[*id].decl;
                if !decl.has_self || !decl.generics.params.is_empty() || method.starts_with("__") {
                    continue;
                }
                let sig = prog.sig(*id)?;
                if sig.params.len() != sig.parent_count {
                    continue;
                }
                // What takes `self` by value isn't callable on an unsized type.
                if matches!(sig.inputs[0], Ty::Param(..)) {
                    continue;
                }
                let args: Vec<Ty> = std::iter::once(ty.clone()).chain(tr.args.iter().cloned()).collect();
                let target = FnRef { id: *id, args };
                let mut text = self.fn_value(&target, span)?.s;
                let by_value = !matches!(sig.inputs[0], Ty::Ref(true, _));
                if !self.is_table(ty) && by_value {
                    let rest: Vec<String> = (1..sig.inputs.len()).map(|i| format!("a{i}")).collect();
                    let params = ["self".to_string()].into_iter().chain(rest.clone()).collect::<Vec<_>>().join(", ");
                    let read = if self.is_nullable(ty) { "rt.load(self)" } else { "self.t[self.k]" };
                    let args = [read.to_string()].into_iter().chain(rest).collect::<Vec<_>>().join(", ");
                    text = format!("function({params})\n\t\treturn {}({args})\n\tend", paren(&text));
                }
                entries.push(format!("\t{} = {text},\n", self.dyn_name(dynamic, tr.id, method)));
            }
        }
        self.vtables.push((name.clone(), format!("{{\n{}}}", entries.concat())));
        Ok(name)
    }

    /// A short word for a type, to build names from.
    pub fn type_word(&self, ty: &Ty) -> String {
        match ty {
            Ty::Adt(id, args) => {
                let name = self.prog().adts[*id].name.to_string();
                args.iter().fold(name, |name, t| format!("{name}_{}", self.type_word(t)))
            }
            Ty::Ref(_, to) => self.type_word(to),
            Ty::Tuple(_) => "tuple".into(),
            Ty::Array(..) => "array".into(),
            Ty::Slice(_) => "slice".into(),
            Ty::Fn(..) => "closure".into(),
            Ty::Dyn(tr, _) => self.prog().traits[tr.id].name.to_string(),
            Ty::Never => "never".into(),
            ty => self.prog().show(ty),
        }
    }

    /// A function as a value.
    pub fn fn_value(&mut self, f: &FnRef, span: Span) -> Result<V> {
        match self.resolve(f, span)? {
            Target::Fn(f) => Ok(V::name(self.instance(&f, span)?)),
            Target::Same => Ok(V::literal("function(x)\n\treturn x\nend")),
            Target::Dyn(name) => {
                let sig = self.prog().sig(f.id)?;
                let rest: String = (1..sig.inputs.len()).map(|i| format!(", a{i}")).collect();
                Ok(V::literal(format!("function(x{rest})\n\treturn x.vt.{name}(x.self{rest})\nend")))
            }
        }
    }

    /// A clone function for values in their slot form, or `nil` if a clone is the value.
    pub fn clone_value(&mut self, ty: &Ty, span: Span) -> Result<V> {
        if self.clones_to_itself(ty) {
            return Ok(V::nil());
        }
        let clone = self.prog().trait_fn("Clone", "clone");
        let f = self.fn_value(&FnRef { id: clone, args: vec![ty.clone()] }, span)?;
        if !self.is_nullable(ty) {
            return Ok(f);
        }
        Ok(V::literal(format!("function(x)\n\treturn rt.slot({}(rt.unslot(x)))\nend", f.at(prec::PATH))))
    }

    /// The Luau name of a function for these types, which is written if it wasn't yet.
    pub fn instance(&mut self, f: &FnRef, span: Span) -> Result<String> {
        if let Some(name) = self.names.get(f) {
            if self.open.contains(name) {
                self.early.insert(name.clone());
            }
            return Ok(name.clone());
        }
        let prog = self.prog();
        let def = &prog.fns[f.id];
        self.depth += 1;
        if self.depth > 200 && f.args.iter().any(|t| type_depth(t) > 24) {
            return Err(Diag::new(def.decl.span, "this function needs endlessly many versions of itself")
                .help("it calls itself with an ever larger type"));
        }
        let base = self.fn_name(f)?;
        let name = self.unique_fn(&base);
        self.names.insert(f.clone(), name.clone());
        self.open.insert(name.clone());
        let text = self.write_fn(f, &name, span);
        self.open.remove(&name);
        self.depth -= 1;
        let text = text?;
        let part = if self.is_library(def.module) { Section::Library } else { Section::Own };
        let is_local = !name.contains('.');
        // Another version may have come out the same.
        let anonymous = text.replacen(&name, "\0", 1);
        if !self.early.contains(&name) && !anonymous.contains(&name) {
            if let Some(same) = self.texts.get(&(base.clone(), anonymous.clone())) {
                let same = same.clone();
                self.names.insert(f.clone(), same.clone());
                self.taken.remove(&name);
                self.members.remove(&name);
                return Ok(same);
            }
            self.texts.insert((base, anonymous), name.clone());
        }
        self.funcs.push(Func { name: name.clone(), is_local, text, part });
        Ok(name)
    }

    /// Where a new name at the top goes: a table, once there are many, since
    /// Luau takes at most 200 local variables.
    fn with_room(&self, base: &str) -> String {
        let is_full = self.taken.len() >= MOST_LOCALS && !base.contains('.');
        if is_full { format!("{MORE}.{base}") } else { base.into() }
    }

    pub fn unique_fn(&mut self, base: &str) -> String {
        let base = &self.with_room(base);
        let mut name = base.to_string();
        let mut n = 1;
        while self.taken.contains(&name) || self.members.contains(&name) {
            n += 1;
            name = format!("{base}__{n}");
        }
        if name.contains('.') { &mut self.members } else { &mut self.taken }.insert(name.clone());
        name
    }

    /// A name at the top of the script.
    pub fn unique_global(&mut self, base: &str) -> String {
        let base = self.with_room(&safe(base));
        let mut name = base.clone();
        let mut n = 1;
        while is_reserved(&name) || self.taken.contains(&name) || self.members.contains(&name) {
            n += 1;
            name = format!("{base}__{n}");
        }
        if name.contains('.') { &mut self.members } else { &mut self.taken }.insert(name.clone());
        name
    }

    /// Whether a variable can't have this name, since something at the top has it.
    pub fn is_taken(&self, name: &str) -> bool {
        self.taken.contains(name) || self.item_names.contains(name) || name.contains("__")
    }

    pub fn table(&mut self, key: &str, base: &str) -> String {
        if let Some((_, name)) = self.tables.iter().find(|(k, _)| k == key) {
            return name.clone();
        }
        let name = self.unique_global(base);
        self.tables.push((key.into(), name.clone()));
        name
    }

    fn fn_name(&mut self, f: &FnRef) -> Result<String> {
        let prog = self.prog();
        let def = &prog.fns[f.id];
        let name = safe(def.decl.name.trim_matches('_'));
        let of_type = match def.parent {
            Parent::None => {
                let mut module = def.module;
                while prog.mods[module].is_block {
                    module = prog.mods[module].parent.unwrap_or(0);
                }
                if prog.mods[module].parent.is_none() && !self.is_library(module) {
                    return Ok(if is_reserved(&name) || name.is_empty() { format!("{name}_") } else { name });
                }
                let word = prog.mods[module].name.trim_matches('_').to_string();
                let key = if self.is_library(module) { word.clone() } else { format!("mod {module}") };
                let table = self.table(&key, &word);
                return Ok(format!("{table}.{name}"));
            }
            Parent::Impl(id) => {
                let imp = &prog.impls[id];
                self.norm(&Subst::new(&imp.params, &f.args).ty(&imp.self_ty))?
            }
            Parent::Trait(_) => f.args[0].clone(),
        };
        let tr = match def.parent {
            Parent::Impl(id) => prog.impls[id].of.as_ref().map(|t| t.id),
            Parent::Trait(id) => Some(id),
            Parent::None => None,
        };
        // Both `Display` and `Debug` call theirs `fmt`.
        let name = match tr {
            Some(tr) if name == "fmt" => prog.traits[tr].name.to_lowercase(),
            _ => name,
        };
        let mut of_type = of_type;
        while let Ty::Ref(_, to) = &of_type {
            of_type = (**to).clone();
        }
        let table = match &of_type {
            Ty::Adt(id, _) => {
                let adt = &prog.adts[*id];
                let word = adt.name.trim_matches('_').to_string();
                let key = if self.is_library(adt.module) { word.clone() } else { format!("adt {id}") };
                self.table(&key, &word)
            }
            ty => {
                let word = match ty {
                    Ty::Int(_) | Ty::F32 | Ty::F64 | Ty::Bool | Ty::Char | Ty::Str => prog.show(ty),
                    ty => self.type_word(ty),
                };
                self.table(&word, &word)
            }
        };
        Ok(format!("{table}.{name}"))
    }

    fn write_fn(&mut self, f: &FnRef, name: &str, span: Span) -> Result<String> {
        let prog = self.prog();
        let def = &prog.fns[f.id];
        if let Some(parts) = self.template(f.id) {
            return self.write_template_fn(f, name, &parts, span);
        }
        if def.decl.body.is_none() {
            return Err(Diag::new(span, format!("`{}` has no body to call", def.decl.name)));
        }
        let mut body = (*self.body(f.id)?).clone();
        let sig = prog.sig(f.id)?;
        self.specialize(&mut body, &Subst::new(&sig.params, &f.args))?;
        let output = self.norm(&Subst::new(&sig.params, &f.args).ty(&sig.output))?;
        let typed = !self.is_library(def.module);
        FnCx::new(self, &mut body)?.function(name, &body, &output, typed)
    }

    fn write_template_fn(&mut self, f: &FnRef, name: &str, parts: &Rc<Vec<String>>, span: Span) -> Result<String> {
        let prog = self.prog();
        let sig = prog.sig(f.id)?;
        let subst = Subst::new(&sig.params, &f.args);
        let mut locals = Vec::new();
        let mut params = Vec::new();
        let mut args = Vec::new();
        for (i, ty) in sig.inputs.iter().enumerate() {
            let ty = self.norm(&subst.ty(ty))?;
            let pname: Name = match &prog.fns[f.id].decl.params[i].0.kind {
                crate::ast::PatKind::Bind { name, .. } => name.clone(),
                crate::ast::PatKind::Path(p) => p.segs[0].name.clone(),
                _ => format!("a{i}").into(),
            };
            locals.push(Local { name: pname, ty: ty.clone(), mutable: false, late: false });
            params.push(Pat { ty: ty.clone(), span, kind: PatKind::Bind { local: i, by_ref: None, sub: None } });
            args.push(Expr { ty, span, kind: Box::new(Kind::Local(i)) });
        }
        let _ = parts;
        let output = self.norm(&subst.ty(&sig.output))?;
        let value = Expr { ty: output.clone(), span, kind: Box::new(Kind::Call(f.clone(), args)) };
        let mut body = Body { locals, params, value };
        FnCx::new(self, &mut body)?.function(name, &body, &output, false)
    }

    /// Replaces the generic parameters in a body.
    pub fn specialize(&mut self, body: &mut Body, subst: &Subst) -> Result<()> {
        let mut failed = None;
        let mut known: HashMap<Ty, Ty> = HashMap::new();
        let mut fix = |ty: &mut Ty| {
            if let Some(done) = known.get(ty) {
                *ty = done.clone();
                return;
            }
            match self.norm(&subst.ty(ty)) {
                Ok(done) => {
                    known.insert(ty.clone(), done.clone());
                    *ty = done;
                }
                Err(e) => failed = Some(e),
            }
        };
        for local in &mut body.locals {
            fix(&mut local.ty);
        }
        for p in &mut body.params {
            p.each_ty(&mut fix);
        }
        body.value.each_ty(&mut fix);
        failed.map_or(Ok(()), Err)
    }

    // Constants

    /// A constant's value, or the name of the variable that holds it.
    pub fn constant(&mut self, c: &FnRef, span: Span) -> Result<V> {
        let prog = self.prog();
        let mut c = FnRef { id: c.id, args: c.args.iter().map(|t| self.norm(t)).collect::<Result<_>>()? };
        if let Parent::Trait(tr) = prog.consts[c.id].parent {
            let count = prog.traits[tr].params.len();
            let of = TraitRef { id: tr, args: c.args[1..count].into() };
            let mut s = Solver::new(prog, &[]);
            if let Sel::Impl(id, args) = s.select(&c.args[0], &of, 0) {
                let own = prog.impls[id].consts.iter().find(|(n, _)| *n == prog.consts[c.id].name);
                if let Some((_, own)) = own {
                    c = FnRef { id: *own, args: args.iter().map(|t| s.resolve(t)).collect() };
                }
            }
        }
        if let Some(known) = self.consts.get(&c) {
            return Ok(known.clone());
        }
        let def = &prog.consts[c.id];
        if def.value.is_none() {
            return Err(Diag::new(span, format!("`{}` has no value here", def.name)));
        }
        let mut body = check_const(prog, c.id)?;
        let params = match def.parent {
            Parent::Impl(id) => prog.impls[id].params.clone(),
            Parent::Trait(id) => prog.traits[id].params.clone(),
            Parent::None => Vec::new(),
        };
        self.specialize(&mut body, &Subst::new(&params, &c.args))?;
        let ty = body.value.ty.clone();
        let mut cx = FnCx::new(self, &mut body)?;
        let (lines, value) = cx.constant(&body.value)?;
        let library = self.is_library(def.module);
        if library && lines.is_empty() && value.eff == Eff::Const && !self.is_table(&ty) {
            self.consts.insert(c, value.clone());
            return Ok(value);
        }
        let name = self.unique_global(&def.name);
        let is_simple = lines.is_empty() && value.eff == Eff::Const && value.s.len() < 200 && !value.s.contains('\n');
        // Such as `Vector3.new(0, 5, 0)`: it needs nothing that comes later.
        let early = lines.is_empty()
            && value.eff <= Eff::Read
            && matches!(&ty, Ty::Adt(id, _) if prog.adts[*id].native)
            && !self.late_consts.iter().any(|(n, _)| value.s.contains(&**n));
        if is_simple || early {
            let local = if name.contains('.') { "" } else { "local " };
            self.const_lines.push(format!("{local}{name} = {}\n", value.s));
        } else if lines.is_empty() {
            self.late_consts.push((name.clone(), format!("{name} = {}\n", value.s)));
        } else {
            let text = format!("do\n{}\t{name} = {}\nend\n", render(&lines, 1), indent(&value.s, 1));
            self.late_consts.push((name.clone(), text));
        }
        let mut v = V::name(name);
        v.num = value.num.filter(|_| is_simple);
        self.consts.insert(c, v.clone());
        Ok(v)
    }

    // The script

    /// Puts the script together. `run` is what it ends with.
    pub fn finish(self, header: &str, run: &str) -> String {
        let mut code = String::new();
        if self.taken.len() >= MOST_LOCALS {
            code.push_str(&format!(
                "-- For what no longer fits in Luau's 200 local variables\nlocal {MORE} = {{}}\n\n"
            ));
        }
        let mut services = self.services.clone();
        services.sort();
        for (class, name) in &services {
            let local = if name.contains('.') { "" } else { "local " };
            code.push_str(&format!("{local}{name} = game:GetService({})\n", quote(class)));
        }
        if !services.is_empty() {
            code.push('\n');
        }
        for line in &self.const_lines {
            code.push_str(line);
        }
        if !self.const_lines.is_empty() {
            code.push('\n');
        }
        let mut types = String::new();
        for (name, text) in &self.types {
            let gap = if text.starts_with('\n') { "" } else { " " };
            types.push_str(&format!("type {name} ={gap}{text}\n"));
        }
        if !types.is_empty() {
            types.push('\n');
        }
        let of = |part: Section| self.funcs.iter().filter(|f| f.part == part).collect::<Vec<_>>();
        let mut out = String::new();
        let late: Vec<&str> = self.late_consts.iter().map(|(n, _)| &**n).filter(|n| !n.contains('.')).collect();
        let mut tables: Vec<String> = Vec::new();
        for (_, table) in &self.tables {
            if self.funcs.iter().any(|f| f.name.rsplit_once('.').is_some_and(|(of, _)| of == table)) {
                let local = if table.contains('.') { "" } else { "local " };
                tables.push(format!("{local}{table} = {{}}\n"));
            }
        }
        if !self.vtables.is_empty() {
            tables.push("local vtables = {}\n".into());
        }
        for table in &tables {
            code.push_str(table);
        }
        if !tables.is_empty() {
            code.push('\n');
        }
        if !late.is_empty() {
            code.push_str(&format!("local {}\n\n", late.join(", ")));
        }
        let early: Vec<&str> =
            self.funcs.iter().filter(|f| f.is_local && self.early.contains(&f.name)).map(|f| &*f.name).collect();
        if !early.is_empty() {
            code.push_str(&format!("local {}\n\n", early.join(", ")));
        }
        for (title, funcs) in [
            ("-- From Rust's standard library\n\n", of(Section::Library)),
            ("-- Values from outside this script, and to it\n\n", of(Section::Data)),
            ("", of(Section::Own)),
        ] {
            if !funcs.is_empty() {
                code.push_str(title);
            }
            for f in funcs {
                let (note, body) = match f.text.split_once('\n') {
                    Some((note, body)) if note.starts_with("--") => (Some(note), body),
                    _ => (None, &*f.text),
                };
                if let Some(note) = note {
                    code.push_str(note);
                    code.push('\n');
                }
                if f.is_local && !self.early.contains(&f.name) {
                    code.push_str("local ");
                }
                code.push_str(body);
                code.push('\n');
            }
        }
        for (name, text) in &self.vtables {
            code.push_str(&format!("vtables.{name} = {text}\n\n"));
        }
        for (_, text) in &self.late_consts {
            code.push_str(text);
        }
        if !self.late_consts.is_empty() {
            code.push('\n');
        }
        code.push_str(run);
        let prints_parts = code.contains("rt.print(");
        if prints_parts {
            code.push_str("rt.flush()\n");
        }
        out.push_str(header);
        out.push('\n');
        out.push_str(&crate::runtime::select(&code));
        if prints_parts {
            out.push_str("-- A whole line comes after any part of one that waits.\n");
            out.push_str("local function print(text: string)\n\trt.print(text .. \"\\n\")\nend\n\n");
        }
        out.push_str(&types);
        out.push_str(&code);
        let mut text = out.trim_end().to_string();
        text.push('\n');
        text
    }
}

fn type_depth(ty: &Ty) -> usize {
    let mut most = 0;
    ty.map(&mut |t| {
        most = most.max(type_depth(t));
        t.clone()
    });
    most + 1
}

/// Roblox's way to write a name: `look_vector` is `LookVector`.
fn pascal(name: &str) -> String {
    let word = |w: &str| w[..1].to_uppercase() + &w[1..];
    name.split('_').map(word).collect()
}

/// A name that Luau takes.
pub fn safe(name: &str) -> String {
    let name: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    if is_keyword(&name) { name + "_" } else { name }
}

pub fn paren(text: &str) -> String {
    if text.starts_with("function(") { format!("({text})") } else { text.into() }
}

/// Lines of code, with how deep each one is.
pub type Lines = Vec<(usize, String)>;

pub fn indent(text: &str, by: usize) -> String {
    text.replace('\n', &format!("\n{}", "\t".repeat(by)))
}

pub fn render(lines: &Lines, by: usize) -> String {
    let mut out = String::new();
    for (depth, line) in lines {
        out.push_str(&"\t".repeat(depth + by));
        out.push_str(&indent(line, depth + by));
        out.push('\n');
    }
    out
}
