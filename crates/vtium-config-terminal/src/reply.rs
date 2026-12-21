//! The terminal's replies to vtium-config's queries, read from the bytes
//! the terminal sends.
//!
//! The parts here read one reply each: a string reply, DCS, OSC or APC,
//! once its end has come ([`string_end`], [`string_reply`],
//! [`capabilities`]), DA1's parameters ([`attributes`]) and XTWINOPS 14's
//! text area ([`text_area`]). The TUI's decoders in vtium-config-widgets,
//! which also tell keys from replies, call them. [`Reader`] reads replies
//! alone, for a probe or a batch of queries that drops whatever keys come
//! with them.
//!
//! An ESC inside a string or a control sequence cancels that sequence,
//! unless it begins ST (`ESC \`), which ends a control string in ECMA-48.
//! Reading starts again at that ESC, as a VT's parser does. So a reply
//! always comes out whole even when a key or a broken sequence comes
//! before it.
//!
//! References:
//! - ADR-1407 D6: the reading of replies moves into this crate, and gains
//!   DA1's parameters and XTGETTCAP's reply.
//! - ADR-1206 D2, the note of 2026-11-19: an ESC that does not begin ST
//!   cancels the sequence in progress.

/// A reply to one of vtium-config's queries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    /// XTVERSION's, `DCS > | TEXT ST`.
    Version(String),
    /// The OSC 50 query's, `OSC 50 ; NAME ST`: the font in use.
    Font(String),
    /// A kitty graphics reply, `APC G ... ; MESSAGE ST`: `true` for `OK`.
    Graphics(bool),
    /// XTWINOPS 14's, `CSI 4 ; HEIGHT ; WIDTH t`: the text area's width
    /// and height in pixels.
    TextArea((u32, u32)),
    /// DA1's, `CSI ? ... c`, which ends every batch of queries.
    Attributes,
}

/// Whether an XTVERSION text names vtium: it starts `vtium(`, as vtium
/// answers with `vtium(VERSION)`.
pub fn is_vtium(version: &str) -> bool {
    version.starts_with("vtium(")
}

/// The most bytes a string sequence (DCS, OSC, APC), or a control
/// sequence's parameters, holds before the reader drops it.
pub const STRING_MAX: usize = 4096;

/// How the string that starts at `body` ends.
pub enum StringEnd {
    /// At ST (`ESC \`) or, for OSC, BEL: the string's length and the end's.
    At(usize, usize),
    /// At an ESC, this far in, that does not begin ST.
    Cancelled(usize),
}

/// Where the string that starts at `body` ends, or `None` while it has not
/// ended, an ESC at the very end included, since it may begin ST. `bel`
/// says whether BEL ends it too, as it ends an OSC string.
pub fn string_end(body: &[u8], bel: bool) -> Option<StringEnd> {
    body.iter().enumerate().find_map(|(i, &b)| match b {
        0x07 if bel => Some(StringEnd::At(i, 1)),
        0x1b => match body.get(i.saturating_add(1)) {
            None => None,
            Some(b'\\') => Some(StringEnd::At(i, 2)),
            Some(_) => Some(StringEnd::Cancelled(i)),
        },
        _ => None,
    })
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The reply a whole DCS (`kind` `P`), OSC (`]`) or APC (`_`) string
/// holds, from its `content` between the introducer and the end: `None`
/// for a string that answers none of these queries.
pub fn string_reply(kind: u8, content: &[u8]) -> Option<Reply> {
    match kind {
        b'P' => content.strip_prefix(b">|").map(|t| Reply::Version(text(t))),
        b']' => content.strip_prefix(b"50;").map(|t| Reply::Font(text(t))),
        b'_' => content.strip_prefix(b"G").map(|g| {
            let message = g.iter().position(|&b| b == b';').map_or(&[][..], |i| {
                g.get(i.saturating_add(1)..).unwrap_or_default()
            });
            Reply::Graphics(message == b"OK")
        }),
        _ => None,
    }
}

/// The capabilities an XTGETTCAP reply says the terminal has, from the
/// `content` of its DCS string: `1+r` and the names it knows, each in hex
/// and with `=` and its value after it, separated by `;`. A reply of `0+r`
/// says the names after it are unknown, and gives none. `None` for a DCS
/// string that is no XTGETTCAP reply.
///
/// A terminal answers the names of one query in one reply, as xterm does,
/// or each in a reply of its own, as kitty does; both read the same.
pub fn capabilities(content: &[u8]) -> Option<Vec<String>> {
    let (known, names) = match content {
        [b'1', b'+', b'r', names @ ..] => (true, names),
        [b'0', b'+', b'r', ..] => (false, &[][..]),
        _ => return None,
    };
    if !known {
        return Some(Vec::new());
    }
    Some(
        names
            .split(|&b| b == b';')
            .filter_map(|item| {
                let name = item.split(|&b| b == b'=').next()?;
                unhex(name)
            })
            .collect(),
    )
}

/// The text that `hex` spells two hex digits a byte, or `None` when it is
/// empty, odd, holds anything but hex digits, or spells no UTF-8.
fn unhex(hex: &[u8]) -> Option<String> {
    if hex.is_empty() || !hex.len().is_multiple_of(2) {
        return None;
    }
    let digit = |b: u8| char::from(b).to_digit(16);
    let bytes = hex
        .chunks(2)
        .map(|pair| match pair {
            [high, low] => Some(u8::try_from(digit(*high)? * 16 + digit(*low)?).ok()?),
            _ => None,
        })
        .collect::<Option<Vec<u8>>>()?;
    String::from_utf8(bytes).ok()
}

/// DA1's parameters, from a control sequence's parameters `params` that
/// start with `?`: each number between the `;`. A parameter that is not a
/// number is left out. `None` for parameters that do not start with `?`.
pub fn attributes(params: &[u8]) -> Option<Vec<u16>> {
    let rest = params.strip_prefix(b"?")?;
    Some(
        rest.split(|&b| b == b';')
            .filter_map(|p| std::str::from_utf8(p).ok()?.parse().ok())
            .collect(),
    )
}

/// The width and height in XTWINOPS 14's reply, from its parameters
/// `4;HEIGHT;WIDTH`; `None` for any other report.
pub fn text_area(params: &[u8]) -> Option<(u32, u32)> {
    let text = std::str::from_utf8(params).ok()?;
    let mut parts = text.split(';');
    if parts.next()? != "4" {
        return None;
    }
    let side = |s: Option<&str>| {
        s.filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))?
            .parse::<u32>()
            .ok()
    };
    let height = side(parts.next())?;
    let width = side(parts.next())?;
    parts.next().is_none().then_some((width, height))
}

