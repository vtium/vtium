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

use vtium_term::{BlankRequest, DisplayRequest, FontRequest, GridRequest, TrialOutcome};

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
    /// The vtium.conf text of the look that OSC 50's `trial:look:` asked
    /// to try. It is a request of [`Kind::Font`], since the trial changes
    /// what the head draws.
    Look(String),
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
    /// How the last trial of the look `name` went, which OSC 50's
    /// `trial:?` reports until the next trial starts.
    TrialOutcome {
        outcome: TrialOutcome,
        name: &'a str,
    },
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

/// How the requests fold onto a session process's messages, and the
/// answers onto the compositor's, one for one, and back.
///
/// References:
/// - ADR-1400 D4, the later notes of 2026-12-02 on the requests and on the compositor's messages: the message each request and each answer crosses in.
#[cfg(feature = "session-processes")]
mod fold {
    use super::super::words;
    use vtium_session_protocol as protocol;
    use vtium_term::{BlankTimeout, DisplayRequest, Extent, FontTrial, TrialOutcome};

    use super::{Answer, Request};

    /// The outcome of a trial of a look, as the protocol carries it.
    pub(crate) fn outcome_to(o: TrialOutcome) -> protocol::TrialOutcome {
        match o {
            TrialOutcome::Running => protocol::TrialOutcome::Running,
            TrialOutcome::Kept => protocol::TrialOutcome::Kept,
            TrialOutcome::Reverted => protocol::TrialOutcome::Reverted,
            TrialOutcome::TimedOut => protocol::TrialOutcome::TimedOut,
            TrialOutcome::Inactive => protocol::TrialOutcome::Inactive,
            TrialOutcome::Invalid => protocol::TrialOutcome::Invalid,
            TrialOutcome::Busy => protocol::TrialOutcome::Busy,
        }
    }

    /// The outcome the protocol carries, as vtium-term says it.
    fn outcome_from(o: protocol::TrialOutcome) -> TrialOutcome {
        match o {
            protocol::TrialOutcome::Running => TrialOutcome::Running,
            protocol::TrialOutcome::Kept => TrialOutcome::Kept,
            protocol::TrialOutcome::Reverted => TrialOutcome::Reverted,
            protocol::TrialOutcome::TimedOut => TrialOutcome::TimedOut,
            protocol::TrialOutcome::Inactive => TrialOutcome::Inactive,
            protocol::TrialOutcome::Invalid => TrialOutcome::Invalid,
            protocol::TrialOutcome::Busy => TrialOutcome::Busy,
        }
    }

    fn extent_to(e: Extent) -> Option<protocol::Extent> {
        Some(match e {
            Extent::Keep => protocol::Extent::Keep,
            Extent::Display => protocol::Extent::Display,
            Extent::Cells(n) => protocol::Extent::Cells(u16::try_from(n).ok()?),
        })
    }

    #[cfg(test)]
    fn extent_from(e: protocol::Extent) -> Extent {
        match e {
            protocol::Extent::Keep => Extent::Keep,
            protocol::Extent::Display => Extent::Display,
            protocol::Extent::Cells(n) => Extent::Cells(usize::from(n)),
        }
    }

    fn trial_to(t: FontTrial) -> protocol::FontTrial {
        match t {
            FontTrial::Start { points } => protocol::FontTrial::Start { points },
            FontTrial::Keep => protocol::FontTrial::Keep,
            FontTrial::Back => protocol::FontTrial::Back,
        }
    }

    #[cfg(test)]
    fn trial_from(t: protocol::FontTrial) -> FontTrial {
        match t {
            protocol::FontTrial::Start { points } => FontTrial::Start { points },
            protocol::FontTrial::Keep => FontTrial::Keep,
            protocol::FontTrial::Back => FontTrial::Back,
        }
    }

    fn display_to(d: DisplayRequest) -> protocol::DisplayRequest {
        match d {
            DisplayRequest::Background => protocol::DisplayRequest::Background,
            DisplayRequest::Foreground => protocol::DisplayRequest::Foreground,
        }
    }

    #[cfg(test)]
    fn display_from(d: protocol::DisplayRequest) -> DisplayRequest {
        match d {
            protocol::DisplayRequest::Background => DisplayRequest::Background,
            protocol::DisplayRequest::Foreground => DisplayRequest::Foreground,
        }
    }

    /// A message and the text of the sealed memory file that goes with
    /// it.
    type Sent<M> = (M, Option<Vec<u8>>);

    /// A text message of `kind` that carries `text`, with its file when
    /// the text is not empty.
    fn text(kind: protocol::TextKind, text: &[u8]) -> Option<Sent<protocol::FromSession>> {
        let bytes = u32::try_from(text.len()).ok()?;
        (bytes <= kind.bytes_max()).then(|| {
            (
                protocol::FromSession::Text { kind, bytes },
                (bytes != 0).then(|| text.to_vec()),
            )
        })
    }

