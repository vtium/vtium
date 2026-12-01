//! The GPU path drawing straight into a display's own buffer, lent as a
//! dma-buf: imported once for each buffer of the display's lease, with no
//! staging frame and nothing read back; a buffer the GPU cannot import, and
//! a frame that fails there, each go back undrawn.
//!
//! References:
//! - ADR-1401 D2, "The GPU path keeps no shadow either": the render thread draws straight into the display's GBM buffer.
//! - ADR-1303 D9: a buffer the render thread cannot import reaches its display through a staging copy, and a GL error drops the frame.

use vtium_platform::display::{DmaBuf, MODIFIER_INVALID, Plane};

use super::*;

/// XRGB8888, the format of each buffer a display makes for the GPU.
const XRGB8888: u32 = u32::from_le_bytes(*b"XR24");

/// A display that lends its own buffer as a dma-buf while it holds buffers
/// the GPU draws into, as a display asked for them does, and its buffer in
/// memory otherwise, `age` frames old under lease `lease`. An ask for the
/// other kind gives it new buffers under a new lease, 0 frames old. It
/// records the damage of each frame swapped and counts the tokens given
/// back unused.
struct Own {
    size: (u32, u32),
    gpu: bool,
    memory: Arc<Mutex<Vec<u8>>>,
    age: u32,
    lease: u64,
    swapped: Vec<Vec<Rect>>,
    unused: usize,
}

impl Own {
    fn new(size: (u32, u32)) -> Own {
        let bytes = usize::try_from(size.0.saturating_mul(size.1).saturating_mul(4)).unwrap();
        Own {
            size,
            gpu: true,
            memory: Arc::new(Mutex::new(vec![0; bytes])),
            age: 0,
            lease: 1,
            swapped: Vec::new(),
            unused: 0,
        }
    }
}

/// A dma-buf of `size` in XRGB8888, its one plane a descriptor of
/// /dev/null: a test's GPU stands a buffer in GL's memory in for it.
fn dma_buf((width, height): (u32, u32)) -> DmaBuf {
    let plane = Plane {
        fd: std::fs::File::open("/dev/null").unwrap().into(),
        offset: 0,
        stride: width.saturating_mul(4),
    };
    DmaBuf::new((width, height), XRGB8888, MODIFIER_INVALID, vec![plane]).unwrap()
}

