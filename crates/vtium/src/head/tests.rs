use super::pointer::{Wheel, wheel};
use super::*;
use vtium_platform::input::{Button, PointerEvent};
use vtium_term::{Mods, MouseButton};

/// The panic screen of [`a_broken_closed_files_start_shows_the_panic_screens_report`]'s file.
const PANIC: &str = concat!(
    "vtium.conf has errors and counts as closed: all input is off.\n",
    "No display group can run because of the errors in /etc/vtium/vtium.conf, listed below.\n",
    "/etc/vtium/vtium.conf:4: `consoles` cannot be \"0\". `consoles` takes 1 or more.\n",
    "/etc/vtium/vtium.conf:5: `isolated` cannot be \"maybe\". Change the value to one of `yes`, `no`.\n",
    "/etc/vtium/vtium.conf:7: This rule sends devices to display group \"k\\u{202e}x\", but the file has no display group of that name. Correct the name, or add a `[display-group NAME]` section for \"k\\u{202e}x\".\n",
    "More errors: 2\n",
    "This console takes no input. For the full report, run vtium check-config /etc/vtium/vtium.conf over ssh or from other boot media.",
);

// ADR-1401 D7, ADR-1403 D3: the start runs vtium.conf's sections, the
// compiled-in flow for a file with none and for no file, what survives
// of a partly broken one with its console line, and the shipped rules,
// with the skipped line, for a file the ownership check fails
#[test]
fn the_start_runs_vtium_conf_s_sections_else_the_shipped_rules() {
    use crate::config::File;
    let path = std::path::Path::new("/etc/vtium/vtium.conf");
    let read = |text: &str| rules(path, &File::Read(text.as_bytes().to_vec()));
    let valid = "font-size=12\nversion = 1\n[display-group desk]\n[rules]\ndisplay * -> desk\n";
    let ran = read(valid);
    assert_eq!(ran.line(), None);
    assert_eq!(
        ran.rules
            .heads
            .iter()
            .map(|h| h.name.as_str())
            .collect::<Vec<_>>(),
        ["desk"]
    );
    let builtin = (vtium_settings::Config::builtin(), None);
    for no_flow in ["font-size=12\nmouse\n", ""] {
        let ran = read(no_flow);
        assert_eq!((ran.rules, ran.outcome.line), builtin, "{no_flow:?}");
    }
    let ran = rules(path, &File::Missing);
    assert_eq!((ran.rules, ran.outcome.line), builtin);
    let partly = "font-size=12\nversion = 1\n[display-group desk]\n[rules]\ndisplay * -> desc\ndisplay * -> desk\n";
    let ran = read(partly);
    assert_eq!(ran.outcome.runs, vtium_settings::Runs::Survivors);
    assert_eq!(
        ran.line(),
        Some(vtium_settings::messages::words::LINE_PARTLY)
    );
    // the rule keeps its line in the whole file
    assert_eq!(
        ran.rules.rules.iter().map(|r| r.line).collect::<Vec<_>>(),
        [6]
    );
    let why = vtium_settings::Untrusted::Owner {
        path: vtium_settings::Quoted::path(path),
        uid: 1000,
    };
    let ran = rules(path, &File::Untrusted(why));
    assert_eq!(ran.rules, vtium_settings::Config::builtin());
    assert_eq!(
        ran.notice().as_deref(),
        Some(
            "vtium.conf not used: running the built-in configuration.\nTo see why, run vtium check-config /etc/vtium/vtium.conf."
        )
    );
    let ran = rules(path, &File::Inaccessible);
    assert_eq!(
        ran.line(),
        Some(vtium_settings::messages::words::LINE_SKIPPED)
    );
}

// ADR-1403 D3: the start never judges the complete route, since
// missing hardware never makes a file invalid at start: a closed file
// whose rules send no keyboard to its head runs as written, silently
// covers: platform.heads.policy
#[test]
fn a_file_with_no_complete_route_runs_at_start() {
    let text = "version = 1\npolicy = closed\n[display-group desk]\n[rules]\ndisplay * -> desk\n";
    let start = Start::trusted(
        std::path::Path::new("/etc/vtium/vtium.conf"),
        text.as_bytes(),
    );
    assert_eq!(start.outcome.runs, vtium_settings::Runs::File);
    assert_eq!(start.notice(), None);
    assert_eq!(
        start
            .rules
            .heads
            .iter()
            .map(|h| h.name.as_str())
            .collect::<Vec<_>>(),
        ["desk"]
    );
}

// ADR-1401 D7: a broken closed file's start shows the panic screen:
// its console line, that no head is left, its first errors with their
// file and line, escaped, the count of the rest, and what to do next
// covers: platform.heads.policy
#[test]
fn a_broken_closed_files_start_shows_the_panic_screens_report() {
    let text = "version = 1\npolicy = closed\n[display-group kiosk]\nconsoles = 0\nisolated = maybe\n[rules]\ndisplay * -> k\u{202e}x\ninput * -> desc\ninput * -> nowhere\n";
    let start = Start::trusted(
        std::path::Path::new("/etc/vtium/vtium.conf"),
        text.as_bytes(),
    );
    assert_eq!(start.outcome.line, Some(vtium_settings::Line::ClosedOff));
    let shown = start.notice().unwrap_or_default();
    assert_eq!(shown, PANIC);
    assert!(
        !shown
            .chars()
            .any(|c| c != '\n' && (c.is_control() || c == '\u{202e}')),
        "escaped: {shown:?}"
    );
    // any other start shows its console line and next step alone
    let partly = "version = 1\npolicy = closed\n[display-group desk]\n[display-group kiosk]\nconsoles = 0\n[rules]\ndisplay * -> desk\n";
    let start = Start::trusted(
        std::path::Path::new("/etc/vtium/vtium.conf"),
        partly.as_bytes(),
    );
    assert_eq!(
        start.notice(),
        Some(outcome_notice(vtium_settings::Line::Partly))
    );
}

