//! CS665 joins the instance and mesh indices packed by the culling stages.
//! Only the depth-pyramid selection at 024A0EFF has a current-frame owner.
use super::Storage;
use crate::native_geometry::title_mem::{ImageMemory, LaneSlot, TitleMemory, guest_tls, tls};
use crate::sched::startup_instance_culling::read_only::mesh_index;
use crate::startup_reader_chokes::Recording;
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::sync::Arc;
use sv_core::startup_guard_log::observe_once;
use sv_prim::startup_prim_misc::Plan;
use sv_prim::startup_prim_texfamily::acquire_sampled_view;

pub(super) struct Inputs {
    pub sources: Vec<vk::DescriptorBufferInfo>,
    pub strides: Vec<u32>,
    pub camera: [u8; 288],
    pub mode: u8,
    pub depth: vk::ImageView,
}

fn mesh_descriptor(
    buffer: vk::Buffer,
    plan: Plan,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<vk::DescriptorBufferInfo> {
    let alignment = limits.min_storage_buffer_offset_alignment.max(1);
    ensure!(
        buffer != vk::Buffer::null()
            && !plan.unbacked
            && plan.stride != 0
            && plan.byte_offset % alignment == 0
            && plan.byte_len != 0
            && plan.byte_len <= u64::from(limits.max_storage_buffer_range)
            && plan.byte_offset.checked_add(plan.byte_len).is_some(),
        "CS665 invalid mesh {buffer:?} {plan:?} alignment={alignment} limit={}",
        limits.max_storage_buffer_range
    );
    Ok(vk::DescriptorBufferInfo::default()
        .buffer(buffer)
        .offset(plan.byte_offset)
        .range(plan.byte_len))
}

fn descriptors(
    storage: &Storage,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<(Vec<vk::DescriptorBufferInfo>, Vec<u32>)> {
    let batch = &storage.prepared;
    let inputs = batch
        .inputs
        .as_ref()
        .context("missing CS665 instance source leases")?;
    let layout = storage
        .read_layout
        .as_ref()
        .context("missing CS665 packed layout")?;
    let n = inputs.leases.len();
    let meshes = batch.mesh_views.len();
    mesh_index(n, 0, meshes)?;
    let total = n + 1 + meshes;
    ensure!(
        total <= limits.max_per_stage_descriptor_storage_buffers as usize
            && total <= limits.max_descriptor_set_storage_buffers as usize,
        "CS665 source array {total} exceeds storage descriptor limits"
    );
    let mut strides = super::strides(&inputs.words, n)?;
    ensure!(
        strides[0] == layout.descriptors,
        "CS665 structured descriptor prefix disagrees with packed layout"
    );
    strides.try_reserve_exact(meshes)?;
    let mut sources = Vec::new();
    sources.try_reserve_exact(total)?;
    let whole = |buffer| {
        vk::DescriptorBufferInfo::default()
            .buffer(buffer)
            .range(vk::WHOLE_SIZE)
    };
    ensure!(
        layout.bytes != 0 && layout.bytes <= limits.max_storage_buffer_range,
        "CS665 blob size {}",
        layout.bytes
    );
    sources.push(whole(
        storage
            .read_only
            .as_ref()
            .context("missing CS665 blob")?
            .handle(),
    ));
    for (i, lease) in inputs.leases.iter().enumerate() {
        let buffer = lease
            .as_ref()
            .with_context(|| format!("missing CS665 source {i}"))?
            .handle();
        ensure!(buffer != vk::Buffer::null(), "CS665 null source {i}");
        sources.push(whole(buffer));
    }
    // PC94/110/148 share one descriptor array. Match the packed mesh
    // triples by local ID, preserving each initialized alias's byte range.
    for (i, view) in batch.mesh_views.iter().enumerate() {
        let id = u32::try_from(i + 1)?;
        let slot = mesh_index(n, id, meshes)?;
        ensure!(
            slot as usize == sources.len(),
            "CS665 mesh ID {id} maps to unexpected index {slot}"
        );
        let view = view
            .as_ref()
            .with_context(|| format!("missing CS665 mesh ID {id}"))?;
        sources.push(
            mesh_descriptor(view.buffer.handle(), view.plan, limits).with_context(|| {
                format!(
                    "CS665 mesh ID {id} binding 2[{slot}] generation={}",
                    view.alias_generation
                )
            })?,
        );
        strides.push(view.plan.stride);
    }
    strides[0] = u32::try_from(sources.len())?;
    Ok((sources, strides))
}

fn camera(
    mem: &dyn TitleMemory,
    tls_base: usize,
    work: usize,
) -> Result<([u8; 288], u8, [f32; 2])> {
    ensure!(
        tls_base >= tls::STACK && work != 0,
        "CS665 missing TLS or work"
    );
    let slot = LaneSlot::read(mem, tls_base)?.slot();
    ensure!(slot < 5, "CS665 projection row {slot} outside five rows");
    let mut bytes = [0u8; 288];
    let base = mem.global(sv_core::sym!("RetailCameraProjectionParameterRows") as u32);
    mem.read(
        base.checked_add(slot * 288)
            .context("CS665 camera row overflow")?,
        &mut bytes,
    )?;
    let extent = [0x44, 0x48].map(|i| f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()));
    ensure!(
        extent.iter().all(|v| v.is_finite() && *v > 0.),
        "CS665 row {slot} invalid extent {extent:?}"
    );
    let ptr = mem.u64_at(work.checked_add(8).context("CS665 work overflow")?)? as usize;
    ensure!(ptr != 0, "CS665 missing work camera at {work:#x}");
    // 0634E710 v57 reads decimal 1812 from the active camera.
    let mode = mem.u8_at(
        ptr.checked_add(0x714)
            .context("CS665 mode address overflow")?,
    )?;
    Ok((bytes, mode, extent))
}

fn depth_record(mem: &dyn TitleMemory, table: usize) -> Result<(usize, usize, u8, u32)> {
    ensure!(table != 0, "CS665 missing work table");
    let flags = mem.u8_at(table)?;
    ensure!(
        flags & 2 != 0,
        "CS665 F022B4A5 unowned black/null path table flags={flags:#x}"
    );
    let phase = mem.global_ptr(0x0D65_C1D0)?;
    ensure!(
        phase != 0,
        "CS665 F022B4A5 missing shared phase table flags={flags:#x}"
    );
    let shared = mem.u32_at(
        phase
            .checked_add(0x5E00)
            .context("CS665 shared phase overflow")?,
    )?;
    ensure!(
        shared & 8 != 0,
        "CS665 F022B4A5 unowned black/null path table flags={flags:#x} shared={shared:#x}"
    );
    let wrapper = mem.global_ptr(0x0B3E_FC98)?;
    ensure!(wrapper != 0, "CS665 missing pyramid wrapper");
    let backing = mem.u64_at(
        wrapper
            .checked_add(8)
            .context("CS665 pyramid wrapper overflow")?,
    )? as usize;
    let record = mem.global_ptr(0x0B3E_FCA0)?;
    ensure!(
        backing != 0
            && record != 0
            && mem.u64_at(
                backing
                    .checked_add(0x28)
                    .context("CS665 pyramid alias overflow")?
            )? as usize
                == record,
        "CS665 whole view mismatch wrapper={wrapper:#x} backing={backing:#x} record={record:#x}"
    );
    Ok((backing, record, flags, shared))
}

pub(super) fn capture(
    image: usize,
    rec: &mut Recording<'_>,
    storage: &Arc<Storage>,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<Inputs> {
    let mem = ImageMemory::live()?;
    let batch = &storage.prepared;
    let result = (|| -> Result<Inputs> {
        let (camera, mode, extent) =
            camera(&mem, guest_tls().context("CS665 no title TLS")?, batch.work)?;
        let (backing, record, flags, shared) = depth_record(&mem, batch.table)
            .with_context(|| format!("CS665 mode={mode} extent={extent:?}"))?;
        let layout = storage
            .read_layout
            .as_ref()
            .context("CS665 missing image layout")?;
        // The extra phase-22 worker view precedes the shared pair.
        // Match the live producer and verify the full pair below.
        let companion = layout
            .views.iter().find(|view| view.backing_key()==backing)
            .context("CS665 missing captured pyramid companion")?;
        let live = acquire_sampled_view(image, record, Some(backing))
            .context("CS665 F022B4A5 whole view")?;
        ensure!(
            companion.backing_key() == backing
                && companion.backing_generation() == live.backing_generation()
                && companion.view_generation() == live.view_generation()
                && companion.view() == live.view()
                && companion.image().image == live.image().image,
            "CS665 stale companion backing={backing:#x} record={record:#x}"
        );
        let (sources, strides) = descriptors(storage, limits)?;
        // Storage owns the prefix and every exact mesh allocation.
        (rec.retain)(storage.clone())?;
        super::prop_images::prepare(image, rec, batch.phase, batch.work, &layout.views)
            .context("CS665 current job65 depth receipt")?;
        let depth = companion.view();
        observe_once("CS665 descriptor inputs", u64::from(batch.phase), || {
            format!(
                "phase={} work={:#x} table_flags={flags:#x} shared_flags={shared:#x} mode={mode} extent={extent:?} backing={backing:#x} record={record:#x} depth={depth:?} sources={} mesh={} descriptors={}",
                batch.phase,
                batch.work,
                layout.descriptors - 1,
                batch.mesh_views.len(),
                sources.len()
            )
        });
        Ok(Inputs {
            sources,
            strides,
            camera,
            mode,
            depth,
        })
    })();
    if let Err(error) = &result {
        observe_once(
            "CS665 descriptor inputs unavailable",
            u64::from(batch.phase),
            || {
                format!(
                    "phase={} work={:#x} table={:#x} sources={:?} mesh={} {error:#}",
                    batch.phase,
                    batch.work,
                    batch.table,
                    batch.inputs.as_ref().map(|x| x.leases.len()),
                    batch.mesh_views.len()
                )
            },
        );
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;
    use ash::vk::Handle;
    use sv_prim::startup_prim_misc::Layout;

    #[test]
    fn cs665_mesh_descriptors_preserve_alias_ranges() -> Result<()> {
        let limits = vk::PhysicalDeviceLimits {
            min_storage_buffer_offset_alignment: 16,
            max_storage_buffer_range: 1024,
            ..Default::default()
        };
        let mut plan = Plan {
            layout: Layout::Structured,
            byte_offset: 32,
            byte_len: 512,
            stride: 16,
            unbacked: false,
        };
        let buffer = vk::Buffer::from_raw(1);
        let info = mesh_descriptor(buffer, plan, &limits)?;
        assert_eq!((info.buffer, info.offset, info.range), (buffer, 32, 512));
        assert_eq!(mesh_index(1194, 1, 1845)?, 1195);
        assert_eq!(mesh_index(1194, 1845, 1845)?, 3039);
        plan.byte_offset = 33;
        assert!(mesh_descriptor(buffer, plan, &limits).is_err());
        plan.byte_offset = 0;
        plan.byte_len = 2048;
        assert!(mesh_descriptor(buffer, plan, &limits).is_err());
        Ok(())
    }

    #[test]
    fn cs665_camera_slot_extent_and_mode() -> Result<()> {
        let mut m = FakeMemory::default();
        let base = 0x20000;
        m.put_u8(base - tls::LANE, 1)?;
        m.put_u8(base - tls::STACK, 2)?;
        m.put_u64(0x30008, 0x40000)?;
        m.put_u8(0x40714, 7)?;
        m.put_u8(0x40716, 1)?;
        let row = m.g(sv_core::sym!("RetailCameraProjectionParameterRows") as u32) + 3 * 288;
        m.put_f32(row + 0x44, 1280.)?;
        m.put_f32(row + 0x48, 720.)?;
        m.put_u8(row + 287, 99)?;
        let (bytes, mode, extent) = camera(&m, base, 0x30000)?;
        assert_eq!((bytes[287], mode, extent), (99, 7, [1280., 720.]));
        for invalid in [0., -1., f32::NAN, f32::INFINITY] {
            m.put_f32(row + 0x44, invalid)?;
            assert!(camera(&m, base, 0x30000).is_err());
        }
        Ok(())
    }

    #[test]
    fn cs665_depth_requires_both_gates_and_exact_record() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0D65_C1D0), 0x30000)?;
        m.put_u64(m.g(0x0B3E_FC98), 0x40000)?;
        m.put_u64(0x40008, 0x50000)?;
        m.put_u64(0x50028, 0x60000)?;
        m.put_u64(m.g(0x0B3E_FCA0), 0x60000)?;
        m.put_u8(0x20000, 4)?;
        m.put_u32(0x35E00, 8)?;
        assert!(depth_record(&m, 0x20000).is_err());
        m.put_u8(0x20000, 2)?;
        assert_eq!(depth_record(&m, 0x20000)?, (0x50000, 0x60000, 2, 8));
        m.put_u32(0x35E00, 0)?;
        assert!(depth_record(&m, 0x20000).is_err());
        m.put_u32(0x35E00, 8)?;
        m.put_u64(0x50028, 0x60010)?;
        assert!(depth_record(&m, 0x20000).is_err());
        Ok(())
    }
}
