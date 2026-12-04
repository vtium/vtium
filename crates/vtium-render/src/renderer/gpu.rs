//! The renderer on the GPU path (ADR-1303): the same front end as the CPU
//! path decides what a frame draws, in the display's pixels, and
//! [`GpuBack`] maps it into the upright frame's clears and quads, which the
//! pipeline composes and presents turned. The renderer's own record stays
//! in the display's pixels on both paths, so a frame of either path follows
//! a frame of the other.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use vtium_font::Face;
use vtium_term::{Frame, Move};

use super::layout::Grid;
use super::{DrawState, Drawn, Renderer, Stats, sorted};
use crate::blend::pixel;
use crate::cache::Budgets;
use crate::deco::Sprites;
use crate::gpu::compose::{GpuBack, Shift, receiving};
use crate::gpu::glyphs::Spec;
#[cfg(feature = "images")]
use crate::gpu::pictures::Shown;
use crate::gpu::turn::Turn;
use crate::gpu::{ArrowAt, DrawTarget, Error, ErrorKind, Gl, Pipeline, Size, Work};
use crate::link_row::LinkRow;
use crate::mono::{self, Depth, Fallback};
use crate::notice::Placed;
use crate::renderer::Back;
use crate::target::Rect;
use crate::words;

/// The next renderer's id: it tells the GPU path's glyphs whose font drew
/// them and which history they follow, and never reaches a pixel.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// What the GPU path keeps of a renderer's.
#[derive(Debug)]
pub(super) struct State {
    /// The glyph cache's budgets, which the GPU path's pools share.
    budgets: Budgets,
    /// The decoration sprites upright, which the GPU path's cells read.
    sprites: Sprites,
    /// Whose glyphs a pipeline holds. A new id makes the pipeline replace
    /// them and compose its next frame whole.
    id: u64,
    /// Characters the GPU path's glyphs forget on its next frame.
    forget: Vec<char>,
    /// The moves of rows the frame being planned applies, oldest first,
    /// when the pipeline's upright frame moves the rows it holds.
    steps: Vec<Move>,
    /// The areas of the display where the last frame drew notices and the
    /// focus mark, whose pixels a move of rows carries with the rows.
    overlays: Vec<Rect>,
    /// Whether the frame being drawn applied every move of rows its scroll
    /// record holds, and so reads which cells still differ after them.
    after_moves: bool,
    /// The moves the frame being drawn applied, oldest first: the grid's
    /// top and bottom rows of each and the rows it moved up, or down when
    /// negative.
    moved: Vec<(usize, usize, i64)>,
    /// Whether the last frame drew the hovered link's row or the link
    /// labels over the screen's cells.
    decorated: bool,
    /// The slide's lag the next frame shows, in the display's pixels along
    /// the rows, while smooth scrolling is on for the display; `None` while
    /// it is off.
    #[cfg(feature = "smooth-scroll")]
    slide: Option<i64>,
    /// The head's color table, which present's color step samples, with
    /// an id that tells a pipeline whether it holds the table already. It
    /// shares its nodes with the head's other holders of the table.
    #[cfg(feature = "filters")]
    table: Option<(u64, crate::filter::Table)>,
}

impl State {
    pub(super) fn new(budgets: Budgets, sprites: Sprites) -> State {
        State {
            budgets,
            sprites,
            id: next_id(),
            forget: Vec::new(),
            steps: Vec::new(),
            overlays: Vec::new(),
            after_moves: false,
            moved: Vec::new(),
            decorated: false,
            #[cfg(feature = "smooth-scroll")]
            slide: None,
            #[cfg(feature = "filters")]
            table: None,
        }
    }

    /// Whether the frame being drawn reads which cells still differ once
    /// it applied every move of rows.
    pub(super) fn after_moves(&self) -> bool {
        self.after_moves
    }

    /// Sets the color table present samples, `None` for none, with a new
    /// id, so the next frame hands it to the pipeline.
    #[cfg(feature = "filters")]
    pub(super) fn set_table(&mut self, table: Option<crate::filter::Table>) {
        self.table = table.map(|t| (next_id(), t));
    }

    /// The font now draws each of `chars` differently.
    pub(super) fn forget(&mut self, chars: &[char]) {
        self.forget.extend_from_slice(chars);
    }

