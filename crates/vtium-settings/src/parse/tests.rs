/// A look may set `pointer-theme`, so each look picks its own pointer
/// theme. A head takes the theme of the look it names, and a head
/// whose look names none gets no section setting for the key, so it
/// keeps the top level's theme.
#[test]
fn a_look_picks_its_pointer_theme_and_a_look_without_one_keeps_the_top_level_s() {
    let text = "version = 1\npointer-theme = /usr/share/icons/Adwaita\n\
                [look plain]\n\
                [look arrows]\npointer-theme = /usr/share/vtium/pointers.svg\n\
                [display-group a]\nlook = arrows\n[display-group b]\nlook = plain\n";
    let r = super::reading(text.as_bytes());
    assert!(r.errors.errors.is_empty(), "{:?}", r.errors.errors);
    let config = super::parse(text).map(|p| p.config).unwrap_or_default();
    let theme = |head: &str| -> Option<(crate::parse::Level, String)> {
        let head = config.head(head)?;
        config
            .settings(head)
            .into_iter()
            .find(|(_, s)| s.key.name == "pointer-theme")
            .map(|(level, s)| (level, s.value.clone()))
    };
    assert_eq!(
        theme("a"),
        Some((
            crate::parse::Level::Look,
            "/usr/share/vtium/pointers.svg".to_owned()
        ))
    );
    assert_eq!(theme("b"), None, "the top level's theme stands");
}

/// A look's `palette` that cannot name a color scheme file is refused
/// with the rule for a name, which says what the value may be, and
/// never with the message for an empty value.
#[test]
fn a_look_s_bad_palette_says_what_a_name_may_be() {
    for value in ["../evil", "a b"] {
        let text = format!("version = 1\n[look x]\npalette = {value}\n");
        let r = super::reading(text.as_bytes());
        let said: Vec<String> = r
            .errors
            .errors
            .iter()
            .map(|e| e.problem.to_string())
            .collect();
        assert_eq!(
            said,
            [format!(
                "`palette` cannot be \"{value}\". A name has 1 to 64 characters, each a letter, a digit or one of `. _ + -`. Change the name."
            )],
            "{value}"
        );
    }
}

/// A head's section takes `look-clock` and `look-min-fps`, each word and
/// each number from 1 to 1000. A value out of the bound or a word the key
/// does not take is an error in the section, which says what the key
/// takes, words and numbers alike. A look's section does not take either
/// key, since each belongs to a head.
///
/// References:
/// - ADR-1305 D4: `look-clock`'s values, set for each head.
/// - ADR-1304 D16: `look-min-fps`'s values, set for each head.
/// - ADR-1403 D5: a section's value out of bounds is an error, never clamped.
#[test]
fn a_head_takes_the_frame_clock_keys_and_says_what_each_takes() {
    let said = |text: &str| -> Vec<String> {
        super::reading(text.as_bytes())
            .errors
            .errors
            .iter()
            .map(|e| e.problem.to_string())
            .collect()
    };
    for (key, value) in [
        ("look-clock", "refresh"),
        ("look-clock", "off"),
        ("look-clock", "1"),
        ("look-clock", "1000"),
        ("look-min-fps", "any"),
        ("look-min-fps", "refresh"),
        ("look-min-fps", "60"),
    ] {
        let text = format!("version = 1\n[display-group a]\n{key} = {value}\n");
        assert_eq!(said(&text), Vec::<String>::new(), "{key} = {value}");
        let config = super::parse(&text).map(|p| p.config).unwrap_or_default();
        let set = config.head("a").and_then(|h| {
            config
                .settings(h)
                .into_iter()
                .find(|(_, s)| s.key.name == key)
                .map(|(level, s)| (level, s.value.clone()))
        });
        assert_eq!(
            set,
            Some((crate::parse::Level::Head, value.to_owned())),
            "{key} = {value}"
        );
    }
    for (key, value, why) in [
        (
            "look-clock",
            "fast",
            "`look-clock` cannot be \"fast\". Change the value to `refresh`, `off`, or a whole number from 1 to 1000.",
        ),
        (
            "look-clock",
            "any",
            "`look-clock` cannot be \"any\". Change the value to `refresh`, `off`, or a whole number from 1 to 1000.",
        ),
        (
            "look-clock",
            "0",
            "`look-clock` cannot be \"0\". `look-clock` takes `refresh`, `off`, or 1 to 1000.",
        ),
        (
            "look-clock",
            "1001",
            "`look-clock` cannot be \"1001\". `look-clock` takes `refresh`, `off`, or 1 to 1000.",
        ),
        (
            "look-min-fps",
            "off",
            "`look-min-fps` cannot be \"off\". Change the value to `any`, `refresh`, or a whole number from 1 to 1000.",
        ),
        (
            "look-min-fps",
            "0",
            "`look-min-fps` cannot be \"0\". `look-min-fps` takes `any`, `refresh`, or 1 to 1000.",
        ),
    ] {
        let text = format!("version = 1\n[display-group a]\n{key} = {value}\n");
        assert_eq!(said(&text), [why.to_owned()], "{key} = {value}");
    }
    for key in ["look-clock", "look-min-fps"] {
        let text = format!("version = 1\n[look big]\n{key} = off\n[display-group a]\nlook = big\n");
        assert_eq!(said(&text).len(), 1, "a look's section refuses {key}");
    }
}
