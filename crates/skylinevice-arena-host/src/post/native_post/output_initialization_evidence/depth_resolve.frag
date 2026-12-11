#version 450
#extension GL_EXT_samplerless_texture_functions : require
// The recorder proves extent, same recording generation, initialized scratch,
// finite [0,1] depth, exact viewport/scissor and single-sample full coverage.
layout(set = 0, binding = 0) uniform texture2D initializedDepth;
void main() {
    gl_FragDepth = texelFetch(initializedDepth, ivec2(gl_FragCoord.xy), 0).x;
}
