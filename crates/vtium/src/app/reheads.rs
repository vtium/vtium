//! The heads a head file runs, made at the start and started again in
//! place by a reload.
//!
//! At the start, vtium makes a head for each head of its VT that the head
//! file declares, each with no session yet. A reload that changes the
//! heads, the rules, the labels or a key that shapes a head or its
//! displays starts the heads again in place. vtium lets go of each head's
//! displays and render thread, places every display and input again by
//! the rules in force, and sets the displays' modes again on the DRM
//! master it already holds. Each head of a name the file still declares
//! keeps its consoles, with their ids, terminals, sessions, screens and
//! scrollback, so each console stays the console of the same id in the
//! head of the same name. A head the file adds opens its consoles when its
//! first display lights, as at a start.
//!
//! A head that the file removes or renames while it holds sessions keeps
//! running as it was: its displays, its inputs, its consoles and the
//! configuration it ran. A console of such a head closes as its session
//! ends, and once the last one has, vtium places the head's displays and
//! inputs by the reloaded rules, as it places a device plugged in. A head
//! that holds no session goes at once.
//!
//! vtium starts the heads again only while its VT is shown and no program
//! holds the displays through a hand-over, so a reload while another VT
//! shows starts them again when vtium's VT is shown again.
//!
//! References:
//! - ADR-1406 D3: the head rebuilt class, and a rebuild that waits for the VT.
//! - ADR-1406 D6: a head kept for its sessions, and a lowered console cap.
//! - ADR-1401 D13, item 6: each console goes to the head of the same name and the console of the same id.
//! - ADR-1401 D8: a device placed as one plugged in.

use std::collections::BTreeMap;
use std::path::PathBuf;

use vtium_platform::display::DisplayId;
use vtium_settings::Policy;

use super::devices::{dark_policy, mode_policy};
use super::{App, words};
use crate::config::keys;
use crate::head::route;
use crate::head::session;
use crate::head::vt::VtHeads;
use crate::head::{Head, Start};

/// What a head file gives the heads: its rules as the file reads them,
/// the panic screen's report for a broken closed file, and the VT whose
/// heads vtium builds.
pub(super) struct HeadFile {
    rules: vtium_settings::Config,
    report: Option<vtium_render::NoticeReport>,
    vt: Option<u16>,
}

impl HeadFile {
    /// The head file of `start`.
    pub(super) fn of(start: Start) -> HeadFile {
        HeadFile {
            rules: start.rules,
            report: start.report,
            vt: start.vt,
        }
    }
}

/// A start of the heads again that waits for the VT to be shown.
pub(super) struct Reheads {
    /// The head file to run, or `None` to place every device again under
    /// the one that runs, as when a head kept for its sessions ends.
    file: Option<HeadFile>,
    /// The keys the reloads since the last start of the heads changed.
    names: Vec<&'static str>,
}

/// Whether the head file `new` declares other heads, rules, labels or a
/// policy than `old`, so the heads start again. A line that moved, a look,
/// and a key a head's section sets count as no change here: the reload
/// compares the keys by themselves.
pub(super) fn reshaped(old: &vtium_settings::Config, new: &vtium_settings::Config) -> bool {
    shape(old) != shape(new)
}

/// `rules` with the lines, the looks and the heads' keys left out.
fn shape(rules: &vtium_settings::Config) -> vtium_settings::Config {
    let mut shape = rules.clone();
    shape.looks.clear();
    for head in &mut shape.heads {
        head.line = 0;
        head.look_line = 0;
        head.consoles_line = 0;
        head.settings.clear();
    }
    for rule in shape
        .rules
        .iter_mut()
        .chain(shape.tail.iter_mut().flatten())
    {
        rule.line = 0;
    }
    for label in &mut shape.labels {
        label.line = 0;
    }
    shape
}

/// Whether `head`, at index `h` of [`App::heads`] with `built` heads built
/// from the head file, runs: one built from the file other than the
/// screen for a notice alone, or one kept for its sessions.
fn runs(built: usize, h: usize, head: &Head) -> bool {
    (h < built && !head.notice_only) || head.kept_for_sessions
}

impl App {
    /// The look that `head` of the head file `rules` draws. A look that a
    /// console tries or keeps is laid under a section of its own, and one
    /// that bears a built-in look's name draws as that look adjusted
    /// (`look_trial.rs`).
    fn drawing_of(
        &self,
        rules: &vtium_settings::Config,
        head: &vtium_settings::Head,
    ) -> crate::font::Drawing {
        self.stands_for(&head.look).map_or_else(
            || crate::font::Drawing::of(rules.drawn(head)),
            crate::font::Drawing::Builtin,
        )
    }

