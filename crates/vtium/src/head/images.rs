//! Pictures in each console (ADR-1100 D5, D7, D9, D10, D11).
//!
//! Six keys set how a console takes pictures ([`Settings`]). Every build
//! reads them, so one vtium.conf serves every build; a build without the
//! `images` feature then draws no picture, and the rest of this module is
//! not built.
//!
//! In a build with `images`, each console's terminal gets the sixel and
//! kitty graphics handlers when it is made (`install`). At each turn of
//! the loop the head gives each of its consoles what the head's state
//! decides:
//!
//! - **The budget.** `image-storage-limit`, or under `auto` four frames
//!   of the head's displays, which the head works out again whenever a
//!   display joins or leaves it or changes size.
//! - **The offering rule.** A head switches sixel and kitty graphics on
//!   while the protocol's key is on and every display of the head draws
//!   pictures, so a program is never offered a protocol that one of the
//!   displays showing it cannot draw. A head with no display yet switches
//!   them on. vtium-term offers a protocol switched on only while
//!   the budget is above 0, so a budget of 0 turns both off.
//! - **The cell size** the console's pictures are placed in: the shown
//!   console's is the head's cell, and a hidden console keeps its own,
//!   since only the shown console draws in the head's font.
//!
//! Each of these is a host event: the head gives it between two input
//! calls, so what a console's store holds follows from its bytes and its
//! host events in order (ADR-1100 D5).
//!
//! **The image helper.** Each console's session keeps its picture store
//! and talks to its own image helper, through the store and exchange in
//! `crate::term::Pictures`. The head reaches them only through values:
//! at each image turn it answers a session's `PictureRequest` for its
//! helper with a host that `Helpers` makes, and gives the session an
//! `Offer` of the budget, the protocols and the cell size. While the
//! session's request to its helper is out, the head's loop watches the
//! helper's socket, so the loop wakes when the reply arrives. The session
//! logs the notes its image handlers leave.
//!
//! **The login picture.** The head asks its own image helper for the login
//! picture (`Login`) and gives the made picture to each console whose
//! session's program is about to start, as a `PictureInput`.
//!
//! [`crate::app::App`] opens the program `image-helper` names once at
//! start and makes each console's host from it
//! (`App::set_image_helpers` puts a test's stand-in in its
//! place).

use crate::config::{Config, keys};

/// The image helper's program vtium is built with, `image-helper`'s
/// default, set at build time with `VTIUM_IMAGE`: the key table's, as
/// vtium-platform's `image_helper::PROGRAM` is, which a test holds equal
/// to this.
pub const PROGRAM: &str = vtium_settings::keys::IMAGE_PROGRAM;

/// What the image keys give (ADR-1100 D11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// `image-storage-limit` in bytes; `None` for `auto`.
    pub limit: Option<u64>,
    /// `max-graphic-size`, the largest picture each side.
    pub graphic: (u32, u32),
    /// `num-color-registers`.
    pub registers: u32,
    /// `private-color-registers`.
    pub private_registers: bool,
    /// `sixel`.
    pub sixel: bool,
    /// `kitty-graphics`.
    pub kitty: bool,
}

/// `max-graphic-size`'s default.
const GRAPHIC_DEFAULT: (u32, u32) = (10_000, 10_000);

/// `num-color-registers`' default.
const REGISTERS_DEFAULT: u32 = 1024;

impl Settings {
    /// The image keys `config` sets.
    pub fn read(config: &Config) -> Settings {
        Settings {
            limit: config.number(&keys::IMAGE_STORAGE_LIMIT),
            graphic: config
                .size(&keys::MAX_GRAPHIC_SIZE)
                .unwrap_or(GRAPHIC_DEFAULT),
            registers: config
                .number(&keys::NUM_COLOR_REGISTERS)
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(REGISTERS_DEFAULT),
            private_registers: config.switch(&keys::PRIVATE_COLOR_REGISTERS),
            sixel: config.switch(&keys::SIXEL),
            kitty: config.switch(&keys::KITTY_GRAPHICS),
        }
    }
}

/// The program `config`'s `image-helper` names. Every build reads the key,
/// as it reads the other image keys; a build without images starts no
/// helper (ADR-1101 D1).
pub fn program(config: &Config) -> std::path::PathBuf {
    std::path::PathBuf::from(config.text(&keys::IMAGE_HELPER).unwrap_or(PROGRAM))
}

#[cfg(feature = "images")]
pub use built::*;

#[cfg(feature = "images")]
mod login;
#[cfg(feature = "images")]
pub use login::LOGIN_IMAGE_PIXELS_MAX;
#[cfg(feature = "images")]
pub(crate) use login::{DENIED as LOGIN_IMAGE_DENIED, Login, unusable as login_image_unusable};

