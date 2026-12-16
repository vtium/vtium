//! Identifying the displays in one process: `identify` on the control
//! socket labels every lit display at once, each for 5 s from its first
//! frame, wakes the displays and holds off the blank, and answers `error
//! osd-off` where `osd` hides the labels.
//!
//! References:
//! - ADR-1401 D12, "The overlay" and the bullets after it: what gets a label, what it says, how long it shows, and the answers.
#![expect(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test's clock is the host's, and a test fails by panicking"
)]

use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustix::net::{RecvFlags, SendFlags, SocketAddrUnix};
use vtium_platform::event_loop::Loop;
use vtium_platform::input::{InputEvent, KeyEvent, Mods};

use super::App;
use super::identify::LABEL_SHOWN;
use super::reload_tests::{TWO, seat_on};
use crate::control::Who;
use crate::scratch::Scratch;

/// Two heads, each on its own display, display A labelled in `[labels]`.
const LABELLED: &str = "[labels]\ndisplay connector:mem/A = Left monitor\n";

/// No blank, and vtium waits for a display for ever, so a test that moves
/// its clock on sees the displays draw.
const NO_BLANK: &str = "dpms-timeout = 0\ndisplay-wait = forever\n";

/// The seat of `text` on displays A and B, with its control socket, which
/// the test's user may use.
fn seat(dir: &Path, text: &str) -> (Loop<App>, App, PathBuf) {
    seat_for(dir, text, Path::new("/proc"))
}

/// [`seat`], where vtium finds the processes logged in on its consoles
/// under `proc`.
fn seat_for(dir: &Path, text: &str, proc: &Path) -> (Loop<App>, App, PathBuf) {
    let (lp, mut app) = seat_on(dir, text, &[(1, "A"), (2, "B")]);
    let me = rustix::process::geteuid().as_raw();
    let who = Who::with(me.wrapping_add(1), proc);
    let path = dir.join("control");
    app.listen_control_for(crate::control::bind_at(&path).unwrap(), who);
    (lp, app, path)
}

/// Sends `identify` on the control socket at `path`, and turns the seat's
/// loop until the answer comes, each turn's end at `now`.
fn identify(lp: &mut Loop<App>, app: &mut App, path: &Path, now: Instant) -> String {
    let conn: OwnedFd = rustix::net::socket(
        rustix::net::AddressFamily::UNIX,
        rustix::net::SocketType::SEQPACKET,
        None,
    )
    .unwrap();
    rustix::net::connect(&conn, &SocketAddrUnix::new(path).unwrap()).unwrap();
    rustix::net::send(&conn, b"identify", SendFlags::empty()).unwrap();
    let mut bytes = [0_u8; 256];
    for _ in 0..100 {
        lp.dispatch(Some(Duration::from_millis(10)), app).unwrap();
        app.turn(now);
        if let Ok((got, _)) = rustix::net::recv(&conn, &mut bytes, RecvFlags::DONTWAIT) {
            return String::from_utf8_lossy(&bytes[..got]).into_owned();
        }
    }
    panic!("no answer on the control socket");
}

/// Turns the seat's loop a few times, each turn's end at `now`.
fn turns(lp: &mut Loop<App>, app: &mut App, now: Instant) {
    for _ in 0..5 {
        lp.dispatch(Some(Duration::from_millis(10)), app).unwrap();
        app.turn(now);
    }
}

/// The first line of the box each display shows, by the display's
/// connector, in the order of the heads and their displays: what the
/// display draws over its next frame.
fn first_lines(app: &App) -> Vec<(String, Option<String>)> {
    app.heads
        .iter()
        .filter(|h| !h.notice_only)
        .flat_map(|h| h.views.iter())
        .map(|((_, id), v)| {
            let name = if id.0 == 1 { "A" } else { "B" };
            let line = v
                .overlay
                .notice
                .as_ref()
                .and_then(|n| n.text().lines().next().map(str::to_owned));
            (name.to_owned(), line)
        })
        .collect()
}

/// Turns the seat's loop at `now` until the displays' boxes start with
/// `want`, as [`first_lines`] reads them, at most 100 turns, since a
/// display takes a new frame once its last one is out; returns what they
/// start with then.
fn shows(
    lp: &mut Loop<App>,
    app: &mut App,
    now: Instant,
    want: &[(String, Option<String>)],
) -> Vec<(String, Option<String>)> {
    for _ in 0..100 {
        if first_lines(app) == want {
            break;
        }
        lp.dispatch(Some(Duration::from_millis(10)), app).unwrap();
        app.turn(now);
    }
    first_lines(app)
}

/// Each display's label, by its connector, as [`first_lines`] gives them.
fn labels(left: &str, right: &str) -> Vec<(String, Option<String>)> {
    vec![
        ("A".to_owned(), Some(left.to_owned())),
        ("B".to_owned(), Some(right.to_owned())),
    ]
}

/// No display shows a box.
fn none() -> Vec<(String, Option<String>)> {
    vec![("A".to_owned(), None), ("B".to_owned(), None)]
}

