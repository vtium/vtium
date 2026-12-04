//! The wire way: a scroll at the bottom line, every row changed at every
//! frame, drawn by vtium's CPU renderer, once as vtium draws it in one
//! process and once across the session process and the compositor. The
//! session process is this binary again, started with the command
//! `wire-session`, which serves its end of the socket on its standard
//! input.
//!
//! On a KMS device the frames are drawn into drm2d's dumb buffers and shown.
//! On the device `memory` they are drawn into buffers in system memory and
//! shown nowhere, so a machine whose display another program holds can
//! still be measured, with no wait for a flip between frames.
//!
//! References:
//! - ADR-1400 D4, "The wire format of the screen, and its cost": the frame in which every row changed, measured at 1920x1080 and 1366x768 in tier 3's 1-vCPU guest, against a budget of 10% over the one-process build.

use std::io::{self, BufReader};
use std::path::Path;
use std::time::Instant;

use vtium_platform::calloop::EventLoop;
use vtium_platform::display::{Buffers, DisplayId, Rect, SwapError};
use vtium_scroll_timing::memory;
use vtium_scroll_timing::stats::summarize;
use vtium_scroll_timing::ways::Way;
use vtium_scroll_timing::wire::{self, Alone, Compositor, Painter, SessionParts};
use vtium_scroll_timing::{Geometry, Unit};
use vtium_session_protocol::Link;
use vtium_term::Age;

use super::{Facts, Measured, Plan, State, cpu_ms, drm2d, turn_until_flipped, turn_until_ready};

/// Runs the wire way of `plan` at `size` with each buffer count, at each
/// cell unifont draws and each whole-row speed: the frame in one process,
/// then the same frames across two processes, and the parts of the second.
pub fn wire_way(
    path: &Path,
    size: Option<(u32, u32)>,
    plan: &Plan,
    facts: &mut Facts,
) -> io::Result<Vec<Measured>> {
    let mut out = Vec::new();
    if !plan.wire {
        return Ok(out);
    }
    for &count in &plan.buffers {
        let mut screen: Box<dyn Screen> = if path == Path::new(MEMORY) {
            let (w, h) =
                size.ok_or_else(|| io::Error::other("the device memory needs --sizes WxH"))?;
            facts.add(
                &format!("memory {w}x{h}, {count} buffers"),
                "drawn into system memory and shown nowhere",
            );
            Box::new(Memory::new(w, h, count))
        } else {
            let buffers = Buffers::new(count as u8)
                .ok_or_else(|| io::Error::other("buffers are 1, 2 or 3"))?;
            let (ev, st, id) = drm2d(path, size, buffers)?;
            let kms = Kms { ev, st, id };
            let (w, h) = kms.size();
            if size.is_some_and(|s| s != (w, h)) {
                return Err(io::Error::other(format!(
                    "drm2d set {w}x{h}, not the mode asked for"
                )));
            }
            facts.add(
                &format!("drm2d {w}x{h}, {count} buffers"),
                format!(
                    "{} at {:.3} Hz",
                    kms.st.drm.name(kms.id).unwrap_or("?"),
                    kms.refresh()
                ),
            );
            Box::new(kms)
        };
        let (w, h) = screen.size();
        for &cell in plan.cells.iter().filter(|&&c| wire::draws(c)) {
            let g = Geometry {
                width: w,
                height: h,
                cell_width: cell.0,
                cell_height: cell.1,
            };
            for &speed in &plan.speeds {
                let run = Run {
                    g,
                    speed,
                    count,
                    refresh: screen.refresh(),
                    plan,
                };
                let alone = run.alone(&mut *screen)?;
                let split = run.split(&mut *screen)?;
                let (a, s) = (alone[0].cpu.median, split[0].cpu.median);
                let over = (s / a.max(1e-9) - 1.0) * 100.0;
                let line =
                    format!("{s:.3} ms across two processes against {a:.3} ms in one, {over:+.1}%");
                eprintln!(
                    "scroll-timing: wire {w}x{h} {}x{} {speed} rows a frame, {count} buffers: {line}",
                    cell.0, cell.1
                );
                facts.add(
                    &format!(
                        "wire {w}x{h} {}x{} {speed} rows a frame {count} buffers",
                        cell.0, cell.1
                    ),
                    line,
                );
                out.extend(alone);
                out.extend(split);
            }
        }
    }
    Ok(out)
}

/// The device that draws into buffers in system memory.
pub const MEMORY: &str = "memory";

