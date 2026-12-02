//! Where the build runs FontForge and Python: on the host, or in the
//! pinned image that `Containerfile` describes.
//!
//! FontForge writes other bytes when its build, its Python or its C
//! library differ, and `pins.tsv` pins the bytes that Arch's FontForge
//! 20251009-5 writes. So a machine with a container runtime runs FontForge
//! in an image that holds exactly that FontForge, and builds the same faces
//! whatever the machine has installed. A machine without one, such as a
//! package build, runs the host's FontForge as before.
//!
//! In the container the build runs as the invoking user, with no network,
//! no capabilities and a read-only root. It mounts only the output folder,
//! where the work folder lies, and the source cache, read-only. It hands
//! the container the same variables that the host build hands FontForge,
//! apart from `PATH`, which stays the image's own.
//!
//! References:
//! - ADR-1204 D2, "vtium's own outline Terminus", and its note of
//!   2026-12-02 on building Cullet Mono in a pinned container.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::recipe;

/// How the build chooses where FontForge runs: `auto`, `host` or
/// `container`, from `--run` or `CULLET_MONO_RUN`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// In the image when a container runtime answers, on the host
    /// otherwise.
    Auto,
    /// On the host, with the FontForge and Python on `PATH`.
    Host,
    /// In the image; the build fails when no container runtime answers.
    Container,
}

impl Mode {
    /// The mode that `word` names, or why it names none.
    pub fn parse(word: &str) -> Result<Mode, String> {
        match word {
            "" | "auto" => Ok(Mode::Auto),
            "host" => Ok(Mode::Host),
            "container" => Ok(Mode::Container),
            _ => Err(format!(
                "--run takes auto, host or container, not \"{word}\""
            )),
        }
    }
}

/// A container runtime the build found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runtime {
    /// The runtime's program, as found on `PATH`.
    pub program: PathBuf,
    /// Podman runs without root by default, so it needs `--userns=keep-id`
    /// to give the files the build writes to the invoking user.
    pub podman: bool,
}

/// Where FontForge and Python run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Run {
    Host,
    Container(Runtime),
}

impl Run {
    /// How `build.tsv` names where the build ran.
    pub fn record(&self) -> String {
        match self {
            Run::Host => "host".into(),
            Run::Container(rt) => format!(
                "{} {}",
                if rt.podman { "podman" } else { "docker" },
                recipe::IMAGE_TAG
            ),
        }
    }
}

/// The runtimes the build looks for, in the order it tries them.
const RUNTIMES: [&str; 2] = ["docker", "podman"];

/// The file `name` in the first folder of `path` that holds it as an
/// executable file.
pub fn find_on(path: &OsStr, name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    std::env::split_paths(path)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(name))
        .find(|p| {
            p.metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

/// Whether the runtime `program` answers: `program info` ends well. A
/// docker whose daemon is down, or that this user may not reach, does not.
fn answers(program: &Path) -> bool {
    Command::new(program)
        .arg("info")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Whether the runtime `program` is podman, by what `program --version`
/// prints. A `docker` that is podman's stand-in for docker says so there.
fn is_podman(program: &Path) -> bool {
    Command::new(program)
        .arg("--version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .is_ok_and(|out| {
            String::from_utf8_lossy(&out.stdout)
                .to_ascii_lowercase()
                .contains("podman")
        })
}

/// Where the build runs in `mode`, with `path` as the `PATH` it searches
/// for docker and podman. In `auto` a machine where neither answers, such
/// as a package build, runs the host's FontForge.
pub fn choose(mode: Mode, path: Option<&OsStr>) -> Result<Run, String> {
    if mode == Mode::Host {
        return Ok(Run::Host);
    }
    let found = path.and_then(|path| {
        RUNTIMES.iter().find_map(|name| {
            find_on(path, name)
                .filter(|p| answers(p))
                .map(|program| Runtime {
                    podman: is_podman(&program),
                    program,
                })
        })
    });
    match (found, mode) {
        (Some(rt), _) => Ok(Run::Container(rt)),
        (None, Mode::Container) => Err(
            "--run container needs docker or podman, and neither is on PATH or answers `info`"
                .into(),
        ),
        (None, _) => Ok(Run::Host),
    }
}

/// The invoking user's real uid and gid, from `/proc/self/status`.
fn ids() -> Result<(u32, u32), String> {
    let status = std::fs::read_to_string("/proc/self/status")
        .map_err(|e| format!("/proc/self/status: {e}"))?;
    ids_from(&status).ok_or_else(|| "/proc/self/status names no Uid and Gid".into())
}

/// The real uid and gid in the text of `/proc/self/status`.
fn ids_from(status: &str) -> Option<(u32, u32)> {
    let real = |key: &str| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(key))
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|v| v.parse().ok())
    };
    Some((real("Uid:")?, real("Gid:")?))
}

