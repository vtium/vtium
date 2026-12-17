//! A stand-in compositor drives a real session process, this test binary
//! run again as one, on a test pty, and checks what crosses the socket.

use std::os::fd::{AsFd, OwnedFd};

use rustix::pty::OpenptFlags;
use vtium::head::mirror::Mirror;
use vtium::term::{Input, Snapshot};
use vtium_session_protocol::{
    FromSession, Got, Grid, Layout, Link, Recolor, ScreenFile, Settings, ToSession, write_sealed,
};
use vtium_term::{Age, Key, Mods};

use crate::broker::start::{Account, Program};
use crate::session_process::tests::record;

/// The grid the stand-in compositor sets.
const GRID: Grid = Grid {
    cols: 24,
    rows: 6,
    cell_width: 8,
    cell_height: 16,
};

/// The pictures the stand-in compositor holds, by the session process's
/// id, each as a placement of the whole picture, as the compositor holds
/// them.
#[cfg(feature = "images")]
#[derive(Default)]
struct Held(std::collections::BTreeMap<u32, vtium_image::FramePlacement>);

#[cfg(feature = "images")]
impl Held {
    /// Holds picture `id` of `width` by `height` pixels from `bytes`, four
    /// a pixel, little-endian.
    fn add(&mut self, id: u32, width: u32, height: u32, bytes: &[u8]) {
        let pixels: Vec<u32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_le_bytes(*p))
            .collect();
        let key = u64::from(id);
        let placement = vtium_image::FramePlacement {
            key: vtium_image::PlacementKey::new(key),
            image: vtium_image::ImageKey::new(key),
            row: 0,
            col: 0,
            cols: 0,
            rows: 0,
            x: 0,
            y: 0,
            width,
            height,
            src_x: 0,
            src_y: 0,
            src_width: width,
            src_height: height,
            crop_x: 0,
            crop_y: 0,
            crop_width: width,
            crop_height: height,
            offset_x: 0,
            offset_y: 0,
            drawn_width: u64::from(width),
            drawn_height: u64::from(height),
            cell_width: 1,
            cell_height: 1,
            z: 0,
            layer: vtium_image::Layer::AboveText,
            kind: "picture",
            image_width: width,
            image_height: height,
            opaque: true,
            pixels: vtium_image::Pixels::new(pixels),
            revision: key,
            frame: 1,
            pixel_revision: key,
            animation: None,
            relative: false,
        };
        self.0.insert(id, placement);
    }
}

#[cfg(feature = "images")]
impl vtium::head::mirror::Pictures for Held {
    fn picture(&self, id: u32) -> Option<&vtium_image::FramePlacement> {
        self.0.get(&id)
    }
}

/// A session process on a test pty, with the stand-in compositor's end
/// of its socket and the program's end of the pty.
struct Harness {
    link: Link,
    /// The pty's slave, where the tests write the program's output and
    /// read what reaches the program.
    slave: OwnedFd,
    pidfd: OwnedFd,
    screen: Option<ScreenFile>,
    mirror: Option<Mirror>,
    /// The stand-in answers each frame with `Drawn`.
    answer: bool,
    /// Each picture the session process sent: its size and its bytes.
    pictures: Vec<(u32, u32, Vec<u8>)>,
    /// The pictures the session process sent and has not dropped, which
    /// its frames place.
    #[cfg(feature = "images")]
    held: Held,
    /// The layout of each screen file the session process sent.
    screens: Vec<Layout>,
}

impl Harness {
    /// Starts the session process on a new pty in raw mode, which takes
    /// the pty first, and gives it the grid, [`record`] and the console's
    /// being shown.
    fn start() -> Harness {
        Harness::start_with(&record())
    }

