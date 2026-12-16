//! The parser of vtium.conf's sections: each error named with its line,
//! and what a valid file says (ADR-1401 D3, D7; ADR-1403 D3).

use std::path::Path;

use vtium_settings::{PolicyFault, Problem, at, parse};

/// The invalid file of ADR-1401's figure: line 6 names `desc`, a head no
/// section declares.
const INVALID_FIGURE: &str = "\
version = 1
[display-group desk]
consoles = 2
[rules]
display * -> desk
input path:pci-0000:15:00.0-usb-0:3.3 -> desc
input class:keyboard -> roaming
";

#[test]
fn a_rule_naming_an_undefined_head_rejects_the_file_at_its_line() {
    let rejected = parse(INVALID_FIGURE).expect_err("a rule names an undefined head");
    assert_eq!(rejected.errors.len(), 1, "{:?}", rejected.errors);
    let error = &rejected.errors[0];
    assert_eq!(error.line, Some(6));
    assert!(matches!(&error.problem, Problem::UndefinedHead(name) if name.raw() == "desc"));
    assert_eq!(
        error.to_string(),
        "This rule sends devices to display group \"desc\", but the file has no display group of that name. Correct the name, or add a `[display-group NAME]` section for \"desc\"."
    );
}

// ADR-1401 D7's figure: the error at its file and line, as vtium.conf's
// reports read
#[test]
fn a_finding_is_shown_at_its_file_and_line_with_the_path_escaped() {
    let rejected = parse(INVALID_FIGURE).expect_err("a rule names an undefined head");
    let error = &rejected.errors[0];
    let heads = Path::new(vtium_settings::CONF_FILE);
    assert_eq!(
        at(heads, error.line(), error).to_string(),
        "/etc/vtium/vtium.conf:6: This rule sends devices to display group \"desc\", but the file has no display group of that name. Correct the name, or add a `[display-group NAME]` section for \"desc\"."
    );
    assert_eq!(
        at(heads, None, "absent").to_string(),
        "/etc/vtium/vtium.conf: absent"
    );
    let parsed = parse(
        "version = 1\n[display-group a]\n[rules]\ndisplay * -> a\ninput name:Keyboard -> a\n",
    )
    .expect("valid");
    let notes: Vec<String> = parsed
        .notes
        .iter()
        .map(|n| at(heads, Some(n.line()), n).to_string())
        .collect();
    assert_eq!(
        notes,
        [
            "/etc/vtium/vtium.conf:5: weak match: this rule matches by `id` or `name` alone, which any device can claim"
        ]
    );
    let odd = Path::new("/tmp/a\nb\u{1b}[2J\u{202e}c\\d\"e.conf");
    assert_eq!(
        at(odd, Some(2), "x").to_string(),
        "/tmp/a\\nb\\u{1b}[2J\\u{202e}c\\\\d\"e.conf:2: x"
    );
}

