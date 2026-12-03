//! The reader of a frit's text, where a frit is a font set file: the keys
//! it knows, and the reading of a frit, of a frit with its layers in
//! place and of a layer, line by line, with the origin a `source=` line
//! names. A malformed line or a bad value refuses the frit, and a key the
//! reader does not know, or a key where it cannot apply, is reported and
//! ignored alone.
//!
//! References:
//! - ADR-1200 D1: the frit's keys, and the refusal of the whole frit.
//! - ADR-1510 D2: an unknown or misplaced key is ignored alone, whatever
//!   its value.

use std::path::{Path, PathBuf};

use vtium_font::Style;
use vtium_font::set::{layer, scope};
use vtium_font::spacing::{Fit, LINE_SPACING_MAX};
use vtium_font::sprite::Range;

use super::layers::{ignored_warning, layer_file, layer_why, places, read_layer};
use super::needs::{cover, merged, need, need_misplaced};
use super::{
    Antialias, BUILTIN_SOURCES, CP_SIZES, Cover, FRIT_BYTES_MAX, FRIT_CELL_MAX, FRIT_CELL_MIN,
    FRIT_LINE_MAX, FRIT_SIZE_MAX, FRIT_SIZE_MIN, FRIT_SOURCES_MAX, Frit, FritError,
    GLYPH_SOURCE_RANGES, Hinting, IGNORED, Needs, Origin, Place, RESERVED, Render, RenderLine,
    ScriptSource, SetFit, Source, parse_cell, place_in, style, valid_name,
};

/// The range `glyph-source-<range>=` names by `name`, or `None` for a name
/// that is not one of [`GLYPH_SOURCE_RANGES`].
fn glyph_source_range(name: &str) -> Option<Range> {
    GLYPH_SOURCE_RANGES
        .iter()
        .find(|&&(n, _)| n == name)
        .map(|&(_, range)| range)
}

/// The keys of a frit and its layers, apart from `glyph-source-<range>=`,
/// whose ranges are [`GLYPH_SOURCE_RANGES`].
pub(super) const KEYS: [&str; 23] = [
    "name",
    "source",
    "layer",
    "unimap",
    "cover",
    "cp-size",
    "script-source",
    "strike",
    "version",
    "check",
    "sha256",
    "url",
    "style",
    "fit",
    "render",
    "size",
    "cell",
    "antialias",
    "hinting",
    "line-spacing",
    "license",
    "compress",
    "glyph-source",
];

/// Whether `key` is a key of a frit, `glyph-source-<range>=` included.
fn known(key: &str) -> bool {
    KEYS.contains(&key)
        || key
            .strip_prefix("glyph-source-")
            .is_some_and(|range| glyph_source_range(range).is_some())
}

/// Which kind of text the reader reads: a frit's own text; a frit's text
/// with its layers in place, as [`layer::expand`] gives it; or a layer,
/// whose `role=` line the reader has already read and left blank.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    Set,
    Spliced,
    Layer,
}

impl Frit {
    /// Reads and parses the frit at `path`, a file at the top of the frits'
    /// directory, whose layers are therefore in the `layers/` folder beside
    /// it ([`Frit::load_in`]).
    pub fn load(path: &Path) -> Result<Frit, FritError> {
        let frits = path.parent().unwrap_or(Path::new("/"));
        Frit::load_in(path, &frits.join(layer::DIR))
    }

