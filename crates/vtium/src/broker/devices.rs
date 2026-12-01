//! The broker's VT and devices: the drawer's requests for the cards, the
//! framebuffers, the input devices, DRM master, the switches and the VT's
//! modes, served by vtium-platform's [`Holder`].
//!
//! The broker opens the VT before it starts the drawer, as vtium in one
//! process opens it: the device the `vt` key names, or a free VT. It then
//! holds the VT for the drawer's whole run. Once a turn of the broker's
//! loop, the holder acts on the switches the kernel asked for and on the
//! release's bound. After any end of the drawer, the broker gives the VT
//! back through [`Devices::give_back`], and its panic hook puts the VT back
//! if the broker itself panics.
//!
//! In seat mode, seatd or logind serves the drawer's devices and the VT's
//! modes, and the broker holds the VT only to switch it when the drawer
//! asks and to see it hang up, through vtium-platform's [`SeatHolder`]. It
//! refuses the drawer's requests for a device or for DRM master, and
//! gives nothing back after the drawer's end: the seat manager sets text
//! mode and `K_UNICODE` when the drawer's seat closes.
//!
//! References:
//! - ADR-1400 D4, "What the broker does": the VT, the devices, master, the
//!   release's bound and the acquire, and what seat mode leaves to the
//!   seat manager.
//! - ADR-1400 D4, "When the drawer dies": the restore after any end of the
//!   drawer, and the broker's own panic hook; in seat mode the seat
//!   manager's restore.

use std::cell::RefCell;
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use vtium_platform::event_loop::Loop;
use vtium_platform::vt::Tty;
use vtium_platform::vt::broker::{Holder, SeatHolder};

use super::outbox::Outbox;
use super::protocol::Request;

/// The seat the broker serves. vtium's VTs are seat0's.
const SEAT: &str = "seat0";

/// The VT the broker holds: the device the `vt` key names, or a free VT
/// that the kernel finds, as vtium in one process chooses it.
pub fn vt_path(args: &[OsString]) -> io::Result<PathBuf> {
    let loaded = vtium::config::load(args, &mut vtium::config::read_file);
    let start = vtium::start::Start::new(&loaded.config, String::new());
    match start.vt {
        Some(vt) => Ok(vt),
        None => Tty::find()?.ok_or_else(|| io::Error::other("no VT found")),
    }
}

/// What the broker holds of the VT: the VT and the devices in direct
/// mode, or the VT alone in seat mode.
enum Held {
    Direct(Rc<RefCell<Holder>>),
    Seat(Rc<RefCell<SeatHolder>>),
}

/// The VT and the devices the broker holds for the drawer.
pub struct Devices {
    held: Held,
    /// The seat manager that serves the devices in seat mode, by its name.
    manager: &'static str,
    /// The refusal of a request for a device or for master in seat mode
    /// was logged, which happens once.
    refusal_told: bool,
}

