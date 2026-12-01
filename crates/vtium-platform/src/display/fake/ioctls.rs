//! How the stand-in card answers each call of `Kms`, refusing what the
//! kernel refuses: the checks a commit, a legacy CRTC set, a page flip and
//! a framebuffer must pass, the values of a connector's color properties,
//! and every call once the kernel removed the card.

use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::rc::Rc;
use std::sync::Arc;

use drm_ffi::{
    DRM_CAP_CURSOR_HEIGHT, DRM_CAP_CURSOR_WIDTH, DRM_CAP_DUMB_BUFFER, DRM_CLIENT_CAP_ATOMIC,
    DRM_CLIENT_CAP_CURSOR_PLANE_HOTSPOT, DRM_CLIENT_CAP_UNIVERSAL_PLANES, DRM_MODE_PAGE_FLIP_EVENT,
};
use rustix::io::Errno;

use super::super::kms::{
    ConnectorRead, CrtcEvent, Dumb, Encoder, Kms, Object, Request, Resources, SetCrtc,
};
use super::super::{Mode, lock};
use super::state::COLORSPACES;
use super::{
    BufferCall, Commit, FakeCard, ListRead, Mapping, PRIMARY, RemoveFb, State, err, mode_of,
};

/// The names of the connector properties that set its color state.
const COLOR_PROPS: [&str; 3] = ["Colorspace", "HDR_OUTPUT_METADATA", "max bpc"];

/// Why the kernel refuses setting connector `conn`'s color property `name`
/// to `value`, if it does: a property the connector does not have with
/// ENOENT (`drm_mode_obj_find_prop_id`), and with EINVAL a `Colorspace`
/// that is not one of its enumerators or a `max bpc` outside its range
/// (`drm_property_change_valid_get`), an `HDR_OUTPUT_METADATA` blob the
/// card does not hold (`drm_property_replace_blob_from_id`), or a property
/// [`State::color_refused`] names.
fn color_refusal(s: &State, conn: u32, name: &str, value: u64) -> Option<Errno> {
    let Some(color) = s.color.get(&conn) else {
        return Some(Errno::NOENT);
    };
    let valid = match name {
        "Colorspace" => COLORSPACES.contains(&value),
        "HDR_OUTPUT_METADATA" => {
            value == 0 || u32::try_from(value).is_ok_and(|b| s.blobs.contains_key(&b))
        }
        _ => (color.bpc_range.0..=color.bpc_range.1).contains(&value),
    };
    let refused = s.color_refused.iter().any(|&(c, n)| c == conn && n == name);
    if !valid || refused {
        return Some(Errno::INVAL);
    }
    None
}

/// Sets connector `conn`'s color property `name` to `value`.
fn set_color(s: &mut State, conn: u32, name: &str, value: u64) {
    if let Some(color) = s.color.get_mut(&conn) {
        match name {
            "Colorspace" => color.colorspace = value,
            "HDR_OUTPUT_METADATA" => color.hdr_metadata = value,
            _ => color.max_bpc = value,
        }
    }
}

/// Whether the framebuffer `fb`, of a size the card knows, is narrower or
/// shorter than `mode`, as `drm_crtc_check_viewport` refuses for a legacy
/// CRTC set or page flip.
fn smaller_than(s: &State, fb: u32, mode: &Mode) -> bool {
    let (w, h) = mode.size();
    s.fbs.get(&fb).is_some_and(|&(fw, fh)| w > fw || h > fh)
}

/// Whether a plane `commit` leaves on a CRTC with a framebuffer reads past
/// that framebuffer's edge, as `drm_atomic_plane_check` refuses: its source
/// rectangle, the commit's values over those the plane holds, does not lie
/// inside the framebuffer.
fn commit_reads_past_a_framebuffer(s: &State, commit: &Commit) -> bool {
    let set = |p: u32| commit.props.iter().any(|(o, _, _)| *o == p);
    s.planes.keys().filter(|&&p| set(p)).any(|&p| {
        let fb = commit
            .get(p, "FB_ID")
            .map_or(s.plane_fb.get(&p).copied(), |v| u32::try_from(v).ok())
            .unwrap_or(0);
        let crtc = commit
            .get(p, "CRTC_ID")
            .map_or(s.plane_crtc.get(&p).copied(), |v| u32::try_from(v).ok())
            .unwrap_or(0);
        let Some(&(fw, fh)) = s.fbs.get(&fb).filter(|_| crtc != 0) else {
            return false;
        };
        let [x, y, w, h] = SRC.map(|name| {
            commit
                .get(p, name)
                .or_else(|| s.plane_src.get(&(p, name)).copied())
                .unwrap_or(0)
        });
        let (fw, fh) = (u64::from(fw) << 16, u64::from(fh) << 16);
        w > fw || x > fw - w || h > fh || y > fh - h
    })
}

