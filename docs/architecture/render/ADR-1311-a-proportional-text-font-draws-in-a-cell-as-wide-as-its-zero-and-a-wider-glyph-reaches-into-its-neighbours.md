---
contract: adr/v1
kind: decision
verb: constrain
capability: renderer
basis:
  - operator: aaronsb
    level: directed
    said: "say it on the font, yet still allow the operator to use it. if they want a crazy looking proportial font jammed into monospace, might as well let them. this isn't much different in my opinion than an alif join, in a way"
    via: the maintainer in conversation on 2026-11-29, while trying the eighth test install on padnoir, as the steering session's decision 169 quotes it
  - operator: aaronsb
    level: directed
    said: "A proportional face may fill the text role. The console draws it in the grid as it draws any face."
    via: the steering session's record of the maintainer's decision of 2026-11-29 (decision 169), relayed in the brief for this record
    paraphrase: true
  - evidence: "Read on integration at 7471d88b2, 2026-12-02. The glyph helper sizes an outline font's cell by the W rule: the cell is as wide as the wider of W's advance and W's ink (`crates/vtium-font-helper/src/outline/raster.rs`, `w_width` and `cell_width`). It places a glyph by its advance: the pen moves right by half of what the cell's width exceeds the advance, rounded down, and left where the advance is wider (`crates/vtium-font-helper/src/outline/raster/place.rs`, `place_drawn`). A glyph is drawn smaller to fit only when the request's `fit` is set, which the helper sets for every outline source but the first of its style (`crates/vtium-font-helper/src/outline.rs`, `OutlineRequest::fit`). Ink past the cells goes to the glyph's ink box, cut one cell past them (`crates/vtium-font/src/reach.rs`, `REACH_CELLS`). A BDF font's cell is the advance most of its glyphs take, and the reader leaves out every glyph of another advance that is not twice it (`crates/vtium-font-helper/src/bdf.rs`, `place`)."
  - evidence: "Measured 2026-12-02 with fontTools 4.68.0 on four proportional faces installed on this machine: Nimbus Roman Regular and Nimbus Sans Regular (gsfonts), DejaVu Sans and Noto Sans Regular. The W rule's cell is 0.944, 0.944, 0.989 and 0.930 em wide. Over the 189 printable characters of ASCII and Latin-1 each face maps, the median advance is 0.53, 0.59, 0.64 and 0.62 of the cell, and 66, 49, 40 and 47 characters advance half the cell or less. Wider than the cell: none in Nimbus Roman, @ and Æ in Nimbus Sans, @, © and ® in DejaVu Sans, and m in Noto Sans, at 1.005 cells. In U+2000 to U+20FF, the em dash, the ellipsis and the per mille sign are wider in all three faces measured there, up to 1.09 cells in Nimbus Roman, 1.16 in Nimbus Sans and 1.76 in DejaVu Sans (U+2031). At a 16-pixel row, Nimbus Roman's cell is about 15 pixels wide and DejaVu Sans's about 13. A cell as wide as the digit zero is 0.53, 0.59, 0.64 and 0.62 of the W rule's cell, and 34, 33, 29 and 32 of the 94 printable ASCII characters advance wider than it, W and M up to 1.89 such cells."
  - evidence: "The goldens of tier 3's frit variants record DejaVu Sans Mono's own cell as 9x16 (`tools/tier3/goldens/README.md`), and ADR-1204 D2 records Cullet Mono's cell as 7x16 at 16 pixels."
  - evidence: "Drawn 2026-12-02 by vtium's CPU renderer at 1:1, with no change to vtium's code, from integration at c93d19098: Nimbus Roman Regular and Bold on an 80x22 screen, in the W rule's cells of 20x20 and 32x32 and in cells as wide as the zero, 10x20 and 16x32, each stated with `cell=`. The zero advances 500 of 1000 units in both faces. In the zero's cell, 34 of the 94 printable ASCII glyphs are wider than the cell in the regular face and 44 in bold. The widest glyph in either face, the bold Cyrillic Yu at 1126 units, reaches 0.63 of a cell past each side. After each of 59 edits that erase, swap and retype wide glyphs, a redraw through the same renderer matched a whole draw by a fresh renderer, at both sizes. With `reach_to` (`crates/vtium-render/src/renderer/changes.rs`) planted to stamp no neighbour, every frame differed, by 39 pixels at 32. The mean advance of printable ASCII is 512.9 units in the regular face and 538 in bold."
  - precedent: ADR-1205
  - precedent: ADR-1302
  - precedent: ADR-1306
  - precedent: ADR-1307
  - precedent: ADR-1200
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaronsb
    said: "ok, provisionally. I'd like to see an example"
    via: the maintainer's answers to the overnight list, in conversation, 2026-12-02
    covers: [placement, bitmap]
  - operator: aaronsb
    said: "we already have adjacent cell damage tracking for characters that descend or join with neighbors, can't we just use that? … I think overhang looks....great … I think actually it's an excellent compromise - glyph overlap, actually usable, and offers synthetic monospacing!"
    via: the maintainer in conversation, 2026-12-02, first raising the overhang idea, then after seeing the W rule's cell and the zero's cell drawn at 1:1 by vtium's CPU renderer (decision 220)
    covers: [placement]
