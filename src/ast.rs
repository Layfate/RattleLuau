//! The syntax tree, as written.

use crate::span::Span;
use std::rc::Rc;

pub type Name = Rc<str>;

#[derive(Clone, Debug)]
pub struct Path {
    /// `<T as Trait>::rest`: the type and the trait. `segs` then holds `rest`.
    pub qself: Option<Rc<(TyAst, Option<Path>)>>,
    pub segs: Vec<Seg>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Seg {
    pub name: Name,
    pub args: Vec<TyAst>,
    pub assoc: Vec<(Name, TyAst)>,
    /// `Fn(A, B) -> C`
    pub sig: Option<Rc<(Vec<TyAst>, TyAst)>>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct TyAst {
    pub kind: TyKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum TyKind {
    Path(Path),
    Ref(bool, Rc<TyAst>),
    Tuple(Vec<TyAst>),
    Array(Rc<TyAst>, Rc<Expr>),
    Slice(Rc<TyAst>),
    Fn(Vec<TyAst>, Rc<TyAst>),
    Impl(Vec<Path>),
    Dyn(Vec<Path>),
    /// A constant argument, as the `3` of `Grid<3>`.
    Const(Rc<Expr>),
    Never,
    Infer,
}

#[derive(Clone, Debug, Default)]
pub struct Generics {
    pub params: Vec<GenericParam>,
    pub wheres: Vec<(TyAst, Vec<Path>)>,
}

#[derive(Clone, Debug)]
pub struct GenericParam {
    pub name: Name,
    pub is_const: bool,
    pub bounds: Vec<Path>,
    pub default: Option<TyAst>,
}

#[derive(Clone, Debug)]
pub struct Attr {
    pub name: Name,
    pub args: Vec<Name>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub attrs: Vec<Attr>,
    pub is_pub: bool,
    pub name: Name,
    pub kind: ItemKind,
    pub span: Span,
    pub scopes: Vec<ItemScope>,
}

/// The items that a block declares.
#[derive(Clone, Debug)]
pub struct ItemScope {
    pub span: Span,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug)]
pub enum ItemKind {
    Fn(Rc<FnDecl>),
    Struct(Generics, Fields),
    Enum(Generics, Vec<VariantDecl>),
    Trait(TraitDecl),
    Impl(ImplDecl),
    Const(TyAst, Rc<Expr>),
    Static(TyAst, Rc<Expr>),
    Use(Vec<UseDecl>),
    Mod(Option<Vec<Item>>),
    Alias(Generics, TyAst),
    /// `class!(Part: FormFactorPart, new)` in the Roblox crate.
    Class(Option<Path>),
}

#[derive(Clone, Debug)]
pub struct UseDecl {
    pub path: Vec<Name>,
    /// `None` for a glob.
    pub alias: Option<Name>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Fields {
    Unit,
    Tuple(Vec<TyAst>),
    Named(Vec<(Name, TyAst)>),
}

#[derive(Clone, Debug)]
pub struct VariantDecl {
    pub name: Name,
    pub fields: Fields,
    pub discriminant: Option<Rc<Expr>>,
    pub is_default: bool,
}

#[derive(Clone, Debug)]
pub struct FnDecl {
    pub name: Name,
    pub generics: Generics,
    pub params: Vec<(Pat, TyAst)>,
    pub has_self: bool,
    pub ret: TyAst,
    pub body: Option<Expr>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct TraitDecl {
    pub generics: Generics,
    pub supers: Vec<Path>,
    pub items: Vec<AssocItem>,
}

#[derive(Clone, Debug)]
pub struct ImplDecl {
    pub generics: Generics,
    pub of: Option<Path>,
    pub ty: TyAst,
    pub items: Vec<AssocItem>,
}

#[derive(Clone, Debug)]
pub enum AssocItem {
    Fn(Rc<FnDecl>),
    Type(Name, Vec<Path>, Option<TyAst>, Span),
    Const(Name, TyAst, Option<Rc<Expr>>, Span),
}

#[derive(Clone, Debug)]
pub struct Pat {
    pub kind: PatKind,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum PatKind {
    Wild,
    Rest,
    Bind { name: Name, by_ref: Option<bool>, mutable: bool, sub: Option<Box<Pat>> },
    Lit(Box<Expr>),
    Range(Option<Box<Expr>>, Option<Box<Expr>>, bool),
    Tuple(Vec<Pat>),
    Path(Path),
    TupleStruct(Path, Vec<Pat>),
    Struct(Path, Vec<(Name, Pat)>, bool),
    Ref(Box<Pat>),
    Or(Vec<Pat>),
    Slice(Vec<Pat>),
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: Box<ExprKind>,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
    Deref,
}

#[derive(Clone, Debug)]
pub enum Lit {
    Int(u128, Option<Name>),
    Float(Name, Option<Name>),
    Bool(bool),
    Str(Name),
    Char(char),
    Bytes(Rc<[u8]>),
}

#[derive(Clone, Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub tail: Option<Expr>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Let {
        pat: Pat,
        ty: Option<TyAst>,
        init: Option<Expr>,
        els: Option<Block>,
        span: Span,
    },
    /// The flag says whether a `;` follows.
    Expr(Expr, bool),
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub pat: Pat,
    pub guard: Option<Expr>,
    pub body: Expr,
}

#[derive(Clone, Debug)]
pub enum ExprKind {
    Lit(Lit),
    Path(Path),
    Unary(UnOp, Expr),
    Binary(BinOp, Expr, Expr),
    Assign(Expr, Expr),
    AssignOp(BinOp, Expr, Expr),
    Borrow(bool, Expr),
    Call(Expr, Vec<Expr>),
    Method {
        recv: Expr,
        name: Name,
        name_span: Span,
        targs: Vec<TyAst>,
        args: Vec<Expr>,
    },
    Field(Expr, Name, Span),
    Index(Expr, Expr),
    Range(Option<Expr>, Option<Expr>, bool),
    Struct(Path, Vec<(Name, Expr, Span)>, Option<Expr>),
    Tuple(Vec<Expr>),
    Array(Vec<Expr>),
    Repeat(Expr, Expr),
    Block(Block, Option<Name>),
    If(Expr, Expr, Option<Expr>),
    /// A `let` in a condition.
    Let(Pat, Expr),
    Match(Expr, Vec<Arm>),
    Loop(Block, Option<Name>),
    While(Expr, Block, Option<Name>),
    For(Pat, Expr, Block, Option<Name>),
    Break(Option<Name>, Option<Expr>),
    Continue(Option<Name>),
    Return(Option<Expr>),
    Closure {
        params: Vec<(Pat, Option<TyAst>)>,
        ret: Option<TyAst>,
        body: Expr,
        is_move: bool,
    },
    Cast(Expr, TyAst),
    Try(Expr),
    Macro(Name, Vec<MacroArg>),
    Matches(Expr, Pat, Option<Expr>),
}

#[derive(Clone, Debug)]
pub struct MacroArg {
    pub name: Option<Name>,
    pub expr: Expr,
}
