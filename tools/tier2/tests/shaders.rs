//! The screens only the GPU path draws (ADR-1304, Verification): on Mesa's
//! llvmpipe, a sharpen whose shader drifts from tier 2's Rust version of
//! its formula fails its screen, a sharpen that declares a reach smaller
//! than it reads shows a seam where two tiles meet, and a shader the
//! driver refuses is an error, never the built-in vtlook passed off as
//! the look. With no GL to draw on, each such screen is not run, with the
//! reason, and none passes.
#![cfg(feature = "gpu")]

use std::path::PathBuf;

use vtium_render::gpu::StandIn;
use vtium_tier2::compare::Verdict;
use vtium_tier2::draw::Screen;
use vtium_tier2::gpu::{self, OnlyJudged, OnlyRun, SHADERS};
use vtium_tier2::report::Status;
use vtium_tier2::screens::{GPU_ONLY, GpuOnly, Judge, gpu_only_names};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// A screen of 24 by 4 cells in unifont: text, colored blocks two cells
/// wide, so that one block ends and the next begins where two tiles of
/// 128 pixels meet, and a gray ramp, with sharp edges in every direction.
const BYTES: &[u8] = concat!(
    "Sharp edges: WMW gjpq\r\n",
    "\x1b[41m  \x1b[42m  \x1b[44m  \x1b[47m  \x1b[43m  \x1b[45m  \x1b[46m  \x1b[100m  \x1b[107m  \x1b[41m  \x1b[0m \x1b[1;97mbri\x1b[0m\r\n",
    "\x1b[48;5;236m   \x1b[48;5;244m   \x1b[48;5;250m   \x1b[48;5;255m   \x1b[0m\r\n",
    "\x1b[7m inverse \x1b[0m ~$",
)
.as_bytes();

const SHARPEN: &[u8] = b"version = 1\n[spatial sharpen]\n";

/// A [`GpuOnly`] case of [`BYTES`] under `look`, judged by `judge` within
/// the sidecar of the screen `name`: `look-sharpen`'s, which allows a
/// level on 1% of the shader card's pixels, or `shader-tiles-sharpen`'s,
/// which is exact.
fn case(name: &'static str, look: &'static [u8], judge: Judge) -> GpuOnly {
    GpuOnly {
        screen: Screen {
            vtlook: Some(look),
            ..Screen::new(name, "a test screen", BYTES, 24, 4)
        },
        judge,
    }
}

/// The packaged shader files, with `name`'s text changed by `edit`.
fn shaders_with(name: &str, edit: impl Fn(&str) -> String) -> Vec<(&'static str, &'static str)> {
    SHADERS
        .iter()
        .map(|&(n, text)| {
            if n != name {
                return (n, text);
            }
            let changed = edit(text);
            assert_ne!(changed, text, "the edit changes {name}");
            (n, &*Box::leak(changed.into_boxed_str()))
        })
        .collect()
}

fn verdict(case: &GpuOnly, shaders: &[(&'static str, &'static str)]) -> Verdict {
    let mut gl = gpu::llvmpipe().expect("llvmpipe");
    match gpu::judge_only(case, &root(), &mut gl, shaders) {
        Ok(OnlyJudged::Drawn(j)) => j.comparison.verdict,
        other => panic!("judged against a drawing: {other:?}"),
    }
}

#[test]
fn sharpen_matches_its_rust_reference_and_one_that_drifts_fails() {
    let c = case("look-sharpen", SHARPEN, Judge::Reference);
    let v = verdict(&c, SHADERS);
    assert!(matches!(v, Verdict::Pass | Verdict::Near), "{v:?}");
    // a sharpen that reads its right neighbour in place of its left one
    let drifted = shaders_with("sharpen", |t| {
        t.replace(
            "SPATIAL_IN(at - vec2(1.0, 0.0))",
            "SPATIAL_IN(at + vec2(1.0, 0.0))",
        )
    });
    assert_eq!(verdict(&c, &drifted), Verdict::Fail);
}

