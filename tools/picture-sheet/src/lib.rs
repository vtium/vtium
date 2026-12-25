//! The picture sheet, `make picture-sheet`: the page on which the
//! maintainer approves vtium's baselines. It shows every baseline that an
//! unapproved list names, and every baseline that moved or was added
//! between two commits, from every store that the head commit declares in
//! a file named `baseline-stores.conf` ([`vtium_unapproved::stores`]):
//! tier 1's state baselines and transcripts, tier 2's, vtium-render's, the
//! specimens' and tier 3's pictures, and the text screens and snapshots of
//! a TUI.
//!
//! Each baseline gets a card. A picture shows as it is, a PPM converted to
//! PNG. A text screen of a TUI is drawn by vtium itself in
//! unifont ([`screens`]), each screen of a snapshot in a panel of its own.
//! Tier 1's state baselines show as their text. A moved baseline shows its
//! picture at the base commit beside its picture at the head commit, then a
//! third picture of the pixels that changed, in red on black, and its
//! heading gives how many changed. A new one shows alone, and an unapproved
//! one that did not move shows its picture at the head commit under its
//! list's reason. The cards stand under a heading for each store's group,
//! and the page opens with links to them and with each list row that names
//! no baseline.
//!
//! Every picture shows at 1:1, one image pixel per screen pixel, and a wide
//! one scrolls sideways in its frame. Each card has Approved and Not
//! approved radios and a note box, each group a button that approves its
//! unmarked cards. The page's script turns the picks into text that the
//! maintainer pastes back into the session, and into the rows to take off
//! the unapproved lists, which `picture-sheet --apply` removes ([`apply`]).
//! A sheet can hold some sources alone, when the whole sheet is too large
//! to publish at once.
//!
//! The tool reads every baseline through git, at the commits it is given,
//! so the checkout's working tree does not matter for them. An unapproved
//! baseline of tier 2 is also held against today's drawing, which the last
//! `make tier2` wrote into the working tree ([`Today`]): an approval is
//! always of what vtium draws now, so a baseline that differs from today's
//! drawing stops the sheet, and a card with no drawing to hold it against
//! says so.
//!
//! References:
//! - ADR-1503 D10: only the maintainer approves a pixel baseline, by eye.
//! - ADR-1503 D11: baselines and unapproved baselines, in standard terms.
//! - ADR-1505: V3, the maintainer's verdict on the picture sheet.

pub mod apply;
pub mod layout;
pub mod rewording;
pub mod rules;
pub mod screens;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;

pub use vtium_unapproved::stores::{Kind, Source};
use vtium_unapproved::stores::{Store, Stores};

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

/// How a baseline came onto the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// It exists at both commits, with different bytes.
    Moved,
    /// It exists only at the head commit.
    Added,
    /// It is the same at both commits, and an unapproved list names it.
    Listed,
}

/// A baseline that moved, was added, or is listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Baseline {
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

    /// The stores that commit `rev` declares, not yet held to its tree.
    pub fn stores(&self, rev: &str) -> Result<Stores> {
        let text = utf8(self.run(&["ls-tree", "-r", "-z", "--name-only", rev])?)?;
        let files = text
            .split('\0')
            .filter(|p| !p.is_empty())
            .map(str::to_string);
        Stores::read(files.collect(), |file| {
            self.blob(rev, file)
                .and_then(utf8)
                .map_err(|e| vtium_unapproved::Error::new(format!("{file}: {e}")))
        })
        .map_err(|e| Error(format!("{rev}: {e}")))
    }

    /// The stores that commit `rev` declares, once each is there and each
    /// list is declared.
    pub fn checked_stores(&self, rev: &str) -> Result<Stores> {
        self.stores(rev)?
            .checked()
            .map_err(|e| Error(format!("the stores of commit {rev}:\n{e}")))
    }

    /// The subject of the last commit after `base`, up to `head`, that
    /// touched `path`.
    pub fn subject(&self, base: &str, head: &str, path: &str) -> Result<String> {
        let range = format!("{base}..{head}");
        let out = self.run(&["log", "-1", "--format=%s", &range, "--", path])?;
        Ok(String::from_utf8_lossy(&out).trim().to_string())
    }

    /// Every baseline of `stores` that moved or was added between `base`
    /// and `head`, in git's order. A deleted baseline has nothing to
    /// judge, so it is left out. Renames are not followed: a baseline under
    /// a new name is a new baseline.
    pub fn changed(&self, base: &str, head: &str, stores: &[&Store]) -> Result<Vec<Baseline>> {
        let mut args = vec![
            "diff",
            "--name-status",
            "--no-renames",
            "-z",
            base,
            head,
            "--",
        ];
        let roots = roots(stores);
        if roots.is_empty() {
            return Ok(Vec::new());
        }
        args.extend(roots);
        let text = utf8(self.run(&args)?)?;
        let mut fields = text.split('\0');
        let mut baselines = Vec::new();
        while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
            let change = match status {
                "M" | "T" => Change::Moved,
                "A" => Change::Added,
                _ => continue,
            };
            if in_stores(stores, path) {
                baselines.push(Baseline {
                    change,
                    path: path.to_string(),
                });
            }
        }
        Ok(baselines)
    }
}