    /// [`Harness::start`] with the settings record `settings`.
    fn start_with(settings: &Settings) -> Harness {
        let master = rustix::pty::openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
        rustix::pty::grantpt(&master).unwrap();
        rustix::pty::unlockpt(&master).unwrap();
        let name = rustix::pty::ptsname(&master, Vec::new()).unwrap();
        let slave = rustix::fs::open(
            name.as_c_str(),
            rustix::fs::OFlags::RDWR | rustix::fs::OFlags::NOCTTY,
            rustix::fs::Mode::empty(),
        )
        .unwrap();
        rustix::fs::fcntl_setfl(&slave, rustix::fs::OFlags::NONBLOCK).unwrap();
        let mut raw = rustix::termios::tcgetattr(&slave).unwrap();
        raw.make_raw();
        rustix::termios::tcsetattr(&slave, rustix::termios::OptionalActions::Now, &raw).unwrap();
        let (link, theirs) = Link::pair().unwrap();
        let (path, args, var) =
            crate::session_process::tests::this_binary("session_process::tests::stand_in", "1");
        let program = Program {
            path,
            arg0: "vtium".into(),
            args,
            clear_env: false,
            env: vec![var],
        };
        let me = Account {
            uid: rustix::process::getuid().as_raw(),
            gid: rustix::process::getgid().as_raw(),
            groups: None,
        };
        let theirs = theirs.as_fd().try_clone_to_owned().unwrap();
        let started = crate::broker::start::spawn(&program, &me, theirs, false).unwrap();
        link.send_to_session(&ToSession::Pty, Some(master.as_fd()))
            .unwrap();
        drop(master);
        let mut harness = Harness {
            link,
            slave,
            pidfd: started.pidfd,
            screen: None,
            mirror: None,
            answer: true,
            pictures: Vec::new(),
            #[cfg(feature = "images")]
            held: Held::default(),
            screens: Vec::new(),
        };
        // the compositor's order: the settings, the display's size and the
        // grid, whether the console shows
        let bytes = settings.encode();
        let file = write_sealed("record", &bytes).unwrap();
        harness
            .link
            .send_to_session(
                &ToSession::Settings {
                    bytes: u32::try_from(bytes.len()).unwrap(),
                    recolor: Recolor::Now,
                },
                Some(file.as_fd()),
            )
            .unwrap();
        // the size in pixels, then the grid and the cell, as the
        // compositor sends them
        for message in [
            ToSession::DisplaySize {
                width: 192,
                height: 96,
            },
            ToSession::Size(GRID),
        ] {
            harness.link.send_to_session(&message, None).unwrap();
        }
        harness.send(&ToSession::Shown(true));
        harness.until(|_, m| matches!(m, FromSession::Screen { .. }));
        harness
    }

    fn send(&self, message: &ToSession) {
        self.link.send_to_session(message, None).unwrap();
    }

    /// Writes `bytes` to the pty as the program's output.
    fn output(&self, bytes: &[u8]) {
        let mut rest = bytes;
        while !rest.is_empty() {
            let n = rustix::io::write(&self.slave, rest).unwrap();
            rest = &rest[n..];
        }
    }

