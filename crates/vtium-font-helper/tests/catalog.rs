//! The catalog of font sets in `data/font-sets/`, each set read with its
//! layers in place: every set names each font file once, and dec-vt420's
//! layers follow in their order.
//!
//! References:
//! - ADR-1204 D5: a set adds its layers' sources in place of its `layer=`
//!   lines.
//! - ADR-1204 D9: the catalog's sets in their category folders.

use std::collections::BTreeSet;
use std::path::Path;

use vtium_font_helper::frit::Frit;

/// The catalog, a folder for each category and one for the layers.
const CATALOG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/font-sets");

// No set of the catalog, with its layers in place, names one font file in
// two sources of the same style. The helper reads, hashes and parses each
// source on its own, so a second source of the same file costs a second
// read of the file and holds its glyphs twice, and it can draw nothing the
// first one does not.
//
// References:
// - ADR-1204 D5: a set adds its layers' sources in place of its `layer=`
//   lines.
#[test]
fn no_catalog_set_names_one_font_file_twice() {
    let catalog = Path::new(CATALOG);
    let layers = catalog.join("layers");
    let mut sets = 0;
    for folder in std::fs::read_dir(catalog).expect("the catalog") {
        let folder = folder.expect("a folder").path();
        if folder == layers {
            continue;
        }
        for file in std::fs::read_dir(&folder).expect("a category") {
            let file = file.expect("a file").path();
            let frit = Frit::load_in(&file, &layers).expect("the set reads");
            sets += 1;
            let mut seen = BTreeSet::new();
            for source in &frit.sources {
                if source.font_name().is_some_and(|f| f.starts_with('/')) {
                    assert!(
                        seen.insert((source.spelling.clone(), format!("{:?}", source.style))),
                        "{} names {} twice",
                        file.display(),
                        source.spelling
                    );
                }
            }
        }
    }
    assert_eq!(sets, 39);
}

// The set dec-vt420 reads with nothing ignored. The VT420 font draws its
// text, and its layers follow in their roles' order: Nerd Fonts' icons,
// color emoji, and Unifont last, which draws every script the VT420 lacks,
// so the stack is complete. Every source after the first comes from a
// layer, so the VT420 font alone sets the set's cell.
//
// References:
// - ADR-1204 D16: a complete layer stack ends with the unifont layer.
// - ADR-1204 D6: the roles and the order they come in.
#[test]
fn the_dec_vt420_set_reads_with_a_complete_layer_stack() {
    let catalog = Path::new(CATALOG);
    let frit = Frit::load_in(
        &catalog.join("classic/dec-vt420.vtfrit"),
        &catalog.join("layers"),
    )
    .expect("the set reads");
    assert_eq!(frit.name, "dec-vt420");
    assert!(frit.warnings.is_empty(), "{:?}", frit.warnings);
    let layers: Vec<&str> = frit.layers.iter().map(|(_, n)| n.as_str()).collect();
    assert_eq!(layers, ["nerd-symbols", "noto-emoji", "unifont"]);
    let own: Vec<&str> = frit
        .sources
        .iter()
        .filter(|s| s.layer.is_none())
        .map(|s| s.spelling.as_str())
        .collect();
    assert_eq!(own, ["font:VT420"]);
    assert_eq!(
        frit.sources.last().and_then(|s| s.layer.as_deref()),
        Some("unifont")
    );
}