// ADR-1401 D7: when a policy line vtium cannot read is why the file is
// closed and broken, the panic screen lists that line's error first,
// ahead of the errors that name no line and sort first otherwise, and
// then the rest in their order
// covers: platform.heads.policy
#[test]
fn the_panic_screen_lists_an_unreadable_policy_lines_error_first() {
    // past the file bound, with a section and no `version`: the two
    // errors that name no line would sort ahead of it
    let mut text = String::from("junk\npolicy = opne\n[display-group a]\n");
    while text.len() <= vtium_settings::FILE_MAX {
        text.push_str("# padding past the bound\n");
    }
    let start = Start::trusted(
        std::path::Path::new("/etc/vtium/vtium.conf"),
        text.as_bytes(),
    );
    assert_eq!(start.outcome.line, Some(vtium_settings::Line::ClosedOff));
    let items = start.report().map(|r| r.items.clone()).unwrap_or_default();
    assert_eq!(items.len(), PANIC_ERRORS_MAX, "{items:?}");
    assert!(
        items
            .first()
            .is_some_and(|i| i.starts_with("/etc/vtium/vtium.conf:2: `policy` cannot be \"opne\"")),
        "{items:?}"
    );
    // the others follow in their order: the two errors with no line
    assert!(
        items
            .get(1)
            .is_some_and(|i| i.starts_with("/etc/vtium/vtium.conf: This file is longer than")),
        "{items:?}"
    );
    assert!(
        items.get(2).is_some_and(
            |i| i.starts_with("/etc/vtium/vtium.conf: `version = 1` must be at the top")
        ),
        "{items:?}"
    );
    assert_eq!(start.report().map(|r| r.more), Some(0));
}

// ADR-1004 D6: a row of Arabic asks the helper for each letter's
// joined form, keyed with U+200D on the sides it joins, for lam and
// alef as their ligature, and for the presentation form each of those
// draws where no font holds the joined form. Beh, lam and alef make
// beh's initial form, lam's medial and alef's final, and lam-alef's
// final ligature
// covers: text.bidi
#[cfg(feature = "bidi")]
#[test]
#[expect(
    clippy::disallowed_methods,
    clippy::panic,
    reason = "a test's clock is the host's, and a test fails by panicking"
)]
fn a_row_of_arabic_asks_for_its_joined_forms() {
    const ZWJ: char = '\u{200d}';
    let (beh, lam, alef) = ('\u{628}', '\u{644}', '\u{627}');
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let clock: Clock = std::rc::Rc::new(Instant::now);
    let mut head = Head::new(
        "h",
        &config,
        Vec::new(),
        terminal(&config, (0, 0), 0, clock),
    );
    head.console
        .session
        .term_mut()
        .terminal
        .input("بلا".as_bytes());
    let shown = head.visible();
    let Some(regular) = shown.first() else {
        panic!("no style shown");
    };
    for key in [
        vec![beh, ZWJ],
        vec![ZWJ, lam, ZWJ],
        vec![ZWJ, alef],
        vec![ZWJ, lam, alef],
    ] {
        assert!(regular.clusters.contains(&key), "{key:?}: {regular:?}");
    }
    for form in ['\u{fe91}', '\u{fee0}', '\u{fe8e}', '\u{fefc}'] {
        assert!(regular.chars.contains(&form), "{form:?}: {regular:?}");
    }
    assert!(
        !regular.chars.contains(&ZWJ),
        "U+200D is asked for in keys alone"
    );
}

// `smooth-scroll` sets where a head's grid sits: a head's own value wins
// over its look's, and both win over the top level's. Smooth scrolling
// on puts the grid at the bottom, with the spare lines as `partial-row`
// says, from the look or else the top level. Off, by default or by any
// level, centres the grid. A build without the `smooth-scroll` feature
// centres it on every head.
//
// References:
// - ADR-1310 D7: the three levels of `smooth-scroll`, the head's winning.
// - ADR-1310 D12, "With smooth scrolling off": the grid centred whatever `partial-row` says.
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn smooth_scroll_from_the_head_its_look_or_the_top_level_places_the_grid() {
    use vtium_render::{PartialRow, Placement};
    let path = std::path::Path::new("/etc/vtium/vtium.conf");
    let text = "version = 1\nsmooth-scroll = off\npartial-row = fade\n\
                [look on]\nsmooth-scroll = on\npartial-row = blank\n\
                [look off]\nsmooth-scroll = off\n\
                [display-group a]\nlook = on\n[display-group b]\nlook = off\nsmooth-scroll = on\n\
                [display-group c]\nlook = on\nsmooth-scroll = off\n[display-group d]\n";
    let top = crate::config::load(&[], &mut |p: &std::path::Path| {
        Ok((p == path).then(|| text.as_bytes().to_vec()))
    })
    .config;
    let rules = vtium_settings::sections(text.as_bytes())
        .map(|s| s.parsed.config)
        .unwrap_or_default();
    let under = |name: &str| {
        let settings: Vec<vtium_settings::Setting> = rules
            .head(name)
            .map(|h| {
                rules
                    .settings(h)
                    .into_iter()
                    .map(|(_, s)| s.clone())
                    .collect()
            })
            .unwrap_or_default();
        top.for_head(path, &settings).0
    };
    let none = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let built = |p: Placement| match cfg!(feature = "smooth-scroll") {
        true => p,
        false => Placement::Centred,
    };
    for (config, want, what) in [
        (
            under("a"),
            built(Placement::Bottom(PartialRow::Blank)),
            "on in the look, over the top level's off",
        ),
        (
            under("b"),
            built(Placement::Bottom(PartialRow::Fade)),
            "on in the head, over its look's off",
        ),
        (
            under("c"),
            Placement::Centred,
            "off in the head, over its look's on",
        ),
        (under("d"), Placement::Centred, "off at the top level"),
        (none, Placement::Centred, "unset"),
    ] {
        let clock: Clock = std::rc::Rc::new(Instant::now);
        let head = Head::new(
            "h",
            &config,
            Vec::new(),
            terminal(&config, (0, 0), 0, clock),
        );
        assert_eq!(head.render_config(&config).placement, want, "{what}");
    }
}