    impl Request {
        /// The session process's message that carries this request to
        /// the compositor, with the text of the sealed memory file that
        /// goes with it. `None` for a value past the protocol's bounds,
        /// which vtium-term's own bounds keep a program from reaching.
        pub fn message(&self) -> Option<Sent<protocol::FromSession>> {
            use protocol::FromSession as M;
            match self {
                Request::Bell => Some((M::Bell, None)),
                Request::Clipboard(bytes) => text(protocol::TextKind::Clipboard, bytes),
                Request::Font(font) => text(
                    protocol::TextKind::Font(font.trial.map(trial_to)),
                    font.name.as_bytes(),
                ),
                Request::Look(look) => text(protocol::TextKind::Look, look.as_bytes()),
                Request::Grid(grid) => Some((
                    M::Resize {
                        cols: extent_to(grid.cols)?,
                        rows: extent_to(grid.rows)?,
                    },
                    None,
                )),
                Request::Display(display) => Some((M::Display(display_to(*display)), None)),
                Request::Blank(blank) => Some((
                    M::Blank(protocol::Blank {
                        timeout: match blank.timeout {
                            None => None,
                            Some(BlankTimeout::Configured) => Some(None),
                            Some(BlankTimeout::Minutes(n)) => Some(Some(n)),
                        },
                        wake: blank.wake,
                    }),
                    None,
                )),
            }
        }

        /// The request that `message`, from a session process, carries,
        /// with `text`, the bytes of the sealed memory file that came with
        /// it. `None` for a message that carries no request, and for a
        /// font's name that is not UTF-8. The tests read a request back
        /// with it; the compositor reads each message itself.
        #[cfg(test)]
        pub fn from_message(message: &protocol::FromSession, text: &[u8]) -> Option<Request> {
            use protocol::FromSession as M;
            use vtium_term::{BlankRequest, FontRequest, GridRequest};
            Some(match *message {
                M::Bell => Request::Bell,
                M::Text {
                    kind: protocol::TextKind::Clipboard,
                    ..
                } => Request::Clipboard(text.to_vec()),
                M::Text {
                    kind: protocol::TextKind::Font(trial),
                    ..
                } => Request::Font(FontRequest {
                    name: std::str::from_utf8(text).ok()?.to_owned(),
                    trial: trial.map(trial_from),
                }),
                M::Text {
                    kind: protocol::TextKind::Look,
                    ..
                } => Request::Look(std::str::from_utf8(text).ok()?.to_owned()),
                M::Resize { cols, rows } => Request::Grid(GridRequest {
                    cols: extent_from(cols),
                    rows: extent_from(rows),
                }),
                M::Display(display) => Request::Display(display_from(display)),
                M::Blank(blank) => Request::Blank(BlankRequest {
                    timeout: blank.timeout.map(|t| match t {
                        None => BlankTimeout::Configured,
                        Some(n) => BlankTimeout::Minutes(n),
                    }),
                    wake: blank.wake,
                }),
                _ => return None,
            })
        }
    }

    impl Answer<'_> {
        /// The compositor's message that carries this answer to a session
        /// process, with the text of the sealed memory file that goes with
        /// it. [`Answer::GridDone`] is `Answered(Grid)`, which ends the
        /// pause a grid request makes. [`Answer::GridWaits`] has none: a
        /// session process stays paused after it sent a grid request until
        /// that `Answered`, so the compositor keeps the search that waits.
        /// `None` too for a name past the protocol's bound.
        pub fn message(&self) -> Option<Sent<protocol::ToSession>> {
            use protocol::ToSession as M;
            let named = |name: &str| u32::try_from(name.len()).ok();
            match self {
                Answer::HoldReplies => Some((M::HoldReplies(true), None)),
                Answer::SendHeldReplies => Some((M::HoldReplies(false), None)),
                Answer::Trial { name, points } => Some((
                    M::Trial {
                        bytes: named(name).filter(|&n| n != 0)?,
                        points: *points,
                    },
                    Some(name.as_bytes().to_vec()),
                )),
                Answer::NoTrial => Some((
                    M::Trial {
                        bytes: 0,
                        points: None,
                    },
                    None,
                )),
                Answer::FontName(name) => {
                    let bytes = named(name)?;
                    Some((
                        M::FontName { bytes },
                        (bytes != 0).then(|| name.as_bytes().to_vec()),
                    ))
                }
                Answer::TrialOutcome { outcome, name } => {
                    let bytes = named(name)?;
                    Some((
                        M::Outcome {
                            outcome: outcome_to(*outcome),
                            bytes,
                        },
                        (bytes != 0).then(|| name.as_bytes().to_vec()),
                    ))
                }
                Answer::GridWaits(_) => None,
                Answer::GridDone => Some((M::Answered(protocol::Asked::Grid), None)),
            }
        }

