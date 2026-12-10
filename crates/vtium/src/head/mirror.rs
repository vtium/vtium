//! The compositor's side of the screen's codec: its own copy of one
//! console's screen, read from the screen file the console's session
//! process writes.
//!
//! A [`Mirror`] holds the screen's rows as vtium-term lines, with their
//! orders and selected columns, the palette, the cursor, the placements,
//! the rows of history above the screen and the labels of link hints. At
//! each frame message it copies the rows that the frame names out of the
//! file, checks each part, and builds each line again through
//! vtium-term's checked constructor. Only once every part of the frame
//! passed does it take any of them, so a frame it refuses changes nothing.
//!
//! The mirror keeps the record each row's line was built from. A record
//! that a frame sends again, byte for byte, as a scroll sends each line
//! that only moved, is the same checked line, so the mirror takes that
//! line again and checks none of it twice. Every other record is checked
//! whole, and the records must take exactly the bytes the frame names.
//!
//! The mirror keeps damage ages of its own, which a display reads as it
//! reads the terminal's in a vtium that runs as one process. A display
//! draws from the [`Snapshot`] the mirror builds, and keeps its own age
//! of the mirror's damage. The session marks a row as changed whenever
//! vtium-term marks it, so the rows a frame sends cover every row whose
//! drawing changed. Each frame also names the moves of rows the
//! terminal's scroll record kept since the frame before, and the span of
//! the rows that still changed once the lines moved. The mirror moves its
//! damage by each move, as the terminal moved its own, so a display reads
//! a scroll as a scroll: it slides a console's scrolls, and moves the
//! rows it drew instead of drawing them again. Then the mirror marks
//! changed in place each row of that span, and each row whose line is
//! not the one the moves brought there, so its damage holds to the lines
//! it took whatever a session process names. It marks everything when
//! the palette or reverse video changed, and the overlay's rows when the
//! overlay changed. A frame whose moves carry a row it does not send
//! moves no age, and marks every row it sends, as a frame did before the
//! moves crossed.
//!
//! The count of rows the whole screen moved is the sum of the moves of
//! the whole screen, each at most the screen's height, as the scroll
//! record joins a run of line feeds between two frames into one move.
//! Where a burst replaced every row, the count is less than the
//! terminal's own, and a display reads every row as changed in place,
//! which jumps, as the terminal's count past the screen jumps.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": the compositor checks every field a session process sends.
//! - ADR-1400 D4, "The third slice's design": the compositor copies the rows a frame names out of the screen file before it checks them.
//! - ADR-1400 D4, the note of 2026-12-02 on a frame: the compositor keeps its own copy of the rows.
//! - ADR-1400 D4, the note of 2026-12-02 on what the protocol does not carry yet: the compositor checks that each row's order is a permutation of the row's columns.
//! - ADR-1310 D2, "A scroll record in every build" and "Moves of a range of rows": the count and the moves a display reads, which the mirror's damage keeps as the terminal's does.
//! - ADR-1400 D4, the note of 2026-12-03 on the scroll record: each frame names its moves and the rows that changed in place.

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use vtium_session_protocol as protocol;
use vtium_term::{
    Age, Attrs, Color, Content, Cursor, Damage, Line, LineId, LineParts, LineSize, LinkHint,
    LinkId, Palette, PartsError, PointerShape, Style, Width,
};

use crate::term::Snapshot;
use crate::term::wire::{FLAGS, SCRIPT_SHIFT, SCRIPTS, UNDERLINE_SHIFT, UNDERLINES};

use super::words;
pub use protocol::{Frame, Layout, ScreenFile};

/// Why the mirror refused a frame. It took no part of the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The screen file or the frame message failed the protocol's check.
    Protocol(protocol::Refusal),
    /// A row's parts are not a line that vtium-term keeps, or the rows'
    /// orders are not an order.
    Parts(PartsError),
    /// The named part of the frame is one this build does not draw, or
    /// does not fit the mirror's grid.
    Field(&'static str),
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Protocol(r) => write!(f, "{r}"),
            Refused::Parts(e) => words::row_line_keeps(e, |a| f.write_fmt(a)),
            Refused::Field(name) => words::frames_does_fit(name, |a| f.write_fmt(a)),
        }
    }
}

impl From<protocol::Refusal> for Refused {
    fn from(r: protocol::Refusal) -> Refused {
        Refused::Protocol(r)
    }
}

impl From<PartsError> for Refused {
    fn from(e: PartsError) -> Refused {
        Refused::Parts(e)
    }
}

/// What the compositor holds of the pictures a console's frames place:
/// for each picture's id, a placement of the picture that carries its
/// image, its pixels and its keys. The mirror sets the geometry each
/// frame's placement carries on it.
#[cfg(feature = "images")]
pub trait Pictures {
    /// Picture `id`, or `None` for an id the compositor does not hold,
    /// which refuses the frame that places it.
    fn picture(&self, id: u32) -> Option<&vtium_image::FramePlacement>;
}

