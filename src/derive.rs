//! `#[derive(..)]`, written as Rust and then compiled like any other code.

use crate::ast::*;
use crate::parser::{parse_members, simple_path};
use crate::span::{Diag, Result, Span};
use std::fmt::Write;

/// The impls that an item's derives ask for.
pub fn derive(item: &Item, native: bool) -> Result<Vec<ImplDecl>> {
    let traits: Vec<(Name, Span)> = item
        .attrs
        .iter()
        .filter(|a| &*a.name == "derive")
        .flat_map(|a| a.args.iter().map(|n| (n.clone(), a.span)))
        .collect();
    if traits.is_empty() {
        return Ok(Vec::new());
    }
    let (generics, variants, is_enum) = match &item.kind {
        ItemKind::Struct(generics, fields) => {
            let only =
                VariantDecl { name: item.name.clone(), fields: fields.clone(), discriminant: None, is_default: true };
            (generics, vec![only], false)
        }
        ItemKind::Enum(generics, variants) => (generics, variants.clone(), true),
        _ => return Err(Diag::new(traits[0].1, "only a struct or an enum can derive")),
    };
    let shape = Shape { name: &item.name, variants: &variants, is_enum, native };
    let mut out = Vec::new();
    for (name, span) in traits {
        let (path, text) = match &*name {
            "Clone" => ("std::clone::Clone", shape.clone_text()),
            "Copy" => ("std::marker::Copy", String::new()),
            "Eq" => ("std::cmp::Eq", String::new()),
            "PartialEq" => ("std::cmp::PartialEq", shape.eq_text()),
            "PartialOrd" | "Ord" if is_enum && shape.numbered() && !shape.units() => {
                return Err(Diag::new(
                    span,
                    format!("RattleLuau can't derive `{name}` for an enum with both numbers and fields"),
                )
                .help("Rust orders it by the numbers: remove them, or write the impl"));
            }
            "PartialOrd" => ("std::cmp::PartialOrd", shape.cmp_text(true)),
            "Ord" => ("std::cmp::Ord", shape.cmp_text(false)),
            "Hash" => ("std::hash::Hash", shape.hash_text()),
            "Debug" => ("std::fmt::Debug", shape.debug_text()),
            "Default" => ("std::default::Default", shape.default_text(span)?),
            // Rattle's own marker: every type can be dropped here.
            "Drop" => continue,
            _ => {
                return Err(Diag::new(span, format!("RattleLuau can't derive `{name}`"))
                    .help("it derives Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord and Hash"));
            }
        };
        let of = absolute(path, span);
        let mut generics = generics.clone();
        for param in generics.params.iter_mut().filter(|p| !p.is_const) {
            param.bounds.push(of.clone());
            param.default = None;
        }
        let mut this = simple_path(item.name.clone(), span);
        this.segs[0].args = generics
            .params
            .iter()
            .map(|p| TyAst { kind: TyKind::Path(simple_path(p.name.clone(), span)), span })
            .collect();
        let items = parse_members(&format!("{{ {text} }}"), span)?;
        out.push(ImplDecl { generics, of: Some(of), ty: TyAst { kind: TyKind::Path(this), span }, items });
    }
    Ok(out)
}

fn absolute(path: &str, span: Span) -> Path {
    let seg = |name: &str| Seg { name: name.into(), args: vec![], assoc: vec![], sig: None, span };
    Path { qself: None, segs: path.split("::").map(seg).collect(), span }
}

struct Shape<'a> {
    name: &'a str,
    variants: &'a [VariantDecl],
    is_enum: bool,
    /// A value that Luau has a type for, such as `Vector3`.
    native: bool,
}

fn fields(v: &VariantDecl) -> Vec<String> {
    match &v.fields {
        Fields::Unit => Vec::new(),
        Fields::Tuple(all) => (0..all.len()).map(|i| i.to_string()).collect(),
        Fields::Named(all) => all.iter().map(|(n, _)| n.to_string()).collect(),
    }
}