        /// Folds `message`, from the compositor, onto the answer it
        /// carries, and passes it to `take`. `text` holds the sealed memory
        /// file's bytes that came with it. Gives whether `message` carries
        /// an answer, or why the session refuses it: a name that is not
        /// UTF-8. `Answered` of a font or a display carries no answer: it
        /// only ends the pause its request made, which the session process
        /// keeps itself.
        pub fn fold(
            message: &protocol::ToSession,
            text: &[u8],
            take: &mut dyn FnMut(Answer<'_>),
        ) -> Result<bool, &'static str> {
            use protocol::ToSession as M;
            let name = || std::str::from_utf8(text).map_err(|_| words::FONTS_NAME_UTF);
            match *message {
                M::HoldReplies(true) => take(Answer::HoldReplies),
                M::HoldReplies(false) => take(Answer::SendHeldReplies),
                M::Trial { bytes: 0, .. } => take(Answer::NoTrial),
                M::Trial { points, .. } => take(Answer::Trial {
                    name: name()?,
                    points,
                }),
                M::FontName { .. } => take(Answer::FontName(name()?)),
                M::Outcome { outcome, .. } => take(Answer::TrialOutcome {
                    outcome: outcome_from(outcome),
                    name: name()?,
                }),
                M::Answered(protocol::Asked::Grid) => take(Answer::GridDone),
                _ => return Ok(false),
            }
            Ok(true)
        }
    }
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
                Request::Font(_) | Request::Look(_) => Kind::Font,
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

    // Each request folds onto one message of a session process's and
    // back to the same request, and each answer onto one message of the
    // compositor's and back, but the wait of a grid's search, which the
    // compositor keeps.
    //
    // References:
    // - ADR-1400 D4, the later notes of 2026-12-02 on the requests and on the compositor's messages.
    #[cfg(feature = "session-processes")]
    #[test]
    #[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
    fn each_request_and_answer_crosses_in_its_message_and_back() {
        use vtium_term::{BlankRequest, DisplayRequest, Extent, FontRequest, FontTrial};
        let requests = [
            Request::Bell,
            Request::Clipboard(b"hi".to_vec()),
            Request::Font(FontRequest {
                name: "unscii-8".to_owned(),
                trial: Some(FontTrial::Start { points: Some(12) }),
            }),
            Request::Font(FontRequest {
                name: String::new(),
                trial: Some(FontTrial::Back),
            }),
            Request::Font(FontRequest {
                name: "x".to_owned(),
                trial: None,
            }),
            Request::Look("[look warm]\npalette = nord\n".to_owned()),
            Request::Grid(GridRequest {
                cols: Extent::Cells(80),
                rows: Extent::Display,
            }),
            Request::Grid(GridRequest {
                cols: Extent::Keep,
                rows: Extent::Cells(3),
            }),
            Request::Display(DisplayRequest::Foreground),
            Request::Blank(BlankRequest {
                timeout: Some(BlankTimeout::Minutes(5)),
                wake: true,
            }),
            Request::Blank(BlankRequest {
                timeout: Some(BlankTimeout::Configured),
                wake: false,
            }),
            Request::Blank(BlankRequest {
                timeout: None,
                wake: true,
            }),
        ];
        for request in requests {
            let (message, text) = request.message().unwrap();
            let text = text.unwrap_or_default();
            assert_eq!(
                Request::from_message(&message, &text),
                Some(request.clone()),
                "{message:?}"
            );
        }
        let answers = [
            Answer::HoldReplies,
            Answer::SendHeldReplies,
            Answer::Trial {
                name: "unscii-8",
                points: Some(0),
            },
            Answer::Trial {
                name: "unscii-8",
                points: None,
            },
            Answer::NoTrial,
            Answer::FontName("unscii-8"),
            Answer::FontName(""),
            Answer::GridDone,
            Answer::TrialOutcome {
                outcome: vtium_term::TrialOutcome::Running,
                name: "warm",
            },
            Answer::TrialOutcome {
                outcome: vtium_term::TrialOutcome::TimedOut,
                name: "warm",
            },
            Answer::TrialOutcome {
                outcome: vtium_term::TrialOutcome::Invalid,
                name: "",
            },
        ];
        for answer in answers {
            let (message, text) = answer.message().unwrap();
            let text = text.unwrap_or_default();
            let mut got = Vec::new();
            let folded = Answer::fold(&message, &text, &mut |a| got.push(format!("{a:?}")));
            assert_eq!(folded, Ok(true));
            assert_eq!(got, [format!("{answer:?}")], "{message:?}");
        }
        let waits = Answer::GridWaits(GridRequest {
            cols: Extent::Keep,
            rows: Extent::Keep,
        });
        assert_eq!(waits.message(), None, "the compositor keeps the wait");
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
