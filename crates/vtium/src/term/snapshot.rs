//! The screen as a head's frame shows it: a snapshot of the session's
//! terminal that the head's render thread reads while the session runs
//! on, and the frame each display rebuilds from it.
//!
//! References:
//! - ADR-1400 D4: the snapshot is what the session side hands the drawing side.

use std::ops::Range;

use vtium_term::{Age, Cursor, Damage, Frame, Line, LinkId, Palette, Terminal};

/// The screen as a head's frame shows it, owned, so the head's render
/// thread reads it while the session runs on: the visible lines, their
/// change ages, the palette, the cursor, the selection, the hovered link,
/// and in a build with images the pictures, each sharing its image's
/// pixels (ADR-1100 D9), and in a build with right-to-left text the order
/// each row is drawn in (ADR-1004 D8).
pub struct Snapshot {
    pub(crate) lines: Vec<Line>,
    pub(crate) damage: Damage,
    pub(crate) palette: Palette,
    pub(crate) cursor: Cursor,
    pub(crate) reverse: bool,
    pub(crate) selection: Vec<Range<usize>>,
    pub(crate) hovered: Option<LinkId>,
    pub(crate) overlay: Option<(usize, String)>,
    /// The labels of link hints, while they are on.
    pub(crate) link_hints: Vec<vtium_term::LinkHint>,
    /// The links that have a label, sorted.
    pub(crate) labelled: Vec<LinkId>,
    #[cfg(feature = "images")]
    pub(crate) placements: Vec<vtium_image::FramePlacement>,
    /// The order each row is drawn in, which the frame the snapshot
    /// rebuilds reads its cells through.
    #[cfg(feature = "bidi")]
    pub(crate) order: vtium_term::Order,
    /// The rows of history above the screen, top to bottom, which the
    /// renderer draws into the spare lines above the grid and whose ink
    /// reaches the screen's top row.
    #[cfg(feature = "scroll-pan")]
    pub(crate) above: Above,
    /// How many lines the view is scrolled back into the scrollback, 0 at
    /// the newest output, so a display that slides tells a key that
    /// returned the view, which jumps, from a scroll it slides.
    #[cfg(feature = "smooth-scroll")]
    pub(crate) back: usize,
    /// Whether the console's scrolls slide, as its DECSCLM says, which
    /// starts as its `smooth-scroll` says; `None` where the frame does not
    /// say, as a session process's frame does not, and the head's
    /// configured key decides.
    ///
    /// References:
    /// - ADR-1310 D8: DECSCLM switches whether a scroll slides, after the key sets its start.
    #[cfg(feature = "smooth-scroll")]
    pub(crate) smooth: Option<bool>,
}

/// What a snapshot holds of the rows of history above the screen, as the
/// screen's frame hands them: each row's line, its selected columns, its
/// order, and the pictures on every row the frame holds.
///
/// References:
/// - ADR-1310 D2, "What the capture holds under `scroll-pan`": the K+1 rows above the screen always, where they exist.
/// - ADR-1310 D10: the spare lines above the grid show the rows above, as many as fit.
#[cfg(feature = "scroll-pan")]
#[derive(Default)]
pub(crate) struct Above {
    /// How many rows above the screen the snapshot asked for. The frame
    /// holds one more where it exists, and fewer where the history holds
    /// fewer.
    pub(crate) asked: usize,
    pub(crate) lines: Vec<Line>,
    pub(crate) selection: Vec<Range<usize>>,
    #[cfg(feature = "images")]
    pub(crate) placements: Vec<vtium_image::FramePlacement>,
    #[cfg(feature = "bidi")]
    pub(crate) order: vtium_term::Order,
}

impl Snapshot {
    /// What `terminal`'s view shows now.
    pub fn take(terminal: &Terminal) -> Snapshot {
        Self::take_frame(
            terminal,
            #[cfg(feature = "scroll-pan")]
            0,
        )
    }

    /// What `terminal`'s view shows now, with the `above` rows of history
    /// above the screen where they exist, and one more for the ink of the
    /// row above the last.
    ///
    /// References:
    /// - ADR-1310 D2: the rows the snapshot asks for, and one more for the ink of the rows next to them.
    #[cfg(feature = "scroll-pan")]
    pub fn take_reaching(terminal: &Terminal, above: usize) -> Snapshot {
        Self::take_frame(terminal, above)
    }

    /// What `terminal`'s view shows now: the screen's rows, and in a build
    /// with `scroll-pan` the `above` rows of history above the screen.
    fn take_frame(terminal: &Terminal, #[cfg(feature = "scroll-pan")] above: usize) -> Snapshot {
        let screen = terminal.screen();
        let palette = terminal.palette().clone();
        #[cfg(not(feature = "scroll-pan"))]
        let frame = screen.frame(&palette, Age::NEVER);
        // one frame serves the screen's rows and the rows above them, so
        // the screen's order and pictures are worked out once
        #[cfg(feature = "scroll-pan")]
        let frame = match above {
            0 => screen.frame(&palette, Age::NEVER),
            _ => {
                let reach = vtium_term::Reach {
                    above,
                    ..vtium_term::Reach::default()
                };
                screen.frame_reaching(&palette, Age::NEVER, reach)
            }
        };
        let rows = frame.rows();
        let lines = (0..rows).filter_map(|r| frame.line(r)).cloned().collect();
        // the selected columns of each row, as the screen keeps them:
        // logical columns, which a row drawn in another order shows in
        // pieces (ADR-1004 D10)
        let selection = frame.selection().to_vec();
        #[cfg(feature = "bidi")]
        let order = frame.order().clone();
        let (cursor, hovered) = (frame.cursor(), frame.hovered());
        let overlay = frame.overlay().map(|o| (o.row, o.uri.to_owned()));
        let link_hints = frame.link_hints().to_vec();
        let labelled = frame.labelled_links().to_vec();
        #[cfg(feature = "images")]
        let placements = frame.placements().to_vec();
        #[cfg(feature = "scroll-pan")]
        let above = match above {
            0 => Above::default(),
            _ => Above {
                asked: above,
                lines: frame.lines_above().iter().map(|&l| l.clone()).collect(),
                selection: frame.selection_beyond().0.to_vec(),
                #[cfg(feature = "images")]
                placements: frame.placements_beyond().to_vec(),
                #[cfg(feature = "bidi")]
                order: frame.order_beyond().0.clone(),
            },
        };
        Snapshot {
            lines,
            damage: screen.damage().clone(),
            cursor,
            reverse: screen.reverse_video(),
            selection,
            hovered,
            overlay,
            link_hints,
            labelled,
            palette,
            #[cfg(feature = "images")]
            placements,
            #[cfg(feature = "bidi")]
            order,
            #[cfg(feature = "scroll-pan")]
            above,
            #[cfg(feature = "smooth-scroll")]
            back: screen.scrolled_back(),
            #[cfg(feature = "smooth-scroll")]
            smooth: Some(terminal.smooth_scroll()),
        }
    }

    /// The frame a display that last drew at `since` reads.
    pub fn frame(&self, since: Age) -> Frame<'_> {
        let frame = Frame::new(
            self.lines.iter().collect(),
            &self.damage,
            &self.palette,
            since,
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
        // the cursor came from the screen's frame already drawn where its
        // cell is, so only the cells take the order
        #[cfg(feature = "bidi")]
        let frame = frame.with_order(self.order.clone());
        // the rows of history above the screen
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
}
