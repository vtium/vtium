//! docs/looks.md's examples, read by the real vtlook reader.
//!
//! Each fenced block whose info string is `vtlook` must read cleanly. Each
//! `vtlook-error` block must give exactly the errors of the `text` block
//! that follows it, as `vtium check-config` prints them. Each `cube` block
//! must read cleanly as a `.cube` file, and each `cube-error` block must
//! give exactly the faults of the `text` block after it, each as its line
//! and its message. The block that
//! starts with the built-in vtlook's first line must be the template vtium
//! compiles in. So a doc example that stops reading as the page says fails
//! here.
//!
//! The preset vtlooks that vtium ships, in crates/vtium/install/looks, are
//! read the same way: each must read cleanly and hold the filters its
//! comments describe. The page's examples and the presets are read beside
//! the shader files vtium ships, each active, as a fresh install reads
//! them, so each spatial section is checked against its shader file's
//! header. The declarations vtium knows the first spatial filters by,
//! which a reader without the shader folders checks a section against,
//! must give the parameters those files' headers give.
//!
//! References:
//! - ADR-1304 D13: docs/looks.md carries the examples, slice 3 the `.cube` ones, and these tests read them.
//! - ADR-1304 D14: the info strings that name what each block holds.
//! - ADR-1304 D4, its note of 2026-11-19: the six presets, each phosphor a tint and each correction a color-blind filter in correct mode.
//! - ADR-1304 D4, its note of 2026-11-30: the five presets `crt`, `night`, `high-contrast`, `dim` and `sharpen`, and their sections.
//! - ADR-1304 D8: the spatial filters' parameters, ranges and defaults, which the shader files' headers declare.
//! - ADR-1305 D9, its note of 2026-12-01: the `crt-afterglow` preset, `crt` with the afterglow after scanlines, and `roll`, a shader file with no preset.
#![cfg(feature = "filters")]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use vtium_render::filter::{Declaration, Fixed, Given, Kind};
use vtium_settings::vtlook::{self, Report, Value};

/// The folder of the shader files vtium ships.
const PACKAGE_SHADERS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../vtium/install/shaders");

/// A folder of a reading's own under the system's temporary directory,
/// which the guard removes when it drops.
struct Folder(PathBuf);

impl Folder {
    /// The new, empty folder `vtium-looks-doc-<pid>-<n>`, which only its
    /// owner can write, as the trust rule asks.
    fn new() -> Folder {
        use std::os::unix::fs::PermissionsExt;
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("vtium-looks-doc-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_default();
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755));
        Folder(dir)
    }

    /// Writes `bytes` to the file `name` in the folder, readable by all.
    fn put(&self, name: &str, bytes: &[u8]) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let file = self.0.join(name);
        std::fs::write(&file, bytes).unwrap_or_default();
        let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644));
        file
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Reads the vtlook `name`, whose text is `text`, as a fresh install
/// reads it: from a folder beside every shader file vtium ships, each
/// active, so each spatial section names its shader file.
fn read_packaged(name: &str, text: &str) -> Result<vtlook::Vtlook, vtlook::Failure> {
    use std::os::unix::fs::MetadataExt;
    use vtium_settings::batch::{Batch, Entry};
    use vtium_settings::cullet::{Gate, Rule};
    let folder = Folder::new();
    let mut active = Vec::new();
    for entry in std::fs::read_dir(PACKAGE_SHADERS)
        .into_iter()
        .flatten()
        .flatten()
    {
        let bytes = std::fs::read(entry.path()).unwrap_or_default();
        let name = entry.file_name().to_string_lossy().into_owned();
        active.push(Entry::Path(folder.put(&name, &bytes)));
    }
    folder.put(&format!("{name}{}", vtlook::SUFFIX), text.as_bytes());
    let me = std::fs::metadata(&folder.0).map_or(0, |m| m.uid());
    let trust = vtium_settings::Trust::owner(me).below(&folder.0);
    let gate = Gate::new(
        Rule::new(vtium_settings::Trust::owner(me)).below(&folder.0),
        Some(vtium_settings::mounts::Mounts::system().unwrap_or_default()),
        Batch::new(active),
    );
    let folders: [&Path; 1] = [&folder.0];
    let shaders = vtlook::Shaders {
        folders: &folders,
        gate: &gate,
    };
    vtlook::find_with(name, &folders, &trust, &shaders)
}

