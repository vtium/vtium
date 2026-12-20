//! The key table: every configuration key and command-line option vtium
//! reads, with its type, default, bound and description. [`notes`] holds
//! each key's reader and source, which only `docs/config.md` shows.
//!
//! The console reads its configuration by this table, and vtium-config
//! shows and edits vtium.conf by it (ADR-1201 D1), so the two read one
//! table. `docs/config.md` and the installed example,
//! `crates/vtium/install/vtium.conf.example`, are generated from [`KEYS`]
//! and [`SECTIONS`], which sorts the keys into sections and groups;
//! the vtium crate's test `generated_files_match_the_table` fails when
//! either differs, and `VTIUM_BLESS=1` rewrites them. Each key's row also
//! says when a change to it takes effect, its [`Reload`] class, which
//! [`reload`] describes.

use vtium_font::CELL_SIDE_MAX;
use vtium_term::{SB_MEMORY_DEFAULT, SB_MEMORY_MAX, SB_MEMORY_MIN, SB_SIZE_DEFAULT, SB_SIZE_MAX};

use crate::{CONSOLES_MAX as CONSOLES_BOUND, CONSOLES_TOTAL_DEFAULT, HEAD_CONSOLES_DEFAULT};

pub mod notes;
pub mod reload;

pub use reload::Reload;

/// The frits' directory vtium is built with, `font-frits`'s default: set
/// at build time with `VTIUM_FONT_FRITS`. The vtium crate's
/// `font::FRITS` is this.
pub const FRITS: &str = match option_env!("VTIUM_FONT_FRITS") {
    Some(dir) => dir,
    None => "/etc/vtium/fonts",
};

/// The font helper's program vtium is built with, `font-helper`'s
/// default: set at build time with `VTIUM_FONT_HELPER`. The vtium crate's
/// `helper::PROGRAM` is this.
pub const HELPER_PROGRAM: &str = match option_env!("VTIUM_FONT_HELPER") {
    Some(path) => path,
    None => "/usr/bin/vtium-font-helper",
};

/// The configuration tool that `vtium config` runs, vtium-config, as vtium
/// is built with it: set at build time with `VTIUM_CONFIG_TOOL`. No key
/// names it, since the font helper is a program of its own. The vtium
/// crate's `config_tool::PROGRAM` is this.
pub const CONFIG_PROGRAM: &str = match option_env!("VTIUM_CONFIG_TOOL") {
    Some(path) => path,
    None => "/usr/bin/vtium-config",
};

/// The image helper's program vtium is built with, `image-helper`'s
/// default: set at build time with `VTIUM_IMAGE`. The vtium crate's
/// `head::images::PROGRAM` is this.
pub const IMAGE_PROGRAM: &str = match option_env!("VTIUM_IMAGE") {
    Some(path) => path,
    None => "/usr/bin/vtium-image",
};

/// `hwaccel`'s default, which the build sets with `VTIUM_HWACCEL`: off
/// unless it names `on` (ADR-1500 D8). `make install-build` passes it
/// from make's `HWACCEL`.
pub const HWACCEL_DEFAULT: bool = build_hwaccel(option_env!("VTIUM_HWACCEL"));

/// The buffers each display keeps that the build names with
/// `VTIUM_DISPLAY_BUFFERS`, 1, 2 or 3, and `display-buffers`' default
/// (ADR-1500 D8). `None` when the build names none: the key is then unset,
/// and the console keeps three buffers in a build with features on top of
/// minspec and two in the minspec build (ADR-1401 D2). The vtium crate's
/// `video::BUILD_BUFFERS` takes this count first.
pub const DISPLAY_BUFFERS_BUILD: Option<u8> =
    build_display_buffers(option_env!("VTIUM_DISPLAY_BUFFERS"));

/// `hwaccel`'s default from the build's `VTIUM_HWACCEL`: `on` or `off`,
/// off when the build names none. Any other value stops the build, which
/// evaluates this while it compiles the table.
#[expect(
    clippy::panic,
    reason = "evaluated only to compile the key table, where a panic stops the build with its message"
)]
const fn build_hwaccel(value: Option<&str>) -> bool {
    match value {
        None => false,
        Some(v) => match v.as_bytes() {
            b"on" => true,
            b"off" => false,
            _ => panic!("VTIUM_HWACCEL is on or off"),
        },
    }
}

/// The count the build's `VTIUM_DISPLAY_BUFFERS` names: `1`, `2` or `3`,
/// and `None` when the build names none. Any other value stops the build.
#[expect(
    clippy::panic,
    reason = "evaluated only to compile the key table, where a panic stops the build with its message"
)]
const fn build_display_buffers(value: Option<&str>) -> Option<u8> {
    match value {
        None => None,
        Some(v) => match v.as_bytes() {
            b"1" => Some(1),
            b"2" => Some(2),
            b"3" => Some(3),
            _ => panic!("VTIUM_DISPLAY_BUFFERS is 1, 2 or 3"),
        },
    }
}

/// `display-buffers`' default for a count the build names, unset for
/// none.
const fn buffers_default(count: Option<u8>) -> Default {
    match count {
        Some(1) => Default::Text("1"),
        Some(2) => Default::Text("2"),
        Some(3) => Default::Text("3"),
        _ => Default::Unset,
    }
}

/// The terminal type vtium sets, `term`'s default, the name of its own
/// terminfo entry. The vtium crate's `termcap::NAME` is this.
pub const TERM_NAME: &str = "xterm-vtium";

/// The most bytes a text value or a `login` command holds.
pub const TEXT_MAX: usize = 4095;

/// Why vtium refuses a [`Kind::Path`] value that is not an absolute
/// path, as the console's reading and vtium-config say it.
pub const NOT_ABSOLUTE: &str = "the path must be absolute, starting with /";

/// Whether `text` is a [`Kind::Path`] value's path: one that starts with
/// `/`.
pub fn absolute(text: &str) -> bool {
    std::path::Path::new(text).is_absolute()
}

/// Whether `text` is a [`Kind::Name`] value of `words`: one of them, or
/// a file's name by the rule for a head's name.
pub fn name(words: &[&str], text: &str) -> bool {
    words.contains(&text) || crate::parse::good_name(text)
}

/// Why vtium refuses a [`Kind::Name`] value that is neither one of its
/// words nor a file's name, as the console's reading and vtium-config say
/// it. `palette` is the one key of that kind, so the reason names its
/// words, which `the_name_refusal_names_each_word_of_a_name_key` holds.
pub const NOT_A_NAME: &str = concat!(
    "the value is a built-in color scheme (legacy, nord, solarized, solarized-black, solarized-white, soft-black, base16-dark, base16-light or vga), custom, or a color scheme file's name, which has 1 to ",
    crate::bounds::name_max!(),
    " of the characters A-Z a-z 0-9 . _ + - and no path"
);

/// The smallest and largest side of a cell that a frit's `cell=` line
/// and a look's `cell` state, in pixels: from minspec's 8 pixels to an 8K
/// display's large sizes, as far as a glyph two cells wide still fits a
/// glyph set's 16 KiB chunk (ADR-1200 D1). vtium-config's frit reader
/// and the console take them from here.
pub const FRIT_CELL_MIN: u32 = 6;
pub const FRIT_CELL_MAX: u32 = 96;

/// The smallest and largest size a frit's `size=` line names, in points.
/// vtium-config's frit reader and the console take them from here, so the
/// two programs read `size=` within the same bounds.
pub const FRIT_SIZE_MIN: u32 = 6;
pub const FRIT_SIZE_MAX: u32 = 96;

/// A cell as a frit's `cell=` line and a look's `cell` write it,
/// `WIDTHxHEIGHT` in pixels: each side digits alone, with no leading zero,
/// from [`FRIT_CELL_MIN`] to [`FRIT_CELL_MAX`]. The width and the height;
/// `None` for any other text.
pub fn parse_cell(text: &str) -> Option<(u32, u32)> {
    let side = |s: &str| {
        s.parse::<u32>().ok().filter(|n| {
            (FRIT_CELL_MIN..=FRIT_CELL_MAX).contains(n)
                && s.bytes().all(|b| b.is_ascii_digit())
                && !s.starts_with('0')
        })
    };
    let (w, h) = text.split_once('x')?;
    Some((side(w)?, side(h)?))
}

/// A size as a vtlook's `min-size` and a look's `min-cell` write it,
/// `WxH` in pixels: each side a whole number from 1 to 65535, in digits
/// alone. The width and the height; `None` for any other text.
pub fn parse_wxh(text: &str) -> Option<(u32, u32)> {
    let side = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse::<u32>().ok())
            .flatten()
            .filter(|n| (1..=u32::from(u16::MAX)).contains(n))
    };
    let (w, h) = text.split_once('x')?;
    Some((side(w)?, side(h)?))
}

/// What a key holds, and its bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// On or off: `name` turns it on and `no-name` off.
    Switch,
    /// A whole number from `min` to `max`, in `unit`, or one of `words` in
    /// its place where the key takes words, as `look-clock` takes `refresh`
    /// and `off`. A key that takes no word has none. No word is a number,
    /// so a value is either a word or a number, never both.
    Number {
        min: u64,
        max: u64,
        unit: &'static str,
        words: &'static [&'static str],
    },
    /// Text of at most [`TEXT_MAX`] bytes with no control character.
    Text,
    /// An absolute path: text that starts with `/`, of at most
    /// [`TEXT_MAX`] bytes, with no control character. vtium reads the path
    /// the same way whatever directory it was started in, which is `/`
    /// under a systemd unit and anywhere else otherwise, so it refuses a
    /// relative path and an empty one ([`NOT_ABSOLUTE`]).
    Path,
    /// Absolute paths, separated by `:` as `PATH` separates them, each
    /// of at most [`TEXT_MAX`] bytes with no control character. vtium
    /// ignores a folder that is not an absolute path, and keeps the rest.
    Paths,
    /// One of a fixed set of words.
    Choice(&'static [&'static str]),
    /// A name: one of the listed words, which name things that need no
    /// file, or the name of a file in a folder vtium reads, by the rule for
    /// a head's name, 1 to 64 of `A-Z a-z 0-9 . _ + -` ([`name`]), so it
    /// never holds a path. Whether such a file exists is not the key
    /// table's to say: the reader of the file does.
    Name(&'static [&'static str]),
    /// A color, `r,g,b`, each 0 to 255.
    Rgb,
    /// A display mode, `[GPU][CONNECTOR]WxH[@RATE]`. Each line adds one,
    /// and the command line's replace the file's.
    Mode,
    /// A command and its arguments. In a file, one line split like shell
    /// words; on the command line, `--login -- ARGS...`, the words after
    /// `--`.
    Command,
    /// A key binding: key combinations such as `<Ctrl><Alt>Delete`,
    /// separated by commas, as the console's key binding parser reads them.
    /// Empty, it binds none.
    KeyBinding,
    /// One character, no control character or space.
    Char,
    /// A size in pixels, `WxH`, each side from 1 to `max`.
    Size { max: u32 },
    /// A cell in pixels, `WIDTHxHEIGHT`, as a frit's `cell=` line writes
    /// it: each side a whole number from [`FRIT_CELL_MIN`] to
    /// [`FRIT_CELL_MAX`], with no leading zero ([`parse_cell`]).
    Cell,
    /// A decoration's color: `fg`, the cell's foreground; a palette index
    /// from 0 to 255, which follows the palette a program changes; or
    /// `#rrggbb`.
    DecoColor,
}

/// A key's value before any source sets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Default {
    Switch(bool),
    Number(u64),
    Text(&'static str),
    Command(&'static [&'static str]),
    Rgb([u8; 3]),
    /// No value: the reader decides, as `what` says.
    Unset,
}

/// Where a key may be set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// In a configuration file or on the command line.
    Anywhere,
    /// On the command line only.
    CommandLine,
    /// In a section of vtium.conf only, at the levels its `levels` name:
    /// neither the top level nor the command line sets it.
    Section,
}

/// A part of vtium.conf that may set a key (ADR-1403 D5): its top level,
/// above the first section heading, a `[look NAME]` section or a
/// `[display-group NAME]` section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// The top level, whose keys are the defaults every head inherits.
    Top,
    /// A `[look NAME]` section, which a head names with `look =`.
    Look,
    /// A `[display-group NAME]` section.
    Head,
}

impl Level {
    /// Whether this part of vtium.conf accepts `key`. The section parser
    /// handles some keys separately from the table of defaults.
    ///
    /// References:
    /// - ADR-1403 D5: keys specific to a look or display group.
    pub fn takes(self, key: &str) -> bool {
        let own = match self {
            Level::Head => crate::parse::CONF_HEAD_KEYS.contains(&key),
            Level::Look => key == crate::parse::VTLOOK,
            Level::Top => false,
        };
        own || at(self).any(|k| k.name == key)
    }
}

/// A set of [`Level`]s: where in vtium.conf a key may be set. One byte,
/// so the key table stays small enough to be a constant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Levels(u8);

impl Levels {
    /// No level: a key the command line alone sets.
    pub const NONE: Levels = Levels(0);
    /// The top level alone.
    pub const TOP: Levels = Levels(1);
    /// A look alone: a key of a look's that has no default at the top
    /// level, such as its cell.
    pub const LOOK: Levels = Levels(2);
    /// The top level and a look: a look's frit, its size and the other keys
    /// ADR-1200 D16 gives a look.
    pub const TOP_LOOK: Levels = Levels(1 | 2);
    /// The top level and a head: those of ADR-1401 D3's head keys that the
    /// key table also has.
    pub const TOP_HEAD: Levels = Levels(1 | 4);
    /// Every level: a key a look sets for its heads and a head sets for
    /// itself, such as `smooth-scroll`.
    pub const TOP_LOOK_HEAD: Levels = Levels(1 | 2 | 4);

    fn bit(level: Level) -> u8 {
        match level {
            Level::Top => 1,
            Level::Look => 2,
            Level::Head => 4,
        }
    }

    /// Whether a key may be set at `level`.
    pub fn contains(self, level: Level) -> bool {
        self.0 & Levels::bit(level) != 0
    }

    /// The levels in the set, the top level first.
    pub fn iter(self) -> impl Iterator<Item = Level> {
        [Level::Top, Level::Look, Level::Head]
            .into_iter()
            .filter(move |&l| self.contains(l))
    }
}

const NONE: Levels = Levels::NONE;
const TOP: Levels = Levels::TOP;
const LOOK: Levels = Levels::LOOK;
const TOP_LOOK: Levels = Levels::TOP_LOOK;
const TOP_HEAD: Levels = Levels::TOP_HEAD;
const TOP_LOOK_HEAD: Levels = Levels::TOP_LOOK_HEAD;

/// One row of the key table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub name: &'static str,
    /// The one-letter command-line option, if it has one.
    pub short: Option<char>,
    pub kind: Kind,
    pub default: Default,
    pub scope: Scope,
    /// Where in vtium.conf the key may be set (ADR-1403 D5): the top
    /// level, and for a few keys a look's or a head's section as well. A
    /// key set on the command line alone has none. The section reader takes
    /// its lists of a section's keys from this field, so letting a section
    /// set one more key is an edit to that key's row.
    pub levels: Levels,
    /// When a change to the key takes effect: at once on a reload, at each
    /// console's next session, when the head starts again, or only at a
    /// restart. Every row names its class, so a key added without one
    /// does not build.
    pub reload: Reload,
    /// What it does. The first paragraph is one sentence saying what the
    /// key does; further paragraphs give its values and details. A blank
    /// line, `\n\n`, separates two paragraphs, and the text holds no other
    /// newline.
    pub what: &'static str,
}

/// The mark that opens a paragraph of [`Key::what`] meant for docs/config.md
/// alone. The example vtium.conf leaves such a paragraph out, to keep its
/// size. The key's author marks a paragraph that only elaborates, gives an
/// example, or tells background. A paragraph that says when a change takes
/// effect, what vtium requires or refuses, or what a value means stays
/// unmarked, so that a person editing the line in a terminal sees it.
pub const DOCS_ONLY: &str = "[docs] ";

