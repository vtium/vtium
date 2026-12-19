//! What a head's look gives it beyond its font: its palette and its
//! vtlook.
//!
//! The palette comes first. A head's palette is the one its look's
//! `palette` names, else the top level's, else `legacy`. A palette file
//! the look names that fails, or that no folder holds, leaves the head on
//! the top level's palette, and vtium logs one line for the file. The
//! palette is the head's configured palette: each console of the head
//! starts with it, and the color resets return to it.
//!
//! The vtlook a head draws with is the one its configuration names, read
//! when the head is made, or the built-in vtlook.
//!
//! A head's configuration gives `vtlook` from the head's look section,
//! else from vtium.conf's top level. With neither, or with `default`, the
//! head draws the built-in vtlook, and vtium reads no file. Otherwise
//! vtium reads the vtlook from the looks folder. When the vtlook fails to
//! read, at any line, the head draws the built-in vtlook and vtium logs
//! one line that names the first error and counts the rest. vtium does
//! not read the vtlook again until it reads its configuration again, so a
//! broken vtlook costs one read and one log line.
//!
//! A vtlook that reads cleanly has its color filters merged into one color
//! table once, when vtium reads it, and every display of the head draws
//! through that table. A table vtium cannot build puts the head on the
//! built-in vtlook, with the same kind of log line as a read that fails.
//!
//! A vtlook's spatial filters are shader files, which vtium looks up in
//! the administrator's shader folder and then the package's, through the
//! same gate as a `.cube` file: the batch must list the file and it must
//! pass the trust rule. A section whose shader file vtium cannot find or
//! read is an error of the vtlook, so the head draws the built-in vtlook.
//! On the GPU path each display joins the shaders into a chain at its own
//! size, since a shader's reach may grow with the frame, and a chain that
//! passes a cap at one display's size is an error of the vtlook for the
//! whole head. On the CPU path the head draws the color filters, and of
//! the spatial filters only the package's scanlines and mask, which read
//! only the pixel they write. vtium logs once for the head the spatial
//! filters the CPU path does not draw. That line is a note, not an error.
//!
//! A vtlook may name planned spatial filters, which vtium reads and does
//! not draw yet: a planned name with no shader file. The head draws the
//! vtlook's other filters, and vtium logs one line that names the planned
//! filters. That line is a note, not an error of the vtlook.
//!
//! Each display is checked against the vtlook's `[requires]` section. A
//! display that does not meet it draws the built-in vtlook alone, while
//! the head's other displays keep the look, and vtium logs one line that
//! names the display and the first requirement it does not meet. That is
//! not an error of the vtlook. vtium checks a display again at each
//! modeset that may change its size, refresh or depth, and each time the
//! head moves between the GPU path and the CPU path. A display that meets
//! the requirements again draws the vtlook again, with no reread.
//!
//! On the GPU path each display is also measured against its frame-rate
//! floor, the frame rate the vtlook's filters must reach on it: the
//! higher of `look-min-fps`, the head's, and the vtlook's own `min-fps`,
//! judged against the display's refresh rate. The display draws 8 frames
//! of the vtlook off screen at its size, and a display whose filters run
//! below the floor draws the built-in vtlook alone, while the head's other
//! displays keep the vtlook. vtium logs one line that names the display,
//! the measured rate and the floor. That is not an error of the vtlook.
//! vtium measures when the display joins the head, at each modeset, when
//! the head moves to the GPU path, and when a reload changes the vtlook or
//! the floor, never at each frame. A floor of `any` measures nothing, and
//! a head on the CPU path counts every floor as met.
//!
//! A build without the `filters` feature reads no vtlook. It logs once
//! for each head whose configuration names one, and draws the built-in
//! vtlook, as the build is meant to.
//!
//! References:
//! - ADR-1205 D10: a look's palette, the top level's in place of a file that fails, and the head's configured palette.
//! - ADR-1304 D5: a head's vtlook comes from its look, else the top level, else the built-in one.
//! - ADR-1304 D2: the table is built on the CPU once for each head.
//! - ADR-1304 D6: any error drops the head to the built-in vtlook, with one log line, and no retry.
//! - ADR-1304 D7: a display that does not meet the requirements draws the built-in vtlook, with one log line, and vtium checks it again when its mode, its depth or the head's path changes.
//! - ADR-1304 D10: a build without `filters` logs once and draws the built-in vtlook.
//! - ADR-1304 D12: the built-in vtlook reads no file.
//! - ADR-1304 D3, its note of 2026-11-28: a planned filter reads and does nothing, and vtium logs it once for the head, as it logs the CPU path's skip of the spatial layer.
//! - ADR-1304 D3, the maintainer's decision of 2026-11-30: the CPU path draws scanlines and the mask, the package's shaders of those names alone, and skips the other spatial filters with one log line.
//! - ADR-1304 D3 and D6: a chain whose reach or reads pass a cap at one display's size is an error of the checking stage, which drops the head to the built-in vtlook.
//! - ADR-1304 D15: the two shader folders, the administrator's first, under the trust rule and the batch.
//! - ADR-1304 D16: the frame-rate floor, the higher of the machine's and the vtlook's, the run of 8 frames when a look loads or a display changes, the fallback for one display, and its log line.

#[cfg(feature = "filters")]
use super::words;
use crate::config::{Config, keys};
use crate::term::Recolor;
use vtium_settings::vtlook;
use vtium_term::Palette;

/// The configured palette of a head whose configuration is `config`: the
/// palette its look names, else the top level's. `top` is the palette of
/// the head's first console, made from the top level's configuration, so
/// it is the top level's palette, which takes the place of a palette file
/// of the look's that fails or that no folder holds. The head's settings
/// record then gives the console the palette as the one it is configured
/// with.
pub(crate) fn palette(config: &Config, top: Palette) -> Palette {
    palette_with(config, top, &mut Config::palette_file)
}

/// [`palette`], with `file` giving a palette file's palette, or `None`
/// for one that fails or that no folder holds.
pub(crate) fn palette_with(
    config: &Config,
    top: Palette,
    file: &mut dyn FnMut(&str) -> Option<Palette>,
) -> Palette {
    config.palette_with(|| top, file)
}

impl super::Head {
    /// The head's palette, read again from `config`, the head's
    /// configuration, with `top`, the top level's palette, in place of a
    /// palette file of the look's that fails or that no folder holds. vtium
    /// calls this for every head when a login finds the batch changed, and
    /// at a reload, with `now`. When the palette differs from the one the
    /// head had, it becomes the palette each console of the head is
    /// configured with, which each takes in its settings record, and the
    /// palette of each console the head opens from now on. A console that runs no session draws in it at once, and so
    /// does every console at a reload. There each color a program set
    /// itself, one that differs from the head's old palette, keeps the
    /// program's value. At a login, a console whose session still runs
    /// keeps the colors it draws, so the batch never recolors a program
    /// under it. A console's color resets and its next session return to
    /// the new palette.
    ///
    /// References:
    /// - ADR-1205 D4, its note of 2026-11-19: an activation or a deactivation takes effect at the next login.
    /// - ADR-1205 D10: the look's palette is the head's configured palette.
    /// - ADR-1406 D4: at a reload the scheme applies at once, and a program's own colors stay.
    pub(crate) fn repalette(&mut self, config: &Config, top: Palette, now: bool) {
        let palette = config.palette_or(|| top);
        if palette == self.term_settings.palette {
            return;
        }
        self.term_settings.palette = palette;
        self.resettle(if now { Recolor::Now } else { Recolor::Later });
    }

    /// The head's configured palette: the one its look's `palette` names,
    /// else the top level's.
    pub fn palette(&self) -> &Palette {
        &self.term_settings.palette
    }
}

/// The vtlook a head draws with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Chosen {
    /// The vtlook read, `None` for the built-in one.
    #[cfg(feature = "filters")]
    pub(crate) vtlook: Option<vtlook::Vtlook>,
    /// The vtlook's color filters merged into one table, which each
    /// display's renderer takes; `None` for a vtlook with no color filter.
    #[cfg(feature = "filters")]
    pub(crate) table: Option<std::sync::Arc<vtium_render::filter::Table>>,
    /// The places, among the vtlook's spatial filters, of those the CPU
    /// path draws: the package's scanlines and mask.
    #[cfg(feature = "filters")]
    pub(crate) on_cpu: Vec<usize>,
    /// vtium has logged the spatial filters the CPU path does not draw for
    /// this vtlook, which it does once for the head.
    #[cfg(feature = "filters")]
    pub(crate) cpu_said: bool,
}

/// What a display is, as a vtlook's requirements judge it.
#[cfg(feature = "filters")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Display<'a> {
    /// The connector's name, such as DP-1.
    pub(crate) name: &'a str,
    /// The mode's width and height, in the mode's own pixels, not turned.
    pub(crate) size: (u32, u32),
    pub(crate) depth: vtlook::Depth,
    /// The density vtium sizes fonts with.
    pub(crate) dpi: u32,
    /// The head draws on the GPU path.
    pub(crate) gpu: bool,
}

