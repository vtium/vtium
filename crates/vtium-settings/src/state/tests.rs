use super::*;

fn sample() -> State {
    State {
        tty: "tty2".into(),
        pid: 812,
        supervisor: "systemd".into(),
        policy: "open".into(),
        runs: "survivors".into(),
        line: Some("vtium.conf has errors on lines 4 and 9.".into()),
        active_head: Some("desk".into()),
        displays: vec![Device {
            name: "DP-1".into(),
            keys: vec!["connector:card0/DP-1".into(), "card:card0".into()],
            by: "rule".into(),
            rule_line: Some(12),
            went: "head".into(),
            head: Some("desk".into()),
        }],
        inputs: vec![Device {
            name: "AT \"Translated\" keyboard\t\u{1}".into(),
            keys: vec!["class:keyboard".into()],
            by: "anti-lockout".into(),
            rule_line: None,
            went: "roaming".into(),
            head: None,
        }],
        guards: vec![Guard {
            guard: "anti-lockout".into(),
            devices: vec!["AT \"Translated\" keyboard\t\u{1}".into()],
        }],
        heads: vec![Head {
            name: "desk".into(),
            displays: vec!["DP-1".into()],
            keyboards: vec!["AT \"Translated\" keyboard\t\u{1}".into()],
        }],
    }
}

// The file vtium writes reads back as the state it wrote, quotes and
// control characters in a device's name included, on one line.
#[test]
fn a_state_file_reads_back_as_the_state_vtium_wrote() {
    let state = sample();
    let json = state.json();
    assert!(json.ends_with('\n'));
    assert_eq!(json.lines().count(), 1, "{json}");
    assert!(
        json.contains("\\\"Translated\\\" keyboard\\t\\u0001"),
        "{json}"
    );
    assert_eq!(State::read(&json), Ok(state));
    assert_eq!(State::read(&State::default().json()), Ok(State::default()));
}

// A later vtium may add keys and words: a reader passes over a key it does
// not know and keeps a word as it came, but refuses a version it does not
// know, a file that is no JSON, and one that lacks what it must have.
#[test]
fn a_reader_keeps_what_a_later_vtium_adds_and_refuses_another_version() {
    let mut value = sample().value();
    value.set("later", Value::Array(vec![Value::Bool(true)]));
    value.set("runs", Value::Str("someday".into()));
    let read = State::read(&value.to_string()).unwrap();
    assert_eq!(read.runs, "someday");
    assert_eq!(read.displays, sample().displays);

    let mut two = sample().value();
    two.set("version", Value::Number(2));
    assert_eq!(
        State::read(&two.to_string()),
        Err(Unread::Version("2".into()))
    );
    let mut no_pid = sample().value();
    no_pid.set("pid", Value::Str("812".into()));
    assert_eq!(
        State::read(&no_pid.to_string()),
        Err(Unread::Missing("pid"))
    );
    assert_eq!(
        State::read("{\"tty\":\"tty2\"}"),
        Err(Unread::Missing("version"))
    );
    for bad in ["", "{", "{\"version\":1", "[1,]", "{\"version\":1}x"] {
        assert_eq!(State::read(bad), Err(Unread::NotJson), "{bad:?}");
    }
    let long = format!("{{\"version\":1,\"pad\":\"{}\"}}", "x".repeat(BYTES_MAX));
    assert_eq!(State::read(&long), Err(Unread::NotJson));
}

// The JSON reader takes what JSON allows and nothing else: escapes and
// surrogate pairs, whole numbers, white space between tokens, and no
// leading zero, fraction, raw control character or nesting past its
// bound.
#[test]
fn the_json_reader_takes_json_and_refuses_the_rest() {
    assert_eq!(
        Value::parse(
            " { \"a\" : [ null , true , false , -12 , \"\\u00e9\\ud83d\\ude00\\/\\n\" ] } "
        ),
        Some(Value::Object(vec![(
            "a".into(),
            Value::Array(vec![
                Value::Null,
                Value::Bool(true),
                Value::Bool(false),
                Value::Number(-12),
                Value::Str("é😀/\n".into()),
            ])
        )]))
    );
    assert_eq!(Value::parse("0"), Some(Value::Number(0)));
    for bad in [
        "01",
        "1.5",
        "1e3",
        "-",
        "\"\u{1}\"",
        "\"\\x\"",
        "\"\\ud83d\"",
        "\"\\ud83dx\"",
        "{a:1}",
        "{\"a\" 1}",
        "nul",
        "99999999999999999999",
    ] {
        assert_eq!(Value::parse(bad), None, "{bad:?}");
    }
    let deep = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
    assert!(Value::parse(&deep(DEPTH_MAX)).is_some());
    assert_eq!(Value::parse(&deep(DEPTH_MAX + 1)), None);
}

