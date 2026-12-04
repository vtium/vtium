//! The renderer's record of a move of rows whose pixels moved with them,
//! as the GPU path's move pass moves them inside the upright frame.

use vtium_font::Face;
use vtium_term::LineSize;

use super::Renderer;
use super::layout::Grid;

impl<F: Face> Renderer<F> {
    /// The grid's rows from `top` to `bottom` moved `n` rows up, or down
    /// when `n` is negative, with their pixels, while the rows outside them
    /// stayed. The renderer's record of drawn cells moves with them, and so
    /// do the rows' sizes, the cursor's last places inside the rows and the
    /// pictures drawn wholly inside them. The rows that come in at the
    /// range's other edge are drawn whole, and a picture that the range's
    /// edge cuts is drawn again where it now lies.
    ///
    /// What lies over the rows at places on the screen, such as the arrow
    /// or a notice, is the caller's: its cells are stamped before the move,
    /// so the stamps travel with the pixels it left on the lines.
    ///
    /// References:
    /// - ADR-1310 D5, "The move pass": the GPU path moves the rows it already composed, and composes only the rows that came in and the cells that changed.
    /// - ADR-1310 D6, "The copy applies moves": the record of drawn cells moves with the rows.
    pub(super) fn move_lines(&mut self, g: &Grid, (top, bottom): (usize, usize), n: i64) {
        if n == 0 || top > bottom || bottom >= g.rows {
            return;
        }
        // a picture the range's edge cuts is drawn again: its cells are
        // stamped before the cells' history moves, so the stamps go with
        // the lines that carry its pixels
        #[cfg(feature = "images")]
        {
            let cells = &mut self.cells;
            self.compose
                .pictures
                .move_rows((top, bottom), n, (g.cols, g.rows), |c, r| cells.stamp(c, r));
        }
        self.cells.move_rows((top, bottom), n);
        let shift = usize::try_from(n.unsigned_abs())
            .unwrap_or(usize::MAX)
            .min(bottom.saturating_sub(top).saturating_add(1));
        if let Some(sizes) = self.sizes.get_mut(top..bottom.saturating_add(1)) {
            let fresh = match n > 0 {
                true => {
                    sizes.rotate_left(shift);
                    sizes.len().saturating_sub(shift)..sizes.len()
                }
                false => {
                    sizes.rotate_right(shift);
                    0..shift
                }
            };
            if let Some(part) = sizes.get_mut(fresh) {
                part.fill(LineSize::Single);
            }
        }
        let moved = |at: Option<(usize, usize)>| {
            let (col, row) = at?;
            if row < top || row > bottom {
                return Some((col, row));
            }
            let row = i64::try_from(row).ok()?.checked_sub(n)?;
            let row = usize::try_from(row)
                .ok()
                .filter(|&r| r >= top && r <= bottom)?;
            Some((col, row))
        };
        self.cursor_at = moved(self.cursor_at);
        self.held_at = moved(self.held_at);
    }
}
