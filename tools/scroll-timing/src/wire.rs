//! The wire way: what the privilege split adds to a frame in which every
//! row changed, against the same frame drawn by vtium as one process.
//!
//! Both sides run vtium's own code on a terminal that scrolls text at its
//! bottom line, so every row changes at every frame. In one process
//! ([`Alone`]), a frame takes the terminal's snapshot and draws it with
//! vtium's CPU renderer. Under the split, a session process ([`Session`],
//! run by [`serve`]) feeds its terminal, writes each frame's rows into its
//! screen file with the encoder, and sends the frame message. The
//! compositor ([`Compositor`]) reads the message, copies the rows out of
//! the screen file with `pread`, checks and decodes them into its mirror,
//! takes the mirror's snapshot and draws it with the same renderer. It
//! then answers `Drawn`, and the session process writes no row again until
//! that answer comes.
//!
//! The renderer draws in vtium's built-in unifont, so the tool needs no
//! font file and draws what a console with no font set draws.
//!
//! Each part is timed on the clock of the thread that runs it: the encode
//! and the session's end of the socket in the session process, and the
//! compositor's end of the socket, the copy, the decode, the snapshot and
//! the draw in the compositor. A frame's cost under the split is the sum of
//! both processes' parts for that frame.
//!
//! References:
//! - ADR-1400 D4, "The wire format of the screen, and its cost": the frame in which every row changed, and the budget of 10% over the one-process build.
//! - ADR-1400 D4, the note of 2026-12-02 on how the compositor reads the screen file: one `pread` of a frame's rows.
//! - ADR-1400 D4, the later note of 2026-12-02 on the compositor's messages: `Drawn`, after which the session process writes rows again.

