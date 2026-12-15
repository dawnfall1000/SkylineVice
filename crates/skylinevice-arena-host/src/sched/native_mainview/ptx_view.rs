//! Job 82 second walk, after primary writes and before the final passes.
use super::{
    ptx_sprite::{Inputs, alias, buffer, field, launch},
    ptx_sprite_view, ptx_view_camera, ptx_view_dispatch, water_inputs, water_ocean_resources,
};
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_deferred_tiled_vk::{Resource, TiledPipeline},
    startup_output::startup_ptx_prerender::{ParticleViewRow, startup_ptx_mask::Groups},
    startup_prim_grid_roots as grids, startup_prim_rawview as raw,
    startup_reader_chokes::{Lease, NativeBinding},
};
use anyhow::{Context, Result, ensure};
use ash::vk;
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

// 025D4906..59 creates A4h-byte particle records. 00B8630D/4D
// selects the embedded sampled view of the first walk's writable root.
struct ParticleWriter {
    root: usize,
    generation: u64,
    window: vk::DescriptorBufferInfo,
    bias: u32,
    shape: raw::ViewShape,
}

fn inline_sampled(
    m: &dyn TitleMemory,
    root: usize,
    view: usize,
    backing: raw::RootBacking,
    writer: ParticleWriter,
) -> Result<NativeBinding> {
    ensure!(
        root != 0
            && root.checked_add(0x40) == Some(view)
            && field(m, root, 0x28)? == view
            && field(m, view, 8)? == root
            && m.u16_at(root + 0xe)? & 8 != 0,
        "invalid particle inline view {view:#x} on root {root:#x}"
    );
    let count = m.u32_at(root + 8)?;
    let stride = u32::from(m.u16_at(root + 0xc)?) & 0xfff;
    let bytes = u64::from(count) * u64::from(stride);
    ensure!(
        count != 0
            && stride == 0xa4
            && writer.shape.class.element_stride() == stride
            && writer.shape.records == count
            && writer.shape.offset == 0
            && writer.shape.range == bytes
            && writer.bias == 0,
        "particle root {root:#x} {count}x{stride:#x} differs from writer {:?} bias {}",
        writer.shape,
        writer.bias
    );
    ensure!(
        writer.root == root
            && writer.generation == backing.generation
            && writer.window.buffer == backing.buffer
            && backing.buffer != vk::Buffer::null()
            && writer.window.offset == backing.base
            && writer.window.range == bytes
            && backing.size == bytes
            && backing.base.checked_add(bytes).is_some(),
        "particle root {root:#x} generation {} {:?} {}+{} differs from writer {:#x} generation {} {:?}",
        backing.generation,
        backing.buffer,
        backing.base,
        backing.size,
        writer.root,
        writer.generation,
        writer.window
    );
    Ok(NativeBinding::Buffer {
        owner: "particle viewport input",
        buffer: backing.buffer,
        offset: backing.base,
        range: bytes,
        shader_offset: 0,
        element_stride: Some(stride),
        format: None,
        lease: backing.lease,
    })
}

