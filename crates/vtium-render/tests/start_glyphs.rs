//! The start set (`Renderer::make_start_glyphs`): the glyphs a renderer
//! makes after its first frame, while its display has nothing to draw, so
//! that a full-screen program started later draws them from the cache.

mod common;

use common::{Screen, rgb, style, unifont};
use vtium_font::{Cell, Face, Font, Format, Glyph, Source, SpritePolicy, Style};
use vtium_render::{Canvas, Config, DrawState, Profile, Renderer};
use vtium_term::Age;

const CELL: Cell = Cell {
    width: 8,
    height: 16,
};

/// A display of 100 by 30 cells, whose cache holds the whole set in half
/// of each pool.
const W: u32 = CELL.width * 100;
const H: u32 = CELL.height * 30;

fn state() -> DrawState {
    DrawState {
        background: rgb("101010"),
        ..DrawState::default()
    }
}

/// Makes the whole start set, a few glyphs a call as the console does, and
/// gives the calls it took. The set is made within a bound, whatever the
/// font draws.
fn make_all<F: Face>(r: &mut Renderer<F>) -> usize {
    let mut calls = 1;
    while r.make_start_glyphs(16) {
        calls += 1;
        assert!(calls < 1000, "the set is never made");
    }
    calls
}

/// The screen `text` shows on one row of `cols` cells, in the regular style
/// and with `bold` text after it in bold, and a renderer's frame of it.
fn frame_misses<F: Face>(r: &mut Renderer<F>, text: &str, bold: &str) -> u32 {
    let cols = text.chars().count() + bold.chars().count();
    let (fg, bg) = (rgb("c0c0c0"), rgb("101010"));
    let mut s = Screen::new(cols, 1, fg, bg);
    s.text(0, 0, text, style(fg, bg));
    let mut strong = style(fg, bg);
    strong.attrs.insert(vtium_term::Attrs::BOLD);
    s.text(text.chars().count(), 0, bold, strong);
    let mut canvas = Canvas::new(W, H, 0);
    r.draw(&s.frame(Age::NEVER), &mut canvas, 0, &state())
        .stats
        .misses
}

// Box drawing, block elements, arrows, geometric shapes and ASCII, in the
// regular style and in bold, are made, and a frame that shows them draws
// none of them from the font.
#[test]
fn a_frame_after_the_start_set_draws_its_boxes_and_bold_text_from_the_cache() {
    let text = "┏━┓┃ ╔═╗ ┄┆ ▶◄▾ ↓ … · ab";
    let bold = "━┃┏ ▶ ↓ Fonts";
    let mut cold = Renderer::new(unifont(), W, H, Config::default());
    assert!(
        frame_misses(&mut cold, text, bold) > 0,
        "a cold cache draws them"
    );
    let mut r = Renderer::new(unifont(), W, H, Config::default());
    frame_misses(&mut r, "x", "");
    make_all(&mut r);
    assert_eq!(frame_misses(&mut r, text, bold), 0);
}

// Each glyph of the set is made once: a renderer that has made the set
// makes nothing at its later calls and frames, and an arrival of a
// character of the set makes that character's glyphs again, and no other.
#[test]
fn the_start_set_is_made_once_and_again_only_for_an_arrival() {
    let mut r = Renderer::new(unifont(), W, H, Config::default());
    frame_misses(&mut r, "x", "");
    make_all(&mut r);
    let made = r.start_glyphs_made();
    assert!(made > 600, "the set holds the ranges: {made}");
    for _ in 0..3 {
        frame_misses(&mut r, "─│█", "");
        assert!(!r.make_start_glyphs(16), "the set is owed again");
        assert!(!r.owes_start_glyphs());
    }
    assert_eq!(
        r.start_glyphs_made(),
        made,
        "a later frame made glyphs again"
    );
    // a character outside the set changes nothing
    r.glyphs_changed(&['中']);
    assert!(!r.owes_start_glyphs());
    // the arrival of U+2500 drops its glyph in both styles, which the next
    // walk makes again
    r.glyphs_changed(&['─']);
    assert!(r.owes_start_glyphs());
    make_all(&mut r);
    assert_eq!(r.start_glyphs_made(), made + 2);
}

