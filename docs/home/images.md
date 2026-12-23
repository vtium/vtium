# Inline images

A file manager can preview a photograph next to its filename. A plotting tool can put a graph directly below the command that produced it. Both work on a Linux virtual terminal without a desktop.

![A console screen with two pictures side by side under short captions: the Mandelbrot set, black, edged in white, gold and sky blue on deep blue, and an orange sphere lit from the upper left over a background that fades from violet to teal.](../showcase/pictures.png)

The application must send the image using a protocol vtium supports. You can use sixel, the kitty graphics protocol, or iTerm2 inline images. Images scroll with their lines of text. Kitty graphics also supports animation and Unicode placeholders. See [Image examples](../showcase/pictures.md).

The `vtium` and `vtium-git` packages include image support. The smallest build, minspec, omits it. A [sandboxed helper](security-and-system.md#helpers-in-a-sandbox) decodes images separately from the terminal. See [Image protocols](../features.md#images) for details.