impl Devices {
    /// Opens the VT at `path` in the broker's loop and takes it, with the
    /// broker's panic hook set to put it back. Call it before the drawer
    /// starts, while the broker has one thread.
    pub fn open<D: 'static>(lp: &mut Loop<D>, path: &std::path::Path) -> io::Result<Devices> {
        let (tty, num) = Tty::open(path)?;
        let holder = Holder::start(lp, tty, num, SEAT)?;
        let restore = holder.borrow().restorer()?;
        vtium::hook::restore_first(move || restore.run());
        log::info!(target: "broker", "vtium's root process holds VT {num} for its drawing process");
        Ok(Devices {
            held: Held::Direct(holder),
            manager: "",
            refusal_told: false,
        })
    }

    /// Opens the VT at `path` in the broker's loop in seat mode, where
    /// `manager`, seatd or logind, serves the drawer's devices: the broker
    /// switches the VT when the drawer asks and watches it for a hangup,
    /// and changes nothing of it. Nothing needs putting back after a
    /// panic, since the seat manager restores the VT when the drawer's
    /// seat closes.
    pub fn open_seat<D: 'static>(
        lp: &mut Loop<D>,
        path: &std::path::Path,
        manager: &'static str,
    ) -> io::Result<Devices> {
        let (tty, num) = Tty::open(path)?;
        let holder = SeatHolder::start(lp, tty, num)?;
        log::info!(target: "broker", "vtium's root process holds VT {num} to switch it for its drawing process, which takes its devices from {manager}");
        Ok(Devices {
            held: Held::Seat(holder),
            manager,
            refusal_told: false,
        })
    }

    /// Whether the devices serve `request`.
    pub fn serves(request: &Request) -> bool {
        Holder::<Tty>::serves(request)
    }

    /// Serves one of the drawer's requests for the devices or the VT, and
    /// sends the answers. In seat mode a request for a device or for
    /// master is refused, and the first refusal is logged.
    pub fn serve(
        &mut self,
        request: Request,
        now: Instant,
        out: &mut Outbox<'_>,
    ) -> io::Result<()> {
        let orders = match &self.held {
            Held::Direct(holder) => holder.borrow_mut().serve(request, now),
            Held::Seat(holder) => {
                if matches!(
                    request,
                    Request::OpenDevice { .. } | Request::TakeMaster { .. }
                ) && !std::mem::replace(&mut self.refusal_told, true)
                {
                    log::warn!(target: "broker", "{}", super::words::seat_mode_refuses(self.manager));
                }
                holder.borrow_mut().serve(request)
            }
        };
        send(orders, out)
    }

    /// Acts on the VT's switches and the release's bound, and sends what
    /// follows. Returns whether the drawer must stop: the VT hung up, or a
    /// release reached its bound before the drawer answered. A drawer that
    /// lets a release run out is hung, or its displays are, and it would
    /// leave the VT with the keyboard off at the next switch back, so the
    /// broker stops it, puts the VT back and exits with a failure, which
    /// the unit's `Restart=` and `OnFailure=` act on.
    ///
    /// References:
    /// - ADR-1500 D7, the note of 2026-11-29: the broker ends a drawer
    ///   that misses the release's bound.
    pub fn turn(&mut self, now: Instant, out: &mut Outbox<'_>) -> bool {
        let holder = match &self.held {
            Held::Direct(holder) => holder,
            Held::Seat(holder) => return holder.borrow().stops_drawer(),
        };
        let orders = holder.borrow_mut().turn(now);
        if let Err(e) = send(orders, out) {
            log::warn!(target: "broker", "vtium's root process cannot tell its drawing process about the VT: {e}");
        }
        holder.borrow().stops_drawer()
    }

    /// When the broker's loop must run [`Devices::turn`] again.
    pub fn due(&self) -> Option<Instant> {
        match &self.held {
            Held::Direct(holder) => holder.borrow().due(),
            Held::Seat(_) => None,
        }
    }

    /// A handle that gives the VT back after the drawer's end: text mode,
    /// `VT_AUTO` and the saved keyboard mode, then master dropped and the
    /// input devices revoked. In seat mode it does nothing, since the seat
    /// manager restores the VT and the broker holds no device.
    pub fn give_back(&self) -> impl FnMut() + use<> {
        let holder = match &self.held {
            Held::Direct(holder) => Some(Rc::clone(holder)),
            Held::Seat(_) => None,
        };
        move || {
            if let Some(holder) = &holder {
                holder.borrow_mut().give_back();
            }
        }
    }
}

/// Sends each order, each with its descriptor, and returns the first
/// error.
fn send(orders: vtium_platform::vt::broker::Orders, out: &mut Outbox<'_>) -> io::Result<()> {
    let mut first = Ok(());
    for (order, fd) in orders {
        if let Err(e) = out.order(order, fd) {
            first = first.and(Err(e));
        }
    }
    first
}
