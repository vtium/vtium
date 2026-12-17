//! OSC 50 (ADR-1200 D5): a program asks for a font set by name, which the
//! host takes with `Terminal::take_font_request`, or asks which set is in
//! use. Both are ignored until the host turns font operations on.

use vtium_term::{FontRequest, FontTrial, Terminal};

/// A terminal whose host takes OSC 50 and draws `unifont`.
fn on() -> Terminal {
    let mut t = Terminal::new(10, 5, 10);
    t.set_font_ops(true);
    assert!(t.set_font_name("unifont"));
    t
}

/// Feeds `bytes` whole, as the host does after each return.
fn feed(t: &mut Terminal, mut bytes: &[u8]) {
    while !bytes.is_empty() {
        bytes = &bytes[t.input(bytes)..];
    }
}

#[test]
fn a_set_asked_for_waits_for_the_host() {
    let mut t = on();
    t.input(b"\x1b]50;ter-v16n\x1b\\");
    assert_eq!(t.take_font_request().as_deref(), Some("ter-v16n"));
    assert_eq!(t.take_font_request(), None, "taken once");
    // A later request replaces an earlier one, and BEL ends it too.
    feed(&mut t, b"\x1b]50;Lat2-Terminus16\x07\x1b]50;unscii-8\x07");
    assert_eq!(t.take_font_request().as_deref(), Some("unscii-8"));
    assert_eq!(t.take_replies(), b"", "a set asked for gets no reply");
}

// vtium-config's Try live names its font set in three forms of its own:
// `trial:SIZE:NAME` starts a trial, `keep:NAME` keeps it and `back:NAME`
// puts the font back. A plain request carries no trial, and a form whose
// size or name a request cannot take is ignored as any other Pt is.
//
// References:
// - ADR-1201 D4, its note of 2026-11-28: the forms of the live trial's request.
#[test]
fn try_live_s_forms_carry_the_trial_with_the_font() {
    let mut t = on();
    let asked = |t: &mut Terminal, bytes: &[u8]| {
        feed(t, bytes);
        t.take_font_switch()
    };
    let request = |name: &str, trial| {
        Some(FontRequest {
            name: name.to_owned(),
            trial,
        })
    };
    let start = |points| Some(FontTrial::Start { points });
    assert_eq!(
        asked(&mut t, b"\x1b]50;trial:11:cullet-mono\x1b\\"),
        request("cullet-mono", start(Some(11)))
    );
    assert_eq!(
        asked(&mut t, b"\x1b]50;trial::JetBrains Mono\x1b\\"),
        request("JetBrains Mono", start(None))
    );
    assert_eq!(
        asked(&mut t, b"\x1b]50;trial:0:/usr/share/fonts/a.ttf\x07"),
        request("/usr/share/fonts/a.ttf", start(Some(0)))
    );
    assert_eq!(
        asked(&mut t, b"\x1b]50;keep:cullet-mono\x1b\\"),
        request("cullet-mono", Some(FontTrial::Keep))
    );
    assert_eq!(
        asked(&mut t, b"\x1b]50;back:cullet-mono\x1b\\"),
        request("cullet-mono", Some(FontTrial::Back))
    );
    assert_eq!(
        asked(&mut t, b"\x1b]50;cullet-mono\x1b\\"),
        request("cullet-mono", None)
    );
    // the plain take gives the name alone
    feed(&mut t, b"\x1b]50;trial:9:unifont\x1b\\");
    assert_eq!(t.take_font_request().as_deref(), Some("unifont"));
    for ignored in [
        &b"\x1b]50;trial:11\x1b\\"[..],
        b"\x1b]50;trial:12345:unifont\x1b\\",
        b"\x1b]50;trial:1x:unifont\x1b\\",
        b"\x1b]50;trial:11:\x1b\\",
        b"\x1b]50;keep:\x1b\\",
        b"\x1b]50;back:a;b\x1b\\",
    ] {
        assert_eq!(asked(&mut t, ignored), None, "{ignored:?}");
    }
    assert_eq!(t.take_replies(), b"", "a request gets no reply");
}

