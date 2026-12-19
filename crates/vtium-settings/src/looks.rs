//! The built-in looks: `default`, `vt-console` and `builtin`, which vtium
//! compiles in and which load with the binary alone.
//!
//! A look is a font, its size and a vtlook, which a head draws with. vtium
//! compiles three looks in, so a head always has one that loads, even where
//! no font set file or font is installed. Each look draws its text with a
//! chain of text fonts: vtium draws with the first font of the chain whose
//! files are there and whose character cell meets the cell that font needs,
//! its `min-cell`. The layers of the look's stack follow whichever text font
//! draws, and fill the characters it lacks. The built-in font ends every
//! chain and needs no file, so every look draws.
//!
//! The text fonts and the layers are compiled in as frit and layer text,
//! from `templates/looks/`, naming each font file where the package
//! installs it, under [`PACKAGE_FONTS`]. A built-in look reads no font set
//! or layer file from `/etc/vtium/fonts`, so a missing or edited catalog
//! file changes no built-in look.
//!
//! The names of the built-in looks always reach them. A `[look NAME]`
//! section with one of those names sets keys on top of the built-in look
//! and never replaces it, so an error that drops such a section leaves the
//! look as it is compiled ([`crate::Config::drawn`]).
//!
//! [`partial_stack`] says which CJK layers of a stack have no `unifont`
//! layer after them, for `vtium check-config` and vtium-config to note.
//!
//! References:
//! - ADR-1204 D16: the three built-in looks, their chains, their layers,
//!   the protected names and the partial stack.
//! - ADR-1304 D7: `min-cell`, the cell a look's font needs.

use std::fmt;

use vtium_font::set::layer;

use crate::batch::PACKAGE_FONTS;

/// The names of the built-in looks, in the order vtium-config lists them:
/// `default`, the look of a head that names none; `vt-console`, bitmap
/// Terminus with Unifont; and `builtin`, the built-in font alone.
pub const BUILTIN_LOOKS: [&str; 3] = ["default", "vt-console", "builtin"];

/// The layer that draws Han, kana and Hangul where a CJK layer cannot, in
/// cells of 16 pixels and more. Every build installs its font.
pub const UNIFONT_LAYER: &str = "unifont";

/// The catalog's CJK layers: the layers for Han, kana or Hangul, whose
/// glyphs need a larger cell than Unifont's to fit.
pub const CJK_LAYERS: [&str; 4] = ["cjk-jp", "cjk-kr", "cjk-sc", "cjk-tc"];

/// The folder the compiled texts name their font files in, which
/// [`packaged`] turns into the build's [`PACKAGE_FONTS`].
const TEMPLATE_FONTS: &str = "/usr/share/vtium/fonts/";

/// One of the built-in looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BuiltinLook {
    /// `default`: Cullet Mono where its cell is at least 8x16, then
    /// Terminus, then the built-in font, with Cullet Mono's icons, Symbols
    /// Nerd Font Mono, Noto Color Emoji and Unifont behind them.
    Default,
    /// `vt-console`: Terminus, then the built-in font, with Unifont behind
    /// them.
    VtConsole,
    /// `builtin`: the built-in font, with no layer.
    Builtin,
}

/// A text font that a built-in look's chain names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextFont {
    /// Cullet Mono, the outline Terminus with Nerd Fonts' icons.
    CulletMono,
    /// Bitmap Terminus at its nine heights from 12 to 32 pixels.
    Terminus,
    /// vtium's built-in font, which needs no file.
    Builtin,
}

/// One text font of a look's chain, and the cell it needs to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub font: TextFont,
    pub min_cell: MinCell,
}

/// The cell a look's text font needs, a look's `min-cell`: `any`, or a
/// width and a height in pixels. Where the font's cell on the head is
/// narrower or lower, vtium draws the next font of the look's chain, and
/// keeps the look's colors and vtlook.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MinCell {
    /// `any`, and a look that leaves the key out: every cell meets it.
    #[default]
    Any,
    /// `WxH`: a cell at least `width` pixels wide and `height` high.
    At { width: u32, height: u32 },
}

impl MinCell {
    /// The value `text` of a `min-cell` line: `any`, or `WxH` as a
    /// vtlook's `min-size` writes it, each side a whole number from 1 to
    /// 65535 in digits alone. `None` for any other text.
    pub fn parse(text: &str) -> Option<MinCell> {
        if text == "any" {
            return Some(MinCell::Any);
        }
        crate::keys::parse_wxh(text).map(|(width, height)| MinCell::At { width, height })
    }