use std::io::{self, BufRead, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::time::{ClockId, clock_gettime};
use vtium::head::mirror::{Mirror, ScreenFile};
use vtium::term::Snapshot;
use vtium::term::wire::Encoder;
use vtium_font::{Font, Unifont};
use vtium_render::{Config, DrawState, Mapped, Renderer};
use vtium_session_protocol::{self as protocol, FromSession, Got, Layout, Link, ToSession};
use vtium_term::{Age, Terminal};

use crate::Geometry;
use crate::pattern::mix;

/// How long one side waits for the other's next message before the run
/// gives up on it.
pub const BOUND: Duration = Duration::from_secs(5);

/// The scrollback the terminal keeps, in lines. A scroll at the bottom
/// line pushes a line into it at every row fed, as a console's does.
const SCROLLBACK: usize = 1000;

/// The thread's CPU time in milliseconds.
pub fn cpu_ms() -> f64 {
    let t = clock_gettime(ClockId::ThreadCPUTime);
    t.tv_sec as f64 * 1e3 + t.tv_nsec as f64 / 1e6
}

/// Whether the wire way draws cells of `cell`: unifont draws whole
/// multiples of its 8 by 16 cell.
pub fn draws(cell: (u32, u32)) -> bool {
    let (w, h) = cell;
    h >= 16 && h.is_multiple_of(16) && w * 2 == h
}

/// The bytes that write text row `n` at the terminal's bottom line: a new
/// line, then a character in every cell. The characters are printable
/// ASCII, chosen from the row and the column, in runs of a few cells whose
/// foreground color changes, with a background now and then, as a
/// program's colored output looks.
pub fn line(n: i64, cols: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(cols as usize * 2 + 16);
    out.extend_from_slice(b"\r\n");
    let mut col = 0;
    while col < cols {
        let h = mix(n, col);
        let run = 3 + (h % 9) as u32;
        let fg = 31 + (h >> 4) % 7;
        let sgr = match (h >> 8) % 5 {
            0 => format!("\x1b[0;{fg};4{}m", 1 + (h >> 12) % 6),
            1 => format!("\x1b[0;1;{fg}m"),
            _ => format!("\x1b[0;{fg}m"),
        };
        out.extend_from_slice(sgr.as_bytes());
        for c in col..(col + run).min(cols) {
            let ch = b'!' + (mix(n, c) >> 20) as u8 % 94;
            out.push(ch);
        }
        col += run;
    }
    out.extend_from_slice(b"\x1b[0m");
    out
}

/// A terminal of `g`'s grid that scrolls the text of [`line`] at its
/// bottom line, filled with a screen of it.
pub struct Scroller {
    pub term: Terminal,
    cols: u32,
    /// The text row the next line fed writes.
    next: i64,
}

impl Scroller {
    pub fn new(g: Geometry) -> Scroller {
        let mut s = Scroller {
            term: Terminal::new(g.cols() as usize, g.rows() as usize, SCROLLBACK),
            cols: g.cols(),
            next: 0,
        };
        s.feed(g.rows());
        s
    }

    /// Feeds `rows` more lines, which scrolls the screen by as many rows
    /// once it is full.
    pub fn feed(&mut self, rows: u32) {
        for _ in 0..rows {
            let bytes = line(self.next, self.cols);
            let mut at = 0;
            while at < bytes.len() {
                let took = self.term.input(&bytes[at..]);
                if took == 0 {
                    break;
                }
                at += took;
            }
            self.next += 1;
        }
    }
}

/// vtium's CPU renderer in the built-in unifont, for a screen of `g`.
pub struct Painter {
    renderer: Renderer<Unifont>,
    g: Geometry,
}

impl Painter {
    pub fn new(g: Geometry) -> Painter {
        let font = Font::new(Unifont::new(g.cell_height));
        Painter {
            renderer: Renderer::new(font, g.width, g.height, Config::default()),
            g,
        }
    }

    /// Draws `snapshot`'s frame since `since` into `pixels`, a buffer of
    /// the screen's size with lines `stride` bytes apart that holds the
    /// frame `age` frames back, as a display lends it. Returns the cells
    /// drawn.
    pub fn draw(
        &mut self,
        snapshot: &Snapshot,
        since: Age,
        pixels: &mut [u8],
        stride: usize,
        age: u32,
    ) -> io::Result<u32> {
        let frame = snapshot.frame(since);
        let state = DrawState {
            cursor_on: true,
            background: frame.blank_background(),
            ..DrawState::default()
        };
        let mut target = Mapped::new(pixels, self.g.width, self.g.height, stride)
            .ok_or_else(|| io::Error::other("the buffer is smaller than the screen"))?;
        Ok(self
            .renderer
            .draw(&frame, &mut target, age, &state)
            .stats
            .cells)
    }
}

/// A frame drawn by vtium as one process: its snapshot of the terminal and
/// the checkpoint a display keeps after drawing it.
pub struct Alone {
    pub scroller: Scroller,
}

impl Alone {
    pub fn new(g: Geometry) -> Alone {
        Alone {
            scroller: Scroller::new(g),
        }
    }

    /// The terminal's snapshot, as a head takes it for its displays, and
    /// the age a display keeps after drawing it.
    pub fn snapshot(&mut self) -> (Arc<Snapshot>, Age) {
        let term = &mut self.scroller.term;
        let snapshot = Arc::new(Snapshot::take(term));
        (snapshot, term.screen_mut().checkpoint())
    }
}

/// The grid of `g` as the screen file lays it out.
pub fn layout(g: Geometry) -> io::Result<Layout> {
    let side = |n: u32| u16::try_from(n).map_err(|_| io::Error::other("a grid side past u16"));
    Ok(Layout {
        cols: side(g.cols())?,
        rows: side(g.rows())?,
    })
}

/// The session process's side: its terminal and its screen file's encoder.
pub struct Session {
    pub scroller: Scroller,
    encoder: Encoder,
}

/// What the session process spent on one frame, in milliseconds of its
/// thread's CPU time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SessionParts {
    /// Writing the frame's rows into the screen file.
    pub encode: f64,
    /// Sending the frame message.
    pub send: f64,
    /// Reading the compositor's `Drawn`.
    pub drawn: f64,
}

