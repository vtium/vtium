# vtium-config-terminal

This crate holds what vtium-config knows of the terminal it runs in. It gives the terminal one of three levels of support, which say what styled output may use there. Bare uses no escape sequence at all. Partial uses bold, dim, underline and the sixteen colors, and the curly underline and its color where the terminal says it has them. Native is a vtium console, which names itself when asked, and uses everything vtium supports, double-size lines and curly underlines included. Color is a switch of its own: `NO_COLOR` turns it off at every level and keeps the other attributes.

`probe::probe` finds the level of the terminal that standard output goes to. It asks the terminal only when the output is a terminal, that terminal is the process's controlling terminal, and the process is in its foreground, so a read or a write cannot stop the process. `TERM` must name a terminal, and the kernel's own console, `TERM=linux`, gets its level from `TERM` without a query, since it answers neither query that matters. Otherwise the level comes from the environment alone: bare when the probe may not run, and partial from `TERM` when it may but the terminal does not answer.

The probe asks XTVERSION and DA1 in one batch. vtium answers XTVERSION with `vtium(VERSION)`, which settles the level as native. Another terminal that answers XTVERSION has just sent a DCS string, so it parses them, and only such a terminal gets a second batch: XTGETTCAP for `Smulx` and `Setulc`, the underline styles and the underline's color, and DA1 again. Every batch ends with DA1, which every terminal of the VT100 line answers, and the whole probe waits at most one second. The terminal is in raw mode while the probe reads, and when the reading ends, the input left unread is dropped and the mode put back. So no reply reaches the shell's prompt, and keys typed during the probe are lost. Keys that wait unread when the probe starts were typed before it, such as the rest of a pasted line, and are the shell's: then the probe asks nothing, takes the level from `TERM` and leaves the keys for the shell.

`raw` holds that batch: the raw-mode guard `Raw`, which also holds SIGTERM, SIGHUP, SIGINT, SIGQUIT and SIGTSTP until the mode is back, and `ask`, which writes queries and DA1 and reads until DA1's reply. `use-frit` and `preview` ask their own batches through it. `reply` reads the terminal's replies: `Reader` reads replies alone and drops keys, for those batches, and the TUI's decoders in vtium-config-widgets call its parts to read each reply among the keys. `env` reads `TERM`, `COLORTERM` and `NO_COLOR` by the rules the banner and the TUI's colors follow. `query` holds the queries' bytes, which the TUI's batch at start sends too.

ADR-1407 D4, D5 and D6 decide the levels, the probe and this crate.

## Rules the crate sets where the record leaves them open

- The probe waits at most one second in all, both batches included. The record's D5 gives each batch the wait, and its summary says the probe waits at most one second; one deadline for the whole probe keeps both. The second batch goes only when the time left is longer than the first batch took, since its replies take about as long, and a reply that came after the wait would reach the shell. A terminal whose first batch uses the whole wait gets no second batch.
- The probe reads the terminal only once it has input, and never past the deadline. A terminal that hung up reads as empty at once, and the probe stops reading it there.
- The second batch goes only to a terminal that answered both XTVERSION, with another name than vtium's, and DA1. A terminal that never answered DA1 in the first batch has used the wait.
- The record says the probe asks the terminal whose device number is standard output's. `/dev/tty` opened has a device number of its own on Linux, so the probe asks instead whether both standard output and the opened `/dev/tty` give the foreground process group. Only a process's controlling terminal gives it, and a process has one, so the two are the same terminal, and the process is in its foreground.
- A terminal has color when DA1's reply carries 22, or when `TERM` and `COLORTERM` say so by the banner's rules. Either is enough, so a terminal that says 22 has color under a monochrome `TERM` too. `NO_COLOR` turns color off whatever the terminal says.
- On a native terminal the underline's color is a color, so `NO_COLOR` turns it off and keeps the curly underline.
- An XTGETTCAP reply may answer the names of one query together, as xterm does, or each on its own, as kitty does. Both read the same. A name the reply spells in anything but hex is left out.

## Files

| Path | What it is |
|---|---|
| `src/probe.rs` | The levels, when the probe may run, and its two batches |
| `src/raw.rs` | The raw-mode guard and a batch of queries ended by DA1 |
| `src/reply.rs` | The reading of the terminal's replies |
| `src/env.rs` | What `TERM`, `COLORTERM` and `NO_COLOR` say |
| `src/query.rs` | The queries' bytes |
| `tests/probe.rs` | The probe on a pty whose other end plays vtium, another terminal or a silent one, and in a session where the pty is the controlling terminal |
