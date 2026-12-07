//! Local Vulkan form of the verified **one-sample** VS 2596 / PS 2910 pair.
//! Three retail corners plus the implied fourth are a full clip-space rectangle.
//! A clipped oversized triangle has the same coverage and affine UVs (negative
//! viewport height). One-layer array view selects the engine's rounded slice.
//! PS 2910's `SampleId & 1` is zero here; `_a` has its unadjusted S# (r49-p3).
//! Keep the stock sampler, red channel, and MRTZ export. No colour output.

fn op(words: &mut Vec<u32>, opcode: u32, args: &[u32]) {
    words.push(((1 + args.len() as u32) << 16) | opcode);
    words.extend_from_slice(args);
}

pub(super) fn vertex() -> Vec<u32> {
    // gl_VertexIndex 0/1/2 selects (-1,1), (3,1), (-1,-3).
    // The corresponding (u,v) values are (0,0), (2,0), (0,2).
    let mut w = vec![0x0723_0203, 0x0001_0300, 0, 32, 0];
    let mut e = |opcode, args: &[u32]| op(&mut w, opcode, args);
    e(17, &[1]); // Shader
    e(14, &[0, 1]); // Logical GLSL450
    e(15, &[0, 22, 0x6e69_616d, 0, 10, 11, 12]); // Vertex main
    e(71, &[10, 11, 42]); // VertexIndex
    e(71, &[11, 11, 0]); // Position
    e(71, &[12, 30, 0]); // Location 0
    e(19, &[1]); // void
    e(33, &[2, 1]); // () -> void
    e(21, &[3, 32, 1]); // int
    e(20, &[4]); // bool
    e(22, &[5, 32]); // float
    e(23, &[6, 5, 2]);
    e(23, &[7, 5, 4]);
    e(32, &[8, 1, 3]); // Input int*
    e(32, &[9, 3, 7]); // Output vec4*
    e(32, &[13, 3, 6]); // Output vec2*
    e(59, &[8, 10, 1]);
    e(59, &[9, 11, 3]);
    e(59, &[13, 12, 3]);
    e(43, &[3, 14, 1]);
    e(43, &[3, 15, 2]);
    for (id, value) in [
        (16, -1.0f32),
        (17, 1.0),
        (18, 3.0),
        (19, -3.0),
        (20, 0.0),
        (21, 2.0),
    ] {
        e(43, &[5, id, value.to_bits()]);
    }
    e(54, &[1, 22, 0, 2]);
    e(248, &[23]);
    e(61, &[3, 24, 10]);
    e(170, &[4, 25, 24, 14]); // index == 1
    e(170, &[4, 26, 24, 15]); // index == 2
    e(169, &[5, 27, 25, 18, 16]);
    e(169, &[5, 28, 26, 19, 17]);
    e(80, &[7, 29, 27, 28, 20, 17]);
    e(62, &[11, 29]);
    e(169, &[5, 30, 25, 21, 20]);
    e(169, &[5, 31, 26, 21, 20]);
    e(80, &[6, 32, 30, 31]);
    e(62, &[12, 32]);
    e(253, &[]);
    e(56, &[]);
    w[3] = 33;
    w
}

pub(super) fn fragment() -> Vec<u32> {
    let mut w = vec![0x0723_0203, 0x0001_0300, 0, 24, 0];
    let mut e = |opcode, args: &[u32]| op(&mut w, opcode, args);
    e(17, &[1]); // Shader
    e(14, &[0, 1]);
    e(15, &[4, 16, 0x6e69_616d, 0, 12, 13]); // Fragment main
    e(16, &[16, 7]); // OriginUpperLeft
    e(16, &[16, 12]); // DepthReplacing (not EarlyFragmentTests)
    e(71, &[12, 30, 0]);
    e(71, &[13, 11, 22]); // FragDepth
    e(71, &[14, 34, 0]); // DescriptorSet 0
    e(71, &[14, 33, 0]); // Binding 0
    e(19, &[1]);
    e(33, &[2, 1]);
    e(22, &[3, 32]);
    e(23, &[4, 3, 2]);
    e(23, &[5, 3, 3]);
    e(23, &[6, 3, 4]);
    e(25, &[7, 3, 1, 0, 1, 0, 1, 0]); // sampled float 2D array, not MSAA
    e(27, &[8, 7]); // combined sampled image
    e(32, &[9, 1, 4]);
    e(32, &[10, 3, 3]);
    e(32, &[11, 0, 8]);
    e(59, &[9, 12, 1]);
    e(59, &[10, 13, 3]);
    e(59, &[11, 14, 0]);
    e(43, &[3, 15, 0]);
    e(54, &[1, 16, 0, 2]);
    e(248, &[17]);
    e(61, &[4, 18, 12]);
    e(81, &[3, 19, 18, 0]);
    e(81, &[3, 20, 18, 1]);
    e(80, &[5, 21, 19, 20, 15]); // uv, layer 0 of the leased slice view
    e(61, &[8, 22, 14]);
    e(87, &[6, 23, 22, 21]); // OpImageSampleImplicitLod
    e(81, &[3, 24, 23, 0]); // red (MRTZ X)
    e(62, &[13, 24]);
    e(253, &[]);
    e(56, &[]);
    w[3] = 25;
    w
}
