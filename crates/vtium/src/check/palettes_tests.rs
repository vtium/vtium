//! What check-config says of the color schemes a draft adds, replaces and
//! removes, which `--with-palette` and `--without-palette` name.

use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use super::palettes::folders;
use super::resources::palette_findings;
use super::tests::{heads_fixture, nowhere, outcome_on, palette_gate};
use super::*;
use crate::config;
use crate::scratch::Scratch;

/// Writes `text` as the color scheme `name` in `dir`, mode 0644.
fn scheme(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(format!("{name}.palette"));
    std::fs::write(&path, text).unwrap_or_default();
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644));
    path
}

/// A folder under `root` that passes the owner and mode check.
fn folder(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    std::fs::create_dir_all(&dir).unwrap_or_default();
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755));
    dir
}

// ADR-1403 D8: the check reads a scheme the draft adds from the draft's
// file, as an active one, in place of the administrator's file of that
// name; a scheme the draft removes is looked up in the folders after the
// administrator's, as the next start looks it up
#[test]
fn the_drafts_color_schemes_count_in_place_of_the_administrators() {
    let dir = Scratch::new("check-draft-palettes");
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755));
    let etc = folder(&dir, "etc");
    let pkg = folder(&dir, "pkg");
    let draft = folder(&dir, "draft");
    scheme(&etc, "old", "background = #000000\n");
    // the administrator's gone has an error, which the check reads only
    // while the draft keeps the file
    scheme(&etc, "gone", "nope\n");
    scheme(&pkg, "gone", "background = #111111\n");
    let mine = scheme(&draft, "mine", "background = #202020\n");
    let broken = scheme(&draft, "old", "background = #202020\nnope\n");
    // the gate lists the administrator's and the package's files, and
    // none of the draft's
    let listed = ["etc/old", "etc/gone", "pkg/gone"]
        .map(|f| vtium_settings::batch::Entry::Path(dir.join(format!("{f}.palette"))));
    let gate = vtium_settings::cullet::Gate {
        rule: vtium_settings::cullet::Rule::new(Trust::owner(rustix::process::geteuid().as_raw()))
            .below(&dir),
        batch: vtium_settings::batch::Batch::new(listed.into()),
        ..palette_gate(&dir)
    };
    let conf = Path::new("/etc/vtium/vtium.conf");
    let looks = [
        ("big".to_owned(), "mine".to_owned(), 3),
        ("small".to_owned(), "old".to_owned(), 5),
        ("tiny".to_owned(), "gone".to_owned(), 7),
    ];
    let folders = [etc.as_path(), pkg.as_path()];
    let none = DraftPalettes::default();
    let (counted, _) = palette_findings(None, conf, &looks, &folders, &none, &gate);
    assert_eq!(
        counted,
        [
            format!(
                "/etc/vtium/vtium.conf:3: The color scheme mine does not exist. No built-in color scheme has that name, and there is no file mine.palette in {} or {}. Display groups that use look big draw the color scheme of vtium.conf's top level instead, or legacy if that color scheme also fails.",
                etc.display(),
                pkg.display()
            ),
            format!(
                "{}:1: This line is not a setting. Each line of a color scheme reads key = value, or is a comment that starts with #.",
                etc.join("gone.palette").display()
            ),
            "/etc/vtium/vtium.conf:7: The color scheme gone has errors. Display groups that use look tiny draw the color scheme of vtium.conf's top level instead, or legacy if that color scheme also fails.".to_owned(),
        ]
    );
    let mut ours = DraftPalettes::default();
    ours.add("mine".to_owned(), mine.clone());
    ours.add("old".to_owned(), broken.clone());
    ours.remove("gone".to_owned());
    let (counted, _) = palette_findings(None, conf, &looks, &folders, &ours, &gate);
    assert_eq!(
        counted,
        [
            format!(
                "{}:2: This line is not a setting. Each line of a color scheme reads key = value, or is a comment that starts with #.",
                broken.display()
            ),
            "/etc/vtium/vtium.conf:5: The color scheme old has errors. Display groups that use look small draw the color scheme of vtium.conf's top level instead, or legacy if that color scheme also fails.".to_owned(),
        ],
        "the draft's mine is read though no batch lists it, its old in place of the administrator's, and gone from the package's folder"
    );
    // a scheme the draft removes that no later folder holds is missing
    let mut removed = DraftPalettes::default();
    removed.remove("old".to_owned());
    let (counted, _) = palette_findings(None, conf, &looks[1..2], &folders, &removed, &gate);
    assert_eq!(
        counted,
        [format!(
            "/etc/vtium/vtium.conf:5: The color scheme old does not exist. No built-in color scheme has that name, and there is no file old.palette in {} or {}. Display groups that use look small draw the color scheme of vtium.conf's top level instead, or legacy if that color scheme also fails.",
            etc.display(),
            pkg.display()
        )]
    );
}

