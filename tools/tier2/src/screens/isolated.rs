//! The isolated picture screens: each shows one of the interactions the
//! crowded picture screens draw together, in a few unifont cells, so that
//! a moved golden names its own cause (vtium/vtium#426).
//!
//! `pictures-kitty` stays as the check that its interactions draw
//! correctly together. Beside it, one screen shows each layer a picture
//! draws in, opaque and, above the text, half transparent; one shows a
//! half transparent picture over an opaque one; and one shows each kind of
//! scaling: shrunk, grown, fitted into a box of another shape, and a half
//! transparent picture shrunk. `pictures-selection` splits into the four
//! layer screens with all of their picture's cells selected, and the
//! picture above the text with only some of its cells selected. Each
//! selection screen is a layer screen with a selection, so a moved
//! selection golden can be read against its twin without one.
//! `pictures-sixel` stays whole: its three sixels show one interaction,
//! pictures made in a larger cell and shrunk into vtium's, on blank cells.
//!
//! References:
//! - ADR-1100 D4: the layers a picture draws in, and the selection's tint
//!   over pictures.
//! - ADR-1303 D2: pictures drawn at a size other than their own.

use super::Case;
use crate::draw::{Feed, Screen};
use crate::pictures::{self, Kitty};

/// The layer a kitty picture draws in, which its z picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Layer {
    BelowBackgrounds,
    BelowText,
    AboveText,
}

/// The one interaction an isolated screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shows {
    /// One picture at its own size in a layer, over the layer screens'
    /// text.
    Layer(Layer),
    /// The layer screen of that layer with every cell of its picture
    /// selected, and no other cell.
    Selected(Layer),
    /// The layer screen of that layer with some cells of its picture
    /// selected, and not all.
    SelectedPart(Layer),
    /// Pictures above the text drawn at a size other than their own, on
    /// blank cells.
    Scaled,
    /// A half transparent picture over an opaque one, both at their own
    /// size above the text, on blank cells.
    Stacked,
}

/// An isolated screen, the pictures it feeds and what it shows.
#[derive(Clone, Copy, Debug)]
pub(super) struct Isolated {
    pub(super) screen: Screen,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the tests read each screen's pictures")
    )]
    pub(super) pictures: &'static [Kitty],
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the tests read what each screen shows")
    )]
    pub(super) shows: Shows,
}

/// An isolated screen named `$name`, which feeds `$pictures` before its
/// first frame, over `$text` in a grid of `$grid` cells, with `$selection`.
macro_rules! isolated {
    ($name:literal, $desc:expr, $text:expr, $grid:expr, $pictures:path, $selection:expr, $shows:expr) => {{
        fn feed(f: &mut Feed) -> Result<(), String> {
            pictures::feed(f, $pictures)
        }
        Isolated {
            screen: Screen {
                pictures: Some(feed),
                selection: $selection,
                ..Screen::new($name, $desc, $text, $grid.0, $grid.1)
            },
            pictures: $pictures,
            shows: $shows,
        }
    }};
}

/// The selection over every cell of a layer screen's picture: its two
/// rows, which it covers from edge to edge.
const WHOLE: Option<((usize, usize), (usize, usize))> = Some(((0, 1), (9, 2)));

/// The selection over some cells of a layer screen's picture: the fourth
/// to the seventh cell of its first row.
const PART: Option<((usize, usize), (usize, usize))> = Some(((3, 1), (6, 1)));