// `identify` labels every lit display at once, each with its own label:
// display A by its line in `[labels]`, display B by its connector, each
// with the head that holds it, as the box's first line; and answers `ok`.
#[test]
fn identify_labels_every_lit_display_at_once_by_its_label_or_connector() {
    let dir = Scratch::new("identify-all");
    let (mut lp, mut app, path) = seat(&dir, &format!("{TWO}{LABELLED}"));
    let t = Instant::now();
    turns(&mut lp, &mut app, t);
    assert_eq!(first_lines(&app), none(), "no box before");
    assert_eq!(identify(&mut lp, &mut app, &path, t), "ok");
    let want = labels("Left monitor · a", "B · b");
    assert_eq!(shows(&mut lp, &mut app, t, &want), want);
}

// vtium takes `identify` only from whoever may use its control socket:
// a user who is neither root, vtium's own user nor logged in on one of its
// consoles gets `error not-allowed`, and no display is labelled. Here
// vtium finds no process logged in on its consoles, so the test's user is
// such a user.
#[test]
fn identify_from_a_user_not_allowed_answers_not_allowed() {
    let dir = Scratch::new("identify-who");
    let nobody = dir.join("no-proc");
    std::fs::create_dir_all(&nobody).unwrap();
    let (mut lp, mut app, path) = seat_for(&dir, &format!("{TWO}{LABELLED}"), &nobody);
    let t = Instant::now();
    turns(&mut lp, &mut app, t);
    assert_eq!(identify(&mut lp, &mut app, &path, t), "error not-allowed");
    assert!(app.heads.iter().all(|h| h.labels.is_empty()));
}

// A head that spans two displays gives each display a label of its own.
#[test]
fn each_display_of_a_head_gets_its_own_label() {
    let dir = Scratch::new("identify-one-head");
    let one = "version = 1\n[display-group a]\n[rules]\ndisplay * -> a\n";
    let (mut lp, mut app, path) = seat(&dir, &format!("{one}{LABELLED}"));
    let t = Instant::now();
    turns(&mut lp, &mut app, t);
    assert_eq!(identify(&mut lp, &mut app, &path, t), "ok");
    let want = labels("Left monitor · a", "B · a");
    assert_eq!(shows(&mut lp, &mut app, t, &want), want);
}

// A display the rules leave dark gets no label: only display A, lit in
// head `a`, shows one.
#[test]
fn a_dark_display_gets_no_label() {
    let dir = Scratch::new("identify-dark");
    let dark = TWO.replace("mem/B -> b", "mem/B -> off");
    let (mut lp, mut app, path) = seat(&dir, &format!("{dark}{LABELLED}"));
    let t = Instant::now();
    turns(&mut lp, &mut app, t);
    assert_eq!(identify(&mut lp, &mut app, &path, t), "ok");
    let want = vec![("A".to_owned(), Some("Left monitor · a".to_owned()))];
    assert_eq!(shows(&mut lp, &mut app, t, &want), want);
    assert_eq!(app.heads.iter().map(|h| h.labels.len()).sum::<usize>(), 1);
}

// A label goes 5 s after the first frame that draws it, and the loop
// wakes for it then; a second `identify` while the labels show starts
// their 5 s again, from its own first frame.
#[test]
fn labels_go_after_5_s_and_a_second_request_starts_them_again() {
    let dir = Scratch::new("identify-time");
    let (mut lp, mut app, path) = seat(&dir, &format!("{NO_BLANK}{TWO}{LABELLED}"));
    let t = Instant::now();
    turns(&mut lp, &mut app, t);
    assert_eq!(identify(&mut lp, &mut app, &path, t), "ok");
    let shown = labels("Left monitor · a", "B · b");
    assert_eq!(shows(&mut lp, &mut app, t, &shown), shown);
    assert!(
        app.next_wake(t).is_some_and(|w| w <= LABEL_SHOWN),
        "the loop wakes for the labels"
    );
    let before = t + LABEL_SHOWN - Duration::from_millis(10);
    turns(&mut lp, &mut app, before);
    assert_eq!(first_lines(&app), shown, "just before 5 s");
    let at = t + LABEL_SHOWN;
    assert_eq!(shows(&mut lp, &mut app, at, &none()), none(), "gone at 5 s");
    let again = t + Duration::from_secs(10);
    assert_eq!(identify(&mut lp, &mut app, &path, again), "ok");
    assert_eq!(shows(&mut lp, &mut app, again, &shown), shown);
    let second = again + Duration::from_secs(4);
    assert_eq!(identify(&mut lp, &mut app, &path, second), "ok");
    turns(&mut lp, &mut app, again + Duration::from_secs(8));
    assert_eq!(first_lines(&app), shown, "the second request's 5 s");
    let at = second + LABEL_SHOWN;
    assert_eq!(
        shows(&mut lp, &mut app, at, &none()),
        none(),
        "gone 5 s after the second"
    );
}

