//! vtium's test repository: the visual test cases that every tier runs.
//!
//! A test case is a fixture, the bytes a test writes to the terminal, with
//! its title, the requirements it traces to, its expected result and what
//! a failure looks like. Each lives in a file of its own under `cases/`,
//! and `cases/cases.list` names them in the order the tiers run them. The
//! build compiles the files into the library, so [`cases`] needs no file at
//! run time. `README.md` beside this crate describes the file format.
//!
//! A fixture is at most 40 columns by 25 rows, unless its test case gives
//! a reason for a larger size, so a small console shows one test case and
//! an 80-column console shows two side by side. A fixture is a list of
//! rows, each written at its row's first column, so a run view places a
//! test case anywhere on a grid with [`Fixture::placed`].
//!
//! References:
//! - ADR-1503 D11 decides the one test repository, what a test case holds,
//!   its size of 40 by 25, and that a test case narrows its test
//!   configurations only with a reason.
//! - ADR-1517 D5 decides that the test card's tests are test cases, and
//!   that the VT review asks one question for each of them.

use std::fmt;
use std::sync::OnceLock;

/// The widest fixture a test case may have without a reason.
pub const MAX_COLS: usize = 40;
/// The tallest fixture a test case may have without a reason.
pub const MAX_ROWS: usize = 25;

/// The committed test cases, each its id and its file's text, in the order
/// `cases/cases.list` gives.
const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/cases.rs"));

/// One test case of the repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestCase {
    /// The path of its file under `cases/`, without the extension, such as
    /// `attributes/strike`.
    pub id: String,
    /// The words a run view draws above the fixture, which name the test
    /// case for the tester.
    pub title: String,
    /// The requirements it verifies, from its file's covers field: rows of
    /// ADR-1000's tables by their ids, such as `sgr.strike`, or numbered
    /// decisions of a record, such as `ADR-1004 D6`. Empty for an orphan
    /// test, which verifies none yet.
    pub requirements: Vec<String>,
    /// What the fixture looks like when vtium draws it right.
    pub expected: String,
    /// What it looks like when vtium draws it wrong. The tester passes the
    /// test case when it looks as `expected` says and shows none of this.
    pub fail: String,
    /// Why the test case runs alone, never beside another: it changes the
    /// whole screen, or the grid's edges are what it judges. A run view
    /// draws an isolated test case from the grid's left edge, or with its
    /// last column on the grid's last when `right_edge` gives the reason.
    pub isolated: Option<String>,
    /// Whether the fixture judges the grid's right edge, so a run view draws
    /// it alone with its last column on the grid's last column.
    pub right_edge: bool,
    /// The test configurations it runs in, when it runs in fewer than all,
    /// with the reason; `None` for every configuration.
    pub configurations: Option<Narrowed>,
    /// The columns and rows the fixture draws in.
    pub size: Size,
    /// Why the fixture is larger than 40 by 25, when it is.
    pub size_reason: Option<String>,
    pub fixture: Fixture,
}

/// The test configurations a test case keeps, and why it keeps only them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Narrowed {
    pub names: Vec<String>,
    pub reason: String,
}

/// A fixture's size in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub cols: usize,
    pub rows: usize,
}

/// The bytes a test case writes to the terminal, as rows that each start at
/// their row's first column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fixture {
    rows: Vec<Row>,
}

/// One row of a fixture: the row it starts on, from 1, and its text.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    row: usize,
    text: Vec<Piece>,
}

/// A run of a row's text: bytes as written, or the grid's row or column,
/// from 1, of the fixture's row or column `n`, which depends on where the
/// fixture is placed.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    Bytes(Vec<u8>),
    Row(usize),
    Col(usize),
}

