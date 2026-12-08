// Reads iChannel0 through the built-in functions that take a gradient or
// an offset, or gather four texels. vtium passes each to the compiler as
// written. textureGather needs GLSL 4.00 or later, so a 3.3 context
// refuses this file, as its compiler would refuse it anywhere.
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    vec4 c = textureGrad(iChannel0, uv, dFdx(uv), dFdy(uv));
    c += textureOffset(iChannel0, uv, ivec2(1, -1));
    c += textureGather(iChannel0, uv, 1);
    fragColor = vec4(c.rgb / 3.0, 1.0);
}
