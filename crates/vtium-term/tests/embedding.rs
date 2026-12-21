//! The host keeps the suffix of each input buffer and drains the output
//! in pieces, including a pause at the last byte of a buffer.

use vtium_term::{InputStop, REPLIES_PENDING_MAX, Terminal};

#[test]
fn a_completed_update_can_end_on_the_last_byte() {
    let mut t = Terminal::new(10, 4, 0);
    t.set_sync_enabled(true);
    let stream = b"\x1b[?2026hHi\x1b[?2026l";
    let first = t.input_step(stream);
    assert_eq!(first.consumed, stream.len());
    assert_eq!(first.stop, InputStop::SyncEnd);
    assert_eq!(t.input_blocked(), None);
    assert_eq!(t.input_step(b"").stop, InputStop::Complete);
    let next = t.input_step(&[stream.as_slice(), b"after"].concat());
    assert_eq!(next, first);
    assert_eq!(t.screen().cursor(), (4, 0));
}

#[test]
fn the_host_can_service_each_request_before_the_next_byte() {
    let mut t = Terminal::new(10, 4, 0);
    t.set_window_ops(true);
    t.set_font_ops(true);
    t.set_display_ops(true);
    let events: &[(&[u8], InputStop)] = &[
        (b"\x1b[8;3;5t", InputStop::Grid),
        (b"\x1b]50;other\x07", InputStop::Font),
        (b"\x1b]50;trial:look:eA==\x07", InputStop::LookTrial),
        (b"\x1b]setBackground\x07", InputStop::Display),
        (b"end", InputStop::Complete),
    ];
    let mut rest: &[u8] = &events
        .iter()
        .flat_map(|(s, _)| s.iter().copied())
        .collect::<Vec<_>>();
    for &(bytes, stop) in events {
        let step = t.input_step(rest);
        assert_eq!((step.consumed, step.stop), (bytes.len(), stop));
        rest = &rest[step.consumed..];
    }
    assert!(t.take_grid_request().is_some());
    assert_eq!(t.take_font_request().as_deref(), Some("other"));
    assert_eq!(t.take_look_trial().as_deref(), Some("x"));
    assert!(t.take_display_request().is_some());
}

#[test]
fn a_full_queue_at_the_end_and_short_reads_preserve_order() {
    let mut t = Terminal::new(10, 4, 0);
    let queries = b"\x1b[5n".repeat(REPLIES_PENDING_MAX / 4);
    let step = t.input_step(&queries);
    assert_eq!(step.consumed, queries.len());
    assert_eq!(step.stop, InputStop::RepliesFull);
    assert_eq!(t.input_blocked(), Some(InputStop::RepliesFull));
    let blocked = t.input_step(b"!");
    assert_eq!(
        (blocked.consumed, blocked.stop),
        (0, InputStop::RepliesFull)
    );
    assert!(t.drain_replies(0).is_empty());
    let expected = b"\x1b[0n".repeat(REPLIES_PENDING_MAX / 4);
    assert_eq!(t.replies(), expected);
    assert_eq!(t.drain_replies(1), [27]);
    assert_eq!(t.input_blocked(), None);
    assert_eq!(t.input(b"!\x1b[6n"), 5);
    let mut got = Vec::new();
    while !t.replies().is_empty() {
        got.extend(t.drain_replies(3));
    }
    assert_eq!(got, [&expected[1..], b"\x1b[1;2R"].concat());
}

#[test]
fn a_held_queue_can_be_full_with_no_readable_bytes() {
    let mut t = Terminal::new(10, 4, 0);
    t.hold_replies();
    let step = t.input_step(&b"\x1b[18t".repeat(2000));
    assert_eq!(step.stop, InputStop::RepliesFull);
    assert!(t.drain_replies(8).is_empty());
    assert_eq!(t.input_blocked(), Some(InputStop::RepliesFull));
    t.paste(b"xyz");
    assert_eq!(t.drain_replies(2), b"xy");
    t.resize(7, 3);
    t.release_replies();
    assert_eq!(t.input_blocked(), None);
    assert_eq!(t.drain_replies(11), b"z\x1b[8;3;7t\x1b[");
    assert_eq!(
        t.take_replies(),
        b"\x1b[8;3;7t".repeat(step.consumed / 5)[10..]
    );
}

#[test]
fn partial_drains_interleave_with_more_output_and_reset() {
    let mut t = Terminal::new(10, 4, 0);
    t.paste(b"0123456789");
    for i in 0..100 {
        assert_eq!(t.drain_replies(1), [b'0' + i % 10]);
        t.paste(&[b'0' + i % 10]);
    }
    assert_eq!(t.replies(), b"0123456789");
    assert_eq!(t.drain_replies(2), b"01");
    t.reset();
    assert!(t.replies().is_empty());
    t.paste(b"q");
    assert_eq!(t.take_replies(), b"q");
}
