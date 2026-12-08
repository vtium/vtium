//! The seat's devices through udev: DRM cards, framebuffers and input
//! devices, found at start and followed as they come and go.
//!
//! [`Udev`] enumerates the `drm`, `graphics` and `input` subsystems once
//! ([`Udev::scan`]) and then watches udev's monitor socket. Each device is
//! kept when its `ID_SEAT` (an input device's from its parent input device)
//! is the seat's, `seat0` when unset, and reported as a [`DeviceEvent`] the
//! owner drains once a turn: a card or framebuffer goes to the displays, an
//! event node to [`crate::input::Input`]. A DRM `change` carrying
//! `HOTPLUG=1` asks the card to look at its connectors again
//! ([`crate::display::Drm2d::poll`]). A device whose `ID_SEAT` changes is
//! removed and added again. While a udev daemon runs, the scan leaves a
//! device that udev has not set up yet to its `add` event, which carries
//! the card's `ID_PATH`. A card udev gave no `ID_PATH`, as every card
//! where no udev daemon runs, takes the path udev's `path_id` would give
//! it, read from sysfs ([`crate::path_id`]). Another device's `add` at a
//! known node replaces the old device.
//!
//! The kernel sends a card's `add` event before an open of the card can
//! succeed: `drm_minor_register` sends it from `device_add`, and only then
//! stores the minor where an open finds it, so an open in between answers
//! ENODEV (`drivers/gpu/drm/drm_drv.c`). The monitor keeps a card whose
//! open answers ENODEV as known but unreported. `drm_dev_register` goes on
//! to register the card's connectors, and `drm_connector_register` sends a
//! `change` event on the card for each of them
//! (`drivers/gpu/drm/drm_connector.c`). At the card's next event the
//! monitor opens the card again, and reports the card once the open
//! succeeds.
//!
//! An event node carries its identity for a head file's rules (ADR-1401
//! D4), read without opening it ([`InputIdentity`]): its udev classes,
//! else the classes udev's rule gives its capability bitmaps; its
//! `ID_PATH`, its USB serial, its unique id, its vendor and product, its
//! name, and its udev properties, bounded by `UDEV_PROPERTIES_MAX` and
//! `UDEV_PROPERTY_MAX`.

#[cfg(feature = "split")]
mod split;
#[cfg(test)]
mod tests;

use crate::words;
#[cfg(feature = "split")]
use split::Sysfs;
#[cfg(feature = "split")]
pub use split::{DRM_MAJOR, FB_MAJOR, INPUT_MAJOR, NodeRefusal, open_seat_node};
#[cfg(all(test, feature = "split"))]
pub(crate) use split::{NodeFacts, admit};

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::path::{Path, PathBuf};

use calloop::generic::Generic;
use calloop::{Interest, LoopHandle, Mode, PostAction};
use rustix::fs::OFlags;
use rustix::io::Errno;

use crate::bounds::{UDEV_PROPERTIES_MAX, UDEV_PROPERTY_MAX};
use crate::input::class::{Bitmaps, Class, Classes};
use crate::ioctl;

/// What kind of device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    Drm,
    Fbdev,
    Input,
}

/// What the seat needs to know of a card or framebuffer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeviceFlags {
    /// The GPU the system booted on: a PCI card with `boot_vga`, or a
    /// platform display controller that is not on USB.
    pub primary: bool,
    /// A hotpluggable helper with display controllers, as a USB display.
    pub aux: bool,
    /// A framebuffer a DRM driver backs, which the seat skips in favour of
    /// the card; also when that cannot be ruled out.
    pub drm_backed: bool,
}

/// A device of the seat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub kind: DeviceKind,
    pub node: PathBuf,
    pub flags: DeviceFlags,
    /// A card's path, which `mode=` lines and the head file's `card:` and
    /// `connector:` name: udev's `ID_PATH`, else the one udev's `path_id`
    /// would give it, read from sysfs ([`crate::path_id::card`]).
    pub id_path: Option<String>,
    /// An event node's identity, boxed: a card's event is the common one.
    pub input: Option<Box<InputIdentity>>,
}

