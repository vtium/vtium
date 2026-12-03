//! What a session process does with its console's session that only the
//! session side can do: it makes the session's terminal from the settings
//! record the compositor sends, takes each later record, and runs the
//! console's pty in its own loop. The session process's loop, in the
//! binary, reaches the session through these and through the values that
//! cross the seam, as the compositor does in a vtium that runs as one
//! process.
//!
//! References:
//! - ADR-1400 D4, "One process for each session": a session process holds the console's pty master, parses its output and keeps its terminal.
//! - ADR-1400 D4, the edit of 2026-12-02: the terminal's settings cross from the compositor as one record.

use std::io;
use std::os::fd::OwnedFd;
use std::time::Duration;

use vtium_platform::calloop::LoopHandle;
use vtium_platform::pty::{Pty, Remote, Size};
use vtium_session_protocol as protocol;
use vtium_term::{ClusterWidth, Palette, Rgb, Special};

use super::settings::{Recolor, Scrollback, Settings};
use super::{Clock, Local};
use crate::blink::Blink;

/// The root process, as a session process's pty sees the process that
/// started its session. The root process hangs the session up when its
/// console closes, and a session process signals no process, so the pty
/// asks nothing of it.
struct Root;

impl Remote for Root {
    fn hang_up(&self) {}
}

fn rgb_from(c: protocol::Rgb) -> Rgb {
    Rgb {
        r: c.r,
        g: c.g,
        b: c.b,
    }
}

fn palette_from(p: &protocol::Palette) -> Palette {
    let mut palette = Palette::new(p.colors.map(rgb_from), rgb_from(p.fg), rgb_from(p.bg));
    for (which, c) in Special::ALL.iter().zip(&p.special) {
        palette.set_special(*which, c.map(rgb_from));
    }
    palette
}

impl Settings {
    /// The settings a record carries. The record holds the configuration's
    /// keys: `blink` is both the blink of the cursor a session starts with
    /// and whether blinking text blinks, and the text's timer runs while
    /// `blink` is on and `blink-text` is not `off`.
    pub(crate) fn from_record(record: &protocol::Settings) -> Settings {
        let n = |v: u32| usize::try_from(v).unwrap_or(usize::MAX);
        Settings {
            scrollback: Scrollback {
                cap: n(record.scrollback_cap),
                lines: n(record.scrollback_lines),
                bytes: n(record.scrollback_bytes),
                memory_set: record.scrollback_bytes_set,
            },
            backspace_delete: record.backspace_delete,
            cursor_blink: record.blink,
            blink: Blink::new(record.blink && record.blink_text != protocol::BlinkText::Off),
            blink_full: record.blink_text == protocol::BlinkText::Full,
            palette: palette_from(&record.palette),
            font_ops: record.font_ops,
            window_ops: record.window_ops,
            display_ops: record.display_ops,
            #[cfg(feature = "bidi")]
            text_direction: match record.text_direction {
                protocol::TextDirection::Ltr => vtium_term::TextDirection::Ltr,
                protocol::TextDirection::Rtl => vtium_term::TextDirection::Rtl,
                protocol::TextDirection::Auto => vtium_term::TextDirection::Auto,
            },
            cluster_width: match record.cluster_width {
                protocol::ClusterWidth::Single => ClusterWidth::Single,
                protocol::ClusterWidth::Double => ClusterWidth::Double,
            },
            term: record.term.clone(),
            // the record carries no `smooth-scroll`, so a session process's
            // terminal starts in jump scroll, and the head slides its
            // frames by the head's own key
            #[cfg(feature = "smooth-scroll")]
            smooth_scroll: false,
            sync_timeout: Duration::from_millis(u64::from(record.sync_timeout_ms)),
            #[cfg(feature = "images")]
            image_limits: vtium_image::Limits {
                graphic: (record.graphic_width, record.graphic_height),
                registers: record.registers,
                private_registers: record.private_registers,
            },
        }
    }
}

impl Local {
    /// The session of a session process: a terminal of `grid` made from
    /// `record`, the first settings record the compositor sent, which
    /// reads `clock`, and no program yet.
    pub fn from_record(record: &protocol::Settings, grid: (usize, usize), clock: Clock) -> Local {
        let settings = Settings::from_record(record);
        let mut local = Local::new(settings.terminal(grid, clock));
        local.take_settings(settings, Recolor::Now);
        local
    }

