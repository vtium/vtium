//! The session side of the screen's codec: what a session process writes
//! into its screen file for each frame, and the frame message that names
//! it.
//!
//! An [`Encoder`] holds one screen file, laid out for the terminal's grid.
//! At each frame it writes the rows of the screen that changed since its
//! last frame, each taken apart into vtium-term's line parts, with its
//! order and its selected columns. It writes the palette when the palette
//! changed, and every frame's placements, the rows of history above the
//! screen that the compositor asked for and the labels of link hints. It
//! gives back the [`Frame`] that names what it wrote, for the session
//! process to send. The compositor's mirror, `head::mirror`, reads the
//! same parts back.
//!
//! The encoder counts the terminal's changes from its own checkpoint of
//! the screen's damage, as each display counts its own, so a frame names
//! exactly the rows that changed since the frame before. A new encoder
//! names every row.
//!
//! The encoder keeps the record it wrote for each row of the screen. A row
//! whose line only moved since the last frame, as a scroll moves every
//! line, is written again from the record kept for that line, with no
//! second conversion. The moves that the screen's damage records, of the
//! whole screen and of a range of its rows, say where each line went, and
//! which rows still changed once the lines moved. The frame carries both
//! to the compositor, the moves in the screen file's table of moves and
//! the rows as one span at its head, so the compositor's displays read a
//! scroll as a scroll. Where the record cannot say where the lines went,
//! the frame names no move, and every row it sends as changed.
//!
//! References:
//! - ADR-1400 D4, "The third slice's design": the screen's memory file, written with the changed rows, and one fixed-size message for each frame.
//! - ADR-1400 D4, the note of 2026-12-02 on a row, the palette and the placements: each row keeps vtium-term's layout of a line, and the code on each side converts between the two.
//! - ADR-1400 D4, the note of 2026-12-03 on the scroll record: each frame names its moves and the rows that changed in place.

use std::io;
use std::os::fd::{AsFd, BorrowedFd};

use vtium_session_protocol as protocol;
use vtium_term::{
    Age, Attrs, Color, Content, LineId, LineParts, LineSize, Script, Style, Terminal,
    UnderlineStyle, Width,
};

use super::words;
pub use protocol::{Frame, Layout};

/// vtium-term's ten attribute flags, in the order of the bits of a
/// style's `attrs` that the screen file holds them in.
pub(crate) const FLAGS: [Attrs; 10] = [
    Attrs::BOLD,
    Attrs::DIM,
    Attrs::ITALIC,
    Attrs::BLINK,
    Attrs::RAPID_BLINK,
    Attrs::INVERSE,
    Attrs::CONCEAL,
    Attrs::STRIKE,
    Attrs::OVERLINE,
    Attrs::PROTECTED,
];

/// The underline styles, by the number bits 10 to 12 of a style's
/// `attrs` hold.
pub(crate) const UNDERLINES: [UnderlineStyle; 6] = [
    UnderlineStyle::None,
    UnderlineStyle::Single,
    UnderlineStyle::Double,
    UnderlineStyle::Curly,
    UnderlineStyle::Dotted,
    UnderlineStyle::Dashed,
];

/// The scripts, by the number bits 13 and 14 of a style's `attrs` hold.
pub(crate) const SCRIPTS: [Script; 3] = [Script::Baseline, Script::Super, Script::Sub];

/// The bit of a style's `attrs` that the underline style starts at.
pub(crate) const UNDERLINE_SHIFT: u16 = 10;

/// The bit of a style's `attrs` that the script starts at.
pub(crate) const SCRIPT_SHIFT: u16 = 13;

/// One session's screen file and what its frames have written into it.
pub struct Encoder {
    writer: protocol::ScreenWriter,
    /// The screen's damage at the last frame: the rows marked after it
    /// changed since.
    since: Age,
    /// The palette the file holds, once a frame wrote it.
    palette: Option<protocol::Palette>,
    /// The rows of history above the screen that the compositor asks each
    /// frame to hold.
    #[cfg(feature = "scroll-pan")]
    above: usize,
    /// The row each line is converted into before it is written, kept
    /// from row to row for the room its tables have.
    row: protocol::Row,
    /// The record written for each row of the screen at the last frame.
    held: Vec<Held>,
    /// How many lines the encoder converted into rows, for the tests.
    #[cfg(test)]
    pub(crate) converted: usize,
}

