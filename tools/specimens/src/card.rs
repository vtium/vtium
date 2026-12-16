//! The card: vtium's test card, the test cases of vtium's test repository
//! ([`vtium_testcases`]) laid out on a grid.
//!
//! The card draws each test case as its title on a row of its own, then
//! its fixture, the bytes the test case writes to the terminal, placed
//! below the title. A page holds as many test cases as its grid fits
//! ([`Layout`]), and the first page starts with the title card. Every row
//! ends with SGR 0, so no pen crosses into another row.
//!
//! The text takes a color for each role. A title is palette color 3,
//! yellow, on the default background. An explanation inside a fixture is
//! palette color 8, gray, which the fixture writes itself. What a test case
//! judges draws in its own colors and attributes, or the default ones. A
//! role never uses bold, dim, italic, reverse or a background, because each
//! of those is what a test case judges.
//!
//! An isolated test case changes a whole row or the whole screen, so it
//! shares no page: the reset ([`RESET`]) puts back what such a test case
//! sets.
//!
//! The card draws the test cases that run in every test configuration
//! ([`cases`]). A test case that names the configurations it runs in, such
//! as the font sets of the VT review, runs in none of the profiles, so the
//! card leaves it out. The VT review asks it once in each of its font sets.
//!
//! References:
//! - ADR-1503 D11 and ADR-1517 D5: the card's tests are test cases of 40
//!   columns and up to 25 rows, side by side in a run view.
//! - ADR-1517 D1: an isolated test case takes a screen of its own after
//!   the pages the others share.
//! - ADR-1517 D2: the roles and their colors.

use std::sync::OnceLock;

use vtium_testcases::TestCase;

use crate::profiles::{Layout, Placed, Profile};
use crate::title;

/// The width of a test case, and of the title card above the first.
pub const COLS: usize = vtium_testcases::MAX_COLS;

/// The rows the title card takes at the top of the first page: its bar,
/// three rows of facts and its rule.
pub const TITLE_CARD_ROWS: usize = 5;

/// The SGR a title is drawn in: palette color 3, the foreground alone.
const HEADING: &str = "\x1b[33m";

/// What an isolated test case sets that outlives it on a terminal, put
/// back as a terminal starts: OSC 104 the 16 colors, OSC 110 and OSC 111
/// the default foreground and background, which the ink scheme and the
/// palette change set; CSI ? 5 l reverse video for the screen; CSI r the
/// scroll region, which its test case ends already; and CSI 7 SP q the
/// cursor's shape, which the cursor shape's test case sets. Ps 7 is the
/// style the host configured (ctlseqs: "Ps = 7 ⇒ initial resources"),
/// where Ps 0 would leave a blinking block in place of the console's own
/// cursor. The VT review
/// sends it after each card screen, and each page of the card starts with
/// it. The paragraph direction's test case puts mode 2501 back itself with
/// XTRESTORE, as the terminal had it, so a terminal set to detect the
/// direction keeps detecting it. The double-size lines go when the screen
/// is erased.
pub const RESET: &[u8] = b"\x1b]104\x1b\\\x1b]110\x1b\\\x1b]111\x1b\\\x1b[?5l\x1b[r\x1b[7 q";

/// The test cases the card lays out, each one that runs in every test
/// configuration, in the card's order: those that share pages, then the
/// isolated ones, each in the repository's order, as the card's pages
/// show them.
pub fn cases() -> &'static [TestCase] {
    static CASES: OnceLock<Vec<TestCase>> = OnceLock::new();
    CASES.get_or_init(|| {
        let every = vtium_testcases::cases().iter();
        let on = every.filter(|c| on_card(c));
        let (alone, shared): (Vec<&TestCase>, Vec<&TestCase>) =
            on.partition(|c| c.isolated.is_some());
        shared.into_iter().chain(alone).cloned().collect()
    })
}

/// Whether the card lays out test case `case`: it does unless the test
/// case narrows the configurations it runs in.
pub fn on_card(case: &TestCase) -> bool {
    case.configurations.is_none()
}

/// The font sets of the VT review that test case `case` names among the
/// configurations it narrows to, in its order: each name that is a file
/// `<name>.vtfrit` in `frits`, the VT review's `tools/vt/sections/frits`.
/// A name of another tier's configuration, such as tier 2's `outline`, is
/// left out, as each tier runs a narrowed test case in its own
/// configurations alone. Empty for a test case on the card.
pub fn vt_font_sets<'a>(case: &'a TestCase, frits: &std::path::Path) -> Vec<&'a str> {
    case.configurations.as_ref().map_or(Vec::new(), |n| {
        n.names
            .iter()
            .map(String::as_str)
            .filter(|name| frits.join(format!("{name}.vtfrit")).is_file())
            .collect()
    })
}

/// What the title card at the top of the first page names: the label at
/// the right of its bar, and its facts, each a label and a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    pub label: String,
    pub facts: Vec<(String, String)>,
}

impl Head {
    /// The title card of `profile`'s card on `layout`: the profile's name,
    /// and its display, cell, grid, depth, font set and display class, in
    /// an order that fits every profile's facts in three rows.
    pub fn of(profile: &Profile, layout: &Layout) -> Head {
        let facts = [
            ("display", format!("{}x{}", profile.width, profile.height)),
            ("cell", format!("{}x{}", profile.cell.0, profile.cell.1)),
            ("grid", format!("{}x{}", layout.cols, layout.rows)),
            ("depth", profile.depth.to_owned()),
            ("set", profile.glyphs.set().to_owned()),
            ("class", profile.class.to_owned()),
        ];
        Head {
            label: profile.name.to_owned(),
            facts: facts.map(|(l, v)| (l.to_owned(), v)).to_vec(),
        }
    }
}

/// Page `page` of the card for `profile` on `layout`: what an earlier page
/// set put back ([`RESET`]), a cleared screen, the cursor hidden, and the
/// page's test cases.
pub fn page(profile: &Profile, layout: &Layout, page: usize) -> Vec<u8> {
    let mut out = RESET.to_vec();
    out.extend(b"\x1b[?25l\x1b[H\x1b[2J");
    out.extend(page_at(&Head::of(profile, layout), layout, page, 0));
    out
}

