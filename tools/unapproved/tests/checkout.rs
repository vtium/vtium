//! The stores of baselines that this checkout declares, held to its tree:
//! a store that vanishes, and a list with no declared store, fail here.

use std::path::Path;

use vtium_unapproved::stores::Stores;

#[test]
fn every_store_of_the_checkout_is_declared_and_there() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let stores = Stores::in_tree(&root).unwrap_or_else(|e| panic!("{e}"));
    let own = stores.named("tier2").expect("tier 2's store");
    assert!(own.holds("tools/tier2/baselines/ascii.ppm"));
    assert!(!own.holds("tools/tier2/baselines/README.md"));
}
