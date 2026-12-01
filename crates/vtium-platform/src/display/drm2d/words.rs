//! The words of drm2d that a person reads in vtium's log: the warning of a
//! display that cannot have the buffers the GPU path draws into.

/// A display whose card could not make the buffers the GPU draws into, as
/// where libgbm is missing or the card refuses their framebuffer: the
/// display then shows buffers in memory, which the GPU path copies each
/// frame into. Logged once for each time the owner asks for such buffers.
pub(super) fn gpu_buffers_refused(display: &str, why: &str) -> String {
    format!(
        "Display {display} cannot have buffers that the GPU draws into: {why}. It takes buffers in memory, and the GPU path copies each frame into them."
    )
}
