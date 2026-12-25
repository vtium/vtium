//! The features a build of the vtium console can have, and the text by
//! which `vtium config report` tells some of them in a console whose
//! `--version` prints no features. The console and vtium-config both read
//! these lists, so the report knows every feature that the console has.

/// The features a vtium build adds on top of minspec, in alphabetical
/// order. The vtium crate's tests hold the list equal to its manifest's
/// features, so a feature added there fails them until it is named here
/// too.
pub const FEATURES: [&str; 10] = [
    "bidi",
    "filters",
    "gpu",
    "images",
    "libseat",
    "logind",
    "scroll-pan",
    "session-processes",
    "smooth-scroll",
    "split",
];

/// For each feature that has one, a line of text that only a build with
/// the feature carries, with a `|` cut into it: what vtium says when it
/// cannot open its image helper, from code built only with `images`, and
/// what it says when logind is not on the bus, from code built only with
/// `logind`. [`marker`] takes the `|` out only when the report searches a
/// binary, so neither this source nor a binary that links it holds the
/// line itself, which must stay in the one place a build with the feature
/// carries it (the development install's script and its tests rely on
/// that for `images`). The vtium crate's tests hold each marker to the
/// file it comes from.
pub const MARKERS: [(&str, &str); 2] = [
    ("images", "cannot open the image| helper "), // not on screen: text the report searches a binary for
    ("logind", "logind is not on| the bus ("), // not on screen: text the report searches a binary for
];

/// The marker `cut` with its `|` taken out, as a build with its feature
/// carries it.
pub fn marker(cut: &str) -> String {
    cut.replace('|', "")
}
