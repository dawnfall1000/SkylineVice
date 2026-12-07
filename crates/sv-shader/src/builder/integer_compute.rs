//! Positive proof for the generated storage-buffer/UINT-texel reset kernels.
use super::{Builder, op};
use std::collections::BTreeSet;

impl Builder {
    pub(crate) fn assemble_integer_compute(
        self,
        main_fn: u32,
        fn_ty: u32,
        notes: &mut Vec<String>,
    ) -> Vec<u32> {
        let fp32_ftz = match self.prove_integer_compute() {
            Ok(()) => false,
            Err(opcode) => {
                notes.push(format!(
                    "tiled integer proof rejected SPIR-V opcode {opcode}; retaining fp32 FTZ device requirement"
                ));
                true
            }
        };
        self.assemble_with_fp32_ftz(5, main_fn, fn_ty, fp32_ftz)
    }

    fn prove_integer_compute(&self) -> Result<(), u16> {
        // Builder::new declares f32 and three float vector types eagerly. Their
        // declarations are harmless, but none enters the admitted type closure.
        let mut types = BTreeSet::new();
        let mut words = self.types.as_slice();
        while !words.is_empty() {
            let (opcode, args) = take_inst(&mut words)?;
            let id = match (opcode, args) {
                (op::TYPE_FLOAT, [id, 32]) if *id == self.t_f32 => continue,
                (op::TYPE_VECTOR, [id, comp, count])
                    if *comp == self.t_f32
                        && [(self.t_v2f, 2), (self.t_v3f, 3), (self.t_v4f, 4)]
                            .contains(&(*id, *count)) =>
                {
                    continue;
                }
                (op::TYPE_VOID | op::TYPE_BOOL, [id]) | (op::TYPE_INT, [id, 32, 0 | 1]) => *id,
                (op::TYPE_VECTOR | op::TYPE_ARRAY, [id, elem, _])
                | (op::TYPE_RUNTIME_ARRAY, [id, elem])
                | (op::TYPE_POINTER, [id, _, elem])
                    if types.contains(elem) =>
                {
                    *id
                }
                (op::TYPE_STRUCT | op::TYPE_FUNCTION, [id, members @ ..])
                    if members.iter().all(|member| types.contains(member)) =>
                {
                    *id
                }
                // Only plain buffer images with integer components. This
                // excludes float texels even if no float ALU op is emitted.
                (op::TYPE_IMAGE, [id, comp, 5, 0, 0, 0, 2, 0])
                    if *comp == self.t_u32 || *comp == self.t_i32 =>
                {
                    *id
                }
                (
                    op::CONSTANT_TRUE
                    | op::CONSTANT_FALSE
                    | op::CONSTANT
                    | op::CONSTANT_COMPOSITE
                    | op::VARIABLE,
                    [ty, ..],
                ) if types.contains(ty) => continue,
                _ => return Err(opcode),
            };
            types.insert(id);
        }

        // One void() entry, no calls. All executable instructions (including
        // the prologue) and function variables go through this closed list.
        // The typed ops cannot introduce float values; the untyped ops cannot
        // interpret one without a previously defined value of a float type.
        for mut words in [self.vars.as_slice(), self.body.as_slice()] {
            while !words.is_empty() {
                let (opcode, args) = take_inst(&mut words)?;
                match (opcode, args) {
                    (
                        op::VARIABLE
                        | op::LOAD
                        | op::ACCESS_CHAIN
                        | op::ARRAY_LENGTH
                        | op::COMPOSITE_CONSTRUCT
                        | op::COMPOSITE_EXTRACT
                        | op::BITCAST
                        | op::IMAGE_QUERY_SIZE
                        | op::I_ADD
                        | op::I_SUB
                        | op::I_MUL
                        | op::SELECT
                        | op::LOGICAL_AND
                        | op::I_EQUAL
                        | op::I_NOT_EQUAL
                        | op::U_LESS_THAN
                        | op::SHIFT_RIGHT_LOGICAL
                        | op::SHIFT_LEFT
                        | op::BITWISE_AND
                        | op::BITWISE_OR
                        | op::GROUP_NON_UNIFORM_BALLOT,
                        [ty, ..],
                    ) if types.contains(ty) => {}
                    (op::STORE, [_, _])
                    | (op::IMAGE_WRITE, [_, _, _])
                    | (op::LABEL | op::BRANCH, [_])
                    | (op::SELECTION_MERGE, [_, _])
                    | (op::BRANCH_CONDITIONAL, [_, _, _])
                    | (op::RETURN | op::UNREACHABLE, []) => {}
                    _ => return Err(opcode),
                }
            }
        }
        Ok(())
    }
}

fn take_inst<'a>(words: &mut &'a [u32]) -> Result<(u16, &'a [u32]), u16> {
    let (opcode, len) = (words[0] as u16, (words[0] >> 16) as usize);
    if len == 0 || len > words.len() {
        return Err(opcode);
    }
    let (inst, rest) = words.split_at(len);
    *words = rest;
    Ok((opcode, &inst[1..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::{glsl, sc};

    #[test]
    fn tiled_ftz_integer_bit_patterns_do_not_count_as_float_values() {
        let mut b = Builder::new();
        for bits in [1, 0x807f_ffff, 0x8000_0000, 0x7f80_0000, 0x7fc0_0001] {
            let value = b.ku(bits);
            b.bitcast(b.t_i32, value);
        }
        assert_eq!(b.prove_integer_compute(), Ok(()));
    }

    #[test]
    fn tiled_ftz_rejects_float_values_and_unproved_opcodes() {
        let mut b = Builder::new();
        let raw = b.ku(1);
        b.tf(raw); // A bitcast into FP32 is different from int -> int.
        assert_eq!(b.prove_integer_compute(), Err(op::BITCAST));

        let mut b = Builder::new();
        let nested = b.array(b.t_v2f, 4, Some(8));
        b.global_var(sc::STORAGE_BUFFER, nested);
        assert_eq!(b.prove_integer_compute(), Err(op::TYPE_ARRAY));

        let mut b = Builder::new();
        let raw = b.ku(1);
        b.ext_glsl(glsl::FIND_ILSB, b.t_u32, &[raw]);
        assert_eq!(b.prove_integer_compute(), Err(op::EXT_INST));
    }
}
