//! The PAM session against the machine's own libpam and its modules, with
//! PAM files of the test's own in a folder of its own, which libpam reads
//! through `pam_start_confdir` instead of `/etc/pam.d`. pam_exec runs a
//! shell line that writes down each call that reached the stack, with the
//! items PAM gave it, and pam_env puts variables into PAM's environment.
//! No test needs root, logind or a VT.

#![expect(clippy::panic, reason = "a test fails by panicking")]

use std::path::Path;

use super::*;
use crate::scratch::Scratch;

/// The PAM file's name in each test's folder.
const SERVICE: &str = "vtium-test";

/// A folder with the PAM file `stack`, whose lines may name `{dir}` for
/// the folder, and the shell line `record` that pam_exec runs, which adds
/// `PAM_TYPE PAM_SERVICE PAM_USER PAM_TTY` to the file `calls`.
fn stack(name: &str, stack: &str) -> Scratch {
    let dir = Scratch::new(name);
    let text = stack.replace("{dir}", &dir.display().to_string());
    write(&dir.join(SERVICE), &text);
    write(
        &dir.join("record"),
        "echo \"$PAM_TYPE $PAM_SERVICE $PAM_USER $PAM_TTY\" >> \"$(dirname \"$0\")/calls\"\n",
    );
    dir
}

fn write(path: &Path, text: &str) {
    if let Err(e) = std::fs::write(path, text) {
        panic!("{}: {e}", path.display());
    }
}

/// The calls the stack recorded, one a line, or none.
fn calls(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("calls"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

fn files(dir: &Path) -> Files {
    match CString::new(dir.as_os_str().as_bytes()) {
        Ok(c) => Files::Dir(c),
        Err(e) => panic!("{}: {e}", dir.display()),
    }
}

/// Opens a session of `vtium` on VT 7 with the PAM file in `dir`.
fn open_here(dir: &Path, env: &[(&str, &str)]) -> Result<Session, Error> {
    open_in(files(dir), SERVICE, "vtium", 7, env)
}

/// A stack that permits everything and records the account check and the
/// session's opening and closing.
const RECORDED: &str = "\
auth     required pam_permit.so
account  required pam_exec.so /bin/sh {dir}/record
account  required pam_permit.so
session  required pam_exec.so /bin/sh {dir}/record
session  required pam_permit.so
";

#[test]
fn a_session_opens_on_the_vt_s_tty_after_the_account_check_and_closes() {
    let dir = stack("pam-opens", RECORDED);
    let session = match open_here(&dir, &[]) {
        Ok(s) => s,
        Err(e) => panic!("{e}"),
    };
    assert_eq!(
        calls(&dir),
        [
            "account vtium-test vtium tty7",
            "open_session vtium-test vtium tty7"
        ]
    );
    assert_eq!(session.close(), Ok(()));
    assert_eq!(
        calls(&dir).last().map(String::as_str),
        Some("close_session vtium-test vtium tty7")
    );
}

#[test]
fn a_session_dropped_without_close_is_closed() {
    let dir = stack("pam-dropped", RECORDED);
    match open_here(&dir, &[]) {
        Ok(session) => drop(session),
        Err(e) => panic!("{e}"),
    }
    assert_eq!(
        calls(&dir).last().map(String::as_str),
        Some("close_session vtium-test vtium tty7")
    );
}

#[test]
fn the_session_s_environment_holds_what_the_caller_and_the_modules_put_there() {
    // pam_env sets its variables at pam_setcred in the auth stack and at
    // pam_open_session in the session stack, so a variable from each file
    // shows that both calls reached their stacks.
    let dir = stack(
        "pam-env",
        "\
auth     required pam_env.so readenv=0 user_readenv=0 conffile={dir}/credentials.conf
auth     required pam_permit.so
account  required pam_permit.so
session  required pam_env.so readenv=0 user_readenv=0 conffile={dir}/session.conf
session  required pam_permit.so
",
    );
    write(
        &dir.join("credentials.conf"),
        "FROM_CREDENTIALS DEFAULT=yes\n",
    );
    write(&dir.join("session.conf"), "XDG_SESSION_ID DEFAULT=c7\n");
    let session = match open_here(&dir, &[("XDG_SESSION_TYPE", "tty")]) {
        Ok(s) => s,
        Err(e) => panic!("{e}"),
    };
    let env: Vec<(String, String)> = session
        .env()
        .iter()
        .map(|(n, v)| {
            (
                n.to_string_lossy().into_owned(),
                v.to_string_lossy().into_owned(),
            )
        })
        .collect();
    for want in [
        ("XDG_SESSION_TYPE", "tty"),
        ("FROM_CREDENTIALS", "yes"),
        ("XDG_SESSION_ID", "c7"),
    ] {
        assert!(
            env.iter().any(|(n, v)| (n.as_str(), v.as_str()) == want),
            "{want:?} is missing from {env:?}"
        );
    }
    assert_eq!(session.id(), Some("c7"));
}

#[test]
fn a_refused_account_opens_no_session() {
    let dir = stack(
        "pam-account",
        "\
auth     required pam_permit.so
account  required pam_deny.so
session  required pam_exec.so /bin/sh {dir}/record
session  required pam_permit.so
",
    );
    match open_here(&dir, &[]) {
        Ok(_) => panic!("the session opened although the account was refused"),
        Err(e) => assert_eq!(e.step, Step::Account, "{e}"),
    }
    assert_eq!(calls(&dir), Vec::<String>::new());
}

#[test]
fn a_refused_session_is_an_error_of_its_step_and_never_closes() {
    let dir = stack(
        "pam-session",
        "\
auth     required pam_permit.so
account  required pam_permit.so
session  required pam_exec.so /bin/sh {dir}/record
session  required pam_deny.so
",
    );
    match open_here(&dir, &[]) {
        Ok(_) => panic!("the session opened although the stack refused it"),
        Err(e) => assert_eq!(e.step, Step::Open, "{e}"),
    }
    assert_eq!(calls(&dir), ["open_session vtium-test vtium tty7"]);
}

#[test]
fn a_name_with_a_nul_is_refused_before_pam_starts() {
    let dir = stack("pam-nul", RECORDED);
    match open_in(files(&dir), SERVICE, "vt\0ium", 7, &[]) {
        Ok(_) => panic!("a user name with a NUL opened a session"),
        Err(e) => assert_eq!(e.step, Step::Start, "{e}"),
    }
    match open_here(&dir, &[("A", "b\0c")]) {
        Ok(_) => panic!("a variable with a NUL opened a session"),
        Err(e) => assert_eq!(e.step, Step::Start, "{e}"),
    }
    assert_eq!(calls(&dir), Vec::<String>::new());
}