// ADR-1308 D8: `font-ligatures` in vtium.conf reaches the console. With
// it on, by default or as vtium.conf sets it, the head's renderer draws
// ligatures and the glyphs the head asks the helper for hold both pieces
// of `->`. Off, under a look that turns it off, the head asks for no
// piece
// covers: text.ligatures
#[test]
#[cfg(feature = "bidi")]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn font_ligatures_reaches_the_renderer_and_the_glyphs_asked_for() {
    let path = std::path::Path::new("/etc/vtium/vtium.conf");
    let text = "version = 1\nfont-ligatures = on\n[look plain]\nfont-ligatures = off\n\
                [display-group a]\nlook = plain\n[display-group b]\n";
    let top = crate::config::load(&[], &mut |p: &std::path::Path| {
        Ok((p == path).then(|| text.as_bytes().to_vec()))
    })
    .config;
    let rules = vtium_settings::sections(text.as_bytes())
        .map(|s| s.parsed.config)
        .unwrap_or_default();
    let under = |name: &str| {
        let settings: Vec<vtium_settings::Setting> = rules
            .head(name)
            .map(|h| {
                rules
                    .settings(h)
                    .into_iter()
                    .map(|(_, s)| s.clone())
                    .collect()
            })
            .unwrap_or_default();
        top.for_head(path, &settings).0
    };
    let none = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let arrow = ['-', '>'];
    let pieces: Vec<Vec<char>> = (0..2u8)
        .filter_map(|start| {
            let mut key = Vec::new();
            vtium_font::syllable::Piece::new(start, 1, 2)?.key(&arrow, &mut key);
            Some(key)
        })
        .collect();
    assert_eq!(pieces.len(), 2);
    for (config, on, what) in [
        (under("b"), true, "on in vtium.conf"),
        (under("a"), false, "off in the head's look"),
        (none, true, "unset, on by default"),
    ] {
        let clock: Clock = std::rc::Rc::new(Instant::now);
        let mut head = Head::new(
            "h",
            &config,
            Vec::new(),
            terminal(&config, (0, 0), 0, clock),
        );
        head.console.session.term_mut().terminal.input(b"a -> b");
        assert_eq!(head.render_config(&config).ligatures, on, "{what}");
        let shown = head.visible();
        let asked = shown
            .first()
            .map(|s| s.clusters.clone())
            .unwrap_or_default();
        for key in &pieces {
            assert_eq!(asked.contains(key), on, "{what}: {key:?} in {asked:?}");
        }
    }
}

// ADR-1006 D8: what a head shows carries its terminal's cluster width,
// so the helper places each cluster in the cells the terminal gives it
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn what_a_head_shows_carries_its_cluster_width() {
    for (text, want) in [
        ("", vtium_term::ClusterWidth::Double),
        ("cluster-width = single\n", vtium_term::ClusterWidth::Single),
    ] {
        let config = crate::config::load(&[], &mut |p: &std::path::Path| {
            Ok((p == std::path::Path::new("/etc/vtium/vtium.conf"))
                .then(|| text.as_bytes().to_vec()))
        })
        .config;
        let clock: Clock = std::rc::Rc::new(Instant::now);
        let mut head = Head::new(
            "h",
            &config,
            Vec::new(),
            terminal(&config, (0, 0), 0, clock),
        );
        head.console
            .session
            .term_mut()
            .terminal
            .input("\x1b[1mक्ष".as_bytes());
        let shown = head.visible();
        assert!(shown.len() >= 2, "{shown:?}");
        assert!(shown.iter().all(|s| s.cluster_width == want), "{text:?}");
    }
}

// ADR-1401 D7, D9: the screen the display guard lights for a notice
// alone draws it as a report, which keeps its next step on a display
// too small for all of it; a head draws its notices as they come
// covers: platform.heads.guards
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn the_notice_screen_draws_its_notice_as_a_report() {
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let clock: Clock = std::rc::Rc::new(Instant::now);
    let term = || terminal(&config, (0, 0), 0, std::rc::Rc::clone(&clock));
    let report = crate::notice::words::panic(
        std::path::Path::new("vtium.conf"),
        vec!["vtium.conf:4: an error".to_owned()],
        0,
    );
    let mut screen = Head::notice_screen(&config, term());
    assert_eq!(screen.overlay(None, None).notice, None, "nothing yet");
    screen.set_report(report.clone());
    assert_eq!(screen.notice(), Some(report.text().as_str()));
    let overlay = screen.overlay(None, None);
    assert_eq!(
        overlay.notice,
        Some(vtium_render::Notice::report(report.clone()))
    );
    assert!(overlay.problem);
    // a notice that is no report draws as it is, and replaces the report
    screen.set_notice("No head has a connected display.");
    assert_eq!(
        screen.overlay(None, None).notice,
        Some(vtium_render::Notice::new(
            "No head has a connected display."
        ))
    );
    let mut head = Head::new("h", &config, Vec::new(), term());
    head.add_notice(&report.text());
    assert_eq!(
        head.overlay(None, None).notice,
        Some(vtium_render::Notice::new(report.text()))
    );
}

// A console shown on a head with no display takes its own cell with
// its grid, since no relayout runs to set it until a display comes, so
// its pty's size is its own (ADR-1401 D8, `when-display-lost = keep`).
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn a_console_shown_on_an_unlit_head_brings_its_own_cell() {
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let clock: Clock = std::rc::Rc::new(Instant::now);
    let term = || terminal(&config, (0, 0), 0, std::rc::Rc::clone(&clock));
    let mut head = Head::new("h", &config, Vec::new(), term());
    let zoomed = Fit {
        grid: (40, 10),
        font_size: 32,
        cell: (16, 32),
        points: None,
        auto_size: false,
        asked: None,
    };
    head.hidden.push(Console::new(2, term(), zoomed));
    assert!(head.views.is_empty(), "unlit");
    head.show(1, false);
    assert_eq!(head.console.id, 2);
    let size = head.pty_size();
    assert_eq!(
        (size.cols, size.rows, size.cell_width, size.cell_height),
        (40, 10, 16, 32)
    );
    head.show(0, false);
    assert_eq!(head.pty_size().cell_width, CELL.0, "the first's own again");
}

// ADR-1201 D11: where the configured font draws nothing at its size,
// the return at a session's end puts back all it changed: the font and
// the switch that chose it, the shown console's size, the ended hidden
// console's fit, and the configured size, so the next console opens
// and the next session ends as before.
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn a_return_that_cannot_draw_puts_back_all_it_changed() {
    let load = |args: &[&str]| {
        let args: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
        crate::config::load(&args, &mut |_: &std::path::Path| Ok(None)).config
    };
    let config = load(&["--font-size=0"]);
    let clock: Clock = std::rc::Rc::new(Instant::now);
    let term = || terminal(&config, (0, 0), 0, std::rc::Rc::clone(&clock));
    let mut head = Head::new("h", &config, Vec::new(), term());
    let zoomed = Fit {
        grid: (20, 5),
        font_size: 32,
        cell: (16, 32),
        points: None,
        auto_size: false,
        asked: None,
    };
    head.hidden.push(Console::new(2, term(), zoomed));
    head.font = Some(Chosen::Builtin {
        name: Some("unscii-8"),
        cell: None,
    });
    head.switched = Some(2);
    (head.points, head.auto_size, head.font_size) = (None, false, 24);
    let before = |h: &Head| {
        (
            h.fresh_fit(),
            h.sized(),
            h.switched,
            (h.points, h.auto_size, h.font_size),
            h.hidden.first().map(|c| c.fit),
            h.chosen().name(16, "C").to_owned(),
        )
    };
    let was = before(&head);
    let mut kept = head.keep(2);
    head.reconfigure(&load(&["--font-size=12"]));
    head.switched = None;
    kept.font = Some(head.font.replace(Chosen::Builtin {
        name: Some("unifont"),
        cell: None,
    }));
    let fresh = head.fresh_fit();
    head.configured_size(
        2,
        Fit {
            grid: (40, 10),
            ..fresh
        },
    );
    head.configured_size(1, fresh);
    head.font_size = 16;
    assert_ne!(before(&head), was, "the return changed each");
    head.refont = false;
    head.put_back(kept);
    assert_eq!(before(&head), was);
    assert!(head.refont, "every renderer is rebuilt");
}

