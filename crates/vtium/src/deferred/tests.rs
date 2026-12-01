use std::sync::Arc;

use vtium_font::set::{PixelFormat, Set, SetBuilder, SetFace, StrikeBuilder};
use vtium_font::spacing::{Band, SpacedCell};
use vtium_font::{
    Cell, Decorations, Doubled, Face, Format, Glyph, Origin, Script, Style, Variant, Width,
};

use crate::font::DisplayFace;

use super::face::presents_as_text;
use super::layers::overstrike;
use super::store::{InkBytes, ink_bytes};
use super::unicode::{decompose, precomposed};
use super::*;
use vtium_font::{Font, Unifont};

/// [`CELL`] with no line spacing.
const AT: SpacedCell = SpacedCell::plain(CELL);

// ADR-1302 D13: a frit that gives a character's set no fit= leaves the
// character to its default fit, and the font helper and the console
// both place a glyph of that character in a taller row. The two must
// give every character the same default, or a glyph moves when the
// helper's version of it arrives: they once read two different tables
// of combining marks, and disagreed on 707 characters
// ADR-1302 D13: a built-in glyph in a cell made taller by line spacing
// takes the fit= of the frit's set that holds its character. Box
// drawing fills the whole cell by default, so its lines join from row
// to row; under fit=natural it keeps the text band's rows, with the
// added rows blank
#[test]
fn a_built_in_glyph_takes_the_frits_fit_for_its_set() {
    let band = Band { above: 3, below: 2 };
    let face = |fits: &str| {
        DeferredFace::spaced(
            Box::new(Unifont::new(16)),
            CELL,
            band,
            16,
            Shared::default(),
        )
        .with_fits(Arc::new(FritFits::of(fits)))
    };
    let inked = |face: DeferredFace, c: char| -> Vec<u32> {
        let glyph = Font::new(face)
            .glyph(&[c], Width::Narrow, Style::default())
            .unwrap();
        assert_eq!(glyph.height(), 21, "{c}");
        (0..glyph.height())
            .filter(|&y| (0..glyph.width()).any(|x| glyph.pixel(x, y).unwrap()[0] != 0))
            .collect()
    };
    let none = || face("source=font:Main\n");
    let natural =
        || face("source=font:Main\nsource=font:Lines\ncover=U+2500-U+257F\nfit=natural\n");
    // the vertical line, a sprite, runs the whole cell by default, and
    // the text band's 16 rows under fit=natural
    assert_eq!(inked(none(), '\u{2502}'), (0..21).collect::<Vec<_>>());
    assert_eq!(inked(natural(), '\u{2502}'), (3..19).collect::<Vec<_>>());
    // the full block, which no cover= line of the frit names, keeps its
    // default and fills the cell
    assert_eq!(inked(natural(), '\u{2588}'), (0..21).collect::<Vec<_>>());
}

#[test]
fn the_helper_and_the_console_give_every_character_the_same_default_fit() {
    let console = FritFits::default();
    let mut differ = Vec::new();
    for c in 0..=0x10_ffff_u32 {
        let ours = console.fit(c, Style::default());
        let helpers = vtium_font_helper::serve::default_fit(c);
        if ours != helpers {
            differ.push(format!(
                "U+{c:04X}: the console {ours:?}, the helper {helpers:?}"
            ));
        }
    }
    assert!(
        differ.is_empty(),
        "{} differ: {:?}",
        differ.len(),
        &differ[..differ.len().min(8)]
    );
}

const CELL: Cell = Cell {
    width: 8,
    height: 16,
};

// ADR-1302 D14 step 2: the console's rule for a character that
// presents as text, one cell wide, gives the helper's answer,
// Emoji_Presentation No and not wide, for every character that takes
// a cell
#[test]
fn presents_as_text_agrees_with_the_helper() {
    let mut checked = 0u32;
    for c in (0..=0x10_ffff).filter_map(char::from_u32) {
        if vtium_term::cluster_width(&[c]) == 0 {
            continue;
        }
        let key = [u32::from(c)];
        let helper = !vtium_font_helper::shaping::emoji_by_default(key[0])
            && !vtium_font_helper::shaping::wide(&key);
        assert_eq!(presents_as_text(c), helper, "U+{:04X}", key[0]);
        checked += 1;
    }
    assert!(checked > 1_000_000, "{checked} characters checked");
    // the heart presents as text, the grinning face as emoji
    assert!(presents_as_text('\u{2764}'));
    assert!(!presents_as_text('\u{1f600}'));
    assert!(vtium_font_helper::shaping::emoji_by_default(0x1f600));
}

/// A set at `cell` whose every glyph in `chars` is solid.
pub(crate) fn solid(cell: Cell, chars: &[char]) -> Arc<Set> {
    let mut s = StrikeBuilder::new(PixelFormat::R8, cell, Style::default());
    let g = s.glyph(
        Width::Narrow,
        vec![255; (cell.width * cell.height) as usize],
    );
    for &c in chars {
        s.map(c, g);
    }
    Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap())
}

// ADR-1302 D13: the store holds glyphs by the cell and the rows line
// spacing adds to it, so a set generated for one band never draws for
// the same cell size at another
#[test]
fn a_set_held_at_one_band_does_not_draw_at_another() {
    let spaced = SpacedCell {
        cell: CELL,
        band: Band { above: 2, below: 2 },
    };
    let mut g = Generated::default();
    let set = solid(CELL, &['A']);
    let fresh = g
        .fresh((spaced, Variant::default()), set, &[(0x41, 1)], 1)
        .unwrap();
    assert!(g.add(fresh).is_some());
    assert!(g.held(spaced, Variant::default(), &['A']));
    assert!(!g.held(AT, Variant::default(), &['A']));
    assert!(g.draw(AT, &['A'], Variant::default()).is_none());
    assert!(g.holds(spaced) && !g.holds(AT));
    g.retain(&[AT]);
    assert!(!g.holds(spaced), "the band no display draws at leaves");
}

/// Adds `set` at `cell` to `store` as the helper does: what it adds.
fn add(
    store: &mut Generated,
    cell: Cell,
    set: Arc<Set>,
    runs: Vec<(u32, u32)>,
    bytes: u64,
) -> Option<SetFace> {
    let fresh = store.fresh(
        (SpacedCell::plain(cell), Variant::default()),
        set,
        &runs,
        bytes,
    )?;
    store.add(fresh)
}

/// The screen showing `chars`, no cluster.
fn shown(chars: &[char]) -> Shown {
    Shown {
        cluster_width: Default::default(),
        doubled: None,
        variant: Variant::default(),
        chars: chars.to_vec(),
        clusters: Vec::new(),
    }
}

/// What glyphs at the normal size at `at` in `variant` are held by.
fn normal(at: impl Into<SpacedCell>, variant: Variant) -> Held {
    Held {
        at: at.into(),
        variant,
        doubled: None,
    }
}

/// Each of `chars` as a text of its own.
fn texts(chars: &[char]) -> Vec<Text> {
    chars.iter().map(|&c| vec![c]).collect()
}

fn face(generated: &Shared) -> DeferredFace {
    DeferredFace::new(Box::new(Unifont::new(16)), CELL, 16, Arc::clone(generated))
}

fn covered(g: &Glyph) -> usize {
    (0..g.height())
        .flat_map(|y| (0..g.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| g.pixel(x, y).unwrap()[0] > 0)
        .count()
}

/// The superscript and subscript variants of the regular style.
const SUPER: Variant = Variant {
    style: Style {
        bold: false,
        italic: false,
    },
    script: Script::Super,
};
const SUB: Variant = Variant {
    script: Script::Sub,
    ..SUPER
};

/// A set at `cell` of one strike of `variant`'s style and script,
/// whose every glyph in `chars` is `value` throughout.
fn filled(cell: Cell, variant: Variant, value: u8, chars: &[char]) -> Arc<Set> {
    let mut s = StrikeBuilder::new(PixelFormat::R8, cell, variant.style).script(variant.script);
    let g = s.glyph(
        Width::Narrow,
        vec![value; (cell.width * cell.height) as usize],
    );
    for &c in chars {
        s.map(c, g);
    }
    Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap())
}

// ADR-1202 D11, ADR-1200 D7 and D22 step 4: while the helper's
// superscript glyph is on its way, the cell draws the built-in font's
// superscript glyph, the placeholder every glyph on its way has, and
// not the frit's normal glyph made small, though the store holds it;
// the helper's glyph replaces the placeholder when it arrives, in its
// own script alone, and leaves the normal glyph as it was
// covers: sgr.script
#[test]
fn a_script_cell_draws_the_built_in_script_glyph_until_its_own_arrives() {
    let generated: Shared = Arc::default();
    let normal = filled(CELL, Variant::default(), 255, &['A']);
    let fresh = lock(&generated)
        .fresh((AT, Variant::default()), normal, &[(0x41, 1)], 1)
        .unwrap();
    assert!(lock(&generated).add(fresh).is_some());
    let font = Font::new(face(&generated));
    let unifont = Font::new(Unifont::new(16));
    let draw = |f: &Font<DeferredFace>, v| f.drawn_variant(&['A'], Width::Narrow, v).unwrap().glyph;
    let placeholder = unifont
        .drawn_variant(&['A'], Width::Narrow, SUPER)
        .unwrap()
        .glyph;
    assert_eq!(draw(&font, SUPER), placeholder, "the built-in font's");
    let frit_small = draw(&font, Variant::default())
        .scripted(Script::Super, &Origin::default(), Band::NONE)
        .unwrap();
    assert_ne!(
        draw(&font, SUPER),
        frit_small,
        "not the frit's normal glyph made small"
    );
    // the helper's superscript glyph arrives
    let sup = filled(CELL, SUPER, 77, &['A']);
    let fresh = lock(&generated)
        .fresh((AT, SUPER), sup, &[(0x41, 1)], 1)
        .unwrap();
    assert!(lock(&generated).add(fresh).is_some());
    assert!(
        draw(&font, SUPER).pixels().iter().all(|&p| p == 77),
        "the helper's"
    );
    assert!(
        draw(&font, Variant::default())
            .pixels()
            .iter()
            .all(|&p| p == 255)
    );
    let sub = unifont
        .drawn_variant(&['A'], Width::Narrow, SUB)
        .unwrap()
        .glyph;
    assert_eq!(draw(&font, SUB), sub, "the subscript still on its way");
}

/// A set at `cell` of one 1-bit strike of `variant`'s style and script
/// mapping each of `glyphs`' characters to a glyph of rows `rows`, as a
/// bitmap frit's helper answers.
fn bitmap_rows(cell: Cell, variant: Variant, glyphs: &[(char, (u32, u32))]) -> Arc<Set> {
    let mut s = StrikeBuilder::new(PixelFormat::Bits, cell, variant.style).script(variant.script);
    for &(c, (top, bottom)) in glyphs {
        let rows: Vec<u8> = (0..cell.height)
            .map(|y| {
                if (top..bottom).contains(&y) {
                    0b0011_1100
                } else {
                    0
                }
            })
            .collect();
        let g = s.glyph(Width::Narrow, rows);
        s.map(c, g);
    }
    Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap())
}

/// The rows of `g` with ink.
fn inked_rows(g: &Glyph) -> Vec<u32> {
    (0..g.height())
        .filter(|&y| (0..g.width()).any(|x| g.pixel(x, y).unwrap()[0] > 0))
        .collect()
}

// ADR-1202 D11, D15 and ADR-1200 D22: a superscript cluster that the
// store holds no glyph for whole, e and its combining acute, runs the
// lookup chain within its script. A bitmap frit's helper answers no
// cluster, so the cell draws the frit's superscript e with the frit's
// superscript acute laid over it; once the frit's superscript é
// arrives, its NFC form draws. The built-in font draws neither, since
// the frit has both characters
// covers: sgr.script
#[test]
fn a_superscript_cluster_draws_from_the_frits_superscript_parts() {
    let generated: Shared = Arc::default();
    let font = Font::new(face(&generated));
    let cluster = ['e', '\u{301}'];
    let unifont = Font::new(Unifont::new(16))
        .drawn_variant(&cluster, Width::Narrow, SUPER)
        .unwrap()
        .glyph;
    // the frit's superscript e on rows 6 to 9, its acute on rows 0 to 1
    let parts = bitmap_rows(CELL, SUPER, &[('e', (6, 10)), ('\u{301}', (0, 2))]);
    let fresh = lock(&generated)
        .fresh((AT, SUPER), parts, &[(0x65, 1), (0x301, 1)], 1)
        .unwrap();
    assert!(lock(&generated).add(fresh).is_some());
    let drawn = font
        .drawn_variant(&cluster, Width::Narrow, SUPER)
        .unwrap()
        .glyph;
    assert_eq!(
        inked_rows(&drawn),
        [0, 1, 6, 7, 8, 9],
        "the frit's e and acute"
    );
    assert_ne!(drawn, unifont, "not the built-in font's");
    // the frit's superscript é arrives, on rows 3 to 4
    let nfc = bitmap_rows(CELL, SUPER, &[('\u{e9}', (3, 5))]);
    let fresh = lock(&generated)
        .fresh((AT, SUPER), nfc, &[(0xe9, 1)], 1)
        .unwrap();
    assert!(lock(&generated).add(fresh).is_some());
    let drawn = font
        .drawn_variant(&cluster, Width::Narrow, SUPER)
        .unwrap()
        .glyph;
    assert_eq!(inked_rows(&drawn), [3, 4], "the frit's é");
}

// ADR-1202 D11, ADR-1200 D19: compaction writes a superscript set
// again as superscript strikes, so the glyph it keeps still draws in
// superscript and never for a normal cell
#[test]
fn compaction_keeps_a_glyphs_script() {
    let mut g = Generated::default();
    let set = filled(CELL, SUPER, 77, &['A', 'C']);
    // counted larger than the set written again holds, so dropping one
    // glyph frees enough
    let fresh = g
        .fresh((AT, SUPER), set, &[(0x41, 1), (0x43, 1)], 1 << 20)
        .unwrap();
    assert!(g.add(fresh).is_some());
    g.touch(
        AT,
        &Shown {
            cluster_width: Default::default(),
            doubled: None,
            variant: SUPER,
            chars: vec!['A'],
            clusters: Vec::new(),
        },
    );
    // C was shown least recently, so it leaves and A's set is written
    // again without it
    assert_eq!(g.make_room(1), vec![(normal(AT, SUPER), texts(&['C']))]);
    assert!(g.held(AT, SUPER, &['A']) && !g.held(AT, SUPER, &['C']));
    let a = g.draw(AT, &['A'], SUPER).unwrap();
    assert!(a.pixels().iter().all(|&p| p == 77));
    assert!(g.draw(AT, &['A'], Variant::default()).is_none());
}

