//! Drawing a page: its bytes through `vtium-term`, one frame through
//! `vtium-render` into a canvas in memory, as tier 2 draws its screens.

use std::sync::Arc;

use vtium::font::DisplayFace;
use vtium_font::set::own::OwnFace;
use vtium_font::set::{Set, SetFace};
use vtium_font::sprite::Range;
use vtium_font::{Cell, Decorations, Face, Font, Glyph, RangeCoverage, SpritePolicy, Style};
use vtium_render::{Canvas, Config, DrawState, Renderer};
use vtium_term::images::{Kitty, Sixel, Switches};
use vtium_term::{Age, ImageString, Terminal, WidthMethod};

use crate::profiles::{Glyphs, Layout, Profile};
use crate::{bars, card};

/// An image, 8-bit RGB, rows top to bottom.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Image({}x{})", self.width, self.height)
    }
}

impl Image {
    /// An image `width` by `height` filled with `rgb`.
    pub fn filled(width: u32, height: u32, rgb: [u8; 3]) -> Image {
        let n = width as usize * height as usize;
        Image {
            width,
            height,
            rgb: rgb.repeat(n),
        }
    }

    /// Copies `src` in with its top left at `x`, `y`; it must fit.
    pub fn blit(&mut self, src: &Image, x: u32, y: u32) {
        let (w, sw) = (self.width as usize * 3, src.width as usize * 3);
        for row in 0..src.height as usize {
            let at = (y as usize + row) * w + x as usize * 3;
            self.rgb[at..at + sw].copy_from_slice(&src.rgb[row * sw..(row + 1) * sw]);
        }
    }
}

/// What the profiles draw from beyond the built-in font: the default set's
/// glyphs, as a default install has it, at each cell a profile draws it
/// in, the desktop frit's at each outline profile's cell, and the tiny5
/// frit's at its own, each or why the caller does not have them
/// (`crate::fonts`).
pub struct Sources {
    pub default: Generated,
    pub desktop: Generated,
    pub tiny5: Generated,
}

/// A frit's glyphs at each cell, or why the caller does not have them.
pub type Generated = Result<Vec<CellGlyphs>, Absent>;

/// A frit's glyphs at one cell, as the console's store holds them once the
/// helper has answered: the set of every character the frit gives, as its
/// fill draws them, and, for each style a cluster shows in on the card,
/// the set of those clusters drawn whole, as the helper answers the
/// console's asks for them (ADR-1200 D21), with the part of a cluster the
/// font draws where it lacks a mark of the cluster (ADR-1200 D22 step 3).
/// It keeps the frit, as its name and text, and the codepoints the set
/// maps, so a profile can hold them in the console's own store.
#[derive(Clone, Debug)]
pub struct CellGlyphs {
    pub cell: Cell,
    pub set: Arc<Set>,
    pub clusters: Vec<(Style, Arc<Set>)>,
    pub frit: (String, String),
    pub codepoints: Vec<u32>,
}

/// Why a caller does not have a frit's glyphs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Absent {
    /// The caller tried to generate them and could not, and says why: a
    /// pinned font is missing, or the engine refused the frit.
    Failed(String),
    /// The caller does not generate them, and names the other job that
    /// draws and judges the profiles drawn from them. `cargo test` names
    /// `make specimens-check` in CI this way.
    JudgedBy(&'static str),
}

impl std::fmt::Display for Absent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Absent::Failed(why) => f.write_str(why),
            Absent::JudgedBy(judge) => write!(f, "not drawn here; {judge} draws and judges it"),
        }
    }
}

impl Sources {
    /// The generated glyphs `glyphs` draws from, if it draws from any.
    fn generated(&self, glyphs: Glyphs) -> Option<&Generated> {
        match glyphs {
            Glyphs::Builtin { .. } => None,
            Glyphs::Default { .. } => Some(&self.default),
            Glyphs::Desktop { .. } => Some(&self.desktop),
            Glyphs::Tiny5 { .. } => Some(&self.tiny5),
        }
    }
}

/// Why `profile` cannot be drawn here, if it cannot: the caller does not
/// have the set it needs. `crate::check` decides whether that skip fails.
pub fn skipped<'a>(profile: &Profile, sources: &'a Sources) -> Option<&'a Absent> {
    match sources.generated(profile.glyphs) {
        Some(Err(why)) => Some(why),
        _ => None,
    }
}

