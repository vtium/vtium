//! The mouse arrow under a spatial filter that moves pixels, on Mesa's
//! llvmpipe: the packaged curvature shader at its strongest bend, over a
//! grid of cells each in a color of its own. The pointer decides who
//! draws the arrow as a display with a cursor plane decides it, and the
//! test reads the frame the GPU path presents. The cell the person sees
//! under the arrow's hotspot is then the cell the hit test gives for the
//! pointer's place, and a move of the arrow under the still look draws
//! what a fresh frame with the arrow at its new place draws.
//!
//! References:
//! - ADR-1304 D7: a look holding any filter, a spatial one included, draws the arrow into the frame, off the cursor plane.
//! - ADR-1303 D5: a step that bends the picture bends the pointer with the cell it selects, and a step that reads other pixels makes every present whole.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]

use std::io;
use std::path::Path;
use std::sync::Arc;

use vtium_font::{Font, Unifont};
use vtium_platform::display::DisplayId;
use vtium_render::filter::Fixed;
use vtium_render::gpu::{Chain, Config, DrawTarget, Gl, Param, Piece, Pipeline, Size, Spatial};
use vtium_render::{Arrow, Config as RenderConfig, DrawState, Renderer};
use vtium_settings::vtlook::{PACKAGE_SHADERS, SHADER_SUFFIX, Value, read_shader};
use vtium_term::{Age, Terminal};

use super::{PlatformGl, platform};
use crate::head::pointer::cell_at;
use crate::pointer::{Plane, Pointer};
use crate::pointer_file::Store;

/// The display: 20 cells of unifont at 32 pixels across and 6 down,
/// with no border.
const SIZE: Size = Size::new(320, 192);

/// The pointer's tip, in the grid's pixels: in cell 1 of row 0, near the
/// top left corner, where the bend moves the picture farther than a cell.
const TIP: (u32, u32) = (20, 20);

/// The color of the cell at `col`, `row`, each unlike its neighbours'
/// and far from the arrow's white and black.
fn color(col: usize, row: usize) -> [u8; 3] {
    let (col, row) = (u8::try_from(col).unwrap(), u8::try_from(row).unwrap());
    [40 + col * 10, 40 + row * 30, 128]
}

/// A terminal of 20 by 6 blank cells, each in its own color, with the
/// cursor hidden.
fn cells() -> Terminal {
    let mut term = Terminal::new(20, 6, 0);
    let mut bytes = b"\x1b[?25l".to_vec();
    for row in 0..6 {
        bytes.extend(format!("\x1b[{};1H", row + 1).bytes());
        for col in 0..20 {
            let [r, g, b] = color(col, row);
            bytes.extend(format!("\x1b[48;2;{r};{g};{b}m ").bytes());
        }
    }
    let mut rest = &bytes[..];
    while !rest.is_empty() {
        let taken = term.input(rest);
        assert!(taken > 0, "the terminal stopped taking input");
        rest = &rest[taken..];
    }
    term
}

/// The packaged curvature shader, bent as far as its parameters go, 0.1
/// each way, with no vignette, so each cell keeps its color.
fn curvature() -> Spatial {
    let text = include_str!("../../install/shaders/curvature.vtshader");
    let file = Path::new(PACKAGE_SHADERS).join(format!("curvature{SHADER_SUFFIX}"));
    let shader = read_shader("curvature", &file, text.as_bytes()).unwrap();
    let tenth = Fixed::of(0, 1000);
    let values = [
        ("horizontal", Value::Number(tenth)),
        ("vertical", Value::Number(tenth)),
        ("vignette", Value::Number(Fixed::of(0, 0))),
    ];
    let reach = shader
        .reach
        .pixels(&values, SIZE.width, SIZE.height)
        .unwrap();
    let params = vec![
        ("horizontal".to_owned(), Param::Number(0.1)),
        ("vertical".to_owned(), Param::Number(0.1)),
        ("vignette".to_owned(), Param::Number(0.0)),
    ];
    let piece = Piece::new(
        "curvature",
        Arc::from(shader.source.as_str()),
        reach,
        shader.reads,
        params,
    )
    .unwrap();
    Spatial::Chain(Chain::new(vec![piece]).unwrap())
}

