//! A DRM card, through the kernel's ioctls as `drm-ffi` wraps them.

use std::cell::Cell;
use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::Path;
use std::rc::Rc;

use drm_ffi::drm_vblank_seq_type::{
    _DRM_VBLANK_EVENT, _DRM_VBLANK_HIGH_CRTC_MASK, _DRM_VBLANK_RELATIVE,
};
use drm_ffi::mode::dumbbuffer;
use drm_ffi::{
    _DRM_VBLANK_HIGH_CRTC_SHIFT, DRM_EVENT_FLIP_COMPLETE, DRM_EVENT_VBLANK,
    DRM_MODE_OBJECT_CONNECTOR, DRM_MODE_OBJECT_CRTC, DRM_MODE_OBJECT_PLANE,
    DRM_MODE_PAGE_FLIP_EVENT, DRM_MODE_PROP_RANGE, drm_mode_modeinfo,
};
use rustix::fs::{Mode as FileMode, OFlags, open};
use rustix::io::Errno;

use super::Mode;
#[cfg(feature = "gpu")]
use super::kms::Scanout;
use super::kms::{
    ConnectorRead, CrtcEvent, Dumb, Encoder, Kms, Object, Request, Resources, SetCrtc,
};
use crate::bounds::RESOURCE_READS_MAX;
use crate::mmap::Mapping;

/// `DRM_MODE_CONNECTED`, `drm/drm_mode.h`.
const CONNECTED: u32 = 1;
/// `DRM_MODE_UNKNOWNCONNECTION`, `drm/drm_mode.h`.
const UNKNOWN: u32 = 3;

/// A DRM card's primary node, opened read-write and non-blocking.
pub struct Card {
    fd: Rc<OwnedFd>,
    /// An ioctl answered ENODEV: the kernel removed the card.
    removed: Cell<bool>,
    /// The GBM device over the card that makes the buffers the GPU draws
    /// into, made at the first such buffer, or why it could not be made,
    /// so libgbm is opened once.
    #[cfg(feature = "gpu")]
    gbm: std::cell::OnceCell<Result<crate::gpu::Gbm, String>>,
}

impl Card {
    /// Takes a card the seat opened. Reads of its events must not block,
    /// so the descriptor is made non-blocking.
    pub fn new(fd: OwnedFd) -> io::Result<Card> {
        let flags = rustix::fs::fcntl_getfl(&fd)?;
        rustix::fs::fcntl_setfl(&fd, flags | OFlags::NONBLOCK)?;
        Ok(Card {
            fd: Rc::new(fd),
            removed: Cell::new(false),
            #[cfg(feature = "gpu")]
            gbm: std::cell::OnceCell::new(),
        })
    }

    /// Opens a card by its path.
    pub fn open(path: &Path) -> io::Result<Card> {
        let fd = open(
            path,
            OFlags::RDWR | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY,
            FileMode::empty(),
        )?;
        Ok(Card {
            fd: Rc::new(fd),
            removed: Cell::new(false),
            #[cfg(feature = "gpu")]
            gbm: std::cell::OnceCell::new(),
        })
    }

    fn raw(&self) -> BorrowedFd<'_> {
        self.fd.as_fd()
    }

    /// Runs the ioctls in `f` and notes a result that says the kernel
    /// removed the card, for [`Kms::removed`].
    fn noted<T>(&self, f: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
        let r = f();
        if r.as_ref().err().and_then(io::Error::raw_os_error) == Some(Errno::NODEV.raw_os_error()) {
            self.removed.set(true);
        }
        r
    }
}

/// The card's CRTCs and connectors through `read`, one
/// `DRM_IOCTL_MODE_GETRESOURCES`: it fills at most each buffer's length of
/// ids and returns the counts the card has. The lists are read again,
/// into buffers of the new counts, while a count is larger than its list,
/// as a connector plugged in between two reads makes it, up to
/// `RESOURCE_READS_MAX` reads.
fn read_resources(
    mut read: impl FnMut(&mut [u32], &mut [u32]) -> io::Result<(usize, usize)>,
) -> io::Result<Resources> {
    let (mut crtcs, mut connectors) = (Vec::new(), Vec::new());
    for _ in 0..RESOURCE_READS_MAX {
        let (c, n) = read(&mut crtcs, &mut connectors)?;
        if c <= crtcs.len() && n <= connectors.len() {
            crtcs.truncate(c);
            connectors.truncate(n);
            return Ok(Resources {
                crtcs,
                connectors,
                #[cfg(feature = "scroll-pan")]
                max_width: 0,
                #[cfg(feature = "scroll-pan")]
                max_height: 0,
            });
        }
        crtcs.resize(c, 0);
        connectors.resize(n, 0);
    }
    Err(io::Error::other(
        "the card's CRTC and connector counts changed at every read",
    ))
}

