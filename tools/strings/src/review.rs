//! The strings review, `make strings-review`: a page that lists every
//! words item of the crates `tools/strings/crates.tsv` lists, so that a
//! person can find a text and the place in the source that holds it. The
//! page shows each item's text, its doc comment, its file and line, the
//! code that shows it, and a line of a snapshot where the text appears.
//! The page is for finding a text, and a person edits the words.rs in an
//! editor.
//!
//! The collector reads the tree with the same lexer and path resolution as
//! the words check, so it builds no crate, and it reads the snapshots under
//! each crate's `tests/` folder as plain text.
//!
//! References:
//! - ADR-1514 D1 and D2: where the words live, and what an item looks
//!   like.
//! - ADR-1514 D4: the lexer of the tool's own, which this reuses.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use crate::check::Cover;
use crate::lex::{self, Kind};
use crate::scan::{ItemKind, PassedOver};
use crate::tree::{File, Tree, inner};

mod snapshots;

use snapshots::Snapshots;

/// The page's HTML, with `/*DATA*/null` where the items go.
const TEMPLATE: &str = include_str!("../review.html");

/// Where the template takes the data.
const SLOT: &str = "/*DATA*/null";

/// Every words item of the covered crates, and the checkout they come
/// from.
#[derive(Debug)]
pub struct Review {
    /// The checkout's folder, which the page's `file://` links start from.
    pub root: PathBuf,
    /// The crates `crates.tsv` lists, in its order.
    pub crates: Vec<String>,
    /// How many words.rs files the items come from.
    pub words_files: usize,
    /// The items, by crate, then by words.rs, then by line.
    pub items: Vec<WordsItem>,
}

/// One words item: a constant, a static or a function of a words.rs.
#[derive(Debug)]
pub struct WordsItem {
    /// Its full path, as `vtium_config_tab_looks::forms::words::NAME`.
    pub id: String,
    pub name: String,
    /// Its package's name, as `vtium-config-tab-looks`.
    pub package: String,
    /// The short label of its words.rs, as `tab-looks › forms`.
    pub group: String,
    /// Its words.rs, from the checkout's root.
    pub file: String,
    pub line: u32,
    pub kind: ItemKind,
    /// A function's parameters by name, `self` left out.
    pub params: Vec<String>,
    /// Its texts in the order the source writes them: one for a constant,
    /// and each literal of a function's body, a format template with its
    /// `{name}` parts as the source writes them.
    pub texts: Vec<String>,
    /// Where each of its texts is in its words.rs, in the order of
    /// `texts`.
    pub sources: Vec<TextSource>,
    /// Its doc comment, its lines joined by spaces.
    pub doc: String,
    /// The code outside tests that names it, one entry for each function.
    pub shown_by: Vec<Place>,
    /// A line of a snapshot that shows its text, where one does.
    pub snapshot: Option<Place>,
}

/// Where a text of a words item is in its words.rs: the line of its
/// literal, and the byte range of each literal that holds it. A function
/// that writes the same literal twice in a row has one text with two
/// ranges, and `vtium-strings import` rewrites both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextSource {
    pub line: u32,
    pub spans: Vec<(usize, usize)>,
}

/// A line of a file, and what to call it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// For code, a label from its module path and its function, as
    /// `tab-looks › forms › draw`; for a snapshot, the line itself.
    pub label: String,
    pub file: String,
    pub line: u32,
}

