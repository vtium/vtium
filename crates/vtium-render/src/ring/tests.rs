//! The ring's tests: a frame shown by the pan or the copy equals the
//! frame drawn the redraw way, pixel for pixel, at every start of the
//! window, across the ring's end, at buffer ages 0 to 6, in all four
//! orientations and with narrow and wide borders; the pan's damage holds
//! every pixel it writes; a twin is drawn only when a window shows it; a
//! scroll draws only the border it shows anew; a frame drawn whole puts
//! the window at rest; an overlay drawn over the window goes with its
//! lines, also over a frame that changes nothing and in random runs; a
//! joined syllable changed in one cell during a scroll draws every piece;
//! the moves of a range of rows, inside margins, on the alternate screen,
//! IL and DL, alone or between scrolls of the whole screen, show what the
//! redraw draws, with the ink across the range's edges and pictures inside
//! the range or cut by it; and, at 1366×768, a one-line scroll draws only
//! the rows that came in, a move of a range of rows draws one row in the
//! copy, and a screen rewritten in place writes no more than the redraw
//! way.
#![expect(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a test fails by panicking, on small numbers it picks"
)]

use vtium_font::{Font, Unifont};
use vtium_term::{
    Age, Color, Cursor, Damage, Frame, Glyph, Line, LineId, Palette, Rgb, Style, Width,
};

use crate::{
    Canvas, Config, DrawState, Orientation, PartialRow, Placement, Renderer, Target, TestInk,
};

/// Where the renderers of a test place the grid. Each test runs on its own
/// thread, so a test that runs its steps under each placement sets it
/// through [`placed`] and leaves every other test at the bottom, with the
/// rows of history in the spare lines.
mod placing {
    use core::cell::Cell;

    use crate::{PartialRow, Placement};

    std::thread_local! {
        pub(super) static PLACED: Cell<Placement> =
            const { Cell::new(Placement::Bottom(PartialRow::History)) };
        /// The spatial filters the renderers this thread makes draw on
        /// the CPU path, none but in the test that sets them.
        #[cfg(feature = "filters")]
        pub(super) static FILTERS: core::cell::RefCell<Vec<crate::filter::CpuSpatial>> =
            const { core::cell::RefCell::new(Vec::new()) };
    }
}

/// The placement the renderers this thread makes take.
fn placement() -> Placement {
    placing::PLACED.with(core::cell::Cell::get)
}

/// Runs `f` with the renderers this thread makes placing the grid as `p`
/// says.
fn placed<R>(p: Placement, f: impl FnOnce() -> R) -> R {
    let was = placing::PLACED.with(|c| c.replace(p));
    let out = f();
    placing::PLACED.with(|c| c.set(was));
    out
}

const COLS: usize = 6;
const ROWS: usize = 4;

/// A display's size, along the axis the rows run down and across it.
#[derive(Clone, Copy, Debug)]
struct Shape {
    along: u32,
    across: u32,
}

/// 4 rows of 16 pixels and 7 spare lines, which lie above the grid and are
/// thinner than a row; 6 cells of 8 pixels and 5 spare columns across.
const TIGHT: Shape = Shape {
    along: 4 * 16 + 7,
    across: 6 * 8 + 5,
};

/// 6 rows fit, and the grid's 4 rows leave 42 spare lines above them, more
/// than two rows; 20 spare columns on each side across.
const WIDE: Shape = Shape {
    along: 4 * 16 + 42,
    across: 6 * 8 + 40,
};
/// The grid's 4 rows leave 32 spare lines above them, two whole rows, so
/// the topmost row the spare lines show takes the ink of the hidden row
/// above it where it shows.
const FULL: Shape = Shape {
    along: 4 * 16 + 32,
    across: 6 * 8 + 5,
};

/// What a buffer holds before anything is drawn into it, so that a pixel
/// the ring should have drawn and did not shows.
const UNDRAWN: u32 = 0x00ab_cdef;
/// A glyph whose ink reaches 6 pixels into the row above and the row
/// below, so that the rows around a scroll trade ink.
const TALL: char = '¦';
/// A glyph whose ink reaches 3 pixels into the cells on both sides, which
/// it keeps inside its own cell while the cursor stands on it.
const SIDE: char = '¤';

const TURNS: [Orientation; 4] = [
    Orientation::Normal,
    Orientation::Right,
    Orientation::UpsideDown,
    Orientation::Left,
];

fn display(o: Orientation, s: Shape) -> (u32, u32) {
    match o.turned() {
        true => (s.along, s.across),
        false => (s.across, s.along),
    }
}

fn renderer(o: Orientation, s: Shape) -> Renderer<Unifont> {
    let (w, h) = display(o, s);
    let config = Config {
        orientation: o,
        placement: placement(),
        ..Config::default()
    };
    let mut r = Renderer::new(Font::new(Unifont::new(16)), w, h, config);
    #[cfg(feature = "filters")]
    placing::FILTERS.with_borrow(|f| r.set_spatial_cpu(f));
    let pixels = [255u8; 2 * 28];
    r.keep_glyph_for_test(
        TALL,
        TestInk {
            left: 3,
            top: -6,
            width: 2,
            height: 28,
            pixels: &pixels,
        },
    );
    let pixels = [255u8; 14 * 10];
    r.keep_glyph_for_test(
        SIDE,
        TestInk {
            left: -3,
            top: 3,
            width: 14,
            height: 10,
            pixels: &pixels,
        },
    );
    r
}

/// A console's lines, the view over them, and what the next frame shows.
struct Term {
    lines: Vec<Line>,
    /// The key each line of `lines` anchors its pictures by: a line keeps
    /// its key as a move of a range of rows carries it.
    keys: Vec<u64>,
    /// The number the next new line is made with, and the key it takes
    /// one past it.
    next: usize,
    /// The alternate screen's lines while it shows, which hold no picture
    /// and have no history above them.
    alt: Option<Vec<Line>>,
    /// Makes the line with the given number.
    make: fn(usize) -> Line,
    top: usize,
    palette: Palette,
    cursor: Cursor,
    /// The cursor's blink phase: false while it is off.
    cursor_on: bool,
    pointer: Option<(u32, u32)>,
    /// How many rows of history above the screen the frame holds, where
    /// they exist, as the terminal hands them to a build with `scroll-pan`.
    above: usize,
    #[cfg(feature = "images")]
    store: vtium_image::Store,
    /// The pictures placed so far.
    #[cfg(feature = "images")]
    pictures: u32,
}

/// What a step of a test does to the console.
#[derive(Clone, Copy, Debug)]
enum Step {
    /// The view moves this many lines down the output, or up when
    /// negative; new lines are written as the view passes the last.
    Scroll(i64),
    /// A cell of the screen is written again in place.
    Write(usize, usize, char),
    /// The cursor moves to a row and column.
    Cursor(usize, usize),
    /// The arrow drawn in software moves to a pixel of the grid, or hides.
    Pointer(Option<(u32, u32)>),
    /// Every cell changes, as a switch to the alternate screen does.
    Whole,
    /// The cursor's blink phase turns on or off.
    Blink(bool),
    /// A new picture two rows tall is placed on a row of the screen, from
    /// its fourth column; nothing in a build without `images`.
    Picture(usize),
    /// The frame holds this many rows of history above the screen from
    /// now on, as after `CSI 3 J` clears the scrollback, with no change
    /// to the screen's cells.
    Held(usize),
    /// The screen's rows from the first row given to the second move this
    /// many rows up, or down when negative, while the rows outside them
    /// stay, as a scroll inside the top and bottom margins does and any
    /// scroll on the alternate screen; new lines come in at the range's
    /// other edge. On the main screen the view stands at the newest
    /// output.
    Region(usize, usize, i64),
    /// IL: this many lines are inserted at a row, which moves the rows
    /// from there to the bottom down.
    Insert(usize, usize),
    /// DL: this many lines are deleted at a row, which moves the rows
    /// below them up to it.
    Delete(usize, usize),
    /// A reverse index on the main screen's top row, or SD with the
    /// margins at the screen's edges, moves every row of the screen down
    /// this many rows: new lines come in at the top and the bottom lines
    /// go. No line comes out of the history, so the rows above the screen
    /// stay, and the screen records it as a move of the range of every
    /// row, which leaves the count as it was. The view stands at the
    /// newest output.
    Reverse(usize),
    /// The alternate screen shows, with new lines, or the main screen
    /// shows again: every cell changes.
    Alternate(bool),
    /// The steps in turn, in one frame.
    Many(&'static [Step]),
    /// Nothing changes.
    Still,
}

fn line(n: usize) -> Line {
    let mut l = Line::new(LineId::new(n as u64 + 1), COLS);
    let fg = Rgb::new(0xc0, (n * 40) as u8, 0x40);
    let bg = Rgb::new((n * 23) as u8, 0x10, 0x20);
    let style = Style {
        fg: Color::Rgb(fg),
        bg: Color::Rgb(bg),
        ..Style::DEFAULT
    };
    let text: Vec<char> = format!("{n:02}{TALL}g{}Q", (b'a' + (n % 26) as u8) as char)
        .chars()
        .collect();
    for (col, &c) in text.iter().enumerate().take(COLS) {
        l.write(col, Glyph::Char(c), Width::Narrow, &style, None);
    }
    l
}

/// A line of [`plain_line`]'s letters, with a letter whose ink reaches
/// into the rows above and below on every third line only, so that a line
/// that leaves a range of rows, one that comes in and the lines beside the
/// range's edges each may or may not send ink across.
fn sparse_line(n: usize) -> Line {
    let mut l = plain_line(n);
    if n.is_multiple_of(3) {
        let style = Style {
            fg: Color::Rgb(Rgb::new(0x30, 0xe0, (n * 50) as u8)),
            bg: Color::Rgb(Rgb::new((n * 23) as u8, 0x10, 0x20)),
            ..Style::DEFAULT
        };
        l.write(n % COLS, Glyph::Char(TALL), Width::Narrow, &style, None);
    }
    l
}

/// A line whose letters keep their ink inside their cells.
fn plain_line(n: usize) -> Line {
    let mut l = Line::new(LineId::new(n as u64 + 1), COLS);
    let style = Style {
        fg: Color::Rgb(Rgb::new(0xc0, (n * 40) as u8, 0x40)),
        bg: Color::Rgb(Rgb::new((n * 23) as u8, 0x10, 0x20)),
        ..Style::DEFAULT
    };
    for col in 0..COLS {
        let c = (b'a' + ((n + col) % 26) as u8) as char;
        l.write(col, Glyph::Char(c), Width::Narrow, &style, None);
    }
    l
}

impl Term {
    /// A console of [`line`]s with a picture, the cursor and the arrow.
    fn new() -> Term {
        let t = Term::with(line);
        #[cfg(feature = "images")]
        let t = {
            let mut t = t;
            t.place_picture(1, 2);
            t
        };
        t
    }

    /// A console of the lines `make` makes, with no picture, its cursor
    /// on the last row's third cell and the arrow over the grid.
    fn with(make: fn(usize) -> Line) -> Term {
        let mut colors = [Rgb::default(); 256];
        for (i, c) in colors.iter_mut().enumerate() {
            *c = Rgb::new(i as u8, (i * 3) as u8, (i * 7) as u8);
        }
        Term {
            lines: (0..ROWS).map(make).collect(),
            keys: (1..=ROWS as u64).collect(),
            next: ROWS,
            alt: None,
            make,
            top: 0,
            palette: Palette::new(colors, Rgb::new(0xc0, 0xc0, 0xc0), Rgb::new(0, 0, 0x30)),
            cursor: Cursor {
                row: ROWS - 1,
                col: 2,
                visible: true,
                ..Cursor::default()
            },
            cursor_on: true,
            pointer: Some((13, 21)),
            above: 0,
            #[cfg(feature = "images")]
            store: vtium_image::Store::new(),
            #[cfg(feature = "images")]
            pictures: 0,
        }
    }

    /// A new picture two rows tall on the screen's line `row`, from its
    /// column `col`.
    #[cfg(feature = "images")]
    fn place_picture(&mut self, row: u32, col: u32) {
        use vtium_image::{NewImage, Place, Protocol, Rows, Screens};
        self.store.set_limit(1 << 24);
        let (screen, above) = self.keys();
        let screens = || Screens {
            main: Rows {
                screen: &screen,
                above: &above,
            },
            alt: Rows::default(),
        };
        let (w, h) = (16u32, 32u32);
        let new = NewImage {
            protocol: Protocol::KITTY,
            width: w,
            height: h,
            pixels: (0..w * h)
                .map(|i| 0xff00_0000 | (i * 7919 + self.pictures * 0x1234) & 0x00ff_ffff)
                .collect(),
            id: self.pictures + 1,
            number: 0,
            transient: false,
            opaque: None,
        };
        let image = self
            .store
            .add_image(new, None, screens())
            .expect("the store takes the image");
        let place = Place {
            col,
            row,
            ..Place::default()
        };
        self.store
            .place(image, place, screens(), COLS)
            .expect("the store places it");
        self.pictures += 1;
    }

    /// The keys of the lines on the screen, and of those above it, newest
    /// first.
    #[cfg(feature = "images")]
    fn keys(&self) -> (Vec<vtium_image::LineKey>, Vec<vtium_image::LineKey>) {
        let key = |i: usize| vtium_image::LineKey::new(self.keys[i]);
        let screen = (self.top..self.top + ROWS).map(key).collect();
        let above = (0..self.top).rev().map(key).collect();
        (screen, above)
    }

    /// A new line, and the key it anchors its pictures by.
    fn new_line(&mut self) -> (Line, u64) {
        let n = self.next;
        self.next += 1;
        ((self.make)(n), n as u64 + 1)
    }

