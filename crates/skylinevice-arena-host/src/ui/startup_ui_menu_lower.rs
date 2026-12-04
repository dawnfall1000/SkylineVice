//! Specialized lowering for the three menu pairs, admitted only after the
//! mounted stage header + code fingerprints match. The embedded vertex fetch
//! prelude becomes native vertex attributes; scalar/global loads become native
//! block data. See the parent module for the selector-to-FXDB join.
use super::{UiMaterialProgram, fingerprint, word};
use crate::startup_callback_render::{
    INPUT, LOCATION, NO_CONTRACTION, OUTPUT, Op, PUSH_CONSTANT, Spirv,
};
use anyhow::{Result, ensure};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Variant {
    Vertex,
    Batch,
    Dither,
}

impl Variant {
    pub(super) fn lower(self, p: &UiMaterialProgram<'_>) -> Result<[Vec<u32>; 2]> {
        let hashes = match self {
            Self::Vertex => [
                (0xbb75_c7be_e2f2_891d, 0x4e0d_09d2_718d_2985),
                (0xa020_c3cc_a324_0d52, 0xa0bf_1f60_46ff_2e06),
            ],
            Self::Batch => [
                (0x918b_22fe_b181_d033, 0xd4c4_0afd_421b_63e0),
                (0xb3fc_8a7b_32be_3528, 0x574b_c259_e972_bde9),
            ],
            Self::Dither => [
                (0x4bd2_ec9a_7efb_3e28, 0x5821_efae_fd1f_eacb),
                (0x5938_5548_00a7_6493, 0x6393_34ff_4f40_579d),
            ],
        };
        for (stage, (header, code)) in [&p.vertex, &p.fragment].into_iter().zip(hashes) {
            ensure!(
                fingerprint(stage.header) == header && fingerprint(stage.code) == code,
                "changed Scaleform menu shader {:?}",
                stage.id
            );
        }
        Ok([self.vertex(p.vertex.code), self.fragment(p.fragment.code)])
    }

