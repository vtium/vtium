//! What the check reads from one source file: the items it defines, each
//! name its code mentions and how the code mentions it, and each
//! `allow(dead_code)` or `expect(dead_code)` with the item it covers.
//! It reads the tokens of the words check's lexer, and the byte ranges
//! that the words check's scan marks as tests.
//!
//! References:
//! - ADR-1515 D2: what counts as a use, and the three ways code names an
//!   item: bare, after `.`, and after a path.
//! - ADR-1515 D3: what is never dead, such as a trait impl's methods and
//!   an item an `extern` block or `#[no_mangle]` exports.

use vtium_strings::lex::{self, Kind, Token};

/// What an item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ItemKind {
    Fn,
    Const,
    Static,
    Struct,
    Enum,
    Union,
    Trait,
    Type,
    /// A function of an inherent impl block, `impl Type { … }`.
    Method,
}

impl ItemKind {
    /// The kind as a finding names it.
    pub fn name(self) -> &'static str {
        match self {
            ItemKind::Fn => "fn",
            ItemKind::Const => "const",
            ItemKind::Static => "static",
            ItemKind::Struct => "struct",
            ItemKind::Enum => "enum",
            ItemKind::Union => "union",
            ItemKind::Trait => "trait",
            ItemKind::Type => "type",
            ItemKind::Method => "method",
        }
    }

    /// Whether the kind names a type, whose name a path such as
    /// `Name::new` can put before a method.
    pub fn is_type(self) -> bool {
        matches!(
            self,
            ItemKind::Struct | ItemKind::Enum | ItemKind::Union | ItemKind::Trait
        )
    }
}

/// An item the file defines.
#[derive(Clone, Debug)]
pub struct Def {
    pub name: String,
    pub kind: ItemKind,
    pub line: u32,
    /// For a method, or a constant of an inherent impl block, the type
    /// the block is for.
    pub owner: Option<String>,
    /// Whether the first parameter is `self`, so a dot call can reach it.
    pub has_receiver: bool,
    /// Whether it is bare `pub`. `pub(crate)` and the like leave an item
    /// to rustc's own dead-code lint.
    pub public: bool,
    /// Whether it is in a test, or exists only for rustdoc, under
    /// `#[cfg(doc)]` or `#[cfg(doctest)]`.
    pub test: bool,
    /// Whether something outside Rust can call it: an item of an `extern`
    /// block, an `extern "C" fn`, or one under `#[no_mangle]` or
    /// `#[export_name]`.
    pub exported: bool,
    /// The bytes of the whole item, so that a use inside the item itself,
    /// such as a function that calls itself, does not count.
    pub span: (usize, usize),
}

impl Def {
    /// The name a finding gives it: `Type::name` for an item of an impl
    /// block.
    pub fn full_name(&self) -> String {
        match &self.owner {
            Some(owner) => format!("{owner}::{}", self.name),
            None => self.name.clone(),
        }
    }
}

/// How the code mentions a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Context {
    /// On its own, as a call `f()`, a type `T` or a value `X`.
    Bare,
    /// After a `.`, as a method call or a field.
    Dot,
    /// After `self.` or `Self::` in an inherent impl, with its type.
    OnSelf { owner: String, dot: bool },
    /// After `Q::`, with Q the identifier before the `::`, or empty when
    /// something else comes before it, as in `<T as Trait>::name`.
    Path(String),
}

/// A mention of a name.
#[derive(Clone, Debug)]
pub struct Mention {
    pub name: String,
    pub context: Context,
    /// Where it is, as a byte offset.
    pub at: usize,
    pub test: bool,
}

/// An `allow(dead_code)` or `expect(dead_code)` attribute.
#[derive(Clone, Debug)]
pub struct DeadCode {
    pub line: u32,
    /// `allow` or `expect`.
    pub lint: String,
    /// The item it is on, a kind and a name, such as `fn draw`, or `the
    /// module` for an inner attribute.
    pub target: String,
    pub test: bool,
}

/// What the check reads from one file.
#[derive(Clone, Debug, Default)]
pub struct FileItems {
    pub defs: Vec<Def>,
    pub mentions: Vec<Mention>,
    pub dead_code: Vec<DeadCode>,
}

/// The keywords that never name an item.
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while",
];

