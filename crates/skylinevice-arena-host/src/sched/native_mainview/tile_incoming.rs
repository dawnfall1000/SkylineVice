//! MV-14 inputs inherited from the graphics tables. The pass owner supplies
//! its projected constants, masks, sorted lights and scene reads separately.
use crate::{
    startup_reader_chokes::{self as chokes, NativeBinding},
    startup_reader_draws::Table,
    startup_sv_pixel_binding::binder::{self, BindPlan, PlannedBinding},
    startup_texel_views,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk::{self, DescriptorType as Ty};
use std::collections::{BTreeMap, BTreeSet};
use sv_prim::{
    bind_tables::{BindTables, Bound, SlotClass, resolve::transient_binding},
    startup_prim_texfamily::PLACEHOLDER_OWNER,
};
use sv_shader::BindingDetail as Detail;

fn class(table: Table) -> Result<SlotClass> {
    Ok(match table {
        Table::A | Table::B => SlotClass::C0,
        Table::C => SlotClass::C12,
        Table::F => SlotClass::C3,
        other => bail!("unsupported MV-14 input table {other:?}"),
    })
}

// Verify every local consumer, including bindings shared by the VS and PS.
// The linked plan alone does not carry the reflection write bit.
fn reflected(
    plan: &BindPlan,
    programs: &[binder::StageProgram<'_>],
    b: &PlannedBinding,
) -> Result<()> {
    ensure!(programs.len() == plan.stages.len(), "stage count mismatch");
    let mut seen = vk::ShaderStageFlags::empty();
    for (stage, program) in plan.stages.iter().zip(programs) {
        for &(local, relocated) in &stage.remap {
            if relocated != b.binding {
                continue;
            }
            let mut matching = program
                .lowered
                .descriptors
                .iter()
                .filter(|d| d.binding == local);
            let d = matching
                .next()
                .with_context(|| format!("missing {:?} descriptor {local}", stage.flags))?;
            ensure!(
                program.flags == stage.flags
                    && matching.next().is_none()
                    && d.set == 0
                    && !d.writable
                    && d.kind == b.kind
                    && d.detail == b.detail
                    && binder::descriptor_type(&d.kind) == b.ty,
                "incompatible or writable {:?} descriptor {local}: {d:?}",
                stage.flags
            );
            seen |= stage.flags;
        }
    }
    ensure!(
        !seen.is_empty() && seen == b.stages,
        "expected {:?} reads, found {seen:?}",
        b.stages
    );
    Ok(())
}

fn buffer_window(
    ty: Ty,
    offset: u64,
    range: u64,
    bias: u32,
    stride: Option<u32>,
    format: Option<vk::Format>,
) -> Result<()> {
    let bias = u64::from(bias);
    ensure!(
        offset.checked_add(range).is_some() && range > bias,
        "invalid buffer window {offset}+{bias} range {range}"
    );
    match ty {
        Ty::STORAGE_BUFFER => ensure!(bias == 0, "storage buffer shader offset {bias}"),
        Ty::UNIFORM_TEXEL_BUFFER => {
            let bytes = format
                .and_then(startup_texel_views::texel_bytes)
                .context("unknown sampled texel size")?;
            let size = u64::from(bytes);
            ensure!(
                stride.is_none_or(|s| s == bytes)
                    && (offset + bias).is_multiple_of(size)
                    && (range - bias).is_multiple_of(size),
                "incomplete {format:?} texel window {offset}+{bias} range {range} stride {stride:?}"
            );
        }
        _ => bail!("unsupported input buffer {ty:?}"),
    }
    Ok(())
}

fn check(b: &PlannedBinding, native: &NativeBinding) -> Result<()> {
    binder::check_native(b, native)?;
    match native {
        NativeBinding::Image {
            image,
            view,
            owner,
            range,
            ..
        } => ensure!(
            *owner != PLACEHOLDER_OWNER
                && *image != vk::Image::null()
                && *view != vk::ImageView::null()
                && range.level_count != 0
                && range.layer_count != 0,
            "invalid image {owner}"
        ),
        NativeBinding::Buffer {
            buffer,
            offset,
            range,
            shader_offset,
            element_stride,
            format,
            ..
        } => {
            ensure!(*buffer != vk::Buffer::null(), "null buffer");
            buffer_window(
                b.ty,
                *offset,
                *range,
                *shader_offset,
                *element_stride,
                *format,
            )?;
        }
    }
    Ok(())
}

pub(super) fn acquire(
    image: usize,
    tables: &BindTables,
    plan: &BindPlan,
    stages: &[binder::LoweredStage],
    reserved: &BTreeSet<u32>,
) -> Result<BTreeMap<u32, NativeBinding>> {
    let programs = stages
        .iter()
        .map(binder::LoweredStage::program)
        .collect::<Vec<_>>();
    let mut native = BTreeMap::new();
    let mut errors = Vec::new();
    for b in &plan.bindings {
        // tile_graphics::bank_slots matched both local count references and
        // verified the USER0+10h owner paths before this pass was selected.
        if reserved.contains(&b.binding)
            || (b.immutable.is_some() && b.ty == Ty::SAMPLER)
            || (matches!(b.source, binder::Source::Owner(_))
                && b.slot.is_none()
                && matches!(
                    b.detail,
                    Detail::RuntimeSampledImageArray { .. }
                        | Detail::RuntimeSampledImageCount { .. }
                ))
        {
            continue;
        }
        let result = (|| -> Result<NativeBinding> {
            reflected(plan, &programs, b)?;
            let k = b.slot.context("missing engine slot")?;
            let class = class(k.table)?;
            let slot = k.slot.into();
            let pending = tables.gfx.pending_len(class, slot);
            ensure!(
                pending == Some(0),
                "unavailable or pending publication {pending:?}"
            );
            let binding = match tables
                .gfx
                .get(class, slot)
                .context("outside graphics table")?
            {
                Bound::Transient(t) => transient_binding(t),
                Bound::NativeSampledImage(get) | Bound::NativeBuffer(get) => get()?,
                Bound::NativeStorage(storage) => {
                    ensure!(
                        !storage.access.writes(),
                        "writable native storage {}",
                        storage.owner
                    );
                    storage.binding()
                }
                Bound::Record(p) => {
                    let inline = if k.table == Table::A
                        && binder::read_only_storage_buffer(plan, &programs, k)
                    {
                        crate::native_geometry::mesh_route::resolve_bound_temporal(
                            image,
                            k,
                            p.get(),
                        )?
                    } else {
                        None
                    };
                    match inline {
                        Some(binding) => binding,
                        None => chokes::resolve_binding(image, p.get())?
                            .with_context(|| format!("unresolved record {p:?}"))?,
                    }
                }
                other => bail!("unresolved input {other:?}"),
            };
            check(b, &binding)?;
            Ok(binding)
        })();
        match result {
            Ok(binding) => {
                native.insert(b.binding, binding);
            }
            Err(e) => errors.push(format!("{} {:?} {:?}: {e:#}", b.binding, b.ty, b.slot)),
        }
    }
    if !errors.is_empty() {
        let resolved = plan
            .bindings
            .iter()
            .filter(|b| native.contains_key(&b.binding))
            .map(|b| (b.binding, b.ty, b.slot))
            .collect::<Vec<_>>();
        bail!("MV-14 incoming bindings {errors:?} (resolved {resolved:?})");
    }
    Ok(native)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_reads_consume_complete_texels_after_bias() {
        let read = |offset, range, bias, stride| {
            buffer_window(
                Ty::UNIFORM_TEXEL_BUFFER,
                offset,
                range,
                bias,
                stride,
                Some(vk::Format::R32_UINT),
            )
        };
        assert!(read(16, 12, 4, Some(4)).is_ok());
        assert!(read(16, 12, 4, None).is_ok());
        assert!(read(16, 12, 4, Some(8)).is_err());
        assert!(read(16, 12, 12, None).is_err());
        assert!(read(16, 11, 4, None).is_err());
        assert!(read(17, 12, 4, None).is_err());
        assert!(read(u64::MAX - 3, 12, 4, None).is_err());
        assert!(buffer_window(Ty::UNIFORM_TEXEL_BUFFER, 0, 4, 0, None, None).is_err());
    }

    #[test]
    fn storage_reads_use_the_declared_range_directly() {
        assert!(buffer_window(Ty::STORAGE_BUFFER, 16, 8, 0, None, None).is_ok());
        assert!(buffer_window(Ty::STORAGE_BUFFER, 16, 8, 4, None, None).is_err());
        assert!(buffer_window(Ty::STORAGE_BUFFER, 16, 0, 0, None, None).is_err());
        assert!(buffer_window(Ty::STORAGE_TEXEL_BUFFER, 16, 8, 0, None, None).is_err());
    }
}