/// What draws a frame into a buffer, given its pixels, its stride and its
/// age.
type Draw<'a> = dyn FnMut(&mut [u8], usize, u32) -> io::Result<()> + 'a;

/// Where the frames are drawn and shown.
trait Screen {
    /// The screen's size in pixels.
    fn size(&self) -> (u32, u32);
    /// The display's refresh rate, 0 where nothing is shown.
    fn refresh(&self) -> f64;
    /// Waits until the screen takes a frame.
    fn ready(&mut self) -> io::Result<()>;
    /// Lends a buffer, draws into it with `draw`, which takes its pixels,
    /// its stride and its age, and shows it. Returns the CPU time from the
    /// lend to the show's return, and the time `draw` took.
    fn frame(&mut self, tally: &mut Tally, draw: &mut Draw<'_>) -> io::Result<(f64, f64)>;
}

/// A display of a KMS device, through drm2d.
struct Kms {
    ev: EventLoop<'static, State>,
    st: State,
    id: DisplayId,
}

impl Screen for Kms {
    fn size(&self) -> (u32, u32) {
        self.st.drm.size(self.id).unwrap_or((0, 0))
    }

    fn refresh(&self) -> f64 {
        f64::from(self.st.drm.refresh_mhz(self.id).unwrap_or(0)) / 1000.0
    }

    fn ready(&mut self) -> io::Result<()> {
        turn_until_ready(&mut self.ev, &mut self.st, Some(self.id)).map(|_| ())
    }

    /// Swaps the drawn buffer, and sends a kept frame once its flip lands,
    /// as the redraw's measurement does.
    fn frame(&mut self, tally: &mut Tally, draw: &mut Draw<'_>) -> io::Result<(f64, f64)> {
        let (w, h) = self.size();
        let (ev, st, id) = (&mut self.ev, &mut self.st, self.id);
        let c0 = cpu_ms();
        let mut token = st
            .drm
            .lend(id)
            .ok_or_else(|| io::Error::other("the display lent no buffer"))?;
        let (drawn, d) = token
            .draw(|canvas| {
                tally.pitch = u64::from(canvas.stride);
                let d0 = cpu_ms();
                let drawn = draw(canvas.pixels, canvas.stride as usize, canvas.age);
                (drawn, cpu_ms() - d0)
            })
            .ok_or_else(|| io::Error::other("the token's buffer is gone"))?;
        drawn?;
        let damage = [Rect {
            x: 0,
            y: 0,
            width: w,
            height: h,
        }];
        let swapped = st.drm.swap(token, &damage);
        let mut spent = cpu_ms() - c0;
        tally.commits += 1;
        match swapped {
            Ok(_) => {}
            Err(SwapError::Busy) => {
                tally.busy += 1;
                turn_until_flipped(ev, st, id)?;
                let c2 = cpu_ms();
                if let Err(e) = st.drm.commit(id) {
                    log::warn!("the kept frame's commit failed: {e:?}");
                    tally.refused += 1;
                }
                spent += cpu_ms() - c2;
            }
            Err(e) => {
                log::warn!("a swap failed: {e:?}");
                tally.refused += 1;
            }
        }
        Ok((spent, d))
    }
}

/// Buffers in system memory, drawn in turn and shown nowhere.
struct Memory {
    size: (u32, u32),
    buffers: Vec<Vec<u8>>,
    /// The frame each buffer was last drawn at, if it was.
    drawn: Vec<Option<u64>>,
    frames: u64,
}

impl Memory {
    fn new(width: u32, height: u32, count: u32) -> Memory {
        let bytes = width as usize * 4 * height as usize;
        Memory {
            size: (width, height),
            buffers: (0..count).map(|_| vec![0u8; bytes]).collect(),
            drawn: vec![None; count as usize],
            frames: 0,
        }
    }
}

impl Screen for Memory {
    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn refresh(&self) -> f64 {
        0.0
    }

    fn ready(&mut self) -> io::Result<()> {
        Ok(())
    }

    /// Draws the buffers in turn, each with the age a display would lend
    /// it at: the frames since it was drawn, 0 before its first.
    fn frame(&mut self, tally: &mut Tally, draw: &mut Draw<'_>) -> io::Result<(f64, f64)> {
        let c0 = cpu_ms();
        let at = (self.frames % self.buffers.len() as u64) as usize;
        let age = self.drawn[at].map_or(0, |n| (self.frames - n) as u32);
        let stride = self.size.0 as usize * 4;
        tally.pitch = stride as u64;
        let d0 = cpu_ms();
        draw(&mut self.buffers[at], stride, age)?;
        let d = cpu_ms() - d0;
        self.drawn[at] = Some(self.frames);
        self.frames += 1;
        tally.commits += 1;
        Ok((cpu_ms() - c0, d))
    }
}

/// One measurement's settings.
struct Run<'a> {
    g: Geometry,
    speed: u32,
    count: u32,
    refresh: f64,
    plan: &'a Plan,
}

