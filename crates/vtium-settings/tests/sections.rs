//! vtium.conf's section writer (ADR-1403 D7, D8): each edit changes only
//! the lines it needs, edits a draft whatever the check says of it, and
//! refuses only what it cannot place; a new rule goes where what it names
//! puts it; a section is removed or renamed with what names it.

use vtium_settings::{
    FILE_MAX, Kind, LINE_MAX, Of, Problem, SectionEdit, Syntax, add_rule, add_section, move_rule,
    parse_sections, placement, reading, remove_rule, remove_section, rename_section, rule_lines,
    set_key, set_rule,
};

const FILE: &str = "\
font-size=12
version = 1

[look big]
font-name = monoid
font-size = 14   # the desk's

[display-group desk]
look = big

[rules]
display edid:AAA:0x0001:LARGE00001 -> desk
display * -> desk
input path:pci-0000:15:00.0-usb-0:3.3 -> desk   # my keyboard
input class:keyboard -> roaming
input * -> ignore
";

/// The lines of `a` and `b` that differ, as (line number, a's, b's).
fn changed(a: &str, b: &str) -> Vec<(usize, String, String)> {
    let a: Vec<&str> = a.split_inclusive('\n').collect();
    let b: Vec<&str> = b.split_inclusive('\n').collect();
    (0..a.len().max(b.len()))
        .filter_map(|i| {
            let (x, y) = (a.get(i).copied(), b.get(i).copied());
            (x != y).then(|| {
                (
                    i + 1,
                    x.unwrap_or("").to_owned(),
                    y.unwrap_or("").to_owned(),
                )
            })
        })
        .collect()
}

/// The rules of `text`, each as its line's text, as the writer numbers
/// them.
fn rules(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    rule_lines(text)
        .iter()
        .map(|n| lines.get(n - 1).copied().unwrap_or("").to_owned())
        .collect()
}

#[test]
fn a_look_s_key_is_set_in_place_with_its_comment_kept() {
    let out = set_key(FILE, Of::Look("big"), "font-size", Some("16")).expect("the edit");
    assert_eq!(
        changed(FILE, &out),
        [(
            6,
            "font-size = 14   # the desk's\n".to_owned(),
            "font-size = 16   # the desk's\n".to_owned()
        )]
    );
    let login = set_key(FILE, Of::Head("desk"), "login", Some("/bin/login -p")).expect("the edit");
    // a key the head does not set goes directly below its heading
    assert_eq!(
        login,
        FILE.replace(
            "[display-group desk]\n",
            "[display-group desk]\nlogin = /bin/login -p\n"
        )
    );
    let again = set_key(&login, Of::Head("desk"), "login", Some("/bin/sh -l")).expect("the edit");
    assert_eq!(changed(&login, &again).len(), 1);
    let unset = set_key(FILE, Of::Look("big"), "font-name", None).expect("the edit");
    assert_eq!(
        changed(FILE, &unset),
        [(
            5,
            "font-name = monoid\n".to_owned(),
            "#font-name = monoid\n".to_owned()
        )]
    );
    assert_eq!(
        set_key(FILE, Of::Look("big"), "vtlook", None).expect("nothing to unset"),
        FILE
    );
}

