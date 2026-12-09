//! The picture sheet, `make picture-sheet`: a page on which the maintainer
//! judges every pixel golden that moved or was added between two commits.
//! The goldens are tier 2's, under `tools/tier2/goldens/`, the specimens',
//! under `docs/specimens/`, and tier 3's, under `tools/tier3/goldens/`, in
//! PPM or PNG. The specimens' collages are left out, because each one only
//! gathers its profile's screens.
//!
//! Each golden gets a card. A moved one shows its picture at the base commit
//! beside its picture at the head commit, then a third picture of the pixels
//! that changed, in red on black. Its heading gives how many changed. A new
//! one shows alone. Tier 3's provisional list adds a card for each golden it
//! names that did not move, which shows the picture at the head commit. That
//! card's text is the list's reason, and the page lists each row that names
//! no golden. The cards stand under a heading for each tier, each specimen
//! profile and each tier 3 variant, and the page opens with links to them.
//!
//! Every picture shows at 1:1, and a wide one scrolls sideways in its frame.
//! Each card has Accepted and Not accepted radios and a note box. The page's
//! script turns the picks into text that the maintainer pastes back into the
//! session. A sheet can hold one source alone, such as tier 3, when the whole
//! sheet is too large to publish at once.
//!
//! The tool reads every file through git, at the commits it is given, so the
//! checkout's working tree does not matter. It converts each PPM to PNG
//! itself and copies a PNG golden as it is.
//!
//! References:
//! - ADR-1503 D10: only the maintainer accepts a pixel golden, by eye.
//! - ADR-1505: V3, the maintainer's verdict on the picture sheet.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where tier 2's goldens live in the checkout.
pub const TIER2_GOLDENS: &str = "tools/tier2/goldens/";
/// Where the specimens live in the checkout.
pub const SPECIMENS: &str = "docs/specimens/";
/// Where tier 3's goldens live in the checkout, one folder per variant.
pub const TIER3_GOLDENS: &str = "tools/tier3/goldens/";
/// Tier 3's list of provisional goldens: `VARIANT/SCREEN`, a tab and why.
pub const TIER3_PROVISIONAL: &str = "tools/tier3/provisional.tsv";
/// Tier 2's list of provisional cases, one name per row.
pub const TIER2_PROVISIONAL: &str = "tools/tier2/provisional.tsv";
/// The specimens' list of provisional profiles, one profile name per row.
pub const SPECIMENS_PROVISIONAL: &str = "docs/specimens/provisional.tsv";

/// The page's HTML, with `__NAME__` markers where the sheet's values go.
const TEMPLATE: &str = include_str!("../sheet.html");

/// Why the sheet could not be written.
#[derive(Debug)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// How a golden changed between the two commits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// It exists at both commits, with different bytes.
    Moved,
    /// It exists only at the head commit.
    Added,
    /// It is the same at both commits, and a provisional list names it.
    Listed,
}

/// Where a golden comes from: its tier, or the specimens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Tier2,
    Specimens,
    Tier3,
}

impl Source {
    /// The source of the golden at `path`, if `path` is under one.
    pub fn of(path: &str) -> Option<Source> {
        if path.starts_with(TIER2_GOLDENS) {
            Some(Source::Tier2)
        } else if path.starts_with(SPECIMENS) {
            Some(Source::Specimens)
        } else if path.starts_with(TIER3_GOLDENS) {
            Some(Source::Tier3)
        } else {
            None
        }
    }

    /// The source that `name` names: `tier2`, `specimens` or `tier3`.
    pub fn parse(name: &str) -> Result<Source> {
        match name {
            "tier2" => Ok(Source::Tier2),
            "specimens" => Ok(Source::Specimens),
            "tier3" => Ok(Source::Tier3),
            _ => Err(Error(format!("{name} is not tier2, specimens or tier3"))),
        }
    }
}

/// A golden that moved or was added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Golden {
    pub change: Change,
    /// Its path from the checkout's root.
    pub path: String,
}

/// The checkout, read through `git -C ROOT`.
pub struct Git {
    root: PathBuf,
}

impl Git {
    pub fn new(root: &Path) -> Self {
        Git {
            root: root.to_path_buf(),
        }
    }