/// What a head file's rules match an input device by (ADR-1401 D4).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputIdentity {
    /// udev's classes where its `input_id` ran, else the classes its rule
    /// gives the device's capability bitmaps.
    pub classes: Classes,
    /// The classes are udev's tags.
    pub tagged: bool,
    /// udev's `ID_PATH`: the port, for `path`.
    pub id_path: Option<String>,
    /// udev's `ID_VENDOR_ID`, `ID_MODEL_ID` and `ID_SERIAL_SHORT`, for
    /// `serial`.
    pub vendor_id: Option<String>,
    pub model_id: Option<String>,
    pub serial_short: Option<String>,
    /// The unique id the device reports, a Bluetooth device's address, for
    /// `bluetooth`.
    pub uniq: Option<String>,
    /// The vendor and product the device reports, for `id`.
    pub id: Option<(u16, u16)>,
    /// The device's name, for `name`.
    pub name: Option<String>,
    /// Its udev properties by name, for `udev:`. Without a udev daemon
    /// they are only the kernel's own, from the node's `uevent` (`MAJOR`,
    /// `MINOR`, `DEVNAME`), which libudev still reads, and none that
    /// udev's rules or hwdb set.
    pub properties: BTreeMap<String, String>,
}

impl InputIdentity {
    /// The identity of an event node udev describes, as the monitor reads
    /// it or as [`crate::listing`] reads it from sysfs and udev's database.
    pub(crate) fn of(dev: &Uevent) -> InputIdentity {
        let property = |name: &str| dev.properties.get(name).map(String::as_str);
        let tags = Classes::from_properties(property);
        let classes = tags.unwrap_or_else(|| {
            Classes::from_bitmaps(&Bitmaps::from_sysfs(|name| {
                dev.attributes.get(name).cloned()
            }))
        });
        let attribute = |name: &str| dev.attributes.get(name).filter(|v| !v.is_empty()).cloned();
        let hex = |name: &str| u16::from_str_radix(attribute(name)?.trim(), 16).ok();
        InputIdentity {
            classes,
            tagged: tags.is_some(),
            id_path: property("ID_PATH").map(str::to_owned),
            vendor_id: property("ID_VENDOR_ID").map(str::to_owned),
            model_id: property("ID_MODEL_ID").map(str::to_owned),
            serial_short: property("ID_SERIAL_SHORT").map(str::to_owned),
            uniq: attribute("uniq"),
            id: hex("id/vendor").zip(hex("id/product")),
            name: attribute("name"),
            properties: dev.properties.clone(),
        }
    }
}

/// What udev reported about the seat's devices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeviceEvent {
    Added(Device),
    Removed {
        kind: DeviceKind,
        node: PathBuf,
    },
    /// A card's connectors changed.
    Hotplug {
        kind: DeviceKind,
        node: PathBuf,
    },
}

/// What a udev event did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Add,
    Remove,
    Change,
    Other,
}

/// One device as udev describes it: what the monitor reads of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Uevent {
    pub(crate) subsystem: Option<String>,
    pub(crate) sysname: String,
    pub(crate) syspath: String,
    pub(crate) devnode: Option<PathBuf>,
    /// udev has set the device up: its rules ran and its database entry,
    /// where `ID_PATH` and `ID_SEAT` come from, is written. A device the
    /// scan finds while the kernel is still adding it is not.
    pub(crate) initialized: bool,
    /// `ID_SEAT`; for an input device, its parent input device's.
    pub(crate) seat: Option<String>,
    /// `ID_PATH`; for a card where udev gave none, the path read from
    /// sysfs.
    pub(crate) id_path: Option<String>,
    /// `HOTPLUG=1`.
    pub(crate) hotplug: bool,
    /// The PCI parent's `boot_vga`, when it has a PCI parent.
    pub(crate) pci_boot_vga: Option<bool>,
    pub(crate) usb_parent: bool,
    pub(crate) platform_parent: bool,
    /// An input device has a parent in the input subsystem.
    pub(crate) input_parent: bool,
    /// An event node's udev properties, read by [`properties`].
    pub(crate) properties: BTreeMap<String, String>,
    /// An event node's parent's sysfs attributes of [`INPUT_ATTRIBUTES`],
    /// each at most `UDEV_PROPERTY_MAX` bytes.
    pub(crate) attributes: BTreeMap<String, String>,
}