/// The font `profile` draws with.
pub fn font(profile: &Profile, sources: &Sources) -> Result<Font<CardFace>, String> {
    match profile.glyphs {
        // the built-in font at the strike that fits the profile's cell,
        // which draws a hollow box for each character it lacks
        Glyphs::Builtin { .. } => {
            let (width, height) = profile.cell;
            let own = vtium_font::set::own::face(Cell { width, height })
                .ok_or("the built-in font has no strike for the cell")?;
            Ok(Font::new(CardFace {
                base: own.set_face().clone(),
                clusters: Vec::new(),
                console: None,
                own: Some(own),
            }))
        }
        glyphs @ (Glyphs::Default { .. } | Glyphs::Desktop { .. } | Glyphs::Tiny5 { .. }) => {
            let (width, height) = profile.cell;
            let sets = sources
                .generated(glyphs)
                .ok_or("no generated glyphs")?
                .as_ref()
                .map_err(Absent::to_string)?;
            let at = sets
                .iter()
                .find(|g| g.cell == Cell { width, height })
                .ok_or_else(|| {
                    format!(
                        "the {} frit has no glyphs at {width}x{height}",
                        glyphs.set()
                    )
                })?;
            let height = profile.glyphs.height();
            let mut clusters = Vec::new();
            for (style, set) in &at.clusters {
                let face = SetFace::new(Arc::clone(set), height).ok_or_else(|| {
                    format!("the {} frit's clusters have no strikes", glyphs.set())
                })?;
                clusters.push((*style, face));
            }
            let base = SetFace::new(Arc::clone(&at.set), height)
                .ok_or_else(|| format!("the set {} has no strikes", glyphs.set()))?;
            // an outline frit's clusters draw through the console's own
            // face over the store it holds
            let console = match glyphs {
                Glyphs::Default { .. } | Glyphs::Desktop { .. } => {
                    Some(std::rc::Rc::new(console_face(at, height)?))
                }
                _ => None,
            };
            Ok(Font::new(CardFace {
                base,
                clusters,
                console,
                own: None,
            }))
        }
    }
}

/// The face the console draws an outline frit through at `height`, its
/// store holding `at`'s glyphs as the helper's answers bring them: every
/// character the frit gives, and in each style the clusters drawn whole
/// and the parts of them the font draws (ADR-1200 D22 step 3). It draws
/// what the frit lacks in the console's built-in font, as the console
/// does.
pub fn console_face(at: &CellGlyphs, height: u32) -> Result<DisplayFace, String> {
    use vtium::font::Chosen;
    use vtium::helper::{FritText, OwnCell};
    use vtium_font::Variant;
    use vtium_font::spacing::SpacedCell;
    let (name, text) = &at.frit;
    let mut chosen = Chosen::frit(
        FritText {
            name: name.clone(),
            text: text.clone(),
        },
        false,
        None,
    )?;
    chosen.set_own_cell(OwnCell::Outline(at.cell), false);
    let Chosen::Frit { generated, .. } = &chosen else {
        return Err(format!("the frit {name} is not taken as a frit"));
    };
    {
        let mut store = vtium::deferred::lock(generated);
        let cell = SpacedCell::plain(at.cell);
        let mut runs: Vec<(u32, u32)> = Vec::new();
        for &c in &at.codepoints {
            match runs.last_mut() {
                Some((first, n)) if first.checked_add(*n) == Some(c) => *n += 1,
                _ => runs.push((c, 1)),
            }
        }
        let sets = core::iter::once((Variant::default(), &at.set, runs.as_slice())).chain(
            at.clusters.iter().map(|(style, set)| {
                let variant = Variant {
                    style: *style,
                    ..Variant::default()
                };
                (variant, set, &[][..])
            }),
        );
        for (variant, set, runs) in sets {
            if let Some(fresh) = store.fresh((cell, variant), Arc::clone(set), runs, 1) {
                store.add(fresh);
            }
        }
    }
    chosen
        .face(height, LOCALE)
        .ok_or_else(|| format!("the frit {name} has no face at {height} pixels"))
}

/// The locale the specimens draw in, whose built-in font the console takes.
const LOCALE: &str = "C";

