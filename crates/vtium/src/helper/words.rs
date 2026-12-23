//! Words of `helper`: the log lines, errors and texts that its
//! files show a person.

use std::fmt;

/// An error that `Helper::own_cell` gives.
pub const FONT_HELPER_STARTING_AGAIN: &str = "the font helper starts again after a failure";

/// An error that `Helper::own_cell` gives.
pub const HELPER_RUNNING: &str = "no font helper runs";

/// An error that `Helper::own_cell` gives.
pub const FONT_HELPER_ENDED_STARTS: &str = "the font helper ended, and vtium starts it again";

/// Text that `Helper::own_cell` shows or passes on.
pub fn helpers_answer_refused(why: impl fmt::Display) -> String {
    format!("vtium refused the font helper's response: {why}")
}

/// Text that `Helper::own_cell` shows or passes on.
pub const HELPER_SENT_WHAT_ANSWERS: &str =
    "the font helper sent a response that matches no cell query";

/// An error that `Helper::own_cell` gives.
pub fn helper_gave_answer_ms(as_millis: impl fmt::Display) -> String {
    format!("the font helper gave no answer in {as_millis} ms")
}

/// An error that `Helper::reading` gives.
pub const HELPER_SAID_READ_FONT: &str =
    "the font helper reports a font out of the order of the font set";

/// An error that `Helper::poll` gives.
pub const HELPER_ANSWERED_CELL_QUERY: &str =
    "the font helper answered a cell query that vtium did not make";

/// An error that `Helper::poll` gives.
pub const HELPER_ANSWERED_COVERAGE_SOURCES: &str =
    "the font helper answered a coverage or sources query that vtium did not make";

/// An error that `Helper::poll` gives.
pub const HELPER_ANSWERED_POINTER_ASK: &str =
    "the font helper answered a pointer request that vtium did not make";

/// Text that `Helper::poll` shows or passes on.
pub fn sent_answer_refused(why: impl fmt::Display) -> String {
    format!("sent an answer that vtium refused ({why})")
}

/// Text that `Helper::poll` shows or passes on.
pub fn left_ask_unanswered(as_secs: impl fmt::Display) -> String {
    format!("left a request without an answer for {as_secs} s")
}

/// Text that `Helper::poll` shows or passes on.
pub fn gave_answer(as_secs: impl fmt::Display) -> String {
    format!("gave no answer for {as_secs} s")
}

/// Text that `Helper::glyphs` shows or passes on.
pub const HELPER_ANSWERED_WHAT_ASKED: &str =
    "the font helper answered something that vtium did not ask for";

/// An error that `Helper::glyphs` gives.
pub const HELPER_ANSWERED_STYLE_ASKED: &str =
    "the font helper answered in a style that vtium did not ask for";

/// An error that `Helper::glyphs` gives.
pub const HELPER_ANSWERED_SUPERSCRIPT_SUBSCRIPT: &str =
    "the font helper answered in a superscript or subscript that vtium did not ask for";

/// An error that `Helper::glyphs` gives.
pub const HELPERS_FILL_CARRIES_CLUSTER: &str = "the font helper's fill carries a cluster";

/// An error that `Helper::glyphs` gives.
pub const HELPERS_FILL_REPEATS_GLYPH: &str = "the font helper's fill repeats a glyph";

/// An error that `Helper::glyphs` gives.
pub const HELPER_ANSWERED_GLYPH_ASK: &str =
    "the font helper answered a glyph that the request did not name";

/// An error that `Helper::glyphs` gives.
pub const HELPER_ANSWERED_CLUSTER_ASK: &str =
    "the font helper answered a cluster that the request did not name";

/// A warning that `Helper::warn` logs.
pub fn the_font_set<R>(why: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>) -> R) -> R {
    out(format_args!("the font set {why}"))
}

/// A warning that `Helper::warn` logs.
pub fn font_helper_sent_more<R>(
    warnings_max: impl fmt::Display,
    escaped: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium logs no more warnings about the font set {escaped} until the next boot. The font helper sent more than {warnings_max} of these warnings. Run vtium config fonts to see each font that the font set lacks"
    ))
}

/// An error that `Helper::done` gives.
pub const HELPER_ANSWERED_ASK_MADE: &str =
    "the font helper answered a request that vtium did not make";

/// An error that `Helper::stop_taken` gives.
pub const HELPER_TOOK_STOP_SENT: &str = "the font helper took a stop that vtium did not send";

/// An error that `Helper::filled` gives.
pub const HELPER_ENDED_FILL_ASKED: &str = "the font helper ended a fill that vtium did not ask for";

/// An error that `Helper::filled` gives.
pub fn helper_answered_glyph_x(width: impl fmt::Display, height: impl fmt::Display) -> String {
    format!("the font helper answered no glyph at {width}x{height}")
}

