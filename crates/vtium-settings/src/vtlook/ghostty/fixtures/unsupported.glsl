// Reads what vtium leaves at 0: the palette, the background, a uniform of
// its own, and a second channel, which reads black.
uniform float glowAmount;
uniform sampler2D iChannel1;

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    vec3 c = iPalette[1] + iBackgroundColor + texture(iChannel1, uv).rgb;
    fragColor = vec4(c * glowAmount, 1.0);
}
