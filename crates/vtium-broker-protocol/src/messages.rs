//! The drawer's requests and the broker's orders: what each one asks or
//! tells, the number of each kind, how each is written into a message,
//! and how each is read back, every field checked, together with the
//! answer that tells the drawer a refused request failed.
//!
//! References:
//! - ADR-1400 D4, "The device protocol": the requests and orders, and the checks before the broker acts.

use crate::reload::{KEY_SET_BYTES, KeySet};
use crate::trial::{Candidate, NotTried, TrialAnswer, TrialKind};
use crate::wire::{In, Out};
use crate::words;
use crate::{
    CONF_BYTES_MAX, ConfFile, ConsoleRef, DevicePath, Display, EINVAL, Errno, FONT_GLYPHS_MAX,
    FONT_HEIGHT_MAX, FONT_WIDTH_MAX, Grid, Head, Helper, KernelFont, NAME_MAX, NotApplied,
    PATH_MAX, PowerKey, Refusal, Reloaded, SESSIONS_END_MAX, SIZE, Status, VT_MAX,
};

/// What the drawer asks of the broker. The drawer names each device and
/// each helper by an id it chooses, never 0, and the broker's answer
/// carries the same id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// Open the device at `path`; the broker answers [`Order::Device`].
    OpenDevice { device: u32, path: DevicePath },
    /// Close the device.
    CloseDevice { device: u32 },
    /// Set DRM master on the broker's copy of a card; the broker answers
    /// [`Order::Master`].
    TakeMaster { device: u32 },
    /// Drop DRM master on the broker's copy of a card.
    DropMaster { device: u32 },
    /// The drawer has let its devices go after [`Order::Release`].
    Released,
    /// Switch to VT `vt`, 1 to [`VT_MAX`].
    SwitchVt { vt: u8 },
    /// Put the VT's modes back at the end of a display hand-over.
    RestoreVt,
    /// Open a console's session; the broker answers [`Order::Pty`].
    OpenSession {
        console: ConsoleRef,
        grid: Grid,
        display: Display,
        truecolor: bool,
    },
    /// Hang a console's session up.
    CloseSession { console: ConsoleRef },
    /// Send `SIGWINCH` to the foreground process group of a console's
    /// session.
    Winch { console: ConsoleRef },
    /// Start a helper; the broker answers [`Order::Helper`].
    StartHelper { helper: u32, kind: Helper },
    /// Stop a helper.
    StopHelper { helper: u32 },
    /// Run a power key.
    Power { key: PowerKey },
    /// The drawer runs.
    Ready,
    /// The drawer's answer to [`Order::Reload`]: what its reload did.
    Reloaded(Reloaded),
    /// A head that the drawer's reload kept for its sessions, because the
    /// file removed or renamed it while a session of it runs. The drawer
    /// sends one for each such head just before [`Request::Reloaded`],
    /// whose [`Reloaded::Applied`] counts them.
    SessionsEnd { head: Head },
    /// Start the session process of a console whose session is open; the
    /// broker answers [`Order::SessionProcess`].
    StartSessionProcess { console: ConsoleRef },
    /// The drawer's word on the trial `trial` that [`Order::Trial`] began:
    /// its notice is drawn, a person kept or rejected it, it went back by
    /// itself, or the drawer did not try it.
    TrialAnswer { trial: u32, answer: TrialAnswer },
    /// The next bytes of the state file's text, which the broker gathers
    /// until [`Request::StateEnd`]: at least one and at most
    /// [`STATE_PART_MAX`].
    StatePart { bytes: Vec<u8> },
    /// The state file's text is whole: the broker checks it, adds its own
    /// facts and writes the file.
    StateEnd,
    /// The drawer's answer to [`Order::HeadActive`], the oldest one it has
    /// not answered.
    HeadActive { answer: HeadActive },
    /// The drawer's answer to [`Order::Identify`], the oldest one it has
    /// not answered.
    Identify { answer: Identified },
    /// Ask whether a console can try a look. The drawer chooses a fresh
    /// id so a late answer cannot admit a later trial.
    LookTrial { trial: u32 },
    /// The drawer has finished trying the look or stopped waiting for
    /// permission to try it.
    LookTrialEnd { trial: u32 },
}

