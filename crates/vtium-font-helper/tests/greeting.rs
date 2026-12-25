//! The first bytes of the actual helper, including a restart and a failed
//! setup. The client reads the greeting before sending even a request marker.
//!
//! References:
//! - ADR-1210 D2: the fixed greeting and the four outcomes at start.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use vtium_font_helper::serve::{DESCRIPTION_REVISION, PROTOCOL, reading_request};

fn helper() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_vtium-font-helper"));
    cmd.env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    cmd
}

// Independent of the helper's frame writer. Even a new protocol must
// keep this kind, length, field order and byte order.
fn greeting() -> Vec<u8> {
    let release = env!("CARGO_PKG_VERSION").as_bytes();
    assert!((1..=64).contains(&release.len()) && release.iter().all(u8::is_ascii_graphic));
    let mut bytes = vec![23, 0, 0, 0];
    bytes.extend(u32::try_from(8 + release.len()).unwrap().to_le_bytes());
    bytes.extend(PROTOCOL.to_le_bytes());
    bytes.extend(DESCRIPTION_REVISION.to_le_bytes());
    bytes.extend(release);
    bytes
}

#[test]
fn the_greeting_precedes_input_and_survives_a_restart_exactly_once() {
    if let Some(why) = vtium_testscript::qemu_without_seccomp() {
        eprintln!("skipped: {why}");
        return;
    }
    // A descriptor without close-on-exec makes the helper start itself
    // again. No bytes from that first process may reach the client.
    let held = rustix::io::dup(std::fs::File::open("/dev/null").unwrap()).unwrap();
    let mut child = helper()
        .args(["--protocol", &PROTOCOL.to_string(), "--sandbox", "off"])
        .spawn()
        .unwrap();
    drop(held);
    let expected = greeting();
    let mut bytes = vec![0; expected.len()];
    let output = child.stdout.as_mut().unwrap();
    // Check the length before waiting for bytes a shorter frame lacks.
    output.read_exact(&mut bytes[..8]).unwrap();
    assert_eq!(&bytes[..8], &expected[..8]);
    output.read_exact(&mut bytes[8..]).unwrap();
    assert_eq!(bytes, expected);
    // Two reading requests enable progress reports but have no answer
    // of their own. Only the first triggers the original sandbox report.
    let mut input = child.stdin.take().unwrap();
    input.write_all(&reading_request().repeat(2)).unwrap();
    drop(input);
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, [14, 0, 0, 0, 4, 0, 0, 0, 0, 1, 1, 0]);
}

#[test]
fn another_number_gets_only_the_helpers_greeting() {
    if let Some(why) = vtium_testscript::qemu_without_seccomp() {
        eprintln!("skipped: {why}");
        return;
    }
    let other = if PROTOCOL == 1 { "2" } else { "1" };
    let mut child = helper()
        .args(["--protocol", other, "--sandbox", "off"])
        .spawn()
        .unwrap();
    // Even an eager client cannot make it handle a request.
    let _ = child.stdin.take().unwrap().write_all(&reading_request());
    let result = child.wait_with_output().unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, greeting());
}

#[test]
fn only_a_first_option_with_a_decimal_number_can_ask_for_a_greeting() {
    for args in [
        &["--protocol"][..],
        &["--protocol", ""],
        &["--protocol", "0"],
        &["--protocol", "-1"],
        &["--protocol", "+1"],
        &["--protocol", "4294967296"],
        &["--protocol", "1", "--protocol", "1"],
        &["--sandbox", "off", "--protocol", "1"],
    ] {
        let result = helper().args(args).output().unwrap();
        assert_eq!(result.status.code(), Some(2), "{args:?}");
        check_failure(&result.stdout);
    }
    assert!(vtium_font_helper::serve::parse(&["--protocol".into(), "4294967295".into()]).is_ok());

    // The same permanent failure frame has to work with an old helper.
    let result = helper()
        .arg(format!("--{}", "x".repeat(5000)))
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert_eq!(&result.stdout[..8], &[3, 0, 0, 0, 0, 16, 0, 0]);
    assert_eq!(result.stdout.len(), 8 + 4096);
    assert!(std::str::from_utf8(&result.stdout[8..]).is_ok());
}

#[cfg(all(
    target_endian = "little",
    any(
        target_arch = "x86_64",
        target_arch = "aarch64",
        target_arch = "riscv64",
        target_arch = "arm"
    )
))]
#[test]
fn a_failure_at_the_last_setup_step_precedes_any_greeting() {
    use vtium_font_helper::seccomp;
    if let Some(why) = vtium_testscript::qemu_without_seccomp() {
        eprintln!("skipped: {why}");
        return;
    }
    // Refuse the helper's address-space limit in a child of this thread.
    // Even with the optional sandbox off, the limits are mandatory.
    let result = std::thread::spawn(|| {
        let deny = seccomp::compile(&[seccomp::Rule::OneOf(
            libc::SYS_prlimit64,
            1,
            vec![libc::RLIMIT_AS],
        )])
        .unwrap();
        seccomp::install(&deny).unwrap();
        helper()
            .args(["--protocol", &PROTOCOL.to_string(), "--sandbox", "off"])
            .output()
            .unwrap()
    })
    .join()
    .unwrap();
    assert_eq!(result.status.code(), Some(1));
    check_failure(&result.stdout);
}

fn check_failure(frame: &[u8]) {
    assert_eq!(&frame[..4], &[3, 0, 0, 0]);
    let length = u32::from_le_bytes(frame[4..8].try_into().unwrap());
    assert!((1..=4096).contains(&length));
    assert_eq!(frame.len(), 8 + length as usize);
    assert!(std::str::from_utf8(&frame[8..]).is_ok());
}
