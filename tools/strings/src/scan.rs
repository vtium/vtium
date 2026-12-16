//! What the check needs from one source file, read from its tokens: each
//! string literal and whether the check passes over it, each path that
//! ends in `words::NAME`, the `use` declarations and `mod` declarations
//! that resolve those paths, and the items at the top of the file with
//! their doc comments.
//!
//! References:
//! - ADR-1514 D4: how the tool finds the uses, from a file's position and
//!   its `use` lines.
//! - ADR-1514 D5: the literals the check passes over, and where a test is.

use crate::lex::{self, Kind, Token};

/// The macros whose arguments the check passes over: log lines a developer
/// reads, panics, assertions, and the macros that name a file or a
/// variable of the build.
const PASSED_OVER: &[&str] = &[
    "info",
    "debug",
    "trace",
    "panic",
    "unreachable",
    "todo",
    "unimplemented",
    "assert",
    "assert_eq",
    "assert_ne",
    "assert_matches",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "include_str",
    "include_bytes",
    "include",
    "env",
    "option_env",
];

/// The methods whose arguments the check passes over.
const PASSED_OVER_METHODS: &[&str] = &["expect", "expect_err"];

/// The keywords after which an item's first `{` holds its body, so the
/// item ends where that brace closes.
const BLOCK_ITEMS: &[&str] = &[
    "fn",
    "mod",
    "impl",
    "trait",
    "struct",
    "enum",
    "union",
    "macro_rules",
];

/// Why the check passes over a literal outside tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassedOver {
    /// It sits in an attribute, such as a `#[doc]` or a `#[cfg]`.
    Attribute,
    /// It is an argument of a log macro at info level or below, a panic,
    /// an assertion, or a macro that names a file or a build variable.
    Macro,
    /// It is the message of `expect` or `expect_err`, which a developer
    /// reads when the call fails. In a test it compares against nothing,
    /// so it never repeats a text either.
    Expect,
    /// Its line ends with `// not on screen: <why>`.
    Marker,
}

/// A string literal of the file.
#[derive(Clone, Debug)]
pub struct Literal {
    /// The line it starts on.
    pub line: u32,
    /// The literal as the source writes it, quotes and prefix included.
    pub source: String,
    /// Where the literal starts and ends in the file, as byte offsets, so
    /// that `vtium-strings import` can write a new text in its place.
    pub start: usize,
    pub end: usize,
    /// Whether it is in a test: a test file, or an item under
    /// `#[cfg(test)]` or `#[test]`.
    pub test: bool,
    /// Why the check passes over it, where it does.
    pub passed_over: Option<PassedOver>,
    /// The top-level item it is inside, an index into `Scan::items`.
    pub item: Option<usize>,
}

/// A path that ends in `words::NAME`, outside a `use` declaration.
#[derive(Clone, Debug)]
pub struct WordsPath {
    pub line: u32,
    /// The segments before `words`, such as `["crate"]`, `["super"]` or
    /// `["vtium_config_core", "preview"]`, with `"::"` first for a path
    /// that starts with `::`.
    pub prefix: Vec<String>,
    /// The item's name.
    pub name: String,
    /// The inline modules the path sits in, outermost first.
    pub module: Vec<String>,
    /// The innermost function whose body holds the path, by its name.
    pub within: Option<String>,
    pub test: bool,
}

/// What a `use` declaration brings into its module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Binding {
    /// A name: the last segment of the path, or the name after `as`.
    Name(String),
    /// Everything the module the path names declares, `use path::*`.
    Glob,
}

/// One path of a `use` declaration.
#[derive(Clone, Debug)]
pub struct Use {
    /// The inline modules the declaration sits in.
    pub module: Vec<String>,
    /// The path, `crate`, `self`, `super` and a leading `"::"` included.
    pub path: Vec<String>,
    pub binding: Binding,
}

/// A `mod NAME;` declaration of a module in a file of its own.
#[derive(Clone, Debug)]
pub struct ModDecl {
    pub module: Vec<String>,
    pub name: String,
    /// Whether the declaration is under `#[cfg(test)]`.
    pub test: bool,
}

/// What a top-level item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Const,
    Static,
    Fn,
}

/// A constant, static or function at the top of the file.
#[derive(Clone, Debug)]
pub struct Item {
    pub name: String,
    pub kind: ItemKind,
    pub line: u32,
    /// Whether it is `pub`, `pub(crate)` or another visibility.
    pub public: bool,
    /// Whether a doc comment or a `#[doc]` attribute comes before it.
    pub doc: bool,
    pub test: bool,
}

