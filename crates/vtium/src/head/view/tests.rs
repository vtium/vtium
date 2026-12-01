use std::any::Any;
use std::io;
use std::path::PathBuf;
#[cfg(feature = "images")]
use std::process::ExitStatus;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use vtium_font::{Font, Unifont};
use vtium_platform::display::{
    DisplayId, Dpms, Event, Memory, Rect as DisplayRect, SwapError, Swapped, Token,
};
#[cfg(feature = "images")]
use vtium_platform::pty::Consumer;
#[cfg(feature = "filters")]
use vtium_render::Canvas;
use vtium_render::{
    Arrow, Colors, Config as RenderConfig, DrawState, Orientation, Rect as RenderRect, RenderTimer,
    Renderer,
};

use vtium_term::Terminal;

use crate::font::DisplayFace;
use crate::pointer_file::Store as PointerFile;
use crate::video::Video;

use super::overlay::top_right;
use super::*;
use crate::blink::Blink;
use crate::sync::Sync;
use crate::term::Clock;

const ID: DisplayId = DisplayId(1);
const SIZE: (u32, u32) = (36, 34);

// The snapshot holds the rows of history above the screen that its
// views ask for, and one more for the ink of the row above the last,
// each with its text; none before the screen has history, and none on
// the alternate screen.
//
// References:
// - ADR-1310 D2, "What the capture holds under `scroll-pan`": the K+1 rows above, where they exist.
#[cfg(feature = "scroll-pan")]
#[test]
fn a_snapshot_holds_the_rows_above_the_screen_that_its_views_ask_for() {
    let mut t = Terminal::new(4, 3, 1000);
    t.screen_mut().set_scrollback_max(100);
    let held = |t: &Terminal| {
        let s = Snapshot::take_reaching(t, 4);
        let frame = s.frame(Age::NEVER);
        let text = |row: isize| -> String {
            (0..2)
                .filter_map(|c| frame.cell_at(row, c))
                .map(|c| match c.glyph {
                    vtium_term::Glyph::Char(c) => c,
                    _ => ' ',
                })
                .collect()
        };
        (frame.rows_above(), text(-1), text(-5))
    };
    assert_eq!(held(&t).0, 0, "no history yet");
    for i in 0..20 {
        t.input(format!("{i:02}\r\n").as_bytes());
    }
    // the screen shows 18, 19 and the cursor's empty line
    assert_eq!(held(&t), (5, "17".into(), "13".into()));
    assert_eq!(Snapshot::take(&t).frame(Age::NEVER).rows_above(), 0);
    t.input(b"\x1b[?1049h");
    assert_eq!(held(&t).0, 0, "the alternate screen");
}

// A display's view hands the head's color table to its renderer at
// the next draw, and to each renderer a rebuild makes after it; the
// built-in vtlook takes the table away again.
#[cfg(feature = "filters")]
#[test]
fn a_view_hands_its_color_table_to_each_renderer() {
    let colors = |view: &View| view.drawing.as_ref().map(|d| d.renderer.colors());
    let (mut term, mut view) = view();
    let mut video = Flip::new();
    let table = Arc::new(vtium_render::filter::Table::build(&[]).unwrap());
    view.set_colors(Some(table));
    assert_eq!(colors(&view), Some(false), "nothing drawn yet");
    term.terminal.input(b"A");
    draw(&mut term, &mut view, &mut video, None);
    assert_eq!(colors(&view), Some(true));
    let face: DisplayFace = Box::new(Unifont::new(16));
    view.rebuild(Font::new(face), 16, RenderConfig::default());
    draw(&mut term, &mut view, &mut video, None);
    assert_eq!(colors(&view), Some(true), "the rebuilt renderer");
    view.set_colors(None);
    draw(&mut term, &mut view, &mut video, None);
    assert_eq!(colors(&view), Some(false));
}

// A check of the display against the vtlook that gives the same answer
// again hands the renderer nothing, so the display draws no frame
// whole, and says nothing new to log.
#[cfg(feature = "filters")]
#[test]
fn the_same_answer_again_changes_nothing() {
    let (mut term, mut view) = view();
    let mut video = Flip::new();
    let table = Arc::new(vtium_render::filter::Table::build(&[]).unwrap());
    view.set_colors(Some(Arc::clone(&table)));
    term.terminal.input(b"A");
    draw(&mut term, &mut view, &mut video, None);
    assert!(view.colors_held, "the renderer holds the table");
    view.set_colors(Some(table));
    assert!(view.colors_held, "the same table again");
    let line = Some("vtlook amber: display A draws the built-in vtlook".to_owned());
    assert_eq!(view.set_unmet(line.clone()), Some(None), "a new answer");
    assert_eq!(view.set_unmet(line.clone()), None, "the same answer");
    assert_eq!(view.set_unmet(None), Some(line), "met again");
}

// A notice drawn through the color slot is the notice drawn without
// one, each pixel looked up in the vtlook's table, so the look's
// colors reach the box and its text as they reach the frame.
#[cfg(feature = "filters")]
#[test]
fn a_notice_draws_through_the_vtlook_s_color_table() {
    use vtium_render::filter::{Fixed, Given, Lookup, Map, Table, color};
    let tint = Map::new(
        color("tint").unwrap(),
        &[Given::Color([255, 176, 0]), Given::Number(Fixed::of(1, 0))],
    )
    .unwrap();
    let table = Table::build(&[tint]).unwrap();
    let overlay = Overlay::new(None, &["a notice"], None, OverlayColors::default());
    let face = || -> DisplayFace { Box::new(Unifont::new(16)) };
    let (w, h) = (320, 96);
    let plain_renderer = Renderer::new(Font::new(face()), w, h, RenderConfig::default());
    let mut plain = Canvas::new(w, h, 0);
    let drawn = overlay.draw(&plain_renderer, (40, 6), Orientation::Normal, &mut plain);
    let mut renderer = Renderer::new(Font::new(face()), w, h, RenderConfig::default());
    renderer.set_color_table(Some(&table)).unwrap();
    let mut colored = Canvas::new(w, h, 0);
    let rects = overlay.draw_colored(
        &mut renderer,
        (40, 6),
        Orientation::Normal,
        (w, h),
        &mut colored,
    );
    assert_eq!(rects, drawn);
    let mut lookup = Lookup::new(&table).unwrap();
    let mut moved = 0;
    for r in &rects {
        for y in r.y..r.y + r.height {
            for x in r.x..r.x + r.width {
                let (p, c) = (plain.pixel(x, y).unwrap(), colored.pixel(x, y).unwrap());
                assert_eq!(c, lookup.map(p), "{x},{y}: {p:06x}");
                moved += usize::from(c != p);
            }
        }
    }
    assert!(moved > 0, "the tint moved no pixel of the notice");
}

// A frame that a view composes with a notice over it, on a display
// whose vtlook holds a color filter, is the same frame composed with
// no filter, each pixel looked up in the table: the notice that
// `Job::compose` draws beside the renderer's frame passes the color
// slot as the cells do.
#[cfg(feature = "filters")]
#[test]
fn a_composed_notice_passes_the_vtlook_s_color_table() {
    use vtium_render::filter::{Fixed, Given, Lookup, Map, Table, color};
    let tint = Map::new(
        color("tint").unwrap(),
        &[Given::Color([255, 176, 0]), Given::Number(Fixed::of(1, 0))],
    )
    .unwrap();
    let table = Arc::new(Table::build(&[tint]).unwrap());
    let pixels = |video: &Flip| -> Vec<u32> {
        video
            .pixels(0)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_le_bytes(*p))
            .collect()
    };
    let frame = |colors: Option<Arc<Table>>, notice: bool| {
        let (mut term, mut view) = view();
        let mut video = Flip::new();
        term.terminal.input(b"AB");
        view.set_colors(colors);
        if notice {
            view.overlay = Overlay::new(None, &["a notice"], None, OverlayColors::default());
        }
        draw(&mut term, &mut view, &mut video, None);
        pixels(&video)
    };
    let bare = frame(None, false);
    let plain = frame(None, true);
    let colored = frame(Some(Arc::clone(&table)), true);
    let mut lookup = Lookup::new(&table).unwrap();
    let mut moved = 0;
    for (i, ((&p, &c), &b)) in plain.iter().zip(&colored).zip(&bare).enumerate() {
        assert_eq!(c, lookup.map(p), "pixel {i}: {p:08x}");
        moved += usize::from(p != b && c != p);
    }
    assert!(moved > 0, "the tint moved no pixel of the notice");
}

// ADR-1002, section 7: the frame a head's render thread draws from the
// snapshot carries the labels of link hints and vtium's note on the
// overlay row.
#[test]
fn a_snapshot_carries_the_labels_of_link_hints() {
    let mut terminal = Terminal::new(10, 2, 0);
    terminal.input(b"  \x1b]8;;x:a\x1b\\link\x1b]8;;\x1b\\");
    let links = terminal.screen().view_links();
    let screen = terminal.screen_mut();
    screen.set_link_hints(links.into_iter().map(|l| (l, "a".to_owned())).collect());
    screen.set_overlay_note(Some("pick".to_owned()));
    let snapshot = Snapshot::take(&terminal);
    let frame = snapshot.frame(Age::NEVER);
    let placed: Vec<_> = frame
        .link_hints()
        .iter()
        .map(|h| (h.label.as_str(), h.at))
        .collect();
    assert_eq!(placed, [("a", (2, 0))]);
    assert_eq!(frame.overlay().map(|o| (o.row, o.uri)), Some((1, "pick")));
}

// ADR-1004 D8 to D10: the frame a head's render thread draws from the
// snapshot shows a mixed line in the order vtium-term draws it, the
// cursor on the cell its logical cell is drawn in, and the selection
// on the logical cells it holds, wherever they are drawn.
#[cfg(feature = "bidi")]
#[test]
fn a_snapshot_draws_a_mixed_line_in_its_drawn_order() {
    // abc, shalom, (1), def; the cursor back on the shin, logical
    // column 4, which the row draws at column 11
    let mut terminal = Terminal::new(20, 1, 0);
    terminal.input("abc \u{5E9}\u{5DC}\u{5D5}\u{5DD} (1) def\x1b[5G".as_bytes());
    // a drag from the drawn 1 (logical 10) to the drawn shin (logical 4)
    terminal.screen_mut().select_start(5, 0);
    terminal.screen_mut().select_to(11, 0);
    let snapshot = Snapshot::take(&terminal);
    let frame = snapshot.frame(Age::NEVER);
    let row: String = frame
        .cells(0)
        .map(|c| match c.glyph {
            vtium_term::Glyph::Char(ch) => ch,
            _ => '.',
        })
        .collect();
    assert_eq!(row, "abc (1) \u{5DD}\u{5D5}\u{5DC}\u{5E9} def....");
    let cursor = frame.cursor();
    assert_eq!((cursor.col, cursor.rtl), (11, true));
    let selected: String = frame
        .cells(0)
        .map(|c| if c.selected { '#' } else { '.' })
        .collect();
    assert_eq!(selected, ".....#######........");
}

/// A display in memory, with a cursor plane or without: what each swap
/// carried, and where the plane shows the pointer.
struct Plane {
    has_plane: bool,
    pixels: Arc<Mutex<Vec<u8>>>,
    age: u32,
    /// A token is out.
    out: bool,
    /// The VT was let go: a token back now is dropped.
    asleep: bool,
    arrow: Option<Arrow>,
    shown: Option<(i32, i32)>,
    /// The plane's state the last swap sent.
    sent: Option<(i32, i32)>,
    /// The number of damage rectangles each swap carried.
    swaps: Vec<usize>,
    /// The next swap showing the cursor fails with it and takes
    /// without it, so the plane is given up.
    fails_with_cursor: bool,
}

impl Plane {
    fn new(has_plane: bool) -> Plane {
        Plane {
            has_plane,
            pixels: Arc::new(Mutex::new(vec![0; (SIZE.0 * SIZE.1 * 4) as usize])),
            age: 0,
            out: false,
            asleep: false,
            arrow: None,
            shown: None,
            sent: None,
            swaps: Vec::new(),
            fails_with_cursor: false,
        }
    }

    /// The pixel at `x`, `y`.
    fn pixel(&self, x: u32, y: u32) -> u32 {
        let i = ((y * SIZE.0 + x) * 4) as usize;
        u32::from_ne_bytes(self.pixels.lock().unwrap()[i..i + 4].try_into().unwrap())
    }
}

/// A token for `memory`, a buffer of `SIZE` at `age`.
fn token(memory: &Arc<Mutex<Vec<u8>>>, age: u32) -> Token {
    let memory: Arc<Memory> = memory.clone();
    Token::new(ID, SIZE, SIZE.0 * 4, age, memory)
}

