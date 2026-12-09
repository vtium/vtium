//! The end of each turn of the loop and the timers: what vtium does after
//! each dispatch, and how long the loop may wait before the next.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use vtium_platform::input::DeviceInput;
use vtium_platform::udev::DeviceEvent;
use vtium_platform::vt::{Switch, VtEvent};

use crate::blink::Timer;
use crate::head::Head;
use crate::helper::Helper;

use super::drawing::render_timer_line;
use super::words;
use super::{App, Exit, LEAVE_WAIT, Leaving, RELEASE_BOUND, after};

impl App {
    /// Tells `watchdog` at the end of each turn that the loop still turns,
    /// once its word is due. systemd's watchdog, or under the split the
    /// broker, then knows that the loop runs.
    pub fn set_watchdog(&mut self, watchdog: crate::survive::notify::Watchdog) {
        self.watchdog = Some(watchdog);
    }

    /// One turn's end: every source drained, the timers due run, and the
    /// displays drawn where something asks.
    pub fn turn(&mut self, now: Instant) {
        let events: Vec<VtEvent> = self.vt.events().collect();
        for e in events {
            self.vt_event(e, now);
        }
        // After the VT's events, so none shows once the VT is released, and
        // before the devices', so a flip they queue is read this turn.
        self.frames(now);
        #[cfg_attr(not(test), expect(unused_mut, reason = "a test adds its events"))]
        let mut devices: Vec<DeviceEvent> = self
            .udev
            .as_mut()
            .map(|u| u.events().collect())
            .unwrap_or_default();
        #[cfg(test)]
        devices.splice(0..0, std::mem::take(&mut self.queued_devices));
        self.device_events(devices, now);
        self.settled_videos();
        let nodes: Vec<PathBuf> = self.videos.keys().cloned().collect();
        for node in nodes {
            let events = self
                .videos
                .get_mut(&node)
                .map(|v| v.events())
                .unwrap_or_default();
            for e in events {
                self.video_event(&node, e, now);
            }
        }
        self.let_go_of_gone_cards();
        if std::mem::take(&mut self.keyboard_check) && !self.routes.any_keyboard() {
            let line = crate::notice::words::NO_KEYBOARD;
            log::warn!("{line}");
            self.notice(line);
        }
        self.take_focus();
        self.guard();
        self.attachment(now);
        self.first_start(now);
        // After the VT's events and the guards, which may have taken the
        // keyboards from a console.
        self.let_go_of_held_keys();
        // A display that never reports asleep does not keep the VT past
        // the release's bound, nor DRM master once the VT goes (ADR-1500
        // D7, the note of 2026-11-29).
        let late = self.release_by.is_some_and(|by| now >= by);
        if let Some(r) = &self.releasing
            && (r.is_empty() || late)
        {
            if !r.is_empty() {
                let cards: Vec<String> = r.iter().map(|n| n.display().to_string()).collect();
                words::did_let_go_displays(
                    cards.join(", "),
                    RELEASE_BOUND.as_secs(),
                    crate::log_to::warn(module_path!()),
                );
                // Each card still asleep only in part lets go first, as a
                // DRM card drops DRM master, so the program the VT goes to
                // can take it.
                for node in r.clone() {
                    if let Some(video) = self.videos.get_mut(&node) {
                        video.let_go_now();
                    }
                }
            }
            self.releasing = None;
            self.release_by = None;
            if let Err(e) = self.vt.acknowledge_release() {
                words::cannot_let_vt_go(&e, crate::log_to::warn(module_path!()));
            }
        }
        let inputs: Vec<DeviceInput> = match &mut self.input {
            Some(input) => input.device_events(self.vt.as_vt()).collect(),
            None => Vec::new(),
        };
        for head in &mut self.heads {
            head.tracking_changed();
        }
        for e in inputs {
            self.drained_input(e, now);
        }
        self.report_focus();
        // One ring a turn, however many consoles of however many heads
        // sent BEL: the heads share the one VT.
        let mut bell = false;
        for h in 0..self.heads.len() {
            bell |= self.session_turn(h, now);
        }
        if bell && self.bell {
            self.vt.bell();
        }
        // After the sessions' turns, whose respawns drop a request out,
        // and before the draw, which shows what a reply placed.
        #[cfg(feature = "images")]
        for head in &mut self.heads {
            head.image_turn(now, self.image_helpers.as_ref(), &self.handle);
        }
        #[cfg(all(feature = "images", feature = "session-processes"))]
        self.image_helper_asks();
        // A blank from outside waits for no trial: the trial holds the
        // blank off until it ends (ADR-1401 D12).
        match self.order.take() {
            Some(crate::blank::Order::Blank) if self.trial_runs() => {
                log::info!("{}", super::words::BLANK_IN_TRIAL);
            }
            // nor for the labels of `identify` (ADR-1401 D12)
            Some(crate::blank::Order::Blank) if self.labels_show() => {
                log::info!("{}", super::words::BLANK_IN_IDENTIFY);
            }
            Some(order) => self.outside_order(order, now),
            None => {}
        }
        // A reload SIGHUP asked for, after the sessions' turns and before
        // the draw, so the draw shows what it applied.
        self.reload_turn(now);
        // A start of the heads again that waited for the VT, or for the end
        // of a kept head's last session.
        self.reheads_turn();
        // After the reload and the start of the heads again, so each head
        // the trial's candidate gave shows its notice, and before the
        // timers, whose blank the trial holds off.
        self.trial_turn(now);
        // as the trial's notice, the labels of `identify` hold the blank off
        self.labels_turn(now);
        self.timers(now);
        // after the timers, whose blank stops the clock, and before the
        // draw, which takes the frames the clock asks for
        #[cfg(all(feature = "gpu", feature = "filters"))]
        self.clock_turn(now);
        self.helper_turn(now);
        self.pointer_turn(now);
        if self.awake {
            self.draw(now);
            // after the draw, so a display that sent a frame makes none
            self.start_glyphs();
        }
        // after the draw, whose frames may first show the trial's notice
        self.trial_drawn(now);
        // The draw's commits and the timers' power changes may find a card
        // removed after its events were drained.
        self.let_go_of_gone_cards();
        self.report(now);
        // After the layouts, the reload and the sessions' output, which
        // change what a head draws.
        self.head_lines();
        // After the guards, the reload and the input, which change what the
        // state file reports.
        self.state_turn();
        // A synchronized update's end stops the terminal only until the
        // displays take the finished frame. No display draws a hidden
        // console, nor any console while the VT is not shown or the
        // displays are blanked, so those take output again at once.
        for head in &mut self.heads {
            head.console.session.turn_end(self.awake);
            for console in &mut head.hidden {
                console.session.turn_end(false);
            }
        }
        let flipping = self.heads.iter().any(|head| {
            head.views.iter().any(|((node, _), v)| {
                v.away() || self.videos.get(node).is_some_and(|d| d.is_flipping(v.id))
            })
        });
        if let Some(wait) = self.wait.turn(now, self.presented, flipping) {
            words::display_appeared_within_display(
                wait.as_secs(),
                crate::log_to::error(module_path!()),
            );
            self.request_exit(Exit::NoDisplay);
        }
        self.sync_kept();
        self.exiting(now);
        // Last, so a turn that hangs anywhere before it sends nothing.
        if let Some(watchdog) = &mut self.watchdog {
            watchdog.turn(now);
        }
    }

