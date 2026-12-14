//! PS344 bindings supplied by the live 062FA06D context, before console packing.
use super::record::uploads::LightUploads;
use crate::{
    native_geometry::title_mem::TitleMemory,
    native_mainview::depth_processing,
    startup_deferred_tiled_vk::{Binding, Resource},
    startup_reader_chokes::{self, Lease, NativeBinding},
};
use crate::{native_mainview::water_placement::placed_binding, sched::row252_placement::ViewRole};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::sync::Arc;
use sv_prim::bind_tables::{BindTables, Bound, SlotClass};
use sv_shader::{Comp, DescKind, Descriptor};

pub(super) struct PixelInputs<'a> {
    pub image: usize,
    pub m: &'a dyn TitleMemory,
    pub tables: &'a BindTables,
    pub uploads: &'a LightUploads,
    pub rows: Option<&'a LightRows>,
    pub device: &'a ash::Device,
}

pub(super) struct LightRows {
    pub constants: sv_prim::bind_tables::RingSlice,
    pub vectors: sv_prim::bind_tables::RingSlice,
}

struct VectorView {
    device: ash::Device,
    view: vk::BufferView,
    _slice: sv_prim::bind_tables::RingSlice,
}
impl Drop for VectorView {
    fn drop(&mut self) {
        // The last descriptor lease still pins the ring page here.
        unsafe { self.device.destroy_buffer_view(self.view, None) }
    }
}