    fn varying_widths(self) -> &'static [u32] {
        match self {
            Self::Vertex => &[4, 4],
            Self::Batch => &[4; 4],
            Self::Dither => &[4, 4, 4, 2],
        }
    }

    fn vertex(self, code: &[u8]) -> Vec<u32> {
        let mut m = Module::new();
        let xy = m.location(INPUT, 0, m.vec2);
        // Logical native semantics, not SRT fetch order: ordinary and batch
        // use position, colour, factor; textured uses position and factor.
        let second = m.location(INPUT, 1, m.vec4);
        let third = (self != Self::Dither).then(|| m.location(INPUT, 2, m.vec4));
        let position = m.builtin(OUTPUT, 0);
        let varyings = m.varyings(self, OUTPUT);
        let mut interface = vec![xy, second, position];
        interface.extend(third);
        interface.extend(&varyings);

        let mut row_block = None;
        let mut batch_buffer = None;
        if self == Self::Batch {
            // SPIR-V 1.0 BufferBlock; native read-only vec4 storage buffer.
            let array = m.spv.global(Op::TypeRuntimeArray, &[m.vec4]);
            m.spv.decorate(&[array, 6, 16]); // ArrayStride
            let block = m.spv.global(Op::TypeStruct, &[array]);
            m.spv.decorate(&[block, 3]); // BufferBlock
            m.spv.member_offset(block, 0, 0);
            let buffer = m.spv.variable(block, 2); // Uniform storage class
            m.set0(buffer, 0);
            m.spv.decorate(&[buffer, 24]); // NonWritable
            let ptr = m.spv.global(Op::TypePointer, &[2, m.vec4]);
            batch_buffer = Some((buffer, ptr));
        } else {
            // Dither has separate add, multiply, position X/Y and UV X/Y
            // vec4 rows in the original 96-byte constant block.
            let n = if self == Self::Dither { 6 } else { 2 };
            row_block = Some(m.push_block(&[m.vec4; 6][..n]));
        }
        let main = m.spv.begin_main();
        let xy = m.spv.value(Op::Load, m.vec2, &[xy]);
        let [x, y] = [m.component(xy, 0), m.component(xy, 1)];
        let second = m.spv.value(Op::Load, m.vec4, &[second]);
        let third = third.map(|v| m.spv.value(Op::Load, m.vec4, &[v]));
        let (p0, p1) = match self {
            Self::Vertex => {
                let (block, ptr) = row_block.unwrap();
                let p0 = m.load_row(block, ptr, 0);
                let p1 = m.load_row(block, ptr, 1);
                m.spv.store(varyings[0], second);
                m.spv.store(varyings[1], third.unwrap());
                (p0, p1)
            }
            Self::Batch => {
                // VS106: MADAK 0x1fc..0x214; signed truncation then offset
                // << 4; four dwordx4 loads 0x23c..0x254. v2 is the factor
                // x4 fetch's Z component. All indices must be live and in bounds.
                let factor = third.unwrap();
                let z = m.component(factor, 2);
                let scale = m.spv.constant(m.float, word(code, 0x68));
                let (buffer, ptr) = batch_buffer.unwrap();
                let zero = m.spv.constant(m.uint, 0);
                let [p0, p1, add, mul] = [0x208, 0x200, 0x218, 0x210].map(|literal_pc| {
                    let bias = m.spv.constant(m.float, word(code, literal_pc));
                    let index = m.mad(z, scale, bias);
                    let index = m.spv.value(Op::ConvertFToS, m.int, &[index]);
                    let address = m.spv.value(Op::AccessChain, ptr, &[buffer, zero, index]);
                    m.spv.value(Op::Load, m.vec4, &[address])
                });
                m.spv.store(varyings[0], second);
                m.spv.store(varyings[1], factor);
                m.spv.store(varyings[2], add);
                m.spv.store(varyings[3], mul);
                (p0, p1)
            }
            Self::Dither => {
                let (block, ptr) = row_block.unwrap();
                for (location, row) in [(1, 0), (2, 1)] {
                    let value = m.load_row(block, ptr, row);
                    m.spv.store(varyings[location], value);
                }
                m.spv.store(varyings[0], second);
                let u_row = m.load_row(block, ptr, 4);
                let v_row = m.load_row(block, ptr, 5);
                let u = m.dot_row(x, y, u_row);
                let v = m.dot_row(x, y, v_row);
                let uv = m.spv.value(Op::CompositeConstruct, m.vec2, &[u, v]);
                m.spv.store(varyings[3], uv);
                (m.load_row(block, ptr, 2), m.load_row(block, ptr, 3))
            }
        };
        let px = m.dot_row(x, y, p0);
        let py = m.dot_row(x, y, p1);
        let zero = m.spv.constant(m.float, 0);
        let one = m.spv.constant(m.float, 1.0f32.to_bits());
        let pos = m
            .spv
            .value(Op::CompositeConstruct, m.vec4, &[px, py, zero, one]);
        m.spv.store(position, pos);
        m.spv.finish(main, false, &interface)
    }

    fn fragment(self, code: &[u8]) -> Vec<u32> {
        let mut m = Module::new();
        let varyings = m.varyings(self, INPUT);
        let target = m.location(OUTPUT, 0, m.vec4);
        let mut interface = varyings.clone();
        interface.push(target);
        let textured = (self == Self::Dither).then(|| {
            let frag_coord = m.builtin(INPUT, 15);
            interface.push(frag_coord);
            let image = m.spv.global(Op::TypeImage, &[m.float, 1, 0, 0, 0, 1, 0]);
            let sampled = m.spv.global(Op::TypeSampledImage, &[image]);
            let texture = m.spv.variable(sampled, 0);
            m.set0(texture, 0);
            let dither_image = m.spv.global(Op::TypeImage, &[m.float, 1, 0, 1, 0, 1, 0]);
            let dither = m.spv.variable(dither_image, 0);
            m.set0(dither, 1);
            let (block, ptr) = m.push_block_at(&[m.int], 96);
            (
                frag_coord,
                sampled,
                texture,
                dither_image,
                dither,
                block,
                ptr,
            )
        });
        let main = m.spv.begin_main();
        let inputs: Vec<_> = varyings
            .iter()
            .zip(self.varying_widths())
            .map(|(&v, &width)| {
                let ty = if width == 2 { m.vec2 } else { m.vec4 };
                m.spv.value(Op::Load, ty, &[v])
            })
            .collect();

        let mut rgba = [0; 4];
        let mut perturbation = None;
        if let Some((frag_coord, sampled, texture, dither_image, dither, block, ptr)) = textured {
            let texture = m.spv.value(Op::Load, sampled, &[texture]);
            let sample = m
                .spv
                .value(Op::ImageSampleImplicitLod, m.vec4, &[texture, inputs[3]]);
            let coords = m.spv.value(Op::Load, m.vec4, &[frag_coord]);
            let zero = m.spv.constant(m.int, 0);
            let mask = m.spv.constant(m.int, (word(code, 0x5c) & 0x1ff) - 128); // inline +63
            let layer_mask = m.spv.constant(m.int, (word(code, 0x58) & 0x1ff) - 128);
            let [x, y] = [0, 1].map(|c| {
                let value = m.component(coords, c);
                let value = m.spv.value(Op::ConvertFToS, m.int, &[value]);
                m.spv.value(Op::BitwiseAnd, m.int, &[value, mask])
            });
            let address = m.spv.value(Op::AccessChain, ptr, &[block, zero]);
            let layer = m.spv.value(Op::Load, m.int, &[address]);
            let layer = m.spv.value(Op::BitwiseAnd, m.int, &[layer, layer_mask]);
            let icoord3 = m.spv.global(Op::TypeVector, &[m.int, 3]);
            let coord = m.spv.value(Op::CompositeConstruct, icoord3, &[x, y, layer]);
            let image = m.spv.value(Op::Load, dither_image, &[dither]);
            let fetched = m
                .spv
                .value(Op::ImageFetch, m.vec4, &[image, coord, 2, zero]); // Lod 0
            let noise = m.component(fetched, 0);
            let one = m.spv.constant(m.float, 1.0f32.to_bits());
            let two = m.spv.constant(m.float, 2.0f32.to_bits());
            let minus_one = m.spv.constant(m.float, (-1.0f32).to_bits());
            let n = m.mad(noise, two, minus_one);
            let a = m.spv.value(Op::ExtInst, m.float, &[m.glsl, 4, n]); // FAbs
            let a = m.spv.value(Op::FNegate, m.float, &[a]);
            let a = m.arith(Op::FAdd, one, a);
            let a = m.spv.value(Op::ExtInst, m.float, &[m.glsl, 31, a]); // Sqrt
            let a = m.spv.value(Op::FNegate, m.float, &[a]);
            let bits = m.spv.value(Op::Bitcast, m.uint, &[n]);
            let sign_mask = m.spv.constant(m.uint, !word(code, 0x108)); // inverse BFI mask
            let sign = m.spv.value(Op::BitwiseAnd, m.uint, &[bits, sign_mask]);
            let one_bits = m.spv.constant(m.uint, 1.0f32.to_bits());
            let sign = m.spv.value(Op::BitwiseOr, m.uint, &[sign, one_bits]);
            let sign = m.spv.value(Op::Bitcast, m.float, &[sign]);
            let n = m.mad(sign, a, sign);
            perturbation = Some((n, m.spv.constant(m.float, word(code, 0x120))));
            for (c, out) in rgba.iter_mut().enumerate() {
                let sample = m.component(sample, c as u32);
                let add = m.component(inputs[1], c as u32);
                let mul = m.component(inputs[2], c as u32);
                *out = m.clamped_mad(sample, mul, add);
            }
        } else {
            for (c, out) in rgba.iter_mut().enumerate() {
                let value = m.component(inputs[0], c as u32);
                *out = if self == Self::Batch {
                    let add = m.component(inputs[2], c as u32);
                    let mul = m.component(inputs[3], c as u32);
                    m.clamped_mad(value, mul, add)
                } else {
                    value
                };
            }
        }
        let ealpha = m.component(inputs[usize::from(self != Self::Dither)], 3);
        rgba[3] = m.arith(Op::FMul, rgba[3], ealpha);
        if let Some((noise, scale)) = perturbation {
            for component in &mut rgba {
                *component = m.mad(noise, scale, *component);
            }
        }
        let rgba = m.spv.value(Op::CompositeConstruct, m.vec4, &rgba);
        let rgba = m
            .spv
            .round_half_rtz_rgba(m.glsl, m.float, m.uint, m.vec4, rgba);
        m.spv.store(target, rgba);
        m.spv.finish(main, true, &interface)
    }
}