#[test]
fn the_query_names_the_hosts_set_ended_as_it_was_asked() {
    let mut t = on();
    t.input(b"\x1b]50;?\x1b\\");
    assert_eq!(t.take_replies(), b"\x1b]50;unifont\x1b\\");
    t.input(b"\x1b]50;?\x07");
    assert_eq!(t.take_replies(), b"\x1b]50;unifont\x07");
    // A request changes the answer only once the host switches.
    feed(&mut t, b"\x1b]50;other\x07\x1b]50;?\x07");
    assert_eq!(t.take_replies(), b"\x1b]50;unifont\x07");
    assert!(t.set_font_name("other"));
    t.input(b"\x1b]50;?\x07");
    assert_eq!(t.take_replies(), b"\x1b]50;other\x07");
}

// `trial:?` says whether vtium-config's live trial runs, as the host says
// it: none until the host starts one, then its size and its font, and
// none again once the host ends it. A request of the trial's form alone
// changes nothing, since only the host starts a trial. The host cannot
// report a name the font query would refuse.
//
// References:
// - ADR-1201 D4, its note of 2026-11-28: the forms of the live trial's request.
#[test]
fn trial_query_reports_the_trial_the_host_says_runs() {
    let mut t = on();
    t.input(b"\x1b]50;trial:?\x1b\\");
    assert_eq!(t.take_replies(), b"\x1b]50;trial:\x1b\\");
    feed(&mut t, b"\x1b]50;trial:11:unifont\x07\x1b]50;trial:?\x07");
    assert_eq!(
        t.take_replies(),
        b"\x1b]50;trial:\x07",
        "the host starts it"
    );
    assert!(t.take_font_switch().is_some());
    assert!(t.set_font_trial("unifont", Some(11)));
    t.input(b"\x1b]50;trial:?\x07");
    assert_eq!(t.take_replies(), b"\x1b]50;trial:11:unifont\x07");
    assert!(t.set_font_trial("/usr/share/fonts/a.ttf", None));
    t.input(b"\x1b]50;trial:?\x07");
    assert_eq!(
        t.take_replies(),
        b"\x1b]50;trial::/usr/share/fonts/a.ttf\x07"
    );
    assert!(!t.set_font_trial("a;b", Some(0)));
    assert!(!t.set_font_trial("trial:?", Some(0)));
    t.input(b"\x1b]50;trial:?\x07");
    assert_eq!(
        t.take_replies(),
        b"\x1b]50;trial::/usr/share/fonts/a.ttf\x07"
    );
    t.clear_font_trial();
    t.input(b"\x1b]50;trial:?\x07");
    assert_eq!(t.take_replies(), b"\x1b]50;trial:\x07");
    assert_eq!(t.take_font_switch(), None, "the query asks for no font");
    assert!(!t.font_requested());
    // ignored while font operations are off, as every OSC 50 is, until
    // the host says how a trial of a look went, since `allow-font-ops`
    // stops no such trial; vtium-config's Try live reads the silence as a
    // terminal that takes no font operations
    t.set_font_ops(false);
    t.input(b"\x1b]50;trial:?\x07");
    assert_eq!(t.take_replies(), b"", "no trial of a look yet");
    t.input(b"\x1b]50;?\x07");
    assert_eq!(t.take_replies(), b"");
    assert!(t.set_trial_outcome(vtium_term::TrialOutcome::Running, "warm"));
    t.input(b"\x1b]50;trial:?\x07");
    assert_eq!(t.take_replies(), b"\x1b]50;trial:running:warm\x07");
    t.clear_font_trial();
    t.input(b"\x1b]50;trial:?\x07");
    assert_eq!(t.take_replies(), b"", "the host said no trial runs");
    t.set_font_ops(true);
    t.input(b"\x1b]50;trial:?\x07");
    assert_eq!(t.take_replies(), b"\x1b]50;trial:\x07", "and on again");
}