/// A file, the line its one error names, and a test of the error.
type Case = (&'static str, Option<usize>, fn(&Problem) -> bool);

/// An `edid:` match with an empty serial is refused, since two monitors of
/// one model would share it, and its message names the connector key to
/// match the display by instead, which another bad `edid:` match's does
/// not.
#[test]
fn an_edid_match_with_no_serial_is_refused_and_names_the_connector_key() {
    let message = |token: &str| {
        let text = format!("version = 1\n[display-group desk]\n[rules]\ndisplay {token} -> desk\n");
        match parse(&text) {
            Ok(p) => panic!("{text:?} parsed: {p:?}"),
            Err(r) => {
                assert_eq!(r.errors.len(), 1, "{text:?}: {:?}", r.errors);
                assert!(matches!(r.errors[0].problem, Problem::BadToken(_)));
                r.errors[0].problem.to_string()
            }
        }
    };
    let said = message("edid:RHT:0x1234:");
    assert!(said.contains("edid:RHT:0x1234:"), "{said}");
    assert!(said.contains("`connector:CARD/CONNECTOR`"), "{said}");
    assert!(said.contains("vtium-config flow"), "{said}");
    let other = message("edid:rht:0x1234:S");
    assert!(!other.contains("connector:"), "{other}");
}

/// Each kind of error D7 names, and the line it names.
#[test]
fn each_kind_of_error_is_named_at_its_line() {
    // a file with no section needs no version (ADR-1403 D3), so the empty
    // file and one with a comment alone hold no error
    let cases: &[Case] = &[
        ("[display-group a]\n", None, |p| {
            matches!(p, Problem::MissingVersion)
        }),
        ("# a comment\n[display-group a]\n", None, |p| {
            matches!(p, Problem::MissingVersion)
        }),
        ("version = 1\nversion = 1\n", Some(2), |p| {
            matches!(p, Problem::DuplicateKey("version"))
        }),
        ("version = 1\npolicy = x\n", Some(2), |p| {
            matches!(p, Problem::UnreadablePolicy(PolicyFault::Value(_)))
        }),
        (
            "version = 1\npolicy = open\npolicy = open\n",
            Some(3),
            |p| matches!(p, Problem::DuplicateKey("policy")),
        ),
        (
            "version = 1\n[display-group a]\npolicy = open\n",
            Some(3),
            |p| matches!(p, Problem::PolicyInSection),
        ),
        (
            "version = 2\n",
            Some(1),
            |p| matches!(p, Problem::UnknownVersion(v) if v.raw() == "2"),
        ),
        ("version = 1\n[display-group a]\nnonsense\n", Some(3), |p| {
            matches!(p, Problem::Syntax(_))
        }),
        ("version = 1\n[display-group a\n", Some(2), |p| {
            matches!(p, Problem::Syntax(_))
        }),
        (
            "version = 1\n[display-group a]\ncolour = red\n",
            Some(3),
            |p| matches!(p, Problem::UnknownKey(k) if k.raw() == "colour"),
        ),
        ("version = 1\n[display-group a]\nprofile\n", Some(3), |p| {
            matches!(p, Problem::Syntax(_))
        }),
        ("version = 1\n[screens]\n", Some(2), |p| {
            matches!(p, Problem::NotASection(_))
        }),
        (
            "version = 1\n[display-group a]\n[display-group a]\n",
            Some(3),
            |p| matches!(p, Problem::DuplicateHead(_)),
        ),
        ("version = 1\n[display-group roaming]\n", Some(2), |p| {
            matches!(p, Problem::ReservedName(_))
        }),
        ("version = 1\n[display-group off]\n", Some(2), |p| {
            matches!(p, Problem::ReservedName(_))
        }),
        ("version = 1\n[display-group a/b]\n", Some(2), |p| {
            matches!(p, Problem::BadName(_))
        }),
        (
            "version = 1\n[display-group a]\nlook = ../x\n",
            Some(3),
            |p| matches!(p, Problem::BadValue { key: "look", .. }),
        ),
        (
            "version = 1\n[display-group a]\nconsoles = 0\n",
            Some(3),
            |p| {
                matches!(
                    p,
                    Problem::OutOfRange {
                        key: "consoles",
                        ..
                    }
                )
            },
        ),
        (
            "version = 1\n[display-group a]\nconsoles = two\n",
            Some(3),
            |p| {
                matches!(
                    p,
                    Problem::BadValue {
                        key: "consoles",
                        ..
                    }
                )
            },
        ),
        (
            "version = 1\n[display-group a]\nwhen-display-lost = never\n",
            Some(3),
            |p| {
                matches!(
                    p,
                    Problem::BadValue {
                        key: "when-display-lost",
                        ..
                    }
                )
            },
        ),
        (
            "version = 1\n[display-group a]\nwhen-display-lost = hangup 4294967296\n",
            Some(3),
            |p| {
                matches!(
                    p,
                    Problem::OutOfRange {
                        key: "when-display-lost",
                        ..
                    }
                )
            },
        ),
        (
            "version = 1\n[display-group a]\nisolated = maybe\n",
            Some(3),
            |p| {
                matches!(
                    p,
                    Problem::BadValue {
                        key: "isolated",
                        ..
                    }
                )
            },
        ),
        (
            "version = 1\n[display-group a]\nconsoles = 2\nconsoles = 3\n",
            Some(4),
            |p| matches!(p, Problem::DuplicateKey("consoles")),
        ),
        ("version = 1\n[rules]\n[rules]\n", Some(3), |p| {
            matches!(p, Problem::DuplicateSection("rules"))
        }),
        ("version = 1\n[rules]\nscreen * -> off\n", Some(3), |p| {
            matches!(p, Problem::Syntax(_))
        }),
        ("version = 1\n[rules]\ndisplay * off\n", Some(3), |p| {
            matches!(p, Problem::Syntax(_))
        }),
        ("version = 1\n[rules]\ndisplay -> off\n", Some(3), |p| {
            matches!(p, Problem::Syntax(_))
        }),
        (
            "version = 1\n[rules]\ndisplay * class:key -> off\n",
            Some(3),
            |p| matches!(p, Problem::Syntax(_)),
        ),
        (
            "version = 1\n[rules]\ndisplay * -> roaming\n",
            Some(3),
            |p| {
                matches!(
                    p,
                    Problem::WrongKind {
                        target: "roaming",
                        ..
                    }
                )
            },
        ),
        (
            "version = 1\n[rules]\ndisplay * -> ignore\n",
            Some(3),
            |p| {
                matches!(
                    p,
                    Problem::WrongKind {
                        target: "ignore",
                        ..
                    }
                )
            },
        ),
        ("version = 1\n[rules]\ninput * -> off\n", Some(3), |p| {
            matches!(p, Problem::WrongKind { target: "off", .. })
        }),
        (
            "version = 1\n[rules]\ninput colour:red -> roaming\n",
            Some(3),
            |p| matches!(p, Problem::UnknownMatchKey(_)),
        ),
        (
            "version = 1\n[rules]\ninput keyboard -> roaming\n",
            Some(3),
            |p| matches!(p, Problem::UnknownMatchKey(_)),
        ),
        (
            "version = 1\n[rules]\ninput class:printer -> roaming\n",
            Some(3),
            |p| matches!(p, Problem::BadToken(_)),
        ),
        (
            "version = 1\n[rules]\ninput id:zzzz:0001 -> roaming\n",
            Some(3),
            |p| matches!(p, Problem::BadToken(_)),
        ),
        (
            "version = 1\n[rules]\ndisplay edid:aaa:0x1:S -> off\n",
            Some(3),
            |p| matches!(p, Problem::BadToken(_)),
        ),
        (
            "version = 1\n[rules]\ninput serial:aaaa:0002 -> roaming\n",
            Some(3),
            |p| matches!(p, Problem::BadToken(_)),
        ),
        (
            "version = 1\n[rules]\ninput udev:=x -> roaming\n",
            Some(3),
            |p| matches!(p, Problem::BadToken(_)),
        ),
        (
            "version = 1\n[rules]\ndisplay connector:DP-8 -> off\n",
            Some(3),
            |p| matches!(p, Problem::BadToken(_)),
        ),
        (
            "version = 1\n[rules]\ninput path: -> roaming\n",
            Some(3),
            |p| matches!(p, Problem::BadToken(_)),
        ),
        (
            "version = 1\n[rules]\ninput name:a name:b name:c name:d name:e name:f name:g name:h name:i -> roaming\n",
            Some(3),
            |p| matches!(p, Problem::TooManyTokens),
        ),
    ];
    for (text, line, problem) in cases {
        let rejected = match parse(text) {
            Ok(p) => panic!("{text:?} parsed: {p:?}"),
            Err(r) => r,
        };
        assert_eq!(rejected.errors.len(), 1, "{text:?}: {:?}", rejected.errors);
        assert_eq!(rejected.errors[0].line, *line, "{text:?}");
        assert!(
            problem(&rejected.errors[0].problem),
            "{text:?}: {:?}",
            rejected.errors[0]
        );
    }
}

#[test]
fn a_file_past_a_bound_names_its_line() {
    let long = format!(
        "version = 1\n[rules]\n# {}\n",
        "x".repeat(vtium_settings::LINE_MAX)
    );
    let r = parse(&long).expect_err("a line past LINE_MAX");
    assert_eq!(
        (r.errors[0].line, &r.errors[0].problem),
        (Some(3), &Problem::LineTooLong)
    );

    let mut heads = String::from("version = 1\n");
    for i in 0..=vtium_settings::HEADS_MAX {
        heads.push_str(&format!("[display-group h{i}]\n"));
    }
    let r = parse(&heads).expect_err("a head past HEADS_MAX");
    assert_eq!(r.errors.len(), 1);
    assert_eq!(r.errors[0].line, Some(vtium_settings::HEADS_MAX + 2));
    assert_eq!(r.errors[0].problem, Problem::TooManyHeads);

    let mut rules = String::from("version = 1\n[rules]\n");
    for _ in 0..=vtium_settings::RULES_MAX {
        rules.push_str("input * -> roaming\n");
    }
    let r = parse(&rules).expect_err("a rule past RULES_MAX");
    assert_eq!(r.errors.len(), 1);
    assert_eq!(r.errors[0].line, Some(vtium_settings::RULES_MAX + 3));
    assert_eq!(r.errors[0].problem, Problem::TooManyRules);
}

#[test]
fn every_error_of_a_file_is_named_with_its_line_in_order() {
    let text = "\
version = 1
[display-group desk]
consoles = 0
[rules]
display * -> nowhere
input class:printer -> roaming
[display-group desk]
";
    let r = parse(text).expect_err("four errors");
    let lines: Vec<_> = r.errors.iter().map(|e| e.line).collect();
    assert_eq!(
        lines,
        [Some(3), Some(5), Some(6), Some(7)],
        "{:?}",
        r.errors
    );
    assert!(matches!(&r.errors[1].problem, Problem::UndefinedHead(n) if n.raw() == "nowhere"));
}

#[test]
fn errors_past_the_bound_are_counted() {
    let mut text = String::from("version = 1\n[rules]\n");
    for _ in 0..vtium_settings::ERRORS_MAX + 5 {
        text.push_str("nonsense\n");
    }
    let r = parse(&text).expect_err("every line an error");
    assert_eq!(r.errors.len(), vtium_settings::ERRORS_MAX);
    assert_eq!(r.more, 5);
}

#[test]
fn text_an_error_quotes_is_escaped_and_cut() {
    // a bidirectional override passes the file checks, being no control
    // character, and the error shows it escaped
    let r = parse("version = 1\n[display-group a\u{202e}b]\n").expect_err("a bad name");
    let shown = r.errors[0].to_string();
    assert!(shown.contains("\"a\\u{202e}b\""), "{shown}");
    assert!(!shown.contains('\u{202e}'), "{shown}");

    let long = "n".repeat(200);
    let r =
        parse(&format!("version = 1\n[display-group {long}]\n")).expect_err("a name past NAME_MAX");
    let shown = r.errors[0].to_string();
    let quoted = format!("\"{}...\"", "n".repeat(vtium_settings::QUOTE_MAX));
    assert!(shown.contains(&quoted), "{shown}");
}

/// The example file of ADR-1401 D3.
const EXAMPLE: &str = "\
# /etc/vtium/vtium.conf for the machine under Evidence; the EDID values are illustrative
version = 1

[look desk]
font-name = desk

[look small]
font-name = small

[display-group desk]
look = desk

[display-group panel]
look = small
consoles = 2
when-display-lost = hangup 30s

[rules]
display edid:AAA:0x0001:LARGE00001 -> desk
display edid:BBB:0x0002:SMALL00001 -> panel
input path:pci-0000:15:00.0-usb-0:3.3 -> desk
input path:pci-0000:15:00.0-usb-0:3.4.4 -> desk
input path:pci-0000:15:00.0-usb-0:3.2 -> panel
input path:pci-0000:15:00.0-usb-0:3.4.2 -> roaming
# needs the example udev rule that sets VTIUM_HEAD (D4)
input udev:VTIUM_HEAD=panel -> panel
display * -> desk
input class:keyboard -> roaming
input class:mouse -> roaming
# no class:key rule, unlike the shipped rules: media-key devices stay closed
input * -> ignore
";

#[test]
fn the_records_example_file_is_valid_and_reads_every_key() {
    use vtium_settings::{Edid, Kind, Match, Target, Token, WhenDisplayLost};
    let parsed = parse(EXAMPLE).expect("the record's example is valid");
    assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
    assert!(parsed.notes.is_empty(), "{:?}", parsed.notes);
    let c = parsed.config;
    let names: Vec<_> = c.heads.iter().map(|h| h.name.as_str()).collect();
    assert_eq!(names, ["desk", "panel"]);
    assert_eq!(c.heads[0].look, "desk");
    assert_eq!(
        (c.heads[0].consoles, c.heads[0].when_display_lost),
        (1, WhenDisplayLost::Keep)
    );
    assert_eq!(c.heads[1].look, "small");
    assert_eq!(
        (c.heads[1].consoles, c.heads[1].when_display_lost),
        (2, WhenDisplayLost::HangupAfter(30))
    );
    assert_eq!(c.rules.len(), 11);
    assert_eq!(c.rules[0].line, 19);
    assert_eq!(c.rules[0].kind, Kind::Display);
    assert_eq!(
        c.rules[0].matcher,
        Match::All(vec![Token::Edid(Edid {
            maker: "AAA".into(),
            product: 1,
            serial: "LARGE00001".into(),
        })])
    );
    assert_eq!(c.rules[0].target, Target::Head(0));
    assert_eq!(c.rules[4].target, Target::Head(1));
    assert_eq!(c.rules[5].target, Target::Roaming);
    assert_eq!(
        c.rules[6].matcher,
        Match::All(vec![Token::Udev {
            name: "VTIUM_HEAD".into(),
            value: "panel".into(),
        }])
    );
    assert_eq!(c.rules[10].target, Target::Ignore);
}

#[test]
fn blanks_and_comments_are_dropped() {
    let text = "  # lead\n\tversion\t=\t1   # the format\n\n[ head  a ]\n  consoles=3\t#three\n[rules]\n display\t*  ->   a # all\n";
    let c = parse(text).expect("valid").config;
    assert_eq!(c.heads[0].name, "a");
    assert_eq!(c.heads[0].consoles, 3);
    assert_eq!(c.rules[0].line, 7);
}

#[test]
fn a_rule_may_name_a_head_declared_after_it() {
    let c = parse("version = 1\n[rules]\ndisplay * -> late\n[display-group late]\n")
        .expect("valid")
        .config;
    assert_eq!(c.rules[0].target, vtium_settings::Target::Head(0));
}

#[test]
fn when_display_lost_takes_seconds_or_a_suffix() {
    use vtium_settings::WhenDisplayLost;
    for (value, want) in [
        ("keep", WhenDisplayLost::Keep),
        ("hangup", WhenDisplayLost::Hangup),
        ("hangup 30", WhenDisplayLost::HangupAfter(30)),
        ("hangup 30s", WhenDisplayLost::HangupAfter(30)),
        ("hangup   5m", WhenDisplayLost::HangupAfter(300)),
        ("hangup 1h", WhenDisplayLost::HangupAfter(3600)),
        ("hangup 0", WhenDisplayLost::HangupAfter(0)),
    ] {
        let text = format!("version = 1\n[display-group a]\nwhen-display-lost = {value}\n");
        let c = parse(&text)
            .unwrap_or_else(|e| panic!("{value}: {e:?}"))
            .config;
        assert_eq!(c.heads[0].when_display_lost, want, "{value}");
    }
    for value in [
        "hangup 5x",
        "hangup 1 2",
        "hangup s",
        "hangup -1",
        "keep 5",
        "hangup 1193047h",
    ] {
        let text = format!("version = 1\n[display-group a]\nwhen-display-lost = {value}\n");
        assert!(parse(&text).is_err(), "{value} parsed");
    }
}

#[test]
fn consoles_past_the_cap_get_the_cap_with_a_warning() {
    use vtium_settings::{CONSOLES_MAX, Warning};
    for value in ["51", "99999999999999999999"] {
        let p = parse(&format!(
            "version = 1\n[display-group a]\nconsoles = {value}\n"
        ))
        .expect("valid");
        assert_eq!(p.config.heads[0].consoles, CONSOLES_MAX);
        assert_eq!(p.warnings, [Warning::ConsolesCapped { line: 3 }]);
    }
    let p = parse("version = 1\n[display-group a]\nconsoles = 50\n").expect("valid");
    assert_eq!(p.config.heads[0].consoles, 50);
    assert!(p.warnings.is_empty());
}

#[test]
fn a_rule_an_earlier_one_shadows_is_a_warning() {
    use vtium_settings::Warning;
    let text = "\
version = 1
[display-group a]
[rules]
input class:keyboard -> a
input class:keyboard name:Numpad -> roaming
display * -> a
display edid:AAA:0x0001:X -> off
input name:Numpad -> ignore
";
    let p = parse(text).expect("valid");
    assert_eq!(
        p.warnings,
        [
            Warning::Shadowed { line: 5, by: 4 },
            Warning::Shadowed { line: 7, by: 6 },
        ]
    );
}

#[test]
fn input_sent_to_a_head_by_id_or_name_alone_is_a_note() {
    use vtium_settings::Note;
    let text = "\
version = 1
[display-group kiosk]
isolated = yes
[rules]
input id:aaaa:0001 -> kiosk
input name:Keyboard* id:aaaa:0002 -> kiosk
input id:aaaa:0003 path:pci-0000:15:00.0-usb-0:3.3 -> kiosk
input name:Token -> roaming
";
    let p = parse(text).expect("valid");
    assert!(p.warnings.is_empty(), "{:?}", p.warnings);
    assert_eq!(
        p.notes,
        [Note::WeakMatch { line: 5 }, Note::WeakMatch { line: 6 }]
    );
}

#[test]
fn the_keys_that_need_udevs_database_are_listed_by_line() {
    let text = "\
version = 1
[display-group a]
[rules]
input path:pci-0000:15:00.0-usb-0:3.3 serial:aaaa:0002:N -> a
input class:keyboard name:K id:aaaa:0001 bluetooth:aa:bb -> a
display card:pci-* -> a
display connector:pci-0000:03:00.0/DP-* edid:AAA:0x0001:S connector-path:mst:1-2 -> a
input udev:VTIUM_HEAD=a -> a
";
    let c = parse(text).expect("valid").config;
    assert_eq!(c.needs_udev(), [(4, "path"), (4, "serial"), (8, "udev")]);
}

#[test]
fn a_head_keeps_its_login_as_written() {
    let c = parse("version = 1\n[display-group a]\nlogin = /sbin/agetty -o '-p -- \\u' $TERM\n")
        .expect("valid")
        .config;
    assert_eq!(
        c.heads[0].login.as_deref(),
        Some("/sbin/agetty -o '-p -- \\u' $TERM")
    );
}

#[test]
fn the_errors_kept_are_the_first_by_line() {
    // the undefined head is found only once every head is known, after
    // the errors of every later line
    let mut text = String::from("version = 1\n[rules]\ninput * -> nowhere\n");
    for _ in 0..vtium_settings::ERRORS_MAX + 6 {
        text.push_str("nonsense\n");
    }
    let r = parse(&text).expect_err("errors");
    assert_eq!(r.errors.len(), vtium_settings::ERRORS_MAX);
    assert_eq!(r.more, 7);
    assert_eq!(r.errors[0].line, Some(3));
    assert!(matches!(&r.errors[0].problem, Problem::UndefinedHead(n) if n.raw() == "nowhere"));
    let lines: Vec<_> = r.errors.iter().map(|e| e.line).collect();
    let mut sorted = lines.clone();
    sorted.sort();
    assert_eq!(lines, sorted);
    assert_eq!(lines.last(), Some(&Some(vtium_settings::ERRORS_MAX + 2)));
}

#[test]
fn warnings_and_notes_past_the_bound_are_counted() {
    use vtium_settings::{ERRORS_MAX, Note, Warning};
    let mut text = String::from("version = 1\n[display-group a]\n[rules]\ninput * -> a\n");
    for i in 0..ERRORS_MAX + 3 {
        // shadowed by line 4, and a weak match: one warning and one note
        text.push_str(&format!("input name:k{i} -> a\n"));
    }
    let p = parse(&text).expect("valid");
    assert_eq!(p.warnings.len(), ERRORS_MAX);
    assert_eq!(p.more_warnings, 3);
    assert_eq!(p.warnings[0], Warning::Shadowed { line: 5, by: 4 });
    assert_eq!(p.notes.len(), ERRORS_MAX);
    assert_eq!(p.more_notes, 3);
    assert_eq!(p.notes[0], Note::WeakMatch { line: 5 });
}

/// The first error's text for a file of `version = 1` then `lines`.
fn first_error(lines: &str) -> String {
    let rejected = parse(&format!("version = 1\n{lines}")).expect_err("an error");
    rejected.errors[0].to_string()
}

// An error saying what to change lists what the key takes, from the
// parser's own tables.
#[test]
fn an_error_lists_what_its_key_takes() {
    let isolated = first_error("[display-group a]\nisolated = maybe\n[rules]\ndisplay * -> a\n");
    assert!(
        isolated.ends_with("Change the value to one of `yes`, `no`."),
        "{isolated}"
    );
    let lost =
        first_error("[display-group a]\nwhen-display-lost = never\n[rules]\ndisplay * -> a\n");
    assert!(
        lost.ends_with("Change the value to one of `keep`, `hangup`, `hangup DURATION`."),
        "{lost}"
    );
    let policy = first_error("policy = maybe\n[display-group a]\n");
    assert!(
        policy.ends_with("Change the value to one of `open`, `closed`."),
        "{policy}"
    );
    let range = first_error("[display-group a]\nconsoles = 0\n");
    assert!(range.ends_with("`consoles` takes 1 or more."), "{range}");
    let key = first_error("[display-group a]\n[rules]\ndisplay frob:x -> a\n");
    assert!(key.contains("Use one of `path`, `serial`, "), "{key}");
    let class = first_error("[display-group a]\n[rules]\ninput class:toaster -> a\n");
    assert!(class.contains("Use one of `keyboard`, "), "{class}");
    let serial = first_error("[display-group a]\n[rules]\ninput serial:zz -> a\n");
    assert!(
        serial.ends_with("Write the match as `serial:VENDOR:PRODUCT:SERIAL`."),
        "{serial}"
    );
}

// Each token form is written for its own key, in KEYS' order.
#[test]
fn each_token_form_starts_with_its_key() {
    for (key, form) in vtium_settings::Token::KEYS
        .iter()
        .zip(vtium_settings::Token::FORMS)
    {
        assert!(form.starts_with(&format!("{key}:")), "{key}: {form}");
    }
}

// ADR-1520 D8: for one release vtium reads `[head NAME]`, the old
// spelling of a display group's heading, as `[display-group NAME]`. The
// file stays valid, and a note on the heading's line names the new
// spelling. The note does not count against the file, as the note on an
// old key name does not.
#[test]
fn an_old_display_group_heading_reads_as_the_new_one_with_a_note() {
    let old = parse("version = 1\n[head desk]\nconsoles = 2\n[rules]\ndisplay * -> desk\n")
        .expect("the old heading reads");
    let new =
        parse("version = 1\n[display-group desk]\nconsoles = 2\n[rules]\ndisplay * -> desk\n")
            .expect("the new heading reads");
    assert_eq!(old.config, new.config);
    assert!(new.warnings.is_empty(), "{:?}", new.warnings);
    assert!(new.notes.is_empty(), "{:?}", new.notes);
    assert!(old.warnings.is_empty(), "{:?}", old.warnings);
    assert_eq!(old.notes.len(), 1, "{:?}", old.notes);
    let note = &old.notes[0];
    assert_eq!(note.line(), 2);
    assert_eq!(
        note.to_string(),
        "[head desk] is the old name of this section. vtium reads it as [display-group desk]. Write [display-group desk]."
    );
}

// ADR-1520 D8: the old and the new heading name one display group, so a
// file that holds both for one name declares that display group twice.
#[test]
fn an_old_and_a_new_heading_of_one_name_are_a_duplicate() {
    for text in [
        "version = 1\n[head desk]\n[display-group desk]\n",
        "version = 1\n[display-group desk]\n[head desk]\n",
    ] {
        let rejected = parse(text).expect_err("one display group declared twice");
        assert_eq!(rejected.errors.len(), 1, "{text}: {:?}", rejected.errors);
        assert_eq!(rejected.errors[0].line, Some(3), "{text}");
        assert!(
            matches!(&rejected.errors[0].problem, Problem::DuplicateHead(n) if n.raw() == "desk"),
            "{text}: {:?}",
            rejected.errors
        );
    }
}

// ADR-1520 D8: `head-consoles-max`, the old spelling of
// `display-group-consoles-max`, names the new key for one release.
#[test]
fn the_old_console_cap_key_names_the_new_one() {
    use vtium_settings::keys;
    assert_eq!(
        keys::DISPLAY_GROUP_CONSOLES_MAX.name,
        "display-group-consoles-max"
    );
    let (old, key) = keys::renamed("head-consoles-max").expect("an old spelling");
    assert_eq!(old, "head-consoles-max");
    assert_eq!(key.name, "display-group-consoles-max");
    assert!(keys::find("head-consoles-max").is_none());
}
