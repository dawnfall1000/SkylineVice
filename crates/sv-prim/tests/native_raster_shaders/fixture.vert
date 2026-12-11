#version 450

layout(location = 0) in vec3 position;
layout(location = 1) in vec2 uv;
layout(location = 0) out vec2 tex_coord;

layout(set = 0, binding = 0, std140) uniform Camera {
    mat4 view_projection;
} camera;
layout(push_constant) uniform Model {
    mat4 model;
} object;

void main() {
    tex_coord = uv;
    gl_Position = camera.view_projection * object.model * vec4(position, 1.0);
}