/// The udev properties an event node's identity reads by name, read
/// before the rest so the bound never drops them.
const IDENTITY_PROPERTIES: [&str; 5] = [
    "ID_INPUT",
    "ID_PATH",
    "ID_VENDOR_ID",
    "ID_MODEL_ID",
    "ID_SERIAL_SHORT",
];

/// The sysfs attributes of an event node's parent input device its
/// identity reads.
pub(crate) const INPUT_ATTRIBUTES: [&str; 9] = [
    "name",
    "uniq",
    "id/vendor",
    "id/product",
    "capabilities/ev",
    "capabilities/key",
    "capabilities/rel",
    "capabilities/abs",
    "properties",
];

/// The sysfs attributes of [`INPUT_ATTRIBUTES`] an event node's parent
/// shows, read through `read`; one longer than `UDEV_PROPERTY_MAX` bytes,
/// as a device may name itself, is left out with a warning.
pub(crate) fn attributes(read: impl Fn(&str) -> Option<String>) -> BTreeMap<String, String> {
    INPUT_ATTRIBUTES
        .into_iter()
        .filter_map(|name| {
            let value = read(name)?;
            if value.len() > UDEV_PROPERTY_MAX {
                words::left_out_sysfs_name_past_bound(name, crate::log_to::warn("monitor"));
                return None;
            }
            Some((name.to_owned(), value))
        })
        .collect()
}

/// `value` with its items sorted where `name` is one of udev's multi-valued
/// properties: `DEVLINKS` joins links by spaces, and `TAGS` and
/// `CURRENT_TAGS` join tags as `:a:b:`. A `udev:` glob matches the joined
/// value, so the sort makes a glob place a device the same way on every run.
pub(crate) fn ordered(name: &str, value: String) -> String {
    let (sep, wrap) = match name {
        "DEVLINKS" => (' ', false),
        "TAGS" | "CURRENT_TAGS" => (':', true),
        _ => return value,
    };
    let mut items: Vec<&str> = value.split(sep).filter(|i| !i.is_empty()).collect();
    items.sort_unstable();
    let joined = items.join(&sep.to_string());
    if wrap && !items.is_empty() {
        format!(":{joined}:")
    } else {
        joined
    }
}

/// An event node's properties, bounded: those its identity reads by name
/// (`named`) first, then the rest in udev's order (`all`), each name and
/// value at most `UDEV_PROPERTY_MAX` bytes together and at most
/// `UDEV_PROPERTIES_MAX` of them.
pub(crate) fn properties(
    named: impl Fn(&str) -> Option<String>,
    all: impl Iterator<Item = (String, String)>,
) -> BTreeMap<String, String> {
    let names = IDENTITY_PROPERTIES
        .into_iter()
        .chain(Class::ALL.map(Class::property));
    let first = names.filter_map(|n| Some((n.to_owned(), named(n)?)));
    let mut kept = BTreeMap::new();
    let mut dropped: usize = 0;
    for (name, value) in first.chain(all) {
        let value = ordered(&name, value);
        if kept.contains_key(&name) {
            continue;
        }
        if kept.len() >= UDEV_PROPERTIES_MAX
            || name.len().saturating_add(value.len()) > UDEV_PROPERTY_MAX
        {
            dropped = dropped.saturating_add(1);
            continue;
        }
        kept.insert(name, value);
    }
    if dropped > 0 {
        words::left_out_dropped_udev_properties_past(dropped, crate::log_to::warn("monitor"));
    }
    kept
}

/// What the monitor reads from a card or framebuffer it opens, so the
/// tests can answer for one.
pub(crate) trait Probe {
    /// The DRM driver's name.
    fn drm_driver(&mut self, node: &Path) -> io::Result<String>;
    /// The framebuffer's id, `fb_fix_screeninfo.id`.
    fn fb_id(&mut self, node: &Path) -> io::Result<String>;
}

/// The socket a udev daemon listens on. While it is present, udev sets up
/// each device and then announces it.
const UDEV_CONTROL: &str = "/run/udev/control";

/// Whether a udev daemon runs: its control socket is present.
pub(crate) fn udev_daemon_runs() -> bool {
    Path::new(UDEV_CONTROL).exists()
}

