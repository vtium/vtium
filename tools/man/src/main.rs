//! `vtium-man write DIR` writes the console's man pages into DIR, and
//! `vtium-man check DIR` checks the pages there, as [`vtium_man::run`] says.

use std::process::ExitCode;

fn main() -> ExitCode {
    vtium_man::run("vtium-man", &vtium_man::pages())
}