    /// Moves the screen's rows from `top` to `bottom` by `n` rows, up when
    /// positive, as [`Step::Region`] says, marking the move in `d`.
    fn move_rows(&mut self, (top, bottom): (usize, usize), n: i64, d: &mut Damage) {
        let k = (n.unsigned_abs() as usize).min(bottom + 1 - top);
        let mut fresh: Vec<(Line, u64)> = (0..k).map(|_| self.new_line()).collect();
        match &mut self.alt {
            Some(alt) => {
                let rows = &mut alt[top..=bottom];
                match n > 0 {
                    true => rows.rotate_left(k),
                    false => rows.rotate_right(k),
                }
                let at = if n > 0 { bottom + 1 - k } else { top };
                for (i, (l, _)) in fresh.drain(..).enumerate() {
                    alt[at + i] = l;
                }
            }
            None => {
                assert_eq!(
                    self.top + ROWS,
                    self.lines.len(),
                    "a move of a range of rows on the main screen with the view at the newest output"
                );
                let (a, b) = (self.top + top, self.top + bottom);
                match n > 0 {
                    true => {
                        self.lines[a..=b].rotate_left(k);
                        self.keys[a..=b].rotate_left(k);
                    }
                    false => {
                        self.lines[a..=b].rotate_right(k);
                        self.keys[a..=b].rotate_right(k);
                    }
                }
                let at = if n > 0 { b + 1 - k } else { a };
                for (i, (l, key)) in fresh.drain(..).enumerate() {
                    self.lines[at + i] = l;
                    self.keys[at + i] = key;
                }
            }
        }
        // the scroll record moves the range's ages with its lines, and
        // logs the move beside the count, as the screen does
        d.move_rows(top..bottom + 1, k, n > 0);
    }

    /// Applies `step`, marking in `d` what it changes; returns the lines
    /// the screen moved up and whether the frame changes every cell.
    fn apply(&mut self, step: Step, d: &mut Damage) -> (i64, bool) {
        match step {
            Step::Scroll(n) => {
                assert!(self.alt.is_none(), "the view scrolls on the main screen");
                let top = (self.top as i64 + n).max(0) as usize;
                let n = top as i64 - self.top as i64;
                self.top = top;
                while self.lines.len() < self.top + ROWS {
                    let (l, key) = self.new_line();
                    self.lines.push(l);
                    self.keys.push(key);
                }
                // the scroll record moves the view's ages with its lines
                // and marks the rows that came in, as the screen's view does
                let k = n.unsigned_abs() as usize;
                match n > 0 {
                    true => d.scroll_up(k),
                    false => d.scroll_down(k),
                }
                return (n, false);
            }
            Step::Write(row, col, c) => {
                let style = Style {
                    fg: Color::Rgb(Rgb::new(0xff, 0xff, 0)),
                    bg: Color::Rgb(Rgb::new(0x40, 0, (col * 30) as u8)),
                    ..Style::DEFAULT
                };
                let l = match &mut self.alt {
                    Some(alt) => &mut alt[row],
                    None => &mut self.lines[self.top + row],
                };
                l.write(col, Glyph::Char(c), Width::Narrow, &style, None);
                d.mark_cell(row, col);
            }
            Step::Cursor(row, col) => {
                self.cursor.row = row;
                self.cursor.col = col;
            }
            Step::Pointer(p) => self.pointer = p,
            Step::Whole => {
                d.mark_all();
                return (0, true);
            }
            Step::Blink(on) => self.cursor_on = on,
            Step::Picture(row) => {
                #[cfg(feature = "images")]
                self.place_picture(row as u32, 3);
                #[cfg(not(feature = "images"))]
                let _ = row;
            }
            Step::Held(n) => self.above = n,
            Step::Region(top, bottom, n) => self.move_rows((top, bottom), n, d),
            Step::Insert(row, n) => self.move_rows((row, ROWS - 1), -(n as i64), d),
            Step::Delete(row, n) => self.move_rows((row, ROWS - 1), n as i64, d),
            Step::Reverse(n) => self.move_rows((0, ROWS - 1), -(n as i64), d),
            Step::Alternate(on) => {
                self.alt = match on {
                    true => Some((0..ROWS).map(|_| self.new_line().0).collect()),
                    false => None,
                };
                d.mark_all();
                return (0, true);
            }
            Step::Many(steps) => {
                let (mut scrolled, mut whole) = (0, false);
                for &step in steps {
                    let (n, w) = self.apply(step, d);
                    scrolled += n;
                    whole |= w;
                }
                return (scrolled, whole);
            }
            Step::Still => {}
        }
        (0, false)
    }

    fn frame<'a>(&'a self, d: &'a Damage, since: Age) -> Frame<'a> {
        if let Some(alt) = &self.alt {
            // the alternate screen holds no picture here, and no row of
            // history lies above it
            let f = Frame::new(
                alt.iter().collect(),
                d,
                &self.palette,
                since,
                self.cursor,
                false,
            );
            return f.with_rows_beyond(Vec::new(), Vec::new());
        }
        let lines = self.lines[self.top..self.top + ROWS].iter().collect();
        let f = Frame::new(lines, d, &self.palette, since, self.cursor, false);
        #[cfg(feature = "images")]
        let f = {
            let (screen, above) = self.keys();
            let rows = vtium_image::Rows {
                screen: &screen,
                above: &above,
            };
            f.with_placements(self.store.frame(rows, COLS))
        };
        // the rows of history above the screen, and the pictures on every
        // row the frame holds, whole, each row counted from the screen's top
        let first = self.top.saturating_sub(self.above);
        let f = f.with_rows_beyond(self.lines[first..self.top].iter().collect(), Vec::new());
        #[cfg(feature = "images")]
        let f = {
            let key = |i: usize| vtium_image::LineKey::new(self.keys[i]);
            let held: Vec<_> = (first..self.top + ROWS).map(key).collect();
            let above: Vec<_> = (0..first).rev().map(key).collect();
            let rows = vtium_image::Rows {
                screen: &held,
                above: &above,
            };
            let up = (self.top - first) as i64;
            let all = self.store.frame(rows, COLS);
            f.with_placements_beyond(
                all.into_iter()
                    .map(|p| vtium_image::FramePlacement {
                        row: p.row - up,
                        ..p
                    })
                    .collect(),
            )
        };
        f
    }

    fn state(&self) -> DrawState {
        DrawState {
            cursor_on: self.cursor_on,
            background: self.palette.bg(),
            pointer: self.pointer,
            ..DrawState::default()
        }
    }
}

/// The display's pixels that the window starting at `src` shows of the
/// pan's buffer `c`.
fn window(c: &Canvas, o: Orientation, s: Shape, src: u32) -> Canvas {
    let (w, h) = display(o, s);
    let mut out = Canvas::new(w, h, 0);
    for y in 0..h {
        let row: Vec<u32> = (0..w)
            .map(|x| match o.turned() {
                true => c.pixel(src + x, y),
                false => c.pixel(x, src + y),
            })
            .map(|p| p.expect("the window lies inside the buffer"))
            .collect();
        out.write(0, y, &row);
    }
    out
}

/// Where `a` and `b` first differ, for a failure's message.
fn first_difference(a: &Canvas, b: &Canvas) -> Option<(u32, u32, u32, u32)> {
    (0..a.height())
        .flat_map(|y| (0..a.width()).map(move |x| (x, y)))
        .find_map(|(x, y)| {
            let (p, q) = (a.pixel(x, y)?, b.pixel(x, y)?);
            (p != q).then_some((x, y, p, q))
        })
}

/// The frame drawn the redraw way into a new buffer.
fn redrawn(o: Orientation, s: Shape, frame: &Frame<'_>, state: &DrawState) -> Canvas {
    let (w, h) = display(o, s);
    let mut c = Canvas::new(w, h, UNDRAWN);
    renderer(o, s).draw(frame, &mut c, 0, state);
    c
}

/// A display's buffers taken in turn, and the age of each as it comes.
struct Buffers {
    canvases: Vec<Canvas>,
    held: Vec<u64>,
    frames: u64,
    next: usize,
}

impl Buffers {
    /// `n` buffers of `w` by `h`, or with `n` of 0 a new buffer for each
    /// frame, whose age is always 0.
    fn new(n: usize, (w, h): (u32, u32)) -> Buffers {
        Buffers {
            canvases: (0..n.max(1)).map(|_| Canvas::new(w, h, UNDRAWN)).collect(),
            held: vec![0; n],
            frames: 0,
            next: 0,
        }
    }

    /// The buffer to draw next and its age.
    fn take(&mut self) -> (usize, u32) {
        if self.held.is_empty() {
            let (w, h) = (self.canvases[0].width(), self.canvases[0].height());
            self.canvases[0] = Canvas::new(w, h, UNDRAWN);
            return (0, 0);
        }
        let i = self.next;
        let age = match self.held[i] {
            0 => 0,
            h => (self.frames - h + 1) as u32,
        };
        (i, age)
    }

    /// The buffer `i` was drawn, and swapped when `damaged`.
    fn drawn(&mut self, i: usize, damaged: bool) {
        if damaged && !self.held.is_empty() {
            self.frames += 1;
            self.held[i] = self.frames;
            self.next = (i + 1) % self.held.len();
        }
    }
}

/// A run of scrolls up and down, past the ring's end and back, with
/// writes in place, the cursor and the arrow moving, the cursor's blink
/// phase off, six frames that change cells in place, and pictures that
/// cross the ring's end both ways.
fn steps() -> Vec<Step> {
    let mut s = vec![Step::Write(0, 0, 'x')];
    for i in 0..12 {
        s.push(Step::Scroll(1));
        if i % 3 == 1 {
            s.push(Step::Write(i % ROWS, (i * 2) % COLS, 'W'));
        }
        if i % 4 == 2 {
            s.push(Step::Cursor(ROWS - 1, i % COLS));
            s.push(Step::Pointer(Some((
                ((i * 7) % 48) as u32,
                ((i * 11) % 64) as u32,
            ))));
        }
    }
    s.extend(range_moves());
    s.extend([
        Step::Scroll(2),
        Step::Scroll(-1),
        Step::Write(1, 3, TALL),
        Step::Scroll(-1),
        Step::Scroll(-2),
        Step::Pointer(None),
        Step::Scroll(1),
        Step::Write(2, 1, 'Z'),
        Step::Scroll(3),
        Step::Pointer(Some((40, 2))),
        Step::Scroll(-3),
        Step::Scroll(1),
        Step::Scroll(1),
    ]);
    // the cursor stands on a letter whose ink passes its sides, which
    // keeps that ink inside its cell, and its blink phase turns off; the
    // line then moves down a row, away from the cursor, while the phase
    // stays off, so only the cursor's last place in either phase says
    // that letter's ink now reaches its neighbours; seven times, so that
    // the window stands at each of its starts once, as a row whose twin
    // the window shows is drawn whole
    // the arrow hides, since the cells it covers are drawn again anyway
    s.extend([Step::Pointer(None), Step::Cursor(1, 4), Step::Blink(false)]);
    for _ in 0..7 {
        s.extend([Step::Write(1, 4, SIDE), Step::Scroll(-1), Step::Scroll(2)]);
    }
    s.push(Step::Blink(true));
    // six frames that each change a cell in place, more than the copy's
    // log keeps, so a buffer six frames old lacks changes the log forgot
    s.extend([
        Step::Write(0, 1, 'A'),
        Step::Write(1, 5, 'B'),
        Step::Write(2, 0, 'C'),
        Step::Write(3, 3, 'D'),
        Step::Write(0, 4, 'E'),
        Step::Write(2, 5, 'F'),
    ]);
    // a new picture on each of seven scrolls up, then seven scrolls down,
    // as many as the wide display's ring has slots, so that pictures show
    // while the window passes the ring's end both ways
    for _ in 0..7 {
        s.push(Step::Picture(2));
        s.push(Step::Scroll(1));
    }
    s.extend([Step::Scroll(-1); 7]);
    // pictures in a range of rows that moves: wholly inside it, so that
    // the picture moves with its rows, and cut by its edge; then a reverse
    // index on the top row moves them down with every row of the screen
    s.extend([
        Step::Scroll(7),
        Step::Picture(1),
        Step::Region(0, 2, 1),
        Step::Region(0, 2, -1),
        Step::Picture(2),
        Step::Region(1, 3, 1),
        Step::Region(0, 1, 1),
        Step::Insert(1, 1),
        Step::Delete(0, 2),
        Step::Reverse(1),
    ]);
    s
}

/// Moves of a range of rows on the main screen with the view at the
/// newest output: scrolls inside margins up and down, with the top margin
/// on the screen's top row and below it, IL and DL, a move that brings in
/// every row of its range, a move with a write in the same frame, moves
/// between scrolls of the whole screen in one frame, a reverse index on
/// the top row and SD of every row, alone, with a write, and before and
/// after line feeds in one frame; then the alternate
/// screen, its scrolls of every row and of a range, IL and DL there, and
/// back to the main screen.
fn range_moves() -> Vec<Step> {
    vec![
        Step::Region(1, 2, 1),
        Step::Region(0, 2, 1),
        Step::Region(1, 3, -1),
        Step::Region(0, 2, -2),
        Step::Insert(1, 1),
        Step::Delete(2, 1),
        Step::Insert(0, 2),
        Step::Delete(0, 1),
        Step::Region(1, 2, 2),
        Step::Many(&[Step::Region(1, 2, 1), Step::Write(1, 2, 'R')]),
        Step::Many(&[Step::Scroll(1), Step::Region(0, 2, 1), Step::Scroll(1)]),
        Step::Many(&[Step::Region(1, 3, -1), Step::Scroll(1), Step::Delete(1, 1)]),
        Step::Reverse(1),
        Step::Many(&[Step::Scroll(1), Step::Reverse(1)]),
        Step::Many(&[Step::Reverse(1), Step::Scroll(1)]),
        Step::Many(&[Step::Reverse(1), Step::Write(0, 1, 'v')]),
        Step::Reverse(2),
        Step::Many(&[Step::Scroll(2), Step::Reverse(1), Step::Scroll(1)]),
        Step::Alternate(true),
        Step::Region(0, 3, 1),
        Step::Region(0, 3, -2),
        Step::Write(1, 1, 'q'),
        Step::Region(1, 2, 1),
        Step::Insert(1, 1),
        Step::Delete(0, 2),
        Step::Many(&[Step::Region(0, 3, 1), Step::Region(1, 3, 1)]),
        Step::Alternate(false),
    ]
}

/// What a run saw besides the frames it compared.
struct Seen {
    /// Where each frame's window started.
    starts: Vec<u32>,
    /// Whether a frame that shows a picture scrolled up past the ring's
    /// end, and whether one scrolled down past it.
    #[cfg(feature = "images")]
    pictures_cross: (bool, bool),
}

/// A target that records each write into it.
struct Recorded<'a> {
    canvas: &'a mut Canvas,
    writes: Vec<(u32, u32, u32)>,
}

impl Target for Recorded<'_> {
    fn write(&mut self, x: u32, y: u32, pixels: &[u32]) {
        self.writes.push((x, y, pixels.len() as u32));
        self.canvas.write(x, y, pixels);
    }
}

