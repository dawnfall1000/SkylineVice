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

impl Inputs<'_> {
    fn meshlets(&self) -> Result<crate::startup_reader_chokes::NativeBinding> {
        let head = self.mem.u64_at(self.wrapper)? as usize;
        ensure!(head != 0, "missing capture meshlet root");
        let record = self.mem.u64_at(head + 0x28)? as usize;
        ensure!(record != 0, "missing meshlet record");
        let view = sv_prim::startup_rawview_pool::placed_view_snapshot(self.image, record)?
            .context("unplaced meshlet record")?;
        let header = MeshletHeader::decode(&view.bytes)?;
        ensure!(
            self.count != 0
                && self
                    .first
                    .checked_add(self.count)
                    .is_some_and(|end| end <= header.count)
                && header.data_base() <= view.range,
            "capture meshlet span {}+{} outside {:?}",
            self.first,
            self.count,
            header
        );
        Ok(view.binding)
    }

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
        let resource = match key.table {
            Table::C => {
                let [table, _, pool, _] =
                    crate::startup_meshlet_resources::tessellation_buffers(image)?;
                if matches(1, 0x37c6_86a1) && ty == vk::DescriptorType::STORAGE_BUFFER {
                    let info = table.binding();
                    DescriptorResource::Buffer(BufferSlice {
                        buffer: info.buffer,
                        offset: info.offset,
                        range: info.range,
                        lease: table,
                    })
                } else if matches(1, 0xe75c_234d) && ty == vk::DescriptorType::STORAGE_TEXEL_BUFFER
                {
                    DescriptorResource::Texel(TexelBinding {
                        view: pool.uint_view().context("missing UINT pool")?,
                        lease: pool,
                    })
                } else {
                    bail!("unknown capture output {ty:?}");
                }
            }
            Table::A if matches(0, 0xe0bf_99e7) => {
                let native = self.meshlets()?;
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
        let mut out = ComputeBinds::default();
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
                    binder::check_native(slot, native)?;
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
