//! The GPU path's side of tier 2 (ADR-1303 D1): each screen the GPU path
//! draws has a sidecar of its own, exact for now; on the stand-in GL, which
//! draws through the whole GPU path and reads back zeros, the judge sees a
//! GPU path that draws nothing; and on Mesa's llvmpipe the GPU path draws
//! screens, a turned notice among them, on the CPU path's pixels.
#![cfg(feature = "gpu")]

use std::fs;
use std::path::{Path, PathBuf};

use vtium_render::gpu::StandIn;
use vtium_tier2::compare::Verdict;
use vtium_tier2::gpu;
use vtium_tier2::screens::{CASES, GPU_ONLY, Judge};
use vtium_tier2::tol::Tolerance;
use vtium_tier2::trace;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The screens the GPU path draws today.
fn drawn() -> Vec<&'static str> {
    CASES
        .iter()
        .filter(|c| trace::gpu_waits(&c.screen).is_none())
        .map(|c| c.screen.name)
        .collect()
}

#[test]
fn every_screen_the_gpu_path_draws_has_its_own_exact_sidecar() {
    // the maintainer's decision of 2026-11-03: the GPU path is judged
    // exactly for now, each sidecar saying so in both limits
    let names = drawn();
    assert!(names.len() > 40, "{names:?}");
    let mut wrong = Vec::new();
    for name in &names {
        let path = root().join("gpu").join(format!("{name}.tol"));
        let text = fs::read_to_string(&path).unwrap_or_default();
        let states = text.lines().any(|l| l.trim() == "max_delta=0")
            && text.lines().any(|l| l.trim() == "max_pixels=0");
        match gpu::sidecar(&root(), name) {
            Ok(tol) if tol == Tolerance::default() && states => {}
            other => wrong.push(format!(
                "{name}: {other:?}, want max_delta=0 and max_pixels=0"
            )),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // and no sidecar names a screen the GPU path does not draw, apart from
    // a screen that waits for the GPU path with a reason: its sidecar stays
    // exact, so the screen is judged exactly again once it stops waiting
    let dir = root().join("gpu");
    for entry in fs::read_dir(&dir).unwrap() {
        let file = entry.unwrap().file_name().into_string().unwrap();
        let name = file.strip_suffix(".tol").unwrap_or(&file);
        if names.contains(&name) {
            continue;
        }
        // a screen only the GPU path draws, judged against a drawing,
        // has a sidecar too, which tests/shaders.rs holds to its judge
        if GPU_ONLY.iter().any(|c| {
            c.screen.name == name && !matches!(c.judge, Judge::Baseline | Judge::Ghostty(_))
        }) {
            continue;
        }
        let waiting = CASES
            .iter()
            .any(|c| c.screen.name == name && trace::gpu_waits(&c.screen).is_some());
        assert!(waiting, "{file}: no screen the GPU path draws or waits for");
        let text = fs::read_to_string(dir.join(&file)).unwrap();
        assert!(
            text.lines().any(|l| l.trim() == "max_delta=0")
                && text.lines().any(|l| l.trim() == "max_pixels=0"),
            "{file}: a waiting screen's sidecar stays exact"
        );
    }
}

#[test]
fn the_screens_the_gpu_path_does_not_draw_yet_say_why() {
    let waiting: Vec<(&str, &str)> = CASES
        .iter()
        .filter_map(|c| trace::gpu_waits(&c.screen).map(|w| (c.screen.name, w)))
        .collect();
    assert!(waiting.iter().any(|(n, _)| *n == "small-320x240-1bit"));
    // every orientation draws on the GPU path
    assert!(!waiting.iter().any(|(n, _)| n.starts_with("edges")));
}

#[test]
fn a_gpu_path_that_draws_nothing_fails_the_judge() {
    // the stand-in draws the whole GPU path, two buffers, a second part and
    // the console's overlay included, and reads back zeros: the comparison
    // with the CPU path's drawing sees it
    for name in [
        "redraw-unifont",
        "osd-full-800x480",
        "emoji-rgba",
        "small-640x480",
    ] {
        let case = CASES.iter().find(|c| c.screen.name == name).unwrap();
        let mut gl = StandIn::new();
        let judged = gpu::judge(&case.screen, &root(), &mut gl).unwrap();
        let c = &judged.comparison;
        assert_eq!(c.verdict, Verdict::Fail, "{name}");
        assert!(c.max_delta > 1 && judged.share() > 0.0, "{name}: {c:?}");
        assert_eq!(gl.live(), (0, 0, 0), "{name}: the run frees what it made");
    }
}

#[test]
fn a_screen_with_no_sidecar_is_not_judged() {
    let case = CASES.iter().find(|c| c.screen.name == "edges").unwrap();
    let empty = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-sidecars");
    let mut gl = StandIn::new();
    let e = gpu::judge(&case.screen, &empty, &mut gl).unwrap_err();
    assert!(e.contains("edges.tol"), "{e}");
}

// ADR-1303 D1: on Mesa's llvmpipe, through vtium-platform's context and the
// binary's adapter, the GPU path draws a screen of text, decorations,
// colors, a notice with its focus mark and a turned display within its
// sidecar of the CPU path's drawing, and the report names each case
// covers: platform.gpu
#[test]
fn the_gpu_path_on_llvmpipe_draws_within_its_sidecar_of_the_cpu_paths_pixels() {
    let screens: Vec<_> = CASES
        .iter()
        .filter(|c| {
            ["small-640x480", "osd-minimal-notice-800x480", "edges-left"].contains(&c.screen.name)
        })
        .map(|c| c.screen)
        .collect();
    assert_eq!(screens.len(), 3);
    let mut gl = gpu::llvmpipe().unwrap();
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("gpu-llvmpipe");
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(&out).unwrap();
    let reports = gpu::reports(&screens, &root(), &mut gl, (&out, &out));
    let got: Vec<(String, &str)> = reports
        .iter()
        .map(|r| (r.name.clone(), r.status.name()))
        .collect();
    assert_eq!(
        got,
        [
            ("edges-left@gpu".to_owned(), "pass"),
            ("small-640x480@gpu".to_owned(), "pass"),
            ("osd-minimal-notice-800x480@gpu".to_owned(), "pass"),
        ],
        "{reports:?}"
    );
    assert!(out.join("small-640x480@gpu.ppm").exists());
}

// a notice and the focus mark on a turned display reach the GPU path
// upright, read back through the CPU path's turn, and it draws them on the
// CPU path's pixels in each orientation
#[test]
fn a_notice_on_a_turned_display_draws_on_the_cpu_paths_pixels_on_llvmpipe() {
    use vtium_render::Orientation;
    let case = CASES
        .iter()
        .find(|c| c.screen.name == "osd-minimal-notice-800x480")
        .unwrap();
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("gpu-turned");
    fs::create_dir_all(root.join("gpu")).unwrap();
    fs::write(
        root.join("gpu/osd-minimal-notice-800x480.tol"),
        "max_delta=0\nmax_pixels=0\n",
    )
    .unwrap();
    let mut gl = gpu::llvmpipe().unwrap();
    for o in [
        Orientation::Right,
        Orientation::UpsideDown,
        Orientation::Left,
    ] {
        let mut screen = case.screen;
        screen.orientation = o;
        let judged = gpu::judge(&screen, &root, &mut gl).unwrap();
        assert_eq!(
            judged.comparison.verdict,
            Verdict::Pass,
            "{o:?}: {:?}",
            judged.comparison
        );
    }
}

// ADR-1302 D5: the edges that the one-cell color heart sends 1 pixel into a
// selected cell and into a block cursor's cell keep the heart's own colors.
// On the GPU path, cell.frag draws that color ink in the branch for ink a
// neighbour receives from a color glyph, and on llvmpipe the screen draws
// on the CPU path's pixels.
#[test]
fn a_one_cell_color_emojis_edge_in_a_marked_cell_draws_alike_on_llvmpipe() {
    let case = CASES
        .iter()
        .find(|c| c.screen.name == "emoji-rgba-marks")
        .unwrap();
    let cpu = vtium_tier2::draw::draw(&case.screen).unwrap();
    let w = cpu.width() as usize;
    let at = |x: usize, y: usize| &cpu.rgb()[(y * w + x) * 3..(y * w + x) * 3 + 3];
    // the background of the selection and of the cursor: no ink there
    assert_eq!(at(20, 18), [0xe5, 0xe5, 0xe5]);
    for (x, y, cell) in [
        (16, 5, "the selected b"),
        (47, 5, "the selected a"),
        (16, 21, "the cursor's cell, from the heart before it"),
        (23, 21, "the cursor's cell, from the heart after it"),
    ] {
        let p = at(x, y);
        assert!(p[0] > p[1].saturating_add(0x30), "{cell}: {p:?}");
    }
    let mut gl = gpu::llvmpipe().unwrap();
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("gpu-marks");
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(&out).unwrap();
    let reports = gpu::reports(&[case.screen], &root(), &mut gl, (&out, &out));
    let got: Vec<(String, &str)> = reports
        .iter()
        .map(|r| (r.name.clone(), r.status.name()))
        .collect();
    assert_eq!(
        got,
        [("emoji-rgba-marks@gpu".to_owned(), "pass")],
        "{reports:?}"
    );
}
