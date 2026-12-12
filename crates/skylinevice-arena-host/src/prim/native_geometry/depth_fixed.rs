//! Job 65 list-begin state (02E33470 -> 01200E10) plus material row
//! overrides only. Other intervening state changes are not established.
use crate::native_geometry::{
    title_mem::TitleMemory,
    world_material::{FixedChanges, FixedState},
};
use anyhow::Result;
use sv_prim::startup_state_registry::{color_state, depth_state, raster_state};

pub(super) fn initial(mem: &dyn TitleMemory) -> Result<FixedState> {
    // 01200E2C/E47/E81 read independent ids. The adjacent 16-bit cells are
    // not a packed depth/stencil control word. 01200EB4 selects reference 255.
    Ok(FixedState {
        depth: Some(mem.u16_at(mem.global(0x0BF6_DBD2))?),
        raster: Some(mem.u8_at(mem.global(0x0BF6_DBD4))?),
        color: Some(mem.u16_at(mem.global(0x0BF6_DBD0))?),
        stencil: Some(255),
    })
}

pub(super) fn advance(state: &mut FixedState, changes: &FixedChanges) {
    state.depth = changes.depth.or(state.depth);
    state.raster = changes.raster.or(state.raster);
    state.color = changes.color.or(state.color);
    state.stencil = changes.stencil.or(state.stencil);
}

pub(super) fn describe(image: usize, state: FixedState) -> String {
    // 01200F14/F82 set the list's blend constants and context mask. The
    // per-attachment masks are separate fields of the decoded color state.
    let prefix = format!(
        "list_begin+material ids={state:?} begin_blend_constants=[1;4] begin_write_mask=all"
    );
    if !sv_core::startup_core_win32::title_image().is_some_and(|(base, _)| base == image) {
        return format!("{prefix} state registry unavailable for image={image:#x}");
    }
    // SAFETY: checked the image against the executing title above. The
    // registry checks each id against its own live interner before decoding.
    let (raster, depth, color) = unsafe {
        (
            state.raster.map(|id| raster_state(image, id.into())),
            state.depth.map(|id| depth_state(image, id.into())),
            state.color.map(|id| color_state(image, id.into())),
        )
    };
    format!("{prefix} raster={raster:?} depth={depth:?} color={color:?}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn list_defaults_fall_back_to_independent_cells() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.write(mem.g(0x0BF6_DBD0), &[0x25, 0, 0x0b, 0, 0, 0xff])?;
        let mut state = initial(&mem)?;
        advance(&mut state, &FixedChanges::default());
        assert_eq!(
            state,
            FixedState {
                color: Some(0x25),
                depth: Some(0x0b),
                raster: Some(0),
                stencil: Some(255)
            }
        );
        Ok(())
    }

    #[test]
    fn material_overrides_persist_until_next_list() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.write(mem.g(0x0BF6_DBD0), &[0x23, 1, 0x31, 1, 5])?;
        let mut state = initial(&mem)?;
        let mut row = [0; 24];
        row[6..11].copy_from_slice(&[0, 7, 9, 0, 0x43]);
        advance(&mut state, &FixedChanges::of_row(&row));
        assert_eq!(
            state,
            FixedState {
                color: Some(0x123),
                depth: Some(0x107),
                raster: Some(0),
                stencil: Some(255)
            }
        );
        row[10] = 0x8c;
        advance(&mut state, &FixedChanges::of_row(&row));
        assert_eq!(
            state,
            FixedState {
                color: Some(0x109),
                depth: Some(0x107),
                raster: Some(0),
                stencil: Some(0)
            }
        );
        assert_eq!(
            initial(&mem)?,
            FixedState {
                color: Some(0x123),
                depth: Some(0x131),
                raster: Some(5),
                stencil: Some(255)
            }
        );
        Ok(())
    }
}