/// The folders `stores` start from, each once.
fn roots<'a>(stores: &[&'a Store]) -> Vec<&'a str> {
    let set: BTreeSet<&str> = stores.iter().map(|s| s.root()).collect();
    set.into_iter().collect()
}

/// Whether one of `stores` holds `path`.
fn in_stores(stores: &[&Store], path: &str) -> bool {
    stores.iter().any(|s| s.holds(path))
}

fn utf8(bytes: Vec<u8>) -> Result<String> {
    String::from_utf8(bytes).map_err(|_| Error("git named a path that is not UTF-8".into()))
}

/// The folder that holds the crates.
const CRATES: &str = "crates/";

/// A baseline's path under its store's root, with the store's own words
/// taken out: a snapshot's `tests/snapshots/` and the walk's
/// `tests/scenarios/snapshots/`, which becomes `walk/`. A snapshot's path
/// starts from its crate's name.
fn rest(store: &Store, path: &str) -> String {
    let root = match store.source {
        Source::Snapshots => CRATES,
        _ => store.root(),
    };
    let rest = path.strip_prefix(root).unwrap_or(path);
    rest.replace("/tests/scenarios/snapshots/", "/walk/")
        .replace("/tests/snapshots/", "/")
}

/// `path` without the extension of its file.
fn without_extension(path: &str) -> &str {
    let file_at = path.rfind('/').map_or(0, |i| i + 1);
    match path[file_at..].rfind('.') {
        Some(dot) => &path[..file_at + dot],
        None => path,
    }
}

/// A card's id, which names its radios, keys its picks and names its
/// pictures: the baseline's path under its store's root without its
/// extension, its slashes turned into dashes, after the store's word:
/// `tier1-`, `tier2-`, `render-`, `tier3-` or `screens-`, and none for the
/// specimens and the snapshots, whose path starts with their profile or
/// their crate. `tools/tier2/baselines/ascii.ppm` becomes `tier2-ascii`,
/// `tools/tier3/baselines/2d-1280x800/sgr.png` becomes
/// `tier3-2d-1280x800-sgr`, `docs/specimens/640x480/screen-1.png` becomes
/// `640x480-screen-1`, and
/// `crates/app-tab-looks/tests/snapshots/looks-card.txt` becomes
/// `app-tab-looks-looks-card`.
pub fn card_id(stores: &Stores, path: &str) -> String {
    let Some(store) = stores.store_of(path) else {
        return without_extension(path).replace('/', "-");
    };
    let word = match store.source {
        Source::Tier1 => "tier1-",
        Source::Tier2 => "tier2-",
        Source::Render => "render-",
        Source::Tier3 => "tier3-",
        Source::Screens => "screens-",
        Source::Specimens | Source::Snapshots => "",
    };
    format!(
        "{word}{}",
        without_extension(&rest(store, path)).replace('/', "-")
    )
}

