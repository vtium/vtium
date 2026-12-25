//! The command line of the font helper's own program, `vtium-font-helper`,
//! which the console and vtium-config start: where the helper finds kbd's
//! fonts, the outline fonts, vconsole.conf and the kernel's command line,
//! the console's locale, and whether its sandbox is on.
//!
//! References:
//! - ADR-1200 D15, "A setting turns the sandbox off": `--sandbox off`
//!   carries the setting `helper-sandbox=off`.
//! - ADR-1200 D25: `--font-dir` names the outline font folders.

use std::ffi::OsString;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;

use super::engine::Paths;
use super::wire::failed;
use super::words;

/// What the command line asks of the helper: where it reads, and whether
/// its sandbox is on.
#[derive(Debug, PartialEq, Eq)]
pub struct Asked {
    pub paths: Paths,
    pub sandboxed: bool,
    /// The number the client offers with a leading `--protocol`.
    pub protocol: Option<u32>,
}

/// Reads `args`, the program's arguments after its name: each option
/// followed by its value, `--kbd-dir` and `--font-dir` as often as needed,
/// in place of the build's lists, the others once, the last one given
/// counting. Give `--protocol` only once, first, with a decimal number
/// from 1 through 4294967295. Anything else is refused, with why.
pub fn parse(args: &[OsString]) -> Result<Asked, String> {
    let mut paths = Paths::default();
    let (mut kbd_dirs, mut font_dirs) = (Vec::new(), Vec::new());
    let mut sandboxed = true;
    let mut it = args.iter().peekable();
    let text = |a: &OsString| {
        a.to_str()
            .map(str::to_owned)
            .ok_or_else(|| words::not_utf8(&a.to_string_lossy()))
    };
    let protocol = if it.next_if(|arg| *arg == "--protocol").is_some() {
        let number = it.next().ok_or_else(|| words::needs_value("--protocol"))?;
        Some(
            number
                .to_str()
                .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|s| s.parse().ok())
                .filter(|&n| n != 0)
                .ok_or(words::PROTOCOL_NUMBER)?,
        )
    } else {
        None
    };
    while let Some(arg) = it.next() {
        let arg = text(arg)?;
        if arg == "--protocol" {
            return Err(words::PROTOCOL_FIRST.to_owned());
        }
        if !arg.starts_with("--") {
            return Err(words::takes_no_argument(&arg));
        }
        const OPTIONS: [&str; 6] = [
            "--kbd-dir",
            "--font-dir",
            "--vconsole-conf",
            "--kernel-cmdline",
            "--locale",
            "--sandbox",
        ];
        if !OPTIONS.contains(&arg.as_str()) {
            return Err(words::unknown_option(&arg));
        }
        let value = it
            .next()
            .ok_or_else(|| words::needs_value(&arg))
            .and_then(text);
        match arg.as_str() {
            "--kbd-dir" => kbd_dirs.push(PathBuf::from(value?)),
            "--font-dir" => font_dirs.push(PathBuf::from(value?)),
            "--vconsole-conf" => paths.vconsole_conf = PathBuf::from(value?),
            "--kernel-cmdline" => paths.kernel_cmdline = PathBuf::from(value?),
            "--locale" => paths.locale = value?,
            "--sandbox" => {
                sandboxed = match value?.as_str() {
                    "on" => true,
                    "off" => false,
                    other => return Err(words::sandbox_on_or_off(other)),
                }
            }
            other => return Err(words::unknown_option(other)),
        }
    }
    if !kbd_dirs.is_empty() {
        paths.kbd_dirs = kbd_dirs;
    }
    if !font_dirs.is_empty() {
        paths.font_dirs = font_dirs;
    }
    Ok(Asked {
        paths,
        sandboxed,
        protocol,
    })
}

/// The font helper's program: marks every descriptor it inherited
/// close-on-exec, reads `args`, then runs the helper under its sandbox
/// ([`super::command`]) until it is idle, and returns its exit status. A
/// descriptor inherited without close-on-exec would reach the helper's own
/// start again, which sheds what it inherited ([`super::SHED_VAR`]), so
/// each is marked before anything else runs. A failure there ends the
/// helper with status 1, and a command line it refuses with status 2, each
/// before it reads any request: why goes to standard error, and as a
/// failed frame to standard output, which the console reads and logs,
/// unless standard output is a terminal, where a person reads standard
/// error alone. A different protocol ends the helper with status 0 after
/// the greeting. Only the greeting tells the client whether the numbers
/// match. The exit status says nothing about that.
pub fn run(args: &[OsString]) -> u8 {
    let refused = |why: &str, status: u8| {
        let _ = writeln!(std::io::stderr(), "{why}");
        let mut out = std::io::stdout().lock();
        if !out.is_terminal() {
            let _ = failed(&mut out, why);
        }
        status
    };
    if let Err(e) = vtium_platform::cloexec_above_stdio() {
        return refused(&words::cannot_mark_inherited(&e), 1);
    }
    match parse(args) {
        Ok(asked) => match asked.protocol {
            Some(n) => super::sandbox::start(&asked.paths, asked.sandboxed, Some(n)),
            None => super::command(&asked.paths, asked.sandboxed),
        },
        Err(why) => refused(&why, 2),
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    // The console starts the helper with no option, or with the options
    // `font-paths`, `helper-sandbox=off` and its locale give, and each
    // reaches the helper's paths and its sandbox.
    #[test]
    fn the_console_s_options_reach_the_helper() {
        assert_eq!(
            parse(&[]).unwrap(),
            Asked {
                paths: Paths::default(),
                sandboxed: true,
                protocol: None,
            }
        );
        let asked = parse(&args(&[
            "--font-dir",
            "/a",
            "--font-dir",
            "/b",
            "--kbd-dir",
            "/k",
            "--vconsole-conf",
            "/v",
            "--kernel-cmdline",
            "/c",
            "--locale",
            "ja_JP.UTF-8",
            "--sandbox",
            "off",
        ]))
        .unwrap();
        assert_eq!(
            asked.paths,
            Paths {
                kbd_dirs: vec![PathBuf::from("/k")],
                font_dirs: vec![PathBuf::from("/a"), PathBuf::from("/b")],
                vconsole_conf: PathBuf::from("/v"),
                kernel_cmdline: PathBuf::from("/c"),
                locale: "ja_JP.UTF-8".to_owned(),
            }
        );
        assert!(!asked.sandboxed);
        assert!(parse(&args(&["--sandbox", "on"])).unwrap().sandboxed);
    }

    // Each command line the helper refuses says why, and no refusal turns
    // the sandbox off: `serve`, the word vtium-config's binary took, is an
    // argument the helper's own program refuses.
    #[test]
    fn a_wrong_command_line_is_refused_with_why() {
        for (list, why) in [
            (&["serve"][..], words::takes_no_argument("serve")),
            (
                &["--sandbox", "maybe"][..],
                words::sandbox_on_or_off("maybe"),
            ),
            (&["--sandbox"][..], words::needs_value("--sandbox")),
            (
                &["--font-dir=/a"][..],
                words::unknown_option("--font-dir=/a"),
            ),
            (&["--locale"][..], words::needs_value("--locale")),
            (&["--bogus", "x"][..], words::unknown_option("--bogus")),
        ] {
            assert_eq!(parse(&args(list)), Err(why), "{list:?}");
        }
        use std::os::unix::ffi::OsStringExt;
        let bad = OsString::from_vec(vec![b'-', b'-', 0xff]);
        assert_eq!(parse(&[bad]), Err(words::not_utf8("--\u{fffd}")));
    }
}
