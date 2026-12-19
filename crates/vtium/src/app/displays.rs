//! How a display joins a head and leaves it: a video device's displays come
//! and go, each walks the rules to the head it joins, and the head lays its
//! displays out again and gives each one its colors.

use std::path::{Path, PathBuf};

use super::words;
use vtium_platform::display::{DPI_ASSUMED, DisplayId, Dpms};
#[cfg(feature = "filters")]
use vtium_render::Depth;
use vtium_render::{Config as RenderConfig, Orientation};

use crate::config::keys;
use crate::font;
use crate::head::view::View;
use crate::head::{Head, place_display};
use crate::layout;
use crate::painter::Painter;
use crate::term::requests::Answer;
use crate::video::Video;

use super::App;
use super::devices::depth;
use super::drawing::{display_line, rule_lines};
use super::fonts::draw_height;

impl App {
    /// Adds a video device, woken while the VT is ours and no hand-over
    /// holds its place, and else put to sleep, which lets go of the DRM
    /// master a card's open took; the VT's acquire, or the hand-over's
    /// end, wakes it (vtium/vtium#139).
    pub fn add_video(&mut self, node: PathBuf, mut video: Box<dyn Video>) {
        if let Some(check) = self.vt.release_check() {
            video.set_interrupt(check);
        }
        // A card a hand-over gave up stays asleep until the hand-over ends
        // (ADR-1401 D16).
        if self.awake && !self.hand_overs.given_up(&node) {
            if let Err(e) = video.wake_up() {
                words::cannot_wake(node.display(), &e, crate::log_to::warn(module_path!()));
            }
        } else {
            video.sleep();
        }
        self.videos.insert(node, video);
    }

    /// Lets go of each card the kernel removed, as drm2d finds at the first
    /// ioctl that answers ENODEV, which closes its file, so a card added
    /// next can take its number. udev's report of the removal may come
    /// later, or early in boot never. Its displays' removals, drained or
    /// not, go with it.
    pub(super) fn let_go_of_gone_cards(&mut self) {
        let gone: Vec<PathBuf> = self
            .videos
            .iter()
            .filter(|(_, v)| v.gone())
            .map(|(node, _)| node.clone())
            .collect();
        for node in gone {
            log::info!(
                "{}: the kernel removed the card, and vtium released the card",
                node.display()
            );
            self.remove_video(&node);
        }
    }

    /// Removes a video device and its displays, or its wait for the seat
    /// manager, and lets the VT close it.
    pub fn remove_video(&mut self, node: &Path) {
        self.waiting_videos.remove(node);
        self.videos.remove(node);
        self.vt.close_device(node);
        self.cards.remove(node);
        self.lit.retain(|(n, _), _| n != node);
        self.unlit.retain(|(n, _), _| n != node);
        self.dark.retain(|(n, _), _| n != node);
        self.guard_lit.take_if(|((n, _), _)| n == node);
        self.guard_due = true;
        for h in 0..self.heads.len() {
            let lost = self
                .heads
                .get_mut(h)
                .is_some_and(|head| head.drop_views(|(n, _)| n == node));
            if lost {
                self.relayout(h);
            }
        }
        self.retaking.remove(node);
        if let Some(r) = &mut self.releasing {
            r.remove(node);
        }
    }

    /// The rules' identity of the display `id` of `node`, its place in
    /// its card's list the place among the displays its device lists, in
    /// the kernel's order of connectors, whatever their object ids.
    fn identity(&self, node: &Path, id: DisplayId) -> Option<vtium_settings::Identity> {
        let video = self.videos.get(node)?;
        let card = self.cards.get(node).cloned().unwrap_or_default();
        let order = video
            .displays()
            .iter()
            .position(|&d| d == id)
            .map_or(u32::MAX, |i| u32::try_from(i).unwrap_or(u32::MAX));
        Some(match video.identity(id) {
            Some(named) => vtium_devices::display(&named, &card, order),
            None => vtium_devices::unnamed_display(&video.name(id), &card, order),
        })
    }

