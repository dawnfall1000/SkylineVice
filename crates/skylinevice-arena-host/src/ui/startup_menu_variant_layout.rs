//! Input locations of the hand-lowered menu vertex stages. r52-v7 checked
//! variant locations against the mounted VS fetch dataflow/remaps; the live
//! declaration is read and resolved only by `startup_menu_vertex_decl`.

use crate::startup_ui_menu_graphics::vertex_decl::{COLOR0, COLOR1, POSITION};

/// `(SPIR-V location, engine semantic, component count)`.
pub(crate) type Input = (u32, u8, u8);
pub(crate) const SF_POSITION: &[Input] = &[(0, POSITION, 2)];
// im/default_pos_cpv does not read the UV field in the interned declaration.
pub(crate) const IM_POS_CPV: &[Input] = &[(0, POSITION, 3), (1, COLOR0, 4)];

/// VS 48 (0x40006) uses semantic 24 as factor; VS 54/106 (0x1005/0x100e)
/// use semantic 24 as colour and 25 as factor. No compact CPU recipe is read.
pub(crate) fn variant_inputs(vs_ordinal: u32) -> Option<&'static [Input]> {
    match vs_ordinal {
        48 => Some(&[(0, POSITION, 2), (1, COLOR0, 4)]),
        54 | 106 => Some(&[(0, POSITION, 2), (1, COLOR0, 4), (2, COLOR1, 4)]),
        _ => None,
    }
}