/// What the check reads from one file.
#[derive(Clone, Debug, Default)]
pub struct Scan {
    /// Whether the file starts with a module comment, `//!` or `/*!`, or a
    /// `#![doc]` attribute.
    pub module_comment: bool,
    /// Whether one of the file's first lines says it is generated.
    pub generated: bool,
    /// Whether `#![cfg(test)]` makes the whole file a test.
    pub test_file: bool,
    pub literals: Vec<Literal>,
    pub paths: Vec<WordsPath>,
    pub uses: Vec<Use>,
    pub mods: Vec<ModDecl>,
    pub items: Vec<Item>,
    /// The byte ranges of the code that `#[cfg(test)]`, `#[test]` or
    /// `#![cfg(test)]` covers, in order, each from the start of its first
    /// token to the end of its last. The unused-code check of
    /// tools/unused reads them to tell a use in a test from a use in code.
    pub test_spans: Vec<(usize, usize)>,
}

/// Reads `src`. `test_file` says whether the file's path makes it a test,
/// so that everything in it is in a test.
pub fn scan(src: &str, test_file: bool) -> Scan {
    let all = lex::tokens(src);
    let code: Vec<Token> = all.iter().copied().filter(|t| !t.is_comment()).collect();
    let mut s = Scanner::new(src, &all, code);
    s.test_file = test_file;
    s.run()
}

struct Scanner<'a> {
    src: &'a str,
    all: &'a [Token],
    code: Vec<Token>,
    /// For each open delimiter, the index of the token that closes it.
    close: Vec<usize>,
    /// How many delimiters enclose each token.
    depth: Vec<u32>,
    test: Vec<bool>,
    attribute: Vec<bool>,
    passed_over: Vec<bool>,
    expect: Vec<bool>,
    in_use: Vec<bool>,
    /// For each token, the index into `modules` of the inline modules it is in.
    module_of: Vec<usize>,
    modules: Vec<Vec<String>>,
    /// The first and last tokens of each top-level item, in `Scan::items`'s
    /// order.
    item_ranges: Vec<(usize, usize)>,
    test_file: bool,
}

impl<'a> Scanner<'a> {
    fn new(src: &'a str, all: &'a [Token], code: Vec<Token>) -> Self {
        let n = code.len();
        let mut close = vec![usize::MAX; n];
        let mut depth = vec![0; n];
        let mut stack: Vec<usize> = Vec::new();
        for (i, t) in code.iter().enumerate() {
            let text = t.text(src);
            if t.kind == Kind::Punct && matches!(text, ")" | "]" | "}") {
                if let Some(open) = stack.pop() {
                    close[open] = i;
                }
                depth[i] = stack.len() as u32;
            } else {
                depth[i] = stack.len() as u32;
                if t.kind == Kind::Punct && matches!(text, "(" | "[" | "{") {
                    stack.push(i);
                }
            }
        }
        for open in stack {
            close[open] = n.saturating_sub(1);
        }
        Scanner {
            src,
            all,
            code,
            close,
            depth,
            test: vec![false; n],
            attribute: vec![false; n],
            passed_over: vec![false; n],
            expect: vec![false; n],
            in_use: vec![false; n],
            module_of: vec![0; n],
            modules: vec![Vec::new()],
            item_ranges: Vec::new(),
            test_file: false,
        }
    }