// ADR-1403 D8: a look that names a color scheme only the draft adds
// passes once `--with-palette` names the draft's file, in either form,
// and a later option for the same scheme takes the place of an earlier
// one
#[test]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
fn a_look_naming_a_scheme_the_draft_adds_passes_with_the_option() {
    let name = "vtium-check-draft-scheme";
    let text = format!(
        "version = 1\n[look big]\npalette = {name}\n[display-group a]\nlook = big\n[rules]\ndisplay * -> a\n"
    );
    let (dir, file, _) = heads_fixture("draft-palettes", &text, 0o644);
    let f = file.display().to_string();
    let draft = dir.join("mine.palettes");
    std::fs::create_dir_all(&draft).unwrap();
    let mine = scheme(&draft, name, "background = #202020\n")
        .display()
        .to_string();
    let host = Host {
        conf_file: file.with_file_name("installed.conf"),
        udev_control: file.clone(),
        roots: nowhere(),
        frits: dir.join("frits"),
        frit_trust: font::trust().below(&dir),
        systemd_root: dir.join("root"),
        console_fonts: Vec::new(),
        batch: PathBuf::from("/nonexistent/vtium/batch.conf"),
        gpu: false,
        sessions: Sessions::Run,
    };
    let scheme_lines = |out: &Outcome| -> Vec<String> {
        out.stderr
            .iter()
            .filter(|l| l.contains("The color scheme"))
            .cloned()
            .collect()
    };
    let out = outcome_on(&["--no-devices", f.as_str()], &host);
    let missing = scheme_lines(&out);
    let said = format!("{f}:3: The color scheme {name} does not exist.");
    assert!(
        matches!(missing.as_slice(), [line] if line.starts_with(&said)),
        "{missing:#?}"
    );
    let out = outcome_on(&["--no-devices", WITH_PALETTE, &mine, f.as_str()], &host);
    assert_eq!(scheme_lines(&out), [] as [String; 0]);
    assert_eq!(out.status, 0, "{:#?}", out.stderr);
    let with = format!("{WITH_PALETTE}={mine}");
    let out = outcome_on(&["--no-devices", &with, f.as_str()], &host);
    assert_eq!(scheme_lines(&out), [] as [String; 0]);
    let without = format!("{WITHOUT_PALETTE}={name}");
    let out = outcome_on(&["--no-devices", &with, &without, f.as_str()], &host);
    assert_eq!(scheme_lines(&out), missing);
}

