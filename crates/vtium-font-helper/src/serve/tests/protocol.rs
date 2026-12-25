//! A sample of every request and reply through the production encoders.
//! Each line holds one name and its bytes in hex. A description travels
//! on the wire and also lives in a cache, so a layout change reaches both
//! files. Recognition alone can change just the description revision.
//!
//! References:
//! - ADR-1210 D1 and D5: the protocol and the description revision.

use super::*;
use crate::describe::{Description, describe};
use crate::needs::{Differ, Differs};
use std::fmt::Write as _;
use vtium_font::set::{PixelFormat, SetBuilder, StrikeBuilder};

fn record(table: &mut String, name: &str, bytes: &[u8]) {
    write!(table, "{name} ").unwrap();
    for b in bytes {
        write!(table, "{b:02x}").unwrap();
    }
    table.push('\n');
}

fn requests(table: &mut String) {
    let set = frit("source=builtin:unscii-8\n");
    let mut ask = request(ASK, set.clone(), &['A', '中']);
    ask.band = Band { above: 1, below: 2 };
    ask.style.bold = true;
    ask.script = Script::Sub;
    ask.cluster_width = ClusterWidth::Single;
    ask.clusters = vec![vec![0x61, 0x301]];
    let mut fill = request(FILL, set.clone(), &['W']);
    fill.held = vec![(0x41, 0x5a)];
    fill.console = Some(ConsoleFont {
        width: 8,
        height: 2,
        charcount: 2,
        data: vec![1, 2, 3, 4],
        unimap: vec![UniPair {
            unicode: 0x41,
            fontpos: 1,
        }],
    });
    let mut parts = request(ASK_PARTS, set.clone(), &['B']);
    parts.style.italic = true;
    parts.doubled = Some(Doubled::Height);
    let mut made = request(ASK_MADE, set.clone(), &['2']);
    made.script = Script::Super;
    let mut coverage = sources_query(set.clone());
    coverage.kind = COVERAGE;
    coverage.codepoints = vec![0x41];
    for (name, r) in [
        ("ask", ask),
        ("fill", fill),
        ("stop", request(STOP, set.clone(), &[])),
        ("cell", query_at(set.clone(), 13)),
        ("sources", sources_query(set)),
        ("parts", parts),
        ("made", made),
        ("coverage", coverage),
    ] {
        let bytes = r.encode();
        assert_eq!(ServeRequest::read(&mut &bytes[..]), Ok(Some(r)));
        record(table, name, &bytes);
    }
    let mut pointer = PointerAsk {
        file: PointerFile::Svg,
        shape: PointerShape::Text,
        size: None,
        heights: vec![16, 24],
        bytes: b"svg".to_vec(),
    };
    record(table, "svg", &pointer.encode());
    pointer.file = PointerFile::Xcursor;
    pointer.heights.clear();
    pointer.size = Some(32);
    record(table, "xcursor", &pointer.encode());
    let active = ActiveAsk {
        owner: 1000,
        paths: vec!["/a".into(), "/b/c".into()],
    };
    record(table, "active", &active.encode());
    record(
        table,
        "describe",
        &DescribeAsk {
            path: "/t.ttf".into(),
        }
        .encode(),
    );
    record(table, "leave-out", &leave_out_request(5));
    record(table, "reading", &reading_request());
}

fn description() -> Description {
    let mut font = ttf::test_mono();
    font.cmap.extend((0xe0b0..=0xe0b3).map(|c| (c, 2)));
    describe(&font.build_with_version("Version 2.5"), "t.ttf").unwrap()
}

fn glyphs() -> Vec<u8> {
    let mut strike = StrikeBuilder::new(PixelFormat::Bits, CELL, Style::default());
    let glyph = strike.glyph(Width::Narrow, vec![0x42; 16]);
    strike.map('B', glyph);
    strike.cluster(&['B', '\u{301}'], glyph);
    SetBuilder::new("t").strike(strike).write().unwrap()
}

fn sources() -> String {
    let mut lines = vec![
        DrawsNothing {
            why: "empty".into(),
            read: None,
        }
        .line_text(),
    ];
    for missing in [true, false] {
        lines.push(
            LeftOut {
                missing,
                line: 3,
                spelling: "f".into(),
                why: "x".into(),
            }
            .line_text(),
        );
    }
    for what in [
        Differ::Lacks(65),
        Differ::Older("2".into()),
        Differ::OtherHash("ab".into()),
    ] {
        lines.push(
            Differs {
                line: 4,
                spelling: "g".into(),
                what,
            }
            .line_text(),
        );
    }
    lines.join("\n")
}