/// Checks that each pixel `writes` wrote lies inside `damage`.
fn inside_damage(writes: &[(u32, u32, u32)], damage: &[crate::Rect]) -> Result<(), (u32, u32)> {
    let holds = |x: u32, y: u32| {
        damage
            .iter()
            .any(|r| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height)
    };
    for &(x, y, n) in writes {
        if let Some(px) = (x..x + n).find(|&px| !holds(px, y)) {
            return Err((px, y));
        }
    }
    Ok(())
}

/// Runs `steps` through a renderer that pans over `buffers` buffers, or a
/// new buffer each frame for 0, and through one that copies into as many,
/// on a display of shape `s`. Checks each frame against the redraw, and
/// that the pan's damage holds every pixel the pan wrote.
///
/// The frames hold `above` rows of history above the screen where they
/// exist.
fn run_above(o: Orientation, s: Shape, buffers: usize, steps: &[Step], above: usize) -> Seen {
    let mut term = Term::new();
    term.above = above;
    run_term(term, o, s, buffers, steps)
}

/// Runs `steps` on `term` as [`run_above`] does.
fn run_term(mut term: Term, o: Orientation, s: Shape, buffers: usize, steps: &[Step]) -> Seen {
    let mut pan = renderer(o, s);
    let mut copy = renderer(o, s);
    let mut pans = Buffers::new(buffers, pan.pan_buffer_size());
    let mut copies = Buffers::new(buffers, display(o, s));
    let mut seen = Seen {
        starts: Vec::new(),
        #[cfg(feature = "images")]
        pictures_cross: (false, false),
    };
    let mut since = Age::NEVER;
    let mut first = true;
    for (n, &step) in [Step::Whole].iter().chain(steps).enumerate() {
        let mut d = Damage::new(COLS, ROWS);
        if !first {
            since = d.checkpoint();
        }
        first = false;
        let (scrolled, whole) = term.apply(step, &mut d);
        let frame = term.frame(&d, since);
        let state = term.state();
        let want = redrawn(o, s, &frame, &state);

        let (i, age) = pans.take();
        let before = pan.ring.base;
        let mut recorded = Recorded {
            canvas: &mut pans.canvases[i],
            writes: Vec::new(),
        };
        let (drawn, src) = pan.draw_pan(&frame, &mut recorded, age, &state, scrolled, whole);
        let damaged = !drawn.damage.is_empty();
        let outside = inside_damage(&recorded.writes, drawn.damage);
        assert!(
            outside.is_ok(),
            "{o:?} {s:?}, {buffers} buffers, step {n} {step:?}: the pan wrote {outside:?} outside its damage {:?}",
            drawn.damage
        );
        pans.drawn(i, damaged);
        seen.starts.push(src);
        let after = pan.ring.base;
        #[cfg(feature = "images")]
        if !frame.placements().is_empty() {
            seen.pictures_cross.0 |= scrolled > 0 && after < before;
            seen.pictures_cross.1 |= scrolled < 0 && after > before;
        }
        #[cfg(not(feature = "images"))]
        let _ = (before, after);
        if n == 0 {
            // the frames hold what the test means them to: ink that passes
            // its cells, and a picture where the console holds one
            assert!(
                pan.compose.cache.reaching(),
                "{o:?}: a glyph's ink reaches past its cell"
            );
            #[cfg(feature = "images")]
            assert!(
                term.pictures == 0 || !frame.placements().is_empty(),
                "{o:?}: the frame shows a picture"
            );
        }
        let shown = window(&pans.canvases[i], o, s, src);
        assert!(
            shown == want,
            "{o:?} {s:?}, {buffers} buffers, step {n} {step:?}: the pan at {src} differs from the redraw: {:?}",
            first_difference(&shown, &want)
        );

        let (i, age) = copies.take();
        let drawn = copy.draw_copy(
            &frame,
            &mut copies.canvases[i],
            age,
            &state,
            scrolled,
            whole,
        );
        let damaged = !drawn.damage.is_empty();
        copies.drawn(i, damaged);
        assert!(
            copies.canvases[i] == want,
            "{o:?} {s:?}, {buffers} buffers, step {n} {step:?}: the copy differs from the redraw: {:?}",
            first_difference(&copies.canvases[i], &want)
        );
    }
    seen
}

// ADR-1310, Verification, "The pan and the copy match the redraw"
#[test]
fn the_pan_and_the_copy_show_what_the_redraw_draws() {
    the_ways_match(0);
}

// ADR-1310, Verification, "The grid at rest": the spare lines show the
// bottom of the rows of history above the screen, with their neighbours'
// ink, the same in every way of drawing
#[test]
fn the_pan_and_the_copy_show_the_rows_above_as_the_redraw_does() {
    // more rows than the wide display's spare lines show, so the hidden
    // row above them sends its ink down
    the_ways_match(6);
}

// With smooth scrolling off, the grid is centred with blank bars on both
// sides of it, and the pan and the copy show the bars as the redraw does
// after every scroll, whatever rows of history the frames hold.
//
// References:
// - ADR-1310 D12, "With smooth scrolling off": the window at rest starts half the spare lines above the grid, and the bars show the border's color in each window at rest.
#[test]
fn the_pan_and_the_copy_show_the_centred_grid_s_bars_as_the_redraw_does() {
    placed(Placement::Centred, || {
        the_ways_match(0);
        the_ways_match(6);
    });
}

// Under `partial-row = blank` and `fade`, the pan and the copy show the
// spare lines as the redraw does after every scroll: a row that leaves
// the spare lines shows whole, and a row that moves into them shows
// blanked or faded.
//
// References:
// - ADR-1310 D12, "The key `partial-row`": the blank and the fade drawn over each window at rest, and a covered row drawn again when a later window shows it.
#[test]
fn the_pan_and_the_copy_blank_and_fade_the_spare_lines_as_the_redraw_does() {
    for p in [PartialRow::Blank, PartialRow::Fade] {
        placed(Placement::Bottom(p), || the_ways_match(6));
    }
}

/// Runs [`steps`] in every turn, shape and count of buffers, with the
/// frames holding `above` rows of history above the screen.
fn the_ways_match(above: usize) {
    let mut steps = steps();
    if above > 0 {
        // the frames hold fewer rows above than the spare lines show, also
        // across scrolls both ways, then none, as the scrollback is
        // cleared, then the rows come back
        steps.extend([
            Step::Held(1),
            Step::Write(0, 2, 'Q'),
            Step::Scroll(-1),
            Step::Scroll(1),
            Step::Held(0),
            Step::Scroll(1),
            Step::Held(above),
            Step::Scroll(-1),
        ]);
    }
    let shapes: &[Shape] = match above {
        0 => &[TIGHT, WIDE],
        _ => &[TIGHT, WIDE, FULL],
    };
    for o in TURNS {
        for &s in shapes {
            let slots = renderer(o, s).ring_geometry().slots;
            // up to 6 buffers: more than the pan remembers stale twins for,
            // and ages past the frames the copy keeps the damage of
            for buffers in 0..=6 {
                let seen = run_above(o, s, buffers, &steps, above);
                let mut starts = seen.starts.clone();
                starts.sort_unstable();
                starts.dedup();
                assert_eq!(
                    starts.len(),
                    slots as usize,
                    "{o:?} {s:?}, {buffers} buffers: every start of the window is shown: {:?}",
                    seen.starts
                );
                #[cfg(feature = "images")]
                assert_eq!(
                    seen.pictures_cross,
                    (true, true),
                    "{o:?} {s:?}, {buffers} buffers: a picture shows while the window passes the ring's end, scrolling up and down"
                );
            }
        }
    }
}

// ADR-1310, Verification, "The copy applies moves": a move of a range of
// rows changes which lines stand next to each other at its edges, and
// where its carried lines meet the rows that came in. The ink that crosses
// those edges is drawn again, whether the line that left, the line that
// came in or the lines beside the edges send it, so the pan and the copy
// show what the redraw draws.
#[test]
fn the_ink_across_a_moved_range_s_edges_is_drawn_again() {
    let mut steps = vec![Step::Whole];
    // each move three times, so that lines with and without ink reach
    // each edge
    for _ in 0..3 {
        steps.extend(
            range_moves()
                .into_iter()
                .filter(|s| !matches!(s, Step::Many(_))),
        );
    }
    for above in [0, 6] {
        for o in TURNS {
            for s in [TIGHT, WIDE] {
                for buffers in [0, 1, 3] {
                    let mut term = Term::with(sparse_line);
                    term.above = above;
                    run_term(term, o, s, buffers, &steps);
                }
            }
        }
    }
}

// The scanlines and the mask that the CPU path draws belong to places on
// the screen, not to lines, so a line that kept its pixels as it moved
// would carry them along: under them the pan and the copy draw each
// scroll whole, and every frame they show is the one the redraw way
// draws, in each turn.
//
// References:
// - ADR-1304 D3, the maintainer's decision of 2026-11-30: scanlines and the mask on the CPU path, at each pixel's place in the upright frame and on the panel.
#[cfg(feature = "filters")]
#[test]
fn the_pan_and_the_copy_show_the_cpu_spatial_filters_as_the_redraw_does() {
    use crate::filter::{CpuSpatial, Fixed, Given};
    let filters = vec![
        CpuSpatial::new(
            "scanlines",
            &[("strength", Given::Number(Fixed::of(0, 5000)))],
        )
        .expect("scanlines"),
        CpuSpatial::new(
            "mask",
            &[
                ("kind", Given::Choice("shadow")),
                ("strength", Given::Number(Fixed::of(0, 4000))),
            ],
        )
        .expect("mask"),
    ];
    placing::FILTERS.with_borrow_mut(|f| *f = filters);
    for o in TURNS {
        for s in [TIGHT, WIDE] {
            for buffers in [0, 2] {
                run_above(o, s, buffers, &steps(), 0);
            }
        }
    }
}

// the renderer's record of the cursor's last places moves with the lines:
// where it drew the cursor, and where the cursor stood in either phase of
// its blink
#[test]
fn the_cursor_s_last_places_move_with_the_lines() {
    for on in [true, false] {
        let o = Orientation::Normal;
        let mut term = Term::new();
        term.cursor_on = on;
        let mut pan = renderer(o, TIGHT);
        let mut buf = Canvas::new(pan.pan_buffer_size().0, pan.pan_buffer_size().1, UNDRAWN);
        let d = Damage::new(COLS, ROWS);
        let frame = term.frame(&d, Age::NEVER);
        pan.draw_pan(&frame, &mut buf, 0, &term.state(), 0, true);
        // the renderer counts the grid's rows from the rows of history it
        // draws above the screen
        let grid = pan.grid.expect("the frame placed the grid");
        let at = (2, grid.above + ROWS - 1);
        assert_eq!(pan.held_at, Some(at), "cursor on: {on}");
        assert_eq!(pan.cursor_at, on.then_some(at), "cursor on: {on}");
        pan.scroll_rows(&grid, 1);
        let moved = (2, grid.above + ROWS - 2);
        assert_eq!(pan.held_at, Some(moved), "cursor on: {on}");
        assert_eq!(pan.cursor_at, on.then_some(moved), "cursor on: {on}");
    }
}

/// A target that counts the pixels written into it.
struct Counted<'a> {
    canvas: &'a mut Canvas,
    pixels: u64,
}

impl Target for Counted<'_> {
    fn write(&mut self, x: u32, y: u32, pixels: &[u32]) {
        self.pixels += pixels.len() as u64;
        self.canvas.write(x, y, pixels);
    }
}

// ADR-1310, Verification, "Second copies only where a window reaches"
#[test]
fn a_twin_is_drawn_only_for_a_window_that_shows_it() {
    for o in TURNS {
        let mut term = Term::new();
        let mut pan = renderer(o, TIGHT);
        let mut redraw = renderer(o, TIGHT);
        let mut pans = Buffers::new(2, pan.pan_buffer_size());
        let mut redraws = Buffers::new(2, display(o, TIGHT));
        let (mut pan_px, mut redraw_px) = (0u64, 0u64);
        let mut since = Age::NEVER;
        // a screen at rest rewrites its cells in place, as `top` does, then
        // the view moves back a line, so the window passes the ring's end
        // and shows the twins of rows written while it did not
        let mut script: Vec<Step> = vec![Step::Whole, Step::Pointer(None)];
        for i in 0..8 {
            script.push(Step::Write(i % ROWS, (i * 5) % COLS, 'Ŝ'));
        }
        script.push(Step::Scroll(-1));
        for (n, &step) in script.iter().enumerate() {
            let mut d = Damage::new(COLS, ROWS);
            if n > 0 {
                since = d.checkpoint();
            }
            // the view starts a line down, so there is a line to move back to
            if n == 0 {
                term.apply(Step::Scroll(1), &mut d);
            }
            let (scrolled, whole) = term.apply(step, &mut d);
            let frame = term.frame(&d, since);
            let state = term.state();

            let (i, age) = pans.take();
            let mut counted = Counted {
                canvas: &mut pans.canvases[i],
                pixels: 0,
            };
            let (drawn, src) = pan.draw_pan(&frame, &mut counted, age, &state, scrolled, whole);
            let damaged = !drawn.damage.is_empty();
            let px = counted.pixels;
            pans.drawn(i, damaged);

            let (j, age) = redraws.take();
            let mut counted = Counted {
                canvas: &mut redraws.canvases[j],
                pixels: 0,
            };
            let damaged = !redraw
                .draw(&frame, &mut counted, age, &state)
                .damage
                .is_empty();
            let rpx = counted.pixels;
            redraws.drawn(j, damaged);

            if matches!(step, Step::Write(..)) {
                pan_px += px;
                redraw_px += rpx;
            }
            // the redraw way draws a moved row only when the frame marks
            // it, so the window is checked against a frame drawn whole
            let shown = window(&pans.canvases[i], o, TIGHT, src);
            let want = redrawn(o, TIGHT, &frame, &state);
            assert!(
                shown == want,
                "{o:?} step {n} {step:?}: the window at {src} shows what the redraw draws: {:?}",
                first_difference(&shown, &want)
            );
        }
        assert_eq!(
            pan_px, redraw_px,
            "{o:?}: a screen that rewrites its cells writes what the redraw writes"
        );
    }
}