// ADR-1403 D8: the two options belong to the subcommand,
// `--with-palette` names a color scheme file, `NAME.palette`, for a name
// no built-in scheme has, and each needs a value
#[test]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
fn the_color_scheme_options_belong_to_check_config_and_name_a_scheme_file() {
    let dir = Scratch::new("with-palette-words");
    let good = scheme(&dir, "mine", "background = #000000\n");
    scheme(&dir, "nord", "background = #000000\n");
    std::fs::create_dir_all(dir.join("folder.palette")).unwrap();
    std::fs::write(dir.join("mine.conf"), "").unwrap();
    let load = |args: &[&str]| {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        config::load(&args, &mut |_: &Path| Ok(None))
    };
    let reported = |l: &config::Loaded| -> Vec<String> {
        l.reports.iter().map(|r| r.problem.to_string()).collect()
    };
    let good = good.display().to_string();
    let l = load(&[SUBCOMMAND, WITH_PALETTE, &good, WITHOUT_PALETTE, "old"]);
    assert_eq!(reported(&l), [] as [String; 0]);
    assert_eq!(
        l.draft_palettes,
        DraftPalettes {
            with: vec![("mine".to_owned(), PathBuf::from(&good))],
            without: vec!["old".to_owned()],
        }
    );
    assert_eq!(l.draft_frits, DraftFrits::default());
    let l = load(&[WITH_PALETTE, &good, "--without-palette=old"]);
    assert_eq!(
        reported(&l),
        ["vtium ignores the unknown key \"--with-palette\""],
        "the first of the options is the one reported"
    );
    assert_eq!(l.draft_palettes, DraftPalettes::default());
    for bad in [
        dir.join("mine.conf"),
        dir.join("absent.palette"),
        dir.join("folder.palette"),
        dir.join("nord.palette"),
        dir.join(".hidden.palette"),
    ] {
        let bad = bad.display().to_string();
        let l = load(&[SUBCOMMAND, WITH_PALETTE, &bad]);
        assert_eq!(
            reported(&l),
            [format!(
                "--with-palette \"{}\" is not a color scheme file. --with-palette needs a regular file named NAME.palette, where NAME is a name that no built-in color scheme has. Because of this error, check-config ignores this option.",
                bad.escape_debug()
            )],
            "{bad}"
        );
        assert_eq!(l.draft_palettes, DraftPalettes::default(), "{bad}");
    }
    let l = load(&[SUBCOMMAND, WITHOUT_PALETTE]);
    assert_eq!(
        reported(&l),
        ["--without-palette needs a value, so vtium ignores this setting"]
    );
}

// ADR-1205 D10 and ADR-1403 D8: under --configdir, check-config reads the
// color schemes from the configuration directory's own palettes folder,
// then the package's, and the active resources from its batch.conf, as
// vtium-config installs into and scans them; the administrator's folder
// is read only for /etc/vtium
#[test]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
fn under_a_configdir_the_color_schemes_are_the_configuration_directory_s() {
    let name = "vtium-check-configdir-scheme";
    let text = format!(
        "version = 1\n[look big]\npalette = {name}\n[display-group a]\nlook = big\n[rules]\ndisplay * -> a\n"
    );
    let (dir, file, _) = heads_fixture("configdir-palettes", &text, 0o644);
    let palettes = folder(&dir, "palettes");
    let mine = scheme(&palettes, name, "background = #202020\n");
    let batch = dir.join("batch.conf");
    std::fs::write(&batch, format!("{}\n", mine.display())).unwrap();
    std::fs::set_permissions(&batch, std::fs::Permissions::from_mode(0o644)).unwrap();
    let host = Host {
        conf_file: file.with_file_name("installed.conf"),
        udev_control: file.clone(),
        roots: nowhere(),
        frits: dir.join("frits"),
        frit_trust: font::trust().below(&dir),
        systemd_root: dir.join("root"),
        console_fonts: Vec::new(),
        batch,
        gpu: false,
        sessions: Sessions::Run,
    };
    let scheme_lines = |out: &Outcome| -> Vec<String> {
        out.stderr
            .iter()
            .filter(|l| l.contains("The color scheme"))
            .cloned()
            .collect()
    };
    let f = file.display().to_string();
    let configdir = format!("--configdir={}", dir.display());
    // the gate's trust rule checks every folder up to /, so a scratch
    // folder under /tmp fails it; the line that names the file shows that
    // the check read the configuration directory's folder
    let out = outcome_on(&["--no-devices", &configdir, f.as_str()], &host);
    let read = format!("{}: ", mine.display());
    assert!(
        out.stderr.iter().any(|l| l.starts_with(&read)),
        "{:#?}",
        out.stderr
    );
    assert!(
        !scheme_lines(&out)
            .iter()
            .any(|l| l.contains("does not exist. No built-in color scheme")),
        "{:#?}",
        out.stderr
    );
    let out = outcome_on(&["--no-devices", f.as_str()], &host);
    assert_eq!(
        scheme_lines(&out),
        [format!(
            "{f}:3: The color scheme {name} does not exist. No built-in color scheme has that name, and there is no file {name}.palette in {} or {}. Display groups that use look big draw the color scheme of vtium.conf's top level instead, or legacy if that color scheme also fails.",
            vtium_settings::palette::PALETTES,
            vtium_settings::palette::PACKAGE_PALETTES
        )],
        "without --configdir, the administrator's folder is read"
    );
}