    fn text(&self, i: usize) -> &'a str {
        self.code.get(i).map_or("", |t| t.text(self.src))
    }

    fn kind(&self, i: usize) -> Option<Kind> {
        self.code.get(i).map(|t| t.kind)
    }

    fn is_ident(&self, i: usize, word: &str) -> bool {
        self.kind(i) == Some(Kind::Ident) && self.text(i) == word
    }

    fn is_punct(&self, i: usize, p: &str) -> bool {
        self.kind(i) == Some(Kind::Punct) && self.text(i) == p
    }

    fn is_open(&self, i: usize) -> bool {
        self.kind(i) == Some(Kind::Punct) && matches!(self.text(i), "(" | "[" | "{")
    }

    fn close_of(&self, i: usize) -> usize {
        self.close
            .get(i)
            .copied()
            .unwrap_or(i)
            .min(self.code.len().saturating_sub(1))
    }

    fn mark(flags: &mut [bool], from: usize, to: usize) {
        if let Some(range) = flags.get_mut(from..=to.min(flags.len().saturating_sub(1))) {
            range.fill(true);
        }
    }

    fn run(mut self) -> Scan {
        let mut scan = Scan {
            module_comment: self.module_comment(),
            generated: generated(self.src),
            test_file: false,
            ..Scan::default()
        };
        self.mark_groups();
        self.mark_modules(&mut scan);
        if self.test_file {
            self.test.fill(true);
        }
        scan.test_file = self.test_file;
        scan.test_spans = self.test_spans();
        self.find_uses(&mut scan);
        self.find_paths(&mut scan);
        self.find_items(&mut scan);
        self.find_literals(&mut scan);
        scan
    }

    /// The byte ranges of the runs of tokens marked as a test.
    fn test_spans(&self) -> Vec<(usize, usize)> {
        let mut spans: Vec<(usize, usize)> = Vec::new();
        let mut open = false;
        for (t, &test) in self.code.iter().zip(&self.test) {
            match spans.last_mut() {
                Some(last) if test && open => last.1 = t.end,
                _ if test => spans.push((t.start, t.end)),
                _ => {}
            }
            open = test;
        }
        spans
    }

    fn module_comment(&self) -> bool {
        match self.all.first() {
            Some(t) if t.kind == Kind::LineComment => t.text(self.src).starts_with("//!"),
            Some(t) if t.kind == Kind::BlockComment => t.text(self.src).starts_with("/*!"),
            Some(_) => {
                self.is_punct(0, "#")
                    && self.is_punct(1, "!")
                    && self.is_punct(2, "[")
                    && self.is_ident(3, "doc")
            }
            None => false,
        }
    }

    /// Marks attributes, the items that test attributes cover, and the
    /// arguments of the macros and methods the check passes over.
    fn mark_groups(&mut self) {
        let n = self.code.len();
        let mut i = 0;
        while i < n {
            if self.is_punct(i, "#") {
                let inner = self.is_punct(i + 1, "!");
                let open = if inner { i + 2 } else { i + 1 };
                if self.is_punct(open, "[") {
                    let end = self.close_of(open);
                    Self::mark(&mut self.attribute, i, end);
                    if self.attribute_is_test(open + 1, end) {
                        if inner && self.depth[i] == 0 {
                            self.test_file = true;
                        } else if inner {
                            let (from, to) = self.enclosing_group(i);
                            Self::mark(&mut self.test, from, to);
                        } else {
                            let item = self.after_attributes(end + 1);
                            let last = self.item_end(item);
                            Self::mark(&mut self.test, i, last);
                        }
                    }
                    i = end + 1;
                    continue;
                }
            }
            if self.kind(i) == Some(Kind::Ident)
                && self.is_punct(i + 1, "!")
                && self.is_open(i + 2)
                && PASSED_OVER.contains(&self.text(i))
            {
                let end = self.close_of(i + 2);
                Self::mark(&mut self.passed_over, i, end);
            }
            if self.is_punct(i, ".")
                && self.kind(i + 1) == Some(Kind::Ident)
                && PASSED_OVER_METHODS.contains(&self.text(i + 1))
                && self.is_punct(i + 2, "(")
            {
                let end = self.close_of(i + 2);
                Self::mark(&mut self.expect, i, end);
            }
            i += 1;
        }
    }

    /// Whether the tokens between an attribute's brackets make what follows
    /// a test: `test`, a path that ends in `test` such as `tokio::test`,
    /// `cfg(test)`, or `cfg(all(test, …))`.
    fn attribute_is_test(&self, from: usize, to: usize) -> bool {
        let words: Vec<&str> = (from..to).map(|i| self.text(i)).collect();
        match words.as_slice() {
            ["test"] => true,
            [.., "::", "test"] => words.iter().all(|w| *w == "::" || is_name(w)),
            ["cfg", "(", "test", ")"] => true,
            ["cfg", "(", inner @ .., ")"] if is_test_hooks_condition(inner) => true,
            ["cfg", "(", "all", "(", rest @ ..] => {
                let mut depth = 0;
                rest.iter().any(|w| {
                    match *w {
                        "(" => depth += 1,
                        ")" => depth -= 1,
                        _ => {}
                    }
                    depth == 0 && *w == "test"
                })
            }
            _ => false,
        }
    }

    /// The first token after any attributes that start at `i`.
    fn after_attributes(&self, mut i: usize) -> usize {
        while self.is_punct(i, "#") && self.is_punct(i + 1, "[") {
            i = self.close_of(i + 1) + 1;
        }
        i
    }

    /// The first and last tokens inside the delimiters that enclose `i`.
    fn enclosing_group(&self, i: usize) -> (usize, usize) {
        let want = self.depth[i];
        let mut open = i;
        while open > 0 {
            open -= 1;
            if self.is_open(open) && self.depth[open] + 1 == want && self.close_of(open) > i {
                return (open, self.close_of(open));
            }
        }
        (0, self.code.len().saturating_sub(1))
    }

    /// The last token of the item, statement or field that starts at `i`:
    /// its `;`, the brace that closes the body of a block item such as a
    /// function or a module, or the token before a `,` or a closing
    /// delimiter that ends it inside a list.
    fn item_end(&self, i: usize) -> usize {
        let n = self.code.len();
        let mut block = false;
        let mut assigned = false;
        // a `=` in a fn's signature, as in `-> impl Iterator<Item = u8>`, is
        // no assignment: a fn ends at its body
        let mut is_fn = false;
        let mut k = i;
        while k < n {
            let text = self.text(k);
            match self.kind(k) {
                Some(Kind::Ident) if BLOCK_ITEMS.contains(&text) => {
                    block = true;
                    is_fn |= text == "fn" && !assigned;
                }
                Some(Kind::Punct) if text == "=" && !is_fn => assigned = true,
                Some(Kind::Punct) if text == ";" => return k,
                Some(Kind::Punct) if text == "," => return k.saturating_sub(1).max(i),
                Some(Kind::Punct) if matches!(text, ")" | "]" | "}") => {
                    return k.saturating_sub(1).max(i);
                }
                _ => {}
            }
            if self.is_open(k) {
                let end = self.close_of(k);
                if text == "{" && block && !assigned {
                    return end;
                }
                k = end + 1;
                continue;
            }
            k += 1;
        }
        n.saturating_sub(1)
    }

    /// Records each token's inline modules and each `mod NAME;`.
    fn mark_modules(&mut self, scan: &mut Scan) {
        let n = self.code.len();
        let mut stack: Vec<(usize, usize)> = Vec::new(); // (index into modules, last token)
        let mut current = 0;
        for i in 0..n {
            while let Some(&(_, last)) = stack.last() {
                if i > last {
                    stack.pop();
                    current = stack.last().map_or(0, |&(m, _)| m);
                } else {
                    break;
                }
            }
            self.module_of[i] = current;
            if self.is_ident(i, "mod") && self.kind(i + 1) == Some(Kind::Ident) {
                let name = self.text(i + 1).trim_start_matches("r#").to_owned();
                if self.is_punct(i + 2, "{") {
                    let mut path = self.modules[current].clone();
                    path.push(name);
                    self.modules.push(path);
                    current = self.modules.len() - 1;
                    stack.push((current, self.close_of(i + 2)));
                } else if self.is_punct(i + 2, ";") {
                    scan.mods.push(ModDecl {
                        module: self.modules[current].clone(),
                        name,
                        test: self.test_file || self.test[i],
                    });
                }
            }
        }
    }

    /// Reads each `use` declaration into the paths it brings in, and marks
    /// its tokens, whose paths are not uses of a words item.
    fn find_uses(&mut self, scan: &mut Scan) {
        let n = self.code.len();
        let mut i = 0;
        while i < n {
            if self.is_ident(i, "use") {
                let mut end = i + 1;
                while end < n && !self.is_punct(end, ";") {
                    end = if self.is_open(end) {
                        self.close_of(end) + 1
                    } else {
                        end + 1
                    };
                }
                Self::mark(&mut self.in_use, i, end);
                let module = self.modules[self.module_of[i]].clone();
                let mut out = Vec::new();
                self.use_tree(i + 1, end, Vec::new(), &mut out);
                for (path, binding) in out {
                    scan.uses.push(Use {
                        module: module.clone(),
                        path,
                        binding,
                    });
                }
                i = end + 1;
                continue;
            }
            i += 1;
        }
    }

    /// Reads the use tree in tokens `from..to`, after the path `prefix`.
    fn use_tree(
        &self,
        from: usize,
        to: usize,
        prefix: Vec<String>,
        out: &mut Vec<(Vec<String>, Binding)>,
    ) {
        let mut path = prefix;
        let mut i = from;
        if self.kind(i) == Some(Kind::PathSep) && path.is_empty() {
            path.push("::".to_owned());
            i += 1;
        }
        while i < to {
            match self.kind(i) {
                Some(Kind::Ident) if self.text(i) != "as" => {
                    path.push(self.text(i).trim_start_matches("r#").to_owned());
                    i += 1;
                    if self.kind(i) == Some(Kind::PathSep) {
                        i += 1;
                        continue;
                    }
                    break;
                }
                Some(Kind::Punct) if self.text(i) == "*" => {
                    out.push((path, Binding::Glob));
                    return;
                }
                Some(Kind::Punct) if self.text(i) == "{" => {
                    let end = self.close_of(i);
                    let mut start = i + 1;
                    let mut k = start;
                    while k <= end {
                        if k == end || (self.is_punct(k, ",") && self.depth[k] == self.depth[i] + 1)
                        {
                            if k > start {
                                self.use_tree(start, k, path.clone(), out);
                            }
                            start = k + 1;
                        }
                        k = if k < end && self.is_open(k) {
                            self.close_of(k)
                        } else {
                            k
                        } + 1;
                    }
                    return;
                }
                _ => break,
            }
        }
        let alias = if self.is_ident(i, "as") {
            Some(self.text(i + 1).to_owned())
        } else {
            None
        };
        if path.last().is_some_and(|s| s == "self") {
            path.pop();
        }
        let name = alias.or_else(|| path.last().cloned());
        if let Some(name) = name.filter(|n| n != "_" && n != "::") {
            out.push((path, Binding::Name(name)));
        }
    }

    /// Finds each path that ends in `words::NAME`.
    fn find_paths(&self, scan: &mut Scan) {
        let n = self.code.len();
        let functions = self.functions();
        for k in 0..n {
            if !(self.is_ident(k, "words")
                && self.kind(k + 1) == Some(Kind::PathSep)
                && self.kind(k + 2) == Some(Kind::Ident))
                || self.kind(k + 3) == Some(Kind::PathSep)
                || self.is_punct(k + 3, "!")
                || self.in_use[k]
            {
                continue;
            }
            // `x.words::…` is not a path, and `words` after `::` is part of
            // a longer path that the walk back reads.
            let mut prefix = Vec::new();
            let mut j = k;
            while j >= 2
                && self.kind(j - 1) == Some(Kind::PathSep)
                && self.kind(j - 2) == Some(Kind::Ident)
            {
                prefix.insert(0, self.text(j - 2).to_owned());
                j -= 2;
            }
            if j >= 1 && self.kind(j - 1) == Some(Kind::PathSep) {
                prefix.insert(0, "::".to_owned());
            }
            if j >= 1 && self.is_punct(j - 1, ".") {
                continue;
            }
            scan.paths.push(WordsPath {
                line: self.code[k].line,
                prefix,
                name: self.text(k + 2).to_owned(),
                module: self.modules[self.module_of[k]].clone(),
                within: functions
                    .iter()
                    .filter(|&&(from, to, _)| from < k && k <= to)
                    .max_by_key(|&&(from, _, _)| from)
                    .map(|&(_, _, name)| name.trim_start_matches("r#").to_owned()),
                test: self.test[k],
            });
        }
    }

    /// Each function of the file, nested ones and methods included: the
    /// token of its `fn`, the last token of its body, and its name.
    fn functions(&self) -> Vec<(usize, usize, &'a str)> {
        (0..self.code.len())
            .filter(|&i| self.is_ident(i, "fn") && self.kind(i + 1) == Some(Kind::Ident))
            .map(|i| (i, self.item_end(i), self.text(i + 1)))
            .collect()
    }

    /// Finds the constants, statics and functions at the top of the file,
    /// with their doc comments.
    fn find_items(&mut self, scan: &mut Scan) {
        let n = self.code.len();
        let mut k = 0;
        while k < n {
            if self.depth[k] != 0 {
                k += 1;
                continue;
            }
            let kind = match self.text(k) {
                "const" if !self.is_ident(k + 1, "fn") && self.kind(k) == Some(Kind::Ident) => {
                    Some(ItemKind::Const)
                }
                "static" if self.kind(k) == Some(Kind::Ident) => Some(ItemKind::Static),
                "fn" if self.kind(k) == Some(Kind::Ident) => Some(ItemKind::Fn),
                _ => None,
            };
            let Some(kind) = kind else {
                k += 1;
                continue;
            };
            let mut name_at = k + 1;
            if self.is_ident(name_at, "mut") {
                name_at += 1;
            }
            let name = self.text(name_at).to_owned();
            if name == "_" || self.kind(name_at) != Some(Kind::Ident) {
                k += 1;
                continue;
            }
            let start = self.item_start(k);
            let end = self.item_end(k);
            scan.items.push(Item {
                name,
                kind,
                line: self.code[k].line,
                public: (start..k).any(|i| self.is_ident(i, "pub")),
                doc: self.has_doc(start, k),
                test: self.test[k],
            });
            self.item_ranges.push((start, end));
            k = end + 1;
        }
    }

    /// The first token of the item whose keyword is at `k`: back over its
    /// visibility and qualifiers, such as `pub(crate) const`, and over the
    /// attributes before it.
    fn item_start(&self, k: usize) -> usize {
        let mut i = k;
        loop {
            if i == 0 {
                return 0;
            }
            let prev = i - 1;
            let text = self.text(prev);
            if matches!(text, "pub" | "const" | "unsafe" | "async" | "extern")
                || self.kind(prev) == Some(Kind::Str)
            {
                i = prev;
            } else if text == ")" && self.depth[prev] == 0 {
                // `pub(crate)`: back to its `(`, which follows `pub`.
                let open = (0..prev)
                    .rev()
                    .find(|&o| self.close_of(o) == prev && self.is_open(o));
                match open {
                    Some(o) if o > 0 && self.is_ident(o - 1, "pub") => i = o - 1,
                    _ => return i,
                }
            } else if text == "]" && self.depth[prev] == 0 {
                let open = (0..prev)
                    .rev()
                    .find(|&o| self.close_of(o) == prev && self.is_open(o));
                match open {
                    Some(o) if o > 0 && self.is_punct(o - 1, "#") => i = o - 1,
                    _ => return i,
                }
            } else {
                return i;
            }
        }
    }

    /// Whether a doc comment or a `#[doc]` attribute sits between the code
    /// token before `start`, where the item's attributes begin, and its
    /// keyword at `keyword`.
    fn has_doc(&self, start: usize, keyword: usize) -> bool {
        let from = start.checked_sub(1).map_or(0, |p| self.code[p].end);
        let to = self.code.get(keyword).map_or(usize::MAX, |t| t.start);
        let comment = self
            .all
            .iter()
            .any(|t| t.start >= from && t.start < to && is_outer_doc(t.text(self.src), t.kind));
        let attr = (start..self.code.len())
            .take_while(|&i| self.attribute[i] || self.is_punct(i, "#"))
            .any(|i| self.is_ident(i, "doc"));
        comment || attr
    }

    /// Records every string literal, with whether it is in a test and why
    /// the check passes over it.
    fn find_literals(&self, scan: &mut Scan) {
        let markers: Vec<(u32, usize)> = self
            .all
            .iter()
            .filter(|t| t.kind == Kind::LineComment && is_marker(t.text(self.src)))
            .map(|t| (t.line, t.start))
            .collect();
        for (i, t) in self.code.iter().enumerate() {
            if t.kind != Kind::Str {
                continue;
            }
            let passed_over = if self.attribute[i] {
                Some(PassedOver::Attribute)
            } else if self.expect[i] {
                Some(PassedOver::Expect)
            } else if self.passed_over[i] {
                Some(PassedOver::Macro)
            } else if markers
                .iter()
                .any(|&(line, at)| (line == t.line || line == t.end_line) && at > t.start)
            {
                Some(PassedOver::Marker)
            } else {
                None
            };
            let item = self
                .item_ranges
                .iter()
                .position(|&(from, to)| i >= from && i <= to);
            scan.literals.push(Literal {
                line: t.line,
                source: t.text(self.src).to_owned(),
                start: t.start,
                end: t.end,
                test: self.test_file || self.test[i],
                passed_over,
                item,
            });
        }
    }
}

