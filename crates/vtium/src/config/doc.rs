//! `docs/config.md` and `install/vtium.conf.example`, generated from the
//! key table.

use std::fmt::Write as _;

use super::keys::{
    Default, FRIT_CELL_MAX, FRIT_CELL_MIN, KEYS, Key, Kind, OSD_BORDER, OVERLAY_COLORS, Reload,
    SB_MEMORY, SCHEMES, SECTIONS, Scope, Section, TEXT_MAX, notes,
};
use super::{FILE_MAX, LINE_MAX};

const SOURCE: &str = "crates/vtium-settings/src/keys.rs";
const BLESS: &str = "VTIUM_BLESS=1 cargo test -p vtium generated_files";

fn kind(k: &Key) -> String {
    match k.kind {
        Kind::Switch => "switch".to_owned(),
        Kind::Number { unit, words, .. } => format!("number ({unit}){}", or(words)),
        Kind::Text => "text".to_owned(),
        Kind::Path => "path".to_owned(),
        Kind::Paths => "paths, separated by `:`".to_owned(),
        Kind::Choice(c) => format!("one of `{}`", c.join("`, `")),
        Kind::Name(c) => format!("name: `{}`, or a file's name", c.join("`, `")),
        Kind::Command => "command".to_owned(),
        Kind::Rgb => "color, `r,g,b`".to_owned(),
        Kind::Mode => "resolution, one per line".to_owned(),
        Kind::KeyBinding => "key combinations, `<Mod>...key`, separated by commas".to_owned(),
        Kind::DecoColor => "color: `fg`, a palette number or `#rrggbb`".to_owned(),
        Kind::Char => "character".to_owned(),
        Kind::Size { .. } => "size, `WxH`".to_owned(),
        Kind::Cell => "character cell, `WIDTHxHEIGHT` in pixels".to_owned(),
    }
}

/// A number key's words, as the tables give them after the number:
/// ", or `auto`" for one, ", `refresh`, or `off`" for more.
fn or(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => format!(", or `{one}`"),
        [rest @ .., last] => format!(", `{}`, or `{last}`", rest.join("`, `")),
    }
}

fn bound(k: &Key) -> String {
    match k.kind {
        Kind::Switch => "on or off".to_owned(),
        Kind::Number {
            min, max, words, ..
        } => format!("{min} to {max}, clamped{}", or(words)),
        Kind::Text => format!("{TEXT_MAX} bytes, no control character"),
        Kind::Path => format!("absolute, {TEXT_MAX} bytes, no control character"),
        Kind::Paths => format!("each absolute, {TEXT_MAX} bytes in all, no control character"),
        Kind::Choice(_) => "the choices".to_owned(),
        Kind::Name(_) => "a listed name, or 1 to 64 of `A-Z a-z 0-9 . _ + -`".to_owned(),
        Kind::Command => format!("{TEXT_MAX} bytes in a file"),
        Kind::Rgb => "each 0 to 255".to_owned(),
        Kind::Mode => "names of 63 bytes, each side 1 to 65535".to_owned(),
        Kind::KeyBinding => format!(
            "{TEXT_MAX} bytes; modifiers Shift, Lock, Control, Alt, Logo; keys as xkb names them"
        ),
        Kind::DecoColor => "a palette number from 0 to 255, or six hex digits".to_owned(),
        Kind::Char => "one character, no control character or space".to_owned(),
        Kind::Size { max } => format!("each side 1 to {max}"),
        Kind::Cell => format!("each side {FRIT_CELL_MIN} to {FRIT_CELL_MAX}, no leading zero"),
    }
}

/// When a reload applies a change to `k`, in a few words: the Reload
/// column of `docs/config.md`, and in the example the parentheses after a
/// group's heading or a key's name. [`Reload::sentence`] says it in full.
fn reload(k: &Key) -> &'static str {
    match k.reload {
        Reload::InPlace => "at once",
        Reload::RaisedInPlace => "raised: at once; lowered: next session",
        Reload::NextSession => "next session",
        Reload::HeadRebuilt => "head restarts",
        Reload::Restart => "vtium restarts",
    }
}

fn default(k: &Key) -> String {
    if k.name == SB_MEMORY.name {
        return sb_memory_defaults();
    }
    match k.tree_default() {
        Default::Switch(true) => "on".to_owned(),
        Default::Switch(false) => "off".to_owned(),
        Default::Number(n) => n.to_string(),
        Default::Text(t) => format!("`{t}`"),
        Default::Command(c) => format!("`{}`", c.join(" ")),
        Default::Rgb([r, g, b]) => format!("`{r},{g},{b}`"),
        Default::Unset => "unset".to_owned(),
    }
}

/// `sb-memory`'s default in each build, which differ because a build with
/// images prices kitty placeholder cells into a screen row (ADR-1001,
/// "Placeholder cells"). Both are written, so the documents are the same
/// whichever build generates them.
fn sb_memory_defaults() -> String {
    format!(
        "{} without image support, {} with it",
        vtium_term::SB_MEMORY_DEFAULT_MINSPEC,
        vtium_term::SB_MEMORY_DEFAULT_IMAGES
    )
}

fn option(k: &Key) -> String {
    let long = match (k.kind, k.scope) {
        (_, Scope::Section) => return "none".to_owned(),
        (Kind::Switch, Scope::CommandLine) => format!("`--{}`", k.name),
        (Kind::Switch, _) => format!("`--{0}`, `--no-{0}`", k.name),
        (Kind::Command, _) => format!("`--{} -- COMMAND...`", k.name),
        _ => format!("`--{}=VALUE`", k.name),
    };
    match k.short {
        Some(c) => format!("{long}, `-{c}`"),
        None => long,
    }
}

