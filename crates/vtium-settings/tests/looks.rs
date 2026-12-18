//! The built-in looks as data: their names, their chains of text fonts,
//! their layer stacks compiled in as text, `min-cell`, and the partial-stack
//! check that `vtium check-config` and vtium-config share.
//!
//! References:
//! - ADR-1204 D16: the three built-in looks, their chains and layers, the
//!   protected names, and the partial stack.
//! - ADR-1304 D7: `min-cell`, `any` or `WxH`.

use std::path::Path;

use vtium_font::set::layer;
use vtium_settings::batch::{FRESH_FONTS, PACKAGE_FONTS};
use vtium_settings::looks::{
    BUILTIN_LOOKS, BuiltinLook, CJK_LAYERS, Link, MinCell, TextFont, UNIFONT_LAYER, layer_text,
    partial_stack,
};

/// The catalog's font sets and layers, which the built-in looks hold copies
/// of.
fn catalog(path: &str) -> String {
    let root = env!("CARGO_MANIFEST_DIR");
    std::fs::read_to_string(Path::new(root).join("../vtium-config/frits").join(path))
        .unwrap_or_else(|e| panic!("read the catalog's {path}: {e}"))
}

/// A frit's or a layer's lines that say something: no comment, no blank.
fn keyed(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| line.split('#').next().unwrap_or_default().trim())
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Each file a text's `source=` and `strike=` lines name by its path.
fn paths(text: &str) -> Vec<String> {
    keyed(text)
        .iter()
        .filter_map(|l| {
            let (key, value) = l.split_once('=')?;
            if key != "source" && key != "strike" {
                return None;
            }
            let (_, path) = value.split_once(':')?;
            path.starts_with('/').then(|| path.to_owned())
        })
        .collect()
}

#[test]
fn the_built_in_looks_are_default_vt_console_and_builtin() {
    assert_eq!(BUILTIN_LOOKS, ["default", "vt-console", "builtin"]);
    assert_eq!(
        BuiltinLook::ALL.map(BuiltinLook::name),
        BUILTIN_LOOKS,
        "the list and the looks agree"
    );
    for name in BUILTIN_LOOKS {
        assert_eq!(BuiltinLook::named(name).map(BuiltinLook::name), Some(name));
    }
    for other in ["classic", "big", "Default", "vt_console", ""] {
        assert_eq!(BuiltinLook::named(other), None, "{other:?}");
    }
}

#[test]
fn each_built_in_look_has_the_chain_of_text_fonts_d16_gives() {
    let eight_by_sixteen = MinCell::At {
        width: 8,
        height: 16,
    };
    let link = |font, min_cell| Link { font, min_cell };
    for terminus_first in [false, true] {
        assert_eq!(
            BuiltinLook::Builtin.chain(terminus_first),
            [link(TextFont::Builtin, MinCell::Any)]
        );
        assert_eq!(
            BuiltinLook::VtConsole.chain(terminus_first),
            [
                link(TextFont::Terminus, MinCell::Any),
                link(TextFont::Builtin, MinCell::Any)
            ]
        );
    }
    assert_eq!(
        BuiltinLook::Default.chain(false),
        [
            link(TextFont::CulletMono, eight_by_sixteen),
            link(TextFont::Terminus, MinCell::Any),
            link(TextFont::Builtin, MinCell::Any)
        ]
    );
    // the minspec builds put Terminus first, with Cullet Mono after it
    assert_eq!(
        BuiltinLook::Default.chain(true),
        [
            link(TextFont::Terminus, MinCell::Any),
            link(TextFont::CulletMono, eight_by_sixteen),
            link(TextFont::Builtin, MinCell::Any)
        ]
    );
    // the built-in font ends every chain and needs no cell
    for look in BuiltinLook::ALL {
        for terminus_first in [false, true] {
            assert_eq!(
                look.chain(terminus_first).last(),
                Some(&link(TextFont::Builtin, MinCell::Any)),
                "{}",
                look.name()
            );
        }
    }
    assert_eq!(TextFont::Builtin.text(), None);
}