// The trial of a look, `trial:look:` and the look's vtium.conf text in
// base64, waits for the host whether font operations are on or off: the
// input call returns after it, as after any request the host takes before
// the next byte.
//
// References:
// - The UI spec's rules on every screen, rules 4 and 5: Use asks for one trial through the terminal, and allow-font-ops stops no trial.
#[test]
fn a_look_s_trial_waits_for_the_host_with_font_operations_off() {
    let mut t = Terminal::new(10, 5, 10);
    t.set_font_ops(false);
    // "[look warm]\npalette = nord\n"
    let request = b"\x1b]50;trial:look:W2xvb2sgd2FybV0KcGFsZXR0ZSA9IG5vcmQK\x07after";
    let taken = t.input(request);
    assert_eq!(
        taken,
        request.len() - b"after".len(),
        "the input call returns"
    );
    assert!(t.font_requested(), "the request waits");
    assert_eq!(
        t.take_look_trial().as_deref(),
        Some("[look warm]\npalette = nord\n")
    );
    assert_eq!(t.take_look_trial(), None, "taken once");
    assert_eq!(t.take_font_switch(), None, "no font is asked for");
    assert_eq!(t.take_replies(), b"", "the request gets no reply");
}

// A look's text that is not base64, whose bytes are not UTF-8, or that is
// longer than LOOK_TRIAL_MAX is ignored, and the input goes on; text at the
// bound waits for the host.
#[test]
fn a_look_s_trial_the_terminal_cannot_read_is_ignored() {
    use vtium_term::LOOK_TRIAL_MAX;
    let encode = |bytes: &[u8]| {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b = [
                chunk[0],
                chunk.get(1).copied().unwrap_or(0),
                chunk.get(2).copied().unwrap_or(0),
            ];
            let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(char::from(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize]));
                } else {
                    out.push('=');
                }
            }
        }
        out
    };
    let mut t = Terminal::new(10, 5, 10);
    for text in [
        "not base64!".to_owned(),
        encode(b"\xff\xfe[look warm]\n"),
        encode("#".repeat(LOOK_TRIAL_MAX + 1).as_bytes()),
    ] {
        let request = format!("\x1b]50;trial:look:{text}\x07after");
        assert_eq!(t.input(request.as_bytes()), request.len(), "{text:.20}");
        assert_eq!(t.take_look_trial(), None, "{text:.20}");
    }
    let at_bound = "#".repeat(LOOK_TRIAL_MAX);
    feed(
        &mut t,
        format!("\x1b]50;trial:look:{}\x07", encode(at_bound.as_bytes())).as_bytes(),
    );
    assert_eq!(t.take_look_trial(), Some(at_bound));
}

// `trial:?` reports the outcome of the last trial of a look, as the host
// says it, until the host says another: the outcome's word and the look's
// name, or an empty name where the request named none the host could read.
// No look's name can end the reply early.
//
// References:
// - The UI spec's rules on every screen, rule 5: `trial:?` answers with the last trial's outcome and the name it tried, until the next trial starts.
#[test]
fn trial_query_reports_the_outcome_of_a_look_s_trial() {
    use vtium_term::TrialOutcome;
    let mut t = Terminal::new(10, 5, 10);
    for (outcome, reply) in [
        (
            TrialOutcome::Running,
            &b"\x1b]50;trial:running:warm\x07"[..],
        ),
        (TrialOutcome::Kept, b"\x1b]50;trial:kept:warm\x07"),
        (TrialOutcome::Reverted, b"\x1b]50;trial:reverted:warm\x07"),
        (TrialOutcome::TimedOut, b"\x1b]50;trial:timed-out:warm\x07"),
        (TrialOutcome::Inactive, b"\x1b]50;trial:inactive:warm\x07"),
        (TrialOutcome::Busy, b"\x1b]50;trial:busy:warm\x07"),
    ] {
        assert!(t.set_trial_outcome(outcome, "warm"));
        t.input(b"\x1b]50;trial:?\x07");
        assert_eq!(t.take_replies(), reply, "{outcome:?}");
    }
    assert!(t.set_trial_outcome(TrialOutcome::Invalid, ""));
    t.input(b"\x1b]50;trial:?\x1b\\");
    assert_eq!(t.take_replies(), b"\x1b]50;trial:invalid:\x1b\\");
    assert!(!t.set_trial_outcome(TrialOutcome::Kept, "a\x07b"));
    assert!(!t.set_trial_outcome(TrialOutcome::Kept, "two words"));
    t.input(b"\x1b]50;trial:?\x07");
    assert_eq!(
        t.take_replies(),
        b"\x1b]50;trial:invalid:\x07",
        "kept as it was"
    );
}