/// The folder that holds `Containerfile`.
fn image_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// Makes sure the image is there: the runtime builds it from
/// `Containerfile` once, under the tag that names its pins, and reuses it
/// from then on. The build context is an empty folder in `work`, so no
/// file of the tree goes into the image.
pub fn ensure_image(rt: &Runtime, work: &Path) -> Result<(), String> {
    let have = Command::new(&rt.program)
        .args(["image", "inspect", recipe::IMAGE_TAG])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if have {
        return Ok(());
    }
    let context = work.join("image-context");
    std::fs::create_dir_all(&context).map_err(|e| format!("{}: {e}", context.display()))?;
    println!(
        "Building the image {} from {}, once: {} with FontForge {} from the Arch Linux Archive of {}",
        recipe::IMAGE_TAG,
        image_dir().join("Containerfile").display(),
        recipe::IMAGE_BASE,
        recipe::IMAGE_FONTFORGE,
        recipe::IMAGE_ARCHIVE_DATE
    );
    let status = Command::new(&rt.program)
        .args(["build", "--tag", recipe::IMAGE_TAG, "--file"])
        .arg(image_dir().join("Containerfile"))
        .arg(&context)
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("cannot run {}: {e}", rt.program.display()))?;
    let _ = std::fs::remove_dir_all(&context);
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "{} could not build the image {}: {status}",
            rt.program.display(),
            recipe::IMAGE_TAG
        ))
    }
}

/// The folders the container mounts at their own paths: `out`, read and
/// write, and `cache`, read-only.
#[derive(Clone, Debug)]
pub struct Mounts {
    pub out: PathBuf,
    pub cache: PathBuf,
}

/// A command that runs `program` with `args` in the image, in the folder
/// `work`, with the variables `env` and the runtime's own environment left
/// as the invoking user's.
pub fn command(
    rt: &Runtime,
    mounts: &Mounts,
    work: &Path,
    env: &[(&str, OsString)],
    program: &str,
) -> Result<Command, String> {
    let (uid, gid) = ids()?;
    Ok(run_command(rt, uid, gid, mounts, work, env, program))
}

