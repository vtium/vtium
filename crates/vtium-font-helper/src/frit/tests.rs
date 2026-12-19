use super::parse::KEYS;
use super::*;
use crate::words;
use vtium_font::words as font_words;

fn parse(text: &str) -> Result<Frit, FritError> {
    Frit::parse(text.as_bytes(), Path::new("/r/t.vtfrit"), "t")
}

fn refusal(text: &str) -> (usize, String) {
    let e = parse(text).expect_err("refused");
    (e.line, e.why)
}

// a bound's error gives the number, never the name of the constant
// that holds it
#[test]
fn a_bounds_error_names_the_number_not_the_constant() {
    let many: String = (0..=FRIT_SOURCES_MAX).map(|_| "source=kbd:a\n").collect();
    let (_, why) = refusal(&many);
    assert_eq!(
        why,
        format!("too many sources (at most {FRIT_SOURCES_MAX})")
    );
    let big = "#".repeat(FRIT_BYTES_MAX.saturating_add(1));
    let (_, why) = refusal(&big);
    assert_eq!(
        why,
        format!("the file is too large ({FRIT_BYTES_MAX} bytes at most)")
    );
    assert!(!why.contains("_MAX"), "{why}");
}

// a source takes the style its `style=` line names, regular unless one
// does (ADR-1200 D1)
#[test]
fn style_names_the_style_of_the_source_above_it() {
    let r = parse(
        "source=kbd:a\n\
         source=kbd:b\n\
         style=bold\n\
         source=kbd:c\n\
         style=italic\n\
         source=kbd:d\n\
         cover=ascii\n\
         style=bold-italic\n\
         source=kbd:e\n\
         style=regular\n",
    )
    .expect("parses");
    let styles: Vec<(bool, bool)> = r
        .sources
        .iter()
        .map(|s| (s.style.bold, s.style.italic))
        .collect();
    assert_eq!(
        styles,
        [
            (false, false),
            (true, false),
            (false, true),
            (true, true),
            (false, false)
        ]
    );
}

// ADR-1202 D12: script-source= names smaller sizes of the bitmap
// source above it, as many as the frit gives, in its order
// covers: sgr.script
#[test]
fn script_source_names_smaller_sizes_of_the_source_above_it() {
    let r = parse(
        "source=kbd:ter-116n\n\
         script-source=kbd:ter-112n\n\
         script-source = bdf:/usr/share/fonts/t-12.bdf\n\
         source=builtin:unifont\n\
         source=file:/x.cp\n\
         cp-size=16\n\
         script-source=file:/y.psf\n\
         source=outline:/z.ttf\n",
    )
    .expect("parses");
    let named: Vec<Vec<(&Origin, usize)>> = r
        .sources
        .iter()
        .map(|s| {
            s.script_sources
                .iter()
                .map(|k| (&k.origin, k.line))
                .collect()
        })
        .collect();
    assert_eq!(
        named,
        [
            vec![
                (&Origin::Kbd("ter-112n".into()), 2),
                (&Origin::Bdf("/usr/share/fonts/t-12.bdf".into()), 3),
            ],
            vec![],
            vec![(&Origin::File("/y.psf".into()), 7)],
            vec![],
        ]
    );
    assert_eq!(r.sources[0].script_sources[0].spelling, "kbd:ter-112n");
}

#[test]
fn every_key_is_read() {
    let r = parse(
        "# a comment\n\
         name = term-16 # trailing comment\n\
         source=kbd:ter-v16n\n\
         unimap=lat1u\n\
         cover=ascii\n\
         cover=U+2500-U+257F\n\
         fit=natural\n\
         style=regular\n\
         source=file:/usr/share/fonts/x.cp.gz\n\
         cp-size=14\n\
         source=vconsole\n\
         source=console:3\n\
         source=builtin:unifont\n\
         source=font:Terminus 16\n\
         style=regular\n\
         source=bdf:/usr/share/fonts/f.bdf.gz\n\
         source=outline:/usr/share/fonts/noto/NotoColorEmoji.ttf\n\
         cover=U+1F600-U+1F64F\n\
         license=OFL-1.1\n\
         size=12\n\
         cell=10x20\n\
         antialias=no\n\
         hinting=full\n\
         line-spacing=25\n\
         glyph-source=font\n\
         glyph-source-braille = sprites\n\
         glyph-source-legacy=auto\n\
         glyph-source-block=none\n",
    )
    .expect("parses");
    assert_eq!(r.name, "term-16");
    assert_eq!(r.license.as_deref(), Some("OFL-1.1"));
    let origins: Vec<&Origin> = r.sources.iter().map(|s| &s.origin).collect();
    assert_eq!(
        origins,
        [
            &Origin::Kbd("ter-v16n".into()),
            &Origin::File("/usr/share/fonts/x.cp.gz".into()),
            &Origin::Vconsole,
            &Origin::Console(3),
            &Origin::Builtin("unifont".into()),
            &Origin::Font("Terminus 16".into()),
            &Origin::Bdf("/usr/share/fonts/f.bdf.gz".into()),
            &Origin::Outline("/usr/share/fonts/noto/NotoColorEmoji.ttf".into()),
        ]
    );
    let cp: Vec<Option<u32>> = r.sources.iter().map(|s| s.cp_size).collect();
    assert_eq!(cp, [None, Some(14), None, None, None, None, None, None]);
    assert_eq!(r.sources[5].line, 14);
    assert_eq!(r.line_spacing, Some(25));
    assert_eq!(r.sources[0].fit(0x2500), Some(Fit::Natural));
    assert_eq!(r.sources[0].fit(0x41), None);
    assert_eq!(r.sources[7].cover, [(0x1f600, 0x1f64f)]);
    assert_eq!(r.size, Some(12));
    assert_eq!(
        r.cell,
        Some(Cell {
            width: 10,
            height: 20
        })
    );
    assert_eq!(r.antialias, Antialias::No);
    assert_eq!(r.hinting, Hinting::Full);
    assert_eq!(
        r.glyph_source,
        [
            (None, vtium_font::Source::Font),
            (Some(Range::Braille), vtium_font::Source::Sprites),
            (Some(Range::LegacyComputing), vtium_font::Source::Auto),
            (Some(Range::BlockElements), vtium_font::Source::None),
        ]
    );
    assert_eq!(r.warnings, [], "nothing here does nothing");
    assert_eq!(r.sources[0].unimap.as_deref(), Some("lat1u"));
    assert_eq!(r.sources[0].cover, [(0x20, 0x7e), (0x2500, 0x257f)]);
    assert!(r.sources[0].covers(0x41) && !r.sources[0].covers(0xe9));
    assert!(r.sources[1].covers(0xe9));
}

#[test]
fn the_name_defaults_to_the_stem_and_the_options_to_auto() {
    let r = parse("source=kbd:x\n").expect("parses");
    assert_eq!(r.name, "t");
    assert_eq!((r.size, r.cell, r.antialias), (None, None, Antialias::Auto));
    // ADR-1200 D1: light hinting where the frit states none
    assert_eq!(r.hinting, Hinting::Light);
    assert_eq!(r.glyph_source, []);
    assert_eq!(r.text, "source=kbd:x\n");
    // ADR-1302 D13: no spacing, and every set takes its default fit
    assert_eq!(r.line_spacing, None);
    assert_eq!(r.sources[0].fits, []);
}

// ADR-1302 D13, ADR-1200 D1: `line-spacing=` is a whole percentage
// from 0 to 100
#[test]
fn line_spacing_is_a_whole_percentage_from_0_to_100() {
    for n in [0u32, 1, 10, 99, 100] {
        let r = parse(&format!("source=kbd:x\nline-spacing={n}\n")).expect("parses");
        assert_eq!(r.line_spacing, Some(n), "{n}");
    }
}

// ADR-1302 D13, ADR-1200 D1: `fit=` sets how the set on the `source=`
// or `cover=` line above it uses the taller row; a `cover=` line's set
// wins over its source's, and a codepoint in no set with a fit takes
// the default
#[test]
fn fit_names_the_fit_of_the_set_above_it() {
    let r = parse(
        "source=kbd:a\n\
         fit=natural\n\
         cover=U+2500-U+257F\n\
         fit=fill\n\
         cover=ascii\n\
         source=kbd:b\n\
         cover=U+0600-U+06FF\n\
         fit=room\n\
         source=kbd:c\n\
         cover=U+1CC5A-U+1CC5F\n\
         fit=stretch\n",
    )
    .expect("parses");
    let a = &r.sources[0];
    assert_eq!(a.fit(0x2502), Some(Fit::Fill));
    // ascii's cover line has no fit of its own: the source's
    assert_eq!(a.fit(0x41), Some(Fit::Natural));
    assert_eq!(a.fit(0x2588), Some(Fit::Natural));
    let b = &r.sources[1];
    assert_eq!(b.fit(0x0628), Some(Fit::Room));
    assert_eq!(b.fit(0x41), None);
    let c = &r.sources[2];
    assert_eq!(c.fit(0x1cc5a), Some(Fit::Stretch));
    assert_eq!(c.fit(0x41), None);
}

