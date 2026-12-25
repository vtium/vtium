# vtium-widgets

This crate draws menus, lists and search rows in a terminal. A tool supplies the entries, the fields to search and the action to take when a person picks an item. [The directory picker](tests/picker.rs) shows how to do all three. It searches by folder and extension.

The widgets draw into ratatui's buffer. A tool can draw its own rows in the same buffer with `paint` and use the same keyboard and mouse decoder. The backend measures cells and sets the script position with vtium-term. It reads replies and color preferences through vtium-config-terminal. Text from files passes through the same filter in vtium-settings that `vtium status` uses.

The terminal's replies are untrusted input. The crate forbids unsafe code and denies the lints that find a panic: unchecked indexing, and `unwrap`, `expect`, `panic!`, `unreachable!` and `todo!`.

| Path | What it is |
|---|---|
| `src/lib.rs` | The crate's lints and its modules. |
| `src/backend.rs` | The Backend through which ratatui draws. It writes each cell as ECMA-48 cursor positions, SGR and text into a buffer of bytes, and follows the terminal's cursor by the console's width rule, so a character that ratatui and the console measure differently never shifts the rest of its row. |
| `src/canvas.rs` | A row of styled text, writing text on a row at a column, and fitting a name, a sentence or a list of words to the room a screen has for it. At 80×25 a long name is cut in the middle with `…`, and a long path at its start. |
| `src/color.rs` | The console's sixteen colors, named by SGR so the user's palette applies, without blue or bright blue for text. The styles a span carries, and `NO_COLOR`, under which the TUI draws no color at all. |
| `src/input.rs` | The decoder of what the terminal sends: keys as a terminal of the VT100 line sends them, mouse reports, and the replies to the TUI's requests. A sequence split across reads waits for its end, and a lone ESC is told apart from the start of a reply. |
| `src/keys/` | The keys and the decoder that reads them. A key is a named key or a character with Ctrl, Alt and Shift. The decoder turns the terminal's bytes into keys, mouse reports and replies. |
| `src/paint.rs` | The shared painter writes styled runs, marks shortcut letters and clips text to the buffer. The caller supplies the styles for its own controls. Menus, list boxes and the search row use the shared styles directly. `paint/words.rs` holds the counts of hidden rows. |
| `src/menu/` | The menus as they are drawn: a menu that pulls down from its name, a submenu at the right of its item, and More's menu over the bar. It draws separators, check marks, item letters, the shortcut column, and greyed items with their reasons. A menu longer than the screen shows through a window that scrolls. `sheet.rs` draws a sheet's frame and its close mark. |
| `src/list_box/` | The list box that a line with choices opens: its rows, its highlight, its own search, and the keys that move, pick and close. A line implements `Choices` to offer one. The caller supplies the search fields and the hint shown when choices scroll. An empty field list disables search. |
| `src/search/` | The search row, its entry, pattern help and keys. `search/words.rs` holds the help text. It reads each item's fields once, when the row opens, so each key typed filters what it read. |

## Bounds

| Bound | Limit | Past it |
|---|---|---|
| `STRING_MAX` in `src/input.rs` | 4096 bytes of a DCS, OSC or APC string | The decoder drops the string |

`cargo test -p vtium-widgets` runs the tests. The [keys fuzz target](fuzz/README.md) checks the decoder on arbitrary bytes.

References:
- ADR-1206 D1: the TUI draws through ratatui's core over vtium-config's own Backend, and the console's width rule decides where the cursor goes.
- ADR-1206 D2: how the decoder tells the Esc key from the start of a reply.
- ADR-1403 D7: the sixteen colors, the shared list, and how a long name is cut at the smallest screen.
