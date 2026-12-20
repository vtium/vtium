//! The test for each install tier: each built-in look, on each install
//! tier, draws a fixed sample line at each of a set of cell heights
//! through the console's own font code, and each character must come from
//! the font that the promise table names for its look, tier, height and
//! class, or be the hollow box the table names.
//!
//! The promise table is `docs/architecture/font/ADR-1204-looks.tsv`, beside
//! the record that makes the promise, so the record and this test read one
//! table. Each tier is laid out in a temporary folder as `make install`
//! lays out its font folder, `usr/share/vtium/fonts`, from the files that
//! `make font-files` and `make cullet-mono` stage: nothing for the binary
//! alone, and the same files for the minspec package and the full package,
//! which differ in the order of `default`'s chain, Terminus first in the
//! minspec builds.
//!
//! The console's code chooses the font: `vtium::font::chain` builds the
//! look's chain with the tier's folder as the package's font folder; each
//! link is judged at the height as `App::chain_font` judges it, its cell
//! asked of the font helper's engine and taken by `Chosen` as the console
//! takes the helper's answer; and the engine the font helper runs draws
//! the link's font set at the cell. A character the font set does not draw
//! falls to the built-in font in that cell, and a character the built-in
//! font lacks draws as a hollow box. The font that drew a character is the
//! source of the font set that gives it first: the test draws the set cut
//! after each source in turn and finds the first cut that draws it.
//!
//! The test binary's own build has one order of `default`'s chain,
//! compiled in. The other tier's order is the same links in the order
//! `vtium_settings::looks::BuiltinLook::chain` gives for that build; each
//! link's font set is the same text in either order.
//!
//! The test needs the staged font files. `make test-tools` stages
//! Terminus's and Unifont's files, has Cullet Mono's faces built where
//! neither its folder nor the specimens' cache holds them, and names the
//! folders in `VTIUM_FONT_FILES` and `VTIUM_CULLET_MONO`, a relative
//! path from the workspace's root, where make runs. A run with
//! neither variable set, such as `cargo test` in the workspace, prints
//! that it skipped the test and names `make test-tools`.
//!
//! A second test draws the same line with the catalog's set `dec-vt420`,
//! named by a look a person writes, on the full package's tier. No vtium
//! package carries the VT420 font, whose glyph designs have no published
//! license, so that test runs only where `VTIUM_VT420_FONTS` names a
//! folder that holds `VT420-Regular.ttf` and `VT420-Bold.ttf`, beside the
//! two variables above.
//!
//! References:
//! - ADR-1204 D16: the built-in looks, their chains and layers, what each
//!   look promises at each tier and cell height, and this test.
//! - ADR-1304 D7: `min-cell`, judged at the head's size, a miss moving the
//!   font on to the next in the chain.
//! - ADR-1204 D2: the files every build installs, and the minspec builds'
//!   order.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use vtium::font::{Chain, Chosen, Drawing, LinkFont, Sources};
use vtium::helper::{FritText, OwnCell};
use vtium_font::set::{Set, SetFace};
use vtium_font::{Cell, Face};
use vtium_font_helper::serve::{Engine, Paths};
use vtium_settings::batch::PACKAGE_FONTS;
use vtium_settings::looks::{self, BuiltinLook, MinCell, TextFont};

/// The promise table, as the record keeps it.
const PROMISES: &str = include_str!("../../../docs/architecture/font/ADR-1204-looks.tsv");

/// The cell heights the sample line is drawn at, in pixels.
pub const HEIGHTS: [u32; 7] = [8, 12, 14, 16, 18, 24, 32];

/// The sample line: each character and its class in the promise table. A
/// Latin letter and a code page 437 symbol; a box-drawing character; a
/// Powerline separator; a Nerd Fonts icon, Font Awesome's code; an emoji;
/// a Han character, a kana, a Hangul syllable and U+20000, the first
/// character past the Basic Multilingual Plane's Han.
pub const SAMPLE: [(char, &str); 10] = [
    ('A', "text"),
    ('\u{2665}', "text"),
    ('\u{2500}', "box"),
    ('\u{E0B0}', "powerline"),
    ('\u{F121}', "icon"),
    ('\u{1F600}', "emoji"),
    ('\u{4E2D}', "cjk"),
    ('\u{3042}', "cjk"),
    ('\u{D55C}', "cjk"),
    ('\u{20000}', "cjk"),
];

