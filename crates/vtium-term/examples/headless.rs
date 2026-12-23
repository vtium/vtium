//! Replay a recording from standard input and print the last screen.
//! A recording has no program waiting for replies and no display to
//! update, so this host discards replies and skips intermediate frames.

use std::io::{self, BufRead, Write};
use vtium_term::{Glyph, InputStop, Terminal, Width};

fn main() -> io::Result<()> {
    let mut term = Terminal::new(80, 24, 0);
    term.set_sync_enabled(true);
    let mut input = io::stdin().lock();
    loop {
        let bytes = input.fill_buf()?;
        if bytes.is_empty() {
            break;
        }
        let step = term.input_step(bytes);
        input.consume(step.consumed);
        if step.stop == InputStop::LookTrial {
            // Decline the trial. Font, grid and display changes stay off.
            term.take_look_trial();
        }
        while !term.replies().is_empty() {
            drop(term.drain_replies(4096));
        }
        // No holds or image handlers, so a drain always lets us proceed.
        if term.input_blocked().is_some() {
            return Err(io::ErrorKind::WouldBlock.into());
        }
    }

    let mut output = io::stdout().lock();
    for line in term.screen().lines() {
        let mut text = String::new();
        for &cell in line.cells().iter().take(term.screen().cols()) {
            match line.glyph(cell) {
                Glyph::Empty if cell.width() == Width::WideTail => {}
                Glyph::Empty => text.push(' '),
                Glyph::Char(c) => text.push(c),
                Glyph::Cluster(s) => text.push_str(s),
            }
        }
        text.retain(|c| !c.is_control());
        writeln!(output, "{}", text.trim_end_matches(' '))?;
    }
    Ok(())
}
