//! What check-config says of a font set whose layer stack is partial, a
//! CJK layer with no `unifont` layer after it, and of a head that names
//! one of the built-in looks.

use std::ffi::OsString;
use std::path::PathBuf;

use super::tests::{heads_fixture, nowhere};
use super::*;
use crate::config;

/// The font sets the tests name, each with the `source=` line every set
/// needs and the layers its name says.
const SETS: [(&str, &str); 5] = [
    ("jp", "layer=cjk-jp\n"),
    ("both", "layer=cjk-jp\nlayer = cjk-kr # Hangul too\n"),
    ("full", "layer=cjk-jp\nlayer=unifont\n"),
    ("early", "layer=unifont\nlayer=cjk-kr\n"),
    ("plain", "# layer=cjk-jp\n"),
];

/// check-config's outcome for vtium.conf `text`, with the font sets of
/// [`SETS`] and the layers they name in the frits' directory beside it,
/// and the file's path, which each line on it begins with.
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
fn checked(fixture: &str, text: &str) -> (Outcome, String) {
    let (_dir, file, _) = heads_fixture(fixture, text, 0o644);
    let frits = file.with_file_name("frits");
    std::fs::create_dir_all(frits.join("layers")).unwrap();
    for (name, layers) in SETS {
        let set = format!("source=builtin:unscii-8\n{layers}");
        std::fs::write(frits.join(format!("{name}.vtfrit")), set).unwrap();
    }
    for (name, role) in [
        ("cjk-jp", "script"),
        ("cjk-kr", "script"),
        ("unifont", "fallback"),
    ] {
        let layer = format!("role={role}\nsource=font:{name}\n");
        std::fs::write(frits.join(format!("layers/{name}.vtlayer")), layer).unwrap();
    }
    let host = Host {
        conf_file: file.with_file_name("absent.conf"),
        udev_control: file.clone(),
        roots: nowhere(),
        frits,
        frit_trust: font::trust().below(file.parent().unwrap()),
        systemd_root: PathBuf::from("/nonexistent/vtium/root"),
        console_fonts: Vec::new(),
        batch: PathBuf::from("/nonexistent/vtium/batch.conf"),
        gpu: false,
        sessions: Sessions::Run,
    };
    let args: Vec<OsString> = [SUBCOMMAND, "--no-devices", file.to_str().unwrap()]
        .iter()
        .map(OsString::from)
        .collect();
    let out = outcome_with(
        &config::load(&args, &mut config::read_bytes),
        &host,
        None,
        None,
        None,
    );
    (out, file.display().to_string())
}

/// The lines of `lines` that speak of the `unifont` layer.
fn of_unifont(lines: &[String]) -> Vec<&String> {
    lines.iter().filter(|l| l.contains("unifont")).collect()
}

/// A vtium.conf whose top level and looks name the font set `top` and
/// `set`, and whose sections adjust each built-in look with `set`.
fn conf(top: &str, set: &str) -> String {
    format!(
        "font-name = {top}\nversion = 1\n[look own]\nfont-name = {set}\n[look default]\nfont-name = {set}\n[look vt-console]\nfont-name = {set}\n[look builtin]\nfont-name = {set}\n[display-group a]\nlook = own\n[rules]\ndisplay * -> a\n"
    )
}