// ADR-1202 D11: the store keys a glyph by its script, so a superscript
// set's glyph is held and drawn only in that script
#[test]
fn the_store_keys_a_glyph_by_its_script() {
    let mut g = Generated::default();
    let fresh = g
        .fresh(
            (AT, SUPER),
            filled(CELL, SUPER, 77, &['A']),
            &[(0x41, 1)],
            1,
        )
        .unwrap();
    assert!(g.add(fresh).is_some());
    assert!(g.held(AT, SUPER, &['A']));
    assert!(!g.held(AT, Variant::default(), &['A']));
    assert!(!g.held(AT, SUB, &['A']));
    assert!(g.draw(AT, &['A'], Variant::default()).is_none());
    assert!(
        g.draw(AT, &['A'], SUPER)
            .is_some_and(|a| a.pixels()[0] == 77)
    );
    // what the screen shows in superscript is the most recently shown,
    // so compaction drops the normal B and keeps the superscript A
    let fresh = g
        .fresh(
            (AT, Variant::default()),
            solid(CELL, &['B']),
            &[(0x42, 1)],
            1,
        )
        .unwrap();
    assert!(g.add(fresh).is_some());
    g.touch(
        AT,
        &Shown {
            cluster_width: Default::default(),
            doubled: None,
            variant: SUPER,
            chars: vec!['A'],
            clusters: Vec::new(),
        },
    );
    assert_eq!(
        g.make_room(1),
        vec![(normal(AT, Variant::default()), texts(&['B']))]
    );
    assert!(
        g.draw(AT, &['A'], SUPER)
            .is_some_and(|a| a.pixels()[0] == 77)
    );
}

// ADR-1401 D5, D7: the console draws a notice and the focus mark from
// the built-in fonts in the head's cell, whatever the helper sent. The
// store holds solid glyphs for `f`, `p`, `s` and the filled circle, as
// a frit's glyphs for characters the terminal shows; the overlay over
// that face draws the same pixels as over a face whose store is empty,
// and the glyphs the store holds never reach it.
#[test]
fn a_notice_and_the_mark_draw_from_the_built_in_fonts_alone() {
    use crate::head::view::{Overlay, OverlayColors};
    use vtium_render::{Canvas, Config as RenderConfig, Mark, Orientation, Renderer};
    let chars = ['f', 'p', 's', '\u{25cf}'];
    let generated = Shared::default();
    let runs = chars.iter().map(|&c| (u32::from(c), 1)).collect();
    assert!(add(&mut lock(&generated), CELL, solid(CELL, &chars), runs, 1).is_some());
    let held = face(&generated);
    assert!(
        all(&held.draw(&['s'], Style::default()).unwrap(), 255),
        "s is held"
    );
    let overlay = Overlay::new(
        Some("59.9 fps 12.345 ms"),
        &[],
        Some(Mark::Focus),
        OverlayColors::default(),
    );
    let drawn = |face: DeferredFace| {
        let face: DisplayFace = Box::new(face);
        let renderer = Renderer::new(Font::new(face), 320, 96, RenderConfig::default());
        let mut canvas = Canvas::new(320, 96, 0);
        let areas = overlay.draw(&renderer, (40, 6), Orientation::Normal, &mut canvas);
        assert_eq!(areas.len(), 2, "the box and the mark");
        canvas
    };
    let built_in = drawn(face(&Shared::default()));
    let over_held = drawn(held);
    assert!(
        built_in.pixels() == over_held.pixels(),
        "the notice and the mark draw from the built-in fonts alone"
    );
}

// ADR-1200 D20, D21: the store keys a glyph by its style as well as
// its text. An italic glyph the helper sent draws for italic alone;
// regular draws the built-in font's until a regular one comes, and an
// italic glyph not yet held draws in the built-in font's own synthetic
// italic, sheared about its baseline (ADR-1302 D4)
// covers: sgr.italic
#[test]
fn a_style_draws_its_own_glyph_else_the_built_in_fonts_in_that_style() {
    let italic = Style {
        bold: false,
        italic: true,
    };
    let mut s = StrikeBuilder::new(PixelFormat::R8, CELL, italic);
    let g = s.glyph(Width::Narrow, vec![99; (CELL.width * CELL.height) as usize]);
    s.map('A', g);
    let set = Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap());
    let generated = Shared::default();
    {
        let mut store = lock(&generated);
        let fresh = store
            .fresh((AT, italic.into()), set, &[(0x41, 1)], 1)
            .unwrap();
        assert!(store.add(fresh).is_some());
        assert!(store.held(AT, italic.into(), &['A']));
        assert!(!store.held(AT, Variant::default(), &['A']));
    }
    let f = face(&generated);
    let unifont = Unifont::new(16);
    let a = f.draw(&['A'], italic).unwrap();
    assert!(all(&a, 99), "the helper's italic A");
    assert_eq!(
        f.draw(&['A'], Style::default()),
        unifont.draw(&['A'], Style::default()),
        "regular A is not held"
    );
    let b = f.draw(&['B'], italic).unwrap();
    assert_eq!(Some(b.clone()), unifont.draw(&['B'], italic));
    assert_ne!(
        b.pixels(),
        unifont.draw(&['B'], Style::default()).unwrap().pixels(),
        "the built-in font's B leans"
    );
}

#[test]
fn the_built_in_font_draws_until_the_glyphs_come() {
    let generated = Shared::default();
    let f = face(&generated);
    let unifont = Unifont::new(16);
    let a = f.draw(&['A'], Style::default()).unwrap();
    assert_eq!(a, unifont.draw(&['A'], Style::default()).unwrap());
    add(
        &mut lock(&generated),
        CELL,
        solid(CELL, &['A']),
        vec![(0x41, 1)],
        1,
    );
    let a = f.draw(&['A'], Style::default()).unwrap();
    assert_eq!(covered(&a), 8 * 16);
}

// #141: a codepoint the frit lacks draws in the built-in font, one the
// built-in lacks too in the replacement glyph
#[test]
fn a_character_the_frit_lacks_draws_in_the_built_in_font() {
    let generated = Shared::default();
    add(
        &mut lock(&generated),
        CELL,
        solid(CELL, &['A']),
        vec![(0x41, 1)],
        1,
    );
    let f = face(&generated);
    let unifont = Unifont::new(16);
    assert_eq!(
        f.draw(&['B'], Style::default()),
        unifont.draw(&['B'], Style::default())
    );
    assert!(f.has_glyph('A') && f.has_glyph('B'));
    // U+10FFFD is in neither: the font's replacement chain draws its
    // U+25A1, from the frit once the frit has one
    let font = Font::new(face(&generated));
    let lacking = font.glyph(&['\u{10fffd}'], Width::Narrow, Style::default());
    let unifont_font = Font::new(Unifont::new(16));
    assert_eq!(
        lacking,
        unifont_font.glyph(&['\u{10fffd}'], Width::Narrow, Style::default())
    );
    add(
        &mut lock(&generated),
        CELL,
        solid(CELL, &['\u{25a1}']),
        vec![(0x25a1, 1)],
        1,
    );
    let lacking = font
        .glyph(&['\u{10fffd}'], Width::Narrow, Style::default())
        .unwrap();
    assert_eq!(covered(&lacking), 8 * 16);
}

/// The face drawing unifont at 16 in `cell`.
fn face_in(generated: &Shared, cell: Cell) -> DeferredFace {
    DeferredFace::new(Box::new(Unifont::new(16)), cell, 16, Arc::clone(generated))
}

/// Whether `g` is `of` moved right by `dx` and down by `dy`, nothing
/// set outside it.
fn moved(g: &Glyph, of: &Glyph, dx: i64, dy: i64) -> bool {
    (0..g.height()).all(|y| {
        (0..g.width()).all(|x| {
            let from = u32::try_from(i64::from(x) - dx)
                .ok()
                .zip(u32::try_from(i64::from(y) - dy).ok())
                .and_then(|(x, y)| of.pixel(x, y));
            g.pixel(x, y).unwrap()[0] == from.map_or(0, |p| p[0])
        })
    })
}

// #145: the built-in draws in the frit's cell until the glyphs land,
// centred in a larger one
#[test]
fn the_built_in_font_is_centred_in_a_larger_cell() {
    let generated = Shared::default();
    let cell = Cell {
        width: 10,
        height: 20,
    };
    let f = face_in(&generated, cell);
    let unifont = Unifont::new(16);
    let a = f.draw(&['A'], Style::default()).unwrap();
    assert_eq!((a.width(), a.height()), (10, 20));
    assert!(moved(
        &a,
        &unifont.draw(&['A'], Style::default()).unwrap(),
        1,
        2
    ));
    let wide = f.draw(&['\u{4e2d}'], Style::default()).unwrap();
    assert_eq!(
        (wide.width(), wide.height(), wide.cells()),
        (20, 20, Width::Wide)
    );
    assert_eq!(f.decorations(), vtium_font::Decorations::for_height(20));
}

#[test]
fn the_built_in_font_is_cropped_to_a_smaller_cell() {
    let generated = Shared::default();
    let cell = Cell {
        width: 8,
        height: 12,
    };
    let a = face_in(&generated, cell)
        .draw(&['A'], Style::default())
        .unwrap();
    assert_eq!((a.width(), a.height()), (8, 12));
    let unifont = Unifont::new(16).draw(&['A'], Style::default()).unwrap();
    assert!(moved(&a, &unifont, 0, -2));
}

/// A set at `cell` mapping `chars` to one solid glyph, whose strike
/// reports `lines`, as the helper writes the font's own lines in a
/// strike's header.
fn with_lines(cell: Cell, chars: &[char], lines: Decorations) -> Arc<Set> {
    let mut s = StrikeBuilder::new(PixelFormat::R8, cell, Style::default()).decorations(lines);
    let g = s.glyph(
        Width::Narrow,
        vec![255; (cell.width * cell.height) as usize],
    );
    for &c in chars {
        s.map(c, g);
    }
    Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap())
}

// #241: the lines of a frit the helper generates from an outline font
// come from the strike's header, which carries the font's own: in
// tier 3's 10x19 cell, DejaVu Sans Mono at 16 points puts its
// underline on row 15 and its strike-through on row 11, where the
// cell's height alone gives rows 18 and 9
#[test]
fn a_generated_frits_lines_come_from_the_strike_header() {
    let generated = Shared::default();
    let cell = Cell {
        width: 10,
        height: 19,
    };
    let f = face_in(&generated, cell);
    assert_eq!(f.decorations(), Decorations::for_height(19));
    let font = Decorations {
        underline: 15,
        underline_thickness: 1,
        strike: 11,
        strike_thickness: 1,
        overline: 0,
    };
    add(
        &mut lock(&generated),
        cell,
        with_lines(cell, &['A'], font),
        vec![(0x41, 1)],
        1,
    );
    assert_eq!(f.decorations(), font);
    // a set at another cell says nothing about this one
    let other = face_in(&generated, CELL);
    assert_eq!(other.decorations(), Unifont::new(16).decorations());
}

// #241: a bitmap frit's strikes report the lines of a face with no
// metrics of its own, as the helper writes them for a bitmap first
// source, so its lines stay what they were before its glyphs came,
// in the built-in font's own cell and in any other
#[test]
fn a_bitmap_frits_lines_are_unchanged() {
    for cell in [
        CELL,
        Cell {
            width: 10,
            height: 19,
        },
        Cell {
            width: 16,
            height: 32,
        },
    ] {
        let generated = Shared::default();
        let f = face_in(&generated, cell);
        let before = f.decorations();
        add(
            &mut lock(&generated),
            cell,
            with_lines(cell, &['A'], Decorations::for_height(cell.height)),
            vec![(0x41, 1)],
            1,
        );
        assert_eq!(f.decorations(), before, "{cell:?}");
    }
}

// ADR-1202 D8: a superscript cell's lines are the D4 map of the
// cell's normal lines while the frit's superscript strike is on its
// way, the strike's own lines once it is held, and a superscript set
// never gives the normal cell its lines
// covers: sgr.script
#[test]
fn a_script_cells_lines_come_from_its_scripts_strike() {
    let generated = Shared::default();
    let cell = Cell {
        width: 10,
        height: 19,
    };
    let f = face_in(&generated, cell);
    let normal = Decorations {
        underline: 15,
        underline_thickness: 1,
        strike: 11,
        strike_thickness: 1,
        overline: 0,
    };
    add(
        &mut lock(&generated),
        cell,
        with_lines(cell, &['A'], normal),
        vec![(0x41, 1)],
        1,
    );
    let mapped = vtium_font::script::lines::mapped(normal, Script::Super, (0, 19), 19, Band::NONE);
    assert_eq!(f.script_decorations(Script::Super), mapped);
    assert_ne!(mapped, normal);
    let sup = Decorations {
        underline: 10,
        underline_thickness: 1,
        strike: 6,
        strike_thickness: 1,
        overline: 0,
    };
    let mut s = StrikeBuilder::new(PixelFormat::R8, cell, Style::default())
        .script(Script::Super)
        .decorations(sup);
    let g = s.glyph(Width::Narrow, vec![255; 190]);
    s.map('A', g);
    let set = Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap());
    let variant = Variant {
        style: Style::default(),
        script: Script::Super,
    };
    let mut store = lock(&generated);
    let fresh = store
        .fresh((SpacedCell::plain(cell), variant), set, &[(0x41, 1)], 1)
        .unwrap();
    store.add(fresh);
    drop(store);
    assert_eq!(f.script_decorations(Script::Super), sup);
    assert_eq!(f.decorations(), normal, "the normal cell's lines stay");
    // a store holding only the superscript set gives the normal cell
    // the lines it had before any set came
    let alone = Shared::default();
    let g = face_in(&alone, cell);
    let before = g.decorations();
    let set = lock(&generated)
        .entries
        .iter()
        .find(|e| e.variant.script == Script::Super)
        .map(|e| Arc::clone(e.face.set()))
        .unwrap();
    let mut store = lock(&alone);
    let fresh = store
        .fresh((SpacedCell::plain(cell), variant), set, &[(0x41, 1)], 1)
        .unwrap();
    store.add(fresh);
    drop(store);
    assert_eq!(g.decorations(), before);
    assert_eq!(g.script_decorations(Script::Super), sup);
    assert_eq!(
        f.script_decorations(Script::Sub),
        vtium_font::script::lines::mapped(normal, Script::Sub, (0, 19), 19, Band::NONE)
    );
}

