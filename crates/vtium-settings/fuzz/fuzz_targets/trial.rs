//! Any bytes as the text of OSC 50's trial of a look, through the split
//! that finds the font set the trial carries after the look's section
//! (`vtium_settings::trial`): no panic; the look's text, the heading and
//! the set are the whole text in order; the look's text holds no heading
//! and ends where a line ends; the set holds no line that opens a
//! section; and the text a client writes from the look's text, the
//! set's name and its lines reads back as the same three.
#![no_main]

use libfuzzer_sys::fuzz_target;
use vtium_settings::trial::{Carried, split, with_set};

fuzz_target!(|bytes: &[u8]| {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return;
    };
    let Some((look, carried)) = split(text) else {
        return;
    };
    assert!(text.starts_with(look));
    let Some(Carried { name, text: set }) = carried else {
        assert_eq!(look, text);
        return;
    };
    assert!(look.is_empty() || look.ends_with('\n'));
    assert!(!name.is_empty());
    assert!(text.ends_with(set));
    let opens = |line: &str| line.trim_start().starts_with('[');
    assert!(!set.lines().any(opens));
    let heading = &text[look.len()..text.len() - set.len()];
    // blanks may stand inside the brackets, as in a section's heading
    let inner = heading.trim().strip_prefix('[').map(str::trim_start);
    assert!(inner.is_some_and(|h| h.starts_with("font-set")), "{heading:?}");
    assert!(!heading.trim_end().contains('\n'), "{heading:?}");
    let written = with_set(look, name, set).expect("a set that holds no section");
    let mut lines = set.to_owned();
    if !lines.is_empty() && !lines.ends_with('\n') {
        lines.push('\n');
    }
    let read = split(&written).expect("the text a client writes reads back");
    assert_eq!(read, (look, Some(Carried { name, text: &lines })));
});
