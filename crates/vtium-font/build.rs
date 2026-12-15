//! Packs the three strikes of vtium's built-in font, "vtium built-in",
//! the only font compiled into vtium: each is cut from its source with the
//! list in `data/builtin-chars.txt` (`src/set/cut.rs`), and the list and
//! the strikes' cells become `OUT_DIR/builtin_chars.rs`. Each strike is a
//! vitrified set (ADR-1200 D2) written by the set writer's own code, which
//! this script includes, its 1-bit glyph chunks each deflated so the
//! binary carries the font compressed. GNU Unifont and Unscii-8 are not
//! compiled in: `data/unifont.hex` is read only by the tests and the tools,
//! at run time, and `data/unscii-8.hex` only as the 8×8 strike's source.
//!
//! The hex, BDF and list files are trusted input, checked into the
//! repository: a malformed line stops the build.
//!
//! References:
//! - ADR-1204 D1: the built-in font's list, its strikes and their sources,
//!   and that GNU Unifont and Unscii-8 leave the binary.

// The script packs the sets with the library's own files. It reads only
// some of the bounds, of the format's constants and of the words, which
// the library reads in full, so it allows those three files' others to go
// unused here.
#[allow(dead_code)]
#[path = "src/bounds.rs"]
mod bounds;
#[path = "src/reach.rs"]
mod reach;
#[path = "src/sha256.rs"]
mod sha256;
#[path = "src/set"]
mod set {
    pub mod cut;
    #[allow(dead_code)]
    pub mod format;
    pub mod own_list;
    // the deflate, whatever the crate's features: the built-in sets are
    // always deflated
    pub mod pack;
    pub mod write;
}
#[path = "src/sprite"]
mod sprite {
    pub mod spans;
}
#[allow(dead_code)]
#[path = "src/words.rs"]
mod words;

use std::path::PathBuf;

use set::format::{FORMAT_BITS, MAJOR, MINOR, SOURCE_SPRITES};
use set::write::{RawSet, RawStrike, encode};

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    for f in [
        "src/bounds.rs",
        "src/sha256.rs",
        "src/set/cut.rs",
        "src/set/own_list.rs",
        "src/set/format.rs",
        "src/set/write.rs",
        "src/sprite/spans.rs",
    ] {
        println!("cargo::rerun-if-changed={f}");
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    own(&out);
}

/// Cuts and packs the built-in font's strikes into `out`, and writes its
/// list and its strikes' cells as `builtin_chars.rs`, the ranges the
/// console's `set::own::holds` reads and the cells `set::own::choose`
/// picks from.
fn own(out: &std::path::Path) {
    const LIST: &str = "data/builtin-chars.txt";
    println!("cargo::rerun-if-changed={LIST}");
    let text = std::fs::read_to_string(LIST).unwrap_or_else(|e| panic!("read {LIST}: {e}"));
    let ranges = set::cut::list(&text).unwrap_or_else(|e| panic!("{LIST}: {e}"));
    let consts: String = ranges
        .iter()
        .map(|(a, b)| format!("    (0x{a:04X}, 0x{b:04X}),\n"))
        .collect();
    let cells: String = set::cut::STRIKES
        .iter()
        .map(|s| format!("({}, {}), ", s.width, s.height))
        .collect();
    let list = format!(
        "/// The ranges `{LIST}` lists.\npub(crate) const LIST: &[(u32, u32)] = &[\n{consts}];\n\n\
         /// Each strike's cell, its width and height, smallest first.\n\
         const CELLS: [(u16, u16); {}] = [{}];\n", // not on screen: Rust source that the build writes
        set::cut::STRIKES.len(),
        cells.trim_end_matches(", "),
    );
    std::fs::write(out.join("builtin_chars.rs"), list).expect("write the list");
    for strike in &set::cut::STRIKES {
        let read = |path: &str| {
            println!("cargo::rerun-if-changed={path}");
            let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
            let sha = sha256::hex(&sha256::Sha256::digest(&bytes));
            (
                String::from_utf8(bytes).expect("a font source is UTF-8"),
                sha,
            )
        };
        let (text, sha) = read(strike.path);
        let own = strike.own.map(read);
        let all = set::cut::read(strike, &text, own.as_ref().map(|(t, _)| t.as_str()))
            .unwrap_or_else(|e| panic!("{}: {e}", strike.path));
        let cut = set::cut::cut(&all, &ranges);
        let mut glyphs = Vec::new();
        let mut map = Vec::new();
        for (cp, glyph) in cut.glyphs {
            map.push((cp, u32::try_from(glyphs.len()).expect("glyphs fit u32")));
            glyphs.push((false, glyph));
        }
        let format = match strike.format {
            set::cut::Format::Hex { .. } => "unifont-hex",
            set::cut::Format::Bdf => "bdf",
        };
        let mut meta = vec![
            ("name", set::own_list::SET_NAME.to_owned()),
            ("source", strike.source.to_owned()),
            ("source-sha256", sha),
            ("source-format", format.to_owned()),
            ("license", strike.license.to_owned()),
        ];
        // vtium's own glyphs, a second source with its own license
        if let Some((_, own_sha)) = own {
            meta.extend([
                ("source", set::cut::OWN_SOURCE.to_owned()),
                ("source-sha256", own_sha),
                ("source-format", "unifont-hex".to_owned()),
                ("license", set::cut::OWN_LICENSE.to_owned()),
            ]);
        }
        let bytes = encode_set(&meta, (cut.width, cut.height, cut.baseline), glyphs, map);
        std::fs::write(out.join(strike.file), bytes).expect("write a strike");
    }
}

/// A one-strike set of 1-bit `glyphs` in cells of `width` by `height`
/// stood on `baseline`, mapped by `map`, with the provenance `meta`, its
/// name first, as bytes. Its chunks are deflated, and the sprites
/// draw every range.
fn encode_set(
    meta: &[(&str, String)],
    (width, h, baseline): (u16, u16, u16),
    glyphs: Vec<(bool, Vec<u8>)>,
    map: Vec<(u32, u32)>,
) -> Vec<u8> {
    // the lines vtium-font gives a face with no metrics of its own
    // (Decorations::for_height), so a scaled strike keeps them
    let thick = (h / 16).clamp(1, (h / 4).max(1));
    let strike = RawStrike {
        style: 0,
        format: FORMAT_BITS,
        script: 0,
        cell_width: width,
        cell_height: h,
        baseline,
        underline: h - thick,
        underline_thickness: thick,
        strike: (h / 2).min(h - thick),
        strike_thickness: thick,
        overline: 0,
        // built in, the chunks are deflated to fit the binary's budget
        compress: true,
        glyphs,
        map,
        clusters: Vec::new(),
        inks: Vec::new(),
    };
    // the name first, then the format and the tool, as every set has them
    let (name, rest) = meta.split_first().expect("a name");
    let meta = [
        (name.0.to_owned(), name.1.clone()),
        ("format".to_owned(), format!("{MAJOR}.{MINOR}")),
        (
            "tool".to_owned(),
            format!("vtium-font {}", env!("CARGO_PKG_VERSION")), // not on screen: the tool field of a generated font set's META
        ),
    ]
    .into_iter()
    .chain(rest.iter().map(|(k, v)| ((*k).to_owned(), v.clone())))
    .collect();
    let set = RawSet {
        meta,
        // the sprites for every range: they line up exactly at every cell
        // size, and the baselines show them
        policy: [SOURCE_SPRITES; 6],
        strikes: vec![strike],
    };
    encode(&set).unwrap_or_else(|e| panic!("a built-in set: {e}"))
}