const KITTY_BELOW_BACKGROUNDS_DESC: &str = "The picture below the cell backgrounds, alone of the pictures-kitty screen's interactions (ADR-1100 D4): opaque rings, 80×32 at their own size, over the second and third of four rows of ten unifont cells. The text reads `text above`; `te`, then `xt` on blue, a space, two green cells and ` on`; `red` on red, two spaces, `bold` in bold and a space; and `text below`. Correct: the rings show only through the cells of the default background, the blue, green and red cells stay solid, and the text draws over the rings.";
const KITTY_BELOW_TEXT_DESC: &str = "The picture below the text, alone of the pictures-kitty screen's interactions (ADR-1100 D4): an opaque pattern, 80×32 at its own size, over the second and third rows of pictures-kitty-below-backgrounds' text. Correct: the picture covers every background under it, the blue, green and red cells too, and the text draws over it.";
const KITTY_ABOVE_TEXT_DESC: &str = "The opaque picture above the text, alone of the pictures-kitty screen's interactions (ADR-1100 D4): an opaque pattern, 80×32 at its own size, over the second and third rows of pictures-kitty-below-backgrounds' text. Correct: the picture whole, hiding the text and the colored cells of its two rows, and the rows above and below it as they are.";
const KITTY_HALF_TRANSPARENT_DESC: &str = "The half transparent picture above the text, alone of the pictures-kitty screen's interactions (ADR-1100 D4): a picture 80×32 at its own size whose alpha runs in diagonal bands from about a sixth to almost opaque, over the second and third rows of pictures-kitty-below-backgrounds' text. Correct: the text and the blue, green and red cells show through the picture, dimmer where it is more opaque.";
const KITTY_HALF_TRANSPARENT_OVER_OPAQUE_DESC: &str = "A half transparent picture over an opaque one, alone of the pictures-kitty screen's interactions (ADR-1100 D4), both at their own size above blank unifont cells: opaque rings 64×48 over 8 by 3 cells, and a half transparent picture 40×32 over 5 by 2 cells from the third column of the second row. Correct: the rings show through the half transparent picture, and the rings around it are whole.";
const KITTY_SHRUNK_DESC: &str = "The shrunk pictures, alone of the pictures-kitty screen's interactions (ADR-1303 D2), on blank unifont cells: 48×48, 80×80 and 128×128 drawn in 4 by 2 cells, so shrunk by 1.5, 2.5 and 4, and 256×128 drawn in 4 by 1 cells, shrunk by 8. Correct: each picture fills its cells' box, filtered smoothly with no lost lines.";
const KITTY_GROWN_DESC: &str = "The grown pictures, alone of the pictures-kitty screen's interactions (ADR-1303 D2), on blank unifont cells: 16×16 drawn in 4 by 2 cells, so grown by 2, and 8×16 drawn in 3 by 3 cells, grown by 3. Correct: each picture fills its cells' box, filtered smoothly.";
const KITTY_FITTED_DESC: &str = "A picture put in a box of another shape, alone of the pictures-kitty screen's interactions (ADR-1303 D2), on blank unifont cells: 64×8 put in 4 by 2 cells, 32×32. vtium fits a picture into the box that kitty's columns and rows give, keeping its shape. Correct: the picture shrunk by 2 to 32×4, filtered smoothly with no lost lines, centred down its box, and the rest of the box blank.";
const KITTY_HALF_TRANSPARENT_SCALED_DESC: &str = "The scaled half transparent picture, alone of the pictures-kitty screen's interactions (ADR-1303 D2): 108×72 drawn in 9 by 3 unifont cells, 72×48, so shrunk by 1.5, on blank cells. Correct: the picture fills its cells' box, filtered smoothly with no lost lines over the default background, with no dark or light fringe at its edges or where its alpha changes.";

