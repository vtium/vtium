//! A graphics card's path, as udev's `path_id` builtin names it, read from
//! sysfs alone, for a machine where no udev daemon runs.
//!
//! The head file's `card:` and `connector:` name a card by udev's
//! `ID_PATH`, such as `pci-0000:03:00.0` or `platform-kwvirtio.0`. udev's
//! `path_id` builtin makes that string by walking up the card's parents in
//! sysfs. Where udev runs, vtium takes the string udev recorded. Where it
//! does not, as in a small guest or an initramfs, [`of`] walks the same
//! parents and builds the same string, so a rule names the card either way.
//! vtium, `vtium check-config` and vtium-config all take a card's path
//! through [`card`], so the three agree.
//!
//! The walk starts at the card and goes up through its parents. A parent
//! is the nearest directory above that holds a `uevent` file, as sd-device
//! finds it, and stops at sysfs's `devices` directory. Each parent's bus
//! is the name its `subsystem` link points at. Going up, each parent adds
//! a part in front of the path:
//!
//! | Bus | Part |
//! |---|---|
//! | `pci` | `pci-` and the device's name, the PCI address `0000:03:00.0` |
//! | `platform`, `amba`, `acpi`, `xen` | the bus, `-` and the device's name |
//! | `usb` | `usb-0:` and the port, the device's name after its first `-` |
//! | `spi` | `cs-` and the number that ends the device's name |
//! | `virtio` | nothing |
//!
//! After a part, the walk passes over the parents above on the same bus, so
//! a GPU behind PCI bridges is `pci-0000:03:00.0` alone, and a card on a
//! USB hub names only its own port. A path that no `pci`, `platform`,
//! `amba`, `acpi` or `xen` parent anchors is no path, as udev gives none.
//! udev drops the USB revision it adds for root hubs from `ID_PATH`
//! (`usbv3-0:` becomes `usb-0:`), so the part here never carries one.
//!
//! This covers the buses a display card sits on. It leaves out the buses
//! that `path_id` handles for storage, input and the mainframe's channels,
//! none of which holds a graphics card: `scsi`, `scsi_tape`, `cciss`,
//! `nvme`, `bcma`, `serio`, `scm`, `ccw`, `ccwgroup`, `ap` and `iucv`. A
//! card under one of them gets no part for it here.
//!
//! References:
//! - systemd's `src/udev/udev-builtin-path_id.c`, `builtin_path_id`,
//!   `skip_subsystem` and `handle_usb`: the walk this follows.
//! - systemd's `src/libsystemd/sd-device/sd-device.c`,
//!   `device_new_from_child` and `device_set_sysname_and_sysnum`: what a
//!   parent is, and a device's number.
//! - ADR-1401 D4: `card:` and `connector:` match this path.

use std::path::{Path, PathBuf};

/// The card's path for `card:` and `connector:`: `id_path`, the
/// `ID_PATH` udev recorded for the card, where udev gave one, else the
/// path [`of`] reads from sysfs under `sys` for the card's sysfs directory
/// `card`. udev's answer always wins, so a machine with udev keeps the
/// string udev's rules made.
pub fn card(id_path: Option<String>, sys: &Path, card: &Path) -> Option<String> {
    id_path.or_else(|| of(sys, card))
}

/// The path udev's `path_id` builtin gives the device whose sysfs
/// directory is `device`, under the sysfs root `sys` (`/sys` on a running
/// machine), as the module's table builds it, or `None` where it gives
/// none. `device` may be a link, such as `/sys/class/drm/card0`.
pub fn of(sys: &Path, device: &Path) -> Option<String> {
    let top = sys.join("devices").canonicalize().ok()?;
    let mut at = device.canonicalize().ok()?;
    if !at.starts_with(&top) || at == top {
        return None;
    }
    // The parts from the device up, so the last is the path's first.
    let mut parts = Vec::new();
    let mut anchored = false;
    loop {
        if let (Some(bus), Some(name)) = (subsystem(&at), sysname(&at)) {
            match bus.as_str() {
                "pci" | "platform" | "amba" | "acpi" | "xen" => {
                    parts.push(format!("{bus}-{name}"));
                    at = skip(&top, at, &bus);
                    anchored = true;
                }
                "virtio" => at = skip(&top, at, &bus),
                "usb" => {
                    let port = name.split_once('-').map(|(_, port)| port.to_owned());
                    if let Some(port) = port.filter(|_| usb_device(&at)) {
                        parts.push(format!("usb-0:{port}"));
                        at = skip(&top, at, &bus);
                    }
                }
                "spi" => {
                    if let Some(number) = sysnum(&name) {
                        parts.push(format!("cs-{number}"));
                        at = skip(&top, at, &bus);
                    }
                }
                _ => {}
            }
        }
        match parent(&top, &at) {
            Some(up) => at = up,
            None => break,
        }
    }
    if !anchored {
        return None;
    }
    let mut path = String::new();
    for part in parts.iter().rev() {
        if !path.is_empty() {
            path.push('-');
        }
        path.push_str(part);
    }
    Some(path)
}

/// The nearest device above `at` and below `top`: the nearest directory
/// that holds a `uevent` file.
fn parent(top: &Path, at: &Path) -> Option<PathBuf> {
    let mut up = at.parent();
    while let Some(dir) = up.filter(|dir| dir.starts_with(top) && *dir != top) {
        if dir.join("uevent").exists() {
            return Some(dir.to_path_buf());
        }
        up = dir.parent();
    }
    None
}

/// The highest device of an unbroken run on `bus` from `at` upward, so the
/// walk's next step goes past the run.
fn skip(top: &Path, mut at: PathBuf, bus: &str) -> PathBuf {
    while let Some(up) = parent(top, &at) {
        if subsystem(&up).as_deref() != Some(bus) {
            break;
        }
        at = up;
    }
    at
}

/// The bus of the device at `at`: the last part of its `subsystem` link.
fn subsystem(at: &Path) -> Option<String> {
    let link = std::fs::read_link(at.join("subsystem")).ok()?;
    Some(link.file_name()?.to_str()?.to_owned())
}

/// The device's name as sd-device gives it: its directory's name, with
/// each `!` read as `/`.
fn sysname(at: &Path) -> Option<String> {
    Some(at.file_name()?.to_str()?.replace('!', "/"))
}

/// The digits that end `name`, as sd-device's device number, where some
/// other character comes before them.
fn sysnum(name: &str) -> Option<&str> {
    let text = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let number = name.get(text.len()..)?;
    (!text.is_empty() && !number.is_empty()).then_some(number)
}

/// Whether the USB device at `at` is a USB device or one of its
/// interfaces, by the `DEVTYPE` its `uevent` gives, and not a USB port or
/// an endpoint, which `path_id` passes by.
fn usb_device(at: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(at.join("uevent")) else {
        return false;
    };
    text.lines().any(|line| {
        matches!(
            line.strip_prefix("DEVTYPE="),
            Some("usb_device" | "usb_interface")
        )
    })
}

#[cfg(test)]
mod tests;
