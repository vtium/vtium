//! [`Font`]'s drawing of a cluster into its cells: the sprites, the boxing
//! of a glyph to its cells, the decoration lines a face with no metrics
//! gets, and the built-in unifont's scaling and missing glyph.

use vtium_font::{
    CELL_SIDE_MAX, Cell, Decorations, Drawn, Face, Font, Format, Glyph, Psf, SpritePolicy, Style,
    Width, sprite,
};

fn plain() -> Style {
    Style::default()
}

/// A 4-glyph 8x16 PSF2 font without a table, glyph i's rows all i + 1.
fn small_psf() -> Psf {
    let mut b = vec![0x72, 0xb5, 0x4a, 0x86];
    for v in [0u32, 32, 0, 4, 16, 16, 8] {
        b.extend(v.to_le_bytes());
    }
    for i in 1..=4u8 {
        b.extend([i; 16]);
    }
    Psf::parse(&b).expect("loads")
}

#[test]
fn an_empty_cluster_draws_nothing() {
    assert!(
        Font::new(small_psf())
            .glyph(&[], Width::Narrow, plain())
            .is_none()
    );
}

// a sprite fills the cells, its lines the underline's thickness
// covers: text.sprites
#[test]
fn a_sprite_character_fills_its_cells() {
    let mut psf = small_psf();
    psf.set_height(32);
    let font = Font::new(psf);
    let deco = font.decorations();
    assert_eq!(deco.underline_thickness, 2);
    for c in [
        '│',
        '█',
        '⣿',
        '\u{1fb00}',
        '\u{1cd00}',
        '\u{1fbd8}',
        '\u{1cea0}',
    ] {
        assert!(font.has_glyph(c), "{c}");
        for (width, w) in [(Width::Narrow, 16), (Width::Wide, 32)] {
            let g = font.glyph(&[c], width, plain()).expect("a sprite");
            let want = sprite::draw(c, w, 32, 2).map(|s| s.with_cells(width));
            assert_eq!(Some(g), want, "{c}");
        }
    }
    // a cluster on a sprite character the face lacks draws the sprite,
    // its mark dropped, and not U+25A1 (vtium/vtium#85)
    let g = font.glyph(&['│', '\u{301}'], Width::Narrow, plain());
    assert_eq!(g, sprite::draw('│', 16, 32, 2));
}

// a glyph narrower than its cells is centred in them; a wider one is
// squeezed into them (ADR-1302 D14), as the built-in Unifont's test shows
#[test]
fn a_glyph_is_boxed_to_its_cells() {
    let font = Font::new(small_psf());
    let narrow = font.face().render(1, plain()).expect("glyph 1");
    let wide = font.glyph(&['\u{1}'], Width::Wide, plain()).expect("drawn");
    assert_eq!((wide.width(), wide.height()), (16, 16));
    for (y, row) in wide.rows().enumerate() {
        assert_eq!(&row[4..12], narrow.rows().nth(y).expect("a row"));
        assert!(row[..4].iter().chain(&row[12..]).all(|&p| p == 0));
    }
}

#[test]
fn a_box_of_faces_is_a_face() {
    let font: Font<Box<dyn Face>> = Font::new(Box::new(small_psf()));
    assert_eq!(font.cell().width, 8);
    assert!(font.glyph(&['\u{2}'], Width::Narrow, plain()).is_some());
}

// a sixteenth of the cell thick, between 1 and a quarter of it
#[test]
fn decorations_for_a_face_without_metrics() {
    for (h, ul, thick, strike) in [
        (0, 0, 1, 0),
        (1, 0, 1, 0),
        (3, 2, 1, 1),
        (16, 15, 1, 8),
        (19, 18, 1, 9),
        (32, 30, 2, 16),
        (64, 60, 4, 32),
    ] {
        assert_eq!(
            Decorations::for_height(h),
            Decorations {
                underline: ul,
                underline_thickness: thick,
                strike,
                strike_thickness: thick,
                overline: 0,
            },
            "height {h}"
        );
    }
}

