//! A lexer for the tokens of Rust source that the check needs: comments,
//! string literals of every kind, character literals and lifetimes,
//! identifiers, numbers and punctuation. It never fails. Text it cannot
//! read, such as an unterminated string at the end of a file, becomes the
//! longest token it can make, so a file the compiler would refuse still
//! yields tokens.
//!
//! References:
//! - ADR-1514 D4: the tool reads the source with a lexer of its own, so it
//!   depends on no crate and builds nothing.

/// What a token is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An identifier or keyword, a raw identifier `r#name` included.
    Ident,
    /// A lifetime or a loop label, such as `'a` or `'outer`.
    Lifetime,
    /// A string literal: `"…"`, `r#"…"#`, `b"…"`, `br"…"`, `c"…"` or `cr"…"`.
    Str,
    /// A character or byte literal, such as `'a'`, `'\n'` or `b'x'`.
    Char,
    /// A number, with its suffix.
    Num,
    /// A comment that runs to the end of its line, doc comments included.
    LineComment,
    /// A comment between `/*` and `*/`, which may nest.
    BlockComment,
    /// `::`, which paths are made of.
    PathSep,
    /// Any other character of punctuation, one character a token.
    Punct,
}

/// One token: its kind, where it is in the source, and the lines it
/// starts and ends on, counted from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
    pub line: u32,
    pub end_line: u32,
}

impl Token {
    /// The token's text in `src`.
    pub fn text<'a>(&self, src: &'a str) -> &'a str {
        src.get(self.start..self.end).unwrap_or("")
    }

    /// Whether the token is the punctuation character `c`.
    pub fn is_punct(&self, src: &str, c: char) -> bool {
        self.kind == Kind::Punct && self.text(src).starts_with(c)
    }

    /// Whether the token is the identifier or keyword `word`.
    pub fn is_ident(&self, src: &str, word: &str) -> bool {
        self.kind == Kind::Ident && self.text(src) == word
    }

    /// Whether the token is a comment.
    pub fn is_comment(&self) -> bool {
        matches!(self.kind, Kind::LineComment | Kind::BlockComment)
    }
}

/// The tokens of `src`, in order, whitespace left out.
pub fn tokens(src: &str) -> Vec<Token> {
    let mut lexer = Lexer {
        src,
        bytes: src.as_bytes(),
        at: 0,
        line: 1,
        out: Vec::new(),
    };
    lexer.run();
    lexer.out
}

struct Lexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    at: usize,
    line: u32,
    out: Vec<Token>,
}