    /// Runs git with `args` and returns what it printed, or an error that
    /// carries what it said on stderr. GIT_DIR and GIT_WORK_TREE are cleared
    /// so that the checkout at the root is the one git reads, even when the
    /// tool runs from a git hook.
    fn run(&self, args: &[&str]) -> Result<Vec<u8>> {
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(args)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .map_err(|e| Error(format!("cannot run git: {e}")))?;
        if !out.status.success() {
            return Err(Error(format!(
                "git {} failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        Ok(out.stdout)
    }

    /// The full hash of the commit that `rev` names.
    pub fn commit(&self, rev: &str) -> Result<String> {
        let spec = format!("{rev}^{{commit}}");
        let out = self
            .run(&["rev-parse", "--verify", "--quiet", &spec])
            .map_err(|_| Error(format!("{rev} names no commit in {}", self.root.display())))?;
        Ok(String::from_utf8_lossy(&out).trim().to_string())
    }

    /// The bytes of `path` at commit `rev`.
    pub fn blob(&self, rev: &str, path: &str) -> Result<Vec<u8>> {
        self.run(&["cat-file", "blob", &format!("{rev}:{path}")])
    }

    /// The bytes of `path` at commit `rev`, or nothing when the commit has
    /// no such file.
    pub fn blob_if_any(&self, rev: &str, path: &str) -> Result<Option<Vec<u8>>> {
        let spec = format!("{rev}:{path}");
        if self.run(&["cat-file", "-e", &spec]).is_err() {
            return Ok(None);
        }
        self.blob(rev, path).map(Some)
    }

    /// The subject of the last commit after `base`, up to `head`, that
    /// touched `path`.
    pub fn subject(&self, base: &str, head: &str, path: &str) -> Result<String> {
        let range = format!("{base}..{head}");
        let out = self.run(&["log", "-1", "--format=%s", &range, "--", path])?;
        Ok(String::from_utf8_lossy(&out).trim().to_string())
    }

    /// Every golden that moved or was added between `base` and `head`, in
    /// git's order. A deleted golden has nothing to judge, so it is left
    /// out. Renames are not followed: a golden under a new name is a new
    /// golden.
    pub fn goldens(&self, base: &str, head: &str) -> Result<Vec<Golden>> {
        let out = self.run(&[
            "diff",
            "--name-status",
            "--no-renames",
            "-z",
            base,
            head,
            "--",
            TIER2_GOLDENS,
            SPECIMENS,
            TIER3_GOLDENS,
        ])?;
        let text = String::from_utf8(out)
            .map_err(|_| Error("git named a path that is not UTF-8".into()))?;
        let mut fields = text.split('\0');
        let mut goldens = Vec::new();
        while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
            let change = match status {
                "M" | "T" => Change::Moved,
                "A" => Change::Added,
                _ => continue,
            };
            if is_golden(path) {
                goldens.push(Golden {
                    change,
                    path: path.to_string(),
                });
            }
        }
        Ok(goldens)
    }
}

/// Whether `path` is a pixel golden the sheet shows: a `.ppm` or `.png`
/// under tier 2's goldens, tier 3's goldens or the specimens, other than a
/// collage.
pub fn is_golden(path: &str) -> bool {
    let under = Source::of(path).is_some();
    let file = path.rsplit('/').next().unwrap_or(path);
    let picture = file.ends_with(".ppm") || file.ends_with(".png");
    under && picture && !file.contains("collage")
}

/// The file name of a golden's pictures on the sheet, after `before-` or
/// `after-`: the path from the specimens' folder, or from tier 2's or tier
/// 3's goldens with `tier2-` or `tier3-` in front, its slashes turned into
/// dashes, ending in `.png`. `tools/tier2/goldens/ascii.ppm` becomes
/// `tier2-ascii.png`, `tools/tier3/goldens/2d-1280x800/sgr.png` becomes
/// `tier3-2d-1280x800-sgr.png`, and `docs/specimens/640x480/screen-1.png`
/// becomes `640x480-screen-1.png`.
pub fn image_name(path: &str) -> String {
    let rest = if let Some(rest) = path.strip_prefix(TIER2_GOLDENS) {
        format!("tier2-{rest}")
    } else if let Some(rest) = path.strip_prefix(TIER3_GOLDENS) {
        format!("tier3-{rest}")
    } else {
        path.strip_prefix(SPECIMENS).unwrap_or(path).to_string()
    };
    let rest = rest.replace('/', "-");
    match rest.strip_suffix(".ppm") {
        Some(stem) => format!("{stem}.png"),
        None => rest,
    }
}

/// A card's id, which names its radios and keys its picks: the image name
/// without `.png`.
pub fn card_id(path: &str) -> String {
    let name = image_name(path);
    name.strip_suffix(".png").unwrap_or(&name).to_string()
}

/// The name a card shows and the verdict text uses: its id, without
/// `tier2-` for a tier 2 golden, and `VARIANT/SCREEN`, as tier 3's
/// provisional list writes it, for a tier 3 golden.
pub fn card_name(path: &str) -> String {
    if let Some(name) = tier3_name(path) {
        return name.to_string();
    }
    let id = card_id(path);
    match id.strip_prefix("tier2-") {
        Some(name) if path.starts_with(TIER2_GOLDENS) => name.to_string(),
        _ => id,
    }
}

/// A tier 3 golden's `VARIANT/SCREEN`: its path under tier 3's goldens
/// without `.png`.
fn tier3_name(path: &str) -> Option<&str> {
    let rest = path.strip_prefix(TIER3_GOLDENS)?;
    Some(rest.rsplit_once('.').map_or(rest, |(stem, _)| stem))
}

/// A tier 3 golden's variant: the folder its screens share.
fn variant(path: &str) -> Option<&str> {
    let name = tier3_name(path)?;
    Some(name.rsplit_once('/').map_or("", |(dir, _)| dir))
}

/// A specimen's profile: its folder under `docs/specimens/`, such as
/// `640x480` or `simulated/320x240-gray4`. Tier 2's goldens have none.
fn profile(path: &str) -> Option<&str> {
    let rest = path.strip_prefix(SPECIMENS)?;
    Some(rest.rsplit_once('/').map_or("", |(dir, _)| dir))
}

/// The heading a card stands under: `Tier 2`, `Specimens: ` and the
/// profile with its slashes turned into dashes, or `Tier 3: ` and the
/// variant.
pub fn group(path: &str) -> String {
    if let Some(variant) = variant(path) {
        return format!("Tier 3: {variant}");
    }
    match profile(path) {
        None => "Tier 2".to_string(),
        Some("") => "Specimens".to_string(),
        Some(dir) => format!("Specimens: {}", dir.replace('/', "-")),
    }
}

/// Where a group sorts: tier 2 first, then the specimens' profiles by their
/// screen's size, smallest first, the simulated displays after the real
/// ones, then tier 3's variants by name.
fn group_order(path: &str) -> (u8, u8, u64, String) {
    if let Some(variant) = variant(path) {
        return (2, 0, 0, variant.to_string());
    }
    let Some(dir) = profile(path) else {
        return (0, 0, 0, String::new());
    };
    let simulated = u8::from(dir.starts_with("simulated/"));
    let last = dir.rsplit('/').next().unwrap_or(dir);
    let area = screen_size(last).map_or(u64::MAX, |(w, h)| u64::from(w) * u64::from(h));
    (1, simulated, area, dir.to_string())
}

/// The `WxH` at the start of a profile's name, as in `320x240-gray4`.
fn screen_size(name: &str) -> Option<(u32, u32)> {
    let (w, rest) = name.split_once('x')?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    Some((w.parse().ok()?, rest[..digits].parse().ok()?))
}

/// The names in the first column of a provisional list, its comment lines
/// and blank lines left out.
pub fn provisional_names(tsv: &str) -> BTreeSet<String> {
    tsv.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split('\t').next())
        .map(|name| name.trim().to_string())
        .collect()
}

/// The rows of a provisional list whose first column is a name and whose
/// second is why: each name and its reason, its comment lines and blank
/// lines left out. A row with no tab has an empty reason.
pub fn provisional_rows(tsv: &str) -> BTreeMap<String, String> {
    tsv.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let (name, why) = line.split_once('\t').unwrap_or((line, ""));
            (name.trim().to_string(), why.trim().to_string())
        })
        .collect()
}