// ADR-1205 D4: under --configdir, the batch file check-config reads is
// batch.conf in that directory, the one vtium-config installs to there;
// /etc/vtium, named or not, reads the system's
#[test]
fn under_a_configdir_the_batch_file_is_the_configuration_directory_s() {
    let host = |words: &[&str]| {
        let args: Vec<OsString> = [SUBCOMMAND]
            .iter()
            .chain(words)
            .map(OsString::from)
            .collect();
        Host::system(&config::load(&args, &mut |_: &Path| Ok(None)).config)
    };
    let system = PathBuf::from(vtium_settings::batch::BATCH_FILE);
    assert_eq!(host(&[]).batch, system);
    assert_eq!(host(&["--configdir=/etc/vtium"]).batch, system);
    assert_eq!(host(&["--configdir=/etc/vtium/"]).batch, system);
    assert_eq!(
        host(&["--configdir", "/srv/test/etc"]).batch,
        Path::new("/srv/test/etc/batch.conf")
    );
    assert_eq!(
        folders(&config::load(&[OsString::from(SUBCOMMAND)], &mut |_: &Path| Ok(None)).config),
        vtium_settings::palette::FOLDERS.map(PathBuf::from)
    );
    let args: Vec<OsString> = [SUBCOMMAND, "--configdir=/srv/test/etc"]
        .iter()
        .map(OsString::from)
        .collect();
    assert_eq!(
        folders(&config::load(&args, &mut |_: &Path| Ok(None)).config),
        [
            PathBuf::from("/srv/test/etc/palettes"),
            PathBuf::from(vtium_settings::palette::PACKAGE_PALETTES)
        ]
    );
}

// ADR-1205 D4, "An upgrade activates what the package newly ships":
// --with-active counts the resource it names as active, as the install of
// the draft that activates it will make it. A color scheme batch.conf does
// not list is not active; named by --with-active, it is judged as an
// active file is, so check-config no longer says it is not active.
#[test]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
fn with_active_counts_a_resource_the_draft_activates_as_active() {
    let name = "vtium-check-with-active";
    let text = format!(
        "version = 1\n[look big]\npalette = {name}\n[display-group a]\nlook = big\n[rules]\ndisplay * -> a\n"
    );
    let (dir, file, _) = heads_fixture("with-active", &text, 0o644);
    let palettes = folder(&dir, "palettes");
    let mine = scheme(&palettes, name, "background = #202020\n");
    let batch = dir.join("batch.conf");
    std::fs::write(&batch, "# nothing is active\n").unwrap();
    std::fs::set_permissions(&batch, std::fs::Permissions::from_mode(0o644)).unwrap();
    let host = Host {
        conf_file: file.with_file_name("installed.conf"),
        udev_control: file.clone(),
        roots: nowhere(),
        frits: dir.join("frits"),
        frit_trust: font::trust().below(&dir),
        systemd_root: dir.join("root"),
        console_fonts: Vec::new(),
        batch,
        gpu: false,
        sessions: Sessions::Run,
    };
    let f = file.display().to_string();
    let configdir = format!("--configdir={}", dir.display());
    let named = format!("{}: ", mine.display());
    let inactive = |out: &Outcome| {
        out.stderr
            .iter()
            .any(|l| l.starts_with(&named) && l.contains("because the color scheme is not active"))
    };
    let out = outcome_on(&["--no-devices", &configdir, f.as_str()], &host);
    assert!(inactive(&out), "{:#?}", out.stderr);
    let active = format!("{WITH_ACTIVE}={}", mine.display());
    let out = outcome_on(&["--no-devices", &configdir, &active, f.as_str()], &host);
    assert!(!inactive(&out), "{:#?}", out.stderr);
    assert!(
        out.stderr.iter().any(|l| l.starts_with(&named)),
        "the file is judged as an active file: {:#?}",
        out.stderr
    );
    // without the subcommand, the option is unknown
    let args: Vec<OsString> = [active.as_str()].iter().map(OsString::from).collect();
    let l = config::load(&args, &mut |_: &Path| Ok(None));
    assert!(l.draft_active.is_empty());
}
