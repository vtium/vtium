//! The image helper's host (ADR-1101): it starts `vtium-image` as the
//! session's user, sends it one request at a time, checks each reply
//! before it reads a pixel, kills and reaps the helper, and bounds its
//! crashes.
//!
//! Each console has one [`ImageHost`], which lasts as long as the
//! console's session, so its crash count does too. The binary hands it
//! each request the terminal makes, with the console's [`Session`]:
//! [`ImageHost::send`] either answers at once, without a helper, or sends
//! the request and returns. While the request is out, the binary pauses
//! the console's pty, watches [`ImageHost::wake`] in its loop and holds the
//! reply timer; [`ImageHost::readable`] gives the reply, which the binary
//! hands back to the terminal before it resumes the pty. When the timer
//! fires first, the binary calls [`ImageHost::stop`], which kills the
//! helper and counts no crash.
//!
//! Who starts the helpers is the host's [`Launch`]: this process, or under
//! the privilege split vtium's root process. A session process starts none
//! and asks for none itself; its host takes each helper's socket as the
//! compositor passes it on, through `Passed` (passed.rs).
//!
//! - **Whose account.** `identity` finds the session's user again
//!   before each request, and a running helper whose account differs is
//!   stopped.
//! - **The start.** [`Program`] is the program, opened once and checked;
//!   each helper starts from it as `start.rs` describes.
//! - **The reply.** Every packet is checked in this order:
//!   a request out, the exact length, the version, id and status, the
//!   bytes ignored, the one descriptor of a picture, a regular file whose
//!   seals hold before its size is read, the exact size. The reply then
//!   carries the file itself, unread, as a [`ReplyFile`]: the handler
//!   reserves the picture's bytes under the budget first, and only then
//!   copies the pixels once into that buffer, clamping them as it goes,
//!   out of a read-only mapping of a sealed file or with `pread` from a
//!   pooled one.
//! - **Failures.** The socket failing, or a reply that fails a check,
//!   ends the request with [`Reply::Failed`], kills the helper's process
//!   group and reaps it, and counts a crash. A helper found exited, or
//!   with its socket closed, counts a crash too unless it exited with
//!   status 0, which a helper that idles out or loses vtium's socket does:
//!   the real helper exits 1 when a worker is killed by a signal, after
//!   its outcome is in or before. When that happens while a request is
//!   out, the request fails either way. A helper that idles out just as
//!   vtium sends a request exits 0 with the request unread, and counts no
//!   crash, since an honest helper never exits 0 once it has read one.
//!   A helper whose reply says it ends, as one does after a decoder
//!   panicked on the file, is stopped as soon as the reply is read, with
//!   no crash counted, so the next request starts a new helper instead of
//!   reaching one that is exiting.
//!   After
//!   [`IMAGE_CRASHES_MAX`] the console starts no more helpers until its
//!   session ends. The binary's timer stops the helper the same way but
//!   counts nothing, since a large picture on a slow board can take that
//!   long honestly.

mod identity;
#[cfg(feature = "logind")]
mod login;
#[cfg(feature = "split")]
mod passed;
mod start;
#[cfg(test)]
mod tests;
mod words;

use std::io::IoSliceMut;
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use rustix::fs::{FileType, SealFlags};
use rustix::net::{
    RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, ReturnFlags, SendAncillaryBuffer,
    SendAncillaryMessage, SendFlags,
};
use vtium_image::decode::wire::{
    self, Hello, REASON_MAX, REPLY_FIXED, REPLY_FRAMES_MAX, ReplyHeader, Status,
};
use vtium_image::decode::{FrameData, Medium, Payload, Reply, ReplyFile, ReplySource, Request};

pub use identity::{
    Account, Facts, LOGIN_CLASSES, LoginSession, Me, PRELOGIN_ACCOUNTS, Prelogin, Refusal, Session,
    System, holds_group_zero, resolve,
};
#[cfg(not(feature = "split"))]
use start::Started;
pub use start::{PROGRAM, Program, memory_cap, open_program};
// vtium's root process starts each image helper itself under the privilege
// split.
#[cfg(feature = "split")]
pub use start::{Started, start};
// A session process's helpers, whose sockets reach it from the compositor
// under the privilege split.
#[cfg(feature = "split")]
pub use passed::Passed;

use crate::bounds::IMAGE_CRASHES_MAX;

/// The most descriptors a reply is read with, so every one a helper sends
/// is received and closed, and one too many is seen.
const REPLY_FDS: usize = 8;

/// Whether this boot has logged an image helper's sandbox line ([`note`]).
static SANDBOX_NOTED: AtomicBool = AtomicBool::new(false);

/// What starts a host's helpers: this process, which also chooses each
/// helper's account, or under the privilege split vtium's root process,
/// which chooses the account itself.
///
/// References:
/// - ADR-1400 D4, "What the broker does": the broker starts each image
///   helper at the drawer's request and chooses its user.
pub trait Launch {
    /// The account a helper for one request of file media (`file`) or
    /// inline bytes runs as, as far as this process can tell, and whether
    /// a disagreement between the pty's owner and logind should be
    /// logged, as [`resolve`] gives them. A running helper whose account
    /// differs is stopped before the request.
    fn account(
        &mut self,
        session: &Session,
        file: bool,
    ) -> (Result<Account, Refusal>, Option<(u32, u32)>);
    /// Whether a helper can start at all, such as when a program is open.
    fn can_start(&self) -> bool;
    /// Whether a helper this starts serves every request for as long as it
    /// runs, as one whose account and caps another process chose does: the
    /// host then never stops it to start another for a different account
    /// or a larger request.
    fn fixed(&self) -> bool {
        false
    }
    /// Starts a helper as `account` for a request of file media (`file`)
    /// or inline bytes, its memory cap set for `max_bytes` and its largest
    /// file at `largest_file`.
    fn start(
        &mut self,
        account: &Account,
        file: bool,
        max_bytes: u64,
        largest_file: u64,
    ) -> Result<Box<dyn Process>, String>;
}

