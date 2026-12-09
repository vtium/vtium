---
contract: adr/v1
kind: decision
verb: add
capability: glyphs
amends:
  - "ADR-1302#D13: added line spacing, the user's choice"
  - "ADR-1204#D16: built-in looks that always load and fall back font by font"
basis:
  - operator: aaronsb
    level: guided
    said: "Can vtium draw the Symbols for Legacy Computing Supplement too, as Unicode's code charts for the two blocks show them?"
    via: the maintainer in the steering session, 2026-12-08, pointing at copies of the code charts for U+1FB00 to U+1FBFF and U+1CC00 to U+1CEBF, as the steering session's brief for this record relays the question
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "The completeness of the two Legacy Computing blocks is measured by arewelegacycomputingyet.com's rubric, with no comparison to other terminals."
    via: the maintainer's decision in the steering session, 2026-12-08, as the steering session's brief for this record relays it
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "The segmented digits, U+1FBF0 to U+1FBF9, go into Cullet Mono, vtium's own font."
    via: the maintainer's decision in the steering session, 2026-12-08, as the steering session's brief for this record relays it
    paraphrase: true
  - operator: aaronsb
    level: directed
    said: "The legacy computing proof tests how looks and layers are organized, and that organization is refined where the layers cannot compose the two blocks."
    via: the maintainer's decision in the steering session, 2026-12-08, as the steering session's brief for this record relays it
    paraphrase: true
  - evidence: "Measured 2026-12-08 by tier 3's legacy-computing variant, on the branch that adds it: the built-in look default at an 11×24 cell, in a console built with the full package's features, shows every one of the 946 characters the site counts. 458 come from vtium's sprites: U+1FB00 to U+1FBAF without U+1FB93, U+1FBBD to U+1FBBF, U+1FBCE to U+1FBEF, the octants U+1CD00 to U+1CDE5, and U+1CEA0 to U+1CEAF. The other 487 come from GNU Unifont, whose 8×16 glyphs sit at a whole factor inside the cell, so pieces meant to join leave gaps of 3 pixels across and 8 pixels down."
  - evidence: "Read 2026-12-08 by this record's agent: Unicode 18.0's code charts, https://www.unicode.org/charts/PDF/U1FB00.pdf and https://www.unicode.org/charts/PDF/U1CC00.pdf, their subheads and annotations, and UnicodeData.txt 18.0.0 (SHA-256 0736451de439ae7baf1425136617da495e09ee5afbe6e394374db7009ea08950, the pin crates/vtium-term/gen-unicode holds). The charts' front page says that the shapes of their reference glyphs are not prescriptive."
  - evidence: "Read 2026-12-08 by this record's agent from crates/vtium-font/data/unifont.hex, GNU Unifont 17.0.03: the parts of a split picture are drawn to meet at the edge of Unifont's 8×16 box. The top half of the left-facing robot, U+1CC5A, has ink in its bottom row where U+1CC5D's top row continues it; the upper left quadrant face, U+1CCA6, has ink in its right column and its bottom row; the left half running man, U+1FBB2, reaches its right column."
  - precedent: ADR-1302
  - precedent: ADR-1204
agent:
  name: Claude
  model: claude-opus-5-5
considered:
  - operator: aaron
    said: "Stretch them"
    via: the steering session's question tool, 2026-12-08, asked whether the split pictures are stretched from the font rather than drawn
    covers: [stretch the pictures]
  - operator: aaron
    said: "Keep as sprites"
    via: the steering session's question tool, 2026-12-08, asked whether the schematic symbols, ladders, U+1CC8A-8F, U+1FBBB and U+1FBBC stay sprites
    covers: [borderline sprites]
status: accepted
date: 2026-12-08
deciders:
  - aaronsb
related:
  - ADR-1202
  - ADR-1204
  - ADR-1302
  - ADR-1306
observable:
  - "In the look default at an 11×24 cell, the legacy-computing check finds each of the 945 assigned characters of the two blocks drawn: 696 by vtium's sprites, 10 by Cullet Mono, 80 by Unifont stretched to the cell, and 159 by Unifont at a whole factor"
  - "The legacy-rectangle screen shows separated quadrants and sextants in one even lattice of gaps across cell edges, the Supplement's box drawing meeting U+2500's, a letter built from large type pieces, and a circle built from its twelfths, with no gap between cells"
  - "The legacy-rectangle screen shows a two-cell robot, a running man and a four-cell quadrant face whole, with no gap between their parts"
  - "In the look default, the segmented digits sit on the baseline beside the ASCII digits, drawn by Cullet Mono at 24 pixels and by Cullet Mono's source behind Terminus at 16 pixels"
