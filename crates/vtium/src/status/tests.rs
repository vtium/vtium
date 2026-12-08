use std::path::Path;

use vtium_settings::state::{Device, Guard, Head, State};

use super::*;
use crate::scratch::Scratch;

/// A state file of the vtium on VT 2 that runs as `pid`.
fn state(pid: u32) -> State {
    State {
        tty: "tty2".into(),
        pid,
        supervisor: "systemd".into(),
        policy: "open".into(),
        runs: "file".into(),
        line: None,
        active_head: Some("desk".into()),
        displays: vec![Device {
            name: "DP-1".into(),
            keys: vec!["connector:card0/DP-1".into()],
            by: "rule".into(),
            rule_line: Some(12),
            went: "head".into(),
            head: Some("desk".into()),
        }],
        inputs: vec![Device {
            name: "AT keyboard".into(),
            keys: vec!["class:keyboard".into()],
            by: "anti-lockout".into(),
            rule_line: None,
            went: "roaming".into(),
            head: None,
        }],
        guards: vec![Guard {
            guard: "anti-lockout".into(),
            devices: vec!["AT keyboard".into()],
        }],
        heads: vec![Head {
            name: "desk".into(),
            displays: vec!["DP-1".into()],
            keyboards: vec!["AT keyboard".into()],
        }],
    }
}

/// A run directory under `dir` with VT 2's file from a running vtium,
/// process 812; VT 3's from process 813, which runs a shell now; VT 4's,
/// which is no state file; and VT 5 with no file.
fn host(dir: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let (run, proc) = (dir.join("run"), dir.join("proc"));
    for (vt, text) in [
        (2, state(812).json()),
        (
            3,
            State {
                tty: "tty3".into(),
                ..state(813)
            }
            .json(),
        ),
        (4, "{\"version\":1".to_owned()),
    ] {
        std::fs::create_dir_all(run.join(format!("tty{vt}"))).unwrap();
        std::fs::write(state::path(&run, vt), text).unwrap();
    }
    std::fs::create_dir_all(run.join("tty5")).unwrap();
    for (pid, comm, uid) in [(812, "vtium", 0), (813, "bash", 0)] {
        process(&proc, pid, comm, uid);
    }
    (run, proc)
}

/// Lists the process `pid` under `proc`, named `comm` and run by the user
/// `uid`, as `/proc/PID/comm` and the `Uid:` line of `/proc/PID/status`
/// give them.
fn process(proc: &Path, pid: u32, comm: &str, uid: u32) {
    let dir = proc.join(pid.to_string());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("comm"), format!("{comm}\n")).unwrap();
    std::fs::write(
        dir.join("status"),
        format!("Name:\t{comm}\nUid:\t{uid}\t{uid}\t{uid}\t{uid}\n"),
    )
    .unwrap();
}

// ADR-1401 D12: `vtium status` prints each running vtium's state file as
// text, says of a file whose process is not a running vtium that the
// console is not running and shows nothing of it, and says why it cannot
// read a file that is no state file. A VT with no file prints nothing.
#[test]
fn status_prints_each_running_vtiums_state_and_no_stale_one() {
    let dir = Scratch::new("status-text");
    let (run, proc) = host(&dir);
    let found = found(&run, &proc);
    assert_eq!(found.iter().map(|f| f.vt).collect::<Vec<_>>(), [2, 3, 4]);
    assert_eq!(found[0].read, Ok(state(812)));
    assert!(found[0].running);
    assert!(!found[1].running);
    let text = text(&found);
    assert_eq!(
        text,
        [
            String::new(),
            words::runs(2, 812, "systemd"),
            format!("  {}", words::policy("open", words::RUNS_FILE)),
            format!("  {}", words::active_head("desk")),
            format!(
                "  {}",
                words::display("DP-1", &words::went_head("desk"), &words::by_rule(12))
            ),
            format!(
                "  {}",
                words::input(
                    "AT keyboard",
                    words::WENT_ROAMING,
                    &words::by_guard(words::ANTI_LOCKOUT)
                )
            ),
            format!("  {}", words::guard(words::ANTI_LOCKOUT, "AT keyboard")),
            format!("  {}", words::head("desk", "DP-1", "AT keyboard")),
            String::new(),
            words::not_running(3, 813),
            String::new(),
            words::state_unread(4, &words::unread(&Unread::NotJson)),
            String::new(),
        ]
        .join("\n")
    );
    assert!(!text.contains("tty3"), "nothing of the stale file shows");
}