    fn timers(&mut self, now: Instant) {
        let awake = self.awake;
        for head in &mut self.heads {
            if head.notice_due.is_some_and(|d| d <= now) {
                head.notices_timed_out();
            }
            head.kernel_turn(now);
            if head.osd_due.is_some_and(|d| d <= now) {
                head.osd_due = None;
                head.osd_shown = false;
            }
            head.brief_turn(now);
            if let Some(due) = head.text_due.filter(|&d| d <= now) {
                head.draw_now |= head.console.session.blink_fired(Timer::Text, awake);
                head.text_due = Some(after(due, crate::blink::TEXT_PERIOD));
            }
            // The cursor's interval can differ from the one its timer was
            // armed with: a program set another with `CSI 16 ; n ]`, or
            // another console of the head is shown now. The phase that is
            // running keeps its end, so a program that keeps changing the
            // interval never stops the blink, and a longer interval never
            // stretches that phase. A shorter interval ends the phase
            // within the new interval. Each later phase lasts the new
            // interval.
            //
            // A program changes the cursor's style at any moment: a style
            // that blinks starts the timer from now, and a steady one
            // stops it with the cursor shown.
            let (runs, every) = head.console.session.cursor_blink(awake);
            match (runs, head.cursor_due) {
                (true, None) => head.cursor_due = Some((after(now, every), every)),
                (false, Some(_)) => {
                    head.cursor_due = None;
                    head.draw_now = true;
                }
                _ => {}
            }
            if let Some((due, armed)) = head.cursor_due {
                if armed != every && due > now {
                    head.cursor_due = Some((due.min(after(now, every)), every));
                } else if due <= now {
                    head.draw_now |= head.console.session.blink_fired(Timer::Cursor, awake);
                    head.cursor_due = Some((after(due, every), every));
                }
            }
            // SGR 6's rapid blink and the time limit of a synchronized
            // update are the session's own timers.
            let tick = head.console.session.tick(now, awake, head.draw_now);
            head.draw_now |= tick.draw;
            if tick.expired {
                for v in head.views.values_mut() {
                    if let Some(t) = &mut v.timer {
                        t.expired();
                    }
                }
            }
        }
        // While the VT is another's its displays are not vtium's to blank,
        // and its countdown waits for the acquire.
        if self.vt.is_active() && self.blank.fire(now) {
            self.blank_now(now);
        }
        #[cfg(feature = "images")]
        self.animate(now);
    }