// A render= line says how the outline source above it draws, and a
// source with none is left out of the list, for the helper to decide.
// A font: source may turn out to be an outline font, so it takes one.
//
// References:
// - ADR-1200 D1, the render= row: the key, its values and its default.
#[test]
fn render_names_how_the_outline_source_above_it_draws() {
    let r = parse(
        "source=kbd:ter-v16n\n\
         source=outline:/a.ttf\n\
         render=smooth\n\
         source=outline:/b.ttf\n\
         source=font:Symbols Nerd Font Mono\n\
         cover=U+E000-U+F8FF\n\
         render = bitmap\n",
    )
    .expect("parses");
    let smooth = RenderLine {
        source: 2,
        line: 3,
        value: Render::Smooth,
    };
    let bitmap = RenderLine {
        source: 5,
        line: 7,
        value: Render::Bitmap,
    };
    assert_eq!(r.render, [smooth, bitmap]);
    assert_eq!(r.render_for(2), Some(smooth));
    assert_eq!(r.render_for(4), None);
    assert_eq!(r.render_for(5), Some(bitmap));
    let none = parse("source=kbd:x\nsource=outline:/a.ttf\n").expect("parses");
    assert_eq!(none.render, []);
}

// The refusals of a render= line, each naming its line: a value that
// is not one of the two, and a second render= line for one source. A
// render= line under a bitmap source, which always draws 1-bit, is
// ignored alone, as a_key_where_it_does_not_apply_is_reported_and_ignored_alone
// shows.
//
// References:
// - ADR-1200 D1, the render= row: the key's values.
#[test]
fn a_bad_render_line_is_refused() {
    for (text, line, why) in [
        (
            "source=outline:/x.ttf\nrender=crisp\n",
            2,
            words::RENDER_TAKES_BITMAP_SMOOTH,
        ),
        (
            "source=outline:/x.ttf\nrender=Bitmap\n",
            2,
            "bitmap or smooth",
        ),
        (
            "source=outline:/x.ttf\nrender=bitmap\ncover=ascii\nrender=smooth\n",
            4,
            words::RENDER_APPEARS_TWICE_ONE_SOURCE,
        ),
    ] {
        let (at, said) = refusal(text);
        assert_eq!(at, line, "{text:?}");
        assert!(said.contains(why), "{text:?}: {said}");
    }
    // a second source takes its own render= line
    let r = parse("source=outline:/x.ttf\nrender=bitmap\nsource=outline:/y.ttf\nrender=bitmap\n")
        .expect("parses");
    let lines: Vec<(usize, usize)> = r.render.iter().map(|r| (r.source, r.line)).collect();
    assert_eq!(lines, [(1, 2), (3, 4)]);
}

#[test]
fn each_refusal_names_its_line() {
    for (text, line, why) in [
        ("source=kbd:x\njust words\n", 2, font_words::NOT_KEY_VALUE),
        // a line with no key before its `=` is malformed, as in a layer
        ("source=kbd:x\n=x\n", 2, font_words::NOT_KEY_VALUE),
        ("source=kbd:x\n = \n", 2, font_words::NOT_KEY_VALUE),
        (
            "source=kbd:x\ncompress=yes\ncompress=no\n",
            3,
            "appears twice",
        ),
        ("source=kbd:x\nname=a\nname=b\n", 3, "appears twice"),
        ("source=kbd:x\ncell=8x16\ncell=8x16\n", 3, "appears twice"),
        ("source=kbd:x\ncell=16\n", 2, "WIDTHxHEIGHT"),
        ("source=kbd:x\ncell=5x16\n", 2, "WIDTHxHEIGHT"),
        ("source=kbd:x\ncell=8x97\n", 2, "WIDTHxHEIGHT"),
        ("source=kbd:x\ncell=08x16\n", 2, "WIDTHxHEIGHT"),
        ("source=file:relative.psf\n", 1, "absolute path"),
        ("source=console:0\n", 1, "1 to 63"),
        ("source=console:64\n", 1, "1 to 63"),
        (
            "source=builtin:terminus\n",
            1,
            "vtium-builtin, unifont or unscii-8",
        ),
        ("source=bdf:x.bdf\n", 1, "absolute path"),
        ("source=outline:x.ttf\n", 1, "absolute path"),
        ("source=x\n", 1, "not one of"),
        ("source=kbd:../x\n", 1, ".."),
        ("source=kbd:x\nsize=5\n", 2, "in points from 6 to 96"),
        ("source=kbd:x\nsize=97\n", 2, "in points from 6 to 96"),
        ("source=kbd:x\nsize=016\n", 2, "in points"),
        ("source=kbd:x\nsize=12.5\n", 2, "in points"),
        ("source=kbd:x\nsize=16\nsize=24\n", 3, "appears twice"),
        ("source=kbd:x\nlicense=a\nlicense=b\n", 3, "appears twice"),
        ("source=kbd:x\ncp-size=12\n", 2, "8, 14 or 16"),
        ("source=kbd:x\ncp-size=016\n", 2, "8, 14 or 16"),
        ("source=kbd:x\ncp-size=8\ncp-size=8\n", 3, "appears twice"),
        (
            "source=kbd:x\nscript-source=font:x\n",
            2,
            "kbd:NAME, file:PATH",
        ),
        (
            "source=kbd:x\nscript-source=outline:/x.ttf\n",
            2,
            "kbd:NAME",
        ),
        (
            "source=kbd:x\nscript-source=builtin:unifont\n",
            2,
            "kbd:NAME",
        ),
        ("source=kbd:x\nscript-source=file:x.psf\n", 2, "kbd:NAME"),
        ("source=kbd:x\nantialias=yes\n", 2, "auto or no"),
        ("source=kbd:x\nhinting=none\n", 2, "light or full"),
        ("source=kbd:x\nline-spacing=101\n", 2, "from 0 to 100"),
        ("source=kbd:x\nline-spacing=-1\n", 2, "from 0 to 100"),
        ("source=kbd:x\nline-spacing=010\n", 2, "from 0 to 100"),
        ("source=kbd:x\nline-spacing=+10\n", 2, "from 0 to 100"),
        ("source=kbd:x\nline-spacing=12.5\n", 2, "from 0 to 100"),
        ("source=kbd:x\nline-spacing=10%\n", 2, "from 0 to 100"),
        (
            "source=kbd:x\nline-spacing=10\nline-spacing=10\n",
            3,
            "appears twice",
        ),
        (
            "source=kbd:x\nfit=squash\n",
            2,
            "fill, stretch, natural or room",
        ),
        (
            "source=kbd:x\nfit=Fill\n",
            2,
            "fill, stretch, natural or room",
        ),
        (
            "source=kbd:x\nfit=fill\nfit=natural\n",
            3,
            "appears twice for one set",
        ),
        (
            "source=kbd:x\ncover=ascii\nfit=fill\nstyle=bold\nfit=room\n",
            5,
            "appears twice for one set",
        ),
        ("source=kbd:x\nhinting=Light\n", 2, "light or full"),
        (
            "source=kbd:x\nhinting=light\nhinting=full\n",
            3,
            "appears twice",
        ),
        (
            "source=kbd:x\nantialias=no\nantialias=no\n",
            3,
            "appears twice",
        ),
        (
            "source=kbd:x\nstyle=oblique\n",
            2,
            "regular, bold, italic or bold-italic",
        ),
        ("source=kbd:x\nstyle=Bold\n", 2, "regular, bold, italic"),
        (
            "source=kbd:x\nstyle=bold\nstyle=italic\n",
            3,
            "appears twice",
        ),
        (
            "source=kbd:x\nglyph-source=fonts\n",
            2,
            "font, sprites, none or auto",
        ),
        (
            "source=kbd:x\nglyph-source-box=x\n",
            2,
            "font, sprites, none or auto",
        ),
        (
            "source=kbd:x\nglyph-source=font\nglyph-source=auto\n",
            3,
            "appears twice",
        ),
        (
            "source=kbd:x\nglyph-source-box=font\nglyph-source-box=auto\n",
            3,
            "appears twice",
        ),
        ("source=kbd:x\ncover=GBK\n", 2, "not one of"),
        ("source=kbd:x\ncover=U+9FFF-U+4E00\n", 2, "not one of"),
        ("source=kbd:x\ncover=U+41\n", 2, "not one of"),
        ("source=font: \n", 1, "family name"),
        ("source=font:a/b\n", 1, "family name"),
        ("source=kbd:x\nunimap=a/b\n", 2, "absolute path"),
        ("source=kbd:x\nlicense=\n", 2, "has no value"),
        ("source=file:/a\tb.psf\n", 1, "control character"),
        ("name=vtium-builtin\nsource=kbd:x\n", 0, "built-in"),
        (
            "name=.hidden\nsource=kbd:x\n",
            0,
            "cannot be a font set's name",
        ),
        ("name=a b\nsource=kbd:x\n", 0, "cannot be a font set's name"),
        ("# nothing\n", 0, words::THERE_NO_SOURCE_LAYER_LINE),
    ] {
        let (l, w) = refusal(text);
        assert_eq!(l, line, "{text:?}: {w}");
        assert!(w.contains(why), "{text:?}: {w}");
    }
}

