//! The fonts the catalog sets cullet-mono, jetbrains-mono and tiny5 name,
//! and their glyphs.
//!
//! Every build of vtium installs Terminus, Unifont and Cullet Mono, and
//! nothing else, so a default install draws the set `cullet-mono` from
//! Cullet Mono and the layer `unifont` alone. The profiles that name a font
//! set use other fonts too, which vtium's tree does not hold, so they are
//! pinned here by URL and SHA-256 and fetched into a cache outside the
//! tree, as tier 3 pins its guest images:
//! `$XDG_CACHE_HOME/vtium/specimens/fonts`. The profiles' Unifont file is
//! in the cache too, and `fetch` copies it there from vtium's tree; Cullet
//! Mono's two faces, which `make cullet-mono` builds, it copies from the
//! folder that build writes.
//! The glyphs of the set `cullet-mono` are generated from Cullet Mono and
//! Unifont, the fonts a default install has, by vtium-config's engine.
//! The glyphs of the catalog set `jetbrains-mono` are generated from the outline
//! fonts by vtium-config's engine, the one the helper runs, in this
//! process, with the cache as its only font directory, at each outline
//! profile's cell. The glyphs of the shipped frit `tiny5` are generated the
//! same way from Tiny5 Mono's BDF file in the cache, its `source=` line
//! pointed there. Both sets add the catalog's layers, the fallback layer
//! `unifont` among them, whose `.hex` file the cache also holds, so the
//! specimens show each set as it looks once the fonts it names are
//! installed. A profile whose glyphs cannot be generated, for want of a
//! font, is skipped, and says why.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use vtium_font::set::Set;
use vtium_font::{Cell, Sha256, sha256_hex};

use crate::draw::{CellGlyphs, StyleClusters};

/// One pinned font: its file in the cache, where it comes from, and the
/// SHA-256 of its bytes. The set names the font's version, which the URL
/// or the cache's file name holds.
#[derive(Clone, Copy, Debug)]
pub struct Pinned {
    pub file: &'static str,
    pub origin: Origin,
    pub sha256: &'static str,
}