/// The face a profile draws through, as the console's store answers for
/// a frit (ADR-1200 D22): a cluster of more than one character from the
/// glyph the helper drew for it whole, where it drew one in the cell's
/// style, and everything else from the set of single characters. A cluster
/// the helper drew nothing for is drawn by the console's own face from its
/// characters' glyphs ([`vtium::deferred::DeferredFace`]): a letter with
/// its marks over it and its spacing marks beside it (ADR-1302 D14), and a
/// joined Arabic letter by the presentation form of its joined form
/// (ADR-1004 D6). A built-in set has no clusters.
#[derive(Clone)]
pub struct CardFace {
    base: SetFace,
    clusters: Vec<(Style, SetFace)>,
    /// The console's own face over its store, for an outline frit
    /// ([`console_face`]): a cluster of more than one character draws
    /// through it.
    console: Option<std::rc::Rc<DisplayFace>>,
    /// The built-in font, for a profile that draws it: it draws each single
    /// character, a hollow box among them for each character it lacks.
    own: Option<OwnFace>,
}

impl std::fmt::Debug for CardFace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CardFace")
            .field("base", &self.base)
            .field("clusters", &self.clusters)
            .field("console", &self.console.is_some())
            .finish()
    }
}

impl CardFace {
    /// `cluster`'s glyph as the console draws a cluster the helper drew
    /// nothing whole for: through its own face, over a store that holds
    /// nothing, with the set of single characters as its built-in font.
    fn parts(&self, cluster: &[char], style: Style, cells: u32) -> Option<Glyph> {
        let face = vtium::deferred::DeferredFace::new(
            Box::new(self.base.clone()),
            self.base.cell(),
            self.base.size_step(),
            vtium::deferred::Shared::default(),
        );
        face.draw_cells(cluster, style, cells)
    }

    /// The glyph the helper drew whole for `cluster` in `style`, if any.
    fn whole(&self, cluster: &[char], style: Style) -> Option<Glyph> {
        if cluster.len() < 2 {
            return None;
        }
        self.clusters
            .iter()
            .filter(|(s, _)| *s == style)
            .find_map(|(_, face)| face.cluster(cluster, style))
    }
}

impl Face for CardFace {
    fn cell(&self) -> Cell {
        self.base.cell()
    }

    fn size_step(&self) -> u32 {
        self.base.size_step()
    }

    fn has_glyph(&self, c: char) -> bool {
        match &self.own {
            Some(own) => own.has_glyph(c),
            None => self.base.has_glyph(c),
        }
    }

    fn coverage(&self, range: Range) -> RangeCoverage {
        self.base.coverage(range)
    }

    fn sprite_policy(&self) -> SpritePolicy {
        self.base.sprite_policy()
    }

    fn draw(&self, cluster: &[char], style: Style) -> Option<Glyph> {
        self.draw_cells(cluster, style, 1)
    }

    fn draw_cells(&self, cluster: &[char], style: Style, cells: u32) -> Option<Glyph> {
        match (cluster, &self.console) {
            ([c], Some(console)) if !self.base.has_glyph(*c) => {
                console.draw_cells(cluster, style, cells)
            }
            ([_] | [], _) => match &self.own {
                Some(own) => own.draw_cells(cluster, style, cells),
                None => self.base.draw(cluster, style),
            },
            (_, Some(console)) => console.draw_cells(cluster, style, cells),
            (_, None) => self
                .whole(cluster, style)
                .or_else(|| self.parts(cluster, style, cells)),
        }
    }

    fn last_resort(&self, style: Style) -> Option<Glyph> {
        self.base.last_resort(style)
    }

    fn decorations(&self) -> Decorations {
        self.base.decorations()
    }

    fn script_decorations(&self, script: vtium_font::Script) -> Decorations {
        self.base.script_decorations(script)
    }

    fn scale(&self) -> u32 {
        self.base.scale()
    }