/// The goldens that the tiers' provisional lists name at the head commit.
#[derive(Debug, Default)]
pub struct Provisional {
    /// Tier 2's cases, by name.
    pub tier2: BTreeSet<String>,
    /// The specimens' profiles, by name: the last part of the profile's
    /// folder, so `320x240-gray4` for `simulated/320x240-gray4`.
    pub specimens: BTreeSet<String>,
    /// Tier 3's goldens, by `VARIANT/SCREEN`, each with its reason.
    pub tier3: BTreeMap<String, String>,
}

impl Provisional {
    /// Whether the golden at `path` is still provisional: a tier 2 golden
    /// whose name is on tier 2's list, a tier 3 golden on tier 3's list, or
    /// a specimen whose profile is on the specimens' list.
    pub fn holds(&self, path: &str) -> bool {
        if let Some(name) = tier3_name(path) {
            return self.tier3.contains_key(name);
        }
        if let Some(file) = path.strip_prefix(TIER2_GOLDENS) {
            let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
            return self.tier2.contains(stem);
        }
        profile(path).is_some_and(|dir| {
            self.specimens
                .contains(dir.rsplit('/').next().unwrap_or(dir))
        })
    }
}

/// The text under each card, from a notes file: a TSV of a golden's path, a
/// tab and the text. Blank lines and lines that start with `#` are left out.
pub fn read_notes(tsv: &str) -> Result<BTreeMap<String, String>> {
    let mut notes = BTreeMap::new();
    for (n, line) in tsv.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((path, text)) = line.split_once('\t') else {
            return Err(Error(format!(
                "notes line {}: no tab between the path and the text",
                n + 1
            )));
        };
        notes.insert(path.trim().to_string(), text.trim().to_string());
    }
    Ok(notes)
}