// Both formats are bounded alike: a side of at least 1, a height of at
// most CELL_SIDE_MAX and a width of at most two cells of it.
#[test]
fn glyph_bounds() {
    for new in [Glyph::mask, Glyph::rgba] {
        assert!(new(0, 1).is_none());
        assert!(new(1, 0).is_none());
        assert!(new(1, CELL_SIDE_MAX + 1).is_none());
        assert!(new(2 * CELL_SIDE_MAX + 1, 1).is_none());
        let g = new(2 * CELL_SIDE_MAX, CELL_SIDE_MAX).expect("at the bound");
        let bpp = g.format().bytes_per_pixel();
        assert_eq!(
            g.pixels().len(),
            (2 * CELL_SIDE_MAX * CELL_SIDE_MAX * bpp) as usize
        );
        assert_eq!(g.pixel(2 * CELL_SIDE_MAX, 0), None);
        assert_eq!(g.pixel(0, CELL_SIDE_MAX), None);
    }
    assert_eq!(Glyph::mask(1, 1).map(|g| g.pixels().len()), Some(1));
    assert_eq!(Glyph::rgba(1, 1).map(|g| g.pixels().len()), Some(4));
}

#[test]
fn rgba_must_be_premultiplied_and_the_right_length() {
    let px = vec![0x10, 0x20, 0x30, 0x80];
    assert!(Glyph::from_pixels(1, 1, Format::Rgba, px).is_some());
    // a color byte greater than its alpha is not premultiplied
    assert!(Glyph::from_pixels(1, 1, Format::Rgba, vec![0x90, 0, 0, 0x80]).is_none());
    assert!(Glyph::from_pixels(1, 1, Format::Rgba, vec![0; 3]).is_none());
    assert!(Glyph::from_pixels(1, 1, Format::Mask, vec![0; 4]).is_none());
    assert!(Glyph::from_pixels(1, 1, Format::Mask, vec![0x7f]).is_some());
}

/// A color face: every character a 4x2 RGBA glyph whose pixel x, y is
/// (x, y, 0, 0x80) premultiplied.
struct Color;

impl Color {
    fn glyph() -> Glyph {
        let px = (0..2u8)
            .flat_map(|y| (0..4u8).flat_map(move |x| [x, y, 0, 0x80]))
            .collect();
        Glyph::from_pixels(4, 2, Format::Rgba, px).expect("premultiplied")
    }
}

impl Face for Color {
    fn cell(&self) -> Cell {
        Cell {
            width: 4,
            height: 2,
        }
    }
    fn size_step(&self) -> u32 {
        2
    }
    fn has_glyph(&self, _: char) -> bool {
        true
    }
    fn draw(&self, _: &[char], _: Style) -> Option<Glyph> {
        Some(Color::glyph())
    }
}

// A color glyph keeps its pixels and alpha through Font, boxed into its
// cells as a mask would be, with the margins transparent.
#[test]
fn a_color_glyph_keeps_its_pixels_and_alpha() {
    let font = Font::new(Color);
    let narrow = font.glyph(&['x'], Width::Narrow, plain()).expect("drawn");
    assert_eq!(narrow, Color::glyph());
    assert_eq!(
        (narrow.format(), narrow.cells()),
        (Format::Rgba, Width::Narrow)
    );
    assert_eq!(narrow.pixel(3, 1), Some(&[3, 1, 0, 0x80][..]));

    let wide = font.glyph(&['x'], Width::Wide, plain()).expect("drawn");
    assert_eq!((wide.width(), wide.height()), (8, 2));
    assert_eq!((wide.format(), wide.cells()), (Format::Rgba, Width::Wide));
    for y in 0..2u8 {
        for x in 0..8u8 {
            let want: &[u8] = if (2..6).contains(&x) {
                &[x - 2, y, 0, 0x80]
            } else {
                &[0, 0, 0, 0]
            };
            assert_eq!(
                wide.pixel(u32::from(x), u32::from(y)),
                Some(want),
                "{x},{y}"
            );
        }
    }
    // a sprite character from a color face is still a mask sprite; the
    // face holds every character, so its own default takes its glyphs
    let font = font.with_policy(SpritePolicy::SPRITES);
    let block = font
        .glyph(&['█'], Width::Narrow, plain())
        .expect("a sprite");
    assert_eq!(block.format(), Format::Mask);
}

