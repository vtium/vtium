// A gray ramp up the screen: black at the bottom row, white at the top,
// in Ghostty's coordinates, which count from the bottom left.
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    float g = fragCoord.y / iResolution.y;
    fragColor = vec4(vec3(g), 1.0);
}