#[cfg(feature = "filters")]
impl Chosen {
    /// The color table display `display` draws with: the vtlook's, when
    /// the display meets the vtlook's requirements. A display that does
    /// not draws the built-in vtlook, `None`, with the line to log, which
    /// names the display and the first requirement it does not meet.
    pub(crate) fn table_for(
        &self,
        display: &Display<'_>,
    ) -> (
        Option<std::sync::Arc<vtium_render::filter::Table>>,
        Option<String>,
    ) {
        let Some(look) = &self.vtlook else {
            return (None, None);
        };
        match unmet(&look.requires, display) {
            None => (self.table.clone(), None),
            Some(why) => {
                let line = words::vtlook_display_draws_built(&look.name, described(display), &why);
                (None, Some(line))
            }
        }
    }

    /// The line vtium logs when display `display`, which drew the built-in
    /// vtlook because it did not meet the vtlook's requirements, meets
    /// them again and draws the vtlook. `None` with no vtlook.
    pub(crate) fn met_again(&self, display: &Display<'_>) -> Option<String> {
        let look = self.vtlook.as_ref()?;
        Some(words::vtlook_display_meets_vtlooks(
            &look.name,
            described(display),
        ))
    }
}

#[cfg(feature = "filters")]
impl Chosen {
    /// The spatial filters the CPU path draws, in the vtlook's order: the
    /// package's scanlines and mask, each with the values the vtlook sets.
    /// Both read only the pixel they write, so the CPU path can draw them
    /// without a pass of its own. A shader of either name in the
    /// administrator's folder may hold other code, so the CPU path does
    /// not draw it.
    ///
    /// References:
    /// - ADR-1304 D3, the maintainer's decision of 2026-11-30: scanlines and the mask run on the CPU path, the package's shaders of those names alone.
    pub(crate) fn cpu_filters(&self) -> Vec<&vtlook::Filter> {
        let Some(look) = &self.vtlook else {
            return Vec::new();
        };
        self.on_cpu
            .iter()
            .filter_map(|&i| look.spatial.get(i))
            .collect()
    }

    /// [`Chosen::cpu_filters`] as vtium-render draws them on the CPU path,
    /// in the vtlook's order, each with the values the vtlook sets, which
    /// vtium has checked against the shader's header. A display's renderer
    /// on the CPU path takes them beside the color table.
    ///
    /// References:
    /// - ADR-1304 D3, the maintainer's decision of 2026-11-30: the CPU path runs the two in the vtlook's order, with the parameters the packaged shaders declare.
    pub(crate) fn cpu_spatial(&self) -> Vec<vtium_render::filter::CpuSpatial> {
        use vtium_render::filter::{CpuSpatial, Given};
        self.cpu_filters()
            .into_iter()
            .filter_map(|filter| {
                let values: Vec<(&str, Given)> = filter
                    .values
                    .iter()
                    .filter_map(|(name, value)| {
                        let given = match value {
                            vtlook::Value::Number(n) => Given::Number(*n),
                            vtlook::Value::Integer(n) => Given::Integer(*n),
                            vtlook::Value::Color(c) => Given::Color(*c),
                            vtlook::Value::Choice(w) => Given::Choice(w),
                            vtlook::Value::Switch(b) => Given::Switch(*b),
                            vtlook::Value::File(_) => return None,
                        };
                        Some((*name, given))
                    })
                    .collect();
                CpuSpatial::new(filter.declaration.name, &values)
            })
            .collect()
    }

    /// The line vtium logs for head `head` the first time it draws on the
    /// CPU path: the vtlook's spatial filters that the CPU path does not
    /// draw, which the head draws the vtlook without. `None` when the CPU
    /// path draws every spatial filter the vtlook names, and once the line
    /// was given for this vtlook. The CPU path's skip is the path's design,
    /// so the line is a note.
    ///
    /// References:
    /// - ADR-1304 D3: a head on the CPU path draws the color layer, skips the spatial filters it cannot draw, and logs that once for the head, naming the vtlook.
    pub(crate) fn cpu_skip(&mut self, head: &str) -> Option<String> {
        if self.cpu_said {
            return None;
        }
        let look = self.vtlook.as_ref()?;
        let drawn = self.cpu_filters();
        let skipped: Vec<&str> = look
            .spatial
            .iter()
            .filter(|f| !drawn.iter().any(|d| std::ptr::eq(*d, *f)))
            .map(|f| f.declaration.name)
            .collect();
        let (last, rest) = skipped.split_last()?;
        let said = if rest.is_empty() {
            words::cpu_path_does_draw(last, head)
        } else {
            words::cpu_path_does_draw_2(rest.join(", "), last, head)
        };
        self.cpu_said = true;
        Some(words::vtlook_said(&look.name, look.file.display(), &said))
    }
}

/// The places, among `look`'s spatial filters, of those the CPU path
/// draws: scanlines and mask whose shader file lies in `package`, the
/// package's shader folder.
#[cfg(feature = "filters")]
pub(crate) fn drawn_on_cpu(look: &vtlook::Vtlook, package: &std::path::Path) -> Vec<usize> {
    const ON_CPU: [&str; 2] = ["scanlines", "mask"];
    look.spatial
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            ON_CPU.contains(&f.declaration.name)
                && f.shader
                    .as_ref()
                    .is_some_and(|s| s.file.parent() == Some(package))
        })
        .map(|(i, _)| i)
        .collect()
}

#[cfg(all(feature = "filters", feature = "gpu"))]
impl Chosen {
    /// The chain of spatial filters a display on the GPU path draws with,
    /// built at the size of its upright frame, `width` by `height`.
    /// `Spatial::None` for the built-in vtlook. A chain vtium cannot build
    /// at that size is an error of the vtlook's checking stage, which `Err`
    /// reports as the vtlook reader reports its errors.
    ///
    /// vtium-gpu's `chain` builds the pieces of shaders in vtium's own
    /// dialect, each with its reach at that size. A shader in Ghostty's
    /// dialect is a piece of its own, which holds the author's file as it
    /// was read: the render thread translates it at each set-up of the
    /// display's pipeline, once the GPU's desktop context says which
    /// version it compiles, and keeps no translation.
    ///
    /// References:
    /// - ADR-1304 D3: the reach is worked out for each display when vtium sets that display's pipeline up.
    /// - ADR-1304 D6: a chain past a cap at the size of one of the head's displays is an error of the checking stage.
    /// - ADR-1304 D20: a shader in Ghostty's dialect loads as its author wrote it, runs as a pass of its own, and is translated at every load with no cache of translations.
    pub(crate) fn chain_at(
        &self,
        width: u32,
        height: u32,
    ) -> Result<vtium_render::gpu::Spatial, vtlook::Failure> {
        use vtium_render::gpu::{Chain, Piece, Spatial};
        let Some(look) = &self.vtlook else {
            return Ok(Spatial::None);
        };
        let ghostty = |f: &vtlook::Filter| {
            f.shader
                .as_ref()
                .is_some_and(|s| s.dialect == vtlook::Dialect::Ghostty)
        };
        if !look.spatial.iter().any(ghostty) {
            return vtium_gpu::chain(look, width, height);
        }
        // vtium-gpu builds the pieces in vtium's own dialect, which keep
        // their order among the Ghostty pieces below
        let mut own = look.clone();
        for filter in &mut own.spatial {
            if ghostty(filter) {
                filter.shader = None;
            }
        }
        let own = vtium_gpu::chain(&own, width, height)?;
        let mut own = match &own {
            Spatial::Chain(c) => c.pieces(),
            _ => &[],
        }
        .iter()
        .cloned();
        let refused = |e: vtium_render::gpu::Refused| vtlook::Failure {
            reports: vec![vtlook::Report {
                vtlook: look.name.clone(),
                file: look.file.clone(),
                line: None,
                part: None,
                stage: vtlook::Stage::Checking,
                message: words::chain_refused_at(width, height, &e),
            }],
            more: 0,
        };
        let mut pieces = Vec::with_capacity(look.spatial.len());
        for filter in &look.spatial {
            match &filter.shader {
                Some(shader) if shader.dialect == vtlook::Dialect::Ghostty => pieces.push(
                    Piece::ghostty(&shader.name, std::sync::Arc::from(shader.source.as_str()))
                        .map_err(refused)?,
                ),
                Some(_) => pieces.extend(own.next()),
                None => {}
            }
        }
        Chain::new(pieces).map(Spatial::Chain).map_err(refused)
    }
}

#[cfg(feature = "filters")]
impl Chosen {
    /// The vtlook, the place among its spatial filters and the file of the
    /// shader `name`, as a log line about that shader starts, such as
    /// `vtlook film (/etc/vtium/looks/film.vtlook:9): spatial filter 1 of
    /// 1, example (/etc/vtium/shaders/example.glsl)`. `None` when the
    /// vtlook holds no shader of that name.
    ///
    /// References:
    /// - ADR-1304 D20, "the translation report": the line logged at each load names the vtlook, the filter's place and the shader's file.
    pub(crate) fn about_shader(&self, name: &str) -> Option<String> {
        let look = self.vtlook.as_ref()?;
        let of = look.spatial.len();
        let (i, filter, shader) = look.spatial.iter().enumerate().find_map(|(i, f)| {
            let shader = f.shader.as_ref().filter(|s| s.name == name)?;
            Some((i, f, shader))
        })?;
        Some(words::vtlook_spatial_shader(
            &look.name,
            look.file.display(),
            filter.line,
            i.saturating_add(1),
            of,
            name,
            shader.file.display(),
        ))
    }
}