/// Whether `commit` puts a framebuffer wider or taller than
/// [`State::scanout_most`] on a plane.
fn commit_shows_a_framebuffer_past_scanout(s: &State, commit: &Commit) -> bool {
    let (most_w, most_h) = s.scanout_most;
    let past = |size: u32, most: u32| most != 0 && size > most;
    commit
        .props
        .iter()
        .filter(|(o, n, _)| n == "FB_ID" && s.planes.contains_key(o))
        .filter_map(|(_, _, v)| u32::try_from(*v).ok())
        .filter_map(|fb| s.fbs.get(&fb))
        .any(|&(w, h)| past(w, most_w) || past(h, most_h))
}

/// Whether `commit` sets a plane's source rectangle to start anywhere but
/// its framebuffer's corner.
fn commit_moves_a_source_rectangle(commit: &Commit) -> bool {
    commit
        .props
        .iter()
        .any(|(_, n, v)| (n == "SRC_X" || n == "SRC_Y") && *v != 0)
}

/// Whether `commit` puts a plane or a connector on a CRTC the card does
/// not have, which the kernel refuses with EACCES as it sets the property
/// (`drm_atomic_plane_set_property`, `drm_atomic_connector_set_property`).
fn commit_names_a_crtc_the_card_lacks(s: &State, commit: &Commit) -> bool {
    commit.props.iter().any(|(o, n, v)| {
        let on = s.planes.contains_key(o) || s.connectors.contains_key(o);
        let crtc = u32::try_from(*v).unwrap_or(u32::MAX);
        on && n == "CRTC_ID" && *v != 0 && !s.crtcs.contains(&crtc)
    })
}

/// Whether `commit` puts a plane on a CRTC outside the plane's possible
/// CRTCs, as `drm_atomic_plane_check` refuses.
fn commit_puts_a_plane_on_a_crtc_it_cannot_drive(s: &State, commit: &Commit) -> bool {
    s.planes.iter().any(|(&p, plane)| {
        let crtc = commit.get(p, "CRTC_ID").unwrap_or(0);
        let bit = s
            .crtcs
            .iter()
            .position(|&c| u64::from(c) == crtc)
            .map(|i| 1u32 << i);
        bit.is_some_and(|bit| plane.crtcs & bit == 0)
    })
}

/// A plane's source rectangle: its corner, then its width and height.
const SRC: [&str; 4] = ["SRC_X", "SRC_Y", "SRC_W", "SRC_H"];

impl State {
    /// A planted error `e` is about to be returned: ENODEV says the
    /// kernel removed the card, so every ioctl after it fails so too.
    fn planted(&mut self, e: Errno) {
        if e == Errno::NODEV {
            self.kernel_removed = true;
            self.answered_nodev = true;
        }
    }
}

impl FakeCard {
    /// Refuses an ioctl with ENODEV once the kernel removed the card, and
    /// counts it.
    fn unplugged(&self, call: &'static str) -> io::Result<()> {
        let mut s = self.state.borrow_mut();
        match s.remove_after {
            Some(0) => {
                s.kernel_removed = true;
                s.remove_after = None;
            }
            Some(n) => s.remove_after = Some(n - 1),
            None => {}
        }
        if s.kernel_removed {
            s.answered_nodev = true;
            s.calls_removed.push(call);
            return Err(err(Errno::NODEV));
        }
        Ok(())
    }
}

impl Kms for FakeCard {
    type Map = Mapping;

    fn fd(&self) -> Rc<OwnedFd> {
        Rc::clone(&self.events.0)
    }

    fn removed(&self) -> bool {
        self.state.borrow().answered_nodev
    }

    fn set_client_cap(&self, cap: u32, _on: bool) -> io::Result<()> {
        self.unplugged("set_client_cap")?;
        let s = self.state.borrow();
        let ok = match cap {
            DRM_CLIENT_CAP_UNIVERSAL_PLANES => s.universal,
            DRM_CLIENT_CAP_ATOMIC => s.atomic,
            DRM_CLIENT_CAP_CURSOR_PLANE_HOTSPOT => s.hotspot,
            _ => false,
        };
        if ok { Ok(()) } else { Err(err(Errno::INVAL)) }
    }

    fn cap(&self, cap: u32) -> io::Result<u64> {
        self.unplugged("cap")?;
        if self.state.borrow().failing.contains(&"cap") {
            return Err(err(Errno::IO));
        }
        match cap {
            DRM_CAP_DUMB_BUFFER => Ok(1),
            DRM_CAP_CURSOR_WIDTH | DRM_CAP_CURSOR_HEIGHT => {
                Ok(match self.state.borrow().cursor_side {
                    0 => 256,
                    side => side,
                })
            }
            _ => Err(err(Errno::INVAL)),
        }
    }