// a scroll draws again only the border that the window shows anew: on a
// display whose spare lines are taller than a row, a scroll by one line
// writes two bands across the screen, not the whole border
#[test]
fn a_scroll_draws_only_the_border_it_shows_anew() {
    for o in TURNS {
        let mut term = Term::with(plain_line);
        term.cursor.visible = false;
        term.pointer = None;
        let mut pan = renderer(o, WIDE);
        let (w, h) = pan.pan_buffer_size();
        let mut buf = Canvas::new(w, h, UNDRAWN);
        let mut since = Age::NEVER;
        let mut written = 0;
        for (n, step) in [Step::Whole, Step::Scroll(1)].into_iter().enumerate() {
            let mut d = Damage::new(COLS, ROWS);
            if n > 0 {
                since = d.checkpoint();
            }
            let (scrolled, whole) = term.apply(step, &mut d);
            let frame = term.frame(&d, since);
            let state = term.state();
            let mut recorded = Recorded {
                canvas: &mut buf,
                writes: Vec::new(),
            };
            let (_, src) = pan.draw_pan(&frame, &mut recorded, n as u32, &state, scrolled, whole);
            // the pixels written inside the window, each once: what the
            // screen shows changed
            let along = WIDE.along;
            written = recorded
                .writes
                .iter()
                .map(|&(x, y, len)| match o.turned() {
                    true => (x..x + len)
                        .filter(|&b| b >= src && b < src + along)
                        .count(),
                    false => match y >= src && y < src + along {
                        true => len as usize,
                        false => 0,
                    },
                })
                .sum::<usize>();
            assert!(
                window(&buf, o, WIDE, src) == redrawn(o, WIDE, &frame, &state),
                "{o:?} step {n}: the window shows the frame"
            );
        }
        // the leaving row's lines, now in the spare lines above the grid,
        // and the 16 lines the window shows anew, which hold the row that
        // came in and its side margins, each across the display's 88 pixels
        assert_eq!(written, 2 * 16 * 88, "{o:?}");
    }
}

// ADR-1310 D6, "The window at rest"
#[test]
fn a_frame_drawn_whole_puts_the_window_at_rest() {
    for o in TURNS {
        let mut term = Term::new();
        let mut pan = renderer(o, TIGHT);
        let rest = pan.ring_geometry().src(0);
        let mut buf = Canvas::new(pan.pan_buffer_size().0, pan.pan_buffer_size().1, UNDRAWN);
        let mut since = Age::NEVER;
        let mut age = 0;
        let script = [
            (Step::Whole, true),
            (Step::Scroll(1), false),
            (Step::Scroll(1), false),
            (Step::Whole, true),
            (Step::Scroll(2), false),
            (Step::Scroll(ROWS as i64), true),
            (Step::Scroll(1), false),
            (Step::Scroll(-(ROWS as i64) - 1), true),
        ];
        for (n, &(step, at_rest)) in script.iter().enumerate() {
            let mut d = Damage::new(COLS, ROWS);
            if n > 0 {
                since = d.checkpoint();
            }
            let (scrolled, whole) = term.apply(step, &mut d);
            let frame = term.frame(&d, since);
            let state = term.state();
            let (_, src) = pan.draw_pan(&frame, &mut buf, age, &state, scrolled, whole);
            age = 1;
            assert_eq!(
                src == rest,
                at_rest,
                "{o:?} step {n} {step:?}: the window at {src}"
            );
            assert!(
                window(&buf, o, TIGHT, src) == redrawn(o, TIGHT, &frame, &state),
                "{o:?} step {n} {step:?}: the window shows the frame"
            );
        }
        // a renderer that forgets its history draws whole, at rest too
        pan.forget_history();
        let mut d = Damage::new(COLS, ROWS);
        since = d.checkpoint();
        let (scrolled, _) = term.apply(Step::Scroll(1), &mut d);
        let frame = term.frame(&d, since);
        let (_, src) = pan.draw_pan(&frame, &mut buf, 1, &term.state(), scrolled, false);
        assert_eq!(src, rest, "{o:?}: a forgotten history rests the window");
    }
}

// the buffer the pan asks for holds the ring and a screen of twins, along
// the axis the rows run down
#[test]
fn the_pan_asks_for_the_ring_and_a_screen_more() {
    // 4 rows fit, so the ring has 5 slots of 16 lines: 80 lines, and 71
    // more for the twins. A build with `smooth-scroll` keeps 4 slots more,
    // the overscan's K, for the lines a slide shows beyond the screen
    let ring = 80 + 16 * SLIDE_SLOTS as u32;
    assert_eq!(
        renderer(Orientation::Normal, TIGHT).pan_buffer_size(),
        (53, ring + 71)
    );
    assert_eq!(
        renderer(Orientation::Right, TIGHT).pan_buffer_size(),
        (ring + 71, 53)
    );
    assert_eq!(
        renderer(Orientation::Normal, TIGHT).copy_ring_bytes(),
        53 * ring as usize * 4
    );
}

impl<F: vtium_font::Face> Renderer<F> {
    /// The ring's shape for this renderer's display.
    fn ring_geometry(&self) -> super::Geometry {
        super::Geometry::new(&self.layout, &super::Grid::default())
    }
}

/// A console of `cols` by `rows` cells on a display of 1366×768 or
/// 1920×1080, for the tests and figures that measure a frame at a real
/// screen's size.
struct Big {
    lines: Vec<Line>,
    cols: usize,
    rows: usize,
    top: usize,
    palette: Palette,
}

impl Big {
    fn new(cols: usize, rows: usize) -> Big {
        let mut b = Big {
            lines: Vec::new(),
            cols,
            rows,
            top: 0,
            palette: Palette::new(
                [Rgb::default(); 256],
                Rgb::new(0xc0, 0xc0, 0xc0),
                Rgb::new(0, 0, 0x30),
            ),
        };
        b.fill();
        b
    }

    /// A line of letters in a color of its own.
    fn line(&self, n: usize) -> Line {
        let mut l = Line::new(LineId::new(n as u64 + 1), self.cols);
        let style = Style {
            fg: Color::Rgb(Rgb::new(0xc0, (n * 40) as u8, 0x40)),
            bg: Color::Rgb(Rgb::new((n * 23) as u8, 0x10, 0x20)),
            ..Style::DEFAULT
        };
        for col in 0..self.cols {
            let c = (b'a' + ((n + col) % 26) as u8) as char;
            l.write(col, Glyph::Char(c), Width::Narrow, &style, None);
        }
        l
    }

    fn fill(&mut self) {
        while self.lines.len() < self.top + self.rows {
            let l = self.line(self.lines.len());
            self.lines.push(l);
        }
    }

    /// The view moves a line down the output, as a line feed on the
    /// bottom row moves it, or with `up` false a line back up the output,
    /// as a reverse index on the top row moves it.
    fn scroll(&mut self, d: &mut Damage, up: bool) {
        if up {
            self.top += 1;
            self.fill();
            d.scroll_up(1);
        } else {
            self.top -= 1;
            d.scroll_down(1);
        }
    }

    /// Writes every cell of the screen again in place with letters that
    /// differ from the ones there, as a program that redraws its screen
    /// does, all but the last `keep` rows.
    fn rewrite(&mut self, d: &mut Damage, step: usize, keep: usize) {
        for row in 0..self.rows.saturating_sub(keep) {
            self.rewrite_row(d, step, row);
        }
    }

    /// Writes every cell of `row` again in place, as [`Big::rewrite`]
    /// does.
    fn rewrite_row(&mut self, d: &mut Damage, step: usize, row: usize) {
        let style = Style {
            fg: Color::Rgb(Rgb::new(0xff, 0xff, (step * 50) as u8)),
            bg: Color::Rgb(Rgb::new(0x40, (step * 30) as u8, 0)),
            ..Style::DEFAULT
        };
        let l = &mut self.lines[self.top + row];
        for col in 0..self.cols {
            let c = (b'A' + ((row + col + step) % 26) as u8) as char;
            l.write(col, Glyph::Char(c), Width::Narrow, &style, None);
        }
        d.mark_cells(row, 0..self.cols);
    }

    /// The screen's rows from `top` to `bottom` move `n` rows up, or down
    /// when negative, while the rows outside them stay, and new lines come
    /// in at the range's other edge, as a scroll inside margins, a scroll
    /// on the alternate screen, IL and DL move them. The view stands at the
    /// newest output.
    fn move_rows(&mut self, d: &mut Damage, (top, bottom): (usize, usize), n: i64) {
        let k = n.unsigned_abs() as usize;
        let (a, b) = (self.top + top, self.top + bottom);
        let at = match n > 0 {
            true => {
                self.lines[a..=b].rotate_left(k);
                b + 1 - k
            }
            false => {
                self.lines[a..=b].rotate_right(k);
                a
            }
        };
        for i in 0..k {
            self.lines[at + i] = self.line(self.lines.len() + i);
        }
        d.move_rows(top..bottom + 1, k, n > 0);
    }

    fn frame<'a>(&'a self, d: &'a Damage, since: Age) -> Frame<'a> {
        let lines = self.lines[self.top..self.top + self.rows].iter().collect();
        let cursor = Cursor {
            visible: false,
            ..Cursor::default()
        };
        Frame::new(lines, d, &self.palette, since, cursor, false)
    }

    fn state(&self) -> DrawState {
        DrawState {
            cursor_on: true,
            background: self.palette.bg(),
            pointer: None,
            ..DrawState::default()
        }
    }
}

/// How a test or a figure draws a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Redraw,
    Pan,
    Copy,
}

/// A renderer at 8×16 cells on a display `w` by `h`, upright.
fn big_renderer(w: u32, h: u32) -> Renderer<Unifont> {
    let config = Config {
        placement: placement(),
        ..Config::default()
    };
    Renderer::new(Font::new(Unifont::new(16)), w, h, config)
}

/// Draws `frame` the way `way` says into buffer `i` of `bufs`, at `age`,
/// and returns the pixels written into the buffer and the cells drawn.
#[expect(
    clippy::too_many_arguments,
    reason = "a test helper that names each input"
)]
fn draw_way(
    way: Way,
    r: &mut Renderer<Unifont>,
    bufs: &mut [Canvas],
    i: usize,
    age: u32,
    frame: &Frame<'_>,
    state: &DrawState,
    scrolled: i64,
) -> (u64, u32) {
    let mut counted = Counted {
        canvas: &mut bufs[i],
        pixels: 0,
    };
    let cells = match way {
        Way::Redraw => r.draw(frame, &mut counted, age, state).stats.cells,
        Way::Pan => {
            r.draw_pan(frame, &mut counted, age, state, scrolled, false)
                .0
                .stats
                .cells
        }
        Way::Copy => {
            r.draw_copy(frame, &mut counted, age, state, scrolled, false)
                .stats
                .cells
        }
    };
    (counted.pixels, cells)
}

/// What each measured frame does to the console.
#[derive(Clone, Copy, Debug)]
struct Load {
    /// The view moves a line down the output.
    scroll: bool,
    /// The view moves a line back up the output instead, from a view that
    /// starts 400 lines down it.
    back: bool,
    /// The bottom row is written again in place, as a pager writes its
    /// prompt line.
    status: bool,
    /// Every row but the last `keep` is written again in place.
    rewrite: Option<usize>,
    /// Lines the view moves before the frames measured, so that the pan's
    /// window stands that many rows past the ring's start.
    moved: usize,
}

/// A one-line scroll each frame.
const SCROLL: Load = Load {
    scroll: true,
    back: false,
    status: false,
    rewrite: None,
    moved: SLIDE_SLOTS,
};

/// The slots the ring keeps for a slide beyond the rows it would keep
/// without one, which the window crosses before it stands where it stands
/// in a ring without them.
#[cfg(feature = "smooth-scroll")]
const SLIDE_SLOTS: usize = crate::bounds::OVERSCAN_ROWS;
#[cfg(not(feature = "smooth-scroll"))]
const SLIDE_SLOTS: usize = 0;

/// A one-line scroll back up the output each frame.
const SCROLL_BACK: Load = Load {
    back: true,
    ..SCROLL
};

/// What `frames` frames of a console of `cols` by `rows` cells write on a
/// display `w` by `h` drawn `way` with two buffers: the pixels written and
/// the time taken and the cells drawn, per frame, and the most pixels one
/// frame wrote, each frame doing what `load` says. Two
/// frames drawn whole and two frames of the same kind come first and are
/// not counted, since each buffer then still lacks what the other buffer's
/// whole frame drew.
#[expect(
    clippy::disallowed_methods,
    reason = "the figures time each frame's draw"
)]
fn measure(
    way: Way,
    (w, h): (u32, u32),
    (cols, rows): (usize, usize),
    frames: usize,
    load: Load,
) -> (u64, std::time::Duration, u64, u64) {
    let mut big = Big::new(cols, rows);
    if load.back {
        big.top = 400;
        big.fill();
    }
    let mut r = big_renderer(w, h);
    let size = match way {
        Way::Pan => r.pan_buffer_size(),
        Way::Redraw | Way::Copy => (w, h),
    };
    let mut bufs: Vec<Canvas> = (0..2)
        .map(|_| Canvas::new(size.0, size.1, UNDRAWN))
        .collect();
    let state = big.state();
    // the first two frames draw each buffer whole
    for i in 0..2 {
        let d = Damage::new(cols, rows);
        let frame = big.frame(&d, Age::NEVER);
        draw_way(way, &mut r, &mut bufs, i, 0, &frame, &state, 0);
    }
    let (mut pixels, mut peak, mut drawn) = (0, 0, 0);
    let mut time = std::time::Duration::ZERO;
    let warm = 2 + load.moved;
    for n in 0..frames + warm {
        if n == warm {
            (pixels, time, peak, drawn) = (0, std::time::Duration::ZERO, 0, 0);
        }
        let mut d = Damage::new(cols, rows);
        let since = d.checkpoint();
        let scroll = load.scroll || n < load.moved;
        if scroll {
            big.scroll(&mut d, !load.back);
        }
        if let Some(keep) = load.rewrite.filter(|_| n >= load.moved) {
            big.rewrite(&mut d, n, keep);
        }
        if load.status {
            big.rewrite_row(&mut d, n, rows - 1);
        }
        let frame = big.frame(&d, since);
        let start = std::time::Instant::now();
        let (px, cells) = draw_way(
            way,
            &mut r,
            &mut bufs,
            n % 2,
            2,
            &frame,
            &state,
            match (scroll, load.back) {
                (false, _) => 0,
                (true, false) => 1,
                (true, true) => -1,
            },
        );
        time += start.elapsed();
        pixels += px;
        peak = peak.max(px);
        drawn += u64::from(cells);
    }
    let n = frames as u64;
    (pixels / n, time / frames as u32, peak, drawn / n)
}