// A font set that names a CJK layer with no unifont layer after it draws
// Han, kana and Hangul as hollow boxes wherever that layer cannot draw
// them. check-config notes each such look, and the top level's font set,
// on standard output: the note names the CJK layer and says that adding
// the unifont layer after it completes the stack. A partial stack is a
// choice, not a fault, so the note counts for nothing: the warnings and
// the exit status are those of the same file with complete stacks.
//
// A section of a built-in look keeps that look's own layers behind the
// font set it names: default's and vt-console's end with unifont, which
// completes the stack, and builtin has none, so its section's stack is
// partial as a written look's is.
//
// References:
// - ADR-1204 D16, "Complete layer stacks" and "Looks people write": the
//   partial stack, and check-config's note on standard output.
// - ADR-1204 D16, "The names are protected": a section's font heads the
//   built-in look's chain, with the look's layers behind it.
#[test]
fn a_partial_stack_is_noted_and_counts_for_nothing() {
    let (partial, f) = checked("partial-stack", &conf("jp", "jp"));
    let (complete, _) = checked("complete-stack", &conf("full", "full"));
    let note = |of: &str, line: usize| {
        format!(
            "{f}:{line}: {of}names the layer cjk-jp and no unifont layer after cjk-jp. Han, kana and Hangul then draw as hollow boxes where cjk-jp cannot draw them. Add the layer unifont after cjk-jp to complete the font set."
        )
    };
    let noted: Vec<String> = of_unifont(&partial.stdout)
        .into_iter()
        .map(|l| {
            l.split(" vtium still")
                .next()
                .unwrap_or_default()
                .to_owned()
        })
        .collect();
    assert_eq!(
        noted,
        [
            note("The font set jp ", 1),
            note("Look \"own\": the font set jp ", 4),
            note("Look \"builtin\": the font set jp ", 10),
        ],
        "{:#?}",
        partial.stdout
    );
    assert!(
        of_unifont(&partial.stderr).is_empty(),
        "{:#?}",
        partial.stderr
    );
    assert_eq!(partial.status, complete.status);
    let files = |out: &Outcome| -> Vec<String> {
        out.stderr
            .iter()
            .map(|l| l.replace("complete-stack", "partial-stack"))
            .collect()
    };
    assert_eq!(files(&complete), partial.stderr);
    assert!(
        of_unifont(&complete.stdout).is_empty(),
        "{:#?}",
        complete.stdout
    );
}

// The note names each CJK layer that no unifont layer follows, and says
// to add unifont after the last of them; a unifont layer before a CJK
// layer does not complete the stack, and a `layer=` line in a comment
// names no layer.
//
// References:
// - ADR-1204 D16, "Complete layer stacks": the unifont layer after the
//   CJK layer.
#[test]
fn the_note_names_each_cjk_layer_no_unifont_follows() {
    let text = "version = 1\n[look both]\nfont-name = both\n[look early]\nfont-name = early\n[look plain]\nfont-name = plain\n[display-group a]\nlook = both\n[rules]\ndisplay * -> a\n";
    let (out, f) = checked("partial-layers", text);
    assert_eq!(
        of_unifont(&out.stdout),
        [
            &format!(
                "{f}:3: Look \"both\": the font set both names the layers cjk-jp and cjk-kr and no unifont layer after cjk-kr. Han, kana and Hangul then draw as hollow boxes where cjk-jp and cjk-kr cannot draw them. Add the layer unifont after cjk-kr to complete the font set. vtium still draws the look."
            ),
            &format!(
                "{f}:5: Look \"early\": the font set early names the layer cjk-kr and no unifont layer after cjk-kr. Han, kana and Hangul then draw as hollow boxes where cjk-kr cannot draw them. Add the layer unifont after cjk-kr to complete the font set. vtium still draws the look."
            ),
        ],
        "{:#?}",
        out.stdout
    );
}

// The names default, vt-console and builtin always reach the built-in
// looks, so a head that names one with no section for it draws that look,
// and check-config warns of no unknown look. A head that names a look
// with no section and no built-in look's name is still warned of.
//
// References:
// - ADR-1204 D16, "Which look a head draws": `look = vt-console` and
//   `look = builtin`.
#[test]
fn a_head_that_names_a_built_in_look_names_a_look_vtium_knows() {
    let text = "version = 1\n[display-group a]\nlook = vt-console\n[display-group b]\nlook = builtin\n[display-group c]\nlook = default\n[display-group d]\nlook = mystery\n[rules]\ndisplay * -> a\n";
    let (out, f) = checked("builtin-heads", text);
    let unknown: Vec<&String> = out
        .stderr
        .iter()
        .filter(|l| l.contains("has no look named"))
        .collect();
    assert_eq!(
        unknown,
        [&format!(
            "{f}:9: Display group \"d\" uses the default look, because vtium.conf has no look named \"mystery\". Add a `[look NAME]` section with that name, or change the `look` line of the display group."
        )],
        "{:#?}",
        out.stderr
    );
}