/// Where `fetch` gets a pinned font from.
#[derive(Clone, Copy, Debug)]
pub enum Origin {
    /// Downloaded over HTTPS.
    Url(&'static str),
    /// Copied from vtium's tree, at this path from the workspace's root.
    Tree(&'static str),
    /// Built by `make cullet-mono`, and copied from the folder that build
    /// writes, which `fetch` is given.
    CulletMono,
}

impl Origin {
    /// Where the font comes from, as a person reads it in a message.
    fn shown(&self) -> String {
        match self {
            Origin::Url(url) => (*url).to_owned(),
            Origin::Tree(path) => format!("vtium's tree, {path}"),
            Origin::CulletMono => "`make cullet-mono`".to_owned(),
        }
    }
}

/// The outline fonts of the set jetbrains-mono and its layers, in the
/// set's order.
pub const FONTS: [Pinned; 3] = [
    Pinned {
        file: "JetBrainsMono-Regular.ttf",
        origin: Origin::Url(
            "https://github.com/JetBrains/JetBrainsMono/raw/v2.304/fonts/ttf/JetBrainsMono-Regular.ttf",
        ),
        sha256: "a0bf60ef0f83c5ed4d7a75d45838548b1f6873372dfac88f71804491898d138f",
    },
    Pinned {
        file: "SymbolsNerdFontMono-Regular.ttf",
        origin: Origin::Url(
            "https://github.com/ryanoasis/nerd-fonts/raw/v3.4.0/patched-fonts/NerdFontsSymbolsOnly/SymbolsNerdFontMono-Regular.ttf",
        ),
        sha256: "f0f624d9b474bea1662cf7e862d44aebe1ae1f6c7f9cb7a0ca5d0e5ac9561c60",
    },
    Pinned {
        file: "NotoColorEmoji.ttf",
        origin: Origin::Url(
            "https://github.com/googlefonts/noto-emoji/raw/v2.051/fonts/NotoColorEmoji.ttf",
        ),
        sha256: "72a635cb3d2f3524c51620cdde406b217204e8a6a06c6a096ff8ed4b5fd6e27b",
    },
];

/// Cullet Mono's two faces, as `make cullet-mono` builds them from the
/// sources `tools/cullet-mono/pins.tsv` pins, with the SHA-256 that file
/// pins and the set `cullet-mono` names. Every vtium build installs them.
///
/// References:
/// - ADR-1204 D2: Cullet Mono, built by vtium, and installed by every build.
pub const CULLET_MONO: [Pinned; 2] = [
    Pinned {
        file: "CulletMono-Regular.ttf",
        origin: Origin::CulletMono,
        sha256: "33960495f6d42818f7ac9d00be2e46397c7b741b45b322beb42804d2ea9a0427",
    },
    Pinned {
        file: "CulletMono-Bold.ttf",
        origin: Origin::CulletMono,
        sha256: "68d61b18df0ff98adcef79d8a68d4a15834083db66211cee80cb689b2cc1cd45",
    },
];

/// The set a default install draws on a display that is not small, as
/// vtium-config ships it in its category folder: `cullet-mono`, the first
/// of the default sets of every build but minspec.
///
/// References:
/// - ADR-1204 D2: `cullet-mono` then `terminus`, and `terminus` first in
///   the minspec build.
pub const DEFAULT_FRIT: &str =
    include_str!("../../../crates/vtium-config/frits/console/cullet-mono.vtfrit");

/// The layers whose fonts a default install has: only `unifont`, whose
/// file every build installs. The font helper leaves out a source whose
/// font the machine lacks, so the set's other layers, Symbols Nerd Font
/// Mono and Noto Color Emoji, draw nothing there, and [`default_install`]
/// leaves them out.
///
/// References:
/// - ADR-1204 D8: every build installs Terminus, Unifont and Cullet Mono;
///   the other fonts come with vtium-fonts or from the person, and a set
///   works without them, its text drawn from the next source it names.
const INSTALLED_LAYERS: &[&str] = &["unifont"];

/// The folder every build installs its font files in, as the sets name it.
const INSTALLED_FONTS: &str = "/usr/share/vtium/fonts/";

/// The catalog set the outline profiles draw, as vtium-config ships it in
/// its category folder.
pub const FRIT: &str =
    include_str!("../../../crates/vtium-config/frits/code/jetbrains-mono.vtfrit");

/// GNU Unifont 17.0.03's `.hex` file of every plane, the file the
/// catalog's fallback layer `unifont` names. vtium's tree holds the same
/// file as `crates/vtium-font/data/unifont.hex`, so `fetch` copies it from
/// there, as `tools/fonts/files` does for the install, and downloads
/// nothing.
///
/// References:
/// - ADR-1204 D2: the Unifont version and where vtium installs the file.
/// - ADR-1204 D5: the layer's `.hex` file and its two `cover=` lines.
pub const UNIFONT: Pinned = Pinned {
    file: "unifont_all-17.0.03.hex",
    origin: Origin::Tree("crates/vtium-font/data/unifont.hex"),
    sha256: "90a5d4dd44a5ef8d3fd02a3f397926b2f9d98640f0b86a3f050faef7bb2683b2",
};

/// vtium's workspace root, where an [`Origin::Tree`] path starts.
const WORKSPACE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// The path the layer `unifont` names its `.hex` file at.
const UNIFONT_SOURCE: &str = "source=hex:/usr/share/vtium/fonts/unifont_all-17.0.03.hex";

/// Unifont's character cell. A set whose cell is smaller gets no glyph
/// from the layer `unifont`, and the console draws those characters in its
/// built-in font instead.
const UNIFONT_CELL: Cell = Cell {
    width: 8,
    height: 16,
};

/// The text of the catalog's layer `name` that the specimens' sets add,
/// as vtium-config ships it.
///
/// References:
/// - ADR-1204 D11: the specimens draw the catalog sets from the catalog's
///   folders.
fn layer_text(name: &str) -> Option<&'static str> {
    Some(match name {
        "nerd-symbols" => {
            include_str!("../../../crates/vtium-config/frits/layers/nerd-symbols.vtlayer")
        }
        "noto-emoji" => {
            include_str!("../../../crates/vtium-config/frits/layers/noto-emoji.vtlayer")
        }
        "nerd-symbols-small" => {
            include_str!("../../../crates/vtium-config/frits/layers/nerd-symbols-small.vtlayer")
        }
        "noto-emoji-small" => {
            include_str!("../../../crates/vtium-config/frits/layers/noto-emoji-small.vtlayer")
        }
        "unifont" => include_str!("../../../crates/vtium-config/frits/layers/unifont.vtlayer"),
        _ => return None,
    })
}

/// The set `text` with its layers in place, as the console hands a set to
/// the helper.
pub fn spliced(text: &str) -> String {
    spliced_keeping(text, |_| true)
}

/// The set `text` with each layer `keep` takes in place, and the others
/// left out, as the helper leaves out a source that gives nothing.
fn spliced_keeping(text: &str, keep: impl Fn(&str) -> bool) -> String {
    vtium_font::set::layer::expand(text, &mut |name| {
        Ok(keep(name)
            .then(|| layer_text(name))
            .flatten()
            .map(str::to_owned))
    })
    .text
}

/// Whether the layer `unifont`'s 8×16 glyphs fit `cell`. Where they do
/// not, the helper gets no glyph from the layer, and the console draws
/// those characters in its built-in font instead.
fn unifont_fits(cell: Cell) -> bool {
    cell.width >= UNIFONT_CELL.width && cell.height >= UNIFONT_CELL.height
}

/// The set `text` with its layers in place and the layer `unifont`'s
/// `source=` line pointed at the cache `fonts`, or why not: the spliced
/// set must name Unifont's file exactly once, on the line the layer ships.
fn spliced_in(text: &str, fonts: &Path) -> Result<String, String> {
    let text = spliced(text);
    if text.lines().filter(|l| *l == UNIFONT_SOURCE).count() != 1 {
        return Err(format!("the set names no line {UNIFONT_SOURCE}"));
    }
    let here = format!("source=hex:{}", fonts.join(UNIFONT.file).display());
    Ok(text.replace(UNIFONT_SOURCE, &here))
}

/// Tiny5 Mono's BDF file, at the commit and with the SHA-256 the shipped
/// frit `tiny5` names in its comment.
pub const TINY5: Pinned = Pinned {
    file: "Tiny5Mono.bdf",
    origin: Origin::Url(
        "https://github.com/Gissio/font_Tiny5Mono/raw/7d30f9e887fdb29e0b951e92493822afba5f70a7/fonts/bdf/Tiny5Mono.bdf",
    ),
    sha256: "33a935687277817534ddcc1decf586d977cee211550f611ba4bb4365e99755d3",
};

/// The shipped frit `tiny5`, as vtium-config ships it.
pub const TINY5_FRIT: &str = include_str!("../../../crates/vtium-config/frits/small/tiny5.vtfrit");

/// The path the shipped frit `tiny5` names its BDF file at.
const TINY5_SOURCE: &str = "source=bdf:/usr/share/fonts/vtium/Tiny5Mono.bdf";

/// Every font `fetch` keeps in the cache.
fn pinned() -> impl Iterator<Item = &'static Pinned> {
    FONTS.iter().chain([&TINY5, &UNIFONT]).chain(&CULLET_MONO)
}

