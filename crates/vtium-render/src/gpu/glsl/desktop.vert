// The desktop context's pass of a shader in Ghostty's dialect (ADR-1304
// D20): one triangle that covers the whole frame, from three vertices and
// no attribute, so every pixel of the frame runs the fragment shader once.
// The context puts its own #version line before this text.

void main() {
    vec2 corner = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
    gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}
