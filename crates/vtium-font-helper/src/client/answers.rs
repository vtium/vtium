//! Questions and their answers. A failure frame, an unexpected frame,
//! an invalid payload or an incomplete reply ends every kind of question.
//! The sandbox report and warnings precede answers. Fill, stop, coverage
//! and read progress belong to other clients and are never answers here.
//!
//! References:
//! - ADR-1210 D3 and D4: keep an unanswered question distinct from a
//!   negative answer.

use std::path::Path;
use std::sync::Arc;

use vtium_font::{CELL_SIDE_MAX, CLUSTER_SCALARS_MAX, Cell, Script, Style, set::Set};
use vtium_render::{POINTER_SIDE_MAX, POINTER_SVG_BYTES_MAX, XCURSOR_FILE_MAX};
use vtium_settings::batch::{Batch, Entry};
use vtium_term::{ClusterWidth, PointerShape};

use super::{Client, Failure, clean, utf8, word};
use crate::describe::Description;
use crate::frit::{FRIT_BYTES_MAX, valid_name};
use crate::needs::{Differs, Shared};
use crate::serve::*;

/// A bitmap strike or an outline cell. The other two answers give the
/// reason the caller must choose its own cell or another font.
#[derive(Debug, PartialEq, Eq)]
pub enum CellAnswer {
    Bitmap(Cell),
    Outline(Cell),
    NoOwnCell(String),
    NoTextFont(String),
}

/// A set of characters and clusters to draw together at one size.
pub struct Glyphs {
    pub cell: Cell,
    pub style: Style,
    pub script: Script,
    pub codepoints: Vec<u32>,
    pub clusters: Vec<Vec<u32>>,
    pub cluster_width: ClusterWidth,
}

impl Glyphs {
    /// Regular text on the baseline with the default cluster width.
    pub fn new(cell: Cell, codepoints: Vec<u32>) -> Self {
        Self {
            cell,
            style: Style::default(),
            script: Script::Baseline,
            codepoints,
            clusters: Vec::new(),
            cluster_width: ClusterWidth::default(),
        }
    }
}

/// A complete answer, including how a superscript or subscript was made.
pub struct GlyphAnswer {
    pub sets: Vec<Arc<Set>>,
    pub made: Vec<(u32, Made)>,
}

/// Artwork the caller has already read.
pub enum Pointer<'a> {
    Svg(&'a [u8]),
    Xcursor(&'a [u8]),
}

/// A missing symbol and artwork the helper cannot draw are both answers.
#[derive(Debug, PartialEq, Eq)]
pub enum PointerAnswer {
    Picture(PointerPicture),
    Missing,
    Refused(String),
}

/// An answered sources query. Only a set without a drawable source
/// gives a reason in `draws_nothing`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Sources {
    pub draws_nothing: Option<String>,
    pub left_out: Vec<LeftOut>,
    pub differs: Vec<Differs>,
    pub shared: Vec<Shared>,
    pub warnings: Vec<String>,
}

/// Both replies can be cached. A refusal leaves the helper ready for
/// the next file.
#[derive(Debug, PartialEq, Eq)]
pub enum Described {
    Font(Description),
    NotAFont(String),
}

/// Why a question could not be sent. A byte or count limit carries its
/// maximum. Paths in the active batch follow the same rules as a path
/// presented for description.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    FritName,
    FritNameBytes(usize),
    FritTextBytes(usize),
    CellSide(u32),
    Codepoints(usize),
    Clusters(usize),
    /// Each cluster needs at least one scalar and at most this many.
    ClusterLength(usize),
    NonScalar,
    SvgHeight(u32),
    SvgBytes(usize),
    /// The nominal size must be between 8 and this maximum.
    CursorSize(u32),
    CursorBytes(usize),
    PathBytes(usize),
    RelativePath,
    PathUtf8,
    PathNul,
    BatchOwner,
    BatchBytes(usize),
}

fn check_path(path: &Path) -> Result<(), Invalid> {
    if path.as_os_str().len() > ACTIVE_PATH_MAX {
        return Err(Invalid::PathBytes(ACTIVE_PATH_MAX));
    }
    if !path.is_absolute() {
        return Err(Invalid::RelativePath);
    }
    if path.to_str().ok_or(Invalid::PathUtf8)?.contains('\0') {
        return Err(Invalid::PathNul);
    }
    Ok(())
}

