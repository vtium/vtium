// The previous frame's part of the spatial step's prelude, joined into a
// pass after the prelude only when the pass ends at a piece whose shader
// declares that it reads its previous frame. It declares the history that
// piece reads and the flag that says the history is empty, and reads the
// history at a place. The chain defines SPATIAL_PREV() from them before
// that piece alone and undefines it after the piece, so no other piece
// can read the history, and the macro takes no place, so the piece reads
// only the pixel it writes.
//
// vtHistory is this tile's texture of the history that the previous frame
// wrote, the size of the tile and in its upright places, as the pass's
// input is. While vtHistoryEmpty is true, on the first frame after the
// history is made and on every frame without a history, SPATIAL_PREV()
// gives the piece's own input at its pixel, as if the screen had already
// shown this frame. Both names hold a capital letter, which no parameter's
// uniform can, since a filter's and a parameter's names are lowercase.
//
// References:
// - ADR-1305 D2: SPATIAL_PREV() reads the shader's own output from the previous frame at the pixel it writes, and an empty history reads as the shader's own input.
uniform highp sampler2D vtHistory;
uniform bool vtHistoryEmpty;

// The history's pixel that holds the place `p`, read from this draw's tile
// with no filtering. A piece reads it only at the pixel it writes, which
// lies in the tile; the clamp keeps any other place in the texture.
vec4 spatial_prev(vec2 p) {
    ivec2 local = ivec2(floor(p)) - spatial_tile.xy;
    return texelFetch(vtHistory, clamp(local, ivec2(0), textureSize(vtHistory, 0) - 1), 0);
}