impl Shape<'_> {
    fn units(&self) -> bool {
        self.is_enum && !self.variants.is_empty() && self.variants.iter().all(|v| matches!(v.fields, Fields::Unit))
    }

    fn numbered(&self) -> bool {
        self.variants.iter().any(|v| v.discriminant.is_some())
    }

    fn path(&self, v: &VariantDecl) -> String {
        if self.is_enum { format!("Self::{}", v.name) } else { "Self".into() }
    }

    /// A pattern that binds each field to `prefix` and its name.
    fn pattern(&self, v: &VariantDecl, prefix: &str) -> String {
        let mut out = format!("{} {{ ", self.path(v));
        for f in fields(v) {
            let _ = write!(out, "{f}: {prefix}{f}, ");
        }
        out + "}"
    }

    fn clone_text(&self) -> String {
        if self.units() || self.native {
            return "fn clone(&self) -> Self { luau!(\"$self\") }".into();
        }
        let mut arms = String::new();
        for v in self.variants {
            let values: String = fields(v).iter().map(|f| format!("{f}: std::clone::Clone::clone(a_{f}), ")).collect();
            let _ = write!(arms, "{} => {} {{ {values} }}, ", self.pattern(v, "a_"), self.path(v));
        }
        format!("fn clone(&self) -> Self {{ match self {{ {arms} }} }}")
    }

    fn eq_text(&self) -> String {
        if self.units() || self.native {
            return "fn eq(&self, other: &Self) -> bool { luau!(\"$self == $other\") }".into();
        }
        let mut arms = String::new();
        for v in self.variants {
            let mut same: Vec<String> = fields(v).iter().map(|f| format!("*a_{f} == *b_{f}")).collect();
            if same.is_empty() {
                same.push("true".into());
            }
            let (a, b) = (self.pattern(v, "a_"), self.pattern(v, "b_"));
            let _ = write!(arms, "({a}, {b}) => {}, ", same.join(" && "));
        }
        if self.variants.len() > 1 {
            arms.push_str("_ => false, ");
        }
        format!("fn eq(&self, other: &Self) -> bool {{ match (self, other) {{ {arms} }} }}")
    }

    /// What orders the variants, as an expression on `of`. That is their
    /// numbers, which follow their positions unless the enum gives its own.
    fn position(&self, of: &str) -> String {
        if self.units() && self.numbered() {
            return format!("*{of} as i64");
        }
        let arms: String =
            self.variants.iter().enumerate().map(|(i, v)| format!("{} {{ .. }} => {i}i64, ", self.path(v))).collect();
        format!("match {of} {{ {arms} }}")
    }

    fn cmp_text(&self, partial: bool) -> String {
        let (name, of, ret) = if partial {
            ("partial_cmp", "PartialOrd", "std::option::Option<std::cmp::Ordering>")
        } else {
            ("cmp", "Ord", "std::cmp::Ordering")
        };
        let same =
            if partial { "std::option::Option::Some(std::cmp::Ordering::Equal)" } else { "std::cmp::Ordering::Equal" };
        let mut body = String::new();
        if self.is_enum && !self.variants.is_empty() {
            let (a, b) = (self.position("self"), self.position("other"));
            let _ = write!(
                body,
                "let (a, b): (i64, i64) = ({a}, {b}); if a != b {{ return std::cmp::{of}::{name}(&a, &b); }} "
            );
        }
        let mut arms = String::new();
        for v in self.variants {
            let fields = fields(v);
            let mut steps = String::new();
            for f in &fields {
                let _ = write!(
                    steps,
                    "let o = std::cmp::{of}::{name}(a_{f}, b_{f}); if !matches!(o, {same}) {{ return o; }} "
                );
            }
            if !fields.is_empty() {
                let (a, b) = (self.pattern(v, "a_"), self.pattern(v, "b_"));
                let _ = write!(arms, "({a}, {b}) => {{ {steps} }} ");
            }
        }
        if !arms.is_empty() {
            if self.variants.len() > 1 {
                arms.push_str("_ => {} ");
            }
            let _ = write!(body, "match (self, other) {{ {arms} }} ");
        }
        format!("fn {name}(&self, other: &Self) -> {ret} {{ {body} {same} }}")
    }

    fn hash_text(&self) -> String {
        if self.units() {
            return "fn __key(&self) -> std::hash::__Key { luau!(\"$self\") }".into();
        }
        let mut arms = String::new();
        for (i, v) in self.variants.iter().enumerate() {
            let mut keys: Vec<String> = fields(v).iter().map(|f| format!("std::hash::Hash::__key(a_{f})")).collect();
            if self.is_enum {
                keys.insert(0, format!("std::hash::Hash::__key(&{i}usize)"));
            }
            let _ = write!(arms, "{} => std::hash::__join(&[{}]), ", self.pattern(v, "a_"), keys.join(", "));
        }
        format!("fn __key(&self) -> std::hash::__Key {{ match self {{ {arms} }} }}")
    }

    fn debug_text(&self) -> String {
        let head = "fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result";
        if self.native {
            return format!("{head} {{ luau!(\"rt.write($f, tostring($self))\") }}");
        }
        if self.units() {
            return format!("{head} {{ f.write_str(std::__rt::name(self)) }}");
        }
        let mut arms = String::new();
        for v in self.variants {
            let name = if self.is_enum { &*v.name } else { self.name };
            let (start, named) = match v.fields {
                Fields::Unit => {
                    let _ = write!(arms, "{} => f.write_str(\"{name}\"), ", self.pattern(v, "a_"));
                    continue;
                }
                Fields::Tuple(_) => ("debug_tuple", false),
                Fields::Named(_) => ("debug_struct", true),
            };
            let _ = write!(arms, "{} => f.{start}(\"{name}\")", self.pattern(v, "a_"));
            for f in fields(v) {
                let label = if named { format!("\"{f}\", ") } else { String::new() };
                let _ = write!(arms, ".field({label}a_{f})");
            }
            arms.push_str(".finish(), ");
        }
        format!("{head} {{ match self {{ {arms} }} }}")
    }

    fn default_text(&self, span: Span) -> Result<String> {
        let Some(v) = self.variants.iter().find(|v| v.is_default) else {
            return Err(Diag::new(span, "this enum has no default variant").help("mark one with `#[default]`"));
        };
        let values: String = fields(v).iter().map(|f| format!("{f}: std::default::Default::default(), ")).collect();
        Ok(format!("fn default() -> Self {{ {} {{ {values} }} }}", self.path(v)))
    }
}
