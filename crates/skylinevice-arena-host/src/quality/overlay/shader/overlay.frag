#version 450
// Premultiplied-alpha egui fragment stage with output encoding for the
// swapchain format: gamma UNORM as-is (egui's native look), linear/sRGB
// targets and scRGB, or HDR10 PQ.
layout(set = 0, binding = 0) uniform sampler2D u_tex;

layout(push_constant) uniform Push {
    vec2 screen;
    uint mode;
    float scale;
} pc;

layout(location = 0) in vec2 v_uv;
layout(location = 1) in vec4 v_color;
layout(location = 0) out vec4 out_color;

vec3 srgb_to_linear(vec3 c) {
    bvec3 lo = lessThanEqual(c, vec3(0.04045));
    return mix(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, lo);
}

vec3 pq_encode(vec3 nits) {
    const float m1 = 0.1593017578125;
    const float m2 = 78.84375;
    const float c1 = 0.8359375;
    const float c2 = 18.8515625;
    const float c3 = 18.6875;
    vec3 y = pow(clamp(nits / 10000.0, 0.0, 1.0), vec3(m1));
    return pow((c1 + c2 * y) / (1.0 + c3 * y), vec3(m2));
}

void main() {
    vec4 c = v_color * texture(u_tex, v_uv);
    if (pc.mode != 0u) {
        float a = c.a;
        vec3 rgb = a > 0.0 ? c.rgb / a : vec3(0.0);
        rgb = srgb_to_linear(rgb);
        if (pc.mode == 1u) {
            rgb *= pc.scale;
        } else {
            const mat3 bt709_to_2020 = mat3(
                0.627404, 0.069097, 0.016391,
                0.329283, 0.919540, 0.088013,
                0.043313, 0.011362, 0.895595);
            rgb = pq_encode(bt709_to_2020 * rgb * pc.scale);
        }
        c = vec4(rgb * a, a);
    }
    out_color = c;
}
