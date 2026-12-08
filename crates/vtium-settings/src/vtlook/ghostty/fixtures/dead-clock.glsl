// Names iTime only in a branch the preprocessor removes, so its linked
// program does not read the time.
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
#if 0
    fragColor = vec4(sin(iTime));
#else
    fragColor = vec4(fragCoord / iResolution.xy, 0.0, 1.0);
#endif
}
