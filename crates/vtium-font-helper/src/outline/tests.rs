use super::raster::drawer::one_bit;
use super::raster::synth::{embolden_per_side, synthesise};
use super::raster::{Cell, place_drawn};
use swash::zeno::{Command, Point};

// issue #61: a request for a line of double width leaves each color
// glyph out and names its codepoint, since the line stretches each
// outline sideways and a color glyph cannot be stretched. Test Mono's
// U+1F600 is a COLR glyph and `A` an outline one. The answer carries
// the name across the pipe, and the console's check refuses a name the
// request did not ask for or could not leave out
#[test]
fn a_line_of_double_width_names_the_color_glyphs_it_leaves_out() {
    use super::{Outline, OutlineRequest, rasterise};
    let request = |double_width| OutlineRequest {
        font: vtium_testfont::ttf::test_mono().build().into(),
        cells: vec![(16, 16)],
        cover: vec![(0x41, 0x41), (0x1f600, 0x1f600)],
        double_width,
        ..OutlineRequest::default()
    };
    let wide = request(true);
    let o = rasterise(&wide).expect("Test Mono rasterises");
    assert_eq!(o.color, [0x1f600]);
    let s = &o.strikes[0];
    assert_eq!(s.map.iter().map(|&(c, _)| c).collect::<Vec<_>>(), [0x41]);
    assert!(s.glyphs.iter().all(|g| !g.color), "a color glyph is drawn");
    assert_eq!(o.format, "outline+color");
    assert_eq!(Outline::decode(&o.encode(), &wide), Ok(o.clone()));
    // a request at the normal size draws the color glyph and names none
    let normal = rasterise(&request(false)).expect("Test Mono rasterises");
    assert!(normal.color.is_empty());
    assert!(normal.strikes[0].glyphs.iter().any(|g| g.color));
    assert_eq!(
        Outline::decode(&o.encode(), &request(false)),
        Err("color glyphs left out of a request that leaves none out")
    );
    let uncovered = Outline {
        color: vec![0x42],
        ..o.clone()
    };
    assert_eq!(
        Outline::decode(&uncovered.encode(), &wide),
        Err("a color codepoint the request does not cover")
    );
}

/// The points of `path` that close each of its segments.
fn ends(path: &[Command]) -> Vec<(f32, f32)> {
    path.iter()
        .filter_map(|c| match c {
            Command::MoveTo(p) | Command::LineTo(p) => Some((p.x, p.y)),
            _ => None,
        })
        .collect()
}

// ADR-1302 D4: synthetic bold italic widens first and slants the
// widened outline. A 10 by 10 square grows 1 to each side, staying put
// up and down, and then each corner moves right by 0.2 of its height;
// slanting first would mitre the slanted sides and put the bottom
// left corner 1.22 left, not 1
#[test]
fn bold_italic_widens_then_slants() {
    let p = |x, y| Point::new(x, y);
    let mut square = vec![
        Command::MoveTo(p(0.0, 0.0)),
        Command::LineTo(p(0.0, 10.0)),
        Command::LineTo(p(10.0, 10.0)),
        Command::LineTo(p(10.0, 0.0)),
        Command::Close,
    ];
    // at 48 pixels to the em bold grows by 1 a side
    let both = vtium_font::Style {
        bold: true,
        italic: true,
    };
    synthesise(&mut square, both, 48.0);
    let want = [(-1.0, 0.0), (1.0, 10.0), (13.0, 10.0), (11.0, 0.0)];
    for ((x, y), (wx, wy)) in ends(&square).into_iter().zip(want) {
        assert!((x - wx).abs() < 1e-4 && (y - wy).abs() < 1e-4, "{x},{y}");
    }
}

// A glyph drawn as a bitmap lights each pixel it covers at least half
// of, 128 of 255 and up, and darkens the rest. A glyph that would then
// light nothing keeps its most covered pixel, the first of a tie, and a
// glyph that covers nothing stays blank.
//
// References:
// - ADR-1200 D1, the render= row: the threshold and the kept pixel.
#[test]
fn one_bit_lights_each_pixel_covered_at_least_half() {
    let mut edges = [0, 1, 126, 127, 128, 129, 200, 255];
    one_bit(&mut edges);
    assert_eq!(edges, [0, 0, 0, 0, 255, 255, 255, 255]);
    let mut dot = [0, 40, 90, 60, 0, 90];
    one_bit(&mut dot);
    assert_eq!(dot, [0, 0, 255, 0, 0, 0], "the first most covered pixel");
    let mut faint = [0, 1, 0];
    one_bit(&mut faint);
    assert_eq!(faint, [0, 255, 0]);
    let mut blank = [0; 4];
    one_bit(&mut blank);
    assert_eq!(blank, [0; 4]);
    let mut empty: [u8; 0] = [];
    one_bit(&mut empty);
}