impl Fixture {
    /// The fixture's bytes with its top left cell on the grid's row `top`
    /// and column `left`, each from 0: each row moved to with CUP, its
    /// text, and SGR 0, so no row's attributes reach the next. `placed(0,
    /// 0)` gives the bytes for a terminal of the fixture's own.
    pub fn placed(&self, top: usize, left: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for row in &self.rows {
            out.extend(format!("\x1b[{};{}H", top + row.row, left + 1).bytes());
            for piece in &row.text {
                match piece {
                    Piece::Bytes(b) => out.extend(b),
                    Piece::Row(n) => out.extend((top + n).to_string().bytes()),
                    Piece::Col(n) => out.extend((left + n).to_string().bytes()),
                }
            }
            out.extend(b"\x1b[m");
        }
        out
    }
}

/// The committed test cases, in the order `cases/cases.list` gives.
///
/// # Panics
///
/// When a committed file is malformed, with its file and line; this
/// crate's tests parse every committed file, so a build that passed them
/// never panics here.
pub fn cases() -> &'static [TestCase] {
    static CASES: OnceLock<Vec<TestCase>> = OnceLock::new();
    CASES.get_or_init(|| {
        FILES
            .iter()
            .map(|(id, text)| parse(id, text).unwrap_or_else(|e| panic!("{e}")))
            .collect()
    })
}

/// Why a test case's file cannot be read: its path, its line from 1, and
/// what is wrong there.
#[derive(Debug, PartialEq, Eq)]
struct Error {
    id: String,
    line: usize,
    message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "tools/testcases/cases/{}.testcase:{}: {}",
            self.id, self.line, self.message
        )
    }
}

/// The fields of a test case's header, each named once before `fixture:`.
const FIELDS: [&str; 10] = [
    "title",
    "covers",
    "expected",
    "fail",
    "isolated",
    "right-edge",
    "configurations",
    "configurations-reason",
    "size",
    "size-reason",
];

/// A field every test case names.
const REQUIRED: [&str; 5] = ["title", "covers", "expected", "fail", "size"];

