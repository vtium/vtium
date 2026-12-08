//! The state file under the privilege split, on the root process's side.
//!
//! The drawing process holds the heads and the devices, so it knows what
//! the state file reports, but it cannot write the VT's run directory,
//! which belongs to root. It sends the file's text in parts, and the root
//! process gathers them until the end. The root process trusts the
//! drawing process no further than it must: it reads the text as a state
//! file, and a text that is not one, or one past the file's bound, writes
//! nothing. Nor does a text whose file would pass the bound once read and
//! written again, as a list of empty devices that each grow to every key
//! of a device would. It then sets the facts that are its own, the VT, its process
//! id, its supervisor, and the policy, what runs of vtium.conf and the
//! console line a start shows, since the root process read vtium.conf
//! itself, and writes the file it built, as a new file renamed over the
//! old one, mode 0644, beside the control socket.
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
    /// own facts, the VT, its process id and supervisor, the policy, what
    /// runs of vtium.conf and the console line, and writes the file, when
    /// the root process listens on its control socket and so has its run
    /// directory. A text that is no state file, or whose file would be
    /// longer than [`state::BYTES_MAX`], is logged and writes nothing.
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
        state.policy = self.outcome.policy.name().to_owned();
        state.runs = self.outcome.runs.name().to_owned();
        state.line = self.outcome.line.map(|l| l.text().to_owned());
        let json = state.json();
        if json.len() > state::BYTES_MAX {
            log::warn!(target: "broker", "{}", words::STATE_NOT_READ);
            return;
        }
        let path = state::path(&self.dir, vt);
        if let Err(e) = vtium::app::state::write_file(&path, json.as_bytes()) {
            log::warn!(target: "broker", "{}", words::state_not_written(&path.display().to_string(), &e));
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]
mod tests;