#[test]
fn the_writer_refuses_only_what_it_cannot_place() {
    let look = set_key(FILE, Of::Look("big"), "font-frits", Some("/x"));
    assert_eq!(
        look,
        Err(SectionEdit::BadKey {
            key: "font-frits".to_owned(),
            section: vtium_settings::keys::Level::Look
        })
    );
    let head = set_key(FILE, Of::Head("desk"), "font-size", Some("3"));
    assert_eq!(
        head,
        Err(SectionEdit::BadKey {
            key: "font-size".to_owned(),
            section: vtium_settings::keys::Level::Head
        })
    );
    // the refusal says where the key is set, as the section reader does
    let shown = |r: Result<String, SectionEdit>| r.err().map(|e| e.to_string());
    assert_eq!(
        shown(look).as_deref(),
        Some(
            "A look cannot set `font-frits`, because `font-frits` applies to every display group alike. Set `font-frits` at the top of vtium.conf, above the first section."
        )
    );
    assert_eq!(
        shown(head).as_deref(),
        Some(
            "The section of a display group cannot set `font-size`. A display group gets `font-size` from its look. Set `font-size` in the display group's `[look NAME]` section, or at the top of vtium.conf for every display group."
        )
    );
    assert_eq!(
        shown(set_key(FILE, Of::Head("desk"), "version", Some("1"))).as_deref(),
        Some("`version` must be at the top of vtium.conf, above the first section.")
    );
    assert_eq!(
        shown(set_key(FILE, Of::Head("desk"), "frob", Some("1"))).as_deref(),
        Some("This section has no key named \"frob\". Correct the spelling.")
    );
    assert_eq!(
        set_key(FILE, Of::Look("small"), "font-size", Some("3")),
        Err(SectionEdit::NoSection("small".to_owned()))
    );
    for bad in ["a #b", "two\nlines", ""] {
        assert!(
            matches!(
                set_key(FILE, Of::Look("big"), "font-name", Some(bad)),
                Err(SectionEdit::BadValue { .. })
            ),
            "{bad:?}"
        );
    }
    // a value out of bounds is written, and the check reports it
    let out = set_key(FILE, Of::Look("big"), "font-size", Some("9999")).expect("the edit");
    assert_eq!(
        changed(FILE, &out),
        [(
            6,
            "font-size = 14   # the desk's\n".to_owned(),
            "font-size = 9999   # the desk's\n".to_owned()
        )]
    );
    assert!(parse_sections(&out).is_err());
    // sections vtium reads only in part are edited all the same
    let broken = FILE.replace("look = big", "look = big\nfrob = 1");
    let out = set_key(&broken, Of::Look("big"), "font-size", Some("16")).expect("the edit");
    assert_eq!(changed(&broken, &out).len(), 1);
    let out = add_rule(&broken, "input * -> desk", None).expect("the edit");
    assert_eq!(rules(&out).len(), 6);
}

/// Where each new rule goes among `FILE`'s five rules: before the rule of
/// this number, 6 for after the last. A new rule goes just before the first
/// rule of its kind whose rank is lower, by ADR-1403 D8's ranks: one
/// device, a port, a graphics card, a model, a device name, a device type
/// or udev property, then the catch-all.
#[test]
fn a_new_rule_goes_where_what_it_names_puts_it() {
    let table: [(&str, usize); 10] = [
        // one device goes before the port rule `path`
        ("input serial:046d:c31c:ABC -> desk", 3),
        ("input bluetooth:aa:bb:cc:dd:ee:ff -> desk", 3),
        // a port goes after the port rule already there
        ("input path:pci-0000:15:00.0-usb-0:3.4 -> desk", 4),
        // a model and a device name go before the device type
        ("input id:046d:c31c -> roaming", 4),
        ("input name:Logitech* -> desk", 4),
        ("input udev:VTIUM_HEAD=desk -> desk", 5),
        ("input class:mouse -> roaming", 5),
        // a catch-all goes after the last rule of its kind
        ("input * -> roaming", 6),
        ("display connector:card0/DP-1 -> desk", 2),
        ("display card:pci-0000:03:00.0 -> desk", 2),
    ];
    let config = parse_sections(FILE).expect("valid").expect("a flow").config;
    for (rule, before) in table {
        let out = add_rule(FILE, rule, None).expect(rule);
        let mut want = rules(FILE);
        want.insert(before - 1, rule.to_owned());
        assert_eq!(rules(&out), want, "{rule}");
        assert_eq!(out.lines().count(), FILE.lines().count() + 1, "{rule}");
        let (kind, matcher) = rule_of(rule);
        assert_eq!(
            placement(&config.rules, kind, &matcher),
            before - 1,
            "{rule}"
        );
    }
    // with nothing of the sort to go before, a rule goes after the last
    let devices_only = "version = 1\n[display-group desk]\n[rules]\ninput path:a -> desk\n";
    let out = add_rule(devices_only, "input path:b -> desk", None).expect("the edit");
    assert_eq!(
        rules(&out),
        ["input path:a -> desk", "input path:b -> desk"]
    );
    let out = add_rule(devices_only, "display * -> desk", None).expect("the edit");
    assert_eq!(rules(&out), ["input path:a -> desk", "display * -> desk"]);
}