/// Reads the tree at `root`, which holds `crates/`, `tools/` and
/// `tools/strings/crates.tsv`, and collects every words item of the
/// crates that `crates.tsv` lists.
pub fn collect(root: &Path) -> Result<Review, String> {
    let cover = Cover::read(&root.join("tools/strings/crates.tsv"))?;
    let tree = Tree::read(root)?;
    cover.check_against(&tree)?;
    let crates = cover.crates.clone();
    let order: BTreeMap<&str, usize> = crates
        .iter()
        .enumerate()
        .map(|(i, c)| (c.as_str(), i))
        .collect();
    let shown_by = shown_by(&tree);
    let snapshots = Snapshots::read(root);
    let mut words_files = 0;
    let mut items = Vec::new();
    for file in tree
        .files
        .iter()
        .filter(|f| f.is_words() && !f.test && cover.covers(&tree, f))
    {
        words_files += 1;
        let src = fs::read_to_string(root.join(&file.rel))
            .map_err(|e| format!("cannot read {}: {e}", file.rel.display()))?;
        let full = root.join(&file.rel);
        let within_file = within_file(&src, file);
        for (index, item) in file.scan.items.iter().enumerate() {
            if item.test {
                continue;
            }
            let (texts, sources) = texts(file, index).into_iter().unzip();
            let mut found = WordsItem {
                id: id(file, &item.name),
                name: item.name.clone(),
                package: file.package.clone().unwrap_or_default(),
                group: group(file),
                file: slashed(&file.rel),
                line: item.line,
                kind: item.kind,
                params: if item.kind == ItemKind::Fn {
                    params(&src, item.line, &item.name)
                } else {
                    Vec::new()
                },
                doc: doc(&src, item.line),
                shown_by: shown_by
                    .get(&(full.clone(), item.name.clone()))
                    .into_iter()
                    .chain(within_file.get(&item.name))
                    .flatten()
                    .cloned()
                    .collect(),
                snapshot: None,
                texts,
                sources,
            };
            found.snapshot = snapshots.find(&found.texts);
            items.push(found);
        }
    }
    items.sort_by(|a, b| {
        let key = |i: &WordsItem| {
            (
                order.get(i.package.as_str()).copied().unwrap_or(usize::MAX),
                // the crate's own words.rs first, then its folders'
                i.file.matches('/').count(),
                i.file.clone(),
                i.line,
            )
        };
        key(a).cmp(&key(b))
    });
    Ok(Review {
        root: root.to_path_buf(),
        crates,
        words_files,
        items,
    })
}

/// The page: the template with the review's items as JSON in its script.
pub fn page(review: &Review) -> String {
    let mut data = String::from("{\"root\":");
    json_str(&mut data, &slashed(&review.root));
    data.push_str(",\"crates\":[");
    for (i, c) in review.crates.iter().enumerate() {
        if i > 0 {
            data.push(',');
        }
        json_str(&mut data, c);
    }
    data.push_str("],\"items\":[");
    for (i, item) in review.items.iter().enumerate() {
        if i > 0 {
            data.push_str(",\n");
        }
        item_json(&mut data, item);
    }
    data.push_str("]}");
    TEMPLATE.replacen(SLOT, &data, 1)
}

fn item_json(out: &mut String, item: &WordsItem) {
    let field = |out: &mut String, name: &str, value: &str| {
        let _ = write!(out, ",\"{name}\":");
        json_str(out, value);
    };
    out.push_str("{\"id\":");
    json_str(out, &item.id);
    field(out, "name", &item.name);
    field(out, "crate", &item.package);
    field(out, "group", &item.group);
    field(out, "file", &item.file);
    let _ = write!(out, ",\"line\":{}", item.line);
    let kind = match item.kind {
        ItemKind::Const => "const",
        ItemKind::Static => "static",
        ItemKind::Fn => "fn",
    };
    field(out, "kind", kind);
    out.push_str(",\"params\":");
    json_list(out, &item.params);
    out.push_str(",\"texts\":");
    json_list(out, &item.texts);
    field(out, "doc", &item.doc);
    out.push_str(",\"shown_by\":[");
    for (i, p) in item.shown_by.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        place_json(out, p);
    }
    out.push_str("],\"snapshot\":");
    match &item.snapshot {
        Some(p) => place_json(out, p),
        None => out.push_str("null"),
    }
    out.push('}');
}

fn place_json(out: &mut String, p: &Place) {
    out.push_str("{\"label\":");
    json_str(out, &p.label);
    out.push_str(",\"file\":");
    json_str(out, &p.file);
    let _ = write!(out, ",\"line\":{}}}", p.line);
}

fn json_list(out: &mut String, values: &[String]) {
    out.push('[');
    for (i, v) in values.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        json_str(out, v);
    }
    out.push(']');
}

/// Writes `s` as a JSON string that is also safe inside an HTML `<script>`:
/// `<`, `>` and `&` are written as `\u` escapes, so a text that holds
/// `</script>` or `<!--` cannot end or change the script.
fn json_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' | '>' | '&' | '\u{2028}' | '\u{2029}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// A path with `/` between its parts, as the page shows it.
fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// An item's full path: its crate as code names it, its module path, and
/// its name.
fn id(file: &File, name: &str) -> String {
    let mut parts = vec![file.package.clone().unwrap_or_default().replace('-', "_")];
    parts.extend(file.module.path.iter().cloned());
    parts.push(name.to_owned());
    parts.join("::")
}

