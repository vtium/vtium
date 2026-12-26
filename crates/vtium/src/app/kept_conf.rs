//! The configuration that a person kept from the live trial of a route,
//! which runs in that person's session until they log out.
//!
//! The Flow tab's live trial of a route, and `vtium-config route use`, ask
//! root through sudo for a `preview` on the control socket, naming the
//! session that asked by its display group and its console. vtium tries
//! the staged candidate as it tries any (`conf_trial.rs`). `k` keeps it:
//! vtium answers `ok`, and the candidate goes on running. Any other key,
//! the end of the count, or a connection that closes before `k`, goes
//! back and answers `error reverted`.
//!
//! A kept candidate lasts as long as a look that a session keeps
//! (`look_trial.rs`). vtium lays it over each vtium.conf it reads, at a
//! reload or at the trial of a configuration, so a reload keeps it, until
//! the session that asked for it ends: the person has logged out of that
//! console, and vtium runs the installed configuration again. A restart of
//! vtium is a new start, so it drops the kept candidate, since it lives in
//! memory alone. A second kept preview takes the place of the first.
//!
//! The candidate is laid as the changes it made to the file that ran when
//! its trial began, its base. vtium compares the files part by part: each
//! key of the top level, by its name, and each section, by its heading,
//! `[rules]` whole. Each part that the candidate added, changed or removed
//! is laid over the file read, in place of that file's own part of the
//! same name, where the file read still holds the base's version of that
//! part. Where the file changed that part since, the newer file wins, and
//! the candidate yields that part for good: each file that applies becomes
//! the base of the next lay. So a reload's other changes take effect
//! beside the route's display group and rules, a Save of another route
//! tries that route, and a display group that root removes with the rules
//! that name it goes.
//!
//! The parts laid can still leave a file that does not apply, where the
//! file read changed a part that the candidate's parts need, such as a
//! display group that only the candidate's `[rules]` name. A reload of
//! such a file would be refused until the session ends. So where the laid
//! file does not apply and the file read does, the kept candidate yields
//! whole: vtium drops it, applies the file read, and logs one line. The
//! trial of a configuration, such as a Save's, runs such a file on its
//! own, and the kept candidate's fate waits for the person: once `k`
//! keeps the trial and vtium-config has installed it, vtium drops the
//! kept candidate and logs one line; a trial that goes back runs what ran
//! before, the kept candidate included. A file that does not apply on its
//! own is refused as before, and the kept candidate stays.
//!
//! A candidate that closes the open policy that runs is refused before
//! anything applies, since a kept closed policy would refuse every reload
//! until a restart. A preview installs nothing, so the kept candidate
//! draws only resources the installed configuration holds: vtium-config
//! offers Save first for a route that needs others, and the console's
//! gate keeps opening the paths the installed batch lists.
//!
//! References:
//! - The UI spec's rules on every screen, rule 4 (<https://github.com/vtium/vtium-config/blob/main/docs/design-notes/vtium-config/ui-spec/every-screen.md>): the Flow tab's live trial of a route is a Use, and a confirmed route lasts as long as a confirmed look: until the person logs out of that VT, through a reload, and not through a restart.
//! - ADR-1401 D12, its dated note of 2026-12-16: the preview's `k` keeps the change as rules 4 and 5 say.

use vtium_settings::control::{Answer, Session};

use super::conf_trial::closes;
use super::{App, words};
use crate::config::{Config, File, Loaded};
use vtium_settings::keys::Key;

