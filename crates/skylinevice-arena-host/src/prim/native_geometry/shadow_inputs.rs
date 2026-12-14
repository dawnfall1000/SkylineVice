//! VS5146 reads the scene pair, rotating root and placed meshlet view
//! selected by the same engine producers as CS2319. Keep these reads
//! independent of the two tessellation bank descriptors.
use crate::native_geometry::{
    depth_lists::{acquire_first_root, depth_storage},
    inline_vertex,
    mesh_draw::GEOMETRY_MESHLET_WRAPPER,
    meshlet_inputs, meshlet_slots,
    title_mem::{ImageMemory, PE_BIAS, TitleMemory},
};
use crate::startup_native_pass_slots::engine_semantic_id;
use crate::startup_reader_chokes::{ImageUse, NativeBinding};
use crate::startup_reader_draws::{
    BufferSlice, DescriptorResource, DescriptorWrite, SlotKey, SlotTarget, SlotView, Table,
};
use crate::startup_sv_pixel_binding::binder::{
    self, BindPlan, Class, PassUserData, PlannedBinding, Source,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_shader::{BindingDetail, Comp, DescKind, ImageDim};

#[derive(Default)]
pub(super) struct Resolved {
    pub(super) writes: Vec<DescriptorWrite>,
    pub(super) errors: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
enum Input {
    SceneBuffer,
    SceneTexture,
    FirstRoot,
    Meshlets,
}

impl Input {
    // Original mesh descriptor, engine block stage, byte offset and semantic.
    fn location(self) -> (u32, u8, u16, u32) {
        match self {
            Self::SceneBuffer => (14, 0, 0x90, 0xd00e_950b),
            Self::SceneTexture => (11, 0, 0x4e0, 0xbc85_1c9b),
            Self::FirstRoot => (6, 0, 0x240, 0x6e87_25e4),
            Self::Meshlets => (3, 1, 0x20, 0xe0bf_99e7),
        }
    }

    fn validate(self, row: &PlannedBinding, id: u16) -> Result<SlotKey> {
        let (_, stage, byte, hash) = self.location();
        let (table, class, ty, kind) = match self {
            Self::SceneTexture => (
                Table::B,
                Class::Image32,
                vk::DescriptorType::SAMPLED_IMAGE,
                DescKind::SampledImage {
                    dim: ImageDim::D2,
                    arrayed: false,
                    ms: false,
                    comp: Comp::Float,
                },
            ),
            _ => (
                Table::A,
                Class::Buffer16,
                vk::DescriptorType::STORAGE_BUFFER,
                DescKind::StorageBuffer,
            ),
        };
        let field = byte / 8;
        let key = SlotKey {
            stage,
            table,
            slot: id >> 2,
            dword: field,
        };
        let source = Source::Block {
            dword: if stage == 0 { 2 } else { 4 },
            field,
            class,
        };
        ensure!(
            id != 0
                && row.slot == Some(key)
                && row.source == source
                && row.stages == vk::ShaderStageFlags::MESH_EXT
                && row.ty == ty
                && row.kind == kind
                && row.detail == BindingDetail::Single
                && row.immutable.is_none(),
            "semantic {hash:08x} id={id:#x} expected {key:?} {source:?}, got {row:?}"
        );
        Ok(key)
    }

    fn destination(self, plan: &BindPlan, id: u16) -> Result<(&PlannedBinding, SlotKey)> {
        let row = mapped(plan, self.location().0)?;
        let binding = row.binding;
        let key = self.validate(row, id)?;
        let mut targets = plan.slots.iter().filter(|(slot, _)| *slot == key);
        let expected = SlotTarget::Descriptor {
            set: 0,
            binding,
            ty: row.ty,
            sampler: vk::Sampler::null(),
            shader_offset_ok: false,
        };
        ensure!(
            targets.next().map(|(_, t)| *t) == Some(expected) && targets.next().is_none(),
            "ambiguous or stale shadow target {key:?} binding={binding}"
        );
        Ok((row, key))
    }
}

fn mapped(plan: &BindPlan, original: u32) -> Result<&PlannedBinding> {
    let stage = plan.stage(vk::ShaderStageFlags::MESH_EXT)?;
    let mut remaps = stage.remap.iter().filter(|(src, _)| *src == original);
    let &(_, binding) = remaps.next().context("missing shadow remap")?;
    let mut rows = plan.bindings.iter().filter(|row| row.binding == binding);
    let row = rows.next().context("missing shadow destination")?;
    ensure!(
        remaps.next().is_none()
            && stage.remap.iter().filter(|(_, b)| *b == binding).count() == 1
            && rows.next().is_none(),
        "ambiguous shadow remap {original} -> {binding}"
    );
    Ok(row)
}

fn validate_vertex(row: &PlannedBinding, user: &PassUserData) -> Result<()> {
    ensure!(
        row.source == (Source::InlineBuffer { dword: 8 })
            && row.stages == vk::ShaderStageFlags::MESH_EXT
            && row.ty == vk::DescriptorType::STORAGE_BUFFER
            && row.kind == DescKind::StorageBuffer
            && row.detail == BindingDetail::Single
            && row.immutable.is_none()
            && row.slot.is_none()
            && user.inline_element(8) == Some((0, 0)),
        "expected the VS5146 USER[8] vertex buffer, got {row:?} inline={:?}",
        user.inline
    );
    Ok(())
}

// 0009BB22..34 resolves the Execute geometry. Its VB may differ from
// the geometry used to select the material during Prepare.
fn inline(
    mem: &ImageMemory,
    image: usize,
    geometry: usize,
    plan: &mut BindPlan,
    user: &PassUserData,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<Vec<DescriptorWrite>> {
    validate_vertex(mapped(plan, 4)?, user)?;
    ensure!(
        plan.bindings
            .iter()
            .filter(|row| matches!(row.source, Source::InlineBuffer { .. }))
            .count()
            == 1,
        "ambiguous VS5146 inline buffers"
    );
    plan.bind_inline_buffers(|row, _| {
        let (root, bytes) = meshlet_inputs::vertex(mem, geometry)?;
        let slice = inline_vertex::acquire(image, root, bytes)?;
        inline_vertex::check_descriptor(&slice, row.ty, limits)?;
        Ok(slice)
    })
}

fn meshlet_span(mem: &dyn TitleMemory, geometry: usize) -> Result<(usize, u32)> {
    ensure!(geometry != 0, "missing shadow geometry");
    let wrapper = mem.u64_at(
        geometry
            .checked_add(GEOMETRY_MESHLET_WRAPPER)
            .context("shadow geometry overflow")?,
    )? as usize;
    ensure!(wrapper != 0, "missing shadow wrapper");
    let count = mem.u32_at(wrapper.checked_add(8).context("shadow wrapper overflow")?)? & 0x7fff;
    ensure!(count != 0, "empty shadow meshlet span");
    Ok((wrapper, count))
}

fn resource(
    input: Input,
    mem: &ImageMemory,
    image: usize,
    geometry: &Result<usize>,
    row: &PlannedBinding,
    key: SlotKey,
) -> Result<DescriptorResource> {
    let native = match input {
        Input::FirstRoot => return Ok(DescriptorResource::Buffer(acquire_first_root(mem)?)),
        Input::SceneBuffer | Input::SceneTexture => {
            let (_, SlotView::Native(native)) =
                meshlet_slots::scene_input(mem, image, key)?.context("scene semantic changed")?
            else {
                bail!("missing native scene binding")
            };
            native
        }
        Input::Meshlets => {
            let geometry = *geometry.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
            let (wrapper, count) = meshlet_span(mem, geometry)?;
            meshlet_slots::meshlet_view(mem, image, wrapper, 0, count)?
        }
    };
    binder::check_native(row, &native)?;
    match native {
        NativeBinding::Buffer {
            buffer,
            offset,
            range,
            shader_offset,
            lease,
            ..
        } => {
            ensure!(
                shader_offset == 0,
                "unapplied shadow byte bias {shader_offset}"
            );
            Ok(DescriptorResource::Buffer(BufferSlice {
                buffer,
                offset,
                range,
                lease,
            }))
        }
        NativeBinding::Image {
            image, view, range, ..
        } => {
            ensure!(
                image != vk::Image::null()
                    && view != vk::ImageView::null()
                    && range.layer_count == 1
                    && range.level_count != 0,
                "invalid scene texture view"
            );
            Ok(DescriptorResource::Image {
                binding: native,
                layout_use: ImageUse::Sampled,
            })
        }
    }
}

pub(super) fn resolve(
    image: usize,
    geometry: Result<usize>,
    plan: &mut BindPlan,
    user: &PassUserData,
) -> Resolved {
    let mut out = Resolved::default();
    let mem = ImageMemory::live().and_then(|mem| {
        ensure!(
            image.checked_add(PE_BIAS) == Some(mem.global(0)),
            "shadow image changed"
        );
        Ok(mem)
    });
    let limits = crate::vk_device::with_startup_device(|instance, physical, _| {
        // SAFETY: queried on the physical device supplied by its live owner.
        Ok(unsafe { instance.get_physical_device_properties(physical) }.limits)
    });
    for input in [
        Input::SceneBuffer,
        Input::SceneTexture,
        Input::FirstRoot,
        Input::Meshlets,
    ] {
        let read = || -> Result<DescriptorWrite> {
            let mem = mem.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
            let id = engine_semantic_id(image, 0, input.location().3);
            let (row, key) = input.destination(plan, id)?;
            let resource = resource(input, mem, image, &geometry, row, key)?;
            if let DescriptorResource::Buffer(slice) = &resource {
                depth_storage::check(
                    slice,
                    limits.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?,
                )?;
            }
            Ok(DescriptorWrite {
                set: 0,
                binding: row.binding,
                ty: row.ty,
                sampler: vk::Sampler::null(),
                resource,
            })
        };
        match read() {
            Ok(write) => out.writes.push(write),
            Err(error) => out.errors.push(format!("VS5146 {input:?}: {error:#}")),
        }
    }
    let vertex = (|| inline(&mem?, image, geometry?, plan, user, &limits?))();
    match vertex {
        Ok(writes) => out.writes.extend(writes),
        Err(error) => out.errors.push(format!("VS5146 USER[8] vertex: {error:#}")),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    #[test]
    fn shadow_vertex_requires_first_inline_pointer_at_user_eight() {
        let mut user = PassUserData {
            inline: [Some((8, 1)), None],
            ..Default::default()
        };
        let mut row = PlannedBinding {
            binding: 17,
            ty: vk::DescriptorType::STORAGE_BUFFER,
            stages: vk::ShaderStageFlags::MESH_EXT,
            slot: None,
            immutable: None,
            source: Source::InlineBuffer { dword: 8 },
            detail: BindingDetail::Single,
            kind: DescKind::StorageBuffer,
        };
        assert!(validate_vertex(&row, &user).is_ok());
        user.inline = [Some((6, 2)), None];
        assert!(validate_vertex(&row, &user).is_err());
        user.inline = [None, Some((8, 1))];
        assert!(validate_vertex(&row, &user).is_err());
        user.inline = [Some((8, 1)), None];
        row.source = Source::InlineBuffer { dword: 6 };
        assert!(validate_vertex(&row, &user).is_err());
        row.source = Source::InlineBuffer { dword: 8 };
        row.ty = vk::DescriptorType::UNIFORM_BUFFER;
        assert!(validate_vertex(&row, &user).is_err());
        row.ty = vk::DescriptorType::STORAGE_BUFFER;
        row.stages = vk::ShaderStageFlags::FRAGMENT;
        assert!(validate_vertex(&row, &user).is_err());
    }

    #[test]
    fn shadow_meshlet_span_uses_the_live_wrapper_and_masks_flags() -> Result<()> {
        let mut mem = FakeMemory::default();
        mem.put_u64(0x10040, 0x20000)?;
        mem.put_u32(0x20008, 0xffff_8021)?;
        assert_eq!(meshlet_span(&mem, 0x10000)?, (0x20000, 33));
        mem.put_u32(0x20008, 0x8000)?;
        assert!(meshlet_span(&mem, 0x10000).is_err());
        mem.put_u64(0x10040, 0)?;
        assert!(meshlet_span(&mem, 0x10000).is_err());
        assert!(meshlet_span(&mem, usize::MAX).is_err());
        Ok(())
    }

    #[test]
    fn shadow_meshlet_semantic_requires_the_stage_one_buffer_field() -> Result<()> {
        let key = SlotKey {
            stage: 1,
            table: Table::A,
            slot: 73,
            dword: 4,
        };
        let mut row = PlannedBinding {
            binding: 17,
            ty: vk::DescriptorType::STORAGE_BUFFER,
            stages: vk::ShaderStageFlags::MESH_EXT,
            slot: Some(key),
            immutable: None,
            kind: DescKind::StorageBuffer,
            detail: BindingDetail::Single,
            source: Source::Block {
                dword: 4,
                field: 4,
                class: Class::Buffer16,
            },
        };
        assert_eq!(Input::Meshlets.validate(&row, 73 << 2)?, key);
        assert!(Input::Meshlets.validate(&row, 0).is_err());
        assert!(Input::Meshlets.validate(&row, 74 << 2).is_err());
        assert!(Input::FirstRoot.validate(&row, 73 << 2).is_err());
        row.slot = Some(SlotKey { stage: 0, ..key });
        assert!(Input::Meshlets.validate(&row, 73 << 2).is_err());
        row.slot = Some(key);
        row.source = Source::Block {
            dword: 4,
            field: 4,
            class: Class::Image32,
        };
        assert!(Input::Meshlets.validate(&row, 73 << 2).is_err());
        Ok(())
    }
}
