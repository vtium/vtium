//! Where each input device's events go (ADR-1401 D5): to the head a rule
//! sends it to, or to the head holding the focus. A device walks the rules
//! alone when it comes, by its identity, and keeps its place until it
//! goes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use vtium_platform::input::{DeviceId, Disposition};
use vtium_settings::{Class, Identity, Place};

use crate::head::vt::VtHeads;

/// One input device and where the rules placed it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Route {
    /// Its handle in the seat's input, once it has one.
    id: Option<DeviceId>,
    identity: Identity,
    keyboard: bool,
    /// Where its rule placed it.
    place: Place,
    /// The rescue key moved it to the focus for the rest of the boot
    /// (ADR-1401 D9).
    rescued: bool,
    /// The anti-lockout guard moved it to the focus while no keyboard
    /// reaches a lit head (D9).
    guarded: bool,
    /// The head of the app it keeps delivering to whatever the rules say:
    /// a head that a reload removed while it holds sessions, which keeps
    /// its inputs until its last session ends (ADR-1406 D6).
    held: Option<usize>,
}

impl Route {
    /// Where its events go: its rule's place, or the focus once rescued or
    /// guarded.
    fn place(&self) -> Place {
        if self.rescued || self.guarded {
            Place::Roaming
        } else {
            self.place
        }
    }

    /// The head of `heads` its events go to, with `focus` the head holding
    /// the focus: the head that holds it, else its place's.
    fn head(&self, heads: &VtHeads, focus: Option<usize>) -> Option<usize> {
        self.held.or_else(|| head_of(heads, self.place(), focus))
    }
}

/// The most devices the rescue key's move is kept for through an unplug,
/// for the rest of the boot; past it the oldest is forgotten.
pub const RESCUED_MAX: usize = 16;

/// Every input device the rules placed, by its node.
#[derive(Debug, Default)]
pub(crate) struct Routes {
    devices: BTreeMap<PathBuf, Route>,
    /// The identities the rescue key moved, kept for the boot, at most
    /// [`RESCUED_MAX`]: such a device plugged in again follows the focus.
    rescued: Vec<Identity>,
}

impl Routes {
    /// Places the device at `node` for the VT of `heads` by the first rule
    /// that places `identity` there (ADR-1401 D3), or at the focus where
    /// the rescue key moved it earlier in the boot, and returns whether
    /// vtium opens it.
    pub(crate) fn add(
        &mut self,
        rules: &vtium_settings::Config,
        heads: &VtHeads,
        node: &Path,
        identity: &Identity,
    ) -> Disposition {
        let route = Route {
            id: None,
            identity: identity.clone(),
            keyboard: identity.classes.has(Class::Keyboard),
            place: heads.walk(rules, identity).place,
            rescued: self.rescued.contains(identity),
            guarded: false,
            held: None,
        };
        let opened = disposition(rules, route.place(), identity);
        self.devices.insert(node.to_owned(), route);
        opened
    }

    /// The identities of the devices the rescue key has not moved, which
    /// the guards place, in the order [`Routes::guard`] takes them.
    pub(crate) fn unrescued(&self) -> impl Iterator<Item = &Identity> {
        self.devices
            .values()
            .filter(|r| !r.rescued)
            .map(|r| &r.identity)
    }

    /// Whether a keyboard-class device is present.
    pub(crate) fn any_keyboard(&self) -> bool {
        self.devices.values().any(|r| r.keyboard)
    }

    /// The identities of the devices the rescue key moved, which roam
    /// and count toward the anti-lockout guard (D9).
    pub(crate) fn rescued(&self) -> impl Iterator<Item = &Identity> {
        self.devices
            .values()
            .filter(|r| r.rescued)
            .map(|r| &r.identity)
    }