#[test]
fn the_reach_holds_across_tiles_and_a_sharpen_that_reads_past_its_reach_shows_a_seam() {
    // 192 pixels across in tiles of at most 128: two tiles
    let c = case(
        "shader-tiles-sharpen",
        SHARPEN,
        Judge::OneTile { largest: 128 },
    );
    assert_eq!(verdict(&c, SHADERS), Verdict::Pass);
    // SPATIAL_IN holds every read within the declared reach, so a sharpen
    // that declares a reach of 0 reads only its own pixel and draws the
    // same frame either way; one that also reads past the prelude's clamp
    // takes its neighbours from a tile that lacks them, as no check
    // catches, and only the seam shows it (ADR-1304, Verification,
    // "Shader files are held to the file rule and their header")
    let past = shaders_with("sharpen", |t| {
        t.replace("#pragma vtium reach 1", "#pragma vtium reach 0")
            .replace("SPATIAL_IN(at +", "spatial_frame(at +")
            .replace("SPATIAL_IN(at -", "spatial_frame(at -")
    });
    assert_eq!(verdict(&c, &past), Verdict::Fail);
}

#[test]
fn a_shader_the_driver_refuses_is_an_error_never_the_built_in_vtlook() {
    let c = case("look-sharpen", SHARPEN, Judge::Reference);
    let broken = shaders_with("sharpen", |t| {
        t.replace("vec3 edge =", "vec3 edge = undefined_name +")
    });
    let mut gl = gpu::llvmpipe().expect("llvmpipe");
    let e = gpu::judge_only(&c, &root(), &mut gl, &broken).unwrap_err();
    assert!(e.contains("dropped the vtlook's filters"), "{e}");
}

#[test]
fn with_no_gl_each_screen_only_the_gpu_path_draws_is_not_run_with_the_reason() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("shaders-not-run");
    let run = OnlyRun {
        root: &root(),
        baselines: &root().join("baselines"),
        unapproved: &[],
        actual_dir: &dir,
        diff_dir: &dir,
        rel: &dir,
    };
    let why = "no render node: /dev/dri holds none";
    let reports = gpu::only_reports::<StandIn>(GPU_ONLY, Err(why.to_owned()), SHADERS, &run);
    let names: Vec<String> = GPU_ONLY.iter().flat_map(gpu_only_names).collect();
    assert_eq!(reports.len(), names.len());
    // a screen drawn on the frame clock has its formula's case too
    assert!(names.len() > GPU_ONLY.len());
    for (r, name) in reports.iter().zip(&names) {
        assert_eq!(&r.name, name);
        assert_eq!(r.status, Status::NotRun, "{}", r.name);
        assert_ne!(r.status, Status::Pass);
        assert!(
            r.note.as_deref().is_some_and(|n| n.contains(why)),
            "{}: {:?}",
            r.name,
            r.note
        );
        assert!(r.actual.is_none(), "{}: nothing drawn", r.name);
    }
}

#[test]
fn each_screen_only_the_gpu_path_draws_has_its_judge_s_files() {
    // a screen judged against a drawing has a sidecar and no baseline; one
    // judged against its baseline has no sidecar here, since its baseline's
    // own sidecar, if any, lies beside it, as does a Ghostty shader's;
    // one drawn on the frame clock or while the grid slides is judged
    // against both, so it has both
    for c in GPU_ONLY {
        let name = c.screen.name;
        let baseline = root().join("baselines").join(format!("{name}.ppm"));
        let sidecar = root().join("gpu").join(format!("{name}.tol"));
        let look = matches!(
            c.judge,
            Judge::Reference | Judge::Baseline | Judge::OneTile { .. }
        );
        assert!(
            c.screen.vtlook.is_some() == look,
            "{name} draws a vtlook, or its clock's shader, or a slide"
        );
        assert_eq!(
            baseline.exists(),
            c.judge.by_baseline(),
            "{name}: its baseline"
        );
        if !matches!(c.judge, Judge::Baseline | Judge::Ghostty(_)) {
            gpu::sidecar(&root(), name).unwrap_or_else(|e| panic!("{name}: {e}"));
        } else {
            assert!(!sidecar.exists(), "{name}: a sidecar judges nothing");
        }
    }
}
