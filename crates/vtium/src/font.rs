//! The font: which frit or built-in font vtium draws, its faces at each
//! height, its zoom steps and the automatic size, with the lookup's
//! fallback.
//!
//! A head draws its look's chain of text fonts ([`chain`], ADR-1204 D16):
//! the first font whose files are there and whose cell meets its
//! `min-cell`, the built-in font last. A head names a look, or draws the
//! built-in look `default`, whose chain is `cullet-mono` and then
//! `terminus`, or `terminus` and then `cullet-mono` in the minspec build
//! ([`DEFAULT_SETS`]). The built-in looks are compiled in, so each loads
//! with the binary alone. A font `font-name` names comes first in the
//! chain (ADR-1200 D9), then the end of `default`'s chain, Terminus and
//! the built-in font, with its own layers and then Unifont behind each.
//! A name is a frit's (`NAME.vtfrit` in the frits' directory), else a kbd
//! name or a path becomes a frit made on the fly, which holds that one
//! font and then the `unifont` layer where its file is installed
//! ([`frit_named`], ADR-1204 D2); vconsole's font is not in the order. A
//! frit is generated at run time (ADR-1301 D2), in
//! the cell it states ([`frit_cell`], #145), else the cell its first
//! source gives, which the helper tells at the height the console draws
//! at, before the first frame and at each zoom of an outline frit: a
//! bitmap source's own cell (the operator, 2026-10-28), or an outline
//! source's cell at that height (the maintainer, 2026-11-01); else the
//! display's: the
//! built-in font draws in that cell at once, and the helper's glyphs
//! replace it, character by character, as they arrive ([`Chosen::Frit`],
//! [`crate::deferred`], [`crate::helper`]). The built-in font, the only
//! font compiled into vtium, draws at the strike that fits the cell, and
//! every character outside its list as a hollow box (ADR-1204 D1). OSC 50
//! switches among the frits, the built-in font, the head's frit made on
//! the fly and the fonts
//! root installed and trusts, given by their paths, while vtium runs, each
//! by the name its query reports ([`by_name`], D5).
//!
//! A font is looked up at the size asked for. When none is in use yet, a
//! failure tries [`FALLBACK_SIZE`] once, and a second failure is the
//! error; with a font in use, as at a zoom, a failure is the error and
//! that font stays, so a font that cannot be found never holds the start
//! in a loop.

use vtium_font::sprite::Range;
use vtium_font::{Cell, Face, Missing, Source, SpritePolicy};

use crate::config::Config;
use crate::config::keys::{
    GLYPH_SOURCE, GLYPH_SOURCE_BLOCK, GLYPH_SOURCE_BOX, GLYPH_SOURCE_BRAILLE, GLYPH_SOURCE_LEGACY,
    GLYPH_SOURCE_OCTANTS, GLYPH_SOURCE_SEXTANTS, Key, MISSING,
};
use crate::deferred::{DeferredFace, Shared};

mod batch;
mod chain;
mod chosen;
mod frits;
mod named;

pub use batch::{
    Came, Found, Sources, Wanted, gate, load_batch, package_palettes, read_text, start_batch,
};
#[cfg(any(test, feature = "test-hooks"))]
pub use chain::put_package_fonts;
pub use chain::{Chain, Drawing, Link, LinkFont, chain, chain_with_helper, package_fonts};
pub use chosen::{Chosen, Rung, ZOOM_IN_MAX, zoom};
pub use frits::{
    CATEGORIES, FRITS, GENERATED, emoji_layer, frit, frit_cell, frit_in_other_case,
    frit_line_spacing, frit_name, frit_size, frit_text, frit_warnings, frits, layer_note,
    layers_dir, log_layer_note, other_case_warning, points_to_pixels, quoted, refusal, trust,
    whole_height, with_layers,
};
pub use named::{
    FALLBACK_LAYER, builtin_named, by_name, font_folders, frit_named, qualifying, trusted_folder,
    wanted,
};