    // the helper draws a frit's glyphs at the profile's cell, at scale 1,
    // so a cluster's glyph is already unscaled
    fn draw_unscaled(&self, cluster: &[char], style: Style) -> Option<Glyph> {
        match (cluster, &self.console) {
            ([c], Some(console)) if !self.base.has_glyph(*c) => console.draw(cluster, style),
            ([_] | [], _) => match &self.own {
                Some(own) => own.draw_unscaled(cluster, style),
                None => self.base.draw_unscaled(cluster, style),
            },
            (_, Some(console)) => console.draw(cluster, style),
            (_, None) => self
                .whole(cluster, style)
                .or_else(|| self.parts(cluster, style, 1)),
        }
    }

    fn last_resort_unscaled(&self, style: Style) -> Option<Glyph> {
        self.base.last_resort_unscaled(style)
    }
}

/// A style and the clusters, as scalar values, the card shows in it.
pub type StyleClusters = (Style, Vec<Vec<u32>>);

/// The clusters of more than one character that the card shows on the
/// pages of `profiles`, in each style a cell draws its glyph in, as the
/// console reads what a display shows to ask the helper for it
/// ([`vtium::deferred::read_shown`]), the keys of joined Arabic letters
/// among them: each style once, its clusters sorted and once, as scalar
/// values.
pub fn clusters_shown(profiles: &[&Profile]) -> Result<Vec<StyleClusters>, String> {
    let mut shown: Vec<vtium::deferred::Shown> = Vec::new();
    for profile in profiles {
        let layout = profile.layout()?;
        for page in 0..layout.pages {
            let term = terminal(&layout, &card::page(profile, &layout, page))?;
            let frame = term.screen().frame(term.palette(), Age::NEVER);
            vtium::deferred::read_shown(&frame, &mut shown, false);
        }
    }
    vtium::deferred::settle(&mut shown);
    let mut all: Vec<StyleClusters> = shown
        .into_iter()
        // A specimen draws the normal glyphs of each style, so it asks for
        // the baseline variants alone (ADR-1202 D11).
        .filter(|one| {
            one.variant.script == vtium_font::Script::Baseline && !one.clusters.is_empty()
        })
        .map(|one| {
            let keys = one
                .clusters
                .iter()
                .map(|k| k.iter().map(|&c| u32::from(c)).collect())
                .collect();
            (one.variant.style, keys)
        })
        .collect();
    all.sort_by_key(|(s, _)| (s.bold, s.italic));
    Ok(all)
}

/// A terminal of `layout`'s grid that has taken `bytes`, as a host starts
/// one: the Unicode width method, what RIS returns to, and sixel and kitty
/// graphics on, their pictures made in cells of 8x16 pixels.
pub fn terminal(layout: &Layout, bytes: &[u8]) -> Result<Terminal, String> {
    terminal_in(layout, (8, 16), bytes)
}

/// A terminal as [`terminal`] starts one, its pictures made in cells of
/// `cell` pixels, as the console makes them in its font's cell. The card's
/// kitty test cases send raw pixels, which the terminal decodes itself; a
/// picture that needs the image helper is not on the card.
pub fn terminal_in(layout: &Layout, cell: (u32, u32), bytes: &[u8]) -> Result<Terminal, String> {
    start(layout.cols, layout.rows, cell, bytes)
}

/// A terminal of a grid `cols` by `rows` that has taken `bytes`, as
/// [`terminal`] starts one. A run view draws on it.
pub fn grid_terminal(cols: usize, rows: usize, bytes: &[u8]) -> Result<Terminal, String> {
    start(cols, rows, (8, 16), bytes)
}

/// A terminal of a grid `cols` by `rows`, its pictures made in cells of
/// `cell` pixels, that has taken `bytes`, as [`terminal`] starts one.
fn start(cols: usize, rows: usize, cell: (u32, u32), bytes: &[u8]) -> Result<Terminal, String> {
    let mut term = Terminal::new(cols, rows, 0);
    term.set_default_width_method(WidthMethod::Unicode);
    term.screen_mut().set_width_method(WidthMethod::Unicode);
    term.screen_mut().set_image_limit(1 << 26);
    term.set_image_switches(Switches {
        sixel: true,
        kitty: true,
        iterm2: false,
    });
    term.set_image_handler(ImageString::Sixel, Some(Box::new(Sixel::default())));
    term.set_image_handler(ImageString::Kitty, Some(Box::new(Kitty::default())));
    term.screen_mut()
        .set_image_cell(cell.0, cell.1)
        .map_err(|e| format!("the picture cell {}x{}: {e:?}", cell.0, cell.1))?;
    let mut rest = bytes;
    while !rest.is_empty() {
        let taken = term.input(rest);
        let replies = term.take_replies();
        if taken == 0 && replies.is_empty() {
            return Err("the terminal stopped taking input".to_owned());
        }
        rest = &rest[taken..];
    }
    Ok(term)
}

