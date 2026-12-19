# Your first font set

A **frit** is a font set file. You can combine a bitmap font for text with an outline font for symbols, or add a second writing system. A **look** uses the whole set and adds a size and colors.

You'll make a set called `mine`, try it on your console, and save it for the next login. Start on [a VT running vtium](tutorial-try-vtium.md). A desktop terminal can edit the set and show a preview, but only vtium can try the look live.

## Pick a font

Run `vtium config tui` as yourself. Press `1` for **Fonts**. Press Ctrl+F and type part of a family name. Try **Cullet Mono**, an outline font, or **Terminus**, a bitmap font. Both come with vtium. Highlight the family you want and press Enter to keep the filter.

If the family is **active**, leave it active. Otherwise, press Space to activate it. You can now choose the family in a font set. For this first trial, use a font installed for everyone. A [font in your home folder](fonts.md#active-fonts) needs a system copy before you can try it.

## Build the set

1. Press `3` for **Looks**. Highlight an entry under **Font sets** and press `n`. If you highlight a look instead, `n` creates a look.
2. Press Enter on **Regular** and select your text font. Check **Bold**, **Italic**, and **Bold italic**. You can change each style or let vtium synthesize it from Regular.
3. For a second writing system, open **Scripts** and choose an active font that covers it. You can leave this step out. The fonts lower in the list supply characters missing from those above.
4. Press Enter on **Name**, type `mine`, and press Enter again. Choose **Add this font set**.

The new set appears in the list as unsaved. With `mine` highlighted, press `s` to cycle through the test cards. Check the text styles, symbols, and writing systems you use. You can compare sets by moving up or down without changing the sample.

## Try the look

1. Open the look marked **this console**. Press Enter on **Font set** and choose `mine`.
2. Press `u` on the look to try it. Look at your prompt and the menu text. Can you tell `0` from `O` and `1` from `l`?
3. Press `k` during the countdown to keep the look for this session. Any other key, or letting the timer expire, restores the previous look.

## Save for the next login

Press Ctrl+S to review your changes. Check that the review includes `mine` and the look that uses it. Press Ctrl+S again to save. Enter your password if sudo asks. If the console starts a trial of the saved configuration, press `k` to confirm it before the countdown ends.

After a successful save, vtium keeps the set in `/etc/vtium/fonts/mine.vtfrit`. The look's section in `/etc/vtium/vtium.conf` contains `font-name = mine`. The next time you log in on that console, the look still uses your set.

To try another combination, open the look and press `e` for **Edit set**. See [Change the configuration](change-the-configuration.md) for how to edit a shared set.