/// The most bytes of the state file's text that one
/// [`Request::StatePart`] carries: the message less its kind, its reserved
/// bytes and the length.
pub const STATE_PART_MAX: usize = SIZE - 5;

/// What the drawer did with [`Order::HeadActive`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadActive {
    /// The head is the active head now.
    Ok,
    /// The drawer has no head of that name.
    NoSuchHead,
    /// The head cannot be the active head now.
    Isolated,
}

/// What the drawer did with [`Order::Identify`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Identified {
    /// The drawer labelled at least one display.
    Ok,
    /// The drawer labelled no display, because `osd = off` or `osd =
    /// silent` keeps it from drawing on every display it could label.
    OsdOff,
}

/// What the broker tells the drawer. The four kinds that answer with a
/// descriptor carry one exactly when they succeed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Order {
    /// A device's descriptor, or why the broker did not open it. After
    /// [`Order::Release`], the broker sends one for each input device it
    /// opened anew, and then [`Order::Back`].
    Device {
        device: u32,
        opened: Result<(), Errno>,
    },
    /// Whether master on a card was taken.
    Master { device: u32, taken: bool },
    /// Let the devices go: the VT is switching away.
    Release,
    /// The devices are back, and the new input descriptors have come.
    Back,
    /// A console's session opened, or why the broker did not open it.
    /// `master` says whether the pty's master comes with the order. It
    /// does not where the broker runs a session process for each console,
    /// which then holds the master alone, so the drawer reads no session's
    /// output. A refusal never carries the master.
    Pty {
        console: ConsoleRef,
        opened: Result<(), Errno>,
        master: bool,
    },
    /// A helper's socket, or why the broker did not start it.
    Helper {
        helper: u32,
        started: Result<(), Errno>,
    },
    /// A console's session ended.
    SessionExit { console: ConsoleRef, status: Status },
    /// A helper ended.
    HelperExit { helper: u32, status: Status },
    /// Blank the displays, for `vtium blank`.
    Blank,
    /// Wake the displays, for `vtium wake`.
    Wake,
    /// Stop: the unit is stopping.
    Stop,
    /// The drawer's end of the socket over which the broker relays each
    /// new record of `/dev/kmsg`, one record a message, from which the
    /// drawer reads the kernel's messages.
    Kmsg,
    /// The kernel's font, with the sealed memory file that holds it.
    Font(KernelFont),
    /// An earlier vtium kept this console's session through a restart, and
    /// the broker holds its pty master. The drawer opens the console when
    /// its head starts, and asks for its session as for any other, or
    /// closes the session when the drawer has no place for it. The broker
    /// names every such console once, at the drawer's start, before
    /// [`Order::KeptEnd`].
    Kept { console: ConsoleRef },
    /// The broker has named every console whose session it keeps.
    KeptEnd,
    /// Reload vtium.conf from the bytes in the sealed memory file that
    /// comes with the order, which the broker read and found to apply, and
    /// answer [`Request::Reloaded`].
    Reload(ConfFile),
    /// The drawer's end of the socket to a console's session process, or
    /// why the broker did not start one. The broker sends one in answer to
    /// [`Request::StartSessionProcess`], and one more each time it starts
    /// the session process again after it died, with the end of the new
    /// process's socket.
    SessionProcess {
        console: ConsoleRef,
        started: Result<(), Errno>,
    },
    /// A console's session process died and the broker no longer starts
    /// it again: it died too soon after its start too many times running,
    /// or its next start failed. `status` is its last exit.
    SessionProcessEnd { console: ConsoleRef, status: Status },
    /// Try the candidate whose vtium.conf is in the sealed memory file that
    /// comes with the order, which the broker read and found to apply, show
    /// the countdown's notice, and answer each step of the trial with
    /// [`Request::TrialAnswer`].
    Trial(Candidate),
    /// Go back from the trial that runs to the configuration that ran
    /// before it. A drawer that runs no trial does nothing.
    GoBack,
    /// End the trial that runs with its candidate kept, which vtium-config
    /// has now installed. A drawer that runs no trial does nothing.
    Keep,
    /// Make the head of this name the active head, as the control socket's
    /// `head active` asks; the drawer answers [`Request::HeadActive`].
    HeadActive { head: Head },
    /// Label every lit display with its name and its head's, as the
    /// control socket's `identify` asks; the drawer answers
    /// [`Request::Identify`].
    Identify,
    /// Whether the drawer can try the look. While it does, the broker
    /// refuses reloads and other trials.
    LookTrial { trial: u32, allowed: bool },
}

