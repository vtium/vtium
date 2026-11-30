//! The source tree as the check sees it: every `.rs` file under `crates/`
//! and `tools/`, the package each belongs to, the module each file is,
//! and the resolution of a path that ends in `words::NAME` to the
//! words.rs it names.
//!
//! References:
//! - ADR-1514 D4: a use resolves from the file's own position and its
//!   `use` lines, through `crate::words`, `super::words`, a crate's name
//!   or a module path.
//! - ADR-1514 D5, "Where a test is", and item 6: a test is held only to
//!   the words of the crates it can name, its own and those its crate
//!   depends on.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::scan::{self, Binding, Scan};

/// A module: the directory its crate root's `mod` declarations look in,
/// and its path of modules from there.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Module {
    pub root: PathBuf,
    pub path: Vec<String>,
}

impl Module {
    fn child(&self, name: &str) -> Module {
        let mut path = self.path.clone();
        path.push(name.to_owned());
        Module {
            root: self.root.clone(),
            path,
        }
    }

    fn parent(&self) -> Module {
        let mut path = self.path.clone();
        path.pop();
        Module {
            root: self.root.clone(),
            path,
        }
    }

    /// The file a module named `words` is in: `words.rs` in its parent's
    /// folder.
    fn words_file(&self) -> Option<PathBuf> {
        if self.path.last().map(String::as_str) != Some("words") {
            return None;
        }
        let mut file = self.root.clone();
        for seg in &self.path {
            file.push(seg);
        }
        file.set_extension("rs");
        Some(file)
    }
}

/// One source file.
pub struct File {
    /// The path from the tree's root, which the check's messages name.
    pub rel: PathBuf,
    /// The package it belongs to, by its name in Cargo.toml.
    pub package: Option<String>,
    /// The module the file is.
    pub module: Module,
    /// Whether its place in the tree makes it a test.
    pub test: bool,
    pub scan: Scan,
}

impl File {
    pub fn is_words(&self) -> bool {
        self.rel.file_name().is_some_and(|n| n == "words.rs")
    }
}

/// What one module declares that resolves a name: its `use` bindings,
/// its glob imports and its `mod` declarations.
#[derive(Default)]
struct Scope {
    names: BTreeMap<String, Vec<String>>,
    globs: Vec<Vec<String>>,
    children: BTreeSet<String>,
}

/// Every file of the tree, and what resolves its paths.
pub struct Tree {
    pub root: PathBuf,
    pub files: Vec<File>,
    /// Each package's name with `-` written `_`, as code names the crate,
    /// to its `src` folder.
    crates: BTreeMap<String, PathBuf>,
    /// Each package's name to its folder.
    pub packages: BTreeMap<String, PathBuf>,
    /// Each package's name to the packages its manifest names, as
    /// `[dependencies]` and as `[dev-dependencies]`.
    manifests: BTreeMap<String, Manifest>,
    scopes: BTreeMap<Module, Scope>,
    paths: BTreeSet<PathBuf>,
}

impl Tree {
    /// Reads every `.rs` file and `Cargo.toml` under `root`'s `crates/` and
    /// `tools/`, leaving out folders named `target` and hidden folders.
    pub fn read(root: &Path) -> Result<Tree, String> {
        let mut rs = Vec::new();
        let mut manifests = Vec::new();
        for top in ["crates", "tools"] {
            walk(&root.join(top), &mut rs, &mut manifests)?;
        }
        let mut packages = BTreeMap::new();
        let mut read = BTreeMap::new();
        for manifest in &manifests {
            let text = fs::read_to_string(manifest)
                .map_err(|e| format!("cannot read {}: {e}", manifest.display()))?;
            if let (Some(name), Some(dir)) = (package_name(&text), manifest.parent()) {
                packages.insert(name.clone(), dir.to_path_buf());
                read.insert(name, Manifest::read(&text));
            }
        }
        let crates = packages
            .iter()
            .map(|(name, dir)| (name.replace('-', "_"), dir.join("src")))
            .collect();
        let mut files = Vec::new();
        for path in rs {
            let src = fs::read_to_string(&path)
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            let (package, dir) = owner(&packages, &path);
            let place_test = dir.as_deref().is_some_and(|d| is_test_place(d, &path));
            let module = module_of(dir.as_deref(), &path);
            let scan = scan::scan(&src, place_test);
            let rel = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
            files.push(File {
                rel,
                package,
                module,
                test: place_test || scan.test_file,
                scan,
            });
        }
        let mut tree = Tree {
            root: root.to_path_buf(),
            paths: files.iter().map(|f| root.join(&f.rel)).collect(),
            files,
            crates,
            packages,
            manifests: read,
            scopes: BTreeMap::new(),
        };
        tree.build_scopes();
        tree.mark_test_modules();
        Ok(tree)
    }