status: accepted
date: 2026-12-02
deciders:
  - aaronsb
related:
  - ADR-1200
  - ADR-1205
  - ADR-1302
  - ADR-1306
  - ADR-1307
---

# ADR-1311: A proportional text font draws in a cell as wide as its zero, and a wider glyph reaches into its neighbours

## Summary

- **Decided:** A proportional outline font in a font set's text role draws in a cell as wide as its digit zero. Each glyph keeps its own size and shape, centred on its advance in the cell. A glyph wider than the cell draws past it into its neighbours through the overhang path (ADR-1302), and the damage tracking redraws them. Nothing is squeezed or drawn smaller. A proportional bitmap font keeps every glyph: a narrower one is centred in the cell, and a wider one is squeezed as any wider bitmap glyph is.
- **Trades away:** an even look. About a third of printable ASCII is wider than the zero, so W, M and most capitals lean over their neighbours, and bold capitals run into each other. The W rule's cell avoided the overlap, but gave only 60 to 70 percent of the columns of DejaVu Sans Mono.
- **One-way?** No. The rule lives in the glyph helper, and no stored format or terminal width depends on it.
- **Probes:** *Not confident (placement):* a proportional text font can draw three ways. Today it draws in a cell as wide as its W, each glyph at its own size and centred. A narrower cell, such as the width of its digit zero, gives more columns, and wide letters such as W and M then overlap their neighbours. That narrower cell can also squeeze each wider letter to fit, the way vtium squeezes Indic clusters, so nothing overlaps but W and M look condensed. Should vtium keep today's drawing? The lean is yes. (Answered provisionally 2026-12-02 with the lean, then answered 2026-12-02 with the zero's cell after both were drawn; see `considered`.) *Not confident (bitmap):* a proportional bitmap font, such as a BDF file marked proportional, loses today every letter whose width differs from the commonest one. The next font draws those letters. Should vtium draw those letters itself, centred, and squeeze the wider ones? The lean is yes. (Answered provisionally 2026-12-02; see `considered`.)
- **Inversion:** The choice sits between drawing the font as it is, spaced out, and remaking it into a monospace font, condensed. The zero's cell sits between them. Each letter keeps its designed size and shape, and the cell takes the font's usual character width, so words keep about their designed spacing. The maintainer called it synthetic monospacing.

> Note 2026-12-02: the maintainer took both leans provisionally: "ok, provisionally. I'd like to see an example" (`considered`, 2026-12-02). So the record stays Proposed. Before it is accepted, a picture of a proportional font drawn on the console goes to the maintainer. The picture needs a proportional font pinned for tier 2 or tier 3 (ADR-1503 D9), because no such font is pinned yet.

> Edited 2026-12-02, later: the maintainer saw both drawings at 1:1 and chose the zero's cell with overhang (`considered`, 2026-12-02). The pictures came from vtium's CPU renderer, drawn by an example program outside tier 2, so no font was pinned for them. A golden still needs a pinned proportional font (ADR-1503 D9). The record is accepted. Before this edit, the title read "A proportional text font draws in the cell its W gives, each glyph at its own size and centred on its advance". The Summary's "Decided" read "A proportional outline font in a font set's text role draws by the rules that draw any first source. Its cell is as wide as its W. Each glyph keeps its own size and shape, centred on its advance in the cell. The few glyphs wider than W reach into their neighbours, at most one cell. Nothing is squeezed or drawn smaller." Its "Trades away" read "columns and an even look. W is nearly an em wide, so a proportional font gives 60 to 70 percent of the columns that DejaVu Sans Mono gives at the same height. Narrow letters such as i and l stand alone in wide cells, so words look spaced out." Its "Inversion" ended "The lean draws it as it is, because the maintainer chose to let a person use such a font as it looks." D1 was titled "a proportional outline font draws as any first source draws". Its cell bullet read "**The cell** is the W rule's cell, as ADR-1200 D17 gives it for every outline font. A set's `cell=` line or a configured `font-size` sets the cell as it does for any set." D1 ended "The console and the glyph helper need no new rule for this. The helper sees a proportional face as it sees any outline face." The Consequences and the Alternatives changed with D1. The first alternative was the zero's cell, rejected "because the overlap breaks words that today read cleanly".