impl Video for Plane {
    fn backend(&self) -> &'static str {
        "plane"
    }
    fn events(&mut self) -> Vec<Event> {
        Vec::new()
    }
    fn displays(&self) -> Vec<DisplayId> {
        vec![ID]
    }
    fn name(&self, _: DisplayId) -> String {
        "PLANE-1".into()
    }
    fn size(&self, _: DisplayId) -> Option<(u32, u32)> {
        Some(SIZE)
    }
    fn refresh_mhz(&self, _: DisplayId) -> Option<u32> {
        None
    }
    fn lend(&mut self, _: DisplayId) -> Option<Token> {
        if std::mem::replace(&mut self.out, true) {
            return None;
        }
        Some(token(&self.pixels, self.age))
    }
    fn give_back(&mut self, _: Token) {
        self.out = false;
    }
    fn swap(&mut self, _: Token, damage: &[DisplayRect]) -> Result<Swapped, SwapError> {
        self.out = false;
        if self.asleep {
            self.age = 0;
            return Err(SwapError::Dropped);
        }
        if damage.is_empty() && !self.need_commit(ID) {
            return Ok(Swapped::Nothing);
        }
        self.swaps.push(damage.len());
        if self.fails_with_cursor && self.shown.is_some() {
            self.arrow = None;
            self.shown = None;
        }
        self.sent = self.shown;
        if damage.is_empty() {
            return Ok(Swapped::Cursor);
        }
        self.age = 1;
        Ok(Swapped::Frame)
    }
    fn is_flipping(&self, _: DisplayId) -> bool {
        false
    }
    fn ready_for_frame(&self, id: DisplayId) -> bool {
        !self.is_flipping(id) && !self.out
    }
    fn set_dpms(&mut self, _: DisplayId, _: Dpms) -> io::Result<()> {
        Ok(())
    }
    fn sleep(&mut self) {
        self.asleep = true;
    }
    fn wake_up(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn unblank(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn input(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn hotplug(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
    fn setup_cursor(&mut self, _: DisplayId, arrow: &Arrow) -> io::Result<()> {
        if !self.has_plane {
            return Err(io::ErrorKind::Unsupported.into());
        }
        self.arrow = Some(arrow.clone());
        self.shown = None;
        Ok(())
    }
    fn show_cursor(&mut self, _: DisplayId, at: (i32, i32)) -> io::Result<()> {
        self.shown = Some(at);
        Ok(())
    }
    fn hide_cursor(&mut self, _: DisplayId) {
        self.shown = None;
    }
    fn hardware_cursor(&self, _: DisplayId) -> bool {
        self.arrow.is_some()
    }
    fn need_commit(&self, _: DisplayId) -> bool {
        self.shown != self.sent
    }
}

#[test]
fn unset_color_keys_are_vtium_renders_notice_and_status_colors() {
    assert_eq!(
        OverlayColors::default(),
        OverlayColors {
            notice: Colors::NOTICE,
            osd: Colors::STATUS,
        }
    );
}

// The focus mark's cell is where the renderer draws the grid's top-right
// cell, in each orientation, with spare lines and columns even and odd:
// a full block there, drawn, lights exactly the rectangle `top_right`
// gives.
#[test]
fn top_right_is_the_cell_the_renderer_draws_top_right() {
    for (o, w, h) in [
        (Orientation::Normal, 100, 60),
        (Orientation::UpsideDown, 100, 60),
        (Orientation::Right, 60, 100),
        (Orientation::Left, 60, 100),
        (Orientation::Normal, 101, 61),
        (Orientation::UpsideDown, 101, 61),
        (Orientation::Right, 61, 101),
        (Orientation::Left, 61, 101),
    ] {
        let mut terminal = Terminal::new(10, 3, 0);
        terminal.input("\x1b[1;10H\u{2588}".as_bytes());
        let face: DisplayFace = Box::new(Unifont::new(16));
        let config = RenderConfig {
            orientation: o,
            ..RenderConfig::default()
        };
        let mut renderer = Renderer::new(Font::new(face), w, h, config);
        let mut canvas = vtium_render::Canvas::new(w, h, 0);
        let snapshot = Snapshot::take(&terminal);
        renderer.draw(
            &snapshot.frame(Age::NEVER),
            &mut canvas,
            0,
            &DrawState::default(),
        );
        let bg = canvas.pixel(0, 0);
        let lit: Vec<(u32, u32)> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .filter(|&(x, y)| canvas.pixel(x, y) != bg)
            .collect();
        let (x0, y0) = (lit.iter().map(|p| p.0).min(), lit.iter().map(|p| p.1).min());
        let (x1, y1) = (lit.iter().map(|p| p.0).max(), lit.iter().map(|p| p.1).max());
        let drawn = RenderRect {
            x: x0.unwrap(),
            y: y0.unwrap(),
            width: x1.unwrap() - x0.unwrap() + 1,
            height: y1.unwrap() - y0.unwrap() + 1,
        };
        assert_eq!(top_right(&renderer, (10, 3)), Some(drawn), "{o:?} {w}x{h}");
        assert_eq!(top_right(&renderer, (0, 3)), None, "an empty grid");
    }
}

/// A terminal of 4 by 2 cells and its view on a display of 36 by 34,
/// the grid at 2,1.
fn view() -> (Term, View) {
    let clock: Clock = Rc::new(Instant::now);
    let term = Term::new(
        Terminal::new(4, 2, 0),
        Sync::new(Duration::ZERO, 0),
        Blink::new(false),
        clock,
    );
    let face: DisplayFace = Box::new(Unifont::new(16));
    let view = View::new(
        ID,
        Font::new(face),
        SIZE,
        None,
        RenderConfig::default(),
        false,
        PointerFile::default(),
    );
    (term, view)
}

fn draw(term: &mut Term, view: &mut View, video: &mut dyn Video, pointer: Option<(u32, u32)>) {
    let state = DrawState {
        pointer,
        ..DrawState::default()
    };
    view.draw(term, video, &state, &Instant::now);
}

/// A display with `n` buffers, taking turns at each swap: the buffer
/// lent is the back one, its age the frames drawn since it was last.
/// While a flip is in flight it lends a buffer as a DRM display does:
/// none with two buffers, and with one or three the back one, until a
/// frame drawn into it waits for the flip's end; that swap is refused
/// as busy and the frame goes with the next swap.
struct Flip {
    bufs: Vec<Arc<Mutex<Vec<u8>>>>,
    back: usize,
    drawn: Vec<Option<u32>>,
    count: u32,
    out: bool,
    /// A flip is in flight.
    flipping: bool,
    /// A frame drawn into the back buffer waits for a swap that takes.
    fresh: bool,
    /// The frames composed and handed back, each swap, whatever it
    /// drew.
    composed: u32,
    /// The frames sent to the screen, by a swap or by a commit.
    sent: u32,
    /// The next commit is refused as busy with no flip in flight, as a
    /// commit the card refuses with EBUSY waits for the next vblank.
    busy_once: bool,
    /// Commits send nothing, as a device without its own commit does.
    no_commit: bool,
    /// The display says no draw waits for its flip, as a framebuffer
    /// says.
    framebuffer: bool,
}

impl Flip {
    fn new() -> Flip {
        Flip::with(2)
    }

    /// Sends the frame in the back buffer, refused as busy while a
    /// flip is in flight.
    fn send(&mut self) -> Result<Swapped, SwapError> {
        if self.flipping {
            return Err(SwapError::Busy);
        }
        if !std::mem::take(&mut self.fresh) {
            return Ok(Swapped::Nothing);
        }
        self.back = (self.back + 1) % self.bufs.len();
        self.sent += 1;
        Ok(Swapped::Frame)
    }

    fn with(n: usize) -> Flip {
        let len = (SIZE.0 * SIZE.1 * 4) as usize;
        Flip {
            bufs: (0..n).map(|_| Arc::new(Mutex::new(vec![0; len]))).collect(),
            back: 0,
            drawn: vec![None; n],
            count: 0,
            out: false,
            flipping: false,
            fresh: false,
            composed: 0,
            sent: 0,
            busy_once: false,
            no_commit: false,
            framebuffer: false,
        }
    }

    /// Buffer `b`'s pixels.
    fn pixels(&self, b: usize) -> Vec<u8> {
        self.bufs[b].lock().unwrap().clone()
    }

    /// Whether buffer `b` shows anything in the grid's cell `col` of
    /// row 0, the grid at 2,1 in 8x16 cells.
    fn shows(&self, b: usize, col: u32) -> bool {
        (1..17).any(|y| {
            (2 + col * 8..10 + col * 8).any(|x| {
                let i = ((y * SIZE.0 + x) * 4) as usize;
                self.bufs[b].lock().unwrap()[i..i + 3]
                    .iter()
                    .any(|&p| p != 0)
            })
        })
    }
}

impl Video for Flip {
    fn backend(&self) -> &'static str {
        "flip"
    }
    fn events(&mut self) -> Vec<Event> {
        Vec::new()
    }
    fn displays(&self) -> Vec<DisplayId> {
        vec![ID]
    }
    fn name(&self, _: DisplayId) -> String {
        "FLIP-1".into()
    }
    fn size(&self, _: DisplayId) -> Option<(u32, u32)> {
        Some(SIZE)
    }
    fn refresh_mhz(&self, _: DisplayId) -> Option<u32> {
        None
    }
    fn lend(&mut self, _: DisplayId) -> Option<Token> {
        let free = !self.flipping || (self.bufs.len() != 2 && !self.fresh);
        if !free || std::mem::replace(&mut self.out, true) {
            return None;
        }
        let age = self.drawn[self.back].map_or(0, |d| self.count - d + 1);
        Some(token(&self.bufs[self.back], age))
    }
    fn give_back(&mut self, _: Token) {
        self.out = false;
    }
    fn swap(&mut self, _: Token, damage: &[DisplayRect]) -> Result<Swapped, SwapError> {
        self.out = false;
        self.composed += 1;
        if !damage.is_empty() {
            self.count += 1;
            self.drawn[self.back] = Some(self.count);
            self.fresh = true;
        }
        self.send()
    }
    fn commit(&mut self, _: DisplayId) -> Result<Swapped, SwapError> {
        // While a token is out, its swap carries the frame kept.
        if self.out || self.no_commit {
            return Ok(Swapped::Nothing);
        }
        if std::mem::take(&mut self.busy_once) {
            return Err(SwapError::Busy);
        }
        self.send()
    }
    fn is_flipping(&self, _: DisplayId) -> bool {
        self.flipping
    }
    fn ready_for_frame(&self, id: DisplayId) -> bool {
        !self.out && (!self.is_flipping(id) || (self.bufs.len() != 2 && !self.fresh))
    }
    fn paced_draw_waits_for_flip(&self, _: DisplayId) -> bool {
        !self.framebuffer && self.bufs.len() > 1
    }
    fn set_dpms(&mut self, _: DisplayId, _: Dpms) -> io::Result<()> {
        Ok(())
    }
    fn sleep(&mut self) {}
    fn wake_up(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn unblank(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn input(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn hotplug(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}

// A buffer two frames old is drawn with what the frame before changed
// too: A goes into one buffer, B into the other, and C's buffer, which
// last held A, shows A, B and C.
#[test]
fn a_buffer_two_frames_old_takes_the_frame_befores_change_too() {
    let (mut term, mut view) = view();
    let mut video = Flip::new();
    for text in [b"A", b"B", b"C"] {
        term.terminal.input(text);
        draw(&mut term, &mut view, &mut video, None);
    }
    assert_eq!(video.back, 1, "three frames swapped");
    let shown: Vec<bool> = (0..3).map(|col| video.shows(0, col)).collect();
    assert_eq!(shown, [true, true, true], "the buffer two frames old");
    let shown: Vec<bool> = (0..3).map(|col| video.shows(1, col)).collect();
    assert_eq!(shown, [true, true, false], "the buffer before");
}

// ADR-1401 D2: the renderer draws into the token's buffer what it lacks
// at its age. With three buffers D's buffer, which last held A, shows
// A to D; with one, every frame draws into the buffer shown.
#[test]
fn each_buffer_is_drawn_what_it_lacks_at_its_age() {
    for (n, want) in [
        (1, vec![vec![true, true, true, true]]),
        (
            3,
            vec![
                vec![true, true, true, true],
                vec![true, true, false, false],
                vec![true, true, true, false],
            ],
        ),
    ] {
        let (mut term, mut view) = view();
        let mut video = Flip::with(n);
        for text in [b"A", b"B", b"C", b"D"] {
            term.terminal.input(text);
            draw(&mut term, &mut view, &mut video, None);
        }
        let shown: Vec<Vec<bool>> = (0..n)
            .map(|b| (0..4).map(|col| video.shows(b, col)).collect())
            .collect();
        assert_eq!(shown, want, "{n} buffers");
    }
}

/// An overlay with no notice and no mark builds no face of the
/// built-in font, so the frames of a head that shows neither cost no
/// allocation for it.
#[test]
fn an_empty_overlay_builds_no_face() {
    let (mut term, mut view) = view();
    let mut video = Flip::new();
    term.terminal.input(b"AB");
    crate::font::OWN_FACES.set(0);
    draw(&mut term, &mut view, &mut video, None);
    assert_eq!(crate::font::OWN_FACES.get(), 0, "no notice, no mark");
    view.overlay = Overlay::new(None, &["a notice"], None, OverlayColors::default());
    draw(&mut term, &mut view, &mut video, None);
    assert_eq!(crate::font::OWN_FACES.get(), 1, "a notice");
}

// A notice drawn over the frame and gone is gone from every buffer: the
// renderer draws the cells under it again in the buffer two frames old
// too, so both equal a display that never showed it.
#[test]
fn a_notice_gone_leaves_no_buffer_showing_it() {
    let (mut plain_term, mut plain) = view();
    let mut never = Flip::new();
    plain_term.terminal.input(b"AB");
    draw(&mut plain_term, &mut plain, &mut never, None);
    let notice = Overlay::new(None, &["a notice"], None, OverlayColors::default());
    let (mut term, mut view) = view();
    let mut video = Flip::new();
    term.terminal.input(b"AB");
    view.overlay = notice;
    for _ in 0..2 {
        draw(&mut term, &mut view, &mut video, None);
    }
    assert_ne!(video.pixels(0), never.pixels(0), "the notice shows");
    assert_ne!(video.pixels(1), never.pixels(0), "in both buffers");
    view.overlay = Overlay::default();
    for _ in 0..2 {
        draw(&mut term, &mut view, &mut video, None);
    }
    assert_eq!(video.pixels(0), never.pixels(0), "the buffer drawn first");
    assert_eq!(
        video.pixels(1),
        never.pixels(0),
        "the buffer two frames old"
    );
}

// ADR-1300 D5: the token's buffer is only written. Drawn into a buffer
// full of garbage at age 0, the frame equals one drawn into zeros.
#[test]
fn what_is_drawn_does_not_depend_on_what_the_buffer_held() {
    let mut shown = Vec::new();
    for fill in [0x00, 0xa5] {
        let (mut term, mut view) = view();
        let mut video = Plane::new(false);
        video.pixels.lock().unwrap().fill(fill);
        term.terminal.input(b"\x1b[4;31mA\x1b[mB");
        draw(&mut term, &mut view, &mut video, Some((5, 6)));
        shown.push(video.pixels.lock().unwrap().clone());
    }
    assert_eq!(shown[0], shown[1]);
}

// A build with `scroll-pan` reads each value of `scroll-draw` at the
// top level as its own way, and a head's section wins over the top
// level: a head set to `copy` copies under a top level set to `pan`,
// and a head that sets nothing takes the top level's way.
//
// References:
// - ADR-1310 D7: the key's four values.
// - ADR-1401 D3: the key is set for each head.
#[cfg(feature = "scroll-pan")]
#[test]
#[expect(clippy::expect_used, reason = "a test's set-up fails loudly")]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn scroll_draw_reads_each_value_and_a_head_s_section_wins() {
    let path = std::path::Path::new("/etc/vtium/vtium.conf");
    let load = |text: &str| {
        crate::config::load(&[], &mut |p: &std::path::Path| {
            Ok((p == path).then(|| text.as_bytes().to_vec()))
        })
        .config
    };
    for (value, way) in [
        ("auto", ScrollDraw::Auto),
        ("pan", ScrollDraw::Pan),
        ("copy", ScrollDraw::Copy),
        ("redraw", ScrollDraw::Redraw),
    ] {
        let config = load(&format!("version = 1\nscroll-draw = {value}\n"));
        assert_eq!(ScrollDraw::configured(&config), way, "{value}");
    }
    let text = "scroll-draw = pan\nversion = 1\n[head a]\nscroll-draw = copy\n[head b]\n";
    let top = load(text);
    let rules = vtium_settings::sections(text.as_bytes())
        .expect("a flow")
        .parsed
        .config;
    let clock: Clock = Rc::new(Instant::now);
    let caps = crate::head::session::Caps { head: 4, total: 8 };
    let heads = crate::head::session::heads(&rules, &top, ((100, 100), 1 << 20), caps, &clock);
    let ways: Vec<(&str, ScrollDraw)> = heads.iter().map(|h| (h.name(), h.scroll_draw)).collect();
    assert_eq!(ways, [("a", ScrollDraw::Copy), ("b", ScrollDraw::Pan)]);
}

// A build without `scroll-pan` reads `scroll-draw` and draws every
// scroll the `redraw` way, whatever the key asks: a head asked to pan
// or copy redraws, and a view of each way draws each buffer as a view
// that redraws does.
//
// References:
// - ADR-1310 D7: a build without `scroll-pan` accepts the key.
#[cfg(not(feature = "scroll-pan"))]
#[test]
fn a_build_without_scroll_pan_draws_every_scroll_again() {
    let path = std::path::Path::new("/etc/vtium/vtium.conf");
    for way in ["auto", "pan", "copy", "redraw"] {
        let text = format!("version = 1\nscroll-draw = {way}\n");
        let config = crate::config::load(&[], &mut |p: &std::path::Path| {
            Ok((p == path).then(|| text.as_bytes().to_vec()))
        })
        .config;
        assert_eq!(ScrollDraw::configured(&config), ScrollDraw::Redraw, "{way}");
    }
    let mut pictures = Vec::new();
    for scroll in [
        ScrollDraw::Auto,
        ScrollDraw::Pan,
        ScrollDraw::Copy,
        ScrollDraw::Redraw,
    ] {
        let (mut term, mut view) = view();
        view.scroll = scroll;
        let mut video = Flip::new();
        for step in [b"ab\r\ncd" as &[u8], b"\r\nef", b"\r\ngh"] {
            term.parse(step, &mut |_| {});
            draw(&mut term, &mut view, &mut video, None);
        }
        pictures.push((video.pixels(0), video.pixels(1), video.sent));
    }
    assert!(pictures.windows(2).all(|w| w[0] == w[1]));
}

// ADR-1401 D2: no view keeps a copy of its display's frame. At
// 1920x1080 the frame is 8,294,400 bytes; the drawing holds the row
// scratch alone.
#[test]
fn a_views_drawing_holds_no_whole_frame() {
    let face: DisplayFace = Box::new(Unifont::new(16));
    let size = (1920, 1080);
    let mut view = View::new(
        ID,
        Font::new(face),
        size,
        None,
        RenderConfig::default(),
        false,
        PointerFile::default(),
    );
    let clock: Clock = Rc::new(Instant::now);
    let mut term = Term::new(
        Terminal::new(240, 67, 0),
        Sync::new(Duration::ZERO, 0),
        Blink::new(false),
        clock,
    );
    let memory = Arc::new(Mutex::new(vec![0u8; 1920 * 1080 * 4]));
    let mut video = Large(memory, 0);
    term.terminal.input(b"a full screen");
    assert!(view.draw(&mut term, &mut video, &DrawState::default(), &Instant::now));
    // beyond the glyph cache the drawing holds only the row scratch
    let held = view.drawing.as_ref().unwrap().renderer.row_scratch_bytes();
    assert!(held < 1920 * 1080 * 4 / 16, "{held} bytes");
}

/// A display of 1920x1080 in memory.
struct Large(Arc<Mutex<Vec<u8>>>, u32);

impl Video for Large {
    fn backend(&self) -> &'static str {
        "large"
    }
    fn events(&mut self) -> Vec<Event> {
        Vec::new()
    }
    fn displays(&self) -> Vec<DisplayId> {
        vec![ID]
    }
    fn name(&self, _: DisplayId) -> String {
        "LARGE-1".into()
    }
    fn size(&self, _: DisplayId) -> Option<(u32, u32)> {
        Some((1920, 1080))
    }
    fn refresh_mhz(&self, _: DisplayId) -> Option<u32> {
        None
    }
    fn lend(&mut self, id: DisplayId) -> Option<Token> {
        let memory: Arc<Memory> = self.0.clone();
        Some(Token::new(id, (1920, 1080), 1920 * 4, 0, memory))
    }
    fn give_back(&mut self, _: Token) {}
    fn swap(&mut self, _: Token, damage: &[DisplayRect]) -> Result<Swapped, SwapError> {
        self.1 += u32::from(!damage.is_empty());
        Ok(Swapped::Frame)
    }
    fn is_flipping(&self, _: DisplayId) -> bool {
        false
    }
    fn ready_for_frame(&self, _: DisplayId) -> bool {
        true
    }
    fn set_dpms(&mut self, _: DisplayId, _: Dpms) -> io::Result<()> {
        Ok(())
    }
    fn sleep(&mut self) {}
    fn wake_up(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn unblank(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn input(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn hotplug(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}

// A frame composed with a renderer the view has since replaced, as a
// zoom replaces it, is not shown, and its token goes back to the
// display, which then lends again.
#[test]
fn a_frame_of_an_older_renderer_gives_its_token_back() {
    let (mut term, mut view) = view();
    let mut video = Plane::new(false);
    let key = (PathBuf::new(), ID);
    let mut snapshot = None;
    let Prepared::Job(job) = view.prepare(
        &key,
        &mut term,
        &mut snapshot,
        &mut video,
        &DrawState::default(),
        None,
        &Instant::now,
    ) else {
        panic!("a job");
    };
    let face: DisplayFace = Box::new(Unifont::new(16));
    view.rebuild(Font::new(face), 32, RenderConfig::default());
    let shown = view.present(
        job.compose(None),
        &mut term,
        &mut video,
        true,
        &Instant::now,
    );
    assert_eq!(shown, Presented::default());
    assert_eq!(video.swaps, [], "not shown");
    assert!(!video.out, "the token went back");
    draw(&mut term, &mut view, &mut video, None);
    assert_eq!(video.swaps, [1], "the display lends again");
}

// vtium/vtium#216: a frame composing while its view is replaced by a new
// one for the same display, as when a monitor swapped on its connector
// is removed and added in one turn, is not shown, and does not give the
// new view the old view's renderer: the new view draws with its own.
#[test]
fn a_frame_of_a_view_replaced_is_not_shown() {
    let (mut term, mut old) = view();
    let mut video = Plane::new(false);
    let key = (PathBuf::new(), ID);
    let mut snapshot = None;
    let Prepared::Job(job) = old.prepare(
        &key,
        &mut term,
        &mut snapshot,
        &mut video,
        &DrawState::default(),
        None,
        &Instant::now,
    ) else {
        panic!("a job");
    };
    drop(old);
    let face: DisplayFace = Box::new(Unifont::new(32));
    let mut new = View::new(
        ID,
        Font::new(face),
        SIZE,
        None,
        RenderConfig::default(),
        false,
        PointerFile::default(),
    );
    let cell = new.cell();
    let shown = new.present(
        job.compose(None),
        &mut term,
        &mut video,
        true,
        &Instant::now,
    );
    assert_eq!(shown, Presented::default());
    assert_eq!(video.swaps, [], "not shown");
    assert!(!video.out, "the token went back");
    assert!(!new.away(), "the new view keeps its drawing");
    let drawn = new.drawing.as_ref().map(|d| d.renderer.font().cell());
    assert_eq!(drawn, Some(cell), "with its own renderer");
}

// A job refused for a display that lost its picture keeps it lost, so
// the frame drawn at the next turn is drawn whole and through a hold.
#[test]
fn a_job_refused_keeps_its_display_lost() {
    let (mut term, mut view) = view();
    let mut video = Plane::new(false);
    assert!(view.lost, "a new view draws whole");
    let key = (PathBuf::new(), ID);
    let mut snapshot = None;
    let Prepared::Job(job) = view.prepare(
        &key,
        &mut term,
        &mut snapshot,
        &mut video,
        &DrawState::default(),
        None,
        &Instant::now,
    ) else {
        panic!("a job");
    };
    assert!(!view.lost);
    view.refused(*job, &mut video);
    assert!(view.lost, "still lost");
}

// A job the render thread could not take gives its token back, so the
// display lends again at the next draw.
#[test]
fn a_job_refused_gives_its_token_back() {
    let (mut term, mut view) = view();
    let mut video = Plane::new(false);
    let key = (PathBuf::new(), ID);
    let mut snapshot = None;
    let state = DrawState::default();
    let Prepared::Job(job) = view.prepare(
        &key,
        &mut term,
        &mut snapshot,
        &mut video,
        &state,
        None,
        &Instant::now,
    ) else {
        panic!("a job");
    };
    assert!(video.out && !video.ready_for_frame(ID), "one token out");
    view.refused(*job, &mut video);
    assert!(!video.out && !view.away() && view.pending);
    draw(&mut term, &mut view, &mut video, None);
    assert_eq!(video.swaps, [1], "the next draw lends and shows");
}

/// Whether the display shows anything but black.
fn lit(video: &Plane) -> bool {
    (0..SIZE.1).any(|y| (0..SIZE.0).any(|x| video.pixel(x, y) != 0))
}

// The pointer on a display's cursor plane (vtium/vtium#92): the plane
// takes the renderer's arrow, and moving or hiding the pointer draws
// nothing and swaps the plane's change alone.
#[test]
fn a_cursor_plane_shows_the_pointer_and_nothing_is_drawn() {
    let (mut term, mut view) = view();
    let mut video = Plane::new(true);
    draw(&mut term, &mut view, &mut video, Some((5, 6)));
    assert_eq!(video.arrow.as_ref(), Some(view.arrow()));
    assert_eq!(video.sent, Some((7, 7)), "the first frame carries it");
    assert!(!lit(&video), "the frame draws no arrow");
    draw(&mut term, &mut view, &mut video, Some((9, 9)));
    assert_eq!(video.sent, Some((11, 10)));
    assert_eq!(video.swaps, [1, 0], "the move swaps the plane alone");
    draw(&mut term, &mut view, &mut video, Some((9, 9)));
    assert_eq!(video.swaps, [1, 0], "nothing changed, nothing swapped");
    draw(&mut term, &mut view, &mut video, None);
    assert_eq!(video.sent, None);
    assert_eq!(video.swaps, [1, 0, 0]);
}

// A frame composed while the VT was ours that comes back after its
// release is not shown: its token goes back to the display, which
// drops it, nothing is swapped, and the display draws whole at the next
// frame.
#[test]
fn a_frame_back_once_asleep_is_not_shown() {
    let (mut term, mut view) = view();
    let mut video = Plane::new(false);
    let key = (PathBuf::new(), ID);
    let mut snapshot = None;
    let state = DrawState::default();
    let Prepared::Job(job) = view.prepare(
        &key,
        &mut term,
        &mut snapshot,
        &mut video,
        &state,
        None,
        &Instant::now,
    ) else {
        panic!("a job");
    };
    video.sleep();
    let shown = view.present(
        job.compose(None),
        &mut term,
        &mut video,
        false,
        &Instant::now,
    );
    assert_eq!(shown, Presented::default());
    assert_eq!(video.swaps, [], "nothing swapped");
    assert_eq!(video.age, 0, "the display drew its next frame whole");
    assert!(!video.out, "the token went back");
    assert!(view.lost, "drawn whole at the next frame");
    assert!(!view.away(), "the drawing is back");
}

// A frame that changed nothing presents nothing, and its token goes
// back.
#[test]
fn a_frame_that_changed_nothing_presents_nothing() {
    let (mut term, mut view) = view();
    let mut video = Plane::new(false);
    draw(&mut term, &mut view, &mut video, None);
    let key = (PathBuf::new(), ID);
    let mut snapshot = None;
    let state = DrawState::default();
    let Prepared::Job(job) = view.prepare(
        &key,
        &mut term,
        &mut snapshot,
        &mut video,
        &state,
        None,
        &Instant::now,
    ) else {
        panic!("a job");
    };
    let shown = view.present(
        job.compose(None),
        &mut term,
        &mut video,
        true,
        &Instant::now,
    );
    assert_eq!(shown, Presented::default());
    assert_eq!(video.swaps, [1], "the first frame alone");
    assert!(!video.out);
}

// A zoom or a rotation keeps the display's depth, which the device
// gave when the view was made.
#[test]
fn a_new_renderer_keeps_the_displays_depth() {
    let face: DisplayFace = Box::new(Unifont::new(16));
    let one = RenderConfig {
        depth: vtium_render::Depth::One,
        ..RenderConfig::default()
    };
    let mut view = View::new(
        ID,
        Font::new(face),
        SIZE,
        None,
        one,
        false,
        PointerFile::default(),
    );
    let face: DisplayFace = Box::new(Unifont::new(16));
    view.rebuild(Font::new(face), 32, RenderConfig::default());
    assert_eq!(view.depth(), vtium_render::Depth::One);
}

// A new renderer, as a zoom or a rotation makes, gives the plane its
// arrow at the next draw.
#[test]
fn a_new_renderer_gives_the_plane_its_arrow() {
    let (mut term, mut view) = view();
    let mut video = Plane::new(true);
    draw(&mut term, &mut view, &mut video, Some((5, 6)));
    let config = RenderConfig {
        orientation: vtium_render::Orientation::Right,
        ..RenderConfig::default()
    };
    let face: DisplayFace = Box::new(Unifont::new(16));
    view.rebuild(Font::new(face), 16, config);
    draw(&mut term, &mut view, &mut video, Some((5, 6)));
    let turned = Arrow::new(16, vtium_render::Orientation::Right);
    assert_eq!(video.arrow, Some(turned));
    // turned right, the grid's pixel 5,6 lands at 2 + 32 - 1 - 6, 1 + 5
    assert_eq!(video.sent, Some((27, 6)));
}

// The pointer's log line names the display as the video device names
// it, by its connector.
#[test]
fn the_pointer_line_names_the_display_by_its_connector() {
    let (mut term, mut view) = view();
    let mut video = Plane::new(true);
    crate::pointer::said();
    draw(&mut term, &mut view, &mut video, Some((5, 6)));
    assert_eq!(
        crate::pointer::said(),
        [(
            log::Level::Info,
            "display PLANE-1 shows it on its cursor plane".to_owned()
        )]
    );
}

// Each zoom rebuilds the view, and the next draw offers the new arrow
// to the plane again. The decision, the same each time, is logged at
// info level once and after that at debug level.
#[test]
fn a_zoom_twice_logs_the_pointers_route_at_info_once() {
    let (mut term, mut view) = view();
    let mut video = Plane::new(true);
    crate::pointer::said();
    draw(&mut term, &mut view, &mut video, Some((5, 6)));
    for height in [32, 16] {
        let face: DisplayFace = Box::new(Unifont::new(height));
        view.rebuild(Font::new(face), height, RenderConfig::default());
        draw(&mut term, &mut view, &mut video, Some((5, 6)));
        assert_eq!(
            video.arrow.as_ref(),
            Some(view.arrow()),
            "the plane took the new arrow"
        );
    }
    let line = "display PLANE-1 shows it on its cursor plane".to_owned();
    assert_eq!(
        crate::pointer::said(),
        [
            (log::Level::Info, line.clone()),
            (log::Level::Debug, line.clone()),
            (log::Level::Debug, line),
        ]
    );
}

// A plane the display gave up after a failed commit: the view asks to
// draw again, and draws the arrow in software.
#[test]
fn a_plane_given_up_hands_the_arrow_to_the_renderer() {
    let (mut term, mut view) = view();
    let mut video = Plane::new(true);
    video.fails_with_cursor = true;
    draw(&mut term, &mut view, &mut video, Some((5, 6)));
    assert_eq!(video.arrow, None, "the plane is given up");
    assert!(!lit(&video));
    assert!(view.pending, "a draw is owed");
    draw(&mut term, &mut view, &mut video, Some((5, 6)));
    assert!(lit(&video), "the arrow is drawn in software");
    assert_eq!(video.pixel(7, 8) & 0xff_ff_ff, 0xff_ff_ff);
}

// A display without a cursor plane has the renderer draw the arrow.
#[test]
fn without_a_cursor_plane_the_arrow_is_drawn() {
    let (mut term, mut view) = view();
    let mut video = Plane::new(false);
    draw(&mut term, &mut view, &mut video, Some((5, 6)));
    assert_eq!(video.arrow, None);
    assert!(lit(&video), "the frame draws the arrow");
    // its tip's fill, one pixel below the hotspot at 7,7
    assert_eq!(video.pixel(7, 8) & 0xff_ff_ff, 0xff_ff_ff);
    assert_eq!(video.swaps, [1]);
}

// ADR-1100 D16: when the console's session ends, its open uploads are
// dropped silently, so the child's exit gives back an upload it left
// open and the next session's first chunk-like command is its own.
// covers: image.kitty
#[cfg(feature = "images")]
#[test]
fn the_childs_exit_drops_a_kitty_upload_it_left_open() {
    use std::os::unix::process::ExitStatusExt as _;
    let (mut term, _view) = view();
    offer_pictures(&mut term);
    term.terminal
        .input(b"\x1b_Ga=T,f=24,s=2,v=1,i=1,m=1;/wAA\x1b\\");
    assert_eq!(term.terminal.screen().images().bytes(), 8 + 512);
    Consumer::exited(&mut term, ExitStatus::from_raw(0));
    assert_eq!(term.terminal.screen().images().bytes(), 0);
    term.terminal.input(b"\x1b_Gm=0;AP8A\x1b\\");
    assert!(term.terminal.screen().placements().is_empty());
    assert_eq!(term.terminal.screen().images().bytes(), 0);
    assert_eq!(term.terminal.take_replies(), b"");
}

// ADR-1102 D3: the snapshot carries the frame the animation clock
// chose, so the display draws that frame's pixels: a picture of one
// cell whose root frame is red and whose frame 2 is green shows red,
// then green once the clock moves on, though the store's current frame
// stays 1.
// covers: image.kitty-animation
#[cfg(feature = "images")]
#[test]
fn the_display_draws_the_frame_the_clock_chose() {
    let (mut term, mut view) = view();
    offer_pictures(&mut term);
    let fill = kitty_fill;
    let t = &mut term.terminal;
    let mut s = String::from("\x1b[?25l");
    for apc in [
        format!("a=T,f=32,s=8,v=16,i=1,q=2;{}", fill([255, 0, 0, 255])),
        format!("a=f,i=1,f=32,s=8,v=16,z=40,q=2;{}", fill([0, 255, 0, 255])),
        "a=a,i=1,r=1,z=30,q=2".to_owned(),
        "a=a,i=1,s=3,q=2".to_owned(),
    ] {
        s.push_str(&format!("\x1b_G{apc}\x1b\\"));
    }
    t.input(s.as_bytes());
    let mut video = Plane::new(false);
    let t0 = Instant::now();
    let color = |video: &Plane| video.pixel(5, 8) & 0xff_ff_ff;
    assert!(
        !term
            .animation
            .turn(term.terminal.screen().images(), t0, true)
    );
    draw(&mut term, &mut view, &mut video, None);
    assert_eq!(color(&video), 0xff_00_00, "the root frame");
    let later = t0 + Duration::from_millis(30);
    assert!(
        term.animation
            .turn(term.terminal.screen().images(), later, true)
    );
    draw(&mut term, &mut view, &mut video, None);
    assert_eq!(color(&video), 0x00_ff_00, "frame 2, the clock's");
    let key = term.terminal.screen().placements()[0].image;
    let store = term.terminal.screen().images();
    assert_eq!(store.animation(key).map(|a| a.current), Some(1));
}

/// One turn of the loop after the child's output in `parts`: each part
/// is parsed as the pty reads it, then the display draws when
/// [`View::draws`] asks it to, as `draw_head` in app.rs does, at the
/// time `term`'s clock reads. The turn then ends as the loop's does.
fn turn(term: &mut Term, view: &mut View, video: &mut dyn Video, parts: &[&[u8]]) {
    pass(term, view, video, parts, false);
}

/// [`turn`], with `now_all` as a key or the pointer asks every display
/// to draw at once.
fn pass(term: &mut Term, view: &mut View, video: &mut dyn Video, parts: &[&[u8]], now_all: bool) {
    for part in parts {
        assert_eq!(term.parse(part, &mut |_| {}), part.len());
    }
    let clock = Rc::clone(&term.clock);
    // As the loop draws a display: the end of a synchronized update
    // asks once, a frame the display kept goes out when no newer frame
    // composes, and a hold keeps the last frame.
    let frame_end = std::mem::take(&mut term.present);
    let holding = term.sync.holding(&term.terminal);
    let draws = view.draws(term, &*video, now_all, frame_end, holding, clock());
    if !draws || (holding && !view.lost) {
        view.send_kept(term, video);
    }
    if draws {
        view.draw(term, video, &DrawState::default(), &*clock);
    }
    term.drawn(view.unshown);
    term.coalesce.turn_end();
    term.changed = false;
}

/// A clock the test moves by hand, in milliseconds from its origin.
struct Hand(Rc<std::cell::Cell<Instant>>, Instant);

impl Hand {
    fn new() -> Hand {
        let t0 = Instant::now();
        Hand(Rc::new(std::cell::Cell::new(t0)), t0)
    }

    fn clock(&self) -> Clock {
        let at = Rc::clone(&self.0);
        Rc::new(move || at.get())
    }

    /// Sets the clock to `ms` milliseconds from its origin.
    fn at(&self, ms: u64) {
        self.0.set(self.1 + Duration::from_millis(ms));
    }
}

/// [`view`], with `term` reading `hand`'s clock and the display
/// refreshing every 16 ms.
fn view_at(hand: &Hand) -> (Term, View) {
    let (mut term, mut view) = view();
    term.clock = hand.clock();
    view.refresh = Some(Duration::from_millis(16));
    (term, view)
}

/// A flood's worth of output, [`COALESCE_BYTES`] of `c`, which fills
/// the grid with it.
fn flood(c: u8) -> Vec<u8> {
    vec![c; crate::sync::COALESCE_BYTES]
}

/// A flood that begins while frame A's flip is in flight, with `n`
/// buffers: A goes out at 0 ms, and the flood writes a screenful every
/// 4 ms from 4 ms, so its pacing deadline comes at 16 ms, a refresh
/// after A's present began, and the turn then draws as the loop's
/// timer asks it to.
fn flood_during_a_flip(n: usize) -> (Hand, Term, View, Flip) {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    let mut video = Flip::with(n);
    turn(&mut term, &mut view, &mut video, &[b"A"]);
    assert_eq!((video.composed, video.sent), (1, 1), "{n} buffers");
    video.flipping = true;
    for (ms, c) in [(4, b'b'), (8, b'c'), (12, b'd')] {
        hand.at(ms);
        turn(&mut term, &mut view, &mut video, &[&flood(c)]);
    }
    assert_eq!(
        view.wait.due(),
        Some(hand.1 + Duration::from_millis(16)),
        "{n} buffers: the deadline"
    );
    hand.at(16);
    turn(&mut term, &mut view, &mut video, &[]);
    (hand, term, view, video)
}

// ADR-1401 D2: a draw the coalescing paces during a flood waits for the
// flip in flight to end, and composes then: none while the flip is
// pending, at the deadline or at the flood's turns after it, and one
// when the flip ends, which is sent at once. With two buffers the
// display lends no buffer while it flips, so the counts are the same;
// with three the third buffer is free, and the draw waits all the same.
#[test]
fn a_paced_draw_waits_for_the_flip_in_flight() {
    for n in [2, 3] {
        let (hand, mut term, mut view, mut video) = flood_during_a_flip(n);
        for (ms, c) in [(16, None), (18, Some(b'e')), (20, Some(b'f'))] {
            if let Some(c) = c {
                hand.at(ms);
                turn(&mut term, &mut view, &mut video, &[&flood(c)]);
            }
            assert_eq!(
                (video.composed, video.sent),
                (1, 1),
                "{n} buffers at {ms} ms: nothing composes while the flip is pending"
            );
            assert!(
                view.wait.for_flip(),
                "{n} buffers at {ms} ms: the draw waits"
            );
            assert_eq!(
                view.wait.due(),
                None,
                "{n} buffers at {ms} ms: not for a time"
            );
        }
        hand.at(24);
        video.flipping = false;
        turn(&mut term, &mut view, &mut video, &[]);
        assert_eq!(
            (video.composed, video.sent),
            (2, 2),
            "{n} buffers: one frame when the flip ends, sent once"
        );
        assert!(!view.wait.for_flip(), "{n} buffers");
        assert!(video.shows((video.back + n - 1) % n, 0), "{n} buffers: f");
        turn(&mut term, &mut view, &mut video, &[]);
        assert_eq!((video.composed, video.sent), (2, 2), "{n} buffers");
    }
}

// ADR-1401 D2: with three buffers a draw that cannot wait composes into
// the third buffer while a flip is in flight, though a paced draw waits
// for that flip: a key's echo, as a short write, and a key itself.
// Either frame carries the flood too, and goes out when the flip ends.
#[test]
fn a_draw_at_once_composes_ahead_while_a_paced_draw_waits() {
    for now_all in [false, true] {
        let (hand, mut term, mut view, mut video) = flood_during_a_flip(3);
        assert_eq!((video.composed, video.sent), (1, 1));
        assert!(view.wait.for_flip());
        hand.at(18);
        let echo: &[&[u8]] = if now_all {
            &[]
        } else {
            term.key_sent();
            &[b"\x1b[1;1Hk"]
        };
        pass(&mut term, &mut view, &mut video, echo, now_all);
        assert_eq!(
            (video.composed, video.sent),
            (2, 1),
            "composed at once (key {now_all}), kept for the flip"
        );
        assert!(!view.wait.for_flip(), "the frame carries the flood");
        hand.at(24);
        video.flipping = false;
        turn(&mut term, &mut view, &mut video, &[]);
        assert_eq!((video.composed, video.sent), (2, 2), "sent as it is");
    }
}

// ADR-1401 D2: a paced draw that meets a frame composing on the render
// thread waits for that frame to come back, and when the frame's flip
// is then in flight, it waits for the flip too: with three buffers the
// display lends the third during the flip, and a frame composed into it
// would be drawn over at the flip's end.
#[test]
fn a_paced_draw_that_met_a_frame_composing_waits_for_its_flip() {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    let mut video = Flip::with(3);
    let key = (PathBuf::new(), ID);
    let clock = hand.clock();
    // A at 0, its flip until 16.
    turn(&mut term, &mut view, &mut video, &[b"A"]);
    video.flipping = true;
    hand.at(4);
    turn(&mut term, &mut view, &mut video, &[&flood(b'b')]);
    hand.at(16);
    video.flipping = false;
    // The pass at the flip's end hands B to the render thread.
    assert!(view.draws(&term, &video, false, false, false, clock()));
    let Prepared::Job(job) = view.prepare(
        &key,
        &mut term,
        &mut None,
        &mut video,
        &DrawState::default(),
        None,
        &*clock,
    ) else {
        panic!("B is taken")
    };
    term.coalesce.turn_end();
    // A flood turn while B composes: its paced draw waits for B.
    hand.at(18);
    assert_eq!(term.parse(&flood(b'c'), &mut |_| {}), flood(b'c').len());
    if view.draws(&term, &video, false, false, false, clock()) {
        let later = view.prepare(
            &key,
            &mut term,
            &mut None,
            &mut video,
            &DrawState::default(),
            None,
            &*clock,
        );
        assert!(matches!(later, Prepared::Later), "B is composing");
    }
    term.coalesce.turn_end();
    term.changed = false;
    // B comes back at 20, and its flip is in flight until 32.
    hand.at(20);
    view.present(job.compose(None), &mut term, &mut video, true, &*clock);
    assert_eq!((video.composed, video.sent), (2, 2));
    video.flipping = true;
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!(
        (video.composed, video.sent),
        (2, 2),
        "nothing composes during B's flip"
    );
    hand.at(32);
    video.flipping = false;
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!((video.composed, video.sent), (3, 3), "C at B's flip's end");
    assert!(video.shows((video.back + 2) % 3, 0), "c");
}

// ADR-1401 D2: with one buffer no draw waits for a flip, a paced one
// included. vtium draws into the buffer shown, so the frame composed
// at the deadline goes out with the next commit, and the display keeps
// it while the flip lasts.
#[test]
fn with_one_buffer_a_paced_draw_composes_at_its_deadline() {
    let (hand, mut term, mut view, mut video) = flood_during_a_flip(1);
    assert_eq!((video.composed, video.sent), (2, 1), "composed at 16 ms");
    assert!(!view.wait.for_flip());
    hand.at(24);
    video.flipping = false;
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!((video.composed, video.sent), (2, 2), "sent as it is");
}

/// Frame A, `A`, goes out at 0 ms with `n` buffers, and its flip is
/// then in flight.
fn a_in_flight(n: usize) -> (Hand, Term, View, Flip) {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    let mut video = Flip::with(n);
    turn(&mut term, &mut view, &mut video, &[b"A"]);
    assert_eq!((video.composed, video.sent), (1, 1), "{n} buffers: A");
    video.flipping = true;
    (hand, term, view, video)
}

// ADR-1401 D2: with two or three buffers, a short write inside the
// window of a key sent to the program, such as the key's echo, composes
// ahead at once: with three into the free third buffer while the flip
// is in flight, and with two as soon as the display lends a buffer, at
// the flip's end. It does not wait for the flip as a paced draw does.
#[test]
fn a_short_write_after_a_key_composes_ahead_during_a_flip() {
    for n in [2, 3] {
        let (hand, mut term, mut view, mut video) = a_in_flight(n);
        term.key_sent();
        hand.at(4);
        turn(&mut term, &mut view, &mut video, &[b"\x1b[1;2Hk"]);
        assert!(
            !view.wait.for_flip(),
            "{n} buffers: the echo waits for no flip"
        );
        let composed = if n == 3 { 2 } else { 1 };
        assert_eq!(
            (video.composed, video.sent),
            (composed, 1),
            "{n} buffers: the echo composed at once where a buffer is free"
        );
        hand.at(16);
        video.flipping = false;
        turn(&mut term, &mut view, &mut video, &[]);
        assert_eq!((video.composed, video.sent), (2, 2), "{n} buffers");
        assert!(video.shows((video.back + n - 1) % n, 1), "{n} buffers: k");
    }
}

// ADR-1401 D2: a short write with no key's window open, as when no key
// went to the program since the display's last flip completed, waits
// for the flip in flight, as a paced draw does, and composes once when
// the flip ends.
#[test]
fn a_short_write_no_key_caused_waits_for_the_flip() {
    for n in [2, 3] {
        let (hand, mut term, mut view, mut video) = a_in_flight(n);
        hand.at(4);
        turn(&mut term, &mut view, &mut video, &[b"\x1b[1;2Hx"]);
        hand.at(8);
        turn(&mut term, &mut view, &mut video, &[]);
        assert_eq!(
            (video.composed, video.sent),
            (1, 1),
            "{n} buffers: nothing composes while the flip is pending"
        );
        assert!(view.wait.for_flip(), "{n} buffers: the write waits");
        assert_eq!(view.wait.due(), None, "{n} buffers: not for a time");
        hand.at(16);
        video.flipping = false;
        turn(&mut term, &mut view, &mut video, &[]);
        assert_eq!(
            (video.composed, video.sent),
            (2, 2),
            "{n} buffers: one frame when the flip ends"
        );
        assert!(video.shows((video.back + n - 1) % n, 1), "{n} buffers: x");
    }
}

/// The display's flip in flight completes, and the loop hands the
/// display's flip event to the view.
fn flip_ends(term: &Term, view: &mut View, video: &mut Flip) {
    video.flipping = false;
    view.flipped(term);
}

// ADR-1401 D2: a key opens a window on each display, and every change
// the program's output makes to the screen draws at once until the
// display's next flip completes. A program that redraws its status
// line just after a key, before it echoes the key, does not make the
// echo wait for the status line's flip.
#[test]
fn every_change_in_a_keys_window_draws_at_once() {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    let mut video = Flip::with(3);
    turn(&mut term, &mut view, &mut video, &[b"A"]);
    // A key, whose own frame sent nothing, as a frame with no damage
    // sends nothing (`the_frame_a_key_draws_itself_leaves_its_window_open`
    // shows that frame leaves the window open).
    hand.at(2);
    term.key_sent();
    // The program redraws its status line, and that frame's flip is in
    // flight.
    hand.at(3);
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;5Hs"]);
    assert_eq!(
        (video.composed, video.sent),
        (2, 2),
        "the status line at once"
    );
    video.flipping = true;
    // The echo comes during that flip, inside the key's window.
    hand.at(4);
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;2Hk"]);
    assert!(!view.wait.for_flip(), "the echo waits for no flip");
    assert_eq!(
        (video.composed, video.sent),
        (3, 2),
        "the echo composed at once into the third buffer"
    );
    hand.at(16);
    flip_ends(&term, &mut view, &mut video);
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!((video.composed, video.sent), (3, 3), "the echo went out");
    let b = (video.back + 2) % 3;
    assert!(
        video.shows(b, 1) && video.shows(b, 4),
        "the echo and the status line"
    );
}

// ADR-1401 D2: a key's window closes when the first flip of the
// display that completes after the key was sent completes. A second
// key sent while the window is open keeps it open no longer: both
// close at that flip. Output after it, with no new key, waits for the
// flip in flight again.
#[test]
fn a_keys_window_closes_when_the_next_flip_completes() {
    let (hand, mut term, mut view, mut video) = a_in_flight(3);
    term.key_sent();
    hand.at(4);
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;2Hk"]);
    assert_eq!(
        (video.composed, video.sent),
        (2, 1),
        "the echo composed at once"
    );
    // A second key, inside the window: its echo waits only for a free
    // buffer.
    hand.at(6);
    term.key_sent();
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;3Hl"]);
    assert_eq!((video.composed, video.sent), (2, 1), "no buffer is free");
    assert!(
        view.pending && !view.wait.for_flip(),
        "l waits for a buffer"
    );
    // A's flip completes and closes the window; l composes at once over
    // the kept frame, and its flip is in flight.
    hand.at(16);
    flip_ends(&term, &mut view, &mut video);
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!((video.composed, video.sent), (3, 2), "k and l went out");
    video.flipping = true;
    hand.at(20);
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;4Hm"]);
    assert_eq!(
        (video.composed, video.sent),
        (3, 2),
        "the write after the window waits"
    );
    assert!(view.wait.for_flip(), "m waits for the flip");
    hand.at(32);
    flip_ends(&term, &mut view, &mut video);
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!((video.composed, video.sent), (4, 3), "m at the flip's end");
}

// ADR-1401 D2: the frame a key draws for itself, before the program has
// answered, leaves the key's window open, so the echo that follows
// composes ahead at once.
#[test]
fn the_frame_a_key_draws_itself_leaves_its_window_open() {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    let mut video = Flip::with(3);
    turn(&mut term, &mut view, &mut video, &[b"A"]);
    // The key's own pass composes a frame at once.
    hand.at(2);
    term.key_sent();
    pass(&mut term, &mut view, &mut video, &[], true);
    let after_key = video.composed;
    assert_eq!(after_key, 2, "the key's own frame");
    video.flipping = true;
    hand.at(4);
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;2Hk"]);
    assert!(!view.wait.for_flip(), "the echo waits for no flip");
    assert_eq!(video.composed, after_key + 1, "the echo composed at once");
}

/// The key-to-present times `term`'s displays measured, in
/// milliseconds.
fn echo_ms(term: &Term) -> (u64, Option<u128>) {
    let e = term.echoes();
    (e.count, e.last.map(|d| d.as_millis()))
}

/// Draws `view` of `term` on `video` with the pointer at `pointer`,
/// presenting at the time `term`'s clock reads.
fn draw_at(term: &mut Term, view: &mut View, video: &mut dyn Video, pointer: (u32, u32)) {
    let clock = Rc::clone(&term.clock);
    let state = DrawState {
        pointer: Some(pointer),
        ..DrawState::default()
    };
    view.draw(term, video, &state, &*clock);
}

// A key's echo is timed from the moment vtium sends the key to the
// present of the first frame that carries output the program wrote
// after the key. A frame presented after the key that carries no such
// output, such as one the pointer draws, does not count, and output
// that changes nothing on the screen answers no key.
#[test]
fn a_keys_echo_is_timed_from_the_key_to_the_frame_that_carries_it() {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    let mut video = Flip::new();
    turn(&mut term, &mut view, &mut video, &[b"A"]);
    hand.at(10);
    term.key_sent();
    // The pointer moves and its frame goes out before the program
    // answers.
    hand.at(12);
    let sent = video.sent;
    draw_at(&mut term, &mut view, &mut video, (20, 20));
    assert_eq!(video.sent, sent + 1, "the pointer's frame went out");
    assert_eq!(echo_ms(&term), (0, None), "no echo in the pointer's frame");
    // A query changes nothing on the screen, so it answers no key, and
    // the pointer's next frame carries no echo either.
    hand.at(13);
    turn(&mut term, &mut view, &mut video, &[b"\x1b[c"]);
    hand.at(14);
    let sent = video.sent;
    draw_at(&mut term, &mut view, &mut video, (4, 4));
    assert_eq!(video.sent, sent + 1, "the pointer's frame went out");
    assert_eq!(echo_ms(&term), (0, None), "a query is no echo");
    // The echo is parsed at 15 and its frame presents at 17.
    hand.at(15);
    assert_eq!(term.parse(b"b", &mut |_| {}), 1);
    hand.at(17);
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!(echo_ms(&term), (1, Some(7)), "from the key at 10 to 17");
    // Output with no key before it is no echo.
    hand.at(30);
    turn(&mut term, &mut view, &mut video, &[b"c"]);
    assert_eq!(echo_ms(&term), (1, Some(7)), "no key, no echo");
}

// Two keys sent before the program answers either share the frame that
// carries the answer, and that frame is timed from the first key.
#[test]
fn a_frame_that_answers_two_keys_is_timed_from_the_first() {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    let mut video = Flip::new();
    turn(&mut term, &mut view, &mut video, &[b"A"]);
    hand.at(10);
    term.key_sent();
    hand.at(12);
    term.key_sent();
    hand.at(15);
    turn(&mut term, &mut view, &mut video, &[b"bc"]);
    assert_eq!(echo_ms(&term), (1, Some(5)), "from the first key, at 10");
}

// With three buffers, a key's echo composed while a flip is in flight
// waits in the display, which refused the swap as busy. The echo is
// presented when the flip ends and the display sends the frame it
// kept, and that is the time it is measured at.
#[test]
fn an_echo_kept_from_a_busy_swap_is_timed_when_it_goes_out() {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    let mut video = Flip::with(3);
    turn(&mut term, &mut view, &mut video, &[b"A"]);
    video.flipping = true;
    hand.at(10);
    term.key_sent();
    hand.at(12);
    turn(&mut term, &mut view, &mut video, &[b"b"]);
    assert_eq!(video.composed, 2, "the echo composed during the flip");
    assert_eq!(echo_ms(&term), (0, None), "the display kept it");
    hand.at(20);
    video.flipping = false;
    view.flipped(&term);
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!(video.sent, 2, "the kept frame went out");
    assert_eq!(echo_ms(&term), (1, Some(10)), "from the key at 10 to 20");
}

// A frame drawn over a kept frame carries the kept frame's echo too, so
// the frame that goes out is timed from the older key.
#[test]
fn a_frame_drawn_over_a_kept_echo_is_timed_from_its_key() {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    let mut video = Flip::with(3);
    turn(&mut term, &mut view, &mut video, &[b"A"]);
    video.flipping = true;
    hand.at(10);
    term.key_sent();
    hand.at(12);
    turn(&mut term, &mut view, &mut video, &[b"b"]);
    assert_eq!(video.composed, 2, "the first echo, kept");
    hand.at(14);
    term.key_sent();
    hand.at(15);
    turn(&mut term, &mut view, &mut video, &[b"c"]);
    assert_eq!(video.composed, 2, "the second echo waits for a buffer");
    hand.at(20);
    video.flipping = false;
    view.flipped(&term);
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!(video.composed, 3, "one frame drawn over the kept one");
    assert_eq!(echo_ms(&term), (1, Some(10)), "from the first key, at 10");
}

// Each display of a head times the echo at its own present: a display
// that presents later measures a longer time, from the same key.
#[test]
fn each_display_times_the_echo_at_its_own_present() {
    let hand = Hand::new();
    let (mut term, mut first) = view_at(&hand);
    let (_, mut second) = view();
    let (mut one, mut two) = (Flip::new(), Flip::new());
    turn(&mut term, &mut first, &mut one, &[b"A"]);
    second.draw(&mut term, &mut two, &DrawState::default(), &Instant::now);
    hand.at(10);
    term.key_sent();
    hand.at(12);
    assert_eq!(term.parse(b"b", &mut |_| {}), 1);
    hand.at(14);
    let clock = Rc::clone(&term.clock);
    first.draw(&mut term, &mut one, &DrawState::default(), &*clock);
    assert_eq!(echo_ms(&term), (1, Some(4)), "the first display at 14");
    hand.at(19);
    second.draw(&mut term, &mut two, &DrawState::default(), &*clock);
    assert_eq!(echo_ms(&term), (2, Some(9)), "the second display at 19");
    // Neither display times the same echo again.
    hand.at(25);
    draw_at(&mut term, &mut first, &mut one, (20, 20));
    draw_at(&mut term, &mut second, &mut two, (20, 20));
    assert_eq!(echo_ms(&term).0, 2, "each echo once on each display");
}

// A display plugged in while vtium runs starts from the keys the term
// has already answered, so its first frame times no echo. A key sent
// long before the display joined would otherwise give a figure as long
// as the time since that key.
#[test]
fn a_display_added_late_times_no_echo_from_an_old_key() {
    let hand = Hand::new();
    let (mut term, mut first) = view_at(&hand);
    let mut one = Flip::new();
    turn(&mut term, &mut first, &mut one, &[b"A"]);
    hand.at(10);
    term.key_sent();
    hand.at(12);
    turn(&mut term, &mut first, &mut one, &[b"b"]);
    assert_eq!(echo_ms(&term), (1, Some(2)), "the echo at 12");
    hand.at(5000);
    let (_, mut second) = view();
    let mut two = Flip::new();
    let clock = Rc::clone(&term.clock);
    second.draw(&mut term, &mut two, &DrawState::default(), &*clock);
    assert_eq!(two.sent, 1, "the new display's first frame went out");
    assert_eq!(echo_ms(&term), (1, Some(2)), "the first frame is no echo");
    // The new display times the next key's echo at its own present.
    hand.at(5010);
    term.key_sent();
    hand.at(5012);
    assert_eq!(term.parse(b"c", &mut |_| {}), 1);
    hand.at(5015);
    second.draw(&mut term, &mut two, &DrawState::default(), &*clock);
    assert_eq!(echo_ms(&term), (2, Some(5)), "from the key at 5010");
}

// The term keeps the send times of only the last eight keys. When the
// program answers a key and eight more keys follow before the next
// frame, the answered key's time is gone. The frame then times no echo
// rather than one from a later key, whose echo the frame does not carry
// and whose figure would be too short. The next frame that carries an
// answer times it from the oldest key kept that the answer covers.
#[test]
fn a_frame_is_timed_only_from_a_key_its_output_answers() {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    let mut video = Flip::new();
    turn(&mut term, &mut view, &mut video, &[b"A"]);
    hand.at(10);
    term.key_sent();
    hand.at(12);
    assert_eq!(term.parse(b"b", &mut |_| {}), 1);
    for ms in 20..28 {
        hand.at(ms);
        term.key_sent();
    }
    hand.at(30);
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!(video.sent, 2, "the answer's frame went out");
    assert_eq!(echo_ms(&term), (0, None), "the answered key is not kept");
    // The program answers the eight keys, and the next frame is timed
    // from the first of them, sent at 20.
    hand.at(32);
    assert_eq!(term.parse(b"c", &mut |_| {}), 1);
    hand.at(35);
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!(echo_ms(&term), (1, Some(15)), "from the key at 20");
}

// ADR-1401 D2: with one buffer, or on a display that says so, as a
// framebuffer does, no short write waits for a flip, whether a key
// caused it or not.
#[test]
fn with_one_buffer_or_a_framebuffer_no_short_write_waits() {
    for framebuffer in [false, true] {
        let n = if framebuffer { 3 } else { 1 };
        let hand = Hand::new();
        let (mut term, mut view) = view_at(&hand);
        let mut video = Flip::with(n);
        video.framebuffer = framebuffer;
        turn(&mut term, &mut view, &mut video, &[b"A"]);
        video.flipping = true;
        hand.at(4);
        turn(&mut term, &mut view, &mut video, &[b"\x1b[1;2Hx"]);
        assert!(!view.wait.for_flip(), "framebuffer {framebuffer}");
        assert_eq!(
            video.composed, 2,
            "framebuffer {framebuffer}: composed at once"
        );
    }
}

/// Offers mode 2026 to `term`'s program, with a hold's timeout of
/// 200 ms, as a head does.
fn offer_sync(term: &mut Term) {
    term.terminal.set_sync_enabled(true);
    term.sync = Sync::new(Duration::from_millis(200), term.terminal.sync_frames());
}

/// [`a_in_flight`], with mode 2026 offered.
fn synced_in_flight(n: usize) -> (Hand, Term, View, Flip) {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    offer_sync(&mut term);
    let mut video = Flip::with(n);
    turn(&mut term, &mut view, &mut video, &[b"A"]);
    assert_eq!((video.composed, video.sent), (1, 1), "{n} buffers: A");
    video.flipping = true;
    (hand, term, view, video)
}

/// A synchronized update of `body`: mode 2026 set, `body`, mode 2026
/// reset.
fn update(body: &[u8]) -> Vec<u8> {
    [b"\x1b[?2026h", body, b"\x1b[?2026l"].concat()
}

/// A synchronized update of a flood's worth of `c`, so that its end is
/// not also a short write.
fn big_update(c: u8) -> Vec<u8> {
    update(&flood(c))
}

// ADR-1401 D2: with two or three buffers, the end of a synchronized
// update that follows a key sent to the program composes at once: with
// three into the free third buffer while the flip is in flight, and
// with two as soon as the display lends a buffer, at the flip's end.
#[test]
fn a_synchronized_update_after_a_key_composes_at_once_during_a_flip() {
    for n in [2, 3] {
        let (hand, mut term, mut view, mut video) = synced_in_flight(n);
        term.key_sent();
        hand.at(4);
        turn(&mut term, &mut view, &mut video, &[&big_update(b'k')]);
        assert!(!view.wait.for_flip(), "{n} buffers: it waits for no flip");
        let composed = if n == 3 { 2 } else { 1 };
        assert_eq!(
            (video.composed, video.sent),
            (composed, 1),
            "{n} buffers: composed at once where a buffer is free"
        );
        hand.at(16);
        video.flipping = false;
        turn(&mut term, &mut view, &mut video, &[]);
        assert_eq!((video.composed, video.sent), (2, 2), "{n} buffers");
        assert!(video.shows((video.back + n - 1) % n, 0), "{n} buffers: k");
    }
}

// ADR-1401 D2: the end of a synchronized update that no key caused
// waits for the flip in flight, as a paced draw does, and composes once
// when the flip ends.
#[test]
fn a_synchronized_update_no_key_caused_waits_for_the_flip() {
    for n in [2, 3] {
        let (hand, mut term, mut view, mut video) = synced_in_flight(n);
        hand.at(4);
        turn(&mut term, &mut view, &mut video, &[&big_update(b'x')]);
        hand.at(8);
        turn(&mut term, &mut view, &mut video, &[]);
        assert_eq!(
            (video.composed, video.sent),
            (1, 1),
            "{n} buffers: nothing composes while the flip is pending"
        );
        assert!(view.wait.for_flip(), "{n} buffers: the update waits");
        hand.at(16);
        video.flipping = false;
        turn(&mut term, &mut view, &mut video, &[]);
        assert_eq!(
            (video.composed, video.sent),
            (2, 2),
            "{n} buffers: one frame when the flip ends"
        );
        assert!(video.shows((video.back + n - 1) % n, 0), "{n} buffers: x");
    }
}

// ADR-1401 D2: the draw a hold owed follows the same rule when the hold
// ends without a frame's end, as when mode 2026 is turned off: after a
// key it composes at once during the flip, and otherwise it waits for
// the flip to end.
#[test]
fn an_owed_draw_composes_at_once_only_after_a_key() {
    for key in [true, false] {
        let (hand, mut term, mut view, mut video) = synced_in_flight(3);
        if key {
            term.key_sent();
        }
        hand.at(4);
        turn(
            &mut term,
            &mut view,
            &mut video,
            &[b"\x1b[?2026h\x1b[1;2Hk"],
        );
        assert!(view.owed, "key {key}: the hold owes a draw");
        assert_eq!(video.composed, 1, "key {key}: nothing composed in the hold");
        term.terminal.set_sync_enabled(false);
        hand.at(8);
        turn(&mut term, &mut view, &mut video, &[]);
        if key {
            assert!(!view.wait.for_flip(), "the owed draw waits for no flip");
            assert_eq!((video.composed, video.sent), (2, 1), "composed at once");
        } else {
            assert!(view.wait.for_flip(), "the owed draw waits for the flip");
            assert_eq!((video.composed, video.sent), (1, 1), "nothing composed");
        }
        hand.at(16);
        video.flipping = false;
        turn(&mut term, &mut view, &mut video, &[]);
        assert_eq!((video.composed, video.sent), (2, 2), "key {key}");
        assert!(video.shows((video.back + 2) % 3, 1), "key {key}: k");
    }
}

// ADR-1401 D2: output inside a hold asks for no draw at once, since
// the hold's end decides, and neither does a draw that every display
// is asked for at once inside the hold, as when a blink timer fires. A
// draw no key caused that met a frame composing keeps waiting as a
// paced draw through a hold that begins meanwhile, so when the hold
// ends during that frame's flip, it waits for the flip, and composes
// the update with it when the flip ends.
#[test]
fn a_hold_does_not_make_a_waiting_draw_compose_at_once() {
    for blink in [false, true] {
        let hand = Hand::new();
        let (mut term, mut view) = view_at(&hand);
        offer_sync(&mut term);
        let mut video = Flip::with(3);
        let key = (PathBuf::new(), ID);
        let clock = hand.clock();
        turn(&mut term, &mut view, &mut video, &[b"A"]);
        // B goes to the render thread.
        hand.at(2);
        assert_eq!(term.parse(b"B", &mut |_| {}), 1);
        assert!(view.draws(&term, &video, false, false, false, clock()));
        let Prepared::Job(job) = view.prepare(
            &key,
            &mut term,
            &mut None,
            &mut video,
            &DrawState::default(),
            None,
            &*clock,
        ) else {
            panic!("B is taken")
        };
        term.coalesce.turn_end();
        term.changed = false;
        // C, no key's answer, meets B composing.
        hand.at(4);
        turn(&mut term, &mut view, &mut video, &[b"\x1b[1;3HC"]);
        assert!(view.pending, "blink {blink}: C waits for B");
        // An update begins, and its content changes the screen.
        hand.at(6);
        turn(
            &mut term,
            &mut view,
            &mut video,
            &[b"\x1b[?2026h\x1b[1;4HD"],
        );
        if blink {
            // The cursor's blink timer fires inside the hold.
            hand.at(7);
            pass(&mut term, &mut view, &mut video, &[], true);
        }
        // B comes back, and its flip is in flight.
        hand.at(8);
        view.present(job.compose(None), &mut term, &mut video, true, &*clock);
        assert_eq!((video.composed, video.sent), (2, 2), "blink {blink}");
        video.flipping = true;
        hand.at(10);
        turn(&mut term, &mut view, &mut video, &[b"\x1b[?2026l"]);
        assert_eq!(
            (video.composed, video.sent),
            (2, 2),
            "blink {blink}: the update's end waits for B's flip"
        );
        assert!(view.wait.for_flip(), "blink {blink}");
        hand.at(16);
        flip_ends(&term, &mut view, &mut video);
        turn(&mut term, &mut view, &mut video, &[]);
        assert_eq!(
            (video.composed, video.sent),
            (3, 3),
            "blink {blink}: C and D at the flip's end"
        );
        let b = (video.back + 2) % 3;
        assert!(
            video.shows(b, 2) && video.shows(b, 3),
            "blink {blink}: C and D"
        );
    }
}

// ADR-1401 D2: with one buffer, or on a display that says no draw waits
// for its flip, as a framebuffer does, the end of a synchronized update
// no key caused composes at once.
#[test]
fn with_one_buffer_or_a_framebuffer_no_synchronized_update_waits() {
    for framebuffer in [false, true] {
        let n = if framebuffer { 3 } else { 1 };
        let hand = Hand::new();
        let (mut term, mut view) = view_at(&hand);
        offer_sync(&mut term);
        let mut video = Flip::with(n);
        video.framebuffer = framebuffer;
        turn(&mut term, &mut view, &mut video, &[b"A"]);
        video.flipping = true;
        hand.at(4);
        turn(&mut term, &mut view, &mut video, &[&big_update(b'x')]);
        assert!(!view.wait.for_flip(), "framebuffer {framebuffer}");
        assert_eq!(
            video.composed, 2,
            "framebuffer {framebuffer}: composed at once"
        );
    }
}

// ADR-1401 D2: an update that waits for the flip is never drawn in part,
// and the next update waits for it. The terminal parses nothing of the
// next update until the flip ends and the finished frame is taken, so
// that frame goes out alone, and the next update shows whole at its own
// end.
#[test]
fn a_synchronized_update_that_waits_is_never_drawn_in_part() {
    let (hand, mut term, mut view, mut video) = synced_in_flight(3);
    hand.at(4);
    turn(&mut term, &mut view, &mut video, &[&update(b"\x1b[1;1Hp")]);
    assert!(view.wait.for_flip(), "p waits for the flip");
    hand.at(8);
    let mut left = b"\x1b[?2026h\x1b[1;2Hq".to_vec();
    loop_turn(&mut term, &mut view, &mut video, &mut left);
    assert_eq!(
        left, b"\x1b[?2026h\x1b[1;2Hq",
        "the next update waits in the pty while p waits"
    );
    hand.at(16);
    video.flipping = false;
    loop_turn(&mut term, &mut view, &mut video, &mut left);
    assert_eq!((video.composed, video.sent), (2, 2), "p at the flip's end");
    let b = (video.back + 2) % 3;
    assert!(video.shows(b, 0) && !video.shows(b, 1), "p alone");
    loop_turn(&mut term, &mut view, &mut video, &mut left);
    assert!(left.is_empty(), "the next update begins");
    assert_eq!(video.composed, 2, "nothing composes while it is open");
    hand.at(20);
    left.extend_from_slice(b"\x1b[1;3Hr\x1b[?2026l");
    loop_turn(&mut term, &mut view, &mut video, &mut left);
    assert_eq!((video.composed, video.sent), (3, 3), "one frame at its end");
    let b = (video.back + 2) % 3;
    assert!(
        (0..3).all(|col| video.shows(b, col)),
        "p, q and r in the frame sent"
    );
}

/// One turn of the loop, as `main` runs it, after the pty's output
/// `left` arrived. The dispatch feeds `left` to the terminal, calling
/// [`Term::parse`] again on what the terminal leaves until it takes
/// nothing, as the pty's channel does, and `left` keeps what stays
/// unparsed. The turn then runs the hold's timer and draws.
fn loop_turn(term: &mut Term, view: &mut View, video: &mut Flip, left: &mut Vec<u8>) {
    let mut taken = 0;
    while taken < left.len() {
        let n = term.parse(&left[taken..], &mut |_| {});
        if n == 0 {
            break;
        }
        taken += n;
    }
    left.drain(..taken);
    let now = (term.clock)();
    if term.sync.deadline().is_some_and(|d| d <= now) {
        let action = term.sync.timer(&mut term.terminal, now, term.unparsed);
        term.act(action);
    }
    pass(term, view, video, &[], false);
}

/// A read of `part` from the pty, and the turns of the loop that follow
/// it at once: the loop waits for nothing while the pty holds output
/// and the terminal takes input. Returns the number of turns.
fn read(
    term: &mut Term,
    view: &mut View,
    video: &mut Flip,
    left: &mut Vec<u8>,
    part: &[u8],
) -> usize {
    left.extend_from_slice(part);
    let mut turns = 0;
    loop {
        loop_turn(term, view, video, left);
        turns += 1;
        assert!(turns < 100, "the loop settles");
        if left.is_empty() || !term.takes_input() {
            return turns;
        }
    }
}

// ADR-1401 D2: a read that holds the end of one synchronized update and
// the start of the next shows the finished frame in the turn the read
// arrives. The terminal parses the next update's start only after that
// turn has drawn the frame.
#[test]
fn a_frame_whose_read_also_starts_the_next_shows_in_that_turn() {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    offer_sync(&mut term);
    let mut video = Flip::new();
    turn(&mut term, &mut view, &mut video, &[b"A"]);
    assert_eq!(video.composed, 1, "A");
    let mut left = b"\x1b[?2026h\x1b[1;2HB\x1b[?2026l\x1b[?2026h\x1b[1;3HC".to_vec();
    hand.at(4);
    loop_turn(&mut term, &mut view, &mut video, &mut left);
    let front = (video.back + 1) % 2;
    assert_eq!(video.composed, 2, "B composes in the read's turn");
    assert!(video.shows(front, 1), "B is shown");
    assert!(!video.shows(front, 2), "C's start is not");
    assert_eq!(left, b"\x1b[?2026h\x1b[1;3HC", "C's start waits in the pty");
    assert!(term.takes_input(), "the frame is drawn, so output goes on");
    loop_turn(&mut term, &mut view, &mut video, &mut left);
    assert!(left.is_empty(), "the next turn parses C's start");
    assert!(term.sync.holding(&term.terminal), "C's hold is in force");
    assert_eq!(video.composed, 2, "nothing composes in C's hold");
}

// ADR-1401 D2: a program that writes frames faster than the loop turns
// shows every frame. Here 60 reads come 10 ms apart, each holding the
// end of one synchronized update and the start of the next, with
// `sync-timeout` at 200 ms, and each frame composes in its read's turn.
#[test]
fn a_stream_of_back_to_back_updates_shows_every_frame() {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    offer_sync(&mut term);
    let mut video = Flip::new();
    // Each frame clears the first row and writes X in one of its four
    // cells, so the frame shown tells which update it is.
    let start = b"\x1b[?2026h\x1b[1;1H\x1b[2K";
    let end = |k: u32| format!("\x1b[1;{}HX\x1b[?2026l", k % 4 + 1).into_bytes();
    let mut left = Vec::new();
    read(&mut term, &mut view, &mut video, &mut left, start);
    let first = video.composed;
    for k in 0..60u32 {
        hand.at(10 * (u64::from(k) + 1));
        let part = [end(k).as_slice(), start].concat();
        read(&mut term, &mut view, &mut video, &mut left, &part);
        assert_eq!(
            video.composed,
            first + k + 1,
            "frame {k} composes in its read's turns"
        );
        let front = (video.back + 1) % 2;
        for col in 0..4 {
            assert_eq!(
                video.shows(front, col),
                col == k % 4,
                "frame {k}, cell {col}"
            );
        }
        assert!(left.is_empty(), "frame {k}: the read is parsed");
        assert!(
            term.sync.holding(&term.terminal),
            "frame {k}: the next hold"
        );
    }
}

// ADR-1401 D2: while a hold is in force, a scroll of the view draws
// nothing, and the frame drawn when the hold ends shows the scroll, so
// the person never sees a half-written update.
#[test]
fn a_scroll_during_a_hold_draws_when_the_hold_ends() {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    term.terminal = Terminal::new(4, 2, 10);
    term.terminal.screen_mut().set_scrollback_max(10);
    offer_sync(&mut term);
    let mut video = Flip::new();
    // A goes to the scrollback; the screen shows B and C.
    turn(&mut term, &mut view, &mut video, &[b"A\r\n B\r\n  C"]);
    let composed = video.composed;
    assert!(!video.shows((video.back + 1) % 2, 0), "B's row first");
    hand.at(4);
    turn(
        &mut term,
        &mut view,
        &mut video,
        &[b"\x1b[?2026h\x1b[2;4HD"],
    );
    // The person scrolls back a line, which asks every display to draw
    // at once.
    hand.at(6);
    term.terminal.screen_mut().scroll_view_up(1);
    pass(&mut term, &mut view, &mut video, &[], true);
    assert_eq!(video.composed, composed, "nothing composes in the hold");
    hand.at(8);
    turn(&mut term, &mut view, &mut video, &[b"\x1b[?2026l"]);
    assert_eq!(video.composed, composed + 1, "one frame at the hold's end");
    assert!(
        video.shows((video.back + 1) % 2, 0),
        "the frame shows the scrollback's A"
    );
}

/// The vertical blanks from a change to the vblank whose flip puts it
/// on screen, with three buffers and a refresh of 16 ms. Frame A goes
/// out at 10 ms, and its flip is in flight until the vblank at 32 ms,
/// as a flip that just missed the vblank at 16 ms is; the flip of each
/// frame sent later ends at the next vblank. A flood of spaces runs
/// every 2 ms from 12 ms, so its pacing deadline, a refresh after A's
/// present began, comes at 26 ms, while A's flip is in flight. At
/// `change` ms, `parts` writes `X` in the grid's second cell.
fn flips_to_screen(change: u64, parts: &[&[u8]]) -> u32 {
    let hand = Hand::new();
    let (mut term, mut view) = view_at(&hand);
    let mut video = Flip::with(3);
    hand.at(10);
    turn(&mut term, &mut view, &mut video, &[b"A"]);
    video.flipping = true;
    let mut vblank = 32;
    let mut flips = 0;
    for ms in 11..200 {
        hand.at(ms);
        let sent = video.sent;
        if ms == vblank {
            vblank += 16;
            if video.flipping {
                video.flipping = false;
                if ms > change {
                    flips += 1;
                    if video.shows((video.back + 2) % 3, 1) {
                        return flips;
                    }
                }
            }
            // The loop's turn at the flip's event.
            turn(&mut term, &mut view, &mut video, &[]);
        } else if ms == change {
            turn(&mut term, &mut view, &mut video, parts);
        } else if ms < change && ms % 2 == 0 {
            turn(&mut term, &mut view, &mut video, &[&flood(b' ')]);
        } else if view.wait.due().is_some_and(|d| d <= hand.0.get()) {
            // The turn at the pacing deadline.
            turn(&mut term, &mut view, &mut video, &[]);
        }
        if video.sent > sent {
            video.flipping = true;
        }
    }
    panic!("the change never reached the screen")
}

// ADR-1401 D2: waiting for the flip costs no latency. A change made
// at 30 ms, while A's flip is in flight, reaches the screen at the
// second vblank after it: the first ends A's flip, and the second ends
// the flip of the frame that carries the change. That holds for a
// paced draw, the flood's, and for a draw at once, a key's echo.
#[test]
fn a_paced_draw_reaches_the_screen_as_soon_as_one_at_once() {
    let mut flood = flood(b' ');
    flood.extend(b"\x1b[1;2HX");
    assert_eq!(flips_to_screen(30, &[&flood]), 2, "paced");
    assert_eq!(flips_to_screen(30, &[b"\x1b[1;2HX"]), 2, "at once");
}

/// A sixel picture of 32 by 12 pixels, its two bands each drawn over
/// 320 times, about 21 KB, cut in parts of 4 KB as tier 3's flood
/// screen sends its pictures. Only its last part, which ends it, can
/// change the screen.
fn sixel_parts() -> Vec<Vec<u8>> {
    let mut pic = b"\x1bP0;1q\"1;1;32;12#1;2;0;60;100#1".to_vec();
    for band in 0..2 {
        if band > 0 {
            pic.push(b'-');
        }
        for _ in 0..320 {
            pic.extend(b"~^".repeat(16));
            pic.push(b'$');
        }
    }
    pic.extend(b"\x1b\\");
    pic.chunks(4096).map(<[u8]>::to_vec).collect()
}

/// `term` offering sixel and kitty pictures on cells of 8 by 16
/// pixels, through the handlers a head installs.
#[cfg(feature = "images")]
fn offer_pictures(term: &mut Term) {
    use vtium_image::{Kitty, Sixel, Switches};
    use vtium_term::ImageString;
    let t = &mut term.terminal;
    t.screen_mut().set_image_limit(1 << 24);
    t.screen_mut().set_image_cell(8, 16).unwrap();
    t.set_image_switches(Switches {
        sixel: true,
        kitty: true,
        iterm2: false,
    });
    t.set_image_handler(ImageString::Sixel, Some(Box::new(Sixel::default())));
    t.set_image_handler(ImageString::Kitty, Some(Box::new(Kitty::default())));
}

/// 8 by 16 pixels of `rgba`, in base64, a kitty picture of one cell.
#[cfg(feature = "images")]
fn kitty_fill(rgba: [u8; 4]) -> String {
    let bytes = rgba.repeat(128);
    let abc = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            out.push(if i <= c.len() {
                char::from(abc[((n >> (18 - 6 * i)) & 63) as usize])
            } else {
                '='
            });
        }
    }
    out
}

/// Output that changes nothing on the screen: a pen change, a title,
/// and the cursor moved to where it already is.
const UNSEEN: &[u8] = b"\x1b[31m\x1b[m\x1b]2;a title\x07\x1b[2;1H";

/// The frames `view`'s render timer counted: those queued, and those
/// that queued nothing.
fn counted(view: &mut View) -> (u32, u32) {
    let timer = view.timer.as_mut().unwrap();
    let r = timer.report(Duration::from_secs(1), 1).unwrap();
    (r.frames, r.skipped)
}

// The child's output that changes nothing on the screen, as a sixel
// picture's parts before its end, composes no frame (vtium/vtium#242):
// a display draws only a screen that changed since its last frame.
#[test]
fn output_that_changes_nothing_on_screen_composes_no_frame() {
    let (mut term, mut view) = view();
    view.timer = Some(RenderTimer::new());
    let mut video = Flip::with(1);
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;1Hp1\x1b[2;1H"]);
    assert_eq!(video.composed, 1, "the caption is drawn");
    let parts = sixel_parts();
    let (body, _end) = parts.split_at(parts.len() - 1);
    assert!(body.len() >= 4, "a picture of several parts");
    for part in body {
        turn(&mut term, &mut view, &mut video, &[part]);
    }
    turn(&mut term, &mut view, &mut video, &[UNSEEN]);
    assert_eq!(video.composed, 1, "no frame for the parts before the end");
    assert_eq!(counted(&mut view), (1, 0));
}

// Output that changes nothing while a flip is in flight leaves no draw
// waiting for the flip's end, so no frame is composed then; output that
// changes the screen meanwhile is drawn once the flip ends. With two
// buffers the display lends none while it flips.
#[test]
fn output_during_a_flip_composes_only_what_changed() {
    let (mut term, mut view) = view();
    view.timer = Some(RenderTimer::new());
    let mut video = Flip::new();
    turn(&mut term, &mut view, &mut video, &[b"A\x1b[2;1H"]);
    assert_eq!(video.composed, 1);
    video.flipping = true;
    for _ in 0..3 {
        turn(&mut term, &mut view, &mut video, &[UNSEEN]);
    }
    video.flipping = false;
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!(video.composed, 1, "nothing changed during the flip");
    video.flipping = true;
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;2HB"]);
    assert!(view.wait.for_flip(), "the draw waits for the flip");
    video.flipping = false;
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!(video.composed, 2, "B is drawn once the flip ends");
    assert!(video.shows(1, 1), "B");
    assert_eq!(counted(&mut view), (2, 0));
}

// With three buffers the display lends the third while the second
// flips, as tier 3's flood screen ran on: output that changes nothing
// composes no frame into it, where each such frame drew what the
// buffer lacked, was refused as busy and counted as skipped.
#[test]
fn output_during_a_flip_draws_nothing_ahead_with_three_buffers() {
    let (mut term, mut view) = view();
    view.timer = Some(RenderTimer::new());
    let mut video = Flip::with(3);
    turn(&mut term, &mut view, &mut video, &[b"A\x1b[2;1H"]);
    video.flipping = true;
    assert!(video.ready_for_frame(ID), "the third buffer is free");
    for _ in 0..3 {
        turn(&mut term, &mut view, &mut video, &[UNSEEN]);
    }
    video.flipping = false;
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!(video.composed, 1, "nothing changed during the flip");
    assert_eq!(counted(&mut view), (1, 0));
}

// vtium/vtium#246: with three buffers a frame drawn while a flip is in
// flight is refused as busy, and the display keeps it. When the flip
// ends that frame goes out as it is, composed once and sent once, and
// counted as a frame, not as a pass that drew nothing.
#[test]
fn a_frame_refused_as_busy_goes_out_after_the_flip_without_composing_again() {
    let (mut term, mut view) = view();
    view.timer = Some(RenderTimer::new());
    let mut video = Flip::with(3);
    turn(&mut term, &mut view, &mut video, &[b"A\x1b[2;1H"]);
    assert_eq!((video.composed, video.sent), (1, 1));
    video.flipping = true;
    // B comes inside a key's window, so it composes ahead during the
    // flip.
    term.key_sent();
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;2HB\x1b[2;1H"]);
    assert_eq!((video.composed, video.sent), (2, 1), "B waits for the flip");
    for _ in 0..3 {
        turn(&mut term, &mut view, &mut video, &[UNSEEN]);
    }
    assert_eq!(
        (video.composed, video.sent),
        (2, 1),
        "nothing new to compose"
    );
    video.flipping = false;
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!((video.composed, video.sent), (2, 2), "B goes out as it is");
    assert!(video.shows(1, 1), "B in the buffer sent");
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!((video.composed, video.sent), (2, 2), "and only once");
    assert_eq!(counted(&mut view), (2, 0));
}

// vtium/vtium#246: a screen that changes while a kept frame waits for
// the flip composes one newer frame once the flip ends, drawn over the
// kept one in the same buffer, and that frame goes out in its place:
// three changes during the wait compose once more, not once each, and
// the kept frame is not sent on its own as well.
#[test]
fn changes_while_a_kept_frame_waits_compose_one_frame_that_carries_it() {
    let (mut term, mut view) = view();
    view.timer = Some(RenderTimer::new());
    let mut video = Flip::with(3);
    turn(&mut term, &mut view, &mut video, &[b"A\x1b[2;1H"]);
    video.flipping = true;
    // B, C, D and E come inside a key's window, so each draws at once,
    // and B composes ahead during the flip.
    term.key_sent();
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;2HB"]);
    assert_eq!((video.composed, video.sent), (2, 1));
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;3HC"]);
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;4HD"]);
    turn(&mut term, &mut view, &mut video, &[b"\x1b[2;1HE"]);
    assert_eq!((video.composed, video.sent), (2, 1), "the kept frame waits");
    assert!(view.pending, "a newer frame waits for the flip");
    video.flipping = false;
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!((video.composed, video.sent), (3, 2), "one frame, sent once");
    assert!((1..4).all(|col| video.shows(1, col)), "B, C and D");
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!((video.composed, video.sent), (3, 2));
    // B's cost is counted with the frame drawn over it.
    assert_eq!(counted(&mut view), (2, 0));
}

// vtium/vtium#246: a frame kept from a busy swap shows the screen the
// view showed. When the view loses its picture before the flip ends, as
// at a switch to another screen, the kept frame is not sent: the next
// frame is drawn whole over it, and the kept frame counts as a pass that
// presented nothing.
#[test]
fn a_view_that_loses_its_picture_drops_the_kept_frame() {
    let (mut term, mut view) = view();
    view.timer = Some(RenderTimer::new());
    let mut video = Flip::with(3);
    turn(&mut term, &mut view, &mut video, &[b"A\x1b[2;1H"]);
    video.flipping = true;
    // B comes inside a key's window, so it composes ahead during the
    // flip.
    term.key_sent();
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;2HB\x1b[2;1H"]);
    assert_eq!((video.composed, video.sent), (2, 1));
    view.show_another();
    assert!(view.send_kept(&mut term, &mut video) == Presented::default());
    video.flipping = false;
    assert!(
        view.send_kept(&mut term, &mut video) == Presented::default(),
        "not sent"
    );
    assert_eq!(video.sent, 1);
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!(
        (video.composed, video.sent),
        (3, 2),
        "drawn whole, sent once"
    );
    assert_eq!(counted(&mut view), (2, 1));
    // The loop marks the view lost itself after a mode change, a
    // wake-up or the VT's return: the whole frame drops the kept one.
    video.flipping = true;
    term.key_sent();
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;3HC\x1b[2;1H"]);
    assert_eq!((video.composed, video.sent), (4, 2));
    view.lost = true;
    video.flipping = false;
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!((video.composed, video.sent), (5, 3));
    assert_eq!(counted(&mut view), (1, 1));
}

// A display whose commit sends nothing while it still holds the kept
// frame does not lose that frame: the view draws again, and the swap
// of that draw sends what the display holds.
#[test]
fn a_kept_frame_the_commit_does_not_send_is_drawn_again() {
    let (mut term, mut view) = view();
    let mut video = Flip::with(3);
    video.no_commit = true;
    turn(&mut term, &mut view, &mut video, &[b"A\x1b[2;1H"]);
    video.flipping = true;
    // B comes inside a key's window, so it composes ahead during the
    // flip.
    term.key_sent();
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;2HB\x1b[2;1H"]);
    video.flipping = false;
    turn(&mut term, &mut view, &mut video, &[]);
    assert!(view.pending, "a draw waits");
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!(video.sent, 2, "B reaches the screen");
    assert!(video.shows(1, 1), "B");
}

// A commit refused as busy after the flip ended, as one that waits for
// the next vblank, keeps the frame: it goes out at the next try, and
// nothing composes it again.
#[test]
fn a_kept_frame_whose_commit_is_refused_as_busy_goes_out_at_the_next_try() {
    let (mut term, mut view) = view();
    view.timer = Some(RenderTimer::new());
    let mut video = Flip::with(3);
    turn(&mut term, &mut view, &mut video, &[b"A\x1b[2;1H"]);
    video.flipping = true;
    // B comes inside a key's window, so it composes ahead during the
    // flip.
    term.key_sent();
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;2HB\x1b[2;1H"]);
    video.flipping = false;
    video.busy_once = true;
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!((video.composed, video.sent), (2, 1), "refused as busy");
    turn(&mut term, &mut view, &mut video, &[]);
    assert_eq!((video.composed, video.sent), (2, 2), "sent at the next try");
    assert_eq!(counted(&mut view), (2, 0));
}

// On the render thread's path, a pass that composes nothing while a
// newer frame is composing leaves the kept frame alone: the newer frame
// is drawn over it and carries it, and the timer counts one frame.
#[test]
fn a_kept_frame_waits_while_a_newer_frame_is_composing() {
    let (mut term, mut view) = view();
    view.timer = Some(RenderTimer::new());
    let mut video = Flip::with(3);
    turn(&mut term, &mut view, &mut video, &[b"A\x1b[2;1H"]);
    video.flipping = true;
    // B comes inside a key's window, so it composes ahead during the
    // flip.
    term.key_sent();
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;2HB\x1b[2;1H"]);
    video.flipping = false;
    let c = b"\x1b[1;3HC\x1b[2;1H";
    assert_eq!(term.parse(c, &mut |_| {}), c.len());
    let key = (PathBuf::new(), ID);
    let mut snapshot = None;
    let state = DrawState::default();
    let clock = &Instant::now;
    let Prepared::Job(job) = view.prepare(
        &key,
        &mut term,
        &mut snapshot,
        &mut video,
        &state,
        None,
        clock,
    ) else {
        panic!("a job for the render thread");
    };
    assert!(view.away());
    let sent = view.send_kept(&mut term, &mut video);
    assert_eq!((sent.queued, video.sent), (false, 1), "nothing sent");
    let shown = view.present(job.compose(None), &mut term, &mut video, true, clock);
    assert!(shown.queued);
    assert_eq!((video.composed, video.sent), (3, 2));
    assert_eq!(
        counted(&mut view),
        (2, 0),
        "B with the frame that carries it"
    );
}

// With sixel offered, the parts of a picture before its end compose
// no frame, and the part that ends it composes exactly one, which
// shows the picture.
#[cfg(feature = "images")]
#[test]
fn a_sixel_picture_composes_one_frame_at_its_end() {
    let (mut term, mut view) = view();
    offer_pictures(&mut term);
    view.timer = Some(RenderTimer::new());
    let mut video = Flip::with(1);
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;1Hp1\x1b[2;1H"]);
    let parts = sixel_parts();
    let (end, body) = parts.split_last().unwrap();
    assert!(body.len() >= 4, "a picture of several parts");
    for part in body {
        turn(&mut term, &mut view, &mut video, &[part]);
    }
    assert_eq!(video.composed, 1, "no frame for the parts before the end");
    turn(&mut term, &mut view, &mut video, &[end]);
    assert_eq!(term.terminal.screen().placements().len(), 1, "placed");
    assert_eq!(video.composed, 2, "one frame for the end");
    assert_eq!(counted(&mut view), (2, 0));
}

// A kitty edit to the frame a placed picture shows marks the cells under
// the picture's placements, so one turn of the loop after it draws the
// new pixels.
#[cfg(feature = "images")]
#[test]
fn an_edit_to_the_frame_a_picture_shows_is_drawn() {
    let (mut term, mut view) = view();
    offer_pictures(&mut term);
    let mut video = Plane::new(false);
    let color = |video: &Plane| video.pixel(5, 8) & 0xff_ff_ff;
    let place = format!(
        "\x1b[?25l\x1b_Ga=T,f=32,s=8,v=16,i=1,q=2;{}\x1b\\",
        kitty_fill([255, 0, 0, 255])
    );
    turn(&mut term, &mut view, &mut video, &[place.as_bytes()]);
    assert_eq!(color(&video), 0xff_00_00, "placed red");
    let edit = format!(
        "\x1b_Ga=f,i=1,r=1,f=32,s=8,v=16,q=2;{}\x1b\\",
        kitty_fill([0, 255, 0, 255])
    );
    turn(&mut term, &mut view, &mut video, &[edit.as_bytes()]);
    assert_eq!(color(&video), 0x00_ff_00, "the edit is drawn");
}

// A relative placement whose parent is a virtual placement has no box
// of its own: it draws where its parent's placeholder cell puts it, two
// cells right of it. Placing it, editing the frame it shows and
// deleting it each draw the screen again (ADR-1100, D13).
#[cfg(feature = "images")]
#[test]
fn a_virtual_parents_child_is_drawn_when_placed_edited_and_deleted() {
    let (mut term, mut view) = view();
    offer_pictures(&mut term);
    let mut video = Plane::new(false);
    // the middle of cell 2 of the first row
    let color = |video: &Plane| video.pixel(2 + 2 * 8 + 3, 8) & 0xff_ff_ff;
    let parent = format!(
        "\x1b[?25l\x1b_Ga=t,f=32,s=8,v=16,i=42,q=2;{}\x1b\\\
         \x1b_Ga=p,U=1,i=42,p=5,c=1,r=1,q=2\x1b\\\
         \x1b[1;1H\x1b[38;5;42m\x1b[58;5;5m\u{10EEEE}\u{0305}\u{0305}\x1b[m",
        kitty_fill([255, 0, 0, 255])
    );
    turn(&mut term, &mut view, &mut video, &[parent.as_bytes()]);
    let empty = color(&video);
    let child = format!(
        "\x1b_Ga=t,f=32,s=8,v=16,i=43,q=2;{}\x1b\\",
        kitty_fill([0, 255, 0, 255])
    );
    turn(&mut term, &mut view, &mut video, &[child.as_bytes()]);
    assert_eq!(color(&video), empty, "transmitted, not placed");
    let place = b"\x1b_Ga=p,i=43,p=1,P=42,Q=5,H=2,q=2\x1b\\";
    turn(&mut term, &mut view, &mut video, &[place]);
    assert_eq!(color(&video), 0x00_ff_00, "the child is drawn");
    let edit = format!(
        "\x1b_Ga=f,i=43,r=1,f=32,s=8,v=16,q=2;{}\x1b\\",
        kitty_fill([0, 0, 255, 255])
    );
    turn(&mut term, &mut view, &mut video, &[edit.as_bytes()]);
    assert_eq!(color(&video), 0x00_00_ff, "the edit is drawn");
    let delete = b"\x1b_Ga=d,d=i,i=43,q=2\x1b\\";
    turn(&mut term, &mut view, &mut video, &[delete]);
    assert_eq!(color(&video), empty, "the delete is drawn");
}

// A kitty transmission with no placement, `a=t`, changes nothing on the
// screen, so it composes no frame.
#[cfg(feature = "images")]
#[test]
fn a_transmission_alone_composes_no_frame() {
    let (mut term, mut view) = view();
    offer_pictures(&mut term);
    view.timer = Some(RenderTimer::new());
    let mut video = Flip::with(1);
    turn(&mut term, &mut view, &mut video, &[b"\x1b[1;1Hp1\x1b[2;1H"]);
    assert_eq!(video.composed, 1);
    let send = format!(
        "\x1b_Ga=t,f=32,s=8,v=16,i=1,q=2;{}\x1b\\",
        kitty_fill([255, 0, 0, 255])
    );
    turn(&mut term, &mut view, &mut video, &[send.as_bytes()]);
    assert_eq!(term.terminal.screen().images().image_count(), 1, "stored");
    assert_eq!(video.composed, 1, "no frame for the transmission");
    assert_eq!(counted(&mut view), (1, 0));
}

// OSC 22 changes the pointer's shape and no cell: the screen changed,
// and the next draw hands the shape's picture to the cursor plane. A
// set of the shape it already has changes nothing.
// covers: window.pointer-shape
#[test]
fn a_pointer_shape_changes_the_screen_and_goes_to_the_plane() {
    let (mut term, mut view) = view();
    let mut video = Plane::new(true);
    draw(&mut term, &mut view, &mut video, Some((5, 6)));
    let arrow = view.arrow().clone();
    term.changed = false;
    term.parse(b"\x1b]22;pointer\x1b\\", &mut |_| {});
    assert!(term.changed, "a new shape changes the screen");
    draw(&mut term, &mut view, &mut video, Some((5, 6)));
    assert_ne!(view.arrow(), &arrow);
    assert_eq!(video.arrow.as_ref(), Some(view.arrow()));
    term.changed = false;
    term.parse(b"\x1b]22;=hand2\x1b\\", &mut |_| {});
    assert!(!term.changed, "the same shape again changes nothing");
    term.parse(b"\x1b]22;\x1b\\", &mut |_| {});
    assert!(term.changed, "the default shape again");
    draw(&mut term, &mut view, &mut video, Some((5, 6)));
    assert_eq!(view.arrow(), &arrow);
    assert_eq!(video.arrow.as_ref(), Some(&arrow));
}

// What output changes of a frame beyond its cells is the cursor: its
// place, DECTCEM and DECSCUSR each change the screen, while a pen
// change, a title and a cursor moved where it is change nothing. A
// palette change, OSC 12's cursor color among them, marks every cell.
#[test]
fn the_cursor_alone_changes_the_screen() {
    let (mut term, _) = view();
    for (output, changed) in [
        (&b"\x1b[2;2H"[..], true),
        (b"\x1b[?25l", true),
        (b"\x1b[?25h", true),
        (b"\x1b[5 q", true),
        (b"\x1b]12;#ff0000\x07", true),
        (b"x", true),
        (b"\x1b[1;1H\x1b[2;1H", false),
        (UNSEEN, false),
    ] {
        term.changed = false;
        term.parse(b"\x1b[2;1H", &mut |_| {});
        term.changed = false;
        term.parse(output, &mut |_| {});
        assert_eq!(
            term.changed,
            changed,
            "{:?}",
            String::from_utf8_lossy(output)
        );
    }
}