// ADR-1401 D5: the console the close chord closes is told nothing: no
// focus-out joins what it owed its program, and nothing it owed is
// sent; the console shown next gains the focus.
#[test]
#[expect(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    reason = "a test's clock is the host's, and a test fails by panicking"
)]
fn the_console_the_close_chord_closes_is_told_nothing() {
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let clock: Clock = std::rc::Rc::new(Instant::now);
    let term = || terminal(&config, (0, 0), 0, std::rc::Rc::clone(&clock));
    let mut head = Head::new("h", &config, Vec::new(), term());
    head.hidden.push(Console::new(2, term(), head.fresh_fit()));
    head.focused = true;
    for console in head.consoles_mut() {
        console.session.term_mut().terminal.input(b"\x1b[?1004h");
    }
    // a status report the closing console owes its program
    head.console.session.term_mut().terminal.input(b"\x1b[5n");
    let mut closed = head.close_shown(false).unwrap();
    assert_eq!(closed.id, 1);
    assert_eq!(
        closed.session.term_mut().terminal.take_replies(),
        b"\x1b[0n",
        "no focus-out joined, and nothing owed was sent"
    );
    // the console shown next is console 2; its focus-in goes to its
    // pty, which closing_a_console_gives_the_console_shown_next_the_focus
    // reads through a real session
    assert_eq!(head.console.id, 2);
    assert!(head.close_shown(false).is_none(), "the last never closes");
}

// ADR-1401 D15: the kernel's messages come under the notices, the
// newest KERNEL_MAX, and the line under them says that Esc dismisses
// them and counts the seconds left, for one message or for several.
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn the_kernel_messages_end_with_the_line_esc_dismisses_them() {
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let term = terminal(&config, (0, 0), 0, std::rc::Rc::new(Instant::now));
    let mut head = Head::new("h", &config, Vec::new(), term);
    head.add_kernel("k0");
    assert_eq!(
        head.notice(),
        Some("k0\nPress Esc to dismiss this message (15)")
    );
    head.add_notice(crate::notice::words::NO_KEYBOARD);
    for n in 1..=KERNEL_MAX {
        head.add_kernel(&format!("k{n}"));
    }
    assert_eq!(
        head.notice(),
        Some(
            "No keyboard found. Connect a keyboard to type.\nk1\nk2\nk3\nk4\nk5\nPress Esc to dismiss these messages (15)"
        )
    );
    head.end_notices();
    assert_eq!(head.notice(), None, "no line is left once they end");
    head.add_notice("n");
    assert_eq!(
        head.notice(),
        Some("n"),
        "vtium's notices alone carry no line"
    );
}

// A head shows each notice once and the newest NOTICES_MAX; an ended
// console's notice stands above them and stays when they end.
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn a_head_keeps_each_notice_once_and_the_newest_few() {
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let term = terminal(&config, (0, 0), 0, std::rc::Rc::new(Instant::now));
    let mut head = Head::new("h", &config, Vec::new(), term);
    for n in 0..6 {
        head.add_notice(&format!("n{n}"));
        head.add_notice(&format!("n{n}"));
    }
    assert_eq!(head.notice(), Some("n2\nn3\nn4\nn5"));
    head.console.ended = true;
    head.compose_notices();
    let ended = crate::notice::words::session_ended(&crate::grab::Bindings::default());
    assert_eq!(
        head.notice(),
        Some(format!("{ended}\nn2\nn3\nn4\nn5").as_str()),
        "the ended session's notice above the others"
    );
    head.notice_due = Some(Instant::now());
    head.end_notices();
    assert_eq!(
        (head.notice(), head.notice_due),
        (
            Some(crate::notice::words::session_ended(&crate::grab::Bindings::default()).as_str()),
            None
        )
    );
    assert!(!head.has_notices());
}

// ADR-1401 D12: a display's label of `identify` is the first line of the
// box, above the on-screen display's line and the render timer's line, in
// the on-screen display's colors; alone, as under `osd = minimal`, it
// makes the box. While a trial's countdown shows, the countdown comes
// first, then the label, then the rest.
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn a_displays_label_is_the_boxs_first_line_after_a_trials_countdown() {
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let term = terminal(&config, (0, 0), 0, std::rc::Rc::new(Instant::now));
    let mut head = Head::new("desk", &config, Vec::new(), term);
    let label = "Left monitor · desk";
    let text = |o: super::view::Overlay| o.notice.map(|n| n.text().to_owned());
    let alone = head.overlay(Some(label), None);
    assert_eq!(text(alone.clone()).as_deref(), Some(label), "the box alone");
    assert!(!alone.problem, "in the on-screen display's colors");
    head.status = Some("● desk · console 1 of 1".to_owned());
    assert_eq!(
        text(head.overlay(Some(label), Some("60 fps"))).as_deref(),
        Some("Left monitor · desk\n● desk · console 1 of 1\n60 fps")
    );
    head.add_notice("No keyboard was found.");
    assert_eq!(
        text(head.overlay(Some(label), None)).as_deref(),
        Some("Left monitor · desk\n● desk · console 1 of 1\nNo keyboard was found.")
    );
    head.set_trial_notice(Some("Keep it? 9"));
    let trial = head.overlay(Some(label), None);
    assert_eq!(
        text(trial.clone()).as_deref(),
        Some("Keep it? 9\nLeft monitor · desk\n● desk · console 1 of 1\nNo keyboard was found.")
    );
    assert!(trial.problem, "in the notices' colors");
    assert_eq!(
        text(head.overlay(None, None)).as_deref(),
        Some("● desk · console 1 of 1\nKeep it? 9\nNo keyboard was found."),
        "with no label, the box is as it was"
    );
}