// A bitmap face's glyph and a sprite stay masks, one byte a pixel, at
// either width.
#[test]
fn a_mask_stays_a_mask() {
    let font = Font::new(small_psf());
    for c in ['\u{1}', '█'] {
        for width in [Width::Narrow, Width::Wide] {
            let g = font.glyph(&[c], width, plain()).expect("drawn");
            assert_eq!((g.format(), g.cells()), (Format::Mask, width));
            assert_eq!(g.pixels().len(), (g.width() * g.height()) as usize);
        }
    }
}

#[cfg(feature = "test-unifont")]
mod unifont {
    use super::*;
    use vtium_font::{REPLACEMENT, Unifont};

    // unifont scales by the largest whole multiple of 16 the height holds
    #[test]
    fn scales_by_whole_multiples_of_16() {
        for (height, cell) in [(0, (8, 16)), (16, (8, 16)), (31, (8, 16)), (32, (16, 32))] {
            let f = Unifont::new(height);
            assert_eq!(
                (f.cell().width, f.cell().height),
                cell,
                "asked for {height}"
            );
        }
        let huge = Unifont::new(u32::MAX);
        assert_eq!(huge.cell().height, CELL_SIDE_MAX);
        let g = huge.render('中', plain()).expect("a wide glyph");
        assert_eq!((g.width(), g.height()), (CELL_SIDE_MAX, CELL_SIDE_MAX));
        assert_eq!(huge.size_step(), 16);
    }

    // covers: text.psf
    #[test]
    fn glyphs_carry_their_own_width() {
        let f = Unifont::new(16);
        let a = f.render('A', plain()).expect("A");
        assert_eq!(
            (a.width(), a.cells(), a.format()),
            (8, Width::Narrow, Format::Mask)
        );
        let zhong = f.render('中', plain()).expect("中");
        assert_eq!((zhong.width(), zhong.cells()), (16, Width::Wide));
        // across every plane unifont-all covers
        for c in [
            '\u{1f600}',
            '\u{20000}',
            '\u{30000}',
            '\u{e0041}',
            '\u{f0000}',
        ] {
            assert!(f.has_glyph(c), "U+{:04X}", u32::from(c));
            assert!(f.render(c, plain()).is_some(), "U+{:04X}", u32::from(c));
        }
    }

    // a character unifont lacks draws U+25A1
    // covers: text.psf
    #[test]
    fn a_missing_character_draws_the_replacement() {
        let font = Font::new(Unifont::new(16));
        let missing = '\u{40000}';
        assert!(!font.has_glyph(missing));
        assert!(font.face().render(missing, plain()).is_none());
        assert_eq!(
            font.glyph(&[missing], Width::Narrow, plain()),
            font.glyph(&[REPLACEMENT], Width::Narrow, plain())
        );
    }

    // a wide glyph in one cell is squeezed into it, each column the
    // strongest of the two it takes (ADR-1302 D14)
    #[test]
    fn a_wide_glyph_in_one_cell_is_squeezed_into_it() {
        let font = Font::new(Unifont::new(16));
        let wide = font.face().render('中', plain()).expect("drawn");
        let squeezed = font.glyph(&['中'], Width::Narrow, plain()).expect("drawn");
        assert_eq!(squeezed.width(), 8);
        for (a, b) in squeezed.rows().zip(wide.rows()) {
            let merged: Vec<u8> = b
                .as_chunks::<2>()
                .0
                .iter()
                .map(|[l, r]| *l.max(r))
                .collect();
            assert_eq!(a, merged.as_slice());
        }
    }

    #[test]
    fn a_cluster_draws_its_first_character() {
        let font = Font::new(Unifont::new(16));
        assert_eq!(
            font.glyph(&['e', '\u{301}'], Width::Narrow, plain()),
            font.glyph(&['e'], Width::Narrow, plain())
        );
    }
}

/// `g` drawn `scale` times larger, each pixel a square.
fn scaled_up(g: &Glyph, scale: u32) -> Vec<u8> {
    let bpp = g.format().bytes_per_pixel();
    let mut out = Vec::new();
    for row in g.rows() {
        let mut line = Vec::new();
        for px in row.chunks_exact(bpp as usize) {
            for _ in 0..scale {
                line.extend_from_slice(px);
            }
        }
        for _ in 0..scale {
            out.extend_from_slice(&line);
        }
    }
    out
}