    /// The heads of the head file `rules` that the vtium on VT `vt`
    /// builds, under the rules in force: those [`App::run_head_file`]
    /// makes.
    fn declared(&self, rules: vtium_settings::Config, vt: Option<u16>) -> vtium_settings::Config {
        let rules = route::in_force(rules, &self.config);
        vtium_settings::Config {
            heads: VtHeads::new(&rules, vt).heads(&rules),
            ..rules
        }
    }

    /// Whether a head that `start`'s head file would start again in place
    /// would draw another look, which its heads start again for. A look
    /// that a console tries lies under the section of the look its
    /// session keeps, so the head's `look =` stays while the built-in look
    /// it draws changes. The heads compared are those that
    /// [`App::reheads`] starts again: each head that runs whose name the
    /// file declares for this VT. A head kept for its sessions that the
    /// file declares on another VT runs on as it was, so the look the
    /// file gives it there moves nothing.
    pub(super) fn drawings_move(&self, start: &Start) -> bool {
        let declared = self.declared(start.rules.clone(), start.vt);
        declared.heads.iter().any(|head| {
            let drawing = self.drawing_of(&declared, head);
            self.heads.iter().enumerate().any(|(h, running)| {
                runs(self.built, h, running)
                    && running.name() == head.name
                    && running.drawing != drawing
            })
        })
    }

    /// Makes the heads of `file` and runs them: one for each head of the
    /// VT the file declares, in the file's order, then the screen for a
    /// notice alone under a closed policy, then `kept`, the heads kept for
    /// their sessions, each with its old index in [`App::heads`]. A head of
    /// `old`, by its old index, whose name the file declares is started
    /// again in place from the head made for it ([`Head::rebuilt_from`]);
    /// the others of `old` are dropped. Returns where each head of `old`
    /// and `kept` went, by their old and new indices. The start runs this
    /// with no old head, and a reload with the heads it keeps.
    fn run_head_file(
        &mut self,
        file: HeadFile,
        mut old: Vec<(usize, Head)>,
        kept: Vec<(usize, Head)>,
    ) -> BTreeMap<usize, usize> {
        let HeadFile { rules, report, vt } = file;
        let in_force = route::in_force(rules.clone(), &self.config);
        // The heads of this VT (ADR-1401 D2), or the default head alone
        // where the policy table gives the built-in default (D3), or with
        // no VT the display guard's default head, which it lights under
        // open (D9).
        let vt_heads = VtHeads::new(&in_force, vt);
        let declared = vtium_settings::Config {
            heads: vt_heads.heads(&in_force),
            ..in_force.clone()
        };
        self.scrollback_bytes =
            session::scrollback_bytes(&self.config, self.caps, declared.heads.len());
        let scrollback = (self.scrollback, self.scrollback_bytes);
        let mut made = session::heads(&declared, &self.config, scrollback, self.caps, &self.clock);
        for (fresh, head) in made.iter_mut().zip(&declared.heads) {
            fresh.drawing = self.drawing_of(&declared, head);
        }
        let mut moved = BTreeMap::new();
        let mut heads = Vec::with_capacity(made.len().saturating_add(kept.len()));
        for fresh in made {
            match old.iter().position(|(_, h)| h.name() == fresh.name()) {
                Some(i) => {
                    let (was, mut head) = old.swap_remove(i);
                    head.rebuilt_from(fresh);
                    moved.insert(was, heads.len());
                    heads.push(head);
                }
                None => {
                    let mut fresh = fresh;
                    fresh.batch = self.batch_changes;
                    heads.push(fresh);
                }
            }
        }
        self.heads = heads;
        self.built = self.heads.len();
        self.screen = (in_force.policy == Policy::Closed).then(|| {
            let term =
                crate::head::terminal(&self.config, (0, 0), 0, std::rc::Rc::clone(&self.clock));
            self.heads.push(Head::notice_screen(&self.config, term));
            self.heads.len().saturating_sub(1)
        });
        for (was, head) in kept {
            moved.insert(was, self.heads.len());
            self.heads.push(head);
        }
        self.rules = in_force;
        self.file_rules = rules;
        self.vt_heads = vt_heads;
        self.report = report;
        self.notices.clear();
        self.spare_notices.clear();
        self.silenced.clear();
        self.wanted.borrow_mut().clear();
        moved
    }

    /// Runs the start's head file `start` in place of the compiled-in
    /// heads the seat was made with: see [`App::set_heads`].
    pub(super) fn start_heads(&mut self, start: Start) {
        self.let_go_of_painters();
        self.run_head_file(HeadFile::of(start), Vec::new(), Vec::new());
    }

