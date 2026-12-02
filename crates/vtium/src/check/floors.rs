//! What check-config says of each vtlook's cost on the machine's GPU.
//!
//! A display whose vtlook's filters run below its frame-rate floor draws
//! the built-in vtlook, so check-config measures each vtlook before it is
//! installed. It opens the GPU's first render node, which any user may
//! open and which never shows anything, and draws the frame-rate floor's
//! run there: 8 frames of the vtlook's spatial filters and present, off
//! screen, at 1920×1080, the size vtium-config's check of a shader takes
//! when it is given none. It judges the rate against the floor a display
//! at 60 Hz must meet, the higher of the top level's `look-min-fps` and
//! the vtlook's own `min-fps`, and gives one note for each vtlook, which
//! does not count against the file: a display that misses its floor is
//! not an error.
//!
//! check-config reads no display's size or refresh rate, so the note says
//! what a 60 Hz display at 1920×1080 would do. A floor of `any` measures
//! nothing, as at the console. Where no render node opens, one note says
//! so, and nothing is measured.
//!
//! References:
//! - ADR-1304 D16: check-config, where it reaches a GPU, reports the measured rate before a look is installed; the run, the floor, and that a miss is not an error.
//! - ADR-1304 D15: vtium-config's check of a shader draws at 1920x1080 when no size is given.

use std::path::{Path, PathBuf};
use std::time::Duration;

use vtium_render::gpu::measure::{self, Clock, Floor, Judged, Ticks};
use vtium_render::gpu::{Config, Pipeline, Size};
use vtium_settings::vtlook::Vtlook;

use super::words;
use crate::config::MinFps;
use crate::gpu::PlatformGl;

/// The size check-config measures each vtlook at.
pub(super) const SIZE: Size = Size::new(1920, 1080);

/// The refresh interval of the display check-config judges each vtlook
/// for: 60 Hz, as vtium takes for a display that reports no rate.
const REFRESH: Duration = crate::sync::REFRESH;

/// Where check-config measures the vtlooks: the GPU it opened at the
/// first vtlook it measured, with its name, or why none opened, which it
/// says once.
pub(super) struct Gpu {
    opened: Option<Result<(PlatformGl, String), String>>,
    said: bool,
}

impl Gpu {
    /// The first render node under `/dev/dri`, opened when check-config
    /// measures its first vtlook.
    pub(super) fn first_render_node() -> Gpu {
        Gpu {
            opened: None,
            said: false,
        }
    }

    /// The note check-config gives for `look` under `machine`, the top
    /// level's `look-min-fps`, measured on this GPU with `clock`. Where no
    /// GPU opens, the first call gives the note that says so, and each
    /// call after gives nothing.
    pub(super) fn note(
        &mut self,
        look: &Vtlook,
        machine: MinFps,
        clock: &mut impl Clock,
    ) -> Option<String> {
        if crate::head::look::floor_of(machine, look, REFRESH) == Floor::Any {
            return None;
        }
        let opened = self
            .opened
            .get_or_insert_with(|| open(Path::new("/dev/dri")));
        match opened {
            Ok((gl, name)) => note(gl, name, look, machine, clock),
            Err(why) if !self.said => {
                self.said = true;
                Some(words::floor_unmeasured(why))
            }
            Err(_) => None,
        }
    }
}

/// A GL context on the first render node in `dir`, by name, with the
/// GPU's name, or why none opens.
fn open(dir: &Path) -> Result<(PlatformGl, String), String> {
    let mut nodes: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("renderD"))
        })
        .collect();
    nodes.sort();
    let node = nodes
        .first()
        .ok_or_else(|| words::no_render_node(&dir.display().to_string()))?;
    let context = vtium_platform::gpu::Context::on_render_node(node)
        .map_err(|e| format!("{}: {e}", node.display()))?;
    let name = context.renderer().to_owned();
    Ok((PlatformGl::new(context), name))
}