// The 5 s start at the first frame that draws the labels: asked for while
// another VT is shown, the labels wait, and show for 5 s once vtium's VT
// is shown again.
#[test]
fn labels_asked_for_while_another_vt_is_shown_count_from_the_switch_back() {
    let dir = Scratch::new("identify-vt");
    let (mut lp, mut app, path) = seat(&dir, &format!("{NO_BLANK}{TWO}{LABELLED}"));
    let t = Instant::now();
    turns(&mut lp, &mut app, t);
    // the fake VT's own switch key, Ctrl+Super+F12, gives the VT up
    let f12 = InputEvent::Key(KeyEvent {
        keycode: 30,
        ascii: 0,
        unshifted: 0,
        shifted: 0,
        base: None,
        mods: Mods::CTRL.union(Mods::LOGO),
        keysyms: vec![0xffc9],
        codepoints: vec![None],
        repeat: false,
    });
    app.input_event(f12, t);
    turns(&mut lp, &mut app, t);
    // past the bound by which the displays let go of the VT
    turns(&mut lp, &mut app, t + Duration::from_secs(10));
    assert!(!app.vt.is_active());
    assert_eq!(
        identify(&mut lp, &mut app, &path, t + Duration::from_secs(10)),
        "ok"
    );
    let back = t + Duration::from_secs(60);
    turns(&mut lp, &mut app, back);
    super::tests::shown_at(&mut app, back);
    let want = labels("Left monitor · a", "B · b");
    assert_eq!(shows(&mut lp, &mut app, back, &want), want);
    turns(
        &mut lp,
        &mut app,
        back + LABEL_SHOWN - Duration::from_millis(10),
    );
    assert_eq!(first_lines(&app), want, "5 s from the switch back");
    let at = back + LABEL_SHOWN;
    assert_eq!(shows(&mut lp, &mut app, at, &none()), none());
}

// `osd = off` and `osd = silent` hide the labels: vtium labels nothing and
// answers `error osd-off`. Under `osd = minimal`, the default, which draws
// no box, the label shows a box of its own; under `osd = full` the label
// comes above the on-screen display's line.
#[test]
fn the_osd_setting_decides_the_labels_and_the_answer() {
    for osd in ["off", "silent"] {
        let dir = Scratch::new(&format!("identify-{osd}"));
        let text = format!("osd = {osd}\n{TWO}{LABELLED}");
        let (mut lp, mut app, path) = seat(&dir, &text);
        let t = Instant::now();
        turns(&mut lp, &mut app, t);
        assert_eq!(
            identify(&mut lp, &mut app, &path, t),
            "error osd-off",
            "{osd}"
        );
        turns(&mut lp, &mut app, t);
        assert_eq!(first_lines(&app), none(), "{osd}");
    }
    let dir = Scratch::new("identify-full");
    let text = format!("osd = full\nosd-timeout = never\n{TWO}{LABELLED}");
    let (mut lp, mut app, path) = seat(&dir, &text);
    let t = Instant::now();
    turns(&mut lp, &mut app, t);
    assert_eq!(identify(&mut lp, &mut app, &path, t), "ok");
    let want = labels("Left monitor · a", "B · b");
    assert_eq!(shows(&mut lp, &mut app, t, &want), want);
    let a = app.heads.iter().find(|h| h.name() == "a").unwrap();
    let boxed = a.views.values().next().unwrap().overlay.notice.clone();
    assert_eq!(
        boxed.map(|n| n.text().lines().count()),
        Some(2),
        "the label above the on-screen display's line"
    );
}

// `identify` wakes blanked displays and holds off the blank while the
// labels show: the blank's timeout passes with no blank, and a blank
// asked for from outside is dropped. Once the labels have gone, the blank
// comes again after its timeout.
#[test]
fn identify_wakes_the_displays_and_holds_off_the_blank() {
    // the displays blank after 5 s, and vtium waits for a display for
    // ever, since a blanked display presents nothing
    const BLANKS: &str = "dpms-timeout = 5\ndisplay-wait = forever\n";
    let dir = Scratch::new("identify-blank");
    let (mut lp, mut app, path) = seat(&dir, &format!("{BLANKS}{TWO}{LABELLED}"));
    let t = Instant::now() + Duration::from_secs(60);
    turns(&mut lp, &mut app, t);
    assert!(app.blank.blanked(), "the displays blanked");
    assert!(!app.awake);
    assert_eq!(identify(&mut lp, &mut app, &path, t), "ok");
    assert!(
        !app.blank.blanked() && app.awake,
        "identify woke the displays"
    );
    let want = labels("Left monitor · a", "B · b");
    assert_eq!(shows(&mut lp, &mut app, t, &want), want);
    let late = t + LABEL_SHOWN - Duration::from_millis(10);
    app.order = Some(crate::blank::Order::Blank);
    turns(&mut lp, &mut app, late);
    assert!(!app.blank.blanked(), "no blank while the labels show");
    let at = t + LABEL_SHOWN;
    assert_eq!(shows(&mut lp, &mut app, at, &none()), none());
    turns(&mut lp, &mut app, at + Duration::from_secs(6));
    assert!(app.blank.blanked(), "the blank after the labels");
}