/// The flags of a frame that a program can change with no cell changed:
/// the pointer's shape, the pointer events it asked for, whether Shift
/// reaches its mouse reports, the alternate screen, reverse video, the
/// cursor's blink interval and DECSCLM. A session process sends a frame when any of
/// them changed since the last frame, so a program that turns mouse
/// tracking on, and draws nothing, still gets the clicks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub pointer: protocol::PointerShape,
    pub tracking: protocol::MouseTracking,
    pub captures_shift: bool,
    pub alternate: bool,
    pub reverse: bool,
    /// The interval the program set with `CSI 16 ; n ]`, in milliseconds,
    /// which vtium-term keeps within 50 to 65535.
    pub cursor_blink_ms: Option<u16>,
    /// DECSCLM is set, so the compositor slides the console's scrolls;
    /// never in a build without smooth scrolling.
    pub smooth_scroll: bool,
}

impl Flags {
    /// The flags `terminal` holds now.
    pub fn of(terminal: &Terminal) -> Flags {
        let screen = terminal.screen();
        Flags {
            pointer: pointer_to(terminal.pointer_shape()),
            tracking: tracking_to(terminal.mouse_tracking()),
            captures_shift: terminal.mouse_captures_shift(),
            alternate: screen.alternate(),
            reverse: screen.reverse_video(),
            cursor_blink_ms: terminal
                .cursor_blink_ms()
                .and_then(|ms| u16::try_from(ms).ok()),
            #[cfg(feature = "smooth-scroll")]
            smooth_scroll: terminal.smooth_scroll(),
            #[cfg(not(feature = "smooth-scroll"))]
            smooth_scroll: false,
        }
    }
}

/// The record a frame wrote for one row of the screen, and what it was
/// written from.
#[derive(Default)]
struct Held {
    /// The line it holds, or `None` when the record is not one to write
    /// again.
    line: Option<LineId>,
    selection: std::ops::Range<usize>,
    record: Vec<u8>,
}

/// Why a frame does not fit the screen file: the protocol's bound that
/// the terminal's frame passes, which a terminal within vtium-term's own
/// bounds never does.
fn unfit(what: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        words::frames_does_fit_screen(what),
    )
}

fn n16(n: usize, what: &str) -> io::Result<u16> {
    u16::try_from(n).map_err(|_| unfit(what))
}

impl Encoder {
    /// A new screen file for `layout`, and an encoder whose first frame
    /// names every row.
    pub fn new(layout: Layout) -> io::Result<Encoder> {
        Ok(Encoder {
            writer: protocol::ScreenWriter::new(layout)?,
            since: Age::NEVER,
            palette: None,
            #[cfg(feature = "scroll-pan")]
            above: 0,
            row: protocol::Row::default(),
            held: (0..layout.rows).map(|_| Held::default()).collect(),
            #[cfg(test)]
            converted: 0,
        })
    }

    /// The grid the screen file is laid out for.
    pub fn layout(&self) -> Layout {
        self.writer.layout()
    }

    /// The rows of history above the screen that each frame holds from
    /// now on, where they exist, as the compositor's `Reach` asks.
    #[cfg(feature = "scroll-pan")]
    pub fn reach(&mut self, above: usize) {
        self.above = above;
    }