/// A set at `cell` mapping 'A' to one solid glyph in `script`, whose
/// strike reports `lines`, as the helper answers an ask for a
/// superscript or subscript glyph.
fn script_set(cell: Cell, script: Script, lines: Decorations) -> Arc<Set> {
    let mut s = StrikeBuilder::new(PixelFormat::R8, cell, Style::default())
        .script(script)
        .decorations(lines);
    let g = s.glyph(
        Width::Narrow,
        vec![255; (cell.width * cell.height) as usize],
    );
    s.map('A', g);
    Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap())
}

/// The lines of a font at [`CELL`] that differ from the built-in
/// font's and from the lines for the cell's height, and the lines of
/// its superscript strike there.
const FONT_LINES: Decorations = Decorations {
    underline: 12,
    underline_thickness: 1,
    strike: 7,
    strike_thickness: 1,
    overline: 0,
};
const SUPER_LINES: Decorations = Decorations {
    underline: 8,
    underline_thickness: 1,
    strike: 4,
    strike_thickness: 1,
    overline: 0,
};

/// Adds to `generated` a normal set and a superscript set at [`CELL`],
/// each holding 'A' and taking one byte, whose strikes report
/// [`FONT_LINES`] and [`SUPER_LINES`].
fn add_lines_at_cell(generated: &Shared) {
    let mut store = lock(generated);
    add(
        &mut store,
        CELL,
        with_lines(CELL, &['A'], FONT_LINES),
        vec![(0x41, 1)],
        1,
    );
    let variant = Variant {
        style: Style::default(),
        script: Script::Super,
    };
    let fresh = store
        .fresh(
            (AT, variant),
            script_set(CELL, Script::Super, SUPER_LINES),
            &[(0x41, 1)],
            1,
        )
        .unwrap();
    store.add(fresh).unwrap();
}

// #462: a cell keeps the lines its font's answers reported after a
// full store evicts every set at the cell. The screen at the cell may
// show nothing the font draws (a cleared screen, a row of underlined
// spaces), so no glyph there is asked for again, and the underline
// must stay on the font's row instead of moving to the cell's bottom
// row. A script the store never held keeps the lines mapped from the
// font's normal lines, not the built-in font's own script lines.
#[test]
fn a_cells_lines_outlast_the_eviction_of_its_glyphs() {
    let generated = Shared::default();
    let f = face(&generated);
    add_lines_at_cell(&generated);
    let other = Cell {
        width: 10,
        height: 19,
    };
    add(
        &mut lock(&generated),
        other,
        solid(other, &['A']),
        vec![(0x41, 1)],
        100,
    );
    let sub = f.script_decorations(Script::Sub);
    assert_eq!(f.decorations(), FONT_LINES);
    assert_eq!(f.script_decorations(Script::Super), SUPER_LINES);
    assert_ne!(sub, Unifont::new(16).script_decorations(Script::Sub));
    // the other cell's glyph is on the screen, so the two at CELL
    // are the least recently shown, and making room for 2 bytes
    // drops both sets there
    lock(&generated).touch(SpacedCell::plain(other), &shown(&['A']));
    lock(&generated).make_room(2);
    assert!(!lock(&generated).holds(AT));
    assert!(lock(&generated).holds(SpacedCell::plain(other)));
    assert_eq!(f.decorations(), FONT_LINES);
    assert_eq!(f.script_decorations(Script::Super), SUPER_LINES);
    assert_eq!(f.script_decorations(Script::Sub), sub);
}

// #462: the last answer that adds a glyph at a cell sets the cell's
// lines. After the helper starts again without the font that answered
// first, the next font's glyphs refill the cell, and its underline
// must follow them once eviction drops the old glyphs. An answer that
// adds no glyph keeps the lines of the glyphs already held.
#[test]
fn a_cells_lines_follow_its_last_answer() {
    let generated = Shared::default();
    let f = face(&generated);
    let next = Decorations {
        underline: 10,
        strike: 6,
        ..FONT_LINES
    };
    let mut store = lock(&generated);
    add(
        &mut store,
        CELL,
        with_lines(CELL, &['A'], FONT_LINES),
        vec![(0x41, 1)],
        1,
    );
    add(
        &mut store,
        CELL,
        with_lines(CELL, &['B'], next),
        vec![(0x42, 1)],
        1,
    );
    // 'B' is on the screen, so making room drops the first answer's 'A'
    store.touch(AT, &shown(&['B']));
    store.make_room(1);
    assert!(store.held(AT, Variant::default(), &['B']));
    assert!(!store.held(AT, Variant::default(), &['A']));
    drop(store);
    assert_eq!(f.decorations(), next);
    // an answer for 'B' again adds no glyph, and its lines do not
    // replace those of the 'B' already held
    let mut store = lock(&generated);
    assert!(
        add(
            &mut store,
            CELL,
            with_lines(CELL, &['B'], FONT_LINES),
            vec![(0x42, 1)],
            1,
        )
        .is_none()
    );
    drop(store);
    assert_eq!(f.decorations(), next);
}

// #462: when no set in a full store maps a text, making room clears
// the store, and each cell still keeps the lines its answers reported
#[test]
fn clearing_the_store_keeps_each_cells_lines() {
    let generated = Shared::default();
    let f = face(&generated);
    add_lines_at_cell(&generated);
    let sub = f.script_decorations(Script::Sub);
    for e in &mut lock(&generated).entries {
        e.glyphs.clear();
    }
    assert_eq!(lock(&generated).make_room(1), vec![]);
    assert!(lock(&generated).entries.is_empty());
    assert_eq!(f.decorations(), FONT_LINES);
    assert_eq!(f.script_decorations(Script::Super), SUPER_LINES);
    assert_eq!(f.script_decorations(Script::Sub), sub);
}

// #462: lines from an answer for bold glyphs count for the normal
// cell, since every answer at a cell in the baseline script reports
// the font's lines, and an answer drawn at a double size says nothing
// about the cell's own lines
#[test]
fn a_bold_answer_gives_the_cell_its_lines_and_a_double_one_does_not() {
    let generated = Shared::default();
    let f = face(&generated);
    let doubled = Doubled::Height;
    let big = doubled.cell(CELL).unwrap();
    let mut store = lock(&generated);
    let fresh = store
        .fresh_doubled(
            (AT, Variant::default(), doubled),
            with_lines(big, &['A'], Decorations::for_height(big.height)),
            &[(0x41, 1)],
            1,
        )
        .unwrap();
    store.add(fresh).unwrap();
    drop(store);
    assert_eq!(f.decorations(), Unifont::new(16).decorations());
    let bold_style = Style {
        bold: true,
        italic: false,
    };
    let mut s = StrikeBuilder::new(PixelFormat::R8, CELL, bold_style).decorations(FONT_LINES);
    let g = s.glyph(Width::Narrow, vec![255; 128]);
    s.map('A', g);
    let bold = Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap());
    let variant = Variant {
        style: bold_style,
        script: Script::Baseline,
    };
    let mut store = lock(&generated);
    let fresh = store.fresh((AT, variant), bold, &[(0x41, 1)], 1).unwrap();
    store.add(fresh).unwrap();
    for e in &mut store.entries {
        e.glyphs.clear();
    }
    store.make_room(1);
    drop(store);
    assert_eq!(f.decorations(), FONT_LINES);
}

// #462: a cell the store drops loses its kept lines, so a display that
// draws at the cell again starts from the built-in font's lines
#[test]
fn a_cell_the_store_drops_loses_its_lines() {
    let generated = Shared::default();
    let f = face(&generated);
    add_lines_at_cell(&generated);
    let unifont = Unifont::new(16);
    lock(&generated).retain(&[]);
    assert_eq!(f.decorations(), unifont.decorations());
    assert_eq!(
        f.script_decorations(Script::Super),
        unifont.script_decorations(Script::Super)
    );
}

// ADR-1202 D8: before any set of the frit's is held, a script cell's
// lines are the built-in font's own, as its glyphs are: unifont at 2x
// takes the lines of unifont at 1x placed with the strike
// covers: sgr.script
#[test]
fn before_the_frits_glyphs_a_script_cells_lines_are_the_built_in_fonts() {
    let generated = Shared::default();
    let cell = Cell {
        width: 16,
        height: 32,
    };
    let f = DeferredFace::new(Box::new(Unifont::new(32)), cell, 16, Arc::clone(&generated));
    let unifont = Unifont::new(32);
    for script in [Script::Super, Script::Sub] {
        assert_eq!(
            f.script_decorations(script),
            unifont.script_decorations(script)
        );
    }
    assert_eq!(f.script_decorations(Script::Sub).overline, 16);
}

// #145: the glyphs arrive at the frit's cell, and the cell stays
#[test]
fn the_cell_never_moves_when_the_glyphs_arrive() {
    let generated = Shared::default();
    let cell = Cell {
        width: 10,
        height: 20,
    };
    let f = face_in(&generated, cell);
    assert_eq!((f.cell(), f.size_step()), (cell, 16));
    // glyphs at the built-in's own cell are not the frit's
    add(
        &mut lock(&generated),
        CELL,
        solid(CELL, &['A']),
        vec![(0x41, 1)],
        1,
    );
    let a = f.draw(&['A'], Style::default()).unwrap();
    assert_eq!((a.width(), a.height()), (10, 20));
    assert!(covered(&a) < 10 * 20);
    add(
        &mut lock(&generated),
        cell,
        solid(cell, &['A']),
        vec![(0x41, 1)],
        1,
    );
    let a = f.draw(&['A'], Style::default()).unwrap();
    assert_eq!(covered(&a), 10 * 20);
    assert_eq!(f.cell(), cell);
}

#[test]
fn the_store_limit_follows_the_machines_memory() {
    assert_eq!(store_limit(512 << 20), 16 << 20);
    assert_eq!(store_limit(2 << 30), 64 << 20);
    assert_eq!(store_limit(32 << 30), 128 << 20);
}

#[test]
fn the_glyph_least_recently_on_the_screen_leaves_first() {
    let mut g = Generated::default();
    add(&mut g, CELL, solid(CELL, &['A']), vec![(0x41, 1)], 10);
    add(&mut g, CELL, solid(CELL, &['B']), vec![(0x42, 1)], 20);
    assert_eq!(g.bytes(), 30);
    // A is on the screen, B is not
    g.touch(AT, &shown(&['A']));
    assert_eq!(
        g.make_room(1),
        vec![(normal(AT, Variant::default()), texts(&['B']))]
    );
    assert_eq!(g.bytes(), 10);
    assert_eq!(
        g.make_room(1),
        vec![(normal(AT, Variant::default()), texts(&['A']))]
    );
    assert_eq!(g.make_room(1), vec![]);
    assert_eq!(g.bytes(), 0);
}

/// `seed`'s R8 glyph `cells` wide at [`CELL`], its coverage between 1
/// and 254, so no pixel of it is 1-bit.
fn shade(cells: Width, seed: u32) -> Vec<u8> {
    let n = CELL.width * CELL.height * if cells == Width::Wide { 2 } else { 1 };
    (0..n)
        .map(|i| u8::try_from((i * 7 + seed * 13) % 254 + 1).unwrap())
        .collect()
}

/// `seed`'s 1-bit glyph at [`CELL`]: a byte a row.
fn bits(seed: u32) -> Vec<u8> {
    (0..CELL.height)
        .map(|i| u8::try_from((i * 17 + seed) % 256).unwrap())
        .collect()
}

type Glyphs<'a> = &'a [(char, Width, Vec<u8>)];

/// A set at [`CELL`] as the helper writes one: `one_bit` in a 1-bit
/// strike, `r8` in an R8 one, chunks raw, the baseline at the cell's
/// bottom.
fn answer(one_bit: Glyphs, r8: Glyphs) -> Vec<u8> {
    let mut set = SetBuilder::new("t");
    for (format, glyphs) in [(PixelFormat::Bits, one_bit), (PixelFormat::R8, r8)] {
        let mut s = StrikeBuilder::new(format, CELL, Style::default())
            .baseline(CELL.height)
            .compress(false);
        for (c, width, bytes) in glyphs {
            let g = s.glyph(*width, bytes.clone());
            s.map(*c, g);
        }
        if !s.is_empty() {
            set = set.strike(s);
        }
    }
    set.write().unwrap()
}

/// Adds `bytes`, a set at [`CELL`], to `store`: its size.
fn put(store: &mut Generated, bytes: Vec<u8>) -> u64 {
    let set = Arc::new(Set::from_bytes(bytes.clone()).unwrap());
    let runs = vtium_font::set::SetFace::new(Arc::clone(&set), CELL.height)
        .map(|f| {
            (0..=0x10ffff_u32)
                .filter(|&c| char::from_u32(c).is_some_and(|c| f.has_glyph(c)))
                .map(|c| (c, 1))
                .collect()
        })
        .unwrap();
    add(store, CELL, set, runs, bytes.len() as u64).unwrap();
    bytes.len() as u64
}

// #145, ADR-1200 D19: an ask at a full store compacts it, the glyphs
// least recently shown leaving first, and the store counts the
// rebuilt sets' real bytes
#[test]
fn a_full_store_compacts_the_least_recently_shown_glyphs() {
    let wide = '\u{4e2d}';
    let r8 = |c, cells, seed| (c, cells, shade(cells, seed));
    let (a, b, c) = (
        r8('A', Width::Narrow, 1),
        r8('B', Width::Narrow, 2),
        r8('C', Width::Narrow, 3),
    );
    let w = r8(wide, Width::Wide, 4);
    let (d, e) = (('D', Width::Narrow, bits(5)), ('E', Width::Narrow, bits(6)));
    let generated = Shared::default();
    let before = {
        let mut g = lock(&generated);
        put(&mut g, answer(&[], &[a.clone(), b, c.clone(), w.clone()]))
            + put(&mut g, answer(&[d.clone(), e], &[]))
    };
    assert_eq!(lock(&generated).bytes(), before);
    // shown: D, then A, then C and the wide one; B and E never
    lock(&generated).touch(AT, &shown(&['D']));
    lock(&generated).touch(AT, &shown(&['A']));
    lock(&generated).touch(AT, &shown(&['C', wide]));
    let f = face(&generated);
    let kept = ['A', 'C', wide, 'D'];
    let drawn = kept.map(|k| f.draw(&[k], Style::default()).unwrap());
    // the store after: the same answers written without B and E
    let after = answer(&[], &[a, c, w]).len() as u64 + answer(&[d], &[]).len() as u64;
    assert!(after < before);
    let gone = lock(&generated).make_room(before - after);
    assert_eq!(
        gone,
        vec![(normal(AT, Variant::default()), texts(&['B', 'E']))]
    );
    assert_eq!(lock(&generated).bytes(), after);
    for (k, glyph) in kept.into_iter().zip(drawn) {
        assert_eq!(f.draw(&[k], Style::default()), Some(glyph), "{k}");
    }
    // B and E draw in the built-in font until they are asked for again
    for k in ['B', 'E'] {
        assert!(!f.generated_has(k));
        assert_eq!(
            f.draw(&[k], Style::default()),
            Unifont::new(16).draw(&[k], Style::default())
        );
    }
}