/// A helper's process, as its host sees it.
pub trait Process: std::fmt::Debug {
    /// The host's end of the helper's socket.
    fn socket(&self) -> BorrowedFd<'_>;
    /// The helper's process id, when this process knows it.
    fn pid(&self) -> Option<u32>;
    /// Whether the helper has exited.
    fn exited(&self) -> bool;
    /// Kills the helper's process group, and reaps the helper.
    fn kill(self: Box<Self>);
    /// Ends a helper that closed its socket or has exited, and says how
    /// it ended, or hands the process back while that is not known yet.
    fn finish(self: Box<Self>) -> Finish;
}

/// How a helper that closed its socket or exited ended.
#[derive(Debug)]
pub enum Finish {
    /// With status 0.
    Clean,
    /// With another status, or killed by a signal.
    Failed,
    /// Not known yet: the process that reaps the helper has not reported
    /// its end. The host asks again before its next request.
    Unknown(Box<dyn Process>),
    /// Never known here: the process that reaps the helper reports its end
    /// to no one this host hears from, as for a helper whose socket was
    /// passed in. The host counts a crash when the helper ended with a
    /// request out, which an honest helper does not do.
    Unreported,
}

/// This process as the starter of a host's helpers: from `program`, with
/// vtium's own `TMPDIR`, as the account [`resolve`] finds.
struct Here {
    program: Option<Program>,
    tmpdir: Option<PathBuf>,
    facts: Box<dyn Facts>,
    prelogin: Prelogin,
}

impl Launch for Here {
    fn account(
        &mut self,
        session: &Session,
        file: bool,
    ) -> (Result<Account, Refusal>, Option<(u32, u32)>) {
        resolve(&*self.facts, &mut self.prelogin, session, file)
    }

    fn can_start(&self) -> bool {
        self.program.is_some()
    }

    fn start(
        &mut self,
        account: &Account,
        _: bool,
        max_bytes: u64,
        largest_file: u64,
    ) -> Result<Box<dyn Process>, String> {
        let program = self
            .program
            .as_ref()
            .ok_or_else(|| words::NO_IMAGE_HELPER_START.to_owned())?;
        let started = start::start(
            program,
            account,
            max_bytes,
            largest_file,
            self.tmpdir.as_deref(),
        )?;
        Ok(Box::new(started))
    }
}

impl Process for Started {
    fn socket(&self) -> BorrowedFd<'_> {
        self.socket.as_fd()
    }

    fn pid(&self) -> Option<u32> {
        u32::try_from(self.pid.as_raw_nonzero().get()).ok()
    }

    fn exited(&self) -> bool {
        start::exited(self)
    }

    /// Nothing reaps the helper before this, so its group's id cannot
    /// have passed to another process when the group is signalled.
    fn kill(self: Box<Self>) {
        start::kill_group(&self);
        if !start::reap(&self, false) {
            // a process killed is gone in a moment; this thread waits for
            // it so no zombie stays behind
            std::thread::spawn(move || start::reap(&self, true));
        }
    }

    fn finish(self: Box<Self>) -> Finish {
        if start::finish(&self) {
            Finish::Clean
        } else {
            Finish::Failed
        }
    }
}

/// A running helper and what it was started for.
#[derive(Debug)]
struct Running {
    process: Box<dyn Process>,
    account: Account,
    /// Its memory cap was set from this.
    max_bytes: u64,
    /// Its largest file was set to this: `max_bytes` and the frames past
    /// the first of an animated GIF (ADR-1101 D3).
    largest_file: u64,
    /// Its hello, once it has arrived.
    hello: Option<Hello>,
}

/// The request out.
#[derive(Debug)]
struct Out {
    id: u64,
    /// The request, its inline bytes dropped.
    request: Request,
}

/// One console's image helper host.
pub struct ImageHost {
    launch: Box<dyn Launch>,
    running: Option<Running>,
    /// The helpers that ended before their end was known, which the host
    /// asks again before its next request.
    ending: Vec<Box<dyn Process>>,
    out: Option<Out>,
    crashes: usize,
    next_id: u64,
    /// The last disagreement between the pty's owner and logind logged.
    disagreement: Option<(u32, u32)>,
}

impl std::fmt::Debug for ImageHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageHost")
            .field("running", &self.running)
            .field("out", &self.out)
            .field("crashes", &self.crashes)
            .finish_non_exhaustive()
    }
}

impl ImageHost {
    /// A host that starts helpers from `program`, or answers every request
    /// as ADR-1100 D7's "Without a helper" says when there is none; a
    /// temporary file may also lie in `tmpdir`, vtium's own `TMPDIR`.
    pub fn new(program: Option<Program>, tmpdir: Option<PathBuf>) -> Self {
        Self::with_facts(program, tmpdir, Box::new(System))
    }

