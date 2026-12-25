# Many voices, one console

[Watch the four pages](160.gif) or build the player, vtium-spectrum, in [vtium-config's repository](https://github.com/vtium/vtium-config). Run it with `turn` to rotate the stone as the light crosses it.

| Grid | UTF-8 with a SAUCE comment | CP437 with iCE colors |
|---|---|---|
| 80×25 | [Page one](utf8-80-1.ans) | [Classic](cp437-80.ans) |
| 160×50 | [Page one](utf8-160-1.ans) | [Classic](cp437-160.ans) |

Use `vt art`, from [vtium-tools](https://github.com/vtium/vtium-tools), for the classic files. The UTF-8 edition uses DEC line sizes and true color. To see the same still on the console without sending the binary trailer to the screen, run `target/release/vtium-spectrum sample 160 > frame.vt` and display that local stream in a 160×50 window.