/// A picture ready for the sheet: its size and its PNG bytes.
#[derive(Debug)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub png: Vec<u8>,
}

/// The pixels of a binary PPM (P6) or PGM (P5): 3 or 1 bytes a pixel, each
/// sample scaled to 0..=255.
#[derive(Debug, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    /// 3 for RGB, 1 for gray.
    pub channels: usize,
    pub data: Vec<u8>,
}

/// Reads a binary PPM (P6) or PGM (P5) with samples of one byte.
pub fn decode_ppm(bytes: &[u8]) -> Result<Pixels> {
    let mut at = 0;
    let mut token = || -> Result<String> {
        loop {
            match bytes.get(at) {
                Some(b'#') => {
                    while bytes.get(at).is_some_and(|&b| b != b'\n') {
                        at += 1;
                    }
                }
                Some(b) if b.is_ascii_whitespace() => at += 1,
                Some(_) => break,
                None => return Err(Error("the PPM header ends early".into())),
            }
        }
        let start = at;
        while bytes.get(at).is_some_and(|b| !b.is_ascii_whitespace()) {
            at += 1;
        }
        Ok(String::from_utf8_lossy(&bytes[start..at]).into_owned())
    };
    let channels = match token()?.as_str() {
        "P6" => 3,
        "P5" => 1,
        magic => return Err(Error(format!("{magic} is not a binary PPM or PGM"))),
    };
    let number = |s: String| {
        s.parse::<u32>()
            .map_err(|_| Error(format!("{s} is not a number in the PPM header")))
    };
    let width = number(token()?)?;
    let height = number(token()?)?;
    let max = number(token()?)?;
    if !(1..=255).contains(&max) {
        return Err(Error(format!(
            "a PPM whose maximum sample is {max} is not one byte a sample"
        )));
    }
    // One whitespace byte ends the header.
    let start = at + 1;
    let len = width as usize * height as usize * channels;
    let data = bytes.get(start..start + len).ok_or_else(|| {
        Error(format!(
            "the PPM holds fewer than the {len} bytes of a {width}x{height} picture"
        ))
    })?;
    let data = if max == 255 {
        data.to_vec()
    } else {
        data.iter()
            .map(|&v| ((u32::from(v.min(max as u8)) * 255 + max / 2) / max) as u8)
            .collect()
    };
    Ok(Pixels {
        width,
        height,
        channels,
        data,
    })
}

/// Encodes pixels as an 8-bit RGB or gray PNG.
pub fn encode_png(pixels: &Pixels) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, pixels.width, pixels.height);
    encoder.set_color(if pixels.channels == 3 {
        png::ColorType::Rgb
    } else {
        png::ColorType::Grayscale
    });
    encoder.set_depth(png::BitDepth::Eight);
    let fail = |e: png::EncodingError| Error(format!("cannot encode a PNG: {e}"));
    let mut writer = encoder.write_header().map_err(fail)?;
    writer.write_image_data(&pixels.data).map_err(fail)?;
    writer.finish().map_err(fail)?;
    Ok(out)
}

