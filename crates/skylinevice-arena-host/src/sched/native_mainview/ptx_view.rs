//! Job 82 second walk, after primary writes and before the final passes.
use super::{
    ptx_sprite::{Inputs, alias, buffer, field, launch},
    ptx_sprite_view, ptx_view_camera, ptx_view_dispatch, water_inputs, water_ocean_resources,
};
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_deferred_tiled_vk::{Resource, TiledPipeline},
    startup_output::startup_ptx_prerender::{ParticleViewRow, startup_ptx_mask::Groups},
    startup_reader_chokes::{Lease, NativeBinding},
};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;
use sv_shader::{Lowered, ResourcePath as Path};

pub(crate) type Table = (Resource, Lease, u32);

fn manager_bytes(m: &dyn TitleMemory) -> Result<Vec<u8>> {
    let manager = m.global_ptr(0x0e7996f8)?;
    let owner = m.global_ptr(0x0e791228)?;
    ensure!(
        manager != 0 && owner != 0,
        "missing particle manager or lane owner"
    );
    let lane = m.u8_at(owner.checked_add(1).context("lane address")?)? as usize;
    let count = m.u8_at(
        manager
            .checked_add(0x29500)
            .context("particle manager size")?,
    )? as usize;
    ensure!(count != 0, "01360326 cleared the particle table");
    let at = field(m, manager, 0x29508 + 16 * lane)?;
    let mut bytes = vec![0; 128 * count];
    at.checked_add(bytes.len())
        .context("particle table range")?;
    m.read_gpu_input(at, &mut bytes)?;
    Ok(bytes)
}

// 01360318..52, wrapper +118 copies count*128 CPU bytes once for both walks.
pub(crate) fn table(m: &dyn TitleMemory) -> Result<Table> {
    let bytes = manager_bytes(m)?;
    let (resource, lease) = water_ocean_resources::constants(&bytes)?;
    Ok((resource, lease, 128))
}

pub(crate) fn build_row(
    m: &dyn TitleMemory,
    tls: usize,
    system: usize,
    emitter: usize,
    build: ParticleViewRow,
) -> Result<[u8; 0x180]> {
    let component = super::ptx_sprite::component(m, definition(m, emitter)?)?;
    let mut row = [0; 0x180];
    let argument = m.u32_at(m.global(0x0cdc6af0))?;
    // SAFETY: pinned CPU entry, engine pair and TLS remain live on the job thread.
    // 00821CA9 returns the row before touching the absent wrapper.
    unsafe {
        build(
            row.as_mut_ptr(),
            system,
            emitter,
            tls,
            argument,
            m.global(0x0cdc6b40),
            component,
        )
    };
    Ok(row)
}

fn sampled(m: &dyn TitleMemory, image: usize, tls: usize, emitter: usize) -> Result<NativeBinding> {
    let method = field(m, field(m, emitter, 0)?, 0x58)?;
    let root = if method == m.global(0x08d22400) {
        let ring = field(m, m.global_ptr(0x0e7996f8)?, 0x29550)?;
        let index = water_inputs::rotation_index(m, tls, ring, false)?;
        field(m, ring, index * 8)?
    } else {
        ensure!(
            method == m.global(0x08d23070),
            "unresolved viewport emitter method {method:x}"
        );
        m.global_ptr(0x0e774b18)?
    };
    buffer(image, field(m, root, 0x28)?)
}

fn constant(at: u32) -> Path {
    Path {
        user_sgpr: 0,
        chain: vec![(at, false)],
        byte: 0,
        dynamic: false,
    }
}

