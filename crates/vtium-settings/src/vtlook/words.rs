//! The words vtium says of a vtlook's spatial filter whose shader file it
//! does not read: in `vtium check-config`'s report, vtium-config's checks
//! and the console's log.

/// The error of a `[spatial NAME]` section whose shader file `file` is
/// installed but not active, which names the file and the command that
/// activates it.
///
/// References:
/// - ADR-1205 D4, "An upgrade activates what the package newly ships": a shader that is not active says so, and "planned" is kept for a filter with no shader file.
pub fn inactive_shader(file: &str) -> String {
    format!(
        "The shader file {file} is installed but not active, so vtium does not read it. A shader is active while {batch} lists the file's path. To activate it, press Space on it in vtium-config's Effects tab, or run vtium-config activate {file} --install.",
        batch = crate::batch::BATCH_FILE
    )
}