    /// This state, a turned renderer's, with `old`'s identity and the
    /// characters it had still to forget, so a pipeline that holds `old`'s
    /// glyphs keeps them. Its budgets and sprites are this state's own.
    pub(super) fn keeping_identity(self, old: State) -> State {
        State {
            id: old.id,
            forget: old.forget,
            decorated: old.decorated,
            #[cfg(feature = "filters")]
            table: old.table,
            ..self
        }
    }

    /// The font's lines changed: the upright `sprites` are made from the
    /// new ones, and a fresh id makes the next GPU frame replace the
    /// pipeline's glyphs and sprites and compose whole.
    pub(super) fn lines_changed(&mut self, sprites: Sprites) {
        self.sprites = sprites;
        self.forget.clear();
        self.id = next_id();
    }

    /// The CPU path drew a frame: the renderer's history moved on while
    /// the pipeline's upright frame did not. A fresh id makes the next GPU
    /// frame replace the glyphs and compose whole, so nothing is left to
    /// forget.
    pub(super) fn drew_on_cpu(&mut self) {
        self.forget.clear();
        self.id = next_id();
    }
}

impl<F: Face> Renderer<F> {
    /// Sets the slide the GPU path's next frames show: `Some(lag)` while
    /// smooth scrolling is on for the display, the lag in the display's
    /// pixels along the rows, positive while the text shows below its
    /// place; `None` while it is off. A frame on the GPU path then keeps
    /// the ring of the grid's drawn rows and draws the grid's area from it,
    /// moved by the lag.
    ///
    /// References:
    /// - ADR-1310 D2, "The offset is the renderer's": the binary reads the lag in the turn that takes the snapshot.
    /// - ADR-1310 D5: the row slot on the GPU path.
    #[cfg(feature = "smooth-scroll")]
    pub fn set_slide(&mut self, slide: Option<i64>) {
        self.gpu.slide = slide;
    }

