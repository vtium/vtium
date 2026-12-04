//! What tier 2's screens drawn while the grid slides should show: each
//! frame built by tier 2's own model of the slide from the CPU path's
//! drawings of the same screen at rest.
//!
//! A frame at rest is the CPU path's drawing of the screen: the first
//! part alone before the frame that feeds the second part, and both parts
//! from that frame on. A frame with a lag after a line feed on the bottom
//! row shows, across the grid's columns, the screen after the line feed
//! moved down by the lag, and above it the bottom of the row the line feed
//! took off the screen, read from the drawing before it. A line that row
//! does not reach shows what the drawing at rest shows there, the spare
//! line's border color. The columns beside the grid show the drawing at
//! rest. The model covers one line feed's slide, a lag from 0 to one row's
//! height, with the grid at the display's bottom, unturned.
//!
//! References:
//! - ADR-1310 D4: only the grid's area slides; the border stays.
//! - ADR-1310 D5: the row slot draws the grid's rows moved by the lag, and the rows that left the screen slide out of sight from the ring.
//! - ADR-1310 D10: the rows slide through the spare lines above the grid.

use vtium_font::{Face, Unifont};
use vtium_render::{Orientation, Placement};

use crate::clock;
use crate::draw::{self, FontKind, Screen};
use crate::ppm::Image;
use crate::screens::Slide;

/// Where the grid lies on a frame, in pixels: its columns, from `left` to
/// `right`, the line its first row starts on, and a row's height.
struct Grid {
    left: u32,
    right: u32,
    top: u32,
    row: u32,
}

/// The grid of `screen` on a frame `width` by `height`.
fn grid(screen: &Screen, (width, height): (u32, u32)) -> Result<Grid, String> {
    if screen.font != FontKind::Unifont {
        return Err(format!(
            "{}: the model of the slide draws unifont alone",
            screen.name
        ));
    }
    if screen.orientation != Orientation::Normal
        || !matches!(screen.placement, Placement::Bottom(_))
    {
        return Err(format!(
            "{}: the model of the slide takes an unturned grid at the display's bottom",
            screen.name
        ));
    }
    let cell = Unifont::new(16).cell();
    let (cw, ch) = (cell.width, cell.height);
    let cols = u32::try_from(screen.cols).map_err(|_| "too many columns")?;
    let rows = u32::try_from(screen.rows).map_err(|_| "too many rows")?;
    let (gw, gh) = (cols * cw, rows * ch);
    let (left, top) = vtium_render::grid_origin(
        screen.placement,
        screen.orientation,
        (width, height),
        (gw, gh),
    );
    Ok(Grid {
        left,
        right: left + gw,
        top,
        row: ch,
    })
}

/// The frame `lag` lines into the slide of a line feed on the bottom row:
/// `after`, the drawing at rest after the line feed, with the grid's
/// columns moved down by `lag` and the bottom of `before`'s first row
/// above them.
fn slid(before: &Image, after: &Image, g: &Grid, lag: u32) -> Image {
    let (w, h) = (after.width(), after.height());
    let px = |img: &Image, x: u32, y: u32| {
        let at = (y * w + x) as usize * 3;
        [img.rgb()[at], img.rgb()[at + 1], img.rgb()[at + 2]]
    };
    let mut rgb = after.rgb().to_vec();
    for y in 0..h {
        for x in g.left..g.right.min(w) {
            let shown = if y >= g.top + lag {
                px(after, x, y - lag)
            } else {
                // the line of `before`'s first row that lies here: that row
                // starts `row - lag` lines above the grid's top
                match (y + g.row).checked_sub(lag) {
                    Some(from) if from >= g.top => px(before, x, from),
                    _ => px(after, x, y),
                }
            };
            let at = (y * w + x) as usize * 3;
            rgb[at..at + 3].copy_from_slice(&shown);
        }
    }
    Image::new(w, h, rgb).expect("a frame of the drawing's own size")
}

/// What `screen` should show at each frame of `slide`, by the model, the
/// frames stacked by `clock::stack`, as the GPU path's drawing stacks
/// them.
pub fn expected(screen: &Screen, slide: &Slide) -> Result<Image, String> {
    let fed = slide.steps.iter().filter(|s| s.next).count();
    if screen.next.is_none() || fed != 1 {
        return Err(format!(
            "{}: the model of the slide takes one frame that feeds the second part, and {fed} do",
            screen.name
        ));
    }
    let before = draw::draw(&Screen {
        next: None,
        slide: None,
        ..*screen
    })?;
    let after = draw::draw(&Screen {
        slide: None,
        ..*screen
    })?;
    let g = grid(screen, (after.width(), after.height()))?;
    let mut fed = false;
    let frames = slide
        .steps
        .iter()
        .map(|s| {
            fed |= s.next;
            let lag = u32::try_from(s.lag)
                .ok()
                .filter(|&l| l <= g.row && (fed || l == 0))
                .ok_or_else(|| {
                    format!(
                        "{}: the model of the slide takes a lag from 0 to a row's {} lines after a line feed, and 0 before it, not {}",
                        screen.name, g.row, s.lag
                    )
                })?;
            Ok(match (fed, lag) {
                (false, _) => before.clone(),
                (true, 0) => after.clone(),
                (true, lag) => slid(&before, &after, &g, lag),
            })
        })
        .collect::<Result<Vec<Image>, String>>()?;
    clock::stack(&frames)
}