/// The page's fenced blocks, each with its info string and its text.
fn blocks() -> Vec<(String, String)> {
    let page = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/looks.md"))
        .unwrap_or_default();
    let mut out = Vec::new();
    let mut open: Option<(String, String)> = None;
    for line in page.lines() {
        match (&mut open, line.strip_prefix("```")) {
            (None, Some(info)) => open = Some((info.trim().to_owned(), String::new())),
            (Some(_), Some("")) => out.extend(open.take()),
            (Some((_, text)), _) => {
                text.push_str(line);
                text.push('\n');
            }
            (None, None) => {}
        }
    }
    out
}

/// The vtlook's name and file, from a block's first line,
/// `# /etc/vtium/looks/NAME.vtlook`, or a stand-in where it names none.
fn named(text: &str) -> (String, PathBuf) {
    let file = text
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("# "))
        .and_then(|l| l.split(':').next())
        .filter(|p| p.ends_with(".vtlook"))
        .unwrap_or("/etc/vtium/looks/example.vtlook");
    let path = PathBuf::from(file);
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    (name, path)
}

fn shown(reports: &[Report]) -> Vec<String> {
    reports.iter().map(|r| format!("{}: {r}", r.at())).collect()
}

#[test]
fn each_example_reads_as_the_page_says() {
    let blocks = blocks();
    let mut clean = 0;
    let mut wrong = 0;
    let mut cubes = 0;
    let mut bad_cubes = 0;
    for (i, (info, text)) in blocks.iter().enumerate() {
        let (name, file) = named(text);
        match info.as_str() {
            "vtlook" => {
                // the template takes the built-in vtlook's name, which no
                // file in a folder may take
                let read = match name.as_str() {
                    vtlook::DEFAULT => vtlook::read_text(&name, &file, text.as_bytes()),
                    _ => read_packaged(&name, text),
                };
                assert!(
                    read.is_ok(),
                    "{name}: {:?}",
                    read.err().map(|e| shown(&e.reports))
                );
                clean += 1;
            }
            "vtlook-error" => {
                let Some((_, said)) = blocks.get(i + 1).filter(|(info, _)| info == "text") else {
                    panic!("{name}: a vtlook-error block needs a text block after it");
                };
                let errors = vtlook::read_text(&name, &file, text.as_bytes())
                    .err()
                    .map(|e| shown(&e.reports))
                    .unwrap_or_default();
                assert_eq!(errors, said.lines().collect::<Vec<_>>(), "{name}");
                wrong += 1;
            }
            "cube" => {
                let read = vtlook::read_cube(text.as_bytes());
                assert!(read.is_ok(), "block {i}: {:?}", read.err());
                cubes += 1;
            }
            "cube-error" => {
                let Some((_, said)) = blocks.get(i + 1).filter(|(info, _)| info == "text") else {
                    panic!("block {i}: a cube-error block needs a text block after it");
                };
                let faults: Vec<String> = vtlook::read_cube(text.as_bytes())
                    .err()
                    .map(|f| {
                        f.faults
                            .iter()
                            .map(|f| match f.line {
                                Some(n) => format!("{n}: {}", f.message),
                                None => f.message.clone(),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                assert_eq!(faults, said.lines().collect::<Vec<_>>(), "block {i}");
                bad_cubes += 1;
            }
            _ => {}
        }
    }
    // the page holds examples of each kind, so an empty reading fails
    assert!(
        clean >= 2 && wrong >= 3 && cubes >= 3 && bad_cubes >= 2,
        "{clean} clean and {wrong} wrong vtlooks, {cubes} clean and {bad_cubes} wrong .cube files"
    );
}

#[test]
fn the_page_s_template_is_the_one_vtium_compiles_in() {
    let template: Vec<String> = blocks()
        .into_iter()
        .filter(|(info, text)| info == "vtlook" && text.starts_with("# default.vtlook:"))
        .map(|(_, text)| text)
        .collect();
    assert_eq!(template, [vtlook::TEMPLATE.to_owned()]);
}

/// A number as the vtlook reader holds it: `whole` plus `fraction`
/// ten-thousandths.
fn number(whole: i32, fraction: i32) -> Value {
    Value::Number(Fixed::of(whole, fraction))
}

// Each preset reads cleanly beside the shader files vtium ships, fits a
// terminal editor's 78 columns, and holds the filters its comments
// describe: amber the tint and contrast of tier 2's look-amber, green and
// white one tint each, and each correction one color-blind filter in
// correct mode. Every floor is 0 until the maintainer chooses one by eye.
// crt chains scanlines, curvature, glow and mask at their defaults, and
// crt-afterglow is crt with the afterglow at its default after scanlines;
// night and dim set levels' white, dim then a gamma of 1.2; high-contrast
// sets a contrast of 1.5; and sharpen requires the GPU path and sharpens
// by 0.5. Only sharpen holds a requirement.
#[test]
fn the_presets_read_cleanly_and_hold_what_they_say() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../vtium/install/looks");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    assert_eq!(
        names,
        [
            "amber.vtlook",
            "crt-afterglow.vtlook",
            "crt.vtlook",
            "deuteranopia.vtlook",
            "dim.vtlook",
            "green.vtlook",
            "high-contrast.vtlook",
            "night.vtlook",
            "protanopia.vtlook",
            "sharpen.vtlook",
            "tritanopia.vtlook",
            "white.vtlook",
        ]
    );
    let tint = |rgb: [u8; 3]| {
        (
            "tint",
            vec![
                ("color", Value::Color(rgb)),
                ("amount", number(1, 0)),
                ("floor", number(0, 0)),
            ],
        )
    };
    let correct = |kind: &'static str| {
        (
            "color-blind",
            vec![
                ("kind", Value::Choice(kind)),
                ("mode", Value::Choice("correct")),
                ("amount", number(1, 0)),
            ],
        )
    };
    let contrast = |whole, fraction| {
        (
            "contrast",
            vec![
                ("contrast", number(whole, fraction)),
                ("brightness", number(0, 0)),
            ],
        )
    };
    let levels = |white: [u8; 3]| {
        (
            "levels",
            vec![
                ("black", Value::Color([0, 0, 0])),
                ("white", Value::Color(white)),
            ],
        )
    };
    let gamma = ("gamma", vec![("gamma", number(1, 2000))]);
    let crt = vec![
        (
            "scanlines",
            vec![("period", Value::Integer(3)), ("strength", number(0, 3000))],
        ),
        (
            "curvature",
            vec![
                ("horizontal", number(0, 310)),
                ("vertical", number(0, 420)),
                ("vignette", number(0, 2500)),
            ],
        ),
        (
            "glow",
            vec![
                ("strength", number(0, 3000)),
                ("radius", Value::Integer(4)),
                ("threshold", number(0, 5000)),
            ],
        ),
        (
            "mask",
            vec![
                ("kind", Value::Choice("grille")),
                ("strength", number(0, 3000)),
                ("size", Value::Integer(1)),
            ],
        ),
    ];
    let mut crt_afterglow = crt.clone();
    crt_afterglow.insert(1, ("afterglow", vec![("decay", number(0, 6000))]));
    let sharpen = vec![("sharpen", vec![("amount", number(0, 5000))])];
    // each preset's color filters, then its spatial filters
    let want = [
        (
            "amber",
            vec![tint([255, 176, 0]), contrast(1, 1500)],
            vec![],
        ),
        ("crt", vec![], crt),
        ("crt-afterglow", vec![], crt_afterglow),
        ("deuteranopia", vec![correct("deuteranopia")], vec![]),
        ("dim", vec![levels([160, 160, 160]), gamma], vec![]),
        ("green", vec![tint([51, 255, 102])], vec![]),
        ("high-contrast", vec![contrast(1, 5000)], vec![]),
        ("night", vec![levels([255, 180, 110])], vec![]),
        ("protanopia", vec![correct("protanopia")], vec![]),
        ("sharpen", vec![], sharpen),
        ("tritanopia", vec![correct("tritanopia")], vec![]),
        ("white", vec![tint([230, 235, 255])], vec![]),
    ];
    for (name, filters, spatial) in want {
        let file = PathBuf::from(dir).join(format!("{name}.vtlook"));
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        assert!(
            text.starts_with(&format!("# {name}.vtlook: ")),
            "{name} opens with a comment that says what it does"
        );
        for line in text.lines() {
            assert!(line.chars().count() <= 78, "{name}: {line}");
        }
        let look = match read_packaged(name, &text) {
            Ok(look) => look,
            Err(e) => panic!("{name}: {:?}", shown(&e.reports)),
        };
        // each spatial filter is drawn from a shader file vtium ships
        assert!(look.planned.is_empty(), "{name}");
        let got = |list: &[vtlook::Filter]| -> Vec<(&'static str, Vec<(&'static str, Value)>)> {
            list.iter()
                .map(|f| (f.declaration.name, f.values.clone()))
                .collect()
        };
        assert_eq!(got(&look.color), filters, "{name}");
        assert_eq!(got(&look.spatial), spatial, "{name}");
        let gpu = if name == "sharpen" {
            vtlook::Gpu::Yes
        } else {
            vtlook::Gpu::Any
        };
        let requires = vtlook::Requires {
            gpu,
            ..vtlook::Requires::default()
        };
        assert_eq!(look.requires, requires, "{name}");
    }
}