#[test]
fn each_built_in_look_has_the_layers_d16_gives() {
    assert_eq!(BuiltinLook::Builtin.layers(), Vec::<&str>::new());
    assert_eq!(BuiltinLook::Builtin.stack(), "");
    assert_eq!(BuiltinLook::VtConsole.layers(), ["unifont"]);
    assert_eq!(
        BuiltinLook::Default.layers(),
        ["nerd-symbols", "noto-emoji", "unifont"]
    );
    // Cullet Mono's icons come before the layers, for the private-use
    // ranges that nerd-symbols covers and the segmented digits, in both
    // faces
    let stack = keyed(&BuiltinLook::Default.stack());
    let first_layer = stack
        .iter()
        .position(|l| l.starts_with("layer="))
        .expect("a layer");
    let icons = stack.get(..first_layer).expect("the icons");
    let sources: Vec<&String> = icons.iter().filter(|l| l.starts_with("source=")).collect();
    assert_eq!(
        sources,
        [
            &format!("source=outline:{PACKAGE_FONTS}/CulletMono-Regular.ttf"),
            &format!("source=outline:{PACKAGE_FONTS}/CulletMono-Bold.ttf"),
        ]
    );
    let covers = icons.iter().filter(|l| l.starts_with("cover=")).count();
    assert_eq!(covers, 6);
    for range in [
        "cover=U+E000-U+F8FF",
        "cover=U+F0001-U+F1AF0",
        "cover=U+1FBF0-U+1FBF9",
    ] {
        assert_eq!(
            icons.iter().filter(|l| *l == range).count(),
            2,
            "{range} for each face"
        );
    }
}

#[test]
fn a_built_in_look_s_texts_name_the_package_s_font_files() {
    let mut texts: Vec<String> = BuiltinLook::ALL.iter().map(|l| l.stack()).collect();
    texts.extend(
        [TextFont::CulletMono, TextFont::Terminus]
            .iter()
            .filter_map(|f| f.text()),
    );
    texts.extend(
        BuiltinLook::Default
            .layers()
            .iter()
            .filter_map(|l| layer_text(l)),
    );
    let mut named = 0;
    for text in &texts {
        for path in paths(text) {
            let file = path
                .strip_prefix(&format!("{PACKAGE_FONTS}/"))
                .unwrap_or_else(|| panic!("{path} is not in {PACKAGE_FONTS}"));
            assert!(
                FRESH_FONTS.contains(&file),
                "{file} is not a file every build installs"
            );
            named += 1;
        }
    }
    // Terminus's 18 files, Cullet Mono's two faces as text and as icons,
    // and Unifont
    assert_eq!(named, 18 + 2 + 2 + 1);
}

#[test]
fn a_built_in_look_s_fonts_and_layers_match_the_catalog_s() {
    let without_layers = |text: &str| -> Vec<String> {
        keyed(text)
            .into_iter()
            .filter(|l| !l.starts_with("layer="))
            .collect()
    };
    // the package's own font folder in place of the catalog's
    let packaged =
        |text: String| text.replace("/usr/share/vtium/fonts/", &format!("{PACKAGE_FONTS}/"));
    for (font, file) in [
        (TextFont::Terminus, "console/terminus.vtfrit"),
        (TextFont::CulletMono, "console/cullet-mono.vtfrit"),
    ] {
        assert_eq!(
            without_layers(&font.text().expect("a text")),
            without_layers(&packaged(catalog(file))),
            "{file}"
        );
    }
    for name in BuiltinLook::Default.layers() {
        assert_eq!(
            layer_text(name),
            Some(packaged(catalog(&format!("layers/{name}.vtlayer")))),
            "{name}"
        );
    }
    assert_eq!(layer_text("cjk-jp"), None);
}