// hex: names a .hex font by its absolute path. It takes sha256=, like
// any source named by its path, and no unimap=, because a .hex font
// maps its own code points.
//
// References:
// - ADR-1204 D5: the hex: source kind and its sha256= line.
#[test]
fn hex_names_a_hex_font_by_its_path() {
    let hash = "90a5d4dd44a5ef8d3fd02a3f397926b2f9d98640f0b86a3f050faef7bb2683b2";
    let frit = parse(&format!(
        "source=hex:/usr/share/vtium/fonts/unifont_all-17.0.03.hex\nversion=17.0.03\nsha256={hash}\n"
    ))
    .expect("the frit");
    let source = &frit.sources[0];
    assert_eq!(
        source.origin,
        Origin::Hex("/usr/share/vtium/fonts/unifont_all-17.0.03.hex".into())
    );
    assert_eq!(source.needs.sha256.as_deref(), Some(hash));
    assert_eq!(
        source.font_name().as_deref(),
        Some("/usr/share/vtium/fonts/unifont_all-17.0.03.hex")
    );
    let (_, e) = refusal("source=hex:unifont.hex\n");
    assert!(e.starts_with("hex: takes an absolute path"), "{e}");
    ignored(
        "source=hex:/u.hex\nunimap=def\n",
        2,
        "unimap= is for a source without its own map",
    );
}

// strike= names a bitmap file of the source above it, an outline or a
// bitmap font, once for each file. A built-in font and the system's
// console font take none, so vtium ignores a strike= line under one.
//
// References:
// - ADR-1204 D2: the strike= key under an outline and a bitmap source.
#[test]
fn strike_names_bitmap_files_of_the_source_above_it() {
    let frit = parse(
        "source=outline:/t.ttf\nstrike=bdf:/t12.bdf\nstrike=kbd:ter-v16n\nsource=font:Other\nstrike=file:/o.psf\n",
    )
    .expect("the frit");
    let named: Vec<Vec<(&str, usize)>> = frit
        .sources
        .iter()
        .map(|s| {
            s.strikes
                .iter()
                .map(|k| (k.spelling.as_str(), k.line))
                .collect()
        })
        .collect();
    assert_eq!(
        named,
        [
            vec![("bdf:/t12.bdf", 2), ("kbd:ter-v16n", 3)],
            vec![("file:/o.psf", 5)]
        ]
    );
    for (text, line, why) in [
        (
            "source=outline:/t.ttf\nstrike=outline:/a.ttf\n",
            2,
            "strike= takes a bitmap font",
        ),
        (
            "source=outline:/t.ttf\nstrike=bdf:/a.bdf\nstrike=bdf:/a.bdf\n",
            3,
            "strike= names this font twice",
        ),
    ] {
        let (n, e) = refusal(text);
        assert_eq!(n, line, "{text:?}");
        assert!(e.starts_with(why), "{text:?}: {e}");
    }
}

// A bitmap source and its strikes are one font at several heights, so
// each file carries its own sha256=: the line after a strike= line
// gives that strike's hash, and the source keeps its own. version=,
// check= and url= describe the font, so they go to the source after a
// strike= line too. A second sha256= for one strike refuses the frit,
// and vtium ignores one under a strike that names no file.
//
// References:
// - ADR-1204 D2: strike= under a bitmap source.
// - ADR-1204 D7: sha256= for each file the set names.
#[test]
fn each_strike_of_a_bitmap_source_carries_its_own_hash() {
    let (a, b, c) = ("a".repeat(64), "B".repeat(64), "c".repeat(64));
    let frit = parse(&format!(
        "source=bdf:/f/ter-u16n.bdf.gz
version=4.49.1
sha256={a}
             strike=bdf:/f/ter-u12n.bdf.gz
sha256={b}
url=https://example.org/terminus/
             strike=bdf:/f/ter-u14n.bdf.gz
             strike=file:/f/ter-u18n.psf
sha256={c}
"
    ))
    .expect("the frit");
    let source = &frit.sources[0];
    assert_eq!(source.needs.sha256.as_deref(), Some(a.as_str()));
    assert_eq!(
        source.needs.version.as_ref().map(|v| v.spelling.as_str()),
        Some("4.49.1")
    );
    assert_eq!(
        source.needs.url.as_deref(),
        Some("https://example.org/terminus/")
    );
    let hashes: Vec<Option<&str>> = source.strikes.iter().map(|k| k.sha256.as_deref()).collect();
    assert_eq!(
        hashes,
        [Some("b".repeat(64).as_str()), None, Some(c.as_str())]
    );
    for (text, line, why) in [
        (
            format!("source=bdf:/a.bdf\nstrike=bdf:/b.bdf\nsha256={a}\nsha256={a}\n"),
            4,
            words::SHA256_APPEARS_TWICE_ONE_STRIKE,
        ),
        (
            "source=bdf:/a.bdf\nstrike=bdf:/b.bdf\nsha256=12\n".to_owned(),
            3,
            "sha256= takes the file's SHA-256",
        ),
        // a source= line after the strikes takes its own sha256=
        (
            format!(
                "source=bdf:/a.bdf\nstrike=bdf:/b.bdf\nsource=file:/c.psf\nsha256={a}\nsha256={a}\n"
            ),
            5,
            "sha256= appears twice for one source",
        ),
    ] {
        let (n, e) = refusal(&text);
        assert_eq!(n, line, "{text:?}");
        assert!(e.starts_with(why), "{text:?}: {e}");
    }
}

// vtium-config reads a frit's layers from the layers/ folder beside a
// frit at the top of the frits' directory, puts their sources in place,
// and reads a layer= line that adds nothing as a warning.
//
// References:
// - ADR-1204 D5: layers and the splice in place.
#[test]
fn load_puts_each_layers_sources_in_place() {
    let dir = crate::scratch::Scratch::new("frit-layers");
    let layers = dir.join("layers");
    std::fs::create_dir_all(&layers).expect("the layers' folder");
    let set = dir.join("set.vtfrit");
    std::fs::write(
        &set,
        "source=font:Text\nlayer=symbols\nlayer=gone\nlayer=emoji\nlayer=emoji2\ncompress=yes\nsize=12\n",
    )
    .expect("the frit");
    std::fs::write(
        layers.join("symbols.vtlayer"),
        "# icons\nrole=symbols\nsource=font:Symbols\ncover=U+E000-U+F8FF\nfit=natural\n",
    )
    .expect("a layer");
    for name in ["emoji", "emoji2"] {
        std::fs::write(
            layers.join(format!("{name}.vtlayer")),
            "role=emoji\nsource=font:Emoji\n",
        )
        .expect("a layer");
    }
    let frit = Frit::load(&set).expect("the frit");
    let spelled: Vec<&str> = frit.sources.iter().map(|s| s.spelling.as_str()).collect();
    assert_eq!(spelled, ["font:Text", "font:Symbols", "font:Emoji"]);
    assert_eq!(frit.sources[1].cover, [(0xe000, 0xf8ff)]);
    assert_eq!(frit.size, Some(12));
    assert_eq!(
        frit.layers,
        [
            (2, "symbols".to_owned()),
            (3, "gone".to_owned()),
            (4, "emoji".to_owned()),
            (5, "emoji2".to_owned())
        ]
    );
    let warnings: Vec<String> = frit.warnings.iter().map(ToString::to_string).collect();
    let gone = layers.join("gone.vtlayer");
    assert_eq!(
        warnings,
        [
            format!(
                "{}:6: compress= has no effect here, and is ignored",
                set.display()
            ),
            format!(
                "{}:3: the layer gone is missing, because there is no file {:?}. vtium draws the font set without that layer.",
                set.display(),
                gone.display().to_string()
            ),
            format!(
                "{}:5: the layer emoji2 is a second emoji layer, after emoji on line 4. A font set holds one emoji layer, so vtium draws the font set without emoji2.",
                set.display()
            ),
        ]
    );
}

