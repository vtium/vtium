use super::*;

/// The small shaders these tests translate, each written for them in
/// Ghostty's style.
const GRADIENT: &str = include_str!("fixtures/gradient.glsl");
const IDENTITY: &str = include_str!("fixtures/identity.glsl");
const DESKTOP: &str = include_str!("fixtures/desktop.glsl");
const READS: &str = include_str!("fixtures/reads.glsl");

const OPTIONS: Options = Options {
    version: Version::Core430,
    encode: true,
};

/// `source` with each `//` comment taken out, which is how the prelude
/// writes its comments.
fn code_of(source: &str) -> String {
    source
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// How many times `word` stands as a whole word in `text`.
fn uses(text: &str, word: &str) -> usize {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|w| *w == word)
        .count()
}

// The author's file follows a `#line 1` directive unchanged, so the
// driver numbers its lines from 1, and main() comes after it.
#[test]
fn the_file_follows_line_1_unchanged_and_main_comes_after() {
    for code in [GRADIENT, IDENTITY, DESKTOP, READS] {
        let t = translate(code, OPTIONS);
        let lines: Vec<&str> = t.source.lines().collect();
        let first = t.first_line - 1;
        assert_eq!(lines[first - 1], "#line 1");
        assert_eq!(t.file_lines, code.lines().count());
        assert_eq!(
            lines[first..first + t.file_lines].join("\n"),
            code.trim_end_matches('\n'),
        );
        assert!(!t.newline_added);
        let rest = lines[first + t.file_lines..].join("\n");
        assert_eq!(rest, MAIN_ENCODED.trim_end_matches('\n'));
        assert!(rest.contains("\nvoid main() {\n"), "{rest}");
        assert!(t.source.contains(code));
    }
}

// The prelude declares each of Ghostty's names once, as a uniform of its
// type, and neither the prelude nor main() reads any of them. So only the
// author's code can make a name active.
#[test]
fn each_name_is_one_uniform_and_vtium_s_code_reads_none() {
    let t = translate("", OPTIONS);
    let code = code_of(&t.source);
    for u in UNIFORMS {
        let declared = match u.array {
            Some(n) => format!("uniform {} {}[{n}];", u.glsl, u.name),
            None => format!("uniform {} {};", u.glsl, u.name),
        };
        assert_eq!(
            t.source.lines().filter(|l| *l == declared).count(),
            1,
            "{declared}"
        );
        assert_eq!(uses(&code, u.name), 1, "{}", u.name);
    }
    assert_eq!(
        t.source
            .lines()
            .filter(|l| *l == "uniform sampler2D iChannel0;")
            .count(),
        1
    );
    for (n, style) in [
        "CURSORSTYLE_BLOCK",
        "CURSORSTYLE_BLOCK_HOLLOW",
        "CURSORSTYLE_BAR",
        "CURSORSTYLE_UNDERLINE",
        "CURSORSTYLE_LOCK",
    ]
    .iter()
    .enumerate()
    {
        assert!(
            t.source
                .lines()
                .any(|l| l == format!("#define {style} {n}")),
            "{style}"
        );
    }
}