    /// Reads what reaches the program until it holds `want`, bounded so
    /// the test fails instead of hanging.
    fn program_reads(&self, want: &[u8]) -> Vec<u8> {
        let mut got = Vec::new();
        for _ in 0..100 {
            let mut fds = [rustix::event::PollFd::new(
                &self.slave,
                rustix::event::PollFlags::IN,
            )];
            let tick = rustix::event::Timespec {
                tv_sec: 0,
                tv_nsec: 100_000_000,
            };
            if rustix::event::poll(&mut fds, Some(&tick)).unwrap() > 0 {
                let mut buf = [0u8; 256];
                let n = rustix::io::read(&self.slave, &mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
            }
            if got.windows(want.len()).any(|w| w == want) {
                return got;
            }
        }
        panic!("the program read {got:?}, not {want:?}");
    }

    /// Reads the session process's messages, answering each frame with
    /// `Drawn` once the mirror took it, until `done` holds for one. The
    /// wait is bounded so the test fails instead of hanging.
    fn until(&mut self, mut done: impl FnMut(&mut Harness, &FromSession) -> bool) {
        for _ in 0..200 {
            let mut fds = [rustix::event::PollFd::new(
                &self.link,
                rustix::event::PollFlags::IN,
            )];
            let tick = rustix::event::Timespec {
                tv_sec: 0,
                tv_nsec: 50_000_000,
            };
            let _ = rustix::event::poll(&mut fds, Some(&tick));
            loop {
                let (message, fd) = match self.link.next_from_session().unwrap() {
                    Got::Nothing => break,
                    Got::Closed => panic!("the session process closed its socket"),
                    Got::Message(Ok(got)) => got,
                    Got::Message(Err(refused)) => panic!("refused: {:?}", refused.why),
                };
                self.take(&message, fd);
                if done(self, &message) {
                    return;
                }
            }
        }
        panic!("the session process did not send what the test waits for");
    }

    /// Takes a screen file, or a frame into the mirror, answering it.
    fn take(&mut self, message: &FromSession, fd: Option<OwnedFd>) {
        match *message {
            FromSession::Screen { layout } => {
                self.screens.push(layout);
                self.screen = Some(ScreenFile::open(fd.unwrap(), layout).unwrap());
                self.mirror = Some(Mirror::new(layout));
            }
            FromSession::Frame(frame) => {
                let (Some(file), Some(mirror)) = (&self.screen, &mut self.mirror) else {
                    panic!("a frame before a screen file");
                };
                mirror
                    .read(
                        file,
                        &frame,
                        #[cfg(feature = "images")]
                        &self.held,
                    )
                    .unwrap();
                if self.answer {
                    self.send(&ToSession::Drawn { owed: false });
                }
            }
            FromSession::Picture { id, width, height } => {
                let bytes = u64::from(width) * u64::from(height) * 4;
                let pixels = vtium_session_protocol::read_sealed(fd.unwrap(), bytes).unwrap();
                #[cfg(feature = "images")]
                self.held.add(id, width, height, &pixels);
                #[cfg(not(feature = "images"))]
                let _ = id;
                self.pictures.push((width, height, pixels));
            }
            #[cfg(feature = "images")]
            FromSession::PictureGone { id } => {
                assert!(self.held.0.remove(&id).is_some(), "picture {id} was sent");
            }
            _ => {}
        }
    }

    /// The frames the session process sends until it has parsed the
    /// program's output written so far, which ends in a device status
    /// report: the program reads the report's answer, and a copy asked
    /// for after that is answered after any frame that output made.
    fn frames_until_parsed(&mut self) -> usize {
        self.program_reads(b"\x1b[0n");
        self.send(&ToSession::Copy {
            id: 7,
            what: vtium_session_protocol::CopyWhat::Selection,
        });
        let mut frames = 0;
        self.until(|_, m| {
            frames += usize::from(matches!(m, FromSession::Frame(_)));
            matches!(m, FromSession::Text { .. })
        });
        frames
    }

    /// What reaches the program in 300 ms, and the frames the session
    /// process sends meanwhile, which the stand-in leaves unanswered.
    #[expect(
        clippy::disallowed_methods,
        reason = "a test waits on the host's clock"
    )]
    fn quiet(&mut self) -> (Vec<u8>, usize) {
        let end = std::time::Instant::now() + std::time::Duration::from_millis(300);
        let (mut read, mut frames) = (Vec::new(), 0);
        while std::time::Instant::now() < end {
            let mut buf = [0u8; 256];
            if let Ok(n) = rustix::io::read(&self.slave, &mut buf) {
                read.extend_from_slice(&buf[..n]);
            }
            while let Got::Message(Ok((message, fd))) = self.link.next_from_session().unwrap() {
                frames += usize::from(matches!(message, FromSession::Frame(_)));
                drop(fd);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        (read, frames)
    }

    /// The screen the mirror holds now.
    fn mirrored(&mut self) -> Option<std::sync::Arc<Snapshot>> {
        self.mirror.as_mut().map(|m| m.snapshot().0)
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = rustix::process::pidfd_send_signal(&self.pidfd, rustix::process::Signal::KILL);
    }
}

/// Where `got` draws otherwise than `want`: each row's cells and size,
/// the cursor where it shows, reverse video and the palette.
fn differs(want: &Snapshot, got: &Snapshot) -> Option<String> {
    let (want, got) = (want.frame(Age::NEVER), got.frame(Age::NEVER));
    if want.rows() != got.rows() {
        return Some(format!("rows {} and {}", want.rows(), got.rows()));
    }
    for row in 0..want.rows() {
        let (a, b): (Vec<_>, Vec<_>) = (want.cells(row).collect(), got.cells(row).collect());
        if a != b || want.size(row) != got.size(row) {
            return Some(format!("row {row}: {a:?} and {b:?}"));
        }
    }
    let shown = |f: &vtium_term::Frame<'_>| {
        let c = f.cursor();
        c.visible.then_some(c)
    };
    if shown(&want) != shown(&got) {
        return Some(format!("cursor {:?} and {:?}", shown(&want), shown(&got)));
    }
    if want.reverse() != got.reverse() || want.palette() != got.palette() {
        return Some("reverse video or the palette".to_owned());
    }
    None
}

/// What a vtium that runs as one process draws for `output`, with the
/// same settings and grid.
fn one_process(output: &[u8]) -> Snapshot {
    let mut one = vtium::term::Local::from_record(
        &record(),
        (usize::from(GRID.cols), usize::from(GRID.rows)),
        crate::clock(),
    );
    one.feed(output);
    Snapshot::take(&one.term().terminal)
}

/// The program's output the tests write: styles and colors, a wide
/// character, a link, a line feed into the next row, a color the program
/// sets, and the cursor moved.
const OUTPUT: &[u8] = b"\x1b[1;31mred\x1b[0m \xe4\xb8\x96\xe7\x95\x8c \x1b]8;;x:a\x1b\\link\x1b]8;;\x1b\\\r\n\x1b[4;38;2;1;2;3mrgb\x1b[0m\x1b]4;1;rgb:10/20/30\x1b\\\x1b[3;5H";

// ADR-1400 D4, "One process for each session": a session process runs
// its console's terminal. Under its own filter, it reads the program's
// output from the pty, writes each frame into its screen file and sends
// it, and the compositor's mirror of that file draws what a vtium that
// runs as one process draws for the same bytes.
#[test]
fn a_session_process_draws_what_one_process_draws_for_the_same_output() {
    let mut harness = Harness::start();
    harness.output(OUTPUT);
    let want = one_process(OUTPUT);
    let mut last = None;
    harness.until(|h, m| {
        if !matches!(m, FromSession::Frame(_)) {
            return false;
        }
        let got = h.mirrored().unwrap();
        last = differs(&want, &got);
        last.is_none()
    });
    assert_eq!(last, None);
}

