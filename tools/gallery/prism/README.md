# VTium Prism

![A swinging glass gem beside the VTium name](preview.gif)

See [Spectrum](spectrum/) for the multilingual edition and its standalone player.

The two ANSI files show the same frame at 80×25 and 160×50. A SAUCE record names the grid. [`vt art`](../../../docs/ansi-art.md), from [vtium-tools](https://github.com/vtium/vtium-tools), reads the CP437 half blocks and 24-bit colors. Run the commands on this page from the root of the checkout.

```sh
vt art tools/gallery/prism/80.ans tools/gallery/prism/160.ans
```

## Play the animation

Use a UTF-8 terminal with true color and at least 80 columns and 25 rows. Choose 160 for a window with at least 160 columns and 50 rows. Playback draws over the grid from the upper left for about four seconds. The player runs only when you ask for it. It leaves the help screen unchanged.

```sh
mkdir -p target
rustc --edition=2024 -O tools/gallery/prism/prism.rs -o target/prism
target/prism play 80
```

The player sends one upper half block per cell. The foreground colors the top half and the background colors the bottom half. A font that leaves space above or below the block can produce horizontal lines.

## Rebuild the pictures

The gem comes from [Ray’s pendant scene](https://github.com/aaronsb/ray/blob/6c06a0fded81bb579ca5b0dfa98e2d20be376749/docs/media/pendant.gif) under the [MIT license](LICENSE.ray). The source GIF has SHA-256 `5811379f3c852c8a7dd9b5b19555f65cd14838a65a4c35ea2c1beacb353fdb25`. Set `RAY` to the path of your Ray checkout. FFmpeg takes every other frame and crops the gem to make 49 frames of 84×70 RGB pixels.

```sh
cd tools/gallery/prism
ffmpeg -nostdin -loglevel error -i "$RAY/docs/media/pendant.gif" \
  -vf "select='not(mod(n,2))',crop=240:200:360:130,scale=84:70:flags=area" \
  -fps_mode passthrough -pix_fmt rgb24 -f rawvideo -y pendant.rgb
rustc --edition=2024 -O prism.rs -o ../../../target/prism
for width in 80 160; do
  ../../../target/prism still "$width" > "$width.ans"
done
../../../target/prism rgb 160 | ffmpeg -nostdin -loglevel error \
  -f rawvideo -pix_fmt rgb24 -video_size 160x100 -framerate 25/2 -i - \
  -filter_complex "split[a][b];[a]palettegen=stats_mode=full:reserve_transparent=0[p];[b]scale=800:500:flags=neighbor[s];[s][p]paletteuse=dither=none" -y preview.gif
```

The player draws the lettering, the highlights and the background in Rust. The GIF uses a reduced palette. Each ANSI still uses the colors from the fifth frame.