// ADR-1401 D12: on a host booted with systemd `vtium status` prints the
// table of the program each VT runs first, and exits as the table does;
// without systemd it says why there is no table, still prints the state
// files, and exits 0.
#[test]
fn status_prints_the_table_only_where_systemd_runs() {
    let dir = Scratch::new("status-table");
    let (run, proc) = host(&dir);
    let root = dir.join("root");
    let mut tables = 0;
    let mut table = |out: &mut dyn Write, _: &mut dyn Write| {
        tables += 1;
        let _ = writeln!(out, "TABLE");
        1
    };
    let mut out = Vec::new();
    let status = super::run(
        (&root, &run, &proc),
        false,
        &mut table,
        &mut out,
        &mut Vec::new(),
    );
    let out = String::from_utf8(out).unwrap();
    assert_eq!(status, 0);
    assert!(
        out.starts_with(&format!("{}\n\nVT 2:", words::NO_TABLE)),
        "{out}"
    );
    std::fs::create_dir_all(root.join("run/systemd/system")).unwrap();
    let mut out = Vec::new();
    let status = super::run(
        (&root, &run, &proc),
        false,
        &mut table,
        &mut out,
        &mut Vec::new(),
    );
    let out = String::from_utf8(out).unwrap();
    assert_eq!(status, 1, "the table's status");
    assert!(out.starts_with("TABLE\n\nVT 2:"), "{out}");
    assert_eq!(tables, 1);
}

// `--json` prints the state files as one object, each VT's own state as
// the file holds it, with whether it runs, and an error for a file it
// cannot read; it prints no table.
#[test]
fn status_json_holds_each_state_file_and_whether_it_runs() {
    let dir = Scratch::new("status-json");
    let (run, proc) = host(&dir);
    let mut out = Vec::new();
    let mut table = |_: &mut dyn Write, _: &mut dyn Write| -> i32 { panic!("no table in JSON") };
    let status = super::run(
        (&dir, &run, &proc),
        true,
        &mut table,
        &mut out,
        &mut Vec::new(),
    );
    assert_eq!(status, 0);
    let value = Value::parse(std::str::from_utf8(&out).unwrap()).unwrap();
    assert_eq!(value.get("version"), Some(&Value::Number(1)));
    let Some(Value::Array(consoles)) = value.get("consoles") else {
        panic!("no consoles: {value}");
    };
    assert_eq!(consoles.len(), 3);
    assert_eq!(consoles[0].get("running"), Some(&Value::Bool(true)));
    assert_eq!(
        State::read(&consoles[0].get("state").unwrap().to_string()),
        Ok(state(812))
    );
    assert_eq!(consoles[1].get("running"), Some(&Value::Bool(false)));
    assert_eq!(consoles[2].get("state"), Some(&Value::Null));
    assert!(consoles[2].get("error").is_some());
}

#[test]
fn status_takes_json_and_help_and_refuses_the_rest() {
    let args = |words: &[&str]| words.iter().map(OsString::from).collect::<Vec<_>>();
    assert_eq!(
        parse(&args(&["status"])),
        Some(Ok(Parsed::Run { json: false }))
    );
    assert_eq!(
        parse(&args(&["status", "--json"])),
        Some(Ok(Parsed::Run { json: true }))
    );
    assert_eq!(parse(&args(&["status", "-h"])), Some(Ok(Parsed::Help)));
    assert!(matches!(parse(&args(&["status", "--vt"])), Some(Err(_))));
    assert_eq!(parse(&args(&["reload"])), None);
    assert_eq!(parse(&args(&[])), None);
}

/// A name that would set the clipboard through OSC 52, clear the screen
/// through a one-byte CSI, and turn the rest of the line around through a
/// direction override, were a terminal to receive it raw.
const HOSTILE: &str = "\u{1b}]52;c;aGk=\u{7}\u{9b}2J\u{202e}x";

