//! Frits, the font set files `/etc/vtium/fonts/<name>.vtfrit`, in
//! vtium.conf's line syntax: one `key=value` a line, blanks around the key
//! and the value dropped, `#` to the line's end a comment.
//!
//! A key vtium does not know changes one setting at most, so the reader
//! reports it as a warning naming the file and the line, ignores it, and
//! reads the rest of the set. So does a known key that stands where it
//! cannot apply, such as `render=` under a bitmap source, whatever its
//! value, even an empty one. A malformed line, or a value that a key
//! cannot take where it applies, refuses the whole frit, naming the file
//! and the line, because the helper runs unattended and a half-read frit
//! draws the wrong glyphs.
//!
//! A layer file is read first by vtium-font's layer reader. That reader
//! leaves blank each line a layer cannot hold, such as `cell=` or a key
//! vtium does not know, and notes it. [`Frit::load_in`] reports each note
//! with the layer's file and line, and the layer's other lines join the
//! set. vtium-font's `scope` module decides which source a key describes
//! and which sources take `strike=` and `script-source=`, for this reader
//! and for the console's readers of a frit's text alike.
//!
//! References:
//! - ADR-1200 D1: the frit's keys, and the refusal of the whole frit.
//! - ADR-1510 D2: an unknown or misplaced key is ignored alone, whatever
//!   its value.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::words;
use vtium_font::set::layer;
use vtium_font::spacing::Fit;
use vtium_font::sprite::Range;
use vtium_font::{Cell, Style};

mod layers;
mod needs;
mod parse;

pub use layers::{ignored_warning, layer_file, layer_why, read_layer};
pub use parse::KEYS;

/// The most bytes a frit holds, and with its layers in place.
pub const FRIT_BYTES_MAX: usize = layer::SET_BYTES_MAX;
/// The most bytes one line holds.
pub const FRIT_LINE_MAX: usize = layer::LINE_MAX;
/// The most sources a frit names, its layers' sources included.
pub const FRIT_SOURCES_MAX: usize = layer::SET_SOURCES_MAX;
/// The smallest and largest side of the cell `cell=` states, in pixels,
/// from the key table, whose look's `cell` takes the same bounds.
pub use vtium_settings::keys::{FRIT_CELL_MAX, FRIT_CELL_MIN};
/// The smallest and largest size `size=` names, in points, from the key
/// table, which the console reads it within too.
pub use vtium_settings::keys::{FRIT_SIZE_MAX, FRIT_SIZE_MIN};
/// The heights `cp-size=` picks among a CPI font's, as `setfont`'s `-8`,
/// `-14` and `-16` do.
pub const CP_SIZES: [u32; 3] = [8, 14, 16];

/// Set names a frit may not take: the built-in font's, which `font-name`
/// and OSC 50 name it by.
///
/// References:
/// - ADR-1204 D1: the built-in font and its name.
pub const RESERVED: [&str; 1] = [vtium_font::set::own::SET_NAME];

/// The names a `builtin:` source takes: the built-in font's own, which
/// draws the strike that fits the cell, then `unifont` and `unscii-8`,
/// which frits wrote before GNU Unifont and Unscii-8 left the binary and
/// which now draw the built-in font's 8×16 and 8×8 strikes
/// ([`crate::font::Font::from_builtin`],
/// [`crate::font::Font::builtin_strikes`]).
///
/// References:
/// - ADR-1204 D1: the built-in font is the only font compiled in.
pub const BUILTIN_SOURCES: [&str; 3] = [vtium_font::set::own::SET_NAME, "unifont", "unscii-8"];

/// Why a frit was refused: its file, the line from 1 (0 for the whole
/// file) and the reason.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FritError {
    pub file: PathBuf,
    pub line: usize,
    pub why: String,
}

impl fmt::Display for FritError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            write!(f, "{}: {}", self.file.display(), self.why)
        } else {
            write!(f, "{}:{}: {}", self.file.display(), self.line, self.why)
        }
    }
}

impl std::error::Error for FritError {}