    fn set_master(&self) -> io::Result<()> {
        self.unplugged("set_master")?;
        let mut s = self.state.borrow_mut();
        if s.master_elsewhere {
            return Err(err(Errno::BUSY));
        }
        s.master = true;
        Ok(())
    }

    fn drop_master(&self) -> io::Result<()> {
        self.unplugged("drop_master")?;
        let mut s = self.state.borrow_mut();
        if !s.master {
            s.master_drops_refused += 1;
            return Err(err(Errno::INVAL));
        }
        s.master = false;
        s.master_drops += 1;
        Ok(())
    }

    fn is_master(&self) -> io::Result<bool> {
        self.unplugged("is_master")?;
        let s = self.state.borrow();
        if s.master_unanswered {
            return Err(err(Errno::NOTTY));
        }
        Ok(s.master)
    }

    fn resources(&self) -> io::Result<Resources> {
        self.unplugged("resources")?;
        let s = self.state.borrow();
        Ok(Resources {
            crtcs: s.crtcs.clone(),
            connectors: s.listed.clone(),
            #[cfg(feature = "scroll-pan")]
            max_width: s.max_fb.0,
            #[cfg(feature = "scroll-pan")]
            max_height: s.max_fb.1,
        })
    }

    fn read_connector(
        &self,
        id: u32,
        modes: &mut [Mode],
        encoders: &mut [u32],
    ) -> io::Result<ConnectorRead> {
        self.unplugged("read_connector")?;
        let mut s = self.state.borrow_mut();
        let c = s
            .connectors
            .get(&id)
            .cloned()
            .ok_or_else(|| err(Errno::NOENT))?;
        // The kernel probes only for DRM master, and demotes anyone
        // else's probe to a read (`drm_mode_getconnector`).
        if modes.is_empty() && s.master {
            s.probes.push(id);
        }
        drop(s);
        // The kernel copies each list only into a buffer that holds all
        // of it (`drm_mode_getconnector`).
        if let Some(to) = modes.get_mut(..c.modes.len()) {
            to.copy_from_slice(&c.modes);
        }
        if let Some(to) = encoders.get_mut(..c.encoders.len()) {
            to.copy_from_slice(&c.encoders);
        }
        self.changes_after(ListRead::Connector(id));
        Ok(ConnectorRead {
            kind: c.kind,
            kind_id: c.kind_id,
            connected: c.connected,
            unknown: c.unknown,
            mm: c.mm,
            encoder: c.encoder,
            modes: c.modes.len(),
            encoders: c.encoders.len(),
        })
    }

    fn encoder(&self, id: u32) -> io::Result<Encoder> {
        self.unplugged("encoder")?;
        let s = self.state.borrow();
        if s.failing.contains(&"encoder") {
            return Err(err(Errno::IO));
        }
        s.encoders
            .get(&id)
            .copied()
            .ok_or_else(|| err(Errno::NOENT))
    }

    fn crtc_mode(&self, id: u32) -> io::Result<Option<Mode>> {
        self.unplugged("crtc_mode")?;
        if self.state.borrow().failing.contains(&"crtc_mode") {
            return Err(err(Errno::IO));
        }
        Ok(self.state.borrow().crtc_modes.get(&id).copied())
    }

    fn read_planes(&self, ids: &mut [u32]) -> io::Result<usize> {
        self.unplugged("read_planes")?;
        let s = self.state.borrow();
        if s.failing.contains(&"planes") {
            return Err(err(Errno::IO));
        }
        let planes: Vec<u32> = s.planes.keys().copied().collect();
        drop(s);
        for (to, &plane) in ids.iter_mut().zip(&planes) {
            *to = plane;
        }
        self.changes_after(ListRead::Planes);
        Ok(planes.len())
    }

    fn plane_crtcs(&self, id: u32) -> io::Result<u32> {
        self.unplugged("plane_crtcs")?;
        let s = self.state.borrow();
        if s.crtcs_unreadable.contains(&id) {
            return Err(err(Errno::IO));
        }
        s.planes
            .get(&id)
            .map(|p| p.crtcs)
            .ok_or_else(|| err(Errno::NOENT))
    }

    fn read_properties(
        &self,
        id: u32,
        kind: Object,
        ids: &mut [u32],
        values: &mut [u64],
    ) -> io::Result<usize> {
        self.unplugged("read_properties")?;
        let props = self.object_props(id, kind)?;
        for ((to, value), p) in ids.iter_mut().zip(values.iter_mut()).zip(&props) {
            *to = p.id;
            *value = p.value;
        }
        self.changes_after(ListRead::Properties(id));
        Ok(props.len())
    }

