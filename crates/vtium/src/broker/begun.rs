//! What the root process reads and sets up before it starts the drawer:
//! vtium.conf through its ownership check, the VT and its run directory,
//! the closed policy's marker, the keeper of the pty masters, the kernel's
//! messages and font, which the drawer receives first, and what a reload
//! needs to read vtium.conf again.
//!
//! References:
//! - ADR-1400 D4, "vtium.conf under the split": what the broker reads from vtium.conf itself.
//! - ADR-1200 D8: the kernel's font, read once at the start.

use std::ffi::OsString;

use vtium_platform::event_loop::Loop;

use super::protocol::Order;
use super::serve::Processes;
use super::watch::Seen;
use super::words;
use super::{helpers, kmsg, power, protocol, reload, sessions, store};

/// What the root process reads and sets up for its process jobs before
/// it starts the drawer.
///
/// References:
/// - ADR-1400 D4, "vtium.conf under the split": the broker reads the login
///   command, the power keys and the closed policy from vtium.conf itself.
/// - ADR-1401 D9: the closed policy's marker, written before the loop and
///   the VT.
/// - ADR-1401 D10: the VT's run directory.
/// - ADR-1401 D13: the keeper of the pty masters.
/// - ADR-1401 D12, "A closed candidate tried under an open policy goes back by a restart": the root process finds the supervisor at its start.
pub struct Begun {
    loaded: vtium::config::Loaded,
    vt: Option<u16>,
    /// The root process's arguments and the outcome of vtium.conf's
    /// sections, which a reload reads and decides by.
    args: Vec<OsString>,
    outcome: vtium_settings::Outcome,
    pub(super) env: Vec<(OsString, OsString)>,
    store: store::Store,
    /// The orders that pass the drawer its end of the kernel's messages
    /// and the kernel's font, each with its descriptor.
    kernel: Vec<(Order, std::os::fd::OwnedFd)>,
    /// What relays the kernel's messages to the drawer.
    relay: Option<kmsg::Relay>,
}

impl Begun {
    /// Reads vtium.conf through its ownership check, finds the VT, writes
    /// or removes the closed policy's marker, makes the VT's run directory
    /// and starts the keeper of the pty masters.
    pub fn read(args: &[OsString]) -> Begun {
        use std::path::Path;
        let loaded = vtium::config::load(args, &mut vtium::config::read_file);
        // Only the VT's path is read from the start's settings.
        let tty = vtium::start::Start::new(&loaded.config, String::new())
            .vt
            .or_else(|| vtium_platform::vt::Tty::find().ok().flatten());
        let vt = tty.as_deref().and_then(vtium::getty::vt_number);
        let dir = Path::new(vtium::getty::DIR);
        let outcome = vtium::head::rules(&loaded.path, &loaded.file)
            .on_vt(vt)
            .outcome;
        vtium::getty::mark(dir, tty.as_deref(), outcome.policy);
        // no trial runs yet, so vtium never tries a candidate an earlier vtium left
        vtium::candidate::clear_at_start(dir, tty.as_deref());
        if let Some(vt) = vt
            && let Err(e) = vtium::survive::hold::run_dir(&dir.join(format!("tty{vt}")))
        {
            words::cannot_make_run_directory(vt, &e, vtium::log_to::warn("broker"));
        }
        let mut kernel = Vec::new();
        let mut relay = None;
        match vtium::kernel::open_kmsg().and_then(kmsg::relay) {
            Ok((ours, theirs)) => {
                kernel.push((Order::Kmsg, theirs));
                relay = Some(ours);
            }
            Err(e) => log::info!(
                target: "broker",
                "vtium cannot read the kernel's messages from {}: {e}. It does not show them on screen.",
                vtium::kernel::KMSG
            ),
        }
        if let Some(font) = tty.as_deref().and_then(kernel_font) {
            kernel.push(font);
        }
        let env: Vec<(OsString, OsString)> = std::env::vars_os().collect();
        let (keeper, kept) = vtium::survive::start(
            &env,
            tty.as_deref(),
            dir,
            Path::new("/proc/self/exe"),
            vtium_platform::take_passed,
        );
        Begun {
            loaded,
            vt,
            args: args.to_vec(),
            outcome,
            env,
            store: store::Store::new(keeper, kept),
            kernel,
            relay,
        }
    }