/// Logs, in a build without image support, that it ignores the login
/// picture `config` names: such a build carries no picture code, and
/// still reads the keys, so one vtium.conf serves every build. It reads
/// the picture's fit, rows, position and scale as well and ignores them, as a
/// build with images reads them for each head.
///
/// References:
/// - ADR-1100 D17: the line a build without image support logs.
#[cfg(not(feature = "images"))]
pub(crate) fn login_unsupported(config: &Config) {
    let _ignored = (
        config.text(&keys::LOGIN_IMAGE_FIT),
        config.number(&keys::LOGIN_IMAGE_ROWS),
        config.text(&keys::LOGIN_IMAGE_POSITION),
        config.number(&keys::LOGIN_IMAGE_SCALE),
    );
    if config.text(&keys::LOGIN_IMAGE).is_some() {
        log::warn!(
            target: "image",
            "This build of vtium cannot show pictures, so it ignores login-image."
        );
    }
}

#[cfg(feature = "images")]
mod built {
    use std::ffi::OsString;
    use std::os::fd::OwnedFd;
    use std::path::PathBuf;
    use std::rc::Rc;

    use vtium_image::{Iterm2, Kitty, Limits, Sixel, Switches};
    use vtium_platform::calloop::generic::Generic;
    use vtium_platform::calloop::{Interest, LoopHandle, Mode, PostAction, RegistrationToken};
    use vtium_platform::image_helper::{ImageHost, Program};
    use vtium_term::{ImageString, Terminal};

    use super::Settings;
    use crate::app::App;
    pub use crate::term::{Helper, REPLY_TIMEOUT};

