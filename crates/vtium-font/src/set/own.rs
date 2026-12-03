//! vtium's built-in font, "vtium built-in": the font vtium draws its own
//! messages in, and the font it draws with when every other font is
//! missing or unusable. It is compiled into the binary as three strikes,
//! 8×8, 8×16 and 16×32, each cut by `build.rs` from its source with the
//! list in `data/builtin-chars.txt` and trusted by construction. The font
//! holds printable ASCII, Latin-1, the ellipsis, the four arrows, box
//! drawing and blocks, the focus mark's circles, and the rest of IBM code
//! page 437, and nothing else. The 8×8 strike takes four of code page
//! 437's characters from vtium's own glyphs, because Unscii-8 lacks them.
//!
//! A cell under 16 pixels high draws the 8×8 strike, one from 16 to 31 the
//! 8×16 strike, and one from 32 the 16×32 strike, at the largest whole
//! multiple of the strike that fits the cell ([`face`]). The font's face
//! ([`OwnFace`]) draws every character outside the list as a hollow box,
//! which vtium draws itself, as it draws its sprites.
//!
//! References:
//! - ADR-1204 D1: the built-in font, its list, its strikes, which strike
//!   draws which cell, its name, and the hollow box for every other
//!   character.

use std::sync::{Arc, OnceLock};

use super::face::SetFace;
use super::read::Set;
use crate::face::{Cell, Decorations, Face, REPLACEMENT, Style, Width};
use crate::glyph::Glyph;
use crate::policy::{RangeCoverage, SpritePolicy};
use crate::script::{Origin, Script};
use crate::sprite::{Range, hollow_box};

pub use super::own_list::SET_NAME;

/// The font's name, as its sets' provenance and vtium's documents give
/// it. A subset of Terminus is a modified version of it, and "Terminus
/// Font" is a reserved name, so the strikes carry vtium's own name.
pub const NAME: &str = "vtium built-in"; // not on screen: the built-in font set's name, which vtium.conf names and vtium matches

include!(concat!(env!("OUT_DIR"), "/builtin_chars.rs"));

/// Whether the built-in font's list holds `c`. A message whose every
/// character it holds reads in the built-in font on every head.
pub fn holds(c: char) -> bool {
    super::own_list::listed(LIST, u32::from(c))
}

/// The strike's bytes, as the build packed them, smallest first.
const BYTES: [&[u8]; 3] = [
    include_bytes!(concat!(env!("OUT_DIR"), "/builtin-8x8.vtglass")),
    include_bytes!(concat!(env!("OUT_DIR"), "/builtin-8x16.vtglass")),
    include_bytes!(concat!(env!("OUT_DIR"), "/builtin-16x32.vtglass")),
];

/// The strike numbered `n`, smallest first, read the first time it is
/// asked for. `None` for a number past the last strike, or if the build
/// packed a strike its own reader refuses, which the tests hold against.
pub fn strike(n: usize) -> Option<&'static Arc<Set>> {
    static SLOTS: [OnceLock<Option<Arc<Set>>>; 3] = [const { OnceLock::new() }; 3];
    let bytes = *BYTES.get(n)?;
    SLOTS
        .get(n)?
        .get_or_init(|| Set::from_static(bytes).ok().map(Arc::new))
        .as_ref()
}

/// The strike that draws in `cell`, by its number, and the whole multiple
/// it draws at: by the cell's height, the 8×8 strike under 16 pixels, the
/// 8×16 strike from 16 to 31 and the 16×32 strike from 32. A strike more
/// than 2 pixels wider than the cell gives way to the next smaller one, as
/// a built-in glyph may reach 1 pixel into the cell on each side. The
/// multiple is the largest that fits the cell in both directions, and at
/// least 1.
pub fn choose(cell: Cell) -> (usize, u32) {
    let by_height = match cell.height {
        0..16 => 0,
        16..32 => 1,
        _ => 2,
    };
    let fits = |&(width, _): &(u16, u16)| u32::from(width) <= cell.width.saturating_add(2);
    let (n, &(width, height)) = CELLS
        .iter()
        .enumerate()
        .filter(|(n, _)| *n <= by_height)
        .rev()
        .find(|(n, s)| *n == 0 || fits(s))
        .unwrap_or((0, &CELLS[0]));
    let across = cell.width.checked_div(u32::from(width));
    let down = cell.height.checked_div(u32::from(height));
    let scale = across.zip(down).map_or(1, |(a, d)| a.min(d).max(1));
    (n, scale)
}

