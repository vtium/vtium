//! Any input as a shader file, read by the shader file reader.
//!
//! A shader file is a file root installs, and `vtium check-config` reads
//! one for any user, so its reader must never panic. A file that reads
//! cleanly declares reads from 1 to 25, and each parameter it declares
//! has a name a vtlook can write, is unique, and has a default of its kind
//! within its range. Its reach works out to a whole number of pixels, or
//! to none, at its defaults for a few frame sizes, without a panic. A
//! file that fails names at least one fault and at most `ERRORS_MAX`,
//! each on a line the file has, with no control character in its
//! message.
//!
//! The target leaves out the declaration a vtlook checks its section
//! against, which vtium keeps for the process once for each distinct
//! header, so that the target's memory does not grow with each input that
//! reads cleanly. The unit tests check that declaration.
//!
//! References:
//! - ADR-1304 D14: the shader file's grammar and the report of each fault.
//! - ADR-1304 D15: the header's lines, the reach and the reads.
#![no_main]

use std::path::Path;

use libfuzzer_sys::fuzz_target;
use vtium_render::filter::good_name;
use vtium_settings::ERRORS_MAX;
use vtium_settings::vtlook::{ParamDefault, ParamKind, Value, read_shader};

fuzz_target!(|data: &[u8]| {
    let pieces = data.split(|&b| b == b'\n').count();
    match read_shader("fuzz", Path::new("/etc/vtium/shaders/fuzz.vtshader"), data) {
        Ok(shader) => {
            assert!((1..=25).contains(&shader.reads));
            let mut values = Vec::new();
            for (i, p) in shader.params.iter().enumerate() {
                assert!(good_name(&p.name), "{:?}", p.name);
                assert!(shader.params.iter().take(i).all(|q| q.name != p.name));
                assert!((1..=pieces).contains(&p.line));
                match (&p.kind, p.default) {
                    (_, None) => {}
                    (ParamKind::Number { min, max }, Some(ParamDefault::Number(n))) => {
                        assert!(min <= max && (min..=max).contains(&&n));
                        values.push((p.name.as_str(), Value::Number(n)));
                    }
                    (ParamKind::Integer { min, max }, Some(ParamDefault::Integer(n))) => {
                        assert!(min <= max && (min..=max).contains(&&n));
                        values.push((p.name.as_str(), Value::Integer(n)));
                    }
                    (ParamKind::Choice(words), Some(ParamDefault::Choice(at))) => {
                        assert!(at < words.len());
                        assert!(words.iter().all(|w| good_name(w)));
                    }
                    (ParamKind::Color, Some(ParamDefault::Color(_)))
                    | (ParamKind::Switch, Some(ParamDefault::Switch(_))) => {}
                    (kind, default) => panic!("{kind:?} with {default:?}"),
                }
            }
            for (w, h) in [(1, 1), (1920, 1080), (3840, 2160), (u32::MAX, u32::MAX)] {
                let _pixels = shader.reach.pixels(&values, w, h);
            }
        }
        Err(faults) => {
            assert!(!faults.faults.is_empty());
            assert!(faults.faults.len() <= ERRORS_MAX);
            for f in &faults.faults {
                if let Some(n) = f.line {
                    assert!((1..=pieces).contains(&n), "line {n} of {pieces}");
                }
                assert!(!f.message.chars().any(|c| c.is_control()), "{:?}", f.message);
            }
        }
    }
});