    /// Each device [`Routes::unrescued`] gave goes to the focus where
    /// `guarded` says the anti-lockout guard moved it, and back to its rule
    /// where not. Returns each device whose disposition changed, with the
    /// new one.
    pub(crate) fn guard(
        &mut self,
        rules: &vtium_settings::Config,
        guarded: impl IntoIterator<Item = bool>,
    ) -> Vec<(DeviceId, Disposition)> {
        let mut changed = Vec::new();
        let unrescued = self.devices.values_mut().filter(|r| !r.rescued);
        for (route, guarded) in unrescued.zip(guarded) {
            if route.guarded == guarded {
                continue;
            }
            route.guarded = guarded;
            let place = route.place();
            let now = disposition(rules, place, &route.identity);
            if let Some(id) = route.id {
                changed.push((id, now));
            }
        }
        changed
    }

    /// The seat's input took the device at `node` as `id`.
    pub(crate) fn opened(&mut self, node: &Path, id: DeviceId) {
        if let Some(route) = self.devices.get_mut(node) {
            route.id = Some(id);
        }
    }

    /// The rescue key pressed on the device at `node` (ADR-1401 D9): it
    /// follows the focus for the rest of the boot where `rules` let the
    /// rescue take it from its place. Returns its handle once moved.
    pub(crate) fn rescue(
        &mut self,
        rules: &vtium_settings::Config,
        node: &Path,
    ) -> Option<Option<DeviceId>> {
        let route = self.devices.get_mut(node).filter(|r| !r.rescued)?;
        let placed = vtium_settings::Placed {
            place: route.place,
            by: vtium_settings::By::NoMatch,
        };
        route.rescued = rules.rescue(&placed);
        if !route.rescued {
            return None;
        }
        if !self.rescued.contains(&route.identity) {
            if self.rescued.len() >= RESCUED_MAX {
                self.rescued.remove(0);
            }
            self.rescued.push(route.identity.clone());
        }
        Some(route.id)
    }

    pub(crate) fn remove(&mut self, node: &Path) {
        self.devices.remove(node);
    }

    /// Places every device again by `rules` for the VT of `heads`, as when
    /// it came, after a reload changed the rules or the heads, which ran
    /// as `was`. A device tied to a head of `was`, by its rule or by a head
    /// that held it, that `held` gives a head of the app keeps delivering
    /// to that head whatever the rules say, and keeps how it is opened.
    /// The rescue key's moves stand, and the guards run again. Returns the
    /// node of each other device, its handle where it has one, and how
    /// vtium opens it now.
    ///
    /// References:
    /// - ADR-1406 D3: a head rebuilt places its inputs again by the rules.
    /// - ADR-1406 D6: a head kept for its sessions keeps its inputs.
    pub(crate) fn rewalk(
        &mut self,
        rules: &vtium_settings::Config,
        was: &VtHeads,
        heads: &VtHeads,
        held: impl Fn(Option<usize>) -> Option<usize>,
    ) -> Vec<(PathBuf, Option<DeviceId>, Disposition)> {
        let mut out = Vec::new();
        for (node, route) in &mut self.devices {
            route.held = held(route.held.or_else(|| was.head(route.place())));
            route.place = heads.walk(rules, &route.identity).place;
            route.guarded = false;
            if route.held.is_none() {
                let now = disposition(rules, route.place(), &route.identity);
                out.push((node.clone(), route.id, now));
            }
        }
        out
    }

    /// The node of the device the seat's input calls `id`.
    pub(crate) fn node(&self, id: DeviceId) -> Option<&Path> {
        self.devices
            .iter()
            .find(|(_, r)| r.id == Some(id))
            .map(|(node, _)| node.as_path())
    }

    /// The head of `heads` the events of the device at `node` go to, with
    /// `focus` the head holding the focus: its rule's head, else the
    /// focus's. A device no rule placed, as one a test types on, follows
    /// the focus; an ignored one reaches none, and so does one that stays
    /// with a head on another VT.
    pub(crate) fn head(
        &self,
        heads: &VtHeads,
        node: Option<&Path>,
        focus: Option<usize>,
    ) -> Option<usize> {
        match node.and_then(|n| self.devices.get(n)) {
            Some(route) => route.head(heads, focus),
            None => head_of(heads, Place::Roaming, focus),
        }
    }