/// Each page of the card on `profile`'s display, then the message bars'
/// screens ([`bars`]).
pub fn screens(profile: &Profile, sources: &Sources) -> Result<Vec<Image>, String> {
    let cell = font(profile, sources)?.cell();
    if (cell.width, cell.height) != profile.cell {
        return Err(format!(
            "{}: the set draws {}x{} cells, the table says {}x{}",
            profile.name, cell.width, cell.height, profile.cell.0, profile.cell.1
        ));
    }
    let layout = profile.layout()?;
    (0..layout.pages)
        .map(|page| {
            let bytes = card::page(profile, &layout, page);
            let term = terminal_in(&layout, profile.cell, &bytes)?;
            let mut canvas = Canvas::new(profile.width, profile.height, 0);
            let config = Config {
                depth: profile.display,
                ..Config::default()
            };
            let mut r = Renderer::new(
                font(profile, sources)?,
                profile.width,
                profile.height,
                config,
            );
            let state = DrawState {
                background: term.blank_background(),
                ..DrawState::default()
            };
            let frame = term.screen().frame(term.palette(), Age::NEVER);
            r.draw(&frame, &mut canvas, 0, &state);
            Ok(image(profile, canvas.pixels()))
        })
        .chain(
            bars::screens(profile, sources)
                .map(|bars| bars.iter().map(|b| image(profile, b)).collect::<Vec<_>>())
                .map_or_else(|e| vec![Err(e)], |v| v.into_iter().map(Ok).collect()),
        )
        .collect()
}

/// `profile`'s display of XRGB `pixels` as an image, through its panel's
/// conversion if it has one.
fn image(profile: &Profile, pixels: &[u32]) -> Image {
    let rgb = pixels
        .iter()
        .flat_map(|&p| {
            let rgb = [(p >> 16) as u8, (p >> 8) as u8, p as u8];
            match profile.panel {
                Some(panel) => [panel.show(rgb); 3],
                None => rgb,
            }
        })
        .collect();
    Image {
        width: profile.width,
        height: profile.height,
        rgb,
    }
}

/// The space between screens in a collage and round its edge, in pixels.
const GAP: u32 = 16;

/// The collage's gray, behind and between the screens.
const COLLAGE_GRAY: [u8; 3] = [0x40, 0x40, 0x40];

