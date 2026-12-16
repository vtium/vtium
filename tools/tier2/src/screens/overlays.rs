//! vtium's own drawing over a frame: the on-screen display, the notices
//! and the panic screen, each at the operator's two display sizes, the
//! notices alone on the boot display, and the on-screen display and a
//! notice in each of the example configuration's other color schemes.
//!
//! References:
//! - ADR-1401 D5: the on-screen display, which shows the active head.
//! - ADR-1401 D7: the notices of an invalid configuration, and the panic
//!   screen.
//! - ADR-1401 D9: the guards against lockout and their notices.
//! - ADR-1401 D12: the label `identify` shows on each display.

use vtium::config::keys::{self, Scheme};
use vtium_render::Mark;

use super::Case;
use crate::draw::{Alone, FontKind, Overlay, Screen, Words};
use crate::notices;

/// A shell session beneath the on-screen display (ADR-1401 D5,
/// vtium/vtium#169).
const OSD_SHELL: &[u8] = concat!(
    "desk login: pi\r\n",
    "Password:\r\n",
    "pi@desk:~$ ls\r\n",
    "\x1b[1;34mbin\x1b[0m  notes.txt  \x1b[1;32mrun.sh\x1b[0m\r\n",
    "pi@desk:~$ ",
)
.as_bytes();

/// The same shell session on a light terminal, OSC 11's white behind
/// OSC 10's dark grey, for the light color scheme (ADR-1401 D5).
const OSD_SHELL_LIGHT: &[u8] = concat!(
    "\x1b]10;rgb:1f/29/33\x1b\\\x1b]11;rgb:ff/ff/ff\x1b\\",
    "desk login: pi\r\n",
    "Password:\r\n",
    "pi@desk:~$ ls\r\n",
    "\x1b[1;34mbin\x1b[0m  notes.txt  \x1b[1;32mrun.sh\x1b[0m\r\n",
    "pi@desk:~$ ",
)
.as_bytes();

/// A longer shell session for the overlay screens at their two display
/// sizes, so text shows beneath the tallest box and below it.
const OVERLAY_SHELL: &[u8] = concat!(
    "desk login: pi\r\n",
    "Password:\r\n",
    "Last login: Fri Oct 30 21:14:02 on tty2\r\n",
    "pi@desk:~$ ls\r\n",
    "\x1b[1;34mbin\x1b[0m  notes.txt  \x1b[1;32mrun.sh\x1b[0m\r\n",
    "pi@desk:~$ cat notes.txt\r\n",
    "buy milk\r\n",
    "call the plumber about the kitchen tap\r\n",
    "\x1b[31mback up the laptop\x1b[0m before friday\r\n",
    "pi@desk:~$ uname -sr\r\n",
    "Linux 7.2.11-arch1-1\r\n",
    "pi@desk:~$ ",
)
.as_bytes();

/// The overlay screens' two displays (ADR-1401 D5, D7): the operator's
/// small panel, 800x480 in unifont's 8x16 cells, 100 by 30; and a large
/// display in the 24x54 cell of the operator's 7680x2160 one, as its top
/// band where the bars are: 3840x540, 160 by 10 cells, which keeps a large
/// baseline small. Each glyph is unifont's tripled on its cell's bottom rows,
/// as vtium-config places a bitmap font in a larger cell.
const fn small(name: &'static str, desc: &'static str, overlay: Overlay) -> Case {
    Case {
        screen: Screen {
            overlay: Some(overlay),
            ..Screen::new(name, desc, OVERLAY_SHELL, 100, 30)
        },
    }
}

const fn large(name: &'static str, desc: &'static str, overlay: Overlay) -> Case {
    Case {
        screen: Screen {
            font: FontKind::Frit {
                builtin: "unifont",
                width: 24,
                height: 54,
            },
            overlay: Some(overlay),
            ..Screen::new(name, desc, OVERLAY_SHELL, 160, 10)
        },
    }
}

/// The screen the display guard lights for a notice alone (ADR-1401 D7,
/// D9): no session behind it and no cursor, so the terminal draws nothing
/// beneath the notice.
const BLANK: &[u8] = b"\x1b[?25l";