// A value in a layer that the helper refuses refuses the frit, as the
// helper refuses it, and the error names the layer's file and the
// layer's own line. A layer whose structure is wrong adds nothing, as
// the console draws the set without it, so it is a warning.
//
// References:
// - ADR-1204 D5: layers, and the splice the console makes.
#[test]
fn a_layers_error_names_the_layers_file_and_line() {
    let dir = crate::scratch::Scratch::new("frit-layer-error");
    let layers = dir.join("layers");
    std::fs::create_dir_all(&layers).expect("the layers' folder");
    let set = dir.join("set.vtfrit");
    std::fs::write(&set, "source=font:Text\nlayer=bad\n").expect("the frit");
    let bad = layers.join("bad.vtlayer");
    for (text, line, why) in [
        (
            "role=symbols\nsource=font:S\ncover=nowhere\n",
            3,
            "cover=nowhere is not one of",
        ),
        (
            "role=symbols\n\nsource=font:S\nfit=tight\n",
            4,
            words::FIT_TAKES_FILL_STRETCH_NATURAL_ROOM,
        ),
        (
            "role=symbols\n# c\n# c\nsource=font:S\ncover=nowhere\n",
            5,
            "cover=nowhere is not one of",
        ),
    ] {
        std::fs::write(&bad, text).expect("the layer");
        let e = Frit::load(&set).expect_err(text);
        assert_eq!(
            (e.file.as_path(), e.line),
            (bad.as_path(), line),
            "{text:?}"
        );
        assert!(e.why.starts_with(why), "{text:?}: {}", e.why);
    }
    // a key that applies where it stands, with no value, refuses the
    // frit; one that does not apply there is ignored whatever its value
    std::fs::write(&bad, "role=symbols\nsource=font:S\nfit=\n").expect("the layer");
    let e = Frit::load(&set).expect_err("fit= with no value");
    assert_eq!((e.file.as_path(), e.line), (bad.as_path(), 3));
    assert_eq!(e.why, "fit= has no value");
    for (text, why) in [
        (
            "role=symbols\nsource=font:S\nsource\n",
            "line 3: the line is not key=value",
        ),
        ("source=font:S\n", "line 1: a layer starts with role="),
        (
            "role=symbols\nsource=font:S\nrole=emoji\n",
            "line 3: role= appears twice",
        ),
    ] {
        std::fs::write(&bad, text).expect("the layer");
        let frit = Frit::load(&set).expect(text);
        assert_eq!(frit.sources.len(), 1, "{text:?}");
        let warned: Vec<String> = frit.warnings.iter().map(ToString::to_string).collect();
        let start = format!(
            "{}:2: the layer bad in {:?} has an error: {why}",
            set.display(),
            bad.display().to_string()
        );
        assert_eq!(warned.len(), 1, "{text:?}");
        assert!(warned[0].starts_with(&start), "{text:?}: {}", warned[0]);
        assert!(warned[0].ends_with(". vtium draws the font set without that layer."));
    }
    // a layer named unifont is a layer's name, though no frit takes it
    std::fs::write(&set, "source=font:Text\nlayer=unifont\n").expect("the frit");
    std::fs::write(
        layers.join("unifont.vtlayer"),
        "role=fallback\nsource=bdf:/usr/share/fonts/unifont.bdf.gz\n",
    )
    .expect("the layer");
    assert_eq!(Frit::load(&set).expect("the frit").sources.len(), 2);
    // the set's own error still names the set's own line, after a layer
    std::fs::write(&set, "source=font:Text\nlayer=unifont\nsize=0\n").expect("the frit");
    let e = Frit::load(&set).expect_err("size=0");
    assert_eq!((e.file.as_path(), e.line), (set.as_path(), 3));
    // a layer= line names a layer by a frit's name
    let e = parse("source=font:A\nlayer=../x\n").expect_err("../x");
    assert_eq!(e.line, 2);
}

// A key vtium does not know, or a key of the whole set, in a layer's
// file is reported with the layer's file and line and ignored alone.
// The layer's other lines join the set, and the layer's cell= does not
// become the set's cell.
//
// References:
// - ADR-1510 D2: an unknown or misplaced key is ignored alone, and the
//   rest of the set loads.
// - ADR-1200 D1, its dated note: a layer's lines follow the frit's
//   rule.
#[test]
fn a_layers_unknown_or_misplaced_key_is_ignored_alone() {
    let dir = crate::scratch::Scratch::new("frit-layer-ignored");
    let layers = dir.join("layers");
    std::fs::create_dir_all(&layers).expect("the layers' folder");
    let set = dir.join("set.vtfrit");
    std::fs::write(&set, "source=font:Text\nlayer=sym\nsize=12\n").expect("the frit");
    let sym = layers.join("sym.vtlayer");
    for (line, why) in [
        ("frob=1", "frob= is not a key vtium knows."),
        (
            "cell=8x16",
            "cell= is a font set's key, which applies to every source, so a layer cannot set it.",
        ),
        // a key that does not apply is ignored whatever its value
        (
            "cell=",
            "cell= is a font set's key, which applies to every source, so a layer cannot set it.",
        ),
        (
            "unimap=a\u{7}b",
            "unimap= describes a font set's own source, and a layer's source does not take it.",
        ),
    ] {
        std::fs::write(
            &sym,
            format!("role=symbols\nsource=font:S\n{line}\ncover=U+E000-U+F8FF\n"),
        )
        .expect("the layer");
        let frit = Frit::load(&set).unwrap_or_else(|e| panic!("{line:?} is refused: {e}"));
        let spelled: Vec<(&str, Option<&str>)> = frit
            .sources
            .iter()
            .map(|s| (s.spelling.as_str(), s.layer.as_deref()))
            .collect();
        assert_eq!(
            spelled,
            [("font:Text", None), ("font:S", Some("sym"))],
            "{line:?}"
        );
        assert_eq!(frit.sources[1].cover, [(0xe000, 0xf8ff)], "{line:?}");
        assert_eq!((frit.cell, frit.size), (None, Some(12)), "{line:?}");
        let said: Vec<(&Path, usize, &str)> = frit
            .warnings
            .iter()
            .map(|w| (w.file.as_path(), w.line, w.why.as_str()))
            .collect();
        let whole = format!("{why} {IGNORED}");
        assert_eq!(said, [(sym.as_path(), 3, whole.as_str())], "{line:?}");
    }
    // a source's key with no value above the layer's first source
    std::fs::write(&sym, "role=symbols\nfit=\nsource=font:S\n").expect("the layer");
    let frit = Frit::load(&set).unwrap_or_else(|e| panic!("fit= is refused: {e}"));
    assert_eq!(frit.sources.len(), 2);
    let said: Vec<(&Path, usize, &str)> = frit
        .warnings
        .iter()
        .map(|w| (w.file.as_path(), w.line, w.why.as_str()))
        .collect();
    let whole =
        format!("fit= comes before any source= line, so it has no source to describe. {IGNORED}");
    assert_eq!(said, [(sym.as_path(), 2, whole.as_str())]);
    // the frit reader ignores such a line of a layer's in a spliced
    // text too, though the layer reader leaves it blank first
    let text = "source=font:A\nlayer=sym\n\nsource=font:S\ncell=\nlayer=\n";
    let frit = Frit::parse_spliced(text.as_bytes(), Path::new("t"), "t", Path::new("layers"))
        .unwrap_or_else(|e| panic!("cell= is refused: {e}"));
    let said: Vec<(&Path, usize, &str)> = frit
        .warnings
        .iter()
        .map(|w| (w.file.as_path(), w.line, w.why.as_str()))
        .collect();
    let whole = format!(
        "cell= is a font set's key, which applies to every source, so a layer cannot set it. {IGNORED}"
    );
    assert_eq!(said, [(Path::new("layers/sym.vtlayer"), 3, whole.as_str())]);
}

// A key that describes a source cannot follow a layer= line: in the
// frit's own text it would describe the source above the layer= line,
// and once the layer is in place it would describe the layer's last
// source. So both readers ignore it, naming the frit's own line, and
// the helper ignores it in the spliced text too.
#[test]
fn a_source_key_after_a_layer_line_is_ignored() {
    let why = "fit= follows a layer= line, which has no source for it to describe";
    let own = parse("source=font:A\nlayer=sym\nfit=natural\n").expect("the frit");
    let said: Vec<(usize, &str)> = own
        .warnings
        .iter()
        .map(|w| (w.line, w.why.as_str()))
        .collect();
    assert!(
        matches!(said[..], [(3, w)] if w.starts_with(why)),
        "{said:?}"
    );
    let mut read = |_: &str| Ok(Some("role=symbols\nsource=font:S\n".to_owned()));
    let spliced = layer::expand("source=font:A\nlayer=sym\nfit=natural\n", &mut read).text;
    let frit = Frit::parse_spliced(spliced.as_bytes(), Path::new("t"), "t", Path::new("layers"))
        .expect("the frit");
    let e = &frit.warnings[..];
    assert!(
        matches!(e, [w] if w.file == Path::new("t") && w.line == 3 && w.why.starts_with(why)),
        "{e:?}"
    );
    assert!(frit.sources.iter().all(|s| s.fits.is_empty()));
    // a layer that adds nothing leaves the line ignored all the same
    let mut none = |_: &str| Ok(None);
    let spliced = layer::expand("source=font:A\nlayer=sym\ncover=U+E000\n", &mut none).text;
    let frit = Frit::parse_spliced(spliced.as_bytes(), Path::new("t"), "t", Path::new("layers"))
        .expect("the frit");
    let lines: Vec<usize> = frit.warnings.iter().map(|w| w.line).collect();
    assert_eq!(lines, [3]);
    assert_eq!(frit.sources[0].cover, []);
    // after a source= line of the frit, the keys describe that source
    let frit = parse("layer=sym\nsource=font:A\nfit=natural\n").expect("the frit");
    assert_eq!(frit.sources.len(), 1);
    // the spliced text marks each layer's source as the layer's
    let mut read = |_: &str| Ok(Some("role=symbols\nsource=font:S\n".to_owned()));
    let spliced = layer::expand("source=font:A\nlayer=sym\nsource=font:B\n", &mut read).text;
    let frit = Frit::parse_spliced(spliced.as_bytes(), Path::new("t"), "t", Path::new("layers"))
        .expect("the frit");
    let from: Vec<Option<&str>> = frit.sources.iter().map(|s| s.layer.as_deref()).collect();
    assert_eq!(from, [None, Some("sym"), None]);
    assert_eq!(frit.at(frit.sources[1].line), "layers/sym.vtlayer:2");
    assert_eq!(frit.place(frit.sources[2].line).own, 3);
}