/// The test case `id` from its file's `text`, or the first fault in it.
fn parse(id: &str, text: &str) -> Result<TestCase, Error> {
    let fault = |line: usize, message: String| Error {
        id: id.to_owned(),
        line,
        message,
    };
    let mut fields: Vec<(&str, &str, usize)> = Vec::new();
    let mut lines = text.lines().enumerate().map(|(i, l)| (i + 1, l));
    let mut fixture_at = None;
    for (n, line) in lines.by_ref() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "fixture:" {
            fixture_at = Some(n);
            break;
        }
        let Some((key, value)) = line.split_once(':') else {
            return Err(fault(n, format!("{line:?} is no field: write NAME: VALUE")));
        };
        let value = value.trim();
        if !FIELDS.contains(&key) {
            return Err(fault(n, format!("no field is named {key:?}")));
        }
        if value.is_empty() {
            return Err(fault(n, format!("{key} has no value")));
        }
        if fields.iter().any(|&(k, _, _)| k == key) {
            return Err(fault(n, format!("{key} is named twice")));
        }
        fields.push((key, value, n));
    }
    let end = text.lines().count().max(1);
    let Some(fixture_at) = fixture_at else {
        return Err(fault(end, "the file has no fixture: line".to_owned()));
    };
    if let Some(missing) = REQUIRED
        .iter()
        .find(|r| !fields.iter().any(|(k, _, _)| k == *r))
    {
        return Err(fault(fixture_at, format!("the test case has no {missing}")));
    }
    let field = |key: &str| {
        fields
            .iter()
            .find(|(k, _, _)| *k == key)
            .map(|&(_, v, n)| (v, n))
    };
    let value = |key: &str| field(key).map(|(v, _)| v.to_owned());
    let (size_text, size_line) = field("size").expect("required");
    let size = size_of(size_text).ok_or_else(|| {
        fault(
            size_line,
            format!("size {size_text:?} is no size: write COLSxROWS, such as 40x6"),
        )
    })?;
    let larger = size.cols > MAX_COLS || size.rows > MAX_ROWS;
    let size_reason = match (larger, field("size-reason")) {
        (true, None) => {
            return Err(fault(
                size_line,
                format!(
                    "the fixture is {}x{}, larger than {MAX_COLS}x{MAX_ROWS}: fit it, or say why in size-reason",
                    size.cols, size.rows
                ),
            ));
        }
        (false, Some((_, n))) => {
            return Err(fault(
                n,
                format!("size-reason for a fixture within {MAX_COLS}x{MAX_ROWS}"),
            ));
        }
        (_, reason) => reason.map(|(why, _)| why.to_owned()),
    };
    let requirements = list(&value("covers").expect("required"));
    let requirements = match requirements.as_slice() {
        [none] if none == "none" => Vec::new(),
        _ if requirements.iter().any(|c| c == "none") => {
            let (_, n) = field("covers").expect("required");
            return Err(fault(n, "none stands alone, for an orphan test".to_owned()));
        }
        _ => requirements,
    };
    let configurations = match (field("configurations"), field("configurations-reason")) {
        (None, None) => None,
        (Some((names, _)), Some((reason, _))) => Some(Narrowed {
            names: list(names),
            reason: reason.to_owned(),
        }),
        (Some((_, n)), None) => {
            return Err(fault(
                n,
                "configurations needs configurations-reason".to_owned(),
            ));
        }
        (None, Some((_, n))) => {
            return Err(fault(
                n,
                "configurations-reason with no configurations".to_owned(),
            ));
        }
    };
    let (isolated, right_edge) = match (value("isolated"), value("right-edge")) {
        (Some(_), Some(_)) => {
            let (_, n) = field("right-edge").expect("named");
            return Err(fault(
                n,
                "right-edge already isolates the test case".to_owned(),
            ));
        }
        (Some(why), None) => (Some(why), false),
        (None, Some(why)) => (Some(why), true),
        (None, None) => (None, false),
    };
    let mut rows: Vec<Row> = Vec::new();
    for (n, line) in lines {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if line.ends_with([' ', '\t']) {
            return Err(fault(
                n,
                "a row ends in a space: write a final space as \\x20".to_owned(),
            ));
        }
        let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
        let text = pieces(rest, size).map_err(|m| fault(n, m))?;
        if head == "+" {
            let Some(last) = rows.last_mut() else {
                return Err(fault(n, "a + line continues no row".to_owned()));
            };
            last.text.extend(text);
            continue;
        }
        let row = head.parse::<usize>().map_err(|_| {
            fault(
                n,
                format!("{head:?} is no row: start a line with its row, from 1, or +"),
            )
        })?;
        if !(1..=size.rows).contains(&row) {
            return Err(fault(
                n,
                format!("row {row} is outside the fixture's {} rows", size.rows),
            ));
        }
        rows.push(Row { row, text });
    }
    if rows.is_empty() {
        return Err(fault(end, "the fixture has no row".to_owned()));
    }
    Ok(TestCase {
        id: id.to_owned(),
        title: value("title").expect("required"),
        requirements,
        expected: value("expected").expect("required"),
        fail: value("fail").expect("required"),
        isolated,
        right_edge,
        configurations,
        size,
        size_reason,
        fixture: Fixture { rows },
    })
}

/// A size written `COLSxROWS`, each above 0.
fn size_of(text: &str) -> Option<Size> {
    let (cols, rows) = text.split_once('x')?;
    let (cols, rows) = (cols.parse().ok()?, rows.parse().ok()?);
    (cols > 0 && rows > 0).then_some(Size { cols, rows })
}

/// The items of a list parted by commas, each trimmed.
fn list(text: &str) -> Vec<String> {
    text.split(',').map(|s| s.trim().to_owned()).collect()
}

