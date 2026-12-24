//! An upgrade adds what the package newly ships to an existing batch
//! file, keeps the file it replaces, and never adds back a file the
//! administrator removed.

#![expect(clippy::unwrap_used, reason = "a test fails by panicking")]
#![cfg_attr(
    feature = "filters",
    expect(clippy::panic, reason = "a test fails by panicking")
)]

use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

use super::*;
use crate::scratch::Scratch;

/// A machine under its own scratch folder: the package's folders, root's
/// batch file and the record, whose files pass the owner and mode check
/// for the account the test runs as.
struct Machine {
    dir: Scratch,
    places: Places,
    record: PathBuf,
    trust: Trust,
}

/// Writes `text` to `path` with mode 0644, after making each folder on
/// the way with mode 0755.
fn put(path: &Path, text: &str) {
    if let Some(folder) = path.parent() {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o755)
            .create(folder)
            .unwrap();
    }
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644)).unwrap();
}

impl Machine {
    /// A machine whose package ships the fonts, the pointer file, the
    /// color schemes 0.1.0-alpha.13 shipped and the shaders `shaders`.
    fn new(name: &str, shaders: &[&str]) -> Machine {
        let dir = Scratch::new(&format!("settings-upgrade-{name}"));
        std::fs::set_permissions(&*dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let places = Places {
            file: dir.join("etc/vtium/batch.conf"),
            vconsole_conf: PathBuf::from("/dev/null"),
            cmdline: PathBuf::from("/dev/null"),
            fonts: dir.join("usr/share/vtium/fonts"),
            palettes: dir.join("usr/share/vtium/palettes"),
            #[cfg(feature = "filters")]
            shaders: dir.join("usr/share/vtium/shaders"),
            pointers: dir.join("usr/share/vtium/pointers.svg"),
            console_font_folders: Vec::new(),
        };
        for font in FRESH_FONTS {
            put(&places.fonts.join(font), "font");
        }
        put(&places.pointers, "<svg/>");
        for palette in PALETTES_BEFORE_RECORD {
            put(&places.palettes.join(palette), "palette");
        }
        let uid = std::os::unix::fs::MetadataExt::uid(&std::fs::metadata(&*dir).unwrap());
        let trust = Trust::owner(uid).below(&dir);
        let record = dir.join("var/lib/vtium/shipped.conf");
        let machine = Machine {
            dir,
            places,
            record,
            trust,
        };
        for shader in shaders {
            machine.ship_shader(shader);
        }
        machine
    }

    /// The shader `name`, as the package's shader folder holds it.
    fn shader(&self, name: &str) -> PathBuf {
        self.dir
            .join("usr/share/vtium/shaders")
            .join(format!("{name}.vtshader"))
    }

    /// The package now ships the shader `name`.
    fn ship_shader(&self, name: &str) {
        put(&self.shader(name), "shader");
    }

    /// The batch file a vtium-config of 0.1.0-alpha.13 wrote from its
    /// list of a fresh install, less the lines `without`.
    fn alpha13_batch(&self, without: &[PathBuf]) -> String {
        let mut text = String::from("# written by vtium-config\n");
        for path in known_without_record(&self.places) {
            if !without.contains(&path) {
                text.push_str(&format!("{}\n", path.display()));
            }
        }
        put(&self.places.file, &text);
        text
    }

    fn run(&self) -> Upgraded {
        activate_shipped(&self.places, &self.record, &self.trust, "9.9.9").unwrap()
    }

    fn batch(&self) -> String {
        std::fs::read_to_string(&self.places.file).unwrap()
    }

    fn backup(&self) -> PathBuf {
        let mut path = self.places.file.clone().into_os_string();
        path.push(".bak");
        PathBuf::from(path)
    }
}

/// Whether the batch file's text `text` lists `path` on a line of its own.
#[cfg(feature = "filters")]
fn lists(text: &str, path: &Path) -> bool {
    text.lines().any(|l| l == path.display().to_string())
}

// A batch file written before the upgrade, on a machine with no record,
// gains the shaders the package newly ships, under a comment that names
// the version, and the earlier file is kept as batch.conf.bak.
#[cfg(feature = "filters")]
#[test]
fn an_upgrade_adds_the_newly_shipped_shader() {
    let m = Machine::new("adds", &["glow", "scanlines"]);
    let before = m.alpha13_batch(&[]);
    let done = m.run();
    let glow = m.shader("glow");
    let scanlines = m.shader("scanlines");
    assert_eq!(
        done,
        Upgraded::Added {
            added: vec![glow.clone(), scanlines.clone()],
            backup: m.backup(),
        }
    );
    let after = m.batch();
    assert!(after.starts_with(&before), "{after}");
    assert!(lists(&after, &glow) && lists(&after, &scanlines), "{after}");
    assert!(
        after.contains("# Added by the upgrade to vtium 9.9.9"),
        "{after}"
    );
    assert_eq!(std::fs::read_to_string(m.backup()).unwrap(), before);
    // the record names what the package ships now
    let record = std::fs::read_to_string(&m.record).unwrap();
    assert!(lists(&record, &glow), "{record}");
    // vtium reads the new file, and holds the shader
    let read = Batch::read(&m.places.file, &m.trust, Batch::default());
    assert!(read.findings.is_empty(), "{:?}", read.findings);
    assert!(read.batch.holds(&glow));
}

// A color scheme 0.1.0-alpha.13 shipped and the administrator removed is
// not new on a machine with no record, and a shader the record names and
// the administrator removed is not new either, so neither comes back;
// a shader the record does not name is new and is added.
#[cfg(feature = "filters")]
#[test]
fn a_file_the_administrator_removed_stays_removed() {
    let m = Machine::new("removed", &["glow"]);
    let dracula = m.places.palettes.join("dracula.palette");
    m.alpha13_batch(std::slice::from_ref(&dracula));
    assert!(matches!(m.run(), Upgraded::Added { .. }));
    // the administrator deactivates the glow, as vtium-config's install
    // does: the line goes
    let text = m
        .batch()
        .replace(&format!("{}\n", m.shader("glow").display()), "");
    put(&m.places.file, &text);
    m.ship_shader("bloom");
    let done = m.run();
    assert_eq!(
        done,
        Upgraded::Added {
            added: vec![m.shader("bloom")],
            backup: m.backup(),
        }
    );
    let after = m.batch();
    assert!(!lists(&after, &m.shader("glow")), "{after}");
    assert!(!lists(&after, &dracula), "{after}");
}

// A file the package newly ships stays off where batch.conf turns it off
// with a `-` line, and needs no line where a list activates it.
#[cfg(feature = "filters")]
#[test]
fn a_new_file_turned_off_or_listed_gets_no_line() {
    let m = Machine::new("off", &["glow", "mask", "sharpen"]);
    let mut text = m.alpha13_batch(&[]);
    text.push_str(&format!("-{}\n", m.shader("glow").display()));
    put(&m.places.file, &text);
    put(
        &m.places.package_lists().join("other.conf"),
        &format!("{}\n", m.shader("mask").display()),
    );
    let done = m.run();
    assert_eq!(
        done,
        Upgraded::Added {
            added: vec![m.shader("sharpen")],
            backup: m.backup(),
        }
    );
}

// Each upgrade's backup takes the place of the one before: batch.conf.bak
// holds the file the last upgrade replaced.
#[cfg(feature = "filters")]
#[test]
fn the_backup_holds_the_file_before_and_overwrites_an_older_one() {
    let m = Machine::new("backup", &["glow"]);
    put(&m.backup(), "# an older backup\n");
    let first = m.alpha13_batch(&[]);
    m.run();
    assert_eq!(std::fs::read_to_string(m.backup()).unwrap(), first);
    let second = m.batch();
    m.ship_shader("mask");
    m.run();
    assert_eq!(std::fs::read_to_string(m.backup()).unwrap(), second);
    assert!(lists(&m.batch(), &m.shader("mask")));
}

// When nothing is new, batch.conf stays as it is and no backup is
// written. The first run keeps the record, and a second run writes
// nothing at all.
#[test]
fn nothing_new_changes_nothing_and_keeps_no_backup() {
    let m = Machine::new("same", &[]);
    let before = m.alpha13_batch(&[]);
    assert_eq!(m.run(), Upgraded::Unchanged { record: true });
    assert_eq!(m.batch(), before);
    assert!(!m.backup().exists());
    let record = std::fs::read(&m.record).unwrap();
    assert_eq!(m.run(), Upgraded::Unchanged { record: false });
    assert_eq!(m.batch(), before);
    assert!(!m.backup().exists());
    assert_eq!(std::fs::read(&m.record).unwrap(), record);
}

// A run after an upgrade that added files changes nothing more.
#[cfg(feature = "filters")]
#[test]
fn a_second_run_changes_nothing() {
    let m = Machine::new("twice", &["glow"]);
    m.alpha13_batch(&[]);
    assert!(matches!(m.run(), Upgraded::Added { .. }));
    let after = m.batch();
    let backup = std::fs::read(m.backup()).unwrap();
    assert_eq!(m.run(), Upgraded::Unchanged { record: false });
    assert_eq!(m.batch(), after);
    assert_eq!(std::fs::read(m.backup()).unwrap(), backup);
}

// With no batch file, vtium uses the list of a fresh install, which holds
// everything the package ships, so the upgrade writes nothing: no batch
// file, no backup and no record.
#[test]
fn no_batch_file_writes_nothing() {
    let m = Machine::new("fresh", &["glow"]);
    assert_eq!(m.run(), Upgraded::NoBatchFile);
    assert!(!m.places.file.exists());
    assert!(!m.backup().exists());
    assert!(!m.record.exists());
}

// A batch file vtium refuses, here one others can write, is left as it
// is, since vtium uses the list of a fresh install in its place.
#[test]
fn a_refused_batch_file_is_left_alone() {
    let m = Machine::new("refused", &["glow"]);
    let before = m.alpha13_batch(&[]);
    std::fs::set_permissions(&m.places.file, std::fs::Permissions::from_mode(0o666)).unwrap();
    assert!(matches!(
        m.run(),
        Upgraded::Refused(Finding::Refused { .. })
    ));
    assert_eq!(m.batch(), before);
    assert!(!m.backup().exists());
    assert!(!m.record.exists());
}

// A batch file that the new lines would take past what vtium reads is
// left as it is.
#[cfg(feature = "filters")]
#[test]
fn a_batch_file_too_long_for_the_new_lines_is_left_alone() {
    let m = Machine::new("long", &["glow"]);
    let mut text = m.alpha13_batch(&[]);
    text.push_str(&"#".repeat(BATCH_MAX - text.len() - 1));
    text.push('\n');
    put(&m.places.file, &text);
    let Upgraded::TooLong { len, new } = m.run() else {
        panic!("the file is not refused as too long");
    };
    assert!(len > BATCH_MAX);
    assert_eq!(new, vec![m.shader("glow")]);
    assert_eq!(m.batch(), text);
    assert!(!m.backup().exists());
}

// The color schemes known without a record are the ones 0.1.0-alpha.13
// shipped, each once, and the package still ships each of them, so a
// renamed scheme shows up here before it would count as new.
#[test]
fn the_color_schemes_known_without_a_record_are_still_shipped() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vtium/install/palettes");
    let names: std::collections::BTreeSet<&str> = PALETTES_BEFORE_RECORD.into_iter().collect();
    assert_eq!(names.len(), PALETTES_BEFORE_RECORD.len());
    for name in PALETTES_BEFORE_RECORD {
        assert!(folder.join(name).is_file(), "{name}");
    }
}

