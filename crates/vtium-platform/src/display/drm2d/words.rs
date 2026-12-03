//! The words of drm2d, the two-dimensional KMS path, that a person reads in
//! vtium's log: its errors and notes about a card, a CRTC, a connector, a
//! mode, a page flip and waking a display, and the warning of a display
//! that cannot have the buffers the GPU path draws into.
//!
//! A function for a log line takes the log call last, as `out`, and hands
//! it the text: `words::name(.., crate::log_to::warn("vt"))` logs a line
//! under the target `vt`. The logger formats the text once, as a
//! `log::warn!` at the call site would, and no `String` is made for it.

use std::fmt;

/// A display whose card could not make the buffers the GPU draws into, as
/// where libgbm is missing or the card refuses their framebuffer: the
/// display then shows buffers in memory, which the GPU path copies each
/// frame into. Logged once for each time the owner asks for such buffers.
#[cfg(feature = "gpu")]
pub(super) fn gpu_buffers_refused(display: &str, why: &str, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!(
        "Display {display} cannot have buffers that the GPU draws into: {why}. It takes buffers in memory, and the GPU path copies each frame into them."
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_list_card_planes_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot list the card's planes: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_read_properties_plane_plane_e(
    plane: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot read the properties of plane {plane}: {e}"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_hide_plane_plane_e(
    plane: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot hide plane {plane}: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_turn_off_what_modeset_would(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot turn off what the modeset would leave lit: {e}"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_list_card_connectors_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot list the card's connectors: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub const NO_CRTC_ID: &str = "it has no CRTC_ID";

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_read_which_crtc_connector_id(
    id: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot read which CRTC connector {id} is on, so no CRTC is turned off: {e}"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_take_connector_id_off_crtc(
    id: impl fmt::Display,
    crtc: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot take connector {id} off CRTC {crtc}, which a display takes: {e}"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn modeset_atomic_commit_failed_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("modeset atomic commit failed: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
#[cfg(feature = "scroll-pan")]
pub fn card_refused_modeset_tall_buffers_e(e: impl fmt::Display) -> String {
    format!("the card refused a modeset with its tall buffers: {e}")
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn test_only_atomic_commit_failed_e(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("test-only atomic commit failed: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_set_color_properties_name_srgb(
    name: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!(
        "cannot set the color properties of {name} for sRGB: {e}; its color properties stay as vtium found them"
    )
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_set_p_name_srgb_e(
    p: impl fmt::Display,
    name: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!("cannot set `{p}` of {name} for sRGB: {e}; its `{p}` stays as vtium found it")
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn stays_off_why_next_scan_tries(
    name: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "{name} stays off: {why}; the next scan tries it again"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_set_beside_displays_online_e(e: impl fmt::Display) -> String {
    format!("it cannot be set beside the displays online: {e}")
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub const CARD_REFUSES_CRTC_MOVED_BESIDE: &str =
    "the card refuses it on the CRTC it was moved to, beside the others";

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_destroy_dumb_buffer_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot destroy a dumb buffer: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_set_name_off_cannot_read(
    name: impl fmt::Display,
    crtc: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot set {name} off: cannot read the properties of CRTC {crtc}: {e}"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_set_name_off_e(
    name: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot set {name} off: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_set_dark_displays_off_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot set the dark displays off: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_set_off_e(
    connector: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot set {connector} off: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub const PAGE_FLIP: &str = "page flip";

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn no_event_event_within_ms_taking(
    event: impl fmt::Display,
    name: impl fmt::Display,
    n: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "no {event} event for {name} within {n} ms; taking the flip as done"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_create_damage_blob_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot create the damage blob: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_destroy_damage_blob_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot destroy the damage blob: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_flip_e(
    name: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot flip {name}: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn no_free_crtc(name: impl fmt::Display) -> String {
    format!("no free CRTC for {name}")
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub const DISPLAY_MOVED_LIGHT_CANNOT_SET_NEW: &str =
    "a display moved to light it cannot be set on its new CRTC";

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub const CARD_REFUSES_BESIDE_OTHER_DISPLAYS: &str =
    "the card refuses it beside the other displays";

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_turn_off_crtc_display_name(
    name: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot turn off the CRTC that display {name} held: {e}"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn why_stays_off_until_scan_finds(
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "{why}; it stays off until a scan finds a CRTC for it"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_set_off_beside_lit_displays(join: impl fmt::Display) -> String {
    format!("cannot set {join} off beside the lit displays; they stay as they are")
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub const RETRYING_MODESET_EACH_DISPLAY_DEFAULT_MODE: &str =
    "retrying the modeset with each display's default mode";

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_allocate_buffers_e(
    name: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot allocate buffers for {name}: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_hide_hardware_cursor_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot hide the hardware cursor: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_set_crtc_e(
    name: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot set the CRTC of {name}: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn no_object_property_name(name: impl fmt::Display) -> String {
    format!("no object property {name}")
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_set_display_x_stays_mode(
    name: impl fmt::Display,
    n: impl fmt::Display,
    n2: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot set display {name} to {n}x{n2}; it stays at the mode it is set to"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub const NO_ATOMIC_PLANES: &str = "no atomic planes";

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub const DISPLAY_ONLINE: &str = "the display is not online";

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_power_displays_e_trying_modeset(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot power the displays on: {e}; trying a modeset"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_read_properties_connector_e(
    connector_name: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot read the properties of connector {connector_name}: {e}"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_read_connector_id_e(
    id: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot read connector {id}: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_read_mode_crtc_err(
    crtc: impl fmt::Display,
    err: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot read the mode of CRTC {crtc}: {err}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_read_properties_crtc_crtc_e(
    crtc: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot read the properties of CRTC {crtc}: {e}"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_read_path_connector_name_e(
    name: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot read the PATH of connector {name}: {e}"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn no_primary_plane_name(name: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("no primary plane for {name}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_read_range_max_bpc_name(
    name: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot read the range of max bpc of {name}: {e}"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_read_encoder_id_e(
    id: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot read encoder {id}: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn no_primary_plane_crtc_crtc(name: impl fmt::Display, crtc: impl fmt::Display) -> String {
    format!("no primary plane for {name} on CRTC {crtc}")
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_read_crtcs_plane_plane_e(
    plane: impl fmt::Display,
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!("cannot read the CRTCs of plane {plane}: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub const ERROR_HANGUP_DRM_CARD: &str = "error or hangup on the DRM card";

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_read_drm_card_events_e(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot read the DRM card's events: {e}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_arm_display_timer(error: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot arm a display timer: {error}"))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
#[cfg(feature = "scroll-pan")]
pub fn buffers_would_w_h_past_largest(
    w: impl fmt::Display,
    h: impl fmt::Display,
    most_w: impl fmt::Display,
    most_h: impl fmt::Display,
) -> String {
    format!(
        "its buffers would be {w}×{h}, past the largest framebuffer the card makes, {most_w}×{most_h}"
    )
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
#[cfg(feature = "scroll-pan")]
pub fn card_cannot_make_buffers_e(e: impl fmt::Display) -> String {
    format!("the card cannot make its buffers: {e}")
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
#[cfg(feature = "scroll-pan")]
pub fn display_cannot_scroll_moving_window_over(
    name: impl fmt::Display,
    why: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "Display {name} cannot scroll by moving its window over a tall buffer: {why}. Its buffers stay the size of its screen."
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
#[cfg(feature = "scroll-pan")]
pub fn card_refused_window_starts_pixels_into(
    ring: impl fmt::Display,
    e: impl fmt::Display,
) -> String {
    format!("the card refused a window that starts {ring} pixels into the buffer: {e}")
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_wake_display_after_tried_retries(
    tried: impl fmt::Display,
    n: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot wake the display after {tried} retries; the card tries again every {n} ms while its VT is shown"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_hide_cursor_overlay_planes_e(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot hide the cursor and overlay planes: {e}"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub const KERNEL_REMOVED_CARD_NEW_DRIVER_DOES: &str = "the kernel removed the card, as a new driver does when it takes the display over; vtium lets its displays go and uses the card no more";

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub const KERNEL_ASKED_VT_SO_DISPLAY_WORK: &str =
    "the kernel asked for the VT, so the display work stopped";

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub fn cannot_read_card_dumb_buffer_capability(
    e: impl fmt::Display,
    out: impl FnOnce(fmt::Arguments<'_>),
) {
    out(format_args!(
        "cannot read the card's dumb buffer capability: {e}"
    ))
}

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub const DRIVER_NO_DUMB_BUFFERS: &str = "the driver has no dumb buffers";

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub const CARD_ASLEEP: &str = "the card is asleep";

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
pub const DISPLAY_NO_IDENTITY: &str = "the display has no identity";

/// A message of the two-dimensional KMS path about a card or a display. The
/// console logs it.
#[cfg(feature = "scroll-pan")]
pub const CARD_ONLY_LEGACY_CALLS_WHICH_CANNOT: &str =
    "the card has only the legacy calls, which cannot move the window without a modeset";

/// The note when vtium cannot take DRM master of a card, with the error
/// `e`. The console logs it at warn level, and at debug level on the slow
/// retries that follow.
pub fn no_drm_master(e: impl fmt::Display, out: impl FnOnce(fmt::Arguments<'_>)) {
    out(format_args!("cannot take DRM master: {e}"))
}
