//! The check itself: which items it holds to the rule, which mentions
//! count as a use of each, and the findings, from the source tree that
//! the words check reads.
//!
//! References:
//! - ADR-1515 D1: the check, its two kinds of finding and its form.
//! - ADR-1515 D2: what counts as a use, from where, and how the check
//!   errs toward calling an item used.
//! - ADR-1515 D3 and D4: what is never dead, and the exemption table.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use vtium_strings::scan::Binding;
use vtium_strings::tree::{File, Module, Tree, inner};

use crate::items::{self, Context, Def, FileItems, Mention};

/// Where the exemption table lives, from the tree's root.
pub const EXEMPT: &str = "tools/unused/exempt.tsv";

/// One finding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub path: PathBuf,
    pub line: u32,
    /// The item's kind, such as `fn` or `method`, `allow(dead_code)`,
    /// or `stale exemption`.
    pub kind: String,
    pub name: String,
    /// The package the file belongs to.
    pub package: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}: {}: {}",
            self.path.display(),
            self.line,
            self.kind,
            self.name
        )
    }
}

/// What a run found, and how much it read.
#[derive(Debug, Default)]
pub struct Report {
    pub findings: Vec<Finding>,
    /// The library crates whose items the check holds to the rule.
    pub libraries: Vec<String>,
    /// How many `pub` items it held to the rule.
    pub items: usize,
    pub files_read: usize,
}

/// One row of the exemption table.
#[derive(Clone, Debug)]
pub struct Exemption {
    pub line: u32,
    pub path: PathBuf,
    /// The item's name as a finding gives it, such as `Type::method` or,
    /// for an opt-out of the dead-code lint, `struct Bound`, or `*` for
    /// every finding of the file.
    pub name: String,
    pub reason: String,
}

/// Reads the exemption table: a header line `path`, `name`, `reason`,
/// then one row a line, tab-separated, with lines that start with `#` and
/// blank lines left out. A row without a reason is an error.
pub fn read_exemptions(text: &str) -> Result<Vec<Exemption>, String> {
    let mut out = Vec::new();
    let mut header = false;
    for (n, line) in text.lines().enumerate() {
        let n = n as u32 + 1;
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').map(str::trim).collect();
        if !header {
            if cols != ["path", "name", "reason"] {
                return Err(format!(
                    "line {n}: the header reads `path`, `name`, `reason`, tab-separated"
                ));
            }
            header = true;
            continue;
        }
        match cols.as_slice() {
            [path, name, reason] if !path.is_empty() && !name.is_empty() && !reason.is_empty() => {
                out.push(Exemption {
                    line: n,
                    path: PathBuf::from(path),
                    name: (*name).to_owned(),
                    reason: (*reason).to_owned(),
                });
            }
            _ => {
                return Err(format!(
                    "line {n}: a row is a path, a name and the reason it is exempt, tab-separated"
                ));
            }
        }
    }
    Ok(out)
}

