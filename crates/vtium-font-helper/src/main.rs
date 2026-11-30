//! vtium-font-helper: the font helper the console starts on its first need
//! for a font set's glyphs, and vtium-config starts for its previews. It
//! reads untrusted font files, so it is a program of its own, which links
//! the font code and its sandbox and nothing of vtium-config's TUI.
//!
//! References:
//! - ADR-1301 D2: the glyphs are generated at run time in the helper.
//! - ADR-1200 D15: the helper's sandbox.

#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    ExitCode::from(vtium_font_helper::serve::run(&args))
}