// ADR-1200 D1: compress= has nothing to act on, so a frit carrying it
// is accepted, with one warning naming the file and the line.
#[test]
fn compress_is_accepted_with_one_warning_naming_its_line() {
    for value in ["yes", "no", "zstd"] {
        let r = parse(&format!("source=kbd:x\n\ncompress={value}\n")).expect("accepted");
        let lines: Vec<String> = r.warnings.iter().map(ToString::to_string).collect();
        assert_eq!(
            lines,
            ["/r/t.vtfrit:3: compress= has no effect here, and is ignored"],
            "compress={value}"
        );
    }
    assert_eq!(parse("source=kbd:x\n").expect("parses").warnings, []);
}

/// The codepoints `cover=VALUE` lets a source give.
fn count(value: &str) -> u32 {
    let r = parse(&format!("source=kbd:x\ncover={value}\n")).expect("parses");
    r.sources[0].cover.iter().map(|&(a, b)| b - a + 1).sum()
}

// ADR-1200 D1: each named set is its standard's repertoire as its
// Unicode mapping file gives it (tools/cover-tables/provenance.tsv),
// so a regenerated table that moves fails here
#[test]
fn the_named_sets_hold_their_files_codepoints() {
    for (name, codepoints) in [
        ("ascii", 95),
        ("latin-1", 95 + 96),
        ("gb2312", 7_445),
        ("gbk", 21_920),
        ("big5", 13_704),
        ("jis-x-0208", 6_879),
        ("ks-x-1001", 8_224),
    ] {
        assert_eq!(count(name), codepoints, "{name}");
    }
    let r = parse(
        "source=kbd:x\ncover=jis-x-0208\nsource=kbd:y\ncover=big5\ncover=ascii\n\
         source=kbd:z\ncover=gbk\n",
    )
    .expect("parses");
    let [jis, big5, gbk] = [0, 1, 2].map(|i| &r.sources[i]);
    assert!(jis.covers(0x3042) && jis.covers(0x4e9c) && !jis.covers(0x41));
    assert!(!jis.covers(0xac00), "no Hangul in JIS X 0208");
    assert!(big5.covers(0x41) && big5.covers(0x7e) && !big5.covers(0x7f));
    assert!(big5.covers(0x4e00) && !big5.covers(0xac00));
    assert!(gbk.covers(0x9fa5) && gbk.covers(0x20ac) && !gbk.covers(0xac00));
    let r = parse("source=kbd:x\ncover=gb2312\nsource=kbd:y\ncover=ks-x-1001\n").expect("parses");
    let [gb2312, ks] = [0, 1].map(|i| &r.sources[i]);
    // 啊 opens GB 2312's hanzi; 丂 is GBK's alone
    assert!(gb2312.covers(0x554a) && !gb2312.covers(0x4e02) && !gb2312.covers(0x41));
    // 가 is KS X 1001's; 갂 is UHC's alone
    assert!(ks.covers(0xac00) && !ks.covers(0xac02) && ks.covers(0x4f3d));
    // the ranges are merged and sorted
    assert!(
        big5.cover.windows(2).all(|w| w[0].1 + 1 < w[1].0),
        "{:?}",
        &big5.cover[..4]
    );
}

// src/cover.rs is what tools/cover-tables wrote: an edit by hand that
// keeps each set's count still moves its SHA-256, which the generator
// writes beside it and its check compares
#[test]
fn the_named_sets_are_the_tables_the_generator_wrote() {
    let digest = vtium_font::sha256_hex(&vtium_font::Sha256::digest(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/cover.rs"
    ))));
    assert_eq!(
        digest,
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/cover.rs.sha256")).trim()
    );
}

#[test]
fn a_sources_cover_lines_are_one_sorted_union() {
    let r = parse(
        "source=kbd:x\ncover=U+2500-U+257F\ncover=U+0045-U+0090\ncover=ascii\ncover=U+257F\n\
         cover=U+2580-U+259F\ncover=U+00A0\n",
    )
    .expect("parses");
    assert_eq!(
        r.sources[0].cover,
        [(0x20, 0x90), (0xa0, 0xa0), (0x2500, 0x259f)]
    );
    let s = &r.sources[0];
    assert!(s.covers(0x20) && s.covers(0x90) && !s.covers(0x91) && !s.covers(0x1f));
    assert!(s.covers(0xa0) && !s.covers(0xa1) && s.covers(0x259f) && !s.covers(0x25a0));
}

#[test]
fn a_line_past_its_bound_and_a_nul_are_refused() {
    let long = format!("source=kbd:{}\n", "x".repeat(FRIT_LINE_MAX));
    assert_eq!(refusal(&long).0, 1);
    assert_eq!(refusal("source=kbd:x\0\n").0, 1);
    let many = "source=kbd:x\n".repeat(FRIT_SOURCES_MAX + 1);
    assert_eq!(refusal(&many).0, FRIT_SOURCES_MAX + 1);
    let e = Frit::parse(&[0xff], Path::new("/r/t.vtfrit"), "t").expect_err("refused");
    assert_eq!(e.why, words::UTF_8);
}

#[test]
fn the_error_names_the_file_and_line() {
    let e = parse("source=kbd:x\nsize=1\n").expect_err("refused");
    assert_eq!(
        e.to_string(),
        "/r/t.vtfrit:2: size= takes a size in points from 6 to 96"
    );
}

// The four keys under a source say which font it needs: the lowest
// version, characters the right font holds, a path source's SHA-256
// and the font's upstream page. A source with none of them needs
// nothing beyond its name.
//
// References:
// - ADR-1204 D7: the four keys.
#[test]
fn the_four_keys_describe_the_font_a_source_needs() {
    let hash = "D961C1B781627BF417F9B340693D64FC219E0113AD3A3AF1A3424C7AA373EF79";
    let r = parse(&format!(
        "source=font:JetBrainsMono Nerd Font Mono\n\
         version=3.4.0\n\
         check=U+E0B0\n\
         check = U+F000-U+F002\n\
         check=U+E0B1\n\
         url=https://github.com/ryanoasis/nerd-fonts/releases/tag/v3.4.0\n\
         source=bdf:/usr/share/vtium/fonts/ter-u16n.bdf.gz\n\
         sha256={hash}\n\
         version=4.49.1\n\
         source=kbd:lat9w-16\n"
    ))
    .expect("parses");
    let nerd = &r.sources[0].needs;
    assert_eq!(
        nerd.version.as_ref().map(|v| v.spelling.as_str()),
        Some("3.4.0")
    );
    assert_eq!(nerd.check, [(0xe0b0, 0xe0b1), (0xf000, 0xf002)]);
    assert_eq!(nerd.sha256, None);
    assert_eq!(
        nerd.url.as_deref(),
        Some("https://github.com/ryanoasis/nerd-fonts/releases/tag/v3.4.0")
    );
    let terminus = &r.sources[1].needs;
    assert_eq!(
        terminus.sha256.as_deref(),
        Some(hash.to_lowercase().as_str())
    );
    assert_eq!(terminus.version, Version::parse("4.49.1"), "{terminus:?}");
    assert!(r.sources[2].needs.is_empty());
}

