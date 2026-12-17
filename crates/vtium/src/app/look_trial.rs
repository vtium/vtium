//! The trial of a look that a program asks for in its terminal, and the
//! looks that sessions keep.
//!
//! A program asks with OSC 50's `trial:look:` form, which carries the
//! look as vtium.conf text: one `[look NAME]` section, with blank lines,
//! comments and a `version` line beside it and nothing else. The program
//! runs as the user who logged in, so the request needs no root, and it
//! reaches only the head of the console that asked, the display group the
//! person sees. vtium makes a candidate of the vtium.conf that runs with
//! that look in it and given to that head, and tries the candidate as the
//! trial of the control socket tries one (`conf_trial.rs`): the same
//! checks, the same banner and countdown, and the same keys, from the
//! keyboards that type into that head. The look may exist only in a
//! client's draft, which is why the request carries it whole.
//!
//! The trial draws only the resources the batch makes active: a font set
//! whose fonts it names by path, and a color scheme file, must each pass
//! the console's gate. vtium refuses a look that needs another, before
//! anything changes. It refuses text that is no look it takes, and a
//! request while another trial runs, in the same way.
//!
//! `k` keeps the look for the session that asked. vtium then lays the
//! look over each vtium.conf it reads, at a reload or at the trial of a
//! configuration, so the look stays through them, until the session in
//! that console ends: the person has logged out of that VT, and the head
//! draws the installed configuration again. A restart of vtium is a new
//! start, so it drops every kept look. Any other key, the end of the
//! count, or the end of the session, puts the session back at once.
//!
//! The console that asked reads how the trial goes with `trial:?`:
//! running, kept, reverted or timed out, or why vtium refused it, until
//! the next trial starts. vtium never sends the outcome unasked, since a
//! program that has quit would see it typed at its shell's prompt.
//!
//! References:
//! - The UI spec's rules on every screen, rule 4 (docs/design-notes/vtium-config/ui-spec/every-screen.md): Use applies a change to the person's own display group with no sudo, draws only active resources, and a confirmed Use lasts until the person logs out of that VT, through a reload and not through a restart.
//! - The UI spec's rules on every screen, rule 5: one trial whichever program asks, and its outcome, which any program in the session reads and vtium never sends unasked.
//! - ADR-1205 D4: the batch lists the active resources, and the gate opens only those.
//! - ADR-1401 D12: the trial of a candidate, which this trial is one kind of.

use std::path::Path;
use std::time::Instant;

use vtium_font::set::scope::{self, CurrentSource, Describes};
use vtium_settings::{Look, Of, SectionEdit, add_section, remove_section, set_key};
use vtium_term::TrialOutcome;

use super::App;
use super::conf_trial::{Asker, Kind, NotTried, Serving};
use super::words;
use crate::config::{File, Loaded};
use crate::term::requests::Answer;

/// A look that a session kept: the head it was tried on and the console
/// whose session keeps it, by the console's id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct KeptLook {
    head: String,
    console: u64,
    look: Look,
}

/// The look that `text` holds, or `None` where it is no look vtium takes:
/// one `[look NAME]` section that the section reader reads with no error,
/// and above it only blank lines, comments and a `version` line.
fn read_look(text: &str) -> Option<Look> {
    let split = vtium_settings::split(text.as_bytes());
    let top = split.top_lines().all(|(_, line)| {
        let trimmed = line.trim_ascii();
        trimmed.is_empty()
            || trimmed.starts_with(b"#")
            || vtium_settings::key_line(line).is_some_and(|l| l.key == b"version")
    });
    if !top {
        return None;
    }
    let sections = std::str::from_utf8(split.sections).ok()?;
    let parsed = vtium_settings::parse_sections(&format!("version = 1\n{sections}")).ok()??;
    let config = parsed.config;
    let alone = config.heads.is_empty() && config.rules.is_empty() && config.labels.is_empty();
    match <[Look; 1]>::try_from(config.looks) {
        Ok([look]) if alone => Some(look),
        _ => None,
    }
}

