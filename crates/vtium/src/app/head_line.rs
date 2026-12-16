//! The head line: one informational log line for a head that names its
//! font set, its character cell, its grid and its palette, as in
//! `display-group console: font set mono, cell 8x16, grid 100x30, palette
//! vga`.
//! vtium logs it once when the head starts, and again whenever any of the
//! four changes. Other log lines name these facts on separate lines and
//! at different times. This one states them together, so a person reading
//! the log, and tier 3's runner of vtium-config's use cases, read the
//! console's own account of what it draws from one line.
//!
//! At the end of each turn vtium compares each head's facts with those it
//! last logged for the head, and logs the line when they differ. So every
//! path that changes a fact, such as a layout, a reload, a switch of the
//! console shown or a program's color, reaches the line without each path
//! having to remember to log it.
//!
//! References:
//! - ADR-1516 D5: the line, its four facts, its words, and `custom` once a program has changed a color.
//! - ADR-1520 D8: the prefix `display-group NAME`, which ADR-1516 D5 writes as `head NAME`.

use vtium_term::{PALETTE_NAMES, Palette};

use super::App;
use crate::config::{Config, keys};
use crate::head::Head;

/// What vtium last logged for a head: the font set's name, the base
/// font's cell in pixels, the grid in columns and rows, the head's
/// configured palette, and whether the shown console draws other colors
/// than that palette.
#[derive(Clone, Debug)]
pub(crate) struct Said {
    font: String,
    cell: (u32, u32),
    grid: (usize, usize),
    palette: Palette,
    custom: bool,
}

impl Said {
    /// What head `head` draws now, with `locale` naming its font set.
    fn of(head: &Head, locale: &str) -> Said {
        let palette = head.palette();
        Said {
            font: head.chosen().name(head.font_size, locale).to_owned(),
            cell: head.cell,
            grid: head.grid,
            palette: palette.clone(),
            custom: head.console.session.palette() != palette,
        }
    }

    /// Whether head `head` still draws what `self` holds, read without
    /// copying the name or the palette, since vtium asks at every turn.
    fn holds(&self, head: &Head, locale: &str) -> bool {
        let palette = head.palette();
        self.cell == head.cell
            && self.grid == head.grid
            && self.font == head.chosen().name(head.font_size, locale)
            && self.palette == *palette
            && self.custom == (head.console.session.palette() != palette)
    }
}

/// The name of the palette that the `palette` key of `config` gives,
/// where that palette draws: a built-in palette's name, `custom` for the
/// colors the `palette-<color>` keys set, or a palette file's name. A
/// palette file that fails, or that no folder holds, draws `instead`, the
/// palette the level below gives, as [`Config::palette_or`] draws it.
/// With no `palette` key the head draws `legacy`.
fn palette_name<'a>(config: &'a Config, instead: Option<&'a Config>) -> &'a str {
    let [legacy, ..] = PALETTE_NAMES;
    match config.text(&keys::PALETTE) {
        None => legacy,
        Some(name)
            if name == vtium_settings::palette::CUSTOM
                || Palette::named(name).is_some()
                || Config::palette_file(name).is_some() =>
        {
            name
        }
        Some(_) => instead.map_or(legacy, |below| palette_name(below, None)),
    }
}

impl App {
    /// Logs the head line for each head whose font set, cell, grid or
    /// palette differs from what vtium last logged for it, and for each
    /// head that has logged none yet. The notice screen, a head with no
    /// name, logs none. The palette reads `custom` while the shown
    /// console draws other colors than the head's configured palette,
    /// which a program does once it changes a color.
    pub(super) fn head_lines(&mut self) {
        for h in 0..self.heads.len() {
            let Some(head) = self.heads.get(h).filter(|head| !head.name().is_empty()) else {
                continue;
            };
            if head
                .said
                .as_ref()
                .is_some_and(|said| said.holds(head, &self.locale))
            {
                continue;
            }
            let now = Said::of(head, &self.locale);
            let palette = match now.custom {
                true => vtium_settings::palette::CUSTOM.to_owned(),
                false => {
                    let config = self.head_config(h);
                    palette_name(&config, Some(&self.config)).to_owned()
                }
            };
            log::info!(
                "{}",
                head_line(head.name(), &now.font, now.cell, now.grid, &palette)
            );
            if let Some(head) = self.heads.get_mut(h) {
                head.said = Some(now);
            }
        }
    }
}

