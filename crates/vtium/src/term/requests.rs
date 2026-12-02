//! What a session asks of the compositor: the bell, the clipboard, a
//! font, a grid, a display and a blank, each a [`Request`] that
//! [`Local::request`] gives. And what the compositor answers, each an
//! [`Answer`] that [`Local::answer`] takes: a hold of the replies and its
//! end, the live trial, and the search for a text area that waits.
//!
//! The font, the grid and the blank are the head's, and only the console
//! the head shows may change them. So a hidden console's requests of
//! those three kinds wait in its session until the console is shown, and
//! the compositor takes the rest from every console.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": what crosses from a session to the compositor, and the requests the head or vtium answers.

use vtium_term::{BlankRequest, DisplayRequest, FontRequest, GridRequest};

#[cfg(doc)]
use super::Local;

/// A request a session's program made that the compositor carries out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// BEL, while mode 1042 is set. Several since the last take count as
    /// one.
    Bell,
    /// The selection that OSC 52 set, as UTF-8 text. The compositor holds
    /// it for a paste, or drops it under `no-clipboard-write`.
    Clipboard(Vec<u8>),
    /// The font set that OSC 50 asked for, with the live trial it starts
    /// or ends.
    Font(FontRequest),
    /// The text area that XTWINOPS 8 asked for.
    Grid(GridRequest),
    /// setBackground or setForeground.
    Display(DisplayRequest),
    /// What the Linux console's blank sequences asked of the blank.
    Blank(BlankRequest),
}

/// The kind of a [`Request`], by which the compositor says which of a
/// session's requests it takes at a point of its turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bell,
    Clipboard,
    Font,
    Grid,
    Display,
    Blank,
}

impl Kind {
    /// Whether a request of this kind waits in a hidden console's session
    /// until the console is shown. The font, the grid and the blank are
    /// the head's, so only the console the head shows changes them, and a
    /// hidden console's request is carried out once it is shown. While a
    /// font or a grid request waits, its terminal takes no more of its
    /// program's output, so a query that follows is answered after the
    /// request is carried out.
    ///
    /// References:
    /// - ADR-1401 D1: a hidden console keeps its own grid and cell.
    pub fn waits_until_shown(self) -> bool {
        matches!(self, Kind::Font | Kind::Grid | Kind::Blank)
    }
}

