---
contract: adr/v1
kind: decision
verb: add
capability: platform
amends:
  - 'ADR-1401#D12: vtium-config for the configuration, and `vtium` for the running console'
basis:
  - operator: aaronsb
    level: directed
    said: "At once, program's own kept"
    via: the maintainer's answer on 2026-11-30 (evening) to the gap-check on reloading the configuration, on whether a running program's console takes a changed color scheme, as the decision log of that day records it (decision 196)
  - operator: aaronsb
    level: directed
    said: "Program's switch stays"
    via: the maintainer's answer on 2026-11-30 (evening) to the same gap-check, on whether a reload overrides a font that a program switched with OSC 50, as the decision log of that day records it (decision 196)
  - operator: aaronsb
    level: directed
    said: "Apply rest, keep those heads"
    via: the maintainer's answer on 2026-11-30 (evening) to the same gap-check, on a reload that would end sessions (a head removed or renamed, or caps lowered), as the decision log of that day records it (decision 196)
  - operator: aaronsb
    level: guided
    said: "1 seems sane but does it have a pattern that other tools use?"
    via: the maintainer's answer on 2026-11-30 (evening) to the same gap-check, on the trigger, whose lean was SIGHUP and `systemctl reload` in vtium, the control socket's `reload` with an answer for vtium-config, which never sends a signal, and no file watch; the record keeps the lean for the maintainer to confirm (decision 196)
  - evidence: "The gap-check on reloading the configuration, read-only against integration at 60d55ed93. The console reads vtium.conf whole once, at start (`config::load` in crates/vtium/src/main.rs). After that it reads only the four font keys again, at a session's end (`reread_font_keys` in crates/vtium/src/app/fonts.rs, called from `return_font`), and batch.conf at a session's end (`reread_batch`, `batch_changed` and `catch_up` in crates/vtium/src/app/batch.rs). `Outcome::reload` in crates/vtium-settings/src/outcome.rs implements ADR-1401 D7's rule for which file a reload accepts, and nothing in vtium calls it. The loop handles SIGTERM and SIGINT (main.rs and broker/mod.rs) and SIGRTMIN+1 and +2 for blank and wake; SIGHUP keeps its default action and ends vtium, which systemd counts as a clean end (docs/systemd.md), so the unit stops and every session on the VT hangs up. vtium opens its VT with O_NOCTTY, so no terminal hangup sends it SIGHUP. The unit, crates/vtium/install/vtium@.service, has `Type=notify` and no `ExecReload=`. The broker protocol has `Order::Blank` and `Order::Wake` and no reload message. A running console's palette changes only at its next session (`set_reset_palette` in crates/vtium-term/src/terminal.rs)."
  - evidence: "systemd.service(5) and sd_notify(3) at systemd 262, read 2026-11-30. `ExecReload=` runs commands that trigger a reload, and $MAINPID allows `ExecReload=kill -HUP $MAINPID`. The page calls that line 'usually not a good choice, because this is an asynchronous operation', and strongly recommends either `Type=notify-reload` or an `ExecReload=` command that 'also synchronously waits for it to complete'. `Type=notify-reload` (added in version 253) sends SIGHUP to the main process, by default, and waits for `RELOADING=1` with `MONOTONIC_USEC=` and then `READY=1`; immediately before it sends the signal, systemd checks that the main process handles it, and if not 'logs a warning but the reload signal is still sent'. The start timeout also applies to a reload. sd_notify(3): a service that sends `RELOADING=1` must send `READY=1` when the reload completes."
  - evidence: "Daemons' own pages, read 2026-11-30 on this machine: sshd(8) of OpenSSH 10.6p2 says sshd 'rereads its configuration file when it receives a hangup signal, SIGHUP'. named(8) of BIND 9.20.30 says 'SIGHUP: This signal forces a reload of the server', and rndc(8) of the same release sends `reload` to the name server over an authenticated control channel and receives the server's response."
  - evidence: "kitty 0.50.0's own documentation (conf.rst, glossary.rst and the remote control reference, read 2026-11-30 from /usr/share/doc/kitty): kitty reloads its configuration on SIGUSR1, on a key, and when the file changes (`auto_reload_config`), and its remote control protocol has a `load-config` command. A terminal emulator that reloads on a signal also offers a request over its control channel; kitty's configuration is a user's own file, which kitty watches."
  - precedent: ADR-1401
  - precedent: ADR-1201
  - precedent: ADR-1205
  - precedent: ADR-1304
  - precedent: ADR-1006
  - precedent: ADR-1500
  - precedent: ADR-1400
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "1 seems sane but does it have a pattern that other tools use?"
    via: the maintainer's answer on 2026-11-30 (evening) to the gap-check on reloading the configuration, as the decision log of that day records it (decision 196); on the trigger, whose lean was SIGHUP and systemctl reload in vtium, the control socket's reload with an answer for vtium-config, and no file watch. The question was answered with the common pattern, and the lean stays for the maintainer to confirm
  - operator: aaronsb
    said: "At once, program's own kept"
    via: the maintainer's answer on 2026-11-30 (evening) to the gap-check on reloading the configuration, as the decision log of that day records it (decision 196); on whether a running program's console takes a changed color scheme
    covers: [colors]
  - operator: aaronsb
    said: "Program's switch stays"
    via: the maintainer's answer on 2026-11-30 (evening) to the gap-check on reloading the configuration, as the decision log of that day records it (decision 196); on whether a reload overrides a font that a program switched with OSC 50
    covers: [fonts]
  - operator: aaronsb
    said: "Apply rest, keep those heads"
    via: "the maintainer's answer on 2026-11-30 (evening) to the gap-check on reloading the configuration, as the decision log of that day records it (decision 196); on a reload that would end sessions: a head removed or renamed, or caps lowered"
    covers: [sessions]
  - operator: aaronsb
    said: "I agree with trigger lean you have"
    via: in conversation, 2026-11-30, after the steering session explained that daemons reload on SIGHUP, which systemd's ExecReload sends, and that programs with a control socket pair the signal with a request that answers
    covers: [trigger]
  - operator: aaronsb
    said: "Same as identify (Recommended)"
    via: "the interview of 2026-11-30, question tool; row 10, on who may ask a console to reload: root, vtium's own user and anyone logged in on one of its consoles, the people who may ask identify"
    covers: [who may ask]
  - operator: aaronsb
    said: "Both as written (Recommended)"
    via: the interview of 2026-11-30, question tool; row 11, on what a reload reports (ok and a code for each changed key that waits, the log with a start's warnings, vtium-config saying the codes in words) and on ExecReload running vtium reload, which asks over the socket and waits, rather than kill -HUP
    covers: [what a reload reports]
  - operator: aaronsb
    said: "agree [the keys that wait for the next session, backspace-delete, TERM, text-direction, cluster-width and the cursor's blink, reach a console's next session after a reload, applied at the respawn reset]"
    via: the maintainer's answers to the overnight list, in conversation, 2026-12-02
  - operator: aaronsb
    said: "yes [systemctl reload works through Type=notify-reload with ReloadSignal=SIGHUP]"
    via: the maintainer's answers to the overnight list, in conversation, 2026-12-02
  - operator: aaronsb
    said: "keep alive [a head whose rules take away its last display on a reload]"
    via: the maintainer's answers to the overnight list, in conversation, 2026-12-02
observable:
  - "On a VT where vtium runs from its unit, `systemctl reload vtium@ttyN` after a change of `palette` and `font-size` in /etc/vtium/vtium.conf changes the colors and the size on every console of that VT at once; the shell in each console keeps running, and its screen and scrollback are kept"
  - "`kill -HUP` sent to vtium's main process does the same reload, in one process and under the privilege split, and vtium keeps running"
  - "`vtium reload --vt N` prints the answer: `ok` alone, or `ok` followed by each changed key that waits and what it waits for, such as `next-session=login` or `restart=display-wait`"
  - "A reload of a vtium.conf that does not parse answers `error not-applied invalid`, changes nothing on screen, and logs the same lines a start logs for that file"
  - "A program that set color 1 with OSC 4 keeps that color through a reload that changes the scheme, and takes the new scheme's color 1 after it resets the color with OSC 104"
  - "A console whose font a program switched with OSC 50 keeps the switched font through a reload that changes `font-name`, and returns to the new configured font when its session ends"
  - "A reload that removes a head holding a session leaves that head and its session running, answers `sessions-end=head:NAME`, and applies every other change"
  - "vtium-config's Save on a console of a running vtium applies a saved look with no restart question and no lost scrollback; against a vtium that has no control socket, Save asks the restart question as before"
  - "Under the privilege split with a valid closed file installed while an open policy runs, a reload writes `/run/vtium/ttyN.closed`"
status: accepted
date: 2026-11-30
deciders:
  - aaronsb
related:
  - ADR-1401
  - ADR-1201
  - ADR-1205
  - ADR-1304
  - ADR-1006
  - ADR-1500
  - ADR-1400
  - ADR-1403
  - ADR-1510
---

# ADR-1406: vtium reloads its configuration without ending a session, on SIGHUP and on the control socket's reload request

## Summary

- **Decided by the maintainer (2026-11-30):** a reload never ends a session. A changed color scheme applies to every console at once, and a color that a program set itself with OSC 4 stays until the program resets it (D4). A font that a program switched with OSC 50 stays until its session ends, as ADR-1201 D11 decides, except that Save's own reload ends the switch when the saved font is the one shown (D5). A reload that would end sessions, because it removes or renames a head or lowers a cap below the consoles open, applies everything else. The heads that hold sessions keep running until those sessions end or vtium restarts, and the answer says what waits (D6).
- **Decided by the maintainer (2026-11-30), on how a reload starts, who may ask and what it answers:** SIGHUP reloads vtium, in one process and through the root process under the privilege split. `systemctl reload vtium@ttyN` works, through `Type=notify-reload` with `ReloadSignal=SIGHUP`: systemd sends SIGHUP and waits until vtium reports the reload done. The control socket of ADR-1401 D12 gains the request `reload`, which answers. vtium-config uses only that request and never sends a signal, so it never ends the sessions of an older vtium that has no reload; with no socket it asks the restart question as before. Nothing watches the file (D1). `reload` is taken from the same people as `identify`: root, vtium's user, and a user logged in on one of its consoles. The answer is `ok` and a fixed code for each changed key that waits, and the log gets the same warnings a start gives (D7).
- **Proposed by this record's agent:** the key classes, which follow the code's existing paths (D3); that the root process reads the files once and hands the drawing process the same bytes (D2, D8); that a lowered scrollback cap waits for each console's next session, so a reload drops no lines (D3); that vtium-config resets the colors Use set once Save's reload has applied (D9); that any reload which configures the font a switch shows ends that switch, so Save's reload needs no mark of its own (D5); that colors a program set with OSC 10, 11 and 12 stay as OSC 4's do (D4); and that a reload ends root's grant of a font trial once the batch makes the font active (D10).
- **Trades away:** vtium gains a second path into its configuration while it runs, beside the start, and each key needs a class that says when a change takes effect. A head kept for its sessions runs a configuration older than the file until its sessions end, so `vtium config status` and the answer must say so. vtium-term keeps a mark for each color a program set. `systemctl reload` reports success for a file that vtium refuses, which only the log and `vtium reload` show.
- **One-way?** No. The trigger and the answer are new interfaces, and the answer's codes are fixed once a release ships them (ADR-1401 D12). A reload changes nothing on disk, so a key's class can move later without a migration.
- **Probes:**
  - *Confident (trigger):* SIGHUP reloads vtium, `systemctl reload` runs `vtium reload` from the unit, which asks over the control socket and waits, vtium-config asks only over the socket, and nothing watches the file. This is the common pattern for a daemon, and the socket keeps vtium-config from ending an older vtium's sessions. Is that the trigger you want? (Answered 2026-11-30; see `considered`.)
  - *Confident (colors):* a changed scheme applies at once to every console, and a color a program set stays until it resets it. (Answered 2026-11-30; see `considered`.)
  - *Confident (fonts):* a program's OSC 50 switch stays until its session ends, and Save's reload ends it when the saved font is the one shown. (Answered 2026-11-30; see `considered`.)
  - *Not confident (sessions):* a change that would end sessions applies everything else and keeps those heads running until their sessions end or a restart. (Answered 2026-11-30; see `considered`.)
  - *Confident (who may ask):* `reload` is taken from root, from vtium's user, and from a user logged in on one of its consoles, as `identify` is. A reload applies only what root installed, so it grants nobody anything. Should anyone on the consoles be able to ask? (Answered 2026-11-30; see `considered`.)
  - *Confident (what a reload reports):* vtium answers `ok` with a code for each changed key that waits, naming what it waits for, and logs the same warnings as a start. vtium-config says the codes in words. Is that enough for Save to tell you what applied? (Answered 2026-11-30; see `considered`.)
- **Inversion:** The decision sits between "every change needs a restart", which is today's console, where Save restarts vtium and each screen loses its contents, and "every change applies live", where a reload rebuilds heads, moves sessions and hangs up what has no place. vtium applies what it can without ending a session, and names what waits for a later session or a restart.

> Edited 2026-11-30, later: the maintainer confirmed the trigger, and answered the last two probes in an interview through the question tool, each as leaned (`considered`, 2026-11-30). The second bullet began "**Proposed, for the maintainer to confirm:**". The trigger's probe ended "(Asked 2026-11-30; see `considered`.)". The third bullet listed, after "(D2, D8);", "that `ExecReload=` runs `vtium reload` and not `kill -HUP` (D1);", which the maintainer's answer on what a reload reports now decides.

## Context

vtium reads vtium.conf whole once, at start. While it runs, it reads only the font keys again, and batch.conf, when a session ends (`basis`). So a saved look, font or color scheme reaches a console only at its next login or at a restart. vtium-config's Save therefore asks "Restart vtium so that the new file applies now?", and a restart keeps the sessions (ADR-1401 D13) but loses each screen's contents and scrollback. The work that reloads the configuration without ending the session asks for the change to apply while the sessions and their screens stay.

Much of what a reload needs is already built for one head at a session's end: the batch read again, a head's vtlook and font chosen again, the pointer files loaded again, the glyphs dropped, and the head laid out again. vtium-settings also holds ADR-1401 D7's rule for which file a reload accepts. Several records already say what a reload must do once it exists: ADR-1401 D7 (which file a reload accepts), D9 (the closed marker a reload writes) and D12 (the trial runs on the reload), ADR-1304 D5 (the vtlook is read again), ADR-1006 (`cluster-width` and `text-direction` keep their running values) and ADR-1201 D4 (the look settings that have no live control wait for the reload). None decides the reload itself: what triggers it, which keys change in place, what it reports, or how the privilege split routes it. This record does.

Today SIGHUP ends vtium. The signal keeps its default action, and systemd counts an end by SIGHUP as clean, so the unit stops, the file-descriptor store closes and every session on the VT hangs up (docs/systemd.md). vtium opens its VT with `O_NOCTTY`, so no terminal hangup ever sends it SIGHUP, and the signal is free for a reload.

A daemon on Linux conventionally rereads its configuration on SIGHUP. sshd rereads its configuration file when it receives SIGHUP, and for named, SIGHUP "forces a reload of the server" (`basis`). systemd's `systemctl reload` runs the unit's `ExecReload=`, and a unit of `Type=notify-reload` has systemd send SIGHUP and wait for the service to say that the reload is done. systemd.service(5) advises against a bare `ExecReload=kill -HUP $MAINPID`, because the signal is asynchronous, and recommends a command that waits for the reload to complete (`basis`). A daemon with a control channel pairs the signal with a request that answers: BIND's rndc sends `reload` to named over its control channel and receives the server's response, beside named's SIGHUP (`basis`).

A signal carries no answer, so its sender cannot learn what applied. A signal sent to a vtium built before this record ends that vtium, and with it every session on its VT. An upgrade leaves the running vtium in place until its next start (ADR-1500 D7), so for a while a newer vtium-config can meet an older console.

Four words recur below. A **reload** is vtium reading its configuration again while it runs and applying it. A **key's class** says when a changed key takes effect. A **session** is the program vtium runs in one console, with its pty. The **answer** is the line vtium sends back for a `reload` request.

## Decision

D1 sets what triggers a reload, and D2 what a reload reads and applies. D3 sorts the keys into classes. D4 and D5 set what happens to colors and fonts that a program chose. D6 decides a change that would end sessions. D7 says who may ask and what vtium answers. D8 places the reload in the privilege split and the other ways vtium runs. D9 changes vtium-config's Save and restore, and D10 says what a reload does to root's grant of a font trial. D11 lists what this record changes in other records and pages.

### D1: what triggers a reload

- **SIGHUP.** vtium reloads when its main process receives SIGHUP, in one process and under the privilege split, where the root process is the main process (D8). This is the trigger for scripts, for a vtium run by hand, and for init systems other than systemd. vtium handles SIGHUP in its loop beside SIGTERM and SIGINT, so a reload runs between two turns of the loop, never inside one.
- **The control socket's `reload`.** ADR-1401 D12's socket, `/run/vtium/<tty>/control`, takes the request `reload`. vtium reloads and answers on the same connection once the reload has applied (D7). A reload that a signal starts and one that a request starts do the same work.
- **`vtium reload --vt N`.** The vtium binary gains `reload` beside `blank` and `wake`. It sends the socket's `reload` to the vtium on VT N, prints the answer, and exits 0 on `ok` and 1 on an error. It never sends a signal. Where VT N has no control socket, it says that this vtium cannot reload and must restart, and exits 1.
- **`systemctl reload`.** The unit is `Type=notify-reload` with `ReloadSignal=SIGHUP`. `systemctl reload vtium@ttyN` has systemd send SIGHUP to vtium's main process, and systemd starts no process for it, so it resets no TTY. vtium sends `RELOADING=1` and `READY=1` (below), so systemd waits until the reload has ended. A file that vtium refuses shows in the log, and `systemctl reload` still succeeds, where `vtium reload` exits 1. systemd sends SIGHUP to a vtium from before this record too, and that vtium ends with its sessions.
- **What systemd is told.** When a reload begins, whatever started it, vtium sends `RELOADING=1` with `MONOTONIC_USEC=` over the unit's notification socket, and `READY=1` when it ends, as sd_notify(3) describes. `systemctl status` then shows the unit reloading. A vtium with no notification socket sends nothing.
- **vtium-config never sends a signal.** vtium-config asks for a reload only through the socket's `reload`, so it never ends an older vtium. With no socket it asks the restart question as it does today (D9).
- **Nothing watches the file.** A reload happens only when someone asks for it. ADR-1401 D7 treats a reload as the owner's deliberate change. A watch would apply a half-made edit, and every file in turn of a Save that writes several.
- **One reload at a time.** A reload asked for while another runs waits for it, then reloads once more. Several SIGHUPs that arrive during one reload cause one more reload, not several.

> Note 2026-12-01: the unit has no `ExecReload=` for now, so systemd refuses `systemctl reload vtium@ttyN` and changes nothing. `vtium reload --vt N` and SIGHUP reload vtium as this section decides. The work that built the control socket and `vtium reload` found that `ExecReload=` hangs up the VT. systemd resets a unit's `TTYPath=` around every process the unit starts, not only around its main process. systemd.exec(5) says that `TTYReset=` and `TTYVHangup=` act "before and after execution", and at systemd 262 `exec_invoke` in src/core/exec-invoke.c calls `exec_context_tty_reset` for each process it starts. So the unit's `TTYReset=`, `TTYVHangup=` and `TTYVTDisallocate=` act on the VT before the `ExecReload=` command runs. In tier 3, `systemctl reload vtium@tty2` hung up tty2, vtium could not take the VT's graphics mode back and exited, and the unit ended inactive. A vtium from before this record ends the same way, because the hangup comes before `vtium reload` runs. The bullet on `systemctl reload` above, D11's bullet on the unit, and the consequence that `systemctl reload` reaches the same reload as SIGHUP therefore wait. `tools/vt/units.sh` refuses to make a unit with both `ExecReload=` and `TTYPath=`. Two ways bring `systemctl reload` back, for the maintainer to choose:
>
> - **`Type=notify-reload` with `ReloadSignal=SIGHUP`.** systemd sends SIGHUP to the main process and starts no process, so no TTY is reset, and vtium already sends `RELOADING=1` and `READY=1`. The cost: `systemctl reload` succeeds whenever vtium finishes a reload, so a file that vtium refuses shows only in the log, where `vtium reload` exits 1. systemd sends SIGHUP to a vtium from before this record too, which ends it and its sessions, as the alternative "`Type=notify-reload`" below says. systemd before 253, such as Debian 12's 252, does not know the type, so the unit would need a version check or a second form there.
> - **vtium resets its VT itself.** The unit drops `TTYReset=`, `TTYVHangup=` and `TTYVTDisallocate=` and keeps D1's `ExecReload=`. vtium then resets, hangs up and disallocates its VT at its start and its end. The cost: those settings are the crash recovery that ADR-1400 and ADR-1500 rely on. After SIGKILL, a crash, or the watchdog's SIGABRT (ADR-1500 D7, the note of 2026-11-29), no code of vtium's runs, so a command of vtium's own, such as an `ExecStopPost=` line, would have to do the reset. This is the larger change.

> Edited 2026-12-02: the maintainer chose the first way, `Type=notify-reload` with `ReloadSignal=SIGHUP` (`considered`, 2026-12-02). So `systemctl reload` works again, D11's bullet on the unit names the type, and the unit keeps `TTYReset=`, `TTYVHangup=` and `TTYVTDisallocate=`. The costs the note above names stay. A refused file shows only in the log and in `vtium reload`'s answer. A vtium from before this record ends on the signal, as it ended under `ExecReload=`, where the hangup came first. systemd before 253 does not know the type, and the card that builds the unit decides how a unit serves such a system. The bullet on `systemctl reload` read: "**`systemctl reload`.** The unit gains `ExecReload=/usr/bin/vtium reload --vt=%I`. So `systemctl reload vtium@ttyN` waits until vtium has applied the reload, and fails when vtium refuses it, as systemd.service(5) recommends. A vtium from before this record has no socket, so `systemctl reload` on it fails and ends nothing. The unit keeps `Type=notify`." The Summary read "`systemctl reload vtium@ttyN` works, through an `ExecReload=` that asks vtium over its control socket and waits for the answer." Its "Trades away" read "`systemctl reload` depends on the control socket, so it works only on a vtium that has one." D11's bullet on the unit began "The unit gains `ExecReload=` (D1)". The Positive consequence on an older vtium ended "that vtium-config or the unit asks for." The Negative one read "`systemctl reload` needs the control socket, so it works only from the release that builds the socket." The alternative `Type=notify-reload` was not taken, because SIGHUP would end an older vtium's sessions; that cost is now accepted, and the alternatives name the two forms not taken.

> Note 2026-12-03: built. The unit, and the seat units that `tools/vt/units.sh` makes from it, are `Type=notify-reload` with `ReloadSignal=SIGHUP`. They keep `TTYReset=`, `TTYVHangup=` and `TTYVTDisallocate=`, and have no `ExecReload=`. vtium already sent `RELOADING=1` with `MONOTONIC_USEC=` and `READY=1` around each reload, in one process and from the root process under the split, so the unit is the only change. systemd takes a `RELOADING=1` only when its time is no earlier than the signal it sent. A SIGHUP that comes while a reload runs gets a reload of its own once the first one's `READY=1` is sent, with a later `RELOADING=1`, so `systemctl reload` waits for a reload that read the file after it asked. systemd before 253 does not know the type: it logs the line, ignores it and runs the unit as `Type=simple`. There the start waits for no `READY=1`, so the display manager is no longer held back until vtium holds its VT, and systemd refuses `systemctl reload`, while SIGHUP and `vtium reload` still reload. The unit serves such a system that way rather than in a second form, as the fallback to a getty at each failure already needs systemd 254. Tier 3's `split-reload` and `reload` checks now run `systemctl reload` too.

### D2: what a reload reads and applies

- **The same files and the same reader as a start.** A reload reads vtium.conf and the batch, `batch.conf` and `batch.d`, with the reader vtium starts with, and runs the same checks: D10's ownership check, the policy, and the rest (ADR-1401 D7). Frits, vtlooks, color schemes and pointer files are read as they are read at start, when a head resolves them.
- **Which file applies.** ADR-1401 D7 decides it. While an open policy runs, a reload applies any valid, trusted file, a closed one included. While a closed policy runs, it applies only a valid, trusted closed file. Anything else leaves what runs as it is: a missing file, an untrusted one, a file with an error that drops something (ADR-1401 D7, its note of 2026-11-23), and, under closed, an open one. A key that vtium does not know is reported and ignored, as at start (ADR-1510 D2), and does not stop the file applying.
- **All or nothing.** A file that applies, applies in full by D3's classes. A file that does not apply changes nothing, and the answer says why (D7).
- **The log.** A reload logs the same warnings and errors a start logs for the same file, then one line for each changed key that waits, naming what it waits for.
- **The closed marker.** A reload that applies a closed file while an open policy ran writes `/run/vtium/<tty>.closed`, as ADR-1401 D9 decides.
- **A reload during a trial.** While ADR-1401 D12's `trial` or `preview` runs, a reload answers `error trial-running` and changes nothing. When the trial ends, vtium goes back to what it ran before, and a reload asked for after that applies the installed file. A font trial that a program started with OSC 50 `trial:` is left as it is, and the reload applies around it.
- **The watchdog.** A reload keeps the loop turning, so the unit's watchdog never fires during one. Starting font helpers again and drawing glyphs again run after the answer, without blocking, as they do at a session's end today.

### D3: when a changed key takes effect

Each key of vtium-settings's key table has one class. vtium, `vtium check-config`, docs/config.md, the man page and vtium-config read the class from that table, so they never disagree about when a change takes effect.

| Class | What a reload does | Keys |
|---|---|---|
| In place | Applies the change at once to every head and every console, the shown one and the hidden ones. Sessions, screens and scrollback are kept. | The font keys (`font-name`, `font-size`, `font-engine`, `font-line-spacing`, `font-hinting`, `font-ligatures`, `cell`, `min-cell`, `glyph-source` and its kin, `missing`, `display-dpi`, `glyph-cache`); the batch; `palette` and the `palette-*` keys, `underline-color`, `strike-color` and `force-decoration-colors` (D4); `vtlook` (ADR-1304 D5); the pointer keys; the on-screen display, the notices, `focus-mark`, `bell` and the blink keys; the key bindings; the `xkb-*` keys; `mouse` and `natural-scrolling`; the timeouts; `kernel-messages`; the terminal's permissions, such as `allow-font-ops` and the image limits; and a raised scrollback cap (`sb-size`, `sb-memory`, `sb-size-cap`) |
| Next session | Leaves each running session as it is. Each console takes the change when its next session starts, at the reset that starts that session. | `login`, `oneshot`, `term`, `reset-env`, `backspace-delete`, the `login-image*` keys, `text-direction` and `cluster-width` (ADR-1006), the cursor's blink that `blink` sets at a session's start, and a lowered scrollback cap, so that a reload never drops lines from a screen |
| Head rebuilt | Starts the head again in place. vtium places its displays and inputs again by the rules and sets their modes again. Each console moves, with its terminal and its session, to the head of the same name and the console of the same id, as ADR-1401 D13's item 6 maps kept sessions. Screens and scrollback are kept. | The head sections, the rules, the labels, joined displays (ADR-1404), `when-display-lost`, `isolated`, a head's `consoles`, and the display keys `mode`, `use-original-mode`, `hwaccel`, `display-depth`, `display-buffers`, `render-timer`, `scroll-draw`, `smooth-scroll`, `partial-row`, and smooth scrolling's pacing keys `smooth-scroll-catch-up`, `smooth-scroll-min-speed` and `smooth-scroll-max-delay` |
| Restart | Leaves the running value as it is, and the answer says that the key waits for a restart. A restart keeps the sessions and loses the screens (ADR-1401 D13). | `vt`, `switchvt`, `configdir`, `display-wait` and `debug`, which matter only at start; `font-helper` and `helper-sandbox`, because the helper's program is opened at start; and, under a closed policy, any change to an open one (ADR-1401 D7) |

A head rebuilt sets modes on a DRM master that vtium already holds while its VT is shown, so the root process grants nothing new for it. A head rebuilt while its VT is not shown is rebuilt when the VT is shown again.

> Edited 2026-12-02: the maintainer decided that the keys which wait for the next session reach a console's next session after a reload (`considered`, 2026-12-02). They are `backspace-delete`, `TERM`, `text-direction`, `cluster-width` and the cursor's blink. Every console keeps the last settings record the compositor gave it (ADR-1400 D4), and the reset that starts a console's next session applies that record's values. Until then, a terminal kept the values it started with through that reset, so a changed key reached only a console vtium opened later. A running session keeps its values, so a reload never changes the width of text on screen, which is why ADR-1006 holds `text-direction` and `cluster-width` back. The two keys and the cursor's blink move into the next-session row. The key table's classes and the keys' descriptions follow in the card that builds this. The next-session row's keys read "`login`, `oneshot`, `term`, `reset-env`, `backspace-delete`, the `login-image*` keys, and a lowered scrollback cap", and its second cell ended at "when its next session starts." The restart row named `text-direction` and `cluster-width` (ADR-1006). The Neutral consequence on the two keys ended at "as ADR-1006 decides."

> Note 2026-12-03: built. vtium-settings's key table puts `text-direction` and `cluster-width` in the next-session class, which docs/config.md and vtium.conf(5) show, and their descriptions no longer say that a change waits for a restart. `blink` keeps the in-place class, since a reload changes the text's blink at once; its description already says that it sets the cursor each session starts with. The reset that starts a console's next session gives its terminal the next-session values of the last settings record the console took: `backspace-delete`, the table XTGETTCAP answers from for `TERM`, `text-direction`, `cluster-width`, the cursor's blink, and a scrollback cap that fell, which the reset's emptied scrollback can take without dropping a line. Under `session-processes` each session runs in a session process of its own, made from the newest record, and the compositor's own terminal, which measures clusters as the session's does, takes the values at the reset too. A changed `cluster-width` or `text-direction` therefore answers `next-session=` and no longer `restart=`, so D7's example and the observable that name `restart=cluster-width` now read `restart=display-wait`.

> Note 2026-12-01: `mouse` belongs to the head rebuilt class, not to the in-place class where the table above puts it. With `mouse` off, vtium sends every pointer to the input rules' tail, which ignores it, and the input takes pointers only when it first opens a device, so a change of `mouse` means placing the head's inputs again by the rules, which is what a head rebuilt does. Until R6 rebuilds a head in place, a reload names a changed `mouse` as waiting for a restart and keeps its running value, as it does for the other head rebuilt keys. Since every reader takes a key's class from vtium-settings's key table, `mouse` takes the head rebuilt class there too.

> Edited 2026-12-03: smooth scrolling's three pacing keys join the head rebuilt row, where vtium-settings's key table puts them. A reload that changes one starts each head again, and its displays take the new pacing (ADR-1310 D3). The row's keys ended "`render-timer`, `scroll-draw`, `smooth-scroll` and `partial-row`".

> Edited 2026-12-04: a look's `min-cell`, the smallest character cell its font may draw in (ADR-1304 D7), joins the in-place row beside `cell`. ADR-1204 D16 added the key on 2026-12-03, and vtium-settings's key table already gives it the in-place class. A reload that changes it judges each head's chain of text fonts again at once, as a change of `cell` lays the head out again, and ends no session. The row named `cell` and then `glyph-source`.

### D4: the colors a program chose

- **A changed scheme applies at once.** When a reload changes `palette` or a `palette-*` key, every console takes the new colors at once, including a console whose program is running. The configured palette, the one that a color reset and RIS return to, becomes the new scheme too.
- **A program's own colors stay.** A color that a program set with OSC 4 keeps the program's value through a reload, until the program resets it, with OSC 104 or RIS. vtium-term therefore marks each palette entry a program set, and a reload changes only the entries without the mark. The default foreground, background and cursor colors that a program set with OSC 10, 11 and 12 stay in the same way until OSC 110, 111 and 112 or RIS reset them.
- **The color decorations follow.** `underline-color`, `strike-color` and `force-decoration-colors` apply at once to every console, as the scheme does.

### D5: a font that a program switched

- **The switch stays until its session ends.** A head whose font a program switched with OSC 50, Use's kept look included, keeps the switched font through a reload that changes the configured font. When the session ends, vtium returns the head to its configured font, which is now the reloaded one (ADR-1201 D11). So a reload never changes the font under a program that chose one.
- **A reload that configures the shown font ends the switch.** When a reload makes the head's configured font and size the font and size the switch shows, the switch ends: the head's font counts as configured, nothing on screen changes, and the session's end returns nothing. Save's reload after a kept Use is that case (D9). A reload that configures another font leaves the switch running.
- **A head with no switch** takes the reloaded font at once, as the in-place class says (D3).

### D6: a change that would end sessions

- **A reload never ends a session.** A change that would end one, because it removes a head that holds sessions, renames such a head, or lowers `consoles`, `head-consoles-max` or `consoles-max` below the consoles open, applies everything else in the file.
- **The heads that hold sessions keep running.** A head that the file removes or renames keeps its displays, its inputs and its consoles, with the configuration it ran, until its last session ends or vtium restarts. Then its displays and inputs walk the reloaded rules, as a hotplugged device does (ADR-1401 D8). A renamed head's new name takes those devices then.
- **A head that a reload leaves with no display stays alive.** When the reloaded rules take every display away from a head that holds sessions, the head keeps running. Its `when-display-lost` does not act, so no session ends. `when-display-lost` acts only when a display is unplugged.
- **A lowered cap closes no console.** The consoles above a lowered cap keep running, and no new console opens past the new cap. Each console closes as its session ends, until the count is within the cap.
- **The answer says what waits,** with the code `sessions-end` and the head's name (D7), and `vtium status` shows each such head as kept for its sessions.

> Added 2026-12-02: the bullet on a head left with no display follows the maintainer's answer, "keep alive" (`considered`, 2026-12-02). The work that rebuilds a head in place found the case. The head stayed by name with no display, and its `when-display-lost` acted as on an unplug, so under `hangup` its sessions would have ended after the timeout.

> Edited 2026-12-07: `vtium status`, a subcommand of `vtium`, reads the running console's state (ADR-1401 D12). The bullet above and the negative consequence on a head kept for its sessions named `vtium config status`.

> Note 2026-12-16: the key `head-consoles-max` is `display-group-consoles-max` since this date, by ADR-1520's dictionary (ADR-1520 D8). For one release vtium still reads the old key as the new one, and `vtium check-config` reports the line.

### D7: who may ask for a reload, and what vtium answers

- **Who may ask.** vtium takes `reload` from the same processes as `identify`: root, the user vtium runs as, and a user logged in on one of that vtium's consoles, checked with `SO_PEERCRED` as ADR-1401 D12 says. It refuses everyone else with `error not-allowed`. A reload applies only the files root installed, so it grants nobody anything. When vtium runs as root, as its unit runs it, only root can send it SIGHUP.
- **The answer.** vtium answers `ok` when the file applied. When changed keys wait, `ok` is followed on the same line by one item for each, `WHEN=WHAT`. WHEN is `next-session` or `restart` for a key, which WHAT names as vtium.conf names it, as in `ok next-session=login restart=display-wait`. WHEN is `sessions-end` for a head kept for its sessions, and WHAT is then `head:NAME` (D6).
- **The errors.** When the file does not apply, vtium answers `error not-applied` and a reason: `invalid` for a file with an error that drops something, `untrusted` for a file that fails the ownership check or cannot be read, `missing` for a file that is gone, and `closed-policy` for an open file while a closed policy runs. During a trial it answers `error trial-running` (D2).
- **The codes are fixed.** `not-applied`, its four reasons, `next-session`, `restart` and `sessions-end` join ADR-1401 D12's codes, and as with those, a code is never reused for another meaning once a release ships it. vtium-config says each code in words through its catalogs.
- **The log** carries the same lines as the answer, with the reasons in words, for a reload that a signal started.

### D8: where the reload runs

- **Under the privilege split** (ADR-1400 D4), the root process is the unit's main process, so it receives SIGHUP, and it answers the control socket. It reads vtium.conf and the batch once and decides by ADR-1401 D7 whether the file applies. It reads the next-session keys again for its own configuration, and writes or removes the closed marker. It then sends the drawing process a reload order, carrying the same bytes it read, so both processes apply one version of the file. The drawing process applies the in-place keys and rebuilds heads, and answers the root process with the keys that wait. The broker protocol gains that order and that answer, as it has `Order::Blank` and `Order::Wake`. The drawing process ignores SIGHUP and reloads only on the root process's order.
- **In one process,** as in the minspec build or on `vtium-seat@.service`, the same process reads, decides, marks and applies.
- **A vtium run by hand** as an ordinary user has no `/run/vtium` and no control socket. SIGHUP is its only trigger.

> Edited 2026-12-03: the privilege split's second slice is built, so vtium splits under seatd and under logind on the split's seat unit, and runs as one process in seat mode only in a logind session of its own (ADR-1400 D4, "When vtium runs as one process"). The bullet on one process read "with a seat manager or in the minspec build".
>
> Note 2026-12-03, on the session processes: in a build with the feature `session-processes`, which the packaged builds name, each console's terminal runs in a session process of its own, which reads no file. The compositor, the drawing process of the bullet above, applies the reload and sends each console's session process the new settings record, as ADR-1400 D4 decides.

### D9: vtium-config's Save and restore

- **Save reloads.** After `sudo vtium-config apply` writes `/etc/vtium`, `apply`, running as root, sends `reload` to the vtium on each VT that runs one, in place of `systemctl restart`. Save's last screen says, for each VT, what applied now and what waits for the next session or a restart, from the answer's codes.
- **The restart question narrows.** Save asks the restart question only when a changed key waits for a restart, and the question names those keys. It also asks it for a VT whose vtium has no control socket, as it does today.
- **Use's colors give way to the saved scheme.** Use applies a look's colors with OSC 4, 10 and 11, so those colors carry a program's mark (D4). After Save's reload has applied a kept look, vtium-config resets them with OSC 104, 110 and 111, so the console draws the configured scheme, which shows the same colors, and a later reload reaches that console too.
- **Restore reloads too.** `vtium config restore` takes the same step after it writes the files, so rolling back from the history keeps the sessions.

### D10: root's grant of a font trial

Root writes a grant under `/run/vtium/<tty>/` that lets a console try a font the batch does not make active (ADR-1201 D4 and ADR-1205 D4, their notes of 2026-11-30). A kept trial keeps its grant for the session, because the console reads the batch only at a session's end, and the kept look would otherwise draw its fallback glyphs until the next login.

With a reload, Save's reload makes the saved batch active at once. So at a reload whose batch makes the granted font active, the console drops the grant, because the batch now allows the font. A reload whose batch does not make it active, as when Save's reload did not run, leaves the grant as it is, and it ends as it does today. Once ADR-1401 D12's `trial` is built on the reload, a candidate batch staged in `/run/vtium/<tty>/trial/` can carry a trial's fonts. A later record decides whether that candidate then replaces the grant.

### D11: what this record changes elsewhere

Once this record is accepted:

- ADR-1401 D12's table of requests gains the row `reload`, from this record's D1 and D7, and its list of codes gains D7's codes. Its `trial` and `preview` rows apply their candidate through the reload this record decides. Its D7 and D9 bullets that say "once reload is built" gain a dated note that points here.
- ADR-1201 D4's bullet on the other look settings, which wait "until the console can reload vtium.conf while its session runs", gains a dated note that points here. ADR-1201 D11 holds as written, and D5 adds the reload's case.
- The unit becomes `Type=notify-reload` with `ReloadSignal=SIGHUP` (D1), and docs/systemd.md's touchpoint on the VT unit says that SIGHUP reloads vtium and no longer ends it. vtium.8's section on signals says the same.

## Consequences

### Positive

- A saved look, font, size or color scheme applies at once, and every session keeps its screen and scrollback.
- `systemctl reload`, `kill -HUP` and vtium-config all reach the same reload, so scripts, other init systems and the tool behave alike.
- vtium-config learns from the answer what applied and what waits, and says so in words, so Save never claims more than happened.
- An older vtium is never ended by a reload that vtium-config asks for.
- One key table says when each key takes effect, for vtium, the docs and vtium-config.
- ADR-1401 D12's trial gets the live reload it is built on.

### Negative

- A reload is a second way into the configuration while vtium runs, and each key's class must be right. A key in the wrong class either waits needlessly or changes something under a running program.
- Rebuilding a head while it holds sessions is the riskiest part: it moves consoles and sets modes again.
- vtium-term keeps a mark for each palette entry and dynamic color a program set.
- A head kept for its sessions runs an older configuration than the file, which `vtium status` and the answer must make visible.
- `systemctl reload` sends SIGHUP to a vtium from before this record too, which ends it and its sessions, and it reports success for a file that vtium refuses.

### Neutral

- A restart still applies everything, and still keeps the sessions and loses the screens (ADR-1401 D13).
- The rule for which file a reload accepts stays ADR-1401 D7's.
- `cluster-width` and `text-direction` keep their values in a running session, as ADR-1006 decides, and reach each console's next session (D3).

## Alternatives Considered

- **`ExecReload=kill -HUP $MAINPID`.** Not taken: systemd.service(5) advises against it, because `systemctl reload` would return before the reload finished, and would report no failure. A package upgrade leaves the running vtium in place, and that line would end every session of a vtium from before this record.
- **`ExecReload=/usr/bin/vtium reload --vt=%I`,** which D1 first chose. Not taken since 2026-12-02: systemd resets the unit's TTY around every process the unit starts, so the command hung up the VT and ended vtium (D1, its note of 2026-12-01).
- **vtium resets its VT itself,** so that the unit can keep `ExecReload=`. Not taken: the unit's TTY settings are the crash recovery that ADR-1400 and ADR-1500 rely on, and after a crash no code of vtium's runs to do the reset.
- **SIGHUP alone.** Not taken: the sender cannot learn what applied or what waits, and vtium-config would end an older vtium by sending it.
- **The control socket alone.** Not taken: a vtium run by hand, or under an init without the socket's run directory, could not reload, and SIGHUP is the convention scripts expect.
- **Watching the file.** Not taken: a watch applies half-made edits and each file of a Save in turn, where ADR-1401 D7 treats a reload as the owner's deliberate change.
- **Refusing a reload that would end sessions.** Not taken: the maintainer chose to apply the rest and keep those heads (D6), so one removed head does not hold back a change of colors.
- **Hanging up the sessions of a removed head,** as a restart does under ADR-1401 D13's item 6. Not taken: a reload never ends a session.
- **A scheme that waits for each console's next session,** as `set_reset_palette` does today. Not taken: the maintainer chose that a changed scheme applies at once (D4).
