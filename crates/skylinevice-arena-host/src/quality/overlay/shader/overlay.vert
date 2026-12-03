#version 450
// SkylineVice overlay vertex stage. egui vertices are physical pixels with a
// premultiplied RGBA8 colour (red in the low byte, R8G8B8A8_UNORM).
layout(location = 0) in vec2 in_pos;
layout(location = 1) in vec2 in_uv;
layout(location = 2) in vec4 in_color;

layout(push_constant) uniform Push {
    vec2 screen;   // swapchain extent in pixels
    uint mode;     // 0 gamma/direct, 1 linear (scale), 2 PQ (scale = paper white nits)
    float scale;
} pc;

layout(location = 0) out vec2 v_uv;
layout(location = 1) out vec4 v_color;

void main() {
    v_uv = in_uv;
    v_color = in_color;
    gl_Position = vec4(in_pos / pc.screen * 2.0 - 1.0, 0.0, 1.0);
}
