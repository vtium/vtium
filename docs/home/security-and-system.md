# Permissions and security

vtium starts as root to take control of the virtual terminal (VT), access displays and input devices, and start `/bin/login`. You log in with your regular account. Your shell and applications run with that account's permissions.

vtium reads `/etc/vtium/vtium.conf` only if root owns the file and nobody else can write to it. Otherwise it uses the built-in configuration and displays a warning.

## Which process reads terminal output?

On supported systems, the Arch packages separate three jobs.

- A root process manages devices, starts logins and helpers, and handles power keys.
- Each console has a sandboxed process running as `vtium-session`. It interprets program output and maintains that console's screen.
- The renderer runs as `vtium`. It checks the screens it receives and renders them on the displays attached to the VT.

The renderer and session processes run without root capabilities. The renderer receives devices from the root process or a seat manager. When the renderer exits, the root process restores text mode.

Session isolation requires Linux 6.12 or later and Landlock. Without it, the shared renderer handles program output for all consoles on the VT. The minspec build and builds without `split` run the terminal in one root process. This also happens if the `vtium` account is missing or you use `vtium-seat@.service`. See [Process isolation and its limits](../concepts/security.md).

## Helpers in a sandbox

The terminal delegates font and image decoding to separate processes.

- **Fonts.** `vtium-font-helper` refuses to run as root. The system service starts it as `nobody`. Without that account, vtium logs the problem and uses its built-in fonts. When you run vtium as a regular user, the helper runs as you.
- **Images.** `vtium-image` runs as the user logged in on that console. Before login, it reads no files.

Helpers disable privilege gains, restrict system calls with seccomp, and limit file access with Landlock. On kernels without Landlock, an additional seccomp filter provides the fallback. On armv7, the image helper relies on Landlock alone. vtium checks the glyphs and images it receives before displaying them.

## The reply rule

Some sequences ask the terminal a question, such as where the cursor is. vtium builds each answer from its own state, fixed text, and numbers, and never copies the program's output into it. A sequence hidden in a file you `cat` can therefore change what your screen shows, but it can never make vtium type a command into your shell.

The clipboard works one way too. A program can copy text into it with OSC 52, but a request to read the clipboard gets no reply. Text you copied leaves the clipboard only when you paste it yourself.

[Security](../concepts/security.md) explains the whole design and where its protection ends. The READMEs of the [font helper](https://github.com/vtium/vtium-config/blob/main/crates/vtium-config/README.md#the-helper) and the [image helper](https://github.com/vtium/vtium/blob/main/crates/vtium-image-helper/README.md) describe each sandbox step by step.

## With systemd and logind, and without them

On systemd, `vtium@.service` replaces getty on each free VT from 1 to 6. In seat mode, vtium opens a logind session and accesses devices through libseat. The PAM module `pam_systemd` registers each login with logind.

A normal restart preserves your sessions. Systemd holds the terminal file descriptors across the restart. Without systemd, a separate process, `vtium hold`, keeps them open for root.

After a failure, systemd normally starts getty so you can log in again. It skips this step if starting getty would stop another program, such as a display manager. The closed input policy also disables this fallback to prevent an unassigned keyboard from reaching a login prompt.

Rescue and emergency modes bypass vtium. You can also add `vtium.enable=0` to the kernel command line for a single boot.

Other init systems can start vtium from inittab, an init script, or a supervisor in place of getty. See [systemd, logind and PID 1](../systemd.md).
