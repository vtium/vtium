//! The monitor against recorded udev streams: a scan at start, then the
//! hotplug events after it.

#![expect(clippy::panic, reason = "a test fails by panicking")]

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use rustix::io::Errno;

use super::{
    Action, Device, DeviceEvent, DeviceFlags, DeviceKind, InputIdentity, KERNEL_GROUP, Monitor,
    Probe, Udev, Uevent, attributes, netlink_groups, properties,
};
use crate::bounds::{UDEV_PROPERTIES_MAX, UDEV_PROPERTY_MAX};
use crate::input::{Class, Classes};
use crate::words;

/// Answers for the cards and framebuffers by node; any other node fails,
/// as an open would.
#[derive(Default)]
struct Answers {
    drivers: BTreeMap<PathBuf, String>,
    fb_ids: BTreeMap<PathBuf, String>,
    /// The cards the kernel is still adding. The kernel sends a card's add
    /// event from `device_add` in `drm_minor_register`, and only after
    /// that stores the minor where `drm_minor_acquire` finds it, so an
    /// open of the card's node in between answers ENODEV
    /// (`drivers/gpu/drm/drm_drv.c`).
    adding: BTreeSet<PathBuf>,
    asked: Vec<PathBuf>,
}

impl Probe for Answers {
    fn drm_driver(&mut self, node: &Path) -> io::Result<String> {
        self.asked.push(node.to_owned());
        if self.adding.contains(node) {
            return Err(io::Error::from_raw_os_error(Errno::NODEV.raw_os_error()));
        }
        self.drivers
            .get(node)
            .cloned()
            .ok_or_else(|| io::Error::from(io::ErrorKind::PermissionDenied))
    }

    fn fb_id(&mut self, node: &Path) -> io::Result<String> {
        self.asked.push(node.to_owned());
        self.fb_ids
            .get(node)
            .cloned()
            .ok_or_else(|| io::Error::from(io::ErrorKind::PermissionDenied))
    }
}

fn device(subsystem: &str, sysname: &str, devnode: Option<&str>) -> Uevent {
    Uevent {
        subsystem: Some(subsystem.to_owned()),
        sysname: sysname.to_owned(),
        syspath: format!("/sys/class/{subsystem}/{sysname}"),
        devnode: devnode.map(PathBuf::from),
        ..Uevent::default()
    }
}

/// The boot GPU: a PCI card with `boot_vga`.
fn card0() -> Uevent {
    Uevent {
        id_path: Some(String::from("pci-0000:03:00.0")),
        pci_boot_vga: Some(true),
        ..device("drm", "card0", Some("/dev/dri/card0"))
    }
}

/// A USB display on DisplayLink's driver.
fn card1() -> Uevent {
    Uevent {
        id_path: Some(String::from("pci-0000:00:14.0-usb-0:2:1.0")),
        pci_boot_vga: Some(false),
        usb_parent: true,
        ..device("drm", "card1", Some("/dev/dri/card1"))
    }
}

fn keyboard() -> Uevent {
    Uevent {
        input_parent: true,
        ..device("input", "event3", Some("/dev/input/event3"))
    }
}

/// The devices a machine with one PCI card, its connector, its render
/// node, a framebuffer the card backs, a keyboard and a mouse lists, with
/// the nodes the monitor skips among them.
fn machine() -> Vec<Uevent> {
    vec![
        card0(),
        device("drm", "card0-HDMI-A-1", None),
        device("drm", "renderD128", Some("/dev/dri/renderD128")),
        device("graphics", "fb0", Some("/dev/fb0")),
        device("graphics", "fbcon", None),
        Uevent {
            input_parent: true,
            ..device("input", "input3", None)
        },
        keyboard(),
        Uevent {
            input_parent: true,
            ..device("input", "mouse0", Some("/dev/input/mouse0"))
        },
        Uevent {
            input_parent: true,
            ..device("input", "event4", Some("/dev/input/event4"))
        },
    ]
}