/// A NUL-terminated name from a kernel structure.
fn name(raw: &[core::ffi::c_char]) -> String {
    let bytes: Vec<u8> = raw
        .iter()
        .map(|&c| c.to_ne_bytes()[0])
        .take_while(|&b| b != 0)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn len(n: u64) -> io::Result<usize> {
    usize::try_from(n).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))
}

impl Kms for Card {
    type Map = Mapping;

    fn fd(&self) -> Rc<OwnedFd> {
        Rc::clone(&self.fd)
    }

    fn removed(&self) -> bool {
        self.removed.get()
    }

    fn set_client_cap(&self, cap: u32, on: bool) -> io::Result<()> {
        self.noted(|| -> io::Result<()> {
            drm_ffi::set_capability(self.raw(), u64::from(cap), on)?;
            Ok(())
        })
    }

    fn cap(&self, cap: u32) -> io::Result<u64> {
        self.noted(|| -> io::Result<u64> {
            Ok(drm_ffi::get_capability(self.raw(), u64::from(cap))?.value)
        })
    }

    fn set_master(&self) -> io::Result<()> {
        self.noted(|| -> io::Result<()> { drm_ffi::auth::acquire_master(self.raw()) })
    }

    fn drop_master(&self) -> io::Result<()> {
        self.noted(|| -> io::Result<()> { drm_ffi::auth::release_master(self.raw()) })
    }

    /// Asks with an AUTH_MAGIC for the magic number 0, as libdrm's
    /// `drmIsMaster` does. The kernel lets only the master make that call
    /// and refuses anyone else with `EACCES`. It answers the master
    /// `EINVAL`, because no client ever gets 0 as its magic number
    /// (`drm_authmagic` in `drivers/gpu/drm/drm_auth.c`).
    fn is_master(&self) -> io::Result<bool> {
        self.noted(|| match drm_ffi::auth::auth_magic_token(self.raw(), 0) {
            Ok(_) => Ok(true),
            Err(e) if e.raw_os_error() == Some(Errno::INVAL.raw_os_error()) => Ok(true),
            Err(e) if e.raw_os_error() == Some(Errno::ACCESS.raw_os_error()) => Ok(false),
            Err(e) => Err(e),
        })
    }

