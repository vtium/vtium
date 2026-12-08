// The prelude of a shader in Ghostty's dialect, after the version line and
// the uniforms that the translation writes from its table of Ghostty's
// names. It gives the rest of Ghostty's environment: the cursor styles,
// iChannel0, the output, and the reads of iChannel0 in Ghostty's
// coordinates. The author's file follows it, unchanged, and then main().
//
// Ghostty counts places from the bottom left of the screen, and vtium's
// frames hold their top row first. So each read below flips the place it
// is given, and main() flips the pixel it hands to mainImage, and the
// author's code stays as written. The reads are functions of their own,
// and a macro of each read's name, defined after the functions, sends the
// author's calls to them. The macros are object-like, so a call with any
// number of arguments reaches the overload that matches it, as a call to
// the built-in function would. A read of any other sampler type passes
// through unchanged.
//
// References:
// - ADR-1304 D20: the prelude, the names, the flip, and each read of iChannel0.

// Ghostty's cursor styles. vtium never gives CURSORSTYLE_LOCK.
#define CURSORSTYLE_BLOCK 0
#define CURSORSTYLE_BLOCK_HOLLOW 1
#define CURSORSTYLE_BAR 2
#define CURSORSTYLE_UNDERLINE 3
#define CURSORSTYLE_LOCK 4

// The pass's input: the frame, or the previous filter's output, whose
// texture holds the frame's top row first. Each read returns linear light,
// which the texture's sRGB format decodes.
uniform sampler2D iChannel0;

// The pixel this pass writes.
out vec4 vtium_color;

// The sRGB standard's encoding, from linear light to the encoded color
// that vtium's frames hold.
vec3 vtium_to_encoded(vec3 l) {
    vec3 low = l * 12.92;
    vec3 high = 1.055 * pow(max(l, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055;
    return mix(high, low, lessThanEqual(l, vec3(0.0031308)));
}

// A texture coordinate in Ghostty's place, from the bottom, as a
// coordinate of a texture that holds its top row first.
vec2 vtium_flip(vec2 uv) {
    return vec2(uv.x, 1.0 - uv.y);
}

// texture and texture2D: the smooth read, at the flipped place.
vec4 vtium_texture(sampler2D s, vec2 uv) {
    return texture(s, vtium_flip(uv));
}
vec4 vtium_texture(sampler2D s, vec2 uv, float bias) {
    return texture(s, vtium_flip(uv), bias);
}
vec4 vtium_texture(sampler3D s, vec3 p) {
    return texture(s, p);
}
vec4 vtium_texture(sampler3D s, vec3 p, float bias) {
    return texture(s, p, bias);
}
vec4 vtium_texture(samplerCube s, vec3 p) {
    return texture(s, p);
}
vec4 vtium_texture(samplerCube s, vec3 p, float bias) {
    return texture(s, p, bias);
}
vec4 vtium_texture(sampler2DArray s, vec3 p) {
    return texture(s, p);
}
vec4 vtium_texture(sampler2DArray s, vec3 p, float bias) {
    return texture(s, p, bias);
}

// textureLod: the same smooth read at the same place. vtium's frame has
// one level, so the level is ignored.
vec4 vtium_textureLod(sampler2D s, vec2 uv, float lod) {
    return textureLod(s, vtium_flip(uv), 0.0);
}
vec4 vtium_textureLod(sampler3D s, vec3 p, float lod) {
    return textureLod(s, p, lod);
}
vec4 vtium_textureLod(samplerCube s, vec3 p, float lod) {
    return textureLod(s, p, lod);
}
vec4 vtium_textureLod(sampler2DArray s, vec3 p, float lod) {
    return textureLod(s, p, lod);
}

// texelFetch: a plain read of one pixel, its row counted from the bottom.
vec4 vtium_texelFetch(sampler2D s, ivec2 p, int lod) {
    return texelFetch(s, ivec2(p.x, textureSize(s, lod).y - 1 - p.y), lod);
}
vec4 vtium_texelFetch(sampler3D s, ivec3 p, int lod) {
    return texelFetch(s, p, lod);
}
vec4 vtium_texelFetch(sampler2DArray s, ivec3 p, int lod) {
    return texelFetch(s, p, lod);
}

#define texture vtium_texture
#define texture2D vtium_texture
#define textureLod vtium_textureLod
#define texelFetch vtium_texelFetch