fn answers() -> Answers {
    let mut a = Answers::default();
    a.drivers
        .insert(PathBuf::from("/dev/dri/card0"), String::from("amdgpu"));
    a.drivers
        .insert(PathBuf::from("/dev/dri/card1"), String::from("udl"));
    a.fb_ids
        .insert(PathBuf::from("/dev/fb0"), String::from("amdgpudrmfb"));
    a
}

fn added(kind: DeviceKind, node: &str, flags: DeviceFlags, id_path: Option<&str>) -> DeviceEvent {
    DeviceEvent::Added(Device {
        kind,
        node: PathBuf::from(node),
        flags,
        id_path: id_path.map(String::from),
        input: (kind == DeviceKind::Input).then(Box::default),
    })
}

// covers: platform.vt-switch
#[test]
fn the_scan_reports_the_seats_cards_framebuffers_and_event_nodes() {
    let mut monitor = Monitor::new("seat0");
    let mut probe = answers();
    for dev in machine() {
        monitor.add(&dev, &mut probe);
    }
    assert_eq!(
        monitor.events().collect::<Vec<_>>(),
        [
            added(
                DeviceKind::Drm,
                "/dev/dri/card0",
                DeviceFlags {
                    primary: true,
                    ..DeviceFlags::default()
                },
                Some("pci-0000:03:00.0"),
            ),
            added(
                DeviceKind::Fbdev,
                "/dev/fb0",
                DeviceFlags {
                    drm_backed: true,
                    ..DeviceFlags::default()
                },
                None,
            ),
            added(
                DeviceKind::Input,
                "/dev/input/event3",
                DeviceFlags::default(),
                None
            ),
            added(
                DeviceKind::Input,
                "/dev/input/event4",
                DeviceFlags::default(),
                None
            ),
        ]
    );
    // Only the card and the framebuffer were opened to read their flags.
    assert_eq!(
        probe.asked,
        [PathBuf::from("/dev/dri/card0"), PathBuf::from("/dev/fb0")]
    );
    // A second scan, as a monitor event racing the scan, adds nothing.
    for dev in machine() {
        monitor.add(&dev, &mut probe);
    }
    assert_eq!(monitor.events().count(), 0);
}

#[test]
fn devices_of_another_seat_are_skipped_unopened() {
    let mut monitor = Monitor::new("seat0");
    let mut probe = answers();
    let mut other = card1();
    other.seat = Some(String::from("seat1"));
    monitor.add(&other, &mut probe);
    let mut kbd = keyboard();
    kbd.seat = Some(String::from("seat1"));
    monitor.add(&kbd, &mut probe);
    assert_eq!(monitor.events().count(), 0);
    assert!(probe.asked.is_empty());
    // The other seat sees them.
    let mut seat1 = Monitor::new("seat1");
    seat1.add(&other, &mut probe);
    seat1.add(&kbd, &mut probe);
    assert_eq!(seat1.events().count(), 2);
}

#[test]
fn a_usb_display_is_auxiliary_and_a_platform_controller_primary() {
    let mut monitor = Monitor::new("seat0");
    let mut probe = answers();
    monitor.add(&card1(), &mut probe);
    let soc = Uevent {
        platform_parent: true,
        ..device("drm", "card2", Some("/dev/dri/card2"))
    };
    monitor.add(&soc, &mut probe);
    let soc_usb = Uevent {
        platform_parent: true,
        usb_parent: true,
        ..device("drm", "card3", Some("/dev/dri/card3"))
    };
    monitor.add(&soc_usb, &mut probe);
    let flags: Vec<DeviceFlags> = monitor
        .events()
        .filter_map(|e| match e {
            DeviceEvent::Added(d) => Some(d.flags),
            _ => None,
        })
        .collect();
    assert_eq!(
        flags,
        [
            DeviceFlags {
                aux: true,
                ..DeviceFlags::default()
            },
            DeviceFlags {
                primary: true,
                ..DeviceFlags::default()
            },
            DeviceFlags::default(),
        ]
    );
}