// The declarations a reader without the shader folders checks a spatial
// section against give the parameters of the packaged shader files'
// headers, name, kind, range and default, in the same order. So a preset
// that reads cleanly without the folders, as the template and the fuzz
// target read, reads cleanly on a console, which reads the files, and a
// shader whose header changes fails here until its declaration follows.
// Each of the first filters has a declaration, and `crt`, which has no
// shader file yet, is the one declaration without a file. `roll` and
// `afterglow`, the frame clock's shaders, have none: like any shader file
// a person adds, each declares its parameters in its own header, and a
// reader finds them only through the file.
#[test]
fn the_spatial_declarations_match_the_packaged_shader_files() {
    let dir = PathBuf::from(PACKAGE_SHADERS);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|entries| entries.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.sort();
    let mut named = Vec::new();
    let mut undeclared = Vec::new();
    for file in &files {
        let name = file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let bytes = std::fs::read(file).unwrap_or_default();
        let shader = match vtlook::read_shader(&name, file, &bytes) {
            Ok(shader) => shader,
            Err(faults) => panic!("{name}: {faults:?}"),
        };
        let header = shader.declaration();
        let Some(known) = vtium_render::filter::spatial(&name) else {
            undeclared.push(name);
            continue;
        };
        let params = |d: &Declaration| -> Vec<(&'static str, Kind, Option<Given>)> {
            d.params
                .iter()
                .map(|p| (p.name, p.kind, p.default))
                .collect()
        };
        assert_eq!(params(header), params(known), "{name}");
        named.push(name);
    }
    assert_eq!(undeclared, ["afterglow", "roll"]);
    let unfiled: Vec<&str> = vtium_render::filter::SPATIAL
        .iter()
        .map(|d| d.name)
        .filter(|n| !named.iter().any(|m| m == n))
        .collect();
    assert_eq!(unfiled, ["crt"]);
}