// ADR-1200 D13, D19: compaction keeps each glyph in its own format
#[test]
fn a_1_bit_glyph_stays_1_bit_in_the_rebuilt_set() {
    let mut g = Generated::default();
    let a = ('A', Width::Narrow, shade(Width::Narrow, 1));
    let d = ('D', Width::Narrow, bits(5));
    let e = ('E', Width::Narrow, bits(6));
    put(&mut g, answer(&[d.clone(), e], std::slice::from_ref(&a)));
    g.touch(AT, &shown(&['A', 'D']));
    assert_eq!(
        g.make_room(1),
        vec![(normal(AT, Variant::default()), texts(&['E']))]
    );
    let strikes: Vec<_> = g.entries[0]
        .face
        .set()
        .strikes()
        .map(|s| (s.format, s.glyph_count))
        .collect();
    assert_eq!(strikes.len(), 2);
    assert!(strikes.contains(&(PixelFormat::Bits, 1)));
    assert!(strikes.contains(&(PixelFormat::R8, 1)));
    assert_eq!(g.bytes(), answer(&[d], &[a]).len() as u64);
}

// ADR-1200 D18, D19: a frame that carries glyphs the store holds is
// written again without them, and the store counts the set it wrote
#[test]
fn a_frame_of_held_and_new_glyphs_adds_only_the_new() {
    let r8 = |c, seed| (c, Width::Narrow, shade(Width::Narrow, seed));
    let (a, b, c) = (r8('A', 1), r8('B', 2), r8('C', 3));
    let generated = Shared::default();
    let first = put(&mut lock(&generated), answer(&[], &[a, b.clone()]));
    let f = face(&generated);
    let drawn = ['A', 'B'].map(|k| f.draw(&[k], Style::default()).unwrap());
    // the frame's B differs from the held one, so a B drawn from it shows
    let frame = answer(&[], &[r8('B', 9), c.clone()]);
    let sent = Arc::new(Set::from_bytes(frame.clone()).unwrap());
    let added = add(
        &mut lock(&generated),
        CELL,
        Arc::clone(&sent),
        vec![(0x42, 2)],
        frame.len() as u64,
    )
    .unwrap();
    assert!(added.has_glyph('C') && !added.has_glyph('B'));
    let rebuilt = answer(&[], &[c]).len() as u64;
    assert_eq!(lock(&generated).bytes(), first + rebuilt);
    for (k, glyph) in ['A', 'B'].into_iter().zip(drawn) {
        assert_eq!(f.draw(&[k], Style::default()), Some(glyph), "{k}");
    }
    let from_frame = SetFace::new(sent, CELL.height).unwrap();
    assert_eq!(
        f.draw(&['C'], Style::default()),
        from_frame.draw(&['C'], Style::default())
    );
    // a frame of held glyphs alone adds nothing
    let held = answer(&[], &[b, r8('C', 3)]);
    let bytes = held.len() as u64;
    let held = Arc::new(Set::from_bytes(held).unwrap());
    assert!(add(&mut lock(&generated), CELL, held, vec![(0x42, 2)], bytes).is_none());
    assert_eq!(lock(&generated).bytes(), first + rebuilt);
}

/// A set at [`CELL`] mapping each of `chars` to a solid glyph and each
/// of `clusters` to a glyph of its own shade.
fn with_clusters(chars: &[char], clusters: &[(&[char], u8)]) -> Arc<Set> {
    let mut s = StrikeBuilder::new(PixelFormat::R8, CELL, Style::default());
    let n = (CELL.width * CELL.height) as usize;
    let solid = s.glyph(Width::Narrow, vec![255; n]);
    for &c in chars {
        s.map(c, solid);
    }
    for &(key, shade) in clusters {
        let g = s.glyph(Width::Narrow, vec![shade; n]);
        s.cluster(key, g);
    }
    Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap())
}

/// Whether every pixel of `g` is `shade`.
fn all(g: &Glyph, shade: u8) -> bool {
    g.pixels().iter().all(|&p| p == shade)
}

const ACUTE: [char; 2] = ['e', '\u{301}'];

/// A set at [`CELL`] in `format`, 1-bit or R8, where `A` is solid,
/// `n` is a body inside its cell, and `o` is the same body with a horn
/// whose ink reaches one column into the cell after it (ADR-1306 D3),
/// as Iosevka Term draws U+01A1 at 15x38: its ink box is the cell and
/// that column, the horn's pixel in it gray in R8.
fn horned(format: PixelFormat) -> Arc<Set> {
    let (w, h) = (CELL.width as usize, CELL.height as usize);
    let body = |x: usize, y: usize| (2..6).contains(&x) && (6..14).contains(&y);
    let horn = if format == PixelFormat::Bits {
        255
    } else {
        128
    };
    let own: Vec<u8> = (0..h)
        .flat_map(|y| (0..w).map(move |x| if body(x, y) { 255 } else { 0 }))
        .collect();
    let boxed: Vec<u8> = (0..h)
        .flat_map(|y| {
            (0..=w).map(move |x| match x {
                _ if body(x, y) => 255,
                8 if (6..8).contains(&y) => horn,
                _ => 0,
            })
        })
        .collect();
    // a 1-bit strike holds its rows packed, the first pixel the high bit
    let bytes = |px: &[u8], width: usize| -> Vec<u8> {
        if format != PixelFormat::Bits {
            return px.to_vec();
        }
        let row = width.div_ceil(8);
        let mut out = vec![0u8; row * h];
        for (y, line) in px.chunks(width).enumerate() {
            for (x, _) in line.iter().enumerate().filter(|&(_, &p)| p != 0) {
                out[y * row + x / 8] |= 0x80 >> (x % 8);
            }
        }
        out
    };
    let mut s = StrikeBuilder::new(format, CELL, Style::default());
    let solid = s.glyph(Width::Narrow, bytes(&vec![255; w * h], w));
    s.map('A', solid);
    let plain = s.glyph(Width::Narrow, bytes(&own, w));
    s.map('n', plain);
    let horned = s.glyph(Width::Narrow, bytes(&own, w));
    s.ink(
        horned,
        (0, 0),
        (CELL.width + 1, CELL.height),
        bytes(&boxed, w + 1),
    );
    s.map('o', horned);
    Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap())
}

/// `g`'s ink box past its cell, as its place, size and pixels.
fn ink_of(g: &Glyph) -> Option<InkBytes> {
    g.ink().map(|i| ink_bytes(i, i.pixels().to_vec()))
}

const HORNED_RUNS: [(u32, u32); 3] = [(0x41, 1), (0x6e, 1), (0x6f, 1)];

// ADR-1200 D18, ADR-1306 D3: a helper's answer that carries a glyph the
// store already holds is written again without it, and the glyphs it
// keeps keep their ink past the cell. The store draws the same glyph
// for `o` whether its set came first or after a set that brought `A`,
// so the frame does not depend on the order the answers arrived in.
#[test]
fn an_answer_written_again_without_held_glyphs_keeps_their_ink() {
    for format in [PixelFormat::R8, PixelFormat::Bits] {
        let mut first = Generated::default();
        add(&mut first, CELL, horned(format), HORNED_RUNS.to_vec(), 1);
        let mut after = Generated::default();
        add(&mut after, CELL, solid(CELL, &['A']), vec![(0x41, 1)], 1);
        let fresh = after
            .fresh((AT, Variant::default()), horned(format), &HORNED_RUNS, 1)
            .unwrap();
        assert_eq!(
            fresh.texts().cloned().collect::<Vec<_>>(),
            texts(&['n', 'o']),
            "{format:?}: the answer is written again without A"
        );
        assert!(after.add(fresh).is_some());
        let whole = first.draw(AT, &['o'], Variant::default()).unwrap();
        let again = after.draw(AT, &['o'], Variant::default()).unwrap();
        assert!(
            ink_of(&whole).is_some(),
            "{format:?}: the helper's o has a horn"
        );
        assert_eq!(
            ink_of(&again),
            ink_of(&whole),
            "{format:?}: o keeps its horn"
        );
        assert_eq!(
            again.pixels(),
            whole.pixels(),
            "{format:?}: o inside its cell"
        );
        // n shares o's pixels inside the cell, and has no ink past it
        let n = after.draw(AT, &['n'], Variant::default()).unwrap();
        assert_eq!(ink_of(&n), None, "{format:?}: n takes no horn from o");
        assert_eq!(n.pixels(), whole.pixels(), "{format:?}: n inside its cell");
    }
}

// ADR-1200 D19, ADR-1306 D3: compaction writes a set again without the
// glyphs least recently shown, and the glyphs it keeps keep their ink
#[test]
fn compaction_keeps_the_ink_of_the_glyphs_it_keeps() {
    let mut g = Generated::default();
    add(
        &mut g,
        CELL,
        horned(PixelFormat::R8),
        HORNED_RUNS.to_vec(),
        3,
    );
    let whole = ink_of(&g.draw(AT, &['o'], Variant::default()).unwrap());
    g.touch(
        AT,
        &Shown {
            cluster_width: Default::default(),
            doubled: None,
            variant: Variant::default(),
            chars: vec!['o'],
            clusters: Vec::new(),
        },
    );
    let left = g.make_room(1);
    assert!(
        left.iter().any(|(_, gone)| gone.contains(&vec!['A'])),
        "A leaves the store: {left:?}"
    );
    assert!(g.held(AT, Variant::default(), &['o']));
    assert!(whole.is_some());
    assert_eq!(
        ink_of(&g.draw(AT, &['o'], Variant::default()).unwrap()),
        whole
    );
}

// ADR-1200 D20, D22 step 1: a cluster's glyph is keyed by its whole
// text, apart from its first codepoint's
#[test]
fn a_cluster_draws_its_own_generated_glyph() {
    let generated = Shared::default();
    add(
        &mut lock(&generated),
        CELL,
        with_clusters(&['e'], &[(&ACUTE, 7)]),
        vec![(0x65, 1)],
        1,
    );
    let f = face(&generated);
    assert!(all(&f.draw(&ACUTE, Style::default()).unwrap(), 7));
    assert!(all(&f.draw(&['e'], Style::default()).unwrap(), 255));
}

// ADR-1200 D20: the store compares a cluster's text whole: with e held,
// e U+0301 is new, and with e U+0301 held, e U+0300 is
#[test]
fn the_store_keys_a_cluster_by_its_whole_text() {
    let mut g = Generated::default();
    add(&mut g, CELL, with_clusters(&['e'], &[]), vec![(0x65, 1)], 1);
    assert!(g.held(AT, Variant::default(), &['e']) && !g.held(AT, Variant::default(), &ACUTE));
    let fresh = g
        .fresh(
            (AT, Variant::default()),
            with_clusters(&['e'], &[(&ACUTE, 7)]),
            &[(0x65, 1)],
            1,
        )
        .unwrap();
    assert_eq!(fresh.texts().cloned().collect::<Vec<_>>(), [ACUTE.to_vec()]);
    assert!(g.add(fresh).is_some());
    let grave = ['e', '\u{300}'];
    assert!(g.held(AT, Variant::default(), &ACUTE) && !g.held(AT, Variant::default(), &grave));
    let fresh = g
        .fresh(
            (AT, Variant::default()),
            with_clusters(&[], &[(&grave, 9)]),
            &[],
            1,
        )
        .unwrap();
    assert_eq!(fresh.texts().cloned().collect::<Vec<_>>(), [grave.to_vec()]);
}

#[test]
fn a_clusters_nfc_form_is_found_in_canonical_order() {
    assert_eq!(precomposed(&ACUTE), Some('\u{e9}'));
    // a with dot below and circumflex, in either order, is U+1EAD
    assert_eq!(precomposed(&['a', '\u{323}', '\u{302}']), Some('\u{1ead}'));
    assert_eq!(precomposed(&['a', '\u{302}', '\u{323}']), Some('\u{1ead}'));
    // two marks of one class: the second is blocked, and stays
    assert_eq!(precomposed(&['a', '\u{301}', '\u{300}']), None);
    // Hangul by rule: L V is LV, LV T is LVT
    assert_eq!(precomposed(&['\u{1100}', '\u{1161}']), Some('\u{ac00}'));
    assert_eq!(
        precomposed(&['\u{1100}', '\u{1161}', '\u{11a8}']),
        Some('\u{ac01}')
    );
    // a composition exclusion: U+0958 is not composed again
    assert_eq!(precomposed(&['\u{915}', '\u{93c}']), None);
    // a precomposed base is decomposed first: ê and dot below is ệ, and
    // ANGSTROM SIGN with acute composes through Å
    assert_eq!(precomposed(&['\u{ea}', '\u{323}']), Some('\u{1ec7}'));
    assert_eq!(precomposed(&['\u{212b}', '\u{301}']), Some('\u{1fa}'));
    assert_eq!(precomposed(&['\u{ac00}', '\u{11a8}']), Some('\u{ac01}'));
    assert_eq!(precomposed(&['e']), None);
    assert_eq!(precomposed(&['q', '\u{301}']), None);
}

// ADR-1200 D22 step 2: a cluster the store does not hold draws its NFC
// form's glyph where the store holds that
#[test]
fn a_cluster_draws_its_precomposed_form_from_the_store() {
    let generated = Shared::default();
    add(
        &mut lock(&generated),
        CELL,
        with_clusters(&['\u{e9}'], &[]),
        vec![(0xe9, 1)],
        1,
    );
    let f = face(&generated);
    assert!(all(&f.draw(&ACUTE, Style::default()).unwrap(), 255));
}

// ADR-1200 D22 step 3, ADR-1301 D1: with neither its own glyph nor
// its NFC form held, a cluster draws unshaped: its base with each
// combining mark overstruck, each from the store or the built-in
// font; a default ignorable and the rest of an emoji sequence are not
// drawn
#[test]
fn a_mark_wider_than_its_base_is_drawn_whole() {
    let generated = Shared::default();
    let f = face(&generated);
    let unifont = Unifont::new(16);
    let regular = Style::default();
    let keycap = unifont.draw(&['\u{20e3}'], regular).unwrap();
    assert_eq!(keycap.cells(), Width::Wide, "unifont's keycap is two cells");
    let one = unifont.draw(&['1'], regular).unwrap();
    let drawn = f.draw(&['1', '\u{fe0f}', '\u{20e3}'], regular).unwrap();
    assert_eq!((drawn.width(), drawn.cells()), (16, Width::Wide));
    // the keycap whole, and the 1 centred in it
    assert!({
        (0..16).all(|y| {
            (0..16).all(|x| {
                let k = keycap.pixel(x, y).unwrap()[0];
                let o = x
                    .checked_sub(4)
                    .filter(|&x| x < 8)
                    .map_or(0, |x| one.pixel(x, y).unwrap()[0]);
                drawn.pixel(x, y).unwrap()[0] == k.max(o)
            })
        })
    });
}