/// `docs/config.md`.
pub(super) fn markdown() -> String {
    // Each old name of a key, with the key it names now: the key bindings
    // and the console cap of a display group.
    //
    // References:
    // - ADR-1005 D10: the key bindings' new names, and vtium reading the old ones.
    // - ADR-1520 D8: `head-consoles-max`, now `display-group-consoles-max`, read for one release.
    let renamed = {
        let names: Vec<String> = vtium_settings::keys::RENAMED
            .iter()
            .map(|(old, key)| format!("`{old}` is `{}`", key.name))
            .collect();
        match names.split_last() {
            Some((last, rest)) => format!("{}, and {last}", rest.join(", ")),
            None => String::new(),
        }
    };
    let mut out = format!(
        "# Configuration\n\
         \n\
         <!-- Generated from {SOURCE}; do not edit. `{BLESS}` rewrites it. -->\n\
         \n\
         vtium reads one file, `vtium.conf`, in the configuration directory. The directory is `/etc/vtium` by default, and `--configdir` names another one. vtium then reads its command line, which wins over the file.\n\
         \n\
         vtium never reads `/etc/kmscon`, or a seat file such as `seat0.seat.conf`. To use a `kmscon.conf` from kmscon, you copy it to `/etc/vtium/vtium.conf` by hand. vtium reads the keys that `kmscon` takes, in the ways that the vtium crate's README sets out in \"Reading the configuration\". With no file, vtium runs its defaults and its compiled-in heads and rules.\n\
         \n\
         vtium reads the file when it starts, and again each time it reloads, on SIGHUP or `vtium reload`. The Reload column says when a reload applies a change to each key, as ADR-1406 decides:\n\
         \n\
         - **at once**: on every console, while the sessions keep running,\n\
         - **raised: at once; lowered: next session**: a raised scrollback limit applies at once, and a lowered one at each console's next session, so that a reload never drops lines from a screen,\n\
         - **next session**: each console takes the change when its next session starts, and the running sessions keep the old value,\n\
         - **head restarts**: the reload starts the head again in place, and its consoles keep their sessions, screens and scrollback, and\n\
         - **vtium restarts**: only a restart of vtium applies the change.\n\
         \n\
         The four font keys at the top level, `font-name`, `font-size`, `font-engine` and `font-line-spacing`, are also read again at the end of each session.\n\
         \n\
         The file has two parts. Every line above the first section heading is the top level. The top level holds vtium's own keys, the defaults that every head inherits, and the two keys of the sections, `version` and `policy`. The sections start at the first section heading:\n\
         \n\
         - a `[look NAME]` section for each look, which names a frit (a font set file) and its size,\n\
         - a `[display-group NAME]` section for each display group, and\n\
         - one `[rules]` list, which sends each display and each input device to a display group.\n\
         \n\
         A file with a section needs `version = 1`. A display group's section wins over its look's section, and a look's section wins over the top level. This holds for the keys that the table below says each one may set. The page [The sections of vtium.conf](head-file.md) describes each section and its keys.\n\
         \n\
         vtium reads vtium.conf only when root owns it. For a vtium that runs as another user, that user may own it instead. Neither the file's group nor other users may be able to write to the file, or to a directory above it. vtium reads none of a file that fails this check, and runs its compiled-in configuration instead. It says which path fails, and gives the command that fixes it, `chown root:root PATH` or `chmod go-w PATH`.\n\
         \n\
         `vtium check-config [--no-devices] [--with-frit FILE]... [--without-frit NAME]... [--with-palette FILE]... [--without-palette NAME]... [--with-active PATH]... [FILE]` checks vtium.conf. Given FILE, it checks that file in place of vtium.conf, so that you can check a file before it is installed. It checks both parts of the file in one run. It reads them the way vtium does at start, through the same parser and evaluator. It applies nothing.\n\
         \n\
         `vtium check-config` exits 1 in three cases, and names each problem with its line:\n\
         \n\
         - any warning about the top-level keys,\n\
         - any error or warning about the sections, and\n\
         - a file whose flow wires no complete route.\n\
         \n\
         It exits 6 instead when its only warnings are about missing fonts. A font is missing when a font set that vtium.conf names needs it and it is not installed. It is missing too when the installed font lacks a character that the font set checks for. vtium draws the font set without that font, so vtium-config installs such a file anyway. A script that accepts only 0 still sees a failure.\n\
         \n\
         A complete route is a connected display that its first matching rule sends to a head, together with a connected keyboard that reaches that head. When no display or no keyboard is connected, or with `--no-devices`, `vtium check-config` judges the rules alone, and says so.\n\
         \n\
         `--with-frit FILE` counts the font set file FILE, named `NAME.vtfrit`, as the installed font set NAME. `--without-frit NAME` counts the font set NAME as not installed. vtium-config passes one of them for each font set that a draft adds, replaces or removes, so that the check judges the draft with the font sets it brings. A look that names a font set the draft adds then gets no warning, and a look that names a font set the draft removes gets one.\n\
         \n\
         `--with-palette FILE` counts the color scheme file FILE, named `NAME.palette`, as the active color scheme NAME in `/etc/vtium/palettes`. `--without-palette NAME` counts the color scheme NAME as removed from there. vtium-config passes them for each color scheme that a draft adds, replaces or removes. A look that names a color scheme the draft adds then gets no warning.\n\
         \n\
         `--with-active PATH` counts the resource at PATH as active, as if the batch file listed it. vtium-config passes one for each font, color scheme, effect or pointer theme that a draft activates. A look whose shader the draft activates is then checked as it will draw after the install.\n\
         \n\
         `vtium check-config` also prints notes on standard output. A note does not count toward the exit status. One note gives the density at which vtium converts font points to pixels. For the sections, it notes each of these:\n\
         \n\
         - each rule that sends input to a head by `id` or `name` alone, where no udev daemon runs,\n\
         - each rule that uses a key that reads udev's database,\n\
         - each rule that uses `connector-path:`, because it opens no graphics card to read a connector's `PATH`, so it cannot check the rule against the connected displays,\n\
         - a head that no rule names,\n\
         - a file in which every head is isolated, and\n\
         - each head whose `vt` names only VTs on which vtium is not enabled, at boot or through logind's autovt service, with the command that enables vtium on one of them.\n\
         \n\
         It also prints what the rule checker finds of each font set that `font-name` or a look names. A finding says what will draw badly on this machine, and why. It is a warning or a note, and neither counts toward the exit status, because vtium draws the font set anyway. The rule checker finds:\n\
         \n\
         - a font set whose fonts do not fit the character cell it states,\n\
         - a font set that only the font helper can draw, when the font helper cannot start,\n\
         - the color emoji of a font set that no black and white glyph can stand in for, when `display-depth` makes every display black and white or gray, and\n\
         - a `font-size` that the fonts of a font set cannot supply, converted to pixels at `display-dpi`, or at 96 DPI.\n\
         \n\
         A look's own `display-depth`, `display-dpi` and `font-size` win over the top level's. vtium logs the same findings once for each display it draws on, where it also notes a character cell that leaves the display fewer than 80 columns and 25 rows.\n\
         \n\
         It also notes what it finds among the connected devices:\n\
         \n\
         - each rule that matches none of them,\n\
         - each device that no rule places, with what the policy gives it,\n\
         - that no head that can be the active head has a display,\n\
         - under a closed policy, that no keyboard reaches any head,\n\
         - a head that claims pointers while every keyboard is claimed elsewhere,\n\
         - that every keyboard is ignored, and\n\
         - a head whose only keyboard is one device.\n\
         \n\
         Given FILE, it notes each key whose value FILE changes from the installed vtium.conf, with when a reload applies the change.\n\
         \n\
         `vtium check-config` reads the devices from sysfs and from udev's database, `/run/udev/data`. It reads which VTs have vtium enabled from systemd's unit links under `/etc/systemd`. It opens nothing under `/dev`. With `--no-devices`, or on a machine not started with systemd, it says that it did not check the heads' VTs. It checks a FILE that root does not own, or that others can write, all the same, and adds a note, because installing the file makes it root's.\n\
         \n\
         A top-level line holds one key. It is `key=value`, or for a switch, `key` to turn it on and `no-key` to turn it off. A section's line is `key = value`. `#` starts a comment at the start of a line, or after a blank, which is a space or a tab. A `#` inside a word is part of the value, and so is a `#` that opens a `#rrggbb` value. `\\#` after a blank is a literal `#`. vtium drops the spaces and tabs around the key and the value. On the command line, a key is `--key=VALUE` or `--key VALUE`, and a switch is `--key` or `--no-key`.\n\
         \n\
         vtium reports two kinds of problem in the top level, once at start. The first is a top-level key that it does not know. vtium reports such a key once, however often it appears. The second is a value that vtium cannot use. vtium clamps a number that is out of bounds. It ignores a value that it cannot read, and keeps the value that the sources before it gave.\n\
         \n\
         An error in a section never drops a top-level key. vtium drops the section or the rule that holds the error. When the error leaves the structure of the sections untrustworthy, vtium drops every section, as [Invalid files](head-file.md#invalid-files) describes. vtium reads at most {FILE_MAX} bytes of the file, and {LINE_MAX} bytes of a line.\n\
         \n\
         Some keys had other names before: {renamed}. The maintainer renamed the key bindings to more accepted terms, and renamed the keys that said head when the heads of vtium.conf became display groups. vtium still reads each old name as its new one. It reports each line that uses an old name, so that you can rename it. Where a source sets both names, the new one wins.\n\
         \n\
         `install/vtium.conf.example` in `crates/vtium` lists the same keys at their defaults, under the same sections. After the keys, it lists the compiled-in looks, heads and rules. The Source column names the GitHub issue, the specification or the released program that each key comes from.\n"
    );
    for section in &SECTIONS {
        let _ = write!(
            out,
            "\n## {}\n\n{}\n\n\
             | Key | Option | Type | Default | Bound | Read by | Set in | Reload | What | Source |\n\
             |---|---|---|---|---|---|---|---|---|---|\n",
            section.title, section.about
        );
        for k in section.groups.iter().flat_map(|g| g.keys) {
            row(&mut out, k);
        }
    }
    out.push_str(
        "\n## Other color schemes for the notices and the on-screen display\n\n\
         `install/vtium.conf.example` carries these schemes for the six color keys, commented out, for color blindness and personal preference. vtium draws whatever colors are set and checks no contrast between a text and its box.\n\n\
         | Scheme | What it is |",
    );
    for key in OVERLAY_COLORS.iter().flatten() {
        let _ = write!(out, " `{}` |", key.name);
    }
    out.push_str("\n|---|---|");
    out.push_str(&"---|".repeat(OVERLAY_COLORS.iter().flatten().count()));
    out.push('\n');
    for scheme in &SCHEMES {
        let _ = write!(out, "| `{}` | {} |", scheme.name, scheme.what);
        for [r, g, b] in scheme.notice.iter().chain(&scheme.osd) {
            let _ = write!(out, " `{r},{g},{b}` |");
        }
        out.push('\n');
    }
    out
}