    /// [`ImageHost::new`] reading the system through `facts`.
    pub fn with_facts(
        program: Option<Program>,
        tmpdir: Option<PathBuf>,
        facts: Box<dyn Facts>,
    ) -> Self {
        Self::starting_with(Box::new(Here {
            program,
            tmpdir,
            facts,
            prelogin: Prelogin::default(),
        }))
    }

    /// A host whose helpers vtium's root process starts, through `launch`,
    /// under the privilege split.
    ///
    /// References:
    /// - ADR-1400 D4, "What the broker does": the broker starts each image
    ///   helper at the drawer's request and chooses its user.
    #[cfg(feature = "split")]
    pub fn launched(launch: Box<dyn Launch>) -> Self {
        Self::starting_with(launch)
    }

    /// A host whose helpers `launch` starts.
    fn starting_with(launch: Box<dyn Launch>) -> Self {
        Self {
            launch,
            running: None,
            ending: Vec::new(),
            out: None,
            crashes: 0,
            next_id: 1,
            disagreement: None,
        }
    }

    /// Whether this console can start a helper: it has a program and has
    /// not reached the crash limit. While it cannot, the binary tells the
    /// terminal there is no helper, so the kitty handler answers itself.
    pub fn available(&self) -> bool {
        self.launch.can_start() && self.crashes < IMAGE_CRASHES_MAX
    }

    /// Crashes this console's session has counted.
    pub fn crashes(&self) -> usize {
        self.crashes
    }

    /// Whether a request is out.
    pub fn busy(&self) -> bool {
        self.out.is_some()
    }

    /// The running helper's pid, while one runs.
    pub fn pid(&self) -> Option<u32> {
        self.running.as_ref().and_then(|r| r.process.pid())
    }

    /// The running helper's hello, once it has arrived: the landlock
    /// version its kernel offers and whether its seccomp filter is in
    /// force.
    pub fn hello(&self) -> Option<Hello> {
        self.running.as_ref().and_then(|r| r.hello)
    }

    /// While a request is out, a descriptor that becomes readable when the
    /// helper has written to its socket: a copy of the socket the loop may
    /// own, in a calloop source say, until the reply. Each helper has a
    /// socket of its own, so the loop takes a new one for each request.
    pub fn wake(&self) -> Option<OwnedFd> {
        self.out.as_ref()?;
        let socket = self.running.as_ref()?.process.socket();
        rustix::io::fcntl_dupfd_cloexec(socket, 3).ok()
    }

    /// Sends `request` for the console whose session is `session`; `Err`
    /// holds the reply when it is answered at once: with no helper, past
    /// the crash limit, with no account that may read it, or when the
    /// helper cannot be started or sent the request.
    pub fn send(&mut self, request: &Request, session: &Session) -> Result<(), Reply> {
        if self.out.is_some() {
            return Err(Reply::Failed);
        }
        self.settle_ending();
        if self.running.as_ref().is_some_and(|r| r.process.exited()) {
            self.retire(false);
        }
        if !self.available() {
            return Err(without_helper(request));
        }
        // more bytes needed than the budget is answered without the helper,
        // which would exit on it
        if !request.discard && request.min > request.largest_bytes {
            return Err(Reply::OverBudget);
        }
        let file = !matches!(request.medium, Medium::Direct(_));
        let (account, disagree) = self.launch.account(session, file);
        if let Some(pair) = disagree.filter(|&p| self.disagreement != Some(p)) {
            self.disagreement = Some(pair);
            words::pty_belongs_uid_but_logind_session(
                pair.0,
                pair.1,
                pair.1,
                crate::log_to::warn(module_path!()),
            );
        }
        let account = account.map_err(|why| {
            log::debug!("an image request refused: {why:?}");
            Reply::Unreadable
        })?;
        let frames = request.frames.map_or(0, |l| l.max_frame_bytes);
        self.ensure(
            &account,
            file,
            request.largest_bytes,
            request.largest_bytes.saturating_add(frames),
        )?;
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let packet = wire::encode_request(id, request).map_err(|why| {
            words::image_request_vtium_would_send_why(why, crate::log_to::warn(module_path!()));
            Reply::Failed
        })?;
        let inline = match &request.medium {
            Medium::Direct(bytes) => Some(inline_file(bytes).map_err(|e| {
                words::cannot_hand_inline_bytes_image_helper(
                    &e,
                    crate::log_to::warn(module_path!()),
                );
                Reply::Unreadable
            })?),
            _ => None,
        };
        let Some(running) = &self.running else {
            return Err(Reply::Unreadable);
        };
        // A helper can end before it reads anything, as one on a kernel
        // that refuses its seccomp filter does. Whether its socket closes
        // before this send or after it depends only on how the kernel
        // schedules the two processes, so a failed send fails the request,
        // as a socket found closed while a request is out does.
        if let Err(e) = send_packet(running.process.socket(), &packet, inline.as_ref()) {
            words::cannot_send_image_request_id_e(id, &e, crate::log_to::warn(module_path!()));
            self.retire(true);
            return Err(Reply::Failed);
        }
        let mut kept = request.clone();
        if let Medium::Direct(bytes) = &mut kept.medium {
            *bytes = Vec::new();
        }
        self.out = Some(Out { id, request: kept });
        Ok(())
    }

