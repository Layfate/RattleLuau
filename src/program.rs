//! Every item of every crate: its names, its generics and its signature.

use crate::ast::*;
use crate::derive::derive;
use crate::format::Show;
use crate::span::{Diag, Result, SourceMap, Span, bail};
use crate::types::*;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    Mod(usize),
    Adt(usize),
    Variant(usize, usize),
    Trait(usize),
    Fn(usize),
    Const(usize),
    Alias(usize),
}

#[derive(Default)]
pub struct Names {
    own: HashMap<Name, Binding>,
    globs: HashMap<Name, Binding>,
}

impl Names {
    pub fn get(&self, name: &str) -> Option<Binding> {
        self.own.get(name).or_else(|| self.globs.get(name)).copied()
    }
}

pub struct Module {
    pub name: Name,
    pub parent: Option<usize>,
    pub root: usize,
    /// A block's items. Lookup goes on to the parent.
    pub is_block: bool,
    pub types: Names,
    pub values: Names,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdtKind {
    Struct,
    Enum,
    /// A Roblox class, with its parent.
    Class(Option<usize>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ctor {
    Unit,
    Tuple,
    Named,
}

pub struct Variant {
    pub name: Name,
    pub ctor: Ctor,
    pub fields: Vec<(Name, Ty)>,
    pub discriminant: i64,
}

impl Variant {
    fn unit(name: &Name, discriminant: i64) -> Variant {
        Variant { name: name.clone(), ctor: Ctor::Unit, fields: Vec::new(), discriminant }
    }
}

pub struct AdtDef {
    pub name: Name,
    pub module: usize,
    pub kind: AdtKind,
    /// One of Roblox's own types, which Luau already has.
    pub native: bool,
    pub params: Vec<ParamDef>,
    pub preds: Vec<Pred>,
    pub variants: Vec<Variant>,
}

impl AdtDef {
    /// An enum whose variants all have no fields.
    pub fn is_units(&self) -> bool {
        self.kind == AdtKind::Enum && self.variants.iter().all(|v| v.ctor == Ctor::Unit)
    }
}

pub struct TraitDef {
    pub name: Name,
    /// `Self` is the first.
    pub params: Vec<ParamDef>,
    pub supers: Vec<Pred>,
    /// Each associated type, with its bounds, which are about its projection, and its default.
    pub assoc: Vec<(Name, Vec<Pred>, Option<Ty>)>,
    pub fns: Vec<(Name, usize)>,
    pub consts: Vec<(Name, usize)>,
}

pub struct ImplDef {
    pub module: usize,
    pub span: Span,
    pub params: Vec<ParamDef>,
    pub preds: Vec<Pred>,
    pub of: Option<TraitRef>,
    pub self_ty: Ty,
    pub assoc: Vec<(Name, Ty)>,
    pub fns: Vec<(Name, usize)>,
    pub consts: Vec<(Name, usize)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parent {
    None,
    Impl(usize),
    Trait(usize),
}

pub struct FnDef {
    pub decl: Rc<FnDecl>,
    pub module: usize,
    pub parent: Parent,
    pub is_pub: bool,
    sig: OnceCell<Rc<Sig>>,
}

pub struct Sig {
    /// The parent's, then the function's own.
    pub params: Vec<ParamDef>,
    pub parent_count: usize,
    pub preds: Vec<Pred>,
    pub inputs: Vec<Ty>,
    pub output: Ty,
}

pub struct ConstDef {
    pub name: Name,
    pub module: usize,
    pub parent: Parent,
    pub ty: TyAst,
    pub value: Option<Rc<Expr>>,
    pub is_static: bool,
    pub is_pub: bool,
    pub span: Span,
}

pub struct AliasDef {
    module: usize,
    generics: Generics,
    ty: TyAst,
}

pub struct OpaqueDef {
    pub owner: usize,
    pub params: Vec<ParamDef>,
    /// The bounds, as predicates on the parameter with this id.
    pub this: u32,
    pub bounds: Vec<Pred>,
    pub hidden: Option<Ty>,
}

/// What names mean at a place.
#[derive(Clone, Default)]
pub struct Scope {
    pub module: usize,
    pub params: Vec<(Name, Ty)>,
    pub preds: Vec<Pred>,
    pub self_ty: Option<Ty>,
    /// `Self::Name` in an impl.
    pub assoc: Vec<(Name, Ty)>,
    pub self_trait: Option<TraitRef>,
}

/// What `_` and `impl Trait` mean at a place.
pub trait Holes {
    fn infer(&mut self, span: Span) -> Result<Ty> {
        Err(Diag::new(span, "`_` isn't allowed here").help("write the type"))
    }
    fn impl_trait(&mut self, _: &Program, _: &Scope, _: &[Path], span: Span) -> Result<Ty> {
        Err(Diag::new(span, "`impl Trait` isn't allowed here").help("it goes in a function's parameters or result"))
    }
    /// Whether left out generic arguments are inferred.
    fn fills(&self) -> bool {
        false
    }
}

pub struct NoHoles;
impl Holes for NoHoles {}

/// The library's items that the compiler itself knows.
#[derive(Default)]
pub struct Lang {
    adts: HashMap<&'static str, usize>,
    traits: HashMap<&'static str, usize>,
}

const LANG_ADTS: &[&str] = &[
    "Option",
    "Result",
    "Box",
    "Rc",
    "Vec",
    "String",
    "Range",
    "RangeInclusive",
    "RangeFrom",
    "RangeTo",
    "RangeToInclusive",
    "RangeFull",
    "Ordering",
    "Iter",
    "Formatter",
];
const LANG_TRAITS: &[&str] = &[
    "Copy",
    "Default",
    "Clone",
    "Deref",
    "DerefMut",
    "Iterator",
    "IntoIterator",
    "PartialEq",
    "PartialOrd",
    "Ord",
    "Display",
    "Debug",
    "From",
    "Index",
    "IndexMut",
    "Add",
    "Sub",
    "Mul",
    "Div",
    "Rem",
    "Neg",
    "Not",
    "BitAnd",
    "BitOr",
    "BitXor",
    "Shl",
    "Shr",
    "AddAssign",
    "SubAssign",
    "MulAssign",
    "DivAssign",
    "RemAssign",
    "BitAndAssign",
    "BitOrAssign",
    "BitXorAssign",
    "ShlAssign",
    "ShrAssign",
    "Eq",
    "Hash",
    "LowerHex",
    "UpperHex",
    "Binary",
    "Octal",
];

#[derive(Default)]
pub struct Program {
    pub sources: SourceMap,
    pub adts: Vec<AdtDef>,
    pub traits: Vec<TraitDef>,
    pub fns: Vec<FnDef>,
    pub impls: Vec<ImplDef>,
    pub consts: Vec<ConstDef>,
    aliases: Vec<AliasDef>,
    pub mods: Vec<Module>,
    crates: HashMap<Name, usize>,
    prelude: Option<usize>,
    /// Blocks with items, by where they start.
    pub blocks: HashMap<u32, usize>,
    pub inherent: HashMap<Name, Vec<(usize, usize)>>,
    pub inherent_consts: HashMap<Name, Vec<(usize, usize)>>,
    pub impls_of: HashMap<usize, Vec<usize>>,
    pub traits_with: HashMap<Name, Vec<usize>>,
    pub opaques: RefCell<Vec<OpaqueDef>>,
    next_param: Cell<u32>,
    lang: Lang,
}

/// Work that has to wait until every name is known.
#[derive(Default)]
struct Pending {
    uses: Vec<(usize, UseDecl)>,
    adts: Vec<(usize, Item)>,
    traits: Vec<(usize, TraitDecl, usize)>,
    impls: Vec<(usize, ImplDecl, Span)>,
}

impl Program {
    pub fn adt(&self, name: &str) -> usize {
        *self.lang.adts.get(name).unwrap_or_else(|| panic!("no `{name}`"))
    }

    pub fn tr(&self, name: &str) -> usize {
        *self.lang.traits.get(name).unwrap_or_else(|| panic!("no `{name}`"))
    }

    pub fn is_adt(&self, ty: &Ty, name: &str) -> bool {
        matches!(ty, Ty::Adt(id, _) if self.lang.adts.get(name) == Some(id))
    }

    pub fn has_crate(&self, name: &str) -> bool {
        self.crates.contains_key(name)
    }

    pub fn root(&self, name: &str) -> usize {
        self.crates[name]
    }

    /// Adds a crate. The crates that it uses have to be there already.
    pub fn add_crate(&mut self, name: &str, items: Vec<Item>) -> Result<()> {
        let mut pending = Pending::default();
        let root = self.add_module(name.into(), None, false);
        self.crates.insert(name.into(), root);
        if name == "std" {
            self.crates.insert("core".into(), root);
            self.crates.insert("alloc".into(), root);
        }
        self.declare(root, items, &mut pending)?;
        self.resolve_uses(pending.uses)?;
        if name == "std" {
            self.find_lang(root);
        }
        for (id, item) in &pending.adts {
            let scope = Scope { module: self.adts[*id].module, ..Scope::default() };
            if let ItemKind::Struct(g, _) | ItemKind::Enum(g, _) = &item.kind {
                self.adts[*id].params = self.new_params(g, &scope)?;
            }
        }
        for (id, item) in &pending.adts {
            self.define_adt(*id, item)?;
        }
        for (id, decl, module) in &pending.traits {
            self.define_trait(*id, decl, *module)?;
        }
        for (module, decl, span) in pending.impls {
            self.define_impl(module, decl, span)?;
        }
        Ok(())
    }

    fn find_lang(&mut self, root: usize) {
        let prelude = self.crates_child(root, "prelude");
        self.prelude = prelude;
        for m in 0..self.mods.len() {
            for (table, names) in [(true, LANG_ADTS), (false, LANG_TRAITS)] {
                for name in names {
                    match self.mods[m].types.own.get(*name) {
                        Some(Binding::Adt(id)) if table => {
                            self.lang.adts.entry(name).or_insert(*id);
                        }
                        Some(Binding::Trait(id)) if !table => {
                            self.lang.traits.entry(name).or_insert(*id);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn crates_child(&self, module: usize, name: &str) -> Option<usize> {
        match self.mods[module].types.get(name) {
            Some(Binding::Mod(id)) => Some(id),
            _ => None,
        }
    }

    fn add_module(&mut self, name: Name, parent: Option<usize>, is_block: bool) -> usize {
        let id = self.mods.len();
        let root = parent.map_or(id, |p| self.mods[p].root);
        self.mods.push(Module { name, parent, root, is_block, types: Names::default(), values: Names::default() });
        id
    }

    fn bind(&mut self, module: usize, name: &Name, to: Binding, value: bool, span: Span) -> Result<()> {
        let m = &mut self.mods[module];
        let names = if value { &mut m.values } else { &mut m.types };
        if names.own.insert(name.clone(), to).is_some_and(|old| old != to) {
            return Err(Diag::new(span, format!("`{name}` is defined twice here")).help("rename one of them"));
        }
        Ok(())
    }

    fn declare(&mut self, module: usize, items: Vec<Item>, pending: &mut Pending) -> Result<()> {
        for item in items {
            self.declare_scopes(module, &item, pending)?;
            let native = &*self.mods[self.mods[module].root].name == "roblox";
            for decl in derive(&item, native)? {
                pending.impls.push((module, decl, item.span));
            }
            let (name, span) = (item.name.clone(), item.span);
            match item.kind {
                ItemKind::Fn(decl) => {
                    let id = self.add_fn(decl, module, Parent::None, item.is_pub);
                    self.bind(module, &name, Binding::Fn(id), true, span)?;
                }
                ItemKind::Struct(..) | ItemKind::Enum(..) | ItemKind::Class(_) => {
                    let id = self.adts.len();
                    let kind = match &item.kind {
                        ItemKind::Struct(..) => AdtKind::Struct,
                        ItemKind::Enum(..) => AdtKind::Enum,
                        _ => AdtKind::Class(None),
                    };
                    let (params, preds) = (Vec::new(), Vec::new());
                    // A `use` may name a variant before the enum is defined.
                    let variants = match &item.kind {
                        ItemKind::Enum(_, all) => all.iter().map(|v| Variant::unit(&v.name, 0)).collect(),
                        _ => Vec::new(),
                    };
                    self.adts.push(AdtDef { name: name.clone(), module, kind, native, params, preds, variants });
                    self.bind(module, &name, Binding::Adt(id), false, span)?;
                    if matches!(&item.kind, ItemKind::Struct(_, Fields::Unit | Fields::Tuple(_))) {
                        self.bind(module, &name, Binding::Variant(id, 0), true, span)?;
                    }
                    pending.adts.push((id, item));
                }
                ItemKind::Trait(decl) => {
                    let id = self.traits.len();
                    let this = self.param("Self".into());
                    let mut params = vec![this];
                    params.extend(decl.generics.params.iter().map(|p| self.param(p.name.clone())));
                    let assoc = decl.items.iter().filter_map(|i| match i {
                        AssocItem::Type(name, ..) => Some((name.clone(), Vec::new(), None)),
                        _ => None,
                    });
                    self.traits.push(TraitDef {
                        name: name.clone(),
                        params,
                        supers: Vec::new(),
                        assoc: assoc.collect(),
                        fns: Vec::new(),
                        consts: Vec::new(),
                    });
                    self.bind(module, &name, Binding::Trait(id), false, span)?;
                    pending.traits.push((id, decl, module));
                }
                ItemKind::Impl(decl) => pending.impls.push((module, decl, span)),
                ItemKind::Const(ty, value) => {
                    let id = self.add_const(&name, module, Parent::None, ty, Some(value), span);
                    self.consts[id].is_pub = item.is_pub;
                    self.bind(module, &name, Binding::Const(id), true, span)?;
                }
                ItemKind::Static(ty, value) => {
                    let id = self.add_const(&name, module, Parent::None, ty, Some(value), span);
                    self.consts[id].is_static = true;
                    self.bind(module, &name, Binding::Const(id), true, span)?;
                }
                ItemKind::Use(all) => pending.uses.extend(all.into_iter().map(|u| (module, u))),
                ItemKind::Mod(items) => {
                    let id = self.add_module(name.clone(), Some(module), false);
                    self.bind(module, &name, Binding::Mod(id), false, span)?;
                    self.declare(id, items.unwrap_or_default(), pending)?;
                }
                ItemKind::Alias(generics, ty) => {
                    self.aliases.push(AliasDef { module, generics, ty });
                    self.bind(module, &name, Binding::Alias(self.aliases.len() - 1), false, span)?;
                }
            }
        }
        Ok(())
    }

    /// Gives each block that declares items a module, inside the one around it.
    fn declare_scopes(&mut self, module: usize, item: &Item, pending: &mut Pending) -> Result<()> {
        let mut scopes: Vec<&ItemScope> = item.scopes.iter().collect();
        scopes.sort_by_key(|s| (s.span.lo, std::cmp::Reverse(s.span.hi)));
        let mut open: Vec<(u32, usize)> = Vec::new();
        for scope in scopes {
            open.retain(|(hi, _)| *hi >= scope.span.hi);
            let parent = open.last().map_or(module, |(_, id)| *id);
            let id = self.add_module(item.name.clone(), Some(parent), true);
            self.blocks.insert(scope.span.lo, id);
            open.push((scope.span.hi, id));
            self.declare(id, scope.items.clone(), pending)?;
        }
        Ok(())
    }

    fn add_fn(&mut self, decl: Rc<FnDecl>, module: usize, parent: Parent, is_pub: bool) -> usize {
        self.fns.push(FnDef { decl, module, parent, is_pub, sig: OnceCell::new() });
        self.fns.len() - 1
    }

    fn add_const(
        &mut self,
        name: &Name,
        module: usize,
        parent: Parent,
        ty: TyAst,
        value: Option<Rc<Expr>>,
        span: Span,
    ) -> usize {
        self.consts.push(ConstDef {
            name: name.clone(),
            module,
            parent,
            ty,
            value,
            is_static: false,
            is_pub: false,
            span,
        });
        self.consts.len() - 1
    }

    fn param(&self, name: Name) -> ParamDef {
        self.next_param.set(self.next_param.get() + 1);
        ParamDef { id: self.next_param.get(), name, is_const: false, default: None }
    }

    // Names

    fn resolve_uses(&mut self, mut uses: Vec<(usize, UseDecl)>) -> Result<()> {
        loop {
            let mut progress = false;
            let mut left = Vec::new();
            for (module, decl) in uses {
                let Some(alias) = &decl.alias else {
                    // A glob is read again each round, since its module may still grow.
                    if let Ok(from) = self.lookup_mod(module, &decl.path, decl.span) {
                        progress |= self.copy_glob(module, from);
                    }
                    left.push((module, decl));
                    continue;
                };
                let ty = self.lookup_names(module, &decl.path, false);
                let value = self.lookup_names(module, &decl.path, true);
                let mut new = false;
                for (found, is_value) in [(ty, false), (value, true)] {
                    let Some(found) = found else { continue };
                    let names = &self.mods[module];
                    let names = if is_value { &names.values } else { &names.types };
                    if names.own.get(alias) != Some(&found) {
                        self.bind(module, alias, found, is_value, decl.span)?;
                        new = true;
                    }
                }
                progress |= new;
                left.push((module, decl));
            }
            uses = left;
            if !progress {
                break;
            }
        }
        for (module, decl) in &uses {
            let found = match &decl.alias {
                None => self.lookup_mod(*module, &decl.path, decl.span).is_ok(),
                Some(_) => [false, true].iter().any(|v| self.lookup_names(*module, &decl.path, *v).is_some()),
            };
            if !found {
                let path = decl.path.join("::");
                let mut diag = Diag::new(decl.span, format!("can't find `{path}`"));
                let std = matches!(&*decl.path[0], "std" | "core" | "alloc");
                if std {
                    diag = diag.help(Self::instead_of(&path));
                } else if &*decl.path[0] == "roblox" {
                    diag = diag.help("the Roblox crate's names are Roblox's own, such as `Players` or `Vector3`");
                }
                return Err(diag);
            }
        }
        Ok(())
    }

    /// The module or the enum that a glob names, as the module or the enum's binding.
    fn lookup_mod(&self, module: usize, path: &[Name], span: Span) -> Result<Binding> {
        if path.is_empty() {
            return Err(Diag::new(span, "expected a path before `*`"));
        }
        match self.lookup_names(module, path, false) {
            Some(b @ (Binding::Mod(_) | Binding::Adt(_))) => Ok(b),
            _ => Err(Diag::new(span, format!("can't find `{}`", path.join("::")))),
        }
    }

    fn copy_glob(&mut self, module: usize, from: Binding) -> bool {
        let mut found = Vec::new();
        match from {
            Binding::Mod(from) if from != module => {
                for (names, value) in [(&self.mods[from].types, false), (&self.mods[from].values, true)] {
                    found.extend(names.own.iter().chain(&names.globs).map(|(n, b)| (n.clone(), *b, value)));
                }
            }
            Binding::Adt(id) => {
                for (i, v) in self.adts[id].variants.iter().enumerate() {
                    for value in [false, true] {
                        found.push((v.name.clone(), Binding::Variant(id, i), value));
                    }
                }
            }
            _ => {}
        }
        let mut new = false;
        for (name, binding, value) in found {
            let m = &mut self.mods[module];
            let names = if value { &mut m.values } else { &mut m.types };
            new |= names.globs.insert(name, binding) != Some(binding);
        }
        new
    }

    /// The module itself, past any blocks.
    fn real_module(&self, mut module: usize) -> usize {
        while self.mods[module].is_block {
            module = self.mods[module].parent.unwrap_or(0);
        }
        module
    }

    /// A name with nothing before it.
    pub fn lookup(&self, module: usize, name: &str, value: bool) -> Option<Binding> {
        let of = |m: usize| if value { &self.mods[m].values } else { &self.mods[m].types };
        let mut at = module;
        loop {
            if let Some(found) = of(at).get(name) {
                return Some(found);
            }
            match self.mods[at].parent {
                Some(parent) if self.mods[at].is_block => at = parent,
                _ => break,
            }
        }
        if !value && let Some(root) = self.crates.get(name) {
            return Some(Binding::Mod(*root));
        }
        of(self.prelude?).get(name)
    }

    /// Resolves a path of plain names. The last is looked up as a value or as a type.
    pub fn lookup_names(&self, module: usize, path: &[Name], value: bool) -> Option<Binding> {
        let mut at = match &*path[0] {
            "crate" => Binding::Mod(self.mods[module].root),
            "self" => Binding::Mod(self.real_module(module)),
            "super" => Binding::Mod(self.real_module(self.mods[self.real_module(module)].parent?)),
            first => self.lookup(module, first, value && path.len() == 1)?,
        };
        for (i, name) in path.iter().enumerate().skip(1) {
            let last = i + 1 == path.len();
            at = match at {
                Binding::Mod(m) if &**name == "super" => Binding::Mod(self.real_module(self.mods[m].parent?)),
                Binding::Mod(m) if value && last => self.mods[m].values.get(name)?,
                Binding::Mod(m) => self.mods[m].types.get(name)?,
                Binding::Adt(id) if self.adts[id].kind == AdtKind::Enum => {
                    Binding::Variant(id, self.adts[id].variants.iter().position(|v| v.name == *name)?)
                }
                _ => return None,
            };
        }
        Some(at)
    }

    /// The traits whose methods can be called in a module.
    pub fn traits_in_scope(&self, module: usize) -> HashSet<usize> {
        let mut out = HashSet::new();
        let mut at = Some(module);
        while let Some(m) = at {
            let types = &self.mods[m].types;
            out.extend(types.own.values().chain(types.globs.values()).filter_map(|b| match b {
                Binding::Trait(id) => Some(*id),
                _ => None,
            }));
            at = if self.mods[m].is_block { self.mods[m].parent } else { self.prelude.filter(|p| *p != m) };
        }
        out
    }

    /// A function in the library's `__rt` module.
    pub fn rt_fn(&self, name: &str) -> usize {
        match self.lookup_names(self.root("std"), &["__rt".into(), name.into()], true) {
            Some(Binding::Fn(id)) => id,
            _ => panic!("the library lacks `__rt::{name}`"),
        }
    }

    pub fn trait_fn(&self, of: &str, name: &str) -> usize {
        let fns = &self.traits[self.tr(of)].fns;
        fns.iter().find(|(n, _)| &**n == name).map(|(_, id)| *id).expect("a lang trait's function")
    }

    /// The trait that a format uses, and its function.
    pub fn format_trait(&self, show: Show) -> (usize, usize) {
        let name = match show {
            Show::Display => "Display",
            Show::Debug => "Debug",
            Show::Hex => "LowerHex",
            Show::UpperHex => "UpperHex",
            Show::Binary => "Binary",
            Show::Octal => "Octal",
        };
        (self.tr(name), self.trait_fn(name, "fmt"))
    }

    /// The names in scope that look like `name`.
    pub fn similar(&self, module: usize, name: &str, extra: &[Name]) -> Option<String> {
        let mut names: Vec<Name> = extra.to_vec();
        let mut at = Some(module);
        while let Some(m) = at {
            for table in [&self.mods[m].types, &self.mods[m].values] {
                names.extend(table.own.keys().cloned());
                names.extend(table.globs.keys().cloned());
            }
            at = if self.mods[m].is_block { self.mods[m].parent } else { None };
        }
        if let Some(prelude) = self.prelude {
            names.extend(self.mods[prelude].types.own.keys().cloned());
            names.extend(self.mods[prelude].types.globs.keys().cloned());
        }
        names.retain(|n| !n.starts_with("__"));
        closest(name, names.iter().map(|n| &**n))
    }

    /// What to write instead of a part of `std` that isn't there.
    fn instead_of(path: &str) -> &'static str {
        let part = path.split("::").nth(1).unwrap_or("");
        match part {
            _ if path.ends_with("::Weak") => {
                "Luau frees values that only refer to each other, so an `Rc` does here too"
            }
            "thread" => "use `roblox::task::spawn` to run code beside this, and `roblox::task::wait` to wait",
            "sync" => "a script is one thread: use `Rc` and `RefCell`",
            "time" => "use `roblox::clock()`, which gives seconds as an `f64`",
            "fs" | "io" | "net" | "env" | "process" | "path" => {
                "Roblox scripts can't reach the computer that they run on"
            }
            _ => "RattleLuau's standard library doesn't have it (yet)",
        }
    }

    // Generics and bounds

    /// Declares parameters in the scope, and lowers their bounds and the `where`s.
    fn lower_generics(&self, scope: &mut Scope, generics: &Generics, params: &[ParamDef]) -> Result<Vec<Pred>> {
        let from = scope.preds.len();
        scope.params.extend(params.iter().map(|p| (p.name.clone(), p.ty())));
        for (ast, def) in generics.params.iter().zip(params) {
            for bound in &ast.bounds {
                self.lower_bound(scope, &def.ty(), bound)?;
            }
        }
        for (ty, bounds) in &generics.wheres {
            let ty = self.lower_ty(scope, ty, &mut NoHoles)?;
            for bound in bounds {
                self.lower_bound(scope, &ty, bound)?;
            }
        }
        Ok(scope.preds[from..].to_vec())
    }

    fn new_params(&self, generics: &Generics, scope: &Scope) -> Result<Vec<ParamDef>> {
        let mut out = Vec::new();
        for p in &generics.params {
            let mut def = self.param(p.name.clone());
            def.is_const = p.is_const;
            if let Some(default) = &p.default {
                def.default = Some(self.lower_ty(scope, default, &mut NoHoles)?);
            }
            out.push(def);
        }
        Ok(out)
    }

    /// Adds the predicates that `ty: bound` stands for to the scope.
    fn lower_bound(&self, scope: &mut Scope, ty: &Ty, bound: &Path) -> Result<()> {
        let mut out = Vec::new();
        self.bound_preds(scope, ty, bound, &mut NoHoles, &mut out)?;
        scope.preds.extend(out);
        Ok(())
    }

    pub fn bound_preds(
        &self,
        scope: &Scope,
        ty: &Ty,
        bound: &Path,
        holes: &mut dyn Holes,
        out: &mut Vec<Pred>,
    ) -> Result<()> {
        let last = &bound.segs[bound.segs.len() - 1];
        if let Some(sig) = &last.sig {
            let params = sig.0.iter().map(|t| self.lower_ty(scope, t, holes)).collect::<Result<Rc<[Ty]>>>()?;
            out.push(Pred::Fn(ty.clone(), params, self.lower_ty(scope, &sig.1, holes)?));
            return Ok(());
        }
        if matches!(&*last.name, "Send" | "Sync" | "Sized" | "Unpin") {
            return Ok(());
        }
        let tr = self.lower_trait(scope, ty, bound, holes)?;
        let at = out.len();
        out.push(Pred::Trait(ty.clone(), tr.clone()));
        for (name, is) in &last.assoc {
            let is = self.lower_ty(scope, is, holes)?;
            let Some(owner) = self.assoc_owner(ty, &tr, name) else {
                bail!(last.span, "the trait `{}` has no associated type `{name}`", self.traits[tr.id].name);
            };
            out.insert(at + 1, Pred::Proj(ty.clone(), owner, name.clone(), is));
        }
        Ok(())
    }

    /// Resolves a trait with its arguments. Missing ones take their default, which may be `Self`.
    pub fn lower_trait(&self, scope: &Scope, this: &Ty, path: &Path, holes: &mut dyn Holes) -> Result<TraitRef> {
        let names: Vec<Name> = path.segs.iter().map(|s| s.name.clone()).collect();
        let Some(Binding::Trait(id)) = self.lookup_names(scope.module, &names, false) else {
            let name = names.join("::");
            let mut diag = Diag::new(path.span, format!("can't find a trait named `{name}`"));
            if let Some(near) = self.similar(scope.module, &name, &[]) {
                diag = diag.help(format!("did you mean `{near}`?"));
            }
            return Err(diag);
        };
        let last = &path.segs[path.segs.len() - 1];
        let mut args = last.args.iter().map(|t| self.lower_ty(scope, t, holes)).collect::<Result<Vec<Ty>>>()?;
        let params = &self.traits[id].params;
        if args.len() + 1 > params.len() {
            bail!(last.span, "`{}` takes {} generic arguments", last.name, params.len() - 1);
        }
        for param in &params[args.len() + 1..] {
            match &param.default {
                Some(default) => args.push(Subst(vec![(params[0].id, this.clone())]).ty(default)),
                None if holes.fills() => args.push(holes.infer(last.span)?),
                None => bail!(last.span, "`{}` needs {} generic arguments", last.name, params.len() - 1),
            }
        }
        Ok(TraitRef { id, args: args.into() })
    }

    /// The trait among `tr` and its supertraits that declares an associated type.
    pub fn assoc_owner(&self, this: &Ty, tr: &TraitRef, name: &str) -> Option<TraitRef> {
        let def = &self.traits[tr.id];
        if def.assoc.iter().any(|(n, ..)| &**n == name) {
            return Some(tr.clone());
        }
        let subst = self.trait_subst(this, tr);
        def.supers.iter().find_map(|p| match p {
            Pred::Trait(_, up) => self.assoc_owner(this, &subst.trait_ref(up), name),
            _ => None,
        })
    }

    pub fn trait_subst(&self, this: &Ty, tr: &TraitRef) -> Subst {
        let args: Vec<Ty> = std::iter::once(this.clone()).chain(tr.args.iter().cloned()).collect();
        Subst::new(&self.traits[tr.id].params, &args)
    }

    /// The predicates with all that they imply: supertraits, and bounds on associated types.
    pub fn elaborate(&self, preds: &[Pred]) -> Vec<Pred> {
        let mut out: Vec<Pred> = Vec::new();
        let mut queue: Vec<(Pred, usize)> = preds.iter().rev().map(|p| (p.clone(), 0)).collect();
        while let Some((pred, depth)) = queue.pop() {
            if out.contains(&pred) {
                continue;
            }
            if let Pred::Trait(ty, tr) = &pred
                && depth < 4
            {
                let subst = self.trait_subst(ty, tr);
                let def = &self.traits[tr.id];
                let assoc = def.assoc.iter().flat_map(|(_, bounds, _)| bounds);
                for implied in def.supers.iter().chain(assoc) {
                    queue.push((subst.pred(implied), depth + 1));
                }
            }
            out.push(pred);
        }
        out
    }

    // Types

    pub fn lower_ty(&self, scope: &Scope, ast: &TyAst, holes: &mut dyn Holes) -> Result<Ty> {
        Ok(match &ast.kind {
            TyKind::Never => Ty::Never,
            TyKind::Infer => holes.infer(ast.span)?,
            TyKind::Tuple(all) => Ty::Tuple(all.iter().map(|t| self.lower_ty(scope, t, holes)).collect::<Result<_>>()?),
            TyKind::Ref(m, to) => Ty::reference(*m, self.lower_ty(scope, to, holes)?),
            TyKind::Slice(of) => Ty::Slice(Rc::new(self.lower_ty(scope, of, holes)?)),
            TyKind::Array(of, n) => {
                let of = self.lower_ty(scope, of, holes)?;
                Ty::Array(Rc::new(of), Rc::new(self.lower_const(scope, n)?))
            }
            TyKind::Const(e) => self.lower_const(scope, e)?,
            TyKind::Fn(params, ret) => {
                let params = params.iter().map(|t| self.lower_ty(scope, t, holes)).collect::<Result<_>>()?;
                Ty::Fn(params, Rc::new(self.lower_ty(scope, ret, holes)?))
            }
            TyKind::Impl(bounds) => holes.impl_trait(self, scope, bounds, ast.span)?,
            TyKind::Dyn(bounds) => self.lower_dyn(scope, bounds, ast.span, holes)?,
            TyKind::Path(path) => self.lower_path(scope, path, holes)?,
        })
    }

    fn lower_dyn(&self, scope: &Scope, bounds: &[Path], span: Span, holes: &mut dyn Holes) -> Result<Ty> {
        let this = Ty::Param(0, "dyn".into());
        let mut preds = Vec::new();
        for bound in bounds {
            self.bound_preds(scope, &this, bound, holes, &mut preds)?;
        }
        let mut of = None;
        let mut assoc = Vec::new();
        for pred in preds {
            match pred {
                Pred::Fn(_, params, ret) => return Ok(Ty::Fn(params, Rc::new(ret))),
                Pred::Proj(_, _, name, is) => assoc.push((name, is)),
                Pred::Trait(_, tr) if of.is_none() => of = Some(tr),
                Pred::Trait(..) => bail!(span, "a `dyn` type can only have one trait"),
            }
        }
        match of {
            Some(tr) => Ok(Ty::Dyn(tr, assoc.into())),
            None => Err(Diag::new(span, "expected a trait after `dyn`")),
        }
    }

    fn lower_const(&self, scope: &Scope, e: &Expr) -> Result<Ty> {
        if let ExprKind::Path(p) = &*e.kind
            && let [seg] = &p.segs[..]
            && let Some((_, ty)) = scope.params.iter().find(|(n, _)| *n == seg.name)
        {
            return Ok(ty.clone());
        }
        match u64::try_from(self.eval_const(scope.module, e, 0)?) {
            Ok(n) => Ok(Ty::Const(n)),
            Err(_) => Err(Diag::new(e.span, "a length can't be negative")),
        }
    }

    /// Computes an integer constant, for a length or a discriminant.
    pub fn eval_const(&self, module: usize, e: &Expr, depth: u32) -> Result<i128> {
        let unsupported = || {
            Diag::new(e.span, "RattleLuau can't compute this constant here")
                .help("use a number, a constant, or arithmetic on those")
        };
        if depth > 32 {
            return Err(unsupported());
        }
        let value = match &*e.kind {
            ExprKind::Lit(Lit::Int(n, _)) => i128::try_from(*n).ok(),
            ExprKind::Block(b, None) if b.stmts.is_empty() => {
                return self.eval_const(module, b.tail.as_ref().ok_or_else(unsupported)?, depth + 1);
            }
            ExprKind::Cast(of, _) => return self.eval_const(module, of, depth + 1),
            ExprKind::Unary(UnOp::Neg, of) => self.eval_const(module, of, depth + 1)?.checked_neg(),
            ExprKind::Path(p) if p.qself.is_none() => {
                let names: Vec<Name> = p.segs.iter().map(|s| s.name.clone()).collect();
                let Some(Binding::Const(id)) = self.lookup_names(module, &names, true) else {
                    return Err(unsupported());
                };
                let def = &self.consts[id];
                return self.eval_const(def.module, def.value.as_ref().ok_or_else(unsupported)?, depth + 1);
            }
            ExprKind::Binary(op, a, b) => {
                let (a, b) = (self.eval_const(module, a, depth + 1)?, self.eval_const(module, b, depth + 1)?);
                match op {
                    BinOp::Add => a.checked_add(b),
                    BinOp::Sub => a.checked_sub(b),
                    BinOp::Mul => a.checked_mul(b),
                    BinOp::Div => a.checked_div(b),
                    BinOp::Rem => a.checked_rem(b),
                    BinOp::Shl => u32::try_from(b).ok().and_then(|b| a.checked_shl(b)),
                    BinOp::Shr => u32::try_from(b).ok().and_then(|b| a.checked_shr(b)),
                    _ => None,
                }
            }
            _ => None,
        };
        value.ok_or_else(unsupported)
    }

    pub fn primitive(name: &str) -> Option<Ty> {
        Some(match name {
            "f32" => Ty::F32,
            "f64" => Ty::F64,
            "bool" => Ty::Bool,
            "char" => Ty::Char,
            "str" => Ty::Str,
            _ => Ty::Int(IntTy::ALL.into_iter().find(|t| t.name() == name)?),
        })
    }

    fn lower_path(&self, scope: &Scope, path: &Path, holes: &mut dyn Holes) -> Result<Ty> {
        if let Some(qself) = &path.qself {
            let this = self.lower_ty(scope, &qself.0, holes)?;
            let seg = &path.segs[0];
            let tr = match &qself.1 {
                Some(tr) => self.lower_trait(scope, &this, tr, holes)?,
                None => return self.assoc_ty(scope, &this, seg),
            };
            let Some(owner) = self.assoc_owner(&this, &tr, &seg.name) else {
                bail!(seg.span, "the trait `{}` has no associated type `{}`", self.traits[tr.id].name, seg.name);
            };
            return Ok(Ty::Proj(Rc::new(this), owner, seg.name.clone()));
        }
        let first = &path.segs[0];
        let base = if &*first.name == "Self" {
            scope.self_ty.clone()
        } else {
            scope.params.iter().rev().find(|(n, _)| *n == first.name).map(|(_, t)| t.clone())
        };
        if let Some(base) = base {
            return match &path.segs[1..] {
                [] => Ok(base),
                [seg] => self.assoc_ty(scope, &base, seg),
                [_, seg, ..] => Err(Diag::new(seg.span, "this path is too long").help("use `<T as Trait>::Name`")),
            };
        }
        let names: Vec<Name> = path.segs.iter().map(|s| s.name.clone()).collect();
        let last = &path.segs[path.segs.len() - 1];
        match self.lookup_names(scope.module, &names, false) {
            Some(Binding::Adt(id)) => {
                let args = self.lower_args(scope, &self.adts[id].params, last, holes)?;
                Ok(Ty::Adt(id, args.into()))
            }
            Some(Binding::Alias(id)) => {
                let alias = &self.aliases[id];
                let inner = Scope { module: alias.module, ..Scope::default() };
                let params = self.new_params(&alias.generics, &inner)?;
                let args = self.lower_args(scope, &params, last, holes)?;
                let params = params.iter().zip(args).map(|(p, t)| (p.name.clone(), t)).collect();
                self.lower_ty(&Scope { params, ..inner }, &alias.ty, &mut NoHoles)
            }
            Some(Binding::Trait(_)) => Err(Diag::new(path.span, format!("`{}` is a trait, not a type", last.name))
                .help(format!("write `dyn {0}` or `impl {0}`", last.name))),
            Some(_) => Err(Diag::new(path.span, format!("`{}` isn't a type", names.join("::")))),
            None => {
                if let ([name], Some(prim)) = (&names[..], Self::primitive(&names[0])) {
                    let _ = name;
                    return Ok(prim);
                }
                let name = names.join("::");
                let diag = Diag::new(path.span, format!("can't find a type named `{name}`"));
                Err(match (&*name, self.similar(scope.module, &name, &[])) {
                    (path, _) if ["std::", "core::", "alloc::"].iter().any(|p| path.starts_with(p)) => {
                        diag.help(Self::instead_of(path))
                    }
                    ("i128" | "u128", _) => diag.help("Luau numbers can't hold 128 bits; use a smaller type"),
                    (_, Some(near)) => diag.help(format!("did you mean `{near}`?")),
                    ("HashMap" | "HashSet" | "BTreeMap" | "BTreeSet" | "VecDeque", _) => {
                        diag.help(format!("add `use std::collections::{name};`"))
                    }
                    ("Rc", _) => diag.help("add `use std::rc::Rc;`"),
                    ("RefCell" | "Cell", _) => diag.help(format!("add `use std::cell::{name};`")),
                    _ => diag,
                })
            }
        }
    }

    pub fn lower_args(&self, scope: &Scope, params: &[ParamDef], seg: &Seg, holes: &mut dyn Holes) -> Result<Vec<Ty>> {
        let mut args = Vec::new();
        for (i, arg) in seg.args.iter().enumerate() {
            // `Grid<N>` parses `N` as a type.
            let named = match &arg.kind {
                TyKind::Path(p) if params.get(i).is_some_and(|p| p.is_const) => Some(p.clone()),
                _ => None,
            };
            args.push(match named {
                Some(p) => self.lower_const(scope, &Expr { span: p.span, kind: Box::new(ExprKind::Path(p)) })?,
                None => self.lower_ty(scope, arg, holes)?,
            });
        }
        let needed = params.iter().filter(|p| p.default.is_none()).count();
        if args.len() > params.len() || (args.len() < needed && !(holes.fills() && args.is_empty())) {
            let s = if params.len() == 1 { "" } else { "s" };
            bail!(seg.span, "`{}` takes {} generic argument{s}, but has {}", seg.name, params.len(), args.len());
        }
        for param in &params[args.len()..] {
            let ty = match &param.default {
                Some(default) if !holes.fills() || needed > 0 => Subst::new(params, &args).ty(default),
                _ => holes.infer(seg.span)?,
            };
            args.push(ty);
        }
        Ok(args)
    }

    /// `T::Name`, for the type `T`.
    fn assoc_ty(&self, scope: &Scope, base: &Ty, seg: &Seg) -> Result<Ty> {
        // In `impl<I: Iterator> IntoIterator for I`, `I::Item` is the bound's.
        if let Ty::Param(..) = base {
            for pred in &scope.preds {
                if let Pred::Trait(ty, tr) = pred
                    && ty == base
                    && let Some(owner) = self.assoc_owner(base, tr, &seg.name)
                {
                    return Ok(Ty::Proj(Rc::new(base.clone()), owner, seg.name.clone()));
                }
            }
        }
        let of_self = scope.self_ty.as_ref() == Some(base);
        if of_self && let Some((_, ty)) = scope.assoc.iter().find(|(n, _)| *n == seg.name) {
            return Ok(ty.clone());
        }
        let own = scope.self_trait.iter().filter(|_| of_self);
        let bounds = scope.preds.iter().filter_map(|p| match p {
            Pred::Trait(ty, tr) if ty == base => Some(tr),
            _ => None,
        });
        for tr in own.chain(bounds) {
            if let Some(owner) = self.assoc_owner(base, tr, &seg.name) {
                return Ok(Ty::Proj(Rc::new(base.clone()), owner, seg.name.clone()));
            }
        }
        // A bound on an associated type, as in `I::Item::Name`.
        for pred in self.elaborate(&scope.preds) {
            if let Pred::Trait(ty, tr) = &pred
                && ty == base
                && let Some(owner) = self.assoc_owner(base, tr, &seg.name)
            {
                return Ok(Ty::Proj(Rc::new(base.clone()), owner, seg.name.clone()));
            }
        }
        Err(Diag::new(seg.span, format!("can't tell which `{}` this is", seg.name))
            .help(format!("write `<T as Trait>::{}`", seg.name)))
    }

    // Definitions

    fn define_adt(&mut self, id: usize, item: &Item) -> Result<()> {
        let module = self.adts[id].module;
        let mut scope = Scope { module, ..Scope::default() };
        let none = Generics::default();
        let generics = match &item.kind {
            ItemKind::Struct(g, _) | ItemKind::Enum(g, _) => g,
            _ => &none,
        };
        let params = self.adts[id].params.clone();
        scope.self_ty = Some(Ty::Adt(id, params.iter().map(ParamDef::ty).collect()));
        let preds = self.lower_generics(&mut scope, generics, &params)?;
        let decls = match &item.kind {
            ItemKind::Struct(_, fields) => vec![(item.name.clone(), fields, None)],
            ItemKind::Enum(_, all) => all.iter().map(|v| (v.name.clone(), &v.fields, v.discriminant.clone())).collect(),
            ItemKind::Class(Some(parent)) => {
                let names: Vec<Name> = parent.segs.iter().map(|s| s.name.clone()).collect();
                let Some(Binding::Adt(up)) = self.lookup_names(module, &names, false) else {
                    bail!(parent.span, "can't find this class");
                };
                self.adts[id].kind = AdtKind::Class(Some(up));
                Vec::new()
            }
            _ => Vec::new(),
        };
        // Known before any field is lowered, since a constant may name them.
        let mut variants = Vec::new();
        let mut next = 0;
        for (name, _, discriminant) in &decls {
            if let Some(e) = discriminant {
                next = i64::try_from(self.eval_const(module, e, 0)?)
                    .map_err(|_| Diag::new(e.span, "this discriminant is too large"))?;
            }
            variants.push(Variant::unit(name, next));
            next += 1;
        }
        for (variant, (_, fields, _)) in variants.iter_mut().zip(&decls) {
            let (ctor, all): (Ctor, Vec<(Name, &TyAst)>) = match fields {
                Fields::Unit => (Ctor::Unit, Vec::new()),
                Fields::Tuple(all) => {
                    (Ctor::Tuple, all.iter().enumerate().map(|(i, t)| (i.to_string().into(), t)).collect())
                }
                Fields::Named(all) => (Ctor::Named, all.iter().map(|(n, t)| (n.clone(), t)).collect()),
            };
            variant.ctor = ctor;
            for (name, ty) in all {
                variant.fields.push((name, self.lower_ty(&scope, ty, &mut NoHoles)?));
            }
        }
        self.adts[id].preds = preds;
        self.adts[id].variants = variants;
        Ok(())
    }

    fn define_trait(&mut self, id: usize, decl: &TraitDecl, module: usize) -> Result<()> {
        let params = self.traits[id].params.clone();
        let this = params[0].ty();
        let own = TraitRef { id, args: params[1..].iter().map(ParamDef::ty).collect() };
        let mut scope =
            Scope { module, self_ty: Some(this.clone()), self_trait: Some(own.clone()), ..Scope::default() };
        for (i, p) in decl.generics.params.iter().enumerate() {
            if let Some(default) = &p.default {
                self.traits[id].params[i + 1].default = Some(self.lower_ty(&scope, default, &mut NoHoles)?);
            }
        }
        self.lower_generics(&mut scope, &decl.generics, &params[1..])?;
        for bound in &decl.supers {
            self.lower_bound(&mut scope, &this, bound)?;
        }
        self.traits[id].supers = scope.preds.clone();
        for item in &decl.items {
            match item {
                AssocItem::Type(name, bounds, default, _) => {
                    let proj = Ty::Proj(Rc::new(this.clone()), own.clone(), name.clone());
                    let mut preds = Vec::new();
                    for bound in bounds {
                        self.bound_preds(&scope, &proj, bound, &mut NoHoles, &mut preds)?;
                    }
                    let default = default.as_ref().map(|t| self.lower_ty(&scope, t, &mut NoHoles)).transpose()?;
                    let Some(slot) = self.traits[id].assoc.iter_mut().find(|(n, ..)| n == name) else { continue };
                    slot.1 = preds;
                    slot.2 = default;
                }
                AssocItem::Fn(f) => {
                    let fid = self.add_fn(f.clone(), module, Parent::Trait(id), true);
                    self.traits[id].fns.push((f.name.clone(), fid));
                    self.traits_with.entry(f.name.clone()).or_default().push(id);
                }
                AssocItem::Const(name, ty, value, span) => {
                    let cid = self.add_const(name, module, Parent::Trait(id), ty.clone(), value.clone(), *span);
                    self.traits[id].consts.push((name.clone(), cid));
                }
            }
        }
        Ok(())
    }

    fn define_impl(&mut self, module: usize, decl: ImplDecl, span: Span) -> Result<()> {
        let id = self.impls.len();
        let mut scope = Scope { module, ..Scope::default() };
        let params = self.new_params(&decl.generics, &scope)?;
        scope.params.extend(params.iter().map(|p| (p.name.clone(), p.ty())));
        let self_ty = self.lower_ty(&scope, &decl.ty, &mut NoHoles)?;
        scope.self_ty = Some(self_ty.clone());
        scope.params.clear();
        let preds = self.lower_generics(&mut scope, &decl.generics, &params)?;
        let of = match &decl.of {
            Some(path) => {
                let last = &*path.segs[path.segs.len() - 1].name;
                let library = self.mods[module].root == self.crates["std"];
                if last == "Drop" && !library {
                    return Err(Diag::new(path.span, "RattleLuau doesn't support `impl Drop`")
                        .help("Luau can't run code when a value goes away; write a method such as `destroy(self)`"));
                }
                Some(self.lower_trait(&scope, &self_ty, path, &mut NoHoles)?)
            }
            None => None,
        };
        if let Some(tr) = &of {
            scope.self_trait = Some(tr.clone());
        }
        let mut def = ImplDef {
            module,
            span,
            params,
            preds,
            of: of.clone(),
            self_ty,
            assoc: Vec::new(),
            fns: Vec::new(),
            consts: Vec::new(),
        };
        for item in &decl.items {
            if let AssocItem::Type(name, _, Some(ty), at) = item {
                let ty = self.lower_ty(&scope, ty, &mut NoHoles)?;
                if let Some(tr) = &of
                    && !self.traits[tr.id].assoc.iter().any(|(n, ..)| n == name)
                {
                    bail!(*at, "the trait `{}` has no associated type `{name}`", self.traits[tr.id].name);
                }
                def.assoc.push((name.clone(), ty.clone()));
                scope.assoc.push((name.clone(), ty));
            }
        }
        for item in &decl.items {
            match item {
                AssocItem::Fn(f) => {
                    let fid = self.add_fn(f.clone(), module, Parent::Impl(id), true);
                    if let Some(tr) = &of {
                        let tr = &self.traits[tr.id];
                        if !tr.fns.iter().any(|(n, _)| *n == f.name) {
                            let diag =
                                Diag::new(f.span, format!("the trait `{}` has no function `{}`", tr.name, f.name));
                            return Err(match &*tr.name {
                                "Hash" => diag.help("RattleLuau can only derive `Hash`: use `#[derive(Hash)]`"),
                                _ => diag.help("it may exist in Rust, but RattleLuau's library doesn't have it (yet)"),
                            });
                        }
                    } else {
                        self.inherent.entry(f.name.clone()).or_default().push((id, fid));
                    }
                    def.fns.push((f.name.clone(), fid));
                }
                AssocItem::Const(name, ty, value, at) => {
                    let cid = self.add_const(name, module, Parent::Impl(id), ty.clone(), value.clone(), *at);
                    if of.is_none() {
                        self.inherent_consts.entry(name.clone()).or_default().push((id, cid));
                    }
                    def.consts.push((name.clone(), cid));
                }
                AssocItem::Type(..) => {}
            }
        }
        if let Some(tr) = &of {
            let tr_def = &self.traits[tr.id];
            for (name, fid) in &tr_def.fns {
                if self.fns[*fid].decl.body.is_none() && !def.fns.iter().any(|(n, _)| n == name) {
                    return Err(Diag::new(span, format!("this impl of `{}` lacks `{name}`", tr_def.name))
                        .help(format!("add `fn {name}`")));
                }
            }
            for (name, _, default) in &tr_def.assoc {
                if default.is_none() && !def.assoc.iter().any(|(n, _)| n == name) {
                    return Err(Diag::new(span, format!("this impl of `{}` lacks `type {name}`", tr_def.name)));
                }
            }
            for (name, cid) in &tr_def.consts {
                if self.consts[*cid].value.is_none() && !def.consts.iter().any(|(n, _)| n == name) {
                    return Err(Diag::new(span, format!("this impl of `{}` lacks `const {name}`", tr_def.name)));
                }
            }
            self.impls_of.entry(tr.id).or_default().push(id);
        }
        self.impls.push(def);
        Ok(())
    }

    /// What names mean inside a function's or a constant's parent.
    pub fn parent_scope(&self, module: usize, parent: Parent) -> (Scope, Vec<ParamDef>) {
        let mut scope = Scope { module, ..Scope::default() };
        let params = match parent {
            Parent::None => Vec::new(),
            Parent::Impl(id) => {
                let def = &self.impls[id];
                scope.self_ty = Some(def.self_ty.clone());
                scope.self_trait = def.of.clone();
                scope.assoc = def.assoc.clone();
                scope.preds = def.preds.clone();
                def.params.clone()
            }
            Parent::Trait(id) => {
                let def = &self.traits[id];
                let this = def.params[0].ty();
                let tr = TraitRef { id, args: def.params[1..].iter().map(ParamDef::ty).collect() };
                scope.self_ty = Some(this.clone());
                scope.self_trait = Some(tr.clone());
                scope.preds = vec![Pred::Trait(this, tr)];
                def.params.clone()
            }
        };
        scope.params = params.iter().filter(|p| &*p.name != "Self").map(|p| (p.name.clone(), p.ty())).collect();
        (scope, params)
    }

    pub fn const_ty(&self, id: usize) -> Result<Ty> {
        let def = &self.consts[id];
        self.lower_ty(&self.parent_scope(def.module, def.parent).0, &def.ty, &mut NoHoles)
    }

    pub fn sig(&self, id: usize) -> Result<Rc<Sig>> {
        if let Some(sig) = self.fns[id].sig.get() {
            return Ok(sig.clone());
        }
        let sig = Rc::new(self.lower_sig(id)?);
        Ok(self.fns[id].sig.get_or_init(|| sig).clone())
    }

    fn lower_sig(&self, id: usize) -> Result<Sig> {
        let def = &self.fns[id];
        let (mut scope, mut params) = self.parent_scope(def.module, def.parent);
        let parent_count = params.len();
        let own = self.new_params(&def.decl.generics, &scope)?;
        self.lower_generics(&mut scope, &def.decl.generics, &own)?;
        params.extend(own);
        let mut holes = SigHoles { params: Vec::new(), preds: Vec::new() };
        let mut inputs = Vec::new();
        for (_, ty) in &def.decl.params {
            inputs.push(self.lower_ty(&scope, ty, &mut holes)?);
        }
        params.append(&mut holes.params);
        scope.preds.append(&mut holes.preds);
        let mut ret = RetHoles { owner: id, params: &params };
        let output = self.lower_ty(&scope, &def.decl.ret, &mut ret)?;
        Ok(Sig { params, parent_count, preds: scope.preds, inputs, output })
    }

    /// What names mean inside a function.
    pub fn fn_scope(&self, id: usize) -> Result<Scope> {
        let def = &self.fns[id];
        let sig = self.sig(id)?;
        let (mut scope, _) = self.parent_scope(def.module, def.parent);
        scope.params.extend(sig.params[sig.parent_count..].iter().map(|p| (p.name.clone(), p.ty())));
        scope.preds = sig.preds.clone();
        Ok(scope)
    }

    // Printing

    pub fn show(&self, ty: &Ty) -> String {
        let all = |tys: &[Ty]| tys.iter().map(|t| self.show(t)).collect::<Vec<_>>().join(", ");
        match ty {
            Ty::Int(t) => t.name().into(),
            Ty::F32 => "f32".into(),
            Ty::F64 => "f64".into(),
            Ty::Bool => "bool".into(),
            Ty::Char => "char".into(),
            Ty::Str => "str".into(),
            Ty::Never => "!".into(),
            Ty::Tuple(tys) if tys.len() == 1 => format!("({},)", self.show(&tys[0])),
            Ty::Tuple(tys) => format!("({})", all(tys)),
            Ty::Array(of, n) => format!("[{}; {}]", self.show(of), self.show(n)),
            Ty::Slice(of) => format!("[{}]", self.show(of)),
            Ty::Ref(m, to) => format!("&{}{}", if *m { "mut " } else { "" }, self.show(to)),
            Ty::Adt(id, args) if args.is_empty() => self.adts[*id].name.to_string(),
            Ty::Adt(id, args) => format!("{}<{}>", self.adts[*id].name, all(args)),
            Ty::Fn(params, ret) if ret.is_unit() => format!("fn({})", all(params)),
            Ty::Fn(params, ret) => format!("fn({}) -> {}", all(params), self.show(ret)),
            Ty::Dyn(tr, _) => format!("dyn {}", self.show_trait(tr)),
            Ty::Param(_, name) => name.to_string(),
            Ty::Proj(this, tr, name) => format!("<{} as {}>::{name}", self.show(this), self.show_trait(tr)),
            Ty::Opaque(id, _) => {
                let opaques = self.opaques.borrow();
                let names: Vec<String> = opaques[*id]
                    .bounds
                    .iter()
                    .filter_map(|p| match p {
                        Pred::Trait(_, tr) => Some(self.show_trait(tr)),
                        Pred::Fn(_, params, ret) => Some(format!("Fn({}) -> {}", all(params), self.show(ret))),
                        Pred::Proj(..) => None,
                    })
                    .collect();
                format!("impl {}", names.join(" + "))
            }
            Ty::Const(n) => n.to_string(),
            Ty::Infer(_) => "_".into(),
        }
    }

    pub fn show_trait(&self, tr: &TraitRef) -> String {
        let name = &self.traits[tr.id].name;
        if tr.args.is_empty() {
            return name.to_string();
        }
        format!("{name}<{}>", tr.args.iter().map(|t| self.show(t)).collect::<Vec<_>>().join(", "))
    }
}

/// `impl Trait` in a parameter is a generic parameter with no name.
struct SigHoles {
    params: Vec<ParamDef>,
    preds: Vec<Pred>,
}

impl Holes for SigHoles {
    fn impl_trait(&mut self, prog: &Program, scope: &Scope, bounds: &[Path], _: Span) -> Result<Ty> {
        let param = prog.param("impl".into());
        let ty = param.ty();
        self.params.push(param);
        for bound in bounds {
            let mut out = Vec::new();
            prog.bound_preds(scope, &ty, bound, self, &mut out)?;
            self.preds.extend(out);
        }
        Ok(ty)
    }
}

/// `impl Trait` in a result is a type that only the function's body knows.
struct RetHoles<'a> {
    owner: usize,
    params: &'a [ParamDef],
}

impl Holes for RetHoles<'_> {
    fn impl_trait(&mut self, prog: &Program, scope: &Scope, bounds: &[Path], _: Span) -> Result<Ty> {
        let this = prog.param("impl".into());
        let mut preds = Vec::new();
        for bound in bounds {
            prog.bound_preds(scope, &this.ty(), bound, self, &mut preds)?;
        }
        let mut opaques = prog.opaques.borrow_mut();
        opaques.push(OpaqueDef {
            owner: self.owner,
            params: self.params.to_vec(),
            this: this.id,
            bounds: preds,
            hidden: None,
        });
        Ok(Ty::Opaque(opaques.len() - 1, self.params.iter().map(ParamDef::ty).collect()))
    }
}

/// The name nearest to `name`, if any is near enough to be a typing mistake.
pub fn closest<'a>(name: &str, names: impl Iterator<Item = &'a str>) -> Option<String> {
    let limit = (name.chars().count() / 3).max(1);
    let mut all: Vec<(usize, &str)> = names.filter(|n| *n != name).map(|n| (distance(name, n), n)).collect();
    all.sort();
    all.first().filter(|(d, _)| *d <= limit).map(|(_, n)| n.to_string())
}

fn distance(a: &str, b: &str) -> usize {
    // `FindFirstChild` is close to `find_first_child`.
    let letters = |s: &str| s.to_lowercase().chars().filter(|c| *c != '_').collect::<Vec<char>>();
    let (a, b) = (letters(a), letters(b));
    let mut rows: Vec<Vec<usize>> = vec![(0..=b.len()).collect()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let mut best =
                (rows[i - 1][j - 1] + (a[i - 1] != b[j - 1]) as usize).min(rows[i - 1][j] + 1).min(row[j - 1] + 1);
            // Two letters that changed places.
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[i - 2][j - 2] + 1);
            }
            row.push(best);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}