fn sampled(m: &dyn TitleMemory, image: usize, tls: usize, emitter: usize) -> Result<NativeBinding> {
    let method = field(m, field(m, emitter, 0)?, 0x58)?;
    let (root, writer_cell) = if method == m.global(0x08d22400) {
        let ring = field(m, m.global_ptr(0x0e7996f8)?, 0x29550)?;
        let index = water_inputs::rotation_index(m, tls, ring, false)?;
        (
            field(m, ring, index * 8)?,
            ring.checked_add(0x40 + index * 8)
                .context("particle writer slot")?,
        )
    } else {
        ensure!(
            method == m.global(0x08d23070),
            "unresolved viewport emitter method {method:x}"
        );
        (m.global_ptr(0x0e774b18)?, m.global(0x0e774b20))
    };
    let view = field(m, root, 0x28)?;
    if root.checked_add(0x40) != Some(view) {
        return buffer(image, view);
    }
    let record = field(m, writer_cell, 0)?;
    let alias = raw::acquire(image, record)?
        .with_context(|| format!("particle view {view:#x} missing writer {record:#x}"))?;
    let backing = grids::resolve_root(image, root)
        .with_context(|| format!("particle view {view:#x} missing grid root {root:#x}"))?;
    inline_sampled(
        m,
        root,
        view,
        backing,
        ParticleWriter {
            root: alias.root,
            generation: alias.backing_generation,
            window: alias.descriptor(),
            bias: alias.shader_offset,
            shape: alias.shape,
        },
    )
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
    use ash::vk::Handle;

    const ROOT: usize = 0x10000;
    const VIEW: usize = ROOT + 0x40;

    fn inline_fixture() -> Result<(FakeMemory, raw::RootBacking, ParticleWriter)> {
        let mut m = FakeMemory::default();
        let inputs = grids::Inputs {
            count: 8,
            stride: 0xa4,
            kind: 1,
            source: 0,
            flags: 0x88,
            mode: 0,
            tag: 0x2d,
            alt_tag: 0,
            prior: 0,
        };
        m.write(ROOT, &grids::root_record(ROOT, 1, 2, &inputs, 0x20000))?;
        let backing = raw::RootBacking {
            buffer: vk::Buffer::from_raw(1),
            base: 256,
            size: 8 * 0xa4,
            generation: 19,
            lease: Arc::new(()),
        };
        let writer = ParticleWriter {
            root: ROOT,
            generation: backing.generation,
            window: vk::DescriptorBufferInfo::default()
                .buffer(backing.buffer)
                .offset(backing.base)
                .range(backing.size),
            bias: 0,
            shape: raw::ViewShape {
                offset: 0,
                range: backing.size,
                records: 8,
                class: raw::ViewClass::Structured { stride: 0xa4 },
            },
        };
        Ok((m, backing, writer))
    }

    #[test]
    fn particle_inline_sample_keeps_the_native_grid_lease() -> Result<()> {
        let (m, backing, writer) = inline_fixture()?;
        assert_eq!(m.u64_at(VIEW + 0x18)?, 0);
        let NativeBinding::Buffer {
            buffer,
            offset,
            range,
            element_stride,
            shader_offset,
            lease,
            ..
        } = inline_sampled(&m, ROOT, VIEW, backing.clone(), writer)?
        else {
            unreachable!()
        };
        assert_eq!(
            (buffer, offset, range),
            (backing.buffer, backing.base, backing.size)
        );
        assert_eq!((element_stride, shader_offset), (Some(0xa4), 0));
        assert!(Arc::ptr_eq(&lease, &backing.lease));
        Ok(())
    }

    #[test]
    fn particle_inline_sample_rejects_stale_or_partial_writes() -> Result<()> {
        for edit in [
            (|v: &mut ParticleWriter| v.root += 8) as fn(&mut ParticleWriter),
            |v| v.generation += 1,
            |v| v.window.buffer = vk::Buffer::from_raw(2),
            |v| v.window.offset += 4,
            |v| v.window.range -= 4,
            |v| v.bias = 4,
            |v| v.shape.offset = 4,
            |v| v.shape.records -= 1,
            |v| v.shape.range -= 4,
            |v| v.shape.class = raw::ViewClass::Structured { stride: 0xa0 },
        ] {
            let (m, backing, mut writer) = inline_fixture()?;
            edit(&mut writer);
            assert!(inline_sampled(&m, ROOT, VIEW, backing, writer).is_err());
        }
        for field in [ROOT + 8, ROOT + 0xc, ROOT + 0xe, ROOT + 0x28, VIEW + 8] {
            let (mut m, backing, writer) = inline_fixture()?;
            m.put_u8(field, 1)?;
            assert!(inline_sampled(&m, ROOT, VIEW, backing, writer).is_err());
        }
        let (m, mut backing, writer) = inline_fixture()?;
        backing.size += 4;
        assert!(inline_sampled(&m, ROOT, VIEW, backing, writer).is_err());
        Ok(())
    }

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
