//! The console handles a package upgrade before it starts a session.

use std::process::Command;

#[test]
fn activate_shipped_needs_no_config_tool() {
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_vtium"))
            .arg("activate-shipped")
            .args(args)
            .env("PATH", "")
            .output()
            .expect("run the console")
    };
    let help = run(&["--help"]);
    assert!(help.status.success());
    assert!(help.stdout.starts_with(b"Usage: vtium activate-shipped\n"));
    let extra = run(&["now"]);
    assert_eq!(extra.status.code(), Some(2));
    assert!(extra.stdout.is_empty());
    assert!(extra.stderr.starts_with(b"vtium: activate-shipped"));
    if !rustix::process::geteuid().is_root() {
        let denied = run(&[]);
        assert_eq!(denied.status.code(), Some(1));
        assert!(denied.stdout.is_empty());
        assert!(String::from_utf8_lossy(&denied.stderr).contains("sudo vtium activate-shipped"));
    }
}