/// The configuration a person kept from a preview, and whose session keeps
/// it.
pub(super) struct KeptConf {
    /// The display group of the session that asked for the preview, by its
    /// name.
    pub(super) head: String,
    /// That session's console, by its id.
    pub(super) console: u64,
    /// The installed file the candidate was made from, without the looks
    /// that sessions keep: the file that ran when the preview began, and
    /// since then the file read at each reload or trial that applied.
    base: Vec<u8>,
    /// The candidate as root staged it, which `k` kept; since then, the
    /// file that each reload or trial applied with the candidate's parts
    /// laid over it.
    candidate: Vec<u8>,
    /// The running configuration when `k` kept the candidate, which gives
    /// the keys of the top level that the candidate changed.
    config: Config,
    /// The keys of the top level that the candidate changed and that no
    /// file read since has changed.
    top: Vec<&'static Key>,
    /// The vtium.conf vtium read last, from its installed place, without
    /// the kept candidate laid over it: the file that runs again once the
    /// session ends.
    pub(super) installed: Installed,
}

/// A vtium.conf as vtium read it from its installed place, before the
/// configuration a session kept was laid over it, and the configuration
/// read from it.
pub(super) struct Installed {
    pub(super) bytes: Vec<u8>,
    pub(super) config: Config,
}

/// A vtium.conf read from its installed place, and the file that the
/// configuration a session kept made of it: the parts of the kept
/// candidate that the file read left as their base has them, laid over
/// that file.
pub(super) struct Laid {
    pub(super) installed: Installed,
    laid: Vec<u8>,
}

/// The configuration a session kept from a preview, once that session
/// ended: the installed file that runs again, and how the configuration
/// that runs takes the installed keys back.
pub(super) struct Dropped {
    pub(super) bytes: Vec<u8>,
    config: Config,
    top: Vec<&'static Key>,
}

impl Dropped {
    /// Gives `config` back the keys of the top level that the kept
    /// candidate changed, as `from`, the installed configuration, or with
    /// none the one read when the candidate was last laid, sets them.
    pub(super) fn restore(&self, config: &mut Config, from: Option<&Config>) {
        config.take_keys(from.unwrap_or(&self.config), &self.top);
    }
}

impl KeptConf {
    /// The candidate `candidate` that `session` kept, which changed
    /// `base`, the installed file that ran, with `config`, the
    /// configuration that runs it.
    pub(super) fn new(
        session: Session,
        base: Installed,
        candidate: Vec<u8>,
        config: Config,
    ) -> KeptConf {
        let top = top_changes(&base.bytes, &candidate);
        KeptConf {
            head: session.head,
            console: session.console,
            base: base.bytes.clone(),
            installed: base,
            candidate,
            config,
            top,
        }
    }

    /// `loaded`, a vtium.conf that was read as `file`, with the kept
    /// candidate's changes laid over its bytes where `file` holds the
    /// base's version of the part, and the keys of the top level that the
    /// candidate changed taken as the candidate sets them where `file`
    /// holds the base's line of the key. Returns the laid bytes.
    fn lay(&self, loaded: &mut Loaded, file: &[u8]) -> Vec<u8> {
        let (was, read) = (parts(&self.base), parts(file));
        let held: Vec<&Key> = self
            .top
            .iter()
            .copied()
            .filter(|k| {
                let part = Part::Key(k.name.as_bytes().to_vec());
                was.of(&part) == read.of(&part)
            })
            .collect();
        let laid = lay(&self.base, &self.candidate, file);
        loaded.file = File::Read(laid.clone());
        loaded.config.take_keys(&self.config, &held);
        laid
    }

    /// `laid`, a file read and the kept candidate laid over it, applied: it
    /// is the installed file that runs again once the session ends, and
    /// the base of the next lay, with its laid bytes as the candidate. A
    /// part that the file read changed is then the file's for good, as a
    /// later file that puts the part back as it was changes it again.
    pub(super) fn applied(&mut self, laid: Laid) {
        self.top = top_changes(&laid.installed.bytes, &laid.laid);
        self.base.clone_from(&laid.installed.bytes);
        self.candidate = laid.laid;
        self.installed = laid.installed;
    }
}

/// The keys of the top level that `candidate` changes from `base`.
fn top_changes(base: &[u8], candidate: &[u8]) -> Vec<&'static Key> {
    vtium_settings::keys::reload::changes(base, candidate)
        .into_iter()
        .filter(|c| c.place == vtium_settings::keys::reload::Place::Top)
        .map(|c| c.key)
        .collect()
}

