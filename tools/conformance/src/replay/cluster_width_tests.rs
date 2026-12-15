//! `cluster-width = single` against `double` on every case of tier 1's
//! case list (ADR-1006 D8).

use std::path::Path;

use vtium_term::ClusterWidth;

use super::{run, run_with_cluster_width};
use crate::runner::Corpus;
use crate::view::View;

/// The cases that hold a cluster with a spacing mark or a virama
/// conjunct, which take more cells under `double` than under `single`.
const WIDENED: [&str; 4] = [
    "width-tamil",
    "width-devanagari",
    "width-malayalam",
    "width-kannada",
];

// ADR-1006 D8: under `single`, every cluster keeps the cells that ADR-1200
// D21 gives it, so `single` prints every case of tier 1's case list byte
// for byte as `double`, the reference host's rule, prints it. `make
// conformance` judges `double` against the baselines, so `single` matches
// them too. The cases that hold such a cluster are the test's positive
// control: under `single` each prints differently.
#[test]
fn single_replays_every_case_without_such_a_cluster_as_double_does() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut same = 0;
    let mut widened = Vec::new();
    let corpus = Corpus::open(&root.join("corpus")).unwrap_or_else(|e| panic!("corpus: {e}"));
    for case in &corpus.cases {
        for view in [View::Screen, View::Frame] {
            let input = corpus
                .input(case, view)
                .unwrap_or_else(|e| panic!("{}: {e}", case.name));
            let double = run(&input).map_err(|f| f.output);
            let single = run_with_cluster_width(&input, ClusterWidth::Single).map_err(|f| f.output);
            if WIDENED.contains(&case.name.as_str()) {
                assert_ne!(double, single, "{} {view:?}", case.name);
                widened.push(case.name.clone());
            } else {
                assert_eq!(double, single, "{} {view:?}", case.name);
                same += 1;
            }
        }
    }
    widened.dedup();
    assert_eq!(widened, WIDENED, "each widened case was replayed");
    assert!(same > 600, "only {same} replays compared");
}