fn active_fonts(uid: u32, owner: u32, batch: &Batch) -> Result<ActiveAsk, Invalid> {
    if owner != 0 && owner != uid {
        return Err(Invalid::BatchOwner);
    }
    // The console's encoder may skip paths. A caller checking a draft
    // must know if the helper would see less than the batch it chose.
    let mut remaining = ACTIVE_BYTES_MAX;
    for Entry::Path(path) in batch.entries() {
        check_path(path)?;
        remaining = remaining
            .checked_sub(path.as_os_str().len())
            .ok_or(Invalid::BatchBytes(ACTIVE_BYTES_MAX))?;
    }
    Ok(ActiveAsk::of_batch(owner, batch))
}

fn request(kind: u32, frit: &FritText, cell: Cell) -> Result<ServeRequest, Invalid> {
    if frit.name.len() > NAME_BYTES_MAX {
        return Err(Invalid::FritNameBytes(NAME_BYTES_MAX));
    }
    if !valid_name(&frit.name) {
        return Err(Invalid::FritName);
    }
    if frit.text.len() > FRIT_BYTES_MAX {
        return Err(Invalid::FritTextBytes(FRIT_BYTES_MAX));
    }
    if cell.width > CELL_SIDE_MAX || cell.height > CELL_SIDE_MAX {
        return Err(Invalid::CellSide(CELL_SIDE_MAX));
    }
    Ok(ServeRequest {
        kind,
        frit: frit.clone(),
        cell,
        band: vtium_font::spacing::Band::NONE,
        style: Style::default(),
        script: Script::Baseline,
        cluster_width: ClusterWidth::default(),
        doubled: None,
        codepoints: Vec::new(),
        clusters: Vec::new(),
        held: Vec::new(),
        console: None,
    })
}

fn valid_cell(cell: Cell) -> bool {
    (1..=CELL_SIDE_MAX).contains(&cell.width) && (1..=CELL_SIDE_MAX).contains(&cell.height)
}

impl Client {
    /// Ask at an outline height, or at zero for the set's own bitmap cell.
    pub fn cell(&mut self, frit: &FritText, height: u32) -> Result<CellAnswer, Failure> {
        self.ask(
            || request(OWN_CELL, frit, Cell { width: 0, height }),
            |io, ask| {
                io.send(&ask.encode())?;
                let (kind, payload) = io.next(&[
                    FRAME_OWN_CELL,
                    FRAME_OUTLINE_CELL,
                    FRAME_NO_OWN_CELL,
                    FRAME_NO_TEXT_FONT,
                ])?;
                match kind {
                    FRAME_OWN_CELL | FRAME_OUTLINE_CELL => {
                        let mut bytes = payload.as_slice();
                        let cell = Cell {
                            width: word(&mut bytes)?,
                            height: word(&mut bytes)?,
                        };
                        if !bytes.is_empty() || !valid_cell(cell) {
                            return Err(Failure::Malformed);
                        }
                        Ok(if kind == FRAME_OWN_CELL {
                            CellAnswer::Bitmap(cell)
                        } else {
                            CellAnswer::Outline(cell)
                        })
                    }
                    FRAME_NO_OWN_CELL => Ok(CellAnswer::NoOwnCell(clean(&payload)?)),
                    FRAME_NO_TEXT_FONT => Ok(CellAnswer::NoTextFont(clean(&payload)?)),
                    _ => Err(Failure::Malformed),
                }
            },
        )
    }