/// Each sprite range and the key that sets its source alone.
pub const RANGE_KEYS: [(Range, &Key); 6] = [
    (Range::BoxDrawing, &GLYPH_SOURCE_BOX),
    (Range::BlockElements, &GLYPH_SOURCE_BLOCK),
    (Range::Braille, &GLYPH_SOURCE_BRAILLE),
    (Range::Sextants, &GLYPH_SOURCE_SEXTANTS),
    (Range::Octants, &GLYPH_SOURCE_OCTANTS),
    (Range::LegacyComputing, &GLYPH_SOURCE_LEGACY),
];

fn source(text: &str) -> Option<Source> {
    match text {
        "font" => Some(Source::Font),
        "sprites" => Some(Source::Sprites),
        "auto" => Some(Source::Auto),
        _ => None,
    }
}

/// A font's sprite policy from the configuration: `glyph-source` for all
/// six ranges, else the face's own `default`, then each range's own key
/// over it (vtium-font's README, "#21 builds a font's policy").
pub fn policy(config: &Config, default: SpritePolicy) -> SpritePolicy {
    let base = config
        .text(&GLYPH_SOURCE)
        .and_then(source)
        .map_or(default, SpritePolicy::all);
    RANGE_KEYS.iter().fold(base, |p, &(range, key)| {
        match config.text(key).and_then(source) {
            Some(s) => p.with(range, s),
            None => p,
        }
    })
}

/// A frit's sprite policy from its `text` (ADR-1200 D1): `glyph-source=`
/// for all six ranges, else `default`, then each range's own
/// `glyph-source-<range>=` over it, read in the frit's line syntax as the
/// configuration's keys are named. A value or a range vtium does not know
/// changes nothing here; the helper refuses the frit naming its line.
pub fn frit_policy(text: &str, default: SpritePolicy) -> SpritePolicy {
    let lines = || {
        text.split('\n').filter_map(|line| {
            let (key, value) = line.split('#').next()?.split_once('=')?;
            Some((key.trim(), source(value.trim())?))
        })
    };
    let base = lines()
        .rfind(|&(key, _)| key == GLYPH_SOURCE.name)
        .map_or(default, |(_, s)| SpritePolicy::all(s));
    lines().fold(base, |p, (key, s)| {
        match RANGE_KEYS.iter().find(|(_, k)| k.name == key) {
            Some(&(range, _)) => p.with(range, s),
            None => p,
        }
    })
}

/// What a character the font lacks draws as, from `missing`.
pub fn missing(config: &Config) -> Missing {
    match config.text(&MISSING) {
        Some("hex") => Missing::Hex,
        _ => Missing::Replacement,
    }
}

/// The size tried once when the first lookup fails.
pub const FALLBACK_SIZE: u32 = 16;

/// Looks a font up at `size` with `find`, which gives the font at a size
/// or why there is none; `in_use` says whether a font is in use. Returns
/// the font and the size it was found at.
pub fn select<F, E>(
    size: u32,
    in_use: bool,
    mut find: impl FnMut(u32) -> Result<F, E>,
) -> Result<(F, u32), E> {
    match find(size) {
        Ok(font) => Ok((font, size)),
        Err(e) if in_use => Err(e),
        Err(_) => find(FALLBACK_SIZE).map(|f| (f, FALLBACK_SIZE)),
    }
}

/// The height `font-size=0` picks for a display `width` by `height`, for
/// a font whose smallest height is `smallest`: at most 120 columns,
/// taking a cell as half as wide as it is high, and at least 40 rows, and
/// never under 16; but where 16-pixel cells
/// would leave fewer than 80 by 25, the font's own smallest height, so a
/// 320x240 display draws an 8x8 font as 40 by 30 cells (vtium/vtium#118).
pub fn auto_size(width: u32, height: u32, smallest: u32) -> u32 {
    if width == 0 || height == 0 {
        return FALLBACK_SIZE;
    }
    let by_width = width.saturating_mul(2) / 120;
    let size = by_width.min(height / 40).max(16);
    if small_display(width, height) {
        size.min(smallest.max(1))
    } else {
        size
    }
}