/// Where a source's glyphs come from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Origin {
    /// A kbd console font by name, found as `setfont` finds it.
    Kbd(String),
    /// A font by family, matched on the machine that draws it, as
    /// fontconfig matches a family: case and blanks ignored.
    Font(String),
    /// A bitmap font file by its absolute path.
    File(PathBuf),
    /// A BDF font file by its absolute path, read by vtium-config's own
    /// reader (ADR-1200 D14).
    Bdf(PathBuf),
    /// A font in the `.hex` format of GNU Unifont's tools, uncompressed,
    /// by its absolute path, read by vtium-config's own reader
    /// ([`crate::hex`]).
    ///
    /// References:
    /// - ADR-1204 D5: the `hex:` source kind.
    Hex(PathBuf),
    /// An outline font file, TrueType or OpenType or a collection of
    /// them, by its absolute path.
    Outline(PathBuf),
    /// `FONT=` and `FONT_UNIMAP=` from vconsole.conf and the kernel's
    /// command line.
    Vconsole,
    /// The font the kernel holds for a VT.
    Console(u16),
    /// A built-in font: `unifont` or `unscii-8`.
    Builtin(String),
}

/// A range of codepoints a source is limited to, both ends included.
pub type Cover = (u32, u32);

/// One `source=` line and the keys that follow it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Source {
    /// The value as the frit spelled it.
    pub spelling: String,
    pub origin: Origin,
    /// `unimap=`: a kbd unimap name or an absolute path.
    pub unimap: Option<String>,
    /// `cover=`: the union of its lines' ranges, sorted and merged; empty
    /// for every glyph the source holds.
    pub cover: Vec<Cover>,
    /// `cp-size=`: the height of the CPI font's three to take.
    pub cp_size: Option<u32>,
    /// `script-source=`: smaller sizes of a bitmap source's font, from
    /// which its superscript and subscript glyphs may come (ADR-1202 D3,
    /// D12), in the frit's order.
    pub script_sources: Vec<ScriptSource>,
    /// `strike=`: bitmap files of the source's design at the heights they
    /// were drawn for, in the frit's order. Under an outline source, a
    /// cell up to the tallest strike's height draws the largest strike
    /// that fits it, and the outline draws above that height and every
    /// character the strike lacks. Under a bitmap source, the source and
    /// its strikes are one font at several heights, and each cell draws
    /// the tallest of them that fits it.
    ///
    /// References:
    /// - ADR-1204 D2: the `strike=` key under an outline source and under
    ///   a bitmap source.
    pub strikes: Vec<ScriptSource>,
    /// `style=`: the style the source draws, regular unless the frit names
    /// another (ADR-1200 D1, D21).
    pub style: Style,
    /// `fit=`: how each of the source's sets uses a row made taller by
    /// line spacing (ADR-1302 D13), in the frit's order.
    pub fits: Vec<SetFit>,
    /// The `source=` line, from 1.
    pub line: usize,
    /// The layer the source comes from, by its name; `None` for the frit's
    /// own source. A layer's source never sets the frit's cell and is
    /// never its text font.
    pub layer: Option<String>,
    /// What the set states about the font the source needs: `version=`,
    /// `check=`, `sha256=` and `url=` ([`Needs`]).
    pub needs: Needs,
}

/// What a set states about the font one of its sources needs, from the
/// four keys that may follow the `source=` line. The glyph helper matches
/// the font it finds against them, and vtium-config names the font with
/// them when the font is missing or differs.
///
/// References:
/// - ADR-1204 D7: the four keys and what vtium does with each.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Needs {
    /// `version=`: the lowest version of the font that the set was written
    /// against. A font of a lower version still draws, and vtium-config
    /// reports it.
    pub version: Option<Version>,
    /// `check=`: characters that the right font holds, the union of its
    /// lines' ranges, sorted and merged. A font that lacks any of them is
    /// a different font of a similar name, such as the plain font in place
    /// of its Nerd Fonts build, and counts as missing.
    pub check: Vec<Cover>,
    /// `sha256=`: the SHA-256 of the file a path source names, as 64
    /// lowercase hexadecimal digits. A file with another hash still draws,
    /// and vtium-config reports it.
    pub sha256: Option<String>,
    /// `url=`: the font's upstream page, which vtium-config names beside
    /// the font.
    pub url: Option<String>,
}

impl Needs {
    /// Whether the set states nothing about the font.
    pub fn is_empty(&self) -> bool {
        self == &Needs::default()
    }
}

/// A font's version as numbers separated by dots, such as `2.304` or
/// `17.0.03`, compared number by number, so `2.10` is later than `2.9`. A
/// missing number counts as 0, so `3.4` and `3.4.0` are the same version.
#[derive(Clone, Debug)]
pub struct Version {
    /// The version as it was written.
    pub spelling: String,
    numbers: Vec<u32>,
}

