#version 300 es
// A rectangle of one upright frame copied into another, pixel for pixel:
// the program an adapter draws `Gl::copy_rect` with, where its GL has no
// copy of its own. A quad is the rectangle: dst where it lands, src the
// texel of `from` under its top left.
precision highp float;
precision highp int;

uniform highp sampler2D from;

flat in ivec4 dst;
flat in uvec4 src;
flat in uvec4 params;

out vec4 color;

void main() {
    ivec2 at = ivec2(src.xy) + ivec2(gl_FragCoord.xy) - dst.xy;
    color = texelFetch(from, at, 0);
}