    /// Ask for glyphs. Only a complete answer can give an empty set list.
    pub fn glyphs(&mut self, frit: &FritText, want: Glyphs) -> Result<GlyphAnswer, Failure> {
        let scripted = want.script != Script::Baseline;
        self.ask(
            || {
                let mut ask = request(if scripted { ASK_MADE } else { ASK }, frit, want.cell)?;
                if !valid_cell(want.cell) {
                    return Err(Invalid::CellSide(CELL_SIDE_MAX));
                }
                if want.codepoints.len() > FIRST_MAX {
                    return Err(Invalid::Codepoints(FIRST_MAX));
                }
                if want.clusters.len() > FIRST_MAX {
                    return Err(Invalid::Clusters(FIRST_MAX));
                }
                let max = CLUSTER_SCALARS_MAX as usize;
                if want.clusters.iter().any(|c| !(1..=max).contains(&c.len())) {
                    return Err(Invalid::ClusterLength(max));
                }
                if want
                    .codepoints
                    .iter()
                    .chain(want.clusters.iter().flatten())
                    .any(|&c| char::from_u32(c).is_none())
                {
                    return Err(Invalid::NonScalar);
                }
                ask.style = want.style;
                ask.script = want.script;
                ask.codepoints = want.codepoints;
                ask.clusters = want.clusters;
                ask.cluster_width = want.cluster_width;
                Ok(ask)
            },
            |io, mut ask| {
                io.send(&ask.encode())?;
                let mut sets = Vec::new();
                let mut made = None;
                loop {
                    let (kind, bytes) = io.next(&[FRAME_GLYPHS, FRAME_MADE, FRAME_DONE])?;
                    match kind {
                        FRAME_GLYPHS if made.is_none() => {
                            let body = bytes.strip_prefix(&[0; 8]).ok_or(Failure::Malformed)?;
                            let set =
                                Set::from_bytes(body.to_vec()).map_err(|_| Failure::Malformed)?;
                            if set.strikes().any(|s| {
                                s.cell != ask.cell || s.style != ask.style || s.script != ask.script
                            }) {
                                return Err(Failure::Malformed);
                            }
                            sets.push(Arc::new(set));
                        }
                        FRAME_MADE if scripted && made.is_none() => {
                            let details = Made::decode_all(&bytes).ok_or(Failure::Malformed)?;
                            // The helper names each codepoint once, in order.
                            ask.codepoints.sort_unstable();
                            let mut last = None;
                            for &(c, _) in &details {
                                if last.is_some_and(|before| c <= before)
                                    || ask.codepoints.binary_search(&c).is_err()
                                {
                                    return Err(Failure::Malformed);
                                }
                                last = Some(c);
                            }
                            made = Some(details);
                        }
                        FRAME_DONE if bytes.is_empty() && made.is_some() == scripted => {
                            return Ok(GlyphAnswer {
                                sets,
                                made: made.unwrap_or_default(),
                            });
                        }
                        _ => return Err(Failure::Malformed),
                    }
                }
            },
        )
    }

    /// Draw one symbol at a cell height or select one nominal cursor size.
    pub fn pointer(
        &mut self,
        shape: PointerShape,
        file: Pointer<'_>,
        size: u32,
    ) -> Result<PointerAnswer, Failure> {
        self.ask(
            || {
                let (file, bytes, size, heights) = match file {
                    Pointer::Svg(bytes) => {
                        if !(1..=CELL_SIDE_MAX).contains(&size) {
                            return Err(Invalid::SvgHeight(CELL_SIDE_MAX));
                        }
                        if bytes.len() > POINTER_SVG_BYTES_MAX {
                            return Err(Invalid::SvgBytes(POINTER_SVG_BYTES_MAX));
                        }
                        (PointerFile::Svg, bytes, None, vec![size])
                    }
                    Pointer::Xcursor(bytes) => {
                        if !(8..=POINTER_SIDE_MAX).contains(&size) {
                            return Err(Invalid::CursorSize(POINTER_SIDE_MAX));
                        }
                        if bytes.len() > XCURSOR_FILE_MAX {
                            return Err(Invalid::CursorBytes(XCURSOR_FILE_MAX));
                        }
                        (PointerFile::Xcursor, bytes, Some(size), vec![])
                    }
                };
                Ok(PointerAsk {
                    file,
                    shape,
                    size,
                    heights,
                    bytes: bytes.to_vec(),
                })
            },
            |io, ask| {
                io.send(&ask.encode())?;
                let (kind, bytes) = io.next(&[FRAME_POINTER, FRAME_NO_POINTER])?;
                let mut p = bytes.as_slice();
                if word(&mut p)? != shape_code(shape) {
                    return Err(Failure::Malformed);
                }
                let answer = match kind {
                    FRAME_NO_POINTER => match word(&mut p)? {
                        NO_POINTER_MISSING if p.is_empty() => PointerAnswer::Missing,
                        NO_POINTER_REFUSED => PointerAnswer::Refused(clean(p)?),
                        _ => return Err(Failure::Malformed),
                    },
                    FRAME_POINTER => {
                        let nominal = word(&mut p)?;
                        if nominal == 0 || (ask.file == PointerFile::Svg && nominal != size) {
                            return Err(Failure::Malformed);
                        }
                        let width = word(&mut p)?;
                        let height = word(&mut p)?;
                        let hot = (word(&mut p)?, word(&mut p)?);
                        let side = 1..=POINTER_SIDE_MAX;
                        if !side.contains(&width)
                            || !side.contains(&height)
                            || hot.0 >= width
                            || hot.1 >= height
                            || p.len() != (4 * width * height) as usize
                        {
                            return Err(Failure::Malformed);
                        }
                        PointerAnswer::Picture(PointerPicture {
                            size: nominal,
                            width,
                            height,
                            hot,
                            rgba: p.to_vec(),
                        })
                    }
                    _ => return Err(Failure::Malformed),
                };
                io.next(&[FRAME_DONE])?;
                Ok(answer)
            },
        )
    }

