//! Identifying the displays: the control socket's `identify` labels every
//! lit display at once, so a person setting up vtium.conf can tell which
//! display is which.
//!
//! Each display that is lit in a head gets a label of its own, even when
//! its head spans several displays: the display's label from vtium.conf's
//! `[labels]`, or else its connector, then the name of the head that holds
//! it, such as `Left monitor · desk`. The label is the first line of the
//! box at the display's top, above the on-screen display's line and the
//! render timer's line, in the on-screen display's colors. Under `osd =
//! minimal`, which draws no box, the label shows a box for its time. A
//! display that a program holds gets none, since that program draws it,
//! and neither does a dark display or the notice screen.
//!
//! A label shows for 5 s from the first frame that draws it, so a request
//! made while another VT is shown labels the displays once vtium's VT is
//! shown again. A second request while labels show starts their 5 s
//! again. While a label shows, vtium wakes the displays and holds off the
//! blank, so the person sees every display at once.
//!
//! `osd = off` and `osd = silent` hide the labels, as they hide the
//! on-screen display. vtium answers `ok` when it labelled at least one
//! display, and `error osd-off` when it labelled none.
//!
//! References:
//! - ADR-1401 D12, "The overlay": one request labels every lit display at once for 5 s, by its `[labels]` label else its connector, and the head that holds it; `osd = off` and `silent` draw nothing and answer `error osd-off`.
//! - ADR-1401 D12, "The 5 s start when the label is drawn": the count from the first frame, a second request, and the displays woken with the blank held off.
//! - ADR-1401 D12, "Which displays get a label": every lit display, none for a held, dark or notice display, and the answer.
//! - ADR-1401 D12, "Where the label sits and what it says": the box's first line, the box under `osd = minimal`, and a trial's countdown first.
//! - ADR-1401 D16: a display a program holds is that program's to draw.

use std::time::{Duration, Instant};

use vtium_settings::control::IdentifyAnswer;

use super::{App, words};

/// How long a display shows its label, from the first frame that draws it.
pub(super) const LABEL_SHOWN: Duration = Duration::from_secs(5);

impl App {
    /// The control socket's `identify`: labels every display lit in a head
    /// whose on-screen display may show, each from its next frame for
    /// [`LABEL_SHOWN`] afresh, wakes the displays at once, and answers
    /// whether it labelled any.
    pub(crate) fn identify(&mut self, now: Instant) -> IdentifyAnswer {
        if !self.osd.draws_status() {
            log::info!("{}", words::IDENTIFY_OSD_OFF);
            return IdentifyAnswer::OsdOff;
        }
        let mut labelled = 0_usize;
        let mut silenced = false;
        for head in &mut self.heads {
            if head.notice_only {
                continue;
            }
            if head.silent() {
                silenced |= !head.views.is_empty();
                continue;
            }
            let name = head.name().to_owned();
            for key in head.views.keys() {
                let Some(identity) = self.lit.get(key) else {
                    continue;
                };
                if self.hand_overs.given_up(&key.0) {
                    continue;
                }
                let display = self
                    .rules
                    .label(identity)
                    .map(|l| l.text.clone())
                    .or_else(|| identity.connector.clone())
                    .or_else(|| self.videos.get(&key.0).map(|v| v.name(key.1)))
                    .unwrap_or_default();
                let text = crate::notice::words::display_label(&display, &name);
                head.labels.insert(key.clone(), (text, None));
                labelled = labelled.saturating_add(1);
                head.draw_now = true;
            }
        }
        if labelled == 0 {
            log::info!(
                "{}",
                if silenced {
                    words::IDENTIFY_OSD_OFF
                } else {
                    words::IDENTIFY_NO_DISPLAY
                }
            );
            return IdentifyAnswer::OsdOff;
        }
        log::info!("{}", words::identifying(labelled));
        // the displays wake at once, as a key would wake them
        self.activity(now);
        IdentifyAnswer::Ok
    }

    /// Whether a display shows its label, or is to show it at its next
    /// frame.
    pub(super) fn labels_show(&self) -> bool {
        self.heads.iter().any(|h| !h.labels.is_empty())
    }

    /// The labels at `now`, before the turn draws: each label whose time
    /// has run out goes, and so does the label of a display that left its
    /// head. While any shows, the displays stay awake and the blank's
    /// countdown starts again at each turn.
    pub(super) fn labels_turn(&mut self, now: Instant) {
        for head in &mut self.heads {
            let before = head.labels.len();
            let views = &head.views;
            head.labels
                .retain(|key, (_, due)| views.contains_key(key) && due.is_none_or(|d| d > now));
            head.draw_now |= head.labels.len() != before;
        }
        if self.labels_show() {
            self.wake(now);
        }
    }

    /// When the next label goes.
    pub(super) fn labels_due(&self) -> Option<Instant> {
        self.heads
            .iter()
            .flat_map(|h| h.labels.values())
            .filter_map(|&(_, due)| due)
            .min()
    }
}