impl Lexer<'_> {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.src.get(self.at..)?.chars().nth(ahead)
    }

    fn byte(&self, at: usize) -> u8 {
        self.bytes.get(at).copied().unwrap_or(0)
    }

    /// Moves past one character, counting the lines it ends.
    fn bump(&mut self) -> Option<char> {
        let c = self.peek(0)?;
        self.at += c.len_utf8();
        if c == '\n' {
            self.line += 1;
        }
        Some(c)
    }

    fn push(&mut self, kind: Kind, start: usize, line: u32) {
        self.out.push(Token {
            kind,
            start,
            end: self.at,
            line,
            end_line: self.line,
        });
    }

    fn run(&mut self) {
        while let Some(c) = self.peek(0) {
            let start = self.at;
            let line = self.line;
            if c.is_whitespace() {
                self.bump();
            } else if c == '/' && self.peek(1) == Some('/') {
                while self.peek(0).is_some_and(|c| c != '\n') {
                    self.bump();
                }
                self.push(Kind::LineComment, start, line);
            } else if c == '/' && self.peek(1) == Some('*') {
                self.block_comment();
                self.push(Kind::BlockComment, start, line);
            } else if let Some(kind) = self.prefixed_literal() {
                self.push(kind, start, line);
            } else if c == '"' {
                self.bump();
                self.quoted('"');
                self.push(Kind::Str, start, line);
            } else if c == '\'' {
                let kind = self.quote();
                self.push(kind, start, line);
            } else if is_ident_start(c) {
                self.ident();
                self.push(Kind::Ident, start, line);
            } else if c.is_ascii_digit() {
                self.number();
                self.push(Kind::Num, start, line);
            } else if c == ':' && self.peek(1) == Some(':') {
                self.bump();
                self.bump();
                self.push(Kind::PathSep, start, line);
            } else {
                self.bump();
                self.push(Kind::Punct, start, line);
            }
        }
    }

    fn block_comment(&mut self) {
        self.bump();
        self.bump();
        let mut depth = 1;
        while depth > 0 {
            match (self.peek(0), self.peek(1)) {
                (Some('/'), Some('*')) => {
                    self.bump();
                    self.bump();
                    depth += 1;
                }
                (Some('*'), Some('/')) => {
                    self.bump();
                    self.bump();
                    depth -= 1;
                }
                (Some(_), _) => {
                    self.bump();
                }
                (None, _) => break,
            }
        }
    }

    /// A literal that starts with a prefix, `b`, `c`, `r`, `br` or `cr`, or a
    /// raw identifier `r#name`. Leaves the position where it was and returns
    /// `None` when the letters are an ordinary identifier.
    fn prefixed_literal(&mut self) -> Option<Kind> {
        let s = self.at;
        let b = |i: usize| self.byte(s + i);
        let (prefix, raw) = match (b(0), b(1), b(2)) {
            (b'b' | b'c', b'r', b'"' | b'#') => (2, true),
            (b'r', b'"' | b'#', _) => (1, true),
            (b'b' | b'c', b'"', _) => (1, false),
            (b'b', b'\'', _) => {
                self.at += 1;
                return Some(self.quote());
            }
            _ => return None,
        };
        if raw {
            let mut hashes = 0;
            while b(prefix + hashes) == b'#' {
                hashes += 1;
            }
            if b(prefix + hashes) != b'"' {
                // `r#name`, a raw identifier, or `r#` before something else.
                if b(0) == b'r' && hashes == 1 && is_ident_start(char::from(b(2))) {
                    self.at += 2;
                    self.ident();
                    return Some(Kind::Ident);
                }
                return None;
            }
            self.at += prefix + hashes + 1;
            self.raw_body(hashes);
        } else {
            self.at += prefix + 1;
            self.quoted('"');
        }
        Some(Kind::Str)
    }

    /// The rest of a raw string after its opening quote: up to a quote
    /// followed by `hashes` hashes.
    fn raw_body(&mut self, hashes: usize) {
        while let Some(c) = self.bump() {
            if c == '"' && (0..hashes).all(|i| self.byte(self.at + i) == b'#') {
                self.at += hashes;
                return;
            }
        }
    }

    /// The rest of a quoted literal after its opening quote, escapes
    /// skipped, up to the closing `close`.
    fn quoted(&mut self, close: char) {
        while let Some(c) = self.bump() {
            if c == '\\' {
                self.bump();
            } else if c == close {
                return;
            }
        }
    }

    /// A character literal or a lifetime, from its `'`.
    fn quote(&mut self) -> Kind {
        self.bump();
        match (self.peek(0), self.peek(1)) {
            (Some('\\'), _) => {
                self.quoted('\'');
                Kind::Char
            }
            (Some(_), Some('\'')) => {
                self.bump();
                self.bump();
                Kind::Char
            }
            (Some(c), _) if is_ident_start(c) => {
                self.ident();
                Kind::Lifetime
            }
            _ => Kind::Punct,
        }
    }

    fn ident(&mut self) {
        while self.peek(0).is_some_and(is_ident_continue) {
            self.bump();
        }
    }

    /// A number with its suffix, a fraction that follows a `.` included,
    /// but not the `..` of a range or the `.` of a method call.
    fn number(&mut self) {
        let mut prev = '0';
        loop {
            match self.peek(0) {
                Some(c) if is_ident_continue(c) => {
                    prev = c;
                    self.bump();
                }
                Some('+' | '-')
                    if matches!(prev, 'e' | 'E')
                        && self.peek(1).is_some_and(|c| c.is_ascii_digit()) =>
                {
                    self.bump();
                }
                Some('.') if self.peek(1).is_some_and(|c| c.is_ascii_digit()) => {
                    prev = '.';
                    self.bump();
                }
                _ => return,
            }
        }
    }
}

fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_ident_continue(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// A string literal's text as the program sees it, escapes turned into
/// the characters they stand for. A `\` at the end of a line takes out the
/// line break and the blanks after it, as Rust does.
pub fn value(literal: &str) -> String {
    let (body, raw) = body(literal);
    if raw {
        return body.to_owned();
    }
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('0') => out.push('\0'),
            Some('x') => {
                let hex: String = chars.by_ref().take(2).collect();
                if let Some(c) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(c);
                }
            }
            Some('u') => {
                let mut hex = String::new();
                for c in chars.by_ref() {
                    match c {
                        '{' => {}
                        '}' => break,
                        c => hex.push(c),
                    }
                }
                if let Some(c) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(c);
                }
            }
            Some('\n') => {
                while chars.peek().is_some_and(|c| c.is_whitespace()) {
                    chars.next();
                }
            }
            Some(c) => out.push(c),
            None => {}
        }
    }
    out
}

/// A string literal's text with its escape sequences taken out, which the
/// rule for what reads as words reads.
pub fn without_escapes(literal: &str) -> String {
    let (body, raw) = body(literal);
    if raw {
        return body.to_owned();
    }
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('x') => {
                chars.next();
                chars.next();
            }
            Some('u') => {
                for c in chars.by_ref() {
                    if c == '}' {
                        break;
                    }
                }
            }
            Some('\n') => {
                while chars.peek().is_some_and(|c| c.is_whitespace()) {
                    chars.next();
                }
            }
            _ => {}
        }
    }
    out
}

