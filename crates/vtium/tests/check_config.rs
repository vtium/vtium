//! `vtium check-config` run as the operator runs it: the binary, on a
//! configuration directory of its own and a vtium.conf of its own, given
//! as the candidate, so no test reads the machine's `/etc/vtium`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[path = "common/scratch.rs"]
mod scratch;
use scratch::Scratch;
#[path = "common/helper.rs"]
mod stand_in;

/// The sections of a vtium.conf that check clean, but for the notes
/// outside the status, which follow a test's own keys.
const CLEAN_SECTIONS: &str =
    "version = 1\n[display-group console]\n[rules]\ndisplay * -> console\ninput * -> roaming\n";

/// A directory whose vtium.conf holds the keys `conf` and the clean
/// sections below them.
fn dir(name: &str, conf: &str) -> Scratch {
    let d = Scratch::new(&format!("check-{name}"));
    std::fs::write(d.join("vtium.conf"), format!("{conf}{CLEAN_SECTIONS}"))
        .expect("a configuration");
    d
}

/// `vtium check-config -c DIR/etc DIR/vtium.conf`, then `extra`: the
/// candidate DIR/vtium.conf, whose ownership the check notes and does not
/// count, beside a configuration directory with no vtium.conf installed.
fn check(dir: &Path, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vtium"))
        .arg("check-config")
        .arg("-c")
        .arg(dir.join("etc"))
        .arg(dir.join("vtium.conf"))
        .args(extra)
        .output()
        .expect("vtium runs")
}