/// The most numbers a version holds.
pub const VERSION_NUMBERS_MAX: usize = 8;

impl Version {
    /// The version a `version=` line states: numbers separated by dots,
    /// each of decimal digits, at most [`VERSION_NUMBERS_MAX`] of them.
    pub fn parse(value: &str) -> Option<Version> {
        let numbers: Vec<u32> = value
            .split('.')
            .map(|n| {
                n.bytes()
                    .all(|b| b.is_ascii_digit())
                    .then(|| n.parse::<u32>().ok())
                    .flatten()
            })
            .collect::<Option<_>>()?;
        (numbers.len() <= VERSION_NUMBERS_MAX).then(|| Version {
            spelling: value.to_owned(),
            numbers,
        })
    }

    /// The version a font's own version string gives, such as `Version
    /// 2.304; ttfautohint (v1.8.4)` from an OpenType font's name table or
    /// `3.000` from a BDF font's `FONT_VERSION`: the first run of digits
    /// and dots that starts with a digit, without a dot at its end.
    /// `None` when the string holds no such run.
    ///
    /// A Nerd Fonts build states its base font's version first and the
    /// Nerd Fonts release after the words `Nerd Fonts`, as in `Version
    /// 001.000;Nerd Fonts 3.5.1`. A font set names such a build by its Nerd
    /// Fonts release, so the run after those words is the version, where
    /// one follows them.
    ///
    /// References:
    /// - ADR-1204 D8: the Nerd Fonts builds are named by their Nerd Fonts
    ///   release, such as Symbols Nerd Font Mono 3.4.0.
    pub fn in_string(text: &str) -> Option<Version> {
        const NERD_FONTS: &str = words::NERD_FONTS;
        if let Some(at) = text.find(NERD_FONTS)
            && let Some(release) = text
                .get(at.saturating_add(NERD_FONTS.len())..)
                .filter(|rest| rest.trim_start().starts_with(|c: char| c.is_ascii_digit()))
                .and_then(Version::first_run)
        {
            return Some(release);
        }
        Version::first_run(text)
    }

    /// The first run of digits and dots in `text` that starts with a digit,
    /// as a version.
    fn first_run(text: &str) -> Option<Version> {
        let start = text.find(|c: char| c.is_ascii_digit())?;
        let rest = text.get(start..)?;
        let end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(rest.len());
        let run = rest.get(..end)?.trim_end_matches('.');
        // a run with two dots together, or more numbers than a version
        // holds, keeps the numbers before the break
        let mut kept = Vec::new();
        for n in run.split('.') {
            if n.is_empty() || kept.len() >= VERSION_NUMBERS_MAX {
                break;
            }
            kept.push(n);
        }
        Version::parse(&kept.join("."))
    }

    /// The numbers, without the zeros at the end, which change nothing.
    fn significant(&self) -> &[u32] {
        let end = self
            .numbers
            .iter()
            .rposition(|&n| n != 0)
            .map_or(0, |i| i.saturating_add(1));
        self.numbers.get(..end).unwrap_or_default()
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Version) -> bool {
        self.significant() == other.significant()
    }
}

impl Eq for Version {}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Version) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Version) -> std::cmp::Ordering {
        self.significant().cmp(other.significant())
    }
}

/// One `script-source=` line: a smaller size of the same font as the
/// bitmap `source=` line above it (ADR-1202 D12). It takes that line's
/// `unimap=` where it has no Unicode table of its own. A `strike=` line,
/// a bitmap file of the source above it at another height, is held the
/// same way.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScriptSource {
    /// The value as the frit spelled it.
    pub spelling: String,
    /// A `kbd:`, `file:` or `bdf:` font.
    pub origin: Origin,
    /// The `script-source=` or `strike=` line, from 1.
    pub line: usize,
    /// `sha256=` on the lines after a `strike=` line: the SHA-256 of the
    /// strike's file, as 64 lowercase hexadecimal digits. A file with
    /// another hash still draws, and vtium-config reports it. Always
    /// `None` for a `script-source=` line.
    ///
    /// References:
    /// - ADR-1204 D7: `sha256=` names the hash of each file a set names.
    pub sha256: Option<String>,
}

/// One `fit=` line: the set it is for and its value. The set is the
/// whole source when the line follows the `source=` line, or the ranges
/// of the `cover=` line it follows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SetFit {
    /// The `cover=` line's ranges, or `None` for the whole source.
    pub cover: Option<Vec<Cover>>,
    pub fit: Fit,
    /// The `source=` or `cover=` line the set comes from, from 1.
    pub set_line: usize,
}

