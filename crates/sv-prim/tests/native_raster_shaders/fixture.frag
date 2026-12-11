#version 450

layout(location = 0) in vec2 tex_coord;
layout(set = 0, binding = 1) uniform sampler2D albedo;
layout(location = 0) out vec4 rgba;

void main() {
    rgba = texture(albedo, tex_coord);
}