#[test]
fn a_framebuffer_is_drm_backed_unless_its_id_says_otherwise() {
    let cases = [
        ("amdgpudrmfb", true, false, false),
        ("nouveaufb", true, false, false),
        ("psbfb", true, false, false),
        ("efifb", false, false, false),
        ("udlfb", false, true, false),
        (words::VESA_VGA, false, false, true),
    ];
    for (id, drm_backed, aux, primary) in cases {
        let mut monitor = Monitor::new("seat0");
        let mut probe = Answers::default();
        probe
            .fb_ids
            .insert(PathBuf::from("/dev/fb0"), String::from(id));
        monitor.add(&device("graphics", "fb0", Some("/dev/fb0")), &mut probe);
        let flags = monitor.events().find_map(|e| match e {
            DeviceEvent::Added(d) => Some(d.flags),
            _ => None,
        });
        assert_eq!(
            flags,
            Some(DeviceFlags {
                primary,
                aux,
                drm_backed
            }),
            "{id}"
        );
    }
    // A framebuffer that cannot be read may be a card's: it is DRM-backed.
    let mut monitor = Monitor::new("seat0");
    monitor.add(
        &device("graphics", "fb1", Some("/dev/fb1")),
        &mut Answers::default(),
    );
    let flags = monitor.events().find_map(|e| match e {
        DeviceEvent::Added(d) => Some(d.flags),
        _ => None,
    });
    assert_eq!(flags.map(|f| f.drm_backed), Some(true));
}

#[test]
fn hotplug_events_add_remove_and_poll_the_seats_devices() {
    let mut monitor = Monitor::new("seat0");
    let mut probe = answers();
    for dev in machine() {
        monitor.add(&dev, &mut probe);
    }
    monitor.events().for_each(drop);
    let hotplug = Uevent {
        hotplug: true,
        ..card0()
    };
    let stream = [
        (Action::Change, hotplug.clone()),
        // A change without HOTPLUG asks nothing.
        (Action::Change, card0()),
        (Action::Add, card1()),
        (Action::Remove, keyboard()),
        // A remove of a node never added is ignored.
        (
            Action::Remove,
            device("input", "event9", Some("/dev/input/event9")),
        ),
        (Action::Other, card1()),
        (Action::Add, keyboard()),
    ];
    for (action, dev) in &stream {
        monitor.handle(*action, dev, &mut probe);
    }
    assert_eq!(
        monitor.events().collect::<Vec<_>>(),
        [
            DeviceEvent::Hotplug {
                kind: DeviceKind::Drm,
                node: PathBuf::from("/dev/dri/card0"),
            },
            added(
                DeviceKind::Drm,
                "/dev/dri/card1",
                DeviceFlags {
                    aux: true,
                    ..DeviceFlags::default()
                },
                Some("pci-0000:00:14.0-usb-0:2:1.0"),
            ),
            DeviceEvent::Removed {
                kind: DeviceKind::Input,
                node: PathBuf::from("/dev/input/event3"),
            },
            added(
                DeviceKind::Input,
                "/dev/input/event3",
                DeviceFlags::default(),
                None
            ),
        ]
    );
}

#[test]
fn a_device_that_changes_seat_leaves_or_joins() {
    let mut monitor = Monitor::new("seat0");
    let mut probe = answers();
    monitor.handle(Action::Add, &keyboard(), &mut probe);
    monitor.events().for_each(drop);
    let mut moved = keyboard();
    moved.seat = Some(String::from("seat1"));
    monitor.handle(Action::Change, &moved, &mut probe);
    assert_eq!(
        monitor.events().collect::<Vec<_>>(),
        [DeviceEvent::Removed {
            kind: DeviceKind::Input,
            node: PathBuf::from("/dev/input/event3"),
        }]
    );
    // A change on an unknown device that is now this seat's adds it.
    monitor.handle(Action::Change, &keyboard(), &mut probe);
    assert_eq!(
        monitor.events().collect::<Vec<_>>(),
        [added(
            DeviceKind::Input,
            "/dev/input/event3",
            DeviceFlags::default(),
            None
        )]
    );
}