    /// The head the display `id` of `node` joins, by the first rule that
    /// matches it, with the display as the rules saw it; a display the
    /// rules leave dark is set off and logged ([`place_display`]).
    fn head_for(
        &mut self,
        node: &Path,
        id: DisplayId,
    ) -> Option<(usize, vtium_settings::Identity)> {
        let display = self.identity(node, id)?;
        let key = (node.to_owned(), id);
        if let Some((_, h)) = self.guard_lit.as_ref().filter(|(k, _)| *k == key) {
            return Some((*h, display));
        }
        let notice = display
            .connector
            .clone()
            .and_then(|c| self.notices.get(&(node.to_owned(), c)))
            .filter(|n| !n.parked);
        if let Some(n) = notice {
            return Some((n.head, display));
        }
        match place_display(&self.rules, &self.vt_heads, &display) {
            Ok(h) => Some((h, display)),
            Err(line) => {
                log::info!("{line}");
                self.dark.insert(key, display);
                self.guard_due = true;
                self.darken();
                None
            }
        }
    }

    /// Sets off each display a device announced that the rules leave
    /// dark, after a wake-up or an unblank lit it: a DRM card never
    /// announces one ([`open_video`]), a framebuffer does.
    pub(super) fn darken(&mut self) {
        for (node, id) in self.dark.keys() {
            if self.hand_overs.given_up(node) {
                continue;
            }
            if let Some(video) = self.videos.get_mut(node)
                && let Err(e) = video.set_dpms(*id, Dpms::Off)
            {
                words::cannot_set_display_off(
                    video.name(*id),
                    &e,
                    crate::log_to::warn(module_path!()),
                );
            }
        }
    }

    pub(super) fn add_display(&mut self, node: &Path, id: DisplayId) {
        let Some(video) = self.videos.get(node) else {
            return;
        };
        let Some(size) = video.size(id) else {
            return;
        };
        let refresh = video.refresh_mhz(id);
        let (backend, name) = (video.backend(), video.name(id));
        let levels = video.levels(id);
        let measured = video.dpi(id).is_some();
        let Some((h, display)) = self.head_for(node, id) else {
            return;
        };
        if !measured
            && self.configured_dpi(h).is_none()
            && self.assumed.insert((node.to_owned(), id))
        {
            words::no_physical_size(&name, DPI_ASSUMED, |line| crate::warn::warn(line));
        }
        self.choose_font_adding(h, Some(size));
        // the display draws the pointer theme of its head's look
        let pointers = self.pointer_store(h);
        let Some(head) = self.heads.get(h) else {
            return;
        };
        let Ok(face) = head.face(head.font_size.max(1), &self.locale) else {
            words::cannot_load_font_display(&name, crate::log_to::error(module_path!()));
            return;
        };
        let font = head.font_at(face, &self.config);
        let view = View::new(
            id,
            font,
            size,
            refresh,
            RenderConfig {
                depth: depth(&self.head_config(h), levels),
                ..head.render_config(&self.config)
            },
            self.measure(),
            pointers,
        );
        let key = (node.to_owned(), id);
        // taken before the display joins, so the layout logs the lines of
        // the displays it moves, and the new display's line follows below
        let before = self.layout_of(h);
        if let Some(head) = self.heads.get_mut(h) {
            head.views.insert(key.clone(), view);
        }
        #[cfg(feature = "filters")]
        self.give_colors(h, &key);
        if !self.lay_out(h) {
            if let Some(head) = self.heads.get_mut(h) {
                head.drop_views(|k| *k == key);
            }
            return;
        }
        self.layout_moved(h, &before);
        // Lit once it draws, so the focus never starts on a head whose
        // display could not be set up.
        if !self.focus_settled {
            self.start_lit.insert(key.clone(), display.clone());
        }
        self.lit.insert(key.clone(), display);
        if let Some(head) = self.heads.get_mut(h) {
            head.black_and_white_joins(&key, &name);
        }
        self.focus_due = true;
        self.guard_due = true;
        // the line names the path that draws the display (ADR-1303 D10):
        // a render thread that has not told the loop its path yet logs it
        // with the head's other display lines once it has. The rule
        // checker's findings on the display follow its line (ADR-1301 D8).
        self.painter(h);
        if let Some(head) = self.heads.get(h)
            && let Some(v) = head.views.get(&key)
            && head.painter.as_ref().is_none_or(Painter::known)
        {
            let path = head.painter.as_ref().map(Painter::path).unwrap_or_default();
            display_line(&name, backend, path, v);
            rule_lines(head, &name, v);
        }
    }

