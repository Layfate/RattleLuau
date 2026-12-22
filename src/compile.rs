//! Compiles one script to Luau.

use crate::ast::{Item, ItemKind};
use crate::data::To;
use crate::emit::Emitter;
use crate::hir::FnRef;
use crate::library;
use crate::parser;
use crate::program::{Parent, Program};
use crate::span::{Diag, Result, Span};
use crate::types::Ty;
use std::path::{Path, PathBuf};

/// What Roblox runs a script as.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Server,
    Client,
    /// What another script requires: it returns the `pub` functions and constants.
    Module,
    /// A program without Roblox, such as a test.
    Plain,
}

impl Kind {
    pub fn of(file: &Path) -> Kind {
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        match name.rsplit_once('.') {
            Some((_, "server")) => Kind::Server,
            Some((_, "client")) => Kind::Client,
            _ => Kind::Module,
        }
    }
}

pub struct Script {
    pub luau: String,
    /// Every file that went into it.
    pub files: Vec<PathBuf>,
    /// How many contracts and proofs were skipped.
    pub contracts: usize,
}

pub struct Failed {
    /// Messages, ready to show.
    pub errors: Vec<String>,
    pub files: Vec<PathBuf>,
}

struct Files {
    program: Program,
    base: PathBuf,
    read: Vec<PathBuf>,
    contracts: usize,
}

impl Files {
    fn show(&self, file: &Path) -> String {
        file.strip_prefix(&self.base).unwrap_or(file).to_string_lossy().replace('\\', "/")
    }

    /// Reads a file and the modules that it names. `at` is the `mod` that names it.
    fn load(&mut self, file: &Path, is_root: bool, at: Span) -> Result<Vec<Item>> {
        let name = self.show(file);
        let text = std::fs::read(file).map_err(|e| Diag::new(at, format!("can't read {name}: {e}")))?;
        let Ok(text) = String::from_utf8(text) else {
            return Err(Diag::new(at, format!("{name} isn't UTF-8 text")));
        };
        let is_rattle = file.extension().is_some_and(|e| e == "rt");
        let start = self.program.sources.add(name, &*text);
        self.read.push(file.into());
        let parsed = parser::parse(&text, start, is_rattle)?;
        self.contracts += parsed.contracts;
        let mut items = parsed.items;
        let folder = file.parent().unwrap_or(Path::new("")).to_path_buf();
        let stem = file.file_stem().unwrap_or_default();
        let folder = if is_root || stem == "mod" { folder } else { folder.join(stem) };
        self.load_modules(&mut items, &folder)?;
        Ok(items)
    }

    fn load_modules(&mut self, items: &mut [Item], folder: &Path) -> Result<()> {
        for item in items {
            let ItemKind::Mod(inner) = &mut item.kind else { continue };
            if let Some(items) = inner {
                self.load_modules(items, &folder.join(&*item.name))?;
                continue;
            }
            let found = module_file(folder, &item.name);
            let Some(file) = found else {
                let place = self.show(&folder.join(format!("{}.rs", item.name)));
                return Err(Diag::new(item.span, format!("the file of the module `{}` is missing", item.name))
                    .help(format!("create {place}")));
            };
            if self.read.contains(&file) {
                return Err(Diag::new(item.span, format!("the module `{}` is already loaded", item.name))
                    .help("name each file with `mod` once, and `use` it elsewhere"));
            }
            *inner = Some(self.load(&file, false, item.span)?);
        }
        Ok(())
    }
}

fn module_file(folder: &Path, name: &str) -> Option<PathBuf> {
    let places = [format!("{name}.rs"), format!("{name}/mod.rs"), format!("{name}.rt"), format!("{name}/mod.rt")];
    places.iter().map(|p| folder.join(p)).find(|p| p.is_file())
}

/// Compiles a script. Messages show paths from `base`. `shared` is the root of
/// the crate that every script can use.
pub fn compile(file: &Path, base: &Path, kind: Kind, shared: Option<&Path>) -> std::result::Result<Script, Failed> {
    let mut files =
        Files { program: Program::default(), base: base.into(), read: Vec::new(), contracts: 0 };
    let result = compile_with(&mut files, file, kind, shared);
    let Files { program, read, contracts, .. } = files;
    match result {
        Ok(luau) => Ok(Script { luau, files: read, contracts }),
        Err(errors) => {
            Err(Failed { errors: errors.iter().map(|d| program.sources.render(d)).collect(), files: read })
        }
    }
}

