//! Types, as the checker sees them.

use crate::ast::Name;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntTy {
    I8,
    I16,
    I32,
    I64,
    Isize,
    U8,
    U16,
    U32,
    U64,
    Usize,
}

impl IntTy {
    pub const ALL: [IntTy; 10] = [
        IntTy::I8,
        IntTy::I16,
        IntTy::I32,
        IntTy::I64,
        IntTy::Isize,
        IntTy::U8,
        IntTy::U16,
        IntTy::U32,
        IntTy::U64,
        IntTy::Usize,
    ];

    pub fn name(self) -> &'static str {
        match self {
            IntTy::I8 => "i8",
            IntTy::I16 => "i16",
            IntTy::I32 => "i32",
            IntTy::I64 => "i64",
            IntTy::Isize => "isize",
            IntTy::U8 => "u8",
            IntTy::U16 => "u16",
            IntTy::U32 => "u32",
            IntTy::U64 => "u64",
            IntTy::Usize => "usize",
        }
    }

    /// The bits, or `None` for the types that a Luau number can't hold whole.
    pub fn small_bits(self) -> Option<u32> {
        match self {
            IntTy::I8 | IntTy::U8 => Some(8),
            IntTy::I16 | IntTy::U16 => Some(16),
            IntTy::I32 | IntTy::U32 => Some(32),
            _ => None,
        }
    }

    pub fn signed(self) -> bool {
        matches!(self, IntTy::I8 | IntTy::I16 | IntTy::I32 | IntTy::I64 | IntTy::Isize)
    }

    pub fn bits(self) -> u32 {
        self.small_bits().unwrap_or(64)
    }

    /// The least and the greatest value that a Luau number holds exactly.
    pub fn exact_range(self) -> (i128, i128) {
        let (lo, hi) = self.range();
        (lo.max(-(1 << 53)), hi.min(1 << 53))
    }

    /// The least and the greatest value of the Rust type.
    pub fn range(self) -> (i128, i128) {
        let bits = self.small_bits().unwrap_or(64);
        if self.signed() { (-(1 << (bits - 1)), (1 << (bits - 1)) - 1) } else { (0, (1 << bits) - 1) }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TraitRef {
    pub id: usize,
    /// Without `Self`.
    pub args: Rc<[Ty]>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ty {
    Int(IntTy),
    F32,
    F64,
    Bool,
    Char,
    Str,
    Never,
    Tuple(Rc<[Ty]>),
    /// The element and the length, which is a `Const`, a `Param` or an `Infer`.
    Array(Rc<Ty>, Rc<Ty>),
    Slice(Rc<Ty>),
    Ref(bool, Rc<Ty>),
    Adt(usize, Rc<[Ty]>),
    /// Any function: a closure, an `fn` pointer or a `dyn Fn`.
    Fn(Rc<[Ty]>, Rc<Ty>),
    Dyn(TraitRef, Rc<[(Name, Ty)]>),
    Param(u32, Name),
    Proj(Rc<Ty>, TraitRef, Name),
    /// A function's `impl Trait` result, with the function's arguments.
    Opaque(usize, Rc<[Ty]>),
    Const(u64),
    Infer(u32),
}

impl Ty {
    pub fn unit() -> Ty {
        Ty::Tuple(Rc::from([]))
    }

    pub fn is_unit(&self) -> bool {
        matches!(self, Ty::Tuple(all) if all.is_empty())
    }

    pub fn reference(mutable: bool, to: Ty) -> Ty {
        Ty::Ref(mutable, Rc::new(to))
    }

    pub fn strip_refs(&self) -> &Ty {
        let mut ty = self;
        while let Ty::Ref(_, to) = ty {
            ty = to;
        }
        ty
    }

    /// Rebuilds the type from its parts, which `f` maps. `f` isn't called on `self`.
    pub fn map(&self, f: &mut dyn FnMut(&Ty) -> Ty) -> Ty {
        let mut all = |tys: &Rc<[Ty]>| -> Rc<[Ty]> { tys.iter().map(&mut *f).collect() };
        match self {
            Ty::Tuple(tys) => Ty::Tuple(all(tys)),
            Ty::Adt(id, tys) if !tys.is_empty() => Ty::Adt(*id, all(tys)),
            Ty::Opaque(id, tys) => Ty::Opaque(*id, all(tys)),
            Ty::Array(of, n) => Ty::Array(Rc::new(f(of)), Rc::new(f(n))),
            Ty::Slice(of) => Ty::Slice(Rc::new(f(of))),
            Ty::Ref(m, of) => Ty::Ref(*m, Rc::new(f(of))),
            Ty::Fn(params, ret) => {
                let params = all(params);
                Ty::Fn(params, Rc::new(f(ret)))
            }
            Ty::Dyn(tr, assoc) => {
                let args = all(&tr.args);
                Ty::Dyn(TraitRef { id: tr.id, args }, assoc.iter().map(|(n, t)| (n.clone(), f(t))).collect())
            }
            Ty::Proj(this, tr, name) => {
                let args = all(&tr.args);
                Ty::Proj(Rc::new(f(this)), TraitRef { id: tr.id, args }, name.clone())
            }
            _ => self.clone(),
        }
    }

    pub fn any(&self, test: &mut dyn FnMut(&Ty) -> bool) -> bool {
        if test(self) {
            return true;
        }
        let mut found = false;
        self.map(&mut |t| {
            found = found || t.any(test);
            t.clone()
        });
        found
    }
}

/// What a generic parameter stands for.
#[derive(Clone, Debug, Default)]
pub struct Subst(pub Vec<(u32, Ty)>);

impl Subst {
    pub fn new(params: &[ParamDef], args: &[Ty]) -> Subst {
        Subst(params.iter().map(|p| p.id).zip(args.iter().cloned()).collect())
    }

    pub fn ty(&self, ty: &Ty) -> Ty {
        if let Ty::Param(id, _) = ty {
            return self.0.iter().find(|(p, _)| p == id).map_or_else(|| ty.clone(), |(_, t)| t.clone());
        }
        ty.map(&mut |t| self.ty(t))
    }

    pub fn trait_ref(&self, tr: &TraitRef) -> TraitRef {
        TraitRef { id: tr.id, args: tr.args.iter().map(|t| self.ty(t)).collect() }
    }

    pub fn pred(&self, pred: &Pred) -> Pred {
        match pred {
            Pred::Trait(ty, tr) => Pred::Trait(self.ty(ty), self.trait_ref(tr)),
            Pred::Proj(ty, tr, name, is) => Pred::Proj(self.ty(ty), self.trait_ref(tr), name.clone(), self.ty(is)),
            Pred::Fn(ty, params, ret) => {
                Pred::Fn(self.ty(ty), params.iter().map(|t| self.ty(t)).collect(), self.ty(ret))
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct ParamDef {
    pub id: u32,
    pub name: Name,
    pub is_const: bool,
    pub default: Option<Ty>,
}

impl ParamDef {
    pub fn ty(&self) -> Ty {
        Ty::Param(self.id, self.name.clone())
    }
}

/// Something that a generic item asks of its parameters.
#[derive(Clone, Debug, PartialEq)]
pub enum Pred {
    Trait(Ty, TraitRef),
    /// `<ty as Trait>::Name == is`
    Proj(Ty, TraitRef, Name, Ty),
    Fn(Ty, Rc<[Ty]>, Ty),
}