// set replaces every member of its name with one, in the first one's
// place, and adds a member that is not there at the end.
#[test]
fn set_replaces_a_member_or_adds_it() {
    let mut v = Value::parse("{\"a\":1,\"b\":2,\"a\":3}").unwrap();
    v.set("a", Value::Number(9));
    v.set("c", Value::Null);
    assert_eq!(v.to_string(), "{\"a\":9,\"b\":2,\"c\":null}");
    assert_eq!(v.get("a"), Some(&Value::Number(9)));
}

// A display's keys and an input's keys come the strongest first.
#[test]
fn a_device_s_match_keys_come_the_strongest_first() {
    let mut display = Identity::display();
    display.card = Some("card0".into());
    display.connector = Some("DP-1".into());
    display.connector_path = Some("pci-0000:00:02.0-card0-DP-1".into());
    assert_eq!(
        match_keys(&display),
        [
            "connector-path:pci-0000:00:02.0-card0-DP-1",
            "connector:card0/DP-1",
            "card:card0"
        ]
    );
    let mut input = Identity::input().with_class(Class::Keyboard);
    input.path = Some("platform-i8042-serio-0".into());
    input.id = Some((0x1, 0x1));
    assert_eq!(
        match_keys(&input),
        [
            "path:platform-i8042-serio-0",
            "id:0001:0001",
            "class:keyboard"
        ]
    );
}

// A display whose EDID has no serial offers no `edid:` key, since two
// monitors of one model would share it and a rule cannot name one of
// them; its connector names it in its place. One with a serial offers
// the EDID key first.
#[test]
fn a_display_whose_edid_has_no_serial_offers_its_connector_and_no_edid_key() {
    let mut display = Identity::display();
    display.card = Some("pci-0000:00:01.0".into());
    display.connector = Some("Virtual-1".into());
    display.edid = Some(crate::Edid {
        maker: "RHT".into(),
        product: 0x1234,
        serial: String::new(),
    });
    assert_eq!(
        match_keys(&display),
        [
            "connector:pci-0000:00:01.0/Virtual-1",
            "card:pci-0000:00:01.0"
        ]
    );
    if let Some(e) = display.edid.as_mut() {
        e.serial = "S1".into();
    }
    assert_eq!(
        match_keys(&display).first().map(String::as_str),
        Some("edid:RHT:0x1234:S1")
    );
}

// A display whose EDID a rule cannot hold offers no `edid:` key either,
// and goes by its connector. A serial with a blank would split the rule's
// match into two tokens: `LARGE 2` makes the reader refuse the rule, and
// `S card:*` makes it read a second token that matches every display. The
// reader refuses a line with a control character in it, and a maker id
// that is not three capital letters, as vtium-platform reads the letter
// values 0 and 27 to 31. A `#` inside a word is part of the word, so a
// serial may hold one.
#[test]
fn a_display_whose_edid_a_rule_cannot_hold_offers_its_connector_and_no_edid_key() {
    let display = |maker: &str, serial: &str| {
        let mut display = Identity::display();
        display.card = Some("pci-0000:00:01.0".into());
        display.connector = Some("Virtual-1".into());
        display.edid = Some(crate::Edid {
            maker: maker.into(),
            product: 0x1234,
            serial: serial.into(),
        });
        display
    };
    for (maker, serial) in [
        ("RHT", "LARGE 2"),
        ("RHT", "S card:*"),
        ("RHT", "S\t1"),
        ("RHT", "S\r1"),
        ("@@@", "S1"),
        ("RH[", "S1"),
    ] {
        assert_eq!(
            match_keys(&display(maker, serial)),
            [
                "connector:pci-0000:00:01.0/Virtual-1",
                "card:pci-0000:00:01.0"
            ],
            "maker {maker:?}, serial {serial:?}"
        );
    }
    assert_eq!(
        match_keys(&display("RHT", "#1"))
            .first()
            .map(String::as_str),
        Some("edid:RHT:0x1234:#1")
    );
}