impl SessionParts {
    /// One line of the session process's report.
    pub fn line(&self) -> String {
        format!("{:.6}\t{:.6}\t{:.6}", self.encode, self.send, self.drawn)
    }

    /// The parts a report's line gives.
    pub fn parse(line: &str) -> Option<SessionParts> {
        let mut f = line.split('\t').map(|v| v.parse::<f64>().ok());
        let parts = SessionParts {
            encode: f.next()??,
            send: f.next()??,
            drawn: f.next()??,
        };
        f.next().is_none().then_some(parts)
    }

    /// The parts' sum.
    pub fn total(&self) -> f64 {
        self.encode + self.send + self.drawn
    }
}

impl Session {
    pub fn new(g: Geometry) -> io::Result<Session> {
        Ok(Session {
            scroller: Scroller::new(g),
            encoder: Encoder::new(layout(g)?)?,
        })
    }
}

/// Waits until `link` has a message to read, at most [`BOUND`].
pub fn wait(link: &Link) -> io::Result<()> {
    let mut fds = [PollFd::new(link, PollFlags::IN)];
    let bound = Timespec {
        tv_sec: BOUND.as_secs() as i64,
        tv_nsec: 0,
    };
    match poll(&mut fds, Some(&bound))? {
        0 => Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "the other process sent nothing",
        )),
        _ => Ok(()),
    }
}

/// The command of the tool's binary that runs the session process's
/// side, with `--size WxH --cell WxH --speed N`.
pub const SESSION_COMMAND: &str = "wire-session";

/// Starts the session process: the tool's binary at `exe` with
/// [`SESSION_COMMAND`] for a screen of `g` that scrolls `speed` rows a
/// frame, its end of a new socket as its standard input and its report on
/// its standard output. Gives the compositor's end and the process.
pub fn spawn(exe: &Path, g: Geometry, speed: u32) -> io::Result<(Link, Child)> {
    let (ours, theirs) = Link::pair()?;
    let end = theirs.as_fd().try_clone_to_owned()?;
    drop(theirs);
    let child = Command::new(exe)
        .arg(SESSION_COMMAND)
        .args(["--size", &format!("{}x{}", g.width, g.height)])
        .args(["--cell", &format!("{}x{}", g.cell_width, g.cell_height)])
        .args(["--speed", &speed.to_string()])
        .stdin(Stdio::from(end))
        .stdout(Stdio::piped())
        .spawn()?;
    Ok((ours, child))
}

/// Whether `e` says the compositor closed its end: a send to it, or a
/// read while a frame it never read waits, fails so.
fn closed(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
    )
}

/// Runs the session process's side over `link` until the compositor closes
/// it: passes the screen file, then for each frame feeds `speed` lines,
/// encodes the frame, sends it, and waits for `Drawn`. Writes one line of
/// [`SessionParts`] a frame to `report` once the link closes.
pub fn serve(
    link: &Link,
    session: &mut Session,
    speed: u32,
    report: &mut impl Write,
) -> io::Result<()> {
    let layout = session.encoder.layout();
    link.send_from_session(
        &FromSession::Screen { layout },
        Some(session.encoder.as_fd()),
    )?;
    let mut parts = Vec::new();
    let mut first = true;
    loop {
        // The first frame shows the screen as it was filled; each frame
        // after it scrolls by `speed` rows.
        if !first {
            session.scroller.feed(speed);
        }
        first = false;
        let mut p = SessionParts::default();
        let t0 = cpu_ms();
        let frame = session
            .encoder
            .write(&mut session.scroller.term)
            .map_err(|e| io::Error::other(format!("the encoder: {e}")))?;
        let t1 = cpu_ms();
        // A compositor that closed its end after its last frame ends the
        // run, here as at the read of `Drawn`.
        match link.send_from_session(&FromSession::Frame(frame), None) {
            Err(e) if closed(&e) => break,
            sent => sent?,
        }
        let t2 = cpu_ms();
        p.encode = t1 - t0;
        p.send = t2 - t1;
        wait(link)?;
        let t3 = cpu_ms();
        let got = match link.next_to_session() {
            Err(e) if closed(&e) => break,
            got => got?,
        };
        p.drawn = cpu_ms() - t3;
        match got {
            Got::Message(Ok((ToSession::Drawn { .. }, _))) => parts.push(p),
            Got::Closed => break,
            Got::Nothing => return Err(io::Error::other("no message after the poll")),
            Got::Message(Ok((other, _))) => {
                return Err(io::Error::other(format!(
                    "the compositor sent {other:?}, not Drawn"
                )));
            }
            Got::Message(Err(e)) => {
                return Err(io::Error::other(format!("a message refused: {:?}", e.why)));
            }
        }
    }
    for p in &parts {
        writeln!(report, "{}", p.line())?;
    }
    report.flush()
}

