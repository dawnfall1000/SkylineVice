//! Wind resources selected before the 06348F7A array call.
use super::*;
use crate::native_geometry::{mesh_route::mesh_samplers, world_proxy};
use crate::startup_effect_readiness::PassStages;
use sv_shader::{DescKind, ImageDim};

pub(in crate::native_geometry::depth_lists) fn selected(packet: &Packet) -> Result<bool> {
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

// City134 range54 slice 3, list 12. The carried tree route pairs VS6470
// with PS6422 at technique 18, variation zero.
pub(in crate::native_geometry::depth_lists) fn direct_tree(packet: &Packet) -> Result<bool> {
    let plan = &packet.plan;
    if plan.name != "trees_standard_wind" || packet.selector != 18 || packet.relative != 0 {
        return Ok(false);
    }
    let entry = plan.readiness.effect(plan.name).context("direct tree effect")?;
    let pass = entry.pass(18, 0).context("direct tree pass")?;
    ensure!(
        entry.ordinal == 806 && plan.effect_ordinal == entry.ordinal
            && pass.ordinal == 22 && plan.pass_ordinal == pass.ordinal,
        "direct tree effect or pass changed"
    );
    let PassStages::Graphics { vertex, fragment: Some(pixel), .. } = &pass.stages else {
        bail!("direct tree stage set changed")
    };
    for (id, family, ordinal, key, fingerprint) in [
        (*vertex, 0u8, 6470u32, 0x37c0_21d8_9bb7_05d1u64, 0x2251_4ee0_97c5_7391u64),
        (*pixel, 1, 6422, 0x559b_3b20_dbf1_9802, 0xb043_8228_1719_a5fa),
    ] {
        let stage = plan.readiness.stage(id).context("missing direct tree stage")?;
        let input = sv_shader::fxdb::pass_stage_input(&plan.readiness, &pass.stages, id)?;
        ensure!(
            (id.family, id.ordinal, stage.key, sv_shader::fnv1a64(input.code))
                == (family, ordinal, key, fingerprint),
            "direct tree stage {id:?} publication changed"
        );
    }
    Ok(true)
}

pub(super) fn samplers(
    image: usize,
    user: &PassUserData,
    plan: &mut BindPlan,
    programs: &[binder::StageProgram<'_>],
) -> Result<Vec<DescriptorWrite>> {
    sampler_writes(image, user, plan, programs, false)
}

pub(in crate::native_geometry::depth_lists) fn direct_samplers(
    image: usize,
    user: &PassUserData,
    plan: &mut BindPlan,
    programs: &[binder::StageProgram<'_>],
) -> Result<Vec<DescriptorWrite>> {
    sampler_writes(image, user, plan, programs, true)
}

// Direct trunk pass 33 and tree pass 22 share the USER[0] sampler bank
// at +410/+400/+420/+430. The indirect queue relocates it differently.
fn sampler_claims_match(
    direct: bool,
    key: sv_shader::StageKey,
    claims: &[(u32, u32, bool)],
) -> bool {
    if direct {
        return key.family == 0 && matches!(key.ordinal, 6470 | 6680)
            && claims == [(30, 65, false), (31, 64, false), (32, 66, false), (34, 67, false)];
    }
    match key.ordinal {
        // Range 54, slice 2, pass 39. VS2076 reads USER0+400h and +420h.
        2076 => key.family == 0 && claims == [(22, 64, false), (23, 66, false)],
        1955 => key.family == 0 && claims.is_empty(),
        6441 => claims == [(17, 64, false)],
        6442 => claims == [(18, 64, false)],
        484 => claims == [(34, 66, false), (35, 64, false), (37, 65, false), (38, 67, false)],
        6680 => claims == [(32, 65, false), (33, 64, false), (34, 66, false), (36, 67, false)],
        _ => claims == [(34, 65, false), (35, 64, false), (36, 66, false), (38, 67, false)],
    }
}

#[test]
fn indirect_caster_mesh_samplers_match_the_mounted_pair_only() {
    let mesh = sv_shader::StageKey { family: 0, ordinal: 2076 };
    let empty = sv_shader::StageKey { ordinal: 1955, ..mesh };
    let pair = [(22, 64, false), (23, 66, false)];
    assert!(sampler_claims_match(false, mesh, &pair));
    assert!(sampler_claims_match(false, empty, &[]));
    assert!(!sampler_claims_match(false, mesh, &[]));
    assert!(!sampler_claims_match(false, empty, &pair));
    assert!(!sampler_claims_match(false, mesh, &pair[..1]));
    assert!(!sampler_claims_match(false, mesh, &[pair[0], pair[1], (24, 67, false)]));
    for wrong in [(24, 66, false), (23, 65, false), (23, 66, true)] {
        assert!(!sampler_claims_match(false, mesh, &[pair[0], wrong]));
    }
    for (key, claims) in [(mesh, pair.as_slice()), (empty, &[][..])] {
        assert!(!sampler_claims_match(true, key, claims));
        assert!(!sampler_claims_match(false, sv_shader::StageKey { family: 1, ..key }, claims));
    }
}

#[test]
fn direct_wind_passes_have_distinct_mesh_sampler_relocations_from_the_queue() {
    let key = sv_shader::StageKey { family: 0, ordinal: 6680 };
    let direct = [(30, 65, false), (31, 64, false), (32, 66, false), (34, 67, false)];
    let indirect = [(32, 65, false), (33, 64, false), (34, 66, false), (36, 67, false)];
    assert!(sampler_claims_match(true, key, &direct));
    assert!(sampler_claims_match(false, key, &indirect));
    assert!(!sampler_claims_match(true, key, &indirect));
    assert!(!sampler_claims_match(false, key, &direct));
    let tree = sv_shader::StageKey { ordinal: 6470, ..key };
    assert!(sampler_claims_match(true, tree, &direct));
    assert!(!sampler_claims_match(true, tree, &indirect));
    assert!(!sampler_claims_match(false, tree, &direct));
    assert!(!sampler_claims_match(true, sv_shader::StageKey { ordinal: 6682, ..key }, &direct));
    assert!(!sampler_claims_match(true, sv_shader::StageKey { family: 1, ..key }, &direct));
    let mut compare = direct;
    compare[0].2 = true;
    assert!(!sampler_claims_match(true, key, &compare));
    assert!(!sampler_claims_match(true, tree, &compare));
}

fn sampler_writes(
    image: usize,
    user: &PassUserData,
    plan: &mut BindPlan,
    programs: &[binder::StageProgram<'_>],
    direct: bool,
) -> Result<Vec<DescriptorWrite>> {
    let mut next = plan.clone();
    let mesh = programs
        .iter()
        .find(|p| p.flags == vk::ShaderStageFlags::MESH_EXT)
        .context("missing wind mesh program")?;
    let mut claims = mesh_samplers::claim(user, &mut next, std::slice::from_ref(mesh))?;
    claims.sort_unstable();
    ensure!(
        sampler_claims_match(direct, mesh.lowered.key, &claims),
        "wind sampler claims {} direct={direct} {claims:?}", mesh.lowered.key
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

pub(in crate::native_geometry::depth_lists) fn input(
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
        (Table::B, 1, 14 | 16 | 18) => 0x0CC6_5B58,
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