/// What the mirror holds of the rows of history above the screen.
#[cfg(feature = "scroll-pan")]
#[derive(Default)]
struct Above {
    lines: Vec<Line>,
    selection: Vec<Range<usize>>,
    #[cfg(feature = "bidi")]
    orders: Vec<Option<vtium_term::RowOrderParts>>,
    #[cfg(feature = "bidi")]
    order: vtium_term::Order,
    #[cfg(feature = "images")]
    placements: Vec<vtium_image::FramePlacement>,
}

/// The compositor's copy of one console's screen, laid out for the grid
/// of the newest screen file.
pub struct Mirror {
    layout: Layout,
    lines: Vec<Line>,
    selection: Vec<Range<usize>>,
    /// Each row's order, kept apart so a frame that sends some rows
    /// builds the whole screen's order again and checks it.
    #[cfg(feature = "bidi")]
    orders: Vec<Option<vtium_term::RowOrderParts>>,
    #[cfg(feature = "bidi")]
    order: vtium_term::Order,
    damage: Damage,
    /// The record each row's line was built from, or none for a row no
    /// frame sent yet.
    records: Vec<Vec<u8>>,
    /// The copy of the newest frame's records, kept for its room.
    copy: Vec<u8>,
    palette: Palette,
    cursor: Cursor,
    reverse: bool,
    /// The newest frame's DECSCLM: the console's scrolls slide.
    #[cfg(feature = "smooth-scroll")]
    smooth: bool,
    hovered: Option<LinkId>,
    pointer: PointerShape,
    overlay: Option<(usize, String)>,
    link_hints: Vec<LinkHint>,
    labelled: Vec<LinkId>,
    #[cfg(feature = "images")]
    placements: Vec<vtium_image::FramePlacement>,
    #[cfg(feature = "scroll-pan")]
    above: Above,
    /// How many rows above the screen the displays ask for.
    #[cfg(feature = "scroll-pan")]
    asked: usize,
    /// The id the next line built takes.
    next_line: u64,
    /// How many rows the mirror built a line from, for the tests.
    #[cfg(test)]
    pub(crate) built: usize,
    /// How many times the mirror copied its screen, for the tests.
    #[cfg(test)]
    pub(crate) snapshots: usize,
}

impl Mirror {
    /// An empty screen for `layout`, every position changed, until the
    /// first frame fills it.
    pub fn new(layout: Layout) -> Mirror {
        let (cols, rows) = (usize::from(layout.cols), usize::from(layout.rows));
        let mut mirror = Mirror {
            layout,
            lines: Vec::new(),
            selection: vec![0..0; rows],
            #[cfg(feature = "bidi")]
            orders: vec![None; rows],
            #[cfg(feature = "bidi")]
            order: vtium_term::Order::default(),
            damage: Damage::new(cols, rows),
            records: vec![Vec::new(); rows],
            copy: Vec::new(),
            palette: Palette::default(),
            cursor: Cursor::default(),
            reverse: false,
            #[cfg(feature = "smooth-scroll")]
            smooth: false,
            hovered: None,
            pointer: PointerShape::default(),
            overlay: None,
            link_hints: Vec::new(),
            labelled: Vec::new(),
            #[cfg(feature = "images")]
            placements: Vec::new(),
            #[cfg(feature = "scroll-pan")]
            above: Above::default(),
            #[cfg(feature = "scroll-pan")]
            asked: 0,
            next_line: 0,
            #[cfg(test)]
            built: 0,
            #[cfg(test)]
            snapshots: 0,
        };
        mirror.lines = (0..rows).map(|_| mirror.blank()).collect();
        mirror
    }

    /// Empties the mirror for `layout`, as [`Mirror::new`] makes it, for
    /// a new screen file or a new session process. The mirror keeps the
    /// clock of its damage ages and marks every position changed at the
    /// clock's next stamp. A display keeps the age of the last screen it
    /// drew, and a clock that started again would date every row of the
    /// new screen older than that age, so the display would keep the old
    /// rows' pixels. The ids of the lines go on from the old mirror's too.
    pub fn start_again(&mut self, layout: Layout) {
        let (cols, rows) = (usize::from(layout.cols), usize::from(layout.rows));
        let mut damage = std::mem::replace(&mut self.damage, Damage::new(0, 0));
        damage.resize(cols, rows);
        let mut mirror = Mirror::new(layout);
        mirror.damage = damage;
        mirror.next_line = self.next_line;
        mirror.lines = (0..rows).map(|_| mirror.blank()).collect();
        *self = mirror;
    }

    /// The grid the mirror is laid out for.
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// The labels of link hints the newest frame holds, while hints are
    /// on.
    pub fn link_hints(&self) -> &[LinkHint] {
        &self.link_hints
    }