/// Adds the library's crates.
fn add_library(program: &mut Program, roblox: bool) -> Result<()> {
    let std = library::parse(program, "std.rs", library::STD)?;
    program.add_crate("std", std)?;
    if roblox {
        let items = library::parse(program, "roblox.rs", &library::roblox())?;
        program.add_crate("roblox", items)?;
    }
    Ok(())
}

fn compile_with(
    files: &mut Files,
    file: &Path,
    kind: Kind,
    shared: Option<&Path>,
) -> std::result::Result<String, Vec<Diag>> {
    let one = |d: Diag| vec![d];
    // The user's files are read first, to see whether they use Roblox at all.
    let shared_items = shared.map(|f| files.load(f, true, Span::NONE)).transpose().map_err(one)?;
    let items = files.load(file, true, Span::NONE).map_err(one)?;
    let roblox = files.program.sources.mentions("roblox");
    let program = &mut files.program;
    add_library(program, roblox).map_err(one)?;
    if let Some(items) = shared_items {
        program.add_crate("shared", items).map_err(one)?;
    }
    program.add_crate("main", items).map_err(one)?;

    let program = &files.program;
    let mut e = Emitter::new(program);
    let mut errors = Vec::new();
    for name in ["shared", "main"] {
        if program.has_crate(name) {
            errors.extend(e.check_crate(program.root(name)));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let root = program.root("main");
    let main = program.fns.iter().position(|f| f.module == root && f.parent == Parent::None && &*f.decl.name == "main");
    let shown = files.show(file);
    let mut run = String::new();
    match main {
        Some(id) => {
            let decl = &program.fns[id].decl;
            if !decl.params.is_empty() || !decl.generics.params.is_empty() {
                return Err(one(Diag::new(decl.span, "`main` takes no parameters")));
            }
            let name = e.instance(&FnRef { id, args: Vec::new() }, decl.span).map_err(one)?;
            run = main_call(&mut e, id, &name).map_err(one)?;
        }
        None if kind == Kind::Module => {}
        None => {
            return Err(one(Diag::new(Span::NONE, format!("{shown} has no `fn main()`"))
                .help("add `fn main() { .. }`: it runs when the script starts")));
        }
    }
    if kind == Kind::Module {
        let exports = exports(&mut e, root).map_err(one)?;
        if exports.is_empty() && main.is_none() {
            return Err(one(Diag::new(Span::NONE, format!("{shown} makes an empty ModuleScript")).help(
                "name it `.server.rs` or `.client.rs` to run it, give it `pub` functions, or use it from another file with `mod`",
            )));
        }
        run.push_str(&format!("return {{\n{exports}}}\n"));
    }
    if kind == Kind::Server
        && let Some((span, name)) = e.client_calls.first()
    {
        return Err(one(Diag::new(*span, format!("`{name}` only works on a client"))
            .help("move this to a `.client.rs` script; on the server, get players from `player_added()`")));
    }
    let header = format!("--!nonstrict\n-- {MARK} from {shown}. Change that file, not this one.\n");
    Ok(e.finish(&header, &run))
}

/// Every script that is written here starts with this, after its mode.
pub const MARK: &str = "Generated by RattleLuau";

/// The line that runs `main`, which may give an error back.
fn main_call(e: &mut Emitter, id: usize, name: &str) -> Result<String> {
    let program = e.prog();
    let output = program.sig(id)?.output.clone();
    let Ty::Adt(result, args) = &output else { return Ok(format!("{name}()\n")) };
    if &*program.adts[*result].name != "Result" {
        return Ok(format!("{name}()\n"));
    }
    let debug = FnRef { id: program.trait_fn("Debug", "fmt"), args: vec![args[1].clone()] };
    let show = e.fn_value(&debug, program.fns[id].decl.span)?;
    Ok(format!(
        "local result = {name}()\nif result.tag == \"Err\" then\n\terror(`Error: \\{{rt.show(result._0, {})}}`, 0)\nend\n",
        show.s
    ).replace("\\{", "{"))
}

/// What a ModuleScript returns: its root's `pub` functions, which check what they get, and constants.
fn exports(e: &mut Emitter, root: usize) -> Result<String> {
    let program = e.prog();
    let mut out = String::new();
    for id in 0..program.fns.len() {
        let def = &program.fns[id];
        if def.module != root || def.parent != Parent::None || !def.is_pub || &*def.decl.name == "main" {
            continue;
        }
        let name = &def.decl.name;
        let sig = program.sig(id)?;
        if !sig.params.is_empty() {
            return Err(Diag::new(def.decl.span, format!("`{name}` is generic, so Luau can't call it"))
                .help("write `pub(crate)` if only this script uses it"));
        }
        let mut params = Vec::new();
        let mut args = Vec::new();
        for (i, ty) in sig.inputs.iter().enumerate() {
            let ty = e.norm(ty)?;
            let (pat, _) = &def.decl.params[i];
            let param = match &pat.kind {
                crate::ast::PatKind::Bind { name, .. } => crate::emit::safe(name),
                crate::ast::PatKind::Path(p) => crate::emit::safe(&p.segs[0].name),
                _ => format!("a{}", i + 1),
            };
            let param = if params.contains(&param) || e.is_taken(&param) { format!("{param}_{}", i + 1) } else { param };
            e.check_data(&ty, To::Any, pat.span)
                .map_err(|d| Diag { help: Some(format!("{}; or write `pub(crate)` if only this script uses the function", d.help.unwrap_or_default())), ..d })?;
            args.push(format!("rt.arg({}, {param}, {})", crate::luau::quote(&param), e.reader(&ty)?));
            params.push(param);
        }
        let output = e.norm(&sig.output)?;
        let write = if output == Ty::Never || output.is_unit() {
            None
        } else {
            e.check_data(&output, To::Any, def.decl.span)?;
            e.writer(&output)?
        };
        let inner = e.instance(&FnRef { id, args: Vec::new() }, def.decl.span)?;
        let call = format!("{inner}({})", args.join(", "));
        let call = write.map_or(call.clone(), |w| format!("{w}({call})"));
        let call = if output.is_unit() { call } else { format!("return {call}") };
        let key = crate::emit::safe(name);
        out.push_str(&format!("\t{key} = function({})\n\t\t{call}\n\tend,\n", params.join(", ")));
    }
    for id in 0..program.consts.len() {
        let def = &program.consts[id];
        if def.module != root || def.parent != Parent::None || !def.is_pub {
            continue;
        }
        let ty = program.const_ty(id)?;
        let ty = e.norm(&ty)?;
        e.check_data(&ty, To::Any, def.span)?;
        let value = e.constant(&FnRef { id, args: Vec::new() }, def.span)?;
        let value = match e.writer(&ty)? {
            Some(write) => format!("{write}({})", value.s),
            None => value.s,
        };
        out.push_str(&format!("\t{} = {value},\n", crate::emit::safe(&def.name)));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solve::{Sel, Solver};
    use crate::types::{TraitRef, Ty};
    use std::rc::Rc;

    /// Checks all of the library, which scripts only do as far as they use it.
    #[test]
    fn the_library_is_sound() {
        let on_a_big_stack = std::thread::Builder::new().stack_size(1 << 28).spawn(|| {
            let mut program = Program::default();
            add_library(&mut program, true).unwrap_or_else(|d| panic!("{}", program.sources.render(&d)));
            let mut e = Emitter::new(&program);
            let mut errors = e.check_crate(program.root("std"));
            errors.extend(e.check_crate(program.root("roblox")));
            let shown: Vec<String> = errors.iter().take(20).map(|d| program.sources.render(d)).collect();
            assert!(errors.is_empty(), "{} errors:\n{}", errors.len(), shown.join("\n"));
            // Two impls for one type would make using it ambiguous.
            let mut solver = Solver::new(&program, &[]);
            for (id, adt) in program.adts.iter().enumerate().filter(|(_, adt)| adt.params.is_empty()) {
                for (tr, def) in program.traits.iter().enumerate().filter(|(_, tr)| tr.params.len() == 1) {
                    let of = TraitRef { id: tr, args: Rc::from([]) };
                    let found = solver.select(&Ty::Adt(id, Rc::from([])), &of, 0);
                    assert!(!matches!(found, Sel::Maybe), "several impls of {} for {}", def.name, adt.name);
                }
            }
        });
        on_a_big_stack.unwrap().join().unwrap();
    }
}
