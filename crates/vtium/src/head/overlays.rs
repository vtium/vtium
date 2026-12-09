//! What a head shows of its own over its consoles: the notice screen
//! that the display guard lights, the countdown of a trial of a new
//! configuration, vtium's notices, the notice of an output that waits for
//! the font helper, the on-screen display and its brief line, and the
//! kernel's messages with their countdown, each for as long as it shows.
//!
//! References:
//! - ADR-1401 D12, "The countdown starts when the person can see it": the trial's notice on every lit display.
//! - ADR-1401 D5: the on-screen display, its brief line, and the notices each `osd` level shows.
//! - ADR-1401 D7: vtium's notices and the notice screen.
//! - ADR-1401 D15: the kernel's messages and how long they show.

use std::time::{Duration, Instant};

use crate::config::Config;
use crate::term::Term;

#[cfg(doc)]
use super::NOTICE_SHOWN;
use super::{Head, KERNEL_MAX, KERNEL_SHOWN, NOTICES_MAX, PAUSE_NOTICE_AFTER};

impl Head {
    /// The screen the display guard lights on the boot display for a
    /// notice alone, under the closed policy (ADR-1401 D9): a head the file
    /// does not declare, with no name and no session, which no input
    /// reaches. Its notice stays for as long as it is lit (D7), on a
    /// screen with no cursor.
    pub(crate) fn notice_screen(config: &Config, term: Term) -> Head {
        let mut head = Head::new("", config, Vec::new(), term);
        head.notice_only = true;
        head.console.session.feed(b"\x1b[?25l");
        head
    }

    /// Whether vtium.conf sets `osd = silent` for the head, which hides
    /// what vtium draws of its own on it.
    pub(crate) fn silent(&self) -> bool {
        self.silent
    }

    /// Shows `text` alone as the notice screen's notice.
    pub(crate) fn set_notice(&mut self, text: &str) {
        self.report = None;
        self.notices.clear();
        self.notices.push(text.to_owned());
        self.compose_notices();
    }

    /// Shows `report` alone as the notice screen's notice, the panic
    /// screen's, which keeps its count and its next step on a display too
    /// small for all of it.
    pub(crate) fn set_report(&mut self, report: vtium_render::NoticeReport) {
        self.set_notice(&report.text());
        self.report = Some(report);
    }

    /// What vtium shows on the head of its own: that the shown console's
    /// session ended for good, above its notices, then the kernel's
    /// messages. Under `osd = silent` only the kernel's messages show.
    ///
    /// References:
    /// - ADR-1401 D5: the notices every level but `silent` shows.
    pub fn notice(&self) -> Option<&str> {
        (!self.shown.is_empty()).then_some(self.shown.as_str())
    }

    /// Shows `text` as the countdown's notice of a trial of a new
    /// configuration, above everything else the head shows, or ends it at
    /// `None`. It shows whatever `osd` says, since the trial waits for a
    /// key from the person who reads it, and a key does not end it.
    ///
    /// References:
    /// - ADR-1401 D12, "The countdown starts when the person can see it".
    pub(crate) fn set_trial_notice(&mut self, text: Option<&str>) {
        if self.trial_notice.as_deref() != text {
            self.trial_notice = text.map(str::to_owned);
            self.compose_notices();
        }
    }

    /// Whether a display of the head shows the countdown's notice of a
    /// trial from its next frame.
    pub(crate) fn shows_trial_notice(&self) -> bool {
        self.trial_notice.is_some() && !self.views.is_empty()
    }

    /// Writes what the head shows of its own again, after its notices,
    /// its shown console or a console's session changed.
    pub(crate) fn compose_notices(&mut self) {
        let ended = (self.console.ended && !self.silent).then(|| {
            if self.hidden.iter().any(|c| !c.ended) {
                &self.ended_notice_console
            } else {
                &self.ended_notice
            }
        });
        let hint = (!self.kernel.is_empty()).then(|| {
            crate::notice::words::esc_dismisses(
                self.notices.len().saturating_add(self.kernel.len()),
                self.kernel_left,
            )
        });
        let paused = (self.paused && !self.silent).then(|| crate::words::OUTPUT_PAUSED.to_owned());
        let text = self
            .trial_notice
            .iter()
            .chain(ended)
            .chain(&paused)
            .chain(&self.notices)
            .map(String::as_str)
            .chain(self.kernel.iter().map(String::as_str))
            .chain(hint.as_deref())
            .collect::<Vec<_>>()
            .join("\n");
        if text != self.shown {
            self.shown = text;
            self.draw_now = true;
        }
    }

