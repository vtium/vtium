//! Draw only the visible part of the picture. The screen guard drops
//! before the raw mode guard, while the signals that end the viewer are
//! still blocked.
//!
//! References:
//! - ADR-1010 D5–D6: fonts, scrolling and leaving the view.

use crate::{Options, Picture, words};
use nix::sys::signal::{SigSet, Signal};
use nix::sys::signalfd::SignalFd;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::termios::{tcgetpgrp, tcgetwinsize};
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::AsFd;
use vtium_config_terminal::{
    query, raw,
    reply::{self, Reply},
};

// Even on one terminal the shell can open stdin read-only.
struct Query<'a> {
    reader: raw::Timed<'a>,
    writer: &'a File,
}

impl Read for Query<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.reader.read(buf)
    }
}
impl Write for Query<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.writer.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }
}

fn original_font(tty: &File, writer: &File) -> io::Result<Option<String>> {
    let deadline = raw::deadline();
    let mut timed = Query {
        reader: raw::Timed::new(tty.as_fd(), deadline),
        writer,
    };
    let id = raw::ask(&mut timed, query::XTVERSION, deadline)?;
    if !id.version().is_some_and(reply::is_vtium) || id.attributes.is_none() {
        return Ok(None);
    }
    let answer = raw::ask(&mut timed, b"\x1b]50;?\x1b\\", deadline)?;
    if answer.attributes.is_none() {
        return Ok(None);
    }
    Ok(answer.replies.into_iter().find_map(|r| match r {
        Reply::Font(name)
            if !name.is_empty()
                && !name.contains(char::is_control)
                && !name.starts_with("trial:")
                && !name.starts_with(['?', '#']) =>
        {
            Some(name)
        }
        _ => None,
    }))
}

struct View<'a> {
    tty: &'a File,
    input: &'a File,
    original: Option<String>,
}

impl Drop for View<'_> {
    fn drop(&mut self) {
        if let Some(name) = &self.original {
            let _ = write!(self.tty, "\x1b]50;{name}\x1b\\");
        }
        let _ = self.tty.write_all(b"\x1b[0m\x1b[?25h\x1b[?1049l");
    }
}

enum Key {
    Exit,
    Next,
    Previous,
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    Redraw,
}

fn key(tty: &mut &File, signals: &SignalFd) -> io::Result<Key> {
    // Esc can be a key by itself or the start of a cursor key.
    let mut bytes = Vec::with_capacity(8);
    let timeout = Timespec {
        tv_sec: 0,
        tv_nsec: 80_000_000,
    };
    loop {
        let mut fds = [
            PollFd::new(*tty, PollFlags::IN),
            PollFd::new(signals, PollFlags::IN),
        ];
        if poll(&mut fds, (!bytes.is_empty()).then_some(&timeout))? == 0 {
            return Ok(if bytes == b"\x1b" {
                Key::Exit
            } else {
                Key::Redraw
            });
        }
        if !fds[1].revents().is_empty() {
            let signal = signals.read_signal()?.ok_or(io::ErrorKind::Interrupted)?;
            return Ok(if signal.ssi_signo == Signal::SIGWINCH as u32 {
                Key::Redraw
            } else {
                Key::Exit
            });
        }
        let mut byte = [0];
        // In raw mode Ctrl+C and Ctrl+backslash arrive as bytes. They
        // interrupt even when only part of a cursor key has arrived.
        if tty.read(&mut byte)? == 0 || matches!(byte[0], 0x03 | 0x1c) {
            return Ok(Key::Exit);
        }
        bytes.push(byte[0]);
        return Ok(match bytes.as_slice() {
            b"q" => Key::Exit,
            b"n" => Key::Next,
            b"p" => Key::Previous,
            b"\x1b" | b"\x1b[" | b"\x1bO" | b"\x1b[5" | b"\x1b[6" | b"\x1b[1" | b"\x1b[4" => {
                continue;
            }
            b"\x1b[A" | b"\x1bOA" => Key::Up,
            b"\x1b[B" | b"\x1bOB" => Key::Down,
            b"\x1b[C" | b"\x1bOC" => Key::Right,
            b"\x1b[D" | b"\x1bOD" => Key::Left,
            b"\x1b[5~" => Key::PageUp,
            b"\x1b[6~" => Key::PageDown,
            b"\x1b[H" | b"\x1bOH" | b"\x1b[1~" => Key::Home,
            b"\x1b[F" | b"\x1bOF" | b"\x1b[4~" => Key::End,
            _ => {
                bytes.clear();
                continue;
            }
        });
    }
}