/// The samples of the frames timed: those after the warmup.
fn timed<T: Copy>(all: &[T], warmup: usize) -> Vec<T> {
    all.iter().skip(warmup).copied().collect()
}

impl Run<'_> {
    /// A row of results named `way`, with `cpu` and `draw` its samples.
    fn row(&self, way: &'static str, cpu: &[f64], draw: &[f64]) -> Measured {
        Measured {
            way,
            size: (self.g.width, self.g.height),
            cell: (self.g.cell_width, self.g.cell_height),
            speed: self.speed,
            unit: Unit::Rows,
            buffers: self.count,
            spare: None,
            frames: cpu.len(),
            cpu: summarize(cpu),
            draw: summarize(draw),
            fps: 0.0,
            refresh: self.refresh,
            counts: [0.0; 4],
            memory: memory::Memory {
                display: 0,
                system: 0,
                added: 0,
            },
            commits: 0,
            busy: 0,
            refused: 0,
        }
    }

    /// The frames as vtium draws them in one process: the head takes the
    /// terminal's snapshot and the renderer draws it. Rows: `term-redraw`,
    /// the whole frame, and `term-snapshot`, the snapshot alone.
    fn alone(&self, screen: &mut dyn Screen) -> io::Result<Vec<Measured>> {
        let g = self.g;
        let mut alone = Alone::new(g);
        let mut painter = Painter::new(g);
        let mut since = Age::NEVER;
        let mut tally = Tally::default();
        let (mut cpu, mut draw, mut take) = (Vec::new(), Vec::new(), Vec::new());
        let mut started = None;
        let total = self.plan.warmup + self.plan.frames;
        for frame in 0..total {
            screen.ready()?;
            if frame == self.plan.warmup {
                started = Some(Instant::now());
            }
            // The program's output is parsed before the frame, as the
            // session parses it between frames.
            if frame > 0 {
                alone.scroller.feed(self.speed);
            }
            let mut took = 0.0;
            let (spent, d) = screen.frame(&mut tally, &mut |pixels, stride, age| {
                let t0 = cpu_ms();
                let (snapshot, upto) = alone.snapshot();
                took = cpu_ms() - t0;
                painter.draw(&snapshot, since, pixels, stride, age)?;
                since = upto;
                Ok(())
            })?;
            cpu.push(spent);
            // The draw's time holds the snapshot's, which is a part of its own.
            draw.push(d - took);
            take.push(took);
        }
        screen.ready()?;
        let elapsed = started.map_or(0.0, |s| s.elapsed().as_secs_f64());
        let w = self.plan.warmup;
        let (cpu, draw, take) = (timed(&cpu, w), timed(&draw, w), timed(&take, w));
        let mut whole = self.row("term-redraw", &cpu, &draw);
        whole.fps = self.plan.frames as f64 / elapsed.max(1e-9);
        whole.counts[3] = f64::from(g.rows());
        whole.memory = memory::needs(g, Way::Redraw, self.count, tally.pitch, 0, Unit::Rows);
        tally.into(&mut whole);
        Ok(vec![whole, self.row("term-snapshot", &take, &take)])
    }

    /// The same frames across two processes. Rows: `wire`, the whole
    /// frame, both processes' parts together; then each part alone.
    fn split(&self, screen: &mut dyn Screen) -> io::Result<Vec<Measured>> {
        let g = self.g;
        let (link, mut child) = wire::spawn(&std::env::current_exe()?, g, self.speed)?;
        let measured = self.compose(screen, link);
        // The compositor's end is closed: the session process writes its
        // report and ends.
        let report = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("the session process has no output"))
            .and_then(|out| wire::read_report(BufReader::new(out)));
        let status = child.wait()?;
        let (rows, parts) = measured?;
        let report = report?;
        if !status.success() {
            return Err(io::Error::other(format!("the session process: {status}")));
        }
        let total = self.plan.warmup + self.plan.frames;
        if report.len() < total {
            return Err(io::Error::other(format!(
                "the session process reported {} frames of {total}",
                report.len()
            )));
        }
        let w = self.plan.warmup;
        let session: Vec<SessionParts> = timed(&report[..total], w);
        let parts: Vec<Parts> = timed(&parts, w);
        let of = |f: fn(&Parts) -> f64| parts.iter().map(f).collect::<Vec<f64>>();
        let whole: Vec<f64> = parts
            .iter()
            .zip(&session)
            .map(|(p, s)| {
                p.frame
                    + p.compositor.receive
                    + p.compositor.read
                    + p.compositor.snapshot
                    + p.drawn
                    + s.total()
            })
            .collect();
        let socket: Vec<f64> = parts
            .iter()
            .zip(&session)
            .map(|(p, s)| p.compositor.receive + p.drawn + s.send + s.drawn)
            .collect();
        let encode: Vec<f64> = session.iter().map(|s| s.encode).collect();
        let pread = of(|p| p.pread);
        let decode = of(|p| (p.compositor.read - p.pread).max(0.0));
        let snapshot = of(|p| p.compositor.snapshot);
        let draw = of(|p| p.draw);
        let mut row = rows;
        row.way = "wire";
        row.cpu = summarize(&whole);
        row.draw = summarize(&draw);
        row.frames = whole.len();
        Ok(vec![
            row,
            self.row("wire-encode", &encode, &encode),
            self.row("wire-socket", &socket, &socket),
            self.row("wire-pread", &pread, &pread),
            self.row("wire-decode", &decode, &decode),
            self.row("wire-snapshot", &snapshot, &snapshot),
        ])
    }

    /// The compositor's frames over `link`: each takes the session
    /// process's frame into the mirror, draws the mirror's snapshot, and
    /// answers `Drawn`. Gives the `wire` row's other columns and each
    /// frame's parts.
    fn compose(&self, screen: &mut dyn Screen, link: Link) -> io::Result<(Measured, Vec<Parts>)> {
        let g = self.g;
        let mut c = Compositor::new(link, g)?;
        c.open()?;
        let mut painter = Painter::new(g);
        let mut since = Age::NEVER;
        let mut tally = Tally::default();
        let mut parts = Vec::new();
        let (mut bytes, mut rows, mut most) = (0u64, 0u64, 0u64);
        let mut started = None;
        let total = self.plan.warmup + self.plan.frames;
        for frame in 0..total {
            screen.ready()?;
            if frame == self.plan.warmup {
                started = Some(Instant::now());
            }
            let (snapshot, upto, compositor) = c.take()?;
            let (spent, d) = screen.frame(&mut tally, &mut |pixels, stride, age| {
                painter.draw(&snapshot, since, pixels, stride, age)?;
                since = upto;
                Ok(())
            })?;
            let drawn = c.drawn()?;
            // The copy alone, apart from the frame, so the read's decode is
            // the rest of it.
            let (pread, copied) = c.pread()?;
            most = most.max(copied);
            if frame >= self.plan.warmup {
                bytes += copied;
                rows += u64::from(compositor.rows);
            }
            parts.push(Parts {
                compositor,
                frame: spent,
                draw: d,
                drawn,
                pread,
            });
        }
        screen.ready()?;
        let elapsed = started.map_or(0.0, |s| s.elapsed().as_secs_f64());
        let n = self.plan.frames.max(1) as f64;
        let mut row = self.row("wire", &[], &[]);
        row.fps = self.plan.frames as f64 / elapsed.max(1e-9);
        row.counts = [0.0, 0.0, bytes as f64 / n, rows as f64 / n];
        row.memory = memory::needs(g, Way::Redraw, self.count, tally.pitch, 0, Unit::Rows);
        // The screen file's rows: the bytes of the longest frame, which a
        // frame in which every row changed writes, each row's record after
        // the one before it.
        row.memory.system = most;
        row.memory.added = row.memory.system;
        tally.into(&mut row);
        Ok((row, parts))
    }
}

/// The compositor's parts of one frame, in milliseconds of its CPU time.
#[derive(Clone, Copy)]
struct Parts {
    compositor: wire::CompositorParts,
    /// From the buffer's lend to the commit's return, the draw included.
    frame: f64,
    draw: f64,
    /// The send of `Drawn`.
    drawn: f64,
    /// The `pread` of the frame's rows alone, timed apart from the frame.
    pread: f64,
}

/// The commits of one measurement.
#[derive(Default)]
struct Tally {
    pitch: u64,
    commits: u32,
    busy: u32,
    refused: u32,
}

impl Tally {
    fn into(self, m: &mut Measured) {
        m.commits = self.commits;
        m.busy = self.busy;
        m.refused = self.refused;
    }
}
