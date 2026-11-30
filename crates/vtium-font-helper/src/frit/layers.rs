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
        .map_err(|_| "the file is not UTF-8 text.".to_owned())
}

/// Why the `layer=` line `note` names adds nothing to the set, for the
/// layer whose file is `file`: the reason, and that vtium draws the set
/// without it.
pub fn layer_why(file: &Path, note: &layer::Note) -> String {
    let name = &note.layer;
    let file = format!("{:?}", file.to_string_lossy());
    match &note.problem {
        layer::Problem::BadName => format!(
            "layer={name} does not name a layer. {} vtium draws the font set without it.",
            layer::NAME_RULE
        ),
        layer::Problem::Missing => format!(
            "the layer {name} is missing, because there is no file {file}. vtium draws the font set without that layer."
        ),
        layer::Problem::Unread(why) => format!(
            "vtium-config cannot read the layer {name} from {file}: {why} vtium draws the font set without that layer."
        ),
        layer::Problem::Invalid(e) => format!(
            "the layer {name} in {file} has an error: {e}. vtium draws the font set without that layer."
        ),
        layer::Problem::Twice(first) => {
            format!("the layer {name} is already on line {first}, so vtium leaves this line out.")
        }
        layer::Problem::RoleTaken { role, by, at } => format!(
            "the layer {name} is a second {role} layer, after {by} on line {at}. A font set holds one {role} layer, so vtium draws the font set without {name}."
        ),
        layer::Problem::TooManySources(count) => format!(
            "the layer {name} would give the font set {count} sources, and a font set holds {} at most. vtium draws the font set without that layer.",
            layer::SET_SOURCES_MAX
        ),
        layer::Problem::TooLarge => format!(
            "the layer {name} would make the font set larger than {} bytes. vtium draws the font set without that layer.",
            layer::SET_BYTES_MAX
        ),
        layer::Problem::TooManyLayers => format!(
            "the font set has more than {} layer= lines, so vtium does not read the layer {name}.",
            layer::LAYERS_MAX
        ),
    }
}