/// ADR-1403 D8's ranks among rules of one kind: a port before a graphics
/// card, a card before a model, a model before a device name, a name
/// before a device type or a udev property, and those before the
/// catch-all. Each new rule goes after every rule of its rank or higher.
#[test]
fn the_ranks_follow_d8_from_one_device_to_the_catch_all() {
    let file = "\
version = 1
[display-group desk]
[rules]
display edid:AAA:0x0001:S1 -> desk
display connector:card0/DP-1 -> desk
display card:card1 -> desk
display name:panel* -> desk
display * -> desk
input serial:046d:c31c:A -> desk
input path:usb-0:1 -> desk
input id:046d:c31c -> desk
input name:Logi* -> desk
input class:keyboard -> roaming
input * -> ignore
";
    let table: [(&str, usize); 10] = [
        ("display edid:BBB:0x0002:S2 -> desk", 2),
        ("display connector-path:mst:1-8 -> desk", 3),
        ("display card:card2 -> desk", 4),
        ("display name:other* -> desk", 5),
        ("input serial:046d:c31c:B -> desk", 7),
        ("input path:usb-0:2 -> desk", 8),
        ("input id:1234:5678 -> desk", 9),
        ("input name:Other* -> desk", 10),
        ("input udev:VTIUM_HEAD=desk -> desk", 11),
        ("input class:mouse -> roaming", 11),
    ];
    for (rule, before) in table {
        let out = add_rule(file, rule, None).expect(rule);
        let mut want = rules(file);
        want.insert(before - 1, rule.to_owned());
        assert_eq!(rules(&out), want, "{rule}");
    }
    // a graphics card ranks above a model: each goes before the other's
    // rule only when the other ranks lower
    let both = "version = 1\n[display-group desk]\n[rules]\ninput card:card0 -> desk\ninput id:046d:c31c -> desk\n";
    let out = add_rule(both, "input card:card1 -> desk", None).expect("card");
    assert_eq!(
        rules(&out),
        [
            "input card:card0 -> desk",
            "input card:card1 -> desk",
            "input id:046d:c31c -> desk"
        ]
    );
    let out = add_rule(both, "input id:1234:5678 -> desk", None).expect("id");
    assert_eq!(
        rules(&out),
        [
            "input card:card0 -> desk",
            "input id:046d:c31c -> desk",
            "input id:1234:5678 -> desk"
        ]
    );
    let swapped = "version = 1\n[display-group desk]\n[rules]\ninput id:046d:c31c -> desk\n";
    let out = add_rule(swapped, "input card:card1 -> desk", None).expect("card first");
    assert_eq!(
        rules(&out),
        ["input card:card1 -> desk", "input id:046d:c31c -> desk"]
    );
    // a match of several keys takes the rank of its most specific key
    let out = add_rule(file, "input path:usb-0:3 class:keyboard -> desk", None).expect("two keys");
    assert_eq!(rules(&out)[7], "input path:usb-0:3 class:keyboard -> desk");
}

/// The kind and match of a rule's text, read through a file that holds it.
fn rule_of(rule: &str) -> (Kind, vtium_settings::Match) {
    let text = format!("version = 1\n[display-group desk]\n[rules]\n{rule}\n");
    let config = parse_sections(&text)
        .expect("valid")
        .expect("a flow")
        .config;
    let r = config.rules.into_iter().next().expect("the rule");
    (r.kind, r.matcher)
}

