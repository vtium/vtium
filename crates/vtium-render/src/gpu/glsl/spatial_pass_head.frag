#version 300 es
// A pass of a vtlook's spatial filters before present (ADR-1304 D3): each
// pixel of a tile of an intermediate frame, which the next pass reads.
// The pass draws one quad over the whole tile, through cell.vert, with
// the display's turn in params.x for the prelude. Its input is the same
// tile of the upright frame, or of the frame the pass before drew. The
// prelude and the pass's pieces are joined between this head and
// spatial_pass_main.frag.
precision highp float;
precision highp int;

uniform highp sampler2D frame;

flat in uvec4 params;

out vec4 color;
