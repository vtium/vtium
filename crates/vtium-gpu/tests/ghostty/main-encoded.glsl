// The `main()` of a translation whose output is encoded, copied with
// head.glsl from vtium-settings' `ghostty/main-encoded.glsl` at a5bf5285a.
vec3 vtium_to_encoded(vec3 l) {
    vec3 low = l * 12.92;
    vec3 high = 1.055 * pow(max(l, vec3(0.0)), vec3(1.0 / 2.4)) - 0.055;
    return mix(high, low, lessThanEqual(l, vec3(0.0031308)));
}
void main() {
    vec4 vtium_out;
    mainImage(vtium_out, gl_FragCoord.xy);
    vtium_color = vec4(vtium_to_encoded(vtium_out.rgb), vtium_out.a);
}