impl Order {
    /// Whether the order carries a descriptor.
    pub fn carries_descriptor(&self) -> bool {
        match self {
            Order::Device { opened, .. } => opened.is_ok(),
            Order::Pty { opened, master, .. } => opened.is_ok() && *master,
            Order::Helper { started, .. } | Order::SessionProcess { started, .. } => {
                started.is_ok()
            }
            Order::Kmsg | Order::Font(_) | Order::Reload(_) | Order::Trial(_) => true,
            _ => false,
        }
    }
}

// The kinds. The broker's orders start at 0x100, so a request read as an
// order, or an order as a request, is refused as an unknown kind.
const OPEN_DEVICE: u16 = 1;
const CLOSE_DEVICE: u16 = 2;
const TAKE_MASTER: u16 = 3;
const DROP_MASTER: u16 = 4;
const RELEASED: u16 = 5;
const SWITCH_VT: u16 = 6;
const RESTORE_VT: u16 = 7;
const OPEN_SESSION: u16 = 8;
const CLOSE_SESSION: u16 = 9;
const WINCH: u16 = 10;
const START_HELPER: u16 = 11;
const STOP_HELPER: u16 = 12;
const POWER: u16 = 13;
const READY: u16 = 14;
const RELOADED: u16 = 15;
const SESSIONS_END: u16 = 16;
const START_SESSION_PROCESS: u16 = 17;
const TRIAL_ANSWER: u16 = 18;
const STATE_PART: u16 = 19;
const STATE_END: u16 = 20;
const HEAD_ACTIVE_ANSWER: u16 = 21;
const IDENTIFY_ANSWER: u16 = 22;
const LOOK_TRIAL: u16 = 23;
const LOOK_TRIAL_END: u16 = 24;

const DEVICE: u16 = 0x101;
const MASTER: u16 = 0x102;
const RELEASE: u16 = 0x103;
const BACK: u16 = 0x104;
const PTY: u16 = 0x105;
const HELPER: u16 = 0x106;
const SESSION_EXIT: u16 = 0x107;
const HELPER_EXIT: u16 = 0x108;
const BLANK: u16 = 0x109;
const WAKE: u16 = 0x10a;
const STOP: u16 = 0x10b;
const KMSG: u16 = 0x10c;
const FONT: u16 = 0x10d;
const KEPT: u16 = 0x10e;
const KEPT_END: u16 = 0x10f;
const RELOAD: u16 = 0x110;
const SESSION_PROCESS: u16 = 0x111;
const SESSION_PROCESS_END: u16 = 0x112;
const TRIAL: u16 = 0x113;
const GO_BACK: u16 = 0x114;
const KEEP: u16 = 0x115;
const HEAD_ACTIVE: u16 = 0x116;
const IDENTIFY: u16 = 0x117;
const LOOK_TRIAL_ANSWER: u16 = 0x118;

