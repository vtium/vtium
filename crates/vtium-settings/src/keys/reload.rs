//! When a change to each key takes effect: its reload class, and the keys
//! whose values one vtium.conf changes from another.
//!
//! vtium reads vtium.conf when it starts, and a reload reads it again
//! while vtium runs. A reload applies some changes at once and leaves
//! others for a later session or a restart, by the key. Each row of the
//! key table carries its class in [`Key::reload`], so vtium, `vtium
//! check-config`, the generated docs, the man page and vtium-config read
//! one answer and never disagree about when a change takes effect.
//!
//! References:
//! - ADR-1406 D3: the classes, and which key is in which.
//! - ADR-1406 D6: a change that would end sessions, which no key's class
//!   covers, because it depends on the sessions open.

use super::{Key, Kind, renamed};
use crate::conf::key_line;
use crate::config::Config;

/// When a reload applies a change to a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reload {
    /// At once, on every head and every console, the shown one and the
    /// hidden ones. Sessions, screens and scrollback are kept.
    InPlace,
    /// At once when the value rises. When it falls, each console takes it
    /// at its next session, so that a reload never drops lines from a
    /// screen. The scrollback caps are such keys.
    RaisedInPlace,
    /// At each console's next session. The running sessions keep the value
    /// they started with.
    NextSession,
    /// By starting each head again in place: vtium places its displays and
    /// inputs again and sets their modes again. Each console keeps its
    /// session, its screen and its scrollback.
    HeadRebuilt,
    /// Only at vtium's next start. A reload leaves the running value as it
    /// is.
    Restart,
}

impl Reload {
    /// One or two sentences that say when a change takes effect, for a
    /// person who edits the key: the man page and `vtium check-config`
    /// show them.
    pub const fn sentence(self) -> &'static str {
        match self {
            Reload::InPlace => "A reload applies a change at once, and the sessions keep running.",
            Reload::RaisedInPlace => {
                "A reload applies a raised value at once. A lowered value waits for each console's next session, so that a reload never drops lines from a screen."
            }
            Reload::NextSession => {
                "After a reload, each console takes a change when its next session starts. The running sessions keep the old value."
            }
            Reload::HeadRebuilt => {
                "A reload applies a change by starting the head again in place. Its consoles keep their sessions, screens and scrollback."
            }
            Reload::Restart => "Only a restart of vtium applies a change.",
        }
    }
}

/// Where in vtium.conf a changed key is set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// The top level.
    Top,
    /// The `[look NAME]` section of this name.
    Look(String),
    /// The `[display-group NAME]` section of this name.
    Head(String),
}

/// A key whose value differs between two vtium.conf files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub key: &'static Key,
    pub place: Place,
    /// The line of the newer file that sets the key, or `None` where the
    /// newer file no longer sets it.
    pub line: Option<usize>,
}

/// One line of vtium.conf that sets a key: where, the key, its value as
/// the file writes it, its line, and whether it names a key binding by
/// its old name.
struct Entry {
    place: Place,
    key: &'static Key,
    value: String,
    line: usize,
    old: bool,
}

/// The keys whose values `new` changes from `old`, two vtium.conf files'
/// bytes, in the order `new` sets them, then those only `old` sets: the
/// top level's keys, then each key that a look's section or a head's
/// section sets, by the section's name. A value is compared as the file
/// writes it, after vtium's reader has dropped the blanks and the comment
/// around it. A file with no sections runs the built-in ones, so its looks
/// and heads are those.
///
/// A key a look or a head leaves unset follows the top level, so a change
/// at the top level is one change, at the top level, however many looks
/// inherit it.
pub fn changes(old: &[u8], new: &[u8]) -> Vec<Change> {
    let (was, now) = (entries(old), entries(new));
    let mut out: Vec<Change> = Vec::new();
    for e in now.iter().chain(&was) {
        if out
            .iter()
            .any(|c| c.place == e.place && c.key.name == e.key.name)
        {
            continue;
        }
        let (a, b) = (value(&was, &e.place, e.key), value(&now, &e.place, e.key));
        if a.as_ref().map(|(v, _)| v) != b.as_ref().map(|(v, _)| v) {
            out.push(Change {
                key: e.key,
                place: e.place.clone(),
                line: b.map(|(_, line)| line),
            });
        }
    }
    out
}

