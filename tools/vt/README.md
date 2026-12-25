# tools/vt

These are the tools of the VT review, where the maintainer checks a build of vtium by eye on a real VT. `vt.sh` and `run-vt.sh` run a build on a VT, `accept.sh` walks the acceptance pass, `checks/` holds the guides, and `vt-install.sh` installs a development build on a VT. [The VT review](../../docs/vt-review.md) describes how to run them, and each script's header describes its options.

## The acceptance pass and the test card

`accept.sh` asks one question for each test case of vtium's test repository, [tools/testcases](../testcases/README.md), and then walks the pages in `sections/` (ADR-1517). The card holds each test case that runs in every test configuration, blinking text and kitty pictures among them, and the walk asks each on the card's screen that shows it. A test case that names the font sets it runs in is not on the card: the walk asks it after the card's questions, once in each of those font sets, drawn alone with `specimens case`. A page in `sections/` holds what a test case cannot: the terminal's replies, keys or the pointer, a font set the page switches to part way, a sixel sized to the cell, an image the image helper decodes, or vtium-config's TUI. The walk draws the card's screens and its title cards with the `specimens` binary from [tools/specimens](../specimens/README.md#the-vt-review). `make vt-accept` builds that binary, and `run-vt.sh` copies it into `/run/vtium-vt/` and names the copy in `ACCEPT_SPECIMENS`.

`card.map` lists each page whose checks test cases hold now, with those test cases. `feedback.sh --compare` reads it, so a pass from before that change compares with a pass after it: each page's answer stands beside the answers of its test cases. The pages that became the card's tests have left `sections/`. The 27 pages that became test cases of their own are retired: their files stay in `sections/` until the maintainer has run the review once on the test cases that replace them, and `accept.sh` leaves them out of a full pass, though a pass that names one still walks it.

## Capturing the screen

`shot.sh` saves what the display shows at this moment as a PNG at the display's own size, such as 1920×1080. Tests and reviews use it to keep a picture of what a console really showed.

```sh
make vt-shot OUT=shot.png
```

The capture uses ffmpeg's kmsgrab, which reads the buffer the display scans out through [KMS/DRM](https://en.wikipedia.org/wiki/Direct_Rendering_Manager), the kernel's graphics interface. kmsgrab needs root (the CAP_SYS_ADMIN capability), so the script runs ffmpeg through sudo, which asks for your password in that terminal. Everything else runs as you, and the PNG is yours. The script needs ffmpeg, and VAAPI to read a GPU's buffer correctly. On Intel graphics, VAAPI comes from the intel-media-driver package.

The command captures whatever is on screen now. To capture a VT from a desktop on the same machine, start it with a delay and switch to the VT: `sleep 10; make vt-shot OUT=shot.png`. From another machine, run it over ssh while the VT is on screen.

### Which card

A laptop can have two DRM cards, and only the one that drives the display has a plane in use. The script tries `/dev/dri/card0`, `card1` and on, in number order, and takes the first card whose kmsgrab opens. kmsgrab says "No usable planes found" on the others. `CARD=/dev/dri/card1` names the card instead.

### Detiling

A GPU draws into a tiled buffer, where the pixels are stored in small blocks rather than row by row. Read as if it were row by row, such a buffer comes out scrambled. The script first copies the frame through VAAPI, the GPU's video engine, which detiles it and converts it to NV12. NV12 keeps one color sample for each 2×2 block of pixels, so the color of fine detail such as text edges is blurred, while brightness keeps every pixel. The script prints a warning saying so.

When VAAPI is missing or fails, the script says why and takes the plain download in bgr0. The plain download is right for vtium's CPU path, which draws into linear buffers, and scrambles a GPU's tiled buffer. `PLAIN=1` takes the plain download without trying VAAPI.

### The blank-frame check

A console always shows something, at least its cursor, so a frame of one color is a failed capture. The script runs ffmpeg's signalstats filter on the PNG, which gives the least and greatest value of each YUV plane. When each plane's least value equals its greatest, the frame is one color, and the script deletes it and exits 1. A conversion that fails quietly gives such a frame: VAAPI's bgr0 output on Intel's driver is all black. A scrambled frame has many colors, so only the eye can tell it. The script also checks that ffmpeg wrote a PNG, and prints its size.

The capture shows the mouse pointer, because vtium draws it into the frame that kmsgrab reads.

### In the acceptance pass

`make vt-accept SHOTS=1` saves a PNG of each page's screen beside the pass's record. For a record `PASS.md`, the pictures go in the directory `PASS/`, one `PAGE.png` for each page. `vt.sh` serves the pass with `shot.sh --serve`, as you, and the pass asks for each page's screen once the page, its guidance and the prompt are drawn. The captures use sudo's cached credentials from the run's start, because no one can type a password on the VT. When a capture fails, the prompt says "no shot", and the record's `shots` line names the page and the reason.

### Its tests

`tools/vt/tests/test_shot.py` tests the card choice, the downloads, the blank-frame check and the server with stand-ins for ffmpeg, sudo and `/dev/dri`. `make test-tools` runs them, and no DRM device or root is needed.

## Working a console through a JetKVM

`kvm.py` works a test machine that has a [JetKVM](https://jetkvm.com) on its display and USB. It types, presses keys and saves pictures of what the display really shows, so a check can log in on a VT and use it as a person does.

```sh
tools/vt/kvm.py laptop type me key enter wait 1 file ~/pw key enter wait 2 shot screen.png
```

The steps run in order, and the first that fails ends the run. `tools/vt/kvm.py` with no arguments lists the steps. `file` types what a file holds, which keeps a password off the command line. The JetKVM's web page still shows the text that a token types.

Two files name the JetKVM. `~/.config/laptop/jetkvm.host` holds its address, and `~/.config/laptop/jetkvm.token` holds an API token with the Control role, made in the JetKVM's web page under Settings > Access > Agents and API. Close the token's file with `chmod 600`. The JetKVM takes the token over plain HTTP, so use it on a trusted network.

The pictures come from the display cable, so they are right on the GPU path and the CPU path. The JetKVM sends JPEG, which blurs fine detail a little. Use `shot.sh` when a check needs the exact pixels.
