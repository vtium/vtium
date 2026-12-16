//! Writing the specimens, and judging what is committed against them.

use std::path::Path;

use crate::docs::{self, Content, Drawn};
use crate::draw::{Absent, Sources};
use crate::png;
use crate::profiles::{PROFILES, Profile};

/// Writes every file `docs::files` draws under `dir`, and removes each
/// file there it does not draw but `unapproved.tsv` and a skipped
/// profile's images. Returns the files written and the profiles skipped,
/// each with why.
pub fn write(dir: &Path, sources: &Sources) -> Result<Drawn, String> {
    let drawn = docs::files(&docs::unapproved(dir)?, sources)?;
    for stray in strays(dir, &drawn)? {
        std::fs::remove_file(dir.join(&stray)).map_err(|e| format!("{stray}: {e}"))?;
    }
    for (name, content) in &drawn.files {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let bytes = match content {
            Content::Png(img) => png::encode(img),
            Content::Text(t) => t.clone().into_bytes(),
        };
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(drawn)
}

/// What `check` finds. A difference in an accepted profile fails, in
/// `baselines` or, for a simulated render, in `simulations`, kept apart from
/// the baselines that judge vtium's drawing. A difference in an unapproved
/// profile is `drift`: reported, failing nothing (the operator,
/// 2026-10-28). A profile whose screens are not drawn here is `skipped`,
/// with why, when it is unapproved or when the caller names the other
/// job that judges it ([`Absent::JudgedBy`]). An accepted profile that
/// the caller tried and failed to draw is a fault in `baselines`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Faults {
    pub baselines: Vec<String>,
    pub simulations: Vec<String>,
    pub drift: Vec<String>,
    pub skipped: Vec<String>,
}

impl Faults {
    /// Whether the check fails.
    pub fn failed(&self) -> bool {
        !self.baselines.is_empty() || !self.simulations.is_empty()
    }

    fn push(&mut self, name: &str, unapproved: &[String], fault: String) {
        let unapproved = owner(name).is_some_and(|p| unapproved.iter().any(|n| n == p.name));
        if unapproved {
            self.drift.push(fault);
        } else if simulated(name) {
            self.simulations.push(fault);
        } else {
            self.baselines.push(fault);
        }
    }
}

/// The profile whose directory holds `name`.
fn owner(name: &str) -> Option<&'static Profile> {
    PROFILES
        .iter()
        .find(|p| Path::new(name).starts_with(docs::dir(p)))
}

/// Each fault of `dir` against what `docs::files` draws: a file missing,
/// differing, unreadable, or there and not drawn, each in its kind.
pub fn check(dir: &Path, sources: &Sources) -> Result<Faults, String> {
    let unapproved = docs::unapproved(dir)?;
    let drawn = docs::files(&unapproved, sources)?;
    let mut faults = Faults::default();
    // an accepted profile goes undrawn here only when the caller names
    // the job that draws and judges it; one the caller failed to draw
    // fails, so a missing font never hides an accepted profile's
    // regression
    for (p, why) in &drawn.skipped {
        match why {
            _ if unapproved.iter().any(|n| n == p.name) => {
                faults.skipped.push(format!("{}: {why}", p.name));
            }
            Absent::JudgedBy(judge) => faults.skipped.push(format!(
                "{}: accepted, and drawn and judged by {judge}",
                p.name
            )),
            Absent::Failed(why) => faults
                .baselines
                .push(format!("{}: accepted, and not drawn here: {why}", p.name)),
        }
    }
    for stray in strays(dir, &drawn)? {
        faults.push(
            &stray,
            &unapproved,
            format!("{stray}: not drawn by the profile table"),
        );
    }
    for (name, want) in &drawn.files {
        let bytes = match std::fs::read(dir.join(name)) {
            Ok(b) => b,
            Err(e) => {
                faults.push(name, &unapproved, format!("{name}: {e}"));
                continue;
            }
        };
        let fault = match want {
            Content::Text(t) if t.as_bytes() != bytes => Some(format!(
                "{name}: differs from what the profile table writes"
            )),
            Content::Text(_) => None,
            Content::Png(img) => match png::decode(&bytes) {
                Err(e) => Some(format!("{name}: {e}")),
                Ok(got) if (got.width, got.height) != (img.width, img.height) => Some(format!(
                    "{name}: {}x{}, drawn {}x{}",
                    got.width, got.height, img.width, img.height
                )),
                Ok(got) => {
                    let differ = got
                        .rgb
                        .chunks(3)
                        .zip(img.rgb.chunks(3))
                        .filter(|(a, b)| a != b)
                        .count();
                    (differ > 0).then(|| format!("{name}: {differ} pixels differ from the drawing"))
                }
            },
        };
        if let Some(f) = fault {
            faults.push(name, &unapproved, f);
        }
    }
    faults.baselines.sort();
    faults.simulations.sort();
    faults.drift.sort();
    Ok(faults)
}