/// Text that `Helper::closed` shows or passes on.
pub const REACHED_CPU_LIMIT: &str = "reached its CPU limit";

/// Text that `Helper::closed` shows or passes on.
pub fn ended_signal(sig: impl fmt::Display) -> String {
    format!("ended on signal {sig}")
}

/// A warning that `Helper::closed` logs.
pub fn font_helper_restarts_when<R>(
    why: impl fmt::Display,
    chance: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the font helper {why}. vtium starts the font helper again when vtium next needs the font helper ({chance})"
    ))
}

/// An error that `Command::system` gives.
pub fn cannot_read_etc_passwd(e: impl fmt::Display) -> String {
    format!("vtium cannot read /etc/passwd to find the font helper's account: {e}")
}

/// An error that `Command::system` gives.
pub const ETC_PASSWD_HAS_USER: &str =
    "/etc/passwd has no user nobody for the font helper to run as";

/// An error that `Launcher::dropped` gives.
pub fn cannot_read_font_helpers(pid: impl fmt::Display, e: impl fmt::Display) -> String {
    format!("vtium cannot read the font helper's ids from /proc/{pid}/status: {e}")
}

/// Text that `Launcher::failed` shows or passes on.
pub fn cannot_start_font_helper(program: impl fmt::Display, e: impl fmt::Display) -> String {
    format!(
        "vtium cannot start the font helper {program}: {e}. vtium needs /proc, because vtium starts the font helper through /proc/self/fd."
    )
}

/// An error that `holds_account` gives.
pub fn helpers_ids_do_read(key: impl fmt::Display) -> String {
    format!("vtium cannot read the font helper's ids: the font helper's status has no {key} line")
}

/// An error that `holds_account` gives.
pub fn helper_runs_uids_alone(uids: impl fmt::Debug, uid: impl fmt::Display) -> String {
    format!(
        "the font helper runs as uids {uids:?}, and not only as {uid}, the account that vtium started the font helper as"
    )
}

/// An error that `holds_account` gives.
pub fn helper_runs_gids_alone(gids: impl fmt::Debug, gid: impl fmt::Display) -> String {
    format!(
        "the font helper runs with gids {gids:?}, and not only with {gid}, the account that vtium started the font helper as"
    )
}

/// An error that `holds_account` gives.
pub fn helper_holds_supplementary_groups(
    groups: impl fmt::Debug,
    uid: impl fmt::Display,
) -> String {
    format!(
        "the font helper holds the supplementary groups {groups:?}. vtium could not drop these groups when vtium started the font helper as uid {uid}"
    )
}

/// Text that `open_program` shows or passes on.
pub const FONT_HELPER: &str = "the font helper";

/// An error that `open_trusted` gives.
pub fn does_start_path_absolute(what: impl fmt::Display, name: impl fmt::Display) -> String {
    format!("vtium does not start {what} {name}: the path is not absolute")
}

/// An error that `open_trusted` gives.
pub fn cannot_open(
    what: impl fmt::Display,
    name: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!("vtium cannot open {what} {name}: {e}")
}

/// An error that `open_trusted` gives.
pub fn cannot_prepare(
    what: impl fmt::Display,
    name: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!("vtium cannot prepare {what} {name}: {e}")
}

/// An error that `open_trusted` gives.
pub fn cannot_read_owner_permissions(
    what: impl fmt::Display,
    name: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!("vtium cannot read the owner and permissions of {what} {name}: {e}")
}

/// An error that `open_trusted` gives.
pub fn does_start(
    what: impl fmt::Display,
    name: impl fmt::Display,
    why: impl fmt::Display,
) -> String {
    format!("vtium does not start {what} {name}: it {why}")
}

/// Text that `refusal` shows or passes on.
pub const REGULAR_FILE: &str = "is not a regular file";

/// Text that `refusal` shows or passes on.
pub fn setuid_setgid_mode(o7777: impl fmt::Octal) -> String {
    format!("is setuid or setgid (mode {o7777:o})")
}

/// Text that `refusal` shows or passes on.
pub fn belongs_uid_which_neither(owner: impl fmt::Display) -> String {
    format!("belongs to uid {owner}, which is neither root nor vtium's own account")
}

/// Text that `refusal` shows or passes on.
pub fn can_changed_group_other(o7777: impl fmt::Octal) -> String {
    format!("lets its group or other users change it (mode {o7777:o})")
}

/// Text that `Helper::start` shows or passes on.
pub fn cannot_start_font_helpers(what: impl fmt::Display, e: impl fmt::Display) -> String {
    format!("vtium cannot start the font helper's {what} thread: {e}")
}

/// An error that `Helper::start_here` gives.
pub fn cannot_keep_own_descriptors(e: impl fmt::Display) -> String {
    format!("vtium cannot keep its own descriptors from the font helper: {e}")
}