#[test]
fn a_rule_goes_before_the_rule_it_is_told_to() {
    let out = add_rule(FILE, "input * -> desk", Some(1)).expect("the edit");
    assert_eq!(
        rules(&out).first().map(String::as_str),
        Some("input * -> desk")
    );
    let out = add_rule(FILE, "input * -> desk", Some(6)).expect("the edit");
    assert_eq!(
        rules(&out).last().map(String::as_str),
        Some("input * -> desk")
    );
    assert_eq!(
        add_rule(FILE, "input * -> desk", Some(7)),
        Err(SectionEdit::NoRule(7))
    );
    assert_eq!(
        add_rule(FILE, "input * -> desk", Some(0)),
        Err(SectionEdit::NoRule(0))
    );
    assert!(matches!(
        add_rule(FILE, "input * desk", None),
        Err(SectionEdit::BadRule(_))
    ));
    // a rule may send to a head the draft does not declare yet; a
    // catch-all goes after the last rule (ADR-1403 D8)
    let out = add_rule(FILE, "input * -> nowhere", None).expect("the edit");
    assert_eq!(
        rules(&out).get(5).map(String::as_str),
        Some("input * -> nowhere")
    );
}

#[test]
fn a_rule_is_replaced_moved_and_removed_on_its_own_line() {
    let out = set_rule(FILE, 3, "input path:pci-0000:15:00.0-usb-0:3.4 -> desk").expect("the edit");
    assert_eq!(
        changed(FILE, &out),
        [(
            14,
            "input path:pci-0000:15:00.0-usb-0:3.3 -> desk   # my keyboard\n".to_owned(),
            "input path:pci-0000:15:00.0-usb-0:3.4 -> desk   # my keyboard\n".to_owned()
        )]
    );
    let moved = move_rule(FILE, 5, 3).expect("the move");
    assert_eq!(
        rules(&moved),
        [
            "display edid:AAA:0x0001:LARGE00001 -> desk",
            "display * -> desk",
            "input * -> ignore",
            "input path:pci-0000:15:00.0-usb-0:3.3 -> desk   # my keyboard",
            "input class:keyboard -> roaming",
        ]
    );
    assert_eq!(
        moved,
        FILE.replace(
            "display * -> desk\ninput path",
            "display * -> desk\ninput * -> ignore\ninput path"
        )
        .replacen("roaming\ninput * -> ignore\n", "roaming\n", 1)
    );
    // a moved rule keeps its blanks and its comment
    let mine = "input path:pci-0000:15:00.0-usb-0:3.3 -> desk   # my keyboard\n";
    assert_eq!(
        move_rule(FILE, 3, 6).expect("the move"),
        FILE.replace(mine, "")
            .replace("input * -> ignore\n", &format!("input * -> ignore\n{mine}"))
    );
    let back = move_rule(&moved, 3, 6).expect("the move");
    assert_eq!(back, FILE);
    assert_eq!(move_rule(FILE, 2, 3).expect("no move"), FILE);
    assert_eq!(move_rule(FILE, 6, 1), Err(SectionEdit::NoRule(6)));
    let removed = remove_rule(FILE, 1).expect("the removal");
    assert_eq!(
        removed,
        FILE.replace("display edid:AAA:0x0001:LARGE00001 -> desk\n", "")
    );
    // removing the only rule naming a head is still a file vtium reads
    assert_eq!(
        remove_rule(FILE, 3).expect("the removal"),
        FILE.replace(
            "input path:pci-0000:15:00.0-usb-0:3.3 -> desk   # my keyboard\n",
            ""
        )
    );
}

#[test]
fn a_section_is_added_where_its_kind_goes() {
    let head = add_section(FILE, Of::Head("panel")).expect("the head");
    assert!(
        head.contains("look = big\n\n[display-group panel]\n\n[rules]\n"),
        "{head}"
    );
    let look = add_section(FILE, Of::Look("small")).expect("the look");
    assert!(
        look.contains("# the desk's\n\n[look small]\n\n[display-group desk]\n"),
        "{look}"
    );
    assert_eq!(
        add_section(FILE, Of::Head("desk")),
        Err(SectionEdit::Exists("desk".to_owned()))
    );
    for bad in ["roaming", "off", "focus", "a b", ""] {
        assert_eq!(
            add_section(FILE, Of::Head(bad)),
            Err(SectionEdit::BadName(bad.to_owned())),
            "{bad}"
        );
    }
    // a file with no section, as a copied kmscon.conf is, gains its
    // version with its first section
    let kmscon = "font-size=12\nbell\n";
    let out = add_section(kmscon, Of::Head("console")).expect("the head");
    assert_eq!(
        out,
        "font-size=12\nbell\nversion = 1\n\n[display-group console]\n"
    );
    let out = add_rule(kmscon, "input * -> roaming", None).expect("the rule");
    assert_eq!(
        out,
        "font-size=12\nbell\nversion = 1\n[rules]\ninput * -> roaming\n"
    );
}