// A connector whose name holds a `/` offers no `connector:` key: the key
// reads, but splits at its last `/`, so it names the card `card0/DP` and
// the connector `1`, and takes no display. The card still names it.
#[test]
fn a_connector_whose_name_holds_a_slash_offers_no_connector_key() {
    let mut display = Identity::display();
    display.card = Some("card0".into());
    display.connector = Some("DP/1".into());
    assert_eq!(match_keys(&display), ["card:card0"]);
}

#[test]
fn a_vt_s_state_file_is_in_its_run_directory() {
    assert_eq!(
        path(Path::new(crate::grant::RUN_DIR), 3),
        Path::new("/run/vtium/tty3/state")
    );
}

// A name that holds a C1 control or a format character, such as a
// direction override or a tag character past the Basic Multilingual
// Plane, is written escaped, as a surrogate pair past that plane, so the
// file and `vtium status --json` carry no raw control. It reads back as
// it was.
#[test]
fn a_c1_control_and_a_format_character_are_written_escaped() {
    let name = "a\u{1b}[2Jb\u{9b}31mc\u{202e}d\u{e0001}e\u{85}f\u{200d}g";
    let json = Value::Str(name.to_owned()).to_string();
    assert_eq!(
        json,
        "\"a\\u001b[2Jb\\u009b31mc\\u202ed\\udb40\\udc01e\\u0085f\u{200d}g\""
    );
    assert_eq!(Value::parse(&json), Some(Value::Str(name.to_owned())));
}

// A name read from a file, such as a pointer theme's folder, shows a
// direction override, an isolate or another format character as `?`,
// as it shows a control character, so the screen never draws text in
// another order than the name holds. The joiners stay, since they
// only join the characters around them into one.
#[test]
fn a_format_character_shows_as_a_question_mark() {
    assert_eq!(printable("evil\u{202e}txt.exe"), "evil?txt.exe");
    for c in [
        '\u{202a}',
        '\u{202b}',
        '\u{202c}',
        '\u{202d}',
        '\u{202e}',
        '\u{2066}',
        '\u{2067}',
        '\u{2068}',
        '\u{2069}',
        '\u{200e}',
        '\u{200f}',
        '\u{061c}',
        '\u{feff}',
        '\u{00ad}',
        '\u{e0001}',
    ] {
        assert_eq!(printable(&format!("a{c}b")), "a?b", "{:04X}", u32::from(c));
    }
    assert_eq!(printable("a\u{7}b"), "a?b");
    assert_eq!(printable("a\u{200d}b\u{200c}c"), "a\u{200d}b\u{200c}c");
    assert_eq!(printable("Äé 键盘"), "Äé 键盘");
}

// A list of devices, guards or heads holds objects: an item that is not
// one is passed over, so a file of bare numbers in a list reads as no
// devices instead of a device with every key empty.
#[test]
fn a_list_item_that_is_not_an_object_is_passed_over() {
    let text = "{\"version\":1,\"tty\":\"tty2\",\"pid\":1,\"supervisor\":\"none\",\
        \"policy\":\"open\",\"runs\":\"file\",\"displays\":[0,\"DP-1\",null,{\"name\":\"DP-2\"}],\
        \"inputs\":[[]],\"guards\":[true],\"heads\":[1,{\"name\":\"desk\"}]}";
    let state = State::read(text).unwrap();
    assert_eq!(
        state
            .displays
            .iter()
            .map(|d| d.name.as_str())
            .collect::<Vec<_>>(),
        ["DP-2"]
    );
    assert!(state.inputs.is_empty());
    assert!(state.guards.is_empty());
    assert_eq!(
        state
            .heads
            .iter()
            .map(|h| h.name.as_str())
            .collect::<Vec<_>>(),
        ["desk"]
    );
}
