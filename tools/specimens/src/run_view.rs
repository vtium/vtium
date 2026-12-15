//! Run views: test cases of vtium's test repository ([`vtium_testcases`])
//! side by side on a grid of any size, each with its title above it.
//!
//! A caller names the test cases it wants and the grid it draws on. The
//! test cases that share a screen go into columns as the card's pages
//! fill theirs ([`crate::profiles::columns`]), and a screen holds as many
//! columns side by side as the grid's width holds, centered. An isolated
//! test case takes a run view of its own after them, drawn from the
//! grid's left edge, or with its last column on the grid's last when it
//! judges the right edge. The titles and fixtures are written as the
//! card writes its own ([`crate::card`]), so a run view and a card page
//! draw a test case alike.
//!
//! The showcase draws its scenes of test cases as run views (the scripts
//! `tools/tier3/guest/screens/showcase-*.sh` that call `run_view`), and
//! `specimens run-view` writes the bytes of one.
//!
//! References:
//! - ADR-1503 D11: a run view holds as many test cases side by side as the
//!   terminal's columns hold, and an isolated test case runs alone.

use vtium_term::{Age, Glyph, Terminal};
use vtium_testcases::TestCase;

use crate::card::{self, COLS, RESET};
use crate::draw::grid_terminal;
use crate::profiles::{Placed, columns};

/// The screens of a set of test cases on one grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunView {
    pub cols: usize,
    pub rows: usize,
    /// Each screen's test cases, the shared screens first in the order
    /// they were named, then one screen for each isolated test case.
    screens: Vec<Vec<Placed>>,
}

impl RunView {
    /// The run views of the test cases `ids` on a grid `cols` by `rows`.
    /// It refuses an id the repository does not hold, an id named twice,
    /// and a grid too narrow for a test case or too short for one with
    /// its title.
    pub fn new(ids: &[&str], cols: usize, rows: usize) -> Result<RunView, String> {
        let all = vtium_testcases::cases();
        let mut picked: Vec<usize> = Vec::new();
        for id in ids {
            let i = all
                .iter()
                .position(|c| c.id == *id)
                .ok_or_else(|| format!("the test repository holds no test case {id}"))?;
            if picked.contains(&i) {
                return Err(format!("{id} is named twice"));
            }
            picked.push(i);
        }
        for &i in &picked {
            let c = &all[i];
            if c.size.cols > cols || 1 + c.size.rows > rows {
                return Err(format!(
                    "{} takes {}x{} cells with its title, more than the grid's {cols}x{rows}",
                    c.id,
                    c.size.cols,
                    1 + c.size.rows
                ));
            }
        }
        let across = (cols / COLS).max(1);
        let shared = picked
            .iter()
            .copied()
            .filter(|&i| all[i].isolated.is_none());
        let filled: Vec<_> = columns(shared, rows, 0)
            .into_iter()
            .filter(|c| !c.is_empty())
            .collect();
        let mut screens: Vec<Vec<Placed>> = filled
            .chunks(across)
            .map(|screen| {
                let left = (cols - screen.len() * COLS) / 2;
                screen
                    .iter()
                    .enumerate()
                    .flat_map(|(n, column)| {
                        column.iter().map(move |&(case, top)| Placed {
                            case,
                            top,
                            left: left + n * COLS,
                        })
                    })
                    .collect()
            })
            .collect();
        for &i in picked.iter().filter(|&&i| all[i].isolated.is_some()) {
            let c = &all[i];
            let left = if c.right_edge { cols - c.size.cols } else { 0 };
            screens.push(vec![Placed {
                case: i,
                top: 0,
                left,
            }]);
        }
        Ok(RunView {
            cols,
            rows,
            screens,
        })
    }

    /// How many screens the test cases take.
    pub fn screens(&self) -> usize {
        self.screens.len()
    }

    /// The test cases screen `n`, from 0, shows; none past the last.
    pub fn placed(&self, n: usize) -> &[Placed] {
        self.screens.get(n).map_or(&[], Vec::as_slice)
    }

    /// The bytes of screen `n`, from 0: what an isolated test case of an
    /// earlier screen set put back ([`RESET`]), the screen erased, and its
    /// test cases. The cursor stays where the last fixture leaves it.
    pub fn bytes(&self, n: usize) -> Vec<u8> {
        let mut out = RESET.to_vec();
        out.extend(b"\x1b[H\x1b[2J");
        out.extend(card::test_cases(self.placed(n)));
        out
    }