struct Module {
    spv: Spirv,
    glsl: u32,
    float: u32,
    uint: u32,
    int: u32,
    vec2: u32,
    vec4: u32,
}

impl Module {
    fn new() -> Self {
        let mut spv = Spirv::default();
        let glsl = spv.glsl450();
        let float = spv.global(Op::TypeFloat, &[32]);
        let uint = spv.global(Op::TypeInt, &[32, 0]);
        let int = spv.global(Op::TypeInt, &[32, 1]);
        let vec2 = spv.global(Op::TypeVector, &[float, 2]);
        let vec4 = spv.global(Op::TypeVector, &[float, 4]);
        Self {
            spv,
            glsl,
            float,
            uint,
            int,
            vec2,
            vec4,
        }
    }

    fn location(&mut self, storage: u32, location: u32, ty: u32) -> u32 {
        let id = self.spv.variable(ty, storage);
        self.spv.decorate(&[id, LOCATION, location]);
        id
    }

    fn varyings(&mut self, variant: Variant, storage: u32) -> Vec<u32> {
        variant
            .varying_widths()
            .iter()
            .enumerate()
            .map(|(i, &width)| {
                self.location(
                    storage,
                    i as u32,
                    if width == 2 { self.vec2 } else { self.vec4 },
                )
            })
            .collect()
    }