---

# ADR-1209: vtium's sprites draw every legacy computing character that joins a neighbouring cell, and the parts of a picture split across cells stretch to fill them

## Summary

- **Decided:** vtium-font's sprites extend to every character of Unicode's two Legacy Computing blocks whose shape is geometry meant to join a neighbouring cell. That adds 238 characters in three slices: separated mosaics, blocks and fills; lines, box drawing and large type pieces; and circle pieces. The ten segmented digits go into Cullet Mono. Eighty characters are parts of a picture split across two, three or four cells. They stay with the font layer, and vtium stretches each glyph to fill its cell, so the parts meet. The other 159 characters, pictures and letterforms that sit inside one cell, stay with the font layer as they are.
- **Trades away:** A bitmap glyph stretched to a cell that is not a whole multiple of it has uneven pixels. At 11×24, three of Unifont's eight columns and half of its sixteen rows come out twice as wide. vtium-font carries 238 more shapes, each checked against a model built from its name. A picture in one cell still floats in its cell with a margin.
- **One-way?** No. A sprite range can be drawn from the font instead (`glyph-source=`), and a frit's `fit=` sets any character's fit.
- **Probes:** *Confident (stretch the pictures):* the parts of a split picture are stretched from the font that draws them, rather than drawn by vtium as 80 pictures of its own. *Not confident (borderline sprites):* some groups become sprites only because their strokes meet the cell's edges. They are the schematic symbols, the ladders, the cell-square terminal graphics U+1CC8A to U+1CC8F, the voided Greek cross U+1FBBB and the right open squared dot U+1FBBC. Should any of them stay a picture from the font?
- **Inversion:** At one end vtium draws all 945 characters itself, the pictures as pixel art of its own. At the other end it draws none, and every font layer must meet its neighbours on its own. vtium draws the geometry, stretches the split pictures it does not draw, and leaves pictures in one cell to the fonts.

## Context

A sprite is a shape that vtium-font computes for the cell it fills, at whatever size the cell has. So a line or block in one cell meets the one in the next. vtium draws box drawing, block elements, Braille, the sextants, the octants and the block shapes of Symbols for Legacy Computing as sprites. vtium-font's README lists what they cover and how they are tested. Every other character comes from the look's fonts (ADR-1204 D16), with GNU Unifont as the last layer.

Unicode's Symbols for Legacy Computing (U+1FB00 to U+1FBFF) and its Supplement (U+1CC00 to U+1CEBF) hold 945 assigned characters. arewelegacycomputingyet.com counts 946, U+1FB93 included, which Unicode leaves unassigned. The maintainer decided that the site's rubric measures vtium's completeness, and that vtium compares itself with no other terminal.

A tier 3 proof drew both blocks in the built-in look `default` at an 11×24 cell. Every character shows: 458 from the sprites and 487 from Unifont. Unifont's glyphs are 8×16 and sit at a whole factor inside a cell whose height is not a multiple of 16. So pieces meant to join across cells leave gaps of 3 pixels across and 8 pixels down. The gaps split the separated quadrants and sextants, the Supplement's box drawing and double diagonals, the twelfth circles, the large type pieces, and the pictures drawn as a top half and a bottom half. The maintainer asked whether vtium could draw the Supplement too. The maintainer also decided that the proof tests how looks and layers are organized, and that their organization is refined where the layers cannot compose the blocks.

## Decision

### D1: which characters are sprites

A character of the two blocks is a sprite when its shape is geometry meant to join a neighbouring cell. Either its name or the chart's annotation says that it is a piece of a larger shape, or the cell itself sets its strokes. Such strokes are lines that end on the cell's edges or corners, and areas bounded by the cell's square. Words such as SEGMENT, THIRD, HALF, PIECE, BOX DRAWINGS, BLOCK, FILL and SEPARATED BLOCK name a piece. A picture of an object that sits inside its cell is not a sprite, even when its ink touches an edge.

A picture split across cells is a piece of a larger shape too. Its parts are pictures, though, not geometry, so D5 has the font draw them and stretches them to their cells.

### D2: where each of the 487 characters goes

The table sorts every character that Unifont draws today. It follows the charts' subheads, and the last column names the character name or annotation that decides each group. The counts come from UnicodeData.txt 18.0.0.