    /// Screen `n` drawn on a terminal of the grid, and checked: each test
    /// case within the grid, no two sharing a cell, an isolated test case
    /// alone on its screen, each title on the row above its fixture, and
    /// nothing drawn outside the test cases. An isolated test case may
    /// draw across its whole rows, as a double-width line or a paragraph
    /// that starts at the right edge does, and one that judges the right
    /// edge may wrap to the row below its last. The error names the first
    /// fault.
    pub fn check(&self, n: usize) -> Result<(), String> {
        self.check_drawn(n, &self.bytes(n))
    }

    /// [`RunView::check`] of screen `n` drawn from `bytes`.
    fn check_drawn(&self, n: usize, bytes: &[u8]) -> Result<(), String> {
        let all = vtium_testcases::cases();
        let placed = self.placed(n);
        let grid = format!("{}x{}", self.cols, self.rows);
        // each test case's box: its title's row and its fixture's rows
        let mut boxes: Vec<(&TestCase, Placed)> = Vec::new();
        for &p in placed {
            let c = &all[p.case];
            if p.top + 1 + c.size.rows > self.rows || p.left + c.size.cols > self.cols {
                return Err(format!("{} runs past the grid's {grid}", c.id));
            }
            if c.isolated.is_some() && placed.len() > 1 {
                return Err(format!("{} is isolated and shares a screen", c.id));
            }
            for &(d, q) in &boxes {
                let apart = p.top + 1 + c.size.rows <= q.top
                    || q.top + 1 + d.size.rows <= p.top
                    || p.left + c.size.cols <= q.left
                    || q.left + d.size.cols <= p.left;
                if !apart {
                    return Err(format!("{} and {} share cells", d.id, c.id));
                }
            }
            boxes.push((c, p));
        }
        let term = grid_terminal(self.cols, self.rows, bytes)?;
        for (c, p) in &boxes {
            let title = text(&term, p.top, p.left, c.title.chars().count());
            if title != c.title {
                return Err(format!("{}'s title reads {title:?}", c.id));
            }
        }
        let frame = term.screen().frame(term.palette(), Age::NEVER);
        for row in 0..self.rows {
            for col in 0..self.cols {
                let cell = frame.cell(row, col).expect("a cell of the grid");
                // reverse video for the screen gives every cell a
                // background, so only a glyph counts as drawn there
                let drawn = (!cell.default_bg && !frame.reverse())
                    || matches!(cell.glyph, Glyph::Char(ch) if ch != ' ')
                    || matches!(cell.glyph, Glyph::Cluster(_));
                let inside = boxes.iter().any(|(c, p)| {
                    let below = p.top + 1 + c.size.rows + usize::from(c.right_edge);
                    let across =
                        c.isolated.is_some() || (p.left..p.left + c.size.cols).contains(&col);
                    (p.top..below).contains(&row) && across
                });
                if drawn && !inside {
                    return Err(format!(
                        "the run view on {grid} draws at row {row}, column {col}, outside its test cases"
                    ));
                }
            }
        }
        Ok(())
    }
}