// A session process sends its first screen file only once the compositor
// set the console's grid, and lays it out for that grid, though its pty
// holds another: the compositor refuses a screen file for any grid but
// the one it set. The compositor sends the settings first, then the grid.
//
// References:
// - ADR-1400 D4, the later note of 2026-12-02 on a restarted session process: the first screen file waits for the compositor's grid.
#[test]
fn a_session_process_lays_its_first_screen_file_out_for_the_grid_it_is_sent() {
    let mut harness = Harness::start();
    harness.output(b"first\r\n");
    harness.until(|_, m| matches!(m, FromSession::Frame(_)));
    let grid = Layout {
        cols: GRID.cols,
        rows: GRID.rows,
    };
    assert_eq!(
        harness.screens,
        [grid],
        "one screen file, for the grid sent"
    );
}

// ADR-1400 D4, "One process for each session": a key crosses to the
// session process after the keymap, and the session process turns it
// into the bytes its terminal's modes ask for: the cursor keys follow
// DECCKM, which the program sets.
#[test]
fn a_key_reaches_the_pty_as_the_programs_modes_ask() {
    let harness = Harness::start();
    let up = Key::press(0xff52, 0, Mods::empty(), None);
    let send = |key: &Key| {
        let (message, _) = Input::Key(key).message().unwrap();
        harness.send(&message);
    };
    // the session takes keys once its settings came, which a device
    // status report's answer shows
    harness.output(b"\x1b[5n");
    harness.program_reads(b"\x1b[0n");
    send(&up);
    harness.program_reads(b"\x1b[A");
    harness.output(b"\x1b[?1h\x1b[5n");
    harness.program_reads(b"\x1b[0n");
    send(&up);
    harness.program_reads(b"\x1bOA");
    // Backspace sends DEL, as the record's backspace-delete asks
    let backspace = Key::press(0xff08, 0xff08, Mods::empty(), None);
    send(&backspace);
    harness.program_reads(b"\x7f");
}

// The session process folds a pointer report against the grid of the
// latest `Size`: a cell past a grid that grew is kept, and a cell past
// a grid that shrank is refused whole, so the program reads the first
// and never the second. The program turns on SGR mouse reports, which
// show each report that reaches it.
//
// References:
// - ADR-1400 D4, the later note of 2026-12-02 on the input: a cell past the console's grid is refused.
#[test]
fn the_session_process_folds_a_pointer_against_the_grid_of_the_latest_size() {
    let harness = Harness::start();
    let press = |col, row| {
        harness.send(&ToSession::Pointer(vtium_session_protocol::Pointer {
            action: vtium_session_protocol::PointerAction::Press,
            button: vtium_session_protocol::PointerButton::Left,
            col,
            row,
            x: 0,
            y: 0,
            mods: 0,
        }));
    };
    let size = |cols, rows| {
        harness.send(&ToSession::Size(Grid { cols, rows, ..GRID }));
    };
    harness.output(b"\x1b[?1000h\x1b[?1006h\x1b[5n");
    harness.program_reads(b"\x1b[0n");
    // column 28 and row 7 lie past the 24x6 grid of the start, and
    // inside the grid of 30x8
    size(30, 8);
    press(28, 7);
    assert_eq!(harness.program_reads(b"M"), b"\x1b[<0;29;8M");
    // the grid shrinks to 12x3: a cell past it is refused, and one
    // inside it, sent after, is the only report the program reads
    size(12, 3);
    press(20, 1);
    press(11, 2);
    assert_eq!(harness.program_reads(b"M"), b"\x1b[<0;12;3M");
}

// A frame waits for the compositor's `Drawn`: the session process
// writes no row again until the compositor copied the last frame's rows
// out, and the output in between goes with the next frame.
//
// References:
// - ADR-1400 D4, the later note of 2026-12-02 on the compositor's messages: no row is written again until `Drawn`.
#[test]
fn a_session_process_sends_no_frame_until_the_last_is_drawn() {
    let mut harness = Harness::start();
    harness.answer = false;
    harness.until(|_, m| matches!(m, FromSession::Frame(_)));
    // the session parsed the output once the program reads the answer to
    // its status report, and a copy answered after that comes after any
    // frame the output made
    harness.output(b"ab\x1b[5n");
    assert_eq!(
        harness.frames_until_parsed(),
        0,
        "a frame while the last waits for its Drawn"
    );
    // once drawn, the output that waited goes with the next frame
    let want = one_process(b"ab\x1b[5n");
    harness.answer = true;
    harness.send(&ToSession::Drawn { owed: false });
    harness.until(|h, m| {
        matches!(m, FromSession::Frame(_)) && differs(&want, &h.mirrored().unwrap()).is_none()
    });
}