// a one-line scroll drawn through the ring writes the rows the buffer
// lacks, the row that came in and the row the other buffer drew, and the
// border those scrolls show anew, where the redraw way draws every row the
// scroll moved
#[test]
fn a_one_line_scroll_draws_the_rows_that_came_in() {
    let line = 1366 * 16;
    // the redraw way draws every row of the grid, 1360 pixels across on
    // the full screen and 640 on the 80×25 grid
    let redraw = measure(Way::Redraw, (1366, 768), (170, 48), 4, SCROLL).0;
    assert_eq!(redraw, 48 * 1360 * 16, "the full screen drawn again");
    let redraw_small = measure(Way::Redraw, (1366, 768), (80, 25), 4, SCROLL).0;
    assert_eq!(redraw_small, 25 * 640 * 16, "the 80×25 grid drawn again");
    // the full-screen grid leaves no spare lines and three pixels each
    // side: the pan writes two rows with their margins, each into both
    // copies while the window shows the twins
    let pan = measure(Way::Pan, (1366, 768), (170, 48), 4, SCROLL).0;
    assert_eq!(pan, 2 * 2 * line, "the full screen through the pan");
    // and so it stays across the ring's end, where the window shows the
    // first copies again all at once: no frame draws the screen again
    let (_, _, peak, _) = measure(Way::Pan, (1366, 768), (170, 48), 120, SCROLL);
    assert_eq!(
        peak,
        2 * 2 * line,
        "the most one frame writes, past the ring's end"
    );
    // the 80×25 grid touches the display's bottom edge, so for each of the
    // two frames the buffer lacks, the pan writes two bands of a row
    // across the whole display into both copies: the leaving row's lines,
    // now border in the spare lines above the grid, and the row that came
    // in with its margins
    let pan_small = measure(Way::Pan, (1366, 768), (80, 25), 4, SCROLL).0;
    assert_eq!(
        pan_small,
        2 * 2 * 2 * line,
        "the 80×25 grid through the pan"
    );
}

// a one-line scroll down moves the window toward the ring's start, past
// which it shows every twin at once, so the rows that come in at the top
// are written into both copies, and a row written in place where the
// window shows its twin is written into the twin alone
#[test]
fn a_one_line_scroll_down_writes_the_copies_the_window_heads_for() {
    let line = 1366 * 16;
    // the window shows twins below its first rows, and the two rows the
    // buffer lacks come in at the top, each with its margins, into both
    // copies
    let pan = measure(Way::Pan, (1366, 768), (170, 48), 4, SCROLL_BACK).0;
    assert_eq!(pan, 2 * 2 * line, "a scroll down through the pan");
    // and so it stays across the ring's start: no frame draws the screen
    // again
    let (_, _, peak, _) = measure(Way::Pan, (1366, 768), (170, 48), 120, SCROLL_BACK);
    assert_eq!(
        peak,
        2 * 2 * line,
        "the most one frame writes, past the ring's start"
    );
    // a prompt line on the bottom row, written again in place on each
    // frame, lies where the window shows twins, so only the twin is
    // written: the window shows its first copy only once the row has left
    // the screen
    let load = Load {
        status: true,
        ..SCROLL_BACK
    };
    let pan = measure(Way::Pan, (1366, 768), (170, 48), 4, load).0;
    assert_eq!(
        pan,
        2 * 2 * line + 1360 * 16,
        "a scroll down with a prompt line through the pan"
    );
}

// a frame that changes nothing, presented for an overlay alone, counts as
// a frame, and the buffer it was drawn into keeps its record of stale
// copies under that frame: the frames after it, into either buffer, find
// their record and draw only what they lack, not the whole screen, as
// they would for a buffer the pan does not remember
#[test]
fn a_frame_presented_for_an_overlay_alone_keeps_the_buffers_records() {
    let (cols, rows) = (170, 48);
    let mut big = Big::new(cols, rows);
    let mut r = big_renderer(1366, 768);
    let mut bufs = Buffers::new(2, r.pan_buffer_size());
    let state = big.state();
    let over = crate::Rect {
        x: 600,
        y: 300,
        width: 160,
        height: 48,
    };
    let mut since = Age::NEVER;
    // scrolls that move the window off the ring's start, then a frame
    // that changes nothing, then one that changes nothing under the
    // overlay, then scrolls again
    let script = [1, 1, 1, 1, 0, 0, 1, 1, 1, 1];
    let mut written = Vec::new();
    for (n, &scroll) in [0].iter().chain(&script).enumerate() {
        let mut d = Damage::new(cols, rows);
        if n > 0 {
            since = d.checkpoint();
        }
        if scroll > 0 {
            big.scroll(&mut d, true);
        }
        let frame = big.frame(&d, since);
        let (i, age) = bufs.take();
        let mut counted = Counted {
            canvas: &mut bufs.canvases[i],
            pixels: 0,
        };
        let whole = n == 0;
        let (drawn, _) = r.draw_pan(&frame, &mut counted, age, &state, scroll, whole);
        let mut damaged = !drawn.damage.is_empty();
        if n == 6 {
            assert!(!damaged, "the frame before the overlay changes nothing");
            draw_over(&mut r.pan_overlay(&mut counted), (1366, 768), over);
            r.redraw_area(over);
            damaged = !r.pan_damage(over).is_empty();
        }
        written.push(counted.pixels);
        bufs.drawn(i, damaged);
    }
    // each scroll after the overlay draws the rows its buffer lacks, the
    // cells under the overlay and the border: far less than the screen
    for (n, &px) in written.iter().enumerate().skip(7) {
        assert!(
            px < 200_000,
            "frame {n} after the overlay writes {px} pixels: {written:?}"
        );
    }
}

/// The display area the overlay test draws over: across the grid's edge
/// and into the border on both displays, three rows tall.
const OVER: crate::Rect = crate::Rect {
    x: 3,
    y: 9,
    width: 30,
    height: 40,
};

/// The overlay's color.
const OVER_COLOR: u32 = 0x00ff_00ff;

/// Fills `area` of `target` with the overlay's color, as a notice does.
fn draw_over(target: &mut impl Target, (w, h): (u32, u32), area: crate::Rect) {
    let x1 = (area.x + area.width).min(w);
    let row = vec![OVER_COLOR; x1.saturating_sub(area.x) as usize];
    for y in area.y..(area.y + area.height).min(h) {
        target.write(area.x, y, &row);
    }
}

/// Runs `script` through a renderer that pans over `buffers` buffers and
/// one that copies into as many, on a display of shape `s`, drawing the
/// overlay over each frame whose flag is true. Checks each frame against
/// the redraw with the overlay drawn over it, and that the pan's damage
/// with the overlay's holds every pixel the pan wrote. Returns the first
/// failure.
///
/// The frames hold `above` rows of history above the screen where they
/// exist, which the overlay covers in part on the wide display.
fn overlay_run_above(
    o: Orientation,
    s: Shape,
    buffers: usize,
    script: &[(Step, bool)],
    above: usize,
) -> Result<(), String> {
    let mut term = Term::new();
    term.above = above;
    let size = display(o, s);
    let mut pan = renderer(o, s);
    let mut copy = renderer(o, s);
    // draws each frame whole into a new buffer, keeping its glyphs
    let mut redraw = renderer(o, s);
    let mut pans = Buffers::new(buffers, pan.pan_buffer_size());
    let mut copies = Buffers::new(buffers, size);
    let mut since = Age::NEVER;
    for (n, &(step, over)) in script.iter().enumerate() {
        let mut d = Damage::new(COLS, ROWS);
        if n > 0 {
            since = d.checkpoint();
        }
        let (scrolled, whole) = term.apply(step, &mut d);
        let frame = term.frame(&d, since);
        let state = term.state();
        let mut want = Canvas::new(size.0, size.1, UNDRAWN);
        redraw.draw(&frame, &mut want, 0, &state);
        if over {
            draw_over(&mut want, size, OVER);
        }
        let what = format!("{o:?} {s:?}, {buffers} buffers, step {n} {step:?}");

        let (i, age) = pans.take();
        let mut recorded = Recorded {
            canvas: &mut pans.canvases[i],
            writes: Vec::new(),
        };
        let (drawn, src) = pan.draw_pan(&frame, &mut recorded, age, &state, scrolled, whole);
        let mut damage = drawn.damage.to_vec();
        if over {
            draw_over(&mut pan.pan_overlay(&mut recorded), size, OVER);
            pan.redraw_area(OVER);
            damage.extend(pan.pan_damage(OVER));
        }
        if let Err(at) = inside_damage(&recorded.writes, &damage) {
            return Err(format!("{what}: the pan wrote {at:?} outside its damage"));
        }
        // the display presents the frame when it or the overlay has damage
        pans.drawn(i, !damage.is_empty());
        let shown = window(&pans.canvases[i], o, s, src);
        if shown != want {
            return Err(format!(
                "{what}: the pan at {src} in buffer {i} at age {age} differs: {:?}",
                first_difference(&shown, &want)
            ));
        }

        let (i, age) = copies.take();
        let drawn = copy.draw_copy(
            &frame,
            &mut copies.canvases[i],
            age,
            &state,
            scrolled,
            whole,
        );
        let damaged = !drawn.damage.is_empty();
        if over {
            draw_over(&mut copies.canvases[i], size, OVER);
            copy.redraw_area(OVER);
        }
        copies.drawn(i, damaged || over);
        if copies.canvases[i] != want {
            return Err(format!(
                "{what}: the copy differs: {:?}",
                first_difference(&copies.canvases[i], &want)
            ));
        }
    }
    Ok(())
}

// what vtium draws over the screen through the pan lands where the window
// shows it and in the line's other copy, and the cells under it are drawn
// again on the next frame wherever a scroll moved them, so no trace of it
// stays once it goes; over the copy it is drawn into the display's buffer
#[test]
fn an_overlay_drawn_over_the_pan_moves_with_its_lines_and_goes() {
    // the overlay shows over the frames that are true, before and after
    // scrolls both ways, while the window crosses the ring's end
    let mut script: Vec<(Step, bool)> = vec![(Step::Whole, true), (Step::Write(1, 2, 'q'), true)];
    for i in 0..7 {
        script.push((Step::Scroll(1), i % 3 != 2));
    }
    for i in 0..7 {
        script.push((Step::Scroll(-1), i % 2 == 0));
    }
    script.extend([
        (Step::Write(0, 0, 'z'), true),
        (Step::Scroll(1), false),
        (Step::Write(2, 2, 'y'), false),
    ]);
    // a frame that changes nothing, then one that changes nothing under
    // the overlay: the display presents the second for the overlay alone,
    // so the buffer it drew counts as holding a frame of its own
    let still: Vec<(Step, bool)> = [
        Step::Whole,
        Step::Scroll(1),
        Step::Scroll(1),
        Step::Scroll(2),
        Step::Scroll(1),
        Step::Scroll(1),
        Step::Still,
        Step::Still,
        Step::Scroll(1),
    ]
    .into_iter()
    .enumerate()
    .map(|(n, step)| (step, n == 7))
    .collect();
    // and with the rows of history above the screen in the spare lines,
    // which the overlay covers in part and which show again once it goes
    for above in [0, 6] {
        for o in TURNS {
            for s in [TIGHT, WIDE] {
                for buffers in 0..=3 {
                    for script in [&script, &still] {
                        let ran = overlay_run_above(o, s, buffers, script, above);
                        assert!(ran.is_ok(), "{}", ran.err().unwrap_or_default());
                    }
                }
            }
        }
    }
}

/// A random number from `seed`, which it moves on (xorshift64*).
fn random(seed: &mut u64) -> u64 {
    *seed ^= *seed >> 12;
    *seed ^= *seed << 25;
    *seed ^= *seed >> 27;
    seed.wrapping_mul(0x2545_f491_4f6c_dd1d)
}

// random runs of scrolls, writes in place and frames that change nothing,
// some under the overlay, in every orientation and on both displays with
// one to four buffers: each frame shows what the redraw draws, with the
// overlay where it shows
#[test]
fn random_frames_under_an_overlay_show_what_the_redraw_draws() {
    const RUNS: u64 = 3000;
    // the runs are shared out among threads; each run's seed is its number
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) as u64;
    let failed: Vec<String> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|t| {
                scope.spawn(move || {
                    (t..RUNS)
                        .step_by(threads as usize)
                        .filter_map(|run| random_overlay_run(run).err())
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("a run panicked"))
            .collect()
    });
    assert!(
        failed.is_empty(),
        "{} of {RUNS} runs failed, the first: {}",
        failed.len(),
        failed.first().map_or("", String::as_str)
    );
}

/// The run of [`random_frames_under_an_overlay_show_what_the_redraw_draws`]
/// whose seed is `run`.
fn random_overlay_run(run: u64) -> Result<(), String> {
    let mut seed = run.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let o = TURNS[(random(&mut seed) % 4) as usize];
    let s = [TIGHT, WIDE][(random(&mut seed) % 2) as usize];
    let buffers = [1, 2, 2, 2, 3, 3, 4][(random(&mut seed) % 7) as usize];
    let mut script = vec![(Step::Whole, false)];
    for _ in 0..14 {
        let over = random(&mut seed).is_multiple_of(4);
        match random(&mut seed) % 20 {
            0..=5 => script.push((Step::Scroll(1), over)),
            6..=9 => script.push((Step::Scroll(-1), over)),
            10 => script.push((Step::Scroll(2), over)),
            11 => script.push((Step::Scroll(-2), over)),
            12..=15 => {
                let row = (random(&mut seed) % ROWS as u64) as usize;
                let col = (random(&mut seed) % COLS as u64) as usize;
                script.push((Step::Write(row, col, 'w'), over));
            }
            // a pause: a frame that changes nothing, then one that changes
            // nothing under the overlay
            _ => script.extend([(Step::Still, false), (Step::Still, true)]),
        }
    }
    let above = [0, 6][(random(&mut seed) % 2) as usize];
    overlay_run_above(o, s, buffers, &script, above).map_err(|e| format!("run {run}: {e}"))
}

