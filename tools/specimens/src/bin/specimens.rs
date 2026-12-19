//! specimens: draw the demonstration set, judge it, fetch its fonts, or
//! print the card.
//!
//! ```text
//! specimens draw [--review DIR]
//! specimens check
//! specimens fetch-fonts --cullet-mono DIR --font-files DIR
//! specimens card PROFILE [PAGE]
//! specimens questions [FRITS]
//! specimens case ID TOP
//! specimens screens COLS ROWS
//! specimens screen COLS ROWS SCREEN TOP [LABEL [NAME VALUE]...]
//! specimens title WIDTH TITLE LABEL [NAME VALUE]...
//! specimens reset
//! specimens run-view COLS ROWS ID...
//! ```
//!
//! `draw` writes `docs/specimens/` from the profile table, and with
//! `--review` copies each drawn profile's collage, or its one screen, to
//! `DIR/PROFILE.png`. `check` draws the same files and compares them with
//! what is committed; it exits 0 when no accepted profile moved, 1 when
//! one did, and 2 when it cannot run. Both generate the glyphs of the
//! built-in look `default`, the desktop frit and the tiny5 frit through
//! vtium-config's engine from the fonts `fetch-fonts` keeps in the cache,
//! and skip the profiles drawn from them, saying why, without them.
//! `fetch-fonts` copies Cullet Mono's faces from the folder `--cullet-mono
//! DIR` names, which `make cullet-mono` writes, and Terminus's files from
//! the folder `--font-files DIR` names, which `make font-files` stages.
//! Both still take `--helper PATH`, which the Makefile passes, and ignore
//! it. `card`
//! writes a page of the card's bytes to standard output, for `cat` on a VT
//! of that size.
//!
//! The VT review's walk (`tools/vt/accept.sh`) asks its questions on the
//! card's screens through the last six. `questions` prints one line for
//! each test case of the repository: its id, its title, its expected
//! result, what a failure looks like, and the test configurations it
//! narrows to, parted by commas and empty when it runs in every one,
//! parted by tabs. The card lays out the test cases that run in every
//! configuration, and they come first, in the card's order
//! ([`card::cases`]); the others follow in the repository's order. `case`
//! prints the test case ID alone below the
//! TOP rows the walk keeps, its title then its fixture from the left edge,
//! and leaves the cursor at the start of the row after it; the walk shows
//! each test case the card leaves out that way, once in each font set it
//! names.
//! `screens` prints, for a grid COLS by ROWS, the screen that shows each
//! test case, from 1, and its id, parted by a tab, in the card's order; it
//! exits 1 when the card has no layout for that grid. `screen` prints the
//! bytes of one of those screens below the TOP rows the walk keeps for
//! itself, so its first row is the grid's row after them. It neither clears
//! the screen nor moves the cursor after it. LABEL and the facts after it,
//! each a name and a value, fill the title card at the top of screen 1, as a
//! profile's display and cell fill it on the specimens. `title` prints the
//! title card WIDTH columns wide, one row a line, with TITLE at the left of
//! its bar, LABEL at the right, and the facts below it. `reset` prints the
//! bytes that put back what the card's screens of their own set
//! ([`card::RESET`]), which the walk sends before each question and each
//! page, so the walk and the card share one reset.
//!
//! `run-view` prints the bytes of one run view
//! ([`vtium_specimens::run_view`]): the test
//! cases the IDs name side by side on a grid COLS by ROWS, each with its
//! title above it, on a screen erased first. It draws the run view in
//! memory and checks it first, and exits 1, saying why, when the test
//! cases take more than one screen, as they do when one of them is
//! isolated and another is named beside it, or when the check finds a
//! fault. The showcase prints its scenes of test cases this way.
//!
//! References:
//! - ADR-1517 D1, D4 and D5: the walk asks one question for each test
//!   case, on the card's screens for the VT's grid less the rows it keeps.
//! - ADR-1517 D3: one title card, which the card and the walk both draw.
//! - ADR-1517 D1: the walk draws the card's screens, so it puts back what
//!   they set with the card's own reset.
//! - ADR-1503 D11: a run view holds as many test cases side by side as the
//!   terminal's columns hold, and an isolated test case runs alone.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use vtium_font::Cell;
use vtium_specimens::card::Head;
use vtium_specimens::draw::{Absent, Sources};
use vtium_specimens::profiles::Layout;
use vtium_specimens::profiles::{Glyphs, PROFILES, profile};
use vtium_specimens::run_view::RunView;
use vtium_specimens::{card, check, docs, draw, fonts, png, title};

const HERE: &str = env!("CARGO_MANIFEST_DIR");