    fn builtin(&mut self, storage: u32, kind: u32) -> u32 {
        let id = self.spv.variable(self.vec4, storage);
        self.spv.decorate(&[id, 11, kind]);
        id
    }

    fn set0(&mut self, id: u32, binding: u32) {
        self.spv.decorate(&[id, 34, 0]); // DescriptorSet
        self.spv.decorate(&[id, 33, binding]);
    }

    fn push_block(&mut self, types: &[u32]) -> (u32, u32) {
        self.push_block_at(types, 0)
    }

    fn push_block_at(&mut self, types: &[u32], offset: u32) -> (u32, u32) {
        let block = self.spv.global(Op::TypeStruct, types);
        self.spv.decorate(&[block, 2]); // Block
        for i in 0..types.len() as u32 {
            self.spv.member_offset(block, i, offset + 16 * i);
        }
        let block = self.spv.variable(block, PUSH_CONSTANT);
        let ptr = self.spv.global(Op::TypePointer, &[PUSH_CONSTANT, types[0]]);
        (block, ptr)
    }

    fn load_row(&mut self, block: u32, ptr: u32, row: u32) -> u32 {
        let index = self.spv.constant(self.uint, row);
        let address = self.spv.value(Op::AccessChain, ptr, &[block, index]);
        self.spv.value(Op::Load, self.vec4, &[address])
    }

    fn component(&mut self, v: u32, i: u32) -> u32 {
        self.spv.value(Op::CompositeExtract, self.float, &[v, i])
    }