/// What a machine holds of vtium.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// The vtium binary alone, with no font file.
    Binary,
    /// The minspec package's install tree.
    Minspec,
    /// The full package's install tree.
    Full,
    /// The full package's install tree on a machine where Noto Color
    /// Emoji is active. Its rows in the promise table are those of `full`
    /// but where a row of its own names the class.
    FullEmoji,
}

impl Tier {
    pub const ALL: [Tier; 4] = [Tier::Binary, Tier::Minspec, Tier::Full, Tier::FullEmoji];

    /// The tier's name in the promise table.
    pub fn name(self) -> &'static str {
        match self {
            Tier::Binary => "binary",
            Tier::Minspec => "minspec",
            Tier::Full => "full",
            Tier::FullEmoji => "full-emoji",
        }
    }

    /// Whether the tier's console puts Terminus first in `default`'s
    /// chain, as the minspec builds do.
    fn terminus_first(self) -> bool {
        self == Tier::Minspec
    }
}

/// One row of the promise table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Promise {
    pub tier: String,
    pub look: String,
    /// The lowest cell height the row holds for, and the highest, `None`
    /// for every height from the lowest up.
    pub heights: (u32, Option<u32>),
    pub class: String,
    pub font: String,
}

impl Promise {
    /// Whether the row holds for `height`.
    fn holds_at(&self, height: u32) -> bool {
        let (low, high) = self.heights;
        height >= low && high.is_none_or(|h| height <= h)
    }
}

/// The fonts a row may name.
const FONTS: [&str; 7] = [
    "builtin",
    "terminus",
    "cullet-mono",
    "unifont",
    "noto-emoji",
    "sprite",
    "none",
];

/// The rows of the promise table `text`, or why it cannot be read: its
/// header, then one row of five fields for each tier, look, heights and
/// class, each field a name the table's comment defines.
pub fn promises(text: &str) -> Result<Vec<Promise>, String> {
    let mut lines = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.starts_with('#') && !l.is_empty());
    match lines.next() {
        Some((_, "tier\tlook\theights\tclass\tfont")) => {}
        other => return Err(format!("the table's header is {other:?}")),
    }
    let classes: Vec<&str> = SAMPLE.iter().map(|(_, c)| *c).collect();
    let mut out = Vec::new();
    for (n, line) in lines {
        let at = n.saturating_add(1);
        let [tier, look, heights, class, font] = line.split('\t').collect::<Vec<_>>()[..] else {
            return Err(format!("line {at} has not five fields: {line:?}"));
        };
        let heights = read_heights(heights).ok_or(format!("line {at}: heights {heights:?}"))?;
        let known = Tier::ALL.iter().any(|t| t.name() == tier)
            && BuiltinLook::named(look).is_some()
            && classes.contains(&class)
            && FONTS.contains(&font);
        if !known {
            return Err(format!(
                "line {at} names what the table does not define: {line:?}"
            ));
        }
        out.push(Promise {
            tier: tier.to_owned(),
            look: look.to_owned(),
            heights,
            class: class.to_owned(),
            font: font.to_owned(),
        });
    }
    Ok(out)
}

/// The heights `LOW-HIGH` or `LOW-` name.
fn read_heights(text: &str) -> Option<(u32, Option<u32>)> {
    let (low, high) = text.split_once('-')?;
    let low = low.parse().ok()?;
    match high {
        "" => Some((low, None)),
        high => high
            .parse()
            .ok()
            .filter(|h| *h >= low)
            .map(|h| (low, Some(h))),
    }
}

