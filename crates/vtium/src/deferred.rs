//! The deferred pipeline's glyphs (ADR-1301 D2): the per-boot memory
//! store of what the helper generated, and the face that draws a cell from
//! it, falling back per character to the built-in font (#141).
//!
//! The store keys a glyph by its cluster's text, its style, bold, italic,
//! both or neither, and its script, normal, superscript or subscript, at a
//! cell (ADR-1200 D20, ADR-1202 D11), the text one codepoint or a cluster
//! of more, so two cells holding the same cluster in one style and script
//! share its glyph however their clusters were made. A style's glyphs and
//! a script's come by ask in sets of their own (ADR-1200 D21), and until a
//! style's glyph arrives the built-in font draws it in its own synthetic
//! style: a bitmap glyph widened for bold and sheared for italic
//! (ADR-1302 D4). Until a superscript or subscript glyph arrives, the
//! built-in font draws the cell's script glyph, as it draws any glyph on
//! its way (ADR-1200 D7, D22 step 4), and never the frit's normal glyph
//! made small ([`DeferredFace`]'s [`Face::script`]). The lookup chain below
//! runs within the cell's variant: a superscript cluster takes its NFC
//! form's superscript glyph, else its base's with its marks' laid over it,
//! each part from the store in superscript, and the built-in font's only
//! for a part the store lacks (ADR-1202 D11). The lookup for a cell is ADR-1200 D22's: the cluster's glyph in
//! the store; the cluster's NFC form, where it precomposes to one
//! codepoint the store holds; the base's glyph, the store's or the
//! built-in font's, with each nonspacing mark's glyph overstruck on it and
//! each spacing mark's beside it (ADR-1302 D14), each part keeping the ink
//! it carries past the cell (ADR-1306), the default ignorables
//! and the rest of an emoji sequence left out; the
//! built-in font for the cell size; and [`vtium_font::Font`]'s replacement
//! chain through this same face, U+25A1 from the frit, else from the
//! built-in. Asking the helper is the console's ([`crate::helper`]).
//!
//! Nothing here is written to disk. The store holds only the cells the
//! displays draw at ([`Generated::retain`]), within a limit taken from the
//! machine's memory ([`store_limit`]): a fill stops at it, and a request
//! past it compacts the store ([`Generated::make_room`], ADR-1200 D19):
//! the glyphs least recently on the screen leave, each set they leave is
//! written again without them, and the store counts the bytes written, so
//! the limit bounds the memory the sets take. An evicted glyph is asked
//! for again when the screen shows it.

#[cfg(doc)]
use vtium_font::Face;

mod data;
mod face;
mod fits;
#[cfg(feature = "bidi")]
mod joined;
mod layers;
mod shown;
mod store;
mod unicode;
pub use face::DeferredFace;
pub use fits::FritFits;
#[cfg(feature = "bidi")]
pub use joined::{presentation, presented};
pub use shown::{
    Shown, doubled_of, frame_shown, read_doubled, read_shown, settle, shown_index, variant_of,
};
pub use store::{Fresh, Generated, Held, Shared, lock, store_limit};
pub use unicode::decomposition;
#[cfg(feature = "bidi")]
pub use unicode::droppable;

/// What a glyph is keyed by at a cell and in a variant (ADR-1200 D20): its
/// cluster's text, one codepoint or more.
pub type Text = Vec<char>;

#[cfg(test)]
#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "a test fails by panicking"
)]
mod tests;
