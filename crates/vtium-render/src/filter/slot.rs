//! The CPU path's filter slot: a target that runs each pixel it writes
//! through the head's spatial filters that the CPU path draws, then looks
//! it up in the head's color table, then writes it on.
//!
//! The slot sits on the renderer's last write to the display's buffer,
//! after the pointer is blended over the frame and before a 1-bit
//! display's cut, so the border, the cells and the pointer all pass
//! through it. vtium's notices and the focus mark reach the buffer through
//! the same slot. The spatial filters come before the table, as the GPU
//! path runs its spatial step before its color step. They read each
//! pixel's place, which the slot knows from the run's place on the display
//! and the display's turn. Without filters or a table the slot writes each
//! run through as it is.
//!
//! References:
//! - ADR-1303 D4: where the color slot sits on the CPU path.
//! - ADR-1303 D6: the spatial step comes before the color step.
//! - ADR-1304 D2: each pixel the CPU path writes is looked up in the table.
//! - ADR-1304 D3, the maintainer's decision of 2026-11-30: the CPU path runs scanlines and the mask on its last write, in the vtlook's order and before the table's lookup.

use super::Lookup;
use super::spatial::{self, CpuSpatial};
use crate::target::{Orientation, Target};

/// The spatial filters a slot runs, and where its pixels lie: the
/// display's size and its turn, which give each display pixel's place in
/// the upright frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spatial<'a> {
    pub(crate) filters: &'a [CpuSpatial],
    pub(crate) size: (u32, u32),
    pub(crate) orientation: Orientation,
}

/// A target that writes each run through `spatial`'s filters and then
/// `lookup`, when there are any, into `target`. `line` holds the changed
/// run.
pub(crate) struct Colored<'a, T: Target + ?Sized> {
    target: &'a mut T,
    lookup: Option<&'a mut Lookup>,
    spatial: Spatial<'a>,
    line: &'a mut Vec<u32>,
}

impl<'a, T: Target + ?Sized> Colored<'a, T> {
    pub(crate) fn new(
        target: &'a mut T,
        lookup: Option<&'a mut Lookup>,
        spatial: Spatial<'a>,
        line: &'a mut Vec<u32>,
    ) -> Self {
        Colored {
            target,
            lookup,
            spatial,
            line,
        }
    }
}

impl<T: Target + ?Sized> Target for Colored<'_, T> {
    fn write(&mut self, x: u32, y: u32, pixels: &[u32]) {
        let filters = self.spatial.filters;
        if filters.is_empty() && self.lookup.is_none() {
            return self.target.write(x, y, pixels);
        }
        self.line.clear();
        self.line.extend_from_slice(pixels);
        if !filters.is_empty() {
            let (size, turn) = (self.spatial.size, self.spatial.orientation);
            let mut px = x;
            for p in self.line.iter_mut() {
                let upright = spatial::upright(turn, size, px, y);
                *p = spatial::run(filters, *p, upright, (px, y));
                px = px.saturating_add(1);
            }
        }
        if let Some(lookup) = self.lookup.as_deref_mut() {
            lookup.map_all(self.line);
        }
        self.target.write(x, y, self.line);
    }
}