| Group | Characters | Count | Drawn by | Why |
|---|---|---|---|---|
| Separated block quadrants | U+1CC21 to U+1CC2F | 15 | sprites, slice A | Subhead "Separated mosaic terminal graphic characters". A field of them is one lattice of pieces across cells. |
| Separated block sextants | U+1CE51 to U+1CE8F | 63 | sprites, slice A | The same subhead, and the annotation "The term 'sextant' refers to block mosaics divided into six parts". |
| One sixteenth blocks | U+1CE90 to U+1CE9F | 16 | sprites, slice A | Subhead "Block elements"; each name places the block in the cell's 4×4 grid, as in UPPER CENTRE LEFT ONE SIXTEENTH BLOCK. |
| Fill characters | U+1CC40 to U+1CC47 | 8 | sprites, slice A | Subhead "Fill characters". A fill tiles across cells, as the fills U+1FB95 to U+1FB99 already do as sprites. |
| Cell-square terminal graphics | U+1CC8A to U+1CC8F | 6 | sprites, slice A | The names set the shape by the cell's square: SQUARE FOUR CORNER DIAGONALS, SQUARE FOUR CORNER BLACK TRIANGLES, SQUARE APERTURE, INVERSE BLACK DIAMOND, LEFT AND UPPER ONE EIGHTH BLOCK CONTAINING BLACK SMALL SQUARE, INVERSE BLACK SMALL SQUARE. |
| Arrows with one eighth blocks | U+1FBB5 to U+1FBB8 | 4 | sprites, slice A | Each name holds an eighth block on the cell's edge, as in LEFTWARDS ARROW AND UPPER AND LOWER ONE EIGHTH BLOCK, which meets the eighth blocks beside it. |
| Ruler segments | U+1CC05 to U+1CC07 | 3 | sprites, slice B | Subhead "Rule segments", and SEGMENT in each name. |
| Schematic symbols | U+1CC08 to U+1CC1A | 19 | sprites, slice B | HORIZONTAL RESISTOR SEGMENT and LEFT THIRD INDUCTOR name pieces. The diodes, transistors, capacitors, gates, the antenna and the receptacle have leads that meet box-drawing wires at the cell's edges. |
| Box drawings | U+1CC1B to U+1CC1E, U+1CE16 to U+1CE19 | 8 | sprites, slice B | Subhead "Box drawing characters", and BOX DRAWINGS LIGHT in each name. |
| Double diagonals | U+1CC1F, U+1CC20, U+1CE09, U+1CE0A | 4 | sprites, slice B | BOX DRAWINGS DOUBLE DIAGONAL in each name. |
| Lines with tick marks | U+1CC90, U+1CC91, U+1CE0F to U+1CE15 | 9 | sprites, slice B | Subhead "Lines with tick marks"; the halves are named LEFT HALF, RIGHT HALF, UPPER HALF and LOWER HALF. |
| Half triple dashes | U+1CE0D, U+1CE0E | 2 | sprites, slice B | Subhead "Dashed lines", and LEFT HALF and RIGHT HALF in the names. |
| Half heavy white squares | U+1CE03, U+1CE04 | 2 | sprites, slice B | UPPER HALF and LOWER HALF HEAVY WHITE SQUARE: one square across two rows. |
| Ladders | U+1CC84, U+1CC85 | 2 | sprites, slice B | VERTICAL LADDER and HORIZONTAL LADDER: a ladder stacks into a longer one along its rails. |
| Voided Greek cross, right open squared dot | U+1FBBB, U+1FBBC | 2 | sprites, slice B | U+1FBBB's annotation points to U+256C, box drawings double vertical and horizontal, and its arms run to the cell's edges. U+1FBBC is open on its right, where its strokes meet the cell beside it. |
| Large type pieces | U+1CE1A to U+1CE50 | 55 | sprites, slice B | Subhead "Large type pieces": the pieces build a letter several cells tall. |
| Twelfth and quarter circles | U+1CC30 to U+1CC3F | 16 | sprites, slice C | Subhead "Circle segments": the names place each piece in a 4×4 block of cells. |
| Two half circles in a cell | U+1CE00, U+1CE01 | 2 | sprites, slice C | RIGHT HALF AND LEFT HALF WHITE CIRCLE: each cell holds halves of two circles that the cells beside it complete. |
| Half white ellipses | U+1CE0B, U+1CE0C | 2 | sprites, slice C | LEFT HALF and RIGHT HALF WHITE ELLIPSE: one ellipse across two cells. |
| Segmented digits | U+1FBF0 to U+1FBF9 | 10 | Cullet Mono | The maintainer's decision. Each annotation reads "≈ <font>" and names a digit, so each is a style of that digit, a letterform. |
| Picture halves, top and bottom | U+1CC5A to U+1CC5F, U+1CDE6 to U+1CDF4, U+1CDF6, U+1CDF7 | 23 | the font, stretched (D5) | TOP HALF and BOTTOM HALF in each name. The Game sprites annotation says that "frame" means a frame of an animation. |
| Picture parts, side by side | U+1FBB2, U+1FBB3, U+1FBB9, U+1FBBA, U+1FBC1 to U+1FBC3, U+1CCA4, U+1CCA5 | 9 | the font, stretched (D5) | LEFT HALF, RIGHT HALF and THIRD in the names, with the annotations "paired with 1FBB3", "paired with 1FBBA" and "glyph part, combined with 1FBC2 and 1FBC3". |
| Quadrant pictures | U+1CCA6 to U+1CCD5 | 48 | the font, stretched (D5) | UPPER LEFT QUADRANT and its three partners in each name: faces, a television, a microcomputer, chess pieces and a standing knight, each across 2×2 cells. |
| Outlined letters and digits | U+1CCD6 to U+1CCF9 | 36 | the font | Each annotation reads "≈ <font>" and names a letter or digit. They are letterforms in one cell and need no join. |
| Pictures in one cell, Supplement | U+1CC00 to U+1CC04, U+1CC48 to U+1CC59, U+1CC60 to U+1CC83, U+1CC86 to U+1CC89, U+1CC92 to U+1CCA3, U+1CCFA to U+1CCFC, U+1CDF5, U+1CDF8 to U+1CDFF, U+1CE02, U+1CE05 to U+1CE08, U+1CEB0 to U+1CEB3, U+1CEBA to U+1CEBF | 108 | the font | Each name is a whole object: go-karts, aliens, rocket ships, snake heads, fish, racing cars, airplanes, explosions, a keyhole. The symbols from U+1CCFA and U+1CEBA carry the annotation "These characters are not emoji" and point to the emoji they stand for. |
| Pictures in one cell, Legacy Computing | U+1FBB0, U+1FBB1, U+1FBB4, U+1FBC0, U+1FBC4 to U+1FBCD, U+1FBFA | 15 | the font | A pointer, a check mark, an arrow, stick figures, chevrons, a bracket and an alarm bell, each whole in its cell. U+1FBC4's annotation says that its glyph "does not necessarily extend to the edges of the character cell". |