#[test]
fn a_base_draws_with_its_marks_overstruck() {
    let generated = Shared::default();
    let f = face(&generated);
    let unifont = Unifont::new(16);
    let regular = Style::default();
    let q = unifont.draw(&['q'], regular).unwrap();
    let acute = unifont.draw(&['\u{301}'], regular).unwrap();
    let both = f.draw(&['q', '\u{301}'], regular).unwrap();
    let over: Vec<u8> = q
        .pixels()
        .iter()
        .zip(acute.pixels())
        .map(|(&a, &b)| a.max(b))
        .collect();
    assert_eq!(both.pixels(), over.as_slice());
    assert_ne!(both.pixels(), q.pixels());
    // a variation selector is a default ignorable, not a mark
    assert_eq!(f.draw(&['q', '\u{fe0f}'], regular), Some(q.clone()));
    let family = ['\u{1f468}', '\u{200d}', '\u{1f469}'];
    assert_eq!(f.draw(&family, regular), f.draw(&family[..1], regular));
    // the base from the store, the mark from the built-in font
    add(
        &mut lock(&generated),
        CELL,
        with_clusters(&['q'], &[]),
        vec![(0x71, 1)],
        1,
    );
    assert!(all(&f.draw(&['q', '\u{301}'], regular).unwrap(), 255));
    let held = f.draw(&['q', '\u{301}'], regular).unwrap();
    assert_eq!(held.cells(), Width::Narrow);
}

const LAM: char = '\u{644}';
const SHADDA: char = '\u{651}';
const SUPERSCRIPT_ALEF: char = '\u{670}';

// ADR-1200 D22 step 3, ADR-1306 D1: a cluster the store does not hold
// whole, because one of its marks, superscript alef, has no glyph in
// the font set, is built from its parts, and keeps each part's ink past
// the cell. The store holds lam, inside its cell, and shadda, which the
// font sets 3 rows above the row, in its ink box; superscript alef
// comes from the built-in font, inside the cell.
#[test]
fn a_cluster_built_from_its_parts_keeps_their_ink_above_the_row() {
    let generated = Shared::default();
    let mut s = StrikeBuilder::new(PixelFormat::R8, CELL, Style::default());
    let lam = s.glyph(
        Width::Narrow,
        drawn(CELL, &["", "", "", "...#....", "...#....", "...#...."]),
    );
    s.map(LAM, lam);
    let shadda = s.glyph(Width::Narrow, vec![0; 128]);
    // the box: 4 rows above the cell, then the cell, 8 columns across
    let mut boxed = vec![0u8; 8 * 20];
    for y in 1..3 {
        boxed[y * 8 + 2..y * 8 + 6].fill(255);
    }
    s.ink(shadda, (0, -4), (8, 20), boxed);
    s.map(SHADDA, shadda);
    let set = Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap());
    let runs = vec![(u32::from(LAM), 1), (u32::from(SHADDA), 1)];
    add(&mut lock(&generated), CELL, set, runs, 1);
    let f = face(&generated);
    let regular = Style::default();
    // shadda alone keeps its ink above the row
    let alone = f.draw(&[LAM, SHADDA], regular).unwrap();
    let built = f.draw(&[LAM, SHADDA, SUPERSCRIPT_ALEF], regular).unwrap();
    // a pixel of `g`'s ink at column `x`, row `y` from its cell's top left
    let at = |g: &Glyph, x: i32, y: i32| {
        let ink = g.ink().unwrap();
        let (bx, by) = (x - ink.left(), y - ink.top());
        let width = i32::try_from(ink.width()).unwrap();
        ink.pixels()[usize::try_from(by * width + bx).unwrap()]
    };
    for g in [&alone, &built] {
        // the shadda's ink above the row
        let ink = g.ink().unwrap();
        // the box holds the cell and the shadda's two rows above it
        assert_eq!(
            (ink.left(), ink.top(), ink.width(), ink.height()),
            (0, -3, 8, 19)
        );
        assert!((2..6).all(|x| at(g, x, -3) == 255 && at(g, x, -2) == 255));
        assert_eq!(at(g, 3, 3), 255, "the lam inside the cell");
    }
    // the built-in font's superscript alef lies inside the cell
    let alef = Unifont::new(16).draw(&[SUPERSCRIPT_ALEF], regular).unwrap();
    for (y, row) in (0..).zip(alef.rows()) {
        for (x, &p) in (0..).zip(row) {
            if p > 0 {
                assert!(at(&built, x, y) > 0, "the alef at {x},{y}");
            }
        }
    }
}

// ADR-1200 D22 step 3: where the store holds the cluster without the
// mark the font set lacks, as the helper shaped it whole, that glyph
// draws, its shadda 3 rows above the row where the font puts it, and
// the missing superscript alef from the built-in font lies over it
#[test]
fn a_cluster_draws_the_part_the_font_shaped_and_the_missing_mark_over_it() {
    let generated = Shared::default();
    let mut s = StrikeBuilder::new(PixelFormat::R8, CELL, Style::default());
    let lam = s.glyph(
        Width::Narrow,
        drawn(CELL, &["", "", "", "...#....", "...#...."]),
    );
    s.map(LAM, lam);
    let shaped = s.glyph(
        Width::Narrow,
        drawn(CELL, &["", "", "", "...#....", "...#...."]),
    );
    let mut boxed = vec![0u8; 8 * 19];
    boxed[2..6].fill(255);
    boxed[8 + 2..8 + 6].fill(255);
    boxed[(3 + 3) * 8 + 3] = 255;
    boxed[(3 + 4) * 8 + 3] = 255;
    s.ink(shaped, (0, -3), (8, 19), boxed);
    s.cluster(&[LAM, SHADDA], shaped);
    let set = Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap());
    add(
        &mut lock(&generated),
        CELL,
        set,
        vec![(u32::from(LAM), 1)],
        1,
    );
    let f = face(&generated);
    let regular = Style::default();
    let built = f.draw(&[LAM, SHADDA, SUPERSCRIPT_ALEF], regular).unwrap();
    // the shaped part's shadda keeps its two rows above the row
    let ink = built.ink().unwrap();
    assert_eq!(
        (ink.left(), ink.top(), ink.width(), ink.height()),
        (0, -3, 8, 19)
    );
    assert!(ink.pixels()[2..6].iter().all(|&p| p == 255));
    // and the built-in font's superscript alef lies over it in the cell
    let alef = Unifont::new(16).draw(&[SUPERSCRIPT_ALEF], regular).unwrap();
    for (y, row) in alef.rows().enumerate() {
        for (x, &p) in row.iter().enumerate() {
            if p > 0 {
                assert!(ink.pixels()[(y + 3) * 8 + x] > 0, "the alef at {x},{y}");
            }
        }
    }
}

/// A glyph at `cell` from rows of `#` and `.`, `#` fully inked, the rows
/// not given blank.
fn drawn(cell: Cell, rows: &[&str]) -> Vec<u8> {
    let mut px = vec![0u8; (cell.width * cell.height) as usize];
    for (y, row) in rows.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            if c == '#' {
                px[y * cell.width as usize + x] = 255;
            }
        }
    }
    px
}

/// `g`'s rows as `#` where inked and `.` where not.
fn picture(g: &Glyph) -> Vec<String> {
    g.rows()
        .map(|r| r.iter().map(|&p| if p > 0 { '#' } else { '.' }).collect())
        .collect()
}

/// A set at [`CELL`] mapping each of `glyphs`' characters to its rows,
/// one cell wide, as a frit's bitmap or outline source gives a
/// character the helper draws alone.
fn letters(glyphs: &[(char, &[&str])]) -> Arc<Set> {
    let mut s = StrikeBuilder::new(PixelFormat::R8, CELL, Style::default());
    for &(c, rows) in glyphs {
        let g = s.glyph(Width::Narrow, drawn(CELL, rows));
        s.map(c, g);
    }
    Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap())
}

/// A face whose store holds `glyphs` at [`CELL`].
fn face_with(glyphs: &[(char, &[&str])]) -> DeferredFace {
    let generated = Shared::default();
    let set = letters(glyphs);
    let runs = glyphs.iter().map(|&(c, _)| (u32::from(c), 1)).collect();
    add(&mut lock(&generated), CELL, set, runs, 1);
    face(&generated)
}

// vtium/vtium#159: the face measures a character by the store's
// glyph for it, else the built-in font's, without drawing either: the
// store holds a wide `W`, which the built-in font draws narrow, and the
// set's chunk stays undecoded. The built-in fonts alone, which the
// console draws its notices with, measure `W` by the built-in font's
#[test]
fn the_face_measures_by_the_store_else_the_built_in_font() {
    let mut s = StrikeBuilder::new(PixelFormat::R8, CELL, Style::default()).compress(true);
    let g = s.glyph(
        Width::Wide,
        vec![255; (2 * CELL.width * CELL.height) as usize],
    );
    s.map('W', g);
    let set = Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap());
    let generated = Shared::default();
    add(
        &mut lock(&generated),
        CELL,
        Arc::clone(&set),
        vec![(0x57, 1)],
        1,
    );
    let f = face(&generated);
    assert_eq!(f.advance('W'), Some(Width::Wide), "the store's glyph");
    assert_eq!(f.advance('\u{4e00}'), Some(Width::Wide), "unifont's glyph");
    assert_eq!(f.advance('A'), Some(Width::Narrow), "unifont's glyph");
    assert_eq!(f.advance('\u{10ffff}'), None);
    assert_eq!(set.loaded_chunks(), 0, "measuring drew the store's glyph");
    let builtins = f.builtins().unwrap();
    assert_eq!(builtins.advance('W'), Some(Width::Narrow));
    assert_eq!(builtins.advance('\u{4e00}'), Some(Width::Wide));
    assert_eq!(builtins.advance('\u{10ffff}'), None);
    for c in ['W', '\u{4e00}', 'A', '\u{10ffff}'] {
        let drawn = |face: &dyn Face| face.draw(&[c], Style::default()).map(|g| g.cells());
        assert_eq!(f.advance(c), drawn(&f), "{c:?}");
        assert_eq!(builtins.advance(c), drawn(&*builtins), "{c:?}");
    }
}

const KA: char = '\u{915}';
const AA: char = '\u{93e}';
const I: char = '\u{93f}';

// ka as a font draws it alone: the headline, the stem and the bowl,
// its ink in the 5 columns at the cell's left
const KA_ROWS: [&str; 13] = [
    "........", "........", "........", "#####...", "...#....", "...#....", ".#.#....", ".#.#....",
    ".#.#....", ".#.#....", "...#....", "...#....", "...#....",
];

// the vowel sign aa as a font draws it alone, centred in its cell: a
// piece of the headline and a stem, 2 columns of ink
const AA_ROWS: [&str; 13] = [
    "........", "........", "........", "..##....", "...#....", "...#....", "...#....", "...#....",
    "...#....", "...#....", "...#....", "...#....", "...#....",
];

// #235: a spacing mark (General_Category Mc) stands beside its letter.
// Overstruck, the vowel sign aa lands on ka's stem; drawn through the
// fallback it stands after ka, its ink starting in the column after
// ka's last, and the two are centred in the cell
#[test]
fn a_spacing_mark_stands_after_its_letter() {
    let f = face_with(&[(KA, &KA_ROWS), (AA, &AA_ROWS)]);
    let both = f.draw(&[KA, AA], Style::default()).unwrap();
    assert_eq!((both.width(), both.cells()), (8, Width::Narrow));
    let want = [
        "........", "........", "........", "#######.", "...#..#.", "...#..#.", ".#.#..#.",
        ".#.#..#.", ".#.#..#.", ".#.#..#.", "...#..#.", "...#..#.", "...#..#.", "........",
        "........", "........",
    ];
    assert_eq!(picture(&both), want);
}

// ADR-1203 and ADR-1302 D14, best effort for a bitmap font: in a
// cluster of two cells, ka takes its first cell and the vowel sign
// aa's own glyph its second; the vowel sign i, whose body stands before
// its letter, takes the first cell and ka the second. In one cell they
// still stand side by side
#[test]
fn a_spacing_mark_takes_the_second_cell_of_a_two_cell_cluster() {
    let i_rows: [&str; 13] = [
        "........", "........", "........", "...##...", "...#....", "...#....", "...#....",
        "...#....", "...#....", "...#....", "...#....", "...#....", "...#....",
    ];
    let f = face_with(&[(KA, &KA_ROWS), (AA, &AA_ROWS), (I, &i_rows)]);
    let ka = picture(&f.draw(&[KA], Style::default()).unwrap());
    let aa = picture(&f.draw(&[AA], Style::default()).unwrap());
    let i = picture(&f.draw(&[I], Style::default()).unwrap());
    let halves = |g: &Glyph| -> (Vec<String>, Vec<String>) {
        let rows = picture(g);
        (
            rows.iter().map(|r| r[..8].to_owned()).collect(),
            rows.iter().map(|r| r[8..].to_owned()).collect(),
        )
    };
    let both = f.draw_cells(&[KA, AA], Style::default(), 2).unwrap();
    assert_eq!((both.width(), both.cells()), (16, Width::Wide));
    assert_eq!(halves(&both), (ka.clone(), aa));
    let both = f.draw_cells(&[KA, I], Style::default(), 2).unwrap();
    assert_eq!(halves(&both), (i, ka));
    let one = f.draw_cells(&[KA, AA], Style::default(), 1).unwrap();
    assert_eq!(one.cells(), Width::Narrow);
}