/// `k`'s row of a section's table in `docs/config.md`.
fn row(out: &mut String, k: &Key) {
    use vtium_settings::keys::Level;
    let set_in: Vec<&str> = [
        (Level::Top, "top level"),
        (Level::Look, "`[look NAME]`"),
        (Level::Head, "`[display-group NAME]`"),
    ]
    .into_iter()
    .filter(|(level, _)| k.levels.contains(*level))
    .map(|(_, place)| place)
    .chain((k.scope != Scope::Section).then_some("command line"))
    .collect();
    let set_in = set_in.join(", ");
    // vtium-settings holds a note for every key, so a key without one is a
    // fault in the key table, and the generated docs must not show it with
    // empty cells.
    #[expect(clippy::panic, reason = "only the docs' tests generate docs/config.md")]
    let note = notes::of(k)
        .unwrap_or_else(|| panic!("the key {} has no note in keys::notes::NOTES", k.name));
    let _ = writeln!(
        out,
        "| `{}` | {} | {} | {} | {} | {} | {set_in} | {} | {} | {} |",
        k.name,
        option(k),
        kind(k),
        default(k),
        bound(k),
        note.reader,
        reload(k),
        k.what_line(),
        note.cite
    );
}

/// The widest line of the example, in columns.
const WIDTH: usize = 78;

/// `text` wrapped into lines of at most [`WIDTH`] columns, each starting
/// with `mark` and a space. A code span, such as `` `osd = full` ``, is
/// one word, and a word wider than a line has a line of its own.
fn wrap(mark: &str, text: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut open = false;
    for piece in text.split(' ').filter(|w| !w.is_empty()) {
        match words.last_mut() {
            Some(last) if open => {
                last.push(' ');
                last.push_str(piece);
            }
            _ => words.push(piece.to_owned()),
        }
        if piece.matches('`').count() % 2 == 1 {
            open = !open;
        }
    }
    let mut lines = Vec::new();
    let mut line = mark.to_owned();
    for word in &words {
        let wide = line
            .chars()
            .count()
            .saturating_add(1)
            .saturating_add(word.chars().count());
        if wide > WIDTH && line != mark {
            lines.push(std::mem::replace(&mut line, mark.to_owned()));
        }
        line.push(' ');
        line.push_str(word);
    }
    lines.push(line);
    lines
}

