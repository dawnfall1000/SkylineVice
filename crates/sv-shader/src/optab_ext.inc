&[
    // RDNA2 ISA reference, VINTRP encoding (bits 31:26 = 0b110010, OP = bits 17:16).
    (Enc::VINTRP, 0, "v_interp_p1_f32"),
    (Enc::VINTRP, 1, "v_interp_p2_f32"),
    (Enc::VINTRP, 2, "v_interp_mov_f32"),
    // r31 x2: rows generated from the independent decode of the r30-w4 inventory are appended below.
]