    /// Writes `terminal`'s frame into the screen file: the rows that
    /// changed since the last frame, the palette when it changed, the
    /// placements, the rows above the screen and the labels of link
    /// hints. The message carries the terminal's [`Flags`] too. Gives the
    /// frame message that names them, whose `answered` the session sets.
    ///
    /// With images, the session's animation `clock` learns the images the
    /// frame places, as a display's snapshot tells it in a vtium that runs
    /// as one process, and each animated picture shows the frame the clock
    /// chose. `picture` names the id of the picture each placement shows,
    /// as the session's table of pictures holds it.
    ///
    /// Refuses a terminal whose grid is not the file's, and writes nothing
    /// then: the session makes a new screen file for each grid.
    ///
    /// References:
    /// - ADR-1102 D3: the clock plays the images the last snapshot listed.
    /// - ADR-1400 D4, "One process for each session": the session process runs its console's terminal, and with it the terminal's timers.
    pub fn write(
        &mut self,
        terminal: &mut Terminal,
        #[cfg(feature = "images")] clock: Option<&mut crate::animation::AnimationClock>,
        #[cfg(feature = "images")] picture: &mut dyn FnMut(&vtium_image::FramePlacement) -> u32,
    ) -> io::Result<Frame> {
        let layout = self.writer.layout();
        let (cols, rows) = {
            let s = terminal.screen();
            (s.cols(), s.rows())
        };
        if (cols, rows) != (usize::from(layout.cols), usize::from(layout.rows)) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                words::TERMINALS_GRID_SCREEN_FILES,
            ));
        }
        #[cfg(feature = "scroll-pan")]
        let reach = vtium_term::Reach {
            above: self.above,
            ..vtium_term::Reach::default()
        };
        #[cfg(feature = "scroll-pan")]
        terminal.screen_mut().set_reach(reach);
        let flags = Flags::of(terminal);
        let palette = terminal.palette().clone();
        let screen = terminal.screen();
        #[cfg(not(feature = "scroll-pan"))]
        let frame = screen.frame(&palette, self.since);
        #[cfg(feature = "scroll-pan")]
        let frame = match self.above {
            0 => screen.frame(&palette, self.since),
            _ => screen.frame_reaching(&palette, self.since, reach),
        };
        // the rows that changed, as one span: every row at the first frame
        let changed = |r: usize| self.since == Age::NEVER || frame.row_changed(r);
        let first = (0..rows).find(|&r| changed(r)).unwrap_or(rows);
        let end = (first..rows)
            .rfind(|&r| changed(r))
            .map_or(first, |r| r.saturating_add(1));
        #[cfg(feature = "bidi")]
        let orders = frame.order().to_parts();
        // the moves since the last frame, which cross so that the
        // compositor's displays read a scroll as a scroll, and the rows
        // that still changed once the lines moved; a record that cannot
        // say where the lines went crosses as no move, and every row sent
        // changed in place
        let moves: Option<Vec<vtium_term::Move>> = frame.moves().map(Iterator::collect);
        let crossing = moves.as_deref().and_then(moves_to);
        let in_place = match crossing {
            Some(_) => {
                let still = |r: usize| frame.row_changed_after_moves(r);
                let from = (first..end).find(|&r| still(r)).unwrap_or(first);
                let to = (from..end)
                    .rfind(|&r| still(r))
                    .map_or(from, |r| r.saturating_add(1));
                from..to
            }
            None => first..end,
        };
        // each kept record goes with its line to the row the line moved to
        follow(&mut self.held, moves.as_deref());
        let row = &mut self.row;
        for (r, held) in self.held.iter_mut().enumerate().take(end).skip(first) {
            let line = frame.line(r).ok_or_else(|| unfit("row"))?;
            #[cfg(feature = "bidi")]
            let order = orders.get(r).and_then(Option::as_ref).map(order_to);
            #[cfg(not(feature = "bidi"))]
            let order: Option<io::Result<protocol::RowOrder>> = None;
            let order = order.transpose()?;
            let selection = frame.selection().get(r).cloned().unwrap_or(0..0);
            // a line that only moved, with the same selection, writes the
            // record kept for it; a row drawn in another order is written
            // whole, since its order names the rows of its paragraph
            let kept = held.line == Some(line.id())
                && held.selection == selection
                && order.is_none()
                && !frame.row_changed_after_moves(r);
            if !kept {
                held.line = order.is_none().then(|| line.id());
                held.selection = selection.clone();
                row_to(row, &line.to_parts(), order, selection)?;
                #[cfg(test)]
                {
                    self.converted = self.converted.saturating_add(1);
                }
                held.record.clear();
                if !row.encode_into(&mut held.record) {
                    held.line = None;
                    return Err(unfit("row"));
                }
            }
        }
        let records: Vec<&[u8]> = self
            .held
            .get(first..end)
            .unwrap_or_default()
            .iter()
            .map(|h| h.record.as_slice())
            .collect();
        let bytes = self.writer.write_records(n16(first, "row")?, &records)?;
        // the rows above the screen, all of them, since vtium-term keeps
        // no change ages for them
        #[cfg(feature = "scroll-pan")]
        let (above, above_bytes) = {
            let lines = frame.lines_above();
            let selection = frame.selection_beyond().0;
            #[cfg(feature = "bidi")]
            let orders = frame.order_beyond().0.to_parts();
            let row = &mut self.row;
            let mut span = self.writer.span_above(0);
            for (i, line) in lines.iter().enumerate() {
                #[cfg(feature = "bidi")]
                let order = orders.get(i).and_then(Option::as_ref).map(order_to);
                #[cfg(not(feature = "bidi"))]
                let order: Option<io::Result<protocol::RowOrder>> = None;
                let order = order.transpose()?;
                let selected = selection.get(i).cloned().unwrap_or(0..0);
                row_to(row, &line.to_parts(), order, selected)?;
                span.push(row)?;
            }
            (n16(lines.len(), words::ROWS_ABOVE)?, span.finish()?)
        };
        #[cfg(not(feature = "scroll-pan"))]
        let (above, above_bytes) = (0, 0);
        #[cfg(feature = "images")]
        let (placements, above_placements) = {
            let mut shown = frame.placements().to_vec();
            #[cfg(feature = "scroll-pan")]
            let mut beyond = frame.placements_beyond().to_vec();
            #[cfg(not(feature = "scroll-pan"))]
            let mut beyond = Vec::new();
            if let Some(clock) = clock {
                super::present::show_animated(clock, &mut shown, &mut beyond, screen.images());
            }
            let mut to = |p: &vtium_image::FramePlacement| placement_to(p, picture(p));
            let written: Vec<_> = shown.iter().map(&mut to).collect::<io::Result<_>>()?;
            let placements = self.writer.write_placements(&written)?;
            #[cfg(feature = "scroll-pan")]
            let above_placements = {
                let written: Vec<_> = beyond.iter().map(&mut to).collect::<io::Result<_>>()?;
                self.writer.write_placements_above(&written)?
            };
            #[cfg(not(feature = "scroll-pan"))]
            let above_placements = 0;
            (placements, above_placements)
        };
        #[cfg(not(feature = "images"))]
        let (placements, above_placements) = (0, 0);
        let hints: Vec<protocol::Hint> = frame
            .link_hints()
            .iter()
            .map(hint_to)
            .collect::<io::Result<_>>()?;
        let hints = self.writer.write_hints(&hints)?;
        let moved = self.writer.write_moves(&protocol::MoveTable {
            in_place: n16(in_place.start, "row")?..n16(in_place.end, "row")?,
            moves: crossing.unwrap_or_default(),
        })?;
        let wire_palette = palette_to(&palette);
        let palette_changed = self.palette != Some(wire_palette);
        if palette_changed {
            self.writer.write_palette(&wire_palette)?;
        }
        let message = Frame {
            first: n16(first, "row")?,
            end: n16(end, "row")?,
            cursor: cursor_to(frame.cursor(), rows)?,
            reverse: flags.reverse,
            palette: palette_changed,
            placements,
            hovered: frame
                .hovered()
                .map(|l| {
                    n16(
                        usize::try_from(l.get()).unwrap_or(usize::MAX),
                        words::HOVERED_LINK,
                    )
                })
                .transpose()?,
            pointer: flags.pointer,
            tracking: flags.tracking,
            captures_shift: flags.captures_shift,
            alternate: flags.alternate,
            answered: 0,
            above,
            above_first: 0,
            above_end: above,
            above_placements,
            hints,
            bytes,
            above_bytes,
            cursor_blink_ms: flags.cursor_blink_ms,
            smooth_scroll: flags.smooth_scroll,
            moves: moved,
            ended: false,
        };
        drop(frame);
        self.palette = Some(wire_palette);
        self.since = terminal.screen_mut().checkpoint();
        Ok(message)
    }
}