impl PixelInputs<'_> {
    fn inherited(&self, hash: u32) -> Result<NativeBinding> {
        let id = crate::startup_native_pass_slots::engine_semantic_id(self.image, 0, hash);
        ensure!(id != 0, "unregistered semantic {hash:x}");
        let slot = usize::from(id >> 2);
        let value = self
            .tables
            .gfx
            .get(SlotClass::C0, slot)
            .with_context(|| format!("unpublished {hash:x} slot {slot}"))?;
        match value {
            Bound::NativeSampledImage(get) | Bound::NativeBuffer(get) => get(),
            Bound::Record(record) if hash == 0x411d8e36 => {
                let wrapper = self.m.global_ptr(0xd6ff300)?;
                let backing = self.m.u64_at(wrapper + 8)? as usize;
                ensure!(
                    self.m.u64_at(backing + 0x28)? as usize == record.get(),
                    "stale proxy sample"
                );
                if let Some(binding) = sv_prim::startup_prim_keyedtarget::sampled_wrapper(
                    self.image,
                    backing,
                    wrapper,
                    record.get(),
                )? {
                    return Ok(binding);
                }
                placed_binding(self.image, backing, record.get(), ViewRole::Sampled, 70)
            }
            Bound::Record(record) => {
                if hash == 0x8b4f7d5f {
                    let root = self.m.global_ptr(0xb5e8ed0)?;
                    ensure!(
                        self.m.u64_at(root + 0x28)? as usize == record.get(),
                        "stale light row record"
                    );
                }
                startup_reader_chokes::resolve_binding(self.image, record.get())?
                    .context("missing proxy binding")
            }
            other => bail!(
                "semantic {hash:x} slot {slot} word={:#x} pending={:?}",
                other.word(),
                self.tables.gfx.pending_len(SlotClass::C0, slot)
            ),
        }
    }

    pub(super) fn resolve(
        &self,
        d: &Descriptor,
    ) -> Result<(Binding, Option<NativeBinding>, Option<u32>)> {
        let mut native = None;
        let mut stride = None;
        let path = &d.source;
        ensure!(!path.dynamic, "dynamic proxy input");
        let (resource, lease): (Resource, Lease) =
            match (path.user_sgpr, path.chain.as_slice(), path.byte) {
                (0 | 2, [], 0x20) => {
                    return Ok((self.uploads.proxy_texel(self.device, d)?, None, Some(4)));
                }
                (2, [], 0x10) => {
                    ensure!(
                        matches!(
                            d.kind,
                            DescKind::TexelBuffer {
                                storage: false,
                                comp: Comp::Float
                            }
                        ),
                        "expected float proxy vectors"
                    );
                    let s = &self.rows.context("no new vector publication")?.vectors;
                    stride = Some(16);
                    let format = vk::Format::R32G32B32A32_SFLOAT;
                    let info = vk::BufferViewCreateInfo::default()
                        .format(format)
                        .buffer(s.buffer)
                        .offset(s.offset)
                        .range(s.range);
                    // 062FA1E4 copies a whole number of 16-byte vectors into an aligned upload.
                    let view = unsafe { self.device.create_buffer_view(&info, None) }?;
                    (
                        Resource::Texel {
                            view,
                            format,
                            comp: Comp::Float,
                            components: 4,
                            storage: false,
                        },
                        Arc::new(VectorView {
                            device: self.device.clone(),
                            view,
                            _slice: s.clone(),
                        }),
                    )
                }
                (2, [(0xb8, false)], 0) => {
                    let s = &self.rows.context("no new proxy constants")?.constants;
                    ensure!(
                        d.kind == DescKind::StorageBuffer && !d.writable,
                        "expected read-only proxy constants"
                    );
                    (
                        Resource::Buffer(
                            vk::DescriptorBufferInfo::default()
                                .buffer(s.buffer)
                                .offset(s.offset)
                                .range(s.range),
                        ),
                        s.lease.clone(),
                    )
                }
                // 062FA082..FA0AC passes addresses of job+110,+108,+100, +F8 and +F0.
                (2, [], at @ (0x40 | 0x60)) => {
                    ensure!(
                        d.kind == DescKind::StorageBuffer && d.writable,
                        "expected writable tile mask"
                    );
                    let cell = if at == 0x40 { 0xb9aab00 } else { 0xb9aab10 };
                    let owner = crate::startup_row180_tiled_buffers::acquire(self.image, cell)?
                        .context("missing mask owner")?;
                    stride = Some(owner.geometry().1);
                    (
                        Resource::Buffer(
                            vk::DescriptorBufferInfo::default()
                                .buffer(owner.buffer())
                                .range(owner.byte_range()),
                        ),
                        owner,
                    )
                }
                (2, [], 0x50) => {
                    ensure!(
                        d.kind == DescKind::StorageBuffer && d.writable,
                        "expected writable bounds"
                    );
                    let i = self.m.u32_at(self.m.global(0xb9aae58))?;
                    ensure!(i == 0, "unowned bounds selector {i}");
                    let owner =
                        crate::startup_row180_mode2_buffers::acquire(self.image, 0xb9aad30)?
                            .context("missing bounds owner")?;
                    stride = Some(owner.geometry().1);
                    (Resource::Buffer(owner.binding()), owner)
                }
                (2, [], at @ (0x70 | 0x90)) => {
                    let token =
                        self.m
                            .global_ptr(if at == 0x70 { 0xb9aab78 } else { 0xb9aab18 })?;
                    let backing = self.m.u64_at(token + 8)? as usize;
                    let n = placed_binding(self.image, backing, token, ViewRole::Storage, 70)
                        .with_context(|| format!("storage {token:#x}"))?;
                    native = Some(n.clone());
                    let NativeBinding::Image { lease, format, .. } = &n else {
                        bail!("expected storage image")
                    };
                    ensure!(
                        at != 0x90 || *format == vk::Format::R32_UINT,
                        "atomic format {format:?}"
                    );
                    (
                        depth_processing::image_resource(&n, &d.kind)?,
                        lease.clone(),
                    )
                }
                (0, [], at @ (0 | 0x60 | 0xc0)) => {
                    ensure!(!d.writable, "writable inherited input");
                    let n = self.inherited(match at {
                        0 => 0x880b9f1c,
                        0x60 => 0x8b4f7d5f,
                        _ => 0x411d8e36,
                    })?;
                    if let NativeBinding::Buffer { element_stride, .. } = &n {
                        stride = *element_stride;
                        if at == 0x60 && stride.is_none() {
                            let root = self.m.global_ptr(0xb5e8ed0)?;
                            ensure!(
                                self.m.u32_at(root + 8)? == 0x180
                                    && self.m.u16_at(root + 0xc)? & 0xfff == 16,
                                "025229AF light row shape changed {n:?}"
                            );
                            let NativeBinding::Buffer { range, .. } = &n else {
                                unreachable!()
                            };
                            ensure!(*range == 0x180 * 16, "light row view {n:?}");
                            stride = Some(16);
                        }
                    }
                    native = Some(n.clone());
                    match &n {
                        NativeBinding::Buffer {
                            buffer,
                            offset,
                            range,
                            lease,
                            shader_offset: 0,
                            ..
                        } if d.kind == DescKind::StorageBuffer => (
                            Resource::Buffer(
                                vk::DescriptorBufferInfo::default()
                                    .buffer(*buffer)
                                    .offset(*offset)
                                    .range(*range),
                            ),
                            lease.clone(),
                        ),
                        NativeBinding::Image { lease, .. } if at == 0xc0 => (
                            depth_processing::image_resource(&n, &d.kind)?,
                            lease.clone(),
                        ),
                        _ => bail!("incompatible inherited input {n:?}"),
                    }
                }
                _ => bail!("unknown PS344 path {path:?}"),
            };
        Ok((
            Binding {
                source: path.clone(),
                binding: d.binding,
                resource,
                lease,
            },
            native,
            stride,
        ))
    }
}