    /// A helper running as `account` for requests of up to `max_bytes`
    /// whose reply files reach `largest_file`: the one running, unless its
    /// account differs or either of its caps was set from fewer bytes, else
    /// a new one. A helper started again for the same account takes the
    /// larger of each cap, the old one's and the request's, so requests
    /// that alternate a larger budget and more frame room restart it once.
    fn ensure(
        &mut self,
        account: &Account,
        file: bool,
        max_bytes: u64,
        largest_file: u64,
    ) -> Result<(), Reply> {
        let (mut max_bytes, mut largest_file) = (max_bytes, largest_file);
        let stale = !self.launch.fixed()
            && self.running.as_ref().is_some_and(|r| {
                r.account != *account || max_bytes > r.max_bytes || largest_file > r.largest_file
            });
        if stale {
            if let Some(r) = self.running.as_ref().filter(|r| r.account == *account) {
                max_bytes = max_bytes.max(r.max_bytes);
                largest_file = largest_file.max(r.largest_file);
            }
            self.kill();
        }
        if self.running.is_some() {
            return Ok(());
        }
        if !self.launch.can_start() {
            return Err(Reply::Unreadable);
        }
        let process = self
            .launch
            .start(account, file, max_bytes, largest_file)
            .map_err(|why| {
                log::warn!("{why}");
                Reply::Unreadable
            })?;
        if self.launch.fixed() {
            log::debug!("an image helper whose socket was passed in serves this console");
        } else {
            log::debug!(
                "image helper {:?} started as uid {}",
                process.pid(),
                account.uid
            );
        }
        self.running = Some(Running {
            process,
            account: account.clone(),
            max_bytes,
            largest_file,
            hello: None,
        });
        Ok(())
    }

    /// Kills the helper's process group and reaps the helper.
    fn kill(&mut self) {
        if let Some(r) = self.running.take() {
            r.process.kill();
        }
    }

    /// The request out fails with `why`: the helper is stopped and the
    /// crash counted.
    fn crash(&mut self, why: &str) -> Reply {
        words::image_helper_why_stopping(why, crate::log_to::warn(module_path!()));
        self.kill();
        self.out = None;
        self.count_crash();
        Reply::Failed
    }

    /// A helper that has exited or closed its socket is reaped, and a
    /// crash counted unless it exited with status 0, or, when its status
    /// is never reported here, unless it ended with no request `out`.
    fn retire(&mut self, out: bool) {
        let Some(r) = self.running.take() else {
            return;
        };
        self.finished(r.process, out);
    }

    /// Counts a crash for `process`, which ended with a request `out` or
    /// none, unless it exited with status 0, or, when its status is never
    /// reported here, unless no request was out. While its end is not
    /// known it waits in `ending`.
    fn finished(&mut self, process: Box<dyn Process>, out: bool) {
        let pid = process.pid();
        match process.finish() {
            Finish::Clean => {}
            Finish::Failed => {
                words::image_helper_pid_ended_another_status(
                    pid,
                    crate::log_to::warn(module_path!()),
                );
                self.count_crash();
            }
            Finish::Unknown(process) => self.ending.push(process),
            Finish::Unreported if out => {
                log::debug!("an image helper closed its socket with a request out");
                self.count_crash();
            }
            Finish::Unreported => {}
        }
    }

    /// Counts a crash for each helper in `ending` whose end is now known
    /// and was not status 0.
    fn settle_ending(&mut self) {
        for process in std::mem::take(&mut self.ending) {
            self.finished(process, false);
        }
    }

    fn count_crash(&mut self) {
        self.crashes = self.crashes.saturating_add(1);
        if self.crashes == IMAGE_CRASHES_MAX {
            words::image_helper_crashed_image_crashes_max(
                IMAGE_CRASHES_MAX,
                crate::log_to::warn(module_path!()),
            );
        }
    }

    /// The binary's reply timer fired: the request out is dropped and the
    /// helper killed, with no crash counted. The next request starts a new
    /// helper.
    pub fn stop(&mut self) {
        if let Some(out) = self.out.take() {
            words::image_request_had_no_reply_time(out.id, crate::log_to::warn(module_path!()));
        }
        self.kill();
    }

    /// The console's session has ended: the request out is dropped with no
    /// reply, the helper stopped, and the crash count cleared.
    pub fn session_ended(&mut self) {
        self.out = None;
        self.kill();
        self.crashes = 0;
        self.disagreement = None;
    }