#[test]
fn the_first_section_needs_a_version_line_the_reader_can_read() {
    for before in [
        "version=a\x01\0m\n",
        "version = 1 # \u{85}\n",
        "version\r=1\n",
    ] {
        let after = add_section(before, Of::Head("a")).expect("the head");
        assert!(reading(after.as_bytes()).errors.is_empty());
        assert_eq!(after, format!("{before}version = 1\n\n[display-group a]\n"));
    }
}

#[test]
fn the_version_line_limit_counts_the_comment_but_excludes_the_line_ending() {
    let start = "version\t= 1 # ";
    let limit = format!("{start}{}", "x".repeat(LINE_MAX - start.len()));
    for (extra, version) in [("", ""), ("x", "version = 1\r\n")] {
        let before = format!("\u{feff}{limit}{extra}\r\n");
        let after = add_rule(&before, "input * -> roaming", None).expect("the rule");
        assert!(reading(after.as_bytes()).errors.is_empty());
        assert_eq!(
            after,
            format!("{before}{version}[rules]\r\ninput * -> roaming\r\n")
        );
    }
}

// A bare `version` line is the flow's `version` line with no value, to
// the split, the writer and the reader alike: the reader names it an
// unknown version whether a section follows it or not, and the writer
// gives no second `version` line to a file that has it. The sections
// fuzz target found the reader once taking it for one of vtium's own
// keys, so a section the writer added made the file miss its version.
#[test]
fn a_bare_version_line_reads_the_same_with_a_section_after_it() {
    let before = "version\n";
    let after = add_section(before, Of::Look("a")).expect("the look");
    assert_eq!(after, "version\n\n[look a]\n");
    for text in [before, after.as_str()] {
        let problems: Vec<Problem> = reading(text.as_bytes())
            .errors
            .errors
            .into_iter()
            .map(|e| e.problem)
            .collect();
        assert!(
            matches!(problems.as_slice(), [Problem::UnknownVersion(v)] if v.raw().is_empty()),
            "{text:?}: {problems:?}"
        );
    }
    // inside a section, it is the top line misplaced, as `version = 1` is
    let inside = reading(b"version = 1\n[look a]\nversion\n");
    assert!(
        matches!(
            inside.errors.errors.as_slice(),
            [e] if e.problem == Problem::VersionInSection && e.line == Some(3)
        ),
        "{:?}",
        inside.errors.errors
    );
}

// The writer finds `[rules]` as the reader reads a heading, so blanks
// inside the brackets name the same section.
#[test]
fn a_section_goes_before_rules_however_its_heading_is_spaced() {
    let text = "version = 1\n[display-group desk]\n[ rules ]\ndisplay * -> desk\n";
    assert_eq!(
        add_section(text, Of::Head("panel")).expect("the head"),
        "version = 1\n[display-group desk]\n[display-group panel]\n\n[ rules ]\ndisplay * -> desk\n"
    );
    let no_rules = "version = 1\n[display-group desk]\n";
    assert_eq!(
        add_rule(no_rules, "display * -> desk", None).expect("the rule"),
        "version = 1\n[display-group desk]\n[rules]\ndisplay * -> desk\n"
    );
    let spaced = "version = 1\n[display-group desk]\n[\trules ]\n";
    assert_eq!(
        add_rule(spaced, "display * -> desk", None).expect("the rule"),
        "version = 1\n[display-group desk]\n[\trules ]\ndisplay * -> desk\n"
    );
    // a file holding a policy line alone gains its version with a section
    assert_eq!(
        add_section("policy = closed\n", Of::Head("desk")).expect("the head"),
        "policy = closed\nversion = 1\n\n[display-group desk]\n"
    );
}