    /// Read one set. An active batch restricts this and subsequent
    /// questions on the same helper until another batch replaces it.
    pub fn sources(
        &mut self,
        frit: &FritText,
        active: Option<(u32, &Batch)>,
    ) -> Result<Sources, Failure> {
        let uid = self.uid;
        self.ask(
            || {
                let query = request(
                    SOURCES,
                    frit,
                    Cell {
                        width: 0,
                        height: 0,
                    },
                )?;
                let active = active
                    .map(|(owner, batch)| active_fonts(uid, owner, batch))
                    .transpose()?;
                Ok((active, query))
            },
            |io, (active, query)| {
                if let Some(active) = active {
                    io.send(&active.encode())?;
                }
                io.send(&query.encode())?;
                let (kind, bytes) = io.next(&[FRAME_SOURCES, FRAME_DRAWS_NOTHING])?;
                let mut answer = Sources {
                    warnings: std::mem::take(&mut io.warnings),
                    ..Sources::default()
                };
                match kind {
                    FRAME_DRAWS_NOTHING => answer.draws_nothing = Some(clean(&bytes)?),
                    FRAME_SOURCES => {
                        for (index, line) in utf8(&bytes)?.lines().enumerate() {
                            if let Some(mut item) = LeftOut::parse(line) {
                                item.why = crate::onscreen::text(&item.why);
                                answer.left_out.push(item);
                            } else if let Some(item) = Differs::parse(line) {
                                answer.differs.push(item);
                            } else if let Some(item) = Shared::parse(line) {
                                answer.shared.push(item);
                            } else if let Some(why) =
                                DrawsNothing::parse(line).filter(|_| index == 0)
                            {
                                answer.draws_nothing = Some(crate::onscreen::text(&why));
                            } else {
                                return Err(Failure::Malformed);
                            }
                        }
                    }
                    _ => return Err(Failure::Malformed),
                }
                Ok(answer)
            },
        )
    }

    /// Ask about one absolute path. An unreadable file is a negative
    /// answer. A helper that stops before answering gives a failure.
    pub fn describe(&mut self, path: &Path) -> Result<Described, Failure> {
        self.ask(
            || check_path(path),
            |io, ()| {
                io.send(&DescribeAsk { path: path.into() }.encode())?;
                let (kind, bytes) = io.next(&[FRAME_DESCRIPTION, FRAME_NO_DESCRIPTION])?;
                match kind {
                    FRAME_DESCRIPTION => Description::decode(&bytes)
                        .map(Described::Font)
                        .map_err(|_| Failure::Malformed),
                    FRAME_NO_DESCRIPTION => Ok(Described::NotAFont(clean(&bytes)?)),
                    _ => Err(Failure::Malformed),
                }
            },
        )
    }
}
