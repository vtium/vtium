//! The state file: what the running console did with the devices present,
//! which vtium writes into its VT's run directory, `/run/vtium/ttyN/state`,
//! for `vtium status` and vtium-config to read.
//!
//! The guards place every device present after a device comes or goes,
//! and keep that placement here. At the end of a turn in which the
//! placement, the active head or the configuration may have changed,
//! vtium builds the state again, and writes it only when it differs from
//! what it wrote last. vtium in one process writes the file itself, as a
//! new file renamed over the old one, so a reader never sees half a file.
//! Under the privilege split, the drawing process cannot write the run
//! directory, which belongs to root, so it sends the state's text to the
//! root process, which checks it, adds its own process id and supervisor,
//! and writes the file the same way (`broker/reload/state.rs`).
//!
//! References:
//! - ADR-1401 D12: the state file, what it holds, and that vtium writes it at start and on each change.
//! - ADR-1401 D10: the run directory, and the file's owner and mode, `root:root 0644`.
//! - ADR-1400 D4: under the split, only the root process writes as root.

use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use vtium_settings::state::{self, Device, Guard, State};
use vtium_settings::{By, Identity, Kind, Place, Placed};

use super::App;

/// Where the state goes.
pub(super) enum Out {
    /// Nowhere: vtium runs as an ordinary user, with no run directory.
    Nowhere,
    /// Into the state file at this path.
    File(PathBuf),
    /// To the root process, under the privilege split.
    #[cfg(feature = "split")]
    Broker,
}

/// What the state file keeps of the guards' last placement: each device
/// present, with its place, and the keyboards the rescue key moved.
#[derive(Default)]
pub(super) struct Placement {
    pub(super) placed: Vec<(Identity, Placed)>,
    pub(super) rescued: Vec<Identity>,
}

/// A device's name in the state file: a display's connector, an input's
/// own name.
fn name_of(id: &Identity) -> String {
    match id.kind {
        Kind::Display => id.connector.clone().unwrap_or_else(|| "display".to_owned()),
        Kind::Input => id.name.clone().unwrap_or_else(|| "input".to_owned()),
    }
}

/// The state file's word for what placed a device.
fn by_word(by: By) -> &'static str {
    match by {
        By::Rule(_) => "rule",
        By::NoMatch => "no-match",
        By::Tail => "shipped-rules",
        By::Builtin => "builtin",
        By::NeverDark => "display-guard",
        By::AntiLockout => "anti-lockout",
    }
}

/// The state file's word for where a device went.
fn went_word(place: Place) -> &'static str {
    match place {
        Place::Head(_) | Place::DefaultHead => "head",
        Place::Roaming => "roaming",
        Place::Ignore => "ignored",
        Place::Off => "off",
        Place::Notice => "notice",
        Place::Elsewhere(_) => "elsewhere",
        Place::Unused(_) => "unused",
    }
}

impl App {
    /// Writes the state file at `path`, at the end of the next turn and
    /// on each change after. `main` names it for a vtium in one process
    /// that runs as root, beside its control socket.
    pub fn write_state(&mut self, path: PathBuf) {
        self.state_out = Out::File(path);
        self.state_due = true;
    }

    /// The name of the head that `place` puts a device in, or keeps it
    /// for: a head of vtium.conf, or the default head.
    fn head_named(&self, place: Place) -> Option<String> {
        match place {
            Place::Head(i) | Place::Elsewhere(i) | Place::Unused(Some(i)) => {
                self.rules.heads.get(i).map(|h| h.name.clone())
            }
            Place::DefaultHead => self
                .vt_heads
                .head(place)
                .and_then(|h| self.heads.get(h))
                .map(|h| h.name().to_owned()),
            _ => None,
        }
    }