    /// The pointer's shape that the newest frame names.
    pub fn pointer(&self) -> PointerShape {
        self.pointer
    }

    /// Notes how many rows above the screen the displays ask for, which
    /// the snapshot carries for them.
    #[cfg(feature = "scroll-pan")]
    pub fn ask_rows_above(&mut self, above: usize) {
        self.asked = above;
    }

    /// Shows `overlay`, a row and its text, over the screen, or none. The
    /// compositor draws the hovered link's address there, from the text
    /// a copy of the link answers, or a note of its own.
    pub fn set_overlay(&mut self, overlay: Option<(usize, String)>) {
        if overlay == self.overlay {
            return;
        }
        for (row, _) in self.overlay.iter().chain(&overlay) {
            self.damage.mark_rows(*row..row.saturating_add(1));
        }
        self.overlay = overlay;
    }

    /// The newest frame's cursor.
    pub fn cursor(&self) -> Cursor {
        self.cursor
    }

    /// The newest frame's palette.
    pub fn palette(&self) -> &Palette {
        &self.palette
    }

    /// The background a blank cell takes on the newest frame's screen,
    /// which the margin around the grid takes too.
    pub fn blank_background(&self) -> vtium_term::Rgb {
        vtium_term::blank_background(&self.palette, self.reverse)
    }