/// The note for `look` measured on `gl`, the GPU named `name`, against
/// the floor that `machine` and the vtlook's `min-fps` set for a 60 Hz
/// display, reading the time from `clock`. `None` under a floor of `any`,
/// and for a vtlook whose chain does not build at [`SIZE`], which the
/// vtlook's own findings report. A run that GL fails says why.
pub(super) fn note(
    gl: &mut PlatformGl,
    name: &str,
    look: &Vtlook,
    machine: MinFps,
    clock: &mut impl Clock,
) -> Option<String> {
    let floor = crate::head::look::floor_of(machine, look, REFRESH);
    let spatial = vtium_gpu::chain(look, SIZE.width, SIZE.height).ok()?;
    let config = Config {
        spatial,
        ..Config::default()
    };
    let judged = Pipeline::new(gl, SIZE, config).and_then(|mut pipeline| {
        let judged = measure::run(gl, clock, &mut pipeline, floor, REFRESH, Ticks::Refresh);
        let freed = pipeline.free(gl);
        let judged = judged?;
        freed.map(|()| judged)
    });
    let size = format!("{}x{}", SIZE.width, SIZE.height);
    let needs = match floor {
        Floor::Any => return None,
        Floor::Refresh => words::REFRESH_FLOOR.to_owned(),
        Floor::PerSecond(n) => n.to_string(),
    };
    let fps = |m: &measure::Measured| (m.millihertz() / 1_000).to_string();
    Some(match judged {
        Ok(Judged::Unmeasured) => return None,
        Ok(Judged::Met(m)) => words::floor_met(&look.name, &fps(&m), &size, name, &needs),
        Ok(Judged::Missed { measured, .. }) => {
            words::floor_missed(&look.name, &fps(&measured), &size, name, &needs)
        }
        Err(e) => words::floor_failed(&look.name, name, &e.to_string()),
    })
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    //! The notes on llvmpipe, with each frame of the run taking the time
    //! a test gives, so no test reads the wall clock.

    use std::num::NonZeroU16;
    use std::path::Path;
    use std::time::Duration;

    use vtium_render::gpu::measure::Clock;
    use vtium_settings::vtlook::Vtlook;

    use super::{Gpu, MinFps, PlatformGl, note, words};
    use crate::scratch::Scratch;

    /// A clock on which each frame of the run takes `step`.
    struct Given {
        at: Duration,
        step: Duration,
    }

    impl Clock for Given {
        fn now(&mut self) -> Duration {
            self.at = self.at.saturating_add(self.step);
            self.at
        }
    }

    fn given(step: Duration) -> Given {
        Given {
            at: Duration::ZERO,
            step,
        }
    }

    /// The vtlook `film`, an inverting spatial filter with `requires` as
    /// its `[requires]` lines, read from `dir`.
    fn film(dir: &Path, requires: &str) -> Vtlook {
        use std::os::unix::fs::PermissionsExt;
        let write = |file: &Path, text: &str| {
            std::fs::write(file, text).unwrap();
            std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o644)).unwrap();
        };
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let shader = dir.join("invert.vtshader");
        write(
            &shader,
            "#pragma vtium shader 1\n#pragma vtium help \"Inverts each color.\"\n#pragma vtium license MIT\n#pragma vtium reach 0\n#pragma vtium reads 1\nvec4 apply(vec2 at) {\n    vec4 c = SPATIAL_IN(at);\n    return vec4(1.0 - c.rgb, c.a);\n}\n",
        );
        write(
            &dir.join("film.vtlook"),
            &format!("version = 1\n[spatial invert]\n[requires]\n{requires}\n"),
        );
        let (chosen, said) =
            crate::head::look::read_test_vtlook("a", "film", (&[dir], &[dir]), dir, &[shader]);
        assert_eq!(said, None);
        chosen.vtlook.unwrap()
    }

    fn llvmpipe() -> PlatformGl {
        let context = vtium_platform::gpu::Context::software().unwrap();
        assert!(context.renderer().contains("llvmpipe"));
        PlatformGl::new(context)
    }

    // check-config draws each vtlook's run on the GPU at 1920x1080 and
    // notes the rate it measured against the floor of a 60 Hz display:
    // frames of 10 ms meet `refresh`, frames of 1/41 s miss it and meet
    // a `look-min-fps` of 30, and a vtlook's `min-fps = 50` raises that
    // 30, which the same frames then miss.
    //
    // References:
    // - ADR-1304 D16: check-config, where it reaches a GPU, reports the measured rate before a look is installed.
    #[test]
    fn check_config_notes_each_vtlook_s_rate_against_its_floor() {
        let dir = Scratch::new("check-floors");
        let mut gl = llvmpipe();
        let thirty = MinFps::PerSecond(NonZeroU16::new(30).unwrap());
        let fps41 = Duration::from_nanos(1_000_000_000 / 41);
        let plain = film(&dir, "");
        let raised = film(&dir, "min-fps = 50");
        let at = "1920x1080";
        for (look, machine, step, said) in [
            (
                &plain,
                MinFps::Refresh,
                Duration::from_millis(10),
                words::floor_met("film", "100", at, "llvmpipe", words::REFRESH_FLOOR),
            ),
            (
                &plain,
                MinFps::Refresh,
                fps41,
                words::floor_missed("film", "41", at, "llvmpipe", words::REFRESH_FLOOR),
            ),
            (
                &plain,
                thirty,
                fps41,
                words::floor_met("film", "41", at, "llvmpipe", "30"),
            ),
            (
                &raised,
                thirty,
                fps41,
                words::floor_missed("film", "41", at, "llvmpipe", "50"),
            ),
        ] {
            assert_eq!(
                note(&mut gl, "llvmpipe", look, machine, &mut given(step)),
                Some(said)
            );
        }
        assert_eq!(gl.ledger().live(), (0, 0, 0), "the run frees what it made");
    }

    // check-config gives the GPU's note for each vtlook that reads, beside
    // its other notes, and none for a vtlook with errors.
    #[test]
    fn check_config_gives_the_gpu_s_note_for_each_vtlook_that_reads() {
        use super::super::resources::{Shading, vtlook_findings};
        let dir = Scratch::new("check-floors-findings");
        film(&dir, "");
        std::fs::write(dir.join("odd.vtlook"), "version = 1\n[spatial wobble]\n").unwrap();
        let trust = vtium_settings::Trust::owner(rustix::process::geteuid().as_raw()).below(&dir);
        let measured = |look: &Vtlook| Some(format!("measured {}", look.name));
        let shading = Shading {
            folders: &[&dir],
            gpu: true,
            floors: Some(&measured),
        };
        let looks = [
            ("warm".to_owned(), "film".to_owned(), 3),
            ("cold".to_owned(), "odd".to_owned(), 7),
        ];
        let (counted, notes) = vtlook_findings(
            None,
            Path::new("/etc/vtium/vtium.conf"),
            &looks,
            &[&dir],
            &shading,
            &trust,
            &super::super::tests::palette_gate(&dir),
        );
        assert_eq!(notes, ["measured film"]);
        assert_eq!(counted.len(), 2, "odd's errors: {counted:#?}");
    }

    // Under `look-min-fps = any`, with a vtlook that sets no floor of its
    // own, check-config measures nothing and opens no GPU.
    #[test]
    fn a_floor_of_any_opens_no_gpu() {
        let dir = Scratch::new("check-floors-any");
        let mut gpu = Gpu::first_render_node();
        let any = film(&dir, "min-fps = any");
        let slow = Duration::from_secs(10);
        assert_eq!(gpu.note(&any, MinFps::Any, &mut given(slow)), None);
        assert!(gpu.opened.is_none(), "no GPU opened");
    }
}