impl Request {
    /// The request's bytes.
    pub fn encode(&self) -> [u8; SIZE] {
        let out = match self {
            Request::OpenDevice { device, path } => {
                let mut o = Out::new(OPEN_DEVICE);
                o.u32(*device);
                o.text(path.as_str(), PATH_MAX);
                o
            }
            Request::CloseDevice { device } => id_only(CLOSE_DEVICE, *device),
            Request::TakeMaster { device } => id_only(TAKE_MASTER, *device),
            Request::DropMaster { device } => id_only(DROP_MASTER, *device),
            Request::Released => Out::new(RELEASED),
            Request::SwitchVt { vt } => {
                let mut o = Out::new(SWITCH_VT);
                o.u8(*vt);
                o
            }
            Request::RestoreVt => Out::new(RESTORE_VT),
            Request::OpenSession {
                console,
                grid,
                display,
                truecolor,
            } => {
                let mut o = Out::new(OPEN_SESSION);
                o.console(console);
                o.u16(grid.cols);
                o.u16(grid.rows);
                o.u32(grid.cell_width);
                o.u32(grid.cell_height);
                o.u8(match display {
                    Display::Kms => 1,
                    Display::Fbdev => 2,
                });
                o.u8(u8::from(*truecolor));
                o
            }
            Request::CloseSession { console } => console_only(CLOSE_SESSION, console),
            Request::Winch { console } => console_only(WINCH, console),
            Request::StartHelper { helper, kind } => {
                let mut o = Out::new(START_HELPER);
                o.u32(*helper);
                match kind {
                    Helper::Image {
                        console,
                        max_bytes,
                        largest_file,
                        file,
                    } => {
                        o.u8(1);
                        o.console(console);
                        o.u64(*max_bytes);
                        o.u64(*largest_file);
                        o.u8(u8::from(*file));
                    }
                    Helper::Font => o.u8(2),
                    Helper::LoginPicture { head } => {
                        o.u8(3);
                        o.text(head.as_str(), NAME_MAX);
                    }
                }
                o
            }
            Request::StopHelper { helper } => id_only(STOP_HELPER, *helper),
            Request::Power { key } => {
                let mut o = Out::new(POWER);
                o.u8(match key {
                    PowerKey::Reboot => 1,
                    PowerKey::PowerOff => 2,
                    PowerKey::Suspend => 3,
                });
                o
            }
            Request::Ready => Out::new(READY),
            Request::Reloaded(reloaded) => {
                let mut o = Out::new(RELOADED);
                match reloaded {
                    Reloaded::Applied {
                        next_session,
                        restart,
                        sessions_end,
                    } => {
                        o.u8(0);
                        o.put(&next_session.0);
                        o.put(&restart.0);
                        o.u8(*sessions_end);
                    }
                    Reloaded::NotApplied(why) => o.u8(match why {
                        NotApplied::Invalid => 1,
                        NotApplied::Untrusted => 2,
                        NotApplied::Missing => 3,
                        NotApplied::ClosedPolicy => 4,
                    }),
                }
                o
            }
            Request::SessionsEnd { head } => {
                let mut o = Out::new(SESSIONS_END);
                o.text(head.as_str(), NAME_MAX);
                o
            }
            Request::StartSessionProcess { console } => {
                console_only(START_SESSION_PROCESS, console)
            }
            Request::TrialAnswer { trial, answer } => {
                let mut o = Out::new(TRIAL_ANSWER);
                o.u32(*trial);
                match answer {
                    TrialAnswer::Ok {
                        next_session,
                        restart,
                        sessions_end,
                    } => {
                        o.u8(0);
                        o.put(&next_session.0);
                        o.put(&restart.0);
                        o.u8(*sessions_end);
                    }
                    TrialAnswer::Kept => o.u8(1),
                    TrialAnswer::Reverted => o.u8(2),
                    TrialAnswer::TimedOut => o.u8(8),
                    TrialAnswer::NotTried(why) => o.u8(match why {
                        NotTried::NoCandidate => 3,
                        NotTried::CandidateInvalid => 4,
                        NotTried::TrialRunning => 5,
                        NotTried::NoSupervisor => 6,
                        NotTried::Runs => 7,
                        NotTried::NoSession => 9,
                        NotTried::ClosesPolicy => 10,
                    }),
                }
                o
            }
            Request::StatePart { bytes } => {
                let mut o = Out::new(STATE_PART);
                let len = bytes.len().min(STATE_PART_MAX);
                o.u8(u8::try_from(len).unwrap_or(u8::MAX));
                o.put(bytes.get(..len).unwrap_or_default());
                o
            }
            Request::StateEnd => Out::new(STATE_END),
            Request::HeadActive { answer } => {
                let mut o = Out::new(HEAD_ACTIVE_ANSWER);
                o.u8(match answer {
                    HeadActive::Ok => 0,
                    HeadActive::NoSuchHead => 1,
                    HeadActive::Isolated => 2,
                });
                o
            }
            Request::LookTrial { trial } => id_only(LOOK_TRIAL, *trial),
            Request::LookTrialEnd { trial } => id_only(LOOK_TRIAL_END, *trial),
            Request::Identify { answer } => {
                let mut o = Out::new(IDENTIFY_ANSWER);
                o.u8(match answer {
                    Identified::Ok => 0,
                    Identified::OsdOff => 1,
                });
                o
            }
        };
        out.bytes
    }