/// The built-in font's face for `cell`: the strike [`choose`] picks, at
/// its multiple. Its own cell is that multiple of the strike's, which the
/// caller centres in `cell` where the two differ. `None` where that
/// multiple's cell is past [`crate::CELL_SIDE_MAX`], as for a cell past
/// every bound.
pub fn face(cell: Cell) -> Option<OwnFace> {
    let (n, scale) = choose(cell);
    let &(width, height) = CELLS.get(n)?;
    let (width, height) = (
        u32::from(width).checked_mul(scale)?,
        u32::from(height).checked_mul(scale)?,
    );
    if width.max(height) > crate::CELL_SIDE_MAX {
        return None;
    }
    SetFace::new(Arc::clone(strike(n)?), height).map(|face| OwnFace { face })
}

/// The built-in font's face at one strike and multiple: the strike's
/// glyphs, and the hollow box as its U+25A1, the glyph a font draws for a
/// character it lacks. So when the built-in font is all vtium has, every
/// character outside its list draws as a hollow box as wide as the
/// character's cells, and a question mark, which the font holds, never
/// stands in for a missing character.
///
/// References:
/// - ADR-1204 D1: every character outside the list draws as a hollow box
///   as wide as its cells.
/// - ADR-1200 D22, step 6: the replacement glyph is U+25A1.
#[derive(Clone, Debug)]
pub struct OwnFace {
    face: SetFace,
}

impl OwnFace {
    /// The strike's face, at the face's multiple, without the hollow box.
    pub fn set_face(&self) -> &SetFace {
        &self.face
    }
}

/// Whether `cluster` is U+25A1 alone, the hollow box.
fn hollow(cluster: &[char]) -> bool {
    cluster == [REPLACEMENT]
}

/// The hollow box `cells` cells of `cell` wide, one cell or two.
fn boxed(cell: Cell, cells: u32) -> Option<Glyph> {
    let width = if cells >= 2 {
        Width::Wide
    } else {
        Width::Narrow
    };
    hollow_box(cell, width)
}

impl Face for OwnFace {
    fn cell(&self) -> Cell {
        self.face.cell()
    }
    fn size_step(&self) -> u32 {
        self.face.size_step()
    }
    fn has_glyph(&self, c: char) -> bool {
        c == REPLACEMENT || self.face.has_glyph(c)
    }
    fn coverage(&self, range: Range) -> RangeCoverage {
        self.face.coverage(range)
    }
    fn sprite_policy(&self) -> SpritePolicy {
        self.face.sprite_policy()
    }
    fn advance(&self, c: char) -> Option<Width> {
        match c {
            REPLACEMENT => Some(Width::Narrow),
            _ => self.face.advance(c),
        }
    }
    fn draw(&self, cluster: &[char], style: Style) -> Option<Glyph> {
        self.draw_cells(cluster, style, 1)
    }
    /// The hollow box for U+25A1, as wide as `cells`, else the strike's
    /// glyph.
    fn draw_cells(&self, cluster: &[char], style: Style, cells: u32) -> Option<Glyph> {
        match hollow(cluster) {
            true => boxed(self.cell(), cells),
            false => self.face.draw(cluster, style),
        }
    }
    fn last_resort(&self, style: Style) -> Option<Glyph> {
        self.face.last_resort(style)
    }
    fn decorations(&self) -> Decorations {
        self.face.decorations()
    }
    fn script_decorations(&self, script: Script) -> Decorations {
        self.face.script_decorations(script)
    }
    fn strike_decorations(&self) -> Decorations {
        self.face.strike_decorations()
    }
    fn scale(&self) -> u32 {
        self.face.scale()
    }
    /// The strike's glyph at scale 1. The hollow box has none: it is drawn
    /// at the cell's own size, with the light line of that size, as a
    /// sprite is.
    fn draw_unscaled(&self, cluster: &[char], style: Style) -> Option<Glyph> {
        match hollow(cluster) {
            true => None,
            false => self.face.draw_unscaled(cluster, style),
        }
    }
    fn last_resort_unscaled(&self, style: Style) -> Option<Glyph> {
        self.face.last_resort_unscaled(style)
    }
    fn strike(&self) -> Option<(Cell, u32)> {
        self.face.strike()
    }
    fn draw_multiple(&self, cluster: &[char], style: Style, multiple: u32) -> Option<Glyph> {
        match hollow(cluster) {
            true => {
                let (cell, _) = self.face.strike()?;
                let cell = Cell {
                    width: cell.width.saturating_mul(multiple.max(1)),
                    height: cell.height.saturating_mul(multiple.max(1)),
                };
                boxed(cell, 1)
            }
            false => self.face.draw_multiple(cluster, style, multiple),
        }
    }
    fn origin(&self, cluster: &[char], style: Style) -> Origin {
        self.face.origin(cluster, style)
    }
}

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]
mod tests {
    use super::super::cut::{self, STRIKES};
    use super::*;
    use crate::face::Face;

