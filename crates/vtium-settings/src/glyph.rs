//! The six drawing groups in a font set and in vtium.conf. A specific
//! group wins over the general choice in the same file. The console's
//! settings then override the set, including in the Looks preview.
//!
//! References:
//! - ADR-1200 D1: the font set's glyph sources and the console's overrides.

use vtium_font::sprite::Range;
use vtium_font::{Missing, Source, SpritePolicy};

use crate::keys::{
    GLYPH_SOURCE, GLYPH_SOURCE_BLOCK, GLYPH_SOURCE_BOX, GLYPH_SOURCE_BRAILLE, GLYPH_SOURCE_LEGACY,
    GLYPH_SOURCE_OCTANTS, GLYPH_SOURCE_SEXTANTS, Key, MISSING,
};

/// Each sprite range and the key that sets its source alone.
const RANGE_KEYS: [(Range, &Key); 6] = [
    (Range::BoxDrawing, &GLYPH_SOURCE_BOX),
    (Range::BlockElements, &GLYPH_SOURCE_BLOCK),
    (Range::Braille, &GLYPH_SOURCE_BRAILLE),
    (Range::Sextants, &GLYPH_SOURCE_SEXTANTS),
    (Range::Octants, &GLYPH_SOURCE_OCTANTS),
    (Range::LegacyComputing, &GLYPH_SOURCE_LEGACY),
];

/// Only explicit choices override the layer below.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawing {
    all: Option<Source>,
    ranges: [Option<Source>; RANGE_KEYS.len()],
    pub missing: Missing,
}

impl Drawing {
    /// The console's parsed settings.
    pub fn of<'a>(read: impl Fn(&Key) -> Option<&'a str>) -> Self {
        Self {
            all: read(&GLYPH_SOURCE).and_then(Source::parse),
            ranges: RANGE_KEYS.map(|(_, key)| read(key).and_then(Source::parse)),
            missing: missing(read(&MISSING)),
        }
    }

    /// Read the open document once, skipping the sections.
    pub fn from_conf(text: &str) -> Self {
        let mut drawing = Self::default();
        for (_, line) in crate::split(text.as_bytes()).top_lines() {
            let Some(read) = crate::key_line(line) else {
                continue;
            };
            let Some(value) = read.value else { continue };
            if let (Ok(k), Ok(v)) = (str::from_utf8(read.key), str::from_utf8(&value)) {
                if k == MISSING.name {
                    drawing.missing = missing(Some(v));
                } else {
                    drawing.set(k, v);
                }
            }
        }
        drawing
    }

    /// A font set uses plain key=value lines. The helper diagnoses bad values.
    pub fn from_frit(text: &str) -> Self {
        let mut drawing = Self::default();
        for line in text.lines() {
            if let Some((k, v)) = line.split('#').next().and_then(|line| line.split_once('=')) {
                drawing.set(k.trim(), v.trim());
            }
        }
        drawing
    }

    fn set(&mut self, name: &str, value: &str) {
        let Some(source) = Source::parse(value) else {
            return;
        };
        if name == GLYPH_SOURCE.name {
            self.all = Some(source);
        } else if let Some((_, slot)) = RANGE_KEYS
            .into_iter()
            .zip(&mut self.ranges)
            .find(|((_, k), _)| k.name == name)
        {
            *slot = Some(source);
        }
    }

    /// The choice for one group, if this file sets it.
    pub fn source(&self, range: Range) -> Option<Source> {
        RANGE_KEYS
            .into_iter()
            .zip(self.ranges)
            .find_map(|((r, _), choice)| (r == range).then_some(choice).flatten())
            .or(self.all)
    }

    /// Apply this file's choices to the policy below it.
    pub fn apply(&self, default: SpritePolicy) -> SpritePolicy {
        let base = self.all.map_or(default, SpritePolicy::all);
        RANGE_KEYS
            .into_iter()
            .zip(self.ranges)
            .fold(base, |p, ((range, _), source)| {
                source.map_or(p, |s| p.with(range, s))
            })
    }
}

/// The missing character marker defaults to a box.
pub fn missing(value: Option<&str>) -> Missing {
    if value == Some("hex") {
        Missing::Hex
    } else {
        Missing::Replacement
    }
}