    /// Each head's frame clock at this turn: it learns whether vtium's VT
    /// is shown with its terminals awake, whether the displays are
    /// blanked, the head's `look-clock`, and, for each display, whether it
    /// draws on the GPU path a chain that reads the time or its previous
    /// frame, and its refresh interval. A change of the head's vtlook
    /// starts every animation again from time 0. Each display that stops
    /// drawing on the clock, or starts again under a new vtlook, has its
    /// pipeline free its history, so the next run starts with an empty
    /// one. The displays the clock asks draw at the turn's end.
    ///
    /// References:
    /// - ADR-1305 D1: a change of look restarts the head's clock at 0.
    /// - ADR-1305 D3: the five conditions under which a display draws on the clock, and that a display that stops frees its history.
    #[cfg(all(feature = "gpu", feature = "filters"))]
    fn clock_turn(&mut self, now: Instant) {
        let shown = self.awake;
        let blanked = self.blank.blanked();
        for head in &mut self.heads {
            let gpu = head
                .painter
                .as_ref()
                .is_some_and(|p| p.known() && p.path() == crate::painter::Path::Gpu);
            let clock = &mut head.frame_clock;
            let ran: Vec<_> = head
                .views
                .keys()
                .filter(|key| clock.runs((*key).clone()))
                .cloned()
                .collect();
            clock.set_rate(head.look_clock, now);
            if shown {
                clock.activate(now);
            } else {
                clock.deactivate(now);
            }
            if blanked {
                clock.blank(now);
            } else {
                clock.wake(now);
            }
            clock.retain(|key| head.views.contains_key(key), now);
            for (key, view) in &head.views {
                clock.set_display(key.clone(), gpu && view.draws_clocked(), view.refresh, now);
            }
            let new_look = std::mem::take(&mut head.look_changed);
            if new_look {
                clock.new_look(now);
            }
            if let Some(painter) = &mut head.painter {
                for key in ran {
                    if new_look || !clock.runs(key.clone()) {
                        painter.stop_clock(key);
                    }
                }
            }
        }
    }

    /// Each console's animation clock at this turn (ADR-1102 D3): the
    /// shown console's plays while the VT is ours, its displays are lit
    /// and it has one, and a hidden console's only answers its program's
    /// commands. A frame that changes on a shown console draws its head.
    #[cfg(feature = "images")]
    fn animate(&mut self, now: Instant) {
        let lit = self.awake && !self.blank.blanked();
        for head in &mut self.heads {
            let shown = lit && !head.views.is_empty();
            head.draw_now |= head.console.session.animate(now, shown);
            for console in &mut head.hidden {
                console.session.animate(now, false);
            }
        }
    }

    /// The render timer's figures for each display, once a second: its
    /// line in the log under `render-timer=log` or `both`, and its line in
    /// the on-screen display's box under `osd` or `both`, and the console
    /// redraws the display so the new line shows. That frame counts in the
    /// next second's figures, so they include the cost of showing them.
    fn report(&mut self, now: Instant) {
        for head in &mut self.heads {
            if let Some(line) = head.figures_line(now) {
                log::debug!(target: "render", "{line}");
            }
        }
        let Some(due) = self.timer_due.filter(|&d| d <= now) else {
            return;
        };
        self.timer_due = Some(after(due, Duration::from_secs(1)));
        let (log, osd) = self.render_timer();
        for head in &mut self.heads {
            let mut shows = false;
            for ((node, id), view) in &mut head.views {
                let px = u64::from(view.size.0).saturating_mul(u64::from(view.size.1));
                let Some(report) = view
                    .timer
                    .as_mut()
                    .and_then(|t| t.report(Duration::from_secs(1), px))
                else {
                    continue;
                };
                if log {
                    log::info!(target: "terminal", "{}", render_timer_line(&report, node, *id));
                }
                if osd {
                    view.timer_line = Some(report.osd());
                    shows = true;
                }
            }
            head.draw_now |= shows;
        }
    }