/// The name a card shows and the verdict text uses: the name its list's
/// row gives it, as `VARIANT/SCREEN` for tier 3 and the case's name for
/// tier 2; the path under the root without its extension for tier 1 and
/// the snapshots, as `app-tab-looks/looks-card`; and the card's
/// id for a specimen.
pub fn card_name(stores: &Stores, path: &str) -> String {
    let Some(store) = stores.store_of(path) else {
        return card_id(stores, path);
    };
    match store.source {
        Source::Tier2 | Source::Render | Source::Tier3 | Source::Screens => store.key_of(path),
        Source::Tier1 | Source::Snapshots => without_extension(&rest(store, path)).to_string(),
        Source::Specimens => card_id(stores, path),
    }
}

/// A tier 3 baseline's variant, or a specimen's profile: the folder under
/// its store's root, such as `2d-1280x800`, `640x480` or
/// `simulated/320x240-gray4`.
fn folder<'a>(stores: &Stores, path: &'a str) -> &'a str {
    let store = stores.store_of(path);
    let rest = store.map_or(path, |s| path.strip_prefix(s.root()).unwrap_or(path));
    rest.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// The heading a card stands under: `Tier 1`, `Tier 1: scenarios` or
/// `Tier 1: test cases`, `Tier 2` or `Tier 2: test cases, ` and the test
/// configuration, `vtium-render's pictures`, `Specimens: ` and the
/// profile with its slashes turned into dashes, `Tier 3: ` and the
/// variant, or a crate's screens, as `app's screens`, its snapshots, or the
/// snapshots of its walk, as `app's walk`. The test cases' baselines are those of
/// the test repository's stores, under `tools/testcases/`.
pub fn group(stores: &Stores, path: &str) -> String {
    let Some(store) = stores.store_of(path) else {
        return String::new();
    };
    let test_cases = store.root().starts_with("tools/testcases/");
    let krate = || {
        let below = path.strip_prefix(CRATES).unwrap_or(path);
        below.split('/').next().unwrap_or("").to_string()
    };
    match store.source {
        Source::Tier1 if test_cases => "Tier 1: test cases".to_string(),
        Source::Tier1 if path.ends_with(".transcript") => "Tier 1: scenarios".to_string(),
        Source::Tier1 => "Tier 1".to_string(),
        Source::Tier2 if test_cases => {
            let config = rest(store, path);
            let config = config.split('/').next().unwrap_or("");
            format!("Tier 2: test cases, {config}")
        }
        Source::Tier2 => "Tier 2".to_string(),
        Source::Render => "vtium-render's pictures".to_string(),
        Source::Specimens => match folder(stores, path) {
            "" => "Specimens".to_string(),
            dir => format!("Specimens: {}", dir.replace('/', "-")),
        },
        Source::Tier3 => format!("Tier 3: {}", folder(stores, path)),
        Source::Screens => format!("{}'s screens", krate()),
        Source::Snapshots => {
            let krate = krate();
            if path.contains("/tests/scenarios/snapshots/") {
                format!("{krate}'s walk")
            } else {
                format!("{krate}'s snapshots")
            }
        }
    }
}

/// Where a group sorts: by source, as [`Source`] orders them; the
/// specimens' profiles by their screen's size, smallest first, the
/// simulated displays after the real ones; and then by name.
fn group_order(stores: &Stores, path: &str) -> (Option<Source>, u8, u64, String) {
    let source = stores.store_of(path).map(|s| s.source);
    if source != Some(Source::Specimens) {
        return (source, 0, 0, group(stores, path));
    }
    let dir = folder(stores, path);
    let simulated = u8::from(dir.starts_with("simulated/"));
    let last = dir.rsplit('/').next().unwrap_or(dir);
    let area = screen_size(last).map_or(u64::MAX, |(w, h)| u64::from(w) * u64::from(h));
    (source, simulated, area, dir.to_string())
}

/// The `WxH` at the start of a profile's name, as in `320x240-gray4`.
fn screen_size(name: &str) -> Option<(u32, u32)> {
    let (w, rest) = name.split_once('x')?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    Some((w.parse().ok()?, rest[..digits].parse().ok()?))
}

