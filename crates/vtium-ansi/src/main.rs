#![forbid(unsafe_code)]
//! Read one picture at a time. A file never supplies terminal commands.

mod view;
mod words;
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use vtium_ansi::{FILE_MAX, Picture, WIDTH_MAX};

#[derive(Default)]
struct Options {
    print: bool,
    ice: bool,
    verbose: bool,
    width: usize,
    font: Option<String>,
    files: Vec<PathBuf>,
}

impl Options {
    fn parse() -> Option<Self> {
        let mut opts = Self {
            width: 80,
            ..Self::default()
        };
        let mut args = std::env::args_os().skip(1);
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--print") => opts.print = true,
                Some("--ice") => opts.ice = true,
                Some("--verbose") => opts.verbose = true,
                Some("--width") => {
                    opts.width = args.next()?.to_str()?.parse().ok()?;
                    if !(1..=WIDTH_MAX).contains(&opts.width) {
                        return None;
                    }
                }
                Some("--font") => {
                    let name = args.next()?.into_string().ok()?;
                    if !valid_name(&name) {
                        return None;
                    }
                    opts.font = Some(name);
                }
                Some("--") => {
                    opts.files.extend(args.map(PathBuf::from));
                    break;
                }
                Some(s) if s.starts_with('-') => return None,
                _ => opts.files.push(arg.into()),
            }
        }
        (!opts.files.is_empty()).then_some(opts)
    }

    fn read(&self, path: &Path) -> io::Result<Picture> {
        // During navigation the terminal is raw and signals wait for the
        // key loop. Opening a pipe must not wait for a writer here.
        let mut options = std::fs::File::options();
        if !self.print {
            let flags = rustix::fs::OFlags::NONBLOCK | rustix::fs::OFlags::NOCTTY;
            options.custom_flags(flags.bits() as i32);
        }
        let file = options.read(true).open(path)?;
        if !self.print && !file.metadata()?.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                words::REGULAR_FILE,
            ));
        }
        let mut bytes = Vec::new();
        file.take((FILE_MAX + 1) as u64).read_to_end(&mut bytes)?;
        Picture::parse(&bytes, self.width, self.ice)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, words::TOO_LARGE))
    }

    fn describe(&self, picture: &Picture) -> io::Result<()> {
        let mut err = io::stderr().lock();
        if let Some(field) = picture.malformed {
            writeln!(err, "{}", words::malformed(field))?;
        }
        if picture.truncated() {
            writeln!(err, "{}", words::LIMIT)?;
        }
        if let Some(s) = &picture.sauce
            && self.font.is_none()
            && s.font_set().is_none()
        {
            writeln!(err, "{}", words::unknown(&s.font))?;
        }
        if self.verbose {
            writeln!(err, "{}", words::details(picture))?;
        }
        Ok(())
    }

    fn run(&self) -> io::Result<()> {
        if !self.print {
            return view::run(self);
        }
        let mut out = io::stdout().lock();
        let width = rustix::termios::tcgetwinsize(&out)
            .ok()
            .map(|s| usize::from(s.ws_col))
            .filter(|&n| n > 0)
            .unwrap_or(WIDTH_MAX);
        for path in &self.files {
            let picture = self
                .read(path)
                .map_err(|e| io::Error::new(e.kind(), words::cannot_read(path, &e)))?;
            self.describe(&picture)?;
            for y in 0..picture.height() {
                picture.row(&mut out, y, 0, width)?;
                out.write_all(b"\r\n")?;
            }
        }
        out.flush()
    }
}

fn valid_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
}

fn main() -> ExitCode {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--help" || s == "-h")
    {
        println!("{}", words::USAGE);
        for line in words::HELP {
            println!("{line}");
        }
        return ExitCode::SUCCESS;
    }
    let Some(opts) = Options::parse() else {
        eprintln!("{}", words::USAGE);
        return ExitCode::from(2);
    };
    if let Err(err) = opts.run() {
        // A timed-out terminal may also be the destination for errors.
        if err.kind() != io::ErrorKind::TimedOut || !rustix::termios::isatty(io::stderr()) {
            let _ = writeln!(io::stderr(), "{}", words::failure(&err));
        }
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
