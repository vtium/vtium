//! The bounds on vtium.conf's sections, its looks, heads and rules: one
//! source for the constants the code uses and for the table in this
//! crate's README.
//!
//! Each bound is a [`Bound`] row holding its value, what happens past it,
//! and where its value comes from; the public constant takes its value from
//! the row. The README table is generated from `BOUNDS`, which only a test
//! build holds, and `readme_table_matches_bounds` fails when the committed
//! copy differs. `VTIUM_SETTINGS_BLESS=1 cargo test -p vtium-settings
//! readme_table` rewrites it.

/// One bound and its account, a row of the README table.
pub(crate) struct Bound {
    value: u32,
    #[cfg(test)]
    name: &'static str,
    #[cfg(test)]
    what: &'static str,
    #[cfg(test)]
    past: &'static str,
    #[cfg(test)]
    cite: &'static str,
}

/// A [`Bound`] row, written in the README table's order. Only the test
/// that checks the README reads the name and the text, so a build outside
/// tests keeps the value alone.
macro_rules! bound {
    (
        name: $name:expr,
        value: $value:expr,
        what: $what:expr,
        past: $past:expr,
        cite: $cite:expr $(,)?
    ) => {
        Bound {
            value: $value,
            #[cfg(test)]
            name: $name,
            #[cfg(test)]
            what: $what,
            #[cfg(test)]
            past: $past,
            #[cfg(test)]
            cite: $cite,
        }
    };
}

const FILE: Bound = bound! {
    name: "FILE_MAX",
    value: 64 * 1024,
    what: "Bytes of vtium.conf",
    past: "Every section is dropped but for the `policy` lines within the bound; a `policy` line the bound cuts makes the file closed and broken",
    cite: "ADR-1403 D3, the console's bound on vtium.conf (`crates/vtium/src/config/mod.rs`, `FILE_MAX`)",
};

const LINE: Bound = bound! {
    name: "LINE_MAX",
    value: 8 * 1024,
    what: "Bytes of one line, its newline apart",
    past: "A section's line past it drops every section but for the `policy` lines, the line named; a `policy` line past it makes the file closed and broken",
    cite: "ADR-1403 D3, the console's bound on vtium.conf (`crates/vtium/src/config/mod.rs`, `LINE_MAX`)",
};

/// NAME_MAX's value as a literal, so a constant string can state the
/// bound with `concat!`, as [`crate::keys::NOT_A_NAME`] does.
macro_rules! name_max {
    () => {
        64
    };
}
pub(crate) use name_max;

const NAME: Bound = bound! {
    name: "NAME_MAX",
    value: name_max!(),
    what: "Characters of a head's or a look's name, each of `A-Z a-z 0-9 . _ + -`",
    past: "The head is dropped, with every rule naming it, or the look is, the line named",
    cite: "ADR-1401 D3",
};

const HEADS: Bound = bound! {
    name: "HEADS_MAX",
    value: 16,
    what: "Heads vtium.conf declares, each a `[display-group NAME]` section",
    past: "Every section is dropped but for the `policy` lines, the first head past it named",
    cite: "vtium's own: a head a display, with room for a machine of many outputs",
};

const LOOKS: Bound = bound! {
    name: "LOOKS_MAX",
    value: 32,
    what: "Looks vtium.conf declares, each a `[look NAME]` section",
    past: "Every section is dropped but for the `policy` lines, the first look past it named",
    cite: "vtium's own: a look for each of `HEADS_MAX` heads, and as many again that no head uses yet",
};

const RULES: Bound = bound! {
    name: "RULES_MAX",
    value: 256,
    what: "Rules vtium.conf's `[rules]` holds, so a device's walk reads at most this many",
    past: "Every section is dropped but for the `policy` lines, the first rule past it named",
    cite: "vtium's own: a rule a device with room to spare",
};