    fn build_scopes(&mut self) {
        for file in &self.files {
            for u in &file.scan.uses {
                let scope = self
                    .scopes
                    .entry(inner(&file.module, &u.module))
                    .or_default();
                match &u.binding {
                    Binding::Name(name) => {
                        scope.names.insert(name.clone(), u.path.clone());
                    }
                    Binding::Glob => scope.globs.push(u.path.clone()),
                }
            }
            for m in &file.scan.mods {
                let scope = self
                    .scopes
                    .entry(inner(&file.module, &m.module))
                    .or_default();
                scope.children.insert(m.name.clone());
            }
        }
    }

    /// Makes a test of each file whose module, or a module above it, is
    /// declared under `#[cfg(test)]`, as `#[cfg(test)] mod checks;` makes
    /// `checks.rs` one.
    fn mark_test_modules(&mut self) {
        let mut test_modules = BTreeSet::new();
        for file in &self.files {
            for m in file.scan.mods.iter().filter(|m| m.test || file.test) {
                test_modules.insert(inner(&file.module, &m.module).child(&m.name));
            }
        }
        for file in &mut self.files {
            let mut module = file.module.clone();
            while !module.path.is_empty() {
                if test_modules.contains(&module) {
                    file.test = true;
                    for l in &mut file.scan.literals {
                        l.test = true;
                    }
                    for p in &mut file.scan.paths {
                        p.test = true;
                    }
                    break;
                }
                module = module.parent();
            }
        }
    }

    /// The packages whose words the code of `package`, tests included, can
    /// name: the package itself, the packages its `[dependencies]` and
    /// `[dev-dependencies]` name, and, through the tree, the packages that
    /// each of those names in its own `[dependencies]`. A name that no
    /// manifest of the tree has, such as a crate from crates.io, is left
    /// out.
    pub fn reach(&self, package: &str) -> BTreeSet<String> {
        let mut reach = BTreeSet::from([package.to_owned()]);
        let mut next: Vec<&String> = self
            .manifests
            .get(package)
            .map(|m| m.dependencies.iter().chain(&m.dev_dependencies).collect())
            .unwrap_or_default();
        while let Some(name) = next.pop() {
            let Some(manifest) = self.manifests.get(name) else {
                continue;
            };
            if reach.insert(name.clone()) {
                next.extend(&manifest.dependencies);
            }
        }
        reach
    }

    /// What the manifest of `package` names as its dependencies, for the
    /// unused-code check of tools/unused, which needs to know which
    /// packages can name which.
    pub fn manifest(&self, package: &str) -> Option<&Manifest> {
        self.manifests.get(package)
    }

    /// The words.rs that the path `prefix::words` names, from `module`.
    pub fn resolve_words(&self, module: &Module, prefix: &[String]) -> Option<PathBuf> {
        let mut path = prefix.to_vec();
        path.push("words".to_owned());
        let target = self.resolve_path(module, &path, 0)?;
        target.words_file().filter(|f| self.paths.contains(f))
    }

    fn resolve_path(&self, from: &Module, path: &[String], depth: u32) -> Option<Module> {
        if depth > 8 {
            return None;
        }
        let (first, rest) = path.split_first()?;
        let at = match first.as_str() {
            "crate" => Module {
                root: from.root.clone(),
                path: Vec::new(),
            },
            "self" => from.clone(),
            "super" => from.parent(),
            "::" => {
                let (name, rest) = rest.split_first()?;
                let root = self.crate_root(name)?;
                return self.walk_down(root, rest, depth);
            }
            name => self.resolve_name(from, name, depth + 1)?,
        };
        self.walk_down(at, rest, depth)
    }