    /// The screen as a display that draws all of it reads it, read in
    /// place, as [`Snapshot::frame`] reads a copy.
    pub fn frame(&self) -> vtium_term::Frame<'_> {
        let frame = vtium_term::Frame::new(
            self.lines.iter().collect(),
            &self.damage,
            &self.palette,
            Age::NEVER,
            self.cursor,
            self.reverse,
        )
        .with_selection(self.selection.clone())
        .with_hover(
            self.hovered,
            self.overlay.as_ref().map(|(row, uri)| (*row, uri.as_str())),
        )
        .with_link_hints(&self.link_hints, &self.labelled);
        #[cfg(feature = "images")]
        let frame = frame.with_placements(self.placements.clone());
        #[cfg(feature = "bidi")]
        let frame = frame.with_order(self.order.clone());
        #[cfg(feature = "scroll-pan")]
        let frame = {
            let above = &self.above;
            let frame = frame
                .with_rows_beyond(above.lines.iter().collect(), Vec::new())
                .with_selection_beyond(above.selection.clone(), Vec::new());
            #[cfg(feature = "images")]
            let frame = frame.with_placements_beyond(above.placements.clone());
            #[cfg(feature = "bidi")]
            let frame = frame.with_order_beyond(above.order.clone(), vtium_term::Order::default());
            frame
        };
        frame
    }

    /// A line of no cells, which draws the default style.
    fn blank(&mut self) -> Line {
        let id = self.line_id();
        Line::new(id, 0)
    }

    fn line_id(&mut self) -> LineId {
        let id = LineId::new(self.next_line);
        self.next_line = self.next_line.wrapping_add(1);
        id
    }

    /// Reads the frame `frame` names out of `file`, the newest screen
    /// file, checks every part of it, and takes it. `pictures` holds the
    /// pictures its placements name.
    pub fn read(
        &mut self,
        file: &ScreenFile,
        frame: &Frame,
        #[cfg(feature = "images")] pictures: &dyn Pictures,
    ) -> Result<(), Refused> {
        let layout = self.layout;
        if file.layout() != layout {
            return Err(Refused::Field(words::SCREEN_FILE));
        }
        if !frame.fits(&layout) {
            return Err(Refused::Field("rows"));
        }
        let sent = usize::from(frame.first)..usize::from(frame.end);
        let protocol::MoveTable { in_place, moves } = file.moves(frame)?;
        let carried = carried(&moves, usize::from(layout.rows), &sent);
        // the rows the frame sent, each a checked line: one built from a
        // record the mirror already holds is that record's line again, and
        // any other is built from its record once the record is checked
        let mut copy = std::mem::take(&mut self.copy);
        let read = self.read_rows(file, frame, &mut copy, carried.as_deref());
        self.copy = copy;
        let Read {
            sources,
            records,
            selection,
            #[cfg(feature = "bidi")]
            orders,
        } = read?;
        #[cfg(feature = "bidi")]
        let order = vtium_term::Order::from_parts(orders.clone(), usize::from(layout.cols))?;
        let palette = match frame.palette {
            true => Some(palette_from(&file.palette()?)),
            false => None,
        };
        #[cfg(feature = "images")]
        let placements = {
            let size = |id: u32| {
                pictures
                    .picture(id)
                    .map(|p| (p.image_width, p.image_height))
            };
            file.placements(frame.placements, size)?
                .iter()
                .map(|p| placement_from(p, pictures))
                .collect::<Result<Vec<_>, _>>()?
        };
        #[cfg(not(feature = "images"))]
        if frame.placements != 0 || frame.above_placements != 0 {
            return Err(Refused::Field("placements"));
        }
        #[cfg(feature = "scroll-pan")]
        let above = self.above_from(
            file,
            frame,
            #[cfg(feature = "images")]
            pictures,
        )?;
        #[cfg(not(feature = "scroll-pan"))]
        if frame.above != 0 {
            return Err(Refused::Field(words::ROWS_ABOVE));
        }
        let link_hints: Vec<LinkHint> = file.hints(frame)?.iter().map(hint_from).collect();
        let mut labelled: Vec<LinkId> = link_hints.iter().map(|h| h.link).collect();
        labelled.sort_unstable();
        labelled.dedup();
        let cursor = cursor_from(&frame.cursor);
        // the rows whose line is the one the moves brought there
        let moved: Vec<bool> = sent
            .clone()
            .zip(&sources)
            .map(
                |(r, s)| match (s, carried.as_ref().and_then(|c| c.get(r))) {
                    (Source::Held(k), Some(Some(from))) => k == from,
                    _ => false,
                },
            )
            .collect();
        // every part passed: the frame is taken whole
        let first = sent.start;
        self.take_rows(sources, &records, first);
        match carried {
            Some(_) => {
                for m in &moves {
                    self.move_ages(m);
                }
                self.damage.mark_rows(range(&in_place));
                for (r, moved) in sent.clone().zip(moved) {
                    if !moved {
                        self.damage.mark_rows(r..r.saturating_add(1));
                    }
                }
            }
            None => self.damage.mark_rows(sent),
        }
        if let Some(palette) = palette
            && palette != self.palette
        {
            self.palette = palette;
            self.damage.mark_all();
        }
        if frame.reverse != self.reverse {
            self.reverse = frame.reverse;
            self.damage.mark_all();
        }
        #[cfg(feature = "smooth-scroll")]
        {
            self.smooth = frame.smooth_scroll;
        }
        self.selection = selection;
        #[cfg(feature = "bidi")]
        {
            self.orders = orders;
            self.order = order;
        }
        #[cfg(feature = "images")]
        {
            self.placements = placements;
        }
        #[cfg(feature = "scroll-pan")]
        {
            self.above = above;
        }
        self.cursor = cursor;
        self.hovered = frame.hovered.map(|l| LinkId::new(u32::from(l)));
        self.pointer = pointer_from(frame.pointer);
        self.link_hints = link_hints;
        self.labelled = labelled;
        Ok(())
    }

    /// Moves the damage's ages by `m`, as the terminal's moved its own.
    fn move_ages(&mut self, m: &protocol::Move) {
        let n = usize::from(m.rows);
        match (m.counted, m.up) {
            (true, true) => self.damage.scroll_up(n),
            (true, false) => self.damage.scroll_down(n),
            (false, up) => {
                let rows = usize::from(m.top)..usize::from(m.bottom).saturating_add(1);
                self.damage.move_rows(rows, n, up);
            }
        }
    }

    /// The rows `frame` sends, copied out of `file` into `copy` and each
    /// checked: a record the mirror holds already is the line it built
    /// from it, and any other record is read and built into a line. The
    /// records must take exactly the bytes the frame names. `carried`
    /// names, for each row, the row whose line the frame's moves brought
    /// there, which the mirror tries first. Nothing of the mirror changes
    /// but the ids its lines take.
    fn read_rows(
        &mut self,
        file: &ScreenFile,
        frame: &Frame,
        copy: &mut Vec<u8>,
        carried: Option<&[Option<usize>]>,
    ) -> Result<Read, Refused> {
        file.copy_rows(frame, copy)?;
        let span = usize::from(frame.first)..usize::from(frame.end);
        let mut read = Read {
            sources: Vec::with_capacity(span.len()),
            records: Vec::with_capacity(span.len()),
            selection: self.selection.clone(),
            #[cfg(feature = "bidi")]
            orders: self.orders.clone(),
        };
        let mut held = Held::default();
        let mut at = 0usize;
        for r in span {
            let rest = copy.get(at..).unwrap_or_default();
            let from = carried.and_then(|c| c.get(r).copied().flatten());
            let len = match held.find(&self.records, rest, r, from) {
                Some(k) => {
                    #[cfg(feature = "bidi")]
                    if let (Some(slot), Some(order)) = (read.orders.get_mut(r), self.orders.get(k))
                    {
                        slot.clone_from(order);
                    }
                    if let (Some(slot), Some(s)) =
                        (read.selection.get_mut(r), self.selection.get(k))
                    {
                        slot.clone_from(s);
                    }
                    read.sources.push(Source::Held(k));
                    self.records.get(k).map_or(0, Vec::len)
                }
                None => {
                    let (row, len) = file.read_row(rest)?;
                    #[cfg(feature = "bidi")]
                    if let Some(slot) = read.orders.get_mut(r) {
                        *slot = row.order.as_ref().map(order_from);
                    }
                    if let Some(slot) = read.selection.get_mut(r) {
                        *slot = range(&row.selection);
                    }
                    read.sources.push(Source::Built(self.line(row)?));
                    len
                }
            };
            read.records.push(at..at.saturating_add(len));
            at = at.saturating_add(len);
        }
        // the records take exactly the bytes the frame names
        if at != copy.len() {
            return Err(Refused::Protocol(protocol::Refusal::Field(
                words::ROW_BYTES,
            )));
        }
        Ok(read)
    }

    /// Takes the lines of `sources` as the rows from `first` on, with the
    /// records they were built from: a built row's record is its bytes in
    /// the copy of the frame, at `records`. A held line that only one row
    /// takes, from a row the frame sent again, moves to that row with its
    /// record; any other held line and record are copied.
    fn take_rows(&mut self, sources: Vec<Source>, records: &[Range<usize>], first: usize) {
        let span = first..first.saturating_add(sources.len());
        let mut uses = vec![0u16; self.lines.len()];
        for s in &sources {
            if let Source::Held(k) = s
                && let Some(n) = uses.get_mut(*k)
            {
                *n = n.saturating_add(1);
            }
        }
        let held = std::mem::take(&mut self.lines)
            .into_iter()
            .zip(std::mem::take(&mut self.records));
        let mut old: Vec<Option<(Line, Vec<u8>)>> = held.map(Some).collect();
        let mut taken: Vec<Option<(Line, Vec<u8>)>> = sources
            .into_iter()
            .zip(records)
            .map(|(s, bytes)| match s {
                Source::Built(line) => {
                    let record = self.copy.get(bytes.clone()).unwrap_or_default();
                    Some((line, record.to_vec()))
                }
                Source::Held(k) if span.contains(&k) && uses.get(k) == Some(&1) => {
                    old.get_mut(k).and_then(Option::take)
                }
                Source::Held(k) => old.get(k).cloned().flatten(),
            })
            .collect();
        let rows = old.into_iter().enumerate().map(|(r, row)| {
            let new = r
                .checked_sub(first)
                .and_then(|i| taken.get_mut(i))
                .and_then(Option::take);
            new.or(row)
                .unwrap_or_else(|| (Line::new(LineId::new(0), 0), Vec::new()))
        });
        (self.lines, self.records) = rows.unzip();
    }

    /// The rows above the screen once `frame`'s changed span of them is
    /// read out of `file` over those the mirror holds.
    #[cfg(feature = "scroll-pan")]
    fn above_from(
        &mut self,
        file: &ScreenFile,
        frame: &Frame,
        #[cfg(feature = "images")] pictures: &dyn Pictures,
    ) -> Result<Above, Refused> {
        let held = usize::from(frame.above);
        let mut lines: Vec<Line> = self.above.lines.iter().take(held).cloned().collect();
        while lines.len() < held {
            lines.push(self.blank());
        }
        let mut selection = self.above.selection.clone();
        selection.resize(held, 0..0);
        #[cfg(feature = "bidi")]
        let mut orders = self.above.orders.clone();
        #[cfg(feature = "bidi")]
        orders.resize(held, None);
        let first = usize::from(frame.above_first);
        for (row, r) in file.rows_above(frame)?.into_iter().zip(first..) {
            if let Some(slot) = selection.get_mut(r) {
                *slot = range(&row.selection);
            }
            #[cfg(feature = "bidi")]
            if let Some(slot) = orders.get_mut(r) {
                *slot = row.order.as_ref().map(order_from);
            }
            let line = self.line(row)?;
            if let Some(slot) = lines.get_mut(r) {
                *slot = line;
            }
        }
        // the orders are checked as the screen's are
        #[cfg(feature = "bidi")]
        let order = vtium_term::Order::from_parts(orders.clone(), usize::from(self.layout.cols))?;
        #[cfg(feature = "images")]
        let placements = {
            let size = |id: u32| {
                pictures
                    .picture(id)
                    .map(|p| (p.image_width, p.image_height))
            };
            file.placements_above(frame, size)?
                .iter()
                .map(|p| placement_from(p, pictures))
                .collect::<Result<Vec<_>, _>>()?
        };
        Ok(Above {
            lines,
            selection,
            #[cfg(feature = "bidi")]
            orders,
            #[cfg(feature = "bidi")]
            order,
            #[cfg(feature = "images")]
            placements,
        })
    }

    /// The line `row` holds, once vtium-term's checks pass. A row drawn in
    /// another order is refused in a build that draws only logical order.
    fn line(&mut self, row: protocol::Row) -> Result<Line, Refused> {
        #[cfg(not(feature = "bidi"))]
        if row.order.is_some() {
            return Err(Refused::Field("order"));
        }
        let parts = parts_from(row)?;
        #[cfg(test)]
        {
            self.built = self.built.saturating_add(1);
        }
        let id = self.line_id();
        Ok(Line::from_parts(id, parts)?)
    }

    /// The screen as the displays draw it now, with the mirror's
    /// checkpoint after it, the age a display that draws it keeps.
    pub fn snapshot(&mut self) -> (Arc<Snapshot>, Age) {
        #[cfg(test)]
        {
            self.snapshots = self.snapshots.saturating_add(1);
        }
        let snapshot = Snapshot {
            lines: self.lines.clone(),
            damage: self.damage.clone(),
            palette: self.palette.clone(),
            cursor: self.cursor,
            reverse: self.reverse,
            selection: self.selection.clone(),
            hovered: self.hovered,
            overlay: self.overlay.clone(),
            link_hints: self.link_hints.clone(),
            labelled: self.labelled.clone(),
            #[cfg(feature = "images")]
            placements: self.placements.clone(),
            #[cfg(feature = "bidi")]
            order: self.order.clone(),
            #[cfg(feature = "scroll-pan")]
            above: self.above_snapshot(),
            // a session's frames do not say how far its view is scrolled
            // back, so a display that slides takes a key's return of the
            // view as a scroll forward
            #[cfg(feature = "smooth-scroll")]
            back: 0,
            #[cfg(feature = "smooth-scroll")]
            smooth: self.smooth,
        };
        (Arc::new(snapshot), self.damage.checkpoint())
    }

    /// The rows above the screen as a snapshot holds them.
    #[cfg(feature = "scroll-pan")]
    fn above_snapshot(&self) -> crate::term::Above {
        let above = &self.above;
        crate::term::Above {
            asked: self.asked,
            lines: above.lines.clone(),
            selection: above.selection.clone(),
            #[cfg(feature = "images")]
            placements: above.placements.clone(),
            #[cfg(feature = "bidi")]
            order: above.order.clone(),
        }
    }
}