fn usage() -> ExitCode {
    eprintln!(
        "usage: specimens draw [--review DIR]\n       specimens check\n       \
         specimens fetch-fonts --cullet-mono DIR --font-files DIR\n       specimens card PROFILE [PAGE]\n       \
         specimens questions [FRITS]\n       specimens case ID TOP\n       specimens screens COLS ROWS\n       \
         specimens screen COLS ROWS SCREEN TOP [LABEL [NAME VALUE]...]\n       \
         specimens title WIDTH TITLE LABEL [NAME VALUE]...\n       specimens reset\n       \
         specimens run-view COLS ROWS ID..."
    );
    ExitCode::from(2)
}

fn specimens_dir() -> PathBuf {
    Path::new(HERE).join("../../docs/specimens")
}

/// The options after a command: `--review DIR`, and `--helper PATH`,
/// taken once and ignored.
#[derive(Default)]
struct Options {
    helper: bool,
    review: Option<PathBuf>,
}

fn options(args: &[String]) -> Option<Options> {
    let mut o = Options::default();
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let value = PathBuf::from(it.next()?);
        match flag.as_str() {
            "--helper" if !o.helper => o.helper = true,
            "--review" if o.review.is_none() => o.review = Some(value),
            _ => return None,
        }
    }
    Some(o)
}

fn sources() -> Sources {
    // each cell once, though several profiles draw in it
    let cells = |pick: fn(Glyphs) -> bool| -> Vec<Cell> {
        let mut cells: Vec<Cell> = Vec::new();
        for p in PROFILES.iter().filter(|p| pick(p.glyphs)) {
            let cell = Cell {
                width: p.cell.0,
                height: p.cell.1,
            };
            if !cells.contains(&cell) {
                cells.push(cell);
            }
        }
        cells
    };
    // the clusters the card shows on the pages of the profiles drawn from
    // a frit, which the helper is asked for whole, as the console asks
    let shown = |pick: fn(Glyphs) -> bool| {
        let profiles: Vec<_> = PROFILES.iter().filter(|p| pick(p.glyphs)).collect();
        draw::clusters_shown(&profiles)
    };
    let desktop_cells = cells(|g| matches!(g, Glyphs::Desktop { .. }));
    let tiny5_cells = cells(|g| matches!(g, Glyphs::Tiny5 { .. }));
    // this binary is the judge that cargo test names, so it never names
    // another: a set it cannot generate fails every accepted profile drawn
    // from it
    // each text font of the look default, at each height and cell a
    // profile draws it in, once
    let mut default_asked: Vec<(&str, u32, Cell)> = Vec::new();
    for p in PROFILES {
        if let Glyphs::Default { font, height } = p.glyphs {
            let cell = Cell {
                width: p.cell.0,
                height: p.cell.1,
            };
            if !default_asked.contains(&(font.name(), height, cell)) {
                default_asked.push((font.name(), height, cell));
            }
        }
    }
    let default = shown(|g| matches!(g, Glyphs::Default { .. }))
        .and_then(|k| fonts::default_install(&fonts::cache_dir(), &default_asked, &k));
    let desktop = shown(|g| matches!(g, Glyphs::Desktop { .. }))
        .and_then(|k| fonts::desktop(&fonts::cache_dir(), &desktop_cells, &k));
    let tiny5 = shown(|g| matches!(g, Glyphs::Tiny5 { .. }))
        .and_then(|k| fonts::tiny5(&fonts::cache_dir(), &tiny5_cells, &k));
    Sources {
        default: default.map_err(Absent::Failed),
        desktop: desktop.map_err(Absent::Failed),
        tiny5: tiny5.map_err(Absent::Failed),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = args.split_first() else {
        return usage();
    };
    match (command.as_str(), rest) {
        ("draw", rest) => match options(rest) {
            Some(o) => draw_all(&o),
            None => usage(),
        },
        ("check", rest) => match options(rest) {
            Some(o) if o.review.is_none() => check_all(),
            _ => usage(),
        },
        ("fetch-fonts", [cullet, built, files, staged])
            if cullet == "--cullet-mono" && files == "--font-files" =>
        {
            let staged = fonts::Staged {
                cullet_mono: Path::new(built),
                font_files: Path::new(staged),
            };
            match fonts::fetch(&fonts::cache_dir(), staged) {
                Ok(()) => {
                    println!(
                        "specimens: the pinned fonts are in {}",
                        fonts::cache_dir().display()
                    );
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("specimens: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        ("card", [name]) => print_card(name, "1"),
        ("card", [name, page]) => print_card(name, page),
        ("questions", []) => questions(&Path::new(HERE).join("../vt/sections/frits")),
        ("questions", [dir]) => questions(Path::new(dir)),
        ("case", [id, top]) => one_case(id, top),
        ("screens", [cols, rows]) => screens(cols, rows),
        ("screen", [cols, rows, n, top, head @ ..]) => screen(cols, rows, n, top, head),
        ("title", [width, title, label, facts @ ..]) => title_card(width, title, label, facts),
        ("reset", []) => out(card::RESET),
        ("run-view", [cols, rows, ids @ ..]) if !ids.is_empty() => print_run_view(cols, rows, ids),
        _ => usage(),
    }
}

fn check_all() -> ExitCode {
    let faults = match check::check(&specimens_dir(), &sources()) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("specimens: {e}");
            return ExitCode::from(2);
        }
    };
    for s in &faults.skipped {
        println!("specimens: skipped {s}");
    }
    for d in &faults.drift {
        println!("specimens: drift in an unapproved profile: {d}");
    }
    for f in &faults.baselines {
        eprintln!("specimens: {f}");
    }
    for f in &faults.simulations {
        eprintln!("specimens: simulation stale: {f}");
    }
    if faults.failed() {
        eprintln!(
            "specimens: {} faults in accepted specimens, {} in simulations; `make specimens` redraws them",
            faults.baselines.len(),
            faults.simulations.len()
        );
        ExitCode::FAILURE
    } else {
        println!("specimens: every accepted profile matches its drawing");
        ExitCode::SUCCESS
    }
}

fn draw_all(o: &Options) -> ExitCode {
    let sources = sources();
    let drawn = match check::write(&specimens_dir(), &sources) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("specimens: {e}");
            return ExitCode::from(2);
        }
    };
    println!("specimens: wrote {} files", drawn.files.len());
    for (p, why) in &drawn.skipped {
        println!("specimens: skipped {}: {why}", p.name);
    }
    let Some(review) = &o.review else {
        return ExitCode::SUCCESS;
    };
    if let Err(e) = std::fs::create_dir_all(review) {
        eprintln!("specimens: {}: {e}", review.display());
        return ExitCode::from(2);
    }
    for p in PROFILES {
        let Ok(screens) = draw::screens(p, &sources) else {
            continue;
        };
        let img = if screens.len() == 1 {
            screens[0].clone()
        } else {
            draw::collage(&screens)
        };
        let path = review.join(format!("{}.png", p.name));
        if let Err(e) = std::fs::write(&path, png::encode(&img)) {
            eprintln!("specimens: {}: {e}", path.display());
            return ExitCode::from(2);
        }
        println!(
            "specimens: {} ({})",
            path.display(),
            docs::preview(screens.len())
        );
    }
    ExitCode::SUCCESS
}

fn print_card(name: &str, page: &str) -> ExitCode {
    let Some(p) = profile(name) else {
        eprintln!("specimens: no profile {name}");
        return ExitCode::from(2);
    };
    let layout = match p.layout() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("specimens: {e}");
            return ExitCode::from(2);
        }
    };
    let Some(n) = page
        .parse::<usize>()
        .ok()
        .filter(|n| (1..=layout.pages).contains(n))
    else {
        eprintln!("specimens: {name} has pages 1 to {}", layout.pages);
        return ExitCode::from(2);
    };
    out(&card::page(p, &layout, n - 1))
}