impl View<'_> {
    fn show(&mut self, picture: &Picture, opts: &Options, signals: &SignalFd) -> io::Result<Key> {
        if self.original.is_some() {
            let name = opts
                .font
                .as_deref()
                .or_else(|| picture.sauce.as_ref()?.font_set())
                .unwrap_or("ansi-ibm-vga-9x16");
            write!(self.tty, "\x1b]50;{name}\x1b\\")?;
        }
        let (mut left, mut top) = (0usize, 0usize);
        let mut out = io::BufWriter::new(self.tty);
        loop {
            let size = tcgetwinsize(self.tty)?;
            let cols = usize::from(size.ws_col).max(1);
            let rows = usize::from(size.ws_row).max(1);
            left = left.min(picture.width().saturating_sub(cols));
            top = top.min(picture.height().saturating_sub(rows));
            out.write_all(b"\x1b[0;48;2;0;0;0m\x1b[2J\x1b[0m")?;
            for y in 0..rows.min(picture.height() - top) {
                write!(out, "\x1b[{};1H", y + 1)?;
                picture.row(&mut out, top + y, left, cols)?;
            }
            out.flush()?;
            match key(&mut self.input, signals)? {
                Key::Left => left = left.saturating_sub(1),
                Key::Right => left += 1,
                Key::Up => top = top.saturating_sub(1),
                Key::Down => top += 1,
                Key::PageUp => top = top.saturating_sub(rows),
                Key::PageDown => top += rows,
                Key::Home => {
                    left = 0;
                    top = 0;
                }
                Key::End => top = picture.height(),
                Key::Redraw => {}
                other => return Ok(other),
            }
        }
    }
}

pub fn run(opts: &Options) -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    if !rustix::termios::isatty(&stdout)
        || !rustix::termios::isatty(&stdin)
        || rustix::fs::fstat(&stdout)?.st_rdev != rustix::fs::fstat(&stdin)?.st_rdev
        || tcgetpgrp(&stdin).is_ok_and(|g| g != rustix::process::getpgrp())
    {
        return Err(io::Error::other(words::TERMINAL));
    }
    let tty = File::from(stdin.as_fd().try_clone_to_owned()?);
    let output = File::from(stdout.as_fd().try_clone_to_owned()?);
    let load = |i: usize| {
        let path = &opts.files[i];
        opts.read(path)
            .map_err(|e| io::Error::new(e.kind(), words::cannot_read(path, &e)))
    };
    let mut index = 0;
    let mut picture = load(index)?;
    let _raw = raw::Raw::new(&tty)?;
    let mut mask = SigSet::empty();
    for s in [
        Signal::SIGINT,
        Signal::SIGTERM,
        Signal::SIGHUP,
        Signal::SIGQUIT,
        Signal::SIGTSTP,
        Signal::SIGWINCH,
    ] {
        mask.add(s);
    }
    mask.thread_block()?;
    let signals = SignalFd::new(&mask)?;
    let original = original_font(&tty, &output)?;
    let mut view = View {
        tty: &output,
        input: &tty,
        original,
    };
    view.tty.write_all(b"\x1b[?1049h\x1b[?25l")?;
    loop {
        if !rustix::termios::isatty(io::stderr()) {
            opts.describe(&picture);
        }
        match view.show(&picture, opts, &signals)? {
            Key::Next if index + 1 < opts.files.len() => index += 1,
            Key::Previous if index > 0 => index -= 1,
            Key::Exit => {
                drop(view);
                drop(_raw);
                if rustix::termios::isatty(io::stderr()) {
                    opts.describe(&picture);
                }
                return Ok(());
            }
            _ => continue,
        }
        drop(picture);
        picture = load(index)?;
    }
}