/// The notice `words` alone on the blank screen of the small display,
/// 800x480 as 100 by 30 cells.
const fn alone_small(name: &'static str, desc: &'static str, alone: Alone) -> Case {
    Case {
        screen: Screen {
            alone: Some(alone),
            ..Screen::new(name, desc, BLANK, 100, 30)
        },
    }
}

/// The notice `words` alone on the blank screen of the large display's
/// top band, 3840x540 as 160 by 10 cells of 24x54.
const fn alone_large(name: &'static str, desc: &'static str, alone: Alone) -> Case {
    Case {
        screen: Screen {
            font: FontKind::Frit {
                builtin: "unifont",
                width: 24,
                height: 54,
            },
            alone: Some(alone),
            ..Screen::new(name, desc, BLANK, 160, 10)
        },
    }
}

/// One of the example configuration's other color schemes (ADR-1401 D5)
/// on `overlay`, over the shell session `bytes` in unifont, 100 by 8
/// cells: the width of the operator's small panel and the top of it,
/// where the bars are.
const fn scheme(
    name: &'static str,
    desc: &'static str,
    bytes: &'static [u8],
    overlay: Overlay,
    scheme: &'static Scheme,
) -> Case {
    Case {
        screen: Screen {
            overlay: Some(Overlay {
                scheme: Some(scheme),
                ..overlay
            }),
            ..Screen::new(name, desc, bytes, 100, 8)
        },
    }
}

/// An overlay of `notices` alone.
pub(super) const fn shown(notices: &'static [Words]) -> Overlay {
    Overlay {
        line: None,
        notices,
        mark: None,
        scheme: None,
    }
}

const OSD_FULL: Overlay = Overlay {
    line: Some(notices::osd_active),
    notices: &[],
    mark: None,
    scheme: None,
};

const IDENTIFY_FULL: Overlay = Overlay {
    line: Some(notices::identify_full),
    ..OSD_FULL
};

const OSD_FULL_OTHER: Overlay = Overlay {
    line: Some(notices::osd_other),
    ..OSD_FULL
};

const OSD_MINIMAL: Overlay = Overlay {
    line: None,
    notices: &[],
    mark: Some(Mark::Focus),
    scheme: None,
};

const OSD_MINIMAL_OTHER: Overlay = Overlay {
    mark: Some(Mark::NoFocus),
    ..OSD_MINIMAL
};

const OSD_FULL_NOTICE: Overlay = Overlay {
    notices: &[notices::no_keyboard],
    ..OSD_FULL
};

const OSD_MINIMAL_NOTICE: Overlay = Overlay {
    notices: &[notices::no_keyboard],
    ..OSD_MINIMAL
};

/// The four notices a head shows at most, those `NOTICES_MAX` names.
const FOUR: &[Words] = &[
    notices::head_file_one_error,
    notices::no_keyboard,
    notices::anti_lockout,
    notices::rescue,
];