// A malformed value and a key given twice for one source are each
// refused, naming the line, as every other key of the frit is.
// `sha256=` under a source that names no file, `version=` and `check=`
// under a source that names no font a person installs, and a key with
// no source above it are ignored, as other keys where they cannot
// apply are.
#[test]
fn a_malformed_requirement_is_refused_naming_its_line() {
    let hash = "a".repeat(64);
    let cases: [(String, &str); 14] = [
        (
            "source=kbd:x\nversion=v2\n".into(),
            "version=v2 is not a version. Write the version as numbers separated by dots, such as 2.304.",
        ),
        (
            "source=kbd:x\nversion=2..3\n".into(),
            "version=2..3 is not a version. Write the version as numbers separated by dots, such as 2.304.",
        ),
        (
            "source=kbd:x\nversion=1.2.3.4.5.6.7.8.9\n".into(),
            "version=1.2.3.4.5.6.7.8.9 is not a version. Write the version as numbers separated by dots, such as 2.304.",
        ),
        (
            "source=kbd:x\nversion=1\nversion=2\n".into(),
            "version= appears twice for one source",
        ),
        (
            "source=kbd:x\ncheck=E0B0\n".into(),
            "check=E0B0 is not one of U+XXXX or U+XXXX-U+YYYY",
        ),
        (
            "source=kbd:x\ncheck=ascii\n".into(),
            "check=ascii is not one of U+XXXX or U+XXXX-U+YYYY",
        ),
        (
            "source=kbd:x\ncheck=U+E0B1-U+E0B0\n".into(),
            "check=U+E0B1-U+E0B0 is not one of U+XXXX or U+XXXX-U+YYYY",
        ),
        (
            format!("source=file:/f.psf\nsha256={}\n", &hash[1..]),
            words::SHA256_TAKES_FILE_SHA_256_64,
        ),
        (
            format!("source=file:/f.psf\nsha256={}g\n", &hash[1..]),
            words::SHA256_TAKES_FILE_SHA_256_64,
        ),
        (
            format!("source=file:/f.psf\nsha256={hash}\nsha256={hash}\n"),
            "sha256= appears twice for one source",
        ),
        (
            "source=kbd:x\nurl=github.com/x\n".into(),
            "url=github.com/x is not a web address. Give the font's page as an address that starts with https:// or http://.",
        ),
        (
            "source=kbd:x\nurl=https://\n".into(),
            "url=https:// is not a web address. Give the font's page as an address that starts with https:// or http://.",
        ),
        (
            "source=kbd:x\nurl=https://a b\n".into(),
            "url=https://a b is not a web address. Give the font's page as an address that starts with https:// or http://.",
        ),
        (
            "source=kbd:x\nurl=https://a\nurl=https://b\n".into(),
            "url= appears twice for one source",
        ),
    ];
    for (text, why) in cases {
        let lines = text.lines().count();
        assert_eq!(refusal(&text), (lines, why.to_owned()), "{text}");
    }
}

// A layer's source says which font it needs as a set's own source
// does, and a bad value there names the layer's file and line.
//
// References:
// - ADR-1204 D7: the four keys follow a source in a set or in a layer.
#[test]
fn a_layers_source_says_which_font_it_needs() {
    let dir = crate::scratch::Scratch::new("frit-layer-needs");
    let layers = dir.join("layers");
    std::fs::create_dir_all(&layers).expect("the layers' folder");
    let set = dir.join("set.vtfrit");
    std::fs::write(&set, "source=font:Text\nlayer=nerd\n").expect("the frit");
    std::fs::write(
        layers.join("nerd.vtlayer"),
        "role=symbols\nsource=font:Symbols Nerd Font Mono\nversion=3.4.0\ncheck=U+E0B0\nurl=https://example.org/nerd\n",
    )
    .expect("a layer");
    let frit = Frit::load(&set).expect("the frit");
    let needs = &frit.sources[1].needs;
    assert_eq!(frit.sources[1].layer.as_deref(), Some("nerd"));
    assert_eq!(needs.version, Version::parse("3.4.0"));
    assert_eq!(needs.check, [(0xe0b0, 0xe0b0)]);
    assert_eq!(needs.url.as_deref(), Some("https://example.org/nerd"));
    std::fs::write(
        layers.join("nerd.vtlayer"),
        "role=symbols\nsource=outline:/s/SymbolsNerdFontMono.ttf\nsha256=00\n",
    )
    .expect("a layer");
    let e = Frit::load(&set).expect_err("refused");
    assert_eq!(e.file, layers.join("nerd.vtlayer"));
    assert_eq!(e.line, 3);
    assert!(
        e.why.starts_with("sha256= takes the file's SHA-256"),
        "{}",
        e.why
    );
}

// A version compares number by number, a missing number counting as
// 0, and a font's version string gives its first run of numbers.
#[test]
fn versions_compare_number_by_number() {
    let v = |s: &str| Version::parse(s).expect("a version");
    assert!(v("2.10") > v("2.9"));
    assert!(v("2.304") > v("2.31"));
    assert!(v("17.0.03") == v("17.0.3"));
    assert!(v("3.4") == v("3.4.0"));
    assert!(v("4.49.1") > v("4.49"));
    assert!(v("4.48") < v("4.49.1"));
    let found = |s: &str| Version::in_string(s).map(|v| v.spelling);
    assert_eq!(
        found("Version 2.304; ttfautohint (v1.8.4.7-5d5b)").as_deref(),
        Some("2.304")
    );
    assert_eq!(found("3.000").as_deref(), Some("3.000"));
    assert_eq!(found("Version 1.2.").as_deref(), Some("1.2"));
    assert_eq!(found("Version 1..2").as_deref(), Some("1"));
    assert_eq!(found("Version one"), None);
    assert_eq!(
        found("1.2.3.4.5.6.7.8.9.10").as_deref(),
        Some("1.2.3.4.5.6.7.8")
    );
}

// A Nerd Fonts build states its base font's version first and the
// Nerd Fonts release after "Nerd Fonts". A set names a Nerd Fonts build
// by that release, so the release is the version vtium compares.
//
// References:
// - ADR-1204 D8: the Nerd Fonts builds are named by their Nerd Fonts
//   release, such as Symbols Nerd Font Mono 3.4.0.
#[test]
fn a_nerd_fonts_build_gives_its_nerd_fonts_release() {
    let found = |s: &str| Version::in_string(s).map(|v| v.spelling);
    assert_eq!(
        found("Version 001.000;Nerd Fonts 3.5.1").as_deref(),
        Some("3.5.1")
    );
    assert_eq!(
        found("Version 2111.001;GOOG;CascadiaCode-Regular;Nerd Fonts 3.3.0").as_deref(),
        Some("3.3.0")
    );
    assert_eq!(
        found("Version 2.304; ttfautohint (v1.8.4.7-5d5b);Nerd Fonts 3.4.0").as_deref(),
        Some("3.4.0")
    );
    let wanted = Version::parse("3.4.0");
    assert!(Version::in_string("Version 001.000;Nerd Fonts 3.5.1") > wanted);
    assert!(Version::in_string("Version 2111.001;Nerd Fonts 3.3.0") < wanted);
    // "Nerd Fonts" with no version after it leaves the first version
    assert_eq!(found("Version 1.5; Nerd Fonts").as_deref(), Some("1.5"));
}

/// `text` with its line `n`, from 1, left blank, so that every other
/// line keeps its number.
fn without_line(text: &str, n: usize) -> String {
    text.split('\n')
        .zip(1usize..)
        .map(|(line, at)| if at == n { "" } else { line })
        .collect::<Vec<_>>()
        .join("\n")
}

/// What a frit reads to, apart from its own text and its warnings, so
/// that a frit read with a line ignored compares equal to the frit read
/// without that line.
fn read_to(mut frit: Frit) -> Frit {
    frit.text.clear();
    frit.warnings.clear();
    frit
}

/// Checks that the frit `text` reads, with one warning, which names line
/// `n` and starts with `why`, and that the frit reads as it would with
/// that line left out. vtium reports the line and ignores it alone.
fn ignored(text: &str, n: usize, why: &str) {
    let frit = parse(text).unwrap_or_else(|e| panic!("{text:?} is refused: {e}"));
    let said: Vec<(usize, &str)> = frit
        .warnings
        .iter()
        .map(|w| (w.line, w.why.as_str()))
        .collect();
    assert_eq!(said.len(), 1, "{text:?}: {said:?}");
    assert_eq!(said[0].0, n, "{text:?}: {said:?}");
    assert!(said[0].1.starts_with(why), "{text:?}: {}", said[0].1);
    assert!(
        said[0].1.ends_with(words::VTIUM_IGNORES_LINE),
        "{text:?}: {}",
        said[0].1
    );
    let without = parse(&without_line(text, n)).expect("the frit without the line");
    assert_eq!(read_to(frit), read_to(without), "{text:?}");
}