/// Paragraphs as comment lines: each wrapped by [`wrap`], with a line of
/// `mark` alone between two paragraphs.
fn paragraphs<'a>(mark: &str, texts: impl IntoIterator<Item = &'a str>) -> String {
    let mut out = String::new();
    for (i, text) in texts.into_iter().enumerate() {
        if i > 0 {
            out.push_str(mark);
            out.push('\n');
        }
        for line in wrap(mark, text) {
            out.push_str(&line);
            out.push('\n');
        }
    }
    out
}

/// A heading line: `# RR TITLE `, then the rule character `R` to
/// [`WIDTH`].
fn rule(rule: char, title: &str) -> String {
    let mut line = format!("# {rule}{rule} {title} ");
    while line.chars().count() < WIDTH {
        line.push(rule);
    }
    line
}

/// A group's heading: `# -- TITLE ---`.
fn heading(title: &str) -> String {
    rule('-', title)
}

/// A section's heading, `# == TITLE ===`, then what the section covers.
fn section_heading(title: &str, about: &str) -> String {
    format!("{}\n#\n{}", rule('=', title), paragraphs("#", [about]))
}

/// A group's heading in the example, `# -- TITLE (WHEN) ---`, where WHEN
/// is [`reload`]'s words for the class that more than half of its keys
/// share. A group with no such class has none, and its [`description`]
/// gives the class of each key that does not take the heading's.
fn group_heading(title: &str, keys: &[&Key]) -> String {
    match shared_class(keys) {
        Some(when) => heading(&format!("{title} ({when})")),
        None => heading(title),
    }
}

/// [`reload`]'s words for the class that more than half of `keys` share,
/// or `None` when no class does.
fn shared_class(keys: &[&Key]) -> Option<&'static str> {
    keys.iter().map(|k| reload(k)).find(|when| {
        let sharing = keys.iter().filter(|k| reload(k) == *when).count();
        sharing.saturating_mul(2) > keys.len()
    })
}

/// A group's description. A group of one key has the key's own
/// paragraphs. In a group of several, each key's first paragraph starts
/// with its name, followed in parentheses by when a reload applies a
/// change to it where the group's heading does not say that, a line of `##`
/// alone separates one key's paragraphs, and
/// a line of `#` alone separates two keys, so a paragraph reads as part of
/// the key above it. Two keys whose descriptions each fit on one line
/// stand on adjacent lines, as a list does.
fn description(keys: &[&Key]) -> String {
    let [only] = keys else {
        let shared = shared_class(keys);
        let mut out = String::new();
        let mut short_before = false;
        for (i, k) in keys.iter().enumerate() {
            let texts: Vec<String> = k
                .example_paragraphs()
                .enumerate()
                .map(|(n, p)| {
                    if n == 0 && shared != Some(reload(k)) {
                        format!("{} ({}): {p}", k.name, reload(k))
                    } else if n == 0 {
                        format!("{}: {p}", k.name)
                    } else {
                        p.to_owned()
                    }
                })
                .collect();
            let text = paragraphs("##", texts.iter().map(String::as_str));
            let short = text.lines().count() == 1;
            if i > 0 && !(short && short_before) {
                out.push_str("#\n");
            }
            out.push_str(&text);
            short_before = short;
        }
        return out;
    };
    paragraphs("##", only.example_paragraphs())
}

/// The line that shows `k` at its default, commented out: `#key=value`, or
/// a switch's `#key` or `#no-key`.
fn key_line(k: &Key) -> String {
    let line = match (k.kind, k.tree_default()) {
        _ if k.name == SB_MEMORY.name => format!(
            "{}={}\n# (in a build with images: {}={})",
            k.name,
            vtium_term::SB_MEMORY_DEFAULT_MINSPEC,
            k.name,
            vtium_term::SB_MEMORY_DEFAULT_IMAGES
        ),
        (Kind::Switch, Default::Switch(true)) => k.name.to_owned(),
        (Kind::Switch, _) => format!("no-{}", k.name),
        (_, Default::Number(n)) => format!("{}={n}", k.name),
        (_, Default::Text(t)) => format!("{}={t}", k.name),
        (_, Default::Command(c)) => format!("{}={}", k.name, c.join(" ")),
        (_, Default::Rgb([r, g, b])) => format!("{}={r},{g},{b}", k.name),
        _ => format!("{}=", k.name),
    };
    format!("#{line}\n")
}

/// The example's schemes for the six color keys, each line commented out.
fn schemes() -> String {
    let mut out = format!(
        "\n{}\n\n{}",
        heading("Other color schemes"),
        paragraphs(
            "##",
            [
                "Alternatives for the six colors above. To use one, remove the # at the start of its six lines. vtium uses whatever colors you set; it does not check that text stands out against its box."
            ]
        )
    );
    for scheme in &SCHEMES {
        let what = format!("{}: {}", scheme.name, scheme.what);
        out.push('\n');
        out.push_str(&paragraphs("##", [what.as_str()]));
        out.push('\n');
        let values = scheme.notice.iter().chain(&scheme.osd);
        for (key, [r, g, b]) in OVERLAY_COLORS.iter().flatten().zip(values) {
            let _ = writeln!(out, "#{}={r},{g},{b}", key.name);
        }
    }
    out
}

/// A group's title and the keys of it a file may set.
type FileGroup = (&'static str, Vec<&'static Key>);

/// `section`'s groups as a file sees them: each with the keys of it a file
/// may set, and no group left with none.
fn in_files(section: &Section) -> Vec<FileGroup> {
    section
        .groups
        .iter()
        .map(|g| {
            let keys = g
                .keys
                .iter()
                .copied()
                .filter(|k| k.scope == Scope::Anywhere);
            (g.title, keys.collect())
        })
        .filter(|(_, keys): &FileGroup| !keys.is_empty())
        .collect()
}

