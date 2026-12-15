//! Offscreen execution of the retail auxiliary tile reduction at 036B440E.
//! Test the exact CS2708 load, integer conversion, LDS maximum and UNORM store.
use super::{tile_aux_program, tile_formats, tile_reduce_gpu};
use anyhow::Result;
use sv_shader::{Lowered, reflect::ReflectOptions};

fn mounted() -> Result<Lowered> {
    let db = tile_formats::retail::mounted_effect()?;
    // The production selector checks variation 5, CS2708 and the code hash.
    let (stages, id) = tile_aux_program::select(&db, 1, true)?;
    let input = sv_shader::fxdb::pass_stage_input(&db, stages, id)?;
    let mut hints = ReflectOptions::default();
    tile_aux_program::adjust(&mut hints, true);
    let shader = sv_shader::lower_with_reflection(&input, &Default::default(), &hints)?;
    tile_aux_program::verify(&shader, true)?;
    Ok(shader)
}

#[test]
#[ignore = "requires local retail FXDB and a physical Vulkan 1.3 GPU"]
fn mounted_cs2708_reduces_ragged_auxiliary_unorm() -> Result<()> {
    // All padding would set the maximum if F11+18/+1c were ignored.
    let mut pixels = [255u8; 24 * 16];
    for row in pixels.chunks_exact_mut(24).take(9) {
        row[..17].fill(0);
    }
    // Both halves of the group contribute. Conversion at +84 truncates
    // normalized 254 to zero. Only 255 becomes one, stored as 255 at +C4.
    pixels[7 * 24 + 7] = 255;
    pixels[8] = 254;
    pixels[7 * 24 + 16] = 254;
    pixels[8 * 24] = 254;
    pixels[8 * 24 + 9] = 255;
    pixels[8 * 24 + 16] = 255;
    tile_reduce_gpu::run_reduction(mounted, [17, 9], &pixels, &[255, 0, 0, 0, 255, 255], None)
}