    /// The request in `bytes`, once every field is checked.
    pub fn decode(bytes: &[u8]) -> Result<Request, Refusal> {
        let (mut r, kind) = In::new(bytes)?;
        let request = match kind {
            OPEN_DEVICE => {
                let device = r.id("device")?;
                let path =
                    DevicePath::new(r.text(PATH_MAX, "path")?).ok_or(Refusal::Field("path"))?;
                Request::OpenDevice { device, path }
            }
            CLOSE_DEVICE => Request::CloseDevice {
                device: r.id("device")?,
            },
            TAKE_MASTER => Request::TakeMaster {
                device: r.id("device")?,
            },
            DROP_MASTER => Request::DropMaster {
                device: r.id("device")?,
            },
            RELEASED => Request::Released,
            SWITCH_VT => match r.u8("vt")? {
                vt @ 1..=VT_MAX => Request::SwitchVt { vt },
                _ => return Err(Refusal::Field("vt")),
            },
            RESTORE_VT => Request::RestoreVt,
            OPEN_SESSION => {
                let console = r.console()?;
                let grid = Grid {
                    cols: r.cells("columns")?,
                    rows: r.cells("rows")?,
                    cell_width: r.cell(words::CELL_WIDTH)?,
                    cell_height: r.cell(words::CELL_HEIGHT)?,
                };
                let display = match r.u8("display")? {
                    1 => Display::Kms,
                    2 => Display::Fbdev,
                    _ => return Err(Refusal::Field("display")),
                };
                let truecolor = r.bool("truecolor")?;
                Request::OpenSession {
                    console,
                    grid,
                    display,
                    truecolor,
                }
            }
            CLOSE_SESSION => Request::CloseSession {
                console: r.console()?,
            },
            WINCH => Request::Winch {
                console: r.console()?,
            },
            START_HELPER => {
                let helper = r.id("helper")?;
                let kind = match r.u8(words::HELPER_KIND)? {
                    1 => Helper::Image {
                        console: r.console()?,
                        max_bytes: r.image_bytes(words::MAX_BYTES)?,
                        largest_file: r.image_bytes(words::LARGEST_FILE)?,
                        file: r.bool("file")?,
                    },
                    2 => Helper::Font,
                    3 => Helper::LoginPicture {
                        head: Head::new(r.text(NAME_MAX, "head")?).ok_or(Refusal::Field("head"))?,
                    },
                    _ => return Err(Refusal::Field(words::HELPER_KIND)),
                };
                Request::StartHelper { helper, kind }
            }
            STOP_HELPER => Request::StopHelper {
                helper: r.id("helper")?,
            },
            POWER => Request::Power {
                key: match r.u8(words::POWER_KEY)? {
                    1 => PowerKey::Reboot,
                    2 => PowerKey::PowerOff,
                    3 => PowerKey::Suspend,
                    _ => return Err(Refusal::Field(words::POWER_KEY)),
                },
            },
            READY => Request::Ready,
            RELOADED => Request::Reloaded(match r.u8(words::RELOADS_OUTCOME)? {
                0 => Reloaded::Applied {
                    next_session: KeySet(r.array::<KEY_SET_BYTES>(words::KEYS_THAT_WAIT)?),
                    restart: KeySet(r.array::<KEY_SET_BYTES>(words::KEYS_THAT_WAIT)?),
                    sessions_end: match r.u8(words::HEADS_KEPT)? {
                        n @ 0..=SESSIONS_END_MAX => n,
                        _ => return Err(Refusal::Field(words::HEADS_KEPT)),
                    },
                },
                1 => Reloaded::NotApplied(NotApplied::Invalid),
                2 => Reloaded::NotApplied(NotApplied::Untrusted),
                3 => Reloaded::NotApplied(NotApplied::Missing),
                4 => Reloaded::NotApplied(NotApplied::ClosedPolicy),
                _ => return Err(Refusal::Field(words::RELOADS_OUTCOME)),
            }),
            SESSIONS_END => Request::SessionsEnd {
                head: Head::new(r.text(NAME_MAX, "head")?).ok_or(Refusal::Field("head"))?,
            },
            START_SESSION_PROCESS => Request::StartSessionProcess {
                console: r.console()?,
            },
            TRIAL_ANSWER => Request::TrialAnswer {
                trial: r.id(words::TRIAL)?,
                answer: match r.u8(words::TRIAL_ANSWER)? {
                    0 => TrialAnswer::Ok {
                        next_session: KeySet(r.array::<KEY_SET_BYTES>(words::KEYS_THAT_WAIT)?),
                        restart: KeySet(r.array::<KEY_SET_BYTES>(words::KEYS_THAT_WAIT)?),
                        sessions_end: match r.u8(words::HEADS_KEPT)? {
                            n @ 0..=SESSIONS_END_MAX => n,
                            _ => return Err(Refusal::Field(words::HEADS_KEPT)),
                        },
                    },
                    1 => TrialAnswer::Kept,
                    2 => TrialAnswer::Reverted,
                    3 => TrialAnswer::NotTried(NotTried::NoCandidate),
                    4 => TrialAnswer::NotTried(NotTried::CandidateInvalid),
                    5 => TrialAnswer::NotTried(NotTried::TrialRunning),
                    6 => TrialAnswer::NotTried(NotTried::NoSupervisor),
                    7 => TrialAnswer::NotTried(NotTried::Runs),
                    8 => TrialAnswer::TimedOut,
                    9 => TrialAnswer::NotTried(NotTried::NoSession),
                    10 => TrialAnswer::NotTried(NotTried::ClosesPolicy),
                    _ => return Err(Refusal::Field(words::TRIAL_ANSWER)),
                },
            },
            STATE_PART => {
                let len = usize::from(r.u8(words::STATE_PART)?);
                let all = r.array::<STATE_PART_MAX>(words::STATE_PART)?;
                let (bytes, rest) = all.split_at(len.min(STATE_PART_MAX));
                if len == 0 || len > STATE_PART_MAX || rest.iter().any(|&b| b != 0) {
                    return Err(Refusal::Field(words::STATE_PART));
                }
                Request::StatePart {
                    bytes: bytes.to_vec(),
                }
            }
            STATE_END => Request::StateEnd,
            HEAD_ACTIVE_ANSWER => Request::HeadActive {
                answer: match r.u8(words::HEAD_ACTIVE)? {
                    0 => HeadActive::Ok,
                    1 => HeadActive::NoSuchHead,
                    2 => HeadActive::Isolated,
                    _ => return Err(Refusal::Field(words::HEAD_ACTIVE)),
                },
            },
            LOOK_TRIAL => Request::LookTrial {
                trial: r.id(words::TRIAL)?,
            },
            LOOK_TRIAL_END => Request::LookTrialEnd {
                trial: r.id(words::TRIAL)?,
            },
            IDENTIFY_ANSWER => Request::Identify {
                answer: match r.u8(words::IDENTIFY)? {
                    0 => Identified::Ok,
                    1 => Identified::OsdOff,
                    _ => return Err(Refusal::Field(words::IDENTIFY)),
                },
            },
            other => return Err(Refusal::Kind(other)),
        };
        r.end(request)
    }