impl App {
    /// Whether vtium runs `session`: a display group of its name with a
    /// console of its id.
    pub(super) fn runs_session(&self, session: &Session) -> bool {
        self.heads
            .iter()
            .filter(|h| h.name() == session.head)
            .any(|h| h.consoles().any(|c| c.id == session.console))
    }

    /// Whether `loaded`, a candidate, closes the open policy that runs.
    pub(super) fn closes_policy(&self, loaded: &Loaded) -> bool {
        let start = self.head_file(&loaded.path, &loaded.file);
        closes(self.outcome, self.outcome.reload(&start.read()))
    }

    /// `loaded`, a vtium.conf read for a reload or the trial of a
    /// configuration, with the configuration a session kept from a preview
    /// laid over it. Returns the file as it was read and as it was laid,
    /// which [`KeptConf::applied`] takes once it runs, or `None` where no
    /// session keeps one.
    pub(super) fn lay_kept_conf(&self, loaded: &mut Loaded) -> Option<Laid> {
        let conf = self.kept_conf.as_ref()?;
        let File::Read(raw) = &loaded.file else {
            return None;
        };
        let installed = Installed {
            bytes: raw.clone(),
            config: loaded.config.clone(),
        };
        let laid = conf.lay(loaded, &installed.bytes);
        Some(Laid { installed, laid })
    }

    /// Whether the configuration a session kept no longer fits the file
    /// read as `laid.installed`: `loaded`, that file with the kept
    /// configuration laid over it as `laid`, does not apply, and the file
    /// read does. Where so, `loaded` is the file read again.
    fn unlaid_where_unfit(&self, loaded: &mut Loaded, laid: &Laid) -> bool {
        let read = File::Read(laid.installed.bytes.clone());
        let refused = |file: &File| {
            let start = self.head_file(&loaded.path, file);
            self.refused(file, &start, &loaded.reports).is_some()
        };
        if !refused(&loaded.file) || refused(&read) {
            return false;
        }
        loaded.file = read;
        loaded.config = laid.installed.config.clone();
        true
    }

    /// `loaded`, a vtium.conf read at a reload, with the configuration a
    /// session kept laid over it as `laid`. Where the kept configuration no
    /// longer fits the file read, it yields: vtium drops it and logs one
    /// line, and `loaded` is the file read again. Returns `laid` where the
    /// kept configuration stays.
    pub(super) fn fit_kept_conf(&mut self, loaded: &mut Loaded, laid: Laid) -> Option<Laid> {
        if !self.unlaid_where_unfit(loaded, &laid) {
            return Some(laid);
        }
        if let Some(conf) = self.kept_conf.take() {
            log::warn!("{}", words::route_yielded(&conf.head, conf.console));
        }
        None
    }

    /// `loaded`, a candidate read for the trial of a configuration, with
    /// the configuration a session kept laid over it as `laid`. Where the
    /// kept configuration no longer fits the candidate, the trial runs the
    /// candidate on its own, and the kept configuration's fate waits for
    /// the person: `loaded` is the candidate read again, and the returned
    /// `Laid` holds it as both read and laid. Returns that `Laid`, with
    /// whether the kept configuration yields once the trial is kept.
    pub(super) fn fit_kept_trial(&self, loaded: &mut Loaded, laid: Laid) -> (Laid, bool) {
        if !self.unlaid_where_unfit(loaded, &laid) {
            return (laid, false);
        }
        let alone = Laid {
            laid: laid.installed.bytes.clone(),
            installed: laid.installed,
        };
        (alone, true)
    }

    /// The trial of a configuration that the configuration a session kept
    /// no longer fits was kept: vtium drops the kept configuration and
    /// logs one line. A session that ended during the trial took its kept
    /// configuration with it already.
    pub(super) fn yield_kept_conf_to_trial(&mut self) {
        if let Some(conf) = self.kept_conf.take() {
            log::warn!(
                "{}",
                words::route_yielded_to_trial(&conf.head, conf.console)
            );
        }
    }