// The session's timers bound the loop's wait: a synchronized update that
// never ends holds its frame back until mode 2026's time limit, the
// record's 200 ms, runs out, and the screen it held then shows with no
// other event to wake the loop.
//
// References:
// - ADR-1401 D2: the hold of a synchronized update and its time limit.
#[test]
fn a_synchronized_update_that_never_ends_shows_once_its_time_runs_out() {
    let mut harness = Harness::start();
    let output = b"\x1b[?2026hheld";
    harness.output(output);
    let want = one_process(output);
    harness.until(|h, m| {
        matches!(m, FromSession::Frame(_)) && differs(&want, &h.mirrored().unwrap()).is_none()
    });
}

// While a synchronized update holds the screen back, the session process
// sends no frame, and the update's end sends the screen it held.
//
// References:
// - ADR-1400 D4, the note of 2026-12-02 on a frame: no frame while mode 2026 holds an update back.
#[test]
fn a_synchronized_update_sends_its_screen_at_its_end() {
    let mut harness = Harness::start_with(&Settings {
        sync_timeout_ms: 10_000,
        ..record()
    });
    harness.output(b"\x1b[5n");
    harness.frames_until_parsed();
    harness.output(b"\x1b[?2026hheld\x1b[5n");
    assert_eq!(
        harness.frames_until_parsed(),
        0,
        "a frame while the update holds"
    );
    harness.output(b"\x1b[?2026l");
    let want = one_process(b"\x1b[?2026hheld\x1b[?2026l");
    harness.until(|h, m| {
        matches!(m, FromSession::Frame(_)) && differs(&want, &h.mirrored().unwrap()).is_none()
    });
}

// Every finished frame of a synchronized update reaches the compositor,
// in order, and the program's output after it waits until no display
// owes it. Update A ends while the frame before it waits for its `Drawn`,
// and the `Drawn` of that frame lets nothing through: the next frame is
// A's, and says that it ends an update. While the compositor says that a
// display owes it, the session process sends no frame, even for a change
// that is not output, and the program's status report after A's end gets
// no answer. Once no display owes A, the report is answered and update
// B's frame follows.
//
// References:
// - ADR-1401 D2, the later note of 2026-12-03: every finished frame of a synchronized update is drawn under session processes too.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "a test waits on the host's clock"
)]
fn a_finished_frame_holds_the_output_after_it_until_no_display_owes_it() {
    let mut harness = Harness::start_with(&Settings {
        sync_timeout_ms: 10_000,
        ..record()
    });
    harness.output(b"\x1b[5n");
    harness.frames_until_parsed();
    // a frame the compositor has not drawn yet
    harness.answer = false;
    harness.output(b"x");
    harness.until(|_, m| matches!(m, FromSession::Frame(f) if !f.ended));
    let a = b"x\x1b[?2026h\x1b[HA\x1b[?2026l";
    let b = b"\x1b[5n\x1b[?2026h\x1b[HB\x1b[?2026l";
    harness.output(&a[1..]);
    harness.output(b);
    // the session process reads and parses the output up to A's end
    std::thread::sleep(std::time::Duration::from_millis(200));
    harness.send(&ToSession::Drawn { owed: false });
    let mut ended = None;
    harness.until(|_, m| match m {
        FromSession::Frame(f) => {
            ended = Some(f.ended);
            true
        }
        _ => false,
    });
    assert_eq!(ended, Some(true), "A's frame ends its update");
    assert_eq!(
        differs(&one_process(a), &harness.mirrored().unwrap()),
        None,
        "A's frame comes next"
    );
    harness.send(&ToSession::Drawn { owed: true });
    // a change that is not output, which would send a frame
    #[cfg(feature = "scroll-pan")]
    harness.send(&ToSession::Reach { above: 2 });
    let (read, frames) = harness.quiet();
    assert!(
        !read.windows(4).any(|w| w == b"\x1b[0n"),
        "the output after A waits while a display owes A"
    );
    assert_eq!(frames, 0, "no frame while a display owes A");
    harness.answer = true;
    harness.send(&ToSession::Drawn { owed: false });
    harness.program_reads(b"\x1b[0n");
    // B's update writes over A's
    let want = one_process(b"x\x1b[HB");
    harness.until(|h, m| match m {
        FromSession::Frame(f) if differs(&want, &h.mirrored().unwrap()).is_none() => {
            assert!(f.ended, "B's frame ends its update");
            true
        }
        _ => false,
    });
}

