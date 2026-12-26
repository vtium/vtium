---
contract: adr/v1
kind: decision
verb: change
capability: protocols
amends:
  - 'ADR-1010#D3: playing the file into a grid of the viewer''s own'
  - 'ADR-1010#D5: the font sets'
basis:
  - precedent: ADR-1010
  - precedent: ADR-1204
  - evidence: The name check and six category folders in crates/vtium/src/font/frits.rs at a5bee396b preclude a slash and an ansi folder.
  - standard: SyncTERM, CTerm terminal emulation, ANSI Music, https://syncterm.bbsdev.net/cterm.html
agent:
  name: Codex
  model: GPT-6
considered:
  - operator: aaronsb
    said: "I've gone through the ADRs and accept them"
    via: Maintainer review of the eight outstanding Alpha 18 proposals, 2026-12-21
status: accepted
date: 2026-12-20
deciders:
  - aaronsb
related: []
---

# ADR-1011: The ANSI viewer selects installed font sets by name and keeps file controls inside the viewer

> Edited 2026-12-25: the viewer is `vt art` of vtium-tools now, as ADR-1531 decides. Its font sets and their activation list are in that repository.

## Summary

- **Decided:** The viewer asks for a font set by its name. Its package installs four sets in the existing `classic` category. The file can select among those four names only. Escape sequences in the file never go to the terminal.
- **Trades away:** The four sets appear among other classic fonts in the editor. They share a directory with sets from other packages.
- **One-way?** The file names become part of saved configurations once a package ships them.
- **Probes:** *Confident:* the font query returns the name needed to switch back. *Not confident:* is the existing classic category the right place for the four sets, or should the editor grow an ANSI category?
- **Inversion:** A viewer could send the file directly or turn the entire picture into pixels. A private grid lets the viewer preserve DOS text layout and emit only the text and controls it needs.

## Context

ADR-1010 D5 uses a category and a slash in a font request. The console accepts a single name for a font set. A slash has another meaning for font files. An installed set in a new folder would also be invisible to the current search.

The [SAUCE specification](https://www.acid.org/info/sauce/sauce.htm) describes the font in 22 bytes at the end of the record. The field comes from the artist's file. A terminal request must never include those bytes directly.

## Decision

### D1. The four names

The viewer package installs its sets under `/etc/vtium/fonts/classic/`. Each file has the name in the last column and the extension `.vtfrit`. Each uses its own glyphs for shades and line drawing. The existing `ibm-vga` set remains available with its usual settings.

| File asks for | Cell | Name sent in OSC 50 |
|---|---|---|
| IBM VGA with nine-pixel spacing, an unknown font, or a file without a record | 9×16 | `ansi-ibm-vga-9x16` |
| IBM VGA with eight-pixel or unspecified spacing | 8×16 | `ansi-ibm-vga-8x16` |
| IBM EGA | 8×14 | `ansi-ibm-ega-8x14` |
| IBM VGA50 or IBM EGA43 | 8×8 | `ansi-ibm-ega-8x8` |

The viewer checks a name supplied with `--font` against the same syntax as a font set. Before changing fonts it identifies vtium, asks which font is in use, and checks that the answer can be sent back safely. If any step fails, the viewer keeps the current font. A missing set leaves the console's font in place. On exit it restores the original font before returning to the main screen. Printing never asks about fonts or changes them.

The console already reads a package's list of active fonts (ADR-1205). The viewer supplies `/usr/share/vtium/batch.d/vtium-ansi.conf` for the three files it owns. The list in vtium-fonts activates VGA 9×16. The administrator can override either package's list independently. The package manager installs the lists, sets and font files as root.

### D2. The boundary around the file

An empty-parameter CSI M or CSI N still starts music as ADR-1010 specifies. The viewer also skips the [CTerm music](https://syncterm.bbsdev.net/cterm.html) introduced by CSI followed by a vertical bar. A tune ends at byte 14 or at the end of the picture. A parameterized CSI M consumes only the sequence. This deliberately uses the same rule for all files, even though a live CTerm session can change which introductions it honors.

The viewer discards terminal strings such as OSC through their terminator. It keeps no copy of the contents. An unfinished string ends with the input. Diagnostics quote control characters in file metadata. A program reading the printed picture receives only UTF-8 glyphs, the viewer's own color and blink controls, and line endings.

### D3. Bound repeated erases

A short file can move the cursor to row 10,000 and erase the whole picture many times. The file and row limits alone would let it repaint millions of cells per command. The viewer allows 67,108,864 cells in all for growing the grid and erasing rows. Each new row or row touched by an erase costs its full width. Clearing the grid and returning home discards the rows. Literal writes already have the file size as their bound.

When the next operation would exceed the allowance, the viewer stops, reports the limit and shows the picture so far. A file that deliberately redraws a large picture many times can reach this limit before its last frame.

## Evidence and gaps

- The [MS-DOS encyclopedia](https://www.pcjs.org/documents/books/mspl13/msdos/encyclopedia/section3/) describes the home after clearing. The [DOS console driver](https://github.com/microsoft/MS-DOS/blob/main/v4.0/src/DEV/ANSI/ANSI.ASM#L422-L485) distinguishes a line feed from a carriage return. The viewer preserves the column on a line feed.
- At 16 pixels the installed Px437 IBM VGA 9×16 font repeats column eight in column nine for all 32 characters from byte C0 through DF. The viewer leaves the glyph intact.
- At a5bee396b the console checks names in `crates/vtium/src/font/frits.rs`. The Makefile lists the same six categories. The viewer, its font sets, and a package that installs them are missing. The console already understands the necessary requests.
- In a Debian 13 guest, copying a font without activating it left an empty pixel every ninth column in a horizontal line. The glyphs matched the 8×16 Terminus fallback. Installing the activation list joined the line. When the guest unpacked the files under the builder’s user ID, the console ignored them. With root ownership, all four faces appeared in `vtium config active`. Arch and Debian produced identical pixels for the same four sets, including both ends of a 144-column picture.

## Consequences

A package can install its own font sets without changing the console's search path. A test can present the same picture in a terminal with no font operations and check that it receives no font requests.

## Alternatives Considered

Adding an ANSI category requires coordinated changes to lookup, the editor, and staging. It still requires sending a single name. Extending lookup to accept relative paths would change the meaning of existing font requests.