    fn cell(width: u32, height: u32) -> Cell {
        Cell { width, height }
    }

    /// Whether the built-in font's list holds every character of `text`.
    fn holds_all(text: &str) -> bool {
        text.chars().all(holds)
    }

    /// The characters of IBM code page 437 that the ranges above leave
    /// out, as ADR-1204 D1's last bullet writes them.
    const CP437_REST: &str = "☺☻♥♦♣♠•◘◙♂♀♪♫☼►◄↕‼▬↨∟↔▲▼⌂₧ƒ⌐αΓπΣστΦΘΩδ∞φε∩≡≥≤⌠⌡≈∙√ⁿ■";

    /// The characters ADR-1204 D1 lists, the four arrows that a notice
    /// names a chord's arrow key with, and the rest of code page 437, from
    /// the list file the build reads.
    #[test]
    fn the_list_holds_d1s_ranges() {
        let d1 = [
            (0x20, 0x7E),
            (0xA0, 0xFF),
            (0x2026, 0x2026),
            (0x2190, 0x2193),
            (0x2500, 0x259F),
            (0x25CB, 0x25CB),
            (0x25CF, 0x25CF),
        ];
        assert_eq!(LIST[..d1.len()], d1);
        let rest: Vec<u32> = LIST[d1.len()..].iter().flat_map(|&(a, b)| a..=b).collect();
        let mut cp437: Vec<u32> = CP437_REST.chars().map(u32::from).collect();
        cp437.sort_unstable();
        assert_eq!(cp437.len(), 52);
        assert_eq!(rest, cp437, "the list's code page 437 lines");
        let all: Vec<u32> = LIST.iter().flat_map(|&(a, b)| a..=b).collect();
        assert_eq!(all.len(), 410, "ADR-1204 D1's count");
        assert!(holds('A') && holds('\u{b7}') && holds('\u{2026}') && holds('\u{25cf}'));
        assert!(!holds('\u{1f}') && !holds('\u{7f}') && !holds('\u{2196}') && !holds('中'));
        assert!(holds_all("● desk · console 2 of 3") && !holds_all("Tastatur ⇧"));
    }

