//! vtium-render's drawing benchmark: the CPU time the renderer takes to
//! draw a whole screen of text into memory, with no display, and to draw
//! the frame after a scroll or a write.
//!
//! Each benchmark of a full redraw fills a terminal of 240 by 67 cells, a
//! 1920×1072 screen of 8×16 cells, with one kind of text, takes its frame
//! once, and then times a full redraw of that frame into a canvas in
//! memory, as the renderer draws after a console switch or a resize. The
//! renderer keeps its glyph cache from one redraw to the next, as it does
//! on a console. It repeats the redraw and prints the median, the fastest
//! and the slowest repetition in milliseconds.
//!
//! - `text`: plain ASCII words and punctuation, as a shell or an editor
//!   shows them.
//! - `equals`: every row a run of `=` across the screen. A ligature run
//!   holds 2 to 14 symbols, so the renderer walks this run to its ends
//!   and draws each `=` on its own.
//! - `arrows`: every row `->` repeated with no space, again one long run
//!   of symbols that draws apart.
//! - `spaced`: every row `-> ` repeated, each arrow a ligature run of two
//!   cells.
//! - `underlined`: words with descenders, underlined in a color of their
//!   own, each row in the next of the five underline styles. Rows repeat in
//!   blocks of six: a line of normal size, a double-width line, a
//!   double-height pair, and a row of sized runs at scale 2, two rows tall.
//!   Each underline leaves out the pixels near its glyphs' ink, and on the
//!   magnified lines near the ink of the whole magnified character.
//!
//! - `crt`: the `text` screen through the CPU path's frame filters, in a
//!   build with the filters feature: plain, through scanlines and a slot
//!   mask, through a color table alone, and through all three, upright and
//!   turned a quarter to the right. Each pixel of the screen passes the
//!   filters, so the difference from the plain redraw, over the screen's
//!   2,058,240 pixels, is the filters' cost per pixel.
//!
//! Each benchmark of text and ligatures runs with `font-ligatures` off and
//! on. `underlined` runs with them off, on a display upright and on one
//! turned a quarter to the right, where every underline runs down a
//! column of the display instead of along a row. The font is
//! Unifont at 16 pixels, wrapped so that it holds a glyph for each piece of
//! a ligature run, as a programming font with ligatures does. Only a build
//! with the bidi feature finds ligature runs, so without it both lines of
//! a benchmark draw the same cells.
//!
//! The scroll benchmarks time one frame after one change, as a console
//! draws while a program writes, on displays of 1024×768 and 1920×1080
//! pixels: 128 by 48 and 240 by 67 cells of Unifont at 16 pixels. Each row
//! holds words in one of eight colors. Each benchmark makes its change
//! once a frame, draws 20 frames to fill the caches, and then times one
//! frame per repetition, each into a display buffer one frame old.
//!
//! - `scroll`: a line feed on the bottom row, which moves the whole screen
//!   up one line, and the new line written.
//! - `region`: the same inside DECSTBM margins that leave the bottom row
//!   out, as `vim` and `less` scroll above a status line.
//! - `alternate`: a one-line scroll of the whole alternate screen, as
//!   full-screen programs scroll.
//! - `il` and `dl`: an insert or a delete of one line (IL, DL) at row 10,
//!   which moves the rows from there to the bottom down or up, and the
//!   line that came in written.
//! - `one-row`: row 10 written again in another color, nothing moved.
//! - `every-row`: every row written again in another color.
//!
//! `scrolls` names all seven. Each draws the `redraw` way, the renderer's
//! plain draw, which the minspec build and the GPU path's displays use.
//! In a build with the scroll-pan feature each also draws the copy, which
//! keeps a ring of drawn rows in system memory, and the pan, which moves a
//! window over a display buffer taller than the screen. Both are handed
//! the count of rows the frame's scroll record states, as the console's
//! head hands it. Each line also gives the median of the cells a frame
//! drew. Before it times anything, each benchmark checks that the frame's
//! scroll record holds the moves its change makes.
//!
//! Run it with `cargo run --release -p vtium-render --features
//! bidi,filters,scroll-pan --example draw_bench -- [NAME ...] [--reps N]`.
//! With no name it runs every benchmark, 30 repetitions each. Without the
//! filters feature `crt` draws its plain lines alone, and without the
//! scroll-pan feature the scroll benchmarks draw the `redraw` way alone.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::indexing_slicing,
    clippy::print_stdout,
    reason = "a benchmark program prints its figures and stops on a bad argument"
)]
#![allow(
    clippy::disallowed_methods,
    reason = "a benchmark measures wall time; the renderer it drives reads its own clock"
)]