#[test]
fn a_clean_configuration_exits_zero_and_says_nothing() {
    let d = dir("clean", "font-size=16\nno-blink\nrender-timer=log\n");
    let out = check(&d, &[]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
}

#[test]
fn each_warning_is_printed_and_it_exits_one() {
    let d = dir("warn", "sb-size=200000\npalette=../frob\n");
    let out = check(&d, &["--frob"]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(lines.len(), 3, "{err}");
    assert!(
        lines[0].ends_with("vtium ignores the unknown key \"--frob\""),
        "{err}"
    );
    assert!(
        lines[1]
            .ends_with("vtium.conf:1: sb-size=\"200000\" is out of range, so vtium uses 100000"),
        "{err}"
    );
    assert!(
        lines[2].ends_with(
            "vtium.conf:2: palette=\"../frob\": the value is a built-in color scheme (legacy, \
             nord, solarized, solarized-black, solarized-white, soft-black, base16-dark, \
             base16-light or vga), custom, or a color scheme file's name, which has 1 to 64 of \
             the characters A-Z a-z 0-9 . _ + - and no path. vtium ignores this setting."
        ),
        "{err}"
    );
}

// vtium reads font-frits the same way whatever directory it starts in, so
// a relative or an empty one is reported with its file, line and key, and
// ignored, as the start reads it; a seat file beside vtium.conf is never
// read (ADR-1403 D2)
#[test]
fn a_relative_or_empty_font_frits_is_reported_and_it_exits_one() {
    let d = dir("frits", "font-frits=fonts\nfont-frits=\n");
    std::fs::write(d.join("seat0.seat.conf"), "font-frits=./fonts\n").expect("a seat file");
    let out = check(&d, &[]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(lines.len(), 2, "{err}");
    let why = "the path must be absolute, starting with /. vtium ignores this setting.";
    assert!(
        lines[0].ends_with(&format!("vtium.conf:1: font-frits=\"fonts\": {why}")),
        "{err}"
    );
    assert!(
        lines[1].ends_with(&format!("vtium.conf:2: font-frits=\"\": {why}")),
        "{err}"
    );
    // An absolute path checks clean.
    let d = dir("frits-absolute", "font-frits=/srv/frits\n");
    let out = check(&d, &[]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
}

#[test]
fn help_says_it_only_checks() {
    let d = dir("help", "");
    let out = check(&d, &["--help"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stderr).contains("check-config only reads."));
}

/// The syscalls that change a file or its metadata by name or by a
/// descriptor, besides an open for writing.
const WRITES: [&str; 37] = [
    "creat",
    "rename",
    "renameat",
    "renameat2",
    "unlink",
    "unlinkat",
    "rmdir",
    "mkdir",
    "mkdirat",
    "mknod",
    "mknodat",
    "link",
    "linkat",
    "symlink",
    "symlinkat",
    "truncate",
    "ftruncate",
    "chmod",
    "fchmod",
    "fchmodat",
    "fchmodat2",
    "chown",
    "fchown",
    "lchown",
    "fchownat",
    "utime",
    "utimes",
    "utimensat",
    "futimesat",
    "setxattr",
    "lsetxattr",
    "fsetxattr",
    "removexattr",
    "lremovexattr",
    "fremovexattr",
    "name_to_handle_at",
    "open_by_handle_at",
];

/// Whether a line of `strace -y` acts on a socket, which `-y` prints as
/// `N<socket:[INODE]>`. A build with `split` looks the account `vtium` up
/// through the name service, and nss-systemd marks each of its varlink
/// sockets with an extended attribute. That changes no file.
fn on_socket(line: &str) -> bool {
    line.split_once('(')
        .and_then(|(_, args)| args.split(',').next())
        .is_some_and(|fd| fd.contains("<socket:"))
}

/// What a line of `strace -f` names: the syscall, and its first quoted
/// argument, a path.
fn syscall(line: &str) -> Option<(&str, &str)> {
    let call = line.split('(').next()?.split_whitespace().last()?;
    let path = line.split('"').nth(1).unwrap_or("");
    Some((call, path))
}

/// With strace on the machine, the check opens nothing under `/dev` (no
/// VT, DRM node, input device or tty) and writes nothing: no open for
/// writing or creating, and no rename, unlink or other change to a file
/// (ADR-1401 D7, which lets it read sysfs and udev's database, governing
/// over vtium/vtium#21's "reads only the configuration files"). The file
/// names no vtlook, which check-config would measure on a GPU's render
/// node. Under
/// qemu-user (tools/arm), strace traces qemu, whose opens of the target's
/// files carry the QEMU_LD_PREFIX it translates them to: such a trace says
/// so and is skipped.
#[test]
fn it_opens_nothing_under_dev_and_writes_nothing() {
    let d = dir("strace", "font-size=16\n");
    let Some(trace) = traced(&d, &[]) else {
        return;
    };
    let calls = calls(&trace);
    let opened = opened(&calls);
    assert!(opened.iter().any(|p| p.ends_with("vtium.conf")), "{trace}");
    assert!(
        calls.iter().any(|(_, path, _)| path.starts_with("/sys/")),
        "the devices are read from /sys: {trace}"
    );
    assert!(
        !opened.iter().any(|p| p.starts_with("/etc/vtium")),
        "{trace}"
    );
    for (call, path, line) in &calls {
        let open = matches!(*call, "open" | "openat" | "openat2");
        let flags = line.rsplit_once('"').map_or("", |(_, rest)| rest);
        let writing = ["O_WRONLY", "O_RDWR", "O_CREAT", "O_TRUNC"]
            .iter()
            .any(|f| flags.contains(f));
        assert!(
            !(open && path.starts_with("/dev/")),
            "opened {path}: {line}"
        );
        assert!(!(open && writing), "opened {path} to write: {line}");
        assert!(
            on_socket(line) || !WRITES.contains(call),
            "changed {path}: {line}"
        );
    }
}

/// The check's help lists no device: it reads the configuration, and
/// nothing of sysfs or udev's database.
#[test]
fn help_lists_no_device() {
    let d = dir("strace-help", "font-size=16\n");
    let Some(trace) = traced(&d, &["--help"]) else {
        return;
    };
    let calls = calls(&trace);
    assert!(
        opened(&calls).iter().any(|p| p.ends_with("vtium.conf")),
        "{trace}"
    );
    for (_, path, line) in &calls {
        assert!(
            !path.starts_with("/sys/") && !path.starts_with("/run/udev/data"),
            "read {path}: {line}"
        );
    }
}

/// The trace of `vtium check-config -c DIR/etc DIR/vtium.conf`, then `extra`,
/// of the syscalls that name a file and of [`WRITES`]; `None`, saying
/// why, where strace is not installed, or where it traced qemu-user
/// (tools/arm), whose opens of the target's files carry the
/// QEMU_LD_PREFIX it translates them to.
fn traced(d: &Path, extra: &[&str]) -> Option<String> {
    if Command::new("strace").arg("-V").output().is_err() {
        eprintln!("strace is not installed: the trace check is skipped");
        return None;
    }
    let out = Command::new("strace")
        .args(["-f", "-y", "-o", "/dev/stderr", "-e"])
        .arg(format!("trace=%file,{}", WRITES.join(",")))
        .arg(env!("CARGO_BIN_EXE_vtium"))
        .args(["check-config", "-c"])
        .arg(d.join("etc"))
        .arg(d.join("vtium.conf"))
        .args(extra)
        .output()
        .expect("strace runs");
    let trace = String::from_utf8_lossy(&out.stderr).into_owned();
    if let (Some(qemu), Some(prefix)) = (
        std::env::var_os("VTIUM_QEMU_USER"),
        std::env::var("QEMU_LD_PREFIX")
            .ok()
            .filter(|p| !p.is_empty()),
    ) && opened(&calls(&trace))
        .iter()
        .any(|p| p.starts_with(&prefix))
    {
        eprintln!(
            "strace traced {}, which opens the target's files under {prefix}: the trace check is skipped",
            qemu.to_string_lossy()
        );
        return None;
    }
    Some(trace)
}

/// Each traced syscall: its name, its path and its line.
fn calls(trace: &str) -> Vec<(&str, &str, &str)> {
    trace
        .lines()
        .filter_map(|l| syscall(l).map(|(call, path)| (call, path, l)))
        .collect()
}

/// The paths `calls` opened.
fn opened<'a>(calls: &[(&str, &'a str, &str)]) -> Vec<&'a str> {
    calls
        .iter()
        .filter(|(call, _, l)| call.starts_with("open") && !l.contains("ENOENT"))
        .map(|(_, path, _)| *path)
        .collect()
}