/// `install/vtium.conf.example`: a header, then each section under its
/// heading, and in it each group under its heading, with its description
/// and then its keys at their defaults. Keys only the command line takes
/// are left out.
pub(super) fn example() -> String {
    let mut out = paragraphs(
        "#",
        [
            format!("An example of vtium's configuration file. Copy it to /etc/vtium/vtium.conf and edit it. It is generated from {SOURCE}.").as_str(),
            "The settings come first, one per line: key=value. For an on/off setting, write its key to turn it on and no-key to turn it off. Each setting is shown commented out, at its default. An option on vtium's command line overrides these lines, and a [look] or [display-group] section below overrides both.",
            "A comment may leave out details that docs/config.md gives for each setting.",
            "A heading, or a setting's name, says in parentheses when a reload applies a change.",
        ],
    );
    for section in &SECTIONS {
        let groups = in_files(section);
        if groups.is_empty() {
            continue;
        }
        let _ = write!(out, "\n{}", section_heading(section.title, section.about));
        for (title, keys) in groups {
            let _ = write!(
                out,
                "\n{}\n\n{}\n",
                group_heading(title, &keys),
                description(&keys)
            );
            for k in &keys {
                out.push_str(&key_line(k));
            }
            if keys.iter().any(|k| k.name == OSD_BORDER.name) {
                out.push_str(&schemes());
            }
        }
    }
    // the sections, the template's text, from which the compiled-in flow
    // is parsed too (ADR-1403 D3)
    let _ = write!(
        out,
        "\n{}\n{}",
        section_heading(SECTIONS_TITLE, SECTIONS_ABOUT),
        vtium_settings::TEMPLATE
    );
    out
}

/// The heading of the example's sections, below the keys.
const SECTIONS_TITLE: &str = "Looks, display groups and rules";

/// What the example's sections are.
const SECTIONS_ABOUT: &str = "The sections after the settings. A look is a font and its size; a display group is a screen with its own consoles; the rules send each display and each input device to a display group. These are the sections vtium uses, as shipped, when vtium.conf has none.";

/// The most bytes the generated example may hold, so that at least 16 KiB of
/// vtium.conf's [`FILE_MAX`] (64 KiB) stay for a user's own heads, looks and
/// rules (ADR-1403 D3). A user starts from a copy of the example, and
/// vtium reads no file larger than [`FILE_MAX`], so every byte the example
/// holds is a byte its copy cannot give to the user's own sections. This
/// number is `FILE_MAX` minus that reserve. Raising it takes the reserve from
/// the user, unless `FILE_MAX` rises too, and `FILE_MAX` is a bound that
/// vtium-settings, its fuzz targets and ADR-1403 D3 fix. When the example
/// needs more room, shorten the comments in the key table first.
pub(super) const EXAMPLE_MAX: usize = 49_152;

/// The room the example keeps below [`EXAMPLE_MAX`] for the settings that
/// are planned: about 1.5 KiB for libseat's seat settings (three or four keys
/// at 350 bytes, as a key in the Displays section takes), and about 2 KiB
/// for further key bindings and kitty keyboard settings (five keys at 400
/// bytes). The estimate is 4 KiB with a margin of about half a key.
/// `cluster-width` (ADR-1006) used half a KiB of that room, which leaves
/// 3.5 KiB. `font-ligatures` (ADR-1308) used 274 bytes more, the link
/// hints key 261 bytes and the four login picture keys 473 bytes, which
/// leaves 2,615 bytes. The maintainer raised the example's budget by
/// 1,024 bytes on 2026-11-15, when the pointer file keys and the login
/// picture's placement keys used the last of the room, which leaves 1,591
/// bytes kept for the planned settings. `helper-sandbox` (ADR-1200 D15)
/// used 267 bytes, which leaves 1,324. The `font-name` text on a font
/// file's path used 15 bytes, which leaves 1,309. `scroll-draw` (ADR-1310
/// D6) used 529 bytes, which leaves 780. `smooth-scroll` and `partial-row`
/// (ADR-1310 D7 and D12) used 249 bytes, which leaves 531.
/// `allow-macro-live` (ADR-1208 D5) used 249 bytes, which leaves 282.
/// Saying when a reload applies a change to each key (ADR-1406 D3) used 99
/// bytes, which leaves 183: the class goes into the padding of a group's
/// heading, which costs nothing, and only a key whose class is not its
/// heading's names it beside its name. `mouse` in the head rebuilt class,
/// beside the pointer keys that apply at once, used 17 bytes, which leaves
/// 166. `look-clock` and `look-min-fps` (ADR-1305 D4, ADR-1304 D16) took
/// 468 bytes, and two paragraphs that only elaborate, one of
/// `allow-window-ops` and one of `font-ligatures`, moved to docs/config.md
/// alone and gave back 512, so the room stays 166. The three keys of
/// smooth scrolling's pacing (ADR-1310 D7) took 107 bytes, after their
/// first lines were cut to one short line each and the sentence of
/// `scroll-draw` on the GPU path and the clause of `smooth-scroll` on the
/// feature moved to docs/config.md alone, which leaves 6 bytes below
/// [`EXAMPLE_MAX`] past this room.
const EXAMPLE_ROOM: usize = 166;

#[cfg(test)]
#[expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "a test fails by panicking"
)]
mod tests {
    use super::*;

    #[test]
    fn generated_files_match_the_table() {
        let root = env!("CARGO_MANIFEST_DIR");
        let files = [
            (format!("{root}/../../docs/config.md"), markdown()),
            (format!("{root}/install/vtium.conf.example"), example()),
        ];
        let mut stale = Vec::new();
        for (path, want) in files {
            let have = std::fs::read_to_string(&path).unwrap_or_default();
            if have == want {
                continue;
            }
            if std::env::var_os("VTIUM_BLESS").is_some() {
                std::fs::write(&path, want).expect("rewrite a generated file");
            } else {
                stale.push(path);
            }
        }
        assert!(
            stale.is_empty(),
            "{stale:?} differ from the key table; rerun with VTIUM_BLESS=1 to rewrite them"
        );
    }

    // ADR-1403 D3: the example leaves room for a user's own sections
    #[test]
    fn the_example_leaves_16_kib_of_the_file_bound() {
        let example = example();
        assert!(
            example.len() <= EXAMPLE_MAX,
            "the example holds {} bytes, more than {EXAMPLE_MAX}",
            example.len()
        );
        const { assert!(EXAMPLE_MAX + 16 * 1024 <= FILE_MAX) };
    }