    fn resources(&self) -> io::Result<Resources> {
        self.noted(|| -> io::Result<Resources> {
            #[cfg_attr(
                not(feature = "scroll-pan"),
                expect(unused_mut, reason = "set only with scroll-pan")
            )]
            let mut res = read_resources(|crtcs, connectors| {
                crate::ioctl::drm_get_resources(self.raw(), crtcs, connectors)
            })?;
            // The largest framebuffer comes from drm-ffi's `get_resources`
            // asked for no lists. That call makes two GETRESOURCES ioctls
            // of its own: one that reads the counts, and one with null list
            // pointers and counts of 0, so the kernel writes no ids. A scan
            // with `scroll-pan` thus makes two GETRESOURCES calls more than
            // one without it: three or four in all, where the lists do not
            // change between the reads.
            #[cfg(feature = "scroll-pan")]
            {
                let card = drm_ffi::mode::get_resources(self.raw(), None, None, None, None)?;
                res.max_width = card.max_width;
                res.max_height = card.max_height;
            }
            Ok(res)
        })
    }

    fn read_connector(
        &self,
        id: u32,
        modes: &mut [Mode],
        encoders: &mut [u32],
    ) -> io::Result<ConnectorRead> {
        self.noted(|| -> io::Result<ConnectorRead> {
            let mut infos: Vec<drm_mode_modeinfo> = modes.iter().map(|m| m.0).collect();
            let info = crate::ioctl::drm_get_connector(self.raw(), id, &mut infos, encoders)?;
            for (to, from) in modes.iter_mut().zip(infos) {
                *to = Mode(from);
            }
            Ok(ConnectorRead {
                kind: info.connector_type,
                kind_id: info.connector_type_id,
                connected: info.connection == CONNECTED,
                unknown: info.connection == UNKNOWN,
                mm: (info.mm_width, info.mm_height),
                encoder: info.encoder_id,
                modes: len(info.count_modes.into())?,
                encoders: len(info.count_encoders.into())?,
            })
        })
    }

    fn encoder(&self, id: u32) -> io::Result<Encoder> {
        self.noted(|| -> io::Result<Encoder> {
            let info = drm_ffi::mode::get_encoder(self.raw(), id)?;
            Ok(Encoder {
                crtc: info.crtc_id,
                possible_crtcs: info.possible_crtcs,
            })
        })
    }

    fn crtc_mode(&self, id: u32) -> io::Result<Option<Mode>> {
        self.noted(|| -> io::Result<Option<Mode>> {
            let info = drm_ffi::mode::get_crtc(self.raw(), id)?;
            Ok((info.mode_valid != 0).then_some(Mode(info.mode)))
        })
    }

    fn read_planes(&self, ids: &mut [u32]) -> io::Result<usize> {
        self.noted(|| -> io::Result<usize> { crate::ioctl::drm_get_planes(self.raw(), ids) })
    }

    fn plane_crtcs(&self, id: u32) -> io::Result<u32> {
        self.noted(|| -> io::Result<u32> {
            Ok(drm_ffi::mode::get_plane(self.raw(), id, None)?.possible_crtcs)
        })
    }

    fn read_properties(
        &self,
        id: u32,
        kind: Object,
        ids: &mut [u32],
        values: &mut [u64],
    ) -> io::Result<usize> {
        self.noted(|| -> io::Result<usize> {
            let kind = match kind {
                Object::Connector => DRM_MODE_OBJECT_CONNECTOR,
                Object::Crtc => DRM_MODE_OBJECT_CRTC,
                Object::Plane => DRM_MODE_OBJECT_PLANE,
            };
            crate::ioctl::drm_get_properties(self.raw(), id, kind, ids, values)
        })
    }

    fn property_name(&self, id: u32) -> io::Result<String> {
        self.noted(|| -> io::Result<String> {
            Ok(name(&crate::ioctl::drm_get_property(self.raw(), id)?.name))
        })
    }

    fn property_range(&self, id: u32) -> io::Result<Option<(u64, u64)>> {
        self.noted(|| -> io::Result<Option<(u64, u64)>> {
            let mut values = [0; 2];
            let prop = crate::ioctl::drm_get_property_values(self.raw(), id, &mut values)?;
            Ok(range(prop.flags, prop.count_values, values))
        })
    }

    fn create_dumb(&self, width: u32, height: u32) -> io::Result<Dumb> {
        self.noted(|| -> io::Result<Dumb> {
            let info = dumbbuffer::create(self.raw(), width, height, 32, 0)?;
            Ok(Dumb {
                handle: info.handle,
                pitch: info.pitch,
                size: info.size,
            })
        })
    }

    fn destroy_dumb(&self, handle: u32) -> io::Result<()> {
        self.noted(|| -> io::Result<()> {
            dumbbuffer::destroy(self.raw(), handle)?;
            Ok(())
        })
    }

    fn map_dumb(&self, dumb: &Dumb) -> io::Result<Mapping> {
        self.noted(|| -> io::Result<Mapping> {
            let offset = dumbbuffer::map(self.raw(), dumb.handle, 0, 0)?.offset;
            Mapping::new(self.raw(), len(dumb.size)?, offset)
        })
    }

    fn add_fb(
        &self,
        handle: u32,
        pitch: u32,
        width: u32,
        height: u32,
        format: u32,
    ) -> io::Result<u32> {
        self.noted(|| -> io::Result<u32> {
            let info = drm_ffi::mode::add_fb2(
                self.raw(),
                width,
                height,
                format,
                &[handle, 0, 0, 0],
                &[pitch, 0, 0, 0],
                &[0; 4],
                &[0; 4],
                0,
            )?;
            Ok(info.fb_id)
        })
    }

    /// The GBM device is made over a copy of the card's descriptor, which
    /// shares the card's open file, so the handle of each buffer it makes
    /// is a handle on this card.
    #[cfg(feature = "gpu")]
    fn create_scanout(&self, width: u32, height: u32, format: u32) -> io::Result<Scanout> {
        use crate::gpu::{Gbm, Usage};
        let gbm = self.gbm.get_or_init(|| {
            self.fd
                .try_clone()
                .map_err(|e| e.to_string())
                .and_then(Gbm::new)
        });
        let gbm = gbm
            .as_ref()
            .map_err(|e| io::Error::new(io::ErrorKind::Unsupported, e.clone()))?;
        let bo = self.noted(|| gbm.allocate(width, height, format, Usage::Scanout))?;
        let dma_buf = bo.export()?;
        Ok(Scanout {
            handle: bo.handle(),
            dma_buf,
            object: Box::new(bo),
        })
    }

    /// Every plane is made over the buffer's one handle: a GBM buffer
    /// object is one buffer on the card, and its planes are places in it.
    /// The modifier goes with the framebuffer where the driver named one
    /// and the card takes modifiers (`fb_modifier`); a card that takes
    /// none, as virtio-gpu, refuses a framebuffer that names one.
    #[cfg(feature = "gpu")]
    fn add_scanout_fb(&self, scanout: &Scanout, format: u32) -> io::Result<u32> {
        let (width, height) = scanout.dma_buf.size();
        let takes = self
            .cap(drm_ffi::DRM_CAP_ADDFB2_MODIFIERS)
            .is_ok_and(|v| v != 0);
        let modifier = fb_modifier(scanout.dma_buf.modifier(), takes).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "the card takes no layout modifier, and the buffer's layout is {:#x}",
                    scanout.dma_buf.modifier()
                ),
            )
        })?;
        let (mut handles, mut pitches, mut offsets, mut modifiers) =
            ([0u32; 4], [0u32; 4], [0u32; 4], [0u64; 4]);
        for (i, (_, offset, stride)) in scanout.dma_buf.planes().enumerate().take(4) {
            let (Some(h), Some(p), Some(o), Some(m)) = (
                handles.get_mut(i),
                pitches.get_mut(i),
                offsets.get_mut(i),
                modifiers.get_mut(i),
            ) else {
                break;
            };
            (*h, *p, *o) = (scanout.handle, stride, offset);
            *m = modifier.unwrap_or(0);
        }
        let flags = if modifier.is_some() {
            drm_ffi::DRM_MODE_FB_MODIFIERS
        } else {
            0
        };
        self.noted(|| -> io::Result<u32> {
            let info = drm_ffi::mode::add_fb2(
                self.raw(),
                width,
                height,
                format,
                &handles,
                &pitches,
                &offsets,
                &modifiers,
                flags,
            )?;
            Ok(info.fb_id)
        })
    }

    fn rm_fb(&self, id: u32) -> io::Result<()> {
        self.noted(|| -> io::Result<()> { drm_ffi::mode::rm_fb(self.raw(), id) })
    }

    fn create_blob(&self, data: &[u8]) -> io::Result<u32> {
        self.noted(|| -> io::Result<u32> {
            let mut data = data.to_vec();
            Ok(drm_ffi::mode::create_property_blob(self.raw(), &mut data)?.blob_id)
        })
    }

    fn destroy_blob(&self, id: u32) -> io::Result<()> {
        self.noted(|| -> io::Result<()> {
            drm_ffi::mode::destroy_property_blob(self.raw(), id)?;
            Ok(())
        })
    }

    fn read_blob(&self, id: u32, data: &mut [u8]) -> io::Result<usize> {
        self.noted(|| -> io::Result<usize> { crate::ioctl::drm_get_blob(self.raw(), id, data) })
    }

    fn commit(&self, request: &Request, flags: u32) -> io::Result<()> {
        self.noted(|| -> io::Result<()> {
            // The kernel takes the properties grouped by object.
            let mut objects: Vec<u32> = Vec::new();
            for &(object, _, _) in &request.entries {
                if !objects.contains(&object) {
                    objects.push(object);
                }
            }
            let mut counts = Vec::with_capacity(objects.len());
            let mut props = Vec::with_capacity(request.entries.len());
            let mut values = Vec::with_capacity(request.entries.len());
            for &object in &objects {
                let before = props.len();
                for &(_, prop, value) in request.entries.iter().filter(|e| e.0 == object) {
                    props.push(prop);
                    values.push(value);
                }
                counts.push(u32::try_from(props.len().saturating_sub(before)).unwrap_or(u32::MAX));
            }
            drm_ffi::mode::atomic_commit(
                self.raw(),
                flags,
                &mut objects,
                &mut counts,
                &mut props,
                &mut values,
            )
        })
    }

    fn setcrtc(&self, set: &SetCrtc<'_>) -> io::Result<()> {
        self.noted(|| -> io::Result<()> {
            drm_ffi::mode::set_crtc(
                self.raw(),
                set.crtc,
                set.fb,
                0,
                0,
                set.connectors,
                set.mode.map(|m| m.0),
            )?;
            Ok(())
        })
    }

    fn page_flip(&self, crtc: u32, fb: u32) -> io::Result<()> {
        self.noted(|| -> io::Result<()> {
            drm_ffi::mode::page_flip(self.raw(), crtc, fb, DRM_MODE_PAGE_FLIP_EVENT, 0)
        })
    }

    fn hide_cursor(&self, crtc: u32) -> io::Result<()> {
        self.noted(|| -> io::Result<()> {
            #[expect(
                deprecated,
                reason = "only the legacy path, with no cursor plane, hides a cursor another program left"
            )]
            drm_ffi::mode::set_cursor(self.raw(), crtc, 0, 0, 0)?;
            Ok(())
        })
    }

    fn set_connector_property(&self, connector: u32, property: u32, value: u64) -> io::Result<()> {
        self.noted(|| -> io::Result<()> {
            drm_ffi::mode::set_connector_property(self.raw(), connector, property, value)?;
            Ok(())
        })
    }

    fn wait_vblank(&self, index: usize) -> io::Result<()> {
        self.noted(|| -> io::Result<()> {
            let kind = vblank_request(index).ok_or(io::ErrorKind::InvalidInput)?;
            drm_ffi::wait_vblank(self.raw(), kind, 1, 0)?;
            Ok(())
        })
    }

    fn read_events(&self, events: &mut Vec<CrtcEvent>) -> io::Result<()> {
        let mut buf = [0u8; 1024];
        let n = match rustix::io::read(&*self.fd, &mut buf) {
            Ok(n) => n,
            Err(Errno::AGAIN | Errno::INTR) => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        crtc_events(buf.get(..n).unwrap_or_default(), events);
        Ok(())
    }

    /// The card's directory in sysfs, found by its node's device number.
    fn sysfs(&self) -> Option<std::path::PathBuf> {
        let dev = rustix::fs::fstat(self.raw()).ok()?.st_rdev;
        Some(std::path::PathBuf::from(format!(
            "/sys/dev/char/{}:{}",
            rustix::fs::major(dev),
            rustix::fs::minor(dev)
        )))
    }

    /// The driver's name from `DRM_IOCTL_VERSION`, and the properties of
    /// the device's device-tree node in sysfs.
    fn levels(&self) -> Option<u8> {
        let mut name = Vec::new();
        if let Err(e) = drm_ffi::get_version(self.raw(), Some(&mut name), None, None) {
            log::debug!("cannot read the card's driver: {e}");
            return None;
        }
        let driver = String::from_utf8_lossy(
            &name
                .iter()
                .map(|&c| c.to_ne_bytes()[0])
                .collect::<Vec<u8>>(),
        )
        .into_owned();
        let node = self.sysfs().map(|card| card.join("device/of_node"));
        let read = |property: &str| std::fs::read(node.as_ref()?.join(property)).ok();
        let levels = super::depth::levels(&driver, read);
        if let Some(n) = levels {
            let compatible = read("compatible")
                .map(|c| {
                    String::from_utf8_lossy(&c)
                        .replace('\0', " ")
                        .trim()
                        .to_owned()
                })
                .unwrap_or_default();
            log::info!(
                "the card's driver {driver}, device-tree node {} (compatible {compatible:?}), drives a panel of {n} levels",
                node.as_ref()
                    .map_or_else(|| "unknown".into(), |p| p.display().to_string())
            );
        }
        levels
    }
}