/// The subcommand is found after the options too: this is the check's
/// help, not vtium's.
#[test]
fn check_config_after_the_options_still_checks() {
    let d = dir("after", "");
    let out = Command::new(env!("CARGO_BIN_EXE_vtium"))
        .arg("-c")
        .arg(&*d)
        .args(["check-config", "--help"])
        .output()
        .expect("vtium runs");
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stderr).contains("check-config only reads."));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
}

/// A vtium.conf of sections alone in a directory of its own, as a
/// candidate is checked before it is installed (ADR-1401 D7), in place of
/// the clean one.
fn head_file(name: &str, text: &str) -> (Scratch, PathBuf) {
    let d = dir(name, "");
    let file = d.join("vtium.conf");
    std::fs::write(&file, text).expect("a vtium.conf");
    (d, file)
}

// ADR-1401 D11: `vtium check-config` lists every planted error with its
// line
#[test]
fn check_config_lists_each_planted_head_file_error_with_its_line_and_exits_1() {
    let (d, file) = head_file(
        "planted",
        "version = 1\n\
         [display-group desk]\n\
         consoles = 2\n\
         frob = 1\n\
         [display-group desk]\n\
         [rules]\n\
         display * -> roaming\n\
         input path:pci-0000:15:00.0-usb-0:3.3 -> desc\n\
         [rules]\n",
    );
    let out = check(&d, &[]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    let at = |line: usize, what: &str| {
        let prefix = format!("{}:{line}: ", file.display());
        assert!(
            err.lines()
                .any(|l| l.starts_with(&prefix) && l.contains(what)),
            "no line {line} naming {what:?}: {err}"
        );
    };
    at(4, "This section has no key named \"frob\".");
    at(5, "The file already has a display group named \"desk\".");
    at(7, "A display rule cannot send to `roaming`.");
    at(
        8,
        "This rule sends devices to display group \"desc\", but the file has no display group of that name.",
    );
    at(9, "This `[rules]` section is the second in the file.");
    assert!(!err.contains("unknown option"), "{err}");
}

// vtium-config counts the problems of a draft from `vtium check-config`'s
// standard error, where each error is followed by the line that says what
// it drops: run on vtium's own report, it counts each error once and none
// of those lines, whatever words the drops lines use
#[test]
fn vtium_config_counts_each_error_of_check_config_once() {
    let (d, _) = head_file(
        "counted",
        "version = 1\n\
         [display-group desk]\n\
         frob = 1\n\
         [rules]\n\
         display * -> desk\n\
         input path:pci-0000:15:00.0-usb-0:3.3 -> desc\n",
    );
    let out = check(&d, &["--no-devices"]);
    assert_eq!(out.status.code(), Some(1));
    let problems: Vec<String> = String::from_utf8_lossy(&out.stderr)
        .lines()
        .map(str::to_owned)
        .collect();
    let drops = problems
        .iter()
        .filter(|l| {
            vtium_settings::Drops::ALL
                .iter()
                .any(|d| l.ends_with(&d.to_string()))
        })
        .count();
    // the two errors, each followed by what it drops
    assert_eq!(drops, 2, "{problems:#?}");
    let checked = vtium_config_core::drafts::Checked {
        verdict: vtium_config_core::drafts::Verdict::Failed,
        problems: problems.clone(),
        notes: Vec::new(),
    };
    // the two errors, `frob` and the rule to `desc`, and none of what they
    // drop
    assert_eq!(checked.count(), 2, "{problems:#?}");
    assert_eq!(problems.len(), 4, "{problems:#?}");
}

// ADR-1401 D7: a policy line vtium cannot read makes the file closed and
// broken; `vtium check-config` names the line, says the whole file drops
// under the closed policy, and exits 1
// covers: platform.heads.policy
#[test]
fn check_config_names_a_policy_line_it_cannot_read_and_exits_1() {
    let (d, file) = head_file(
        "unreadable-policy",
        "version = 1\npolicy = opne\n[display-group desk]\n[rules]\ndisplay * -> desk\n",
    );
    let out = check(&d, &[]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    let prefix = format!("{}:2: ", file.display());
    let named: Vec<&str> = err.lines().filter(|l| l.starts_with(&prefix)).collect();
    assert!(
        named
            .iter()
            .any(|l| l.contains("`policy` cannot be \"opne\"")),
        "{err}"
    );
    assert!(
        named
            .iter()
            .any(|l| l.contains("rejects the file and applies the closed policy")),
        "{err}"
    );
}

// ADR-1401 D7: each error says what it drops, and standard output ends on
// what a start does with the file and the policy it states
// covers: platform.heads.rules
#[test]
fn each_error_says_what_it_drops_and_the_outcome_follows() {
    let (d, file) = head_file(
        "drops",
        "version = 1
         policy = closed
         [display-group desk]
         [display-group kiosk]
         consoles = 0
         [rules]
         display * -> desk
         input * -> kiosk
         input name:Foo -> nosuch
",
    );
    // judged by the rules alone, so the route's message names no device
    // of the machine the test runs on
    let out = check(&d, &["--no-devices"]);
    assert_eq!(out.status.code(), Some(1));
    let f = file.display();
    let err = String::from_utf8_lossy(&out.stderr);
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(
        lines,
        [
            format!("{f}:5: `consoles` cannot be \"0\". `consoles` takes 1 or more."),
            format!(
                "{f}:5: Because of this error, vtium ignores this display group and all rules that refer to it."
            ),
            format!(
                "{f}:9: This rule sends devices to display group \"nosuch\", but the file has no display group of that name. Correct the name, or add a `[display-group NAME]` section for \"nosuch\"."
            ),
            format!(
                "{f}:9: Because of this error, vtium skips this rule and checks each device against the next rule."
            ),
            // ADR-1403 D3: what survives sends no keyboard to desk, which
            // the closed policy isolates
            format!(
                "{f}: No input rule sends a keyboard to display group \"desk\". Rule 1 sends displays to \"desk\". Add an input rule that sends a keyboard to \"desk\" or to `roaming`."
            ),
        ],
        "{err}"
    );
    let notes = String::from_utf8_lossy(&out.stdout);
    let tail: Vec<&str> = notes.lines().rev().take(2).collect();
    assert_eq!(
        tail,
        [
            format!(
                "{f}: The policy is closed. vtium ignores input from a device that no rule matches. A display group without an `isolated` line is isolated. The keyboard safeguards (anti-lockout and the rescue key) are off."
            ),
            format!(
                "{f}: vtium applies the valid display groups and rules and disables the rescue key. Each display group retains its `isolated` setting. Groups without an `isolated` setting are isolated by default. vtium displays `vtium.conf contains errors. vtium is using only the valid parts of the file.`."
            ),
        ],
        "{notes}"
    );
}

// A key vtium ignores inside a head is still reported with its line, and
// the check exits 1 for it, but it drops nothing: under either policy the
// outcome is the file as written, with no notice.
//
// References:
// - ADR-1510 D2: an ignored key in a section counts toward the outcome as an unknown top-level key does.
#[test]
fn a_key_vtium_ignores_in_a_head_is_reported_and_the_file_runs_as_written() {
    for (name, policy) in [
        ("ignored-open", ""),
        ("ignored-closed", "policy = closed\n"),
    ] {
        let (d, file) = head_file(
            name,
            &format!(
                "version = 1\n{policy}[display-group desk]\nisolated = yes\nfrob = 1\n[rules]\ndisplay * -> desk\ninput * -> desk\n"
            ),
        );
        let out = check(&d, &["--no-devices"]);
        assert_eq!(out.status.code(), Some(1), "{name}");
        let f = file.display();
        let n = if policy.is_empty() { 4 } else { 5 };
        let err = String::from_utf8_lossy(&out.stderr);
        let lines: Vec<&str> = err.lines().collect();
        assert_eq!(
            lines,
            [
                format!(
                    "{f}:{n}: This section has no key named \"frob\". Correct the spelling, or remove the line."
                ),
                format!("{f}:{n}: Because of this error, vtium ignores this line."),
            ],
            "{name}: {err}"
        );
        let notes = String::from_utf8_lossy(&out.stdout);
        let outcome = format!("{f}: vtium starts with this file as written and shows no notice.");
        assert!(notes.lines().any(|l| l == outcome), "{name}: {notes}");
        assert!(!notes.contains("not isolated"), "{name}: {notes}");
    }
}

// ADR-1401 D9, D10: a head's `consoles` past vtium.conf's
// `display-group-consoles-max` counts against the file, so the check exits 1
// covers: platform.heads.rules
#[test]
fn consoles_past_head_consoles_max_exit_1() {
    let (d, file) = head_file(
        "cap",
        "version = 1
[display-group desk]
consoles = 5
[rules]
display * -> desk
input * -> roaming
",
    );
    let out = check(&d, &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        format!(
            "{}:3: Display group \"desk\" asks for more consoles than `display-group-consoles-max` allows. Display group \"desk\" gets 4. Lower the `consoles` line of display group \"desk\" to 4 or fewer, or raise `display-group-consoles-max` in vtium.conf.\n",
            file.display()
        )
    );
    let out = check(&d, &["--display-group-consoles-max=5"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
}

// ADR-1401 D4, D7: input sent to a head by `name` alone is a note on
// standard output, outside the exit status
#[test]
fn a_candidate_with_only_notes_exits_0_and_prints_them_on_stdout() {
    let (d, file) = head_file(
        "notes",
        "version = 1\n[display-group desk]\n[rules]\ndisplay * -> desk\ninput name:Foo* -> desk\n",
    );
    let out = check(&d, &[]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
    let notes = String::from_utf8_lossy(&out.stdout);
    let weak = format!(
        "{}:5: weak match: this rule matches by `id` or `name` alone, which any device can claim",
        file.display()
    );
    assert!(notes.lines().any(|l| l == weak), "{notes}");
}

// ADR-1401 D7: check-config asks the glyph helper which of the locale's
// letters a font set covers. Here the console's Helper::coverage asks
// vtium-config's real serve mode. For a font set the helper reads, the
// answer names the letters the font set covers. For a font set the helper
// draws nothing from, the answer is the helper's reason.
#[test]
fn the_real_helper_answers_a_coverage_query() {
    let d = Scratch::new("coverage-real-helper");
    #[expect(
        clippy::disallowed_methods,
        reason = "the query's clock stands at the real time, so its wait is the whole wait"
    )]
    let at = std::time::Instant::now();
    let ask = |name: &str, text: &str, letters: &[u32]| {
        let command = stand_in::real_helper(&d.join(format!("{name}.kinds")), None);
        let launcher = vtium::helper::Launcher::open(command).expect("the helper's program");
        let mut helper = vtium::helper::Helper::new(
            launcher,
            std::sync::Arc::new(|| {}),
            at,
            vtium::helper::FritText {
                name: name.to_owned(),
                text: text.to_owned(),
            },
            None,
            vtium::deferred::Shared::default(),
            0,
        );
        helper.coverage(letters, std::time::Duration::from_secs(30), &|| at)
    };
    // unscii-8 has a glyph for A and none for U+10FFFD, a private-use
    // codepoint
    let letters = [u32::from('A'), 0x10_fffd];
    let (covered, _font) = ask("unscii", "source=builtin:unscii-8\n", &letters).expect("an answer");
    assert_eq!(covered, [u32::from('A')]);
    let why = ask("missing", "source=file:/nonexistent/vtium.psf\n", &letters)
        .expect_err("a font set that draws nothing has no coverage");
    assert!(why.contains("/nonexistent/vtium.psf"), "{why}");
}

// ADR-1204 D7: check-config asks the glyph helper which fonts a font set
// lacks. Here the console's Helper::sources asks vtium-config's real serve
// mode. For a font set with a font left, the answer names each missing font
// by its line and spelling. For a font set with no font left, the answer
// says first that it draws nothing, then names each missing font, so
// check-config still reports them.
#[test]
fn the_real_helper_answers_a_sources_query() {
    let d = Scratch::new("sources-real-helper");
    #[expect(
        clippy::disallowed_methods,
        reason = "the query's clock stands at the real time, so its wait is the whole wait"
    )]
    let at = std::time::Instant::now();
    let ask = |name: &str, text: &str| {
        let command = stand_in::real_helper(&d.join(format!("{name}.kinds")), None);
        let launcher = vtium::helper::Launcher::open(command).expect("the helper's program");
        let mut helper = vtium::helper::Helper::new(
            launcher,
            std::sync::Arc::new(|| {}),
            at,
            vtium::helper::FritText {
                name: name.to_owned(),
                text: text.to_owned(),
            },
            None,
            vtium::deferred::Shared::default(),
            0,
        );
        helper.quiet();
        helper.sources(std::time::Duration::from_secs(30), &|| at)
    };
    let half = ask(
        "half",
        "source=font:Gone Nowhere Mono\nversion=2.304\nsource=builtin:unscii-8\n",
    )
    .expect("an answer");
    let lines: Vec<&str> = half.lines().collect();
    assert_eq!(lines.len(), 1, "{half}");
    assert!(
        lines[0].starts_with("missing\t1\tfont:Gone Nowhere Mono\t"),
        "{half}"
    );
    let none = ask(
        "none",
        "source=font:Gone Nowhere Mono\nsource=bdf:/nonexistent/vtium.bdf\n",
    )
    .expect("an answer for a set with no font left");
    let lines: Vec<&str> = none.lines().collect();
    assert_eq!(lines.len(), 3, "{none}");
    assert!(lines[0].starts_with("nothing\t0\t\t"), "{none}");
    assert!(
        lines[1].starts_with("missing\t1\tfont:Gone Nowhere Mono\t"),
        "{none}"
    );
    assert!(
        lines[2].starts_with("missing\t2\tbdf:/nonexistent/vtium.bdf\t"),
        "{none}"
    );
}

/// What `vtium check-config` prints on standard output for a vtium.conf
/// whose `font-paths` names the folder `fonts`, which exits 0 and prints
/// nothing on standard error, since the note stands outside the status.
fn font_paths_stdout(d: &Path, fonts: &Path) -> String {
    std::fs::write(
        d.join("vtium.conf"),
        format!("font-paths={}\n{CLEAN_SECTIONS}", fonts.display()),
    )
    .expect("a configuration");
    let out = check(d, &[]);
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
    assert_eq!(out.status.code(), Some(0));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// The note of `stdout` about the `font-paths` folder `fonts`, if any.
fn font_path_note<'a>(stdout: &'a str, fonts: &Path) -> Option<&'a str> {
    let named = format!("{:?}", fonts.display().to_string());
    stdout
        .lines()
        .find(|l| l.starts_with("font-paths:") && l.contains(&named))
}