impl Machine {
    fn console(&self) -> (u8, String, String) {
        self.command("vtium")
    }

    fn command(&self, program: &str) -> (u8, String, String) {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let status = Upgrade {
            program,
            version: "9.9.9",
            places: &self.places,
            record: &self.record,
        }
        .run(&self.trust, &mut out, &mut err);
        (
            status,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }
}

#[test]
fn console_upgrade_keeps_a_disabled_resource_and_the_first_backup_on_rerun() {
    let m = Machine::new("console", &[]);
    let new = m.places.palettes.join("dawn.palette");
    let off = m.places.palettes.join("dusk.palette");
    put(&new, "palette");
    put(&off, "palette");
    let before = format!("# local choices\n-{}\n", off.display());
    put(&m.places.file, &before);
    let (status, out, err) = m.console();
    assert_eq!((status, err.as_str()), (0, ""));
    assert_eq!(out.lines().count(), 2);
    assert!(out.contains("vtium activated"), "{out}");
    assert!(out.ends_with(&format!("activated\tcolor scheme\t{}\n", new.display())));
    let after = m.batch();
    assert_eq!(after, with_added(&before, &[new], "9.9.9"));
    let record = std::fs::read(&m.record).unwrap();
    assert_eq!(m.console(), (0, String::new(), String::new()));
    assert_eq!(m.batch(), after);
    assert_eq!(std::fs::read(m.backup()).unwrap(), before.as_bytes());
    assert_eq!(std::fs::read(&m.record).unwrap(), record);
}

#[test]
fn console_upgrade_without_a_batch_writes_nothing() {
    let m = Machine::new("console-fresh", &[]);
    put(&m.places.palettes.join("dawn.palette"), "palette");
    assert_eq!(m.console(), (0, String::new(), String::new()));
    assert!(!m.places.file.exists());
    assert!(!m.backup().exists());
    assert!(!m.record.exists());
}

#[test]
fn console_upgrade_reports_failure_without_changing_a_full_batch() {
    let m = Machine::new("console-full", &[]);
    put(&m.places.palettes.join("dawn.palette"), "palette");
    let before = "#".repeat(BATCH_MAX);
    put(&m.places.file, &before);
    let (status, out, err) = m.console();
    assert_eq!((status, out.as_str()), (1, ""));
    assert!(err.starts_with("vtium: "), "{err}");
    assert!(err.contains("sudo vtium activate-shipped"), "{err}");
    assert_eq!(m.batch(), before);
    assert!(!m.backup().exists());
    assert!(!m.record.exists());
}

// After an upgrade that ships a new shader, activate-shipped says how
// many resources it activated, where the earlier file is kept, and
// one line for each; a second run prints nothing; a batch file vtium
// refuses is named and left alone.
#[cfg(feature = "filters")]
#[test]
fn activate_shipped_says_what_it_activated_and_nothing_when_nothing_is_new() {
    let m = Machine::new("config-shipped", &["glow"]);
    let glow = m.shader("glow");
    let places = &m.places;
    put(&places.file, "# root's own\n");
    let file = places.file.display().to_string();
    let backup = format!("{file}.bak");
    let (status, out, err) = m.command("vtium-config");
    assert_eq!((err.as_str(), status), ("", 0));
    assert_eq!(
        out,
        format!(
            "{}\n{}\n",
            words::shipped_added("vtium-config", 1, &file, &backup),
            words::shipped_line("shader", &glow.display().to_string())
        )
    );
    assert_eq!(m.command("vtium-config"), (0, String::new(), String::new()));
    std::fs::set_permissions(&places.file, std::fs::Permissions::from_mode(0o666)).unwrap();
    let (status, out, _) = m.command("vtium-config");
    assert_eq!(status, 0);
    assert!(out.starts_with(&file), "{out}");
    assert!(
        out.ends_with(&format!("{}\n", words::shipped_refused(""))),
        "{out}"
    );
}
