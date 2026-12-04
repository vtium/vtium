//! A stand-in DRM card for the tests: connectors, CRTCs and planes in
//! memory, with every commit recorded by property name, flips completed
//! when a test says, and failures planted where a test wants them. It
//! behaves as the kernel does where drm2d depends on it. A commit or a
//! modeset without DRM master is refused with EACCES, and so is a commit
//! that puts a plane or a connector on a CRTC the card does not have
//! (`drm_atomic_plane_set_property`, `drm_atomic_connector_set_property`).
//! A commit while a flip is pending is refused with EBUSY. A commit asking
//! for a flip event that names no CRTC (`prepare_signaling`) or a CRTC that
//! is off and stays off (`drm_atomic_crtc_check`) is refused with EINVAL,
//! and so is a commit that puts a plane on a CRTC the plane cannot drive
//! (`drm_atomic_plane_check`). A commit that leaves a CRTC in its state
//! with a mode and no connector, or a connector and no mode
//! (`drm_atomic_helper_check_modeset`), active with no mode, or with a
//! plane on it and no mode (`drm_atomic_helper_check_plane_state`), is
//! refused with EINVAL; a connector the commit moves puts the CRTC it
//! leaves in the state, as `drm_atomic_set_crtc_for_connector` does. So is
//! a commit that leaves two connectors on one CRTC whose encoders do not
//! clone each other ([`State::clones`], `drm_atomic_check_valid_clones`). A
//! legacy CRTC set takes every other connector off the CRTC it sets, and
//! the CRTC its connector leaves, where no connector is left on it, loses
//! its mode and goes off (`update_output_state`). What a
//! commit sets is what the card reports after it: a connector's encoder and
//! that encoder's CRTC, a connector's `CRTC_ID`, and a CRTC's mode, as the
//! kernel's getters read them back. A wait for a CRTC's next vblank is
//! refused with EINVAL where the CRTC is not active, and with EOPNOTSUPP on
//! a card with no vblank interrupt. Its event comes when a test says the
//! vblank passed, or at once when the CRTC stops being active, as
//! `drm_crtc_vblank_off` sends the events still waiting.
//!
//! A card the kernel removed refuses every ioctl with ENODEV, as
//! `drm_ioctl` does for an unplugged device, and still reads its events.
//!
//! A framebuffer smaller than what it is asked to show is refused with
//! ENOSPC, as the kernel refuses it: a commit whose plane reads past its
//! framebuffer's edge (`drm_atomic_plane_check`), and a legacy CRTC set or
//! page flip whose framebuffer is smaller than the CRTC's mode
//! (`drm_crtc_check_viewport`). A framebuffer wider or taller than the
//! largest the card reports in its resources is refused with EINVAL when
//! it is added (`drm_internal_framebuffer_create`). A card can be made to
//! refuse a plane whose source rectangle does not start at the
//! framebuffer's corner, with EINVAL, as a driver whose planes cannot scan
//! out from an offset would ([`State::src_offset_refused`]), and a plane
//! that shows a framebuffer larger than its planes scan out from, with
//! EINVAL, as a driver that cannot show a framebuffer taller than the
//! screen would ([`State::scanout_most`]).
//!
//! A framebuffer removed while a plane shows it takes the plane off its
//! CRTC (`atomic_remove_fb`). What happens to the CRTC depends on the
//! driver, which [`State::remove_fb`] picks. On amdgpu, the default, the
//! driver refuses a CRTC with no primary plane, so the kernel's
//! `atomic_remove_fb` tries again with the CRTC off and every connector
//! taken off it; the captures of the test seat's amdgpu cards showed
//! exactly that. Drivers that allow a CRTC with no primary plane, i915
//! among them, leave the CRTC on. A dumb buffer keeps what its mappings
//! wrote, for a test to read back. A connector's DPMS and its CRTC's
//! `ACTIVE` are one state, as on an atomic driver: setting either sets
//! the other. A connector may have the three properties that set how the
//! sink reads its colors, `Colorspace`, `HDR_OUTPUT_METADATA` and `max
//! bpc`, and the stand-in refuses a value of them as the kernel does: a
//! property the connector lacks, a `Colorspace` that is not one of its
//! enumerators, a `max bpc` outside its range, or a metadata blob the card
//! does not hold.
//!
//! The kernel's console stands in too. At a hotplug while no process
//! holds master ([`FakeCard::hotplug`]), it lights each connected
//! connector that is on no CRTC with its own framebuffer, as the kernel's
//! fbdev emulation does (`drm_fb_helper_hotplug_event`). A CRTC whose mode
//! the console set then shows nothing until a commit sets the CRTC's mode,
//! its `ACTIVE` or its connectors anew, which is a full modeset
//! (`drm_atomic_crtc_needs_modeset`). That is not a rule the kernel
//! states. It is how this machine's amdgpu cards behave: the small panel
//! stays dark under frames committed on the console's mode until a commit
//! sets its mode again.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::panic,
    reason = "the stand-in's ids and sizes are small, tests build with overflow checks, and a test fails by panicking"
)]