/// A golden's bytes as a picture for the sheet: a PPM converted to PNG, a
/// PNG as it is.
pub fn to_picture(path: &str, bytes: Vec<u8>) -> Result<Picture> {
    let fail = |e: Error| Error(format!("{path}: {e}"));
    if path.ends_with(".ppm") {
        let pixels = decode_ppm(&bytes).map_err(fail)?;
        let png = encode_png(&pixels).map_err(fail)?;
        return Ok(Picture {
            width: pixels.width,
            height: pixels.height,
            png,
        });
    }
    let decoder = png::Decoder::new(Cursor::new(&bytes[..]));
    let reader = decoder
        .read_info()
        .map_err(|e| Error(format!("{path}: not a PNG: {e}")))?;
    let (width, height) = (reader.info().width, reader.info().height);
    Ok(Picture {
        width,
        height,
        png: bytes,
    })
}

/// The colour of a changed pixel in the changed-pixels picture.
pub const CHANGED: [u8; 3] = [255, 64, 64];

/// A golden's pixels as 8-bit RGB, to compare its two sides: a PPM's or
/// PGM's samples, or a PNG's after its palette is expanded, its 16-bit
/// samples cut to 8 bits and its alpha dropped.
pub fn decode_rgb(path: &str, bytes: &[u8]) -> Result<Pixels> {
    let fail = |e: Error| Error(format!("{path}: {e}"));
    let (width, height, channels, data) = if path.ends_with(".ppm") {
        let p = decode_ppm(bytes).map_err(fail)?;
        (p.width, p.height, p.channels, p.data)
    } else {
        let png_fail = |e: png::DecodingError| Error(format!("{path}: not a PNG: {e}"));
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().map_err(png_fail)?;
        let size = reader
            .output_buffer_size()
            .ok_or_else(|| Error(format!("{path}: the PNG is too large")))?;
        let mut data = vec![0; size];
        let info = reader.next_frame(&mut data).map_err(png_fail)?;
        data.truncate(info.buffer_size());
        let channels = match info.color_type {
            png::ColorType::Grayscale => 1,
            png::ColorType::GrayscaleAlpha => 2,
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            png::ColorType::Indexed => {
                return Err(Error(format!("{path}: the PNG's palette was not expanded")));
            }
        };
        (info.width, info.height, channels, data)
    };
    let data = match channels {
        3 => data,
        _ => data
            .chunks_exact(channels)
            .flat_map(|p| {
                if channels < 3 {
                    [p[0], p[0], p[0]]
                } else {
                    [p[0], p[1], p[2]]
                }
            })
            .collect(),
    };
    Ok(Pixels {
        width,
        height,
        channels: 3,
        data,
    })
}

/// How a moved golden's two sides differ.
#[derive(Debug)]
pub enum Diff {
    /// Both sides have the same size: how many pixels differ, and a black
    /// picture of that size with each of them in [`CHANGED`].
    Pixels { count: u64, picture: Picture },
    /// The sides have different sizes, so no pixel lines up with another.
    Sizes {
        before: (u32, u32),
        after: (u32, u32),
    },
}

/// Compares the RGB pixels of a golden's two sides.
pub fn diff(before: &Pixels, after: &Pixels) -> Result<Diff> {
    if (before.width, before.height) != (after.width, after.height) {
        return Ok(Diff::Sizes {
            before: (before.width, before.height),
            after: (after.width, after.height),
        });
    }
    let mut count = 0;
    let mut data = vec![0; after.data.len()];
    let (before_rgb, _) = before.data.as_chunks::<3>();
    let (after_rgb, _) = after.data.as_chunks::<3>();
    let (out_rgb, _) = data.as_chunks_mut::<3>();
    for ((a, b), out) in before_rgb.iter().zip(after_rgb).zip(out_rgb) {
        if a != b {
            count += 1;
            *out = CHANGED;
        }
    }
    let pixels = Pixels {
        width: after.width,
        height: after.height,
        channels: 3,
        data,
    };
    let png = encode_png(&pixels)?;
    Ok(Diff::Pixels {
        count,
        picture: Picture {
            width: pixels.width,
            height: pixels.height,
            png,
        },
    })
}

/// One card of the sheet.
#[derive(Debug)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub path: String,
    pub group: String,
    pub change: Change,
    pub provisional: bool,
    /// The text under the card's heading.
    pub why: String,
    /// The picture at the base commit, for a moved golden.
    pub before: Option<Picture>,
    /// The picture at the head commit.
    pub after: Picture,
    /// How the two sides differ, for a moved golden.
    pub diff: Option<Diff>,
}

/// The whole sheet.
#[derive(Debug)]
pub struct Sheet {
    pub title: String,
    /// The full hashes of the two commits.
    pub base: String,
    pub head: String,
    /// The cards in the page's order.
    pub cards: Vec<Card>,
    /// The rows of tier 3's provisional list that name no golden at the
    /// head commit.
    pub missing: Vec<String>,
}