    /// The answer to a refused request whose kind waits for one: the
    /// request's own id with the error `EINVAL`, so the drawer stops
    /// waiting for the answer. `bytes` are what the drawer sent, and only
    /// the kind and the id are read from them, each checked as for an
    /// accepted request. A request whose id is itself out of range, or
    /// whose kind waits for no answer, gets none.
    pub fn refused_answer(bytes: &[u8]) -> Option<Order> {
        let mut r = In { bytes, at: 0 };
        let kind = r.u16("kind").ok()?;
        r.u16("kind").ok()?;
        let refused = Err(Errno(EINVAL));
        Some(match kind {
            OPEN_DEVICE => Order::Device {
                device: r.id("device").ok()?,
                opened: refused,
            },
            TAKE_MASTER => Order::Master {
                device: r.id("device").ok()?,
                taken: false,
            },
            OPEN_SESSION => Order::Pty {
                console: r.console().ok()?,
                opened: refused,
                master: false,
            },
            START_HELPER => Order::Helper {
                helper: r.id("helper").ok()?,
                started: refused,
            },
            START_SESSION_PROCESS => Order::SessionProcess {
                console: r.console().ok()?,
                started: refused,
            },
            LOOK_TRIAL => Order::LookTrial {
                trial: r.id(words::TRIAL).ok()?,
                allowed: false,
            },
            _ => return None,
        })
    }
}