mod ioctls;
pub(crate) mod logs;
mod props;
mod state;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use drm_ffi::drm_mode_modeinfo;
use rustix::io::Errno;

use super::kms::{Connector, CrtcEvent, Encoder};
use super::{Mode, lock};
pub(crate) use state::{BufferCall, Color, Commit, ListRead, Plane, RemoveFb, State};

pub(crate) const PRIMARY: u64 = 1;
pub(crate) const CURSOR: u64 = 2;
pub(crate) const OVERLAY: u64 = 0;

/// A change a test makes to the card.
type Change = Box<dyn FnOnce(&mut State)>;

/// Changes to make to the card, each once, right after a read.
#[derive(Default)]
struct Between(RefCell<Vec<(ListRead, Change)>>);

impl std::fmt::Debug for Between {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let reads: Vec<ListRead> = self.0.borrow().iter().map(|(r, _)| *r).collect();
        f.debug_tuple("Between").field(&reads).finish()
    }
}

/// The bytes of each dumb buffer, by handle: what its mappings wrote.
/// The card's memory, by dumb buffer. A mapping can go to a render thread
/// inside a token and be dropped there, so it is shared across threads.
type Memory = Arc<Mutex<BTreeMap<u32, Vec<u8>>>>;

/// A dumb buffer's mapping: its bytes, written back to the card's memory
/// when the mapping goes, as device memory keeps what was written to it.
#[derive(Debug)]
pub(crate) struct Mapping {
    handle: u32,
    bytes: Vec<u8>,
    memory: Memory,
}

impl std::ops::Deref for Mapping {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.bytes
    }
}

impl AsMut<[u8]> for Mapping {
    fn as_mut(&mut self) -> &mut [u8] {
        &mut self.bytes
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        let bytes = std::mem::take(&mut self.bytes);
        if let Some(m) = lock(&self.memory).get_mut(&self.handle) {
            *m = bytes;
        }
    }
}

/// The stand-in card.
#[derive(Debug)]
pub(crate) struct FakeCard {
    state: RefCell<State>,
    memory: Memory,
    next: Cell<u32>,
    /// Property names by id; ids are given per name.
    names: RefCell<Vec<String>>,
    between: Between,
    /// A socket pair: a byte written to the one makes the other, which
    /// the loop watches, readable while flip events wait.
    events: (Rc<OwnedFd>, UnixStream),
    /// The buffers the GPU draws into that are still allocated, by handle
    /// and size: each leaves when the object that keeps it is dropped.
    #[cfg(feature = "gpu")]
    scanouts: Rc<RefCell<BTreeMap<u32, (u32, u32)>>>,
}

/// What keeps a stand-in buffer the GPU draws into allocated, as a GBM
/// buffer object does: dropped, it frees the buffer.
#[cfg(feature = "gpu")]
struct FakeBo {
    handle: u32,
    live: Rc<RefCell<BTreeMap<u32, (u32, u32)>>>,
}

#[cfg(feature = "gpu")]
impl Drop for FakeBo {
    fn drop(&mut self) {
        self.live.borrow_mut().remove(&self.handle);
    }
}

impl Default for FakeCard {
    fn default() -> FakeCard {
        let (watched, writer) = UnixStream::pair().unwrap_or_else(|e| panic!("socketpair: {e}"));
        watched
            .set_nonblocking(true)
            .unwrap_or_else(|e| panic!("non-blocking: {e}"));
        FakeCard {
            state: RefCell::new(State {
                master: true,
                ..State::default()
            }),
            memory: Memory::default(),
            next: Cell::new(1000),
            names: RefCell::default(),
            between: Between::default(),
            events: (Rc::new(OwnedFd::from(watched)), writer),
            #[cfg(feature = "gpu")]
            scanouts: Rc::default(),
        }
    }
}