    fn walk_down(&self, mut at: Module, rest: &[String], depth: u32) -> Option<Module> {
        for seg in rest {
            at = if seg == "super" {
                at.parent()
            } else {
                self.resolve_name(&at, seg, depth + 1)?
            };
        }
        Some(at)
    }

    /// The module that `name` means inside `module`: a `use` binding, a
    /// child module, a name a glob import brings in, or a crate. A `use`
    /// binding that names no module, such as a function brought in under
    /// its module's name by `pub use tool::tool;`, leaves the name to the
    /// child module, since Rust keeps modules and values apart.
    fn resolve_name(&self, module: &Module, name: &str, depth: u32) -> Option<Module> {
        if depth > 8 {
            return None;
        }
        let scope = self.scopes.get(module);
        if let Some(path) = scope.and_then(|s| s.names.get(name))
            && let Some(found) = self.resolve_path(module, path, depth + 1)
        {
            return Some(found);
        }
        let child = module.child(name);
        let declared = scope.is_some_and(|s| s.children.contains(name));
        if declared || self.has_file(&child) {
            return Some(child);
        }
        for glob in scope.map(|s| s.globs.as_slice()).unwrap_or_default() {
            if let Some(target) = self.resolve_path(module, glob, depth + 1) {
                if &target == module {
                    continue;
                }
                if let Some(found) = self.resolve_name(&target, name, depth + 1) {
                    return Some(found);
                }
            }
        }
        self.crate_root(name)
    }

    fn crate_root(&self, name: &str) -> Option<Module> {
        self.crates.get(name).map(|src| Module {
            root: src.clone(),
            path: Vec::new(),
        })
    }

    /// Whether a module has a file of its own, `NAME.rs` or `NAME/mod.rs`.
    fn has_file(&self, module: &Module) -> bool {
        let mut file = module.root.clone();
        for seg in &module.path {
            file.push(seg);
        }
        self.paths.contains(&file.with_extension("rs")) || self.paths.contains(&file.join("mod.rs"))
    }
}

/// The module that `inline`, a path of inline modules inside `file`'s
/// module, is.
pub fn inner(file: &Module, inline: &[String]) -> Module {
    let mut m = file.clone();
    m.path.extend(inline.iter().cloned());
    m
}

fn walk(dir: &Path, rs: &mut Vec<PathBuf>, manifests: &mut Vec<PathBuf>) -> Result<(), String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(());
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if name == "target" || name.starts_with('.') {
                continue;
            }
            walk(&path, rs, manifests)?;
        } else if name == "Cargo.toml" {
            manifests.push(path);
        } else if name.ends_with(".rs") {
            rs.push(path);
        }
    }
    Ok(())
}

/// What a manifest names as its package's dependencies, each by its
/// package name, a renamed one by its `package` key.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    /// `[dependencies]`, and `[target.….dependencies]`.
    pub dependencies: BTreeSet<String>,
    /// `[dev-dependencies]`, and `[target.….dev-dependencies]`.
    pub dev_dependencies: BTreeSet<String>,
}