/// Reads `src`. `test_spans` are the byte ranges the words check's scan
/// marks as tests, and `whole_test` says that the whole file is a test.
/// With `strings_mention`, as for a build script that writes code, each
/// identifier inside a string literal counts as a bare mention too.
pub fn read(
    src: &str,
    test_spans: &[(usize, usize)],
    whole_test: bool,
    strings_mention: bool,
) -> FileItems {
    let code: Vec<Token> = lex::tokens(src)
        .into_iter()
        .filter(|t| !t.is_comment())
        .collect();
    let mut p = Parser::new(src, code, test_spans, whole_test);
    let n = p.code.len();
    p.items(0, n, None, false);
    p.mark_uses();
    p.dead_code();
    p.mentions(strings_mention);
    p.out
}

struct Parser<'a> {
    src: &'a str,
    code: Vec<Token>,
    close: Vec<usize>,
    /// Tokens of a `use` declaration, whose names are not mentions.
    in_use: Vec<bool>,
    /// The name token of each item the file defines.
    def_name: Vec<bool>,
    test_spans: &'a [(usize, usize)],
    whole_test: bool,
    out: FileItems,
}

impl<'a> Parser<'a> {
    fn new(
        src: &'a str,
        code: Vec<Token>,
        test_spans: &'a [(usize, usize)],
        whole_test: bool,
    ) -> Self {
        let n = code.len();
        let mut close = vec![usize::MAX; n];
        let mut stack = Vec::new();
        for (i, t) in code.iter().enumerate() {
            if t.kind != Kind::Punct {
                continue;
            }
            match t.text(src) {
                "(" | "[" | "{" => stack.push(i),
                ")" | "]" | "}" => {
                    if let Some(open) = stack.pop() {
                        close[open] = i;
                    }
                }
                _ => {}
            }
        }
        for open in stack {
            close[open] = n.saturating_sub(1);
        }
        Parser {
            src,
            code,
            close,
            in_use: vec![false; n],
            def_name: vec![false; n],
            test_spans,
            whole_test,
            out: FileItems::default(),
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

    fn line(&self, i: usize) -> u32 {
        self.code.get(i).map_or(0, |t| t.line)
    }

    fn is_test(&self, i: usize) -> bool {
        if self.whole_test {
            return true;
        }
        let Some(at) = self.code.get(i).map(|t| t.start) else {
            return false;
        };
        let k = self.test_spans.partition_point(|&(from, _)| from <= at);
        k > 0 && at < self.test_spans[k - 1].1
    }

    fn span(&self, from: usize, to: usize) -> (usize, usize) {
        let start = self.code.get(from).map_or(0, |t| t.start);
        let end = self.code.get(to).map_or(start, |t| t.end);
        (start, end)
    }

    /// The last token of the item whose keyword is at `i`, before `to`:
    /// its `;`, or the brace that closes the body of an item with one.
    fn item_end(&self, i: usize, to: usize) -> usize {
        let mut assigned = false;
        // a `=` in a fn's signature, as in `-> impl Iterator<Item = char>`,
        // is no assignment: a fn ends at its body
        let mut is_fn = false;
        let mut k = i;
        while k < to {
            if self.is_ident(k, "fn") && !assigned {
                is_fn = true;
            } else if self.is_punct(k, "=") && !is_fn {
                assigned = true;
            } else if self.is_punct(k, ";") {
                return k;
            } else if self.is_open(k) {
                let end = self.close_of(k);
                if self.is_punct(k, "{") && !assigned {
                    return end;
                }
                k = end + 1;
                continue;
            }
            k += 1;
        }
        to.saturating_sub(1)
    }

    /// Reads the items in tokens `from..to`: a file, the body of an inline
    /// module, or the body of an inherent impl block for `owner`.
    fn items(&mut self, from: usize, to: usize, owner: Option<&str>, in_extern: bool) {
        let mut i = from;
        while i < to {
            let start = i;
            let mut exported = in_extern;
            let mut doc_only = false;
            while self.is_punct(i, "#") {
                let inner = self.is_punct(i + 1, "!");
                let open = if inner { i + 2 } else { i + 1 };
                if !self.is_punct(open, "[") {
                    break;
                }
                let end = self.close_of(open);
                if (open + 1..end)
                    .any(|k| self.is_ident(k, "no_mangle") || self.is_ident(k, "export_name"))
                {
                    exported = true;
                }
                let words: Vec<&str> = (open + 1..end).map(|k| self.text(k)).collect();
                if matches!(words.as_slice(), ["cfg", "(", "doc" | "doctest", ")"]) {
                    doc_only = true;
                }
                i = end + 1;
            }
            let mut public = false;
            if self.is_ident(i, "pub") {
                if self.is_punct(i + 1, "(") {
                    i = self.close_of(i + 1) + 1;
                } else {
                    public = true;
                    i += 1;
                }
            }
            let mut extern_block = false;
            loop {
                match self.text(i) {
                    "default" | "async" | "unsafe" | "auto" | "safe"
                        if self.kind(i) == Some(Kind::Ident)
                            && self.kind(i + 1) == Some(Kind::Ident) =>
                    {
                        i += 1;
                    }
                    "const"
                        if self.kind(i) == Some(Kind::Ident)
                            && matches!(self.text(i + 1), "fn" | "unsafe" | "async" | "extern") =>
                    {
                        i += 1;
                    }
                    "extern" if self.kind(i) == Some(Kind::Ident) => {
                        i += 1;
                        if self.kind(i) == Some(Kind::Str) {
                            i += 1;
                        }
                        if self.is_punct(i, "{") {
                            extern_block = true;
                            break;
                        }
                        exported = true;
                    }
                    _ => break,
                }
            }
            if extern_block {
                let end = self.close_of(i);
                self.items(i + 1, end, None, true);
                i = end + 1;
                continue;
            }
            let keyword = if self.kind(i) == Some(Kind::Ident) {
                self.text(i)
            } else {
                ""
            };
            let kind = match keyword {
                "fn" if owner.is_some() => Some(ItemKind::Method),
                "fn" => Some(ItemKind::Fn),
                "const" => Some(ItemKind::Const),
                "static" => Some(ItemKind::Static),
                "struct" => Some(ItemKind::Struct),
                "enum" => Some(ItemKind::Enum),
                "union" if self.kind(i + 1) == Some(Kind::Ident) => Some(ItemKind::Union),
                "trait" => Some(ItemKind::Trait),
                "type" => Some(ItemKind::Type),
                _ => None,
            };
            if let Some(kind) = kind {
                let mut name_at = i + 1;
                if self.is_ident(name_at, "mut") {
                    name_at += 1;
                }
                let end = self.item_end(i, to);
                if self.kind(name_at) == Some(Kind::Ident) && self.text(name_at) != "_" {
                    self.def_name[name_at] = true;
                    let def = Def {
                        name: self.text(name_at).trim_start_matches("r#").to_owned(),
                        kind,
                        line: self.line(i),
                        owner: owner.map(str::to_owned),
                        has_receiver: kind == ItemKind::Method
                            && self.has_receiver(name_at + 1, end),
                        public,
                        test: doc_only || self.is_test(i),
                        exported,
                        span: self.span(start, end),
                    };
                    self.out.defs.push(def);
                }
                i = end + 1;
                continue;
            }
            match keyword {
                "mod" if self.is_punct(i + 2, "{") => {
                    let end = self.close_of(i + 2);
                    self.items(i + 3, end, None, false);
                    i = end + 1;
                }
                "impl" => {
                    let (body, owner) = self.impl_header(i, to);
                    let end = self.close_of(body);
                    if let Some(owner) = owner {
                        self.items(body + 1, end, Some(&owner), false);
                    }
                    i = end + 1;
                }
                "macro_rules" if self.is_punct(i + 1, "!") => {
                    let open = (i + 2..to).find(|&k| self.is_open(k)).unwrap_or(to);
                    i = self.close_of(open) + 1;
                }
                _ if self.kind(i) == Some(Kind::Ident) && self.is_punct(i + 1, "!") => {
                    let open = (i + 2..to).find(|&k| self.is_open(k)).unwrap_or(to);
                    i = self.close_of(open) + 1;
                }
                "mod" | "use" => i = self.item_end(i, to) + 1,
                _ => i = i.max(start) + 1,
            }
        }
    }

    /// Skip generic bounds such as `F: Fn()` before reading the first parameter.
    fn has_receiver(&self, mut i: usize, end: usize) -> bool {
        let mut angle = 0;
        while i < end {
            match self.text(i) {
                "(" if angle == 0 => break,
                "<" => angle += 1,
                ">" if !self.is_punct(i - 1, "-") => angle -= 1,
                _ if self.is_open(i) => i = self.close_of(i),
                _ => {}
            }
            i += 1;
        }
        i += 1;
        while self.is_punct(i, "#") && self.is_punct(i + 1, "[") {
            i = self.close_of(i + 1) + 1;
        }
        if self.is_punct(i, "&") {
            i += 1;
            if self.kind(i) == Some(Kind::Lifetime) {
                i += 1;
            }
        }
        if self.is_ident(i, "mut") {
            i += 1;
        }
        self.is_ident(i, "self") && self.kind(i + 1) != Some(Kind::PathSep)
    }

    /// Reads the header of the impl block whose `impl` is at `i`: the
    /// index of the brace that opens its body, and the type it is for when
    /// it is an inherent impl, or `None` for a trait impl.
    fn impl_header(&self, i: usize, to: usize) -> (usize, Option<String>) {
        let mut angle = 0i32;
        let mut trait_impl = false;
        let mut last = None;
        let mut where_seen = false;
        let mut k = i + 1;
        while k < to {
            let text = self.text(k);
            match self.kind(k) {
                Some(Kind::Punct) if text == "{" && angle <= 0 => {
                    let owner = (!trait_impl).then_some(last).flatten();
                    return (k, owner);
                }
                Some(Kind::Punct) if text == "<" => angle += 1,
                Some(Kind::Punct) if text == ">" && !self.is_punct(k.wrapping_sub(1), "-") => {
                    angle -= 1;
                }
                Some(Kind::Ident) if text == "where" => where_seen = true,
                Some(Kind::Ident) if text == "for" && angle == 0 && !self.is_punct(k + 1, "<") => {
                    trait_impl = true;
                }
                Some(Kind::Ident) if angle == 0 && !where_seen && !KEYWORDS.contains(&text) => {
                    last = Some(text.trim_start_matches("r#").to_owned());
                }
                _ => {}
            }
            if self.is_open(k) && !self.is_punct(k, "{") {
                k = self.close_of(k) + 1;
                continue;
            }
            k += 1;
        }
        (to.saturating_sub(1), None)
    }

    /// Marks the tokens of every `use` declaration.
    fn mark_uses(&mut self) {
        let n = self.code.len();
        let mut i = 0;
        while i < n {
            if self.is_ident(i, "use") && !self.is_punct(i + 1, "<") {
                let mut end = i + 1;
                while end < n && !self.is_punct(end, ";") {
                    end = if self.is_open(end) {
                        self.close_of(end) + 1
                    } else {
                        end + 1
                    };
                }
                if let Some(range) = self.in_use.get_mut(i..=end.min(n - 1)) {
                    range.fill(true);
                }
                i = end + 1;
                continue;
            }
            i += 1;
        }
    }

    /// Records each `allow(dead_code)` and `expect(dead_code)`, plain or
    /// under `cfg_attr`, with what it covers.
    fn dead_code(&mut self) {
        let n = self.code.len();
        let mut i = 0;
        while i < n {
            if !self.is_punct(i, "#") {
                i += 1;
                continue;
            }
            let inner = self.is_punct(i + 1, "!");
            let open = if inner { i + 2 } else { i + 1 };
            if !self.is_punct(open, "[") {
                i += 1;
                continue;
            }
            let end = self.close_of(open);
            let lint = (open + 1..end).find_map(|k| {
                let word = self.text(k);
                let is_lint = matches!(word, "allow" | "expect")
                    && self.is_punct(k + 1, "(")
                    && (k + 2..self.close_of(k + 1)).any(|j| self.is_ident(j, "dead_code"));
                is_lint.then(|| word.to_owned())
            });
            if let Some(lint) = lint {
                let target = if inner {
                    "the module".to_owned()
                } else {
                    self.covered(end + 1)
                };
                self.out.dead_code.push(DeadCode {
                    line: self.line(i),
                    lint,
                    target,
                    test: self.is_test(i),
                });
            }
            i = end + 1;
        }
    }

    /// What the item, field or statement after an outer attribute is: its
    /// keyword and name, such as `fn draw`, or `field name`.
    fn covered(&self, mut i: usize) -> String {
        while self.is_punct(i, "#") && self.is_punct(i + 1, "[") {
            i = self.close_of(i + 1) + 1;
        }
        if self.is_ident(i, "pub") {
            i += if self.is_punct(i + 1, "(") {
                self.close_of(i + 1) - i + 1
            } else {
                1
            };
        }
        loop {
            match self.text(i) {
                "unsafe" | "async" | "default" => i += 1,
                "const" if self.is_ident(i + 1, "fn") => i += 1,
                "extern" => {
                    i += if self.kind(i + 1) == Some(Kind::Str) {
                        2
                    } else {
                        1
                    }
                }
                _ => break,
            }
        }
        match (self.kind(i), self.kind(i + 1)) {
            (Some(Kind::Ident), Some(Kind::Ident))
                if self.is_ident(i, "static") && self.is_ident(i + 1, "mut") =>
            {
                format!("static {}", self.text(i + 2))
            }
            (Some(Kind::Ident), Some(Kind::Ident)) => {
                format!("{} {}", self.text(i), self.text(i + 1))
            }
            (Some(Kind::Ident), _) if self.is_punct(i + 1, ":") => {
                format!("field {}", self.text(i))
            }
            (Some(Kind::Ident), _) => format!("variant {}", self.text(i)),
            _ => "the next item".to_owned(),
        }
    }

    /// The item spans are disjoint and in source order. Trait impls
    /// contribute no items, so their calls keep the ordinary rules.
    fn owner_at(&self, at: usize) -> Option<&str> {
        let defs = &self.out.defs;
        let i = defs.partition_point(|d| d.span.1 <= at);
        defs.get(i).filter(|d| d.span.0 <= at)?.owner.as_deref()
    }

    /// Records each name the code mentions, outside `use` declarations and
    /// the names of the file's own items.
    fn mentions(&mut self, strings_mention: bool) {
        let mut attribute_end = 0;
        for i in 0..self.code.len() {
            if self.is_punct(i, "#") {
                let open = if self.is_punct(i + 1, "!") {
                    i + 2
                } else {
                    i + 1
                };
                if self.is_punct(open, "[") {
                    attribute_end = self.close_of(open);
                }
            }
            match self.kind(i) {
                Some(Kind::Str) if strings_mention || i < attribute_end => {
                    self.string_mentions(i);
                }
                Some(Kind::Str) => self.format_mentions(i),
                Some(Kind::Ident) if !self.in_use[i] && !self.def_name[i] => {
                    let name = self.text(i).trim_start_matches("r#");
                    if KEYWORDS.contains(&name) {
                        continue;
                    }
                    // `.name` is a method or a field, and `..name` a range.
                    let dot =
                        i > 0 && self.is_punct(i - 1, ".") && !(i > 1 && self.is_punct(i - 2, "."));
                    let path = i > 0 && self.kind(i - 1) == Some(Kind::PathSep);
                    let on_self = i > 1
                        && ((dot && self.is_ident(i - 2, "self"))
                            || (path && self.is_ident(i - 2, "Self")));
                    let context = if on_self && let Some(owner) = self.owner_at(self.code[i].start)
                    {
                        Context::OnSelf {
                            owner: owner.to_owned(),
                            dot,
                        }
                    } else if dot {
                        Context::Dot
                    } else if path {
                        let q = if i > 1 && self.kind(i - 2) == Some(Kind::Ident) {
                            self.text(i - 2).to_owned()
                        } else {
                            String::new()
                        };
                        Context::Path(q)
                    } else {
                        Context::Bare
                    };
                    self.out.mentions.push(Mention {
                        name: name.to_owned(),
                        context,
                        at: self.code[i].start,
                        test: self.is_test(i),
                    });
                }
                _ => {}
            }
        }
    }

    /// Records each inline format argument of the string literal at `i`,
    /// `{NAME}` or `{NAME:spec}`, as a bare mention: `format!("{LIMIT}")`
    /// names the constant `LIMIT`. `{{` is a literal brace.
    fn format_mentions(&mut self, i: usize) {
        let text = self.text(i);
        let at = self.code[i].start;
        let test = self.is_test(i);
        let mut names = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            let after = &rest[open + 1..];
            if let Some(stripped) = after.strip_prefix('{') {
                rest = stripped;
                continue;
            }
            let end = after
                .find(|c: char| !(c == '_' || c.is_alphanumeric()))
                .unwrap_or(after.len());
            let name = &after[..end];
            let closes = after[end..].starts_with('}') || after[end..].starts_with(':');
            if closes
                && name
                    .chars()
                    .next()
                    .is_some_and(|c| c == '_' || c.is_alphabetic())
            {
                names.push(name.to_owned());
            }
            rest = &after[end..];
        }
        for name in names {
            self.out.mentions.push(Mention {
                name,
                context: Context::Bare,
                at,
                test,
            });
        }
    }

    /// Records each identifier inside the string literal at `i` as a bare
    /// mention, as an attribute such as `#[serde(default = "path::f")]`
    /// names a function.
    fn string_mentions(&mut self, i: usize) {
        let text = self.text(i);
        let at = self.code[i].start;
        let test = self.is_test(i);
        for word in text.split(|c: char| !(c == '_' || c.is_alphanumeric())) {
            if word
                .chars()
                .next()
                .is_some_and(|c| c == '_' || c.is_alphabetic())
            {
                self.out.mentions.push(Mention {
                    name: word.to_owned(),
                    context: Context::Bare,
                    at,
                    test,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defs(src: &str) -> Vec<(String, ItemKind, bool)> {
        read(src, &[], false, false)
            .defs
            .into_iter()
            .map(|d| (d.full_name(), d.kind, d.public))
            .collect()
    }

    #[test]
    fn items_at_the_top_in_modules_and_in_inherent_impls() {
        let src = r#"
pub fn a() {}
pub(crate) fn b() {}
pub const C: u8 = 1;
pub static mut D: u8 = 2;
pub struct E(u8);
pub enum F { G }
pub trait H { fn h(&self); }
pub type I = u8;
pub mod m { pub fn j() {} }
impl E { pub fn k(&self) {} pub const L: u8 = 3; }
impl<T: Clone> Wrap<T> where T: Copy { pub fn w() {} }
impl H for E { fn h(&self) {} }
impl<'a> std::fmt::Display for E { fn fmt(&self) {} }
pub const unsafe fn n() {}
extern "C" { pub fn o(); }
#[unsafe(no_mangle)]
pub extern "C" fn p() {}
macro_rules! q { () => { pub fn r() {} } }
"#;
        let got = defs(src);
        let names: Vec<&str> = got.iter().map(|d| d.0.as_str()).collect();
        assert_eq!(
            names,
            [
                "a", "b", "C", "D", "E", "F", "H", "I", "j", "E::k", "E::L", "Wrap::w", "n", "o",
                "p"
            ]
        );
        assert!(!got[1].2, "pub(crate) is not bare pub");
        assert_eq!(got[9].1, ItemKind::Method);
        let all = read(src, &[], false, false);
        let exported: Vec<&str> = all
            .defs
            .iter()
            .filter(|d| d.exported)
            .map(|d| d.name.as_str())
            .collect();
        assert_eq!(exported, ["o", "p"]);
        let doc = read(
            "#[cfg(doctest)]\npub struct Page;\n#[cfg(doc)]\npub fn d() {}\n",
            &[],
            false,
            false,
        );
        assert!(
            doc.defs.iter().all(|d| d.test),
            "an item only rustdoc sees is no item of the code"
        );
    }

    #[test]
    fn mentions_and_their_contexts() {
        let src = "use a::b::Thing;\nfn f() { let x = Thing::new(); x.go(); helper(); <T as Tr>::m(); for _ in 0..LIMIT {} }\n#[serde(default = \"x::fill\")]\nstruct S;\n";
        let m = read(src, &[], false, false).mentions;
        let find = |n: &str| m.iter().find(|x| x.name == n).map(|x| x.context.clone());
        assert_eq!(find("Thing"), Some(Context::Bare));
        assert_eq!(find("new"), Some(Context::Path("Thing".into())));
        assert_eq!(find("go"), Some(Context::Dot));
        assert_eq!(find("helper"), Some(Context::Bare));
        assert_eq!(find("m"), Some(Context::Path(String::new())));
        assert_eq!(find("fill"), Some(Context::Bare));
        assert_eq!(find("LIMIT"), Some(Context::Bare), "a range is no field");
        assert_eq!(find("b"), None, "a use declaration mentions nothing");
        assert_eq!(find("f"), None, "an item's own name is not a mention");
        assert_eq!(m.iter().filter(|x| x.name == "Thing").count(), 1);
    }

    #[test]
    fn dead_code_attributes_and_what_they_cover() {
        let src = "#![allow(dead_code)]\n#[allow(dead_code)]\npub fn a() {}\nstruct S {\n    #[expect(dead_code, reason = \"x\")]\n    f: u8,\n}\n#[cfg_attr(test, allow(unused, dead_code))]\n#[derive(Debug)]\npub(crate) struct T;\n#[allow(unused)]\nfn b() {}\n#[allow(dead_code)]\npub(crate) const C: u8 = 1;\nenum E {\n    #[allow(dead_code)]\n    V(u8),\n}\n";
        let d = read(src, &[], false, false).dead_code;
        let got: Vec<(u32, &str, &str)> = d
            .iter()
            .map(|x| (x.line, x.lint.as_str(), x.target.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                (1, "allow", "the module"),
                (2, "allow", "fn a"),
                (5, "expect", "field f"),
                (8, "allow", "struct T"),
                (13, "allow", "const C"),
                (16, "allow", "variant V"),
            ]
        );
    }
}