// a frame whose scroll record states another scroll than the one the
// ring is told, or cannot say how far the lines moved, rests the window
// and is drawn whole, so a caller that passes the wrong count costs a
// redraw and never shows a wrong picture
#[test]
fn a_scroll_the_record_states_otherwise_draws_the_frame_whole() {
    // the lines the view moves, the rows the ring is told, and whether
    // the frame reads its changes since a frame the record knows
    let cases = [
        (2, 1, true),
        (0, 1, true),
        (0, -1, true),
        (1, 2, true),
        (1, 1, false),
    ];
    for o in TURNS {
        for (lines, told, known) in cases {
            let mut term = Term::with(plain_line);
            let mut pan = renderer(o, WIDE);
            let rest = pan.ring_geometry().src(0);
            let (w, h) = pan.pan_buffer_size();
            let mut buf = Canvas::new(w, h, UNDRAWN);
            let state = term.state();
            // the view starts a few lines down, and a scroll moves the
            // window off the ring's start
            for (n, step) in [Step::Scroll(3), Step::Whole, Step::Scroll(1)]
                .into_iter()
                .enumerate()
            {
                let mut d = Damage::new(COLS, ROWS);
                let since = d.checkpoint();
                let (scrolled, whole) = term.apply(step, &mut d);
                let frame = term.frame(&d, since);
                pan.draw_pan(&frame, &mut buf, u32::from(n > 0), &state, scrolled, whole);
            }
            let mut d = Damage::new(COLS, ROWS);
            let since = match known {
                true => d.checkpoint(),
                false => Age::NEVER,
            };
            term.apply(Step::Scroll(lines), &mut d);
            let frame = term.frame(&d, since);
            let what = format!("{o:?}: the lines moved {lines}, the ring told {told}");
            assert_eq!(frame.scrolled(), known.then_some(lines as isize), "{what}");
            let (_, src) = pan.draw_pan(&frame, &mut buf, 1, &state, told, false);
            assert_eq!(src, rest, "{what}: the window rests");
            let shown = window(&buf, o, WIDE, src);
            let want = redrawn(o, WIDE, &frame, &state);
            assert!(
                shown == want,
                "{what}: the window at {src} differs: {:?}",
                first_difference(&shown, &want)
            );
        }
    }
}

// ADR-1310, Verification, "The copy applies moves": in the copy, a scroll
// inside margins by one line draws the one row that came in, where the
// redraw way draws every row the scroll moved. So do a scroll of the
// alternate screen's every row, which the record holds as a move of a
// range of rows too, IL and DL. Each frame shows what the redraw draws.
#[test]
fn a_move_of_a_range_of_rows_draws_one_row_in_the_copy() {
    let (cols, rows) = (170, 48);
    // what moves: the rows from `top` to `bottom`, by `n` rows up
    let cases = [
        (
            "a scroll inside margins, with a status line below",
            0,
            rows - 2,
            1,
        ),
        ("a scroll inside margins, down", 2, rows - 2, -1),
        (
            "a scroll of the alternate screen's every row",
            0,
            rows - 1,
            1,
        ),
        ("IL", 10, rows - 1, -1),
        ("DL", 10, rows - 1, 1),
    ];
    for (what, top, bottom, n) in cases {
        let mut big = Big::new(cols, rows);
        let state = big.state();
        let (mut copy, mut redraw) = (big_renderer(1366, 768), big_renderer(1366, 768));
        let mut shown = Canvas::new(1366, 768, UNDRAWN);
        let mut want = Canvas::new(1366, 768, UNDRAWN);
        let d = Damage::new(cols, rows);
        let frame = big.frame(&d, Age::NEVER);
        copy.draw_copy(&frame, &mut shown, 0, &state, 0, true);
        redraw.draw(&frame, &mut want, 0, &state);
        let mut d = Damage::new(cols, rows);
        let since = d.checkpoint();
        big.move_rows(&mut d, (top, bottom), n);
        let frame = big.frame(&d, since);
        let drawn = copy.draw_copy(&frame, &mut shown, 1, &state, 0, false);
        assert_eq!(
            drawn.stats.cells, cols as u32,
            "{what}: the copy draws the row that came in"
        );
        let redrawn = redraw.draw(&frame, &mut want, 1, &state).stats.cells;
        assert_eq!(
            redrawn as usize,
            (bottom - top + 1) * cols,
            "{what}: the redraw way draws every row the move moved"
        );
        assert!(
            shown == want,
            "{what}: the copy differs from the redraw: {:?}",
            first_difference(&shown, &want)
        );
    }
}

// ADR-1310, Verification, "The copy applies moves": a picture wholly
// inside a range of rows that moves keeps its pixels and moves with its
// rows, so the copy draws only the row that came in; a picture that the
// range's edge cuts is drawn again, at its old cells and its new. Each
// frame shows what the redraw draws.
#[cfg(feature = "images")]
#[test]
fn a_picture_in_a_moved_range_moves_with_its_rows() {
    // a picture two rows tall and two cells wide on the screen's rows 1
    // and 2; the rows that move, by one row up, and the cells the copy
    // draws: the row that came in, and for the cut picture its two cells
    // on each of the two other rows it covered or covers
    let cases = [
        ("wholly inside", (0, 2), COLS as u32),
        (
            "cut by the range's bottom edge",
            (0, 1),
            COLS as u32 + 2 * 2,
        ),
    ];
    for o in TURNS {
        for (what, (top, bottom), cells) in cases {
            let mut term = Term::with(plain_line);
            term.pointer = None;
            term.place_picture(1, 2);
            let mut copy = renderer(o, TIGHT);
            let mut shown = Canvas::new(display(o, TIGHT).0, display(o, TIGHT).1, UNDRAWN);
            let state = term.state();
            let d = Damage::new(COLS, ROWS);
            let frame = term.frame(&d, Age::NEVER);
            assert!(
                !frame.placements().is_empty(),
                "{o:?} {what}: the frame shows a picture"
            );
            copy.draw_copy(&frame, &mut shown, 0, &state, 0, true);
            let mut d = Damage::new(COLS, ROWS);
            let since = d.checkpoint();
            term.apply(Step::Region(top, bottom, 1), &mut d);
            let frame = term.frame(&d, since);
            let drawn = copy.draw_copy(&frame, &mut shown, 1, &state, 0, false);
            assert_eq!(
                drawn.stats.cells, cells,
                "{o:?} {what}: the cells the copy draws"
            );
            let want = redrawn(o, TIGHT, &frame, &state);
            assert!(
                shown == want,
                "{o:?} {what}: the copy differs from the redraw: {:?}",
                first_difference(&shown, &want)
            );
        }
    }
}

// a screen that writes most of its cells again in place, as a program
// that redraws its whole screen does, writes no more through the pan than
// the redraw way writes, wherever the pan's window stands
#[test]
fn a_screen_rewritten_in_place_writes_no_more_through_the_pan() {
    let grid = (170, 48);
    for moved in [0, 24] {
        let load = Load {
            scroll: false,
            back: false,
            status: false,
            rewrite: Some(1),
            moved,
        };
        let redraw = measure(Way::Redraw, (1366, 768), grid, 2, load).0;
        assert_eq!(redraw, 47 * 1360 * 16, "47 rows drawn again");
        let pan = measure(Way::Pan, (1366, 768), grid, 2, load).0;
        assert!(
            pan <= redraw,
            "the window {moved} rows on: the pan writes {pan}, the redraw {redraw}"
        );
    }
}

// The figures the scroll's record asks for: pixels written and time per
// frame for a one-line scroll up and down and for a screen rewritten in
// place, drawn
// the redraw way, through the pan and through the copy, with two buffers
// and 8×16 cells. `cargo test --release -p vtium-render --features
// scroll-pan --lib scroll_figures -- --ignored --nocapture` prints them.
#[test]
#[ignore = "prints figures; run in a release build"]
fn scroll_figures() {
    let screens = [((1366, 768), (170, 48)), ((1920, 1080), (240, 67))];
    let loads = [
        ("one-line scroll", SCROLL),
        ("one-line scroll down", SCROLL_BACK),
        (
            "in place, window at rest",
            Load {
                scroll: false,
                back: false,
                status: false,
                rewrite: Some(1),
                moved: 0,
            },
        ),
        (
            "in place, window moved",
            Load {
                scroll: false,
                back: false,
                status: false,
                rewrite: Some(1),
                moved: 30,
            },
        ),
    ];
    // the pixels are those written into the display's buffer; the copy
    // also writes each cell it draws into its ring in system memory
    println!("| Display | Frame | Way | Pixels | Cells drawn | Time |\n|---|---|---|---|---|---|");
    for (display, grid) in screens {
        for (name, load) in loads {
            for way in [Way::Redraw, Way::Pan, Way::Copy] {
                let (px, t, _, cells) = measure(way, display, grid, 200, load);
                println!(
                    "| {}×{} | {name} | {way:?} | {px} | {cells} | {:.0} µs |",
                    display.0,
                    display.1,
                    t.as_secs_f64() * 1e6
                );
            }
        }
    }
}

/// Unifont, holding each piece of a syllable and drawing it as a band of
/// ink whose height comes from the syllable's text, so that a piece of
/// another syllable draws other pixels.
#[cfg(feature = "bidi")]
struct TextPieces(Unifont);

#[cfg(feature = "bidi")]
impl vtium_font::Face for TextPieces {
    fn cell(&self) -> vtium_font::Cell {
        self.0.cell()
    }

    fn size_step(&self) -> u32 {
        self.0.size_step()
    }

    fn has_glyph(&self, c: char) -> bool {
        self.0.has_glyph(c)
    }

    fn draw(&self, cluster: &[char], style: vtium_font::Style) -> Option<vtium_font::Glyph> {
        let Some((text, piece)) = vtium_font::syllable::piece_of_chars(cluster) else {
            return self.0.draw(&cluster[..1], style);
        };
        let inked = 1 + text.iter().map(|&c| c as u32).sum::<u32>() % 15;
        let w = 8 * u32::from(piece.cells);
        let pixels = (0..16)
            .flat_map(|y| (0..w).map(move |_| if y < inked { 255 } else { 0 }))
            .collect();
        let cells = match piece.cells {
            2 => vtium_font::Width::Wide,
            _ => vtium_font::Width::Narrow,
        };
        Some(
            vtium_font::Glyph::from_pixels(w, 16, vtium_font::Format::Mask, pixels)?
                .with_cells(cells),
        )
    }

    fn holds(&self, cluster: &[char], _variant: vtium_font::Variant) -> bool {
        vtium_font::syllable::piece_of_chars(cluster).is_some()
    }
}

/// A line of [`plain_line`]'s letters whose first two cells hold the
/// Kannada syllable ka, virama and ra, two clusters that draw joined.
#[cfg(feature = "bidi")]
fn syllable_line(n: usize) -> Line {
    let mut l = plain_line(n);
    let style = Style {
        fg: Color::Rgb(Rgb::new(0xc0, 0xc0, 0x40)),
        bg: Color::Rgb(Rgb::new(0x10, 0x20, 0x30)),
        ..Style::DEFAULT
    };
    l.write(
        0,
        Glyph::Cluster("\u{c95}\u{ccd}"),
        Width::Narrow,
        &style,
        None,
    );
    l.write(1, Glyph::Char('\u{cb0}'), Width::Narrow, &style, None);
    l
}

// a joined syllable whose second cell alone changes in place while the
// lines scroll draws its first cell again too, since every piece of a
// syllable is keyed by the whole syllable's text
#[cfg(feature = "bidi")]
#[test]
fn a_syllable_changed_in_one_cell_during_a_scroll_draws_every_piece() {
    let font = || Font::new(TextPieces(Unifont::new(16)));
    for o in TURNS {
        let (w, h) = display(o, WIDE);
        let config = Config {
            orientation: o,
            placement: placement(),
            ..Config::default()
        };
        let mut term = Term::with(syllable_line);
        term.cursor.visible = false;
        term.pointer = None;
        let state = term.state();
        let mut pan = Renderer::new(font(), w, h, config);
        let (bw, bh) = pan.pan_buffer_size();
        let mut buf = Canvas::new(bw, bh, UNDRAWN);
        let d = Damage::new(COLS, ROWS);
        let frame = term.frame(&d, Age::NEVER);
        pan.draw_pan(&frame, &mut buf, 0, &state, 0, true);
        // the lines move a row up, and ra becomes ka on the second row:
        // ka, virama and ka are a syllable still, of other text
        let mut d = Damage::new(COLS, ROWS);
        let since = d.checkpoint();
        let (scrolled, _) = term.apply(Step::Scroll(1), &mut d);
        let top = term.top;
        let style = Style {
            fg: Color::Rgb(Rgb::new(0xc0, 0xc0, 0x40)),
            bg: Color::Rgb(Rgb::new(0x10, 0x20, 0x30)),
            ..Style::DEFAULT
        };
        term.lines[top + 1].write(1, Glyph::Char('\u{c95}'), Width::Narrow, &style, None);
        d.mark_cell(1, 1);
        let frame = term.frame(&d, since);
        assert!(
            frame.changed_in_place(1, 1) && !frame.changed_in_place(1, 0),
            "only the second cell changed in place"
        );
        let (_, src) = pan.draw_pan(&frame, &mut buf, 1, &state, scrolled, false);
        let shown = window(&buf, o, WIDE, src);
        let mut want = Canvas::new(w, h, UNDRAWN);
        Renderer::new(font(), w, h, config).draw(&frame, &mut want, 0, &state);
        assert!(
            shown == want,
            "{o:?}: the window at {src} differs: {:?}",
            first_difference(&shown, &want)
        );
    }
}

/// A slide on the CPU path: the rows drawn where they lie at rest, and the
/// window the pan shows, or the copy copies, moved by the lag.
#[cfg(feature = "smooth-scroll")]
mod slide {
    use super::*;

    /// The place along the rows, counted from the text's top edge, of the
    /// pixel at `(x, y)` of a display `w` by `h` turned to `o`.
    fn text_at(o: Orientation, (w, h): (u32, u32), (x, y): (u32, u32)) -> u32 {
        match o {
            Orientation::Normal => y,
            Orientation::UpsideDown => h - 1 - y,
            Orientation::Right => w - 1 - x,
            Orientation::Left => x,
        }
    }

    /// The pixel at place `t` along the rows, beside `(x, y)`.
    fn at_text(o: Orientation, (w, h): (u32, u32), (x, y): (u32, u32), t: u32) -> (u32, u32) {
        match o {
            Orientation::Normal => (x, t),
            Orientation::UpsideDown => (x, h - 1 - t),
            Orientation::Right => (w - 1 - t, y),
            Orientation::Left => (t, y),
        }
    }

    /// What a display shows `lag` lines into the slide of a scroll by `n`
    /// rows of `ch` lines: the picture at rest after the scroll, `after`,
    /// moved `lag` lines down the text, and beyond its edge the lines of
    /// the picture before the scroll, `before`, that the window showed
    /// there.
    fn slid(o: Orientation, (before, after): (&Canvas, &Canvas), n: i64, lag: i64) -> Canvas {
        let (w, h) = (after.width(), after.height());
        let screen = i64::from(if o.turned() { w } else { h });
        let mut out = Canvas::new(w, h, 0);
        for y in 0..h {
            for x in 0..w {
                let from = i64::from(text_at(o, (w, h), (x, y))) - lag;
                let (pic, t) = match (0..screen).contains(&from) {
                    true => (after, from),
                    false => (before, from + n * 16),
                };
                let (px, py) = at_text(o, (w, h), (x, y), t as u32);
                out.write(x, y, &[pic.pixel(px, py).expect("inside the display")]);
            }
        }
        out
    }

