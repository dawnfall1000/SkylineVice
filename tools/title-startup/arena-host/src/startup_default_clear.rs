//! Logical clear stage combinations for the pinned retail engine.
//! The attachment verifies the local graphics blob before selecting this table.

#[repr(usize)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PixelProgram {
    Int32,
    Uint32,
    Uint64,
    Unorm16,
    Snorm16,
    Ordinary,
    Multi4,
    MixedF16Uint16,
    Float32,
    Float64,
    Float128,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ClearRecipe {
    pixel: PixelProgram,
    color_targets: u8,
}

pub(crate) struct DefaultClearRecipes {
    recipes: [ClearRecipe; 11],
}

impl DefaultClearRecipes {
    pub(crate) fn from_verified_retail() -> Self {
        use PixelProgram::*;
        // All rows share the fullscreen vertex stage. The pixel semantic is
        // part of the key even when programs have identical payload bytes.
        let rows = [
            (Int32, 1),
            (Uint32, 1),
            (Uint64, 1),
            (Unorm16, 1),
            (Snorm16, 1),
            (Ordinary, 1),
            (Multi4, 4),
            (MixedF16Uint16, 2),
            (Float32, 1),
            (Float64, 1),
            (Float128, 1),
        ];
        Self {
            recipes: rows.map(|(pixel, color_targets)| ClearRecipe {
                pixel,
                color_targets,
            }),
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.recipes.len()
    }

    pub(crate) fn ordinary(&self) -> ClearRecipe {
        self.recipes[PixelProgram::Ordinary as usize]
    }

    // Both the clear draw and format prewarm select from engine format bytes.
    // The prewarm uses only the first format, with a single-slot mask.
    pub(crate) fn select(&self, mask: u8, active: &[Option<u8>]) -> Option<ClearRecipe> {
        use PixelProgram::*;
        if active.len() > 8 {
            return None;
        }
        let active_mask = ((1_u16 << active.len()) - 1) as u8;
        let single = if mask.is_power_of_two() {
            let format = active
                .get(mask.trailing_zeros() as usize)
                .copied()
                .flatten()?;
            match format {
                0x0b | 0x23 | 0x38 => Unorm16,
                0x0d | 0x25 | 0x3a => Snorm16,
                0x10 => Float64,
                0x11 => Uint64,
                0x29 => Float32,
                0x2a | 0x3e => Uint32,
                0x2b => Int32,
                _ => Ordinary,
            }
        } else {
            Ordinary
        };
        let program = if (mask & active_mask) >= 2 {
            if active.len() == 2 && matches!(active[1], Some(0x39 | 0x3e)) {
                MixedF16Uint16
            } else {
                Multi4
            }
        } else {
            single
        };
        Some(self.recipes[program as usize])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_semantics_and_numeric_mask_override() {
        use PixelProgram::*;
        let recipes = DefaultClearRecipes::from_verified_retail();
        assert_eq!(recipes.len(), 11);
        for (engine_format, program) in [
            (0x1c, Ordinary),
            (0x38, Unorm16),
            (0x3a, Snorm16),
            (0x29, Float32),
            (0x2b, Int32),
            (0x2a, Uint32),
            (0x10, Float64),
            (0x11, Uint64),
        ] {
            assert_eq!(
                recipes.select(1, &[Some(engine_format)]).unwrap().pixel,
                program
            );
        }
        assert_eq!(
            recipes.select(2, &[Some(0x1c), Some(0x39)]).unwrap().pixel,
            MixedF16Uint16
        );
        assert_eq!(
            recipes.select(2, &[Some(0x1c), Some(0x1c)]).unwrap().pixel,
            Multi4
        );
        assert!(recipes.select(1, &[None]).is_none());
        assert_eq!(recipes.select(0, &[]).unwrap().pixel, Ordinary);
    }
}