    /// The socket has input: the reply to the request out once it has
    /// arrived and passed every check, or [`Reply::Failed`] when it has
    /// not; `None` while there is nothing more to read.
    pub fn readable(&mut self) -> Option<Reply> {
        loop {
            let running = self.running.as_ref()?;
            let packet = match receive(running.process.socket()) {
                Ok(Some(p)) => p,
                Ok(None) => return None,
                Err(Broken::Closed) => {
                    // a helper that idled out, perhaps just as the request
                    // went out, or one that failed: its status says which
                    let out = self.out.take();
                    self.retire(out.is_some());
                    return out.map(|out| {
                        log::debug!("image request {} went out as the helper ended", out.id);
                        Reply::Failed
                    });
                }
                Err(why) => return Some(self.crash(why.text())),
            };
            if running.hello.is_none() {
                match wire::decode_hello(&packet.bytes) {
                    Ok(hello) if packet.fds.is_empty() => {
                        note(&hello);
                        if let Some(r) = self.running.as_mut() {
                            r.hello = Some(hello);
                        }
                        continue;
                    }
                    _ => {
                        let why = match wire::hello_version(&packet.bytes) {
                            Some(v) if v != wire::VERSION => {
                                words::hello_speaks_wire_version_v_vtium(v, wire::VERSION)
                            }
                            _ => words::FIRST_PACKET_NO_HELLO.to_owned(),
                        };
                        return Some(self.crash(&why));
                    }
                }
            }
            return Some(match self.check(packet) {
                Ok((reply, ends)) => {
                    self.out = None;
                    if ends {
                        // the helper exits 0 once this reply is out; it is
                        // stopped now, so the next request starts a new
                        // helper instead of reaching one that is ending
                        log::debug!("the image helper ends after its reply, as it said it would");
                        self.kill();
                    }
                    reply
                }
                Err(why) => self.crash(why),
            });
        }
    }

    /// One reply packet checked against the request out, before any byte
    /// of a picture is read, and whether the helper said it ends once the
    /// reply is out; its picture stays in its file, unread.
    fn check(&mut self, mut packet: Packet) -> Result<(Reply, bool), &'static str> {
        let out = self.out.as_ref().ok_or(words::REPLY_NO_REQUEST_OUT)?;
        let header = wire::decode_reply(&packet.bytes).map_err(|m| m.0)?;
        let request = &out.request;
        if header.ignored != 0
            && (header.status != Status::Ok
                || request.discard
                || (request.max != 0 && u64::from(header.ignored) > request.max))
        {
            return Err(words::REPLY_WHOSE_IGNORED_COUNT_OUT_BOUNDS);
        }
        if header.id != out.id {
            return Err(words::REPLY_ANOTHER_REQUEST);
        }
        let picture = header.status == Status::Ok && !request.discard;
        if packet.fds.len() != usize::from(picture) {
            return Err(if picture {
                words::REPLY_WITHOUT_EXACTLY_ONE_DESCRIPTOR
            } else {
                words::REPLY_DESCRIPTOR_SHOULD_CARRY
            });
        }
        // a picture counts one frame or more, any other reply none; more
        // than one only for a request that asked for frames, within its
        // max_frames
        let count = header.delays.len();
        let frames_ok = if picture {
            count == 1
                || (count > 1
                    && request.frames.is_some_and(|l| {
                        u64::try_from(count).is_ok_and(|c| c <= u64::from(l.max_frames))
                    }))
        } else {
            count == 0 && header.loops.is_none()
        };
        if !frames_ok {
            return Err(words::REPLY_WHOSE_FRAME_COUNT_DOES_FIT);
        }
        log_reason(out.id, &header);
        let ends = header.ends;
        if let Some(failure) = header.status.failure() {
            return Ok((failure, ends));
        }
        if request.discard {
            return Ok((Reply::Ok(Payload::Discarded), ends));
        }
        let fd = packet
            .fds
            .pop()
            .ok_or(words::REPLY_WITHOUT_EXACTLY_ONE_DESCRIPTOR)?;
        let file = checked_file(fd, &header, request)?;
        if header.ignored != 0 {
            log::debug!(
                "image request {}, t={}: {} bytes past what was used ignored",
                out.id,
                request.medium.letter(),
                header.ignored
            );
        }
        if count > 1 {
            return Ok((
                Reply::Ok(Payload::Frames {
                    width: header.width,
                    height: header.height,
                    delays: header.delays,
                    loops: header.loops,
                    data: FrameData::File(file),
                }),
                ends,
            ));
        }
        Ok((
            Reply::Ok(Payload::File {
                width: header.width,
                height: header.height,
                file,
            }),
            ends,
        ))
    }
}

impl Drop for ImageHost {
    fn drop(&mut self) {
        self.kill();
    }
}

/// The answer to `request` with no helper (ADR-1100 D7): file media are
/// unreadable, which the kitty handler answers EBADF; PNG and zlib do not
/// decode, which it answers EINVAL.
pub fn without_helper(request: &Request) -> Reply {
    match request.medium {
        Medium::Direct(_) => Reply::Corrupt,
        _ => Reply::Unreadable,
    }
}

/// Logs once a boot what the helper's hello says it lacks, as
/// [`sandbox_line`] words it, and shows nothing on screen.
fn note(hello: &Hello) {
    if let Some(line) = sandbox_line(hello)
        && !SANDBOX_NOTED.swap(true, Ordering::Relaxed)
    {
        log::warn!("{line}");
    }
}