/// The number the next frame-rate floor's run takes. Each run the loop
/// asks for has its own, so an answer to a run asked for before a newer
/// question counts for nothing.
#[cfg(all(feature = "filters", feature = "gpu"))]
static NEXT_RUN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[cfg(all(feature = "filters", feature = "gpu"))]
impl Chosen {
    /// The frame-rate floor's run for display `display` on the GPU path,
    /// with the start of the line vtium logs if the display misses its
    /// floor. `machine` is the head's `look-min-fps`, and the floor is the
    /// higher of it and the vtlook's own `min-fps`, judged against the
    /// display's refresh interval `refresh`, or 60 Hz where the display
    /// reports none. A head whose `look-clock` is `off` gives a shader
    /// that reads the time 0 on every frame of the run, as it draws.
    /// `None` for the built-in vtlook, which has no filters to measure,
    /// and under a floor of `any`, which measures nothing.
    ///
    /// References:
    /// - ADR-1304 D16: the floor is the higher of `look-min-fps` and the vtlook's `min-fps`, and `any` in a vtlook adds no demand of its own.
    /// - ADR-1305 D4: the run's ticks from time 0 a refresh apart, or time 0 under `look-clock=off`.
    pub(crate) fn floor_run(
        &self,
        display: &Display<'_>,
        machine: crate::config::MinFps,
        refresh: Option<std::time::Duration>,
        clock: crate::config::LookClock,
    ) -> Option<(crate::gpu::head::FloorRun, String)> {
        use vtium_render::gpu::measure::{Floor, Ticks};
        let look = self.vtlook.as_ref()?;
        let refresh = refresh.unwrap_or(crate::sync::REFRESH);
        let floor = floor_of(machine, look, refresh);
        if floor == Floor::Any {
            return None;
        }
        let ticks = match clock {
            crate::config::LookClock::Off => Ticks::Still,
            _ => Ticks::Refresh,
        };
        let run = crate::gpu::head::FloorRun {
            number: NEXT_RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            floor,
            refresh,
            ticks,
        };
        let start = words::vtlook_display_draws_built_2(&look.name, described(display));
        Some((run, start))
    }
}

/// The frame-rate floor a display that refreshes every `refresh` must
/// meet under `look`: the higher of `machine`, `look-min-fps`, and the
/// vtlook's own `min-fps`, the one that gives a frame less time. A
/// vtlook's `any` adds no demand, so only the machine's `any` with the
/// vtlook's leaves no floor.
///
/// References:
/// - ADR-1304 D16: a vtlook's `min-fps` can only raise the floor, and only the administrator's `look-min-fps = any` turns it off.
#[cfg(all(feature = "filters", feature = "gpu"))]
pub(crate) fn floor_of(
    machine: crate::config::MinFps,
    look: &vtlook::Vtlook,
    refresh: std::time::Duration,
) -> vtium_render::gpu::measure::Floor {
    use vtium_render::gpu::measure::Floor;
    let rate = |n: u32| u16::try_from(n).ok().and_then(std::num::NonZeroU16::new);
    let mine = match machine {
        crate::config::MinFps::Any => Floor::Any,
        crate::config::MinFps::Refresh => Floor::Refresh,
        crate::config::MinFps::PerSecond(n) => Floor::PerSecond(n),
    };
    let theirs = match look.requires.min_fps {
        vtlook::Fps::Refresh => Floor::Refresh,
        vtlook::Fps::Rate(n) => rate(n).map_or(Floor::Any, Floor::PerSecond),
        vtlook::Fps::Any => Floor::Any,
    };
    mine.higher(theirs, refresh)
}

/// Display `display` as a log line names it: its connector, its mode and
/// its depth, such as `DP-1 (1280x800, 1 bit)`.
#[cfg(feature = "filters")]
fn described(display: &Display<'_>) -> String {
    let (w, h) = display.size;
    let depth = match display.depth {
        vtlook::Depth::One => "1 bit",
        vtlook::Depth::Gray => words::BIT_GRAY,
        vtlook::Depth::Sixteen => "16 bits",
        vtlook::Depth::TwentyFour => "24 bits",
    };
    format!("{} ({w}x{h}, {depth})", display.name)
}

/// The first of `requires` that `display` does not meet, as the log line
/// names it, such as `min-depth 24`; `None` when it meets them all. A
/// key at `any` is always met. A size is met on each side. `min-fps` counts
/// as met here: the measured run that judges it is the frame-rate floor's.
#[cfg(feature = "filters")]
fn unmet(requires: &vtlook::Requires, display: &Display<'_>) -> Option<String> {
    use vtlook::{Depth, Gpu};
    let depth = |d: Depth| match d {
        Depth::One => "1",
        Depth::Gray => "8",
        Depth::Sixteen => "16",
        Depth::TwentyFour => "24",
    };
    if let Some(d) = requires.min_depth.filter(|&d| display.depth < d) {
        return Some(words::min_depth(depth(d)));
    }
    if let Some(d) = requires.max_depth.filter(|&d| display.depth > d) {
        return Some(words::max_depth(depth(d)));
    }
    let (w, h) = display.size;
    if let Some(s) = requires.min_size.filter(|s| w < s.width || h < s.height) {
        return Some(words::min_size_x(s.width, s.height));
    }
    if let Some(s) = requires.max_size.filter(|s| w > s.width || h > s.height) {
        return Some(words::max_size_x(s.width, s.height));
    }
    if let Some(d) = requires.min_dpi.filter(|&d| display.dpi < d) {
        return Some(words::min_dpi(d));
    }
    if let Some(d) = requires.max_dpi.filter(|&d| display.dpi > d) {
        return Some(words::max_dpi(d));
    }
    match (requires.gpu, display.gpu) {
        (Gpu::Yes, false) => Some(words::GPU_YES.to_owned()),
        (Gpu::No, true) => Some(words::GPU_NO.to_owned()),
        _ => None,
    }
}

/// The look section's own `vtlook` as a setting of the head, laid over the
/// top level's `vtlook` the way the look's other keys are: `settings`
/// gains it unless it already holds one.
pub(crate) fn with_look_vtlook(
    settings: &mut Vec<vtium_settings::Setting>,
    look: Option<&vtium_settings::Look>,
) {
    let Some((value, line)) = look.and_then(|l| Some((l.vtlook.clone()?, l.vtlook_line))) else {
        return;
    };
    if settings.iter().all(|s| s.key.name != keys::VTLOOK.name) {
        settings.push(vtium_settings::Setting {
            key: &keys::VTLOOK,
            value,
            line,
        });
    }
}

/// Chooses head `head`'s vtlook from its configuration `config`, and logs
/// why when the head draws the built-in vtlook though `config` names
/// another. A head with no name, the notice screen, has no vtlook.
pub(crate) fn choose(head: &str, config: &Config) -> Chosen {
    let Some(name) = vtlook::chosen(config.text(&keys::VTLOOK)).filter(|_| !head.is_empty()) else {
        return Chosen::default();
    };
    let (chosen, said) = read(head, name);
    if let Some(said) = said {
        log::warn!(target: "look", "{said}");
    }
    if let Some(said) = planned(head, &chosen) {
        log::info!(target: "look", "{said}");
    }
    chosen
}

/// The line vtium logs for head `head` when the vtlook it chose names
/// planned filters: their names, and that the head draws the vtlook
/// without them. The head draws the vtlook's other filters, so the line
/// is a note.
#[cfg(feature = "filters")]
fn planned(head: &str, chosen: &Chosen) -> Option<String> {
    vtlook::planned_line(chosen.vtlook.as_ref()?, head)
}

/// A build without frame filters reads no vtlook, so it names no planned
/// filter.
#[cfg(not(feature = "filters"))]
fn planned(_head: &str, _chosen: &Chosen) -> Option<String> {
    None
}