/// A monitor socket's builder, for a machine where a udev daemon runs or
/// not.
///
/// While a udev daemon runs, the monitor listens to udev's events. udev
/// sends a device's event once its rules have run and its database entry
/// is written, so the event carries the device's `ID_SEAT` and `ID_PATH`.
/// The kernel sends its own event for the device before that, so the
/// monitor does not listen to both, which would report each device twice.
///
/// Without a udev daemon nobody sends udev's events, so the monitor
/// listens to the kernel's own uevents, and a keyboard, pointer or card
/// plugged in after vtium starts still reaches it. Where `/dev` is
/// devtmpfs, `device_add` creates the device's node (`devtmpfs_create_node`)
/// before it sends the add event (`kobject_uevent`), so the node is there
/// when the event arrives. Where `/dev` is a tmpfs that mdev fills, the
/// open can come before the node does. `Input` then logs a warning and
/// drops the device, and does not try it again.
///
/// Only the kernel can send on its group. The kernel creates its uevent
/// socket with `NL_CFG_F_NONROOT_RECV` alone (`uevent_net_init`), so
/// `netlink_sendmsg` refuses with `EPERM` a sender aimed at that group,
/// unless the sender has `CAP_NET_ADMIN` in the user namespace that owns
/// the network namespace. Port 0 belongs to the kernel alone. A process
/// can also hand the kernel a uevent to send, which needs `CAP_SYS_ADMIN`.
/// The kernel then sends it only in that process's own network namespace,
/// so from another namespace it never reaches vtium's socket in the
/// initial one. An unprivileged process therefore cannot inject an event.
/// systemd's libudev checks too: it drops a message on the kernel's group
/// whose sender's port is not 0. Its check of the sender's credentials
/// accepts the process's own uid as well as root's. libudev-zero, which
/// distributions without udev may use, checks only the group and the port.
/// libudev applies the monitor's subsystems in its own code, because its
/// socket filter reads only the header of udev's messages.
///
/// An event from the kernel carries only the kernel's own properties of
/// the device, such as `DEVNAME`, `MAJOR` and `MINOR`, as the scan reads
/// them without a daemon. So the rules of a head file match a device
/// plugged in later by what sysfs shows, as they match one found at the
/// start. `class`, from udev's `input_id` rule applied to the device's
/// capability bitmaps, `id`, `name` and `bluetooth` match as they would
/// with a daemon, and so do `card` and `connector`, which read a card's
/// path from sysfs. `path` and `serial` read properties that udev writes,
/// so they match nothing, and `udev:` sees only the kernel's properties.
/// Every device is on `seat0`, as no daemon gives one an `ID_SEAT`.
///
/// The monitor picks its source once, when it starts. Where a udev daemon
/// starts later, the monitor goes on listening to the kernel, so a device
/// plugged in then still arrives, without the properties udev gives it,
/// and `Monitor::add` reports a device it already knows by its syspath no
/// second time. Where the daemon stops later, or a killed daemon leaves
/// `/run/udev/control` behind, the monitor stays on udev's group, which
/// nobody sends to, so a device plugged in after that is lost until vtium
/// restarts.
///
/// References:
/// - ADR-1401 D4, "Keys that need udev's database": the keys that match
///   without a daemon.
/// - ADR-1401 D8: a keyboard plugged in later walks the rules.
pub(crate) fn monitor(udev_daemon: bool) -> io::Result<udev::MonitorBuilder> {
    if udev_daemon {
        udev::MonitorBuilder::new()
    } else {
        udev::MonitorBuilder::new_kernel()
    }
}

/// The netlink multicast group of the kernel's own uevents, the group a
/// monitor of the kernel's source joins. A monitor of udev's events joins
/// group 2.
#[cfg(test)]
pub(crate) const KERNEL_GROUP: u32 = 1;

/// The netlink multicast groups that a monitor's `socket` joined, as a
/// mask.
#[cfg(test)]
pub(crate) fn netlink_groups(socket: impl AsFd) -> io::Result<u32> {
    let address = rustix::net::getsockname(socket)?;
    Ok(rustix::net::netlink::SocketAddrNetlink::try_from(address)?.groups())
}

/// Where the kernel shows sysfs, under which a card's path is read where
/// udev gave the card none.
const SYSFS: &str = "/sys";

