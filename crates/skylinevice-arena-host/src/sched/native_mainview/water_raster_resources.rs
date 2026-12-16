//! Acquire only reflected slots. Keep every native lease alive through preparation.
use super::{water_patch_bank, water_patch_record, water_patch_texels};
use crate::{
    native_geometry::{self, title_mem::TitleMemory},
    startup_reader_chokes::NativeBinding,
    startup_reader_draws::{self as draws, Table},
    startup_sv_pixel_binding::binder::{self, BindPlan, PlannedBinding, StageProgram},
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::BTreeMap;
use sv_prim::bind_tables::{BindTables, Bound, SlotClass};

pub(crate) struct Inputs {
    pub native: BTreeMap<u32, NativeBinding>,
    pub(super) pairs: Option<(u32, water_patch_texels::Endpoint)>,
    pub strides: BTreeMap<(u32, u32), u32>,
    pub errors: Vec<String>,
    pub(super) placed: BTreeMap<u32, super::water_placement::WaterView>,
    pub(super) bank: Option<water_patch_bank::Inputs>,
    groups: Option<(usize, Vec<u8>)>,
}

impl Inputs {
    pub(crate) fn direct(native: BTreeMap<u32, NativeBinding>) -> Self {
        Self {
            native,
            pairs: None,
            strides: BTreeMap::new(),
            errors: vec![],
            placed: BTreeMap::new(),
            bank: None,
            groups: None,
        }
    }
}

fn slice(b: draws::BufferSlice, stride: Option<u32>) -> NativeBinding {
    NativeBinding::Buffer {
        owner: "water raster",
        buffer: b.buffer,
        offset: b.offset,
        range: b.range,
        shader_offset: 0,
        element_stride: stride,
        format: None,
        lease: b.lease,
    }
}

pub(super) struct Owner<'a> {
    pub m: &'a dyn TitleMemory,
    pub image: usize,
    pub tls: usize,
    pub receiver: usize,
    pub pass: u16,
    pub tables: &'a BindTables,
    pub users: &'a [u8],
    pub variation: usize,
    pub frame: sv_frame::FrameGeneration,
}

