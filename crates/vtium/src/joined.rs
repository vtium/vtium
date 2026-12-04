//! [`joined!`](crate::joined), which joins a words item's lines into one
//! text at compile time.
//!
//! A text of several lines, such as a command's usage, is an array of
//! lines in its words.rs (ADR-1514 D2). Code that prints it whole, or hands
//! it on as one `&'static str`, joins the lines with this macro, so the
//! binary holds one string and no table of the lines.
//!
//! References:
//! - ADR-1514 D2: a text of several lines is an array of lines.

/// The lines of `$lines`, a `&[&str]` constant, as one `&'static str`, a
/// newline between each two. An empty last line ends the text with a
/// newline.
#[macro_export]
macro_rules! joined {
    ($lines:path) => {{
        const LINES: &[&str] = &$lines;
        #[expect(
            clippy::indexing_slicing,
            reason = "evaluated at compile time, where an index out of range fails the build"
        )]
        const LEN: usize = {
            let mut len = 0;
            let mut i = 0;
            while i < LINES.len() {
                len += LINES[i].len() + 1;
                i += 1;
            }
            len - 1
        };
        #[expect(
            clippy::indexing_slicing,
            reason = "evaluated at compile time, where an index out of range fails the build"
        )]
        const BYTES: [u8; LEN] = {
            let mut out = [0; LEN];
            let mut at = 0;
            let mut i = 0;
            while i < LINES.len() {
                let line = LINES[i].as_bytes();
                let mut j = 0;
                while j < line.len() {
                    out[at] = line[j];
                    at += 1;
                    j += 1;
                }
                if at < LEN {
                    out[at] = b'\n';
                    at += 1;
                }
                i += 1;
            }
            out
        };
        match ::std::str::from_utf8(&BYTES) {
            Ok(text) => text,
            Err(_) => panic!("the lines are UTF-8 text"),
        }
    }};
}