/// The value vtium takes for `key` at `place` from `entries`, and the
/// line that sets it: the last line wins, a mode line adds to those before
/// it, and a key binding's old name counts only where its new name is
/// unset.
fn value(entries: &[Entry], place: &Place, key: &Key) -> Option<(String, usize)> {
    let mut found: Option<(String, usize)> = None;
    for old in [false, true] {
        for e in entries
            .iter()
            .filter(|e| e.old == old && e.key.name == key.name && e.place == *place)
        {
            found = Some(match found {
                Some((mut was, _)) if key.kind == Kind::Mode => {
                    was.push('\n');
                    was.push_str(&e.value);
                    (was, e.line)
                }
                _ => (e.value.clone(), e.line),
            });
        }
        if found.is_some() {
            break;
        }
    }
    found
}

/// Every line of vtium.conf's bytes that sets a key of the key table, in
/// the file's order: the top level's, then the looks' and the heads'. A
/// file with no sections runs the built-in ones, so its looks and heads
/// are those.
fn entries(bytes: &[u8]) -> Vec<Entry> {
    let mut out = Vec::new();
    for (line, text) in crate::split(bytes).key_lines() {
        let Some(read) = key_line(text) else {
            continue;
        };
        let name = String::from_utf8_lossy(read.key);
        let value = read.value.map(|v| String::from_utf8_lossy(&v).into_owned());
        let (key, value, old) = match (super::find(&name), value) {
            (Some(key), Some(value)) if key.kind != Kind::Switch => (key, value, false),
            (Some(key), None) if key.kind == Kind::Switch => (key, "on".to_owned(), false),
            (None, None) => match name.strip_prefix("no-").and_then(super::find) {
                Some(key) if key.kind == Kind::Switch => (key, "off".to_owned(), false),
                _ => continue,
            },
            (None, Some(value)) => match renamed(&name) {
                Some((_, key)) => (key, value, true),
                None => continue,
            },
            _ => continue,
        };
        out.push(Entry {
            place: Place::Top,
            key,
            value,
            line,
            old,
        });
    }
    let flow = crate::sections(bytes).map_or_else(Config::builtin, |r| r.parsed.config);
    let set = |place: &Place, s: &crate::Setting| Entry {
        place: place.clone(),
        key: s.key,
        value: s.value.clone(),
        line: s.line,
        old: false,
    };
    for look in &flow.looks {
        let place = Place::Look(look.name.clone());
        out.extend(look.settings.iter().map(|s| set(&place, s)));
        if let Some(vtlook) = &look.vtlook {
            out.push(Entry {
                place,
                key: &super::VTLOOK,
                value: vtlook.clone(),
                line: look.vtlook_line,
                old: false,
            });
        }
    }
    for head in &flow.heads {
        let place = Place::Head(head.name.clone());
        out.extend(head.settings.iter().map(|s| set(&place, s)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{FONT_SIZE, KEY_PASTE, LOGIN, MODE, PALETTE, SB_SIZE, VTLOOK};

    fn names(changes: &[Change]) -> Vec<(&'static str, Place, Option<usize>)> {
        changes
            .iter()
            .map(|c| (c.key.name, c.place.clone(), c.line))
            .collect()
    }

    // ADR-1406 D3: each class says when a change takes effect, in a
    // sentence of its own
    #[test]
    fn each_class_has_its_own_sentence() {
        let all = [
            Reload::InPlace,
            Reload::RaisedInPlace,
            Reload::NextSession,
            Reload::HeadRebuilt,
            Reload::Restart,
        ];
        for (i, a) in all.iter().enumerate() {
            assert!(a.sentence().ends_with('.'), "{a:?}");
            assert!(!a.sentence().contains('\n'), "{a:?}");
            for b in all.iter().skip(i.saturating_add(1)) {
                assert_ne!(a.sentence(), b.sentence(), "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn the_same_file_changes_nothing() {
        let file = b"font-size=12\nno-blink\nlogin=/bin/sh\n";
        assert_eq!(changes(file, file), Vec::new());
        assert_eq!(changes(b"", b""), Vec::new());
    }

    #[test]
    fn a_top_level_change_names_the_key_and_the_new_line() {
        let old = b"font-size=12\nlogin=/bin/sh\npalette=nord\n";
        let new = b"# bigger\nfont-size=14\nlogin=/bin/sh\n";
        assert_eq!(
            names(&changes(old, new)),
            vec![
                (FONT_SIZE.name, Place::Top, Some(2)),
                (PALETTE.name, Place::Top, None),
            ]
        );
        // a key the new file sets that the old one did not
        assert_eq!(
            names(&changes(b"", b"login=/bin/sh\n")),
            vec![(LOGIN.name, Place::Top, Some(1))]
        );
    }

    #[test]
    fn the_last_line_wins_and_blanks_and_comments_are_not_a_change() {
        let old = b"font-size=10\nfont-size=12\n";
        let new = b"font-size = 12   # the same\n";
        assert_eq!(changes(old, new), Vec::new());
    }

    #[test]
    fn a_switch_compares_on_and_off() {
        assert_eq!(changes(b"blink\n", b""), names_of(&[("blink", None)]));
        assert_eq!(
            changes(b"blink\n", b"no-blink\n"),
            names_of(&[("blink", Some(1))])
        );
        assert_eq!(changes(b"no-blink\n", b"no-blink\n"), Vec::new());
    }

    fn names_of(want: &[(&str, Option<usize>)]) -> Vec<Change> {
        want.iter()
            .map(|&(name, line)| Change {
                key: super::super::find(name).unwrap_or(&FONT_SIZE),
                place: Place::Top,
                line,
            })
            .collect()
    }

    #[test]
    fn every_mode_line_counts() {
        let old = b"mode=1920x1080\nmode=1280x720\n";
        let new = b"mode=1024x768\nmode=1280x720\n";
        assert_eq!(
            names(&changes(old, new)),
            vec![(MODE.name, Place::Top, Some(2))]
        );
        assert_eq!(changes(old, old), Vec::new());
    }

    // ADR-1005 D10: an old name counts as its key binding where the new
    // name is unset
    #[test]
    fn a_key_bindings_old_name_counts_unless_its_new_name_is_set() {
        assert_eq!(
            changes(b"grab-paste=<Alt>p\n", b"key-paste=<Alt>p\n"),
            Vec::new()
        );
        assert_eq!(
            names(&changes(
                b"grab-paste=<Alt>p\nkey-paste=<Alt>n\n",
                b"key-paste=<Alt>p\n"
            )),
            vec![(KEY_PASTE.name, Place::Top, Some(1))]
        );
    }

    #[test]
    fn an_unknown_key_is_no_change() {
        assert_eq!(changes(b"no-such-key=1\n", b""), Vec::new());
    }

    #[test]
    fn a_looks_and_a_heads_keys_are_compared_by_the_sections_name() {
        let old = "version = 1\n\
                   [look big]\nfont-name = terminus\nfont-size = 14\n\
                   [display-group main]\nlook = big\nsmooth-scroll = on\n\
                   [rules]\ndisplay * -> main\ninput * -> main\n";
        let new = "version = 1\n\
                   [look big]\nfont-name = terminus\nfont-size = 16\nvtlook = crt\n\
                   [display-group main]\nlook = big\n\
                   [rules]\ndisplay * -> main\ninput * -> main\n";
        assert_eq!(
            names(&changes(old.as_bytes(), new.as_bytes())),
            vec![
                (FONT_SIZE.name, Place::Look("big".to_owned()), Some(4)),
                (VTLOOK.name, Place::Look("big".to_owned()), Some(5)),
                ("smooth-scroll", Place::Head("main".to_owned()), None),
            ]
        );
    }

    #[test]
    fn a_section_only_one_file_has_changes_each_key_it_sets() {
        let old = "version = 1\n\
                   [look big]\nfont-size = 14\n\
                   [display-group main]\n\
                   [rules]\ndisplay * -> main\ninput * -> main\n";
        let new = "version = 1\n\
                   [look small]\nfont-size = 8\n\
                   [display-group main]\n\
                   [rules]\ndisplay * -> main\ninput * -> main\n";
        assert_eq!(
            names(&changes(old.as_bytes(), new.as_bytes())),
            vec![
                (FONT_SIZE.name, Place::Look("small".to_owned()), Some(3)),
                (FONT_SIZE.name, Place::Look("big".to_owned()), None),
            ]
        );
    }

    #[test]
    fn a_file_with_no_sections_runs_the_built_in_ones() {
        assert_eq!(changes(b"", crate::TEMPLATE.as_bytes()), Vec::new());
        assert_eq!(
            names(&changes(b"", b"sb-size=100\n")),
            vec![(SB_SIZE.name, Place::Top, Some(1))]
        );
    }
}