fn replies(table: &mut String) {
    let band = Band { above: 2, below: 1 };
    let glyphs = glyph_payload(band, &glyphs());
    let made = [
        (65, Made::Outline),
        (66, Made::Color),
        (
            67,
            Made::Multiple {
                normal: 3,
                small: 2,
            },
        ),
        (
            68,
            Made::Height {
                height: 8,
                multiple: 2,
            },
        ),
        (
            69,
            Made::Named {
                spelling: "f".into(),
                height: 12,
                multiple: 1,
            },
        ),
        (70, Made::Scaled),
    ];
    let picture = PointerPicture {
        size: 16,
        width: 2,
        height: 1,
        hot: (1, 0),
        rgba: vec![0, 0, 0, 0, 255, 0, 0, 255],
    };
    let report = Sandboxed {
        parts: SANDBOX_SOCKETS | SANDBOX_FALLBACK,
        seccomp: None,
        domain: Some(NoDomain::Off),
    };
    for (kind, payload) in [
        (FRAME_GLYPHS, glyphs.clone()),
        (FRAME_DONE, vec![]),
        (FRAME_FILL, glyphs),
        (FRAME_FILLED, spaced_payload(CELL, band)),
        (FRAME_OWN_CELL, cell_payload(CELL)),
        (FRAME_STOPPED, spaced_payload(CELL, band)),
        (FRAME_OUTLINE_CELL, cell_payload(CELL)),
        (FRAME_SOURCES, sources().into_bytes()),
        (
            FRAME_MADE,
            Made::encode_all(made.iter().map(|(c, m)| (c, m))),
        ),
        (FRAME_SANDBOX, report.word().to_le_bytes().to_vec()),
        (
            FRAME_COVERAGE,
            coverage_payload(&[65, 66], &[66], &[], &Gate::Open),
        ),
        (FRAME_POINTER, picture.payload(PointerShape::Text)),
        (FRAME_DESCRIPTION, description().encode()),
        (FRAME_READING, 2u32.to_le_bytes().to_vec()),
        (FRAME_READ, vec![]),
    ] {
        let mut frame = Vec::new();
        write_frame(&mut frame, kind, &payload).unwrap();
        record(table, &format!("reply-{kind}"), &frame);
    }
    for kind in [
        FRAME_FAILED,
        FRAME_NO_OWN_CELL,
        FRAME_WARNING,
        FRAME_DRAWS_NOTHING,
        FRAME_NO_DESCRIPTION,
        FRAME_NO_TEXT_FONT,
    ] {
        let mut frame = Vec::new();
        reason(&mut frame, kind, "why").unwrap();
        record(table, &format!("reply-{kind}"), &frame);
    }
    let mut frame = Vec::new();
    svg_ask(PointerShape::Text, vec![16])
        .answer(&mut frame)
        .unwrap();
    assert_eq!(raw_frames(&frame)[0].0, FRAME_NO_POINTER);
    record(table, "no-pointer", &frame);
}

#[test]
fn the_protocol_number_covers_every_request_and_reply() {
    let mut table = format!("protocol {PROTOCOL}\n");
    requests(&mut table);
    replies(&mut table);
    assert_eq!(table, include_str!("protocol.hex"));
}

#[test]
fn the_revision_covers_descriptions_and_refusals() {
    let mut table = format!("revision {DESCRIPTION_REVISION}\n");
    record(&mut table, "outline", &description().encode());
    let bitmap = describe(b"0041:00000000000000000000000000000000\n", "MyFont.hex").unwrap();
    record(&mut table, "bitmap", &bitmap.encode());
    let why = describe(b"hello", "notes.txt").unwrap_err();
    record(&mut table, "refused", why.as_bytes());
    assert_eq!(table, include_str!("descriptions.hex"));
}

// Both numbers started at 1. Use distinct words here so exchanging
// them fails even while the released numbers happen to agree.
#[test]
fn the_greeting_puts_the_protocol_before_the_description_revision() {
    let mut bytes = Vec::new();
    wire::greet(&mut bytes, 0x04030201, 0x08070605).unwrap();
    assert_eq!(&bytes[8..16], &[1, 2, 3, 4, 5, 6, 7, 8]);
}