    fn arith(&mut self, op: Op, a: u32, b: u32) -> u32 {
        let id = self.spv.value(op, self.float, &[a, b]);
        self.spv.decorate(&[id, NO_CONTRACTION]);
        id
    }

    fn mad(&mut self, a: u32, b: u32, c: u32) -> u32 {
        let p = self.arith(Op::FMul, a, b);
        self.arith(Op::FAdd, p, c)
    }

    fn clamped_mad(&mut self, a: u32, b: u32, c: u32) -> u32 {
        let result = self.mad(a, b, c);
        let zero = self.spv.constant(self.float, 0);
        let one = self.spv.constant(self.float, 1.0f32.to_bits());
        self.spv
            .value(Op::ExtInst, self.float, &[self.glsl, 81, result, zero, one]) // NClamp
    }

    fn dot_row(&mut self, x: u32, y: u32, row: u32) -> u32 {
        let [a, b, c] = [0, 1, 3].map(|i| self.component(row, i));
        let p = self.mad(x, a, c);
        self.mad(y, b, p)
    }
}

#[cfg(test)]
mod tests {
    use super::super::MENU_TECHNIQUES;
    use crate::{
        startup_effect_db::{MountedMember, decode_mode_zero},
        startup_effect_readiness::EffectReadiness,
    };
    use anyhow::{Context, Result, ensure};
    use std::{
        io::{Read, Seek, SeekFrom},
        sync::Arc,
    };

    #[test]
    #[ignore = "needs local retail shaders.rpf; CPU-only"]
    fn menu_variant_lowering_from_mounted_fxdb() -> Result<()> {
        let path = std::env::var_os("SKYLINEVICE_MENU_SHADER_RPF")
            .context("set SKYLINEVICE_MENU_SHADER_RPF to local retail shaders.rpf")?;
        let mut archive = std::fs::File::open(path)?;
        archive.seek(SeekFrom::Start(0x0e98_0000))?;
        let mut bytes = vec![0; 0x1a433c];
        archive.read_exact(&mut bytes)?;
        let name = "platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb";
        let catalog = Arc::new(decode_mode_zero(
            MountedMember {
                expected_path: name,
                opened_path: name,
                logical_len: bytes.len(),
                extended_stages: false,
            },
            bytes.into(),
        )?);
        let opcodes = |words: &[u32]| -> Result<Vec<u16>> {
            ensure!(words[0] == 0x0723_0203, "not SPIR-V");
            let mut out = Vec::new();
            let mut cursor = 5;
            while cursor < words.len() {
                let size = (words[cursor] >> 16) as usize;
                ensure!(
                    size > 0 && cursor + size <= words.len(),
                    "bad instruction length"
                );
                out.push(words[cursor] as u16);
                cursor += size;
            }
            Ok(out)
        };
        for variant in MENU_TECHNIQUES {
            let readiness =
                EffectReadiness::build_for_effect(Arc::clone(&catalog), false, variant.effect)?;
            let [vs, fs] = variant.lower(&readiness)?;
            let (vs_ops, fs_ops) = (opcodes(&vs)?, opcodes(&fs)?);
            assert_eq!(vs_ops.contains(&29), variant.selector == 0x100e); // runtime array
            assert_eq!(fs_ops.contains(&87), variant.selector == 0x40006); // sampled fill
            assert_eq!(fs_ops.contains(&95), variant.selector == 0x40006); // dither fetch
            if let Some(output) = std::env::var_os("SKYLINEVICE_MENU_SPIRV_OUTPUT") {
                let output = std::path::PathBuf::from(output);
                for (stage, words) in [("vert", vs), ("frag", fs)] {
                    let bytes: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
                    std::fs::write(
                        output.join(format!("{:x}.{stage}.spv", variant.selector)),
                        bytes,
                    )?;
                }
            }
        }
        Ok(())
    }
}