impl Order {
    /// The order's bytes.
    pub fn encode(&self) -> [u8; SIZE] {
        let out = match self {
            Order::Device { device, opened } => {
                let mut o = Out::new(DEVICE);
                o.u32(*device);
                o.outcome(*opened);
                o
            }
            Order::Master { device, taken } => {
                let mut o = Out::new(MASTER);
                o.u32(*device);
                o.u8(u8::from(*taken));
                o
            }
            Order::Release => Out::new(RELEASE),
            Order::Back => Out::new(BACK),
            Order::Pty {
                console,
                opened,
                master,
            } => {
                let mut o = Out::new(PTY);
                o.console(console);
                o.outcome(*opened);
                o.u8(u8::from(*master));
                o
            }
            Order::Helper { helper, started } => {
                let mut o = Out::new(HELPER);
                o.u32(*helper);
                o.outcome(*started);
                o
            }
            Order::SessionExit { console, status } => {
                let mut o = Out::new(SESSION_EXIT);
                o.console(console);
                o.status(*status);
                o
            }
            Order::HelperExit { helper, status } => {
                let mut o = Out::new(HELPER_EXIT);
                o.u32(*helper);
                o.status(*status);
                o
            }
            Order::Blank => Out::new(BLANK),
            Order::Wake => Out::new(WAKE),
            Order::Stop => Out::new(STOP),
            Order::Kmsg => Out::new(KMSG),
            Order::Font(font) => {
                let mut o = Out::new(FONT);
                o.u8(font.width);
                o.u8(font.height);
                o.u16(font.glyphs);
                o.u16(font.pairs);
                o
            }
            Order::Kept { console } => console_only(KEPT, console),
            Order::KeptEnd => Out::new(KEPT_END),
            Order::Reload(conf) => {
                let mut o = Out::new(RELOAD);
                o.u32(conf.bytes);
                o
            }
            Order::SessionProcess { console, started } => {
                let mut o = Out::new(SESSION_PROCESS);
                o.console(console);
                o.outcome(*started);
                o
            }
            Order::SessionProcessEnd { console, status } => {
                let mut o = Out::new(SESSION_PROCESS_END);
                o.console(console);
                o.status(*status);
                o
            }
            Order::Trial(candidate) => {
                let mut o = Out::new(TRIAL);
                o.u32(candidate.trial);
                o.u8(match candidate.kind {
                    TrialKind::Trial => 1,
                    TrialKind::Preview => 2,
                });
                o.u32(candidate.conf.bytes);
                o.u8(u8::from(candidate.batch));
                o.u8(u8::from(candidate.session.is_some()));
                if let Some(session) = &candidate.session {
                    o.console(session);
                }
                o
            }
            Order::GoBack => Out::new(GO_BACK),
            Order::Keep => Out::new(KEEP),
            Order::HeadActive { head } => {
                let mut o = Out::new(HEAD_ACTIVE);
                o.text(head.as_str(), NAME_MAX);
                o
            }
            Order::Identify => Out::new(IDENTIFY),
            Order::LookTrial { trial, allowed } => {
                let mut o = id_only(LOOK_TRIAL_ANSWER, *trial);
                o.u8(u8::from(*allowed));
                o
            }
        };
        out.bytes
    }

