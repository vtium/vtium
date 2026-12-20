# Your first font set

You'll combine fonts into a set named `mine`, try the result on your console, and save it for the next login. A **font set** assigns a font to each role. For example, you can use bitmap Terminus for regular text and an outline font for symbols. A **look** applies the whole set at the size and colors you choose.

Start on [a VT running vtium](tutorial-try-vtium.md). A desktop terminal can edit the set and show a preview. You need a vtium console for the live trial.

## Pick a font

Run `vtium config tui` as yourself. Press `1` for **Fonts**. Press Ctrl+F and type `Terminus`, then Enter to keep the filter. Terminus and Cullet Mono both come with vtium.

![The same characters in four fonts. Compare the sharp edges of Terminus with the smoother outlines in JetBrains Mono.](showcase/fonts.png)

Highlight **Terminus**. If the family is already **active**, you're ready. Otherwise, press Space to activate it. Press `s` to switch between a sample of terminal text and characters specific to the family.

To add another writing system, find and activate a second font now. For example, try [Noto Sans Arabic](fonts-for-scripts.md) if it's installed. A [font in your home folder](fonts.md#active-fonts) needs a system copy before you can try it.

## Build the set

1. Press `3` for **Looks**. Highlight an entry under **Font sets** and press `n`. If you highlight a look instead, `n` creates a look.
2. Press Enter on **Regular** and select **Terminus**. Check **Bold**, **Italic**, and **Bold italic**. You can change each style or let vtium synthesize it from Regular.
3. For a second writing system, open **Scripts** and choose an active font that covers it. You can leave this step out. You can also choose a font for **Symbols and icons** or **Emoji**.
4. Press Enter on **Name**, type `mine`, and press Enter again. Choose **Add this font set**.

The new set appears in the list as unsaved. With `mine` highlighted, press `s` to cycle through the test cards. Check the text styles, symbols, and writing systems you use. You can compare sets by moving up or down without changing the sample.

## Try the look

1. Return to the list of looks and open the one marked **this console**. Press Enter on **Font set** and choose `mine`.
2. Press `u` on the look to try it. Look at your prompt and the menu text. Can you tell `0` from `O` and `1` from `l`?
3. Press `k` during the countdown to keep the look for this session. Any other key, or letting the timer expire, restores the previous look.

![In this example the look is called big. The message under the list reminds you to press k to keep the trial.](figures/howto-use-look.png)

## Save for the next login

Press Ctrl+S to review your changes. Check that the review includes `mine` and the look that uses it. Press Ctrl+S again to save. Enter your password if sudo asks. If the console starts a trial of the saved configuration, press `k` to confirm it before the countdown ends.

The saved set is a text file called a **frit**. You'll find yours in `/etc/vtium/fonts/mine.vtfrit`. The look's section in `/etc/vtium/vtium.conf` contains `font-name = mine`. The next time you log in on that console, the look still uses your set.

To try another combination, open the look and press `e` for **Edit set**. See [Change the configuration](change-the-configuration.md) for how to edit a shared set.