/// The moves of rows as the frame names them, or `None` when there are
/// more than the screen file's table holds.
fn moves_to(moves: &[vtium_term::Move]) -> Option<Vec<protocol::Move>> {
    if moves.len() > usize::from(protocol::MOVES_MAX) {
        return None;
    }
    moves
        .iter()
        .map(|m| {
            Some(protocol::Move {
                top: u16::try_from(m.top).ok()?,
                bottom: u16::try_from(m.bottom).ok()?,
                rows: u16::try_from(m.n.unsigned_abs()).ok()?,
                up: m.n > 0,
                counted: m.counted,
            })
        })
        .collect()
}

/// Moves each kept record in `held` with its line, by each of `moves` in
/// turn, the moves of rows since the last frame: a move of `n` rows up
/// inside a range makes the record of row `r + n` row `r`'s, and one down
/// counts `n` negative. A row that a move brought in new keeps no record,
/// and nor does any row when the record of moves cannot say where the
/// lines went.
fn follow(held: &mut [Held], moves: Option<&[vtium_term::Move]>) {
    let forget = |held: &mut [Held]| {
        for h in held {
            h.line = None;
        }
    };
    let Some(moves) = moves else {
        forget(held);
        return;
    };
    for m in moves {
        let Some(range) = held.get_mut(m.rows()) else {
            forget(held);
            return;
        };
        let (height, by) = (range.len(), m.n.unsigned_abs());
        let new = match m.n {
            _ if by >= height => 0..height,
            n if n > 0 => {
                range.rotate_left(by);
                height.saturating_sub(by)..height
            }
            _ => {
                range.rotate_right(by);
                0..by
            }
        };
        forget(range.get_mut(new).unwrap_or_default());
    }
}

