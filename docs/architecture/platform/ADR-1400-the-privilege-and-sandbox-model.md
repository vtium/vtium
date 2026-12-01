---
contract: adr/v1
kind: decision
verb: constrain
capability: platform
basis:
  - operator: aaronsb
    level: directed
    said: "The kmscon security model works, for reasons vtium should not have to relearn."
    via: operator, in session, on the first draft of this record, relayed by the team lead
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "we are not recreating c in rust but instead the logic flow"
    via: operator, in session, on the first draft of this record, relayed verbatim by the team lead
  - operator: aaronsb
    level: directed
    said: "Let's be sure of kmscon architecture first before we confidently build something novel."
    via: operator, in session, on the first draft of this record, relayed verbatim by the team lead
  - operator: aaronsb
    level: guided
    said: "The record also covers the kmscon fork's security model: the nobody user, the systemd service and the rest."
    via: operator, in session, relayed by the team lead in this record's brief
    paraphrase: true
  - operator: aaronsb
    level: guided
    said: "vtium also works without them."
    via: operator, in session, the line after the one above, relayed by the team lead
    paraphrase: true
  - operator: aaronsb
    level: guided
    said: "The minspec work focuses on software more than on hardware. For now it is enough that vtium can be launched minimally with a plain unit script."
    via: operator, in session, relayed by the team lead
    paraphrase: true
  - operator: aaronsb
    level: guided
    said: "This has a side effect of avoiding building interdependencies."
    via: operator, in session, relayed verbatim by the team lead
  - operator: aaronsb
    level: guided
    said: "The aaronsb/kmscon fork's commits are the pattern for how vtium's security capabilities progress."
    via: operator, in session, pointing to the aaronsb/kmscon fork's commits as the pattern to follow; the team lead relayed this phrase only
    paraphrase: true
  - operator: aaronsb
    level: guided
    said: "Each convenience is used when present and is never required."
    via: the GitHub issue for building and judging vtium on ARM, comment of 2026-10-26, posted from the operator's account as the operator's direction; the wording is agent-written
  - upstream: "the C reference's kmscon at b1f7a7c5: kmscon ran as root for life, with setuid, setgroups, prctl and capset only in src/image_host.c:209-218; the login child was forked as root and ran `/bin/login -p` (src/misc/pty.c:261-269, 404-427); the units carried no hardening directive, and set `User=root` and `PAMName=kmscon` only in a libseat build (scripts/systemd/kmsconvt@.service.in, kmscon.service.in, meson.build:370-373)"
  - upstream: "kmscon ADR-103, the image helper: a separate process; its identity from logind or the pty's owner, never root by fallback; the pre-login account, then nobody; the child's setup; the file rules; and a login inside kmscon's greeter session treated as having no session of its own"
  - upstream: "the C fork's pull request that built the image helper (kmscon ADR-103 step 4b), the helper's progression in commit order: identity first (c8f02579, 2136ddfc, 6f9b0759), the host's distrust of the helper (79d765f1, a15d49ad, 935eec64), the path rules (58f21637, 76202204, 9ef29b7e, a7d475dc), the pre-login and root cases (735d12b7, f1a7f077, 2bd8013d, 75eaa582, fb991022); and the minimal build's refusal of an option turned on without its dependency (d30292fe)"
  - standard: "systemd.exec(5), systemd.resource-control(5) and pam_systemd(8), systemd 262: what a unit's directives apply to the processes it starts (external, not re-verified here)"
  - precedent: ADR-1000
  - operator: aaronsb
    level: directed
    said: 'sd-bus behind the logind Cargo feature, plus a fallback: when logind is not running or the feature is off, vtium writes mem to /sys/power/state as root, so the minspec build suspend key works too'
    via: operator decision on grab-suspend in the work on vtium's configuration and terminal wiring, 2026-10-27, relayed by the team lead; paraphrased in the relay
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: advisor
    said: "Sound carry-forward; fix the opt-in logind default and two never-silent sentences before acceptance. D1-D3 serve the operator's intent. Drift: logind opt-in left packaged image builds on logind hosts with the weaker pty-owner identity, against the C reference's sd_login=auto. Overstated: file media before login were logged at debug only; the gid-0 rule held only when not root. Unverified: the root table's kernel conditions."
    via: skeptic subagent (claude-opus-5-5), the operator's requested second opinion, 2026-10-26; read the C reference's working tree and systemd.exec(5); kernel source unreachable
  - operator: aaronsb
    said: "Yes to both probes: vtium runs as root and installs the same kind of unit as the C reference, and root's image files are read as root until the image helper's issue says otherwise."
    via: operator, in session 2026-10-26, after reading the record and the second opinion
    covers: [as the C reference, root's images]
    paraphrase: true
  - operator: aaronsb
    said: "Accepted: the file that holds the login key gets the head file's ownership check."
    via: the operator's answers in conversation with the team lead, 2026-10-29, relayed in the team lead's brief; the wording is the team lead's
    paraphrase: true
  - operator: aaronsb
    said: "localed, minspec xkb (Recommended)"
    via: the question tool in the steering session, 2026-11-10, card 1b question Q10
  - operator: aaronsb
    said: "Both leans (Recommended)"
    via: the question tool in the steering session, 2026-11-10, card 1b question Q12
  - operator: aaronsb
    said: "Accept all five (Recommended) [vtium.conf's xkb-* keys win over localed; the PAM file is named vtium]"
    via: the question tool in the steering session, 2026-11-10, on the record agent's calls for card 1b
  - operator: aaronsb
    said: "Accept mixed (Recommended)"
    via: the question tool in the steering session, 2026-11-10, on KillMode=mixed in the libseat build
  - operator: aaronsb
    said: "so we need to probably not read the x11 layout, what happens on a system without x?; asked to choose a source order: Console keymap, then X11 (Recommended)"
    via: the question tool in the steering session, 2026-11-10, on the keyboard layout's source
  - operator: aaronsb
    said: "we should hold this until 1b is fixed. libseat is new territory for us, and writing it up as an issue to fix later won't help us"
    via: the question tool and chat in the steering session, 2026-11-10, on the libseat build's login sessions
  - operator: aaronsb
    said: "I'm leaning towards scope per login"
    via: the question tool and chat in the steering session, 2026-11-10, on the libseat build's login sessions
  - operator: aaronsb
    said: "I'm ok with just more instances in order to maintain scope per login."
    via: the question tool and chat in the steering session, 2026-11-10, on the libseat build's login sessions
  - operator: aaronsb
    said: "Yes and yes"
    via: chat in the steering session, 2026-11-11, on reading /etc/default/keyboard for Debian and Ubuntu
  - operator: aaronsb
    said: "why not 'vtium console enable --seat' and 'vtium console enable --direct' and 'vtium console enable' returns the type of system it likely is (offering an opinion on wether to run as seat or direct)"
    via: the question tool in the steering session, 2026-11-11, seat-mode packaging question Q13, on the names of the two ways of running from one package
  - operator: aaronsb
    said: "Greeter (Recommended)"
    via: the question tool in the steering session, 2026-11-11, card 1b question Q16, on the logind class of vtium's own PAM session in seat mode
  - operator: aaronsb
    said: "A root broker and a drawer without root, in both modes (the research's design A) [D4]. In direct mode the broker serves the devices as a seat manager would; under logind or seatd the seat manager serves them, and the broker keeps only login, the helpers, the power keys and reaping. The drawer speaks one device protocol in both modes, and the broker takes login's command line from its own trusted configuration, never from the drawer."
    via: the maintainer, in the steering session, 2026-11-13
    paraphrase: true
  - operator: aaronsb
    said: "Plan for one drawing process per session, over one drawer for all sessions, so that a compromised session's process cannot reach another session's terminal, such as a root shell or a password typed at a login prompt [D4, one process for each session]."
    via: the maintainer, in the steering session, 2026-11-13
    paraphrase: true
  - operator: aaronsb
    said: "Open question 1 [which account each process runs as]: (a), one account for the compositor and one shared by all session processes, each session process not dumpable and in its own landlock domain."
    via: the maintainer, in the steering session, 2026-11-13
    paraphrase: true
  - operator: aaronsb
    said: "Your leans on the broker questions are correct and I accept all of them"
    via: the maintainer, in the steering session, 2026-11-13
  - operator: aaronsb
    said: "In seat mode the broker stops making KDSETMODE and KDSKBMODE; logind and seatd make them. The broker keeps VT_ACTIVATE until a check covers switching through libseat [D4, open question 3, after checks 1 and 2]."
    via: the maintainer, in the steering session, after the tier 3 checks, 2026-11-13
    paraphrase: true
  - operator: aaronsb
    said: "Under a seat manager, vtium accepts that the VT's keyboard comes back in K_UNICODE; the broker does not restore the saved mode there. In direct mode the broker still restores it [D4, when the drawer dies]."
    via: the maintainer, in the steering session, after the tier 3 checks, 2026-11-13
    paraphrase: true
  - operator: aaronsb
    said: "Per-session processes (slice 3) require Linux 6.12 (landlock ABI 6 with LANDLOCK_SCOPE_SIGNAL and LANDLOCK_SCOPE_ABSTRACT_UNIX_SOCKET). On an older kernel vtium keeps one drawer for all sessions, as slice 1 builds it, and the security page says what the split protects there [D4, slice 3 and the limits, after check 8]."
    via: the maintainer, in the steering session, after the tier 3 checks, 2026-11-13
    paraphrase: true
  - operator: aaronsb
    said: "In slices 1 and 2 the drawer gets basic hardening: no-new-privileges, an empty bounding set, its ids read back, not dumpable, and PR_SET_PDEATHSIG; no seccomp or landlock yet. A design study follows on hardening kept out of the main program, in a crate of security profiles chosen by hardware class or driver, with detection modules others can add, after the model of lm-sensors, starting from precedent and criteria."
    via: the maintainer's answers to the privilege split's gap-check, 2026-11-21, relayed by the steering session, question 1
    paraphrase: true
  - operator: aaronsb
    said: "The accounts are vtium for the drawer, later the compositor, and vtium-session for the session processes. When an account is missing, vtium runs as one process, as today, and logs one line."
    via: the maintainer's answers to the privilege split's gap-check, 2026-11-21, relayed by the steering session, question 2
    paraphrase: true
  - operator: aaronsb
    said: "When vtium starts without root there is no broker; vtium runs as one process, as today."
    via: the maintainer's answers to the privilege split's gap-check, 2026-11-21, relayed by the steering session, question 3
    paraphrase: true
  - operator: aaronsb
    said: "Add the missing messages to D4's lists before slice 1 builds: take and release a card for the wake-up retry and a failed wake-up, restore the VT's modes, SIGWINCH to a pty, stop a helper, and the size and two environment hints when opening a session."
    via: the maintainer's answers to the privilege split's gap-check, 2026-11-21, relayed by the steering session, question 4
    paraphrase: true
  - operator: aaronsb
    said: "The broker waits 10,000 ms for the drawer at a release, a constant in the code and not a vtium.conf key. A hung drawer stalls a VT switch away for up to 10 s."
    via: the maintainer's answers to the privilege split's gap-check, 2026-11-21, relayed by the steering session, question 5
    paraphrase: true
  - operator: aaronsb
    said: "The seam refactor between the terminal side and the drawing side is a card of its own, beside slice 2; D4's note changes."
    via: the maintainer's answers to the privilege split's gap-check, 2026-11-21, relayed by the steering session, question 6
    paraphrase: true
  - operator: aaronsb
    said: "vtium blank signals the broker, which passes the order to the drawer."
    via: the maintainer's answers to the privilege split's gap-check, 2026-11-21, relayed by the steering session, question 7
    paraphrase: true
  - operator: aaronsb
    said: "Seat mode's unit drops PAMName= and goes back to KillMode=process; the broker opens the drawer's greeter session; tier 3 measures it; D3's notes change."
    via: the maintainer's answers to the privilege split's gap-check, 2026-11-21, relayed by the steering session, question 8
    paraphrase: true
  - operator: aaronsb
    said: "The package adds the drawer's account to seatd's group; tier 3 checks it."
    via: the maintainer's answers to the privilege split's gap-check, 2026-11-21, relayed by the steering session, question 9
    paraphrase: true
  - operator: aaronsb
    said: "Keeping the terminal modes through a restart lands in slice 3; a restarted vtium sends a focus-in to each shown console whose kept modes have mode 1004 on, and D16 is amended."
    via: the maintainer's answers to the privilege split's gap-check, 2026-11-21, relayed by the steering session, question 10
    paraphrase: true
  - operator: aaronsb
    said: "A restart keeps every terminal mode, the keyboard protocol's flags, the cursor's visibility and style, and the active screen; not the contents, margins, tab stops, character sets, title or palette."
    via: the maintainer's answers to the privilege split's gap-check, 2026-11-21, relayed by the steering session, question 11
    paraphrase: true
  - operator: aaronsb
    said: "The broker exits with the drawer's own status; a drawer killed by a signal counts as a failure."
    via: the maintainer's answers to the privilege split's gap-check, 2026-11-21, relayed by the steering session, question 12
    paraphrase: true
  - operator: aaronsb
    said: "The drawer reads vtium.conf itself; vtium check-config warns when the drawer's account cannot read it."
    via: the maintainer's answers to the privilege split's gap-check, 2026-11-21, relayed by the steering session, question 13
    paraphrase: true
  - operator: aaronsb
    said: "READY=1 goes out once the broker holds the VT, ADR-1500 D7 unchanged; the drawer's ready ends a start bound, and without it the broker restores the VT and fails."
    via: the maintainer's answers to the privilege split's gap-check, 2026-11-21, relayed by the steering session, question 14
    paraphrase: true
  - operator: aaronsb
    said: "I feel like refusing and keep going is better than stopping the drawer, because it's less likely to be a 'denial of service' style attack that way"
    via: the maintainer, answering the steering session's question through the question tool on what the broker does with a message it refuses, 2026-11-24
  - operator: aaronsb
    said: "A: split behind a feature (Recommended)"
    via: "the steering session's question tool, 2026-11-25, on the privilege split and the minspec size budget; the option read: \"the root/drawer split builds only behind a cargo feature that minspec leaves out, so minspec stays one process and drops the split's ~32 KB (it sat 56 B under tier 3's 4,390,912 B budget); packaged builds and make vt-accept's defaults keep the split\"; the option wording is the steering session's"
    paraphrase: true
  - operator: aaronsb
    said: "one process with a seat manager. but, let's remember to make it work on systems that dont have a seat manager"
    via: question tool, 2026-11-25
  - operator: aaronsb
    said: "Slices 2 and 3 now"
    via: the maintainer, answering the gap-check of the privilege split's second and third slices, 2026-11-30, relayed by the steering session
  - operator: aaronsb
    said: "I am focusing kernel forward so the minimum kernel version that supports our security features is our floor"
    via: the maintainer, answering the gap-check of the privilege split's second and third slices, 2026-11-30, relayed by the steering session; the answer drops the branch in which an older kernel keeps one drawer for every session
  - operator: aaronsb
    said: "Two seat units (Recommended)"
    via: "the interview of 2026-11-30, question tool; row 1, asked first in the maintainer's words \"would a console login use a pam module, and would writing our own be sensible or more surface to exploit?\", then told that vtium would be a PAM client and not a module, and that PAMName= keeps PAM's modules in systemd's process; the option read: a second seat unit with PAMName= for a vtium that cannot split, and the split's own unit"
    covers: [one-process seat mode]
  - operator: aaronsb
    said: "Loose it as today, but for code complexity reasons. A redraw of an application handles most cases. … The scroll back loss is a good tradeoff over more footprint so I lean loose it as today"
    via: the interview of 2026-11-30, question tool; row 2, on keeping each console's terminal state through a restart in a memory file the broker holds; the lean was to keep it
    covers: [kept state]
  - operator: aaronsb
    said: "Shared memory 10 percent budget"
    via: the interview of 2026-11-30, question tool; row 3, on how the screen crosses from a session process to the compositor; the maintainer asked whether shared memory is a common pattern and was told that Wayland's shm buffers, X11's MIT-SHM and PipeWire use it, mapped read-only and sealed
    covers: [the screen's wire]
  - operator: aaronsb
    said: "A warning level note"
    via: "the interview of 2026-11-30, question tool; row 4, on what check-config says of stations on a vtium that runs no session processes; the lean was a note with no error; the maintainer asked whether vtium can run several session processes yet and was told no: the first slice has the broker and one drawer for every session, and the third slice adds a process for each session"
    covers: [stations]
  - operator: aaronsb
    said: "Accept all (Recommended) [the confident leans: below the floor vtium starts as one process and logs it; the drawer's mode by an exec argument; the broker makes each login's scope; each package adds the drawer's account to seatd's group; one-process vtium keeps the session side in process; confinement order namespaces, landlock, seccomp with its own record]"
    via: the interview of 2026-11-30, question tool; row 5, the steering session's six confident leans on the split as one bundle; the bracketed list is the steering session's summary of the option
    covers: [below the floor, the drawer's mode, login scopes, seatd's group, the session side in one process, confinement order]
observable:
  - "The login child's `/proc/<pid>/fd` holds 0, 1 and 2 only, after exec"
  - "The helper's `/proc/<pid>/status` shows the session's uid and `NoNewPrivs: 1`, and at a root login prompt with no logind no helper runs as root"
  - "`ldd` on the minspec build lists no libsystemd, libelogind or libseat"
  - "On tier 3, a user logged in through vtium's unit runs sudo"
status: accepted
date: 2026-10-26
deciders:
  - aaronsb
related: []
---

# ADR-1400: The privilege and sandbox model

## Summary

- **Decided:** vtium carries the C reference's security model forward as its logic flow, not its C. The main process holds root for life, launched by a plain unit, an init script or by hand, and forks the login child as root to run `/bin/login`; nothing else drops. Image media are read and decoded in a helper process following the C reference's flow, as the session's user and never as root by fallback. The units keep getty's ordering and TTY settings, as the C reference's did, and set no hardening directive, since the login session would inherit it. They differ from the C reference's units in one place: under a closed head-file policy, the getty fallback skips the getty (ADR-1401 D9). logind and libseat are an optional layer, each a Cargo feature, and vtium runs without them as the C reference did. vtium departs only where the C reference had a listed defect or gap: a test of the login child's descriptors, the helper controls that the image helper's issue does not yet list, and the shared-memory unlink consequence. D4 replaces root for life with a split. A small root broker keeps the jobs that need root, and the processes that read the sessions' output and draw run without root, one for each session in the end. D4's first slice is built: where no seat manager serves the seat, a vtium built with the `split` feature runs as the broker and one drawer. vtium runs as one process, as D1 says, when it starts without root, when the build lacks `split`, on a machine without the drawer's account, on a seat that seatd or logind serves until the second slice is built, and on a kernel below vtium's floor from the third slice on. The second and third slices are built next, in that order, and the drawer's confinement follows the third. vtium's kernel floor is the oldest kernel that has every security feature vtium uses, today Linux 6.12 with landlock ABI 6. vtium tests it at run time by the landlock ABI the kernel reports, and it takes effect when the third slice lands. vtium then has two shapes: one process, and the full split with a process for each session. Seat mode has two units. On `vtium-seat@.service`, systemd opens vtium's logind session through `PAMName=` for a vtium that runs as one process. On the split's own seat unit, the broker opens the drawer's session. A restart of vtium keeps each console's session and drops its terminal state, the screen, the scrollback and the modes, as vtium does today.
- **Trades away:** Wherever vtium runs as one process, a defect in the code that reads the pty stream runs as root, as it did in the C reference. The unit uses none of systemd's sandboxing. Under D4, the broker and its protocol are new privilege code, and each VT switch costs a round trip between two processes. Once the third slice lands, a machine whose kernel is below the floor gets no split at all, where the first slice splits on any kernel. A restart loses each console's screen, scrollback and modes, and only the program's own redraw brings them back.
- **One-way?** No. D4 is built in slices, and the first slice is shaped so that the later ones do not undo it.
- **Probes:**
  - *Confident (as the C reference):* vtium runs as root and installs the same kind of unit as the C reference, and changes only where the C reference had a known gap.
  - *Not confident (root's images):* when root logs in on a vtium console on a system running logind, image files root's programs name are still read as root, as the C reference allowed, until the image helper's issue says otherwise.
  - *Confident (below the floor):* on a kernel below the floor, vtium still starts, as one process, and logs that the kernel is below its floor. It does not refuse to start, because a getty replacement that refuses leaves its VT with no login ("The kernel floor"). (Answered 2026-11-30; see `considered`.)
  - *Not confident (one-process seat mode):* a vtium that runs as one process in seat mode keeps a unit of its own, `vtium-seat@.service` with `PAMName=`, so that systemd opens its greeter session and vtium links no PAM code. The split runs on a second seat unit without `PAMName=` ("Seat mode under the split"). (Answered 2026-11-30; see `considered`.)
  - *Confident (the drawer's mode):* the drawer learns whether it runs in direct mode, under seatd or under logind from an argument the broker gives it at its exec, beside the role and the VT it already gets that way. (Answered 2026-11-30; see `considered`.)
  - *Confident (login scopes):* in seat mode the broker makes each login's systemd scope, as vtium in one process does today. (Answered 2026-11-30; see `considered`.)
  - *Confident (seatd's group):* each distribution's package adds the drawer's account to the group of seatd's socket on that distribution, and the sysusers file vtium ships for every distribution names no such group. (Answered 2026-11-30; see `considered`.)
  - *Not confident (kept state):* a restart keeps each console's session and drops its terminal state, the screen, the scrollback and the modes, as vtium does today, so no memory file holds a console's state ("The third slice's design"). (Answered 2026-11-30; see `considered`.)
  - *Not confident (the screen's wire):* the screen crosses through a memory file for each console that the compositor maps read-only, with a fixed-size message for each frame, and a full-screen frame costs at most 10% over the one-process build's frame time. (Answered 2026-11-30; see `considered`.)
  - *Confident (the session side in one process):* a vtium that runs as one process keeps the session side in that process and passes it the same values that cross the socket under the split, with no encoding. (Answered 2026-11-30; see `considered`.)
  - *Confident (confinement order):* the drawer's confinement comes in three steps, namespaces, then landlock, then seccomp profiles, and the profiles get a decision record of their own. (Answered 2026-11-30; see `considered`.)
  - *Not confident (stations):* a head file with several heads under the closed policy, on a vtium that runs no session processes, gets a `check-config` warning that its stations share one trust domain, and vtium still starts with it. (Answered 2026-11-30; see `considered`.)
- **Inversion:** Between "port the C reference's C" and "design a novel privilege model" (a root parent with an unprivileged terminal process, a sandboxed unit). The answer is neither: the C reference's logic flow, in idiomatic Rust, with fixes only where the C reference's own trackers listed a defect or gap. Since 2026-11-13 the answer moves to the second end in one part: D4 separates a root parent from the processes that read output. The unit still sets no sandboxing directive.

> Edited 2026-11-13: the maintainer decided the privilege split of D4 (`considered`, 2026-11-13). The Summary did not name D4. "Trades away" ended at "The unit uses none of systemd's sandboxing.", "One-way?" read "No. A privilege split stays open (Alternatives), and nothing here forecloses it.", and the inversion ended at "listed a defect or gap."

> Edited 2026-11-22: the maintainer answered the gap-check's fourteen questions on the privilege split on 2026-11-21 (`considered`, 2026-11-21, questions 1 to 14), and D3 and D4 take each answer where it belongs. The Summary's "Decided" did not say when vtium runs as one process.

> Edited 2026-11-30: the maintainer put the second and third slices next and set vtium's kernel floor (`considered`, 2026-11-30), and the open design of the second and third slices is written into D4 as leans, each a probe for the maintainer to read. "Decided" ended: "on a machine without the drawer's account, and, until the second slice is built, on a seat that seatd or logind serves." "Trades away" ended at "a round trip between two processes." The probes from "below the floor" on are new.

> Edited 2026-11-29: D4's first slice is built, so the Summary says where vtium splits and where it runs as one process (the maintainer's decision of 2026-11-29 on the architecture review). "Decided" ended at "A vtium started without root, or on a machine without the drawer's account, runs as one process. Until D4's first slice is built, vtium runs as D1 says.", and "Trades away" began "A defect in the code that reads the pty stream runs as root, as it did in the C reference, until D4's first slice is built." The body is as written.

> Edited 2026-11-30, later: the maintainer answered the ten probes from "below the floor" on, in an interview through the question tool (`considered`, 2026-11-30). Seven take the lean. Two overrule it: seat mode keeps two units, and a restart keeps no terminal state. One changes its level: the stations get a `check-config` warning, not a note. The probe *one-process seat mode* read: "once the seat unit drops `PAMName=`, a vtium that runs as one process on `vtium-seat@` opens its own greeter session through the same PAM code the broker uses ("Seat mode under the split")." The probe *kept state* read: "each console's kept terminal state waits in a memory file of its own, which the broker keeps beside the console's pty master in systemd's store or with the holder, and never reads ("The third slice's open design")." The probe *stations* read "gets a `check-config` note that its stations share one trust domain, and no error." "Decided" ended at "the full split with a process for each session.", and "Trades away" ended at "where the first slice splits on any kernel."

## Context

The C reference ran as root for life, and SECURITY.md states the same for vtium today. Only its image helper changed identity. The fork's commits built the helper's protections in an order: who the helper runs as, then the host's distrust of the helper, then the path rules, then the pre-login and root cases. Its units carried no hardening.

vtium runs where there may be no systemd, logind, udev daemon or seat daemon, launched by a plain unit, an init script or by hand. The C reference already ran that way: its minimal build linked none of them but libudev, and its default build linked sd-login only when images were built and the library was present.

On 2026-11-13 the kernel check that D1 asked for was made, against the source of Linux 7.2.14. It read the check the kernel makes for each operation that vtium needs root for. Some checks look at the calling process on every call, so a process without root cannot make that call with a descriptor that root passed it. Other checks happen only when a file is opened, so a process without root can use a descriptor that a root process opened and passed on. D1's table now gives the result, and D4's split is built on it.

## Decision

### The layers, carried forward

The C reference's layers, in its order, each optional above L0:

| Layer | Adds | Builds on | Build layer, issue | Without its convenience |
|---|---|---|---|---|
| L0, the baseline | Root for life; the VT, DRM or fbdev, and evdev opened directly; the login child holding only fds 0-2; the reply rule and every bound | nothing | minspec; the terminal's modes and replies, the displays, the VT and input, the pty and event loop, and the configuration and wiring | Uses none, as the C reference's minimal build used none but libudev. |
| L1, the helper | Reading and decoding image media as the session's user, with the identity modes below (feature `images`) | L0 | images; the image helper and its sandbox | No logind: the identity is the pty's owner, as in the C reference. No pre-login account: `nobody`, then refused, as in the C reference. |
| L2, logind and libseat | The helper's identity from logind, through sd-login, `key-suspend` through logind's `Suspend`, and the system's keyboard layout from localed when the console keymap gives none, each through sd-bus (feature `logind`); the cards, the keyboards and pointers, and VT switching through libseat (feature `libseat`), from seatd, or from logind in seat mode (D3) | L0, L1 | seat; the image helper, libseat seats, and the configuration and wiring | A build without the feature, or a system where logind or the seat daemon is not running, behaves as L0 and L1, as the C reference did with logind absent and libseat off by default; `key-suspend` writes `mem` to `/sys/power/state` as root, and the keyboard layout comes from the console keymap, else xkb's default, unless vtium.conf sets one. |

The units and the sysusers file are installed files, never a layer: a hand launch needs none of them (D3).

> Edited 2026-11-10: the maintainer decided that a libseat build opens the input devices through the seat too, and that the keyboard layout follows localed in the builds that link logind (`considered`, 2026-11-10, card 1b questions Q10 and Q12). L2's row named devices and VT switching through libseat, and no keyboard layout.

> Edited 2026-11-10, later: the maintainer put the console keymap before localed's X11 layout, in every build (`considered`, 2026-11-10, on the keyboard layout's source). L2's row read "the system's keyboard layout from localed", and "the keyboard layout is xkb's default unless vtium.conf sets one".

> Edited 2026-11-11: the maintainer decided that one install offers two ways of running, chosen for each VT when vtium is turned on (`considered`, 2026-11-11, on seat-mode packaging; D3). L2's row read "VT switching through libseat (feature `libseat`)", with no source named.

### Each convenience is a Cargo feature

- `images` brings the helper. No build has images without it.
- `logind` reads sessions through sd-login, from libsystemd or libelogind. It is on wherever `images` is in the default feature set, as the C reference's `sd_login=auto` linked sd-login whenever images were built and the library was present; it is used at run time only when logind is running. A build with `images` and without `logind` is an explicit choice for hosts without libsystemd or libelogind, and on a logind host it falls back to the pty's owner, which kmscon ADR-103 rejected as the first identity source because root can chown a pty; vtium lists that build as a departure. (Added 2026-10-26, from the advisor's review.)
- `logind` also calls logind's `Suspend` for `key-suspend` through sd-bus, from libsystemd 240 or later, else libelogind 241 or later, through pkg-config, with a 2 s bound on the answer. Where the bus has no logind and cannot start it, or the feature is off, vtium writes `mem` to `/sys/power/state` as root, from a shell it starts, so the loop still serves the VT's switch to the kernel's suspend console. That write passes logind's inhibitors and its `PrepareForSleep` signal by, so on a logind host a build without the feature suspends with no delay inhibitor held and no other session's lock-on-suspend run; a refusal from a running logind is never worked around. Every place vtium touches systemd, logind or PID 1, and what it does without them, is listed in [docs/systemd.md](../../systemd.md). (Added 2026-10-27, from the operator's decision in the work on vtium's configuration and terminal wiring. libelogind added 2026-10-28.)
- `libseat` takes the cards, the keyboards and pointers, and VT switching through libseat. vtium opens no input device itself in a libseat build.
- The system's keyboard layout, which an unconfigured vtium types with on every VT it claims, comes from three places, in this order. vtium.conf's `xkb-*` keys win where vtium.conf sets them (the agent's call, which the maintainer accepted on 2026-11-10). Next comes the console keymap, `KEYMAP=` in `/etc/vconsole.conf`, which vtium translates into the X11 layout, model, variant and options through systemd's table `/usr/share/systemd/kbd-model-map`, the table localed uses for the same translation. Every build reads the console keymap, the minspec build among them, and reading it needs no bus. When vconsole.conf sets no `KEYMAP=`, or the table has no row for it, `logind` reads localed's X11 layout, model, variant and options, through sd-bus from localed, the service behind `localectl`. A build without the feature then uses xkb's default layout, and vtium logs one line that names the keymap it could not translate. vtium reads the layout at its start, and a build with `logind` also follows a change to it while vtium runs. localed announces each change with the signal `PropertiesChanged` of `org.freedesktop.DBus.Properties` on its object `/org/freedesktop/locale1`. vtium watches for that signal from localed's bus name, and when the signal names one of localed's keyboard properties, vtium reads the layout again in the order it uses at its start. It reads the files again too, because `localectl set-keymap` rewrites `/etc/vconsole.conf` before localed announces the change. vtium.conf's `xkb-*` keys still win. When the layout that results differs from the one in use, every keyboard takes the new keymap and vtium logs one line. When localed cannot be read, the keymap stays as it is. A build without the feature reads the layout once, at its start.

> Edited 2026-11-10: the maintainer decided the input devices and the keyboard layout (`considered`, 2026-11-10, card 1b questions Q10 and Q12). The `libseat` bullet read: "`libseat` takes devices and VT switching through libseat.", and the list named no keyboard layout.

> Edited 2026-11-10, later: the maintainer asked what happens on a system without X, and put the console keymap before localed's X11 layout in every build (`considered`, 2026-11-10, on the keyboard layout's source). The layout bullet read: "`logind` also reads the system's keyboard layout from localed, the service behind `localectl`, through sd-bus. localed's X11 layout, model, variant and options give the layout an unconfigured vtium types with, on every VT it claims. vtium.conf's `xkb-*` keys win over localed's values where vtium.conf sets them … A build without the feature, the minspec build among them, uses xkb's default layout unless vtium.conf sets one."

> Note 2026-11-11: Debian and Ubuntu keep the console's layout in `/etc/default/keyboard`, which console-setup reads, and not in `/etc/vconsole.conf`. The file holds the layout in XKB's own names, as `XKBMODEL`, `XKBLAYOUT`, `XKBVARIANT` and `XKBOPTIONS` (keyboard(5), keyboard-configuration 1.242~deb13u1). The maintainer approved reading it as a source of its own (`considered`, 2026-11-11, "Yes and yes"). It comes after the console keymap and before localed, in every build, and vtium takes its values as they are, with no translation. vtium reads the file as the shell that setupcon sources it with reads it: one assignment a line, a value bare or quoted, `#` comments, and the last assignment of a name winning. An empty value counts as unset, and a file with no `XKBLAYOUT` passes the choice on to localed. So the order is: vtium.conf's `xkb-*` keys, the console keymap through kbd-model-map, `/etc/default/keyboard`, localed in a build with `logind`, and xkb's default.

> Edited 2026-11-11, later: the work that follows the system's layout made vtium follow a change to it while vtium runs, in a build with `logind`, as ADR-1000's row `platform.system-layout-follow` plans. The layout bullet's last sentence read: "The work that follows the system's layout decides whether vtium also follows a change that localed or vconsole.conf makes while vtium runs."

- A feature turned on without the C library it binds fails the build with a message naming the library, as the C reference's minimal build refused an option without its dependency. The minspec build links none of them.

> Edited 2026-11-07: the maintainer renamed vtium.conf's key bindings to more accepted terms, in their words "lets fix the vocabulary to more accepted terms" and "key bindings seems right" (ADR-1005 D10). The suspend key, named `grab-suspend` in the table of layers and in this list, is `key-suspend`; vtium still reads `grab-suspend` as `key-suspend` and reports the line.

### D1: who holds root, and for how long

The main process holds root for life, as the C reference's did. It forks the login child as root, made a session leader with the pty as its controlling terminal, to run `/bin/login -p` with the environment reset; nothing else drops privilege. D4 replaces this with a split, built in slices. Until D4's first slice is built, this paragraph describes vtium.

The table lists each operation that needs root, or that needs a file only root may open, with the check the kernel makes for it. Each check was read in the source of Linux 7.2.14 (the note below the table). A check *at open* happens once, when the file is opened. After that, any process that holds the descriptor can use the file, including a process without root that received the descriptor over a Unix socket. A check *on each call* looks at the process that makes the call, every time, so a passed descriptor does not carry it. File modes are the development machine's.

| Operation | The kernel's check | Can a process without root use a descriptor root passed it? | When it repeats | In seat mode |
|---|---|---|---|---|
| Opening the VT (`Tty::open`), and finding a free VT through `/dev/tty0` (`Tty::find`) | At open. `/dev/ttyN` is `root:tty 0600`, and `/dev/tty0` is `0620`. `VT_OPENQRY` has no check of its own. | Yes | At start | vtium still opens its VT. |
| `VT_SETMODE`, `VT_RELDISP`, `VT_ACTIVATE`, `KDSETMODE` and `KDSKBMODE` (`vt/kernel.rs` in vtium-platform) | On each call. The VT must be the caller's controlling terminal, or the caller must have `CAP_SYS_TTY_CONFIG` (`vt_ioctl` in `drivers/tty/vt/vt_ioctl.c`). Who owns the tty's file does not matter. | No | `VT_RELDISP` at each release and acquire, `VT_ACTIVATE` at each switch key, and the others at start, at each retake and at exit | Today vtium calls `KDSETMODE` and `KDSKBMODE` at each enable and disable (`tty_graphics` and `tty_text` in `seat.rs`), and `VT_ACTIVATE` when its VT is not shown (`activate` in `seat.rs`). logind and seatd make `KDSETMODE` and `KDSKBMODE` themselves (D4's checks 1 and 2), so under D4 only `VT_ACTIVATE` stays, and the broker makes it. |
| The VT calls that only read (`VT_GETSTATE`, `KDGKBMODE`, `VT_GETMODE`), termios, `tcflush` and the bell | None beyond the open file | Yes | Each turn | The same |
| The switch signals | The kernel sends them, as privileged, to the process that called `VT_SETMODE`, whatever its user | Not a descriptor | Each switch | The seat manager receives them. |
| Opening a DRM card (`Vt::open_device`, and the driver probe in `udev.rs`) | At open. Cards are `root:video 0660`, with an ACL for the active user. | Yes | At start and at each hotplug | The seat manager opens it. |
| Setting and dropping DRM master (`set_master` and `drop_master` in `display/card.rs`, called from `try_wake` and `release_master` in `display/drm2d.rs`) | On each call. The caller needs `CAP_SYS_ADMIN`, unless the file has been master and the process id recorded on the file is the caller's (`drm_master_check_perm` in `drivers/gpu/drm/drm_auth.c`). The recorded id stops moving once the file first becomes master. | No, for a file that a root process opened or made master | At each acquire and release, and at each retry of a wake-up | The seat manager does it. |
| KMS calls: atomic commits, page flips and `SETCRTC` (`display/card.rs`) | On the file, not the caller: the file must hold master (`drm_ioctl_permit` in `drivers/gpu/drm/drm_ioctl.c`). Dumb buffers and `ADDFB2` need no master. | Yes, while the file holds master | Each frame | The same |
| The GPU's render node, and fbdev's mode and blank calls | At open. `renderD*` is `0666`, and fbdev is `root:video 0660`. | Yes | At start | The same |
| Opening the input devices (`Evdev::open`) | At open. The devices are `root:input 0660`, and no evdev call checks its caller. `EVIOCREVOKE` revokes the file description, so every copy of the descriptor stops working. | Yes | At start, at each hotplug, and at each acquire: `Input::sleep` closes every device and `Input::wake_up` opens them again | The seat manager opens and revokes them. |
| Listening to udev's events | Any process may listen. | Not needed | — | The same |
| Making a session's pty (`Pty::start`) | No privilege. `/dev/ptmx` is `0666`, the pty's slave belongs to the user who made the pty, and `TIOCSCTTY` needs only a session leader. | Yes | Each session | The same |
| Running `/bin/login` (`child.rs`) | `login` is not setuid. It calls `setgroups`, `setuid`, `fchown` and `vhangup`, which need `CAP_SETGID`, `CAP_SETUID` and `CAP_SYS_TTY_CONFIG` among root's capabilities. | No. The process that runs `login` must hold root when it does. | Each session | Still root |
| Signalling and reaping a session's processes (`pidfd_send_signal` in `pty.rs`, and `waitid`) | On each call. The caller needs the same user as the target, or `CAP_KILL` (`kill_ok_by_cred` in `kernel/signal.c`). A pidfd gives no extra right, and only the parent can wait for a child. | No | At each session's end and hang-up | Still root |
| Starting a helper as another user (`child` and `drop_bounding_set` in `image_helper/start.rs`, and `nobody` in `helper.rs`) | `CAP_SETUID` and `CAP_SETGID`, and `CAP_SETPCAP` to drop the bounding set | Not a descriptor | Each helper start | Still root |
| `key-reboot` and `key-power-off` (`power.rs` in vtium-platform) | Signalling PID 1 needs root's user id or `CAP_KILL`, and `reboot(2)` needs `CAP_SYS_BOOT`. | No | Each press | Still root |
| `key-suspend` without logind (`suspend` in `power.rs`) | At open. `/sys/power/state` is `0644` and root's. | A descriptor root opened would do. | Each press | logind's `Suspend`, which polkit decides |
| Keeping the pty masters through a restart (`survive.rs` and `survive/notify.rs`) | Not a kernel check. systemd takes `FDSTORE` messages only from the unit's main process (`NotifyAccess=main`), and the holder's socket under `/run/vtium` is root's. | Not a descriptor | Each session's start and end | The same |
| A systemd scope for each login (`logind/scope.rs`) | Not a kernel check. polkit decides `StartTransientUnit`, and lets root pass. | Not a descriptor | Each login | Seat mode only |
| vtium's run directory, `/run/vtium/<tty>/`, with its state file, its control socket and the closed marker beside it (ADR-1401 D10) | At open. root owns the directory, mode `0755`. | A descriptor root opened would do. | At start, and at each change of state | The same |
| Reading the kernel's messages from `/dev/kmsg` (`System::open` in `kernel.rs`) | At open, under `kernel.dmesg_restrict`, measured by D4's check 7 | Yes | At start | The same |

Two rows decide the shape of any split. A VT call that changes the VT checks its caller each time, so a process without root cannot make it with a passed descriptor. DRM master checks its caller too, and its exception for a process without root does not follow a descriptor that root opened. Master belongs to the file description, though, and not to a process. When a root process sets or drops master on its own copy of a card's descriptor, every copy of that file gains or loses master with it. A process without root then draws through its own copy while the file holds master. The comment above `drm_master_check_perm` names this as the way logind passes descriptors. The kernel does not drop master at a VT switch: the holder drops it, or master goes when the last copy of the file closes.

> Edited 2026-11-13: the kernel check this decision asked for is made. A research pass read each condition in the source of Linux 7.2.14, the stable tree as git.kernel.org serves it, and the table now gives what it found. The check corrected seven things. First, the VT calls check whether the VT is the caller's controlling terminal, not who owns the tty; the earlier phrase came from a kernel comment that says "owner of the tty". Second, DRM master's exception for a file that was master also needs the caller to be the process recorded on the file, so the exception does not follow a passed descriptor. Third, in seat mode vtium still opens its VT and makes VT calls itself, so the seat does not do all of it. Fourth, the input devices open again at each VT acquire, not only at start and at hotplug. Fifth, in direct mode the cards stay open across a VT switch, and what repeats is setting and dropping master. Sixth, making the pty needs no privilege, and `login` needs root when it runs. Seventh, the table lacked the power keys, signalling and reaping a session, the store of pty masters, the scope for each login, and the opens of `/dev/tty0` and of a card in the driver probe. The rows for the run directory and for `/dev/kmsg` are added beside them, and the check did not read `/dev/kmsg`. The section read "Root is what these need, from the C reference's code, the kernel's checks being external and not re-verified". A paragraph followed, saying that the conditions came from the C reference's comments and general knowledge, and that they are checked before any privilege split is designed. The table had five rows, under the headings "Operation", "Window" and "Under libseat". The earlier text is in git at 9e91f218.

> Edited 2026-11-13: after D4's checks 1 and 2, the maintainer decided that in seat mode the seat manager makes `KDSETMODE` and `KDSKBMODE` (`considered`, 2026-11-13). The row of the VT calls ended in seat mode at "and `VT_ACTIVATE` when its VT is not shown (`activate` in `seat.rs`).", and began "vtium still calls".
> Edited 2026-11-13: D4's check 7 measured `/dev/kmsg` in the tier 3 guest. The row's second cell read "Not read in the check. D4 lists it among the checks the build makes first.", and its third read "Not known".

### D2: the helper and its sandbox

The helper follows kmscon ADR-103's flow, carried into Rust by the image helper's issue:

- **a separate process,** one per session, started on the first request and stopped after an idle interval (ADR-1301 D2), at the session's end, a user change, a larger `max_bytes` or a failure, with the next request starting a new one; *edited 2026-10-28:* the operator decided the idle exit, and this read "started on the first request and stopped at the session's end";
- **the child's setup,** in the C reference's order: credentials resolved before the fork; `setsid`; the signal mask cleared; fds 0-2 on `/dev/null`, the socket on fd 3, every other descriptor closed; the memory limit; `setgroups`, `setresgid` and `setresuid`, read back; the ambient capabilities cleared, then `PR_SET_NO_NEW_PRIVS`; `chdir /`, and `execve` with `TMPDIR` as the only environment;
- **the IPC checks:** fixed-size requests and replies, sealed memfds both ways, every field checked by the host, the seals before the size, and the result mapped read-only;
- **the timeout:** 2,000 ms with input paused, after which the helper is killed and the reply is `FAILED`;
- **the file rules** of ADR-103.

Whether the helper is a second executable or the same binary is a packaging detail the image helper's issue decides. Whether seccomp or landlock narrows the helper is that issue's to weigh, as the C reference left its filter to a C fork issue of its own.

The identity, by the C reference's rules:

- with `logind` built and logind running, the user of the login child's own logind session of a login class; a session inherited from vtium's own greeter session does not count. When that user is root, the C reference ran the helper as root; vtium does the same, and any change belongs to the image helper's issue;
- otherwise the owner of the session's pty;
- before login, file media are refused, and inline PNG and zlib are decoded as the pre-login account, then `nobody`, and are otherwise refused. The C reference's account was `kmscon-image`; its name in vtium is for the image helper's issue to choose.

### Never silent

These are the C reference's own behaviour:

- The helper never runs as root by fallback. Where the identity comes from the pty's owner and that owner is root, file media are refused and inline media take the pre-login path.
- File media before login are refused, logged at debug level, as in the C reference.
- A vtium not running as root whose ids or groups include gid 0 handles every request as before login. When vtium runs as root and the session is root's, the helper runs as uid 0 and gid 0, as the C reference's did (image_host.c:141-180); a change belongs to the image helper's issue.
- Pre-login decoding with no account to run as is refused, and logged.

### D3: what the unit may harden

The C reference recorded no reason for its units' lack of hardening. The likely one: a unit's sandboxing directives set process attributes, namespaces or cgroup limits on the process systemd starts, and every process it starts inherits them, the login child and the user's shell included (systemd.exec(5), systemd 262; external, not re-verified):

- `NoNewPrivileges` stops sudo, su and every setuid program in the session;
- `CapabilityBoundingSet` caps root's own console session;
- `ProtectSystem`, `ProtectHome`, `PrivateTmp`, `PrivateDevices`, `ReadOnlyPaths` and the other mount directives give the session a namespace where root cannot change the system, the user cannot see their home, or `/tmp` is not the system's;
- `SystemCallFilter`, `RestrictNamespaces`, `MemoryDenyWriteExecute` and `LockPersonality` break containers, JITs and emulators in the session;
- cgroup directives such as `DeviceAllow` and `MemoryMax` reach the session until pam_systemd moves it to a scope of its own, and for its whole life where logind is absent.

vtium's units match the C reference's, with getty parity and no hardening directive:

- getty's `TTYPath`, `TTYReset`, `TTYVHangup`, `TTYVTDisallocate` and `UtmpIdentifier`, its ordering, `Conflicts=getty@%i`, and a getty fallback: `OnFailure=` starts `vtium-getty@%i`, which starts `getty@%i` unless vtium's closed marker exists (ADR-1401 D9);
- vtium's own unit names, `vtium@.service` and `vtium-getty@.service`, which every install and tier 3 use (ADR-1500 D3);
- two ways of running, direct mode and seat mode, from one install, chosen for each VT when vtium is turned on there (ADR-1500 D7). In direct mode, `vtium@.service` runs vtium as root. vtium opens the screen and the keyboards itself and holds no logind session, and each login registers with logind on seat0 with its VT, as a getty's login does. In seat mode, `vtium-seat@.service` runs vtium. That unit is `vtium@.service` with `User=root`, `PAMName=vtium` and `KillMode=mixed` added (the notes below). It opens a logind session of vtium's own, libseat's logind backend takes the seat from that session, and each login runs in a systemd scope of its own. vtium ships the PAM file `vtium` for it, with the session stack of the C reference's greeter PAM file, which opens the session in the class `greeter` (the note on the session's class below). Every install of a build with `libseat` and `logind` ships both units and the PAM file, and an install of any other build ships `vtium@.service` alone. `vtium-seat@.service` has `Conflicts=vtium@%i.service` and `After=vtium@%i.service`, so a VT runs one mode at a time. Once D4's second slice is built, `vtium-seat@.service` stays as it is, for a vtium that runs as one process in seat mode. A second seat unit for the split adds `User=root` alone and keeps `KillMode=process`, and its broker opens the drawer's greeter session itself through the same PAM file (the notes on seat mode under the split, below);
- an optional sysusers file creating the pre-login account, with no home, shell or files. From D4's first slice on, a sysusers file also creates the drawer's account `vtium` and the session processes' account `vtium-session`, each with no home, shell or files, and the package adds `vtium` to the group whose members may reach seatd's socket (D4, "The accounts").

> Note 2026-11-25: ADR-1304 D20, which the maintainer accepted on this date, adds `CacheDirectory=vtium` to vtium's units, so systemd makes `/var/cache/vtium` as it starts the service. The units run vtium as root, so the folder belongs to root, and the GPU driver's shader cache lives in a folder `gpu` inside it, which D4's broker makes for the account that draws. systemd also sets `CACHE_DIRECTORY` in vtium's environment, and vtium never passes that variable to the sessions it starts. The slice that builds the cache folder adds a touchpoint for it to docs/systemd.md, in its form with systemd, without systemd, and with elogind.

> Edited 2026-11-22: the maintainer decided seat mode's unit under the split, the accounts and seatd's group (`considered`, 2026-11-21, questions 2, 8 and 9). The bullet on the two modes ended at "so a VT runs one mode at a time;", and the bullet on the sysusers file ended at "with no home, shell or files."

> Edited 2026-11-30: the maintainer chose two seat units, answering "Two seat units (Recommended)" (`considered`, 2026-11-30). The bullet on the two modes read: "Once D4's second slice is built, `vtium-seat@.service` adds `User=root` alone and keeps `KillMode=process`, and the broker opens the drawer's greeter session itself through the same PAM file (the note on seat mode under the split, below);"

> Edited 2026-11-10: the maintainer confirmed that the libseat build's unit opens its own PAM session and that vtium ships the PAM file (`considered`, 2026-11-10, card 1b question Q12). The bullet read: "in a `libseat` build, `User=root` and `PAMName` with the C reference's greeter PAM file." The file's name, `vtium`, is the agent's call, which the maintainer accepted on 2026-11-10.

> Edited 2026-11-11: the maintainer decided that one install offers both modes (`considered`, 2026-11-11; the note on the two modes below), and later that day the class `greeter` for vtium's session (the note on the session's class below). The bullet read: "in a `libseat` build, the unit sets `User=root` and `PAMName=vtium`, and vtium ships that PAM file, named `vtium`, with the session stack of the C reference's greeter PAM file. Through it the unit opens a logind session of vtium's own, and libseat's logind backend takes the seat from that session. The login child inherits that greeter session, and the helper treats it as no session of the login's own, as the C reference's did;"

> Note 2026-11-10: systemd refuses to load a unit that sets `PAMName=` together with `KillMode=process`, the value the VT unit sets so that sessions survive a restart (ADR-1401 D13). systemd 262 says "Kill mode must be set to 'control-group' or 'mixed'" (measured with `systemd-analyze verify`). So the libseat build's drop-in, `vtium@.service.d/libseat.conf`, sets `KillMode=mixed` beside `User=root` and `PAMName=vtium`, and the maintainer accepted that (`considered`, 2026-11-10, "Accept mixed (Recommended)"). systemd still signals vtium alone when the unit stops or restarts, and afterwards ends the unit's other processes. On that build, a login prompt nobody has used yet ends at a restart. The restarted vtium starts a fresh prompt as soon as it draws, so only a half-typed username is lost. A logged-in session is expected to survive, because `pam_systemd` moves it into a logind session scope of its own. That is not yet measured, and neither is whether `pam_systemd` moves vtium itself out of its unit; tier 3 owes both measurements.

> Note 2026-11-10, later: the survival of a logged-in session is measured. A shell was logged in on a vtium built with libseat, running under logind with the drop-in's `KillMode=mixed`, in a virtual machine. After a restart of vtium's unit, and again after vtium was killed with SIGKILL, a new vtium took the session back, and the shell answered a line typed in it. Whether `pam_systemd` moves vtium itself out of its unit is still not measured.

> Note 2026-11-10, later still: where the processes run is measured. On the same libseat build under logind, in a virtual machine, `/proc/<pid>/cgroup` puts vtium in `/user.slice/user-0.slice/session-c1.scope`: `pam_systemd` moves vtium out of `vtium@tty2.service` into the scope of its own PAM session. A shell then logged in on vtium's console runs in that same scope, `session-c1.scope` under root's slice, and not in a session of the user's own. This is the inheritance this decision describes, the login child running inside vtium's session, measured. A restart of vtium's unit keeps that shell because the shell is outside the unit's control group, whatever `KillMode=` says.

> Note 2026-11-10, on each login's own session: the maintainer chose a scope for each login over the other approaches the research weighed, and accepted that this costs more systemd units (`considered`, 2026-11-10, "I'm ok with just more instances in order to maintain scope per login"). In the libseat build under logind, vtium still holds the seat through its own PAM session, as the bullet above says. Each login child that vtium starts then runs in a systemd scope of its own: before the child runs `login`, vtium asks systemd's manager for a transient scope (`StartTransientUnit`) that holds the child, and waits for that job to finish. `login` then starts outside every logind session, so `pam_systemd` gives it a logind session of its own. That session has no seat. logind keeps one active session per seat, and vtium's session holds seat0, so vtium removes `XDG_SEAT`, `XDG_VTNR` and every `XDG_SESSION_*` variable from the environment of every child it starts in this mode. A session that registered on seat0 with vtium's VT would become the seat's active session, and logind would pause vtium's devices. Because the session has no seat, polkit treats it as inactive, and udev's uaccess rules, which give the active session access to devices such as sound cards, do not apply to it. Logins by one user share that user's `user@.service`. Where systemd is not PID 1, or the scope call fails, vtium starts `login` as before, inside vtium's own session, and logs one line that says why.
>
> What is measured, and how. The research on 2026-11-10 read systemd's and libseat's source at pinned commits: logind decides that a process already has a session by its cgroup's unit alone, and a new session on the active VT takes the seat from the session that held it. A spike on the same day, in tier 3's virtual machine, started `login` in a transient scope through `systemd-run --scope` and removed `XDG_SEAT` and `XDG_VTNR`. The user then had a logind session of their own with no seat, `XDG_RUNTIME_DIR` was set, and `user@1000.service` ran. vtium kept the seat, the keyboard still typed into the shell, and the session survived a restart of vtium's unit and a SIGKILL of vtium. Not measured: polkit's and uaccess's treatment of the seatless session, which comes from the research's reading; two logins by one user sharing `user@.service`, which is systemd's design; and the fallback where systemd is not PID 1.

> Note 2026-11-11, on the two modes: the maintainer decided that one package offers both ways of running, picked for each VT when vtium is turned on there, in their words "why not 'vtium console enable --seat' and 'vtium console enable --direct' and 'vtium console enable' returns the type of system it likely is (offering an opinion on wether to run as seat or direct)" (`considered`, 2026-11-11). Until then, a build with `libseat` and `logind` chose seat mode when it was built: `make install` staged the drop-in `vtium@.service.d/libseat.conf`, with `User=root`, `PAMName=vtium` and `KillMode=mixed`, beside the PAM file. Those three lines now make `vtium-seat@.service`. `tools/vt/units.sh` generates it from `vtium@.service` and the lines' source, `crates/vtium/install/vtium-libseat.conf`, and no install stages the drop-in. Where the notes above say "the libseat build under logind", they mean seat mode.
>
> The two modes give a login different sessions. In direct mode, the login's logind session is on seat0 with its VT, so it is the seat's active session while its VT is shown. polkit then treats it as active, and udev's uaccess rules give it the seat's devices, such as sound cards. In seat mode, the login's session has no seat, so polkit treats it as inactive and uaccess gives it nothing (the note on each login's own session, above). Direct mode gives a login what a getty gives it. So the package's install turns direct mode on, and `vtium console enable` with no mode recommends it (ADR-1500 D7).
>
> In direct mode, vtium never takes the seat through logind. libseat's logind backend takes the seat from the session that `XDG_SESSION_ID` names. Without it, the backend uses the session of the calling process, and without that, the calling user's display session (`get_display_session`, libseat/backend/logind.c lines 609-642, seatd 92b1617c). A vtium that `vtium@.service` starts is in no session. So on a build with `libseat`, libseat would take control of root's display session, such as a root login on another VT. vtium therefore lets libseat use its logind backend only when vtium is in a logind session of its own: when `XDG_SESSION_ID` is set, or when `/proc/self/cgroup` puts vtium in a scope named `session-ID.scope`, which is how sd-login finds a process's session. Otherwise vtium logs one line and runs on the kernel's VT. This does not change seatd: a build with `libseat` still takes the seat from seatd wherever seatd answers.
>
> Edited 2026-11-11, later: a review of the branch found that a check made once at the start does not close the path. While `LIBSEAT_BACKEND` names no backend, libseat tries seatd, then logind, then its built-in seat manager on every open (libseat/libseat.c lines 65-75, seatd 92b1617c), so an open that a busy seatd refuses falls through to logind. So outside a session of its own vtium now sets `LIBSEAT_BACKEND=seatd` at its start, while it has one thread and after it has read the environment its sessions inherit, so no login sees the variable. Every open then goes to seatd alone, and where seatd does not run vtium runs on the kernel's VT. When `LIBSEAT_BACKEND` names logind outside a session, vtium opens nothing and runs on the kernel's VT. The paragraph read: "So vtium lets libseat use its logind backend only when vtium is in a logind session of its own [...]. Otherwise vtium logs one line and runs on the kernel's VT." 

> Note 2026-11-11, on the class of vtium's own session: the maintainer chose the class `greeter` for the session that seat mode opens, answering "Greeter (Recommended)" (`considered`, 2026-11-11). `vtium.pam` passes `class=greeter` to `pam_systemd`. With no class, `pam_systemd` gives a root session on a tty the class `user-early` (systemd 78ab4b1, `src/login/pam_systemd.c:1039`), and tier 3's guest showed that class on vtium's session. logind stops an idle session of a user class when `StopIdleSessionSec=` is set (`logind-session.h:62`), and it judges a tty session idle by the access time of its tty (`logind-session.c:1184-1218`). vtium never reads its tty, so its session would always look idle, and logind would stop vtium. `Restart=on-failure` and `OnFailure=` take that stop as a clean one, so the VT would be left with no console. At power-off, logind asks polkit for more when another user's session exists, and it does not count a greeter's session (`logind-shutdown.c:35-40`). The class has one cost: logind lets another session register on a greeter's VT (`logind-dbus.c:946-956`). vtium's claim keeps a display manager off its VTs by holding them. Tier 3's `login-session` check asserts that vtium's session has the class `greeter`. The PAM file carries `-session optional pam_elogind.so class=greeter` beside `-session optional pam_systemd.so class=greeter`, so the stack registers the session with elogind where elogind runs, and the `-` keeps PAM quiet about the module a machine lacks. Seat mode under elogind is untested.

> Note 2026-11-22, on seat mode under the split: the maintainer decided that once D4's second slice is built, seat mode's unit drops `PAMName=` and goes back to `KillMode=process`, and the broker opens the drawer's greeter session (`considered`, 2026-11-21, question 8). Two greeter sessions would otherwise sit on one VT: the unit's own, which root holds, and the drawer's, which the drawer needs because logind lets only a session's own user or root call `TakeControl` (D4, open question 2). The broker opens the drawer's session through the PAM file `vtium`, with the class `greeter`, and starts the drawer in it, so the note on the class above holds for the drawer's session. Without `PAMName=`, systemd accepts `KillMode=process` again (the note of 2026-11-10 above), so a restart of the unit signals the broker alone, as in direct mode. The broker then stops the drawer itself (D4, "Start, stop and exit"), because `pam_systemd` moves the drawer into its session's scope, out of the unit's control group. Each login starts in the unit's control group, outside every logind session. So `pam_systemd` may give each login a logind session of its own without the scope that the note on each login's own session describes. Tier 3 measures where the logins land, whether they still need the scope, and whether a logged-in session survives a restart of the unit, before the second slice changes the unit.

> Note 2026-11-30, on two seat units: the maintainer decided that the unit without `PAMName=` is a second seat unit, for the split, and that `vtium-seat@.service` keeps `PAMName=` for a vtium that runs as one process (`considered`, 2026-11-30). The note above holds for the split's unit. D4's "Seat mode under the split" says how a VT gets one unit or the other.

> Note 2026-11-30, on where a login lands without `PAMName=`: `make tier3-rootchecks` measured what the note of 2026-11-22 asks, under the check name `lands`, in the tier 3 guest (Linux 7.2.11, systemd 262.1, PAM 1.7.3, util-linux 2.42.4). A root process ran as the main process of a transient service with `KillMode=process` and no `PAMName=`, as the split's seat unit runs the broker. It ran in `/system.slice/t3-lands.service`, with no XDG variable, and it started `login -f` for an ordinary account on a pty three times, with the session variables that vtium removes taken out of the environment.
>
> - Before the root process opened any session, the login got a logind session of its own: the class `user`, the type `tty`, the pty as its TTY, no seat and no VT, in a session scope under the account's own slice. seat0's active session did not change.
> - The root process then opened a greeter session for a system account on VT 7 through vtium's own PAM opener, vtium-platform's `pam`, as the broker opens the drawer's. logind registered it on seat0 and VT 7 with the class `greeter`, and made it seat0's active session. A process of the account inside it called `TakeControl` and `TakeDevice` for the card, and both succeeded. `pam_systemd` also moved the root process itself into that session's scope, under the system account's slice, because the process that opens a session becomes its leader. So it is the broker that `pam_systemd` moves, and the drawer, as the broker's child, starts inside the scope, where the note of 2026-11-22 says the drawer is moved.
> - A login started after that landed inside the greeter session. `login` and the shell ran in the greeter session's scope, with no logind session of their own and no XDG variable, since `pam_systemd` opens no new session for a process that already runs in one.
> - A login started after that inside a transient scope of its own, which `systemd-run --scope` made before it ran `login`, as vtium's `StartTransientUnit` makes one, got a logind session of its own again, as the first did, with no seat.
>
> So without `PAMName=`, a login needs no scope while the broker is in no session, and needs one once the broker has opened the drawer's greeter session in its own process. D4's "Seat mode under the split" has the broker make each login's scope either way, and the scope is what keeps a login out of the drawer's session. The measurement also shows a cost of opening the session in the broker's own process: the broker leaves the unit's control group for the greeter session's scope, so whatever stops that scope stops the broker too. Display managers such as GDM and LightDM make their PAM calls in a worker process of their own rather than in the daemon (external, not re-verified here). Whether the broker opens the session itself or through such a process is left to the second slice's card, and the note on two seat units does not change. Whether a logged-in session survives a restart of the split's unit was not measured, because the probe keeps no pty master through a restart as the broker's store does. Tier 3's split variants under logind measure that with the broker.

> Edited 2026-11-02: the units carry vtium's own names, after the maintainer's decision that kmscon is an independent product (ADR-1500). The first bullet named the fallback `kmsconvt-getty@%i`, and the second read: "the names tier 3 needs, `kmsconvt@.service` among them;".

> Edited 2026-10-31: slice S6 of the head-file wiring work sends the getty fallback through `kmsconvt-getty@%i`, which starts `getty@%i` unless the closed marker exists (ADR-1401 D9), a departure from the C reference's unit. The bullet read: "`Conflicts=getty@%i` and `OnFailure=getty@%i`;", and the Summary read: "The units match the C reference's: getty parity and no hardening directives".

### D4: a root broker, and drawing without root

vtium splits into a broker that keeps root and processes that draw without it (the maintainer, 2026-11-13, `considered`). The broker is a small process that does only the jobs that D1's table shows need root. The code that reads the sessions' output, keeps their terminals and draws them runs as an account without root. The split serves direct mode and seat mode (D3). It is built in slices, listed below, and only behind the cargo feature `split`, which the minspec build leaves out. In its final shape, each session's output is read by a process of its own.

This decision uses four names. The *broker* is the root process. The *drawer* is everything else that vtium does today: the heads, the input, the terminals and the drawing. In the final shape the drawer is two kinds of process. The *compositor* is one process that shows the heads on the displays. A *session process* reads one console's output and keeps that console's terminal. A session is what runs on one console: its pty, its `login` or its command, and the programs started from it (ADR-1401 D1).

The figure shows the split in direct mode, as the first slice builds it: the broker as root with the VT, DRM master and the input devices, the drawer as `vtium` reading every byte the sessions print, the helpers and the sessions, and the messages between them. It also shows what the third slice adds.

![The privilege split in direct mode. The broker runs as root. It holds the VT, sets and drops DRM master on its copy of each card, opens and revokes the input devices, makes each pty, starts login, the helpers and the drawer, keeps the pty masters in systemd's store, and runs the power keys. The drawer runs as the account vtium, with no capabilities and not dumpable. It holds every console's pty master, parses every byte the sessions print, keeps the terminals and draws them, through its copies of the cards and input devices. One SOCK_SEQPACKET socket joins the two: the drawer asks to open devices, take and let go of cards, switch VTs, put the VT's modes back, open and close sessions, send SIGWINCH, start and stop helpers, run power keys, and says ready; the broker answers with descriptors, the release, the devices back, pty masters, helper sockets, exits, blank, wake and stop. The sessions run as the user who logged in, joined to the drawer only by their pty. The image helper runs as the session's user and the font helper as nobody, each over a socket the broker passed to the drawer. A dashed box shows the third slice: one session process for each console, as vtium-session, beside a compositor that keeps the displays.](figures/ADR-1400-split.svg)

#### What the broker does

In direct mode, the broker serves the devices the way a seat manager does:

- **It owns the VT.** It opens the VT and calls `VT_SETMODE`, so the kernel sends it the switch signals. It sets `KDSETMODE` and `KDSKBMODE` at start, at each retake and at exit. It calls `VT_RELDISP` and `VT_ACTIVATE` when the drawer asks. When a display hand-over ends (ADR-1401 D16), it puts the VT's modes back when the drawer asks, as `Vt::restore` does today.
- **It opens the devices.** It opens the cards, the fbdev devices and the input devices, and it passes each descriptor to the drawer. It opens only a device node of those kinds that belongs to its seat, whatever path the drawer names. It keeps its own copy of each descriptor.
- **It holds DRM master for the drawer.** It sets master on its copy of a card when the drawer asks to take the card, and answers whether that worked. It drops master when the drawer lets the card go. The drawer asks for a card at each try of its wake-up, the slow retry included (ADR-1000, "Replies and policy"), and lets the card go after a failed wake-up and at a display hand-over (ADR-1401 D16). The drawer never sets or drops master itself. The kernel checks a caller's permission before it checks whether the file already holds master (`drm_setmaster_ioctl` in `drivers/gpu/drm/drm_auth.c`), so the drawer's own call fails even on a file that holds master. The gap-check read this in the source, and check 10 measures it.
- **It hands the devices over at each switch.** At a release it tells the drawer, waits for the drawer's answer within a bound, drops master on each card, revokes each input device and acknowledges the release. A drawer that does not answer within the bound loses the devices all the same, so a hung drawer cannot keep the VT. The bound is 10,000 ms, a constant in the code and not a key of vtium.conf, so a hung drawer holds up a switch away from vtium's VT for up to 10 s. At an acquire it sets master on each card again, opens each input device anew and passes the new descriptors, since a revoked descriptor never works again.
- **It makes each session's pty and starts `login` on it.** The drawer asks for a console's session by its head's name and its console's id. The request also carries what only the drawer knows: the console's grid and cell size, which the broker sets on the pty before the session starts, and two hints for the session's environment. One hint is the kind of display, which `TERM_SESSION_TYPE` names, and the other is whether the head shows 24-bit color, which decides `COLORTERM` (`Place` in `crates/vtium/src/child.rs`). The broker checks each against the values it allows. The broker makes the pty, starts `login` or the head's command on the pty's slave, and passes the pty's master to the drawer. The broker takes the command line from its own reading of vtium.conf, under ADR-1401 D10's ownership check, and never from the drawer.
- **It keeps the pty masters through a restart.** The broker is the unit's main process, so it sends the copies to systemd's store, or to the holder where systemd is absent (ADR-1401 D13). At the drawer's start, the broker names each console whose session an earlier vtium kept, and the drawer opens each of them as its head starts, as vtium in one process does. The broker hangs up at once a kept session whose head vtium.conf no longer names, and one kept under a name vtium does not write. The drawer asks the broker to hang up a kept session it has no place for, such as one that the console caps leave no room for.
- **It starts and stops the helpers.** The drawer asks for a console's image helper, or for the font helper. The broker chooses the user by D2's rules and by ADR-1200 D15 itself, and passes the helper's socket to the drawer. The drawer never names a user id. The drawer also asks the broker to stop a helper: at the image helper's 2,000 ms timeout, at an idle exit, and when the font helper must go. A helper runs as another account, so the drawer cannot signal it.
- **It runs the power keys.** It reboots, powers off or suspends the machine when the drawer asks, for a key that vtium.conf binds.
- **It reaps every process it starts.** It signals a session to hang up when the drawer closes a console, and it reports each exit to the drawer. When the drawer asks, it sends `SIGWINCH` to the foreground process group of a console's session, as ADR-1401 D13's recovery does after a restart, because the session's processes run as another account.
- **It passes `vtium blank` and `vtium wake` on.** Those commands signal the process that holds the VT open, which under the split is the broker. The broker sends the order to the drawer over the socket, and the drawer blanks or wakes its displays.
- **It makes vtium's run directory,** `/run/vtium/<tty>/` (ADR-1401 D10), and passes the drawer the descriptors of what the drawer writes there. It opens `/dev/kmsg` at its end and relays each new record to the drawer over a socket of type `SOCK_SEQPACKET`, one record a message. A descriptor of `/dev/kmsg` would let the drawer seek back to the oldest record the kernel keeps, which `kernel.dmesg_restrict` keeps from an account without root. The drawer cannot seek or write on its end of the socket, and the broker never waits on it, so a record the drawer has no room for is dropped.
- **It restores the VT when the drawer dies** (below).

In seat mode, the seat manager serves the cards, the input devices and the switch signals, through libseat. The broker keeps the jobs that start and end processes: `login`, the helpers, the power keys, reaping, the store of pty masters, the scope for each login and the run directory. The broker opens a greeter session through PAM for the drawer's account and starts the drawer in it, as display managers start their greeters, so that the session is the drawer's (open question 2, answered). The unit then opens no PAM session of its own (D3, the note on seat mode under the split). The seat manager makes `KDSETMODE` and `KDSKBMODE`: logind does so when the drawer takes control of its session, and seatd when it enables the drawer's seat (checks 1 and 2). So the broker does not make them in seat mode. The broker makes `VT_ACTIVATE` when the drawer asks, until a check covers switching VTs through libseat (open question 3, answered).

> Edited 2026-11-13: after checks 1 and 2, the maintainer decided that the broker stops making `KDSETMODE` and `KDSKBMODE` in seat mode and keeps `VT_ACTIVATE` (`considered`, 2026-11-13). The paragraph ended "The broker also makes the VT calls that `seat.rs` makes today, `KDSETMODE`, `KDSKBMODE` and `VT_ACTIVATE`, when the drawer asks. It stops making them only if checks 1 and 2 show that the seat manager makes them (open question 3, answered)."

> Note 2026-11-25, on the GPU driver's shader cache: ADR-1304 D20, which the maintainer accepted on this date, gives the broker one more job. At each start, the broker makes the folder `gpu` inside `/var/cache/vtium`, opened without following a symbolic link, owned by the account that draws and of mode 0700. Where systemd has not made `/var/cache/vtium` (D3), the broker makes it first, owned by root and of mode 0755. A `gpu` that is a symbolic link, or that is not a folder, is not used. When the account that draws changes, the broker empties `gpu` before it gives the folder to the new account, so no process reads an entry that another account wrote. The broker passes the driver's cache settings, `MESA_SHADER_CACHE_DIR` for Mesa and `__GL_SHADER_DISK_CACHE_PATH` for NVIDIA, only in the drawer's environment at its exec, and never in a session's. Before the drawer loads the driver, it checks that it can write `gpu`. When it cannot, vtium logs that once and turns the driver's disk cache off, as it does where the folder cannot be made. A vtium that runs as one process as root does these jobs itself, and `gpu` then belongs to root.

> Note 2026-11-25, on the login picture under the split: the steering session decided that the broker starts the image helper of each head's login picture itself, through a kind of helper request of its own that names only the head. The head's first login prompt waits for the picture (ADR-1100 D17), so the picture is asked for before any of the head's sessions opens, and no session can give the helper its account. The broker runs the helper as the pre-login account and gives it only bytes sent inline, as vtium in one process asks for the login picture. It sets the helper's limits from the login picture's own bounds, held to its own reading of `image-storage-limit`, and the drawer names none of them. The broker runs at most one such helper for each head, refuses a second, and stops it once a session of the head opens.

#### The device protocol

The broker and the drawer talk over one Unix socket of type `SOCK_SEQPACKET`, made with `socketpair` before the drawer starts. Each message has a fixed size, and the broker checks every field before it acts. Descriptors travel with the message as `SCM_RIGHTS`.

- The drawer sends: open a device by its path, close a device, take master on a card, let a card go, the release is done, switch to VT *n*, put the VT's modes back, open a console's session with its grid, cell size and two hints, close it, send `SIGWINCH` to a console's session, start a helper, stop a helper, run a power key, and ready.
- The broker sends: a device's descriptor, whether master on a card was taken, release the devices, the devices are back with new input descriptors, a console's pty master, a helper's socket, a process's exit, the drawer's end of the socket that relays the kernel's messages, the kernel's console font, a console whose session an earlier vtium kept, the end of those consoles, blank, wake, and stop.

> Edited 2026-11-22: the maintainer had the requests the code needs added to these lists before the first slice builds (`considered`, 2026-11-21, question 4), and `vtium blank` and `vtium wake` go through the broker (question 7). The drawer's list read: "open a device by its path, close a device, the release is done, switch to VT *n*, open a console's session, close it, start a helper, run a power key, and ready." The broker's list read: "a device's descriptor, release the devices, the devices are back with new input descriptors, a console's pty master, a helper's socket, a process's exit, and stop." "What the broker does" gained the bullets on DRM master and on `vtium blank`, the bound's value, the size and hints of a session, the stop of a helper, `SIGWINCH`, and putting the VT's modes back.

> Edited 2026-11-25: the first slice added two orders that the broker sends, and the broker's list gained them. One passes the descriptor of `/dev/kmsg` that the broker opens, since the drawer cannot open the device under `kernel.dmesg_restrict`. The other passes the kernel's console font in a sealed memory file. The broker reads the font from the VT while the VT is still in text mode, before it opens the devices. The protocol has no request for the bell, which writes to the VT that only the broker holds. So the drawer's bell is silent under the split until a bell request exists, and the drawer logs that once. The broker's list read: "a device's descriptor, whether master on a card was taken, release the devices, the devices are back with new input descriptors, a console's pty master, a helper's socket, a process's exit, blank, wake, and stop."

> Edited 2026-11-25: the broker relays the kernel's messages instead of passing its descriptor of `/dev/kmsg`. The privilege split's review found that the drawer could seek that descriptor back to the oldest record the kernel keeps, and so read the whole kernel log despite `kernel.dmesg_restrict`. The bullet on the run directory ended: "It opens `/dev/kmsg` and passes that descriptor too, if the check the build makes first shows a descriptor is enough." The broker's list named "the descriptor of `/dev/kmsg`" where it now names the drawer's end of the socket that relays the kernel's messages.

> Edited 2026-11-26: the broker's list gained a console whose session an earlier vtium kept, and the end of those consoles. The privilege split's review found that the drawer started with no kept sessions of its own, so it opened only the consoles it opens by default. A kept session on any other console ran on unseen, and the broker kept it through every later restart. A kept session whose head was gone from vtium.conf was never hung up. So the broker now names the kept consoles at the drawer's start, the drawer waits for the end of that list before its heads start, and the bullet on the pty masters says what each side does with them. The steering session decided the fix when it scheduled the fix round of the split's install work. The broker's list read: "a device's descriptor, whether master on a card was taken, release the devices, the devices are back with new input descriptors, a console's pty master, a helper's socket, a process's exit, the drawer's end of the socket that relays the kernel's messages, the kernel's console font, blank, wake, and stop." The bullet on the pty masters ended after its first sentence.

> Note 2026-11-24, on a message the broker refuses: the maintainer decided that the broker refuses such a message and keeps serving the drawer, since stopping the drawer would make a denial of service easier (`considered`, 2026-11-24). The broker acts on no part of a refused message, and closes any descriptors that came with it at once. An empty message is refused like any other. When the refused request's kind waits for an answer and its id is in range, the broker answers under that id with the error `EINVAL`, so the drawer stops waiting. The broker logs the first refusal in full. After that it writes at most one line a second, which counts the refusals since the last line, so a drawer that sends refused messages in a loop cannot fill the journal. A drawer that reads none of its answers is handled in the same spirit: the broker neither waits for it nor stops it. The broker's end of the socket never blocks. Orders that the socket cannot take wait in a queue of at most 64 in the broker, and while that queue is full the broker reads none of the drawer's requests. So the broker keeps handling `SIGTERM`, the stop bound and the VT's restore. A stop that cannot reach the drawer waits in the queue, and the stop bound and `SIGKILL` end the drawer, as at any stop.

The drawer speaks one device protocol in both modes. Its code reaches the devices through one interface with two backends: the broker's in direct mode, and libseat's in seat mode. `LibseatVt` in vtium-platform already takes its devices as passed descriptors with enable and disable messages, so it is the model for the broker's backend.

#### The accounts

The drawer runs as the system account `vtium`, which later becomes the compositor's account. The session processes of the third slice share the system account `vtium-session` (open question 1). vtium's sysusers file creates both accounts (D3). In seat mode the drawer reaches seatd's socket through seatd's group, so the package adds `vtium` to that group, and tier 3 checks that the drawer opens its seat through a distribution's own seatd unit (`considered`, 2026-11-21, questions 2 and 9).

#### Seat mode under the split

The second slice makes vtium split under seatd and under logind. Today vtium refuses to split under either, because the broker takes the VT and opens the devices as it does in direct mode (the note of 2026-11-25 under "When vtium runs as one process", below). The maintainer decided the four parts of seat mode below on 2026-11-30 (`considered`): the first against the lean this section gave, the other three as it leaned.

- **Two seat units** (the probe *Not confident (one-process seat mode)*). A vtium that runs as one process in seat mode still needs a logind session, because libseat's logind backend takes the seat from that session. Such a vtium keeps `vtium-seat@.service`, with `PAMName=vtium`, as today (D3). systemd then runs the PAM stack in its own process and opens vtium's greeter session, so vtium in one process opens no PAM session itself and links no PAM code for it. The split runs on a second seat unit, which sets `User=root` and keeps `KillMode=process`, without `PAMName=`. On that unit the broker opens the drawer's greeter session through the PAM file `vtium`. The second slice's card names the unit and says how it tells vtium that its VT runs in seat mode. This keeps PAM's modules out of vtium's root process, and keeps the one-process build smaller. The cost is a second unit file, and a choice of unit that is made before vtium starts. `vtium console enable --seat` (ADR-1500 D7) makes that choice. It turns on the split's unit where the installed vtium can split: the build has `split`, the drawer's account exists and, from the third slice on, the kernel is at the floor. Elsewhere it turns on `vtium-seat@.service`. A vtium on the split's unit can still find at its start that it cannot split, when the machine changed after the VT was turned on. It then logs one line and runs as one process outside any logind session of its own. As D3's note of 2026-11-11 says of such a vtium, it takes the seat from seatd where seatd answers, and otherwise runs on the kernel's VT.
- **What the drawer takes from each side, and how it learns its mode** (the probe *Confident (the drawer's mode)*). In seat mode the drawer takes the cards, the input devices and the switch signals from libseat, as vtium in one process does in seat mode. It asks the broker for VT switches and for every process job, over the same protocol as in direct mode. The broker refuses a request to open a device or to take master in seat mode. The drawer learns its mode, direct, seatd or logind, from an argument that the broker puts on the drawer's command line at its exec. The broker already gives the drawer its role and its VT as arguments there. The mode is fixed before the drawer starts and never changes while it runs, and the drawer needs it before it opens anything, to choose its device backend. An order in the protocol would make the drawer wait for one message before it could open a device, and it would add a message that the broker sends once and that the fuzz target must cover. Under logind the drawer also takes `XDG_SESSION_ID` from its greeter session's environment, which the broker passes at the exec.
- **Each login's scope** (the probe *Confident (login scopes)*). In seat mode the broker makes the systemd scope for each login, before the login child runs `login`, as vtium in one process does today (D3, the note on each login's own session). The drawer cannot make it, because polkit refuses `StartTransientUnit` to a system account (check 5), and the broker as root passes. Without `PAMName=`, the broker is in no logind session, so `pam_systemd` might give each login a session of its own without a scope, which tier 3 measures (D3, the note on seat mode under the split). The broker makes the scope either way, so that a login lands in the same kind of place whether vtium splits or runs as one process inside the greeter session that `vtium-seat@.service` opens.
- **seatd's group** (the probe *Confident (seatd's group)*). The drawer reaches seatd's socket only through the socket's group, and that group differs between distributions: Arch's seatd uses the group `seat`, and a distribution can start seatd with another group through its `-g` option. So each distribution's package adds the account `vtium` to its own seatd group, and the sysusers file that vtium ships for every distribution names no seatd group.

> Added 2026-11-30: the maintainer put the second slice next (`considered`, 2026-11-30). The gap-check of the second and third slices found these four parts open, and the section gives the lean on each, from that gap-check's evidence, for the maintainer to read.

> Edited 2026-11-30, later: the maintainer answered the four parts, choosing "Two seat units (Recommended)" for the first after asking whether a console login would use a PAM module and whether vtium's own would add surface to exploit (`considered`, 2026-11-30). The section's second sentence read: "Four parts of seat mode are not yet decided. Each is written here as a lean, and each lean is a probe in the Summary for the maintainer to read." The first bullet read: "**A vtium on `vtium-seat@` that runs as one process** (the probe *Not confident (one-process seat mode)*). Once the second slice is built, the seat unit drops `PAMName=` (D3), and the broker opens the drawer's greeter session. A vtium that does not split on that unit, because its build lacks `split`, the drawer's account is missing or, from the third slice on, the kernel is below the floor, would then hold no logind session, and libseat's logind backend would have no session to take the seat from. The lean is that such a vtium opens its own greeter session, for root, through the same PAM code and the same PAM file `vtium` that the broker uses for the drawer. The other way is a unit that keeps `PAMName=` wherever vtium will not split. The unit cannot know that before vtium starts, because a missing account and the kernel's floor are facts vtium finds at run time. The seat unit exists only in builds with `libseat` and `logind` (D3), so the PAM code is always there when the seat unit is. With `PAMName=`, `pam_systemd` moved vtium into its session's scope, and the service kept working (D3, the notes of 2026-11-10). A session that vtium opens itself moves vtium the same way, which tier 3 measures before the unit changes. Each login then lands where it lands today in seat mode." The bullet on each login's scope ended "runs as one process inside its own greeter session."

#### The kernel floor

vtium's floor is the oldest Linux kernel that has every security feature vtium uses (the maintainer, `considered`, 2026-11-30). Today that kernel is Linux 6.12, the first with landlock ABI 6. Its scopes keep a session process's signals and abstract unix sockets inside the process's own landlock domain, which is what keeps one session process from another (check 8). When vtium comes to use a feature of a later kernel, the floor moves to that kernel.

vtium tests the floor at run time by the landlock ABI the running kernel reports, and never by the version that `uname` gives. Before it splits, vtium calls `landlock_create_ruleset` with no attributes, a size of 0 and the flag `LANDLOCK_CREATE_RULESET_VERSION`, which returns the highest landlock ABI the kernel supports. The kernel is at the floor when the call returns 6 or more. The call fails when the kernel was built without landlock, and when landlock is built in but missing from the active security modules, which the `lsm=` boot parameter or the kernel's configuration lists (the kernel's landlock documentation, external, not re-verified here). So one call catches an old kernel, a kernel built without landlock and a kernel booted without it. A version number catches only the first: a distribution's 6.12 kernel can leave landlock out of its active modules.

Below the floor, vtium starts as one process, as root, and logs one line that says the kernel is below vtium's floor and names the landlock ABI it found. vtium does not refuse to start there (the probe *Confident (below the floor)*). vtium takes getty's place on its VT, and a getty replacement that refuses to start leaves the VT with no login. Under the closed policy no getty takes the VT after vtium fails (ADR-1401 D9), so a refusal would leave the VT blank. So vtium has two shapes: one process, and the full split, with a broker, a compositor and a process for each session. The broker with one drawer for every session, which the first two slices build, is not a third shape once the third slice lands.

The floor takes effect when the third slice lands. Until then, the first two slices split on any kernel they run on, as the first slice does today. From then on, `docs/concepts/security.md` names the floor, says that below it vtium runs as one root process, so the code that parses the sessions' output runs as root there, and quotes the line vtium logs. The install pages name what the split needs from the kernel: Linux 6.12 or later, with landlock among the active security modules, which `/sys/kernel/security/lsm` lists.

> Added 2026-11-30: the maintainer set the floor, in their words "I am focusing kernel forward so the minimum kernel version that supports our security features is our floor" (`considered`, 2026-11-30). It replaces the branch in which an older kernel kept one drawer for every session (the third slice in "The slices" and "The limits that remain", each with a note of this date). The paragraph on what vtium does below the floor is the lean of the probe *Confident (below the floor)*.

#### When vtium runs as one process

vtium splits only when it starts as root and the drawer's account exists. A vtium started without root, as the tests and a run by hand start it, has nothing to drop, so it starts no broker and runs as one process, as today (question 3). A vtium started as root on a machine without the account `vtium`, such as a host without systemd-sysusers where nobody made the account, also runs as one process, as today, and logs one line that names the missing account (question 2). The first two slices use only `vtium`. From the third slice on, vtium needs both accounts and a kernel at its floor to split, and runs as one process when either account is missing or the kernel is below the floor ("The kernel floor" above).

> Edited 2026-11-30: the maintainer set vtium's kernel floor (`considered`, 2026-11-30). The paragraph's last sentence read: "From the third slice on, vtium needs both accounts to split, and runs as one process when either is missing."

> Note 2026-11-25, on seat managers before the second slice: the maintainer decided that until the second slice is built, a vtium that would take its seat from a seat manager runs as one process, as root, and that vtium must split fully on machines without a seat manager (`considered`, 2026-11-25). Under the first slice the broker holds the VT and opens the devices itself, so it cannot serve a drawer whose seat seatd or logind manages. Tier 3 found that a split vtium then took nothing from seatd or logind, and that in seat mode a login got no logind session of its own. So before it splits, vtium checks whether seatd listens on its socket, where libseat may try seatd, and whether vtium is in a logind session of its own while logind runs. When either holds, it logs one line and runs as one process. Everywhere else, the machines without a seat manager among them, vtium splits as this section says.

#### The drawer's setup

The broker starts the drawer with fork and then an exec of its own binary, as it starts `vtium hold` today. Before the exec, the child takes the setup that D2 gives a helper, in the same order: credentials resolved before the fork, `setgroups`, `setresgid` and `setresuid` to the account `vtium` and read back, the bounding set emptied, the ambient capabilities cleared, and `PR_SET_NO_NEW_PRIVS`. It also sets `PR_SET_PDEATHSIG` to `SIGKILL` after `setresuid`, because prctl(2) clears that setting at a change of credentials. After the exec, the drawer makes itself not dumpable with `PR_SET_DUMPABLE`, because the kernel makes a process dumpable again at an exec that leaves its ids equal. In the first and second slices the drawer has no seccomp filter and no landlock domain, because a filter that the GPU drivers' calls must pass needs more study than these slices give it (question 1). A study of selectable security profiles, kept out of the main program and chosen by hardware class or driver, weighs how such filters could come later: [docs/design-notes/security-profiles.md](../../design-notes/security-profiles.md). The third slice's session processes keep their seccomp filter and landlock domain, which this decision already sets.

> Note 2026-11-24, on the order of the drawer's setup: the list above reads "`setgroups`, `setresgid` and `setresuid` to the account `vtium` and read back, the bounding set emptied", and that order cannot work. A process empties its bounding set with `PR_CAPBSET_DROP`, which needs `CAP_SETPCAP`. Once `setresuid` has moved the child from root to the account `vtium`, the child no longer holds that capability, and the call fails with `EPERM`. So the drawer's setup empties the bounding set first, while the child is still root, as the helper's setup in `image_helper/start.rs` already does. The setup's order is: the bounding set emptied; `setgroups`, `setresgid` and `setresuid`; all six ids read back; `PR_SET_PDEATHSIG`, followed by a check that the broker is still the parent; the ambient, effective, permitted and inheritable capabilities cleared; and `PR_SET_NO_NEW_PRIVS`.

**The drawer's confinement.** The confinement follows the third slice, when the drawer has become the compositor: the one process that keeps the device descriptors and runs the GPU drivers. It comes in three steps, in this order, the cheapest first (the probe *Confident (confinement order)*):

1. **Namespaces.** While the child is still root, before `setresuid`, the broker puts it in a new network namespace and a new IPC namespace with `unshare(CLONE_NEWNET | CLONE_NEWIPC)`. The drawer then has no network. It cannot reach an abstract unix socket outside its namespace either, because abstract sockets belong to a network namespace. The sockets it needs have paths, seatd's `/run/seatd.sock` and the system bus's `/run/dbus/system_bus_socket`, and a socket on a path stays reachable from a new network namespace. This step needs no study of the drivers' calls.
2. **Landlock.** The compositor takes a landlock domain that gives read-only access to the files it reads, such as `/usr`, `/etc/vtium`, the font roots and the sysfs files of its cards, the render node it opens itself, and read and write access to `/var/cache/vtium/gpu`, with no TCP and with the scopes of ABI 6. Landlock checks a file when it is opened, so the descriptors that the broker passes are not affected. The helpers' sandboxes already build such a domain.
3. **Seccomp profiles.** The system calls that a GPU driver makes differ from driver to driver, so the compositor's filter depends on the driver. The profiles, how vtium chooses one, and what a profile allows get a decision record of their own, starting from the design note above. That record also decides whether the compositor may call the DRM lease calls. The compositor's copy of a card holds master whenever the broker's copy does, and the kernel lets any file that holds master create a lease.

> Added 2026-11-30: the maintainer put the confinement after the third slice (`considered`, 2026-11-30). The order of the three steps and the record for the profiles are the lean of the probe *Confident (confinement order)*, from the gap-check of the second and third slices.

#### Start, stop and exit

- **Ready.** The broker sends `READY=1` to systemd once it holds the VT open, before it starts the drawer, as ADR-1500 D7 says (question 14). The drawer sends ready once it runs. The broker waits for that ready within a start bound, a constant in the code that the first slice sets. When the drawer exits or the bound passes first, the broker restores the VT, as below, and exits with a failure.
- **Stop.** When systemd stops or restarts the unit, it signals the broker alone, under `KillMode=process`. The broker sends the drawer stop and waits for the drawer to exit within a bound. A drawer still running at the bound gets `SIGKILL`. Then the broker restores the VT and exits. Under seat mode the drawer runs in its session's scope, outside the unit's control group, so only the broker's stop ends it (D3, the note on seat mode under the split).
- **Exit status.** The broker exits with the drawer's own exit status. A drawer that a signal killed counts as a failure, and the broker then exits with a failure status (question 12). So a drawer's clean exit is a clean exit of the unit, and ADR-1401 D9 and D13 judge a failure as they do today.

> Note 2026-11-25, on a hangup of the VT: under the split the broker holds the VT, so the broker sees its hangup and stops the drawer, which then exits with status 0. The broker exits with a failure after a hangup whatever the drawer's status, as vtium in one process exits with status 1 at a hangup. So under the closed policy systemd restarts vtium after a hangup, and no getty takes the VT (ADR-1401 D9). Tier 3's `heads-closed-broken` found that the broker passed the drawer's 0 on, after which systemd left the VT with no console. The steering session decided the fix when it scheduled the work that fixes the split's regressions on a packaged build.

#### vtium.conf under the split

The drawer reads vtium.conf itself, as vtium does today. The broker reads it too, for what the broker decides on its own: the login command, the power keys that vtium.conf binds, and the closed policy. A vtium.conf that root owns with mode 0600 passes ADR-1401 D10's ownership check, but the account `vtium` cannot read it. `vtium check-config` warns when the drawer's account cannot read vtium.conf (question 13).

> Added 2026-11-22: the five sections above follow the maintainer's answers to the gap-check's questions 1, 2, 3, 9, 12, 13 and 14 (`considered`, 2026-11-21). The stop's bound and the start bound are constants the first slice sets, and the agent added the stop to cover the unit's `KillMode=process`.

#### One process for each session

The maintainer chose one process for each session over one drawer for all of them (`considered`, 2026-11-13). The reason is that a session process that crafted output has taken over must not reach another session's terminal, such as a root shell or a password typed at a login prompt. A head shares its displays among its consoles, and every head shares the keyboards, so the split divides the drawer itself, not only its privilege:

- **A session process** holds its console's pty master. It parses the console's output, keeps the console's terminal (the screen, the scrollback, the modes and the keyboard flags) and answers the console's replies under the reply rule. It keeps the console's picture store and talks to the console's image helper. It turns each key it receives into the bytes its terminal's modes ask for. It holds nothing of another console.
- **The compositor** holds the heads: the displays, the input devices and the keymaps, which console each key goes to, the chords, the notices and the on-screen display, the selection, the fonts and the font helper, the glyph caches, and each head's render thread and GPU path.

What crosses from a session process to the compositor:

- the screen as a frame shows it, which is what `Snapshot` in `crates/vtium/src/term.rs` holds today: the visible lines with their styles, links and clusters, the damage, the palette, the cursor, reverse video, the selection, the hovered link, the pictures' placements and the order of each right-to-left row;
- when to present, under mode 2026 and coalescing;
- each picture's pixels, as a sealed memfd that the compositor maps read-only;
- the requests that the head or vtium answers: the bell, an OSC 52 selection, an OSC 50 font, an XTWINOPS 8 grid and the blank sequences;
- a link's address or the selected text, when the compositor asks to copy it.

What crosses from the compositor to a session process: each key after the keymap, with its text, its modifiers and whether it is pressed, repeated or released; pointer events, in cells and in pixels; pasted text; focus; whether the console is shown; the console's grid and cell size; scrolling of the view; and a request to copy.

The compositor checks each message from a session process the way the main process checks a helper's glyphs and pictures today (D2, ADR-1200 D15). Each line fits the grid the compositor set, each cluster and each address stays within its bound, each picture's size and seals are checked before it is mapped, and each id is one the compositor knows. The code that reads these messages runs under fuzzing, as the output parser does. The screen messages are much narrower than the byte stream a program prints, so a defect that a session can reach in the compositor is less likely than one in the parser.

`Snapshot` shows that the boundary already exists in the code. It is owned, and the head's render thread reads it while the session runs on, so the screen already reaches the drawing as a value and not as shared state.

The broker starts each session process, with the same setup as a helper (D2): no capabilities, `PR_SET_NO_NEW_PRIVS`, a seccomp filter and a landlock domain of its own, and not dumpable. It passes the process the console's pty master and the process's end of a socket to the compositor. A session process cannot open another console's pty. The broker makes every pty, so each pty's slave belongs to root until `login` gives the slave to the user who logs in. The session processes share one account, and the compositor runs as another (open question 1, answered).

#### The third slice's design

The maintainer decided the three parts of the third slice below on 2026-11-30 (`considered`): the first against the lean this section gave, the other two as it leaned.

- **No kept state through a restart** (the probe *Not confident (kept state)*). A restart of vtium keeps each console's session, as ADR-1401 D13 keeps it today, and drops the console's terminal state: the screen, the scrollback and the modes. The restarted vtium asks each kept session's program to redraw, as ADR-1401 D13's recovery does, and the program's redraw brings back most of what it showed. The maintainer chose this to keep the code simple. Keeping the state would need a memory file for each console, which the broker keeps beside the pty master, and a record whose layout becomes a contract between vtium's versions. In the maintainer's words, "The scroll back loss is a good tradeoff over more footprint". So the third slice makes no memory file for a console's state, and the unit's `FileDescriptorStoreMax=` stays at 50.
- **The wire format of the screen, and its cost** (the probe *Not confident (the screen's wire)*). Each console's screen crosses through a memory file, which the session process writes and the compositor maps read-only, made once when the session process starts. For each frame, the session process writes the changed lines into the file and sends one fixed-size message on its socket that names the changed lines, the cursor and when to present. The compositor copies each changed line out of the mapping before it checks the line, because the session process can still write the file while the compositor reads it. Pictures cross as sealed memory files, as "One process for each session" says. A sealed memory file for each frame would cost a new file, its seals and a new mapping on every frame. The cost is one copy of the changed lines. The budget: a frame in which every line changed, such as a scroll at the bottom line, takes the split at most 10% longer than the one-process build takes for the same frame. That is measured at 1366×768 and at 1920×1080 on tier 3's guest with one CPU, as `tools/scroll-timing` measures a scroll on the CPU path.
- **The session side in a vtium that runs as one process** (the probe *Confident (the session side in one process)*). A vtium that runs as one process keeps the session side in that process. The session side and the compositor's code talk through the same values that cross the socket under the split, `Snapshot` and the requests one way and the input and the console's size the other, passed in memory with no encoding. Only the transport differs, so vtium has two shapes and one seam between the terminal side and the drawing side. A socket inside one process would protect nothing, since the process shares one address space, and it would cost the minspec build size and time.

> Added 2026-11-30: the maintainer put the third slice next (`considered`, 2026-11-30). The gap-check of the second and third slices found these three parts open, and the section gives the lean on each.

> Edited 2026-11-30, later: the maintainer answered the three parts (`considered`, 2026-11-30). On the kept state, against the lean: "Loose it as today, but for code complexity reasons. A redraw of an application handles most cases." On the screen's wire: "Shared memory 10 percent budget". The heading read "The third slice's open design", and its first sentence read: "Three parts of the third slice are not yet decided. Each is written here as a lean, and each lean is a probe in the Summary for the maintainer to read." The first bullet read: "**Where each console's kept state waits during a restart** (the probe *Not confident (kept state)*). The state that a restart keeps (the third slice in "The slices") must outlive both the broker and the drawer, and the broker never parses it. The lean is a memory file (a memfd) of a fixed size for each console. The broker makes it when it starts the console's session process, and keeps a copy beside the console's pty master, in systemd's store or with the holder (ADR-1401 D13). The session process writes the console's kept state into the file each time that state changes, as one record with a version and a length. After a restart, the broker passes the file to the console's new session process, which reads it with the same bounds it applies to any input and starts from the terminal's defaults when the record fails them. The store already outlives both processes and already holds one descriptor for each console. The state fills a few hundred bytes: the mode table, the keyboard protocol's flags, the cursor's visibility and style, and the active screen. Only the same console's next session process reads the file, so a session process that crafted output has taken over can spoil only its own console's next start. The cost is a second descriptor for each console in the store, so the unit's `FileDescriptorStoreMax=`, 50 today, doubles to cover the 50 consoles that vtium allows at most." The second bullet said "The lean is a memory file for each console" and "The lean's cost is one copy of the changed lines. The budget the lean proposes:".

#### What the drawer can no longer do

- open or read a file as root;
- signal a process, other than through the broker's jobs;
- change the VT's mode or keyboard mode, or switch the VT, except by asking the broker;
- read input after its VT is released, because the broker revokes the input devices;
- keep DRM master after a release, because the broker drops it;
- choose a user id, or a command that runs as root.

A session process also cannot reach another console's pty, screen or pictures.

#### When the drawer dies

The broker sees the drawer's socket close or the drawer's exit. It then sets the VT back to text mode with `KDSETMODE`, sets `VT_AUTO` with `VT_SETMODE` and puts back the keyboard mode it saved at start. It drops master on each card and revokes each input device. The broker has to do this itself. The kernel's own reset of a VT (`reset_vc` in `vt_ioctl.c`) sets text mode and `VT_AUTO`, but it leaves the keyboard mode as it was. Today vtium's panic hook (`crates/vtium/src/hook.rs`) restores the VT, and a crash that kills the process outright skips the hook. Under the split, the broker restores the VT after any end of the drawer. The broker then exits with the drawer's own exit status, and with a failure when a signal killed the drawer, so ADR-1401 D9 and D13 decide what follows, as they do today (open question 4, answered; "Start, stop and exit" above).

> Edited 2026-11-22: the maintainer decided the broker's exit status (`considered`, 2026-11-21, question 12). The sentence read: "The broker then exits with a failure, so ADR-1401 D9 and D13 decide what follows, as they do today (open question 4, answered)."

That is direct mode. In seat mode the seat manager restores the VT when the drawer's session loses its controller or its seat closes. It sets text mode and the keyboard mode `K_UNICODE`, whatever mode the VT had before (checks 1 and 2). vtium accepts `K_UNICODE` there, and the broker does not put back the saved keyboard mode under a seat manager (the maintainer, `considered`, 2026-11-13).

> Added 2026-11-13: the paragraph on seat mode follows the maintainer's answer to checks 1 and 2.

When the broker dies, the drawer loses its socket and exits. The broker's own panic hook restores the VT, as vtium's does today. A drawer that hangs would keep DRM master after the broker dies, because master belongs to the file description and the drawer's copy stays open. So the kernel kills the drawer when the broker dies, through `PR_SET_PDEATHSIG` ("The drawer's setup" above).

> Edited 2026-11-22: the paragraph on the broker's death gained its last two sentences, from the drawer's setup that the maintainer decided (`considered`, 2026-11-21, question 1).

When a session process dies, only its console loses its screen and scrollback. The broker still holds the pty's master, so it starts a new session process on that master. The new process shows an empty screen and sends a resize, as ADR-1401 D13's recovery does, and the console's respawn count bounds how often this happens (open question 5, answered).

#### The limits that remain

- Until session processes exist, the drawer holds every session's pty master. A drawer that crafted output has taken over can type into a root shell on another console, and it can read a password typed at a login prompt. Until then the split protects the machine from the parser, and it does not protect one session from another.
- Once the third slice lands, a kernel below vtium's floor gets no split at all. vtium runs there as one process, as root, so a defect in the code that parses the sessions' output runs as root ("The kernel floor").

> Added 2026-11-13: the limit for a kernel older than Linux 6.12 follows the maintainer's answer to check 8 (`considered`, 2026-11-13).

> Edited 2026-11-30: the maintainer set vtium's kernel floor (`considered`, 2026-11-30), and the branch in which an older kernel kept one drawer for every session goes. The bullet read: "On a kernel older than Linux 6.12, session processes never exist, so this first limit stays for good. `docs/concepts/security.md` says what the split protects there once the split is built."
- The compositor receives every key and shows every screen. A defect that a session process can reach through the screen messages reaches every session.
- The broker runs as root and reads the drawer's messages, so a defect there runs as root. The broker stays small, its messages have a fixed size, and the code that reads them runs under fuzzing.
- `login`, the helpers' change of user, the power keys and reaping still need root.
- A drawer that crafted output has taken over can ask for anything the broker offers. It can switch VTs, open and close consoles within the caps, start helpers, and run the power keys that vtium.conf binds, which reboot or power off the machine. Anyone at a keyboard that reaches the console can do these already.
- Every session can put text into the selection, and the user may paste that text into another session, as `clipboard-write` allows today. The selection stays one for the whole of vtium (open question 6, answered).
- The unit still sets no sandboxing directive, because the login session would inherit it (D3).
- A framebuffer's descriptor cannot be revoked, so the broker cannot take `/dev/fbN` back from the drawer at a release. On a machine with only fbdev, a drawer that crafted output has taken over can go on writing to the framebuffer after a switch, over the next VT's screen.
- The broker looks up the image helper's account, with `getpwuid_r` and `getgrouplist`, in its loop. Where the user database is on the network, as with LDAP or SSSD, a slow answer stalls the broker's loop. The release bound stalls with it, so a switch away from vtium's VT can wait for the answer.

> Added 2026-11-25: the privilege split's review found the last two limits in the first slice's code. A framebuffer has no call like `EVIOCREVOKE`, so the broker lets `/dev/fbN` go at a release without touching the drawer's copy. The account lookup runs at each start of an image helper.

**Stations.** A head file under the closed policy that declares every display and input can serve stations: several people at once on one machine, each at their own display and keyboard (ADR-1401 D5). Only session processes keep one station's sessions from another's. Until they exist, one process parses every station's output and holds every station's pty masters: the one vtium process, or the drawer under the first two slices. Output that takes that process over reaches every station. Under the full split the compositor stays shared, as the limits above say, so the third slice separates the stations' sessions and not their screens and keys. This is what "stations require the third slice" means. The maintainer decided that `vtium check-config` gives a warning when a file with several heads under the closed policy will run on a vtium that runs no session processes (the probe *Not confident (stations)*, `considered`, 2026-11-30). Before the third slice lands, that is every vtium. After it, it is a vtium whose build lacks `split`, or which lacks an account or a kernel at its floor. In check-config's terms, a warning is a line on standard error that makes the exit status 1, as the warning that the drawer's account cannot read vtium.conf does. A note goes to standard output and leaves the status at 0. vtium still starts with such a file and runs its stations, so the warning tells whoever sets up the stations what they share, and does not stop them. vtium-config treats a check that ends with status 1 as one that found a problem: it shows the warning, and installs the file only when the person chooses to save it anyway.

> Added 2026-11-30: the gap-check of the second and third slices found that no record said what stations need from the split. The paragraph is the lean of the probe *Not confident (stations)*.

> Edited 2026-11-30, later: the maintainer answered "A warning level note" (`considered`, 2026-11-30), raising the lean's note to a warning. In place of its last four sentences, the paragraph read: "The lean (the probe *Not confident (stations)*) is that `vtium check-config` writes a note, with exit status 0, when a file with several heads under the closed policy will run on a vtium that runs no session processes. Before the third slice lands, that is every vtium. After it, it is a vtium whose build lacks `split`, or which lacks an account or a kernel at its floor. This follows ADR-1401 D9, which makes a guard that a file turns off a note and never an error, so a file written for stations still passes `check-config`."

#### The checks the build makes first

The kernel check could not settle these. The first slice checks each one before it builds on it, in the tier 3 virtual machine where a check needs a VT or a card:

1. What logind does to the VT when a session takes control of it: whether `TakeControl` changes the VT's owner, and whether logind sets `K_OFF` or `KD_GRAPHICS`. *Measured 2026-11-13:* Yes, to both questions. When the session's own account calls `TakeControl`, logind makes that account the owner of the tty's file, and keeps the file's group and mode. logind sets `KD_GRAPHICS`, `K_OFF` and `VT_PROCESS`, with the switch signals sent to logind itself. It does the same for a greeter session of a system account, of type tty or wayland, and for root's session. When the controller calls `ReleaseControl`, logind sets `KD_TEXT`, `K_UNICODE` and `VT_AUTO`, and gives the tty's file back to root. When the controller exits without calling it, logind does the same within 100 ms. logind sets `K_UNICODE` whatever mode the VT had before, so a VT that was in `K_XLATE` comes back in `K_UNICODE`. `TakeDevice` hands the controller the card with master.
2. What seatd does to the VT. *Measured 2026-11-13:* When seatd enables a client's seat, it sets `KD_GRAPHICS`, `K_OFF` and `VT_PROCESS`, with the switch signals sent to seatd. It leaves root as the tty's owner. When the client closes the seat, seatd sets `KD_TEXT` and `K_UNICODE`, whatever mode the VT had before. seatd leaves the VT in `VT_PROCESS`, and the VT stays so after seatd stops. A switch to another VT still works after that. seatd hands the client the card with master.
3. How libseat's built-in backend keeps its privilege. *Measured 2026-11-13:* The backend keeps its privilege in a process of its own. `libseat_open_seat` forks, and the child runs seatd's server with the caller's credentials until the seat closes. The check measured a libseat 0.9.3 built with the backend. Its child ran as root with every capability. The caller then dropped root and still opened the card through the seat, with master. The child exited when the seat closed. The VT calls are seatd's, as in check 2. seatd's build leaves the backend out by default (`libseat-builtin`), and Arch's libseat lacks it: `LIBSEAT_BACKEND=builtin` fails there with "No backend matched name 'builtin'".
4. Whether util-linux's `login` refuses to run without root, from its source. *Measured 2026-11-13:* Yes. util-linux is under the GPL, so the check runs `login` instead of reading its source. Run without root on a pty that its account owns, `login` exits with status 1 and writes nothing to the pty. It logs "change permissions failed: Operation not permitted" for the pty. Run with no tty, it logs "bad tty". Run as root on the same kind of pty, `login -f tester` logs tester in.
5. polkit's default answers for `StartTransientUnit`, and for logind's power methods, when a system account calls them. *Measured 2026-11-13:* Arch installs no polkit by default. Without polkit, logind and systemd refuse a system account's `CanPowerOff`, `CanReboot`, `CanSuspend` and `StartTransientUnit` with AccessDenied, also inside the account's active greeter session. They answer root's session "yes", and they start root's unit. polkit 128 sets these defaults. logind's power-off, reboot and suspend actions are `auth_admin_keep` for any session and for an inactive one, and `yes` for an active one. systemd's manage-units action is `auth_admin`, `auth_admin` and `auth_admin_keep`. With polkit, the account's power questions answer "challenge" outside a session and "yes" inside its active greeter session. polkit refuses `StartTransientUnit` in both, because the call needs interactive authentication.
6. Whether a greeter session of a system account can call `TakeControl`. *Measured 2026-11-13:* Yes. A root process opens a session for a system account through vtium's own PAM file, `/etc/pam.d/vtium`. logind registers the session on seat0 and its VT, with the class greeter, and makes it active. The account's process calls `TakeControl`, then `TakeDevice` for the card and for the keyboard, and each call succeeds. So open question 2's answer works.
7. Whether a process without root can read `/dev/kmsg` through a descriptor that root opened, under `kernel.dmesg_restrict=1`. *Measured 2026-11-13:* Yes. With `kernel.dmesg_restrict` at 1, a process without root and with no capabilities reads the kernel's records through a descriptor of `/dev/kmsg` that root opened. The same process cannot open `/dev/kmsg` itself or call `syslog(2)`: each fails with EPERM.
8. Whether processes of one account are kept apart: that a process that is not dumpable cannot be traced, have its `/proc/<pid>/fd` read or a descriptor taken with `pidfd_getfd` by another process of its account, and that landlock's scopes keep signals inside a domain. *Measured 2026-11-13:* Yes, with landlock's scopes, on landlock ABI 10. Another process of the same account cannot trace a process that is not dumpable. It cannot read the process's `/proc/<pid>/fd` or `environ`, or take a descriptor with `pidfd_getfd`. That holds for the process's parent too, with Yama's ptrace scope at 1 or at 0. Not being dumpable does not stop a signal, or a connection to the process's abstract unix socket. Two processes, each in a landlock domain of its own that scopes signals and abstract unix sockets, can do neither to each other. Such a process cannot signal its parent outside the domain either, and a process outside the domain can still signal into it. Between two domains, landlock also stops tracing and `pidfd_getfd` for a process that is dumpable. These scopes need landlock ABI 6, which came with Linux 6.12.
9. That the drawer draws through its copy of a card's descriptor, with dumb buffers and page flips, after the broker sets master on the broker's copy. *Measured 2026-11-13:* Yes. A root process opens the card, sets master on its copy, and passes a copy over a socket with `SCM_RIGHTS`. A process without root cannot open the card itself. Through its copy, it sets a mode with a dumb buffer and makes 10 page flips, each waited for by its event. When root drops master on its copy, the other copy loses master, and a page flip fails with EACCES. The process without root cannot set master on its copy either. When root sets master again, the page flips work again.
10. That the drawer's own `DRM_IOCTL_SET_MASTER` fails with `EACCES` while its copy of the card already holds master, because `drm_setmaster_ioctl` checks the caller's permission before it checks whether the file is master. *Measured 2026-11-25:* Yes. While its copy of the card holds the master that root set on root's copy, the process without root gets `EACCES` from both `DRM_IOCTL_SET_MASTER` and `DRM_IOCTL_DROP_MASTER`. Its copy still holds master after each call, and a page flip through it still works. So the drawer cannot drop master itself either, and the broker drops it at each release. `make tier3-rootchecks` measured it on Linux 7.2.11, in check 9's run.

> Added 2026-11-22: check 10 comes from the gap-check's reading of `drm_auth.c`, which the bullet on DRM master in "What the broker does" rests on.

> Edited 2026-11-25: the first slice measured check 10. Its answer read: "*Not yet measured:* the gap-check read this in the source of Linux 7.2.14, and check 9 measured the call only after root had dropped master. The first slice measures it, since the drawer's wake-up must then ask the broker for master in every case."

On 2026-11-13 `make tier3-rootchecks` measured every check in the tier 3 guest, and each answer above gives what it found. The guest runs Linux 7.2.11, systemd 262.1, seatd 0.9.3, util-linux 2.42.4, PAM 1.7.3 and dbus-broker 37, from the Arch Linux Archive snapshot of 2026-10-20. polkit 128 comes from the same snapshot. The probes run as root and as a system account with no capabilities. `tools/tier3/README.md` says how to run the checks again, and the answers are in `target/tier3/rootchecks/answers.txt`.

#### The slices

1. **The broker in direct mode.** The broker does every job listed above, and one drawer holds every head and every console, as vtium does today. Tests show that the drawer's `/proc/<pid>/status` names the account `vtium` with no effective and no bounding capabilities, `NoNewPrivs: 1`, and that the drawer is not dumpable. They also show that a VT switch drops master and revokes the input devices, and that a SIGKILL of the drawer leaves the VT in text mode with its keyboard mode restored.
2. **Seat mode.** The drawer takes its devices from the seat manager, and the broker keeps the jobs that start and end processes, as open questions 2 and 3 settle it.
3. **A process for each session.** The drawer splits into the compositor and one session process for each console, over the messages above. This slice needs Linux 6.12 or later: landlock ABI 6, with `LANDLOCK_SCOPE_SIGNAL` and `LANDLOCK_SCOPE_ABSTRACT_UNIX_SOCKET` in each session process's domain. Without those scopes, a session process could signal another, SIGKILL included, and connect to its abstract unix sockets, since not being dumpable stops neither (check 8). Below that kernel vtium runs as one process, because Linux 6.12 is vtium's floor ("The kernel floor"). A restart under the third slice keeps each console's session and drops its terminal state, as a restart does today ("The third slice's design").

The second and third slices are built next, in that order. The card that separates the terminal side from the drawing side is built beside the second, as the list below says. The drawer's confinement follows the third slice ("The drawer's setup").

> Edited 2026-11-30, later: the maintainer decided that a restart keeps no terminal state (`considered`, 2026-11-30), which replaces the answers to questions 10 and 11 of 2026-11-21. In place of its last sentence, the third item read: "The third slice also keeps each console's terminal state through a restart of vtium: every mode in the terminal's mode table, the keyboard protocol's flags, the cursor's visibility and style, and which screen is active. A restart does not keep the screen's contents, the margins, the tab stops, the character sets, the title or the palette (`considered`, 2026-11-21, question 11). A program's redraw after the restart brings back most of those, and the restart resizes the grid anyway. A restarted vtium then sends a focus-in to each shown console whose kept modes have mode 1004 on, so a program that reports focus learns that it has it (question 10). The kept state has to outlive both the broker and the drawer, and the broker never parses it, so where the state waits during a restart is the third slice's design ("The third slice's open design" gives the lean)."

> Edited 2026-11-13: after check 8, the maintainer decided that the third slice needs Linux 6.12. The item ended at "over the messages above."

> Edited 2026-11-30: the maintainer put the second and third slices next and set vtium's kernel floor, in their words "Slices 2 and 3 now" (`considered`, 2026-11-30). The third item's sentence on an older kernel read: "On an older kernel vtium keeps one drawer for all sessions, as the first slice builds it (the maintainer, `considered`, 2026-11-13)." The item ended at "is the third slice's design." The paragraph on the order is new.

> Edited 2026-11-22: the maintainer put the work that keeps the terminals' modes through a restart into the third slice, decided which state it keeps, and decided the focus-in after a restart (`considered`, 2026-11-21, questions 10 and 11). The third item ended at "as the first slice builds it (the maintainer, `considered`, 2026-11-13)." The first item's tests read: "Tests show that the drawer's `/proc/<pid>/status` names an account other than root with no capabilities, that a VT switch drops master and revokes the input devices, and that a SIGKILL of the drawer leaves the VT in text mode with its keyboard mode restored."

> Note 2026-11-25, on the build: the maintainer decided that the split builds only behind a cargo feature, `split`, which the minspec build leaves out (`considered`, 2026-11-25). The split's code took about 32 KB of the minspec binary, although the split was still switched off, and left the binary 56 bytes under tier 3's budget (ADR-1200 D19). A build without the feature runs vtium as one process, as before the split. It carries no broker, no VT through the broker, no holder of the devices, no keeper of DRM master and no start of a helper through the broker, and it does not link the protocol's crate. The packaged builds and `make vt-accept`'s default features name `split`. D4's first paragraph read: "It is built in slices, listed below."

The slices are shaped so that the third does not undo the first:

- From the first slice on, the broker makes every pty and names it by its console. The third slice changes only which process receives the master.
- From the first slice on, the broker starts every process vtium runs. A session process is one more kind it starts, with the setup it already gives a helper.
- Before the third slice, the code that becomes a session process (the terminal, the pty and the picture store) and the code that becomes the compositor (the heads, the views and the painter) come to talk only through the values that the third slice sends over a socket: `Snapshot` and the requests one way, the input and the console's size the other. That change to the drawer's code is a card of its own, built beside the second slice. It holds no privilege code, and it would collide with the first slice's wiring in the same files (`considered`, 2026-11-21, question 6).
- The broker never reads the screen, so the third slice adds no root code beyond starting session processes.

> Edited 2026-11-22: the maintainer made the change to the drawer's code its own card, beside the second slice (`considered`, 2026-11-21, question 6). The list began "The first slice is shaped so that the third does not undo it:", and its third bullet read: "Inside the first slice's drawer, the code that becomes a session process (the terminal, the pty and the picture store) and the code that becomes the compositor (the heads, the views and the painter) talk only through the values that the third slice sends over a socket: `Snapshot` and the requests one way, the input and the console's size the other."

#### What the other records change when the slices land

- ADR-1401 D2 says that a display is a head inside vtium's one process, never a second process. That stays true of the compositor. Once the third slice lands, each console's session runs in a process of its own.
- ADR-1401 D10 says that a crash a program provokes with crafted output ends every session. Once the third slice lands, such a crash ends that console's session process, unless it reaches the compositor.
- ADR-1401 D13: the broker keeps the store of pty masters, as the unit's main process.
- ADR-1401 D16: a restart sends no focus-in, and a program turns mode 1004 on again after a restart. The sentence of D16's bullet on the end of a hand-over that keeps the modes once the third slice lands goes, with a dated edit.
- ADR-1101 and ADR-1200 D15: the broker starts each helper, at the drawer's request.
- `docs/concepts/security.md` and SECURITY.md change as each slice lands.

> Edited 2026-11-22: the bullets on ADR-1401 D13's kept state and on ADR-1401 D16 follow the maintainer's answers to questions 10 and 11 (`considered`, 2026-11-21). The bullet on D13 ended at "as the unit's main process."

> Edited 2026-11-30, later: a restart keeps no terminal state (`considered`, 2026-11-30, the kept state). The bullet on D13 ended: "Once the third slice lands, a restart also keeps each console's terminal state, as the third slice says." The bullet on D16 read: "ADR-1401 D16: until the third slice lands, a restart sends no focus-in, and a program turns mode 1004 on again after a restart. Once the third slice lands, a restarted vtium sends a focus-in to each shown console whose kept modes have mode 1004 on. D16's bullet on the end of a hand-over carries this, with a dated edit."

#### Open questions

No open question remains. The maintainer answered question 1 and then questions 2 to 6 on 2026-11-13, taking the lean each time (`considered`, 2026-11-13). Each answer is written into the section it settles, and the questions stay below as they were put.

1. **Which account each process runs as.** *Answered 2026-11-13: (a), by the maintainer (`considered`, 2026-11-13).* (a) One system account for the compositor, and one shared by every session process, each session process not dumpable and in a landlock domain of its own. (b) A user id for each session process, from a range the broker reserves. (c) A session process runs as the user who logged in on its console. The lean is (a). A process that is not dumpable cannot be traced by another process of its account (ptrace(2), "Ptrace access mode checking"), and landlock limits tracing between domains from Linux 5.13 and signals from Linux 6.12 (the kernel's landlock documentation; check 8 confirms both). Option (b) needs a reserved range of user ids, which a machine without systemd's sysusers has no standard way to make. Option (c) has no user before login, and it gives a defect the user's files.
2. **How the drawer gets a session the seat manager serves.** *Answered 2026-11-13: (a), by the maintainer (`considered`, 2026-11-13).* (a) The broker opens a greeter session through PAM for the drawer's account and starts the drawer in it, as display managers start their greeters. (b) The unit keeps its root session, the broker takes the seat through libseat, and the broker passes the devices to the drawer over the direct mode protocol. The lean is (a), because it is what the maintainer described: the seat manager serves the devices and the broker keeps the process jobs. logind lets only the session's own user or root call `TakeControl` (org.freedesktop.login1(5), systemd 262), so the session must be the drawer's. Option (b) keeps libseat and D-Bus in the root process. Check 6 decides whether (a) works.
3. **Who makes the VT calls in seat mode.** *Answered 2026-11-13: (a), by the maintainer (`considered`, 2026-11-13). After checks 1 and 2 showed that logind and seatd make `KDSETMODE` and `KDSKBMODE`, the maintainer decided that the seat manager makes those two, as (c) says, and that the broker keeps `VT_ACTIVATE` until a check covers switching VTs through libseat (`considered`, 2026-11-13).* (a) The drawer asks the broker for `KDSETMODE`, `KDSKBMODE` and `VT_ACTIVATE`, as in direct mode. (b) The drawer makes the VT its controlling terminal with `setsid` and `TIOCSCTTY`, as Xorg does when it runs without root. (c) Nobody makes them, if the seat manager already does. The lean is (a) until checks 1 and 2 show that (c) holds. The VT calls need the controlling terminal or `CAP_SYS_TTY_CONFIG` (D1's table). Option (b) splits the VT's jobs between two processes, and the broker still restores the VT after a crash.
4. **What the broker does after the drawer dies.** *Answered 2026-11-13: (a), by the maintainer (`considered`, 2026-11-13).* (a) It restores the VT and exits with a failure, so ADR-1401 D9 and D13 decide what follows, as they do today. (b) It starts a new drawer itself. The lean is (a). D9's getty fallback and D13's store already decide what a failure does under each policy, and (b) would add a restart policy, and a loop counter, to the root process.
5. **What happens to a session when its session process dies.** *Answered 2026-11-13: (a), by the maintainer (`considered`, 2026-11-13).* (a) The broker starts a new session process on the same pty master. That process shows an empty screen and sends a resize, as D13's recovery does, and the console's respawn count bounds how often this happens. (b) The broker hangs the session up. The lean is (a). It keeps the user's programs running, as a restart of vtium does today (ADR-1401 D13 items 4 and 5). The respawn count stops a program whose output crashes its session process again and again (`respawn` in `crates/vtium/src/head/console.rs`).
6. **Whether the selection stays shared.** *Answered 2026-11-13: (a), by the maintainer (`considered`, 2026-11-13).* (a) One selection for the whole of vtium, as today. (b) One selection for each head. (c) One for each console. The lean is (a). A program can write the selection but never read it (security.md), and its text reaches another session only when the user pastes it there. Option (c) stops copying from one console to another.

### What the stream reaches beyond the screen

| Channel | What it reaches | Control | Issue |
|---|---|---|---|
| Replies | the program reading the pty | the reply rule (docs/architecture.md, "Determinism") and the reply queue's bound | the terminal's modes and replies; the pty and event loop |
| Kitty file and shared-memory media | the user's files | the helper, as the session's user (D2) | the image helper and its sandbox |
| OSC 50 font paths | the user's files | the helper, with the same identity and path rules, as kmscon ADR-103 planned | runtime font changes |
| OSC 52 write | the clipboard | the OSC string bound; reads refused (ADR-1000) | the OSC string bound and OSC 52 copy-out |
| setBackground | the display | behind `allow-display-ops`, on by default; only a console a head shows; on the kernel's VT only, ignored under a seat manager (ADR-1401 D16) | display hand-back |

### Where vtium departs, and where the gaps go

- **The login child's descriptors:** the C reference relied on `O_CLOEXEC` and closed nothing explicitly. A runtime test checks that the child holds only fds 0-2 after exec while the spawner holds others open.
- **The helper controls that the image helper's issue does not yet list** become its gates, each with a test: from D2, `setsid`, the ids read back, the ambient capabilities cleared, `TMPDIR` as the only environment, the credentials resolved before the fork, the restart rules, and the seals checked before the size.
- **`t=s` unlinks:** any program writing to the pty can make the helper unlink any shared-memory object the session's user owns, once it is read (recorded in the C fork's issue on a seccomp or landlock filter for the image helper). The image helper's issue accepts this on the record or narrows which names are unlinked, and tests its choice.
- **OSC 50 font paths** go through the helper, as the C reference planned and never built.
  - *Note (2026-10-28):* ADR-1200 changes what OSC 50 reaches: it switches only among vitrified sets already built into the root-owned store, behind `allow-font-ops`, and never names a font path, so no path goes through the helper for it. ADR-1200's D15 reuses this helper for another job: on any build, it generates glyphs no built set holds from the frit, as the session's user in this sandbox, and hands back glyph chunks the main process checks for bounds and dimensions only, as it does decoded images. The helper exits after an idle interval (ADR-1301 D2, D2 above). *Edited 2026-10-28:* the operator reversed ADR-1200's ban on generating at run time on minspec; this read "on a build that isn't minspec, it rasterises a size a set lacks".

> Added 2026-10-29: the configuration file's `login` key chooses the command each session's login child runs as root, and vtium reads that file with no ownership check today: `crates/vtium/src/config/mod.rs` refuses only a path that is not a regular file. ADR-1401 D10 reads the head file, the profiles and the frits only when root owns each and neither group nor others can write it, as `sshd`'s `StrictModes` does, so a head's own `login` key takes that check. The file that holds the configuration's `login` key needs the same check; whether it gets it, and what a file that fails it does, is an open question.

> Added 2026-10-29: the operator decided that the file holding the `login` key takes the head file's ownership check of ADR-1401 D10 (`considered`).

## Consequences

### Positive

- vtium keeps a model the C reference's reviews already tested, with no new privilege code to get wrong.
- Every layer runs from a plain unit, an init script or a hand launch; systemd, logind and libseat add to it and never gate it.
- The login session is the one getty gives: sudo, root's console, the user's home and `/tmp` behave as under getty.
- The minspec build links no libsystemd and no libseat.
- Under D4, a defect in the parser, the screen or the renderer no longer runs as root, from the first slice on. From the third slice on, it reaches only its own console's session.
- Under D4, the broker restores the VT after any end of the drawer, including a SIGKILL that today skips the panic hook.
- Under D4's kernel floor, vtium has two shapes, one process and the full split, and the tests and tier 3 cover those two. vtium tests the floor by what the running kernel supports, so a kernel booted without landlock runs as one process and logs why.

### Negative

- Until D4's first slice is built, a defect in the parser, screen, renderer or input path runs as root.
- systemd's sandboxing goes unused.
- A root console login on a system without logind gets no file media, as in the C reference.
- D4 adds privilege code: the broker, and the protocol it reads from the drawer. Each VT switch costs a round trip between the broker and the drawer, and a hung drawer holds up a switch away for up to 10 s.
- Under D4, a machine that lacks the drawer's account gets no split, and vtium there runs as root for life, as D1 says.
- D4's third slice adds a process and a socket for each console, and the screen crosses between processes for each frame.
- Once D4's third slice lands, a machine whose kernel is below the floor, such as one on a 6.1 or 5.15 long-term kernel, gets no split, and the code that parses the sessions' output runs as root there. The first slice splits on such a machine today.
- A restart of vtium drops each console's screen, scrollback and terminal modes, as it does today. The session survives, and only its program's redraw brings the screen back. A mode that a program turned on, such as focus reports, stays off after a restart until the program turns it on again.
- Seat mode has two units, and the choice between them is made when the VT is turned on, before vtium can find what the machine supports.

### Neutral

- SECURITY.md's scope, "vtium runs as root on a virtual console", stays true until D4's first slice is built.

> Edited 2026-11-30: the Positive bullet on two shapes and the Negative bullet on a kernel below the floor are new, from the kernel floor the maintainer set (`considered`, 2026-11-30).

> Edited 2026-11-30, later: the last two Negative bullets are new, from the maintainer's answers on the kept state and the seat units (`considered`, 2026-11-30).

> Edited 2026-11-22: the Negative bullet on privilege code gained the release bound's cost, and the bullet on a missing account is new, from the maintainer's answers to questions 2 and 5 (`considered`, 2026-11-21).

> Edited 2026-11-13: D4 adds the split's consequences. The first Negative bullet read "A defect in the parser, screen, renderer or input path runs as root.", and the Neutral bullet ended at "stays true".

## Alternatives Considered

- **A privilege split in one binary:** a root parent that keeps the login spawn, the VT, DRM master and the helper's identity switch, passing descriptors to an unprivileged terminal process, as OpenSSH separates privilege. Not adopted: the operator chose the C reference's flow over building something novel before its architecture is understood. Reopened when a defect in the code that reads the stream is shown to run code as root, or when the operator asks for it. *Adopted 2026-11-13 as D4,* when the maintainer asked for it, with one drawing process for each session in the end.
- **One drawer for every session.** Not adopted (the maintainer, 2026-11-13): a drawer that crafted output has taken over would hold every session's pty master, a root shell's and a login prompt's included. It remains D4's first two slices on the way to a process for each session.
- **One drawer for every session on a kernel without landlock ABI 6.** Adopted 2026-11-13 and dropped 2026-11-30, when the maintainer set vtium's kernel floor (D4, "The kernel floor"). It would keep a third shape of vtium, with its own tests and tier 3 variants, which tier 3 could never run, because every machine vtium is tested on runs Linux 6.12 or later.
- **Refusing to start below the kernel floor.** Not the lean: vtium takes getty's place, and a VT whose console refuses to start has no login. Under the closed policy no getty takes the VT (ADR-1401 D9). The probe *Confident (below the floor)* puts this to the maintainer.
- **A unit that keeps `PAMName=` wherever vtium will not split in seat mode.** Not the lean: the unit cannot know before vtium starts whether vtium will split, because a missing account and the kernel's floor are found at run time (D4, "Seat mode under the split"). *Adopted 2026-11-30 as two seat units,* when the maintainer chose them so that PAM's modules stay out of vtium's root process. `vtium console enable --seat` chooses the unit, and a vtium on the split's unit that cannot split runs as one process outside a logind session (D4, "Seat mode under the split").
- **A one-process vtium that opens its own greeter session through PAM.** The lean until 2026-11-30, with one seat unit for both shapes. Not adopted: PAM's modules would run inside vtium's root process, and the one-process build would gain PAM code (D4, "Seat mode under the split").
- **Keeping each console's terminal state through a restart,** in a memory file for each console that the broker keeps beside the pty master. The lean until 2026-11-30. Not adopted: it adds code, a descriptor for each console in systemd's store and a record whose layout binds vtium's versions to each other, while a program's redraw brings back most of a screen (D4, "The third slice's design").
- **A start order in the protocol that tells the drawer its mode.** Not the lean: the drawer would wait for one message before it could open a device, and the protocol would gain a message that the broker sends once (D4, "Seat mode under the split").
- **The drawer holds the VT as its controlling terminal**, so that it makes the VT calls without a capability, as Xorg does when it runs without root. Not adopted for direct mode: the drawer still cannot set or drop DRM master on a card that another process opened, or that it opened while a desktop held master, so the broker must handle master anyway. The broker also still needs `CAP_SYS_TTY_CONFIG` to put back the keyboard mode after a crash. It was weighed for seat mode's VT calls too, and the maintainer chose the broker for them (D4, open question 3).
- **Unprivileged only through a seat.** Not adopted: it needs a seat daemon, and `/bin/login` still needs root. The kernel check of 2026-11-13 adds that `login`, the helpers, the power keys and reaping need a root process in seat mode too, and that direct mode, the default install, would keep root for life.
- **Unit sandboxing, `ProtectSystem=strict` and `NoNewPrivileges` among it.** Rejected: the login session inherits it (D3).
- **Reading logind's state under `/run/systemd` in place of sd-login.** Rejected: systemd does not document those files as an interface (external, not re-verified).

> Added 2026-11-30: the four bullets after "One drawer for every session" follow the kernel floor that the maintainer set and the leans on the second slice (`considered`, 2026-11-30).

> Edited 2026-11-30, later: the maintainer's answers of the interview (`considered`, 2026-11-30) adopt the unit that keeps `PAMName=`, as one of two seat units, and drop the two leans that the bullets after it name. The bullet on the unit ended at "(D4, "Seat mode under the split")." The two bullets after it are new.
