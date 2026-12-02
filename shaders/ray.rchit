#version 460
#extension GL_EXT_ray_tracing : require
layout(location = 0) rayPayloadInEXT uint result;

void main()
{
    result = (uint(gl_InstanceCustomIndexEXT) << 16) | uint(gl_PrimitiveID);
}