    fn property_name(&self, id: u32) -> io::Result<String> {
        self.unplugged("property_name")?;
        let at = id.checked_sub(10_000).ok_or_else(|| err(Errno::NOENT))?;
        let at = usize::try_from(at).map_err(|_| err(Errno::NOENT))?;
        let key = self.names.borrow().get(at).cloned();
        key.map(|k| k.split('\0').next().unwrap_or_default().to_owned())
            .ok_or_else(|| err(Errno::NOENT))
    }

    /// The range of a connector's `max bpc`, as its color state gives it;
    /// `None` for any other property, and ENOENT for an id the card never
    /// gave.
    fn property_range(&self, id: u32) -> io::Result<Option<(u64, u64)>> {
        self.unplugged("property_range")?;
        self.property_name(id)?;
        let Some(conn) = self.prop_owner(id) else {
            return Ok(None);
        };
        Ok(self.state.borrow().color.get(&conn).map(|c| c.bpc_range))
    }

    fn create_dumb(&self, width: u32, height: u32) -> io::Result<Dumb> {
        self.unplugged("create_dumb")?;
        let planted = self.state.borrow_mut().dumb_errors.pop_front();
        if let Some(e) = planted {
            self.state.borrow_mut().planted(e);
            return Err(err(e));
        }
        let handle = self.id();
        let mut s = self.state.borrow_mut();
        s.buffer_calls.push(BufferCall::CreateDumb(handle));
        s.dumbs.insert(handle, (width, height));
        drop(s);
        let size = width * 4 * height;
        // A new buffer holds whatever the device memory held.
        lock(&self.memory).insert(handle, vec![0xa5; usize::try_from(size).unwrap_or(0)]);
        Ok(Dumb {
            handle,
            pitch: width * 4,
            size: u64::from(size),
        })
    }

    fn destroy_dumb(&self, handle: u32) -> io::Result<()> {
        self.unplugged("destroy_dumb")?;
        lock(&self.memory).remove(&handle);
        let mut s = self.state.borrow_mut();
        s.buffer_calls.push(BufferCall::DestroyDumb(handle));
        s.dumbs
            .remove(&handle)
            .map(|_| ())
            .ok_or_else(|| err(Errno::NOENT))
    }

    fn map_dumb(&self, dumb: &Dumb) -> io::Result<Mapping> {
        self.unplugged("map_dumb")?;
        let mut s = self.state.borrow_mut();
        s.buffer_calls.push(BufferCall::MapDumb(dumb.handle));
        if let Some(e) = s.map_errors.pop_front() {
            s.planted(e);
            return Err(err(e));
        }
        drop(s);
        let bytes = self.memory(dumb.handle).ok_or_else(|| err(Errno::NOENT))?;
        Ok(Mapping {
            handle: dumb.handle,
            bytes,
            memory: Arc::clone(&self.memory),
        })
    }

    /// Refuses, in the kernel's order, a pitch shorter than a line of
    /// `width` pixels with `EINVAL` (`framebuffer_check`), a handle that
    /// names no buffer with `ENOENT`, and a buffer too small for `height`
    /// lines of `pitch` bytes with `EINVAL` (`drm_gem_fb_init_with_funcs`).
    fn add_fb(&self, handle: u32, pitch: u32, width: u32, height: u32, _: u32) -> io::Result<u32> {
        self.unplugged("add_fb")?;
        let mut s = self.state.borrow_mut();
        s.buffer_calls.push(BufferCall::AddFb(handle));
        if let Some(e) = s.fb_errors.pop_front() {
            s.planted(e);
            return Err(err(e));
        }
        let line = u64::from(width) * 4;
        let past = |size: u32, most: u32| most != 0 && size > most;
        if u64::from(pitch) < line || past(width, s.max_fb.0) || past(height, s.max_fb.1) {
            return Err(err(Errno::INVAL));
        }
        let (w, h) = *s.dumbs.get(&handle).ok_or_else(|| err(Errno::NOENT))?;
        let needed = u64::from(height.saturating_sub(1)) * u64::from(pitch) + line;
        if needed > u64::from(w) * 4 * u64::from(h) {
            return Err(err(Errno::INVAL));
        }
        drop(s);
        let fb = self.id();
        self.state.borrow_mut().fbs.insert(fb, (width, height));
        Ok(fb)
    }

