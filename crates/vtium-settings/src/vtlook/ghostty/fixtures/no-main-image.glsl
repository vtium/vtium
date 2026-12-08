// A shader in vtium's own dialect saved as .glsl: it defines apply, not
// Ghostty's mainImage, so it does not compile.
vec4 apply(vec2 at) {
    return vec4(at, 0.0, 1.0);
}