/// Whether a display `width` by `height` is small: 16-pixel cells, 8
/// pixels wide, would leave it fewer than 80 columns or 25 rows. There
/// [`auto_size`] takes the font's own smallest height, and with no font
/// named vtium draws the built-in font's 8×8 strike in place of the
/// default set, so a 320×240 panel shows 40 columns by 30 rows. A display
/// whose size is not known yet, 0 by 0, is not small.
///
/// References:
/// - ADR-1200 D17: the small-display rule.
/// - ADR-1204 D2: an 8-pixel cell draws the built-in font's 8×8 strike,
///   because Terminus has no strike under 12 pixels.
pub fn small_display(width: u32, height: u32) -> bool {
    width != 0 && height != 0 && (width < 80 * 8 || height < 25 * 16)
}

/// Whether vtium draws the look `default`'s chain on a head whose
/// displays have `sizes`, each a width and height in pixels, where no font
/// is named. The head counts as small when its smallest width and its
/// smallest height make a small display ([`small_display`]), as the
/// automatic size takes them, and there vtium draws the built-in font's
/// 8×8 strike instead. With no display known yet the chain draws.
///
/// References:
/// - ADR-1204 D2: on a display where the small-display rule picks 8-pixel
///   rows, vtium draws the built-in font's 8×8 strike in place of the
///   default font, as it did when `terminus`, which has no strike under 12
///   pixels, was the default.
/// - ADR-1204 D16: the small-display rule keeps its meaning for the
///   built-in look `default`.
pub fn default_set_fits(sizes: impl IntoIterator<Item = (u32, u32)>) -> bool {
    let smallest = sizes
        .into_iter()
        .reduce(|(w, h), (w2, h2)| (w.min(w2), h.min(h2)));
    smallest.is_none_or(|(w, h)| !small_display(w, h))
}

/// The text fonts of the built-in look `default`'s chain, by the names of
/// their font sets, in the order vtium tries them, before its built-in
/// font. The build chooses their order ([`default_sets`]): `cullet-mono`,
/// the outline Terminus with Nerd Fonts' icons, and then `terminus`, bitmap
/// Terminus at every strike from 12 to 32 pixels; or, in the minspec
/// build, which draws bitmaps for speed, `terminus` and then
/// `cullet-mono`. Every vtium build installs both fonts' files.
///
/// References:
/// - ADR-1204 D2, amended 2026-12-02: the minspec build draws `terminus`
///   first.
/// - ADR-1204 D16: `default`'s chain, and the minspec builds' order.
pub const DEFAULT_SETS: &[&str] = default_sets(
    option_env!("VTIUM_DEFAULT_FONT"),
    on_top_of_minspec(&crate::video::FEATURES_ON_TOP),
);

/// The default sets of a build ([`DEFAULT_SETS`]). `named` is the set the
/// build names with `VTIUM_DEFAULT_FONT`, which make's `DEFAULT_FONT`
/// passes: `cullet-mono` gives `cullet-mono` and then `terminus`, and
/// `terminus` gives `terminus` and then `cullet-mono`. A build that names
/// none takes the rule by features: `cullet-mono` first when `on_top`,
/// that is when the build adds any feature on top of minspec, and
/// `terminus` first in the minspec build. So `cargo build --profile
/// minspec`, which turns on no feature, gives `terminus` first. Any other
/// name stops the build, which evaluates this while it compiles.
///
/// References:
/// - ADR-1204 D2, amended 2026-12-02: `cullet-mono` then `terminus`, and
///   the build setting that puts `terminus` first in the minspec build,
///   with `cullet-mono` after it where its files are missing.
/// - ADR-1500 D8: a default the build compiles in, named by a make
///   variable, as `HWACCEL` and `DISPLAY_BUFFERS` are.
#[expect(
    clippy::panic,
    reason = "evaluated only to compile the default sets, where a panic stops the build with its message"
)]
pub const fn default_sets(named: Option<&str>, on_top: bool) -> &'static [&'static str] {
    const OUTLINE_FIRST: &[&str] = &["cullet-mono", "terminus"];
    const BITMAP_FIRST: &[&str] = &["terminus", "cullet-mono"];
    match named {
        None if on_top => OUTLINE_FIRST,
        None => BITMAP_FIRST,
        Some(name) => match name.as_bytes() {
            b"cullet-mono" => OUTLINE_FIRST,
            b"terminus" => BITMAP_FIRST,
            _ => panic!("VTIUM_DEFAULT_FONT is cullet-mono or terminus"),
        },
    }
}