    /// A buffer the GPU draws into, as libgbm makes one on a card: one
    /// plane of 4 bytes a pixel, its modifier unnamed, and its dma-buf's
    /// descriptor `/dev/null`, which nothing reads. A planted error, or a
    /// card that makes none, fails it.
    #[cfg(feature = "gpu")]
    fn create_scanout(
        &self,
        width: u32,
        height: u32,
        format: u32,
    ) -> io::Result<super::super::kms::Scanout> {
        use super::super::{DmaBuf, MODIFIER_INVALID, Plane};
        self.unplugged("create_scanout")?;
        let mut s = self.state.borrow_mut();
        if s.no_scanouts {
            return Err(err(Errno::OPNOTSUPP));
        }
        if let Some(e) = s.scanout_errors.pop_front() {
            s.planted(e);
            return Err(err(e));
        }
        drop(s);
        let handle = self.id();
        self.state
            .borrow_mut()
            .buffer_calls
            .push(BufferCall::CreateScanout(handle));
        let plane = Plane {
            fd: std::fs::File::open("/dev/null")?.into(),
            offset: 0,
            stride: width * 4,
        };
        let dma_buf = DmaBuf::new((width, height), format, MODIFIER_INVALID, vec![plane])
            .ok_or_else(|| err(Errno::INVAL))?;
        self.scanouts.borrow_mut().insert(handle, (width, height));
        Ok(super::super::kms::Scanout {
            handle,
            dma_buf,
            object: Box::new(super::FakeBo {
                handle,
                live: Rc::clone(&self.scanouts),
            }),
        })
    }

    /// Refuses a planted error, a handle that names no buffer the GPU
    /// draws into with `ENOENT`, and a size past the card's largest
    /// framebuffer with `EINVAL`, as [`Kms::add_fb`] does.
    #[cfg(feature = "gpu")]
    fn add_scanout_fb(&self, scanout: &super::super::kms::Scanout, _: u32) -> io::Result<u32> {
        self.unplugged("add_scanout_fb")?;
        let mut s = self.state.borrow_mut();
        s.buffer_calls
            .push(BufferCall::AddScanoutFb(scanout.handle));
        if let Some(e) = s.fb_errors.pop_front() {
            s.planted(e);
            return Err(err(e));
        }
        let (width, height) = scanout.dma_buf.size();
        let past = |size: u32, most: u32| most != 0 && size > most;
        if past(width, s.max_fb.0) || past(height, s.max_fb.1) {
            return Err(err(Errno::INVAL));
        }
        if self.scanouts.borrow().get(&scanout.handle) != Some(&(width, height)) {
            return Err(err(Errno::NOENT));
        }
        drop(s);
        let fb = self.id();
        self.state.borrow_mut().fbs.insert(fb, (width, height));
        Ok(fb)
    }

    /// Removing a framebuffer a plane shows takes the plane off its CRTC,
    /// as the kernel's `drm_mode_rmfb` does (`atomic_remove_fb`). On a
    /// primary plane under [`RemoveFb::CrtcOff`] the CRTC goes off too,
    /// with every connector taken off it, as the kernel's second try does
    /// once amdgpu refuses a CRTC without its primary plane
    /// (`disable_crtcs`).
    fn rm_fb(&self, id: u32) -> io::Result<()> {
        self.unplugged("rm_fb")?;
        let mut s = self.state.borrow_mut();
        s.buffer_calls.push(BufferCall::RmFb(id));
        s.fbs.remove(&id).ok_or_else(|| err(Errno::NOENT))?;
        let shown: Vec<u32> = s
            .plane_fb
            .iter()
            .filter(|&(_, &fb)| fb == id)
            .map(|(&plane, _)| plane)
            .collect();
        for plane in shown {
            s.plane_fb.remove(&plane);
            let crtc = s.plane_crtc.remove(&plane);
            let primary = s.planes.get(&plane).is_some_and(|p| p.kind == PRIMARY);
            let off = primary && s.remove_fb == RemoveFb::CrtcOff;
            if let Some(crtc) = crtc.filter(|_| off) {
                s.active.insert(crtc, false);
                s.enabled.insert(crtc, false);
                s.modes.remove(&crtc);
                s.crtc_modes.remove(&crtc);
                s.console_lit.retain(|&c| c != crtc);
                let on: Vec<u32> = s
                    .bound
                    .iter()
                    .filter(|&(_, &c)| c == crtc)
                    .map(|(&conn, _)| conn)
                    .collect();
                for conn in on {
                    s.bind(conn, 0);
                }
            }
        }
        self.vblank_off(&mut s);
        Ok(())
    }

    fn create_blob(&self, data: &[u8]) -> io::Result<u32> {
        self.unplugged("create_blob")?;
        let id = self.id();
        self.state.borrow_mut().blobs.insert(id, data.to_vec());
        Ok(id)
    }