    /// Whether a character cell `width` pixels wide and `height` high
    /// meets this.
    pub fn met_by(self, width: u32, height: u32) -> bool {
        match self {
            MinCell::Any => true,
            MinCell::At {
                width: w,
                height: h,
            } => width >= w && height >= h,
        }
    }
}

impl fmt::Display for MinCell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MinCell::Any => f.write_str("any"),
            MinCell::At { width, height } => write!(f, "{width}x{height}"),
        }
    }
}

/// Cullet Mono's `min-cell` in the look `default`: Unifont's narrow glyphs
/// are 8 pixels wide and 16 high, and Unifont is the CJK layer every build
/// installs.
const CULLET_MONO_CELL: MinCell = MinCell::At {
    width: 8,
    height: 16,
};

const BUILTIN_FONT: Link = Link {
    font: TextFont::Builtin,
    min_cell: MinCell::Any,
};
const TERMINUS: Link = Link {
    font: TextFont::Terminus,
    min_cell: MinCell::Any,
};
const CULLET_MONO: Link = Link {
    font: TextFont::CulletMono,
    min_cell: CULLET_MONO_CELL,
};

impl BuiltinLook {
    /// The built-in looks, in the order of [`BUILTIN_LOOKS`].
    pub const ALL: [BuiltinLook; 3] = [
        BuiltinLook::Default,
        BuiltinLook::VtConsole,
        BuiltinLook::Builtin,
    ];

    /// The look's name, as `look =` and `[look NAME]` write it.
    pub fn name(self) -> &'static str {
        match self {
            BuiltinLook::Default => "default",
            BuiltinLook::VtConsole => "vt-console",
            BuiltinLook::Builtin => "builtin",
        }
    }

    /// The built-in look named `name`, spelled exactly so.
    pub fn named(name: &str) -> Option<BuiltinLook> {
        BuiltinLook::ALL.into_iter().find(|l| l.name() == name)
    }

    /// The look's chain of text fonts, in the order vtium tries them.
    /// `terminus_first` is the minspec builds' setting, which puts
    /// Terminus first in `default`'s chain and Cullet Mono after it; it
    /// changes no other look.
    pub fn chain(self, terminus_first: bool) -> &'static [Link] {
        match self {
            BuiltinLook::Default if terminus_first => &[TERMINUS, CULLET_MONO, BUILTIN_FONT],
            BuiltinLook::Default => &[CULLET_MONO, TERMINUS, BUILTIN_FONT],
            BuiltinLook::VtConsole => &[TERMINUS, BUILTIN_FONT],
            BuiltinLook::Builtin => &[BUILTIN_FONT],
        }
    }

    /// The look's layer stack as frit text, which follows the text font
    /// that draws: its own sources, such as `default`'s Cullet Mono icons,
    /// and its `layer=` lines, each font file named under
    /// [`PACKAGE_FONTS`]. Empty for `builtin`.
    pub fn stack(self) -> String {
        match self {
            BuiltinLook::Default => packaged(DEFAULT_STACK),
            BuiltinLook::VtConsole => packaged(VT_CONSOLE_STACK),
            BuiltinLook::Builtin => String::new(),
        }
    }

    /// The names of the layers the look's stack adds, in order.
    pub fn layers(self) -> Vec<&'static str> {
        let stack = match self {
            BuiltinLook::Default => DEFAULT_STACK,
            BuiltinLook::VtConsole => VT_CONSOLE_STACK,
            BuiltinLook::Builtin => "",
        };
        stack
            .lines()
            .filter_map(|l| l.trim().strip_prefix("layer="))
            .collect()
    }

    /// The frit the font helper draws `font` with in this look: the text
    /// font's sources, then the look's stack, with each layer's lines put
    /// in place of its `layer=` line from the compiled layers
    /// ([`layer_text`]). `None` for the built-in font, which the console
    /// draws itself, and for a font the look's chain does not name.
    pub fn frit(self, font: TextFont) -> Option<String> {
        Some(self.expanded(font)?.text)
    }

    /// The same sources with the role and position of each compiled layer.
    /// A copy of the look's font set can then keep those roles without
    /// depending on the layer files of the installed catalog.
    pub fn expanded(self, font: TextFont) -> Option<layer::Expanded> {
        if !self.chain(false).iter().any(|l| l.font == font) {
            return None;
        }
        let text = format!("{}\n{}", font.text()?, self.stack());
        let mut read = |name: &str| Ok(layer_text(name));
        Some(layer::expand(&text, &mut read))
    }
}