// A program's `CSI 16 ; n ]` changes no cell, and the session process
// still sends a frame for it, which carries the cursor's new blink
// interval to the compositor; a reset takes the interval away again.
//
// References:
// - ADR-1400 D4, the later note of 2026-12-02 on the overlay row and the blink: a frame carries the interval.
#[test]
fn a_blink_interval_alone_sends_a_frame_that_carries_it() {
    let mut harness = Harness::start();
    harness.output(b"\x1b[5n");
    harness.frames_until_parsed();
    harness.output(b"\x1b[16;250]");
    harness.until(|_, m| matches!(m, FromSession::Frame(f) if f.cursor_blink_ms == Some(250)));
    harness.output(b"\x1bc");
    harness.until(|_, m| matches!(m, FromSession::Frame(f) if f.cursor_blink_ms.is_none()));
}

// A program that turns on mouse tracking or asks that Shift reach its
// mouse reports changes no cell, and the session process still sends a
// frame that carries the mode, so the compositor routes the pointer's
// events to the program before the program draws anything.
//
// References:
// - ADR-1400 D4, the later note of 2026-12-02 on a restarted session process: a frame goes when a flag it carries changed.
#[test]
fn a_mode_change_alone_sends_a_frame_that_carries_it() {
    use vtium_session_protocol::MouseTracking;
    let mut harness = Harness::start();
    harness.output(b"\x1b[5n");
    harness.frames_until_parsed();
    harness.output(b"\x1b[?1000h");
    harness.until(|_, m| matches!(m, FromSession::Frame(f) if f.tracking == MouseTracking::Normal));
    harness.output(b"\x1b[>1s");
    harness.until(|_, m| matches!(m, FromSession::Frame(f) if f.captures_shift));
    harness.output(b"\x1b[?1000l");
    harness.until(|_, m| matches!(m, FromSession::Frame(f) if f.tracking == MouseTracking::Off));
}

// A session process whose settings record has `smooth-scroll` on starts
// its terminal's DECSCLM set, so DECRQM answers 1, and its frames carry
// the state. `CSI ? 4 l` changes no cell, and the session process still
// sends a frame that carries jump scroll, which DECRQM then answers with
// 2. A record with the key off starts reset. A build without smooth
// scrolling answers 4, permanently reset, whatever the record says, and
// its frames never ask for a slide.
//
// References:
// - ADR-1310 D8: the key sets DECSCLM's start, and DECRQM answers the console's state.
// - ADR-1400 D4, "One process for each session": the terminal's settings cross as one record, and a frame goes when a flag it carries changed.
// covers: DEC-4
#[test]
fn a_session_process_starts_decsclm_from_the_record_and_its_frames_carry_it() {
    let on = cfg!(feature = "smooth-scroll");
    let answer = |state: u8| format!("\x1b[?4;{}$y", if on { state } else { 4 });
    let mut harness = Harness::start_with(&Settings {
        smooth_scroll: true,
        ..record()
    });
    harness.output(b"\x1b[?4$p");
    harness.program_reads(answer(1).as_bytes());
    harness.output(b"x");
    harness.until(|_, m| matches!(m, FromSession::Frame(f) if f.smooth_scroll == on));
    harness.output(b"\x1b[?4l");
    if on {
        harness.until(|_, m| matches!(m, FromSession::Frame(f) if !f.smooth_scroll));
    }
    harness.output(b"\x1b[?4$p");
    harness.program_reads(answer(2).as_bytes());
    let off = Harness::start();
    off.output(b"\x1b[?4$p");
    off.program_reads(answer(2).as_bytes());
}

// A font request keeps the program's output back until the compositor's
// `Answered`, so a query that follows it is answered after the
// compositor carried the request out.
//
// References:
// - ADR-1400 D4, the later note of 2026-12-02 on the compositor's messages: a session process stays paused until `Answered`.
#[test]
fn a_font_request_holds_the_output_until_it_is_answered() {
    let mut harness = Harness::start_with(&Settings {
        font_ops: true,
        ..record()
    });
    harness.output(b"\x1b[5n");
    harness.frames_until_parsed();
    harness.output(b"\x1b]50;unscii-8\x07\x1b[5n");
    harness.until(|_, m| {
        matches!(
            m,
            FromSession::Text {
                kind: vtium_session_protocol::TextKind::Font(None),
                bytes: 8
            }
        )
    });
    for _ in 0..2 {
        harness.send(&ToSession::Copy {
            id: 1,
            what: vtium_session_protocol::CopyWhat::Selection,
        });
        harness.until(|_, m| matches!(m, FromSession::Text { .. }));
    }
    let mut buf = [0u8; 16];
    let waiting = rustix::io::read(&harness.slave, &mut buf);
    assert_eq!(
        waiting,
        Err(rustix::io::Errno::AGAIN),
        "the query was answered early"
    );
    harness.send(&ToSession::Answered(vtium_session_protocol::Asked::Font));
    harness.program_reads(b"\x1b[0n");
}