const TWO: &str = "\
version = 1

[look big]
font-name = monoid

[display-group desk]
look = big
consoles = 2

[display-group panel]
look = big

# Each display and each input tries these rules.
[rules]
display edid:AAA:0x0001:LARGE00001 -> desk
display * -> panel
input class:keyboard -> desk   # the keyboard
";

#[test]
fn a_removed_head_keeps_its_rules_and_the_comments_before_the_next_heading() {
    let out = remove_section(TWO, Of::Head("panel")).expect("the edit");
    assert_eq!(
        out,
        TWO.replace("[display-group panel]\nlook = big\n\n", "")
    );
    assert_eq!(rules(&out)[1], "display * -> panel");
    // the check reports the rule that now sends nowhere
    assert!(parse_sections(&out).is_err());
    // and the rule is still the writer's to fix
    let fixed = set_rule(&out, 2, "display * -> desk").expect("the edit");
    assert!(parse_sections(&fixed).is_ok());
    assert_eq!(
        remove_section(TWO, Of::Head("nobody")),
        Err(SectionEdit::NoSection("nobody".to_owned()))
    );
}

// A last line with no newline that ends in a carriage return reads as
// the line without it, so the newline a line below it needs completes that
// carriage return, and the line still reads as it did.
#[test]
fn a_last_line_ending_in_a_carriage_return_gains_only_the_newline() {
    let out =
        add_rule("version = 1\r\nfont-size = 12\r", "display * -> desk", None).expect("the edit");
    assert_eq!(
        out,
        "version = 1\r\nfont-size = 12\r\n[rules]\r\ndisplay * -> desk\r\n"
    );
}

// vtium reads a text longer than FILE_MAX only up to the bound, so a line
// past it shows its error only once an edit brings it within the bound.
// The removal is still exact: the lines after the section stay byte for
// byte. The `sections` fuzz target once took that error for the edit's.
#[test]
fn a_section_removed_from_a_text_past_the_bound_leaves_the_rest_as_it_was() {
    let rest = "[guards]\nconsoles = 2\n[head\n";
    let mut text = String::from("[display-group desk]\n");
    while text.len() <= FILE_MAX {
        text.push_str("look = big\n");
    }
    text.push_str(rest);
    let unclosed = |t: &str| {
        reading(t.as_bytes())
            .errors
            .errors
            .iter()
            .any(|e| e.problem == Problem::Syntax(Syntax::UnclosedHeading))
    };
    assert!(!unclosed(&text), "the bound hides the line from the reader");
    let out = remove_section(&text, Of::Head("desk")).expect("the edit");
    assert_eq!(out, rest);
    assert!(unclosed(&out), "within the bound the line's error shows");
}

// A text with a head and no `version` line is a flow that misses its
// version, and the writer reads the whole text, so a look it adds goes
// before the head and gives the text no `version` line. The reader stops
// at FILE_MAX: while the head's line ends past the bound it sees no
// section and names no missing version, and once the look's heading sits
// within the bound it names the text's missing version. The `sections`
// fuzz target once took that error for the edit's.
#[test]
fn a_look_added_before_a_head_past_the_bound_shows_the_missing_version() {
    let mut top = String::new();
    while top.len() < FILE_MAX - 100 {
        top.push_str("# a comment\n");
    }
    let head = format!("[display-group a] # {}\n", "x".repeat(200));
    let text = format!("{top}{head}");
    let missing = |t: &str| {
        reading(t.as_bytes())
            .errors
            .errors
            .iter()
            .any(|e| e.problem == Problem::MissingVersion)
    };
    assert!(missing(&head), "a head with no version misses it");
    assert!(!missing(&text), "the bound hides the head from the reader");
    let out = add_section(&text, Of::Look("b")).expect("the edit");
    assert_eq!(out, format!("{top}[look b]\n\n{head}"));
    assert!(
        missing(&out),
        "within the bound the look's heading shows it"
    );
}

#[test]
fn a_removed_look_leaves_its_heads_naming_it() {
    let out = remove_section(TWO, Of::Look("big")).expect("the edit");
    assert_eq!(out, TWO.replace("[look big]\nfont-name = monoid\n\n", ""));
}