    /// Draws `frame` on the GPU path (ADR-1303): composes what changed into
    /// `pipeline`'s upright frame through the same front end as
    /// [`Renderer::draw`], with `overlays`, the console's notices and focus
    /// mark, over it, and presents into `target`, the display's buffer `age`
    /// frames old, what that buffer lacks. Gives the rectangles of the
    /// buffer it drew and the frame's figures, as [`Renderer::draw`] does.
    ///
    /// A notice the last frame drew and this one does not, or draws
    /// changed, has the cells beneath it drawn again. The renderer draws
    /// the whole picture when the pipeline composes its upright frame
    /// whole: when it is new, after a failed frame, for a new border color,
    /// after a turn, or after another renderer's frame, or a frame of the
    /// CPU path's, went between. The pipeline takes this renderer's
    /// orientation ([`Pipeline::turn`]). A 1-bit display, which needs
    /// present's depth reduction, is refused until it is built.
    ///
    /// A frame that fails leaves the pipeline to compose its next frame
    /// whole, and the error says what failed, for the head to sort
    /// (ADR-1303 D9). A frame that fails after the renderer planned it also
    /// makes the renderer forget its history, since that history already
    /// records the failed frame's changes as drawn: the next frame draws
    /// every cell and the border, and so does the first later frame into
    /// each other buffer.
    #[expect(
        clippy::disallowed_methods,
        reason = "the render timer's CPU time per frame"
    )]
    #[expect(
        clippy::too_many_arguments,
        reason = "the CPU path's draw and the GPU's context, pipeline and notices"
    )]
    pub fn draw_gpu<G: Gl>(
        &mut self,
        gl: &mut G,
        pipeline: &mut Pipeline,
        frame: &Frame<'_>,
        target: &DrawTarget,
        age: u32,
        state: &DrawState,
        overlays: &[Placed],
    ) -> Result<Drawn<'_>, Error> {
        let start = Instant::now();
        if self.config.depth == Depth::One {
            return Err(Error::new(ErrorKind::Misuse, words::NO_ONE_BIT));
        }
        let display = Size::new(self.layout.width, self.layout.height);
        if pipeline.size() != display || target.size() != display {
            return Err(Error::new(ErrorKind::Misuse, words::NOT_RENDERER_DISPLAY));
        }
        let turn = Turn::new(self.config.orientation, display);
        pipeline.turn(gl, turn.orientation)?;
        // the color slot takes the head's color table, which uploads only
        // when the table changed
        #[cfg(feature = "filters")]
        pipeline.set_color_table(gl, self.gpu.table.as_ref().map(|(id, t)| (*id, t)))?;
        let border = pixel(mono::border(self.config.depth, state.background));
        // the row slot needs the upright frame in one tile, as the move pass
        // does, and a ring the GPU can make; else the display does not slide
        #[cfg(feature = "smooth-scroll")]
        let slot = self
            .slot(frame, turn)
            .filter(|s| pipeline.moves_rows() && s.fits(&gl.limits()));
        #[cfg(feature = "smooth-scroll")]
        pipeline.ready_slot(slot.as_ref());
        let begun = pipeline.begin(gl, &self.gpu_spec(), border, overlays)?;
        for r in begun.gone {
            self.redraw_area(turn.down(r));
        }
        let moves = !begun.whole && pipeline.moves_rows();
        self.take_gpu_moves(frame, moves, &pipeline.overlays_drawn(), turn);
        // the upright frame holds the last frame composed, unless the
        // pipeline composes it whole
        let plan = self.plan(frame, if begun.whole { 0 } else { 1 }, state);
        let shifts = self.shifts(&plan.grid, turn);
        let glyphs = match pipeline.glyphs() {
            Ok(glyphs) => glyphs,
            Err(e) => return Err(self.failed_after_plan(e)),
        };
        glyphs.forget(&sorted(&core::mem::take(&mut self.gpu.forget)));
        // the reaches are read as the CPU path reads them (Renderer::draw)
        let reaching = glyphs.reaching();
        if reaching && !self.reaches_kept {
            self.relearn_reaches();
        }
        glyphs.begin_ink(plan.grid.cols, plan.grid.rows);
        let mut back = GpuBack::new(gl, &mut *glyphs, turn);
        let mut counts = self.paint(&plan, frame, state, &mut back);
        if !reaching && back.reaching(&self.compose) {
            // the first glyph whose ink passes its cells: the frame is
            // drawn again, whole, with every reach read
            self.relearn_reaches();
            back.restart();
            counts = self.paint(&plan, frame, state, &mut back);
        }
        #[cfg(feature = "images")]
        let (text, tints, marks) = (back.text, back.tints, back.marks);
        #[cfg(feature = "images")]
        let shown = self.shown(turn, back.picture_rects);
        let (clear, cells, bars, mut error) = (back.clear, back.cells, back.bars, back.error);
        // the neighbours named as sources of ink take the reach each cell
        // has once the whole frame is scanned, and the jobs that receive
        // their ink the display lines it reaches
        let reach = |k: usize, r: usize| self.sent_reach(k, r);
        #[cfg(not(feature = "images"))]
        let lists = [&cells];
        #[cfg(feature = "images")]
        let lists = [&cells, &text, &marks];
        let cell = glyphs.cell();
        let jobs = lists
            .into_iter()
            .flatten()
            .flat_map(|c| &c.quads)
            .filter_map(|q| receiving(q, cell));
        glyphs.settle_ink(reach, jobs);
        if error.is_none()
            && let Err(e) = glyphs.ink_upload(gl)
        {
            error = Some(e);
        }
        glyphs.end_frame();
        let uploads = glyphs.take_uploads();
        let gpu_counts = glyphs.take_counts();
        let missing = glyphs.take_missing();
        let drawn = self.finish(&plan, counts, missing, start);
        // the bands the rows moved in changed whole, beside the cells drawn
        let changed: Vec<_> = drawn
            .damage
            .iter()
            .map(|&r| turn.up(r))
            .chain(shifts.iter().map(|s| s.band))
            .collect();
        let stats = drawn.stats;
        if let Some(e) = error {
            pipeline.redraw_whole();
            return Err(self.failed_after_plan(e));
        }
        let work = Work {
            border,
            clear: &clear,
            changed: &changed,
            arrow: plan.pointer.map(|p| {
                let at = turn.up_area(p.at);
                ArrowAt {
                    image: &self.upright_arrow,
                    x: at.x,
                    y: at.y,
                }
            }),
            overlays,
            cells: &cells,
            uploads,
            #[cfg(feature = "images")]
            pictures: &shown,
            #[cfg(feature = "images")]
            text: &text,
            #[cfg(feature = "images")]
            tints: &tints,
            #[cfg(feature = "images")]
            marks: &marks,
            bars: &bars,
            shifts: &shifts,
            #[cfg(feature = "smooth-scroll")]
            slot,
        };
        let damage = match pipeline.frame(gl, &work, target, age) {
            Ok(damage) => damage,
            Err(e) => return Err(self.failed_after_plan(e)),
        };
        Ok(Drawn {
            damage: self.cells.set_damage(damage),
            stats: Stats {
                misses: gpu_counts.misses,
                uncached: gpu_counts.uncached,
                ..stats
            },
        })
    }

    /// Takes the moves of rows that `frame`'s scroll record holds since
    /// this renderer's last frame, for the frame being planned to apply,
    /// when `moves` says the pipeline's upright frame can move the rows it
    /// holds, and `overlays`, the areas of the upright frame where the last
    /// frame drew notices, turned onto the display by `turn`.
    ///
    /// The frame moves nothing, and composes every moved row again at its
    /// place, when the record cannot say how the rows moved, when a move
    /// lies off the screen, and when the hovered link's row or the link
    /// labels, which stand at places on the screen, lie over the cells now
    /// or did in the last frame.
    ///
    /// References:
    /// - ADR-1310 D2, "Moves of a range of rows": the log of moves beside the count, oldest first.
    /// - ADR-1310 D5, "The move pass": the GPU path moves the rows it already composed.
    fn take_gpu_moves(&mut self, frame: &Frame<'_>, moves: bool, overlays: &[Rect], turn: Turn) {
        let screen = self.layout.grid_for(frame);
        let decorated = LinkRow::new(frame, screen.cols, screen.rows).is_some();
        let was = core::mem::replace(&mut self.gpu.decorated, decorated);
        let mut steps = core::mem::take(&mut self.gpu.steps);
        steps.clear();
        self.gpu.overlays.clear();
        if moves
            && !decorated
            && !was
            && let Some(record) = frame.moves()
        {
            steps.extend(record.filter(|m| m.n != 0));
            if steps
                .iter()
                .any(|m| m.top > m.bottom || m.bottom >= screen.rows)
            {
                steps.clear();
            }
        }
        if !steps.is_empty() {
            self.gpu
                .overlays
                .extend(overlays.iter().map(|&r| turn.down(r)));
        }
        self.gpu.steps = steps;
    }

    /// Applies the moves [`Renderer::take_gpu_moves`] took to the renderer's
    /// record of drawn cells, for the frame being planned on the grid `g`,
    /// unless the frame draws the whole picture (`reset`). What lies over
    /// the rows at places on the screen, the arrow, the notices and the
    /// areas other code drew over, has its cells stamped before the moves,
    /// so the stamps go with the pixels it left on the lines, and the
    /// notices' cells are stamped again at their places after them.
    pub(super) fn apply_moves(&mut self, g: &Grid, reset: bool) {
        self.gpu.after_moves = false;
        self.gpu.moved.clear();
        let steps = core::mem::take(&mut self.gpu.steps);
        let overlays = core::mem::take(&mut self.gpu.overlays);
        if !reset && !steps.is_empty() {
            self.touched.extend(overlays.iter().copied());
            for area in core::mem::take(&mut self.touched) {
                self.stamp_area(g, area);
            }
            if let Some(p) = self.pointer.take() {
                self.stamp_pointer(&p);
            }
            #[cfg(feature = "scroll-pan")]
            let above = g.above;
            #[cfg(not(feature = "scroll-pan"))]
            let above = 0;
            for m in &steps {
                let rows = (m.top.saturating_add(above), m.bottom.saturating_add(above));
                let n = i64::try_from(m.n).unwrap_or(0);
                self.move_lines(g, rows, n);
                self.gpu.moved.push((rows.0, rows.1, n));
            }
            self.touched.extend(overlays);
            self.gpu.after_moves = true;
        }
        self.gpu.steps = steps;
        self.gpu.steps.clear();
    }

    /// The moves the frame applied as moves of the upright frame's pixels:
    /// for each, the band of the upright frame its rows lie in and how far
    /// their pixels move, a whole number of the cell's lines. A move that
    /// brings in every row of its range moves no pixel.
    fn shifts(&self, g: &Grid, turn: Turn) -> Vec<Shift> {
        self.gpu
            .moved
            .iter()
            .filter_map(|&(top, bottom, n)| {
                let rows = bottom.saturating_sub(top).saturating_add(1);
                let step = usize::try_from(n.unsigned_abs()).unwrap_or(usize::MAX);
                if step >= rows {
                    return None;
                }
                let band = turn.up(self.layout.rows_rect(g, (top, bottom.saturating_add(1)))?);
                let by = n.saturating_mul(self.layout.ch).saturating_neg();
                Some(Shift {
                    band,
                    by: i32::try_from(by).ok()?,
                })
            })
            .collect()
    }

    /// The row slot's work for `frame` while smooth scrolling is on for the
    /// display, in the upright frame that `turn` turns: the grid's columns
    /// along the whole frame, where the grid's first row starts, the lag,
    /// and how many rows the whole screen's lines moved since this
    /// renderer's last frame. `None` while smooth scrolling is off, and for
    /// a grid with no cell.
    ///
    /// References:
    /// - ADR-1310 D4: only the grid's area slides; the border, the pointer and the notices stay.
    /// - ADR-1310 D10, "Every build": the rows slide through the spare lines.
    #[cfg(feature = "smooth-scroll")]
    fn slot(&self, frame: &Frame<'_>, turn: Turn) -> Option<crate::gpu::compose::Slot> {
        let lag = self.gpu.slide?;
        let l = &self.layout;
        let g = l.grid_for(frame);
        if g.cols == 0 || g.rows == 0 {
            return None;
        }
        let rows = crate::compose::int(g.rows);
        let cols = crate::compose::int(g.cols);
        let area = turn.up_area(l.area(
            &g,
            0,
            0,
            cols.saturating_mul(l.cw),
            rows.saturating_mul(l.ch),
        ));
        let size = turn.upright();
        let width = i64::from(size.width);
        let (x0, x1) = (area.x.clamp(0, width), area.right().clamp(0, width));
        let side = |v: i64| u32::try_from(v).unwrap_or(0);
        if x1 <= x0 {
            return None;
        }
        Some(crate::gpu::compose::Slot {
            band: Rect {
                x: side(x0),
                y: 0,
                width: side(x1.saturating_sub(x0)),
                height: size.height,
            },
            top: area.y,
            rows: g.rows,
            height: side(l.ch),
            lag,
            scrolled: frame.scrolled().and_then(|n| i64::try_from(n).ok()),
        })
    }

    /// A frame failed after its plan stamped its changes into the
    /// renderer's history, though no buffer shows them: the renderer
    /// forgets its history ([`Renderer::forget_history`]). Gives `e` back.
    fn failed_after_plan(&mut self, e: Error) -> Error {
        self.forget_history();
        e
    }

    /// The frame's pictures for slot 1, in draw order, in the upright
    /// frame, each with `rects`, where the frame draws it. Every picture the
    /// frame shows is here, so slot 1 keeps its textures from eviction.
    #[cfg(feature = "images")]
    fn shown(&self, turn: Turn, mut rects: Vec<Vec<crate::target::Rect>>) -> Vec<Shown> {
        rects.resize_with(self.compose.pictures.pics().len(), Vec::new);
        self.compose
            .pictures
            .pics()
            .iter()
            .zip(rects)
            .map(|(p, rects)| {
                let at = turn.up_area(p.rect());
                Shown {
                    key: p.key(),
                    pixels: p.pixels().clone(),
                    x: at.x,
                    y: at.y,
                    opaque: p.opaque(),
                    above: p.layer() == vtium_image::Layer::AboveText,
                    rects,
                }
            })
            .collect()
    }

    /// What the GPU path's glyphs need of this renderer.
    fn gpu_spec(&self) -> Spec<'_> {
        Spec {
            owner: self.gpu.id,
            budgets: self.gpu.budgets,
            storage: self.config.storage,
            fallback: Fallback::new(self.config.depth, self.font.cell()),
            cell: Size::new(
                u32::try_from(self.layout.cw).unwrap_or(1),
                u32::try_from(self.layout.ch).unwrap_or(1),
            ),
            sprites: &self.gpu.sprites,
            bound: self.bound,
        }
    }
}
