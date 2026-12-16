//! Explicit slot owners for the 003130C2 capture block. Inputs come from
//! the active render job. Writes stay provisional until the whole pass is ready.
use super::{
    depth_lists::depth_first_root,
    mesh_draw::MeshletHeader,
    mesh_route::mesh_frame_row,
    title_mem::{self, ImageMemory, TitleMemory},
};
use crate::startup_native_pass_slots::engine_semantic_id;
use crate::startup_reader_draws::{
    self as draws, BufferSlice, ComputeBinds, DescriptorResource, DescriptorWrite, SlotKey,
    SlotTarget, Table, TexelBinding,
};
use crate::startup_sv_pixel_binding::binder::{self, BindPlan};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;

pub(crate) struct Inputs<'a> {
    pub image: usize,
    pub mem: &'a ImageMemory,
    pub wrapper: usize,
    pub material: usize,
    pub pass: usize,
    pub first: u32,
    pub count: u32,
}

// MainView callbacks 0648E8A0/D0 -> 00931B10. The discriminator
// is phase+8, not the per-worker phase array (which holds phase+12).
fn scene_texture(mem: &dyn TitleMemory) -> Result<usize> {
    let phase = mem.global_ptr(0x0BF0_4DF8)?;
    ensure!(phase != 0, "missing MainView phase");
    if mem.u32_at(phase + 8)? != 43
        && mem.u8_at(mem.global(0x0BF5_F4DC))? != 0
        && mem.u8_at(mem.global(0x0BF5_F4DE))? & 1 != 0
        && mem.f32_at(mem.global(0x09C7_A2DC))? > mem.f32_at(mem.global(0x0BF5_F4F0))?
    {
        let wrapper = mem.global_ptr(0x0BF6_9200)?;
        if wrapper != 0 {
            return Ok(mem.u64_at(wrapper + 8)? as usize);
        }
        return mem.global_ptr(0x0E76_9EF0);
    }
    mem.global_ptr(0x0E3D_1C40)
}

// 0093F135 and 00931B10 publish the same two scene resources for the
// setup dispatch and subsequent tessellated graphics reads.
pub(super) fn scene_input(
    mem: &dyn TitleMemory,
    image: usize,
    key: SlotKey,
) -> Result<Option<(usize, draws::SlotView)>> {
    let Some(hash) = scene_semantic(key.table) else { return Ok(None) };
    let id = engine_semantic_id(image, 0, hash);
    if id == 0 || id >> 2 != key.slot {
        return Ok(None);
    }
    let owner = if key.table == Table::A {
        mem.global_ptr(0x0BDB_0570)?
    } else {
        scene_texture(mem)?
    };
    ensure!(owner != 0, "missing scene owner for {key:?}");
    let record = mem.u64_at(owner.checked_add(0x28).context("scene owner overflow")?)? as usize;
    ensure!(record != 0, "missing scene record at {owner:#x}");
    let (native, shape) = crate::startup_reader_chokes::resolve_binding_with_view_type(image, record)?
        .with_context(|| format!("unowned scene record {record:#x} at {owner:#x}"))?;
    if key.table == Table::B {
        ensure!(shape == Some(vk::ImageViewType::TYPE_2D), "scene texture {record:#x} expected D2, got {shape:?}");
    } else {
        ensure!(matches!(native, crate::startup_reader_chokes::NativeBinding::Buffer { .. }),
            "scene structured input {record:#x} is not a buffer");
    }
    Ok(Some((record, draws::SlotView::Native(native))))
}

fn scene_semantic(table: Table) -> Option<u32> {
    match table {
        Table::A => Some(0xd00e_950b),
        Table::B => Some(0xbc85_1c9b),
        _ => None,
    }
}

fn validate_meshlets(header: MeshletHeader, range: u64, first: u32, count: u32) -> Result<()> {
    ensure!(
        count != 0
            && first.checked_add(count).is_some_and(|end| end <= header.count)
            && header.data_base() <= range,
        "meshlet span {first}+{count} outside {header:?} range={range}"
    );
    Ok(())
}