/// Where the line of one row a frame sends comes from.
enum Source {
    /// The line the mirror built for this row of its own, from the same
    /// record.
    Held(usize),
    /// A line built from the row's record now.
    Built(Line),
}

/// The rows a frame sends, read and checked, before the mirror takes them.
struct Read {
    sources: Vec<Source>,
    /// Where each row's record lies in the copy of the frame's records.
    records: Vec<Range<usize>>,
    /// The screen's selection and orders with the rows taken.
    selection: Vec<Range<usize>>,
    #[cfg(feature = "bidi")]
    orders: Vec<Option<vtium_term::RowOrderParts>>,
}

/// How the mirror finds, for each record a frame sends, a row whose line
/// it built from the same bytes: the same bytes make the same checked
/// line, so that line needs no second check. Within one frame it tries
/// first the row the frame's moves brought there, then the row the last
/// match suggests, as a scroll moves every row by the same count, then
/// the row itself, then the first rows whose records start with the same
/// bytes. It compares a record with at most [`TRIES`] held records, so a
/// session process that sends records which start alike costs the
/// compositor at most that many times the bytes of its frame.
#[derive(Default)]
struct Held {
    /// The row the next record most likely held, one past the last match.
    next: Option<usize>,
    /// Each held record's first bytes, hashed, and its row, sorted; made
    /// the first time the two guesses miss.
    index: Option<Vec<(u64, usize)>>,
}