impl Manifest {
    /// Reads the lines of a manifest that name dependencies: a key of a
    /// dependencies table, as `name = "1"`, `name.workspace = true` or
    /// `name = { path = "…", package = "real" }`, and a table of one
    /// dependency, as `[dependencies.name]` with an optional `package`
    /// line. It reads no more of TOML than those forms.
    fn read(manifest: &str) -> Manifest {
        #[derive(Clone, Copy, PartialEq)]
        enum Kind {
            Normal,
            Dev,
        }
        let mut out = Manifest::default();
        // The table the line is in: its kind, and the dependency it is
        // the table of, for the `[dependencies.name]` form.
        let mut table: Option<(Kind, Option<String>)> = None;
        fn set(out: &mut Manifest, kind: Kind) -> &mut BTreeSet<String> {
            match kind {
                Kind::Normal => &mut out.dependencies,
                Kind::Dev => &mut out.dev_dependencies,
            }
        }
        for line in manifest.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            if let Some(header) = line.strip_prefix('[') {
                let header = header.trim_end_matches(']').trim();
                let header = header.strip_prefix("target.").map_or(header, |rest| {
                    // `target.'cfg(…)'.dependencies`: what follows the
                    // quoted or bare target.
                    let rest = match rest.strip_prefix('\'') {
                        Some(q) => q.split_once('\'').map_or("", |(_, r)| r),
                        None => rest.split_once('.').map_or("", |(_, r)| r),
                    };
                    rest.trim_start_matches('.')
                });
                let (head, one) = match header.split_once('.') {
                    Some((head, one)) => (head, Some(one.trim_matches('"').to_owned())),
                    None => (header, None),
                };
                table = match head {
                    "dependencies" => Some((Kind::Normal, one)),
                    "dev-dependencies" => Some((Kind::Dev, one)),
                    _ => None,
                };
                if let Some((kind, Some(name))) = &table {
                    set(&mut out, *kind).insert(name.clone());
                }
                continue;
            }
            let Some((kind, one)) = &table else {
                continue;
            };
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let as_package = renamed(value);
            match one {
                // A `package` line in a dependency's own table renames it.
                Some(name) if key == "package" => {
                    let real = value.trim().trim_matches('"').to_owned();
                    let names = set(&mut out, *kind);
                    names.remove(name);
                    names.insert(real);
                }
                Some(_) => {}
                None => {
                    let name = key.split('.').next().unwrap_or(key).trim_matches('"');
                    if !name.is_empty() {
                        set(&mut out, *kind).insert(as_package.unwrap_or_else(|| name.to_owned()));
                    }
                }
            }
        }
        out
    }
}

/// The `package` key of an inline table, as in `{ path = "…", package =
/// "real" }`.
fn renamed(value: &str) -> Option<String> {
    let inline = value.trim().strip_prefix('{')?;
    inline.split(',').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k.trim() == "package").then(|| {
            v.trim()
                .trim_end_matches('}')
                .trim()
                .trim_matches('"')
                .to_owned()
        })
    })
}

/// The `name` of a manifest's `[package]` table.
fn package_name(manifest: &str) -> Option<String> {
    let mut in_package = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package && let Some(value) = line.strip_prefix("name") {
            let value = value.trim_start().strip_prefix('=')?.trim();
            return Some(value.trim_matches('"').to_owned());
        }
    }
    None
}

/// The package a file belongs to: the one whose folder is the deepest
/// that holds it.
fn owner(packages: &BTreeMap<String, PathBuf>, path: &Path) -> (Option<String>, Option<PathBuf>) {
    packages
        .iter()
        .filter(|(_, dir)| path.starts_with(dir))
        .max_by_key(|(_, dir)| dir.components().count())
        .map_or((None, None), |(name, dir)| {
            (Some(name.clone()), Some(dir.clone()))
        })
}

/// Whether a file's place in its package makes it a test: under the
/// package's `tests/`, `benches/`, `examples/` or `fuzz/` folder, or named
/// `tests.rs` or `*_tests.rs`.
fn is_test_place(package: &Path, path: &Path) -> bool {
    let first = path
        .strip_prefix(package)
        .ok()
        .and_then(|rel| rel.components().next())
        .and_then(|c| c.as_os_str().to_str())
        .unwrap_or("");
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    matches!(first, "tests" | "benches" | "examples" | "fuzz")
        || name == "tests.rs"
        || name.ends_with("_tests.rs")
}