fn run_command(
    rt: &Runtime,
    uid: u32,
    gid: u32,
    mounts: &Mounts,
    work: &Path,
    env: &[(&str, OsString)],
    program: &str,
) -> Command {
    let mut command = Command::new(&rt.program);
    command.args(["run", "--rm", "--pull=never", "--network=none"]);
    command.arg(format!("--user={uid}:{gid}"));
    if rt.podman {
        command.arg("--userns=keep-id");
    }
    command.args([
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges",
        "--read-only",
        "--tmpfs=/tmp",
    ]);
    let mut volume = |path: &Path, mode: &str| {
        let mut v = OsString::from("--volume=");
        v.push(path);
        v.push(":");
        v.push(path);
        v.push(mode);
        command.arg(v);
    };
    volume(&mounts.out, ":rw");
    volume(&mounts.cache, ":ro");
    let mut workdir = OsString::from("--workdir=");
    workdir.push(work);
    command.arg(workdir);
    for (name, value) in env {
        let mut e = OsString::from("--env=");
        e.push(name);
        e.push("=");
        e.push(value);
        command.arg(e);
    }
    command
        .arg(format!("--entrypoint={program}"))
        .arg(recipe::IMAGE_TAG);
    command
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "cullet-mono-test-{}-container-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A stand-in for a program: `--version` prints `name version 1`, and
    /// every other call, such as `info`, ends with `status`.
    fn stand_in(dir: &Path, name: &str, status: u8) {
        let path = dir.join(name);
        fs::write(
            &path,
            format!(
                "#!/bin/sh\n[ \"$1\" = --version ] && {{ echo '{name} version 1'; exit 0; }}\nexit {status}\n"
            ),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn a_machine_without_docker_or_podman_builds_on_the_host() {
        let dir = scratch("none");
        let bin = dir.join("bin");
        fs::create_dir_all(&bin).unwrap();
        // what the build needs on the host, and no runtime
        for tool in ["fontforge", "python3", "curl"] {
            stand_in(&bin, tool, 0);
        }
        let path = std::env::join_paths([&bin]).unwrap();
        assert_eq!(choose(Mode::Auto, Some(&path)).unwrap(), Run::Host);
        assert_eq!(choose(Mode::Auto, None).unwrap(), Run::Host);
        assert_eq!(choose(Mode::Host, Some(&path)).unwrap(), Run::Host);
        let err = choose(Mode::Container, Some(&path)).unwrap_err();
        assert!(err.contains("needs docker or podman"), "{err}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_runtime_that_answers_runs_the_build_in_the_image() {
        let dir = scratch("runtimes");
        let (first, second) = (dir.join("a"), dir.join("b"));
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&second).unwrap();
        // a docker whose daemon does not answer, and a podman that does
        stand_in(&first, "docker", 1);
        stand_in(&second, "podman", 0);
        let path = std::env::join_paths([&first, &second]).unwrap();
        let podman = Run::Container(Runtime {
            program: second.join("podman"),
            podman: true,
        });
        assert_eq!(choose(Mode::Auto, Some(&path)).unwrap(), podman);
        assert_eq!(choose(Mode::Container, Some(&path)).unwrap(), podman);
        assert_eq!(choose(Mode::Host, Some(&path)).unwrap(), Run::Host);
        // docker comes first when it answers
        stand_in(&first, "docker", 0);
        let docker = Run::Container(Runtime {
            program: first.join("docker"),
            podman: false,
        });
        assert_eq!(choose(Mode::Auto, Some(&path)).unwrap(), docker);
        // a docker that is podman's stand-in runs as podman
        fs::write(
            first.join("docker"),
            "#!/bin/sh\n[ \"$1\" = --version ] && echo 'podman version 5.0.0'\nexit 0\n",
        )
        .unwrap();
        assert_eq!(
            choose(Mode::Auto, Some(&path)).unwrap(),
            Run::Container(Runtime {
                program: first.join("docker"),
                podman: true,
            })
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_run_mode_is_auto_host_or_container() {
        assert_eq!(Mode::parse("").unwrap(), Mode::Auto);
        assert_eq!(Mode::parse("auto").unwrap(), Mode::Auto);
        assert_eq!(Mode::parse("host").unwrap(), Mode::Host);
        assert_eq!(Mode::parse("container").unwrap(), Mode::Container);
        assert!(Mode::parse("docker").is_err());
    }

    #[test]
    fn the_real_uid_and_gid_come_from_proc() {
        let status = "Name:\tx\nUid:\t1001\t0\t0\t0\nGid:\t118\t0\t0\t0\n";
        assert_eq!(ids_from(status), Some((1001, 118)));
        assert_eq!(ids_from("Name:\tx\n"), None);
        assert!(ids().is_ok());
    }

    #[test]
    fn the_container_runs_as_the_user_with_two_mounts_and_no_network() {
        let mounts = Mounts {
            out: PathBuf::from("/o"),
            cache: PathBuf::from("/c"),
        };
        let env = [("HOME", OsString::from("/o/work/home"))];
        let args = |podman: bool| -> Vec<String> {
            let rt = Runtime {
                program: PathBuf::from("/usr/bin/x"),
                podman,
            };
            run_command(
                &rt,
                1001,
                118,
                &mounts,
                Path::new("/o/work"),
                &env,
                "fontforge",
            )
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
        };
        let docker = args(false);
        for want in [
            "--rm",
            "--pull=never",
            "--network=none",
            "--user=1001:118",
            "--cap-drop=ALL",
            "--security-opt=no-new-privileges",
            "--read-only",
            "--volume=/o:/o:rw",
            "--volume=/c:/c:ro",
            "--workdir=/o/work",
            "--env=HOME=/o/work/home",
            "--entrypoint=fontforge",
        ] {
            assert!(docker.iter().any(|a| a == want), "{want} in {docker:?}");
        }
        // the only volumes are the two folders, and nothing runs as root
        let volumes: Vec<_> = docker
            .iter()
            .filter(|a| a.starts_with("--volume"))
            .collect();
        assert_eq!(volumes.len(), 2, "{docker:?}");
        assert!(
            !docker
                .iter()
                .any(|a| a.contains("privileged") || a.contains("docker.sock"))
        );
        assert!(
            !docker.iter().any(|a| a.starts_with("--env=PATH")),
            "{docker:?}"
        );
        assert_eq!(docker.last().unwrap(), recipe::IMAGE_TAG);
        assert!(!docker.iter().any(|a| a == "--userns=keep-id"));
        assert!(args(true).iter().any(|a| a == "--userns=keep-id"));
    }

    #[test]
    fn the_containerfile_names_the_pins_that_the_tag_names() {
        let file = fs::read_to_string(image_dir().join("Containerfile")).unwrap();
        assert!(
            file.lines()
                .any(|l| l == format!("FROM {}", recipe::IMAGE_BASE)),
            "Containerfile's FROM is not {}",
            recipe::IMAGE_BASE
        );
        let server = format!(
            "https://archive.archlinux.org/repos/{}/$repo/os/$arch",
            recipe::IMAGE_ARCHIVE_DATE
        );
        assert!(file.contains(&server), "Containerfile reads no {server}");
        let date = recipe::IMAGE_ARCHIVE_DATE.replace('/', ".");
        assert!(
            recipe::IMAGE_TAG.contains(&date)
                && recipe::IMAGE_TAG.contains(recipe::IMAGE_FONTFORGE),
            "{} names {date} and fontforge {}",
            recipe::IMAGE_TAG,
            recipe::IMAGE_FONTFORGE
        );
        assert!(
            file.contains(&format!("FontForge {}", recipe::IMAGE_FONTFORGE)),
            "Containerfile's comment names FontForge {}",
            recipe::IMAGE_FONTFORGE
        );
    }
}