// An outline source drawn as a bitmap is hinted as hinting=full hints
// it and then drawn 1-bit: in DejaVu Sans Mono at 16 pixels, each pixel
// of each glyph, and of the ink past its cell, is fully on exactly
// where full hinting covers it at least half, and fully off elsewhere.
// Full hinting alone leaves partly covered pixels, so the request is
// what makes the difference.
//
// References:
// - ADR-1200 D1, the render= row: full hinting whatever hinting= says,
//   then each pixel covered at least half lit.
#[test]
fn a_bitmap_request_draws_its_glyphs_hinted_fully_at_one_bit() {
    use super::{OutlineRequest, rasterise};
    use crate::frit::Hinting;
    let font: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/DejaVuSansMono-ascii.ttf"
    ));
    let draw = |hinting| {
        rasterise(&OutlineRequest {
            font: font.into(),
            cells: vec![(9, 16)],
            cover: vec![(0x21, 0x7e)],
            hinting,
            ..OutlineRequest::default()
        })
        .expect("drawn")
    };
    let (full, bitmap) = (draw(Hinting::Full), draw(Hinting::Bitmap));
    let (full, bitmap) = (&full.strikes[0], &bitmap.strikes[0]);
    assert_eq!(full.map, bitmap.map);
    assert_eq!(full.baseline, bitmap.baseline);
    let pixels = |p: &super::Placed| {
        let ink = p.ink.as_ref().map(|i| i.pixels.clone()).unwrap_or_default();
        [p.pixels.clone(), ink].concat()
    };
    let partial = |v: &[u8]| v.iter().any(|&c| c != 0 && c != 255);
    assert!(full.glyphs.iter().any(|g| partial(&pixels(g))));
    for (&(c, at), (f, b)) in full.map.iter().zip(full.glyphs.iter().zip(&bitmap.glyphs)) {
        let c = char::from_u32(c).unwrap_or_default();
        let (f, b) = (pixels(f), pixels(b));
        assert_eq!(f.len(), b.len(), "{c:?} at {at}");
        assert!(!partial(&b), "{c:?}: {b:?}");
        assert!(b.contains(&255), "{c:?} keeps its ink");
        let lit: Vec<bool> = f.iter().map(|&p| p >= 128).collect();
        if lit.contains(&true) {
            assert_eq!(
                b.iter().map(|&p| p == 255).collect::<Vec<_>>(),
                lit,
                "{c:?}"
            );
        }
    }
}

// The request carries a 1-bit request as hinting byte 2, the fifth byte
// from its end, and reads it back as full hinting then 1-bit; byte 2
// planted in a fully hinted request reads as that too.
//
// References:
// - ADR-1200 D1, the render= row: render=bitmap's full hinting and
//   1-bit coverage, which the helper asks the parser for.
#[test]
fn hinting_byte_2_reads_back_as_full_hinting_then_one_bit() {
    use super::OutlineRequest;
    use crate::frit::Hinting;
    let bitmap = OutlineRequest {
        font: vec![0u8; 4].into(),
        cells: vec![(8, 16)],
        hinting: Hinting::Bitmap,
        ..OutlineRequest::default()
    };
    let bytes = bitmap.encode();
    assert_eq!(bytes[bytes.len() - 5], 2);
    assert_eq!(OutlineRequest::decode(&bytes), Ok(bitmap.clone()));
    let mut full = OutlineRequest {
        hinting: Hinting::Full,
        ..bitmap.clone()
    }
    .encode();
    let n = full.len();
    full[n - 5] = 2;
    assert_eq!(OutlineRequest::decode(&full), Ok(bitmap));
}

// the maintainer, 2026-11-04: synthetic bold grows by a whole pixel at
// least, half on each side, and by FreeType's 24th of the size above
// that
#[test]
fn synthetic_bold_grows_a_pixel_at_least() {
    assert_eq!(embolden_per_side(15.5), 0.5);
    assert_eq!(embolden_per_side(24.0), 0.5);
    assert_eq!(embolden_per_side(96.0), 2.0);
}
use swash::scale::Source;
use swash::scale::image::{Content, Image};
use swash::zeno::Placement;

/// A mask one pixel wide and the cell's height, at its pen.
fn bar(h: u32) -> Image {
    Image {
        source: Source::Outline,
        content: Content::Mask,
        placement: Placement {
            left: 0,
            top: 10,
            width: 1,
            height: h,
        },
        data: vec![255; h as usize],
    }
}

// a negative advance, which a shaped cluster's pen sum can give, is
// taken as 0: in a 12-pixel cell the pen goes half the cell in, column
// 6, where an unclamped advance of -10 would put it at column 11
#[test]
fn a_negative_advance_is_taken_as_none() {
    let cell = Cell {
        width: 12,
        height: 10,
        baseline: 10,
        ppem: 10.0,
        reach: (10, 10),
        script: vtium_font::Script::Baseline,
        cluster_width: vtium_term::ClusterWidth::Double,
    };
    let placed =
        place_drawn(&mut |_, _| Some(bar(10)), 1, Some(-10.0), false, &cell).expect("placed");
    let row: Vec<usize> = (0..12).filter(|&x| placed.pixels[x] > 0).collect();
    assert_eq!(row, [6]);
}