/// The colors a head built from the command line `args` draws its
/// overlay in, each read off a 320x96 display in unifont, 40 by 6
/// cells: a notice's text, box and edge; the full line's text, box and
/// edge; and the minimal dot's circle and the cell behind it.
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn overlay_colors(args: &[&str]) -> [[u8; 3]; 8] {
    let args: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
    let loaded = crate::config::load(&args, &mut |_: &std::path::Path| Ok(None));
    assert_eq!(loaded.reports, [], "{args:?}");
    let config = loaded.config;
    let term = terminal(&config, (0, 0), 0, std::rc::Rc::new(Instant::now));
    let mut head = Head::new("h", &config, Vec::new(), term);
    let draw = |head: &Head| {
        let face: DisplayFace = Box::new(vtium_font::Unifont::new(16));
        let renderer =
            vtium_render::Renderer::new(Font::new(face), 320, 96, RenderConfig::default());
        let mut canvas = vtium_render::Canvas::new(320, 96, 0);
        head.overlay(None, None)
            .draw(&renderer, (40, 6), Orientation::Normal, &mut canvas);
        canvas
    };
    let rgb = |p: Option<u32>| {
        let [_, r, g, b] = p.unwrap_or_default().to_be_bytes();
        [r, g, b]
    };
    // the edge at the box's corner, the box inside the edge and above
    // the text, and the first pixel of the text's row that is neither
    let boxed = |c: &vtium_render::Canvas| {
        let (edge, paper) = (c.pixel(0, 0), c.pixel(3, 3));
        let ink = (6..22)
            .flat_map(|y| (6..300).map(move |x| (x, y)))
            .map(|(x, y)| c.pixel(x, y))
            .find(|&p| p != paper && p != edge);
        [rgb(ink.flatten()), rgb(paper), rgb(edge)]
    };
    head.add_notice("No keyboard was found.");
    let [n_ink, n_paper, n_edge] = boxed(&draw(&head));
    head.end_notices();
    head.status = Some("desk · console 1 of 1".to_owned());
    let [o_ink, o_paper, o_edge] = boxed(&draw(&head));
    head.status = None;
    head.mark = Some(vtium_render::Mark::Focus);
    let dot = draw(&head);
    let paper = dot.pixel(312, 0);
    let ink = (0..16)
        .flat_map(|y| (312..320).map(move |x| (x, y)))
        .map(|(x, y)| dot.pixel(x, y))
        .find(|&p| p != paper);
    [
        n_ink,
        n_paper,
        n_edge,
        o_ink,
        o_paper,
        o_edge,
        rgb(ink.flatten()),
        rgb(paper),
    ]
}

// ADR-1401 D5: with no color key set, a head draws the colors vtium
// drew before the keys, but for the dot, which takes the on-screen
// display's colors where it took the notice's.
#[test]
fn unset_color_keys_draw_vtiums_own_colors() {
    assert_eq!(
        overlay_colors(&[]),
        [
            [0x1f, 0x29, 0x33],
            [0xfe, 0xe2, 0xe2],
            [0xb9, 0x1c, 0x1c],
            [0xe5, 0xe7, 0xeb],
            [0x1f, 0x29, 0x33],
            [0x61, 0x6e, 0x7c],
            [0xe5, 0xe7, 0xeb],
            [0x1f, 0x29, 0x33],
        ]
    );
}

// ADR-1401 D5: each of the six color keys sets its own part of what a
// head draws and no other: the notice's three, the full line's three,
// and the dot in the on-screen display's text and box.
#[test]
fn each_color_key_sets_its_part_of_what_a_head_draws() {
    let unset = overlay_colors(&[]);
    let parts: [(&crate::config::keys::Key, &[usize]); 6] = [
        (&keys::NOTICE_FOREGROUND, &[0]),
        (&keys::NOTICE_BACKGROUND, &[1]),
        (&keys::NOTICE_BORDER, &[2]),
        (&keys::OSD_FOREGROUND, &[3, 6]),
        (&keys::OSD_BACKGROUND, &[4, 7]),
        (&keys::OSD_BORDER, &[5]),
    ];
    for (key, at) in parts {
        let mut want = unset;
        for (i, part) in want.iter_mut().enumerate() {
            if at.contains(&i) {
                *part = [1, 2, 3];
            }
        }
        let arg = format!("--{}=1,2,3", key.name);
        assert_eq!(overlay_colors(&[&arg]), want, "{}", key.name);
    }
}

#[test]
fn a_display_left_dark_is_logged_and_one_no_rule_claims_with_the_rule_to_paste() {
    let rules = vtium_settings::parse(
        "version = 1\n[display-group desk]\n[rules]\ndisplay connector:pci-0000:03:00.0/DP-1 -> off\ndisplay connector:pci-0000:03:00.0/DP-2 -> desk\n",
    )
    .map(|p| p.config)
    .unwrap_or_default();
    let display = |connector: &str| vtium_settings::Identity {
        connector: Some(connector.to_owned()),
        card: Some("pci-0000:03:00.0".to_owned()),
        ..vtium_settings::Identity::display()
    };
    assert_eq!(
        place_display(&rules, &vt::VtHeads::new(&rules, None), &display("DP-2")),
        Ok(0)
    );
    assert_eq!(
        place_display(&rules, &vt::VtHeads::new(&rules, None), &display("DP-1")),
        Err("display DP-1 stays off: the rule on line 4 of vtium.conf sends it to off".to_owned())
    );
    assert_eq!(
        place_display(&rules, &vt::VtHeads::new(&rules, None), &display("HDMI-A-1")),
        Err("display HDMI-A-1 stays off: no rule in vtium.conf matches it. Add the rule `display connector:pci-0000:03:00.0/HDMI-A-1 -> desk` to send the display to a display group.".to_owned())
    );
    let bare = vtium_settings::Identity {
        connector: Some("fb\u{1b}".to_owned()),
        ..vtium_settings::Identity::display()
    };
    // the reason's last part depends on whether this host runs a udev
    // daemon; vtium-devices tests each reason
    let line = place_display(&rules, &vt::VtHeads::new(&rules, None), &bare);
    assert!(
        line.as_ref().is_err_and(|l| l.starts_with("display fb\\u{1b} stays off: no rule in vtium.conf matches it. vtium cannot write a rule that names this display, because the display reports no EDID, and ")),
        "{line:?}"
    );
}