impl Source {
    /// The font the source names, as a person knows it: a family's name,
    /// a kbd font's name or a file's path. `None` for `vconsole` and
    /// `console:`, which name the system's font rather than one of their
    /// own.
    pub fn font_name(&self) -> Option<String> {
        match &self.origin {
            Origin::Kbd(name) | Origin::Font(name) | Origin::Builtin(name) => Some(name.clone()),
            Origin::File(path) | Origin::Bdf(path) | Origin::Hex(path) | Origin::Outline(path) => {
                Some(path.display().to_string())
            }
            Origin::Vconsole | Origin::Console(_) => None,
        }
    }

    /// Whether `cover=` lets the source give `c`.
    pub fn covers(&self, c: u32) -> bool {
        if self.cover.is_empty() {
            return true;
        }
        let after = self.cover.partition_point(|&(a, _)| a <= c);
        after
            .checked_sub(1)
            .and_then(|i| self.cover.get(i))
            .is_some_and(|&(_, b)| c <= b)
    }

    /// How the source's set holding `c` uses a taller row: the `fit=` of
    /// a `cover=` line whose ranges hold `c`, else the source's own
    /// `fit=`, else `None`, and `c` takes its default
    /// ([`Fit::default_for`]).
    pub fn fit(&self, c: u32) -> Option<Fit> {
        let in_cover = |cover: &[Cover]| cover.iter().any(|&(a, b)| (a..=b).contains(&c));
        let by_cover = self
            .fits
            .iter()
            .find(|f| f.cover.as_deref().is_some_and(in_cover));
        by_cover
            .or_else(|| self.fits.iter().find(|f| f.cover.is_none()))
            .map(|f| f.fit)
    }
}

/// `antialias=` (ADR-1301 D4): `auto` follows the grid, `no` draws every
/// outline glyph crisp at any size.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Antialias {
    #[default]
    Auto,
    No,
}

/// `hinting=` (ADR-1200 D1): how the helper fits the frit's outline
/// glyphs to the pixel grid. Bitmap sources take no hinting.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub enum Hinting {
    /// Up and down only, as FreeType's light load
    /// (`FT_LOAD_TARGET_LIGHT`) hints: stems and the tops and bottoms of letters land on whole rows, and
    /// each glyph keeps the width and side bearings its outline gives it.
    #[default]
    Light,
    /// Both ways: the font's own instructions, or the automatic hinter for
    /// a font that has none, may also move a glyph's stems sideways onto
    /// whole columns.
    Full,
    /// Hinted as `Full` hints, and then drawn 1-bit: each pixel the glyph
    /// covers at least half of is fully on, and every other pixel is off.
    /// No `hinting=` line gives this value. The helper asks for it for an
    /// outline source whose glyphs draw as a bitmap font's glyphs draw, as
    /// that source's `render=` says, so the request to the parser carries
    /// it in place of the frit's own hinting.
    ///
    /// References:
    /// - ADR-1200 D1, the `render=` row: full hinting and the 1-bit
    ///   coverage of `render=bitmap`, whatever `hinting=` says.
    Bitmap,
}

/// The value of a `render=` line: how the monochrome glyphs of the outline
/// source above it draw. A source with no `render=` line draws as
/// `Bitmap` behind a bitmap first source and as `Smooth` otherwise, which
/// the helper decides once it knows what each source is.
///
/// References:
/// - ADR-1200 D1, the `render=` row: the two values and the default.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Render {
    /// Each glyph as a bitmap font's glyph draws: hinted to the pixel grid
    /// both ways, then every pixel fully on or fully off.
    Bitmap,
    /// Each glyph as any outline glyph draws, antialiased where the
    /// console's antialiasing rules allow it.
    Smooth,
}

/// A `render=` line of a frit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RenderLine {
    /// The line of the outline `source=` above it, which it is for.
    pub source: usize,
    /// Its own line, which a message about it names.
    pub line: usize,
    /// What it says.
    pub value: Render,
}

impl Frit {
    /// The `render=` line under the source on `line`, or `None` when that
    /// source has none.
    pub fn render_for(&self, line: usize) -> Option<RenderLine> {
        self.render.iter().find(|r| r.source == line).copied()
    }
}