impl Video for Own {
    fn backend(&self) -> &'static str {
        "own"
    }
    fn events(&mut self) -> Vec<Event> {
        Vec::new()
    }
    fn displays(&self) -> Vec<DisplayId> {
        Vec::new()
    }
    fn name(&self, _: DisplayId) -> String {
        String::new()
    }
    fn size(&self, _: DisplayId) -> Option<(u32, u32)> {
        Some(self.size)
    }
    fn refresh_mhz(&self, _: DisplayId) -> Option<u32> {
        None
    }
    fn lend(&mut self, id: DisplayId) -> Option<Token> {
        let token = if self.gpu {
            Token::new_dma_buf(id, self.age, Arc::new(dma_buf(self.size)))
        } else {
            let memory: Arc<Memory> = self.memory.clone();
            Token::new(
                id,
                self.size,
                self.size.0.saturating_mul(4),
                self.age,
                memory,
            )
        };
        Some(token.leased(self.lease))
    }
    fn give_back(&mut self, _: Token) {
        self.unused = self.unused.saturating_add(1);
    }
    fn swap(&mut self, _: Token, damage: &[Rect]) -> Result<Swapped, SwapError> {
        self.swapped.push(damage.to_vec());
        Ok(Swapped::Frame)
    }
    fn is_flipping(&self, _: DisplayId) -> bool {
        false
    }
    fn ready_for_frame(&self, _: DisplayId) -> bool {
        true
    }
    fn set_dpms(&mut self, _: DisplayId, _: Dpms) -> io::Result<()> {
        Ok(())
    }
    fn sleep(&mut self) {}
    fn wake_up(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn unblank(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn input(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn hotplug(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
    fn set_gpu_buffers(&mut self, _: DisplayId, on: bool) -> io::Result<()> {
        if self.gpu != on {
            self.gpu = on;
            self.lease = self.lease.saturating_add(1);
            self.age = 0;
        }
        Ok(())
    }
    fn gpu_buffers(&self, _: DisplayId) -> bool {
        self.gpu
    }
}

/// One display's terminal, view and buffers, kept from frame to frame,
/// as [`Shown`] keeps them, on a display that lends its own buffer.
struct Lending {
    term: Term,
    view: View,
    video: Own,
    key: (PathBuf, DisplayId),
}

impl Lending {
    /// Display `id` of `size`, showing a terminal of `grid` columns and
    /// rows.
    fn new(id: DisplayId, size: (u32, u32), grid: (usize, usize)) -> Lending {
        let face: crate::font::DisplayFace = Box::new(Unifont::new(16));
        Lending {
            term: Term::new(
                Terminal::new(grid.0, grid.1, 0),
                Sync::new(Duration::ZERO, 0),
                Blink::new(false),
                Rc::new(Instant::now),
            ),
            view: View::new(
                id,
                Font::new(face),
                size,
                None,
                Config::default(),
                false,
                crate::pointer_file::Store::default(),
            ),
            video: Own::new(size),
            key: (PathBuf::from("/dev/test"), id),
        }
    }

    /// The terminal takes `output`, and the job draws the screen into the
    /// display's buffer, lent as `age` frames old.
    fn job(&mut self, output: &[u8], age: u32) -> Job {
        assert_eq!(self.term.parse(output, &mut |_| {}), output.len());
        self.video.age = age;
        let hook: DrawHook = Arc::new(|| {});
        match self.view.prepare(
            &self.key,
            &mut self.term,
            &mut None,
            &mut self.video,
            &DrawState::default(),
            Some(&hook),
            &Instant::now,
        ) {
            Prepared::Job(job) => *job,
            Prepared::Later | Prepared::Nothing => panic!("a job"),
        }
    }

    /// The view takes back the drawing of the frame `composed`.
    fn back(&mut self, composed: Composed) {
        self.view.present(
            composed,
            &mut self.term,
            &mut self.video,
            true,
            &Instant::now,
        );
    }
}

/// `rgba`, RGBA rows read from GL, as the bytes of a display's buffer of
/// `0x00RRGGBB` pixels, as the CPU path writes them.
fn as_display(rgba: &[u8]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[r, g, b, _]| [b, g, r, 0])
        .collect()
}

/// The frames of the tests: the output the terminal takes, and the age
/// the display lends its buffer at.
const FRAMES: [(&[u8], u32); 3] = [
    (b"\x1b[31mstraight ", 0),
    (b"\x1b[42min", 1),
    (b"\x1b[0;7m it", 1),
];

const SIZE: (u32, u32) = (96, 16);
const GRID: (usize, usize) = (12, 1);

/// A painter on the test's GPU `gpu`, its head on the GPU path.
fn on_the_gpu_path(gpu: &Arc<TestGpu>) -> Painter {
    let mut painter =
        Painter::start("test", Some(GpuSource::Test(Arc::clone(gpu))), || {}).unwrap();
    assert_eq!(set_up(&mut painter), Path::Gpu);
    painter
}

// ADR-1401 D2: a display that lends its own buffer as a dma-buf is drawn
// straight into it on the GPU path, imported once for each buffer of the
// display's lease, with nothing read back; the buffer then holds what the
// CPU path draws, byte for byte, and a new lease frees the import of the
// old one
#[test]
fn a_display_that_lends_its_own_buffer_is_drawn_straight_into_it_with_nothing_read_back() {
    let gpu = Arc::new(TestGpu::default());
    let mut painter = on_the_gpu_path(&gpu);
    let mut own = Lending::new(DisplayId(0), SIZE, GRID);
    for (output, age) in FRAMES {
        let composed = one(&mut painter, own.job(output, age));
        assert_eq!(composed.straight, Some(true), "drawn straight into it");
        assert!(!composed.dropped());
        own.back(composed);
    }
    assert_eq!(gpu.imports.load(Ordering::SeqCst), 1, "imported once");
    assert_eq!(gpu.reads.load(Ordering::SeqCst), 0, "nothing read back");
    assert_eq!(gpu.drawn.load(Ordering::SeqCst), 3);
    assert_eq!(own.video.swapped.len(), 3, "each frame swapped");
    assert_eq!(own.video.unused, 0);
    assert!(
        as_display(&gpu.straight.lock().unwrap()) == on_the_cpu_path(SIZE, GRID, &FRAMES),
        "the buffer holds what the CPU path draws"
    );
    let targets = gpu.live.lock().unwrap().1;
    own.video.lease = own.video.lease.saturating_add(1);
    let composed = one(&mut painter, own.job(b"!", 0));
    assert_eq!(composed.straight, Some(true));
    own.back(composed);
    assert_eq!(gpu.imports.load(Ordering::SeqCst), 2, "the new lease's");
    assert_eq!(
        gpu.live.lock().unwrap().1,
        targets,
        "the old lease's import freed"
    );
    // buffers in memory again: the display's import goes and its staging
    // frame comes, one target for the other, so the display held no
    // staging frame while it lent its own buffers
    own.video.set_gpu_buffers(DisplayId(0), false).unwrap();
    let composed = one(&mut painter, own.job(b"?", 0));
    assert_eq!(composed.straight, Some(false), "through the copy");
    own.back(composed);
    assert!(gpu.reads.load(Ordering::SeqCst) > 0, "read back");
    assert_eq!(
        gpu.live.lock().unwrap().1,
        targets,
        "the import freed and the staging frame made"
    );
}

// ADR-1303 D9: a buffer the GPU cannot import is no failure of the GPU
// path: the frame goes back undrawn and says why, its token goes back
// unused, and the view draws again; once the display takes buffers in
// memory, the GPU path draws it through its staging copy, as the CPU
// path draws it
#[test]
fn a_buffer_the_gpu_cannot_import_goes_back_undrawn_and_the_display_takes_memory() {
    let gpu = Arc::new(TestGpu::default());
    gpu.refuse_import.store(true, Ordering::SeqCst);
    let mut painter = on_the_gpu_path(&gpu);
    let mut own = Lending::new(DisplayId(0), SIZE, GRID);
    let (output, age) = FRAMES[0];
    let composed = one(&mut painter, own.job(output, age));
    assert!(composed.unimported.is_some(), "it says why");
    assert!(composed.dropped(), "undrawn");
    assert!(composed.failed_gpu.is_none() && composed.left_gpu.is_none());
    assert!(composed.refused_gpu.is_none() && composed.straight.is_none());
    own.back(composed);
    assert_eq!(own.video.unused, 1, "the token went back unused");
    assert!(own.video.swapped.is_empty(), "nothing swapped");
    assert!(own.view.lost, "the next frame draws whole");
    assert_eq!(gpu.drawn.load(Ordering::SeqCst), 0);
    own.video.set_gpu_buffers(DisplayId(0), false).unwrap();
    for (output, age) in &FRAMES[1..] {
        let composed = one(&mut painter, own.job(output, *age));
        assert_eq!(composed.straight, Some(false), "through the copy");
        own.back(composed);
    }
    assert!(gpu.reads.load(Ordering::SeqCst) > 0, "read back");
    assert_eq!(gpu.imports.load(Ordering::SeqCst), 0);
    assert!(
        *own.video.memory.lock().unwrap() == on_the_cpu_path(SIZE, GRID, &FRAMES),
        "the display shows what the CPU path draws"
    );
}

// ADR-1303 D9: a frame that a GL error fails on the display's own buffer
// cannot be drawn on the CPU path, which has no memory to write: it is
// dropped, as a token that came back too late, and the next frame is
// drawn whole, though the buffer is a frame old, and shows what the CPU
// path draws
#[test]
fn a_frame_that_fails_on_the_displays_own_buffer_is_dropped_and_the_next_is_drawn_whole() {
    let gpu = Arc::new(TestGpu::default());
    let mut painter = on_the_gpu_path(&gpu);
    let mut own = Lending::new(DisplayId(0), SIZE, GRID);
    let (output, age) = FRAMES[0];
    let first = one(&mut painter, own.job(output, age));
    own.back(first);
    gpu.faults.lock().unwrap().push_back(Fault::Gl);
    let (output, age) = FRAMES[1];
    let failed = one(&mut painter, own.job(output, age));
    assert!(failed.failed_gpu.is_some(), "it says why");
    assert!(failed.dropped(), "dropped");
    assert!(failed.left_gpu.is_none(), "the GPU path goes on");
    own.back(failed);
    assert_eq!(own.video.unused, 1, "the token went back unused");
    assert_eq!(own.video.swapped.len(), 1, "only the first frame swapped");
    let (output, age) = FRAMES[2];
    let next = one(&mut painter, own.job(output, age));
    assert_eq!(next.straight, Some(true));
    own.back(next);
    let whole = Rect {
        x: 0,
        y: 0,
        width: SIZE.0,
        height: SIZE.1,
    };
    assert_eq!(
        own.video.swapped.last(),
        Some(&vec![whole]),
        "drawn whole into a buffer a frame old"
    );
    assert!(
        as_display(&gpu.straight.lock().unwrap()) == on_the_cpu_path(SIZE, GRID, &FRAMES),
        "the buffer holds what the CPU path draws"
    );
}

// ADR-1303 D3: what vtium draws of its own over the frame, a notice and
// the focus mark, is composed on the GPU into the display's own buffer,
// where the CPU path draws it over the frame
#[test]
fn the_overlay_is_composed_into_the_displays_own_buffer() {
    let gpu = Arc::new(TestGpu::default());
    let mut painter = on_the_gpu_path(&gpu);
    let (size, grid) = ((160, 64), (20, 4));
    let overlay = crate::head::view::Overlay::new(
        Some("status"),
        &["a notice"],
        Some(vtium_render::Mark::Focus),
        crate::head::view::OverlayColors::default(),
    );
    let mut own = Lending::new(DisplayId(0), size, grid);
    own.view.overlay = overlay.clone();
    let composed = one(&mut painter, own.job(b"under it", 0));
    assert_eq!(composed.straight, Some(true));
    own.back(composed);
    let mut cpu = Shown::new(DisplayId(0), size, grid);
    cpu.view.overlay = overlay;
    let mut on_cpu = Painter::start("test", None, || {}).unwrap();
    assert_eq!(set_up(&mut on_cpu), Path::Cpu);
    let composed = one(&mut on_cpu, cpu.job(b"under it", 0));
    cpu.back(composed);
    let shown = as_display(&gpu.straight.lock().unwrap());
    assert!(
        shown == cpu.pixels(),
        "the overlay where the CPU path draws it"
    );
    assert!(
        shown != on_the_cpu_path(size, grid, &[(b"under it", 0)]),
        "an overlay drawn"
    );
}
