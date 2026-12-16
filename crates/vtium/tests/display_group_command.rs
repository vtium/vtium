//! `vtium display-group` run as a person runs it: the binary, asked only
//! for its usage, so no test reaches a running vtium. The command's old
//! word `vtium head` still runs for one release, and prints a note on
//! standard error that names the new word (ADR-1520 D8).

use std::process::{Command, Output};

use vtium::control::head::{OLD_WORD, WORD};
use vtium::control::words;

/// `vtium WORDS...`.
fn vtium(words: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vtium"))
        .args(words)
        .output()
        .expect("vtium runs")
}

#[test]
fn display_group_prints_its_usage_and_no_note() {
    let out = vtium(&["display-group", "--help"]);
    assert_eq!(out.status.code(), Some(0));
    let usage = String::from_utf8_lossy(&out.stdout);
    assert!(usage.starts_with(words::HEAD_USAGE[0]), "{usage}");
    assert!(words::HEAD_USAGE[0].contains("vtium display-group active"));
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
}

#[test]
fn the_old_word_head_runs_and_names_display_group() {
    assert_eq!((OLD_WORD, WORD), ("head", "display-group"));
    let out = vtium(&[OLD_WORD, "--help"]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(out.stdout, vtium(&[WORD, "--help"]).stdout);
    let note = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        note,
        format!("{}\n", words::old_command_word(OLD_WORD, WORD))
    );
    assert!(note.contains("vtium display-group"), "{note}");
}