/// One reply [`Reader`] found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// A reply to one of the queries [`Reply`] names, but DA1.
    Reply(Reply),
    /// DA1's reply, with its parameters: the conformance level first, then
    /// the features, 22 among them for color.
    Attributes(Vec<u16>),
    /// A DEC private mode number and its reported status (DECRPM).
    Mode(u16, u8),
    /// An XTGETTCAP reply, with the names it says the terminal has.
    Capabilities(Vec<String>),
}

/// Reads replies out of the bytes a terminal sends, a read at a time, and
/// drops everything else: keys, and sequences that answer nothing asked.
/// A reply cut by a read waits for the rest.
#[derive(Debug, Default)]
pub struct Reader {
    held: Vec<u8>,
}

/// What the bytes at the front hold.
enum Front {
    /// So many bytes made this reply, or nothing.
    Took(usize, Option<Heard>),
    /// The bytes end before the sequence does.
    Short,
}

impl Reader {
    /// The replies in `bytes` after what was held, in the order they came.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Heard> {
        self.held.extend_from_slice(bytes);
        let mut heard = Vec::new();
        loop {
            match front(&self.held) {
                Front::Took(n, reply) => {
                    self.held.drain(..n.clamp(1, self.held.len()));
                    heard.extend(reply);
                }
                // a sequence that never ends is dropped, so the reader
                // holds at most a string's worth of bytes
                Front::Short if self.held.len() > STRING_MAX.saturating_add(2) => {
                    self.held.clear();
                }
                Front::Short => return heard,
            }
            if self.held.is_empty() {
                return heard;
            }
        }
    }
}

/// The reply at the front of `bytes`, or how far to skip.
fn front(bytes: &[u8]) -> Front {
    match bytes {
        [] => Front::Short,
        [0x1b] => Front::Short,
        [0x1b, kind, body @ ..] => match kind {
            b'[' => csi(body),
            b'P' | b']' | b'_' => match string_end(body, *kind == b']') {
                None => Front::Short,
                // the ESC begins what follows
                Some(StringEnd::Cancelled(i)) => Front::Took(i.saturating_add(2), None),
                Some(StringEnd::At(end, end_len)) => {
                    let content = body.get(..end).unwrap_or_default();
                    let reply = match capabilities(content).filter(|_| *kind == b'P') {
                        Some(names) => Some(Heard::Capabilities(names)),
                        None => string_reply(*kind, content).map(Heard::Reply),
                    };
                    Front::Took(end.saturating_add(end_len).saturating_add(2), reply)
                }
            },
            // another escape sequence, or the Esc key, which begins
            // nothing this reader reads: the ESC alone is dropped
            _ => Front::Took(1, None),
        },
        // a key, or text
        _ => Front::Took(1, None),
    }
}

/// A private mode report, CSI ? MODE ; STATUS $ y, with the final y
/// already consumed. Keep the status as reported, including unknown (0).
fn mode_report(params: &[u8]) -> Option<Heard> {
    let [b'?', mode @ .., b';', status @ b'0'..=b'4', b'$'] = params else {
        return None;
    };
    if !mode.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let number = std::str::from_utf8(mode).ok()?.parse().ok()?;
    Some(Heard::Mode(number, status.checked_sub(b'0')?))
}