use std::cell::Cell as Count;
use std::rc::Rc;
use std::time::Instant;

use vtium_font::syllable::piece_of_chars;
use vtium_font::{Cell, Face, Font, Format, Glyph, Style, Unifont, Variant, Width};
use vtium_render::{Canvas, Config, DrawState, Drawn, Orientation, Renderer};
use vtium_term::{Age, Frame, Terminal};

const COLS: usize = 240;
const ROWS: usize = 67;
const CELL_W: u32 = 8;
const CELL_H: u32 = 16;

/// Unifont, which also holds a glyph for each piece of a ligature run: the
/// piece's cells with their top half inked. It counts the pieces the
/// renderer asks it to draw, so the benchmark can check that ligatures
/// joined where it expects them to.
struct Ligatures(Unifont, Rc<Count<usize>>);

impl Face for Ligatures {
    fn cell(&self) -> Cell {
        self.0.cell()
    }

    fn size_step(&self) -> u32 {
        self.0.size_step()
    }

    fn has_glyph(&self, c: char) -> bool {
        self.0.has_glyph(c)
    }

    fn draw(&self, cluster: &[char], style: Style) -> Option<Glyph> {
        let Some((_, piece)) = piece_of_chars(cluster) else {
            return self.0.draw(cluster, style);
        };
        self.1.set(self.1.get() + 1);
        let w = CELL_W * u32::from(piece.cells);
        let pixels = (0..CELL_H).flat_map(|y| (0..w).map(move |_| if y < 8 { 255 } else { 0 }));
        let cells = if piece.cells == 2 {
            Width::Wide
        } else {
            Width::Narrow
        };
        Some(Glyph::from_pixels(w, CELL_H, Format::Mask, pixels.collect())?.with_cells(cells))
    }

    fn holds(&self, cluster: &[char], _variant: Variant) -> bool {
        piece_of_chars(cluster).is_some()
    }
}

/// One row of each benchmark's text, `COLS` cells wide.
fn row(name: &str, y: usize) -> String {
    match name {
        "text" => words(y, COLS),
        "equals" => "=".repeat(COLS),
        "arrows" => "->".repeat(COLS / 2),
        "spaced" => "-> ".repeat(COLS / 3),
        _ => unreachable!("{name}"),
    }
}

/// Plain words, `cols` cells of them, starting at word `y`.
fn words(y: usize, cols: usize) -> String {
    const WORDS: [&str; 8] = [
        "the", "terminal", "draws", "each", "cell,", "of", "plain", "text;",
    ];
    let mut s = String::new();
    let mut i = y;
    while s.len() < cols {
        s.push_str(WORDS[i % WORDS.len()]);
        s.push(' ');
        i += 3;
    }
    s.truncate(cols);
    s
}

/// Words with descenders, `cols` cells of them, starting at word `y`.
fn descenders(y: usize, cols: usize) -> String {
    const WORDS: [&str; 8] = [
        "jumpy", "glyphs", "quietly", "typing", "gaps", "a", "query", "pj",
    ];
    let mut s = String::new();
    let mut i = y;
    while s.len() < cols {
        s.push_str(WORDS[i % WORDS.len()]);
        s.push(' ');
        i += 3;
    }
    s.truncate(cols);
    s
}

