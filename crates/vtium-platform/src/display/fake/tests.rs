//! The stand-in card against the kernel's own refusals: a framebuffer
//! past the largest the card makes or its planes scan out from, a legacy
//! CRTC set or page flip, and a commit whose plane reads past its
//! framebuffer, clones encoders that cannot clone, or puts a plane on a
//! CRTC it cannot drive.

#![expect(clippy::expect_used, reason = "a test fails by panicking")]

use rustix::io::Errno;

use super::super::kms::{CrtcEvent, Kms, Request, SetCrtc};
use super::super::mode::mode;
use super::FakeCard;

const CONN: u32 = 41;
const CRTC: u32 = 100;
const PRIMARY_PLANE: u32 = 300;

// A framebuffer wider or taller than the largest the card reports is
// refused when it is added, as `drm_internal_framebuffer_create` refuses
// it, and one that fits is taken.
#[test]
fn a_framebuffer_past_the_largest_is_refused() {
    let card = FakeCard::new(&[(CONN, vec![mode(640, 480, 60, true)])]);
    card.state().max_fb = (1000, 900);
    for (w, h, taken) in [(1000, 900, true), (1001, 8, false), (8, 901, false)] {
        let dumb = card.create_dumb(w, h).expect("a dumb buffer");
        let added = card.add_fb(dumb.handle, dumb.pitch, w, h, 0);
        match added {
            Ok(_) => assert!(taken, "{w}x{h}"),
            Err(e) => {
                assert!(!taken, "{w}x{h}");
                assert_eq!(e.raw_os_error(), Some(Errno::INVAL.raw_os_error()));
            }
        }
    }
}

// A card whose planes scan out from no framebuffer taller than 480
// pixels refuses a commit that puts a taller one on a plane with
// EINVAL, whatever its source rectangle, and takes one 480 pixels tall.
#[test]
fn a_framebuffer_past_what_the_planes_scan_out_from_is_refused() {
    let card = FakeCard::new(&[(CONN, vec![mode(640, 480, 60, true)])]);
    card.state().scanout_most = (16_384, 480);
    let (screen, tall) = (fb(&card, 640, 480), fb(&card, 640, 960));
    card.set_crtc(CRTC, screen, CONN, &mode(640, 480, 60, true))
        .expect("the CRTC set");
    assert_eq!(
        errno(show(&card, tall, Some((640, 480)))),
        Some(Errno::INVAL)
    );
    assert_eq!(errno(show(&card, screen, Some((640, 480)))), None);
}

/// A framebuffer of `width` by `height` over a dumb buffer its size.
fn fb(card: &FakeCard, width: u32, height: u32) -> u32 {
    let dumb = card.create_dumb(width, height).expect("a dumb buffer");
    card.add_fb(dumb.handle, dumb.pitch, width, height, 0)
        .expect("a framebuffer")
}

fn errno(r: std::io::Result<()>) -> Option<Errno> {
    r.err()
        .and_then(|e| e.raw_os_error())
        .map(Errno::from_raw_os_error)
}

/// A commit that puts `fb` on the primary plane, with the source
/// rectangle `src` where given, in whole pixels.
fn show(card: &FakeCard, fb: u32, src: Option<(u64, u64)>) -> std::io::Result<()> {
    let mut req = Request::default();
    req.set(PRIMARY_PLANE, card.prop_id("FB_ID"), u64::from(fb));
    req.set(PRIMARY_PLANE, card.prop_id("CRTC_ID"), u64::from(CRTC));
    if let Some((w, h)) = src {
        req.set(PRIMARY_PLANE, card.prop_id("SRC_X"), 0);
        req.set(PRIMARY_PLANE, card.prop_id("SRC_Y"), 0);
        req.set(PRIMARY_PLANE, card.prop_id("SRC_W"), w << 16);
        req.set(PRIMARY_PLANE, card.prop_id("SRC_H"), h << 16);
    }
    card.commit(&req, 0)
}

