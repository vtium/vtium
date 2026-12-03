//! The trial of a candidate configuration: vtium runs a vtium.conf and a
//! batch that are not installed yet, keeps the configuration it ran in
//! memory, and either goes back to it or keeps the candidate.
//!
//! A candidate goes through the reload's own path (`reload.rs`): the
//! same checks, so that under an open policy any valid trusted file
//! applies and under a closed policy only a valid closed one, and the
//! same changes, so every session, screen and scrollback stays. Before
//! the candidate applies, vtium saves what runs: the bytes and the
//! configuration of vtium.conf, the policy, the batch's place, and the
//! reader that reads vtium.conf again at a session's end. Going back
//! applies the saved configuration through the same path, and reads the
//! installed batch again, so the color schemes, the head rules and each
//! key that changed return as a reload returns them. Keeping the
//! candidate ends the trial once the configuration directory holds the
//! candidate.
//!
//! While a trial runs, a session that ends reads the candidate's font
//! keys and batch, the ones that run, and a reload changes nothing, so
//! the configuration to go back to stays the one that ran before.
//!
//! A candidate that closes an open policy cannot go back while vtium
//! runs, since a closed policy stays closed for the rest of the run; that
//! trial goes back by a restart.
//!
//! References:
//! - ADR-1401 D12, "A candidate is tried before it is kept": the candidate applies live through the reload, as a reload applies it, and the configuration that ran stays in memory.
//! - ADR-1401 D12, "A closed candidate tried under an open policy goes back by a restart".
//! - ADR-1406 D2, D7: during a trial a reload answers `trial-running` and changes nothing.

use std::path::{Path, PathBuf};

use vtium_settings::Outcome;

use super::reload::{Refused, Waits};
use super::{App, Reread, words};
use crate::config::{Config, File, Loaded, keys};

/// Reads vtium.conf in a given directory, on the command line vtium
/// started with and through the reader that the start's reader uses, so a
/// candidate is read as the installed file is.
pub type ReadAt = Box<dyn FnMut(&Path) -> Loaded>;

/// What ran before a trial, which going back applies again.
pub(super) struct Ran {
    /// The running configuration.
    config: Config,
    /// The bytes of the vtium.conf that ran; empty where none did.
    bytes: Vec<u8>,
    /// What the head file resolved to.
    outcome: Outcome,
    /// Where the batch was read from.
    batch: PathBuf,
    /// The reader of the installed vtium.conf, which the trial replaces
    /// with one that gives the candidate.
    reread: Option<Reread>,
}

/// Why a candidate was not tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotTried {
    /// A trial runs already.
    Running,
    /// The candidate would not apply as a reload, for this reason.
    Refused(Refused),
}

/// How a trial went back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    /// The configuration that ran before runs again.
    Went,
    /// The candidate closed the policy that was open, so only a restart
    /// goes back. The candidate still runs, and so does the trial.
    Restart,
}

/// A copy of `loaded`, which the trial's reader gives at each session's
/// end.
fn copy(loaded: &Loaded) -> Loaded {
    Loaded {
        config: loaded.config.clone(),
        reports: loaded.reports.clone(),
        check: loaded.check,
        candidate: loaded.candidate.clone(),
        no_devices: loaded.no_devices,
        draft_frits: loaded.draft_frits.clone(),
        draft_palettes: loaded.draft_palettes.clone(),
        draft_active: loaded.draft_active.clone(),
        path: loaded.path.clone(),
        file: loaded.file.clone(),
    }
}

impl App {
    /// How vtium.conf is read in a given directory, such as the one a
    /// trial's candidate is staged in: `main` gives the reader it starts
    /// with, on the same command line.
    pub fn set_candidate_reader(&mut self, read: ReadAt) {
        self.read_at = Some(read);
    }

    /// vtium.conf in `dir`, read as the installed one is, or `None` where
    /// `main` gave no reader for a directory.
    pub fn read_candidate(&mut self, dir: &Path) -> Option<Loaded> {
        self.read_at.as_mut().map(|read| read(dir))
    }

    /// Whether a trial of a candidate runs.
    pub fn trial_runs(&self) -> bool {
        self.ran.is_some()
    }

    /// Tries `loaded`, a candidate vtium.conf, with the batch in the file
    /// `batch`, or the running batch where `batch` is `None`. The
    /// candidate applies as a reload applies a file, and what ran is
    /// saved for [`App::go_back`]. Returns each changed key that waits,
    /// or why vtium did not try the candidate, which changes nothing.
    pub fn try_candidate(
        &mut self,
        loaded: Loaded,
        batch: Option<PathBuf>,
    ) -> Result<Vec<(Waits, String)>, NotTried> {
        if self.trial_runs() {
            return Err(NotTried::Running);
        }
        let now = (self.clock)();
        let start = match self.admit(&loaded) {
            Ok(start) => start,
            Err(why) => {
                log::warn!("{}", words::not_tried(&loaded.path));
                return Err(NotTried::Refused(why));
            }
        };
        log::info!("{}", words::trying(&loaded.path));
        let given = copy(&loaded);
        let ran = Ran {
            config: self.config.clone(),
            bytes: self.running_file.clone(),
            outcome: self.outcome,
            batch: self.batch_places.0.file.clone(),
            reread: self.reread.replace(Box::new(move || copy(&given))),
        };
        self.ran = Some(ran);
        if let Some(batch) = batch {
            self.batch_places.0.file = batch;
        }
        let outcome = self.outcome.reload(&start.read());
        let bytes = super::reload::bytes_of(&loaded.file);
        Ok(self.put(loaded.config, bytes, start, outcome, now))
    }

    /// Goes back from the trial that runs to the configuration that ran
    /// before it: its vtium.conf, its policy, its head rules and its
    /// batch, with every session kept. Returns how it went back, or
    /// `None` when no trial runs.
    pub fn go_back(&mut self) -> Option<Back> {
        let ran = self.ran.as_ref()?;
        if ran.outcome.policy == vtium_settings::Policy::Open
            && self.outcome.policy == vtium_settings::Policy::Closed
        {
            log::warn!("{}", words::BACK_NEEDS_RESTART);
            return Some(Back::Restart);
        }
        let ran = self.ran.take()?;
        let now = (self.clock)();
        let path = crate::config::path(&ran.config);
        let file = if ran.bytes.is_empty() {
            File::Missing
        } else {
            File::Read(ran.bytes.clone())
        };
        let start = crate::head::rules(&path, &file);
        self.reread = ran.reread;
        self.batch_places.0.file = ran.batch;
        self.put(ran.config, ran.bytes, start, ran.outcome, now);
        log::info!("{}", words::WENT_BACK);
        Some(Back::Went)
    }

    /// Ends the trial that runs with the candidate kept, once the
    /// configuration directory holds it: vtium.conf is read from there
    /// again at a session's end and at a reload, and the batch from its
    /// installed place. Returns whether a trial ran.
    pub fn keep(&mut self) -> bool {
        let Some(ran) = self.ran.take() else {
            return false;
        };
        self.reread = ran.reread;
        self.batch_places.0.file = ran.batch;
        // the candidate was read from its own directory
        self.config.take_keys(&ran.config, &[&keys::CONFIGDIR]);
        log::info!("{}", words::TRIAL_KEPT);
        true
    }
}
