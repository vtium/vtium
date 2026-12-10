// A compile error on line 3, which the driver's log names.
void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    fragColor = vec4(undefinedName);
}
