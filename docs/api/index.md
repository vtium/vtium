# The crates' interfaces

vtium's engine is split into crates, and each crate has an interface of its own. vtium-parse reads the bytes a program writes, vtium-term keeps the screen, and vtium-render draws it. vtium-font and vtium-image serve them, and the other crates build the console around them.

Each crate's reference is generated from its doc comments by [rustdoc](https://doc.rust-lang.org/rustdoc/), the tool that turns a Rust crate's doc comments into HTML pages. The reference has a page for each public item, and rustdoc's own search finds items across every crate. The site's search does not reach these pages.

[Embed the terminal engine in Rust](getting-started.md) shows how libvtium handles input, screen updates, and replies. [Conventions](conventions.md) gives the rules every crate's interface follows, and says what is stable. Until vtium decides which interfaces it keeps, any interface may change in any release.

## The crates

| Crate | What it does | Main types |
|---|---|---|
| [vtium-parse](https://vtium.github.io/vtium/api/vtium_parse/) | Reads the bytes a program writes and turns them into terminal actions, which it hands to a consumer. | `Parser`, `Consumer`, `Params` |
| [vtium-term](https://vtium.github.io/vtium/api/vtium_term/) | Keeps the terminal's state: the screen, its lines and cells, the scrollback, the modes and the replies. It produces the frames a renderer reads. | `Terminal`, `Screen`, `Line`, `Cell`, `Frame` |
| [vtium-render](https://vtium.github.io/vtium/api/vtium_render/) | Turns frames into pixels on the CPU, or on the GPU behind the `gpu` feature. | `Renderer`, `Target`, `Canvas` |
| [vtium-font](https://vtium.github.io/vtium/api/vtium_font/) | Reads glyph sources: bitmap fonts, and the fonts built into the console. | `Font`, `Face`, `Glyph`, `Psf`, `Unifont` |
| [vtium-image](https://vtium.github.io/vtium/api/vtium_image/) | Reads the image protocols, sixel, kitty graphics and iTerm2's inline images, and keeps the image store. | `Sixel`, `Kitty`, `Iterm2`, `Store` |
| [vtium-image-helper](https://vtium.github.io/vtium/api/vtium_image_helper/) | The image helper `vtium-image`: a sandboxed program that reads the files a program names and decodes its images for the console. | the modules `serve`, `sandbox` and `decode` |
| [vtium-platform](https://vtium.github.io/vtium/api/vtium_platform/) | The console's platform: displays, VTs, seats, input, the pty and the event loop. | the modules `display`, `vt`, `input`, `pty` and `event_loop` |
| [vtium-settings](https://vtium.github.io/vtium/api/vtium_settings/) | vtium's configuration: the key table, vtium.conf and its sections, their readers and writers, and the rules that place each device in a head. | `Config`, `Identity`, `Placement`, `Error` |
| [vtium-gpu](https://vtium.github.io/vtium/api/vtium_gpu/) | Joins vtium-render's GPU path to vtium-platform's GL context: the adapter of the `Gl` trait, and a vtlook's spatial filters as the pipeline's chain. The console and vtium-config both draw through it. | `PlatformGl`, `chain` |
| [vtium-devices](https://vtium.github.io/vtium/api/vtium_devices/) | Lists the displays and inputs of a seat, as vtium's head rules see them. | `Card`, `devices` |
| [vtium-broker-protocol](https://vtium.github.io/vtium/api/vtium_broker_protocol/) | The messages between the broker, which keeps root, and the drawer, which runs the rest of the console without it, and the socket that carries them. | `Request`, `Order`, `Link` |
| [vtium-session-protocol](https://vtium.github.io/vtium/api/vtium_session_protocol/) | The messages between the compositor, which draws every console, and a session process, which keeps one console's terminal, with the socket and the memory files that carry each console's screen, its pictures and its text. | `FromSession`, `ToSession`, `Row`, `ScreenFile`, `Link` |
| [vtium-font-helper](https://vtium.github.io/vtium/api/vtium_font_helper/) | The font helper, which generates the console's glyphs at run time in a sandbox, and the readers of the font files it draws from. | the modules `frit`, `glyphs`, `serve` and `sources` |
| [vtium-sandbox](https://vtium.github.io/vtium/api/vtium_sandbox/) | The kernel probes and the landlock domain builder that the font helper and the image helper share: why the kernel gives a process no seccomp filters or no landlock, and how a process enters a landlock domain. | `enter`, `kernel_lacks_filters`, `MissingFilters`, `MissingLandlock` |
| [vtium-widgets](https://vtium.github.io/vtium/api/vtium_widgets/) | Draws menus and lists, searches the fields a caller supplies and decodes terminal input. | `backend::Vt`, `keys::Decoder`, `list_box::ListBox`, `search::Searchable` and the `menu` module |
| [vtium-script-samples](https://vtium.github.io/vtium/api/vtium_script_samples/) | A few short sentences for each script that the Fonts tab of vtium-config shows a sample card for, with their sources and their licences: 228 from Tatoeba under CC BY 2.0 FR for 23 scripts, and one written for vtium for Braille, whose card fills its other rows with patterns drawn in braille cells. | `Sample`, `Sentence`, `Source`, `After`, `of`, `SAMPLES`, `patterns` |
| [vtium-config-terminal](https://vtium.github.io/vtium/api/vtium_config_terminal/) | What vtium-config knows of the terminal it runs in: its level of support, bare, partial or native, the probe that asks the terminal, the batch of queries in raw mode, and the reading of the terminal's replies. | `Level`, `Support`, `probe`, `Raw`, `ask`, `Reply` |
| [vtium-ansi](https://vtium.github.io/vtium/api/vtium_ansi/) | Reads a BBS picture in code page 437, plays its commands into a grid and writes rows of colored text. | `Picture`, `Sauce` |
| [vtium-clipboard](https://vtium.github.io/vtium/api/vtium_clipboard/) | The program `vtium-clipboard`, also installed as `vticlip`, which copies text from a script or a pipe to the console's clipboard through OSC 52. | `sequence`, `answers`, `run`, `Exit` |
| [vtium](https://vtium.github.io/vtium/api/vtium/) | The console program's logic: its configuration and command line, heads and consoles, the session's command and environment, and the on-screen display. | the modules `app`, `head` and `console` |

The tools crates under `tools/` are vtium's own test harnesses, so the site does not publish their interfaces. The source of every crate is in [the crates folder on GitHub](https://github.com/vtium/vtium/tree/main/crates), with a README for each crate.
