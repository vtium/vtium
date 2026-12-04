//! The keys, the pixels and the requests the store takes.

use core::fmt;
use std::sync::Arc;

use crate::rules::Protocol;

/// A line, as the terminal names it: an opaque 64-bit key, unique among
/// the terminal's lines and carrying no order (ADR-1003). vtium-term passes
/// each line's `LineId`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LineKey(u64);

impl LineKey {
    pub const fn new(key: u64) -> Self {
        Self(key)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A run of kitty placeholder cells, as vtium-term reads it from the text
/// and hands it to the store (ADR-1100, D13): side-by-side placeholder
/// cells on one row that name the same image and placement, lie on one row
/// of the picture and show consecutive columns of it. The store never sees
/// a cell; it learns of placeholders only through runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceholderRun {
    /// The line that holds the run.
    pub line: LineKey,
    /// The place of the run's first cell in its line: the cell's column
    /// as vtium-term reads the run from the line, and in a frame, the place
    /// in the line where that cell is drawn. A line of single size draws
    /// place n at screen column n, and a double-size line at screen columns
    /// 2n and 2n + 1.
    pub col: u32,
    /// The cells in the run.
    pub cells: u32,
    /// The kitty image id the cells name, all 32 bits.
    pub image: u32,
    /// The kitty placement id the cells name, or none.
    pub placement: Option<u32>,
    /// The picture row of the run, and the picture column of its first
    /// cell, in the virtual placement's grid of cells.
    pub row: u32,
    pub column: u32,
    /// The run lies on a double-width or double-height line. Such a line
    /// draws each cell two screen columns wide, so the run's entry in a
    /// frame covers twice as many screen columns as the run has cells, and
    /// its picture is stretched to twice its width.
    pub double: bool,
}

/// An image's key: counted up by its store and never reused, so a frame
/// that still names it names no other image.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ImageKey(pub(crate) u64);

impl ImageKey {
    /// The key `key`, for a frame's placement that no store made: the
    /// compositor's copy of a picture that a session process sent, which
    /// the compositor numbers itself and never numbers twice for one
    /// console.
    ///
    /// References:
    /// - ADR-1400 D4, "One process for each session": each picture's pixels cross to the compositor.
    pub const fn new(key: u64) -> Self {
        Self(key)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A placement's key: counted up by its store and never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlacementKey(pub(crate) u64);

impl PlacementKey {
    /// The key `key`, for a frame's placement that no store made, as
    /// [`ImageKey::new`] says.
    pub const fn new(key: u64) -> Self {
        Self(key)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

/// An image's pixels: premultiplied ARGB, one `u32` a pixel as
/// `0xAARRGGBB`, rows top to bottom, the color glyph format of ADR-1300,
/// for every protocol. Shared, so a frame holds them without a copy.
#[derive(Clone)]
pub struct Pixels(Arc<Vec<u32>>);

impl Pixels {
    /// Takes the buffer a decoder filled as it is: the image's pixels are
    /// that allocation, with nothing copied.
    pub fn new(pixels: Vec<u32>) -> Self {
        Self(Arc::new(pixels))
    }

    pub fn as_slice(&self) -> &[u32] {
        &self.0
    }

    /// The buffer itself, when nothing else holds these pixels, such as a
    /// frame a display still draws; otherwise the pixels as they were.
    pub fn into_vec(self) -> Result<Vec<u32>, Self> {
        Arc::try_unwrap(self.0).map_err(Self)
    }

    /// The buffer to change in place, when nothing else holds these pixels;
    /// `None` while a frame still holds them.
    pub(crate) fn get_mut(&mut self) -> Option<&mut Vec<u32>> {
        Arc::get_mut(&mut self.0)
    }

    /// Whether `other` shares these pixels, as a frame's do.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl PartialEq for Pixels {
    fn eq(&self, other: &Self) -> bool {
        self.same(other) || self.0 == other.0
    }
}

impl fmt::Debug for Pixels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Pixels({} pixels)", self.0.len()) // not on screen: a Debug form, which a test's failure shows
    }
}

/// An image a protocol made, for [`Store::add_image`](crate::Store::add_image).
#[derive(Clone, Debug)]
pub struct NewImage {
    pub protocol: Protocol,
    pub width: u32,
    pub height: u32,
    /// `width` times `height` pixels, premultiplied ARGB. The store keeps
    /// this buffer as it is, without a copy.
    pub pixels: Vec<u32>,
    /// Whether every pixel is opaque, alpha 0xff, as the handler found it
    /// while it decoded or converted the pixels; `None` when it does not
    /// know, and the store then reads every pixel to find out. A build
    /// with debug assertions checks a given value against the pixels.
    pub opaque: Option<bool>,
    /// Kitty's image id `i`, 1 to 2^32-1, or 0 for none. An image of an id
    /// already in the buffer in use replaces it, once the new one has its
    /// bytes.
    pub id: u32,
    /// Kitty's image number `I`, or 0.
    pub number: u32,
    /// Kitty's `N=1`: evicted before other unplaced images.
    pub transient: bool,
}

/// Where a placement goes, for [`Store::place`](crate::Store::place): the
/// replay interface's `place` command and kitty's put keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    /// The screen cell of the box's top left.
    pub col: u32,
    pub row: u32,
    /// The picture's offset into that cell, in pixels, each below the cell.
    pub x: u32,
    pub y: u32,
    /// The box in cells: both 0 for the picture at its pixel size, both
    /// given for the picture fitted and centred in it, one given for the
    /// other to follow the source's aspect.
    pub cols: u32,
    pub rows: u32,
    /// The source rectangle in the image's pixels, cut to the image; a
    /// width or height of 0 reaches the image's edge.
    pub src_x: u32,
    pub src_y: u32,
    pub src_width: u32,
    pub src_height: u32,
    /// The depth a kitty placement asks for.
    pub z: i32,
    /// Kitty's placement id `p`: a placement of the same image and id is
    /// replaced.
    pub id: u32,
}

/// Why the store refused a request, each answering as a Linux errno.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A size, a position or a source rectangle out of bounds (EINVAL).
    Invalid,
    /// No image of that key in the buffer in use (ENOENT).
    NotFound,
    /// Past the budget, or a buffer's count, with nothing that may go
    /// (ENOSPC).
    NoSpace,
}

impl Refusal {
    /// The refusal's errno, negated, as the replay interface prints it.
    pub fn errno(self) -> i32 {
        match self {
            Self::Invalid => -22,
            Self::NotFound => -2,
            Self::NoSpace => -28,
        }
    }
}
