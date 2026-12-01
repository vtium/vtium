//! drm2d against the stand-in card: modesets, the
//! damage clips and cursor commits a frame sequence sends, failed swaps,
//! the waits on a pending flip, a monitor's power cycle and the wake-up
//! retries.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test arithmetic on bounded values; a test fails by panicking"
)]

use drm_ffi::{
    DRM_MODE_ATOMIC_ALLOW_MODESET, DRM_MODE_ATOMIC_NONBLOCK, DRM_MODE_PAGE_FLIP_EVENT,
    drm_mode_modeinfo,
};
use log::Level;
use rustix::io::Errno;
use std::sync::Arc;

use super::output::{Moved, PLANE_CURSOR, PLANE_OVERLAY, PLANE_PRIMARY, mode_bytes, signed};
use super::*;
use crate::display::blank::Due;
use crate::display::fake::{BufferCall, Color, Commit, FakeCard, ListRead, Plane, RemoveFb, logs};
use crate::display::kms::{CrtcEvent, Object, Request};
use crate::display::mode::mode;
use crate::display::{Blank, DPMS_TIMEOUT, Rect, SwapError, Swapped, Wanted, lock};
use crate::scratch::Scratch;
use std::rc::Rc;

const A: u32 = 41;
const B: u32 = 42;

fn rect(x: u32, y: u32, width: u32, height: u32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// A card with one display at 640x480, preferred, and 320x240.
fn one() -> Drm2d<FakeCard> {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true), mode(320, 240, 60, false)])]);
    Drm2d::with(card, ModePolicy::default()).unwrap()
}

/// [`one`], opened while another process holds the card's DRM master, so
/// the open does not make this file the master.
fn one_elsewhere() -> Drm2d<FakeCard> {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true), mode(320, 240, 60, false)])]);
    {
        let mut s = card.state();
        s.master = false;
        s.master_elsewhere = true;
    }
    Drm2d::with(card, ModePolicy::default()).unwrap()
}

fn events(v: &mut Drm2d<FakeCard>) -> Vec<Event> {
    v.events().collect()
}

/// Completes every flip and reads the events.
fn flip(v: &mut Drm2d<FakeCard>) {
    v.card().complete_flips();
    v.dispatch().unwrap();
}

/// Passes the next vblank and reads its events.
fn vblank(v: &mut Drm2d<FakeCard>) {
    v.card().vblank();
    v.dispatch().unwrap();
}

/// Wakes `v` and completes the modeset's flip.
fn awake(mut v: Drm2d<FakeCard>) -> Drm2d<FakeCard> {
    v.wake_up().unwrap();
    flip(&mut v);
    v.events().for_each(drop);
    v
}

fn primary(v: &Drm2d<FakeCard>, id: u32) -> u32 {
    v.outputs
        .iter()
        .find(|o| o.id.0 == id)
        .unwrap()
        .planes
        .as_ref()
        .unwrap()
        .primary
}

fn cursor_plane(v: &Drm2d<FakeCard>, id: u32) -> u32 {
    let o = v.outputs.iter().find(|o| o.id.0 == id).unwrap();
    o.planes.as_ref().unwrap().cursor.as_ref().unwrap().0
}

/// The rectangles of a commit's damage blob.
fn clips(c: &Commit, plane: u32) -> Option<Vec<Rect>> {
    let blob = c.blob(plane, "FB_DAMAGE_CLIPS")?;
    let int = |b: &[u8]| u32::try_from(i32::from_ne_bytes(b.try_into().unwrap())).unwrap();
    Some(
        blob.as_chunks::<16>()
            .0
            .iter()
            .map(|r| {
                let (x1, y1) = (int(&r[0..4]), int(&r[4..8]));
                let (x2, y2) = (int(&r[8..12]), int(&r[12..16]));
                rect(x1, y1, x2 - x1, y2 - y1)
            })
            .collect(),
    )
}

/// A frame's damage, small enough to send as a clip.
const DOT: Rect = Rect {
    x: 0,
    y: 0,
    width: 8,
    height: 8,
};

/// Draws a frame and swaps it.
fn frame(v: &mut Drm2d<FakeCard>, damage: &[Rect]) -> Result<Swapped, SwapError> {
    fill(v, A, 1, damage)
}

/// Draws a frame of `byte` on display `id` and swaps it with `damage`.
fn fill(v: &mut Drm2d<FakeCard>, id: u32, byte: u8, damage: &[Rect]) -> Result<Swapped, SwapError> {
    let mut token = v.lend(DisplayId(id)).expect("a token");
    token.draw(|c| c.pixels.fill(byte)).expect("its memory");
    v.swap(token, damage)
}

/// The age of the token display `id` lends now, given back unused.
fn age(v: &mut Drm2d<FakeCard>, id: u32) -> u32 {
    let token = v.lend(DisplayId(id)).expect("a token");
    let age = token.age();
    v.give_back(token);
    age
}

/// Whether display `id` lends a token now, given back unused.
fn lends(v: &mut Drm2d<FakeCard>, id: u32) -> bool {
    v.lend(DisplayId(id)).map(|t| v.give_back(t)).is_some()
}

/// The size of the token display `id` lends now, given back unused.
fn token_size(v: &mut Drm2d<FakeCard>, id: u32) -> (u32, u32) {
    let token = v.lend(DisplayId(id)).expect("a token");
    let size = token.size();
    v.give_back(token);
    size
}

// covers: platform.drm2d-fbdev
#[test]
fn a_display_opens_in_its_preferred_mode() {
    let mut v = one();
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A)), Event::Awake]);
    let commits = v.card().state().commits.clone();
    assert_eq!(commits.len(), 2);
    assert!(commits[0].test_only());
    let c = &commits[1];
    assert_eq!(
        c.flags,
        DRM_MODE_ATOMIC_ALLOW_MODESET | DRM_MODE_ATOMIC_NONBLOCK | DRM_MODE_PAGE_FLIP_EVENT
    );
    let blob = c.blob(100, "MODE_ID").unwrap();
    assert_eq!(*blob, mode_bytes(&mode(640, 480, 60, true).0));
    assert_eq!(blob.len(), size_of::<drm_mode_modeinfo>());
    // The card reports the mode vtium set, as a later scan reads it.
    assert_eq!(
        v.card().crtc_mode(100).unwrap(),
        Some(mode(640, 480, 60, true))
    );
    let plane = primary(&v, A);
    assert_eq!(c.get(plane, "SRC_W"), Some(640 << 16));
    assert_eq!(c.get(plane, "CRTC_H"), Some(480));
    assert_eq!(c.get(plane, "FB_DAMAGE_CLIPS"), None);
    assert_eq!(c.get(A, "CRTC_ID"), Some(100));
    // The cursor and overlay planes are cleared.
    assert_eq!(c.get(399, "FB_ID"), Some(0));
    assert_eq!(c.get(cursor_plane(&v, A), "CRTC_ID"), Some(0));
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)));
    assert_eq!(v.name(DisplayId(A)), Some("HDMI-A-1"));
    assert!(v.supports_damage(DisplayId(A)));
}

#[test]
fn the_first_frame_is_whole_and_drawn_into_cleared_buffers() {
    let mut v = one();
    v.wake_up().unwrap();
    assert!(!lends(&mut v, A), "the modeset's flip is pending");
    flip(&mut v);
    assert_eq!(
        events(&mut v),
        [
            Event::Added(DisplayId(A)),
            Event::Awake,
            Event::Flipped(DisplayId(A))
        ]
    );
    let mut token = v.lend(DisplayId(A)).unwrap();
    assert_eq!(token.age(), 0);
    token
        .draw(|canvas| {
            assert_eq!(
                (canvas.width, canvas.height, canvas.stride),
                (640, 480, 2560)
            );
            assert!(canvas.pixels.iter().all(|&b| b == 0));
        })
        .unwrap();
    v.swap(token, &[rect(0, 0, 8, 8)]).unwrap();
    let c = v.card().last_commit().unwrap();
    assert_eq!(c.flags, DRM_MODE_ATOMIC_NONBLOCK | DRM_MODE_PAGE_FLIP_EVENT);
    assert_eq!(clips(&c, primary(&v, A)), None);
}

// The clips a frame sequence sends.
#[test]
fn each_frame_sends_its_damage_as_clips() {
    let mut v = awake(one());
    frame(&mut v, &[DOT]).unwrap();
    flip(&mut v);
    let plane = primary(&v, A);
    for damage in [
        vec![rect(0, 0, 8, 16)],
        vec![rect(8, 16, 8, 16), rect(600, 400, 100, 100)],
        vec![rect(1, 2, 3, 4)],
    ] {
        frame(&mut v, &damage).unwrap();
        assert!(v.is_flipping(DisplayId(A)));
        let c = v.card().last_commit().unwrap();
        let mut want = damage.clone();
        want.iter_mut().for_each(|r| *r = r.clip(640, 480).unwrap());
        assert_eq!(clips(&c, plane), Some(want));
        flip(&mut v);
        assert_eq!(events(&mut v).last(), Some(&Event::Flipped(DisplayId(A))));
    }
    // A frame with no damage sends nothing.
    assert!(matches!(frame(&mut v, &[]), Ok(Swapped::Nothing)));
    // Every damage blob was destroyed after its commit; the mode blob stays.
    assert_eq!(v.card().state().blobs.len(), 1);
}

#[test]
fn buffer_ages_follow_the_flips() {
    let mut v = awake(one());
    frame(&mut v, &[DOT]).unwrap();
    flip(&mut v);
    assert_eq!(age(&mut v, A), 0);
    frame(&mut v, &[DOT]).unwrap();
    flip(&mut v);
    assert_eq!(age(&mut v, A), 2);
}

// A device with universal planes and no atomic commits presents whole
// frames through the legacy calls.
#[test]
fn damage_clips_go_only_with_atomic_commits() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    card.state().atomic = false;
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert!(!v.supports_damage(DisplayId(A)));
    let set = v.card().state().set_crtcs.clone();
    assert_eq!(set.len(), 1);
    assert_eq!((set[0].0, set[0].2), (100, A));
    frame(&mut v, &[rect(0, 0, 8, 8)]).unwrap();
    assert_eq!(v.card().state().page_flips.len(), 1);
    assert!(v.card().state().commits.is_empty());
    assert!(v.card().state().blobs.is_empty());
    assert!(v.setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0)).is_err());
}

// A failed swap is not a queued frame: its error reaches the caller and
// the next swap carries its damage.
#[test]
fn a_failed_swap_keeps_its_damage() {
    let mut v = awake(one());
    frame(&mut v, &[DOT]).unwrap();
    flip(&mut v);
    v.events().for_each(drop);
    let plane = primary(&v, A);
    v.card().state().commit_errors.push_back(Errno::INVAL);
    let failed = frame(&mut v, &[rect(0, 0, 8, 16)]);
    assert!(matches!(failed, Err(SwapError::Failed(_))));
    assert!(!v.is_flipping(DisplayId(A)));
    flip(&mut v);
    assert!(events(&mut v).is_empty(), "no flip for a failed swap");
    // The back buffer holds the frame that failed.
    assert_eq!(age(&mut v, A), 1);
    frame(&mut v, &[rect(100, 100, 8, 16)]).unwrap();
    let c = v.card().last_commit().unwrap();
    assert_eq!(
        clips(&c, plane),
        Some(vec![rect(0, 0, 8, 16), rect(100, 100, 8, 16)])
    );
    flip(&mut v);
    frame(&mut v, &[rect(5, 5, 1, 1)]).unwrap();
    let c = v.card().last_commit().unwrap();
    assert_eq!(clips(&c, plane), Some(vec![rect(5, 5, 1, 1)]));
}

#[test]
fn ebusy_is_busy() {
    let mut v = awake(one());
    v.card().state().commit_errors.push_back(Errno::BUSY);
    logs::capture();
    assert!(matches!(frame(&mut v, &[DOT]), Err(SwapError::Busy)));
    assert!(logs::at_least(Level::Warn).is_empty());
    vblank(&mut v);
    frame(&mut v, &[DOT]).unwrap();
    assert!(!lends(&mut v, A), "the flip is pending");
    assert!(matches!(v.commit(DisplayId(A)), Err(SwapError::Busy)));
}

#[test]
fn a_swap_while_powered_down_is_off() {
    let mut v = awake(one());
    v.set_dpms(DisplayId(A), Dpms::Off).unwrap();
    assert_eq!(v.card().state().dpms[&A], 3);
    assert_eq!(v.dpms(DisplayId(A)), Some(Dpms::Off));
    assert!(matches!(v.commit(DisplayId(A)), Err(SwapError::Off)));
    v.set_dpms(DisplayId(A), Dpms::On).unwrap();
    frame(&mut v, &[DOT]).unwrap();
}

/// The blank as the owner wires it: it powers every display down when
/// due, and a wake-up or a hotplug counts as input, restarting its timer.
#[expect(
    clippy::disallowed_methods,
    reason = "a test's instants start from the clock once"
)]
fn blanked(v: &mut Drm2d<FakeCard>) -> (Blank, std::time::Instant) {
    let start = std::time::Instant::now();
    let mut blank = Blank::new(Some(DPMS_TIMEOUT), start);
    let at = start + DPMS_TIMEOUT;
    assert_eq!(blank.due(at), Due::Now);
    let ids: Vec<DisplayId> = v.displays().collect();
    for id in ids {
        v.set_dpms(id, Dpms::Off).unwrap();
    }
    (blank, at)
}

/// The owner's answer to input or a wake-up: input to the blank, which
/// unblanks the displays where they were blanked, and restarts its timer.
fn activity(v: &mut Drm2d<FakeCard>, blank: &mut Blank, now: std::time::Instant) {
    if blank.input(now) {
        v.unblank().unwrap();
    }
    assert_eq!(blank.due(now + DPMS_TIMEOUT / 2), Due::In(DPMS_TIMEOUT / 2));
}

// The operator's decision: a wake-up, the VT acquired, counts as user
// activity.
// Its modeset's ACTIVE=1 brings every display on, DPMS included, though
// the display was blanked and the monitor's power cycle turned its
// connector on; the recorded DPMS is On, and the blank restarts. Only tier
// 3 proves the kernel ties DPMS to ACTIVE so.
#[test]
fn a_wake_up_while_blanked_brings_every_display_on() {
    let mut v = awake(one());
    let (mut blank, at) = blanked(&mut v);
    assert_eq!(v.card().state().dpms[&A], 3);
    v.card().state().dpms.insert(A, 0);
    v.sleep();
    flip(&mut v);
    v.events().for_each(drop);
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A)), Event::Awake]);
    assert_eq!(v.card().last_commit().unwrap().get(100, "ACTIVE"), Some(1));
    assert_eq!(v.card().state().dpms[&A], 0);
    assert_eq!(v.dpms(DisplayId(A)), Some(Dpms::On));
    let commits = v.card().state().commits.len();
    activity(&mut v, &mut blank, at);
    assert_eq!(v.card().state().commits.len(), commits, "already on");
    flip(&mut v);
    assert_eq!(age(&mut v, A), 0);
}

// The cursor commits.
#[test]
fn the_cursor_goes_with_the_next_commit() {
    let mut v = awake(one());
    frame(&mut v, &[DOT]).unwrap();
    flip(&mut v);
    let cp = cursor_plane(&v, A);
    let image: Vec<u32> = (0..4).collect();
    v.setup_cursor(DisplayId(A), &image, 2, 2, (1, 2)).unwrap();
    assert!(!v.need_commit(DisplayId(A)));
    v.set_cursor_offset(DisplayId(A), 5, 5);
    v.show_cursor(DisplayId(A), 10, 20).unwrap();
    assert!(v.need_commit(DisplayId(A)));
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Cursor);
    assert!(!v.need_commit(DisplayId(A)));
    let c = v.card().last_commit().unwrap();
    let fb = v.outputs[0].cursor.as_ref().unwrap().fb;
    assert_eq!(c.get(cp, "FB_ID"), Some(u64::from(fb)));
    assert_eq!(c.get(cp, "CRTC_ID"), Some(100));
    assert_eq!(c.get(cp, "CRTC_X"), Some(5 + 10 - 1));
    assert_eq!(c.get(cp, "CRTC_Y"), Some(5 + 20 - 2));
    assert_eq!(c.get(cp, "CRTC_W"), Some(64));
    assert_eq!(c.get(cp, "SRC_H"), Some(64 << 16));
    assert_eq!(c.get(cp, "HOTSPOT_X"), Some(1));
    // The same place again sends nothing new.
    flip(&mut v);
    v.show_cursor(DisplayId(A), 10, 20).unwrap();
    assert!(!v.need_commit(DisplayId(A)));
    v.show_cursor(DisplayId(A), -3, 0).unwrap();
    v.commit(DisplayId(A)).unwrap();
    let c = v.card().last_commit().unwrap();
    assert_eq!(c.get(cp, "CRTC_X"), Some(signed(5 - 3 - 1)));
    flip(&mut v);
    v.hide_cursor(DisplayId(A));
    assert!(v.need_commit(DisplayId(A)));
    v.commit(DisplayId(A)).unwrap();
    let c = v.card().last_commit().unwrap();
    assert_eq!(c.get(cp, "FB_ID"), Some(0));
    assert_eq!(c.get(cp, "CRTC_ID"), Some(0));
}

// The pointer's image on the cursor plane (vtium/vtium#92): the plane's
// framebuffer holds the image row by row at the buffer's pitch, clear
// around it on the plane's 64 by 64, and the commit that shows it names
// that framebuffer, with the hotspot on the pointer.
// covers: platform.drm2d-fbdev
#[test]
fn the_cursor_plane_shows_the_image_set_up() {
    let mut v = awake(one());
    let cp = cursor_plane(&v, A);
    let image: Vec<u32> = (0..60 * 2).map(|i| 0xff00_0000 | i).collect();
    v.setup_cursor(DisplayId(A), &image, 60, 2, (3, 1)).unwrap();
    v.show_cursor(DisplayId(A), 40, 30).unwrap();
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Cursor);
    let c = v.card().last_commit().unwrap();
    let cursor = v.outputs[0].cursor.as_ref().unwrap();
    assert_eq!(c.get(cp, "FB_ID"), Some(u64::from(cursor.fb)));
    assert_eq!(c.get(cp, "CRTC_X"), Some(40 - 3));
    assert_eq!(c.get(cp, "CRTC_Y"), Some(30 - 1));
    assert_eq!(c.get(cp, "HOTSPOT_X"), Some(3));
    assert_eq!(c.get(cp, "HOTSPOT_Y"), Some(1));
    let bytes = v.card().memory(cursor.dumb.handle).unwrap();
    assert_eq!(bytes.len(), 64 * 64 * 4);
    for (&px, i) in bytes.as_chunks::<4>().0.iter().zip(0u32..) {
        let (x, y) = (i % 64, i / 64);
        let want = if y < 2 && x < 60 {
            0xff00_0000 | (y * 60 + x)
        } else {
            0
        };
        let got = u32::from_ne_bytes(px);
        assert_eq!(got, want, "{x},{y}");
    }
}

// An image larger than the card's cursor plane is refused, so the
// pointer is drawn in software whole rather than cut.
#[test]
fn an_image_larger_than_the_plane_is_refused() {
    let mut v = awake(one());
    v.card().state().cursor_side = 32;
    let e = v
        .setup_cursor(DisplayId(A), &[0; 33 * 2], 33, 2, (0, 0))
        .unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::Unsupported);
    assert!(!v.hardware_cursor(DisplayId(A)));
    let e = v
        .setup_cursor(DisplayId(A), &[0; 2 * 33], 2, 33, (0, 0))
        .unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::Unsupported);
    v.setup_cursor(DisplayId(A), &[0; 32 * 32], 32, 32, (0, 0))
        .unwrap();
}

// A display not online refuses the image with a signal of its own, which
// no error from the card decodes to: the owner offers it again later.
#[test]
fn a_display_not_online_says_so() {
    let mut v = one();
    let e = v
        .setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0))
        .unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::NotConnected);
    assert_eq!(e.raw_os_error(), None);
    let mut v = awake(one());
    v.card().state().dumb_errors.push_back(Errno::INVAL);
    let e = v
        .setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0))
        .unwrap_err();
    assert_ne!(e.kind(), io::ErrorKind::NotConnected);
}

// A commit the cursor plane makes fail (vtium/vtium#92): the same commit
// without it is tried, and when that takes, the plane is given up, so the
// owner draws the pointer in software and the display does not freeze.
#[test]
fn a_commit_the_cursor_plane_fails_is_sent_without_it() {
    let mut v = awake(one());
    let cp = cursor_plane(&v, A);
    v.setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0)).unwrap();
    v.show_cursor(DisplayId(A), 1, 1).unwrap();
    v.card().state().commit_errors.push_back(Errno::INVAL);
    assert_eq!(frame(&mut v, &[DOT]).unwrap(), Swapped::Frame);
    assert!(!v.hardware_cursor(DisplayId(A)));
    let c = v.card().last_commit().unwrap();
    assert_eq!(c.get(cp, "FB_ID"), Some(0));
    assert_eq!(c.get(cp, "CRTC_ID"), Some(0));
    flip(&mut v);
    assert!(!v.need_commit(DisplayId(A)));
}

// A cursor-only commit that fails while the plane is off has nothing to
// send without it: the plane is given up and nothing is sent.
#[test]
fn a_cursor_only_commit_that_fails_gives_the_plane_up() {
    let mut v = awake(one());
    v.setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0)).unwrap();
    v.show_cursor(DisplayId(A), 1, 1).unwrap();
    v.card().state().commit_errors.push_back(Errno::INVAL);
    let commits = v.card().state().commits.len();
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Nothing);
    assert!(!v.hardware_cursor(DisplayId(A)));
    assert!(!v.need_commit(DisplayId(A)));
    assert!(v.card().state().commits.len() <= commits + 1);
}

// When the commit fails without the cursor too, the cursor was not the
// cause: it is kept, and the error reaches the caller.
#[test]
fn a_commit_that_fails_either_way_keeps_the_cursor() {
    let mut v = awake(one());
    v.setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0)).unwrap();
    v.show_cursor(DisplayId(A), 1, 1).unwrap();
    v.card()
        .state()
        .commit_errors
        .extend([Errno::INVAL, Errno::INVAL]);
    assert!(frame(&mut v, &[DOT]).is_err());
    assert!(v.hardware_cursor(DisplayId(A)));
    assert!(v.need_commit(DisplayId(A)));
    v.commit(DisplayId(A)).unwrap();
    assert!(v.hardware_cursor(DisplayId(A)));
}

// A commit refused as busy is no fault of the cursor's: it waits for the
// swap after the next vblank.
#[test]
fn a_busy_commit_keeps_the_cursor_waiting() {
    let mut v = awake(one());
    v.setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0)).unwrap();
    v.show_cursor(DisplayId(A), 1, 1).unwrap();
    v.card().state().commit_errors.push_back(Errno::BUSY);
    assert!(v.commit(DisplayId(A)).is_err());
    assert!(v.need_commit(DisplayId(A)));
    vblank(&mut v);
    v.commit(DisplayId(A)).unwrap();
    assert!(!v.need_commit(DisplayId(A)));
}

// A new image on a display that shows one, as when a program changes the
// pointer's shape, goes into a second buffer. The plane keeps showing the
// old image until the commit that shows the new one, so the pointer never
// vanishes in between: removing the framebuffer the plane shows would
// take the plane off at once. Once both buffers exist, a new image
// allocates and frees nothing.
#[test]
fn a_new_cursor_image_keeps_the_plane_until_the_commit_that_shows_it() {
    let mut v = awake(one());
    let cp = cursor_plane(&v, A);
    let first_px = |v: &Drm2d<FakeCard>| {
        let c = v.outputs[0].cursor.as_ref().unwrap();
        let bytes = v.card().memory(c.dumb.handle).unwrap();
        (c.fb, u32::from_ne_bytes(bytes[..4].try_into().unwrap()))
    };
    let creates = |v: &Drm2d<FakeCard>| {
        let s = v.card().state();
        let calls = &s.buffer_calls;
        let made = calls
            .iter()
            .filter(|c| matches!(c, BufferCall::CreateDumb(_)))
            .count();
        let freed = calls
            .iter()
            .filter(|c| matches!(c, BufferCall::RmFb(_) | BufferCall::DestroyDumb(_)))
            .count();
        (made, freed)
    };
    v.setup_cursor(DisplayId(A), &[0xff00_0001; 4], 2, 2, (0, 0))
        .unwrap();
    v.show_cursor(DisplayId(A), 1, 1).unwrap();
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Cursor);
    flip(&mut v);
    let (fb1, px) = first_px(&v);
    assert_eq!(px, 0xff00_0001);
    // the second image: a new buffer, and the plane still shows the first
    v.setup_cursor(DisplayId(A), &[0xff00_0002; 4], 2, 2, (1, 1))
        .unwrap();
    let (fb2, px) = first_px(&v);
    assert_ne!(fb2, fb1);
    assert_eq!(px, 0xff00_0002);
    assert_eq!(v.card().state().plane_fb.get(&cp), Some(&fb1));
    assert_eq!(v.card().state().plane_crtc.get(&cp), Some(&100));
    assert!(v.card().state().fbs.contains_key(&fb1));
    v.show_cursor(DisplayId(A), 2, 2).unwrap();
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Cursor);
    let c = v.card().last_commit().unwrap();
    assert_eq!(c.get(cp, "FB_ID"), Some(u64::from(fb2)));
    assert_eq!(c.get(cp, "CRTC_ID"), Some(100));
    assert_eq!(c.get(cp, "CRTC_X"), Some(2 - 1));
    flip(&mut v);
    // the third image goes into the first buffer, which the plane no
    // longer shows: nothing is made or freed
    let before = creates(&v);
    v.setup_cursor(DisplayId(A), &[0xff00_0003; 4], 2, 2, (0, 0))
        .unwrap();
    assert_eq!(first_px(&v), (fb1, 0xff00_0003));
    assert_eq!(v.card().state().plane_fb.get(&cp), Some(&fb2));
    // a fourth before any commit: the plane still shows the second, so
    // the first buffer takes it in place
    v.setup_cursor(DisplayId(A), &[0xff00_0004; 4], 2, 2, (0, 0))
        .unwrap();
    assert_eq!(first_px(&v), (fb1, 0xff00_0004));
    assert_eq!(creates(&v), before);
    v.show_cursor(DisplayId(A), 2, 2).unwrap();
    v.commit(DisplayId(A)).unwrap();
    let c = v.card().last_commit().unwrap();
    assert_eq!(c.get(cp, "FB_ID"), Some(u64::from(fb1)));
    flip(&mut v);
    // taking the image away frees both buffers
    v.destroy_cursor(DisplayId(A));
    let s = v.card().state();
    assert!(!s.fbs.contains_key(&fb1) && !s.fbs.contains_key(&fb2));
}

// A new image while the flip of the commit that took the plane's earlier
// image off is still in flight: the plane may show that image until the
// flip completes, so the new one goes into a buffer of its own, and the
// earlier image's buffer, which no committed state names, is freed.
#[test]
fn a_new_cursor_image_never_goes_into_a_buffer_a_flip_in_flight_may_show() {
    let mut v = awake(one());
    let cp = cursor_plane(&v, A);
    v.setup_cursor(DisplayId(A), &[0xff00_0001; 4], 2, 2, (0, 0))
        .unwrap();
    v.show_cursor(DisplayId(A), 1, 1).unwrap();
    v.commit(DisplayId(A)).unwrap();
    flip(&mut v);
    let fb1 = v.outputs[0].cursor.as_ref().unwrap().fb;
    let dumb1 = v.outputs[0].cursor.as_ref().unwrap().dumb.handle;
    v.setup_cursor(DisplayId(A), &[0xff00_0002; 4], 2, 2, (0, 0))
        .unwrap();
    v.show_cursor(DisplayId(A), 1, 1).unwrap();
    v.commit(DisplayId(A)).unwrap();
    let fb2 = v.outputs[0].cursor.as_ref().unwrap().fb;
    // the flip that takes fb1 off the plane is in flight
    let calls = v.card().state().buffer_calls.len();
    v.setup_cursor(DisplayId(A), &[0xff00_0003; 4], 2, 2, (0, 0))
        .unwrap();
    let c = v.outputs[0].cursor.as_ref().unwrap();
    let fb3 = c.fb;
    assert!(fb3 != fb1 && fb3 != fb2);
    assert_eq!(c.spare.map(|(_, fb)| fb), Some(fb2));
    let s = v.card().state();
    assert!(!s.fbs.contains_key(&fb1), "the busy buffer is freed");
    assert!(
        !s.buffer_calls[calls..].contains(&BufferCall::MapDumb(dumb1)),
        "the busy buffer is never written"
    );
    assert_eq!(s.plane_fb.get(&cp), Some(&fb2));
    drop(s);
    flip(&mut v);
    // the plane still shows fb2, so the next image goes into fb3 again,
    // which no plane shows
    let calls = v.card().state().buffer_calls.len();
    v.setup_cursor(DisplayId(A), &[0xff00_0004; 4], 2, 2, (0, 0))
        .unwrap();
    assert_eq!(v.outputs[0].cursor.as_ref().unwrap().fb, fb3);
    let s = v.card().state();
    assert!(
        s.buffer_calls[calls..]
            .iter()
            .all(|c| matches!(c, BufferCall::MapDumb(_)))
    );
}

// A new image on a display whose plane shows nothing writes into the
// buffer it holds, whose framebuffer no plane shows.
#[test]
fn a_new_cursor_image_on_a_hidden_plane_reuses_its_buffer() {
    let mut v = awake(one());
    v.setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0)).unwrap();
    let fb = v.outputs[0].cursor.as_ref().unwrap().fb;
    let calls = v.card().state().buffer_calls.len();
    v.setup_cursor(DisplayId(A), &[0xff00_0000; 4], 2, 2, (1, 0))
        .unwrap();
    let c = v.outputs[0].cursor.as_ref().unwrap();
    assert_eq!((c.fb, c.hot, c.visible), (fb, (1, 0), false));
    let s = v.card().state();
    assert!(
        s.buffer_calls[calls..]
            .iter()
            .all(|c| matches!(c, BufferCall::MapDumb(_))),
        "{:?}",
        &s.buffer_calls[calls..]
    );
}

// A new image that cannot be written takes the image away whole, both
// buffers with it, so the owner draws the pointer in software and no
// buffer is left behind.
#[test]
fn a_new_cursor_image_that_cannot_be_written_frees_both_buffers() {
    let mut v = awake(one());
    let (fbs, dumbs) = {
        let s = v.card().state();
        (s.fbs.len(), s.dumbs.len())
    };
    v.setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0)).unwrap();
    v.show_cursor(DisplayId(A), 1, 1).unwrap();
    v.commit(DisplayId(A)).unwrap();
    flip(&mut v);
    v.card().state().map_errors.push_back(Errno::NOMEM);
    assert!(v.setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0)).is_err());
    assert!(!v.hardware_cursor(DisplayId(A)));
    let s = v.card().state();
    assert_eq!((s.fbs.len(), s.dumbs.len()), (fbs, dumbs));
}

// A cursor change undone before the swap leaves the plane as the last
// commit set it, so the swap sends nothing. With the plane off, a commit
// would name no CRTC, which the kernel refuses with a flip event.
#[test]
fn a_cursor_change_undone_before_the_swap_sends_nothing() {
    let mut v = awake(one());
    v.setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0)).unwrap();
    let commits = v.card().state().commits.len();
    v.show_cursor(DisplayId(A), 1, 1).unwrap();
    v.hide_cursor(DisplayId(A));
    assert!(!v.need_commit(DisplayId(A)));
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Nothing);
    assert_eq!(v.card().state().commits.len(), commits);
    v.show_cursor(DisplayId(A), 1, 1).unwrap();
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Cursor);
    flip(&mut v);
    let commits = v.card().state().commits.len();
    v.show_cursor(DisplayId(A), 2, 2).unwrap();
    v.set_cursor_offset(DisplayId(A), 1, 1);
    v.set_cursor_offset(DisplayId(A), 0, 0);
    v.show_cursor(DisplayId(A), 1, 1).unwrap();
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Nothing);
    assert_eq!(v.card().state().commits.len(), commits);
}

// The plane is at most 64 a side, whatever larger size the card reports.
#[test]
fn the_cursor_plane_is_at_most_64_a_side() {
    let mut v = awake(one());
    let image = vec![0xff00_ff00u32; 64 * 64];
    v.setup_cursor(DisplayId(A), &image, 64, 64, (0, 0))
        .unwrap();
    let c = v.outputs[0].cursor.as_ref().unwrap();
    assert_eq!((c.width, c.height), (64, 64));
    let image = vec![0xff00_ff00u32; 65];
    let e = v
        .setup_cursor(DisplayId(A), &image, 65, 1, (0, 0))
        .unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::Unsupported);
}

// The operator's decision on vtium/vtium#18: a modeset waits on the
// pending flip's completion event, without blocking the loop.
#[test]
fn a_modeset_waits_for_the_pending_flip() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(800, 600, 60, true)]),
    ]);
    card.state().listed.retain(|&c| c == A);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    frame(&mut v, &[DOT]).unwrap();
    let before = v.card().state().commits.len();
    v.card().state().listed.push(B);
    v.poll().unwrap();
    assert_eq!(
        v.card().state().commits.len(),
        before,
        "nothing commits over a pending flip"
    );
    assert_eq!(v.waits(), (true, false));
    assert!(matches!(v.commit(DisplayId(A)), Err(SwapError::Busy)));
    flip(&mut v);
    assert_eq!(v.waits(), (false, false));
    let c = v.card().last_commit().unwrap();
    assert_ne!(c.flags & DRM_MODE_ATOMIC_ALLOW_MODESET, 0);
    assert!(c.mentions(A) && c.mentions(B));
    // A keeps what it shows, so it needs no redraw.
    assert_eq!(events(&mut v), [Event::Added(DisplayId(B))]);
}

/// Whether each of `ids` is ready for a frame, after checking that the
/// display lends a token exactly when it says it is.
fn ready(v: &mut Drm2d<FakeCard>, ids: &[u32]) -> Vec<bool> {
    ids.iter()
        .map(|&id| {
            let ready = v.ready_for_frame(DisplayId(id));
            // A token lent here draws nothing, and goes back unused.
            assert_eq!(lends(v, id), ready, "display {id}");
            ready
        })
        .collect()
}

// vtium/vtium#174: a display says whether it takes a frame, and lends a
// token exactly then. A display kept through a modeset that waits for
// another display's flip takes none until that flip and the modeset's own
// are done; a display powered down, one waiting for a vblank, and every
// display of a card asleep take none either.
#[test]
fn a_display_lends_a_canvas_exactly_while_it_is_ready_for_a_frame() {
    const C: u32 = 43;
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(800, 600, 60, true)]),
        (C, vec![mode(1024, 768, 60, true)]),
    ]);
    card.state().listed.retain(|&c| c != C);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(ready(&mut v, &[A, B, C]), [true, true, false]);
    frame(&mut v, &[DOT]).unwrap();
    assert_eq!(ready(&mut v, &[A, B]), [false, true], "A's flip in flight");
    v.card().state().listed.push(C);
    v.poll().unwrap();
    assert_eq!(v.waits(), (true, false));
    assert_eq!(
        ready(&mut v, &[A, B]),
        [false, false],
        "the modeset waits for A's flip"
    );
    flip(&mut v);
    assert_eq!(v.waits(), (false, false));
    assert_eq!(
        ready(&mut v, &[A, B, C]),
        [false, false, false],
        "the modeset's flip"
    );
    flip(&mut v);
    assert_eq!(ready(&mut v, &[A, B, C]), [true, true, true]);
    v.set_dpms(DisplayId(B), Dpms::Off).unwrap();
    assert_eq!(ready(&mut v, &[A, B]), [true, false], "B powered down");
    v.set_dpms(DisplayId(B), Dpms::On).unwrap();
    assert_eq!(ready(&mut v, &[B]), [true]);
    v.card().state().commit_errors.push_back(Errno::BUSY);
    assert!(matches!(frame(&mut v, &[DOT]), Err(SwapError::Busy)));
    assert_eq!(
        ready(&mut v, &[A, B]),
        [false, true],
        "A waits for a vblank"
    );
    vblank(&mut v);
    assert_eq!(ready(&mut v, &[A]), [true]);
    v.sleep();
    assert_eq!(events(&mut v).last(), Some(&Event::Asleep));
    assert_eq!(ready(&mut v, &[A, B, C]), [false, false, false], "asleep");
    assert!(!v.ready_for_frame(DisplayId(99)), "no such display");
}

#[test]
fn a_modeset_goes_ahead_when_the_flip_never_completes() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(800, 600, 60, true)]),
    ]);
    card.state().listed.retain(|&c| c == A);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    frame(&mut v, &[DOT]).unwrap();
    v.card().state().listed.push(B);
    v.poll().unwrap();
    // The flip's event is lost: the card forgets it.
    v.card().state().pending.clear();
    v.flip_expired(100);
    assert_eq!(v.waits(), (false, false));
    assert!(v.card().last_commit().unwrap().mentions(B));
}

/// Shows a pointer on display `id`'s cursor plane, as a mouse moved over
/// it does.
fn pointer(v: &mut Drm2d<FakeCard>, id: u32) {
    v.setup_cursor(DisplayId(id), &[0xff00_0000; 4], 2, 2, (0, 0))
        .unwrap();
    v.show_cursor(DisplayId(id), 10, 10).unwrap();
}

// The VT release waits on the flip as the modeset does where a plane shows
// something, here A's pointer, which the sleep hides with a commit that
// the kernel refuses while the plane's last commit has not flipped. The
// overlay plane shows nothing, so the commit leaves it out.
#[test]
fn a_sleep_waits_for_the_pending_flip() {
    let mut v = awake(one());
    pointer(&mut v, A);
    frame(&mut v, &[DOT]).unwrap();
    v.sleep();
    assert!(
        events(&mut v).is_empty(),
        "not asleep while the flip is pending"
    );
    assert!(v.card().state().master);
    assert_eq!(v.waits(), (true, false));
    flip(&mut v);
    assert_eq!(events(&mut v), [Event::Asleep]);
    assert!(!v.card().state().master);
    let c = v.card().last_commit().unwrap();
    assert_eq!(c.get(cursor_plane(&v, A), "CRTC_ID"), Some(0));
    assert_eq!(c.get(cursor_plane(&v, A), "FB_ID"), Some(0));
    assert_eq!(c.get(399, "CRTC_ID"), None, "the overlay shows nothing");
    assert!(!lends(&mut v, A));
    assert!(matches!(v.commit(DisplayId(A)), Err(SwapError::Off)));
}

// A wake-up while a sleep still waits for its flip, as a hand-over of the
// display that ends at once does (ADR-1401 D16), cancels the sleep: the
// card keeps DRM master, wakes, and draws whole, and the flip's end lets
// nothing go.
// covers: platform.hand-back
#[test]
fn a_wake_up_while_a_sleep_waits_for_its_flip_keeps_the_card() {
    let mut v = awake(one());
    frame(&mut v, &[DOT]).unwrap();
    v.sleep();
    assert!(events(&mut v).is_empty(), "the sleep waits for the flip");
    v.wake_up().unwrap();
    assert!(events(&mut v).contains(&Event::Awake));
    flip(&mut v);
    assert!(
        !events(&mut v).contains(&Event::Asleep),
        "the flip's end lets nothing go"
    );
    assert!(v.card().state().master, "the card keeps DRM master");
    // The wake-up's modeset ran once the flip ended, and draws once its own
    // flip ends.
    flip(&mut v);
    assert!(!events(&mut v).contains(&Event::Asleep));
    assert!(lends(&mut v, A), "the display takes frames");
}

// A VT release while a frame's flip is in flight waits for it even where
// no plane shows anything, so the program that takes the card can commit
// on that CRTC at once: the kernel refuses a commit that does not block
// with EBUSY while the CRTC's last commit has not flipped. The sleep then
// commits nothing, as there is nothing to hide (vtium/vtium#280).
#[test]
fn a_sleep_waits_for_a_frames_flip_and_commits_nothing_to_hide() {
    let mut v = awake(one());
    frame(&mut v, &[DOT]).unwrap();
    v.sleep();
    assert!(events(&mut v).is_empty(), "the sleep waits for the flip");
    let commits = v.card().state().commits.len();
    flip(&mut v);
    assert_eq!(events(&mut v), [Event::Asleep]);
    assert_eq!(v.card().state().commits.len(), commits, "nothing to hide");
    assert!(!v.card().state().master);
    // Another master takes the card and commits on CRTC 100.
    v.card().state().master = true;
    let mut req = Request::default();
    req.set(100, v.card().prop_id("ACTIVE"), 1);
    assert!(
        v.card().commit(&req, DRM_MODE_ATOMIC_NONBLOCK).is_ok(),
        "the next master's commit is not busy"
    );
}

// A VT release while a modeset's flip is in flight, as when another
// program takes the VT during vtium's first modeset, does not wait for that
// flip: the card falls asleep in the same call, commits nothing, and warns
// of nothing. The modeset's late event is dropped, and the next wake-up
// sets the display again (ADR-1401 D2, "A VT release while display work
// runs").
// covers: platform.vt-switch
#[test]
fn a_sleep_does_not_wait_for_a_modesets_flip() {
    let mut v = one();
    v.wake_up().unwrap();
    v.events().for_each(drop);
    let commits = v.card().state().commits.len();
    logs::capture();
    v.sleep();
    assert_eq!(events(&mut v), [Event::Asleep], "asleep in the same call");
    assert!(!v.card().state().master, "the card let DRM master go");
    assert_eq!(v.card().state().commits.len(), commits, "nothing to hide");
    assert!(
        logs::at_least(Level::Warn).is_empty(),
        "{:?}",
        logs::at_least(Level::Warn)
    );
    // The modeset's event comes late and is dropped.
    flip(&mut v);
    assert!(events(&mut v).is_empty());
    v.wake_up().unwrap();
    flip(&mut v);
    assert!(lends(&mut v, A), "the display takes frames again");
}

/// Gives `v` a check of whether the kernel asked for the VT, which the
/// test answers through the cell it returns.
fn release_check(v: &mut Drm2d<FakeCard>) -> Rc<std::cell::Cell<bool>> {
    let asked = Rc::new(std::cell::Cell::new(false));
    let check = Rc::clone(&asked);
    v.set_interrupt(Rc::new(move || check.get()));
    asked
}

/// A card with two connected displays, A and B, asleep, whose wake-up is
/// asked for the VT once connector `at` is read. Returns the card, the
/// cell that answers the check, and whether connector B was read.
fn asked_during_read(
    at: u32,
) -> (
    Drm2d<FakeCard>,
    Rc<std::cell::Cell<bool>>,
    Rc<std::cell::Cell<bool>>,
) {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
    ]);
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    let asked = release_check(&mut v);
    let read_b = Rc::new(std::cell::Cell::new(false));
    let seen = Rc::clone(&read_b);
    v.card()
        .after_read(ListRead::Connector(B), move |_| seen.set(true));
    let set = Rc::clone(&asked);
    v.card()
        .after_read(ListRead::Connector(at), move |_| set.set(true));
    (v, asked, read_b)
}

// A VT release asked while the wake-up reads connector A, as during a slow
// probe, stops the scan before the next read: the card reads no other
// connector and sets no mode, so the sleep lets the card go at once. The
// acquire's wake-up does the work again (ADR-1401 D2, "A VT release while
// display work runs").
// covers: platform.vt-switch
#[test]
fn a_release_asked_during_a_connector_read_stops_the_scan() {
    let (mut v, asked, read_b) = asked_during_read(A);
    logs::capture();
    v.wake_up().unwrap();
    assert!(!read_b.get(), "the scan stopped before connector B");
    assert!(v.card().state().commits.is_empty(), "no mode was set");
    assert!(!events(&mut v).contains(&Event::Awake));
    assert!(
        logs::at_least(Level::Warn).is_empty(),
        "{:?}",
        logs::at_least(Level::Warn)
    );
    v.sleep();
    assert_eq!(events(&mut v), [Event::Asleep], "asleep in the same call");
    assert!(!v.card().state().master);
    asked.set(false);
    v.wake_up().unwrap();
    flip(&mut v);
    assert!(lends(&mut v, A) && lends(&mut v, B), "the acquire set both");
}

// A VT release asked after the last connector read stops the scan before
// its modeset: the card sets no mode.
// covers: platform.vt-switch
#[test]
fn a_release_asked_before_a_modeset_sets_no_mode() {
    let (mut v, _asked, read_b) = asked_during_read(B);
    v.wake_up().unwrap();
    assert!(read_b.get(), "the scan read every connector");
    assert!(v.card().state().commits.is_empty(), "no mode was set");
    v.sleep();
    assert_eq!(events(&mut v), [Event::Asleep]);
}

// A scan probes a connector only where the kernel reports a monitor on it,
// or has not detected yet whether one is there. A connector the kernel
// reports disconnected is read as the kernel last detected it, with no
// probe, as a probe of it can take seconds (ADR-1401 D2).
#[test]
fn a_scan_probes_only_connectors_that_may_have_a_monitor() {
    const C: u32 = 47;
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, Vec::new()),
        (C, Vec::new()),
    ]);
    card.state().connectors.get_mut(&B).unwrap().connected = false;
    let c = card.state().connectors.get_mut(&C).map(|c| {
        c.connected = false;
        c.unknown = true;
    });
    assert!(c.is_some());
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    v.wake_up().unwrap();
    assert_eq!(v.card().state().probes, [A, C]);
}

// A sleep leaves only an atomic modeset's own flip to the kernel. The
// frame flipped after a modeset is waited for, on the atomic path and on
// the legacy one, whose modeset starts no flip of its own, so the next
// master's first page flip on that CRTC is not refused as busy.
// covers: platform.vt-switch
#[test]
fn a_sleep_waits_for_the_first_frames_flip_after_a_modeset() {
    for atomic in [true, false] {
        let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
        card.state().atomic = atomic;
        let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
        frame(&mut v, &[DOT]).unwrap();
        v.sleep();
        assert!(
            events(&mut v).is_empty(),
            "atomic {atomic}: the sleep waits for the frame's flip"
        );
        assert!(v.card().state().master, "atomic {atomic}");
        flip(&mut v);
        assert_eq!(events(&mut v), [Event::Asleep], "atomic {atomic}");
    }
}

// A hotplug's scan that a VT release stops is no failure: the poll answers
// Ok and warns of nothing, and the sleep that follows ends its retries.
#[test]
fn a_hotplug_a_release_stops_answers_ok() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
    ]);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    let asked = release_check(&mut v);
    let set = Rc::clone(&asked);
    v.card()
        .after_read(ListRead::Connector(A), move |_| set.set(true));
    logs::capture();
    assert!(v.poll().is_ok(), "the stopped hotplug is no failure");
    assert!(asked.get(), "the kernel asked during the scan");
    assert!(
        logs::at_least(Level::Warn).is_empty(),
        "{:?}",
        logs::at_least(Level::Warn)
    );
    v.sleep();
    assert_eq!(events(&mut v).last(), Some(&Event::Asleep));
}

// The first wake-up and a hotplug probe only the connectors that may have
// a monitor. The wake-up at an acquire probes every connector, so it finds
// a monitor that the kernel cannot detect by itself (ADR-1401 D2).
#[test]
fn the_acquires_wake_up_probes_every_connector() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)]), (B, Vec::new())]);
    card.state().connectors.get_mut(&B).unwrap().connected = false;
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    v.wake_up().unwrap();
    flip(&mut v);
    assert_eq!(v.card().state().probes, [A], "the first wake-up");
    v.card().state().probes.clear();
    v.poll().unwrap();
    assert_eq!(v.card().state().probes, [A], "a hotplug");
    v.sleep();
    v.card().state().probes.clear();
    v.wake_up().unwrap();
    assert_eq!(v.card().state().probes, [A, B], "the acquire's wake-up");
}

#[test]
fn a_sleep_goes_ahead_when_the_flip_never_completes() {
    let mut v = awake(one());
    frame(&mut v, &[DOT]).unwrap();
    v.sleep();
    v.flip_expired(100);
    assert_eq!(events(&mut v), [Event::Asleep]);
    assert!(!v.card().state().master);
    // A late event finds nothing flipping.
    flip(&mut v);
    assert!(events(&mut v).is_empty());
}

// A sleep that still waits for its flip ends at once when the loop lets
// the VT go at the release's bound: the card drops DRM master, so the
// program the VT goes to can take the card, and reports asleep. The flip
// is left to the kernel, and its late event finds nothing flipping. A card
// whose sleep already ended has nothing more to let go.
//
// References:
// - ADR-1500 D7, its note of 2026-11-29: a release of the VT that does not finish lets the VT go at its bound.
#[test]
fn a_sleep_that_waits_for_its_flip_lets_go_at_once_when_told() {
    let mut v = awake(one());
    frame(&mut v, &[DOT]).unwrap();
    v.sleep();
    assert!(events(&mut v).is_empty(), "the sleep waits for the flip");
    assert!(v.card().state().master);
    v.let_go_now();
    assert_eq!(events(&mut v), [Event::Asleep]);
    assert!(!v.card().state().master, "DRM master went");
    assert!(!lends(&mut v, A));
    flip(&mut v);
    assert!(events(&mut v).is_empty(), "the late flip lets nothing go");
    v.let_go_now();
    assert!(events(&mut v).is_empty(), "nothing more to let go");
}

#[test]
fn a_sleep_blanks_the_shown_buffer() {
    let mut v = awake(one());
    fill(&mut v, A, 0xee, &[rect(0, 0, 640, 480)]).unwrap();
    flip(&mut v);
    v.sleep();
    let o = &mut v.outputs[0];
    let front = o.front();
    assert!(
        lock(o.buffers[front].memory().unwrap())
            .iter()
            .all(|&b| b == 0)
    );
}

#[test]
fn waking_again_sets_the_mode_and_asks_for_a_redraw() {
    let mut v = awake(one());
    v.sleep();
    assert_eq!(events(&mut v), [Event::Asleep]);
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A)), Event::Awake]);
    assert!(v.card().last_commit().unwrap().flags & DRM_MODE_ATOMIC_ALLOW_MODESET != 0);
}

/// A card with one display, A, whose encoder drives either of two CRTCs,
/// 100 and 101, as the encoders of a DisplayPort multi-stream connector
/// on amdgpu do. Connector B is not listed.
fn two_crtcs() -> Drm2d<FakeCard> {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
    ]);
    {
        let mut s = card.state();
        s.listed.retain(|&c| c == A);
        s.encoders.get_mut(&200).unwrap().possible_crtcs = 0b11;
    }
    Drm2d::with(card, ModePolicy::default()).unwrap()
}

/// What a desktop leaves on the card when it lets the display go:
/// connector `conn` on `crtc`, the desktop's framebuffer on that CRTC's
/// primary plane and its pointer on that CRTC's cursor plane, and every
/// other CRTC off with no plane on it. On the maintainer's machine KWin
/// left DP-8 that way on crtc-0, with its own primary plane on it, after
/// vtium had set DP-8 on another CRTC.
fn desktop_leaves(card: &FakeCard, conn: u32, crtc: u32) {
    let mut s = card.state();
    let at = crtc - 100;
    for other in s.crtcs.clone() {
        s.enabled.insert(other, false);
        s.active.insert(other, false);
        s.crtc_modes.remove(&other);
        s.modes.remove(&other);
    }
    s.plane_crtc.clear();
    s.plane_fb.clear();
    s.bind(conn, crtc);
    s.enabled.insert(crtc, true);
    s.active.insert(crtc, true);
    s.crtc_modes.insert(crtc, mode(640, 480, 60, true));
    s.modes
        .insert(crtc, mode_bytes(&mode(640, 480, 60, true).0));
    s.fbs.insert(88, (640, 480));
    s.fbs.insert(89, (64, 64));
    for (plane, fb) in [(300 + 2 * at, 88), (301 + 2 * at, 89)] {
        s.plane_crtc.insert(plane, crtc);
        s.plane_fb.insert(plane, fb);
    }
}

// A desktop that held the display may leave its connector on another CRTC
// than the one vtium set it on, as KWin left DP-8 on the maintainer's
// machine (vtium/vtium#249). The wake-up sets the display on the CRTC its
// connector is on now, as a first start does, with that CRTC's planes.
// Setting the display on its old CRTC would take the connector off a CRTC
// the desktop left lit, which the kernel refuses with EINVAL whatever
// mode the commit sets, so no wake-up ever drew again.
// covers: platform.vt-switch
#[test]
fn a_wake_up_follows_the_display_to_the_crtc_the_desktop_left_it_on() {
    let mut v = awake(two_crtcs());
    assert_eq!(v.card().state().bound.get(&A), Some(&100));
    v.setup_cursor(DisplayId(A), &[0xff00_0000; 4], 2, 2, (0, 0))
        .unwrap();
    v.show_cursor(DisplayId(A), 10, 10).unwrap();
    v.commit(DisplayId(A)).unwrap();
    flip(&mut v);
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), A, 101);
    logs::capture();
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A)), Event::Awake]);
    assert!(
        logs::at_least(Level::Error).is_empty(),
        "{:?}",
        logs::at_least(Level::Error)
    );
    let fb = drawn(&mut v, A, 0x66);
    assert!(v.card().shows(101, fb), "{:?}", v.card().state());
    let cursor = v.outputs[0].cursor.as_ref().unwrap().fb;
    let s = v.card().state();
    assert_eq!(s.bound.get(&A), Some(&101));
    assert_eq!(s.plane_crtc.get(&303), Some(&101), "the pointer follows");
    assert_eq!(s.plane_fb.get(&303), Some(&cursor));
    assert_eq!(
        s.plane_crtc.get(&301),
        None,
        "CRTC 100's cursor plane is off"
    );
    assert_eq!(s.active.get(&100), Some(&false), "CRTC 100 stays off");
}

// A display plugged in while the VT was away is placed together with the
// displays bound earlier, after them, so it never takes the CRTC one of
// them follows its connector to: A follows to CRTC 101, B takes 100, and
// each display shows its own frame on a CRTC of its own.
#[test]
fn a_display_plugged_in_while_away_leaves_the_crtc_a_display_follows_to() {
    let v = two_crtcs();
    v.card()
        .state()
        .encoders
        .get_mut(&201)
        .unwrap()
        .possible_crtcs = 0b11;
    let mut v = awake(v);
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), A, 101);
    v.card().state().listed.push(B);
    v.wake_up().unwrap();
    assert_eq!(
        events(&mut v),
        [
            Event::Redraw(DisplayId(A)),
            Event::Added(DisplayId(B)),
            Event::Awake
        ]
    );
    let a = drawn(&mut v, A, 0x66);
    let b = drawn(&mut v, B, 0x77);
    assert!(v.card().shows(101, a), "{:?}", v.card().state());
    assert!(v.card().shows(100, b), "{:?}", v.card().state());
}

/// A card with displays A and B, awake: A's encoder drives CRTCs 100 and
/// 101, and B's the CRTCs the bits of `b_crtcs` name. Before the first
/// scan the card shows A on `a` and B on `b`, as another program left
/// them.
fn a_and_b(b_crtcs: u32, a: u32, b: u32) -> Drm2d<FakeCard> {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
    ]);
    {
        let mut s = card.state();
        s.encoders.get_mut(&200).unwrap().possible_crtcs = 0b11;
        s.encoders.get_mut(&201).unwrap().possible_crtcs = b_crtcs;
        s.bind(A, a);
        s.bind(B, b);
    }
    awake(Drm2d::with(card, ModePolicy::default()).unwrap())
}

// A desktop that turned a display off leaves its connector on no CRTC.
// That display keeps its own CRTC where it is free, so it never pushes a
// display the desktop left lit off the CRTC that display is on: here B,
// whose encoder drives only CRTC 100, keeps 100, and A keeps 101.
#[test]
fn a_display_the_desktop_turned_off_keeps_its_crtc() {
    let mut v = a_and_b(0b01, 101, 100);
    assert_eq!(v.card().state().bound.get(&A), Some(&101));
    assert_eq!(v.card().state().bound.get(&B), Some(&100));
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), B, 100);
    v.card().state().bind(A, 0);
    logs::capture();
    v.wake_up().unwrap();
    assert!(
        logs::at_least(Level::Error).is_empty(),
        "{:?}",
        logs::at_least(Level::Error)
    );
    let a = drawn(&mut v, A, 0x66);
    let b = drawn(&mut v, B, 0x77);
    assert!(v.card().shows(101, a), "{:?}", v.card().state());
    assert!(v.card().shows(100, b), "{:?}", v.card().state());
}

// The displays whose connector the desktop left on a CRTC are placed
// first, so a display it left lit keeps its CRTC: B stays on CRTC 100,
// where the desktop left it, and A, which the desktop turned off, takes
// 101, though A had 100 before.
#[test]
fn a_display_the_desktop_left_lit_keeps_its_crtc() {
    let mut v = a_and_b(0b11, 100, 101);
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), B, 100);
    v.card().state().bind(A, 0);
    v.wake_up().unwrap();
    let a = drawn(&mut v, A, 0x66);
    let b = drawn(&mut v, B, 0x77);
    assert!(v.card().shows(100, b), "{:?}", v.card().state());
    assert!(v.card().shows(101, a), "{:?}", v.card().state());
}

// A display whose connector the desktop left on no CRTC keeps its own
// CRTC where no display took it, rather than move to the first free one.
#[test]
fn a_display_on_no_crtc_keeps_its_own_where_it_is_free() {
    let v = two_crtcs();
    v.card().state().bind(A, 101);
    let mut v = awake(v);
    assert_eq!(v.card().state().bound.get(&A), Some(&101));
    v.sleep();
    v.events().for_each(drop);
    {
        let mut s = v.card().state();
        for crtc in [100, 101] {
            s.enabled.insert(crtc, false);
            s.active.insert(crtc, false);
            s.crtc_modes.remove(&crtc);
            s.modes.remove(&crtc);
        }
        s.plane_crtc.clear();
        s.plane_fb.clear();
        s.bind(A, 0);
    }
    v.wake_up().unwrap();
    let a = drawn(&mut v, A, 0x66);
    assert!(v.card().shows(101, a), "{:?}", v.card().state());
}

// A wake-up finds a CRTC for every display where the card has one for
// each. Here the desktop put A on CRTC 100, the only CRTC B's encoder
// drives, and turned B off. A display placed alone would take A's lit
// CRTC from B, so the wake-up moves A to 101, which its encoder also
// drives, and B keeps 100.
#[test]
fn a_wake_up_moves_a_display_off_the_only_crtc_another_can_take() {
    let mut v = a_and_b(0b01, 101, 100);
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), A, 100);
    logs::capture();
    v.wake_up().unwrap();
    assert_eq!(
        events(&mut v),
        [
            Event::Redraw(DisplayId(A)),
            Event::Redraw(DisplayId(B)),
            Event::Awake
        ]
    );
    assert!(
        logs::at_least(Level::Warn).is_empty(),
        "{:?}",
        logs::at_least(Level::Warn)
    );
    let a = drawn(&mut v, A, 0x66);
    let b = drawn(&mut v, B, 0x77);
    assert!(v.card().shows(101, a), "{:?}", v.card().state());
    assert!(v.card().shows(100, b), "{:?}", v.card().state());
}

// Where a display that the desktop turned off can only get a CRTC by
// moving others, the wake-up moves a display the desktop also turned off
// before one it left lit. Here A, lit on CRTC 100, can drive 100 and 102,
// B 101 and 102, and C 100 and 101. C takes 101 by moving B to 102, and
// A keeps 100, where moving A to 102 would have freed 100 for C as well.
#[test]
fn a_wake_up_moves_a_display_left_off_before_one_left_lit() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
        (43, vec![mode(640, 480, 60, true)]),
    ]);
    {
        let mut s = card.state();
        s.encoders.get_mut(&200).unwrap().possible_crtcs = 0b101;
        s.encoders.get_mut(&201).unwrap().possible_crtcs = 0b110;
        s.encoders.get_mut(&202).unwrap().possible_crtcs = 0b011;
        s.bind(A, 102);
        s.bind(B, 101);
        s.bind(43, 100);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), A, 100);
    v.card().state().bind(B, 0);
    v.card().state().bind(43, 0);
    v.wake_up().unwrap();
    let a = drawn(&mut v, A, 0x66);
    let b = drawn(&mut v, B, 0x77);
    let c = drawn(&mut v, 43, 0x88);
    assert!(v.card().shows(100, a), "{:?}", v.card().state());
    assert!(v.card().shows(102, b), "{:?}", v.card().state());
    assert!(v.card().shows(101, c), "{:?}", v.card().state());
}

/// Puts connector `conn` on `crtc` with a framebuffer on that CRTC's
/// primary plane, and turns `from` off, as another program does when it
/// moves a display.
fn moved(card: &FakeCard, conn: u32, from: u32, crtc: u32) {
    let mut s = card.state();
    s.enabled.insert(from, false);
    s.active.insert(from, false);
    s.crtc_modes.remove(&from);
    s.modes.remove(&from);
    s.plane_crtc.retain(|_, c| *c != from);
    s.plane_fb.retain(|p, _| *p != 300 + 2 * (from - 100));
    s.bind(conn, crtc);
    s.enabled.insert(crtc, true);
    s.active.insert(crtc, true);
    s.crtc_modes.insert(crtc, mode(640, 480, 60, true));
    s.modes
        .insert(crtc, mode_bytes(&mode(640, 480, 60, true).0));
    s.fbs.insert(88, (640, 480));
    s.plane_crtc.insert(300 + 2 * (crtc - 100), crtc);
    s.plane_fb.insert(300 + 2 * (crtc - 100), 88);
}

// A modeset turns off each lit CRTC that only its displays' connectors
// are on and that no display takes, as the connectors move to their own
// CRTCs. Here A's connector shows on CRTC 101 while vtium has A on 100,
// as where vtium could not read which CRTC another program left it on,
// and a display plugged in sets every mode: CRTC 101 goes off, A shows
// on 100, and C on 102.
#[test]
fn a_modeset_turns_off_a_lit_crtc_its_displays_connectors_leave() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
        (43, vec![mode(640, 480, 60, true)]),
    ]);
    {
        let mut s = card.state();
        s.listed.retain(|&c| c == A);
        s.encoders.get_mut(&200).unwrap().possible_crtcs = 0b011;
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(v.card().state().bound.get(&A), Some(&100));
    moved(v.card(), A, 100, 101);
    v.card().state().listed.push(43);
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(43))]);
    let a = drawn(&mut v, A, 0x66);
    assert!(v.card().shows(100, a), "{:?}", v.card().state());
    let s = v.card().state();
    assert_eq!(s.active.get(&101), Some(&false), "CRTC 101 is off");
    assert_eq!(s.plane_crtc.get(&302), None, "with its plane");
    assert_eq!(s.bound.get(&43), Some(&102));
}

// Where vtium cannot read which CRTC a connector is on, the display keeps
// its own CRTC, and the modeset turns off the CRTC the desktop left the
// connector on, read from the connector's `CRTC_ID`.
#[test]
fn a_wake_up_that_cannot_read_the_encoder_turns_the_desktops_crtc_off() {
    let mut v = awake(two_crtcs());
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), A, 101);
    v.card().state().failing.push("encoder");
    logs::capture();
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A)), Event::Awake]);
    assert!(
        logs::at_least(Level::Error).is_empty(),
        "{:?}",
        logs::at_least(Level::Error)
    );
    let a = drawn(&mut v, A, 0x66);
    assert!(v.card().shows(100, a), "{:?}", v.card().state());
    assert_eq!(v.card().state().active.get(&101), Some(&false));
}

// A desktop that turns its displays off to save power (DPMS) leaves a
// CRTC with its mode and ACTIVE=0. vtium turns such a CRTC off in a
// blocking commit with no flip event before the modeset: the kernel
// refuses a flip event on a CRTC that is off and stays off
// (`drm_atomic_crtc_check`), and it refuses a CRTC left out of the
// commit as well, since that CRTC keeps its mode with no connector on it.
// Here vtium cannot read which CRTC the encoder drives, so A keeps CRTC
// 100, and CRTC 101 goes off.
#[test]
fn a_wake_up_turns_off_a_crtc_the_desktop_left_with_a_mode_but_inactive() {
    let mut v = awake(two_crtcs());
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), A, 101);
    v.card().state().active.insert(101, false);
    v.card().state().failing.push("encoder");
    logs::capture();
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A)), Event::Awake]);
    assert!(
        logs::at_least(Level::Error).is_empty(),
        "{:?}",
        logs::at_least(Level::Error)
    );
    let a = drawn(&mut v, A, 0x66);
    assert!(v.card().shows(100, a), "{:?}", v.card().state());
    let s = v.card().state();
    assert_eq!(s.enabled.get(&101), Some(&false), "CRTC 101 is off");
    assert_eq!(s.crtc_modes.get(&101), None, "with no mode");
    assert_eq!(s.plane_crtc.get(&302), None, "and no plane on it");
}

/// A card with displays A and B, B disconnected, each encoder able to
/// drive CRTCs 100 and 101, awake with A on CRTC 100. Then the desktop
/// leaves A and B both on CRTC 101, and vtium cannot read which CRTC an
/// encoder drives, so A keeps CRTC 100 at the wake-up.
fn a_beside_b_on_101() -> Drm2d<FakeCard> {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
    ]);
    {
        let mut s = card.state();
        s.connectors.get_mut(&B).unwrap().connected = false;
        s.encoders.get_mut(&200).unwrap().possible_crtcs = 0b11;
        s.encoders.get_mut(&201).unwrap().possible_crtcs = 0b11;
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(v.card().state().bound.get(&A), Some(&100));
    assert_eq!(v.displays().count(), 1, "B is no display");
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), A, 101);
    v.card().state().bind(B, 101);
    v.card().state().failing.push("encoder");
    v
}

// A CRTC that a display's connector shares with a connector no display
// drives stays as it is when the display leaves it. Here B, which the
// card lists but which is disconnected, is on CRTC 101 beside A. A keeps
// CRTC 100, and 101 stays on with B and the desktop's frame.
#[test]
fn a_crtc_a_displays_connector_shares_with_another_stays_on() {
    let mut v = a_beside_b_on_101();
    logs::capture();
    v.wake_up().unwrap();
    assert!(
        logs::at_least(Level::Error).is_empty(),
        "{:?}",
        logs::at_least(Level::Error)
    );
    let a = drawn(&mut v, A, 0x66);
    assert!(v.card().shows(100, a), "{:?}", v.card().state());
    let s = v.card().state();
    assert_eq!(s.active.get(&101), Some(&true), "CRTC 101 stays on");
    assert_eq!(s.bound.get(&B), Some(&101), "with B on it");
    assert_eq!(
        s.plane_fb.get(&302),
        Some(&88),
        "showing the desktop's frame"
    );
}

// Where vtium cannot read which CRTC one of the card's connectors is on,
// that connector might share a CRTC with a display's connector, so the
// modeset turns no CRTC off. Here B's properties cannot be read, and CRTC
// 101 stays on with B. B's encoder shows it on 101, which no display
// takes, so the modeset warns of nothing it cannot take off a display's
// CRTC.
#[test]
fn a_connector_whose_crtc_cannot_be_read_keeps_every_crtc_on() {
    let mut v = a_beside_b_on_101();
    v.card().state().unreadable.push(B);
    logs::capture();
    v.wake_up().unwrap();
    assert!(
        logs::at_least(Level::Error).is_empty(),
        "{:?}",
        logs::at_least(Level::Error)
    );
    let warned = logs::at_least(Level::Warn);
    assert!(
        warned
            .iter()
            .any(|l| l.contains("cannot read which CRTC connector 42 is on")),
        "{warned:?}"
    );
    assert!(
        !warned.iter().any(|l| l.contains("cannot take connector")),
        "{warned:?}"
    );
    let a = drawn(&mut v, A, 0x66);
    assert!(v.card().shows(100, a), "{:?}", v.card().state());
    let s = v.card().state();
    assert_eq!(s.active.get(&101), Some(&true), "CRTC 101 stays on");
    assert_eq!(s.bound.get(&B), Some(&101), "with B on it");
}

// A display placed on a CRTC that a connector vtium does not bind is on
// takes that connector off it. Here the card has two CRTCs and three
// monitors. vtium lights A on 100 and B on 101; while it is away a desktop
// lights C on 100 and B on 101 and leaves A on none. The wake-up puts A
// back on 100 and finds no CRTC for C, which stays unbound. The modeset
// takes C off 100, so the card never sees C and A share 100, a clone their
// encoders cannot drive (`drm_atomic_check_valid_clones`), and the
// wake-up lights A and B. The legacy CRTC set of A takes C off 100 as it
// sets A there (`update_output_state`).
#[test]
fn a_display_takes_its_crtc_from_a_connector_vtium_does_not_bind() {
    const C: u32 = 43;
    for atomic in [true, false] {
        let modes = vec![mode(640, 480, 60, true)];
        let card = FakeCard::new(&[(A, modes.clone()), (B, modes.clone()), (C, modes)]);
        {
            let mut s = card.state();
            s.atomic = atomic;
            s.crtcs.retain(|&c| c != 102);
            s.planes.remove(&304);
            s.planes.remove(&305);
            for e in 200..203 {
                s.encoders.get_mut(&e).unwrap().possible_crtcs = 0b11;
            }
            s.listed.retain(|&c| c != C);
        }
        let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
        assert_eq!(v.card().state().bound.get(&A), Some(&100));
        assert_eq!(v.card().state().bound.get(&B), Some(&101));
        v.sleep();
        v.events().for_each(drop);
        desktop_leaves(v.card(), C, 100);
        {
            let mut s = v.card().state();
            s.bind(A, 0);
            s.bind(B, 101);
            s.enabled.insert(101, true);
            s.active.insert(101, true);
            s.crtc_modes.insert(101, mode(640, 480, 60, true));
            s.modes.insert(101, mode_bytes(&mode(640, 480, 60, true).0));
            s.listed.push(C);
        }
        v.wake_up().unwrap();
        assert_eq!(
            events(&mut v),
            [
                Event::Redraw(DisplayId(A)),
                Event::Redraw(DisplayId(B)),
                Event::Awake
            ],
            "atomic {atomic}"
        );
        let s = v.card().state();
        assert_eq!(
            [A, B, C].map(|c| s.bound.get(&c).copied().filter(|&on| on != 0)),
            [Some(100), Some(101), None],
            "atomic {atomic}"
        );
    }
}

// The event of a flip whose display is let go while the flip is in flight
// ends no other display's flip. Here A and B drive only CRTC 100. A's
// frame is in flight when A is unplugged and B plugged in; the kernel
// completes A's flip before it takes B's modeset (`stall_checks`), but
// vtium reads A's event only after the modeset. B's flip stays in flight
// until its own event, and B lends no token before it.
#[test]
fn the_event_of_a_display_let_go_ends_no_later_flip() {
    let card = reaching(&[0b1, 0b1], 1);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    frame(&mut v, &[DOT]).unwrap();
    v.card().complete_flips();
    {
        let mut s = v.card().state();
        s.listed.retain(|&c| c != A);
        s.connectors.remove(&A);
        s.listed.push(B);
    }
    v.poll().unwrap();
    assert!(v.is_flipping(DisplayId(B)), "B's modeset flips");
    v.dispatch().unwrap();
    assert!(v.is_flipping(DisplayId(B)), "A's event ends no flip of B's");
    assert!(!lends(&mut v, B));
    flip(&mut v);
    assert!(lends(&mut v, B));
}

// A flip's event that a display let go never gets is not waited for past
// the flip's bound. Here A's frame is in flight when A is unplugged and B
// plugged in, and A's event is lost. Once the bound on it runs out, the
// next event on CRTC 100 is B's own, and ends B's flip.
#[test]
fn a_lost_event_of_a_display_let_go_ends_no_later_flip_past_its_bound() {
    let card = reaching(&[0b1, 0b1], 1);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    frame(&mut v, &[DOT]).unwrap();
    {
        let mut s = v.card().state();
        // The event is lost: the card forgets it.
        s.pending.clear();
        s.listed.retain(|&c| c != A);
        s.connectors.remove(&A);
        s.listed.push(B);
    }
    v.poll().unwrap();
    assert!(v.is_flipping(DisplayId(B)), "B's modeset flips");
    v.stale_expired(100);
    flip(&mut v);
    assert!(!v.is_flipping(DisplayId(B)), "B's own event ends its flip");
    assert!(lends(&mut v, B));
}

// A connector vtium cannot read that is on a CRTC a display takes is
// warned of, as the card may refuse the commit that leaves it there. Here
// B, which is disconnected, is on CRTC 100 beside A, which their encoders
// can clone, and B's properties cannot be read, so vtium cannot take it off.
#[test]
fn an_unreadable_connector_on_a_displays_crtc_is_warned_of() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
    ]);
    {
        let mut s = card.state();
        s.connectors.get_mut(&B).unwrap().connected = false;
        s.encoders.get_mut(&200).unwrap().possible_crtcs = 0b11;
        s.encoders.get_mut(&201).unwrap().possible_crtcs = 0b11;
        s.clones.push((200, 201));
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    v.sleep();
    flip(&mut v);
    v.events().for_each(drop);
    desktop_leaves(v.card(), A, 100);
    v.card().state().bind(B, 100);
    v.card().state().unreadable.push(B);
    logs::capture();
    v.wake_up().unwrap();
    let warned = logs::at_least(Level::Warn);
    assert!(
        warned
            .iter()
            .any(|l| l.contains("cannot take connector 42 off CRTC 100")),
        "{warned:?}"
    );
}

// A display that moves to a CRTC with no cursor plane gives its pointer
// image up, so the owner draws the pointer itself.
#[test]
fn a_display_moved_to_a_crtc_with_no_cursor_plane_gives_the_cursor_up() {
    let v = two_crtcs();
    v.card().state().planes.remove(&303);
    let mut v = awake(v);
    v.setup_cursor(DisplayId(A), &[0xff00_0000; 4], 2, 2, (0, 0))
        .unwrap();
    v.show_cursor(DisplayId(A), 10, 10).unwrap();
    v.commit(DisplayId(A)).unwrap();
    flip(&mut v);
    let fb = v.outputs[0].cursor.as_ref().unwrap().fb;
    assert!(v.hardware_cursor(DisplayId(A)));
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), A, 101);
    v.wake_up().unwrap();
    assert!(
        !v.hardware_cursor(DisplayId(A)),
        "the owner draws the pointer"
    );
    assert!(
        !v.card().state().fbs.contains_key(&fb),
        "the image's framebuffer is freed"
    );
    let shown = drawn(&mut v, A, 0x66);
    assert!(v.card().shows(101, shown), "{:?}", v.card().state());
}

/// A card with connectors A and B, whose encoders each drive every one of
/// its `crtcs` CRTCs, as a DisplayPort multi-stream port's do on amdgpu,
/// awake with A on CRTC `at`, where the desktop left it. B is not listed:
/// it is the connector the port's monitor comes back as, so the two have
/// the port's one `PATH`.
fn one_port(crtcs: usize, at: u32) -> Drm2d<FakeCard> {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
    ]);
    {
        let mut s = card.state();
        s.listed.retain(|&c| c == A);
        s.crtcs.truncate(crtcs);
        let primaries = 300 + 2 * u32::try_from(crtcs).unwrap();
        s.planes.retain(|&p, _| p == 399 || p < primaries);
        let all = (1 << crtcs) - 1;
        for e in [200, 201] {
            s.encoders.get_mut(&e).unwrap().possible_crtcs = all;
        }
        s.bind(A, at);
    }
    for conn in [A, B] {
        card.set_path(conn, b"mst:40-1\0");
    }
    let v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(v.card().state().bound.get(&A), Some(&at));
    v
}

/// The monitor on A drops and is found again as connector B, between two
/// scans, as DP-8 did on the maintainer's machine (vtium/vtium#252).
fn back_as_b(v: &Drm2d<FakeCard>) {
    let mut s = v.card().state();
    s.connectors.remove(&A);
    s.listed = vec![B];
}

// A scan lets go of the displays that are gone before it binds the new
// connectors, so a monitor that comes back under a new connector id in one
// scan takes back the CRTC its old display held, the one the desktop uses
// too, and never moves to another.
#[test]
fn a_connector_back_under_a_new_id_keeps_its_crtc() {
    let mut v = one_port(2, 100);
    back_as_b(&v);
    logs::capture();
    v.poll().unwrap();
    assert_eq!(
        events(&mut v),
        [Event::Removed(DisplayId(A)), Event::Added(DisplayId(B))]
    );
    assert!(
        logs::at_least(Level::Warn).is_empty(),
        "{:?}",
        logs::at_least(Level::Warn)
    );
    let b = drawn(&mut v, B, 0x66);
    assert!(v.card().shows(100, b), "{:?}", v.card().state());
    assert_ne!(
        v.card().state().active.get(&101),
        Some(&true),
        "no other CRTC is lit"
    );
}

// On a card with one CRTC, the connector that comes back binds at the
// scan that finds it, rather than wait for the next scan with no CRTC.
#[test]
fn a_connector_back_under_a_new_id_on_a_one_crtc_card_binds_at_once() {
    let mut v = one_port(1, 100);
    back_as_b(&v);
    logs::capture();
    v.poll().unwrap();
    assert_eq!(
        events(&mut v),
        [Event::Removed(DisplayId(A)), Event::Added(DisplayId(B))]
    );
    assert!(
        logs::at_least(Level::Warn).is_empty(),
        "{:?}",
        logs::at_least(Level::Warn)
    );
    let b = drawn(&mut v, B, 0x66);
    assert!(v.card().shows(100, b), "{:?}", v.card().state());
}

// The connector that comes back takes the CRTC its old display held, as
// its `PATH` names the same port, though another CRTC comes first in the
// card's list: here the desktop had the monitor on CRTC 101, and CRTC 100
// is free.
#[test]
fn a_connector_back_under_a_new_id_takes_back_a_crtc_that_is_not_the_first() {
    let mut v = one_port(2, 101);
    back_as_b(&v);
    v.poll().unwrap();
    assert_eq!(
        events(&mut v),
        [Event::Removed(DisplayId(A)), Event::Added(DisplayId(B))]
    );
    let b = drawn(&mut v, B, 0x66);
    assert!(v.card().shows(101, b), "{:?}", v.card().state());
}

// A monitor found by its EDID takes back the CRTC its old display held as
// well, where its connector has no `PATH`.
#[test]
fn a_monitor_back_under_a_new_id_with_its_edid_takes_back_its_crtc() {
    let dir = sysfs_dir("back-edid");
    for name in ["HDMI-A-1", "HDMI-A-2"] {
        write_edid(&dir, name, b"SAME000001", (60, 34));
    }
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
    ]);
    {
        let mut s = card.state();
        s.listed.retain(|&c| c == A);
        s.sysfs = Some(dir.to_path_buf());
        for e in [200, 201] {
            s.encoders.get_mut(&e).unwrap().possible_crtcs = 0b11;
        }
        s.bind(A, 101);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    back_as_b(&v);
    v.poll().unwrap();
    let b = drawn(&mut v, B, 0x66);
    assert!(v.card().shows(101, b), "{:?}", v.card().state());
}

/// Two monitors of one model with no serial number in their EDIDs, on A
/// and B, which the card has on CRTCs 102 and 103, drop together and come
/// back as C and D. With `paths`, A and B sit on the ports `mst:40-1` and
/// `mst:40-2` of one multi-stream hub, and C comes back on B's port and D
/// on A's. Returns the CRTCs C and D show their first frames on.
fn one_model_back(test: &str, paths: bool) -> (u32, u32) {
    const C: u32 = 43;
    const D: u32 = 44;
    let dir = sysfs_dir(test);
    for name in ["HDMI-A-1", "HDMI-A-2", "HDMI-A-3", "HDMI-A-4"] {
        write_edid(&dir, name, b"\0\0\0\0\0\0\0\0\0\0", (60, 34));
    }
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
        (C, vec![mode(640, 480, 60, true)]),
        (D, vec![mode(640, 480, 60, true)]),
    ]);
    {
        let mut s = card.state();
        s.listed.retain(|&c| c == A || c == B);
        s.sysfs = Some(dir.to_path_buf());
        for e in [200, 201, 202, 203] {
            s.encoders.get_mut(&e).unwrap().possible_crtcs = 0b1111;
        }
        s.bind(A, 102);
        s.bind(B, 103);
    }
    if paths {
        for (conn, port) in [(A, 1), (B, 2), (C, 2), (D, 1)] {
            card.set_path(conn, format!("mst:40-{port}\0").as_bytes());
        }
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    {
        let mut s = v.card().state();
        s.connectors.remove(&A);
        s.connectors.remove(&B);
        s.listed = vec![C, D];
    }
    v.poll().unwrap();
    let c = drawn(&mut v, C, 0x66);
    let d = drawn(&mut v, D, 0x77);
    drop(dir);
    let on = |fb| {
        [100, 101, 102, 103]
            .into_iter()
            .find(|&crtc| v.card().shows(crtc, fb))
            .unwrap()
    };
    (on(c), on(d))
}

// Two monitors of one model come back on their ports in the other order,
// and each takes back the CRTC its own port had: where both connectors
// have a `PATH`, the port decides, though the EDIDs match both ways.
#[test]
fn monitors_of_one_model_back_on_their_ports_take_back_their_own_crtcs() {
    assert_eq!(one_model_back("same-edid-paths", true), (103, 102));
}

// Two monitors of one model with no `PATH` come back, and together they
// take back both CRTCs they held: a CRTC one display takes back is not
// offered to the next, so the second takes the other CRTC freed, not the
// first free one, and no CRTC is left lit for a gone monitor.
#[test]
fn monitors_of_one_model_without_paths_take_back_both_crtcs() {
    assert_eq!(one_model_back("same-edid-no-paths", false), (102, 103));
}

/// A card with a CRTC for each of `crtcs` connectors, 41 on, each at
/// 640x480, whose encoders drive the CRTCs `reach` gives, a bit per CRTC
/// in the card's order, and which lists only the first `listed` of them.
fn reaching(reach: &[u32], listed: usize) -> FakeCard {
    let ids: Vec<(u32, Vec<Mode>)> = (0..reach.len())
        .map(|i| {
            (
                A + u32::try_from(i).unwrap(),
                vec![mode(640, 480, 60, true)],
            )
        })
        .collect();
    let card = FakeCard::new(&ids);
    {
        let mut s = card.state();
        for (i, &crtcs) in reach.iter().enumerate() {
            let encoder = 200 + u32::try_from(i).unwrap();
            s.encoders.get_mut(&encoder).unwrap().possible_crtcs = crtcs;
        }
        s.listed.truncate(listed);
    }
    card
}

/// The lines logged since the capture that say a display moves.
fn moves() -> Vec<String> {
    logs::at_least(Level::Info)
        .into_iter()
        .filter(|l| l.contains(" moves from CRTC "))
        .collect()
}

// A hotplug moves a lit display only where that is the only way to light
// the new one. Here A is lit on CRTC 100, and its encoder drives 100 and
// 101; B, plugged in, drives only 100. A moves to 101 and B takes 100, in
// one modeset that sets A's mode on 101 anew, and both are lit at once,
// A showing the frame it showed before. A later hotplug that changes
// nothing moves nothing and commits nothing.
#[test]
fn a_hotplug_moves_a_lit_display_when_that_is_the_only_way_to_light_the_new_one() {
    for atomic in [true, false] {
        let card = reaching(&[0b11, 0b01], 1);
        card.state().atomic = atomic;
        let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
        let shown = drawn(&mut v, A, 0x55);
        let crtc_sets = v.card().state().set_crtcs.len();
        v.card().state().listed.push(B);
        logs::capture();
        v.poll().unwrap();
        assert_eq!(
            events(&mut v),
            [Event::Added(DisplayId(B))],
            "atomic {atomic}"
        );
        assert_eq!(
            moves(),
            ["display HDMI-A-1 moves from CRTC 100 to CRTC 101"],
            "atomic {atomic}"
        );
        assert!(logs::at_least(Level::Error).is_empty(), "atomic {atomic}");
        if atomic {
            let modeset = v.card().last_commit().unwrap();
            assert_eq!(modeset.get(A, "CRTC_ID"), Some(101));
            assert_eq!(modeset.get(B, "CRTC_ID"), Some(100));
            assert!(
                modeset.get(101, "MODE_ID").is_some_and(|m| m != 0),
                "a full modeset of A on 101"
            );
        } else {
            let sets = v.card().state().set_crtcs[crtc_sets..].to_vec();
            let on: Vec<(u32, u32)> = sets
                .iter()
                .map(|&(crtc, _, conn, _)| (conn, crtc))
                .collect();
            assert_eq!(on, [(A, 101), (B, 100)]);
        }
        flip(&mut v);
        if atomic {
            assert!(
                v.card().shows(101, shown),
                "A shows its frame on 101: {:?}",
                v.card().state()
            );
        }
        // B draws first: on the legacy path no flip has started on 100
        // since A left it, so the flip of B's first frame there is B's
        // alone, though A's last flip was on 100.
        let b = drawn(&mut v, B, 0x77);
        let a = drawn(&mut v, A, 0x66);
        if atomic {
            assert!(v.card().shows(101, a), "{:?}", v.card().state());
            assert!(v.card().shows(100, b), "{:?}", v.card().state());
        } else {
            let flips = v.card().state().page_flips.clone();
            assert!(flips.ends_with(&[(100, b), (101, a)]), "{flips:?}");
        }
        // B's flip ended, so it draws again.
        let b = drawn(&mut v, B, 0x78);
        if !atomic {
            assert_eq!(v.card().state().page_flips.last(), Some(&(100, b)));
        }
        let commits = v.card().state().commits.len();
        let crtc_sets = v.card().state().set_crtcs.len();
        logs::capture();
        v.poll().unwrap();
        assert_eq!(events(&mut v), []);
        assert_eq!(moves(), Vec::<String>::new());
        assert_eq!(v.card().state().commits.len(), commits);
        assert_eq!(v.card().state().set_crtcs.len(), crtc_sets);
    }
}

// A lit display moved for a new one that the card then refuses on its new
// CRTC goes back. Here A is lit on CRTC 100 and its encoder drives 100 and
// 101; B, plugged in, drives only 100; and the card refuses any commit on
// 101, as past a bandwidth limit. The hotplug moves A to 101 for B, the
// card refuses that, and A goes back to 100 and lights there while B
// stays off, with no retry and no failed wake-up. A later hotplug moves
// nothing for B and commits nothing.
#[test]
fn a_lit_display_the_card_refuses_on_its_new_crtc_goes_back() {
    for atomic in [true, false] {
        let card = reaching(&[0b11, 0b01], 1);
        {
            let mut s = card.state();
            s.atomic = atomic;
            s.refused.push(101);
        }
        let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
        drawn(&mut v, A, 0x55);
        v.card().state().listed.push(B);
        logs::capture();
        v.poll().unwrap();
        assert_eq!(events(&mut v), [], "atomic {atomic}");
        assert_eq!(
            moves(),
            [
                "display HDMI-A-1 moves from CRTC 100 to CRTC 101",
                "display HDMI-A-1 moves from CRTC 101 to CRTC 100"
            ],
            "atomic {atomic}"
        );
        assert_eq!(v.waits(), (false, false), "atomic {atomic}: no retry");
        let a = drawn(&mut v, A, 0x66);
        if atomic {
            assert!(v.card().shows(100, a), "{:?}", v.card().state());
        } else {
            let s = v.card().state();
            assert_eq!(s.bound.get(&A), Some(&100), "{s:?}");
            assert_eq!(s.page_flips.last(), Some(&(100, a)), "{s:?}");
        }
        assert_ne!(v.card().state().bound.get(&B), Some(&100));
        let commits = v.card().state().commits.len();
        let sets = v.card().state().set_crtcs.len();
        logs::capture();
        v.poll().unwrap();
        assert_eq!(events(&mut v), []);
        assert_eq!(moves(), Vec::<String>::new());
        assert_eq!(v.card().state().commits.len(), commits);
        assert_eq!(v.card().state().set_crtcs.len(), sets);
        assert_eq!(v.waits(), (false, false));
    }
}

// A chain of lit displays moved for a new one goes back as a whole when
// the card refuses the last move. Here A is lit on CRTC 100 and drives 100
// and 101, C is lit on 101 and drives 101 and 102, and B, plugged in,
// drives only 100; the card refuses 102. The hotplug moves A to 101 and C
// to 102 for B, the card refuses C on 102, and A and C go back to 100 and
// 101 and light there, while B stays off. B is recorded as refused: it sat
// on 100, which A, sent back by C's refusal, was lit on.
#[test]
fn a_chain_of_lit_displays_the_card_refuses_goes_back() {
    const C: u32 = 43;
    for atomic in [true, false] {
        let card = reaching(&[0b011, 0b001, 0b110], 3);
        {
            let mut s = card.state();
            s.atomic = atomic;
            s.listed.retain(|&c| c != B);
        }
        let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
        v.card().state().refused.push(102);
        v.card().state().listed.insert(1, B);
        v.poll().unwrap();
        assert_eq!(events(&mut v), [], "atomic {atomic}");
        assert_eq!(v.waits(), (false, false), "atomic {atomic}");
        let a = drawn(&mut v, A, 0x55);
        let c = drawn(&mut v, C, 0x66);
        if atomic {
            assert!(v.card().shows(100, a), "{:?}", v.card().state());
            assert!(v.card().shows(101, c), "{:?}", v.card().state());
        } else {
            let s = v.card().state();
            assert_eq!(
                (s.bound.get(&A), s.bound.get(&C)),
                (Some(&100), Some(&101)),
                "{s:?}"
            );
            assert!(s.page_flips.ends_with(&[(100, a), (101, c)]), "{s:?}");
        }
        assert_eq!(v.card().state().bound.get(&B), None, "atomic {atomic}");
        assert_eq!(v.move_refused, [B], "atomic {atomic}");
    }
}

// Blanked, a hotplug moves no lit display: the modeset waits for the input
// that ends the blank, and a display with no DPMS property draws on
// meanwhile, on the CRTC its connector is on. Here A has no DPMS property
// and is lit on CRTC 100, and B, plugged in while blanked, drives only
// 100. A keeps drawing on 100 and B waits; the input that ends the blank
// moves A to 101 and lights B on 100.
#[test]
fn a_hotplug_while_blanked_moves_no_lit_display_until_input() {
    let card = reaching(&[0b11, 0b01], 1);
    card.state().no_dpms.push(A);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    let (mut blank, at) = blanked(&mut v);
    v.events().for_each(drop);
    let commits = v.card().state().commits.len();
    v.card().state().listed.push(B);
    logs::capture();
    v.poll().unwrap();
    assert_eq!(events(&mut v), []);
    assert_eq!(moves(), Vec::<String>::new());
    assert_eq!(v.card().state().commits.len(), commits, "nothing committed");
    let shown = drawn(&mut v, A, 0x55);
    assert!(v.card().shows(100, shown), "{:?}", v.card().state());
    activity(&mut v, &mut blank, at);
    assert_eq!(events(&mut v), [Event::Added(DisplayId(B))]);
    assert_eq!(
        moves(),
        ["display HDMI-A-1 moves from CRTC 100 to CRTC 101"]
    );
    let b = drawn(&mut v, B, 0x77);
    let a = drawn(&mut v, A, 0x66);
    assert!(v.card().shows(101, a), "{:?}", v.card().state());
    assert!(v.card().shows(100, b), "{:?}", v.card().state());
}

// A hotplug that can light its new displays without moving a lit one
// moves none. Here A is lit on CRTC 100, and B and C are plugged in
// together: B drives 101 and 102 and takes 101, the first free; C drives
// only 100 and 101. A could move to 102 to free 100 for C, but moving B,
// which is not lit yet, to 102 frees 101 for C, so A stays where it is and
// keeps its frame on screen.
#[test]
fn a_hotplug_moves_no_lit_display_where_the_new_ones_light_without_it() {
    const C: u32 = 43;
    let card = reaching(&[0b101, 0b110, 0b011], 1);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    let shown = drawn(&mut v, A, 0x55);
    v.card().state().listed.extend([B, C]);
    logs::capture();
    v.poll().unwrap();
    assert_eq!(
        events(&mut v),
        [Event::Added(DisplayId(B)), Event::Added(DisplayId(C))]
    );
    assert_eq!(moves(), Vec::<String>::new());
    let modeset = v.card().last_commit().unwrap();
    assert_eq!(
        [A, B, C].map(|id| modeset.get(id, "CRTC_ID")),
        [Some(100), Some(102), Some(101)]
    );
    flip(&mut v);
    assert!(v.card().shows(100, shown), "{:?}", v.card().state());
}

// Where a lit display must move, the hotplug moves as few lit displays as
// it can. Here A is lit on CRTC 100 and B on 101; C, plugged in, drives
// only 100. A drives every CRTC, and B drives 101 and 102. A could move to
// 101 with B moving on to 102, or straight to 102: it moves straight to
// 102, and B stays on 101.
#[test]
fn a_hotplug_moves_as_few_lit_displays_as_it_can() {
    const C: u32 = 43;
    let card = reaching(&[0b111, 0b110, 0b001], 2);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, A, 0x55);
    let b = drawn(&mut v, B, 0x66);
    v.card().state().listed.push(C);
    logs::capture();
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(C))]);
    assert_eq!(
        moves(),
        ["display HDMI-A-1 moves from CRTC 100 to CRTC 102"]
    );
    flip(&mut v);
    assert!(v.card().shows(101, b), "{:?}", v.card().state());
    let c = drawn(&mut v, C, 0x77);
    assert!(v.card().shows(100, c), "{:?}", v.card().state());
}

// Where no placement lights the new display, nothing moves. Here A is lit
// on CRTC 100, the only CRTC either encoder drives. B, plugged in, gets no
// CRTC, with an error, A stays lit, and nothing is committed. The next
// hotplug finds the same: one error again, and no commit, no event and no
// retry, so nothing loops.
#[test]
fn a_hotplug_that_cannot_light_the_new_display_moves_nothing() {
    let card = reaching(&[0b01, 0b01], 1);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    let shown = drawn(&mut v, A, 0x55);
    v.card().state().listed.push(B);
    let commits = v.card().state().commits.len();
    for _ in 0..2 {
        logs::capture();
        v.poll().unwrap();
        assert_eq!(events(&mut v), []);
        assert_eq!(
            logs::at_least(Level::Error),
            ["no free CRTC for HDMI-A-2"],
            "B waits"
        );
        assert_eq!(moves(), Vec::<String>::new());
        assert_eq!(v.card().state().commits.len(), commits);
        assert_eq!(
            v.waits(),
            (false, false),
            "no modeset waits and no retry runs"
        );
        assert!(v.card().shows(100, shown), "A stays lit on CRTC 100");
    }
}

// A lit display that must move while its flip is in flight moves once the
// flip ends. The flip's event comes for the CRTC the display left, which
// the new display takes: it ends the moving display's flip, and the
// modeset that waited for it runs.
#[test]
fn a_hotplug_moves_a_lit_display_once_its_flip_is_in() {
    let card = reaching(&[0b11, 0b01], 1);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, A, 0x55);
    fill(&mut v, A, 0x66, &[rect(0, 0, 640, 480)]).unwrap();
    v.events().for_each(drop);
    v.card().state().listed.push(B);
    let commits = v.card().real_commits().len();
    v.poll().unwrap();
    assert_eq!(v.waits(), (true, false), "the modeset waits for A's flip");
    assert_eq!(v.card().real_commits().len(), commits);
    flip(&mut v);
    assert_eq!(v.waits(), (false, false));
    assert_eq!(events(&mut v), [Event::Added(DisplayId(B))]);
    let a = drawn(&mut v, A, 0x77);
    let b = drawn(&mut v, B, 0x88);
    assert!(v.card().shows(101, a), "{:?}", v.card().state());
    assert!(v.card().shows(100, b), "{:?}", v.card().state());
}

// The first scan places its displays together, as a wake-up does, so it
// places every display wherever the card has a CRTC for each. Here the
// desktop left A lit on CRTC 100, the only CRTC B's encoder drives, and B
// off. Placed one at a time, A would keep 100 and B would get no CRTC; the
// first scan moves A to 101, which its encoder also drives, and B takes
// 100.
#[test]
fn a_fresh_start_on_the_desktops_leftovers_places_every_display() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
    ]);
    {
        let mut s = card.state();
        s.encoders.get_mut(&200).unwrap().possible_crtcs = 0b11;
        s.encoders.get_mut(&201).unwrap().possible_crtcs = 0b01;
    }
    desktop_leaves(&card, A, 100);
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    logs::capture();
    v.wake_up().unwrap();
    assert_eq!(
        events(&mut v),
        [
            Event::Added(DisplayId(A)),
            Event::Added(DisplayId(B)),
            Event::Awake
        ]
    );
    assert!(
        logs::at_least(Level::Warn).is_empty(),
        "{:?}",
        logs::at_least(Level::Warn)
    );
    let a = drawn(&mut v, A, 0x66);
    let b = drawn(&mut v, B, 0x77);
    assert!(v.card().shows(101, a), "{:?}", v.card().state());
    assert!(v.card().shows(100, b), "{:?}", v.card().state());
}

/// What a card's display A reads in its color properties now.
fn color(v: &Drm2d<FakeCard>) -> Color {
    v.card().state().color[&A]
}

/// The color state of an ordinary 8-bit sRGB display: `Colorspace` at
/// `Default`, no HDR metadata, and 8 bits per color, in amdgpu's range.
const SDR: Color = Color {
    colorspace: 0,
    hdr_metadata: 0,
    max_bpc: 8,
    bpc_range: (8, 16),
};

/// One display whose connector a desktop with HDR on left in BT.2020 with
/// HDR metadata and 16 bits per color, on a card whose calls are atomic or
/// not.
fn left_in_hdr(atomic: bool) -> Drm2d<FakeCard> {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    card.state().atomic = atomic;
    card.hdr(A);
    Drm2d::with(card, ModePolicy::default()).unwrap()
}

// vtium draws 8-bit sRGB, so each modeset sets the connector's color state
// to that: `Colorspace` to `Default`, no `HDR_OUTPUT_METADATA`, and `max
// bpc` to the 8 bits per color its buffers hold, whatever a desktop with HDR
// on left there, at the first scan and again at each wake-up
// (vtium/vtium#253).
#[test]
fn each_modeset_sets_the_color_state_a_desktop_left_back_to_8_bit_srgb() {
    let mut v = awake(left_in_hdr(true));
    assert_eq!(color(&v), SDR);
    let modeset = v.card().last_commit().unwrap();
    assert_eq!(modeset.get(A, "Colorspace"), Some(0));
    assert_eq!(modeset.get(A, "HDR_OUTPUT_METADATA"), Some(0));
    assert_eq!(modeset.get(A, "max bpc"), Some(8));
    v.sleep();
    flip(&mut v);
    v.card().hdr(A);
    logs::capture();
    v.wake_up().unwrap();
    assert_eq!(color(&v), SDR);
    assert!(
        logs::at_least(Level::Warn).is_empty(),
        "{:?}",
        logs::at_least(Level::Warn)
    );
}

// A connector with none of the color properties, as most are, sets its
// mode with none of them in its commit.
#[test]
fn a_connector_without_the_color_properties_sets_its_mode() {
    let mut v = one();
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A)), Event::Awake]);
    for c in &v.card().state().commits {
        assert!(
            c.props.iter().all(
                |(_, n, _)| !["Colorspace", "HDR_OUTPUT_METADATA", "max bpc"].contains(&n.as_str())
            ),
            "{c:?}"
        );
    }
}

// ADR-1401 D14: a driver that refuses the color properties vtium sets costs
// no display. When the test-only commit fails with them and passes without
// them, the mode is set without them, and a warning names the connector
// and says its color properties stay as vtium found them; for that
// connector the warning is logged once, and later refusals at debug level.
#[test]
fn a_color_state_the_driver_refuses_leaves_the_display_set() {
    let mut v = left_in_hdr(true);
    v.card()
        .state()
        .color_refused
        .extend(["Colorspace", "HDR_OUTPUT_METADATA", "max bpc"].map(|n| (A, n)));
    logs::capture();
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A)), Event::Awake]);
    let warned = logs::at_least(Level::Warn);
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(
        warned[0].contains("cannot set the color properties of HDMI-A-1")
            && warned[0].ends_with("its color properties stay as vtium found them"),
        "{warned:?}"
    );
    assert_eq!(color(&v).colorspace, 9, "the connector keeps what it had");
    let b = drawn(&mut v, A, 0x66);
    assert!(v.card().shows(100, b), "{:?}", v.card().state());
    v.sleep();
    flip(&mut v);
    logs::capture();
    v.wake_up().unwrap();
    assert!(
        logs::at_least(Level::Warn).is_empty(),
        "{:?}",
        logs::at_least(Level::Warn)
    );
}

/// Two displays whose connectors a desktop with HDR on left in BT.2020,
/// with HDR metadata and 16 bits per color, on a card that refuses to set
/// A's `refused` color properties.
fn two_in_hdr(refused: &[&'static str]) -> Drm2d<FakeCard> {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
    ]);
    card.hdr(A);
    card.hdr(B);
    card.state()
        .color_refused
        .extend(refused.iter().map(|&n| (A, n)));
    Drm2d::with(card, ModePolicy::default()).unwrap()
}

// A color property one connector refuses costs no other connector its
// reset, and the warning names the connector that refused (ADR-1401 D14).
// Where the card refuses only A's `max bpc`, A gets the rest of its reset
// and keeps its 16 bits per color; where it refuses A's `Colorspace`, A
// keeps all three as vtium found them. B is reset either way.
#[test]
fn a_color_property_one_connector_refuses_costs_no_other_its_reset() {
    for (refused, warning) in [
        ("max bpc", "cannot set `max bpc` of HDMI-A-1 for sRGB"),
        (
            "Colorspace",
            "cannot set the color properties of HDMI-A-1 for sRGB",
        ),
    ] {
        let mut v = two_in_hdr(&[refused]);
        logs::capture();
        v.wake_up().unwrap();
        assert_eq!(
            events(&mut v),
            [
                Event::Added(DisplayId(A)),
                Event::Added(DisplayId(B)),
                Event::Awake
            ]
        );
        let warned = logs::at_least(Level::Warn);
        assert_eq!(warned.len(), 1, "{refused}: {warned:?}");
        assert!(warned[0].starts_with(warning), "{refused}: {warned:?}");
        let s = v.card().state();
        assert_eq!(s.color[&B], SDR, "{refused}: B is reset");
        let a = s.color[&A];
        assert_eq!(a.max_bpc, 16, "{refused}: A keeps its bits per color");
        let reset = refused == "max bpc";
        assert_eq!(a.colorspace == 0, reset, "{refused}: {a:?}");
        assert_eq!(a.hdr_metadata == 0, reset, "{refused}: {a:?}");
    }
}

// Each connector that refuses gets a warning of its own in one modeset:
// here A refuses `max bpc` and B refuses `Colorspace`, and the log names
// each once.
#[test]
fn each_connector_that_refuses_is_warned_of_once() {
    let mut v = two_in_hdr(&["max bpc"]);
    v.card().state().color_refused.push((B, "Colorspace"));
    logs::capture();
    v.wake_up().unwrap();
    let warned = logs::at_least(Level::Warn);
    assert_eq!(warned.len(), 2, "{warned:?}");
    assert!(
        warned[0].starts_with("cannot set `max bpc` of HDMI-A-1 for sRGB"),
        "{warned:?}"
    );
    assert!(
        warned[1].starts_with("cannot set the color properties of HDMI-A-2 for sRGB"),
        "{warned:?}"
    );
}

// Where the connector's range for `max bpc` does not hold the 8 bits per color
// vtium draws, the modeset sets the value of the range nearest 8: the least
// of a range above 8, the greatest of a range below it (ADR-1401 D14).
#[test]
fn a_max_bpc_range_without_8_takes_its_nearest_value() {
    for (range, nearest) in [((10, 16), 10), ((6, 6), 6), ((6, 12), 8)] {
        let v = left_in_hdr(true);
        v.card().state().color.get_mut(&A).unwrap().bpc_range = range;
        let v = awake(v);
        assert_eq!(color(&v).max_bpc, nearest, "{range:?}");
        assert_eq!(color(&v).colorspace, 0, "{range:?}");
    }
}

// The legacy calls set the color state too, each property on its own, and
// a property the driver refuses leaves the display set.
#[test]
fn a_legacy_modeset_sets_the_color_state_back_to_8_bit_srgb() {
    let v = awake(left_in_hdr(false));
    assert_eq!(color(&v), SDR);
    let mut v = left_in_hdr(false);
    v.card()
        .state()
        .color_refused
        .extend(["Colorspace", "HDR_OUTPUT_METADATA", "max bpc"].map(|n| (A, n)));
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A)), Event::Awake]);
    assert_eq!(v.card().state().set_crtcs.len(), 1);
    assert_eq!(color(&v).colorspace, 9);
}

// The open makes the card DRM master; the seat puts a card opened while
// its VT is not shown to sleep, which lets master go for the shown VT's
// vtium, and the acquire takes it (vtium/vtium#139).
// covers: platform.vt-switch
#[test]
fn a_card_opened_while_the_vt_is_not_shown_lets_master_go_until_the_acquire() {
    let mut v = one();
    assert!(v.card().state().master, "the open made the card master");
    v.sleep();
    assert_eq!(events(&mut v), [Event::Asleep]);
    assert!(!v.card().state().master);
    v.wake_up().unwrap();
    assert!(v.card().state().master);
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A)), Event::Awake]);
}

// A card opened for the shown VT is woken at once and keeps the master
// its open gave it.
#[test]
fn a_card_opened_while_the_vt_is_shown_keeps_master() {
    let mut v = one();
    v.wake_up().unwrap();
    let s = v.card().state();
    assert!(s.master);
    assert_eq!(s.master_drops, 0, "master was never let go");
}

// A card opened while another process holds master, as after the shown
// VT's vtium took it, sleeps with nothing to let go: it never asks the
// kernel to drop a master its file does not hold, which the kernel would
// refuse with EINVAL. The second vtium of the demonstrator's prototype
// logged that refusal while it waited for its VT to be shown.
#[test]
fn a_card_opened_without_master_sleeps_quietly() {
    let mut v = one_elsewhere();
    v.sleep();
    assert_eq!(events(&mut v), [Event::Asleep]);
    let s = v.card().state();
    assert!(!s.master);
    assert_eq!(s.master_drops_refused, 0, "no drop of a master not held");
}

// A seat manager shares the card's open file with vtium and drops master
// on it before it tells vtium to let the card go, as seatd does at a VT
// switch. The sleep then hides no plane and drops no master, both of
// which the kernel would refuse.
#[test]
fn a_card_whose_seat_manager_dropped_master_sleeps_quietly() {
    let mut v = awake(one());
    v.card().state().master = false;
    v.sleep();
    flip(&mut v);
    assert!(events(&mut v).contains(&Event::Asleep));
    let s = v.card().state();
    assert!(!s.master);
    assert_eq!(s.master_drops_refused, 0, "no drop of a master not held");
}

// The open made the card master, and the seat manager dropped that master
// on the shared file before vtium ever woke the card. The sleep asks the
// kernel again before it lets master go, so it drops no master the file
// no longer holds.
#[test]
fn a_card_whose_seat_manager_dropped_master_before_the_wake_up_sleeps_quietly() {
    let mut v = one();
    v.card().state().master = false;
    v.sleep();
    assert_eq!(events(&mut v), [Event::Asleep]);
    let s = v.card().state();
    assert!(!s.master);
    assert_eq!(s.master_drops_refused, 0, "no drop of a master not held");
}

// The kernel gives no answer at the open to whether the file is the
// card's master, and the file is not. The first wake-up still takes
// master, so it sets the display up at once instead of failing until a
// retry.
#[test]
fn a_card_whose_master_is_unknown_at_the_open_takes_master_at_the_wake_up() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true), mode(320, 240, 60, false)])]);
    {
        let mut s = card.state();
        s.master = false;
        s.master_unanswered = true;
    }
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A)), Event::Awake]);
    assert!(v.card().state().master);
}

// The kernel gives no answer to whether the file is the card's master, and
// the file is. The sleep still lets master go, so the vtium of the VT
// shown next can take it.
#[test]
fn a_card_whose_master_is_unknown_lets_master_go_at_the_sleep() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true), mode(320, 240, 60, false)])]);
    card.state().master_unanswered = true;
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    v.sleep();
    assert_eq!(events(&mut v), [Event::Asleep]);
    let s = v.card().state();
    assert!(!s.master);
    assert_eq!(s.master_drops, 1);
}

// A monitor's power cycle: the connector goes, and another comes, as an
// MST connector is replaced. With no display left the
// card keeps master, as its VT is still shown.
#[test]
fn a_power_cycle_skips_the_gone_connector() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
    ]);
    card.state().listed.retain(|&c| c == A);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    logs::capture();
    // The kernel still lists the connector, but it answers no more.
    v.card().state().connectors.remove(&A);
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Removed(DisplayId(A))]);
    assert!(v.card().state().master, "no display left: master kept");
    let before = v.card().state().commits.len();
    {
        let mut s = v.card().state();
        s.listed = vec![B];
    }
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(B))]);
    let commits = v.card().state().commits[before..].to_vec();
    assert_eq!(commits.len(), 2, "one test commit and one modeset");
    assert!(commits.iter().all(|c| !c.mentions(A)));
    assert!(commits[1].mentions(B));
    assert!(
        logs::at_least(Level::Warn).is_empty(),
        "{:?}",
        logs::at_least(Level::Warn)
    );
}

// While another process holds master, the test-only commit is refused
// with EACCES; that is expected, so it is no error in the log, and the
// modeset is not tried again with default modes.
#[test]
fn eacces_from_the_test_commit_is_not_an_error() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
    ]);
    card.state().listed.retain(|&c| c == A);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    logs::capture();
    let before = v.card().state().commits.len();
    v.card().state().listed.push(B);
    v.card().state().commit_errors.push_back(Errno::ACCESS);
    assert!(v.poll().is_err());
    let commits = v.card().state().commits[before..].to_vec();
    assert_eq!(commits.len(), 1, "no retry with default modes");
    assert!(commits[0].test_only());
    assert!(
        logs::at_least(Level::Error).is_empty(),
        "{:?}",
        logs::at_least(Level::Error)
    );
    assert_eq!(v.waits(), (false, true), "the wake-up retries");
    v.retry_wake();
    assert_eq!(v.waits(), (false, false));
    assert!(events(&mut v).contains(&Event::Added(DisplayId(B))));
}

// A failed test commit is retried with each display's default mode: a mode
// blob of that mode and buffers of its size, not the first attempt's.
#[test]
fn a_failed_test_commit_retries_with_the_default_mode() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true), mode(320, 240, 60, false)])]);
    let policy = ModePolicy {
        use_original: false,
        wanted: Some(Box::new(|_: &str| {
            Some(Wanted {
                width: 320,
                height: 240,
                rate: None,
            })
        })),
    };
    let mut v = Drm2d::with(card, policy).unwrap();
    v.card().state().commit_errors.push_back(Errno::INVAL);
    logs::capture();
    v.wake_up().unwrap();
    let commits = v.card().state().commits.clone();
    assert_eq!(commits.len(), 3);
    let first = commits[0].blob(100, "MODE_ID").unwrap();
    assert_eq!(*first, mode_bytes(&mode(320, 240, 60, false).0));
    let blob = commits[2].blob(100, "MODE_ID").unwrap();
    assert_eq!(*blob, mode_bytes(&mode(640, 480, 60, true).0));
    assert_eq!(
        v.card().state().blobs.len(),
        1,
        "the failed attempt's blob is destroyed"
    );
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)));
    flip(&mut v);
    assert_eq!(token_size(&mut v, A).0, 640);
    assert_eq!(logs::at_least(Level::Error).len(), 1);
}

#[test]
fn a_configured_mode_is_set() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true), mode(320, 240, 60, false)])]);
    let policy = ModePolicy {
        use_original: false,
        wanted: Some(Box::new(|name: &str| {
            (name == "HDMI-A-1").then_some(Wanted {
                width: 320,
                height: 240,
                rate: Some(60),
            })
        })),
    };
    let mut v = awake(Drm2d::with(card, policy).unwrap());
    assert_eq!(v.size(DisplayId(A)), Some((320, 240)));
    assert_eq!(token_size(&mut v, A).1, 240);
}

#[test]
fn use_original_keeps_the_crtcs_mode() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true), mode(320, 240, 60, false)])]);
    {
        let mut s = card.state();
        s.connectors.get_mut(&A).unwrap().encoder = 200;
        s.encoders.get_mut(&200).unwrap().crtc = 100;
        s.crtc_modes.insert(100, mode(320, 240, 60, false));
    }
    let policy = ModePolicy {
        use_original: true,
        wanted: None,
    };
    let v = awake(Drm2d::with(card, policy).unwrap());
    assert_eq!(v.size(DisplayId(A)), Some((320, 240)));
}

#[test]
fn the_wake_up_retries_while_master_is_held_elsewhere() {
    let mut v = one_elsewhere();
    assert!(v.wake_up().is_err());
    assert_eq!(v.waits(), (false, true));
    for _ in 0..3 {
        v.retry_wake();
    }
    assert!(events(&mut v).is_empty());
    v.card().state().master_elsewhere = false;
    v.retry_wake();
    assert_eq!(v.waits(), (false, false));
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A)), Event::Awake]);
}

#[test]
fn the_wake_up_retries_run_out() {
    let mut v = one_elsewhere();
    assert!(v.wake_up().is_err());
    let mut tries = 0;
    while v.waits().1 {
        v.retry_wake();
        tries += 1;
    }
    assert_eq!(tries, crate::WAKE_RETRIES);
    assert_eq!(events(&mut v), [Event::WakeFailed]);
}

// A card with no display keeps DRM master while its VT is shown, so the
// kernel's console never lights a display plugged in later.
#[test]
fn a_connector_without_modes_is_no_display() {
    let card = FakeCard::new(&[(A, vec![])]);
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Awake]);
    assert_eq!(v.displays().count(), 0);
    let s = v.card().state();
    assert!(
        s.master && s.master_drops == 0,
        "master kept with no display"
    );
}

#[test]
fn a_gone_display_frees_what_it_held() {
    let mut v = awake(one());
    v.setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0)).unwrap();
    assert_eq!(v.card().state().dumbs.len(), 3);
    v.card().state().connectors.remove(&A);
    v.poll().unwrap();
    let s = v.card().state();
    assert!(s.dumbs.is_empty() && s.fbs.is_empty() && s.blobs.is_empty());
}

/// The calls on buffers since the `from`th, as `v`'s card logged them.
fn buffer_calls(v: &Drm2d<FakeCard>, from: usize) -> Vec<BufferCall> {
    v.card().state().buffer_calls[from..].to_vec()
}

// A framebuffer the card refuses: the dumb buffer made for it is
// destroyed, and the display holds nothing.
#[test]
fn a_framebuffer_refused_destroys_its_dumb_buffer() {
    let mut v = one();
    v.card().state().fb_errors.push_back(Errno::INVAL);
    let _ = v.wake_up();
    let calls = buffer_calls(&v, 0);
    let h = match calls.first() {
        Some(&BufferCall::CreateDumb(h)) => h,
        _ => 0,
    };
    assert_eq!(
        calls[..3],
        [
            BufferCall::CreateDumb(h),
            BufferCall::AddFb(h),
            BufferCall::DestroyDumb(h)
        ],
        "{calls:?}"
    );
    let s = v.card().state();
    assert!(s.dumbs.is_empty() && s.fbs.is_empty(), "{calls:?}");
}

// A dumb buffer the card cannot map: its framebuffer is removed before the
// buffer is destroyed, and the display holds nothing.
#[test]
fn a_dumb_buffer_that_cannot_be_mapped_frees_its_framebuffer_first() {
    let mut v = one();
    v.card().state().map_errors.push_back(Errno::NOMEM);
    let _ = v.wake_up();
    let calls = buffer_calls(&v, 0);
    let h = match calls.first() {
        Some(&BufferCall::CreateDumb(h)) => h,
        _ => 0,
    };
    let fb = match calls.get(3) {
        Some(&BufferCall::RmFb(fb)) => fb,
        _ => 0,
    };
    assert_eq!(
        calls[..5],
        [
            BufferCall::CreateDumb(h),
            BufferCall::AddFb(h),
            BufferCall::MapDumb(h),
            BufferCall::RmFb(fb),
            BufferCall::DestroyDumb(h)
        ],
        "{calls:?}"
    );
    let s = v.card().state();
    assert!(s.dumbs.is_empty() && s.fbs.is_empty(), "{calls:?}");
}

// A display's buffers freed: each one's framebuffer is removed before
// its dumb buffer is destroyed.
#[test]
fn freed_buffers_lose_their_framebuffers_first() {
    let mut v = awake(one());
    let o = v.outputs.iter().find(|o| o.id.0 == A).unwrap();
    let want: Vec<BufferCall> = o
        .buffers
        .iter()
        .flat_map(|b| [BufferCall::RmFb(b.fb), BufferCall::DestroyDumb(b.handle)])
        .collect();
    let from = v.card().state().buffer_calls.len();
    v.card().state().connectors.remove(&A);
    v.poll().unwrap();
    assert_eq!(buffer_calls(&v, from), want);
    let s = v.card().state();
    assert!(s.dumbs.is_empty() && s.fbs.is_empty());
}

#[test]
fn mode_blobs_have_the_kernels_layout() {
    let mut m = mode(1920, 1080, 60, true).0;
    m.clock = 0x0102_0304;
    m.vscan = 7;
    m.name[0] = 0x41;
    let b = mode_bytes(&m);
    assert_eq!(b.len(), 68);
    assert_eq!(&b[0..4], &0x0102_0304u32.to_ne_bytes());
    assert_eq!(&b[4..6], &1920u16.to_ne_bytes());
    assert_eq!(&b[14..16], &1080u16.to_ne_bytes());
    assert_eq!(&b[22..24], &7u16.to_ne_bytes());
    assert_eq!(&b[24..28], &60u32.to_ne_bytes());
    assert_eq!(b[36], 0x41);
}

struct App(Drm2d<FakeCard>);

fn in_loop(v: Drm2d<FakeCard>) -> (crate::event_loop::Loop<App>, App) {
    let lp = crate::event_loop::Loop::new().unwrap();
    let mut app = App(v);
    app.0
        .insert(&lp.handle(), |app: &mut App| Some(&mut app.0))
        .unwrap();
    (lp, app)
}

/// Turns the loop until `done`, at most 5 s; the time it took.
#[expect(
    clippy::disallowed_methods,
    reason = "the test measures the loop's timers"
)]
fn turn_until(
    lp: &mut crate::event_loop::Loop<App>,
    app: &mut App,
    mut done: impl FnMut(&mut App) -> bool,
) -> std::time::Duration {
    let start = std::time::Instant::now();
    while !done(app) {
        assert!(start.elapsed().as_secs() < 5, "the loop never got there");
        lp.dispatch(Some(std::time::Duration::from_millis(100)), app)
            .unwrap();
    }
    start.elapsed()
}

// Through the real event loop: flip events arrive on the card's descriptor,
// and a sleep over a flip that never completes goes ahead after the bound.
#[test]
fn the_loop_delivers_flips_and_bounds_the_wait() {
    let (mut lp, mut app) = in_loop(one());
    app.0.wake_up().unwrap();
    app.0.card().complete_flips();
    let mut seen = Vec::new();
    turn_until(&mut lp, &mut app, |app| {
        seen.extend(app.0.events());
        seen.contains(&Event::Flipped(DisplayId(A)))
    });
    frame(&mut app.0, &[DOT]).unwrap();
    app.0.sleep();
    let took = turn_until(&mut lp, &mut app, |app| {
        app.0.events().any(|e| e == Event::Asleep)
    });
    assert!(took.as_millis() >= 900, "asleep after {took:?}");
    assert!(!app.0.card().state().master);
}

#[test]
fn the_loop_retries_the_wake_up() {
    let (mut lp, mut app) = in_loop(one_elsewhere());
    app.0.card().state().master_elsewhere = true;
    assert!(app.0.wake_up().is_err());
    turn_until(&mut lp, &mut app, |app| {
        // The other holder lets go after a few tries.
        let tried = app.0.retries.unwrap_or(0);
        app.0.card().state().master_elsewhere = tried < 3;
        app.0.events().any(|e| e == Event::Awake)
    });
    assert_eq!(app.0.waits(), (false, false));
}

/// The warning calloop logs when a batch of events holds one for a source
/// that left the loop while the batch was dispatched.
const STALE: &str = "non-existent source";

fn stale_warnings() -> Vec<String> {
    logs::at_least(Level::Warn)
        .into_iter()
        .filter(|line| line.contains(STALE))
        .collect()
}

// A flip whose completion event and expired bound arrive in one turn, as
// when a modeset's commit blocks the loop past the bound. The card's event
// comes first in the batch, ends the flip and takes its bound out of the
// loop, so the bound's own event, later in the same batch, finds a source
// that left. The bound does nothing then: the flip is not taken as lost,
// and calloop finds the source still there.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test holds the loop past the flip bound, as a blocking commit does"
)]
fn a_flip_done_in_the_turn_its_bound_expires_leaves_no_stale_event() {
    let (mut lp, mut app) = in_loop(awake(one()));
    logs::capture();
    frame(&mut app.0, &[DOT]).unwrap();
    assert!(app.0.is_flipping(DisplayId(A)));
    std::thread::sleep(std::time::Duration::from_millis(
        u64::try_from(crate::FLIP_WAIT_MS).unwrap() + 50,
    ));
    app.0.card().complete_flips();
    lp.dispatch(Some(std::time::Duration::ZERO), &mut app)
        .unwrap();
    assert_eq!(events(&mut app.0), vec![Event::Flipped(DisplayId(A))]);
    assert!(!app.0.is_flipping(DisplayId(A)));
    assert_eq!(stale_warnings(), Vec::<String>::new());
    assert_eq!(
        logs::at_least(Level::Warn),
        Vec::<String>::new(),
        "no lost flip"
    );
}

// The case the removed check in `Removals` exists for. A sleep leaves a
// modeset's flip to the kernel, so CRTC 100 owes an event that no display
// waits for, under a stale bound. The loop is held past that bound, and in
// the next batch a callback reads the owed event, which ends the wait and
// disarms the bound, and then wakes and sleeps the card again, which leaves
// a new modeset flip on CRTC 100 under a new bound. The first bound's
// expiry waits later in the same batch. It reaches nothing, so the new wait
// stays until its own event or bound, and calloop finds the source still
// there. Were the first bound's callback to run, it would end the new wait,
// and the new flip's event would be taken for a later display's own.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test holds the loop past the stale bound, as a blocking commit does"
)]
fn a_stale_bound_disarmed_and_armed_again_in_one_batch_keeps_the_new_wait() {
    use calloop::ping::make_ping;
    let (mut lp, mut app) = in_loop(one());
    app.0.wake_up().unwrap();
    app.0.sleep();
    assert_eq!(app.0.stale.len(), 1, "the sleep left the modeset's flip");
    let (crtc, first) = app.0.stale[0];
    assert!(first.is_some(), "under a bound");
    let (ping, source) = make_ping().unwrap();
    lp.handle()
        .insert_source(source, |(), (), app: &mut App| {
            app.0.card().complete_flips();
            app.0.dispatch().unwrap();
            assert!(app.0.stale.is_empty(), "the owed event ended the wait");
            app.0.wake_up().unwrap();
            app.0.sleep();
        })
        .unwrap();
    logs::capture();
    std::thread::sleep(std::time::Duration::from_millis(
        u64::try_from(crate::FLIP_WAIT_MS).unwrap() + 50,
    ));
    ping.ping();
    lp.dispatch(Some(std::time::Duration::ZERO), &mut app)
        .unwrap();
    let waits: Vec<_> = app.0.stale.iter().map(|&(c, t)| (c, t.is_some())).collect();
    assert_eq!(
        waits,
        vec![(crtc, true)],
        "the new wait stays, under its bound"
    );
    assert_ne!(app.0.stale[0].1, first, "a new bound");
    assert_eq!(stale_warnings(), Vec::<String>::new());
}

/// Cards by the node they are at, as vtium keeps them.
struct Cards(std::collections::BTreeMap<u32, Drm2d<FakeCard>>);

fn card_at(node: u32) -> impl Fn(&mut Cards) -> Option<&mut Drm2d<FakeCard>> + Clone + 'static {
    move |cards: &mut Cards| cards.0.get_mut(&node)
}

// A test of `Removals` through a whole card: a card dropped inside a
// dispatch while its own event waits later in the same batch, and a new
// card inserted at the same node in the same callback. vtium itself drops a
// card between dispatches, where it leaves the loop at once, so the ping's
// callback here stands for any callback that drops a card. The old card's
// event is delivered to nothing, the new card reads nothing that was the
// old card's, and calloop finds no event for a source that left. The stale
// bound test above is the case that vtium meets.
#[test]
fn a_card_removed_with_its_event_waiting_leaves_no_stale_event() {
    use calloop::ping::make_ping;
    let mut lp = crate::event_loop::Loop::<Cards>::new().unwrap();
    let handle = lp.handle();
    let mut cards = Cards(std::collections::BTreeMap::new());
    let mut old = awake(one());
    old.insert(&handle, card_at(0)).unwrap();
    cards.0.insert(0, old);
    let (udev, source) = make_ping().unwrap();
    handle
        .insert_source(source, {
            let handle = handle.clone();
            move |(), (), cards: &mut Cards| {
                cards.0.remove(&0);
                // The new card has display B, so the test can tell it apart.
                let card = FakeCard::new(&[(B, vec![mode(640, 480, 60, true)])]);
                let mut new = Drm2d::with(card, ModePolicy::default()).unwrap();
                new.insert(&handle, card_at(0)).unwrap();
                // The new card's wake-up flips, and the flip's event waits
                // with no wake of its descriptor: only a read that the old
                // card's event set off would find it.
                new.wake_up().unwrap();
                new.events().for_each(drop);
                let mut s = new.card().state();
                let pending = std::mem::take(&mut s.pending);
                s.completed
                    .extend(pending.into_iter().map(CrtcEvent::Flipped));
                drop(s);
                cards.0.insert(0, new);
            }
        })
        .unwrap();
    logs::capture();
    let old = cards.0.get_mut(&0).unwrap();
    frame(old, &[DOT]).unwrap();
    // udev's event comes first in the batch, the old card's flip after it.
    udev.ping();
    old.card().complete_flips();
    lp.dispatch(Some(std::time::Duration::ZERO), &mut cards)
        .unwrap();
    let new = cards.0.get_mut(&0).unwrap();
    assert!(
        new.card().state().connectors.contains_key(&B),
        "the new card is in"
    );
    let seen = events(new);
    assert!(seen.is_empty(), "the new card read {seen:?}");
    assert!(new.is_flipping(DisplayId(B)));
    assert_eq!(stale_warnings(), Vec::<String>::new());
    // The new card's own events reach it once its descriptor wakes: the
    // flip's event goes back to pending, and completes with a wake.
    let mut s = new.card().state();
    let waiting = std::mem::take(&mut s.completed);
    s.pending
        .extend(waiting.into_iter().filter_map(|e| match e {
            CrtcEvent::Flipped(crtc) => Some(crtc),
            CrtcEvent::Vblank(_) => None,
        }));
    assert!(!s.pending.is_empty(), "the flip's event waited");
    drop(s);
    new.card().complete_flips();
    lp.dispatch(Some(std::time::Duration::ZERO), &mut cards)
        .unwrap();
    let new = cards.0.get_mut(&0).unwrap();
    assert_eq!(events(new), vec![Event::Flipped(DisplayId(B))]);
    assert!(!new.is_flipping(DisplayId(B)));
    assert_eq!(stale_warnings(), Vec::<String>::new());
}

// The frame contract, rule 3: a swap with nothing to send commits nothing.
#[test]
fn a_swap_with_nothing_to_send_commits_nothing() {
    let mut v = awake(one());
    let before = v.card().state().commits.len();
    assert_eq!(frame(&mut v, &[]).unwrap(), Swapped::Nothing);
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Nothing);
    assert!(!v.need_commit(DisplayId(A)));
    assert_eq!(v.card().state().commits.len(), before);
    assert!(!v.is_flipping(DisplayId(A)));
}

// Rule 3: the whole screen is a rectangle covering it, sent as no clips.
#[test]
fn a_rectangle_covering_the_screen_is_the_whole_screen() {
    let mut v = awake(one());
    frame(&mut v, &[rect(0, 0, 8, 8)]).unwrap();
    flip(&mut v);
    frame(&mut v, &[rect(0, 0, 640, 480)]).unwrap();
    let c = v.card().last_commit().unwrap();
    assert_eq!(clips(&c, primary(&v, A)), None);
}

// Rule 4: moving the pointer on the cursor plane keeps the front
// framebuffer on the primary plane, and the back buffer stays the back.
#[test]
fn a_cursor_move_commits_only_the_cursor_plane() {
    let mut v = awake(one());
    frame(&mut v, &[rect(0, 0, 8, 8)]).unwrap();
    flip(&mut v);
    let before = age(&mut v, A);
    v.setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0)).unwrap();
    assert!(v.hardware_cursor(DisplayId(A)));
    v.show_cursor(DisplayId(A), 3, 4).unwrap();
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Cursor);
    let c = v.card().last_commit().unwrap();
    let plane = primary(&v, A);
    assert_eq!(c.get(cursor_plane(&v, A), "CRTC_X"), Some(3));
    assert!(!c.mentions(plane), "the primary plane is left as it is");
    assert_eq!(c.get(100, "MODE_ID"), None);
    flip(&mut v);
    assert_eq!(age(&mut v, A), before);
}

// Rule 5: a swap after a failed one, with nothing new drawn, presents the
// frame that failed with its damage.
#[test]
fn a_swap_after_a_failed_one_sends_the_kept_frame() {
    let mut v = awake(one());
    frame(&mut v, &[rect(0, 0, 8, 8)]).unwrap();
    flip(&mut v);
    v.card().state().commit_errors.push_back(Errno::INVAL);
    assert!(frame(&mut v, &[rect(0, 0, 8, 16)]).is_err());
    assert!(v.need_commit(DisplayId(A)));
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Frame);
    let c = v.card().last_commit().unwrap();
    assert_eq!(clips(&c, primary(&v, A)), Some(vec![rect(0, 0, 8, 16)]));
}

// Rule 4: the display says whether a cursor plane carries the pointer.
#[test]
fn the_display_says_whether_a_plane_carries_the_pointer() {
    let mut v = awake(one());
    assert!(!v.hardware_cursor(DisplayId(A)));
    v.setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0)).unwrap();
    assert!(v.hardware_cursor(DisplayId(A)));
    v.destroy_cursor(DisplayId(A));
    assert!(!v.hardware_cursor(DisplayId(A)));
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    card.state().atomic = false;
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert!(v.setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0)).is_err());
    assert!(!v.hardware_cursor(DisplayId(A)));
}

// Finding 5: the bound on a flip covers every flip in flight. A flip whose
// event is lost is taken as done after it, with one warning, and drawing
// resumes.
// covers: platform.drm2d-fbdev
#[test]
fn a_lost_flip_event_is_taken_as_done_after_the_bound() {
    let (mut lp, mut app) = in_loop(awake(one()));
    logs::capture();
    app.0.card().state().lose_flips = true;
    for _ in 0..2 {
        frame(&mut app.0, &[DOT]).unwrap();
        app.0.card().complete_flips();
        let took = turn_until(&mut lp, &mut app, |app| {
            app.0.events().any(|e| e == Event::Flipped(DisplayId(A)))
        });
        assert!(took.as_millis() >= 900, "flipped after {took:?}");
        assert!(lends(&mut app.0, A));
    }
    assert_eq!(logs::at_least(Level::Warn).len(), 1, "one warning");
}

// An event that comes after the bound still tells the owner it may draw:
// the swap it tried meanwhile was busy.
#[test]
fn a_late_flip_event_after_the_bound_is_a_flip() {
    let (mut lp, mut app) = in_loop(awake(one()));
    frame(&mut app.0, &[DOT]).unwrap();
    turn_until(&mut lp, &mut app, |app| {
        app.0.events().any(|e| e == Event::Flipped(DisplayId(A)))
    });
    assert!(matches!(frame(&mut app.0, &[DOT]), Err(SwapError::Busy)));
    app.0.card().complete_flips();
    turn_until(&mut lp, &mut app, |app| {
        app.0.events().any(|e| e == Event::Flipped(DisplayId(A)))
    });
    assert_eq!(app.0.commit(DisplayId(A)).unwrap(), Swapped::Frame);
}

// vtium/vtium#171: the card refuses a frame's commit as busy while no flip
// of vtium's is in flight, as while a commit vtium does not track holds the
// CRTC, and sends no flip event, since that commit is not vtium's. The
// display waits for its next vblank as for a flip in flight, the vblank's
// event wakes the loop, and the swap the owner tries after it puts the
// frame on the primary plane.
// covers: platform.drm2d-fbdev
#[test]
fn a_frame_refused_as_busy_with_no_flip_in_flight_reaches_the_screen() {
    let (mut lp, mut app) = in_loop(awake(one()));
    let o = app.0.outputs.iter().find(|o| o.id.0 == A).unwrap();
    let (back, fb) = (o.back, o.back_fb());
    app.0.card().state().commit_errors.push_back(Errno::BUSY);
    logs::capture();
    assert!(matches!(frame(&mut app.0, &[DOT]), Err(SwapError::Busy)));
    assert!(logs::at_least(Level::Warn).is_empty());
    assert!(
        app.0.is_flipping(DisplayId(A)),
        "the refused frame waits for the display's next vblank"
    );
    let sent = app.0.card().real_commits().len();
    assert!(matches!(app.0.commit(DisplayId(A)), Err(SwapError::Busy)));
    assert_eq!(app.0.card().real_commits().len(), sent, "nothing is sent");
    app.0.card().vblank();
    turn_until(&mut lp, &mut app, |app| !app.0.is_flipping(DisplayId(A)));
    assert!(
        logs::at_least(Level::Warn).is_empty(),
        "the vblank's event ended the wait, not the flip bound"
    );
    assert!(events(&mut app.0).is_empty(), "no frame of vtium's flipped");
    // The owner draws again: the back buffer still holds the frame.
    assert!(app.0.need_commit(DisplayId(A)));
    assert_eq!(age(&mut app.0, A), 1);
    assert_eq!(app.0.commit(DisplayId(A)).unwrap(), Swapped::Frame);
    flip(&mut app.0);
    assert!(app.0.card().shows(100, fb), "{:?}", app.0.card().state());
    let o = app.0.outputs.iter().find(|o| o.id.0 == A).unwrap();
    assert_eq!(o.front(), back);
    assert_eq!(
        lock(o.buffers[back].memory().unwrap())[0],
        1,
        "the frame drawn is shown"
    );
}

// A card that refuses every commit as busy is sent one commit a vblank:
// each refusal waits for the next vblank, the loop sleeps until it passes,
// and nothing is sent meanwhile.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test measures that the loop sleeps"
)]
fn a_card_refusing_every_commit_is_sent_one_a_vblank() {
    let (mut lp, mut app) = in_loop(awake(one()));
    let before = app.0.card().real_commits().len();
    logs::capture();
    for n in 1..=3 {
        app.0.card().state().commit_errors.push_back(Errno::BUSY);
        assert!(matches!(frame(&mut app.0, &[DOT]), Err(SwapError::Busy)));
        assert!(!lends(&mut app.0, A));
        assert!(matches!(app.0.commit(DisplayId(A)), Err(SwapError::Busy)));
        assert_eq!(app.0.card().real_commits().len(), before + n);
        let start = std::time::Instant::now();
        lp.dispatch(Some(std::time::Duration::from_millis(100)), &mut app)
            .unwrap();
        assert!(start.elapsed().as_millis() >= 90, "the loop slept");
        assert!(app.0.is_flipping(DisplayId(A)), "still waiting");
        app.0.card().vblank();
        turn_until(&mut lp, &mut app, |app| !app.0.is_flipping(DisplayId(A)));
    }
    assert!(events(&mut app.0).is_empty());
    assert!(logs::at_least(Level::Warn).is_empty());
}

// A vblank waited for whose event is lost is taken as done after the flip
// bound, with one warning and no `Flipped`, since no frame flipped.
#[test]
fn a_lost_vblank_event_is_taken_as_done_after_the_bound() {
    let (mut lp, mut app) = in_loop(awake(one()));
    logs::capture();
    app.0.card().state().commit_errors.push_back(Errno::BUSY);
    assert!(matches!(frame(&mut app.0, &[DOT]), Err(SwapError::Busy)));
    let took = turn_until(&mut lp, &mut app, |app| !app.0.is_flipping(DisplayId(A)));
    assert!(took.as_millis() >= 900, "taken as done after {took:?}");
    assert!(events(&mut app.0).is_empty(), "no frame flipped");
    assert_eq!(logs::at_least(Level::Warn).len(), 1, "one warning");
    assert_eq!(app.0.commit(DisplayId(A)).unwrap(), Swapped::Frame);
    // The vblank's event, arriving late, ends nothing: a flip is in flight.
    app.0.card().state().vblanks.push(100);
    app.0.card().vblank();
    app.0.dispatch().unwrap();
    assert!(app.0.is_flipping(DisplayId(A)));
}

// A card with no vblank interrupt and no software vblank timer, as simpledrm,
// udl or gud, or virtio-gpu before Linux 6.19, refuses
// the wait for a vblank with EOPNOTSUPP while its commits can still be
// refused as busy. The display then has nothing to wait for: it lends its
// token again, and the frame goes with the next swap the owner tries,
// which nothing asks for until the next draw (vtium/vtium#176).
#[test]
fn a_frame_refused_on_a_card_without_vblank_events_goes_with_the_next_swap() {
    let mut v = awake(one());
    v.card().state().commit_errors.push_back(Errno::BUSY);
    v.card().state().no_vblank = true;
    logs::capture();
    assert!(matches!(frame(&mut v, &[DOT]), Err(SwapError::Busy)));
    assert!(logs::at_least(Level::Warn).is_empty());
    assert!(!v.is_flipping(DisplayId(A)));
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Frame);
}

// The stand-in ends vblank waits as the kernel does: a wait on a CRTC that
// is not active is refused (`drm_queue_vblank_event`), one on a card with no
// vblank interrupt too (`drm_wait_vblank_ioctl`), and a CRTC that goes off
// sends the events still waiting at once (`drm_crtc_vblank_off`).
#[test]
fn the_stand_in_ends_vblank_waits_as_the_kernel_does() {
    let mut v = awake(one());
    v.card().wait_vblank(0).unwrap();
    v.set_dpms(DisplayId(A), Dpms::Off).unwrap();
    let mut read = Vec::new();
    v.card().read_events(&mut read).unwrap();
    assert_eq!(read, [CrtcEvent::Vblank(100)]);
    let e = v.card().wait_vblank(0).unwrap_err();
    assert_eq!(e.raw_os_error(), Some(Errno::INVAL.raw_os_error()));
    v.set_dpms(DisplayId(A), Dpms::On).unwrap();
    v.card().state().no_vblank = true;
    let e = v.card().wait_vblank(0).unwrap_err();
    assert_eq!(e.raw_os_error(), Some(Errno::OPNOTSUPP.raw_os_error()));
}

// A display powered down while a refused frame waits for its vblank ends
// the wait at once, as the kernel sends the vblank's event when the CRTC
// goes off: no bound runs out, and nothing is warned.
#[test]
fn a_display_powered_down_during_a_vblank_wait_ends_it_at_once() {
    let (mut lp, mut app) = in_loop(awake(one()));
    logs::capture();
    app.0.card().state().commit_errors.push_back(Errno::BUSY);
    assert!(matches!(frame(&mut app.0, &[DOT]), Err(SwapError::Busy)));
    app.0.set_dpms(DisplayId(A), Dpms::Off).unwrap();
    let took = turn_until(&mut lp, &mut app, |app| !app.0.is_flipping(DisplayId(A)));
    assert!(took.as_millis() < 500, "the wait ended after {took:?}");
    assert!(logs::at_least(Level::Warn).is_empty());
    assert!(events(&mut app.0).is_empty(), "no frame flipped");
    assert!(matches!(app.0.commit(DisplayId(A)), Err(SwapError::Off)));
}

// A vblank wait that spans a VT leave ends before the sleep does, as a flip
// in flight does. Its event, arriving during the wake-up's modeset flip,
// must not end that flip early nor lend a token before it.
#[test]
fn a_vblank_event_left_from_before_a_sleep_ends_no_later_flip() {
    let mut v = awake(one());
    v.card().state().commit_errors.push_back(Errno::BUSY);
    assert!(matches!(frame(&mut v, &[DOT]), Err(SwapError::Busy)));
    v.sleep();
    assert!(events(&mut v).is_empty(), "the sleep waits for the vblank");
    // The bound runs out on the wait, so the sleep goes ahead.
    v.flip_expired(100);
    assert_eq!(events(&mut v), [Event::Asleep]);
    v.wake_up().unwrap();
    assert!(v.is_flipping(DisplayId(A)), "the modeset's flip");
    vblank(&mut v);
    assert!(v.is_flipping(DisplayId(A)), "the old vblank ends no flip");
    assert!(!lends(&mut v, A));
    flip(&mut v);
    assert!(lends(&mut v, A));
}

// The warning for a lost event goes once for a run of lost events, and
// the next event the card delivers ends the run: a vblank's event lost,
// then a flip's event that arrives, then a flip's event lost, warn twice.
#[test]
fn each_run_of_lost_events_warns_once() {
    let (mut lp, mut app) = in_loop(awake(one()));
    logs::capture();
    app.0.card().state().commit_errors.push_back(Errno::BUSY);
    assert!(matches!(frame(&mut app.0, &[DOT]), Err(SwapError::Busy)));
    turn_until(&mut lp, &mut app, |app| !app.0.is_flipping(DisplayId(A)));
    assert_eq!(logs::at_least(Level::Warn).len(), 1, "the lost vblank");
    assert_eq!(app.0.commit(DisplayId(A)).unwrap(), Swapped::Frame);
    app.0.card().complete_flips();
    turn_until(&mut lp, &mut app, |app| !app.0.is_flipping(DisplayId(A)));
    app.0.card().state().lose_flips = true;
    frame(&mut app.0, &[DOT]).unwrap();
    app.0.card().complete_flips();
    turn_until(&mut lp, &mut app, |app| !app.0.is_flipping(DisplayId(A)));
    assert_eq!(logs::at_least(Level::Warn).len(), 2, "the lost flip too");
}

/// A card with A online and B known to the card but not yet plugged in.
fn a_then_b(policy: ModePolicy) -> Drm2d<FakeCard> {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true), mode(320, 240, 60, false)]),
        (B, vec![mode(800, 600, 60, true)]),
    ]);
    card.state().listed.retain(|&c| c == A);
    awake(Drm2d::with(card, policy).unwrap())
}

/// The framebuffers of a display's buffers, and their size.
fn fbs(v: &Drm2d<FakeCard>, id: u32) -> (Vec<u32>, (u32, u32)) {
    let o = v.outputs.iter().find(|o| o.id.0 == id).unwrap();
    (o.buffers.iter().map(|b| b.fb).collect(), o.buffers[0].size)
}

// Finding 6: a hotplug's modeset keeps what a running display shows: its
// front buffer stays on the primary plane, and its buffers keep their
// frames and ages, so it needs no redraw.
#[test]
fn a_hotplug_keeps_what_the_running_display_shows() {
    let mut v = a_then_b(ModePolicy::default());
    for _ in 0..2 {
        fill(&mut v, A, 0xee, &[rect(0, 0, 640, 480)]).unwrap();
        flip(&mut v);
    }
    v.events().for_each(drop);
    let o = &v.outputs[0];
    let shown = o.buffers[o.front()].fb;
    let held = fbs(&v, A);
    v.card().state().listed.push(B);
    v.poll().unwrap();
    let c = v.card().last_commit().unwrap();
    assert_ne!(c.flags & DRM_MODE_ATOMIC_ALLOW_MODESET, 0);
    assert_eq!(c.get(primary(&v, A), "FB_ID"), Some(u64::from(shown)));
    assert_eq!(fbs(&v, A), held);
    let o = &v.outputs[0];
    assert!(
        lock(o.buffers[o.front()].memory().unwrap())
            .iter()
            .all(|&b| b == 0xee)
    );
    assert_eq!(events(&mut v), [Event::Added(DisplayId(B))]);
    flip(&mut v);
    assert_eq!(age(&mut v, A), 2);
}

// Finding 6: a modeset whose default-mode retry would resize a running
// display, and fails, leaves the display its buffers.
#[test]
fn a_failed_resize_keeps_the_running_displays_buffers() {
    let policy = ModePolicy {
        use_original: false,
        wanted: Some(Box::new(|name: &str| {
            (name == "HDMI-A-1").then_some(Wanted {
                width: 320,
                height: 240,
                rate: None,
            })
        })),
    };
    let mut v = a_then_b(policy);
    let held = fbs(&v, A);
    assert_eq!(held.1, (320, 240));
    v.card().state().listed.push(B);
    v.card()
        .state()
        .commit_errors
        .extend([Errno::INVAL, Errno::INVAL]);
    let _ = v.poll();
    assert_eq!(fbs(&v, A), held);
    assert_eq!(v.size(DisplayId(A)), Some((320, 240)));
}

// Finding 1: a display plugged in whose modeset keeps failing beside the
// displays online is left off until the next hotplug; the displays online
// keep DRM master and what they show, and no retries start.
// covers: platform.drm2d-fbdev
#[test]
fn a_new_display_that_cannot_be_set_is_left_off() {
    let mut v = a_then_b(ModePolicy::default());
    frame(&mut v, &[DOT]).unwrap();
    flip(&mut v);
    v.events().for_each(drop);
    v.card().state().listed.push(B);
    v.card().state().refused.push(101);
    logs::capture();
    v.poll().unwrap();
    assert_eq!(v.waits(), (false, false), "no retries");
    assert!(v.card().state().master);
    assert_eq!(v.displays().collect::<Vec<_>>(), [DisplayId(A)]);
    assert!(events(&mut v).is_empty());
    let warned = logs::at_least(Level::Warn);
    assert!(warned.iter().any(|w| w.contains("HDMI-A-2")), "{warned:?}");
    let c = v.card().last_commit().unwrap();
    assert!(c.mentions(A) && !c.mentions(B));
    flip(&mut v);
    assert_eq!(events(&mut v), [Event::Flipped(DisplayId(A))]);
    assert!(lends(&mut v, A));
    // B is tried again at the next hotplug.
    v.card().state().refused.clear();
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(B))]);
}

// Finding 1: once the wake-up retries run out, the next hotplug tries the
// wake-up again.
#[test]
fn a_hotplug_after_the_retries_ran_out_wakes_the_card() {
    let mut v = one_elsewhere();
    assert!(v.wake_up().is_err());
    while v.waits().1 {
        v.retry_wake();
    }
    assert_eq!(events(&mut v), [Event::WakeFailed]);
    v.card().state().master_elsewhere = false;
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A)), Event::Awake]);
    assert!(v.card().state().master);
}

// Once the wake-up retries run out, the next input tries the wake-up
// again, which brings every display on, blanked ones included. Input
// while the retries run, or with nothing failed, does nothing.
#[test]
fn input_after_the_retries_ran_out_wakes_the_card() {
    let mut v = a_then_b(ModePolicy::default());
    v.card().state().listed.push(B);
    v.poll().unwrap();
    flip(&mut v);
    let (mut blank, at) = blanked(&mut v);
    v.sleep();
    flip(&mut v);
    v.events().for_each(drop);
    v.card().state().master_elsewhere = true;
    assert!(v.wake_up().is_err());
    v.input().unwrap();
    v.retry_wake();
    assert_eq!(v.retries, Some(1), "input leaves the retries be");
    while v.waits().1 {
        v.retry_wake();
    }
    assert_eq!(events(&mut v), [Event::WakeFailed]);
    assert!(!v.card().state().master);
    v.card().state().master_elsewhere = false;
    assert!(blank.input(at));
    v.input().unwrap();
    v.unblank().unwrap();
    assert!(v.card().state().master);
    assert_eq!(
        events(&mut v),
        [
            Event::Redraw(DisplayId(A)),
            Event::Redraw(DisplayId(B)),
            Event::Awake
        ]
    );
    let c = v.card().last_commit().unwrap();
    assert_eq!(
        (c.get(100, "ACTIVE"), c.get(101, "ACTIVE")),
        (Some(1), Some(1))
    );
    assert_eq!(v.dpms(DisplayId(A)), Some(Dpms::On));
    assert_eq!(v.dpms(DisplayId(B)), Some(Dpms::On));
    flip(&mut v);
    let commits = v.card().state().commits.len();
    v.input().unwrap();
    assert_eq!(v.card().state().commits.len(), commits, "nothing failed");
}

// Once a failed hotplug's retries run out, master is kept, and the next
// input tries the modeset again. Blanked, it is owed to the `unblank` of
// the same input, so nothing is committed while blanked.
#[test]
fn input_after_a_hotplugs_retries_ran_out_sets_the_modes() {
    let mut v = a_then_b(ModePolicy::default());
    v.card().state().listed.push(B);
    v.card().state().commit_errors.extend([Errno::INVAL; 200]);
    assert!(v.poll().is_err());
    while v.waits().1 {
        v.retry_wake();
    }
    assert_eq!(events(&mut v), [Event::WakeFailed]);
    assert!(v.card().state().master);
    v.card().state().commit_errors.clear();
    let (mut blank, at) = blanked(&mut v);
    let commits = v.card().state().commits.len();
    assert!(blank.input(at));
    v.input().unwrap();
    assert_eq!(v.card().state().commits.len(), commits, "blanked");
    v.unblank().unwrap();
    let c = v.card().last_commit().unwrap();
    assert_eq!(
        (c.get(100, "ACTIVE"), c.get(101, "ACTIVE")),
        (Some(1), Some(1))
    );
    assert_eq!(
        events(&mut v),
        [Event::Redraw(DisplayId(A)), Event::Added(DisplayId(B))]
    );
}

/// Wakes `v` while another program holds DRM master, and runs the fast
/// retries out: the card is asleep in the foreground after
/// [`Event::WakeFailed`].
fn slow_after_wake_failed(v: &mut Drm2d<FakeCard>) {
    v.card().state().master_elsewhere = true;
    assert!(v.wake_up().is_err());
    while v.waits().1 {
        v.retry_wake();
    }
    assert_eq!(events(v), [Event::WakeFailed]);
}

// The maintainer's decision of 2026-11-13 on the display hand-back: once
// the fast retries run out, the card tries the wake-up again at each slow
// retry, and wakes at the first one after the other program lets go of
// DRM master, with no input. A slow try that fails starts no fast retries.
// covers: platform.hand-back
#[test]
fn a_slow_retry_wakes_the_card_once_master_is_let_go() {
    let mut v = one_elsewhere();
    slow_after_wake_failed(&mut v);
    for _ in 0..3 {
        v.retry_slowly();
        assert_eq!(v.waits(), (false, false), "a failed slow try");
    }
    assert!(events(&mut v).is_empty());
    v.card().state().master_elsewhere = false;
    v.retry_slowly();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A)), Event::Awake]);
    assert!(v.card().state().master);
    let commits = v.card().state().commits.len();
    v.retry_slowly();
    assert_eq!(v.card().state().commits.len(), commits, "the card is awake");
}

// In the loop, the slow retry's timer is armed once the fast retries run
// out, and it wakes the card with no input once the other program lets go
// of master. The test counts the loop's turns until the card wakes.
#[test]
fn the_loop_wakes_the_card_at_a_slow_retry() {
    let (mut lp, mut app) = in_loop(one_elsewhere());
    slow_after_wake_failed(&mut app.0);
    assert!(app.0.slow_armed());
    app.0.card().state().master_elsewhere = false;
    let mut turns = 0;
    turn_until(&mut lp, &mut app, |app| {
        turns += 1;
        assert!(!app.0.waits().1, "a fast retry ran");
        app.0.events().any(|e| e == Event::Awake)
    });
    assert!(turns > 1, "the card woke before the slow retry fired");
    assert!(!app.0.slow_armed());
    assert_eq!(app.0.waits(), (false, false));
}

// A VT release stops the slow retries, and the acquire that follows starts
// the fast ones again.
#[test]
fn a_vt_release_stops_the_slow_retries() {
    let (_lp, mut app) = in_loop(one_elsewhere());
    let v = &mut app.0;
    slow_after_wake_failed(v);
    assert!(v.slow_armed());
    v.sleep();
    assert!(!v.slow_armed());
    assert_eq!(events(v), [Event::Asleep]);
    v.card().state().master_elsewhere = false;
    v.retry_slowly();
    assert!(events(v).is_empty(), "a slow try after the release");
    assert!(!v.card().state().master);
    v.card().state().master_elsewhere = true;
    assert!(v.wake_up().is_err());
    assert_eq!(v.waits(), (false, true));
    assert!(!v.slow_armed());
}

// While the slow retries run, a key press or a pointer action tries the
// wake-up at once, without waiting for the next slow try.
#[test]
fn input_tries_at_once_while_the_slow_retries_run() {
    let mut v = one_elsewhere();
    slow_after_wake_failed(&mut v);
    v.card().state().master_elsewhere = false;
    v.input().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A)), Event::Awake]);
    assert!(v.card().state().master);
}

// After a failed hotplug's retries run out, master is kept, and a slow
// retry sets the modes. Blanked, the slow retry commits nothing: the
// modeset is owed to the input that ends the blank, and the slow retries
// stop.
#[test]
fn a_slow_retry_sets_the_modes_unless_blanked() {
    let mut v = a_then_b(ModePolicy::default());
    v.card().state().listed.push(B);
    v.card().state().commit_errors.extend([Errno::INVAL; 200]);
    assert!(v.poll().is_err());
    while v.waits().1 {
        v.retry_wake();
    }
    assert_eq!(events(&mut v), [Event::WakeFailed]);
    v.retry_slowly();
    assert!(events(&mut v).is_empty(), "the card still refuses");
    v.card().state().commit_errors.clear();
    v.retry_slowly();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(B))]);
    let c = v.card().last_commit().unwrap();
    assert_eq!(
        (c.get(100, "ACTIVE"), c.get(101, "ACTIVE")),
        (Some(1), Some(1))
    );

    let (_lp, mut app) = in_loop(a_then_b(ModePolicy::default()));
    let v = &mut app.0;
    v.card().state().listed.push(B);
    v.card().state().commit_errors.extend([Errno::INVAL; 200]);
    assert!(v.poll().is_err());
    while v.waits().1 {
        v.retry_wake();
    }
    assert_eq!(events(v), [Event::WakeFailed]);
    v.card().state().commit_errors.clear();
    let (mut blank, at) = blanked(v);
    assert!(v.slow_armed());
    let commits = v.card().state().commits.len();
    v.retry_slowly();
    assert_eq!(v.card().state().commits.len(), commits, "blanked");
    assert!(!v.slow_armed(), "the slow retries stop while blanked");
    assert!(blank.input(at));
    v.input().unwrap();
    v.unblank().unwrap();
    let c = v.card().last_commit().unwrap();
    assert_eq!(
        (c.get(100, "ACTIVE"), c.get(101, "ACTIVE")),
        (Some(1), Some(1))
    );
}

// Finding 2 and the frame contract, rule 6: a display powered down lends
// no token, so no frame is drawn and lost; powered on, every buffer is
// age 0, its next frame goes whole, and the owner is told to redraw.
// covers: platform.drm2d-fbdev
#[test]
fn a_powered_down_display_lends_no_canvas() {
    let mut v = awake(one());
    frame(&mut v, &[DOT]).unwrap();
    flip(&mut v);
    frame(&mut v, &[DOT]).unwrap();
    flip(&mut v);
    v.events().for_each(drop);
    v.set_dpms(DisplayId(A), Dpms::Off).unwrap();
    assert!(!lends(&mut v, A));
    v.set_dpms(DisplayId(A), Dpms::On).unwrap();
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A))]);
    assert_eq!(age(&mut v, A), 0);
    frame(&mut v, &[DOT]).unwrap();
    let c = v.card().last_commit().unwrap();
    assert_eq!(clips(&c, primary(&v, A)), None, "the whole frame");
}

// The operator's decision: a hotplug while blanked records the change and
// commits nothing; the display plugged in stays dark, and the next input
// runs the modeset owed, with every display on.
#[test]
fn a_hotplug_while_blanked_commits_nothing_until_input() {
    let mut v = a_then_b(ModePolicy::default());
    v.setup_cursor(DisplayId(A), &[0; 4], 2, 2, (0, 0)).unwrap();
    v.show_cursor(DisplayId(A), 1, 1).unwrap();
    v.commit(DisplayId(A)).unwrap();
    flip(&mut v);
    let (mut blank, at) = blanked(&mut v);
    v.events().for_each(drop);
    let commits = v.card().state().commits.len();
    v.card().state().listed.push(B);
    v.poll().unwrap();
    assert!(events(&mut v).is_empty(), "no Redraw, nothing added yet");
    assert_eq!(v.card().state().commits.len(), commits, "nothing committed");
    assert_eq!(v.card().state().dpms[&A], 3);
    assert_eq!(v.dpms(DisplayId(A)), Some(Dpms::Off));
    assert!(blank.blanked(), "a hotplug is no input");
    activity(&mut v, &mut blank, at);
    let c = v.card().last_commit().unwrap();
    assert_ne!(c.flags & DRM_MODE_ATOMIC_ALLOW_MODESET, 0);
    assert_eq!(
        (c.get(100, "ACTIVE"), c.get(101, "ACTIVE")),
        (Some(1), Some(1))
    );
    assert_eq!(
        events(&mut v),
        [Event::Redraw(DisplayId(A)), Event::Added(DisplayId(B))]
    );
    assert_eq!(v.card().state().dpms[&A], 0);
    assert_eq!(v.dpms(DisplayId(A)), Some(Dpms::On));
    flip(&mut v);
    assert_eq!(age(&mut v, A), 0);
}

// A monitor asleep can leave and come back as a hotplug pulse. While
// blanked that changes nothing on screen: nothing is committed, and the
// blank's timer runs on.
#[test]
fn a_hotplug_pulse_while_blanked_changes_nothing_visible() {
    let mut v = awake(one());
    let (mut blank, at) = blanked(&mut v);
    v.events().for_each(drop);
    let commits = v.card().state().commits.len();
    let conn = v.card().state().connectors.remove(&A).unwrap();
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Removed(DisplayId(A))]);
    v.card().state().connectors.insert(A, conn);
    v.poll().unwrap();
    assert!(events(&mut v).is_empty());
    assert_eq!(v.card().state().commits.len(), commits, "nothing committed");
    assert_eq!(v.card().state().dpms[&A], 3);
    assert!(blank.blanked());
    assert_eq!(blank.due(at + DPMS_TIMEOUT / 2), Due::In(DPMS_TIMEOUT));
    activity(&mut v, &mut blank, at);
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A))]);
    assert_eq!(v.card().state().dpms[&A], 0);
}

// The blank holds whether or not a display's connector has a DPMS property,
// so a hotplug while blanked commits nothing.
#[test]
fn a_display_without_dpms_keeps_the_blank() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(800, 600, 60, true)]),
    ]);
    card.state().listed.retain(|&c| c == A);
    card.state().no_dpms.push(A);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(v.dpms(DisplayId(A)), None);
    let (mut blank, at) = blanked(&mut v);
    v.events().for_each(drop);
    let commits = v.card().state().commits.len();
    v.card().state().listed.push(B);
    v.poll().unwrap();
    assert_eq!(v.card().state().commits.len(), commits, "nothing committed");
    assert!(events(&mut v).is_empty());
    activity(&mut v, &mut blank, at);
    let c = v.card().last_commit().unwrap();
    assert_ne!(c.flags & DRM_MODE_ATOMIC_ALLOW_MODESET, 0);
    assert_eq!(events(&mut v), [Event::Added(DisplayId(B))]);
}

// A hotplug's modeset deferred behind a flip in flight, when the blank
// comes before the flip completes, commits nothing and is owed to the input
// that ends the blank.
#[test]
fn a_deferred_modeset_waits_for_input_once_blanked() {
    let mut v = a_then_b(ModePolicy::default());
    frame(&mut v, &[DOT]).unwrap();
    v.card().state().listed.push(B);
    v.poll().unwrap();
    assert_eq!(v.waits(), (true, false), "the modeset waits on the flip");
    let (mut blank, at) = blanked(&mut v);
    let commits = v.card().state().commits.len();
    flip(&mut v);
    assert_eq!(v.card().state().commits.len(), commits, "nothing committed");
    assert_eq!(v.card().state().dpms[&A], 3);
    assert_eq!(v.waits(), (false, false));
    v.events().for_each(drop);
    activity(&mut v, &mut blank, at);
    let c = v.card().last_commit().unwrap();
    assert_ne!(c.flags & DRM_MODE_ATOMIC_ALLOW_MODESET, 0);
    assert_eq!(
        (c.get(100, "ACTIVE"), c.get(101, "ACTIVE")),
        (Some(1), Some(1))
    );
    assert_eq!(v.card().state().dpms[&A], 0);
}

// The retries of a hotplug that failed commit nothing once blanked; the
// modeset is owed to the input that ends the blank.
#[test]
fn a_hotplug_retry_waits_for_input_once_blanked() {
    let mut v = a_then_b(ModePolicy::default());
    v.card().state().listed.push(B);
    v.card().state().commit_errors.extend([Errno::INVAL; 4]);
    assert!(v.poll().is_err());
    assert_eq!(v.waits(), (false, true), "the retries");
    let (mut blank, at) = blanked(&mut v);
    v.events().for_each(drop);
    let commits = v.card().state().commits.len();
    v.retry_wake();
    assert_eq!(v.card().state().commits.len(), commits, "nothing committed");
    assert_eq!(v.waits(), (false, false));
    assert!(events(&mut v).is_empty());
    assert_eq!(v.card().state().dpms[&A], 3);
    activity(&mut v, &mut blank, at);
    let c = v.card().last_commit().unwrap();
    assert_eq!(
        (c.get(100, "ACTIVE"), c.get(101, "ACTIVE")),
        (Some(1), Some(1))
    );
    assert_eq!(
        events(&mut v),
        [Event::Redraw(DisplayId(A)), Event::Added(DisplayId(B))]
    );
}

// A retry of a failed hotplug that fails again keeps DRM master and the
// displays online, so a blank in the retries' window powers them down and
// the next retry commits nothing; the input ending the blank runs the
// modeset with every display on.
#[test]
fn a_failed_retry_keeps_master_through_the_blank() {
    let mut v = a_then_b(ModePolicy::default());
    v.card().state().listed.push(B);
    v.card().state().commit_errors.extend([Errno::INVAL; 8]);
    assert!(v.poll().is_err());
    v.retry_wake();
    assert_eq!(v.waits(), (false, true), "the retries");
    assert!(v.card().state().master);
    let (mut blank, at) = blanked(&mut v);
    assert_eq!(v.card().state().dpms[&A], 3);
    v.events().for_each(drop);
    let commits = v.card().state().commits.len();
    v.retry_wake();
    assert_eq!(v.card().state().commits.len(), commits, "nothing committed");
    assert_eq!(v.card().state().dpms[&A], 3);
    activity(&mut v, &mut blank, at);
    let c = v.card().last_commit().unwrap();
    assert_eq!(
        (c.get(100, "ACTIVE"), c.get(101, "ACTIVE")),
        (Some(1), Some(1))
    );
    assert_eq!(v.dpms(DisplayId(A)), Some(Dpms::On));
}

// A wake-up runs the modeset a hotplug while blanked left owed, with every
// display on, and leaves nothing owed to the input after it.
#[test]
fn a_wake_up_runs_the_modeset_owed() {
    let mut v = a_then_b(ModePolicy::default());
    let (mut blank, at) = blanked(&mut v);
    let commits = v.card().state().commits.len();
    v.card().state().listed.push(B);
    v.poll().unwrap();
    assert_eq!(v.card().state().commits.len(), commits);
    v.sleep();
    flip(&mut v);
    v.events().for_each(drop);
    v.wake_up().unwrap();
    let c = v.card().last_commit().unwrap();
    assert_eq!(
        (c.get(100, "ACTIVE"), c.get(101, "ACTIVE")),
        (Some(1), Some(1))
    );
    assert_eq!(
        events(&mut v),
        [
            Event::Redraw(DisplayId(A)),
            Event::Added(DisplayId(B)),
            Event::Awake
        ]
    );
    assert_eq!(v.card().state().dpms[&A], 0);
    assert_eq!(v.dpms(DisplayId(A)), Some(Dpms::On));
    flip(&mut v);
    let commits = v.card().state().commits.len();
    activity(&mut v, &mut blank, at);
    assert_eq!(v.card().state().commits.len(), commits, "nothing owed");
}

// A display plugged in and out again while blanked commits nothing; the
// input that ends the blank brings the display left on.
#[test]
fn a_display_in_and_out_while_blanked_commits_nothing() {
    let mut v = a_then_b(ModePolicy::default());
    let (mut blank, at) = blanked(&mut v);
    v.events().for_each(drop);
    let commits = v.card().state().commits.len();
    for _ in 0..2 {
        v.card().state().listed.push(B);
        v.poll().unwrap();
        v.card().state().listed.retain(|&c| c == A);
        v.poll().unwrap();
    }
    assert_eq!(v.card().state().commits.len(), commits, "nothing committed");
    assert!(events(&mut v).is_empty());
    activity(&mut v, &mut blank, at);
    assert_eq!(v.card().state().dpms[&A], 0);
    assert_eq!(v.dpms(DisplayId(A)), Some(Dpms::On));
    assert_eq!(v.displays().collect::<Vec<_>>(), [DisplayId(A)]);
}

// A wake-up whose modeset fails, with a modeset owed, keeps the recorded
// DPMS as the hardware has it, and its retry brings every display on.
#[test]
fn a_failed_wake_up_keeps_the_recorded_dpms() {
    let mut v = a_then_b(ModePolicy::default());
    blanked(&mut v);
    v.card().state().listed.push(B);
    v.poll().unwrap();
    v.sleep();
    flip(&mut v);
    v.events().for_each(drop);
    v.card().state().commit_errors.extend([Errno::INVAL; 4]);
    assert!(v.wake_up().is_err());
    assert_eq!(v.card().state().dpms[&A], 3);
    assert_eq!(v.dpms(DisplayId(A)), Some(Dpms::Off));
    assert_eq!(v.waits(), (false, true), "the wake-up retries");
    v.retry_wake();
    assert_eq!(v.card().state().dpms[&A], 0);
    assert_eq!(v.dpms(DisplayId(A)), Some(Dpms::On));
    assert_eq!(
        events(&mut v),
        [
            Event::Redraw(DisplayId(A)),
            Event::Added(DisplayId(B)),
            Event::Awake
        ]
    );
}

// The flip of the modeset the input ending the blank runs is bounded, as
// every flip in flight is.
#[test]
fn the_flip_of_the_modeset_owed_is_bounded() {
    let (mut lp, mut app) = in_loop(a_then_b(ModePolicy::default()));
    let (mut blank, at) = blanked(&mut app.0);
    app.0.events().for_each(drop);
    app.0.card().state().listed.push(B);
    app.0.poll().unwrap();
    app.0.card().state().lose_flips = true;
    activity(&mut app.0, &mut blank, at);
    assert!(app.0.is_flipping(DisplayId(A)));
    app.0.card().complete_flips();
    let took = turn_until(&mut lp, &mut app, |app| {
        app.0.events().any(|e| e == Event::Flipped(DisplayId(A)))
    });
    assert!(took.as_millis() >= 900, "flipped after {took:?}");
}

// Where the modeset the input ending the blank runs fails, it is tried
// again as a failed hotplug is, and the displays come on; the blank, which
// the input ended, stays ended.
#[test]
fn a_failed_modeset_owed_is_tried_again() {
    let (mut lp, mut app) = in_loop(a_then_b(ModePolicy::default()));
    let (mut blank, at) = blanked(&mut app.0);
    app.0.events().for_each(drop);
    app.0.card().state().listed.push(B);
    app.0.poll().unwrap();
    app.0.card().state().commit_errors.extend([Errno::INVAL; 4]);
    assert!(blank.input(at));
    assert!(app.0.unblank().is_err());
    assert_eq!(app.0.card().state().dpms[&A], 3);
    let mut seen = Vec::new();
    turn_until(&mut lp, &mut app, |app| {
        seen.extend(app.0.events());
        seen.contains(&Event::Added(DisplayId(B)))
    });
    assert_eq!(app.0.card().state().dpms[&A], 0);
    assert_eq!(app.0.dpms(DisplayId(A)), Some(Dpms::On));
    assert!(!seen.contains(&Event::Awake), "no wake-up: {seen:?}");
    assert_eq!(app.0.waits(), (false, false));
}

// Input while blanked with no modeset owed powers the displays on through
// their DPMS, as before.
#[test]
fn input_with_no_modeset_owed_powers_on_through_dpms() {
    let mut v = awake(one());
    let (mut blank, at) = blanked(&mut v);
    v.events().for_each(drop);
    let commits = v.card().state().commits.len();
    activity(&mut v, &mut blank, at);
    assert_eq!(v.card().state().commits.len(), commits, "no modeset");
    assert_eq!(v.card().state().dpms[&A], 0);
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A))]);
    assert_eq!(age(&mut v, A), 0);
}

// Input with no modeset owed powers every display on through its DPMS,
// though one refuses; the one refused is left owed a modeset, which the
// retries run with every display on.
#[test]
fn a_refused_dpms_unblank_is_tried_again_as_a_modeset() {
    let mut v = a_then_b(ModePolicy::default());
    v.card().state().listed.push(B);
    v.poll().unwrap();
    flip(&mut v);
    let (mut blank, at) = blanked(&mut v);
    v.events().for_each(drop);
    // The stand-in refuses every connector property but DPMS.
    for o in v.outputs.iter_mut().filter(|o| o.id.0 == A) {
        o.dpms = o.dpms.map(|(p, d)| (p + 5000, d));
    }
    assert!(blank.input(at));
    assert!(v.unblank().is_err());
    assert_eq!(v.card().state().dpms[&B], 0, "B powered on");
    assert_eq!(v.card().state().dpms[&A], 3);
    assert_eq!(v.waits(), (false, true), "the retries");
    v.retry_wake();
    let c = v.card().last_commit().unwrap();
    assert_ne!(c.flags & DRM_MODE_ATOMIC_ALLOW_MODESET, 0);
    assert_eq!(
        (c.get(100, "ACTIVE"), c.get(101, "ACTIVE")),
        (Some(1), Some(1))
    );
    assert_eq!(v.card().state().dpms[&A], 0);
    assert_eq!(v.dpms(DisplayId(A)), Some(Dpms::On));
    assert_eq!(v.waits(), (false, false));
    assert!(!blank.blanked());
}

// Input that ends the blank while asleep does nothing and starts no
// retries: the wake-up brings every display on.
#[test]
fn an_unblank_while_asleep_does_nothing() {
    let mut v = awake(one());
    let (mut blank, at) = blanked(&mut v);
    v.sleep();
    flip(&mut v);
    let commits = v.card().state().commits.len();
    assert!(blank.input(at));
    v.unblank().unwrap();
    assert_eq!(v.waits(), (false, false));
    assert_eq!(v.card().state().commits.len(), commits);
}

// A display plugged in is set on, whatever DPMS its connector was left at.
#[test]
fn a_new_display_is_set_on() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    card.state().dpms.insert(A, 3);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(v.dpms(DisplayId(A)), Some(Dpms::On));
    assert_eq!(v.card().state().dpms[&A], 0);
    assert!(frame(&mut v, &[DOT]).is_ok());
}

// A key that ends the blank while a sleep waits on a flip starts nothing:
// once the VT is released, no retry takes master back or commits.
#[test]
fn an_unblank_during_a_sleep_starts_no_retry() {
    let mut v = a_then_b(ModePolicy::default());
    v.card().state().listed.push(B);
    v.poll().unwrap();
    flip(&mut v);
    v.events().for_each(drop);
    frame(&mut v, &[DOT]).unwrap();
    let (mut blank, at) = blanked(&mut v);
    v.sleep();
    assert_eq!(v.waits(), (true, false), "the sleep waits on A's flip");
    for o in v.outputs.iter_mut().filter(|o| o.id.0 == B) {
        o.dpms = o.dpms.map(|(p, d)| (p + 5000, d));
    }
    assert!(blank.input(at));
    v.input().unwrap();
    v.unblank().unwrap();
    flip(&mut v);
    assert!(events(&mut v).contains(&Event::Asleep));
    let commits = v.card().state().commits.len();
    v.retry_wake();
    assert!(
        !v.card().state().master,
        "master taken back after the release"
    );
    assert_eq!(
        v.card().state().commits.len(),
        commits,
        "a commit after the release"
    );
}

/// tier 3's guest: QEMU's virtio-gpu, one virtual connector (40) on its
/// encoder (41) and CRTC (39, index 0), a primary plane (35) and a cursor
/// plane (36) on that CRTC, and no overlay.
fn virtio_gpu() -> FakeCard {
    let card = FakeCard::default();
    {
        let mut s = card.state();
        s.atomic = true;
        s.universal = true;
        s.hotspot = true;
        s.crtcs.push(39);
        s.encoders.insert(
            41,
            Encoder {
                crtc: 0,
                possible_crtcs: 1,
            },
        );
        for (id, kind) in [(35, PLANE_PRIMARY), (36, PLANE_CURSOR)] {
            s.planes.insert(
                id,
                Plane {
                    crtcs: 1,
                    kind,
                    damage: false,
                },
            );
        }
        s.listed.push(40);
        s.dpms.insert(40, 0);
        s.connectors.insert(
            40,
            Connector {
                id: 40,
                kind: 15,
                kind_id: 1,
                connected: true,
                unknown: false,
                modes: vec![mode(1366, 768, 60, true)],
                mm: (0, 0),
                encoder: 0,
                encoders: vec![41],
            },
        );
    }
    card
}

#[test]
fn the_tier3_guests_display_comes_up_on_its_primary_plane() {
    let mut v = Drm2d::with(virtio_gpu(), ModePolicy::default()).unwrap();
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(40)), Event::Awake]);
    assert_eq!(v.name(DisplayId(40)), Some("Virtual-1"));
    assert_eq!(primary(&v, 40), 35);
    assert_eq!(cursor_plane(&v, 40), 36);
}

// The plane's properties hold its type, so a display whose planes cannot
// be read has no primary plane; the log names the read that failed.
#[test]
fn a_plane_whose_properties_cannot_be_read_is_named() {
    let card = virtio_gpu();
    card.state().unreadable.extend([35, 36]);
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    logs::capture();
    v.wake_up().unwrap();
    assert!(v.outputs.is_empty());
    let errors = logs::at_least(Level::Warn);
    assert!(
        errors
            .iter()
            .any(|l| l == "cannot read the properties of plane 35: Bad address (os error 14)"),
        "{errors:?}"
    );
}

#[test]
fn a_plane_list_that_cannot_be_read_is_named() {
    let card = virtio_gpu();
    card.state().failing.push("planes");
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    logs::capture();
    v.wake_up().unwrap();
    assert!(v.outputs.is_empty());
    let errors = logs::at_least(Level::Warn);
    assert!(
        errors
            .iter()
            .any(|l| l == "cannot list the card's planes: Input/output error (os error 5)"),
        "{errors:?}"
    );
}

#[test]
fn a_plane_whose_crtcs_cannot_be_read_is_named() {
    let card = virtio_gpu();
    card.state().crtcs_unreadable.push(35);
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    logs::capture();
    v.wake_up().unwrap();
    assert!(v.outputs.is_empty());
    let errors = logs::at_least(Level::Warn);
    assert!(
        errors
            .iter()
            .any(|l| l == "cannot read the CRTCs of plane 35: Input/output error (os error 5)"),
        "{errors:?}"
    );
}

// An overlay plane on no CRTC of the display is read only to hide it.
#[test]
fn a_plane_that_cannot_be_hidden_for_its_unread_type_is_named() {
    let card = virtio_gpu();
    card.state().planes.insert(
        37,
        Plane {
            crtcs: 0b10,
            kind: PLANE_OVERLAY,
            damage: false,
        },
    );
    card.state().unreadable.push(37);
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    logs::capture();
    v.wake_up().unwrap();
    assert_eq!(primary(&v, 40), 35);
    let errors = logs::at_least(Level::Warn);
    assert_eq!(
        errors,
        ["cannot read the properties of plane 37: Bad address (os error 14)"]
    );
}

#[test]
fn an_encoder_that_cannot_be_read_is_named() {
    let card = virtio_gpu();
    {
        let mut s = card.state();
        let conn = s.connectors.get_mut(&40).unwrap();
        conn.encoder = 99;
        conn.encoders = vec![98, 99, 41];
    }
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    logs::capture();
    v.wake_up().unwrap();
    assert_eq!(primary(&v, 40), 35, "the readable encoder drives it");
    // Each unreadable encoder is read, and logged, once.
    assert_eq!(
        logs::at_least(Level::Warn),
        [
            "cannot read encoder 99: No such file or directory (os error 2)",
            "cannot read encoder 98: No such file or directory (os error 2)",
        ]
    );
}

#[test]
fn a_crtc_mode_that_cannot_be_read_is_named() {
    let card = virtio_gpu();
    {
        let mut s = card.state();
        s.connectors.get_mut(&40).unwrap().encoder = 41;
        s.encoders.get_mut(&41).unwrap().crtc = 39;
        s.failing.push("crtc_mode");
    }
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    logs::capture();
    v.wake_up().unwrap();
    assert_eq!(primary(&v, 40), 35);
    assert_eq!(
        logs::at_least(Level::Warn),
        ["cannot read the mode of CRTC 39: Input/output error (os error 5)"]
    );
}

#[test]
fn a_dumb_buffer_capability_that_cannot_be_read_is_named() {
    let card = virtio_gpu();
    card.state().failing.push("cap");
    logs::capture();
    assert!(Drm2d::with(card, ModePolicy::default()).is_err());
    assert_eq!(
        logs::at_least(Level::Warn),
        ["cannot read the card's dumb buffer capability: Input/output error (os error 5)"]
    );
}

/// One display at 2560x1440 whose connector reports `mm`.
fn sized(mm: (u32, u32)) -> Drm2d<FakeCard> {
    let card = FakeCard::new(&[(A, vec![mode(2560, 1440, 60, true)])]);
    card.state().connectors.get_mut(&A).unwrap().mm = mm;
    awake(Drm2d::with(card, ModePolicy::default()).unwrap())
}

#[test]
fn the_density_comes_from_the_connectors_physical_size() {
    // A 27-inch monitor.
    let d = sized((597, 336)).density(DisplayId(A)).unwrap();
    assert!(d.measured());
    let (x, y) = d.dpi();
    assert_eq!((x.round(), y.round()), (109.0, 109.0));
}

#[test]
fn a_connector_with_no_physical_size_assumes_the_density() {
    let v = sized((0, 0));
    assert_eq!(v.density(DisplayId(A)), Some(Density::ASSUMED));
    assert_eq!(v.density(DisplayId(B)), None);
}

// ADR-1301 D3: a connector reporting 0 mm takes the size its EDID in
// sysfs states, and with none there still assumes the density
#[test]
fn a_connector_with_no_physical_size_takes_its_edids_in_sysfs() {
    let dir = sysfs_dir("edid");
    let conn = dir.join(format!("card0-{}", output::connector_name(11, 1)));
    std::fs::create_dir_all(&conn).unwrap();
    // a 27-inch monitor's base block: 60 by 34 cm
    let mut edid = vec![0u8; 128];
    edid[..8].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]);
    (edid[21], edid[22]) = (60, 34);
    edid[127] = 0u8.wrapping_sub(edid.iter().fold(0u8, |s, &b| s.wrapping_add(b)));
    std::fs::write(conn.join("edid"), &edid).unwrap();
    let density = |mm, sysfs: Option<&std::path::Path>| {
        let card = FakeCard::new(&[(A, vec![mode(2560, 1440, 60, true)])]);
        {
            let mut s = card.state();
            let c = s.connectors.get_mut(&A).unwrap();
            (c.kind, c.kind_id, c.mm) = (11, 1, mm);
            s.sysfs = sysfs.map(std::path::Path::to_path_buf);
        }
        awake(Drm2d::with(card, ModePolicy::default()).unwrap())
            .density(DisplayId(A))
            .unwrap()
    };
    let (from_edid, one_side, measured, none) = (
        density((0, 0), Some(&dir)),
        density((597, 0), Some(&dir)),
        density((299, 168), Some(&dir)),
        density((0, 0), Some(&dir.join("gone"))),
    );
    drop(dir);
    let round = |d: Density| (d.dpi().0.round(), d.dpi().1.round());
    assert!(from_edid.measured());
    assert_eq!(round(from_edid), (108.0, 108.0));
    assert_eq!(round(one_side), (108.0, 108.0));
    // the connector's own size comes first: 13.6 inches across
    assert_eq!(round(measured), (217.0, 218.0));
    assert_eq!(none, Density::ASSUMED);
}

#[test]
fn a_connector_with_an_implausible_size_assumes_the_density() {
    // A projector that reports 1 mm.
    let v = sized((1, 1));
    assert_eq!(v.density(DisplayId(A)), Some(Density::ASSUMED));
}

/// Leaves connector `conn` on CRTC 100 + `at` as another master would: a
/// mode set, active, and its primary plane showing a frame.
fn left_lit(card: &FakeCard, conn: u32, at: u32) {
    let mut s = card.state();
    s.connectors.get_mut(&conn).unwrap().encoder = 200 + at;
    s.encoders.get_mut(&(200 + at)).unwrap().crtc = 100 + at;
    s.crtc_modes.insert(100 + at, mode(640, 480, 60, true));
    s.bound.insert(conn, 100 + at);
    s.active.insert(100 + at, true);
    s.enabled.insert(100 + at, true);
    s.plane_crtc.insert(300 + 2 * at, 100 + at);
    s.plane_fb.insert(300 + 2 * at, 77);
}

/// A card with displays A and B at 640x480, B left lit by another master.
fn dark_card() -> FakeCard {
    let modes = vec![mode(640, 480, 60, true)];
    let card = FakeCard::new(&[(A, modes.clone()), (B, modes)]);
    left_lit(&card, B, 1);
    card
}

/// [`dark_card`] with the policy leaving `dark` dark.
fn with_dark(dark: &'static str) -> Drm2d<FakeCard> {
    dark_on(dark_card(), dark)
}

/// `card`, with the policy leaving `dark` dark.
fn dark_on(card: FakeCard, dark: &'static str) -> Drm2d<FakeCard> {
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    v.set_card_path(Some(String::from("pci-0000:03:00.0")));
    v.set_dark(Box::new(move |d: &Identity| d.connector == dark));
    v
}

/// The identity of connector `name` on the card `with_dark` makes.
fn identity(name: &str, lit_at_start: bool) -> Identity {
    Identity {
        connector: String::from(name),
        card: Some(String::from("pci-0000:03:00.0")),
        edid: None,
        connector_path: None,
        lit_at_start,
    }
}

// ADR-1401 D3: a display the rules send to dark is set off, a frame
// another master left included
#[test]
fn a_connector_the_policy_leaves_dark_is_committed_off_and_announced_as_no_display() {
    let mut v = with_dark("HDMI-A-2");
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A)), Event::Awake]);
    assert_eq!(v.displays().collect::<Vec<_>>(), [DisplayId(A)]);
    assert_eq!(v.name(DisplayId(B)), None);
    let c = v.card().last_commit().unwrap();
    assert_eq!(c.get(B, "CRTC_ID"), Some(0));
    assert_eq!(
        (c.get(101, "MODE_ID"), c.get(101, "ACTIVE")),
        (Some(0), Some(0))
    );
    assert_eq!(
        (c.get(302, "FB_ID"), c.get(302, "CRTC_ID")),
        (Some(0), Some(0))
    );
    {
        let s = v.card().state();
        assert_eq!(s.active.get(&101), Some(&false));
        assert_eq!(s.plane_crtc.get(&302), None);
    }
    assert_eq!(v.identity(DisplayId(A)), Some(&identity("HDMI-A-1", false)));
    assert_eq!(v.identity(DisplayId(B)), None);
    assert_eq!(v.dark().collect::<Vec<_>>(), [&identity("HDMI-A-2", true)]);
}

// A wake-up sets a dark connector off again, as another master may have
// lit it while vtium slept.
#[test]
fn a_dark_connector_another_master_lit_again_is_set_off_at_the_wake_up() {
    let mut v = awake(with_dark("HDMI-A-2"));
    v.sleep();
    flip(&mut v);
    assert_eq!(events(&mut v), [Event::Asleep]);
    left_lit(v.card(), B, 1);
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A)), Event::Awake]);
    let c = v.card().last_commit().unwrap();
    assert_eq!(c.get(B, "CRTC_ID"), Some(0));
    assert_eq!(c.get(101, "ACTIVE"), Some(0));
    assert_eq!(v.card().state().active.get(&101), Some(&false));
}

// A CRTC that shows nothing already is left out, so the commit asks no
// flip event of a CRTC that stays off.
#[test]
fn a_dark_connector_on_a_crtc_already_off_stays_out_of_the_commit() {
    let v = with_dark("HDMI-A-2");
    v.card().state().active.insert(101, false);
    let v = awake(v);
    assert_eq!(v.displays().collect::<Vec<_>>(), [DisplayId(A)]);
    let c = v.card().last_commit().unwrap();
    assert!(!c.mentions(B) && !c.mentions(101), "{c:?}");
    assert_eq!(v.dark().count(), 1);
}

// A lit display may take the CRTC a dark connector leaves, here one
// another master left powered down: the connector leaves it, so it shows
// no copy of the display, and the CRTC comes on for the display.
#[test]
fn a_crtc_a_dark_connector_leaves_drives_a_lit_display() {
    let modes = vec![mode(640, 480, 60, true)];
    let card = FakeCard::new(&[(A, modes.clone()), (B, modes)]);
    left_lit(&card, B, 0);
    card.state().active.insert(100, false);
    card.state().encoders.get_mut(&200).unwrap().possible_crtcs = 0b11;
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    v.set_dark(Box::new(|d: &Identity| d.connector == "HDMI-A-2"));
    let v = awake(v);
    let c = v.card().last_commit().unwrap();
    assert_eq!(
        (c.get(A, "CRTC_ID"), c.get(B, "CRTC_ID")),
        (Some(100), Some(0))
    );
    assert_eq!(c.get(100, "ACTIVE"), Some(1));
    assert_ne!(c.get(100, "MODE_ID"), Some(0));
    let s = v.card().state();
    assert_eq!((s.bound.get(&A), s.bound.get(&B)), (Some(&100), Some(&0)));
}

// With every display dark, vtium sets them off and keeps master, as with
// no display at all, while its VT is shown.
#[test]
fn every_display_dark_is_set_off_and_master_kept() {
    let card = FakeCard::new(&[(B, vec![mode(640, 480, 60, true)])]);
    left_lit(&card, B, 0);
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    v.set_dark(Box::new(|_: &Identity| true));
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Awake]);
    assert_eq!(v.displays().count(), 0);
    let c = v.card().last_commit().unwrap();
    assert_eq!(
        c.flags,
        DRM_MODE_ATOMIC_ALLOW_MODESET | DRM_MODE_ATOMIC_NONBLOCK
    );
    assert_eq!(
        (c.get(B, "CRTC_ID"), c.get(100, "ACTIVE")),
        (Some(0), Some(0))
    );
    assert_eq!(
        (c.get(300, "FB_ID"), c.get(300, "CRTC_ID")),
        (Some(0), Some(0))
    );
    let s = v.card().state();
    assert!(s.master && s.master_drops == 0, "master kept");
    assert_eq!(s.active.get(&100), Some(&false));
}

// A dark connector unplugged is forgotten, and plugged back it is asked
// of the policy again, no longer lit at start.
#[test]
fn a_dark_connector_unplugged_is_forgotten_and_asked_again_when_back() {
    let mut v = awake(with_dark("HDMI-A-2"));
    v.card().state().connectors.get_mut(&B).unwrap().connected = false;
    v.poll().unwrap();
    assert_eq!(v.dark().count(), 0);
    v.card().state().connectors.get_mut(&B).unwrap().connected = true;
    v.poll().unwrap();
    assert_eq!(v.dark().collect::<Vec<_>>(), [&identity("HDMI-A-2", false)]);
    assert_eq!(v.displays().collect::<Vec<_>>(), [DisplayId(A)]);
}

// ADR-1401 D9: a dark connector let go is asked of the policy again at
// the next scan, which lights it once the policy does; until let go the
// scan keeps it dark whatever the policy now says.
#[test]
fn a_dark_connector_let_go_is_asked_again_at_the_next_scan() {
    use std::cell::Cell;
    use std::rc::Rc;
    let dark = Rc::new(Cell::new(true));
    let mut v = Drm2d::with(dark_card(), ModePolicy::default()).unwrap();
    v.set_card_path(Some(String::from("pci-0000:03:00.0")));
    let policy = Rc::clone(&dark);
    v.set_dark(Box::new(move |d: &Identity| {
        policy.get() && d.connector == "HDMI-A-2"
    }));
    let mut v = awake(v);
    dark.set(false);
    v.poll().unwrap();
    assert_eq!(v.dark().count(), 1, "kept until let go");
    assert!(v.release_dark("HDMI-A-2"));
    assert!(!v.release_dark("HDMI-A-2"), "let go once");
    v.poll().unwrap();
    assert_eq!(v.dark().count(), 0);
    assert_eq!(
        v.displays().collect::<Vec<_>>(),
        [DisplayId(A), DisplayId(B)]
    );
    flip(&mut v);
    assert!(events(&mut v).contains(&Event::Added(DisplayId(B))));
}

// The legacy calls turn the dark connector's CRTC off.
#[test]
fn a_dark_connector_on_a_legacy_card_has_its_crtc_turned_off() {
    let card = dark_card();
    card.state().atomic = false;
    let v = awake(dark_on(card, "HDMI-A-2"));
    assert_eq!(v.displays().collect::<Vec<_>>(), [DisplayId(A)]);
    let s = v.card().state();
    assert_eq!(s.disabled_crtcs, [101]);
    assert_eq!(s.set_crtcs.iter().map(|c| c.2).collect::<Vec<_>>(), [A]);
    assert_eq!((s.bound.get(&B), s.active.get(&101)), (None, Some(&false)));
}

// ADR-1401 D4 and D9: a display's identity names its connector, its card
// and its monitor, read from the EDID the density reads, and marks the
// connector lit at start; with no policy every display is lit.
#[test]
fn a_displays_identity_names_its_connector_card_and_monitor() {
    let dir = sysfs_dir("identity");
    let conn = dir.join("card1-HDMI-A-2");
    std::fs::create_dir_all(&conn).unwrap();
    // maker AAA, product 1, serial string LARGE00001, 60 by 34 cm
    let mut edid = vec![0u8; 128];
    edid[..8].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]);
    edid[8..12].copy_from_slice(&[0x04, 0x21, 0x01, 0x00]);
    (edid[21], edid[22]) = (60, 34);
    edid[54..72].copy_from_slice(b"\0\0\0\xff\0LARGE00001\n  ");
    edid[127] = 0u8.wrapping_sub(edid.iter().fold(0u8, |s, &b| s.wrapping_add(b)));
    std::fs::write(conn.join("edid"), &edid).unwrap();
    let card = dark_card();
    card.state().sysfs = Some(dir.to_path_buf());
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    v.set_card_path(Some(String::from("pci-0000:03:00.0")));
    let v = awake(v);
    drop(dir);
    assert_eq!(
        v.displays().collect::<Vec<_>>(),
        [DisplayId(A), DisplayId(B)]
    );
    assert_eq!(v.identity(DisplayId(A)), Some(&identity("HDMI-A-1", false)));
    let b = v.identity(DisplayId(B)).unwrap();
    assert_eq!((b.connector.as_str(), b.lit_at_start), ("HDMI-A-2", true));
    assert_eq!(b.card.as_deref(), Some("pci-0000:03:00.0"));
    let id = b.edid.as_ref().unwrap();
    assert_eq!(id.to_string(), "AAA:0x0001:LARGE00001");
    // the same read gives the density, the connector reporting no size
    assert_eq!(
        v.density(DisplayId(B)).map(|d| d.dpi().0.round()),
        Some(27.0)
    );
    assert_eq!(v.dark().count(), 0);
}

// ADR-1401 D4: a DisplayPort multi-stream hub's port carries its connector's
// `PATH` in its identity, the text before the blob's NUL, read through the
// card as any other connector property is; a connector with no `PATH`
// carries none.
#[test]
fn a_hub_ports_identity_carries_its_connectors_path() {
    let card = dark_card();
    card.set_path(B, b"mst:213-1\0");
    let v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    let b = v.identity(DisplayId(B)).unwrap();
    assert_eq!(b.connector_path.as_deref(), Some("mst:213-1"));
    assert_eq!(b.connector, "HDMI-A-2");
    assert_eq!(v.identity(DisplayId(A)).unwrap().connector_path, None);
}

// A `PATH` naming no blob (0) leaves the display bound and without a path,
// with nothing logged; one naming a blob the card no longer holds does the
// same with one warning naming its connector; an empty one gives no path.
#[test]
fn a_path_the_card_cannot_give_leaves_the_display_bound_without_one() {
    let card = dark_card();
    card.state().paths.insert(A, 0);
    logs::capture();
    let v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(logs::at_least(Level::Warn), [] as [String; 0]);
    assert_eq!(
        v.displays().collect::<Vec<_>>(),
        [DisplayId(A), DisplayId(B)]
    );
    assert_eq!(v.identity(DisplayId(A)).unwrap().connector_path, None);

    let card = dark_card();
    card.state().paths.insert(B, 999_999);
    logs::capture();
    let v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(
        logs::at_least(Level::Warn),
        ["cannot read the PATH of connector HDMI-A-2: No such file or directory (os error 2)"]
    );
    assert_eq!(
        v.displays().collect::<Vec<_>>(),
        [DisplayId(A), DisplayId(B)]
    );
    assert_eq!(v.identity(DisplayId(B)).unwrap().connector_path, None);

    let card = dark_card();
    card.set_path(B, b"\0");
    let v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(v.identity(DisplayId(B)).unwrap().connector_path, None);
}

// A `PATH` blob freed between its two reads and its id given to a longer
// blob is refused, never read past the buffer its first length sized: the
// display is bound without a path and one warning names its connector.
#[test]
fn a_path_blob_that_changes_length_between_its_reads_gives_no_path() {
    let card = dark_card();
    card.set_path(B, b"mst:213-1\0");
    let blob = *card.state().paths.get(&B).unwrap();
    card.state()
        .replaced
        .insert(blob, b"mst:213-2-1-1-1\0".to_vec());
    logs::capture();
    let v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(
        logs::at_least(Level::Warn),
        [
            "cannot read the PATH of connector HDMI-A-2: the blob changed from 10 to 16 bytes between two reads"
        ]
    );
    assert_eq!(
        v.displays().collect::<Vec<_>>(),
        [DisplayId(A), DisplayId(B)]
    );
    assert_eq!(v.identity(DisplayId(B)).unwrap().connector_path, None);
}

// A `PATH` blob of `BLOB_MAX` bytes is read, and a longer one is refused
// unread with one warning naming its connector.
#[test]
fn a_path_blob_past_blob_max_is_refused_unread() {
    let card = dark_card();
    card.set_path(A, &vec![b'1'; crate::bounds::BLOB_MAX]);
    card.set_path(B, &vec![b'1'; crate::bounds::BLOB_MAX + 1]);
    logs::capture();
    let v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(
        logs::at_least(Level::Warn),
        [
            "cannot read the PATH of connector HDMI-A-2: the blob is 4097 bytes, past the 4096 vtium reads"
        ]
    );
    let a = v.identity(DisplayId(A)).unwrap();
    assert_eq!(a.connector_path.as_deref().map(str::len), Some(4096));
    assert_eq!(v.identity(DisplayId(B)).unwrap().connector_path, None);
}

// vtium/vtium#192: a connector is read in two, its counts and then its
// lists into buffers of those counts. A connector that changes between the
// two reads, as one torn down and its id given to another, is refused,
// whichever list changed and whichever way, and the next read gives it
// whole.
#[test]
fn a_connector_whose_lists_change_between_its_reads_is_refused() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    card.after_read(ListRead::Connector(A), |s| {
        let c = s.connectors.get_mut(&A).unwrap();
        c.modes.push(mode(320, 240, 60, false));
    });
    let e = card.connector(A).unwrap_err();
    assert_eq!(
        e.to_string(),
        "its modes changed from 1 to 2 between two reads"
    );
    let read = card.connector(A).unwrap();
    assert_eq!(
        read.modes,
        [mode(640, 480, 60, true), mode(320, 240, 60, false)]
    );

    card.after_read(ListRead::Connector(A), |s| {
        s.connectors.get_mut(&A).unwrap().modes.pop();
    });
    let e = card.connector(A).unwrap_err();
    assert_eq!(
        e.to_string(),
        "its modes changed from 2 to 1 between two reads"
    );

    card.after_read(ListRead::Connector(A), |s| {
        s.connectors.get_mut(&A).unwrap().encoders.push(299);
    });
    let e = card.connector(A).unwrap_err();
    assert_eq!(
        e.to_string(),
        "its encoders changed from 1 to 2 between two reads"
    );
    assert_eq!(card.connector(A).unwrap().encoders, [200, 299]);
}

// The first read of a connector probes it, as one with no room for modes
// does; the second gives room for one mode where the first found none, so
// it does not probe again and find modes the first did not count.
#[test]
fn a_connector_is_probed_once_a_read() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)]), (B, Vec::new())]);
    assert_eq!(card.connector(A).unwrap().modes.len(), 1);
    assert_eq!(card.connector(B).unwrap().modes.len(), 0);
    assert_eq!(card.state().probes, [A, B]);
    // Without DRM master the kernel probes nothing.
    card.state().master = false;
    assert_eq!(card.connector(A).unwrap().modes.len(), 1);
    assert_eq!(card.state().probes, [A, B]);
}

// The card writes a connector's modes and encoders only into a buffer that
// holds the whole list, and gives the full counts either way.
#[test]
fn a_connector_read_into_short_buffers_writes_neither_list() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true), mode(320, 240, 60, false)])]);
    card.state().connectors.get_mut(&A).unwrap().encoders = vec![200, 201];
    let mut modes = [Mode::default()];
    let mut encoders = [7u32];
    let read = card.read_connector(A, &mut modes, &mut encoders).unwrap();
    assert_eq!((read.modes, read.encoders), (2, 2));
    assert_eq!(modes, [Mode::default()]);
    assert_eq!(encoders, [7]);
}

// The CRTC a dark connector is on is read without probing the connector:
// only its encoder is wanted.
#[test]
fn a_dark_connectors_crtc_is_read_without_a_probe() {
    let v = with_dark("HDMI-A-2");
    v.card().state().probes.clear();
    assert_eq!(v.connector_crtc(B), Some(101));
    assert_eq!(v.connector_crtc(A), None);
    assert_eq!(v.card().state().probes, [] as [u32; 0]);
}

// A connector with more modes than `MODES_MAX`, or more encoders than
// `ENCODERS_MAX`, is refused unread; one with as many is read.
#[test]
fn a_connector_past_its_bounds_is_refused_unread() {
    use crate::bounds::{ENCODERS_MAX, MODES_MAX};
    let modes = |n: usize| -> Vec<Mode> {
        (0..n)
            .map(|i| mode(640 + u16::try_from(i).unwrap(), 480, 60, i == 0))
            .collect()
    };
    let card = FakeCard::new(&[(A, modes(MODES_MAX)), (B, modes(MODES_MAX + 1))]);
    assert_eq!(card.connector(A).unwrap().modes.len(), MODES_MAX);
    assert_eq!(
        card.connector(B).unwrap_err().to_string(),
        "it has 1025 modes, past the 1024 vtium reads"
    );
    card.state().connectors.get_mut(&A).unwrap().encoders = (0..33).collect();
    assert_eq!(
        card.connector(A).unwrap_err().to_string(),
        "it has 33 encoders, past the 32 vtium reads"
    );
    card.state().connectors.get_mut(&A).unwrap().encoders = (0..32).collect();
    assert_eq!(card.connector(A).unwrap().encoders.len(), ENCODERS_MAX);
}

// The scan leaves a connector that changed between its reads unbound, with
// a warning naming it at that scan, and the next scan reads it again and
// binds it.
#[test]
fn a_connector_refused_by_the_scan_is_bound_at_the_next_scan() {
    let card = dark_card();
    card.after_read(ListRead::Connector(B), |s| {
        let c = s.connectors.get_mut(&B).unwrap();
        c.modes.push(mode(320, 240, 60, false));
    });
    logs::capture();
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(
        logs::at_least(Level::Warn),
        ["cannot read connector 42: its modes changed from 1 to 2 between two reads"]
    );
    assert_eq!(v.displays().collect::<Vec<_>>(), [DisplayId(A)]);
    logs::capture();
    v.poll().unwrap();
    flip(&mut v);
    assert_eq!(logs::at_least(Level::Warn), [] as [String; 0]);
    assert_eq!(
        v.displays().collect::<Vec<_>>(),
        [DisplayId(A), DisplayId(B)]
    );
}

// An object's properties are read in two, their count and then their ids
// and values into buffers of that count. A count that changed between the
// two reads is refused, and so is one past `OBJECT_PROPERTIES_MAX`.
#[test]
fn properties_that_change_between_their_reads_are_refused() {
    use crate::bounds::OBJECT_PROPERTIES_MAX;
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    let plane = 300;
    let own = card.properties(plane, Object::Plane).unwrap().len();
    card.after_read(ListRead::Properties(plane), |s| {
        s.planes.get_mut(&300).unwrap().damage = false;
    });
    let e = card.properties(plane, Object::Plane).unwrap_err();
    assert_eq!(
        e.to_string(),
        format!(
            "its properties changed from {own} to {} between two reads",
            own - 1
        )
    );
    let names: Vec<String> = card
        .properties(plane, Object::Plane)
        .unwrap()
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert!(!names.iter().any(|n| n == "FB_DAMAGE_CLIPS"), "{names:?}");

    card.state()
        .extra_props
        .insert(plane, OBJECT_PROPERTIES_MAX - (own - 1));
    assert_eq!(
        card.properties(plane, Object::Plane).unwrap().len(),
        OBJECT_PROPERTIES_MAX
    );
    card.state()
        .extra_props
        .insert(plane, OBJECT_PROPERTIES_MAX - (own - 1) + 1);
    assert_eq!(
        card.properties(plane, Object::Plane)
            .unwrap_err()
            .to_string(),
        "it has 65 properties, past the 64 vtium reads"
    );
}

// The scan leaves a connector whose properties it cannot read unbound, with
// a warning naming it at that scan, and binds it at the next scan, its `PATH` read
// with the rest.
#[test]
fn a_connector_whose_properties_are_refused_is_bound_at_the_next_scan() {
    let card = dark_card();
    card.set_path(B, b"mst:213-1\0");
    let blob = *card.state().paths.get(&B).unwrap();
    card.state().paths.remove(&B);
    card.after_read(ListRead::Properties(B), move |s| {
        s.paths.insert(B, blob);
    });
    logs::capture();
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(
        logs::at_least(Level::Warn),
        [
            "cannot read the properties of connector HDMI-A-2: its properties changed from 2 to 3 between two reads"
        ]
    );
    assert_eq!(v.displays().collect::<Vec<_>>(), [DisplayId(A)]);
    logs::capture();
    v.poll().unwrap();
    flip(&mut v);
    assert_eq!(logs::at_least(Level::Warn), [] as [String; 0]);
    assert_eq!(
        v.displays().collect::<Vec<_>>(),
        [DisplayId(A), DisplayId(B)]
    );
    assert_eq!(
        v.identity(DisplayId(B)).unwrap().connector_path.as_deref(),
        Some("mst:213-1")
    );
}

// The card's planes are read in two, their count and then their ids into a
// buffer of that count. A count that changed between the reads is refused,
// and so is one past `PLANES_MAX`.
#[test]
fn planes_that_change_between_their_reads_are_refused() {
    use crate::bounds::PLANES_MAX;
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    let overlay = || Plane {
        crtcs: 1,
        kind: PLANE_OVERLAY,
        damage: false,
    };
    card.after_read(ListRead::Planes, move |s| {
        s.planes.insert(398, overlay());
    });
    let e = card.planes().unwrap_err();
    assert_eq!(
        e.to_string(),
        "its planes changed from 3 to 4 between two reads"
    );
    assert_eq!(card.planes().unwrap(), [300, 301, 398, 399]);
    for id in 0..u32::try_from(PLANES_MAX - 4).unwrap() {
        card.state().planes.insert(500 + id, overlay());
    }
    assert_eq!(card.planes().unwrap().len(), PLANES_MAX);
    card.state().planes.insert(499, overlay());
    assert_eq!(
        card.planes().unwrap_err().to_string(),
        "it has 33 planes, past the 32 vtium reads"
    );
}

// A display whose planes the scan cannot list finds no primary plane: the
// refusal is a warning, and the next scan reads the planes again and binds
// the display.
#[test]
fn a_display_whose_planes_are_refused_is_bound_at_the_next_scan() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    card.after_read(ListRead::Planes, |s| {
        s.planes.remove(&399);
    });
    logs::capture();
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(
        logs::at_least(Level::Warn),
        [
            "cannot list the card's planes: its planes changed from 3 to 2 between two reads",
            "no primary plane for HDMI-A-1",
        ]
    );
    assert!(v.outputs.is_empty());
    v.poll().unwrap();
    flip(&mut v);
    assert_eq!(v.displays().collect::<Vec<_>>(), [DisplayId(A)]);
}

// With no display, the card keeps master; a dark connector plugged in then
// is set off under it, and master is still kept after.
#[test]
fn a_dark_connector_plugged_in_with_no_display_is_set_off_under_the_master_kept() {
    let card = dark_card();
    card.state().connectors.get_mut(&B).unwrap().connected = false;
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    v.set_dark(Box::new(|_: &Identity| true));
    v.wake_up().unwrap();
    let commits = v.card().state().commits.len();
    assert!(v.card().state().master);
    v.card().state().connectors.get_mut(&B).unwrap().connected = true;
    v.poll().unwrap();
    let s = v.card().state();
    assert_eq!(s.commits.len(), commits + 1);
    let c = s.commits.last().unwrap();
    assert_eq!(
        (c.get(B, "CRTC_ID"), c.get(101, "ACTIVE")),
        (Some(0), Some(0))
    );
    assert_eq!(s.active.get(&101), Some(&false));
    assert!(s.master);
    assert_eq!(s.master_drops, 0, "master never let go");
}

// ADR-1401 D9: lit at start is visible at start. A CRTC another master
// left with a mode and powered down, by ACTIVE on an atomic card or by
// the connector's DPMS on a legacy one, is not lit.
#[test]
fn a_crtc_another_master_left_powered_down_is_not_lit_at_start() {
    let lit = |legacy: bool, on: bool| {
        let card = dark_card();
        {
            let mut s = card.state();
            s.atomic = !legacy;
            if legacy {
                s.dpms.insert(B, if on { 0 } else { 3 });
            } else {
                s.active.insert(101, on);
            }
        }
        let v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
        v.identity(DisplayId(B)).unwrap().lit_at_start
    };
    assert!(lit(false, true));
    assert!(!lit(false, false), "atomic, ACTIVE 0");
    assert!(lit(true, true));
    assert!(!lit(true, false), "legacy, DPMS off");
}

/// [`dark_card`] with connector 43, unplugged, still on B's CRTC as
/// another master left it.
fn shared_dark_card() -> FakeCard {
    let card = dark_card();
    {
        let mut s = card.state();
        s.listed.push(43);
        s.dpms.insert(43, 0);
        s.bound.insert(43, 101);
        s.connectors.insert(
            43,
            Connector {
                id: 43,
                kind: 10,
                kind_id: 1,
                connected: false,
                unknown: false,
                encoder: 201,
                encoders: vec![201],
                ..Connector::default()
            },
        );
    }
    card
}

// Turning a dark connector's CRTC off unbinds every connector on it, an
// unplugged one vtium neither binds nor darkens included, so the commit
// passes the kernel's check and the lit display comes up.
#[test]
fn a_dark_crtc_is_turned_off_with_every_connector_on_it() {
    let mut v = dark_on(shared_dark_card(), "HDMI-A-2");
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A)), Event::Awake]);
    let c = v.card().last_commit().unwrap();
    assert_eq!(
        (c.get(B, "CRTC_ID"), c.get(43, "CRTC_ID")),
        (Some(0), Some(0))
    );
    assert_eq!(c.get(101, "ACTIVE"), Some(0));
    assert_eq!(v.card().state().active.get(&101), Some(&false));
}

// A dark rule never costs the lit displays. Where the commit setting a dark
// connector off still fails, the modeset is tried again without it, logged
// once, and the lit displays come up.
#[test]
fn a_dark_connector_that_cannot_be_set_off_leaves_the_lit_displays_up() {
    logs::capture();
    let card = dark_card();
    card.state().refused.push(101);
    let mut v = dark_on(card, "HDMI-A-2");
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A)), Event::Awake]);
    let c = v.card().last_commit().unwrap();
    assert_eq!(c.get(A, "CRTC_ID"), Some(100));
    assert!(!c.mentions(B) && !c.mentions(101), "{c:?}");
    assert_eq!(v.card().state().active.get(&101), Some(&true));
    let warned = |logs: &[String]| logs.iter().filter(|l| l.contains("HDMI-A-2")).count();
    assert_eq!(warned(&logs::at_least(Level::Warn)), 1);
    // the next modeset that fails the same way logs nothing more
    v.sleep();
    flip(&mut v);
    v.wake_up().unwrap();
    assert_eq!(warned(&logs::at_least(Level::Warn)), 1);
    assert_eq!(v.displays().collect::<Vec<_>>(), [DisplayId(A)]);
}

// ADR-1401 D9: the boot display is the first connected one in the kernel's
// order, so a display plugged back in keeps its place.
#[test]
fn the_displays_keep_the_cards_connector_order_across_a_replug() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(800, 600, 60, true)]),
    ]);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    let both = [DisplayId(A), DisplayId(B)];
    assert_eq!(v.displays().collect::<Vec<_>>(), both);
    v.card().state().listed.retain(|&c| c == B);
    v.poll().unwrap();
    assert_eq!(v.displays().collect::<Vec<_>>(), [DisplayId(B)]);
    v.card().state().listed = vec![A, B];
    v.poll().unwrap();
    assert_eq!(v.displays().collect::<Vec<_>>(), both);
}

/// The kernel console's mode for a display whose preferred mode is
/// `w`x`h`, the one drm2d picks too.
fn console_mode(w: u16, h: u16) -> Vec<u8> {
    mode_bytes(&mode(w, h, 60, true).0)
}

/// Draws a frame of `byte` on display `id` once its flip is in, swaps it
/// and returns the framebuffer it went on, which holds the frame; the
/// events it raised are dropped.
fn drawn(v: &mut Drm2d<FakeCard>, id: u32, byte: u8) -> u32 {
    flip(v);
    let o = v.outputs.iter().find(|o| o.id.0 == id).unwrap();
    let (back, fb) = (o.back, o.back_fb());
    fill(v, id, byte, &[rect(0, 0, 640, 480)]).unwrap();
    flip(v);
    let o = v.outputs.iter().find(|o| o.id.0 == id).unwrap();
    assert_eq!(o.front(), back, "the frame is the front buffer");
    assert!(
        lock(o.buffers[back].memory().unwrap())
            .iter()
            .all(|&b| b == byte)
    );
    v.events().for_each(drop);
    fb
}

// A small panel unplugged has its CRTC turned off with vtium's
// framebuffers; plugged back while vtium holds no master, the kernel's
// console lights it first, and frames committed on the console's mode leave
// it dark until its mode is set again (vtium/vtium#18). While its VT is
// shown vtium keeps master with no display, so the console never takes the
// panel, and the panel's return sets its CRTC from off: its first frame
// shows.
#[test]
fn a_display_plugged_back_in_shows_its_first_frame() {
    let mut v = awake(one());
    drawn(&mut v, A, 0x11);
    v.card().state().connectors.get_mut(&A).unwrap().connected = false;
    v.card().hotplug(&console_mode(640, 480));
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Removed(DisplayId(A))]);
    {
        let s = v.card().state();
        assert_eq!(s.active.get(&100), Some(&false), "the CRTC went off");
        assert!(s.master, "no display, and still master: the VT is shown");
        assert_eq!(s.master_drops, 0);
    }
    v.card().state().connectors.get_mut(&A).unwrap().connected = true;
    v.card().hotplug(&console_mode(640, 480));
    assert!(
        v.card().state().console_fbs.is_empty(),
        "the console stays off"
    );
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A))]);
    let fb = drawn(&mut v, A, 0x22);
    assert!(v.card().shows(100, fb), "{:?}", v.card().state());
}

// A display that returns gets a full modeset whatever its CRTC shows: one
// plugged in while the VT was away, which the kernel's console lit with
// no process holding master, is set off and set again at the wake-up, so
// its first frame shows rather than stay dark on the console's mode.
#[test]
fn a_display_a_console_lit_while_away_is_set_anew_and_shows() {
    let mut v = a_then_b(ModePolicy::default());
    v.sleep();
    flip(&mut v);
    v.events().for_each(drop);
    v.card().state().listed.push(B);
    v.card().hotplug(&console_mode(800, 600));
    assert_eq!(v.card().state().console_lit, [101]);
    v.wake_up().unwrap();
    let off = v
        .card()
        .real_commits()
        .into_iter()
        .rev()
        .find(|c| c.get(101, "ACTIVE") == Some(0))
        .expect("a commit that sets B's CRTC off");
    assert_eq!(off.get(B, "CRTC_ID"), Some(0));
    let fb = drawn(&mut v, B, 0x33);
    assert!(v.card().shows(101, fb), "{:?}", v.card().state());
}

/// Whether a commit `v`'s card took sets `crtc` off.
fn sets_off(v: &Drm2d<FakeCard>, crtc: u32) -> bool {
    v.card()
        .real_commits()
        .iter()
        .any(|c| c.get(crtc, "ACTIVE") == Some(0))
}

// On a driver that allows a CRTC with no primary plane, i915 among them,
// the unplug leaves the panel's CRTC on, with its mode and the unplugged
// connector still on it. The return sets that CRTC off first, then sets
// the display anew, and its first frame shows.
#[test]
fn a_display_plugged_back_in_on_a_crtc_left_on_shows_its_first_frame() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    card.state().remove_fb = RemoveFb::PlaneOff;
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, A, 0x11);
    v.card().state().connectors.get_mut(&A).unwrap().connected = false;
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Removed(DisplayId(A))]);
    {
        let s = v.card().state();
        assert_eq!(s.active.get(&100), Some(&true), "the CRTC stayed on");
        assert_eq!(s.bound.get(&A), Some(&100));
    }
    v.card().state().connectors.get_mut(&A).unwrap().connected = true;
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A))]);
    let off = v
        .card()
        .real_commits()
        .into_iter()
        .find(|c| c.get(100, "ACTIVE") == Some(0))
        .expect("a commit that sets the CRTC off");
    assert_eq!(off.get(A, "CRTC_ID"), Some(0));
    let fb = drawn(&mut v, A, 0x22);
    assert!(v.card().shows(100, fb), "{:?}", v.card().state());
}

// On a legacy card whose driver keeps a CRTC lit when its framebuffer
// goes, as i915 does, the unplug turns the gone display's CRTC off, which
// takes the unplugged connector off it.
#[test]
fn a_display_gone_from_a_legacy_card_has_its_crtc_turned_off() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    card.state().remove_fb = RemoveFb::PlaneOff;
    card.state().atomic = false;
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, A, 0x11);
    v.card().state().connectors.get_mut(&A).unwrap().connected = false;
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Removed(DisplayId(A))]);
    let s = v.card().state();
    assert_eq!(s.disabled_crtcs, [100]);
    assert_eq!(s.active.get(&100), Some(&false), "the CRTC is off");
    assert_eq!(s.bound.get(&A), None, "the connector is off the CRTC");
    assert_eq!(s.crtc_modes.get(&100), None);
}

/// The debug lines since [`logs::capture`] that say a display's modeset
/// is on screen. `tools/vt/run-vt.sh` copies the card's state at each.
fn modesets_shown() -> Vec<String> {
    logs::at_least(Level::Debug)
        .into_iter()
        .filter(|l| l.ends_with(": the first flip after its modeset is done"))
        .collect()
}

const A_SHOWN: &str = "display HDMI-A-1: the first flip after its modeset is done";
const B_SHOWN: &str = "display HDMI-A-2: the first flip after its modeset is done";

// The stall the VT debug capture looks into: a display plugged back in,
// then its VT switched away and back. Each modeset logs its line once,
// when its flip's event arrives, and the frames after it log none.
#[test]
fn each_modeset_of_a_display_says_once_that_it_is_shown() {
    let mut v = awake(one());
    drawn(&mut v, A, 0x11);
    v.card().state().connectors.get_mut(&A).unwrap().connected = false;
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Removed(DisplayId(A))]);
    logs::capture();
    v.card().state().connectors.get_mut(&A).unwrap().connected = true;
    v.poll().unwrap();
    assert!(
        modesets_shown().is_empty(),
        "the modeset's flip is in flight"
    );
    drawn(&mut v, A, 0x22);
    drawn(&mut v, A, 0x33);
    assert_eq!(modesets_shown(), [A_SHOWN], "the replug's modeset");
    v.sleep();
    assert_eq!(events(&mut v).last(), Some(&Event::Asleep));
    logs::capture();
    v.wake_up().unwrap();
    assert!(
        modesets_shown().is_empty(),
        "the modeset's flip is in flight"
    );
    drawn(&mut v, A, 0x44);
    drawn(&mut v, A, 0x55);
    assert_eq!(modesets_shown(), [A_SHOWN], "the wake-up's modeset");
}

// A display plugged in sets every display again, and each says so once.
#[test]
fn a_hotplug_modeset_says_each_display_is_shown() {
    let mut v = a_then_b(ModePolicy::default());
    logs::capture();
    v.card().state().listed.push(B);
    v.poll().unwrap();
    flip(&mut v);
    assert_eq!(modesets_shown(), [A_SHOWN, B_SHOWN]);
}

// A legacy modeset sends no flip event, so the first frame's flip after
// it says the mode is shown.
#[test]
fn a_legacy_modeset_says_so_at_the_first_frames_flip() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    card.state().atomic = false;
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    logs::capture();
    v.wake_up().unwrap();
    assert!(modesets_shown().is_empty());
    drawn(&mut v, A, 0x11);
    drawn(&mut v, A, 0x22);
    assert_eq!(modesets_shown(), [A_SHOWN]);
}

// A modeset's flip that the bound takes as done may not be on screen, so
// it logs no line, and the event that comes late logs none either; the
// next modeset logs its own.
#[test]
fn a_modeset_flip_taken_as_done_does_not_say_it_is_shown() {
    let mut v = one();
    logs::capture();
    v.wake_up().unwrap();
    v.flip_expired(100);
    assert!(modesets_shown().is_empty(), "the flip's event was lost");
    flip(&mut v);
    drawn(&mut v, A, 0x11);
    assert!(modesets_shown().is_empty(), "the late event");
    v.sleep();
    v.wake_up().unwrap();
    flip(&mut v);
    assert_eq!(modesets_shown(), [A_SHOWN]);
}

/// [`a_then_b`]'s card with B's connector on A's CRTC, 100, as another
/// master left the two cloned there, which their encoders can, and the
/// card's calls atomic or not.
fn b_cloned_on_a(atomic: bool) -> Drm2d<FakeCard> {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(800, 600, 60, true)]),
    ]);
    {
        let mut s = card.state();
        s.atomic = atomic;
        s.listed.retain(|&c| c == A);
        s.encoders.get_mut(&201).unwrap().possible_crtcs = 0b11;
        s.clones.push((200, 201));
    }
    let v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    v.card().state().bind(B, 100);
    v
}

// A display that returns on a CRTC a display online drives only leaves
// that CRTC: the display online stays on, and the one returning is set on
// a CRTC of its own.
#[test]
fn a_display_returning_on_a_crtc_another_display_drives_leaves_it_on() {
    let mut v = b_cloned_on_a(true);
    let shown = drawn(&mut v, A, 0x44);
    v.card().state().listed.push(B);
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(B))]);
    assert!(!sets_off(&v, 100), "A's CRTC is never set off");
    assert!(v.card().shows(100, shown), "{:?}", v.card().state());
    assert_eq!(v.card().state().bound.get(&B), Some(&101));
}

// The legacy calls keep the same rule: a CRTC a display online drives is
// never turned off for a display that returns, while one only the
// returning display's connector is on is.
#[test]
fn a_legacy_display_returning_turns_off_only_a_crtc_no_display_drives() {
    let mut v = b_cloned_on_a(false);
    v.card().state().listed.push(B);
    v.poll().unwrap();
    assert!(
        v.card().state().disabled_crtcs.is_empty(),
        "A's CRTC stays on"
    );
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
    ]);
    card.state().atomic = false;
    card.state().listed.retain(|&c| c == A);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    left_lit(v.card(), B, 1);
    v.card().state().listed.push(B);
    v.poll().unwrap();
    assert_eq!(v.card().state().disabled_crtcs, [101]);
}

// The first scan's displays are set without an off commit first: a boot
// display keeps the frame the console left on it until vtium's first
// modeset puts vtium's own there.
#[test]
fn the_first_scans_displays_are_set_without_an_off_commit() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    left_lit(&card, A, 0);
    let v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    let commits = v.card().real_commits();
    assert_eq!(commits.len(), 1, "the modeset alone");
    assert_eq!(commits[0].get(100, "ACTIVE"), Some(1));
}

// A display that returns is set from off once: its modeset clears the mark,
// so the next wake-up sets it as any display online, with no off commit.
#[test]
fn a_returned_display_is_set_from_off_only_once() {
    let mut v = awake(one());
    v.card().state().connectors.get_mut(&A).unwrap().connected = false;
    v.poll().unwrap();
    v.card().state().connectors.get_mut(&A).unwrap().connected = true;
    v.poll().unwrap();
    flip(&mut v);
    assert!(v.outputs.iter().all(|o| !o.returning));
    v.sleep();
    flip(&mut v);
    let before = v.card().real_commits().len();
    v.wake_up().unwrap();
    let after = &v.card().real_commits()[before..];
    assert_eq!(after.len(), 1, "the wake-up's modeset alone: {after:?}");
}

// ADR-1401 D2, the buffer token.

/// A card with one display at 640x480 keeping `buffers` buffers, awake.
fn kept(buffers: Buffers) -> Drm2d<FakeCard> {
    let mut v = one();
    v.buffers = buffers;
    awake(v)
}

/// The age of each token lent, frame by frame, each frame drawn, swapped
/// and flipped.
fn ages(v: &mut Drm2d<FakeCard>, frames: usize) -> Vec<u32> {
    (0..frames)
        .map(|_| {
            let mut token = v.lend(DisplayId(A)).expect("a token");
            let age = token.age();
            token.draw(|c| c.pixels[0] = 1).unwrap();
            v.swap(token, &[DOT]).unwrap();
            flip(v);
            age
        })
        .collect()
}

// A display keeps as many buffers as it is given, and each token's age
// counts the display's own frames since its buffer was drawn: with one
// buffer always the frame before, with two the frame before that, with
// three the frame before that again; 0 until each buffer holds a frame.
#[test]
fn a_tokens_age_counts_the_frames_since_its_buffer_was_drawn() {
    for (buffers, want) in [
        (Buffers::One, vec![0, 1, 1, 1, 1]),
        (Buffers::Two, vec![0, 0, 2, 2, 2]),
        (Buffers::Three, vec![0, 0, 0, 3, 3]),
    ] {
        let mut v = kept(buffers);
        assert_eq!(v.outputs[0].buffers.len(), buffers.count());
        assert_eq!(ages(&mut v, 5), want, "{buffers:?}");
    }
}

// The buffers take turns: each frame swapped goes to the next buffer, and
// a modeset puts the first on screen.
#[test]
fn three_buffers_take_turns() {
    let mut v = kept(Buffers::Three);
    let fbs: Vec<u32> = v.outputs[0].buffers.iter().map(|b| b.fb).collect();
    let mut shown = Vec::new();
    for _ in 0..4 {
        frame(&mut v, &[DOT]).unwrap();
        let c = v.card().last_commit().unwrap();
        shown.push(c.get(primary(&v, A), "FB_ID").unwrap());
        flip(&mut v);
    }
    let want: Vec<u64> = [1, 2, 0, 1].iter().map(|&i| u64::from(fbs[i])).collect();
    assert_eq!(shown, want);
}

// Two displays of one card count their own frames, so their ages differ
// when one draws more often.
#[test]
fn two_displays_of_one_card_keep_their_ages_apart() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(800, 600, 60, true)]),
    ]);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    for _ in 0..3 {
        fill(&mut v, A, 1, &[DOT]).unwrap();
        flip(&mut v);
    }
    fill(&mut v, B, 1, &[DOT]).unwrap();
    flip(&mut v);
    assert_eq!((age(&mut v, A), age(&mut v, B)), (2, 0));
    fill(&mut v, B, 1, &[DOT]).unwrap();
    flip(&mut v);
    assert_eq!((age(&mut v, A), age(&mut v, B)), (2, 2));
}

// While its token is out a display lends no other and is not ready for a
// frame, so a display has one frame on its way at a time.
#[test]
fn a_display_lends_no_second_token_while_one_is_out() {
    for buffers in [Buffers::One, Buffers::Two, Buffers::Three] {
        let mut v = kept(buffers);
        let token = v.lend(DisplayId(A)).unwrap();
        assert!(v.lend(DisplayId(A)).is_none(), "{buffers:?}");
        assert!(!v.ready_for_frame(DisplayId(A)));
        v.give_back(token);
        assert!(v.ready_for_frame(DisplayId(A)));
        assert!(lends(&mut v, A));
    }
}

// With two buffers the frame after a swap waits for its flip; with three
// the third buffer is free while the second flips, and with one vtium draws
// into the buffer shown, so neither waits. A frame kept from a busy swap
// waits for the flip whatever the buffers.
#[test]
fn one_and_three_buffers_lend_while_a_flip_is_pending() {
    for (buffers, ready) in [
        (Buffers::One, true),
        (Buffers::Two, false),
        (Buffers::Three, true),
    ] {
        let mut v = kept(buffers);
        frame(&mut v, &[DOT]).unwrap();
        assert!(v.is_flipping(DisplayId(A)));
        assert_eq!(v.ready_for_frame(DisplayId(A)), ready, "{buffers:?}");
        assert_eq!(lends(&mut v, A), ready, "{buffers:?}");
        if ready {
            let busy = frame(&mut v, &[DOT]);
            assert!(matches!(busy, Err(SwapError::Busy)), "{buffers:?}");
            assert!(!v.ready_for_frame(DisplayId(A)), "the kept frame waits");
            flip(&mut v);
            assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Frame);
        }
    }
}

// vtium/vtium#246: with three buffers, a frame refused as busy keeps its
// damage for the commit that sends it once the flip ends, and the frame
// after carries only its own. A frame drawn over the kept one before it is
// sent carries both damages in one commit, and again the frame after
// carries only its own.
#[test]
fn a_kept_frames_damage_goes_out_once() {
    let kept_damage = rect(100, 100, 8, 16);
    let next = rect(5, 5, 1, 1);
    let later = rect(0, 0, 8, 16);
    let mut v = kept(Buffers::Three);
    let plane = primary(&v, A);
    frame(&mut v, &[DOT]).unwrap();
    assert!(matches!(
        frame(&mut v, &[kept_damage]),
        Err(SwapError::Busy)
    ));
    flip(&mut v);
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Frame);
    let c = v.card().last_commit().unwrap();
    assert_eq!(
        clips(&c, plane),
        Some(vec![kept_damage]),
        "sent by the commit"
    );
    flip(&mut v);
    frame(&mut v, &[next]).unwrap();
    let c = v.card().last_commit().unwrap();
    assert_eq!(clips(&c, plane), Some(vec![next]), "and by no frame after");

    let mut v = kept(Buffers::Three);
    frame(&mut v, &[DOT]).unwrap();
    assert!(matches!(
        frame(&mut v, &[kept_damage]),
        Err(SwapError::Busy)
    ));
    flip(&mut v);
    assert_eq!(age(&mut v, A), 1, "the buffer lent holds the kept frame");
    assert_eq!(frame(&mut v, &[next]).unwrap(), Swapped::Frame);
    let c = v.card().last_commit().unwrap();
    assert_eq!(
        clips(&c, plane),
        Some(vec![kept_damage, next]),
        "drawn over"
    );
    flip(&mut v);
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Nothing);
    frame(&mut v, &[later]).unwrap();
    let c = v.card().last_commit().unwrap();
    assert_eq!(clips(&c, plane), Some(vec![later]));
}

// A cursor commit while a token is out sends the cursor plane alone: the
// frame kept from a failed swap goes with the token's own swap, so the
// buffer the render thread draws into is never put on screen under it.
#[test]
fn a_commit_while_a_token_is_out_keeps_the_kept_frame_for_it() {
    let mut v = kept(Buffers::Two);
    v.card().state().commit_errors.push_back(Errno::INVAL);
    assert!(matches!(frame(&mut v, &[DOT]), Err(SwapError::Failed(_))));
    let token = v.lend(DisplayId(A)).unwrap();
    assert_eq!(token.age(), 1, "the buffer holds the frame that failed");
    assert!(!v.need_commit(DisplayId(A)));
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Nothing);
    assert_eq!(v.swap(token, &[]).unwrap(), Swapped::Frame);
}

// A modeset that gives the display new buffers while its token is out
// keeps the token's buffer allocated and mapped: the render thread still
// draws into it, the modeset does not wait for it, and it is freed when the
// token comes back, which is too late. The next frame is drawn whole, into
// a new buffer.
#[test]
fn a_buffer_replaced_while_its_token_is_out_stays_until_the_token_returns() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true), mode(320, 240, 60, false)])]);
    let policy = ModePolicy {
        use_original: false,
        wanted: Some(Box::new(|_: &str| {
            Some(Wanted {
                width: 320,
                height: 240,
                rate: None,
            })
        })),
    };
    let mut v = awake(Drm2d::with(card, policy).unwrap());
    let mut token = v.lend(DisplayId(A)).unwrap();
    let old = v.outputs[0].buffers[token.buffer()].handle;
    // The wake-up's test commit fails, so it is tried again in the
    // display's default mode, which needs new buffers.
    v.sleep();
    flip(&mut v);
    v.card().state().commit_errors.push_back(Errno::INVAL);
    v.wake_up().unwrap();
    flip(&mut v);
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)), "a new mode");
    assert!(
        v.outputs[0].buffers.iter().all(|b| b.handle != old),
        "new buffers"
    );
    assert!(
        v.card().state().dumbs.contains_key(&old),
        "the token's buffer stays allocated"
    );
    assert!(!v.ready_for_frame(DisplayId(A)), "the token is still out");
    token.draw(|c| c.pixels.fill(7)).expect("still mapped");
    let from = v.card().state().buffer_calls.len();
    assert!(matches!(v.swap(token, &[DOT]), Err(SwapError::Dropped)));
    assert!(buffer_calls(&v, from).contains(&BufferCall::DestroyDumb(old)));
    assert!(!v.card().state().dumbs.contains_key(&old));
    assert_eq!(age(&mut v, A), 0);
    assert_eq!(token_size(&mut v, A), (640, 480));
}

// A token that comes back after its display's VT was released, or after
// its display was powered down, is dropped: the frame is not shown and
// every buffer is age 0, so the next frame is drawn whole.
#[test]
fn a_token_back_after_a_vt_release_or_a_blank_is_dropped() {
    for release in [true, false] {
        let mut v = awake(one());
        for _ in 0..3 {
            frame(&mut v, &[DOT]).unwrap();
            flip(&mut v);
        }
        let token = v.lend(DisplayId(A)).unwrap();
        assert_eq!(token.age(), 2);
        if release {
            v.sleep();
            flip(&mut v);
            v.wake_up().unwrap();
            flip(&mut v);
        } else {
            v.set_dpms(DisplayId(A), Dpms::Off).unwrap();
            v.set_dpms(DisplayId(A), Dpms::On).unwrap();
        }
        let commits = v.card().state().commits.len();
        assert!(matches!(v.swap(token, &[DOT]), Err(SwapError::Dropped)));
        assert_eq!(v.card().state().commits.len(), commits, "nothing shown");
        assert_eq!(age(&mut v, A), 0, "release: {release}");
        frame(&mut v, &[DOT]).unwrap();
        flip(&mut v);
        assert_eq!(age(&mut v, A), 0, "the other buffer, release: {release}");
    }
}

// A token that comes back to a display that has gone is dropped, and its
// buffer is freed then.
#[test]
fn a_token_back_to_a_display_gone_is_dropped() {
    let mut v = awake(one());
    let token = v.lend(DisplayId(A)).unwrap();
    let held = v.outputs[0].buffers[token.buffer()].handle;
    v.card().state().connectors.get_mut(&A).unwrap().connected = false;
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Removed(DisplayId(A))]);
    assert!(v.card().state().dumbs.contains_key(&held));
    assert!(matches!(v.swap(token, &[DOT]), Err(SwapError::Dropped)));
    assert!(v.card().state().dumbs.is_empty());
}

// A token the owner drops instead of giving back frees the display to
// lend again, with every buffer at age 0, as for one that came back late.
#[test]
fn a_token_dropped_unreturned_leaves_every_buffer_age_0() {
    let mut v = awake(one());
    for _ in 0..3 {
        frame(&mut v, &[DOT]).unwrap();
        flip(&mut v);
    }
    let token = v.lend(DisplayId(A)).unwrap();
    assert_eq!(token.age(), 2);
    assert!(!v.ready_for_frame(DisplayId(A)));
    drop(token);
    assert!(v.ready_for_frame(DisplayId(A)));
    assert_eq!(age(&mut v, A), 0);
}

// With one buffer the sleep's clear finds the buffer shown lent: the
// token's memory is cleared when it comes back, after the render thread
// is done with it.
#[test]
fn the_sleep_clears_a_lent_buffer_when_its_token_returns() {
    let mut v = kept(Buffers::One);
    let mut token = v.lend(DisplayId(A)).unwrap();
    v.sleep();
    token.draw(|c| c.pixels.fill(9)).unwrap();
    let map = Arc::clone(v.outputs[0].buffers[0].memory().unwrap());
    assert!(matches!(v.swap(token, &[DOT]), Err(SwapError::Dropped)));
    assert!(lock(&map).iter().all(|&b| b == 0));
}

// The token's memory goes to the render thread and is drawn there.
#[test]
fn a_token_is_drawn_into_on_another_thread() {
    let mut v = awake(one());
    let mut token = v.lend(DisplayId(A)).unwrap();
    let index = token.buffer();
    let token = std::thread::spawn(move || {
        token.draw(|c| c.pixels[..4].fill(0x42)).unwrap();
        token
    })
    .join()
    .unwrap();
    v.swap(token, &[DOT]).unwrap();
    assert_eq!(
        lock(v.outputs[0].buffers[index].memory().unwrap())[..4],
        [0x42; 4]
    );
}

// A display whose connector has no DPMS property stays lit through the
// blank, and nothing powers it on after it, so nothing else sets its ages
// to 0: a token lent before the blank and back after it is dropped, and
// the drop alone leaves every buffer at age 0.
#[test]
fn a_token_back_after_a_blank_without_dpms_leaves_every_buffer_age_0() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    card.state().no_dpms.push(A);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    for _ in 0..3 {
        frame(&mut v, &[DOT]).unwrap();
        flip(&mut v);
    }
    let token = v.lend(DisplayId(A)).unwrap();
    assert_eq!(token.age(), 2);
    v.set_dpms(DisplayId(A), Dpms::Off).unwrap();
    v.set_dpms(DisplayId(A), Dpms::On).unwrap();
    assert!(matches!(v.swap(token, &[DOT]), Err(SwapError::Dropped)));
    assert_eq!(age(&mut v, A), 0);
}

// A retake, a wake-up with no release before it, sets every display up
// again: what each buffer holds counts as unknown, so a token lent before
// it comes back too late, and each buffer is drawn whole after it.
#[test]
fn a_token_back_after_a_retake_is_dropped() {
    let mut v = awake(one());
    for _ in 0..3 {
        frame(&mut v, &[DOT]).unwrap();
        flip(&mut v);
    }
    let token = v.lend(DisplayId(A)).unwrap();
    assert_eq!(token.age(), 2);
    v.wake_up().unwrap();
    flip(&mut v);
    assert!(matches!(v.swap(token, &[DOT]), Err(SwapError::Dropped)));
    for _ in 0..2 {
        assert_eq!(age(&mut v, A), 0);
        frame(&mut v, &[DOT]).unwrap();
        flip(&mut v);
    }
    assert_eq!(age(&mut v, A), 2);
}

// A hotplug's modeset that gives a display new buffers, with no wake-up
// around it, takes a new lease: a token lent for an old buffer comes back
// too late, and its buffer is freed then. Here the modeset with the
// configured mode fails its test commit, so every display falls back to
// its default mode, which needs new buffers for A.
#[test]
fn new_buffers_from_a_hotplug_drop_a_token_lent_before() {
    let policy = ModePolicy {
        use_original: false,
        wanted: Some(Box::new(|_: &str| {
            Some(Wanted {
                width: 320,
                height: 240,
                rate: None,
            })
        })),
    };
    let mut v = a_then_b(policy);
    assert_eq!(v.size(DisplayId(A)), Some((320, 240)));
    let token = v.lend(DisplayId(A)).unwrap();
    let old = v.outputs[0].buffers[token.buffer()].handle;
    v.card().state().listed.push(B);
    v.card().state().commit_errors.push_back(Errno::INVAL);
    v.poll().unwrap();
    flip(&mut v);
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)), "the default mode");
    assert!(v.outputs[0].buffers.iter().all(|b| b.handle != old));
    assert!(matches!(v.swap(token, &[DOT]), Err(SwapError::Dropped)));
    assert!(!v.card().state().dumbs.contains_key(&old));
    assert_eq!(age(&mut v, A), 0);
}

// vtium/vtium#208: a display online whose mode a modeset changes in place
// is told to redraw, and is not announced as added again: its owner reads
// the display's new size and refresh rate when it hears `Redraw`. Here the
// hotplug that brings B fails its test commit with A's configured mode,
// so every display falls back to its default mode and A, kept on its
// connector, goes from 320x240 to 640x480.
#[test]
fn a_mode_changed_in_place_asks_for_a_redraw_at_the_new_size() {
    let policy = ModePolicy {
        use_original: false,
        wanted: Some(Box::new(|_: &str| {
            Some(Wanted {
                width: 320,
                height: 240,
                rate: None,
            })
        })),
    };
    let mut v = a_then_b(policy);
    events(&mut v);
    assert_eq!(v.size(DisplayId(A)), Some((320, 240)));
    v.card().state().listed.push(B);
    v.card().state().commit_errors.push_back(Errno::INVAL);
    v.poll().unwrap();
    assert_eq!(
        events(&mut v),
        [Event::Redraw(DisplayId(A)), Event::Added(DisplayId(B))]
    );
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)), "the default mode");
    assert_eq!(v.refresh_mhz(DisplayId(A)), Some(60_000));
    flip(&mut v);
    assert_eq!(token_size(&mut v, A), (640, 480));
    assert_eq!(age(&mut v, A), 0, "drawn whole");
}

// vtium/vtium#216: a connector that stays connected while its list of
// modes changes, as when a monitor is swapped faster than its disconnect
// is seen, gets its mode chosen again from the new list. Here the new
// monitor prefers 800x600, so A goes from 640x480 to 800x600, is told to
// redraw and is not announced as added again. A hotplug that finds the
// same list sets no mode.
#[test]
fn a_connector_that_lists_new_modes_takes_its_new_preferred_mode() {
    let mut v = awake(one());
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)));
    let commits = v.card().state().commits.len();
    v.poll().unwrap();
    assert_eq!(
        v.card().state().commits.len(),
        commits,
        "the same modes set nothing"
    );
    let swapped = vec![mode(800, 600, 60, true), mode(640, 480, 60, false)];
    v.card().state().connectors.get_mut(&A).unwrap().modes = swapped;
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A))]);
    let c = v.card().last_commit().unwrap();
    assert_eq!(
        *c.blob(100, "MODE_ID").unwrap(),
        mode_bytes(&mode(800, 600, 60, true).0)
    );
    assert_eq!(v.size(DisplayId(A)), Some((800, 600)));
    flip(&mut v);
    assert_eq!(token_size(&mut v, A), (800, 600));
    assert_eq!(age(&mut v, A), 0, "drawn whole");
}

/// A directory of its own for a test's sysfs, named for the test, which
/// the test removes when it ends.
fn sysfs_dir(test: &str) -> Scratch {
    Scratch::new(&format!("drm2d-{test}"))
}

/// Writes connector `name`'s EDID under `dir`, as sysfs shows it: maker
/// AAA, product 1, serial string `serial`, `cm` across and down.
fn write_edid(dir: &std::path::Path, name: &str, serial: &[u8; 10], cm: (u8, u8)) {
    let conn = dir.join(format!("card1-{name}"));
    std::fs::create_dir_all(&conn).unwrap();
    let mut edid = vec![0u8; 128];
    edid[..8].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0]);
    edid[8..12].copy_from_slice(&[0x04, 0x21, 0x01, 0x00]);
    (edid[21], edid[22]) = cm;
    edid[54..59].copy_from_slice(b"\0\0\0\xff\0");
    edid[59..69].copy_from_slice(serial);
    edid[69..72].copy_from_slice(b"\n  ");
    edid[127] = 0u8.wrapping_sub(edid.iter().fold(0u8, |s, &b| s.wrapping_add(b)));
    std::fs::write(conn.join("edid"), &edid).unwrap();
}

/// [`one`], its connector HDMI-A-1 showing monitor `serial`, 60 by 34 cm,
/// through the sysfs at `dir`; asleep.
fn one_showing(dir: &std::path::Path, serial: &[u8; 10]) -> Drm2d<FakeCard> {
    write_edid(dir, "HDMI-A-1", serial, (60, 34));
    let v = one();
    v.card().state().sysfs = Some(dir.to_path_buf());
    v
}

/// The serial string display `id`'s identity names, if any.
fn serial(v: &Drm2d<FakeCard>, id: u32) -> Option<String> {
    v.identity(DisplayId(id))
        .and_then(|i| i.edid.as_ref())
        .map(|e| e.to_string())
}

// vtium/vtium#216: a connector that shows another monitor than the one its
// display was bound to, as when a monitor is swapped faster than its
// disconnect is seen, is let go and bound again as the new monitor: the
// owner hears it removed and added, and the display takes the new
// monitor's identity, density and mode.
#[test]
fn a_connector_showing_another_monitor_is_bound_again() {
    let dir = sysfs_dir("another-monitor");
    let mut v = awake(one_showing(&dir, b"MONITOR001"));
    assert_eq!(serial(&v, A).as_deref(), Some("AAA:0x0001:MONITOR001"));
    write_edid(&dir, "HDMI-A-1", b"MONITOR002", (30, 17));
    let swapped = vec![mode(800, 600, 60, true)];
    v.card().state().connectors.get_mut(&A).unwrap().modes = swapped;
    v.poll().unwrap();
    drop(dir);
    assert_eq!(
        events(&mut v),
        [Event::Removed(DisplayId(A)), Event::Added(DisplayId(A))]
    );
    assert_eq!(serial(&v, A).as_deref(), Some("AAA:0x0001:MONITOR002"));
    assert_eq!(v.size(DisplayId(A)), Some((800, 600)));
    // 800 pixels across 30 cm, where 640 across 60 cm gave 27
    assert_eq!(
        v.density(DisplayId(A)).map(|d| d.dpi().0.round()),
        Some(68.0)
    );
    flip(&mut v);
    assert_eq!(token_size(&mut v, A), (800, 600));
    assert_eq!(age(&mut v, A), 0);
}

// vtium/vtium#216: the same monitor keeps its display. With the same modes
// a hotplug sets nothing; with an EDID that cannot be read for a moment it
// sets nothing; with new modes, as after a DisplayPort link is trained
// again, its mode is chosen again in place and it is told to redraw.
#[test]
fn the_same_monitor_keeps_its_display() {
    let dir = sysfs_dir("same-monitor");
    let mut v = awake(one_showing(&dir, b"MONITOR001"));
    let commits = v.card().state().commits.len();
    v.poll().unwrap();
    std::fs::remove_file(dir.join("card1-HDMI-A-1").join("edid")).unwrap();
    v.poll().unwrap();
    assert_eq!(events(&mut v), []);
    assert_eq!(v.card().state().commits.len(), commits, "nothing set");
    write_edid(&dir, "HDMI-A-1", b"MONITOR001", (60, 34));
    let retrained = vec![mode(800, 600, 60, true), mode(640, 480, 60, false)];
    v.card().state().connectors.get_mut(&A).unwrap().modes = retrained;
    v.poll().unwrap();
    drop(dir);
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A))]);
    assert_eq!(v.size(DisplayId(A)), Some((800, 600)));
    assert_eq!(serial(&v, A).as_deref(), Some("AAA:0x0001:MONITOR001"));
}

// vtium/vtium#216: a display bound while its EDID could not be read, whose
// EDID can be read later, is bound again once, so the head file's EDID
// rules can match it; the hotplug after that changes nothing.
#[test]
fn a_display_whose_edid_becomes_readable_is_bound_again_once() {
    let dir = sysfs_dir("edid-later");
    let v = one();
    v.card().state().sysfs = Some(dir.to_path_buf());
    let mut v = awake(v);
    assert_eq!(serial(&v, A), None);
    write_edid(&dir, "HDMI-A-1", b"MONITOR001", (60, 34));
    v.poll().unwrap();
    assert_eq!(
        events(&mut v),
        [Event::Removed(DisplayId(A)), Event::Added(DisplayId(A))]
    );
    assert_eq!(serial(&v, A).as_deref(), Some("AAA:0x0001:MONITOR001"));
    flip(&mut v);
    v.events().for_each(drop);
    v.poll().unwrap();
    drop(dir);
    assert_eq!(events(&mut v), []);
}

// vtium/vtium#216: a connector left dark that shows another monitor is
// asked of the dark rule again, as the new monitor: here the rule leaves
// only the first monitor dark, so the second is lit.
#[test]
fn a_dark_connector_showing_another_monitor_is_asked_again() {
    let dir = sysfs_dir("another-dark-monitor");
    let mut v = one_showing(&dir, b"MONITOR001");
    v.set_dark(Box::new(|d: &Identity| {
        d.edid
            .as_ref()
            .is_some_and(|e| e.to_string().ends_with("MONITOR001"))
    }));
    let mut v = awake(v);
    assert_eq!(v.dark().count(), 1);
    assert_eq!(v.displays().count(), 0);
    write_edid(&dir, "HDMI-A-1", b"MONITOR002", (60, 34));
    v.poll().unwrap();
    drop(dir);
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A))]);
    assert_eq!(v.dark().count(), 0);
    assert_eq!(serial(&v, A).as_deref(), Some("AAA:0x0001:MONITOR002"));
}

/// The test-only commits the card has been sent.
fn tests_sent(v: &Drm2d<FakeCard>) -> usize {
    v.card()
        .state()
        .commits
        .iter()
        .filter(|c| c.test_only())
        .count()
}

/// A display at 640x480 whose connector then lists one mode of 800x600
/// alone, which the card refuses twice: the mode chosen, and the default.
fn refused_new_modes(mut v: Drm2d<FakeCard>) -> Drm2d<FakeCard> {
    let swapped = vec![mode(800, 600, 60, true)];
    v.card().state().connectors.get_mut(&A).unwrap().modes = swapped;
    v.card().state().commit_errors.push_back(Errno::INVAL);
    v.card().state().commit_errors.push_back(Errno::INVAL);
    v.poll().unwrap();
    v
}

// vtium/vtium#216: a new list of modes whose mode the card refuses, as
// chosen and as the default, leaves the display running at the mode it is
// set to, which its buffers fit, and holds the new mode back. Nothing is
// retried and nothing reports that the displays did not wake, so a key
// press tries nothing, and a hotplug with the same list tries nothing.
#[test]
fn a_new_mode_that_cannot_be_set_is_held_back() {
    let v = awake(one());
    let before = tests_sent(&v);
    let mut v = refused_new_modes(v);
    assert_eq!(
        tests_sent(&v) - before,
        3,
        "the mode chosen, the default, and the mode set"
    );
    assert_eq!(events(&mut v), []);
    assert!(v.retries.is_none() && !v.wake_failed, "nothing to retry");
    assert_eq!(
        v.size(DisplayId(A)),
        Some((640, 480)),
        "the mode it is set to"
    );
    flip(&mut v);
    assert_eq!(token_size(&mut v, A), (640, 480));
    let tried = tests_sent(&v);
    v.input().unwrap();
    v.poll().unwrap();
    assert_eq!(tests_sent(&v), tried, "a key and a hotplug try nothing");
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)));
}

// vtium/vtium#216: a mode held back gives way to the next list of modes
// the connector gives, and is not tried again at the wake-up after.
#[test]
fn a_held_back_mode_gives_way_to_a_new_list() {
    let mut v = refused_new_modes(awake(one()));
    flip(&mut v);
    v.events().for_each(drop);
    let swapped = vec![mode(1024, 768, 60, true), mode(800, 600, 60, false)];
    v.card().state().connectors.get_mut(&A).unwrap().modes = swapped;
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A))]);
    assert_eq!(v.size(DisplayId(A)), Some((1024, 768)));
    flip(&mut v);
    v.sleep();
    v.wake_up().unwrap();
    assert_eq!(v.size(DisplayId(A)), Some((1024, 768)), "nothing held back");
}

// vtium/vtium#216: a mode held back is tried again as the card wakes.
#[test]
fn a_held_back_mode_is_tried_again_at_a_wake_up() {
    let mut v = refused_new_modes(awake(one()));
    flip(&mut v);
    v.sleep();
    v.events().for_each(drop);
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A)), Event::Awake]);
    assert_eq!(v.size(DisplayId(A)), Some((800, 600)));
    flip(&mut v);
    assert_eq!(token_size(&mut v, A), (800, 600));
}

// vtium/vtium#216: a mode held back is tried again when the set of
// displays changes: here B is plugged in, and in the second part B is
// unplugged.
#[test]
fn a_held_back_mode_is_tried_again_when_the_displays_change() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(800, 600, 60, true)]),
    ]);
    let mut v = refused_new_modes(awake(Drm2d::with(card, ModePolicy::default()).unwrap()));
    flip(&mut v);
    v.events().for_each(drop);
    v.card().state().listed.retain(|&c| c == A);
    v.poll().unwrap();
    assert_eq!(
        events(&mut v),
        [Event::Removed(DisplayId(B)), Event::Redraw(DisplayId(A))]
    );
    assert_eq!(v.size(DisplayId(A)), Some((800, 600)));

    let mut v = refused_new_modes(a_then_b(ModePolicy::default()));
    flip(&mut v);
    v.events().for_each(drop);
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)));
    v.card().state().listed.push(B);
    v.poll().unwrap();
    assert_eq!(
        events(&mut v),
        [Event::Redraw(DisplayId(A)), Event::Added(DisplayId(B))]
    );
    assert_eq!(v.size(DisplayId(A)), Some((800, 600)));
}

/// A legacy card with one display at 640x480, whose connector then lists
/// one mode of 800x600 alone.
fn legacy_with_new_modes() -> Drm2d<FakeCard> {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    card.state().atomic = false;
    let v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    let swapped = vec![mode(800, 600, 60, true)];
    v.card().state().connectors.get_mut(&A).unwrap().modes = swapped;
    v
}

/// Whether display `id` lends a token its renderer can draw into.
fn drawable(v: &mut Drm2d<FakeCard>, id: u32) -> bool {
    let mut token = v.lend(DisplayId(id)).expect("a token");
    let drawn = token.draw(|_| ()).is_some();
    v.give_back(token);
    drawn
}

// vtium/vtium#216: a new mode that fails for a moment, as where one
// buffer cannot be made, leaves the display set at the mode it is set to,
// which its buffers fit, and starts the wake-up retries, whose next try
// sets the new mode.
#[test]
fn a_new_mode_that_fails_for_a_moment_is_tried_again() {
    let mut v = awake(one());
    let swapped = vec![mode(800, 600, 60, true)];
    v.card().state().connectors.get_mut(&A).unwrap().modes = swapped;
    v.card().state().dumb_errors.push_back(Errno::NOMEM);
    v.poll().unwrap();
    assert_eq!(events(&mut v), []);
    assert_eq!(
        v.size(DisplayId(A)),
        Some((640, 480)),
        "the mode it is set to"
    );
    flip(&mut v);
    v.events().for_each(drop);
    assert!(drawable(&mut v, A));
    assert!(v.retries.is_some(), "the retries run");
    v.retry_wake();
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A))]);
    assert_eq!(v.size(DisplayId(A)), Some((800, 600)));
    assert!(v.retries.is_none(), "nothing is left to retry");
    flip(&mut v);
    assert_eq!(token_size(&mut v, A), (800, 600));
}

// vtium/vtium#216: on a legacy card, a new mode whose buffers cannot be
// made, or whose CRTC is busy, leaves the display set at the mode it is
// set to, so the tokens it lends can be drawn into, and starts the wake-up
// retries, whose next try sets it.
#[test]
fn a_legacy_display_whose_new_mode_fails_for_a_moment_tries_it_again() {
    for fail in ["buffers", "crtc"] {
        let mut v = legacy_with_new_modes();
        if fail == "buffers" {
            v.card().state().dumb_errors.push_back(Errno::NOMEM);
        } else {
            v.card().state().set_crtc_errors.push_back(Errno::BUSY);
        }
        v.poll().unwrap();
        assert_eq!(events(&mut v), [], "{fail}");
        assert_eq!(v.size(DisplayId(A)), Some((640, 480)), "{fail}");
        assert_eq!(token_size(&mut v, A), (640, 480), "{fail}");
        assert!(drawable(&mut v, A), "{fail}");
        v.retry_wake();
        assert_eq!(v.size(DisplayId(A)), Some((800, 600)), "{fail}");
        assert_eq!(token_size(&mut v, A), (800, 600), "{fail}");
    }
}

// vtium/vtium#216: on a legacy card, a new mode the card refuses with
// EINVAL is held back as an atomic card's is: the display keeps the mode
// it is set to, nothing is retried, and a hotplug with the same list sets
// nothing.
#[test]
fn a_legacy_display_whose_new_mode_is_refused_holds_it_back() {
    let mut v = legacy_with_new_modes();
    v.card().state().set_crtc_errors.push_back(Errno::INVAL);
    v.poll().unwrap();
    assert_eq!(events(&mut v), []);
    assert!(v.retries.is_none(), "nothing to retry");
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)));
    assert_eq!(token_size(&mut v, A), (640, 480));
    assert!(drawable(&mut v, A));
    let set = v.card().state().set_crtcs.len();
    v.poll().unwrap();
    assert_eq!(v.card().state().set_crtcs.len(), set, "nothing set");
}

/// Lists one mode of 800x600 alone on A's connector, whose buffers the
/// card can never make: every dumb buffer asked for fails with ENOMEM.
fn new_modes_that_never_fit(v: &Drm2d<FakeCard>) {
    let swapped = vec![mode(800, 600, 60, true)];
    v.card().state().connectors.get_mut(&A).unwrap().modes = swapped;
    v.card().state().dumb_errors.extend([Errno::NOMEM; 1000]);
}

/// Runs the wake-up retries until they stop, completing the flips before
/// each, as the card does well within a retry's interval, and returns the
/// events they reported other than flips, and how many ran.
fn run_the_retries(v: &mut Drm2d<FakeCard>) -> (Vec<Event>, usize) {
    let mut seen = Vec::new();
    let mut tries = 0;
    while v.waits().1 {
        assert!(tries < crate::WAKE_RETRIES, "the retries are bounded");
        flip(v);
        v.retry_wake();
        tries += 1;
        seen.extend(
            events(v)
                .into_iter()
                .filter(|e| !matches!(e, Event::Flipped(_))),
        );
    }
    (seen, tries)
}

// vtium/vtium#216: a wake-up whose new mode keeps failing for another
// reason than the card refusing it, as where its buffers can never be
// made, wakes the card at the mode the display is set to, which needs no
// new buffers, and keeps DRM master. The retries try the new mode again
// without letting the card go, and once they run out it is held back: no
// wake-up is reported failed, and a key or a hotplug tries nothing. The
// next wake-up tries it again.
#[test]
fn a_wake_up_whose_new_mode_keeps_failing_wakes_at_the_mode_set() {
    let mut v = awake(one());
    v.sleep();
    flip(&mut v);
    v.events().for_each(drop);
    new_modes_that_never_fit(&v);
    v.wake_up().unwrap();
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A)), Event::Awake]);
    assert!(v.card().state().master, "DRM master is kept");
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)));
    flip(&mut v);
    assert_eq!(token_size(&mut v, A), (640, 480));
    assert!(drawable(&mut v, A));
    assert_eq!(v.waits(), (false, true), "the new mode is tried again");
    logs::capture();
    let (seen, tries) = run_the_retries(&mut v);
    assert_eq!(seen, [], "no wake-up failed, and nothing to redraw");
    assert_eq!(tries, crate::WAKE_RETRIES);
    assert!(
        !logs::at_least(Level::Error)
            .iter()
            .any(|l| l.contains("cannot wake")),
        "nothing logs that the display did not wake"
    );
    assert!(v.card().state().master && v.awake);
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)));
    let tried = tests_sent(&v);
    v.input().unwrap();
    v.poll().unwrap();
    assert_eq!(tests_sent(&v), tried, "a key and a hotplug try nothing");
    assert_eq!(v.waits(), (false, false));
    v.card().state().dumb_errors.clear();
    v.sleep();
    flip(&mut v);
    v.wake_up().unwrap();
    assert_eq!(
        v.size(DisplayId(A)),
        Some((800, 600)),
        "tried at the wake-up"
    );
}

// vtium/vtium#216: on a legacy card, a wake-up whose new mode keeps failing
// for another reason than the card refusing it sets the display at the
// mode it is set to, keeps DRM master, and asks for one redraw; the
// retries ask for none, and once they run out the mode is held back.
#[test]
fn a_legacy_wake_up_whose_new_mode_keeps_failing_wakes_at_the_mode_set() {
    for fail in ["buffers", "crtc"] {
        let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
        card.state().atomic = false;
        let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
        v.sleep();
        v.events().for_each(drop);
        let swapped = vec![mode(800, 600, 60, true)];
        v.card().state().connectors.get_mut(&A).unwrap().modes = swapped;
        if fail == "buffers" {
            v.card().state().dumb_errors.extend([Errno::NOMEM; 1000]);
        }
        // The CRTC refuses every set at the new mode as busy.
        v.card().state().busy_size = (fail == "crtc").then_some((800, 600));
        v.wake_up().unwrap();
        assert_eq!(
            events(&mut v),
            [Event::Redraw(DisplayId(A)), Event::Awake],
            "{fail}"
        );
        assert!(v.card().state().master, "{fail}: DRM master is kept");
        let last = v.card().state().set_crtcs.last().unwrap().3;
        assert_eq!(last.size(), (640, 480), "{fail}: set at the mode set");
        assert_eq!(token_size(&mut v, A), (640, 480), "{fail}");
        let (seen, tries) = run_the_retries(&mut v);
        assert_eq!(seen, [], "{fail}: no redraw, and no wake-up failed");
        assert_eq!(tries, crate::WAKE_RETRIES, "{fail}");
        assert!(v.card().state().master && v.awake, "{fail}");
        let set = v.card().state().set_crtcs.len();
        v.input().unwrap();
        v.poll().unwrap();
        assert_eq!(v.card().state().set_crtcs.len(), set, "{fail}: nothing set");
    }
}

// vtium/vtium#216: on a legacy card, a display whose CRTC cannot be set at
// a wake-up, at its new mode or at the mode it was set to, is not asked to
// redraw, so the retries of the wake-up ask for no redraw either.
#[test]
fn a_legacy_display_not_set_at_a_wake_up_is_not_redrawn() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    card.state().atomic = false;
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    v.sleep();
    v.events().for_each(drop);
    let swapped = vec![mode(800, 600, 60, true)];
    v.card().state().connectors.get_mut(&A).unwrap().modes = swapped;
    v.card().state().set_crtc_errors.extend([Errno::BUSY; 1000]);
    let _ = v.wake_up();
    let (seen, _) = run_the_retries(&mut v);
    let mut all = events(&mut v);
    all.extend(seen);
    assert!(
        !all.contains(&Event::Redraw(DisplayId(A))),
        "no redraw for a display not set: {all:?}"
    );
}

// vtium/vtium#216: on a legacy card, a wake-up that cannot set a display's
// CRTC, at its new mode or at the mode it was set to, or with no new mode
// at the mode it is set to, wakes the card, which keeps DRM master, but the
// display counts as not set: the retries try it again, and once they run
// out they report WakeFailed, so the next key press tries again and sets
// it.
#[test]
fn a_legacy_display_not_set_at_a_wake_up_fails_the_wake_up() {
    for (new, size) in [(true, (800, 600)), (false, (640, 480))] {
        let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
        card.state().atomic = false;
        let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
        v.sleep();
        v.events().for_each(drop);
        if new {
            let swapped = vec![mode(800, 600, 60, true)];
            v.card().state().connectors.get_mut(&A).unwrap().modes = swapped;
        }
        v.card().state().set_crtc_errors.extend([Errno::BUSY; 1000]);
        v.wake_up().unwrap();
        assert_eq!(events(&mut v), [Event::Awake], "new mode: {new}");
        assert!(v.waits().1, "new mode: {new}: the display is tried again");
        let (seen, tries) = run_the_retries(&mut v);
        assert_eq!(seen, [Event::WakeFailed], "new mode: {new}");
        assert_eq!(tries, crate::WAKE_RETRIES, "new mode: {new}");
        assert!(v.wake_failed, "new mode: {new}");
        assert!(
            v.card().state().master && v.awake,
            "new mode: {new}: the card stays awake"
        );
        v.card().state().set_crtc_errors.clear();
        v.input().unwrap();
        assert_eq!(
            events(&mut v),
            [Event::Redraw(DisplayId(A))],
            "new mode: {new}"
        );
        let last = v.card().state().set_crtcs.last().unwrap().3;
        assert_eq!(last.size(), size, "new mode: {new}: the key press sets it");
        assert!(!v.waits().1 && !v.wake_failed, "new mode: {new}");
    }
}

// vtium/vtium#216: a wake-up retried while another process held DRM
// master, which wakes the card at the mode the display is set to because
// its new mode cannot be set, reports the card awake once: the retries
// that go on trying the new mode report nothing.
#[test]
fn a_retried_wake_up_at_the_mode_set_reports_awake_once() {
    let mut v = awake(one());
    v.sleep();
    flip(&mut v);
    v.events().for_each(drop);
    new_modes_that_never_fit(&v);
    v.card().state().master_elsewhere = true;
    assert!(v.wake_up().is_err());
    v.card().state().master_elsewhere = false;
    v.retry_wake();
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A)), Event::Awake]);
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)));
    let (seen, _) = run_the_retries(&mut v);
    assert_eq!(seen, [], "the card is reported awake once");
    assert!(v.card().state().master && v.awake);
}

// vtium/vtium#216: a mode owed after a failure of another kind, which the
// card then refuses when the retries try it again, is not tried again by
// the retries. Where the card refuses its default mode too, it is held
// back; where the card takes the default mode, which is here the mode the
// display is set to, nothing is owed.
#[test]
fn a_mode_owed_that_the_card_refuses_is_not_retried() {
    let mut v = awake(one());
    let swapped = vec![mode(800, 600, 60, true)];
    v.card().state().connectors.get_mut(&A).unwrap().modes = swapped;
    v.card().state().dumb_errors.push_back(Errno::NOMEM);
    v.poll().unwrap();
    flip(&mut v);
    v.card().state().commit_errors.extend([Errno::INVAL; 2]);
    v.retry_wake();
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)), "held back");
    assert!(!v.waits().1, "nothing is retried");
    let tried = tests_sent(&v);
    flip(&mut v);
    v.poll().unwrap();
    assert_eq!(tests_sent(&v), tried, "a hotplug tries nothing");

    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    let policy = ModePolicy {
        use_original: false,
        wanted: Some(Box::new(|_: &str| {
            Some(Wanted {
                width: 800,
                height: 600,
                rate: None,
            })
        })),
    };
    let mut v = awake(Drm2d::with(card, policy).unwrap());
    let swapped = vec![mode(640, 480, 60, true), mode(800, 600, 60, false)];
    v.card().state().connectors.get_mut(&A).unwrap().modes = swapped;
    v.card().state().dumb_errors.push_back(Errno::NOMEM);
    v.poll().unwrap();
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)));
    flip(&mut v);
    v.card().state().commit_errors.push_back(Errno::INVAL);
    v.retry_wake();
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)), "the default mode");
    assert!(!v.waits().1, "nothing is retried");
}

// vtium/vtium#216: a mode owed gives way to the next list of modes the
// connector gives, as a mode held back does: here the new list no longer
// has the mode owed, and the retries set nothing the monitor does not
// list.
#[test]
fn a_mode_owed_gives_way_to_a_new_list() {
    let mut v = awake(one());
    new_modes_that_never_fit(&v);
    v.poll().unwrap();
    flip(&mut v);
    v.card().state().dumb_errors.clear();
    let relisted = vec![mode(640, 480, 60, true), mode(1024, 768, 60, false)];
    v.card().state().connectors.get_mut(&A).unwrap().modes = relisted;
    v.poll().unwrap();
    flip(&mut v);
    v.retry_wake();
    flip(&mut v);
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)));
    assert!(!v.waits().1, "nothing is left to retry");
}

// vtium/vtium#216: a hotplug that finds a new mode which keeps failing for
// another reason than the card refusing it leaves the display running at
// the mode it is set to. The retries try the new mode again without
// drawing the other displays whole at each try, and once they run out the
// mode is held back: no wake-up is reported failed, and a key or a hotplug
// starts nothing.
#[test]
fn a_hotplug_whose_new_mode_keeps_failing_holds_it_back_after_the_retries() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(800, 600, 60, true)]),
    ]);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    for _ in 0..2 {
        fill(&mut v, B, 1, &[DOT]).unwrap();
        flip(&mut v);
    }
    v.events().for_each(drop);
    let aged = age(&mut v, B);
    assert_ne!(aged, 0, "B's buffers hold frames");
    new_modes_that_never_fit(&v);
    v.poll().unwrap();
    assert_eq!(events(&mut v), []);
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)));
    flip(&mut v);
    assert!(drawable(&mut v, A));
    assert!(v.waits().1, "the new mode is tried again");
    v.retry_wake();
    flip(&mut v);
    assert_eq!(age(&mut v, B), aged, "a retry leaves B's buffers known");
    logs::capture();
    let (seen, _) = run_the_retries(&mut v);
    assert_eq!(seen, [], "no wake-up failed");
    assert!(
        !logs::at_least(Level::Error)
            .iter()
            .any(|l| l.contains("cannot wake")),
        "nothing logs that the display did not wake"
    );
    assert!(!v.wake_failed);
    flip(&mut v);
    assert_eq!(age(&mut v, B), aged);
    assert_eq!(v.size(DisplayId(A)), Some((640, 480)));
    let tried = tests_sent(&v);
    v.input().unwrap();
    v.poll().unwrap();
    assert_eq!(tests_sent(&v), tried, "a key and a hotplug try nothing");
    assert_eq!(v.waits(), (false, false), "and start no retries");
}

// vtium/vtium#216: a mode changed in place at the same size, with only a
// new refresh rate, keeps the display's buffers but is told to redraw, so
// its owner reads the new rate, and the display is drawn whole. Here A is
// configured at 640x480 at 30 Hz, and the hotplug that brings B fails its
// test commit, so every display falls back to its default mode and A goes
// to 640x480 at 60 Hz.
#[test]
fn a_refresh_rate_changed_in_place_asks_for_a_redraw() {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true), mode(640, 480, 30, false)]),
        (B, vec![mode(800, 600, 60, true)]),
    ]);
    card.state().listed.retain(|&c| c == A);
    let policy = ModePolicy {
        use_original: false,
        wanted: Some(Box::new(|_: &str| {
            Some(Wanted {
                width: 640,
                height: 480,
                rate: Some(30),
            })
        })),
    };
    let mut v = awake(Drm2d::with(card, policy).unwrap());
    assert_eq!(v.refresh_mhz(DisplayId(A)), Some(30_000));
    let held = fbs(&v, A);
    v.card().state().listed.push(B);
    v.card().state().commit_errors.push_back(Errno::INVAL);
    v.poll().unwrap();
    assert_eq!(
        events(&mut v),
        [Event::Redraw(DisplayId(A)), Event::Added(DisplayId(B))]
    );
    assert_eq!(
        v.refresh_mhz(DisplayId(A)),
        Some(60_000),
        "the default mode"
    );
    assert_eq!(fbs(&v, A), held, "the buffers are kept");
    flip(&mut v);
    assert_eq!(token_size(&mut v, A), (640, 480));
    assert_eq!(age(&mut v, A), 0, "drawn whole");
}

// With one buffer the sleep's clear finds the buffer lent, and a token
// given back unused pays the clear it owes, as a late swap does.
#[test]
fn a_token_given_back_after_the_sleep_clears_its_buffer() {
    let mut v = kept(Buffers::One);
    let mut token = v.lend(DisplayId(A)).unwrap();
    v.sleep();
    token.draw(|c| c.pixels.fill(9)).unwrap();
    let map = Arc::clone(v.outputs[0].buffers[0].memory().unwrap());
    v.give_back(token);
    assert!(lock(&map).iter().all(|&b| b == 0));
}

// A frame kept from a failed swap waits in the back buffer; a token for
// that buffer drawn over it and dropped as too late leaves the buffer
// holding neither frame, so the kept frame goes whole, with no clips.
#[test]
fn a_late_token_over_a_kept_frame_sends_it_whole() {
    let card = FakeCard::new(&[(A, vec![mode(640, 480, 60, true)])]);
    card.state().no_dpms.push(A);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    for _ in 0..2 {
        frame(&mut v, &[DOT]).unwrap();
        flip(&mut v);
    }
    v.card().state().commit_errors.push_back(Errno::INVAL);
    assert!(matches!(frame(&mut v, &[DOT]), Err(SwapError::Failed(_))));
    let mut token = v.lend(DisplayId(A)).unwrap();
    token.draw(|c| c.pixels.fill(7)).unwrap();
    v.set_dpms(DisplayId(A), Dpms::Off).unwrap();
    v.set_dpms(DisplayId(A), Dpms::On).unwrap();
    assert!(matches!(v.swap(token, &[DOT]), Err(SwapError::Dropped)));
    assert_eq!(v.commit(DisplayId(A)).unwrap(), Swapped::Frame);
    let c = v.card().last_commit().unwrap();
    assert_eq!(clips(&c, primary(&v, A)), None, "the whole screen");
}

// A token the owner drops after its display has gone frees the display's
// buffer at the card's next hotplug scan, with no display left to lend.
#[test]
fn a_buffer_retired_for_a_dropped_token_is_freed_at_the_next_scan() {
    let mut v = awake(one());
    let token = v.lend(DisplayId(A)).unwrap();
    v.card().state().connectors.get_mut(&A).unwrap().connected = false;
    v.poll().unwrap();
    assert!(!v.card().state().dumbs.is_empty(), "kept for the token");
    drop(token);
    v.poll().unwrap();
    assert!(v.card().state().dumbs.is_empty());
}

/// A card where A and B drive CRTCs 100 and 101, lit on them, and C
/// drives only 102. While vtium is away, a desktop leaves B's connector on
/// 100 and A's on none, and C is plugged in; the card refuses CRTC
/// `refuse`. The wake-up's outputs, its events, and the connectors whose
/// displays a hotplug moves no lit display for.
fn woken_with_a_crtc_refused(atomic: bool, refuse: u32) -> (Vec<(u32, u32)>, Vec<Event>, Vec<u32>) {
    const C: u32 = 43;
    let card = reaching(&[0b011, 0b011, 0b100], 2);
    {
        let mut s = card.state();
        s.atomic = atomic;
        s.bind(A, 100);
        s.bind(B, 101);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(v.card().state().bound.get(&A), Some(&100));
    assert_eq!(v.card().state().bound.get(&B), Some(&101));
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), B, 100);
    v.card().state().bind(A, 0);
    v.card().state().listed.push(C);
    v.card().state().refused.push(refuse);
    let _ = v.wake_up();
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    let ev = events(&mut v);
    (outs, ev, v.move_refused.clone())
}

// A wake-up whose modeset the card refuses moves back only a display that
// a new display took the CRTC of. Here B's connector is on 100, where A
// was, and A's is on none, so B takes 100 and A 101 without either moving
// for C; the card refuses C's CRTC, 102. C is left off, A and B stay on
// 101 and 100, never two displays on one CRTC, and nothing is recorded as
// refused for C, since no display moved for it.
#[test]
fn a_refused_wake_up_moves_back_only_a_display_moved_for_a_new_one() {
    let (outs, _, refused) = woken_with_a_crtc_refused(true, 102);
    assert_eq!(outs, [(A, 101), (B, 100)]);
    assert_eq!(refused, Vec::<u32>::new());
}

// With the legacy calls, a wake-up that cannot set A on its CRTC leaves
// every other display lit: B is not let go, though no display moved.
#[test]
fn a_legacy_wake_up_that_cannot_set_one_display_keeps_the_others() {
    let (outs, ev, _) = woken_with_a_crtc_refused(false, 101);
    assert!(!ev.contains(&Event::Removed(DisplayId(B))), "{ev:?}");
    assert!(outs.iter().any(|o| o.0 == B), "{outs:?}");
}

// A connector the card refused beside the others stops no later hotplug
// from moving a lit display for another new display. Here A is lit on 100
// and drives 100 and 101, D is lit on 102 and drives 102 and 103, B drives
// only 100, M drives only 102, and the card refuses 101. B's hotplug moves
// A to 101, which the card refuses, so A goes back and B stays off. M's
// hotplug then moves D to 103 and lights M on 102.
#[test]
fn a_refused_connector_leaves_later_hotplugs_free_to_move_for_others() {
    const D: u32 = 43;
    const M: u32 = 44;
    for atomic in [true, false] {
        let card = reaching(&[0b0011, 0b0001, 0b1100, 0b0100], 4);
        {
            let mut s = card.state();
            s.atomic = atomic;
            s.listed.retain(|&c| c == A || c == D);
            s.refused.push(101);
        }
        let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
        assert_eq!(v.card().state().bound.get(&A), Some(&100));
        assert_eq!(v.card().state().bound.get(&D), Some(&102));
        v.card().state().listed.push(B);
        v.poll().unwrap();
        flip(&mut v);
        v.events().for_each(drop);
        assert_eq!(v.move_refused, [B], "atomic {atomic}");
        v.card().state().listed.push(M);
        logs::capture();
        v.poll().unwrap();
        assert_eq!(
            events(&mut v),
            [Event::Added(DisplayId(M))],
            "atomic {atomic}"
        );
        assert_eq!(
            moves(),
            ["display HDMI-A-3 moves from CRTC 102 to CRTC 103"],
            "atomic {atomic}"
        );
    }
}

// Once its connector is unplugged, a refused connector is forgotten: the
// card stops refusing, B is plugged back in, and the hotplug moves A for it
// again and lights both.
#[test]
fn a_refused_connector_unplugged_and_back_moves_a_lit_display_again() {
    let card = reaching(&[0b11, 0b01], 1);
    card.state().refused.push(101);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, A, 0x55);
    v.card().state().listed.push(B);
    v.poll().unwrap();
    flip(&mut v);
    assert_eq!(v.move_refused, [B]);
    v.card().state().listed.retain(|&c| c != B);
    v.poll().unwrap();
    assert_eq!(v.move_refused, Vec::<u32>::new());
    v.events().for_each(drop);
    v.card().state().refused.clear();
    v.card().state().listed.push(B);
    logs::capture();
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(B))]);
    assert_eq!(
        moves(),
        ["display HDMI-A-1 moves from CRTC 100 to CRTC 101"]
    );
}

// A modeset that sets a moved display on its new CRTC makes that CRTC its
// home. Here A moves from 100 to 101 for B, and the modeset takes; B is
// then unplugged, which moves nothing, and C, plugged in on a CRTC the card
// refuses, is left off with A still lit on 101, not sent back to 100.
#[test]
fn a_moved_display_set_on_its_new_crtc_stays_there() {
    const C: u32 = 43;
    let card = reaching(&[0b011, 0b001, 0b100], 1);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, A, 0x55);
    v.card().state().listed.push(B);
    v.poll().unwrap();
    flip(&mut v);
    v.events().for_each(drop);
    v.card().state().listed.retain(|&c| c != B);
    logs::capture();
    v.poll().unwrap();
    assert_eq!(moves(), Vec::<String>::new(), "B's unplug moves nothing");
    v.card().state().refused.push(102);
    v.card().state().listed.push(C);
    v.poll().unwrap();
    assert_eq!(moves(), Vec::<String>::new(), "C's refusal moves nothing");
    let a = drawn(&mut v, A, 0x66);
    assert!(v.card().shows(101, a), "{:?}", v.card().state());
}

// A move whose reason is gone before its modeset is undone without
// blanking the display. A's flip is in flight when B is plugged in, so the
// modeset that moves A to 101 waits; B is unplugged before the flip ends,
// and the next hotplug puts A back on 100. The modeset then sets A on 100,
// and no commit turns 100 off.
#[test]
fn a_move_whose_new_display_leaves_before_its_modeset_is_undone() {
    let card = reaching(&[0b11, 0b01], 1);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, A, 0x55);
    fill(&mut v, A, 0x66, &[rect(0, 0, 640, 480)]).unwrap();
    v.events().for_each(drop);
    let commits = v.card().real_commits().len();
    v.card().state().listed.push(B);
    logs::capture();
    v.poll().unwrap();
    assert_eq!(v.waits(), (true, false), "the modeset waits for A's flip");
    v.card().state().listed.retain(|&c| c != B);
    v.poll().unwrap();
    assert_eq!(
        moves(),
        [
            "display HDMI-A-1 moves from CRTC 100 to CRTC 101",
            "display HDMI-A-1 moves from CRTC 101 to CRTC 100"
        ]
    );
    flip(&mut v);
    let after = v.card().real_commits()[commits..].to_vec();
    assert!(
        after.iter().all(|c| c.get(100, "ACTIVE") != Some(0)),
        "{after:?}"
    );
    let a = drawn(&mut v, A, 0x77);
    assert!(v.card().shows(100, a), "{:?}", v.card().state());
}

// Only the card's refusal is remembered. A modeset that fails for a reason
// that may pass, here ENOMEM, moves the lit display back and leaves the new
// one off, but records nothing: the next hotplug moves A for B again.
#[test]
fn a_modeset_that_fails_for_a_passing_reason_records_no_refusal() {
    let card = reaching(&[0b11, 0b01], 1);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, A, 0x55);
    v.card().state().commit_errors.push_back(Errno::NOMEM);
    v.card().state().listed.push(B);
    v.poll().unwrap();
    flip(&mut v);
    v.events().for_each(drop);
    assert_eq!(v.move_refused, Vec::<u32>::new());
    logs::capture();
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(B))]);
    assert_eq!(
        moves(),
        ["display HDMI-A-1 moves from CRTC 100 to CRTC 101"]
    );
}

// A display that is not lit goes back too, where the card refuses where it
// was put. Here a desktop left A's connector on no CRTC and B's on 101,
// and C, plugged in while away, drives only 100, where A was; A also drives
// 102, which the card refuses. The wake-up puts C on 100 and A on 102; the
// card refuses that, so C is left off and A goes back to 100, and the
// wake-up succeeds with A on 100 and B on 101. No lit display moved for C,
// so nothing is recorded as refused.
#[test]
fn a_refused_wake_up_puts_a_display_that_was_not_lit_back() {
    const C: u32 = 43;
    let card = reaching(&[0b101, 0b010, 0b001], 2);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(v.card().state().bound.get(&A), Some(&100));
    assert_eq!(v.card().state().bound.get(&B), Some(&101));
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), B, 101);
    v.card().state().bind(A, 0);
    v.card().state().listed.push(C);
    v.card().state().refused.push(102);
    v.wake_up().unwrap();
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    assert_eq!(outs, [(A, 100), (B, 101)]);
    assert_eq!(v.waits(), (false, false), "no retry");
    assert_eq!(v.move_refused, Vec::<u32>::new());
}

/// A card with four connectors: A drives CRTCs 100 and 101, B 101 and
/// 103, W 100 and 102, and N only 102. A, B and W are lit on 100, 101 and
/// 102. While vtium is away, a desktop leaves W's connector on 100 and A's
/// and B's on none, and N is plugged in; the card refuses CRTC `refuse`.
/// The wake-up puts W on 100, A on 101, off 100, B on 103, off 101, and N
/// on 102. The wake-up's result, its outputs, the displays it left unset,
/// and the legacy CRTC sets it made, as CRTC and connector.
fn woken_in_a_chain(atomic: bool, refuse: u32) -> Chain {
    const W: u32 = 43;
    const N: u32 = 44;
    let card = reaching(&[0b0011, 0b1010, 0b0101, 0b0100], 3);
    {
        let mut s = card.state();
        s.atomic = atomic;
        s.bind(A, 100);
        s.bind(B, 101);
        s.bind(W, 102);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), W, 100);
    v.card().state().bind(A, 0);
    v.card().state().bind(B, 0);
    v.card().state().listed.push(N);
    v.card().state().refused.push(refuse);
    let before = v.card().state().set_crtcs.len();
    let woke = v.wake_up();
    let outs = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    let sets = v.card().state().set_crtcs[before..]
        .iter()
        .map(|&(crtc, _, conn, _)| (crtc, conn))
        .collect();
    (woke, outs, v.unset.iter().map(|id| id.0).collect(), sets)
}

/// What [`woken_in_a_chain`] returns.
type Chain = (io::Result<()>, Vec<(u32, u32)>, Vec<u32>, Vec<(u32, u32)>);

// A display that cannot go back keeps its CRTC from a display that would
// go back to it. Here the card refuses N's CRTC, 102. The modeset leaves N
// off, and A cannot go back to 100, which W holds, so A stays on 101; B
// then cannot go back to 101 and stays on 103. The wake-up succeeds with A
// on 101, B on 103 and W on 100. With the legacy calls nothing moved for
// N, so nothing goes back, and N, which the card refuses on 102, is left
// off, present but dark, for later scans to place again.
#[test]
fn a_display_that_cannot_go_back_holds_its_crtc_for_the_chain() {
    const W: u32 = 43;
    let (woke, outs, unset, _) = woken_in_a_chain(true, 102);
    assert!(woke.is_ok(), "{woke:?}");
    assert_eq!(outs, [(A, 101), (B, 103), (W, 100)]);
    assert_eq!(unset, Vec::<u32>::new());
    let (woke, outs, unset, _) = woken_in_a_chain(false, 102);
    assert!(woke.is_ok(), "{woke:?}");
    assert_eq!(outs, [(A, 101), (B, 103), (W, 100)]);
    assert_eq!(unset, Vec::<u32>::new());
}

// Where the card refuses B's CRTC, 103, B cannot be lit: it drives only
// 101 and 103, and A cannot leave 101. Still no two displays share a CRTC.
// The atomic modeset leaves N off and sends no display back, as A and B
// cannot go back, and the card refuses that too. vtium cannot tell which
// CRTC the card refused, so it tries the modeset without B, the last of
// the displays that stay on the CRTC they were moved to, and the card
// takes it: the wake-up lights A on 101 and W on 100, leaves B off until
// the next hotplug, and starts no retries. With the legacy calls N lights
// on 102 and B, which the card refuses, is left off. As no display goes
// back, the legacy calls set each display once and do not set them again.
#[test]
fn a_chain_the_card_refuses_never_puts_two_displays_on_one_crtc() {
    const W: u32 = 43;
    const N: u32 = 44;
    let (woke, outs, unset, _) = woken_in_a_chain(true, 103);
    assert!(woke.is_ok(), "{woke:?}");
    assert_eq!(outs, [(A, 101), (W, 100)]);
    assert_eq!(unset, Vec::<u32>::new());
    let (woke, outs, unset, sets) = woken_in_a_chain(false, 103);
    assert!(woke.is_ok(), "{woke:?}");
    assert_eq!(outs, [(A, 101), (W, 100), (N, 102)]);
    assert_eq!(unset, Vec::<u32>::new());
    assert_eq!(sets, [(101, A), (100, W), (102, N)]);
}

// With the legacy calls, only the card's refusal of a moved display is
// recorded. In the card of the test above, A's set on 101 also fails with
// ENOMEM, a reason that may pass. A and C both go back, and B and D are
// both left off, but only D, left off because the card refused C on 103,
// is recorded; the next hotplug moves A for B again.
#[test]
fn a_legacy_move_refused_records_only_the_display_its_refusal_left_off() {
    const C: u32 = 43;
    const D: u32 = 44;
    let card = reaching(&[0b0011, 0b0001, 0b1100, 0b0100], 4);
    {
        let mut s = card.state();
        s.atomic = false;
        s.listed.retain(|&c| c == A || c == C);
        s.refused.push(103);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    v.card().state().listed.insert(1, B);
    v.card().state().listed.push(D);
    v.card().state().set_crtc_errors.push_back(Errno::NOMEM);
    v.poll().unwrap();
    flip(&mut v);
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    assert_eq!(outs, [(A, 100), (C, 102)]);
    assert_eq!(v.move_refused, [D]);
}

/// A wake-up with the legacy calls where a desktop left A and B lit on CRTC
/// 100, both, and C on 101. While vtium is away N, which drives only 101,
/// is plugged in; with `chain`, C drives 100 and 101 and the wake-up moves
/// it off 101 for N, and else N drives 100, and nothing sits between. The
/// card refuses B's new CRTC, and A's set fails with ENOMEM, a reason that
/// may pass. The wake-up's outputs and the connectors recorded as refused.
fn woken_with_a_tie(chain: bool) -> (Vec<(u32, u32)>, Vec<u32>) {
    const C: u32 = 43;
    const N: u32 = 44;
    let card = if chain {
        reaching(&[0b1101, 0b1101, 0b0011, 0b0010], 3)
    } else {
        reaching(&[0b011, 0b101, 0b001], 2)
    };
    {
        let mut s = card.state();
        s.atomic = false;
        s.bind(A, 100);
        s.bind(B, 102);
        if chain {
            s.bind(C, 101);
        }
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), B, 100);
    {
        let mut s = v.card().state();
        s.bind(A, 100);
        if chain {
            s.bind(C, 101);
            s.enabled.insert(101, true);
            s.active.insert(101, true);
            s.listed.push(N);
            s.refused.extend([102, 103]);
        } else {
            s.listed.push(C);
            s.refused.push(102);
        }
        s.set_crtc_errors.push_back(Errno::NOMEM);
    }
    let _ = v.wake_up();
    let outs = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    (outs, v.move_refused.clone())
}

// A display left off because of a failure that may pass is not recorded as
// refused, though another display's refusal comes in the same modeset. In
// the card of `woken_with_a_tie`, A and B both go back to 100, and A wins
// by connector order. Without the chain, C is left off for A's ENOMEM; with
// it, A goes back and C, which sits on the CRTC A goes back to, goes back
// too, and N is left off for A's ENOMEM. B's refusal sends no display back,
// so nothing is recorded either way, and B, which the card refuses, is left
// off, present but dark.
#[test]
fn a_display_left_off_for_a_passing_failure_is_not_recorded_beside_a_refusal() {
    const C: u32 = 43;
    let (outs, refused) = woken_with_a_tie(false);
    assert_eq!(outs, [(A, 100)]);
    assert_eq!(refused, Vec::<u32>::new());
    let (outs, refused) = woken_with_a_tie(true);
    assert_eq!(outs, [(A, 100), (C, 101)]);
    assert_eq!(refused, Vec::<u32>::new());
}

/// A wake-up's result, its outputs as connector and CRTC, the connectors
/// it left unset, those whose displays a hotplug moves no lit display for,
/// the events it sent, and whether it left the retries running.
type Woken = (
    io::Result<()>,
    Vec<(u32, u32)>,
    Vec<u32>,
    Vec<u32>,
    Vec<Event>,
    bool,
);

/// A card where A drives CRTCs 100 and 101, B 100 and 102, and C only
/// 100, with A lit on 100 and B on 102. While vtium is away, a desktop
/// leaves B's connector on 100 and A's on none, and C is plugged in where
/// `c`; the card refuses the CRTCs `refuse`, and where `refuse` is empty,
/// a mode on any CRTC. The wake-up puts A on 101,
/// off 100, as B was lit on 100 as vtium woke; with C, it puts C on 100
/// and B on 102, off 100 too.
fn woken_beside_c(atomic: bool, c: bool, refuse: &[u32]) -> Woken {
    let (woke, mut v) = wake_beside_c(atomic, c, refuse);
    let outs = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    let unset = v.unset.iter().map(|id| id.0).collect();
    let events = events(&mut v);
    let retries = v.waits().1;
    (woke, outs, unset, v.move_refused.clone(), events, retries)
}

/// The wake-up of [`woken_beside_c`], with the card it woke.
fn wake_beside_c(atomic: bool, c: bool, refuse: &[u32]) -> (io::Result<()>, Drm2d<FakeCard>) {
    wake_beside_c_with(atomic, c, refuse, |_| {}, |_| {})
}

/// [`wake_beside_c`], with `setup` run on the card before its first scan
/// and `before` right before the wake-up.
fn wake_beside_c_with(
    atomic: bool,
    c: bool,
    refuse: &[u32],
    setup: impl FnOnce(&FakeCard),
    before: impl FnOnce(&FakeCard),
) -> (io::Result<()>, Drm2d<FakeCard>) {
    const C: u32 = 43;
    let card = reaching(&[0b011, 0b101, 0b001], 2);
    {
        let mut s = card.state();
        s.atomic = atomic;
        s.bind(A, 100);
        s.bind(B, 102);
    }
    setup(&card);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), B, 100);
    v.card().state().bind(A, 0);
    if c {
        v.card().state().listed.push(C);
    }
    v.card().state().refused.extend(refuse);
    if refuse.is_empty() {
        v.card().state().refused_modes.extend([100, 101, 102]);
    }
    before(v.card());
    let woke = v.wake_up();
    (woke, v)
}

// Two displays moved off one CRTC do not both go back to it, and the
// wake-up lights whichever choice of the one that goes back the card takes.
// In the card of `woken_beside_c` with C, the card refuses the placement.
// With atomic commits vtium cannot tell which CRTC the card refused. B,
// which the desktop left lit on 100, goes back first and A stays on 101.
// Where the card refuses 101, it refuses that too, so B loses the tie: A
// goes back to 100 and B stays on 102, which the card takes. Both light,
// C stays off and is not recorded, as A was not lit on 100 when vtium
// woke, and no retry runs, so the refused choice is never tried again.
// Where the card refuses both 101 and 102, neither choice lights, and the
// first lights without A, which stays on the CRTC it was moved to: B
// lights on 100 and A is left off, present but dark. Where the card refuses a mode on every
// CRTC, it refuses every choice and every set without a moved display, so
// nothing lights, C is not recorded, and the retries run. With the legacy
// calls only A's set failed where the card refuses 101, so A goes back to
// 100 and lights, and B stays lit on 102.
#[test]
fn two_displays_moved_off_one_crtc_do_not_both_go_back() {
    const C: u32 = 43;
    let both = [
        Event::Redraw(DisplayId(A)),
        Event::Redraw(DisplayId(B)),
        Event::Awake,
    ];
    let (woke, outs, unset, refused, events, retries) = woken_beside_c(true, true, &[101]);
    assert!(woke.is_ok(), "{woke:?}");
    assert_eq!(outs, [(A, 100), (B, 102)]);
    assert_eq!(unset, Vec::<u32>::new());
    assert_eq!(refused, Vec::<u32>::new());
    assert_eq!(events, both);
    assert!(!retries, "no retry tries the refused choice again");
    let (woke, outs, _, refused, events, retries) = woken_beside_c(true, true, &[101, 102]);
    assert!(woke.is_ok(), "{woke:?}");
    assert_eq!(outs, [(B, 100)]);
    assert_eq!(refused, [C]);
    assert_eq!(
        events,
        [
            Event::Unlit(DisplayId(A)),
            Event::Redraw(DisplayId(B)),
            Event::Awake
        ]
    );
    assert!(!retries);
    let (woke, _, _, refused, _, retries) = woken_beside_c(true, true, &[]);
    assert!(woke.is_err());
    assert_eq!(refused, Vec::<u32>::new(), "nothing lit without C");
    assert!(retries);
    let (woke, outs, unset, refused, _, _) = woken_beside_c(false, true, &[101]);
    assert!(woke.is_ok(), "{woke:?}");
    assert_eq!(outs, [(A, 100), (B, 102)]);
    assert_eq!(unset, Vec::<u32>::new());
    assert_eq!(refused, Vec::<u32>::new());
}

// A wake-up that moved a display to a CRTC the card refuses moves a lit
// display where that lights every display (vtium/vtium#298). In the card
// of `woken_beside_c` without C, the wake-up moves A to 101, as B holds
// 100, and the card refuses 101. Keeping B on 100 cannot light A, but B
// can move to 102, which frees 100 for A: the wake-up lights both there,
// and no display is reported removed. The placement first moves B to 100,
// where its connector is, and A to 101; the moves of the placement that
// lights are then logged once.
#[test]
fn a_wake_up_moves_a_lit_display_where_that_lights_every_display() {
    logs::capture();
    let (woke, outs, _, refused, events, retries) = woken_beside_c(true, false, &[101]);
    assert!(woke.is_ok(), "{woke:?}");
    assert_eq!(outs, [(A, 100), (B, 102)]);
    assert_eq!(refused, Vec::<u32>::new());
    assert_eq!(
        events,
        [
            Event::Redraw(DisplayId(A)),
            Event::Redraw(DisplayId(B)),
            Event::Awake
        ]
    );
    assert!(!retries);
    assert_eq!(
        moves(),
        [
            "display HDMI-A-1 moves from CRTC 100 to CRTC 101",
            "display HDMI-A-2 moves from CRTC 102 to CRTC 100",
            "display HDMI-A-1 moves from CRTC 101 to CRTC 100",
            "display HDMI-A-2 moves from CRTC 100 to CRTC 102"
        ]
    );
}

// A display plugged in that can light only where a lit display moves off
// a CRTC the card does not refuse lights at the hotplug (vtium/vtium#298).
// B is lit on 100 and drives 100 and 102; A, plugged in, drives 100 and
// 101, and the card refuses 101. The placement puts A on 101, which leaves
// B where it is, and the card refuses it; B then moves to 102 and A takes
// 100, and both light at that hotplug, B showing the frame it showed
// before. The card has a third connector, not listed, whose CRTC 102 is
// the one B moves to.
#[test]
fn a_hotplug_moves_a_lit_display_where_the_card_refuses_the_free_crtc() {
    let card = reaching(&[0b011, 0b101, 0b100], 2);
    {
        let mut s = card.state();
        s.listed.retain(|&c| c == B);
        s.bind(B, 100);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    let shown = drawn(&mut v, B, 0x55);
    assert_eq!(v.card().state().bound.get(&B), Some(&100));
    {
        let mut s = v.card().state();
        s.listed.insert(0, A);
        s.refused.push(101);
    }
    v.poll().unwrap();
    flip(&mut v);
    assert_eq!(
        events(&mut v),
        [
            Event::Added(DisplayId(A)),
            Event::Flipped(DisplayId(A)),
            Event::Flipped(DisplayId(B))
        ]
    );
    assert!(v.card().shows(102, shown), "{:?}", v.card().state());
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    assert_eq!(outs, [(A, 100), (B, 102)]);
    assert_eq!(v.move_refused, Vec::<u32>::new());
    let s = v.card().state();
    assert_eq!(
        [A, B].map(|c| s.bound.get(&c).copied()),
        [Some(100), Some(102)]
    );
}

// Where the card refuses every placement of the displays, the search for
// one that lights them all ends there: the lit displays stay where they
// were, the new display stays off, and since the card refused it on
// another CRTC too, it is recorded, so a later hotplug searches no more
// for it. A is lit on 100 and drives 100 and 101; B, plugged in, drives
// 101 and 102, and the card refuses both. B's hotplug puts it on 102,
// and the search tries B on 101 with A on 100, then with A moved, and
// every placement is refused. The next hotplug commits no test for B.
#[test]
fn a_display_no_placement_lights_is_recorded_and_searched_for_no_more() {
    let card = reaching(&[0b011, 0b110, 0b100], 2);
    {
        let mut s = card.state();
        s.listed.retain(|&c| c == A);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, A, 0x55);
    {
        let mut s = v.card().state();
        s.listed.push(B);
        s.refused.extend([101, 102]);
    }
    v.poll().unwrap();
    flip(&mut v);
    v.events().for_each(drop);
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    assert_eq!(outs, [(A, 100)]);
    assert_eq!(v.move_refused, [B]);
    let tests = |v: &Drm2d<FakeCard>| {
        v.card()
            .state()
            .commits
            .iter()
            .filter(|c| c.test_only())
            .count()
    };
    let before = tests(&v);
    v.poll().unwrap();
    assert_eq!(
        tests(&v),
        before + 3,
        "the placement, again at the default modes, and the set without B"
    );
    assert_eq!(v.move_refused, [B]);
}

// With the legacy calls, a wake-up that moved a display to a CRTC the card
// refuses moves a lit display where that lights every display, as the
// atomic search does (vtium/vtium#298). In the card of `woken_beside_c`
// without C, the wake-up puts A on 101, as B holds 100, and the card
// refuses 101. B moves to 102 alone first, then A takes 100, and both
// light: no display is left unset, and no retry runs.
#[test]
fn a_legacy_wake_up_moves_a_lit_display_where_that_lights_every_display() {
    let (woke, outs, unset, refused, events, retries) = woken_beside_c(false, false, &[101]);
    assert!(woke.is_ok(), "{woke:?}");
    assert_eq!(outs, [(A, 100), (B, 102)]);
    assert_eq!(unset, Vec::<u32>::new());
    assert_eq!(refused, Vec::<u32>::new());
    assert_eq!(
        events,
        [
            Event::Redraw(DisplayId(A)),
            Event::Redraw(DisplayId(B)),
            Event::Awake
        ]
    );
    assert!(!retries);
}

// With the legacy calls, a display plugged in that can light only where a
// lit display moves off a CRTC the card does not refuse lights at the
// hotplug, as in the atomic test above (vtium/vtium#298). B is lit on 100
// and drives 100 and 102; A, plugged in, drives 100 and 101, and the card
// refuses 101. B moves to 102 and shows the frame it showed before, and A
// lights on 100.
#[test]
fn a_legacy_hotplug_moves_a_lit_display_where_the_card_refuses_the_free_crtc() {
    let card = reaching(&[0b011, 0b101, 0b100], 2);
    {
        let mut s = card.state();
        s.atomic = false;
        s.listed.retain(|&c| c == B);
        s.bind(B, 100);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    let shown = drawn(&mut v, B, 0x55);
    {
        let mut s = v.card().state();
        s.listed.insert(0, A);
        s.refused.push(101);
    }
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A))]);
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    assert_eq!(outs, [(A, 100), (B, 102)]);
    assert_eq!(v.unset, Vec::<DisplayId>::new());
    let s = v.card().state();
    assert_eq!(
        [A, B].map(|c| s.bound.get(&c).copied()),
        [Some(100), Some(102)]
    );
    let b = s.set_crtcs.iter().rev().find(|set| set.2 == B).unwrap();
    assert_eq!((b.0, b.1), (102, shown), "B shows its frame on 102");
}

// With the legacy calls there is no test-only commit, so the search moves
// a lit display only by setting it alone on its new CRTC, and a lit display
// it moves stays lit. B is lit on 100 and drives 100, 102 and 103; A,
// plugged in, drives 100 and 101; the card refuses 101, and A on 100. The
// placements that keep A on 101 are skipped, as the card refused A there.
// B moves to 102 and lights there, and the card refuses A on 100. The next
// placement, B on 103 and A on 100, would set A where the card refused it,
// and is skipped. So B blanks once, never ends dark, and stays lit on 102
// with its frame. A is left off and recorded, so the next hotplug does not
// search for it and does not move B.
#[test]
fn the_legacy_search_moves_a_lit_display_once_and_never_leaves_it_dark() {
    let card = reaching(&[0b0011, 0b1101, 0b0100, 0b1000], 2);
    {
        let mut s = card.state();
        s.atomic = false;
        s.listed.retain(|&c| c == B);
        s.bind(B, 100);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    let shown = drawn(&mut v, B, 0x55);
    let before = v.card().state().set_crtcs.len();
    {
        let mut s = v.card().state();
        s.listed.insert(0, A);
        s.refused.push(101);
        s.refused_on.push((A, 100));
    }
    v.poll().unwrap();
    let sets = |v: &Drm2d<FakeCard>, conn: u32, from: usize| -> Vec<u32> {
        v.card().state().set_crtcs[from..]
            .iter()
            .filter(|set| set.2 == conn)
            .map(|set| set.0)
            .collect()
    };
    assert_eq!(sets(&v, B, before), [100, 102], "B moves once");
    let ev = events(&mut v);
    assert!(!ev.contains(&Event::Removed(DisplayId(B))), "{ev:?}");
    let s = v.card().state();
    assert_eq!(s.bound.get(&B), Some(&102), "B stays lit on 102");
    assert!(s.active.get(&102).copied().unwrap_or(false));
    let b = s.set_crtcs.iter().rev().find(|set| set.2 == B).unwrap();
    assert_eq!(b.1, shown, "B shows its frame");
    drop(s);
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    assert_eq!(outs, [(B, 102)]);
    assert_eq!(v.unset, Vec::<DisplayId>::new());
    assert_eq!(v.move_refused, [A]);
    let again = v.card().state().set_crtcs.len();
    v.poll().unwrap();
    assert!(
        sets(&v, B, again).iter().all(|&c| c == 102),
        "B does not move again: {:?}",
        sets(&v, B, again)
    );
}

// The legacy search moves a lit display at most once, though a second move
// would light more. B is lit on 100 and drives 100, 103 and 104; A, plugged
// in, drives 100 and 101; C, plugged in, drives 102, 103 and 105. The card
// refuses A on 101, C on 102 and C on 105. A can light only on 100, so each
// placement moves B. The first moves B to 103, which lights, and A to 100,
// which lights, and the card refuses C on 105. The next would move B again,
// to 104, and light C on 103, but B has moved once in this search, so it is
// skipped, as is the last. B ends lit on 103 after one move, A lights, and
// C is left off and recorded.
#[test]
fn the_legacy_search_moves_a_lit_display_at_most_once() {
    const C: u32 = 43;
    let card = reaching(&[0b00_0011, 0b01_1001, 0b10_1100, 0, 0, 0], 3);
    {
        let mut s = card.state();
        s.atomic = false;
        s.listed.retain(|&c| c == B);
        s.bind(B, 100);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, B, 0x55);
    let before = v.card().state().set_crtcs.len();
    {
        let mut s = v.card().state();
        s.listed.insert(0, A);
        s.listed.push(C);
        s.refused_on.extend([(A, 101), (C, 102), (C, 105)]);
    }
    v.poll().unwrap();
    let sets: Vec<(u32, u32)> = v.card().state().set_crtcs[before..]
        .iter()
        .map(|set| (set.2, set.0))
        .collect();
    assert_eq!(
        sets,
        [(B, 100), (B, 103), (A, 100)],
        "B moves once, and no set of C is taken"
    );
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    assert_eq!(outs, [(A, 100), (B, 103)]);
    assert_eq!(v.move_refused, [C]);
    assert_eq!(events(&mut v), [Event::Added(DisplayId(A))]);
}

// A display left off while its monitor is still plugged in stays present
// but dark (ADR-1401 D8, vtium/vtium#298). In the card of `woken_beside_c`
// without C, the card refuses 101 and 102, so no placement lights A beside
// B: the wake-up lights B on 100 and leaves A off. The owner hears A unlit,
// not removed. A keeps its name, is not listed among the displays online,
// lends no buffer, and a frame on B commits nothing for it. Once the card
// takes 101, the next hotplug lights A there, and the owner is told to
// draw A whole, not that it was added.
#[test]
fn a_display_left_off_stays_present_until_a_placement_lights_it() {
    let (woke, mut v) = wake_beside_c(true, false, &[101, 102]);
    assert!(woke.is_ok(), "{woke:?}");
    assert_eq!(
        events(&mut v),
        [
            Event::Unlit(DisplayId(A)),
            Event::Redraw(DisplayId(B)),
            Event::Awake
        ]
    );
    assert_eq!(v.displays().collect::<Vec<_>>(), [DisplayId(B)]);
    assert_eq!(v.name(DisplayId(A)), Some("HDMI-A-1"));
    assert!(v.size(DisplayId(A)).is_none());
    assert!(v.lend(DisplayId(A)).is_none());
    let from = v.card().state().commits.len();
    drawn(&mut v, B, 0x55);
    let s = v.card().state();
    assert!(
        s.commits[from..]
            .iter()
            .all(|c| c.props.iter().all(|(o, _, _)| *o != A)),
        "no commit sets A"
    );
    drop(s);
    v.card().state().refused.clear();
    v.poll().unwrap();
    flip(&mut v);
    let ev = events(&mut v);
    assert!(ev.contains(&Event::Redraw(DisplayId(A))), "{ev:?}");
    assert!(!ev.contains(&Event::Added(DisplayId(A))), "{ev:?}");
    assert!(!ev.contains(&Event::Removed(DisplayId(A))), "{ev:?}");
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    assert_eq!(outs, [(A, 101), (B, 100)]);
    assert_eq!(
        v.displays().collect::<Vec<_>>(),
        [DisplayId(A), DisplayId(B)]
    );
    assert!(v.lend(DisplayId(A)).is_some());
}

// A display left off is reported removed once its monitor is unplugged,
// and a later hotplug that finds it searches for it no more. Here, after
// the wake-up of the test above leaves A off, A's monitor is unplugged: the
// owner hears A removed, and its name is gone. Plugged back in, A is a new
// display, which the owner hears added once it lights.
#[test]
fn a_display_left_off_is_removed_once_its_monitor_is_unplugged() {
    let (woke, mut v) = wake_beside_c(true, false, &[101, 102]);
    assert!(woke.is_ok(), "{woke:?}");
    v.events().for_each(drop);
    v.card().state().connectors.get_mut(&A).unwrap().connected = false;
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Removed(DisplayId(A))]);
    assert_eq!(v.name(DisplayId(A)), None);
    v.card().state().refused.clear();
    v.card().state().connectors.get_mut(&A).unwrap().connected = true;
    v.poll().unwrap();
    flip(&mut v);
    let ev = events(&mut v);
    assert!(ev.contains(&Event::Added(DisplayId(A))), "{ev:?}");
    assert!(!ev.contains(&Event::Redraw(DisplayId(A))), "{ev:?}");
}

// A display left off is reported removed, and its record goes, at each of
// D8's exits besides its monitor being unplugged (the test above). In the
// card of `woken_beside_c` without C, the card refuses 101 and 102, so the
// wake-up leaves A off; A's connector reads monitor MONITOR001 through the
// stand-in sysfs. The same monitor at a hotplug keeps A's record. Another
// monitor on the connector, the dark rule taking the connector, and the
// card going away each report A removed once, and A's name is gone.
#[test]
fn a_display_left_off_is_removed_at_each_exit_of_d8() {
    let left_off = |exit: &str| {
        let dir = sysfs_dir(&format!("left-off-{exit}"));
        write_edid(&dir, "HDMI-A-1", b"MONITOR001", (60, 34));
        let sysfs = dir.to_path_buf();
        let (woke, mut v) = wake_beside_c_with(
            true,
            false,
            &[101, 102],
            |card| card.state().sysfs = Some(sysfs),
            |_| {},
        );
        assert!(woke.is_ok(), "{exit}: {woke:?}");
        assert!(
            events(&mut v).contains(&Event::Unlit(DisplayId(A))),
            "{exit}"
        );
        flip(&mut v);
        v.events().for_each(drop);
        (dir, v)
    };
    let (dir, mut v) = left_off("same");
    v.poll().unwrap();
    drop(dir);
    assert_eq!(events(&mut v), [], "the same monitor keeps the record");
    assert_eq!(v.name(DisplayId(A)), Some("HDMI-A-1"));
    let (dir, mut v) = left_off("another");
    write_edid(&dir, "HDMI-A-1", b"MONITOR002", (30, 17));
    v.poll().unwrap();
    drop(dir);
    assert_eq!(
        events(&mut v),
        [Event::Removed(DisplayId(A))],
        "another monitor"
    );
    let (dir, mut v) = left_off("dark");
    drop(dir);
    v.set_dark(Box::new(|identity| identity.connector == "HDMI-A-1"));
    v.poll().unwrap();
    assert_eq!(
        events(&mut v),
        [Event::Removed(DisplayId(A))],
        "the dark rule"
    );
    assert_eq!(
        v.dark().map(|i| i.connector.clone()).collect::<Vec<_>>(),
        ["HDMI-A-1"]
    );
    assert_eq!(v.name(DisplayId(A)), None);
    let (dir, mut v) = left_off("gone");
    drop(dir);
    v.card().state().kernel_removed = true;
    let _ = v.poll();
    assert!(v.gone());
    assert_eq!(
        events(&mut v),
        [Event::Removed(DisplayId(B)), Event::Removed(DisplayId(A))],
        "the card going away"
    );
    assert_eq!(v.name(DisplayId(A)), None);
}

// A card the kernel removes during a wake-up that leaves a display off
// gives each display one event, Removed, and no display is reported unlit
// on the removed card. The wake-up is the one of the test above, with the
// atomic commits and with the legacy calls, whose search sets displays one
// at a time. The removal comes after each number of ioctls in turn, until
// the wake-up ends before it.
#[test]
fn a_card_removed_during_a_wake_up_reports_each_display_removed_once() {
    for atomic in [true, false] {
        let mut removals = 0;
        for after in 0.. {
            let (_, mut v) = wake_beside_c_with(
                atomic,
                false,
                &[101, 102],
                |_| {},
                |card| card.state().remove_after = Some(after),
            );
            if !v.card().state().kernel_removed {
                break;
            }
            removals += 1;
            let why = format!("atomic {atomic}, removed after {after} ioctls");
            let mut got: Vec<Event> = events(&mut v)
                .into_iter()
                .filter(|e| !matches!(e, Event::Awake | Event::Redraw(_)))
                .collect();
            got.sort_by_key(|e| match e {
                Event::Removed(id) | Event::Unlit(id) => id.0,
                _ => 0,
            });
            assert_eq!(
                got,
                [Event::Removed(DisplayId(A)), Event::Removed(DisplayId(B))],
                "{why}"
            );
        }
        assert!(removals > 2, "atomic {atomic}: {removals} removals");
    }
}

// With the legacy calls, a display that no placement lights is left off,
// present but dark, as with atomic commits (ADR-1401 D8, vtium/vtium#298).
// In the card of `woken_beside_c` without C, the card refuses 101, and A on
// 100. The search moves B to 102, where it lights, and the card refuses A
// on 100, so the wake-up leaves A off: the owner hears A unlit and B
// redrawn. Once the card takes A on 100, the next hotplug lights A there,
// and the owner is told to draw A whole.
#[test]
fn a_legacy_display_no_placement_lights_is_unlit_until_one_does() {
    let (woke, mut v) = wake_beside_c_with(
        false,
        false,
        &[101],
        |_| {},
        |card| card.state().refused_on.push((A, 100)),
    );
    assert!(woke.is_ok(), "{woke:?}");
    assert_eq!(
        events(&mut v),
        [
            Event::Unlit(DisplayId(A)),
            Event::Redraw(DisplayId(B)),
            Event::Awake
        ]
    );
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    assert_eq!(outs, [(B, 102)]);
    assert_eq!(v.unset, Vec::<DisplayId>::new());
    assert_eq!(v.name(DisplayId(A)), Some("HDMI-A-1"));
    assert!(!v.waits().1, "no retry sets A again");
    v.card().state().refused_on.clear();
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Redraw(DisplayId(A))]);
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    assert_eq!(outs, [(A, 100), (B, 102)]);
}

// A new display the card refused beside the others, placed after them,
// takes the first free CRTC it can drive where the CRTC it wants is taken
// or it wants none. Here A is lit on 100 and drives 100 and 101, C is lit
// on 102 and drives only 102, B drives 100 and 102, and the card refuses
// 101. B's hotplug moves A to 101, which the card refuses, so A goes back
// and B is recorded as refused. C is then unplugged, and the same scan
// lights B on 102, with nothing moved.
#[test]
fn a_refused_display_takes_the_first_free_crtc_it_can_drive() {
    const C: u32 = 43;
    for atomic in [true, false] {
        let card = reaching(&[0b011, 0b101, 0b100], 3);
        {
            let mut s = card.state();
            s.atomic = atomic;
            s.listed.retain(|&c| c != B);
            s.refused.push(101);
        }
        let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
        assert_eq!(v.card().state().bound.get(&A), Some(&100));
        assert_eq!(v.card().state().bound.get(&C), Some(&102));
        v.card().state().listed.push(B);
        v.poll().unwrap();
        flip(&mut v);
        v.events().for_each(drop);
        assert_eq!(v.move_refused, [B], "atomic {atomic}");
        v.card().state().listed.retain(|&c| c != C);
        logs::capture();
        v.poll().unwrap();
        assert_eq!(
            events(&mut v),
            [Event::Removed(DisplayId(C)), Event::Added(DisplayId(B))],
            "atomic {atomic}"
        );
        assert_eq!(moves(), Vec::<String>::new(), "atomic {atomic}");
        let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
        assert_eq!(outs, [(A, 100), (B, 102)], "atomic {atomic}");
    }
}

// With the legacy calls, only the card's refusal of a moved display is
// remembered. A's CRTC set on 101 fails with ENOMEM, a reason that may
// pass, so A goes back to 100 and B is left off, but nothing is recorded:
// the next hotplug moves A for B again.
#[test]
fn a_legacy_set_that_fails_for_a_passing_reason_records_no_refusal() {
    let card = reaching(&[0b11, 0b01], 1);
    card.state().atomic = false;
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, A, 0x55);
    v.card().state().set_crtc_errors.push_back(Errno::NOMEM);
    v.card().state().listed.push(B);
    logs::capture();
    v.poll().unwrap();
    assert_eq!(
        moves(),
        [
            "display HDMI-A-1 moves from CRTC 100 to CRTC 101",
            "display HDMI-A-1 moves from CRTC 101 to CRTC 100"
        ]
    );
    flip(&mut v);
    v.events().for_each(drop);
    assert_eq!(v.move_refused, Vec::<u32>::new());
    logs::capture();
    v.poll().unwrap();
    assert_eq!(events(&mut v), [Event::Added(DisplayId(B))]);
    assert_eq!(
        moves(),
        ["display HDMI-A-1 moves from CRTC 100 to CRTC 101"]
    );
}

// With the legacy calls, a move the card refuses sends back only the
// displays it needs. Here A is lit on CRTC 100 and drives 100 and 101, C is
// lit on 102 and drives 102 and 103, B drives only 100, D drives only 102,
// and the card refuses 103. B and D, plugged in together, move A to 101 and
// C to 103. The card sets A on 101 and refuses C on 103, so C goes back to
// 102 and D, which sat there, stays off and is recorded as refused. A stays
// lit on 101 beside B on 100, and B is not recorded.
#[test]
fn a_legacy_move_the_card_refuses_sends_back_only_that_display() {
    const C: u32 = 43;
    const D: u32 = 44;
    let card = reaching(&[0b0011, 0b0001, 0b1100, 0b0100], 4);
    {
        let mut s = card.state();
        s.atomic = false;
        s.listed.retain(|&c| c == A || c == C);
        s.refused.push(103);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    assert_eq!(v.card().state().bound.get(&A), Some(&100));
    assert_eq!(v.card().state().bound.get(&C), Some(&102));
    v.card().state().listed.insert(1, B);
    v.card().state().listed.push(D);
    logs::capture();
    v.poll().unwrap();
    flip(&mut v);
    assert_eq!(events(&mut v), [Event::Added(DisplayId(B))]);
    assert_eq!(
        moves(),
        [
            "display HDMI-A-1 moves from CRTC 100 to CRTC 101",
            "display HDMI-A-3 moves from CRTC 102 to CRTC 103",
            "display HDMI-A-3 moves from CRTC 103 to CRTC 102"
        ]
    );
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    assert_eq!(outs, [(A, 101), (B, 100), (C, 102)]);
    assert_eq!(v.unset, Vec::<DisplayId>::new());
    assert_eq!(v.move_refused, [D]);
    let s = v.card().state();
    assert_eq!(
        [A, B, C].map(|c| s.bound.get(&c).copied()),
        [Some(101), Some(100), Some(102)]
    );
}

// Of two displays moved off one CRTC, the one lit there goes back. In the
// card above the card refuses 102, so it refuses B on 102. B, which the
// desktop left lit on 100, goes back to 100, and A stays on 101; C stays
// off and is recorded as refused. The wake-up succeeds with A and B lit.
// With the legacy calls, the card refuses both 101 and 102: A and B both
// failed, B goes back to 100, and A, which the card refuses on 101, is left
// off, present but dark.
#[test]
fn of_two_displays_moved_off_one_crtc_the_lit_one_goes_back() {
    const C: u32 = 43;
    let (woke, outs, unset, refused, _, retries) = woken_beside_c(true, true, &[102]);
    assert!(woke.is_ok(), "{woke:?}");
    assert_eq!(outs, [(A, 101), (B, 100)]);
    assert_eq!(unset, Vec::<u32>::new());
    assert_eq!(refused, [C]);
    assert!(!retries);
    let (woke, outs, unset, refused, events, _) = woken_beside_c(false, true, &[101, 102]);
    assert!(woke.is_ok(), "{woke:?}");
    assert_eq!(outs, [(B, 100)]);
    assert_eq!(unset, Vec::<u32>::new());
    assert_eq!(refused, [C]);
    assert!(events.contains(&Event::Unlit(DisplayId(A))), "{events:?}");
}

// A move undone before its modeset goes back even where vtium cannot read
// the display's encoders, since the CRTC a display was moved off stays one
// it can take. As in the test above, A's flip is in flight when B is
// plugged in, so A's move to 101 waits. Then every encoder read fails and
// B is unplugged: the next hotplug puts A back on 100, which shows A's
// next frame.
#[test]
fn a_move_undone_while_the_encoders_cannot_be_read_puts_the_display_back() {
    let card = reaching(&[0b11, 0b01], 1);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, A, 0x55);
    fill(&mut v, A, 0x66, &[rect(0, 0, 640, 480)]).unwrap();
    v.events().for_each(drop);
    v.card().state().listed.push(B);
    logs::capture();
    v.poll().unwrap();
    assert_eq!(v.waits(), (true, false), "the modeset waits for A's flip");
    v.card().state().failing.push("encoder");
    v.card().state().listed.retain(|&c| c != B);
    v.poll().unwrap();
    assert_eq!(
        moves(),
        [
            "display HDMI-A-1 moves from CRTC 100 to CRTC 101",
            "display HDMI-A-1 moves from CRTC 101 to CRTC 100"
        ]
    );
    flip(&mut v);
    let a = drawn(&mut v, A, 0x77);
    assert!(v.card().shows(100, a), "{:?}", v.card().state());
}

// With the legacy calls, a display the card refused and left off does not
// keep a lit display from going back. Here A drives CRTCs 100 to 102, N
// drives 102 and 103, and M only 102. A is lit on 100, and the card refuses
// N on 102 and, in the search, on 103, so N is left off and recorded. While
// vtium is away, a desktop leaves A's connector on 102, M is plugged in,
// and the card refuses 100 and 101 instead. The wake-up puts M on 102 and A
// on 100, and the card refuses A on 100. A, lit on 102 as vtium woke, goes
// back there and lights, M stays off and is recorded as refused, and N
// lights on 103.
#[test]
fn a_legacy_display_left_off_does_not_strand_a_lit_display() {
    const N: u32 = 42;
    const M: u32 = 43;
    let card = reaching(&[0b0111, 0b1100, 0b0100, 0b1000], 2);
    {
        let mut s = card.state();
        s.atomic = false;
        s.bind(A, 100);
        s.bind(N, 102);
        s.refused.extend([102, 103]);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    assert_eq!(outs, [(A, 100)], "N is left off");
    assert_eq!(v.move_refused, [N]);
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), A, 102);
    {
        let mut s = v.card().state();
        s.bind(N, 0);
        s.listed.push(M);
        s.refused.clear();
        s.refused.extend([100, 101]);
    }
    v.wake_up().unwrap();
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    assert_eq!(outs, [(A, 102), (N, 103)]);
    assert_eq!(v.unset, Vec::<DisplayId>::new());
    assert_eq!(v.move_refused, [M]);
    let s = v.card().state();
    assert_eq!(s.bound.get(&A), Some(&102), "{s:?}");
    assert_eq!(s.bound.get(&N), Some(&103), "{s:?}");
    assert_eq!(s.bound.get(&M), None, "{s:?}");
}

// The displays that go back never end two on one CRTC, and none that could
// go back is left where it was placed. Across placements chosen by a fixed
// sequence of numbers, five displays sit on CRTCs 100 to 105, one each;
// each was moved off another CRTC or not, was lit there or not, and is new
// to the modeset or not. A placement the matching makes never has displays
// online moved in a cycle, each off the CRTC the next sits on, so the
// placements with one are skipped. For each placement, the displays going
// back are found as an atomic commit's failure finds them, with every moved
// display free to go back, and as the legacy calls' failure finds them,
// from the moved displays whose own set failed. Each result is checked
// against every set of displays that could go back, found by trying them
// all:
// - only a moved display online goes back, and the displays online end on
//   CRTCs of their own;
// - after the legacy calls' failure, the displays going back are exactly
//   those reached from the failed ones, each next one sitting on the CRTC
//   a display reached goes back to;
// - no such set that holds the result sends back as well a display that
//   wanted to go back and stays;
// - where an unlit display goes back to a CRTC, no lit display that wanted
//   it stays.
#[test]
fn going_back_never_puts_two_displays_on_one_crtc() {
    const N: usize = 5;
    let mut v = awake(Drm2d::with(reaching(&[0b11111; N], N), ModePolicy::default()).unwrap());
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = |m: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % m as u64).unwrap()
    };
    let (mut cases, mut ties, mut stayed) = (0, 0, 0);
    while cases < 40_000 {
        let mut pool: Vec<u32> = (100..106).collect();
        for o in &mut v.outputs {
            o.crtc = pool.remove(next(pool.len()));
            o.moved_from = (next(10) < 7).then(|| {
                let mut crtc = 100 + u32::try_from(next(6)).unwrap();
                if crtc == o.crtc {
                    crtc = 100 + (crtc - 99) % 6;
                }
                Moved {
                    crtc,
                    pipe: 0,
                    lit: next(2) == 0,
                }
            });
            o.online = next(4) != 0;
        }
        let outs: Vec<(DisplayId, u32, Option<Moved>, bool)> = v
            .outputs
            .iter()
            .map(|o| (o.id, o.crtc, o.moved_from, o.online))
            .collect();
        let bit = |i: usize| 1u32 << i;
        let target = |i: usize| outs[i].2.unwrap().crtc;
        // The moved displays online, which alone can go back.
        let moved: Vec<usize> = (0..N)
            .filter(|&i| outs[i].3 && outs[i].2.is_some())
            .collect();
        let sitter = |crtc: u32| (0..N).find(|&j| outs[j].3 && outs[j].1 == crtc);
        let cyclic = moved.iter().any(|&i| {
            let mut at = i;
            for _ in 0..N {
                match sitter(target(at)) {
                    Some(j) if j == i => return true,
                    Some(j) if moved.contains(&j) => at = j,
                    _ => return false,
                }
            }
            false
        });
        if cyclic {
            continue;
        }
        if moved
            .iter()
            .any(|&i| moved.iter().any(|&j| j != i && target(j) == target(i)))
        {
            ties += 1;
        }
        let fresh: Vec<DisplayId> = (0..N).filter(|&i| !outs[i].3).map(|i| outs[i].0).collect();
        let failed: Vec<usize> = moved.iter().copied().filter(|_| next(2) == 0).collect();
        let failed_ids: Vec<DisplayId> = failed.iter().map(|&i| outs[i].0).collect();
        for legacy in [false, true] {
            cases += 1;
            let result = v.going_back(&fresh, legacy.then_some(&failed_ids[..]), &[]);
            let got: u32 = (0..N)
                .filter(|&i| result.contains(&outs[i].0))
                .map(bit)
                .sum();
            let valid = |g: u32| {
                if (0..N).any(|i| g & bit(i) != 0 && !moved.contains(&i)) {
                    return false;
                }
                let mut ends: Vec<u32> = (0..N)
                    .filter(|&i| outs[i].3)
                    .map(|i| {
                        if g & bit(i) != 0 {
                            target(i)
                        } else {
                            outs[i].1
                        }
                    })
                    .collect();
                let all = ends.len();
                ends.sort_unstable();
                ends.dedup();
                ends.len() == all
            };
            let rooted = |g: u32| {
                if !legacy {
                    return true;
                }
                let mut reach: u32 = failed
                    .iter()
                    .filter(|&&i| g & bit(i) != 0)
                    .map(|&i| bit(i))
                    .sum();
                loop {
                    let to: Vec<u32> = (0..N)
                        .filter(|&i| reach & bit(i) != 0)
                        .map(target)
                        .collect();
                    let more: u32 = (0..N)
                        .filter(|&i| {
                            g & bit(i) != 0 && reach & bit(i) == 0 && to.contains(&outs[i].1)
                        })
                        .map(bit)
                        .sum();
                    if more == 0 {
                        return reach == g;
                    }
                    reach |= more;
                }
            };
            let wanted: &[usize] = if legacy { &failed } else { &moved };
            let why = format!("{outs:?} legacy {legacy} failed {failed:?}: going {result:?}");
            assert!(valid(got), "{why}");
            assert!(rooted(got), "{why}");
            for &w in wanted.iter().filter(|&&w| got & bit(w) == 0) {
                stayed += 1;
                let more = (0..1u32 << N)
                    .any(|g| g & got == got && g & bit(w) != 0 && valid(g) && rooted(g));
                assert!(!more, "{why}: {w} could go back too");
                let lit = outs[w].2.unwrap().lit;
                let unlit_back = (0..N).any(|i| {
                    got & bit(i) != 0 && target(i) == target(w) && !outs[i].2.unwrap().lit
                });
                assert!(!lit || !unlit_back, "{why}: {w} was lit there");
            }
        }
    }
    assert!(
        ties > 2_000,
        "{ties} placements with two displays moved off one CRTC"
    );
    assert!(
        stayed > 10_000,
        "{stayed} displays that wanted to go back stayed"
    );
}

/// Two displays, A and B, lit and showing a frame each, with the atomic
/// calls or the legacy ones.
fn two_lit(atomic: bool) -> Drm2d<FakeCard> {
    let card = FakeCard::new(&[
        (A, vec![mode(640, 480, 60, true)]),
        (B, vec![mode(640, 480, 60, true)]),
    ]);
    card.state().atomic = atomic;
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, A, 0x11);
    drawn(&mut v, B, 0x22);
    v
}

/// Whether `v` sends the card nothing more: no display lends a token, and
/// a hotplug, an input, an unblank, a wake-up, a sleep and a read of the
/// card's events try no ioctl. The sleep still reports
/// [`Event::Asleep`], so the owner can let the VT go.
fn sends_nothing(v: &mut Drm2d<FakeCard>) {
    let tried = v.card().state().calls_removed.len();
    assert!(!lends(v, A) && !lends(v, B));
    assert!(matches!(v.commit(DisplayId(A)), Err(SwapError::Off)));
    v.poll().unwrap();
    v.input().unwrap();
    v.unblank().unwrap();
    assert!(v.wake_up().is_err(), "a removed card does not wake");
    v.flip_expired(100);
    v.retry_wake();
    v.dispatch().unwrap();
    assert_eq!(v.waits(), (false, false), "no wait and no retry runs");
    assert!(v.set_dpms(DisplayId(A), Dpms::Off).is_err());
    v.sleep();
    assert_eq!(events(v), [Event::Asleep]);
    assert_eq!(
        v.card().state().calls_removed.len(),
        tried,
        "no ioctl after"
    );
}

// A card the kernel removed, as when i915 takes the display from
// simpledrm, refuses the next flip with ENODEV (vtium/vtium#295). drm2d
// takes the card as gone at once: the owner hears each display removed,
// as when udev reports the card removed, and drm2d sends the card nothing
// again.
#[test]
fn a_flip_the_removed_card_refuses_lets_the_card_go() {
    for atomic in [true, false] {
        let mut v = two_lit(atomic);
        v.card().state().kernel_removed = true;
        logs::capture();
        let failed = fill(&mut v, A, 0x33, &[DOT]);
        assert!(matches!(failed, Err(SwapError::Off)), "atomic {atomic}");
        assert_eq!(
            events(&mut v),
            [Event::Removed(DisplayId(A)), Event::Removed(DisplayId(B))],
            "atomic {atomic}"
        );
        assert!(v.gone(), "atomic {atomic}");
        assert_eq!(v.displays().count(), 0);
        let warned = logs::at_least(Level::Warn);
        assert_eq!(warned.len(), 1, "atomic {atomic}: {warned:?}");
        assert!(warned[0].contains("removed the card"), "{warned:?}");
        sends_nothing(&mut v);
    }
}

// A card removed while its VT is another's refuses DRM master at the
// wake-up with ENODEV, and one removed while nothing draws refuses the
// next hotplug's scan: either way drm2d lets the card go as at a flip.
#[test]
fn a_wake_up_or_a_hotplug_the_removed_card_refuses_lets_the_card_go() {
    for asleep in [true, false] {
        let mut v = two_lit(true);
        if asleep {
            v.sleep();
            flip(&mut v);
            v.events().for_each(drop);
        }
        v.card().state().kernel_removed = true;
        let tried = if asleep { v.wake_up() } else { v.poll() };
        assert!(tried.is_err(), "asleep {asleep}");
        assert_eq!(
            events(&mut v),
            [Event::Removed(DisplayId(A)), Event::Removed(DisplayId(B))],
            "asleep {asleep}"
        );
        assert!(v.gone());
        sends_nothing(&mut v);
    }
}

// A card the kernel removes partway through a hotplug's scan, a wake-up or
// a sleep is let go at the first ioctl that answers ENODEV: drm2d tries no
// ioctl after it, so it neither reads the rest of the connectors as
// unplugged nor frees the displays' buffers or drops DRM master on the
// removed card. Each display is reported removed, and the sleep still
// reports Asleep. The removal comes after each number of ioctls in turn,
// until the operation ends before it.
#[test]
fn a_card_removed_partway_through_an_operation_is_let_go_at_its_first_enodev() {
    for op in ["hotplug", "wake-up", "sleep"] {
        let mut removals = 0;
        for after in 0.. {
            let mut v = two_lit(true);
            if op == "wake-up" {
                v.sleep();
                flip(&mut v);
                v.events().for_each(drop);
            }
            v.card().state().remove_after = Some(after);
            match op {
                "hotplug" => drop(v.poll()),
                "wake-up" => drop(v.wake_up()),
                _ => v.sleep(),
            }
            if !v.card().state().kernel_removed {
                break;
            }
            removals += 1;
            let why = format!("{op}, removed after {after} ioctls");
            assert!(v.gone(), "{why}");
            let calls = v.card().state().calls_removed.clone();
            assert_eq!(calls.len(), 1, "{why}: {calls:?}");
            let mut want = vec![Event::Removed(DisplayId(A)), Event::Removed(DisplayId(B))];
            if op == "sleep" {
                want.insert(0, Event::Asleep);
            }
            let got: Vec<Event> = events(&mut v)
                .into_iter()
                .filter(|e| !matches!(e, Event::Awake | Event::Redraw(_)))
                .collect();
            assert_eq!(got, want, "{why}");
        }
        assert!(removals > 2, "{op}: {removals} removals partway");
    }
}

// A modeset whose own commit answers ENODEV stops there: drm2d tries no
// default modes, no fewer displays and no other display's CRTC set on the
// removed card, and lets it go, with one warning that says so. A is lit, and B, plugged in, takes the
// free CRTC; the modeset's first commit, or with the legacy calls its
// first CRTC set, finds the card removed.
#[test]
fn a_modeset_the_removed_card_refuses_stops_at_once() {
    for atomic in [true, false] {
        let card = reaching(&[0b01, 0b10], 1);
        card.state().atomic = atomic;
        let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
        drawn(&mut v, A, 0x55);
        {
            let mut s = v.card().state();
            s.listed.push(B);
            if atomic {
                s.commit_errors.push_back(Errno::NODEV);
            } else {
                s.set_crtc_errors.push_back(Errno::NODEV);
            }
        }
        logs::capture();
        assert!(v.poll().is_err(), "atomic {atomic}");
        assert!(v.gone(), "atomic {atomic}");
        let warned = logs::at_least(Level::Warn);
        assert_eq!(warned.len(), 1, "atomic {atomic}: {warned:?}");
        assert!(warned[0].contains("removed the card"), "{warned:?}");
        assert_eq!(
            events(&mut v),
            [Event::Removed(DisplayId(A))],
            "atomic {atomic}"
        );
        let calls = v.card().state().calls_removed.clone();
        assert_eq!(calls, Vec::<&str>::new(), "atomic {atomic}");
    }
}

// A search for a placement that lights every display stops at a test
// commit that finds the card removed. In the card of the hotplug test
// above, the placement and its retry at the default modes are refused,
// and the search's first test commit answers ENODEV: drm2d tries no other
// placement and lets the card go.
#[test]
fn a_search_the_removed_card_refuses_stops_at_once() {
    let card = reaching(&[0b011, 0b101, 0b100], 2);
    {
        let mut s = card.state();
        s.listed.retain(|&c| c == B);
        s.bind(B, 100);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, B, 0x55);
    {
        let mut s = v.card().state();
        s.listed.insert(0, A);
        s.commit_errors
            .extend([Errno::INVAL, Errno::INVAL, Errno::NODEV]);
    }
    assert!(v.poll().is_err());
    assert!(v.gone());
    assert_eq!(events(&mut v), [Event::Removed(DisplayId(B))]);
    let calls = v.card().state().calls_removed.clone();
    assert_eq!(calls, Vec::<&str>::new());
}

// The buffers a display let go of while a token for them was out are not
// freed through the removed card when the token comes back: the kernel
// frees them with the card's file. A's connector is unplugged while A
// lends a token, so A's buffers wait for it; then the card is removed.
#[test]
fn buffers_waiting_for_a_token_are_not_freed_on_the_removed_card() {
    let mut v = two_lit(true);
    let token = v.lend(DisplayId(A)).unwrap();
    v.card().state().connectors.get_mut(&A).unwrap().connected = false;
    v.poll().unwrap();
    v.events().for_each(drop);
    v.card().state().kernel_removed = true;
    assert!(fill(&mut v, B, 0x33, &[DOT]).is_err());
    assert!(v.gone());
    assert_eq!(events(&mut v), [Event::Removed(DisplayId(B))]);
    let tried = v.card().state().calls_removed.len();
    drop(token);
    sends_nothing(&mut v);
    assert_eq!(v.card().state().calls_removed.len(), tried);
}

/// The test-only commits and the other commits since commit `from`.
fn commits_since(v: &Drm2d<FakeCard>, from: usize) -> Vec<Commit> {
    v.card().state().commits[from..].to_vec()
}

// The search for a placement turns no lit display off for a placement the
// card refuses: it tries each in a test-only commit that carries what the
// modeset would turn off first. Where a placement lights, the only commits
// that change the card come after the test commit that took it. A is lit
// on 100 and drives 100 and 101; B, plugged in, drives 101 and 102, which
// the card refuses, so every placement is refused and A stays lit on 100
// throughout. Then, in the card of the hotplug test above, B lit on 100
// moves to 102 for A, and nothing is committed before the test commit
// that puts A on 100.
#[test]
fn the_search_turns_no_lit_display_off_for_a_placement_it_tries() {
    let card = reaching(&[0b011, 0b110, 0b100], 2);
    card.state().listed.retain(|&c| c == A);
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, A, 0x55);
    {
        let mut s = v.card().state();
        s.listed.push(B);
        s.refused.extend([101, 102]);
    }
    let from = v.card().state().commits.len();
    v.poll().unwrap();
    let off: Vec<Commit> = commits_since(&v, from)
        .into_iter()
        .filter(|c| !c.test_only() && c.get(100, "ACTIVE") == Some(0))
        .collect();
    assert_eq!(off.len(), 0, "{off:?}");

    let card = reaching(&[0b011, 0b101, 0b100], 2);
    {
        let mut s = card.state();
        s.listed.retain(|&c| c == B);
        s.bind(B, 100);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    drawn(&mut v, B, 0x55);
    {
        let mut s = v.card().state();
        s.listed.insert(0, A);
        s.refused.push(101);
    }
    let from = v.card().state().commits.len();
    v.poll().unwrap();
    let commits = commits_since(&v, from);
    let taken = commits
        .iter()
        .position(|c| c.test_only() && c.get(A, "CRTC_ID") == Some(100))
        .expect("a test commit puts A on 100");
    let first_set = commits.iter().position(|c| !c.test_only());
    assert!(first_set > Some(taken), "{commits:?}");
}

// The search tries the placements in the order of what they cost: first
// those that move no lit display, then those that move one. In the card
// of `woken_beside_c` with a fourth CRTC, 103, that A can also drive, the
// wake-up puts A on 101, which the card refuses. A on 103 with B left on
// 100 moves no lit display, and A on 100 with B moved to 102 moves one;
// both light, and the wake-up takes the first.
#[test]
fn the_search_takes_the_placement_that_moves_the_fewest_lit_displays() {
    let card = reaching(&[0b1011, 0b0101, 0b0001, 0b1000], 2);
    {
        let mut s = card.state();
        s.bind(A, 100);
        s.bind(B, 102);
    }
    let mut v = awake(Drm2d::with(card, ModePolicy::default()).unwrap());
    v.sleep();
    v.events().for_each(drop);
    desktop_leaves(v.card(), B, 100);
    v.card().state().bind(A, 0);
    v.card().state().refused.push(101);
    v.wake_up().unwrap();
    let outs: Vec<(u32, u32)> = v.outputs.iter().map(|o| (o.id.0, o.crtc)).collect();
    assert_eq!(outs, [(A, 103), (B, 100)]);
}

// The search is bounded: on a card with eight displays that drive all
// eight CRTCs, where each of the 40320 placements uses the CRTC the card
// refuses, a wake-up tries at most `RELIGHT_TRIES` other placements, each
// in a test commit and again at the default modes.
#[test]
fn the_search_tries_a_bounded_number_of_placements() {
    let card = reaching(&[0xff; 8], 8);
    card.state().refused.push(107);
    let mut v = Drm2d::with(card, ModePolicy::default()).unwrap();
    assert!(v.wake_up().is_err());
    let tests = v
        .card()
        .state()
        .commits
        .iter()
        .filter(|c| c.test_only())
        .count();
    let most = 2 * (back::RELIGHT_TRIES + 1);
    assert!(
        tests > back::RELIGHT_TRIES && tests <= most,
        "{tests} test commits"
    );
}

// The maintainer's decision of 2026-11-10: a display that shows only a
// notice is parked once the notice's time is up. drm2d sets it off,
// turns off its CRTC, frees its buffers and reports it removed, keeps it
// dark at every scan, and lights it with new buffers once let go.
#[test]
fn a_parked_display_is_set_off_freed_and_kept_dark_until_let_go() {
    for atomic in [true, false] {
        parked_and_let_go(atomic);
    }
}

/// [`a_parked_display_is_set_off_freed_and_kept_dark_until_let_go`] with
/// the atomic calls or the legacy ones.
fn parked_and_let_go(atomic: bool) {
    let mut v = two_lit(atomic);
    let crtc = v
        .outputs
        .iter()
        .find(|o| o.id == DisplayId(B))
        .unwrap()
        .crtc;
    let (dumbs, fbs) = {
        let s = v.card().state();
        (s.dumbs.len(), s.fbs.len())
    };
    v.park(DisplayId(B)).unwrap();
    flip(&mut v);
    assert!(events(&mut v).contains(&Event::Removed(DisplayId(B))));
    assert_eq!(v.displays().collect::<Vec<_>>(), [DisplayId(A)]);
    let dark: Vec<&str> = v.dark().map(|d| d.connector.as_str()).collect();
    assert_eq!(dark, ["HDMI-A-2"], "atomic: {atomic}");
    {
        let s = v.card().state();
        // the atomic calls take the connector off its CRTC, and the legacy
        // ones disable the CRTC
        if atomic {
            assert_eq!(s.bound.get(&B), Some(&0), "the connector is off");
        } else {
            assert!(s.disabled_crtcs.contains(&crtc), "the CRTC is disabled");
        }
        assert_eq!(
            s.active.get(&crtc),
            Some(&false),
            "its CRTC is off, atomic: {atomic}"
        );
        assert!(
            s.dumbs.len() < dumbs,
            "{} of {dumbs} dumb buffers",
            s.dumbs.len()
        );
        assert!(s.fbs.len() < fbs, "{} of {fbs} framebuffers", s.fbs.len());
    }
    v.poll().unwrap();
    assert_eq!(
        v.displays().collect::<Vec<_>>(),
        [DisplayId(A)],
        "a scan keeps it dark"
    );
    assert!(v.release_dark("HDMI-A-2"));
    v.poll().unwrap();
    flip(&mut v);
    assert!(events(&mut v).contains(&Event::Added(DisplayId(B))));
    assert_eq!(
        v.displays().collect::<Vec<_>>(),
        [DisplayId(A), DisplayId(B)]
    );
    assert_eq!(v.card().state().dumbs.len(), dumbs, "new buffers");
}

// Parking the only display lit sets it off, frees everything it held and
// keeps master, as with every display dark.
#[test]
fn parking_the_only_display_frees_what_it_held_and_keeps_master() {
    let mut v = awake(one());
    v.park(DisplayId(A)).unwrap();
    assert_eq!(events(&mut v), [Event::Removed(DisplayId(A))]);
    assert_eq!(v.displays().count(), 0);
    let s = v.card().state();
    assert!(s.dumbs.is_empty() && s.fbs.is_empty() && s.blobs.is_empty());
    assert_eq!(s.bound.get(&A), Some(&0));
    assert!(s.master && s.master_drops == 0, "master kept");
}

// A display that is not online, and any display while the card sleeps,
// cannot be parked.
#[test]
fn only_a_display_online_on_an_awake_card_is_parked() {
    let mut v = awake(one());
    assert!(v.park(DisplayId(B)).is_err());
    v.sleep();
    flip(&mut v);
    assert!(v.park(DisplayId(A)).is_err());
}

// vtium/vtium#35: udev reports a card removed before any ioctl of vtium's
// has found it gone, and the owner drops the card. Every ioctl on the card
// answers ENODEV by then. That is the state of a card that is gone, so the
// drop logs no warning: the kernel frees the card's buffers when the
// card's file closes.
#[test]
fn a_card_dropped_after_the_kernel_removed_it_warns_of_nothing() {
    let v = awake(one());
    assert!(
        !v.card().state().dumbs.is_empty(),
        "the display has buffers"
    );
    v.card().state().kernel_removed = true;
    logs::capture();
    drop(v);
    assert_eq!(logs::at_least(Level::Warn), Vec::<String>::new());
}