const SELECTION_BELOW_BACKGROUNDS_DESC: &str = "The pictures-kitty-below-backgrounds screen with every cell of its picture selected, both of its rows from edge to edge, and no other cell (ADR-1100 D4). With no selection color set, vtium draws a selected cell inverted, so its background is not the default, and the picture below the backgrounds shows only through cells of the default background. Correct: each selected cell drawn as a selected cell with no picture, in its own colors inverted, with none of the rings showing; the rows above and below unchanged.";
const SELECTION_BELOW_TEXT_DESC: &str = "The pictures-kitty-below-text screen with every cell of its picture selected, both of its rows from edge to edge, and no other cell (ADR-1100 D4). Correct: each selected cell shows the picture under its text, the text in the selection's colors, and the whole cell half tinted with the selection's color; the rows above and below unchanged.";
const SELECTION_ABOVE_TEXT_DESC: &str = "The pictures-kitty-above-text screen with every cell of its picture selected, both of its rows from edge to edge, and no other cell (ADR-1100 D4). Correct: the picture whole and half tinted with the selection's color, the text under it still hidden; the rows above and below unchanged.";
const SELECTION_HALF_TRANSPARENT_DESC: &str = "The pictures-kitty-half-transparent screen with every cell of its picture selected, both of its rows from edge to edge, and no other cell (ADR-1100 D4). Correct: each selected cell shows its text in the selection's colors through the picture, and the whole cell half tinted with the selection's color; the rows above and below unchanged.";
const SELECTION_EDGE_DESC: &str = "The pictures-kitty-above-text screen with four cells of its picture selected, the fourth to the seventh of its first row (ADR-1100 D4): selected cells beside unselected ones over the same opaque picture, and an unselected cell below each selected one. Correct: the four selected cells half tinted with the selection's color, every other cell of the picture as pictures-kitty-above-text draws it, and the picture running on across each edge of the selection with no step, gap or seam.";

/// The isolated screens, in the order the report lists them: the layer
/// screens and the stacked pictures, the selection screens, then the scale
/// screens.
pub(super) const ISOLATED: &[Isolated] = &[
    isolated!(
        "pictures-kitty-below-backgrounds",
        KITTY_BELOW_BACKGROUNDS_DESC,
        pictures::LAYER_TEXT,
        pictures::LAYER_GRID,
        pictures::LAYER_BELOW_BACKGROUNDS,
        None,
        Shows::Layer(Layer::BelowBackgrounds)
    ),
    isolated!(
        "pictures-kitty-below-text",
        KITTY_BELOW_TEXT_DESC,
        pictures::LAYER_TEXT,
        pictures::LAYER_GRID,
        pictures::LAYER_BELOW_TEXT,
        None,
        Shows::Layer(Layer::BelowText)
    ),
    isolated!(
        "pictures-kitty-above-text",
        KITTY_ABOVE_TEXT_DESC,
        pictures::LAYER_TEXT,
        pictures::LAYER_GRID,
        pictures::LAYER_ABOVE_TEXT,
        None,
        Shows::Layer(Layer::AboveText)
    ),
    isolated!(
        "pictures-kitty-half-transparent",
        KITTY_HALF_TRANSPARENT_DESC,
        pictures::LAYER_TEXT,
        pictures::LAYER_GRID,
        pictures::LAYER_HALF_TRANSPARENT,
        None,
        Shows::Layer(Layer::AboveText)
    ),
    isolated!(
        "pictures-kitty-half-transparent-over-opaque",
        KITTY_HALF_TRANSPARENT_OVER_OPAQUE_DESC,
        b"",
        (8, 3),
        pictures::HALF_TRANSPARENT_OVER_OPAQUE,
        None,
        Shows::Stacked
    ),
    isolated!(
        "pictures-selection-below-backgrounds",
        SELECTION_BELOW_BACKGROUNDS_DESC,
        pictures::LAYER_TEXT,
        pictures::LAYER_GRID,
        pictures::LAYER_BELOW_BACKGROUNDS,
        WHOLE,
        Shows::Selected(Layer::BelowBackgrounds)
    ),
    isolated!(
        "pictures-selection-below-text",
        SELECTION_BELOW_TEXT_DESC,
        pictures::LAYER_TEXT,
        pictures::LAYER_GRID,
        pictures::LAYER_BELOW_TEXT,
        WHOLE,
        Shows::Selected(Layer::BelowText)
    ),
    isolated!(
        "pictures-selection-above-text",
        SELECTION_ABOVE_TEXT_DESC,
        pictures::LAYER_TEXT,
        pictures::LAYER_GRID,
        pictures::LAYER_ABOVE_TEXT,
        WHOLE,
        Shows::Selected(Layer::AboveText)
    ),
    isolated!(
        "pictures-selection-half-transparent",
        SELECTION_HALF_TRANSPARENT_DESC,
        pictures::LAYER_TEXT,
        pictures::LAYER_GRID,
        pictures::LAYER_HALF_TRANSPARENT,
        WHOLE,
        Shows::Selected(Layer::AboveText)
    ),
    isolated!(
        "pictures-selection-edge",
        SELECTION_EDGE_DESC,
        pictures::LAYER_TEXT,
        pictures::LAYER_GRID,
        pictures::LAYER_ABOVE_TEXT,
        PART,
        Shows::SelectedPart(Layer::AboveText)
    ),
    isolated!(
        "pictures-kitty-shrunk",
        KITTY_SHRUNK_DESC,
        b"",
        (19, 2),
        pictures::SHRUNK,
        None,
        Shows::Scaled
    ),
    isolated!(
        "pictures-kitty-grown",
        KITTY_GROWN_DESC,
        b"",
        (8, 3),
        pictures::GROWN,
        None,
        Shows::Scaled
    ),
    isolated!(
        "pictures-kitty-fitted",
        KITTY_FITTED_DESC,
        b"",
        (6, 2),
        pictures::FITTED,
        None,
        Shows::Scaled
    ),
    isolated!(
        "pictures-kitty-half-transparent-scaled",
        KITTY_HALF_TRANSPARENT_SCALED_DESC,
        b"",
        (11, 3),
        pictures::HALF_TRANSPARENT_SCALED,
        None,
        Shows::Scaled
    ),
];