#[test]
fn a_renamed_head_takes_every_rule_that_sends_to_it() {
    let out = rename_section(TWO, Of::Head("desk"), "office").expect("the edit");
    assert_eq!(
        changed(TWO, &out),
        [
            (
                6,
                "[display-group desk]\n".to_owned(),
                "[display-group office]\n".to_owned()
            ),
            (
                15,
                "display edid:AAA:0x0001:LARGE00001 -> desk\n".to_owned(),
                "display edid:AAA:0x0001:LARGE00001 -> office\n".to_owned()
            ),
            (
                17,
                "input class:keyboard -> desk   # the keyboard\n".to_owned(),
                "input class:keyboard -> office   # the keyboard\n".to_owned()
            ),
        ]
    );
    assert!(parse_sections(&out).is_ok());
    assert_eq!(
        rename_section(TWO, Of::Head("desk"), "panel"),
        Err(SectionEdit::Exists("panel".to_owned()))
    );
    assert_eq!(
        rename_section(TWO, Of::Head("desk"), "roaming"),
        Err(SectionEdit::BadName("roaming".to_owned()))
    );
}

#[test]
fn a_renamed_look_takes_every_head_that_names_it() {
    let out = rename_section(TWO, Of::Look("big"), "large").expect("the edit");
    assert_eq!(
        changed(TWO, &out),
        [
            (3, "[look big]\n".to_owned(), "[look large]\n".to_owned()),
            (7, "look = big\n".to_owned(), "look = large\n".to_owned()),
            (11, "look = big\n".to_owned(), "look = large\n".to_owned()),
        ]
    );
}

#[test]
fn a_section_named_twice_is_not_the_writer_s_to_guess() {
    let twice = TWO.replace("[display-group panel]", "[display-group desk]");
    assert_eq!(
        remove_section(&twice, Of::Head("desk")),
        Err(SectionEdit::Ambiguous("desk".to_owned()))
    );
}

#[test]
fn a_rule_vtium_drops_is_still_numbered() {
    // rule 2 sends to a head no section declares, so vtium drops it; the
    // writer numbers it all the same, as the commands do
    let text = TWO.replace("display * -> panel", "display * -> gone");
    assert_eq!(rule_lines(&text), [15, 16, 17]);
    let out = remove_rule(&text, 2).expect("the edit");
    assert_eq!(
        rules(&out),
        [
            "display edid:AAA:0x0001:LARGE00001 -> desk",
            "input class:keyboard -> desk   # the keyboard"
        ]
    );
}

/// Whether vtium reads `text` with no error for a line too long.
fn reads_every_line(text: &str) -> bool {
    !vtium_settings::reading(text.as_bytes())
        .errors
        .errors
        .iter()
        .any(|e| e.problem == vtium_settings::Problem::LineTooLong)
}

/// `n` bytes of filler.
fn filler(n: usize) -> String {
    "x".repeat(n)
}

#[test]
fn a_key_s_line_vtium_would_not_read_for_its_length_is_refused() {
    let max = vtium_settings::LINE_MAX;
    // a new line `font-name = VALUE`, below the heading on line 2
    let text = "version = 1\n[look a]\n";
    let fits = filler(max - "font-name = ".len());
    let out = set_key(text, Of::Look("a"), "font-name", Some(&fits)).expect("a line of LINE_MAX");
    assert!(reads_every_line(&out));
    let over = filler(max + 1 - "font-name = ".len());
    assert_eq!(
        set_key(text, Of::Look("a"), "font-name", Some(&over)),
        Err(SectionEdit::LineTooLong {
            line: 3,
            bytes: max + 1
        })
    );
    // a value replaced in place keeps the comment after it, which counts,
    // and a carriage return before the newline does not
    let text = "version = 1\r\n[look a]\r\nfont-name = x   # mine\r\n";
    let fits = filler(max - "font-name = ".len() - "   # mine".len());
    let out = set_key(text, Of::Look("a"), "font-name", Some(&fits)).expect("a line of LINE_MAX");
    assert!(out.ends_with("   # mine\r\n"));
    assert!(reads_every_line(&out));
    let over = format!("{fits}x");
    assert_eq!(
        set_key(text, Of::Look("a"), "font-name", Some(&over)),
        Err(SectionEdit::LineTooLong {
            line: 3,
            bytes: max + 1
        })
    );
    // unsetting comments the line out, one byte longer
    let full = format!("version = 1\n[look a]\nfont-name = {}\n", filler(max - 12));
    assert!(reads_every_line(&full));
    assert_eq!(
        set_key(&full, Of::Look("a"), "font-name", None),
        Err(SectionEdit::LineTooLong {
            line: 3,
            bytes: max + 1
        })
    );
    let short = format!("version = 1\n[look a]\nfont-name = {}\n", filler(max - 13));
    let out = set_key(&short, Of::Look("a"), "font-name", None).expect("a line of LINE_MAX");
    assert!(reads_every_line(&out));
}