/// The files under `dir` that `drawn` does not hold, but `unapproved.tsv`
/// and the screens and collage of a profile skipped here, which are
/// neither drawn nor judged.
fn strays(dir: &Path, drawn: &Drawn) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    walk(dir, dir, &mut found)?;
    let skipped_image = |f: &str| {
        drawn.skipped.iter().any(|(p, _)| {
            let d = docs::dir(p);
            p.layout().is_ok_and(|l| {
                docs::image_names(docs::screen_count(p, &l))
                    .iter()
                    .any(|n| f == format!("{d}/{n}"))
            })
        })
    };
    Ok(found
        .into_iter()
        .filter(|f| {
            f != vtium_unapproved::FILE && !drawn.files.contains_key(f) && !skipped_image(f)
        })
        .collect())
}

/// Whether `name` is one of the simulated renders' files.
fn simulated(name: &str) -> bool {
    Path::new(name).starts_with(docs::SIMULATED)
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        // the entry's own type, so a symbolic link is listed and never
        // followed: a link to a directory above cannot loop the walk
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            walk(root, &path, out)?;
        } else if let Ok(rel) = path.strip_prefix(root) {
            out.push(rel.to_string_lossy().into_owned());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sources a test draws with: no default set, no desktop set and no
    /// tiny5 set, each failed with no other job named, so the profiles
    /// drawn from them are skipped while unapproved and fail once
    /// accepted.
    fn sources() -> Sources {
        Sources {
            default: Err(Absent::Failed("not built in this test".to_owned())),
            desktop: Err(Absent::Failed("not built in this test".to_owned())),
            tiny5: Err(Absent::Failed("not built in this test".to_owned())),
        }
    }

    /// The profiles drawn from fetched fonts as unapproved, so a test that
    /// does not draw them may skip them.
    const OUTLINE: &str = concat!(
        "320x240-tiny5\tnew\n640x480-gray16\tnew\n640x480\tnew\n800x480\tnew\n",
        "1366x768\tnew\n1920x1080\tnew\n2560x1440\tnew\n"
    );

    /// The profiles drawn from fetched fonts, as `check` names them when it
    /// skips them, each with `why`.
    fn outline_skipped(why: &str) -> Vec<String> {
        [
            "320x240-tiny5",
            "640x480-gray16",
            "640x480",
            "800x480",
            "1366x768",
            "1920x1080",
            "2560x1440",
        ]
        .map(|p| format!("{p}: {why}"))
        .to_vec()
    }

    /// A directory of a test's own, removed when the test ends, whether
    /// it passes or fails.
    struct Scratch(std::path::PathBuf);

    impl std::ops::Deref for Scratch {
        type Target = Path;

        fn deref(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A fresh drawing of the specimens in a directory of this test's own,
    /// with `unapproved` as its unapproved.tsv.
    fn drawn(name: &str, unapproved: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("vtium-specimens-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("unapproved.tsv"), unapproved).unwrap();
        let dir = Scratch(dir);
        write(&dir, &sources()).unwrap();
        dir
    }

    /// Flips one pixel of the PNG at `path`.
    fn plant(path: &Path) {
        let mut img = png::decode(&std::fs::read(path).unwrap()).unwrap();
        img.rgb[0] ^= 0xff;
        std::fs::write(path, png::encode(&img)).unwrap();
    }

    // A simulated render that is stale, missing or stray is a fault of its
    // own kind, apart from the baselines that judge vtium's drawing.
    #[test]
    fn a_stale_or_stray_simulation_is_its_own_fault() {
        let dir = drawn("sim", OUTLINE);
        let clean = check(&dir, &sources()).unwrap();
        assert!(!clean.failed(), "{clean:?}");
        let sim = dir.join("simulated/320x240-gray4");
        plant(&sim.join("screen-1.png"));
        std::fs::write(sim.join("extra.png"), b"").unwrap();
        let faults = check(&dir, &sources()).unwrap();
        assert!(faults.baselines.is_empty(), "{:?}", faults.baselines);
        assert_eq!(
            faults.simulations,
            [
                "simulated/320x240-gray4/extra.png: not drawn by the profile table",
                "simulated/320x240-gray4/screen-1.png: 1 pixels differ from the drawing",
            ]
        );
    }

    // A moved pixel fails an accepted profile, and is drift in a
    // unapproved one, which fails nothing (the operator, 2026-10-28).
    #[test]
    fn an_unapproved_profile_drifts_and_an_accepted_one_fails() {
        let dir = drawn("drift", &format!("{OUTLINE}320x240\tunder review\n"));
        plant(&dir.join("320x240/screen-1.png"));
        plant(&dir.join("480x320/screen-1.png"));
        let faults = check(&dir, &sources()).unwrap();
        assert_eq!(
            faults.drift,
            ["320x240/screen-1.png: 1 pixels differ from the drawing"]
        );
        assert_eq!(
            faults.baselines,
            ["480x320/screen-1.png: 1 pixels differ from the drawing"]
        );
        assert!(faults.failed());
    }

    // An unapproved profile whose set is not at hand is skipped and says
    // why; its committed screens and collage are neither judged nor
    // strays, any other file there is, and its text is judged still.
    #[test]
    fn an_unapproved_profile_not_drawn_here_is_skipped_with_why() {
        let dir = drawn("skip", OUTLINE);
        std::fs::write(dir.join("1920x1080/screen-1.png"), b"anything").unwrap();
        std::fs::write(dir.join("1920x1080/collage.png"), b"anything").unwrap();
        std::fs::write(dir.join("1920x1080/extra.png"), b"anything").unwrap();
        std::fs::write(dir.join("1920x1080/screen-99.png"), b"anything").unwrap();
        let faults = check(&dir, &sources()).unwrap();
        assert_eq!(faults.skipped, outline_skipped("not built in this test"));
        assert_eq!(
            faults.drift,
            [
                "1920x1080/extra.png: not drawn by the profile table",
                "1920x1080/screen-99.png: not drawn by the profile table",
            ]
        );
        assert!(!faults.failed(), "{faults:?}");
        std::fs::write(dir.join("1920x1080/vtium.conf"), b"").unwrap();
        let faults = check(&dir, &sources()).unwrap();
        assert!(
            faults.drift.contains(
                &"1920x1080/vtium.conf: differs from what the profile table writes".to_owned()
            ),
            "{:?}",
            faults.drift
        );
    }

    // An accepted profile that the caller failed to draw, naming no other
    // job that judges it, fails with why: a missing font never hides an
    // accepted profile's regression.
    #[test]
    fn an_accepted_profile_not_drawn_here_fails() {
        let unapproved = OUTLINE.replace("1920x1080\tnew\n", "");
        let dir = drawn("skip-accepted", &unapproved);
        let faults = check(&dir, &sources()).unwrap();
        let mut skipped = outline_skipped("not built in this test");
        skipped.retain(|s| !s.starts_with("1920x1080"));
        assert_eq!(faults.skipped, skipped);
        assert_eq!(
            faults.baselines,
            ["1920x1080: accepted, and not drawn here: not built in this test"]
        );
        assert!(faults.failed());
    }

    // An accepted profile whose set the caller does not generate, naming
    // the job that judges it, is skipped with that job's name and fails
    // nothing; in the same check, an accepted profile whose set failed
    // still fails. Its text is judged still.
    #[test]
    fn an_accepted_profile_another_job_judges_is_skipped() {
        let dir = drawn("judged-elsewhere", "");
        let sources = Sources {
            default: Err(Absent::JudgedBy("the other job")),
            desktop: Err(Absent::JudgedBy("the other job")),
            tiny5: Err(Absent::Failed("not built in this test".to_owned())),
        };
        let faults = check(&dir, &sources).unwrap();
        let mut skipped = outline_skipped("accepted, and drawn and judged by the other job");
        skipped.retain(|s| !s.starts_with("320x240-tiny5"));
        assert_eq!(faults.skipped, skipped);
        assert_eq!(
            faults.baselines,
            ["320x240-tiny5: accepted, and not drawn here: not built in this test"]
        );
        let sources = Sources {
            default: Err(Absent::JudgedBy("the other job")),
            desktop: Err(Absent::JudgedBy("the other job")),
            tiny5: Err(Absent::JudgedBy("the other job")),
        };
        let faults = check(&dir, &sources).unwrap();
        assert!(!faults.failed(), "{faults:?}");
        assert_eq!(faults.skipped.len(), 7, "{:?}", faults.skipped);
        std::fs::write(dir.join("1920x1080/vtium.conf"), b"").unwrap();
        let faults = check(&dir, &sources).unwrap();
        assert_eq!(
            faults.baselines,
            ["1920x1080/vtium.conf: differs from what the profile table writes"]
        );
    }

    // A directory symbolic link back up the tree is listed, not walked.
    #[test]
    fn a_symlink_loop_is_not_walked() {
        let dir = drawn("loop", OUTLINE);
        std::os::unix::fs::symlink(&*dir, dir.join("320x240/loop")).unwrap();
        let faults = check(&dir, &sources()).unwrap();
        assert_eq!(
            faults.baselines,
            ["320x240/loop: not drawn by the profile table"]
        );
    }
}