/// The line vtium logs when the helper's hello says a part of its sandbox
/// is not in force: each missing part and the reason the helper gives, and
/// whether the workers' third filter stands in for their landlock domains.
/// `None` when every part is in force.
///
/// References:
/// - ADR-1200 D15, "Nothing on screen, and the log says why": one line
///   once a boot, with the reasons it tells apart.
/// - ADR-1101 D9: the workers' third filter on a kernel without landlock.
fn sandbox_line(hello: &Hello) -> Option<String> {
    use vtium_image::decode::wire::{NoLandlock, NoSeccomp};
    if hello.no_seccomp == Some(NoSeccomp::Off) && hello.no_landlock == Some(NoLandlock::Off) {
        return Some(words::IMAGE_HELPER_RUNS_WITHOUT_SECCOMP_FILTER.to_owned());
    }
    // the decoder refuses a hello whose filter is missing without a
    // reason, or whose landlock version is 0 without one, so each reason
    // here is the one the helper gave
    let seccomp = hello.no_seccomp.map(|why| {
        let why = match why {
            NoSeccomp::Off => words::SETTING_HELPER_SANDBOX_OFF_TURNS_OFF,
            NoSeccomp::NoTable => words::VTIUM_NO_SECCOMP_FILTER_MACHINE_ARCHITECTURE,
            NoSeccomp::NotBuilt => words::KERNEL_NEW_ENOUGH_OFFER_SECCOMP_BUT,
            NoSeccomp::NoFilters => words::KERNEL_BUILT_SECCOMP_BUT_WITHOUT_SECCOMP,
            NoSeccomp::TooOld => words::KERNEL_OLDER_THAN_LINUX_3_8,
        };
        words::image_helper_runs_without_seccomp_filter_2(why)
    });
    let landlock = hello.no_landlock.map(|why| {
        let why = match why {
            NoLandlock::Off => words::SETTING_HELPER_SANDBOX_OFF_TURNS_THEM,
            NoLandlock::TooOld => words::KERNEL_OLDER_THAN_LINUX_5_13,
            NoLandlock::NotEnabled => words::KERNEL_DID_TURN_LANDLOCK_BOOT_WHEN,
            NoLandlock::NotBuilt => words::KERNEL_BUILT_WITHOUT_LANDLOCK,
        };
        let stands_in = if hello.seccomp {
            words::THIRD_SECCOMP_FILTER_EACH_WORKER_REFUSES
        } else {
            words::NO_FILTER_TAKES_THEIR_PLACE
        };
        words::image_helper_workers_run_without_their(why, stands_in)
    });
    let lines: Vec<String> = seccomp.into_iter().chain(landlock).collect();
    (!lines.is_empty()).then(|| lines.join(" "))
}

/// The helper's reason, every byte outside printable ASCII as `?`, at
/// debug level: a program can make a failure on every command.
fn log_reason(id: u64, header: &ReplyHeader) {
    if header.reason.is_empty() {
        return;
    }
    let text: String = header
        .reason
        .iter()
        .map(|&b| {
            if (0x20..=0x7e).contains(&b) {
                char::from(b)
            } else {
                '?'
            }
        })
        .collect();
    log::debug!("image request {id}: {:?}: {text}", header.status);
}

/// The inline bytes in a memory file sealed against shrinking, growing,
/// writing and further seals, which the helper reads.
fn inline_file(bytes: &[u8]) -> std::io::Result<OwnedFd> {
    use rustix::fs::MemfdFlags;
    let flags = MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING;
    let fd = match rustix::fs::memfd_create("vtium-image-data", flags | MemfdFlags::NOEXEC_SEAL) {
        Err(rustix::io::Errno::INVAL) => rustix::fs::memfd_create("vtium-image-data", flags)?,
        other => other?,
    };
    let mut done = 0usize;
    while done < bytes.len() {
        match rustix::io::write(&fd, bytes.get(done..).unwrap_or_default()) {
            Ok(0) => return Err(std::io::Error::other(words::NO_SPACE_INLINE_BYTES)),
            Ok(n) => done = done.saturating_add(n),
            Err(rustix::io::Errno::INTR) => {}
            Err(e) => return Err(e.into()),
        }
    }
    rustix::fs::fcntl_add_seals(
        &fd,
        SealFlags::SHRINK | SealFlags::GROW | SealFlags::WRITE | SealFlags::SEAL,
    )?;
    Ok(fd)
}

fn send_packet(socket: impl AsFd, packet: &[u8], fd: Option<&OwnedFd>) -> std::io::Result<()> {
    let mut space = [MaybeUninit::<u8>::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    let fds: Vec<BorrowedFd<'_>> = fd.iter().map(|f| f.as_fd()).collect();
    if !fds.is_empty() && !control.push(SendAncillaryMessage::ScmRights(&fds)) {
        return Err(std::io::Error::other(words::NO_ROOM_DESCRIPTOR));
    }
    let sent = rustix::net::sendmsg(
        socket,
        &[std::io::IoSlice::new(packet)],
        &mut control,
        SendFlags::NOSIGNAL | SendFlags::DONTWAIT,
    )?;
    if sent != packet.len() {
        return Err(std::io::Error::other(words::REQUEST_SENT_PART));
    }
    Ok(())
}

/// One packet from the helper, its descriptors already close-on-exec.
#[derive(Debug)]
struct Packet {
    bytes: Vec<u8>,
    fds: Vec<OwnedFd>,
}

/// Why no packet could be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Broken {
    Closed,
    Failed,
    Truncated,
    Foreign,
}

impl Broken {
    fn text(&self) -> &'static str {
        match self {
            Self::Closed => words::CLOSED_SOCKET,
            Self::Failed => words::SOCKET_FAILED,
            Self::Truncated => words::TRUNCATED_REPLY,
            Self::Foreign => words::REPLY_CONTROL_MESSAGE_OTHER_THAN_DESCRIPTORS,
        }
    }
}