/// The rows of the unapproved list `list`, whose text is `tsv`: each
/// row's name and why. A list that vtium-unapproved refuses is an error.
pub fn list_rows(list: &str, tsv: &str) -> Result<BTreeMap<String, String>> {
    let rows = vtium_unapproved::List::parse(list, tsv).map_err(|e| Error(e.to_string()))?;
    Ok(rows
        .rows()
        .iter()
        .map(|r| (r.key.clone(), r.reason.clone()))
        .collect())
}

/// A row of an unapproved list that names a baseline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The list's path from the checkout's root.
    pub list: String,
    /// The row's first field.
    pub name: String,
    pub why: String,
}

/// The unapproved lists at the head commit, by path.
#[derive(Debug, Default)]
pub struct Unapproved {
    pub lists: BTreeMap<String, BTreeMap<String, String>>,
}

impl Unapproved {
    /// The row that names the baseline at `path`, if its list has one.
    pub fn row(&self, stores: &Stores, path: &str) -> Option<Row> {
        let store = stores.store_of(path)?;
        let list = store.list.clone();
        let name = store.key_of(path);
        let why = self.lists.get(&list)?.get(&name)?.clone();
        Some(Row { list, name, why })
    }
}

/// The text under each card, from a notes file: a TSV of a baseline's path,
/// a tab and the text. Blank lines and lines that start with `#` are left
/// out.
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

/// A baseline's bytes as a picture for the sheet: a PPM converted to PNG, a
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

/// A baseline's pixels as 8-bit RGB, to compare its two sides: a PPM's or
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

/// How a moved baseline's two sides differ.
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

/// Compares the RGB pixels of a baseline's two sides.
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

/// What a panel shows on one side: a picture, or text as it is.
#[derive(Debug)]
pub enum View {
    Picture(Picture),
    Text(String),
}

impl View {
    /// The picture, when the view is one.
    pub fn picture(&self) -> Option<&Picture> {
        match self {
            View::Picture(p) => Some(p),
            View::Text(_) => None,
        }
    }
}

/// One panel of a card: a picture, a text, or one screen of a snapshot,
/// with its two sides and their difference for a moved baseline.
#[derive(Debug)]
pub struct Panel {
    /// The screen's caption in a snapshot of several screens, or empty.
    pub caption: String,
    /// The view at the base commit, for a moved baseline.
    pub before: Option<View>,
    /// The view at the head commit.
    pub after: View,
    /// How the two pictures differ, for a moved picture.
    pub diff: Option<Diff>,
}

/// How an unapproved baseline stands against today's drawing, which tier 2's
/// last run wrote under `tools/tier2/out/` ([`Store::today`]). A baseline
/// that differs never reaches a card: [`gather`] refuses it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Today {
    /// The baseline is not unapproved, or its store has no drawing of
    /// today's to hold it against.
    Unchecked,
    /// Today's drawing matches the baseline, within the baseline's sidecar.
    Same,
    /// Tier 2 has not drawn it: the file that should hold today's drawing.
    Missing(String),
}

/// One card of the sheet.
#[derive(Debug)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub path: String,
    pub group: String,
    pub change: Change,
    /// The unapproved list's row that names the baseline, while one does.
    pub unapproved: Option<Row>,
    /// How the baseline stands against what vtium draws today.
    pub today: Today,
    /// The text under the card's heading.
    pub why: String,
    pub panels: Vec<Panel>,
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
    /// The rows of the unapproved lists that name no baseline at the head
    /// commit, as `LIST: NAME`.
    pub missing: Vec<String>,
    /// The stores that the base commit declares and the head commit does
    /// not, each by its list with how many baselines went with it.
    pub left: Vec<String>,
}

/// What `make picture-sheet` passes.
#[derive(Debug, Clone)]
pub struct Options {
    /// The checkout to read.
    pub root: PathBuf,
    pub base: String,
    pub head: String,
    /// A TSV of a baseline's path and the text under its card.
    pub notes: Option<PathBuf>,
    pub title: String,
    /// The sources whose baselines the sheet shows, or every source when
    /// empty.
    pub only: Vec<Source>,
    /// Leave out the baselines that an unapproved list names and that did
    /// not move or change between the two commits.
    pub changed: bool,
}

