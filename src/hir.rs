//! Function bodies after checking: every type known, every coercion written out.

use crate::ast::{BinOp, Name};
use crate::span::Span;
use crate::types::Ty;

pub type LocalId = usize;

#[derive(Clone, Debug)]
pub struct Local {
    pub name: Name,
    pub ty: Ty,
    pub mutable: bool,
    /// Declared with no value, so one assignment is allowed.
    pub late: bool,
}

#[derive(Clone, Debug)]
pub struct Body {
    pub locals: Vec<Local>,
    pub params: Vec<Pat>,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub ty: Ty,
    pub span: Span,
    pub kind: Box<Kind>,
}

#[derive(Clone, Debug)]
pub enum Lit {
    Int(i128),
    Float(f64),
    Bool(bool),
    Str(Name),
}

/// A function with its generic arguments. A trait's function starts with `Self`,
/// and its impl is found once that is known.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FnRef {
    pub id: usize,
    pub args: Vec<Ty>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Un {
    Neg,
    Not,
}

#[derive(Clone, Debug)]
pub enum Kind {
    Lit(Lit),
    Local(LocalId),
    Const(FnRef),
    /// The value of a constant parameter.
    ConstParam(Ty),
    Fn(FnRef),
    /// A tuple struct's or variant's name, as a function.
    Ctor(usize, usize),
    Unary(Un, Expr),
    /// On numbers, text, characters and `bool`s only.
    Binary(BinOp, Expr, Expr),
    Assign(Expr, Expr),
    AssignOp(BinOp, Expr, Expr),
    Call(FnRef, Vec<Expr>),
    CallValue(Expr, Vec<Expr>),
    Adt {
        adt: usize,
        variant: usize,
        fields: Vec<(usize, Expr)>,
        base: Option<Expr>,
    },
    Tuple(Vec<Expr>),
    Array(Vec<Expr>),
    Repeat(Expr, Ty),
    Field(Expr, usize),
    Index(Expr, Expr),
    /// `index`, or `index_mut` where the place is changed.
    IndexCall {
        base: Expr,
        index: Expr,
        of: FnRef,
    },
    Deref(Expr),
    Borrow(bool, Expr),
    /// The same value under another type, as a `Box<T>` as its `T`.
    Retype(Expr),
    /// A value as a `dyn Trait`.
    Unsize(Expr, Ty),
    Block(Vec<Stmt>, Option<Expr>, Option<usize>),
    If(Expr, Expr, Option<Expr>),
    Let(Pat, Expr),
    Match(Expr, Vec<Arm>),
    Loop(Expr, usize),
    While(Expr, Expr, usize),
    For {
        pat: Pat,
        over: Expr,
        item: Ty,
        into: FnRef,
        next: FnRef,
        body: Expr,
        label: usize,
    },
    Break(usize, Option<Expr>),
    Continue(usize),
    Return(Option<Expr>),
    Closure {
        params: Vec<Pat>,
        body: Expr,
        is_move: bool,
    },
    Cast(Expr),
    Try {
        of: Expr,
        from: Option<FnRef>,
    },
    Format(Vec<Expr>, Vec<Piece>),
}

#[derive(Clone, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum Stmt {
    Let(Pat, Option<Expr>, Option<Expr>),
    Expr(Expr),
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub pat: Pat,
    pub guard: Option<Expr>,
    pub body: Expr,
}

