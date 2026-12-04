&[
    // RDNA2 ISA reference, VINTRP encoding (bits 31:26 = 0b110010, OP = bits 17:16).
    (Enc::VINTRP, 0, "v_interp_p1_f32"),
    (Enc::VINTRP, 1, "v_interp_p2_f32"),
    (Enc::VINTRP, 2, "v_interp_mov_f32"),
    // r31 x2: independent decode of the r30-w4 inventory (VINTRP 0/1 already above).
    (Enc::FLAT, 0xe, "flat_load_dwordx4"),
    (Enc::MIMG, 0x1, "image_load_mip"),
    (Enc::MIMG, 0x57, "image_gather4_lz_o"),
    (Enc::MIMG, 0x60, "image_get_lod"),
    (Enc::MIMG, 0xa0, "image_sample_a"),
    (Enc::MUBUF, 0x1, "buffer_load_format_xy"),
    (Enc::MUBUF, 0x3, "buffer_load_format_xyzw"),
    (Enc::MUBUF, 0x31, "buffer_atomic_cmpswap"),
    (Enc::MUBUF, 0x36, "buffer_atomic_umin"),
    (Enc::MUBUF, 0x3a, "buffer_atomic_or"),
    (Enc::SOP1, 0xa, "s_wqm_b64"),
    (Enc::SOP1, 0x1f, "s_getpc_b64"),
    (Enc::SOP1, 0x2d, "s_quadmask_b64"),
    (Enc::SOPK, 0x17, "s_waitcnt_vscnt"),
    (Enc::SOPP, 0xa, "s_barrier"),
    (Enc::VOP1, 0x42, "v_movreld_b32"),
    (Enc::VOP3, 0x347, "v_add_lshl_u32"),
    (Enc::VOPC, 0xcc, "v_cmp_gt_f16"),
    (Enc::VOPC, 0xce, "v_cmp_ge_f16"),
    (Enc::VOPC, 0xed, "v_cmp_neq_f16"),
    // r43 j2: deferred_tiled stages (RDNA2 ISA reference opcode tables; decode stopped at these words).
    (Enc::MIMG, 0x17, "image_atomic_umax"),   // ps_light_proxy_conservative 0x1458 (f05c0108)
    (Enc::VOP3, 0x156, "v_max3_u32"),         // CS_DepthProcessing 0xd0c (d5560016)
    (Enc::SOPC, 0x2, "s_cmp_gt_i32"),         // CS_ComputeShadowMaskVTableOffsets 0x5c (bf02006a)
    (Enc::DS, 0x7, "ds_min_u32"),             // CS_DepthProcessingHBO 0x1134 (d81c0000)
    (Enc::VOP2, 0x3a, "v_min_f16"),           // CS_ComputeClosestDepth 0xdc (740e0ef9)
    (Enc::SOPC, 0x12, "s_cmp_eq_u64"),        // CS_GenerateNormalConesFirstPass 0x864 (bf120806)
    (Enc::SOPC, 0x13, "s_cmp_lg_u64"),        // CS_GenerateNormalConesFirstPass 0x874 (bf13800e)
    (Enc::SOP2, 0x8, "s_max_i32"),
    (Enc::SOP2, 0x9, "s_max_u32"),            // CS_DepthProcessing 0xde4 (848a0908)
    (Enc::MUBUF, 0x35, "buffer_atomic_smin"), // ps_light_proxy_conservative 0x14a8 (e0d42000)
    (Enc::MUBUF, 0x37, "buffer_atomic_smax"), // ps_light_proxy_conservative 0x14b0 (e0dc2004)
    (Enc::VOP3, 0xe2, "v_cmp_eq_u64"),        // CS_DepthProcessing 0xeb4 (d4e20006 VOP3-form VOPC)
]