/// How many of a record's first bytes its key hashes: the row's header
/// and the first of its cells.
const KEY_BYTES: usize = 64;

/// The most held records one record is compared with: the three guesses
/// and two of those whose first bytes are the same.
const TRIES: usize = 5;

fn key(bytes: &[u8]) -> Option<u64> {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    bytes.get(..KEY_BYTES)?.hash(&mut h);
    Some(h.finish())
}

impl Held {
    /// The row of `records` whose record `rest` starts with, for the
    /// record of row `r`, to which the frame's moves brought the line of
    /// row `from`.
    fn find(
        &mut self,
        records: &[Vec<u8>],
        rest: &[u8],
        r: usize,
        from: Option<usize>,
    ) -> Option<usize> {
        let starts = |k: usize| {
            records
                .get(k)
                .is_some_and(|h| !h.is_empty() && rest.starts_with(h))
        };
        let carried = from.filter(|&k| starts(k));
        let next = self.next;
        let guess = || next.filter(|&k| starts(k));
        let found = carried
            .or_else(guess)
            .or_else(|| starts(r).then_some(r))
            .or_else(|| {
                let wanted = key(rest)?;
                let index = self.index.get_or_insert_with(|| {
                    let mut index: Vec<_> = (0..records.len())
                        .filter_map(|k| Some((key(records.get(k)?)?, k)))
                        .collect();
                    index.sort_unstable();
                    index
                });
                let from = index.partition_point(|(h, _)| *h < wanted);
                let same = index.get(from..).unwrap_or_default();
                same.iter()
                    .take_while(|(h, _)| *h == wanted)
                    .take(TRIES.saturating_sub(3))
                    .map(|&(_, k)| k)
                    .find(|&k| starts(k))
            });
        self.next = found.map(|k| k.saturating_add(1));
        found
    }
}

