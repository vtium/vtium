use super::*;
use crate::scratch::Scratch;

/// The font files the built-in looks' texts name by their own `source=`
/// lines and the `unifont` layer, as the package installs them.
const PACKAGED: [&str; 5] = [
    "CulletMono-Regular.ttf",
    "CulletMono-Bold.ttf",
    "ter-u16n.bdf.gz",
    "ter-u16b.bdf.gz",
    "unifont_all-17.0.03.hex",
];

/// A package font folder in `dir` holding a file of each name in `files`,
/// put in place of the package's for this test's thread, and the sources
/// of a frits' directory that holds no font set, so no built-in look can
/// read one.
fn package(dir: &Scratch, files: &[&str]) -> (PathBuf, Sources) {
    let fonts = dir.join("fonts");
    std::fs::create_dir_all(&fonts).unwrap();
    for f in files {
        std::fs::write(fonts.join(f), b"a font").unwrap();
    }
    put_package_fonts(&fonts);
    let sources = Sources {
        frits: dir.join("frits"),
        trust: super::super::trust().below(dir),
        ..Sources::default()
    };
    (fonts, sources)
}

fn there(p: &Path) -> bool {
    p.is_file()
}

/// The names of a chain's fonts in the log, and the names of their
/// frits, the built-in font's `None` where it draws alone.
fn names(chain: &Chain) -> Vec<(&str, Option<&str>)> {
    chain
        .links
        .iter()
        .map(|l| {
            let frit = match &l.font {
                LinkFont::Frit { frit, .. } => Some(frit.name.as_str()),
                LinkFont::Builtin { .. } => None,
            };
            (l.name.as_str(), frit)
        })
        .collect()
}

/// `default`'s two text fonts, in the build's order.
fn default_fonts() -> [&'static str; 2] {
    match super::super::DEFAULT_SETS {
        ["terminus", ..] => ["terminus", "cullet-mono"],
        _ => ["cullet-mono", "terminus"],
    }
}

/// Each built-in look draws its own chain from the texts compiled into
/// the binary, naming its font files in the package's font folder, with
/// no font set file installed: `default` its two text fonts in the build's
/// order and then the built-in font, each with the look's layers;
/// `vt-console` Terminus and then the built-in font with Unifont; and
/// `builtin` the built-in font alone. Cullet Mono needs an 8x16 cell.
///
/// References:
/// - ADR-1204 D16: the three built-in looks, their chains and layers, what
///   is compiled in, and the minspec builds' order.
#[test]
fn the_built_in_looks_draw_their_compiled_chains_with_no_font_set_installed() {
    let dir = Scratch::new("chain-built-in");
    let (fonts, sources) = package(&dir, &PACKAGED);
    let own = |look| chain(&sources, &Drawing::Builtin(look), None, false, None, &there);
    let default = own(BuiltinLook::Default);
    let [first, second] = default_fonts();
    let builtin = crate::words::BUILTIN_FONT;
    assert_eq!(
        names(&default),
        [
            (first, Some(format!("default.{first}").as_str())),
            (second, Some(format!("default.{second}").as_str())),
            (builtin, Some("default.builtin")),
        ]
    );
    let cullet = default
        .links
        .iter()
        .find(|l| l.name == "cullet-mono")
        .unwrap();
    assert_eq!(cullet.min_cell.to_string(), "8x16");
    for link in &default.links {
        let LinkFont::Frit { frit, made } = &link.font else {
            panic!("{} draws alone", link.name);
        };
        assert!(made, "{}", link.name);
        assert!(frit.text.contains("layer=unifont"), "{}", link.name);
        assert!(frit.text.contains("layer=noto-emoji"), "{}", link.name);
        assert!(
            frit.text
                .contains(&format!("{}/unifont_all", fonts.display())),
            "{}: {}",
            link.name,
            frit.text
        );
        assert!(!frit.text.contains(PACKAGE_FONTS), "{}", link.name);
    }
    let vt = own(BuiltinLook::VtConsole);
    assert_eq!(
        names(&vt),
        [
            ("terminus", Some("vt-console.terminus")),
            (builtin, Some("vt-console.builtin")),
        ]
    );
    assert!(vt.links.iter().all(|l| l.min_cell == MinCell::Any));
    assert_eq!(names(&own(BuiltinLook::Builtin)), [(builtin, None)]);
    // a look a person wrote with no font of its own draws default's chain
    let written = chain(
        &sources,
        &Drawing::Written("mine".into()),
        None,
        false,
        None,
        &there,
    );
    assert_eq!(names(&written), names(&default));
    assert_eq!(written.look, "mine");
}