    fn destroy_blob(&self, id: u32) -> io::Result<()> {
        self.unplugged("destroy_blob")?;
        let mut s = self.state.borrow_mut();
        s.blobs
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| err(Errno::NOENT))
    }

    fn read_blob(&self, id: u32, data: &mut [u8]) -> io::Result<usize> {
        self.unplugged("read_blob")?;
        let mut s = self.state.borrow_mut();
        let blob = s.blobs.get(&id).ok_or_else(|| err(Errno::NOENT))?;
        let len = blob.len();
        if let Some(to) = data.get_mut(..).filter(|d| d.len() == len) {
            to.copy_from_slice(blob);
        }
        if let Some(next) = s.replaced.remove(&id) {
            s.blobs.insert(id, next);
        }
        Ok(len)
    }

    fn commit(&self, request: &Request, flags: u32) -> io::Result<()> {
        self.unplugged("commit")?;
        let props: Vec<(u32, String, u64)> = request
            .entries
            .iter()
            .map(|&(o, p, v)| (o, self.prop_name(p), v))
            .collect();
        let mut s = self.state.borrow_mut();
        let blobs = props
            .iter()
            .filter(|(_, n, _)| n == "MODE_ID" || n == "FB_DAMAGE_CLIPS")
            .filter_map(|&(_, _, v)| {
                let data = s.blobs.get(&u32::try_from(v).ok()?)?;
                Some((v, data.clone()))
            })
            .collect();
        let commit = Commit {
            flags,
            props,
            blobs,
        };
        s.commits.push(commit.clone());
        if let Some(e) = s.commit_errors.pop_front() {
            s.planted(e);
            return Err(err(e));
        }
        if s.refused.iter().any(|&c| commit.mentions(c))
            || s.refused_modes
                .iter()
                .any(|&c| commit.get(c, "MODE_ID").is_some_and(|m| m != 0))
        {
            return Err(err(Errno::INVAL));
        }
        if !s.master || commit_names_a_crtc_the_card_lacks(&s, &commit) {
            return Err(err(Errno::ACCESS));
        }
        if commit_reads_past_a_framebuffer(&s, &commit) {
            return Err(err(Errno::NOSPC));
        }
        if s.src_offset_refused && commit_moves_a_source_rectangle(&commit) {
            return Err(err(Errno::INVAL));
        }
        if commit_shows_a_framebuffer_past_scanout(&s, &commit) {
            return Err(err(Errno::INVAL));
        }
        if commit_puts_a_plane_on_a_crtc_it_cannot_drive(&s, &commit) {
            return Err(err(Errno::INVAL));
        }
        if let Some(e) = commit.props.iter().find_map(|(o, n, v)| {
            let color = s.connectors.contains_key(o) && COLOR_PROPS.contains(&n.as_str());
            color.then(|| color_refusal(&s, *o, n, *v)).flatten()
        }) {
            return Err(err(e));
        }
        // The CRTCs in the commit's state: each set directly, each a plane
        // is put on, and each a plane in the commit was on. The kernel
        // sends a flip event for every one.
        // A connector's CRTCs count the same way.
        let mut crtcs: Vec<u32> = commit
            .props
            .iter()
            .flat_map(|(o, n, v)| {
                let on = s.planes.contains_key(o) || s.connectors.contains_key(o);
                let set = if s.crtcs.contains(o) {
                    Some(*o)
                } else if n == "CRTC_ID" && *v != 0 && on {
                    u32::try_from(*v).ok()
                } else {
                    None
                };
                let was = s.plane_crtc.get(o).or_else(|| s.bound.get(o));
                set.into_iter().chain(was.copied().filter(|&c| c != 0))
            })
            .collect();
        crtcs.sort_unstable();
        crtcs.dedup();
        if crtcs
            .iter()
            .any(|&c| !s.consistent(&commit, c) || !s.clones_valid(&commit, c))
        {
            return Err(err(Errno::INVAL));
        }
        let event = flags & DRM_MODE_PAGE_FLIP_EVENT != 0;
        let active = |c: u32| s.active.get(&c).copied().unwrap_or(false);
        let stays_off = crtcs.iter().any(|&c| {
            let now = commit.get(c, "ACTIVE").map_or(active(c), |v| v != 0);
            !active(c) && !now
        });
        if event && (crtcs.is_empty() || stays_off) {
            return Err(err(Errno::INVAL));
        }
        if crtcs.iter().any(|c| s.pending.contains(c)) {
            return Err(err(Errno::BUSY));
        }
        if commit.test_only() {
            return Ok(());
        }
        // What each CRTC is before the commit: a full modeset changes it.
        let before = |s: &State, crtc: u32| {
            let mut on: Vec<u32> = s
                .bound
                .iter()
                .filter(|&(_, &c)| c == crtc)
                .map(|(&conn, _)| conn)
                .collect();
            on.sort_unstable();
            (
                s.enabled.get(&crtc).copied().unwrap_or(false),
                s.active.get(&crtc).copied().unwrap_or(false),
                s.modes.get(&crtc).cloned(),
                on,
            )
        };
        let was: Vec<_> = crtcs.iter().map(|&c| (c, before(&s, c))).collect();
        for (o, n, v) in &commit.props {
            let v32 = u32::try_from(*v).unwrap_or(0);
            match n.as_str() {
                "CRTC_ID" if s.connectors.contains_key(o) => {
                    s.bind(*o, v32);
                }
                "CRTC_ID" if s.planes.contains_key(o) => {
                    s.plane_crtc.insert(*o, v32);
                }
                "FB_ID" if s.planes.contains_key(o) => {
                    s.plane_fb.insert(*o, v32);
                }
                name if s.connectors.contains_key(o) && COLOR_PROPS.contains(&name) => {
                    set_color(&mut s, *o, name, *v);
                }
                _ if s.planes.contains_key(o) && SRC.contains(&n.as_str()) => {
                    if let Some(&name) = SRC.iter().find(|&&name| name == n) {
                        s.plane_src.insert((*o, name), *v);
                    }
                }
                "ACTIVE" => {
                    s.active.insert(*o, *v != 0);
                }
                "MODE_ID" => {
                    s.enabled.insert(*o, *v != 0);
                    match commit.blobs.get(v).filter(|_| *v != 0) {
                        Some(bytes) => {
                            s.modes.insert(*o, bytes.clone());
                            if let Some(m) = mode_of(bytes) {
                                s.crtc_modes.insert(*o, m);
                            }
                        }
                        None => {
                            s.modes.remove(o);
                            s.crtc_modes.remove(o);
                        }
                    }
                }
                _ => {}
            }
        }
        s.plane_crtc.retain(|_, c| *c != 0);
        s.plane_fb.retain(|_, fb| *fb != 0);
        let tied: Vec<(u32, u64)> = s
            .bound
            .iter()
            .filter_map(|(&conn, &crtc)| {
                let on = commit.get(crtc, "ACTIVE")? != 0;
                Some((conn, if on { 0 } else { 3 }))
            })
            .collect();
        s.dpms.extend(tied);
        for (crtc, then) in was {
            if before(&s, crtc) != then {
                s.console_lit.retain(|&c| c != crtc);
            }
        }
        if event {
            s.pending.extend(crtcs);
        }
        self.vblank_off(&mut s);
        Ok(())
    }

    /// A legacy SETCRTC, refused as `drm_mode_setcrtc` refuses it. Without
    /// DRM master the call is refused with EACCES, as the kernel lets only
    /// the master call it, and a CRTC the card does not have with ENOENT.
    /// A mode needs a framebuffer the card holds, or the call is refused
    /// with ENOENT. A mode with no connector, and a connector with no mode,
    /// are refused with EINVAL. A request with neither turns the CRTC off.
    /// drm2d sets one connector at a time, so the stand-in takes at most
    /// one.
    fn setcrtc(&self, set: &SetCrtc<'_>) -> io::Result<()> {
        let off = set.mode.is_none();
        self.unplugged(if off { "disable_crtc" } else { "set_crtc" })?;
        {
            let s = self.state.borrow();
            if !s.master {
                return Err(err(Errno::ACCESS));
            }
            if !s.crtcs.contains(&set.crtc) {
                return Err(err(Errno::NOENT));
            }
            if set.mode.is_some() && !s.fbs.contains_key(&set.fb) {
                return Err(err(Errno::NOENT));
            }
        }
        match (set.mode, set.connectors) {
            (None, []) => self.crtc_off(set.crtc),
            (Some(mode), &[connector]) => self.crtc_on(set.crtc, set.fb, connector, mode),
            (Some(_), []) | (None, [_, ..]) => Err(err(Errno::INVAL)),
            (Some(_), [_, _, ..]) => panic!("the stand-in sets one connector on a CRTC"),
        }
    }

    fn page_flip(&self, crtc: u32, fb: u32) -> io::Result<()> {
        self.unplugged("page_flip")?;
        let mut s = self.state.borrow_mut();
        if let Some(e) = s.commit_errors.pop_front() {
            s.planted(e);
            return Err(err(e));
        }
        if s.crtc_modes
            .get(&crtc)
            .is_some_and(|m| smaller_than(&s, fb, m))
        {
            return Err(err(Errno::NOSPC));
        }
        if s.pending.contains(&crtc) {
            return Err(err(Errno::BUSY));
        }
        s.page_flips.push((crtc, fb));
        s.pending.push(crtc);
        Ok(())
    }

    fn hide_cursor(&self, _: u32) -> io::Result<()> {
        self.unplugged("hide_cursor")?;
        Ok(())
    }

    /// Sets a connector's DPMS or one of its color properties, refused as
    /// [`Kms::commit`] refuses the color properties; any other property
    /// is refused with EINVAL. Without DRM master the set is refused with
    /// EACCES, as the kernel lets only the master call
    /// `DRM_IOCTL_MODE_OBJ_SETPROPERTY`.
    fn set_connector_property(&self, connector: u32, property: u32, value: u64) -> io::Result<()> {
        self.unplugged("set_connector_property")?;
        let name = self.prop_name(property);
        let mut s = self.state.borrow_mut();
        if !s.master {
            return Err(err(Errno::ACCESS));
        }
        if COLOR_PROPS.contains(&name.as_str()) {
            if let Some(e) = color_refusal(&s, connector, &name, value) {
                return Err(err(e));
            }
            set_color(&mut s, connector, &name, value);
            return Ok(());
        }
        if name != "DPMS" {
            return Err(err(Errno::INVAL));
        }
        s.dpms.insert(connector, value);
        if let Some(&crtc) = s.bound.get(&connector) {
            s.active.insert(crtc, value == 0);
        }
        self.vblank_off(&mut s);
        Ok(())
    }

    /// Refused with EOPNOTSUPP on a card with no vblank interrupt
    /// (`drm_wait_vblank_ioctl`), and with EINVAL for a CRTC that is not
    /// active, whose vblank interrupt is off (`drm_queue_vblank_event`).
    fn wait_vblank(&self, index: usize) -> io::Result<()> {
        self.unplugged("wait_vblank")?;
        let mut s = self.state.borrow_mut();
        if s.no_vblank {
            return Err(err(Errno::OPNOTSUPP));
        }
        let crtc = s
            .crtcs
            .get(index)
            .copied()
            .ok_or_else(|| err(Errno::INVAL))?;
        if !s.active.get(&crtc).copied().unwrap_or(false) {
            return Err(err(Errno::INVAL));
        }
        s.vblanks.push(crtc);
        Ok(())
    }

    fn read_events(&self, events: &mut Vec<CrtcEvent>) -> io::Result<()> {
        let mut drained = [0u8; 64];
        let mut watched = UnixStream::from(self.events.0.try_clone()?);
        while watched.read(&mut drained).is_ok_and(|n| n > 0) {}
        events.append(&mut self.state.borrow_mut().completed);
        Ok(())
    }

    fn sysfs(&self) -> Option<std::path::PathBuf> {
        self.state.borrow().sysfs.clone()
    }
}