const TOKENS: Bound = bound! {
    name: "TOKENS_MAX",
    value: 8,
    what: "`key:value` tokens one rule's match combines",
    past: "The rule is dropped, the line named",
    cite: "vtium's own: the strongest binding takes two (`path` and `serial`, or `connector` and `edid`)",
};

const CONSOLES: Bound = bound! {
    name: "CONSOLES_MAX",
    value: 50,
    what: "Consoles one head asks for with `consoles`",
    past: "The head gets this many, with a warning",
    cite: "a starting value; ADR-1401 D10 and its probe 6 set the caps",
};

// `VT_MAX` is a `u16`, written as its own literal, and the test checks the two
// agree, so only a test build holds this row.
#[cfg(test)]
const VT: Bound = bound! {
    name: "VT_MAX",
    value: 63,
    what: "The highest VT number a head's `vt` names; the lowest is 1",
    past: "The head is dropped, with every rule naming it, the line named",
    cite: "ADR-1403 D4; the kernel's last VT, `MAX_NR_CONSOLES` in `include/uapi/linux/vt.h`, as vtium's `LAST_VT` (`crates/vtium/src/console.rs`)",
};

const ERRORS: Bound = bound! {
    name: "ERRORS_MAX",
    value: 64,
    what: "Errors, warnings and notes a check keeps, each kind apart",
    past: "Counted, not kept, but for the first error of a `policy` line vtium cannot read, which takes the last place",
    cite: "vtium.conf's `REPORTS_MAX` (`crates/vtium/src/config/mod.rs`)",
};

const QUOTE: Bound = bound! {
    name: "QUOTE_MAX",
    value: 64,
    what: "Characters of the file's text an error quotes, escaped when shown",
    past: "The quote is cut, and shown ending `...`",
    cite: "vtium's own: a name, a value or a token",
};

const VTLOOK_FILE: Bound = bound! {
    name: "VTLOOK_FILE_MAX",
    value: 64 * 1024,
    what: "Bytes of a vtlook",
    past: "The vtlook fails at its reading stage, and the head draws the built-in vtlook",
    cite: "ADR-1304 D4",
};

const VTLOOK_SECTIONS: Bound = bound! {
    name: "VTLOOK_SECTIONS_MAX",
    value: 32,
    what: "Sections of a vtlook, its `[requires]` included",
    past: "The vtlook fails at its reading stage, the first section past it named, and the head draws the built-in vtlook",
    cite: "ADR-1304 D4",
};

const BATCH: Bound = bound! {
    name: "BATCH_MAX",
    value: 64 * 1024,
    what: "Bytes of the batch, `/etc/vtium/batch.conf`, the list of active resources",
    past: "vtium ignores the file, says so in `vtium check-config`, and uses the list of a fresh install",
    cite: "vtium's own: about a thousand paths of 60 bytes, far more than the fonts, color maps, shaders, palettes and pointer themes a console uses, read whole at each start like vtium.conf",
};

const LISTS: Bound = bound! {
    name: "LISTS_MAX",
    value: 64,
    what: "Entries whose names end in `.conf` that vtium takes from each folder of lists of active resources, `/usr/share/vtium/batch.d` and `/etc/vtium/batch.d`, counted in the byte order of the names whatever their type",
    past: "Each entry past it activates nothing and turns no list off, and `vtium check-config` names it",
    cite: "ADR-1205 D4, as amended on 2026-11-27",
};

const MERGED_BATCH: Bound = bound! {
    name: "MERGED_BATCH_MAX",
    value: 1024 * 1024,
    what: "Bytes of the paths the merged batch holds, batch.conf's and every list's together, counted as the font helper counts its request of active fonts",
    past: "The list that would pass it is left out, with every list after it, and `vtium check-config` names each one",
    cite: "ADR-1205 D4, as amended on 2026-11-27: it bounds the request that carries the active fonts to the font helper, and the memory the console and the font helper spend on the merged batch",
};

