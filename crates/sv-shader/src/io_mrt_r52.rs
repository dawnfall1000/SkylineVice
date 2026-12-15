//! Component decoding for fragment exports.
//! AMD PAL SPI_SHADER_COL_FORMAT: 1=32_R, 4=FP16_ABGR, 5=UNORM16_ABGR, 7=UINT16_ABGR.
use crate::builder::op;
use crate::ctx::Ctx;
use crate::sem::{self, Be};

#[derive(Clone, Copy)]
pub(super) enum Packing {
    Raw,
    Uint32,
    F16,
    Unorm16,
    Uint16,
}

/// The two low/high halfwords of a VGPR are adjacent RGBA components.
pub(super) fn component(cx: &mut Ctx<'_>, src: [u32; 4], channel: usize, packing: Packing) -> u32 {
    match packing {
        Packing::Raw | Packing::Uint32 => cx.v(src[channel]),
        Packing::F16 | Packing::Unorm16 | Packing::Uint16 => {
            let mut word = cx.v(src[channel / 2]);
            if channel % 2 != 0 {
                let shift = cx.b.ku(16);
                word = cx.b.shr(word, shift);
            }
            match packing {
                Packing::F16 => sem::f16_to_f32(&mut cx.b, word),
                Packing::Unorm16 | Packing::Uint16 => {
                    let mask = cx.b.ku(0xffff);
                    let bits = cx.b.bin(op::BITWISE_AND, word, mask);
                    if matches!(packing, Packing::Uint16) {
                        return bits;
                    }
                    let value = cx.b.emit(op::CONVERT_U_TO_F, cx.b.t_f32, &[bits]);
                    let max = cx.b.kf(65535.0);
                    let norm = cx.b.emit(op::F_DIV, cx.b.t_f32, &[value, max]);
                    cx.b.tu(norm)
                }
                Packing::Raw | Packing::Uint32 => unreachable!(),
            }
        }
    }
}