/// The test cases of page `page` on `layout`, the first page's title card
/// naming `head`, with the page's first row on the grid's row `origin`,
/// from 0. It neither clears the screen nor hides the cursor, so a caller
/// can keep rows of its own above and below the page.
pub fn page_at(head: &Head, layout: &Layout, page: usize, origin: usize) -> Vec<u8> {
    write(head, layout, page, origin, HEADING)
}

/// Test case `case` alone, as the VT review shows a test case that the
/// card leaves out: its title on the grid's row `origin`, from 0, in the
/// title's color, its fixture below it from the grid's left edge, and the
/// cursor at the start of the row after the fixture. It neither clears the
/// screen nor puts back what an earlier screen set.
pub fn alone(case: &TestCase, origin: usize) -> Vec<u8> {
    let mut out = format!("\x1b[{};1H{HEADING}{}\x1b[m", origin + 1, case.title).into_bytes();
    out.extend(case.fixture.placed(origin + 1, 0));
    out.extend(format!("\x1b[{};1H", origin + case.size.rows + 2).bytes());
    out
}

/// The page's test cases with each title drawn in the SGR `heading`.
fn write(head: &Head, layout: &Layout, page: usize, origin: usize, heading: &str) -> Vec<u8> {
    let mut out = Vec::new();
    // `text` at the page's `row` and the grid's `col`, then SGR 0
    let put = |out: &mut Vec<u8>, row: usize, col: usize, text: &str| {
        out.extend(format!("\x1b[{};{}H{text}\x1b[m", origin + row + 1, col + 1).bytes());
    };
    if page == 0 {
        let rows = title::card(COLS, "VTium test card", &head.label, &head.facts);
        let (bar, rest) = rows.split_first().expect("a bar");
        let (rule, facts) = rest.split_last().expect("a rule");
        debug_assert!(facts.len() <= TITLE_CARD_ROWS - 2, "{facts:?}");
        put(&mut out, 0, layout.left, bar);
        for (i, f) in facts.iter().take(TITLE_CARD_ROWS - 2).enumerate() {
            put(&mut out, 1 + i, layout.left, f);
        }
        put(&mut out, TITLE_CARD_ROWS - 1, layout.left, rule);
    }
    out.extend(titled(layout.placed(page), origin, heading));
    out
}

/// Each test case of `placed` with its title drawn in palette color 3,
/// the first row of what holds them on the grid's row 0. A run view
/// ([`crate::run_view`]) lays its test cases out this way.
pub(crate) fn test_cases(placed: &[Placed]) -> Vec<u8> {
    titled(placed, 0, HEADING)
}

