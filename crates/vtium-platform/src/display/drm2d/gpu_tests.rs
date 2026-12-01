//! drm2d's buffers that the GPU draws into, against the stand-in card: the
//! tokens that lend them as dma-bufs, the flips and the buffers' ages, the
//! fall-back to dumb buffers where the card cannot make them, the way back
//! to dumb buffers, and a buffer let go while its token is out.
//!
//! References:
//! - ADR-1401 D2, "The GPU path keeps no shadow either": what these tests
//!   hold.
//! - ADR-1303 D9: a head on the CPU path has its displays take dumb
//!   buffers.

#![expect(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test fails by panicking"
)]

use rustix::io::Errno;

use super::*;
use crate::display::fake::{self, FakeCard, logs};
use crate::display::mode::mode;
use crate::display::{Rect, SwapError, Swapped};

const A: u32 = 41;

const DOT: Rect = Rect {
    x: 1,
    y: 1,
    width: 1,
    height: 1,
};

/// A card with one display at 640x480 keeping `buffers` buffers, awake,
/// its modeset's flip done.
fn awake_one(buffers: Buffers) -> Drm2d<FakeCard> {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    v.buffers = buffers;
    v.wake_up().unwrap();
    flip(&mut v);
    v.events().for_each(drop);
    v
}

fn flip(v: &mut Drm2d<FakeCard>) {
    v.card().complete_flips();
    v.dispatch().unwrap();
}

/// The display of [`awake_one`] given buffers the GPU draws into, its
/// modeset's flip done.
fn on_gpu(buffers: Buffers) -> Drm2d<FakeCard> {
    let mut v = awake_one(buffers);
    v.set_gpu_buffers(DisplayId(A), true).unwrap();
    assert_eq!(
        v.events().collect::<Vec<_>>(),
        [Event::Redraw(DisplayId(A))],
        "new buffers are drawn whole"
    );
    flip(&mut v);
    v
}

fn primary(v: &Drm2d<FakeCard>) -> u32 {
    v.outputs[0].planes.as_ref().unwrap().primary
}

/// The framebuffer each of the display's buffers has.
fn fbs(v: &Drm2d<FakeCard>) -> Vec<u32> {
    v.outputs[0].buffers.iter().map(|b| b.fb).collect()
}

/// Lends a token, checks that it lends a dma-buf of the display's size and
/// no memory, and swaps it with `damage`, as the GPU path would after
/// drawing into it. Returns the token's age.
fn gpu_frame(v: &mut Drm2d<FakeCard>, damage: &[Rect]) -> Result<(u32, Swapped), SwapError> {
    let mut token = v.lend(DisplayId(A)).expect("a token");
    let lent = token.dma_buf().expect("a dma-buf");
    assert_eq!(lent.size(), (640, 480));
    assert_eq!(lent.format(), super::buffers::FORMAT);
    assert!(token.draw(|_| ()).is_none(), "no memory to draw into");
    let age = token.age();
    v.swap(token, damage).map(|s| (age, s))
}

/// The warnings that say a display cannot have buffers the GPU draws into.
fn refusals() -> Vec<String> {
    logs::at_least(log::Level::Warn)
        .into_iter()
        .filter(|l| l.contains("buffers that the GPU draws into"))
        .collect()
}

// Asked for them, a display makes buffers the GPU draws into in place of
// its dumb buffers, which it frees, and each token lends its buffer as a
// dma-buf. A frame swapped flips to that buffer's framebuffer, and the
// buffers take turns as dumb buffers do.
#[test]
fn a_display_lends_the_buffers_the_gpu_draws_into_and_flips_to_them() {
    let mut v = on_gpu(Buffers::Three);
    assert!(v.gpu_buffers(DisplayId(A)));
    assert_eq!(v.card().scanouts().len(), 3);
    assert!(v.card().state().dumbs.is_empty(), "the dumb buffers freed");
    let fbs = fbs(&v);
    let mut shown = Vec::new();
    for _ in 0..4 {
        assert_eq!(gpu_frame(&mut v, &[DOT]).unwrap().1, Swapped::Frame);
        let c = v.card().last_commit().unwrap();
        shown.push(c.get(primary(&v), "FB_ID").unwrap());
        flip(&mut v);
    }
    let want: Vec<u64> = [1, 2, 0, 1].iter().map(|&i| u64::from(fbs[i])).collect();
    assert_eq!(shown, want);
}

// The tokens' ages count the display's own frames as they do on dumb
// buffers: 0 until each buffer holds a frame, then the number of buffers.
#[test]
fn the_ages_of_the_buffers_the_gpu_draws_into_count_frames() {
    for (buffers, want) in [
        (Buffers::One, vec![0, 1, 1, 1, 1]),
        (Buffers::Two, vec![0, 0, 2, 2, 2]),
        (Buffers::Three, vec![0, 0, 0, 3, 3]),
    ] {
        let mut v = on_gpu(buffers);
        let ages: Vec<u32> = (0..5)
            .map(|_| {
                let (age, _) = gpu_frame(&mut v, &[DOT]).unwrap();
                flip(&mut v);
                age
            })
            .collect();
        assert_eq!(ages, want, "{buffers:?}");
    }
}