/// The vtium.conf `bytes` with `look` in it, in place of a look of its
/// name, and given to the head `head`; `None` where the writer cannot
/// place it, as in a file that is not UTF-8 or has no section for the
/// head. A file with no flow runs the compiled-in flow, so the look goes
/// into that flow's sections.
fn with_look(bytes: &[u8], head: &str, look: &Look) -> Option<Vec<u8>> {
    let mut text = String::from_utf8(bytes.to_vec()).ok()?;
    let file = vtium_settings::split(bytes);
    if !file.has_flow() {
        let versioned = file
            .top_lines()
            .any(|(_, l)| vtium_settings::key_line(l).is_some_and(|k| k.key == b"version"));
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        if !versioned {
            text.push_str("version = 1\n");
        }
        let flow = vtium_settings::split(vtium_settings::TEMPLATE.as_bytes()).sections;
        text.push_str(std::str::from_utf8(flow).ok()?);
    }
    let of = Of::Look(&look.name);
    text = match remove_section(&text, of) {
        Ok(text) => text,
        Err(SectionEdit::NoSection(_)) => text,
        Err(_) => return None,
    };
    text = add_section(&text, of).ok()?;
    for setting in &look.settings {
        text = set_key(&text, of, setting.key.name, Some(&setting.value)).ok()?;
    }
    if let Some(vtlook) = &look.vtlook {
        text = set_key(&text, of, "vtlook", Some(vtlook)).ok()?;
    }
    text = set_key(&text, Of::Head(head), "look", Some(&look.name)).ok()?;
    Some(text.into_bytes())
}

/// The first font file that the font set at `file` names by its path, in
/// a line the font set's reader reads, and that the console's gate
/// refuses as not active or untrusted. A file that does not exist is the
/// font set's missing font, which the font set draws past.
fn refused_font(file: &Path, trust: &vtium_settings::Trust) -> Option<std::path::PathBuf> {
    let text = crate::font::frit_text(file, trust).ok()?;
    let gate = crate::font::gate();
    let mut current = CurrentSource::default();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default();
        let Some((key, value)) = line.trim().split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        let read = match (key, current.read(key, value)) {
            ("source", _) => true,
            ("script-source", Describes::Source(source)) => scope::takes_script_sources(source),
            ("strike", Describes::Source(source)) => scope::takes_strikes(source),
            _ => false,
        };
        let Some((kind, font)) = value.split_once(':').filter(|_| read) else {
            continue;
        };
        let font = Path::new(font);
        if !matches!(kind, "file" | "bdf" | "hex" | "outline") || !font.is_absolute() {
            continue;
        }
        match gate.open(font) {
            Err(r) if r.check != vtium_settings::cullet::Check::Missing => {
                return Some(font.to_path_buf());
            }
            Ok(_) | Err(_) => {}
        }
    }
    None
}

impl App {
    /// The program on console `console` of head `h` asked, at `now`, for
    /// the trial of the look that `text` holds. vtium tries it on head `h`
    /// alone, or refuses it, and the console's `trial:?` reads which.
    pub(super) fn look_trial_asked(&mut self, h: usize, console: u64, text: &str, now: Instant) {
        let Some(head) = self.heads.get(h).map(|head| head.name().to_owned()) else {
            return;
        };
        let Some(look) = read_look(text) else {
            log::warn!("{}", words::look_trial_invalid(&head));
            self.tell_outcome(&head, console, TrialOutcome::Invalid, "");
            return;
        };
        let name = super::logged_name(&look.name);
        if self.trial_runs() {
            log::warn!("{}", words::look_trial_busy(&name, &head));
            self.tell_outcome(&head, console, TrialOutcome::Busy, &look.name);
            return;
        }
        if let Some(resource) = self.not_active(&look) {
            let resource = super::logged_name(&resource);
            log::warn!("{}", words::look_trial_inactive(&name, &head, &resource));
            self.tell_outcome(&head, console, TrialOutcome::Inactive, &look.name);
            return;
        }
        let Some(bytes) = with_look(&self.running_file, &head, &look) else {
            log::warn!("{}", words::look_trial_invalid(&head));
            self.tell_outcome(&head, console, TrialOutcome::Invalid, &look.name);
            return;
        };
        let loaded = Loaded {
            config: self.config.clone(),
            reports: Vec::new(),
            check: false,
            candidate: None,
            no_devices: false,
            draft_frits: Default::default(),
            draft_palettes: Default::default(),
            draft_active: Vec::new(),
            path: crate::config::path(&self.config),
            file: File::Read(bytes),
        };
        log::info!("{}", words::look_trial_asked(&name, &head));
        let outcome = match self.try_candidate(loaded, None) {
            Ok(_) => TrialOutcome::Running,
            Err(NotTried::Running) => TrialOutcome::Busy,
            Err(NotTried::Refused(_) | NotTried::NoSupervisor) => TrialOutcome::Invalid,
        };
        let tried = look.name.clone();
        if outcome == TrialOutcome::Running
            && let Some(ran) = self.ran.as_mut()
        {
            let asker = Asker::Console {
                head: head.clone(),
                console,
                look,
            };
            ran.serving = Some(Serving::new(Kind::Trial, asker, None));
            // the displays wake at once, as a key would wake them
            self.activity(now);
        }
        self.tell_outcome(&head, console, outcome, &tried);
    }