The sprites take 238 characters: 112 in slice A, 106 in slice B and 20 in slice C. With the 458 they draw now, the sprites draw 696 of the 945. Cullet Mono draws 10, the font stretched draws 80, and the font as it is draws 159.

Two calls in the table are the record's. The horizontal zigzag line, U+1CEB0, stays a picture: it is one of the chart's Smalltalk symbols, and the chart draws it inside its cell. The snake heads, U+1CC70 to U+1CC77, stay pictures: their names make them whole heads, though a game may draw a snake's body beside them in block elements.

### D3: how the new sprites are drawn

vtium reads what each character is from its name in UnicodeData.txt and from the charts' annotations. The charts' glyph images come from fonts with their own copyright, and the charts say that their shapes are not prescriptive. So vtium draws its own geometry for each character, and it never traces or copies a chart glyph. Nothing comes from arewelegacycomputingyet.com's repository, which carries no license. Code adapted from an MIT-licensed sprite font keeps that font's notice, as `src/sprite/legacy.rs` keeps Ghostty's.

The new sprites follow the rules the existing ones follow. Lines take the light line of the cell (`sprite::light_line`), twice that for heavy lines, and double lines are two light strokes a light stroke apart. Curves and diagonals are supersampled with the same IEEE 754 arithmetic, so a sprite is the same bytes on every host. Each sprite fills its cell (`fit` `fill`), and a line that leaves the cell meets the line of the sprite beside it at the same position and width, at every cell size.

The record makes three geometry calls:

