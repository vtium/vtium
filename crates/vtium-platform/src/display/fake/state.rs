//! What the stand-in card holds: its connectors, encoders, CRTCs and
//! planes, its buffers and blobs, the commits it saw and the failures a
//! test planted, with how a connector put on a CRTC changes what the card
//! reports and the kernel's checks of a CRTC as a commit leaves it.

use std::collections::{BTreeMap, VecDeque};

use drm_ffi::DRM_MODE_ATOMIC_TEST_ONLY;
use rustix::io::Errno;

use super::super::Mode;
use super::super::kms::{Connector, CrtcEvent, Encoder};

/// A commit as the card saw it.
#[derive(Clone, Debug)]
pub(crate) struct Commit {
    pub(crate) flags: u32,
    /// (object, property name, value), in the order set.
    pub(crate) props: Vec<(u32, String, u64)>,
    /// The blobs the commit named, as they were when it was made.
    pub(crate) blobs: BTreeMap<u64, Vec<u8>>,
}

impl Commit {
    pub(crate) fn get(&self, object: u32, name: &str) -> Option<u64> {
        self.props
            .iter()
            .rev()
            .find(|(o, n, _)| *o == object && n == name)
            .map(|p| p.2)
    }

    /// The blob a property named, as it was when the commit was made.
    pub(crate) fn blob(&self, object: u32, name: &str) -> Option<&Vec<u8>> {
        self.blobs.get(&self.get(object, name)?)
    }

    pub(crate) fn test_only(&self) -> bool {
        self.flags & DRM_MODE_ATOMIC_TEST_ONLY != 0
    }