    /// Lays head `h` out again, as [`App::lay_out`] does, and then logs the
    /// display line again for each display the layout moved to another
    /// grid, cell or orientation, or left with other pixels over
    /// ([`App::layout_moved`]). A turn, a new
    /// mode after a VT switch or a modeset, a display that comes or goes, a
    /// console that opens, and a change of font or size all lay the head
    /// out here. Returns what [`App::lay_out`] returns.
    pub(super) fn relayout(&mut self, h: usize) -> bool {
        let before = self.layout_of(h);
        let laid = self.lay_out(h);
        self.layout_moved(h, &before);
        laid
    }

    /// Lays head `h` out again, as [`App::relayout`] does, for a font
    /// set's cell that came after the wait ([`App::late_cell`]), and then
    /// logs the display line again for each of its displays, moved or not
    /// ([`App::layout_told`]). Returns what [`App::lay_out`] returns.
    pub(super) fn relayout_told(&mut self, h: usize) -> bool {
        let laid = self.lay_out(h);
        self.layout_told(h);
        laid
    }

    /// Sets each of head `h`'s displays' font and its grid from the base
    /// height, as [`layout::layout`] decides, and its terminal and its pty
    /// at the grid. Returns false, changing nothing, when the base font
    /// cannot be found.
    fn lay_out(&mut self, h: usize) -> bool {
        if self.heads.get(h).is_none_or(|head| head.views.is_empty()) {
            // nothing to lay out, but a switch still changed the font
            let locale = self.locale.as_str();
            if let Some(head) = self.heads.get_mut(h) {
                let name = head.chosen().name(head.font_size, locale).to_owned();
                head.name_font(&name);
            }
            return true;
        }
        self.choose_font(h);
        let dpi = self.dpi(h);
        self.chain_font(h, dpi);
        // A console that the head shows while it waits for the cell of the
        // font set an OSC 50 switch chose would otherwise report the new
        // name with the cell the head keeps. So that console holds its
        // replies too, until the wait ends and `end_cell_waits` sends
        // them from the new cell. The console that made the switch holds
        // its replies already, and a second hold changes nothing.
        if self
            .heads
            .get(h)
            .is_some_and(|head| head.switched.is_some())
            && self.waits_for_cell(h)
            && let Some(head) = self.heads.get_mut(h)
        {
            head.console.session.answer(Answer::HoldReplies);
        }
        let App {
            heads,
            config,
            locale,
            ..
        } = self;
        let Some(head) = heads.get_mut(h) else {
            return true;
        };
        let locale = locale.as_str();
        let sizes: Vec<(u32, u32)> = head.views.values().map(|v| v.size).collect();
        head.font_size = draw_height(head, dpi, locale);
        let selected = font::select(head.font_size, head.has_font, |x| head.face(x, locale));
        let base = match selected {
            Ok((face, base)) => {
                if !head.has_font {
                    for (range, n) in vtium_font::Coverage::new(|r| face.coverage(r)).partial() {
                        words::font_covers_part(n.covered, n.total, range, |line| {
                            crate::warn::warn(line)
                        });
                    }
                }
                head.has_font = true;
                head.step = face.size_step();
                base
            }
            Err(e) => {
                words::cannot_load_font(&e, crate::log_to::error(module_path!()));
                return false;
            }
        };
        head.font_size = base;
        let name = head.chosen().name(base, locale).to_owned();
        head.name_font(&name);
        let cell = |head: &Head, at: u32| {
            head.face(at, locale).ok().map(|f| {
                let c = f.cell();
                (c.width, c.height)
            })
        };
        let turned = matches!(head.orientation, Orientation::Right | Orientation::Left);
        let Some(l) = layout::layout(&sizes, turned, head.asked, base, head.step, |at| {
            cell(head, at)
        }) else {
            return true;
        };
        head.cell = cell(head, base).unwrap_or(head.cell);
        let render = head.render_config(config);
        let keys: Vec<(PathBuf, DisplayId)> = head.views.keys().cloned().collect();
        let refont = std::mem::take(&mut head.refont);
        for (key, height) in keys.into_iter().zip(l.heights) {
            let orientation = head.orientation;
            let stale = head
                .views
                .get(&key)
                .is_some_and(|v| refont || v.height != height || v.orientation != orientation);
            if !stale {
                continue;
            }
            let Ok(face) = head.face(height, locale) else {
                continue;
            };
            let font = head.font_at(face, config);
            if let Some(v) = head.views.get_mut(&key) {
                v.rebuild(font, height, render);
            }
        }
        head.resize(l.grid);
        self.bound_pointers();
        self.ask_glyphs(h);
        true
    }