    /// Each strike holds every character of the list that its sources
    /// hold, the same glyph, and no character beyond the list. Terminus
    /// lacks ten characters of the list, which vtium's sprites draw. The
    /// 8×8 strike holds every character of the list: Unscii-8 and vtium's
    /// own four glyphs hold them all.
    #[test]
    fn each_strike_holds_every_listed_character_its_source_holds() {
        let root = env!("CARGO_MANIFEST_DIR");
        let list = std::fs::read_to_string(format!("{root}/data/builtin-chars.txt")).unwrap();
        let ranges = cut::list(&list).unwrap();
        let lacking: Vec<u32> = (0x2504..=0x2507)
            .chain(0x254C..=0x254F)
            .chain([0x2594, 0x2595])
            .collect();
        for (n, s) in STRIKES.iter().enumerate() {
            let text = std::fs::read_to_string(format!("{root}/{}", s.path)).unwrap();
            let own_text = s
                .own
                .map(|p| std::fs::read_to_string(format!("{root}/{p}")).unwrap());
            let source = cut::read(s, &text, own_text.as_deref()).unwrap();
            let set = strike(n).expect("a strike the reader takes");
            let own = cell(s.width.into(), s.height.into());
            assert_eq!(set.cells(), [own], "{}", s.file);
            assert_eq!(CELLS[n], (s.width, s.height), "{}", s.file);
            let face = SetFace::new(Arc::clone(set), own.height).unwrap();
            let mut missing = Vec::new();
            for &(a, b) in &ranges {
                for cp in a..=b {
                    let c = char::from_u32(cp).unwrap();
                    match source.glyphs.get(&cp) {
                        Some(bits) => {
                            assert!(face.has_glyph(c), "{} lacks U+{cp:04X}", s.file);
                            let g = face.draw(&[c], Default::default()).unwrap();
                            let rows = usize::from(s.width.div_ceil(8));
                            for y in 0..u32::from(s.height) {
                                for x in 0..u32::from(s.width) {
                                    let byte = bits[y as usize * rows + x as usize / 8];
                                    let on = byte & (0x80 >> (x % 8)) != 0;
                                    assert_eq!(
                                        g.pixel(x, y).is_some_and(|p| p[0] != 0),
                                        on,
                                        "{} U+{cp:04X}",
                                        s.file
                                    );
                                }
                            }
                        }
                        None => missing.push(cp),
                    }
                }
            }
            let expected: &[u32] = if n == 0 { &[] } else { &lacking };
            assert_eq!(missing, expected, "{} lacks", s.file);
            let listed = |cp: &u32| super::super::own_list::listed(&ranges, *cp);
            for cp in source.glyphs.keys().filter(|cp| !listed(cp)) {
                let c = char::from_u32(*cp).unwrap();
                assert!(!face.has_glyph(c), "{} holds U+{cp:04X}", s.file);
            }
            // the cut the build packs keeps the listed characters alone
            let kept: Vec<u32> = cut::cut(&source, &ranges).glyphs.into_keys().collect();
            let held: Vec<u32> = source.glyphs.keys().copied().filter(listed).collect();
            assert_eq!(kept, held, "{} cut", s.file);
        }
    }

    /// Each strike draws the letter F with the rows written out here, read
    /// by eye from its source file, so a reader that turned or shifted
    /// every glyph would fail this test even though the strike would then
    /// still match what the same reader makes of the source. F tells
    /// left from right and top from bottom.
    #[test]
    fn each_strike_draws_f_as_its_source_does() {
        let unscii_8x8 = [
            ".######.", ".##.....", ".##.....", ".#####..", ".##.....", ".##.....", ".##.....",
            "........",
        ];
        let terminus_8x16 = [
            "........", "........", ".######.", ".#......", ".#......", ".#......", ".####...",
            ".#......", ".#......", ".#......", ".#......", ".#......", "........", "........",
            "........", "........",
        ];
        let blank = "................";
        let bar = "..############..";
        let arm = "..#########.....";
        let stem = "..##............";
        let mut terminus_16x32 = vec![blank; 6];
        terminus_16x32.extend([bar, bar]);
        terminus_16x32.extend([stem; 7]);
        terminus_16x32.extend([arm, arm]);
        terminus_16x32.extend([stem; 9]);
        terminus_16x32.extend([blank; 6]);
        let expected: [&[&str]; 3] = [&unscii_8x8, &terminus_8x16, &terminus_16x32];
        for (n, rows) in expected.into_iter().enumerate() {
            let s = &STRIKES[n];
            let face = SetFace::new(Arc::clone(strike(n).unwrap()), s.height.into()).unwrap();
            let g = face.draw(&['F'], Default::default()).unwrap();
            let drawn: Vec<String> = (0..u32::from(s.height))
                .map(|y| {
                    (0..u32::from(s.width))
                        .map(|x| match g.pixel(x, y).is_some_and(|p| p[0] != 0) {
                            true => '#',
                            false => '.',
                        })
                        .collect()
                })
                .collect();
            assert_eq!(drawn, rows, "{}", s.file);
        }
    }