/// Whether a string literal holds a line break: one written in the source,
/// a `\n` or `\r` escape, or a `\` that continues the literal on the next
/// line.
pub fn has_line_break(literal: &str) -> bool {
    let (body, raw) = body(literal);
    if body.contains('\n') || body.contains('\r') {
        return true;
    }
    if raw {
        return false;
    }
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        if c == '\\' && matches!(chars.next(), Some('n' | 'r')) {
            return true;
        }
    }
    false
}

/// The text between a string literal's quotes, and whether it is raw.
fn body(literal: &str) -> (&str, bool) {
    let open = literal.find('"').unwrap_or(0);
    let prefix = literal.get(..open).unwrap_or("");
    let raw = prefix.contains('r');
    let hashes = prefix.matches('#').count();
    let start = open + 1;
    let end = literal.len().saturating_sub(hashes + 1).max(start);
    (literal.get(start..end).unwrap_or(""), raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(src: &str) -> Vec<(Kind, &str)> {
        tokens(src).iter().map(|t| (t.kind, t.text(src))).collect()
    }

    #[test]
    fn literals_of_every_kind_are_one_token() {
        let src = r####"a "x\"y" r"raw" r#"a "q" b"# b"by" br##"x"#y"## c"c" cr#"c"# 'c' '\'' b'\n' '\u{1F600}'"####;
        let got = kinds(src);
        let want = [
            (Kind::Ident, "a"),
            (Kind::Str, r#""x\"y""#),
            (Kind::Str, r#"r"raw""#),
            (Kind::Str, r##"r#"a "q" b"#"##),
            (Kind::Str, r#"b"by""#),
            (Kind::Str, r###"br##"x"#y"##"###),
            (Kind::Str, r#"c"c""#),
            (Kind::Str, r##"cr#"c"#"##),
            (Kind::Char, "'c'"),
            (Kind::Char, r"'\''"),
            (Kind::Char, r"b'\n'"),
            (Kind::Char, r"'\u{1F600}'"),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn lifetimes_labels_and_raw_identifiers_are_not_literals() {
        let src = "fn f<'a>(x: &'a str) { 'outer: loop { break 'outer; } r#type }";
        let got = kinds(src);
        assert!(got.contains(&(Kind::Lifetime, "'a")));
        assert!(got.contains(&(Kind::Lifetime, "'outer")));
        assert!(got.contains(&(Kind::Ident, "r#type")));
        assert!(!got.iter().any(|(k, _)| *k == Kind::Char || *k == Kind::Str));
    }

    #[test]
    fn comments_nest_and_hide_quotes() {
        let src = "/* a /* \"b */ c' */ x // \"d\n\"e\"";
        let got = kinds(src);
        assert_eq!(
            got,
            [
                (Kind::BlockComment, "/* a /* \"b */ c' */"),
                (Kind::Ident, "x"),
                (Kind::LineComment, "// \"d"),
                (Kind::Str, "\"e\""),
            ]
        );
    }

    #[test]
    fn paths_numbers_and_ranges() {
        let src = "crate::words::X 1..2 1.5e-3 0x1f_u8 t.0.1";
        let got = kinds(src);
        assert_eq!(
            &got[..5],
            &[
                (Kind::Ident, "crate"),
                (Kind::PathSep, "::"),
                (Kind::Ident, "words"),
                (Kind::PathSep, "::"),
                (Kind::Ident, "X"),
            ]
        );
        assert!(got.contains(&(Kind::Num, "1")));
        assert!(got.contains(&(Kind::Num, "1.5e-3")));
        assert!(got.contains(&(Kind::Num, "0x1f_u8")));
    }

    #[test]
    fn lines_are_counted_through_literals_and_comments() {
        let src = "a\n\"b\nc\"\n/* d\n */ e";
        let t = tokens(src);
        assert_eq!((t[0].line, t[1].line, t[1].end_line), (1, 2, 3));
        assert_eq!((t[2].line, t[3].line), (4, 5));
    }

    #[test]
    fn a_literal_s_value_and_its_text_without_escapes() {
        assert_eq!(value(r#""a\"b\n\x41\u{e9}""#), "a\"b\nAé");
        assert_eq!(value("\"one \\\n    two\""), "one two");
        assert_eq!(value(r##"r#"a\n"#"##), r"a\n");
        assert_eq!(without_escapes(r#""a\tb\x1b[0m""#), "ab[0m");
        assert!(has_line_break(r#""a\nb""#));
        assert!(has_line_break("\"a\nb\""));
        assert!(has_line_break("\"a \\\n b\""));
        assert!(!has_line_break(r##"r#"a\nb"#"##));
        assert!(!has_line_break(r#""a\\nb""#));
    }
}
