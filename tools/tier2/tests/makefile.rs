//! `make tier2` builds tier 2 with its `gpu` feature, so every run judges
//! the GPU path's screens too: a build without it adds no `@gpu` case, and
//! the run would pass with the GPU path unjudged. It runs `make
//! tier2-fonts` first, so the outline screens find their fonts.

use std::process::Command;

#[test]
fn tier2_builds_with_gpu_and_fetches_fonts_before_drawing() {
    let plan = Command::new("make")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .args(["--no-print-directory", "-n", "tier2"])
        .output()
        .expect("run make");
    assert!(
        plan.status.success(),
        "{}",
        String::from_utf8_lossy(&plan.stderr)
    );
    let commands = String::from_utf8(plan.stdout).unwrap();
    let mut steps = commands.lines();
    assert!(
        steps.any(|line| line.contains("cargo build")
            && line.contains("vtium-tier2")
            && line.contains("--features gpu"))
            && steps.any(|line| line.contains("tier2 fetch-fonts"))
            && steps.any(|line| line.contains("tier2 run")),
        "expected a GPU build, font fetch and tier 2 run in order:\n{commands}"
    );
}