/// For each of the screen's `rows` rows, the row whose line `moves`
/// brought there, in turn, or `None` for a row a move brought in new.
/// `None` when a move carries a row outside `sent`, the rows the frame
/// sends: the terminal marks every row a move carries, so a session
/// process sends each of them again.
fn carried(
    moves: &[protocol::Move],
    rows: usize,
    sent: &Range<usize>,
) -> Option<Vec<Option<usize>>> {
    let mut from: Vec<Option<usize>> = (0..rows).map(Some).collect();
    for m in moves {
        let range = usize::from(m.top)..usize::from(m.bottom).saturating_add(1);
        if range.start < sent.start || range.end > sent.end {
            return None;
        }
        let lines = from.get_mut(range)?;
        let (height, by) = (lines.len(), usize::from(m.rows));
        let new = match m.up {
            _ if by >= height => 0..height,
            true => {
                lines.rotate_left(by);
                height.saturating_sub(by)..height
            }
            false => {
                lines.rotate_right(by);
                0..by
            }
        };
        lines.get_mut(new)?.fill(None);
    }
    Some(from)
}

fn range(r: &Range<u16>) -> Range<usize> {
    usize::from(r.start)..usize::from(r.end)
}

fn rgb_from(c: protocol::Rgb) -> vtium_term::Rgb {
    vtium_term::Rgb {
        r: c.r,
        g: c.g,
        b: c.b,
    }
}

fn color_from(c: protocol::Color) -> Color {
    match c {
        protocol::Color::Default => Color::Default,
        protocol::Color::Indexed(i) => Color::Indexed(i),
        protocol::Color::Rgb(c) => Color::Rgb(rgb_from(c)),
    }
}

fn style_from(s: &protocol::Style) -> Style {
    let mut attrs = Attrs::empty();
    for (f, i) in FLAGS.iter().zip(0u16..) {
        if s.attrs & 1 << i != 0 {
            attrs.insert(*f);
        }
    }
    // the protocol's reader holds both numbers to their tables
    let underline = usize::from(s.attrs >> UNDERLINE_SHIFT & 0b111);
    let script = usize::from(s.attrs >> SCRIPT_SHIFT & 0b11);
    attrs.set_underline(UNDERLINES.get(underline).copied().unwrap_or_default());
    attrs.set_script(SCRIPTS.get(script).copied().unwrap_or_default());
    Style {
        fg: color_from(s.fg),
        bg: color_from(s.bg),
        underline_color: color_from(s.underline),
        attrs,
    }
}

fn cell_from(c: &protocol::Cell) -> Result<vtium_term::Cell, Refused> {
    let content = match c.content {
        protocol::Content::Empty => Content::Empty,
        protocol::Content::Char(ch) => Content::Char(ch),
        protocol::Content::Cluster(o) => Content::Cluster(
            vtium_term::ClusterOffset::new(o).ok_or(Refused::Field(words::CLUSTER_OFFSET))?,
        ),
    };
    let width = match c.width {
        protocol::Width::Narrow => Width::Narrow,
        protocol::Width::Wide => Width::Wide,
        protocol::Width::WideTail => Width::WideTail,
        protocol::Width::Pad => Width::Pad,
    };
    Ok(vtium_term::Cell::from_parts(
        content,
        width,
        vtium_term::StyleIndex::new(c.style),
        vtium_term::LinkIndex::new(c.link),
        c.run,
    ))
}

fn run_from(r: &protocol::SizedRun) -> Result<vtium_term::SizedRun, Refused> {
    let size = vtium_term::TextSize {
        scale: r.scale,
        width: r.width,
        numerator: r.numerator,
        denominator: r.denominator,
        vertical: r.vertical,
        horizontal: r.horizontal,
    };
    vtium_term::SizedRun::from_parts(
        usize::from(r.col),
        usize::from(r.cols),
        usize::from(r.row),
        size,
    )
    .ok_or(Refused::Field(words::SIZED_RUN))
}

/// vtium-term's parts of the line `row` holds, before vtium-term checks
/// them as a whole. The links and the arena move over as they are.
fn parts_from(row: protocol::Row) -> Result<LineParts, Refused> {
    Ok(LineParts {
        cells: row.cells.iter().map(cell_from).collect::<Result<_, _>>()?,
        styles: row.styles.iter().map(style_from).collect(),
        links: row.links,
        arena: row.arena,
        runs: row.runs.iter().map(run_from).collect::<Result<_, _>>()?,
        fill: vtium_term::StyleIndex::new(row.fill),
        size: match row.size {
            protocol::LineSize::Single => LineSize::Single,
            protocol::LineSize::DoubleWidth => LineSize::DoubleWidth,
            protocol::LineSize::DoubleTop => LineSize::DoubleHeightTop,
            protocol::LineSize::DoubleBottom => LineSize::DoubleHeightBottom,
        },
        wrapped: row.wrapped,
    })
}