/// The request type of a `WAIT_VBLANK` that asks for an event at the next
/// vblank of the CRTC at `index`, which goes in the type's high bits, or
/// `None` for an index past 31, which those bits cannot hold.
fn vblank_request(index: usize) -> Option<u32> {
    let high = u32::try_from(index)
        .ok()
        .and_then(|i| i.checked_shl(_DRM_VBLANK_HIGH_CRTC_SHIFT))
        .filter(|&h| h & !_DRM_VBLANK_HIGH_CRTC_MASK == 0)?;
    Some(_DRM_VBLANK_RELATIVE | _DRM_VBLANK_EVENT | high)
}

/// Adds each flip completed and each vblank passed in `bytes`, what a read
/// of the card returned: `struct drm_event` headers, each followed by its
/// body, the CRTC at byte 28 of a `struct drm_event_vblank`, which both
/// events carry.
fn crtc_events(mut bytes: &[u8], events: &mut Vec<CrtcEvent>) {
    let word = |bytes: &[u8], at: usize| -> Option<u32> {
        let end = at.checked_add(4)?;
        Some(u32::from_ne_bytes(bytes.get(at..end)?.try_into().ok()?))
    };
    while let (Some(kind), Some(length)) = (word(bytes, 0), word(bytes, 4)) {
        let Ok(length) = usize::try_from(length) else {
            return;
        };
        let Some(event) = bytes.get(..length).filter(|_| length >= 8) else {
            return;
        };
        let crtc = word(event, 28);
        match kind {
            DRM_EVENT_FLIP_COMPLETE => events.extend(crtc.map(CrtcEvent::Flipped)),
            DRM_EVENT_VBLANK => events.extend(crtc.map(CrtcEvent::Vblank)),
            _ => {}
        }
        bytes = bytes.get(length..).unwrap_or_default();
    }
}