    // a paragraph marked for the docs is in docs/config.md and not in the
    // example, and every other paragraph is in both
    #[test]
    fn a_docs_only_paragraph_is_in_the_markdown_and_not_in_the_example() {
        let flat = |text: &str| -> String {
            text.lines()
                .map(|l| l.trim_start_matches('#').trim())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let example = flat(&example());
        let markdown = markdown();
        let mut left_out = 0;
        for k in vtium_settings::keys::KEYS.iter() {
            let shown: Vec<&str> = k.example_paragraphs().collect();
            let first = k.paragraphs().next().unwrap_or_default();
            let first = first.split_whitespace().collect::<Vec<_>>().join(" ");
            if !example.contains(&first) {
                // a key set on the command line alone is not in the example
                continue;
            }
            for p in k.paragraphs() {
                // the markdown holds each paragraph whole, on one line
                assert!(
                    markdown.contains(p),
                    "{}: {p:?} is not in docs/config.md",
                    k.name
                );
                let words = p.split_whitespace().collect::<Vec<_>>().join(" ");
                if shown.contains(&p) {
                    assert!(
                        example.contains(&words),
                        "{}: {p:?} is not in the example",
                        k.name
                    );
                } else {
                    left_out += 1;
                    assert!(
                        !example.contains(&words),
                        "{}: {p:?} is in the example",
                        k.name
                    );
                }
            }
        }
        assert!(left_out > 0);
    }

    // the example keeps room for the settings planned next
    #[test]
    fn the_example_keeps_room_for_the_planned_settings() {
        let example = example();
        assert!(
            example.len() + EXAMPLE_ROOM <= EXAMPLE_MAX,
            "the example holds {} bytes, which leaves {} of the {EXAMPLE_ROOM} bytes of room \
             below {EXAMPLE_MAX}; shorten the comments in the key table",
            example.len(),
            EXAMPLE_MAX.saturating_sub(example.len())
        );
    }

    // ADR-1403 D3: the example is a vtium.conf whose sections are the
    // compiled-in flow, read as vtium reads it, and whose keys, all
    // commented out, set nothing
    #[test]
    fn the_example_runs_the_compiled_in_flow() {
        let example = example();
        let flow = vtium_settings::parse_sections(&example)
            .expect("the example's sections read whole")
            .expect("the example holds a flow");
        // the same flow, each line counted in its own file
        let unlined = |mut c: vtium_settings::Config| {
            c.heads.iter_mut().for_each(|h| h.line = 0);
            c.rules.iter_mut().for_each(|r| r.line = 0);
            c
        };
        assert_eq!(
            unlined(flow.config),
            unlined(vtium_settings::Config::builtin())
        );
        let loaded = crate::config::load(&[], &mut |_: &std::path::Path| {
            Ok(Some(example.clone().into_bytes()))
        });
        assert_eq!(loaded.reports, []);
        assert_eq!(loaded.config, crate::config::Config::default());
    }

    // a vtium.conf copied from an earlier example has box-drawing heading
    // rules. They are comments, so vtium reads the file as it reads the
    // example, and the line editor keeps them as they are.
    #[test]
    fn a_file_with_box_drawing_heading_rules_reads_and_edits_as_before() {
        let example = example();
        let old: String = example
            .lines()
            .map(|l| {
                let mut line = l.to_owned();
                for (plain, flat, boxed) in [("# == ", '=', '═'), ("# -- ", '-', '─')] {
                    if let Some(rest) = l.strip_prefix(plain) {
                        line = rule(boxed, rest.trim_end_matches(flat).trim_end());
                    }
                }
                line + "\n"
            })
            .collect();
        assert_ne!(old, example);
        assert!(old.contains("# ── Font (at once) ─") && old.contains("# ══ Fonts and text ═"));
        let flow = vtium_settings::parse_sections(&old)
            .expect("the sections read whole")
            .expect("the file holds a flow");
        let want = vtium_settings::parse_sections(&example)
            .expect("the example's sections read whole")
            .expect("the example holds a flow");
        assert_eq!(flow.config, want.config);
        let loaded = crate::config::load(&[], &mut |_: &std::path::Path| {
            Ok(Some(old.clone().into_bytes()))
        });
        assert_eq!(loaded.reports, []);
        assert_eq!(loaded.config, crate::config::Config::default());
        let edit = |text: &str| {
            vtium_settings::edit_conf(text, &[vtium_settings::Edit::Set("font-size", "14")])
                .expect("the edit applies")
        };
        let edited = edit(&old);
        assert!(edited.contains("font-size=14") || edited.contains("font-size = 14"));
        assert_eq!(
            edited.matches("# ── ").count(),
            old.matches("# ── ").count()
        );
        assert_eq!(
            edited.matches("# ══ ").count(),
            old.matches("# ══ ").count()
        );
    }

    // ADR-1401 D5: each scheme the example carries, its six lines with the
    // `#` taken off, is a vtium.conf that draws the scheme's colors.
    #[test]
    fn each_scheme_in_the_example_uncommented_sets_its_colors() {
        let example = example();
        for scheme in &SCHEMES {
            let head = format!("## {}: ", scheme.name);
            let lines: Vec<&str> = example
                .lines()
                .skip_while(|l| !l.starts_with(&head))
                .skip_while(|l| l.starts_with("##") || l.is_empty())
                .take(6)
                .map(|l| l.strip_prefix('#').unwrap_or(l))
                .collect();
            assert_eq!(lines.len(), 6, "{}", scheme.name);
            let file = format!("{}\n", lines.join("\n"));
            let loaded = crate::config::load(&[], &mut |_: &std::path::Path| {
                Ok(Some(file.clone().into_bytes()))
            });
            assert_eq!(loaded.reports, [], "{}", scheme.name);
            assert_eq!(
                crate::head::view::OverlayColors::configured(&loaded.config),
                crate::head::view::OverlayColors::scheme(scheme),
                "{}",
                scheme.name
            );
        }
    }

    /// The example with the `#` taken off each line that shows a key at its
    /// default value: the schemes' lines stay commented, and so does a line
    /// such as `#vt=`, which shows a key with no default.
    fn uncommented(example: &str) -> String {
        let shown: Vec<String> = KEYS
            .iter()
            .filter(|k| k.scope == Scope::Anywhere)
            .filter_map(|k| key_line(k).lines().next().map(str::to_owned))
            .filter(|l| !l.ends_with('='))
            .collect();
        example
            .lines()
            .map(|l| match l.strip_prefix('#') {
                Some(rest) if shown.iter().any(|s| s == l) => format!("{rest}\n"),
                _ => format!("{l}\n"),
            })
            .collect()
    }

    fn load_file(text: &str) -> crate::config::Loaded {
        let text = text.to_owned();
        crate::config::load(&[], &mut |_: &std::path::Path| {
            Ok(Some(text.clone().into_bytes()))
        })
    }

    #[test]
    fn every_line_of_the_example_fits_78_columns() {
        let example = example();
        for line in example.lines() {
            let text = line.trim_start_matches('#').trim_start();
            let one_word = !text.contains(' ') || (text.starts_with('`') && text.ends_with('`'));
            assert!(
                line.chars().count() <= 78 || one_word,
                "{} columns: {line}",
                line.chars().count()
            );
        }
        // the header's first paragraph wraps
        assert!(example.starts_with(
            "# An example of vtium's configuration file. Copy it to /etc/vtium/vtium.conf\n# and edit it."
        ));
    }

    /// Each section's title and its groups as the example shows them.
    fn shown() -> Vec<(&'static str, Vec<FileGroup>)> {
        SECTIONS.iter().map(|s| (s.title, in_files(s))).collect()
    }

    // Each section opens with its heading, a line of `#`, what it covers in
    // `#` lines and a blank line; its groups follow, before the next
    // section's heading, in the table's order.
    #[test]
    fn each_section_is_a_heading_what_it_covers_and_its_groups() {
        let example = example();
        let lines: Vec<&str> = example.lines().collect();
        let headings: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.starts_with("# == "))
            .map(|(i, _)| i)
            .collect();
        let sections = shown();
        // the keys' sections, then the heading of the looks, heads and rules
        assert_eq!(headings.len(), sections.len() + 1);
        let last = headings.last().map_or("", |&at| lines[at]);
        assert!(
            last.starts_with(&format!("# == {SECTIONS_TITLE} =")),
            "{last}"
        );
        for (n, (title, groups)) in sections.iter().enumerate() {
            let at = headings[n];
            assert!(
                lines[at].starts_with(&format!("# == {title} =")),
                "{title}: {}",
                lines[at]
            );
            assert_eq!(lines[at].chars().count(), 78, "{title}");
            assert_eq!(lines[at - 1], "", "a blank line above {title}");
            assert_eq!(lines[at + 1], "#", "{title}");
            let about = lines[at + 2..]
                .iter()
                .take_while(|l| l.starts_with("# "))
                .count();
            assert!(about > 0, "{title} says nothing of what it covers");
            assert_eq!(lines[at + 2 + about], "", "{title}");
            assert!(
                lines[at + 3 + about].starts_with("# -- "),
                "{title}: a group follows"
            );
            let end = headings.get(n + 1).copied().unwrap_or(lines.len());
            let inside: Vec<&str> = lines[at..end]
                .iter()
                .filter(|l| l.starts_with("# -- "))
                .copied()
                .collect();
            let mut want: Vec<String> = groups
                .iter()
                .map(|(g, keys)| group_heading(g, keys))
                .collect();
            if groups
                .iter()
                .any(|(_, keys)| keys.iter().any(|k| k.name == OSD_BORDER.name))
            {
                want.push(heading("Other color schemes"));
            }
            assert_eq!(inside, want, "{title}");
        }
    }