impl Key {
    /// The default the source tree gives this key, before a build setting
    /// changes it (ADR-1500 D8): `hwaccel` off and `display-buffers`
    /// unset, whatever `VTIUM_HWACCEL` and `VTIUM_DISPLAY_BUFFERS` name.
    /// `docs/config.md` and the example configuration show this default,
    /// so they read the same from every build; `default` is this build's.
    pub fn tree_default(&self) -> Default {
        if self.name == HWACCEL.name {
            Default::Switch(build_hwaccel(None))
        } else if self.name == DISPLAY_BUFFERS.name {
            buffers_default(build_display_buffers(None))
        } else {
            self.default
        }
    }

    /// The paragraphs of [`Key::what`], each without its [`DOCS_ONLY`] mark.
    pub fn paragraphs(&self) -> impl Iterator<Item = &'static str> {
        self.what
            .split("\n\n")
            .map(|p| p.strip_prefix(DOCS_ONLY).unwrap_or(p))
    }

    /// The paragraphs of [`Key::what`] that the example vtium.conf shows:
    /// all but those marked [`DOCS_ONLY`], which only docs/config.md shows.
    /// The first paragraph is never marked.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn example_paragraphs(&self) -> impl Iterator<Item = &'static str> {
        self.what
            .split("\n\n")
            .filter(|p| !p.starts_with(DOCS_ONLY))
    }

    /// [`Key::what`] on one line, its paragraphs joined by a space, for a
    /// reader that shows the text on one line or wraps it itself.
    pub fn what_line(&self) -> String {
        self.paragraphs().collect::<Vec<_>>().join(" ")
    }
}

/// The values of `glyph-source` and its per-range keys.
pub const GLYPH_SOURCES: &[&str] = &vtium_font::Source::NAMES;

/// The bound of a number with no bound of its own: the largest value a
/// 32-bit unsigned field holds.
const UINT_MAX: u64 = u32::MAX as u64;

pub const CONFIGDIR: Key = Key {
    name: "configdir",
    short: Some('c'),
    kind: Kind::Text,
    default: Default::Text("/etc/vtium"),
    scope: Scope::CommandLine,
    levels: NONE,
    reload: Reload::Restart,
    what: "The folder that holds `vtium.conf`, vtium's configuration file.",
};

pub const HELP: Key = Key {
    name: "help",
    short: Some('h'),
    kind: Kind::Switch,
    default: Default::Switch(false),
    scope: Scope::CommandLine,
    levels: NONE,
    reload: Reload::Restart,
    what: "Print the options and exit.",
};

pub const VERSION: Key = Key {
    name: "version",
    short: Some('V'),
    kind: Kind::Switch,
    default: Default::Switch(false),
    scope: Scope::CommandLine,
    levels: NONE,
    reload: Reload::Restart,
    what: "Print the version, the source revision and the optional features of the build, then exit.",
};

pub const DEBUG: Key = Key {
    name: "debug",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(false),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::Restart,
    what: "Log debug messages too, to help find what went wrong. When off, vtium logs information messages, warnings and errors.",
};

pub const VT: Key = Key {
    name: "vt",
    short: None,
    kind: Kind::Text,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::Restart,
    what: "The VT to run on: a number N for `/dev/ttyN`, a name under `/dev`, or a path. When unset, vtium runs on the VT where it starts, or else on the next free VT.",
};

pub const SWITCHVT: Key = Key {
    name: "switchvt",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(true),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::Restart,
    what: "Switch to vtium's VT when vtium starts. When off, vtium waits until another program switches to its VT.",
};

pub const LOGIN: Key = Key {
    name: "login",
    short: Some('l'),
    kind: Kind::Command,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP_HEAD,
    reload: Reload::NextSession,
    what: "The command that each console runs, such as a login prompt or a shell.\n\n\
           When unset, the command is `/bin/login -p` with `reset-env` on, and `/bin/login` with it off. vtium replaces a word `$NAME` with that environment variable's value. `$$` writes a literal `$` at the start of a word.",
};

pub const ONESHOT: Key = Key {
    name: "oneshot",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(false),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::NextSession,
    what: "Exit when the console's command exits, and do not start it again.",
};

pub const DISPLAY_GROUP_CONSOLES_MAX: Key = Key {
    name: "display-group-consoles-max",
    short: None,
    kind: Kind::Number {
        min: 1,
        max: CONSOLES_BOUND as u64,
        unit: "consoles",
        words: &[],
    },
    default: Default::Number(HEAD_CONSOLES_DEFAULT as u64),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::HeadRebuilt,
    what: "The most consoles that one display group can have, whatever its `consoles` line says.",
};

