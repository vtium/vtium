//! Names of active resources in the upgrade report and the configuration tool.

use std::path::Path;

use super::words;

/// What kind of resource a file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Font,
    ColorMap,
    Shader,
    ColorScheme,
    PointerTheme,
}

impl Kind {
    /// The kind in the words a person uses, as the batch's commands name
    /// it.
    pub const fn words(self) -> &'static str {
        match self {
            Kind::Font => words::FONT,
            Kind::ColorMap => words::COLOR_MAP,
            Kind::Shader => words::SHADER,
            Kind::ColorScheme => words::COLOR_SCHEME,
            Kind::PointerTheme => words::POINTER_THEME,
        }
    }

    /// The kind's plural in the words a person uses, as a heading over
    /// several of them names it.
    pub const fn plural(self) -> &'static str {
        match self {
            Kind::Font => words::FONTS,
            Kind::ColorMap => words::COLOR_MAPS,
            Kind::Shader => words::SHADERS,
            Kind::ColorScheme => words::COLOR_SCHEMES,
            Kind::PointerTheme => words::POINTER_THEMES,
        }
    }

    /// Every kind, in the order a list of changes to the active resources
    /// groups them: fonts, color schemes, pointer themes, color maps and
    /// shaders.
    pub const ALL: [Kind; 5] = [
        Kind::Font,
        Kind::ColorScheme,
        Kind::PointerTheme,
        Kind::ColorMap,
        Kind::Shader,
    ];
}

/// What kind of resource `path` is, in the words a person uses: a folder
/// is a pointer theme, and any other path is the kind its name tells
/// ([`named`]).
pub fn kind(path: &Path) -> &'static str {
    if path.is_dir() {
        Kind::PointerTheme.words()
    } else {
        named(path).words()
    }
}

/// What kind of resource the batch line `path` names, told by the path
/// alone, so a screen that draws a list of changes reads no file: a `.svg`
/// file or a folder in an icons folder (`icons` or `.icons`) is a pointer
/// theme, a `.cube` file a color map, a `.vtshader` file a shader, a
/// `.palette` file a color scheme, in any folder, `--configdir`'s own
/// included, and anything else a font. A cursor theme is a folder of the
/// icons folders where the desktop installs its themes, which is where
/// vtium-config finds the pointer themes it activates.
///
/// References:
/// - ADR-1205 D6: the installed pointer themes and their folders.
pub fn named(path: &Path) -> Kind {
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let in_icons = path
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|f| f == "icons" || f == ".icons");
    if extension == "svg" || in_icons {
        Kind::PointerTheme
    } else if extension == "cube" {
        Kind::ColorMap
    } else if extension == "vtshader" {
        Kind::Shader
    } else if path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.ends_with(crate::palette::SUFFIX))
    {
        Kind::ColorScheme
    } else {
        Kind::Font
    }
}