impl FakeCard {
    /// An atomic card with universal planes, one CRTC per connector, each
    /// with a primary plane taking damage clips and a cursor plane, and
    /// one overlay plane on every CRTC.
    pub(crate) fn new(connectors: &[(u32, Vec<Mode>)]) -> FakeCard {
        let card = FakeCard::default();
        {
            let mut s = card.state.borrow_mut();
            s.max_fb = (16_384, 16_384);
            s.atomic = true;
            s.universal = true;
            s.hotspot = true;
            let all = (1u32 << connectors.len()) - 1;
            for (i, (id, modes)) in connectors.iter().enumerate() {
                let crtc = 100 + u32::try_from(i).unwrap_or(0);
                let encoder = 200 + u32::try_from(i).unwrap_or(0);
                s.crtcs.push(crtc);
                s.encoders.insert(
                    encoder,
                    Encoder {
                        crtc: 0,
                        possible_crtcs: 1 << i,
                    },
                );
                s.planes.insert(
                    300 + 2 * u32::try_from(i).unwrap_or(0),
                    Plane {
                        crtcs: 1 << i,
                        kind: PRIMARY,
                        damage: true,
                    },
                );
                s.planes.insert(
                    301 + 2 * u32::try_from(i).unwrap_or(0),
                    Plane {
                        crtcs: 1 << i,
                        kind: CURSOR,
                        damage: false,
                    },
                );
                s.listed.push(*id);
                s.dpms.insert(*id, 0);
                s.connectors.insert(
                    *id,
                    Connector {
                        id: *id,
                        kind: 11,
                        kind_id: u32::try_from(i).unwrap_or(0) + 1,
                        connected: true,
                        unknown: false,
                        modes: modes.clone(),
                        mm: (0, 0),
                        encoder: 0,
                        encoders: vec![encoder],
                    },
                );
            }
            s.planes.insert(
                399,
                Plane {
                    crtcs: all,
                    kind: OVERLAY,
                    damage: false,
                },
            );
        }
        card
    }

    /// Gives connector `conn` a `PATH` property naming a blob of `bytes`,
    /// as a driver gives a DisplayPort multi-stream connector the path
    /// `mst:<parent connector>-<port>...`, NUL-terminated.
    pub(crate) fn set_path(&self, conn: u32, bytes: &[u8]) {
        let blob = self.id();
        let mut s = self.state.borrow_mut();
        s.blobs.insert(blob, bytes.to_vec());
        s.paths.insert(conn, blob);
    }

    /// Gives connector `conn` the color state a desktop with HDR on leaves
    /// ([`Color::hdr`]), with the HDR metadata in a blob of its own.
    pub(crate) fn hdr(&self, conn: u32) {
        let blob = self.id();
        let mut s = self.state.borrow_mut();
        s.blobs.insert(blob, vec![0x02; 30]);
        s.color.insert(conn, Color::hdr(blob));
    }

    /// The kernel's hotplug, before the process sees it: while no process
    /// holds master, the console lights each connected connector on no
    /// CRTC with its own framebuffer on the first free CRTC's primary
    /// plane, at `mode`, the bytes of a mode as drm2d sends them.
    pub(crate) fn hotplug(&self, mode: &[u8]) {
        let mut s = self.state.borrow_mut();
        if s.master || s.master_elsewhere {
            return;
        }
        let connected: Vec<(u32, Vec<u32>)> = s
            .connectors
            .values()
            .filter(|c| c.connected && !c.modes.is_empty())
            .filter(|c| s.bound.get(&c.id).is_none_or(|&crtc| crtc == 0))
            .map(|c| (c.id, c.encoders.clone()))
            .collect();
        for (conn, encoders) in connected {
            let Some((encoder, crtc, bit)) = encoders.iter().find_map(|&e| {
                let possible = s.encoders.get(&e)?.possible_crtcs;
                s.crtcs.iter().enumerate().find_map(|(i, &crtc)| {
                    let bit = 1u32 << i;
                    let free = !s.enabled.get(&crtc).copied().unwrap_or(false);
                    (possible & bit != 0 && free).then_some((e, crtc, bit))
                })
            }) else {
                continue;
            };
            let Some(primary) = s
                .planes
                .iter()
                .find(|(_, p)| p.kind == PRIMARY && p.crtcs & bit != 0)
                .map(|(&id, _)| id)
            else {
                continue;
            };
            let fb = self.id();
            let size = mode_of(mode).map_or((0, 0), |m| m.size());
            s.fbs.insert(fb, size);
            s.console_fbs.push(fb);
            if let Some(c) = s.connectors.get_mut(&conn) {
                c.encoder = encoder;
            }
            s.bind(conn, crtc);
            s.active.insert(crtc, true);
            s.enabled.insert(crtc, true);
            s.modes.insert(crtc, mode.to_vec());
            if let Some(m) = mode_of(mode) {
                s.crtc_modes.insert(crtc, m);
            }
            s.plane_crtc.insert(primary, crtc);
            s.plane_fb.insert(primary, fb);
            s.dpms.insert(conn, 0);
            s.console_lit.push(crtc);
        }
    }

