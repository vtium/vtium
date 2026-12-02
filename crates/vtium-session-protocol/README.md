# vtium-session-protocol

This crate holds the messages between vtium's compositor and a session process, and the socket that carries them. Memory files carry what does not fit in a message: each console's screen, its pictures and its text. Under the privilege split's third slice, each console's session has a session process of its own. The session process holds the console's pty master, parses what the session's programs print and keeps the console's terminal. The compositor holds the displays, the input devices and the fonts, and draws every console. A session process that crafted output has taken over must not reach the compositor, so the compositor checks every field a session process sends before it uses the field. The broker starts each session process and sends the first message on its socket, `ToSession::Pty`, which passes the console's pty master. The compositor gets its end of the socket only after that, and a session process takes its pty from that first message alone. Only vtium's feature `session-processes` links the crate, and no shipped build names that feature until the drawer becomes the compositor.

Every message is 64 bytes, and both ends share one `SOCK_SEQPACKET` socket, which keeps each message whole. A descriptor travels with its message as `SCM_RIGHTS`. The reader refuses the whole message for an unknown kind, a field out of range, a byte set past the fields, a wrong size, or a descriptor where none belongs. It hands the descriptors of a refused message back to the caller to close. The encoding is canonical: a message the reader accepts encodes back to the same bytes. Neither end of the socket blocks, so a session process that reads nothing cannot stall the compositor.

A session process sends `FromSession`. It sends its screen file, a frame, a picture and its removal, the bell, and a text. It also passes on a program's request to resize the grid (XTWINOPS 8) and the blank sequences. The compositor sends `ToSession`: the console's grid, a key, a pointer event, pasted text, focus, and whether the console is shown. It also scrolls the view, and asks to copy the selection or a link's address.

Each console's screen crosses through one memory file, the screen file. The session process makes it for one grid, seals it against a change of size and sends it once, and again for each new grid. The file holds the palette, a table of placements for the screen and one for the rows above it, and the frame's extras. Then come a table of the labels of link hints, 2049 slots for the rows above the screen, and one slot for each row. So its size follows from the grid alone. For each frame, the session process writes the changed rows into their slots and sends one `Frame`. The frame names the changed rows as one span, the cursor and reverse video. It also says whether the palette changed, how many placements the table holds, and which link the pointer is over. The frame's extras, in the file, say how many rows above the screen the frame holds and which of them changed. They also say how many placements those rows have and how many labels the frame holds. The compositor copies the named rows out of the file with one read, and only then checks them. The session process can still write the file while the compositor reads it, so a check made before the copy would prove nothing. Pictures, pasted text and the text of a copy cross in memory files sealed against any change.

A row keeps vtium-term's layout of a line: 8-byte cells that name a style and a link in the row's own tables, and an arena of grapheme clusters. It also holds its fill, its sized runs of OSC 66 text, and the order it is drawn in when that is not the order it was written. A line of the scrollback is trimmed of its empty end, so its row may hold fewer cells than the screen has columns, and draws its fill past them. That holds for the rows above the screen, and for the screen's rows while the view is scrolled back. The reader checks that the row has at most the screen's columns, and that each cell's style and link and the fill's style are in its row's tables. Each cluster must lie inside the arena and hold 1 to 32 whole UTF-8 codepoints. Each wide cell must have its tail beside it, and the selection must lie inside the screen's columns. Each sized run must lie inside the row, after the run before it, with its keys in their ranges. A cell must carry the mark of a run's cell exactly where a run covers it. An order must have one entry for each column the row shows on the screen, and its entries must be a permutation of those columns. The session process computes the order, so the bidirectional algorithm stays out of the compositor. A label of link hints must start inside the grid and hold 1 to 8 lowercase letters. A placement names a picture the compositor holds, and its source and crop lie inside that picture.

Every reader of a memory file checks the file's seals before it trusts the file's size. A screen file needs the seals against shrinking and growing, and any other memory file needs those and the seal against writes. A file that lacks them is refused whatever its size, because a file that can still shrink can lose the bytes its size promised.

The crate forbids unsafe code and depends on std and rustix alone. Its tests also take vtium-term, as a dev-dependency only. The compositor reads every session process's messages, so no message may panic it. The crate denies the lints that find such a panic: unchecked arithmetic, lossy casts, unchecked indexing, and `unwrap`, `expect`, `panic!`, `unreachable!` and `todo!`. The compositor reads the screen file with `pread` rather than a mapping, which would need unsafe code. Each frame still costs one copy of the changed rows.

| Path | What it is |
|---|---|
| `src/lib.rs` | The bounds, and `Refusal`, why a reader refused a message, a row, a placement or a file. Each public item of the modules below keeps its path at the crate's root. |
| `src/fields.rs` | The field types: `Rgb`, `Color`, `Style`, `Cursor`, `Grid`, `Key`, `Pointer`, `Blank`, `TextKind` and `CopyWhat`. |
| `src/messages.rs` | `FromSession`, `Frame` and `ToSession`, the number of each kind, their encoders and readers, and the checks of a frame and a pointer event against their grid. |
| `src/row.rs` | `Row`, `Cell`, `Content`, `Width`, `LineSize`, `SizedRun` and `RowOrder`: one row's record in the screen file, its encoder and its reader. |
| `src/screen.rs` | `Layout`, `Palette`, `Placement`, `Extras` and `Hint`, and the two sides of the screen file. `ScreenWriter` is the side the session process writes. From `ScreenFile` the compositor copies a frame's rows, the rows above the screen, the palette, the placements and the labels. |
| `src/sealed.rs` | The memory files sealed against any change, `write_sealed` and `read_sealed`, and the check of a file's seals before its size. |
| `src/wire.rs` | The writer and the reader of the fields. The reader checks each field against the range it allows. |
| `src/link.rs` | `Link`, one end of the socket; `Got` and `Refused`, what a read gives. |
| `src/tests.rs` | The unit tests. |
| `tests/lines.rs` | Every line vtium-term holds, through the screen file and back. It reads vtium-term's corpus streams and its grammar of streams from `crates/vtium-term/tests/common/`. |
| `fuzz/` | The fuzz target `session`, which feeds any input to every reader. Its README says how to run it. |

