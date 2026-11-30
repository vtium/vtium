//! The words the font helper's own program, `vtium-font-helper`, says when
//! the command line it was started with is wrong. The console logs each
//! one from the helper's failed frame, and a person who runs the program
//! by hand reads it on standard error.

/// The command line named an option that the font helper does not take.
pub fn unknown_option(option: &str) -> String {
    format!(
        "The font helper does not take the option {option}. vtium starts it with --font-dir, --kbd-dir, --vconsole-conf, --kernel-cmdline, --locale and --sandbox."
    )
}

/// The command line ended right after an option that needs a value.
pub fn needs_value(option: &str) -> String {
    format!("The font helper's option {option} needs a value after it.")
}

/// `--sandbox` was given a value other than `on` or `off`.
pub fn sandbox_on_or_off(value: &str) -> String {
    format!("The font helper's option --sandbox takes on or off, not {value}.")
}

/// The command line held an argument that is not an option.
pub fn takes_no_argument(argument: &str) -> String {
    format!(
        "The font helper takes options alone, not the argument {argument}. vtium starts it itself, so running it by hand does nothing useful."
    )
}

/// The command line held an argument that is not UTF-8, shown with each
/// byte that is not UTF-8 replaced by U+FFFD.
pub fn not_utf8(argument: &str) -> String {
    format!("The font helper reads only UTF-8 arguments, and {argument} is not.")
}

/// The helper could not mark the descriptors it inherited close-on-exec,
/// with the system's error `e`.
pub fn cannot_mark_inherited(e: &std::io::Error) -> String {
    format!("The font helper cannot mark the files it inherited close-on-exec: {e}")
}