// The set takes at most half of a pool's glyphs: on a display of 40 by 10
// cells, whose minspec cache holds 800 one-cell glyphs, it makes 400 and
// stops, and the screen's glyphs have the other half. At 8x16 in unifont
// the whole set is 1,096 glyphs and 19,776 bytes of pixels.
#[test]
fn the_start_set_takes_at_most_half_of_a_pool() {
    let minspec = Config {
        profile: Profile::Minspec,
        ..Config::default()
    };
    let mut small = Renderer::new(unifont(), CELL.width * 40, CELL.height * 10, minspec);
    make_all(&mut small);
    assert_eq!(small.start_glyphs_made(), 400);
    assert!(!small.owes_start_glyphs());
    let mut r = Renderer::new(unifont(), W, H, Config::default());
    let before = r.cache_bytes();
    make_all(&mut r);
    // 1,076 glyphs at 1 bit, 16 bytes each, and 20 sprites of partial
    // coverage, the shades, arcs and diagonals, at a byte a pixel
    assert_eq!(r.start_glyphs_made(), 1096);
    assert_eq!(r.cache_bytes() - before, 1076 * 16 + 20 * 128);
}

/// A face of ASCII letters alone, each glyph a lit cell: it lacks every
/// box-drawing character, and it says it holds `#` but draws nothing for
/// it.
struct Letters;

impl Face for Letters {
    fn cell(&self) -> Cell {
        CELL
    }
    fn size_step(&self) -> u32 {
        CELL.height
    }
    fn has_glyph(&self, c: char) -> bool {
        c.is_ascii_graphic() || c == ' '
    }
    fn sprite_policy(&self) -> SpritePolicy {
        SpritePolicy::all(Source::Font)
    }
    fn draw(&self, cluster: &[char], _: Style) -> Option<Glyph> {
        match cluster {
            ['#'] => None,
            [c] if c.is_ascii_graphic() => {
                let px = vec![0xff; (CELL.width * CELL.height) as usize];
                Glyph::from_pixels(CELL.width, CELL.height, Format::Mask, px)
            }
            _ => None,
        }
    }
}

// A font that lacks characters of the set, or draws nothing for one it
// says it holds, does not hold the set up: the set is made in as many
// calls as with any font, the characters are passed over, and none of
// them is remembered as failed or as missing. A cell that shows one later
// asks the font for it, and only what the screen shows counts as missing.
#[test]
fn a_font_that_cannot_draw_a_character_of_the_set_does_not_hold_it_up() {
    let mut full = Renderer::new(unifont(), W, H, Config::default());
    frame_misses(&mut full, "x", "");
    let calls = make_all(&mut full);
    let mut r = Renderer::new(Font::new(Letters), W, H, Config::default());
    frame_misses(&mut r, "x", "");
    assert!(make_all(&mut r) <= calls, "the font's gaps slowed the set");
    // the letters are made, in both styles
    assert_eq!(frame_misses(&mut r, "ab", "cd"), 0);
    // `#`, which the font draws nothing for, is asked for at the frame
    // that shows it
    assert_eq!(frame_misses(&mut r, "#", ""), 1);
    // no cell showed the missing glyph before U+25A1 arrives, so the
    // arrival draws no cell again: the set reported nothing missing
    let mut r = Renderer::new(Font::new(Letters), W, H, Config::default());
    frame_misses(&mut r, "x", "");
    make_all(&mut r);
    frame_misses(&mut r, "y", "");
    r.glyphs_changed(&['\u{25a1}']);
    assert!(!r.redraws_missing(), "the set's gaps counted as missing");
}

// On the GPU path, a frame takes each glyph the CPU path made for the set
// and draws none of them from the font.
#[cfg(feature = "gpu")]
#[test]
fn on_the_gpu_path_a_frame_takes_the_glyphs_of_the_set() {
    use vtium_render::gpu::{Config as GpuConfig, Gl, Pipeline, Size, StandIn};
    let display = Size::new(W, H);
    let text = "┏━┓┃ ╔═╗ ▶ ↓ ab";
    let misses = |made: bool| {
        let mut gl = StandIn::new();
        let mut pipeline = Pipeline::new(&mut gl, display, GpuConfig::default()).unwrap();
        let buffer = gl.import_buffer(&display).unwrap();
        let mut r = Renderer::new(unifont(), display.width, display.height, Config::default());
        if made {
            make_all(&mut r);
        }
        let (fg, bg) = (rgb("c0c0c0"), rgb("101010"));
        let mut s = Screen::new(100, 1, fg, bg);
        s.text(0, 0, text, style(fg, bg));
        r.draw_gpu(
            &mut gl,
            &mut pipeline,
            &s.frame(Age::NEVER),
            &buffer,
            0,
            &state(),
            &[],
        )
        .unwrap()
        .stats
        .misses
    };
    assert!(misses(false) > 0, "a cold cache draws them");
    assert_eq!(misses(true), 0);
}