    /// A step of a slide and the lag its frame asks to show.
    type Lagged = (Step, i64);

    /// Each step of a slide and the lag its frame shows: three scrolls at
    /// rest that fill the rows of history, a line that slides over three
    /// frames, two lines that slide from two rows back, the view moved
    /// back a line that slides the other way, lines that slide until the
    /// window passes the ring's end, where the lines of the moved window
    /// lie in the other copy of the pan's buffer, and a frame drawn whole
    /// that asks for a lag no line beside the window can show.
    const STEPS: &[Lagged] = &[
        (Step::Scroll(1), 0),
        (Step::Scroll(1), 0),
        (Step::Scroll(1), 0),
        (Step::Scroll(1), 16),
        (Step::Still, 11),
        (Step::Still, 5),
        (Step::Still, 0),
        (Step::Scroll(2), 32),
        (Step::Write(1, 2, 'q'), 20),
        (Step::Still, 0),
        (Step::Scroll(-1), -16),
        (Step::Still, -8),
        (Step::Still, 0),
        (Step::Scroll(1), 16),
        (Step::Still, 0),
        (Step::Scroll(1), 16),
        (Step::Still, 0),
        (Step::Scroll(1), 16),
        (Step::Still, 0),
        (Step::Scroll(1), 16),
        (Step::Still, 8),
        (Step::Still, 0),
        (Step::Scroll(1), 16),
        (Step::Still, 0),
        (Step::Whole, 16),
    ];

    /// The lag each step of [`STEPS`] shows: all of it, but nothing in
    /// the frame drawn whole, beside whose window no line is held.
    fn shown(step: Step, lag: i64) -> i64 {
        match step {
            Step::Whole => 0,
            _ => lag,
        }
    }

    /// The pixels where `a` and `b` differ.
    fn differing(a: &Canvas, b: &Canvas) -> Vec<(u32, u32)> {
        (0..a.height())
            .flat_map(|y| (0..a.width()).map(move |x| (x, y)))
            .filter(|&(x, y)| a.pixel(x, y) != b.pixel(x, y))
            .collect()
    }

    /// Runs [`STEPS`] through a pan and a copy that slide, and a pan that
    /// never does, as before slides existed, on `buffers` buffers taken in
    /// turn, with the arrow at `pointer`, and gives the frames the pan and
    /// the copy show. With no arrow, it checks that every frame each shows
    /// shows the whole lag asked. With the arrow, a frame may show less of
    /// the lag, toward 0, and it checks that every frame differs from the
    /// frame without the arrow at the lag it shows in exactly the pixels
    /// the arrow covers at rest: the arrow stays whole at its place, and
    /// no pixel of an earlier arrow shows.
    fn run(
        o: Orientation,
        s: Shape,
        buffers: usize,
        (pointer, steps): (Option<(u32, u32)>, &[Lagged]),
    ) -> Vec<(Canvas, Canvas)> {
        let mut term = Term::new();
        term.pointer = pointer;
        let check = pointer.is_none();
        let mut out = Vec::new();
        term.above = 5;
        let (mut pan, mut copy, mut today) = (renderer(o, s), renderer(o, s), renderer(o, s));
        let mut pans = Buffers::new(buffers, pan.pan_buffer_size());
        let mut todays = Buffers::new(buffers, today.pan_buffer_size());
        let mut copies = Buffers::new(buffers, display(o, s));
        let period = pan.ring_geometry().period() as i64;
        let forward = matches!(o, Orientation::Normal | Orientation::Left);
        let mut since = Age::NEVER;
        let mut first = true;
        let mut before = None;
        let mut rest = None;
        // the same pictures without the arrow
        let mut before_bare = None;
        let mut rest_bare = None;
        let mut last = 0;
        for (k, &(step, lag)) in [(Step::Whole, 0)].iter().chain(steps).enumerate() {
            let mut d = Damage::new(COLS, ROWS);
            if !first {
                since = d.checkpoint();
            }
            first = false;
            let (scrolled, whole) = term.apply(step, &mut d);
            let frame = term.frame(&d, since);
            let state = term.state();
            let at_rest = redrawn(o, s, &frame, &state);
            let bare = DrawState {
                pointer: None,
                ..state
            };
            let at_rest_bare = redrawn(o, s, &frame, &bare);
            if scrolled != 0 {
                before = rest.clone();
                before_bare = rest_bare.clone();
                last = scrolled;
            }
            rest = Some(at_rest.clone());
            rest_bare = Some(at_rest_bare.clone());
            // the arrow's pixels at rest, and the frame without the arrow at
            // the lag a frame shows
            let arrow = differing(&at_rest, &at_rest_bare);
            let bare_at = |shows: i64| match shows {
                0 => at_rest_bare.clone(),
                _ => {
                    let b = before_bare
                        .as_ref()
                        .expect("a slide with a picture before it");
                    slid(o, (b, &at_rest_bare), last, shows)
                }
            };
            let fits = |shown: i64| match lag >= 0 {
                true => (0..=lag).contains(&shown),
                false => (lag..=0).contains(&shown),
            };
            let shows = shown(step, lag);
            let want = match (shows, &before) {
                (0, _) => at_rest.clone(),
                (_, b) => {
                    let b = b.as_ref().expect("a slide with a picture before it");
                    slid(o, (b, &at_rest), last, shows)
                }
            };
            let at = format!("{o:?} {s:?}, {buffers} buffers, step {k} {step:?} at a lag of {lag}");

            let (i, age) = todays.take();
            let (drawn, at_src) = today.draw_pan(
                &frame,
                &mut todays.canvases[i],
                age,
                &state,
                scrolled,
                whole,
            );
            todays.drawn(i, !drawn.damage.is_empty());
            let theirs = window(&todays.canvases[i], o, s, at_src);

            pan.set_ring_lag(Some(lag));
            let (i, age) = pans.take();
            let shown_before = pan.ring.src_shown;
            let (drawn, src) =
                pan.draw_pan(&frame, &mut pans.canvases[i], age, &state, scrolled, whole);
            let moved = shown_before.is_some_and(|w| w != src);
            pans.drawn(i, !drawn.damage.is_empty() || moved);
            let pan_shows = pan.ring_lag_shown();
            match check {
                true => assert_eq!(pan_shows, shows, "{at}: the lag the pan shows"),
                false => assert!(
                    fits(pan_shows) && (shows != 0 || pan_shows == 0),
                    "{at}: the pan shows a lag of {pan_shows}"
                ),
            }
            // the window moves by the lag, toward the ring's start along
            // the rows, which runs against the buffer on a display turned
            // upside down or to the right
            let by = if forward { -pan_shows } else { pan_shows };
            assert_eq!(
                (i64::from(at_src) + by).rem_euclid(period),
                i64::from(src).rem_euclid(period),
                "{at}: the pan's window starts {by} lines from the window at rest"
            );
            let seen = window(&pans.canvases[i], o, s, src);
            assert!(
                !check || seen == want,
                "{at}: the pan at {src} differs: {:?}",
                first_difference(&seen, &want)
            );
            if !check {
                let got = differing(&seen, &bare_at(pan_shows));
                assert!(
                    got == arrow,
                    "{at}: the pan at a lag of {pan_shows} differs from the frame without the arrow in {} pixels, the arrow at rest in {}; {} outside its place, {} of its pixels missing",
                    got.len(),
                    arrow.len(),
                    got.iter().filter(|p| !arrow.contains(p)).count(),
                    arrow.iter().filter(|p| !got.contains(p)).count()
                );
            }
            if pan_shows == 0 {
                // a frame at rest is the frame of a pan that never slides
                assert_eq!(src, at_src, "{at}: the window at rest");
                assert!(
                    seen == theirs,
                    "{at}: the frame at rest differs from today's"
                );
            }

            copy.set_ring_lag(Some(lag));
            let (i, age) = copies.take();
            let drawn = copy.draw_copy(
                &frame,
                &mut copies.canvases[i],
                age,
                &state,
                scrolled,
                whole,
            );
            copies.drawn(i, !drawn.damage.is_empty());
            let copy_shows = copy.ring_lag_shown();
            match check {
                true => assert_eq!(copy_shows, shows, "{at}: the lag the copy shows"),
                false => assert!(
                    fits(copy_shows) && (shows != 0 || copy_shows == 0),
                    "{at}: the copy shows a lag of {copy_shows}"
                ),
            }
            assert!(
                copy_shows != 0 || copies.canvases[i] == theirs,
                "{at}: the copy's frame at rest differs from today's"
            );
            assert!(
                !check || copies.canvases[i] == want,
                "{at}: the copy differs: {:?}",
                first_difference(&copies.canvases[i], &want)
            );
            if !check {
                let got = differing(&copies.canvases[i], &bare_at(copy_shows));
                assert!(
                    got == arrow,
                    "{at}: the copy at a lag of {copy_shows} differs from the frame without the arrow in {} pixels, the arrow at rest in {}; {} outside its place, {} of its pixels missing",
                    got.len(),
                    arrow.len(),
                    got.iter().filter(|p| !arrow.contains(p)).count(),
                    arrow.iter().filter(|p| !got.contains(p)).count()
                );
            }
            out.push((seen, copies.canvases[i].clone()));
        }
        out
    }

    /// A line that slides and the view moved back a line, each by no more
    /// than a row: an arrow over the middle of the screen stays clear of
    /// the lines either slide brings into sight.
    const ONE_ROW: &[Lagged] = &[
        (Step::Scroll(1), 0),
        (Step::Scroll(1), 0),
        (Step::Scroll(1), 16),
        (Step::Still, 11),
        (Step::Still, 0),
        (Step::Scroll(-1), -16),
        (Step::Still, -8),
        (Step::Still, 0),
    ];

    /// The frames [`run`] gives for [`ONE_ROW`] on two buffers of a
    /// [`TIGHT`] display turned to `o`, with the arrow at `pointer`.
    pub(super) fn run_for(o: Orientation, pointer: Option<(u32, u32)>) -> Vec<(Canvas, Canvas)> {
        run(o, TIGHT, 2, (pointer, ONE_ROW))
    }

    /// The frames [`run`] gives for [`ONE_ROW`] on `buffers` buffers of a
    /// [`TIGHT`] display turned to `o`, with the arrow at `pointer`.
    pub(super) fn run_on(
        o: Orientation,
        buffers: usize,
        pointer: Option<(u32, u32)>,
    ) -> Vec<(Canvas, Canvas)> {
        run(o, TIGHT, buffers, (pointer, ONE_ROW))
    }

    // ADR-1310 D4: the arrow stays where the window shown puts its place.
    // A frame that shows less of the lag than it asks, here none, in a
    // third buffer that joins the display as a line slides, draws the
    // arrow where that frame's window shows its place: at rest, as a pan
    // that never slides draws it, over the cells and where it reaches
    // past the grid's last column into the border.
    #[test]
    fn the_arrow_stands_where_the_lag_shown_puts_it() {
        let steps: &[Lagged] = &[
            (Step::Scroll(1), 0),
            (Step::Scroll(1), 16),
            (Step::Still, 12),
            (Step::Still, 0),
        ];
        for (o, pointer) in TURNS
            .into_iter()
            .flat_map(|o| [(o, (13, 30)), (o, (45, 30))])
        {
            let mut term = Term::new();
            term.pointer = Some(pointer);
            term.above = 5;
            let (mut pan, mut today) = (renderer(o, TIGHT), renderer(o, TIGHT));
            let mut pans = Buffers::new(3, pan.pan_buffer_size());
            let mut todays = Buffers::new(3, today.pan_buffer_size());
            let mut since = Age::NEVER;
            let mut short = 0;
            for (k, &(step, lag)) in [(Step::Whole, 0)].iter().chain(steps).enumerate() {
                let mut d = Damage::new(COLS, ROWS);
                if k > 0 {
                    since = d.checkpoint();
                }
                let (scrolled, whole) = term.apply(step, &mut d);
                let frame = term.frame(&d, since);
                let state = term.state();
                let (i, age) = todays.take();
                let (drawn, at_src) = today.draw_pan(
                    &frame,
                    &mut todays.canvases[i],
                    age,
                    &state,
                    scrolled,
                    whole,
                );
                todays.drawn(i, !drawn.damage.is_empty());
                let theirs = window(&todays.canvases[i], o, TIGHT, at_src);
                pan.set_ring_lag(Some(lag));
                let (i, age) = pans.take();
                let shown_before = pan.ring.src_shown;
                let (drawn, src) =
                    pan.draw_pan(&frame, &mut pans.canvases[i], age, &state, scrolled, whole);
                let moved = shown_before.is_some_and(|w| w != src);
                pans.drawn(i, !drawn.damage.is_empty() || moved);
                if pan.ring_lag_shown() != 0 {
                    continue;
                }
                short += usize::from(lag != 0);
                let seen = window(&pans.canvases[i], o, TIGHT, src);
                assert!(
                    seen == theirs,
                    "{o:?}, the arrow at {pointer:?}, step {k} {step:?} at a lag of {lag}, none shown: {:?}",
                    first_difference(&seen, &theirs)
                );
            }
            assert_eq!(short, 1, "{o:?}: one frame shows none of the lag it asks");
        }
    }

    // ADR-1310 D4: while the rows slide, the arrow stands where the window
    // shown puts its place, and hides while that place lies over the lines
    // that left the screen, at either edge, whose cells are not drawn.
    #[test]
    fn the_arrow_hides_over_the_lines_that_left_the_screen() {
        let r = renderer(Orientation::Normal, TIGHT);
        let at = |pointer, lag| {
            let state = DrawState {
                pointer: Some(pointer),
                ..DrawState::default()
            };
            r.slid_state(&state, lag, ROWS).pointer
        };
        // the grid's rows are 64 lines long
        assert_eq!(at((13, 30), 16), Some((13, 14)));
        assert_eq!(at((13, 2), 16), None);
        assert_eq!(at((13, 30), -16), Some((13, 46)));
        assert_eq!(at((13, 50), -16), None);
        assert_eq!(at((13, 47), -16), Some((13, 63)));
        assert_eq!(at((13, 60), 0), Some((13, 60)));
    }