impl AsFd for Encoder {
    /// The screen file, to send with `FromSession::Screen`.
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.writer.as_fd()
    }
}

fn rgb_to(c: vtium_term::Rgb) -> protocol::Rgb {
    protocol::Rgb {
        r: c.r,
        g: c.g,
        b: c.b,
    }
}

fn color_to(c: Color) -> protocol::Color {
    match c {
        Color::Default => protocol::Color::Default,
        Color::Indexed(i) => protocol::Color::Indexed(i),
        Color::Rgb(c) => protocol::Color::Rgb(rgb_to(c)),
    }
}

/// The number of `item` in `table`, which holds every value of its type.
fn position<T: PartialEq>(table: &[T], item: &T) -> u16 {
    let at = table.iter().position(|t| t == item).unwrap_or(0);
    u16::try_from(at).unwrap_or(0)
}

fn style_to(s: &Style) -> protocol::Style {
    let flags = FLAGS
        .iter()
        .zip(0u16..)
        .filter(|(f, _)| s.attrs.contains(**f))
        .fold(0u16, |bits, (_, i)| bits | 1 << i);
    let underline = position(&UNDERLINES, &s.attrs.underline());
    let script = position(&SCRIPTS, &s.attrs.script());
    protocol::Style {
        fg: color_to(s.fg),
        bg: color_to(s.bg),
        underline: color_to(s.underline_color),
        attrs: flags | underline << UNDERLINE_SHIFT | script << SCRIPT_SHIFT,
    }
}