/// A device the monitor found, and the sysfs path of the device the
/// kernel had at its node then.
#[derive(Debug)]
struct Known {
    kind: DeviceKind,
    syspath: String,
    /// The monitor reported the device. A card whose open answered ENODEV
    /// because the kernel was still adding it is not reported until the
    /// card's next event finds it open.
    reported: bool,
}

/// The seat's devices, as the events so far leave them.
#[derive(Debug)]
pub(crate) struct Monitor {
    seat: String,
    /// A udev daemon runs, so a device it has not set up yet is announced
    /// later by its `add` event.
    udev_daemon: bool,
    known: BTreeMap<PathBuf, Known>,
    events: Vec<DeviceEvent>,
}

impl Monitor {
    pub(crate) fn new(seat: &str) -> Monitor {
        Monitor {
            seat: seat.to_owned(),
            udev_daemon: false,
            known: BTreeMap::new(),
            events: Vec::new(),
        }
    }

    /// The monitor, on a machine where a udev daemon runs or not.
    pub(crate) fn with_udev_daemon(self, runs: bool) -> Monitor {
        Monitor {
            udev_daemon: runs,
            ..self
        }
    }

    pub(crate) fn events(&mut self) -> std::vec::Drain<'_, DeviceEvent> {
        self.events.drain(..)
    }

    /// One event from the monitor socket.
    pub(crate) fn handle(&mut self, action: Action, dev: &Uevent, probe: &mut dyn Probe) {
        match action {
            Action::Add => self.add(dev, probe),
            Action::Remove => self.remove(dev),
            Action::Change => self.change(dev, probe),
            Action::Other => {}
        }
    }

    /// A device found by the scan or added.
    ///
    /// While a udev daemon runs, a device it has not set up yet is left
    /// for its `add` event, which comes once udev has written the card's
    /// `ID_PATH` and the device's `ID_SEAT`. A node already reported is
    /// reported again only when another device now has it, as when a
    /// GPU's driver takes the node over from the boot framebuffer's
    /// driver: the old device is removed first.
    pub(crate) fn add(&mut self, dev: &Uevent, probe: &mut dyn Probe) {
        let Some(node) = dev.devnode.as_ref() else {
            return;
        };
        if self.udev_daemon && !dev.initialized {
            log::debug!(target: "monitor", "{}: udev has not set it up yet, so its add event reports it", dev.syspath);
            return;
        }
        // Whether this is a card the kernel was still adding at its last
        // event, which the monitor opens again now.
        let waited = match self.known.get(node) {
            Some(known) if known.syspath == dev.syspath => {
                if known.reported {
                    log::debug!(target: "monitor", "not adding {} again", dev.syspath);
                    return;
                }
                true
            }
            Some(_) => {
                log::debug!(target: "monitor", "{} now belongs to {}", node.display(), dev.syspath);
                self.forget(node);
                false
            }
            None => false,
        };
        let kind = match dev.subsystem.as_deref() {
            Some("drm") if numbered(&dev.sysname, "card") => DeviceKind::Drm,
            Some("graphics") if numbered(&dev.sysname, "fb") => DeviceKind::Fbdev,
            Some("input") if dev.sysname.starts_with("event") && dev.input_parent => {
                DeviceKind::Input
            }
            Some(other) => {
                log::debug!(target: "monitor", "not adding {} ({other})", dev.syspath);
                return;
            }
            None => {
                log::debug!(target: "monitor", "not adding {}: no subsystem", dev.syspath);
                return;
            }
        };
        if dev.seat.as_deref().unwrap_or("seat0") != self.seat {
            log::debug!(target: "monitor", "not adding {}: another seat's", dev.syspath);
            return;
        }
        let flags = match kind {
            DeviceKind::Drm => drm_flags(dev, node, probe),
            DeviceKind::Fbdev => Some(fb_flags(node, probe)),
            DeviceKind::Input => Some(DeviceFlags::default()),
        };
        let Some(flags) = flags else {
            log::info!(target: "monitor", "{} cannot be opened yet, because the kernel is still adding the card. vtium opens the card at the card's next event from the kernel.", node.display());
            self.known.insert(
                node.clone(),
                Known {
                    kind,
                    syspath: dev.syspath.clone(),
                    reported: false,
                },
            );
            return;
        };
        if waited {
            log::info!(target: "monitor", "the kernel has finished adding the card {}, and vtium opens the card now", node.display());
        }
        let input = (kind == DeviceKind::Input).then(|| Box::new(InputIdentity::of(dev)));
        self.known.insert(
            node.clone(),
            Known {
                kind,
                syspath: dev.syspath.clone(),
                reported: true,
            },
        );
        self.events.push(DeviceEvent::Added(Device {
            kind,
            node: node.clone(),
            flags,
            id_path: (kind == DeviceKind::Drm)
                .then(|| dev.id_path.clone())
                .flatten(),
            input,
        }));
    }

    fn remove(&mut self, dev: &Uevent) {
        let Some(node) = dev.devnode.as_ref() else {
            return;
        };
        self.forget(node);
    }

    /// Reports the device at `node` removed, if it was reported.
    fn forget(&mut self, node: &Path) {
        match self.known.remove(node) {
            Some(known) if !known.reported => {
                log::debug!(target: "monitor", "removing {}, which was never reported", node.display());
            }
            Some(known) => {
                log::debug!(target: "monitor", "removing {} from seat {}", node.display(), self.seat);
                self.events.push(DeviceEvent::Removed {
                    kind: known.kind,
                    node: node.to_owned(),
                });
            }
            None => log::debug!(target: "monitor", "removing an unknown device"),
        }
    }

    /// A known device that moved to another seat is removed and added
    /// again; an unknown one may have moved to this seat; a card not
    /// reported yet, because the kernel was still adding it, is opened
    /// again; a known card reports a hotplug.
    fn change(&mut self, dev: &Uevent, probe: &mut dyn Probe) {
        let Some(node) = dev.devnode.as_ref() else {
            return;
        };
        let Some(kind) = self.known.get(node).filter(|k| k.reported).map(|k| k.kind) else {
            self.add(dev, probe);
            return;
        };
        if dev.seat.as_deref().unwrap_or("seat0") != self.seat {
            self.remove(dev);
            self.add(dev, probe);
            return;
        }
        if dev.hotplug {
            self.events.push(DeviceEvent::Hotplug {
                kind,
                node: node.clone(),
            });
        }
    }
}