/// Each test case of `placed`: its title in the SGR `heading` on the row
/// of its `top`, then SGR 0, and its fixture on the rows below, the first
/// row of what holds them on the grid's row `origin`.
fn titled(placed: &[Placed], origin: usize, heading: &str) -> Vec<u8> {
    let cases = vtium_testcases::cases();
    let mut out = Vec::new();
    for p in placed {
        let case = &cases[p.case];
        let (row, col) = (origin + p.top + 1, p.left + 1);
        out.extend(format!("\x1b[{row};{col}H{heading}{}\x1b[m", case.title).bytes());
        out.extend(case.fixture.placed(origin + p.top + 1, p.left));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::terminal;
    use crate::profiles::{PROFILES, profile};
    use vtium_term::{Age, Attrs, Glyph, Palette, Rgb, Terminal};
    use vtium_testcases::TestCase;

    /// The test case `id`.
    fn case(id: &str) -> &'static TestCase {
        cases().iter().find(|c| c.id == id).unwrap()
    }

    // A narrowed test case is asked in the VT review's font sets it names,
    // and a name of another tier's configuration, such as tier 2's
    // `outline`, is no font set of the VT review.
    #[test]
    fn a_narrowed_case_is_asked_in_the_vt_font_sets_it_names_alone() {
        let frits = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../vt/sections/frits");
        let mut c = vtium_testcases::cases()
            .iter()
            .find(|c| c.id == "text/ascii")
            .unwrap()
            .clone();
        assert_eq!(vt_font_sets(&c, &frits), Vec::<&str>::new());
        c.configurations = Some(vtium_testcases::Narrowed {
            names: [
                "outline",
                "glyph-fit-default",
                "unifont",
                "acceptance-bitmap",
            ]
            .map(str::to_owned)
            .to_vec(),
            reason: "a test".to_owned(),
        });
        assert_eq!(
            vt_font_sets(&c, &frits),
            ["glyph-fit-default", "acceptance-bitmap"]
        );
    }

    // Each title fits the width of its test case, on a row of its own.
    #[test]
    fn every_title_fits_its_test_case() {
        for c in vtium_testcases::cases() {
            assert!(c.title.chars().count() <= c.size.cols, "{}", c.id);
            assert!(c.size.cols <= COLS, "{}", c.id);
        }
    }

    // The title card at the top of the first page names each profile's
    // facts in the three rows it has.
    #[test]
    fn the_title_card_fits_each_profile_in_its_rows() {
        for p in PROFILES {
            let head = Head::of(p, &p.layout().unwrap());
            let rows = title::card(COLS, "VTium test card", &head.label, &head.facts);
            assert!(rows.len() <= TITLE_CARD_ROWS, "{}: {rows:?}", p.name);
        }
    }

    /// The grids the card is laid on in these tests: each profile's, and
    /// the grids of the VT review's walk on an 80x25 terminal and others,
    /// some holding one column of test cases and some several.
    fn grids() -> Vec<(&'static Profile, Layout)> {
        let mut out: Vec<(&Profile, Layout)> =
            PROFILES.iter().map(|p| (p, p.layout().unwrap())).collect();
        for (cols, rows) in [(80, 19), (80, 22), (53, 26), (120, 20), (100, 50), (40, 30)] {
            out.push((&PROFILES[1], Layout::new(cols, rows).unwrap()));
        }
        out
    }

    /// The text of each cell of `term`'s row `row` from `col`, `n` cells.
    fn text(term: &Terminal, row: usize, col: usize, n: usize) -> String {
        let frame = term.screen().frame(term.palette(), Age::NEVER);
        (col..col + n)
            .map(|c| match frame.cell(row, c).map(|c| c.glyph) {
                Some(Glyph::Char(c)) => c.to_string(),
                Some(Glyph::Cluster(s)) => s.to_owned(),
                _ => String::new(),
            })
            .collect()
    }

    // Every title is drawn in palette color 3 on the default background,
    // with no attribute, alone on its row at its test case's left edge, so
    // the layout carries it where its color is lost, as on a 1-bit
    // display. The titles' cells are found by drawing each page again with
    // the titles in a color of their own and seeing which cells change.
    #[test]
    fn each_title_draws_in_its_color_alone_on_its_row() {
        let probe = "\x1b[38;2;1;2;3m";
        for (p, l) in grids() {
            let head = Head::of(p, &l);
            for n in 0..l.pages {
                let draw = |heading| terminal(&l, &write(&head, &l, n, 0, heading)).unwrap();
                let (term, marked) = (draw(HEADING), draw(probe));
                let pal = term.palette();
                let (a, b) = (
                    term.screen().frame(pal, Age::NEVER),
                    marked.screen().frame(marked.palette(), Age::NEVER),
                );
                let mut moved = Vec::new();
                for row in 0..a.rows() {
                    for col in 0..a.cols() {
                        let (x, y) = (a.cell(row, col).unwrap(), b.cell(row, col).unwrap());
                        assert_eq!(x.glyph, y.glyph, "{row},{col}");
                        // reverse video for the screen swaps every cell's colors
                        let text =
                            |c: &vtium_term::FrameCell<'_>| if a.reverse() { c.bg } else { c.fg };
                        if text(&x) != text(&y) {
                            let at =
                                format!("{} {}x{} page {n} {row},{col}", p.name, l.cols, l.rows);
                            assert_eq!(text(&y), Rgb::new(1, 2, 3), "{at}");
                            let (fg, bg) = if a.reverse() {
                                (x.bg, x.fg)
                            } else {
                                (x.fg, x.bg)
                            };
                            assert_eq!(fg, pal.color(3), "{at}");
                            assert_eq!((bg, x.default_bg || a.reverse()), (pal.bg(), true), "{at}");
                            assert_eq!(x.attrs, Attrs::empty(), "{at}");
                            moved.push((row, col));
                        }
                    }
                }
                let mut want = Vec::new();
                for placed in l.placed(n) {
                    let c = &vtium_testcases::cases()[placed.case];
                    let w = c.title.chars().count();
                    want.extend((placed.left..placed.left + w).map(|col| (placed.top, col)));
                    assert_eq!(text(&term, placed.top, placed.left, w), c.title, "{}", c.id);
                    let rest = text(&term, placed.top, placed.left + w, c.size.cols - w);
                    assert_eq!(rest.trim(), "", "{}", c.id);
                }
                moved.sort_unstable();
                want.sort_unstable();
                assert_eq!(moved, want, "{} {}x{} page {n}", p.name, l.cols, l.rows);
            }
        }
    }

    // Each test case is on exactly one screen, whole: its title and its
    // fixture's rows within the grid, beside no other test case's cells
    // and below the title card on the first page.
    #[test]
    fn each_test_case_is_on_one_screen_whole() {
        let mut grids = grids();
        let tallest = cases().iter().map(|c| 1 + c.size.rows).max().unwrap();
        for rows in tallest..32 {
            grids.push((&PROFILES[1], Layout::new(40, rows).unwrap()));
        }
        assert_eq!(Layout::new(40, tallest - 1), None);
        assert_eq!(Layout::new(COLS - 1, 30), None);
        for (p, l) in grids {
            let at = format!("{} {}x{}", p.name, l.cols, l.rows);
            let mut seen = vec![0; vtium_testcases::cases().len()];
            for n in 0..l.pages {
                // the cells each test case takes, and the title card's
                let mut taken: Vec<(usize, usize)> = Vec::new();
                if n == 0 {
                    taken.extend(
                        (0..TITLE_CARD_ROWS)
                            .flat_map(|r| (l.left..l.left + COLS).map(move |c| (r, c))),
                    );
                }
                for &Placed { case: i, top, left } in l.placed(n) {
                    seen[i] += 1;
                    let c = &vtium_testcases::cases()[i];
                    assert!(top + 1 + c.size.rows <= l.rows, "{at}: {}", c.id);
                    assert!(left + c.size.cols <= l.cols, "{at}: {}", c.id);
                    for r in top..top + 1 + c.size.rows {
                        for col in left..left + c.size.cols {
                            assert!(!taken.contains(&(r, col)), "{at}: {} at {r},{col}", c.id);
                            taken.push((r, col));
                        }
                    }
                }
            }
            let mut once = vtium_testcases::cases().iter().zip(&seen);
            assert!(
                once.all(|(c, &n)| n == usize::from(on_card(c))),
                "{at}: {seen:?}"
            );
        }
    }

    // Each fixture draws inside its size on a terminal of its own: no cell
    // below its last row, and none right of its last column but where an
    // isolated test case reaches past it, as a right-to-left paragraph and
    // the end of a double-width line do.
    #[test]
    fn each_fixture_draws_inside_its_size() {
        let (cols, rows) = (80, 30);
        let l = Layout::new(cols, rows).unwrap();
        for c in vtium_testcases::cases() {
            let left = if c.right_edge { cols - c.size.cols } else { 0 };
            let term = terminal(&l, &c.fixture.placed(0, left)).unwrap();
            for row in 0..rows {
                let line = text(&term, row, 0, cols);
                let inside = text(&term, row, left, c.size.cols);
                if row >= c.size.rows + usize::from(c.right_edge) {
                    assert_eq!(line.trim(), "", "{} row {row}", c.id);
                } else if c.isolated.is_none() {
                    assert_eq!(line.trim_end(), inside.trim_end(), "{} row {row}", c.id);
                }
            }
        }
    }

    // Ink's fixture sets the colors of the scheme vtium ships, as its file
    // holds them: its 16 colors with OSC 4, then its foreground and
    // background with OSC 10 and 11.
    #[test]
    fn the_ink_fixture_sets_the_scheme_vtium_ships() {
        const INK: &str = include_str!("../../../crates/vtium/install/palettes/ink.palette");
        let mut want = String::new();
        let (mut fg, mut bg) = (String::new(), String::new());
        for line in INK.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "palette" => {
                    let (n, color) = value.split_once('=').unwrap();
                    want.push_str(&format!("\x1b]4;{};{}\x1b\\", n.trim(), color.trim()));
                }
                "foreground" => fg = format!("\x1b]10;{value}\x1b\\"),
                "background" => bg = format!("\x1b]11;{value}\x1b\\"),
                _ => {}
            }
        }
        assert!(!fg.is_empty() && !bg.is_empty());
        let bytes = String::from_utf8(case("screen/ink-scheme").fixture.placed(0, 0)).unwrap();
        assert!(bytes.contains(&want), "{bytes:?}");
        assert!(bytes.contains(&fg) && bytes.contains(&bg), "{bytes:?}");
    }

    /// The profiles each test case's guidance is checked on: the smallest
    /// color display, one column a screen, and the desktop, four across.
    const GUIDED: [&str; 2] = ["320x240", "1920x1080"];

    /// A test case as a profile's card draws it: the terminal of the page
    /// that shows it, and the grid's row and column of the first row of its
    /// fixture, below its title, its row 0.
    struct Drawn {
        term: Terminal,
        row: usize,
        col: usize,
        at: String,
    }

    impl Drawn {
        fn of(profile: &str, id: &str) -> Drawn {
            let p = crate::profiles::profile(profile).unwrap();
            Drawn::on(p, &p.layout().unwrap(), id)
        }

        /// The test case `id` as `p`'s card draws it on the grid `l`.
        fn on(p: &Profile, l: &Layout, id: &str) -> Drawn {
            let profile = format!("{} {}x{}", p.name, l.cols, l.rows);
            for n in 0..l.pages {
                for placed in l.placed(n) {
                    if vtium_testcases::cases()[placed.case].id != id {
                        continue;
                    }
                    return Drawn {
                        term: terminal(l, &page(p, l, n)).unwrap(),
                        row: placed.top + 1,
                        col: placed.left,
                        at: format!("{profile} {id}"),
                    };
                }
            }
            panic!("{profile}: no test case {id}");
        }

        /// The cell at the test's `row` and `col`.
        fn cell(&self, row: usize, col: usize) -> vtium_term::FrameCell<'_> {
            let frame = self.term.screen().frame(self.term.palette(), Age::NEVER);
            frame.cell(self.row + row, self.col + col).unwrap()
        }

        /// The text of each cell of the test's `row`, from its left edge to
        /// the grid's right edge; a blank or the second cell of a wide
        /// character is empty.
        fn cells(&self, row: usize) -> Vec<String> {
            let cols = self
                .term
                .screen()
                .frame(self.term.palette(), Age::NEVER)
                .cols();
            (self.col..cols)
                .map(|c| text(&self.term, self.row + row, c, 1))
                .collect()
        }

        /// The column of the first run of cells on `row` that spells `s`,
        /// one character a cell.
        fn find(&self, row: usize, s: &str) -> usize {
            let cells = self.cells(row);
            let want: Vec<String> = s.chars().map(|c| c.to_string()).collect();
            cells
                .windows(want.len())
                .position(|w| w == want.as_slice())
                .unwrap_or_else(|| panic!("{}: no {s:?} on row {row}: {cells:?}", self.at))
        }

        /// The columns of the bars on `row`.
        fn bars(&self, row: usize) -> Vec<usize> {
            let cells = self.cells(row);
            (0..cells.len()).filter(|&c| cells[c] == "|").collect()
        }

        fn color(&self, index: u8) -> Rgb {
            self.term.palette().color(index)
        }
    }

    // The 16 color names, each with its SGR, in the color it names.
    #[test]
    fn each_color_name_is_drawn_in_its_color() {
        const NAMES: [&str; 8] = [
            "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
        ];
        for p in GUIDED {
            let d = Drawn::of(p, "color/sixteen");
            for (first, sgr, index) in [(0, 30, 0), (2, 90, 8)] {
                for (i, name) in NAMES.iter().enumerate() {
                    let row = first + i / 4;
                    let label = format!("{} {name}", sgr + i);
                    let col = d.find(row, &label);
                    for c in col..col + label.len() {
                        assert_eq!(
                            d.cell(row, c).fg,
                            d.color(index + i as u8),
                            "{} {label}",
                            d.at
                        );
                    }
                }
            }
        }
    }

    // Each colon form draws the colors of the semicolon form above it, and
    // both halves of the last row are bold green on blue.
    #[test]
    fn each_colon_form_matches_its_semicolon_form() {
        for p in GUIDED {
            let d = Drawn::of(p, "color/forms");
            for (semi, text) in [(0, true), (2, false), (4, true), (6, false)] {
                let mut seen = Vec::new();
                for c in 12..COLS {
                    let (a, b) = (d.cell(semi, c), d.cell(semi + 1, c));
                    let (x, y) = if text { (a.fg, b.fg) } else { (a.bg, b.bg) };
                    assert_eq!(x, y, "{} rows {semi} col {c}", d.at);
                    if !seen.contains(&x) {
                        seen.push(x);
                    }
                }
                // the eight colors, and the default between them
                assert_eq!(seen.len(), 9, "{} row {semi}: {seen:?}", d.at);
            }
            assert_eq!(d.cell(1, 12).fg, d.color(196), "{}", d.at);
            assert_eq!(d.cell(5, 12).fg, Rgb::new(255, 40, 40), "{}", d.at);
            let half = "bold green on blue";
            let first = d.find(8, half);
            let second = first
                + half.len()
                + d.cells(8)[first + half.len()..]
                    .iter()
                    .position(|c| c == "b")
                    .unwrap();
            for col in [first, second] {
                for c in col..col + half.len() {
                    let cell = d.cell(8, c);
                    assert!(cell.attrs.contains(Attrs::BOLD), "{} col {c}", d.at);
                    assert_eq!(
                        (cell.fg, cell.bg),
                        (d.color(46), d.color(19)),
                        "{} col {c}",
                        d.at
                    );
                }
            }
        }
    }

    /// The underline style of the cells of `word` on `row`, which the row
    /// holds once.
    fn underlined(d: &Drawn, row: usize, word: &str) -> Vec<vtium_term::UnderlineStyle> {
        let col = d.find(row, word);
        (col..col + word.len())
            .map(|c| d.cell(row, c).attrs.underline())
            .collect()
    }

    // 4:0 and SGR 24 each end an underline in the middle of a line.
    #[test]
    fn an_underline_ends_in_the_middle_of_a_line() {
        use vtium_term::UnderlineStyle::{Curly, Double, None};
        for p in GUIDED {
            let d = Drawn::of(p, "attributes/underline-styles");
            assert_eq!(underlined(&d, 5, "curly"), [Curly; 5], "{}", d.at);
            assert_eq!(underlined(&d, 5, "double"), [Double; 6], "{}", d.at);
            let line = d.cells(5);
            let offs: Vec<usize> = (0..line.len() - 2)
                .filter(|&c| line[c..c + 3] == ["o", "f", "f"])
                .collect();
            assert_eq!(offs.len(), 2, "{}: {line:?}", d.at);
            for c in offs {
                for c in c..c + 3 {
                    assert_eq!(d.cell(5, c).attrs.underline(), None, "{} col {c}", d.at);
                }
            }
        }
    }

    // SGR 58 alone sets a color for an underline that is not there.
    #[test]
    fn an_underline_color_alone_draws_no_line() {
        for p in GUIDED {
            let d = Drawn::of(p, "attributes/underline-colors");
            d.find(5, "quartz judge");
            for c in 0..COLS {
                let style = d.cell(5, c).attrs.underline();
                assert_eq!(style, vtium_term::UnderlineStyle::None, "{} col {c}", d.at);
            }
        }
    }

    // The strike across CJK, in reverse video, over a red curly underline,
    // and ended by SGR 29 in the middle of a line.
    #[test]
    fn the_strike_runs_where_its_line_says() {
        for p in GUIDED {
            let d = Drawn::of(p, "attributes/strike");
            let struck = |row, col| d.cell(row, col).attrs.contains(Attrs::STRIKE);
            let cjk = d.find(0, "中");
            assert!((cjk..cjk + 4).all(|c| struck(0, c)), "{}", d.at);
            let rev = d.find(1, "struck");
            assert!(
                struck(1, rev) && d.cell(1, rev).bg == d.term.palette().fg(),
                "{}",
                d.at
            );
            let curl = d.find(2, "struck");
            let cell = d.cell(2, curl);
            assert!(struck(2, curl), "{}", d.at);
            assert_eq!(
                cell.attrs.underline(),
                vtium_term::UnderlineStyle::Curly,
                "{}",
                d.at
            );
            assert_eq!(cell.underline_color, Some(d.color(196)), "{}", d.at);
            let on = d.find(3, "struck");
            let off = d.find(3, "plain");
            assert!((on..on + 6).all(|c| struck(3, c)), "{}", d.at);
            assert!((off..off + 5).all(|c| !struck(3, c)), "{}", d.at);
        }
    }

    // Between each pair of brackets every cell is concealed, a background
    // stays, and SGR 28 shows the text after it.
    #[test]
    fn concealed_text_shows_only_its_background() {
        for p in GUIDED {
            let d = Drawn::of(p, "attributes/conceal");
            let hidden = |row, col| d.cell(row, col).attrs.contains(Attrs::CONCEAL);
            // the last row's run ends, shown, after SGR 28
            for row in 0..5 {
                let bars = d.cells(row);
                let open = bars.iter().position(|c| c == "[").unwrap();
                let close = bars.iter().position(|c| c == "]").unwrap();
                assert!(close > open + 1, "{} row {row}", d.at);
                assert!(
                    !hidden(row, open) && !hidden(row, close),
                    "{} row {row}",
                    d.at
                );
                assert!(
                    (open + 1..close).all(|c| hidden(row, c)),
                    "{} row {row}",
                    d.at
                );
                if row == 1 {
                    assert_eq!(d.cell(row, open + 1).bg, d.color(3), "{}", d.at);
                }
            }
            let (gone, shown) = (d.find(5, "hidden"), d.find(5, "shown"));
            assert!((gone..gone + 6).all(|c| hidden(5, c)), "{}", d.at);
            assert!((shown..shown + 5).all(|c| !hidden(5, c)), "{}", d.at);
        }
    }

    // Each box's sides run down its rows in one column, through the
    // junction on its third row.
    #[test]
    fn the_box_lines_join_down_their_rows() {
        let sides = [
            ['┌', '│', '├', '│', '└'],
            ['┏', '┃', '┣', '┃', '┗'],
            ['╔', '║', '╠', '║', '╚'],
            ['╭', '│', '├', '│', '╰'],
        ];
        for p in GUIDED {
            let d = Drawn::of(p, "sprites/boxes");
            for (i, side) in sides.iter().enumerate() {
                for (row, c) in side.iter().enumerate() {
                    assert_eq!(d.cells(row)[i * 10], c.to_string(), "{} row {row}", d.at);
                }
            }
        }
    }

    // A row of blocks and lines in yellow on blue.
    #[test]
    fn the_blocks_draw_in_color_on_a_background() {
        for p in GUIDED {
            let d = Drawn::of(p, "sprites/blocks");
            for c in 0..9 {
                let cell = d.cell(2, c);
                assert_eq!(
                    (cell.fg, cell.bg),
                    (d.color(3), d.color(4)),
                    "{} col {c}",
                    d.at
                );
            }
        }
    }

    // The bars of the CJK row stand over those of the Latin row, as they do
    // only when each CJK character takes two cells; the same for the marks
    // on their letters beside the precomposed letters, and for the emoji.
    #[test]
    fn the_bars_line_up() {
        for p in GUIDED {
            let d = Drawn::of(p, "text/cjk");
            assert_eq!(d.bars(2), d.bars(3), "{}", d.at);
            assert_eq!(d.bars(2).len(), 6, "{}", d.at);
            let d = Drawn::of(p, "text/combining");
            assert_eq!(d.bars(0), d.bars(1), "{}", d.at);
            assert_eq!(d.bars(0), d.bars(2), "{}", d.at);
            assert_eq!(d.bars(0).len(), 10, "{}", d.at);
            let words = d.bars(3);
            assert_eq!(words.len(), 3, "{}", d.at);
            assert_eq!(words[1] - words[0], words[2] - words[1], "{}", d.at);
            let d = Drawn::of(p, "emoji/emoji");
            assert_eq!(d.bars(5), d.bars(6), "{}", d.at);
            assert_eq!(d.bars(5).len(), 7, "{}", d.at);
        }
    }

    // The overline runs along each overlined run, across wide characters,
    // and SGR 55 ends it in the middle of a line.
    #[test]
    fn the_overline_runs_where_its_line_says() {
        for p in GUIDED {
            let d = Drawn::of(p, "escapes/overline");
            let over = |row, col| d.cell(row, col).attrs.contains(Attrs::OVERLINE);
            for row in 0..4 {
                let col = d.find(row, "overlined");
                assert!((col..col + 9).all(|c| over(row, c)), "{} row {row}", d.at);
            }
            let cjk = d.find(4, "中");
            assert!((cjk..cjk + 4).all(|c| over(4, c)), "{}", d.at);
            let on = d.find(5, "overlined");
            let off = d.find(5, "plain");
            assert!((on..on + 9).all(|c| over(5, c)), "{}", d.at);
            assert!((off..off + 5).all(|c| !over(5, c)), "{}", d.at);
        }
    }

    // Each run drawn through a character set or REP matches the same text
    // written in Unicode beside it, cell for cell.
    #[test]
    fn each_character_set_matches_its_unicode() {
        for p in GUIDED {
            let d = Drawn::of(p, "escapes/charsets");
            for (row, n) in [
                (0, 9),
                (1, 9),
                (2, 9),
                (3, 9),
                (4, 12),
                (5, 13),
                (6, 10),
                (7, 16),
            ] {
                let cells = d.cells(row);
                assert_eq!(cells[..n], cells[n + 2..2 * n + 2], "{} row {row}", d.at);
                if row < 6 {
                    // drawn through the set: no ASCII letter is left
                    let ascii = cells[..n]
                        .iter()
                        .any(|c| c.chars().any(|ch| ch.is_ascii_graphic()));
                    assert!(!ascii, "{} row {row}: {cells:?}", d.at);
                }
            }
        }
    }

    // DECCRA's copy matches its source, colors too; DECFRA's fill is a
    // block of #; DECERA's hole is two rows high in the middle of the x's.
    #[test]
    fn the_rectangles_copy_fill_and_erase() {
        for p in GUIDED {
            let d = Drawn::of(p, "escapes/rectangles");
            for row in 0..4 {
                for c in 0..8 {
                    let (a, b) = (d.cell(row, c), d.cell(row, c + 10));
                    let at = format!("{} row {row} col {c}", d.at);
                    assert_eq!(
                        (a.glyph, a.fg, a.bg, a.attrs),
                        (b.glyph, b.fg, b.bg, b.attrs),
                        "{at}"
                    );
                    assert_eq!(d.cells(row)[20 + c], "#", "{at}");
                    let hole = (1..3).contains(&row) && (2..6).contains(&c);
                    let want = if hole { "" } else { "x" };
                    assert_eq!(d.cells(row)[30 + c], want, "{at}");
                }
            }
            assert_ne!(d.cell(1, 2).bg, d.term.palette().bg(), "{}", d.at);
        }
    }

    /// The isolated test cases, by their ids, in the repository's order.
    const ALONE: [&str; 13] = [
        "emoji/wide-margin",
        "screen/wide-margin",
        "screen/ink-scheme",
        "screen/double-size",
        "screen/scroll-region",
        "screen/bidi",
        "screen/reverse-screen",
        "screen/palette-change",
        "attributes/blink",
        "attributes/rapid-blink",
        "screen/cursor-shape",
        "pictures/kitty-animation",
        "pictures/kitty-spec",
    ];

    // The isolated test cases end the card, after the pages the others
    // share, each alone on its page: from the grid's left edge, or with
    // its last column on the grid's last when it judges the right edge.
    #[test]
    fn the_isolated_test_cases_end_the_card() {
        for (p, l) in grids() {
            let at = format!("{} {}x{}", p.name, l.cols, l.rows);
            let first = (0..l.pages)
                .position(|n| {
                    l.placed(n)
                        .iter()
                        .any(|c| vtium_testcases::cases()[c.case].isolated.is_some())
                })
                .unwrap();
            let ids: Vec<&str> = (first..l.pages)
                .map(|n| {
                    let [placed] = l.placed(n) else {
                        panic!("{at}: page {n} holds {:?}", l.placed(n));
                    };
                    let c = &vtium_testcases::cases()[placed.case];
                    let left = if c.right_edge { l.cols - COLS } else { 0 };
                    assert_eq!((placed.top, placed.left), (0, left), "{at}: {}", c.id);
                    c.id.as_str()
                })
                .collect();
            assert_eq!(ids, ALONE, "{at}");
        }
    }

    /// What a terminal holds that a screen can set and that outlives the
    /// screen: the palette with the default colors, the modes in force,
    /// the scroll region, and reverse video for the screen.
    #[derive(Debug, PartialEq)]
    struct State {
        palette: Palette,
        modes: Vec<(bool, u32)>,
        margins: (usize, usize),
        reverse: bool,
        cursor_style: vtium_term::CursorStyle,
    }

    fn state(term: &Terminal) -> State {
        State {
            palette: term.palette().clone(),
            modes: term.modes_in_force(),
            margins: term.screen().margins(),
            reverse: term.screen().reverse_video(),
            cursor_style: term.cursor_style(),
        }
    }

    // Each screen of its own, followed by RESET, leaves the terminal as it
    // started. The ink scheme, reverse video, the palette changes of
    // screen/palette-change and pictures/kitty-spec, and the cursor's shape
    // keep what they set until RESET; the scroll region and the paragraph
    // direction put back theirs themselves.
    #[test]
    fn the_reset_puts_back_what_each_screen_sets() {
        for (p, l) in grids() {
            let at = format!("{} {}x{}", p.name, l.cols, l.rows);
            // a terminal as it starts, with the cursor hidden as a page hides it
            let fresh = state(&terminal(&l, b"\x1b[?25l").unwrap());
            let mut held = Vec::new();
            for n in 0..l.pages {
                let Some(c) = l
                    .placed(n)
                    .iter()
                    .map(|p| &vtium_testcases::cases()[p.case])
                    .find(|c| c.isolated.is_some())
                else {
                    continue;
                };
                let id = c.id.as_str();
                let drawn = page(p, &l, n);
                if state(&terminal(&l, &drawn).unwrap()) != fresh {
                    held.push(id);
                }
                let reset = terminal(&l, &[&drawn[..], RESET].concat()).unwrap();
                assert_eq!(state(&reset), fresh, "{at}: {id}");
            }
            assert_eq!(
                held,
                [
                    "screen/ink-scheme",
                    "screen/reverse-screen",
                    "screen/palette-change",
                    "screen/cursor-shape",
                    "pictures/kitty-spec"
                ],
                "{at}"
            );
        }
    }

    impl Drawn {
        /// The size the test's `row` draws at.
        fn size(&self, row: usize) -> vtium_term::LineSize {
            let frame = self.term.screen().frame(self.term.palette(), Age::NEVER);
            frame.size(self.row + row)
        }

        /// The test's `row` as one string, from its left edge.
        fn joined(&self, row: usize) -> String {
            self.cells(row).concat()
        }
    }

    // A wide character and an emoji put in the grid's last column each
    // wrap whole to the start of the row below, and the last column stays
    // empty. The start of the row is the grid's first column, which on a
    // grid wider than the test case lies left of it.
    #[test]
    fn a_wide_character_put_in_the_last_column_wraps_whole() {
        for p in GUIDED {
            let d = Drawn::of(p, "screen/wide-margin");
            let cols = d.term.screen().cols();
            for (row, wide) in [(0, "文"), (2, "😀")] {
                let cells = d.cells(row);
                assert_eq!(cells.last().unwrap(), "", "{} row {row}", d.at);
                assert!(!cells.iter().any(|c| c == wide), "{} row {row}", d.at);
                let below = d.row + row + 1;
                let start = [text(&d.term, below, 0, 1), text(&d.term, below, 1, 1)];
                assert_eq!(start, [wide, ""], "{} row {row}", d.at);
                let line = text(&d.term, below, 0, cols);
                assert!(line.contains("wrapped whole"), "{}", d.at);
            }
        }
    }

    // On every grid the card is drawn on, each profile's and the walk's on
    // an 80x25 and a 200x50 terminal, the row where each wide character is
    // put runs unbroken from its label to the grid's second last column,
    // so the reader sees that the character began in the last column, the
    // one left blank, before it wrapped.
    #[test]
    fn the_run_to_the_edge_shows_each_wrap() {
        let mut grids = grids();
        for (cols, rows) in [(80, 25), (200, 50)] {
            // the rows the walk keeps for its title card and its footer
            for keep in 2..=12 {
                if let Some(l) = Layout::new(cols, rows - keep) {
                    grids.push((&PROFILES[1], l));
                }
            }
        }
        for (p, l) in &grids {
            let d = Drawn::on(p, l, "screen/wide-margin");
            for (row, label) in [
                (0, "placed with CHA in the last column"),
                (2, "an emoji in the last column"),
            ] {
                let cells = d.cells(row);
                let (last, run) = cells.split_last().unwrap();
                let (said, rest) = run.split_at(label.len());
                let said: String = said
                    .iter()
                    .map(|c| if c.is_empty() { " " } else { c })
                    .collect();
                assert_eq!(said, label, "{} row {row}", d.at);
                let gap = rest.iter().position(|c| c.trim().is_empty());
                assert_eq!(gap, None, "{} row {row}: {cells:?}", d.at);
                assert_eq!(last, "", "{} row {row}", d.at);
            }
        }
    }

    // The ink scheme from the file vtium ships: red, yellow and magenta,
    // normal and bright, print red; black, green, blue, cyan and gray
    // print black; white is the paper, and the default colors black text
    // on white.
    #[test]
    fn the_ink_scheme_prints_black_red_and_white() {
        let (black, red, white) = (
            Rgb::new(0, 0, 0),
            Rgb::new(255, 0, 0),
            Rgb::new(255, 255, 255),
        );
        let eight = [black, red, black, red, black, red, black, white];
        for p in GUIDED {
            let d = Drawn::of(p, "screen/ink-scheme");
            let pal = d.term.palette();
            assert_eq!((pal.fg(), pal.bg()), (black, white), "{}", d.at);
            for (i, &want) in eight.iter().enumerate() {
                assert_eq!(pal.color(i as u8), want, "{} color {i}", d.at);
                assert_eq!(pal.color(i as u8 + 8), want, "{} color {}", d.at, i + 8);
            }
            // each name in its color, as Ink prints it
            for (row, name, want) in [
                (1, "red", red),
                (1, "green", black),
                (1, "yellow", red),
                (2, "magenta", red),
                (2, "cyan", black),
                (3, "yellow", red),
                (4, "blue", black),
            ] {
                let col = d.find(row, name);
                assert_eq!(d.cell(row, col).fg, want, "{} {name} row {row}", d.at);
            }
            // white text on each background
            for (row, name, bg) in [(6, "red", red), (6, "black", black), (7, "white", white)] {
                let col = d.find(row, name);
                let cell = d.cell(row, col);
                assert_eq!((cell.fg, cell.bg), (white, bg), "{} {name}", d.at);
            }
        }
    }

    // Each line takes the size its row says; a double-width line holds
    // half the grid's columns, so the cursor stops in the middle of the
    // grid's columns as the line counts them, which is its right edge.
    #[test]
    fn the_double_lines_take_their_sizes() {
        use vtium_term::LineSize::{DoubleHeightBottom, DoubleHeightTop, DoubleWidth, Single};
        for p in GUIDED {
            let d = Drawn::of(p, "screen/double-size");
            let sizes: Vec<_> = (0..14).map(|r| d.size(r)).collect();
            assert_eq!(
                sizes,
                [
                    DoubleWidth,
                    DoubleHeightTop,
                    DoubleHeightBottom,
                    DoubleWidth,
                    Single,
                    DoubleWidth,
                    Single,
                    DoubleWidth,
                    Single,
                    Single,
                    DoubleHeightTop,
                    DoubleHeightBottom,
                    DoubleWidth,
                    Single
                ],
                "{}",
                d.at
            );
            let ruler = "1234567890".repeat(4);
            assert_eq!(d.joined(3).trim_end(), &ruler[..20], "{}", d.at);
            assert_eq!(d.joined(4).trim_end(), ruler, "{}", d.at);
            assert_eq!(d.joined(5).trim_end(), "E".repeat(20), "{}", d.at);
            assert_eq!(d.joined(6).trim_end(), "E".repeat(40), "{}", d.at);
            assert_eq!(d.joined(1), d.joined(2), "{}", d.at);
            assert_eq!(d.joined(10), d.joined(11), "{}", d.at);
            let cols = d.term.screen().cols();
            assert_eq!(d.cells(7)[cols / 2 - 1], "X", "{}", d.at);
        }
    }

    // Twelve lines printed into a region of six rows leave lines 7 to 12
    // between the markers; the markers, the heading and the rows above
    // stay, and the region ends with the screen.
    #[test]
    fn only_the_scroll_region_scrolls() {
        for p in GUIDED {
            let d = Drawn::of(p, "screen/scroll-region");
            assert!(d.joined(1).contains("above the region"), "{}", d.at);
            assert!(d.joined(8).contains("below the region"), "{}", d.at);
            for (i, row) in (2..8).enumerate() {
                let want = format!("line {:2} of 12", i + 7);
                assert!(d.joined(row).starts_with(&want), "{} row {row}", d.at);
            }
            let screen = d.term.screen();
            let all: String = (0..screen.rows())
                .map(|r| text(&d.term, r, 0, screen.cols()))
                .collect();
            assert!(!all.contains("line  6 of 12"), "{}", d.at);
            let heading = &case("screen/scroll-region").title;
            let len = heading.chars().count();
            assert_eq!(&text(&d.term, d.row - 1, d.col, len), heading, "{}", d.at);
            assert_eq!(screen.margins(), (0, screen.rows() - 1), "{}", d.at);
        }
    }

    // Hebrew among Latin reads from the right, alef at the right of each
    // run; digits after Hebrew join its run but keep their own order, and
    // the brackets face what they hold. With mode 2501 set, a paragraph
    // that starts with Hebrew or Arabic runs from the grid's right edge.
    #[test]
    fn hebrew_reads_from_the_right() {
        for p in GUIDED {
            let d = Drawn::of(p, "screen/bidi");
            for (row, want) in [
                (1, "abc גבא xyz"),
                (2, "abc 123 גבא xyz"),
                (3, "abc (גבא) xyz"),
                (4, "גבא (והד) גבא"),
            ] {
                assert!(
                    d.joined(row).contains(want),
                    "{} row {row}: {}",
                    d.at,
                    d.joined(row)
                );
            }
            let cols = d.term.screen().cols();
            assert_eq!(d.cells(7)[cols - 1], "א", "{}", d.at);
            assert!(
                d.joined(7).trim().starts_with("והד 123 גבא"),
                "{}: {}",
                d.at,
                d.joined(7)
            );
            assert_eq!(d.cells(8)[cols - 1], "س", "{}", d.at);
        }
    }

    // Reverse video for the screen swaps every cell's colors: the default
    // background behind dark text, red text into dark letters on red,
    // yellow on blue into blue on yellow, and reversed text back to light
    // on dark.
    #[test]
    fn the_whole_screen_turns_to_reverse_video() {
        for p in GUIDED {
            let d = Drawn::of(p, "screen/reverse-screen");
            let frame = d.term.screen().frame(d.term.palette(), Age::NEVER);
            assert!(frame.reverse(), "{}", d.at);
            let pal = d.term.palette();
            let colors = |row, word| {
                let cell = d.cell(row, d.find(row, word));
                (cell.fg, cell.bg)
            };
            assert_eq!(colors(1, "light"), (pal.bg(), pal.fg()), "{}", d.at);
            assert_eq!(colors(2, "red"), (pal.bg(), d.color(1)), "{}", d.at);
            let yb = colors(2, "yellow on blue");
            assert_eq!(yb, (d.color(4), d.color(3)), "{}", d.at);
            assert_eq!(colors(3, "reversed"), (pal.fg(), pal.bg()), "{}", d.at);
        }
    }

    // OSC 4 changes color 1 after the text in it is written, and the text
    // takes the new color; the text in color 9 keeps its own.
    #[test]
    fn the_text_takes_the_palette_changed_after_it() {
        let orange = Rgb::new(255, 165, 0);
        for p in GUIDED {
            let d = Drawn::of(p, "screen/palette-change");
            let start = terminal(&profile(p).unwrap().layout().unwrap(), b"").unwrap();
            assert_eq!(d.color(1), orange, "{}", d.at);
            let one = d.find(1, "color 1");
            assert!(
                (one..one + 7).all(|c| d.cell(1, c).fg == orange),
                "{}",
                d.at
            );
            let on = d.find(2, "on color 1");
            assert_eq!(d.cell(2, on).bg, orange, "{}", d.at);
            let under = d.find(2, "underlined");
            assert_eq!(d.cell(2, under).fg, orange, "{}", d.at);
            let nine = d.find(4, "color 9");
            assert_eq!(d.cell(4, nine).fg, start.palette().color(9), "{}", d.at);
            assert_ne!(start.palette().color(1), orange, "{}", d.at);
        }
    }
}