const PALETTE_FILE: Bound = bound! {
    name: "PALETTE_FILE_MAX",
    value: 16 * 1024,
    what: "Bytes of a palette file, a color scheme",
    past: "The file counts as missing, and vtium draws the color scheme below it: the top level's in place of a look's, and legacy in place of the top level's",
    cite: "ADR-1205 D10; a file that sets all 256 colors and every other key it may set is under 7 KiB",
};

#[cfg(any(test, feature = "filters"))]
const CUBE_FILE: Bound = bound! {
    name: "CUBE_FILE_MAX",
    value: 16 * 1024 * 1024,
    what: "Bytes of a `.cube` file, a color table a vtlook's `cube` filter reads",
    past: "The file counts as missing: the vtlook fails at its reading stage, and the head draws the built-in vtlook",
    cite: "ADR-1304 D9: enough for a 3D table of 65 a side, the largest vtium reads, which is 274,625 lines of three numbers, at up to 61 bytes a line",
};

#[cfg(any(test, feature = "filters"))]
const SHADER_FILE: Bound = bound! {
    name: "SHADER_FILE_MAX",
    value: 256 * 1024,
    what: "Bytes of a shader file, a spatial filter a vtlook names",
    past: "The file counts as missing: the vtlook fails at its reading stage, and the head draws the built-in vtlook",
    cite: "ADR-1304 D14",
};

/// Every bound, in the README table's order.
#[cfg(test)]
pub(crate) const BOUNDS: [Bound; 19] = [
    FILE,
    LINE,
    NAME,
    HEADS,
    LOOKS,
    RULES,
    TOKENS,
    CONSOLES,
    VT,
    ERRORS,
    QUOTE,
    VTLOOK_FILE,
    VTLOOK_SECTIONS,
    BATCH,
    LISTS,
    MERGED_BATCH,
    PALETTE_FILE,
    CUBE_FILE,
    SHADER_FILE,
];

/// Bytes of vtium.conf; past them every section is dropped but for the
/// `policy` lines, and a `policy` line the bound cuts closes and breaks
/// the file.
pub const FILE_MAX: usize = FILE.value as usize;

/// Bytes of one line, its newline apart; a longer section line drops
/// every section but for the `policy` lines, and a longer `policy` line
/// closes and breaks the file.
pub const LINE_MAX: usize = LINE.value as usize;

/// Characters of a head's or a look's name.
pub const NAME_MAX: usize = NAME.value as usize;

/// Heads vtium.conf declares.
pub const HEADS_MAX: usize = HEADS.value as usize;

/// Looks vtium.conf declares.
pub const LOOKS_MAX: usize = LOOKS.value as usize;

/// Rules vtium.conf's `[rules]` holds.
pub const RULES_MAX: usize = RULES.value as usize;

/// Tokens one rule's match combines.
pub const TOKENS_MAX: usize = TOKENS.value as usize;

/// Consoles a head gets at most; a head asking for more gets this many,
/// with a warning.
pub const CONSOLES_MAX: u32 = CONSOLES.value;

/// Consoles a head gets at most when vtium.conf's `display-group-consoles-max`
/// is unset (ADR-1401 D10).
pub const HEAD_CONSOLES_DEFAULT: u32 = 4;

/// Consoles every head together gets at most when vtium.conf's
/// `consoles-max` is unset (ADR-1401 D10).
pub const CONSOLES_TOTAL_DEFAULT: u32 = 8;

/// The highest VT number a head's `vt` names (ADR-1403 D4); the lowest
/// is 1.
pub const VT_MAX: u16 = 63;

/// Errors, warnings and notes kept, each kind apart; past it they are
/// counted.
pub const ERRORS_MAX: usize = ERRORS.value as usize;

/// Characters of the file's text an error quotes.
pub const QUOTE_MAX: usize = QUOTE.value as usize;