/// Whether `text` holds a control character other than a line's end, or
/// a direction override.
fn holds_a_control(text: &str) -> bool {
    text.chars()
        .any(|c| (c.is_control() && c != '\n') || c == '\u{202e}')
}

// A state file's names come from devices, which a USB, uinput or
// Bluetooth device names itself, and from the drawing process. `vtium
// status` shows each control and direction override in them as `?` in
// its text, and escapes them in its JSON, so nothing in the file reaches
// root's terminal as a control.
#[test]
fn status_shows_no_control_from_the_file() {
    let dir = Scratch::new("status-hostile");
    let (run, proc) = host(&dir);
    let hostile = || HOSTILE.to_owned();
    let device = Device {
        name: hostile(),
        keys: vec![hostile()],
        by: hostile(),
        rule_line: None,
        went: hostile(),
        head: Some(hostile()),
    };
    let file = State {
        supervisor: hostile(),
        policy: hostile(),
        runs: hostile(),
        line: Some(hostile()),
        active_head: Some(hostile()),
        displays: vec![device.clone()],
        inputs: vec![Device {
            went: "head".into(),
            ..device
        }],
        guards: vec![Guard {
            guard: hostile(),
            devices: vec![hostile()],
        }],
        heads: vec![Head {
            name: hostile(),
            displays: vec![hostile()],
            keyboards: vec![hostile()],
        }],
        ..state(812)
    };
    std::fs::write(state::path(&run, 2), file.json()).unwrap();
    let found = found(&run, &proc);
    assert_eq!(found[0].read, Ok(file), "the file reads as written");
    assert!(found[0].running);
    let text = text(&found);
    assert!(!holds_a_control(&text), "{text:?}");
    assert!(text.contains("?]52;c;aGk=??2J?x"), "{text:?}");
    let json = json(&found);
    assert!(!holds_a_control(&json), "{json:?}");
    assert!(
        json.contains("\\u001b]52;c;aGk=\\u0007\\u009b2J\\u202ex"),
        "{json:?}"
    );
}

// `vtium status` reads at most one byte past the state file's bound, so a
// file that never ends, here /dev/zero in the file's place, reads as no
// state file instead of filling the memory.
#[test]
fn status_reads_no_more_than_the_bound() {
    let dir = Scratch::new("status-endless");
    let (run, proc) = host(&dir);
    std::fs::create_dir_all(run.join("tty6")).unwrap();
    std::os::unix::fs::symlink("/dev/zero", state::path(&run, 6)).unwrap();
    let found = found(&run, &proc);
    let endless = found.iter().find(|f| f.vt == 6).unwrap();
    assert_eq!(endless.read, Err(words::unread(&Unread::NotJson)));
}

// Any user may name a process of theirs vtium, by its file's name or by
// writing its `comm`, and only root's vtium has a run directory. A state
// file whose process is named vtium but is run by another user, or by a
// user who runs a program that is root's through a set-user-ID bit, is
// from no running vtium, and shows nothing of the file as current.
#[test]
fn status_counts_only_roots_vtium_as_running() {
    let dir = Scratch::new("status-owner");
    let (run, proc) = host(&dir);
    for (vt, pid) in [(6, 814), (7, 815)] {
        std::fs::create_dir_all(run.join(format!("tty{vt}"))).unwrap();
        std::fs::write(state::path(&run, vt), state(pid).json()).unwrap();
    }
    process(&proc, 814, "vtium", 1000);
    // real user 1000, effective user root
    let setuid = proc.join("815");
    std::fs::create_dir_all(&setuid).unwrap();
    std::fs::write(setuid.join("comm"), "vtium\n").unwrap();
    std::fs::write(setuid.join("status"), "Name:\tvtium\nUid:\t1000\t0\t0\t0\n").unwrap();
    let found = found(&run, &proc);
    let running = |vt: u16| found.iter().find(|f| f.vt == vt).unwrap().running;
    assert!(running(2), "root's vtium runs");
    assert!(!running(6), "another user's vtium");
    assert!(!running(7), "a set-user-ID program run by another user");
}