/// Runs the check on the tree at `root`.
pub fn check(root: &Path) -> Result<Report, String> {
    let exempt_path = root.join(EXEMPT);
    let exemptions = match fs::read_to_string(&exempt_path) {
        Ok(text) => read_exemptions(&text).map_err(|e| format!("{EXEMPT}: {e}"))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(format!("cannot read {EXEMPT}: {e}")),
    };
    let tree = Tree::read(root)?;
    let packages = Packages::new(root, &tree);
    let mut read = Vec::with_capacity(tree.files.len());
    for file in &tree.files {
        let src = fs::read_to_string(root.join(&file.rel))
            .map_err(|e| format!("cannot read {}: {e}", file.rel.display()))?;
        let whole_test = file.test || packages.is_fuzz(file.package.as_deref());
        let build_script = file.rel.file_name().is_some_and(|n| n == "build.rs");
        read.push(items::read(
            &src,
            &file.scan.test_spans,
            whole_test,
            build_script,
        ));
    }
    let uses = Uses::new(&tree, &read, &packages);

    let mut report = Report {
        libraries: packages.libraries.keys().cloned().collect(),
        files_read: tree.files.len(),
        ..Report::default()
    };
    let mut used_rows = BTreeSet::new();
    for (package, files) in &packages.libraries {
        for &fi in files {
            let file = &tree.files[fi];
            if file.test || file.scan.generated {
                continue;
            }
            for def in read[fi].defs.iter().filter(|d| held(d)) {
                report.items += 1;
                let name = def.full_name();
                // a used item needs no row, so a row for it stays unused
                // and shows as stale (ADR-1515 D4)
                if uses.used(package, fi, def) {
                    continue;
                }
                let row = exemptions
                    .iter()
                    .position(|e| e.path == file.rel && (e.name == name || e.name == "*"));
                if let Some(row) = row {
                    used_rows.insert(row);
                    continue;
                }
                report.findings.push(Finding {
                    path: file.rel.clone(),
                    line: def.line,
                    kind: def.kind.name().to_owned(),
                    name,
                    package: package.clone(),
                });
            }
        }
    }
    for (fi, file) in tree.files.iter().enumerate() {
        let Some(package) = file.package.as_deref() else {
            continue;
        };
        if packages.own_workspace.contains(package) {
            continue;
        }
        for d in read[fi].dead_code.iter().filter(|d| !d.test) {
            let row = exemptions
                .iter()
                .position(|e| e.path == file.rel && (e.name == d.target || e.name == "*"));
            if let Some(row) = row {
                used_rows.insert(row);
                continue;
            }
            report.findings.push(Finding {
                path: file.rel.clone(),
                line: d.line,
                kind: format!("{}(dead_code)", d.lint),
                name: d.target.clone(),
                package: package.to_owned(),
            });
        }
    }
    for (row, e) in exemptions.iter().enumerate() {
        if !used_rows.contains(&row) {
            report.findings.push(Finding {
                path: PathBuf::from(EXEMPT),
                line: e.line,
                kind: "stale exemption".to_owned(),
                name: format!("{} in {}", e.name, e.path.display()),
                package: "vtium-unused".to_owned(),
            });
        }
    }
    report
        .findings
        .sort_by(|a, b| (&a.path, a.line, &a.name).cmp(&(&b.path, b.line, &b.name)));
    Ok(report)
}

/// Whether the check holds an item to the rule: bare `pub`, outside
/// tests, not exported to code outside Rust, and not a `main`.
fn held(def: &Def) -> bool {
    def.public && !def.test && !def.exported && def.name != "main"
}

/// What the check knows of the tree's packages.
struct Packages {
    /// Each library crate of the workspace, with the files its `lib.rs`
    /// reaches through `mod` declarations.
    libraries: BTreeMap<String, Vec<usize>>,
    /// Each package with the packages its code can name: itself, and
    /// those its `[dependencies]` reach.
    names: BTreeMap<String, BTreeSet<String>>,
    /// Each package with the packages its tests can name: those its code
    /// can name, and those its `[dev-dependencies]` reach.
    test_names: BTreeMap<String, BTreeSet<String>>,
    /// The packages that only tests use: some manifest names each under
    /// `[dev-dependencies]`, and none under `[dependencies]`.
    test_support: BTreeSet<String>,
    /// The fuzz packages, whose code is a test.
    fuzz: BTreeSet<String>,
    /// The packages with a `[workspace]` table of their own, outside
    /// vtium's workspace.
    own_workspace: BTreeSet<String>,
}