/// The next packet, `None` while none is waiting. Where the read reports
/// that the helper closed its end, the host reads again, so that a packet
/// waiting in front of the end is not lost; [`past_the_end`] says why.
fn receive(socket: impl AsFd) -> Result<Option<Packet>, Broken> {
    past_the_end(&mut || look(socket.as_fd()))
}

/// What the reads of the helper's socket find, where `look` makes one read
/// without waiting: the first read's result, unless that read reported the
/// end of the socket while a packet still waited in front of the end.
///
/// Linux can report the end too soon. A read that does not wait checks in
/// turn for an error that the helper's close left, for a waiting packet,
/// and whether the helper has closed its end. The helper can send its last
/// packet and close between those checks, and the read then reports the
/// end with the packet still waiting. Where the helper closed with a
/// request unread, its close also leaves a reset error, which one read
/// reports once, in front of any waiting packet. The end is final, since
/// the helper can send nothing after it, so the reads after it see
/// everything the helper sent: after an end, a second read finds the
/// waiting packet, and where that read reports the reset instead, a third
/// read finds it. Here the reset and the end both read as
/// [`Broken::Closed`], so the host makes the third read where the second
/// reports either. Where they find no packet, the end stands.
fn past_the_end(
    look: &mut dyn FnMut() -> Result<Option<Packet>, Broken>,
) -> Result<Option<Packet>, Broken> {
    let first = look();
    if !matches!(first, Err(Broken::Closed)) {
        return first;
    }
    for _ in 0..2 {
        match look() {
            Err(Broken::Closed) => {}
            found @ (Ok(Some(_)) | Err(Broken::Truncated | Broken::Foreign)) => return found,
            Ok(None) | Err(Broken::Failed) => break,
        }
    }
    first
}

/// One read of the next packet, without waiting, `None` while none is
/// waiting. Every descriptor that arrives is received, so any it should
/// not carry is closed with it.
fn look(socket: BorrowedFd<'_>) -> Result<Option<Packet>, Broken> {
    let most = REPLY_FIXED
        .saturating_add(REPLY_FRAMES_MAX.saturating_mul(2))
        .saturating_add(REASON_MAX);
    let mut bytes = vec![0u8; most.saturating_add(1)];
    let mut space = [MaybeUninit::<u8>::uninit(); rustix::cmsg_space!(ScmRights(REPLY_FDS))];
    let mut control = RecvAncillaryBuffer::new(&mut space);
    let got = loop {
        match rustix::net::recvmsg(
            socket,
            &mut [IoSliceMut::new(&mut bytes)],
            &mut control,
            RecvFlags::DONTWAIT | RecvFlags::CMSG_CLOEXEC,
        ) {
            Ok(got) => break got,
            Err(rustix::io::Errno::INTR) => {}
            Err(rustix::io::Errno::AGAIN) => return Ok(None),
            // the helper closed its end with a request unread, as one that
            // idles out just as the request goes out does; its exit status
            // says whether that was honest
            Err(rustix::io::Errno::CONNRESET) => return Err(Broken::Closed),
            Err(_) => return Err(Broken::Failed),
        }
    };
    let mut fds = Vec::new();
    let mut foreign = false;
    for message in control.drain() {
        match message {
            RecvAncillaryMessage::ScmRights(received) => fds.extend(received),
            _ => foreign = true,
        }
    }
    if got
        .flags
        .intersects(ReturnFlags::TRUNC | ReturnFlags::CTRUNC)
    {
        return Err(Broken::Truncated);
    }
    if foreign {
        return Err(Broken::Foreign);
    }
    if got.bytes == 0 && fds.is_empty() {
        return Err(Broken::Closed);
    }
    bytes.truncate(got.bytes);
    Ok(Some(Packet { bytes, fds }))
}