    // ADR-1310 D4 and D6: a notice over the lines at the edge the rows
    // slide away from stands whole at its place while they slide, over the
    // lines that left the screen too, and those lines slide as any other:
    // the slide shows the whole lag, and the frames are the frames of the
    // slide with the notice drawn over them.
    #[test]
    fn a_notice_at_the_edge_stands_whole_while_the_rows_slide() {
        const NOTICE: u32 = 0x00ff_00ff;
        const LINES: u32 = 10;
        let steps: &[Lagged] = &[
            (Step::Scroll(1), 0),
            (Step::Scroll(1), 0),
            (Step::Scroll(1), 16),
            (Step::Still, 11),
            (Step::Still, 5),
            (Step::Still, 0),
        ];
        for o in TURNS {
            let (w, h) = display(o, TIGHT);
            // the notice's lines, at the top of the text, all across
            let notice = match o {
                Orientation::Normal => crate::Rect {
                    x: 0,
                    y: 0,
                    width: w,
                    height: LINES,
                },
                Orientation::UpsideDown => crate::Rect {
                    x: 0,
                    y: h - LINES,
                    width: w,
                    height: LINES,
                },
                Orientation::Right => crate::Rect {
                    x: w - LINES,
                    y: 0,
                    width: LINES,
                    height: h,
                },
                Orientation::Left => crate::Rect {
                    x: 0,
                    y: 0,
                    width: LINES,
                    height: h,
                },
            };
            let paint = |t: &mut dyn Target| {
                let row = vec![NOTICE; notice.width as usize];
                for y in notice.y..notice.y + notice.height {
                    t.write(notice.x, y, &row);
                }
            };
            let mut term = Term::new();
            term.above = 5;
            term.pointer = None;
            let mut pan = renderer(o, TIGHT);
            let mut pans = Buffers::new(2, pan.pan_buffer_size());
            let mut since = Age::NEVER;
            let (mut before, mut rest) = (None, None);
            for (k, &(step, lag)) in [(Step::Whole, 0)].iter().chain(steps).enumerate() {
                let mut d = Damage::new(COLS, ROWS);
                if k > 0 {
                    since = d.checkpoint();
                }
                let (scrolled, whole) = term.apply(step, &mut d);
                let frame = term.frame(&d, since);
                let state = term.state();
                let at_rest = redrawn(o, TIGHT, &frame, &state);
                if scrolled != 0 {
                    before = rest.clone();
                }
                rest = Some(at_rest.clone());
                pan.set_ring_lag(Some(lag));
                let (i, age) = pans.take();
                let (_, src) =
                    pan.draw_pan(&frame, &mut pans.canvases[i], age, &state, scrolled, whole);
                paint(&mut pan.pan_overlay(&mut pans.canvases[i]));
                pan.pan_damage(notice);
                if let Some(under) = pan.pan_rows_under(notice) {
                    pan.redraw_area(under);
                }
                pans.drawn(i, true);
                let at = format!("{o:?}, step {k} {step:?} at a lag of {lag}");
                assert_eq!(pan.ring_lag_shown(), lag, "{at}: the lag shown");
                let mut want = match lag {
                    0 => at_rest,
                    _ => {
                        let b = before.as_ref().expect("a picture before the slide");
                        slid(o, (b, &at_rest), 1, lag)
                    }
                };
                paint(&mut want);
                let seen = window(&pans.canvases[i], o, TIGHT, src);
                assert!(
                    seen == want,
                    "{at}: the frame differs: {:?}",
                    first_difference(&seen, &want)
                );
            }
        }
    }

    // The lines held beside the window: a move toward the ring's end adds
    // the lines it leaves behind before the window and takes the lines it
    // moves over from after it, a move back does the opposite, and neither
    // side passes the lines beyond the window.
    #[test]
    fn the_lines_held_follow_the_window() {
        use crate::renderer::ring::Held;
        let beyond = 73;
        let at = |before, after| Held {
            before,
            after,
            at: 0,
            ..Held::default()
        };
        let held = |h: Held| (h.before, h.after, h.at);
        assert_eq!(held(at(0, 0).moved(16, beyond)), (16, 0, 16));
        assert_eq!(held(at(16, 0).moved(48, beyond)), (64, 0, 48));
        assert_eq!(held(at(64, 0).moved(32, beyond)), (73, 0, 32));
        assert_eq!(held(at(40, 8).moved(-16, beyond)), (24, 24, -16));
        assert_eq!(held(at(10, 60).moved(-16, beyond)), (0, 73, -16));
    }

    /// Draws [`Step::Whole`] and then `steps` through a pan that slides on
    /// `buffers` buffers of a [`TIGHT`] display turned to `o`, with the
    /// arrow at `pointer`, and gives the lag each frame shows, the pixels
    /// each writes and what the display shows.
    fn through_pan(
        o: Orientation,
        buffers: usize,
        pointer: Option<(u32, u32)>,
        steps: &[Lagged],
    ) -> Vec<(i64, u64, Canvas)> {
        let mut term = Term::new();
        term.pointer = pointer;
        term.above = 5;
        let mut pan = renderer(o, TIGHT);
        let mut pans = Buffers::new(buffers, pan.pan_buffer_size());
        let mut since = Age::NEVER;
        let mut out = Vec::new();
        for (k, &(step, lag)) in [(Step::Whole, 0)].iter().chain(steps).enumerate() {
            let mut d = Damage::new(COLS, ROWS);
            if k > 0 {
                since = d.checkpoint();
            }
            let (scrolled, whole) = term.apply(step, &mut d);
            let frame = term.frame(&d, since);
            let state = term.state();
            pan.set_ring_lag(Some(lag));
            let (i, age) = pans.take();
            let shown_before = pan.ring.src_shown;
            let mut counted = Counted {
                canvas: &mut pans.canvases[i],
                pixels: 0,
            };
            let (drawn, src) = pan.draw_pan(&frame, &mut counted, age, &state, scrolled, whole);
            let damaged = !drawn.damage.is_empty();
            let px = counted.pixels;
            pans.drawn(i, damaged || shown_before.is_some_and(|w| w != src));
            let seen = window(&pans.canvases[i], o, TIGHT, src);
            out.push((pan.ring_lag_shown(), px, seen));
        }
        out
    }

    // A frame drawn whole forgets the lines each buffer held beside its
    // window: a line that slides after it shows the one line that left the
    // window since, though the lag asks for two, rather than reach lines
    // the buffer held before the frame drawn whole.
    //
    // References:
    // - ADR-1310 D6: the window at rest after a frame drawn whole.
    #[test]
    fn a_frame_drawn_whole_forgets_the_lines_held() {
        let steps: &[Lagged] = &[
            (Step::Scroll(1), 0),
            (Step::Scroll(1), 0),
            (Step::Scroll(1), 0),
            (Step::Whole, 0),
            (Step::Scroll(1), 32),
        ];
        for o in TURNS {
            let shown: Vec<i64> = through_pan(o, 1, None, steps)
                .into_iter()
                .map(|(lag, ..)| lag)
                .collect();
            assert_eq!(shown, [0, 0, 0, 0, 0, 16], "{o:?}: the lag shown");
        }
    }

    /// A line that slides over two and three buffers, each of which holds
    /// other lines beside its window: the first buffer from the frame drawn
    /// whole, the second and the third from the frame each was new in.
    const BUFFERS_APART: &[Lagged] = &[
        (Step::Scroll(1), 0),
        (Step::Scroll(1), 16),
        (Step::Still, 12),
        (Step::Still, 8),
        (Step::Still, 4),
        (Step::Scroll(1), 40),
        (Step::Still, 36),
        (Step::Still, 32),
        (Step::Still, 28),
        (Step::Still, 0),
    ];

    // ADR-1310 D4: a buffer that shows less of the lag than the frame asks,
    // as much as its own lines reach, draws the arrow where its window
    // shows the arrow's place, so the arrow stands still in every frame,
    // over the cells and where it reaches past the grid's last column
    // into the border.
    #[test]
    fn the_arrow_stays_where_a_buffer_shows_less_of_the_lag() {
        for o in TURNS {
            for buffers in [2, 3] {
                let with = through_pan(o, buffers, Some((45, 50)), BUFFERS_APART);
                let without = through_pan(o, buffers, None, BUFFERS_APART);
                let first = differs(&with[0].2, &without[0].2);
                assert!(first.is_some(), "{o:?}: the arrow shows");
                // the border's lines beside the grid, which hold the
                // border's color all along the rows but under the arrow
                let rest = &without[0].2;
                let (w, h) = (rest.width(), rest.height());
                let border = rest.pixel(w - 1, h - 1);
                let line = |c: &Canvas, a: u32| -> Vec<Option<u32>> {
                    match o.turned() {
                        true => (0..w).map(|x| c.pixel(x, a)).collect(),
                        false => (0..h).map(|y| c.pixel(a, y)).collect(),
                    }
                };
                let across = if o.turned() { h } else { w };
                let beside: Vec<u32> = (0..across)
                    .filter(|&a| line(rest, a).iter().all(|&p| p == border))
                    .collect();
                for (k, (a, b)) in with.iter().zip(&without).enumerate() {
                    let at = format!("{o:?}, {buffers} buffers, frame {k} at a lag of {}", a.0);
                    assert_eq!(differs(&a.2, &b.2), first, "{at}: the arrow's place");
                    for &x in &beside {
                        assert!(
                            line(&a.2, x) == line(&with[0].2, x),
                            "{at}: the arrow over the border's line {x}"
                        );
                    }
                }
            }
        }
    }

    // A frame that only moves the window draws nothing and is presented,
    // so it counts as a frame: it writes no pixel, and each buffer then
    // keeps its own record of the lines it holds beside its window. Over
    // two and three buffers, a buffer new to the slide shows none of the
    // lag, and each other shows as much of it as its own lines reach,
    // never the lines another buffer holds.
    //
    // References:
    // - ADR-1310 D6: the pan draws only what changed, and the window over the ring.
    #[test]
    fn a_frame_that_only_moves_the_window_counts() {
        let steps = BUFFERS_APART;
        // the lag each frame shows, and whether it only moves the window
        let two: &[(i64, bool)] = &[
            (0, false),
            (0, false),
            (16, false),
            (12, false),
            (8, true),
            (4, true),
            (40, false),
            (32, false),
            (32, true),
            (28, true),
            (0, false),
        ];
        let three: &[(i64, bool)] = &[
            (0, false),
            (0, false),
            (0, false),
            (12, false),
            (8, false),
            (0, true),
            (40, false),
            (32, false),
            (16, false),
            (28, true),
            (0, false),
        ];
        for o in TURNS {
            for (buffers, want) in [(2, two), (3, three)] {
                let frames = through_pan(o, buffers, None, steps);
                let at = format!("{o:?}, {buffers} buffers");
                let shown: Vec<i64> = frames.iter().map(|&(lag, ..)| lag).collect();
                let lags: Vec<i64> = want.iter().map(|&(lag, _)| lag).collect();
                assert_eq!(shown, lags, "{at}: the lag each frame shows");
                for (k, (&(_, px, _), &(_, moves))) in frames.iter().zip(want).enumerate() {
                    assert!(!moves || px == 0, "{at}: frame {k} only moves the window");
                }
            }
        }
    }

    // ADR-1310, Verification, "The CPU path matches": a frame in the middle
    // of a slide shows the rows at rest moved by the lag, with the lines
    // that left the screen beyond them, through the pan and the copy, at
    // every turn, with spare lines thinner and taller than a row, on one to
    // three buffers; a frame at rest is the frame of a renderer that never
    // slides; and a lag that no line beside the window can show, after a
    // frame drawn whole, shows the window at rest.
    //
    // References:
    // - ADR-1310 D6: the row slot on the CPU path.
    // - ADR-1310 D2, "The offset is the renderer's".
    #[test]
    fn a_slide_shows_the_rows_moved_by_the_lag_and_rests_as_before() {
        for o in TURNS {
            for s in [TIGHT, FULL] {
                for buffers in 1..=3 {
                    run(o, s, buffers, (None, STEPS));
                }
            }
        }
    }
}

/// The smallest rectangle, as `(x0, y0, x1, y1)`, that holds every pixel
/// where `a` and `b` differ; `None` where they do not.
#[cfg(feature = "smooth-scroll")]
fn differs(a: &Canvas, b: &Canvas) -> Option<(u32, u32, u32, u32)> {
    let mut out: Option<(u32, u32, u32, u32)> = None;
    for y in 0..a.height() {
        for x in 0..a.width() {
            if a.pixel(x, y) != b.pixel(x, y) {
                out = Some(out.map_or((x, y, x + 1, y + 1), |(x0, y0, x1, y1)| {
                    (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1))
                }));
            }
        }
    }
    out
}

// ADR-1310 D4: the arrow drawn in software stays where it is while the
// rows slide under it. Every frame the pan and the copy show with the
// arrow differs from the same frame without it in the same place, the
// arrow's own, in the middle of a slide as at rest.
#[cfg(feature = "smooth-scroll")]
#[test]
fn the_arrow_stays_while_the_rows_slide() {
    for o in TURNS {
        let with = slide::run_for(o, Some((13, 30)));
        let without = slide::run_for(o, None);
        let places: Vec<_> = with
            .iter()
            .zip(&without)
            .map(|((p, c), (q, d))| (differs(p, q), differs(c, d)))
            .collect();
        let first = places[0];
        assert!(
            first.0.is_some() && first.0 == first.1,
            "{o:?}: the arrow shows: {first:?}"
        );
        for (k, &place) in places.iter().enumerate() {
            assert_eq!(place, first, "{o:?}: step {k}: the arrow's place");
        }
    }
}

// ADR-1310 D4 and D6: an arrow over the rows at the edge a slide moves
// them away from, at the top for new output and at the bottom for the
// view moved back, stays whole at its place, and no pixel of the arrow
// drawn over a line that left the screen shows: a frame shows less of
// the lag rather than reach such a line or move the arrow's place off the
// rows drawn. [`run`] checks every frame of the pan and the copy against
// the frame without the arrow at the lag it shows.
#[cfg(feature = "smooth-scroll")]
#[test]
fn an_arrow_at_the_edge_stays_whole_and_leaves_no_trace() {
    for o in TURNS {
        for (tip, buffers) in [(13, 2), (13, 60)]
            .into_iter()
            .flat_map(|tip| (1..=3).map(move |b| (tip, b)))
        {
            slide::run_on(o, buffers, Some(tip));
        }
    }
}
