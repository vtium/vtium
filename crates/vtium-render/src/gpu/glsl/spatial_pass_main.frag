
// The tile's pixel this fragment writes: the frame's tiles keep row 0 of
// the upright frame at the first row in memory, which gl_FragCoord counts
// from, so the fragment's place is the tile's texel with no flip.
void main() {
    color = spatial_step(ivec2(gl_FragCoord.xy));
}