/// What the compositor answers a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer<'a> {
    /// Hold the replies to the program's queries until
    /// [`Answer::SendHeldReplies`], because the cell of the font set the
    /// head switched to is still to come, and a size report must describe
    /// the new cell.
    HoldReplies,
    /// End the hold and send the held replies to the program, answered
    /// from the cell and the grid the console has now.
    SendHeldReplies,
    /// vtium-config's live trial of the font set `name` runs, drawn at
    /// `points`: 0 for the automatic size and `None` for a size in
    /// pixels. OSC 50's `trial:?` reports it.
    Trial { name: &'a str, points: Option<u32> },
    /// No live trial runs.
    NoTrial,
    /// The font the head draws the console in is `name`, which OSC 50's
    /// query reports. A name that OSC 50 does not take, such as a font
    /// file's path or a family, is reported as no name.
    ///
    /// References:
    /// - ADR-1200 D5: the name OSC 50's query reports.
    FontName(&'a str),
    /// The search for the text area that the program asked for waits for
    /// the font helper's answers. Until [`Answer::GridDone`], the session
    /// keeps the request and its terminal takes none of its program's
    /// output, so a size report that follows answers the new size.
    GridWaits(GridRequest),
    /// The search for a text area ended, or another request, a zoom or a
    /// new size took its place.
    GridDone,
}

#[cfg(test)]
mod tests {
    use vtium_term::{BlankTimeout, Terminal};

    use super::*;
    use crate::blink::Blink;
    use crate::sync::Sync;
    use crate::term::{Local, Term};

    /// Every kind, in the order a turn takes them.
    const ALL: [Kind; 6] = [
        Kind::Clipboard,
        Kind::Bell,
        Kind::Font,
        Kind::Grid,
        Kind::Display,
        Kind::Blank,
    ];

    /// A session whose terminal takes OSC 50, XTWINOPS 8 and the display
    /// requests, as `allow-font-ops`, `allow-window-ops` and
    /// `allow-display-ops` turn them on.
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn session() -> Local {
        let mut terminal = Terminal::new(20, 5, 0);
        terminal.set_font_ops(true);
        terminal.set_window_ops(true);
        terminal.set_display_ops(true);
        let sync = Sync::new(std::time::Duration::ZERO, terminal.sync_frames());
        let clock: crate::term::Clock = std::rc::Rc::new(std::time::Instant::now);
        Local::new(Term::new(terminal, sync, Blink::new(false), clock))
    }

    /// The session's requests of each of `kinds` in turn, as a turn takes
    /// them.
    fn requests(local: &mut Local, kinds: &[Kind], shown: bool) -> Vec<Request> {
        kinds
            .iter()
            .filter_map(|&kind| local.request(kind, shown))
            .collect()
    }

    /// The kinds of `requests`, in order.
    fn kinds(requests: &[Request]) -> Vec<Kind> {
        requests
            .iter()
            .map(|r| match r {
                Request::Bell => Kind::Bell,
                Request::Clipboard(_) => Kind::Clipboard,
                Request::Font(_) => Kind::Font,
                Request::Grid(_) => Kind::Grid,
                Request::Display(_) => Kind::Display,
                Request::Blank(_) => Kind::Blank,
            })
            .collect()
    }

    /// Feeds `bytes` to the session's terminal as its program's output.
    fn output(local: &mut Local, bytes: &[u8]) {
        local.term_mut().parse(bytes, &mut |_| {});
    }

    // A hidden console's font and blank requests wait in its session
    // until it is shown, and its terminal takes none of its program's
    // output while the font request waits. Its bell, its OSC 52 selection
    // and its display request go to the compositor at once.
    //
    // References:
    // - ADR-1400 D4, "One process for each session": the requests that cross.
    // - ADR-1401 D1: a hidden console keeps its own grid and cell.
    #[test]
    fn a_hidden_consoles_font_and_blank_requests_wait_until_it_is_shown() {
        let mut local = session();
        // BEL rings only under mode 1042, and OSC 52 sets the selection.
        output(&mut local, b"\x1b[?1042h\x07\x1b]52;c;aGk=\x07\x1b[9;5]");
        output(&mut local, b"\x1b]50;unscii-8\x07");
        assert!(!local.term().takes_input(), "the font request pauses");
        let hidden = requests(&mut local, &ALL, false);
        assert_eq!(kinds(&hidden), [Kind::Clipboard, Kind::Bell]);
        assert_eq!(hidden.first(), Some(&Request::Clipboard(b"hi".to_vec())));
        assert!(
            !local.term().takes_input(),
            "the font request still waits, and the output with it"
        );
        let shown = requests(&mut local, &ALL, true);
        assert_eq!(kinds(&shown), [Kind::Font, Kind::Blank]);
        assert!(matches!(
            shown.last(),
            Some(Request::Blank(BlankRequest {
                timeout: Some(BlankTimeout::Minutes(5)),
                wake: true
            }))
        ));
        assert!(local.term().takes_input(), "taken, the output goes on");
        assert_eq!(requests(&mut local, &ALL, true), [], "each is taken once");
        // A display request does not wait, and a grid request does.
        output(&mut local, b"\x1b]setBackground\x07");
        assert_eq!(kinds(&requests(&mut local, &ALL, false)), [Kind::Display]);
        output(&mut local, b"\x1b[8;3;10t");
        assert_eq!(kinds(&requests(&mut local, &ALL, false)), []);
        assert!(!local.term().takes_input(), "the grid request pauses");
        assert_eq!(kinds(&requests(&mut local, &ALL, true)), [Kind::Grid]);
    }

    // The compositor takes one kind at a time, and a request of a kind it
    // does not take stays in the session for a later take.
    #[test]
    fn a_request_the_compositor_does_not_take_stays() {
        let mut local = session();
        output(&mut local, b"\x1b[?1042h\x07\x1b[9;5]");
        assert_eq!(local.request(Kind::Bell, true), Some(Request::Bell));
        assert_eq!(local.request(Kind::Bell, true), None, "taken once");
        output(&mut local, b"\x07\x1b[13]");
        assert_eq!(
            local.request(Kind::Blank, true),
            Some(Request::Blank(BlankRequest {
                timeout: Some(BlankTimeout::Minutes(5)),
                wake: true
            })),
            "the blank stayed, and the wake joined it"
        );
        assert_eq!(local.request(Kind::Bell, true), Some(Request::Bell));
    }

    // The answers reach the session's terminal: the hold of the replies
    // and its end, the live trial, and the search for a text area that
    // waits, which keeps the program's output back until it ends.
    #[test]
    fn the_answers_reach_the_sessions_terminal() {
        let mut local = session();
        local.answer(Answer::HoldReplies);
        assert!(local.replies_held());
        local.answer(Answer::SendHeldReplies);
        assert!(!local.replies_held());
        let mut trial = Vec::new();
        local.answer(Answer::Trial {
            name: "unscii-8",
            points: Some(12),
        });
        local
            .term_mut()
            .parse(b"\x1b]50;trial:?\x07", &mut |r| trial.extend_from_slice(r));
        assert_eq!(trial, b"\x1b]50;trial:12:unscii-8\x07");
        trial.clear();
        local.answer(Answer::NoTrial);
        local
            .term_mut()
            .parse(b"\x1b]50;trial:?\x07", &mut |r| trial.extend_from_slice(r));
        assert_eq!(trial, b"\x1b]50;trial:\x07");
        let request = GridRequest {
            cols: vtium_term::Extent::Cells(10),
            rows: vtium_term::Extent::Keep,
        };
        local.answer(Answer::GridWaits(request));
        assert_eq!(local.grid_waits(), Some(request));
        assert!(!local.term().takes_input(), "the output waits");
        local.answer(Answer::GridDone);
        assert_eq!(local.grid_waits(), None);
        assert!(local.term().takes_input());
    }

    /// The loop's files that take a session's requests and give the
    /// compositor's answers.
    const ASKING: [(&str, &str); 10] = [
        ("app/sessions.rs", include_str!("../app/sessions.rs")),
        ("app/window_ops.rs", include_str!("../app/window_ops.rs")),
        ("app/fonts.rs", include_str!("../app/fonts.rs")),
        ("app/trial.rs", include_str!("../app/trial.rs")),
        ("app/hand_over.rs", include_str!("../app/hand_over.rs")),
        ("app/blanking.rs", include_str!("../app/blanking.rs")),
        ("app/displays.rs", include_str!("../app/displays.rs")),
        ("app/glyph_asks.rs", include_str!("../app/glyph_asks.rs")),
        ("app/output_hold.rs", include_str!("../app/output_hold.rs")),
        (
            "app/enter_switch.rs",
            include_str!("../app/enter_switch.rs"),
        ),
    ];

    // The loop's files that take requests and give answers reach no
    // session's terminal: they take a session's requests through
    // `Local::request` and answer through `Local::answer`, so a session
    // can later send them over its socket.
    //
    // References:
    // - ADR-1400 D4, "The third slice's design": one seam, which the values that cross the socket also cross in one process.
    #[test]
    fn the_loops_requests_and_answers_reach_no_terminal() {
        let named: Vec<&str> = ASKING
            .iter()
            .filter(|(_, text)| text.contains(".terminal"))
            .map(|(file, _)| *file)
            .collect();
        assert_eq!(named, Vec::<&str>::new(), "these files name .terminal");
    }
}