pub const OSD: Key = Key {
    name: "osd",
    short: None,
    kind: Kind::Choice(&["full", "minimal", "off", "silent"]),
    default: Default::Text("minimal"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "What the on-screen display shows at the top of each screen after a change, such as a console switch.\n\n\
           `full` shows a line across the top, such as `● desk · console 2 of 3`. `minimal` shows a dot in the top-right character cell, filled on the active display group and hollow on the others. `off` shows nothing. With these three, a notice about a problem still shows, such as errors in vtium.conf.\n\n\
           `silent` shows nothing, and it hides vtium's notices too. vtium still writes each notice to its log. Two screens appear even under `silent`, because no console runs while they show. One is the panic screen of a closed vtium.conf that cannot run. The other is the notice that vtium stopped every screen because a session kept ending.",
};

pub const OSD_TIMEOUT: Key = Key {
    name: "osd-timeout",
    short: None,
    kind: Kind::Number {
        min: 1,
        max: 600,
        unit: "s",
        words: &["never"],
    },
    default: Default::Number(3),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "How long the on-screen display stays visible after a change. `never` keeps it visible all the time.",
};

pub const FOCUS_MARK: Key = Key {
    name: "focus-mark",
    short: None,
    kind: Kind::Choice(&["auto", "always", "off"]),
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The old name for `osd` and `osd-timeout`.\n\n\
           vtium reads it only when `osd` and `osd-timeout` are not set. `auto` means `osd = minimal`, `always` means `osd = minimal` with `osd-timeout = never`, and `off` means `osd = off`. When it is set, vtium logs the new keys.",
};

pub const NOTICE_FOREGROUND: Key = Key {
    name: "notice-foreground",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([31, 41, 51]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The text color of a notice. A notice is a box that reports a problem, such as errors in vtium.conf. A notice appears with every value of `osd` except `silent`.",
};

pub const NOTICE_BACKGROUND: Key = Key {
    name: "notice-background",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([254, 226, 226]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The background color of a notice. While a notice shows, the line of the on-screen display appears in the same box, in the colors of the notice.",
};

pub const NOTICE_BORDER: Key = Key {
    name: "notice-border",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([185, 28, 28]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The border color of a notice.",
};

pub const KERNEL_MESSAGES: Key = Key {
    name: "kernel-messages",
    short: None,
    kind: Kind::Choice(&["after-plymouth", "always"]),
    default: Default::Text("after-plymouth"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "When vtium shows the kernel's warnings and errors on the screen.\n\n\
           vtium shows each new kernel message of level warning or higher on top of the console, if the console log level lets it through. `quiet` and `loglevel=` on the kernel command line set that level. vtium never writes kernel messages into a console's session.\n\n\
           `after-plymouth` leaves the messages to Plymouth, the boot splash program, while Plymouth runs. vtium shows new messages after Plymouth quits, but not the messages that came while Plymouth ran. On a machine without Plymouth, vtium shows them from its start. `always` shows them whether Plymouth runs or not.",
};

pub const OSD_FOREGROUND: Key = Key {
    name: "osd-foreground",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([229, 231, 235]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The text color of the on-screen display: the line of `osd = full` and the dot of `osd = minimal`.",
};

pub const OSD_BACKGROUND: Key = Key {
    name: "osd-background",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([31, 41, 51]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The background color of the on-screen display: behind the line of `osd = full`, and behind the dot of `osd = minimal`.",
};

pub const OSD_BORDER: Key = Key {
    name: "osd-border",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([97, 110, 124]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The border color of the on-screen display with `osd = full`. The dot of `osd = minimal` has no border.",
};

/// The six keys of the notices' and the on-screen display's colors, each
/// row a text, a box and its edge (ADR-1401 D5).
pub const OVERLAY_COLORS: [[&Key; 3]; 2] = [
    [&NOTICE_FOREGROUND, &NOTICE_BACKGROUND, &NOTICE_BORDER],
    [&OSD_FOREGROUND, &OSD_BACKGROUND, &OSD_BORDER],
];

/// Another set of values for [`OVERLAY_COLORS`], which the example
/// configuration carries commented out (ADR-1401 D5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scheme {
    pub name: &'static str,
    /// What it looks like and who it is for, one sentence.
    pub what: &'static str,
    /// The notice's text, box and edge.
    pub notice: [[u8; 3]; 3],
    /// The on-screen display's text, box and edge.
    pub osd: [[u8; 3]; 3],
}

/// The example's scheme for a light terminal background.
pub const LIGHT: Scheme = Scheme {
    name: "light",
    what: "For a light terminal background. The on-screen display is a pale gray box with dark text and a gray edge. A notice is a dark red box with white text and a darker edge. So a notice differs from the on-screen display in brightness and in color.",
    notice: [[255, 255, 255], [153, 27, 27], [69, 10, 10]],
    osd: [[31, 41, 51], [243, 244, 246], [156, 163, 175]],
};

/// The example's scheme for a dark terminal background.
pub const DARK: Scheme = Scheme {
    name: "dark",
    what: "For a dark terminal background, with both boxes dark. A notice is deep red, with pale text and a light red edge. The on-screen display is near black, with light gray text and a gray edge.",
    notice: [[254, 226, 226], [185, 28, 28], [248, 113, 113]],
    osd: [[209, 213, 219], [17, 24, 39], [75, 85, 99]],
};

/// The example's scheme for color blindness.
pub const COLOR_BLIND_SAFE: Scheme = Scheme {
    name: "color-blind-safe",
    what: "For color blindness. A problem differs from a status in brightness, and in orange against blue, never in red against green. A notice is a bright orange box with near-black text. The on-screen display is a dark blue box with near-white text.",
    notice: [[28, 25, 23], [255, 176, 0], [254, 97, 0]],
    osd: [[238, 242, 255], [11, 42, 91], [100, 143, 255]],
};

/// The other schemes, in the order the example lists them.
pub const SCHEMES: [Scheme; 3] = [LIGHT, DARK, COLOR_BLIND_SAFE];

pub const CONSOLES_MAX: Key = Key {
    name: "consoles-max",
    short: None,
    kind: Kind::Number {
        min: 1,
        max: CONSOLES_BOUND as u64,
        unit: "consoles",
        words: &[],
    },
    default: Default::Number(CONSOLES_TOTAL_DEFAULT as u64),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::HeadRebuilt,
    what: "The most consoles of all display groups together.\n\n\
           Every display group keeps its first console. More consoles open, in vtium.conf's order, until the total reaches this number.",
};

pub const TERM: Key = Key {
    name: "term",
    short: Some('t'),
    kind: Kind::Text,
    default: Default::Text(TERM_NAME),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::NextSession,
    what: "The value of `TERM` that programs on the console see.\n\n\
           The default is vtium's own terminfo entry, `xterm-vtium`, which has the second name `vtium`. With either name, vtium answers capability queries (XTGETTCAP) from that entry. With `kmscon`, vtium answers from kmscon's entry. With any other value, vtium answers every query as unknown.",
};

pub const RESET_ENV: Key = Key {
    name: "reset-env",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(true),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::NextSession,
    what: "Start each console's command with only the environment variables that vtium sets. When off, the command also gets vtium's own environment.",
};

pub const BACKSPACE_DELETE: Key = Key {
    name: "backspace-delete",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(true),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::NextSession,
    what: "[Backspace] sends DEL (0x7f). When off, it sends BS (0x08).",
};

pub const SB_SIZE: Key = Key {
    name: "sb-size",
    short: None,
    kind: Kind::Number {
        min: 0,
        max: SB_SIZE_MAX as u64,
        unit: "lines",
        words: &[],
    },
    default: Default::Number(SB_SIZE_DEFAULT as u64),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::RaisedInPlace,
    what: "How many lines of scrollback each console keeps, up to `sb-size-cap`.",
};

pub const SB_SIZE_CAP: Key = Key {
    name: "sb-size-cap",
    short: None,
    kind: Kind::Number {
        min: 0,
        max: SB_SIZE_MAX as u64,
        unit: "lines",
        words: &[],
    },
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::RaisedInPlace,
    what: "The most lines that `sb-size` can ask for.\n\n\
           When unset, the cap depends on the machine's memory: 10,000 lines below 2 GiB, 30,000 from 2 GiB and 100,000 from 4 GiB.",
};

pub const SB_MEMORY: Key = Key {
    name: "sb-memory",
    short: None,
    kind: Kind::Number {
        min: SB_MEMORY_MIN as u64,
        max: SB_MEMORY_MAX as u64,
        unit: "bytes",
        words: &[],
    },
    default: Default::Number(SB_MEMORY_DEFAULT as u64),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::RaisedInPlace,
    what: "The most memory that each console's scrollback uses. When the scrollback is full, vtium drops the oldest lines, as it does past `sb-size`.\n\n\
           The value is in bytes, or in KiB, MiB or GiB with `K`, `M` or `G`, such as `6M`. The most is a quarter of the machine's memory, or the default when vtium cannot read `/proc/meminfo`.\n\n\
           When unset, vtium sizes the scrollback to fit each console's size in characters, and again when that size changes.\n\n\
           [docs] A console of up to 170×48 characters gets what is left of 16 MiB after the console's screens and the rest of vtium. So a smaller console keeps more lines. A larger console gets the same value as a 170×48 console, which this page gives as the default.\n\n\
           [docs] The default does not grow with the display or the machine's memory. On a machine with spare memory, set `sb-memory` for a longer scrollback. A value that you set stays fixed.",
};

pub const BELL: Key = Key {
    name: "bell",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(false),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Ring the console's bell when a program sends BEL.\n\n\
           A program can reset mode 1042 to silence its own bells. Mode 1042 starts set. When off, no bell rings.",
};

pub const BLINK: Key = Key {
    name: "blink",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(true),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Blink text that has SGR 5 every 500 ms, and start each session with a block cursor that blinks. When off, the text stays steady and the cursor starts as a steady block.\n\n\
           A program can choose another cursor style with DECSCUSR, which says whether the cursor blinks. A program can also set another blink pace for the cursor with the Linux console's `CSI 16 ; n ]`.",
};

pub const BLINK_TEXT: Key = Key {
    name: "blink-text",
    short: None,
    kind: Kind::Choice(&["full", "partial", "off"]),
    default: Default::Text("partial"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "How text that blinks (SGR 5 or 6) looks while a blink is off.\n\n\
           `full` hides the text. `partial` dims it halfway to its background, as for faint text (SGR 2). `off` keeps it steady. The cursor follows `blink` with each value.",
};

pub const BLINK_DECORATIONS: Key = Key {
    name: "blink-decorations",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(false),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Blink the underline and strikethrough with the text that blinks.\n\n\
           With `blink-text = full`, the lines hide while a blink is off, and with `partial` they dim. When off, they stay visible while the text blinks.",
};

pub const SYNC_TIMEOUT: Key = Key {
    name: "sync-timeout",
    short: None,
    kind: Kind::Number {
        min: 0,
        max: 10_000,
        unit: "ms",
        words: &[],
    },
    default: Default::Number(200),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The longest vtium waits for a program to finish a synchronized update (mode 2026) before it shows the screen as it is. 0 turns mode 2026 off.",
};

pub const DPMS_TIMEOUT: Key = Key {
    name: "dpms-timeout",
    short: None,
    kind: Kind::Number {
        min: 0,
        max: UINT_MAX,
        unit: "s",
        words: &[],
    },
    default: Default::Number(600),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Turn the displays off after this long with no key press or mouse action (a move, a click or the wheel). 0 never turns the displays off.",
};

pub const PROGRAM_BLANK: Key = Key {
    name: "program-blank",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(true),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Let a program set the blanking timeout and wake the displays, as `setterm --blank` does on the Linux console.\n\n\
           A program sets the timeout with `CSI 9 ; n ]`, in minutes up to 60, where 0 never blanks. `CSI 13 ]` wakes the displays. A terminal reset (RIS) sets the timeout back to `dpms-timeout`. When off, vtium ignores these sequences.\n\n\
           A key press or mouse action wakes the displays in both cases.",
};

pub const DISPLAY_WAIT: Key = Key {
    name: "display-wait",
    short: None,
    kind: Kind::Number {
        min: 0,
        max: 600,
        unit: "s",
        words: &["forever"],
    },
    default: Default::Number(10),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::Restart,
    what: "How long vtium waits for a display at its start, counted from when its VT shows.\n\n\
           If no display appears in that time, vtium exits with status 1, so the unit's `OnFailure=` can start a getty. When vtium.conf's policy is closed, vtium waits with no limit, as with `forever`.\n\n\
           vtium counts only while the VT is its own. If another program takes the VT before vtium's first frame, vtium waits for the VT to come back, then starts the full wait again.\n\n\
           [docs] X takes the VT this way at boot when X starts on another VT.\n\n\
           With 0, vtium does not wait: only a display that is ready when the VT shows counts. `forever` waits with no limit.\n\n\
           [docs] `forever` suits a machine whose only display connects through a USB adapter (DisplayLink, `udl`). A person can plug in that adapter at any time.\n\n\
           After a display has appeared, vtium never exits for lack of one.",
};

pub const DISPLAY_BUFFERS: Key = Key {
    name: "display-buffers",
    short: None,
    kind: Kind::Choice(&["1", "2", "3"]),
    default: buffers_default(DISPLAY_BUFFERS_BUILD),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::HeadRebuilt,
    what: "How many frame buffers each DRM display keeps, the same number for every display.\n\n\
           `3` keeps three buffers: no frame waits for the one before it to reach the screen, and each display needs memory for one more frame. `2` keeps two. `1` keeps one and uses the least memory, but vtium then draws into the buffer on screen, so a half-drawn frame can show.\n\n\
           A framebuffer device (fbdev) always keeps one buffer. When unset, the N of `make DISPLAY_BUFFERS=N` decides. Without N, a build uses 3 with optional features, 2 in the smallest build (minspec), and 1 only below minspec.\n\n\
           [docs] `vtium config get display-buffers` prints the draft's value followed by `draft`. When the draft sets no value, the command prints the build's default followed by `default`. That default is `unset` when the build sets no number. The paragraph above then gives the number.",
};

pub const SCROLL_DRAW: Key = Key {
    name: "scroll-draw",
    short: None,
    kind: Kind::Choice(&["auto", "pan", "copy", "redraw"]),
    default: Default::Text("auto"),
    scope: Scope::Anywhere,
    levels: TOP_HEAD,
    reload: Reload::HeadRebuilt,
    what: "How a display group's displays show text that scrolls.\n\n\
           `auto` pans where the display's driver allows it, and copies where it does not. `pan` does the same, and logs a warning when the driver does not allow the pan. `copy` always copies. `redraw` draws again every line that a scroll moves.\n\n\
           [docs] A display group that draws with the GPU, or can move to the GPU, always uses `redraw`. A build without the `scroll-pan` feature also always uses `redraw`.\n\n\
           [docs] To pan, vtium keeps each display buffer taller than the screen. A scroll then moves the area of the buffer that the screen shows. So vtium draws only the new lines. To copy, vtium keeps the drawn lines in memory, and copies the area on the screen to the display.\n\n\
           [docs] `redraw` takes the least memory. A display buffer that pans holds about two screens. A copy keeps about one screen of memory for each display. A build without `scroll-pan` logs once that it ignores `pan` and `copy`.",
};

pub const SMOOTH_SCROLL: Key = Key {
    name: "smooth-scroll",
    short: None,
    kind: Kind::Choice(&["off", "on"]),
    default: Default::Text("off"),
    scope: Scope::Anywhere,
    levels: TOP_LOOK_HEAD,
    reload: Reload::HeadRebuilt,
    what: "Turn on smooth scroll.\n\n\
           [docs] Smooth scroll needs a build with the `smooth-scroll` feature. When off, the default, vtium centers the text on the screen. A screen whose size is not a whole number of character cells leaves pixels over. These pixels form bars of the border's color on both sides of the text. When on, the last row of the text touches the bottom of the screen. `partial-row` then sets what the pixel lines above the text show. A build without the `smooth-scroll` feature always centers the text.\n\n\
           [docs] A display group's value wins over its look's value, and both win over the top level's value. The key also sets whether the scrolls of a console slide when the console starts. A program can then switch the slide with DECSCLM (mode 4). `CSI ? 4 h` asks for smooth scroll, and `CSI ? 4 l` asks for jump scroll. A reset of the terminal goes back to the key's value. DECSCLM never moves the text. Only the key sets where the text sits.\n\n\
           [docs] When vtium draws with the GPU, the text slides by pixels when it scrolls. When vtium draws with the CPU, the text slides where `scroll-draw` pans or copies the lines. The text scrolls by whole rows when `scroll-draw` is `redraw`, and in a build without the `scroll-pan` feature. The text also scrolls by whole rows while a display's buffers are too short to pan, as for a moment after a change of font.",
};

pub const SMOOTH_SCROLL_CATCH_UP: Key = Key {
    name: "smooth-scroll-catch-up",
    short: None,
    kind: Kind::Number {
        min: 20,
        max: 500,
        unit: "ms",
        words: &[],
    },
    default: Default::Number(80),
    scope: Scope::Anywhere,
    levels: TOP_HEAD,
    reload: Reload::HeadRebuilt,
    what: "How long a smooth scroll takes to catch up.\n\n\
           [docs] While `smooth-scroll` is on, the text slides in about this time to where the program put the text. At each frame, the text moves by the distance it still has to go, times the time since the last frame, divided by this time. A shorter time makes the text follow the program more closely. A longer time makes the text glide.\n\n\
           [docs] vtium ignores this key where the text scrolls by whole rows and does not slide. `smooth-scroll` says where that happens when vtium draws with the CPU.",
};

pub const SMOOTH_SCROLL_MIN_SPEED: Key = Key {
    name: "smooth-scroll-min-speed",
    short: None,
    kind: Kind::Number {
        min: 1,
        max: 200,
        unit: "rows/s",
        words: &[],
    },
    default: Default::Number(20),
    scope: Scope::Anywhere,
    levels: TOP_HEAD,
    reload: Reload::HeadRebuilt,
    what: "A smooth scroll's slowest speed.\n\n\
           [docs] While `smooth-scroll` is on, the text slides at least this many rows a second. The last pixels of a scroll also move at least this fast, so the text does not crawl into place. At the default, one new line slides into place in three frames of a 60 Hz display.\n\n\
           [docs] vtium ignores this key where the text scrolls by whole rows and does not slide. `smooth-scroll` says where that happens when vtium draws with the CPU.",
};

pub const SMOOTH_SCROLL_MAX_DELAY: Key = Key {
    name: "smooth-scroll-max-delay",
    short: None,
    kind: Kind::Number {
        min: 50,
        max: 1_000,
        unit: "ms",
        words: &[],
    },
    default: Default::Number(200),
    scope: Scope::Anywhere,
    levels: TOP_HEAD,
    reload: Reload::HeadRebuilt,
    what: "How far a smooth scroll can fall behind.\n\n\
           [docs] While `smooth-scroll` is on, the text never falls further behind the program than this time. When the screen would show the program's output later than this time, the text jumps by whole rows to catch up. Only the fraction of a row that is left slides. The text also jumps when it falls 4 rows behind, and when a program prints a row each frame or faster. So a fast program never waits for the scroll.\n\n\
           [docs] vtium ignores this key where the text scrolls by whole rows and does not slide. `smooth-scroll` says where that happens when vtium draws with the CPU.",
};

pub const PARTIAL_ROW: Key = Key {
    name: "partial-row",
    short: None,
    kind: Kind::Choice(&["history", "blank", "fade"]),
    default: Default::Text("history"),
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::HeadRebuilt,
    what: "What the pixel lines left over above the text show while `smooth-scroll` is on.\n\n\
           [docs] A screen whose height is not a whole number of rows leaves pixel lines over. While `smooth-scroll` is on, these lines lie above the first row of the text. `history` shows the bottom of the scrollback row above the screen, cut off at the edge of the screen. `blank` shows the border's color. `fade` shows the row above, and the row fades into the border's color toward the edge of the screen.\n\n\
           [docs] While `smooth-scroll` is off, vtium centers the text. The pixels left over then show the border's color, whatever this key says. A build without the `scroll-pan` feature shows the border's color with every value.\n\n\
           [docs] vtium logs one line for each display whose size leaves pixels over. The line names each axis that does not divide evenly, with the cells that fit along it and the pixels left over.",
};

pub const HWACCEL: Key = Key {
    name: "hwaccel",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(HWACCEL_DEFAULT),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::HeadRebuilt,
    what: "Draw with the GPU, in a build that supports it.\n\n\
           Off by default, unless vtium was built with `make HWACCEL=on`.\n\n\
           [docs] `vtium config get hwaccel` prints the draft's value followed by `draft`, or the build's default followed by `default`. `vtium config set hwaccel on` turns `hwaccel` on in the draft.",
};

pub const USE_ORIGINAL_MODE: Key = Key {
    name: "use-original-mode",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(false),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::HeadRebuilt,
    what: "Keep each display's current resolution. When off, vtium sets each display's preferred resolution.",
};

pub const MODE: Key = Key {
    name: "mode",
    short: None,
    kind: Kind::Mode,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::HeadRebuilt,
    what: "A display's resolution and refresh rate.\n\n\
           `WxH[@RATE]` sets it for every display, `[CONNECTOR]WxH` for one connector, and `GPU[CONNECTOR]WxH` for one connector on one graphics card, which its udev `ID_PATH` names. Write one `mode` line per display. The most specific match wins. When unset, each display uses its preferred resolution. A `mode` line turns `use-original-mode` off.",
};

pub const PALETTE: Key = Key {
    name: "palette",
    short: None,
    kind: Kind::Name(&[
        "legacy",
        "custom",
        "nord",
        "solarized",
        "solarized-black",
        "solarized-white",
        "soft-black",
        "base16-dark",
        "base16-light",
        "vga",
    ]),
    default: Default::Text("legacy"),
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::InPlace,
    what: "The color scheme: the 16 basic colors, the default text and background colors, and the cursor and selection colors.\n\n\
           The value names a built-in color scheme, `custom`, which takes the colors from the `palette-*` keys, or a file `NAME.palette` in `/etc/vtium/palettes` or `/usr/share/vtium/palettes`. A look's own `palette` wins.\n\n\
           [docs] A color scheme file uses Ghostty's theme format. When a color scheme file does not exist or is not valid, vtium logs one line and draws a fallback color scheme. A look falls back to the top level's color scheme, and the top level falls back to `legacy`. See [Color schemes](palettes.md).",
};

pub const PALETTE_BLACK: Key = Key {
    name: "palette-black",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([0, 0, 0]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 0 (black) when `palette = custom`.",
};

pub const PALETTE_RED: Key = Key {
    name: "palette-red",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([205, 0, 0]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 1 (red) when `palette = custom`.",
};

pub const PALETTE_GREEN: Key = Key {
    name: "palette-green",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([0, 205, 0]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 2 (green) when `palette = custom`.",
};

pub const PALETTE_YELLOW: Key = Key {
    name: "palette-yellow",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([205, 205, 0]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 3 (yellow) when `palette = custom`.",
};

pub const PALETTE_BLUE: Key = Key {
    name: "palette-blue",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([0, 0, 238]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 4 (blue) when `palette = custom`.",
};

pub const PALETTE_MAGENTA: Key = Key {
    name: "palette-magenta",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([205, 0, 205]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 5 (magenta) when `palette = custom`.",
};

pub const PALETTE_CYAN: Key = Key {
    name: "palette-cyan",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([0, 205, 205]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 6 (cyan) when `palette = custom`.",
};

pub const PALETTE_LIGHT_GREY: Key = Key {
    name: "palette-light-grey",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([229, 229, 229]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 7 (light grey) when `palette = custom`.",
};

pub const PALETTE_DARK_GREY: Key = Key {
    name: "palette-dark-grey",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([127, 127, 127]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 8 (dark grey) when `palette = custom`.",
};

pub const PALETTE_LIGHT_RED: Key = Key {
    name: "palette-light-red",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([255, 0, 0]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 9 (light red) when `palette = custom`.",
};

pub const PALETTE_LIGHT_GREEN: Key = Key {
    name: "palette-light-green",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([0, 255, 0]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 10 (light green) when `palette = custom`.",
};

pub const PALETTE_LIGHT_YELLOW: Key = Key {
    name: "palette-light-yellow",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([255, 255, 0]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 11 (light yellow) when `palette = custom`.",
};

pub const PALETTE_LIGHT_BLUE: Key = Key {
    name: "palette-light-blue",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([92, 92, 255]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 12 (light blue) when `palette = custom`.",
};

pub const PALETTE_LIGHT_MAGENTA: Key = Key {
    name: "palette-light-magenta",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([255, 0, 255]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 13 (light magenta) when `palette = custom`.",
};

pub const PALETTE_LIGHT_CYAN: Key = Key {
    name: "palette-light-cyan",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([0, 255, 255]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 14 (light cyan) when `palette = custom`.",
};

pub const PALETTE_WHITE: Key = Key {
    name: "palette-white",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([255, 255, 255]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Color 15 (white) when `palette = custom`.",
};

pub const PALETTE_FOREGROUND: Key = Key {
    name: "palette-foreground",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([229, 229, 229]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The default text color when `palette = custom`.",
};

pub const PALETTE_BACKGROUND: Key = Key {
    name: "palette-background",
    short: None,
    kind: Kind::Rgb,
    default: Default::Rgb([0, 0, 0]),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The default background color when `palette = custom`.",
};

pub const UNDERLINE_COLOR: Key = Key {
    name: "underline-color",
    short: None,
    kind: Kind::DecoColor,
    default: Default::Text("fg"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The color of underlines (SGR 4 in every style, and SGR 21).\n\n\
           `fg` uses the text's color. A color number uses the color with that number. `#rrggbb` uses that color. A color that a program sets with SGR 58 wins, unless `force-decoration-colors` is on.\n\n\
           [docs] A program can change a numbered color with OSC 4.",
};

pub const STRIKE_COLOR: Key = Key {
    name: "strike-color",
    short: None,
    kind: Kind::DecoColor,
    default: Default::Text("fg"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The color of strikethrough (SGR 9), with the same values as `underline-color`.",
};

pub const FORCE_DECORATION_COLORS: Key = Key {
    name: "force-decoration-colors",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(false),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Use `underline-color` even when a program sets its own underline color (SGR 58).",
};

pub const CLIPBOARD_WRITE: Key = Key {
    name: "clipboard-write",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(true),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Let programs copy text to vtium's clipboard (OSC 52). When off, vtium ignores what they send.\n\n\
           vtium keeps the last text copied, by a program or by you, and the middle mouse button and the `key-paste` key paste it.\n\n\
           [docs] The console has no system clipboard.",
};

pub const XKB_MODEL: Key = Key {
    name: "xkb-model",
    short: None,
    kind: Kind::Text,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The keyboard model, as xkeyboard-config names it.",
};

pub const XKB_LAYOUT: Key = Key {
    name: "xkb-layout",
    short: None,
    kind: Kind::Text,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The keyboard layout, such as `us` or `de`.",
};

pub const XKB_VARIANT: Key = Key {
    name: "xkb-variant",
    short: None,
    kind: Kind::Text,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The keyboard layout's variant, such as `dvorak`.",
};

pub const XKB_OPTIONS: Key = Key {
    name: "xkb-options",
    short: None,
    kind: Kind::Text,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Keyboard options for xkb, separated by commas, such as `ctrl:nocaps`.",
};

pub const XKB_KEYMAP: Key = Key {
    name: "xkb-keymap",
    short: None,
    kind: Kind::Text,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "A keymap file. When set, vtium uses it instead of the model, layout, variant and options, and falls back to them if the file cannot be used.",
};

pub const XKB_COMPOSE_FILE: Key = Key {
    name: "xkb-compose-file",
    short: None,
    kind: Kind::Text,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "A compose table file, used instead of the locale's.",
};

pub const XKB_REPEAT_DELAY: Key = Key {
    name: "xkb-repeat-delay",
    short: None,
    kind: Kind::Number {
        min: 0,
        max: 999,
        unit: "ms",
        words: &[],
    },
    default: Default::Number(250),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "How long a held key waits before it starts to repeat. 0 means 250 ms.",
};

pub const XKB_REPEAT_RATE: Key = Key {
    name: "xkb-repeat-rate",
    short: None,
    kind: Kind::Number {
        min: 0,
        max: 999,
        unit: "ms",
        words: &[],
    },
    default: Default::Number(50),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The time between the repeats of a held key. 0 means 50 ms.",
};

pub const MOUSE: Key = Key {
    name: "mouse",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(true),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::HeadRebuilt,
    what: "Use mice, touchpads and touchscreens.",
};

pub const NATURAL_SCROLLING: Key = Key {
    name: "natural-scrolling",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(false),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Reverse the mouse wheel.\n\n\
           [docs] The wheel then scrolls the other way, both in vtium's scrollback and for programs.\n\n\
           [docs] The reverse also applies to the arrow keys that vtium sends to full-screen programs (mode 1007). [Ctrl] with the wheel turned up still zooms in.",
};

pub const POINTER_CHAR: Key = Key {
    name: "pointer-char",
    short: None,
    kind: Kind::Char,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Show the mouse pointer as this character, in the console's font.\n\n\
           [docs] When unset, or when the font cannot draw the character, the pointer is an arrow.\n\n\
           [docs] The character fills the character cell under the pointer, white with a dark outline, like the arrow.",
};

pub const POINTER_THEME: Key = Key {
    name: "pointer-theme",
    short: None,
    kind: Kind::Path,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::InPlace,
    what: "The SVG file or cursor theme folder whose pictures the pointer takes.\n\n\
           [docs] The value is an SVG file in vtium's pointer file format, or the folder of a desktop cursor theme, such as `/usr/share/icons/Adwaita`. vtium installs its own pictures as `/usr/share/vtium/pointers.svg`. You can copy and edit that file. [The pointer file reference](https://vtium.github.io/vtium/reference/pointer-file/) describes the format.\n\n\
           [docs] When unset, vtium draws its own pictures. A shape that the file does not have keeps vtium's own picture. `pointer-char` keeps the default shape. The font helper draws the pictures in its sandbox, so the console never reads the contents of a pointer file. vtium searches no icon folder and follows no `Inherits=` line. So name the folder that holds the `cursors` folder.\n\n\
           [docs] A look's own `pointer-theme` wins over this one.",
};

pub const POINTER_SIZE: Key = Key {
    name: "pointer-size",
    short: None,
    kind: Kind::Number {
        min: 8,
        max: 64,
        unit: "pixels",
        words: &[],
    },
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The size of a cursor theme's pointer.\n\n\
           [docs] The value means the same as a desktop's cursor size. When unset, vtium picks the size nearest to the height of a character cell. vtium ignores this key for an SVG pointer file, and draws that pointer one cell tall.",
};

pub const SOFT_CURSOR: Key = Key {
    name: "soft-cursor",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(false),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "vtium ignores this key, and draws the mouse pointer into the picture on every display.\n\n\
           [docs] So a look's effects also change the pointer. vtium still accepts the key, so a vtium.conf that sets the key passes `vtium check-config`. vtium logs once that it ignores the key. The key once chose between the display's hardware cursor and the picture.",
};

pub const POINTER_HIDE_TIMEOUT: Key = Key {
    name: "pointer-hide-timeout",
    short: None,
    kind: Kind::Number {
        min: 0,
        max: 86_400,
        unit: "s",
        words: &[],
    },
    default: Default::Number(20),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Hide the mouse pointer after this long without mouse activity, until it moves again. 0 never hides it.",
};

pub const POINTER_HIDE_WHILE_TYPING: Key = Key {
    name: "pointer-hide-while-typing",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(false),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Hide the mouse pointer while you type, until it moves again. A key that vtium handles itself, such as a shortcut, does not hide it.",
};

pub const FONT_ENGINE: Key = Key {
    name: "font-engine",
    short: None,
    kind: Kind::Choice(&["freetype", "pango", "psf", "unifont", "8x16"]),
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::InPlace,
    what: "Which kind of font to use. When unset, vtium tries each kind that the build supports, in the order listed.",
};

pub const FONT_NAME: Key = Key {
    name: "font-name",
    short: None,
    kind: Kind::Text,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::InPlace,
    what: "The console's font.\n\n\
           The value is the name of a font set, a file `NAME.vtfrit` in `/etc/vtium/fonts`, or of a kbd console font. The value can also be the absolute path of a PSF, BDF or TrueType font file, which vtium then uses alone.\n\n\
           When unset, the built-in look `default` decides. If vtium cannot use the font, vtium draws Terminus, else its built-in font, and logs why.\n\n\
           [docs] `default` draws Cullet Mono where the character cell is at least 8x16 pixels, else bitmap Terminus, else vtium's built-in font. Behind those fonts, `default` adds icons, emoji and GNU Unifont. If the font that this key names does not exist, vtium also falls back to Terminus. vtium does the same when the font's cell is smaller than the look's `min-cell`. The font set's own layers, then Unifont, stand behind Terminus. A look's own `font-name` wins over this key. The built-in looks `vt-console` and `builtin` also win, because they name their own fonts. The built-in looks are in the vtium program itself, and read no font set file.\n\n\
           [docs] vtium does not read the console font that vconsole.conf names. To use that font, name that font here. The minspec build, the smallest build, tries Terminus first, then Cullet Mono.",
};

pub const FONT_FRITS: Key = Key {
    name: "font-frits",
    short: None,
    kind: Kind::Path,
    default: Default::Text(FRITS),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The folder that holds the font sets: the `NAME.vtfrit` files that `font-name` names.\n\n\
           The value must be an absolute path. vtium ignores a relative or empty path and logs why.\n\n\
           [docs] The default is the folder that the build of vtium sets.",
};

pub const FONT_PATHS: Key = Key {
    name: "font-paths",
    short: None,
    kind: Kind::Paths,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The folders where vtium looks, in order, for installed fonts that a font set's `font:` lines name.\n\n\
           Separate the folders with `:`, as in `PATH`. Each folder must be an absolute path. The list replaces the built-in list. vtium skips a folder that is not an absolute path, logs why, and uses the rest.\n\n\
           [docs] The list can reorder or leave out the system's folders.\n\n\
           When unset, vtium searches `/usr/share/fonts` and `/usr/local/share/fonts`. vtium never draws a font in a folder that you own, such as `~/.local/share/fonts`, even when the list names the folder. Root does not own the font, so it fails the trust rule. Install it as a system font instead.",
};

pub const FONT_HELPER: Key = Key {
    name: "font-helper",
    short: None,
    kind: Kind::Text,
    default: Default::Text(HELPER_PROGRAM),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::Restart,
    what: "The font helper: the program that vtium starts to draw a font set's characters. The font helper runs as `nobody` when vtium runs as root.\n\n\
           vtium opens the program once, at its start, and runs every font helper from that open file. So vtium uses an upgraded font helper only after a restart.\n\n\
           vtium refuses a font helper whose path is not absolute, that is not a regular file, or that is setuid or setgid. vtium also refuses one that anyone but root or vtium's own account owns, or that its group or other users can write. vtium then logs why and uses its built-in font. vtium starts the font helper through `/proc/self/fd`, so `/proc` must be mounted.\n\n\
           [docs] The default is the path that the build of vtium sets.",
};

pub const HELPER_SANDBOX: Key = Key {
    name: "helper-sandbox",
    short: None,
    kind: Kind::Choice(&["off", "on"]),
    default: Default::Text("on"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::Restart,
    what: "Whether the font helper and the image helper lock themselves in with seccomp filters and landlock.\n\n\
           When off, a font or an image that takes over a helper can reach the network and change the files of that helper's account.\n\n\
           [docs] The rest of the helpers' sandbox stays in place. The helpers still run in an account that is never root, with no capabilities and no new privileges. The helpers also keep an empty environment, and limits on memory and CPU. vtium still examines everything that a helper sends back. A helper under the control of a font or an image can also signal and trace the other processes of its account. Turn the sandbox off only when vtium runs inside another sandbox whose kernel refuses the helpers' filters. You can also turn the sandbox off to find out whether the sandbox causes a failure. Only vtium.conf and vtium's command line set this key, so a font set, a look or a program cannot change the key. On a kernel that has no seccomp filters, the helpers run without the filters even when this key is on. vtium then logs the reason.",
};

pub const FONT_SIZE: Key = Key {
    name: "font-size",
    short: None,
    kind: Kind::Number {
        min: 0,
        max: CELL_SIDE_MAX as u64,
        unit: "pt",
        words: &[],
    },
    default: Default::Number(0),
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::InPlace,
    what: "The font size in points (1/72 inch).\n\n\
           The size in pixels is points × DPI ÷ 72, at the display's density (`display-dpi`). The value overrides a font set's `cell=` line. 0 picks a size to suit each display.",
};

pub const FONT_HINTING: Key = Key {
    name: "font-hinting",
    short: None,
    kind: Kind::Choice(&["light", "full"]),
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::InPlace,
    what: "How vtium fits outline fonts to the pixel grid (hinting). The key overrides a font set's `hinting=` line.\n\n\
           `light` fits each character vertically only. `full` fits a TrueType font both ways, and a CFF font as `light` does. vtium does not hint bitmap fonts.\n\n\
           vtium does not use this key yet: each font set's `hinting=` line decides, or `light` where it has none.",
};

pub const FONT_LINE_SPACING: Key = Key {
    name: "font-line-spacing",
    short: None,
    kind: Kind::Number {
        min: 0,
        max: 100,
        unit: "%",
        words: &[],
    },
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::InPlace,
    what: "Extra space between lines of text, which overrides a font set's `line-spacing=` line.\n\n\
           The value is a whole percentage of the text height, rounded to whole pixels and split above and below each line. So the console has fewer lines. When `font-size` overrides a font set's `cell=` size, the character cell grows by the spacing. When unset, the font set's `line-spacing=` decides, or 0 where it has none.\n\n\
           [docs] Letters keep their size in the middle of the taller line. Line and block characters stretch to fill the line. The `fit=` lines of a font set choose how each set of characters fits the line.",
};

pub const FONT_LIGATURES: Key = Key {
    name: "font-ligatures",
    short: None,
    kind: Kind::Choice(&["off", "on"]),
    default: Default::Text("on"),
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::InPlace,
    what: "Draw the ligatures of a font for code, such as `->` and `!=`, across the character cells of their characters. `off` draws each character on its own.\n\n\
           [docs] Each character keeps its own cell. A ligature splits into its characters while the cursor is on one of them, or while a selection covers only some of them. A ligature also splits when its characters differ in color or style. Bitmap fonts and the built-in fonts show no ligatures.",
};

pub const CELL: Key = Key {
    name: "cell",
    short: None,
    kind: Kind::Cell,
    default: Default::Unset,
    scope: Scope::Section,
    levels: LOOK,
    reload: Reload::InPlace,
    what: "The size of a look's character cell, in the form of a font set's `cell=` line (WIDTHxHEIGHT).\n\n\
           `cell` overrides the `cell=` and `size=` lines of the look's font set, and the top-level `font-size`. A `font-size` other than 0 in the same look overrides `cell`. When unset, the font set's `cell=` decides.",
};

pub const MIN_CELL: Key = Key {
    name: "min-cell",
    short: None,
    kind: Kind::Text,
    default: Default::Unset,
    scope: Scope::Section,
    levels: LOOK,
    reload: Reload::InPlace,
    what: "The smallest character cell that a look's font can draw in: `any`, or `WIDTHxHEIGHT` in pixels, such as `8x16`.\n\n\
           Where the font's cell on a display is narrower or lower, vtium draws the look's text in the next font. In the built-in look `default`, that is Terminus after Cullet Mono, and in your own look, bitmap Terminus, then the built-in font. The look keeps its colors, its vtlook and its other keys. When unset, the value is `any`, which every cell meets.\n\n\
           [docs] vtium judges the cell at the display group's size, and again at each zoom. So the look's own font comes back when the cell is large enough. vtium logs one line each time a font misses its `min-cell`. A value other than `any` or a size drops the look's section, as any bad value in a look does.",
};

pub const ALLOW_FONT_OPS: Key = Key {
    name: "allow-font-ops",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(true),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Let programs switch the console's font, and ask which font is in use, with OSC 50.\n\n\
           A program switches with `OSC 50 ; NAME ST` and asks with `OSC 50 ; ? ST`. vtium reads both as xterm's control sequences define OSC 50.\n\n\
           A switch lasts until that program's session ends. vtium then returns to the font and size that `font-name` and `font-size` set.\n\n\
           [docs] The query reports the name of the font on screen: the name of a font set or of a built-in font. For a font that `font-name` gives as a file's path or as a font family, the query reports that path or the family's name. A program can send that name back to return to that font.\n\n\
           When off, vtium ignores a switch and a query.\n\n\
           [docs] A program can still ask for the trial of a look with OSC 50, as vtium-config's Use does, and ask how it went, since the look stays only when a person at the machine keeps it.\n\n\
           [docs] The key is on by default. A program can choose an installed font set, a built-in font, or the font that its console started in. A program can also choose a font file that root installed and activated. vtium takes such a file only when the file is active and sits in a folder that vtium searches for fonts. A file is active when `batch.conf` or a list in `/usr/share/vtium/batch.d` or `/etc/vtium/batch.d` names it. Root must own that folder, and only root can change that folder or a folder above it. See [Active fonts](fonts.md#active-fonts).\n\n\
           [docs] vtium reads a font set only when root owns the file of the font set. No other user can change that file or a folder above that file.",
};

pub const ALLOW_WINDOW_OPS: Key = Key {
    name: "allow-window-ops",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(false),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Let programs set the size of the console's text area in rows and columns (xterm's window operation `CSI 8 ; ROWS ; COLUMNS t`).\n\n\
           vtium meets the request with the largest font size at which the displays hold that many rows and columns. The console's grid then has exactly that size. If the displays cannot hold it even at the smallest font size, the grid gets the rows and columns that fit there. A number left out keeps that side as it is, and 0 fills the display on that side.\n\n\
           [docs] The grid is exact. But a display can draw the grid in larger character cells than that font size gives, to fill more of the screen. When a program asks for the cell size, as with `CSI 16 t`, vtium reports the cell of that font size.\n\n\
           The size lasts until the session of the program that asked for it ends, or until you zoom. Then vtium returns to the size that `font-size` sets.\n\n\
           When off, vtium ignores the request. The default is off, as with xterm's `allowWindowOps`. A program can always ask for the size, with `CSI 18 t`.",
};

pub const ALLOW_DISPLAY_OPS: Key = Key {
    name: "allow-display-ops",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(true),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Let a console's program hand the display to a graphical program, such as a video player, and take the display back without a VT switch.\n\n\
           The program sends `OSC setBackground ST` to hand the display over, and `OSC setForeground ST` to take it back: kmscon's private sequences. Only the console that a display group shows can hand the display over. A display group is one terminal that vtium shows on one or more displays.\n\n\
           vtium then gives up each graphics card that drives a display of that display group, so the graphical program can open the card and draw. Other display groups pause on their displays on those cards. vtium sends no keys or pointer events to a display group whose displays have all paused. The VT switch keys still work.\n\n\
           vtium takes the display back at setForeground from that console, when its session ends, when you switch VTs away and back, or when vtium restarts.\n\n\
           When off, vtium ignores both sequences. On by default.\n\n\
           [docs] When a seat manager, logind or seatd, gives vtium its seat, vtium ignores setBackground and logs that it ignores the sequence. A graphical program then runs in a session of its own on another VT.",
};

pub const ALLOW_MACRO_LIVE: Key = Key {
    name: "allow-macro-live",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(true),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Let `vtium-config tui --macro FILE --live` play a macro on the real configuration and run its real commands.\n\n\
           [docs] vtium itself ignores the key. vtium-config reads the key only from the installed `/etc/vtium/vtium.conf`, never from a draft, an option or the environment. vtium-config makes the same tests of owner and mode on that file as vtium makes. So a person who cannot change vtium.conf cannot lift the lock.\n\n\
           [docs] When off, `--live` refuses, and the macro does not run. vtium-config then prints one line that names the key and the file. A macro that you play without `--live` runs on a scratch copy of the configuration and changes nothing. So the key does not stop that macro. A vtium.conf that fails those tests also stops live runs. The key is on by default.",
};

pub const GLYPH_SOURCE: Key = Key {
    name: "glyph-source",
    short: None,
    kind: Kind::Choice(GLYPH_SOURCES),
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "How to draw six character groups, including box drawing and blocks.\n\n\
           `font` uses the font, `sprites` uses vtium's shapes, and `auto` uses sprites where the font lacks a character. `none` shows the missing character marker. A group's own key overrides this one. Both override the font set. The default is `sprites`.",
};

pub const GLYPH_SOURCE_BOX: Key = Key {
    name: "glyph-source-box",
    short: None,
    kind: Kind::Choice(GLYPH_SOURCES),
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Overrides `glyph-source` for box drawing (U+2500 to U+257F).",
};

pub const GLYPH_SOURCE_BLOCK: Key = Key {
    name: "glyph-source-block",
    short: None,
    kind: Kind::Choice(GLYPH_SOURCES),
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Overrides `glyph-source` for block elements (U+2580 to U+259F).",
};

pub const GLYPH_SOURCE_BRAILLE: Key = Key {
    name: "glyph-source-braille",
    short: None,
    kind: Kind::Choice(GLYPH_SOURCES),
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Overrides `glyph-source` for Braille (U+2800 to U+28FF).",
};

pub const GLYPH_SOURCE_SEXTANTS: Key = Key {
    name: "glyph-source-sextants",
    short: None,
    kind: Kind::Choice(GLYPH_SOURCES),
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Overrides `glyph-source` for sextants (U+1FB00 to U+1FB3B).",
};

pub const GLYPH_SOURCE_OCTANTS: Key = Key {
    name: "glyph-source-octants",
    short: None,
    kind: Kind::Choice(GLYPH_SOURCES),
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Overrides `glyph-source` for octants (U+1CD00 to U+1CDE5).",
};

pub const GLYPH_SOURCE_LEGACY: Key = Key {
    name: "glyph-source-legacy",
    short: None,
    kind: Kind::Choice(GLYPH_SOURCES),
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Overrides `glyph-source` for the other block shapes of Symbols for Legacy Computing.",
};

pub const MISSING: Key = Key {
    name: "missing",
    short: None,
    kind: Kind::Choice(&["box", "hex"]),
    default: Default::Text("box"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "What vtium shows for a character that the font cannot draw: `box` shows □ (U+25A1), and `hex` shows the character's code in hex digits.",
};

pub const TEXT_DIRECTION: Key = Key {
    name: "text-direction",
    short: None,
    kind: Kind::Choice(&["ltr", "rtl", "auto"]),
    default: Default::Text("ltr"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::NextSession,
    what: "Which way a paragraph of text runs when the program that writes it does not say.\n\n\
           A paragraph is the text between two line ends. `ltr`, the default, runs each paragraph left to right, from the left edge. `rtl` runs it right to left, from the right edge. `auto` takes each paragraph's direction from its first letter. A paragraph that starts with an Arabic or Hebrew letter runs right to left, and any other paragraph runs left to right.\n\n\
           [docs] A paragraph keeps its direction across all the rows that it wraps to. `rtl` suits a console for Arabic, Hebrew or another right-to-left language.\n\n\
           The key never changes text that is already on the screen.\n\n\
           [docs] A program can change the direction with escape sequences. A terminal reset sets the direction back to the value of this key.\n\n\
           A build without right-to-left support (the `bidi` feature) accepts this key and does nothing with it.",
};

pub const CLUSTER_WIDTH: Key = Key {
    name: "cluster-width",
    short: None,
    kind: Kind::Choice(&["double", "single"]),
    default: Default::Text("double"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::NextSession,
    what: "How many character cells a syllable takes in Tamil, Devanagari and other scripts of South and Southeast Asia.\n\n\
           For a syllable with a spacing vowel sign, or a virama that joins two consonants, `double`, the default, gives two cells, so கொ takes two. `single` gives one cell and squeezes the syllable to fit.\n\n\
           [docs] For example, the Tamil syllable கொ is the letter க with the vowel sign ொ. With `double`, vtium draws the syllable at full size, and the shell's line editor also counts two cells for the syllable. `single` suits programs that count one cell for each syllable, such as Neovim.\n\n\
           [docs] The choice comes from the Unicode properties of each character, never from the font. A syllable takes two cells when a spacing vowel sign (General_Category Mc) follows its first letter. A syllable also takes two cells when a virama joins a consonant to the syllable. Python wcwidth's specification counts the cells the same way. No syllable takes more than two cells. When a program resets mode 2027, each character gets its own cells with either value.",
};

pub const GLYPH_CACHE: Key = Key {
    name: "glyph-cache",
    short: None,
    kind: Kind::Choice(&["minspec", "performance"]),
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "How much memory vtium uses to cache drawn characters. When unset, `minspec` (small), or `performance` in a build with the `performance-cache` feature.",
};

pub const DISPLAY_DEPTH: Key = Key {
    name: "display-depth",
    short: None,
    kind: Kind::Choice(&["auto", "1", "gray4", "gray16", "color"]),
    default: Default::Text("auto"),
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::HeadRebuilt,
    what: "How many colors or shades each display can show.\n\n\
           `1` is black and white: each character cell is lit or dark by its colors, never by their brightness. `gray4` and `gray16` are for gray panels of 4 or 16 shades. vtium sends color, and the panel turns it to gray. `color` is full color. `auto` uses what the display reports.\n\n\
           [docs] With `auto`, an fbdev device that reports 1 bit gets `1`. A known DRM panel driver gives the number of its levels.",
};

pub const DISPLAY_DPI: Key = Key {
    name: "display-dpi",
    short: None,
    // vtium-platform's DPI_MIN and DPI_MAX, the densities it believes
    kind: Kind::Number {
        min: 20,
        max: 1000,
        unit: "dpi",
        words: &[],
    },
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP_LOOK_HEAD,
    reload: Reload::InPlace,
    what: "Pixel density for converting font sizes from points to pixels. The display group's setting overrides the look's, which overrides the top level.\n\n\
           With none set, vtium uses the group's lowest density. A display without a reported size counts as 96 DPI.",
};

pub const VTLOOK: Key = Key {
    name: "vtlook",
    short: None,
    kind: Kind::Text,
    default: Default::Unset,
    scope: Scope::Anywhere,
    // a look sets its own vtlook with its `vtlook =` line, which the
    // section reader takes beside the key table, as a head takes `look`
    levels: TOP,
    reload: Reload::InPlace,
    what: "The vtlook: a file of effects that change the picture before the display shows it, such as an amber tint.\n\n\
           The value names `NAME.vtlook` in `/etc/vtium/looks` or a preset such as `amber`. A look's own `vtlook` wins over this one. Unset or `default` is the built-in vtlook, which changes no pixel.\n\n\
           [docs] vtium looks for the file in `/etc/vtium/looks` and then in `/usr/share/vtium/looks`, where the package installs its presets. So a file in `/etc/vtium/looks` takes the place of a preset with the same name. When the vtlook is not valid, the display group draws the built-in vtlook, and vtium logs where the vtlook failed. A build without support for effects accepts this key, logs one line, and draws the built-in vtlook.",
};

/// The words `look-clock` takes beside a number of frames a second.
///
/// References:
/// - ADR-1305 D4: the key's three kinds of value.
pub const LOOK_CLOCK_WORDS: &[&str] = &["refresh", "off"];

pub const LOOK_CLOCK: Key = Key {
    name: "look-clock",
    short: None,
    kind: Kind::Number {
        min: 1,
        max: 1000,
        unit: "fps",
        words: LOOK_CLOCK_WORDS,
    },
    default: Default::Text("refresh"),
    scope: Scope::Anywhere,
    levels: TOP_HEAD,
    reload: Reload::InPlace,
    what: "How often an animated vtlook redraws each display.\n\n\
           `refresh` draws again at the display's refresh rate. A number sets the most frames a second. `off` shows a still picture.\n\n\
           [docs] A vtlook animates when one of its effects reads the time or its own previous frame, such as a bar that rolls down. Each frame waits for the frame before it to reach the screen. So a number at or above the refresh rate works as `refresh`. vtium draws again on this clock only while the display group draws with the GPU, its VT shows, and the displays are not blank. Each frame costs GPU time and power. While the vtlook animates, a laptop's panel cannot enter its self-refresh mode. `off` and the screen blank (`dpms-timeout`) save that power.\n\n\
           [docs] A display group's value wins over the top level's value. Of the vtlooks that vtium ships, only `crt-afterglow` animates, through its afterglow. The shader `roll` animates any vtlook that names `roll`.",
};

/// The words `look-min-fps` takes beside a number of frames a second.
///
/// References:
/// - ADR-1304 D16: the floor's values.
pub const LOOK_MIN_FPS_WORDS: &[&str] = &["any", "refresh"];

pub const LOOK_MIN_FPS: Key = Key {
    name: "look-min-fps",
    short: None,
    kind: Kind::Number {
        min: 1,
        max: 1000,
        unit: "fps",
        words: LOOK_MIN_FPS_WORDS,
    },
    default: Default::Text("refresh"),
    scope: Scope::Anywhere,
    levels: TOP_HEAD,
    reload: Reload::InPlace,
    what: "The lowest frame rate that a vtlook must reach on a display, or the display draws the built-in vtlook.\n\n\
           `refresh` is the display's refresh rate. A number is frames a second. `any` sets no minimum.\n\n\
           [docs] To measure the rate, vtium draws 8 frames of the vtlook off screen at the display's size. vtium measures each time the vtlook loads or a display changes. A display below the minimum draws the built-in vtlook, and the other displays of the display group keep the vtlook. vtium logs the rate that it measured. The minimum applies to what the GPU can draw, not to the rate that `look-clock` sets.\n\n\
           [docs] A vtlook's own `min-fps` can raise the minimum, but never lower it. A display group's value wins over the top level's value. A display group that draws without the GPU meets every minimum. `vtium check-config` measures each vtlook on the machine's GPU at 1920×1080, and notes the rate.",
};

pub const RENDER_TIMER: Key = Key {
    name: "render-timer",
    short: None,
    kind: Kind::Choice(&["none", "osd", "log", "both"]),
    default: Default::Text("none"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::HeadRebuilt,
    what: "Measure each display's frame times once a second, and write the figures to the log, show them on screen, or both.\n\n\
           With `render-timer = osd`, vtium shows the figures at the top of each display, in the on-screen display's box. When `osd = silent`, vtium shows no figures on screen: `render-timer = osd` then shows nothing, and `render-timer = both` writes only the log.",
};

pub const KEY_PASTE: Key = Key {
    name: "key-paste",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Shift>Insert"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The key that pastes the copied text, as the middle mouse button does, once for each press.\n\n\
           With [Shift], write the character that [Shift] makes: `<Ctrl><Shift>V`, not `<Ctrl><Shift>v`. When empty, no key pastes.",
};

pub const KEY_REBOOT: Key = Key {
    name: "key-reboot",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The key that reboots the machine.\n\n\
           When unset, no key reboots.\n\n\
           [docs] When `/proc/sys/kernel/ctrl-alt-del` is 0, vtium asks init to reboot, as [Ctrl+Alt+Del] does. The services then stop first. Otherwise the kernel restarts at once.",
};

pub const KEY_POWER_OFF: Key = Key {
    name: "key-power-off",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The key that powers the machine off.\n\n\
           When unset, no key powers off.\n\n\
           [docs] vtium asks init with `SIGRTMIN+4`, which systemd treats as `poweroff.target`. So the services stop, and systemd unmounts the file systems first.",
};

pub const KEY_SUSPEND: Key = Key {
    name: "key-suspend",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The key that suspends the machine to RAM.\n\n\
           vtium asks logind to suspend. When logind is not running, or vtium was built without `logind`, vtium writes `mem` to `/sys/power/state`. When unset, no key suspends.\n\n\
           [docs] Anything that delays sleep through logind can still delay sleep, because vtium asks logind.",
};

pub const KEY_SCROLL_UP: Key = Key {
    name: "key-scroll-up",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Shift>Up"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Scroll the view back one line.",
};

pub const KEY_SCROLL_DOWN: Key = Key {
    name: "key-scroll-down",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Shift>Down"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Scroll the view forward one line.",
};

pub const KEY_PAGE_UP: Key = Key {
    name: "key-page-up",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Shift>Prior"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Scroll the view back one page. `Prior` is [Page Up].",
};

pub const KEY_PAGE_DOWN: Key = Key {
    name: "key-page-down",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Shift>Next"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Scroll the view forward one page. `Next` is [Page Down].",
};

pub const KEY_PROMPT_UP: Key = Key {
    name: "key-prompt-up",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Ctrl><Shift>Up"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Scroll the view back to the shell prompt above, which OSC 133 marks.",
};

pub const KEY_PROMPT_DOWN: Key = Key {
    name: "key-prompt-down",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Ctrl><Shift>Down"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Scroll the view forward to the shell prompt below, or to the live screen.",
};

pub const KEY_LINK_HINTS: Key = Key {
    name: "key-link-hints",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Ctrl><Shift>O"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Label each link on the screen with letters, and copy the address of the link whose label you type.\n\n\
           When empty, no key labels the links.\n\n\
           [docs] Paste the address with the middle button or [Shift+Insert]. [Escape], or this key again, stops with no copy. Only links that a program marks with OSC 8 get a label, on the main screen and on the alternate screen.",
};

pub const KEY_ZOOM_IN: Key = Key {
    name: "key-zoom-in",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Ctrl>plus,<Ctrl>equal"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Make the font of the console on screen larger.",
};

pub const KEY_ZOOM_OUT: Key = Key {
    name: "key-zoom-out",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Ctrl>minus"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Make the font of the console on screen smaller.",
};

pub const KEY_ROTATE_CW: Key = Key {
    name: "key-rotate-cw",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Logo>plus,<Logo>equal"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Turn the display group's displays a quarter turn clockwise. `Logo` is Super.",
};

pub const KEY_ROTATE_CCW: Key = Key {
    name: "key-rotate-ccw",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Logo>minus"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Turn the display group's displays a quarter turn counterclockwise.",
};

pub const KEY_RESET: Key = Key {
    name: "key-reset",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Ctrl><Shift>Delete"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Reset the console on screen, as the `reset` command does.\n\n\
           The reset clears the screen and the scrollback, and turns off every mode that a program set, the keyboard's too. Use it when keys send escape codes after a program quits.",
};

pub const KEY_CONSOLE_NEXT: Key = Key {
    name: "key-console-next",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Ctrl><Logo>Right"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Show the display group's next console.",
};

pub const KEY_CONSOLE_PREVIOUS: Key = Key {
    name: "key-console-previous",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Ctrl><Logo>Left"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Show the display group's previous console.",
};

pub const KEY_CONSOLE_OPEN: Key = Key {
    name: "key-console-open",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Ctrl><Logo>Return"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Open a console after the one on screen, unless the policy is `closed`.",
};

pub const KEY_CONSOLE_CLOSE: Key = Key {
    name: "key-console-close",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Ctrl><Logo>BackSpace"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Close the console on screen, unless it is its display group's last or the policy is `closed`.",
};

pub const KEY_FOCUS_NEXT: Key = Key {
    name: "key-focus-next",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Ctrl><Logo>Up"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Make the next display group active, from a keyboard that moves among them.",
};

pub const KEY_FOCUS_PREVIOUS: Key = Key {
    name: "key-focus-previous",
    short: None,
    kind: Kind::KeyBinding,
    default: Default::Text("<Ctrl><Logo>Down"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Make the previous display group active, from a keyboard that moves among them.",
};

pub const IMAGE_STORAGE_LIMIT: Key = Key {
    name: "image-storage-limit",
    short: None,
    kind: Kind::Number {
        min: 0,
        max: 1 << 40,
        unit: "bytes",
        words: &["auto"],
    },
    default: Default::Text("auto"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The most memory that each console uses for images, on both its screens together.\n\n\
           The value is in bytes, or in KiB, MiB or GiB with `K`, `M` or `G` (such as `64M`), up to 1 TiB. `auto` gives each console enough for four screens on its display group's displays, from 16 MiB to 192 MiB. `0` turns sixel and kitty graphics off.\n\n\
           `auto` recalculates when a display is added, removed or resized.\n\n\
           A build without image support accepts this key and shows no images.",
};

pub const MAX_GRAPHIC_SIZE: Key = Key {
    name: "max-graphic-size",
    short: None,
    kind: Kind::Size { max: 65_535 },
    default: Default::Text("10000x10000"),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "The largest image that a program can send, in pixels (`WxH`), for sixel and kitty graphics alike. vtium refuses a larger image.\n\n\
           A build without image support accepts this key and shows no images.",
};

pub const NUM_COLOR_REGISTERS: Key = Key {
    name: "num-color-registers",
    short: None,
    kind: Kind::Number {
        min: 2,
        max: 65_535,
        unit: "registers",
        words: &[],
    },
    default: Default::Number(1024),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "How many colors a sixel image can use (its color registers), and the most a program can ask for with XTSMGRAPHICS.\n\n\
           A build without image support accepts this key and shows no images.",
};

pub const PRIVATE_COLOR_REGISTERS: Key = Key {
    name: "private-color-registers",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(true),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Give each sixel image its own colors (mode 1070, after a reset).\n\n\
           When on, each sixel image starts from the default colors. When off, images share their colors. A build without image support accepts this key and shows no images.",
};

pub const IMAGE_HELPER: Key = Key {
    name: "image-helper",
    short: None,
    kind: Kind::Text,
    default: Default::Text(IMAGE_PROGRAM),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::Restart,
    what: "The image helper: the program that vtium starts, as the logged-in user, to read and decode images. The image helper reads image files and kitty graphics' shared memory, and decodes PNG and zlib-compressed images. vtium runs as root and does neither itself.\n\n\
           vtium opens the program once, at its start, and runs every image helper from that open file. So vtium uses an upgraded image helper only after a restart.\n\n\
           vtium refuses an image helper whose path is not absolute, that is not a regular file, or that is setuid or setgid. vtium also refuses one that anyone but root or vtium's own account owns, or that its group or other users can write. vtium then logs why and refuses images: `EBADF` for files and shared memory, `EINVAL` for PNG and zlib. vtium starts the image helper through `/proc/self/fd`, so `/proc` must be mounted.\n\n\
           A build without image support accepts this key and starts no image helper.\n\n\
           [docs] The default is the path that the build of vtium sets.",
};

pub const SIXEL: Key = Key {
    name: "sixel",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(true),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Show sixel images.\n\n\
           When off, vtium does not offer or show sixel: its device attributes (DA1) leave out attribute 4, and it ignores sixel data. vtium offers sixel only while `image-storage-limit` is above 0 and every display of the console's display group can show images. A build without image support never offers it.",
};

pub const KITTY_GRAPHICS: Key = Key {
    name: "kitty-graphics",
    short: None,
    kind: Kind::Switch,
    default: Default::Switch(true),
    scope: Scope::Anywhere,
    levels: TOP,
    reload: Reload::InPlace,
    what: "Show images sent with the kitty graphics protocol.\n\n\
           When off, vtium neither offers nor shows them: it ignores graphics commands and does not answer queries. vtium offers it only while `image-storage-limit` is above 0 and every display of the console's display group can show images. A build without image support never offers it.",
};

pub const LOGIN_IMAGE: Key = Key {
    name: "login-image",
    short: None,
    kind: Kind::Path,
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::NextSession,
    what: "A PNG or JPEG picture shown at each login prompt.\n\n\
           [docs] `login-image-fit` chooses whether the picture is a background under the text, or a banner above or below the prompt. The picture is an ordinary picture on the screen. The picture scrolls away with the text, and a clear of the screen removes the picture. A program can cover or remove the picture, but a program can never read the picture.\n\n\
           [docs] To remove the picture each time you log in, add one line to your shell's startup file. See [Remove the login picture when you log in](configure.md#remove-the-login-picture-when-you-log-in).\n\n\
           [docs] vtium reads the file as root, and decodes the file in the image helper, as the account that runs before login. When vtium cannot read or decode the file, vtium logs one line and starts the login prompt without the picture. When unset, vtium shows no picture.\n\n\
           [docs] A display group shows the picture of the look that it names. A look that sets no picture takes the top level's picture. A build without image support accepts this key, logs one line, and shows no picture.",
};

pub const LOGIN_IMAGE_FIT: Key = Key {
    name: "login-image-fit",
    short: None,
    kind: Kind::Choice(&["contain", "cover", "stretch", "none", "banner"]),
    default: Default::Text("contain"),
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::NextSession,
    what: "`contain`, `cover`, `stretch`, `none` or `banner`.\n\n\
           [docs] `contain`, the default, scales the background to fit inside the display, and keeps its shape. The default background color shows in the bands left over. `cover` scales the background to cover the display, keeps its shape, and cuts off what passes the edges. `stretch` fills the display exactly. `none` shows the background at its own size. `login-image-scale` can then make the background smaller, and `login-image-position` places the background.\n\n\
           [docs] `banner` shows the picture like a message of the day. The banner sits at the top of the screen, with the login prompt below it. When `login-image-position` names the bottom, the banner sits at the bottom, with the prompt above it.\n\n\
           [docs] A background shows through every character cell whose background is the default color. Text, colored cells and every picture that a program sends cover the background.",
};

pub const LOGIN_IMAGE_ROWS: Key = Key {
    name: "login-image-rows",
    short: None,
    kind: Kind::Number {
        min: 1,
        max: 1000,
        unit: "rows",
        words: &[],
    },
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::NextSession,
    what: "The height of a banner in text rows.\n\n\
           [docs] vtium scales the banner to that height, and keeps its shape. When unset, the banner shows at its own size in pixels. A banner is never taller than the rows of the screen minus two, so the login prompt always has room. vtium ignores this key for a background.",
};

pub const LOGIN_IMAGE_POSITION: Key = Key {
    name: "login-image-position",
    short: None,
    kind: Kind::Choice(&[
        "top-left",
        "top",
        "top-right",
        "left",
        "center",
        "right",
        "bottom-left",
        "bottom",
        "bottom-right",
    ]),
    default: Default::Unset,
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::NextSession,
    what: "Where the picture sits: `top-left` to `bottom-right`.\n\n\
           [docs] vtium puts a background against the edges of the text grid that the value names. vtium centers the background along a side that the value leaves out. For example, `top` puts the picture against the top of the grid, in the center across the screen. When unset, vtium centers a background.\n\n\
           [docs] A banner sits at the top of the screen, or at the bottom with `bottom-left`, `bottom` or `bottom-right`. `-left` or `-right` in the value places the banner across the screen. Without either, the banner sits in the center. When unset, the banner sits at the top left. A banner in the center with an odd number of spare columns leaves the extra column on its right.\n\n\
           [docs] vtium starts the login prompt on the first row above a banner at the bottom. Text that reaches the banner prints over the banner, and line feeds then scroll the banner away.",
};

pub const LOGIN_IMAGE_SCALE: Key = Key {
    name: "login-image-scale",
    short: None,
    kind: Kind::Number {
        min: 1,
        max: 100,
        unit: "%",
        words: &[],
    },
    default: Default::Number(100),
    scope: Scope::Anywhere,
    levels: TOP_LOOK,
    reload: Reload::NextSession,
    what: "A background's size, in percent of its fit's size.\n\n\
           [docs] The value is a whole number with no `%` sign. At 30, a picture with `contain` fits inside 30% of the display's width and height. The default, 100, keeps the size that the fit gives, so no value makes a picture larger. vtium ignores this key for a banner, because `login-image-rows` sizes a banner.",
};

/// Every key, in the order the generated files list them. A static, so
/// each use reads the one table instead of a copy of it.
pub static KEYS: [Key; 150] = [
    CONFIGDIR,
    HELP,
    VERSION,
    DEBUG,
    VT,
    SWITCHVT,
    LOGIN,
    ONESHOT,
    DISPLAY_GROUP_CONSOLES_MAX,
    CONSOLES_MAX,
    OSD,
    OSD_TIMEOUT,
    FOCUS_MARK,
    KERNEL_MESSAGES,
    NOTICE_FOREGROUND,
    NOTICE_BACKGROUND,
    NOTICE_BORDER,
    OSD_FOREGROUND,
    OSD_BACKGROUND,
    OSD_BORDER,
    TERM,
    RESET_ENV,
    BACKSPACE_DELETE,
    SB_SIZE,
    SB_SIZE_CAP,
    SB_MEMORY,
    BELL,
    BLINK,
    BLINK_TEXT,
    BLINK_DECORATIONS,
    SYNC_TIMEOUT,
    DPMS_TIMEOUT,
    PROGRAM_BLANK,
    DISPLAY_WAIT,
    DISPLAY_BUFFERS,
    SCROLL_DRAW,
    SMOOTH_SCROLL,
    SMOOTH_SCROLL_CATCH_UP,
    SMOOTH_SCROLL_MIN_SPEED,
    SMOOTH_SCROLL_MAX_DELAY,
    PARTIAL_ROW,
    HWACCEL,
    USE_ORIGINAL_MODE,
    MODE,
    PALETTE,
    PALETTE_BLACK,
    PALETTE_RED,
    PALETTE_GREEN,
    PALETTE_YELLOW,
    PALETTE_BLUE,
    PALETTE_MAGENTA,
    PALETTE_CYAN,
    PALETTE_LIGHT_GREY,
    PALETTE_DARK_GREY,
    PALETTE_LIGHT_RED,
    PALETTE_LIGHT_GREEN,
    PALETTE_LIGHT_YELLOW,
    PALETTE_LIGHT_BLUE,
    PALETTE_LIGHT_MAGENTA,
    PALETTE_LIGHT_CYAN,
    PALETTE_WHITE,
    PALETTE_FOREGROUND,
    PALETTE_BACKGROUND,
    UNDERLINE_COLOR,
    STRIKE_COLOR,
    FORCE_DECORATION_COLORS,
    CLIPBOARD_WRITE,
    XKB_MODEL,
    XKB_LAYOUT,
    XKB_VARIANT,
    XKB_OPTIONS,
    XKB_KEYMAP,
    XKB_COMPOSE_FILE,
    XKB_REPEAT_DELAY,
    XKB_REPEAT_RATE,
    MOUSE,
    NATURAL_SCROLLING,
    SOFT_CURSOR,
    POINTER_CHAR,
    POINTER_THEME,
    POINTER_SIZE,
    POINTER_HIDE_TIMEOUT,
    POINTER_HIDE_WHILE_TYPING,
    KEY_PASTE,
    KEY_REBOOT,
    KEY_POWER_OFF,
    KEY_SUSPEND,
    KEY_SCROLL_UP,
    KEY_SCROLL_DOWN,
    KEY_PAGE_UP,
    KEY_PAGE_DOWN,
    KEY_PROMPT_UP,
    KEY_PROMPT_DOWN,
    KEY_LINK_HINTS,
    KEY_ZOOM_IN,
    KEY_ZOOM_OUT,
    KEY_ROTATE_CW,
    KEY_ROTATE_CCW,
    KEY_RESET,
    KEY_CONSOLE_NEXT,
    KEY_CONSOLE_PREVIOUS,
    KEY_CONSOLE_OPEN,
    KEY_CONSOLE_CLOSE,
    KEY_FOCUS_NEXT,
    KEY_FOCUS_PREVIOUS,
    FONT_ENGINE,
    FONT_NAME,
    FONT_FRITS,
    FONT_PATHS,
    FONT_HELPER,
    HELPER_SANDBOX,
    FONT_SIZE,
    FONT_HINTING,
    FONT_LINE_SPACING,
    FONT_LIGATURES,
    CELL,
    MIN_CELL,
    ALLOW_FONT_OPS,
    ALLOW_WINDOW_OPS,
    ALLOW_DISPLAY_OPS,
    ALLOW_MACRO_LIVE,
    GLYPH_SOURCE,
    GLYPH_SOURCE_BOX,
    GLYPH_SOURCE_BLOCK,
    GLYPH_SOURCE_BRAILLE,
    GLYPH_SOURCE_SEXTANTS,
    GLYPH_SOURCE_OCTANTS,
    GLYPH_SOURCE_LEGACY,
    MISSING,
    TEXT_DIRECTION,
    CLUSTER_WIDTH,
    GLYPH_CACHE,
    DISPLAY_DEPTH,
    DISPLAY_DPI,
    VTLOOK,
    LOOK_CLOCK,
    LOOK_MIN_FPS,
    RENDER_TIMER,
    IMAGE_STORAGE_LIMIT,
    SIXEL,
    KITTY_GRAPHICS,
    MAX_GRAPHIC_SIZE,
    NUM_COLOR_REGISTERS,
    PRIVATE_COLOR_REGISTERS,
    IMAGE_HELPER,
    LOGIN_IMAGE,
    LOGIN_IMAGE_FIT,
    LOGIN_IMAGE_ROWS,
    LOGIN_IMAGE_POSITION,
    LOGIN_IMAGE_SCALE,
];

/// A group of the example vtium.conf: a heading, then one description that
/// covers each of its keys, then the keys' lines together. A group is one
/// key, or keys that belong together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group {
    /// The heading, a few words.
    pub title: &'static str,
    pub keys: &'static [&'static Key],
}

/// A main section of the example vtium.conf and of `docs/config.md`: a
/// heading, a sentence saying what the section covers, then its groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    pub title: &'static str,
    /// What the section covers, one or two sentences.
    pub about: &'static str,
    pub groups: &'static [Group],
}

/// The sections, in the order a reader meets them: the settings people
/// change most come first, and those of vtium's own running last. Each key
/// is in one group of one section. The example leaves out the keys only
/// the command line takes, and a group or section left with none.
pub const SECTIONS: [Section; 11] = [
    Section {
        title: "Fonts and text",
        about: "The console's font and its size, who draws box-drawing and block characters, how blinking text looks, and which way text runs.",
        groups: &[
            Group {
                title: "Font",
                keys: &[
                    &FONT_NAME,
                    &FONT_FRITS,
                    &FONT_PATHS,
                    &FONT_ENGINE,
                    &FONT_LIGATURES,
                ],
            },
            Group {
                title: "Font size and spacing",
                keys: &[
                    &FONT_SIZE,
                    &CELL,
                    &MIN_CELL,
                    &FONT_HINTING,
                    &FONT_LINE_SPACING,
                ],
            },
            Group {
                title: "Box drawing and block characters",
                keys: &[
                    &GLYPH_SOURCE,
                    &GLYPH_SOURCE_BOX,
                    &GLYPH_SOURCE_BLOCK,
                    &GLYPH_SOURCE_BRAILLE,
                    &GLYPH_SOURCE_SEXTANTS,
                    &GLYPH_SOURCE_OCTANTS,
                    &GLYPH_SOURCE_LEGACY,
                ],
            },
            Group {
                title: "Missing characters",
                keys: &[&MISSING],
            },
            Group {
                title: "Blinking",
                keys: &[&BLINK, &BLINK_TEXT, &BLINK_DECORATIONS],
            },
            Group {
                title: "Font switching by programs",
                keys: &[&ALLOW_FONT_OPS],
            },
            Group {
                title: "Text area size set by programs",
                keys: &[&ALLOW_WINDOW_OPS],
            },
            Group {
                title: "The display handed to a graphical program",
                keys: &[&ALLOW_DISPLAY_OPS],
            },
            Group {
                title: "Right-to-left text",
                keys: &[&TEXT_DIRECTION],
            },
            Group {
                title: "Syllables with vowel signs and joined consonants",
                keys: &[&CLUSTER_WIDTH],
            },
        ],
    },
    Section {
        title: "Colors",
        about: "The sixteen basic colors, the default text and background colors, and the colors of underlines and strikethrough.",
        groups: &[
            Group {
                title: "Palette",
                keys: &[
                    &PALETTE,
                    &PALETTE_BLACK,
                    &PALETTE_RED,
                    &PALETTE_GREEN,
                    &PALETTE_YELLOW,
                    &PALETTE_BLUE,
                    &PALETTE_MAGENTA,
                    &PALETTE_CYAN,
                    &PALETTE_LIGHT_GREY,
                    &PALETTE_DARK_GREY,
                    &PALETTE_LIGHT_RED,
                    &PALETTE_LIGHT_GREEN,
                    &PALETTE_LIGHT_YELLOW,
                    &PALETTE_LIGHT_BLUE,
                    &PALETTE_LIGHT_MAGENTA,
                    &PALETTE_LIGHT_CYAN,
                    &PALETTE_WHITE,
                    &PALETTE_FOREGROUND,
                    &PALETTE_BACKGROUND,
                ],
            },
            Group {
                title: "Underline and strikethrough colors",
                keys: &[&UNDERLINE_COLOR, &STRIKE_COLOR, &FORCE_DECORATION_COLORS],
            },
        ],
    },
    Section {
        title: "Keyboard and mouse",
        about: "The keyboard layout and key repeat, the mouse and its pointer, and copy and paste.",
        groups: &[
            Group {
                title: "Keyboard",
                keys: &[
                    &XKB_MODEL,
                    &XKB_LAYOUT,
                    &XKB_VARIANT,
                    &XKB_OPTIONS,
                    &XKB_KEYMAP,
                    &XKB_COMPOSE_FILE,
                    &XKB_REPEAT_DELAY,
                    &XKB_REPEAT_RATE,
                ],
            },
            Group {
                title: "Mouse pointer",
                keys: &[
                    &MOUSE,
                    &NATURAL_SCROLLING,
                    &SOFT_CURSOR,
                    &POINTER_CHAR,
                    &POINTER_THEME,
                    &POINTER_SIZE,
                    &POINTER_HIDE_TIMEOUT,
                    &POINTER_HIDE_WHILE_TYPING,
                ],
            },
            Group {
                title: "Clipboard and paste",
                keys: &[&CLIPBOARD_WRITE, &KEY_PASTE],
            },
        ],
    },
    Section {
        title: "Key bindings",
        about: "The keys vtium acts on itself instead of sending them to the program. Each value lists key combinations, separated by commas, and an empty value hands the key to the program. The scroll keys and the prompt jumps are vtium's only on the main screen: on the alternate screen, where editors run, they reach the program. Ctrl+Alt+F1 to F12 always switch the VT.",
        groups: &[
            Group {
                title: "Scrolling and prompt jumps",
                keys: &[
                    &KEY_SCROLL_UP,
                    &KEY_SCROLL_DOWN,
                    &KEY_PAGE_UP,
                    &KEY_PAGE_DOWN,
                    &KEY_PROMPT_UP,
                    &KEY_PROMPT_DOWN,
                ],
            },
            Group {
                title: "Links",
                keys: &[&KEY_LINK_HINTS],
            },
            Group {
                title: "Zoom, rotation and reset",
                keys: &[
                    &KEY_ZOOM_IN,
                    &KEY_ZOOM_OUT,
                    &KEY_ROTATE_CW,
                    &KEY_ROTATE_CCW,
                    &KEY_RESET,
                ],
            },
            Group {
                title: "Consoles and heads",
                keys: &[
                    &KEY_CONSOLE_NEXT,
                    &KEY_CONSOLE_PREVIOUS,
                    &KEY_CONSOLE_OPEN,
                    &KEY_CONSOLE_CLOSE,
                    &KEY_FOCUS_NEXT,
                    &KEY_FOCUS_PREVIOUS,
                ],
            },
        ],
    },
    Section {
        title: "Session and terminal",
        about: "The command each console runs, the terminal type it sees, and how much of its output vtium keeps.",
        groups: &[
            Group {
                title: "The console's command",
                keys: &[&LOGIN, &ONESHOT],
            },
            Group {
                title: "The console's terminal type",
                keys: &[&TERM, &RESET_ENV, &BACKSPACE_DELETE],
            },
            Group {
                title: "Scrollback",
                keys: &[&SB_SIZE, &SB_SIZE_CAP, &SB_MEMORY],
            },
            Group {
                title: "Bell",
                keys: &[&BELL],
            },
            Group {
                title: "Synchronized updates",
                keys: &[&SYNC_TIMEOUT],
            },
        ],
    },
    Section {
        title: "Consoles and the VT",
        about: "How many consoles the heads can have, and the VT vtium runs on.",
        groups: &[
            Group {
                title: "Consoles",
                keys: &[&DISPLAY_GROUP_CONSOLES_MAX, &CONSOLES_MAX],
            },
            Group {
                title: "The VT",
                keys: &[&VT, &SWITCHVT],
            },
        ],
    },
    Section {
        title: "On-screen display and notices",
        about: "What vtium shows on top of the console, and in which colors. It shows which head and console you are looking at, a notice about a problem, and the kernel's warnings.",
        groups: &[
            Group {
                title: "On-screen display",
                keys: &[&OSD, &OSD_TIMEOUT, &FOCUS_MARK],
            },
            Group {
                title: "Kernel messages",
                keys: &[&KERNEL_MESSAGES],
            },
            Group {
                title: "Notice colors",
                keys: &[&NOTICE_FOREGROUND, &NOTICE_BACKGROUND, &NOTICE_BORDER],
            },
            Group {
                title: "On-screen display colors",
                keys: &[&OSD_FOREGROUND, &OSD_BACKGROUND, &OSD_BORDER],
            },
        ],
    },
    Section {
        title: "Displays",
        about: "Each display's resolution, colors and density, how long vtium waits for a display when it starts, and how it draws to them.",
        groups: &[
            Group {
                title: "Display resolution",
                keys: &[&USE_ORIGINAL_MODE, &MODE],
            },
            Group {
                title: "Display colors and density",
                keys: &[&DISPLAY_DEPTH, &DISPLAY_DPI],
            },
            Group {
                title: "Waiting for a display",
                keys: &[&DISPLAY_WAIT],
            },
            Group {
                title: "Display buffers",
                keys: &[&DISPLAY_BUFFERS],
            },
            Group {
                title: "Drawing a scroll",
                keys: &[
                    &SCROLL_DRAW,
                    &SMOOTH_SCROLL,
                    &SMOOTH_SCROLL_CATCH_UP,
                    &SMOOTH_SCROLL_MIN_SPEED,
                    &SMOOTH_SCROLL_MAX_DELAY,
                    &PARTIAL_ROW,
                ],
            },
            Group {
                title: "Drawing with the GPU",
                keys: &[&HWACCEL],
            },
            Group {
                title: "Frame filters",
                keys: &[&VTLOOK, &LOOK_CLOCK, &LOOK_MIN_FPS],
            },
            Group {
                title: "Frame timer",
                keys: &[&RENDER_TIMER],
            },
        ],
    },
    Section {
        title: "Power and blanking",
        about: "When the displays turn off, and the keys that reboot, power off or suspend the machine.",
        groups: &[
            Group {
                title: "Blanking the displays",
                keys: &[&DPMS_TIMEOUT, &PROGRAM_BLANK],
            },
            Group {
                title: "Power keys",
                keys: &[&KEY_REBOOT, &KEY_POWER_OFF, &KEY_SUSPEND],
            },
        ],
    },
    Section {
        title: "Images",
        about: "Sixel and kitty graphics, how much memory images use, which protocols vtium offers, and the helper that reads and decodes them.",
        groups: &[
            Group {
                title: "Image memory and protocols",
                keys: &[
                    &IMAGE_STORAGE_LIMIT,
                    &SIXEL,
                    &KITTY_GRAPHICS,
                    &MAX_GRAPHIC_SIZE,
                ],
            },
            Group {
                title: "Sixel colors",
                keys: &[&NUM_COLOR_REGISTERS, &PRIVATE_COLOR_REGISTERS],
            },
            Group {
                title: "Image helper",
                keys: &[&IMAGE_HELPER],
            },
            Group {
                title: "Login picture",
                keys: &[
                    &LOGIN_IMAGE,
                    &LOGIN_IMAGE_FIT,
                    &LOGIN_IMAGE_ROWS,
                    &LOGIN_IMAGE_POSITION,
                    &LOGIN_IMAGE_SCALE,
                ],
            },
        ],
    },
    Section {
        title: "Running vtium",
        about: "Where vtium finds its configuration, its log, the font helper that draws a font's characters, the helpers' sandbox, the character cache, and vtium-config's live macro runs.",
        groups: &[
            Group {
                title: "Command line",
                keys: &[&CONFIGDIR, &HELP, &VERSION],
            },
            Group {
                title: "Debug log",
                keys: &[&DEBUG],
            },
            Group {
                title: "Font helper",
                keys: &[&FONT_HELPER],
            },
            Group {
                title: "Helper sandbox",
                keys: &[&HELPER_SANDBOX],
            },
            Group {
                title: "Character cache",
                keys: &[&GLYPH_CACHE],
            },
            Group {
                title: "Live macro runs in vtium-config",
                keys: &[&ALLOW_MACRO_LIVE],
            },
        ],
    },
];

/// The keys vtium takes and does not act on yet, which the crate
/// README's "Not yet built" lists; `check::semantics` warns when one is
/// set.
pub const NOT_BUILT: [&Key; 1] = [&FONT_HINTING];

/// The names keys had before a rename, which vtium still reads as the new
/// names, and reports each line or option that uses one: four key
/// bindings, renamed to more accepted terms (ADR-1005 D10), and
/// `head-consoles-max`, the spelling of `display-group-consoles-max`
/// before the dictionary's term display group (ADR-1520 D8). The keys
/// that never shipped under a `grab-` name have none.
pub const RENAMED: [(&str, &Key); 5] = [
    ("grab-paste", &KEY_PASTE),
    ("grab-reboot", &KEY_REBOOT),
    ("grab-power-off", &KEY_POWER_OFF),
    ("grab-suspend", &KEY_SUSPEND),
    ("head-consoles-max", &DISPLAY_GROUP_CONSOLES_MAX),
];

/// The key the old name `old` names now, with that old name.
pub fn renamed(old: &str) -> Option<(&'static str, &'static Key)> {
    RENAMED
        .iter()
        .find(|(o, _)| *o == old)
        .map(|&(o, k)| (o, k))
}

/// The keys a section of `level` may set, in the table's order.
pub fn at(level: Level) -> impl Iterator<Item = &'static Key> {
    KEYS.iter().filter(move |k| k.levels.contains(level))
}

/// The key named `name`.
pub fn find(name: &str) -> Option<&'static Key> {
    KEYS.iter().find(|k| k.name == name)
}

/// The key with the one-letter option `short`.
pub fn find_short(short: char) -> Option<&'static Key> {
    KEYS.iter().find(|k| k.short == Some(short))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Each key's reload class is the one the record's table of classes
    // gives it, by name or by the family the record names, such as "the
    // pointer keys". The record names no key outside its lists, so a key
    // added to the table that no list covers fails here until the record
    // and this test give it a class. The keys the record leaves unnamed take
    // the class of the code that reads them: `font-frits` and `font-paths`
    // are read each time a font set is resolved and a font helper starts,
    // as the other font keys are; `image-helper` is opened once at start,
    // as `font-helper` is; the console caps shape the heads' consoles, as
    // a head's `consoles` does; `allow-macro-live` is read by vtium-config
    // on each live run, and `program-blank` and `clipboard-write` are the
    // terminal's permissions.
    //
    // References:
    // - ADR-1406 D3: the classes and their keys, its note of 2026-12-01,
    //   which moves `mouse` to the head rebuilt class, and its edit of
    //   2026-12-02, which moves `text-direction` and `cluster-width` to the
    //   next-session class.
    #[test]
    fn each_key_has_the_class_the_reload_record_gives_it() {
        let restart = [
            "configdir",
            "help",
            "version",
            "vt",
            "switchvt",
            "display-wait",
            "debug",
            "font-helper",
            "helper-sandbox",
            "image-helper",
        ];
        let head = [
            "display-group-consoles-max",
            "consoles-max",
            "mode",
            "use-original-mode",
            "hwaccel",
            "display-depth",
            "display-buffers",
            "render-timer",
            "scroll-draw",
            "smooth-scroll",
            "smooth-scroll-catch-up",
            "smooth-scroll-min-speed",
            "smooth-scroll-max-delay",
            "partial-row",
            "mouse",
        ];
        let next = [
            "login",
            "oneshot",
            "term",
            "reset-env",
            "backspace-delete",
            "text-direction",
            "cluster-width",
        ];
        let raised = ["sb-size", "sb-memory", "sb-size-cap"];
        let in_place = [
            "cell",
            "min-cell",
            "missing",
            "display-dpi",
            "glyph-cache",
            "underline-color",
            "strike-color",
            "force-decoration-colors",
            "vtlook",
            "look-clock",
            "look-min-fps",
            "soft-cursor",
            "focus-mark",
            "bell",
            "natural-scrolling",
            "dpms-timeout",
            "sync-timeout",
            "kernel-messages",
            "clipboard-write",
            "program-blank",
            "sixel",
            "kitty-graphics",
            "image-storage-limit",
            "max-graphic-size",
            "num-color-registers",
            "private-color-registers",
        ];
        // the families the record names by their keys' common start
        let in_place_families = [
            "font-",
            "glyph-source",
            "palette",
            "pointer-",
            "xkb-",
            "key-",
            "osd",
            "notice-",
            "blink",
            "allow-",
        ];
        let class = |name: &str| -> Option<Reload> {
            if restart.contains(&name) {
                Some(Reload::Restart)
            } else if head.contains(&name) {
                Some(Reload::HeadRebuilt)
            } else if next.contains(&name) || name.starts_with("login-image") {
                Some(Reload::NextSession)
            } else if raised.contains(&name) {
                Some(Reload::RaisedInPlace)
            } else if in_place.contains(&name)
                || in_place_families.iter().any(|f| name.starts_with(f))
            {
                Some(Reload::InPlace)
            } else {
                None
            }
        };
        for k in &KEYS {
            assert!(
                class(k.name).is_some(),
                "the key {} has no class in the reload record's lists",
                k.name
            );
            assert_eq!(Some(k.reload), class(k.name), "{}", k.name);
        }
        // only the command line sets these, so nothing can change them while
        // vtium runs
        for k in KEYS.iter().filter(|k| k.scope == Scope::CommandLine) {
            assert_eq!(k.reload, Reload::Restart, "{}", k.name);
        }
    }

    #[test]
    fn each_key_is_in_one_group_of_one_section() {
        let mut grouped: Vec<&str> = SECTIONS
            .iter()
            .flat_map(|s| s.groups.iter())
            .flat_map(|g| g.keys.iter().map(|k| k.name))
            .collect();
        let count = grouped.len();
        grouped.sort_unstable();
        grouped.dedup();
        assert_eq!(grouped.len(), count, "a key is in two groups");
        let mut all: Vec<&str> = KEYS.iter().map(|k| k.name).collect();
        all.sort_unstable();
        assert_eq!(grouped, all);
        for s in &SECTIONS {
            assert!(!s.groups.is_empty(), "{}", s.title);
            assert!(!s.about.is_empty(), "{}", s.title);
            for g in s.groups {
                assert!(!g.keys.is_empty(), "{}", g.title);
            }
        }
    }

    // The eighteen keys vtium takes for itself, apart from the VT keys and
    // the rescue key, are key bindings of vtium.conf's top level, each
    // with the combination vtium took before the keys were configurable as
    // its built-in default, so vtium with no vtium.conf takes the same
    // keys. The link hints key came later, with its default from its
    // record.
    //
    // References:
    // - ADR-1005 D10: vtium's own keys as key bindings with built-in
    //   defaults.
    // - ADR-1002, section 7: `key-link-hints` and its default.
    #[test]
    fn vtiums_own_keys_are_key_bindings_with_their_built_in_defaults() {
        let want = [
            ("key-scroll-up", "<Shift>Up"),
            ("key-scroll-down", "<Shift>Down"),
            ("key-page-up", "<Shift>Prior"),
            ("key-page-down", "<Shift>Next"),
            ("key-prompt-up", "<Ctrl><Shift>Up"),
            ("key-prompt-down", "<Ctrl><Shift>Down"),
            ("key-link-hints", "<Ctrl><Shift>O"),
            ("key-zoom-in", "<Ctrl>plus,<Ctrl>equal"),
            ("key-zoom-out", "<Ctrl>minus"),
            ("key-rotate-cw", "<Logo>plus,<Logo>equal"),
            ("key-rotate-ccw", "<Logo>minus"),
            ("key-reset", "<Ctrl><Shift>Delete"),
            ("key-console-next", "<Ctrl><Logo>Right"),
            ("key-console-previous", "<Ctrl><Logo>Left"),
            ("key-console-open", "<Ctrl><Logo>Return"),
            ("key-console-close", "<Ctrl><Logo>BackSpace"),
            ("key-focus-next", "<Ctrl><Logo>Up"),
            ("key-focus-previous", "<Ctrl><Logo>Down"),
        ];
        for (name, default) in want {
            let key = find(name).unwrap_or(&HELP);
            assert_eq!(key.name, name);
            assert_eq!(key.kind, Kind::KeyBinding, "{name}");
            assert_eq!(key.default, Default::Text(default), "{name}");
            assert_eq!(key.scope, Scope::Anywhere, "{name}");
            assert_eq!(key.levels, TOP, "{name}");
            assert_eq!(notes::of(key).map(|n| n.reader), Some("vtium"), "{name}");
        }
        // with key-paste and the power keys, every key binding there is
        let bindings = KEYS.iter().filter(|k| k.kind == Kind::KeyBinding).count();
        assert_eq!(bindings, want.len() + 4);
        // The VT keys and the rescue key have no key to bind or empty.
        for k in &KEYS {
            assert!(
                !k.name.contains("vt-") && !k.name.contains("rescue"),
                "{}",
                k.name
            );
        }
    }

    // ADR-1004 D5, D13: `text-direction` takes `ltr`, the default, `rtl`
    // and `auto`, at vtium.conf's top level and on the command line, and
    // says that a build without the bidi feature accepts it and does
    // nothing with it. After a reload a change reaches each console's next
    // session (ADR-1406 D3, its edit of 2026-12-02).
    #[test]
    fn text_direction_takes_ltr_rtl_or_auto_and_defaults_to_ltr() {
        let key = find("text-direction").unwrap_or(&HELP);
        assert_eq!(key.name, "text-direction");
        assert_eq!(key.kind, Kind::Choice(&["ltr", "rtl", "auto"]));
        assert_eq!(key.default, Default::Text("ltr"));
        assert_eq!(key.tree_default(), Default::Text("ltr"));
        assert_eq!(key.scope, Scope::Anywhere);
        assert_eq!(key.levels, Levels::TOP);
        assert_eq!(notes::of(key).map(|n| n.reader), Some("vtium-term"));
        assert_eq!(key.reload, Reload::NextSession);
        assert!(
            key.what
                .contains("A build without right-to-left support (the `bidi` feature) accepts this key and does nothing with it."),
            "{}",
            key.what
        );
    }

    // ADR-1006 D8: `cluster-width` takes `double`, the default, and
    // `single`, at vtium.conf's top level and on the command line, read by
    // vtium-term, its description giving கொ as the example, and a change
    // reaches each console's next session after a reload (ADR-1406 D3, its
    // edit of 2026-12-02).
    #[test]
    fn cluster_width_takes_double_or_single_and_defaults_to_double() {
        let key = find("cluster-width").unwrap_or(&HELP);
        assert_eq!(key.name, "cluster-width");
        assert_eq!(key.kind, Kind::Choice(&["double", "single"]));
        assert_eq!(key.default, Default::Text("double"));
        assert_eq!(key.tree_default(), Default::Text("double"));
        assert_eq!(key.scope, Scope::Anywhere);
        assert_eq!(key.levels, Levels::TOP);
        assert_eq!(notes::of(key).map(|n| n.reader), Some("vtium-term"));
        assert!(key.what.contains("கொ"), "{}", key.what);
        assert_eq!(key.reload, Reload::NextSession);
        let group = SECTIONS
            .iter()
            .find(|s| s.groups.iter().any(|g| g.keys.contains(&&CLUSTER_WIDTH)))
            .map(|s| s.title);
        assert_eq!(group, Some("Fonts and text"));
    }

    #[test]
    fn each_description_is_paragraphs_separated_by_one_blank_line() {
        for k in &KEYS {
            for p in k.paragraphs() {
                assert!(!p.is_empty(), "{}: an empty paragraph", k.name);
                assert!(!p.contains('\n'), "{}: a newline inside {p:?}", k.name);
                assert_eq!(p, p.trim(), "{}: blanks around {p:?}", k.name);
            }
        }
    }

    #[test]
    fn a_paragraph_marked_for_the_docs_is_left_out_of_the_example_only() {
        let mut marked = 0;
        for k in &KEYS {
            assert!(
                !k.what.starts_with(DOCS_ONLY),
                "{}: the first paragraph says what the key does and is never docs-only",
                k.name
            );
            let all: Vec<&str> = k.paragraphs().collect();
            let shown: Vec<&str> = k.example_paragraphs().collect();
            assert!(shown.len() <= all.len());
            marked += all.len() - shown.len();
            for p in &all {
                assert!(!p.starts_with(DOCS_ONLY), "{}: a doubled mark", k.name);
            }
        }
        assert!(marked > 0, "no key marks a paragraph for the docs");
    }

    #[test]
    fn a_description_on_one_line_joins_its_paragraphs_with_a_space() {
        assert_eq!(
            BELL.what_line(),
            "Ring the console's bell when a program sends BEL. A program can reset mode 1042 to silence its own bells. Mode 1042 starts set. When off, no bell rings."
        );
        assert_eq!(BELL.paragraphs().count(), 2);
        assert_eq!(MOUSE.what_line(), MOUSE.what);
    }

    // A look takes the font and display keys, its cell, the login
    // picture's keys, its palette, `smooth-scroll` and `partial-row`. A head
    // takes `login`, `scroll-draw` and `smooth-scroll`, every other key is
    // the top level's alone, and a key the command line alone sets has no
    // level. `cell` is the one key only a section sets.
    //
    // References:
    // - ADR-1401 D3: `scroll-draw` is a head key, since the buffer belongs
    //   to the display.
    // - ADR-1310 D7: `smooth-scroll` at the top level, in a look and in a
    //   head, and D12: `partial-row` at the top level and in a look.
    // - ADR-1403 D5: the three levels of a key.
    // - ADR-1200 D16: the font and display keys a look takes.
    // - ADR-1100 D17, "The keys": the login picture's keys are look keys.
    // - ADR-1205 D10: `palette` is a look key.
    #[test]
    fn each_key_names_the_levels_that_may_set_it() {
        let names = |level| at(level).map(|k| k.name).collect::<Vec<_>>();
        assert_eq!(
            names(Level::Look),
            [
                "smooth-scroll",
                "partial-row",
                "palette",
                "pointer-theme",
                "font-engine",
                "font-name",
                "font-size",
                "font-hinting",
                "font-line-spacing",
                "font-ligatures",
                "cell",
                "min-cell",
                "display-depth",
                "display-dpi",
                "login-image",
                "login-image-fit",
                "login-image-rows",
                "login-image-position",
                "login-image-scale",
            ]
        );
        assert_eq!(
            names(Level::Head),
            [
                "login",
                "scroll-draw",
                "smooth-scroll",
                "smooth-scroll-catch-up",
                "smooth-scroll-min-speed",
                "smooth-scroll-max-delay",
                "display-dpi",
                "look-clock",
                "look-min-fps"
            ]
        );
        for k in &KEYS {
            match k.scope {
                Scope::CommandLine => assert_eq!(k.levels, NONE, "{}", k.name),
                Scope::Anywhere => assert!(k.levels.contains(Level::Top), "{}", k.name),
                Scope::Section => {
                    assert!(!k.levels.contains(Level::Top), "{}", k.name);
                    assert_ne!(k.levels, NONE, "{}", k.name);
                }
            }
        }
        assert_eq!(CELL.scope, Scope::Section);
        assert_eq!(CELL.levels, LOOK);
        // the process's own keys stay at the top level (D5)
        for k in [
            &DISPLAY_BUFFERS,
            &CONSOLES_MAX,
            &HWACCEL,
            &SB_MEMORY,
            &FONT_FRITS,
        ] {
            assert_eq!(k.levels, TOP, "{}", k.name);
        }
    }

    // ADR-1200 D1, ADR-1403 D5: a look's cell takes a frit's `cell=`
    // syntax and bounds, 6 to 96 pixels a side with no leading zero.
    #[test]
    fn a_cell_is_read_as_a_frits_cell_line() {
        assert_eq!(parse_cell("8x16"), Some((8, 16)));
        assert_eq!(parse_cell("6x96"), Some((6, 96)));
        for bad in [
            "", "8", "8x", "x16", "5x16", "8x97", "08x16", "8x016", "+8x16", "8X16", "8x16x2",
            " 8x16", "8 x16", "-8x16",
        ] {
            assert_eq!(parse_cell(bad), None, "{bad:?}");
        }
    }

    // The section reader checks a section key's value by its kind, and
    // reads text, a command, a path, a choice, a number and a cell.
    #[test]
    fn every_section_key_is_of_a_kind_the_section_reader_checks() {
        for k in at(Level::Look).chain(at(Level::Head)) {
            assert!(
                matches!(
                    k.kind,
                    Kind::Text
                        | Kind::Command
                        | Kind::Path
                        | Kind::Choice(_)
                        | Kind::Name(_)
                        | Kind::Number { .. }
                        | Kind::Cell
                ),
                "{}",
                k.name
            );
        }
    }

    // ADR-1500 D8: a build turns `hwaccel` on or off by default with
    // VTIUM_HWACCEL, and leaves it off when it names neither.
    #[test]
    fn the_build_sets_hwaccels_default() {
        assert!(!build_hwaccel(None));
        assert!(build_hwaccel(Some("on")));
        assert!(!build_hwaccel(Some("off")));
        assert_eq!(
            HWACCEL.default,
            Default::Switch(build_hwaccel(option_env!("VTIUM_HWACCEL")))
        );
    }

    // ADR-1500 D8: the generated docs show the source tree's defaults,
    // whatever the build names, and every other key's default is its own.
    #[test]
    fn the_tree_default_is_the_build_settings_unset() {
        assert_eq!(HWACCEL.tree_default(), Default::Switch(false));
        assert_eq!(DISPLAY_BUFFERS.tree_default(), Default::Unset);
        for k in KEYS
            .iter()
            .filter(|k| ![HWACCEL.name, DISPLAY_BUFFERS.name].contains(&k.name))
        {
            assert_eq!(k.tree_default(), k.default, "{}", k.name);
        }
    }

    // ADR-1500 D8: a value other than `on` or `off` fails the build, which
    // evaluates the same function where it compiles the table.
    #[test]
    fn the_build_refuses_any_other_hwaccel() {
        for value in ["", "On", "yes", "1", " on"] {
            let refused = std::panic::catch_unwind(|| build_hwaccel(Some(value)));
            assert!(refused.is_err(), "{value:?}");
        }
    }

    // ADR-1500 D8: a build sets `display-buffers`' default to 1, 2 or 3
    // with VTIUM_DISPLAY_BUFFERS, and when it names none the key stays
    // unset, so the console's own rule by its features decides.
    #[test]
    fn the_build_sets_display_buffers_default() {
        assert_eq!(build_display_buffers(None), None);
        assert_eq!(buffers_default(None), Default::Unset);
        for (text, n) in [("1", 1), ("2", 2), ("3", 3)] {
            assert_eq!(build_display_buffers(Some(text)), Some(n));
            assert_eq!(buffers_default(Some(n)), Default::Text(text));
        }
        assert_eq!(
            DISPLAY_BUFFERS_BUILD,
            build_display_buffers(option_env!("VTIUM_DISPLAY_BUFFERS"))
        );
        assert_eq!(
            DISPLAY_BUFFERS.default,
            buffers_default(DISPLAY_BUFFERS_BUILD)
        );
        for value in ["", "0", "4", "two", "3 "] {
            let refused = std::panic::catch_unwind(|| build_display_buffers(Some(value)));
            assert!(refused.is_err(), "{value:?}");
        }
    }

    // `palette` lists the palettes that need no file, vtium-term's and
    // `custom`, and takes a palette file's name besides, at the top level
    // and in a look.
    // covers: color.palette.named
    #[test]
    fn palette_names_a_built_in_palette_or_a_file() {
        let words = match PALETTE.kind {
            Kind::Name(words) => words,
            _ => &[],
        };
        let mut words = words.to_vec();
        words.sort_unstable();
        let mut want: Vec<&str> = vtium_term::PALETTE_NAMES.to_vec();
        want.push("custom");
        want.sort_unstable();
        assert_eq!(words, want);
        assert!(name(&words, "legacy"));
        assert!(name(&words, "catppuccin-mocha"));
        for refused in ["", "../x", "a b", "/etc/passwd", &"x".repeat(65)] {
            assert!(!name(&words, refused), "{refused:?}");
        }
        assert_eq!(PALETTE.levels, Levels::TOP_LOOK);
    }

    // The reason vtium gives for a refused name value names each word the
    // key takes, so the screen says what the value can be.
    #[test]
    fn the_name_refusal_names_each_word_of_a_name_key() {
        let said: Vec<&str> = NOT_A_NAME.split([' ', '(', ')', ',']).collect();
        for key in KEYS.iter() {
            if let Kind::Name(words) = key.kind {
                assert_eq!(key.name, PALETTE.name, "a second key of the name kind");
                for word in words {
                    assert!(said.contains(word), "{word}");
                }
            }
        }
    }
}