impl TextFont {
    /// The font's name, as its catalog font set and the log name it.
    pub fn name(self) -> &'static str {
        match self {
            TextFont::CulletMono => "cullet-mono",
            TextFont::Terminus => "terminus",
            TextFont::Builtin => "builtin",
        }
    }

    /// The font's sources as frit text, each font file named under
    /// [`PACKAGE_FONTS`], with no layer. `None` for the built-in font,
    /// which needs no file.
    pub fn text(self) -> Option<String> {
        match self {
            TextFont::CulletMono => Some(packaged(CULLET_MONO_TEXT)),
            TextFont::Terminus => Some(packaged(TERMINUS_TEXT)),
            TextFont::Builtin => None,
        }
    }
}

/// The compiled-in text of the layer `name` that a built-in look names,
/// each font file named under [`PACKAGE_FONTS`]: `unifont`, `nerd-symbols`
/// or `noto-emoji`. `None` for any other name. A look that a person writes
/// falls back to Terminus with Unifont behind its own layers, so the
/// console reads `unifont` from here too.
pub fn layer_text(name: &str) -> Option<String> {
    let text = match name {
        UNIFONT_LAYER => UNIFONT,
        "nerd-symbols" => NERD_SYMBOLS,
        "noto-emoji" => NOTO_EMOJI,
        _ => return None,
    };
    Some(packaged(text))
}

/// The CJK layers of the stack `layers`, in its order, that no `unifont`
/// layer follows. A stack is partial where this is not empty: a CJK layer
/// draws only where its font is installed and its glyphs fit the cell, and
/// `unifont` draws Han, kana and Hangul where it cannot. A partial stack is
/// a choice, not a fault, so `vtium check-config` and vtium-config note it
/// and refuse nothing.
pub fn partial_stack<S: AsRef<str>>(layers: &[S]) -> Vec<&str> {
    let mut partial = Vec::new();
    for (n, name) in layers.iter().enumerate() {
        let name = name.as_ref();
        let unifont_after = layers
            .get(n.saturating_add(1)..)
            .unwrap_or_default()
            .iter()
            .any(|l| l.as_ref() == UNIFONT_LAYER);
        if CJK_LAYERS.contains(&name) && !unifont_after {
            partial.push(name);
        }
    }
    partial
}

/// A compiled text with the build's font folder in place of the folder
/// the templates name.
fn packaged(text: &str) -> String {
    in_folder(text, PACKAGE_FONTS)
}

/// `text` with each path under the templates' font folder moved under
/// `folder`.
fn in_folder(text: &str, folder: &str) -> String {
    text.replace(
        TEMPLATE_FONTS,
        &format!("{}/", folder.trim_end_matches('/')),
    )
}

const CULLET_MONO_TEXT: &str = include_str!("../templates/looks/cullet-mono.vtfrit");
const TERMINUS_TEXT: &str = include_str!("../templates/looks/terminus.vtfrit");
const DEFAULT_STACK: &str = include_str!("../templates/looks/default.stack");
const VT_CONSOLE_STACK: &str = include_str!("../templates/looks/vt-console.stack");
const UNIFONT: &str = include_str!("../templates/looks/layers/unifont.vtlayer");
const NERD_SYMBOLS: &str = include_str!("../templates/looks/layers/nerd-symbols.vtlayer");
const NOTO_EMOJI: &str = include_str!("../templates/looks/layers/noto-emoji.vtlayer");

#[cfg(test)]
mod tests {
    use super::*;

    // A build installed under another prefix names its font files there.
    #[test]
    fn a_compiled_text_names_its_files_in_the_build_s_font_folder() {
        let text = "source=bdf:/usr/share/vtium/fonts/ter-u16n.bdf.gz\nstrike=bdf:/usr/share/vtium/fonts/ter-u12n.bdf.gz\n";
        assert_eq!(
            in_folder(text, "/usr/local/share/vtium/fonts"),
            "source=bdf:/usr/local/share/vtium/fonts/ter-u16n.bdf.gz\nstrike=bdf:/usr/local/share/vtium/fonts/ter-u12n.bdf.gz\n"
        );
        assert_eq!(
            in_folder(text, "/opt/fonts/"),
            "source=bdf:/opt/fonts/ter-u16n.bdf.gz\nstrike=bdf:/opt/fonts/ter-u12n.bdf.gz\n"
        );
        assert_eq!(in_folder(text, "/usr/share/vtium/fonts"), text);
    }
}