/// What `make picture-sheet` passes.
#[derive(Debug, Clone)]
pub struct Options {
    /// The checkout to read.
    pub root: PathBuf,
    pub base: String,
    pub head: String,
    /// A TSV of a golden's path and the text under its card.
    pub notes: Option<PathBuf>,
    pub title: String,
    /// The sources whose goldens the sheet shows, or every source when
    /// empty.
    pub only: Vec<Source>,
}

/// Gathers the sheet: the goldens, their pictures, the text under each and
/// whether each is provisional, in the page's order.
pub fn gather(options: &Options) -> Result<Sheet> {
    let git = Git::new(&options.root);
    let base = git.commit(&options.base)?;
    let head = git.commit(&options.head)?;
    let notes = match &options.notes {
        Some(file) => {
            let text = fs::read_to_string(file)
                .map_err(|e| Error(format!("cannot read {}: {e}", file.display())))?;
            read_notes(&text)?
        }
        None => BTreeMap::new(),
    };
    let list = |path| -> Result<BTreeSet<String>> {
        let bytes = git.blob_if_any(&head, path)?.unwrap_or_default();
        Ok(provisional_names(&String::from_utf8_lossy(&bytes)))
    };
    let tier3 = git
        .blob_if_any(&head, TIER3_PROVISIONAL)?
        .unwrap_or_default();
    let provisional = Provisional {
        tier2: list(TIER2_PROVISIONAL)?,
        specimens: list(SPECIMENS_PROVISIONAL)?,
        tier3: provisional_rows(&String::from_utf8_lossy(&tier3)),
    };
    let wanted = |path: &str| {
        options.only.is_empty() || Source::of(path).is_some_and(|s| options.only.contains(&s))
    };
    let mut goldens: Vec<Golden> = git
        .goldens(&base, &head)?
        .into_iter()
        .filter(|g| wanted(&g.path))
        .collect();
    // Tier 3's provisional goldens that did not move get a card too, and a
    // row that names no golden at the head commit is reported.
    let mut missing = Vec::new();
    if options.only.is_empty() || options.only.contains(&Source::Tier3) {
        let shown: BTreeSet<String> = goldens.iter().map(|g| g.path.clone()).collect();
        for name in provisional.tier3.keys() {
            let path = format!("{TIER3_GOLDENS}{name}.png");
            if shown.contains(&path) {
                continue;
            }
            if git.blob_if_any(&head, &path)?.is_some() {
                goldens.push(Golden {
                    change: Change::Listed,
                    path,
                });
            } else {
                missing.push(name.clone());
            }
        }
    }
    let mut names = BTreeMap::new();
    let mut cards = Vec::new();
    for golden in goldens {
        let id = card_id(&golden.path);
        if let Some(other) = names.insert(id.clone(), golden.path.clone()) {
            return Err(Error(format!(
                "{other} and {} would share the picture name {id}.png",
                golden.path
            )));
        }
        let reason = tier3_name(&golden.path)
            .and_then(|name| provisional.tier3.get(name))
            .filter(|why| !why.is_empty());
        let why = match (notes.get(&golden.path), reason) {
            (Some(text), _) | (None, Some(text)) => text.clone(),
            (None, None) => git.subject(&base, &head, &golden.path)?,
        };
        let after = git.blob(&head, &golden.path)?;
        let (before, diff) = match golden.change {
            Change::Moved => {
                let before = git.blob(&base, &golden.path)?;
                let diff = diff(
                    &decode_rgb(&golden.path, &before)?,
                    &decode_rgb(&golden.path, &after)?,
                )?;
                (Some(to_picture(&golden.path, before)?), Some(diff))
            }
            Change::Added | Change::Listed => (None, None),
        };
        let after = to_picture(&golden.path, after)?;
        cards.push(Card {
            name: card_name(&golden.path),
            group: group(&golden.path),
            provisional: provisional.holds(&golden.path),
            id,
            path: golden.path,
            change: golden.change,
            why,
            before,
            after,
            diff,
        });
    }
    let rank = |change| match change {
        Change::Added => 0,
        Change::Moved => 1,
        Change::Listed => 2,
    };
    cards.sort_by_cached_key(|c| (group_order(&c.path), rank(c.change), c.name.clone()));
    Ok(Sheet {
        title: options.title.clone(),
        base,
        head,
        cards,
        missing,
    })
}