    // Each group is its heading, a blank line, its description in `##`
    // lines, a blank line, then its keys' lines in the table's order.
    #[test]
    fn each_group_is_a_heading_a_description_and_its_keys() {
        let example = example();
        let lines: Vec<&str> = example.lines().collect();
        for (title, keys) in shown().into_iter().flat_map(|(_, groups)| groups) {
            let at = lines
                .iter()
                .position(|l| *l == group_heading(title, &keys))
                .unwrap_or_else(|| panic!("no heading for {title}"));
            assert_eq!(lines[at].chars().count(), 78, "{title}");
            assert!(lines[at].ends_with("--"), "{title}");
            assert_eq!(lines[at - 1], "", "a blank line above {title}");
            assert_eq!(lines[at + 1], "", "a blank line below {title}");
            let rest = &lines[at + 2..];
            let said = rest.iter().take_while(|l| !l.is_empty()).count();
            let separator = |l: &str| l == "##" || l == "#";
            assert!(
                rest[..said]
                    .iter()
                    .all(|l| l.starts_with("## ") || separator(l)),
                "{title}: a description line that is neither text nor a separator"
            );
            assert!(
                rest[..said].iter().any(|l| l.starts_with("## ")),
                "{title} has no description"
            );
            assert!(!separator(rest[0]), "{title}");
            assert!(!separator(rest[said - 1]), "{title}");
            assert!(
                !rest[..said]
                    .windows(2)
                    .any(|w| separator(w[0]) && separator(w[1])),
                "{title}: two separators in a row"
            );
            // a key's paragraphs are separated by `##`, and two keys by `#`
            // before the line that names the next key
            for (n, l) in rest[..said].iter().enumerate().skip(1) {
                let names = keys.iter().any(|k| {
                    l.starts_with(&format!("## {}: ", k.name))
                        || l.starts_with(&format!("## {} ({}): ", k.name, reload(k)))
                });
                if keys.len() > 1 && names {
                    let before = rest[n - 1];
                    assert!(before == "#" || before.starts_with("## "), "{title}: {l}");
                } else {
                    assert_ne!(rest[n - 1], "#", "{title}: {l} follows a key break");
                }
            }
            assert_eq!(rest[said], "", "{title}");
            let set: Vec<&str> = rest[said + 1..]
                .iter()
                .take_while(|l| !l.is_empty())
                .filter(|l| !l.starts_with("# "))
                .copied()
                .collect();
            let want: Vec<String> = keys
                .iter()
                .map(|k| key_line(k).lines().next().unwrap_or_default().to_owned())
                .collect();
            assert_eq!(set, want, "{title}");
        }
    }