/// Gathers the sheet: the baselines, their pictures, the text under each
/// and the row that lists each unapproved one, in the page's order.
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
    let all = git.checked_stores(&head)?;
    let shows = |s: &Store| options.only.is_empty() || options.only.contains(&s.source);
    let stores: Vec<&Store> = all.stores.iter().filter(|s| shows(s)).collect();
    let files: Vec<&String> = all
        .files()
        .iter()
        .filter(|f| in_stores(&stores, f))
        .collect();
    let before = git.stores(&base)?;
    let left = before
        .left(&all)
        .into_iter()
        .filter(|(s, _)| shows(s))
        .map(|(s, held)| format!("{}: {held} baselines", s.list))
        .collect();
    let mut unapproved = Unapproved::default();
    for store in &stores {
        let text = git.blob(&head, &store.list)?;
        let rows = list_rows(&store.list, &String::from_utf8_lossy(&text))?;
        unapproved.lists.insert(store.list.clone(), rows);
    }
    let mut baselines = git.changed(&base, &head, &stores)?;
    let shown: BTreeSet<String> = baselines.iter().map(|b| b.path.clone()).collect();
    let mut named = BTreeSet::new();
    for file in files {
        if let Some(row) = unapproved.row(&all, file) {
            named.insert((row.list, row.name));
            if !shown.contains(file) && !options.changed {
                baselines.push(Baseline {
                    change: Change::Listed,
                    path: file.clone(),
                });
            }
        }
    }
    let mut missing = Vec::new();
    for (list, rows) in &unapproved.lists {
        for name in rows.keys() {
            if !named.contains(&(list.clone(), name.clone())) {
                missing.push(format!("{list}: {name}"));
            }
        }
    }
    let mut ids = BTreeMap::new();
    let mut cards = Vec::new();
    let mut stale = Vec::new();
    for baseline in baselines {
        let id = card_id(&all, &baseline.path);
        if let Some(other) = ids.insert(id.clone(), baseline.path.clone()) {
            return Err(Error(format!(
                "{other} and {} would share the card id {id}",
                baseline.path
            )));
        }
        let row = unapproved.row(&all, &baseline.path);
        let store = all.store_of(&baseline.path);
        let reason = row.as_ref().map(|r| &r.why).filter(|why| !why.is_empty());
        let why = match (notes.get(&baseline.path), reason) {
            (Some(text), _) | (None, Some(text)) => text.clone(),
            (None, None) => git.subject(&base, &head, &baseline.path)?,
        };
        let after = git.blob(&head, &baseline.path)?;
        let before = match baseline.change {
            Change::Moved => Some(git.blob(&base, &baseline.path)?),
            Change::Added | Change::Listed => None,
        };
        let today = match &row {
            Some(_) => {
                held_against_today(&git, &head, &options.root, store, &baseline.path, &after)?
            }
            None => HeldAgainst::Unchecked,
        };
        let today = match today {
            HeldAgainst::Unchecked => Today::Unchecked,
            HeldAgainst::Same => Today::Same,
            HeldAgainst::Missing(file) => Today::Missing(file),
            HeldAgainst::Differs(command) => {
                stale.push(command);
                continue;
            }
        };
        let kind = store.map_or(Kind::Image, |s| s.kind);
        let panels = panels(&id, kind, &baseline.path, before, after)?;
        cards.push(Card {
            today,
            name: card_name(&all, &baseline.path),
            group: group(&all, &baseline.path),
            unapproved: row,
            id,
            path: baseline.path,
            change: baseline.change,
            why,
            panels,
        });
    }
    if !stale.is_empty() {
        return Err(Error(format!(
            "an unapproved baseline differs from what tier 2 draws today, and an approval must be of what vtium draws now; redraw each one, then build the sheet again:\n{}",
            stale.join("\n")
        )));
    }
    let rank = |change| match change {
        Change::Added => 0,
        Change::Moved => 1,
        Change::Listed => 2,
    };
    cards.sort_by_cached_key(|c| (group_order(&all, &c.path), rank(c.change), c.name.clone()));
    Ok(Sheet {
        title: options.title.clone(),
        base,
        head,
        cards,
        missing,
        left,
    })
}