#[test]
fn a_rule_s_line_vtium_would_not_read_for_its_length_is_refused() {
    let max = vtium_settings::LINE_MAX;
    let text = "version = 1\n[display-group a]\n[rules]\ninput * -> a\n";
    let rule = |n: usize| format!("display * -> a # {}", filler(n - "display * -> a # ".len()));
    let out = add_rule(text, &rule(max), None).expect("a line of LINE_MAX");
    assert!(reads_every_line(&out));
    assert_eq!(
        add_rule(text, &rule(max + 1), None),
        Err(SectionEdit::LineTooLong {
            line: 5,
            bytes: max + 1
        })
    );
    // the writer trims the blanks around a rule, so they do not count
    assert!(add_rule(text, &format!("  {}  ", rule(max)), None).is_ok());
    // a rule replaced in place keeps the comment after it, which counts
    let text = "version = 1\n[display-group a]\n[rules]\ninput * -> a   # mine\n";
    let fits = rule(max - "   # mine".len());
    let out = set_rule(text, 1, &fits).expect("a line of LINE_MAX");
    assert!(reads_every_line(&out));
    assert_eq!(
        set_rule(text, 1, &format!("{fits}x")),
        Err(SectionEdit::LineTooLong {
            line: 4,
            bytes: max + 1
        })
    );
}

#[test]
fn a_rename_that_makes_a_line_too_long_for_vtium_is_refused() {
    let max = vtium_settings::LINE_MAX;
    // each line that names `a` is LINE_MAX long, so a longer name makes it
    // too long, and a name of the same length does not
    let pad = |line: &str| format!("{line} # {}", filler(max - line.len() - " # ".len()));
    let text = format!(
        "version = 1\n[look a]\n{}\n{}\n[rules]\n{}\n",
        pad("[display-group a]"),
        pad("look = a"),
        pad("display * -> a"),
    );
    assert!(reads_every_line(&text));
    let out = rename_section(&text, Of::Head("a"), "b").expect("the same length");
    assert!(reads_every_line(&out));
    assert_eq!(
        rename_section(&text, Of::Head("a"), "bb"),
        Err(SectionEdit::LineTooLong {
            line: 3,
            bytes: max + 1
        })
    );
    let rules_only = text.replacen(&pad("[display-group a]"), "[display-group a]", 1);
    assert_eq!(
        rename_section(&rules_only, Of::Head("a"), "bb"),
        Err(SectionEdit::LineTooLong {
            line: 6,
            bytes: max + 1
        })
    );
    assert_eq!(
        rename_section(&text, Of::Look("a"), "bb"),
        Err(SectionEdit::LineTooLong {
            line: 4,
            bytes: max + 1
        })
    );
    // the refusal names the line and what to do
    assert_eq!(
        rename_section(&text, Of::Look("a"), "bb")
            .err()
            .map(|e| e.to_string())
            .as_deref(),
        Some(
            "vtium-config leaves vtium.conf as it is. This change would make line 4 8193 bytes long. vtium does not read a line longer than 8192 bytes. Use a shorter value, rule or name. Or shorten the comment on that line with vtium config edit."
        )
    );
}