// A legacy SETCRTC is refused as `drm_mode_setcrtc` refuses it: a mode
// with no connector and a connector with no mode with EINVAL, a mode
// over a framebuffer the card does not hold and a CRTC it does not
// have with ENOENT, and any of them without master with EACCES. The
// request that turns a CRTC off, the one `disable_crtc` sends, is
// taken, and the CRTC goes off with its connector taken off it.
#[test]
fn a_legacy_crtc_set_is_refused_as_the_kernel_refuses_it() {
    let card = FakeCard::new(&[(CONN, vec![mode(640, 480, 60, true)])]);
    let at_640 = mode(640, 480, 60, true);
    let shown = fb(&card, 640, 480);
    let set = |crtc, fb, connectors: &[u32], mode| {
        errno(card.setcrtc(&SetCrtc {
            crtc,
            fb,
            connectors,
            mode,
        }))
    };
    assert_eq!(set(CRTC, shown, &[], Some(&at_640)), Some(Errno::INVAL));
    assert_eq!(set(CRTC, 0, &[CONN], None), Some(Errno::INVAL));
    assert_eq!(set(CRTC, 0, &[CONN], Some(&at_640)), Some(Errno::NOENT));
    assert_eq!(set(CRTC + 50, 0, &[], None), Some(Errno::NOENT));
    assert_eq!(set(CRTC, shown, &[CONN], Some(&at_640)), None);
    assert_eq!(card.state().bound.get(&CONN), Some(&CRTC));
    card.state().master = false;
    assert_eq!(errno(card.disable_crtc(CRTC)), Some(Errno::ACCESS));
    card.state().master = true;
    assert_eq!(errno(card.disable_crtc(CRTC)), None);
    let s = card.state();
    assert_eq!(s.disabled_crtcs, [CRTC]);
    assert_eq!(s.active.get(&CRTC), Some(&false));
    assert_eq!(s.bound.get(&CONN), None, "the connector is off the CRTC");
    assert_eq!(s.crtc_modes.get(&CRTC), None);
}

// vtium/vtium#224: a legacy CRTC set or page flip whose framebuffer is
// smaller than the mode is refused with ENOSPC, as the kernel's
// `drm_crtc_check_viewport` refuses it, and one the mode fits is taken.
#[test]
fn a_legacy_set_or_flip_over_a_framebuffer_smaller_than_the_mode_is_refused() {
    let card = FakeCard::new(&[(CONN, vec![mode(640, 480, 60, true)])]);
    let (small, large) = (fb(&card, 320, 240), fb(&card, 640, 480));
    let at_640 = mode(640, 480, 60, true);
    assert_eq!(
        errno(card.set_crtc(CRTC, small, CONN, &at_640)),
        Some(Errno::NOSPC)
    );
    assert!(card.state().set_crtcs.is_empty(), "nothing set");
    assert_eq!(errno(card.set_crtc(CRTC, large, CONN, &at_640)), None);
    assert_eq!(errno(card.page_flip(CRTC, small)), Some(Errno::NOSPC));
    assert!(card.state().page_flips.is_empty(), "nothing flipped");
    assert_eq!(errno(card.page_flip(CRTC, large)), None);
    let narrow = fb(&card, 320, 480);
    card.complete_flips();
    assert_eq!(errno(card.page_flip(CRTC, narrow)), Some(Errno::NOSPC));
}

// A legacy CRTC set that moves a connector to another CRTC leaves the
// CRTC it was on: where no connector is left on that CRTC, the kernel
// clears its mode and turns it off (`update_output_state`), and the
// wait for that CRTC's next vblank ends at once (`drm_crtc_vblank_off`).
// Where another connector is still on it, it stays on.
#[test]
fn a_legacy_set_turns_off_the_crtc_its_last_connector_leaves() {
    let card = FakeCard::new(&[
        (CONN, vec![mode(640, 480, 60, true)]),
        (CONN + 1, vec![mode(640, 480, 60, true)]),
    ]);
    let shown = fb(&card, 640, 480);
    let at_640 = mode(640, 480, 60, true);
    card.set_crtc(CRTC, shown, CONN, &at_640)
        .expect("the CRTC set");
    card.wait_vblank(0).expect("a vblank wait on the CRTC");
    card.set_crtc(CRTC + 1, shown, CONN, &at_640)
        .expect("the move");
    let mut read = Vec::new();
    card.read_events(&mut read).expect("the events");
    assert_eq!(read, [CrtcEvent::Vblank(CRTC)], "the wait ends");
    {
        let s = card.state();
        assert_eq!(s.bound.get(&CONN), Some(&(CRTC + 1)));
        assert_eq!(s.active.get(&CRTC), Some(&false), "the CRTC left is off");
        assert_eq!(s.crtc_modes.get(&CRTC), None, "with no mode");
        assert_eq!(s.active.get(&(CRTC + 1)), Some(&true));
    }
    // Another program left both connectors on CRTC + 1.
    card.state().bind(CONN + 1, CRTC + 1);
    card.set_crtc(CRTC, shown, CONN, &at_640)
        .expect("the move back");
    let s = card.state();
    assert_eq!(
        s.active.get(&(CRTC + 1)),
        Some(&true),
        "CONN + 1 is still on it"
    );
    assert_eq!(s.crtc_modes.get(&(CRTC + 1)), Some(&at_640));
    assert_eq!(s.active.get(&CRTC), Some(&true));
}

