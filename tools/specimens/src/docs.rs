//! What `docs/specimens/` holds, drawn and written from the profile table:
//! each built profile's screens, its collage when it takes several, its
//! README and its vtium.conf, and the README of them all. `draw` writes
//! these; `check` compares them with what is committed.

use std::collections::BTreeMap;
use std::path::Path;

use crate::card;
use crate::draw::{self, Absent, Image, Sources};
use crate::profiles::{Glyphs, PROFILES, Profile};

/// A file's contents: an image, judged by its pixels, or text, judged by
/// its bytes.
#[derive(Debug)]
pub enum Content {
    Png(Image),
    Text(String),
}

/// The profiles the operator has not reviewed, from `provisional.tsv`
/// beside the specimens: one name to a line, `#` starting a comment.
pub fn provisional(dir: &Path) -> Result<Vec<String>, String> {
    let path = dir.join("provisional.tsv");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut names = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let name = line.split('\t').next().unwrap_or_default();
        if PROFILES.iter().all(|p| p.name != name) {
            return Err(format!("provisional.tsv: no profile {name}"));
        }
        names.push(name.to_owned());
    }
    Ok(names)
}

/// The screens `p` draws on `layout`: the card's pages, then the message
/// bars'.
pub fn screen_count(p: &Profile, layout: &crate::profiles::Layout) -> usize {
    layout.pages + p.bar_screens
}

/// The screens' file names for a profile of `pages` screens.
fn screen_names(pages: usize) -> Vec<String> {
    if pages == 1 {
        vec!["screen.png".to_owned()]
    } else {
        (1..=pages).map(|n| format!("screen-{n}.png")).collect()
    }
}

/// Every image a profile of `pages` screens has: its screens, and its
/// collage when it has several.
pub fn image_names(pages: usize) -> Vec<String> {
    let mut names = screen_names(pages);
    if pages > 1 {
        names.push("collage.png".to_owned());
    }
    names
}

/// The image that shows a profile whole: its collage, or its one screen.
pub fn preview(pages: usize) -> &'static str {
    if pages == 1 {
        "screen.png"
    } else {
        "collage.png"
    }
}

/// The directory under `docs/specimens/` simulated renders go in: they
/// show a panel's conversion and judge nothing of vtium's drawing.
pub const SIMULATED: &str = "simulated";

/// A profile's directory under `docs/specimens/`.
pub fn dir(p: &Profile) -> String {
    match p.panel {
        Some(_) => format!("{SIMULATED}/{}", p.name),
        None => p.name.to_owned(),
    }
}

