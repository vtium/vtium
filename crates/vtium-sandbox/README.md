# vtium-sandbox

This crate holds the parts of a sandbox that vtium's sandboxed processes share. Today those are the font helper and the image helper. Each helper builds its own seccomp filter, from its own list of system calls, and chooses what its landlock domain refuses. Both need the same answers from the kernel, and both enter a domain the same way, so that code lives here once.

The crate gives three things:

- **The kernel's release and its seccomp filters.** `kernel_release` reads the release from `uname`. A process calls `kernel_lacks_filters` after its filter has failed to install, and the function reads `/proc/self/status` to tell a kernel built without seccomp or without seccomp filters from a refusal. `MissingFilters` names the three reasons on the kernel's side.
- **Landlock's status.** `landlock_version` finds the newest landlock version the kernel offers. `kernel_lacks_landlock` and `no_landlock` say why a kernel offers none: too old, built without landlock, or landlock left off at boot. `MissingLandlock` names those three reasons.
- **The landlock domain.** `enter` builds a domain on the calling thread that handles every filesystem right, or only the rights to write. The domain also refuses TCP, and signals and abstract Unix sockets outside the domain, as far as the kernel's landlock version knows each. It returns `None` when the domain is in force, and otherwise the kernel's answer, which `NotInForce::why` turns into a `MissingLandlock`. `Error` is a step the kernel refused.

Each helper carries these reasons to vtium in its own wire format, beside reasons of its own, such as the setting `helper-sandbox=off`. So each helper maps `MissingFilters` and `MissingLandlock` to its own numbers, and the crate knows nothing of either wire.

The crate depends on no other vtium crate, only on rustix and landlock, at the versions the helpers already build. The image helper links nothing of vtium's beyond vtium-image. The console links the crate with its feature `session-processes`, for the landlock domain each session process enters. The crate forbids unsafe code.

| Path | What it is |
|---|---|
| `src/lib.rs` | The crate's items, re-exported at its root. |
| `src/kernel.rs` | `release`, `kernel_release`, `MissingFilters`, `kernel_lacks_filters` and `running_kernel_lacks_filters`, with their tests. |
| `src/domain.rs` | `LANDLOCK_NEWEST`, `MissingLandlock`, `no_landlock`, `kernel_lacks_landlock`, `landlock_version`, `Handled`, `Error`, `NotInForce` and `enter`, with their tests. |

`cargo test -p vtium-sandbox` runs the crate's tests. The helpers' own tests run their filters and domains in real processes.

References:
- ADR-1200 D15: the reasons a filter or a domain is not in force, and how a process tells them apart.
- ADR-1101 D9: the image helper's filters and its workers' domain.
- ADR-1400 D4: the processes of the privilege split, which take a landlock domain of their own.