// ADR-1203, best effort for a bitmap font: a conjunct the font has no
// glyph for shows as its pieces. In ka, virama, ssa with the vowel
// sign e, a cluster of two cells, ka with the virama takes the first
// cell and ssa with the vowel sign e over it the second, where ssa and
// e were left out
#[test]
fn a_conjunct_shows_as_its_pieces_in_a_bitmap_font() {
    const SSA: char = '\u{937}';
    const VIRAMA: char = '\u{94d}';
    const E: char = '\u{947}';
    let ssa_rows: [&str; 13] = [
        "........", "........", "........", "######..", "#....#..", "#....#..", "#.####..",
        "#....#..", "#....#..", "#....#..", "#....#..", "#....#..", "#....#..",
    ];
    let virama_rows: [&str; 16] = [
        "........", "........", "........", "........", "........", "........", "........",
        "........", "........", "........", "........", "........", "........", "....#...",
        ".....#..", "........",
    ];
    let e_rows: [&str; 3] = ["..###...", "....#...", "........"];
    let f = face_with(&[
        (KA, &KA_ROWS),
        (SSA, &ssa_rows),
        (VIRAMA, &virama_rows),
        (E, &e_rows),
    ]);
    let both = f
        .draw_cells(&[KA, VIRAMA, SSA, E], Style::default(), 2)
        .unwrap();
    assert_eq!(both.width(), 16);
    let rows = picture(&both);
    let right: Vec<String> = rows.iter().map(|r| r[8..].to_owned()).collect();
    let left: Vec<String> = rows.iter().map(|r| r[..8].to_owned()).collect();
    assert_eq!(&right[3..13], &ssa_rows[3..13], "ssa in the second cell");
    assert_eq!(
        &right[..2],
        ["..###...", "....#..."],
        "the vowel sign e over ssa"
    );
    assert_eq!(
        &left[13..15],
        ["....#...", ".....#.."],
        "the virama under ka"
    );
    assert!(left[3].starts_with("#####"), "ka in the first cell");
}

// ADR-1203, best effort for a bitmap font: the vowel sign i, whose body
// stands before its letter, stands before the whole conjunct. In ka,
// virama, ssa and i across two cells it takes the first piece, then ka
// with the virama, then ssa, where it stood beside ssa
#[test]
fn a_pre_base_vowel_sign_stands_before_the_whole_conjunct() {
    const SSA: char = '\u{937}';
    const VIRAMA: char = '\u{94d}';
    let ssa_rows: [&str; 13] = [
        "........", "........", "........", "######..", "#....#..", "#....#..", "#.####..",
        "#....#..", "#....#..", "#....#..", "#....#..", "#....#..", "#....#..",
    ];
    let i_rows: [&str; 13] = [
        "........", "........", "........", "...##...", "...#....", "...#....", "...#....",
        "...#....", "...#....", "...#....", "...#....", "...#....", "...#....",
    ];
    let f = face_with(&[(KA, &KA_ROWS), (SSA, &ssa_rows), (I, &i_rows)]);
    let i = picture(&f.draw(&[I], Style::default()).unwrap());
    let ssa = picture(&f.draw(&[SSA], Style::default()).unwrap());
    let all = f
        .draw_cells(&[KA, VIRAMA, SSA, I], Style::default(), 2)
        .unwrap();
    let rows = picture(&all);
    let w = rows[0].len();
    let cols =
        |a: usize, b: usize| -> Vec<String> { rows.iter().map(|r| r[a..b].to_owned()).collect() };
    assert_eq!(cols(0, 8), i, "the vowel sign i first");
    assert!(cols(8, w - 8)[3].contains("#####"), "ka between");
    assert_eq!(cols(w - 8, w), ssa, "ssa last, alone");
}

// #235: a spacing mark whose body stands before its letter, as the
// vowel sign i does (Indic_Positional_Category Left), stands before it
#[test]
fn a_pre_base_spacing_mark_stands_before_its_letter() {
    let i_rows: [&str; 13] = [
        "........", "........", "........", "...##...", "...#....", "...#....", "...#....",
        "...#....", "...#....", "...#....", "...#....", "...#....", "...#....",
    ];
    let f = face_with(&[(KA, &KA_ROWS), (I, &i_rows)]);
    let both = f.draw(&[KA, I], Style::default()).unwrap();
    let want = [
        "........", "........", "........", "#######.", "#....#..", "#....#..", "#..#.#..",
        "#..#.#..", "#..#.#..", "#..#.#..", "#....#..", "#....#..", "#....#..", "........",
        "........", "........",
    ];
    assert_eq!(picture(&both), want);
}

/// The rows of `g`'s ink box, as `#` and `.`.
fn boxed_picture(g: &Glyph) -> Vec<String> {
    let ink = g.ink().unwrap();
    ink.pixels()
        .chunks_exact(ink.width() as usize)
        .map(|r| r.iter().map(|&p| if p > 0 { '#' } else { '.' }).collect())
        .collect()
}

// covers: text.overhang
// #235, ADR-1302 D14: a bitmap letter and its spacing marks that need
// at most 2 pixels more than the letter's cells keep their size, so no
// ink is cut: their 10 columns are centred on the 8-pixel cell and
// reach 1 pixel into the cell on each side. The letter's headline
// starts in the cell before, and the vowel sign's stem stands in the
// cell after, a blank column inside the cell between it and the
// letter's stem. The cluster stays one bit
#[test]
fn a_letter_and_spacing_marks_a_little_wider_than_the_cells_keep_their_size() {
    let wide_ka: [&str; 13] = [
        "........", "........", "........", "########", "......#.", "......#.", ".####.#.",
        "#....##.", "#....##.", ".####.#.", "......#.", "......#.", "......#.",
    ];
    let f = face_with(&[(KA, &wide_ka), (AA, &AA_ROWS)]);
    let both = Font::new(f)
        .glyph(&[KA, AA], Width::Narrow, Style::default())
        .unwrap();
    assert_eq!((both.width(), both.cells()), (8, Width::Narrow));
    let ink = both.ink().unwrap();
    assert_eq!((ink.left(), ink.width()), (-1, 10));
    assert!(ink.pixels().iter().all(|&p| p == 0 || p == 255));
    let rows = boxed_picture(&both);
    assert_eq!(rows[3], "##########");
    for row in &rows[4..13] {
        assert_eq!(&row[6..], "#..#", "{rows:?}");
    }
}

// covers: text.overhang
// ADR-1302 D14: a bitmap letter and its spacing marks wider than the
// cell and 2 pixels more are squeezed by OR pooling to the cell and 2
// pixels, centred: ka with the vowel sign aa twice takes 12 columns of
// ink, squeezed to 10 in an 8-pixel cell, one bit. The glyph
// path squeezes the same run of ink to the same pixels, as one piece
// of code squeezes both
#[test]
fn a_letter_and_spacing_marks_much_wider_than_the_cells_are_pooled() {
    let wide_ka: [&str; 13] = [
        "........", "........", "........", "########", "......#.", "......#.", ".####.#.",
        "#....##.", "#....##.", ".####.#.", "......#.", "......#.", "......#.",
    ];
    let f = face_with(&[(KA, &wide_ka), (AA, &AA_ROWS)]);
    let run = f.draw(&[KA, AA, AA], Style::default()).unwrap();
    let both = Font::new(f)
        .glyph(&[KA, AA, AA], Width::Narrow, Style::default())
        .unwrap();
    let ink = both.ink().unwrap();
    assert!(run.width() > 10, "the run is {} wide", run.width());
    assert_eq!((ink.left(), ink.width()), (-1, 10));
    assert!(
        both.pixels()
            .iter()
            .chain(ink.pixels())
            .all(|&p| p == 0 || p == 255)
    );
    assert_eq!(Some(both), run.fit(8, Width::Narrow));
}

// ADR-1302 D14: an outline letter and its spacing marks wider than the
// cells scale sideways together to fill them, each pixel taking the
// coverage of what lies under it. The vowel sign's stem stands in the last
// column, which takes eight tenths of the stem's column, 255 * 8 / 10
// rounded down, and no ink past the cell
#[test]
fn an_outline_letter_and_spacing_marks_scale_by_coverage() {
    let wide_ka: [&str; 13] = [
        "........", "........", "........", "########", "......#.", "......#.", ".####.#.",
        "#....##.", "#....##.", ".####.#.", "......#.", "......#.", "......#.",
    ];
    let mut s = StrikeBuilder::new(PixelFormat::R8, CELL, Style::default());
    // one pixel of partial coverage makes the letter an outline glyph
    let mut gray = drawn(CELL, &wide_ka);
    gray[0] = 9;
    let g = s.glyph(Width::Narrow, gray);
    s.map(KA, g);
    let a = s.glyph(Width::Narrow, drawn(CELL, &AA_ROWS));
    s.map(AA, a);
    let set = Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap());
    let generated = Shared::default();
    let runs = vec![(u32::from(KA), 1), (u32::from(AA), 1)];
    add(&mut lock(&generated), CELL, set, runs, 1);
    let both = Font::new(face(&generated))
        .glyph(&[KA, AA], Width::Narrow, Style::default())
        .unwrap();
    assert!(both.ink().is_none());
    assert!(
        (4..13).all(|y| both.pixel(7, y).unwrap()[0] == 204),
        "{:?}",
        picture(&both)
    );
}

// ADR-1302 D14: with no glyph in the store, the console draws ka
// with aa (का) from the built-in GNU Unifont, which draws both 16
// pixels wide while the terminal gives the cluster one 8-pixel cell.
// The pair is squeezed into the cell, two columns into one, so the
// vowel sign's stem, in column 14 of Unifont's 16, stands in the
// cell's last column on rows 4 to 12, and ka's own stem, in column 8,
// in column 4 left of it
#[test]
fn ka_with_aa_from_the_built_in_font_keeps_the_stem_in_one_cell() {
    let font = Font::new(face(&Shared::default()));
    let both = font
        .glyph(&[KA, AA], Width::Narrow, Style::default())
        .unwrap();
    assert_eq!((both.width(), both.cells()), (8, Width::Narrow));
    let ink = |x: u32, y: u32| both.pixel(x, y).unwrap()[0] > 0;
    assert!((4..13).all(|y| ink(7, y)), "{:?}", picture(&both));
    assert!((4..13).all(|y| ink(4, y)), "{:?}", picture(&both));
    assert!((0..8).all(|x| ink(x, 3)), "{:?}", picture(&both));
}

/// The vowel sign i drawn in the middle of its cell, columns 4 and 5,
/// away from a letter in columns 0 to 2.
const I_MID_ROWS: [&str; 13] = [
    "........", "........", "........", "....##..", "....#...", "....#...", "....#...", "....#...",
    "....#...", "....#...", "....#...", "....#...", "....#...",
];

// a narrow letter, its ink in columns 0 to 2
const NARROW_ROWS: [&str; 13] = [
    "........", "........", "........", "###.....", ".#......", ".#......", ".#......", ".#......",
    ".#......", ".#......", ".#......", ".#......", ".#......",
];

// #235: a spacing mark whose font draws it clear of the letter but on
// the wrong side, or in the middle of its box, still stands on its own
// side: the vowel sign i, drawn after the letter's ink, goes before it
#[test]
fn a_pre_base_mark_drawn_after_its_letter_moves_before_it() {
    let f = face_with(&[(KA, &NARROW_ROWS), (I, &I_MID_ROWS)]);
    let both = f.draw(&[KA, I], Style::default()).unwrap();
    let want = [
        "........", "........", "........", ".#####..", ".#..#...", ".#..#...", ".#..#...",
        ".#..#...", ".#..#...", ".#..#...", ".#..#...", ".#..#...", ".#..#...", "........",
        "........", "........",
    ];
    assert_eq!(picture(&both), want);
}

// #235: and the vowel sign aa, drawn at the left of its box, before a
// letter at the right of its own, goes after it
#[test]
fn a_mark_drawn_before_its_letter_moves_after_it() {
    let aa_left: [&str; 13] = [
        "........", "........", "........", "##......", ".#......", ".#......", ".#......",
        ".#......", ".#......", ".#......", ".#......", ".#......", ".#......",
    ];
    let ka_right: [&str; 13] = [
        "........", "........", "........", ".....###", "......#.", "......#.", "......#.",
        "......#.", "......#.", "......#.", "......#.", "......#.", "......#.",
    ];
    let f = face_with(&[(KA, &ka_right), (AA, &aa_left)]);
    let both = f.draw(&[KA, AA], Style::default()).unwrap();
    let want = [
        "........", "........", "........", ".#####..", "..#..#..", "..#..#..", "..#..#..",
        "..#..#..", "..#..#..", "..#..#..", "..#..#..", "..#..#..", "..#..#..", "........",
        "........", "........",
    ];
    assert_eq!(picture(&both), want);
}

/// How many clusters of a letter in `letters` and a sign in `signs`
/// the fallback draws as the plain overstrike of their Unifont glyphs,
/// a two-part sign as its canonical parts; it panics on any other.
fn overstruck_in_unifont(sets: &[(std::ops::RangeInclusive<u32>, &[u32])]) -> usize {
    let generated = Shared::default();
    let f = face(&generated);
    let unifont = Unifont::new(16);
    let regular = Style::default();
    let mut drawn = 0;
    for (letters, signs) in sets {
        for letter in letters
            .clone()
            .filter_map(char::from_u32)
            .filter(|&c| unifont.has_glyph(c))
        {
            for sign in signs.iter().filter_map(|&c| char::from_u32(c)) {
                let mut parts = Vec::new();
                decompose(sign, &mut parts);
                let mut over = unifont.draw(&[letter], regular).unwrap();
                for part in parts {
                    let glyph = unifont.draw(&[part], regular).unwrap();
                    over = overstrike(&over, &[glyph]).unwrap();
                }
                let both = f.draw(&[letter, sign], regular).unwrap();
                let at = format!("U+{:04X} U+{:04X}", u32::from(letter), u32::from(sign));
                assert_eq!(both, over, "{at}");
                assert_eq!(both.cells(), Width::Wide, "{at}");
                drawn += 1;
            }
        }
    }
    drawn
}

// #235: GNU Unifont draws each Devanagari, Bengali, Tamil and
// Malayalam vowel sign in a box as wide as its letter's, its ink
// reaching the box's edge on its own side, so laid on the letter it
// lands beside it. The fallback keeps that placement for every
// consonant, those whose headline has a gap, such as tha, dha, bha and
// ha, among them, and for every spacing mark of the four scripts, the
// stemless loops of Tamil's e and ai and Malayalam's e among them, a
// two-part sign as its canonical parts
#[test]
fn a_spacing_mark_the_font_draws_beside_its_letter_stays_there() {
    let devanagari: &[u32] = &[
        0x903, 0x93b, 0x93e, 0x93f, 0x940, 0x949, 0x94a, 0x94b, 0x94c, 0x94e, 0x94f,
    ];
    let bengali: &[u32] = &[
        0x982, 0x983, 0x9be, 0x9bf, 0x9c0, 0x9c7, 0x9c8, 0x9cb, 0x9cc, 0x9d7,
    ];
    let tamil: &[u32] = &[
        0xbbe, 0xbbf, 0xbc1, 0xbc2, 0xbc6, 0xbc7, 0xbc8, 0xbca, 0xbcb, 0xbcc, 0xbd7,
    ];
    let malayalam: &[u32] = &[
        0xd02, 0xd03, 0xd3e, 0xd3f, 0xd40, 0xd46, 0xd47, 0xd48, 0xd4a, 0xd4b, 0xd4c, 0xd57,
    ];
    let drawn = overstruck_in_unifont(&[
        (0x915..=0x939, devanagari),
        (0x995..=0x9b9, bengali),
        (0xb95..=0xbb9, tamil),
        (0xd15..=0xd39, malayalam),
    ]);
    // each range's 37 codepoints, unifont drawing even the unassigned
    assert_eq!(drawn, 37 * 11 + 37 * 10 + 37 * 11 + 37 * 12);
}