/// The session process's report, one [`SessionParts`] a frame.
pub fn read_report(report: impl BufRead) -> io::Result<Vec<SessionParts>> {
    report
        .lines()
        .map(|l| {
            let l = l?;
            SessionParts::parse(&l)
                .ok_or_else(|| io::Error::other(format!("a report line that reads wrong: {l}")))
        })
        .collect()
}

/// What the compositor spent on one frame's message before it draws, in
/// milliseconds of its thread's CPU time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CompositorParts {
    /// Reading the frame message.
    pub receive: f64,
    /// The mirror's read: the `pread` of the frame's rows, their checks,
    /// and the lines rebuilt from them.
    pub read: f64,
    /// The mirror's snapshot, which the displays draw.
    pub snapshot: f64,
    /// The rows the frame sent.
    pub rows: u16,
}

/// The compositor's side: its end of the link, the screen file it reads,
/// and its mirror of the screen.
pub struct Compositor {
    pub link: Link,
    file: Option<ScreenFile>,
    /// The screen file again, for [`Compositor::pread`]'s copy.
    raw: Option<OwnedFd>,
    mirror: Mirror,
    layout: Layout,
    /// The frame message last read.
    frame: Option<protocol::Frame>,
}

impl Compositor {
    pub fn new(link: Link, g: Geometry) -> io::Result<Compositor> {
        let layout = layout(g)?;
        Ok(Compositor {
            link,
            file: None,
            raw: None,
            mirror: Mirror::new(layout),
            layout,
            frame: None,
        })
    }

    /// Reads the session process's `Screen`, which passes its screen file.
    pub fn open(&mut self) -> io::Result<()> {
        wait(&self.link)?;
        match self.link.next_from_session()? {
            Got::Message(Ok((FromSession::Screen { layout }, Some(fd))))
                if layout == self.layout =>
            {
                self.raw = Some(fd.try_clone()?);
                let file = ScreenFile::open(fd, layout)
                    .map_err(|e| io::Error::other(format!("the screen file: {e:?}")))?;
                self.file = Some(file);
                Ok(())
            }
            other => Err(io::Error::other(format!(
                "the session process's first message: {other:?}"
            ))),
        }
    }