    /// The on-screen display's dot, while it shows.
    pub fn mark(&self) -> Option<vtium_render::Mark> {
        self.mark
    }

    /// The on-screen display's line, while it shows.
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    /// Whether the head shows its on-screen display, or is to show it at
    /// its next frame (ADR-1401 D5).
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn shows_osd(&self) -> bool {
        self.osd_shown
    }

    /// The on-screen display shows `line` as its brief line from the
    /// head's next frame, which answers one press. Under `osd = off` and
    /// `osd = silent`, which `osd` gives, vtium shows no brief line, so the
    /// press leaves the screen as it was and draws no frame.
    ///
    /// References:
    /// - ADR-1401 D5: the brief line at a console cap.
    pub(crate) fn show_brief(&mut self, line: String, osd: crate::osd::Osd) {
        if !osd.draws_status() {
            return;
        }
        self.brief = Some(line);
        self.brief_due = None;
        self.draw_now = true;
    }

    /// The brief line, while it shows.
    pub(crate) fn brief(&self) -> Option<&str> {
        self.brief.as_deref()
    }

    /// When the brief line goes.
    pub(crate) fn brief_due(&self) -> Option<Instant> {
        self.brief_due
    }

    /// The brief line's time starts at its first frame, to end at `due`:
    /// once, while the head has a display to draw it on.
    pub(crate) fn arm_brief(&mut self, due: Instant) {
        if self.brief.is_some() && self.brief_due.is_none() && !self.views.is_empty() {
            self.brief_due = Some(due);
        }
    }

    /// The brief line goes once its time has passed at `now`.
    pub(crate) fn brief_turn(&mut self, now: Instant) {
        if self.brief_due.is_some_and(|d| d <= now) {
            self.brief_due = None;
            self.brief = None;
        }
    }

    /// The on-screen display shows from the head's next frame, its time
    /// afresh (ADR-1401 D5).
    pub(crate) fn show_osd(&mut self) {
        self.osd_shown = true;
        self.osd_due = None;
        self.draw_now = true;
    }

    /// The on-screen display the head showed, or was to show, is dropped:
    /// its last display went (ADR-1401 D5).
    pub(crate) fn drop_osd(&mut self) {
        self.osd_shown = false;
        self.osd_due = None;
    }

    /// Adds `text` to the head's notices, which show from its next frame
    /// for [`NOTICE_SHOWN`] afresh; a notice the head already shows is
    /// left as it is, its time with it. Under `osd = silent` the head adds
    /// nothing, and the caller's log line is all that holds the notice.
    ///
    /// References:
    /// - ADR-1401 D5, "Notices that only `osd = silent` hides".
    pub(crate) fn add_notice(&mut self, text: &str) {
        if self.silent || self.notices.iter().any(|n| n == text) {
            return;
        }
        if self.notices.len() >= NOTICES_MAX {
            self.notices.remove(0);
        }
        self.notices.push(text.to_owned());
        self.notice_due = None;
        self.compose_notices();
    }

    /// The shown console's program's output waits for the font helper's
    /// answer about a character cell when `held`, at `now`. Once it has
    /// waited [`PAUSE_NOTICE_AFTER`], the head shows a one-line notice that
    /// says why the output paused, above its other notices, and the notice
    /// goes when the output flows again. Under `osd = silent` the head
    /// shows no notice. A key does not end it, since the wait goes on.
    ///
    /// References:
    /// - Decision 185 of 2026-11-30 (vtium/vtium#477): a notice when a hold
    ///   lasts past 1 s.
    pub(crate) fn output_held(&mut self, held: bool, now: Instant) {
        let paused = if held {
            let since = *self.held_since.get_or_insert(now);
            now.saturating_duration_since(since) >= PAUSE_NOTICE_AFTER
        } else {
            self.held_since = None;
            false
        };
        if paused != self.paused {
            self.paused = paused;
            self.compose_notices();
        }
    }

    /// When the notice of a paused output is due, while the output waits
    /// and the notice does not show yet.
    pub(crate) fn pause_notice_due(&self) -> Option<Instant> {
        self.held_since
            .filter(|_| !self.paused)
            .and_then(|since| since.checked_add(PAUSE_NOTICE_AFTER))
    }

    /// Whether the head has notices that end.
    pub(crate) fn has_notices(&self) -> bool {
        !self.notices.is_empty()
    }

    /// The head's notices end: their time ran out.
    pub(crate) fn notices_timed_out(&mut self) {
        self.notice_due = None;
        self.notices.clear();
        self.compose_notices();
    }