/// The layout modifier a framebuffer names for a buffer whose driver gave
/// `modifier`, on a card that `takes` modifiers (`DRM_CAP_ADDFB2_MODIFIERS`):
/// `Some(Some(m))` names `m` with `DRM_MODE_FB_MODIFIERS`, and `Some(None)`
/// names none, so the card takes its implicit layout. A buffer whose driver
/// named no modifier names none. On a card that takes no modifiers, a
/// linear buffer names none, since such a card scans out the linear layout,
/// and a buffer of any other layout cannot be shown: `None`.
#[cfg(feature = "gpu")]
fn fb_modifier(modifier: u64, takes: bool) -> Option<Option<u64>> {
    /// `DRM_FORMAT_MOD_LINEAR`, the layout of rows one after another.
    const LINEAR: u64 = 0;
    match modifier {
        super::MODIFIER_INVALID => Some(None),
        m if takes => Some(Some(m)),
        LINEAR => Some(None),
        _ => None,
    }
}

/// The least and greatest value of a property whose GETPROPERTY gave
/// `flags` and `count` values, the first two of them in `values`: a range
/// property (`DRM_MODE_PROP_RANGE`) has exactly two. `None` for any other
/// property, as an enum's values are its enumerators' and a blob's none.
fn range(flags: u32, count: u32, [least, most]: [u64; 2]) -> Option<(u64, u64)> {
    (flags & DRM_MODE_PROP_RANGE != 0 && count == 2).then_some((least, most))
}

