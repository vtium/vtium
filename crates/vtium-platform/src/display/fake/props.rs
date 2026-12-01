//! The properties the stand-in card gives each connector, CRTC and plane,
//! and the ids it gives their names.

use std::io;

use rustix::io::Errno;

use super::super::kms::{Object, Property};
use super::{CURSOR, FakeCard, err};

impl FakeCard {
    pub(crate) fn prop_id(&self, name: &str) -> u32 {
        let mut names = self.names.borrow_mut();
        let at = names.iter().position(|n| n == name).unwrap_or_else(|| {
            names.push(name.to_owned());
            names.len() - 1
        });
        10_000 + u32::try_from(at).unwrap_or(0)
    }

    /// The name of property `id`. A property one connector owns, as the
    /// kernel gives each connector a `max bpc` of its own, is kept as its
    /// name, a NUL and the connector's id.
    pub(super) fn prop_name(&self, id: u32) -> String {
        let at = usize::try_from(id - 10_000).unwrap_or(usize::MAX);
        let key = self.names.borrow().get(at).cloned().unwrap_or_default();
        key.split('\0').next().unwrap_or_default().to_owned()
    }

    /// The connector that owns property `id`, where one does.
    pub(super) fn prop_owner(&self, id: u32) -> Option<u32> {
        let at = usize::try_from(id.checked_sub(10_000)?).ok()?;
        let key = self.names.borrow().get(at).cloned()?;
        key.split_once('\0')?.1.parse().ok()
    }

    /// Every property of object `id`, its own and those
    /// [`State::extra_props`] gives it.
    pub(super) fn object_props(&self, id: u32, kind: Object) -> io::Result<Vec<Property>> {
        let mut props = self.own_props(id, kind)?;
        let extra = self.state.borrow().extra_props.get(&id).copied();
        for n in 0..extra.unwrap_or(0) {
            props.extend(self.props(&[(format!("EXTRA{n}").as_str(), 0)]));
        }
        Ok(props)
    }

    /// The properties object `id` has of its own.
    fn own_props(&self, id: u32, kind: Object) -> io::Result<Vec<Property>> {
        let s = self.state.borrow();
        if s.unreadable.contains(&id) {
            return Err(err(Errno::FAULT));
        }
        match kind {
            Object::Connector => {
                let dpms = *s.dpms.get(&id).ok_or_else(|| err(Errno::NOENT))?;
                let with = !s.no_dpms.contains(&id);
                let path = s.paths.get(&id).copied();
                let crtc = u64::from(s.bound.get(&id).copied().unwrap_or(0));
                let color = s.color.get(&id).copied();
                drop(s);
                let names: Vec<(&str, u64)> = std::iter::once(("CRTC_ID", crtc))
                    .chain(with.then_some(("DPMS", dpms)))
                    .chain(path.map(|b| ("PATH", u64::from(b))))
                    .chain(color.into_iter().flat_map(|c| {
                        [
                            ("Colorspace", c.colorspace),
                            ("HDR_OUTPUT_METADATA", c.hdr_metadata),
                        ]
                    }))
                    .collect();
                let mut props = self.props(&names);
                if let Some(c) = color {
                    props.push(Property {
                        id: self.prop_id(&format!("max bpc\0{id}")),
                        name: "max bpc".to_owned(),
                        value: c.max_bpc,
                    });
                }
                Ok(props)
            }
            Object::Crtc => {
                let active = u64::from(s.active.get(&id).copied().unwrap_or(false));
                drop(s);
                Ok(self.props(&[("MODE_ID", 0), ("ACTIVE", active)]))
            }
            Object::Plane => {
                let plane = s
                    .planes
                    .get(&id)
                    .cloned()
                    .ok_or_else(|| err(Errno::NOENT))?;
                let crtc = u64::from(s.plane_crtc.get(&id).copied().unwrap_or(0));
                drop(s);
                let mut names: Vec<(&str, u64)> = PLANE_PROPS
                    .iter()
                    .map(|&n| (n, if n == "CRTC_ID" { crtc } else { 0 }))
                    .collect();
                names.push(("type", plane.kind));
                if plane.damage {
                    names.push(("FB_DAMAGE_CLIPS", 0));
                }
                if plane.kind == CURSOR {
                    names.extend([("HOTSPOT_X", 0), ("HOTSPOT_Y", 0)]);
                }
                Ok(self.props(&names))
            }
        }
    }

    fn props(&self, names: &[(&str, u64)]) -> Vec<Property> {
        names
            .iter()
            .map(|&(name, value)| Property {
                id: self.prop_id(name),
                name: name.to_owned(),
                value,
            })
            .collect()
    }
}

const PLANE_PROPS: [&str; 10] = [
    "FB_ID", "CRTC_ID", "SRC_X", "SRC_Y", "SRC_W", "SRC_H", "CRTC_X", "CRTC_Y", "CRTC_W", "CRTC_H",
];