    /// The head's notices and the kernel's messages on it end: a key
    /// reached it.
    pub(crate) fn end_notices(&mut self) {
        self.kernel.clear();
        self.kernel_due = None;
        self.notices_timed_out();
    }

    /// Adds the kernel's message `text` to the head (ADR-1401 D15), which
    /// shows it from the head's next frame; the oldest goes once the head
    /// shows [`KERNEL_MAX`]. The count starts again from [`KERNEL_SHOWN`].
    pub(crate) fn add_kernel(&mut self, text: &str) {
        if self.kernel.len() >= KERNEL_MAX {
            self.kernel.remove(0);
        }
        self.kernel.push(text.to_owned());
        self.kernel_due = None;
        self.kernel_left = KERNEL_SHOWN.as_secs();
        self.compose_notices();
    }

    /// Whether the head shows the kernel's messages.
    pub(crate) fn has_kernel(&self) -> bool {
        !self.kernel.is_empty()
    }

    /// The kernel's messages the head shows, oldest first.
    #[cfg(test)]
    pub fn kernel_messages(&self) -> impl Iterator<Item = &str> {
        self.kernel.iter().map(String::as_str)
    }

    /// The kernel's messages' time starts at `now`, the first frame that
    /// draws the newest on a display of the head.
    pub(crate) fn arm_kernel(&mut self, now: Instant) {
        if self.kernel.is_empty() || self.kernel_due.is_some() || self.views.is_empty() {
            return;
        }
        self.kernel_due = Some(now.checked_add(KERNEL_SHOWN).unwrap_or(now));
    }

    /// At `now`, the box's last line shows the whole seconds left, and the
    /// kernel's messages go once none is left.
    pub(crate) fn kernel_turn(&mut self, now: Instant) {
        let Some(due) = self.kernel_due else {
            return;
        };
        let left = due.saturating_duration_since(now);
        if left.is_zero() {
            self.kernel.clear();
            self.kernel_due = None;
            self.compose_notices();
            return;
        }
        // a part of a second counts as a whole one, so the line reads 15
        // for the first second and 1 for the last
        let secs = left
            .as_secs()
            .saturating_add(u64::from(left.subsec_nanos() > 0));
        if secs != self.kernel_left {
            self.kernel_left = secs;
            self.compose_notices();
        }
    }

    /// When the box's count next changes: the next whole second before the
    /// kernel's messages go, or their going.
    pub(crate) fn kernel_due(&self) -> Option<Instant> {
        let due = self.kernel_due?;
        let ahead = Duration::from_secs(self.kernel_left.saturating_sub(1));
        Some(due.checked_sub(ahead).unwrap_or(due))
    }

    /// What vtium draws over a display of the head: one box at the top
    /// holding the display's label `label` while `identify` shows it, the
    /// on-screen display's line, the display's render timer line `timer`,
    /// and the notices beneath them, a problem while a notice is in it,
    /// and the on-screen display's dot, in the colors vtium.conf sets.
    /// While a trial's countdown shows with a label, the countdown is the
    /// box's first line and the label comes next. The notice screen draws
    /// its notice alone, its report as a report.
    ///
    /// References:
    /// - ADR-1401 D12, "Where the label sits and what it says": the label first, above the on-screen display's line and the render timer's line, and a trial's countdown before it.
    pub(crate) fn overlay(&self, label: Option<&str>, timer: Option<&str>) -> super::view::Overlay {
        if let Some(text) = self.notice().filter(|_| self.notice_only) {
            let notice = match &self.report {
                Some(report) => vtium_render::Notice::report(report.clone()),
                None => vtium_render::Notice::new(text),
            };
            return super::view::Overlay::alone(notice, self.overlay_colors);
        }
        let top = super::view::box_lines(label, self.status.as_deref(), timer);
        if let (Some(top), Some(trial)) = (
            top.as_deref().filter(|_| label.is_some()),
            self.trial_notice.as_deref(),
        ) {
            // the countdown leads the head's notices, and the rest follow
            let rest = self
                .shown
                .strip_prefix(trial)
                .map(|r| r.trim_start_matches('\n'))
                .filter(|r| !r.is_empty());
            let lines: Vec<&str> = [trial, top].into_iter().chain(rest).collect();
            return super::view::Overlay::new(None, &lines, self.mark, self.overlay_colors);
        }
        let notices: Vec<&str> = self.notice().into_iter().collect();
        super::view::Overlay::new(top.as_deref(), &notices, self.mark, self.overlay_colors)
    }
}
