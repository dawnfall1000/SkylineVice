#ifndef PS5_WAVE64_GLSL
#define PS5_WAVE64_GLSL

#extension GL_KHR_shader_subgroup_basic : require
#extension GL_KHR_shader_subgroup_ballot : require

// Contract: 1024 x 1 x 1 workgroup with 32 full Wave32 subgroups.
// The specialization must use this virtual index for modeled local title IDs.
uint wave64LocalIndex() {
    return 32u * gl_SubgroupID + gl_SubgroupInvocationID;
}

uint wave64Lane() {
    return wave64LocalIndex() & 63u;
}

shared uint wave64HalfMasks[32];

// All invocations must reach every call in the same dynamic order. Express
// logical divergence in predicate or EXEC while keeping this call converged.
uvec2 wave64Ballot(bool predicate) {
    uint mask = subgroupBallot(predicate).x;
    if (subgroupElect())
        wave64HalfMasks[gl_SubgroupID] = mask;
    barrier();

    uint lowHalf = gl_SubgroupID & ~1u;
    uvec2 result = uvec2(wave64HalfMasks[lowHalf], wave64HalfMasks[lowHalf + 1u]);
    // Finish all reads before another invocation can start reusing the slots.
    barrier();
    return result;
}

bool wave64Contains(uvec2 mask, uint lane) {
    return (mask[lane >> 5u] & (1u << (lane & 31u))) != 0u;
}

uvec2 wave64AndSaveExec(inout uvec2 execMask, uvec2 operand, out bool scc) {
    uvec2 saved = execMask;
    execMask &= operand;
    scc = (execMask.x | execMask.y) != 0u;
    return saved;
}

uint wave64Popcount(uvec2 mask) {
    return uint(bitCount(mask.x) + bitCount(mask.y));
}

uint wave64Below(uint count) {
    // Clamp at both ends without ever shifting a 32-bit value by 32.
    return count == 0u ? 0u : (0xffffffffu >> (32u - min(count, 32u)));
}

uint wave64MbcntLo(uint mask, uint seed, uint lane) {
    return seed + uint(bitCount(mask & wave64Below(lane)));
}

uint wave64MbcntHi(uint mask, uint seed, uint lane) {
    return seed + uint(bitCount(mask & wave64Below(max(lane, 32u) - 32u)));
}

uint wave64ExclusiveRank(uvec2 mask, uint lane) {
    return wave64MbcntHi(mask.y, wave64MbcntLo(mask.x, 0u, lane), lane);
}

#endif