/// The bytes that write row `y` of `underlined`, and how many rows they
/// fill: 1, or 2 for a double-height pair or a row of sized runs.
fn underlined_row(y: usize) -> (String, usize) {
    // the five underline styles in turn, in a red of their own (SGR 58)
    let sgr = format!("\x1b[4:{};58:2::255:32:64m", y % 5 + 1);
    let at = format!("\x1b[{};1H", y + 1);
    match y % 6 {
        0 => (format!("{at}{sgr}{}\x1b[m", descenders(y, COLS)), 1),
        1 => (
            format!("{at}\x1b#6{sgr}{}\x1b[m", descenders(y, COLS / 2)),
            1,
        ),
        2 => {
            let text = descenders(y, COLS / 2);
            let below = format!("\x1b[{};1H", y + 2);
            (format!("{at}\x1b#3{sgr}{text}{below}\x1b#4{text}\x1b[m"), 2)
        }
        _ => {
            // runs of 10 characters at scale 2, each 20 cells wide
            let mut s = format!("{at}{sgr}");
            for k in 0..COLS / 20 {
                s.push_str(&format!("\x1b]66;s=2;{}\x07", descenders(y + k, 10)));
            }
            s.push_str("\x1b[m");
            (s, 2)
        }
    }
}

/// A terminal whose every row holds `name`'s text.
fn screen(name: &str) -> Terminal {
    let mut t = Terminal::new(COLS, ROWS, 0);
    let mut y = 0;
    while y < ROWS {
        if name == "underlined" {
            // 11 blocks of six rows, then a line of normal size
            let (bytes, rows) = underlined_row(y);
            assert!(y + rows <= ROWS, "row {y} fills {rows} rows");
            t.input(bytes.as_bytes());
            y += rows;
            continue;
        }
        t.input(format!("\x1b[{};1H{}", y + 1, row(name, y)).as_bytes());
        y += 1;
    }
    t.input(b"\x1b[H");
    t
}

/// The frame filters a benchmark draws through on the CPU path.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Plain,
    /// Scanlines, then a slot mask.
    #[cfg(feature = "filters")]
    Crt,
    /// An amber tint's color table.
    #[cfg(feature = "filters")]
    Table,
    /// Scanlines, a slot mask and the amber table.
    #[cfg(feature = "filters")]
    CrtTable,
}

/// Hands `r` the frame filters of `look`.
#[cfg(feature = "filters")]
fn set_look<F: Face>(r: &mut Renderer<F>, look: Look) {
    use vtium_render::filter::{CpuSpatial, Fixed, Given, Map, Table, color};
    let crt = [
        CpuSpatial::new("scanlines", &[]).unwrap(),
        CpuSpatial::new("mask", &[("kind", Given::Choice("slot"))]).unwrap(),
    ];
    let amber = || {
        let tint = color("tint").unwrap();
        let map = Map::new(
            tint,
            &[Given::Color([255, 176, 0]), Given::Number(Fixed::of(1, 0))],
        )
        .unwrap();
        Table::build(&[map]).unwrap()
    };
    let (spatial, table): (&[CpuSpatial], _) = match look {
        Look::Plain => (&[], None),
        Look::Crt => (&crt, None),
        Look::Table => (&[], Some(amber())),
        Look::CrtTable => (&crt, Some(amber())),
    };
    r.set_spatial_cpu(spatial);
    r.set_color_table(table.as_ref()).unwrap();
}