/// The font the promise table names for `class` in `look` on `tier` at
/// `height`, or why it names none or more than one. A row of the tier
/// `full-emoji` stands in for `full`'s rows of its class and heights.
pub fn promised<'a>(
    rows: &'a [Promise],
    tier: Tier,
    look: BuiltinLook,
    height: u32,
    class: &str,
) -> Result<&'a str, String> {
    let of = |tier: Tier| -> Vec<&Promise> {
        rows.iter()
            .filter(|r| r.tier == tier.name() && r.look == look.name() && r.class == class)
            .filter(|r| r.holds_at(height))
            .collect()
    };
    let found = match (tier, of(tier)) {
        (Tier::FullEmoji, own) if own.is_empty() => of(Tier::Full),
        (_, own) => own,
    };
    match found[..] {
        [one] => Ok(&one.font),
        _ => Err(format!(
            "the table has {} rows for {} {} at {height} px, class {class}",
            found.len(),
            tier.name(),
            look.name()
        )),
    }
}

/// The font files the built-in looks name, by their file names in the
/// package's font folder: every `source=` and `strike=` path under
/// [`PACKAGE_FONTS`] in their text fonts and their compiled layers.
pub fn package_files() -> Vec<String> {
    let texts = [TextFont::Terminus.text(), TextFont::CulletMono.text()]
        .into_iter()
        .flatten()
        .chain(
            ["unifont", "nerd-symbols", "noto-emoji"]
                .iter()
                .filter_map(|n| looks::layer_text(n)),
        );
    let from = format!("{}/", PACKAGE_FONTS.trim_end_matches('/'));
    let mut out: Vec<String> = Vec::new();
    for text in texts {
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let file = value.split_once(':').map(|(_, p)| p).unwrap_or(value);
            if matches!(key, "source" | "strike")
                && let Some(name) = file.strip_prefix(&from)
                && !out.iter().any(|f| f == name)
            {
                out.push(name.to_owned());
            }
        }
    }
    out
}

/// Lays out `tier`'s font folder under `root`, as `make install` lays it
/// out at `usr/share/vtium/fonts`, each file copied from the first of
/// `staged` that holds it, and gives the folder; or why a file is missing.
/// The binary alone has no font folder.
pub fn lay_out(tier: Tier, root: &Path, staged: &[PathBuf]) -> Result<PathBuf, String> {
    let fonts = root.join(tier.name()).join("usr/share/vtium/fonts");
    if tier == Tier::Binary {
        return Ok(fonts);
    }
    std::fs::create_dir_all(&fonts).map_err(|e| format!("{}: {e}", fonts.display()))?;
    for file in package_files() {
        let Some(from) = staged.iter().map(|d| d.join(&file)).find(|p| p.is_file()) else {
            return Err(format!(
                "{file} is in none of {staged:?}: `make font-files` stages Terminus and Unifont, and `make cullet-mono` builds Cullet Mono"
            ));
        };
        std::fs::copy(&from, fonts.join(&file)).map_err(|e| format!("{}: {e}", from.display()))?;
    }
    Ok(fonts)
}

/// What drew one character of the sample line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    /// The font, as the promise table names fonts.
    pub font: String,
    /// The link of the chain that drew the line.
    pub link: String,
    /// The cell the line was drawn in.
    pub cell: Cell,
}

/// The font helper's engines, each loaded once for its font set's text.
#[derive(Default)]
pub struct Engines {
    loaded: BTreeMap<String, Result<Engine, String>>,
    fonts: Vec<PathBuf>,
}

impl Engines {
    /// The engines of a tier whose font folders are `fonts`: the
    /// package's, and the folder of an active emoji font where there is
    /// one.
    pub fn new(fonts: &[&Path]) -> Engines {
        Engines {
            loaded: BTreeMap::new(),
            fonts: fonts.iter().map(|f| f.to_path_buf()).collect(),
        }
    }