const NO_KEYBOARD_DESC: &str = "vtium's notice that the start found no keyboard (ADR-1401 D8), over a shell session. Correct: the notice on one line, saying no keyboard was found and to plug one in, in a pale red box with a dark red edge across the top, the width of the display, its text dark, its first letter half a cell in from the edge; the session's first row hidden behind the box; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const ANTI_LOCKOUT_DESC: &str = "vtium's notice that the anti-lockout guard sent every keyboard to the head desk (ADR-1401 D9), over a shell session. Correct: the notice saying every keyboard now goes to desk and no keyboard reached a screen that is on, then that a keyboard is sent elsewhere by changing its rule in /etc/vtium/vtium.conf and restarting vtium or rebooting, wrapped at a space where it is wider than the box, in the notices' pale red box with a dark red edge across the top, the width of the display, its text dark; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const RESCUE_DESC: &str = "vtium's notice that the rescue key moved the keyboard at /dev/input/event3 while desk is the active head (ADR-1401 D9), over a shell session. Correct: the notice saying the rescue key sent the keyboard's device to desk, the active screen, until the next boot, then that a rule for the keyboard in /etc/vtium/vtium.conf keeps the keyboard on desk, in the notices' pale red box with a dark red edge across the top, the width of the display, its text dark, wrapped at a space onto a second line where it is wider than the box; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const RESCUE_NO_HEAD_DESC: &str = "vtium's notice that the rescue key moved the keyboard at /dev/input/event3 while no head is active (ADR-1401 D9), over a shell session. Correct: the notice saying the rescue key sent the keyboard's device to the active screen until the next boot and that no screen is active, then to press Ctrl+Super+↑ to choose a screen, in the notices' pale red box with a dark red edge across the top, wrapped at a space onto a second line where it is wider than the box; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const ONESHOT_DESC: &str = "vtium's notice that the head's session ended under `oneshot` and that vtium does not start it again (vtium/vtium#156), over the session's last screen. Correct: the notice saying the session ended and vtium does not start the session again, then to press Ctrl+Super+↑ to switch to another screen, in the notices' pale red box with a dark red edge across the top, the width of the display, its text dark, wrapped at a space where it is wider than the box; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const TRIAL_DESC: &str = "vtium's countdown notice of a trial of a new configuration (ADR-1401 D12), 7 seconds before the trial goes back, over a shell session; every head shows it on every lit display while the count runs, above anything else it shows. Correct: the notice on one line, saying a live trial of a new configuration runs, to press k to keep the configuration or any other key to go back, and that vtium goes back in 7 s, in the notices' pale red box with a dark red edge across the top, the width of the display, its text dark, its first letter half a cell in from the edge; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const NO_CONSOLE_OPENED_DESC: &str = "vtium's notice that a console the open chord opened did not open, because its login could not start (ADR-1401 D5), a notice of a problem that shows at every level of `osd` but `silent`, over a shell session. Correct: the notice `Console not opened: login could not start.` on one line, in the notices' pale red box with a dark red edge across the top, the width of the display, its text dark, its first letter half a cell in from the edge; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const HEAD_FILE_DESC: &str = "vtium's notice of partly broken sections of vtium.conf (ADR-1401 D7, ADR-1403 D3): its rule on line 4 names the head `desc`, which the file does not declare, so that rule alone is dropped. Correct: two lines in the notices' pale red box with a dark red edge across the top, the console line `vtium.conf contains errors. vtium is using only the valid parts of the file.`, naming no error, since the log keeps the errors, then its next step, `To see why, run vtium check-config /etc/vtium/vtium.conf.`; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const HEAD_FILE_TWO_DESC: &str = "vtium's notice of broken sections of vtium.conf under the open policy (ADR-1401 D7, ADR-1403 D3): a key the head section does not take on line 3 drops the head, and with it every rule naming it, so nothing usable survives and the shipped rules run. Correct: two lines in the notices' pale red box with a dark red edge across the top, the console line `vtium.conf not used: running the built-in configuration.`, naming no error, then its next step, `To see why, run vtium check-config /etc/vtium/vtium.conf.`; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const PANIC_DESC: &str = "vtium's panic screen (ADR-1401 D7): the sections of a closed vtium.conf have four errors and no head survives them, so vtium runs nothing and shows this on the boot display for as long as it runs, with no session behind it. Correct: one pale red box with a dark red edge across the top of an otherwise empty screen, holding, each on a line of its own and wrapped at a space where it is wider than the box, `vtium.conf has errors and counts as closed: all input is off.`; that the errors in /etc/vtium/vtium.conf leave no head that can run; the file's first three errors, on lines 4, 5 and 7, each starting with the file and its line; `More errors: 1`; and last, that nothing on this console takes input and to run vtium check-config /etc/vtium/vtium.conf over ssh or from other boot media for the full report; and below the box, the screen's background and nothing else.";