fn is_name(word: &str) -> bool {
    word.chars().all(|c| c == '_' || c.is_alphanumeric())
}

/// Whether a comment is an outer doc comment, `///` or `/**`, which
/// documents the item after it. `////` and `/***` are ordinary comments.
fn is_outer_doc(text: &str, kind: Kind) -> bool {
    match kind {
        Kind::LineComment => text.starts_with("///") && !text.starts_with("////"),
        Kind::BlockComment => {
            text.starts_with("/**") && !text.starts_with("/***") && text != "/**/"
        }
        _ => false,
    }
}

/// Whether a line comment is the marker `// not on screen: <why>`, with a
/// reason after the colon.
fn is_marker(comment: &str) -> bool {
    comment
        .strip_prefix("//")
        .map(str::trim_start)
        .and_then(|rest| rest.strip_prefix("not on screen:"))
        .is_some_and(|why| !why.trim().is_empty())
}

/// Whether one of the first five lines of `src` is a comment that says the
/// file is generated: one that starts with "Generated" or holds
/// "@generated" or "do not edit".
fn generated(src: &str) -> bool {
    src.lines().take(5).any(|line| {
        let t = line.trim_start();
        let comment = ["//!", "///", "//", "/*!", "/*", "*", "#"]
            .iter()
            .find_map(|p| t.strip_prefix(p));
        comment.is_some_and(|c| {
            let c = c.trim_start();
            let lower = c.to_lowercase();
            c.starts_with("Generated")
                || lower.contains("@generated")
                || lower.contains("do not edit")
        })
    })
}

