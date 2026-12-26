//! The text that OSC 50's `trial:look:` request carries: a look's section
//! of vtium.conf, and after it, where the look's font set exists only in
//! a client's draft, that font set.
//!
//! The font set follows the look under a heading of its own, `[font-set
//! NAME]`, which no vtium.conf holds, and its lines are a set file's
//! lines. No line of a set file starts with `[`, so the heading ends the
//! look's section and nothing ends the set but the text's end. vtium-config
//! writes the text ([`with_set`]), and vtium and the use cases' stand-in
//! console read it ([`split`]).
//!
//! References:
//! - The UI spec's fonts and looks page, the task "How do I switch my console to a font I name?", step 4 (<https://github.com/vtium/vtium-config/blob/main/docs/design-notes/vtium-config/ui-spec/fonts-and-looks.md>): the console draws the look at once when the person presses u, though the pick made the look's font set in the draft.
//! - The UI spec's rules on every screen, rule 4 (<https://github.com/vtium/vtium-config/blob/main/docs/design-notes/vtium-config/ui-spec/every-screen.md>): Use asks through the terminal with OSC 50's trial form.

/// The heading's word: `[font-set NAME]`.
const HEADING: &str = "font-set";

/// A font set that the text of a trial carries: its name and its lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carried<'a> {
    pub name: &'a str,
    pub text: &'a str,
}

/// The name the line `line` heads a carried font set with, where it is a
/// `[font-set NAME]` heading.
fn heading(line: &str) -> Option<&str> {
    let inner = line.trim().strip_prefix('[')?.strip_suffix(']')?;
    let rest = inner.trim().strip_prefix(HEADING)?;
    (rest.is_empty() || rest.starts_with([' ', '\t'])).then(|| rest.trim())
}

/// Whether `line` starts a section: its first character that is not a
/// blank is `[`.
fn opens(line: &str) -> bool {
    line.trim_start().starts_with('[')
}

/// The text of a trial whose look's section is `look`, carrying the font
/// set `name` whose lines are `set`; `None` where `set` holds a line that
/// starts with `[`, which would read as a section's heading.
pub fn with_set(look: &str, name: &str, set: &str) -> Option<String> {
    if set.lines().any(opens) {
        return None;
    }
    let mut out = look.to_owned();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&format!("[{HEADING} {name}]\n")); // not on screen: the trial's heading of a font set
    out.push_str(set);
    if !set.is_empty() && !set.ends_with('\n') {
        out.push('\n');
    }
    Some(out)
}

/// The look's text of the trial text `text`, and the font set it carries,
/// where it carries one. `None` where a heading names no font set or the
/// set holds a second line that starts with `[`.
pub fn split(text: &str) -> Option<(&str, Option<Carried<'_>>)> {
    let mut at = 0_usize;
    for line in text.split_inclusive('\n') {
        if let Some(name) = heading(line) {
            let look = text.get(..at)?;
            let set = text.get(at.checked_add(line.len())?..)?;
            if name.is_empty() || set.lines().any(opens) {
                return None;
            }
            return Some((look, Some(Carried { name, text: set })));
        }
        at = at.checked_add(line.len())?;
    }
    Some((text, None))
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    const LOOK: &str = "version = 1\n[look big]\nfont-name = wide\n";

    // The text a client writes reads back as the look's text and the set
    // it carries, and a text with no heading carries no set.
    #[test]
    fn a_carried_set_reads_back_as_written() {
        let text = with_set(LOOK, "wide", "source=font:Wide\nlayer=unifont\n").unwrap();
        assert_eq!(
            text,
            "version = 1\n[look big]\nfont-name = wide\n[font-set wide]\nsource=font:Wide\nlayer=unifont\n"
        );
        let (look, set) = split(&text).unwrap();
        assert_eq!(look, LOOK);
        assert_eq!(
            set,
            Some(Carried {
                name: "wide",
                text: "source=font:Wide\nlayer=unifont\n"
            })
        );
        assert_eq!(split(LOOK), Some((LOOK, None)));
        let unended = with_set("[look big]", "w", "source=font:W").unwrap();
        assert_eq!(unended, "[look big]\n[font-set w]\nsource=font:W\n");
    }

    // A set that holds a line starting with `[` is not carried, since it
    // would read as a section; a heading with no name, and a second
    // section after the set, make a text no trial takes.
    #[test]
    fn a_set_holds_no_section() {
        assert_eq!(with_set(LOOK, "w", "source=font:W\n [look x]\n"), None);
        assert_eq!(split("[look big]\n[font-set ]\nsource=font:W\n"), None);
        assert_eq!(split("[look big]\n[font-set]\nsource=font:W\n"), None);
        assert_eq!(
            split("[look big]\n[font-set w]\nsource=font:W\n[look x]\n"),
            None
        );
        assert_eq!(
            split("[look big]\n[font-setw]\n"),
            Some(("[look big]\n[font-setw]\n", None)),
            "no heading: the look's reader refuses the line"
        );
    }
}