    /// The orders that pass the drawer its end of the kernel's messages
    /// and the kernel's font, which the broker sends first, before any
    /// answer. The kernel's messages are relayed through `lp` from now on.
    pub fn kernel(&mut self, lp: &Loop<Seen>) -> Vec<(Order, std::os::fd::OwnedFd)> {
        if let Some(relay) = self.relay.take()
            && let Err(e) = relay.listen(lp)
        {
            log::info!(target: "broker", "vtium cannot relay the kernel's messages to its drawing process: {e}. It does not show them on screen.");
        }
        std::mem::take(&mut self.kernel)
    }

    /// The process jobs, whose processes `lp` watches, with the reloads
    /// that SIGHUP asks for.
    pub fn processes(self, lp: &Loop<Seen>) -> Processes {
        let wake = |lp: &Loop<Seen>| -> sessions::Wake {
            let handle = lp.handle();
            Box::new(move |pidfd| sessions::wake_at_exit(&handle, pidfd))
        };
        let config = &self.loaded.config;
        let font = match vtium::helper::Launcher::configured(config) {
            Ok(launcher) => Some(launcher.with_locale(&vtium::app::locale(&self.env))),
            Err(why) => {
                log::warn!(target: "broker", "{why}");
                None
            }
        };
        #[cfg(feature = "images")]
        let images = match helpers::Images::configured(config, &self.env) {
            Ok(images) => Some(images),
            Err(why) => {
                words::root_process_starts_image(&why, vtium::log_to::warn("broker"));
                None
            }
        };
        #[cfg(not(feature = "images"))]
        let images = None;
        let power =
            power::PowerKeys::new(config, Box::new(vtium::power::System), Some(lp.handle()));
        let notifier = match vtium::survive::notify::Notifier::from_env(&self.env) {
            Some(Ok(notifier)) => Some(notifier),
            Some(Err(e)) => {
                log::warn!(target: "broker", "{}", super::words::systemd_not_told(&e));
                None
            }
            None => None,
        };
        let mut reloads = reload::Reloads::new(
            self.args,
            Box::new(vtium::config::read_file),
            (std::path::PathBuf::from(vtium::getty::DIR), self.vt),
            (self.outcome, reload::image_limit(config)),
            notifier,
        );
        // The root process is the unit's main process and the drawing
        // process's parent, so its supervisor is vtium's, and a trial that
        // only a restart can end asks it.
        reloads.watched_by(crate::supervisor_of(&self.env));
        let conf = sessions::Conf::read(&self.loaded, self.vt, self.env);
        let mut processes = Processes::new(
            sessions::Sessions::new(conf, Box::new(self.store), wake(lp)),
            helpers::Helpers::new(font, images, wake(lp)),
            power,
        );
        processes.reloads = Some(reloads);
        processes
    }
}

/// The kernel's font on the VT at `tty`, read while the VT is still in
/// text mode, as the order that passes it and its sealed file. A VT in
/// graphics mode, or a font past the protocol's bounds, gives none, logged
/// at debug.
///
/// References:
/// - ADR-1200 D8: the kernel's font, read once at start, which a frit's
///   `console:` source draws from.
fn kernel_font(tty: &std::path::Path) -> Option<(Order, std::os::fd::OwnedFd)> {
    use vtium_platform::vt::font::{ConsoleTty, read};
    let font = ConsoleTty::open(tty)
        .map_err(|e| e.to_string())
        .and_then(|t| read(&t).map_err(|e| e.to_string()));
    let font = match font {
        Ok(font) => font,
        Err(e) => {
            log::debug!(target: "broker", "the kernel's font is not read from {}: {e}", tty.display());
            return None;
        }
    };
    let pairs: Vec<(u16, u16)> = font.unimap.iter().map(|p| (p.unicode, p.fontpos)).collect();
    match protocol::KernelFont::file(font.width, font.height, &font.data, &pairs) {
        Ok(Some((shape, file))) => Some((Order::Font(shape), file)),
        Ok(None) => {
            log::debug!(target: "broker", "the kernel's font is past what vtium's drawing process takes");
            None
        }
        Err(e) => {
            log::debug!(target: "broker", "the kernel's font cannot be passed on: {e}");
            None
        }
    }
}