/// What holding one unapproved baseline against today's drawing found.
enum HeldAgainst {
    Unchecked,
    Same,
    Missing(String),
    /// The line that names the baseline, today's drawing and the command
    /// that redraws it.
    Differs(String),
}

/// Holds the baseline at `path`, whose bytes at the head commit are
/// `stored`, against the drawing that tier 2's last run wrote for it into
/// `root`'s working tree. The judgement is tier 2's: exact, or within the
/// sidecar `NAME.tol` beside the baseline at the head commit, and a
/// difference of size fails.
fn held_against_today(
    git: &Git,
    head: &str,
    root: &Path,
    store: Option<&Store>,
    path: &str,
    stored: &[u8],
) -> Result<HeldAgainst> {
    let Some((store, folder)) = store.and_then(|s| Some((s, s.today.as_ref()?))) else {
        return Ok(HeldAgainst::Unchecked);
    };
    let file = format!("{folder}{}.ppm", store.key_of(path));
    let Ok(drawn) = fs::read(root.join(&file)) else {
        return Ok(HeldAgainst::Missing(file));
    };
    let image = |bytes: &[u8]| -> Result<vtium_tier2::ppm::Image> {
        let pixels = decode_rgb(path, bytes)?;
        vtium_tier2::ppm::Image::new(pixels.width, pixels.height, pixels.data)
            .ok_or_else(|| Error(format!("{path}: the picture holds too few bytes")))
    };
    let sidecar = format!("{}.tol", without_extension(path));
    let tolerance = match git.blob_if_any(head, &sidecar)? {
        Some(bytes) => {
            vtium_tier2::tol::Tolerance::parse(&utf8(bytes)?, &sidecar).map_err(Error)?
        }
        None => vtium_tier2::tol::Tolerance::default(),
    };
    let found = vtium_tier2::compare::compare(&image(stored)?, &image(&drawn)?, &tolerance)
        .map_err(|e| Error(format!("{path}: {e}")))?;
    if found.verdict == vtium_tier2::compare::Verdict::Fail {
        return Ok(HeldAgainst::Differs(format!(
            "  {path}: {} pixels differ from {file}; redraw it with `cp {file} {path}`",
            found.pixels
        )));
    }
    Ok(HeldAgainst::Same)
}

/// A baseline's panels from its bytes at the head commit and, when it
/// moved, at the base commit: one picture, one text, or one drawn picture
/// for each screen of a text screen's file, as its store's `kind` says.
fn panels(
    id: &str,
    kind: Kind,
    path: &str,
    before: Option<Vec<u8>>,
    after: Vec<u8>,
) -> Result<Vec<Panel>> {
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    match kind {
        Kind::Image => {
            let diff = match &before {
                Some(before) => Some(diff(
                    &decode_rgb(path, before)?,
                    &decode_rgb(path, &after)?,
                )?),
                None => None,
            };
            Ok(vec![Panel {
                caption: String::new(),
                before: before
                    .map(|b| to_picture(path, b).map(View::Picture))
                    .transpose()?,
                after: View::Picture(to_picture(path, after)?),
                diff,
            }])
        }
        Kind::Text => Ok(vec![Panel {
            caption: String::new(),
            before: before.map(|b| View::Text(text(&b))),
            after: View::Text(text(&after)),
            diff: None,
        }]),
        Kind::Screen => {
            let fail = |e: String| Error(format!("{path}: {e}"));
            let draw = |n: usize, s: &screens::TextScreen| -> Result<(View, Option<Pixels>)> {
                match screens::picture(&format!("{id}-{n}"), s).map_err(fail)? {
                    Some(pixels) => {
                        let png = encode_png(&pixels)?;
                        let picture = Picture {
                            width: pixels.width,
                            height: pixels.height,
                            png,
                        };
                        Ok((View::Picture(picture), Some(pixels)))
                    }
                    None => Ok((View::Text(String::new()), None)),
                }
            };
            let after = screens::parse(path, &text(&after));
            let before = before.map(|b| screens::parse(path, &text(&b)));
            let pair = before.as_ref().filter(|b| b.len() == after.len());
            let mut panels = Vec::new();
            for (n, screen) in after.iter().enumerate() {
                let (view, pixels) = draw(n, screen)?;
                let (before_view, diff) = match pair.and_then(|b| b.get(n)) {
                    Some(old) if old == screen => (None, None),
                    Some(old) => {
                        let (old_view, old_pixels) = draw(n, old)?;
                        let diff = match (old_pixels, &pixels) {
                            (Some(a), Some(b)) => Some(diff(&a, b)?),
                            _ => None,
                        };
                        (Some(old_view), diff)
                    }
                    None => (None, None),
                };
                panels.push(Panel {
                    caption: screen.caption.clone(),
                    before: before_view,
                    after: view,
                    diff,
                });
            }
            if panels.is_empty() {
                panels.push(Panel {
                    caption: String::new(),
                    before: None,
                    after: View::Text(String::new()),
                    diff: None,
                });
            }
            Ok(panels)
        }
    }
}