fn llvmpipe() -> platform::Context {
    match platform::Context::software() {
        Ok(gl) => {
            assert!(gl.renderer().contains("llvmpipe"), "{}", gl.renderer());
            gl
        }
        Err(e) => panic!(
            "{e}. The GPU path's tests draw on Mesa's llvmpipe through EGL: install \
             libegl1, libegl-mesa0 and libgl1-mesa-dri (Debian, Ubuntu) or mesa (Arch)"
        ),
    }
}

/// A cursor plane that takes any arrow.
#[derive(Default)]
struct Takes {
    arrow: Option<Arrow>,
}

impl Plane for Takes {
    fn set_up(&mut self, _: DisplayId, arrow: &Arrow) -> io::Result<()> {
        self.arrow = Some(arrow.clone());
        Ok(())
    }
    fn show(&mut self, _: DisplayId, _: (i32, i32)) -> io::Result<()> {
        Ok(())
    }
    fn hide(&mut self, _: DisplayId) {}
    fn holds(&self, _: DisplayId) -> bool {
        self.arrow.is_some()
    }
    fn display_name(&self, _: DisplayId) -> String {
        "DP-1".to_owned()
    }
}

/// A renderer, a pipeline under `spatial` and the GL they draw with.
struct Display {
    gl: PlatformGl,
    renderer: Renderer<Unifont>,
    pipeline: Pipeline,
    target: DrawTarget,
}

impl Display {
    fn new(spatial: &Spatial) -> Display {
        let mut gl = PlatformGl::new(llvmpipe());
        let renderer = Renderer::new(
            Font::new(Unifont::new(32)),
            SIZE.width,
            SIZE.height,
            RenderConfig::default(),
        );
        let config = Config {
            spatial: spatial.clone(),
            ..Config::default()
        };
        let mut pipeline = Pipeline::new(&mut gl, SIZE, config).unwrap();
        let notes = pipeline.take_notes();
        assert_eq!(pipeline.spatial(), spatial, "{notes:?}");
        let target = gl.create_buffer(SIZE).unwrap();
        Display {
            gl,
            renderer,
            pipeline,
            target,
        }
    }

    /// Draws `term`'s changes since `since` into the buffer, which holds
    /// the frame drawn `age` frames ago, 0 for none, with the pointer's
    /// tip at `pointer`, and gives the buffer's RGBA bytes.
    fn draw(
        &mut self,
        term: &Terminal,
        since: Age,
        age: u32,
        pointer: Option<(u32, u32)>,
    ) -> Vec<u8> {
        let state = DrawState {
            background: term.palette().bg(),
            pointer,
            ..DrawState::default()
        };
        let frame = term.screen().frame(term.palette(), since);
        self.renderer
            .draw_gpu(
                &mut self.gl,
                &mut self.pipeline,
                &frame,
                &self.target,
                age,
                &state,
                &[],
            )
            .unwrap();
        let mut out = vec![0u8; (SIZE.width * SIZE.height * 4) as usize];
        self.gl.read(&self.target, SIZE.rect(), &mut out).unwrap();
        out
    }

    fn free(mut self) {
        self.gl.free_target(self.target).unwrap();
        self.pipeline.free(&mut self.gl).unwrap();
    }
}

/// The cell whose color is nearest the pixel at `x`, `y` of `frame`.
fn seen(frame: &[u8], (x, y): (u32, u32)) -> (usize, usize) {
    let i = ((y * SIZE.width + x) * 4) as usize;
    let p = &frame[i..i + 3];
    let far = |c: [u8; 3]| -> u32 {
        c.iter()
            .zip(p)
            .map(|(&a, &b)| u32::from(a.abs_diff(b)).pow(2))
            .sum()
    };
    (0..6)
        .flat_map(|row| (0..20).map(move |col| (col, row)))
        .min_by_key(|&(col, row)| far(color(col, row)))
        .unwrap()
}