    /// `k` kept the preview that runs: vtium answers `ok`, and the
    /// candidate goes on running for the session that asked, in place of a
    /// configuration a session kept before. The candidate's changes lie
    /// over the installed file vtium read last.
    pub(super) fn keep_preview(&mut self) {
        let Some(ran) = self.ran.as_mut() else {
            return;
        };
        let Some(serving) = ran.serving.take() else {
            return;
        };
        let Some((session, candidate)) = serving.preview.clone() else {
            return;
        };
        // the installed file the candidate was made from: the one a
        // session's kept configuration lies over, or, where that session
        // ended during this preview, the one that would have run again
        let base = match (self.kept_conf.take(), ran.dropped.take()) {
            (Some(conf), _) => conf.installed,
            (None, Some(dropped)) => Installed {
                bytes: dropped.bytes,
                config: dropped.config,
            },
            (None, None) => Installed {
                bytes: self
                    .conf_base
                    .clone()
                    .unwrap_or_else(|| ran.bytes().to_vec()),
                config: ran.config().clone(),
            },
        };
        // the candidate's keys of the top level, as they run now
        let config = self.config.clone();
        self.keep();
        log::info!("{}", words::preview_kept(&session.head, session.console));
        self.kept_conf = Some(KeptConf::new(session, base, candidate, config));
        serving.say(&Answer::Ok(Vec::new()).to_string());
    }

    /// The session in console `id` of the display group `head` ended. A
    /// preview it asked for goes back, and the configuration it kept from
    /// a preview goes. Returns the installed file vtium read last, which
    /// runs again, with the looks that other sessions keep. While a trial
    /// runs, vtium changes nothing, the configuration goes once that trial
    /// ends, and this returns `None`, as it does where the session kept no
    /// configuration.
    pub(super) fn conf_session_ended(&mut self, head: &str, id: u64) -> Option<Dropped> {
        let asked = self
            .served()
            .and_then(|s| s.preview.as_ref())
            .is_some_and(|(s, _)| s.head == head && s.console == id);
        if asked {
            self.end_back(Some(&Answer::Reverted), vtium_term::TrialOutcome::Reverted);
        }
        let conf = self
            .kept_conf
            .take_if(|c| c.head == head && c.console == id)?;
        log::info!("{}", words::preview_dropped(head, id));
        let dropped = Dropped {
            bytes: conf.installed.bytes,
            config: conf.installed.config,
            top: conf.top,
        };
        match self.ran.as_mut() {
            Some(ran) => {
                ran.dropped = Some(dropped);
                None
            }
            None => Some(dropped),
        }
    }
}

/// One part of a vtium.conf: a key of the top level by its name, or a
/// section by its heading.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Key(Vec<u8>),
    Section(Vec<u8>),
}

/// The lines of a vtium.conf, each with its newline, by the part each
/// belongs to: the top level's key lines by their key, the top level's
/// other lines under `None`, and each section's lines, its heading first.
struct Parts<'a> {
    top: Vec<(Option<Part>, &'a [u8])>,
    sections: Vec<(Part, Vec<&'a [u8]>)>,
}

/// The name a heading line gives its section: the text up to `]`, its
/// words one space apart, so `[display-group  a]` and `[display-group a]`
/// name one section.
fn heading_name(line: &[u8]) -> Vec<u8> {
    let end = line
        .iter()
        .position(|&b| b == b']')
        .map_or(line.len(), |at| at.saturating_add(1));
    let text = line.get(..end).unwrap_or(line);
    text.split(u8::is_ascii_whitespace)
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(&b' ')
}

/// Whether `line`, after its leading blanks, begins a section.
fn is_heading(line: &[u8]) -> bool {
    line.iter()
        .find(|b| !matches!(b, b' ' | b'\t'))
        .is_some_and(|&b| b == b'[')
}

/// The parts of the vtium.conf `bytes`.
fn parts(bytes: &[u8]) -> Parts<'_> {
    let mut out = Parts {
        top: Vec::new(),
        sections: Vec::new(),
    };
    for line in bytes.split_inclusive(|&b| b == b'\n') {
        if is_heading(line) {
            out.sections
                .push((Part::Section(heading_name(line)), vec![line]));
            continue;
        }
        match out.sections.last_mut() {
            Some((_, lines)) => lines.push(line),
            None => {
                let key = vtium_settings::key_line(line).map(|k| Part::Key(k.key.to_vec()));
                out.top.push((key, line));
            }
        }
    }
    out
}