/// A built-in look's font whose own file is missing, or is there but not
/// an active font, moves the look on to the next font of its chain, and
/// the built-in font ends every chain. With none of its fonts there, the
/// built-in font draws alone, with no layer.
///
/// References:
/// - ADR-1204 D16: a missing font file moves to the next font, ending at
///   the built-in font, and each look's fonts must be active to draw.
#[test]
fn a_built_in_look_s_font_whose_file_is_missing_moves_to_the_next_font() {
    let dir = Scratch::new("chain-missing");
    let default = Drawing::Builtin(BuiltinLook::Default);
    let builtin = crate::words::BUILTIN_FONT;
    // Cullet Mono's bold face is missing
    let (fonts, sources) = package(&dir, &[PACKAGED[0], PACKAGED[2], PACKAGED[3]]);
    let c = chain(&sources, &default, None, false, None, &there);
    assert_eq!(
        names(&c),
        [
            ("terminus", Some("default.terminus")),
            (builtin, Some("default.builtin")),
        ]
    );
    // Terminus's regular face is there but not active
    std::fs::write(fonts.join(PACKAGED[1]), b"a font").unwrap();
    let not_terminus = |p: &Path| p.is_file() && !p.ends_with(PACKAGED[2]);
    let c = chain(&sources, &default, None, false, None, &not_terminus);
    assert_eq!(names(&c)[0], ("cullet-mono", Some("default.cullet-mono")));
    assert_eq!(c.links.len(), 2);
    // nothing installed: the built-in font alone
    let empty = Scratch::new("chain-missing-all");
    let (_, sources) = package(&empty, &[]);
    for look in BuiltinLook::ALL {
        let c = chain(&sources, &Drawing::Builtin(look), None, false, None, &there);
        assert_eq!(names(&c), [(builtin, None)], "{}", look.name());
        assert!(matches!(
            c.chosen(0, false, None),
            Some(Chosen::Builtin { name: None, .. })
        ));
    }
}