    /// Reads the next frame message, copies and checks its rows into the
    /// mirror, and gives the mirror's snapshot with the age a display keeps
    /// after drawing it. Waits for the message first, untimed.
    pub fn take(&mut self) -> io::Result<(Arc<Snapshot>, Age, CompositorParts)> {
        wait(&self.link)?;
        let mut p = CompositorParts::default();
        let t0 = cpu_ms();
        let got = self.link.next_from_session()?;
        let t1 = cpu_ms();
        let frame = match got {
            Got::Message(Ok((FromSession::Frame(frame), None))) => frame,
            other => {
                return Err(io::Error::other(format!(
                    "the session process sent {other:?}, not a frame"
                )));
            }
        };
        let file = self
            .file
            .as_ref()
            .ok_or_else(|| io::Error::other("a frame before the screen file"))?;
        self.mirror
            .read(file, &frame)
            .map_err(|e| io::Error::other(format!("the mirror refused the frame: {e}")))?;
        let t2 = cpu_ms();
        let (snapshot, age) = self.mirror.snapshot();
        let t3 = cpu_ms();
        p.receive = t1 - t0;
        p.read = t2 - t1;
        p.snapshot = t3 - t2;
        p.rows = frame.end.saturating_sub(frame.first);
        self.frame = Some(frame);
        Ok((snapshot, age, p))
    }

    /// Tells the session process that the frame's rows are copied, so it
    /// may write the file again. Returns the CPU time the send took.
    pub fn drawn(&self) -> io::Result<f64> {
        let t0 = cpu_ms();
        self.link
            .send_to_session(&ToSession::Drawn { owed: false }, None)?;
        Ok(cpu_ms() - t0)
    }

    /// The `pread` alone of the last frame's rows: one call that copies the
    /// same bytes as the mirror's read copies, the records of the frame's
    /// rows from the slot of its first row, timed apart from the frame, so
    /// the read's decode is the rest. Returns the time and the bytes.
    pub fn pread(&self) -> io::Result<(f64, u64)> {
        let (Some(raw), Some(frame)) = (self.raw.as_ref(), self.frame.as_ref()) else {
            return Ok((0.0, 0));
        };
        let slot = protocol::Row::slot_bytes(self.layout.cols) as u64;
        // The screen's rows end the file, one slot each.
        let at =
            self.layout.bytes() - (u64::from(self.layout.rows) - u64::from(frame.first)) * slot;
        let mut bytes = vec![0u8; frame.bytes as usize];
        let t0 = cpu_ms();
        let mut done = 0;
        while done < bytes.len() {
            let n = rustix::io::pread(raw, &mut bytes[done..], at + done as u64)?;
            if n == 0 {
                return Err(io::Error::other("the screen file ended early"));
            }
            done += n;
        }
        Ok((cpu_ms() - t0, done as u64))
    }

    /// The bytes of one row's slot in the screen file.
    pub fn slot_bytes(&self) -> u64 {
        protocol::Row::slot_bytes(self.layout.cols) as u64
    }