/// Reads the vtlook `name` for head `head`, as the account vtium runs as
/// reads it, with the line to log, if any. vtium looks in the
/// administrator's folder first and then in the package's, so a preset
/// such as `amber` draws with no copy in the administrator's folder, and
/// a copy there takes its place. A `cube` filter's `.cube` file is in the
/// administrator's folder, and a spatial filter's shader file in the
/// administrator's shader folder or the package's, and vtium reads each
/// only when the batch lists it and it passes the trust rule.
///
/// References:
/// - ADR-1304 D4, its note of 2026-11-19: the two folders, and the administrator's vtlook winning on a name.
/// - ADR-1304 D9: the `.cube` file sits beside the administrator's vtlooks.
/// - ADR-1304 D15: the shader folders, the administrator's first.
/// - ADR-1205 D4: the batch and the trust rule a `.cube` file and a shader file pass.
#[cfg(feature = "filters")]
fn read(head: &str, name: &str) -> (Chosen, Option<String>) {
    let gate = crate::font::gate();
    #[cfg(test)]
    if let Some((dir, trust)) = TEST_FOLDER.with_borrow(Clone::clone) {
        let cubes = vtlook::Cubes {
            dir: &dir,
            gate: &gate,
        };
        // a test's folder holds its shaders as the package's folder does
        let shaders = vtlook::Shaders {
            folders: &[dir.as_path()],
            gate: &gate,
        };
        return read_in(head, name, &[dir.as_path()], &trust, &cubes, &shaders);
    }
    let cubes = vtlook::Cubes {
        dir: std::path::Path::new(vtlook::LOOKS),
        gate: &gate,
    };
    let shaders = vtlook::Shaders {
        folders: &shader_folders(),
        gate: &gate,
    };
    read_in(
        head,
        name,
        &vtlook::folders(),
        &crate::font::trust(),
        &cubes,
        &shaders,
    )
}

/// The first shader file that the vtlook `name` names and that is
/// installed but not active, as vtium would read the vtlook for a head:
/// a shader folder holds the file, and the batch does not list it.
#[cfg(feature = "filters")]
pub(crate) fn inactive_shader(name: &str) -> Option<std::path::PathBuf> {
    let gate = crate::font::gate();
    #[cfg(test)]
    if let Some((dir, trust)) = TEST_FOLDER.with_borrow(Clone::clone) {
        let folders = [dir.as_path()];
        let shaders = vtlook::Shaders {
            folders: &folders,
            gate: &gate,
        };
        return vtlook::inactive_shaders(name, &folders, &trust, &shaders)
            .into_iter()
            .next();
    }
    let shaders = vtlook::Shaders {
        folders: &shader_folders(),
        gate: &gate,
    };
    vtlook::inactive_shaders(name, &vtlook::folders(), &crate::font::trust(), &shaders)
        .into_iter()
        .next()
}

/// A build without frame filters reads no vtlook, so none needs a shader.
#[cfg(not(feature = "filters"))]
pub(crate) fn inactive_shader(_: &str) -> Option<std::path::PathBuf> {
    None
}

/// The folders vtium reads shader files from, in the order it looks in
/// them: the administrator's and then the package's.
#[cfg(feature = "filters")]
pub(crate) fn shader_folders() -> [&'static std::path::Path; 2] {
    [vtlook::SHADERS, vtlook::PACKAGE_SHADERS].map(std::path::Path::new)
}

#[cfg(all(test, feature = "filters"))]
thread_local! {
    /// The folder that holds a test's vtlooks and `.cube` files, with the
    /// trust rule its vtlooks pass, in place of this machine's folders, on
    /// the test's thread.
    static TEST_FOLDER: std::cell::RefCell<Option<(std::path::PathBuf, vtium_settings::Trust)>> =
        const { std::cell::RefCell::new(None) };
}

/// Makes this thread read its vtlooks and `.cube` files from `folder`, a
/// test's folder with the trust rule its vtlooks pass, or from this
/// machine's folders again with `None`.
#[cfg(all(test, feature = "filters"))]
pub(crate) fn read_from(folder: Option<(std::path::PathBuf, vtium_settings::Trust)>) {
    TEST_FOLDER.set(folder);
}

/// What a build without frame filters does with the vtlook `name`: it
/// reads nothing and says so.
#[cfg(not(feature = "filters"))]
fn read(head: &str, name: &str) -> (Chosen, Option<String>) {
    (Chosen::default(), Some(vtlook::no_filters(head, name)))
}

/// Reads the vtlook `name` from the first of `folders` that holds it,
/// under `trust`, each `cube` filter's file through `cubes` and each
/// spatial filter's shader file through `shaders`, whose last folder is
/// the package's: the vtlook read, or the built-in one with the line that
/// says why.
#[cfg(feature = "filters")]
fn read_in(
    head: &str,
    name: &str,
    folders: &[&std::path::Path],
    trust: &vtium_settings::Trust,
    cubes: &vtlook::Cubes,
    shaders: &vtlook::Shaders,
) -> (Chosen, Option<String>) {
    let look = match vtlook::find_with(name, folders, trust, shaders) {
        Ok(look) => look,
        Err(failure) => return (Chosen::default(), vtlook::log_line(&failure, head)),
    };
    let on_cpu = shaders
        .folders
        .last()
        .map(|package| drawn_on_cpu(&look, package))
        .unwrap_or_default();
    if look.color.is_empty() {
        let chosen = Chosen {
            vtlook: Some(look),
            on_cpu,
            ..Chosen::default()
        };
        return (chosen, None);
    }
    match vtlook::table_with(&look, cubes) {
        Ok(table) => {
            let chosen = Chosen {
                vtlook: Some(look),
                table: Some(std::sync::Arc::new(table)),
                on_cpu,
                cpu_said: false,
            };
            (chosen, None)
        }
        Err(failure) => (Chosen::default(), vtlook::log_line(&failure, head)),
    }
}

/// The test's shader files, as a folder of shaders holds them: a small
/// scanlines and mask, which read only their own pixel, and `bend`, which
/// reads `spread` hundredths of the frame's width to the right, so its
/// reach grows with the frame, and `invert`, which turns each color into
/// its opposite, so a frame shows whether it went through the chain.
#[cfg(all(test, feature = "filters"))]
pub(crate) const TEST_SHADERS: [(&str, &str); 4] = [
    (
        "scanlines.vtshader",
        include_str!("../../tests/fixtures/shaders/scanlines.vtshader"),
    ),
    (
        "mask.vtshader",
        include_str!("../../tests/fixtures/shaders/mask.vtshader"),
    ),
    (
        "bend.vtshader",
        include_str!("../../tests/fixtures/shaders/bend.vtshader"),
    ),
    (
        "invert.vtshader",
        include_str!("../../tests/fixtures/shaders/invert.vtshader"),
    ),
];

/// The package's own scanlines and mask, whose code the CPU path's
/// versions follow, as a folder of shaders holds them.
#[cfg(all(test, feature = "filters"))]
pub(crate) const PACKAGED_SHADERS: [(&str, &str); 2] = [
    (
        "scanlines.vtshader",
        include_str!("../../install/shaders/scanlines.vtshader"),
    ),
    (
        "mask.vtshader",
        include_str!("../../install/shaders/mask.vtshader"),
    ),
];