/// The milliseconds each of `reps` full redraws of `t` takes, on a
/// display turned by `orientation` and through the filters of `look`,
/// sorted, how many ligature pieces the renderer asked the font for, and
/// the cells a redraw drew.
fn time(
    t: &Terminal,
    ligatures: bool,
    orientation: Orientation,
    look: Look,
    reps: usize,
) -> (Vec<f64>, usize, u32) {
    let config = Config {
        ligatures,
        orientation,
        ..Config::default()
    };
    let (w, h) = (COLS as u32 * CELL_W, ROWS as u32 * CELL_H);
    let turned = matches!(orientation, Orientation::Right | Orientation::Left);
    let (w, h) = if turned { (h, w) } else { (w, h) };
    let pieces = Rc::new(Count::new(0));
    let font = Font::new(Ligatures(Unifont::new(CELL_H), Rc::clone(&pieces)));
    let mut r = Renderer::new(font, w, h, config);
    assert_eq!(r.grid_size(), (COLS, ROWS), "the display holds the grid");
    #[cfg(feature = "filters")]
    set_look(&mut r, look);
    #[cfg(not(feature = "filters"))]
    let Look::Plain = look;
    let mut canvas = Canvas::new(w, h, 0);
    let frame = t.screen().frame(t.palette(), Age::NEVER);
    let state = DrawState {
        cursor_on: true,
        background: t.palette().bg(),
        ..DrawState::default()
    };
    // one redraw fills the glyph cache before the timed ones
    r.draw(&frame, &mut canvas, 0, &state);
    let mut cells = 0;
    let mut times: Vec<f64> = (0..reps)
        .map(|_| {
            let start = Instant::now();
            cells = r.draw(&frame, &mut canvas, 0, &state).stats.cells;
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    times.sort_by(f64::total_cmp);
    (times, pieces.get(), cells)
}

/// The scroll benchmarks, in the order they run.
const SCROLLS: [&str; 7] = [
    "scroll",
    "region",
    "alternate",
    "il",
    "dl",
    "one-row",
    "every-row",
];

/// The displays the scroll benchmarks draw on, in pixels.
const DISPLAYS: [(u32, u32); 2] = [(1024, 768), (1920, 1080)];

/// The row, counted from 0, that `il`, `dl` and `one-row` change.
const ROW: usize = 9;

/// Frames drawn before the timed ones, so the caches are full.
const WARM: usize = 20;

/// A way the console draws a frame on the CPU path.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    /// The renderer's plain draw, which draws every row the frame marks.
    Redraw,
    /// The copy, over a ring of drawn rows in system memory.
    #[cfg(feature = "scroll-pan")]
    Copy,
    /// The pan, a window over a display buffer taller than the screen.
    #[cfg(feature = "scroll-pan")]
    Pan,
}

impl Way {
    const ALL: &[Self] = &[
        Self::Redraw,
        #[cfg(feature = "scroll-pan")]
        Self::Copy,
        #[cfg(feature = "scroll-pan")]
        Self::Pan,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Redraw => "redraw",
            #[cfg(feature = "scroll-pan")]
            Self::Copy => "copy",
            #[cfg(feature = "scroll-pan")]
            Self::Pan => "pan",
        }
    }
}

/// Row `y` of a scroll benchmark's screen, `cols` cells of words in one of
/// eight colors, which `k` shifts.
fn colored(y: usize, k: usize, cols: usize) -> String {
    format!("\x1b[3{}m{}", (y + k) % 8, words(y + k, cols))
}

/// A terminal of `cols` by `rows` cells for the scroll benchmark `name`,
/// every row filled, with the margins and the screen its change needs.
fn scroll_screen(name: &str, cols: usize, rows: usize) -> Terminal {
    let mut t = Terminal::new(cols, rows, 1000);
    if name == "alternate" {
        t.input(b"\x1b[?1049h");
    }
    for y in 0..rows {
        t.input(format!("\x1b[{};1H{}", y + 1, colored(y, 0, cols)).as_bytes());
    }
    if name == "region" {
        // the margins leave the bottom row out, as a status line
        t.input(format!("\x1b[1;{}r", rows - 1).as_bytes());
    }
    t
}