    // docs/config.md has a heading and a table for each section, and lists
    // every key once.
    #[test]
    fn the_markdown_has_a_table_for_each_section() {
        let md = markdown();
        for s in &SECTIONS {
            assert!(
                md.contains(&format!("\n## {}\n\n{}\n\n| Key |", s.title, s.about)),
                "{}",
                s.title
            );
        }
        for k in &KEYS {
            let row = format!("| `{}` |", k.name);
            assert_eq!(
                md.lines().filter(|l| l.starts_with(&row)).count(),
                1,
                "{}",
                k.name
            );
        }
    }

    // Each key's class shows in the example: in its group's heading when
    // more than half of the group's keys share it, else beside the key's
    // name; and in the Reload column of docs/config.md.
    //
    // References:
    // - ADR-1406 D3: the docs read each key's class from the key table.
    #[test]
    fn each_key_says_when_a_reload_applies_a_change() {
        let example = example();
        for (title, keys) in shown().into_iter().flat_map(|(_, groups)| groups) {
            let head = group_heading(title, &keys);
            assert!(example.lines().any(|l| l == head), "{title}");
            let shared = shared_class(&keys);
            match shared {
                Some(when) => assert!(head.starts_with(&format!("# -- {title} ({when}) -"))),
                None => assert_eq!(head, heading(title)),
            }
            for k in keys.iter().filter(|k| shared != Some(reload(k))) {
                let named = format!("## {} ({}): ", k.name, reload(k));
                assert!(example.lines().any(|l| l.starts_with(&named)), "{}", k.name);
            }
        }
        // the group of display-depth and display-dpi differs in class
        let mixed = shown()
            .into_iter()
            .flat_map(|(_, groups)| groups)
            .filter(|(_, keys)| shared_class(keys).is_none())
            .count();
        assert!(mixed > 0, "no group's keys differ in class");
        let md = markdown();
        for k in &KEYS {
            let row = md
                .lines()
                .find(|l| l.starts_with(&format!("| `{}` |", k.name)))
                .unwrap_or_default();
            assert_eq!(row.split(" | ").nth(7), Some(reload(k)), "{}", k.name);
        }
    }

    #[test]
    fn a_group_of_several_keys_names_each_key_in_its_description() {
        let example = example();
        let osd: Vec<&str> = example
            .lines()
            .skip_while(|l| !l.starts_with("# -- On-screen display (at once) -"))
            .skip(2)
            .take_while(|l| !l.is_empty())
            .collect();
        assert_eq!(
            osd.first().copied(),
            Some("## osd: What the on-screen display shows at the top of each screen after a")
        );
        assert!(osd.contains(&"##"), "paragraphs are separated");
        let next = osd
            .iter()
            .position(|l| l.starts_with("## osd-timeout: "))
            .expect("osd-timeout's paragraph");
        assert_eq!(osd[next - 1], "#", "a key break before osd-timeout");
        assert_eq!(
            osd[next - 2],
            "## stopped every screen because a session kept ending.",
            "osd's last paragraph ends above the break"
        );
        for name in ["osd-timeout: ", "focus-mark: "] {
            assert!(
                osd.iter().any(|l| l.starts_with(&format!("## {name}"))),
                "{name}"
            );
        }
        // descriptions that fit a line each stand on adjacent lines
        let keyboard = example
            .split("# -- Keyboard (at once) -")
            .nth(1)
            .expect("a keyboard section");
        assert!(keyboard.contains(
            "## xkb-model: The keyboard model, as xkeyboard-config names it.\n## xkb-layout: "
        ));
    }

    // The parser ignores the headings, the descriptions and the blank
    // lines: the example as shipped sets nothing, and with each key's line
    // uncommented it sets each key to its default.
    #[test]
    fn the_example_parses_to_the_defaults() {
        let example = example();
        let shipped = load_file(&example);
        assert_eq!(shipped.reports, []);
        for k in KEYS.iter() {
            assert_ne!(
                shipped
                    .config
                    .origin(k)
                    .map(|o| matches!(o, crate::config::Origin::File { .. })),
                Some(true),
                "{} is set",
                k.name
            );
        }

        let loaded = load_file(&uncommented(&example));
        assert_eq!(loaded.reports, []);
        let mut set = Vec::new();
        for k in KEYS.iter().filter(|k| k.scope == Scope::Anywhere) {
            let from_file = matches!(
                loaded.config.origin(k),
                Some(crate::config::Origin::File { .. })
            );
            if k.tree_default() == Default::Unset {
                continue;
            }
            assert!(from_file, "{} is not set by its line", k.name);
            set.push(k.name);
            let want = if k.name == SB_MEMORY.name {
                Some(super::super::Value::Number(
                    vtium_term::SB_MEMORY_DEFAULT_MINSPEC as u64,
                ))
            } else {
                // the example shows the source tree's default
                super::super::value::default(&Key {
                    default: k.tree_default(),
                    ..*k
                })
            };
            assert_eq!(
                loaded
                    .config
                    .values
                    .get(k.name)
                    .and_then(|(v, _)| v.clone()),
                want,
                "{}",
                k.name
            );
        }
        assert!(set.len() > 60, "{} keys set", set.len());
    }

    // vtium-config edits vtium.conf line by line and writes no comment:
    // in the example, a key's new line goes directly below its commented
    // line, and every other line stays.
    #[test]
    fn the_editor_sets_each_key_below_its_line_in_the_example() {
        let example = example();
        let lines: Vec<&str> = example.lines().collect();
        for k in KEYS.iter().filter(|k| k.scope == Scope::Anywhere) {
            let (edit, line) = match (k.kind, k.tree_default()) {
                (Kind::Switch, Default::Switch(on)) => (
                    vtium_settings::Edit::Switch(k.name, !on),
                    if on {
                        format!("no-{}", k.name)
                    } else {
                        k.name.to_owned()
                    },
                ),
                _ => (
                    vtium_settings::Edit::Set(k.name, "1"),
                    format!("{}=1", k.name),
                ),
            };
            let shown = key_line(k);
            let shown = shown.lines().next().unwrap_or_default();
            let at = lines
                .iter()
                .position(|l| *l == shown)
                .unwrap_or_else(|| panic!("no line for {}", k.name));
            let out = vtium_settings::edit_conf(&example, &[edit]).expect("the edit");
            let mut want = lines.clone();
            want.insert(at + 1, &line);
            assert_eq!(out.lines().collect::<Vec<_>>(), want, "{}", k.name);
        }
    }
}
