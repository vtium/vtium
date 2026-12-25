//! The public client against both the installed form of the helper and
//! stand-ins that stop, lie about the greeting or leave a question open.
//!
//! References:
//! - ADR-1210 D2, D3 and D5: one greeting per child and one pair per scan.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use vtium_font::{
    Cell, Face, Script, Style,
    set::{Set, SetFace},
};
use vtium_font_helper::client::*;
use vtium_font_helper::serve as wire;
use vtium_term::PointerShape;

const BIN: &str = env!("CARGO_BIN_EXE_vtium-font-helper");
const NUMBER: u32 = wire::PROTOCOL;
const PAIR: Pair = Pair {
    protocol: NUMBER,
    revision: wire::DESCRIPTION_REVISION,
};

struct Files(PathBuf);

impl Files {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "client-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    // Use only shell builtins. The process we check is the only one
    // holding either pipe. Copy the script from another process so a
    // concurrent fork never inherits the executable open for writing.
    fn start(&self, bytes: &[u8], after: &str) -> Helper {
        let file = self.0.join("helper");
        let printf: String = bytes.iter().map(|b| format!("\\{b:03o}")).collect();
        let script = format!(
            "#!/bin/sh\n[ \"$1\" = --protocol ] && [ \"$2\" = {NUMBER} ] && [ \"$PWD\" = / ] || exit 1\nprintf %s $$ > \"$0.pid\"\nprintf '{printf}'\n{after}\n"
        );
        let source = self.0.join("script");
        std::fs::write(&source, script).unwrap();
        vtium_testscript::executable_copy(&source, &file);
        Helper::at(file)
    }