pub(crate) struct View<'a> {
    pub m: &'a dyn TitleMemory,
    pub image: usize,
    pub phase: usize,
    pub tls: usize,
    pub table: &'a Table,
    pub code: &'a Lowered,
    pub pipeline: &'a Arc<TiledPipeline>,
}
impl View<'_> {
    pub(crate) fn record(
        &self,
        emitter: usize,
        definition: usize,
        base: &[u8; 0x180],
        viewport: u8,
        groups: Groups,
    ) -> Result<()> {
        let Self {
            m,
            image,
            tls,
            phase,
            table,
            code,
            pipeline,
        } = *self;
        ensure!(viewport < 3, "particle viewport {viewport}");
        let mut inputs = Inputs::default();
        inputs.native(Path::user(0, 0), alias(m, image, 0x0e77bb88), false);
        inputs.add(Path::user(0, 0x10), Ok(table.clone()));
        inputs.native(Path::user(0, 0x20), sampled(m, image, tls, emitter), false);
        let indirect = m.u32_at(emitter.checked_add(0x370).context("viewport state")?)? != 0;
        let bank = if indirect { 0x0cdc6940 } else { 0x0cdc6910 };
        let at = bank + u32::from(viewport) * 8;
        inputs.native(
            Path::user(0, 0x30),
            (|| {
                let record = m.global_ptr(at + 0x78)?;
                let view = crate::startup_prim_rawview::acquire(image, record)?
                    .context("missing particle viewport bank")?;
                ensure!(
                    view.root == m.global_ptr(at + 0x60)?
                        && view.shape.class.element_stride() == 8
                        && view.shape.offset == 0,
                    "particle viewport {viewport} bank changed"
                );
                Ok(NativeBinding::Buffer {
                    owner: "particle viewport output",
                    buffer: view.buffer,
                    offset: view.offset,
                    range: view.range,
                    element_stride: Some(8),
                    shader_offset: view.shader_offset,
                    format: None,
                    lease: view,
                })
            })(),
            true,
        );
        inputs.cpu(constant(0x40), Ok(base));
        let projection = ptx_view_camera::projection(m, phase, tls, viewport);
        inputs.cpu(
            constant(0x48),
            projection
                .as_ref()
                .map(|p| &p[..])
                .map_err(|e| anyhow::anyhow!("{e:#}")),
        );
        let lane = (|| -> Result<_> {
            let lane = m.u8_at(
                m.global_ptr(0x0e791228)?
                    .checked_add(1)
                    .context("particle lane")?,
            )?;
            let at = field(m, emitter, 0x2d0 + 128 * usize::from(lane))?;
            let mut row = [0; 0x2d0];
            m.read_gpu_input(at, &mut row)?;
            Ok(row)
        })();
        inputs.cpu(
            constant(0x50),
            lane.as_ref()
                .map(|p| &p[..])
                .map_err(|e| anyhow::anyhow!("{e:#}")),
        );
        // The viewport shaders use only the explicit view index and lookup.
        // Never forward the wrapper pointer occupying the rest of the scratch.
        let row = ptx_sprite_view::view_row(m, definition, &[0; 0x180], u32::from(viewport));
        inputs.cpu(
            constant(0x58),
            row.as_ref()
                .map(|p| &p[..])
                .map_err(|e| anyhow::anyhow!("{e:#}")),
        );
        ensure!(
            inputs.errors.is_empty(),
            "viewport {viewport} resolved {} of 8, missing {:?}",
            inputs.resources.len(),
            inputs.errors
        );
        ptx_view_dispatch::record(
            image,
            code,
            pipeline,
            inputs.resources,
            &inputs.endpoints,
            launch(m, image, groups)?,
        )
    }
}

pub(crate) fn definition(m: &dyn TitleMemory, emitter: usize) -> Result<usize> {
    field(m, emitter, 0x80)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn manager_snapshot_uses_the_selected_lane_and_count() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0e7996f8), 0x10000)?;
        m.put_u64(m.g(0x0e791228), 0x50000)?;
        m.put_u8(0x50001, 1)?;
        m.put_u8(0x39500, 2)?;
        m.put_u64(0x39518, 0x60000)?;
        m.write(0x60000, &[7; 128])?;
        m.write(0x60080, &[9; 128])?;
        let rows = manager_bytes(&m)?;
        assert_eq!(rows.len(), 256);
        assert_eq!((rows[0], rows[127], rows[128], rows[255]), (7, 7, 9, 9));
        m.put_u8(0x39500, 0)?;
        assert!(manager_bytes(&m).is_err());
        Ok(())
    }
}