const PANIC_SMALL_DESC: &str = "vtium's panic screen (ADR-1401 D7) on minspec's 320x240 display floor, in unifont as 40 by 15 cells, too small for the whole report. Correct: the box keeps the report's first two lines, `vtium.conf has errors and counts as closed: all input is off.` and that the errors in /etc/vtium/vtium.conf leave no head that can run, and its last, that nothing on this console takes input and to run vtium check-config /etc/vtium/vtium.conf over ssh or from other boot media for the full report, each wrapped at a space; between them, the file's first error, on line 4, then `More errors: 3`, which counts the two errors the screen has no room for and the one past the three it lists, so no error goes uncounted and no line is cut; below the box, the screen's background and nothing else.";

const PANIC_800X480_DESC: &str = "vtium's panic screen (ADR-1401 D7) in a build without image support, on 800x480 as 100 by 30 cells of unifont's 8x16: the sections of a closed vtium.conf have four errors and no head survives them, so vtium runs nothing and shows this on the boot display for as long as it runs, with no session behind it. Correct: one pale red box with a dark red edge across the top of an otherwise empty screen; in its top left, the maintainer's drawing of a panicked Tux in a monitor, 32 columns by 20 rows of 7-bit ASCII in the box's dark text color; two empty columns, then, each on a line of its own and wrapped at a space in the remaining 64 columns, `vtium.conf has errors and counts as closed: all input is off.`; that the errors in /etc/vtium/vtium.conf leave no head that can run; the file's first three errors, on lines 4, 5 and 7, each starting with the file and its line; `More errors: 1`; and last, that this console takes no input and to run vtium check-config /etc/vtium/vtium.conf over ssh or from other boot media for the full report; the box as tall as the drawing; below the box, the screen's background and nothing else.";

const PANIC_80X25_DESC: &str = "vtium's panic screen (ADR-1401 D7) in a build without image support, on an 80x25 screen of unifont's 8x16 cells, 640x400: the panic-800x480 screen's report, three errors listed and `More errors: 1`, with the maintainer's drawing of a panicked Tux in a monitor beside it. Correct: one pale red box with a dark red edge across the top of an otherwise empty screen; in its top left, the drawing in 7-bit ASCII, 32 columns by 20 rows, in the box's dark text color: sparks `\\|/` and `-o-` at the top corners, the monitor with Tux inside it, eyes `o_O` and an open mouth, arms raised, and a keyboard below; two empty columns, then the report's text, left-aligned in the remaining 44 columns from the box's first row, every line whole, each wrapped at a space; the box as tall as the taller of the drawing and the text; below the box, the screen's background and nothing else.";

const PANIC_40X25_DESC: &str = "vtium's panic screen (ADR-1401 D7) in a build without image support, on a 40x25 screen of unifont's 8x16 cells, 320x400, for a closed vtium.conf with one error. Correct: one pale red box with a dark red edge across the top; at its top, centered, the small drawing, 21 columns by 10 rows of 7-bit ASCII: the monitor cropped from the full drawing, Tux inside it with eyes `o_O`, no sparks and no keyboard; an empty row; then the report from the box's left: `vtium.conf has errors and counts as closed: all input is off.`, that no display group can run because of the errors in /etc/vtium/vtium.conf, the file's one error on line 4, and the next step naming vtium check-config, every line whole, each wrapped at a space; below the box, the screen's background and nothing else.";

const PANIC_IMAGES_80X25_DESC: &str = "vtium's panic screen (ADR-1401 D7) in a build with image support, on the panic-640x400 screen: the maintainer's 80x80 sprite of a panicked Tux in a monitor in place of the drawing in text, each of its pixels a sharp 3x3 square, 240x240, in its six colors: black, white, gray, beak orange, mouth dark red and tongue pink. Correct: the sprite's black square at the box's top left, inside the edge and the inset; its 30 by 15 cells, then two empty columns, then the report's text, every line whole, in the remaining 46 columns; the box as tall as the taller of the text and the sprite; below the box, the screen's background and nothing else.";