fn cell_to(c: vtium_term::Cell) -> protocol::Cell {
    protocol::Cell {
        content: match c.content() {
            Content::Empty => protocol::Content::Empty,
            Content::Char(ch) => protocol::Content::Char(ch),
            Content::Cluster(o) => protocol::Content::Cluster(o.get()),
        },
        width: match c.width() {
            Width::Narrow => protocol::Width::Narrow,
            Width::Wide => protocol::Width::Wide,
            Width::WideTail => protocol::Width::WideTail,
            Width::Pad => protocol::Width::Pad,
        },
        style: c.style().get(),
        link: c.link().get(),
        run: c.in_run(),
    }
}

fn run_to(r: vtium_term::SizedRun) -> io::Result<protocol::SizedRun> {
    let s = r.size();
    let n8 = |n: usize| u8::try_from(n).map_err(|_| unfit(words::SIZED_RUN));
    Ok(protocol::SizedRun {
        col: n16(r.col(), words::SIZED_RUN)?,
        cols: n8(r.cols())?,
        row: n8(r.row())?,
        scale: s.scale,
        width: s.width,
        numerator: s.numerator,
        denominator: s.denominator,
        vertical: s.vertical,
        horizontal: s.horizontal,
    })
}

#[cfg(feature = "bidi")]
fn order_to(o: &vtium_term::RowOrderParts) -> io::Result<protocol::RowOrder> {
    let marks = o
        .marks
        .iter()
        .map(|m| {
            let mut bits = 0;
            if m.rtl {
                bits |= protocol::RowOrder::RTL;
            }
            if m.joins.before {
                bits |= protocol::RowOrder::JOINS_BEFORE;
            }
            if m.joins.after {
                bits |= protocol::RowOrder::JOINS_AFTER;
            }
            bits
        })
        .collect();
    Ok(protocol::RowOrder {
        visual: o.visual.clone(),
        marks,
        rtl: o.rtl,
        box_mirror: o.box_mirror,
        paragraph: n16(o.paragraph.start, "order")?..n16(o.paragraph.end, "order")?,
    })
}

/// Makes `row` the row the screen file carries for a line of `parts`,
/// drawn in `order` when it is not drawn in logical order, with the
/// columns of `selection` selected. The row's tables keep their room from
/// the row it held before.
fn row_to(
    row: &mut protocol::Row,
    parts: &LineParts,
    order: Option<protocol::RowOrder>,
    selection: std::ops::Range<usize>,
) -> io::Result<()> {
    row.runs.clear();
    for run in &parts.runs {
        row.runs.push(run_to(*run)?);
    }
    row.selection = n16(selection.start, "selection")?..n16(selection.end, "selection")?;
    row.cells.clear();
    row.cells.extend(parts.cells.iter().copied().map(cell_to));
    row.styles.clear();
    row.styles.extend(parts.styles.iter().map(style_to));
    row.links.clear();
    row.links.extend_from_slice(&parts.links);
    row.arena.clear();
    row.arena.extend_from_slice(&parts.arena);
    row.order = order;
    row.fill = parts.fill.get();
    row.size = match parts.size {
        LineSize::Single => protocol::LineSize::Single,
        LineSize::DoubleWidth => protocol::LineSize::DoubleWidth,
        LineSize::DoubleHeightTop => protocol::LineSize::DoubleTop,
        LineSize::DoubleHeightBottom => protocol::LineSize::DoubleBottom,
    };
    row.wrapped = parts.wrapped;
    Ok(())
}

/// The cursor as the frame message carries it, on a screen of `rows`
/// rows. While the view is scrolled back, the cursor's row may lie below
/// the view, where it is hidden, and a frame's cursor lies inside the
/// grid: such a cursor crosses on the view's last row, still hidden. A
/// display draws no hidden cursor, wherever it lies.
fn cursor_to(c: vtium_term::Cursor, rows: usize) -> io::Result<protocol::Cursor> {
    let row = match c.visible {
        true => c.row,
        false => c.row.min(rows.saturating_sub(1)),
    };
    Ok(protocol::Cursor {
        row: n16(row, "cursor")?,
        col: n16(c.col, "cursor")?,
        visible: c.visible,
        shape: match c.shape {
            vtium_term::CursorShape::Block => protocol::CursorShape::Block,
            vtium_term::CursorShape::Underline => protocol::CursorShape::Underline,
            vtium_term::CursorShape::Bar => protocol::CursorShape::Bar,
        },
        blink: c.blink,
        color: c.color.map(rgb_to),
        // vtium-term marks the cursor whenever any crate of the build turns
        // on its `bidi`, which this crate's own `bidi` may not, so the mark
        // crosses as the terminal's frame holds it
        rtl: c.right_to_left(),
    })
}