// #235, ADR-1302 D14: Unifont draws Myanmar's medial ra as a bracket
// round its consonant, over and under it and on its left. A mark whose
// ink wraps its letter's is the font's own placement, so medial ra on
// every consonant draws as the plain overstrike
#[test]
fn a_spacing_mark_the_font_draws_round_its_letter_stays_there() {
    let drawn = overstruck_in_unifont(&[(0x1000..=0x1020, &[0x103c])]);
    assert_eq!(drawn, 33);
}

// #235, ADR-1302 D14: a mark wraps its letter's ink only when it passes
// it on the mark's own side. Unifont's Myanmar tall aa (U+102B) and
// medial ya (U+103B) span their consonant's height but sit on the wrong
// side of it, so on every consonant they stand beside it instead of
// overstriking it
#[test]
fn a_mark_spanning_its_letter_on_the_wrong_side_stands_beside_it() {
    let generated = Shared::default();
    let f = face(&generated);
    let unifont = Unifont::new(16);
    let regular = Style::default();
    let mut checked = 0;
    for letter in (0x1000..=0x1020).filter_map(char::from_u32) {
        for sign in [0x102b, 0x103b].into_iter().filter_map(char::from_u32) {
            let alone = unifont.draw(&[letter], regular).unwrap();
            let mark = unifont.draw(&[sign], regular).unwrap();
            let over = overstrike(&alone, &[mark]).unwrap();
            let both = f.draw(&[letter, sign], regular).unwrap();
            let at = format!("U+{:04X} U+{:04X}", u32::from(letter), u32::from(sign));
            assert_ne!(both, over, "{at} is the plain overstrike");
            checked += 1;
        }
    }
    assert_eq!(checked, 33 * 2);
}

/// A face whose store holds `c` as a color glyph one cell wide, every
/// pixel opaque red, and `wide` as a mask two cells wide, every pixel
/// inked.
fn color_and_wide(c: char, wide: char) -> DeferredFace {
    let mut color = StrikeBuilder::new(PixelFormat::Rgba, CELL, Style::default());
    let red = [255u8, 0, 0, 255].repeat((CELL.width * CELL.height) as usize);
    let g = color.glyph(Width::Narrow, red);
    color.map(c, g);
    let mut mask = StrikeBuilder::new(PixelFormat::R8, CELL, Style::default());
    let g = mask.glyph(
        Width::Wide,
        vec![255; (CELL.width * 2 * CELL.height) as usize],
    );
    mask.map(wide, g);
    let bytes = SetBuilder::new("t")
        .strike(color)
        .strike(mask)
        .write()
        .unwrap();
    let set = Arc::new(Set::from_bytes(bytes).unwrap());
    let generated = Shared::default();
    let runs = vec![(u32::from(c), 1), (u32::from(wide), 1)];
    add(&mut lock(&generated), CELL, set, runs, 1);
    face(&generated)
}

// covers: text.overhang
// ADR-1302 D14, step 2 of the fallback order: ❤ (U+2764) presents as
// text by default (Emoji_Presentation=No) and takes one cell, so the
// built-in font's text glyph draws it before the font set's color
// glyph, which would have to draw in one cell. The text glyph is
// GNU Unifont's heart, 16 pixels wide, squeezed 2:1 into the cell
#[test]
fn a_text_glyph_comes_before_a_color_glyph_in_one_cell() {
    let heart = '\u{2764}';
    let font = Font::new(color_and_wide(heart, 'A'));
    let drawn = font
        .glyph(&[heart], Width::Narrow, Style::default())
        .unwrap();
    assert_eq!(drawn.format(), Format::Mask);
    let unifont = Font::new(Unifont::new(16))
        .glyph(&[heart], Width::Narrow, Style::default())
        .unwrap();
    assert_eq!(drawn, unifont);
    // an emoji that presents as emoji by default, drawn in one cell as
    // wcwidth gives it, keeps the font set's color glyph
    let grin = '\u{1f600}';
    let font = Font::new(color_and_wide(grin, 'A'));
    let drawn = font
        .glyph(&[grin], Width::Narrow, Style::default())
        .unwrap();
    assert_eq!(drawn.format(), Format::Rgba);
}

// covers: text.overhang
// ADR-1302 D14, step 3 of the fallback order: a built-in glyph that
// fits the cell comes before a squeeze of the font set's own glyph
// wider than its cells. The set's A is two cells wide; the built-in
// font's A, 8 pixels wide, draws instead
#[test]
fn a_built_in_glyph_that_fits_comes_before_a_squeeze() {
    let font = Font::new(color_and_wide('\u{2764}', 'A'));
    let drawn = font.glyph(&['A'], Width::Narrow, Style::default()).unwrap();
    let unifont = Font::new(Unifont::new(16))
        .glyph(&['A'], Width::Narrow, Style::default())
        .unwrap();
    assert_eq!(drawn, unifont);
}

// #235, ADR-1302 D14: the font has placed a mark only in a box as wide
// as its letter's. Unifont's vowel sign aa, 16 pixels wide, on a
// frit's letter 8 pixels wide, stands after the letter instead of being
// laid on it across two cells. The two take 9 columns, a pixel more
// than the cell, so they keep their size, and the odd column, the top
// stroke's last, goes past the cell's right edge
#[test]
fn a_mark_in_a_box_wider_than_its_letters_stands_beside_it() {
    let f = face_with(&[(KA, &KA_ROWS)]);
    let sign = Unifont::new(16).draw(&[AA], Style::default()).unwrap();
    assert_eq!(sign.width(), 16, "unifont's aa is two cells");
    let both = Font::new(f)
        .glyph(&[KA, AA], Width::Narrow, Style::default())
        .unwrap();
    assert_eq!((both.width(), both.cells()), (8, Width::Narrow));
    let ink = both.ink().unwrap();
    assert_eq!((ink.left(), ink.width()), (0, 9));
    // the vowel sign's stem ends in the cell's last column
    assert!(
        (4..13).all(|y| both.pixel(7, y).unwrap()[0] > 0),
        "{:?}",
        picture(&both)
    );
}

// a cluster whose first character neither the store nor the built-in
// font holds still draws its own glyph through the font, which asks by
// that character first
#[test]
fn a_cluster_draws_though_no_font_holds_its_first_character() {
    let generated = Shared::default();
    let lead = '\u{10fffd}';
    let cluster = [lead, '\u{301}'];
    let f = face(&generated);
    assert!(!f.has_glyph(lead));
    add(
        &mut lock(&generated),
        CELL,
        with_clusters(&[], &[(&cluster, 7)]),
        vec![],
        1,
    );
    assert!(f.has_glyph(lead));
    assert!(!f.has_glyph('\u{10fffc}'));
    let font = Font::new(face(&generated));
    let drawn = font
        .glyph(&cluster, Width::Narrow, Style::default())
        .unwrap();
    assert!(all(&drawn, 7));
}

/// U+10FFFD, which the built-in font lacks, and a skin tone modifier
/// after it: a cluster a set holds while it does not hold the base
/// alone.
const TONED: [char; 2] = ['\u{10fffd}', '\u{1f3fb}'];

/// A terminal of four cells by one whose first cell shows U+10FFFD
/// alone, and a store whose only set holds [`TONED`]: the face says it
/// has U+10FFFD, through the cluster, yet draws nothing for it alone,
/// so the font draws the built-in font's U+25A1 for it.
fn lone_base_of_a_held_cluster() -> (Shared, vtium_term::Terminal) {
    let generated = Shared::default();
    add(
        &mut lock(&generated),
        CELL,
        with_clusters(&[], &[(&TONED, 7)]),
        vec![],
        1,
    );
    let f = face(&generated);
    assert!(f.has_glyph(TONED[0]));
    assert!(f.draw(&TONED[..1], Style::default()).is_none());
    let mut term = vtium_term::Terminal::new(4, 1, 0);
    assert_eq!(term.input("\u{10fffd}".as_bytes()), 4);
    (generated, term)
}

/// Adds to `generated` a set that holds a solid U+25A1, as the helper
/// does once a later set brings one.
fn bring_u25a1(generated: &Shared) {
    add(
        &mut lock(generated),
        CELL,
        solid(CELL, &['\u{25a1}']),
        vec![(0x25a1, 1)],
        1,
    );
}

// vtium/vtium#320: the cell that shows U+10FFFD alone draws the missing
// glyph though the face says it has U+10FFFD. A later set that brings
// U+25A1 replaces that drawing on the frame after it arrives, as a
// renderer made after the arrival draws it.
#[test]
fn a_later_u25a1_redraws_the_lone_base_of_a_held_cluster() {
    use vtium_render::{Canvas, Config as RenderConfig, DrawState, Renderer};
    let (generated, mut term) = lone_base_of_a_held_cluster();
    let (w, h) = (CELL.width * 4, CELL.height);
    let state = DrawState::default();
    let mut r = Renderer::new(Font::new(face(&generated)), w, h, RenderConfig::default());
    let mut canvas = Canvas::new(w, h, 0);
    r.draw(
        &term.screen().frame(term.palette(), vtium_term::Age::NEVER),
        &mut canvas,
        0,
        &state,
    );
    let before = canvas.clone();
    let since = term.screen_mut().checkpoint();
    bring_u25a1(&generated);
    r.glyphs_changed(&['\u{25a1}']);
    assert!(r.redraws_missing(), "the arrival owes no frame");
    r.draw(
        &term.screen().frame(term.palette(), since),
        &mut canvas,
        1,
        &state,
    );
    let mut fresh = Canvas::new(w, h, 0);
    Renderer::new(Font::new(face(&generated)), w, h, RenderConfig::default()).draw(
        &term.screen().frame(term.palette(), vtium_term::Age::NEVER),
        &mut fresh,
        0,
        &state,
    );
    assert!(before != fresh, "the set's U+25A1 moves no pixel");
    assert!(
        canvas == fresh,
        "U+10FFFD still shows the built-in U+25A1 drawn before the set arrived"
    );
}

// vtium/vtium#320 on the GPU path: the frame after the arrival uploads
// the lone U+10FFFD's new drawing
#[cfg(feature = "gpu")]
#[test]
fn on_the_gpu_path_a_later_u25a1_redraws_the_lone_base_of_a_held_cluster() {
    use vtium_render::gpu::{Call, Config as GpuConfig, Gl, Pipeline, Size, StandIn};
    use vtium_render::{Config as RenderConfig, DrawState, Renderer};
    let (generated, mut term) = lone_base_of_a_held_cluster();
    let display = Size::new(CELL.width * 4, CELL.height);
    let mut gl = StandIn::new();
    let mut pipeline = Pipeline::new(&mut gl, display, GpuConfig::default()).unwrap();
    let buffer = gl.import_buffer(&display).unwrap();
    let mut r = Renderer::new(
        Font::new(face(&generated)),
        display.width,
        display.height,
        RenderConfig::default(),
    );
    // the textures each frame fills: the glyphs it draws anew
    let mut frame = |r: &mut Renderer<DeferredFace>, term: &vtium_term::Terminal, since, age| {
        gl.clear_calls();
        let frame = term.screen().frame(term.palette(), since);
        r.draw_gpu(
            &mut gl,
            &mut pipeline,
            &frame,
            &buffer,
            age,
            &DrawState::default(),
            &[],
        )
        .unwrap();
        gl.calls()
            .iter()
            .filter(|c| matches!(c, Call::FillTexture(_)))
            .count()
    };
    frame(&mut r, &term, vtium_term::Age::NEVER, 0);
    let since = term.screen_mut().checkpoint();
    bring_u25a1(&generated);
    r.glyphs_changed(&['\u{25a1}']);
    assert_eq!(
        frame(&mut r, &term, since, 1),
        1,
        "U+10FFFD drawn from the set"
    );
}

// ADR-1200 D19: compaction keys a cluster as the store does, drops the
// one least recently shown and writes the one shown again
#[test]
fn compaction_keeps_the_clusters_shown_and_drops_the_rest() {
    let generated = Shared::default();
    let grave = ['e', '\u{300}'];
    add(
        &mut lock(&generated),
        CELL,
        with_clusters(&['e'], &[(&ACUTE, 7), (&grave, 9)]),
        vec![(0x65, 1)],
        // more than the set written again takes, so one pass frees it
        1 << 20,
    );
    let shown = Shown {
        cluster_width: Default::default(),
        doubled: None,
        variant: Variant::default(),
        chars: vec!['e'],
        clusters: vec![ACUTE.to_vec()],
    };
    lock(&generated).touch(AT, &shown);
    assert_eq!(
        lock(&generated).make_room(1),
        vec![(normal(AT, Variant::default()), vec![grave.to_vec()])]
    );
    let f = face(&generated);
    assert!(all(&f.draw(&ACUTE, Style::default()).unwrap(), 7));
    assert!(!lock(&generated).held(AT, Variant::default(), &grave));
    // a frame of the held cluster and a new one adds the new one alone
    let fresh = lock(&generated)
        .fresh(
            (AT, Variant::default()),
            with_clusters(&[], &[(&ACUTE, 3), (&grave, 9)]),
            &[],
            100,
        )
        .unwrap();
    assert_eq!(fresh.texts().cloned().collect::<Vec<_>>(), [grave.to_vec()]);
}

#[test]
fn glyphs_at_another_cell_are_not_drawn_and_retain_drops_them() {
    let generated = Shared::default();
    let other = Cell {
        width: 16,
        height: 32,
    };
    add(
        &mut lock(&generated),
        other,
        solid(other, &['A']),
        vec![(0x41, 1)],
        1,
    );
    let f = face(&generated);
    assert_eq!(
        f.draw(&['A'], Style::default()),
        Unifont::new(16).draw(&['A'], Style::default())
    );
    assert!(lock(&generated).holds(SpacedCell::plain(other)));
    lock(&generated).retain(&[AT]);
    assert!(!lock(&generated).holds(SpacedCell::plain(other)));
}