// A Pt that names no font set, no outline family and no font file is
// ignored: an X font name, xterm's font menu, a name starting with `.`, a
// family's name with a character the rule leaves out or a space at either
// end, and a name over 128 bytes, the longest a family's name may be.
#[test]
fn what_names_no_set_family_or_file_is_ignored() {
    let mut t = on();
    let long = format!("\x1b]50;{}\x07", "a".repeat(129));
    let long_family = format!("\x1b]50;Mono {}\x07", "a".repeat(124));
    for seq in [
        b"\x1b]50;-misc-fixed-medium-r-normal--13-*\x07".as_slice(),
        b"\x1b]50;#+1\x07",
        b"\x1b]50;#\x07",
        b"\x1b]50;.hidden\x07",
        b"\x1b]50;\x07",
        b"\x1b]50; Mono\x07",
        b"\x1b]50;Mono \x07",
        b"\x1b]50;Mono;Sans\x07",
        b"\x1b]50;Mono#1\x07",
        b"\x1b]50;Mono=1\x07",
        b"\x1b]50;Mono\x7f Sans\x07",
        "\x1b]50;Mono \u{202e}Sans\x07".as_bytes(),
        "\x1b]50;Mono\u{a0}Sans\x07".as_bytes(),
        long.as_bytes(),
        long_family.as_bytes(),
    ] {
        t.input(seq);
        assert_eq!(
            t.take_font_request(),
            None,
            "{:?}",
            String::from_utf8_lossy(seq)
        );
        assert_eq!(t.take_replies(), b"");
    }
    let longest = format!("\x1b]50;{}\x07", "a".repeat(64));
    t.input(longest.as_bytes());
    assert_eq!(t.take_font_request(), Some("a".repeat(64)));
}

// An outline font family's name, which may hold spaces, waits for the
// host, as a font set's name does. The host switches back to the family
// that its configuration gives the head, and the query reports it by this
// name.
//
// References:
// - ADR-1200 D5: the query reports a frit made from a family by the
//   family's name, and every name the query reports is one a switch takes.
#[test]
fn a_familys_name_waits_for_the_host() {
    let mut t = on();
    let longest = format!("Mono {}", "a".repeat(123));
    for family in [
        "DejaVu Sans Mono",
        "Noto Sans CJK JP",
        "M+ 1m",
        "Gentium Book Plus",
        "Bitstream Vera Sans Mono",
        "Sarasa Mono SC 等距更纱黑体",
        longest.as_str(),
    ] {
        feed(&mut t, format!("\x1b]50;{family}\x07").as_bytes());
        assert_eq!(t.take_font_request().as_deref(), Some(family));
        assert_eq!(t.take_replies(), b"", "a family asked for gets no reply");
    }
}

// Once the host switches to an outline family, the query reports the
// family's name, which a switch takes back. The host names only a name
// that OSC 50 takes as a family's.
//
// References:
// - ADR-1200 D5: the query reports a frit made from a family by the
//   family's name.
#[test]
fn the_query_names_the_family_the_host_switched_to() {
    let mut t = on();
    let family = "DejaVu Sans Mono";
    assert!(t.set_font_name(family));
    t.input(b"\x1b]50;?\x07");
    assert_eq!(t.take_replies(), format!("\x1b]50;{family}\x07").as_bytes());
    let long = format!("Mono {}", "a".repeat(124));
    for bad in [
        " Mono",
        "Mono ",
        "Mono;Sans",
        "Mono#1",
        "Mono\u{202e}Sans",
        "Mono\x1b\\",
        long.as_str(),
    ] {
        assert!(!t.set_font_name(bad), "{bad:?}");
    }
    assert!(t.set_font_name(&long[..128]), "128 bytes");
    assert!(t.set_font_name(family));
    t.input(b"\x1b]50;?\x1b\\");
    assert_eq!(
        t.take_replies(),
        format!("\x1b]50;{family}\x1b\\").as_bytes(),
        "the name before each refusal"
    );
}

