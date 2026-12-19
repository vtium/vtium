//! vtium-config's text screens drawn as a vtium console shows them. A
//! baseline of the TUI is text: its screen's rows, and in a snapshot a grid
//! under `-- attributes without color --` that gives each cell's bold,
//! underline and reverse video. A snapshot may hold several screens, each
//! after a line that starts with `== ` and says which machine and size it
//! is. Each screen becomes the bytes that draw it, those attributes as SGR,
//! and goes through vtium-term and vtium-render in unifont, as tier 2 draws
//! its screens, into a picture of one image pixel per screen pixel. The
//! baselines keep no colour, so the screens are drawn without colour.
//!
//! References:
//! - ADR-1206 D5: the TUI's screens are text snapshots.
//! - ADR-1206 D10: each screen at 100×30 and 80×25, readable without color.

use unicode_width::UnicodeWidthChar;
use vtium_tier2::draw::{Screen, draw};

use crate::Pixels;

/// The line that starts a screen's attribute grid.
const ATTRIBUTES: &str = "-- attributes without color --";

/// One screen of a text baseline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextScreen {
    /// The line that named it, without `== `, or empty for a file of one
    /// screen.
    pub caption: String,
    pub rows: Vec<String>,
    /// One letter a cell: `.` plain, `b` bold, `u` underline, `r` reverse,
    /// `B` bold and underline, `R` bold and reverse, `U` underline and
    /// reverse, `X` all three.
    pub attributes: Vec<String>,
    /// The grid's size: the size its caption or the file's name gives, or
    /// else its widest row and its row count.
    pub cols: usize,
    pub lines: usize,
}

/// The screens of the text baseline `text`, whose path is `path`.
pub fn parse(path: &str, text: &str) -> Vec<TextScreen> {
    let mut screens: Vec<(String, Vec<String>, Vec<String>)> = Vec::new();
    let mut in_grid = false;
    for line in text.lines() {
        if let Some(caption) = line.strip_prefix("== ") {
            let caption = caption.trim_end_matches(" ==").trim();
            screens.push((caption.to_string(), Vec::new(), Vec::new()));
            in_grid = false;
            continue;
        }
        if screens.is_empty() {
            screens.push((String::new(), Vec::new(), Vec::new()));
        }
        let Some(last) = screens.last_mut() else {
            continue;
        };
        if line == ATTRIBUTES {
            in_grid = true;
        } else if in_grid {
            last.2.push(line.to_string());
        } else {
            last.1.push(line.to_string());
        }
    }
    let file_size = size_in(path.rsplit('/').next().unwrap_or(path));
    screens
        .into_iter()
        .map(|(caption, rows, attributes)| {
            let widest = rows
                .iter()
                .chain(&attributes)
                .map(|r| width(r))
                .max()
                .unwrap_or(0);
            let (cols, lines) = size_in(&caption)
                .or(file_size)
                .filter(|&(c, l)| c >= widest && l >= rows.len())
                .unwrap_or((widest, rows.len()));
            TextScreen {
                caption,
                rows,
                attributes,
                cols,
                lines,
            }
        })
        .collect()
}

/// The last `COLSxROWS` or `COLS×ROWS` in `text`, as in `help-80x25` or
/// `map machine, 100×30: …`.
pub(crate) fn size_in(text: &str) -> Option<(usize, usize)> {
    let mut found = None;
    for (at, c) in text.char_indices() {
        if c != 'x' && c != '×' {
            continue;
        }
        let before = &text[..at];
        let cols_at = before
            .char_indices()
            .rev()
            .take_while(|(_, c)| c.is_ascii_digit())
            .last()
            .map(|(i, _)| i);
        let after = &text[at + c.len_utf8()..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if let (Some(from), true) = (cols_at, digits > 0)
            && let (Ok(cols), Ok(rows)) = (before[from..].parse(), after[..digits].parse())
        {
            found = Some((cols, rows));
        }
    }
    found
}

/// The cells `text` takes on a terminal.
pub(crate) fn width(text: &str) -> usize {
    text.chars().map(|c| c.width().unwrap_or(0)).sum()
}

/// The bytes that draw `screen` on a terminal of its size that shows
/// nothing yet: each row from its first column, each cell with the SGR of
/// its attribute letter, with autowrap off so that the last column stays.
pub fn bytes(screen: &TextScreen) -> Vec<u8> {
    let mut out = String::from("\x1b[?7l\x1b[2J\x1b[H");
    for (y, row) in screen.rows.iter().enumerate() {
        out.push_str(&format!("\x1b[{};1H", y + 1));
        let grid: Vec<char> = screen
            .attributes
            .get(y)
            .map(|g| g.chars().collect())
            .unwrap_or_default();
        let mut cell = 0;
        let mut pen = '.';
        for c in row.chars() {
            let letter = grid.get(cell).copied().unwrap_or('.');
            if letter != pen {
                out.push_str(sgr(letter));
                pen = letter;
            }
            out.push(c);
            cell += c.width().unwrap_or(0);
        }
        if pen != '.' {
            out.push_str(sgr('.'));
        }
    }
    out.into_bytes()
}

/// The SGR that sets an attribute letter's attributes from plain.
fn sgr(letter: char) -> &'static str {
    match letter {
        'b' => "\x1b[0;1m",
        'u' => "\x1b[0;4m",
        'r' => "\x1b[0;7m",
        'B' => "\x1b[0;1;4m",
        'R' => "\x1b[0;1;7m",
        'U' => "\x1b[0;4;7m",
        'X' => "\x1b[0;1;4;7m",
        _ => "\x1b[0m",
    }
}