    /// The bytes the last frame's rows take in the screen file, as the
    /// frame names them.
    pub fn frame_bytes(&self) -> u64 {
        self.frame.as_ref().map_or(0, |f| u64::from(f.bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vtium_term::Glyph;

    /// A small screen of 8 by 16 cells: 40 columns and 6 rows, with 4
    /// pixel lines of border under the grid.
    const G: Geometry = Geometry {
        width: 320,
        height: 100,
        cell_width: 8,
        cell_height: 16,
    };

    fn buffer(g: Geometry) -> Vec<u8> {
        vec![0x5a; g.line_bytes() * g.height as usize]
    }

    /// The session process's side in a thread, over one end of a new link,
    /// and the compositor on the other end with the screen file open.
    fn split(
        g: Geometry,
        speed: u32,
    ) -> (Compositor, std::thread::JoinHandle<io::Result<Vec<u8>>>) {
        let (ours, theirs) = Link::pair().unwrap();
        let session = std::thread::spawn(move || {
            let mut session = Session::new(g)?;
            let mut report = Vec::new();
            serve(&theirs, &mut session, speed, &mut report)?;
            Ok(report)
        });
        let mut c = Compositor::new(ours, g).unwrap();
        c.open().unwrap();
        (c, session)
    }

    #[test]
    fn a_line_writes_a_character_in_every_cell_of_the_bottom_row() {
        let mut s = Scroller::new(G);
        s.feed(1);
        let snapshot = Snapshot::take(&s.term);
        let frame = snapshot.frame(Age::NEVER);
        for row in 0..G.rows() as usize {
            let blank = frame
                .cells(row)
                .filter(|c| matches!(c.glyph, Glyph::Empty | Glyph::Char(' ')))
                .count();
            assert_eq!(blank, 0, "row {row} has blank cells");
        }
    }

    #[test]
    fn the_wire_draws_what_one_process_draws() {
        for speed in [1, 4] {
            let (mut c, session) = split(G, speed);
            let mut alone = Alone::new(G);
            let (mut wire_painter, mut alone_painter) = (Painter::new(G), Painter::new(G));
            let (mut wire_buf, mut alone_buf) = (buffer(G), buffer(G));
            let (mut wire_since, mut alone_since) = (Age::NEVER, Age::NEVER);
            let stride = G.line_bytes();
            for frame in 0..8 {
                if frame > 0 {
                    alone.scroller.feed(speed);
                }
                let age = u32::from(frame > 0);
                let (snapshot, upto, _) = c.take().unwrap();
                let wire_cells = wire_painter
                    .draw(&snapshot, wire_since, &mut wire_buf, stride, age)
                    .unwrap();
                wire_since = upto;
                c.drawn().unwrap();
                let (snapshot, upto) = alone.snapshot();
                let alone_cells = alone_painter
                    .draw(&snapshot, alone_since, &mut alone_buf, stride, age)
                    .unwrap();
                alone_since = upto;
                assert!(
                    wire_buf == alone_buf,
                    "speed {speed}, frame {frame}: the wire's picture differs"
                );
                // Both draw every cell, so both time the same redraw.
                assert_eq!(
                    wire_cells,
                    G.cols() * G.rows(),
                    "speed {speed}, frame {frame}"
                );
                assert_eq!(alone_cells, wire_cells, "speed {speed}, frame {frame}");
            }
            drop(c);
            session.join().unwrap().unwrap();
        }
    }

    #[test]
    fn every_frame_after_the_first_sends_every_row() {
        for speed in [1, 4, 16] {
            let (mut c, session) = split(G, speed);
            for frame in 0..6 {
                let (_, _, p) = c.take().unwrap();
                assert_eq!(u32::from(p.rows), G.rows(), "speed {speed}, frame {frame}");
                // the copy takes the bytes the frame names: each row's
                // header and cells at least, and far less than its slot
                let (_, bytes) = c.pread().unwrap();
                assert_eq!(bytes, c.frame_bytes());
                let rows = u64::from(G.rows());
                assert!(bytes >= rows * (28 + 8 * u64::from(G.cols())), "{bytes}");
                assert!(bytes * 4 < rows * c.slot_bytes(), "{bytes}");
                c.drawn().unwrap();
            }
            drop(c);
            session.join().unwrap().unwrap();
        }
    }

    #[test]
    fn the_session_reports_one_line_for_each_frame_drawn() {
        let (mut c, session) = split(G, 1);
        for _ in 0..5 {
            c.take().unwrap();
            c.drawn().unwrap();
        }
        drop(c);
        let report = session.join().unwrap().unwrap();
        let parts = read_report(&report[..]).unwrap();
        assert_eq!(parts.len(), 5);
        assert!(parts.iter().all(|p| p.encode > 0.0), "{parts:?}");
        let p = SessionParts {
            encode: 1.25,
            send: 0.5,
            drawn: 0.125,
        };
        assert_eq!(SessionParts::parse(&p.line()), Some(p));
        assert_eq!(SessionParts::parse("1\t2"), None);
        assert_eq!(SessionParts::parse("1\t2\t3\t4"), None);
    }

    #[test]
    fn the_wire_draws_the_cells_unifont_draws() {
        assert!(draws((8, 16)) && draws((16, 32)));
        assert!(!draws((8, 8)) && !draws((10, 20)) && !draws((8, 32)));
    }
}