    /// Asks for the heads to start again in place under `file`, the head
    /// file a reload applied, or under the one that runs where `file` is
    /// `None`. `names` are the keys the reload changed. A start again that
    /// still waits takes the newer file and every key.
    pub(super) fn ask_reheads(&mut self, file: Option<Start>, names: &[&'static str]) {
        let file = file.map(HeadFile::of);
        let reheads = self.reheads.get_or_insert(Reheads {
            file: None,
            names: Vec::new(),
        });
        if file.is_some() {
            reheads.file = file;
        }
        for name in names {
            if !reheads.names.contains(name) {
                reheads.names.push(name);
            }
        }
    }

    /// The names of the heads that keep running for their sessions once
    /// `start`'s head file runs: each head that runs now, holds a running
    /// session, and has no head of its name in the file for this VT.
    pub(super) fn kept_for_sessions(&self, start: &Start) -> Vec<String> {
        let declared = self.declared(start.rules.clone(), start.vt);
        self.heads
            .iter()
            .enumerate()
            .filter(|&(h, head)| runs(self.built, h, head))
            .filter(|(_, head)| !declared.heads.iter().any(|d| d.name == head.name()))
            .filter(|(_, head)| head.consoles().any(|c| c.running()))
            .map(|(_, head)| head.name().to_owned())
            .collect()
    }

    /// At the turn's end: a head kept for its sessions whose last session
    /// has ended goes, and the heads start again in place where a start
    /// again waits and the VT is shown.
    pub(super) fn reheads_turn(&mut self) {
        let ended: Vec<String> = self
            .heads
            .iter()
            .filter(|head| head.kept_for_sessions && head.ended())
            .map(|head| head.name().to_owned())
            .collect();
        for name in &ended {
            log::info!("{}", words::kept_head_ends(name));
        }
        if !ended.is_empty() {
            self.ask_reheads(None, &[]);
        }
        self.reheads_now();
    }

    /// Starts the heads again in place, as [`App::ask_reheads`] asked,
    /// while vtium's VT is shown and no hand-over holds a card. Returns
    /// whether it did.
    pub(super) fn reheads_now(&mut self) -> bool {
        let shown = self.awake && self.vt.is_active();
        let handed = self.videos.keys().any(|n| self.hand_overs.given_up(n));
        if !shown || handed {
            return false;
        }
        let Some(reheads) = self.reheads.take() else {
            return false;
        };
        self.reheads(reheads);
        true
    }

    /// Starts the heads again in place, as the module says.
    fn reheads(&mut self, reheads: Reheads) {
        let Reheads { file, names } = reheads;
        let file = file.unwrap_or_else(|| HeadFile {
            rules: self.file_rules.clone(),
            report: self.report.take(),
            vt: self.vt_heads.vt(),
        });
        // Every keyboard may go elsewhere, so every console gets the
        // releases of its keys still held.
        self.let_go_of_every_held_key();
        let declared = self.declared(file.rules.clone(), file.vt).heads;
        let focus = self
            .focus
            .and_then(|h| self.heads.get(h))
            .map(|head| head.name().to_owned());
        // Each head of the file that runs now goes to the head of its name,
        // and one the file no longer declares stays while a session runs
        // in it. The screen for a notice alone and the notices' heads go,
        // and the guards make them again.
        let mut old = Vec::new();
        let mut kept = Vec::new();
        let mut gone = Vec::new();
        for (h, mut head) in std::mem::take(&mut self.heads).into_iter().enumerate() {
            let runs = runs(self.built, h, &head);
            if runs && declared.iter().any(|d| d.name == head.name()) {
                head.kept_for_sessions = false;
                old.push((h, head));
            } else if runs && head.consoles().any(|c| c.running()) {
                // the reload's log and answer named it
                head.kept_for_sessions = true;
                kept.push((h, head));
            } else {
                gone.push(head);
            }
        }
        // The displays of every head started again let go of their views
        // and render threads, and the kept heads keep theirs.
        let held: Vec<(PathBuf, DisplayId)> = kept
            .iter()
            .flat_map(|(_, head)| head.views.keys().cloned())
            .collect();
        for (_, head) in &mut old {
            head.drop_views(|_| true);
        }
        let clock = std::rc::Rc::clone(&self.clock);
        crate::painter::let_go(
            old.iter_mut()
                .map(|(_, h)| h)
                .chain(&mut gone)
                .filter_map(|h| h.painter.take()),
            &*clock,
        );
        drop(gone);
        let kept_at: Vec<usize> = kept.iter().map(|(h, _)| *h).collect();
        let old_heads = self.vt_heads.clone();
        let moved = self.run_head_file(file, old, kept);
        self.focus = focus.and_then(|name| self.heads.iter().position(|h| h.name() == name));
        self.focus_move = None;
        let keeps = |k: &(PathBuf, DisplayId)| held.contains(k);
        self.lit.retain(|k, _| keeps(k));
        self.unlit.retain(|k, _| keeps(k));
        self.start_lit.retain(|k, _| keeps(k));
        self.dark.clear();
        self.guard_lit = None;
        self.remode(&names);
        self.replace_displays(&held);
        // Each input walks the rules in force, and one a kept head held
        // stays with it.
        let to = |h: Option<usize>| {
            h.filter(|h| kept_at.contains(h))
                .and_then(|h| moved.get(&h).copied())
        };
        let changed = self
            .routes
            .rewalk(&self.rules, &old_heads, &self.vt_heads, to);
        if let Some(input) = self.input.as_mut() {
            for (node, id, disposition) in changed {
                match id.filter(|&id| input.find(&node) == Some(id)) {
                    Some(id) => input.set_disposition(id, disposition),
                    None => {
                        if let Some(id) = input.add_with(&node, disposition) {
                            self.routes.opened(&node, id);
                        }
                    }
                }
            }
        }
        if self.focus.is_none() {
            let lit: Vec<vtium_settings::Identity> = self.lit.values().cloned().collect();
            let placement = self.vt_heads.placement(&self.rules, &lit, &[], None);
            self.focus = placement.focus.and_then(|p| self.vt_heads.head(p));
        }
        self.guard_due = true;
        self.focus_due = true;
        self.bound_pointers();
        self.rehover();
        for h in 0..self.built {
            self.reload_head(h, &names);
            self.relayout(h);
        }
    }

    /// Sets each DRM card's mode policy and buffers again, where the
    /// reloads since the last start of the heads changed `mode`,
    /// `use-original-mode` or `display-buffers`. The scan that places the
    /// displays again sets their modes, on the DRM master vtium holds.
    fn remode(&mut self, names: &[&'static str]) {
        let mode_keys = [
            &keys::MODE,
            &keys::USE_ORIGINAL_MODE,
            &keys::DISPLAY_BUFFERS,
        ];
        if !names.iter().any(|n| mode_keys.iter().any(|k| k.name == *n)) {
            return;
        }
        self.modes = self.config.modes(&keys::MODE).to_vec();
        self.use_original = self.config.switch(&keys::USE_ORIGINAL_MODE) && self.modes.is_empty();
        self.display_buffers = crate::video::display_buffers(self.config.display_buffers());
        let policies: Vec<_> = self
            .videos
            .keys()
            .map(|node| (node.clone(), mode_policy(self, &self.card(node))))
            .collect();
        for (node, policy) in policies {
            if let Some(video) = self.videos.get_mut(&node) {
                video.set_modes(policy, self.display_buffers);
            }
        }
    }

    /// What the rules read of the card at `node`: what udev reported of
    /// it, or nothing for a device udev did not report.
    fn card(&self, node: &std::path::Path) -> vtium_devices::Card {
        self.cards.get(node).cloned().unwrap_or_default()
    }

    /// Places every display of every video device again by the rules in
    /// force, but the displays in `held`, which a kept head keeps. A card
    /// takes the rules in force for the displays it leaves dark, and lets
    /// go of those it left dark, so the scan that follows asks the rules of
    /// each again and announces each one a head now takes.
    fn replace_displays(&mut self, held: &[(PathBuf, DisplayId)]) {
        let darks: Vec<_> = self
            .videos
            .keys()
            .map(|node| (node.clone(), dark_policy(self, node, &self.card(node))))
            .collect();
        for (node, dark) in darks {
            if let Some(video) = self.videos.get_mut(&node) {
                video.set_dark(dark);
                for identity in video.dark() {
                    video.release_dark(&identity.connector);
                }
            }
        }
        let nodes: Vec<PathBuf> = self.videos.keys().cloned().collect();
        for node in &nodes {
            let ids = self
                .videos
                .get(node)
                .map(|v| v.displays())
                .unwrap_or_default();
            for id in ids {
                if !held.contains(&(node.clone(), id)) {
                    self.add_display(node, id);
                }
            }
        }
        for node in &nodes {
            if let Some(video) = self.videos.get_mut(node)
                && let Err(e) = video.hotplug()
            {
                words::hotplug_e(node.display(), &e, crate::log_to::warn(module_path!()));
            }
        }
    }
}