#[derive(Clone, Debug)]
pub enum Piece {
    Text(String),
    Arg { index: usize, spec: Spec, show: FnRef },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Count {
    Is(usize),
    Arg(usize),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spec {
    pub fill: Option<char>,
    pub align: Option<char>,
    pub plus: bool,
    pub alt: bool,
    pub zero: bool,
    pub width: Option<Count>,
    pub precision: Option<Count>,
}

#[derive(Clone, Debug)]
pub struct Pat {
    pub ty: Ty,
    pub span: Span,
    pub kind: PatKind,
}

#[derive(Clone, Debug)]
pub enum PatKind {
    Wild,
    /// `by_ref` borrows the place in place of taking its value.
    Bind {
        local: LocalId,
        by_ref: Option<bool>,
        sub: Option<Box<Pat>>,
    },
    Lit(Lit),
    Const(Expr),
    Range(Option<Lit>, Option<Lit>, bool),
    Tuple(Vec<Pat>),
    Variant {
        adt: usize,
        variant: usize,
        fields: Vec<(usize, Pat)>,
    },
    Deref(Box<Pat>),
    Or(Vec<Pat>),
    /// `rest` is `None` for a fixed length, and its pattern may be absent.
    Slice {
        before: Vec<Pat>,
        rest: Option<Option<Box<Pat>>>,
        after: Vec<Pat>,
    },
}

impl Expr {
    /// Calls `f` on every type in the tree, to replace it.
    pub fn each_ty(&mut self, f: &mut dyn FnMut(&mut Ty)) {
        f(&mut self.ty);
        let refs = |r: &mut FnRef, f: &mut dyn FnMut(&mut Ty)| r.args.iter_mut().for_each(f);
        match &mut *self.kind {
            Kind::Const(r) | Kind::Fn(r) => refs(r, f),
            Kind::ConstParam(t) | Kind::Unsize(_, t) | Kind::Repeat(_, t) => f(t),
            Kind::Call(r, _) => refs(r, f),
            Kind::IndexCall { of, .. } => refs(of, f),
            Kind::For { pat, item, into, next, .. } => {
                pat.each_ty(f);
                f(item);
                refs(into, f);
                refs(next, f);
            }
            Kind::Try { from: Some(from), .. } => refs(from, f),
            Kind::Format(_, pieces) => {
                for piece in pieces {
                    if let Piece::Arg { show, .. } = piece {
                        refs(show, f);
                    }
                }
            }
            Kind::Let(pat, _) => pat.each_ty(f),
            Kind::Match(_, arms) => arms.iter_mut().for_each(|a| a.pat.each_ty(f)),
            Kind::Closure { params, .. } => params.iter_mut().for_each(|p| p.each_ty(f)),
            Kind::Block(stmts, ..) => {
                for stmt in stmts {
                    if let Stmt::Let(pat, ..) = stmt {
                        pat.each_ty(f);
                    }
                }
            }
            _ => {}
        }
        self.children_mut(&mut |e| e.each_ty(f));
    }

    pub fn children_mut(&mut self, f: &mut dyn FnMut(&mut Expr)) {
        match &mut *self.kind {
            Kind::Lit(_)
            | Kind::Local(_)
            | Kind::Const(_)
            | Kind::ConstParam(_)
            | Kind::Fn(_)
            | Kind::Ctor(..)
            | Kind::Continue(_) => {}
            Kind::Unary(_, a)
            | Kind::Repeat(a, _)
            | Kind::Field(a, _)
            | Kind::Deref(a)
            | Kind::Borrow(_, a)
            | Kind::Retype(a)
            | Kind::Unsize(a, _)
            | Kind::Let(_, a)
            | Kind::Loop(a, _)
            | Kind::Cast(a)
            | Kind::Closure { body: a, .. }
            | Kind::Try { of: a, .. } => f(a),
            Kind::Binary(_, a, b)
            | Kind::Assign(a, b)
            | Kind::AssignOp(_, a, b)
            | Kind::Index(a, b)
            | Kind::IndexCall { base: a, index: b, .. }
            | Kind::While(a, b, _)
            | Kind::For { over: a, body: b, .. } => {
                f(a);
                f(b);
            }
            Kind::Call(_, all) | Kind::Tuple(all) | Kind::Array(all) | Kind::Format(all, _) => {
                all.iter_mut().for_each(f)
            }
            Kind::CallValue(a, all) => {
                f(a);
                all.iter_mut().for_each(f);
            }
            Kind::Adt { fields, base, .. } => {
                fields.iter_mut().for_each(|(_, e)| f(e));
                base.iter_mut().for_each(f);
            }
            Kind::Block(stmts, tail, _) => {
                for stmt in stmts {
                    match stmt {
                        Stmt::Let(_, init, els) => init.iter_mut().chain(els).for_each(&mut *f),
                        Stmt::Expr(e) => f(e),
                    }
                }
                tail.iter_mut().for_each(f);
            }
            Kind::If(a, b, c) => {
                f(a);
                f(b);
                c.iter_mut().for_each(f);
            }
            Kind::Match(a, arms) => {
                f(a);
                for arm in arms {
                    arm.guard.iter_mut().for_each(&mut *f);
                    f(&mut arm.body);
                }
            }
            Kind::Break(_, a) | Kind::Return(a) => a.iter_mut().for_each(f),
        }
    }
}

impl Pat {
    pub fn each_ty(&mut self, f: &mut dyn FnMut(&mut Ty)) {
        f(&mut self.ty);
        if let PatKind::Const(e) = &mut self.kind {
            e.each_ty(f);
        }
        self.children_mut(&mut |p| p.each_ty(f));
    }

    pub fn children_mut(&mut self, f: &mut dyn FnMut(&mut Pat)) {
        match &mut self.kind {
            PatKind::Bind { sub: Some(p), .. } | PatKind::Deref(p) => f(p),
            PatKind::Tuple(all) | PatKind::Or(all) => all.iter_mut().for_each(f),
            PatKind::Variant { fields, .. } => fields.iter_mut().for_each(|(_, p)| f(p)),
            PatKind::Slice { before, rest, after } => {
                before.iter_mut().for_each(&mut *f);
                rest.iter_mut().flatten().for_each(|p| f(p));
                after.iter_mut().for_each(f);
            }
            _ => {}
        }
    }
}