// A Pt that holds `/` is a font file's path, which waits for the host to
// check it. A relative path waits too, so that the host can log why it
// refuses one. The longest path is 4095 bytes, the longest the kernel
// opens.
//
// References:
// - ADR-1200 D5, "A qualifying font": the host's checks of a path.
#[test]
fn a_font_files_path_waits_for_the_host() {
    let mut t = on();
    let longest = format!("/{}", "a".repeat(4094));
    for path in [
        "/usr/share/kbd/consolefonts/ter-v16n.psf.gz",
        "/usr/share/fonts/TTF/DejaVu Sans Mono.ttf",
        "fonts/a.ttf",
        longest.as_str(),
    ] {
        feed(&mut t, format!("\x1b]50;{path}\x07").as_bytes());
        assert_eq!(t.take_font_request().as_deref(), Some(path));
        assert_eq!(t.take_replies(), b"", "a path asked for gets no reply");
    }
}

// A path longer than 4095 bytes, or one whose bytes are not UTF-8, is
// dropped with no reply, as a bad name is. The parser gives each byte
// that is not UTF-8 as U+FFFD, so that mark drops a path.
//
// References:
// - ADR-1200 D5, "A qualifying font": the host's checks of a path.
#[test]
fn a_path_too_long_or_not_utf8_is_dropped_with_no_reply() {
    let mut t = on();
    let long = format!("\x1b]50;/{}\x07", "a".repeat(4095));
    for seq in [
        long.as_bytes(),
        b"\x1b]50;/usr/share/fonts/a\xff.ttf\x07",
        b"\x1b]50;/usr/share/fonts/a\xc3.ttf\x1b\\",
        "\x1b]50;/usr/share/fonts/a\u{fffd}.ttf\x07".as_bytes(),
    ] {
        feed(&mut t, seq);
        assert_eq!(
            t.take_font_request(),
            None,
            "{:?}",
            String::from_utf8_lossy(seq)
        );
        assert_eq!(t.take_replies(), b"");
    }
}

// Once the host switches to a font file by its path, the query reports
// that path, which a switch takes back. The host names only a path that
// the console's first check passes: absolute and in its plain form, at
// most 4095 bytes, with no control character, no `#` and no space at
// either end.
//
// References:
// - ADR-1200 D5: the query reports a frit made from a path by that path,
//   and "A qualifying font" gives the first check.
#[test]
fn the_query_names_the_font_file_the_host_switched_to() {
    let mut t = on();
    let path = "/usr/share/fonts/TTF/DejaVu Sans Mono.ttf";
    assert!(t.set_font_name(path));
    t.input(b"\x1b]50;?\x07");
    assert_eq!(t.take_replies(), format!("\x1b]50;{path}\x07").as_bytes());
    let long = format!("/{}", "a".repeat(4095));
    for bad in [
        "fonts/a.ttf",
        "/a\x1b]0;evil",
        "/a\nb",
        long.as_str(),
        "/usr/share/fonts/a#b.ttf",
        "/usr/share/fonts/a.ttf ",
        " /usr/share/fonts/a.ttf",
        "/usr/share/fonts/a.ttf/",
        "/usr/share/fonts/./a.ttf",
        "/usr/share/fonts//a.ttf",
        "/usr/share/fonts/../a.ttf",
        "/",
    ] {
        assert!(!t.set_font_name(bad), "{bad:?}");
    }
    assert!(t.set_font_name(&long[..4095]), "4095 bytes");
    assert!(t.set_font_name(path));
    t.input(b"\x1b]50;?\x1b\\");
    assert_eq!(
        t.take_replies(),
        format!("\x1b]50;{path}\x1b\\").as_bytes(),
        "the name before each refusal"
    );
}