/// The ranges `glyph-source-<range>=` names, by the configuration's
/// keys' names.
pub const GLYPH_SOURCE_RANGES: [(&str, Range); 6] = [
    ("box", Range::BoxDrawing),
    ("block", Range::BlockElements),
    ("braille", Range::Braille),
    ("sextants", Range::Sextants),
    ("octants", Range::Octants),
    ("legacy", Range::LegacyComputing),
];

/// What a message about a line that vtium ignores ends with.
const IGNORED: &str = words::VTIUM_IGNORES_LINE;

/// A parsed frit.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Frit {
    pub name: String,
    pub sources: Vec<Source>,
    /// `size=`: an outline frit's starting size in points, from which a
    /// zoom steps; a bitmap frit's is left aside (ADR-1200 D1, D17).
    pub size: Option<u32>,
    /// `cell=`: the cell the console draws in and the helper generates
    /// for (#145), which the console reads before its first frame.
    pub cell: Option<Cell>,
    pub antialias: Antialias,
    pub hinting: Hinting,
    /// `line-spacing=`: the height added to each row, a whole percentage
    /// of the text's height from 0 to 100 (ADR-1302 D13); `None` when the
    /// frit states none, which adds nothing.
    pub line_spacing: Option<u32>,
    /// `glyph-source=`, for every range (`None`), and each
    /// `glyph-source-<range>=`, in the frit's order: the #85 sprite policy,
    /// the configuration's keys over it.
    pub glyph_source: Vec<(Option<Range>, vtium_font::Source)>,
    pub license: Option<String>,
    /// The `render=` lines, in the frit's order. A source with no
    /// `render=` line is not listed.
    pub render: Vec<RenderLine>,
    /// The frit's bytes, verbatim.
    pub text: String,
    /// The file the frit was read from, for messages.
    pub file: PathBuf,
    /// `layer=` lines, each with its line from 1, in the frit's order. A
    /// frit read with [`Frit::load`] has its layers' sources in place in
    /// [`Frit::sources`] and [`Frit::text`].
    pub layers: Vec<(usize, String)>,
    /// What the frit carries that does nothing, each naming its line:
    /// `compress=`, a key vtium does not know, and a key where it cannot
    /// apply, which the reader ignores.
    pub warnings: Vec<FritError>,
    /// Where each line of [`Frit::text`] came from, for a frit read with
    /// its layers in place; empty otherwise ([`Frit::place`]).
    pub places: Vec<Place>,
}

/// Where a line of a frit's text came from, for messages: the file and
/// its line, and the frit's own line, which for a layer's line is the
/// frit's `layer=` line that adds it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Place {
    pub file: PathBuf,
    pub line: usize,
    pub own: usize,
}

impl Frit {
    /// Where line `n` of [`Frit::text`] came from. A frit read with no
    /// layer in place names its own file and line.
    pub fn place(&self, n: usize) -> Place {
        place_in(&self.places, &self.file, n)
    }

    /// Line `n` of [`Frit::text`] as a message names it, `FILE:LINE`.
    pub fn at(&self, n: usize) -> String {
        let place = self.place(n);
        format!("{}:{}", place.file.display(), place.line)
    }
}

/// Where line `n` came from in `places`, else line `n` of `file`.
fn place_in(places: &[Place], file: &Path, n: usize) -> Place {
    n.checked_sub(1)
        .and_then(|i| places.get(i))
        .cloned()
        .unwrap_or_else(|| Place {
            file: file.to_owned(),
            line: n,
            own: n,
        })
}

/// The style `style=`'s value names (ADR-1200 D1): `regular`, `bold`,
/// `italic` or `bold-italic`, spelled exactly so.
pub fn style(value: &str) -> Option<Style> {
    let (bold, italic) = match value {
        "regular" => (false, false),
        "bold" => (true, false),
        "italic" => (false, true),
        "bold-italic" => (true, true),
        _ => return None,
    };
    Some(Style { bold, italic })
}

/// Whether `name` is a set name: 1 to 64 characters of `A-Z a-z 0-9 . _
/// + -`, not starting with `.` (ADR-1200 D1).
pub fn valid_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-'))
}

/// A `cell=` value, read by the key table's [`vtium_settings::keys::parse_cell`],
/// which a look's `cell` is read by too.
pub fn parse_cell(value: &str) -> Option<Cell> {
    vtium_settings::keys::parse_cell(value).map(|(width, height)| Cell { width, height })
}

#[cfg(test)]
#[expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "a test fails by panicking"
)]
mod tests;