/// A package's name without the prefix every covered crate shares:
/// `tab-looks` for `vtium-config-tab-looks`, `config` for `vtium-config`.
fn short(package: &str) -> &str {
    package
        .strip_prefix("vtium-config-")
        .or_else(|| package.strip_prefix("vtium-"))
        .unwrap_or(package)
}

/// The label of a words.rs: its crate's short name, then its folders.
fn group(file: &File) -> String {
    let mut parts = vec![short(file.package.as_deref().unwrap_or_default()).to_owned()];
    parts.extend(file.module.path.iter().filter(|s| *s != "words").cloned());
    parts.join(" › ")
}

/// Each words item that code outside tests names, as its words.rs and its
/// name, with the places that name it: one for each function, at the line
/// of its first use there.
fn shown_by(tree: &Tree) -> BTreeMap<(PathBuf, String), Vec<Place>> {
    let mut out: BTreeMap<(PathBuf, String), Vec<Place>> = BTreeMap::new();
    for file in tree.files.iter().filter(|f| !f.test) {
        for p in file.scan.paths.iter().filter(|p| !p.test) {
            let module = inner(&file.module, &p.module);
            let Some(words) = tree.resolve_words(&module, &p.prefix) else {
                continue;
            };
            let mut label = vec![short(file.package.as_deref().unwrap_or_default()).to_owned()];
            label.extend(module.path.iter().cloned());
            if let Some(f) = &p.within {
                label.push(f.clone());
            }
            let place = Place {
                label: label.join(" › "),
                file: slashed(&file.rel),
                line: p.line,
            };
            let places = out.entry((words, p.name.clone())).or_default();
            if !places
                .iter()
                .any(|q| q.label == place.label && q.file == place.file)
            {
                places.push(place);
            }
        }
    }
    out
}

/// The words items that other items of the same words.rs name, such as a
/// sentence that several messages start with: for each, the items that
/// name it, at the line of the first mention in each. A mention in the
/// file's tests is left out.
fn within_file(src: &str, file: &File) -> BTreeMap<String, Vec<Place>> {
    let items: Vec<_> = file.scan.items.iter().filter(|i| !i.test).collect();
    let names: BTreeSet<&str> = items.iter().map(|i| i.name.as_str()).collect();
    let tokens: Vec<_> = lex::tokens(src)
        .into_iter()
        .filter(|t| !t.is_comment())
        .collect();
    let mut prefix = vec![short(file.package.as_deref().unwrap_or_default()).to_owned()];
    prefix.extend(file.module.path.iter().cloned());
    let mut out: BTreeMap<String, Vec<Place>> = BTreeMap::new();
    for (k, t) in tokens.iter().enumerate() {
        if file
            .scan
            .test_spans
            .iter()
            .any(|&(from, to)| t.start >= from && t.start < to)
        {
            continue;
        }
        let declared = k
            .checked_sub(1)
            .and_then(|p| tokens.get(p))
            .is_some_and(|p| ["fn", "const", "static"].iter().any(|w| p.is_ident(src, w)));
        // a name in the code, or captured inside a format string as `{NAME}`
        let mentioned: Vec<&str> = match t.kind {
            Kind::Ident if !declared => vec![t.text(src)],
            Kind::Str => captures(t.text(src)),
            _ => Vec::new(),
        };
        for name in mentioned.into_iter().filter(|n| names.contains(n)) {
            // the item the mention is in: the last whose keyword comes before it
            let Some(user) = items.iter().rev().find(|i| i.line <= t.line) else {
                continue;
            };
            if user.name == name {
                continue;
            }
            let place = Place {
                label: [prefix.as_slice(), std::slice::from_ref(&user.name)]
                    .concat()
                    .join(" › "),
                file: slashed(&file.rel),
                line: t.line,
            };
            let places = out.entry(name.to_owned()).or_default();
            if !places.iter().any(|p| p.label == place.label) {
                places.push(place);
            }
        }
    }
    out
}

/// The names a format string captures, as `NAME` in `{NAME}` or
/// `{NAME:>8}`, with `{{` read as a brace.
fn captures(literal: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = literal;
    while let Some(at) = rest.find('{') {
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix('{') {
            rest = after;
            continue;
        }
        let end = rest.find(['}', ':']).unwrap_or(rest.len());
        let name = &rest[..end];
        if !name.is_empty() && name.chars().all(|c| c == '_' || c.is_alphanumeric()) {
            out.push(name);
        }
    }
    out
}