#[cfg(feature = "bidi")]
fn order_from(o: &protocol::RowOrder) -> vtium_term::RowOrderParts {
    vtium_term::RowOrderParts {
        visual: o.visual.clone(),
        marks: o
            .marks
            .iter()
            .map(|&m| vtium_term::ColumnMarks {
                rtl: m & protocol::RowOrder::RTL != 0,
                joins: vtium_term::Joins {
                    before: m & protocol::RowOrder::JOINS_BEFORE != 0,
                    after: m & protocol::RowOrder::JOINS_AFTER != 0,
                },
            })
            .collect(),
        rtl: o.rtl,
        box_mirror: o.box_mirror,
        paragraph: range(&o.paragraph),
    }
}

/// The cursor `c` names. vtium-term's cursor has a field for
/// right-to-left text whenever any crate of the build turns on its `bidi`,
/// which this crate's own `bidi` may not, so the cursor is built from its
/// default and its fields set one by one, the mark through
/// [`Cursor::set_right_to_left`], which keeps it in either build.
#[allow(
    clippy::field_reassign_with_default,
    reason = "the cursor's fields differ with vtium-term's features"
)]
fn cursor_from(c: &protocol::Cursor) -> Cursor {
    let mut cursor = Cursor::default();
    cursor.row = usize::from(c.row);
    cursor.col = usize::from(c.col);
    cursor.visible = c.visible;
    cursor.shape = match c.shape {
        protocol::CursorShape::Block => vtium_term::CursorShape::Block,
        protocol::CursorShape::Underline => vtium_term::CursorShape::Underline,
        protocol::CursorShape::Bar => vtium_term::CursorShape::Bar,
    };
    cursor.blink = c.blink;
    cursor.color = c.color.map(rgb_from);
    cursor.set_right_to_left(c.rtl);
    cursor
}

fn palette_from(p: &protocol::Palette) -> Palette {
    let colors = p.colors.map(rgb_from);
    let mut palette = Palette::new(colors, rgb_from(p.fg), rgb_from(p.bg));
    for (which, c) in vtium_term::Special::ALL.iter().zip(&p.special) {
        palette.set_special(*which, c.map(rgb_from));
    }
    palette
}

fn hint_from(h: &protocol::Hint) -> LinkHint {
    LinkHint {
        link: LinkId::new(u32::from(h.link)),
        label: h.label.clone(),
        shown: h.shown,
        at: (usize::from(h.col), usize::from(h.row)),
    }
}

fn pointer_from(s: protocol::PointerShape) -> PointerShape {
    use PointerShape as T;
    use protocol::PointerShape as P;
    match s {
        P::Default => T::Default,
        P::Text => T::Text,
        P::Pointer => T::Pointer,
        P::Crosshair => T::Crosshair,
        P::Wait => T::Wait,
        P::Progress => T::Progress,
        P::NotAllowed => T::NotAllowed,
        P::Move => T::Move,
        P::EwResize => T::EwResize,
        P::NsResize => T::NsResize,
    }
}

/// The placement `p` names, of a picture `pictures` holds, with the
/// geometry `p` carries.
#[cfg(feature = "images")]
fn placement_from(
    p: &protocol::Placement,
    pictures: &dyn Pictures,
) -> Result<vtium_image::FramePlacement, Refused> {
    use vtium_image::Layer;
    let picture = pictures
        .picture(p.picture)
        .ok_or(Refused::Field("picture"))?;
    Ok(vtium_image::FramePlacement {
        row: i64::from(p.row),
        col: u32::from(p.col),
        cols: u32::from(p.cols),
        rows: u32::from(p.rows),
        x: p.visible[0],
        y: p.visible[1],
        width: p.visible[2],
        height: p.visible[3],
        src_x: p.source[0],
        src_y: p.source[1],
        src_width: p.source[2],
        src_height: p.source[3],
        crop_x: p.crop[0],
        crop_y: p.crop[1],
        crop_width: p.crop[2],
        crop_height: p.crop[3],
        offset_x: i64::from(p.offset_x),
        offset_y: i64::from(p.offset_y),
        drawn_width: u64::from(p.drawn_width),
        drawn_height: u64::from(p.drawn_height),
        cell_width: p.cell_width,
        cell_height: p.cell_height,
        z: p.z,
        layer: match p.layer {
            protocol::PlacementLayer::BelowBackground => Layer::BelowBackground,
            protocol::PlacementLayer::BelowText => Layer::BelowText,
            protocol::PlacementLayer::AboveText => Layer::AboveText,
        },
        ..picture.clone()
    })
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "a test fails by panicking"
)]
mod tests;
