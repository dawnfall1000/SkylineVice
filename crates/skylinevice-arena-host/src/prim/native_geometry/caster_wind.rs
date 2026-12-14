//! Wind resources selected before the 06348F7A array call.
use super::*;
use crate::native_geometry::{mesh_route::mesh_samplers, world_proxy};
use crate::startup_effect_readiness::PassStages;
use sv_shader::{DescKind, ImageDim};

pub(super) fn selected(packet: &Packet) -> Result<bool> {
    let plan = &packet.plan;
    let Some(expected) = crate::native_geometry::mesh_route::wind_depth_stage(plan.pass_ordinal)
    else {
        return Ok(false);
    };
    if plan.name != "trunk_wind" {
        return Ok(false);
    }
    let entry = plan.readiness.effect(plan.name).context("wind effect")?;
    let pass = entry
        .pass(packet.selector as usize, packet.relative as usize)
        .context("wind pass")?;
    let PassStages::Graphics {
        vertex,
        fragment: None,
        ..
    } = &pass.stages
    else {
        bail!("wind stage set changed")
    };
    let input = sv_shader::fxdb::pass_stage_input(&plan.readiness, &pass.stages, *vertex)?;
    ensure!(
        entry.ordinal == plan.effect_ordinal
            && pass.ordinal == plan.pass_ordinal
            && vertex.family == 0
            && (vertex.ordinal, sv_shader::fnv1a64(input.code)) == expected,
        "wind mesh publication changed"
    );
    Ok(true)
}

pub(super) fn samplers(
    image: usize,
    user: &PassUserData,
    plan: &mut BindPlan,
    programs: &[binder::StageProgram<'_>],
) -> Result<Vec<DescriptorWrite>> {
    let mut next = plan.clone();
    let mesh = programs
        .iter()
        .find(|p| p.flags == vk::ShaderStageFlags::MESH_EXT)
        .context("missing wind mesh program")?;
    let mut claims = mesh_samplers::claim(user, &mut next, std::slice::from_ref(mesh))?;
    claims.sort_unstable();
    ensure!(
        if mesh.lowered.key.ordinal == 6441 {
            claims == [(17, 64, false)]
        } else if mesh.lowered.key.ordinal == 6442 {
            claims == [(18, 64, false)]
        } else if mesh.lowered.key.ordinal == 484 {
            claims
                == [
                    (34, 66, false),
                    (35, 64, false),
                    (37, 65, false),
                    (38, 67, false),
                ]
        } else if mesh.lowered.key.ordinal == 6680 {
            claims
                == [
                    (32, 65, false),
                    (33, 64, false),
                    (34, 66, false),
                    (36, 67, false),
                ]
        } else {
            claims
                == [
                    (34, 65, false),
                    (35, 64, false),
                    (36, 66, false),
                    (38, 67, false),
                ]
        },
        "wind sampler claims {claims:?}"
    );
    let device = crate::vk_device::lock_renderer_pool()?
        .as_ref()
        .context("missing wind renderer")?
        .device
        .clone();
    let writes = mesh_samplers::writes(image, &device, &claims)?;
    *plan = next;
    Ok(writes)
}

pub(super) fn input(
    m: &dyn TitleMemory,
    image: usize,
    obj: usize,
    key: SlotKey,
    b: &PlannedBinding,
    plan: &BindPlan,
    programs: &[binder::StageProgram<'_>],
) -> Result<Option<NativeBinding>> {
    resolve(m, image, key, b, plan, programs, || {
        world_proxy::caster_key(m, obj)
    })
}

pub(super) fn billboard(
    m: &dyn TitleMemory,
    image: usize,
    wind_key: u64,
    key: SlotKey,
    b: &PlannedBinding,
    plan: &BindPlan,
    programs: &[binder::StageProgram<'_>],
) -> Result<Option<NativeBinding>> {
    if !matches!(
        (key.table, key.stage, key.dword),
        (Table::A, 1, 0) | (Table::B, 0, 184)
    ) {
        return Ok(None);
    }
    // VS17 takes its key from the selected billboard record at +10h.
    resolve(m, image, key, b, plan, programs, || Ok(Some(wind_key)))
}

fn resolve(
    m: &dyn TitleMemory,
    image: usize,
    key: SlotKey,
    b: &PlannedBinding,
    plan: &BindPlan,
    programs: &[binder::StageProgram<'_>],
    resource_key: impl FnOnce() -> Result<Option<u64>>,
) -> Result<Option<NativeBinding>> {
    let semantic = match (key.table, key.stage, key.dword) {
        (Table::A, 0, 96) => 0x0C2F_CF58,
        (Table::A, 1, 0) => 0x0D6F_F2D0,
        (Table::B, 1, 14 | 18) => 0x0CC6_5B58,
        (Table::B, 0, 184) => 0x0C03_6B2C,
        _ => return Ok(None),
    };
    let id = m.u16_at(m.global(semantic))?;
    ensure!(
        id != 0 && id >> 2 == key.slot,
        "wind semantic {semantic:x} changed to {id:x}"
    );
    if key.table == Table::A {
        ensure!(
            binder::read_only_storage_buffer(plan, programs, key),
            "wind storage access"
        );
        if key.stage == 0 {
            // 0149ECD7 publishes 16+8 bytes. 00927FC5..92800D selects
            // that row with stride 18h and one element.
            return cpu(image, m.global_ptr(0x0C2F_CF50)?, 1, 24).map(Some);
        }
    }
    let owner = if key.stage == 0 {
        // 00924BDB and 0648EDA6 pass this texture into 009316C0.
        m.global_ptr(0x0C02_F0E8)?
    } else {
        let Some(resource) = resource_key()? else {
            return Ok(None);
        };
        caster_wind_map::owner(m, resource, key.table)?
    };
    ensure!(owner != 0, "missing wind owner {key:?}");
    let record = m.u64_at(owner.checked_add(0x28).context("wind owner overflow")?)? as usize;
    if key.table == Table::A {
        return view(image, record)
            .map(Some)
            .with_context(|| format!("wind owner {owner:x} view {record:x}"));
    }
    let ty = match (key.stage, &b.kind) {
        (
            1,
            DescKind::SampledImage {
                dim: ImageDim::D1,
                arrayed: false,
                ms: false,
                ..
            },
        ) => vk::ImageViewType::TYPE_1D,
        (
            0,
            DescKind::SampledImage {
                dim: ImageDim::D2,
                arrayed: false,
                ms: false,
                ..
            },
        ) => vk::ImageViewType::TYPE_2D,
        _ => bail!("wind image {:?}", b.kind),
    };
    fixed_sampled_as(m, image, owner, record, ty)
        .map(Some)
        .with_context(|| format!("wind {ty:?} {owner:x} view {record:x}"))
}