## Context

The maintainer decided on 2026-11-29 that a proportional face may fill a font set's text role (ADR-1205 D6, its note of that date). vtium-config says on the font and on the form for a font set that the console draws each character in its grid cell, so text in this font looks uneven. The console then draws it "in the grid as it draws any face". This record says what that drawing is, and whether the console fits a proportional font to the cell in any other way.

A terminal gives each character one cell, or two for a wide character (ADR-1200 D21). A monospace font advances every character by the same width, so its glyphs fill the cells evenly. A proportional font advances each character by a width of its own, so its glyphs vary from about a fifth of its W to more than W.

The glyph helper draws an outline font's glyphs today by three rules, all of them written for monospace fonts:

- **The cell.** A set with no `cell=` line takes the cell of its first source. For an outline font that cell is as wide as its W, the wider of W's advance and W's ink (ADR-1200 D17, the W rule).
- **The place.** Each glyph is placed by its advance. Its pen moves right by half of what the cell's width exceeds the advance, so a narrow glyph is centred in the cell. A glyph wider than the cell moves left by half of what it exceeds (ADR-1302 D2).
- **The reach.** Nothing moves or shrinks a glyph of the first source to keep its ink inside its cell. Ink past the cell draws over the neighbours, at most one cell past it, and is cut there (ADR-1302 D1). Only a later source's glyph is drawn smaller to fit (ADR-1200 D17).

For a proportional font, W is among the widest letters. Measured on Nimbus Roman, Nimbus Sans, DejaVu Sans and Noto Sans, the W rule's cell is 0.93 to 0.99 em wide. The median printable character advances 0.53 to 0.64 of that cell, and 40 to 66 of 189 printable characters advance half of it or less. Almost nothing is wider: @, Æ, © and ® in some faces, Noto Sans's m by half a percent, and the em dash, the ellipsis and the per mille sign. So today such a font draws spaced out, with each glyph centred and almost no overlap. At a 16-pixel row, Nimbus Roman's cell is about 15 pixels wide, where DejaVu Sans Mono's is 9 and Cullet Mono's 7.

The digit zero is the font's usual character width. CSS calls it the `ch` unit, and the W rule already falls back to it for a face with no W or M. In the four faces measured, the zero is 0.53 to 0.64 of the W rule's cell, and about a third of printable ASCII advances wider than it.

On 2026-12-02 vtium's CPU renderer drew Nimbus Roman Regular and Bold both ways at 1:1, on an 80×22 screen, with no change to vtium's code. In a 10×20 cell as wide as the zero, a sentence reads as a sentence, where the 20×20 W rule's cell spreads it into single letters. A 1920×1080 display holds 192 columns at that height, against Cullet Mono's 213. W, M, @ and the bold capitals overlap their neighbours, and the one-cell reach holds every glyph of the face. After each of 59 edits to wide glyphs, a redraw matched a whole draw, so the damage tracking already covers the overhang.

A bitmap font draws differently. The BDF reader takes the advance most glyphs have as the cell's width, and leaves out every glyph of another advance that is not twice it. A proportional BDF font therefore keeps only the letters of the commonest width, and the next source in the set draws the rest. A PSF font is monospace by its format.

## Decision

### D1: a proportional outline font draws in a cell as wide as its zero

- **Which font.** The rule holds for an outline first source whose face is proportional. Such a face does not mark itself fixed-pitch, and its printable ASCII characters do not all advance alike. This is the test by which vtium-config already calls a font proportional. A monospace face keeps the W rule.
- **The cell** is as wide as the face's digit zero: the zero's advance at the cell's height, rounded, and the wider of the regular and bold faces where the set names a bold one. A face with no zero takes half the height, as the W rule does for a face with no W, M or 0. The height comes as it does for any outline font (ADR-1200 D16, D17). So the zero's cell holds at every height, a zoom's included. A set's `cell=` line or a look's `cell` sets the cell as it does for any set. This amends ADR-1200 D17's W rule for a proportional face.
- **Each glyph** keeps its own size and shape. Its pen is centred on its advance, as ADR-1302 D2 places every outline glyph, so a glyph wider than the cell moves left by half of what it exceeds.
- **A glyph wider than the cell** is not squeezed or drawn smaller. Its ink past the cell goes into its ink box and draws over its neighbours (ADR-1302 D6, D7), at most one cell past each side, and is cut past that (ADR-1302 D1, ADR-1306 D12). A glyph up to about three zeros wide fits in that reach. The widest glyph measured in ASCII, Latin-1 and U+2000 to U+20FF, DejaVu Sans's U+2031, is 2.75 zeros wide.
- **The damage tracking redraws the neighbours.** When a cell's ink changes, the renderer redraws each neighbour that its old or new ink covered (ADR-1302 D9). The CPU and the GPU paths draw the same pixels (ADR-1302 D10).
- **The rules for scripts stay.** A letter of a joining script is fitted as ADR-1302 D2 says. An Indic cluster wider than its cell is squeezed as ADR-1307 says. Both rules already hold for a first source.
- **Later sources** keep their rule: a glyph whose ink would pass its cells is drawn smaller to fit them (ADR-1200 D17).