/// A control sequence after `ESC [`: parameters, intermediates, then a
/// final byte from `@` to `~`. An ESC before the final byte cancels the
/// sequence, and any other C0 control there is dropped while the sequence
/// goes on.
fn csi(body: &[u8]) -> Front {
    let Some(end) = body
        .iter()
        .position(|&b| b == 0x1b || (0x40..=0x7e).contains(&b))
    else {
        return Front::Short;
    };
    if body.get(end) == Some(&0x1b) {
        return Front::Took(end.saturating_add(2), None);
    }
    let params: Vec<u8> = body
        .get(..end)
        .unwrap_or_default()
        .iter()
        .copied()
        .filter(|&b| b >= 0x20)
        .collect();
    let whole = end.saturating_add(3);
    let reply = match body.get(end) {
        Some(b'y') => mode_report(&params),
        Some(b'c') => attributes(&params).map(Heard::Attributes),
        Some(b't') => text_area(&params).map(|wh| Heard::Reply(Reply::TextArea(wh))),
        _ => None,
    };
    Front::Took(whole, reply)
}

#[cfg(test)]
#[expect(clippy::indexing_slicing, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    fn read(bytes: &[u8]) -> Vec<Heard> {
        Reader::default().feed(bytes)
    }

    #[test]
    fn each_reply_reads_and_keys_between_them_are_dropped() {
        assert_eq!(
            read(b"ls\x1bP>|vtium(0.1.0)\x1b\\\r\x1b]50;tiny\x07x\x1b_Gi=31;OK\x1b\\\x1b[4;480;640t\x1b[A\x1b[?62;22;4c"),
            [
                Heard::Reply(Reply::Version("vtium(0.1.0)".into())),
                Heard::Reply(Reply::Font("tiny".into())),
                Heard::Reply(Reply::Graphics(true)),
                Heard::Reply(Reply::TextArea((640, 480))),
                Heard::Attributes(vec![62, 22, 4]),
            ]
        );
    }

    #[test]
    fn a_reply_cut_by_a_read_comes_out_whole_once_the_rest_arrives() {
        let whole = b"\x1bP>|xterm(390)\x1b\\\x1b[?64;22c";
        for cut in 1..whole.len() {
            let mut reader = Reader::default();
            let mut heard = reader.feed(&whole[..cut]);
            heard.extend(reader.feed(&whole[cut..]));
            assert_eq!(
                heard,
                [
                    Heard::Reply(Reply::Version("xterm(390)".into())),
                    Heard::Attributes(vec![64, 22]),
                ],
                "cut at {cut}"
            );
        }
    }

    // an ESC that does not begin ST cancels the string or the control
    // sequence, and reading starts again at it
    #[test]
    fn an_esc_inside_a_sequence_cancels_it_and_begins_the_next() {
        assert_eq!(
            read(b"\x1bP>|half\x1b[?1;2c"),
            [Heard::Attributes(vec![1, 2])]
        );
        assert_eq!(read(b"\x1b[12\x1b[?6c"), [Heard::Attributes(vec![6])]);
        // a C0 control inside a control sequence is dropped from it
        assert_eq!(read(b"\x1b[?62;\r22c"), [Heard::Attributes(vec![62, 22])]);
    }

    #[test]
    fn a_sequence_that_never_ends_is_dropped_past_its_bound() {
        let mut reader = Reader::default();
        let mut open = b"\x1bP".to_vec();
        open.extend(std::iter::repeat_n(b'a', STRING_MAX + 8));
        assert_eq!(reader.feed(&open), []);
        assert_eq!(reader.feed(b"\x1b[?1c"), [Heard::Attributes(vec![1])]);
    }

    // xterm answers the names of one query in one reply, kitty each in
    // its own; an unknown name is answered 0+r
    #[test]
    fn xtgettcap_replies_name_the_capabilities_the_terminal_has() {
        assert_eq!(
            read(b"\x1bP1+r536d756c78=1b5b343a25703125646d;536574756c63=78\x1b\\"),
            [Heard::Capabilities(vec!["Smulx".into(), "Setulc".into()])]
        );
        assert_eq!(
            read(b"\x1bP1+r536d756c78=31\x1b\\\x1bP0+r536574756c63\x1b\\"),
            [
                Heard::Capabilities(vec!["Smulx".into()]),
                Heard::Capabilities(vec![]),
            ]
        );
        // a name that is not hex is left out
        assert_eq!(
            capabilities(b"1+r5x;536d756c78"),
            Some(vec!["Smulx".into()])
        );
        assert_eq!(capabilities(b">|xterm"), None);
    }

    #[test]
    fn da1_parameters_start_with_a_question_mark() {
        assert_eq!(attributes(b"?62;22;4"), Some(vec![62, 22, 4]));
        assert_eq!(attributes(b"?1;x;2"), Some(vec![1, 2]));
        assert_eq!(attributes(b"62;22"), None);
    }

    #[test]
    fn vtium_is_named_by_its_xtversion_text() {
        assert!(is_vtium("vtium(0.1.0)"));
        assert!(!is_vtium("xterm(390)"));
        assert!(!is_vtium("vtiumish"));
    }
}
