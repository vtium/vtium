//! Each console's session: where it runs, how its program starts, and what
//! vtium does when the program exits or keeps failing to start.

use std::io;
use std::rc::Rc;
use std::time::Instant;

use vtium_platform::pty::{Erase, Pty};
use vtium_settings::Policy;

use crate::child::{self, Display as SessionDisplay, Place};
use crate::config::keys;
use crate::head::Head;
use crate::head::session::{self, AfterExit};
use crate::respawn;
use crate::term::requests::{Kind, Request};

use super::devices::depth;
use super::words;
use super::{App, Exit, in_scope, no_scope};

impl App {
    /// Each head's first start, when it is due: its consoles open and
    /// their sessions start.
    pub(super) fn first_start(&mut self, now: Instant) {
        if !self.start_due {
            return;
        }
        let since = now.saturating_duration_since(self.epoch);
        for h in 0..self.heads.len() {
            // The first login prompt waits for the login picture, which the
            // head asks for at its first display, so that a banner is in
            // place before the prompt's first line.
            //
            // References:
            // - ADR-1100 D17, "When vtium places the picture": the wait.
            #[cfg(feature = "images")]
            if self.heads.get(h).is_some_and(Head::login_image_waits) {
                continue;
            }
            let due = self.heads.get(h).is_some_and(|head| {
                !head.notice_only
                    && !head.started()
                    && respawn::first_start_due(self.awake, head.has_display())
            });
            if !due {
                continue;
            }
            // A head with sessions that outlived the last vtium opens those
            // consoles alone, keeping their ids (ADR-1401 D13).
            let restored = self.open_kept(h);
            let App {
                heads,
                config,
                scrollback,
                scrollback_bytes,
                clock,
                ..
            } = self;
            let Some(head) = heads.get_mut(h) else {
                continue;
            };
            if !restored {
                head.open_wanted(|| {
                    crate::head::terminal(config, *scrollback, *scrollback_bytes, Rc::clone(clock))
                });
            }
            for id in head.start_consoles(since) {
                self.start_console(h, id, since);
            }
        }
    }