/// Whether a `cfg` condition holds only in test builds: `feature =
/// "test-hooks"`, the feature only `[dev-dependencies]` turn on (ADR-1515),
/// or an `any(...)` whose every alternative is `test` or that feature.
fn is_test_hooks_condition(words: &[&str]) -> bool {
    let hooks =
        |w: &[&str]| matches!(w, ["feature", "=", f] if f.trim_matches('"') == "test-hooks");
    if hooks(words) {
        return true;
    }
    let ["any", "(", rest @ .., ")"] = words else {
        return false;
    };
    let mut alternatives: Vec<Vec<&str>> = vec![Vec::new()];
    let mut depth = 0;
    for w in rest {
        match *w {
            "(" => depth += 1,
            ")" => depth -= 1,
            "," if depth == 0 => {
                alternatives.push(Vec::new());
                continue;
            }
            _ => {}
        }
        if let Some(last) = alternatives.last_mut() {
            last.push(w);
        }
    }
    alternatives.retain(|a| !a.is_empty());
    !alternatives.is_empty()
        && alternatives
            .iter()
            .all(|a| matches!(a.as_slice(), ["test"]) || hooks(a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literals_in_tests_attributes_macros_and_marked_lines() {
        let src = r#"
fn shown() -> &'static str { "two words" }
#[doc = "an attribute"]
fn passed() {
    log::info!("an info line");
    x.expect("an expect message");
    let a = "marked words"; // not on screen: a style name
    let b = "unmarked words"; // not on screen:
    warn!("a warn line");
}
#[cfg(test)]
mod tests {
    fn t() { let _ = "in a test"; }
}
#[test]
fn also_a_test() { "in a test fn"; }
"#;
        let scan = scan(src, false);
        let by = |s: &str| {
            scan.literals
                .iter()
                .find(|l| l.source.contains(s))
                .unwrap()
                .clone()
        };
        assert_eq!(by("two words").passed_over, None);
        assert!(!by("two words").test);
        assert_eq!(by("an attribute").passed_over, Some(PassedOver::Attribute));
        assert_eq!(by("an info line").passed_over, Some(PassedOver::Macro));
        assert_eq!(by("an expect").passed_over, Some(PassedOver::Expect));
        assert_eq!(by("marked words").passed_over, Some(PassedOver::Marker));
        assert_eq!(by("unmarked words").passed_over, None);
        assert_eq!(by("a warn line").passed_over, None);
        assert!(by("in a test\"").test);
        assert!(by("in a test fn").test);
    }

    #[test]
    fn test_spans_cover_the_code_under_test_attributes() {
        let src = "fn a() {}\n#[cfg(test)]\nmod t { fn b() {} }\nfn c() {}\n#[test]\nfn d() {}\n";
        let spans = scan(src, false).test_spans;
        let covered = |word: &str| {
            let at = src.find(word).unwrap();
            spans.iter().any(|&(from, to)| at >= from && at < to)
        };
        assert!(!covered("a()"));
        assert!(covered("b()"));
        assert!(!covered("c()"));
        assert!(covered("d()"));
        assert_eq!(spans.len(), 2);
        // a `=` in a fn's signature is no assignment: the span ends at the body
        let src = "#[cfg(test)]\nfn k() -> impl Iterator<Item = u8> { x() }\nfn after() {}\n";
        let spans = scan(src, false).test_spans;
        let at = src.find("after").unwrap();
        assert!(
            !spans.iter().any(|&(from, to)| at >= from && at < to),
            "{spans:?}"
        );
        let whole = scan("#![cfg(test)]\nfn e() {}\n", false).test_spans;
        assert_eq!(whole.len(), 1);
    }

    #[test]
    fn uses_and_words_paths() {
        let src = r#"
use crate::words;
use super::{words as w, other::{self, Thing}};
use vtium_x::*;
pub use crate::words::NAME;
fn f() {
    words::A;
    crate::words::B;
    super::super::words::C;
    ::vtium_y::preview::words::D;
    words::sub::E;
    x.words.len();
}
mod inner {
    use super::*;
    fn g() { words::F; }
}
"#;
        let scan = scan(src, false);
        let within: Vec<Option<&str>> = scan.paths.iter().map(|p| p.within.as_deref()).collect();
        assert_eq!(
            within,
            [Some("f"); 4]
                .into_iter()
                .chain([Some("g")])
                .collect::<Vec<_>>()
        );
        let paths: Vec<(Vec<String>, String, Vec<String>)> = scan
            .paths
            .iter()
            .map(|p| (p.prefix.clone(), p.name.clone(), p.module.clone()))
            .collect();
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            paths,
            vec![
                (s(&[]), "A".into(), s(&[])),
                (s(&["crate"]), "B".into(), s(&[])),
                (s(&["super", "super"]), "C".into(), s(&[])),
                (s(&["::", "vtium_y", "preview"]), "D".into(), s(&[])),
                (s(&[]), "F".into(), s(&["inner"])),
            ]
        );
        let uses: Vec<(Vec<String>, Binding)> = scan
            .uses
            .iter()
            .map(|u| (u.path.clone(), u.binding.clone()))
            .collect();
        assert!(uses.contains(&(s(&["crate", "words"]), Binding::Name("words".into()))));
        assert!(uses.contains(&(s(&["super", "words"]), Binding::Name("w".into()))));
        assert!(uses.contains(&(s(&["super", "other"]), Binding::Name("other".into()))));
        assert!(uses.contains(&(
            s(&["super", "other", "Thing"]),
            Binding::Name("Thing".into())
        )));
        assert!(uses.contains(&(s(&["vtium_x"]), Binding::Glob)));
        assert!(uses.contains(&(s(&["crate", "words", "NAME"]), Binding::Name("NAME".into()))));
        let inner = scan
            .uses
            .iter()
            .find(|u| u.module == s(&["inner"]))
            .unwrap();
        assert_eq!(
            (inner.path.clone(), inner.binding.clone()),
            (s(&["super"]), Binding::Glob)
        );
    }

    #[test]
    fn items_their_docs_and_the_module_comment() {
        let src = r#"//! The module.

/// Documented.
pub const A: &str = "a";

#[allow(dead_code)]
/// Documented after an attribute.
pub(crate) fn b(n: usize) -> String { format!("{n}") }

const C: Thing = Thing { x: "y" };

// An ordinary comment.
pub static D: &str = "d";

pub const fn e() {}

#[cfg(test)]
mod tests {
    const T: &str = "t";
}
"#;
        let scan = scan(src, false);
        assert!(scan.module_comment);
        let items: Vec<(&str, ItemKind, bool, bool)> = scan
            .items
            .iter()
            .map(|i| (i.name.as_str(), i.kind, i.public, i.doc))
            .collect();
        assert_eq!(
            items,
            vec![
                ("A", ItemKind::Const, true, true),
                ("b", ItemKind::Fn, true, true),
                ("C", ItemKind::Const, false, false),
                ("D", ItemKind::Static, true, false),
                ("e", ItemKind::Fn, true, false),
            ]
        );
        let y = scan.literals.iter().find(|l| l.source == "\"y\"").unwrap();
        assert_eq!(y.item, Some(2));
        let t = scan.literals.iter().find(|l| l.source == "\"t\"").unwrap();
        assert!(t.test);
        assert_eq!(t.item, None);
        assert!(!scan.mods.iter().any(|m| m.name == "tests"));
    }

    #[test]
    fn mod_declarations_under_cfg_test() {
        let src = "mod words;\n#[cfg(test)]\nmod checks;\npub mod edit;\n";
        let scan = scan(src, false);
        let mods: Vec<(&str, bool)> = scan
            .mods
            .iter()
            .map(|m| (m.name.as_str(), m.test))
            .collect();
        assert_eq!(
            mods,
            vec![("words", false), ("checks", true), ("edit", false)]
        );
    }

    #[test]
    fn a_generated_file_says_so_at_its_top() {
        assert!(generated("//! Generated from the key table.\n"));
        assert!(generated("// @generated by a tool\n"));
        assert!(generated("// x\n// Do not edit it by hand.\n"));
        assert!(!generated(
            "//! The words of the tab, which a person edits.\n"
        ));
    }
}
