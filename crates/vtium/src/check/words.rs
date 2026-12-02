//! Words that `vtium check-config` shows on standard output: the note on
//! each key whose value a candidate vtium.conf changes from the installed
//! file, the notes on each vtlook's frame rate measured on the machine's
//! GPU, and the note on each animated vtlook. The rest of check-config's
//! words are in [`crate::notice::check_config`].

/// The note on the top-level key `key`, whose value the candidate file
/// changes from the installed vtium.conf. `when` is the key's sentence on
/// when a reload applies a change, from the key table. It follows the
/// candidate's path and the line that sets the key.
pub fn changed(key: &str, when: &str) -> String {
    format!("{key} differs from the installed vtium.conf. {when}")
}

/// The note on the key `key` of the look `look`, whose value the
/// candidate file changes from the installed vtium.conf, with `when` as
/// [`changed`] has it.
pub fn changed_in_look(look: &str, key: &str, when: &str) -> String {
    format!("Look {look:?}: {key} differs from the installed vtium.conf. {when}")
}

/// The note on the key `key` of the head `head`, whose value the
/// candidate file changes from the installed vtium.conf, with `when` as
/// [`changed`] has it.
pub fn changed_in_head(head: &str, key: &str, when: &str) -> String {
    format!("Head {head:?}: {key} differs from the installed vtium.conf. {when}")
}

/// The warning on `key`, `look-clock` or `look-min-fps`, set by a source
/// in a build of vtium without the GPU path or frame filters, which never
/// draws a vtlook's spatial filters on the GPU.
#[cfg(not(all(feature = "gpu", feature = "filters")))]
pub fn needs_gpu_filters(key: &str) -> String {
    format!("{key} needs a build with GPU support and frame filters, so vtium ignores it")
}

/// The note on the vtlook `look` whose filters meet their frame-rate
/// floor on the machine's GPU: `fps` the rate check-config measured, at
/// `size` such as `1920x1080`, on the GPU `gpu`, against the floor
/// `needs`, a number or [`REFRESH_FLOOR`].
#[cfg(all(feature = "gpu", feature = "filters"))]
pub fn floor_met(look: &str, fps: &str, size: &str, gpu: &str, needs: &str) -> String {
    format!(
        "vtlook {look}: measured {fps} fps at {size} on {gpu}, which meets its floor of {needs}, so a 60 Hz display at that size draws the vtlook."
    )
}

/// The note on the vtlook `look` whose filters miss their frame-rate
/// floor on the machine's GPU, with the measure as [`floor_met`] has it.
#[cfg(all(feature = "gpu", feature = "filters"))]
pub fn floor_missed(look: &str, fps: &str, size: &str, gpu: &str, needs: &str) -> String {
    format!(
        "vtlook {look}: measured {fps} fps at {size} on {gpu}, below its floor of {needs}, so a 60 Hz display at that size draws the built-in vtlook instead."
    )
}

/// The note on the vtlook `look` whose run on the GPU `gpu` failed, for
/// the reason `why`.
#[cfg(all(feature = "gpu", feature = "filters"))]
pub fn floor_failed(look: &str, gpu: &str, why: &str) -> String {
    format!("vtlook {look}: check-config cannot measure its frame rate on {gpu}: {why}.")
}

/// The note when check-config opens no GPU to measure the vtlooks on,
/// for the reason `why`.
#[cfg(all(feature = "gpu", feature = "filters"))]
pub fn floor_unmeasured(why: &str) -> String {
    format!("The vtlooks' frame rates are not measured: check-config cannot open a GPU ({why}).")
}

/// Why check-config opens no GPU: the folder `dir` holds no render node.
#[cfg(all(feature = "gpu", feature = "filters"))]
pub fn no_render_node(dir: &str) -> String {
    format!("{dir} holds no render node")
}

/// The frame-rate floor of a 60 Hz display under `refresh`, as a note on a
/// vtlook's measure names it.
#[cfg(all(feature = "gpu", feature = "filters"))]
pub const REFRESH_FLOOR: &str = "60 (refresh)";

/// The note on the vtlook `look`, whose spatial filters animate it on the
/// GPU path: `reads` says what each such filter reads, as one or more of
/// [`reads_time`] and [`reads_frame_before`] joined into one clause. It
/// says what the animation costs and which keys limit it.
#[cfg(feature = "filters")]
pub fn animated(look: &str, reads: &str) -> String {
    format!(
        "vtlook {look} is animated: {reads}. A display that shows it on the GPU path redraws at each refresh, which costs power. look-clock caps or stops the redraws, and dpms-timeout stops them while the displays are blank."
    )
}

/// What the spatial filter `filter` of an animated vtlook reads, when it
/// reads the time, in [`animated`]'s note.
#[cfg(feature = "filters")]
pub fn reads_time(filter: &str) -> String {
    format!("the filter {filter} reads the time")
}

/// What the spatial filter `filter` of an animated vtlook reads, when it
/// reads its previous frame, in [`animated`]'s note: the afterglow, and
/// the memory it holds.
#[cfg(feature = "filters")]
pub fn reads_frame_before(filter: &str) -> String {
    format!(
        "the filter {filter} draws an afterglow from the frame before, which vtium keeps in two textures the size of each display"
    )
}