/// Every character of `chars` at both widths, bold and regular: the glyph
/// a renderer stores at scale 1, drawn at its scale, is the glyph drawn at
/// the font's size (ADR-1300 D2).
fn check_unscaled<F: Face>(font: &Font<F>, chars: impl Iterator<Item = char>) -> u32 {
    let mut stored_small = 0;
    for c in chars {
        for width in [Width::Narrow, Width::Wide] {
            for bold in [false, true] {
                let style = Style {
                    bold,
                    italic: false,
                };
                let drawn = font.glyph(&[c], width, style);
                let small = font.glyph_unscaled(&[c], width, style);
                let (
                    Some(drawn),
                    Some(Drawn {
                        glyph: small,
                        scale,
                        ..
                    }),
                ) = (drawn, small)
                else {
                    panic!("{c:?} {width:?} bold {bold}: one draw failed");
                };
                assert_eq!(
                    (small.width() * scale, small.height() * scale),
                    (drawn.width(), drawn.height()),
                    "{c:?} {width:?} bold {bold}"
                );
                assert_eq!((small.format(), small.cells()), (drawn.format(), width));
                assert!(
                    scaled_up(&small, scale) == drawn.pixels(),
                    "{c:?} {width:?} bold {bold} at scale {scale}"
                );
                if scale > 1 {
                    stored_small += 1;
                }
            }
        }
    }
    stored_small
}

#[test]
fn a_bitmap_glyph_is_handed_over_at_scale_1() {
    for name in ["psf-test.psf", "ter-v16n.psf.gz", "ter-v22b.psf.gz"] {
        // a build without gzip refuses the gzipped fixtures
        if name.ends_with(".gz") && !cfg!(feature = "gzip") {
            continue;
        }
        let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        let mut psf = Psf::load(&path).expect("loads");
        let (_, h) = psf.glyph_size();
        for scale in [1, 2, 3] {
            psf.set_height(h * scale);
            let font = Font::new(psf.clone());
            let chars = (0x20..0x250)
                .chain(0x2500..0x2600)
                .filter_map(char::from_u32);
            let small = check_unscaled(&font, chars.chain(['\u{25a1}', '\u{4e2d}']));
            // ter-v22b is 11 pixels wide: a wide cell's box is an odd
            // number of pixels wider than its glyph, which does not scale,
            // so its narrow glyphs are the only ones stored small
            assert_eq!(small > 0, scale > 1, "{name} at scale {scale}");
        }
    }
}

/// The columns of `g` that hold ink in row `y`.
fn inked_columns(g: &Glyph, y: usize) -> Vec<usize> {
    let row = g.rows().nth(y).expect("a row");
    (0..row.len()).filter(|&x| row[x] > 0).collect()
}

// covers: text.overhang
// ADR-1302 D14: GNU Unifont draws the Devanagari vowel sign aa 16 pixels
// wide, its stem in column 14, and the terminal gives it one 8-pixel
// cell. The glyph is exactly twice the cell's width, so it is squeezed
// 2:1 into the cell, two columns into one: the stem stands in the cell's
// last column on rows 4 to 12, and the sign's top stroke, columns 12 to
// 15, in its last two. At twice the size the glyph is drawn 32 pixels
// wide into a 16-pixel cell, and the squeeze counts screen pixels: two
// screen columns into one, so each of the font's columns becomes one
// screen column, the stem column 14 alone and the top stroke columns 12
// to 15, over rows twice as tall
#[cfg(feature = "test-unifont")]
#[test]
fn unifont_vowel_sign_aa_keeps_its_stem_in_one_cell() {
    for scale in [1usize, 2] {
        let font = Font::new(vtium_font::Unifont::new(16 * scale as u32));
        let aa = font
            .glyph(&['\u{93e}'], Width::Narrow, plain())
            .expect("drawn");
        assert_eq!(aa.width(), 8 * scale as u32);
        assert!(aa.ink().is_none(), "a 2:1 squeeze stays in its cell");
        let (stem, top): (Vec<usize>, Vec<usize>) = match scale {
            1 => (vec![7], vec![6, 7]),
            _ => (vec![14], vec![12, 13, 14, 15]),
        };
        for y in 3 * scale..4 * scale {
            assert_eq!(inked_columns(&aa, y), top, "row {y} at scale {scale}");
        }
        for y in 4 * scale..13 * scale {
            assert_eq!(inked_columns(&aa, y), stem, "row {y} at scale {scale}");
        }
    }
}