    /// Each strike records the SHA-256 of the source file it was cut
    /// from, and that digest is the one `data/README.md` states. A source
    /// file replaced or edited, for example regenerated from another
    /// Terminus version, changes the digest and fails this test. The 8×8
    /// strike records a second source, vtium's own glyphs, after
    /// Unscii-8, with its license.
    #[test]
    fn each_strike_is_cut_from_its_pinned_source() {
        let pinned: [&[&str]; 3] = [
            &[
                "03094f7fbab7085cf6a6b624cee61e47e71ce5d0c2f308c2f4436afdc17f776c",
                OWN_8X8_SHA256,
            ],
            &["5197662b22bf9f3e68d4af9f969a7fefa3edae40dd82ae969a147381130fb4ae"],
            &["5ad01972d58adfee75077e2c65ba5947e260043031664cb8ad8f98b5473b23a4"],
        ];
        for (n, sha) in pinned.into_iter().enumerate() {
            let set = strike(n).unwrap();
            let s = &STRIKES[n];
            let file = s.file;
            let recorded: Vec<&str> = set.meta_values("source-sha256").collect();
            assert_eq!(recorded, sha, "{file}");
            let (mut sources, mut licenses) = (vec![s.source], vec![s.license]);
            if s.own.is_some() {
                sources.push(cut::OWN_SOURCE);
                licenses.push(cut::OWN_LICENSE);
            }
            let recorded: Vec<&str> = set.meta_values("source").collect();
            assert_eq!(recorded, sources, "{file}");
            let recorded: Vec<&str> = set.meta_values("license").collect();
            assert_eq!(recorded, licenses, "{file}");
        }
        let licenses: Vec<&str> = strike(0).unwrap().meta_values("license").collect();
        assert_eq!(licenses, ["public domain", "MIT"]);
    }

    /// The SHA-256 of `data/vtium-8x8.hex`, the four glyphs the maintainer
    /// looked at. A glyph changed by hand changes the digest and fails
    /// [`each_strike_is_cut_from_its_pinned_source`].
    const OWN_8X8_SHA256: &str = "5003faa757c1029473af10d1e2a9900469d90839fa030422a5fc7e4330d42347";

    /// vtium's own four 8×8 glyphs draw with the rows written out here, so
    /// a glyph edited in the file, or read turned or shifted, fails. They
    /// are the characters of code page 437 that Unscii-8 lacks.
    ///
    /// References:
    /// - ADR-1204 D1: vtium draws these four glyphs itself, under MIT.
    #[test]
    fn the_8x8_strike_draws_vtiums_own_four_glyphs() {
        let own: [(char, [&str; 8]); 4] = [
            (
                '\u{2219}',
                [
                    "........", "........", "........", "...##...", "...##...", "........",
                    "........", "........",
                ],
            ),
            (
                '\u{2302}',
                [
                    "........", "...##...", "..####..", ".##..##.", ".##..##.", ".##..##.",
                    ".######.", "........",
                ],
            ),
            (
                '\u{2310}',
                [
                    "........", ".######.", ".##.....", ".##.....", "........", "........",
                    "........", "........",
                ],
            ),
            (
                '\u{263c}',
                [
                    "...##...", ".#.##.#.", "..####..", "###..###", "###..###", "..####..",
                    ".#.##.#.", "...##...",
                ],
            ),
        ];
        let face = SetFace::new(Arc::clone(strike(0).unwrap()), 8).unwrap();
        for (c, rows) in own {
            assert!(face.has_glyph(c), "U+{:04X}", u32::from(c));
            let g = face.draw(&[c], Default::default()).unwrap();
            let drawn: Vec<String> = (0..8)
                .map(|y| {
                    (0..8)
                        .map(|x| match g.pixel(x, y).is_some_and(|p| p[0] != 0) {
                            true => '#',
                            false => '.',
                        })
                        .collect()
                })
                .collect();
            assert_eq!(drawn, rows, "U+{:04X}", u32::from(c));
        }
        // the 8×16 and 16×32 strikes draw them from Terminus
        for n in [1, 2] {
            let s = &STRIKES[n];
            let face = SetFace::new(Arc::clone(strike(n).unwrap()), s.height.into()).unwrap();
            assert!(CP437_REST.chars().all(|c| face.has_glyph(c)), "{}", s.file);
        }
    }

