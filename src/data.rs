//! Values that come from outside the script: how to check them, and what can be sent.

use crate::emit::{Emitter, Func, Section};
use crate::hir::FnRef;
use crate::luau::quote;
use crate::program::{AdtKind, Ctor};
use crate::span::{Diag, Result, Span};
use crate::types::*;

/// Where a value goes, which decides what it may hold.
#[derive(Clone, Copy, PartialEq)]
pub enum To {
    /// To another script or device.
    Remote,
    /// Saved, or sent as JSON.
    Json,
    Attribute,
    /// Anywhere in this script.
    Any,
    /// To a function in this script, as its arguments.
    Args,
}

impl To {
    /// Whether a tuple goes as several arguments, any of which may be `nil`.
    pub fn spreads(self) -> bool {
        matches!(self, To::Remote | To::Args)
    }

    pub fn parse(text: &str) -> Option<To> {
        Some(match text {
            "remote" => To::Remote,
            "json" => To::Json,
            "attribute" => To::Attribute,
            "any" => To::Any,
            "args" => To::Args,
            _ => return None,
        })
    }

    fn place(self) -> &'static str {
        match self {
            To::Remote => "be sent to another script",
            To::Json => "be saved or sent as JSON",
            To::Attribute => "be an attribute",
            To::Any | To::Args => "be checked in Luau",
        }
    }
}

const REMOTE: &[&str] = &[
    "Axes",
    "BrickColor",
    "CFrame",
    "Color3",
    "ColorSequence",
    "ColorSequenceKeypoint",
    "DateTime",
    "Dictionary",
    "Faces",
    "Font",
    "NumberRange",
    "NumberSequence",
    "NumberSequenceKeypoint",
    "PathWaypoint",
    "PhysicalProperties",
    "Ray",
    "Rect",
    "Region3",
    "Region3int16",
    "UDim",
    "UDim2",
    "Variant",
    "Vector2",
    "Vector3",
    "Vector3int16",
];
const ATTRIBUTE: &[&str] = &[
    "BrickColor",
    "CFrame",
    "Color3",
    "ColorSequence",
    "Font",
    "NumberRange",
    "NumberSequence",
    "Rect",
    "UDim",
    "UDim2",
    "Vector2",
    "Vector3",
];

/// Whether values of this Roblox type never change, and only depend on what they are made from.
pub fn is_fixed(name: &str) -> bool {
    REMOTE.contains(&name) && !matches!(name, "DateTime" | "Dictionary" | "Variant" | "BrickColor")
        || name == "TweenInfo"
}

/// Why a type can't go somewhere, and what to do.
struct Refusal {
    what: String,
    help: String,
}

fn refuse<T>(what: impl Into<String>, help: impl Into<String>) -> std::result::Result<T, Refusal> {
    Err(Refusal { what: what.into(), help: help.into() })
}