/// Reads the vtlook `name` for head `head` as a start reads it, with
/// `folders` the vtlook folders and `shaders` the shader folders, the
/// package's last, under a trust rule that takes the test's own user's
/// files below `top`, and with the files `active` names, each a path, as
/// the batch.
#[cfg(all(test, feature = "filters"))]
pub(crate) fn read_test_vtlook(
    head: &str,
    name: &str,
    (folders, shaders): (&[&std::path::Path], &[&std::path::Path]),
    top: &std::path::Path,
    active: &[std::path::PathBuf],
) -> (Chosen, Option<String>) {
    use std::os::unix::fs::MetadataExt;
    use vtium_settings::batch::{Batch, Entry};
    let me = std::fs::metadata(top).map_or(0, |m| m.uid());
    let gate = vtium_settings::cullet::Gate::new(
        vtium_settings::cullet::Rule::new(vtium_settings::Trust::owner(me)).below(top),
        Some(vtium_settings::mounts::Mounts::system().unwrap_or_default()),
        Batch::new(active.iter().cloned().map(Entry::Path).collect()),
    );
    let first = folders.first().copied().unwrap_or(top);
    let cubes = vtlook::Cubes {
        dir: first,
        gate: &gate,
    };
    let shaders = vtlook::Shaders {
        folders: shaders,
        gate: &gate,
    };
    let trust = vtium_settings::Trust::owner(me).below(top);
    read_in(head, name, folders, &trust, &cubes, &shaders)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(text: &str) -> Config {
        crate::config::load(&[], &mut |_: &std::path::Path| {
            Ok(Some(text.as_bytes().to_vec()))
        })
        .config
    }

    // With no vtlook named, or `default`, the head draws the built-in
    // vtlook and vtium reads and logs nothing.
    #[test]
    fn the_built_in_vtlook_reads_no_file() {
        for text in ["", "vtlook = default\n"] {
            let c = config(text);
            assert_eq!(vtlook::chosen(c.text(&keys::VTLOOK)), None, "{text:?}");
            assert_eq!(choose("console", &c), Chosen::default());
        }
        // the notice screen has no vtlook whatever the file names
        assert_eq!(choose("", &config("vtlook = amber\n")), Chosen::default());
    }

    // A look's own vtlook wins over the top level's, and a head whose look
    // names none takes the top level's, through the heads a start makes.
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn a_look_s_vtlook_wins_over_the_top_level_s() {
        let text = "vtlook = top\nversion = 1\n[look warm]\nvtlook = amber\n[look plain]\n[display-group a]\nlook = warm\n[display-group b]\nlook = plain\n";
        let path = std::path::Path::new("/etc/vtium/vtium.conf");
        let top = crate::config::load(&[], &mut |p: &std::path::Path| {
            Ok((p == path).then(|| text.as_bytes().to_vec()))
        })
        .config;
        let rules = vtium_settings::sections(text.as_bytes())
            .map(|s| s.parsed.config)
            .unwrap_or_default();
        let clock: crate::term::Clock = std::rc::Rc::new(std::time::Instant::now);
        let caps = crate::head::session::Caps { head: 4, total: 8 };
        let heads = crate::head::session::heads(&rules, &top, ((100, 100), 1 << 20), caps, &clock);
        let vtlooks: Vec<Option<String>> = heads
            .iter()
            .map(|h| {
                top.for_head(path, &h.settings)
                    .0
                    .text(&keys::VTLOOK)
                    .map(str::to_owned)
            })
            .collect();
        assert_eq!(vtlooks, [Some("amber".to_owned()), Some("top".to_owned())]);
    }

    // A look's own palette wins over the top level's, and a head whose
    // look names none takes the top level's. The palette is the head's
    // configured one: its first console starts with it, and so does each
    // console the head opens later.
    // covers: color.palette.named
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn a_look_s_palette_wins_over_the_top_level_s() {
        let text = "palette = solarized\nversion = 1\n[look warm]\npalette = nord\n[look plain]\n[display-group a]\nlook = warm\n[display-group b]\nlook = plain\n";
        let path = std::path::Path::new("/etc/vtium/vtium.conf");
        let top = crate::config::load(&[], &mut |p: &std::path::Path| {
            Ok((p == path).then(|| text.as_bytes().to_vec()))
        })
        .config;
        let rules = vtium_settings::sections(text.as_bytes())
            .map(|s| s.parsed.config)
            .unwrap_or_default();
        let clock: crate::term::Clock = std::rc::Rc::new(std::time::Instant::now);
        let caps = crate::head::session::Caps { head: 4, total: 8 };
        let heads = crate::head::session::heads(&rules, &top, ((100, 100), 1 << 20), caps, &clock);
        let named = |n: &str| Palette::named(n).unwrap_or_default();
        let drawn: Vec<Palette> = heads
            .iter()
            .map(|h| h.console.session.term().terminal.palette().clone())
            .collect();
        assert_eq!(drawn, [named("nord"), named("solarized")]);
        let configured: Vec<&Palette> = heads.iter().map(|h| h.palette()).collect();
        assert_eq!(configured, [&named("nord"), &named("solarized")]);
        // a console the head opens later starts with the head's palette,
        // though its terminal is made from the top level's configuration
        let later = crate::head::terminal(&top, (0, 0), 0, std::rc::Rc::clone(&clock));
        let opened = heads.first().map(|h| h.fresh_console(9, later));
        assert_eq!(
            opened.map(|c| c.session.term().terminal.palette().clone()),
            Some(named("nord"))
        );
    }

    // A look whose palette file no folder holds draws the top level's
    // palette, not legacy: the head, its first console and each console it
    // opens later. config/palette.rs tests a file that fails.
    // covers: color.palette.named
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's clock is the host's")]
    fn a_look_s_failing_palette_file_draws_the_top_level_s_palette() {
        let text = "palette = solarized\nversion = 1\n[look odd]\npalette = no-such-scheme-zz\n[display-group a]\nlook = odd\n";
        let path = std::path::Path::new("/etc/vtium/vtium.conf");
        let top = crate::config::load(&[], &mut |p: &std::path::Path| {
            Ok((p == path).then(|| text.as_bytes().to_vec()))
        })
        .config;
        let rules = vtium_settings::sections(text.as_bytes())
            .map(|s| s.parsed.config)
            .unwrap_or_default();
        let clock: crate::term::Clock = std::rc::Rc::new(std::time::Instant::now);
        let caps = crate::head::session::Caps { head: 4, total: 8 };
        let heads = crate::head::session::heads(&rules, &top, ((100, 100), 1 << 20), caps, &clock);
        let solarized = Palette::named("solarized").unwrap_or_default();
        assert_eq!(heads.len(), 1);
        let Some(head) = heads.first() else { return };
        assert_eq!(head.palette(), &solarized);
        assert_eq!(head.console.session.term().terminal.palette(), &solarized);
        let later = crate::head::terminal(&top, (0, 0), 0, std::rc::Rc::clone(&clock));
        assert_eq!(
            head.fresh_console(9, later)
                .session
                .term()
                .terminal
                .palette(),
            &solarized
        );
    }

    // A build without frame filters reads no vtlook and says so once.
    #[cfg(not(feature = "filters"))]
    #[test]
    fn a_build_without_filters_logs_one_line_and_draws_the_built_in_vtlook() {
        assert_eq!(
            read("console", "amber"),
            (
                Chosen::default(),
                Some("Display group console draws the built-in vtlook instead of vtlook amber. This build of vtium has no frame filters.".to_owned())
            )
        );
    }

    // A vtlook that reads cleanly is the head's; one that fails at any
    // line leaves the head on the built-in vtlook, with one line naming
    // the first error and counting the rest.
    #[cfg(feature = "filters")]
    #[test]
    fn a_vtlook_that_fails_leaves_the_head_on_the_built_in_vtlook() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let dir = std::env::temp_dir().join(format!("vtium-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_default();
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755));
        let me = std::fs::metadata(&dir).map_or(0, |m| m.uid());
        let trust = vtium_settings::Trust::owner(me).below(&dir);
        let write = |name: &str, text: &str| {
            let path = dir.join(format!("{name}.vtlook"));
            std::fs::write(&path, text).unwrap_or_default();
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644));
        };
        write("plain", "version = 1\n[requires]\nmin-depth = 8\n");
        let (chosen, said) = read_at(
            "console",
            "plain",
            &[dir.as_path()],
            &trust,
            &Cubes::active(&dir, &[]),
        );
        assert_eq!(said, None);
        assert!(chosen.vtlook.is_some_and(|l| !l.holds_filters()));
        write(
            "crt",
            "version = 1\n[requires]\nmin-depth = 12\n[color sepia]\n[spatial scanlines]\nperiod = 12\n",
        );
        let (chosen, said) = read_at(
            "console",
            "crt",
            &[dir.as_path()],
            &trust,
            &Cubes::active(&dir, &[]),
        );
        assert_eq!(chosen, Chosen::default());
        assert_eq!(
            said,
            Some(format!(
                "vtlook crt ({}:3): requires: checking: invalid value 12 for min-depth, expected any, 1, 8, 16 or 24; 2 more errors; display group console draws the built-in vtlook instead",
                dir.join("crt.vtlook").display()
            ))
        );
        let (chosen, said) = read_at(
            "desk",
            "gone",
            &[dir.as_path()],
            &trust,
            &Cubes::active(&dir, &[]),
        );
        assert_eq!(chosen, Chosen::default());
        assert!(
            said.as_deref()
                .is_some_and(|s| s.contains("reading: There is no file gone.vtlook in")
                    && s.ends_with("display group desk draws the built-in vtlook instead")),
            "{said:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // A vtlook that names a planned filter reads, and the planned filter
    // does nothing: the head's table is the one its color filters alone
    // make, so both paths draw the same pixels as without the filter's
    // section. vtium logs one line for the head that names the planned
    // filter, and none for a vtlook that names no planned filter.
    //
    // References:
    // - ADR-1304 D3, its note of 2026-11-28: a planned filter reads and does nothing yet.
    #[cfg(feature = "filters")]
    #[test]
    fn a_planned_filter_reads_and_changes_no_pixel() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let dir = std::env::temp_dir().join(format!("vtium-look-planned-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_default();
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755));
        let me = std::fs::metadata(&dir).map_or(0, |m| m.uid());
        let trust = vtium_settings::Trust::owner(me).below(&dir);
        let write = |name: &str, text: &str| {
            let path = dir.join(format!("{name}.vtlook"));
            std::fs::write(&path, text).unwrap_or_default();
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644));
        };
        write(
            "crt",
            "version = 1\n[spatial scanlines]\nperiod = 4\n[color tint]\ncolor = 255,176,0\n",
        );
        write("amber", "version = 1\n[color tint]\ncolor = 255,176,0\n");
        write("lines", "version = 1\n[spatial sharpen]\n");
        let gate = Cubes::active(&dir, &[]);
        let (crt, said) = read_at("console", "crt", &[dir.as_path()], &trust, &gate);
        assert_eq!(said, None);
        let (amber, _) = read_at("console", "amber", &[dir.as_path()], &trust, &gate);
        assert!(crt.table.is_some());
        assert_eq!(crt.table, amber.table);
        assert_eq!(
            planned("console", &crt),
            Some(format!(
                "vtlook crt ({}): display group console renders the vtlook without scanlines because this filter is not implemented yet",
                dir.join("crt.vtlook").display()
            ))
        );
        assert_eq!(planned("console", &amber), None);
        // planned filters alone build no table, as the built-in vtlook does
        let (lines, said) = read_at("console", "lines", &[dir.as_path()], &trust, &gate);
        assert_eq!(said, None);
        assert!(lines.vtlook.is_some() && lines.table.is_none());
        assert!(planned("console", &lines).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // A vtlook's color filters are merged into its table once, when vtium
    // reads it; a vtlook with none has no table. Each display that meets
    // the requirements takes the table; one that does not draws the
    // built-in vtlook, and the line names the display, its mode and depth,
    // and the first requirement it misses.
    #[cfg(feature = "filters")]
    #[test]
    fn each_display_that_meets_the_requirements_takes_the_vtlook_s_table() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let dir = std::env::temp_dir().join(format!("vtium-look-table-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_default();
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755));
        let me = std::fs::metadata(&dir).map_or(0, |m| m.uid());
        let trust = vtium_settings::Trust::owner(me).below(&dir);
        let write = |name: &str, text: &str| {
            let path = dir.join(format!("{name}.vtlook"));
            std::fs::write(&path, text).unwrap_or_default();
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644));
        };
        write(
            "amber",
            "version = 1\n[requires]\nmin-depth = 16\nmax-size = 1920x1080\nmin-dpi = 90\nmax-dpi = 200\ngpu = any\n[color tint]\ncolor = 255,176,0\n",
        );
        write("plain", "version = 1\n");
        let (plain, said) = read_at(
            "console",
            "plain",
            &[dir.as_path()],
            &trust,
            &Cubes::active(&dir, &[]),
        );
        assert_eq!((plain.table.is_none(), said), (true, None));
        let (chosen, said) = read_at(
            "console",
            "amber",
            &[dir.as_path()],
            &trust,
            &Cubes::active(&dir, &[]),
        );
        assert_eq!(said, None);
        let want = chosen
            .vtlook
            .as_ref()
            .map(vtlook::table)
            .and_then(Result::ok);
        assert_eq!(chosen.table.as_deref(), want.as_ref());
        assert!(want.is_some());
        let display = Display {
            name: "DP-1",
            size: (1280, 800),
            depth: vtlook::Depth::TwentyFour,
            dpi: 96,
            gpu: true,
        };
        let (table, line) = chosen.table_for(&display);
        assert_eq!((table.as_deref(), line), (want.as_ref(), None));
        let missed = |d: Display<'_>| chosen.table_for(&d);
        let cases = [
            (
                Display {
                    depth: vtlook::Depth::One,
                    ..display
                },
                "vtlook amber: display DP-1 (1280x800, 1 bit) draws the built-in vtlook because vtlook amber requires min-depth 16",
            ),
            (
                Display {
                    size: (2560, 1080),
                    ..display
                },
                "vtlook amber: display DP-1 (2560x1080, 24 bits) draws the built-in vtlook because vtlook amber requires max-size 1920x1080",
            ),
            (
                Display { dpi: 72, ..display },
                "vtlook amber: display DP-1 (1280x800, 24 bits) draws the built-in vtlook because vtlook amber requires min-dpi 90",
            ),
            (
                Display {
                    dpi: 220,
                    ..display
                },
                "vtlook amber: display DP-1 (1280x800, 24 bits) draws the built-in vtlook because vtlook amber requires max-dpi 200",
            ),
        ];
        for (d, want_line) in cases {
            assert_eq!(missed(d), (None, Some(want_line.to_owned())), "{d:?}");
        }
        // the path, and the ends of each pair, inclusive
        let mut requires = vtlook::Requires {
            gpu: vtlook::Gpu::Yes,
            ..vtlook::Requires::default()
        };
        let cpu = Display {
            gpu: false,
            ..display
        };
        assert_eq!(
            unmet(&requires, &cpu).as_deref(),
            Some(crate::head::words::GPU_YES)
        );
        requires.gpu = vtlook::Gpu::No;
        assert_eq!(
            unmet(&requires, &display).as_deref(),
            Some(crate::head::words::GPU_NO)
        );
        let edges = vtlook::Requires {
            min_depth: Some(vtlook::Depth::TwentyFour),
            max_depth: Some(vtlook::Depth::Sixteen),
            min_size: Some(vtlook::Size {
                width: 1280,
                height: 800,
            }),
            ..vtlook::Requires::default()
        };
        assert_eq!(unmet(&edges, &display).as_deref(), Some("max-depth 16"));
        let edges = vtlook::Requires {
            max_depth: None,
            ..edges
        };
        assert_eq!(unmet(&edges, &display), None);
        let small = Display {
            size: (1280, 799),
            ..display
        };
        assert_eq!(unmet(&edges, &small).as_deref(), Some("min-size 1280x800"));
        // the built-in vtlook has no table on any display
        assert_eq!(Chosen::default().table_for(&display), (None, None));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The `.cube` files a test's vtlooks may read: those named in
    /// `active` in the folder `dir`, under a trust rule that takes the
    /// test's own user's files below `dir`, and this machine's mount table.
    #[cfg(feature = "filters")]
    struct Cubes {
        dir: std::path::PathBuf,
        active: vtium_settings::cullet::Gate,
    }

    #[cfg(feature = "filters")]
    impl Cubes {
        fn active(dir: &std::path::Path, active: &[&str]) -> Cubes {
            use std::os::unix::fs::MetadataExt;
            use vtium_settings::batch::{Batch, Entry};
            let me = std::fs::metadata(dir).map_or(0, |m| m.uid());
            Cubes {
                dir: dir.to_path_buf(),
                active: vtium_settings::cullet::Gate::new(
                    vtium_settings::cullet::Rule::new(vtium_settings::Trust::owner(me)).below(dir),
                    Some(vtium_settings::mounts::Mounts::system().unwrap_or_default()),
                    Batch::new(active.iter().map(|n| Entry::Path(dir.join(n))).collect()),
                ),
            }
        }

        fn gate(&self) -> vtlook::Cubes<'_> {
            vtlook::Cubes {
                dir: &self.dir,
                gate: &self.active,
            }
        }
    }

    /// Reads the vtlook `name` as [`read_in`] does, its `.cube` files and
    /// shader files from the folder of `cubes`, through its batch.
    #[cfg(feature = "filters")]
    fn read_at(
        head: &str,
        name: &str,
        folders: &[&std::path::Path],
        trust: &vtium_settings::Trust,
        cubes: &Cubes,
    ) -> (Chosen, Option<String>) {
        let shaders = vtlook::Shaders {
            folders: &[cubes.dir.as_path()],
            gate: &cubes.active,
        };
        read_in(head, name, folders, trust, &cubes.gate(), &shaders)
    }

    // A vtlook whose cube filter names an active .cube file that passes
    // the trust rule draws through the file's table. One that names a
    // file the batch does not list draws the built-in vtlook, and the line
    // names the file and says why vtium treats it as missing.
    #[cfg(feature = "filters")]
    #[test]
    fn a_vtlook_draws_an_active_cube_and_not_an_inactive_one() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("vtium-look-cube-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_default();
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755));
        let write = |name: &str, text: &str| {
            let path = dir.join(name);
            std::fs::write(&path, text).unwrap_or_default();
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644));
        };
        write(
            "warm.cube",
            "LUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 0.95 0\n1 0.95 0\n0 0 0.85\n1 0 0.85\n0 0.95 0.85\n1 0.95 0.85\n",
        );
        write(
            "film.vtlook",
            "version = 1\n[color cube]\nfile = warm.cube\n",
        );
        let cubes = Cubes::active(&dir, &["warm.cube"]);
        let me = std::fs::metadata(&dir).map_or(0, |m| std::os::unix::fs::MetadataExt::uid(&m));
        let trust = vtium_settings::Trust::owner(me).below(&dir);
        let (chosen, said) = read_at("console", "film", &[dir.as_path()], &trust, &cubes);
        assert_eq!(said, None);
        let cube = std::fs::read(dir.join("warm.cube")).unwrap_or_default();
        let want = vtlook::read_cube(&cube).ok().and_then(|cube| {
            let map = vtium_render::filter::Map::cube(std::sync::Arc::new(cube));
            vtium_render::filter::Table::build(&[map]).ok()
        });
        assert!(want.is_some());
        assert_eq!(chosen.table.as_deref(), want.as_ref());
        let inactive = Cubes::active(&dir, &["other.cube"]);
        let (chosen, said) = read_at("console", "film", &[dir.as_path()], &trust, &inactive);
        assert_eq!(chosen, Chosen::default());
        assert_eq!(
            said,
            Some(format!(
                "vtlook film ({}): color filter 1 of 1, cube: reading: vtium treats the file as missing because the file is not active: {} does not list the file; display group console draws the built-in vtlook instead",
                dir.join("warm.cube").display(),
                vtium_settings::batch::BATCH_FILE
            ))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // A head reads a vtlook from the administrator's folder, and failing
    // that from the package's: a preset with no copy in the
    // administrator's folder draws, and a copy there takes its place.
    #[cfg(feature = "filters")]
    #[test]
    fn a_preset_draws_with_no_copy_and_the_administrator_s_copy_wins() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let top = std::env::temp_dir().join(format!("vtium-look-presets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let (etc, share) = (top.join("etc"), top.join("share"));
        for dir in [&top, &etc, &share] {
            std::fs::create_dir_all(dir).unwrap_or_default();
            let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755));
        }
        let me = std::fs::metadata(&top).map_or(0, |m| m.uid());
        let trust = vtium_settings::Trust::owner(me).below(&top);
        let write = |dir: &std::path::Path, text: &str| {
            let path = dir.join("amber.vtlook");
            std::fs::write(&path, text).unwrap_or_default();
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644));
        };
        let folders = [etc.as_path(), share.as_path()];
        let filters = |chosen: &Chosen| {
            chosen.vtlook.as_ref().map(|l| {
                l.color
                    .iter()
                    .map(|f| f.declaration.name.to_owned())
                    .collect::<Vec<_>>()
            })
        };
        write(&share, "version = 1\n[color tint]\ncolor = 255,176,0\n");
        let (chosen, said) = read_at(
            "console",
            "amber",
            &folders,
            &trust,
            &Cubes::active(&etc, &[]),
        );
        assert_eq!(said, None);
        assert_eq!(filters(&chosen), Some(vec!["tint".to_owned()]));
        assert!(chosen.table.is_some());
        write(&etc, "version = 1\n[color gamma]\n");
        let (chosen, said) = read_at(
            "console",
            "amber",
            &folders,
            &trust,
            &Cubes::active(&etc, &[]),
        );
        assert_eq!(said, None);
        assert_eq!(filters(&chosen), Some(vec!["gamma".to_owned()]));
        let _ = std::fs::remove_dir_all(&top);
    }

    /// A folder for a test, `tag` naming it, that holds the test's shader
    /// files, each readable by all and written by the test's own user.
    #[cfg(feature = "filters")]
    fn shader_folder(tag: &str) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("vtium-look-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_default();
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755));
        for (name, text) in TEST_SHADERS {
            write_0644(&dir.join(name), text);
        }
        dir
    }

    /// Writes `text` to `path`, readable by all.
    #[cfg(feature = "filters")]
    fn write_0644(path: &std::path::Path, text: &str) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(path, text).unwrap_or_default();
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644));
    }

    /// Each file of `dir` named in `names`, as the batch lists it.
    #[cfg(feature = "filters")]
    fn listed(dir: &std::path::Path, names: &[&str]) -> Vec<std::path::PathBuf> {
        names.iter().map(|n| dir.join(n)).collect()
    }

    /// The names of the spatial filters `chosen` reads.
    #[cfg(feature = "filters")]
    fn spatial_names(chosen: &Chosen) -> Vec<&'static str> {
        chosen
            .vtlook
            .iter()
            .flat_map(|l| &l.spatial)
            .map(|f| f.declaration.name)
            .collect()
    }

    // A vtlook that mixes shaders in vtium's own dialect with one in
    // Ghostty's gets one chain whose pieces keep the vtlook's order: the
    // Ghostty piece stands between the pieces of its neighbours, not before
    // them.
    //
    // References:
    // - ADR-1304 D20: a shader in Ghostty's dialect runs as a pass of its own, in the place its filter holds among the vtlook's spatial filters.
    #[cfg(all(feature = "filters", feature = "gpu"))]
    #[test]
    fn a_ghostty_shader_keeps_its_place_among_the_pieces_in_vtium_s_own_dialect() {
        use vtium_render::gpu::Spatial;
        let dir = shader_folder("ghostty-order");
        write_0644(
            &dir.join("halves.glsl"),
            "void mainImage(out vec4 fragColor, in vec2 fragCoord) {\n    fragColor = texture(iChannel0, fragCoord / iResolution.xy);\n}\n",
        );
        write_0644(
            &dir.join("mixed.vtlook"),
            "version = 1\n[spatial scanlines]\nperiod = 4\n[spatial halves]\n[spatial mask]\nkind = slot\n",
        );
        let active = listed(
            &dir,
            &["scanlines.vtshader", "halves.glsl", "mask.vtshader"],
        );
        let (chosen, said) =
            read_test_vtlook("console", "mixed", (&[&dir], &[&dir]), &dir, &active);
        assert_eq!(said, None);
        assert_eq!(spatial_names(&chosen), ["scanlines", "halves", "mask"]);
        let pieces: Vec<String> = match chosen.chain_at(400, 300) {
            Ok(Spatial::Chain(c)) => c.pieces().iter().map(|p| p.name().to_owned()).collect(),
            _ => Vec::new(),
        };
        assert_eq!(pieces, ["scanlines", "halves", "mask"], "the chain's order");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // A vtlook's spatial filters read from their shader files. On the
    // GPU path a display gets the chain of their pieces, built at its size
    // with the vtlook's values, beside the color table. On the CPU path
    // the head gets the color table, the package's scanlines and mask
    // are the filters that path draws, and vtium logs once for the head
    // the filter it skips.
    //
    // References:
    // - ADR-1304 D3: the chain on the GPU path, and the CPU path's skip of the filters it does not draw, logged once for the head.
    // - ADR-1304 D3, the maintainer's decision of 2026-11-30: the CPU path draws the package's scanlines and mask.
    #[cfg(feature = "filters")]
    #[test]
    fn a_spatial_vtlook_draws_its_pieces_on_the_gpu_path_and_its_table_on_the_cpu_path() {
        let dir = shader_folder("spatial");
        write_0644(
            &dir.join("crt.vtlook"),
            "version = 1\n[spatial scanlines]\nperiod = 4\n[spatial bend]\nspread = 2\n[spatial mask]\nkind = slot\n[color tint]\ncolor = 255,176,0\n",
        );
        let active = listed(
            &dir,
            &["scanlines.vtshader", "bend.vtshader", "mask.vtshader"],
        );
        let (mut chosen, said) =
            read_test_vtlook("console", "crt", (&[&dir], &[&dir]), &dir, &active);
        assert_eq!(said, None);
        assert_eq!(spatial_names(&chosen), ["scanlines", "bend", "mask"]);
        assert!(chosen.table.is_some(), "the color table");
        #[cfg(feature = "gpu")]
        {
            use vtium_render::gpu::{Param, Spatial};
            let chain = match chosen.chain_at(400, 300) {
                Ok(Spatial::Chain(chain)) => chain,
                other => {
                    assert!(
                        matches!(other, Ok(Spatial::Chain(_))),
                        "no chain: {other:?}"
                    );
                    return;
                }
            };
            let pieces: Vec<(&str, u32)> = chain
                .pieces()
                .iter()
                .map(|p| (p.name(), p.reach()))
                .collect();
            // bend reaches 2 hundredths of the width: 8 pixels at 400
            assert_eq!(pieces, [("scanlines", 0), ("bend", 8), ("mask", 0)]);
            let wide = chosen.chain_at(1000, 300);
            let wide = match wide {
                Ok(Spatial::Chain(wide)) => wide,
                other => {
                    assert!(
                        matches!(other, Ok(Spatial::Chain(_))),
                        "no chain: {other:?}"
                    );
                    return;
                }
            };
            assert_eq!(wide.reach(), 20, "the reach at the display's own size");
            let want = vec![
                ("period".to_owned(), Param::Integer(4)),
                ("strength".to_owned(), Param::Number(0.3)),
            ];
            let first = chain.pieces().first().cloned();
            let made = vtium_render::gpu::Piece::new(
                "scanlines",
                std::sync::Arc::from(TEST_SHADERS[0].1),
                0,
                1,
                want,
            )
            .ok();
            assert_eq!(first, made, "the vtlook's values, each of its kind");
            let mask = chain.pieces().get(2).cloned();
            let made = vtium_render::gpu::Piece::new(
                "mask",
                std::sync::Arc::from(TEST_SHADERS[1].1),
                0,
                1,
                vec![
                    ("kind".to_owned(), Param::Choice(1)),
                    ("strength".to_owned(), Param::Number(0.3)),
                ],
            )
            .ok();
            assert_eq!(mask, made, "a choice as its word's place");
            // the built-in vtlook has no chain
            assert_eq!(Chosen::default().chain_at(400, 300), Ok(Spatial::None));
        }
        let cpu: Vec<&str> = chosen
            .cpu_filters()
            .iter()
            .map(|f| f.declaration.name)
            .collect();
        assert_eq!(cpu, ["scanlines", "mask"]);
        assert_eq!(
            chosen.cpu_skip("console"),
            Some(format!(
                "vtlook crt ({}): display group console draws the vtlook without the spatial filter bend. The CPU path does not draw that filter",
                dir.join("crt.vtlook").display()
            ))
        );
        assert_eq!(chosen.cpu_skip("console"), None, "once for the head");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // The filters a display's renderer draws on the CPU path follow the
    // vtlook's order, scanlines then the mask or the mask then scanlines,
    // each with the values the vtlook sets, a choice by its word, and the
    // shader's defaults for the rest. The built-in vtlook gives none.
    //
    // References:
    // - ADR-1304 D3, the maintainer's decision of 2026-11-30: the CPU path runs scanlines and the mask in the vtlook's order, with the parameters the shaders declare.
    #[cfg(feature = "filters")]
    #[test]
    fn the_cpu_path_s_filters_follow_the_vtlook_s_order_with_its_values() {
        use vtium_render::filter::{CpuSpatial, MaskKind};
        let dir = shader_folder("cpu-order");
        let scanlines = CpuSpatial::Scanlines {
            period: 4,
            strength: 0.3,
        };
        let mask = CpuSpatial::Mask {
            kind: MaskKind::Slot,
            strength: 0.5,
            size: 1,
        };
        let active = listed(&dir, &["scanlines.vtshader", "mask.vtshader"]);
        for (text, want) in [
            (
                "version = 1\n[spatial scanlines]\nperiod = 4\n[spatial mask]\nkind = slot\nstrength = 0.5\n",
                [scanlines, mask],
            ),
            (
                "version = 1\n[spatial mask]\nkind = slot\nstrength = 0.5\n[spatial scanlines]\nperiod = 4\n",
                [mask, scanlines],
            ),
        ] {
            write_0644(&dir.join("crt.vtlook"), text);
            let (chosen, said) =
                read_test_vtlook("console", "crt", (&[&dir], &[&dir]), &dir, &active);
            assert_eq!(said, None);
            assert_eq!(chosen.cpu_spatial(), want, "{text}");
        }
        assert_eq!(Chosen::default().cpu_spatial(), []);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // The CPU path draws a scanlines or mask shader only from the
    // package's folder. The administrator's copy of scanlines may hold
    // other code, so the CPU path skips it with the filters it cannot
    // draw.
    //
    // References:
    // - ADR-1304 D3, the maintainer's decision of 2026-11-30: the CPU path runs its own versions only for the package's shader of each name.
    #[cfg(feature = "filters")]
    #[test]
    fn the_cpu_path_draws_only_the_package_s_scanlines_and_mask() {
        let top = shader_folder("local");
        let (etc, share) = (top.join("etc"), top.join("share"));
        for d in [&etc, &share] {
            std::fs::create_dir_all(d).unwrap_or_default();
            let _ =
                std::fs::set_permissions(d, std::os::unix::fs::PermissionsExt::from_mode(0o755));
        }
        for (name, text) in TEST_SHADERS {
            write_0644(&share.join(name), text);
        }
        write_0644(&etc.join("scanlines.vtshader"), TEST_SHADERS[0].1);
        write_0644(
            &top.join("crt.vtlook"),
            "version = 1\n[spatial scanlines]\n[spatial bend]\n[spatial mask]\n",
        );
        let mut active = listed(
            &share,
            &["scanlines.vtshader", "bend.vtshader", "mask.vtshader"],
        );
        active.push(etc.join("scanlines.vtshader"));
        let (mut chosen, said) =
            read_test_vtlook("console", "crt", (&[&top], &[&etc, &share]), &top, &active);
        assert_eq!(said, None);
        let cpu: Vec<&str> = chosen
            .cpu_filters()
            .iter()
            .map(|f| f.declaration.name)
            .collect();
        assert_eq!(cpu, ["mask"]);
        assert_eq!(
            chosen.cpu_skip("desk"),
            Some(format!(
                "vtlook crt ({}): display group desk draws the vtlook without the spatial filters scanlines and bend. The CPU path does not draw these filters",
                top.join("crt.vtlook").display()
            ))
        );
        let _ = std::fs::remove_dir_all(&top);
    }

    // A spatial filter whose shader file is missing, or that the batch
    // does not list, drops the head to the built-in vtlook, with one line
    // that names the file vtium looked for. A planned name with no file
    // still reads, as planned.
    //
    // References:
    // - ADR-1304 D6: any error drops the head to the built-in vtlook.
    // - ADR-1304 D15: a name with no shader file is an error of the reading stage.
    #[cfg(feature = "filters")]
    #[test]
    fn a_missing_shader_file_drops_the_head_to_the_built_in_vtlook() {
        let dir = shader_folder("missing");
        write_0644(
            &dir.join("wobbly.vtlook"),
            "version = 1\n[color tint]\n[spatial wobble]\n",
        );
        write_0644(&dir.join("bent.vtlook"), "version = 1\n[spatial bend]\n");
        let (chosen, said) = read_test_vtlook("console", "wobbly", (&[&dir], &[&dir]), &dir, &[]);
        assert_eq!(chosen, Chosen::default());
        assert!(
            said.as_deref()
                .is_some_and(|s| s.contains("wobble.vtshader")
                    && s.ends_with("display group console draws the built-in vtlook instead")),
            "{said:?}"
        );
        // bend.vtshader is there, but the batch does not list it
        let (chosen, said) = read_test_vtlook("console", "bent", (&[&dir], &[&dir]), &dir, &[]);
        assert_eq!(chosen, Chosen::default());
        assert!(
            said.as_deref().is_some_and(
                |s| s.ends_with("display group console draws the built-in vtlook instead")
            ),
            "{said:?}"
        );
        let (chosen, said) = read_test_vtlook(
            "console",
            "bent",
            (&[&dir], &[&dir]),
            &dir,
            &listed(&dir, &["bend.vtshader"]),
        );
        assert_eq!((spatial_names(&chosen), said), (vec!["bend"], None));
        // a planned filter with no shader file reads as planned
        write_0644(&dir.join("soft.vtlook"), "version = 1\n[spatial sharpen]\n");
        let (chosen, said) = read_test_vtlook("console", "soft", (&[&dir], &[&dir]), &dir, &[]);
        assert_eq!(said, None);
        assert!(
            chosen
                .vtlook
                .is_some_and(|l| l.spatial.is_empty() && l.planned.len() == 1)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // A chain whose reach passes the cap at a display's size is an error
    // of the checking stage, which names the size; at a smaller size the
    // same vtlook builds its chain.
    //
    // References:
    // - ADR-1304 D3: the cap of 256 pixels on a chain's reach.
    // - ADR-1304 D6: a chain past a cap at the size of one of the head's displays is an error of the checking stage.
    #[cfg(all(feature = "filters", feature = "gpu"))]
    #[test]
    fn a_chain_past_the_reach_cap_at_a_display_s_size_is_an_error_of_the_vtlook() {
        let dir = shader_folder("cap");
        write_0644(
            &dir.join("far.vtlook"),
            "version = 1\n[spatial bend]\nspread = 50\n",
        );
        let (chosen, said) = read_test_vtlook(
            "console",
            "far",
            (&[&dir], &[&dir]),
            &dir,
            &listed(&dir, &["bend.vtshader"]),
        );
        assert_eq!(said, None);
        assert!(chosen.chain_at(512, 300).is_ok(), "a reach of 256 at 512");
        let failure = chosen.chain_at(514, 300).err();
        let line = failure
            .as_ref()
            .and_then(|f| vtlook::log_line(f, "console"));
        assert!(
            line.as_deref().is_some_and(|l| l.starts_with(&format!(
                "vtlook far ({}): checking: at 514x300:",
                dir.join("far.vtlook").display()
            )) && l
                .ends_with("display group console draws the built-in vtlook instead")),
            "{line:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // A fresh install lists the shaders the package ships, so a head whose
    // look names the crt preset reads it with every one of its shaders, and
    // a display on the GPU path gets the chain of all four.
    //
    // References:
    // - ADR-1304 D15: a shader draws only while the batch lists it.
    #[cfg(all(feature = "filters", feature = "gpu"))]
    #[test]
    fn a_head_with_the_crt_preset_on_a_fresh_install_gets_its_chain() {
        use std::os::unix::fs::PermissionsExt;
        use vtium_render::gpu::Spatial;
        use vtium_settings::batch::{Batch, Entry};
        let install = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("install");
        let dir = shader_folder("fresh-crt");
        let (looks, shaders) = (dir.join("looks"), dir.join("shaders"));
        for folder in [&looks, &shaders] {
            std::fs::create_dir_all(folder).unwrap_or_default();
            let _ = std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o755));
        }
        let crt = std::fs::read_to_string(install.join("looks/crt.vtlook")).unwrap_or_default();
        write_0644(&looks.join("crt.vtlook"), &crt);
        for entry in std::fs::read_dir(install.join("shaders"))
            .into_iter()
            .flatten()
        {
            let path = entry.map(|e| e.path()).unwrap_or_default();
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            if let Some(name) = path.file_name() {
                write_0644(&shaders.join(name), &text);
            }
        }
        let none = std::path::Path::new("/nonexistent/vtium-look-fresh-crt");
        let fresh = Batch::fresh_install(none, none, &shaders, None, &[], none);
        let active: Vec<std::path::PathBuf> = fresh
            .entries()
            .iter()
            .map(|Entry::Path(p)| p.clone())
            .collect();
        let (chosen, said) =
            read_test_vtlook("console", "crt", (&[&looks], &[&shaders]), &dir, &active);
        assert_eq!(said, None);
        let filters = ["scanlines", "curvature", "glow", "mask"];
        assert_eq!(spatial_names(&chosen), filters);
        let pieces: Vec<String> = match chosen.chain_at(1280, 800) {
            Ok(Spatial::Chain(c)) => c.pieces().iter().map(|p| p.name().to_owned()).collect(),
            _ => Vec::new(),
        };
        assert_eq!(pieces, filters, "crt's chain at 1280x800");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