    /// Whether `crtc` shows the framebuffer `fb` on its primary plane:
    /// active, on a mode no console left, with the plane on it.
    pub(crate) fn shows(&self, crtc: u32, fb: u32) -> bool {
        let s = self.state.borrow();
        let on_it = s.plane_fb.iter().any(|(plane, &shown)| {
            shown == fb
                && s.plane_crtc.get(plane) == Some(&crtc)
                && s.planes.get(plane).is_some_and(|p| p.kind == PRIMARY)
        });
        on_it && s.active.get(&crtc).copied().unwrap_or(false) && !s.console_lit.contains(&crtc)
    }

    /// The handles of the buffers the GPU draws into that are still
    /// allocated.
    #[cfg(feature = "gpu")]
    pub(crate) fn scanouts(&self) -> Vec<u32> {
        self.scanouts.borrow().keys().copied().collect()
    }

    /// The bytes of the dumb buffer `handle` as its last mapping left
    /// them, if it is still there.
    pub(crate) fn memory(&self, handle: u32) -> Option<Vec<u8>> {
        lock(&self.memory).get(&handle).cloned()
    }

    /// Makes `change` to the card right after the next `read`, as an
    /// object can change between the read that sizes a list and the read
    /// that fills it: a connector torn down and its id given to another,
    /// or a plane added.
    pub(crate) fn after_read(&self, read: ListRead, change: impl FnOnce(&mut State) + 'static) {
        self.between.0.borrow_mut().push((read, Box::new(change)));
    }

    /// Makes the first change waiting for `read`.
    fn changes_after(&self, read: ListRead) {
        let mut between = self.between.0.borrow_mut();
        let Some(at) = between.iter().position(|(r, _)| *r == read) else {
            return;
        };
        let (_, change) = between.remove(at);
        drop(between);
        change(&mut self.state.borrow_mut());
    }

    pub(crate) fn state(&self) -> std::cell::RefMut<'_, State> {
        self.state.borrow_mut()
    }

    /// Completes every pending flip: their events are ready to read, or
    /// lost while [`State::lose_flips`] is set.
    pub(crate) fn complete_flips(&self) {
        let mut s = self.state.borrow_mut();
        let pending = std::mem::take(&mut s.pending);
        if s.lose_flips {
            return;
        }
        if !pending.is_empty() {
            let _ = (&self.events.1).write(b"e");
        }
        s.completed
            .extend(pending.into_iter().map(CrtcEvent::Flipped));
    }

    /// The next vblank passes: each wait for it is reported, and nothing
    /// else, as each flip pending stays pending.
    pub(crate) fn vblank(&self) {
        let mut s = self.state.borrow_mut();
        let waits = std::mem::take(&mut s.vblanks);
        if !waits.is_empty() {
            self.wake();
        }
        s.completed.extend(waits.into_iter().map(CrtcEvent::Vblank));
    }

    /// Makes the descriptor the loop watches readable.
    fn wake(&self) {
        let _ = (&self.events.1).write(b"e");
    }

    /// Ends the waits of each CRTC that is no longer active, and wakes the
    /// loop for their events.
    fn vblank_off(&self, s: &mut State) {
        if s.vblank_off() {
            self.wake();
        }
    }

    /// The commits that were not test-only.
    pub(crate) fn real_commits(&self) -> Vec<Commit> {
        let s = self.state.borrow();
        s.commits
            .iter()
            .filter(|c| !c.test_only())
            .cloned()
            .collect()
    }

    pub(crate) fn last_commit(&self) -> Option<Commit> {
        self.real_commits().pop()
    }

    fn id(&self) -> u32 {
        let id = self.next.get();
        self.next.set(id + 1);
        id
    }
}

/// The mode in `bytes`, a mode blob as drm2d sends it: the kernel's
/// `drm_mode_modeinfo` in memory order.
fn mode_of(bytes: &[u8]) -> Option<Mode> {
    let word = |at: usize| Some(u32::from_ne_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let half = |at: usize| Some(u16::from_ne_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
    let mut name = [0; 32];
    for (to, from) in name.iter_mut().zip(bytes.get(36..68)?) {
        *to = std::ffi::c_char::from_ne_bytes([*from]);
    }
    Some(Mode(drm_mode_modeinfo {
        clock: word(0)?,
        hdisplay: half(4)?,
        hsync_start: half(6)?,
        hsync_end: half(8)?,
        htotal: half(10)?,
        hskew: half(12)?,
        vdisplay: half(14)?,
        vsync_start: half(16)?,
        vsync_end: half(18)?,
        vtotal: half(20)?,
        vscan: half(22)?,
        vrefresh: word(24)?,
        flags: word(28)?,
        type_: word(32)?,
        name,
    }))
}

fn err(e: Errno) -> io::Error {
    io::Error::from_raw_os_error(e.raw_os_error())
}