/// The files that [`write`] wrote, by the path each is served at.
#[derive(Debug)]
pub struct Written {
    /// `as` and the absolute path, `index.html` first, then the pictures by
    /// name.
    pub files: Vec<(String, PathBuf)>,
}

/// Where a panel's picture is served: `img/WHICH-ID.png` for a card's
/// first panel, and `img/N/WHICH-ID.png` for its panel N after it, where
/// WHICH is `before`, `after` or `diff`.
pub fn picture_path(which: &str, id: &str, panel: usize) -> String {
    if panel == 0 {
        format!("img/{which}-{id}.png")
    } else {
        format!("img/{panel}/{which}-{id}.png")
    }
}

/// Writes the sheet to `out`: `index.html`, the pictures under `img/`
/// ([`picture_path`]), and `files.json`, the list of `{"as": ..., "path":
/// ...}` that the steering session's publish step takes. The folder `img/`
/// is the sheet's own: an earlier sheet's is removed first, so the folder
/// holds this sheet's pictures alone.
pub fn write(sheet: &Sheet, out: &Path) -> Result<Written> {
    let io =
        |what: &Path, e: std::io::Error| Error(format!("cannot write {}: {e}", what.display()));
    fs::create_dir_all(out).map_err(|e| io(out, e))?;
    let out = out.canonicalize().map_err(|e| io(out, e))?;
    let img = out.join("img");
    if img.exists() {
        fs::remove_dir_all(&img).map_err(|e| io(&img, e))?;
    }
    let mut pictures = Vec::new();
    for card in &sheet.cards {
        for (n, panel) in card.panels.iter().enumerate() {
            let diff = match &panel.diff {
                Some(Diff::Pixels { picture, .. }) => Some(picture),
                _ => None,
            };
            let views = [
                ("before", panel.before.as_ref().and_then(View::picture)),
                ("after", panel.after.picture()),
                ("diff", diff),
            ];
            for (which, picture) in views {
                if let Some(p) = picture {
                    pictures.push((picture_path(which, &card.id, n), &p.png));
                }
            }
        }
    }
    pictures.sort();
    let index = out.join("index.html");
    fs::write(&index, page(sheet)).map_err(|e| io(&index, e))?;
    let mut files = vec![("index.html".to_string(), index)];
    for (name, png) in pictures {
        let path = out.join(&name);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
        }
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
/// restores and keeps the picks and builds the verdict text and the rows to
/// take off the lists.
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
        let gid = group_id(&card.group);
        if heading != Some(&card.group) {
            heading = Some(&card.group);
            groups.push((&card.group, 0));
            let _ = writeln!(
                cards,
                "<h2 id=\"{gid}\">{} <button type=\"button\" class=\"g grp\" data-g=\"{gid}\">Approve the group's unmarked cards</button></h2>",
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
        let (row_list, row_name) = card
            .unapproved
            .as_ref()
            .map_or(("", ""), |r| (r.list.as_str(), r.name.as_str()));
        let _ = write!(
            list,
            "{{\"id\":{},\"name\":{},\"g\":{},\"list\":{},\"row\":{}}}",
            json_string(&card.id),
            json_string(&card.name),
            json_string(&gid),
            json_string(row_list),
            json_string(row_name)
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
        contents.push_str("<div class=\"miss\"><p>These rows of the unapproved lists name no baseline at the head commit:</p><ul>");
        for name in &sheet.missing {
            let _ = write!(contents, "<li><code>{}</code></li>", html(name));
        }
        contents.push_str("</ul></div>");
    }
    if !sheet.left.is_empty() {
        contents.push_str("<div class=\"miss\"><p>These stores were there at the first commit and are gone at the second, with their baselines:</p><ul>");
        for store in &sheet.left {
            let _ = write!(contents, "<li><code>{}</code></li>", html(store));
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

/// One card's HTML: its heading with its tags and, for a moved picture,
/// how many pixels differ; the text under it; its panels, each with its
/// caption, its views and a moved picture's changed pixels; and its
/// verdict radios and note box.
fn card_html(card: &Card) -> String {
    let id = html(&card.id);
    let name = html(&card.name);
    let mut tags = String::new();
    if card.change == Change::Added {
        tags.push_str("<span class=\"tag\">new</span>");
    }
    if card.unapproved.is_some() {
        tags.push_str("<span class=\"tag p\">unapproved</span>");
    }
    let mut count = None;
    let mut sizes = Vec::new();
    for panel in &card.panels {
        match &panel.diff {
            Some(Diff::Pixels { count: c, .. }) => *count.get_or_insert(0) += c,
            Some(Diff::Sizes { before, after }) => sizes.push(format!(
                "{}×{} before, {}×{} after",
                before.0, before.1, after.0, after.1
            )),
            None => {}
        }
    }
    if let Some(count) = count {
        let _ = write!(tags, "<span class=\"px\">{count} px differ</span>");
    }
    if !sizes.is_empty() {
        let _ = write!(
            tags,
            "<span class=\"px\">sizes differ: {}</span>",
            sizes.join("; ")
        );
    }
    if card.change == Change::Listed {
        tags.push_str("<span class=\"px\">the same at both commits</span>");
    }
    match &card.today {
        Today::Unchecked => {}
        Today::Same => tags.push_str("<span class=\"px\">the same as today's drawing</span>"),
        Today::Missing(file) => {
            let _ = write!(
                tags,
                "<span class=\"px\">not held against today's drawing: tier 2 has not drawn {}, so run make tier2</span>",
                html(file)
            );
        }
    }
    let mut panels = String::new();
    for (n, panel) in card.panels.iter().enumerate() {
        let picture = |which: &str, caption: &str, picture: &Picture| {
            format!(
                "<figure><figcaption>{caption}, {w}×{h} at 1:1</figcaption><div class=\"sc\"><img src=\"{src}\" width=\"{w}\" height=\"{h}\" alt=\"{name} {caption}\"></div></figure>",
                src = picture_path(which, &card.id, n),
                w = picture.width,
                h = picture.height,
            )
        };
        let figure = |which: &str, caption: &str, view: &View| match view {
            View::Picture(p) => picture(which, caption, p),
            View::Text(text) if text.is_empty() => String::new(),
            View::Text(text) => format!(
                "<figure><figcaption>{caption}, as text</figcaption><div class=\"sc tx\"><pre>{}</pre></div></figure>",
                html(text)
            ),
        };
        let mut views = match &panel.before {
            Some(before) => {
                figure("before", "Before", before) + &figure("after", "After", &panel.after)
            }
            None => figure("after", "Drawn", &panel.after),
        };
        if let Some(Diff::Pixels {
            picture: changed, ..
        }) = &panel.diff
        {
            views.push_str(&picture("diff", "Changed pixels", changed));
        }
        if !panel.caption.is_empty() {
            let _ = write!(panels, "<p class=\"cap\">{}</p>", html(&panel.caption));
        }
        let _ = write!(panels, "<div class=\"pair\">{views}</div>");
    }
    format!(
        "<article class=\"c\" id=\"{id}\"><header><b title=\"{path}\">{name}</b>{tags}</header><p class=\"why\">{why}</p>{panels}\n<div class=\"v\"><label><input type=\"radio\" name=\"{id}\" value=\"ok\"> Approved</label><label><input type=\"radio\" name=\"{id}\" value=\"no\"> Not approved</label><textarea data-n=\"{id}\" placeholder=\"What looks wrong (optional)\"></textarea></div></article>",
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
