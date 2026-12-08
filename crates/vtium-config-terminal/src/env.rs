//! What the environment says of the terminal: `TERM`, `COLORTERM` and
//! `NO_COLOR`. These are the rules the banner and the TUI's colors have
//! always followed, in one place, so that the probe, the banner and the
//! TUI read the terminal's name and its colors the same way.
//!
//! An empty variable counts as unset, as `NO_COLOR`'s own rule says of
//! `NO_COLOR`.
//!
//! References:
//! - ADR-1407 D4: color is a switch of its own, and a monochrome name
//!   means no color.
//! - ADR-1407 D6: the color rules of the banner and of the TUI move into
//!   this crate.
//! - ADR-1206 D10: a non-empty `NO_COLOR` turns the TUI's color off.

/// The colors a terminal draws, by what the environment says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    /// `COLORTERM=truecolor` or `24bit`, or a `TERM` ending `-direct`.
    TrueColor,
    /// A `TERM` naming `256color`.
    Indexed256,
    /// `TERM=linux`, and any other color terminal: the 16 ANSI colors.
    Ansi16,
}

/// The variables that describe the terminal, read once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env {
    term: Option<String>,
    colorterm: Option<String>,
    no_color: bool,
}

impl Env {
    /// The variables as `var` gives each by its name.
    pub fn from_fn(var: &dyn Fn(&str) -> Option<String>) -> Env {
        let set = |name: &str| var(name).filter(|v| !v.is_empty());
        Env {
            term: set("TERM"),
            colorterm: set("COLORTERM"),
            no_color: set("NO_COLOR").is_some(),
        }
    }

    /// The process's own variables. A value that is not UTF-8 is read
    /// with its bad bytes replaced, which no rule here matches.
    pub fn current() -> Env {
        Env::from_fn(&|name| std::env::var_os(name).map(|v| v.to_string_lossy().into_owned()))
    }

    /// Whether `NO_COLOR` is set, which turns color off and keeps every
    /// other attribute.
    pub fn no_color(&self) -> bool {
        self.no_color
    }

    /// Whether `TERM` names a terminal at all: set, and not `dumb`.
    pub fn names_a_terminal(&self) -> bool {
        self.term.as_deref().is_some_and(|t| t != "dumb")
    }

    /// Whether `TERM` names the kernel's own console, `linux` or one of
    /// its `linux-*` forms.
    pub fn kernel_console(&self) -> bool {
        self.term
            .as_deref()
            .is_some_and(|t| t == "linux" || t.starts_with("linux-"))
    }

    /// Whether `TERM` names a monochrome terminal: a VT by its number,
    /// such as `vt220`, or a terminfo name's monochrome form, ending `-m`
    /// or `-mono`.
    fn monochrome(&self) -> bool {
        self.term.as_deref().is_some_and(|t| {
            let vt = t
                .strip_prefix("vt")
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
            vt || t.ends_with("-m") || t.ends_with("-mono")
        })
    }

    /// The colors the environment says the terminal draws, or `None` for
    /// no color: under `NO_COLOR`, with `TERM` unset or `dumb`, and with
    /// a monochrome `TERM`.
    pub fn depth(&self) -> Option<Depth> {
        if self.no_color || !self.names_a_terminal() || self.monochrome() {
            return None;
        }
        let term = self.term.as_deref().unwrap_or_default();
        let truecolor = self
            .colorterm
            .as_deref()
            .is_some_and(|c| c == "truecolor" || c == "24bit");
        Some(if self.kernel_console() {
            Depth::Ansi16
        } else if truecolor || term.ends_with("-direct") {
            Depth::TrueColor
        } else if term.contains("256color") {
            Depth::Indexed256
        } else {
            Depth::Ansi16
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(vars: &[(&str, &str)]) -> Env {
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        Env::from_fn(&|name| vars.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()))
    }

    #[test]
    fn the_depth_follows_term_and_colorterm() {
        let depth = |vars: &[(&str, &str)]| env(vars).depth();
        assert_eq!(depth(&[("TERM", "xterm")]), Some(Depth::Ansi16));
        assert_eq!(
            depth(&[("TERM", "xterm-256color")]),
            Some(Depth::Indexed256)
        );
        assert_eq!(depth(&[("TERM", "xterm-direct")]), Some(Depth::TrueColor));
        let truecolor = [("TERM", "xterm-256color"), ("COLORTERM", "24bit")];
        assert_eq!(depth(&truecolor), Some(Depth::TrueColor));
        let linux = [("TERM", "linux"), ("COLORTERM", "truecolor")];
        assert_eq!(depth(&linux), Some(Depth::Ansi16));
        for none in [
            &[][..],
            &[("TERM", "")],
            &[("TERM", "dumb")],
            &[("TERM", "vt220")],
            &[("TERM", "xterm-mono")],
            &[("TERM", "wy50-m")],
            &[("TERM", "xterm"), ("NO_COLOR", "1")],
        ] {
            assert_eq!(depth(none), None, "{none:?}");
        }
        // an empty NO_COLOR is unset, and vtium's own name is no VT number
        assert_eq!(
            depth(&[("TERM", "xterm"), ("NO_COLOR", "")]),
            Some(Depth::Ansi16)
        );
        assert_eq!(depth(&[("TERM", "vtium")]), Some(Depth::Ansi16));
    }

    #[test]
    fn term_names_a_terminal_unless_unset_empty_or_dumb() {
        assert!(env(&[("TERM", "vt100")]).names_a_terminal());
        assert!(!env(&[("TERM", "dumb")]).names_a_terminal());
        assert!(!env(&[("TERM", "")]).names_a_terminal());
        assert!(!env(&[]).names_a_terminal());
        assert!(env(&[("TERM", "linux-16color")]).kernel_console());
        assert!(!env(&[("TERM", "linuxish")]).kernel_console());
    }
}