// The table holds the names of Ghostty's prelude with their types, and
// gives each what ADR-1304 D20's table says.
#[test]
fn the_table_holds_ghostty_s_names_and_what_vtium_gives_them() {
    let names: Vec<(&str, &str, Option<u16>)> =
        UNIFORMS.iter().map(|u| (u.name, u.glsl, u.array)).collect();
    assert_eq!(
        names,
        [
            ("iResolution", "vec3", None),
            ("iTime", "float", None),
            ("iTimeDelta", "float", None),
            ("iFrameRate", "float", None),
            ("iFrame", "int", None),
            ("iChannelTime", "float", Some(4)),
            ("iChannelResolution", "vec3", Some(4)),
            ("iMouse", "vec4", None),
            ("iDate", "vec4", None),
            ("iSampleRate", "float", None),
            ("iCurrentCursor", "vec4", None),
            ("iPreviousCursor", "vec4", None),
            ("iCurrentCursorColor", "vec4", None),
            ("iPreviousCursorColor", "vec4", None),
            ("iCurrentCursorStyle", "int", None),
            ("iPreviousCursorStyle", "int", None),
            ("iCursorVisible", "int", None),
            ("iTimeCursorChange", "float", None),
            ("iTimeFocus", "float", None),
            ("iFocus", "int", None),
            ("iPalette", "vec3", Some(256)),
            ("iBackgroundColor", "vec3", None),
            ("iForegroundColor", "vec3", None),
            ("iCursorColor", "vec3", None),
            ("iCursorText", "vec3", None),
            ("iSelectionForegroundColor", "vec3", None),
            ("iSelectionBackgroundColor", "vec3", None),
        ]
    );
    let given = |name: &str| match active_uniform(name, false) {
        Active::Ghostty(u) => u.given,
        other => panic!("{name}: {other:?}"),
    };
    assert_eq!(given("iResolution"), Given::Resolution);
    assert_eq!(given("iTime"), Given::Time);
    assert_eq!(given("iTimeDelta"), Given::TimeDelta);
    assert_eq!(given("iFrame"), Given::Frame);
    assert_eq!(given("iFocus"), Given::Focus);
    assert_eq!(given("iTimeFocus"), Given::TimeFocus);
    for zero in [
        "iFrameRate",
        "iChannelTime",
        "iChannelResolution",
        "iMouse",
        "iDate",
        "iSampleRate",
    ] {
        assert_eq!(given(zero), Given::Zero, "{zero}");
    }
    let clock: Vec<&str> = UNIFORMS
        .iter()
        .filter(|u| u.clock)
        .map(|u| u.name)
        .collect();
    assert_eq!(
        clock,
        ["iTime", "iTimeDelta", "iFrame", "iTimeCursorChange"]
    );
    // the cursor's names wait for the cursor input, and the colors for a
    // later step, so each is a line of the report
    let reported: Vec<&str> = UNIFORMS
        .iter()
        .filter(|u| u.given.reported())
        .map(|u| u.name)
        .collect();
    assert_eq!(
        reported,
        [
            "iCurrentCursor",
            "iPreviousCursor",
            "iCurrentCursorColor",
            "iPreviousCursorColor",
            "iCurrentCursorStyle",
            "iPreviousCursorStyle",
            "iCursorVisible",
            "iTimeCursorChange",
            "iPalette",
            "iBackgroundColor",
            "iForegroundColor",
            "iCursorColor",
            "iCursorText",
            "iSelectionForegroundColor",
            "iSelectionBackgroundColor",
        ]
    );
}

// An active uniform is the input, one of Ghostty's names, the shader's
// own, or another sampler, as the translation report sorts them.
#[test]
fn an_active_uniform_is_sorted_for_the_report() {
    assert_eq!(active_uniform("iChannel0", true), Active::Input);
    assert_eq!(
        active_uniform("iChannel1", true),
        Active::Sampler("iChannel1")
    );
    assert_eq!(active_uniform("noise[0]", true), Active::Sampler("noise"));
    assert_eq!(
        active_uniform("glowAmount", false),
        Active::Own("glowAmount")
    );
    assert_eq!(active_uniform("weights[0]", false), Active::Own("weights"));
    for (name, given) in [
        ("iPalette[0]", Given::Unset),
        ("iBackgroundColor", Given::Unset),
        ("iCurrentCursor", Given::Cursor),
        ("iMouse", Given::Zero),
        ("iChannelTime[0]", Given::Zero),
        ("iTime", Given::Time),
    ] {
        match active_uniform(name, false) {
            Active::Ghostty(u) => assert_eq!(u.given, given, "{name}"),
            other => panic!("{name}: {other:?}"),
        }
    }
    // a name of Ghostty's is a uniform, never a sampler of the input
    assert_eq!(active_uniform("iChannel0", false), Active::Own("iChannel0"));
}

