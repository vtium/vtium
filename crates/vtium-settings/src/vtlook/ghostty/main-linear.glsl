void main() {
    vec4 vtium_out;
    mainImage(vtium_out, gl_FragCoord.xy);
    vtium_color = vtium_out;
}