#[cfg(test)]
#[expect(
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "test arithmetic on bounded values; a test fails by panicking"
)]
mod tests {
    use std::cell::Cell;

    use super::*;

    // A framebuffer names a buffer's layout modifier only on a card that
    // takes modifiers: virtio-gpu takes none and refuses AddFB2 with
    // DRM_MODE_FB_MODIFIERS, though Mesa names its buffers linear there,
    // so a linear buffer names none, and a tiled one cannot be shown.
    #[cfg(feature = "gpu")]
    #[test]
    fn a_framebuffer_names_a_modifier_only_on_a_card_that_takes_them() {
        use crate::display::MODIFIER_INVALID;
        // I915_FORMAT_MOD_X_TILED
        let tiled = 0x0100_0000_0000_0001;
        assert_eq!(fb_modifier(MODIFIER_INVALID, true), Some(None));
        assert_eq!(fb_modifier(MODIFIER_INVALID, false), Some(None));
        assert_eq!(fb_modifier(0, true), Some(Some(0)));
        assert_eq!(fb_modifier(tiled, true), Some(Some(tiled)));
        assert_eq!(fb_modifier(0, false), Some(None), "linear, implicitly");
        assert_eq!(fb_modifier(tiled, false), None, "no layout it can name");
    }

    /// A stand-in for the kernel's GETRESOURCES: the card holds `crtcs`
    /// and, at each call, the next list of `connectors` (the last one
    /// stays). Each call writes at most each buffer's length of ids and
    /// returns the counts the card has, as the kernel does.
    fn kernel<'a>(
        crtcs: &'a [u32],
        connectors: &'a [&'a [u32]],
        calls: &'a Cell<usize>,
    ) -> impl FnMut(&mut [u32], &mut [u32]) -> io::Result<(usize, usize)> + 'a {
        move |c, n| {
            let now = connectors[calls.get().min(connectors.len() - 1)];
            calls.set(calls.get() + 1);
            for (slot, id) in c.iter_mut().zip(crtcs) {
                *slot = *id;
            }
            for (slot, id) in n.iter_mut().zip(now) {
                *slot = *id;
            }
            Ok((crtcs.len(), now.len()))
        }
    }

    // A range property's two values are its least and greatest; any other
    // kind of property, or a range that does not report two values, has
    // no range.
    #[test]
    fn only_a_range_property_with_two_values_has_a_range() {
        assert_eq!(range(DRM_MODE_PROP_RANGE, 2, [8, 16]), Some((8, 16)));
        // `DRM_MODE_PROP_ENUM` and `DRM_MODE_PROP_BLOB`.
        assert_eq!(range(1 << 3, 2, [0, 9]), None);
        assert_eq!(range(1 << 4, 0, [0, 0]), None);
        assert_eq!(range(DRM_MODE_PROP_RANGE, 3, [8, 16]), None);
    }

    #[test]
    fn the_resources_are_read_whole() {
        let res = read_resources(kernel(&[39, 49], &[&[40]], &Cell::new(0))).unwrap();
        assert_eq!(res.crtcs, [39, 49]);
        assert_eq!(res.connectors, [40]);
    }

    // A connector plugged in between the call that sizes the buffers and
    // the call that fills them, as a DisplayPort MST hub's can be.
    #[test]
    fn a_connector_plugged_in_between_the_reads_is_listed() {
        let res = read_resources(kernel(&[39], &[&[40], &[40, 41]], &Cell::new(0))).unwrap();
        assert_eq!(res.crtcs, [39]);
        assert_eq!(res.connectors, [40, 41]);
    }

    #[test]
    fn a_connector_unplugged_between_the_reads_is_not_listed() {
        let res = read_resources(kernel(&[39], &[&[40, 41], &[41]], &Cell::new(0))).unwrap();
        assert_eq!(res.connectors, [41]);
    }

    #[test]
    fn counts_that_keep_growing_end_the_reads() {
        let lists: Vec<Vec<u32>> = (1..=40).map(|n| (40..40 + n).collect()).collect();
        let lists: Vec<&[u32]> = lists.iter().map(Vec::as_slice).collect();
        let calls = Cell::new(0);
        let e = read_resources(kernel(&[39], &lists, &calls)).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::Other, "{e}");
        assert_eq!(calls.get(), RESOURCE_READS_MAX);
    }

    fn event(kind: u32, crtc: u32) -> Vec<u8> {
        let mut e = Vec::new();
        e.extend(kind.to_ne_bytes());
        e.extend(32u32.to_ne_bytes());
        e.extend([0u8; 20]);
        e.extend(crtc.to_ne_bytes());
        e
    }

    #[test]
    fn flip_and_vblank_events_name_their_crtcs() {
        let mut bytes = event(DRM_EVENT_FLIP_COMPLETE, 41);
        bytes.extend(event(DRM_EVENT_VBLANK, 99));
        bytes.extend(event(3, 98));
        bytes.extend(event(DRM_EVENT_FLIP_COMPLETE, 42));
        let mut events = Vec::new();
        crtc_events(&bytes, &mut events);
        assert_eq!(
            events,
            [
                CrtcEvent::Flipped(41),
                CrtcEvent::Vblank(99),
                CrtcEvent::Flipped(42)
            ]
        );
    }

    // drm.h: _DRM_VBLANK_RELATIVE is 0x1, _DRM_VBLANK_EVENT 0x4000000,
    // and the CRTC's index sits in bits 1 to 5 (_DRM_VBLANK_HIGH_CRTC_MASK
    // 0x3e).
    #[test]
    fn a_vblank_request_names_its_crtc_in_the_high_bits() {
        assert_eq!(vblank_request(0), Some(0x0400_0001));
        assert_eq!(vblank_request(1), Some(0x0400_0003));
        assert_eq!(vblank_request(31), Some(0x0400_003f));
        assert_eq!(vblank_request(32), None);
    }

    #[test]
    fn a_truncated_event_ends_the_read() {
        let mut bytes = event(DRM_EVENT_FLIP_COMPLETE, 41);
        bytes.extend(&event(DRM_EVENT_FLIP_COMPLETE, 42)[..20]);
        let mut events = Vec::new();
        crtc_events(&bytes, &mut events);
        assert_eq!(events, [CrtcEvent::Flipped(41)]);
        let mut zero = event(DRM_EVENT_FLIP_COMPLETE, 41);
        zero[4..8].copy_from_slice(&0u32.to_ne_bytes());
        crtc_events(&zero, &mut events);
        assert_eq!(events, [CrtcEvent::Flipped(41)]);
    }

    /// The real ioctls on a render node, which needs no DRM master and
    /// changes nothing on the screen: a capability read, an empty event
    /// read, and the calls and the dumb buffer that the kernel keeps to
    /// primary nodes and refuses here with EACCES. Those calls are the
    /// resources, the other lists, a property's name, a vblank wait and
    /// the SETCRTC that turns a CRTC off.
    /// The buffer's path runs on a primary node in tier 3. A host with no
    /// render node says so and proves nothing here. qemu-user (tools/arm)
    /// answers DRM ioctls with ENOTTY: under it, that answer says so and
    /// skips the rest.
    #[test]
    fn a_render_node_through_the_real_ioctls() {
        let Some(path) = (128..136)
            .map(|n| std::path::PathBuf::from(format!("/dev/dri/renderD{n}")))
            .find(|p| p.exists())
        else {
            eprintln!("no render node: skipped");
            return;
        };
        let card = Card::open(&path).expect("open the render node");
        match (
            card.cap(drm_ffi::DRM_CAP_DUMB_BUFFER),
            std::env::var_os("VTIUM_QEMU_USER"),
        ) {
            (Err(e), Some(qemu)) if e.raw_os_error() == Some(Errno::NOTTY.raw_os_error()) => {
                eprintln!(
                    "{} does not translate DRM ioctls (ENOTTY): skipped",
                    qemu.display()
                );
                return;
            }
            (cap, _) => {
                cap.expect("read a capability");
            }
        }
        // GETRESOURCES reaches the kernel's DRM ioctl table, which keeps it
        // to primary nodes.
        let e = card.resources().expect_err("GETRESOURCES on a render node");
        assert_eq!(e.raw_os_error(), Some(Errno::ACCESS.raw_os_error()));
        // So do the list reads vtium makes itself, which answer EACCES and
        // not ENOTTY or EINVAL: each request number names an ioctl in the
        // table.
        for (read, e) in [
            ("GETCONNECTOR", card.connector(1).map(drop)),
            (
                "OBJ_GETPROPERTIES",
                card.properties(1, Object::Crtc).map(drop),
            ),
            ("GETPROPERTY", card.property_name(1).map(drop)),
            ("GETPLANERESOURCES", card.planes().map(drop)),
        ] {
            let e = e.expect_err(read);
            assert_eq!(
                e.raw_os_error(),
                Some(Errno::ACCESS.raw_os_error()),
                "{read}: {e}"
            );
        }
        // SETCRTC, which turns a CRTC off, is kept to the DRM master of a
        // primary node, so the render node refuses it with EACCES too.
        let e = card.disable_crtc(1).expect_err("SETCRTC on a render node");
        assert_eq!(e.raw_os_error(), Some(Errno::ACCESS.raw_os_error()), "{e}");
        // A render node is never a card's DRM master.
        assert_eq!(card.is_master().ok(), Some(false));
        // a render node's driver is a GPU's, never a 1-bit or gray panel's
        assert_eq!(card.levels(), None);
        let mut events = Vec::new();
        card.read_events(&mut events).expect("read no events");
        assert!(events.is_empty());
        // WAIT_VBLANK is kept to primary nodes too.
        let e = card
            .wait_vblank(0)
            .expect_err("WAIT_VBLANK on a render node");
        assert_eq!(e.raw_os_error(), Some(Errno::ACCESS.raw_os_error()));
        match card.create_dumb(64, 32) {
            Ok(dumb) => {
                assert!(dumb.pitch >= 64 * 4);
                let mut map = card.map_dumb(&dumb).expect("map the dumb buffer");
                map.as_mut().fill(0x5a);
                assert!(map.as_mut().iter().all(|&b| b == 0x5a));
                drop(map);
                card.destroy_dumb(dumb.handle)
                    .expect("destroy the dumb buffer");
            }
            Err(e) => assert_eq!(e.raw_os_error(), Some(Errno::ACCESS.raw_os_error())),
        }
    }
}