// The version follows the desktop context the driver gives: 4.3 and later
// take 430, 4.2 takes 420, and 3.3 to 4.1 take 330 with the 420pack
// extension, or nothing without it.
#[test]
fn the_version_follows_the_context() {
    for (major, minor, pack, version) in [
        (4, 6, false, Some(Version::Core430)),
        (4, 3, false, Some(Version::Core430)),
        (5, 0, false, Some(Version::Core430)),
        (4, 2, false, Some(Version::Core420)),
        (4, 2, true, Some(Version::Core420)),
        (4, 1, true, Some(Version::Core330)),
        (4, 0, true, Some(Version::Core330)),
        (3, 3, true, Some(Version::Core330)),
        (4, 1, false, None),
        (3, 3, false, None),
        (3, 2, true, None),
        (2, 1, true, None),
    ] {
        assert_eq!(
            Version::for_context(major, minor, pack),
            version,
            "{major}.{minor} {pack}"
        );
    }
    let start = |version| {
        let t = translate(GRADIENT, Options { version, ..OPTIONS });
        t.source.lines().take(2).collect::<Vec<_>>().join("\n")
    };
    assert!(start(Version::Core430).starts_with("#version 430 core\nuniform "));
    assert!(start(Version::Core420).starts_with("#version 420 core\nuniform "));
    assert_eq!(
        start(Version::Core330),
        "#version 330 core\n#extension GL_ARB_shading_language_420pack : enable"
    );
    let t = translate(
        GRADIENT,
        Options {
            version: Version::Core330,
            ..OPTIONS
        },
    );
    assert_eq!(t.version, Version::Core330);
    assert_eq!(t.source.lines().nth(t.first_line - 2), Some("#line 1"));
}

// A file whose last line has no line end gets one, so main() starts a
// line of its own and no `//` comment on the last line hides it.
#[test]
fn a_last_line_without_a_line_end_gets_one() {
    let code = "void mainImage(out vec4 fragColor, in vec2 fragCoord) {\n    fragColor = vec4(1.0);\n} // the end";
    let t = translate(code, OPTIONS);
    assert!(t.newline_added);
    assert_eq!(t.file_lines, 3);
    let after = format!("}} // the end\n{MAIN_ENCODED}");
    assert!(t.source.ends_with(&after), "{}", t.source);
    let t = translate(&format!("{code}\n"), OPTIONS);
    assert!(!t.newline_added);
    assert!(t.source.ends_with(&after));
    let t = translate("", OPTIONS);
    assert!(!t.newline_added);
    assert_eq!(t.file_lines, 0);
    assert!(t.source.ends_with(&format!("#line 1\n{MAIN_ENCODED}")));
}

/// GLSL's built-in functions that read a texture, as the OpenGL Shading
/// Language 4.60 specification lists them in section 8.9, and the names of
/// the older profile that a compatibility context still knows.
const READ_FUNCTIONS: &[&str] = &[
    "texture",
    "textureProj",
    "textureLod",
    "textureOffset",
    "texelFetch",
    "texelFetchOffset",
    "textureProjOffset",
    "textureLodOffset",
    "textureProjLod",
    "textureProjLodOffset",
    "textureGrad",
    "textureGradOffset",
    "textureProjGrad",
    "textureProjGradOffset",
    "textureGather",
    "textureGatherOffset",
    "textureGatherOffsets",
    "textureSize",
    "textureQueryLod",
    "textureQueryLevels",
    "textureSamples",
    "texture1D",
    "texture2D",
    "texture3D",
    "textureCube",
    "texture2DLod",
    "texture2DProj",
];

/// The source that vtium writes around a file: every line of a
/// translation of an empty file, for each version and each output.
fn vtium_s_lines() -> Vec<String> {
    let mut lines = Vec::new();
    for version in [Version::Core430, Version::Core420, Version::Core330] {
        for encode in [true, false] {
            let t = translate("", Options { version, encode });
            lines.extend(code_of(&t.source).lines().map(str::to_owned));
        }
    }
    lines
}