/// `screens`, all one size, in rows of as many as make the collage nearest
/// square, in order, on gray.
pub fn collage(screens: &[Image]) -> Image {
    let n = screens.len() as u32;
    let across = (1..=n).find(|a| a * a >= n).unwrap_or(1);
    let down = n.div_ceil(across);
    let (w, h) = (screens[0].width, screens[0].height);
    let mut out = Image::filled(
        across * (w + GAP) + GAP,
        down * (h + GAP) + GAP,
        COLLAGE_GRAY,
    );
    for (i, s) in screens.iter().enumerate() {
        let i = i as u32;
        out.blit(
            s,
            GAP + (i % across) * (w + GAP),
            GAP + (i / across) * (h + GAP),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::COLS;
    use crate::profiles::PROFILES;
    use vtium_term::Glyph;

    /// The text of each cell of `term`'s screen, a wide cell's second
    /// column empty.
    fn cells(term: &Terminal) -> Vec<Vec<String>> {
        let frame = term.screen().frame(term.palette(), Age::NEVER);
        (0..frame.rows())
            .map(|row| {
                (0..frame.cols())
                    .map(|col| match frame.cell(row, col).map(|c| c.glyph) {
                        Some(Glyph::Char(c)) => c.to_string(),
                        Some(Glyph::Cluster(s)) => s.to_owned(),
                        _ => String::new(),
                    })
                    .collect()
            })
            .collect()
    }

    /// A set at an 8x16 cell in `style`: each of `chars` mapped to an R8
    /// glyph one cell wide of `shade`, and each of `clusters` to a glyph
    /// two cells wide of `shade` plus 1.
    fn set(style: Style, shade: u8, chars: &[char], clusters: &[&[char]]) -> SetFace {
        use vtium_font::Width;
        use vtium_font::set::{PixelFormat, SetBuilder, StrikeBuilder};
        let cell = Cell {
            width: 8,
            height: 16,
        };
        let mut strike = StrikeBuilder::new(PixelFormat::R8, cell, style);
        let one = strike.glyph(Width::Narrow, vec![shade; 8 * 16]);
        for &c in chars {
            strike.map(c, one);
        }
        let two = strike.glyph(Width::Wide, vec![shade + 1; 16 * 16]);
        for key in clusters {
            strike.cluster(key, two);
        }
        let bytes = SetBuilder::new("t").strike(strike).write().unwrap();
        SetFace::new(Arc::new(Set::from_bytes(bytes).unwrap()), 16).unwrap()
    }

    // ADR-1200 D22: a profile's face draws a cluster from the glyph the
    // helper drew for it whole in the cell's style, as the console's store
    // does, and a cluster the helper drew nothing for, or one in a style it
    // was not asked in, as its first character
    #[test]
    fn a_cluster_draws_whole_where_the_helper_drew_it() {
        let regular = Style::default();
        let bold = Style {
            bold: true,
            italic: false,
        };
        let vs16 = ['\u{2764}', '\u{fe0f}'];
        let vs15 = ['\u{2764}', '\u{fe0e}'];
        let face = CardFace {
            base: set(regular, 10, &['\u{2764}'], &[]),
            clusters: vec![(regular, set(regular, 20, &[], &[&vs16]))],
            console: None,
            own: None,
        };
        let shade = |g: vtium_font::Glyph| (g.width(), g.pixels()[0]);
        assert_eq!(face.draw(&vs16, regular).map(shade), Some((16, 21)));
        assert_eq!(face.draw(&vs15, regular).map(shade), Some((8, 10)));
        assert_eq!(face.draw(&['\u{2764}'], regular).map(shade), Some((8, 10)));
        assert_eq!(face.draw(&vs16, bold).map(|g| g.width()), Some(8));
        assert_eq!(
            face.draw_unscaled(&vs16, regular).map(shade),
            Some((16, 21))
        );
    }

    // ADR-1200 D22 step 3, as the console draws it: an outline frit that
    // lacks the diaeresis below draws o with tilde and diaeresis below by
    // the part the helper sends, o with the tilde where the font puts it,
    // and lays the diaeresis below over it from the built-in font. The
    // tilde of the part is all in the drawing, where a tilde drawn alone
    // and laid over o lands elsewhere
    #[test]
    fn a_cluster_with_a_part_draws_the_part_where_the_font_puts_it() {
        use vtium_testfont::ttf;
        let mut font = ttf::test_mono();
        let first = u16::try_from(font.glyphs.len()).unwrap();
        font.glyphs.push(ttf::Glyph::rect(600, 100, 0, 500, 500));
        font.glyphs.push(ttf::Glyph::rect(0, -450, 600, -150, 700));
        font.cmap.push((0x6f, first));
        font.cmap.push((0x303, first + 1));
        font.cmap.sort_unstable();
        let dir = std::env::temp_dir().join(format!("vtium-specimens-part-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("o.ttf");
        std::fs::write(&path, font.build()).unwrap();
        let text = format!("source=outline:{}\n", path.display());
        let cell = Cell {
            width: 12,
            height: 20,
        };
        let cluster = ['o', '\u{303}', '\u{324}'];
        let keys: Vec<u32> = cluster.iter().map(|&c| u32::from(c)).collect();
        let sets =
            crate::fonts::generate("t", &text, &dir, &[cell], &[(Style::default(), vec![keys])])
                .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let at = &sets[0];
        let part_face = SetFace::new(Arc::clone(&at.clusters[0].1), 20).unwrap();
        let part = part_face
            .cluster(&['o', '\u{303}'], Style::default())
            .expect("the helper sends the part");
        let face = CardFace {
            base: SetFace::new(Arc::clone(&at.set), 20).unwrap(),
            clusters: vec![(Style::default(), part_face)],
            console: Some(std::rc::Rc::new(console_face(at, 20).unwrap())),
            own: None,
        };
        let drawn = face.draw(&cluster, Style::default()).unwrap();
        assert_eq!(drawn.width(), part.width());
        let inked = |g: &vtium_font::Glyph, x: u32, y: u32| g.pixel(x, y).is_some_and(|p| p[0] > 0);
        for y in 0..part.height() {
            for x in 0..part.width() {
                if inked(&part, x, y) {
                    assert!(inked(&drawn, x, y), "the part's ink at {x},{y}");
                }
            }
        }
    }

    // The desktop profiles' card shows the heart suit with VS16 and a flag, which
    // the helper is asked for whole, and no cluster of one character
    #[test]
    fn the_card_asks_for_its_clusters_whole() {
        let profiles: Vec<&Profile> = PROFILES
            .iter()
            .filter(|p| matches!(p.glyphs, crate::profiles::Glyphs::Desktop { .. }))
            .collect();
        assert!(!profiles.is_empty());
        let shown = clusters_shown(&profiles).unwrap();
        let regular = &shown
            .iter()
            .find(|(s, _)| *s == Style::default())
            .unwrap()
            .1;
        assert!(regular.contains(&vec![0x2665, 0xfe0f]), "{regular:x?}");
        assert!(regular.contains(&vec![0x1f1fa, 0x1f1f8]), "{regular:x?}");
        assert!(
            shown
                .iter()
                .all(|(_, keys)| keys.iter().all(|k| k.len() > 1))
        );
    }

    /// The grids the card is laid on in these tests: each profile's, and
    /// the grids of the VT review's walk on an 80x25 terminal and others,
    /// some holding one column of test cases and some several.
    fn grids() -> Vec<(&'static Profile, Layout)> {
        let mut out: Vec<(&Profile, Layout)> =
            PROFILES.iter().map(|p| (p, p.layout().unwrap())).collect();
        for (cols, rows) in [(80, 19), (80, 22), (53, 26), (120, 20), (100, 50)] {
            out.push((&PROFILES[1], Layout::new(cols, rows).unwrap()));
        }
        out
    }

    // Each test case that shares pages draws the same cells wherever a
    // page puts it as on a terminal of its own, 40 columns wide, its title
    // on the first row and its fixture below: on each profile's grid and
    // the walk's, so no row overflows its test case. An isolated test case
    // may reach past its columns, so its own tests judge it.
    #[test]
    fn every_test_case_draws_the_same_cells_on_every_page() {
        let cases = vtium_testcases::cases();
        let alone = Layout::new(COLS, 30).unwrap();
        for (p, l) in grids() {
            for page in 0..l.pages {
                let placed = cells(&terminal(&l, &card::page(p, &l, page)).unwrap());
                for at in l.placed(page) {
                    let c = &cases[at.case];
                    if c.isolated.is_some() {
                        continue;
                    }
                    let own = [
                        format!("\x1b[1;1H\x1b[33m{}\x1b[m", c.title).into_bytes(),
                        c.fixture.placed(1, 0),
                    ]
                    .concat();
                    let own = cells(&terminal(&alone, &own).unwrap());
                    for row in 0..=c.size.rows {
                        assert_eq!(
                            placed[at.top + row][at.left..at.left + COLS],
                            own[row][..],
                            "{} {}x{} {} row {row}",
                            p.name,
                            l.cols,
                            l.rows,
                            c.id
                        );
                    }
                }
            }
        }
    }

    // The wide characters at the grid's right edge, a test case drawn with
    // its last column on the grid's last: placed in the last two columns,
    // it fits; typed after dots that leave two columns, it fits; typed
    // where only the last column is left, it wraps whole to the first
    // column of the row below, and the last column stays blank.
    #[test]
    fn the_wide_characters_at_the_margin_fit_or_wrap_whole() {
        let cases = vtium_testcases::cases();
        for (p, l) in grids() {
            let (page, at) = (0..l.pages)
                .find_map(|page| {
                    l.placed(page)
                        .iter()
                        .find(|at| cases[at.case].id == "emoji/wide-margin")
                        .map(|at| (page, *at))
                })
                .expect("the wide characters at the margin");
            assert_eq!(l.placed(page).len(), 1, "{}", p.name);
            let grid = cells(&terminal(&l, &card::page(p, &l, page)).unwrap());
            let row = |n: usize| at.top + n;
            assert_eq!(grid[row(1)][l.cols - 2], "中", "{}", p.name);
            assert_eq!(grid[row(2)][l.cols - 2], "字", "{}", p.name);
            assert_eq!(grid[row(2)][l.cols - 3], "·", "{}", p.name);
            assert_eq!(grid[row(3)][l.cols - 1], "", "{}", p.name);
            assert_eq!(grid[row(3)][l.cols - 2], "·", "{}", p.name);
            assert_eq!(grid[row(4)][0], "界", "{}", p.name);
        }
    }

    // Under DECSCNM the pixels round the cell grid take what a blank cell
    // takes, not the default background (vtium/vtium#528). The built-in
    // profiles' displays hold whole cells, so this one is the 320x240
    // profile on a panel 6 pixels wider and taller than its grid.
    #[test]
    fn the_margin_takes_a_blank_cells_background_under_reverse_video() {
        let base = crate::profiles::profile("320x240").unwrap();
        let p = Profile {
            width: base.width + 6,
            height: base.height + 6,
            ..*base
        };
        let l = p.layout().unwrap();
        let page = (0..l.pages)
            .find(|&page| {
                l.placed(page)
                    .iter()
                    .any(|at| vtium_testcases::cases()[at.case].id == "screen/reverse-screen")
            })
            .expect("the reverse screen's page");
        let term = terminal(&l, &card::page(&p, &l, page)).unwrap();
        assert!(term.screen().reverse_video());
        let unused = || Err(Absent::Failed("not built in this test".to_owned()));
        let sources = Sources {
            default: unused(),
            desktop: unused(),
            tiny5: unused(),
        };
        let pictures = screens(&p, &sources).unwrap();
        let img = &pictures[page];
        let at = |x: u32, y: u32| {
            let i = ((y * img.width + x) * 3) as usize;
            [img.rgb[i], img.rgb[i + 1], img.rgb[i + 2]]
        };
        // a cell the card leaves blank, drawn plain: the last one back whose
        // pixels are all one color, as the cursor or a neighbor's glyph
        // would break that
        let frame = term.screen().frame(term.palette(), Age::NEVER);
        let (cw, ch) = p.cell;
        let want = (0..l.rows)
            .rev()
            .flat_map(|r| (0..l.cols).rev().map(move |c| (r, c)))
            .filter(|&(r, c)| {
                let cell = frame.cell(r, c).unwrap();
                matches!(cell.glyph, Glyph::Char(' ') | Glyph::Empty)
                    && cell.bg == term.blank_background()
            })
            .find_map(|(r, c)| {
                let (x, y) = (c as u32 * cw, r as u32 * ch);
                let first = at(x, y);
                let plain = (0..ch).all(|dy| (0..cw).all(|dx| at(x + dx, y + dy) == first));
                plain.then_some(first)
            })
            .expect("a blank cell drawn plain");
        assert_ne!(want, [0, 0, 0], "a blank cell under reverse video is light");
        for (x, y) in [
            (0, 0),
            (img.width - 1, 0),
            (0, img.height - 1),
            (img.width - 1, img.height - 1),
            (img.width - 1, img.height / 2),
            (img.width / 2, img.height - 1),
        ] {
            assert_eq!(at(x, y), want, "the margin at {x},{y}");
        }
    }

    #[test]
    fn a_collage_of_four_is_two_by_two_on_gray() {
        let red = Image::filled(4, 3, [255, 0, 0]);
        let c = collage(&[red.clone(), red.clone(), red.clone(), red]);
        assert_eq!((c.width, c.height), (2 * 4 + 3 * GAP, 2 * 3 + 3 * GAP));
        assert_eq!(&c.rgb[..3], &COLLAGE_GRAY);
        let at = |x: u32, y: u32| {
            let i = ((y * c.width + x) * 3) as usize;
            [c.rgb[i], c.rgb[i + 1], c.rgb[i + 2]]
        };
        assert_eq!(at(GAP, GAP), [255, 0, 0]);
        assert_eq!(at(GAP * 2 + 4, GAP * 2 + 3), [255, 0, 0]);
        assert_eq!(at(GAP + 4, GAP), COLLAGE_GRAY);
    }
}