/// The arrow's hotspot as `with` shows it beside `bare`, the same frame
/// with no arrow: the topmost of the pixels that differ, and the
/// leftmost of those, the tip of an arrow that points up and left.
fn hotspot(with: &[u8], bare: &[u8]) -> (u32, u32) {
    (0..SIZE.height)
        .flat_map(|y| (0..SIZE.width).map(move |x| (x, y)))
        .find(|&(x, y)| {
            let i = ((y * SIZE.width + x) * 4) as usize;
            with[i..i + 3] != bare[i..i + 3]
        })
        .unwrap_or_else(|| panic!("the frame shows no arrow"))
}

// Under curvature, the cell the person sees under the arrow's hotspot is
// the cell the hit test gives for the pointer's place. The pointer
// decides who draws the arrow as a display with a cursor plane decides,
// told that the display's pipeline draws a chain: the look takes the
// arrow into the frame, where the bend moves it with the cell under its
// tip. On the cursor plane, the arrow would show at the grid's pixel
// unbent, over the cell the bend moved there, which is another.
#[test]
fn the_cell_seen_under_the_arrow_is_the_cell_the_pointer_acts_on_under_curvature() {
    let term = cells();
    let spatial = curvature();
    let mut display = Display::new(&spatial);
    let (mut pointer, mut plane) = (Pointer::default(), Takes::default());
    let mut arrow = display.renderer.arrow().clone();
    let shape = display.renderer.pointer_shape();
    let chain = *display.pipeline.spatial() != Spatial::None;
    pointer.follow(
        &mut display.renderer,
        &mut arrow,
        shape,
        &Store::default(),
        chain,
    );
    let drawn = pointer.before_draw(&mut plane, DisplayId(1), &arrow, Some(TIP));
    let bare = display.draw(&term, Age::NEVER, 0, None);
    let grid = display.renderer.grid_size();
    let cell = display.renderer.cell_rect(grid, 0, 0).unwrap();
    let acted = cell_at(TIP, (cell.width, cell.height), grid);
    let at = display.renderer.pointer_at(TIP).unwrap();
    let at = (u32::try_from(at.0).unwrap(), u32::try_from(at.1).unwrap());
    let under = match drawn {
        Some(tip) => {
            let with = display.draw(&term, Age::NEVER, 0, Some(tip));
            let spot = hotspot(&with, &bare);
            assert_ne!(spot, at, "the bend moves the arrow");
            seen(&bare, spot)
        }
        // the plane shows the hotspot on the display's pixel `at`
        None => seen(&bare, at),
    };
    assert_eq!(under, acted, "seen under the arrow, and acted on");
    // the premises: the tip is in cell 1 of row 0, and at the tip's own
    // pixel the bend shows another cell
    assert_eq!(acted, (1, 0));
    assert_ne!(
        seen(&bare, at),
        acted,
        "the bend moves no cell past the tip"
    );
    display.free();
}

// A move of the arrow under a still curvature draws the frame a fresh
// draw with the arrow at its new place draws: the bend reads around each
// pixel, so the present that follows the move is whole, and no copy of
// the arrow stays at its old place.
#[test]
fn a_move_of_the_arrow_under_a_still_curvature_draws_the_fresh_frame() {
    let mut term = cells();
    let spatial = curvature();
    let mut moved = Display::new(&spatial);
    moved.draw(&term, Age::NEVER, 0, Some(TIP));
    let since = term.screen_mut().checkpoint();
    // from near the top left corner to near the bottom right one, where
    // the bend moves the arrow inward of the rectangle it is drawn in
    let to = (290, 150);
    let after = moved.draw(&term, since, 1, Some(to));
    let mut fresh = Display::new(&spatial);
    let want = fresh.draw(&term, Age::NEVER, 0, Some(to));
    let differ = (0..SIZE.height)
        .flat_map(|y| (0..SIZE.width).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let i = ((y * SIZE.width + x) * 4) as usize;
            after[i..i + 3] != want[i..i + 3]
        })
        .count();
    assert_eq!(differ, 0, "pixels the move left unlike a fresh frame");
    moved.free();
    fresh.free();
}