/// The isolated screens' cases, in [`ISOLATED`]'s order.
pub(super) const ISOLATED_CASES: &[Case] = &cases::<{ ISOLATED.len() }>(ISOLATED);

/// Each of `isolated`'s screens as a case, `N` in all.
const fn cases<const N: usize>(isolated: &[Isolated]) -> [Case; N] {
    assert!(N == isolated.len(), "every isolated screen once");
    let mut all = [Case {
        screen: isolated[0].screen,
    }; N];
    let mut i = 0;
    while i < N {
        all[i] = Case {
            screen: isolated[i].screen,
        };
        i += 1;
    }
    all
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{ISOLATED, Isolated, Layer, Shows};
    use crate::draw::{self, Screen};
    use crate::pictures::{self, Kitty};
    use crate::ppm::Image;

    /// Unifont's cell, which every isolated screen draws in.
    const CELL: (u32, u32) = (8, 16);

    /// A cell, a column and a row.
    type At = (usize, usize);

    /// The layer kitty's z puts a picture in.
    fn layer(z: i32) -> Layer {
        if z < -1_073_741_824 {
            Layer::BelowBackgrounds
        } else if z < 0 {
            Layer::BelowText
        } else {
            Layer::AboveText
        }
    }

    /// Whether every pixel of `k` is opaque.
    fn opaque(k: &Kitty) -> bool {
        let (w, h) = k.size;
        (0..h).all(|y| (0..w).all(|x| (k.rule)(x, y) >> 24 == 0xff))
    }

    /// The cells `k` covers: its box, or at its own size the cells its
    /// pixels reach.
    fn cells_of(k: &Kitty) -> BTreeSet<At> {
        let (w, h) = if k.cells == (0, 0) {
            (k.size.0.div_ceil(CELL.0), k.size.1.div_ceil(CELL.1))
        } else {
            k.cells
        };
        let (c0, r0) = k.at;
        (r0..r0 + h as usize)
            .flat_map(|r| (c0..c0 + w as usize).map(move |c| (c, r)))
            .collect()
    }

    /// The cells `screen`'s selection covers, from its first cell to its
    /// last in reading order across the grid.
    fn selected(screen: &Screen) -> BTreeSet<At> {
        let Some(((c0, r0), (c1, r1))) = screen.selection else {
            return BTreeSet::new();
        };
        let first = r0 * screen.cols + c0;
        let last = r1 * screen.cols + c1;
        (first..=last)
            .map(|i| (i % screen.cols, i / screen.cols))
            .collect()
    }

    /// The layer screen whose pictures and text `s` selects over.
    fn twin(s: &Isolated, l: Layer) -> Option<&'static Isolated> {
        ISOLATED.iter().find(|t| {
            t.shows == Shows::Layer(l)
                && std::ptr::eq(t.pictures, s.pictures)
                && t.screen.bytes == s.screen.bytes
                && (t.screen.cols, t.screen.rows) == (s.screen.cols, s.screen.rows)
        })
    }

    /// Checks `s` holds the one interaction it says it shows, and returns
    /// what is wrong.
    fn check(s: &Isolated) -> Result<(), String> {
        let screen = &s.screen;
        let grid: BTreeSet<At> = (0..screen.rows)
            .flat_map(|r| (0..screen.cols).map(move |c| (c, r)))
            .collect();
        for k in s.pictures {
            if !cells_of(k).is_subset(&grid) {
                return Err(format!("picture {} passes the grid's edge", k.id));
            }
        }
        let one_at_own_size = |l: Layer| -> Result<BTreeSet<At>, String> {
            let [k] = s.pictures else {
                return Err(format!("{} pictures, not one", s.pictures.len()));
            };
            if layer(k.z) != l || k.cells != (0, 0) || screen.bytes != pictures::LAYER_TEXT {
                return Err(format!(
                    "not one picture at its own size {l:?} over the layer text"
                ));
            }
            Ok(cells_of(k))
        };
        match s.shows {
            Shows::Layer(l) => {
                one_at_own_size(l)?;
                if screen.selection.is_some() {
                    return Err("a selection on a layer screen".into());
                }
            }
            Shows::Selected(l) | Shows::SelectedPart(l) => {
                let picture = one_at_own_size(l)?;
                let sel = selected(screen);
                let whole = matches!(s.shows, Shows::Selected(_));
                if whole && sel != picture {
                    return Err(format!(
                        "selects {sel:?}, not the picture's cells {picture:?}"
                    ));
                }
                if !whole && (sel.is_empty() || !sel.is_subset(&picture) || sel == picture) {
                    return Err(format!("selects {sel:?}, not some of the picture's cells"));
                }
                if twin(s, l).is_none() {
                    return Err("no layer screen draws the same without the selection".into());
                }
            }
            Shows::Scaled => {
                for k in s.pictures {
                    let own = (k.cells.0 * CELL.0, k.cells.1 * CELL.1) == k.size;
                    if k.cells == (0, 0) || own || layer(k.z) != Layer::AboveText {
                        return Err(format!("picture {} is not scaled above the text", k.id));
                    }
                }
                if !screen.bytes.is_empty() || screen.selection.is_some() {
                    return Err("scaled pictures over text or a selection".into());
                }
            }
            Shows::Stacked => {
                let [under, over] = s.pictures else {
                    return Err(format!("{} pictures, not two", s.pictures.len()));
                };
                let at_own_size = under.cells == (0, 0) && over.cells == (0, 0);
                let above = layer(under.z) == Layer::AboveText && over.z > under.z;
                if !at_own_size || !above || !opaque(under) || opaque(over) {
                    return Err("not a half transparent picture over an opaque one".into());
                }
                if !cells_of(over).is_subset(&cells_of(under)) {
                    return Err("the half transparent picture passes the opaque one".into());
                }
                if !screen.bytes.is_empty() || screen.selection.is_some() {
                    return Err("the pictures over text or a selection".into());
                }
            }
        }
        Ok(())
    }

    // vtium/vtium#426: each isolated screen shows one interaction, so a
    // moved golden names its cause. A layer screen holds one picture at its
    // own size over the layer text; a selection screen is a layer screen
    // with a selection over all or some of its picture's cells, and that
    // layer screen exists; the scale screens hold scaled pictures over
    // blank cells; the stacked screen, a half transparent picture over an
    // opaque one.
    #[test]
    fn each_isolated_screen_holds_the_one_interaction_it_shows() {
        let wrong: Vec<String> = ISOLATED
            .iter()
            .filter_map(|s| check(s).err().map(|e| format!("{}: {e}", s.screen.name)))
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The cells where `a` and `b`, drawn on the same grid, differ.
    fn differing(a: &Image, b: &Image) -> BTreeSet<At> {
        assert_eq!((a.width(), a.height()), (b.width(), b.height()));
        let mut out = BTreeSet::new();
        for y in 0..a.height() {
            let (ra, rb) = (a.row(y), b.row(y));
            for x in 0..a.width() {
                let i = x as usize * 3;
                if ra[i..i + 3] != rb[i..i + 3] {
                    out.insert(((x / CELL.0) as usize, (y / CELL.1) as usize));
                }
            }
        }
        out
    }

    fn drawn(screen: &Screen) -> Image {
        draw::draw(screen).unwrap_or_else(|e| panic!("{}: {e}", screen.name))
    }

    // A selection screen's drawing differs from the same screen without
    // the selection, its layer screen's drawing, in every selected cell
    // and in no other: the selection, and nothing else, is what moves.
    #[test]
    fn a_selection_screen_differs_from_its_layer_screen_only_in_the_selected_cells() {
        for s in ISOLATED {
            let (Shows::Selected(_) | Shows::SelectedPart(_)) = s.shows else {
                continue;
            };
            let plain = Screen {
                selection: None,
                ..s.screen
            };
            let moved = differing(&drawn(&s.screen), &drawn(&plain));
            assert_eq!(moved, selected(&s.screen), "{}", s.screen.name);
        }
    }

    /// The cells of [`pictures::LAYER_TEXT`] with a background color of
    /// their own: `xt` on blue and the two green cells of the second row,
    /// and `red` on red in the third.
    const COLORED: [At; 7] = [(2, 1), (3, 1), (5, 1), (6, 1), (0, 2), (1, 2), (2, 2)];

    // A layer screen's picture changes only its own cells, and draws as its
    // layer says against the text alone: below the backgrounds, it leaves
    // the colored cells as they are and shows in every other cell; below
    // the text or half transparent above it, it shows in every cell; opaque
    // above the text, its cells are its own pixels exactly.
    #[test]
    fn a_layer_screens_picture_draws_in_its_cells_as_its_layer_says() {
        for s in ISOLATED {
            let Shows::Layer(l) = s.shows else {
                continue;
            };
            let name = s.screen.name;
            let [k] = s.pictures else {
                panic!("{name}: one picture");
            };
            let with = drawn(&s.screen);
            let text = drawn(&Screen {
                pictures: None,
                ..s.screen
            });
            let moved = differing(&with, &text);
            let cells = cells_of(k);
            let expected: BTreeSet<At> = match l {
                Layer::BelowBackgrounds => cells
                    .iter()
                    .copied()
                    .filter(|c| !COLORED.contains(c))
                    .collect(),
                Layer::BelowText | Layer::AboveText => cells.clone(),
            };
            assert_eq!(moved, expected, "{name}: the cells the picture changes");
            if l == Layer::AboveText && opaque(k) {
                let (x0, y0) = (k.at.0 as u32 * CELL.0, k.at.1 as u32 * CELL.1);
                for y in 0..k.size.1 {
                    let row = with.row(y0 + y);
                    for x in 0..k.size.0 {
                        let i = (x0 + x) as usize * 3;
                        let p = (k.rule)(x, y);
                        let own = [(p >> 16) as u8, (p >> 8) as u8, p as u8];
                        assert_eq!(row[i..i + 3], own, "{name}: the picture's pixel {x},{y}");
                    }
                }
            }
        }
    }
}