// A folder of `font-paths` that the user owns yields no active font,
// because the trust rule takes a font only from folders that root owns.
// The test runs as an ordinary user, so its own scratch folder is that
// case. check-config notes the folder, says that vtium draws no font from
// it and why, and names the two ways to install one of its fonts as a
// system font.
//
// References:
// - ADR-1205 D4: a font draws only from a folder that passes the trust rule.
// - ADR-1205 D5: a user's font reaches the console by its install as a system font.
#[test]
fn a_font_paths_folder_a_user_owns_is_noted_with_the_way_to_install_its_fonts() {
    use std::os::unix::fs::PermissionsExt;
    let d = Scratch::new("check-user-font-folder");
    let fonts = d.join("fonts");
    std::fs::create_dir(&fonts).expect("a font folder");
    std::fs::set_permissions(&fonts, std::fs::Permissions::from_mode(0o755))
        .expect("a folder others can read");
    let stdout = font_paths_stdout(&d, &fonts);
    let note = font_path_note(&stdout, &fonts).unwrap_or_else(|| panic!("{stdout}"));
    assert!(note.contains("vtium draws no font from"), "{note}");
    assert!(note.contains(", because "), "{note}");
    assert!(
        note.contains("`vtium config fonts --install-system FILE`"),
        "{note}"
    );
    assert!(note.contains("Fonts tab"), "{note}");
    // handing a user's folder to root is not the way to use its fonts
    assert!(!note.contains("chown"), "{note}");
}

// A folder of `font-paths` that root owns and that passes the trust rule
// draws no note. `/usr` stands for it, since root owns it on every
// machine the tests run on, but in the user namespace of `make arm-test`,
// where no file is root's, and there the test skips and says so.
//
// References:
// - ADR-1205 D4: a font draws only from a folder that passes the trust rule.
#[test]
fn a_font_paths_folder_root_owns_draws_no_note() {
    use std::os::unix::fs::MetadataExt;
    let usr = Path::new("/usr");
    let owner = std::fs::metadata(usr).expect("/usr").uid();
    if owner != 0 {
        eprintln!("/usr belongs to uid {owner}, so no folder is root's: the test is skipped");
        return;
    }
    let d = Scratch::new("check-root-font-folder");
    let stdout = font_paths_stdout(&d, usr);
    assert_eq!(font_path_note(&stdout, usr), None, "{stdout}");
}