/// `screen` drawn by vtium in unifont, as RGB pixels, or nothing for a
/// screen with no rows.
pub fn picture(name: &str, screen: &TextScreen) -> Result<Option<Pixels>, String> {
    if screen.rows.is_empty() || screen.cols == 0 {
        return Ok(None);
    }
    // tier 2's screens hold their name and bytes for the whole run
    let drawn = draw(&Screen::new(
        Box::leak(name.to_owned().into_boxed_str()),
        "a text baseline of vtium-config's TUI",
        Box::leak(bytes(screen).into_boxed_slice()),
        screen.cols,
        screen.lines,
    ))?;
    Ok(Some(Pixels {
        width: drawn.width(),
        height: drawn.height(),
        channels: 3,
        data: drawn.rgb().to_vec(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SNAPSHOT: &str = "== map 4x2 ==\nab  \n─┐  \n-- attributes without color --\nrr..\nb...\n== map machine, 3×1: no x, because y\n== large 3x1 ==\nxyz\n";

    #[test]
    fn a_snapshot_splits_into_its_screens_with_their_sizes() {
        let screens = parse("crates/a/tests/snapshots/s.txt", SNAPSHOT);
        assert_eq!(screens.len(), 3);
        assert_eq!(screens[0].caption, "map 4x2");
        assert_eq!(screens[0].rows, ["ab  ", "─┐  "]);
        assert_eq!(screens[0].attributes, ["rr..", "b..."]);
        assert_eq!((screens[0].cols, screens[0].lines), (4, 2));
        assert!(screens[1].rows.is_empty());
        assert_eq!((screens[2].cols, screens[2].lines), (3, 1));
    }

    #[test]
    fn a_screen_of_one_file_takes_its_size_from_the_name() {
        let screens = parse("crates/x/tests/screens/help-6x3.txt", "ab\n\ncd\n");
        assert_eq!(screens.len(), 1);
        assert_eq!(screens[0].caption, "");
        assert_eq!((screens[0].cols, screens[0].lines), (6, 3));
        // a name whose size is too small for the text gives way to the text
        let screens = parse("a/b-2x1.txt", "abc\n");
        assert_eq!((screens[0].cols, screens[0].lines), (3, 1));
    }

    #[test]
    fn each_cell_gets_the_sgr_of_its_letter() {
        let screens = parse("s.txt", SNAPSHOT);
        let bytes = String::from_utf8(bytes(&screens[0])).expect("UTF-8");
        assert_eq!(
            bytes,
            "\x1b[?7l\x1b[2J\x1b[H\x1b[1;1H\x1b[0;7mab\x1b[0m  \x1b[2;1H\x1b[0;1m─\x1b[0m┐  "
        );
    }

    #[test]
    fn a_wide_character_takes_two_cells_of_the_grid() {
        let screen = TextScreen {
            caption: String::new(),
            rows: vec!["界a".into()],
            attributes: vec!["..b".into()],
            cols: 3,
            lines: 1,
        };
        let bytes = String::from_utf8(bytes(&screen)).expect("UTF-8");
        assert!(bytes.ends_with("界\x1b[0;1ma\x1b[0m"), "{bytes:?}");
    }

    #[test]
    fn a_screen_draws_at_eight_by_sixteen_pixels_a_cell() {
        let screens = parse("s.txt", SNAPSHOT);
        let p = picture("s", &screens[0])
            .expect("drawn")
            .expect("a picture");
        assert_eq!((p.width, p.height), (32, 32));
        assert!(picture("s", &screens[1]).expect("drawn").is_none());
        // reverse video lights the first cell's background
        assert!(p.data[..3] != [0, 0, 0], "{:?}", &p.data[..3]);
    }
}