// A key vtium does not know changes one setting at most, so vtium
// reports it with its file and line, ignores it, and reads the rest of
// the font set, whatever its value. A newer release's key in a font
// set then costs an older vtium only that key.
//
// References:
// - ADR-1510 D2: a key vtium does not know is ignored alone, in a font
//   set as in vtium.conf.
// - ADR-1200 D1, its note of 2026-11-22: the frit reader follows D2.
#[test]
fn an_unknown_key_is_reported_and_ignored_alone() {
    for (text, n, why) in [
        (
            "source=kbd:x\nbogus=1\ncover=ascii\n",
            2,
            "bogus= is not a key vtium knows.",
        ),
        (
            "bogus=1\nsource=kbd:x\n",
            1,
            "bogus= is not a key vtium knows.",
        ),
        // the store's keys are not a frit's (ADR-1200 D1's key table)
        (
            "source=font:x\npackage=terminus-font\n",
            2,
            "package= is not a key vtium knows.",
        ),
        // a range that a newer release adds is a key of its own
        (
            "source=kbd:x\nglyph-source-boxes=font\n",
            2,
            "glyph-source-boxes= is not a key vtium knows.",
        ),
        (
            "source=kbd:x\nglyph-source-=font\n",
            2,
            "glyph-source-= is not",
        ),
        // vtium cannot tell which values an unknown key takes
        (
            "source=kbd:x\nbogus=\n",
            2,
            "bogus= is not a key vtium knows.",
        ),
        ("source=kbd:x\nbogus=a\tb\nsize=12\n", 2, "bogus= is not"),
        // nor which values a range it does not know takes
        (
            "source=kbd:x\nglyph-source-boxes=\n",
            2,
            "glyph-source-boxes= is not a key vtium knows.",
        ),
        (
            "source=kbd:x\nglyph-source-boxes=a\tb\nsize=12\n",
            2,
            "glyph-source-boxes= is not",
        ),
    ] {
        ignored(text, n, why);
    }
    // each key the reader reads is a key vtium knows, so none of them
    // is ignored as unknown, whatever its value
    let ranges = GLYPH_SOURCE_RANGES.map(|(range, _)| format!("glyph-source-{range}"));
    for key in KEYS
        .iter()
        .copied()
        .chain(ranges.iter().map(String::as_str))
    {
        let text = format!("source=outline:/x.ttf\n{key}=zz\n");
        let said = match parse(&text) {
            Ok(frit) => frit.warnings.iter().map(|w| w.why.clone()).collect(),
            Err(e) => vec![e.why],
        };
        assert!(
            said.iter()
                .all(|why| !why.contains("is not a key vtium knows")),
            "{key}: {said:?}"
        );
    }
    let e = parse("source=kbd:x\nbogus=1\n").expect("the frit");
    assert_eq!(
        e.warnings[0].to_string(),
        "/r/t.vtfrit:2: bogus= is not a key vtium knows. vtium ignores this line and reads the rest of the font set."
    );
}

// A known key where it cannot apply is ignored as an unknown key is:
// a key that describes a source, with no source above it to describe,
// or under a source that cannot take it. vtium reports it, ignores it,
// and reads the rest of the font set.
//
// References:
// - ADR-1510 D2: a known key that stands where it does not apply counts
//   as an unknown key, and the examples for a font set.
// - ADR-1200 D1, its note of 2026-11-22: the keys a source cannot take.
#[test]
fn a_key_where_it_does_not_apply_is_reported_and_ignored_alone() {
    let hash = "a".repeat(64);
    let mut cases: Vec<(String, usize, &str)> = Vec::new();
    // a source's key with no source line above it
    for key in [
        "unimap=lat1u",
        "cover=ascii",
        "cp-size=8",
        "script-source=kbd:x",
        "strike=bdf:/a.bdf",
        "version=1",
        "check=U+E0B0",
        "url=https://a",
        "style=bold",
        "fit=fill",
        "render=bitmap",
    ] {
        let k = key.split('=').next().unwrap_or_default();
        cases.push((format!("{key}\nsource=kbd:x\n"), 1, k));
    }
    for (text, n, why) in [
        // render= under a bitmap source
        (
            "source=kbd:x\nrender=smooth\n",
            2,
            "the source above this render= line is a bitmap font",
        ),
        (
            "source=file:/x.psf\nrender=bitmap\n",
            2,
            "the source above this render= line",
        ),
        (
            "source=bdf:/x.bdf\nrender=bitmap\n",
            2,
            "the source above this render= line",
        ),
        (
            "source=hex:/x.hex\nrender=bitmap\n",
            2,
            "the source above this render= line",
        ),
        (
            "source=builtin:unifont\nrender=bitmap\n",
            2,
            "the source above this render= line",
        ),
        (
            "source=vconsole\nrender=bitmap\n",
            2,
            "the source above this render= line",
        ),
        (
            "source=console:2\nrender=bitmap\n",
            2,
            "the source above this render= line",
        ),
        // whatever its value, under a source that cannot take it
        (
            "source=kbd:x\nrender=crisp\n",
            2,
            "the source above this render= line",
        ),
        // cp-size= under a font that is not a CPI font
        (
            "source=bdf:/x.bdf\ncp-size=8\n",
            2,
            "cp-size= is for a CPI font",
        ),
        (
            "source=builtin:unifont\ncp-size=8\n",
            2,
            "cp-size= is for a CPI font",
        ),
        (
            "source=console:1\ncp-size=8\n",
            2,
            "cp-size= is for a CPI font",
        ),
        (
            "source=outline:/x.ttf\ncp-size=12\n",
            2,
            "cp-size= is for a CPI font",
        ),
        // unimap= under a source with its own map
        (
            "source=bdf:/x.bdf\nunimap=x\n",
            2,
            "unimap= is for a source without its own map",
        ),
        (
            "source=outline:/x.ttf\nunimap=x\n",
            2,
            "unimap= is for a source",
        ),
        (
            "source=builtin:unifont\nunimap=x\n",
            2,
            "unimap= is for a source",
        ),
        // script-source= under an outline font
        (
            "source=outline:/x.ttf\nscript-source=kbd:x\n",
            2,
            "script-source= is for a bitmap font",
        ),
        // strike= under a font built into vtium or the console's font
        (
            "source=builtin:unifont\nstrike=bdf:/a.bdf\n",
            2,
            "strike= is for a font you install",
        ),
        (
            "source=vconsole\nstrike=bdf:/a.bdf\n",
            2,
            "strike= is for a font you install",
        ),
        (
            "source=console:2\nstrike=bdf:/a.bdf\n",
            2,
            "strike= is for a font you install",
        ),
        // version= and check= under a font nobody installs
        (
            "source=builtin:unscii-8\ncheck=U+4E2D\n",
            2,
            "check= is for a font you install",
        ),
        (
            "source=builtin:unifont\nversion=15.1\n",
            2,
            "version= is for a font you install",
        ),
        (
            "source=vconsole\ncheck=U+0041\n",
            2,
            "check= is for a font you install",
        ),
        (
            "source=console:1\nversion=1\n",
            2,
            "version= is for a font you install",
        ),
    ] {
        cases.push((text.to_owned(), n, why));
    }
    // sha256= under a source or a strike that names no file
    cases.push((
        format!("source=font:Fira Code\nsha256={hash}\n"),
        2,
        "sha256= is for a source named by its path",
    ));
    cases.push((
        format!("source=bdf:/a.bdf\nstrike=kbd:ter-v12n\nsha256={hash}\n"),
        3,
        "sha256= is for a strike named by its path",
    ));
    cases.push((
        format!("source=bdf:/a.bdf\nstrike=bdf:/b.bdf\nsource=kbd:x\nsha256={hash}\n"),
        4,
        "sha256= is for a source named by its path",
    ));
    // a source's key after a layer= line, which has no source to describe
    cases.push((
        "source=font:A\nlayer=sym\nfit=natural\n".to_owned(),
        3,
        "fit= follows a layer= line",
    ));
    // whatever its value, an empty one or one with a control character
    // included, since vtium does not read the value of a key where it
    // does not apply
    for (text, n, why) in [
        (
            "fit=\nsource=kbd:x\n",
            1,
            "fit= comes before any source= line",
        ),
        (
            "cover=\nsource=kbd:x\n",
            1,
            "cover= comes before any source= line",
        ),
        (
            "style=bo\u{7}ld\nsource=kbd:x\n",
            1,
            "style= comes before any source= line",
        ),
        (
            "source=kbd:x\nrender=\n",
            2,
            "the source above this render= line",
        ),
        (
            "source=builtin:unifont\nunimap=a\u{7}b\n",
            2,
            "unimap= is for a source",
        ),
        (
            "source=bdf:/x.bdf\ncp-size=\n",
            2,
            "cp-size= is for a CPI font",
        ),
        (
            "source=outline:/x.ttf\nscript-source=\n",
            2,
            "script-source= is for a bitmap font",
        ),
        (
            "source=vconsole\nstrike=\n",
            2,
            "strike= is for a font you install",
        ),
        (
            "source=builtin:unifont\nversion=\n",
            2,
            "version= is for a font you install",
        ),
        (
            "source=font:Fira Code\nsha256=\n",
            2,
            "sha256= is for a source named by its path",
        ),
        (
            "source=bdf:/a.bdf\nstrike=kbd:ter-v12n\nsha256=\n",
            3,
            "sha256= is for a strike named by its path",
        ),
        (
            "source=font:A\nlayer=sym\nfit=\n",
            3,
            "fit= follows a layer= line",
        ),
    ] {
        cases.push((text.to_owned(), n, why));
    }
    for (text, n, why) in &cases {
        ignored(text, *n, why);
    }
    // an ignored line changes nothing that a later line reads: the
    // strike= line under the built-in font is ignored, so the sha256=
    // after it is the source's, which names no file
    let frit = parse(&format!(
        "source=builtin:unifont\nstrike=bdf:/a.bdf\nsha256={hash}\nsource=bdf:/b.bdf\nsha256={hash}\n"
    ))
    .expect("the frit");
    let lines: Vec<usize> = frit.warnings.iter().map(|w| w.line).collect();
    assert_eq!(lines, [2, 3]);
    assert_eq!(frit.sources[0].strikes, []);
    assert_eq!(frit.sources[1].needs.sha256.as_deref(), Some(hash.as_str()));
}