// vtium/vtium#224: an atomic commit whose plane reads past its
// framebuffer's edge is refused with ENOSPC, as the kernel's
// `drm_atomic_plane_check` refuses it, and one that reads inside it is
// taken. A commit that sets only the framebuffer reads the source
// rectangle the plane holds.
#[test]
fn a_commit_whose_plane_reads_past_its_framebuffer_is_refused() {
    let card = FakeCard::new(&[(CONN, vec![mode(640, 480, 60, true)])]);
    let (small, large) = (fb(&card, 320, 240), fb(&card, 640, 480));
    card.set_crtc(CRTC, large, CONN, &mode(640, 480, 60, true))
        .expect("the CRTC set");
    assert_eq!(
        errno(show(&card, small, Some((640, 480)))),
        Some(Errno::NOSPC)
    );
    assert_eq!(
        card.state().plane_fb.get(&PRIMARY_PLANE),
        None,
        "nothing shown"
    );
    assert_eq!(errno(show(&card, large, Some((640, 480)))), None);
    assert_eq!(card.state().plane_fb.get(&PRIMARY_PLANE), Some(&large));
    assert_eq!(errno(show(&card, small, None)), Some(Errno::NOSPC));
    assert_eq!(errno(show(&card, small, Some((320, 240)))), None);
}

// vtium/vtium#257: a modeset that leaves two connectors on one CRTC is
// refused with EINVAL where their encoders do not clone each other, as
// the kernel's `drm_atomic_check_valid_clones` refuses it, and taken
// where they do. The kernel checks only a CRTC the commit sets anew, so
// a flip on a CRTC that already holds such a clone is taken.
#[test]
fn a_commit_that_clones_encoders_that_cannot_clone_is_refused() {
    let card = FakeCard::new(&[
        (CONN, vec![mode(640, 480, 60, true)]),
        (CONN + 1, vec![mode(640, 480, 60, true)]),
    ]);
    card.state()
        .encoders
        .get_mut(&201)
        .expect("encoder 201")
        .possible_crtcs = 0b11;
    let shown = fb(&card, 640, 480);
    card.set_crtc(CRTC, shown, CONN, &mode(640, 480, 60, true))
        .expect("the CRTC set");
    let clone = || {
        let mut req = Request::default();
        req.set(CONN + 1, card.prop_id("CRTC_ID"), u64::from(CRTC));
        card.commit(&req, drm_ffi::DRM_MODE_ATOMIC_ALLOW_MODESET)
    };
    assert_eq!(errno(clone()), Some(Errno::INVAL));
    assert_eq!(card.state().bound.get(&(CONN + 1)), None);
    card.state().bind(CONN + 1, CRTC);
    let mut flip = Request::default();
    flip.set(PRIMARY_PLANE, card.prop_id("FB_ID"), u64::from(shown));
    flip.set(PRIMARY_PLANE, card.prop_id("CRTC_ID"), u64::from(CRTC));
    assert_eq!(errno(card.commit(&flip, 0)), None, "a flip is no modeset");
    card.state().bind(CONN + 1, 0);
    card.state().clones.push((200, 201));
    assert_eq!(errno(clone()), None);
    assert_eq!(card.state().bound.get(&(CONN + 1)), Some(&CRTC));
    assert_eq!(card.state().bound.get(&CONN), Some(&CRTC));
}

// vtium/vtium#249: a commit that puts a plane on a CRTC outside the
// plane's possible CRTCs is refused with EINVAL, as the kernel's
// `drm_atomic_plane_check` refuses it, and one that puts the CRTC's own
// plane there is taken. A CRTC the card does not have is refused with
// EACCES as the property is set, before any check.
#[test]
fn a_commit_that_puts_a_plane_on_another_crtc_is_refused() {
    let card = FakeCard::new(&[
        (CONN, vec![mode(640, 480, 60, true)]),
        (CONN + 1, vec![mode(640, 480, 60, true)]),
    ]);
    let shown = fb(&card, 640, 480);
    card.set_crtc(CRTC + 1, shown, CONN + 1, &mode(640, 480, 60, true))
        .expect("the CRTC set");
    let put = |plane: u32| {
        let mut req = Request::default();
        req.set(plane, card.prop_id("FB_ID"), u64::from(shown));
        req.set(plane, card.prop_id("CRTC_ID"), u64::from(CRTC + 1));
        card.commit(&req, 0)
    };
    assert_eq!(errno(put(PRIMARY_PLANE)), Some(Errno::INVAL));
    assert_eq!(card.state().plane_fb.get(&PRIMARY_PLANE), None);
    assert_eq!(errno(put(PRIMARY_PLANE + 2)), None);
    let mut req = Request::default();
    req.set(PRIMARY_PLANE, card.prop_id("CRTC_ID"), 999);
    assert_eq!(
        errno(card.commit(&req, 0)),
        Some(Errno::ACCESS),
        "a CRTC the card does not have"
    );
    assert_eq!(
        card.state().plane_crtc.get(&(PRIMARY_PLANE + 2)),
        Some(&(CRTC + 1))
    );
}