/// `text` on one line of tab-separated output: each tab and line break a
/// space.
fn field(text: &str) -> String {
    text.replace(['\t', '\n', '\r'], " ")
}

/// Writes `bytes` to standard output.
fn out(bytes: &[u8]) -> ExitCode {
    match std::io::stdout().write_all(bytes) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("specimens: {e}");
            ExitCode::from(2)
        }
    }
}

/// A number of cells, rows or screens, from 1.
fn count(text: &str, what: &str) -> Result<usize, ExitCode> {
    text.parse::<usize>()
        .ok()
        .filter(|&n| n > 0)
        .ok_or_else(|| {
            eprintln!("specimens: {what} is a number above 0, not {text:?}");
            ExitCode::from(2)
        })
}

/// The facts after a label: names and values in turn.
fn facts(args: &[String]) -> Result<Vec<(String, String)>, ExitCode> {
    if !args.len().is_multiple_of(2) {
        eprintln!("specimens: each fact is a name and a value");
        return Err(ExitCode::from(2));
    }
    Ok(args
        .chunks(2)
        .map(|f| (f[0].clone(), f[1].clone()))
        .collect())
}

/// The card's layout on a grid `cols` by `rows`, or why it has none.
fn layout(cols: &str, rows: &str) -> Result<Layout, ExitCode> {
    let (c, r) = (count(cols, "COLS")?, count(rows, "ROWS")?);
    Layout::new(c, r).ok_or_else(|| {
        eprintln!(
            "specimens: the card's test cases do not fit a grid of {c}x{r}: it needs {} columns, and rows for its tallest test case",
            card::COLS
        );
        ExitCode::FAILURE
    })
}