    /// The order in `bytes`, once every field is checked. The caller
    /// checks the descriptors against [`Order::carries_descriptor`].
    pub fn decode(bytes: &[u8]) -> Result<Order, Refusal> {
        let (mut r, kind) = In::new(bytes)?;
        let order = match kind {
            DEVICE => Order::Device {
                device: r.id("device")?,
                opened: r.outcome()?,
            },
            MASTER => Order::Master {
                device: r.id("device")?,
                taken: r.bool("taken")?,
            },
            RELEASE => Order::Release,
            BACK => Order::Back,
            PTY => {
                let console = r.console()?;
                let opened = r.outcome()?;
                let master = r.bool("master")?;
                if opened.is_err() && master {
                    return Err(Refusal::Field("master"));
                }
                Order::Pty {
                    console,
                    opened,
                    master,
                }
            }
            HELPER => Order::Helper {
                helper: r.id("helper")?,
                started: r.outcome()?,
            },
            SESSION_EXIT => Order::SessionExit {
                console: r.console()?,
                status: r.status()?,
            },
            HELPER_EXIT => Order::HelperExit {
                helper: r.id("helper")?,
                status: r.status()?,
            },
            BLANK => Order::Blank,
            WAKE => Order::Wake,
            STOP => Order::Stop,
            KMSG => Order::Kmsg,
            FONT => {
                let width = r.u8(words::FONT_WIDTH)?;
                let height = r.u8(words::FONT_HEIGHT)?;
                let glyphs = r.u16("glyphs")?;
                let pairs = r.u16("pairs")?;
                if !(1..=FONT_WIDTH_MAX).contains(&width) {
                    return Err(Refusal::Field(words::FONT_WIDTH));
                }
                if !(1..=FONT_HEIGHT_MAX).contains(&height) {
                    return Err(Refusal::Field(words::FONT_HEIGHT));
                }
                if !(1..=FONT_GLYPHS_MAX).contains(&glyphs) {
                    return Err(Refusal::Field("glyphs"));
                }
                Order::Font(KernelFont {
                    width,
                    height,
                    glyphs,
                    pairs,
                })
            }
            KEPT => Order::Kept {
                console: r.console()?,
            },
            KEPT_END => Order::KeptEnd,
            RELOAD => match r.u32(words::CONF_BYTES)? {
                bytes @ 0..=CONF_BYTES_MAX => Order::Reload(ConfFile { bytes }),
                _ => return Err(Refusal::Field(words::CONF_BYTES)),
            },
            SESSION_PROCESS => Order::SessionProcess {
                console: r.console()?,
                started: r.outcome()?,
            },
            SESSION_PROCESS_END => Order::SessionProcessEnd {
                console: r.console()?,
                status: r.status()?,
            },
            TRIAL => Order::Trial(Candidate {
                trial: r.id(words::TRIAL)?,
                kind: match r.u8(words::TRIAL_KIND)? {
                    1 => TrialKind::Trial,
                    2 => TrialKind::Preview,
                    _ => return Err(Refusal::Field(words::TRIAL_KIND)),
                },
                conf: match r.u32(words::CONF_BYTES)? {
                    bytes @ 0..=CONF_BYTES_MAX => ConfFile { bytes },
                    _ => return Err(Refusal::Field(words::CONF_BYTES)),
                },
                batch: r.bool("batch")?,
                session: match r.bool("session")? {
                    true => Some(r.console()?),
                    false => None,
                },
            }),
            GO_BACK => Order::GoBack,
            KEEP => Order::Keep,
            HEAD_ACTIVE => Order::HeadActive {
                head: Head::new(r.text(NAME_MAX, "head")?).ok_or(Refusal::Field("head"))?,
            },
            IDENTIFY => Order::Identify,
            LOOK_TRIAL_ANSWER => Order::LookTrial {
                trial: r.id(words::TRIAL)?,
                allowed: r.bool(words::TRIAL_ANSWER)?,
            },
            other => return Err(Refusal::Kind(other)),
        };
        r.end(order)
    }
}

fn id_only(kind: u16, id: u32) -> Out {
    let mut o = Out::new(kind);
    o.u32(id);
    o
}

fn console_only(kind: u16, console: &ConsoleRef) -> Out {
    let mut o = Out::new(kind);
    o.console(console);
    o
}