/// The picture of an OK reply in `fd`, checked before any of it is read: a
/// size within `max-graphic-size` and the budget, and the size the request
/// described if it did; for an animated GIF's frames, those past the first
/// within the request's `max_frame_bytes`; a regular file; its seals,
/// before its size, since until the shrink seal holds the helper could cut
/// the file under a mapping and fault the root process; then exactly the
/// frame count times a picture's bytes. Nothing is
/// read here: the handler reads the file once, after it has reserved the
/// picture's bytes ([`MemoryFile`]).
fn checked_file(
    fd: OwnedFd,
    header: &ReplyHeader,
    request: &Request,
) -> Result<ReplyFile, &'static str> {
    let (w, h) = (header.width, header.height);
    if w == 0 || h == 0 || w > request.largest.0 || h > request.largest.1 {
        return Err(words::REPLY_SIZE_OUTSIDE_MAX_GRAPHIC_SIZE);
    }
    if request
        .pixels
        .is_some_and(|d| (d.width, d.height) != (w, h))
    {
        return Err(words::REPLY_ANOTHER_SIZE_THAN_PIXELS_REQUEST);
    }
    if !(request.png || request.any_image || request.pixels.is_some()) {
        return Err(words::PICTURE_REQUEST_DID_ASK);
    }
    let frame = u64::from(w)
        .checked_mul(u64::from(h))
        .and_then(|n| n.checked_mul(4))
        .filter(|&n| n <= request.largest_bytes)
        .ok_or(words::REPLY_LARGER_THAN_BUDGET)?;
    let count = u64::try_from(header.delays.len().max(1)).unwrap_or(u64::MAX);
    let past = frame
        .checked_mul(count.saturating_sub(1))
        .ok_or(words::FRAMES_LARGER_THAN_FRAME_ALLOWANCE)?;
    if past > request.frames.map_or(0, |l| l.max_frame_bytes) {
        return Err(words::FRAMES_LARGER_THAN_FRAME_ALLOWANCE);
    }
    let bytes = frame
        .checked_mul(count)
        .ok_or(words::FRAMES_LARGER_THAN_FRAME_ALLOWANCE)?;
    let len = usize::try_from(bytes).map_err(|_| words::REPLY_LARGER_THAN_BUDGET)?;
    let st = rustix::fs::fstat(&fd).map_err(|_| words::REPLY_DESCRIPTOR_CANNOT_READ)?;
    if FileType::from_raw_mode(st.st_mode) != FileType::RegularFile {
        return Err(words::REPLY_DESCRIPTOR_REGULAR_FILE);
    }
    let seals = rustix::fs::fcntl_get_seals(&fd).map_err(|_| words::REPLY_FILE_NO_MEMORY_FILE)?;
    let mut need = SealFlags::SHRINK | SealFlags::GROW;
    if !header.pooled {
        // F_SEAL_FUTURE_WRITE does not stand in for F_SEAL_WRITE
        need |= SealFlags::WRITE;
    }
    if !seals.contains(need) {
        return Err(words::REPLY_MEMORY_FILE_SEALED);
    }
    let st = rustix::fs::fstat(&fd).map_err(|_| words::REPLY_DESCRIPTOR_CANNOT_READ)?;
    if u64::try_from(st.st_size).ok() != Some(bytes) {
        return Err(words::REPLY_MEMORY_FILE_EXACTLY_SIZE_ASKED);
    }
    Ok(ReplyFile::new(MemoryFile {
        fd,
        len,
        pooled: header.pooled,
    }))
}

/// A reply's checked memory file, read once when the handler asks: a
/// sealed one out of a read-only mapping, a pooled one with `pread` in
/// runs of [`RUN`] bytes through a buffer on the stack, so neither way
/// allocates anything the size of the picture.
#[derive(Debug)]
struct MemoryFile {
    fd: OwnedFd,
    len: usize,
    pooled: bool,
}

/// The bytes of a pooled file each `pread` run takes: a whole number of
/// pixels.
const RUN: usize = 16 << 10;

impl ReplySource for MemoryFile {
    fn bytes(&self) -> u64 {
        u64::try_from(self.len).unwrap_or(u64::MAX)
    }

    fn read(&self, sink: &mut dyn FnMut(&[u8])) -> bool {
        let read = if self.pooled {
            read_runs(&self.fd, self.len, sink)
        } else {
            read_mapped(&self.fd, self.len, sink)
        };
        if let Err(why) = &read {
            log::debug!("an image reply's memory file cannot be read whole: {why}");
        }
        read.is_ok()
    }
}

/// `len` bytes of `fd` from its start, with `pread`, handed to `sink` a
/// full run at a time; fewer fails.
fn read_runs(fd: &OwnedFd, len: usize, sink: &mut dyn FnMut(&[u8])) -> std::io::Result<()> {
    let mut run = [0u8; RUN];
    let mut done = 0usize;
    while done < len {
        let want = RUN.min(len.saturating_sub(done));
        let mut filled = 0usize;
        while filled < want {
            let at = u64::try_from(done.saturating_add(filled)).unwrap_or(u64::MAX);
            let into = run.get_mut(filled..want).unwrap_or_default();
            match rustix::io::pread(fd, into, at) {
                Ok(0) => return Err(std::io::Error::other(words::SHORT_READ)),
                Ok(n) => filled = filled.saturating_add(n),
                Err(rustix::io::Errno::INTR) => {}
                Err(e) => return Err(e.into()),
            }
        }
        sink(run.get(..want).unwrap_or_default());
        done = done.saturating_add(want);
    }
    Ok(())
}

/// The `len` bytes of the sealed memory file `fd`, handed to `sink` out of
/// a private, read-only mapping of it.
fn read_mapped(fd: &OwnedFd, len: usize, sink: &mut dyn FnMut(&[u8])) -> std::io::Result<()> {
    use rustix::mm::{MapFlags, ProtFlags};
    #[expect(
        unsafe_code,
        reason = "a read-only mapping of a sealed memory file, to copy it"
    )]
    // SAFETY: the kernel chooses the address, so the mapping overlaps no
    // memory Rust owns; the file is sealed against shrinking, which was
    // checked before its size, so every byte of the `len` mapped stays
    // backed until the mapping is undone below.
    let ptr = unsafe {
        rustix::mm::mmap(
            std::ptr::null_mut(),
            len,
            ProtFlags::READ,
            MapFlags::PRIVATE,
            fd,
            0,
        )?
    };
    #[expect(unsafe_code, reason = "the mapped bytes, read once")]
    // SAFETY: `ptr` starts a readable mapping of `len` bytes, alive until
    // the munmap below, and nothing writes through it; the sealed file
    // cannot be written either.
    sink(unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), len) });
    #[expect(unsafe_code, reason = "undoing the mapping made above")]
    // SAFETY: `ptr` and `len` are the mapping made above, and `sink` has
    // returned, so nothing holds the slice of it.
    let _ = unsafe { rustix::mm::munmap(ptr, len) };
    Ok(())
}