/// Whether `name` is `prefix` and a number, as `card0` or `fb1`.
fn numbered(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// A card is primary when its PCI parent was the boot VGA device, or when
/// it is a platform display controller not on USB.
pub(crate) fn primary(dev: &Uevent) -> bool {
    match dev.pci_boot_vga {
        Some(boot_vga) => boot_vga,
        None => !dev.usb_parent && dev.platform_parent,
    }
}

/// A card is [`primary`], and auxiliary when its driver is `udl`. `None`
/// when the card's open answers ENODEV, as the open of a card the kernel
/// is still adding does.
fn drm_flags(dev: &Uevent, node: &Path, probe: &mut dyn Probe) -> Option<DeviceFlags> {
    let primary = primary(dev);
    let aux = match probe.drm_driver(node) {
        Ok(driver) => {
            log::debug!(target: "monitor", "DRM device {} uses driver {driver}", node.display());
            driver == "udl"
        }
        Err(e) if e.raw_os_error() == Some(Errno::NODEV.raw_os_error()) => return None,
        Err(e) => {
            words::cannot_get_driver_e(node.display(), &e, crate::log_to::warn("monitor"));
            false
        }
    };
    Some(DeviceFlags {
        primary,
        aux,
        drm_backed: false,
    })
}

/// A framebuffer is DRM-backed unless its id says otherwise: a DRM
/// driver's ends in `drmfb`, or is `nouveaufb` or `psbfb`.
fn fb_flags(node: &Path, probe: &mut dyn Probe) -> DeviceFlags {
    match probe.fb_id(node) {
        Ok(id) => fb_id_flags(Some(&id)),
        Err(e) => {
            words::cannot_read_id_e(node.display(), &e, crate::log_to::warn("monitor"));
            fb_id_flags(None)
        }
    }
}

/// [`fb_flags`] of a framebuffer whose id is `id`, `None` where it cannot
/// be read, which leaves it DRM-backed.
pub(crate) fn fb_id_flags(id: Option<&str>) -> DeviceFlags {
    let mut flags = DeviceFlags {
        drm_backed: true,
        ..DeviceFlags::default()
    };
    if let Some(id) = id {
        if !id.ends_with("drmfb") && id != "nouveaufb" && id != "psbfb" {
            flags.drm_backed = false;
        }
        flags.aux = id == "udlfb";
        flags.primary = id == words::VESA_VGA;
    }
    flags
}

/// Opens each card and framebuffer read-write to read its driver or id.
struct Nodes;

impl Probe for Nodes {
    fn drm_driver(&mut self, node: &Path) -> io::Result<String> {
        let fd = open(node)?;
        let mut name = Vec::new();
        drm_ffi::get_version(fd.as_fd(), Some(&mut name), None, None)?;
        let bytes: Vec<u8> = name.iter().map(|&c| c.to_ne_bytes()[0]).collect();
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn fb_id(&mut self, node: &Path) -> io::Result<String> {
        let fd = open(node)?;
        let fix = ioctl::fb_get_fix(fd.as_fd())?;
        let end = fix.id.iter().position(|&b| b == 0).unwrap_or(fix.id.len());
        Ok(String::from_utf8_lossy(fix.id.get(..end).unwrap_or_default()).into_owned())
    }
}

fn open(node: &Path) -> io::Result<OwnedFd> {
    Ok(rustix::fs::open(
        node,
        OFlags::RDWR | OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    )?)
}

/// udev's view of the seat: the scan and the monitor socket.
pub struct Udev {
    socket: udev::MonitorSocket,
    monitor: Monitor,
    /// Read each card's driver and each framebuffer's id from sysfs
    /// instead of opening the node, as a process without root must.
    #[cfg(feature = "split")]
    sysfs: bool,
}

impl std::fmt::Debug for Udev {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Udev")
            .field("monitor", &self.monitor)
            .finish_non_exhaustive()
    }
}

impl Udev {
    /// Listens for the `drm` (`drm_minor`), `graphics` and `input`
    /// subsystems on behalf of `seat`: to udev while a udev daemon runs,
    /// else to the kernel's own events. Nothing is reported until
    /// [`Udev::scan`].
    pub fn new(seat: &str) -> io::Result<Udev> {
        Udev::listening(seat, udev_daemon_runs())
    }

    /// [`Udev::new`] on a machine where a udev daemon runs or not.
    pub(crate) fn listening(seat: &str, udev_daemon: bool) -> io::Result<Udev> {
        let socket = monitor(udev_daemon)?
            .match_subsystem_devtype("drm", "drm_minor")?
            .match_subsystem("graphics")?
            .match_subsystem("input")?
            .listen()?;
        let flags = rustix::fs::fcntl_getfl(&socket)?;
        rustix::fs::fcntl_setfl(&socket, flags | OFlags::NONBLOCK)?;
        Ok(Udev {
            socket,
            monitor: Monitor::new(seat).with_udev_daemon(udev_daemon),
            #[cfg(feature = "split")]
            sysfs: false,
        })
    }

    /// From here on, reads each card's driver and each framebuffer's id
    /// from sysfs, and opens no node. The drawer runs without root and
    /// cannot open a card or a framebuffer itself, so it probes this way.
    /// A card the kernel is still adding then reads as added, since sysfs
    /// has no answer that tells it apart, and the broker's open of it
    /// answers `ENODEV`.
    ///
    /// References:
    /// - ADR-1400 D1: the driver probe's open, which needs root.
    #[cfg(feature = "split")]
    #[must_use]
    pub fn probing_sysfs(self) -> Udev {
        Udev {
            sysfs: true,
            ..self
        }
    }

    /// Reports every device of the seat present now.
    pub fn scan(&mut self) -> io::Result<()> {
        #[cfg(feature = "split")]
        if self.sysfs {
            return self.scan_with(&mut Sysfs::default());
        }
        self.scan_with(&mut Nodes)
    }

    pub(crate) fn scan_with(&mut self, probe: &mut dyn Probe) -> io::Result<()> {
        let mut enumerator = udev::Enumerator::new()?;
        for subsystem in ["drm", "graphics", "input"] {
            enumerator.match_subsystem(subsystem)?;
        }
        for dev in enumerator.scan_devices()? {
            self.monitor.add(&uevent(&dev), probe);
        }
        Ok(())
    }

    /// What changed since the last call.
    pub fn events(&mut self) -> std::vec::Drain<'_, DeviceEvent> {
        self.monitor.events()
    }

    /// Reads every event waiting on the monitor socket.
    pub fn receive(&mut self) {
        for event in self.socket.iter() {
            let action = match event.action().and_then(OsStr::to_str) {
                Some("add") => Action::Add,
                Some("remove") => Action::Remove,
                Some("change") => Action::Change,
                _ => Action::Other,
            };
            let dev = uevent(&event);
            #[cfg(feature = "split")]
            if self.sysfs {
                self.monitor.handle(action, &dev, &mut Sysfs::default());
                continue;
            }
            self.monitor.handle(action, &dev, &mut Nodes);
        }
    }

    /// Puts the monitor socket in the loop behind `handle`. `access` finds
    /// it in the loop's data, or `None` once it is gone.
    pub fn insert<D, A>(&self, handle: &LoopHandle<'static, D>, access: A) -> io::Result<()>
    where
        D: 'static,
        A: Fn(&mut D) -> Option<&mut Udev> + 'static,
    {
        let fd = self.socket.as_fd().try_clone_to_owned()?;
        handle
            .insert_source(
                Generic::new(fd, Interest::READ, Mode::Level),
                move |readiness, _, data: &mut D| {
                    let Some(udev) = access(data) else {
                        return Ok(PostAction::Remove);
                    };
                    if readiness.error {
                        log::warn!(target: "monitor", "{}", words::UDEV_MONITOR_CLOSED);
                        return Ok(PostAction::Remove);
                    }
                    udev.receive();
                    Ok(PostAction::Continue)
                },
            )
            .map_err(|e| io::Error::from(e.error))?;
        Ok(())
    }
}

/// What the monitor reads of a udev device.
fn uevent(dev: &udev::Device) -> Uevent {
    let text = |s: Option<&OsStr>| s.map(|s| s.to_string_lossy().into_owned());
    let input_parent = dev.parent_with_subsystem("input").ok().flatten();
    let seat = if dev.subsystem() == Some(OsStr::new("input")) {
        input_parent
            .as_ref()
            .and_then(|p| text(p.property_value("ID_SEAT")))
    } else {
        text(dev.property_value("ID_SEAT"))
    };
    let parent = |subsystem: &str| dev.parent_with_subsystem(subsystem).ok().flatten();
    let pci = parent("pci");
    let event_node = dev.subsystem() == Some(OsStr::new("input"))
        && dev.sysname().to_string_lossy().starts_with("event");
    let card = dev.subsystem() == Some(OsStr::new("drm"))
        && numbered(&dev.sysname().to_string_lossy(), "card");
    let id_path = text(dev.property_value("ID_PATH"));
    let id_path = if card {
        crate::path_id::card(id_path, Path::new(SYSFS), dev.syspath())
    } else {
        id_path
    };
    let (properties, attributes) = match (&input_parent, event_node) {
        (Some(p), true) => (
            properties(
                |name| text(dev.property_value(name)),
                dev.properties().map(|e| {
                    (
                        e.name().to_string_lossy().into_owned(),
                        e.value().to_string_lossy().into_owned(),
                    )
                }),
            ),
            attributes(|name| text(p.attribute_value(name))),
        ),
        _ => (BTreeMap::new(), BTreeMap::new()),
    };
    Uevent {
        subsystem: text(dev.subsystem()),
        sysname: dev.sysname().to_string_lossy().into_owned(),
        syspath: dev.syspath().to_string_lossy().into_owned(),
        devnode: dev.devnode().map(Path::to_owned),
        initialized: dev.is_initialized(),
        seat,
        id_path,
        hotplug: dev.property_value("HOTPLUG") == Some(OsStr::new("1")),
        pci_boot_vga: pci
            .as_ref()
            .map(|p| p.attribute_value("boot_vga") == Some(OsStr::new("1"))),
        usb_parent: parent("usb").is_some(),
        platform_parent: parent("platform").is_some(),
        input_parent: input_parent.is_some(),
        properties,
        attributes,
    }
}