    /// Takes a later settings record, which changes what a reload changes
    /// at once. A palette that changed reaches the colors a running
    /// program draws in as `recolor` says.
    pub fn take_record(&mut self, record: &protocol::Settings, recolor: protocol::Recolor) {
        let recolor = match recolor {
            protocol::Recolor::Now => Recolor::Now,
            protocol::Recolor::Later => Recolor::Later,
        };
        self.take_settings(Settings::from_record(record), recolor);
    }

    /// Runs the console's program on `master`, the pty master the root
    /// process passed, in the loop behind `handle`, where `find` finds
    /// this session in the loop's data. The pty takes `size`, as a pty
    /// taken back after a restart does, so the program draws its screen
    /// again even when the kernel already holds that size: the session
    /// process starts with an empty screen.
    ///
    /// References:
    /// - ADR-1401 D13, item 5: the resize that makes a program redraw.
    pub fn run_on<D: 'static>(
        &mut self,
        master: OwnedFd,
        size: Size,
        handle: &LoopHandle<'static, D>,
        find: impl Fn(&mut D) -> Option<&mut Local> + Clone + 'static,
    ) -> io::Result<()> {
        let mut pty = Pty::passed(master, Box::new(Root))?;
        pty.redraw(size)?;
        pty.insert(handle, move |data: &mut D| find(data)?.watched())?;
        self.set_pty(Some(pty));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record whose every field differs from its default.
    fn record() -> protocol::Settings {
        let palette = protocol::Palette {
            fg: protocol::Rgb { r: 1, g: 2, b: 3 },
            special: [
                Some(protocol::Rgb { r: 4, g: 5, b: 6 }),
                None,
                None,
                None,
                None,
            ],
            ..protocol::Palette::default()
        };
        protocol::Settings {
            scrollback_cap: 500,
            scrollback_lines: 400,
            scrollback_bytes: 1 << 20,
            scrollback_bytes_set: true,
            backspace_delete: true,
            blink: true,
            blink_text: protocol::BlinkText::Full,
            font_ops: true,
            window_ops: true,
            display_ops: true,
            text_direction: protocol::TextDirection::Rtl,
            cluster_width: protocol::ClusterWidth::Single,
            sync_timeout_ms: 300,
            graphic_width: 640,
            graphic_height: 480,
            registers: 256,
            private_registers: false,
            palette,
            term: "vtium-direct".to_owned(),
        }
    }

    // The settings record folds onto vtium's settings field for field, so
    // a session process's terminal takes what the compositor read from
    // vtium.conf.
    //
    // References:
    // - ADR-1400 D4, the edit of 2026-12-02: the settings cross as one record.
    #[test]
    fn a_session_takes_every_field_of_the_settings_record() {
        let s = Settings::from_record(&record());
        assert_eq!(
            s.scrollback,
            Scrollback {
                cap: 500,
                lines: 400,
                bytes: 1 << 20,
                memory_set: true
            }
        );
        assert!(s.backspace_delete && s.cursor_blink && s.blink_full);
        assert_eq!(s.blink, Blink::new(true));
        assert!(s.font_ops && s.window_ops && s.display_ops);
        #[cfg(feature = "bidi")]
        assert_eq!(s.text_direction, vtium_term::TextDirection::Rtl);
        assert_eq!(s.cluster_width, ClusterWidth::Single);
        assert_eq!(s.term, "vtium-direct");
        assert_eq!(s.sync_timeout, Duration::from_millis(300));
        assert_eq!(s.palette.fg(), Rgb { r: 1, g: 2, b: 3 });
        assert_eq!(
            s.palette.special(Special::Cursor),
            Some(Rgb { r: 4, g: 5, b: 6 })
        );
        #[cfg(feature = "images")]
        assert_eq!(
            s.image_limits,
            vtium_image::Limits {
                graphic: (640, 480),
                registers: 256,
                private_registers: false
            }
        );
        // blink-text off stops the text's timer, and blink off stops it
        // too, while the cursor's blink follows blink alone
        let off = |blink, text| {
            Settings::from_record(&protocol::Settings {
                blink,
                blink_text: text,
                ..record()
            })
        };
        assert_eq!(off(true, protocol::BlinkText::Off).blink, Blink::new(false));
        assert!(off(true, protocol::BlinkText::Off).cursor_blink);
        assert_eq!(
            off(false, protocol::BlinkText::Partial).blink,
            Blink::new(false)
        );
        assert!(!off(true, protocol::BlinkText::Partial).blink_full);
    }
}
