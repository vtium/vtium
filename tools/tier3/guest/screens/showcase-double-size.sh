#!/bin/bash
# category: text and fonts
# hero: yes
# vtium draws lines of double size when a program asks for them with ESC #
# 3 to 6. A line twice as wide holds half as many characters, and a line
# twice as tall takes two rows, one for each half. vtium's font helper
# renders each doubled character of Iosevka Term from its outline at twice
# its size, so the large letters stay as smooth as the small ones. This
# screen is the test case of vtium's test repository that checks them. It
# runs alone, because a line of double size takes its whole row.
# alt: A test case under a yellow title: lines of text twice as wide, a
# alt: line twice as tall over two rows, rulers of digits and rows of E
# alt: twice as wide over the same at normal size and ending in the same
# alt: column, an X at the screen's right edge, and the line sizes as
# alt: vttest draws them.

# shellcheck source=tools/tier3/guest/screens/showcase.inc
. "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/showcase.inc"
switch_font showcase-iosevka
run_view 120x27 screen/double-size