    /// Reads and parses the frit at `path`, with the sources of each layer
    /// it names, from the layers' folder `layers`, in place of its
    /// `layer=` line, as the console hands the frit to the helper. A
    /// `layer=` line that adds nothing, such as one naming a missing layer
    /// or a layer whose structure is wrong, is a warning, and the set
    /// reads without that layer, as the console draws it. A line that a
    /// layer cannot hold, such as a key vtium does not know, is a warning
    /// that names the layer's file and line, and the layer's other lines
    /// stay in the set. A value in a layer that the reader refuses refuses
    /// the frit, as the helper refuses it, and the error names the layer's
    /// file and line.
    ///
    /// References:
    /// - ADR-1204 D5: layers, read from the `layers/` folder of the frits'
    ///   directory, and their sources put in place.
    pub fn load_in(path: &Path, layers: &Path) -> Result<Frit, FritError> {
        let err = |why: String| FritError {
            file: path.to_owned(),
            line: 0,
            why,
        };
        let bytes = crate::sources::read_regular(path, FRIT_BYTES_MAX as u64).map_err(err)?;
        let stem = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.strip_suffix(".vtfrit").unwrap_or(n))
            .unwrap_or_default();
        let own = Frit::parse(&bytes, path, stem)?;
        if own.layers.is_empty() {
            return Ok(own);
        }
        let file_of = |name: &str| layer_file(layers, name);
        let expanded = layer::expand(&own.text, &mut |name| read_layer(layers, name));
        let mut frit = Frit::parse_spliced(expanded.text.as_bytes(), path, stem, layers)?;
        // the layers' lines that the splice left blank, which the spliced
        // text no longer holds for the reader to report
        frit.warnings.extend(
            expanded
                .ignored
                .iter()
                .map(|ignored| ignored_warning(&file_of(&ignored.layer), &ignored.ignored)),
        );
        frit.warnings
            .extend(expanded.notes.iter().map(|note| FritError {
                file: path.to_owned(),
                line: note.line,
                why: layer_why(&file_of(&note.layer), note),
            }));
        frit.layers = own.layers;
        Ok(frit)
    }

    /// Reads a layer's bytes strictly, as a frit's are read: its structure
    /// first, `role=` and then sources and the keys that describe them,
    /// and then every value. `file` names it in errors and warnings, each
    /// naming the layer's own line, and `name` is the layer's name. The
    /// answer is the layer's role and a warning for each line vtium
    /// ignores, in the order of lines: a line the layer cannot hold, such
    /// as a key vtium does not know, and a source's key where it does not
    /// apply.
    ///
    /// References:
    /// - ADR-1510 D2: an unknown or misplaced key is reported with its
    ///   file and line, and ignored alone.
    pub fn parse_layer(
        bytes: &[u8],
        file: &Path,
        name: &str,
    ) -> Result<(layer::Role, Vec<FritError>), FritError> {
        let err = |line: usize, why: String| FritError {
            file: file.to_owned(),
            line,
            why,
        };
        let text = std::str::from_utf8(bytes)
            .map_err(|_| err(0, "the file is not UTF-8 text.".to_owned()))?;
        let parsed = layer::parse(text).map_err(|e| err(e.line, e.why))?;
        let read = Frit::parse_part(parsed.body.as_bytes(), (file, &[]), name, Part::Layer)?;
        let mut warnings: Vec<FritError> = parsed
            .ignored
            .iter()
            .map(|ignored| ignored_warning(file, ignored))
            .chain(read.warnings)
            .collect();
        warnings.sort_by_key(|warning| warning.line);
        Ok((parsed.role, warnings))
    }

    /// Parses a frit's bytes; `file` names it in errors and `stem` is the
    /// set's name when the frit gives none. A `layer=` line is read as the
    /// name of a layer and listed in [`Frit::layers`], and adds no source:
    /// [`Frit::load`] puts the layers' sources in place, as the console
    /// does before it hands a frit to the helper.
    pub fn parse(bytes: &[u8], file: &Path, stem: &str) -> Result<Frit, FritError> {
        Frit::parse_part(bytes, (file, &[]), stem, Part::Set)
    }

    /// Parses a frit's text with its layers in place, as
    /// [`layer::expand`] gives it, which the glyph helper is handed. Each
    /// source between a layer's opening `layer=NAME` line and its closing
    /// `layer=` line is that layer's, and each error and warning names the
    /// file and line its line came from: `file` for the frit's own lines,
    /// and the layer's file in the layers' folder `layers` for a layer's.
    pub fn parse_spliced(
        bytes: &[u8],
        file: &Path,
        stem: &str,
        layers: &Path,
    ) -> Result<Frit, FritError> {
        let text = String::from_utf8_lossy(bytes);
        let places = places(&text, file, layers);
        let mut frit = Frit::parse_part(bytes, (file, &places), stem, Part::Spliced)?;
        frit.places = places;
        Ok(frit)
    }

    /// Parses a frit's bytes, or for [`Part::Layer`] the lines of a layer
    /// after its `role=` line, which take no set name. `places` says where
    /// each line came from, for messages, and is empty for a text whose
    /// lines are all `file`'s own.
    fn parse_part(
        bytes: &[u8],
        (file, places): (&Path, &[Place]),
        stem: &str,
        part: Part,
    ) -> Result<Frit, FritError> {
        let err = |line: usize, why: &str| {
            let place = place_in(places, file, line);
            FritError {
                file: place.file,
                line: if line == 0 { 0 } else { place.line },
                why: why.to_owned(),
            }
        };
        if bytes.len() > FRIT_BYTES_MAX {
            return Err(err(
                0,
                &format!("the file is too large ({FRIT_BYTES_MAX} bytes at most)"),
            ));
        }
        let text = std::str::from_utf8(bytes).map_err(|_| err(0, "not UTF-8"))?;
        let mut name = None;
        let mut sources: Vec<Source> = Vec::new();
        let mut compress = false;
        let mut size = None;
        let mut cell = None;
        let mut antialias = None;
        let mut hinting = None;
        let mut line_spacing = None;
        // the set a `fit=` line is for: the last `source=` or `cover=`
        // line, its line and its ranges (`None` for a whole source)
        let mut set: Option<(usize, Option<Vec<Cover>>)> = None;
        let mut glyph_source = Vec::new();
        let mut license = None;
        let mut render: Vec<RenderLine> = Vec::new();
        let mut warnings = Vec::new();
        // the sources a `style=` line has named, by their place
        let mut styled: Vec<usize> = Vec::new();
        let mut layers: Vec<(usize, String)> = Vec::new();
        // the source that a source's key on each line describes, or why
        // it describes none
        let mut current_source = scope::CurrentSource::default();
        // whether the last line that named a font file was a `strike=`
        // line, so that a `sha256=` line gives that strike's hash
        let mut strike_open = false;
        // the layer whose lines a spliced text is reading, by its name
        let mut open: Option<String> = None;
        for (line, n) in text.split('\n').zip(1usize..) {
            if line.len() > FRIT_LINE_MAX {
                return Err(err(n, "the line is too long"));
            }
            if line.contains('\0') {
                return Err(err(n, "the line contains a NUL byte"));
            }
            let body = line.split('#').next().unwrap_or_default().trim();
            if body.is_empty() {
                continue;
            }
            // a line with no `=`, or with nothing before it, has no key,
            // so it is malformed and refuses the set, as in a layer
            let Some((key, value)) = body
                .split_once('=')
                .map(|(key, value)| (key.trim(), value.trim()))
                .filter(|(key, _)| !key.is_empty())
            else {
                return Err(err(n, "the line is not key=value"));
            };
            let describes = current_source.read(key, value);
            // a spliced text's `layer=` line with no name closes a layer's
            // lines, or stands for a `layer=` line that added nothing
            if part == Part::Spliced && key == "layer" && value.is_empty() {
                open = None;
                continue;
            }
            // A line that vtium reads no further: reported with its file
            // and line, and left out of the set, which reads on.
            macro_rules! ignore {
                ($why:expr) => {{
                    warnings.push(err(n, &format!("{} {IGNORED}", $why)));
                    continue;
                }};
            }
            // a key vtium does not know is ignored whatever its value,
            // since vtium cannot tell which values it takes
            if !known(key) {
                ignore!(format!("{key}= is not a key vtium knows."));
            }
            // A value that is empty or holds a control character is one
            // vtium cannot use. It refuses the set only where the key
            // applies: each arm below asks for a usable value once it has
            // found that its key applies on this line, and a key that does
            // not apply is ignored whatever its value.
            let unusable = if value.is_empty() {
                Some(format!("{key}= has no value"))
            } else if value.chars().any(char::is_control) {
                Some(format!("{key}= contains a control character"))
            } else {
                None
            };
            macro_rules! usable {
                () => {
                    if let Some(why) = &unusable {
                        return Err(err(n, why));
                    }
                };
            }
            let once = |seen: bool| {
                if seen {
                    Err(err(n, &format!("{key}= appears twice")))
                } else {
                    Ok(())
                }
            };
            // the lines of a layer describe the layer's sources, so a key
            // of the whole set, or one that only a frit's own source takes,
            // has nothing to act on there
            if (part == Part::Layer || open.is_some())
                && let Some(why) = layer::not_in_layer(key)
            {
                ignore!(why);
            }
            // the source a key that describes a source is for: the last
            // source= line, or why there is none for it
            let current = |sources: &[Source]| -> Result<usize, String> {
                match describes.why_nothing(key) {
                    Some(why) => Err(why),
                    None => sources
                        .len()
                        .checked_sub(1)
                        .ok_or_else(|| "there is no source line".to_owned()),
                }
            };
            match key {
                "layer" => {
                    usable!();
                    if !layer::valid_name(value) {
                        return Err(err(
                            n,
                            &format!("layer={value} does not name a layer. {}", layer::NAME_RULE),
                        ));
                    }
                    layers.push((n, value.to_owned()));
                    if part == Part::Spliced {
                        open = Some(value.to_owned());
                    }
                }
                "name" => {
                    usable!();
                    once(name.is_some())?;
                    name = Some(value.to_owned());
                }
                "source" => {
                    usable!();
                    if sources.len() >= FRIT_SOURCES_MAX {
                        return Err(err(
                            n,
                            &format!("too many sources (at most {FRIT_SOURCES_MAX})"),
                        ));
                    }
                    let origin = origin(value).map_err(|why| err(n, &why))?;
                    sources.push(Source {
                        spelling: value.to_owned(),
                        origin,
                        unimap: None,
                        cover: Vec::new(),
                        cp_size: None,
                        script_sources: Vec::new(),
                        strikes: Vec::new(),
                        style: Style::default(),
                        fits: Vec::new(),
                        line: n,
                        layer: open.clone(),
                        needs: Needs::default(),
                    });
                    strike_open = false;
                    set = Some((n, None));
                }
                "unimap" => {
                    let i = match current(&sources) {
                        Ok(i) => i,
                        Err(why) => ignore!(why),
                    };
                    let source = sources
                        .get_mut(i)
                        .ok_or_else(|| err(n, "there is no source line"))?;
                    once(source.unimap.is_some())?;
                    if matches!(
                        source.origin,
                        Origin::Builtin(_)
                            | Origin::Console(_)
                            | Origin::Outline(_)
                            | Origin::Bdf(_)
                            | Origin::Hex(_)
                    ) {
                        ignore!(
                            "unimap= is for a source without its own map, and the source above it maps its own characters."
                        );
                    }
                    usable!();
                    if value.contains('/') && !value.starts_with('/') {
                        return Err(err(
                            n,
                            "unimap= takes a kbd unimap name or an absolute path",
                        ));
                    }
                    source.unimap = Some(value.to_owned());
                }
                "cover" => {
                    let i = match current(&sources) {
                        Ok(i) => i,
                        Err(why) => ignore!(why),
                    };
                    usable!();
                    let ranges = cover(value).map_err(|why| err(n, &why))?;
                    set = Some((n, Some(ranges.clone())));
                    if let Some(source) = sources.get_mut(i) {
                        source.cover = merged([std::mem::take(&mut source.cover), ranges].concat());
                    }
                }
                "cp-size" => {
                    let i = match current(&sources) {
                        Ok(i) => i,
                        Err(why) => ignore!(why),
                    };
                    let source = sources
                        .get_mut(i)
                        .ok_or_else(|| err(n, "there is no source line"))?;
                    once(source.cp_size.is_some())?;
                    if !matches!(
                        source.origin,
                        Origin::Kbd(_) | Origin::Font(_) | Origin::File(_) | Origin::Vconsole
                    ) {
                        ignore!(
                            "cp-size= is for a CPI font, from a kbd:, font:, file: or vconsole source, and the source above it is not one."
                        );
                    }
                    usable!();
                    source.cp_size = Some(
                        value
                            .parse::<u32>()
                            .ok()
                            .filter(|s| CP_SIZES.contains(s) && !value.starts_with(['0', '+']))
                            .ok_or_else(|| err(n, "cp-size= is 8, 14 or 16"))?,
                    );
                }
                "script-source" => {
                    let i = match current(&sources) {
                        Ok(i) => i,
                        Err(why) => ignore!(why),
                    };
                    let source = sources
                        .get_mut(i)
                        .ok_or_else(|| err(n, "there is no source line"))?;
                    if !scope::takes_script_sources(&source.spelling) {
                        ignore!(
                            "script-source= is for a bitmap font, and the source above it is an outline font."
                        );
                    }
                    usable!();
                    let origin = match origin(value) {
                        Ok(o @ (Origin::Kbd(_) | Origin::File(_) | Origin::Bdf(_))) => o,
                        _ => {
                            return Err(err(
                                n,
                                "script-source= takes a smaller bitmap font as kbd:NAME, file:PATH or bdf:PATH",
                            ));
                        }
                    };
                    source.script_sources.push(ScriptSource {
                        spelling: value.to_owned(),
                        origin,
                        line: n,
                        sha256: None,
                    });
                    strike_open = false;
                }
                "strike" => {
                    let i = match current(&sources) {
                        Ok(i) => i,
                        Err(why) => ignore!(why),
                    };
                    let source = sources
                        .get_mut(i)
                        .ok_or_else(|| err(n, "there is no source line"))?;
                    // a source that names a font file or a font by its name
                    // takes strikes of its design; the built-in fonts and
                    // the system's console font are of no design a frit
                    // can name the other heights of
                    if !scope::takes_strikes(&source.spelling) {
                        ignore!(
                            "strike= is for a font you install, and the source above it is built into vtium or names the system's console font."
                        );
                    }
                    usable!();
                    let origin = match origin(value) {
                        Ok(o @ (Origin::Kbd(_) | Origin::File(_) | Origin::Bdf(_))) => o,
                        _ => {
                            return Err(err(
                                n,
                                "strike= takes a bitmap font as kbd:NAME, file:PATH or bdf:PATH",
                            ));
                        }
                    };
                    if source.strikes.iter().any(|k| k.origin == origin) {
                        return Err(err(n, "strike= names this font twice for one source"));
                    }
                    source.strikes.push(ScriptSource {
                        spelling: value.to_owned(),
                        origin,
                        line: n,
                        sha256: None,
                    });
                    strike_open = true;
                }
                "version" | "check" | "sha256" | "url" => {
                    let i = match current(&sources) {
                        Ok(i) => i,
                        Err(why) => ignore!(why),
                    };
                    let source = sources
                        .get_mut(i)
                        .ok_or_else(|| err(n, "there is no source line"))?;
                    // sha256= after a strike= line is the strike's file's
                    // hash; the other three describe the font, so they go
                    // to the source whatever line they follow
                    match source.strikes.last_mut().filter(|_| strike_open) {
                        Some(strike) if key == "sha256" => {
                            if !matches!(strike.origin, Origin::File(_) | Origin::Bdf(_)) {
                                ignore!(
                                    "sha256= is for a strike named by its path, file: or bdf:, and the strike above it names no file."
                                );
                            }
                            usable!();
                            if strike.sha256.is_some() {
                                return Err(err(n, "sha256= appears twice for one strike"));
                            }
                            let mut file = Needs::default();
                            need(&mut file, key, value).map_err(|why| err(n, &why))?;
                            strike.sha256 = file.sha256;
                        }
                        _ => {
                            if let Some(why) = need_misplaced(&source.origin, key) {
                                ignore!(why);
                            }
                            usable!();
                            need(&mut source.needs, key, value).map_err(|why| err(n, &why))?;
                        }
                    }
                }
                "style" => {
                    let i = match current(&sources) {
                        Ok(i) => i,
                        Err(why) => ignore!(why),
                    };
                    usable!();
                    let source = sources
                        .get_mut(i)
                        .ok_or_else(|| err(n, "there is no source line"))?;
                    if styled.contains(&i) {
                        return Err(err(n, "style= appears twice for one source"));
                    }
                    styled.push(i);
                    source.style = style(value).ok_or_else(|| {
                        err(n, "style= takes regular, bold, italic or bold-italic")
                    })?;
                }
                "compress" => {
                    usable!();
                    // ADR-1200 D1: the key changes nothing that is drawn,
                    // and refusing it would leave the console on the
                    // built-in font, so it is accepted with a warning
                    once(compress)?;
                    compress = true;
                    warnings.push(err(n, "compress= has no effect here, and is ignored"));
                }
                "license" => {
                    usable!();
                    once(license.is_some())?;
                    license = Some(value.to_owned());
                }
                "size" => {
                    usable!();
                    once(size.is_some())?;
                    size = Some(
                        value
                            .parse::<u32>()
                            .ok()
                            .filter(|s| {
                                (FRIT_SIZE_MIN..=FRIT_SIZE_MAX).contains(s)
                                    && !value.starts_with(['0', '+'])
                            })
                            .ok_or_else(|| {
                                err(
                                    n,
                                    &format!(
                                        "size= takes a size in points from {FRIT_SIZE_MIN} to {FRIT_SIZE_MAX}"
                                    ),
                                )
                            })?,
                    );
                }
                "cell" => {
                    usable!();
                    once(cell.is_some())?;
                    cell = Some(parse_cell(value).ok_or_else(|| {
                        err(
                            n,
                            &format!(
                                "cell= takes WIDTHxHEIGHT in pixels, each from {FRIT_CELL_MIN} to {FRIT_CELL_MAX}"
                            ),
                        )
                    })?);
                }
                "antialias" => {
                    usable!();
                    once(antialias.is_some())?;
                    antialias = Some(match value {
                        "auto" => Antialias::Auto,
                        "no" => Antialias::No,
                        _ => return Err(err(n, "antialias= takes auto or no")),
                    });
                }
                "line-spacing" => {
                    usable!();
                    once(line_spacing.is_some())?;
                    line_spacing = Some(
                        value
                            .parse::<u32>()
                            .ok()
                            .filter(|&v| {
                                v <= LINE_SPACING_MAX
                                    && !value.starts_with('+')
                                    && (value == "0" || !value.starts_with('0'))
                            })
                            .ok_or_else(|| {
                                err(
                                    n,
                                    &format!(
                                        "line-spacing= takes a whole percentage from 0 to {LINE_SPACING_MAX}"
                                    ),
                                )
                            })?,
                    );
                }
                "fit" => {
                    let i = match current(&sources) {
                        Ok(i) => i,
                        Err(why) => ignore!(why),
                    };
                    usable!();
                    let fit = Fit::parse(value)
                        .ok_or_else(|| err(n, "fit= takes fill, natural or room"))?;
                    let (set_line, cover) = set.clone().unwrap_or_default();
                    let source = sources
                        .get_mut(i)
                        .ok_or_else(|| err(n, "there is no source line"))?;
                    if source.fits.iter().any(|f| f.set_line == set_line) {
                        return Err(err(n, "fit= appears twice for one set"));
                    }
                    source.fits.push(SetFit {
                        cover,
                        fit,
                        set_line,
                    });
                }
                "render" => {
                    let i = match current(&sources) {
                        Ok(i) => i,
                        Err(why) => ignore!(why),
                    };
                    let source = sources
                        .get(i)
                        .ok_or_else(|| err(n, "there is no source line"))?;
                    // a font: source is a console font or an outline font,
                    // which only the helper finds out, so it may take one;
                    // every other source but outline: is a bitmap font
                    if !scope::may_be_outline(&source.spelling) {
                        ignore!(
                            "the source above this render= line is a bitmap font, whose characters always have sharp edges, so render= does not apply to it."
                        );
                    }
                    usable!();
                    if render.iter().any(|r| r.source == source.line) {
                        return Err(err(n, "render= appears twice for one source"));
                    }
                    let value = match value {
                        "bitmap" => Render::Bitmap,
                        "smooth" => Render::Smooth,
                        _ => return Err(err(n, "render= takes bitmap or smooth")),
                    };
                    render.push(RenderLine {
                        source: source.line,
                        line: n,
                        value,
                    });
                }
                "hinting" => {
                    usable!();
                    once(hinting.is_some())?;
                    hinting = Some(match value {
                        "light" => Hinting::Light,
                        "full" => Hinting::Full,
                        _ => return Err(err(n, "hinting= takes light or full")),
                    });
                }
                k if k == "glyph-source" || k.starts_with("glyph-source-") => {
                    let range = match k.strip_prefix("glyph-source-") {
                        None => None,
                        Some(r) => match glyph_source_range(r) {
                            Some(range) => Some(range),
                            None => ignore!(format!("{k}= is not a key vtium knows.")),
                        },
                    };
                    usable!();
                    if glyph_source.iter().any(|&(r, _)| r == range) {
                        return Err(err(n, &format!("{k}= appears twice")));
                    }
                    let source = match value {
                        "font" => vtium_font::Source::Font,
                        "sprites" => vtium_font::Source::Sprites,
                        "auto" => vtium_font::Source::Auto,
                        _ => return Err(err(n, &format!("{k}= takes font, sprites or auto"))),
                    };
                    glyph_source.push((range, source));
                }
                _ => ignore!(format!("{key}= is not a key vtium knows.")),
            }
        }
        let name = name.unwrap_or_else(|| stem.to_owned());
        if part != Part::Layer && !valid_name(&name) {
            return Err(err(
                0,
                &format!(
                    "{name:?} cannot be a font set's name: use 1 to 64 of A-Z a-z 0-9 . _ + -, not starting with ."
                ),
            ));
        }
        if part != Part::Layer && RESERVED.contains(&name.as_str()) {
            return Err(err(
                0,
                &format!("{name} is the name of a built-in font set"),
            ));
        }
        if sources.is_empty() && layers.is_empty() {
            return Err(err(0, "there is no source= or layer= line"));
        }
        Ok(Frit {
            name,
            sources,
            size,
            cell,
            antialias: antialias.unwrap_or_default(),
            hinting: hinting.unwrap_or_default(),
            line_spacing,
            glyph_source,
            license,
            render,
            text: text.to_owned(),
            file: file.to_owned(),
            warnings,
            layers,
            places: Vec::new(),
        })
    }
}