// covers: text.overhang
// ADR-1302 D14: a glyph drawn at a whole scale is squeezed in screen
// pixels. Unifont's 16-column vowel sign aa drawn at twice its size is 32
// pixels wide. In a 17-pixel cell it is squeezed to 19 pixels, the cell
// and 1 screen pixel more on each side, by OR pooling: one bit, and its
// stem and top stroke kept. In a 16-pixel cell it squeezes 2:1, as above
#[cfg(feature = "test-unifont")]
#[test]
fn a_glyph_at_a_whole_scale_is_squeezed_in_screen_pixels() {
    let font = Font::new(vtium_font::Unifont::new(32));
    let wide = font
        .glyph(&['\u{93e}'], Width::Wide, plain())
        .expect("drawn");
    assert_eq!(wide.width(), 32);
    let in17 = wide.clone().fit(17, Width::Narrow).expect("fitted");
    assert_eq!(in17.width(), 17);
    let ink = in17.ink().expect("an ink box");
    // squeezed to 19, from the cell's column -1; the sign has no ink in
    // that first column, so the box starts at the cell and holds the
    // column past its right edge
    assert_eq!((ink.left(), ink.width()), (0, 18));
    assert!(ink.pixels().iter().all(|&p| p == 0 || p == 255));
    // the stem, font column 14, screen columns 28 and 29, covers columns
    // 16 and 17 of the 19, which are columns 15 and 16 of the cell
    let row = |y: usize| -> Vec<usize> {
        let r = &ink.pixels()[y * 18..(y + 1) * 18];
        (0..18).filter(|&x| r[x] > 0).collect()
    };
    assert_eq!(row(16), [15, 16]);
    let in16 = wide.fit(16, Width::Narrow).expect("fitted");
    assert!(in16.ink().is_none());
    assert_eq!(inked_columns(&in16, 16), [14]);
}

// covers: text.overhang
// ADR-1302 D14, D4: an italic Devanagari letter from GNU Unifont, 16
// pixels wide and slanted, so its top leans past its 16th column, keeps
// that lean when it is squeezed 2:1 into one 8-pixel cell: its lean
// squeezes with its columns and reaches past the cell's right edge, so
// none of its ink is cut
#[cfg(feature = "test-unifont")]
#[test]
fn an_italic_unifont_letter_squeezed_into_one_cell_keeps_its_lean() {
    let font = Font::new(vtium_font::Unifont::new(16));
    let italic = Style {
        italic: true,
        ..plain()
    };
    let past = |g: &Glyph, edge: u32| -> usize {
        let ink = g.ink().expect("an ink box");
        let w = ink.width() as usize;
        let from = (i64::from(edge) - i64::from(ink.left())) as usize;
        (from..w)
            .filter(|&x| ink.pixels().chunks_exact(w).any(|r| r[x] > 0))
            .count()
    };
    let wide = font
        .glyph(&['\u{915}'], Width::Wide, italic)
        .expect("drawn");
    assert_eq!(past(&wide, 16), 2, "the lean past 16 columns");
    let narrow = font
        .glyph(&['\u{915}'], Width::Narrow, italic)
        .expect("drawn");
    assert_eq!(narrow.width(), 8);
    assert_eq!(past(&narrow, 8), 1, "the lean, squeezed, past the cell");
}

#[cfg(feature = "test-unifont")]
#[test]
fn a_unifont_glyph_is_handed_over_at_scale_1() {
    for scale in [1, 2, 4] {
        let font = Font::new(vtium_font::Unifont::new(16 * scale));
        let chars = (0x20..0x3000)
            .chain(0x4e00..0x4f00)
            .chain(0x1f600..0x1f650)
            .filter_map(char::from_u32);
        let small = check_unscaled(&font, chars);
        assert_eq!(small > 0, scale > 1, "at scale {scale}");
    }
    // a face that draws at its own size hands over its glyphs as drawn
    let font = Font::new(small_psf());
    let Drawn {
        glyph: g, scale, ..
    } = font
        .glyph_unscaled(&['\u{1}'], Width::Narrow, plain())
        .expect("drawn");
    assert_eq!((g.width(), scale), (8, 1));
}