// issue #61: a line of double width and a pair of double-height lines
// ask for their characters and clusters at their size, each in its
// variant, with both lines of the pair at one size; a line of the
// normal size and a superscript ask for none at a double size
#[test]
fn a_line_of_double_size_asks_for_its_characters_at_that_size() {
    let mut t = vtium_term::Terminal::new(10, 4, 0);
    t.input(
        "\x1b#6ab\x1b[1mc\r\n\x1b[0m\x1b#3de\r\n\x1b#4fe\u{301}\x1b[73mx\r\n\x1b[0mgh".as_bytes(),
    );
    let frame = t.screen().frame(t.palette(), vtium_term::Age::NEVER);
    let mut all = vec![Shown::default()];
    read_doubled(&frame, &mut all);
    let at = |variant: Variant, doubled: Doubled| {
        all.iter()
            .find(|s| s.variant == variant && s.doubled == Some(doubled))
            .map(|s| s.chars.clone())
    };
    let bold = Variant::from(Style {
        bold: true,
        italic: false,
    });
    assert_eq!(at(Variant::default(), Doubled::Width), Some(vec!['a', 'b']));
    assert_eq!(at(bold, Doubled::Width), Some(vec!['c']));
    assert_eq!(
        at(Variant::default(), Doubled::Height),
        Some(vec!['d', 'e', 'f', 'e', '\u{301}'])
    );
    let clusters = |doubled: Doubled| {
        all.iter()
            .filter(|s| s.doubled == Some(doubled))
            .flat_map(|s| s.clusters.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(clusters(Doubled::Height), [vec!['e', '\u{301}']]);
    assert_eq!(clusters(Doubled::Width), Vec::<Text>::new());
    assert!(
        all.iter()
            .filter(|s| s.doubled.is_some())
            .all(|s| s.variant.script == Script::Baseline),
        "{all:?}"
    );
    assert!(
        !all.iter()
            .flat_map(|s| &s.chars)
            .any(|c| matches!(c, 'g' | 'h' | 'x'))
    );
    assert_eq!(all[0], Shown::default(), "the normal size is read apart");
}

// a set at a double size is held apart from the normal size: the normal
// lookups do not find it, and a store that makes room says which double
// size the texts it drops were held at
#[test]
fn the_store_holds_a_double_size_apart() {
    let generated: Shared = Arc::default();
    let tall = Doubled::Height.cell(CELL).unwrap();
    let set = solid(tall, &['A']);
    let fresh = lock(&generated)
        .fresh_doubled(
            (AT, Variant::default(), Doubled::Height),
            set,
            &[(0x41, 1)],
            10,
        )
        .unwrap();
    lock(&generated).add(fresh);
    let f = face(&generated);
    assert!(!lock(&generated).held(AT, Variant::default(), &['A']));
    assert_eq!(f.doubled(&['A'], Variant::default(), Doubled::Width), None);
    let g = f
        .doubled(&['A'], Variant::default(), Doubled::Height)
        .unwrap();
    assert_eq!((g.width(), g.height()), (tall.width, tall.height));
    assert_eq!(
        f.doubled(&['A', '\u{301}'], Variant::default(), Doubled::Height),
        None
    );
    assert_eq!(
        lock(&generated).make_room(1),
        vec![(
            Held {
                at: AT,
                variant: Variant::default(),
                doubled: Some(Doubled::Height),
            },
            texts(&['A'])
        )]
    );
}

// issue #61: the face gives a cluster the helper drew at a double size,
// as it gives a character, from the set held at that size alone
// covers: text.line-size
#[test]
fn the_face_gives_a_cluster_drawn_at_a_double_size() {
    let generated: Shared = Arc::default();
    let tall = Doubled::Height.cell(CELL).unwrap();
    let mut s = StrikeBuilder::new(PixelFormat::R8, tall, Style::default());
    let g = s.glyph(
        Width::Narrow,
        vec![255; (tall.width * tall.height) as usize],
    );
    let key = ['A', '\u{301}'];
    s.cluster(&key, g);
    let set = Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap());
    let fresh = lock(&generated)
        .fresh_doubled((AT, Variant::default(), Doubled::Height), set, &[], 10)
        .unwrap();
    lock(&generated).add(fresh);
    let f = face(&generated);
    let g = f
        .doubled(&key, Variant::default(), Doubled::Height)
        .unwrap();
    assert_eq!((g.width(), g.height()), (tall.width, tall.height));
    assert_eq!(f.doubled(&key, Variant::default(), Doubled::Width), None);
    assert!(!lock(&generated).held(AT, Variant::default(), &key));
}

// issue #61: a syllable on a double-height pair is asked for piece by
// piece at the pair's size as well as at the normal size, since the
// line draws its pieces from the helper's glyphs at that size
//
// References:
// - ADR-1203 D3: a syllable is asked for piece by piece.
#[cfg(feature = "bidi")]
#[test]
fn a_syllable_on_a_line_of_double_size_is_asked_for_at_that_size() {
    use vtium_font::syllable::Piece;
    let mut t = vtium_term::Terminal::new(8, 2, 0);
    t.input("\x1b#3ಕ್ರ\r\n\x1b#4ಕ್ರ".as_bytes());
    let frame = t.screen().frame(t.palette(), vtium_term::Age::NEVER);
    let mut all = vec![Shown::default()];
    read_shown(&frame, &mut all, false);
    settle(&mut all);
    let text = ['\u{c95}', '\u{ccd}', '\u{cb0}'];
    let tall = all
        .iter()
        .find(|s| s.doubled == Some(Doubled::Height))
        .unwrap();
    let normal = all.iter().find(|s| s.doubled.is_none()).unwrap();
    for start in [0, 1] {
        let mut key = Vec::new();
        Piece::new(start, 1, 2).unwrap().key(&text, &mut key);
        assert!(tall.clusters.contains(&key), "{key:?} in {tall:?}");
        assert!(normal.clusters.contains(&key), "{key:?} in {normal:?}");
    }
    assert!(
        tall.clusters.contains(&text[..2].to_vec()),
        "ka with its virama"
    );
}

// issue #61: an Arabic word on a line of double width and on a
// double-height pair asks for its joined letters and its lam-alef
// ligature at the line's size, since the line draws them from the
// helper's glyphs at that size. In salam (seen, lam, alef, meem) seen
// joins the letter after it, lam joins both sides, alef joins only the
// letter before it, as a right-joining letter does, and lam with alef
// makes the ligature, with lam joining seen. Meem stands alone, so it
// is asked for as a character, not a key
//
// References:
// - ADR-1004 D6: the keys of joined letters and of the lam-alef
//   ligature.
#[cfg(feature = "bidi")]
#[test]
fn joined_letters_on_a_line_of_double_size_are_asked_for_at_that_size() {
    const ZWJ: char = '\u{200d}';
    let (seen, lam, alef) = ('\u{633}', '\u{644}', '\u{627}');
    let mut t = vtium_term::Terminal::new(10, 3, 0);
    t.input("\x1b#6سلام\r\n\x1b#3سلام\r\n\x1b#4سلام".as_bytes());
    let frame = t.screen().frame(t.palette(), vtium_term::Age::NEVER);
    let mut all = vec![Shown::default()];
    read_shown(&frame, &mut all, false);
    settle(&mut all);
    let keys = [
        vec![seen, ZWJ],
        vec![ZWJ, lam, ZWJ],
        vec![ZWJ, alef],
        vec![ZWJ, lam, alef],
    ];
    for doubled in [Doubled::Width, Doubled::Height] {
        let shown = all.iter().find(|s| s.doubled == Some(doubled)).unwrap();
        for key in &keys {
            assert!(shown.clusters.contains(key), "{key:?} in {shown:?}");
        }
    }
}

// A row of history above the screen, which the spare lines above the
// grid and the overscan draw, asks for its glyphs as a row of the
// screen does: salam scrolled off the screen asks for its joined
// letters and its lam-alef ligature, which no row of the screen uses,
// and so does a line of double width above the screen at its size
//
// References:
// - ADR-1310 D2 and D10: the rows above the screen the frame holds.
// - ADR-1004 D6: the keys of joined letters and of the lam-alef
//   ligature.
#[cfg(all(feature = "bidi", feature = "scroll-pan"))]
#[test]
fn a_row_of_history_above_the_screen_asks_for_its_glyphs() {
    const ZWJ: char = '\u{200d}';
    let (seen, lam, alef) = ('\u{633}', '\u{644}', '\u{627}');
    let mut t = vtium_term::Terminal::new(10, 2, 1000);
    t.screen_mut().set_scrollback_max(100);
    t.input("\x1b#6سلام\r\nسلام\r\nab\r\ncd".as_bytes());
    let palette = t.palette().clone();
    let reach = vtium_term::Reach {
        above: 2,
        ..vtium_term::Reach::default()
    };
    let frame = t
        .screen()
        .frame_reaching(&palette, vtium_term::Age::NEVER, reach);
    assert_eq!(frame.rows_above(), 2, "both lines of salam lie above");
    let mut all = vec![Shown::default()];
    read_shown(&frame, &mut all, false);
    settle(&mut all);
    let keys = [
        vec![seen, ZWJ],
        vec![ZWJ, lam, ZWJ],
        vec![ZWJ, alef],
        vec![ZWJ, lam, alef],
    ];
    for doubled in [None, Some(Doubled::Width)] {
        let shown = all.iter().find(|s| s.doubled == doubled).unwrap();
        for key in &keys {
            assert!(shown.clusters.contains(key), "{key:?} in {shown:?}");
        }
    }
}

// ADR-1203 D3: a row of Kannada asks the helper for each piece of the
// syllable ka, virama, ra, in the variant of its first cell, beside
// each cluster on its own; with the cursor on it, too, since the
// cursor only decides how it draws
#[cfg(feature = "bidi")]
#[test]
fn a_syllable_is_asked_for_piece_by_piece() {
    use vtium_font::syllable::Piece;
    for bytes in ["\x1b[1mಕ್ರ", "\x1b[1mಕ್ರ\x1b[1;2H"] {
        let mut t = vtium_term::Terminal::new(8, 1, 0);
        t.input(bytes.as_bytes());
        let frame = t.screen().frame(t.palette(), vtium_term::Age::NEVER);
        let mut all = vec![Shown::default()];
        read_shown(&frame, &mut all, false);
        settle(&mut all);
        let bold = all.iter().find(|s| s.variant.style.bold).unwrap();
        let text = ['\u{c95}', '\u{ccd}', '\u{cb0}'];
        for start in [0, 1] {
            let mut key = Vec::new();
            Piece::new(start, 1, 2).unwrap().key(&text, &mut key);
            assert!(
                bold.clusters.contains(&key),
                "{bytes:?}: {key:?} in {bold:?}"
            );
            assert!(
                !bold.chars.contains(key.last().unwrap()),
                "the mark is no character"
            );
            assert!(!bold.chars.contains(&'\u{1f}'), "nor the separator");
        }
        assert!(
            bold.clusters.contains(&text[..2].to_vec()),
            "ka with its virama"
        );
        assert!(bold.chars.contains(&'\u{cb0}'), "ra on its own");
    }
}

// ADR-1203 D3: only the console's syllable finder names a piece. A
// program's own cluster that ends with a piece's mark is ordinary text:
// rule GB9b of UAX #29 keeps two Arabic number signs, U+0600, and the
// mark of the first piece of two cells in one cluster, and the console
// asks the helper for it as a cluster and draws it from its characters
#[cfg(feature = "bidi")]
#[test]
fn a_programs_cluster_is_no_piece() {
    use vtium_font::syllable::{Piece, piece_of_chars};
    let mark = Piece::new(0, 1, 2).unwrap().mark();
    let cluster = ['\u{600}', '\u{600}', mark];
    let mut t = vtium_term::Terminal::new(8, 1, 0);
    t.input(cluster.iter().collect::<String>().as_bytes());
    let frame = t.screen().frame(t.palette(), vtium_term::Age::NEVER);
    let text: String = cluster.iter().collect();
    assert_eq!(
        frame.cell(0, 0).unwrap().glyph,
        vtium_term::Glyph::Cluster(&text),
        "one cluster"
    );
    let mut all = vec![Shown::default()];
    read_shown(&frame, &mut all, false);
    settle(&mut all);
    let asked: Vec<&Text> = all.iter().flat_map(|s| &s.clusters).collect();
    assert!(asked.contains(&&cluster.to_vec()), "{asked:?}");
    assert!(
        asked.iter().all(|k| piece_of_chars(k).is_none()),
        "no piece: {asked:?}"
    );
    let generated = Shared::default();
    let f = face(&generated);
    let drawn = f.draw_cells(&cluster, Style::default(), 1).unwrap();
    assert_eq!(
        Some(drawn),
        f.draw(&cluster[..2], Style::default()),
        "the number signs, drawn from their characters"
    );
}

// ADR-1203 D4: the console's face holds a syllable's piece once the
// helper's set brings it, and draws nothing for a piece it lacks, so
// the renderer draws the clusters on their own meanwhile
#[cfg(feature = "bidi")]
#[test]
fn a_piece_is_held_or_drawn_as_nothing() {
    use vtium_font::syllable::Piece;
    let text = ['\u{c95}', '\u{ccd}', '\u{cb0}'];
    let mut held = Vec::new();
    Piece::new(0, 1, 2).unwrap().key(&text, &mut held);
    let mut lacked = Vec::new();
    Piece::new(1, 1, 2).unwrap().key(&text, &mut lacked);
    let mut s = StrikeBuilder::new(PixelFormat::R8, CELL, Style::default());
    let g = s.glyph(Width::Narrow, vec![7; (CELL.width * CELL.height) as usize]);
    s.cluster(&held, g);
    let set = Arc::new(Set::from_bytes(SetBuilder::new("t").strike(s).write().unwrap()).unwrap());
    let generated = Shared::default();
    {
        let mut store = lock(&generated);
        let fresh = store.fresh((AT, Variant::default()), set, &[], 1).unwrap();
        store.add(fresh);
    }
    let f = face(&generated);
    assert!(f.holds(&held, Variant::default()));
    assert!(!f.holds(&lacked, Variant::default()));
    let bold = Variant {
        style: Style {
            bold: true,
            italic: false,
        },
        ..Variant::default()
    };
    assert!(!f.holds(&held, bold), "held in its own variant alone");
    let drawn = f.draw(&held, Style::default()).unwrap();
    assert!(drawn.pixels().iter().all(|&p| p == 7));
    assert!(f.draw(&lacked, Style::default()).is_none());
}