/// Makes the change of the scroll benchmark `name` for frame `k`. A line
/// that comes in is written one cell short of the right edge, so the
/// cursor never waits to wrap.
fn scroll_change(t: &mut Terminal, name: &str, cols: usize, rows: usize, k: usize) {
    let line = colored(k, k, cols - 1);
    let bytes = match name {
        "scroll" | "alternate" => format!("\x1b[{rows};1H\r\n{line}"),
        "region" => format!("\x1b[{};1H\r\n{line}", rows - 1),
        "il" => format!("\x1b[{};1H\x1b[L{line}", ROW + 1),
        "dl" => format!("\x1b[{};1H\x1b[M\x1b[{rows};1H{line}", ROW + 1),
        "one-row" => format!("\x1b[{};1H{}", ROW + 1, colored(ROW, k, cols)),
        "every-row" => (0..rows)
            .map(|y| format!("\x1b[{};1H{}", y + 1, colored(y, k, cols)))
            .collect(),
        _ => unreachable!("{name}"),
    };
    t.input(bytes.as_bytes());
}

/// The moves the scroll record holds after one change of the scroll
/// benchmark `name`, as top row, bottom row, rows moved up, and whether
/// the move is of the whole main screen.
fn expected_moves(name: &str, rows: usize) -> Vec<(usize, usize, isize, bool)> {
    let bottom = rows - 1;
    match name {
        "scroll" => vec![(0, bottom, 1, true)],
        "region" => vec![(0, bottom - 1, 1, false)],
        "alternate" => vec![(0, bottom, 1, false)],
        "il" => vec![(ROW, bottom, -1, false)],
        "dl" => vec![(ROW, bottom, 1, false)],
        _ => Vec::new(),
    }
}

/// Draws `frame` the way `way` draws, into `target`, a buffer `age` frames
/// old, as the console's head does: the copy and the pan get the count of
/// rows the frame's scroll record states, and draw whole when the frame is
/// the first or the record cannot say.
fn draw_way<'r>(
    r: &'r mut Renderer<Unifont>,
    way: Way,
    frame: &Frame<'_>,
    target: &mut Canvas,
    age: u32,
    state: &DrawState,
) -> Drawn<'r> {
    #[cfg(feature = "scroll-pan")]
    let (scrolled, whole) = {
        let scrolled = frame.scrolled();
        let n = scrolled.and_then(|n| i64::try_from(n).ok()).unwrap_or(0);
        (n, age == 0 || scrolled.is_none())
    };
    match way {
        Way::Redraw => r.draw(frame, target, age, state),
        #[cfg(feature = "scroll-pan")]
        Way::Copy => r.draw_copy(frame, target, age, state, scrolled, whole),
        #[cfg(feature = "scroll-pan")]
        Way::Pan => r.draw_pan(frame, target, age, state, scrolled, whole).0,
    }
}

/// The milliseconds each of `reps` frames of the scroll benchmark `name`
/// takes to draw the way `way` on a display of `w` by `h` pixels, sorted,
/// and the cells each drew, sorted.
fn time_scroll(name: &str, (w, h): (u32, u32), way: Way, reps: usize) -> (Vec<f64>, Vec<u32>) {
    let mut r = Renderer::new(Font::new(Unifont::new(CELL_H)), w, h, Config::default());
    let (cols, rows) = r.grid_size();
    let mut t = scroll_screen(name, cols, rows);
    let state = DrawState {
        cursor_on: true,
        background: t.palette().bg(),
        ..DrawState::default()
    };
    #[cfg(feature = "scroll-pan")]
    let (bw, bh) = if way == Way::Pan {
        r.pan_buffer_size()
    } else {
        (w, h)
    };
    #[cfg(not(feature = "scroll-pan"))]
    let (bw, bh) = (w, h);
    let mut canvas = Canvas::new(bw, bh, 0);
    let want = expected_moves(name, rows);
    let mut since = Age::NEVER;
    let (mut times, mut cells) = (Vec::new(), Vec::new());
    for k in 0..=WARM + reps {
        if k > 0 {
            scroll_change(&mut t, name, cols, rows, k);
        }
        let frame = t.screen().frame(t.palette(), since);
        if k > 0 {
            let moves: Vec<_> = frame
                .moves()
                .expect("the scroll record holds the frame's moves")
                .map(|m| (m.top, m.bottom, m.n, m.counted))
                .collect();
            assert_eq!(moves, want, "{name}: the moves of frame {k}");
        }
        let age = u32::from(k > 0);
        let start = Instant::now();
        let drawn = draw_way(&mut r, way, &frame, &mut canvas, age, &state);
        let took = start.elapsed().as_secs_f64() * 1e3;
        if k > WARM {
            times.push(took);
            cells.push(drawn.stats.cells);
        }
        drop(frame);
        since = t.screen_mut().checkpoint();
    }
    times.sort_by(f64::total_cmp);
    cells.sort_unstable();
    (times, cells)
}