    /// The first resource that `look` needs and the console's gate does
    /// not open, by its name or its path: a font file that the font set
    /// it names gives by its path, or a font file it names itself, or its
    /// color scheme file. `None` where every one is active.
    fn not_active(&self, look: &Look) -> Option<String> {
        use vtium_settings::palette;
        let gate = crate::font::gate();
        for setting in &look.settings {
            let value = setting.value.as_str();
            match setting.key.name {
                "font-name" if value.contains('/') => {
                    let refused = gate
                        .open(Path::new(value))
                        .is_err_and(|r| r.check != vtium_settings::cullet::Check::Missing);
                    if refused {
                        return Some(value.to_owned());
                    }
                }
                "font-name" => {
                    let sources = &self.font_sources;
                    let refused = crate::font::frit(&sources.frits, value)
                        .and_then(|file| refused_font(&file, &sources.trust));
                    if let Some(font) = refused {
                        return Some(font.display().to_string());
                    }
                }
                "palette" if !palette::built_in(value) && value != palette::CUSTOM => {
                    let package = crate::font::package_palettes();
                    let folders = [Path::new(palette::FOLDERS[0]), package.as_path()];
                    let refused = palette::read(value, &folders, &gate).is_err_and(|f| {
                        f.faults.first().is_some_and(|fault| {
                            matches!(
                                fault.reason,
                                palette::Reason::Inactive | palette::Reason::Refused(_)
                            )
                        })
                    });
                    if refused {
                        return Some(value.to_owned());
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Says `outcome` for the look `look` to console `console` of the head
    /// named `head`, whose `trial:?` then reports it.
    pub(super) fn tell_outcome(
        &mut self,
        head: &str,
        console: u64,
        outcome: TrialOutcome,
        look: &str,
    ) {
        let Some(head) = self.heads.iter_mut().find(|h| h.name() == head) else {
            return;
        };
        if let Some(c) = head.consoles_mut().find(|c| c.id == console) {
            c.session.answer(Answer::TrialOutcome {
                outcome,
                name: look,
            });
        }
    }

    /// `k` kept the trial of a look: the trial ends with the candidate kept,
    /// and the session that asked keeps the look until it ends.
    pub(super) fn keep_look(&mut self) {
        let Some(ran) = self.ran.as_mut() else {
            return;
        };
        let before = ran.bytes().to_vec();
        let Some(Asker::Console {
            head,
            console,
            look,
        }) = ran.serving.take().map(|s| s.asker)
        else {
            return;
        };
        self.keep();
        if self.conf_base.is_none() {
            self.conf_base = Some(before);
        }
        log::info!(
            "{}",
            words::look_kept(&super::logged_name(&look.name), &head)
        );
        self.tell_outcome(&head, console, TrialOutcome::Kept, &look.name);
        self.kept_looks.retain(|k| k.head != head);
        self.kept_looks.push(KeptLook {
            head,
            console,
            look,
        });
    }

    /// `loaded`, a vtium.conf read for a reload or the trial of a
    /// configuration, with each kept look laid over it. Returns the file as
    /// it was read, where it laid a look, which becomes the file the
    /// running configuration comes from once `loaded` applies. A kept look
    /// that the file has no place for, such as one whose head the file
    /// removes, is dropped with one line in the log.
    pub(super) fn lay_kept_looks(&mut self, loaded: &mut Loaded) -> Option<Vec<u8>> {
        if self.kept_looks.is_empty() {
            return None;
        }
        let File::Read(raw) = &loaded.file else {
            return None;
        };
        let raw = raw.clone();
        let laid = self.laid(&raw);
        loaded.file = File::Read(laid);
        (!self.kept_looks.is_empty()).then_some(raw)
    }

    /// `raw` with each kept look laid over it, in the order the sessions
    /// kept them, dropping each that it has no place for.
    fn laid(&mut self, raw: &[u8]) -> Vec<u8> {
        let mut bytes = raw.to_vec();
        self.kept_looks
            .retain(|k| match with_look(&bytes, &k.head, &k.look) {
                Some(laid) => {
                    bytes = laid;
                    true
                }
                None => {
                    let name = super::logged_name(&k.look.name);
                    log::warn!("{}", words::look_not_laid(&name, &k.head));
                    false
                }
            });
        if self.kept_looks.is_empty() {
            self.conf_base = None;
        }
        bytes
    }

    /// The session in console `id` of head `h` ended. A trial of a look
    /// that the console asked for goes back, and a look that its session
    /// kept goes: the head draws the configuration again with the looks
    /// that other sessions keep. While a trial of a configuration runs,
    /// vtium changes nothing, and the look goes from the screen at the
    /// next reload or trial, which lays only the looks still kept.
    pub(super) fn look_session_ended(&mut self, h: usize, id: u64, now: Instant) {
        let Some(head) = self.heads.get(h).map(|head| head.name().to_owned()) else {
            return;
        };
        let asked = self.served().is_some_and(|s| {
            matches!(&s.asker, Asker::Console { head: on, console, .. } if *on == head && *console == id)
        });
        if asked {
            self.end_back(None, TrialOutcome::Reverted);
        }
        let before = self.kept_looks.len();
        self.kept_looks
            .retain(|k| !(k.head == head && k.console == id));
        if self.kept_looks.len() == before || self.trial_runs() {
            return;
        }
        let base = self
            .conf_base
            .clone()
            .unwrap_or_else(|| self.running_file.clone());
        let bytes = self.laid(&base);
        let path = crate::config::path(&self.config);
        let start = crate::head::rules(&path, &File::Read(bytes.clone()));
        let outcome = self.outcome.reload(&start.read());
        log::info!("{}", words::look_dropped(&head));
        self.put(self.config.clone(), bytes, start, outcome, now);
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    // The text of a look is one look's section: a heading and its keys,
    // with blank lines, comments and `version` above it. Text with a
    // display group, rules, a top-level key, a policy, two looks, or a key
    // a look does not take, is no look.
    #[test]
    fn a_look_s_text_holds_one_look_and_nothing_else() {
        let look = read_look("# warm\nversion = 1\n\n[look warm]\npalette = nord\n").unwrap();
        assert_eq!(look.name, "warm");
        assert_eq!(look.settings.len(), 1);
        for text in [
            "",
            "palette = nord\n",
            "policy = closed\n[look warm]\npalette = nord\n",
            "palette = legacy\n[look warm]\npalette = nord\n",
            "[look warm]\npalette = nord\n[look cool]\npalette = nord\n",
            "[look warm]\nlogin = /bin/sh\n",
            "[look warm]\n[display-group a]\n",
            "[look warm]\n[rules]\ndisplay * -> a\n",
        ] {
            assert_eq!(read_look(text), None, "{text:?}");
        }
    }

    // The look goes into the running file in place of a look of its name,
    // and the head takes it; a file with no flow gains the compiled-in
    // flow, so its one display group takes the look; and a head the file
    // has no section for gives no place.
    #[test]
    fn a_look_goes_into_the_file_and_to_its_head() {
        let look = read_look("[look warm]\npalette = nord\n").unwrap();
        let running = "version = 1\n[look warm]\npalette = solarized\n[display-group a]\nlook = cool\n[display-group b]\n[rules]\ndisplay * -> a\n";
        let laid = String::from_utf8(with_look(running.as_bytes(), "a", &look).unwrap()).unwrap();
        let read = vtium_settings::parse(&laid).unwrap().config;
        let warm = read.looks.iter().find(|l| l.name == "warm").unwrap();
        assert_eq!(warm.settings.first().unwrap().value, "nord");
        assert_eq!(read.looks.len(), 1, "{laid}");
        let a = read.heads.iter().find(|h| h.name == "a").unwrap();
        let b = read.heads.iter().find(|h| h.name == "b").unwrap();
        assert_eq!((a.look.as_str(), b.look.as_str()), ("warm", "default"));
        let bare =
            String::from_utf8(with_look(b"font-size = 12\n", "console", &look).unwrap()).unwrap();
        let read = vtium_settings::parse(&bare).unwrap().config;
        assert_eq!(read.heads.first().unwrap().look, "warm", "{bare}");
        assert!(!read.rules.is_empty(), "the compiled-in rules: {bare}");
        assert_eq!(with_look(running.as_bytes(), "c", &look), None);
    }
}
