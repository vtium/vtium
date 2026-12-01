//! A card's path on stand-in sysfs trees laid out as the kernel lays out
//! a machine's, each compared with the `ID_PATH` udev gives such a card.

#![expect(clippy::unwrap_used, reason = "a test fails by panicking")]

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use super::{card, of};

/// A stand-in sysfs under a directory of its own.
struct Sys {
    root: PathBuf,
}

impl Sys {
    fn new(name: &str) -> Sys {
        let root =
            std::env::temp_dir().join(format!("vtium-path-id-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        std::fs::create_dir_all(root.join("class/drm")).unwrap();
        Sys { root }
    }

    /// A device at `dir` under `devices`, with a `uevent` holding `uevent`
    /// and, where `bus` names one, a `subsystem` link to `bus/BUS`.
    fn device(&self, dir: &str, bus: Option<&str>, uevent: &str) {
        let at = self.root.join("devices").join(dir);
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join("uevent"), uevent).unwrap();
        if let Some(bus) = bus {
            let up = "../".repeat(dir.split('/').count().saturating_add(1));
            symlink(format!("{up}bus/{bus}"), at.join("subsystem")).unwrap();
        }
    }

    /// The card `card` on the device at `parent`, with its link in
    /// `class/drm`, as `/sys/class/drm/card0` is.
    fn card(&self, parent: &str, card: &str) -> PathBuf {
        let dir = format!("{parent}/drm/{card}");
        let at = self.root.join("devices").join(&dir);
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(at.join("uevent"), "MAJOR=226\nDEVTYPE=drm_minor\n").unwrap();
        let up = "../".repeat(dir.split('/').count().saturating_add(1));
        symlink(format!("{up}class/drm"), at.join("subsystem")).unwrap();
        let link = self.root.join("class/drm").join(card);
        symlink(format!("../../devices/{dir}"), &link).unwrap();
        link
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for Sys {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).ok();
    }
}

// A GPU behind a PCI bridge: udev names the GPU's own address, and passes
// the bridge and the root bus by.
#[test]
fn a_pci_card_is_named_by_its_own_address() {
    let sys = Sys::new("pci");
    sys.device("pci0000:00", None, "");
    sys.device("pci0000:00/0000:00:01.0", Some("pci"), "");
    sys.device("pci0000:00/0000:00:01.0/0000:03:00.0", Some("pci"), "");
    let card = sys.card("pci0000:00/0000:00:01.0/0000:03:00.0", "card1");
    assert_eq!(of(sys.path(), &card).as_deref(), Some("pci-0000:03:00.0"));
}

// The browser demo's guest: a virtio-gpu card on a virtio device on the
// platform bus. virtio adds no part, so udev names the platform device.
#[test]
fn a_virtio_card_on_the_platform_bus_is_named_by_its_platform_device() {
    let sys = Sys::new("virtio");
    sys.device("platform", None, "");
    sys.device("platform/kwvirtio.0", Some("platform"), "");
    sys.device("platform/kwvirtio.0/virtio0", Some("virtio"), "");
    let card = sys.card("platform/kwvirtio.0/virtio0", "card0");
    assert_eq!(
        of(sys.path(), &card).as_deref(),
        Some("platform-kwvirtio.0")
    );
}

// A USB display adapter on a hub: its interface names the port from the
// root hub, and the USB part follows the host controller's PCI address.
#[test]
fn a_usb_card_is_named_by_its_port_under_its_host_controller() {
    let sys = Sys::new("usb");
    let usb = "pci0000:00/0000:00:14.0/usb1/1-2/1-2.4/1-2.4:1.0";
    sys.device("pci0000:00", None, "");
    sys.device("pci0000:00/0000:00:14.0", Some("pci"), "");
    sys.device(
        "pci0000:00/0000:00:14.0/usb1",
        Some("usb"),
        "DEVTYPE=usb_device\n",
    );
    sys.device(
        "pci0000:00/0000:00:14.0/usb1/1-2",
        Some("usb"),
        "DEVTYPE=usb_device\n",
    );
    sys.device(
        "pci0000:00/0000:00:14.0/usb1/1-2/1-2.4",
        Some("usb"),
        "DEVTYPE=usb_device\n",
    );
    sys.device(usb, Some("usb"), "DEVTYPE=usb_interface\n");
    let card = sys.card(usb, "card2");
    assert_eq!(
        of(sys.path(), &card).as_deref(),
        Some("pci-0000:00:14.0-usb-0:2.4:1.0")
    );
}

// A card whose parents sit on no bus `path_id` anchors a path to gets no
// path, as udev gives it none.
#[test]
fn a_card_on_no_bus_that_anchors_a_path_has_none() {
    let sys = Sys::new("none");
    sys.device("virtual", None, "");
    sys.device("virtual/gpu0", Some("virtio"), "");
    let card = sys.card("virtual/gpu0", "card0");
    assert_eq!(of(sys.path(), &card), None);
    let outside = sys.path().join("class/drm");
    assert_eq!(
        of(sys.path(), &outside),
        None,
        "a directory outside devices"
    );
}

// udev's answer wins where udev gave one, even where sysfs reads another,
// and sysfs answers only where udev gave none.
#[test]
fn udevs_id_path_wins_over_the_path_read_from_sysfs() {
    let sys = Sys::new("udev");
    sys.device("platform", None, "");
    sys.device("platform/gpu", Some("platform"), "");
    let at = sys.card("platform/gpu", "card0");
    let udev = Some("pci-0000:00:02.0".to_owned());
    assert_eq!(
        card(udev, sys.path(), &at).as_deref(),
        Some("pci-0000:00:02.0")
    );
    assert_eq!(card(None, sys.path(), &at).as_deref(), Some("platform-gpu"));
}