/// The module a file is. A crate root, such as `src/lib.rs`, `src/main.rs`,
/// `src/bin/NAME.rs` or a file directly under `tests/`, is the root module
/// of its folder, and any other file is a module path from the nearest
/// such folder: `src/edit/words.rs` is `edit::words`, and
/// `src/edit/mod.rs` is `edit`.
fn module_of(package: Option<&Path>, path: &Path) -> Module {
    let dir = path.parent().unwrap_or(Path::new(""));
    let Some(package) = package else {
        return Module {
            root: dir.to_path_buf(),
            path: Vec::new(),
        };
    };
    let rel: Vec<String> = path
        .strip_prefix(package)
        .unwrap_or(path)
        .components()
        .filter_map(|c| c.as_os_str().to_str().map(str::to_owned))
        .collect();
    let (root_len, is_root) = match rel
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["src", "lib.rs" | "main.rs"] => (1, true),
        ["src", "bin", _] => (2, true),
        ["src", "bin", _, "main.rs"] => (3, true),
        ["src", "bin", ..] => (3, false),
        ["src", ..] => (1, false),
        [_, _] => (1, true),
        [_, _, "main.rs"] => (2, true),
        [_, ..] => (1, false),
        [] => (0, true),
    };
    let mut root = package.to_path_buf();
    for seg in rel.iter().take(root_len) {
        root.push(seg);
    }
    if is_root || rel.len() <= root_len {
        return Module {
            root,
            path: Vec::new(),
        };
    }
    let mut segs: Vec<String> = rel.iter().skip(root_len).cloned().collect();
    if let Some(last) = segs.last_mut() {
        *last = last.trim_end_matches(".rs").to_owned();
    }
    if segs.last().map(String::as_str) == Some("mod") {
        segs.pop();
    }
    Module { root, path: segs }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(root: &str, path: &[&str]) -> Module {
        Module {
            root: PathBuf::from(root),
            path: path.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn a_file_s_module_follows_its_place() {
        let p = Path::new("/w/crates/c");
        let of = |f: &str| module_of(Some(p), &p.join(f));
        assert_eq!(of("src/lib.rs"), m("/w/crates/c/src", &[]));
        assert_eq!(of("src/words.rs"), m("/w/crates/c/src", &["words"]));
        assert_eq!(
            of("src/edit/words.rs"),
            m("/w/crates/c/src", &["edit", "words"])
        );
        assert_eq!(of("src/edit/mod.rs"), m("/w/crates/c/src", &["edit"]));
        assert_eq!(of("src/bin/x.rs"), m("/w/crates/c/src/bin", &[]));
        assert_eq!(of("tests/drive.rs"), m("/w/crates/c/tests", &[]));
        assert_eq!(
            of("tests/common/mod.rs"),
            m("/w/crates/c/tests", &["common"])
        );
    }

    #[test]
    fn a_test_place_is_a_test_folder_or_a_tests_file() {
        let p = Path::new("/w/crates/c");
        for f in [
            "tests/a.rs",
            "benches/b.rs",
            "examples/e.rs",
            "fuzz/fuzz_targets/f.rs",
            "src/tests.rs",
            "src/x/screen_tests.rs",
        ] {
            assert!(is_test_place(p, &p.join(f)), "{f}");
        }
        for f in ["src/lib.rs", "src/testsuite.rs", "src/tests/x.rs"] {
            assert!(!is_test_place(p, &p.join(f)), "{f}");
        }
    }

    #[test]
    fn a_manifest_s_package_name() {
        let text = "[package]\nname = \"vtium-x\"\n[dependencies]\nname = \"no\"\n";
        assert_eq!(package_name(text).as_deref(), Some("vtium-x"));
        assert_eq!(package_name("[workspace]\nmembers = []\n"), None);
    }

    #[test]
    fn a_manifest_s_dependencies() {
        let text = r#"[package]
name = "vtium-x"

[dependencies]
# A comment = with an equals sign.
vtium-a.workspace = true
vtium-b = { workspace = true, features = ["f"] } # the b crate
short = { path = "../vtium-c", package = "vtium-c" }
ratatui-core = { version = "=0.1.2", default-features = false }

[dependencies.vtium-d]
path = "../vtium-d"

[dependencies.alias]
package = "vtium-e"

[target.'cfg(any(target_arch = "x86_64", target_arch = "arm"))'.dependencies]
vtium-f.workspace = true

[build-dependencies]
vtium-build.workspace = true

[dev-dependencies]
vtium-g = { workspace = true, features = ["fixture"] }

[target.x86_64-unknown-linux-gnu.dev-dependencies]
vtium-h = "1"

[features]
vtium-not = []
"#;
        let set = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
        assert_eq!(
            Manifest::read(text),
            Manifest {
                dependencies: set(&[
                    "vtium-a",
                    "vtium-b",
                    "vtium-c",
                    "ratatui-core",
                    "vtium-d",
                    "vtium-e",
                    "vtium-f",
                ]),
                dev_dependencies: set(&["vtium-g", "vtium-h"]),
            }
        );
    }
}