impl<'a> Parts<'a> {
    /// The lines of `part`, `None` where the file has no such part.
    fn of(&self, part: &Part) -> Option<Vec<&'a [u8]>> {
        match part {
            Part::Key(_) => {
                let lines: Vec<&[u8]> = self
                    .top
                    .iter()
                    .filter(|(p, _)| p.as_ref() == Some(part))
                    .map(|(_, line)| *line)
                    .collect();
                (!lines.is_empty()).then_some(lines)
            }
            Part::Section(_) => self
                .sections
                .iter()
                .find(|(p, _)| p == part)
                .map(|(_, lines)| lines.clone()),
        }
    }

    /// Every part the file has, each once.
    fn names(&self) -> Vec<Part> {
        let mut names: Vec<Part> = self
            .top
            .iter()
            .filter_map(|(p, _)| p.clone())
            .chain(self.sections.iter().map(|(p, _)| p.clone()))
            .collect();
        names.sort();
        names.dedup();
        names
    }
}

/// `file` with each part that `candidate` added, changed or removed from
/// `base`, and that `file` holds as `base` has it, laid over it in place of
/// the file's own part of that name. A part that `file` changed since
/// `base` stays as `file` has it: the newer file wins. A key of the top
/// level goes where the file sets it, or after the file's other top-level
/// lines; a section goes where the file has it, or at the end. Every other
/// line stays as `file` has it. Over `base` itself, or over a file that is
/// the candidate already, the candidate is laid whole.
fn lay(base: &[u8], candidate: &[u8], file: &[u8]) -> Vec<u8> {
    if file == base || file == candidate {
        return candidate.to_vec();
    }
    let (was, now, read) = (parts(base), parts(candidate), parts(file));
    let mut names = was.names();
    names.extend(now.names());
    names.sort();
    names.dedup();
    let changed: Vec<(Part, Option<Vec<&[u8]>>)> = names
        .into_iter()
        .filter(|p| was.of(p) != now.of(p) && read.of(p) == was.of(p))
        .map(|p| {
            let lines = now.of(&p);
            (p, lines)
        })
        .collect();
    let laid = |part: &Part| changed.iter().find(|(p, _)| p == part);
    let mut out: Vec<u8> = Vec::with_capacity(file.len().max(candidate.len()));
    let mut placed: Vec<&Part> = Vec::new();
    for (part, line) in &read.top {
        match part.as_ref().and_then(laid) {
            Some((p, lines)) => {
                if !placed.contains(&p) {
                    placed.push(p);
                    for l in lines.iter().flatten() {
                        push_line(&mut out, l);
                    }
                }
            }
            None => push_line(&mut out, line),
        }
    }
    for (p, lines) in &changed {
        if matches!(p, Part::Key(_)) && !placed.contains(&p) {
            placed.push(p);
            for l in lines.iter().flatten() {
                push_line(&mut out, l);
            }
        }
    }
    for (part, lines) in &read.sections {
        let lines = match laid(part) {
            Some((p, now)) => {
                placed.push(p);
                now.clone().unwrap_or_default()
            }
            None => lines.clone(),
        };
        for l in lines {
            push_line(&mut out, l);
        }
    }
    for (p, lines) in &changed {
        if matches!(p, Part::Section(_)) && !placed.contains(&p) {
            for l in lines.iter().flatten() {
                push_line(&mut out, l);
            }
        }
    }
    out
}