#[test]
fn a_change_keeps_an_event_node_on_its_parents_seat() {
    let mut monitor = Monitor::new("seat1");
    let mut kbd = keyboard();
    kbd.seat = Some(String::from("seat1"));
    monitor.handle(Action::Add, &kbd, &mut Answers::default());
    assert_eq!(monitor.events().count(), 1);
    // The node's own ID_SEAT, unset on an event node, would remove and add
    // the keyboard again at the change.
    monitor.handle(Action::Change, &kbd, &mut Answers::default());
    assert_eq!(monitor.events().count(), 0);
}

#[test]
fn an_event_node_needs_its_input_parent() {
    let mut monitor = Monitor::new("seat0");
    let orphan = device("input", "event5", Some("/dev/input/event5"));
    monitor.add(&orphan, &mut Answers::default());
    assert_eq!(monitor.events().count(), 0);
}

/// libudev on the machine running the tests: the scan reads sysfs and
/// udev's database and opens no device, as the stand-in answers for the
/// cards and framebuffers.
#[test]
fn the_scan_reads_this_machines_devices_through_libudev() {
    let mut udev = Udev::new("seat0").unwrap_or_else(|e| panic!("the udev monitor: {e}"));
    let mut probe = Answers::default();
    udev.scan_with(&mut probe)
        .unwrap_or_else(|e| panic!("the scan: {e}"));
    let events: Vec<DeviceEvent> = udev.events().collect();
    for event in &events {
        let DeviceEvent::Added(d) = event else {
            panic!("a scan only adds: {event:?}");
        };
        let name = d.node.to_string_lossy();
        let prefix = match d.kind {
            DeviceKind::Drm => "/dev/dri/card",
            DeviceKind::Fbdev => "/dev/fb",
            DeviceKind::Input => "/dev/input/event",
        };
        assert!(name.starts_with(prefix), "{name} as {:?}", d.kind);
    }
    // The cards and framebuffers found were each asked about once.
    let cards = events
        .iter()
        .filter(|e| matches!(e, DeviceEvent::Added(d) if d.kind != DeviceKind::Input))
        .count();
    assert_eq!(probe.asked.len(), cards);
    // Nothing is waiting on the monitor socket that the loop would miss.
    udev.receive();
}

/// Without a udev daemon nobody sends udev's events, so the monitor
/// listens to the kernel's own. With one, it listens to udev alone: the
/// kernel's event for a device comes before udev has set the device up.
#[test]
fn without_a_udev_daemon_the_monitor_listens_to_the_kernel() {
    let groups = |udev_daemon| {
        let udev = Udev::listening("seat0", udev_daemon)
            .unwrap_or_else(|e| panic!("the udev monitor: {e}"));
        netlink_groups(&udev.socket).unwrap_or_else(|e| panic!("the monitor's address: {e}"))
    };
    assert_eq!(groups(false), KERNEL_GROUP);
    // libudev leaves udev's monitor in no group where it finds no daemon
    // and no devtmpfs, as in some containers, so only the kernel's group
    // is ruled out.
    assert_eq!(groups(true) & KERNEL_GROUP, 0);
}

fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|&(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

/// The numpad of ADR-1401's Evidence, its keyboard interface, as sysfs
/// and udev describe it; its serial stands in for the real one.
fn numpad(tagged: bool) -> Uevent {
    let mut properties = map(&[
        ("ID_INPUT", "1"),
        ("ID_INPUT_KEY", "1"),
        ("ID_INPUT_KEYBOARD", "1"),
        ("ID_PATH", "pci-0000:15:00.0-usb-0:3.4.1:1.1"),
        ("ID_VENDOR_ID", "2dc8"),
        ("ID_MODEL_ID", "5204"),
        ("ID_SERIAL_SHORT", "0000000001"),
        ("VTIUM_ROLE", "numpad"),
    ]);
    if !tagged {
        properties.clear();
    }
    Uevent {
        input_parent: true,
        properties,
        attributes: map(&[
            ("name", "8BitDo Retro 18 Numpad Keyboard"),
            ("uniq", "0000000001"),
            ("id/vendor", "2dc8"),
            ("id/product", "5204"),
            ("capabilities/ev", "12001f"),
            (
                "capabilities/key",
                "733eff 0 0 483ffff17aff32d bfd4444600000000 1 130ff38b17c007 ffff7bfad9415fff febeffdfffefffff fffffffffffffffe",
            ),
            ("capabilities/rel", "1040"),
            ("capabilities/abs", "100000000"),
            ("properties", "0"),
        ]),
        ..device("input", "event24", Some("/dev/input/event24"))
    }
}

fn identity(dev: &Uevent) -> InputIdentity {
    let mut monitor = Monitor::new("seat0");
    monitor.add(dev, &mut answers());
    match monitor.events().next() {
        Some(DeviceEvent::Added(Device {
            input: Some(input), ..
        })) => *input,
        other => panic!("not an input device: {other:?}"),
    }
}

fn keyboard_classes() -> Classes {
    Classes::empty().with(Class::Keyboard).with(Class::Key)
}

#[test]
fn an_event_node_carries_its_identity_from_udev_and_sysfs() {
    let id = identity(&numpad(true));
    assert_eq!(id.classes, keyboard_classes());
    assert!(id.tagged);
    assert_eq!(
        id.id_path.as_deref(),
        Some("pci-0000:15:00.0-usb-0:3.4.1:1.1")
    );
    assert_eq!(
        (
            id.vendor_id.as_deref(),
            id.model_id.as_deref(),
            id.serial_short.as_deref()
        ),
        (Some("2dc8"), Some("5204"), Some("0000000001"))
    );
    assert_eq!(id.uniq.as_deref(), Some("0000000001"));
    assert_eq!(id.id, Some((0x2dc8, 0x5204)));
    assert_eq!(id.name.as_deref(), Some("8BitDo Retro 18 Numpad Keyboard"));
    assert_eq!(
        id.properties.get("VTIUM_ROLE").map(String::as_str),
        Some("numpad")
    );
}

#[test]
fn without_a_udev_daemon_an_event_node_is_classed_from_its_bitmaps() {
    let id = identity(&numpad(false));
    assert_eq!(id.classes, keyboard_classes());
    assert!(!id.tagged);
    assert_eq!(id.id_path, None);
    assert_eq!(id.serial_short, None);
    assert!(id.properties.is_empty());
    // What sysfs shows still identifies it.
    assert_eq!(id.id, Some((0x2dc8, 0x5204)));
    assert_eq!(id.name.as_deref(), Some("8BitDo Retro 18 Numpad Keyboard"));
}

/// The numpad plugged in where no udev daemon runs, as the kernel's add
/// event and sysfs describe it: the kernel's own properties alone, and no
/// udev setup. The monitor adds it at once, and its identity holds what
/// `class`, `id`, `name` and `bluetooth` match. `path`, `serial` and
/// `udev:` find nothing of udev's. The monitor and the identity read such
/// an event this way from before the monitor listened to the kernel, so
/// this test pins that behaviour for an event shaped like the kernel's.
/// The switch to the kernel's events is guarded by
/// `without_a_udev_daemon_the_monitor_listens_to_the_kernel`.
#[test]
fn an_event_shaped_like_the_kernels_add_matches_by_sysfs() {
    let kernel = map(&[
        ("ACTION", "add"),
        ("DEVPATH", "/devices/virtual/input/input24/event24"),
        ("SUBSYSTEM", "input"),
        ("DEVNAME", "/dev/input/event24"),
        ("MAJOR", "13"),
        ("MINOR", "88"),
        ("SEQNUM", "4242"),
    ]);
    let plugged = Uevent {
        properties: kernel.clone(),
        initialized: false,
        ..numpad(false)
    };
    let mut monitor = Monitor::new("seat0").with_udev_daemon(false);
    monitor.handle(Action::Add, &plugged, &mut answers());
    let id = match monitor.events().collect::<Vec<_>>().as_slice() {
        [
            DeviceEvent::Added(Device {
                kind: DeviceKind::Input,
                input: Some(input),
                ..
            }),
        ] => (**input).clone(),
        other => panic!("the numpad was not added: {other:?}"),
    };
    assert_eq!(id.classes, keyboard_classes());
    assert!(!id.tagged);
    assert_eq!(id.id, Some((0x2dc8, 0x5204)));
    assert_eq!(id.name.as_deref(), Some("8BitDo Retro 18 Numpad Keyboard"));
    assert_eq!(id.uniq.as_deref(), Some("0000000001"));
    assert_eq!(
        (&id.id_path, &id.vendor_id, &id.model_id, &id.serial_short),
        (&None, &None, &None, &None)
    );
    assert_eq!(id.properties, kernel);
}

#[test]
fn a_hwdb_correction_reaches_an_event_nodes_classes() {
    let mut dev = numpad(true);
    dev.properties
        .insert(String::from("ID_INPUT_KEYBOARD"), String::from("0"));
    assert_eq!(identity(&dev).classes, Classes::empty().with(Class::Key));
}

#[test]
fn a_card_carries_no_input_identity() {
    let mut monitor = Monitor::new("seat0");
    monitor.add(&card0(), &mut answers());
    assert!(matches!(
        monitor.events().next(),
        Some(DeviceEvent::Added(Device { input: None, .. }))
    ));
}

#[test]
fn an_event_nodes_properties_are_bounded_and_its_named_ones_kept() {
    let many = (0..UDEV_PROPERTIES_MAX + 10).map(|i| (format!("P{i:04}"), String::from("1")));
    let long = std::iter::once((String::from("LONG"), "x".repeat(UDEV_PROPERTY_MAX)));
    let named = |name: &str| match name {
        "ID_INPUT" | "ID_INPUT_KEYBOARD" => Some(String::from("1")),
        "ID_PATH" => Some(String::from("pci-0000:15:00.0-usb-0:3.2:1.0")),
        _ => None,
    };
    let kept = properties(named, long.chain(many));
    assert_eq!(kept.len(), UDEV_PROPERTIES_MAX);
    for name in ["ID_INPUT", "ID_INPUT_KEYBOARD", "ID_PATH", "P0000"] {
        assert!(kept.contains_key(name), "{name}");
    }
    assert!(!kept.contains_key("LONG"));
    assert!(!kept.contains_key(&format!("P{:04}", UDEV_PROPERTIES_MAX)));
}

#[test]
fn an_input_devices_sysfs_attributes_are_bounded() {
    let read = |name: &str| match name {
        "name" => Some("n".repeat(UDEV_PROPERTY_MAX)),
        "uniq" => Some("u".repeat(UDEV_PROPERTY_MAX + 1)),
        "id/vendor" => Some(String::from("2dc8")),
        _ => None,
    };
    let kept = attributes(read);
    assert_eq!(
        kept.keys().map(String::as_str).collect::<Vec<_>>(),
        ["id/vendor", "name"]
    );
    assert_eq!(kept.get("name").map(String::len), Some(UDEV_PROPERTY_MAX));
}

// ADR-1401 D3, determinism: libudev joins the multi-valued
// properties in a hash order; the start presents them sorted, so two orders
// of the same links give one value
#[test]
fn the_starts_links_and_tags_are_sorted_whatever_order_libudev_joins_them() {
    let all = |links: &str, tags: &str| {
        vec![
            ("DEVLINKS".to_owned(), links.to_owned()),
            ("TAGS".to_owned(), tags.to_owned()),
            ("CURRENT_TAGS".to_owned(), tags.to_owned()),
        ]
        .into_iter()
    };
    let one = properties(|_| None, all("/dev/b /dev/a", ":seat:power-switch:"));
    let two = properties(|_| None, all("/dev/a /dev/b", ":power-switch:seat:"));
    assert_eq!(one, two);
    assert_eq!(
        one.get("DEVLINKS").map(String::as_str),
        Some("/dev/a /dev/b")
    );
    assert_eq!(
        one.get("TAGS").map(String::as_str),
        Some(":power-switch:seat:")
    );
    assert_eq!(
        one.get("CURRENT_TAGS").map(String::as_str),
        Some(":power-switch:seat:")
    );
}

/// An NVIDIA card as udev announces it once set up: the card at minor 0,
/// its PCI path in `ID_PATH`.
fn nvidia_card0() -> Uevent {
    Uevent {
        syspath: String::from("/sys/devices/pci0000:00/0000:00:01.0/0000:01:00.0/drm/card0"),
        initialized: true,
        id_path: Some(String::from("pci-0000:01:00.0")),
        pci_boot_vga: Some(false),
        ..device("drm", "card0", Some("/dev/dri/card0"))
    }
}

fn nvidia_answers() -> Answers {
    let mut a = Answers::default();
    a.drivers
        .insert(PathBuf::from("/dev/dri/card0"), String::from("nvidia-drm"));
    a
}

fn nvidia_added() -> DeviceEvent {
    added(
        DeviceKind::Drm,
        "/dev/dri/card0",
        DeviceFlags::default(),
        Some("pci-0000:01:00.0"),
    )
}

// The scan at vtium's start lists a card whose driver is still loading:
// the kernel has made its node, and udev has not yet run its rules or
// written its `ID_PATH`. Reported then, it would carry no PCI path for its
// whole life, and no `connector:` rule could match its displays. The scan
// leaves it, and udev's `add` event reports it with its `ID_PATH`.
#[test]
fn a_card_the_scan_finds_before_udev_set_it_up_comes_with_its_add_event() {
    let mut monitor = Monitor::new("seat0").with_udev_daemon(true);
    let mut probe = nvidia_answers();
    let loading = Uevent {
        initialized: false,
        id_path: None,
        ..nvidia_card0()
    };
    monitor.add(&loading, &mut probe);
    assert_eq!(monitor.events().count(), 0, "the scan leaves it");
    assert!(probe.asked.is_empty(), "and opens nothing");
    monitor.handle(Action::Add, &nvidia_card0(), &mut probe);
    assert_eq!(monitor.events().collect::<Vec<_>>(), [nvidia_added()]);
}

// Without a udev daemon nothing sets a device up, and the kernel's own add
// event brings only a device plugged in later, so the scan reports every
// device it finds.
#[test]
fn without_a_udev_daemon_the_scan_reports_a_card_udev_never_set_up() {
    let mut monitor = Monitor::new("seat0").with_udev_daemon(false);
    let bare = Uevent {
        initialized: false,
        id_path: None,
        ..nvidia_card0()
    };
    monitor.add(&bare, &mut nvidia_answers());
    assert_eq!(
        monitor.events().collect::<Vec<_>>(),
        [added(
            DeviceKind::Drm,
            "/dev/dri/card0",
            DeviceFlags::default(),
            None
        )]
    );
}

// The boot framebuffer's driver, simpledrm, holds card0 at the scan. The
// GPU's driver then takes the node over. Should udev's remove of the old
// card never reach vtium, the add of the new one still replaces it: the
// old card is reported removed, and the new one added with its own PCI
// path.
#[test]
fn a_card_node_a_new_driver_takes_over_reports_the_new_card() {
    let mut monitor = Monitor::new("seat0").with_udev_daemon(true);
    let mut probe = nvidia_answers();
    let simpledrm = Uevent {
        syspath: String::from("/sys/devices/platform/simple-framebuffer.0/drm/card0"),
        initialized: true,
        id_path: Some(String::from("platform-simple-framebuffer.0")),
        platform_parent: true,
        ..device("drm", "card0", Some("/dev/dri/card0"))
    };
    monitor.add(&simpledrm, &mut probe);
    monitor.events().for_each(drop);
    monitor.handle(Action::Add, &nvidia_card0(), &mut probe);
    assert_eq!(
        monitor.events().collect::<Vec<_>>(),
        [
            DeviceEvent::Removed {
                kind: DeviceKind::Drm,
                node: PathBuf::from("/dev/dri/card0"),
            },
            nvidia_added(),
        ]
    );
    // The same card's add event, racing the scan, adds nothing.
    monitor.handle(Action::Add, &nvidia_card0(), &mut probe);
    assert_eq!(monitor.events().count(), 0);
}

/// card1 as udev reports it once udev's rules ran, on a machine where a
/// udev daemon runs.
fn card1_set_up() -> Uevent {
    Uevent {
        initialized: true,
        ..card1()
    }
}

// vtium/vtium#35: the kernel sends a card's add event before an open of
// the card can succeed: `drm_minor_register` calls `device_add`, which
// sends the event, and only then stores the minor where an open finds it.
// An open in between answers ENODEV. The monitor keeps such a card
// unreported. `drm_dev_register` then registers the card's connectors,
// and `drm_connector_register` sends a change event on the card with
// HOTPLUG=1 for each connector. At that event the card opens, and the
// monitor reports it, with the flags its driver gives it.
#[test]
fn a_card_the_kernel_is_still_adding_is_reported_at_its_next_change() {
    let mut monitor = Monitor::new("seat0").with_udev_daemon(true);
    let mut probe = answers();
    let node = PathBuf::from("/dev/dri/card1");
    probe.adding.insert(node.clone());
    let hotplug = Uevent {
        hotplug: true,
        ..card1_set_up()
    };
    monitor.handle(Action::Add, &card1_set_up(), &mut probe);
    assert_eq!(
        probe.asked,
        std::slice::from_ref(&node),
        "the monitor opens the card"
    );
    assert_eq!(
        monitor.events().count(),
        0,
        "the card is not reported while its open answers ENODEV"
    );
    monitor.handle(Action::Change, &card1_set_up(), &mut probe);
    assert_eq!(
        monitor.events().count(),
        0,
        "nor at a change it cannot open at"
    );
    probe.adding.remove(&node);
    monitor.handle(Action::Change, &hotplug, &mut probe);
    assert_eq!(
        monitor.events().collect::<Vec<_>>(),
        [added(
            DeviceKind::Drm,
            "/dev/dri/card1",
            DeviceFlags {
                aux: true,
                ..DeviceFlags::default()
            },
            Some("pci-0000:00:14.0-usb-0:2:1.0"),
        )],
        "reported once the card opens"
    );
    monitor.handle(Action::Change, &hotplug, &mut probe);
    monitor.handle(Action::Remove, &card1_set_up(), &mut probe);
    assert_eq!(
        monitor.events().collect::<Vec<_>>(),
        [
            DeviceEvent::Hotplug {
                kind: DeviceKind::Drm,
                node: node.clone(),
            },
            DeviceEvent::Removed {
                kind: DeviceKind::Drm,
                node,
            },
        ],
        "from then on the card is a card the monitor reported"
    );
}

// vtium/vtium#35: a card removed while the kernel is still adding it was
// never reported, so its removal reports nothing either.
#[test]
fn a_card_removed_while_the_kernel_is_still_adding_it_reports_nothing() {
    let mut monitor = Monitor::new("seat0").with_udev_daemon(true);
    let mut probe = answers();
    probe.adding.insert(PathBuf::from("/dev/dri/card1"));
    monitor.handle(Action::Add, &card1_set_up(), &mut probe);
    monitor.handle(Action::Remove, &card1_set_up(), &mut probe);
    assert_eq!(monitor.events().count(), 0);
}