impl Emitter<'_> {
    /// Fails if values of the type can't go there and come back the same.
    pub fn check_data(&mut self, ty: &Ty, to: To, span: Span) -> Result<()> {
        let ty = ty.strip_refs();
        // Several arguments may hold `None` anywhere.
        let parts = match ty {
            Ty::Tuple(all) if to.spreads() => all.to_vec(),
            ty => vec![ty.clone()],
        };
        let mut seen = Vec::new();
        for part in parts {
            if let Err(why) = self.can_go(&part, to, &mut seen) {
                let shown = self.prog().show(ty);
                let text = if self.prog().show(&part) == why.what {
                    format!("`{}` can't {}", why.what, to.place())
                } else {
                    format!("`{shown}` can't {}, since it holds `{}`", to.place(), why.what)
                };
                return Err(Diag::new(span, text).help(why.help));
            }
        }
        Ok(())
    }

    fn can_go(&mut self, ty: &Ty, to: To, seen: &mut Vec<Ty>) -> std::result::Result<(), Refusal> {
        if seen.contains(ty) {
            return Ok(());
        }
        seen.push(ty.clone());
        let prog = self.prog();
        let shown = prog.show(ty);
        let flat = to == To::Attribute;
        let no_tables = || {
            refuse(
                shown.clone(),
                "attributes hold numbers, text, `bool` and Roblox's own types; use `json_encode` for the rest",
            )
        };
        match ty {
            Ty::Int(_) | Ty::F32 | Ty::F64 | Ty::Bool | Ty::Char | Ty::Str => Ok(()),
            Ty::Ref(false, of) => self.can_go(of, to, seen),
            Ty::Ref(true, _) => refuse(shown, "send the value itself, not a `&mut` to it"),
            Ty::Tuple(all) if all.is_empty() => {
                if to.spreads() {
                    Ok(())
                } else {
                    refuse(shown, "`()` holds nothing to keep")
                }
            }
            Ty::Tuple(_) | Ty::Array(..) | Ty::Slice(_) if flat => no_tables(),
            Ty::Tuple(all) => self.can_go_list(all, to, seen),
            Ty::Array(of, _) | Ty::Slice(of) => self.can_go_items(of, to, seen),
            Ty::Adt(id, args) => {
                let def = &prog.adts[*id];
                let name = &*def.name;
                if matches!(def.kind, AdtKind::Class(_)) {
                    return match to {
                        To::Remote | To::Any | To::Args => Ok(()),
                        _ => refuse(
                            shown,
                            "an instance can't be stored: keep its name, or what is needed to make it again",
                        ),
                    };
                }
                if def.native {
                    let fits = match to {
                        To::Any | To::Args => name != "Signal",
                        To::Remote => def.is_units() || REMOTE.contains(&name),
                        To::Attribute => def.is_units() || ATTRIBUTE.contains(&name),
                        To::Json => matches!(name, "Variant" | "Dictionary"),
                    };
                    return if fits {
                        Ok(())
                    } else if to == To::Json {
                        refuse(shown, "JSON has no such type: save its parts, such as `x`, `y` and `z`, as numbers")
                    } else {
                        refuse(shown, "Roblox doesn't allow this type there")
                    };
                }
                if self.is_library(def.module) {
                    return match name {
                        "String" => Ok(()),
                        "Option" if self.is_nullable(&args[0]) => {
                            refuse(shown, "Luau can't tell `Some(None)` from `None` in it; use an enum")
                        }
                        "Option" | "Box" => self.can_go(&args[0], to, seen),
                        _ if flat => no_tables(),
                        "Vec" => self.can_go_items(&args[0], to, seen),
                        "Result" => args.iter().filter(|t| !t.is_unit()).try_for_each(|t| self.can_go(t, to, seen)),
                        "HashMap" | "HashSet" => {
                            let text = matches!(&args[0], Ty::Char | Ty::Str)
                                || matches!(&args[0], Ty::Ref(false, of) if **of == Ty::Str)
                                || matches!(&args[0], Ty::Adt(id, _) if prog.is_adt(&args[0], "String")
                                    || prog.adts[*id].is_units() && !prog.adts[*id].native);
                            if name == "HashMap" && !text {
                                return refuse(
                                    shown,
                                    "only maps with text keys arrive whole: use `HashMap<String, _>`, with `id.to_string()`",
                                );
                            }
                            if name == "HashSet" && !self.is_simple_key(&args[0]) {
                                return refuse(shown, "send a `Vec` instead");
                            }
                            args.iter().try_for_each(|t| self.can_go_items(t, to, seen))
                        }
                        "BTreeMap" => refuse(shown, "send a `HashMap<String, _>` or a `Vec` of pairs instead"),
                        "VecDeque" | "BTreeSet" | "BinaryHeap" => refuse(shown, "send a `Vec` instead"),
                        "Rc" | "Cell" | "RefCell" => refuse(shown, "send what it holds instead"),
                        _ => refuse(shown, "send a struct or an enum of your own instead"),
                    };
                }
                if def.is_units() {
                    return Ok(());
                }
                if flat {
                    return no_tables();
                }
                let subst = Subst::new(&def.params, args);
                for v in &def.variants {
                    let mut fields = Vec::new();
                    for (_, t) in &v.fields {
                        fields.push(
                            self.norm(&subst.ty(t)).map_err(|d| Refusal { what: shown.clone(), help: d.message })?,
                        );
                    }
                    if v.ctor == Ctor::Tuple && def.kind == AdtKind::Struct {
                        self.can_go_list(&fields, to, seen)?;
                    } else {
                        fields.iter().filter(|t| !t.is_unit()).try_for_each(|t| self.can_go(t, to, seen))?;
                    }
                }
                Ok(())
            }
            Ty::Fn(..) => refuse(shown, "a function can't leave its script"),
            Ty::Dyn(..) => refuse(shown, "what a `dyn` holds isn't known when it arrives: use an enum"),
            _ => refuse(shown, "send a struct or an enum of your own instead"),
        }
    }

    /// The parts of a Luau list, where a `None` that isn't last would cut it short.
    fn can_go_list(&mut self, all: &[Ty], to: To, seen: &mut Vec<Ty>) -> std::result::Result<(), Refusal> {
        for (i, t) in all.iter().enumerate() {
            if i + 1 < all.len() && self.is_nullable(t) {
                return refuse(
                    self.prog().show(t),
                    "a list can't have a gap: put it last, or use a struct with named fields",
                );
            }
            self.can_go(t, to, seen)?;
        }
        Ok(())
    }

    fn can_go_items(&mut self, of: &Ty, to: To, seen: &mut Vec<Ty>) -> std::result::Result<(), Refusal> {
        if self.is_nullable(of) {
            return refuse(
                self.prog().show(of),
                "a list or a map can't hold `None` there: use an enum, or leave such items out",
            );
        }
        self.can_go(of, to, seen)
    }

    // Reading

    /// The Luau function that checks a value and gives it back as the type.
    pub fn reader(&mut self, ty: &Ty) -> Result<String> {
        let prog = self.prog();
        Ok(match ty {
            Ty::Ref(_, of) => self.reader(of)?,
            Ty::Int(t) => format!("rt.read_{}", t.name()),
            Ty::F32 | Ty::F64 => "rt.read_number".into(),
            Ty::Bool => "rt.read_bool".into(),
            Ty::Str => "rt.read_text".into(),
            Ty::Char => "rt.read_char".into(),
            Ty::Adt(..) if prog.is_adt(ty, "String") => "rt.read_text".into(),
            Ty::Adt(_, args) if prog.is_adt(ty, "Box") => self.reader(&args[0])?,
            Ty::Tuple(all) if all.is_empty() => "rt.read_nothing".into(),
            Ty::Adt(id, _) if prog.adts[*id].native && &*prog.adts[*id].name == "Variant" => "rt.read_any".into(),
            Ty::Adt(id, _) if prog.adts[*id].native && &*prog.adts[*id].name == "Dictionary" => "rt.read_table".into(),
            ty => match self.readers.get(ty) {
                Some(name) => name.clone(),
                None => {
                    let table = self.table("read data", "read");
                    let word = self.type_word(ty);
                    let name = self.unique_fn(&format!("{table}.{word}"));
                    self.readers.insert(ty.clone(), name.clone());
                    let body = self.read_body(ty)?;
                    let text = format!("function {name}(x: any)\n{body}end\n");
                    self.funcs.push(Func { name: name.clone(), is_local: false, text, part: Section::Data });
                    name
                }
            },
        })
    }

    fn read_body(&mut self, ty: &Ty) -> Result<String> {
        let prog = self.prog();
        match ty {
            Ty::Tuple(all) => {
                let mut parts = Vec::new();
                for (i, t) in all.iter().enumerate() {
                    parts.push(format!("rt.part(x, {}, {})", i + 1, self.reader(t)?));
                }
                Ok(format!("\trt.read_table(x)\n\treturn {{ {} }}\n", parts.join(", ")))
            }
            Ty::Slice(of) => Ok(format!("\treturn rt.read_list(x, {})\n", self.reader(of)?)),
            Ty::Array(of, n) => {
                let read = self.reader(of)?;
                let Ty::Const(n) = &**n else { return Ok("\treturn x\n".into()) };
                Ok(format!("\treturn rt.read_list(x, {read}, {n})\n"))
            }
            Ty::Adt(id, args) => {
                let def = &prog.adts[*id];
                let name = &*def.name;
                if matches!(def.kind, AdtKind::Class(_)) {
                    return Ok(format!("\treturn rt.read_instance(x, {})\n", quote(name)));
                }
                if def.native && def.is_units() {
                    return Ok(format!("\treturn rt.read_item(x, Enum.{name})\n"));
                }
                if def.native {
                    let word = match name {
                        "Connection" => "RBXScriptConnection",
                        "Thread" => "thread",
                        "ReceiptInfo" => "table",
                        "Function" => "function",
                        name => name,
                    };
                    return Ok(format!("\treturn rt.read_typeof(x, {})\n", quote(word)));
                }
                if self.is_library(def.module) {
                    match name {
                        "Option" => {
                            return Ok(format!("\treturn if x == nil then nil else {}(x)\n", self.reader(&args[0])?));
                        }
                        "Vec" => return Ok(format!("\treturn rt.read_list(x, {})\n", self.reader(&args[0])?)),
                        "HashMap" => {
                            let (key, value) = (self.reader(&args[0])?, self.reader(&args[1])?);
                            return Ok(format!("\treturn rt.read_map(x, {key}, {value})\n"));
                        }
                        "HashSet" => return Ok(format!("\treturn rt.read_set(x, {})\n", self.reader(&args[0])?)),
                        _ => {}
                    }
                }
                if def.is_units() {
                    let all: Vec<String> = def.variants.iter().map(|v| quote(&v.name)).collect();
                    return Ok(format!("\treturn rt.read_name(x, {}, {{ {} }})\n", quote(name), all.join(", ")));
                }
                let subst = Subst::new(&def.params, args);
                let is_enum = def.kind == AdtKind::Enum;
                let mut out = String::from("\trt.read_table(x)\n");
                for (v, variant) in def.variants.iter().enumerate() {
                    let mut parts = if is_enum { vec![format!("tag = {}", quote(&variant.name))] } else { Vec::new() };
                    for (i, (_, t)) in variant.fields.iter().enumerate() {
                        let t = self.norm(&subst.ty(t))?;
                        if t.is_unit() {
                            continue;
                        }
                        let read = self.reader(&t)?;
                        parts.push(match self.field_name(*id, v, i) {
                            Some(key) => format!("{key} = rt.part(x, {}, {read})", quote(&key)),
                            None => format!("rt.part(x, {}, {read})", i + 1),
                        });
                    }
                    let all = match &parts[..] {
                        [] => "{}".to_string(),
                        [one] => format!("{{ {one} }}"),
                        all if is_enum => format!("{{\n\t\t\t{},\n\t\t}}", all.join(",\n\t\t\t")),
                        all => format!("{{\n\t\t{},\n\t}}", all.join(",\n\t\t")),
                    };
                    if is_enum {
                        let word = if v == 0 { "if" } else { "elseif" };
                        out.push_str(&format!("\t{word} x.tag == {} then\n\t\treturn {all}\n", quote(&variant.name)));
                    } else {
                        out.push_str(&format!("\treturn {all}\n"));
                    }
                }
                if is_enum {
                    out.push_str(&format!(
                        "\tend\n\treturn rt.bad(x.tag, {})\n",
                        quote(&format!("a variant of `{name}`"))
                    ));
                }
                Ok(out)
            }
            _ => Ok("\treturn x\n".into()),
        }
    }

    // Sending

    /// Whether a value holds a map or a set, which go as plain tables.
    fn holds_map(&mut self, ty: &Ty, seen: &mut Vec<Ty>) -> Result<bool> {
        if seen.contains(ty) {
            return Ok(false);
        }
        seen.push(ty.clone());
        let prog = self.prog();
        Ok(match ty {
            Ty::Ref(_, of) | Ty::Array(of, _) | Ty::Slice(of) => self.holds_map(of, seen)?,
            Ty::Tuple(all) => {
                for t in all.iter() {
                    if self.holds_map(t, seen)? {
                        return Ok(true);
                    }
                }
                false
            }
            Ty::Adt(id, args) => {
                let def = &prog.adts[*id];
                if def.native || def.is_units() || matches!(def.kind, AdtKind::Class(_)) {
                    return Ok(false);
                }
                if self.is_library(def.module) {
                    if matches!(&*def.name, "HashMap" | "HashSet") {
                        return Ok(true);
                    }
                    if &*def.name != "Result" {
                        return match args.first() {
                            Some(of) => self.holds_map(of, seen),
                            None => Ok(false),
                        };
                    }
                }
                let subst = Subst::new(&def.params, args);
                for v in &def.variants {
                    for (_, t) in &v.fields {
                        let t = self.norm(&subst.ty(t))?;
                        if self.holds_map(&t, seen)? {
                            return Ok(true);
                        }
                    }
                }
                false
            }
            _ => false,
        })
    }

    /// The Luau function that makes a value ready to send, if it isn't as it is.
    pub fn writer(&mut self, ty: &Ty) -> Result<Option<String>> {
        if let Ty::Ref(_, of) = ty {
            return self.writer(of);
        }
        if !self.holds_map(ty, &mut Vec::new())? {
            return Ok(None);
        }
        let prog = self.prog();
        if let Ty::Adt(_, args) = ty
            && prog.is_adt(ty, "Box")
        {
            return self.writer(&args[0]);
        }
        if let Some(name) = self.writers.get(ty) {
            return Ok(Some(name.clone()));
        }
        let table = self.table("write data", "write");
        let word = self.type_word(ty);
        let name = self.unique_fn(&format!("{table}.{word}"));
        self.writers.insert(ty.clone(), name.clone());
        let or_nil = |w: Option<String>| w.unwrap_or_else(|| "nil".into());
        let body = match ty {
            Ty::Array(of, _) | Ty::Slice(of) => format!("\treturn rt.write_list(x, {})\n", or_nil(self.writer(of)?)),
            Ty::Adt(_, args) if prog.is_adt(ty, "Vec") => {
                format!("\treturn rt.write_list(x, {})\n", or_nil(self.writer(&args[0])?))
            }
            Ty::Adt(_, args) if prog.is_adt(ty, "Option") => {
                format!("\treturn if x == nil then nil else {}(x)\n", or_nil(self.writer(&args[0])?))
            }
            Ty::Adt(id, args) if self.is_library(prog.adts[*id].module) && &*prog.adts[*id].name == "HashMap" => {
                match self.writer(&args[1])? {
                    Some(write) => format!("\treturn rt.write_list(x.v, {write})\n"),
                    None => "\treturn x.v\n".into(),
                }
            }
            Ty::Adt(id, _) if self.is_library(prog.adts[*id].module) && &*prog.adts[*id].name == "HashSet" => {
                "\treturn rt.write_set(x)\n".into()
            }
            Ty::Tuple(all) => {
                let mut out = String::from("\tlocal out = table.clone(x)\n");
                for (i, t) in all.iter().enumerate() {
                    if let Some(write) = self.writer(t)? {
                        out.push_str(&format!("\tout[{0}] = {write}(x[{0}])\n", i + 1));
                    }
                }
                out + "\treturn out\n"
            }
            Ty::Adt(id, args) => {
                let def = &prog.adts[*id];
                let subst = Subst::new(&def.params, args);
                let is_enum = def.kind == AdtKind::Enum;
                let mut out = String::from("\tlocal out = table.clone(x)\n");
                for (v, variant) in def.variants.iter().enumerate() {
                    let mut lines = Vec::new();
                    for (i, (_, t)) in variant.fields.iter().enumerate() {
                        let t = self.norm(&subst.ty(t))?;
                        if let Some(write) = self.writer(&t)? {
                            let key =
                                self.field_name(*id, v, i).map_or_else(|| format!("[{}]", i + 1), |k| format!(".{k}"));
                            lines.push(format!("out{key} = {write}(x{key})\n"));
                        }
                    }
                    if is_enum && !lines.is_empty() {
                        out.push_str(&format!("\tif x.tag == {} then\n", quote(&variant.name)));
                        lines.iter().for_each(|l| out.push_str(&format!("\t\t{l}")));
                        out.push_str("\tend\n");
                    } else {
                        lines.iter().for_each(|l| out.push_str(&format!("\t{l}")));
                    }
                }
                out + "\treturn out\n"
            }
            _ => "\treturn x\n".into(),
        };
        let text = format!("function {name}(x)\n{body}end\n");
        self.funcs.push(Func { name: name.clone(), is_local: false, text, part: Section::Data });
        Ok(Some(name))
    }

    /// A service, which the script gets once, at its top.
    pub fn service(&mut self, class: &str) -> String {
        if let Some((_, name)) = self.services.iter().find(|(c, _)| c == class) {
            return name.clone();
        }
        let name = self.unique_global(class);
        self.services.push((class.into(), name.clone()));
        name
    }

    /// Notes that only a client can run this.
    pub fn client_only(&mut self, f: &FnRef, span: Span) {
        let name = self.prog().fns[f.id].decl.name.to_string();
        if !self.client_calls.iter().any(|(s, _)| *s == span) {
            self.client_calls.push((span, name));
        }
    }
}
