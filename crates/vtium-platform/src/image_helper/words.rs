//! What the console says about the image helper as it starts it and talks
//! to it: the errors of its start, its socket and its replies, which the
//! console logs.
//!
//! A function for a log line takes the log call last, as `out`, and hands
//! it the text: `words::name(.., crate::log_to::warn("vt"))` logs a line
//! under the target `vt`. The logger formats the text once, as a
//! `log::warn!` at the call site would, and no `String` is made for it.
//!
//! References:
//! - ADR-1514 D1, D2: each text lives beside the code that shows it, as a
//!   constant, or a function whose arguments are named inside its text,
//!   with a comment that says what it is for and where it shows.
//! - ADR-1514 D6: what moving the console's words may cost its binary.

use std::fmt;

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn pty_owner_cannot_read_why(why: impl fmt::Display) -> String {
    format!("the pty's owner cannot be read: {why}")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn no_account_uid_uid(uid: impl fmt::Display) -> String {
    format!("no account has uid {uid}")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const NEITHER_VTIUM_IMAGE_NOR_NOBODY_EXISTS: &str = "neither vtium-image nor nobody exists";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const VTIUM_ROOT_BUT_HOLDS_GROUP_0: &str =
    "vtium is running as a non-root user with group ID 0";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn vtium_runs_uid_cannot_start_helper(uid: impl fmt::Display) -> String {
    format!("vtium runs as uid {uid} and cannot start a helper as the session's user")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
#[cfg(feature = "split")]
pub const NO_IMAGE_HELPER_SOCKET_PASSED_PROCESS: &str =
    "no image helper's socket was passed to this process";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn image_helper_path_name_absolute_so(name: impl fmt::Display) -> String {
    format!("the image helper's path {name} is not absolute, so vtium does not start it")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn cannot_open_image_helper_name_e(name: impl fmt::Display, e: impl fmt::Display) -> String {
    format!("cannot open the image helper {name}: {e}")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn cannot_move_image_helper_name_descriptor(
    name: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!("cannot move the image helper {name}'s descriptor above descriptor 3: {e}")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn cannot_read_image_helper_name_owner(
    name: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!("cannot read the image helper {name}'s owner and mode: {e}")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn image_helper_name_why_so_vtium(name: impl fmt::Display, why: impl fmt::Display) -> String {
    format!("the image helper {name} {why}, so vtium does not start it")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REGULAR_FILE: &str = "is not a regular file";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn setuid_setgid_mode_o(n: impl fmt::Octal) -> String {
    format!("is setuid or setgid (mode {n:o})")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn owned_uid_owner_which_neither_root(owner: impl fmt::Display) -> String {
    format!("is owned by uid {owner}, which is neither root nor the account vtium runs as")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn may_written_group_others_mode_o(n: impl fmt::Octal) -> String {
    format!("may be written by its group or by others (mode {n:o})")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn cannot_make_image_helper_socket_e(e: impl fmt::Display) -> String {
    format!("cannot make the image helper's socket: {e}")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn cannot_move_image_helper_socket_e(e: impl fmt::Display) -> String {
    format!("cannot move the image helper's socket: {e}")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn cannot_start_image_helper_e(e: impl fmt::Display) -> String {
    format!("cannot start the image helper: {e}")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn cannot_start_image_helper_through_proc(
    path: impl fmt::Display,
    as_raw_fd: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!(
        "cannot start the image helper {path} through /proc/self/fd/{as_raw_fd}: {e}; vtium starts the image helper from the file it opened, so /proc must be mounted"
    )
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn cannot_hold_image_helper_pidfd_e(e: impl fmt::Display) -> String {
    format!("cannot hold the image helper by its pidfd: {e}")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const NO_IMAGE_HELPER_START: &str = "no image helper to start";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn pty_belongs_uid_but_logind_session(
    n: impl fmt::Display,
    n2: impl fmt::Display,
    n3: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "the pty belongs to uid {n}, but logind's session is uid {n2}'s; the image helper runs as {n3}"
    ))
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn image_request_vtium_would_send_why(
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("an image request vtium would not send: {why}"))
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn cannot_hand_inline_bytes_image_helper(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot hand inline bytes to the image helper: {e}"
    ))
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn cannot_send_image_request_id_e(
    id: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot send image request {id}: {e}"))
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn image_helper_why_stopping(why: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("image helper: {why}; stopping it"))
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn image_helper_pid_ended_another_status(
    pid: impl fmt::Debug,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "image helper {pid:?} exited with a nonzero status"
    ))
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn image_helper_crashed_image_crashes_max(
    image_crashes_max: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "the image helper crashed {image_crashes_max} times on this console; it starts no more until the console's session ends"
    ))
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn image_request_had_no_reply_time(
    id: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "image request {id} had no reply in time; stopping the image helper"
    ))
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn hello_speaks_wire_version_v_vtium(v: impl fmt::Display, n: impl fmt::Display) -> String {
    format!("its hello speaks wire version {v}, and vtium speaks version {n}")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const FIRST_PACKET_NO_HELLO: &str = "expected a hello packet first";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_NO_REQUEST_OUT: &str = "a reply with no request out";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_WHOSE_IGNORED_COUNT_OUT_BOUNDS: &str =
    "a reply whose ignored count is out of bounds";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_ANOTHER_REQUEST: &str = "a reply to another request";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_WITHOUT_EXACTLY_ONE_DESCRIPTOR: &str = "a reply without exactly one descriptor";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_DESCRIPTOR_SHOULD_CARRY: &str = "a reply with a descriptor it should not carry";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_WHOSE_FRAME_COUNT_DOES_FIT: &str =
    "a reply whose frame count does not fit its request";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const IMAGE_HELPER_RUNS_WITHOUT_SECCOMP_FILTER: &str = "The image helper runs without its seccomp filter, and its workers without their landlock domains, because the setting helper-sandbox=off turns them off. An image that took over the image helper could open network connections and change any file that the image helper's account may change.";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const SETTING_HELPER_SANDBOX_OFF_TURNS_OFF: &str =
    "the setting helper-sandbox=off turns it off";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const VTIUM_NO_SECCOMP_FILTER_MACHINE_ARCHITECTURE: &str =
    "vtium has no seccomp filter for this machine's architecture";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const KERNEL_NEW_ENOUGH_OFFER_SECCOMP_BUT: &str =
    "this kernel is new enough to offer seccomp but was built without it";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const KERNEL_BUILT_SECCOMP_BUT_WITHOUT_SECCOMP: &str =
    "this kernel was built with seccomp but without seccomp filters";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const KERNEL_OLDER_THAN_LINUX_3_8: &str =
    "this kernel is older than Linux 3.8, too old for vtium's seccomp filters";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn image_helper_runs_without_seccomp_filter_2(why: impl fmt::Display) -> String {
    format!("The image helper runs without its seccomp filter, because {why}.")
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const SETTING_HELPER_SANDBOX_OFF_TURNS_THEM: &str =
    "the setting helper-sandbox=off turns them off";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const KERNEL_OLDER_THAN_LINUX_5_13: &str =
    "this kernel is older than Linux 5.13, which added landlock";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const KERNEL_DID_TURN_LANDLOCK_BOOT_WHEN: &str =
    "this kernel did not turn landlock on at boot, as when the boot's lsm= list leaves it out";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const KERNEL_BUILT_WITHOUT_LANDLOCK: &str = "this kernel was built without landlock";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const THIRD_SECCOMP_FILTER_EACH_WORKER_REFUSES: &str =
    "A third seccomp filter in each worker refuses opening and removing files in their place.";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const NO_FILTER_TAKES_THEIR_PLACE: &str = "No filter takes their place.";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub fn image_helper_workers_run_without_their(
    why: impl fmt::Display,
    stands_in: impl fmt::Display,
) -> String {
    format!(
        "The image helper's workers run without their landlock domains, because {why}. {stands_in}"
    )
}

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const NO_SPACE_INLINE_BYTES: &str = "no space for the inline bytes";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const NO_ROOM_DESCRIPTOR: &str = "no room for the descriptor";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REQUEST_SENT_PART: &str = "the request was sent in part";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const CLOSED_SOCKET: &str = "it closed its socket";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const SOCKET_FAILED: &str = "its socket failed";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const TRUNCATED_REPLY: &str = "a truncated reply";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_CONTROL_MESSAGE_OTHER_THAN_DESCRIPTORS: &str =
    "a reply with a control message other than descriptors";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_SIZE_OUTSIDE_MAX_GRAPHIC_SIZE: &str = "a reply's size is outside max-graphic-size";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_ANOTHER_SIZE_THAN_PIXELS_REQUEST: &str =
    "reply size does not match the requested pixel data";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const PICTURE_REQUEST_DID_ASK: &str = "a picture the request did not ask for";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_LARGER_THAN_BUDGET: &str = "reply exceeds the size limit";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const FRAMES_LARGER_THAN_FRAME_ALLOWANCE: &str = "frames larger than the frame allowance";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_DESCRIPTOR_CANNOT_READ: &str = "a reply's descriptor cannot be read";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_DESCRIPTOR_REGULAR_FILE: &str = "a reply's descriptor is not a regular file";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_FILE_NO_MEMORY_FILE: &str = "the file in the reply is not a memory file";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_MEMORY_FILE_SEALED: &str = "a reply's memory file is not sealed";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const REPLY_MEMORY_FILE_EXACTLY_SIZE_ASKED: &str =
    "a reply's memory file is not exactly the size asked for";

/// An error or a note about the image helper, as the console starts it and
/// talks to it. The console logs it.
pub const SHORT_READ: &str = "a short read";