impl Packages {
    fn new(root: &Path, tree: &Tree) -> Packages {
        let mut fuzz = BTreeSet::new();
        let mut own_workspace = BTreeSet::new();
        for (name, dir) in &tree.packages {
            if dir.components().any(|c| c.as_os_str() == "fuzz") {
                fuzz.insert(name.clone());
            }
            let manifest = fs::read_to_string(dir.join("Cargo.toml")).unwrap_or_default();
            if manifest.lines().any(|l| l.trim() == "[workspace]") {
                own_workspace.insert(name.clone());
            }
        }
        // The packages that `first`, and then the `[dependencies]` of each
        // package reached, name.
        let reach = |package: &String, first: &[&BTreeSet<String>]| {
            let mut reach = BTreeSet::from([package.clone()]);
            let mut next: Vec<String> = first.iter().flat_map(|s| s.iter().cloned()).collect();
            while let Some(p) = next.pop() {
                if !tree.packages.contains_key(&p) || !reach.insert(p.clone()) {
                    continue;
                }
                next.extend(
                    tree.manifest(&p)
                        .into_iter()
                        .flat_map(|m| m.dependencies.iter().cloned()),
                );
            }
            reach
        };
        let empty = BTreeSet::new();
        let mut names = BTreeMap::new();
        let mut test_names = BTreeMap::new();
        for package in tree.packages.keys() {
            let m = tree.manifest(package);
            let normal = m.map_or(&empty, |m| &m.dependencies);
            let dev = m.map_or(&empty, |m| &m.dev_dependencies);
            names.insert(package.clone(), reach(package, &[normal]));
            test_names.insert(package.clone(), reach(package, &[normal, dev]));
        }
        let mut normal = BTreeSet::new();
        let mut dev = BTreeSet::new();
        for package in tree.packages.keys().filter(|p| !fuzz.contains(*p)) {
            if let Some(m) = tree.manifest(package) {
                normal.extend(m.dependencies.iter().cloned());
                dev.extend(m.dev_dependencies.iter().cloned());
            }
        }
        let test_support = dev.difference(&normal).cloned().collect();
        let mut libraries = BTreeMap::new();
        for (name, dir) in &tree.packages {
            if fuzz.contains(name) || own_workspace.contains(name) {
                continue;
            }
            let lib = dir.join("src/lib.rs");
            let Some(at) = tree.files.iter().position(|f| root.join(&f.rel) == lib) else {
                continue;
            };
            libraries.insert(name.clone(), library_files(tree, &dir.join("src"), at));
        }
        Packages {
            libraries,
            names,
            test_names,
            test_support,
            fuzz,
            own_workspace,
        }
    }

    fn is_fuzz(&self, package: Option<&str>) -> bool {
        package.is_some_and(|p| self.fuzz.contains(p))
    }

    /// Whether code of `from`, or its tests with `test`, can name an item
    /// of `of`.
    fn can_name(&self, from: &str, of: &str, test: bool) -> bool {
        let names = if test { &self.test_names } else { &self.names };
        names.get(from).is_some_and(|n| n.contains(of))
    }
}

/// The files of a library: every file under its package's `src/` but
/// those of its binaries, which are `main.rs`, the files under `src/bin/`,
/// and each file a `mod NAME;` declaration reaches from a `main.rs` and
/// not from `lib.rs`. A binary's files are left to rustc's own lint. A
/// file that `#[path]` places, which the walk of `mod` declarations does
/// not find, stays with the library.
fn library_files(tree: &Tree, src: &Path, lib: usize) -> Vec<usize> {
    let mut by_module: BTreeMap<&Module, Vec<usize>> = BTreeMap::new();
    for (i, f) in tree.files.iter().enumerate() {
        if !f.module.path.is_empty() {
            by_module.entry(&f.module).or_default().push(i);
        }
    }
    let reached = |start: usize| {
        let mut seen = BTreeSet::from([start]);
        let mut next = vec![start];
        while let Some(i) = next.pop() {
            let file: &File = &tree.files[i];
            for m in &file.scan.mods {
                let mut child = inner(&file.module, &m.module);
                child.path.push(m.name.clone());
                for &c in by_module.get(&child).into_iter().flatten() {
                    if seen.insert(c) {
                        next.push(c);
                    }
                }
            }
        }
        seen
    };
    let from_lib = reached(lib);
    let main = tree.root.join(src).join("main.rs");
    let from_main = tree
        .files
        .iter()
        .position(|f| tree.root.join(&f.rel) == main)
        .map(reached)
        .unwrap_or_default();
    let bin = tree.root.join(src).join("bin");
    (0..tree.files.len())
        .filter(|&i| {
            let path = tree.root.join(&tree.files[i].rel);
            path.starts_with(tree.root.join(src))
                && !path.starts_with(&bin)
                && (from_lib.contains(&i) || !from_main.contains(&i))
        })
        .collect()
}

/// Every mention in the tree, by name, and what resolves a mention to the
/// items it may mean.
struct Uses<'a> {
    tree: &'a Tree,
    read: &'a [FileItems],
    packages: &'a Packages,
    /// Each name to the mentions of it, as a file and an index into its
    /// mentions.
    mentions: BTreeMap<&'a str, Vec<(usize, usize)>>,
    /// Each name to the names a `use … as` binds to it, with the package
    /// whose code binds them.
    aliases: BTreeMap<String, Vec<(String, String)>>,
    /// The names of the structs, enums, unions and traits of the tree
    /// that no type alias also has: a path that starts with one of them
    /// names that type's items.
    types: BTreeSet<&'a str>,
    /// Inherent items by package, type, and name. The value says whether
    /// any definition takes a receiver. Otherwise a call through `self.`
    /// can reach another type's method through `Deref`.
    inherent: BTreeMap<(&'a str, &'a str, &'a str), bool>,
}

