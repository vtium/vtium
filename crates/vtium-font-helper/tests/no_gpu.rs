//! The font helper runs sandboxed with no access to a GPU, and draws a
//! preview's picture without the look's effect. The program that asks for
//! the preview draws the effect in its own process. So the helper's
//! sources name no GL context, no GPU pipeline and no effect's drawing, and
//! its manifest asks no crate for its `gpu` feature.

use std::path::Path;

/// What only code that draws on a GPU, or draws an effect, names.
const GPU_NAMES: [&str; 8] = [
    "gpu::",
    "vtium_gpu",
    "PlatformGl",
    "Context::software",
    "on_render_node",
    "Pipeline",
    "through_at",
    "drawn_through",
];

#[test]
fn the_font_helper_draws_no_effect_and_reaches_no_gpu() {
    let helper = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read_to_string(helper.join("Cargo.toml")).expect("the manifest");
    assert!(
        !manifest.contains("\"gpu\""),
        "the font helper asks for a GPU feature"
    );
    assert!(
        !manifest.contains("vtium-gpu"),
        "the font helper depends on the GPU path's adapter"
    );
    let mut dirs = vec![helper.join("src")];
    let mut files = 0usize;
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("a source folder") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            files += 1;
            let text = std::fs::read_to_string(&path).expect("a source file");
            for name in GPU_NAMES {
                assert!(!text.contains(name), "{} names {name}", path.display());
            }
        }
    }
    assert!(files > 10, "the font helper's sources were not found");
}