The console needs no new rule for this, because it already asks the helper for an outline font's cell at each height. The helper needs the zero's rule beside the W rule.

### D2: a proportional bitmap font keeps every glyph

- **The cell** stays the advance most of the font's glyphs take, as the BDF reader takes it today.
- **A glyph narrower than the cell** is kept. It is centred in the cell by its advance, the way ADR-1302 D2 centres an outline glyph, and stays one bit.
- **A glyph wider than the cell** is kept and squeezed by ADR-1302 D14's rule for a bitmap glyph wider than its cells. A glyph exactly twice the cell's width stays a wide glyph, as it is today.

This replaces the reader's rule that leaves such glyphs out, for a font that says it is proportional. A monospace BDF font keeps today's rule, so a stray glyph of another width still goes to the next source.

## Consequences

### Positive

- A proportional text font gives 1.6 to 1.9 times the columns of the W rule's cell, close to a monospace font's count.
- Words keep about their designed spacing, and each letter keeps its designed size and shape, as vtium-config's words promise.
- The overhang uses ADR-1302's ink box, composition and damage tracking as they are, so drawing and redrawing need no new path.
- Digits advance alike in most text fonts, so a column of numbers keeps each digit inside its cell.
- A proportional bitmap font draws all of its letters, where today the next font draws many of them.

### Negative

- About a third of printable ASCII overlaps its neighbours. Where two glyphs meet, the cell's own glyph lies on top (ADR-1302 D7), so a run of bold capitals can read as one shape.
- At the grid's left and right edges, ink past the edge is cut (ADR-1302 D1). A bold T in the first column loses part of its arm.
- The letter under the cursor and a blinking letter keep their ink inside their own cell (ADR-1302 D8). In a zero's cell, a W there shows only about its middle half.
- The helper gains a second cell rule, and a test of it needs a proportional font pinned for tier 2 (ADR-1503 D9).
- D2's squeezed bitmap glyphs lose detail, as every squeezed bitmap glyph does.

### Neutral

- A program that counts cells keeps its columns, because the terminal's widths do not change.
- A person who wants the spaced-out look sets the cell with `cell=`, as for any font.

## Alternatives Considered

- **The W rule's cell, glyphs centred,** as such a font draws today. The record first leaned to it, and the maintainer took it provisionally. Almost nothing overlaps, but the font gives 60 to 70 percent of the columns of DejaVu Sans Mono. Narrow letters stand alone in wide cells, so a sentence reads as single letters. The maintainer chose the zero's cell after seeing both at 1:1.
- **A cell as wide as the mean advance of printable ASCII.** In Nimbus Roman it is 512.9 units, against the zero's 500, so the cell is the same at 20 and 32 pixels. The mean needs a choice of which characters to average, and the bold face's wider letters move it to 538 units, where the bold zero stays at 500. The zero is one glyph that every text font has. It was rejected.
- **A narrower cell, wider glyphs squeezed to it,** the synthetic monospace that ADR-1307 applies to Indic clusters. Nothing overlaps, and the font fills the cells like a monospace font. Its W and M are squeezed to about half their width, so the font no longer looks like itself. It also needs a rule for the first source that only Indic and joining scripts have today. It was rejected, because the maintainer chose to let a person use the font as it looks.
- **Every glyph drawn at its own advance with its pen on the cell's left edge.** It is how a monospace glyph whose advance is the cell's width already lands. For a proportional font it gathers the white space at the right of each cell, so i and l sit against the next letter's left gap. Centring spreads the space evenly. It was rejected.
- **Leaving a proportional bitmap font's other glyphs out,** as today. It needs no change. The next source then draws many of the font's letters in another design, which is a stranger look than the person chose. D2 draws them.