    /// What a host is made for: the pictures of the console with this id,
    /// or the head's login picture, which is decoded before any of the
    /// head's sessions opens.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Host {
        Console(u64),
        LoginPicture,
    }

    /// What makes a host, once for each console and once for the login
    /// picture, given the name of the head and what the host is for. Under
    /// the privilege split vtium's root process starts the helpers, and it
    /// needs the console to choose their account. It starts the login
    /// picture's helper as the pre-login account, since no session of the
    /// head has opened yet.
    ///
    /// References:
    /// - ADR-1400 D4, "What the broker does": the broker starts each image
    ///   helper for a console and chooses its user.
    /// - ADR-1400 D4, the note of 2026-11-25 on the login picture: the
    ///   broker starts the login picture's helper itself.
    pub type Helpers = Rc<dyn Fn(&str, Host) -> Box<dyn Helper>>;

    /// What makes the host of one console: [`Helpers`] given that console.
    pub(crate) type Make<'a> = &'a dyn Fn() -> Box<dyn Helper>;

    /// What makes the host of console `id` of head `head`, from `helpers`.
    pub(crate) fn console_host<'a>(
        helpers: Option<&'a Helpers>,
        head: &'a str,
        id: u64,
    ) -> Option<impl Fn() -> Box<dyn Helper> + 'a> {
        helpers.map(move |make| move || make(head, Host::Console(id)))
    }

    /// What makes the host of head `head`'s login picture, from `helpers`.
    pub(crate) fn login_host<'a>(
        helpers: Option<&'a Helpers>,
        head: &'a str,
    ) -> Option<impl Fn() -> Box<dyn Helper> + 'a> {
        helpers.map(move |make| move || make(head, Host::LoginPicture))
    }

    /// What makes each console's [`ImageHost`]: from the program that
    /// `config`'s `image-helper` names, opened and checked here, once, so
    /// every helper starts from the file vtium opened at start, and with
    /// vtium's own `TMPDIR` in `env`, where a temporary file may also lie.
    /// A program vtium refuses is logged here, once, and every host then
    /// answers as with no helper. Each host is made alike for every
    /// console, so the head's name and the console's id go unread.
    ///
    /// References:
    /// - ADR-1101 D1: the program opened once at start.
    /// - ADR-1101 D3 and D5: the helper's `TMPDIR`.
    pub fn hosts(config: &crate::config::Config, env: &[(OsString, OsString)]) -> Helpers {
        let program = match opened(config) {
            Ok(program) => Some(program),
            Err(why) => {
                log::warn!(
                    "{why}; files, shared memory, PNG and zlib pictures are answered as with no helper"
                );
                None
            }
        };
        let tmpdir = tmpdir(env);
        Rc::new(move |_, _| Box::new(ImageHost::new(program.clone(), tmpdir.clone())))
    }

    /// The program `config`'s `image-helper` names, opened, its helpers
    /// told to install no seccomp filter and their workers to enter no
    /// landlock domain under the setting `helper-sandbox=off`; why vtium
    /// refuses the program otherwise.
    ///
    /// References:
    /// - ADR-1101 D9, "The sandbox setting": what the helper and its
    ///   workers leave out under the setting.
    fn opened(config: &crate::config::Config) -> Result<Program, String> {
        Program::open(&super::program(config))
            .map(|program| program.sandboxed(crate::helper::sandbox_on(config)))
    }

    /// vtium's `TMPDIR` in `env`, when it is an absolute path: the
    /// helper's temporary-file rule compares it with resolved paths.
    pub fn tmpdir(env: &[(OsString, OsString)]) -> Option<PathBuf> {
        env.iter()
            .rev()
            .find(|(k, _)| k == "TMPDIR")
            .map(|(_, v)| PathBuf::from(v))
            .filter(|p| p.is_absolute())
    }

    /// The handlers a console's terminal takes pictures through, and the
    /// limits `settings` give them. The budget and the switches come at
    /// the head's next image turn: until then the store holds nothing, so
    /// nothing is offered.
    pub(crate) fn install(terminal: &mut Terminal, settings: &Settings) {
        terminal.set_image_handler(ImageString::Sixel, Some(Box::new(Sixel::default())));
        terminal.set_image_handler(ImageString::Kitty, Some(Box::new(Kitty::default())));
        terminal.set_image_handler(ImageString::Iterm2, Some(Box::new(Iterm2::default())));
        terminal.set_image_limits(limits(settings));
        terminal.set_image_helper(false);
    }

    /// The largest picture and the color registers `settings` give a
    /// console's terminal.
    pub(crate) fn limits(settings: &Settings) -> Limits {
        Limits {
            graphic: settings.graphic,
            registers: settings.registers,
            private_registers: settings.private_registers,
        }
    }

    /// The budget and switches `settings` give a head whose displays are
    /// `sizes` in pixels and which `draw` pictures, every one of them
    /// (ADR-1100 D5, D10). vtium-term offers no protocol while the budget
    /// is 0, whatever its switch says. The iTerm2 switch waits for each
    /// console's helper ([`crate::term::iterm2`]).
    pub(crate) fn offer(
        settings: &Settings,
        sizes: impl IntoIterator<Item = (u32, u32)>,
        draw: bool,
    ) -> (u64, Switches) {
        let limit = settings
            .limit
            .unwrap_or_else(|| vtium_image::auto_limit(sizes));
        let switches = Switches {
            sixel: settings.sixel && draw,
            kitty: settings.kitty && draw,
            iterm2: false,
        };
        (limit, switches)
    }

    /// The loop watching a host's socket while a request is out, so the
    /// loop wakes when the reply arrives (ADR-1101 D7). Dropping it takes
    /// the descriptor out of the loop.
    pub(crate) struct Watch {
        handle: LoopHandle<'static, App>,
        token: RegistrationToken,
    }

    impl Watch {
        /// Watches `fd` in the loop behind `handle`, level-triggered, so
        /// the loop wakes for as long as there is something to read; the
        /// turn after the wake reads it. `None`, logged, when the loop
        /// cannot take it: the reply then waits for the next wake.
        pub(crate) fn new(fd: OwnedFd, handle: &LoopHandle<'static, App>) -> Option<Watch> {
            let source = Generic::new(fd, Interest::READ, Mode::Level);
            match handle.insert_source(source, |_, _, _: &mut App| Ok(PostAction::Continue)) {
                Ok(token) => Some(Watch {
                    handle: handle.clone(),
                    token,
                }),
                Err(e) => {
                    log::warn!(
                        "cannot watch the image helper's socket ({}); its reply waits for the loop's next wake",
                        e.error
                    );
                    None
                }
            }
        }
    }

    impl Drop for Watch {
        fn drop(&mut self) {
            self.handle.remove(self.token);
        }
    }

    /// One console's pictures, as its session keeps them: the head's loop
    /// gives each a [`Watch`] on its image helper's socket while a request
    /// is out.
    pub(crate) type Pictures = crate::term::Pictures<Watch>;

    /// Keeps a line of the login picture's log for the tests to read back.
    #[cfg(test)]
    pub(super) fn keep(level: log::Level, line: String) {
        SAID.with(|s| s.borrow_mut().push((level, line)));
    }

    /// The lines the login picture's log wrote on this thread since the
    /// last call.
    #[cfg(test)]
    pub(super) fn said_lines() -> Vec<String> {
        SAID.with(|s| std::mem::take(&mut *s.borrow_mut()))
            .into_iter()
            .map(|(_, line)| line)
            .collect()
    }

    #[cfg(test)]
    thread_local! {
        /// The lines the image log wrote on this thread, with their level.
        static SAID: std::cell::RefCell<Vec<(log::Level, String)>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::term::iterm2;

        fn settings() -> Settings {
            Settings {
                limit: None,
                graphic: (10_000, 10_000),
                registers: 1024,
                private_registers: true,
                sixel: true,
                kitty: true,
            }
        }

        // The setting helper-sandbox=off reaches each image helper as
        // `--sandbox=off`: hosts() opens the program that image-helper
        // names and adds the option itself, so app.rs passes only the
        // config. With the setting on or unset the helper starts with no
        // option, and sandboxes itself in full.
        //
        // References:
        // - ADR-1200 D15, "A setting turns the sandbox off": vtium tells
        //   each helper on its command line.
        // - ADR-1101 D9, "The sandbox setting".
        #[test]
        #[expect(clippy::unwrap_used, reason = "a test fails by panicking")]
        fn helper_sandbox_off_reaches_the_image_helper_on_its_command_line() {
            let dir = crate::scratch::Scratch::new("image-helper-sandbox");
            let helper = dir.join("vtium-image");
            vtium_testscript::executable(&helper, "#!/bin/sh\nexit 0\n");
            let config = |args: &[&str]| {
                let args: Vec<OsString> = args.iter().map(Into::into).collect();
                crate::config::load(&args, &mut |_: &std::path::Path| Ok(None)).config
            };
            let named = format!("--image-helper={}", helper.display());
            let off = opened(&config(&[&named, "--helper-sandbox=off"])).unwrap();
            assert_eq!(off.path(), helper);
            assert_eq!(off.args(), ["--sandbox=off"]);
            for args in [
                vec![named.as_str(), "--helper-sandbox=on"],
                vec![named.as_str()],
            ] {
                let on = opened(&config(&args)).unwrap();
                assert!(on.args().is_empty(), "{args:?}: {:?}", on.args());
            }
        }

        #[test]
        fn auto_is_four_frames_of_the_heads_displays_within_its_floor_and_cap() {
            let (limit, on) = offer(&settings(), [(1920, 1080)], true);
            assert_eq!(limit, 1920 * 1080 * 4 * 4);
            assert!(on.sixel && on.kitty && !on.iterm2);
            let (limit, _) = offer(&settings(), [(1920, 1080), (1920, 1080)], true);
            assert_eq!(limit, 2 * 1920 * 1080 * 4 * 4);
            let (limit, _) = offer(&settings(), [], true);
            assert_eq!(limit, vtium_image::AUTO_FLOOR);
            let (limit, _) = offer(&settings(), [(7680, 4320); 4], true);
            assert_eq!(limit, vtium_image::AUTO_CAP);
        }

        // covers: image.iterm2
        #[test]
        fn iterm2_is_on_while_sixel_is_offered_and_a_helper_can_start() {
            let all = Switches {
                sixel: true,
                kitty: true,
                iterm2: false,
            };
            assert!(iterm2(all, 1 << 20, true).iterm2);
            assert_eq!(
                iterm2(all, 1 << 20, true),
                Switches {
                    iterm2: true,
                    ..all
                }
            );
            assert!(!iterm2(all, 1 << 20, false).iterm2, "no helper");
            assert!(!iterm2(all, 0, true).iterm2, "a budget of 0");
            let no_sixel = Switches {
                sixel: false,
                ..all
            };
            assert!(!iterm2(no_sixel, 1 << 20, true).iterm2, "sixel off");
            let on = Switches {
                iterm2: true,
                ..all
            };
            assert!(!iterm2(on, 1 << 20, false).iterm2, "it goes off again");
        }

        #[test]
        fn a_consoles_terminal_takes_pictures_through_three_handlers() {
            let mut terminal = Terminal::new(8, 4, 0);
            install(&mut terminal, &settings());
            let installed = |which, is: fn(&dyn core::any::Any) -> bool| {
                terminal
                    .image_handler(which)
                    .is_some_and(|h| is(h.as_any()))
            };
            assert!(installed(ImageString::Sixel, |h| h.is::<Sixel>()));
            assert!(installed(ImageString::Kitty, |h| h.is::<Kitty>()));
            assert!(installed(ImageString::Iterm2, |h| h.is::<Iterm2>()));
        }

        #[test]
        fn a_head_switches_nothing_on_with_a_display_that_draws_no_picture() {
            let set = |limit| Settings {
                limit: Some(limit),
                ..settings()
            };
            let off = Switches {
                sixel: false,
                kitty: false,
                iterm2: false,
            };
            assert_eq!(offer(&set(1 << 20), [(640, 480)], false), (1 << 20, off));
            let (_, on) = offer(&set(1 << 20), [(640, 480)], true);
            assert!(on.sixel && on.kitty);
            let sixel_only = Settings {
                kitty: false,
                ..set(1 << 20)
            };
            let (_, on) = offer(&sixel_only, [(640, 480)], true);
            assert!(on.sixel && !on.kitty);
        }
    }
}