- **A separated mosaic is the joined mosaic with gaps cut out.** Each piece of a separated quadrant or sextant is the matching piece of the joined quadrant (U+2596 to U+259F) or sextant (from U+1FB00). vtium cuts a gap from the piece's right and bottom sides. The gap is one light line wide. So the gaps form one even lattice across a field of cells, inside each cell and across its edges.
- **A large type piece meets its neighbours stroke for stroke.** A stroke that leaves the cell has one width for every piece at a given cell size, and it lies at the same place on the edge as the stroke of the piece it meets. Slice B reads each piece's strokes from its name, such as STEM-2345, whose digits number the parts of the cell's height that the stem fills, from the top.
- **A circle piece is part of one circle across its block of cells.** The twelfth and quarter circles draw a circle fitted to their 4×4 block of cells, and each cell draws its part of the outline. The sprites for U+1FBE0 to U+1FBE3 and U+1FBE8 to U+1FBEF fit their half and quarter circles to the cell the same way. In a cell that is not square, the circle is an ellipse, as the block is.

### D4: the segmented digits in Cullet Mono

Cullet Mono's build adds the ten segmented digits, U+1FBF0 to U+1FBF9, to both of its faces. vtium draws their outlines itself: each digit lights the segments of the common seven-segment form of that digit, at the height of Cullet Mono's own digits and in its stroke weight. The glyphs ship with the rest of Cullet Mono under the OFL, and the pins of the faces' SHA-256s change with them.

The digits take the fit `natural`, as the digits they stand for do, so they sit on the baseline beside ordinary digits rather than stretch to the cell. That changes the default fit of ADR-1302 D13 for these ten characters, which gives the Legacy Computing blocks `fill`.

In the look `default`, Cullet Mono draws the digits where it draws the text. Where Terminus draws the text, below 18 pixels, Cullet Mono's icons serve as a source behind Terminus (ADR-1204 D16). That source covers U+1FBF0 to U+1FBF9 as well as the private-use ranges, so the digits still come from Cullet Mono. The set `cullet-mono` draws them from Cullet Mono's faces. `vt-console` names no Cullet Mono, so Unifont draws them there.

### D5: the parts of a split picture stretch to their cells

The 80 characters that are parts of a picture split across cells keep coming from the look's fonts. vtium gives them a new fit, `stretch`, as their default. Under `stretch`, vtium scales the glyph's own box to the whole cell, across and down. The box is the glyph's cell as its font draws it: 8×16 for one of Unifont's narrow glyphs, or an outline font's advance and its ascent to descent. A 1-bit glyph stays 1-bit: each pixel of the cell takes the glyph's pixel under its centre, the reverse of the scaling ADR-1202 D4 uses to shrink a glyph. An outline glyph is scaled across and down before it is rasterized. A color glyph stays `natural`, as ADR-1302 D13 keeps every color glyph.

The parts meet because the font drew them to meet at the edge of its own box, and the box now is the cell. Unifont draws them that way. A font that draws the parts in a cell of its own size, as Cullet Mono would where it draws the text, is unchanged by the stretch. A frit's `fit=` can set another fit for any of these characters.

The trade-off is uneven pixels. At an 11×24 cell, Unifont's 8×16 glyph has three of its eight columns and eight of its sixteen rows drawn twice as wide as the rest. The picture keeps its shape, and its parts meet. At a cell that is a whole multiple of 8×16, the stretch is the whole factor vtium draws today.

The record weighed three other ways to draw these pictures, which Alternatives Considered gives with the reason each lost.

### D6: the slices

Each slice proves its own characters. The legacy-computing check reads each of the slice's characters as drawn by the source this record names, and the legacy-rectangle screen shows them joining.

| Slice | Characters | What it proves |
|---|---|---|
| A | the 112 of D2's slice A rows | The check finds each drawn by the sprites. The rectangle screen shows a field of separated quadrants and one of separated sextants with an even lattice of gaps across cell edges, sixteen one sixteenth blocks filling a cell, and a fill tiling across cells. |
| B | the 106 of D2's slice B rows | The check finds each drawn by the sprites. The rectangle screen shows the Supplement's box drawing meeting U+2500's lines, the double diagonals meeting across rows, a letter several cells tall built from large type pieces, and a resistor and an inductor wired with box drawing. |
| C | the 20 of D2's slice C rows | The check finds each drawn by the sprites. The rectangle screen shows a circle built from its sixteen pieces and the half circles and ellipses completed across cells, closed with no gap. |
| Digits | U+1FBF0 to U+1FBF9 | The check finds each drawn by Cullet Mono at 24 pixels, and by Cullet Mono's source behind Terminus at 16 pixels. The rectangle screen shows them on the baseline beside the ASCII digits. |
| Pictures | the 80 of D2's stretched rows | The check finds each drawn by Unifont scaled to the cell. The rectangle screen shows a two-cell robot, a running man and a four-cell quadrant face whole, with no gap between their parts. |