// ADR-1401 D3 step 4 and ADR-1403 D7 path test 6: on VT 4, a display
// whose only head runs on VT 3 joins no head, and its log line names
// the rule and the head it stays with
#[test]
fn a_display_tied_to_a_head_on_another_vt_stays_dark_with_its_rule() {
    let rules = vtium_settings::parse(
        "version = 1\n[display-group desk]\nvt = 3\n[display-group here]\nvt = 4\n[rules]\ndisplay connector:pci-0000:03:00.0/DP-1 -> desk\n",
    )
    .map(|p| p.config)
    .unwrap_or_default();
    let display = vtium_settings::Identity {
        connector: Some("DP-1".to_owned()),
        card: Some("pci-0000:03:00.0".to_owned()),
        ..vtium_settings::Identity::display()
    };
    let on = |n| vt::VtHeads::new(&rules, Some(n));
    assert_eq!(place_display(&rules, &on(3), &display), Ok(0), "desk");
    assert_eq!(
        place_display(&rules, &on(4), &display),
        Err("display DP-1 stays dark on VT 4: the rule on line 7 of vtium.conf gives the display to display group desk, which runs on other VTs".to_owned())
    );
}

// #189: a display no rule claims, under a vtium.conf that declares no
// head or whose every head an error dropped, is told to declare a head
// first, and its rule names no head the file lacks
#[test]
fn a_display_no_rule_claims_with_no_head_declared_is_told_to_declare_one() {
    let path = std::path::Path::new("/etc/vtium/vtium.conf");
    let off = include_str!("../../../../docs/heads/off.conf");
    let broken = "version = 1\npolicy = closed\n[display-group desk]\nconsoles = 0\n[rules]\ndisplay connector:pci-0000:03:00.0/DP-2 -> desk\n";
    let display = vtium_settings::Identity {
        connector: Some("HDMI-A-1".to_owned()),
        card: Some("pci-0000:03:00.0".to_owned()),
        ..vtium_settings::Identity::display()
    };
    for text in [off, broken] {
        let start = Start::trusted(path, text.as_bytes());
        assert!(start.rules.heads.is_empty(), "{text}");
        assert_eq!(
            place_display(&start.rules, &vt::VtHeads::new(&start.rules, None), &display),
            Err("display HDMI-A-1 stays off: no rule in vtium.conf matches it. vtium.conf declares no display group. Add a `[display-group NAME]` section for a display group. Then add the rule `display connector:pci-0000:03:00.0/HDMI-A-1 -> NAME`.".to_owned()),
            "{text}"
        );
    }
}

// ADR-1001, "Memory": left to its default, a console's scrollback
// budget follows its grid, what the 16 MiB minspec peak leaves after
// its two screens, so the 170 by 48 minspec grid gets less than a
// 640x480 display's 80 by 30; under the console's share, and an
// explicit `sb-memory` keeps its value through every resize.
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn a_consoles_scrollback_budget_follows_its_grid_unless_set() {
    let budget = |args: &[&str], share: usize, grid: (usize, usize)| {
        let args: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
        let loaded = crate::config::load(&args, &mut |_: &std::path::Path| Ok(None));
        assert_eq!(loaded.reports, [], "{args:?}");
        let mut term = terminal(
            &loaded.config,
            (1000, 1000),
            share,
            std::rc::Rc::new(Instant::now),
        );
        term.terminal.resize(grid.0, grid.1);
        term.terminal.screen().scrollback_memory()
    };
    let share = 128 << 20;
    let minspec = budget(&[], share, (170, 48));
    let small = budget(&[], share, (80, 30));
    assert_eq!(minspec, vtium_term::sb_memory_default(170, 48));
    assert_eq!(small, vtium_term::sb_memory_default(80, 30));
    assert!(minspec < small);
    assert_eq!(budget(&[], 2 << 20, (80, 30)), 2 << 20);
    for grid in [(170, 48), (80, 30)] {
        assert_eq!(budget(&["--sb-memory=6M"], 6 << 20, grid), 6 << 20);
    }
}

// ADR-1401 D10: every console's scrollback together stays within the
// most `sb-memory` may be on the machine, and every frit's store within
// the machine's store limit.
#[test]
fn the_memory_of_every_console_and_frit_together_is_bounded() {
    const MIB: u64 = 1 << 20;
    // 512 MiB: `sb-memory` may be 128 MiB. The default at the minspec
    // grid, 5,242,880 bytes, fits 8 times; 50 consoles take 2,684,354
    // bytes each.
    assert_eq!(console_scrollback(5_242_880, 128 * MIB, 8, 1), 5_242_880);
    assert_eq!(console_scrollback(5_242_880, 128 * MIB, 50, 1), 2_684_354);
    assert_eq!(console_scrollback(64 << 20, 128 * MIB, 8, 1), 16 << 20);
    assert_eq!(console_scrollback(5_242_880, 128 * MIB, 0, 0), 5_242_880);
    // 9 heads past `consoles-max`'s 8 each keep a console: 9 shares.
    assert_eq!(console_scrollback(64 << 20, 128 * MIB, 8, 9), 14_913_080);
    assert_eq!(frit_store(16 * MIB, 1), 16 * MIB);
    assert_eq!(frit_store(16 * MIB, 16), MIB);
    assert_eq!(frit_store(16 * MIB, 0), 16 * MIB);
}

#[test]
fn a_wheel_event_is_one_report_a_zoom_or_a_scroll_whatever_its_steps() {
    for steps in [1, 7, i32::MAX] {
        assert_eq!(
            wheel(steps, false, true, true),
            Wheel::Report(MouseButton::WheelUp)
        );
        assert_eq!(wheel(steps, false, false, true), Wheel::Zoom(Zoom::In));
        assert_eq!(
            wheel(steps, false, false, false),
            Wheel::Scroll { up: true }
        );
    }
    for steps in [-1, -7, i32::MIN] {
        assert_eq!(
            wheel(steps, false, true, false),
            Wheel::Report(MouseButton::WheelDown)
        );
        assert_eq!(wheel(steps, false, false, true), Wheel::Zoom(Zoom::Out));
        assert_eq!(
            wheel(steps, false, false, false),
            Wheel::Scroll { up: false }
        );
    }
}

