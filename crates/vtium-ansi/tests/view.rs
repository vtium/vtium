use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::{Pid, Signal, kill_process};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{Winsize, tcgetattr, tcsetwinsize};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::process::{Child, Command, Stdio};
use vtium_term::Terminal;

// A pty runs the viewer. The engine at the other end supplies the
// actual version, font and device replies.
struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn exercise(native: bool, signal: bool) {
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC).unwrap();
    grantpt(&master).unwrap();
    unlockpt(&master).unwrap();
    let name = ptsname(&master, Vec::new()).unwrap();
    let slave = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(rustix::fs::OFlags::NOCTTY.bits() as i32)
        .open(name.to_str().unwrap())
        .unwrap();
    let mut master = File::from(master);
    tcsetwinsize(
        &slave,
        Winsize {
            ws_col: 4,
            ws_row: 2,
            ws_xpixel: 0,
            ws_ypixel: 0,
        },
    )
    .unwrap();
    let mut terminal = Terminal::new(4, 2, 0);
    terminal.set_font_ops(true);
    assert!(terminal.set_font_name("terminus"));
    if !native {
        terminal.set_version("other").unwrap();
    }
    let before = tcgetattr(&slave).unwrap();
    let mut first = tempfile::NamedTempFile::new().unwrap();
    let mut second = tempfile::NamedTempFile::new().unwrap();
    first.write_all(b"ABCDE\r\n12345\r\nFGHIJ").unwrap();
    second.write_all(b"Next").unwrap();
    let mut child = ChildGuard(
        Command::new(env!("CARGO_BIN_EXE_vtium-ansi"))
            .args(["--font", "ibm-vga", "--width", "6"])
            .arg(first.path())
            .arg(second.path())
            .stdin(
                OpenOptions::new()
                    .read(true)
                    .custom_flags(rustix::fs::OFlags::NOCTTY.bits() as i32)
                    .open(name.to_str().unwrap())
                    .unwrap(),
            )
            .stdout(slave.try_clone().unwrap())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut seen = Vec::new();
    let mut switched = Vec::new();
    let mut step = 0;
    let steps: [(&[u8], &[u8]); 5] = [
        (b"ABCD", b"\x1b[C"),
        (b"BCDE", b"\x1b[B"),
        (b"GHIJ", b"n"),
        (b"Next", b"p"),
        (b"ABCD", b"q"),
    ];
    let mut offset = 0;
    for _ in 0..80 {
        let timeout = Timespec {
            tv_sec: 2,
            tv_nsec: 0,
        };
        let mut pollfd = [PollFd::new(&master, PollFlags::IN)];
        assert_eq!(
            poll(&mut pollfd, Some(&timeout)).unwrap(),
            1,
            "no output at {step}, {seen:?}"
        );
        let mut buf = [0; 4096];
        let n = master.read(&mut buf).unwrap();
        seen.extend_from_slice(&buf[..n]);
        let mut part = &buf[..n];
        while !part.is_empty() {
            let consumed = terminal.input(part);
            assert!(consumed > 0);
            part = &part[consumed..];
            if let Some(font) = terminal.take_font_request() {
                assert!(terminal.set_font_name(&font));
                switched.push(font);
            }
            master.write_all(&terminal.take_replies()).unwrap();
        }
        if seen.ends_with(b"\x1b[?1049l") {
            break;
        }
        if let Some((expected, key)) = steps.get(step)
            && seen[offset..]
                .windows(expected.len())
                .any(|s| s == *expected)
        {
            offset = seen.len();
            if signal {
                kill_process(Pid::from_raw(child.0.id() as i32).unwrap(), Signal::TERM).unwrap();
                step = steps.len();
            } else {
                master.write_all(key).unwrap();
                step += 1;
            }
        }
    }
    assert!(seen.ends_with(b"\x1b[?1049l"));
    assert_eq!(step, steps.len());
    assert!(child.0.wait().unwrap().success());
    assert_eq!(tcgetattr(&slave).unwrap().local_modes, before.local_modes);
    if native {
        assert_eq!(switched.first().unwrap(), "ibm-vga");
        assert_eq!(switched.last().unwrap(), "terminus");
    } else {
        assert!(!seen.windows(4).any(|s| s == b"\x1b]50"));
    }
}

#[test]
fn navigation_returns_to_original_font() {
    exercise(true, false);
}
#[test]
fn interrupt_restores_screen_and_terminal() {
    exercise(true, true);
}
#[test]
fn another_terminal_receives_no_font_commands() {
    exercise(false, false);
}
