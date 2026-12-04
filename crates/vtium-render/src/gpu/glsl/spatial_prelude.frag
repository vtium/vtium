// The spatial step's prelude, joined into each pass of a vtlook's spatial
// filters after the pass's head and before its pieces: into present, and
// into each pass that draws an intermediate frame before it. It defines
// what every piece reads besides its own parameters: the frame's size,
// the display's turn, the panel's own pixel for a place, the two
// conversions between encoded color and linear light, and the pass's
// input, read pixel by pixel or smoothly.
//
// A place is in pixels of the upright frame, counted from its top left
// corner, x to the right and y down, and a pixel's place is its center:
// the pixel in column 3 of row 5 lies at (3.5, 5.5). present_head.frag's
// texel() already turns gl_FragCoord into the upright frame's texel, with
// row 0 at the top, so no piece turns or flips a place itself.
//
// References:
// - ADR-1304 D3: the prelude, SPATIAL_SIZE, SPATIAL_TURN and SPATIAL_PANEL.
// - ADR-1304 D15: SPATIAL_TURN and SPATIAL_PANEL, so a mask follows the panel's subpixel columns.
// - ADR-1304 D17: places from the top left at a pixel's center, encoded color, vtToLinear and vtToEncoded.
// - ADR-1304 D18: the smooth read through the GPU's linear filter.
#define SPATIAL_STEP

// The tile this draw reads, by the place of its top left pixel in the
// upright frame, then the upright frame's width and height.
uniform ivec4 spatial_tile;

#define SPATIAL_SIZE vec2(spatial_tile.zw)
// params.x is the turn's code: 0 upright, 1 a quarter clockwise, 2 a
// half, 3 a quarter anticlockwise.
#define SPATIAL_TURN (int(params.x) * 90)

// The panel's own pixel for the place `at` of the upright frame, turned
// as present turns the frame onto the display.
vec2 spatial_panel(vec2 at) {
    vec2 s = SPATIAL_SIZE;
    if (params.x == 1u) {
        return vec2(s.y - at.y, at.x);
    } else if (params.x == 2u) {
        return s - at;
    } else if (params.x == 3u) {
        return vec2(at.y, s.x - at.x);
    }
    return at;
}
#define SPATIAL_PANEL(at) spatial_panel(at)

// The sRGB standard's two functions, from the encoded color the frame
// holds to linear light and back.
vec3 vtToLinear(vec3 c) {
    vec3 low = c / 12.92;
    vec3 high = pow((max(c, vec3(0.0)) + 0.055) / 1.055, vec3(2.4));
    return mix(high, low, lessThanEqual(c, vec3(0.04045)));
}

vec3 vtToEncoded(vec3 l) {
    vec3 low = l * 12.92;
    vec3 high = 1.055 * pow(max(l, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055;
    return mix(high, low, lessThanEqual(l, vec3(0.0031308)));
}

// The pixel of this pass's input that holds the place `p`, read from
// this draw's tile with no filtering. The input is the upright frame for
// the first pass, and the intermediate frame the pass before drew for
// each later one, tiled alike. A place past the tile's edge takes the
// nearest pixel at that edge; the tiles' overlap holds the neighbours
// past an edge between two tiles.
vec4 spatial_frame(vec2 p) {
    ivec2 local = ivec2(floor(p)) - spatial_tile.xy;
    return texelFetch(frame, clamp(local, ivec2(0), textureSize(frame, 0) - 1), 0);
}

// This pass's input at the place `p`, blended by the GPU's linear filter
// from the four pixels whose centers surround it. A pass whose first
// piece reads smoothly samples its input with GL_LINEAR, clamped to the
// tile's edge, which spatial_frame's texelFetch ignores. The piece's own
// SPATIAL_SMOOTH clamps `p` first, so the blend stays within its reach.
vec4 spatial_smooth(vec2 p) {
    return texture(frame, (p - vec2(spatial_tile.xy)) / vec2(textureSize(frame, 0)));
}