// A layer's lines follow the frit's rule. In the text the helper reads,
// with a layer's lines in place, a key of the whole set, a key only a
// frit's own source takes, and a key vtium does not know are each
// reported with the layer's file and line, and ignored. The layer's
// sources stay in the set.
//
// References:
// - ADR-1510 D2: a key of the whole set inside a layer is out of place.
// - ADR-1200 D1, its note of 2026-11-22: a layer's lines follow the
//   frit's rule.
// - ADR-1204 D5: the keys a layer holds, and the splice in place.
#[test]
fn a_key_a_layer_cannot_hold_is_reported_and_ignored_alone() {
    // the frit's line 2 adds the layer sym, whose role= line is blank
    // in the spliced text, so the layer's lines keep their numbers
    let spliced = |line: &str| {
        format!(
            "source=font:A\nlayer=sym\n\nsource=font:S\n{line}\ncover=U+E000-U+F8FF\nlayer=\nsize=12\n"
        )
    };
    for (line, why) in [
        ("frob=1", "frob= is not a key vtium knows."),
        ("cell=8x16", "cell= is a font set's key"),
        ("size=14", "size= is a font set's key"),
        ("name=other", "name= is a font set's key"),
        ("license=MIT", "license= is a font set's key"),
        ("compress=yes", "compress= is a font set's key"),
        ("glyph-source=font", "glyph-source= is a font set's key"),
        (
            "glyph-source-box=font",
            "glyph-source-box= is a font set's key",
        ),
        ("antialias=no", "antialias= is a font set's key"),
        ("hinting=full", "hinting= is a font set's key"),
        ("line-spacing=10", "line-spacing= is a font set's key"),
        ("unimap=lat1u", "unimap= describes a font set's own source"),
        ("cp-size=8", "cp-size= describes a font set's own source"),
        (
            "script-source=kbd:x",
            "script-source= describes a font set's own source",
        ),
    ] {
        let text = spliced(line);
        let frit = Frit::parse_spliced(text.as_bytes(), Path::new("t"), "t", Path::new("layers"))
            .unwrap_or_else(|e| panic!("{line:?} is refused: {e}"));
        let said: Vec<String> = frit.warnings.iter().map(ToString::to_string).collect();
        assert_eq!(said.len(), 1, "{line:?}: {said:?}");
        let start = format!("layers/sym.vtlayer:3: {why}");
        assert!(said[0].starts_with(&start), "{line:?}: {}", said[0]);
        assert!(
            said[0].ends_with(words::VTIUM_IGNORES_LINE),
            "{line:?}: {}",
            said[0]
        );
        let spelled: Vec<(&str, Option<&str>)> = frit
            .sources
            .iter()
            .map(|s| (s.spelling.as_str(), s.layer.as_deref()))
            .collect();
        assert_eq!(
            spelled,
            [("font:A", None), ("font:S", Some("sym"))],
            "{line:?}"
        );
        assert_eq!(frit.sources[1].cover, [(0xe000, 0xf8ff)], "{line:?}");
        // the set's own keys are the frit's alone
        assert_eq!(
            (
                frit.name.as_str(),
                frit.size,
                frit.cell,
                frit.license.as_deref()
            ),
            ("t", Some(12), None, None),
            "{line:?}"
        );
        assert_eq!(frit.sources[1].cp_size, None, "{line:?}");
        assert_eq!(frit.sources[1].unimap, None, "{line:?}");
        assert_eq!(frit.sources[1].script_sources, [], "{line:?}");
        assert_eq!(
            (
                frit.glyph_source.as_slice(),
                frit.antialias,
                frit.hinting,
                frit.line_spacing
            ),
            (&[][..], Antialias::Auto, Hinting::Light, None),
            "{line:?}"
        );
    }
    // a layer checked on its own reads as far as its role, with the
    // same rule for a key under a source that cannot take it, and
    // gives a warning for each line it ignores, in the order of lines:
    // the lines the layer reader leaves blank and the lines the frit
    // reader ignores alike
    let (role, warnings) = Frit::parse_layer(
        b"role=symbols\nsource=builtin:unifont\nfrob=1\nrender=smooth\ncell=8x16\n",
        Path::new("layers/sym.vtlayer"),
        "sym",
    )
    .expect("the layer");
    assert_eq!(role, layer::Role::Symbols);
    let warnings: Vec<String> = warnings.iter().map(ToString::to_string).collect();
    assert_eq!(
        warnings,
        [
            format!("layers/sym.vtlayer:3: frob= is not a key vtium knows. {IGNORED}"),
            format!(
                "layers/sym.vtlayer:4: the source above this render= line is a bitmap font, whose characters always have sharp edges, so render= does not apply to it. {IGNORED}"
            ),
            format!(
                "layers/sym.vtlayer:5: cell= is a font set's key, which applies to every source, so a layer cannot set it. {IGNORED}"
            ),
        ]
    );
}

// A bad value of a key that applies, or a malformed line, still refuses
// the whole font set, though a line above it was ignored: a font set
// has no smaller part to drop, and a half-read set draws the wrong
// glyphs.
//
// References:
// - ADR-1510 D2: a bad value of a key that applies still drops what
//   holds the key, which for a font set is the whole set.
// - ADR-1200 D1: a malformed line or a bad value refuses the frit.
#[test]
fn a_bad_value_or_a_malformed_line_still_refuses_the_font_set() {
    for (text, n, why) in [
        (
            "source=kbd:x\nbogus=1\ncp-size=12\n",
            3,
            words::CP_SIZE_8_14_16,
        ),
        (
            "source=kbd:x\nbogus=1\njust words\n",
            3,
            font_words::NOT_KEY_VALUE,
        ),
        (
            "source=bdf:/x.bdf\ncp-size=8\nsize=97\n",
            3,
            "size= takes a size in points",
        ),
        (
            "render=smooth\nsource=outline:/x.ttf\nrender=crisp\n",
            3,
            words::RENDER_TAKES_BITMAP_SMOOTH,
        ),
        (
            "source=kbd:x\nbogus=1\nlicense=\n",
            3,
            "license= has no value",
        ),
        (
            "source=kbd:x\nbogus=1\nname=a\nname=b\n",
            4,
            "name= appears twice",
        ),
        // a key that applies where it stands, with no usable value
        ("cell=\nsource=kbd:x\n", 1, "cell= has no value"),
        ("source=kbd:x\nfit=\n", 2, "fit= has no value"),
        ("source=kbd:x\nlayer=\n", 2, "layer= has no value"),
        ("source=kbd:x\ncompress=\n", 2, "compress= has no value"),
        ("source=file:/a.psf\nurl=\n", 2, "url= has no value"),
        (
            "source=kbd:x\nunimap=a\u{7}b\n",
            2,
            "unimap= contains a control character",
        ),
        (
            "source=bdf:/a.bdf\nstrike=bdf:/b.bdf\nsha256=\n",
            3,
            "sha256= has no value",
        ),
        (
            "source=kbd:x\nfrob=1\nsource=file:relative.psf\n",
            3,
            "file: takes an absolute path",
        ),
    ] {
        let (at, said) = refusal(text);
        assert_eq!(at, n, "{text:?}: {said}");
        assert!(said.starts_with(why), "{text:?}: {said}");
    }
    // in a layer's lines too, the error naming the layer's file and line
    let text = "source=font:A\nlayer=sym\n\nsource=font:S\nfrob=1\nfit=tight\nlayer=\n";
    let e = Frit::parse_spliced(text.as_bytes(), Path::new("t"), "t", Path::new("layers"))
        .expect_err("fit=tight");
    assert_eq!(
        (e.file.as_path(), e.line),
        (Path::new("layers/sym.vtlayer"), 4)
    );
    assert!(
        e.why
            .starts_with(words::FIT_TAKES_FILL_STRETCH_NATURAL_ROOM),
        "{}",
        e.why
    );
}