/// The real image helper, as the workspace's build leaves it beside the
/// test binaries.
#[cfg(feature = "images")]
fn image_helper() -> vtium_platform::image_helper::Program {
    let exe = std::env::current_exe().unwrap();
    let path = exe
        .parent()
        .and_then(std::path::Path::parent)
        .unwrap()
        .join("vtium-image");
    assert!(
        path.exists(),
        "{} is not built: cargo build -p vtium-image-helper",
        path.display()
    );
    vtium_platform::image_helper::Program::open(&path).unwrap()
}

// ADR-1400 D4, "One process for each session": a session process talks to
// its console's image helper. Under its own filter, a session process
// whose program sends a PNG, which only the helper decodes, asks the
// compositor for a helper, takes the socket of a real helper that the
// compositor passes on, and sends the decoded picture before the frame
// that places it. The program reads kitty's OK.
#[cfg(feature = "images")]
#[test]
fn a_session_process_decodes_a_png_through_the_image_helper_it_was_passed() {
    if let Some(why) = vtium_testscript::qemu_without_seccomp() {
        eprintln!("skipped: {why}");
        return;
    }
    let mut harness = Harness::start();
    harness.send(&ToSession::Offer(vtium_session_protocol::Offer {
        limit: 1 << 20,
        sixel: false,
        kitty: true,
        cell_width: GRID.cell_width,
        cell_height: GRID.cell_height,
    }));
    // a PNG of two opaque pixels, red and then green
    harness.output(b"\x1b_Ga=T,f=100,i=1;iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAADklEQVR4nGP4z8DwHwQBEPgD/U6VwW8AAAAASUVORK5CYII=\x1b\\");
    harness.until(|_, m| matches!(m, FromSession::ImageHelper));
    let me = vtium_platform::image_helper::Account {
        uid: rustix::process::getuid().as_raw(),
        gid: rustix::process::getgid().as_raw(),
        groups: None,
    };
    let helper =
        vtium_platform::image_helper::start(&image_helper(), &me, 1 << 20, 1 << 20, None).unwrap();
    harness
        .link
        .send_to_session(
            &ToSession::ImageHelper {
                started: true,
                files: false,
            },
            Some(helper.socket.as_fd()),
        )
        .unwrap();
    drop(helper.socket);
    harness.until(|h, _| !h.pictures.is_empty());
    let red = 0xffff_0000_u32.to_le_bytes();
    let green = 0xff00_ff00_u32.to_le_bytes();
    assert_eq!(
        harness.pictures,
        [(2, 1, [red, green].concat())],
        "the decoded picture"
    );
    harness.program_reads(b"\x1b_Gi=1;OK\x1b\\");
}

/// The pictures a kitty program and an iTerm2 program are offered, with
/// the image helper's socket passed on when one asks.
#[cfg(feature = "images")]
const OFFER: vtium_session_protocol::Offer = vtium_session_protocol::Offer {
    limit: 1 << 20,
    sixel: true,
    kitty: true,
    cell_width: GRID.cell_width,
    cell_height: GRID.cell_height,
};

#[cfg(feature = "images")]
const RED: u32 = 0xffff_0000;
#[cfg(feature = "images")]
const GREEN: u32 = 0xff00_ff00;
#[cfg(feature = "images")]
const BLUE: u32 = 0xff00_00ff;

/// Reads the session process's frames until the picture they place has
/// shown `colors` in turn, each told by its first pixel. The wait is
/// bounded, so a picture that stays on one frame fails the test.
#[cfg(feature = "images")]
fn shows_in_turn(harness: &mut Harness, colors: &[u32]) {
    let mut shown: Vec<u32> = Vec::new();
    harness.until(|h, m| {
        if !matches!(m, FromSession::Frame(_)) {
            return false;
        }
        let snapshot = h.mirrored().unwrap();
        let frame = snapshot.frame(Age::NEVER);
        if let Some(p) = frame.placements().first()
            && shown.last() != p.pixels.as_slice().first()
        {
            shown.extend(p.pixels.as_slice().first());
        }
        shown.windows(colors.len()).any(|w| w == colors)
    });
}