fn palette_to(p: &vtium_term::Palette) -> protocol::Palette {
    let mut wire = protocol::Palette {
        fg: rgb_to(p.fg()),
        bg: rgb_to(p.bg()),
        ..protocol::Palette::default()
    };
    for (i, c) in (0..=u8::MAX).zip(wire.colors.iter_mut()) {
        *c = rgb_to(p.color(i));
    }
    for (which, c) in vtium_term::Special::ALL.iter().zip(wire.special.iter_mut()) {
        *c = p.special(*which).map(rgb_to);
    }
    wire
}

fn hint_to(h: &vtium_term::LinkHint) -> io::Result<protocol::Hint> {
    Ok(protocol::Hint {
        link: n16(
            usize::try_from(h.link.get()).unwrap_or(usize::MAX),
            words::HINTS_LINK,
        )?,
        label: h.label.clone(),
        shown: h.shown,
        col: n16(h.at.0, "hint")?,
        row: n16(h.at.1, "hint")?,
    })
}

fn pointer_to(s: vtium_term::PointerShape) -> protocol::PointerShape {
    use protocol::PointerShape as P;
    use vtium_term::PointerShape as T;
    match s {
        T::Default => P::Default,
        T::Text => P::Text,
        T::Pointer => P::Pointer,
        T::Crosshair => P::Crosshair,
        T::Wait => P::Wait,
        T::Progress => P::Progress,
        T::NotAllowed => P::NotAllowed,
        T::Move => P::Move,
        T::EwResize => P::EwResize,
        T::NsResize => P::NsResize,
    }
}

fn tracking_to(t: vtium_term::MouseTracking) -> protocol::MouseTracking {
    use protocol::MouseTracking as P;
    use vtium_term::MouseTracking as T;
    match t {
        T::Off => P::Off,
        T::X10 => P::X10,
        T::Normal => P::Normal,
        T::Button => P::Button,
        T::Any => P::Any,
    }
}

/// The screen file's record of placement `p`, of the picture numbered
/// `picture`.
#[cfg(feature = "images")]
fn placement_to(p: &vtium_image::FramePlacement, picture: u32) -> io::Result<protocol::Placement> {
    use vtium_image::Layer;
    let n32 = |n: u64| u32::try_from(n).map_err(|_| unfit("placement"));
    let i32_ = |n: i64| i32::try_from(n).map_err(|_| unfit("placement"));
    let u16_ = |n: u32| u16::try_from(n).map_err(|_| unfit("placement"));
    Ok(protocol::Placement {
        picture,
        row: i32_(p.row)?,
        col: u16_(p.col)?,
        cols: u16_(p.cols)?,
        rows: u16_(p.rows)?,
        layer: match p.layer {
            Layer::BelowBackground => protocol::PlacementLayer::BelowBackground,
            Layer::BelowText => protocol::PlacementLayer::BelowText,
            Layer::AboveText => protocol::PlacementLayer::AboveText,
        },
        visible: [p.x, p.y, p.width, p.height],
        source: [p.src_x, p.src_y, p.src_width, p.src_height],
        crop: [p.crop_x, p.crop_y, p.crop_width, p.crop_height],
        offset_x: i32_(p.offset_x)?,
        offset_y: i32_(p.offset_y)?,
        drawn_width: n32(p.drawn_width)?,
        drawn_height: n32(p.drawn_height)?,
        cell_width: p.cell_width,
        cell_height: p.cell_height,
        z: p.z,
    })
}