impl FakeCard {
    /// A legacy SETCRTC that sets `connector` alone on `crtc` at `mode`.
    fn crtc_on(&self, crtc: u32, fb: u32, connector: u32, mode: &Mode) -> io::Result<()> {
        let mut s = self.state.borrow_mut();
        if let Some(e) = s.set_crtc_errors.pop_front() {
            s.planted(e);
            return Err(err(e));
        }
        if s.busy_size == Some(mode.size()) {
            return Err(err(Errno::BUSY));
        }
        if smaller_than(&s, fb, mode) {
            return Err(err(Errno::NOSPC));
        }
        if s.refused.contains(&crtc) || s.refused_on.contains(&(connector, crtc)) {
            return Err(err(Errno::INVAL));
        }
        s.set_crtcs.push((crtc, fb, connector, *mode));
        // The CRTC drives the connector set alone, so the kernel takes
        // every other connector off it, and the CRTC the connector leaves
        // with no connector on it loses its mode and goes off
        // (`update_output_state`).
        let others: Vec<u32> = s
            .bound
            .iter()
            .filter(|&(&c, &on)| on == crtc && c != connector)
            .map(|(&c, _)| c)
            .collect();
        for other in others {
            s.bind(other, 0);
        }
        let left = s.bound.get(&connector).copied().filter(|&c| c != crtc);
        s.bound.retain(|_, c| *c != 0);
        s.bind(connector, crtc);
        if let Some(left) = left.filter(|&c| !s.bound.values().any(|&on| on == c)) {
            s.crtc_modes.remove(&left);
            s.modes.remove(&left);
            s.enabled.insert(left, false);
            s.active.insert(left, false);
            s.console_lit.retain(|&c| c != left);
        }
        s.crtc_modes.insert(crtc, *mode);
        s.active.insert(crtc, true);
        s.dpms.insert(connector, 0);
        self.vblank_off(&mut s);
        Ok(())
    }

    /// A legacy SETCRTC with no mode and no connector, which turns `crtc`
    /// off and takes every connector off it.
    fn crtc_off(&self, crtc: u32) -> io::Result<()> {
        let mut s = self.state.borrow_mut();
        s.disabled_crtcs.push(crtc);
        let on: Vec<u32> = s
            .bound
            .iter()
            .filter(|&(_, &c)| c == crtc)
            .map(|(&conn, _)| conn)
            .collect();
        for conn in on {
            s.bind(conn, 0);
        }
        s.bound.retain(|_, c| *c != 0);
        s.crtc_modes.remove(&crtc);
        s.active.insert(crtc, false);
        s.enabled.insert(crtc, false);
        self.vblank_off(&mut s);
        Ok(())
    }
}