pub(super) fn meshlet_view(
    mem: &dyn TitleMemory,
    image: usize,
    wrapper: usize,
    first: u32,
    count: u32,
) -> Result<crate::startup_reader_chokes::NativeBinding> {
    ensure!(wrapper != 0, "missing meshlet wrapper");
    let head = mem.u64_at(wrapper)? as usize;
    ensure!(head != 0, "missing meshlet root");
    let record = mem.u64_at(head.checked_add(0x28).context("meshlet record overflow")?)? as usize;
    ensure!(record != 0, "missing meshlet record");
    let view = sv_prim::startup_rawview_pool::placed_view_snapshot(image, record)?
        .context("unplaced meshlet record")?;
    validate_meshlets(MeshletHeader::decode(&view.bytes)?, view.range, first, count)?;
    Ok(view.binding)
}

impl Inputs<'_> {
    fn one(
        &self,
        key: SlotKey,
        plan: &BindPlan,
        binding: u32,
        ty: vk::DescriptorType,
    ) -> Result<ComputeBinds> {
        let image = self.image;
        let matches = |class, hash| {
            let id = engine_semantic_id(image, class, hash);
            id != 0 && id >> 2 == key.slot
        };
        let mut out = ComputeBinds::default();
        let resource = match key.table {
            Table::C => {
                let [table, _, pool, _] =
                    crate::startup_meshlet_resources::tessellation_buffers(image)?;
                if matches(1, 0x37c6_86a1) && ty == vk::DescriptorType::STORAGE_BUFFER {
                    out.strides.push((binding, table.uint_stride()?));
                    let info = table.binding();
                    DescriptorResource::Buffer(BufferSlice {
                        buffer: info.buffer,
                        offset: info.offset,
                        range: info.range,
                        lease: table,
                    })
                } else if matches(1, 0xe75c_234d) && ty == vk::DescriptorType::STORAGE_TEXEL_BUFFER
                {
                    out.strides.push((binding, pool.uint_stride()?));
                    DescriptorResource::Texel(TexelBinding {
                        view: pool.uint_view().context("missing UINT pool")?,
                        format: vk::Format::R32_UINT,
                        lease: pool,
                    })
                } else {
                    bail!("unknown capture output {ty:?}");
                }
            }
            Table::A | Table::B if scene_semantic(key.table).is_some_and(|hash| matches(0, hash)) => {
                let (_, view) = scene_input(self.mem, image, key)?.context("scene semantic changed")?;
                // SAFETY: the resolved native lease is retained by the dispatch.
                return unsafe { draws::compute_descriptor_view(image, key, &plan.slots, view) };
            }
            Table::A if matches(0, 0xe0bf_99e7) => {
                let native = meshlet_view(self.mem, image, self.wrapper, self.first, self.count)?;
                return unsafe {
                    draws::compute_descriptor_view(
                        image,
                        key,
                        &plan.slots,
                        draws::SlotView::Native(native),
                    )
                };
            }
            Table::A if matches(0, 0x6e87_25e4) => {
                ensure!(
                    ty == vk::DescriptorType::STORAGE_BUFFER,
                    "non-storage first root"
                );
                DescriptorResource::Buffer(depth_first_root::acquire(self.mem)?)
            }
            Table::A if matches(0, 0x5ca7_cb60) => {
                // 003133A2 CS2319 reads section 1 of the active worker's terrain item (+D08).
                ensure!(ty == vk::DescriptorType::STORAGE_BUFFER, "unexpected terrain constant type");
                let ctx = sv_frame::thread_render_state::current().context("missing terrain capture context")?;
                let bytes = super::terrain_item::shadow_constants(self.mem, image, ctx, key.slot)?;
                out.strides.push((binding, 0x174));
                DescriptorResource::Buffer(draws::upload(image, &bytes, vk::BufferUsageFlags::STORAGE_BUFFER)?)
            }
            Table::F if matches(3, 0x9dbd_8609) => {
                let bytes = super::meshlet_constants::selected(self.mem, self.material, self.pass, key.slot)?;
                ensure!(ty == vk::DescriptorType::STORAGE_BUFFER, "unexpected material constant type");
                DescriptorResource::Buffer(draws::upload(image, &bytes, vk::BufferUsageFlags::STORAGE_BUFFER)?)
            }
            _ => {
                // Capture reads the active job block, not a separately selected compute item.
                let ctx =
                    sv_frame::thread_render_state::current().context("missing capture context")?;
                let mut selected = unsafe { draws::classify_slot(image, ctx, key) };
                if matches!(selected, draws::Classified::View(draws::SlotView::Null))
                    && key.table == Table::A
                {
                    let tls = title_mem::guest_tls().context("missing capture TLS")?;
                    if let Some(view) = mesh_frame_row::resolve(self.mem, tls, key)? {
                        selected = draws::Classified::View(view);
                    }
                }
                let view = match selected {
                    draws::Classified::View(view) => view,
                    draws::Classified::Stock => bail!("untranslated record"),
                    draws::Classified::Unresolved(e) => bail!("{e}"),
                };
                // SAFETY: the title worker owns the active block and lane until
                // the synchronous upload returns, including any pending bytes.
                return unsafe { draws::compute_descriptor_view(image, key, &plan.slots, view) };
            }
        };
        out.writes.push(DescriptorWrite {
            set: 0,
            binding,
            ty,
            resource,
            sampler: vk::Sampler::null(),
        });
        Ok(out)
    }

    pub(crate) fn resolve(&self, plan: &BindPlan) -> Result<ComputeBinds> {
        let mut out = ComputeBinds::default();
        let mut errors = Vec::new();
        for &(key, target) in &plan.slots {
            let SlotTarget::Descriptor { binding, ty, .. } = target else {
                ensure!(target == SlotTarget::Unused, "capture target {target:?}");
                continue;
            };
            let result = self.one(key, plan, binding, ty).and_then(|b| {
                for (_, index, native) in &b.natives {
                    let slot = plan
                        .bindings
                        .iter()
                        .find(|p| p.binding == *index)
                        .context("capture binding")?;
                    // prepare_capture checks component types after choosing the block's signature.
                    binder::check_native_shape(slot, native)?;
                }
                Ok(b)
            });
            match result {
                Ok(b) => {
                    out.writes.extend(b.writes);
                    out.natives.extend(b.natives);
                    out.strides.extend(b.strides);
                    out.leases.extend(b.leases);
                }
                Err(e) => errors.push(format!("{binding}/{:?}{}: {e:#}", key.table, key.slot)),
            }
        }
        ensure!(
            errors.is_empty(),
            "ready={:?} missing={}",
            out.writes.iter().map(|w| w.binding).collect::<Vec<_>>(),
            errors.join(", ")
        );
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::title_mem::FakeMemory;

    #[test]
    fn shadow_full_range_and_capture_blocks_require_the_placed_header() {
        let header = MeshletHeader { count: 33, vertex_index_dwords: 0 };
        let size = header.data_base();
        assert!(validate_meshlets(header, size, 0, 33).is_ok());
        assert!(validate_meshlets(header, size, 32, 1).is_ok());
        for (range, first, count) in [(size - 1, 0, 33), (size, 0, 34), (size, 32, 2),
                                     (size, 0, 0), (size, u32::MAX, 1)] {
            assert!(validate_meshlets(header, range, first, count).is_err());
        }
    }

    #[test]
    fn scene_selection_matches_phase_and_unordered_float_branch() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u64(m.g(0x0BF0_4DF8), 0x10000)?;
        m.put_u32(0x10008, 43)?;
        m.put_u64(m.g(0x0E3D_1C40), 1)?;
        assert_eq!(scene_texture(&m)?, 1);
        m.put_u32(0x10008, 22)?;
        m.put_u8(m.g(0x0BF5_F4DC), 1)?;
        m.put_u8(m.g(0x0BF5_F4DE), 1)?;
        m.put_f32(m.g(0x09C7_A2DC), 1.0)?;
        m.put_f32(m.g(0x0BF5_F4F0), f32::NAN)?;
        assert_eq!(scene_texture(&m)?, 1);
        m.put_f32(m.g(0x0BF5_F4F0), 0.0)?;
        m.put_u64(m.g(0x0BF6_9200), 0)?;
        m.put_u64(m.g(0x0E76_9EF0), 2)?;
        assert_eq!(scene_texture(&m)?, 2);
        m.put_u64(m.g(0x0BF6_9200), 0x20000)?;
        m.put_u64(0x20008, 3)?;
        assert_eq!(scene_texture(&m)?, 3);
        Ok(())
    }
}
