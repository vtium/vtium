//! The words the GPU path's pipeline writes to the log about a vtlook it
//! could not draw, the reasons a spatial filter's chain is refused, which
//! the head writes into the vtlook's error report, and the end of the log
//! line about a display that missed its frame-rate floor.

/// The log's note for a display that draws without its vtlook's filters,
/// `why` the reason, one of the reasons below. The head that logs it names
/// the display.
pub(crate) fn dropped(why: &str) -> String {
    format!("vtium draws this display without the vtlook's filters: {why}")
}

/// The reason a color table could not be built, `e` the error.
pub(crate) fn building_table(e: &str) -> String {
    format!("building the color table failed: {e}")
}

/// The reason GL refused a color table's upload, `e` the error.
pub(crate) fn uploading_table(e: &str) -> String {
    format!("uploading the color table failed: {e}")
}

/// The reason the driver refused present with the color step, `e` the
/// error.
pub(crate) fn compiling_color(e: &str) -> String {
    format!("compiling the color step failed: {e}")
}

/// The reason the driver refused present with the spatial filters joined,
/// `places` the chain's filters by the places the log numbers them with,
/// such as `1 roll, 2 mask`, and `log` the compile log, on one line and
/// cut to its bound.
pub(crate) fn compiling_spatial(places: &str, log: &str) -> String {
    format!(
        "compiling the spatial filters failed, and the compiler's log numbers each filter by its place in the chain, {places}: {log}"
    )
}

/// The end of the log line about a display that draws the built-in vtlook
/// because its filters missed its frame-rate floor: `fps` the measured
/// rate, `size` the display's size such as `3840x2160`, and `needs` the
/// floor, a number or [`refresh_floor`]'s words. The head writes the
/// line's start, which names the vtlook and the display.
#[cfg(any(test, feature = "test-hooks"))]
pub(crate) fn missed_floor(fps: &str, size: &str, needs: &str) -> String {
    format!("measured {fps} fps at {size}, needs {needs}")
}

/// A floor of the display's refresh rate, `fps` that rate in whole frames
/// a second.
#[cfg(any(test, feature = "test-hooks"))]
pub(crate) fn refresh_floor(fps: &str) -> String {
    format!("{fps} (refresh)")
}

/// Marks where a compile log was cut at its bound.
pub(crate) const LOG_CUT: &str = " [the rest of the compiler's log is cut]";

/// A spatial filter's name or a parameter's that does not make a name in
/// the shader, `name` the name.
pub(crate) fn bad_name(name: &str) -> String {
    format!(
        "{name} cannot name a filter or a parameter: a name is lowercase letters and digits, starts with a letter, and joins its words with single dashes"
    )
}

/// A spatial filter that names one parameter twice.
pub(crate) fn param_twice(filter: &str, param: &str) -> String {
    format!("the spatial filter {filter} sets its parameter {param} twice")
}

/// A spatial filter that declares fewer than one read.
pub(crate) fn no_reads(filter: &str) -> String {
    format!("the spatial filter {filter} declares no reads; a filter reads at least 1 pixel")
}

/// A chain of spatial filters with none in it.
pub(crate) const EMPTY_CHAIN: &str = "a chain of spatial filters needs at least one filter";

/// A chain that names one filter twice.
pub(crate) fn filter_twice(filter: &str) -> String {
    format!("the vtlook names the spatial filter {filter} twice")
}

/// A chain whose filters reach further than the cap, `reach` their reach
/// together.
pub(crate) fn reach_past_cap(reach: u64, cap: u32) -> String {
    format!(
        "the spatial filters reach {reach} pixels together, and a vtlook's spatial filters reach at most {cap}"
    )
}

/// A pass whose filters read more pixels than the cap, `reads` their
/// reads together.
pub(crate) fn reads_past_cap(reads: u64, cap: u32) -> String {
    format!(
        "the spatial filters read {reads} pixels for each pixel they write, and one pass reads at most {cap}"
    )
}
