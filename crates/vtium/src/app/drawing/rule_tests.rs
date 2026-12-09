//! The rule checker's findings in the console's log, for a display that
//! joins a head after the start and for a display whose mode changes.

use std::any::Any;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use vtium_platform::display::{
    DisplayId, Dpms, Event, Identity, Memory, Rect, SwapError, Swapped, Token,
};
use vtium_platform::event_loop::Loop;
use vtium_settings::rules::words;

use crate::app::App;
use crate::app::tests::{Still, seat_with, shown};
use crate::font;
use crate::getty::tests::logged;
use crate::helper;
use crate::scratch::Scratch;
use crate::video::Video;

/// A seat whose one head draws the font set `e`, of 8×16 character cells
/// and a layer of color emoji, through a stand-in font helper that never
/// answers. The font set draws in the built-in font meanwhile. The font
/// sets' folder is `font-frits` too, as at a start, since the head reads
/// its layers' roles from there. The head reads a layer's file under the
/// start's ownership check, which a folder under `/tmp` fails, so the
/// layer takes the name of the built-in `noto-emoji` layer, whose role the
/// head knows without its file; the font set's own text still carries the
/// file's `cover=` line.
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
fn emoji_seat(test: &str) -> (Loop<App>, App, Scratch) {
    let dir = Scratch::new(&format!("app-rules-{test}"));
    let font_file = dir.join("16.bdf");
    std::fs::write(&font_file, b"a font").unwrap();
    std::fs::create_dir_all(dir.join("layers")).unwrap();
    std::fs::write(
        dir.join("layers/noto-emoji.vtlayer"),
        "role=emoji\nsource=font:Noto Color Emoji\ncover=U+1F600-U+1F64F\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("e.vtfrit"),
        format!(
            "cell=8x16\nsource=bdf:{}\nlayer=noto-emoji\n",
            font_file.display()
        ),
    )
    .unwrap();
    let fonts = font::Sources {
        frits: dir.to_path_buf(),
        trust: font::trust().below(&dir),
        helper: Some(helper::Command {
            program: helper::stand_in_shell().to_path_buf(),
            args: vec!["-c".into(), "exec sleep 30".into()],
            account: None,
        }),
    };
    let folder = format!("--font-frits={}", dir.display());
    let (lp, app) = seat_with(&["--font-name=e", &folder], None, fonts);
    (lp, app, dir)
}

/// Turns the loop until the log has said a line that starts with `line`,
/// and returns every line it said meanwhile. A display's first lines
/// follow once the head's render thread has told the loop which path
/// draws it; the bound on the wait only keeps the test from hanging when
/// the thread never tells.
fn turn_until(app: &mut App, line: &str) -> Vec<String> {
    let end = Instant::now() + Duration::from_secs(10);
    let mut said = logged();
    while !said.iter().any(|l| l.starts_with(line)) && Instant::now() < end {
        std::thread::yield_now();
        app.turn(Instant::now());
        said.extend(logged());
    }
    assert!(
        said.iter().any(|l| l.starts_with(line)),
        "no line starts with {line:?}: {said:#?}"
    );
    said
}

// A display that joins a head after the start gets the rule checker's
// findings on the font set the head draws, once. A black and white
// display B joins a head that already draws on color display A, so the
// log notes the emoji that B shows without a stand-in, once, and the next
// turns say nothing more of them.
//
// References:
// - ADR-1301 D8: vtium checks the font set it draws against each display it reads, and logs each finding once.
#[test]
fn a_display_that_joins_after_the_start_gets_its_findings_once() {
    let _ = logged();
    let (_lp, mut app, _dir) = emoji_seat("joins");
    app.add_video(
        PathBuf::from("/dev/mem0"),
        Box::new(Still::new(&[(1, "A")])),
    );
    shown(&mut app);
    turn_until(&mut app, "Display A with backend");
    let mut black_and_white = Still::new(&[(2, "B")]);
    black_and_white.levels = Some(2);
    app.add_video(PathBuf::from("/dev/mem1"), Box::new(black_and_white));
    let said = turn_until(&mut app, "Display B with backend");
    let note = words::color_on_one_bit(
        "e",
        "display B",
        &words::emoji_named("noto-emoji", "U+1F600-U+1F64F"),
    );
    let notes = |said: &[String]| said.iter().filter(|l| **l == note).count();
    assert_eq!(notes(&said), 1, "{said:#?}");
    for _ in 0..3 {
        app.turn(Instant::now());
    }
    assert_eq!(notes(&logged()), 0, "the note is said once");
}