impl<'a> Uses<'a> {
    fn new(tree: &'a Tree, read: &'a [FileItems], packages: &'a Packages) -> Uses<'a> {
        let mut mentions: BTreeMap<&str, Vec<(usize, usize)>> = BTreeMap::new();
        let mut inherent = BTreeMap::new();
        for (fi, items) in read.iter().enumerate() {
            if let Some(package) = tree.files[fi].package.as_deref() {
                for def in &items.defs {
                    if !def.test
                        && let Some(owner) = def.owner.as_deref()
                    {
                        *inherent
                            .entry((package, owner, def.name.as_str()))
                            .or_default() |= def.has_receiver;
                    }
                }
            }
            for (mi, m) in items.mentions.iter().enumerate() {
                mentions.entry(m.name.as_str()).or_default().push((fi, mi));
            }
        }
        let mut aliases: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for file in &tree.files {
            let Some(package) = &file.package else {
                continue;
            };
            for u in &file.scan.uses {
                if let (Binding::Name(alias), Some(original)) = (&u.binding, u.path.last())
                    && alias != original
                {
                    aliases
                        .entry(original.clone())
                        .or_default()
                        .push((alias.clone(), package.clone()));
                }
            }
        }
        let defs = || read.iter().flat_map(|r| &r.defs);
        let type_aliases: BTreeSet<&str> = defs()
            .filter(|d| d.kind == items::ItemKind::Type)
            .map(|d| d.name.as_str())
            .collect();
        let types = defs()
            .filter(|d| d.kind.is_type() && !type_aliases.contains(d.name.as_str()))
            .map(|d| d.name.as_str())
            .collect();
        Uses {
            tree,
            read,
            packages,
            mentions,
            aliases,
            types,
            inherent,
        }
    }

    /// Whether code outside tests, in a package that can name `package`,
    /// mentions `def` of file `fi` in a way that may mean it.
    fn used(&self, package: &str, fi: usize, def: &Def) -> bool {
        let test_support = self.packages.test_support.contains(package);
        let mut names = vec![def.name.clone()];
        for (alias, by) in self.aliases.get(&def.name).into_iter().flatten() {
            if self.packages.can_name(by, package, test_support) {
                names.push(alias.clone());
            }
        }
        names.iter().any(|name| {
            self.mentions
                .get(name.as_str())
                .into_iter()
                .flatten()
                .any(|&(mf, mi)| {
                    let m = &self.read[mf].mentions[mi];
                    let Some(from) = self.tree.files[mf].package.as_deref() else {
                        return false;
                    };
                    if (m.test && !test_support)
                        || !self.packages.can_name(from, package, m.test)
                        || (mf == fi && m.at >= def.span.0 && m.at < def.span.1)
                    {
                        return false;
                    }
                    self.may_mean(from, m, package, def)
                })
        })
    }

    /// Whether a mention in `from` may mean `package`'s `def`. A free item is named
    /// bare or after a path, and a method or an impl block's constant after
    /// a `.` or after a path that starts with its type, `Self`, or a name
    /// that is no other type of the tree. Where the check cannot tell, it
    /// counts the mention.
    fn may_mean(&self, from: &str, m: &Mention, package: &str, def: &Def) -> bool {
        match (&def.owner, &m.context) {
            (None, Context::Dot | Context::OnSelf { .. }) => false,
            (None, _) => true,
            (Some(_), Context::Bare) => false,
            (Some(_), Context::Dot) => true,
            (Some(owner), Context::OnSelf { owner: ty, dot }) => {
                (from == package && owner == ty)
                    || self
                        .inherent
                        .get(&(from, ty, &m.name))
                        .is_none_or(|&has_receiver| *dot && !has_receiver)
            }
            (Some(owner), Context::Path(q)) => {
                q == owner
                    || q == "Self"
                    || q.is_empty()
                    || !self.types.contains(q.as_str())
                    || self
                        .aliases
                        .get(owner)
                        .is_some_and(|a| a.iter().any(|(alias, _)| alias == q))
            }
        }
    }
}
