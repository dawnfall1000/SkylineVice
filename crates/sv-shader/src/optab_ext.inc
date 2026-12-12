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
    // r44 k1: decode-span gaps over the r43 3,625-stage inventory. Names and opcodes from the gfx1013 public
    // forms (external/AnyPS5/tools/gfx1013_isa_forms.txt, AMD RDNA1/RDNA2 XML + LLVM gfx1013, MIT) unless noted;
    // `_a` MIMG rows (opcode | 0x80 adjust) as the existing 0xa0 row. Comment: stages reaching the row, first
    // stage, pc, word. Every row is reachable code in at least one stage; none is guessed.
    (Enc::DS, 0x8, "ds_max_u32"),                         // 99 stages, 5-33 0x378 (d8202400)
    (Enc::DS, 0xf, "ds_write2st64_b32"),                  // 129 stages, 5-33 0x150 (d83c0400)
    (Enc::DS, 0x1f, "ds_write_b16"),                      // 21 stages, 5-222 0x48 (d87c0000)
    (Enc::DS, 0x30, "ds_cmpst_rtn_b32"),                  // 1 stages, 5-2848 0x5c0 (d8c00038)
    (Enc::DS, 0x38, "ds_read2st64_b32"),                  // 67 stages, 5-33 0x388 (d8e00604)
    (Enc::DS, 0x4e, "ds_write2_b64"),                     // 253 stages, 5-10 0x738 (d9380100)
    (Enc::DS, 0x76, "ds_read_b64"),                       // 187 stages, 5-10 0x7cc (d9d80030)
    (Enc::DS, 0x77, "ds_read2_b64"),                      // 613 stages, 5-10 0x79c (d9dc0100)
    (Enc::DS, 0xa6, "ds_read_u16_d16"),                   // 37 stages, 5-222 0x1b4 (da980000)
    (Enc::DS, 0xa7, "ds_read_u16_d16_hi"),                // 22 stages, 5-222 0x23c (da9c0040)
    (Enc::DS, 0xb3, "ds_bpermute_b32"),                   // 122 stages, 5-830 0x348 (dacc0000)
    (Enc::DS, 0xde, "ds_write_b96"),                      // 19 stages, 5-155 0x40 (db780000)
    (Enc::DS, 0xdf, "ds_write_b128"),                     // 1004 stages, 5-23 0x22cc (db7c0000)
    (Enc::DS, 0xfe, "ds_read_b96"),                       // 46 stages, 5-31 0x328 (dbf80000)
    (Enc::DS, 0xff, "ds_read_b128"),                      // 285 stages, 5-10 0x2454 (dbfc0040)
    (Enc::FLAT, 0x1c, "flat_store_dword"),                // 225 stages, 5-477 0x72c (dc700000)
    (Enc::MIMG, 0x11, "image_atomic_add"),                // 10 stages, 5-556 0x230 (f0440110)
    (Enc::MIMG, 0x15, "image_atomic_umin"),               // 14 stages, 1-79 0x134 (f0540108)
    (Enc::MIMG, 0x23, "image_sample_d_cl"),               // PS3339 270C (f08c0f0c)
    (Enc::MIMG, 0x22, "image_sample_d"),                  // 45 stages, 1-6834 0x1bc8 (f088070c)
    (Enc::MIMG, 0x44, "image_gather4_l"),                 // 14 stages, 5-656 0xe9c (f1100108)
    (Enc::MIMG, 0x54, "image_gather4_l_o"),               // 42 stages, 5-656 0xf04 (f150010a)
    (Enc::MIMG, 0xa5, "image_sample_b_a"),                // 51 stages, 1-9 0xd4 (f0940309) (AnyPS5 image table; not in the public forms)
    (Enc::MIMG, 0xb0, "image_sample_o_a"),                // 18 stages, 1-348 0xac (f0c0070b) (AnyPS5 image table; not in the public forms)
    (Enc::MIMG, 0xe7, "image_bvh64_intersect_ray"),       // 50 stages, 5-501 0x698 (f19c9f07)
    (Enc::MTBUF, 0x0, "tbuffer_load_format_x"),           // tessellation, 5-2309 0x48c (e9c01000)
    (Enc::MTBUF, 0x2, "tbuffer_load_format_xyz"),         // 37 stages, 0-18 0x288 (e9921000)
    (Enc::MTBUF, 0x3, "tbuffer_load_format_xyzw"),        // 158 stages, 0-18 0x2d8 (e9c31000)
    (Enc::MUBUF, 0x5, "buffer_store_format_xy"),          // 20 stages, 5-539 0x804 (e0142000)
    (Enc::MUBUF, 0x7, "buffer_store_format_xyzw"),        // 46 stages, 5-47 0x3a0 (e01c0000)
    (Enc::MUBUF, 0x8, "buffer_load_ubyte"),               // 27 stages, 5-389 0x800 (e0201000)
    (Enc::MUBUF, 0x9, "buffer_load_sbyte"),               // 0-5468 0xfc8 (e0242024)
    (Enc::MUBUF, 0x26, "buffer_load_format_d16_hi_x"),    // 238 stages, 5-183 0x74 (e0982000)
    (Enc::MUBUF, 0x27, "buffer_store_format_d16_hi_x"),   // 120 stages, 5-180 0x108 (e09c2000)
    (Enc::MUBUF, 0x30, "buffer_atomic_swap"),             // 1 stages, 5-827 0xac (e0c01000)
    (Enc::MUBUF, 0x33, "buffer_atomic_sub"),              // 3 stages, 5-380 0x18a8 (e0cc2000)
    (Enc::MUBUF, 0x38, "buffer_atomic_umax"),             // 40 stages, 5-43 0x284 (e0e02000)
    (Enc::MUBUF, 0x39, "buffer_atomic_and"),              // 3 stages, 5-2846 0x7c (e0e46000)
    (Enc::MUBUF, 0x80, "buffer_load_format_d16_x"),       // 371 stages, 5-182 0x80 (e2002000)
    (Enc::MUBUF, 0x83, "buffer_load_format_d16_xyzw"),    // 100 stages, 5-170 0x70 (e20c2000)
    (Enc::MUBUF, 0x84, "buffer_store_format_d16_x"),      // 236 stages, 5-180 0x100 (e2102000)
    (Enc::MUBUF, 0x87, "buffer_store_format_d16_xyzw"),   // 46 stages, 5-170 0x7c (e21c2000)
    (Enc::SOP1, 0x9, "s_wqm_b32"),                        // 302 stages, 1-269 0x30 (befe097e)
    (Enc::SOP1, 0x14, "s_ff1_i32_b64"),                   // 789 stages, 5-381 0x1e78 (beeb146a)
    (Enc::SOP1, 0x15, "s_flbit_i32_b32"),                 // 90 stages, 1-613 0x1654 (beeb1506)
    (Enc::SOP1, 0x20, "s_setpc_b64"),
    (Enc::SOP1, 0x21, "s_swappc_b64"),                    // 83 stages, 5-112 0x150 (befd210e)
    (Enc::SOP1, 0x2c, "s_quadmask_b32"),                  // 8 stages, 1-609 0x1c10 (beea2c6a)
    (Enc::SOP1, 0x34, "s_abs_i32"),                       // 10 stages, 5-557 0x64 (be8a3400)
    (Enc::SOP1, 0x3b, "s_bitreplicate_b64_b32"),          // 41 stages, 5-6 0x1e8 (befe3bff)
    (Enc::SOP1, 0x44, "s_andn1_saveexec_b32"),            // 464 stages, 5-69 0x790 (beea4406)
    (Enc::SOP2, 0x22, "s_ashr_i32"),                      // 146 stages, 5-132 0x34 (9100836a)
    (Enc::SOP2, 0x28, "s_bfe_i32"),                       // 4 stages, 5-656 0x1cc (9406ff6a)
    (Enc::SOP2, 0x30, "s_lshl3_add_u32"),                 // 391 stages, 5-2692 0x38 (986a8406)
    (Enc::SOP2, 0x33, "s_pack_lh_b32_b16"),               // 12 stages, 5-384 0x988 (99ea6b0b)
    (Enc::SOP2, 0x34, "s_pack_hh_b32_b16"),               // 1 stages, 5-2907 0x38 (9a0f0880)
    (Enc::SOPC, 0x3, "s_cmp_ge_i32"),                     // 70 stages, 5-2691 0x74 (bf038608)
    (Enc::SOPC, 0xc, "s_bitcmp0_b32"),                    // standard_vehicle_2lyr 0-5276 0x94 (bf0c8d5a)
    (Enc::SOPK, 0x6, "s_cmpk_ge_i32"),                    // 28 stages, 1-287 0x96b8 (b36101ff)
    (Enc::SOPK, 0x9, "s_cmpk_eq_u32"),                    // 1 stages, 5-2910 0xc8 (b49c007f)
    (Enc::SOPK, 0xc, "s_cmpk_ge_u32"),                    // 16 stages, 5-828 0x188 (b623060b)
    (Enc::SOPK, 0xd, "s_cmpk_lt_u32"),                    // 260 stages, 1-302 0x70 (b6820400)
    (Enc::SOPK, 0xe, "s_cmpk_le_u32"),                    // 191 stages, 5-828 0x194 (b7230622)
    (Enc::SOPK, 0x13, "s_setreg_b32"),                    // 47 stages, 5-477 0x24 (b9e0f814)
    (Enc::SOPP, 0xe, "s_sleep"),                          // 7 stages, 1-6359 0x228 (bf8e0000)
    (Enc::SOPP, 0x17, "s_cbranch_cdbgsys"),               // 78 stages, 0-18 0x18c (bf97021d)
    (Enc::SOPP, 0x19, "s_cbranch_cdbgsys_or_user"),       // 32 stages, 5-285 0x8 (bf99011e)
    (Enc::SOPP, 0x1f, "s_code_end"),                      // 88 stages, 5-112 0x154 (bf9f0000)
    (Enc::VOP1, 0xc, "v_cvt_rpi_i32_f32"),                // 4 stages, 5-293 0x80 (7e041900)
    (Enc::VOP1, 0x37, "v_not_b32"),                       // 113 stages, 1-17 0x810 (7e066f02)
    (Enc::VOP1, 0x38, "v_bfrev_b32"),                     // 69 stages, 5-10 0x5c (7e087100)
    (Enc::VOP1, 0x39, "v_ffbh_u32"),                      // 42 stages, 0-4 0xc70 (7e0c730c)
    (Enc::VOP1, 0x52, "v_cvt_u16_f16"),                   // 8 stages, 5-180 0xd0 (7e08a504)
    (Enc::VOP1, 0x55, "v_sqrt_f16"),                      // 13 stages, 5-173 0x7c (7e00ab00)
    (Enc::VOP1, 0x56, "v_rsq_f16"),                       // 50 stages, 1-9 0x348 (7e0aad05)
    (Enc::VOP1, 0x58, "v_exp_f16"),                       // 12 stages, 5-172 0x94 (7e00b0f9)
    (Enc::VOP1, 0x60, "v_sin_f16"),                       // 2 stages, 5-185 0x538 (7e12c109)
    (Enc::VOP1, 0x61, "v_cos_f16"),                       // 2 stages, 5-185 0x530 (7e12c2f9)
    (Enc::VOP2, 0x2a, "v_subrev_co_ci_u32"),              // 3 stages, 0-6763 0xec (54040480)
    (Enc::VOP2, 0x33, "v_sub_f16"),                       // 45 stages, 1-9 0x220 (660a14f0)
    (Enc::VOP2, 0x39, "v_max_f16"),                       // 40 stages, 5-6 0x520 (720204f9)
    (Enc::VOP2, 0x3c, "v_pk_fmac_f16"),                   // 11 stages, 1-9 0xb2c (78181503)
    (Enc::VOP3, 0xe5, "v_cmp_ne_u64"),                    // 50 stages, 1-10 0xa7c (d4e50018)
    (Enc::VOP3, 0xf5, "v_cmpx_ne_u64"),                   // 1 stages, 5-2986 0xf8 (d4f5007e)
    (Enc::VOP3, 0x12f, "v_cvt_pkrtz_f16_f32"),            // 443 stages, 1-6100 0x10b8 (d52f0001)
    (Enc::VOP3, 0x14e, "v_alignbit_b32"),                 // 275 stages, 5-224 0xa1c (d54e0004)
    (Enc::VOP3, 0x14f, "v_alignbyte_b32"),                // 80 stages, 5-2557 0x196c (d54f000f)
    (Enc::VOP3, 0x159, "v_med3_u32"),                     // 227 stages, 5-477 0x714 (d5590007)
    (Enc::VOP3, 0x15d, "v_sad_u32"),                      // 4 stages, 0-6739 0x14 (d55d0005)
    (Enc::VOP3, 0x16c, "v_mul_hi_i32"),                   // 5 stages, 5-361 0x84 (d56c0007)
    (Enc::VOP3, 0x176, "v_mad_u64_u32"),                  // gfx1013 VOP3B; ShallowWaterSim 5-1400/1401 (literal form)
    (Enc::VOP3, 0x178, "v_xor3_b32"),                     // 84 stages, 5-384 0x198 (d5780009)
    (Enc::VOP3, 0x300, "v_lshrrev_b64"),                  // 32 stages, 5-1132 0x12bc (d7000000)
    (Enc::VOP3, 0x303, "v_add_nc_u16"),                   // 1 stages, 5-182 0x10c (d7030000)
    (Enc::VOP3, 0x307, "v_lshrrev_b16"),                  // 3 stages, 5-182 0x90 (d7074002)
    (Enc::VOP3, 0x311, "v_pack_b32_f16"),                 // 25 stages, 5-225 0x104 (d7111802)
    (Enc::VOP3, 0x342, "v_interp_p1ll_f16"),              // 105 stages, 1-2876 0x24 (d742000c)
    (Enc::VOP3, 0x354, "v_max3_f16"),                     // 4 stages, 5-2644 0x18c (d7542000)
    (Enc::VOP3, 0x357, "v_med3_f16"),                     // 18 stages, 5-23 0x810 (d7571024)
    (Enc::VOP3, 0x35a, "v_interp_p2_f16"),                // 105 stages, 1-2876 0x54 (d75a0012)
    (Enc::VOP3, 0x363, "v_bfm_b32"),                      // 19 stages, 5-185 0x3e0 (d763000b)
    (Enc::VOP3, 0x365, "v_mbcnt_lo_u32_b32"),             // 283 stages, 0-18 0x48 (d7650000)
    (Enc::VOP3, 0x366, "v_mbcnt_hi_u32_b32"),             // 221 stages, 0-18 0x58 (d7660000)
    (Enc::VOP3, 0x369, "v_cvt_pknorm_u16_f32"),           // 13 stages, 1-307 0x2e0 (d7690000)
    (Enc::VOP3, 0x36a, "v_cvt_pk_u16_u32"),               // 12 stages, 1-6030 0x2e8 (d76a0001)
    (Enc::VOP3P, 0x2, "v_pk_add_i16"),                    // 225 stages, 5-477 0x720 (cc024009)
    (Enc::VOP3P, 0x3, "v_pk_sub_i16"),                    // 75 stages, 5-477 0x830 (cc034009)
    (Enc::VOP3P, 0x4, "v_pk_lshlrev_b16"),                // 1 stages, 5-180 0xec (cc044000)
    (Enc::VOP3P, 0xe, "v_pk_fma_f16"),                    // 658 stages, 5-6 0x368 (cc0e4011)
    (Enc::VOP3P, 0x0, "v_pk_mad_i16"),                            // r52 v2: documented RDNA2 VOP3P row (contiguous with the observed 0x2..0x4, 0xe..0x12); no inventory stage yet
    (Enc::VOP3P, 0x1, "v_pk_mul_lo_u16"),                         // r52 v2: documented RDNA2 VOP3P row (contiguous with the observed 0x2..0x4, 0xe..0x12); no inventory stage yet
    (Enc::VOP3P, 0x5, "v_pk_lshrrev_b16"),                        // r52 v2: documented RDNA2 VOP3P row (contiguous with the observed 0x2..0x4, 0xe..0x12); no inventory stage yet
    (Enc::VOP3P, 0x6, "v_pk_ashrrev_i16"),                        // r52 v2: documented RDNA2 VOP3P row (contiguous with the observed 0x2..0x4, 0xe..0x12); no inventory stage yet
    (Enc::VOP3P, 0x7, "v_pk_max_i16"),                            // r52 v2: documented RDNA2 VOP3P row (contiguous with the observed 0x2..0x4, 0xe..0x12); no inventory stage yet
    (Enc::VOP3P, 0x8, "v_pk_min_i16"),                            // r52 v2: documented RDNA2 VOP3P row (contiguous with the observed 0x2..0x4, 0xe..0x12); no inventory stage yet
    (Enc::VOP3P, 0x9, "v_pk_mad_u16"),                            // r52 v2: documented RDNA2 VOP3P row (contiguous with the observed 0x2..0x4, 0xe..0x12); no inventory stage yet
    (Enc::VOP3P, 0xa, "v_pk_add_u16"),                            // r52 v2: documented RDNA2 VOP3P row (contiguous with the observed 0x2..0x4, 0xe..0x12); no inventory stage yet
    (Enc::VOP3P, 0xb, "v_pk_sub_u16"),                            // r52 v2: documented RDNA2 VOP3P row (contiguous with the observed 0x2..0x4, 0xe..0x12); no inventory stage yet
    (Enc::VOP3P, 0xc, "v_pk_max_u16"),                            // r52 v2: documented RDNA2 VOP3P row (contiguous with the observed 0x2..0x4, 0xe..0x12); no inventory stage yet
    (Enc::VOP3P, 0xd, "v_pk_min_u16"),                            // r52 v2: documented RDNA2 VOP3P row (contiguous with the observed 0x2..0x4, 0xe..0x12); no inventory stage yet
    (Enc::VOP3P, 0x10, "v_pk_mul_f16"),                   // 170 stages, 5-6 0x344 (cc104011)
    (Enc::VOP3P, 0x11, "v_pk_min_f16"),                   // 36 stages, 5-175 0x7c (cc114000)
    (Enc::VOP3P, 0x12, "v_pk_max_f16"),                   // 45 stages, 5-59 0x165c (cc12c027)
    (Enc::VOPC, 0x8, "v_cmp_u_f32"),                      // 410 stages, 5-380 0x100 (7c100904)
    (Enc::VOPC, 0x96, "v_cmpx_ge_i32"),                   // 13 stages, 0-19 0xe20 (7d2c4288)
    (Enc::VOPC, 0x98, "v_cmpx_class_f32"),                // 67 stages, 5-409 0x1a44 (7d3106f9)
    (Enc::VOPC, 0x99, "v_cmpx_lt_i16"),                   // 150 stages, 5-477 0x6e8 (7d3270f9)
    (Enc::VOPC, 0xca, "v_cmp_eq_f16"),                    // 68 stages, 1-9 0x208 (7d940af9)
    (Enc::VOPC, 0xcb, "v_cmp_le_f16"),                    // 29 stages, 5-59 0x7bac (7d9700f9)
    (Enc::VOPC, 0xd9, "v_cmpx_lt_f16"),                   // 16 stages, 1-9 0x84 (7db22280)
    (Enc::VOPC, 0xde, "v_cmpx_ge_f16"),                   // 13 stages, 1-9 0x9ec (7dbc1280)
    (Enc::VOPC, 0xe2, "v_cmp_eq_u64"),                    // 1 stages, 1-561 0x24 (7dc40080)
    (Enc::VOPC, 0xe5, "v_cmp_ne_u64"),                    // 9 stages, 5-427 0x10c (7dca0080)
    (Enc::VOPC, 0xec, "v_cmp_nle_f16"),                   // 3 stages, 5-61 0x1374 (7dd900f9)
    (Enc::VOPC, 0xee, "v_cmp_nlt_f16"),                   // 7 stages, 5-489 0x308 (7ddd00f9)
    (Enc::VOPC, 0xf5, "v_cmpx_ne_u64"),                   // 10 stages, 5-427 0xc4 (7dea0080)
    (Enc::VOPC, 0xfd, "v_cmpx_neq_f16"),                  // 5 stages, 5-2829 0x1924 (7dfa26f9)
    (Enc::VOPC, 0xfe, "v_cmpx_nlt_f16"),                  // 8 stages, 5-490 0x3a0 (7dfd00f9)
]
