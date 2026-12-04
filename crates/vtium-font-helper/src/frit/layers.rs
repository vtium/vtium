//! A frit's layers, the files in the `layers/` folder of the frits'
//! directory whose sources a `layer=` line adds: where a layer's file is,
//! how its text is read, where each line of a frit with its layers in
//! place came from, and the messages for a `layer=` line that adds nothing
//! and for a layer's line that vtium ignores.
//!
//! References:
//! - ADR-1204 D5: layers, read from the `layers/` folder of the frits'
//!   directory, and their sources put in place.

use std::path::{Path, PathBuf};

use vtium_font::set::layer;

use super::{FRIT_BYTES_MAX, FritError, IGNORED, Place};
use crate::words;

/// The warning for the line `ignored` of the layer in `file`, which the
/// layer reader leaves blank because a layer cannot hold it. The rest of
/// the layer and of the font set still reads.
pub fn ignored_warning(file: &Path, ignored: &layer::Ignored) -> FritError {
    FritError {
        file: file.to_owned(),
        line: ignored.line,
        why: format!("{} {IGNORED}", ignored.why),
    }
}

/// Where each line of `spliced`, a frit's text with its layers in place,
/// came from: the frit's own lines from `file`, and each layer's lines
/// from its file in the layers' folder `layers`.
pub(super) fn places(spliced: &str, file: &Path, layers: &Path) -> Vec<Place> {
    layer::lines(spliced)
        .into_iter()
        .map(|line| match line {
            layer::Line::Set(n) => Place {
                file: file.to_owned(),
                line: n,
                own: n,
            },
            layer::Line::Layer { name, line, at } => Place {
                file: layers.join(format!("{name}{}", layer::SUFFIX)),
                line,
                own: at,
            },
        })
        .collect()
}

/// The file of the layer `name` in the layers' folder `layers`.
pub fn layer_file(layers: &Path, name: &str) -> PathBuf {
    layers.join(format!("{name}{}", layer::SUFFIX))
}

/// The text of the layer `name` in the layers' folder `layers`, as
/// [`layer::expand`] reads a layer: `None` when there is no such file, and
/// why when it cannot be read, worded to follow "because".
pub fn read_layer(layers: &Path, name: &str) -> Result<Option<String>, String> {
    let file = layer_file(layers, name);
    if std::fs::symlink_metadata(&file).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
        return Ok(None);
    }
    let bytes = crate::sources::read_regular(&file, FRIT_BYTES_MAX as u64)
        .map_err(|why| format!("{why}."))?;
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| words::FILE_UTF_8_TEXT.to_owned())
}

/// Why the `layer=` line `note` names adds nothing to the set, for the
/// layer whose file is `file`: the reason, and that vtium draws the set
/// without it.
pub fn layer_why(file: &Path, note: &layer::Note) -> String {
    let name = &note.layer;
    let file = format!("{:?}", file.to_string_lossy());
    match &note.problem {
        layer::Problem::BadName => words::layer_name_does_name_layer_vtium(name, layer::NAME_RULE),
        layer::Problem::Missing => words::layer_name_missing_because_there_no(name, &file),
        layer::Problem::Unread(why) => words::vtium_config_cannot_read_layer_name(name, &file, why),
        layer::Problem::Invalid(e) => words::layer_name_file_error_e_vtium(name, &file, e),
        layer::Problem::Twice(first) => words::layer_name_already_line_first_so(name, first),
        layer::Problem::RoleTaken { role, by, at } => {
            words::layer_name_second_role_layer_after(name, role, by, at)
        }
        layer::Problem::TooManySources(count) => {
            words::layer_name_would_give_font_set(name, count, layer::SET_SOURCES_MAX)
        }
        layer::Problem::TooLarge => {
            words::layer_name_would_make_font_set(name, layer::SET_BYTES_MAX)
        }
        layer::Problem::TooManyLayers => {
            words::font_set_more_than_layer_lines(layer::LAYERS_MAX, name)
        }
    }
}