/// Adds `line` to `out`, with a newline where it has none, so a last line
/// without one never joins the next.
fn push_line(out: &mut Vec<u8>, line: &[u8]) {
    out.extend_from_slice(line);
    if !line.ends_with(b"\n") {
        out.push(b'\n');
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    const BASE: &str = "version = 1\nfont-size = 12\n[display-group console]\nvt = 5\n[rules]\ndisplay connector:eDP-1 -> console\n";
    const ROUTE: &str = "version = 1\nfont-size = 12\n[display-group console]\nvt = 5\n[display-group display-group-1]\n[rules]\ndisplay connector:eDP-1 -> console\ndisplay connector:HDMI-A-1 -> display-group-1\n";

    fn text(bytes: &[u8]) -> String {
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    // Laid over the file it was made from, or over itself, the candidate
    // is the candidate.
    #[test]
    fn the_candidate_laid_over_its_own_base_or_itself_is_the_candidate() {
        let (base, route) = (BASE.as_bytes(), ROUTE.as_bytes());
        assert_eq!(text(&lay(base, route, base)), ROUTE);
        assert_eq!(text(&lay(base, route, route)), ROUTE);
    }

    // A file that changed elsewhere keeps its own changes, and takes the
    // route's display group and rules: a key of the top level that the
    // route left alone, a look it added, and a display group it removed.
    #[test]
    fn a_reload_keeps_its_own_changes_and_takes_the_route_s() {
        let read = "version = 1\nfont-size = 16\n[look big]\nfont-size = 20\n[display-group console]\nvt = 5\nlook = big\n[rules]\ndisplay connector:eDP-1 -> console\n";
        let laid = text(&lay(BASE.as_bytes(), ROUTE.as_bytes(), read.as_bytes()));
        assert_eq!(
            laid,
            "version = 1\nfont-size = 16\n[look big]\nfont-size = 20\n[display-group console]\nvt = 5\nlook = big\n[rules]\ndisplay connector:eDP-1 -> console\ndisplay connector:HDMI-A-1 -> display-group-1\n[display-group display-group-1]\n"
        );
        let gone = "version = 1\n[display-group a]\n[display-group b]\n";
        let less = "version = 1\npolicy = open\n[display-group a]\n";
        let laid = text(&lay(gone.as_bytes(), less.as_bytes(), gone.as_bytes()));
        assert_eq!(laid, "version = 1\npolicy = open\n[display-group a]\n");
    }

    // A part that the file read changed since the candidate's base is the
    // file's: the newer file wins, and the candidate yields that part. A
    // part the file left as the base has it is the candidate's.
    #[test]
    fn a_part_the_file_changed_since_the_base_is_the_file_s() {
        let read = "version = 1\nfont-size = 12\n[display-group console]\nvt = 5\n[display-group b]\n[rules]\ndisplay connector:eDP-1 -> console\ndisplay connector:DP-1 -> b\n";
        let laid = text(&lay(BASE.as_bytes(), ROUTE.as_bytes(), read.as_bytes()));
        assert_eq!(
            laid,
            "version = 1\nfont-size = 12\n[display-group console]\nvt = 5\n[display-group b]\n[rules]\ndisplay connector:eDP-1 -> console\ndisplay connector:DP-1 -> b\n[display-group display-group-1]\n"
        );
        let saved = ROUTE.replace("HDMI-A-1", "DP-1");
        assert_eq!(
            text(&lay(BASE.as_bytes(), ROUTE.as_bytes(), saved.as_bytes())),
            saved
        );
    }

    // A section's heading names it with its words one space apart and its
    // comment left out.
    #[test]
    fn a_heading_names_its_section_by_its_words() {
        assert_eq!(
            heading_name(b"  [display-group   a]  # left\n"),
            b"[display-group a]"
        );
        assert_eq!(heading_name(b"[rules]\n"), b"[rules]");
    }
}