/// The head line: head `head` draws the font set `font` in a character
/// cell of `w` by `h` pixels, at a grid of `cols` columns and `rows` rows,
/// in the palette `palette`. vtium logs the line at info, so no person
/// needs it on screen, and tier 3's runner of vtium-config's use cases
/// reads it. So its form stays as ADR-1516 D5 writes it, and the key
/// `palette` keeps its name there.
fn head_line(
    head: &str,
    font: &str,
    (w, h): (u32, u32),
    (cols, rows): (usize, usize),
    palette: &str,
) -> String {
    format!(
        "display-group {head}: font set {font}, cell {w}x{h}, grid {cols}x{rows}, palette {palette}", // not on screen: an info line that tier 3's runner reads (ADR-1516 D5)
    )
}

#[cfg(test)]
#[expect(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    reason = "a test's clock is the host's, and a test fails by panicking"
)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::Instant;

    use vtium_platform::display::{DisplayId, Event};

    use super::super::tests::{Still, no_fonts, seat, seat_with, shown};
    use super::App;
    use crate::getty::tests::logged;
    use crate::layout::Zoom;
    use crate::scratch::Scratch;
    use crate::{font, helper};

    const ONE_HEAD: &str =
        "version = 1\n[display-group a]\n[rules]\ndisplay connector:mem/A -> a\n";

    /// The head line of head `a`, which draws the built-in font set in
    /// its 8x16 cell, at the grid `grid` in the palette `palette`.
    fn line(grid: (usize, usize), palette: &str) -> String {
        super::head_line("a", crate::font::BUILTIN_NAME, (8, 16), grid, palette)
    }

    // The head line reads as ADR-1516 D5 writes it, which tier 3's runner
    // of vtium-config's use cases reads.
    //
    // References:
    // - ADR-1516 D5: the line's words.
    #[test]
    fn the_head_line_reads_as_its_record_writes_it() {
        assert_eq!(
            super::head_line("console", "mono", (8, 16), (100, 30), "vga"),
            "display-group console: font set mono, cell 8x16, grid 100x30, palette vga"
        );
    }

    /// The head lines logged since the last call.
    fn head_lines() -> Vec<String> {
        logged()
            .into_iter()
            .filter(|l| l.starts_with("display-group a: font set"))
            .collect()
    }

    /// `app` with display A of 320x160 on head `a`, shown.
    fn with_display(app: &mut App) {
        app.add_video(
            PathBuf::from("/dev/mem0"),
            Box::new(Still::new(&[(1, "A")])),
        );
        shown(app);
    }

    /// Feeds `bytes` to the shown console of head `a`, as its program's
    /// output, and runs a turn.
    fn output(app: &mut App, bytes: &[u8]) {
        let head = app.heads.first_mut().unwrap();
        head.console.session.term_mut().terminal.input(bytes);
        app.turn(Instant::now());
    }

    // A head logs one line with its font set, cell, grid and palette when
    // it starts, and nothing more while none of them changes. A program's
    // color makes the palette read `custom`, and a reset of the colors
    // returns it to the palette's name. A display that changes size logs
    // the new grid.
    //
    // References:
    // - ADR-1516 D5: the line, when vtium logs it, and `custom`.
    #[test]
    fn a_head_logs_its_font_set_cell_grid_and_palette_at_its_start_and_at_each_change() {
        let (_lp, mut app) = seat(Some(ONE_HEAD), no_fonts());
        let _ = logged();
        with_display(&mut app);
        assert_eq!(head_lines(), [line((40, 10), "legacy")]);
        app.turn(Instant::now());
        assert_eq!(head_lines(), Vec::<String>::new(), "nothing changed");
        output(&mut app, b"\x1b]4;1;rgb:12/34/56\x1b\\");
        assert_eq!(head_lines(), [line((40, 10), "custom")]);
        output(&mut app, b"\x1b]104\x1b\\");
        assert_eq!(head_lines(), [line((40, 10), "legacy")]);
        let video = app.videos.get_mut(Path::new("/dev/mem0")).unwrap();
        let still = video.as_any().downcast_mut::<Still>().unwrap();
        still.size = (200, 96);
        still.events.push(Event::Redraw(DisplayId(1)));
        app.turn(Instant::now());
        assert_eq!(head_lines(), [line((25, 6), "legacy")]);
    }

    // A zoom doubles the head's cell, and a display of twice the size
    // keeps its grid, so the cell is the only fact of the line that
    // changes. The head logs the line once, with the new cell. A turn
    // after it logs nothing more.
    //
    // References:
    // - ADR-1516 D5: the line, when vtium logs it: a change of the cell.
    #[test]
    fn a_head_logs_its_line_again_when_only_its_cell_changes() {
        let (_lp, mut app) = seat(Some(ONE_HEAD), no_fonts());
        let _ = logged();
        with_display(&mut app);
        assert_eq!(head_lines(), [line((40, 10), "legacy")]);
        // no turn between the zoom and the display's new size, so the
        // zoom's own grid is never logged
        app.zoom(0, Zoom::In);
        let video = app.videos.get_mut(Path::new("/dev/mem0")).unwrap();
        let still = video.as_any().downcast_mut::<Still>().unwrap();
        still.size = (640, 320);
        still.events.push(Event::Redraw(DisplayId(1)));
        app.turn(Instant::now());
        let head = app.heads.first().unwrap();
        let (cell, grid) = (head.cell, head.grid);
        assert_ne!(cell, (8, 16), "the zoom changed the cell");
        assert_eq!(grid, (40, 10), "the grid is as it was");
        let want = super::head_line("a", crate::font::BUILTIN_NAME, cell, grid, "legacy");
        assert_eq!(head_lines(), [want], "the new cell, once");
        app.turn(Instant::now());
        assert_eq!(head_lines(), Vec::<String>::new(), "nothing changed");
    }

    // A program's OSC 50 switches the head to another font set, and the
    // head logs the line again with the set's name. A turn after it logs
    // nothing more.
    //
    // References:
    // - ADR-1516 D5: the line, when vtium logs it: a change of the font set.
    #[test]
    fn a_head_logs_its_line_again_when_its_font_set_changes() {
        let dir = Scratch::new("head-line-font-set");
        std::fs::write(dir.join("t.vtfrit"), "source=kbd:x\n").unwrap();
        let fonts = font::Sources {
            frits: dir.to_path_buf(),
            trust: font::trust().below(&dir),
            helper: Some(helper::Command {
                program: helper::stand_in_shell().to_path_buf(),
                args: vec!["-c".into(), "exec sleep 30".into()],
                account: None,
            }),
        };
        let (_lp, mut app) = seat_with(
            &["--font-size=16", "--allow-font-ops"],
            Some(ONE_HEAD),
            fonts,
        );
        let _ = logged();
        with_display(&mut app);
        assert_eq!(head_lines(), [line((40, 10), "legacy")]);
        output(&mut app, b"\x1b]50;t\x07");
        let head = app.heads.first().unwrap();
        let (cell, grid) = (head.cell, head.grid);
        let want = super::head_line("a", "t", cell, grid, "legacy");
        assert_eq!(head_lines(), [want], "the new font set, once");
        app.turn(Instant::now());
        assert_eq!(head_lines(), Vec::<String>::new(), "nothing changed");
    }

    // The palette is named as the `palette` key names it, and a palette
    // file that no folder holds draws the level below, `legacy`, which
    // the line names.
    //
    // References:
    // - ADR-1516 D5: the palette the line names.
    #[test]
    fn the_head_line_names_the_palette_the_head_draws() {
        for (palette, named) in [("nord", "nord"), ("no-such-scheme", "legacy")] {
            let option = format!("--palette={palette}");
            let (_lp, mut app) =
                seat_with(&["--font-size=16", &option], Some(ONE_HEAD), no_fonts());
            let _ = logged();
            with_display(&mut app);
            assert_eq!(head_lines(), [line((40, 10), named)], "{option}");
        }
    }
}