const PANIC_IMAGES_40X25_DESC: &str = "vtium's panic screen (ADR-1401 D7) in a build with image support, on the panic-one-320x400 screen: in place of the small drawing, the sprite cropped to its monitor, x 15 to 64 and y 6 to 49 of the sprite, 50×44 pixels, as the small drawing is the monitor cropped from the full one. The crop is the monitor's white bezel and its screen, with Tux inside, and the black background in the four corners outside the rounded bezel. It shows no arm, spark, stand or keyboard. Correct: the crop with each of its pixels a sharp 3×3 square, 150×132, centered across the box at its top in the 19 by 9 cells it takes; an empty row; then the report with its one error, every line whole; below the box, the screen's background and nothing else.";

const ALONE_PARTLY_DESC: &str = "vtium's notice of partly broken sections of vtium.conf, alone on the boot display (ADR-1401 D7, D9, ADR-1403 D3): under the closed policy the heads that survive have no display lit, so the display guard lights the boot display for the start's notice alone, with no session behind it, until a head lights. Correct: one pale red box with a dark red edge across the top of an otherwise empty screen, holding `vtium.conf contains errors. vtium is using only the valid parts of the file.` and, on the next line, `To see why, run vtium check-config /etc/vtium/vtium.conf.`; below the box, the screen's background and nothing else.";

const ALONE_STOPPED_DESC: &str = "vtium's notice that a crash loop stopped every head under the closed policy, alone on the boot display (ADR-1401 D1): a session kept ending as soon as it started, so vtium hung every session up and holds its VT with this notice for as long as it runs, with no session behind it. Correct: one pale red box with a dark red edge across the top of an otherwise empty screen, holding the notice that all screens stopped because a session ended each time that it started, and that no screen here takes input, then to fix the login command in /etc/vtium/vtium.conf and restart vtium or reboot, wrapped at a space where it is wider than the box; below the box, the screen's background and nothing else.";

const OSD_FULL_DESC: &str = "vtium's on-screen display under `osd = full` on the active head, alone (ADR-1401 D5, vtium/vtium#169). Correct: a dark box with a grey edge across the top, the width of the display, holding `● desk · console 2 of 3` in light text, its first letter half a cell in from the edge, the filled dot meaning desk is the active head; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const IDENTIFY_FULL_DESC: &str = "The label `identify` shows on a display of the head desk under `osd = full` (ADR-1401 D12): the display's label from vtium.conf's `[labels]`, then the head that holds it, above the on-screen display's line. Correct: a dark box with a grey edge across the top, the width of the display, in the on-screen display's colors, holding `Left monitor · desk` on its first line and `● desk · console 2 of 3` on the line beneath, both in light text, each first letter half a cell in from the edge; the rows just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const OSD_FULL_OTHER_DESC: &str = "vtium's on-screen display under `osd = full` on a head that is not the active one (ADR-1401 D5, vtium/vtium#169). Correct: a dark box with a grey edge across the top, the width of the display, holding `○ side · console 1 of 1` in light text, the hollow dot meaning side is not the active head; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const OSD_MINIMAL_DESC: &str = "vtium's on-screen display under `osd = minimal`, the default, on the active head (ADR-1401 D5, vtium/vtium#169). Correct: the session as the terminal drew it, and a filled circle in the top-right cell, light on the on-screen display's dark grey; every other cell untouched.";

const OSD_MINIMAL_OTHER_DESC: &str = "vtium's on-screen display under `osd = minimal` on a head that is not the active one (ADR-1401 D5, vtium/vtium#169). Correct: the session as the terminal drew it, and a hollow circle in the top-right cell, light on the on-screen display's dark grey; every other cell untouched.";

const OSD_FULL_NOTICE_DESC: &str = "vtium's on-screen display under `osd = full` sharing its box with the notice that no keyboard was found (ADR-1401 D5, D7). Correct: one box across the top in the notices' colors, pale red with a dark red edge and dark text, since a notice is in it: `● desk · console 2 of 3` on its first line and the notice on the line beneath; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const OSD_MINIMAL_NOTICE_DESC: &str = "vtium's on-screen display under `osd = minimal`, the default, with the notice that no keyboard was found, as a head shows them at the start (ADR-1401 D5, D7). Correct: the notice in the notices' pale red box with a dark red edge across the top, and the filled circle drawn over the top-right cell, at the box's top right, the notice's line ending before that cell; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