    /// Whether the VT keys of the keyboard at `node` switch the VT
    /// (ADR-1401 D3, "Who switches VTs"). Under open every keyboard's do,
    /// on every VT, whether or not a head runs there. Under closed only a
    /// keyboard a path places does: one a rule sends to a head, on this VT
    /// or another, or to `roaming`. Under either policy a keyboard a rule
    /// sends to an isolated head does not (D5). A device no rule placed,
    /// as one a test types on, roams.
    pub(crate) fn vt_keys(&self, rules: &vtium_settings::Config, node: Option<&Path>) -> bool {
        let route = node.and_then(|n| self.devices.get(n));
        // a device a kept head holds switches VTs as it did
        if route.is_some_and(|r| r.held.is_some()) {
            return true;
        }
        match route.map_or(Place::Roaming, Route::place) {
            Place::Head(i) | Place::Elsewhere(i) => !rules.isolated(i),
            Place::DefaultHead | Place::Roaming => true,
            Place::Ignore => rules.policy == vtium_settings::Policy::Open,
            Place::Off | Place::Notice | Place::Unused(_) => false,
        }
    }

    /// The head of the file's heads, by its index in
    /// [`vtium_settings::Config::heads`], that the device at `node` stays
    /// with on another VT (ADR-1401 D3, step 4): `None` for a device placed
    /// on this VT, and for one the rescue key or the anti-lockout guard
    /// moved to the active head.
    pub(crate) fn elsewhere(&self, node: Option<&Path>) -> Option<usize> {
        match node
            .and_then(|n| self.devices.get(n))
            .filter(|r| r.held.is_none())
            .map(Route::place)
        {
            Some(Place::Elsewhere(i)) => Some(i),
            _ => None,
        }
    }

    /// Whether a keyboard that stays with the head at `head` of the
    /// file's heads, on another VT, is present.
    pub(crate) fn keyboard_elsewhere(&self, head: usize) -> bool {
        self.devices
            .values()
            .any(|r| r.keyboard && r.held.is_none() && r.place() == Place::Elsewhere(head))
    }

    /// Whether a device at `node` was placed and has not gone.
    pub(crate) fn knows(&self, node: &Path) -> bool {
        self.devices.contains_key(node)
    }

    /// Whether the device at `node` roams, typing into the active head: one
    /// no rule placed, as one a test types on, does.
    pub(crate) fn roams(&self, node: Option<&Path>) -> bool {
        node.and_then(|n| self.devices.get(n))
            .is_none_or(|r| r.held.is_none() && r.place() == Place::Roaming)
    }

    /// The handles of the devices whose events go to head `h` of `heads`.
    pub(crate) fn devices_of(
        &self,
        heads: &VtHeads,
        h: usize,
        focus: Option<usize>,
    ) -> Vec<DeviceId> {
        self.devices
            .values()
            .filter(|r| r.head(heads, focus) == Some(h))
            .filter_map(|r| r.id)
            .collect()
    }

    /// Whether the events of a keyboard `open` holds open go to head `h` of
    /// `heads`.
    pub(crate) fn keyboard_reaches(
        &self,
        heads: &VtHeads,
        h: usize,
        focus: Option<usize>,
        open: impl Fn(Option<DeviceId>) -> bool,
    ) -> bool {
        self.devices
            .values()
            .any(|r| r.keyboard && r.head(heads, focus) == Some(h) && open(r.id))
    }
}

/// Whether vtium opens a device placed at `place`.
fn disposition(rules: &vtium_settings::Config, place: Place, identity: &Identity) -> Disposition {
    let placed = vtium_settings::Placed {
        place,
        by: vtium_settings::By::NoMatch,
    };
    match rules.disposition(&placed, identity) {
        // A keyboard watched for Enter sends every key, and
        // [`Routes::elsewhere`] keeps it from reaching any session.
        vtium_settings::Disposition::Deliver | vtium_settings::Disposition::EnterAndRescue => {
            Disposition::Deliver
        }
        vtium_settings::Disposition::RescueOnly => Disposition::Rescue,
        vtium_settings::Disposition::Closed => Disposition::Closed,
    }
}

