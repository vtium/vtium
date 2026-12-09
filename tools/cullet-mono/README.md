# Cullet Mono

Cullet Mono is vtium's outline version of the Terminus font, with Nerd Fonts' icons and segmented digits of vtium's own added. It draws vtium's outline font set, `cullet-mono`, which suits a HiDPI display and can be chosen in place of the default bitmap set, `terminus`. Every build installs both sets, with GNU Unifont. This tool builds it from two pinned sources: Terminus (TTF) 4.49.3 by Tilman Blumenbach, and Nerd Fonts' font patcher 3.4.0. The patcher adds every icon set it offers apart from Font Logos, whose icons carry no license. Terminus (TTF)'s license reserves the names "Terminus Font" and "Terminus (TTF)", so the result has a name of its own. vtium treats the bare word "Terminus" as reserved too: the faces use it only where they state where Cullet Mono comes from. A cullet is the broken glass that a glassmaker melts down again with new glass.

## Building it

Run the build from the repository root:

```sh
make cullet-mono
```

The build runs [FontForge](https://fontforge.org/), the font editor that runs the patcher, in a pinned container image when docker or podman works on the machine, and on the machine itself otherwise. See [Where FontForge runs](#where-fontforge-runs) for details. The build needs:

- curl, and the network the first time. The build fetches the sources into `$XDG_CACHE_HOME/vtium/cullet-mono` and uses that copy from then on.
- Either docker or podman, which builds the image once and runs FontForge in it,
- or, on the host, FontForge 20251009, which made the pins below, and Python 3, which unpacks the two source archives.

The build takes about 25 seconds, once the image is there. It writes into `target/cullet-mono/`, or `$CARGO_TARGET_DIR/cullet-mono/` when that is set:

| File | What it holds |
|---|---|
| `CulletMono-Regular.ttf`, `CulletMono-Bold.ttf` | the two faces |
| `notices/` | `NOTICES.txt` and the license texts it names, copied from `notices/` here |
| `build.tsv` | the FontForge and patcher versions, where FontForge ran (`host`, or the runtime and the image's tag), the date written into each face, and each face's size, character count and SHA-256 |
| `logs/` | the patcher's output for each face |
| `.cullet-mono-build` | a marker that says the build writes this folder |

Each build first deletes what an earlier build wrote there. It refuses a folder that holds other files but no marker and no `build.tsv`, so that it never deletes files it did not write.

When a check fails, the build leaves the faces and `build.tsv` in the folder's `work/` subfolder, and it copies no notices. So a failed build never leaves faces that look finished.

`make cullet-mono` is not a gate, because it needs FontForge or a container runtime, and the network.

## Where FontForge runs

FontForge writes other bytes when its own build, its Python or its C library differs. So the faces match `pins.tsv` only when they come from the FontForge that made the pins, Arch Linux's FontForge 20251009-5. A machine's own FontForge moves with its distribution. On 2026-12-01 Arch's woff2 1.0.3 dropped `libwoff2enc.so.1.0.2`, which FontForge 20251009-5 links, so FontForge cannot start on an updated Arch machine. A pinned image keeps the build the same on every machine.

`make cullet-mono` chooses where FontForge runs:

- When `docker` or `podman` is on `PATH` and `docker info` or `podman info` succeeds, FontForge runs in the image. The build tries docker first.
- Otherwise FontForge runs on the host, as before. A package build, such as makepkg or CI's Arch container, has no container runtime, so it takes this path.
- `make cullet-mono CULLET_MONO_RUN=host` or `CULLET_MONO_RUN=container` forces one. `container` fails when no runtime answers.

The tool takes the same choice as `--run auto|host|container`.

**The image.** [`Containerfile`](Containerfile) starts from Arch Linux's image, pinned by digest, and installs FontForge and Python from the [Arch Linux Archive](https://archive.archlinux.org/) as it was on 2026-11-20. That day's repositories hold FontForge 20251009-5, woff2 1.0.2-7, Python 3.14.10 and glibc 2.44, so the image holds the same packages whenever it is built. The build builds the image the first time and tags it `localhost/vtium-cullet-mono:arch-2026.11.20-fontforge-20251009-5`, which names its pins, and reuses it from then on. The first build downloads about 250 MB of packages from the archive, which is slow: on 2026-12-02 it took about 15 minutes. The image takes 1.3 GB. `src/recipe.rs` names the same digest and date, and the tool's tests check that `Containerfile` does too. A change to the image's pins changes the tag, so the next build builds the new image.

**How FontForge runs there.** Each run of FontForge or Python is a container of its own, removed when it ends. It runs as the invoking user's uid and gid, so every file it writes belongs to that user. Under podman, which runs containers without root, `--userns=keep-id` keeps those ids on the files. It runs with no network, no capabilities, no new privileges, and a read-only root with an empty `/tmp`. It mounts two folders at their own paths. The output folder, which holds the work folder, is mounted read and write. The source cache is mounted read-only, because the host fetches the sources and the container only unpacks them. The container gets the build's variables, listed below, apart from `PATH`, which stays the image's own. Nothing else of the machine reaches the container: no home folder, and no socket of the runtime.

**Nerd Fonts' image.** Nerd Fonts publishes the patcher in an image, [`nerdfonts/patcher`](https://hub.docker.com/r/nerdfonts/patcher), whose 4.27.3 release (digest `sha256:5afde49c2b29eb5628bcae0b5e814acc32d39335631228d6532455f9dbe02d3a`) holds FontForge 20251009 built from commit 3a960a4 with Python 3.14.7. Its faces hold the same tables as the pinned faces, byte for byte, but lay out four of them in another order, so their SHA-256s differ. The image is built on Alpine Linux, whose C library is musl. FontForge sorts the tables it writes with `qsort`, and gives the `BDF `, `EBDT`, `EBLC` and `PfEd` tables the same rank. Here glibc's `qsort` keeps those four in the order it gets them, which is their tags' order, and musl's `qsort` does not. So the build uses an Arch image, whose FontForge is the one that made the pins.

**On GitHub.** GitHub's hosted Ubuntu runners have docker, which the runner's user may use without root, and no podman. A workflow step that runs `make cullet-mono` there takes the container path, and needs only Rust and curl on the runner:

```yaml
- run: make cullet-mono
```

The image build reaches the archive each time a runner has no copy of the image. A workflow can keep `target/cullet-mono` in its cache, keyed by `pins.tsv`, `Containerfile` and `src/`, as `schedule.yml` does for its faces.

## After the patcher

The patcher renames the font in the `name` table, but FontForge copies each bitmap strike's properties from Terminus (TTF) unchanged. Those properties live in FontForge's `BDF ` table, and FreeType hands them to programs. So the build finishes each face in three steps:

- It renames the family of the bitmap strikes to "Cullet Mono", in the FAMILY_NAME property and in each strike's XLFD name, such as `-xos4-Cullet Mono-Medium-R-Normal--12-120-72-72-C-60-ISO10646-1`. The table's other properties, such as each strike's ascent and default character, stay as they are.
- It writes a description into the `name` table that credits the fonts Cullet Mono is derived from, and their authors.

The description reads:

> Cullet Mono is derived from Terminus Font by Dimitar Toshkov Zhekov and Terminus (TTF) by Tilman Blumenbach, under the SIL Open Font License, Version 1.1. It adds icons from Nerd Fonts.

- It adds the ten segmented digits, U+1FBF0 to U+1FBF9, after the face's last glyph. `src/digits.rs` draws them and `src/glyphs.rs` writes them in, as the next section explains.

Every other table keeps the bytes the patcher wrote.

## The segmented digits

Unicode's SEGMENTED DIGIT ZERO to NINE, U+1FBF0 to U+1FBF9, are the digits of a seven-segment display. vtium draws them itself, from their names: no outline comes from a chart or from another font. Each digit lights the segments of the common seven-segment form of that digit, with the top bar on the 6, the bottom bar on the 9, and the 7 as the top bar and the right side alone.

Terminus (TTF) draws its outlines from Terminus's 32-pixel bitmaps: each pixel is a square of 31.25 units, and each edge lies on that grid, rounded to whole units with a half to the even unit. The digits are drawn on the same grid, in the box of the face's own figures, the box of U+0038. They are 20 pixels high on the figures' baseline, their bars 2 pixels high, and their stems 2 pixels wide in the regular face and 3 in the bold, as the figures' are. The middle bar lies one pixel above the middle of the box, where Terminus's 16-pixel figures draw theirs. Each segment has its inner corners cut where it meets another segment, so that no two segments touch, even at a corner. Every cut takes one pixel of a 2×2 square, so at 16 pixels, where a pixel draws when the glyph covers at least half of it, each segment still draws whole, as in Terminus's 16-pixel figures.

The digits have no bitmap in the face's strikes, as the patcher's icons have none, so they draw from their outlines at every size. vtium draws Cullet Mono from its outlines at every size anyway.

The build writes the digits into the face's tables itself, rather than through FontForge: FontForge would read and write the patched face again, and a second pass rounds the boxes of hundreds of the patcher's glyphs anew. So the face's own glyphs keep every byte the patcher wrote, and only the tables that list glyphs change: `glyf`, `loca`, `hmtx`, `maxp`, `cmap`, `post` and the checksum in `head`.

## What the build checks

The build stops on a source whose size or SHA-256 differs from its pin, and removes that file from the cache. It then checks each face it writes, and fails if any check fails:

- The family name is "Cullet Mono", and the style and full name are the face's own.
- The copyright notice is Terminus (TTF)'s, and the description is the one above.
- The word "Terminus", in any letter case, appears only in the copyright notice, the description and the license strings of the `name` table. Any other name, or any other table, that holds the word fails the build.
- Each face maps 11,648 characters, and none of them lies in U+F300 to U+F385, the Font Logos icons.
- Each face maps the ten segmented digits. Each is as wide as the face's eight, U+0038, and lies inside the eight's box, and the segmented eight has exactly the eight's box, so the digits sit on the figures' baseline with their height.
- The patcher reports adding exactly the glyph sets that `NOTICES.txt` lists.
- Each license file in `notices/` that comes from a source archive still matches the archive's copy.
- Each face has the size and SHA-256 that `pins.tsv` pins.

## Checking a build

A build matches when both faces have the SHA-256 that `pins.tsv` pins. To check the faces that `make cullet-mono` built, without building them again, run:

```sh
make cullet-mono-check
```

This runs every check of the faces above on the two faces in that folder. `sha256sum target/cullet-mono/*.ttf` shows the same SHA-256 values.

## How the build stays reproducible

Two builds from the same sources with the same FontForge give the same bytes. Four things would otherwise change between builds:

- FontForge writes the time of the build into the `head` table's modification date, and the table's checksum changes with it. The build sets `SOURCE_DATE_EPOCH` to 1745518876 (24 April 2025, 18:21:16 UTC), the date of the Nerd Fonts commit the patcher comes from.
- The patcher adds the output of `git describe` to its version when it runs inside a git checkout, which the output folder usually is. The build points `GIT_DIR` at a path that does not exist, so git finds no checkout.
- The patcher is a Python program. The build sets `PYTHONHASHSEED=0`, so that the order of any set of strings it walks is the same in every run.
- FontForge runs your own Python scripts and plugins, and reads your preferences. The build starts FontForge with `-skippyfile` and `-skippyplug`, in an environment that holds only `PATH`, the C locale and the variables above. Its home folder lies inside the work folder, so nothing in your own setup reaches the build.

Another version of FontForge may give other bytes, and so may the same version built against another C library. The build then fails on the SHA-256 check, and the message names the FontForge version that `pins.tsv` was made with. To move to a new FontForge or a new source, change `pins.tsv` in a commit of its own that lists each value that moved. Move the image's pins in `Containerfile` and `src/recipe.rs` in the same commit.

## pins.tsv

`pins.tsv` holds one row for each source and each face, with five tab-separated columns:

| Column | What it holds |
|---|---|
| `kind` | `source` for a file the build fetches, `face` for a file it writes |
| `file` | the file's name, in the cache or in the output folder |
| `bytes` | the file's size, which the build checks |
| `sha256` | the SHA-256 of the file's bytes |
| `from` | a source's URL, or the FontForge version that built a face |

## The notices

`notices/NOTICES.txt` lists each part of Cullet Mono with its copyright, its license, and the attribution that license asks for. It covers Terminus (TTF) with its two Reserved Font Names, the patcher under the MIT License, and each icon set. The icon sets' licenses come from Nerd Fonts' `license-audit.md` at v3.4.0, and the patcher's own notes give each set's version and changes. The other files in `notices/` hold the full license texts. The ones that come from a source archive are verbatim copies, and the build checks them against the archive.

## Files

| Path | What it is |
|---|---|
| `pins.tsv` | the pinned sources and the expected faces |
| `Containerfile` | the pinned image that runs FontForge and Python |
| `notices/` | the notices and license texts that go beside the faces |
| `src/recipe.rs` | the patcher's options, the faces' names, and what the checks expect |
| `src/build.rs` | fetching, unpacking, patching and recording the build |
| `src/container.rs` | choosing the host or the image, building the image, and the command that runs a program in it |
| `src/finish.rs` | the description, the bitmap strikes' family and the segmented digits, written after the patcher |
| `src/digits.rs` | the segmented digits' design: the segments each digit lights, and their outlines on the grid of the face's figures |
| `src/glyphs.rs` | adds glyphs after a face's last glyph, in the tables that list glyphs |
| `src/check.rs` | the checks on each face |
| `src/sfnt.rs` | reads the font file's table directory, its `name` table, the glyph its `cmap` table maps each character to, and each glyph's width and box, and writes the file again with tables replaced |

The tool is its own Cargo workspace with no dependencies, so the main workspace and CI do not build it. It hashes with vtium-font's SHA-256 code, which it includes by path.