#[test]
fn a_built_in_look_s_frit_splices_its_layers_with_nothing_left_out() {
    for look in BuiltinLook::ALL {
        for font in [TextFont::CulletMono, TextFont::Terminus] {
            let in_chain = look.chain(false).iter().any(|l| l.font == font);
            let Some(frit) = look.frit(font) else {
                assert!(!in_chain, "{} draws {}", look.name(), font.name());
                continue;
            };
            assert!(in_chain, "{} has no {}", look.name(), font.name());
            let text = font.text().expect("a text");
            assert!(
                frit.starts_with(&text),
                "{}: the font comes first",
                look.name()
            );
            // the frit holds the layers' sources, spliced in place
            let mut read = |name: &str| Ok(layer_text(name));
            let again = layer::expand(&format!("{text}\n{}", look.stack()), &mut read);
            assert!(again.notes.is_empty(), "{:?}", again.notes);
            assert!(again.ignored.is_empty(), "{:?}", again.ignored);
            assert_eq!(frit, again.text);
            let placed: Vec<_> = again.placed.iter().map(|p| p.name.as_str()).collect();
            assert_eq!(placed, look.layers(), "{}", look.name());
        }
    }
    assert_eq!(BuiltinLook::Builtin.frit(TextFont::Terminus), None);
    assert_eq!(BuiltinLook::VtConsole.frit(TextFont::CulletMono), None);
    assert_eq!(BuiltinLook::Default.frit(TextFont::Builtin), None);
    for name in ["unifont", "nerd-symbols", "noto-emoji"] {
        let text = layer_text(name).expect("a compiled layer");
        assert!(layer::parse(&text).is_ok(), "{name}");
    }
}

#[test]
fn min_cell_is_any_or_a_width_and_a_height() {
    assert_eq!(MinCell::parse("any"), Some(MinCell::Any));
    assert_eq!(
        MinCell::parse("8x16"),
        Some(MinCell::At {
            width: 8,
            height: 16
        })
    );
    assert_eq!(
        MinCell::parse("1x65535"),
        Some(MinCell::At {
            width: 1,
            height: 65535
        })
    );
    for bad in [
        "", "8", "8x", "x16", "0x16", "8x0", "8X16", "8x16x2", " 8x16", "-8x16", "+8x16", "ANY",
        "8x65536", "auto",
    ] {
        assert_eq!(MinCell::parse(bad), None, "{bad:?}");
    }
    assert_eq!(MinCell::default(), MinCell::Any);
    assert_eq!(MinCell::Any.to_string(), "any");
    assert_eq!(
        MinCell::At {
            width: 8,
            height: 16
        }
        .to_string(),
        "8x16"
    );
}

#[test]
fn a_cell_meets_min_cell_when_it_is_as_wide_and_as_high() {
    let need = MinCell::At {
        width: 8,
        height: 16,
    };
    assert!(need.met_by(8, 16));
    assert!(need.met_by(9, 18));
    // Cullet Mono's cell at 16 pixels, 7x16, is too narrow
    assert!(!need.met_by(7, 16));
    assert!(!need.met_by(8, 15));
    assert!(MinCell::Any.met_by(1, 1));
}

#[test]
fn a_stack_is_partial_where_a_cjk_layer_has_no_unifont_after_it() {
    assert_eq!(UNIFONT_LAYER, "unifont");
    assert_eq!(CJK_LAYERS, ["cjk-jp", "cjk-kr", "cjk-sc", "cjk-tc"]);
    let none: Vec<&str> = Vec::new();
    assert_eq!(partial_stack(&["cjk-jp"]), ["cjk-jp"]);
    assert_eq!(partial_stack(&["cjk-jp", "unifont"]), none);
    assert_eq!(partial_stack(&["cjk-jp", "noto-emoji", "unifont"]), none);
    assert_eq!(partial_stack(&["unifont", "cjk-kr"]), ["cjk-kr"]);
    assert_eq!(
        partial_stack(&["cjk-sc", "cjk-tc", "nerd-symbols"]),
        ["cjk-sc", "cjk-tc"]
    );
    assert_eq!(partial_stack(&["nerd-symbols", "arabic"]), none);
    assert_eq!(partial_stack::<&str>(&[]), none);
    assert_eq!(
        partial_stack(&["cjk-jp".to_owned(), "unifont".to_owned()]),
        none
    );
    // each built-in look that draws CJK names unifont last among its layers
    for look in BuiltinLook::ALL {
        assert_eq!(partial_stack(&look.layers()), none, "{}", look.name());
    }
}