Slices A, B and C each add characters to `src/sprite/spans.rs` and to the sprites' models, so they land one after another. The digits change Cullet Mono's build and D16's source, and the pictures change the fits, so either can land beside the others.

### D7: what changes in other records and files

- ADR-1302 D13 gains the fit `stretch` and its default for D5's 80 characters, and `natural` for the segmented digits. D13 gains a dated note that points here.
- ADR-1204 D16's source of Cullet Mono's icons covers U+1FBF0 to U+1FBF9. D16 gains a dated note that points here.
- vtium-font's README lists the new sprites under Sprites as each slice lands. Its list of the pictographs that stay with the face shrinks to the pictures this record leaves there. U+1FBB5 to U+1FBB8, U+1FBBB and U+1FBBC become sprites, the running man, folder and pointing index stretch, and the segmented digits move to Cullet Mono.
- The Legacy Computing sprite range grows from 168 to 406 characters, so the six ranges hold 1,112 characters where they held 874.
- ADR-1000's row `text.sprites` names the Supplement's new sprite groups in its feature and cites this record, and its tests column gains each slice's tests through `docs/scripts/coverage --update`.

### Open points

- **A missing character leaves no line in the log.** When no source holds a character, vtium draws its missing glyph and logs nothing. `Font::drawn` already knows that the glyph is the missing glyph. So the legacy-computing check infers a missing character from pixels, by comparing each cell with the cell of a character no font holds. A later decision may have vtium log such a character once, which would let a test read the source of each character from the log.
- **The outlined letters and digits could move into Cullet Mono.** U+1CCD6 to U+1CCF9 are letterforms, as the segmented digits are, and Cullet Mono could draw them in its own design. They need no join, so this record leaves them with the font layer.

## Consequences

### Positive

- Every character of the two blocks that is meant to join its neighbours does so, at every cell size and in every look, the bitmap and outline looks alike.
- Programs that draw interfaces, charts and games from the Supplement's lines, mosaics and circles render without gaps between cells.
- The split pictures join without vtium drawing any picture of its own, and any font that draws them edge to edge joins the same way.
- The segmented digits match Cullet Mono's digits in the look vtium draws by default.

### Negative

- vtium-font carries 238 more sprites, each with a model and tests, and slices A to C share one file, so they land in turn.
- A stretched bitmap picture has uneven pixels at a cell that is not a whole multiple of its font's.
- A font that covered the old Legacy Computing range whole now covers it only in part. Its policy then draws the sprites for the whole range, and vtium warns, as for any range a font covers in part.
- Cullet Mono's build gains ten glyphs, and its pinned digests change.

### Neutral

- The 159 pictures and letterforms in one cell draw as they do today.
- `vt-console` draws the segmented digits from Unifont, because it names no Cullet Mono.
- A person can still draw any sprite range from a font with `glyph-source=`, and set any character's fit with `fit=`.

## Alternatives Considered

- **vtium draws the split pictures as sprites from bitmaps of its own.** vtium would draw each of the 80 pictures as pixel art on a grid that spans all its cells, scale it to the cells and cut it at their edges. The parts would join in every look. It lost because it means 80 original drawings, and the same uneven pixels as stretching, for no join that stretching does not already give. It also overrides a font that draws the pictures well.
- **Cullet Mono draws the split pictures.** Outlines scale without uneven pixels. It lost because a font's glyph is placed in the font's own cell, so the parts would meet only where Cullet Mono draws the text, from 18 pixels up in `default`. Below that, and in `vt-console`, the gaps would stay. It also means 80 outline drawings in Cullet Mono's build.
- **The split pictures stay as Unifont draws them.** It costs nothing. It lost because the gaps stay, and the maintainer's rubric asks that the layers compose the blocks.
- **Sprites for every character of both blocks.** vtium would draw the 159 pictures in one cell too. It lost because they need no join, and a font draws them as well as vtium would.
- **Dated notes on the accepted records alone.** The sprites' coverage is recorded in vtium-font's README, not in a decision record, and this change sorts 487 characters and plans five slices. A new record holds that, and the records it changes carry notes that point to it.
