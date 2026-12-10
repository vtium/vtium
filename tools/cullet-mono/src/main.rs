//! Builds Cullet Mono, vtium's outline Terminus with Nerd Fonts' icons,
//! from pinned sources, and checks what it built. README.md says what the
//! build needs and how to run it.
//!
//! `cullet-mono build --out DIR` fetches the pinned sources into a cache,
//! patches each Terminus (TTF) face with Nerd Fonts' patcher under
//! FontForge, and writes the faces, their notices and a record of the build
//! into DIR. FontForge runs in the pinned image of `Containerfile` when
//! docker or podman answers, and on the host otherwise, as `container.rs`
//! explains. `cullet-mono check DIR` checks faces built earlier, without
//! building them again. Both exit with status 1 and list every failed
//! check when a face is not the one `pins.tsv` pins.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::process::ExitCode;

mod build;
mod check;
mod container;
mod digits;
mod finish;
mod glyphs;
mod pins;
mod recipe;
mod sfnt;
#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod stand_in;

/// SHA-256 from vtium-font's own implementation, included by path so that
/// this tool needs no crate and no dependency on the main workspace.
#[path = "../../../crates/vtium-font/src/sha256.rs"]
#[allow(dead_code)]
mod sha256;

const USAGE: &str = "usage: cullet-mono build --out DIR [--cache DIR] [--run auto|host|container]
       cullet-mono check DIR

build  fetches the pinned sources into the cache (default
       $XDG_CACHE_HOME/vtium/cullet-mono), patches both faces with FontForge,
       and writes them with their notices into DIR. FontForge runs in the
       pinned image when docker or podman answers, and on the host
       otherwise; --run host or --run container chooses one
check  checks the faces in DIR against pins.tsv without building them";

/// The options of `build`: the output folder, the cache and the run mode,
/// in any order, each once.
fn build_options(args: &[&str]) -> Option<(PathBuf, PathBuf, container::Mode)> {
    let (mut out, mut cache, mut mode) = (None, None, None);
    let mut rest = args.iter();
    while let Some(&option) = rest.next() {
        let value = *rest.next()?;
        let slot = match option {
            "--out" => &mut out,
            "--cache" => &mut cache,
            "--run" => &mut mode,
            _ => return None,
        };
        if slot.replace(value).is_some() {
            return None;
        }
    }
    let mode = match mode.map(container::Mode::parse).transpose() {
        Ok(mode) => mode.unwrap_or(container::Mode::Auto),
        Err(why) => {
            eprintln!("cullet-mono: {why}");
            return None;
        }
    };
    Some((
        PathBuf::from(out?),
        cache.map_or_else(build::cache_dir, PathBuf::from),
        mode,
    ))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["build", ref options @ ..] => match build_options(options) {
            Some((out, cache, mode)) => build::run(&out, &cache, mode),
            None => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        },
        ["check", dir] => check::dir(&PathBuf::from(dir)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problems) => {
            for problem in problems {
                eprintln!("cullet-mono: {problem}");
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;
    use container::Mode;

    #[test]
    fn build_takes_its_options_in_any_order_once_each() {
        let (out, cache, mode) =
            build_options(&["--run", "host", "--out", "o", "--cache", "c"]).unwrap();
        assert_eq!((out, cache, mode), ("o".into(), "c".into(), Mode::Host));
        let (out, _, mode) = build_options(&["--out", "o"]).unwrap();
        assert_eq!((out, mode), ("o".into(), Mode::Auto));
        assert_eq!(
            build_options(&["--out", "o", "--run", "container"])
                .unwrap()
                .2,
            Mode::Container
        );
        for bad in [
            &["--cache", "c"][..],
            &["--out"],
            &["--out", "o", "--out", "p"],
            &["--out", "o", "--run", "docker"],
            &["--out", "o", "--jobs", "2"],
        ] {
            assert!(build_options(bad).is_none(), "{bad:?}");
        }
    }
}
