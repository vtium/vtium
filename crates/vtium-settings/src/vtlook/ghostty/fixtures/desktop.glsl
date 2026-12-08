// What desktop GLSL accepts and GLSL ES 3.00 refuses: int literals where
// a float is needed, a {} initializer, and mod() of a float and an int.
// It also reads iChannel0 through texture, textureLod and texelFetch, and
// through a helper that takes a sampler.
const vec3 weights[2] = { vec3(0.5), vec3(0.25) };

vec4 sharp(sampler2D t, vec2 uv) {
    return texture(t, uv) + textureLod(t, uv, 2.0) * 0;
}

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    float stripe = mod(fragCoord.x, 3);
    vec4 c = sharp(iChannel0, uv) * weights[0].x * 2;
    c += texelFetch(iChannel0, ivec2(fragCoord), 0) * weights[1].x;
    c += texture(iChannel0, uv, 0.0) * 0;
    fragColor = vec4(c.rgb * (stripe < 1 ? 0.75 : 1), 1);
}