    fn reaped(&self) {
        let pid = std::fs::read_to_string(self.0.join("helper.pid")).unwrap();
        assert!(
            !Path::new(&format!("/proc/{pid}")).exists(),
            "helper {pid} still exists"
        );
    }
}
impl Drop for Files {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn frame(kind: u32, bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    wire::write_frame(&mut out, kind, bytes).unwrap();
    out
}

fn hello(pair: Pair, version: &[u8]) -> Vec<u8> {
    let mut bytes = pair.protocol.to_le_bytes().to_vec();
    bytes.extend(pair.revision.to_le_bytes());
    bytes.extend(version);
    frame(23, &bytes)
}

fn ready(start: Start) -> Client {
    let Start::Ready(client) = start else {
        panic!("expected a working client, got {start:?}")
    };
    client
}

#[test]
fn other_protocol_wins_over_a_revision_change_and_is_reaped() {
    let dir = Files::new();
    let actual = Pair {
        protocol: NUMBER + 1,
        revision: PAIR.revision + 1,
    };
    let helper = dir.start(
        &hello(actual, b"1.2-rc"),
        "while read -r unused; do :; done",
    );
    assert!(
        matches!(helper.start(Some(PAIR)),Start::AnotherProtocol{expected:NUMBER,actual:n,version} if n==actual.protocol && version=="1.2-rc")
    );
    dir.reaped();
}

#[test]
fn a_new_revision_never_hands_out_a_client_and_drop_reaps_a_stubborn_child() {
    let dir = Files::new();
    let actual = Pair {
        revision: PAIR.revision + 1,
        ..PAIR
    };
    let helper = dir.start(
        &hello(actual, b"2"),
        "read -r unused || while :; do :; done",
    );
    assert!(matches!(helper.start(Some(PAIR)),Start::Changed{expected:PAIR,actual:p} if p==actual));
    dir.reaped();
    let client = ready(helper.start(Some(actual)));
    assert_eq!(client.pair(), actual);
    drop(client);
    dir.reaped();
}

#[test]
fn an_older_helpers_reason_is_clean_and_bounded() {
    let dir = Files::new();
    let mut why = b"bad\x1b".to_vec();
    why.extend("\u{202e}".as_bytes());
    why.resize(4096, 0);
    let helper = dir.start(&frame(3, &why), "exit 2");
    let Start::OlderOrFailed { reason } = helper.start(None) else {
        panic!()
    };
    assert!(reason.starts_with("bad��") && reason.len() <= 4096);
    assert!(!reason.chars().any(vtium_font_helper::onscreen::hides));
    dir.reaped();
}

#[test]
fn no_greeting_or_a_bad_one_never_makes_a_client() {
    let dir = Files::new();
    let good = hello(PAIR, b"v");
    for bytes in [
        vec![],
        good[..5].to_vec(),
        good[..16].to_vec(),
        frame(14, &[0; 4]),
        hello(PAIR, b""),
        hello(PAIR, b"a b"),
        hello(PAIR, b"v\n"),
        hello(PAIR, b"\x7f"),
        hello(PAIR, b"\xff"),
        hello(
            Pair {
                revision: 0,
                ..PAIR
            },
            b"v",
        ),
        hello(
            Pair {
                protocol: 0,
                ..PAIR
            },
            b"v",
        ),
    ] {
        assert!(
            matches!(
                dir.start(&bytes, "exit 0").start(None),
                Start::Unavailable(_)
            ),
            "{bytes:?}"
        );
        dir.reaped();
    }
    for (kind, len) in [(23, 73u32), (3, 4097), (23, u32::MAX)] {
        let bytes = [u32::to_le_bytes(kind), len.to_le_bytes()].concat();
        let helper = dir.start(&bytes, "while read -r unused; do :; done");
        assert!(matches!(
            helper.start(None),
            Start::Unavailable(Failure::Limit)
        ));
        dir.reaped();
    }
    let mut silent = dir.start(&[], "while read -r unused; do :; done");
    silent.limits.start = Duration::from_millis(200);
    assert!(matches!(
        silent.start(None),
        Start::Unavailable(Failure::Deadline)
    ));
}

#[test]
fn a_late_answer_can_never_answer_the_next_question() {
    let dir = Files::new();
    // The first request has no newline. The stand-in holds its answer
    // until the newline in a second path, which must never reach it.
    let mut helper = dir.start(
        &hello(PAIR, b"v"),
        r#"read -r unused && printf '\023\000\000\000\001\000\000\000x'"#,
    );
    helper.limits.answer = Duration::from_millis(200);
    let mut client = ready(helper.start(None));
    assert_eq!(client.describe(Path::new("/first")), Err(Failure::Deadline));
    assert_eq!(
        client.describe(Path::new("/later\n")),
        Err(Failure::Finished)
    );
    dir.reaped();
}

fn frit() -> FritText {
    FritText {
        name: "t".into(),
        text: "source=builtin:unscii-8\n".into(),
    }
}

#[test]
fn missing_sources_are_unknown_while_a_real_empty_list_is_known() {
    let dir = Files::new();
    for (reply, why) in [
        (vec![], Failure::Ended),
        (frame(wire::FRAME_DONE, &[]), Failure::Malformed),
        (
            frame(wire::FRAME_FAILED, b"x\x1b"),
            Failure::Helper("x�".into()),
        ),
        (frame(wire::FRAME_SOURCES, b"broken"), Failure::Malformed),
    ] {
        let mut bytes = hello(PAIR, b"v");
        bytes.extend(reply);
        let mut client = ready(
            dir.start(
                &bytes,
                if why == Failure::Ended {
                    "exit 0"
                } else {
                    "while read -r unused; do :; done"
                },
            )
            .start(None),
        );
        assert_eq!(client.sources(&frit(), None), Err(why));
        dir.reaped();
        assert_eq!(client.sources(&frit(), None), Err(Failure::Finished));
    }
    let bytes = [hello(PAIR, b"v"), frame(wire::FRAME_SOURCES, b"")].concat();
    let mut client = ready(
        dir.start(&bytes, "while read -r unused; do :; done")
            .start(None),
    );
    assert!(client.sources(&frit(), None).unwrap().left_out.is_empty());
}

#[test]
fn a_reply_has_one_budget_across_warnings_and_the_answer() {
    let dir = Files::new();
    let bytes = [
        hello(PAIR, b"v"),
        frame(wire::FRAME_WARNING, b"warning"),
        frame(wire::FRAME_SOURCES, b""),
    ]
    .concat();
    for (frames, bytes_max) in [(1, 100), (2, 22)] {
        let mut helper = dir.start(&bytes, "while read -r unused; do :; done");
        helper.limits.frames = frames;
        helper.limits.bytes = bytes_max;
        let mut client = ready(helper.start(None));
        assert_eq!(client.sources(&frit(), None), Err(Failure::Limit));
        dir.reaped();
    }
}

// Independent reader for the same requests without --protocol.
fn legacy(bytes: &[u8]) -> Vec<(u32, Vec<u8>)> {
    let mut child = Command::new(BIN)
        .env_clear()
        .args(["--sandbox", "off"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let mut rest = out.stdout.as_slice();
    let mut frames = Vec::new();
    while !rest.is_empty() {
        let kind = u32::from_le_bytes(rest[..4].try_into().unwrap());
        let len = u32::from_le_bytes(rest[4..8].try_into().unwrap()) as usize;
        let (body, next) = rest[8..].split_at(len);
        if kind != wire::FRAME_SANDBOX {
            frames.push((kind, body.to_vec()));
        }
        rest = next;
    }
    frames
}
fn request(kind: u32, cell: Cell) -> wire::ServeRequest {
    wire::ServeRequest {
        kind,
        frit: frit(),
        cell,
        band: vtium_font::spacing::Band::NONE,
        style: Style::default(),
        script: Script::Baseline,
        cluster_width: Default::default(),
        doubled: None,
        codepoints: vec![],
        clusters: vec![],
        held: vec![],
        console: None,
    }
}

#[test]
fn five_questions_on_one_real_helper_agree_with_the_original_replies() {
    if let Some(why) = vtium_testscript::qemu_without_seccomp() {
        eprintln!("skipped: {why}");
        return;
    }
    let mut helper = Helper::at(BIN);
    helper.options = vec!["--sandbox".into(), "off".into()];
    let mut client = ready(helper.start(None));
    assert_eq!(client.pair(), PAIR);
    let cell = Cell {
        width: 8,
        height: 8,
    };
    let own = client.cell(&frit(), 8).unwrap();
    assert_eq!(own, CellAnswer::Bitmap(cell));
    assert_eq!(
        legacy(
            &request(
                wire::OWN_CELL,
                Cell {
                    width: 0,
                    height: 8
                }
            )
            .encode()
        ),
        [(
            wire::FRAME_OWN_CELL,
            [cell.width.to_le_bytes(), cell.height.to_le_bytes()].concat()
        )]
    );

    let mut ask = request(wire::ASK, cell);
    ask.codepoints = vec![65];
    let frames = legacy(&ask.encode());
    assert_eq!(frames[0].0, wire::FRAME_GLYPHS);
    let old = Arc::new(Set::from_bytes(frames[0].1[8..].to_vec()).unwrap());
    let answer = client.glyphs(&frit(), Glyphs::new(cell, vec![65])).unwrap();
    assert_eq!(answer.sets.len(), 1);
    let glyph = |set| {
        SetFace::new(set, 8)
            .unwrap()
            .draw(&['A'], Style::default())
            .unwrap()
    };
    assert_eq!(glyph(old), glyph(answer.sets[0].clone()));

    let mut scripted = Glyphs::new(cell, vec![65]);
    scripted.script = Script::Super;
    let raised = client.glyphs(&frit(), scripted).unwrap();
    assert_eq!(raised.made, vec![(65, wire::Made::Scaled)]);

    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><symbol id="default" viewBox="0 0 8 16" data-hotspot="0 0"><rect width="8" height="16" fill="white"/></symbol></svg>"#;
    let shape = PointerShape::Default;
    let p = wire::PointerAsk {
        file: wire::PointerFile::Svg,
        shape,
        size: None,
        heights: vec![16],
        bytes: svg.to_vec(),
    };
    let PointerAnswer::Picture(pic) = client.pointer(shape, Pointer::Svg(svg), 16).unwrap() else {
        panic!()
    };
    assert_eq!(
        legacy(&p.encode()),
        [
            (wire::FRAME_POINTER, pic.payload(shape)),
            (wire::FRAME_DONE, vec![])
        ]
    );
    assert_eq!(
        client.pointer(PointerShape::Text, Pointer::Svg(svg), 16),
        Ok(PointerAnswer::Missing)
    );
    assert!(matches!(
        client.pointer(shape, Pointer::Xcursor(b"bad"), 16),
        Ok(PointerAnswer::Refused(_))
    ));

    let dir = Files::new();
    let path = dir.0.join("Test.hex");
    std::fs::write(&path, b"not a font").unwrap();
    let desc = wire::DescribeAsk { path: path.clone() };
    let old = legacy(&desc.encode());
    assert_eq!(old[0].0, wire::FRAME_NO_DESCRIPTION);
    assert_eq!(
        client.describe(&path),
        Ok(Described::NotAFont(
            String::from_utf8(old[0].1.clone()).unwrap()
        ))
    );
    std::fs::write(&path, b"0041:00000000000000000000000000000000\n").unwrap();
    let Described::Font(d) = client.describe(&path).unwrap() else {
        panic!()
    };
    assert_eq!(
        legacy(&desc.encode()),
        [(wire::FRAME_DESCRIPTION, d.encode())]
    );

    let mut sources = request(
        wire::SOURCES,
        Cell {
            width: 0,
            height: 0,
        },
    );
    sources.frit.text = "source=kbd:not-here\nsource=builtin:unscii-8\n".into();
    let old = legacy(&sources.encode());
    let got = client.sources(&sources.frit, None).unwrap();
    let mut expected: Vec<_> = got
        .warnings
        .iter()
        .map(|w| (wire::FRAME_WARNING, w.as_bytes().to_vec()))
        .collect();
    assert_eq!(got.left_out.len(), 1);
    expected.push((
        wire::FRAME_SOURCES,
        got.left_out[0].line_text().into_bytes(),
    ));
    assert_eq!(old, expected);

    // The same file that was just described must be out of reach once
    // an empty active batch has been sent on this child.
    let batch = vtium_settings::batch::Batch::new(Vec::new());
    client.sources(&frit(), Some((0, &batch))).unwrap();
    assert!(matches!(client.describe(&path), Ok(Described::NotAFont(_))));
}

// A bad header must be refused without waiting for its alleged body.
#[test]
fn wrong_lengths_are_refused_before_the_body_is_read() {
    let dir = Files::new();
    for (kind, len, why) in [
        (wire::FRAME_OWN_CELL, 9u32, Failure::Malformed),
        (wire::FRAME_NO_TEXT_FONT, 4097, Failure::Limit),
        (
            wire::FRAME_OWN_CELL,
            wire::FRAME_BYTES_MAX + 1,
            Failure::Limit,
        ),
        (wire::FRAME_GREETING, 9, Failure::Malformed),
        (wire::FRAME_FILL, 16, Failure::Malformed),
    ] {
        let bytes = [
            hello(PAIR, b"v"),
            kind.to_le_bytes().to_vec(),
            len.to_le_bytes().to_vec(),
        ]
        .concat();
        let mut helper = dir.start(&bytes, "while read -r unused; do :; done");
        helper.limits.answer = Duration::from_millis(200);
        let mut client = ready(helper.start(None));
        assert_eq!(client.cell(&frit(), 8), Err(why), "{kind} {len}");
        dir.reaped();
    }
}

#[test]
fn a_picture_for_a_different_svg_height_is_not_the_answer() {
    let dir = Files::new();
    let shape = PointerShape::Default;
    let wrong = wire::PointerPicture {
        size: 24,
        width: 1,
        height: 1,
        hot: (0, 0),
        rgba: vec![0; 4],
    };
    let bytes = [
        hello(PAIR, b"v"),
        frame(wire::FRAME_POINTER, &wrong.payload(shape)),
        frame(wire::FRAME_DONE, &[]),
    ]
    .concat();
    let mut client = ready(
        dir.start(&bytes, "while read -r unused; do :; done")
            .start(None),
    );
    assert_eq!(
        client.pointer(shape, Pointer::Svg(b"x"), 16),
        Err(Failure::Malformed)
    );
    dir.reaped();
}

#[test]
fn a_glyph_explanation_must_name_a_requested_character() {
    use vtium_font_helper::made::Made;
    let dir = Files::new();
    let made = Made::encode_all([(&66, &Made::Scaled)]);
    let bytes = [
        hello(PAIR, b"v"),
        frame(wire::FRAME_MADE, &made),
        frame(wire::FRAME_DONE, &[]),
    ]
    .concat();
    let mut client = ready(
        dir.start(&bytes, "while read -r unused; do :; done")
            .start(None),
    );
    let mut ask = Glyphs::new(
        Cell {
            width: 8,
            height: 8,
        },
        vec![65],
    );
    ask.script = Script::Super;
    assert!(matches!(
        client.glyphs(&frit(), ask),
        Err(Failure::Malformed)
    ));
    dir.reaped();
}

#[test]
fn local_refusals_send_nothing_and_the_next_question_reaches_the_same_helper() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use vtium_settings::batch::{Batch, Entry};
    let dir = Files::new();
    let path = Path::new("/etc/hostname");
    let expected = wire::DescribeAsk { path: path.into() }.encode();
    // Record exactly one request before sending the answer. Even a stray
    // active batch before the valid question will change the first bytes.
    let after = format!(
        r#"dd bs=1 count={} of="$0.sent" 2>/dev/null || exit 1
printf '\023\000\000\000\001\000\000\000x'
while read -r unused; do :; done"#,
        expected.len()
    );
    let helper = dir.start(&hello(PAIR, b"v"), &after);
    let mut client = ready(helper.start(None));
    let invalid = Path::new(OsStr::from_bytes(b"/tmp/f\xff.ttf"));
    assert_eq!(
        client.describe(invalid),
        Err(Failure::NotSent(Invalid::PathUtf8))
    );
    assert_eq!(
        client.describe(Path::new("relative")),
        Err(Failure::NotSent(Invalid::RelativePath))
    );
    assert_eq!(
        client.describe(Path::new("/a\0b")),
        Err(Failure::NotSent(Invalid::PathNul))
    );
    let mut long = frit();
    long.name = "a".repeat(wire::NAME_BYTES_MAX + 1);
    assert_eq!(
        client.cell(&long, 8),
        Err(Failure::NotSent(Invalid::FritNameBytes(
            wire::NAME_BYTES_MAX
        )))
    );
    let mut large = frit();
    large.text = "a".repeat(vtium_font_helper::frit::FRIT_BYTES_MAX + 1);
    let empty = Batch::new(vec![]);
    assert_eq!(
        client.sources(&large, Some((0, &empty))),
        Err(Failure::NotSent(Invalid::FritTextBytes(
            vtium_font_helper::frit::FRIT_BYTES_MAX
        )))
    );
    let unreadable = Batch::new(vec![Entry::Path(invalid.into())]);
    assert_eq!(
        client.sources(&frit(), Some((0, &unreadable))),
        Err(Failure::NotSent(Invalid::PathUtf8))
    );
    let owner = rustix::process::geteuid().as_raw().saturating_add(1);
    assert_eq!(
        client.sources(&frit(), Some((owner, &empty))),
        Err(Failure::NotSent(Invalid::BatchOwner))
    );
    let image = vec![0; vtium_render::POINTER_SVG_BYTES_MAX + 1];
    assert_eq!(
        client.pointer(PointerShape::Text, Pointer::Svg(&image), 16),
        Err(Failure::NotSent(Invalid::SvgBytes(
            vtium_render::POINTER_SVG_BYTES_MAX
        )))
    );
    let glyphs = Glyphs::new(
        Cell {
            width: 8,
            height: 8,
        },
        vec![65; wire::FIRST_MAX + 1],
    );
    assert_eq!(
        client.glyphs(&frit(), glyphs).err(),
        Some(Failure::NotSent(Invalid::Codepoints(wire::FIRST_MAX)))
    );
    assert_eq!(client.describe(path), Ok(Described::NotAFont("x".into())));
    assert_eq!(std::fs::read(dir.0.join("helper.sent")).unwrap(), expected);
}

#[test]
fn a_sandbox_report_cannot_repeat_or_follow_an_answer() {
    let dir = Files::new();
    let report = frame(wire::FRAME_SANDBOX, &[0, 1, 1, 0]);
    let answer = frame(wire::FRAME_SOURCES, &[]);
    for first in [&report, &answer] {
        let bytes = [
            hello(PAIR, b"v"),
            first.clone(),
            report.clone(),
            answer.clone(),
        ]
        .concat();
        let mut client = ready(
            dir.start(&bytes, "while read -r unused; do :; done")
                .start(None),
        );
        if first == &answer {
            assert!(client.sources(&frit(), None).is_ok());
        }
        assert_eq!(client.sources(&frit(), None), Err(Failure::Malformed));
        dir.reaped();
        assert_eq!(
            client.describe(Path::new("relative")),
            Err(Failure::Finished)
        );
    }
}
