//! The declarations of stores that the tests' repositories hold: vtium's own
//! stores as this checkout declares them, and those of an imaginary TUI
//! `app`, whose crates are `app` and `app-tab-x`.

#![allow(dead_code, reason = "each test binary uses a part of the helpers")]

use std::path::Path;

use vtium_unapproved::stores::Stores;

/// The declaration of vtium's own stores.
pub const TOOLS: &str = "tools/baseline-stores.conf";
const TOOLS_STORES: &str = include_str!("../../../baseline-stores.conf");

/// The declaration of app's stores.
pub const APP: &str = "crates/app/baseline-stores.conf";

/// app's screens, the walk of its keys, and a tab's snapshots.
pub const APP_STORES: &str = "\
book = docs/design-notes/app/

[screens]
source = screens
kind = screen
baselines = crates/app/tests/screens/*.txt
list = crates/app/tests/screens/unapproved.tsv
key = name
write = tests
package = app

[walk]
source = snapshots
kind = screen
baselines = crates/app/tests/scenarios/snapshots/*.txt
list = crates/app/tests/scenarios/snapshots/unapproved.tsv
key = name
write = tests
package = app

[tab-x]
source = snapshots
kind = screen
baselines = crates/app-tab-x/tests/snapshots/*.txt
list = crates/app-tab-x/tests/snapshots/unapproved.tsv
key = name
write = tests
package = app-tab-x
";

/// The screen baselines of app's acceptance test cases.
pub const APP_CASES: &str = "\
[acceptance]
source = screens
kind = screen
baselines = crates/app/tests/acceptance/baselines/**/*.txt
list = crates/app/tests/acceptance/baselines/unapproved.tsv
key = path
write = tests
package = app
";

/// The sections of vtium's own declaration that `names` names.
pub fn tools(names: &[&str]) -> Vec<u8> {
    let mut out = String::new();
    for name in names {
        let head = format!("[{name}]\n");
        let at = TOOLS_STORES.find(&head).expect("a declared store");
        let section = &TOOLS_STORES[at..];
        let end = section.find("\n\n").map_or(section.len(), |end| end + 1);
        out.push_str(&section[..end]);
    }
    out.into_bytes()
}

/// The stores of this checkout.
pub fn of_the_checkout() -> Stores {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Stores::in_tree(&root).expect("the checkout's stores")
}