// vtium/vtium#203: natural scrolling turns the report and the scroll
// around, and leaves the zoom as the wheel turns
#[test]
fn natural_scrolling_turns_the_report_and_the_scroll_but_not_the_zoom() {
    assert_eq!(
        wheel(1, true, true, false),
        Wheel::Report(MouseButton::WheelDown)
    );
    assert_eq!(
        wheel(-1, true, true, false),
        Wheel::Report(MouseButton::WheelUp)
    );
    assert_eq!(wheel(1, true, false, false), Wheel::Scroll { up: false });
    assert_eq!(wheel(-1, true, false, false), Wheel::Scroll { up: true });
    assert_eq!(wheel(1, true, false, true), Wheel::Zoom(Zoom::In));
    assert_eq!(wheel(-1, true, false, true), Wheel::Zoom(Zoom::Out));
}

// Each wheel event that scrolls moves the view through the scrollback
// by three whole lines, whatever count of notches the event carries:
// one notch, 120 (the units a high-resolution wheel counts for one
// notch), several events before a frame, and the way back, which stops
// at the newest output.
//
// References:
// - ADR-1310 D1: the wheel moves the view through the scrollback.
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn a_wheel_event_moves_the_view_three_whole_lines_whatever_its_notches() {
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let clock: Clock = std::rc::Rc::new(Instant::now);
    let mut head = Head::new(
        "h",
        &config,
        Vec::new(),
        terminal(&config, (1000, 1000), 1 << 20, clock),
    );
    for n in 0..100 {
        head.console
            .session
            .term_mut()
            .terminal
            .input(format!("\r\nline {n}").as_bytes());
    }
    let mut back = Vec::new();
    for steps in [1, 120, 1, 1, 1, -1, -7, -1, -1, -1, -1] {
        let zoom = head.pointer_event(PointerEvent::Wheel(steps), Mods::empty(), false, &mut None);
        assert_eq!(zoom, None);
        back.push(
            head.console
                .session
                .term()
                .terminal
                .screen()
                .scrolled_back(),
        );
    }
    assert_eq!(back, [3, 6, 9, 12, 15, 12, 9, 6, 3, 0, 0]);
}

// A steady cursor (DECSCUSR 2, 4 and 6, or a blinking style that mode
// 12 resets) is drawn in the blink timer's off phase, and a blinking
// one is not.
// covers: DEC-12
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn a_steady_cursor_is_drawn_in_the_blink_timers_off_phase() {
    use crate::blink::Timer;
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let clock: Clock = std::rc::Rc::new(Instant::now);
    let term = terminal(&config, (0, 0), 0, std::rc::Rc::clone(&clock));
    let mut head = Head::new("h", &config, Vec::new(), term);
    head.console.session.term_mut().blink = Blink::new(true);
    assert!(
        head.console
            .session
            .term_mut()
            .blink
            .fired(Timer::Cursor, true)
    );
    assert!(
        !head.console.session.term().blink.cursor_shown(),
        "the off phase"
    );
    let cases: [(&[u8], bool); 11] = [
        (b"\x1b[0 q", false),
        (b"\x1b[1 q", false),
        (b"\x1b[2 q", true),
        (b"\x1b[3 q", false),
        (b"\x1b[4 q", true),
        (b"\x1b[5 q", false),
        (b"\x1b[6 q", true),
        (b"\x1b[3 q\x1b[?12l", true),
        (b"\x1b[4 q\x1b[?12h", false),
        (b"\x1b[5 q\x1b[?12l", true),
        (b"\x1b[0 q\x1b[?12l", true),
    ];
    for (bytes, on) in cases {
        head.console.session.term_mut().terminal.input(bytes);
        assert_eq!(
            head.draw_state().cursor_on,
            on,
            "{}",
            String::from_utf8_lossy(bytes).escape_debug()
        );
    }
    // the on phase draws every style
    assert!(
        head.console
            .session
            .term_mut()
            .blink
            .fired(Timer::Cursor, true)
    );
    head.console.session.term_mut().terminal.input(b"\x1b[1 q");
    assert!(head.draw_state().cursor_on);
}

// The `blink` key sets the cursor a session starts with: a block that
// blinks while the key is on and stays steady while it is off. DECRQM
// reports mode 12 as the console shows it, and DECRQSS reports the
// starting cursor as the DECSCUSR style it is.
// covers: DEC-12
#[test]
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn the_blink_key_sets_the_starting_cursor() {
    for (args, blinks, decrqm, decrqss) in [
        (
            &[][..],
            true,
            &b"\x1b[?12;1$y"[..],
            &b"\x1bP1$r1 q\x1b\\"[..],
        ),
        (
            &["--no-blink"][..],
            false,
            b"\x1b[?12;2$y",
            b"\x1bP1$r2 q\x1b\\",
        ),
    ] {
        let args: Vec<std::ffi::OsString> = args.iter().map(Into::into).collect();
        let config = crate::config::load(&args, &mut |_: &std::path::Path| Ok(None)).config;
        let clock: Clock = std::rc::Rc::new(Instant::now);
        let mut term = terminal(&config, (0, 0), 0, clock);
        let t = &mut term.terminal;
        assert_eq!(t.cursor_blinks(), blinks, "{args:?}");
        t.take_replies();
        t.input(b"\x1b[?12$p");
        assert_eq!(t.take_replies(), decrqm, "{args:?}");
        t.input(b"\x1bP$q q\x1b\\");
        assert_eq!(t.take_replies(), decrqss, "{args:?}");
    }
}

/// A head whose shown console prints three links, `x:a`, `x:b` and
/// `x:a` again, and has a second console hidden.
#[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
fn linked_head() -> Head {
    let config = crate::config::load(&[], &mut |_: &std::path::Path| Ok(None)).config;
    let clock: Clock = std::rc::Rc::new(Instant::now);
    let term = || terminal(&config, (0, 0), 0, std::rc::Rc::clone(&clock));
    let mut head = Head::new("h", &config, Vec::new(), term());
    head.hidden.push(Console::new(2, term(), head.fresh_fit()));
    let link = |uri: &str, text: &str| format!("\x1b]8;;{uri}\x1b\\{text}\x1b]8;;\x1b\\");
    let bytes = format!(
        "{} {}\r\n{}",
        link("x:a", "one"),
        link("x:b", "two"),
        link("x:a", "one again")
    );
    head.console
        .session
        .term_mut()
        .terminal
        .input(bytes.as_bytes());
    head
}