    /// Whether any property of the commit names `object` or holds it.
    pub(crate) fn mentions(&self, object: u32) -> bool {
        self.props
            .iter()
            .any(|(o, _, v)| *o == object || *v == u64::from(object))
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Plane {
    pub(crate) crtcs: u32,
    pub(crate) kind: u64,
    pub(crate) damage: bool,
}

/// What the card holds. Tests reach it through [`FakeCard::state`].
#[derive(Debug, Default)]
pub(crate) struct State {
    /// The widest and the tallest framebuffer the card makes, as its
    /// resources report them; [`FakeCard::new`] sets 16,384 for each, as
    /// amdgpu reports. A card a test builds by hand leaves them at 0, and
    /// then adds a framebuffer of any size, but drm2d makes no tall buffer
    /// on it.
    pub(crate) max_fb: (u32, u32),
    /// The driver refuses a plane whose source rectangle starts anywhere
    /// but the framebuffer's corner, with EINVAL, test-only commits
    /// included.
    pub(crate) src_offset_refused: bool,
    /// The widest and the tallest framebuffer the driver's planes scan
    /// out from, where that is less than the largest it makes: a commit
    /// that puts a larger framebuffer on a plane is refused with EINVAL,
    /// test-only commits included, as a driver whose planes cannot show a
    /// framebuffer larger than the screen would. 0 sets no such limit.
    pub(crate) scanout_most: (u32, u32),
    pub(crate) atomic: bool,
    pub(crate) universal: bool,
    pub(crate) hotspot: bool,
    pub(crate) crtcs: Vec<u32>,
    /// Connectors listed by the card, in order.
    pub(crate) listed: Vec<u32>,
    /// Connectors that answer; one listed and absent here is gone.
    pub(crate) connectors: BTreeMap<u32, Connector>,
    pub(crate) encoders: BTreeMap<u32, Encoder>,
    /// The pairs of encoders that may drive one CRTC together, as their
    /// `possible_clones` say. Every encoder clones itself, as the kernel
    /// makes it do (`fixup_encoder_possible_clones`), and no other unless a
    /// pair here names both.
    pub(crate) clones: Vec<(u32, u32)>,
    pub(crate) crtc_modes: BTreeMap<u32, Mode>,
    pub(crate) planes: BTreeMap<u32, Plane>,
    /// The DPMS value of each connector.
    pub(crate) dpms: BTreeMap<u32, u64>,
    /// Connectors that have no DPMS property.
    pub(crate) no_dpms: Vec<u32>,
    /// The `PATH` property of each connector that has one, a blob's id,
    /// as a driver gives a DisplayPort multi-stream connector its own; one
    /// absent here has no `PATH` property, as every other connector.
    pub(crate) paths: BTreeMap<u32, u32>,
    /// Blobs replaced once read: the next read of the id finds these
    /// bytes, as when the blob is freed between two reads and its id given
    /// to another.
    pub(crate) replaced: BTreeMap<u32, Vec<u8>>,
    /// Objects whose properties cannot be read: the read fails with
    /// EFAULT.
    pub(crate) unreadable: Vec<u32>,
    /// Objects given this many more properties than their own, named
    /// `EXTRA0` on.
    pub(crate) extra_props: BTreeMap<u32, usize>,
    /// The connectors probed, one entry a probe, as a read of a connector
    /// with no room for modes probes it while the card is master.
    pub(crate) probes: Vec<u32>,
    /// Planes whose possible CRTCs cannot be read, and the reads that
    /// fail for every object: `planes`, `crtc_mode`, `cap` and `encoder`.
    /// Each fails with EIO.
    pub(crate) crtcs_unreadable: Vec<u32>,
    pub(crate) failing: Vec<&'static str>,
    /// The CRTC each connector is on, each CRTC's `ACTIVE`, and the CRTC
    /// each plane is on, as the commits so far left them.
    pub(crate) bound: BTreeMap<u32, u32>,
    pub(crate) active: BTreeMap<u32, bool>,
    /// Each CRTC's mode is set, as the commits so far left it; a CRTC no
    /// commit has named has one where [`State::crtc_modes`] shows one.
    pub(crate) enabled: BTreeMap<u32, bool>,
    pub(crate) plane_crtc: BTreeMap<u32, u32>,
    /// The framebuffer each plane shows.
    pub(crate) plane_fb: BTreeMap<u32, u32>,
    /// The part of its framebuffer each plane shows, as the commits so far
    /// left it: each plane's `SRC_X`, `SRC_Y`, `SRC_W` and `SRC_H`, in 16.16
    /// fixed point.
    pub(crate) plane_src: BTreeMap<(u32, &'static str), u64>,
    /// The card is this process's DRM master. The open makes it so, as the
    /// kernel makes the first opener of a card no process holds master of.
    pub(crate) master: bool,
    /// Another process holds master: taking it fails.
    pub(crate) master_elsewhere: bool,
    /// The times master was let go while held.
    pub(crate) master_drops: usize,
    /// The times a drop of master was refused with EINVAL, as the kernel
    /// refuses it on an open file that is not the master
    /// (`drm_dropmaster_ioctl`).
    pub(crate) master_drops_refused: usize,
    /// The kernel gives no answer to whether this file is the master: the
    /// question fails with ENOTTY, so vtium cannot tell.
    pub(crate) master_unanswered: bool,
    /// The kernel removed the card, as when a native driver takes the
    /// display over from simpledrm: every ioctl fails with ENODEV
    /// (`drm_ioctl` checks `drm_dev_is_unplugged`), and a read of the
    /// card's events still reads.
    pub(crate) kernel_removed: bool,
    /// The ioctls tried since the card was removed, by name.
    pub(crate) calls_removed: Vec<&'static str>,
    /// The number of ioctls the card still answers before the kernel
    /// removes it, so a test removes it partway through an operation.
    pub(crate) remove_after: Option<usize>,
    /// An ioctl answered ENODEV ([`Kms::removed`]).
    pub(crate) answered_nodev: bool,
    pub(crate) commits: Vec<Commit>,
    /// Errors the next commits return, one each.
    pub(crate) commit_errors: VecDeque<Errno>,
    /// Errors the next dumb buffers' creations return, one each.
    pub(crate) dumb_errors: VecDeque<Errno>,
    /// Errors the next legacy CRTC sets return, one each.
    pub(crate) set_crtc_errors: VecDeque<Errno>,
    /// A mode's size at which every legacy CRTC set fails with EBUSY, as a
    /// CRTC that stays busy for that mode.
    pub(crate) busy_size: Option<(u32, u32)>,
    /// Errors the next framebuffers' creations return, one each.
    pub(crate) fb_errors: VecDeque<Errno>,
    /// Errors the next creations of buffers the GPU draws into return, one
    /// each.
    #[cfg(feature = "gpu")]
    pub(crate) scanout_errors: VecDeque<Errno>,
    /// The card makes no buffer the GPU draws into, as a machine without
    /// libgbm: each creation fails with EOPNOTSUPP.
    #[cfg(feature = "gpu")]
    pub(crate) no_scanouts: bool,
    /// Errors the next dumb buffers' mappings return, one each.
    pub(crate) map_errors: VecDeque<Errno>,
    /// The calls on buffers and framebuffers, in order, failed ones
    /// included.
    pub(crate) buffer_calls: Vec<BufferCall>,
    /// The cursor plane's side the card reports; 0 reports 256.
    pub(crate) cursor_side: u64,
    /// The card's directory in sysfs, a stand-in one; none by default.
    pub(crate) sysfs: Option<std::path::PathBuf>,
    /// CRTCs no commit may drive, as past a bandwidth limit: a commit
    /// that names one, and a legacy CRTC set of one, is refused with
    /// EINVAL.
    pub(crate) refused: Vec<u32>,
    /// CRTCs no commit may light, as past a bandwidth limit: a commit that
    /// sets a mode on one is refused with EINVAL, and one that turns it
    /// off is taken.
    pub(crate) refused_modes: Vec<u32>,
    /// Connectors the card refuses on one CRTC, each as (connector, CRTC):
    /// a legacy CRTC set of that connector on that CRTC is refused with
    /// EINVAL, as where the two together pass a bandwidth limit.
    pub(crate) refused_on: Vec<(u32, u32)>,
    pub(crate) page_flips: Vec<(u32, u32)>,
    pub(crate) set_crtcs: Vec<(u32, u32, u32, Mode)>,
    /// The CRTCs the legacy calls turned off, in order.
    pub(crate) disabled_crtcs: Vec<u32>,
    /// CRTCs with a flip pending, and those whose flip completed.
    pub(crate) pending: Vec<u32>,
    /// Flips complete without their events, as a driver that loses them.
    pub(crate) lose_flips: bool,
    /// The CRTCs whose next vblank was asked for, and the events read
    /// next: the flips completed and the vblanks passed.
    pub(crate) vblanks: Vec<u32>,
    /// The card has no vblank interrupt and no software vblank timer, as
    /// simpledrm, udl and gud have none: a wait for a vblank is refused
    /// with EOPNOTSUPP.
    pub(crate) no_vblank: bool,
    pub(crate) completed: Vec<CrtcEvent>,
    pub(crate) blobs: BTreeMap<u32, Vec<u8>>,
    pub(crate) dumbs: BTreeMap<u32, (u32, u32)>,
    pub(crate) fbs: BTreeMap<u32, (u32, u32)>,
    /// Each CRTC's mode, as the commits and the console set it.
    pub(crate) modes: BTreeMap<u32, Vec<u8>>,
    /// The CRTCs whose mode the console set and no full modeset has set
    /// since. They show nothing, as on this machine's amdgpu cards; the
    /// kernel states no such rule.
    pub(crate) console_lit: Vec<u32>,
    /// The framebuffers the console put on a plane.
    pub(crate) console_fbs: Vec<u32>,
    /// What removing a framebuffer a primary plane shows does to its CRTC.
    pub(crate) remove_fb: RemoveFb,
    /// The color state of each connector that has the three properties
    /// that set it, `Colorspace`, `HDR_OUTPUT_METADATA` and `max bpc`, as
    /// the commits and the legacy property sets so far left it. A
    /// connector absent here has none of the three.
    pub(crate) color: BTreeMap<u32, Color>,
    /// The color properties the driver refuses to set, each named by its
    /// connector and its name, with EINVAL, as a driver refuses a value its
    /// sink cannot take.
    pub(crate) color_refused: Vec<(u32, &'static str)>,
}

/// The `Colorspace` values the stand-in's connectors offer: `Default`, 0,
/// and `BT2020_RGB`, 9, as the kernel numbers them
/// (`DRM_MODE_COLORIMETRY_DEFAULT`, `DRM_MODE_COLORIMETRY_BT2020_RGB`).
pub(crate) const COLORSPACES: [u64; 2] = [0, 9];

/// A connector's color state: its `Colorspace`, the blob its
/// `HDR_OUTPUT_METADATA` names (0 for none) and its `max bpc`, with the
/// range of `max bpc` the driver allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Color {
    pub(crate) colorspace: u64,
    pub(crate) hdr_metadata: u64,
    pub(crate) max_bpc: u64,
    pub(crate) bpc_range: (u64, u64),
}

impl Color {
    /// The color state a desktop leaves with HDR on, as KWin left DP-8 on
    /// the maintainer's machine (vtium/vtium#253): BT.2020 RGB, the HDR
    /// metadata in blob `blob`, and 16 bits per color asked for, in amdgpu's
    /// range of 8 to 16 (`amdgpu_dm.c`).
    pub(crate) fn hdr(blob: u32) -> Color {
        Color {
            colorspace: 9,
            hdr_metadata: u64::from(blob),
            max_bpc: 16,
            bpc_range: (8, 16),
        }
    }
}

/// What removing the framebuffer a primary plane shows does to the plane's
/// CRTC, which depends on the driver.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RemoveFb {
    /// The CRTC goes off and its connectors leave it, as on amdgpu.
    #[default]
    CrtcOff,
    /// Only the plane goes off, and the CRTC stays on with its mode and
    /// connectors, as on i915.
    PlaneOff,
}

impl State {
    /// Ends each wait for the vblank of a CRTC that is no longer active,
    /// as `drm_crtc_vblank_off` does: its event is read next. Says whether
    /// any ended.
    pub(super) fn vblank_off(&mut self) -> bool {
        let (off, on): (Vec<u32>, Vec<u32>) = std::mem::take(&mut self.vblanks)
            .into_iter()
            .partition(|c| !self.active.get(c).copied().unwrap_or(false));
        self.vblanks = on;
        let ended = !off.is_empty();
        self.completed
            .extend(off.into_iter().map(CrtcEvent::Vblank));
        ended
    }

    /// Puts connector `conn` on `crtc`, or on none when 0, as the card
    /// reports it afterwards: the connector's encoder, and that encoder's
    /// CRTC.
    pub(crate) fn bind(&mut self, conn: u32, crtc: u32) {
        self.bound.insert(conn, crtc);
        let Some(c) = self.connectors.get(&conn) else {
            return;
        };
        let old = c.encoder;
        let new = self.encoder_for(conn, crtc);
        if let Some(c) = self.connectors.get_mut(&conn) {
            c.encoder = new;
        }
        let shared = |s: &State, e: u32| {
            s.connectors
                .values()
                .any(|c| c.id != conn && c.encoder == e)
        };
        if old != 0
            && old != new
            && !shared(self, old)
            && let Some(e) = self.encoders.get_mut(&old)
        {
            e.crtc = 0;
        }
        if let Some(e) = self.encoders.get_mut(&new) {
            e.crtc = crtc;
        }
    }

    /// The encoder connector `conn` drives `crtc` through, 0 for none: the
    /// one it is on where that one can drive `crtc`, else the first of its
    /// encoders that can, as the kernel's `atomic_best_encoder` helpers
    /// pick it.
    fn encoder_for(&self, conn: u32, crtc: u32) -> u32 {
        let Some(c) = self.connectors.get(&conn) else {
            return 0;
        };
        let bit = self
            .crtcs
            .iter()
            .position(|&x| x == crtc)
            .map_or(0, |i| 1u32 << i);
        let can = |e: u32| {
            self.encoders
                .get(&e)
                .is_some_and(|e| e.possible_crtcs & bit != 0)
        };
        if crtc == 0 {
            0
        } else if c.encoder != 0 && can(c.encoder) {
            c.encoder
        } else {
            c.encoders.iter().copied().find(|&e| can(e)).unwrap_or(0)
        }
    }

    /// Whether the encoders of the connectors `commit` leaves on `crtc`
    /// may all drive it together, as the kernel checks it for a CRTC the
    /// commit sets anew (`drm_atomic_check_valid_clones`, called where
    /// `drm_atomic_crtc_needs_modeset`): two connectors on one CRTC are a
    /// clone, which only encoders that clone each other can drive. A CRTC
    /// is set anew where the commit changes its mode or its `ACTIVE`, or
    /// puts a connector on it or takes one off.
    pub(super) fn clones_valid(&self, commit: &Commit, crtc: u32) -> bool {
        let after = |conn: u32| {
            let before = self.bound.get(&conn).copied().unwrap_or(0);
            let after = commit
                .get(conn, "CRTC_ID")
                .map_or(before, |v| u32::try_from(v).unwrap_or(0));
            (before, after)
        };
        let mode = commit.get(crtc, "MODE_ID").is_some()
            && commit.blob(crtc, "MODE_ID") != self.modes.get(&crtc);
        let active = commit
            .get(crtc, "ACTIVE")
            .is_some_and(|a| (a != 0) != self.active.get(&crtc).copied().unwrap_or(false));
        let anew = mode
            || active
            || self.connectors.keys().any(|&conn| {
                let (before, after) = after(conn);
                before != after && (before == crtc || after == crtc)
            });
        if !anew {
            return true;
        }
        let on: Vec<u32> = self
            .connectors
            .keys()
            .copied()
            .filter(|&conn| after(conn).1 == crtc)
            .map(|conn| self.encoder_for(conn, crtc))
            .collect();
        on.iter().all(|&e| {
            on.iter()
                .all(|&f| e == f || self.clones.contains(&(e, f)) || self.clones.contains(&(f, e)))
        })
    }

    /// Whether `crtc` passes the kernel's checks as `commit` leaves it:
    /// a mode exactly where a connector is on it, and active or showing a
    /// plane only with a mode.
    pub(super) fn consistent(&self, commit: &Commit, crtc: u32) -> bool {
        let after = |object: u32, name: &str, before: Option<u32>| {
            commit
                .get(object, name)
                .map_or(before, |v| u32::try_from(v).ok())
                .unwrap_or(0)
        };
        let enabled = commit.get(crtc, "MODE_ID").map_or_else(
            || {
                self.enabled
                    .get(&crtc)
                    .copied()
                    .unwrap_or_else(|| self.crtc_modes.contains_key(&crtc))
            },
            |v| v != 0,
        );
        let active = commit.get(crtc, "ACTIVE").map_or_else(
            || self.active.get(&crtc).copied().unwrap_or(false),
            |v| v != 0,
        );
        let connected = self
            .connectors
            .keys()
            .any(|&c| after(c, "CRTC_ID", self.bound.get(&c).copied()) == crtc);
        let planes = self
            .planes
            .keys()
            .any(|&p| after(p, "CRTC_ID", self.plane_crtc.get(&p).copied()) == crtc);
        enabled == connected && (enabled || !active && !planes)
    }
}

/// A call on a buffer or a framebuffer, with the id it names: the dumb
/// buffer's handle, or for `RmFb` the framebuffer's id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BufferCall {
    CreateDumb(u32),
    /// A buffer the GPU draws into, by its handle.
    #[cfg(feature = "gpu")]
    CreateScanout(u32),
    AddFb(u32),
    /// A framebuffer over a buffer the GPU draws into, by its handle.
    #[cfg(feature = "gpu")]
    AddScanoutFb(u32),
    MapDumb(u32),
    RmFb(u32),
    DestroyDumb(u32),
}

/// A read of a list, after which a test can change the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListRead {
    /// A read of a connector's modes and encoders.
    Connector(u32),
    /// A read of an object's properties.
    Properties(u32),
    /// A read of the card's planes.
    Planes,
}