/// The texts of the item at `index`, with where each is: each string
/// literal of its body outside attributes, in order, with a repeat of the
/// one before folded into it.
fn texts(file: &File, index: usize) -> Vec<(String, TextSource)> {
    let mut out: Vec<(String, TextSource)> = Vec::new();
    for l in file
        .scan
        .literals
        .iter()
        .filter(|l| l.item == Some(index) && l.passed_over != Some(PassedOver::Attribute))
    {
        let text = lex::value(&l.source);
        match out.last_mut() {
            Some((last, source)) if *last == text => source.spans.push((l.start, l.end)),
            _ => out.push((
                text,
                TextSource {
                    line: l.line,
                    spans: vec![(l.start, l.end)],
                },
            )),
        }
    }
    out
}

/// The doc comment of the item whose keyword is on `line`: the `///` lines
/// above it, past its attributes, joined by spaces, each paragraph break
/// kept as a blank line.
fn doc(src: &str, line: u32) -> String {
    let lines: Vec<&str> = src.lines().collect();
    let mut at = (line as usize).saturating_sub(1);
    let mut doc: Vec<&str> = Vec::new();
    while at > 0 {
        at -= 1;
        let t = lines.get(at).map_or("", |l| l.trim());
        if let Some(text) = t.strip_prefix("///") {
            if text.starts_with('/') {
                break;
            }
            doc.push(text.strip_prefix(' ').unwrap_or(text));
        } else if t.starts_with("#[") || t.starts_with("//") && !t.starts_with("//!") {
            continue;
        } else {
            break;
        }
    }
    doc.reverse();
    let mut out = String::new();
    for l in doc {
        if l.trim().is_empty() {
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push_str("\n\n");
            }
        } else {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push(' ');
            }
            out.push_str(l.trim());
        }
    }
    out.trim_end().to_owned()
}

/// The names of the parameters of the function `name` whose `fn` is on
/// `line`, `self` left out. A parameter that is a pattern keeps the
/// pattern's text.
fn params(src: &str, line: u32, name: &str) -> Vec<String> {
    let tokens: Vec<_> = lex::tokens(src)
        .into_iter()
        .filter(|t| !t.is_comment())
        .collect();
    let Some(start) = tokens
        .windows(2)
        .position(|w| w[0].line == line && w[0].is_ident(src, "fn") && w[1].is_ident(src, name))
    else {
        return Vec::new();
    };
    // past the name and any generic parameters, to the list's `(`
    let Some(open) = tokens
        .iter()
        .skip(start + 2)
        .position(|t| t.is_punct(src, '('))
        .map(|p| p + start + 2)
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut depth = 0;
    let mut current = String::new();
    let mut before_colon = true;
    for t in tokens.iter().skip(open + 1) {
        let text = t.text(src);
        if t.kind == Kind::Punct && matches!(text, "(" | "[" | "{" | "<") {
            depth += 1;
        } else if t.kind == Kind::Punct && matches!(text, ")" | "]" | "}" | ">") {
            if depth == 0 {
                push_param(&mut out, &current);
                break;
            }
            depth -= 1;
        }
        if depth == 0 && t.is_punct(src, ',') {
            push_param(&mut out, &current);
            current.clear();
            before_colon = true;
            continue;
        }
        if depth == 0 && t.is_punct(src, ':') {
            before_colon = false;
            continue;
        }
        if before_colon && !(t.is_ident(src, "mut") || t.is_punct(src, '&')) {
            current.push_str(text);
        }
    }
    out
}

fn push_param(out: &mut Vec<String>, name: &str) {
    let name = name.trim();
    if !name.is_empty() && name != "self" && !name.ends_with("self") {
        out.push(name.trim_start_matches("r#").to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_doc_comment_is_read_past_attributes() {
        let src = "/// What it says.\n/// More.\n///\n/// After a break.\n#[allow(x)]\npub const A: &str = \"a\";\n";
        assert_eq!(doc(src, 6), "What it says. More.\n\nAfter a break.");
    }

    #[test]
    fn a_function_s_parameters_by_name() {
        let src = "pub fn f<T: Into<u8>>(mut a: &str, b: Vec<(u8, u8)>, (c, d): (u8, u8)) -> String { x }\nfn g(&self, n: usize) {}\n";
        assert_eq!(params(src, 1, "f"), ["a", "b", "(c,d)"]);
        assert_eq!(params(src, 2, "g"), ["n"]);
    }

    #[test]
    fn json_strings_cannot_end_a_script() {
        let mut out = String::new();
        json_str(&mut out, "a</script>\"\\\n");
        assert_eq!(out, r#""a\u003c/script\u003e\"\\\n""#);
    }
}
