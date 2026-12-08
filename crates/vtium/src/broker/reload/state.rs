//! The state file under the privilege split, on the root process's side.
//!
//! The drawing process holds the heads and the devices, so it knows what
//! the state file reports, but it cannot write the VT's run directory,
//! which belongs to root. It sends the file's text in parts, and the root
//! process gathers them until the end. The root process trusts the
//! drawing process no further than it must: it reads the text as a state
//! file, and a text that is not one, or one past the file's bound, writes
//! nothing. It then sets the facts that are its own, the VT, its process
//! id and its supervisor, and writes the file it built, as a new file
//! renamed over the old one, mode 0644, beside the control socket.
//!
//! References:
//! - ADR-1401 D12: the state file, and its process id and supervisor.
//! - ADR-1401 D10: the run directory, and the file's owner and mode.
//! - ADR-1400 D4: the root process checks what the drawing process sends before it acts on it.

use vtium_settings::state::{self, State};

use super::super::words;
use super::Reloads;

/// The state file's text gathered so far, and whether it passed the
/// file's bound, which drops the whole text at its end.
#[derive(Default)]
pub(super) struct Gathered {
    text: Vec<u8>,
    over: bool,
}

impl Reloads {
    /// Takes the next part of the state file's text.
    pub fn state_part(&mut self, bytes: &[u8]) {
        let state = &mut self.state;
        if state.over || state.text.len().saturating_add(bytes.len()) > state::BYTES_MAX {
            state.over = true;
            state.text.clear();
            return;
        }
        state.text.extend_from_slice(bytes);
    }

    /// The state file's text is whole: reads it, sets the root process's
    /// own facts and writes the file, when the root process listens on
    /// its control socket and so has its run directory. A text that is no
    /// state file is logged and writes nothing.
    pub fn state_end(&mut self) {
        let gathered = std::mem::take(&mut self.state);
        let Some(vt) = self.vt.filter(|_| self.control.is_some()) else {
            return;
        };
        let read = (!gathered.over)
            .then(|| String::from_utf8(gathered.text).ok())
            .flatten()
            .and_then(|text| State::read(&text).ok());
        let Some(mut state) = read else {
            log::warn!(target: "broker", "{}", words::STATE_NOT_READ);
            return;
        };
        state.tty = format!("tty{vt}");
        state.pid = std::process::id();
        state.supervisor = self.trials_supervisor().to_owned();
        let path = state::path(&self.dir, vt);
        if let Err(e) = vtium::app::state::write_file(&path, state.json().as_bytes()) {
            log::warn!(target: "broker", "{}", words::state_not_written(&path.display().to_string(), &e));
        }
    }
}