/// The text of `n` cells of `term`'s row `row` from column `col`; the
/// second cell of a wide character adds nothing.
fn text(term: &Terminal, row: usize, col: usize, n: usize) -> String {
    let frame = term.screen().frame(term.palette(), Age::NEVER);
    (col..col + n)
        .map(|c| match frame.cell(row, c).map(|c| c.glyph) {
            Some(Glyph::Char(ch)) => ch.to_string(),
            Some(Glyph::Cluster(s)) => s.to_owned(),
            _ => String::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use vtium_testcases::cases;

    /// The ids of every test case, shared and isolated.
    fn ids() -> Vec<&'static str> {
        cases().iter().map(|c| c.id.as_str()).collect()
    }

    /// Grids a run view is drawn on in these tests: one test case wide,
    /// an 80-column console, the showcase's grid and a wide one.
    const GRIDS: [(usize, usize); 5] = [(40, 26), (80, 25), (80, 30), (120, 27), (170, 48)];

    // Every test case is on exactly one screen of a run view of all of
    // them, each screen passes the check, and each isolated test case has
    // a screen of its own after the shared ones.
    #[test]
    fn a_run_view_of_every_test_case_shows_each_once() {
        for (cols, rows) in GRIDS {
            let view = RunView::new(&ids(), cols, rows).unwrap();
            let mut seen = vec![0; cases().len()];
            let mut alone = Vec::new();
            for n in 0..view.screens() {
                view.check(n)
                    .unwrap_or_else(|e| panic!("{cols}x{rows} screen {n}: {e}"));
                for p in view.placed(n) {
                    seen[p.case] += 1;
                    if cases()[p.case].isolated.is_some() {
                        alone.push(n);
                    }
                }
            }
            assert!(seen.iter().all(|&n| n == 1), "{cols}x{rows}: {seen:?}");
            let isolated = cases().iter().filter(|c| c.isolated.is_some()).count();
            let first = view.screens() - isolated;
            assert_eq!(
                alone,
                (first..view.screens()).collect::<Vec<_>>(),
                "{cols}x{rows}"
            );
        }
    }

    // A screen holds as many columns of test cases side by side as the
    // grid's width holds, centered, and the test cases in the order named.
    #[test]
    fn test_cases_go_side_by_side_in_the_order_named() {
        let named = [
            "sprites/boxes",
            "sprites/blocks",
            "sprites/braille",
            "sprites/legacy",
        ];
        let view = RunView::new(&named, 120, 12).unwrap();
        assert_eq!(view.screens(), 1);
        let at: Vec<(&str, usize, usize)> = view
            .placed(0)
            .iter()
            .map(|p| (cases()[p.case].id.as_str(), p.top, p.left))
            .collect();
        assert_eq!(
            at,
            [
                ("sprites/boxes", 0, 0),
                ("sprites/blocks", 7, 0),
                ("sprites/braille", 0, 40),
                ("sprites/legacy", 0, 80),
            ]
        );
        // two columns on the same grid stand in its middle 80 columns
        let two = RunView::new(&named[..2], 120, 7).unwrap();
        let lefts: Vec<usize> = two.placed(0).iter().map(|p| p.left).collect();
        assert_eq!(lefts, [20, 60]);
        // more columns than the width holds go on to a second screen
        let narrow = RunView::new(&named, 80, 12).unwrap();
        assert_eq!(narrow.screens(), 2);
        assert_eq!(cases()[narrow.placed(1)[0].case].id, "sprites/legacy");
    }

    // An isolated test case takes a screen of its own even when the
    // shared test cases leave room beside it, and one that judges the
    // right edge ends on the grid's last column.
    #[test]
    fn an_isolated_test_case_runs_alone() {
        let view = RunView::new(
            &["screen/double-size", "text/ascii", "emoji/wide-margin"],
            120,
            27,
        )
        .unwrap();
        let shown: Vec<Vec<(&str, usize)>> = (0..view.screens())
            .map(|n| {
                view.placed(n)
                    .iter()
                    .map(|p| (cases()[p.case].id.as_str(), p.left))
                    .collect()
            })
            .collect();
        assert_eq!(
            shown,
            [
                vec![("text/ascii", 40)],
                vec![("screen/double-size", 0)],
                vec![("emoji/wide-margin", 80)]
            ]
        );
    }

    // The bytes start with the reset and an erased screen, and the title
    // of each test case is drawn on the row above its fixture.
    #[test]
    fn the_bytes_erase_the_screen_and_title_each_test_case() {
        let view = RunView::new(&["text/ascii", "text/cjk"], 80, 25).unwrap();
        let bytes = view.bytes(0);
        assert!(bytes.starts_with(RESET), "{bytes:?}");
        assert_eq!(&bytes[RESET.len()..RESET.len() + 7], b"\x1b[H\x1b[2J");
        let term = grid_terminal(80, 25, &bytes).unwrap();
        assert_eq!(text(&term, 0, 20, 5), "ASCII");
        assert_eq!(text(&term, 4, 20, 30), "CJK and Hangul, two cells each");
        assert_eq!(view.bytes(1), view.bytes(7));
    }

    // A run view refuses an id it does not know, an id named twice, and a
    // grid that cannot hold a test case.
    #[test]
    fn a_run_view_refuses_what_it_cannot_draw() {
        let refused = |ids: &[&str], cols, rows| RunView::new(ids, cols, rows).unwrap_err();
        assert_eq!(
            refused(&["text/nothing"], 80, 25),
            "the test repository holds no test case text/nothing"
        );
        assert_eq!(
            refused(&["text/ascii", "text/ascii"], 80, 25),
            "text/ascii is named twice"
        );
        assert_eq!(
            refused(&["text/ascii"], 39, 25),
            "text/ascii takes 40x4 cells with its title, more than the grid's 39x25"
        );
        assert_eq!(
            refused(&["emoji/utf-8"], 80, 15),
            "emoji/utf-8 takes 40x16 cells with its title, more than the grid's 80x15"
        );
    }

    /// A run view on `cols` by `rows` whose one screen is `placed`, as a
    /// faulty layout would give.
    fn laid(placed: &[(&str, usize, usize)], cols: usize, rows: usize) -> RunView {
        let index = |id| cases().iter().position(|c| c.id == id).unwrap();
        RunView {
            cols,
            rows,
            screens: vec![
                placed
                    .iter()
                    .map(|&(id, top, left)| Placed {
                        case: index(id),
                        top,
                        left,
                    })
                    .collect(),
            ],
        }
    }

    // The check finds two test cases that share cells, an isolated test
    // case beside another, a test case past the grid's edge, and a
    // fixture that draws outside its test case.
    #[test]
    fn the_check_finds_each_fault() {
        let fault = |placed: &[(&str, usize, usize)], cols, rows| {
            laid(placed, cols, rows).check(0).unwrap_err()
        };
        assert_eq!(
            fault(&[("text/ascii", 0, 0), ("text/latin", 2, 0)], 80, 25),
            "text/ascii and text/latin share cells"
        );
        assert_eq!(
            fault(&[("text/ascii", 0, 0), ("text/latin", 0, 20)], 80, 25),
            "text/ascii and text/latin share cells"
        );
        assert_eq!(
            fault(
                &[("text/ascii", 0, 0), ("screen/double-size", 0, 40)],
                80,
                25
            ),
            "screen/double-size is isolated and shares a screen"
        );
        assert_eq!(
            fault(&[("text/ascii", 0, 41)], 80, 25),
            "text/ascii runs past the grid's 80x25"
        );
        assert_eq!(
            fault(&[("emoji/utf-8", 10, 0)], 80, 25),
            "emoji/utf-8 runs past the grid's 80x25"
        );
        // a fixture that draws outside its test case: the double-size
        // test case's wide rows may reach past its 40 columns, because it
        // is isolated, and a cell below its rows may not hold anything
        let alone = laid(&[("screen/double-size", 0, 0)], 120, 27);
        assert_eq!(alone.check(0), Ok(()));
        let mut stray = alone.bytes(0);
        stray.extend(b"\x1b[20;70Hx");
        assert_eq!(
            alone.check_drawn(0, &stray).unwrap_err(),
            "the run view on 120x27 draws at row 19, column 69, outside its test cases"
        );
        let shared = laid(&[("text/ascii", 0, 40)], 120, 27);
        let mut beside = shared.bytes(0);
        beside.extend(b"\x1b[2;81Hx");
        assert_eq!(
            shared.check_drawn(0, &beside).unwrap_err(),
            "the run view on 120x27 draws at row 1, column 80, outside its test cases"
        );
    }

    /// The run views the showcase's scenes draw: for each script
    /// `showcase-*.sh` that calls `run_view GRID ID...`, its name, its
    /// grid and its ids.
    fn showcase_scenes() -> Vec<(String, usize, usize, Vec<String>)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tier3/guest/screens");
        let mut out = Vec::new();
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if !(name.starts_with("showcase-") && name.ends_with(".sh")) {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for line in text.lines() {
                let Some(rest) = line.strip_prefix("run_view ") else {
                    continue;
                };
                let mut words = rest.split_whitespace();
                let grid = words.next().unwrap();
                let (cols, rows) = grid.split_once('x').unwrap();
                let ids = words.map(str::to_owned).collect();
                out.push((
                    name.clone(),
                    cols.parse().unwrap(),
                    rows.parse().unwrap(),
                    ids,
                ));
            }
        }
        out.sort();
        out
    }

    // Each showcase scene that is a run view names test cases that fit
    // one screen of the grid it names, and that screen passes the check.
    #[test]
    fn each_showcase_run_view_fits_its_grid() {
        let scenes = showcase_scenes();
        assert!(scenes.len() >= 3, "{scenes:?}");
        for (name, cols, rows, ids) in scenes {
            let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
            let view = RunView::new(&ids, cols, rows).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(view.screens(), 1, "{name}: {ids:?}");
            view.check(0).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
}