/// The one display's id of [`Mode`].
const ID: DisplayId = DisplayId(1);

/// A device in memory with one display, `M`, whose mode a test sets, up
/// to 640×480, the memory it draws into.
struct Mode {
    size: (u32, u32),
    events: Vec<Event>,
    awake: bool,
    pixels: Arc<Mutex<Vec<u8>>>,
}

impl Mode {
    fn new(size: (u32, u32)) -> Mode {
        Mode {
            size,
            events: Vec::new(),
            awake: false,
            pixels: Arc::new(Mutex::new(vec![0; 640 * 480 * 4])),
        }
    }
}

impl Video for Mode {
    fn backend(&self) -> &'static str {
        "mode"
    }
    fn events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }
    fn displays(&self) -> Vec<DisplayId> {
        if self.awake { vec![ID] } else { Vec::new() }
    }
    fn name(&self, _: DisplayId) -> String {
        "M".to_owned()
    }
    fn size(&self, _: DisplayId) -> Option<(u32, u32)> {
        Some(self.size)
    }
    fn refresh_mhz(&self, _: DisplayId) -> Option<u32> {
        None
    }
    fn dpi(&self, _: DisplayId) -> Option<(f64, f64)> {
        Some((96.0, 96.0))
    }
    fn identity(&self, id: DisplayId) -> Option<Identity> {
        Some(Identity {
            connector: self.name(id),
            card: Some("mem".to_owned()),
            edid: None,
            connector_path: None,
            lit_at_start: false,
        })
    }
    fn lend(&mut self, id: DisplayId) -> Option<Token> {
        let memory: Arc<Memory> = self.pixels.clone();
        Some(Token::new(
            id,
            self.size,
            self.size.0.saturating_mul(4),
            0,
            memory,
        ))
    }
    fn give_back(&mut self, _: Token) {}
    fn swap(&mut self, _: Token, _: &[Rect]) -> Result<Swapped, SwapError> {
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
    fn sleep(&mut self) {
        self.awake = false;
    }
    fn wake_up(&mut self) -> io::Result<()> {
        if !self.awake {
            self.awake = true;
            self.events.push(Event::Added(ID));
        }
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
}

// A mode change judges the display's grid again. At 640×400 the 8×16
// character cell leaves 80 columns and 25 rows, which gets no note. A new
// mode of 640×392 leaves 24 rows, though the 8×8 cell would leave 49, and
// the log notes it once.
//
// References:
// - ADR-1301 D8: a cell size that leaves fewer than 80x25 cells is a note.
#[test]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
fn a_mode_change_below_80_by_25_is_noted() {
    let _ = logged();
    let (_lp, mut app, _dir) = emoji_seat("mode");
    app.add_video(PathBuf::from("/dev/mem0"), Box::new(Mode::new((640, 400))));
    shown(&mut app);
    let said = turn_until(&mut app, "Display M with backend");
    assert_eq!(app.heads.first().map(|h| h.grid), Some((80, 25)));
    let small = |l: &String| l.contains("most programs expect");
    assert!(!said.iter().any(small), "{said:#?}");

    let video = app.videos.get_mut(Path::new("/dev/mem0")).unwrap();
    let mode = video.as_any().downcast_mut::<Mode>().unwrap();
    mode.size = (640, 392);
    mode.events.push(Event::Redraw(ID));
    app.turn(Instant::now());
    assert_eq!(app.heads.first().map(|h| h.grid), Some((80, 24)));
    let note = words::grid_below("display M", (8, 16), (80, 24), (640, 392));
    let said = logged();
    assert_eq!(said.iter().filter(|l| **l == note).count(), 1, "{said:#?}");
}