/// An error that `Helper::start_here` gives.
pub fn cannot_start_font_helpers_2(e: impl fmt::Display) -> String {
    format!("vtium cannot start the font helper's reaper thread: {e}")
}

/// An error that `Helper::start_by_root` gives.
#[cfg(feature = "split")]
pub fn root_process_cannot_start(e: impl fmt::Display) -> String {
    format!("vtium's root process cannot start the font helper: {e}")
}

/// A warning that `Helper::fail` logs.
pub fn font_helper_could_draw<R>(
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the font helper could not draw the font ({why}). vtium uses its built-in font instead, one character at a time and without combined characters"
    ))
}

/// Text that `failure` shows or passes on.
pub const SERVE_REQUEST: &str = "not a serve request";

/// Text that `failure` shows or passes on.
pub const MALFORMED_REQUEST_UNKNOWN_REQUEST: &str = "a malformed request: an unknown request kind";

/// Text that `failure` shows or passes on.
pub fn helper_failed(why: impl fmt::Display) -> String {
    format!("the font helper failed: {why}")
}

/// Text that `seccomp_reason` shows or passes on.
pub const SETTING_HELPER_SANDBOX_OFF: &str = "the setting helper-sandbox=off turns them off";

/// Text that `seccomp_reason` shows or passes on.
pub const HAS_SECCOMP_FILTER_MACHINES: &str =
    "vtium has no seccomp filter for this machine's architecture";

/// Text that `seccomp_reason` shows or passes on.
pub const KERNEL_NEW_ENOUGH_OFFER: &str =
    "this kernel is new enough for seccomp, but its build leaves seccomp out";

/// Text that `seccomp_reason` shows or passes on.
pub const KERNEL_BUILT_SECCOMP_BUT: &str =
    "the build of this kernel has seccomp but no seccomp filters";

/// Text that `seccomp_reason` shows or passes on.
pub const KERNEL_OLDER_THAN_LINUX: &str =
    "this kernel is older than Linux 3.8, too old for vtium's seccomp filters";

/// Text that `domain_reason` shows or passes on.
pub const SETTING_HELPER_SANDBOX_OFF_2: &str = "the setting helper-sandbox=off turns it off";

/// Text that `domain_reason` shows or passes on.
pub const KERNEL_OLDER_THAN_LINUX_2: &str =
    "this kernel is older than Linux 5.13, which added landlock";

/// Text that `domain_reason` shows or passes on.
pub const KERNEL_BUILT_WITHOUT_LANDLOCK: &str = "the build of this kernel leaves landlock out";

/// Text that `domain_reason` shows or passes on.
pub const KERNEL_DID_TURN_LANDLOCK: &str = "this kernel did not turn on landlock at boot, for example because the lsm= list of the boot leaves landlock out";

/// Text that `because` shows or passes on.
pub fn because_why(why: impl fmt::Display) -> String {
    format!(" because {why}.")
}

/// Text that `because` shows or passes on.
pub fn font_helpers_report_gives(code: impl fmt::Display) -> String {
    format!(". The font helper reports the reason as number {code}, which vtium does not know.")
}

/// Text that `sandbox_notice` shows or passes on.
pub const FONT_HELPER_RUNS_WITHOUT: &str = "The font helper runs without its seccomp filters and its landlock domain, because the setting helper-sandbox=off turns them off. A font that took over the font helper could open network connections and change any file that the font helper's account may change.";

/// Text that `sandbox_notice` shows or passes on.
pub const SECCOMP_FILTER_REFUSES_PLACE: &str = "In place of the landlock domain, a seccomp filter refuses the calls for files, signals and ptrace that the domain refuses.";

/// Text that `sandbox_notice` shows or passes on.
pub const FILTER_TAKES_DOMAINS_PLACE: &str = "A font that took over the font helper could change any file that the font helper's account may change. No filter takes the place of the landlock domain.";

/// Text that `sandbox_notice` shows or passes on.
pub fn font_helper_runs_without(
    because: impl fmt::Display,
    stands_in: impl fmt::Display,
) -> String {
    format!("The font helper runs without its landlock domain{because} {stands_in}")
}

/// Text that `sandbox_notice` shows or passes on.
pub fn font_helper_runs_without_2(because: impl fmt::Display) -> String {
    format!("The font helper runs without its seccomp filters{because}")
}

/// Text that `chance` shows or passes on.
pub fn chance_gives_font_helper(n: impl fmt::Display, restarts_max: impl fmt::Display) -> String {
    format!("chance {n} of the {restarts_max} that vtium gives the font helper each boot")
}

/// Text that `no_chance_left` shows or passes on.
pub fn font_helper_after_had(why: impl fmt::Display, restarts_max: impl fmt::Display) -> String {
    format!(
        "the font helper {why} after vtium had used all {restarts_max} chances that vtium gives the font helper each boot"
    )
}