/// A `source=` value's origin.
fn origin(value: &str) -> Result<Origin, String> {
    if value == "vconsole" {
        return Ok(Origin::Vconsole);
    }
    let Some((kind, rest)) = value.split_once(':') else {
        return Err(format!(
            "source={value} is not one of font:, kbd:, file:, bdf:, hex:, outline:, vconsole, console: or builtin:"
        ));
    };
    match kind {
        "font" => {
            if rest.trim().is_empty() || rest.contains('/') {
                return Err("font: takes a family name, with no /".to_owned());
            }
            Ok(Origin::Font(rest.to_owned()))
        }
        "kbd" if !rest.is_empty() && !rest.contains('\0') => {
            if rest.split('/').any(|c| c == "..") {
                return Err("a kbd: name cannot contain ..".to_owned());
            }
            Ok(Origin::Kbd(rest.to_owned()))
        }
        "file" | "bdf" | "hex" | "outline" => {
            let path = PathBuf::from(rest);
            if !path.is_absolute() {
                return Err(format!("{kind}: takes an absolute path"));
            }
            Ok(match kind {
                "file" => Origin::File(path),
                "bdf" => Origin::Bdf(path),
                "hex" => Origin::Hex(path),
                _ => Origin::Outline(path),
            })
        }
        "console" => rest
            .parse::<u16>()
            .ok()
            .filter(|&vt| (1..=63).contains(&vt) && !rest.starts_with('0'))
            .map(Origin::Console)
            .ok_or_else(|| "console: takes a VT number from 1 to 63".to_owned()),
        "builtin" if BUILTIN_SOURCES.contains(&rest) => Ok(Origin::Builtin(rest.to_owned())),
        "builtin" => Err("builtin: takes vtium-builtin, unifont or unscii-8".to_owned()),
        _ => Err(format!(
            "source={value} is not one of font:, kbd:, file:, bdf:, hex:, outline:, vconsole, console: or builtin:"
        )),
    }
}