    /// Each pointer moves within the grid of the head it delivers to, and
    /// a pointer added later within the focus's until it is placed.
    pub(super) fn bound_pointers(&mut self) {
        let Some(input) = &mut self.input else {
            return;
        };
        for (h, head) in self.heads.iter().enumerate() {
            let (w, ht) = head.pixels(head.grid);
            if self.focus == Some(h) {
                input.set_pointer_max(w, ht);
            }
            input.set_pointer_max_of(
                &self.routes.devices_of(&self.vt_heads, h, self.focus),
                w,
                ht,
            );
        }
    }

    /// Checks display `key` of head `h` against the requirements of the
    /// head's vtlook, and hands the display's view the vtlook's color table
    /// when the display meets them, else the built-in vtlook. On the GPU
    /// path the view also takes the chain of the vtlook's spatial filters,
    /// built at the size of the display's upright frame. A chain that
    /// passes a cap at that size, or whose reach the size leaves no whole
    /// number, is an error of the vtlook: vtium logs it, and the whole head
    /// draws the built-in vtlook until its vtlook is chosen again. On the
    /// CPU path the view takes the package's scanlines and mask among the
    /// vtlook's spatial filters, and vtium logs once for the head the
    /// spatial filters that path does not draw. vtium runs
    /// the check when the display joins the head, at each modeset that may
    /// change the display's size, refresh or depth, and each time the head
    /// moves between the GPU path and the CPU path. A display that stops
    /// meeting the requirements draws the built-in vtlook, with the line
    /// that names the requirement it misses, and a display that meets them
    /// again draws the vtlook again, with no reread of the vtlook. vtium
    /// logs each new answer once, so a check that gives the same answer
    /// logs nothing.
    ///
    /// A display on the GPU path that takes the vtlook also asks for the
    /// frame-rate floor's run, which the GPU path makes after the
    /// display's next frame. The check is where the run is asked for, so
    /// it runs at a load and at a change, never at each frame. A display
    /// that misses its floor draws the built-in vtlook until the next
    /// check ([`View::floor_judged`]).
    ///
    /// The display's depth is its drawing's: 1 bit, gray, or for a color
    /// display the bits a pixel of its buffer holds, so a 16-bit
    /// framebuffer counts as 16. Its density comes from `display-dpi`,
    /// else from the size the display reports, else vtium assumes 96.
    ///
    /// References:
    /// - ADR-1304 D7: when vtium checks a display against the requirements, and how it judges depth, size, density and the path.
    /// - ADR-1304 D3: each display's reach is worked out at its size when vtium sets its pipeline up, and a head on the CPU path logs its skip once.
    /// - ADR-1304 D6: any error drops the whole head to the built-in vtlook.
    /// - ADR-1304 D16: the run of 8 frames when a look loads or a display changes, and the fallback for one display.
    #[cfg(feature = "filters")]
    pub(super) fn give_colors(&mut self, h: usize, key: &(PathBuf, DisplayId)) {
        use vtium_settings::vtlook::Depth as Needs;
        let Some(video) = self.videos.get(&key.0) else {
            return;
        };
        let name = video.name(key.1);
        let (levels, bits, reported) = (
            video.levels(key.1),
            video.buffer_bits(key.1),
            video.dpi(key.1),
        );
        let Some(size) = video
            .size(key.1)
            .or_else(|| Some(self.heads.get(h)?.views.get(key)?.size))
        else {
            return;
        };
        let depth = match depth(&self.head_config(h), levels) {
            Depth::One => Needs::One,
            Depth::Gray(_) => Needs::Gray,
            Depth::Color => match bits {
                Some(1) => Needs::One,
                Some(b) if b <= 16 => Needs::Sixteen,
                _ => Needs::TwentyFour,
            },
        };
        let turned = self
            .heads
            .get(h)
            .is_some_and(|head| matches!(head.orientation, Orientation::Right | Orientation::Left));
        let dpi = self
            .configured_dpi(h)
            .or_else(|| {
                let (across, down) = reported?;
                Some(if turned { across } else { down })
            })
            .unwrap_or(DPI_ASSUMED);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the clamp holds the rounded density within u32"
        )]
        let dpi = dpi.round().clamp(0.0, f64::from(u32::MAX)) as u32;
        let display = crate::head::look::Display {
            name: &name,
            size,
            depth,
            dpi,
            gpu: self.draws_on_gpu(h),
        };
        #[cfg(feature = "gpu")]
        let machine = self.head_config(h).look_min_fps();
        let Some(head) = self.heads.get_mut(h) else {
            return;
        };
        let (table, line) = head.vtlook.table_for(&display);
        let again = head.vtlook.met_again(&display);
        let meets = line.is_none();
        #[cfg(feature = "gpu")]
        let spatial = if display.gpu && meets {
            // the upright frame, which the shaders read, is the frame
            // before the display's turn
            let (w, ht) = if turned { (size.1, size.0) } else { size };
            match head.vtlook.chain_at(w, ht) {
                Ok(spatial) => spatial,
                Err(failure) => {
                    if let Some(said) = vtium_settings::vtlook::log_line(&failure, head.name()) {
                        log::warn!(target: "look", "{said}");
                    }
                    head.vtlook = crate::head::look::Chosen::default();
                    self.give_colors_again(h);
                    return;
                }
            }
        } else {
            vtium_render::gpu::Spatial::None
        };
        let name = head.name().to_owned();
        if !display.gpu
            && meets
            && let Some(said) = head.vtlook.cpu_skip(&name)
        {
            log::info!(target: "look", "{said}");
        }
        // the CPU path draws the package's scanlines and mask
        let spatial_cpu = match !display.gpu && meets {
            true => head.vtlook.cpu_spatial(),
            false => Vec::new(),
        };
        // A display on the GPU path that takes the vtlook is measured
        // against its frame-rate floor; a 1-bit display draws on the CPU
        // path, which counts the floor as met.
        #[cfg(feature = "gpu")]
        let floor = match display.gpu && meets && depth != Needs::One {
            true => head.vtlook.floor_run(
                &display,
                machine,
                head.views.get(key).and_then(|v| v.refresh),
                head.look_clock,
            ),
            false => None,
        };
        #[cfg(feature = "gpu")]
        let measures = floor.is_some();
        let Some(view) = head.views.get_mut(key) else {
            return;
        };
        view.set_colors(table);
        let moved = view.set_spatial_cpu(spatial_cpu);
        #[cfg(feature = "gpu")]
        view.set_spatial(spatial);
        #[cfg(feature = "gpu")]
        view.ask_floor(floor);
        if view.set_unmet(line.clone()).is_some()
            && let Some(said) = line.or(again)
        {
            log::info!(target: "look", "{said}");
        }
        // a head that just moved to the CPU path drew its last frame
        // without the filters, and may have nothing to draw for a while;
        // the floor's run goes with the display's next frame
        if moved {
            head.draw_now = true;
        }
        #[cfg(feature = "gpu")]
        if measures {
            head.draw_now = true;
        }
    }

    /// Checks each display of head `h` against the requirements of the
    /// head's vtlook again, as [`App::give_colors`] does, after the head
    /// moved between the GPU path and the CPU path.
    #[cfg(feature = "filters")]
    pub(super) fn give_colors_again(&mut self, h: usize) {
        let keys: Vec<_> = self
            .heads
            .get(h)
            .map(|head| head.views.keys().cloned().collect())
            .unwrap_or_default();
        for key in &keys {
            self.give_colors(h, key);
        }
    }

    /// Whether head `h` draws on the GPU path, as a vtlook's `gpu`
    /// requirement judges it: the path its render thread reported, once it
    /// has, and the path the head is set up for until then, so that a
    /// display that joins before the render thread starts is judged by
    /// the path it is about to draw on. A head whose render thread could
    /// not start draws on the CPU path.
    #[cfg(feature = "filters")]
    pub(super) fn draws_on_gpu(&self, h: usize) -> bool {
        let Some(head) = self.heads.get(h) else {
            return false;
        };
        match &head.painter {
            Some(painter) if painter.known() => painter.path() == crate::painter::Path::Gpu,
            _ if head.painter_refused => false,
            _ => matches!(self.gpu_source(h), Ok(Some(_))),
        }
    }

    /// vtium-config includes the draft's effective display-dpi in the trial look. If the trial omits it, the installed file's top-level value no longer applies to this group. A command-line value still applies.
    fn configured_dpi(&self, h: usize) -> Option<f64> {
        if let Some(laid) = self.laid_for(h)
            && matches!(
                self.config.origin(&keys::DISPLAY_DPI),
                Some(crate::config::Origin::File { .. })
            )
            && !laid
                .look
                .settings
                .iter()
                .any(|s| s.key.name == keys::DISPLAY_DPI.name)
        {
            return None;
        }
        self.head_config(h)
            .number(&keys::DISPLAY_DPI)
            .map(|d| d as f64)
    }

    /// The density head `h`'s points convert at (the operator's decision
    /// on vtium/vtium#145): `display-dpi`; else the lowest of the head's
    /// displays', each one's measured down its rows as vtium draws it, or
    /// [`DPI_ASSUMED`] where it measures none; [`DPI_ASSUMED`] with no
    /// display.
    pub(super) fn dpi(&self, h: usize) -> f64 {
        if let Some(dpi) = self.configured_dpi(h) {
            return dpi;
        }
        let Some(head) = self.heads.get(h) else {
            return DPI_ASSUMED;
        };
        let turned = matches!(head.orientation, Orientation::Right | Orientation::Left);
        head.views
            .keys()
            .map(|(node, id)| {
                let measured = self.videos.get(node).and_then(|v| v.dpi(*id));
                measured.map_or(
                    DPI_ASSUMED,
                    |(across, down)| if turned { across } else { down },
                )
            })
            .reduce(f64::min)
            .unwrap_or(DPI_ASSUMED)
    }

    /// The head holding the display `id` of `node`.
    pub(super) fn head_of(&self, node: &Path, id: DisplayId) -> Option<usize> {
        let key = (node.to_owned(), id);
        self.heads
            .iter()
            .position(|head| head.views.contains_key(&key))
    }
}