/// Each test case's id, title, expected result, what a failure looks
/// like and the VT review's font sets among the configurations it narrows
/// to ([`card::vt_font_sets`]), one a line: the card's test cases in the
/// card's order, then the others that name a font set of the VT review in
/// the repository's order.
fn questions(frits: &Path) -> ExitCode {
    let mut text = String::new();
    // a test case that narrows its configurations to none of the VT
    // review's font sets is not asked
    let narrowed = vtium_testcases::cases()
        .iter()
        .filter(|c| !card::on_card(c) && !card::vt_font_sets(c, frits).is_empty());
    for case in card::cases().iter().chain(narrowed) {
        let narrowed = card::vt_font_sets(case, frits).join(",");
        text.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\n",
            field(&case.id),
            field(&case.title),
            field(&case.expected),
            field(&case.fail),
            field(&narrowed)
        ));
    }
    out(text.as_bytes())
}

/// Test case `id` alone below `top` rows ([`card::alone`]).
fn one_case(id: &str, top: &str) -> ExitCode {
    let Some(case) = vtium_testcases::cases().iter().find(|c| c.id == id) else {
        eprintln!("specimens: the test repository has no test case {id:?}");
        return ExitCode::from(2);
    };
    let Ok(top) = top.parse::<usize>() else {
        eprintln!("specimens: TOP is a number of rows, not {top:?}");
        return ExitCode::from(2);
    };
    out(&card::alone(case, top))
}

/// The screen that shows each test case on a grid `cols` by `rows`, and
/// the test case's id, one a line, in the card's order.
fn screens(cols: &str, rows: &str) -> ExitCode {
    let layout = match layout(cols, rows) {
        Ok(l) => l,
        Err(code) => return code,
    };
    let mut text = String::new();
    for page in 0..layout.pages {
        for placed in layout.placed(page) {
            let id = &vtium_testcases::cases()[placed.case].id;
            text.push_str(&format!("{}\t{}\n", page + 1, field(id)));
        }
    }
    out(text.as_bytes())
}

/// Screen `screen` of the card on a grid `cols` by `rows`, below `top`
/// rows, the first screen's title card naming `head`'s label and facts.
fn screen(cols: &str, rows: &str, screen: &str, top: &str, head: &[String]) -> ExitCode {
    let layout = match layout(cols, rows) {
        Ok(l) => l,
        Err(code) => return code,
    };
    let Some(n) = screen
        .parse::<usize>()
        .ok()
        .filter(|n| (1..=layout.pages).contains(n))
    else {
        eprintln!(
            "specimens: the card has screens 1 to {} on this grid",
            layout.pages
        );
        return ExitCode::from(2);
    };
    let Ok(top) = top.parse::<usize>() else {
        eprintln!("specimens: TOP is a number of rows, not {top:?}");
        return ExitCode::from(2);
    };
    let (label, rest) = head
        .split_first()
        .map_or(("", &[][..]), |(l, r)| (l.as_str(), r));
    let facts = match facts(rest) {
        Ok(f) => f,
        Err(code) => return code,
    };
    let head = Head {
        label: label.to_owned(),
        facts,
    };
    out(&card::page_at(&head, &layout, n - 1, top))
}

/// The title card `width` columns wide, one row a line.
fn title_card(width: &str, title: &str, label: &str, args: &[String]) -> ExitCode {
    let width = match count(width, "WIDTH") {
        Ok(w) => w,
        Err(code) => return code,
    };
    let facts = match facts(args) {
        Ok(f) => f,
        Err(code) => return code,
    };
    let mut text = String::new();
    for row in title::card(width, title, label, &facts) {
        text.push_str(&row);
        text.push('\n');
    }
    out(text.as_bytes())
}

/// The bytes of the one run view of the test cases `ids` on a grid `cols`
/// by `rows`, once it is checked.
fn print_run_view(cols: &str, rows: &str, ids: &[String]) -> ExitCode {
    let (c, r) = match (count(cols, "COLS"), count(rows, "ROWS")) {
        (Ok(c), Ok(r)) => (c, r),
        (Err(code), _) | (_, Err(code)) => return code,
    };
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    let view = match RunView::new(&ids, c, r) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("specimens: {e}");
            return ExitCode::FAILURE;
        }
    };
    if view.screens() != 1 {
        eprintln!(
            "specimens: these test cases take {} run views on a grid of {c}x{r}, and run-view prints one; an isolated test case runs alone",
            view.screens()
        );
        return ExitCode::FAILURE;
    }
    if let Err(e) = view.check(0) {
        eprintln!("specimens: {e}");
        return ExitCode::FAILURE;
    }
    out(&view.bytes(0))
}