/// Bytes of a vtlook (ADR-1304 D4).
pub const VTLOOK_FILE_MAX: usize = VTLOOK_FILE.value as usize;

/// Sections of a vtlook, its `[requires]` included (ADR-1304 D4).
pub const VTLOOK_SECTIONS_MAX: usize = VTLOOK_SECTIONS.value as usize;

/// Bytes of the batch file; vtium ignores a longer one and uses the list
/// of a fresh install.
///
/// References:
/// - ADR-1205 D4: the batch file, and the list of a fresh install that vtium uses in its place.
pub const BATCH_MAX: usize = BATCH.value as usize;

/// Entries vtium takes from each folder of lists of active resources,
/// in the byte order of their names; each entry past them activates
/// nothing and turns no list off.
///
/// References:
/// - ADR-1205 D4, as amended on 2026-11-27: at most 64 entries from each folder, a named constant beside the batch file's size limit.
pub const LISTS_MAX: usize = LISTS.value as usize;

/// Bytes of the paths the merged batch holds, counted as the font helper
/// counts its request of active fonts: the length of each path. It bounds
/// that request, which carries every active path to the font helper at
/// each login, and the memory the console and the font helper spend
/// holding the merged batch. batch.conf alone stays far below it, at most
/// [`BATCH_MAX`] bytes; the lists of up to 128 files could each add as
/// much again.
///
/// References:
/// - ADR-1205 D4, as amended on 2026-11-27: the merged batch's bound of 1 MiB, and what it protects.
pub const MERGED_BATCH_MAX: usize = MERGED_BATCH.value as usize;

/// Bytes of a palette file, a color scheme.
///
/// References:
/// - ADR-1205 D10: the 16 KiB bound on a palette file.
pub const PALETTE_FILE_MAX: usize = PALETTE_FILE.value as usize;

/// Bytes of a `.cube` file; a larger file counts as missing, and the
/// vtlook that names it fails at its reading stage.
///
/// References:
/// - ADR-1304 D9: the bound of 16 MiB on a `.cube` file.
#[cfg(feature = "filters")]
pub const CUBE_FILE_MAX: usize = CUBE_FILE.value as usize;

/// Bytes of a shader file.
///
/// References:
/// - ADR-1304 D14: the bound of 256 KiB on a shader file.
#[cfg(feature = "filters")]
pub const SHADER_FILE_MAX: usize = SHADER_FILE.value as usize;

#[cfg(test)]
#[expect(clippy::panic, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    const START: &str = "<!-- bounds table: generated from src/bounds.rs -->";
    const END: &str = "<!-- end of the bounds table -->";

    fn table() -> String {
        let mut out = String::from(START);
        out.push_str(
            "\n| Bound | Value | What it bounds | Past it | Source |\n|---|---|---|---|---|\n",
        );
        for b in &BOUNDS {
            out.push_str(&format!(
                "| `{}` | {} | {} | {} | {} |\n",
                b.name, b.value, b.what, b.past, b.cite
            ));
        }
        out.push_str(END);
        out
    }

    #[test]
    fn the_vt_bound_is_its_rows_value() {
        assert_eq!(u32::from(VT_MAX), VT.value);
    }

    #[test]
    fn readme_table_matches_bounds() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/README.md");
        let readme = std::fs::read_to_string(path).unwrap_or_default();
        let (Some(start), Some(end)) = (readme.find(START), readme.find(END)) else {
            panic!("README.md has no bounds table between its markers");
        };
        let committed = readme
            .get(start..end.saturating_add(END.len()))
            .unwrap_or_default();
        let want = table();
        if std::env::var_os("VTIUM_SETTINGS_BLESS").is_some() {
            let blessed = readme.replacen(committed, &want, 1);
            std::fs::write(path, blessed).unwrap_or_default();
            return;
        }
        assert_eq!(
            committed, want,
            "README.md's bounds table differs from src/bounds.rs"
        );
    }
}