/// The font a person chose, the top level's `font-name` under `default`
/// or a written look's, heads the chain, and falls to the end of
/// `default`'s chain: bitmap Terminus and then the built-in font, each
/// with the font's own layers and then Unifont. A font whose file is
/// missing falls at once.
///
/// References:
/// - ADR-1204 D16: where a look that a person writes falls, and the top
///   level's `font-name` falling the same way.
#[test]
fn a_font_a_person_chose_falls_to_terminus_with_its_own_layers_then_unifont() {
    let dir = Scratch::new("chain-chosen");
    let (fonts, sources) = package(&dir, &PACKAGED);
    let own_font = dir.join("Mine.ttf");
    let jp = dir.join("Jp.ttf");
    std::fs::write(&own_font, b"a font").unwrap();
    std::fs::create_dir_all(sources.frits.join("layers")).unwrap();
    std::fs::write(
        sources.frits.join("mine.vtfrit"),
        format!("source=outline:{}\nlayer=cjk-jp\n", own_font.display()),
    )
    .unwrap();
    std::fs::write(
        sources.frits.join("layers/cjk-jp.vtlayer"),
        format!("role=script\nsource=outline:{}\n", jp.display()),
    )
    .unwrap();
    let mine = Wanted {
        name: "mine".into(),
        came: Came::Config,
    };
    let builtin = crate::words::BUILTIN_FONT;
    for look in [
        Drawing::Written("own".into()),
        Drawing::Builtin(BuiltinLook::Default),
    ] {
        let c = chain(&sources, &look, Some(&mine), false, None, &there);
        assert_eq!(
            names(&c),
            [
                ("mine", Some("mine")),
                ("terminus", Some("mine.terminus")),
                (builtin, Some("mine.builtin")),
            ],
            "{look:?}"
        );
        let LinkFont::Frit { frit, made } = &c.links[1].font else {
            panic!("Terminus draws alone");
        };
        assert!(made);
        let jp_at = frit
            .text
            .find("layer=cjk-jp")
            .expect("the font's own layer");
        let unifont_at = frit.text.find("layer=unifont").expect("Unifont");
        assert!(jp_at < unifont_at, "{}", frit.text);
        assert!(frit.text.contains(&format!("{}/ter-u16n", fonts.display())));
        assert!(!frit.text.contains("noto-emoji"), "default's own stack");
        // the frit read from its file is found by its name again
        assert!(matches!(
            c.links[0].font,
            LinkFont::Frit { made: false, .. }
        ));
    }
    // the font's own file is missing
    std::fs::remove_file(&own_font).unwrap();
    let written = Drawing::Written("own".into());
    let c = chain(&sources, &written, Some(&mine), false, None, &there);
    assert_eq!(names(&c)[0], ("terminus", Some("mine.terminus")));
    // a font no frit bears and no file holds, made on the fly
    let path = dir.join("Gone.ttf").display().to_string();
    let gone = Wanted {
        name: path.clone(),
        came: Came::Config,
    };
    let c = chain(&sources, &written, Some(&gone), false, None, &there);
    assert_eq!(names(&c)[0].0, "terminus");
}

/// A font that a built-in look's section names heads that look's own
/// chain, which stays behind it, and the section's `min-cell` is the
/// first font's: the section's font where it names one, else the head of
/// the built-in chain.
///
/// References:
/// - ADR-1204 D16: a `font-name` in such a section puts that font at the
///   head of the look's chain, and the built-in chain stays behind it.
/// - ADR-1304 D7: `min-cell`, a key of the look.
#[test]
fn a_section_s_font_heads_the_built_in_chain_and_its_min_cell_is_the_first_font_s() {
    let dir = Scratch::new("chain-section");
    let (_, sources) = package(&dir, &PACKAGED);
    let own_font = dir.join("Mine.psf");
    std::fs::write(&own_font, b"a font").unwrap();
    let mine = Wanted {
        name: own_font.display().to_string(),
        came: Came::Config,
    };
    let vt = Drawing::Builtin(BuiltinLook::VtConsole);
    let big = MinCell::parse("10x20");
    let c = chain(&sources, &vt, Some(&mine), true, big, &there);
    let shown = own_font.display().to_string();
    assert_eq!(
        names(&c),
        [
            (shown.as_str(), Some(shown.as_str())),
            ("terminus", Some("vt-console.terminus")),
            (crate::words::BUILTIN_FONT, Some("vt-console.builtin")),
        ]
    );
    assert_eq!(c.links[0].min_cell, big.unwrap());
    assert_eq!(c.links[1].min_cell, MinCell::Any);
    // no font in the section: the min-cell goes to the chain's first font
    let default = Drawing::Builtin(BuiltinLook::Default);
    let c = chain(&sources, &default, None, false, big, &there);
    assert_eq!(c.links[0].name, default_fonts()[0]);
    assert_eq!(c.links[0].min_cell, big.unwrap());
    // the built-in font, named, is a chain of its own
    let named = Wanted {
        name: super::super::BUILTIN_NAME.into(),
        came: Came::Config,
    };
    let c = chain(&sources, &default, Some(&named), false, big, &there);
    assert_eq!(c.links.len(), 1);
    assert_eq!(c.links[0].min_cell, MinCell::Any);
}