    fn exiting(&mut self, now: Instant) {
        if self.exit.is_none() {
            return;
        }
        match self.leaving {
            None => {
                self.deactivate();
                // The sessions a keeper holds run on for the next vtium
                // (ADR-1401 D13); every other session is hung up.
                self.release_sessions();
                for console in self.heads.iter_mut().flat_map(Head::consoles_mut) {
                    console.session.set_pty(None);
                }
                self.leaving = Some(match self.vt.leave() {
                    Ok(Switch::Pending) => Leaving::Until(after(now, LEAVE_WAIT)),
                    Ok(Switch::Done) => Leaving::Done,
                    Err(e) => {
                        words::cannot_switch_back(&e, crate::log_to::warn(module_path!()));
                        Leaving::Done
                    }
                });
            }
            Some(Leaving::Until(deadline)) => {
                if now >= deadline || !self.vt.is_active() && self.releasing.is_none() {
                    self.leaving = Some(Leaving::Done);
                }
            }
            Some(Leaving::Done) => {}
        }
    }

    /// The longest the loop may wait before the next turn: until the next
    /// timer the app keeps is due.
    pub fn next_wake(&self, now: Instant) -> Option<Duration> {
        let mut due: Vec<Instant> = Vec::new();
        due.extend(self.timer_due);
        due.extend(self.watchdog.as_ref().map(|w| w.due()));
        if self.releasing.is_some() {
            due.extend(self.release_by);
        }
        due.extend(self.wait.due());
        if self.vt.is_active() {
            due.extend(self.blank.deadline());
        }
        for head in &self.heads {
            due.extend(head.text_due);
            due.extend(head.cursor_due.map(|(d, _)| d));
            due.extend(head.console.session.due());
            due.extend(head.views.values().filter_map(|v| v.wait.due()));
            due.extend(head.figures.due);
            due.extend(head.hangup_due);
            due.extend(head.notice_due);
            due.extend(head.pause_notice_due());
            due.extend(head.kernel_due());
            due.extend(head.osd_due);
            due.extend(head.brief_due());
            // a display's next clock frame under a cap, or a flip overdue
            #[cfg(all(feature = "gpu", feature = "filters"))]
            due.extend(head.frame_clock.due(now));
            // a display's next frame of a slide whose flip is overdue
            #[cfg(feature = "smooth-scroll")]
            due.extend(head.views.values().filter_map(|v| v.slide_due(now)));
            // a trial ends at its bound on a console where nothing else
            // is due, as when vtium-config was killed during its countdown
            due.extend(head.trial.as_ref().map(super::trial::Trial::until));
            #[cfg(feature = "images")]
            due.extend(head.image_due());
        }
        for frit in self.frits.values() {
            due.extend(frit.helper.as_ref().and_then(Helper::deadline));
        }
        // a trial of a configuration counts down on screen, and goes back
        // by itself at its bound
        due.extend(self.trial_due(now));
        // a display's label of `identify` goes
        due.extend(self.labels_due());
        due.extend(self.pointer_deadlines());
        // A notice's time runs out while the displays draw, and its screen
        // has no other timer, since its cursor is hidden (ADR-1401 D3).
        if self.awake {
            due.extend(
                self.notices
                    .values()
                    .filter(|n| !n.parked)
                    .filter_map(|n| n.due),
            );
        }
        if let Some(Leaving::Until(d)) = self.leaving {
            due.push(d);
        }
        // A card let go after the turn's guard leaves the guard owed.
        if self.leaving == Some(Leaving::Done) || self.guard_due {
            return Some(Duration::ZERO);
        }
        // The rest of a read waits in the pty while the terminal takes no
        // output, as after a synchronized update's end. Once the turn has
        // drawn and the terminal takes output again, the loop feeds it at
        // once. calloop does not shorten its wait for the idle callback that
        // feeds it, so the wait itself is zero. While the terminal still
        // takes nothing, the loop waits for what it waits on, such as the
        // display's flip, and does not spin.
        //
        // References:
        // - ADR-1401 D2, the note of 2026-11-17: the loop wakes at once for
        //   the rest of the read.
        let owed = self
            .heads
            .iter()
            .flat_map(Head::consoles)
            .any(|c| c.session.feed_owed());
        if owed {
            return Some(Duration::ZERO);
        }
        due.into_iter()
            .min()
            .map(|d| d.saturating_duration_since(now))
    }
}