// Where the card cannot make a buffer the GPU draws into, or refuses its
// framebuffer, the display makes dumb buffers instead and says why once,
// and none of the buffers the GPU draws into is left allocated. It keeps
// dumb buffers through later modesets until the owner asks again.
#[test]
fn a_display_the_card_cannot_give_gpu_buffers_takes_dumb_buffers() {
    let refuse_buffer = |s: &mut fake::State| s.scanout_errors.push_back(Errno::NOMEM);
    let refuse_fb = |s: &mut fake::State| s.fb_errors.push_back(Errno::INVAL);
    let none = |s: &mut fake::State| s.no_scanouts = true;
    for (why, plant) in [
        ("buffer", &refuse_buffer as &dyn Fn(&mut fake::State)),
        ("framebuffer", &refuse_fb),
        ("no libgbm", &none),
    ] {
        logs::capture();
        let mut v = awake_one(Buffers::Two);
        let dumbs = fbs(&v);
        plant(&mut v.card().state());
        v.set_gpu_buffers(DisplayId(A), true).unwrap();
        flip(&mut v);
        assert!(!v.gpu_buffers(DisplayId(A)), "{why}");
        assert!(v.card().scanouts().is_empty(), "{why}: none left");
        assert_ne!(fbs(&v), dumbs, "{why}: new dumb buffers");
        let mut token = v.lend(DisplayId(A)).unwrap();
        assert!(token.dma_buf().is_none(), "{why}");
        assert_eq!(token.draw(|c| c.pixels.len()), Some(640 * 4 * 480));
        v.swap(token, &[DOT]).unwrap();
        flip(&mut v);
        assert_eq!(refusals().len(), 1, "{why}: said once");
        // a mode change makes new buffers, still dumb, and says nothing
        v.outputs[0].mode = mode(800, 600, 60, true);
        v.outputs[0].choice.current = v.outputs[0].mode;
        v.request_modeset(false).unwrap();
        flip(&mut v);
        assert!(!v.gpu_buffers(DisplayId(A)), "{why}");
        assert_eq!(refusals().len(), 1, "{why}: said once");
        // asked again, the display tries again
        v.card().state().no_scanouts = false;
        v.set_gpu_buffers(DisplayId(A), false).unwrap();
        v.set_gpu_buffers(DisplayId(A), true).unwrap();
        flip(&mut v);
        assert!(v.gpu_buffers(DisplayId(A)), "{why}: asked again");
    }
}

// A display whose owner asks for dumb buffers again, as when the head goes
// to the CPU path, makes dumb buffers through a modeset, frees the buffers
// the GPU drew into, and lends memory again, drawn whole.
#[test]
fn a_display_goes_back_to_dumb_buffers_when_asked() {
    let mut v = on_gpu(Buffers::Two);
    gpu_frame(&mut v, &[DOT]).unwrap();
    flip(&mut v);
    v.events().for_each(drop);
    v.set_gpu_buffers(DisplayId(A), false).unwrap();
    assert_eq!(
        v.events().collect::<Vec<_>>(),
        [Event::Redraw(DisplayId(A))]
    );
    flip(&mut v);
    assert!(!v.gpu_buffers(DisplayId(A)));
    assert!(v.card().scanouts().is_empty());
    let mut token = v.lend(DisplayId(A)).unwrap();
    assert_eq!(token.age(), 0);
    assert!(token.draw(|c| c.pixels[0] = 1).is_some());
}

// A buffer the GPU draws into that the display lets go of while its token
// is out stays allocated until the token comes back, so the render thread
// never draws into a buffer that is gone; the token then comes back too
// late, and the buffer is freed.
#[test]
fn a_gpu_buffer_let_go_while_lent_lives_until_its_token_is_back() {
    let mut v = on_gpu(Buffers::Two);
    let token = v.lend(DisplayId(A)).unwrap();
    let lent = v.outputs[0].buffers[token.buffer()].handle;
    v.set_gpu_buffers(DisplayId(A), false).unwrap();
    flip(&mut v);
    assert_eq!(v.card().scanouts(), [lent], "the lent buffer stays");
    assert!(matches!(v.swap(token, &[DOT]), Err(SwapError::Dropped)));
    assert!(v.card().scanouts().is_empty(), "freed once back");
}

// A sleep cannot clear a buffer the GPU draws into from the CPU, so it
// leaves the buffers as they are and counts them unknown: after the
// wake-up, the next frame is drawn whole into the same buffers.
#[test]
fn a_sleep_keeps_the_gpu_buffers_and_the_next_frame_draws_whole() {
    let mut v = on_gpu(Buffers::Two);
    for _ in 0..2 {
        gpu_frame(&mut v, &[DOT]).unwrap();
        flip(&mut v);
    }
    let held = fbs(&v);
    v.sleep();
    v.wake_up().unwrap();
    flip(&mut v);
    assert!(v.gpu_buffers(DisplayId(A)));
    assert_eq!(fbs(&v), held, "the same buffers");
    assert_eq!(gpu_frame(&mut v, &[DOT]).unwrap().0, 0, "drawn whole");
}

// A display that makes buffers taller than its screen keeps dumb buffers,
// which only the CPU path pans.
#[cfg(feature = "scroll-pan")]
#[test]
fn a_display_with_tall_buffers_keeps_dumb_buffers() {
    let mut v = awake_one(Buffers::Two);
    v.set_tall(
        DisplayId(A),
        Some(Tall {
            ring: 480,
            turned: false,
        }),
    )
    .unwrap();
    flip(&mut v);
    v.set_gpu_buffers(DisplayId(A), true).unwrap();
    flip(&mut v);
    assert!(!v.gpu_buffers(DisplayId(A)));
    assert!(v.pans(DisplayId(A)));
    v.set_tall(DisplayId(A), None).unwrap();
    flip(&mut v);
    assert!(v.gpu_buffers(DisplayId(A)), "the screen's size again");
}
