//! A worker's panic hook, in a child forked from this test: a panic inside
//! a call that `decode::in_decoder` marks is answered on the worker's
//! channel with a `CORRUPT` outcome marked as a decoder's panic, and the
//! child exits with `serve::EXIT_PANICKED`, which tells the helper to end
//! once its reply is out; a panic outside one sends nothing, and the child
//! ends as a panic ends it, which the helper counts as a crash.
//!
//! It has its own `main`, so the test has one thread when it forks.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]

use std::os::fd::{AsRawFd, OwnedFd};
use std::process::ExitCode;

use rustix::net::{AddressFamily, SocketFlags, SocketType};
use rustix::process::WaitOptions;
use vtium_image::decode::wire::Status;
use vtium_image_helper::channel::{self, Received};
use vtium_image_helper::decode::in_decoder;
use vtium_image_helper::fork::{self, Forked};
use vtium_image_helper::serve::{EXIT_PANICKED, contain_decoder_panics};

/// What the child did: the outcome it sent, if any, and its exit status.
fn run_child(in_a_decoder: bool) -> (Option<channel::Outcome>, Option<i32>) {
    let (ours, theirs): (OwnedFd, OwnedFd) = rustix::net::socketpair(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    )
    .unwrap();
    match fork::fork(&[ours.as_raw_fd()]).unwrap() {
        Forked::Child => {
            // the child closed its copy of the parent's end, so the
            // `OwnedFd` must not close it again as the panic unwinds
            std::mem::forget(ours);
            if !contain_decoder_panics(&theirs) {
                std::process::exit(90);
            }
            if in_a_decoder {
                in_decoder(|| panic!("planted in a decoder"));
            }
            panic!("planted in vtium's own code");
        }
        Forked::Parent(pid) => {
            drop(theirs);
            let outcome = match channel::receive(&ours, channel::OUTCOME_MAX) {
                Ok(packet) => Some(channel::decode_outcome(&packet.bytes).unwrap()),
                Err(Received::Closed) => None,
                Err(Received::Broken(why)) => panic!("{why}"),
            };
            let status = rustix::process::waitpid(Some(pid), WaitOptions::empty())
                .unwrap()
                .unwrap()
                .1;
            (outcome, status.exit_status())
        }
    }
}

fn main() -> ExitCode {
    // `--list --format terse` lists this binary as one test named main,
    // the way libtest lists a test, so that cargo-nextest finds the binary
    // and runs it whole; no test is ignored
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--list") {
        if !args.iter().any(|a| a == "--ignored") {
            println!("main: test");
        }
        return ExitCode::SUCCESS;
    }
    if !fork::one_thread() {
        // qemu-user runs a thread of its own in every process
        // (tools/arm/README.md), so the test cannot fork there
        if let Some(why) = vtium_testscript::qemu_without_seccomp() {
            println!(
                "test a_panic_in_a_decoder_is_answered_corrupt_and_any_other_stays_a_crash ... skipped: {why}"
            );
            return ExitCode::SUCCESS;
        }
        eprintln!("the test must start with one thread");
        return ExitCode::FAILURE;
    }
    let (outcome, status) = run_child(true);
    let outcome = outcome.expect("a panic in a decoder sends an outcome");
    assert_eq!(outcome.status, Status::Corrupt);
    assert!(outcome.panicked, "the outcome says a decoder panicked");
    assert!(
        outcome.reason.contains("planted in a decoder") && outcome.reason.contains("panics.rs"),
        "{}",
        outcome.reason
    );
    assert_eq!(status, Some(EXIT_PANICKED));
    let (outcome, status) = run_child(false);
    assert_eq!(outcome, None, "a panic in vtium's code sends nothing");
    assert_eq!(
        status,
        Some(101),
        "the child ends as an unwound panic ends a test binary"
    );
    println!("test a_panic_in_a_decoder_is_answered_corrupt_and_any_other_stays_a_crash ... ok");
    ExitCode::SUCCESS
}