/// The cache the pinned fonts are fetched into.
pub fn cache_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("vtium/specimens/fonts")
}

/// Why `font` in `dir` cannot be used: absent, unreadable, or not the
/// pinned bytes. `None` when it is the pinned font.
fn fault(dir: &Path, font: &Pinned) -> Option<String> {
    match std::fs::read(dir.join(font.file)) {
        Err(e) => Some(format!("{} is not in {}: {e}", font.file, dir.display())),
        Ok(bytes) => {
            let got = sha256_hex(&Sha256::digest(&bytes));
            (got != font.sha256)
                .then(|| format!("{} has SHA-256 {got}, not {}", font.file, font.sha256))
        }
    }
}

/// Fetches each pinned font `dir` lacks, with curl over HTTPS, by a copy
/// from vtium's tree, or by a copy from `built`, the folder `make
/// cullet-mono` writes, and checks every one against its SHA-256; a
/// fetched file that does not match is removed.
pub fn fetch(dir: &Path, built: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    pinned().try_for_each(|font| fetch_one(dir, font, built))
}

/// Fetches `font` into `dir` unless `dir` has it, and checks it; a font
/// `make cullet-mono` builds is copied from `built`.
fn fetch_one(dir: &Path, font: &Pinned, built: &Path) -> Result<(), String> {
    let path = dir.join(font.file);
    if !path.exists() {
        let part = dir.join(format!("{}.part", font.file));
        match font.origin {
            Origin::Url(url) => {
                let status = Command::new("curl")
                    .args([
                        "-fL",
                        "--proto",
                        "=https",
                        "--proto-redir",
                        "=https",
                        "--retry",
                        "3",
                        "-o",
                    ])
                    .arg(&part)
                    .arg(url)
                    .status()
                    .map_err(|e| format!("curl: {e}"))?;
                if !status.success() {
                    let _ = std::fs::remove_file(&part);
                    return Err(format!("curl {url}: {status}"));
                }
            }
            Origin::Tree(from) => copy(&Path::new(WORKSPACE).join(from), &part)?,
            Origin::CulletMono => copy(&built.join(font.file), &part)
                .map_err(|e| format!("{e}; `make cullet-mono` builds it"))?,
        }
        std::fs::rename(&part, &path).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if let Some(why) = fault(dir, font) {
        let _ = std::fs::remove_file(&path);
        return Err(format!("{why}; it comes from {}", font.origin.shown()));
    }
    Ok(())
}

/// Copies `from` to `part`, or removes what it left at `part` and says why.
fn copy(from: &Path, part: &Path) -> Result<(), String> {
    std::fs::copy(from, part).map(drop).map_err(|e| {
        let _ = std::fs::remove_file(part);
        format!("{}: {e}", from.display())
    })
}

/// The glyphs of the set a default install draws on a display that is not
/// small, `cullet-mono` ([`DEFAULT_FRIT`]), at each of `cells`, and
/// `clusters` drawn whole in each style, generated from the fonts a
/// default install has, Cullet Mono's two faces and Unifont's file, which
/// `fonts` holds: the set's own sources and its layer `unifont`, each
/// pointed at `fonts`, and its other layers left out, as the helper leaves
/// out a source whose font the machine lacks. At a cell Unifont's glyphs do
/// not fit, such as the 7×16 Cullet Mono gives at 16 pixels, the layer
/// `unifont` is left out too, as the helper gets nothing from it there.
///
/// References:
/// - ADR-1204 D2: the default set, its layers, and the files every build
///   installs.
/// - ADR-1204 D5: a layer's bitmap source whose cell does not fit draws
///   nothing.
pub fn default_install(
    fonts: &Path,
    cells: &[Cell],
    clusters: &[StyleClusters],
) -> Result<Vec<CellGlyphs>, String> {
    if let Some(why) = CULLET_MONO
        .iter()
        .chain([&UNIFONT])
        .find_map(|f| fault(fonts, f))
    {
        return Err(format!(
            "{why}; `make specimens-fonts` fetches the pinned fonts"
        ));
    }
    let mut out = Vec::new();
    for &cell in cells {
        let text = installed_in(DEFAULT_FRIT, fonts, cell)?;
        out.extend(generate("cullet-mono", &text, fonts, &[cell], clusters)?);
    }
    Ok(out)
}

/// The set `text` as a default install has it at `cell`: the layers whose
/// fonts every build installs ([`INSTALLED_LAYERS`]) in place, but
/// `unifont` where its glyphs do not fit the cell, and each source in the
/// folder every build installs its font files in pointed at `fonts`; or
/// why not: every source must be such a file.
fn installed_in(text: &str, fonts: &Path, cell: Cell) -> Result<String, String> {
    let text = spliced_keeping(text, |name| {
        INSTALLED_LAYERS.contains(&name) && (name != "unifont" || unifont_fits(cell))
    });
    let here = format!("{}/", fonts.display());
    let mut out = String::new();
    for line in text.lines() {
        match line.strip_prefix("source=") {
            Some(value) => {
                let (kind, path) = value.split_once(':').unwrap_or(("", value));
                let Some(file) = path.strip_prefix(INSTALLED_FONTS) else {
                    return Err(format!(
                        "the set names source={value}, not a file every build installs"
                    ));
                };
                out.push_str(&format!("source={kind}:{here}{file}\n"));
            }
            None => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    Ok(out)
}

/// The set jetbrains-mono's glyphs at each of `cells`, and `clusters` drawn
/// whole in each style ([`crate::draw::clusters_shown`]), generated from the fonts in `fonts`, or why they
/// are not.
pub fn desktop(
    fonts: &Path,
    cells: &[Cell],
    clusters: &[StyleClusters],
) -> Result<Vec<CellGlyphs>, String> {
    if let Some(why) = FONTS.iter().chain([&UNIFONT]).find_map(|f| fault(fonts, f)) {
        return Err(format!(
            "{why}; `make specimens-fonts` fetches the pinned fonts"
        ));
    }
    generate(
        "jetbrains-mono",
        &spliced_in(FRIT, fonts)?,
        fonts,
        cells,
        clusters,
    )
}

/// The shipped frit `tiny5`'s glyphs at each of `cells`, and `clusters`
/// drawn whole in each style, generated from Tiny5 Mono's BDF file in
/// `fonts`, or why they are not: the frit's one `source=` line and the
/// layer `unifont`'s are pointed at the cache's copies, and nothing else in
/// the frit changes.
///
/// Unifont's 8×16 glyphs do not fit a cell smaller than that, such as
/// Tiny5 Mono's own 6×9, so at such a cell the helper gets no glyph from
/// the layer `unifont`, and the console draws those characters in its
/// built-in font. These glyphs then come from the set's other sources
/// alone, which is what the helper hands the console at that cell.
pub fn tiny5(
    fonts: &Path,
    cells: &[Cell],
    clusters: &[StyleClusters],
) -> Result<Vec<CellGlyphs>, String> {
    if let Some(why) = [&TINY5, &UNIFONT].into_iter().find_map(|f| fault(fonts, f)) {
        return Err(format!(
            "{why}; `make specimens-fonts` fetches the pinned fonts"
        ));
    }
    if TINY5_FRIT.lines().filter(|l| *l == TINY5_SOURCE).count() != 1 {
        return Err(format!("the frit tiny5 has no line {TINY5_SOURCE}"));
    }
    let here = format!("source=bdf:{}", fonts.join(TINY5.file).display());
    let whole = spliced_in(TINY5_FRIT, fonts)?.replace(TINY5_SOURCE, &here);
    let small = spliced_keeping(TINY5_FRIT, |name| name != "unifont").replace(TINY5_SOURCE, &here);
    let mut out = Vec::new();
    for &cell in cells {
        let text = if unifont_fits(cell) { &whole } else { &small };
        out.extend(generate("tiny5", text, fonts, &[cell], clusters)?);
    }
    Ok(out)
}

/// The glyphs of the frit `name`, `text`, at each of `cells`, as
/// vtium-config's engine, the one the helper runs (ADR-1301 D2), draws
/// every codepoint the frit gives, as its fill does, and each of
/// `clusters` whole in its style, as it answers the console's asks for
/// them (ADR-1200 D21), `fonts` its only font directory. A cell at which a
/// source gives nothing, or fails as it draws, is refused: the glyphs of
/// only some of the frit's sources are not the profile's. A style none of
/// whose clusters the frit draws gives no set.
pub(crate) fn generate(
    name: &str,
    text: &str,
    fonts: &Path,
    cells: &[Cell],
    clusters: &[StyleClusters],
) -> Result<Vec<CellGlyphs>, String> {
    use vtium_font_helper::serve::{Engine, FritText, Paths};
    let frit = FritText {
        name: name.to_owned(),
        text: text.to_owned(),
    };
    let paths = Paths {
        font_dirs: vec![fonts.to_path_buf()],
        ..Paths::default()
    };
    let engine = Engine::load(&frit, &paths, None)?;
    cells
        .iter()
        .map(|&cell| {
            let bytes = engine.draw(cell, engine.coverage())?;
            // none_at names each source that gave nothing at the cell
            let why = engine.none_at(cell);
            let bytes = match bytes {
                Some(bytes) if !why.contains("source=") => bytes,
                _ => return Err(format!("the frit {name}: {why}")),
            };
            let read = |bytes| {
                Set::from_bytes(bytes)
                    .map(Arc::new)
                    .map_err(|e| format!("the frit {name}: {e:?}"))
            };
            let set = read(bytes)?;
            let mut whole = Vec::new();
            for (style, keys) in clusters {
                if let Some(bytes) = engine.draw_style(cell, *style, &[], (keys, true))? {
                    whole.push((*style, read(bytes)?));
                }
            }
            Ok(CellGlyphs {
                cell,
                set,
                clusters: whole,
                frit: (name.to_owned(), text.to_owned()),
                codepoints: engine.coverage().to_vec(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory of a test's own, `vtium-specimens-<name>-<pid>` in the
    /// temporary directory, removed when the test ends, whether it passes
    /// or fails.
    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir =
                std::env::temp_dir().join(format!("vtium-specimens-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
    }

    impl std::ops::Deref for Scratch {
        type Target = Path;

        fn deref(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    use vtium_font::Face;

    // The set and its layers name the version of each font this table
    // fetches, in the same order, the version the table's URL holds.
    #[test]
    fn the_frit_names_the_fonts_this_table_fetches() {
        let versions: Vec<String> = spliced(FRIT)
            .lines()
            .filter_map(|l| l.strip_prefix("version="))
            .map(str::to_owned)
            .collect();
        let fetched: Vec<&Pinned> = FONTS.iter().chain([&UNIFONT]).collect();
        assert_eq!(versions.len(), fetched.len(), "{versions:?}");
        for (font, version) in fetched.iter().zip(&versions) {
            let named = match font.origin {
                Origin::Url(url) => url.contains(&format!("/v{version}/")),
                Origin::Tree(_) => font.file.contains(&format!("-{version}.")),
                Origin::CulletMono => false,
            };
            assert!(named, "{font:?} {version}");
        }
    }

    // The layer unifont names, on its one source= line, the file this table
    // fetches, with the SHA-256 the cache's copy has.
    #[test]
    fn the_unifont_layer_names_the_file_this_table_fetches() {
        let layer = layer_text("unifont").unwrap();
        let sources: Vec<&str> = layer.lines().filter(|l| l.starts_with("source=")).collect();
        assert_eq!(sources, [UNIFONT_SOURCE]);
        assert!(UNIFONT_SOURCE.ends_with(&format!("/{}", UNIFONT.file)));
        assert!(layer.contains(&format!("sha256={}", UNIFONT.sha256)));
        // both sets the specimens draw end with the layer
        for set in [FRIT, TINY5_FRIT] {
            assert!(set.lines().any(|l| l == "layer=unifont"));
        }
    }

    // A cell Unifont's 8×16 glyphs fit draws from every layer; a smaller
    // one draws from every layer but unifont, as the helper does.
    #[test]
    fn a_cell_smaller_than_unifonts_draws_without_its_layer() {
        let dir = Scratch::new("small");
        let whole = spliced_in(TINY5_FRIT, &dir).unwrap();
        let unifont = format!("source=hex:{}", dir.join(UNIFONT.file).display());
        assert!(whole.lines().any(|l| l == unifont), "{whole}");
        let small = spliced_keeping(TINY5_FRIT, |name| name != "unifont");
        assert!(!small.contains(UNIFONT.file), "{small}");
        assert!(small.contains("source=font:Noto Color Emoji"), "{small}");
    }

    // Cullet Mono's two faces have the SHA-256 that its build pins and that
    // the set cullet-mono names on its sha256= lines, in the set's order.
    #[test]
    fn cullet_mono_s_faces_are_its_build_s_and_its_set_s() {
        let pins = std::fs::read_to_string(Path::new(WORKSPACE).join("tools/cullet-mono/pins.tsv"))
            .unwrap();
        let built: Vec<(&str, &str)> = pins
            .lines()
            .filter_map(|l| l.strip_prefix("face\t"))
            .map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                (f[0], f[2])
            })
            .collect();
        let ours: Vec<(&str, &str)> = CULLET_MONO.iter().map(|f| (f.file, f.sha256)).collect();
        assert_eq!(ours, built);
        let named: Vec<&str> = DEFAULT_FRIT
            .lines()
            .filter_map(|l| l.strip_prefix("sha256="))
            .collect();
        assert_eq!(named, CULLET_MONO.map(|f| f.sha256));
    }

    // A default install draws the set cullet-mono from Cullet Mono's two
    // faces and Unifont's file alone, each where the cache holds it; at a
    // cell Unifont's 8x16 glyphs do not fit, from Cullet Mono alone.
    #[test]
    fn a_default_install_draws_cullet_mono_and_unifont_alone() {
        let dir = Path::new("/cache");
        let sources = |cell| {
            installed_in(DEFAULT_FRIT, dir, cell)
                .unwrap()
                .lines()
                .filter(|l| l.starts_with("source="))
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let cullet = [
            "source=outline:/cache/CulletMono-Regular.ttf",
            "source=outline:/cache/CulletMono-Bold.ttf",
        ];
        let wide = Cell {
            width: 8,
            height: 19,
        };
        let narrow = Cell {
            width: 7,
            height: 16,
        };
        let unifont = "source=hex:/cache/unifont_all-17.0.03.hex";
        assert_eq!(sources(wide), [cullet[0], cullet[1], unifont]);
        assert_eq!(sources(narrow), cullet);
        // a source outside the folder every build installs its fonts in is
        // not a default install's
        let other = DEFAULT_FRIT.replace(INSTALLED_FONTS, "/opt/fonts/");
        assert!(installed_in(&other, dir, wide).is_err());
    }

    // Cullet Mono's faces are copied from the folder `make cullet-mono`
    // writes and checked; a folder without them leaves nothing in the cache
    // and names the build.
    #[test]
    fn cullet_mono_is_copied_from_its_build_and_checked() {
        let built = Scratch::new("cullet-built");
        let dir = Scratch::new("cullet-cache");
        let face = Pinned {
            file: "f.ttf",
            origin: Origin::CulletMono,
            // the SHA-256 of "x"
            sha256: "2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881",
        };
        let err = fetch_one(&dir, &face, &built).unwrap_err();
        assert!(err.contains("`make cullet-mono` builds it"), "{err}");
        assert!(!dir.join("f.ttf").exists());
        std::fs::write(built.join("f.ttf"), b"y").unwrap();
        let err = fetch_one(&dir, &face, &built).unwrap_err();
        assert!(err.contains("has SHA-256"), "{err}");
        assert!(!dir.join("f.ttf").exists());
        std::fs::write(built.join("f.ttf"), b"x").unwrap();
        fetch_one(&dir, &face, &built).unwrap();
        assert_eq!(std::fs::read(dir.join("f.ttf")).unwrap(), b"x");
    }

    // The shipped tiny5 frit names, in its comment, the commit and the
    // SHA-256 of the BDF file this table fetches, and its one source is the
    // line `tiny5` points at the cache.
    #[test]
    fn the_tiny5_frit_names_the_file_this_table_fetches() {
        assert!(TINY5_FRIT.contains(&format!("# {}.", TINY5.sha256)));
        let Origin::Url(url) = TINY5.origin else {
            panic!("{TINY5:?}")
        };
        let commit = url.split('/').nth(6).unwrap();
        assert_eq!(commit.len(), 40, "{commit}");
        assert!(TINY5_FRIT.contains(commit));
        let sources: Vec<&str> = TINY5_FRIT
            .lines()
            .filter(|l| l.starts_with("source="))
            .collect();
        assert_eq!(sources, [TINY5_SOURCE]);
    }

    // A cache holding a font of other bytes generates no glyphs, before the
    // engine reads it: the profiles drawn from it go undrawn.
    #[test]
    fn a_changed_font_in_the_cache_builds_no_set() {
        let dir = Scratch::new("cache");
        for f in pinned() {
            std::fs::write(dir.join(f.file), b"not the font").unwrap();
        }
        let why = desktop(&dir, &[], &[]).unwrap_err();
        assert!(why.contains("has SHA-256"), "{why}");
        let why = tiny5(&dir, &[], &[]).unwrap_err();
        assert!(why.contains("Tiny5Mono.bdf has SHA-256"), "{why}");
    }

    // ADR-1301 D2: the frit's glyphs come from the engine the helper runs,
    // one set at each cell asked, drawn in that cell.
    #[test]
    fn a_frits_glyphs_are_generated_at_each_cell() {
        let cells = [
            Cell {
                width: 8,
                height: 8,
            },
            Cell {
                width: 12,
                height: 24,
            },
        ];
        let sets = generate(
            "t",
            "source=builtin:unscii-8\n",
            Path::new("/nonexistent"),
            &cells,
            &[],
        )
        .unwrap();
        assert_eq!(sets.iter().map(|g| g.cell).collect::<Vec<_>>(), cells);
        for g in sets {
            let face = vtium_font::set::SetFace::new(g.set, g.cell.height).unwrap();
            assert_eq!(face.cell(), g.cell);
            assert!(face.has_glyph('A'));
            assert!(g.clusters.is_empty());
        }
    }

    // A source that gives nothing at a cell, as unifont's 8x16 in an 8x8
    // cell, leaves the frit's glyphs there short of the frit: refused.
    #[test]
    fn a_source_left_out_at_a_cell_is_refused() {
        let cell = Cell {
            width: 8,
            height: 8,
        };
        let frit = "source=builtin:unscii-8\nsource=builtin:unifont\n";
        let why = generate("t", frit, Path::new("/nonexistent"), &[cell], &[]).unwrap_err();
        assert!(why.contains("source=builtin:unifont"), "{why}");
    }

    #[test]
    fn a_font_absent_or_changed_is_a_fault() {
        let dir = Scratch::new("fonts");
        let font = Pinned {
            file: "x.ttf",
            origin: Origin::Url(""),
            // the SHA-256 of "x"
            sha256: "2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881",
        };
        assert!(fault(&dir, &font).unwrap().contains("is not in"));
        std::fs::write(dir.join("x.ttf"), b"y").unwrap();
        assert!(fault(&dir, &font).unwrap().contains("has SHA-256"));
        std::fs::write(dir.join("x.ttf"), b"x").unwrap();
        assert_eq!(fault(&dir, &font), None);
    }

    // Unifont's file comes from vtium's tree, with no download, and the
    // tree's file has the pinned bytes. A file the tree lacks, or one whose
    // bytes differ from the pin, leaves nothing in the cache.
    #[test]
    fn unifont_is_copied_from_the_tree_and_checked() {
        let dir = Scratch::new("unifont");
        fetch_one(&dir, &UNIFONT, Path::new("/nonexistent")).unwrap();
        assert_eq!(
            std::fs::read(dir.join(UNIFONT.file)).unwrap(),
            std::fs::read(Path::new(WORKSPACE).join("crates/vtium-font/data/unifont.hex")).unwrap()
        );
        for (origin, why) in [
            (
                Origin::Tree("crates/vtium-font/data/absent.hex"),
                "absent.hex",
            ),
            (
                Origin::Tree("crates/vtium-font/data/unscii-8.hex"),
                "has SHA-256",
            ),
        ] {
            let other = Scratch::new("unifont-other");
            let font = Pinned { origin, ..UNIFONT };
            let err = fetch_one(&other, &font, Path::new("/nonexistent")).unwrap_err();
            assert!(err.contains(why), "{err}");
            assert!(!other.join(UNIFONT.file).exists());
            assert!(!other.join(format!("{}.part", UNIFONT.file)).exists());
        }
    }
}