const NOTICES_FOUR_DESC: &str = "Four notices at once, the most a head shows (ADR-1401 D7): one error in vtium.conf's sections, no keyboard found, the anti-lockout guard and the rescue key, oldest first. Correct: one pale red box with a dark red edge across the top holding the four, the two lines of the error's notice first, its console line and its next step, each notice starting on a line of its own and wrapping at a space where it is wider than the box; the box as tall as the lines it holds; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.";

/// vtium's own drawing over a frame: its on-screen display, its notices
/// and its panic screen at two display sizes (ADR-1401 D5, D7), and the
/// example configuration's other color schemes.
pub(super) const OVERLAY_CASES: &[Case] = &[
    Case {
        screen: Screen {
            overlay: Some(Overlay {
                line: Some(notices::osd_active),
                notices: &[],
                mark: None,
                scheme: None,
            }),
            ..Screen::new(
                "osd-full",
                "vtium's on-screen display under `osd = full` over a shell session, in unifont, 40 by 6 cells (ADR-1401 D5, vtium/vtium#169). Correct: a dark box with a grey edge across the top, the width of the display, holding `● desk · console 2 of 3` in light text, its first letter half a cell in from the edge, the filled dot meaning desk is the active head; the session's first row covered by the box and its second row partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them.",
                OSD_SHELL,
                40,
                6,
            )
        },
    },
    Case {
        screen: Screen {
            overlay: Some(Overlay {
                line: None,
                notices: &[],
                mark: Some(Mark::Focus),
                scheme: None,
            }),
            ..Screen::new(
                "osd-minimal",
                "vtium's on-screen display under `osd = minimal`, the default, over the same shell session (ADR-1401 D5, vtium/vtium#169). Correct: the session as the terminal drew it, and a filled circle in the top-right cell, light on the on-screen display's dark grey and cut at the cell's right edge, meaning this head is the active head; every other cell untouched.",
                OSD_SHELL,
                40,
                6,
            )
        },
    },
    small(
        "notice-no-keyboard-800x480",
        NO_KEYBOARD_DESC,
        shown(&[notices::no_keyboard]),
    ),
    small(
        "notice-anti-lockout-800x480",
        ANTI_LOCKOUT_DESC,
        shown(&[notices::anti_lockout]),
    ),
    small(
        "notice-rescue-800x480",
        RESCUE_DESC,
        shown(&[notices::rescue]),
    ),
    small(
        "notice-rescue-no-head-800x480",
        RESCUE_NO_HEAD_DESC,
        shown(&[notices::rescue_no_head]),
    ),
    small(
        "notice-oneshot-800x480",
        ONESHOT_DESC,
        shown(&[notices::oneshot]),
    ),
    small("notice-trial-800x480", TRIAL_DESC, shown(&[notices::trial])),
    small(
        "notice-no-console-opened-800x480",
        NO_CONSOLE_OPENED_DESC,
        shown(&[notices::no_console_opened]),
    ),
    small(
        "notice-head-file-800x480",
        HEAD_FILE_DESC,
        shown(&[notices::head_file_one_error]),
    ),
    small(
        "notice-head-file-two-800x480",
        HEAD_FILE_TWO_DESC,
        shown(&[notices::head_file_two_errors]),
    ),
    small("osd-full-800x480", OSD_FULL_DESC, OSD_FULL),
    small("identify-full-800x480", IDENTIFY_FULL_DESC, IDENTIFY_FULL),
    small(
        "osd-full-other-800x480",
        OSD_FULL_OTHER_DESC,
        OSD_FULL_OTHER,
    ),
    small("osd-minimal-800x480", OSD_MINIMAL_DESC, OSD_MINIMAL),
    small(
        "osd-minimal-other-800x480",
        OSD_MINIMAL_OTHER_DESC,
        OSD_MINIMAL_OTHER,
    ),
    small(
        "osd-full-notice-800x480",
        OSD_FULL_NOTICE_DESC,
        OSD_FULL_NOTICE,
    ),
    small(
        "osd-minimal-notice-800x480",
        OSD_MINIMAL_NOTICE_DESC,
        OSD_MINIMAL_NOTICE,
    ),
    small("notices-four-800x480", NOTICES_FOUR_DESC, shown(FOUR)),
    alone_small("panic-800x480", PANIC_800X480_DESC, notices::panic_screen),
    alone_small(
        "notice-alone-partly-800x480",
        ALONE_PARTLY_DESC,
        notices::partly,
    ),
    alone_small(
        "notice-alone-stopped-800x480",
        ALONE_STOPPED_DESC,
        notices::stopped,
    ),
    large(
        "notice-no-keyboard-3840x540",
        NO_KEYBOARD_DESC,
        shown(&[notices::no_keyboard]),
    ),
    large(
        "notice-anti-lockout-3840x540",
        ANTI_LOCKOUT_DESC,
        shown(&[notices::anti_lockout]),
    ),
    large(
        "notice-rescue-3840x540",
        RESCUE_DESC,
        shown(&[notices::rescue]),
    ),
    large(
        "notice-rescue-no-head-3840x540",
        RESCUE_NO_HEAD_DESC,
        shown(&[notices::rescue_no_head]),
    ),
    large(
        "notice-oneshot-3840x540",
        ONESHOT_DESC,
        shown(&[notices::oneshot]),
    ),
    large(
        "notice-no-console-opened-3840x540",
        NO_CONSOLE_OPENED_DESC,
        shown(&[notices::no_console_opened]),
    ),
    large(
        "notice-head-file-3840x540",
        HEAD_FILE_DESC,
        shown(&[notices::head_file_one_error]),
    ),
    large(
        "notice-head-file-two-3840x540",
        HEAD_FILE_TWO_DESC,
        shown(&[notices::head_file_two_errors]),
    ),
    large("osd-full-3840x540", OSD_FULL_DESC, OSD_FULL),
    large(
        "osd-full-other-3840x540",
        OSD_FULL_OTHER_DESC,
        OSD_FULL_OTHER,
    ),
    large("osd-minimal-3840x540", OSD_MINIMAL_DESC, OSD_MINIMAL),
    large(
        "osd-minimal-other-3840x540",
        OSD_MINIMAL_OTHER_DESC,
        OSD_MINIMAL_OTHER,
    ),
    large(
        "osd-full-notice-3840x540",
        OSD_FULL_NOTICE_DESC,
        OSD_FULL_NOTICE,
    ),
    large(
        "osd-minimal-notice-3840x540",
        OSD_MINIMAL_NOTICE_DESC,
        OSD_MINIMAL_NOTICE,
    ),
    large("notices-four-3840x540", NOTICES_FOUR_DESC, shown(FOUR)),
    alone_large("panic-3840x540", PANIC_DESC, notices::panic_screen),
    alone_large(
        "notice-alone-partly-3840x540",
        ALONE_PARTLY_DESC,
        notices::partly,
    ),
    alone_large(
        "notice-alone-stopped-3840x540",
        ALONE_STOPPED_DESC,
        notices::stopped,
    ),
    Case {
        screen: Screen {
            alone: Some(notices::panic_screen),
            ..Screen::new("panic-320x240", PANIC_SMALL_DESC, BLANK, 40, 15)
        },
    },
    Case {
        screen: Screen {
            alone: Some(notices::panic_screen),
            ..Screen::new("panic-640x400", PANIC_80X25_DESC, BLANK, 80, 25)
        },
    },
    Case {
        screen: Screen {
            alone: Some(notices::panic_one_screen),
            ..Screen::new("panic-one-320x400", PANIC_40X25_DESC, BLANK, 40, 25)
        },
    },
    Case {
        screen: Screen {
            alone: Some(notices::panic_images_screen),
            ..Screen::new(
                "panic-images-640x400",
                PANIC_IMAGES_80X25_DESC,
                BLANK,
                80,
                25,
            )
        },
    },
    Case {
        screen: Screen {
            alone: Some(notices::panic_images_one_screen),
            ..Screen::new(
                "panic-images-one-320x400",
                PANIC_IMAGES_40X25_DESC,
                BLANK,
                40,
                25,
            )
        },
    },
    scheme(
        "scheme-light-notice",
        "The example configuration's `light` color scheme (ADR-1401 D5) on the notice that no keyboard was found, with the on-screen display's dot under `osd = minimal`, over a shell session on a light terminal, OSC 11's white behind OSC 10's dark grey. Correct: a dark red `#991b1b` box with a darker `#450a0a` edge across the top, the width of the display, holding the notice in white `#ffffff`; the filled circle in dark `#1f2933` on pale grey `#f3f4f6` over the top-right cell, at the box's top right; the row just below the box partly covered, on purpose, since the box is painted over the terminal's text and is not a whole number of rows tall; and the rows below it as the terminal drew them, dark on white.",
        OSD_SHELL_LIGHT,
        OSD_MINIMAL_NOTICE,
        &keys::LIGHT,
    ),
    scheme(
        "scheme-light-osd",
        "The example configuration's `light` color scheme (ADR-1401 D5) on the on-screen display's line under `osd = full`, over the same session on a light terminal. Correct: a pale grey `#f3f4f6` box with a grey `#9ca3af` edge across the top, the width of the display, holding `● desk · console 2 of 3` in dark `#1f2933`; the row just below the box partly covered, on purpose; and the rows below it as the terminal drew them, dark on white.",
        OSD_SHELL_LIGHT,
        OSD_FULL,
        &keys::LIGHT,
    ),
    scheme(
        "scheme-dark-notice",
        "The example configuration's `dark` color scheme (ADR-1401 D5) on the notice that no keyboard was found, with the on-screen display's dot under `osd = minimal`, over a shell session. Correct: a red `#b91c1c` box with a light red `#f87171` edge across the top, the width of the display, holding the notice in pale `#fee2e2`; the filled circle in light grey `#d1d5db` on near black `#111827` over the top-right cell, at the box's top right; the row just below the box partly covered, on purpose; and the rows below it as the terminal drew them.",
        OSD_SHELL,
        OSD_MINIMAL_NOTICE,
        &keys::DARK,
    ),
    scheme(
        "scheme-dark-osd",
        "The example configuration's `dark` color scheme (ADR-1401 D5) on the on-screen display's line under `osd = full`, over a shell session. Correct: a near black `#111827` box with a grey `#4b5563` edge across the top, the width of the display, holding `● desk · console 2 of 3` in light grey `#d1d5db`; the row just below the box partly covered, on purpose; and the rows below it as the terminal drew them.",
        OSD_SHELL,
        OSD_FULL,
        &keys::DARK,
    ),
    scheme(
        "scheme-color-blind-safe-notice",
        "The example configuration's `color-blind-safe` color scheme (ADR-1401 D5) on the notice that no keyboard was found, with the on-screen display's dot under `osd = minimal`, over a shell session. Correct: a bright orange `#ffb000` box with a darker orange `#fe6100` edge across the top, the width of the display, holding the notice in near black `#1c1917`; the filled circle in near white `#eef2ff` on dark blue `#0b2a5b` over the top-right cell, at the box's top right; the row just below the box partly covered, on purpose; and the rows below it as the terminal drew them.",
        OSD_SHELL,
        OSD_MINIMAL_NOTICE,
        &keys::COLOR_BLIND_SAFE,
    ),
    scheme(
        "scheme-color-blind-safe-osd",
        "The example configuration's `color-blind-safe` color scheme (ADR-1401 D5) on the on-screen display's line under `osd = full`, over a shell session. Correct: a dark blue `#0b2a5b` box with a blue `#648fff` edge across the top, the width of the display, holding `● desk · console 2 of 3` in near white `#eef2ff`; the row just below the box partly covered, on purpose; and the rows below it as the terminal drew them.",
        OSD_SHELL,
        OSD_FULL,
        &keys::COLOR_BLIND_SAFE,
    ),
];