/// Text that `Helper::restart` shows or passes on.
pub fn font_helper(why: impl fmt::Display) -> String {
    format!("the font helper {why}")
}

/// A warning that `Helper::restart` logs.
pub fn font_helper_starts_again<R>(
    why: impl fmt::Display,
    escaped: impl fmt::Display,
    chance: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the font helper {why}. vtium starts the font helper again and adds the fonts of the font set {escaped} one at a time. vtium looks for the font that makes the font helper fail ({chance})"
    ))
}

/// Text that `Helper::restart` shows or passes on.
pub fn before_read_any_font(why: impl fmt::Display) -> String {
    format!("the font helper {why} before it read any font")
}

/// A warning that `Helper::blame` logs.
pub fn font_set_leaves_out<R>(
    escaped: impl fmt::Display,
    escaped2: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the font set {escaped} leaves out source={escaped2} until vtium starts again. The font helper {why} when vtium added that font. The other fonts of the font set still draw"
    ))
}

/// Text that `Helper::blame` shows or passes on.
pub const FAILED_EVERY_FONT_FONT: &str = "the font helper failed on every font of the font set";

/// A warning that `Helper::start_again` logs.
pub fn font_helper_starts_again_2<R>(
    why: impl fmt::Display,
    chance: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "the font helper {why}. vtium starts the font helper again ({chance})"
    ))
}

/// A warning that `Helper::settle` logs.
pub fn font_helper_font_font<R>(
    why: impl fmt::Display,
    escaped: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>) -> R,
) -> R {
    out(format_args!(
        "vtium keeps every font of the font set {escaped} and goes on with the font helper that vtium started last. The font helper {why}, and no font of the font set makes the font helper fail again"
    ))
}

/// Text that helper/wire.rs shows or passes on.
pub const CONSOLE_FONT_HELPER_COME: &str = "the console and the font helper cannot read the messages of each other. The two come from different builds of vtium. Reinstall vtium so that both come from one build";

/// An error that `FritText::read_noting` gives.
pub fn there_font_set_named(path: impl fmt::Display) -> String {
    format!("there is no font set named {path}")
}

/// An error that `cell_answer` gives.
pub fn outline_cell_pixels_high(height: impl fmt::Display, height2: impl fmt::Display) -> String {
    format!("an outline cell {height} pixels high, where vtium asked for {height2}")
}

/// An error that `cell_answer` gives.
pub const FRAME_ANSWERS_CELL_QUERY: &str = "a frame that answers no cell query";

/// An error that `Result::head` gives.
pub fn cannot_read_helpers_answer(e: impl fmt::Display) -> String {
    format!("vtium cannot read the font helper's response: {e}")
}

/// Text that `mapped_runs` shows or passes on.
pub const GLYPHS_WHOSE_MAP_CANNOT: &str = "glyphs whose map vtium cannot read";

/// Text that `Option::frame` shows or passes on.
pub fn frame_unknown_kind(other: impl fmt::Display) -> String {
    format!("a frame of unknown kind {other}")
}

/// Text that `Option::frame` shows or passes on.
pub fn frame_bytes_past_kinds(len: impl fmt::Display, max: impl fmt::Display) -> String {
    format!("a frame of {len} bytes, past its kind's {max}")
}

/// Text that `Option::frame` shows or passes on.
pub const GLYPHS_WITHOUT_THEIR_BAND: &str = "glyphs without their band";

/// Text that `Option::frame` shows or passes on.
pub fn glyphs_cannot_read(e: impl fmt::Display) -> String {
    format!("glyphs that vtium cannot read: {e}")
}

/// Text that `Option::frame` shows or passes on.
pub const FILLS_END_WITHOUT_CELL: &str = "a fill's end without its cell";

/// Text that `Option::frame` shows or passes on.
pub const OWN_CELL_PAST_CELL: &str = "an own cell past CELL_SIDE_MAX";

/// Text that `Option::frame` shows or passes on.
pub const OWN_CELL_WITHOUT_SIZE: &str = "an own cell without its size";

/// Text that `Option::frame` shows or passes on.
pub const SANDBOX_REPORT_WITHOUT_PARTS: &str = "a sandbox report without its parts";

/// Text that `Option::frame` shows or passes on.
pub const SOURCE_BEING_READ_WITHOUT: &str =
    "a report of the source that the font helper reads, without its place";

/// Text that `coverage_answer` shows or passes on.
pub const COVERAGE_ANSWER_WITHOUT_COUNT: &str = "a coverage answer without its count";

/// Text that `coverage_answer` shows or passes on.
pub const COVERAGE_ANSWER_CUT_SHORT: &str = "a coverage answer cut short or not UTF-8";