fn main() {
    let mut names = Vec::new();
    let mut reps = 30;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--reps" {
            reps = args.next().and_then(|n| n.parse().ok()).expect("--reps N");
        } else {
            names.push(a);
        }
    }
    assert!(reps > 0, "--reps must be at least 1");
    let on = |on: bool| if on { "on" } else { "off" };
    println!(
        "full redraws on {COLS}×{ROWS} cells of {CELL_W}×{CELL_H}; scrolls at 1024×768 and 1920×1080; features bidi {}, filters {}, scroll-pan {}",
        on(cfg!(feature = "bidi")),
        on(cfg!(feature = "filters")),
        on(cfg!(feature = "scroll-pan")),
    );
    println!("benchmark   variant           reps  ms/frame (median, min-max)  cells");
    let picked = |name: &str| {
        names.is_empty()
            || names
                .iter()
                .any(|n| n == name || (n == "scrolls" && SCROLLS.contains(&name)))
    };
    for name in ["text", "equals", "arrows", "spaced", "underlined", "crt"] {
        if !picked(name) {
            continue;
        }
        let t = screen(if name == "crt" { "text" } else { name });
        let (normal, right) = (Orientation::Normal, Orientation::Right);
        let variants: Vec<(bool, Orientation, Look, &str)> = match name {
            "underlined" => vec![
                (false, normal, Look::Plain, "upright"),
                (false, right, Look::Plain, "turned right"),
            ],
            "crt" => vec![
                (false, normal, Look::Plain, "plain"),
                #[cfg(feature = "filters")]
                (false, normal, Look::Crt, "scan+mask"),
                #[cfg(feature = "filters")]
                (false, normal, Look::Table, "table"),
                #[cfg(feature = "filters")]
                (false, normal, Look::CrtTable, "scan+mask+tbl"),
                (false, right, Look::Plain, "plain right"),
                #[cfg(feature = "filters")]
                (false, right, Look::Crt, "s+m right"),
            ],
            _ => vec![
                (false, normal, Look::Plain, "ligatures off"),
                (true, normal, Look::Plain, "ligatures on"),
            ],
        };
        for (ligatures, orientation, look, label) in variants {
            let (times, pieces, cells) = time(&t, ligatures, orientation, look, reps);
            let joins = cfg!(feature = "bidi") && ligatures && name == "spaced";
            assert_eq!(pieces > 0, joins, "{name}: ligature pieces drawn");
            report(name, label, &times, cells);
        }
    }
    for name in SCROLLS {
        if !picked(name) {
            continue;
        }
        for display in DISPLAYS {
            for &way in Way::ALL {
                let (times, cells) = time_scroll(name, display, way, reps);
                let label = format!("{} {}×{}", way.name(), display.0, display.1);
                report(name, &label, &times, cells[cells.len() / 2]);
            }
        }
    }
}

/// Prints one line of figures: the median, the fastest and the slowest of
/// `times`, sorted, and the cells a frame drew.
fn report(name: &str, label: &str, times: &[f64], cells: u32) {
    let (lo, mid, hi) = (times[0], times[times.len() / 2], times[times.len() - 1]);
    let reps = times.len();
    println!("{name:<11} {label:<16}  {reps:4}  {mid:7.3} ({lo:.3}-{hi:.3})  {cells:>11}");
}