#[test]
fn off_osc_50_and_its_query_are_ignored() {
    // As until the host turns font operations on.
    let mut t = Terminal::new(10, 5, 10);
    assert!(t.set_font_name("unifont"));
    feed(&mut t, b"\x1b]50;ter-v16n\x07\x1b]50;?\x07");
    assert_eq!(t.take_font_request(), None);
    assert_eq!(t.take_replies(), b"");
    // Turned off, a request still waiting is dropped.
    let mut t = on();
    t.input(b"\x1b]50;ter-v16n\x07");
    t.set_font_ops(false);
    assert_eq!(t.take_font_request(), None);
    feed(&mut t, b"\x1b]50;ter-v16n\x07\x1b]50;?\x07");
    assert_eq!(t.take_font_request(), None);
    assert_eq!(t.take_replies(), b"");
}

#[test]
fn the_host_names_only_a_set_name() {
    let mut t = on();
    assert!(!t.set_font_name("a\x1b]0;evil"));
    assert!(!t.set_font_name(""));
    t.input(b"\x1b]50;?\x07");
    assert_eq!(t.take_replies(), b"\x1b]50;unifont\x07", "the name before");
}

// vtium/vtium#384: when the host shows a font with no name the query can
// report after a set was shown, the query names none, never the set no
// longer shown.
#[test]
fn a_query_after_the_host_shows_a_font_with_no_sets_name_names_none() {
    let mut t = on();
    t.clear_font_name();
    t.input(b"\x1b]50;?\x07");
    assert_eq!(t.take_replies(), b"\x1b]50;\x07");
    assert!(t.set_font_name("ter-v16n"));
    t.input(b"\x1b]50;?\x07");
    assert_eq!(t.take_replies(), b"\x1b]50;ter-v16n\x07");
}

#[test]
fn a_query_before_the_host_names_a_set_names_none() {
    let mut t = Terminal::new(10, 5, 10);
    t.set_font_ops(true);
    t.input(b"\x1b]50;?\x07");
    assert_eq!(t.take_replies(), b"\x1b]50;\x07");
}

#[test]
fn the_input_returns_after_a_set_asked_for_so_a_query_names_the_new_set() {
    let mut t = on();
    let set = b"\x1b]50;ter-v16n\x07";
    let both = [&set[..], b"\x1b]50;?\x07"].concat();
    assert_eq!(t.input(&both), set.len(), "the input returns after the set");
    // The host switches, then feeds the rest.
    assert!(t.font_requested());
    assert_eq!(t.take_font_request().as_deref(), Some("ter-v16n"));
    assert!(!t.font_requested());
    assert!(t.set_font_name("ter-v16n"));
    assert_eq!(t.input(&both[set.len()..]), both.len() - set.len());
    assert_eq!(t.take_replies(), b"\x1b]50;ter-v16n\x07");
}

// A request of Try live's trial form starts the next trial, so `trial:?`
// no longer reports how the last trial of a look went: until the host
// says Try live's trial runs, the reply is the bare `trial:` it gives
// when no trial runs, as for a font the host refuses.
//
// References:
// - The UI spec's rules on every screen, rule 5: the outcome stays until the next trial starts.
// - ADR-1201 D4, its note of 2026-11-28: the forms of Try live's trial.
#[test]
fn try_live_s_request_ends_the_report_of_a_look_s_outcome() {
    let mut t = on();
    assert!(t.set_trial_outcome(vtium_term::TrialOutcome::Kept, "warm"));
    feed(&mut t, b"\x1b]50;trial:11:unifont\x07\x1b]50;trial:?\x07");
    assert_eq!(t.take_replies(), b"\x1b]50;trial:\x07");
    assert!(t.take_font_switch().is_some());
}