// vtium intercepts none of the author's reads: the only macros it defines
// are Ghostty's cursor styles, and no name of vtium's stands in for a
// read function, so each read the author writes is GLSL's own.
#[test]
fn no_read_of_the_author_s_is_intercepted() {
    let lines = vtium_s_lines();
    for line in &lines {
        if let Some(defined) = line.trim_start().strip_prefix("#define") {
            let name = defined.split_whitespace().next().unwrap_or("");
            assert!(name.starts_with("CURSORSTYLE_"), "{line}");
            assert!(!READ_FUNCTIONS.contains(&name), "{line}");
        }
    }
    let code = lines.join("\n");
    for read in READ_FUNCTIONS {
        assert_eq!(uses(&code, read), 0, "{read}");
    }
    assert_eq!(uses(&code, "vtium_texture"), 0);
    assert!(!code.contains("vtium_texture"));
    assert!(!code.contains("vtium_flip"));
}

// main() hands mainImage gl_FragCoord.xy as OpenGL gives it, counted from
// the bottom left, and encodes what it returns only for a pass that draws
// encoded color.
#[test]
fn main_passes_gl_frag_coord_unchanged_and_encodes_when_asked() {
    let call = "    mainImage(vtium_out, gl_FragCoord.xy);";
    for encode in [true, false] {
        let t = translate(GRADIENT, Options { encode, ..OPTIONS });
        let code = code_of(&t.source);
        let calls: Vec<&str> = code.lines().filter(|l| l.contains("mainImage(")).collect();
        let defined = "void mainImage(out vec4 fragColor, in vec2 fragCoord) {";
        assert_eq!(calls, [defined, call], "{encode}");
        assert_eq!(uses(&code, "gl_FragCoord"), 1, "{encode}");
    }
    let encoded = translate(GRADIENT, OPTIONS).source;
    assert!(encoded.contains("vtium_color = vec4(vtium_to_encoded(vtium_out.rgb), vtium_out.a);"));
    let linear = translate(
        GRADIENT,
        Options {
            encode: false,
            ..OPTIONS
        },
    )
    .source;
    assert!(linear.contains("vtium_color = vtium_out;"));
    assert_eq!(uses(&code_of(&linear), "vtium_to_encoded"), 0);
}

// A `.glsl` file reads as its author wrote it, less a byte-order mark: in
// Ghostty's dialect, reaching the whole frame, with no reads counted, no
// parameter and no header.
#[test]
fn a_glsl_file_reads_as_its_author_wrote_it() {
    let file = Path::new("/etc/vtium/shaders/gradient.glsl");
    let mut bytes = BOM.to_vec();
    bytes.extend_from_slice(GRADIENT.as_bytes());
    let shader = read_ghostty("gradient", file, &bytes);
    assert_eq!(shader.source, GRADIENT);
    assert_eq!(shader.dialect, Dialect::Ghostty);
    assert_eq!(shader.name, "gradient");
    assert_eq!(shader.file, file);
    assert_eq!(shader.reads, 0);
    assert!(shader.params.is_empty());
    assert!(!shader.time && !shader.feedback);
    assert_eq!(shader.license, None);
    assert_eq!(shader.reach.pixels(&[], 640, 400), Some(640));
    assert_eq!(shader.reach.pixels(&[], 1080, 1920), Some(1920));
    let declaration = shader.declaration();
    assert_eq!(declaration.name, "gradient");
    assert!(declaration.params.is_empty());
    // a byte that is not UTF-8, in a comment, does not keep it from
    // loading
    let shader = read_ghostty("gradient", file, b"// \xa9 2026\nvoid mainImage() {}\n");
    assert_eq!(shader.source, "// \u{fffd} 2026\nvoid mainImage() {}\n");
}