/// Whether any of `features`, each a feature's name and whether this
/// build has it on, is on: whether the build adds a feature on top of
/// minspec, as [`crate::video::FEATURES_ON_TOP`] lists them.
const fn on_top_of_minspec(features: &[(&str, bool)]) -> bool {
    match features {
        [] => false,
        [(_, on), rest @ ..] => *on || on_top_of_minspec(rest),
    }
}

/// The smallest and largest side of a frit's `cell=` and a look's
/// `cell`, from the key table.
pub use crate::config::keys::{FRIT_CELL_MAX, FRIT_CELL_MIN};

/// A face a display draws with: [`Send`], as its head's render thread
/// draws it (ADR-1401 D2).
pub type DisplayFace = Box<dyn Face + Send>;

/// The name the built-in font goes by in `font-name`, in OSC 50 and in
/// vtium-config: its name in its sets' provenance.
///
/// References:
/// - ADR-1204 D1: the built-in font and its name.
pub const BUILTIN_NAME: &str = vtium_font::set::own::SET_NAME;

/// The cell the built-in font draws in at `height` when it draws in its
/// own cell, the font vtium falls back to: 8×8 under 16 pixels, and from
/// 16 the largest whole multiple of 8×16 that fits. Its glyphs draw at the
/// strike that fits that cell, centred where the strike's whole multiple
/// is smaller ([`builtin_in`]).
///
/// References:
/// - ADR-1200 D17: the cell, and the heights a zoom steps through.
/// - ADR-1204 D1: which strike draws which cell.
pub(super) fn builtin_cell(height: u32) -> Cell {
    match height / 16 {
        0 => Cell {
            width: 8,
            height: 8,
        },
        k => Cell {
            width: k.saturating_mul(8),
            height: k.saturating_mul(16),
        },
    }
}

/// The built-in font's face that draws in `cell`: the strike that fits
/// it, at the largest whole multiple that fits, whose own cell the caller
/// fits to `cell` where the two differ ([`DeferredFace`]).
///
/// References:
/// - ADR-1204 D1: which strike draws which cell.
fn builtin_in(cell: Cell) -> Option<DisplayFace> {
    let face = vtium_font::set::own::face(cell)?;
    Some(Box::new(face))
}

#[cfg(test)]
thread_local! {
    /// How many times this thread has called [`own_face`], so that a test
    /// can check which frames build the face.
    pub static OWN_FACES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The face vtium draws its own messages in for a grid of `cell`: the
/// notices, the on-screen display's line and dot, and the panic screen.
/// It is the built-in font, "vtium built-in", whose strike the cell's
/// height chooses at the largest whole multiple that fits, centred in the
/// cell where the two differ. It draws with no font file and no font
/// helper, whatever font the head draws its terminal in.
///
/// References:
/// - ADR-1204 D1: vtium's own messages always draw in the built-in font,
///   and which strike draws which cell.
pub fn own_face(cell: Cell) -> Option<DisplayFace> {
    #[cfg(test)]
    OWN_FACES.set(OWN_FACES.get().saturating_add(1));
    let face = vtium_font::set::own::face(cell)?;
    if face.cell() == cell {
        return Some(Box::new(face));
    }
    Some(Box::new(DeferredFace::new(
        Box::new(face),
        cell,
        cell.height,
        Shared::default(),
    )))
}

#[cfg(test)]
#[expect(clippy::expect_used, reason = "a test fails by panicking")]
mod lists_tests;

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a test fails by panicking"
)]
mod tests;
pub(crate) mod words;