    /// What the running console did, as the state file holds it.
    pub(crate) fn state(&self) -> State {
        let active = self
            .focus
            .and_then(|h| self.heads.get(h))
            .map(|h| h.name().to_owned());
        let device = |id: &Identity, by: &str, rule_line: Option<usize>, place: Place| Device {
            name: name_of(id),
            keys: state::match_keys(id),
            by: by.to_owned(),
            rule_line: rule_line.and_then(|n| u32::try_from(n).ok()),
            went: went_word(place).to_owned(),
            head: self.head_named(place),
        };
        let mut displays = Vec::new();
        let mut inputs = Vec::new();
        for (id, placed) in &self.state_placement.placed {
            let rule_line = match placed.by {
                By::Rule(line) => Some(line),
                _ => None,
            };
            let d = device(id, by_word(placed.by), rule_line, placed.place);
            match id.kind {
                Kind::Display => displays.push(d),
                Kind::Input => inputs.push(d),
            }
        }
        for id in &self.state_placement.rescued {
            inputs.push(device(id, "rescue-key", None, Place::Roaming));
        }
        let moved = |by: By| -> Vec<String> {
            self.state_placement
                .placed
                .iter()
                .filter(|(_, p)| p.by == by)
                .map(|(id, _)| name_of(id))
                .collect()
        };
        let guards = [
            ("display-guard", moved(By::NeverDark)),
            ("anti-lockout", moved(By::AntiLockout)),
            (
                "rescue-key",
                self.state_placement.rescued.iter().map(name_of).collect(),
            ),
        ]
        .into_iter()
        .filter(|(_, devices)| !devices.is_empty())
        .map(|(guard, devices)| Guard {
            guard: guard.to_owned(),
            devices,
        })
        .collect();
        let keyboards = self
            .state_placement
            .placed
            .iter()
            .map(|(id, p)| (id, p.place))
            .chain(
                self.state_placement
                    .rescued
                    .iter()
                    .map(|id| (id, Place::Roaming)),
            )
            .filter(|(id, _)| id.counts_as_keyboard())
            .collect::<Vec<_>>();
        let heads = self
            .heads
            .iter()
            .map(|head| {
                let name = head.name().to_owned();
                let is_active = active.as_deref() == Some(name.as_str());
                let reaches = |place: Place| match place {
                    Place::Roaming => is_active,
                    Place::Head(_) | Place::DefaultHead => {
                        self.head_named(place).as_deref() == Some(name.as_str())
                    }
                    _ => false,
                };
                vtium_settings::state::Head {
                    displays: displays
                        .iter()
                        .filter(|d| d.went == "head" && d.head.as_deref() == Some(name.as_str()))
                        .map(|d| d.name.clone())
                        .collect(),
                    keyboards: keyboards
                        .iter()
                        .filter(|(_, place)| reaches(*place))
                        .map(|(id, _)| name_of(id))
                        .collect(),
                    name,
                }
            })
            .collect();
        State {
            tty: self
                .vt_heads
                .vt()
                .map_or_else(String::new, |vt| format!("tty{vt}")),
            pid: std::process::id(),
            supervisor: self.supervisor.name().to_owned(),
            policy: self.outcome.policy.name().to_owned(),
            runs: self.outcome.runs.name().to_owned(),
            line: self.outcome.line.map(|l| l.text().to_owned()),
            active_head: active,
            displays,
            inputs,
            guards,
            heads,
        }
    }

    /// At the end of a turn that may have changed what the state file
    /// holds: builds the state, and writes it where it goes when it
    /// differs from what vtium wrote last. A write that fails is logged,
    /// and the next change tries again.
    pub(super) fn state_turn(&mut self) {
        if !std::mem::take(&mut self.state_due) {
            return;
        }
        if matches!(self.state_out, Out::Nowhere) {
            return;
        }
        let json = self.state().json();
        if json == self.state_written {
            return;
        }
        let written = match &self.state_out {
            Out::Nowhere => return,
            Out::File(path) => write_file(path, json.as_bytes()).map_err(|e| {
                log::warn!(
                    "{}",
                    super::words::state_not_written(&path.display().to_string(), &e)
                );
            }),
            #[cfg(feature = "split")]
            Out::Broker => self.send_state(&json),
        };
        if written.is_ok() {
            self.state_written = json;
        }
    }
}

/// Writes `bytes` as the file at `path`, mode 0644: into a new file beside
/// it, which it then renames over it, so a reader sees the old file or
/// the new one, whole.
pub fn write_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = format!(
        ".{}.{}",
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        std::process::id()
    );
    let fresh = path.with_file_name(name);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o644)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&fresh)
        .and_then(|mut f| {
            // the mode passes through the umask, so it is set again
            f.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o644))?;
            f.write_all(bytes)
        })
        .and_then(|()| std::fs::rename(&fresh, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&fresh);
    }
    written
}