    /// Where head `h`'s console `id` runs its session.
    fn place(&self, h: usize, id: u64) -> Place<'_> {
        let kms = self.videos.values().any(|v| v.backend() == "drm2d");
        Place {
            seat: Some(self.vt.seat()),
            vtnr: self.vt.number().map(u32::from),
            display: if kms || self.videos.is_empty() {
                SessionDisplay::Kms
            } else {
                SessionDisplay::Fbdev
            },
            console: self.heads.get(h).map(|head| (head.name(), id)),
            logind_seat: self.vt.logind_seat(),
            truecolor: self.truecolor(h),
        }
    }

    /// Whether a program that starts now in head `h` is told
    /// `COLORTERM=truecolor`, as [`Head::truecolor`] decides from the
    /// head's displays. With no display set up, the head counts the depth
    /// its `display-depth` names, or color at `auto`.
    ///
    /// References:
    /// - ADR-1301 D10: the displays that count.
    fn truecolor(&self, h: usize) -> bool {
        let unlit = depth(&self.head_config(h), None);
        self.heads.get(h).is_none_or(|head| head.truecolor(unlit))
    }

    /// Starts the session of head `h`'s console `id`, unless a crash loop
    /// stopped every head under the closed policy (ADR-1401 D1). A session
    /// that cannot start ends vtium, so the unit's getty fallback takes the
    /// VT.
    pub(super) fn spawn(&mut self, h: usize, id: u64) {
        if let Err(why) = self.start_session(h, id) {
            log::error!("{why}");
            self.request_exit(Exit::Spawn);
        }
    }

    /// Starts the session of head `h`'s console `id`, as [`App::spawn`]
    /// does; the error is why it cannot start, for the caller to act on.
    fn start_session(&mut self, h: usize, id: u64) -> Result<(), String> {
        if self.stopped {
            return Ok(());
        }
        let config = self
            .heads
            .get(h)
            .and_then(|head| head.login.as_ref())
            .unwrap_or(&self.config);
        let spec = child::child(config, &self.place(h, id), self.inherited.clone());
        let truecolor = spec.truecolor();
        let command = spec.command().ok_or(words::COMMAND_RUN)?;
        let erase = if self.config.switch(&keys::BACKSPACE_DELETE) {
            Erase::Delete
        } else {
            Erase::Backspace
        };
        let Some(size) = self.heads.get(h).and_then(|head| head.console_pty_size(id)) else {
            return Ok(());
        };
        // The login picture is placed before the program starts, so a
        // banner is in place before its first line. A session process
        // takes it once it runs, before it reads the program's output.
        //
        // References:
        // - ADR-1100 D17, "When vtium places the picture": one placement
        //   for each login prompt.
        #[cfg(feature = "session-processes")]
        let by_session_process = self.broker.is_some() && self.root_helpers.is_some();
        #[cfg(all(feature = "images", not(feature = "session-processes")))]
        let by_session_process = false;
        #[cfg(feature = "images")]
        if !by_session_process && let Some(head) = self.heads.get_mut(h) {
            head.place_login_image(id);
        }
        // Under the privilege split, vtium's root process starts the
        // session, with the command of its own reading of vtium.conf.
        //
        // References:
        // - ADR-1400 D4, "What the broker does": the broker makes the pty
        //   and starts `login` on it.
        #[cfg(feature = "split")]
        let through_root = match self.broker.clone().map(|courier| {
            let place = self.place(h, id);
            self.broker_session(&courier, h, id, size, place.display, truecolor)
        }) {
            Some(Ok(super::broker::Opened::Pty(pty))) => Some(Ok(*pty)),
            // The console's session process holds the pty alone.
            #[cfg(feature = "session-processes")]
            Some(Ok(super::broker::Opened::Elsewhere(starter))) => {
                return self.start_elsewhere(h, id, starter, truecolor);
            }
            Some(Err(e)) => Some(Err(e)),
            None => None,
        };
        #[cfg(not(feature = "split"))]
        let through_root = None;
        let spawned = if let Some(spawned) = through_root {
            spawned
        } else if self.vt.logind_seat() {
            // ADR-1400 D3, its note on each login's own session: the child
            // waits before its exec until systemd has moved it into a scope
            // of its own, outside vtium's logind session.
            let place = match self.vt.number() {
                Some(n) => format!("tty{n}"),
                None => self.vt.seat().to_owned(),
            };
            let scope = &mut self.login_scope;
            Pty::spawn_gated(command, size, erase, |pid| match scope(&place, pid) {
                Ok(unit) => log::debug!(target: "login", "{}", in_scope(&place, &unit)),
                Err(why) => log::warn!(target: "login", "{}", no_scope(&place, &why)),
            })
        } else {
            Pty::spawn(command, size, erase)
        };
        let mut pty = spawned.map_err(|e| words::cannot_start_session(&e))?;
        // Once the console's session process runs, it reads the pty, and
        // this process only holds it for the session's end.
        #[cfg(feature = "session-processes")]
        let remote = by_session_process
            .then(|| self.session_process_of(h, id))
            .flatten();
        #[cfg(not(feature = "session-processes"))]
        let remote: Option<()> = None;
        if remote.is_none() {
            self.watch(h, id, &mut pty)
                .map_err(|e| words::cannot_watch_sessions_pty(&e))?;
        }
        let pty_id = self.next_pty_id();
        if let Some(console) = self.heads.get_mut(h).and_then(|head| head.console_mut(id)) {
            console.pty_id = Some(pty_id);
            console.session.set_pty(Some(pty));
        }
        #[cfg(feature = "session-processes")]
        if let Some(remote) = remote {
            if let Some(console) = self.heads.get_mut(h).and_then(|head| head.console_mut(id)) {
                console.session.attach(remote);
            }
            self.watch_remote(h, id);
            #[cfg(feature = "images")]
            if let Some(head) = self.heads.get_mut(h) {
                head.place_login_image(id);
            }
        }
        if let Some(head) = self.heads.get_mut(h) {
            head.told_truecolor(id, truecolor);
        }
        Ok(())
    }

    /// Hands the session of head `h`'s console `id`, which the root
    /// process opened on a pty that the console's session process holds
    /// alone, to that process: the console attaches the process's socket
    /// and holds `starter`, the root process, which hangs the session up
    /// when the console lets it go. The loop then reads the socket, and
    /// the login picture goes to the process last. With no session
    /// process, nothing could read the session, so it is hung up and the
    /// error says why.
    ///
    /// References:
    /// - ADR-1400 D4, "One process for each session": the session process
    ///   holds the pty master, and the compositor none.
    #[cfg(feature = "session-processes")]
    fn start_elsewhere(
        &mut self,
        h: usize,
        id: u64,
        starter: Box<dyn vtium_platform::pty::Remote>,
        truecolor: bool,
    ) -> Result<(), String> {
        let Some(remote) = self.session_process_of(h, id) else {
            starter.hang_up();
            return Err(words::CANNOT_START_SESSION_ROOT.to_owned());
        };
        let pty_id = self.next_pty_id();
        if let Some(console) = self.heads.get_mut(h).and_then(|head| head.console_mut(id)) {
            console.pty_id = Some(pty_id);
            console.session.runs_elsewhere(starter);
            console.session.attach(remote);
        }
        self.watch_remote(h, id);
        if let Some(head) = self.heads.get_mut(h) {
            #[cfg(feature = "images")]
            head.place_login_image(id);
            head.told_truecolor(id, truecolor);
        }
        Ok(())
    }

    /// A reload can move the group a watch belongs to. Try its original index first, then find the group by name.
    ///
    /// References:
    /// - ADR-1406 D3: a rebuilt display group keeps its sessions by group name and console id.
    fn watched_head(&mut self, h: usize, name: &str) -> Option<&mut Head> {
        if self.heads.get(h).is_some_and(|head| head.name() == name) {
            self.heads.get_mut(h)
        } else {
            self.heads.iter_mut().find(|head| head.name() == name)
        }
    }

    /// Puts `pty`, the session of head `h`'s console `id`, in the loop,
    /// which feeds its output to the console's terminal.
    pub(super) fn watch(&self, h: usize, id: u64, pty: &mut Pty) -> io::Result<()> {
        let name = self
            .heads
            .get(h)
            .ok_or(io::ErrorKind::NotFound)?
            .name()
            .to_owned();
        pty.insert(&self.handle, move |app: &mut App| {
            app.watched_head(h, &name)?
                .console_mut(id)?
                .session
                .watched()
        })
    }

    /// Puts the socket of head `h`'s console `id`'s session process in the
    /// loop, which reads what it sends as it comes. The watch ends with
    /// the socket: when the process closes it, when the console goes, or
    /// when a new process takes the console's session over.
    #[cfg(feature = "session-processes")]
    pub(super) fn watch_remote(&self, h: usize, id: u64) {
        use vtium_platform::calloop::generic::Generic;
        use vtium_platform::calloop::{Interest, Mode, PostAction};
        let Some(head) = self.heads.get(h) else {
            return;
        };
        let name = head.name().to_owned();
        let Some(session) = head.consoles().find(|c| c.id == id).map(|c| &c.session) else {
            return;
        };
        let generation = session.generation();
        let socket = match session.remote_socket().map(|s| s.try_clone_to_owned()) {
            Some(Ok(socket)) => socket,
            Some(Err(e)) => {
                words::cannot_watch_consoles_session(&e, crate::log_to::warn("session"));
                return;
            }
            None => return,
        };
        let watched = self.handle.insert_source(
            Generic::new(socket, Interest::READ, Mode::Level),
            move |_, _, app: &mut App| {
                let session = app
                    .watched_head(h, &name)
                    .and_then(|head| head.console_mut(id))
                    .map(|c| &mut c.session)
                    .filter(|s| s.generation() == generation);
                match session.and_then(crate::head::console::Session::read_remote) {
                    Some(read) if !read.closed => Ok(PostAction::Continue),
                    _ => Ok(PostAction::Remove),
                }
            },
        );
        if let Err(e) = watched {
            words::cannot_watch_consoles_session_2(&e.error, crate::log_to::warn("session"));
        }
    }

    /// Opens a console on head `h` at `now`, after the console it shows,
    /// and starts the head's login in it (ADR-1401 D1, D5), unless the head
    /// has `display-group-consoles-max` consoles or every head together has
    /// `consoles-max`: then nothing opens, and vtium logs a line and shows
    /// a brief line on the head's on-screen display. A console whose login
    /// cannot start leaves, and the head shows a notice. Returns whether
    /// one opened.
    pub(super) fn open_console(&mut self, h: usize, now: Instant) -> bool {
        let total: usize = self
            .heads
            .iter()
            .filter(|head| !head.notice_only)
            .map(Head::console_count)
            .sum();
        let caps = self.caps;
        let osd = self.osd;
        let App {
            heads,
            config,
            scrollback,
            scrollback_bytes,
            clock,
            ..
        } = self;
        let Some(head) = heads.get_mut(h) else {
            return false;
        };
        let n = head.console_count();
        let full = if n >= caps.head {
            words::head_console_opens_head(head.name(), n, crate::log_to::warn(module_path!()));
            Some(crate::notice::words::no_more_consoles(head.name(), n))
        } else if total >= caps.total {
            words::head_console_opens_every(
                head.name(),
                total,
                crate::log_to::warn(module_path!()),
            );
            Some(crate::notice::words::no_more_consoles_together(total))
        } else {
            None
        };
        if let Some(line) = full {
            head.show_brief(line, osd);
            return false;
        }
        let term = crate::head::terminal(config, *scrollback, *scrollback_bytes, Rc::clone(clock));
        let since = now.saturating_duration_since(self.epoch);
        let (id, at) = head.open_console(term, since);
        log::info!("display-group {}: console {id} opens", head.name());
        // The session starts while the console is hidden, so a session that
        // cannot start leaves the console shown before told nothing. That
        // leaves the run alive: the console leaves, and the head says so,
        // since vtium never keeps a console with no session (the README's
        // "The session").
        // That the console did not open is a notice of a problem. It shows
        // at every level of `osd` but `silent`, where the log line alone
        // holds it, and it goes as the guards' notices go.
        //
        // References:
        // - ADR-1401 D5: the notice of a console that did not open.
        if let Err(why) = self.start_session(h, id) {
            if let Some(head) = self.heads.get_mut(h) {
                words::head_console_does_open(
                    head.name(),
                    id,
                    &why,
                    crate::log_to::warn(module_path!()),
                );
                head.drop_hidden(id);
                head.add_notice(crate::notice::words::NO_CONSOLE_OPENED);
            }
            return false;
        }
        let visible = self.awake;
        if let Some(head) = self.heads.get_mut(h) {
            head.show(at, visible);
        }
        // The head lays the console it shows out on its displays.
        self.relayout(h);
        true
    }

    /// The programs of head `h`'s consoles that exited
    /// ([`session`]): each starts again in its console, ends its console
    /// under `oneshot`, or ends vtium after too many quick exits; under
    /// `oneshot` vtium ends once no head that started still runs.
    /// Returns the head's index after a reload or the end of a preview.
    fn child_exited(&mut self, h: usize, now: Instant) -> Option<usize> {
        let since = now.saturating_duration_since(self.epoch);
        let exited: Vec<(u64, std::process::ExitStatus, bool)> = self
            .heads
            .get_mut(h)
            .into_iter()
            .flat_map(Head::consoles_mut)
            .filter_map(|c| {
                // A session vtium took back from an earlier vtium. A
                // console whose session runs in its session process holds
                // no pty, and the root process reported its real status.
                let adopted = c.session.pty().is_some_and(Pty::adopted);
                c.session.take_exit().map(|status| (c.id, status, adopted))
            })
            .collect();
        // A vtium.conf that waits for the next session applies before the
        // console's next session starts.
        let mut h = if exited.is_empty() {
            h
        } else {
            self.reload_waiting(h, now)?
        };
        for (id, status, adopted) in exited {
            if adopted {
                // vtium did not start it, so it cannot read its status
                // (ADR-1401 D13).
                let name = self.heads.get(h).map(Head::name).unwrap_or_default();
                log::info!(
                    "display-group {name}: console {id}: its session, which outlived the last vtium, ended; vtium did not start it, so its exit status is not known"
                );
            } else {
                log::info!("child exited: {status}");
            }
            // The session that sent setBackground ended: its hand-over
            // ends (ADR-1401 D16). So does the trial of a look it asked
            // for, and the look it kept, however the console goes on.
            self.hand_over_session_ended(h, id);
            // A preview can put another group at this index. Each remaining exit belongs to this group by name, and console ids are local to the group.
            //
            // References:
            // - ADR-1406 D3: a rebuilt display group keeps its sessions by group name and console id.
            h = self.look_session_ended(h, id, now)?;
            let head = self.heads.get_mut(h)?;
            // A head kept for its sessions starts no new one: the console
            // closes as its session ends (ADR-1406 D6).
            let oneshot = self.oneshot || head.kept_for_sessions;
            let after = head.exited(id, since, oneshot);
            // Before the console's next session starts, at the size it
            // returns to.
            if matches!(after, Some(AfterExit::Restart | AfterExit::Ended)) {
                self.restore_font(h, id);
            }
            match after {
                // No login starts in the turn vtium exits, which hangs
                // every session up.
                Some(AfterExit::Restart) if self.exit.is_none() => self.spawn(h, id),
                Some(AfterExit::GaveUp) => self.gave_up(),
                Some(AfterExit::Restart | AfterExit::Ended) | None => {}
            }
        }
        if let Some(exit) = session::exit_due(&self.heads) {
            self.request_exit(exit);
        }
        Some(h)
    }

    /// A session kept ending as soon as it started, which ends the run
    /// (ADR-1401 D1): every head's sessions hang up as vtium leaves, and
    /// under the open policy vtium exits with status 1 for the unit's
    /// getty. Under the closed policy a getty's login would take any
    /// keyboard (D9), so vtium hangs every session up and holds its VT: no
    /// session starts again, no input is delivered, every display a head
    /// held goes dark, and the display guard lights the boot display for a
    /// notice alone, which stays as long as vtium runs.
    fn gave_up(&mut self) {
        if self.rules.policy == Policy::Open {
            log::error!("{}", words::SESSION_KEPT_ENDING_SOON);
            self.request_exit(Exit::TooQuick);
            return;
        }
        log::error!("{}", words::SESSION_KEPT_ENDING_SOON_2);
        self.stopped = true;
        self.focus = None;
        for head in &mut self.heads {
            head.stop();
        }
        self.guard_lit = None;
        let lit = std::mem::take(&mut self.lit);
        self.dark.extend(lit);
        self.unlit.clear();
        self.darken();
        // No rule, so no display joins a head again and the display guard
        // lights the boot display for the notice alone. The heads stay, each
        // isolated as the file wrote it, so a keyboard asking an isolated
        // head still switches no VT, whatever else delivers.
        self.rules = vtium_settings::Config {
            policy: Policy::Closed,
            heads: std::mem::take(&mut self.rules.heads),
            survivors: true,
            ..vtium_settings::Config::default()
        };
        self.guard_due = true;
    }

    /// What head `h`'s programs asked this turn: each console's OSC 52
    /// selection and BEL; the shown console's OSC 50 font, XTWINOPS 8 grid
    /// and blank sequences, which a hidden console's wait for it to be
    /// shown, since the font, the grid and the displays are the head's;
    /// every console's setBackground and setForeground; and their exits.
    /// Returns whether any of its consoles sent BEL, which [`App::turn`]
    /// rings.
    pub(super) fn session_turn(&mut self, h: usize, now: Instant) -> bool {
        let Some(head) = self.heads.get_mut(h) else {
            return false;
        };
        // The console has no system clipboard: a selection OSC 52 set is
        // held for a paste, or dropped under `no-clipboard-write`.
        // Any console's BEL rings the VT under `bell`, a hidden console's as
        // well as the shown one's. The terminal takes OSC 50 only under
        // `allow-font-ops`, apart from the trial of a look.
        // What the console's session process answered since: the
        // notices of what the compositor refused, and the copies.
        #[cfg(feature = "session-processes")]
        head.session_answers(&mut self.selection);
        let mut bell = false;
        let mut font = None;
        let mut look = None;
        let shown = head.console.id;
        for console in head.consoles_mut() {
            let session = &mut console.session;
            if let Some(Request::Clipboard(selection)) = session.request(Kind::Clipboard, true)
                && self.clipboard_write
            {
                self.selection = Some(selection);
            }
            bell |= session.request(Kind::Bell, true).is_some();
            match session.request(Kind::Font, console.id == shown) {
                Some(Request::Font(name)) => font = Some(name),
                Some(Request::Look(text)) => look = Some((console.id, text)),
                _ => {}
            }
        }
        if let Some(name) = font {
            self.switch_font(h, &name);
        }
        // The trial of a look, from any program, under `allow-font-ops`
        // or not, since the person keeps it only by a key.
        if let Some((console, text)) = look {
            self.look_trial_asked(h, console, &text, now);
        }
        // And XTWINOPS 8 only under `allow-window-ops`.
        if let Some(Request::Grid(request)) = self.shown_request(h, Kind::Grid) {
            self.request_grid(h, request);
        }
        // setBackground and setForeground under `allow-display-ops`, from
        // every console, before the exits, which end a hand-over too.
        self.display_requests(h);
        // After the exit, whose respawn's RIS returns the blank to
        // `dpms-timeout` for the next session.
        if let Some(h) = self.child_exited(h, now)
            && let Some(Request::Blank(request)) = self.shown_request(h, Kind::Blank)
            && self.program_blank
        {
            self.blank_request(request, now);
        }
        bell
    }

    /// The request of `kind` that head `h`'s shown console made, if any.
    fn shown_request(&mut self, h: usize, kind: Kind) -> Option<Request> {
        let head = self.heads.get_mut(h)?;
        head.console.session.request(kind, true)
    }
}
