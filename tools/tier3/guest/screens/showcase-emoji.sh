#!/bin/bash
# category: scripts and emoji
# vtium draws color emoji from Noto Color Emoji two cells wide. It draws
# the sequences that join several emoji into one picture as one: skin
# tones, people joined by zero-width joiners, flags and keycaps. It draws CJK and Hangul
# two cells wide, and each combining mark on its letter. This screen is a
# run view of the test cases of vtium's test repository that check them,
# each under its title in yellow.
# alt: Four test cases side by side in two columns, each under a yellow
# alt: title: letters with combining marks beside precomposed ones; CJK and
# alt: Hangul two cells each; emoji in five skin tones, families, flags and
# alt: keycaps; and samples of text in many scripts after their UTF-8
# alt: bytes, Hebrew and Arabic running right to left.

# shellcheck source=tools/tier3/guest/screens/showcase.inc
. "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/showcase.inc"
switch_font showcase-iosevka
run_view 120x27 text/combining text/cjk emoji/emoji emoji/utf-8