/// The files that [`write`] wrote, by the path each is served at.
#[derive(Debug)]
pub struct Written {
    /// `as` and the absolute path, `index.html` first, then the pictures by
    /// name.
    pub files: Vec<(String, PathBuf)>,
}

/// Writes the sheet to `out`: `index.html`, the pictures under `img/`
/// (`before-ID.png`, `after-ID.png` and `diff-ID.png`), and
/// `files.json`, the list of `{"as": ..., "path": ...}` that the steering
/// session's publish step takes. The pictures of an earlier sheet in
/// `out/img/` are removed first, so the folder holds this sheet's alone.
pub fn write(sheet: &Sheet, out: &Path) -> Result<Written> {
    let io =
        |what: &Path, e: std::io::Error| Error(format!("cannot write {}: {e}", what.display()));
    let img = out.join("img");
    fs::create_dir_all(&img).map_err(|e| io(&img, e))?;
    let out = out.canonicalize().map_err(|e| io(out, e))?;
    let img = out.join("img");
    for entry in fs::read_dir(&img).map_err(|e| io(&img, e))? {
        let entry = entry.map_err(|e| io(&img, e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let ours = ["before-", "after-", "diff-"]
            .iter()
            .any(|p| name.starts_with(p));
        if ours && name.ends_with(".png") {
            fs::remove_file(entry.path()).map_err(|e| io(&entry.path(), e))?;
        }
    }
    let mut pictures = Vec::new();
    for card in &sheet.cards {
        if let Some(before) = &card.before {
            pictures.push((format!("img/before-{}.png", card.id), &before.png));
        }
        pictures.push((format!("img/after-{}.png", card.id), &card.after.png));
        if let Some(Diff::Pixels { picture, .. }) = &card.diff {
            pictures.push((format!("img/diff-{}.png", card.id), &picture.png));
        }
    }
    pictures.sort();
    let index = out.join("index.html");
    fs::write(&index, page(sheet)).map_err(|e| io(&index, e))?;
    let mut files = vec![("index.html".to_string(), index)];
    for (name, png) in pictures {
        let path = out.join(&name);
        fs::write(&path, png).map_err(|e| io(&path, e))?;
        files.push((name, path));
    }
    let mut json = String::from("[");
    for (n, (served, path)) in files.iter().enumerate() {
        if n > 0 {
            json.push_str(", ");
        }
        let _ = write!(
            json,
            "{{\"as\": {}, \"path\": {}}}",
            json_string(served),
            json_string(&path.to_string_lossy())
        );
    }
    json.push_str("]\n");
    let list = out.join("files.json");
    fs::write(&list, json).map_err(|e| io(&list, e))?;
    Ok(Written { files })
}

/// The sheet's page. The cards are written into the HTML, so the page shows
/// every picture and every radio before its script runs; the script only
/// restores and keeps the picks and builds the verdict text.
pub fn page(sheet: &Sheet) -> String {
    let short = |hash: &str| hash.chars().take(9).collect::<String>();
    let range = format!(
        "<code>{}</code> and <code>{}</code>",
        html(&short(&sheet.base)),
        html(&short(&sheet.head))
    );
    let mut cards = String::new();
    let mut list = String::from("[");
    let mut heading = None;
    let mut groups: Vec<(&str, usize)> = Vec::new();
    for (n, card) in sheet.cards.iter().enumerate() {
        if heading != Some(&card.group) {
            heading = Some(&card.group);
            groups.push((&card.group, 0));
            let _ = writeln!(
                cards,
                "<h2 id=\"{}\">{}</h2>",
                group_id(&card.group),
                html(&card.group)
            );
        }
        if let Some((_, count)) = groups.last_mut() {
            *count += 1;
        }
        cards.push_str(&card_html(card));
        cards.push('\n');
        if n > 0 {
            list.push(',');
        }
        let _ = write!(
            list,
            "{{\"id\":{},\"name\":{}}}",
            json_string(&card.id),
            json_string(&card.name)
        );
    }
    list.push(']');
    let mut contents = String::new();
    if groups.len() > 1 {
        contents.push_str("<nav class=\"toc\"><ul>");
        for (group, count) in &groups {
            let _ = write!(
                contents,
                "<li><a href=\"#{}\">{}</a> {count}</li>",
                group_id(group),
                html(group)
            );
        }
        contents.push_str("</ul></nav>");
    }
    if !sheet.missing.is_empty() {
        contents.push_str("<div class=\"miss\"><p>Tier 3's provisional list names these goldens, but the head commit has no such file:</p><ul>");
        for name in &sheet.missing {
            let _ = write!(contents, "<li><code>{}</code></li>", html(name));
        }
        contents.push_str("</ul></div>");
    }
    let key = json_string(&format!(
        "picture-sheet:{}..{}",
        short(&sheet.base),
        short(&sheet.head)
    ));
    fill(
        TEMPLATE,
        &[
            ("TITLE", html(&sheet.title)),
            ("RANGE", range),
            ("CONTENTS", contents),
            ("CARDS", cards),
            ("LIST", list),
            ("KEY", key),
        ],
    )
}

/// One card's HTML: its heading with its tags and, for a moved golden, how
/// many pixels differ; the text under it; its pictures, a moved golden's
/// changed pixels third; and its verdict radios and note box.
fn card_html(card: &Card) -> String {
    let id = html(&card.id);
    let name = html(&card.name);
    let figure = |which: &str, caption: &str, picture: &Picture| {
        format!(
            "<figure><figcaption>{caption}, {w}×{h} at 1:1</figcaption><div class=\"sc\"><img src=\"img/{which}-{id}.png\" width=\"{w}\" height=\"{h}\" alt=\"{name} {caption}\"></div></figure>",
            w = picture.width,
            h = picture.height,
        )
    };
    let mut tags = String::new();
    if card.change == Change::Added {
        tags.push_str("<span class=\"tag\">new</span>");
    }
    if card.provisional {
        tags.push_str("<span class=\"tag p\">provisional</span>");
    }
    match &card.diff {
        Some(Diff::Pixels { count, .. }) => {
            let _ = write!(tags, "<span class=\"px\">{count} px differ</span>");
        }
        Some(Diff::Sizes { before, after }) => {
            let _ = write!(
                tags,
                "<span class=\"px\">sizes differ: {}×{} before, {}×{} after</span>",
                before.0, before.1, after.0, after.1
            );
        }
        None if card.change == Change::Listed => {
            tags.push_str("<span class=\"px\">the same at both commits</span>");
        }
        None => {}
    }
    let mut pictures = match &card.before {
        Some(before) => figure("before", "Before", before) + &figure("after", "After", &card.after),
        None => figure("after", "Drawn", &card.after),
    };
    if let Some(Diff::Pixels { picture, .. }) = &card.diff {
        pictures.push_str(&figure("diff", "Changed pixels", picture));
    }
    format!(
        "<article class=\"c\" id=\"{id}\"><header><b title=\"{path}\">{name}</b>{tags}</header><p class=\"why\">{why}</p><div class=\"pair\">{pictures}</div>\n<div class=\"v\"><label><input type=\"radio\" name=\"{id}\" value=\"ok\"> Accepted</label><label><input type=\"radio\" name=\"{id}\" value=\"no\"> Not accepted</label><textarea data-n=\"{id}\" placeholder=\"What looks wrong (optional)\"></textarea></div></article>",
        path = html(&card.path),
        why = html(&card.why),
    )
}

/// A group heading's id, for the page's links: its letters and digits in
/// lower case, each run of anything else turned into one dash, after `g-`.
/// `Tier 3: 2d-1280x800` becomes `g-tier-3-2d-1280x800`.
fn group_id(group: &str) -> String {
    let mut id = String::from("g-");
    for c in group.chars() {
        if c.is_ascii_alphanumeric() {
            id.push(c.to_ascii_lowercase());
        } else if !id.ends_with('-') {
            id.push('-');
        }
    }
    id.trim_end_matches('-').to_string()
}

/// Replaces each `__NAME__` marker of `template` with its value, in one
/// pass, so that a value that holds a marker's text stays as it is.
fn fill(template: &str, values: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    'scan: while let Some(at) = rest.find("__") {
        for (name, value) in values {
            let marker = format!("__{name}__");
            if rest[at..].starts_with(&marker) {
                out.push_str(&rest[..at]);
                out.push_str(value);
                rest = &rest[at + marker.len()..];
                continue 'scan;
            }
        }
        out.push_str(&rest[..at + 2]);
        rest = &rest[at + 2..];
    }
    out.push_str(rest);
    out
}

/// Text made safe for HTML, in an element or a quoted attribute.
pub fn html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// A JSON string. `<` is written as `<`, so that no text can end the
/// page's script, and the two line separators that JavaScript once refused
/// in a string are written as escapes too.
pub fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            c if (c as u32) < 0x20 || c == '\u{2028}' || c == '\u{2029}' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