/// What `docs/specimens/` holds, by each file's path there, but
/// `provisional.tsv`, which the operator keeps; and the profiles whose
/// screens could not be drawn here, each with why, whose images are
/// neither drawn nor judged.
#[derive(Debug)]
pub struct Drawn {
    pub files: BTreeMap<String, Content>,
    pub skipped: Vec<(&'static Profile, Absent)>,
}

/// Every file under `docs/specimens/`. Its text comes from the profile
/// table alone, so it is the same whether a profile is drawn or skipped.
pub fn files(provisional: &[String], sources: &Sources) -> Result<Drawn, String> {
    let mut files = BTreeMap::new();
    let mut skipped = Vec::new();
    let (mut rows, mut simulated) = (Vec::new(), Vec::new());
    for p in PROFILES {
        let d = dir(p);
        let names = screen_names(screen_count(p, &p.layout()?));
        match draw::skipped(p, sources) {
            Some(why) => skipped.push((p, why.clone())),
            None => {
                let screens = draw::screens(p, sources)?;
                if screens.len() > 1 {
                    files.insert(
                        format!("{d}/collage.png"),
                        Content::Png(draw::collage(&screens)),
                    );
                }
                for (name, img) in names.iter().zip(screens) {
                    files.insert(format!("{d}/{name}"), Content::Png(img));
                }
            }
        }
        files.insert(
            format!("{d}/README.md"),
            Content::Text(profile_readme(p, &names)?),
        );
        files.insert(format!("{d}/vtium.conf"), Content::Text(p.conf.to_owned()));
        let r = row(p, provisional.iter().any(|n| n == p.name))?;
        match p.panel {
            Some(_) => simulated.push(r),
            None => rows.push(r),
        }
    }
    files.insert(
        "README.md".to_owned(),
        Content::Text(index(&rows, &simulated)),
    );
    Ok(Drawn { files, skipped })
}

/// The profile's font, as its README's table names it.
fn font_cell(p: &Profile) -> String {
    match p.glyphs {
        Glyphs::Builtin { set, .. } => format!("`{set}`, built in"),
        Glyphs::Default { font, .. } => format!(
            "`{}`, a text font of the built-in look `default` [`{}.vtfrit`](https://github.com/vtium/vtium/blob/main/crates/vtium-settings/templates/looks/{}.vtfrit), with the look's [layers](https://github.com/vtium/vtium/blob/main/crates/vtium-settings/templates/looks/default.stack), as a default install has it",
            font.name(),
            font.name(),
            font.name()
        ),
        Glyphs::Desktop { .. } => {
            "`jetbrains-mono`, the font set [`code/jetbrains-mono.vtfrit`](https://github.com/vtium/vtium/blob/main/crates/vtium-config/frits/code/jetbrains-mono.vtfrit)"
                .to_owned()
        }
        Glyphs::Tiny5 { .. } => {
            "`tiny5`, the font set [`small/tiny5.vtfrit`](https://github.com/vtium/vtium/blob/main/crates/vtium-config/frits/small/tiny5.vtfrit)"
                .to_owned()
        }
    }
}

fn row(p: &Profile, provisional: bool) -> Result<String, String> {
    let l = p.layout()?;
    let status = match (p.panel, provisional) {
        (Some(_), true) => "simulation, provisional",
        (Some(_), false) => "simulation",
        (None, true) => "provisional",
        (None, false) => "accepted",
    };
    let screens = screen_count(p, &l);
    let shot = preview(screens);
    Ok(format!(
        "| [{name}]({d}/) | {} | {}×{} | {}×{} | `{}` | {} | {status} | [<img src=\"{d}/{shot}\" width=\"160\">]({d}/{shot}) |",
        p.depth,
        p.cell.0,
        p.cell.1,
        l.cols,
        l.rows,
        p.glyphs.set(),
        screens,
        name = p.name,
        d = dir(p),
    ))
}

fn profile_readme(p: &Profile, names: &[String]) -> Result<String, String> {
    let l = p.layout()?;
    let card = match (l.pages, l.sliced()) {
        (1, _) => "the whole card on one screen".to_owned(),
        (pages, false) => format!("the card on {pages} screens"),
        (pages, true) => format!("the card on {pages} screens, its blocks cut between tests,"),
    };
    let bars = match p.bar_screens {
        1 => "vtium's message bars on one more",
        _ => "vtium's message bars on two more",
    };
    let arrayed = format!("{card} and {bars}, shown together in the collage");
    let source = match p.glyphs {
        Glyphs::Builtin { .. } => {
            "The console chooses this font by itself. The screens here draw vtium-font's built-in font directly."
        }
        Glyphs::Default { .. } => {
            "With no font named, the console draws its built-in look `default`, which is compiled into vtium and reads no font set file. The specimens choose the look's font with the console's own code, and the screens here draw the glyphs that the font helper, vtium-config, generates in the profile's character cell. It generates them from the fonts every vtium build installs, Cullet Mono, Terminus and GNU Unifont, and leaves out the layers whose fonts a default install lacks. `make specimens-fonts` keeps those fonts in its cache, each pinned by its SHA-256. It copies Cullet Mono from `make cullet-mono` and Terminus from `make font-files`. `tools/specimens/README.md` describes how. Where those fonts are missing, the check skips this profile while it is provisional, and fails it once it is accepted."
        }
        Glyphs::Desktop { .. } => {
            "The console loads the font set that `font-name` names from `/etc/vtium/fonts`. See [the issue that loads the configured font set](https://github.com/vtium/vtium/issues/126). The screens here draw the glyphs that the font helper, vtium-config, generates in the profile's character cell. It generates them from the font set and from the fonts that `make specimens-fonts` fetches, each pinned by its SHA-256. `tools/specimens/README.md` describes how. Where those fonts are missing, the check skips this profile while it is provisional, and fails it once it is accepted."
        }
        Glyphs::Tiny5 { .. } => {
            "The screens here draw the glyphs that the font helper, vtium-config, generates from the shipped font set and Tiny5 Mono's BDF file. `make specimens-fonts` fetches that file, pinned by commit and SHA-256, and the font set's `source=` line points at the fetched copy. `tools/specimens/README.md` describes how. Where that file is missing, the check skips this profile while it is provisional, and fails it once it is accepted."
        }
    };
    let images = names
        .iter()
        .map(|n| format!("[{n}]({n})"))
        .collect::<Vec<_>>()
        .join(", ");
    let (title, simulation) = match p.panel {
        Some(panel) => (
            format!("{} (simulated)", p.name),
            format!(
                "**A simulation of the panel's conversion, not vtium's output.** vtium draws this display as color; these screens are that drawing taken through the conversion the panel's Linux driver makes (v7.3): each pixel to gray8 by BT.601 luma, `(77r + 150g + 29b) / 256` (`drivers/gpu/drm/drm_format_internal.h:39-47`), then to the panel's levels as {}. Each level is drawn as the gray it is on a panel whose levels are evenly spaced. They judge nothing: `make specimens-check` reports a stale one apart from the specimens that judge vtium.\n\n",
                panel.driver()
            ),
        ),
        None => (p.name.to_owned(), String::new()),
    };
    Ok(format!(
        "# {title}\n\n\
         {simulation}\
         {summary}: {width}×{height}, {depth}, drawn in `{set}` at {cell}, {grid} cells, {arrayed}.\n\n\
         ![{name}]({preview})\n\n\
         | Display | Class | Cell | Grid | Font | Screens |\n\
         |---|---|---|---|---|---|\n\
         | {width}×{height}, {depth} | {class} | {cell} | {grid} | {font} | {images} |\n\n\
         ## Why this font\n\n\
         {why}\n\n\
         ## Configuration\n\n\
         [vtium.conf](vtium.conf):\n\n\
         ```ini\n{conf}```\n\n\
         {source}\n",
        name = p.name,
        summary = p.summary,
        width = p.width,
        height = p.height,
        depth = p.depth,
        class = p.class,
        set = p.glyphs.set(),
        cell = format!("{}×{}", p.cell.0, p.cell.1),
        grid = format!("{}×{}", l.cols, l.rows),
        font = font_cell(p),
        preview = preview(screen_count(p, &l)),
        why = p.why,
        conf = p.conf,
    ))
}

/// The profiles drawn from fonts that `make specimens-fonts` fetches, as
/// the index names them: every profile but those of the built-in font.
fn fetched() -> String {
    let names: Vec<String> = PROFILES
        .iter()
        .filter(|p| !matches!(p.glyphs, Glyphs::Builtin { .. }))
        .map(|p| format!("`{}`", p.name))
        .collect();
    match names.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

fn index(rows: &[String], simulated: &[String]) -> String {
    let titles = card::CARD
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let tests: String = b
                .tests
                .iter()
                .map(|t| format!("\n    - {}", t.heading))
                .collect();
            format!("{}. {}{tests}", i + 1, b.title)
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "# VTium specimens\n\n\
         vtium's test card, drawn by vtium's renderer in memory for each display profile, from a 1-bit 320×240 panel up to a 2560×1440 monitor. See [the specimens issue](https://github.com/vtium/vtium/issues/142). Each profile's directory holds the screens and their collage, the font and configuration vtium uses there and why, and its vtium.conf.\n\n\
         A profile whose vtium.conf names no font shows what vtium draws on that display on a default install, with nothing configured. A default install has the fonts vtium's package installs: Cullet Mono, Terminus and GNU Unifont. With no font named, vtium draws its built-in look `default`, whose fonts are Cullet Mono, then Terminus, then its built-in font. vtium draws the first of them whose cell meets the cell the look asks of it, so Terminus draws at 16 pixels and Cullet Mono from 18. See [the issue about the built-in looks](https://github.com/vtium/vtium/issues/485). On a display too small for 80×25 cells of 16 pixels, vtium draws its built-in font's 8×8 strike instead. The profiles `1920x1080`, `2560x1440` and `320x240-tiny5` name a font set in their vtium.conf, and show that set.\n\n\
         | Profile | Depth | Cell | Grid | Font | Screens | Status | Preview |\n\
         |---|---|---|---|---|---|---|---|\n\
         {rows}\n\n\
         `320x240-tiny5` shows an example font set, `tiny5`, the smallest font. vtium does not use it by default. vtium's own choice at 320×240 is the profile `320x240`.\n\n\
         A provisional profile waits on the operator's review, and `provisional.tsv` lists it: a drawing that moves it is reported as drift and fails nothing. An accepted profile fails on a moved pixel.\n\n\
         ## Gray panels, simulated\n\n\
         vtium draws a gray panel exactly as it draws a color display, and the panel's driver converts each pixel. See [the issue about 1-bit and gray displays](https://github.com/vtium/vtium/issues/135). These renders take vtium's color drawing through that conversion, as Linux v7.3's drivers make it, to show what such a panel shows. They are simulations, not vtium's output, and judge nothing of vtium's drawing; a stale one is reported as its own kind of fault.\n\n\
         | Profile | Depth | Cell | Grid | Font | Screens | Status | Preview |\n\
         |---|---|---|---|---|---|---|---|\n\
         {simulated}\n\n\
         ## The card\n\n\
         The card is one byte stream of vtium's own, written by `tools/specimens`, in blocks of 40×30 cells. A block is one 320×240 screen at 8×8, and a page holds as many blocks as its grid fits, centered. Each block holds tests, and each test opens with its heading in yellow, with the words that explain it in gray. A grid shorter than a block, such as the 53×26 that 6×9 cells give at 320×240, shows each block over more than one screen. Each screen repeats the block's title and number, and holds the tests that fit, so a test is never split. The blocks and their tests:\n\n\
         {titles}\n\n\
         `tools/specimens/README.md` lists what the card leaves out and why.\n\n\
         ## The message bars\n\n\
         After the card, each profile draws vtium's message bars: its notices and its on-screen display. The console's own overlay code draws them, on one screen, or on two on the 320×240 displays, where the four notices fill a screen of their own. See [the on-screen display issue](https://github.com/vtium/vtium/issues/169) and [the heads tracker](https://github.com/vtium/vtium/issues/156). A display shows one box, across its top, so the screens stack four bands, each the top of a drawing of its own with a line beneath the bar saying what it is: four notices at once, the most a head shows; the on-screen display's full line sharing the box with a notice; the full line alone; and the minimal dot in the top-right cell.\n\n\
         ## Drawing and judging\n\n\
         `make specimens` draws every file here from the profile table. `make specimens-check` draws them again and compares them with what is committed: an image by its pixels, a text by its bytes, and a file here that the table does not draw. A difference in an accepted profile fails; one in a provisional profile is drift, reported and not failed; a stale simulation is reported as its own kind of fault. These profiles draw from fonts that `make specimens-fonts` fetches: {fetched}. `make specimens-check` runs `make specimens-fonts` first, so it judges every profile. It is a gate of `make gates`, and CI's specimens job runs it too. `cargo test` runs the same check through `tools/specimens/tests/` but fetches no fonts: it judges every other profile and the text of all of them, and skips the images of those, naming `make specimens-check` as their judge. When `make specimens-check` cannot draw a profile because a pinned font is missing, it skips a provisional one with why and fails an accepted one. A branch that moves specimens regenerates them in their own commit, listing what moved; `provisional.tsv` is the only file here written by hand, and a conflict in the rest resolves by `make specimens-fonts && make specimens`.\n",
        rows = rows.join("\n"),
        simulated = simulated.join("\n"),
        fetched = fetched(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether `text` names a decision record or a bare issue number: a
    /// page for people who use vtium links the issue instead (docs/AGENTS.md,
    /// "Writing").
    fn cites_a_record_or_a_bare_issue(text: &str) -> bool {
        text.contains("ADR-")
            || text.char_indices().any(|(i, c)| {
                c == '#'
                    && text[i + 1..].starts_with(|d: char| d.is_ascii_digit())
                    && !text[..i].ends_with("vtium/vtium")
            })
    }

    // Every README `make specimens` writes is a page for people who use
    // vtium, so it links GitHub issues and cites no decision record, in its
    // prose and in the vtium.conf it quotes.
    #[test]
    fn the_readmes_link_issues_not_decision_records() {
        let mut rows = Vec::new();
        for p in PROFILES {
            let pages = screen_count(p, &p.layout().unwrap());
            let readme = profile_readme(p, &screen_names(pages)).unwrap();
            assert!(
                !cites_a_record_or_a_bare_issue(&readme),
                "{}: {readme}",
                p.name
            );
            rows.push(row(p, false).unwrap());
        }
        let index = index(&rows, &[]);
        assert!(!cites_a_record_or_a_bare_issue(&index), "{index}");
        assert!(cites_a_record_or_a_bare_issue("(ADR-1200 D7)"));
        assert!(cites_a_record_or_a_bare_issue("a monitor (#142)."));
        assert!(!cites_a_record_or_a_bare_issue(
            "[it](https://github.com/vtium/vtium/issues/142)"
        ));
    }
}