/// The head of `heads` a device placed at `place` delivers to: a roaming
/// one to `focus`, and any other to the head its place names. A device
/// that stays with a head on another VT delivers to no head on this one
/// (ADR-1401 D3, step 4).
fn head_of(heads: &VtHeads, place: Place, focus: Option<usize>) -> Option<usize> {
    match place {
        Place::Roaming => focus,
        place => heads.head(place),
    }
}

/// The rules in force: `rules`, with vtium.conf's `mouse` off, its
/// shorthand (ADR-1401 D3), sending the shipped rules' pointer rules to
/// `ignore`, so a pointer is never opened, one with udev's key class on its
/// node too. The shipped rules are the compiled-in configuration's own and
/// their tail, which a partly broken open file's inputs walk after its
/// surviving rules (D7).
pub(crate) fn in_force(
    mut rules: vtium_settings::Config,
    config: &crate::config::Config,
) -> vtium_settings::Config {
    if config.switch(&crate::config::keys::MOUSE) {
        return rules;
    }
    let shipped = vtium_settings::Config::builtin();
    if rules == shipped {
        ignore_pointers(&mut rules.rules);
    } else {
        let mut tail = shipped.rules;
        ignore_pointers(&mut tail);
        rules.tail = Some(tail);
    }
    rules
}