// A kitty animation plays in a session process, as in a vtium that runs
// as one process. The session's clock learns the picture from the frame
// that places it, wakes the loop at each frame's gap and moves the
// animation on, and each frame the session process sends then places the
// picture of the frame the clock chose. The compositor draws red, green
// and blue in turn, and red again as the animation loops. The program
// sends what VT page 71 sends, with shorter gaps.
//
// References:
// - ADR-1102 D3: the clock plays the images the last frame placed, and the loop wakes for its next frame.
// - ADR-1400 D4, "One process for each session": the session process runs its console's terminal.
// covers: image.kitty-animation
#[cfg(feature = "images")]
#[test]
fn a_kitty_animation_plays_in_a_session_process() {
    let mut harness = Harness::start();
    harness.send(&ToSession::Offer(OFFER));
    harness.output(
        concat!(
            "\x1b_Ga=T,i=1,q=2,f=24,s=2,v=1;/wAA/wAA\x1b\\",
            "\x1b_Ga=f,i=1,q=2,f=24,s=2,v=1,z=50;AP8AAP8A\x1b\\",
            "\x1b_Ga=f,i=1,q=2,f=24,s=2,v=1,z=50;AAD/AAD/\x1b\\",
            "\x1b_Ga=a,i=1,q=2,r=1,z=50\x1b\\",
            "\x1b_Ga=a,i=1,q=2,s=3,v=1\x1b\\",
        )
        .as_bytes(),
    );
    shows_in_turn(&mut harness, &[RED, GREEN, BLUE, RED]);
}

// An iTerm2 program's animated GIF plays in a session process too. The
// image helper decodes its frames, the store keeps them as it keeps a
// kitty animation's, and the same clock plays them: red and blue in turn,
// 50 ms each, for ever.
//
// References:
// - ADR-1103 D2: an iTerm2 picture's animated GIF, kept as a kitty animation is.
// - ADR-1102 D3: the clock plays the images the last frame placed.
#[cfg(feature = "images")]
#[test]
fn an_animated_gif_plays_in_a_session_process() {
    if let Some(why) = vtium_testscript::qemu_without_seccomp() {
        eprintln!("skipped: {why}");
        return;
    }
    let mut harness = Harness::start();
    harness.send(&ToSession::Offer(OFFER));
    // a GIF of two frames of 2 by 1 pixels, red and then blue, 50 ms each,
    // that loops for ever
    let gif = "R0lGODlhAgABAIEAAP8AAAAAAAAAAAAAACH/C05FVFNDQVBFMi4wAwEAAAAh+QQEBQAAACwAAAAAAgABAAAIBQABAAgIACH5BAQFAAAALAAAAAACAAEAgQAA/wAAAAAAAAAAAAgFAAEACAgAOw==";
    harness.output(format!("\x1b]1337;File=inline=1;size=109:{gif}\x07").as_bytes());
    harness.until(|_, m| matches!(m, FromSession::ImageHelper));
    let me = vtium_platform::image_helper::Account {
        uid: rustix::process::getuid().as_raw(),
        gid: rustix::process::getgid().as_raw(),
        groups: None,
    };
    let helper =
        vtium_platform::image_helper::start(&image_helper(), &me, 1 << 20, 1 << 20, None).unwrap();
    harness
        .link
        .send_to_session(
            &ToSession::ImageHelper {
                started: true,
                files: false,
            },
            Some(helper.socket.as_fd()),
        )
        .unwrap();
    drop(helper.socket);
    shows_in_turn(&mut harness, &[RED, BLUE, RED, BLUE]);
}

// A program's trial of a look crosses to the compositor with the look's
// text whether font operations are on or off, and keeps the program's
// output back until the compositor's `Answered`, as a font request does.
// The compositor's outcome then reaches the terminal, whose `trial:?`
// reports it.
//
// References:
// - The UI spec's rules on every screen, rules 4 and 5: Use asks for the one trial through the terminal, allow-font-ops stops no trial, and `trial:?` reads its outcome.
// - ADR-1400 D4, the later note of 2026-12-02 on the compositor's messages: a session process stays paused until `Answered`.
#[test]
fn a_look_s_trial_crosses_and_its_outcome_reaches_the_terminal() {
    let mut harness = Harness::start();
    harness.output(b"\x1b[5n");
    harness.frames_until_parsed();
    // "[look warm]\npalette = nord\n"
    harness
        .output(b"\x1b]50;trial:look:W2xvb2sgd2FybV0KcGFsZXR0ZSA9IG5vcmQK\x07\x1b]50;trial:?\x07");
    harness.until(|_, m| {
        matches!(
            m,
            FromSession::Text {
                kind: vtium_session_protocol::TextKind::Look,
                bytes: 27
            }
        )
    });
    let mut buf = [0u8; 16];
    let waiting = rustix::io::read(&harness.slave, &mut buf);
    assert_eq!(
        waiting,
        Err(rustix::io::Errno::AGAIN),
        "the query was answered early"
    );
    let name = write_sealed("name", b"warm").unwrap();
    harness
        .link
        .send_to_session(
            &ToSession::Outcome {
                outcome: vtium_session_protocol::TrialOutcome::Running,
                bytes: 4,
            },
            Some(name.as_fd()),
        )
        .unwrap();
    harness.send(&ToSession::Answered(vtium_session_protocol::Asked::Font));
    harness.program_reads(b"\x1b]50;trial:running:warm\x07");
}