/// A row's text as its pieces: `\e` is ESC, `\\` a backslash, `\{` a brace,
/// `\xHH` an ASCII byte, `\u{H...}` a character, `{row N}` and `{col N}`
/// the grid's row and column of the fixture's row or column N, and every
/// other character itself.
fn pieces(text: &str, size: Size) -> Result<Vec<Piece>, String> {
    let mut out = Vec::new();
    let mut bytes = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => match chars.next().map(|(_, c)| c) {
                Some('e') => bytes.push(0x1b),
                Some('\\') => bytes.push(b'\\'),
                Some('{') => bytes.push(b'{'),
                Some('x') => {
                    let hex: String = chars.by_ref().take(2).map(|(_, c)| c).collect();
                    match u8::from_str_radix(&hex, 16) {
                        Ok(b) if hex.len() == 2 && b < 0x80 => bytes.push(b),
                        _ => {
                            return Err(format!(
                                "\\x{hex} is no ASCII byte: write two hex digits below 80"
                            ));
                        }
                    }
                }
                Some('u') => {
                    let rest = &text[at + 2..];
                    let close = rest.find('}').filter(|_| rest.starts_with('{'));
                    let ch = close
                        .and_then(|end| u32::from_str_radix(&rest[1..end], 16).ok())
                        .and_then(char::from_u32);
                    let (Some(end), Some(ch)) = (close, ch) else {
                        return Err(
                            "\\u takes a character's hex digits in braces, such as \\u{301}"
                                .to_owned(),
                        );
                    };
                    let mut buf = [0; 4];
                    bytes.extend(ch.encode_utf8(&mut buf).bytes());
                    for _ in 0..=end {
                        chars.next();
                    }
                }
                other => {
                    let what = other.map_or("the end of the line".to_owned(), |c| format!("\\{c}"));
                    return Err(format!(
                        "{what} is no escape: write \\e, \\\\, \\{{, \\xHH or \\u{{H}}"
                    ));
                }
            },
            '{' => {
                let rest = &text[at + 1..];
                let Some(end) = rest.find('}') else {
                    return Err("{ opens no placeholder: write \\{ for a brace".to_owned());
                };
                let (axis, n) = rest[..end].split_once(' ').unwrap_or((&rest[..end], ""));
                let (piece, most) = match (axis, n.parse::<usize>()) {
                    ("row", Ok(n)) => (Piece::Row(n), size.rows),
                    ("col", Ok(n)) => (Piece::Col(n), size.cols),
                    _ => {
                        return Err(format!(
                            "{{{}}} is no placeholder: write {{row N}} or {{col N}}, or \\{{ for a brace",
                            &rest[..end]
                        ));
                    }
                };
                let n = match &piece {
                    Piece::Row(n) | Piece::Col(n) => *n,
                    Piece::Bytes(_) => unreachable!(),
                };
                if !(1..=most).contains(&n) {
                    return Err(format!(
                        "{{{axis} {n}}} is outside the fixture's {most} {axis}s"
                    ));
                }
                if !bytes.is_empty() {
                    out.push(Piece::Bytes(std::mem::take(&mut bytes)));
                }
                out.push(piece);
                for _ in 0..=end {
                    chars.next();
                }
            }
            c => {
                let mut buf = [0; 4];
                bytes.extend(c.encode_utf8(&mut buf).bytes());
            }
        }
    }
    if !bytes.is_empty() {
        out.push(Piece::Bytes(bytes));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A well formed test case's file of size `size`, with `fixture` as
    /// its fixture's lines.
    fn file(size: &str, fixture: &str) -> String {
        with("size", size, fixture)
    }

    /// A well formed test case's file with `fixture` as its fixture's
    /// lines, its field `name` taking `value`.
    fn with(name: &str, value: &str, fixture: &str) -> String {
        let fields = [
            ("title", "A title"),
            ("covers", "sgr.strike"),
            ("expected", "right"),
            ("fail", "wrong"),
            ("size", "40x1"),
        ];
        let mut text: String = fields
            .iter()
            .map(|&(k, v)| format!("{k}: {}\n", if k == name { value } else { v }))
            .collect();
        text.push_str("fixture:\n");
        text.push_str(fixture);
        text
    }

    #[test]
    fn every_committed_test_case_parses() {
        for (id, text) in FILES {
            if let Err(e) = parse(id, text) {
                panic!("{e}");
            }
        }
        assert_eq!(cases().len(), FILES.len());
    }

    // Every file under cases/ is a test case the list names, and the list
    // names each id once, so no file sits there that no tier runs.
    #[test]
    fn the_list_names_every_file_once() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("cases");
        let mut files = Vec::new();
        let mut walk = vec![dir.clone()];
        while let Some(d) = walk.pop() {
            for entry in std::fs::read_dir(&d).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk.push(path);
                } else if path.extension().is_some_and(|e| e == "testcase") {
                    let rel = path.strip_prefix(&dir).unwrap().with_extension("");
                    files.push(rel.to_string_lossy().into_owned());
                }
            }
        }
        files.sort();
        let mut listed: Vec<String> = FILES.iter().map(|(id, _)| (*id).to_owned()).collect();
        listed.sort();
        assert_eq!(files, listed);
    }

    /// The configuration names of every tier: tier 2's, the first column
    /// of `tools/tier2/configurations.tsv`, and the VT review's font sets,
    /// `tools/vt/sections/frits/<name>.vtfrit`.
    fn configuration_names() -> Vec<String> {
        let tools = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let tier2 = std::fs::read_to_string(tools.join("tier2/configurations.tsv")).unwrap();
        let mut names: Vec<String> = tier2
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .map(|l| l.split('\t').next().unwrap().to_owned())
            .collect();
        for entry in std::fs::read_dir(tools.join("vt/sections/frits")).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "vtfrit") {
                let stem = path.file_stem().unwrap().to_string_lossy();
                names.push(stem.into_owned());
            }
        }
        names
    }

    // Each configuration a test case narrows to is a configuration of
    // some tier, so a misspelt or retired name cannot leave a test case
    // drawn nowhere.
    #[test]
    fn each_narrowing_names_a_configuration_of_some_tier() {
        let known = configuration_names();
        assert!(known.iter().any(|n| n == "unifont"), "{known:?}");
        assert!(known.iter().any(|n| n == "acceptance-bitmap"), "{known:?}");
        for case in cases() {
            for name in case.configurations.iter().flat_map(|n| &n.names) {
                assert!(
                    known.contains(name),
                    "tools/testcases/cases/{}.testcase: {name} is no configuration of tier 2 (tools/tier2/configurations.tsv) and no font set of the VT review (tools/vt/sections/frits/)",
                    case.id
                );
            }
        }
    }

    #[test]
    fn a_fixture_is_placed_where_the_grid_puts_it() {
        let case = parse(
            "t",
            &file(
                "40x3",
                "1 \\e[31mred\n+ \\x20end\n3 \\e[{row 2};{col 4}H\\{x}\\u{301}\n",
            ),
        )
        .unwrap();
        assert_eq!(
            case.fixture.placed(0, 0),
            b"\x1b[1;1H\x1b[31mred end\x1b[m\x1b[3;1H\x1b[2;4H{x}\xcc\x81\x1b[m"
        );
        assert_eq!(
            case.fixture.placed(10, 40),
            b"\x1b[11;41H\x1b[31mred end\x1b[m\x1b[13;41H\x1b[12;44H{x}\xcc\x81\x1b[m"
        );
        assert_eq!(case.requirements, ["sgr.strike"]);
        assert_eq!(case.size, Size { cols: 40, rows: 3 });
        assert!(case.isolated.is_none() && !case.right_edge && case.configurations.is_none());
    }

    #[test]
    fn an_orphan_covers_none() {
        let text = with("covers", "none", "1 x\n");
        assert_eq!(
            parse("t", &text).unwrap().requirements,
            Vec::<String>::new()
        );
        let text = with("covers", "none, sgr.bold", "1 x\n");
        assert_eq!(parse("t", &text).unwrap_err().line, 2);
    }

    #[test]
    fn a_narrowing_and_an_isolation_carry_their_reasons() {
        let text = file("40x1", "1 x\n").replace(
            "size:",
            "configurations: 640x480, 1920x1080\nconfigurations-reason: why\nright-edge: the edge\nsize:",
        );
        let case = parse("t", &text).unwrap();
        let narrowed = case.configurations.unwrap();
        assert_eq!(narrowed.names, ["640x480", "1920x1080"]);
        assert_eq!(narrowed.reason, "why");
        assert_eq!(case.isolated.as_deref(), Some("the edge"));
        assert!(case.right_edge);
    }

    /// The line and message `text` is refused with.
    fn refused(text: &str) -> (usize, String) {
        let e = parse("bad", text).unwrap_err();
        assert!(
            e.to_string()
                .starts_with(&format!("tools/testcases/cases/bad.testcase:{}: ", e.line))
        );
        (e.line, e.message)
    }

    #[test]
    fn a_fixture_larger_than_40_by_25_is_refused() {
        let (line, message) = refused(&file("41x5", "1 x\n"));
        assert_eq!(line, 5, "{message}");
        assert!(message.contains("larger than 40x25"), "{message}");
        let (line, _) = refused(&file("40x26", "1 x\n"));
        assert_eq!(line, 5);
        assert!(parse("ok", &file("40x25", "25 x\n")).is_ok());
        // a stated reason lets a larger fixture through, and only a larger one
        let wide = file("80x24", "1 x\n")
            .replace("size:", "size-reason: the stream assumes 80 columns\nsize:");
        let case = parse("ok", &wide).unwrap();
        assert_eq!(
            case.size_reason.as_deref(),
            Some("the stream assumes 80 columns")
        );
        let (line, message) = refused(&wide.replace("80x24", "40x24"));
        assert_eq!(line, 5, "{message}");
    }

    #[test]
    fn a_missing_field_is_refused_at_the_fixture() {
        for field in REQUIRED {
            let text: String = file("40x1", "1 x\n")
                .lines()
                .filter(|l| !l.starts_with(&format!("{field}:")))
                .map(|l| format!("{l}\n"))
                .collect();
            let (line, message) = refused(&text);
            assert_eq!(line, 5, "{field}: {message}");
            assert_eq!(message, format!("the test case has no {field}"));
        }
        let (line, message) = refused("title: x\n");
        assert_eq!(
            (line, message.as_str()),
            (1, "the file has no fixture: line")
        );
    }

    #[test]
    fn each_malformed_line_is_refused_with_its_line() {
        let cases = [
            ("title: x\ntitle: y\n", 2, "named twice"),
            ("titel: x\n", 1, "no field"),
            ("title:\n", 1, "no value"),
            ("just words\n", 1, "no field"),
        ];
        for (head, line, said) in cases {
            let (n, message) = refused(head);
            assert_eq!(n, line, "{head:?}: {message}");
            assert!(message.contains(said), "{head:?}: {message}");
        }
        let rows = [
            ("2 x\n", "outside the fixture's 1 rows"),
            ("+ x\n", "continues no row"),
            ("one x\n", "is no row"),
            ("1 x \n", "ends in a space"),
            ("1 \\q\n", "no escape"),
            ("1 \\x80\n", "no ASCII byte"),
            ("1 \\u{110000}\n", "\\u takes"),
            ("1 {row 2}\n", "outside the fixture's 1 rows"),
            ("1 {col 41}\n", "outside the fixture's 40 cols"),
            ("1 {x}\n", "no placeholder"),
            ("1 {row 1\n", "opens no placeholder"),
        ];
        for (row, said) in rows {
            let (n, message) = refused(&file("40x1", row));
            assert_eq!(n, 7, "{row:?}: {message}");
            assert!(message.contains(said), "{row:?}: {message}");
        }
        let (_, message) = refused(&file("40x1", ""));
        assert!(message.contains("no row"), "{message}");
        let (_, message) = refused(&file("forty", "1 x\n"));
        assert!(message.contains("no size"), "{message}");
    }
}