/// Sends each rule of `rules` that takes a pointer class alone to `ignore`.
fn ignore_pointers(rules: &mut [vtium_settings::Rule]) {
    use vtium_settings::{Match, Target, Token};
    for rule in rules {
        if matches!(&rule.matcher, Match::All(tokens)
            if matches!(tokens.as_slice(), [Token::Class(c)] if c.is_pointer()))
        {
            rule.target = Target::Ignore;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keyboard(path: &str) -> Identity {
        Identity {
            path: Some(path.to_owned()),
            ..Identity::input().with_class(Class::Keyboard)
        }
    }

    // ADR-1401 D5: a claimed device delivers to its head whatever the
    // focus; one following the focus moves with it; an ignored one is
    // opened for the VT keys alone and delivers to no head.
    #[test]
    fn a_device_delivers_to_its_rules_head_or_the_focus() {
        let rules = vtium_settings::parse(
            "version = 1\n[display-group a]\n[display-group b]\n[rules]\ninput path:p-a -> a\ninput path:p-x -> ignore\ninput class:keyboard -> roaming\n",
        )
        .map(|p| p.config)
        .unwrap_or_default();
        let heads = VtHeads::new(&rules, None);
        let mut routes = Routes::default();
        let open = |routes: &mut Routes, node: &str, path: &str| {
            routes.add(&rules, &heads, Path::new(node), &keyboard(path))
        };
        assert_eq!(open(&mut routes, "/a", "p-a"), Disposition::Deliver);
        assert_eq!(open(&mut routes, "/f", "p-f"), Disposition::Deliver);
        assert_eq!(open(&mut routes, "/x", "p-x"), Disposition::Rescue);
        for focus in [Some(0), Some(1), None] {
            assert_eq!(routes.head(&heads, Some(Path::new("/a")), focus), Some(0));
            assert_eq!(routes.head(&heads, Some(Path::new("/f")), focus), focus);
            assert_eq!(routes.head(&heads, Some(Path::new("/x")), focus), None);
            assert_eq!(routes.head(&heads, None, focus), focus, "no device named");
        }
        assert!(routes.keyboard_reaches(&heads, 1, Some(1), |_| true));
        assert_eq!(
            routes.rescue(&rules, Path::new("/f")),
            None,
            "a keyboard following the focus stays"
        );
        assert_eq!(routes.rescued().count(), 0);
        assert!(!routes.keyboard_reaches(&heads, 1, Some(0), |_| true));
        assert!(
            !routes.keyboard_reaches(&heads, 1, Some(1), |_| false),
            "none open"
        );
    }

    // ADR-1401 D9: the anti-lockout guard opens an ignored keyboard to
    // deliver while it holds it on the focus, and lets it go back to the
    // rescue key's watch; one the rescue key moved stays on the focus.
    #[test]
    #[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
    fn the_guard_opens_an_ignored_keyboard_while_it_holds_it_on_the_focus() {
        let rules = vtium_settings::parse(
            "version = 1\n[display-group a]\n[rules]\ninput path:p-x -> ignore\ninput path:p-a -> a\n",
        )
        .map(|p| p.config)
        .unwrap_or_default();
        let heads = VtHeads::new(&rules, None);
        use vtium_platform::input::{Direct, Input, InputConfig, Keymap};
        // the seat's input, asleep, hands out the handles
        let Some(keymap) = Keymap::fallback() else {
            return;
        };
        let mut input = Input::new(Direct, keymap, InputConfig::default());
        let mut id = |node: &str| input.add_with(Path::new(node), Disposition::Closed);
        let (a, x) = (id("/a").unwrap(), id("/x").unwrap());
        let mut routes = Routes::default();
        routes.add(&rules, &heads, Path::new("/a"), &keyboard("p-a"));
        routes.add(&rules, &heads, Path::new("/x"), &keyboard("p-x"));
        routes.opened(Path::new("/a"), a);
        routes.opened(Path::new("/x"), x);
        let held = routes.guard(&rules, [true, true]);
        assert_eq!(held, [(a, Disposition::Deliver), (x, Disposition::Deliver)]);
        assert_eq!(routes.head(&heads, Some(Path::new("/x")), Some(0)), Some(0));
        let back = routes.guard(&rules, [false, false]);
        assert_eq!(back, [(a, Disposition::Deliver), (x, Disposition::Rescue)]);
        assert_eq!(routes.head(&heads, Some(Path::new("/x")), Some(0)), None);
        assert_eq!(routes.rescue(&rules, Path::new("/x")), Some(Some(x)));
        assert_eq!(routes.rescued().count(), 1);
        assert_eq!(routes.unrescued().count(), 1);
        assert_eq!(routes.guard(&rules, [false]), []);
        assert_eq!(
            routes.head(&heads, Some(Path::new("/x")), None),
            None,
            "the focus's, none"
        );
        assert_eq!(routes.head(&heads, Some(Path::new("/x")), Some(0)), Some(0));
    }

    // ADR-1401 D9: the rescue holds for the boot through an unplug, for the
    // newest RESCUED_MAX devices.
    #[test]
    fn the_rescue_holds_through_an_unplug_for_the_newest_few() {
        let rules = vtium_settings::parse("version = 1\n[rules]\ninput * -> ignore\n")
            .map(|p| p.config)
            .unwrap_or_default();
        let heads = VtHeads::new(&rules, None);
        let mut routes = Routes::default();
        for n in 0..=RESCUED_MAX {
            let node = format!("/k{n}");
            routes.add(
                &rules,
                &heads,
                Path::new(&node),
                &keyboard(&format!("p-{n}")),
            );
            assert_eq!(routes.rescue(&rules, Path::new(&node)), Some(None));
            routes.remove(Path::new(&node));
        }
        let back = |routes: &mut Routes, n: usize| {
            routes.add(
                &rules,
                &heads,
                Path::new("/again"),
                &keyboard(&format!("p-{n}")),
            )
        };
        assert_eq!(back(&mut routes, RESCUED_MAX), Disposition::Deliver);
        assert_eq!(
            routes.head(&heads, Some(Path::new("/again")), Some(0)),
            Some(0)
        );
        assert_eq!(
            back(&mut routes, 0),
            Disposition::Rescue,
            "the oldest forgotten"
        );
        assert_eq!(
            routes.head(&heads, Some(Path::new("/again")), Some(0)),
            None
        );
    }
}