impl Owner<'_> {
    // The table bound to the shader must be the same snapshot used to
    // determine the reachable rows, regardless of descriptor ordering.
    fn groups<'a>(&self, out: &'a mut Inputs, view: usize) -> Result<&'a [u8]> {
        if out.groups.is_none() {
            out.groups = Some((
                view,
                water_patch_bank::snapshot(self.m, self.image, view, 0x20)?,
            ));
        }
        let (seen, data) = out.groups.as_ref().context("missing neighbor snapshot")?;
        ensure!(*seen == view, "conflicting neighbor views");
        Ok(data)
    }

    fn resolve(
        &self,
        b: &PlannedBinding,
        plan: &BindPlan,
        programs: &[StageProgram<'_>],
        out: &mut Inputs,
        direct: Option<(u32, u32)>,
    ) -> Result<()> {
        let Some(k) = b.slot else { return Ok(()) };
        let class = match k.table {
            Table::A | Table::B => SlotClass::C0,
            Table::C | Table::D => SlotClass::C12,
            Table::F => SlotClass::C3,
        };
        let entry = self
            .tables
            .gfx
            .get(class, k.slot.into())
            .context("absent slot")?;
        let user = self.users[k.stage as usize];
        let offset = u32::from(k.dword) * 8;
        // Direct draws omit the indirect prefix. Variation 2 USER4+20 is
        // temporal semantic 314B8C17, served by water_frame_buffer below.
        let row_offset = raster_row_offset(self.variation, direct, offset);
        let m = self.m;
        let image = self.image;
        let read = || binder::read_only_storage_buffer(plan, programs, k);
        let upload = |bytes: &[u8], stride| -> Result<_> {
            Ok(slice(
                draws::upload(image, bytes, vk::BufferUsageFlags::STORAGE_BUFFER)?,
                stride,
            ))
        };
        let n = match entry {
            Bound::Null => {
                ensure!(read(), "null slot requires a read-only buffer owner");
                slice(
                    native_geometry::water_frame_buffer(m, self.tls, image, k)?
                        .context("no frame source")?,
                    None,
                )
            }
            Bound::NativeSampledImage(f) | Bound::NativeBuffer(f) => f()?,
            Bound::Record(p) if k.table == Table::F => {
                ensure!(
                    read() && self.tables.gfx.pending_len(class, k.slot.into()) == Some(0),
                    "unsupported F pointer or pending data"
                );
                // VS6764 s94 from +10C8 reads through +57. The shared s14/s12
                // block at +10B8 reaches +28F in VS and +27F in PS6826.
                match (self.variation, direct, user, offset) {
                    (1, None, 2, 0x10c8) => upload(
                        &water_patch_record::address_prefix::<0x58>(m, p.get())?,
                        None,
                    )?,
                    (1, None, 2, 0x10b8) => upload(
                        &water_patch_record::address_prefix::<0x290>(m, p.get())?,
                        None,
                    )?,
                    // 07487391: VS6765 PC0084 reads +160..19F and
                    // PS6827 PC06A0 reads +1A0..1DF.
                    (2, Some(_), 4, 0x50) => upload(
                        &water_patch_record::address_prefix::<0x1e0>(m, p.get())?,
                        None,
                    )?,
                    // VS6779 +90/+98 and PS6836 +12C read the first
                    // block. +A0/+A00/+A08 read through +3B in the second.
                    (9, Some(_), 4, 0x30) => upload(
                        &water_patch_record::address_prefix::<0x1a0>(m, p.get())?,
                        None,
                    )?,
                    (9, Some(_), 4, 0x38) => upload(
                        &water_patch_record::address_prefix::<0x3c>(m, p.get())?,
                        None,
                    )?,
                    _ => bail!("unknown F address {user}+{offset:x}"),
                }
            }
            Bound::Record(p)
                if self.variation == 1 && user == 4 && k.table == Table::A && offset == 0 =>
            {
                ensure!(
                    b.ty == vk::DescriptorType::UNIFORM_TEXEL_BUFFER
                        && matches!(
                            b.kind,
                            sv_shader::DescKind::TexelBuffer {
                                storage: false,
                                comp: sv_shader::Comp::Uint
                            }
                        ),
                    "culled pairs need uint texels"
                );
                let count = m.u32_at(self.receiver + 0xa8)?;
                let writer = m.u64_at(self.receiver + 0xb8)? as usize;
                let endpoint =
                    water_patch_texels::read_patches(m, image, p.get(), writer, count, self.pass)?;
                ensure!(out.pairs.is_none(), "duplicate culled pair input");
                out.pairs = Some((b.binding, endpoint));
                return Ok(());
            }
            Bound::Record(p)
                if user == 4
                    && k.table == Table::A
                    && matches!(row_offset, Some(0 | 0x10 | 0x20)) =>
            {
                ensure!(read(), "mutable water rows");
                let stride = match row_offset {
                    Some(0) => 0x54,
                    Some(0x10) => 0x20,
                    _ => 0x1f0,
                };
                let data = if row_offset == Some(0x10) {
                    self.groups(out, p.get())?.to_vec()
                } else {
                    water_patch_bank::snapshot(m, image, p.get(), stride)?
                };
                if row_offset == Some(0) {
                    let neighbor_word = if direct.is_some() { 2 } else { 6 };
                    let neighbor = plan
                        .bindings
                        .iter()
                        .filter_map(|b| b.slot)
                        .find(|key| {
                            key.table == Table::A
                                && self.users[key.stage as usize] == 4
                                && key.dword == neighbor_word
                        })
                        .context("missing raster neighbor slot")?;
                    let Some(Bound::Record(record)) =
                        self.tables.gfx.get(SlotClass::C0, neighbor.slot.into())
                    else {
                        bail!("no neighbor view")
                    };
                    let groups = self.groups(out, record.get())?;
                    let (count, work) = if let Some((first, count)) = direct {
                        (
                            count,
                            super::water_raster_bank::direct_seeds(&data, first, count)?,
                        )
                    } else {
                        let root = m.u64_at(self.receiver + 0x50)? as usize;
                        ensure!(root != 0, "missing raster work root");
                        let view = m
                            .u64_at(root.checked_add(0x28).context("work view overflow")?)?
                            as usize;
                        let count = m.u32_at(self.receiver + 0x4c)?;
                        let work = sv_prim::startup_prim_misc::patch_work_words(
                            image, view, self.frame, count,
                        )?;
                        (count, work)
                    };
                    let bank = super::water_raster_bank::remap(&data, groups, &work, count)?;
                    let inputs = water_patch_bank::resolve_samples(image, bank, work)?;
                    for sample in &inputs.samples {
                        water_patch_record::sampled(sample, None)?;
                    }
                    let n = upload(&inputs.bank.records, Some(stride))?;
                    out.bank = Some(inputs);
                    n
                } else {
                    upload(&data, Some(stride))?
                }
            }
            Bound::Record(p) if matches!(k.table, Table::B | Table::D) => {
                use crate::sched::row252_placement::{
                    TransientKey, ViewRole, find_placed_transient,
                };
                use sv_shader::{Comp, DescKind, ImageDim};
                let (role, arrayed) = match (&b.kind, k.table) {
                    (
                        DescKind::SampledImage {
                            dim: ImageDim::D2,
                            arrayed,
                            ms: false,
                            comp: Comp::Float,
                        },
                        Table::B,
                    ) => (ViewRole::Sampled, *arrayed),
                    (
                        DescKind::StorageImage {
                            dim: ImageDim::D2,
                            arrayed: false,
                            comp: Comp::Uint,
                        },
                        Table::D,
                    ) if b.detail == sv_shader::BindingDetail::AtomicImageR32Uint => {
                        (ViewRole::Storage, false)
                    }
                    _ => bail!("unproven water image {:?} {:?}", b.kind, b.detail),
                };
                let record = p.get();
                record.checked_add(0x1f).context("water record overflow")?;
                let backing = m.u64_at(record + 8)? as usize;
                if !arrayed
                    && backing != 0
                    && find_placed_transient(image as *const u8, TransientKey::Guest { backing })?
                        .is_some()
                {
                    let v = super::water_placement::resolve(
                        image,
                        backing,
                        record,
                        role,
                        None,
                        u32::from(self.pass),
                    )?;
                    if role == ViewRole::Storage {
                        ensure!(
                            v.format == vk::Format::R32_UINT && v.range.level_count == 1,
                            "invalid water atomic image"
                        );
                    } else {
                        ensure!(
                            crate::native_post::compute::view_comp(v.format, v.range.aspect_mask)
                                == Some(Comp::Float),
                            "invalid water sampled format {:?}",
                            v.format
                        );
                    }
                    out.placed.insert(b.binding, v);
                    return Ok(());
                }
                let ty = if arrayed {
                    vk::ImageViewType::TYPE_2D_ARRAY
                } else {
                    vk::ImageViewType::TYPE_2D
                };
                match crate::startup_reader_chokes::resolve_binding_with_view_type(image, record)? {
                    Some((binding, actual)) => {
                        ensure!(
                            actual.is_none_or(|t| t == ty) && (!arrayed || actual == Some(ty)),
                            "expected {ty:?}, got {actual:?}"
                        );
                        binding
                    }
                    None if role == ViewRole::Sampled => {
                        let token = m.u64_at(record + 0x18)? as usize;
                        native_geometry::dictionary_image(None, record, token, ty)?
                    }
                    None => bail!("missing storage view {record:x} backing={backing:x}"),
                }
            }
            _ => water_patch_record::bound(image, entry)?,
        };
        binder::check_native(b, &n)?;
        if let NativeBinding::Buffer {
            range,
            shader_offset,
            ..
        } = &n
        {
            ensure!(
                *range != 0 && *shader_offset == 0,
                "invalid raster buffer {n:?}"
            );
        }
        out.native.insert(b.binding, n);
        Ok(())
    }

    pub fn acquire(&self, plan: &BindPlan, programs: &[StageProgram<'_>]) -> Inputs {
        self.acquire_route(plan, programs, None)
    }

    pub fn acquire_ortho(
        &self,
        plan: &BindPlan,
        programs: &[StageProgram<'_>],
        count: u32,
    ) -> Inputs {
        if self.variation != 9 {
            let mut out = Inputs::direct(BTreeMap::new());
            out.errors.push(format!(
                "water ortho requires variation 9, got {}",
                self.variation
            ));
            return out;
        }
        self.acquire_route(plan, programs, Some((0, count)))
    }

    pub fn acquire_secondary(
        &self,
        plan: &BindPlan,
        programs: &[StageProgram<'_>],
        first: u32,
        count: u32,
    ) -> Inputs {
        if self.variation != 2 {
            let mut out = Inputs::direct(BTreeMap::new());
            out.errors.push(format!(
                "secondary water requires variation 2, got {}",
                self.variation
            ));
            return out;
        }
        self.acquire_route(plan, programs, Some((first, count)))
    }

    fn acquire_route(
        &self,
        plan: &BindPlan,
        programs: &[StageProgram<'_>],
        direct: Option<(u32, u32)>,
    ) -> Inputs {
        let mut out = Inputs::direct(BTreeMap::new());
        for b in &plan.bindings {
            if let Err(e) = self.resolve(b, plan, programs, &mut out, direct) {
                out.errors
                    .push(format!("{} {:?}: {e:#}", b.binding, b.slot));
            }
        }
        for stage in &plan.stages {
            for (name, word) in &stage.strides {
                let stride = (|| -> Result<u32> {
                    let id = name
                        .strip_prefix("buffer_stride_")
                        .context("stride name")?
                        .parse::<u32>()?;
                    let binding = stage
                        .remap
                        .iter()
                        .find(|x| x.0 == id)
                        .context("missing stride binding")?
                        .1;
                    if out.pairs.as_ref().is_some_and(|p| p.0 == binding) {
                        return Ok(8);
                    }
                    match out.native.get(&binding) {
                        Some(NativeBinding::Buffer {
                            element_stride: Some(n),
                            ..
                        }) if *n > 0 => Ok(*n),
                        other => bail!("binding {binding} missing view stride {other:?}"),
                    }
                })();
                match stride {
                    Ok(n) => {
                        out.strides.insert((stage.flags.as_raw(), *word), n);
                    }
                    Err(e) => out.errors.push(format!("{:?} {name}: {e:#}", stage.flags)),
                }
            }
        }
        out
    }
}

fn raster_row_offset(variation: usize, direct: Option<(u32, u32)>, offset: u32) -> Option<u32> {
    match (variation, direct) {
        (1, None) => offset.checked_sub(0x20),
        (2, Some(_)) if matches!(offset, 0 | 0x10) => Some(offset),
        (9, Some((0, _))) => Some(offset),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secondary_rows_exclude_the_temporal_frame_buffer() {
        let span = Some((127, 1));
        for offset in [0, 0x10] {
            assert_eq!(raster_row_offset(2, span, offset), Some(offset));
            assert_eq!(raster_row_offset(9, Some((0, 1)), offset), Some(offset));
            assert_eq!(raster_row_offset(1, None, offset + 0x20), Some(offset));
        }
        assert_eq!(raster_row_offset(2, span, 0x20), None);
        assert_eq!(raster_row_offset(2, None, 0), None);
        assert_eq!(raster_row_offset(9, Some((0, 1)), 0x20), Some(0x20));
        assert_eq!(raster_row_offset(1, None, 0x40), Some(0x20));
    }
}