/// The letters and shown flags of the shown console's labels.
fn labels(head: &Head) -> Vec<(String, bool)> {
    let screen = head.console.session.term().terminal.screen();
    let hints = screen.link_hints();
    hints.iter().map(|h| (h.label.clone(), h.shown)).collect()
}

/// The keysym of `c`.
fn sym(c: char) -> Vec<u32> {
    vec![u32::from(c)]
}

// ADR-1002, section 7: the key labels each link once, the overlay row
// says how to pick one, and typing a label copies its address, which
// the overlay row then shows.
#[test]
fn typing_a_label_copies_its_links_address() {
    let mut head = linked_head();
    let mut selection = Some(b"old".to_vec());
    head.console
        .session
        .term_mut()
        .terminal
        .screen_mut()
        .select_word(0, 0);
    head.link_hints_key();
    assert!(head.hints.is_some());
    assert_eq!(labels(&head), [("a".into(), true), ("s".into(), true)]);
    assert_eq!(
        head.link_overlay().as_deref(),
        Some(crate::notice::words::LINK_HINTS)
    );
    assert!(
        head.hint_key(&sym('m'), false, &mut selection),
        "taken, ignored"
    );
    assert!(head.hints.is_some());
    assert!(head.hint_key(&sym('s'), false, &mut selection));
    assert_eq!(selection.as_deref(), Some(&b"x:b"[..]));
    assert!(head.hints.is_none());
    assert!(labels(&head).is_empty());
    assert_eq!(head.link_overlay().as_deref(), Some("Copied: x:b"));
    let screen = head.console.session.term().terminal.screen();
    assert_eq!(screen.selection_text(), None, "the selection is cleared");
    assert!(
        !head.hint_key(&sym('a'), false, &mut selection),
        "hints are off"
    );
    head.end_note();
    assert_eq!(head.link_overlay(), None);
}

// ADR-1002, section 7: with no link in the view no hints start, and the
// overlay row says so until the next key press or pointer movement.
#[test]
fn a_screen_with_no_links_starts_no_hints() {
    let mut head = linked_head();
    head.console.session.term_mut().terminal.input(b"\x1b[2J");
    head.link_hints_key();
    assert!(head.hints.is_none());
    assert_eq!(
        head.link_overlay().as_deref(),
        Some(crate::notice::words::NO_LINKS)
    );
    head.pointer_event(
        PointerEvent::Moved {
            x: 1,
            y: 1,
            held: None,
        },
        Mods::empty(),
        false,
        &mut None,
    );
    assert_eq!(head.link_overlay(), None, "a movement ends the note");
}

// ADR-1002, section 7: Escape ends hints with no copy, and so do the
// hints key again, a pointer click and a switch to another VT.
#[test]
fn hints_end_without_a_copy() {
    let mut head = linked_head();
    let mut selection = None;
    type End<'a> = &'a dyn Fn(&mut Head, &mut Option<Vec<u8>>);
    let ends: [End<'_>; 5] = [
        &|h, sel| {
            h.hint_key(&[0xff1b], false, sel);
        },
        &|h, sel| {
            h.hint_key(&sym('a'), true, sel);
        },
        &|h, _| h.link_hints_key(),
        &|h, sel| {
            let click = PointerEvent::Button {
                button: Button::Right,
                pressed: true,
                double_click: false,
            };
            h.pointer_event(click, Mods::empty(), false, sel);
        },
        &|h, _| h.set_visible(false),
    ];
    for (i, end) in ends.iter().enumerate() {
        head.link_hints_key();
        assert!(head.hints.is_some(), "end {i}: hints on");
        end(&mut head, &mut selection);
        assert!(head.hints.is_none(), "end {i}");
        assert!(labels(&head).is_empty(), "end {i}: the labels go");
        assert_eq!(head.link_overlay(), None, "end {i}: the row's line goes");
    }
    assert_eq!(selection, None, "nothing copied");
}

// ADR-1002, section 7: a switch to another console ends hints, and the
// console left keeps no label.
#[test]
fn a_console_switch_ends_hints() {
    let mut head = linked_head();
    head.link_hints_key();
    head.show(1, true);
    assert!(head.hints.is_none());
    let left = head
        .hidden
        .first()
        .map(|c| c.session.term().terminal.screen());
    assert!(left.is_some_and(|s| s.link_hints().is_empty()));
    assert!(left.is_some_and(|s| {
        s.frame(&vtium_term::Palette::default(), vtium_term::Age::NEVER)
            .overlay()
            .is_none()
    }));
}

// ADR-1002, section 7: a new grid, zoom or rotation ends hints.
#[test]
fn a_relayout_ends_hints() {
    let mut head = linked_head();
    head.link_hints_key();
    head.resize((40, 12));
    assert!(head.hints.is_none());
    assert!(labels(&head).is_empty());
    assert_eq!(head.link_overlay(), None);
}

// ADR-1002, section 7: a letter narrows the labels shown, and Backspace
// takes it back.
#[test]
fn letters_narrow_the_labels_and_backspace_takes_one_back() {
    let mut head = linked_head();
    let mut bytes = Vec::new();
    for i in 0..30 {
        bytes.extend(format!("\x1b]8;;x:{i}\x1b\\{i}\x1b]8;;\x1b\\ ").bytes());
    }
    head.console
        .session
        .term_mut()
        .terminal
        .input(b"\x1b[2J\x1b[H");
    head.console.session.term_mut().terminal.input(&bytes);
    head.link_hints_key();
    let mut selection = None;
    head.hint_key(&sym('s'), false, &mut selection);
    let shown: Vec<String> = labels(&head)
        .into_iter()
        .filter(|(_, s)| *s)
        .map(|(l, _)| l)
        .collect();
    assert_eq!(shown, ["sa", "ss", "sd", "sf"]);
    head.hint_key(&[0xff08], false, &mut selection);
    assert!(labels(&head).iter().all(|(_, s)| *s));
    assert_eq!(selection, None);
}

// ADR-1002, section 7: hints end when the shown console's session
// ends, under oneshot as well as at a restart.
#[test]
fn the_sessions_end_ends_hints() {
    for oneshot in [false, true] {
        let mut head = linked_head();
        head.link_hints_key();
        let id = head.console.id;
        head.exited(id, Duration::from_secs(60), oneshot);
        assert!(head.hints.is_none(), "oneshot {oneshot}");
        assert!(labels(&head).is_empty(), "oneshot {oneshot}");
        assert_eq!(head.link_overlay(), None, "oneshot {oneshot}");
    }
}