    /// Each strike's provenance names the font as a set name spells
    /// "vtium built-in", never Terminus, and its source.
    #[test]
    fn each_strike_is_named_vtium_built_in() {
        for (n, s) in STRIKES.iter().enumerate() {
            let set = strike(n).unwrap();
            assert_eq!(set.meta_values("name").next(), Some(SET_NAME), "{}", s.file);
            assert_eq!(
                set.meta_values("source").next(),
                Some(s.source),
                "{}",
                s.file
            );
        }
    }

    /// A cell under 16 pixels draws the 8×8 strike, one from 16 to 31 the
    /// 8×16 and one from 32 the 16×32, at the largest whole multiple that
    /// fits; a strike much wider than the cell gives way to a smaller one.
    #[test]
    fn the_cells_height_chooses_the_strike() {
        assert_eq!(choose(cell(8, 8)), (0, 1));
        assert_eq!(choose(cell(6, 9)), (0, 1));
        assert_eq!(choose(cell(8, 15)), (0, 1));
        assert_eq!(choose(cell(8, 16)), (1, 1));
        assert_eq!(choose(cell(12, 24)), (1, 1));
        assert_eq!(choose(cell(15, 31)), (1, 1));
        assert_eq!(choose(cell(16, 32)), (2, 1));
        assert_eq!(choose(cell(24, 48)), (2, 1));
        assert_eq!(choose(cell(32, 64)), (2, 2));
        assert_eq!(choose(cell(48, 100)), (2, 3));
        // 16 columns in a cell 12 wide would squeeze: the 8×16 draws
        assert_eq!(choose(cell(12, 32)), (1, 1));
        assert_eq!(choose(cell(0, 0)), (0, 1));
        let f = face(cell(32, 64)).unwrap();
        assert_eq!(f.cell(), cell(32, 64));
        assert_eq!(face(cell(12, 24)).unwrap().cell(), cell(8, 16));
        // no face past the bound on a cell's side
        let max = crate::CELL_SIDE_MAX;
        assert!(face(cell(max / 2, max)).is_some());
        assert!(face(cell(max, max + 32)).is_none());
        assert!(face(cell(u32::MAX, u32::MAX)).is_none());
    }

    /// Through a [`crate::Font`], a character outside the list draws as
    /// the hollow box, as wide as its cells, at every strike and multiple,
    /// whether the font draws it at the cell's size or stores it small; a
    /// question mark, which the font holds, never stands in for it. U+25A1
    /// itself draws as the same box.
    #[test]
    fn a_character_outside_the_list_draws_as_a_hollow_box() {
        use crate::face::{Font, Style, Width};
        for at in [cell(8, 8), cell(8, 16), cell(16, 32), cell(32, 64)] {
            let face = face(at).unwrap();
            let own = face.cell();
            let font = Font::new(face);
            for (c, width) in [('中', Width::Wide), ('\u{378}', Width::Narrow)] {
                let want = hollow_box(own, width).unwrap();
                let drawn = font.drawn(&[c], width, Style::default()).unwrap();
                assert!(drawn.missing, "{c:?} at {at:?}");
                assert_eq!(drawn.glyph, want, "{c:?} at {at:?}");
                let small = font.glyph_unscaled(&[c], width, Style::default()).unwrap();
                assert_eq!((small.glyph, small.scale), (want, 1), "{c:?} at {at:?}");
            }
            let boxed = font.drawn(&[REPLACEMENT], Width::Narrow, Style::default());
            assert_eq!(
                boxed.unwrap().glyph,
                hollow_box(own, Width::Narrow).unwrap()
            );
            let question = font.drawn(&['?'], Width::Narrow, Style::default()).unwrap();
            assert!(!question.missing);
            assert_ne!(question.glyph, hollow_box(own, Width::Narrow).unwrap());
        }
    }
}
