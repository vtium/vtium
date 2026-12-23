//! The bytes of the queries vtium-config asks the terminal, each with the
//! reply that answers it.
//!
//! References:
//! - ADR-1407 D5: the probe's two batches.
//! - ADR-1206 D2: the TUI's batch at start.

/// DA1, Primary Device Attributes, `CSI c`, which ends every batch:
/// `CSI ? LEVEL ; FEATURES c` answers it.
pub const DA1: &[u8] = b"\x1b[c";

/// DECRQM for the alternate screen and cursor visibility. Each answer
/// is a private mode report, CSI ? MODE ; STATUS $ y.
pub const SCREEN_MODES: &[u8] = b"\x1b[?1049$p\x1b[?25$p";

/// XTVERSION, `CSI > q`, which `DCS > | TEXT ST` answers.
pub const XTVERSION: &[u8] = b"\x1b[>q";

/// XTGETTCAP for `Smulx`, the underline styles, and `Setulc`, the
/// underline's color, by their names in hex: `DCS 1 + r NAME = VALUE ST`
/// answers a name the terminal knows, and `DCS 0 + r NAME ST` one it does
/// not.
pub const UNDERLINES: &[u8] = b"\x1bP+q536d756c78;536574756c63\x1b\\";

/// The capability that [`UNDERLINES`] asks for the underline styles, the
/// curly one among them.
pub const SMULX: &str = "Smulx";

/// The capability that [`UNDERLINES`] asks for the underline's color.
pub const SETULC: &str = "Setulc";

/// XTWINOPS 14, `CSI 14 t`, which `CSI 4 ; HEIGHT ; WIDTH t` answers with
/// the text area's size in pixels.
pub const TEXT_AREA: &[u8] = b"\x1b[14t";

/// kitty graphics' query with the image id `id`: a one-pixel image the
/// terminal checks and does not keep, which `APC G ... ; OK ST` answers on
/// a terminal that draws pictures.
pub fn graphics(id: u32) -> Vec<u8> {
    format!("\x1b_Gi={id},s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\").into_bytes()
}