/// vt-console and builtin name their fonts, so the top level's
/// `font-name` reaches only default and a look a person wrote.
///
/// References:
/// - ADR-1204 D16: which look a head draws.
#[test]
fn only_default_and_a_written_look_take_the_top_level_s_font() {
    assert!(Drawing::Builtin(BuiltinLook::Default).takes_top_level());
    assert!(Drawing::Written("mine".into()).takes_top_level());
    assert!(!Drawing::Builtin(BuiltinLook::VtConsole).takes_top_level());
    assert!(!Drawing::Builtin(BuiltinLook::Builtin).takes_top_level());
    assert_eq!(Drawing::default(), Drawing::Builtin(BuiltinLook::Default));
}

/// A head's chain finds the link it draws, judges each link's cell once
/// for each height, and keeps what it judged when the configuration gives
/// it the same chain again.
#[test]
fn a_chain_keeps_what_it_judged_while_its_fonts_stay() {
    let dir = Scratch::new("chain-judged");
    let (_, sources) = package(&dir, &PACKAGED);
    let default = Drawing::Builtin(BuiltinLook::Default);
    let mut c = chain(&sources, &default, None, false, None, &there);
    let second = c.chosen(1, false, None).unwrap();
    assert_eq!(c.link_of(&second), Some(1));
    assert_eq!(c.link_of(&Chosen::BUILTINS), None);
    assert_eq!(c.judged(0, 16), None);
    c.judge(0, 16, false);
    let again = chain(&sources, &default, None, false, None, &there).keeping(Some(c.clone()));
    assert_eq!(again.judged(0, 16), Some(false));
    let other = chain(
        &sources,
        &Drawing::Builtin(BuiltinLook::VtConsole),
        None,
        false,
        None,
        &there,
    )
    .keeping(Some(c));
    assert_eq!(other.judged(0, 16), None);
}

/// Where the console cannot start the font helper, which reads every font
/// file, every font of a chain that is a frit counts as missing, though
/// its files are there and active, and the built-in font ends the chain
/// alone, with no layer, so it draws in its own cell: for each built-in
/// look, for a font a person chose, and for a section's font.
///
/// References:
/// - ADR-1204 D16: where a layer's font file is missing, the next layer or
///   the built-in font draws.
#[test]
fn with_no_font_helper_every_chain_is_the_built_in_font_alone() {
    let dir = Scratch::new("chain-no-helper");
    let (_, sources) = package(&dir, &PACKAGED);
    let own_font = dir.join("Mine.psf");
    std::fs::write(&own_font, b"a font").unwrap();
    let mine = Wanted {
        name: own_font.display().to_string(),
        came: Came::Config,
    };
    let gone: Result<(), &str> = Err("cannot open the font helper /nowhere");
    let builtin = crate::words::BUILTIN_FONT;
    for look in BuiltinLook::ALL {
        let drawing = Drawing::Builtin(look);
        for (wanted, from_section) in [(None, false), (Some(&mine), false), (Some(&mine), true)] {
            let c = chain_with_helper(
                &sources,
                &drawing,
                wanted,
                from_section,
                None,
                &there,
                gone,
                None,
            );
            assert_eq!(names(&c), [(builtin, None)], "{} {wanted:?}", look.name());
            assert!(matches!(
                c.chosen(0, false, None),
                Some(Chosen::Builtin { name: None, .. })
            ));
        }
    }
    let written = Drawing::Written("own".into());
    let c = chain_with_helper(
        &sources,
        &written,
        Some(&mine),
        false,
        None,
        &there,
        gone,
        None,
    );
    assert_eq!(names(&c), [(builtin, None)]);
    // the built-in font, named, stays the built-in font
    let named = Wanted {
        name: super::super::BUILTIN_NAME.into(),
        came: Came::Config,
    };
    let c = chain_with_helper(
        &sources,
        &written,
        Some(&named),
        false,
        None,
        &there,
        gone,
        None,
    );
    assert!(matches!(c.links[0].font, LinkFont::Builtin { named: true }));
    // with a helper, the same chains draw their frits
    let c = chain_with_helper(
        &sources,
        &Drawing::Builtin(BuiltinLook::VtConsole),
        None,
        false,
        None,
        &there,
        Ok(()),
        None,
    );
    assert_eq!(c.links.len(), 2);
    assert!(matches!(c.links[0].font, LinkFont::Frit { .. }));
}