| Bound | Value | What happens past it |
|---|---|---|
| `SIZE` | 64 bytes, every message | A message of another size is refused. |
| `COLUMNS_MAX`, `ROWS_MAX` | 8192 columns and 2048 rows, as vtium-term bounds a screen | A grid, a screen file's layout, a resize, the cursor or a pointer event past them is refused. |
| `CELL_MAX` | 1024 pixels, a character cell's width or height | The grid or the placement is refused. |
| A row's cells | at most the screen's columns: fewer on a line of the scrollback, trimmed of its empty end | The row is refused. |
| Row's tables | as many links and sized runs as the row has cells, and one style more, for the fill | The row is refused. |
| A row's order | one entry for each column the row shows on the screen, half the screen's on a double-size row, as a permutation of those columns | The row is refused. |
| A sized run's keys | 1 to 49 columns, a row below its scale, and OSC 66's keys in their ranges, as vtium-term keeps them | The row is refused. |
| `ARENA_BYTES_PER_CELL` | 129 bytes of clusters for each cell: the longest cluster vtium-term keeps, 32 codepoints of 4 bytes and a length byte, in every cell, as a trimmed or rewrapped row of the scrollback can hold | The row is refused. |
| `CLUSTER_MAX` | 32 codepoints in one cluster, a sized run's text included, as vtium-term keeps | The row is refused. |
| `PLACEMENTS_MAX` | 4096 placements on the screen in one frame, and as many on the rows above it, as vtium-image bounds the placements of one screen buffer | The frame is refused, and the session process writes no more. |
| `ABOVE_MAX` | 2049 rows above the screen in one frame: vtium-term asks for at most 2048, and holds one more for their ink | The frame's extras are refused, and the session process writes no more. |
| `HINTS_MAX` | 4096 labels of link hints in one frame, one for each link vtium-term's link store can hold | The frame's extras are refused, and the session process writes no more. |
| `LABEL_BYTES_MAX` | 8 letters in one label, where 4096 links take 3 | The label is refused. |
| `PICTURE_SIDE_MAX` | 65,535 pixels, a picture's side, as vtium-image bounds an image | The picture is refused. |
| `PICTURE_BYTES_MAX` | 512 MiB of pixels in one picture, which holds a picture at the default `max-graphic-size` of 10000 by 10000 | The picture is refused. |
| `CLIPBOARD_BYTES_MAX` | 512 KiB of text from one OSC 52, as vtium-term bounds it | The text is refused. |
| `FONT_NAME_BYTES_MAX` | 4096 bytes of a font's name from one OSC 50 | The text is refused. |
| `COPY_BYTES_MAX`, `ADDRESS_BYTES_MAX` | 16 MiB of copied text, of which a link's address takes at most 2083 bytes, as vtium-term bounds an OSC 8 URI | The text is refused. |
| `PASTE_BYTES_MAX` | 16 MiB of pasted text | The paste is refused. |
| `VIEW_SCROLL_MAX` | 131,072 lines in one scroll of the view, past the largest scrollback and screen | The scroll is refused. |
| `BLANK_MINUTES_MAX` | 60 minutes of blank timeout, as the Linux console caps it | The request is refused. |
| `BUTTON_MAX` | button 11 | The pointer event is refused. |

`cargo test -p vtium-session-protocol` runs the crate's tests. They send every message across a real socket pair and a real screen file, and plant each refused value in a message, a row, a placement and the palette. `tests/lines.rs` takes the screen's rows and the rows above it from vtium-term's frames. They come from every case of the conformance corpus, from streams that reach each part of a line, and from 300 streams of the grammar with a resize. Each row goes through the writer and the reader, and must come back as the parts vtium-term builds its line from. So a bound that refuses or drops what vtium-term makes fails there.

References:
- ADR-1400 D4, "One process for each session": what crosses each way, and the compositor's checks before it uses a message.
- ADR-1400 D4, "The third slice's design": the screen's memory file, one fixed-size message for each frame, and the copy before the check.
- ADR-1400 D4, the note of 2026-12-02 on what the protocol does not carry yet: the sized runs, the rows above, the link hints' labels and each row's order cross too.
- ADR-1400 D4, the note of 2026-12-02 on the protocol's bounds, and its later note: a row's arena holds at most 129 bytes for each of its cells.
- ADR-1308 D3, "The text's bound": a run's text keeps whole grapheme clusters, at most 32 codepoints.
- ADR-1513 D4: a crate comes at a seam that both ends must speak, as vtium-broker-protocol does.