    /// The engine of the font set `text`, as the font helper loads it, or
    /// why it cannot load.
    fn of(&mut self, text: &str) -> Result<&Engine, String> {
        let fonts = self.fonts.clone();
        self.loaded
            .entry(text.to_owned())
            .or_insert_with(|| {
                let frit = vtium_font_helper::serve::FritText {
                    name: "tier".to_owned(),
                    text: text.to_owned(),
                };
                let paths = Paths {
                    font_dirs: fonts,
                    ..Paths::default()
                };
                Engine::load(&frit, &paths, None)
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The characters of `chars` that the font set `text` draws at `cell`.
    fn draws(&mut self, text: &str, cell: Cell, chars: &[char]) -> Vec<char> {
        let want: Vec<u32> = chars.iter().map(|&c| u32::from(c)).collect();
        let Ok(engine) = self.of(text) else {
            return Vec::new();
        };
        let Ok(Some(bytes)) = engine.draw(cell, &want) else {
            return Vec::new();
        };
        let Some(face) = Set::from_bytes(bytes)
            .ok()
            .and_then(|set| SetFace::new(Arc::new(set), cell.height))
        else {
            return Vec::new();
        };
        chars
            .iter()
            .copied()
            .filter(|&c| face.has_glyph(c))
            .collect()
    }

    /// Takes the font helper's answer for the cell of `frit`'s first
    /// source at `height` into `chosen`, where the console would ask it,
    /// returning false where the set cannot supply its text family.
    fn answer(&mut self, chosen: &mut Chosen, frit: Option<&FritText>, height: u32) -> bool {
        let Some(frit) = frit else {
            return true;
        };
        if !chosen.wants_own_cell(height, false) {
            return true;
        }
        let Ok(engine) = self.of(&frit.text) else {
            return !chosen.names_family();
        };
        let answer = match engine.own_cell(height) {
            Ok(vtium_font_helper::serve::OwnCell::Bitmap(cell)) => OwnCell::Bitmap(cell),
            Ok(vtium_font_helper::serve::OwnCell::Outline(cell)) => OwnCell::Outline(cell),
            Err(_) => return !chosen.names_family() || engine.has_text_font(),
        };
        chosen.set_own_cell_at(answer, height, false);
        true
    }
}

/// `look`'s chain on `tier`, its font files in the folder
/// `vtium::font::put_package_fonts` put in place, every file there
/// active, as every build activates the files it installs; its links in
/// the tier's order of `default`'s chain.
pub fn tier_chain(tier: Tier, look: BuiltinLook) -> Result<Chain, String> {
    let sources = Sources {
        frits: PathBuf::from("/nonexistent/vtium-tiers-frits"),
        trust: vtium::font::trust(),
        helper: None,
    };
    let active = |p: &Path| p.is_file();
    let mut chain = vtium::font::chain(
        &sources,
        &Drawing::Builtin(look),
        None,
        false,
        None,
        &active,
    );
    let Some(last) = chain.links.pop() else {
        return Err(format!("{} has an empty chain", look.name()));
    };
    let mut ordered = Vec::new();
    for link in look.chain(tier.terminus_first()) {
        if link.font == TextFont::Builtin {
            continue;
        }
        if let Some(at) = chain.links.iter().position(|l| l.name == link.font.name()) {
            let mut found = chain.links.remove(at);
            found.min_cell = link.min_cell;
            ordered.push(found);
        }
    }
    if let Some(left) = chain.links.first() {
        return Err(format!(
            "{}'s chain holds {}, which the look does not name",
            look.name(),
            left.name
        ));
    }
    ordered.push(last);
    chain.links = ordered;
    Ok(chain)
}

/// The link of `chain` that draws at `height`, and its font as the head
/// draws it there, as `App::chain_font` judges the chain: from its first
/// link, skip missing text families. A link with `min-cell=any` draws, the last link draws,
/// and any other draws where the cell the font helper gives it at the
/// height meets its `min-cell`, or where the helper gives none, since the
/// console then waits for a late answer.
pub fn judge(chain: &Chain, height: u32, engines: &mut Engines) -> Option<(usize, Chosen, u32)> {
    let count = chain.links.len();
    for (at, link) in chain.links.iter().enumerate() {
        let mut chosen = chain.chosen(at, false, None)?;
        let frit = match &link.font {
            LinkFont::Frit { frit, .. } => Some(frit),
            LinkFont::Builtin { .. } => None,
        };
        if !engines.answer(&mut chosen, frit, height) {
            continue;
        }
        let snapped = chosen.snap(height);
        if snapped != height && !engines.answer(&mut chosen, frit, snapped) {
            continue;
        }
        let met = at.saturating_add(1) == count
            || link.min_cell == MinCell::Any
            || chosen
                .known_cell(snapped)
                .is_none_or(|c| link.min_cell.met_by(c.width, c.height));
        if met {
            return Some((at, chosen, snapped));
        }
    }
    None
}

/// The font the promise table names for a source of a font set, by the
/// file or family its `source=` line names.
fn font_of(source: &str) -> String {
    let named = [
        ("/ter-u", "terminus"),
        ("/CulletMono-", "cullet-mono"),
        ("/unifont", "unifont"),
        ("Symbols Nerd Font", "nerd-symbols"),
        ("Noto Color Emoji", "noto-emoji"),
    ];
    named
        .iter()
        .find(|(part, _)| source.contains(part))
        .map_or_else(|| source.to_owned(), |(_, font)| (*font).to_owned())
}

/// The font set `text` cut after each of its sources in turn: each cut's
/// text, with a layer whose lines the cut leaves open closed, and the font
/// of the source it ends with.
fn cuts(text: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = text.split('\n').collect();
    let starts: Vec<usize> = (0..lines.len())
        .filter(|&i| lines.get(i).is_some_and(|l| l.starts_with("source=")))
        .collect();
    let mut out = Vec::new();
    for (n, &start) in starts.iter().enumerate() {
        let end = starts
            .get(n.saturating_add(1))
            .copied()
            .unwrap_or(lines.len());
        let kept = lines.get(..end).unwrap_or_default();
        let open = kept.iter().fold(false, |open, line| {
            match (open, line.strip_prefix("layer=")) {
                (false, Some(name)) if !name.is_empty() => true,
                (true, Some("")) => false,
                (open, _) => open,
            }
        });
        let mut cut = kept.join("\n");
        if open {
            cut.push('\n');
            cut.push_str(vtium_font::set::layer::END);
        }
        let source = lines.get(start).copied().unwrap_or_default();
        out.push((cut, font_of(source)));
    }
    out
}

/// What draws each character of [`SAMPLE`] in `chain` at `height`.
pub fn draw_sample(
    chain: &Chain,
    height: u32,
    engines: &mut Engines,
) -> Result<Vec<Drawn>, String> {
    let (at, chosen, snapped) = judge(chain, height, engines)
        .ok_or(format!("no link of {} draws at {height}", chain.look))?;
    let face = chosen
        .face(snapped, "")
        .ok_or(format!("{} draws no face at {snapped}", chain.look))?;
    let cell = face.cell();
    let link = chain.links.get(at).ok_or("no link")?;
    let chars: Vec<char> = SAMPLE.iter().map(|(c, _)| *c).collect();
    let mut by: BTreeMap<char, String> = BTreeMap::new();
    if let LinkFont::Frit { frit, .. } = &link.font {
        let mut left: Vec<char> = engines.draws(&frit.text, cell, &chars);
        for (cut, font) in cuts(&frit.text) {
            if left.is_empty() {
                break;
            }
            let drawn = engines.draws(&cut, cell, &left);
            left.retain(|c| !drawn.contains(c));
            for c in drawn {
                by.insert(c, font.clone());
            }
        }
        for c in left {
            by.insert(c, "unattributed".to_owned());
        }
    }
    // a character the font set does not draw falls to the built-in font
    // in the font set's cell
    let builtin = Chosen::builtins(Some(cell)).face(cell.height, "");
    Ok(chars
        .iter()
        .map(|&c| {
            let font = if vtium_font::sprite::has(c) {
                "sprite".to_owned()
            } else if let Some(font) = by.get(&c) {
                font.clone()
            } else if builtin.as_ref().is_some_and(|f| f.has_glyph(c)) {
                "builtin".to_owned()
            } else {
                "none".to_owned()
            };
            Drawn {
                font,
                link: link.name.clone(),
                cell,
            }
        })
        .collect())
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    /// A folder of the test's own in the temporary folder, removed when the
    /// test ends.
    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Where distributions install Noto Color Emoji: Arch's, Debian's and
    /// Fedora's paths.
    const NOTO_EMOJI: [&str; 3] = [
        "/usr/share/fonts/noto/NotoColorEmoji.ttf",
        "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
        "/usr/share/fonts/google-noto-emoji/NotoColorEmoji.ttf",
    ];

    #[test]
    fn a_larger_bitmap_refuses_only_the_cell_even_with_a_missing_family() {
        let frit = FritText {
            name: "mixed".to_owned(),
            text: "cell=8x16\nsource=builtin:unscii-8\nsource=builtin:unifont\nsource=font:VT420 Missing\n".to_owned(),
        };
        let mut chosen = Chosen::frit(frit.clone(), false, None).unwrap();
        assert!(Engines::default().answer(&mut chosen, Some(&frit), 16));
        assert_eq!(
            chosen.known_cell(16),
            Some(Cell {
                width: 8,
                height: 16
            })
        );
    }

    // Every tier, look, class and height the test draws has exactly one
    // row, and every row reads.
    #[test]
    fn the_table_promises_one_font_for_each_case() {
        let rows = promises(PROMISES).unwrap();
        for tier in Tier::ALL {
            for look in BuiltinLook::ALL {
                for height in HEIGHTS {
                    for (_, class) in SAMPLE {
                        promised(&rows, tier, look, height, class).unwrap();
                    }
                }
            }
        }
        assert!(
            promises("tier\tlook\theights\tclass\tfont\nfull\tdefault\t8-\ttext\tfira\n").is_err()
        );
        assert!(
            promises("tier\tlook\theights\tclass\tfont\nfull\tdefault\t9-8\ttext\tnone\n").is_err()
        );
    }

    // Each cut of a font set ends with one more of its sources, and a cut
    // inside a layer's lines closes the layer.
    #[test]
    fn a_font_set_is_cut_after_each_source() {
        let text = "source=bdf:/f/ter-u16n.bdf.gz\nlayer=unifont\nsource=hex:/f/unifont.hex\ncover=U+0000-U+DFFF\nlayer=";
        let got = cuts(text);
        assert_eq!(got.len(), 2);
        assert_eq!(
            got[0],
            (
                "source=bdf:/f/ter-u16n.bdf.gz\nlayer=unifont\nlayer=".to_owned(),
                "terminus".to_owned()
            )
        );
        assert_eq!(got[1], (text.to_owned(), "unifont".to_owned()));
    }

    // ADR-1204 D16: each built-in look draws on each install tier what the
    // promise table names, at every cell height of the test.
    #[test]
    fn each_built_in_look_draws_what_it_promises_on_each_tier() {
        let (Some(files), cullet) = (
            std::env::var_os("VTIUM_FONT_FILES"),
            std::env::var_os("VTIUM_CULLET_MONO"),
        ) else {
            println!(
                "skipped: VTIUM_FONT_FILES names no folder of staged font files; `make test-tools` stages them and runs this test"
            );
            return;
        };
        // make runs in the workspace's root and names the folders from
        // there, and cargo runs the test in this crate's folder
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut staged = vec![workspace.join(files)];
        staged.extend(cullet.map(|c| workspace.join(c)));
        staged.push(crate::fonts::cache_dir());
        let root =
            Scratch(std::env::temp_dir().join(format!("vtium-tiers-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&root.0);
        let rows = promises(PROMISES).unwrap();
        let emoji = root.0.join("emoji");
        let noto = NOTO_EMOJI.iter().map(Path::new).find(|p| p.is_file());
        match noto {
            Some(noto) => {
                std::fs::create_dir_all(&emoji).unwrap();
                std::fs::copy(noto, emoji.join("NotoColorEmoji.ttf")).unwrap();
            }
            None => println!("skipped the tier full-emoji: none of {NOTO_EMOJI:?} is here"),
        }
        let mut faults = Vec::new();
        let mut seen = Vec::new();
        for tier in Tier::ALL {
            if tier == Tier::FullEmoji && noto.is_none() {
                continue;
            }
            let fonts = lay_out(tier, &root.0, &staged).unwrap();
            vtium::font::put_package_fonts(&fonts);
            let mut dirs = vec![fonts.as_path()];
            if tier == Tier::FullEmoji {
                dirs.push(&emoji);
            }
            let mut engines = Engines::new(&dirs);
            for look in BuiltinLook::ALL {
                let chain = tier_chain(tier, look).unwrap();
                for height in HEIGHTS {
                    let drawn = draw_sample(&chain, height, &mut engines).unwrap();
                    for ((c, class), d) in SAMPLE.iter().zip(&drawn) {
                        let want = promised(&rows, tier, look, height, class).unwrap();
                        let line = format!(
                            "{} {} {height} px U+{:04X} {class}: {} ({} in {}x{})",
                            tier.name(),
                            look.name(),
                            u32::from(*c),
                            d.font,
                            d.link,
                            d.cell.width,
                            d.cell.height
                        );
                        if d.font != want {
                            faults.push(format!("{line}, but the table promises {want}"));
                        }
                        seen.push(line);
                    }
                }
            }
        }
        println!("{}", seen.join("\n"));
        assert!(
            faults.is_empty(),
            "{} characters draw otherwise than the table promises:\n{}",
            faults.len(),
            faults.join("\n")
        );
    }

    /// Where Arch installs Symbols Nerd Font Mono, which the catalog's
    /// `nerd-symbols` layer names; the specimens' cache holds a copy too.
    const NERD_SYMBOLS: &str = "/usr/share/fonts/TTF/SymbolsNerdFontMono-Regular.ttf";

    /// The catalog's sets and layers, as `make install` and
    /// `make install-fonts` stage them in `/etc/vtium/fonts`, copied into
    /// `frits` with each path into the package's font folder moved to
    /// `fonts`, where the test laid the folder out.
    fn lay_out_catalog(frits: &Path, fonts: &Path) {
        let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/vtium-config/frits");
        let from = format!("{}/", PACKAGE_FONTS.trim_end_matches('/'));
        let to = format!("{}/", fonts.display());
        for folder in std::fs::read_dir(&catalog).unwrap() {
            let folder = folder.unwrap().path();
            let into = frits.join(folder.file_name().unwrap());
            std::fs::create_dir_all(&into).unwrap();
            for file in std::fs::read_dir(&folder).unwrap() {
                let file = file.unwrap().path();
                let text = std::fs::read_to_string(&file).unwrap();
                std::fs::write(
                    into.join(file.file_name().unwrap()),
                    text.replace(&from, &to),
                )
                .unwrap();
            }
        }
    }

    /// What the set `dec-vt420` promises for `class` at `height` in a look
    /// whose `min-cell` is 8x16, with the VT420 faces installed and with
    /// Symbols Nerd Font Mono and Noto Color Emoji active where `icons` and
    /// `emoji` say. The VT420 font meets 8x16 from 20 pixels up; under
    /// that the look's text falls to bitmap Terminus, with the set's
    /// layers behind it, and the built-in font's 8x8 strike at 8 pixels.
    fn vt420_promise(height: u32, class: &str, c: char, icons: bool, emoji: bool) -> &'static str {
        let vt420 = height >= 20;
        // Unifont's glyphs are 8x16 and 16x16, so they fit from 16 pixels
        let unifont = height >= 16;
        match class {
            "text" if c == 'A' && vt420 => "source=font:VT420",
            "text" if height < 12 => "builtin",
            "text" if !vt420 => "terminus",
            // the VT420 lacks code page 437's symbols; Noto Color Emoji
            // holds the heart, and Unifont every other one
            "text" if emoji => "noto-emoji",
            "text" => "unifont",
            "box" => "sprite",
            // Terminus holds the Powerline separator and comes before the
            // layers where it draws the text
            "powerline" if (12..20).contains(&height) => "terminus",
            "powerline" | "icon" if icons => "nerd-symbols",
            "emoji" if emoji => "noto-emoji",
            "emoji" | "cjk" if unifont => "unifont",
            _ => "none",
        }
    }

    // #490: the catalog set dec-vt420, named by a look a person writes
    // with a min-cell of 8x16, draws on the full package's tier with the
    // VT420 faces installed: each character of the sample line comes from
    // the font the set promises at each cell height, and draws as a hollow
    // box only where the set promises no glyph. No vtium package carries
    // the VT420 faces, so only the second part runs where VTIUM_VT420_FONTS names a
    // folder that holds them, beside the staged files the test above
    // needs.
    //
    // References:
    // - ADR-1204 D16: a look's min-cell, the fall to Terminus, and a
    //   complete layer stack.
    // - ADR-1500 D8: the VT420 font's package, apart from vtium's.
    #[test]
    fn the_dec_vt420_set_draws_what_it_promises() {
        let (Some(files), cullet, vt420) = (
            std::env::var_os("VTIUM_FONT_FILES"),
            std::env::var_os("VTIUM_CULLET_MONO"),
            std::env::var_os("VTIUM_VT420_FONTS"),
        ) else {
            println!("skipped: VTIUM_FONT_FILES names no folder of staged font files");
            return;
        };
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut staged = vec![workspace.join(files)];
        staged.extend(cullet.map(|c| workspace.join(c)));
        staged.push(crate::fonts::cache_dir());
        let root =
            Scratch(std::env::temp_dir().join(format!("vtium-vt420-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&root.0);
        let fonts = lay_out(Tier::Full, &root.0, &staged).unwrap();
        vtium::font::put_package_fonts(&fonts);
        let frits = root.0.join("frits");
        lay_out_catalog(&frits, &fonts);
        let sources = vtium::font::Sources {
            frits: frits.clone(),
            trust: vtium::font::trust().below(&root.0),
            helper: None,
        };
        let wanted = vtium::font::Wanted {
            name: "dec-vt420".to_owned(),
            came: vtium::font::Came::Config,
        };
        let active = |p: &Path| p.is_file();
        let chain = vtium::font::chain(
            &sources,
            &Drawing::Written("vt420".to_owned()),
            Some(&wanted),
            false,
            MinCell::parse("8x16"),
            &active,
        );
        // With only the package fonts installed, Terminus draws A even
        // at a height where the VT420 face would meet the minimum.
        let mut package = Engines::new(&[fonts.as_path()]);
        let drawn = draw_sample(&chain, 24, &mut package).unwrap();
        assert_eq!(drawn.first().unwrap().font, "terminus");

        let Some(vt420) = vt420 else {
            return;
        };
        let mut dirs = vec![fonts.clone(), workspace.join(vt420)];
        let extra = root.0.join("extra");
        std::fs::create_dir_all(&extra).unwrap();
        let found = |name: &str, at: &[PathBuf]| {
            let from = at.iter().find(|p| p.is_file());
            if let Some(from) = from {
                std::fs::copy(from, extra.join(name)).unwrap();
            }
            from.is_some()
        };
        let cache = crate::fonts::cache_dir();
        let icons = found(
            "SymbolsNerdFontMono-Regular.ttf",
            &[
                PathBuf::from(NERD_SYMBOLS),
                cache.join("SymbolsNerdFontMono-Regular.ttf"),
            ],
        );
        let emoji = found(
            "NotoColorEmoji.ttf",
            &NOTO_EMOJI
                .iter()
                .map(PathBuf::from)
                .chain([cache.join("NotoColorEmoji.ttf")])
                .collect::<Vec<_>>(),
        );
        dirs.push(extra.clone());
        let dirs: Vec<&Path> = dirs.iter().map(PathBuf::as_path).collect();
        let mut engines = Engines::new(&dirs);
        let mut faults = Vec::new();
        let mut seen = Vec::new();
        for height in HEIGHTS.iter().copied().chain([20]) {
            let drawn = draw_sample(&chain, height, &mut engines).unwrap();
            for ((c, class), d) in SAMPLE.iter().zip(&drawn) {
                let want = vt420_promise(height, class, *c, icons, emoji);
                let line = format!(
                    "dec-vt420 {height} px U+{:04X} {class}: {} ({} in {}x{})",
                    u32::from(*c),
                    d.font,
                    d.link,
                    d.cell.width,
                    d.cell.height
                );
                if d.font != want {
                    faults.push(format!("{line}, but the set promises {want}"));
                }
                seen.push(line);
            }
        }
        println!("{}", seen.join("\n"));
        assert!(
            faults.is_empty(),
            "{} characters draw otherwise than the set promises:\n{}",
            faults.len(),
            faults.join("\n")
        );
    }
}
