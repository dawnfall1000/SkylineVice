//! 08210F05..082110C9. One water tint per active emitter.
use super::{
    water_inputs, water_ocean_resources, water_patch_record as patch, water_rdp_scene as scene,
};
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_deferred_tiled_vk::Resource,
    startup_effect_readiness::{EffectReadiness, PassStages, StageId},
    startup_output::startup_ptx_prerender,
    startup_reader_chokes::{self as chokes, Lease, NativeBinding},
    vk_device,
};
use anyhow::{Context, Result, ensure};
use ash::vk;
use std::collections::BTreeMap;
use sv_shader::{Lowered, ResourcePath};

const ID: StageId = StageId {
    family: 5,
    ordinal: 1123,
};
// Mounted table offset, class-zero hash and publication from 0386785A..78DF.
const IMAGES: [(u32, u32, u32); 4] = [
    (0x7a0, 0x1c190cd1, 0x0BF6_95FA),
    (0x1540, 0x9e8579c5, 0x0BF6_95FE),
    (0x900, 0x11c755b3, 0x0BF6_95F8),
    (0xf80, 0x47ec835d, 0x0BF6_95FC),
];

/// Class-zero semantic word published by 016523F0 for the shared water scene.
pub(crate) fn water_scene_word(hash: u32) -> Option<u32> {
    IMAGES
        .iter()
        .find_map(|&(_, key, word)| (key == hash).then_some(word))
}

/// Return the selected texture. The consumer resolves its own sampled view.
pub(crate) fn water_scene_texture(m: &dyn TitleMemory, tls: usize, hash: u32) -> Result<usize> {
    let word = water_scene_word(hash)
        .with_context(|| format!("unknown water scene semantic {hash:08X}"))?;
    let active = scene::active(m, tls)?;
    let texture = scene::texture(m, active, word)?;
    ensure!(
        texture != 0,
        "missing water scene texture {hash:08X} at {word:08X} active={active}"
    );
    Ok(texture)
}

pub(super) fn constant(offset: u32) -> ResourcePath {
    ResourcePath {
        user_sgpr: 0,
        chain: vec![(offset, false)],
        byte: 0,
        dynamic: false,
    }
}

pub(crate) fn lower(
    db: &EffectReadiness,
    enabled: vk_device::EnabledShaderFeatures,
) -> Result<Lowered> {
    let effect = db
        .effect("ptx_prerender")
        .context("missing particle effect")?;
    let pass = effect
        .passes
        .iter()
        .find(|p| matches!(p.stages,PassStages::Compute(id) if id==ID))
        .context("missing tint pass")?;
    ensure!(
        db.stage(ID).context("missing water tint shader")?.key == 0x0341a2cd54535878,
        "tint identity changed"
    );
    let input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, ID)?;
    let cs = crate::startup_sv_pixel_binding::lower_stage_with_reflection(
        &input,
        &sv_shader::Options::default(),
        &Default::default(),
        enabled,
    )?;
    // Verify the exact mounted linkage for every descriptor the shader reads.
    let mut ids = vec![
        (0, 0xcee40246, 2, 0),
        (1, 0x7adc29dd, 2, 16),
        (3, 0xb78c557c, 0, 0x1908),
        (3, 0xadedff3f, 0, 0x1928),
    ];
    ids.extend(IMAGES.map(|(at, hash, _)| (0, hash, 0, at)));
    let link = crate::startup_native_pass_slots::link_compute_stage(
        db,
        effect,
        "ptx_prerender",
        ID,
        &mut |class, hash| {
            ids.iter()
                .position(|v| v.0 == class && v.1 == hash)
                .map_or(0, |i| ((i + 1) as u16) << 2)
        },
    )?;
    let keys = link.keys();
    for (i, &(_, hash, user, offset)) in ids.iter().enumerate() {
        ensure!(
            keys.iter().any(|k| usize::from(k.slot) == i + 1
                && link.user[usize::from(k.stage)] == user
                && u32::from(k.dword) * 8 == offset),
            "CS1123 missing semantic {hash:08X} at {user}+{offset:x}"
        );
    }
    Ok(cs)
}

fn sampled(
    m: &dyn TitleMemory,
    image: usize,
    active: bool,
    semantic: u32,
) -> Result<NativeBinding> {
    let texture = scene::texture(m, active, semantic)?;
    texture_view(m, image, texture)
}

pub(super) fn texture_view(
    m: &dyn TitleMemory,
    image: usize,
    texture: usize,
) -> Result<NativeBinding> {
    ensure!(texture != 0, "no scene texture");
    let record = m.u64_at(texture.checked_add(0x28).context("texture overflow")?)? as usize;
    ensure!(record != 0, "no sample view for {texture:#x}");
    if let Some((binding, ty)) = chokes::resolve_binding_with_view_type(image, record)? {
        ensure!(
            ty.is_none_or(|t| t == vk::ImageViewType::TYPE_2D),
            "unexpected view {ty:?}"
        );
        return Ok(binding);
    }
    let token = m.u64_at(record.checked_add(0x18).context("texture token overflow")?)? as usize;
    crate::native_geometry::dictionary_image(
        Some(texture),
        record,
        token,
        vk::ImageViewType::TYPE_2D,
    )
}

fn bank(m: &dyn TitleMemory, image: usize, tls: usize) -> Result<NativeBinding> {
    let root = water_inputs::rotating_shell(m, tls, 0x0CDE_5C88)?;
    ensure!(root != 0, "missing rotating tint input");
    if let Some((alloc, size)) = sv_prim::startup_prim_misc::copy_root(image, root)? {
        ensure!(size == 8192, "unexpected particle bank size {size}");
        return Ok(NativeBinding::Buffer {
            owner: "ptx-tint",
            buffer: alloc.handle(),
            offset: 0,
            range: size,
            element_stride: Some(16),
            shader_offset: 0,
            format: None,
            lease: alloc,
        });
    }
    let record = m.u64_at(root.checked_add(0x28).context("bank view overflow")?)? as usize;
    chokes::resolve_binding(image, record)?
        .with_context(|| format!("unresolved tint bank {root:#x} view {record:#x}"))
}

pub(crate) fn record(m: &dyn TitleMemory, image: usize, tls: usize) -> Result<()> {
    let code = (|| -> Result<_> {
        let owner =
            startup_ptx_prerender::ptx_prerender(m.global(0))?.context("no ptx_prerender")?;
        ensure!(
            matches!(owner.pass(17,0).map(|p|&p.stages),Some(PassStages::Compute(id)) if *id==ID),
            "unexpected water tint selector"
        );
        lower(
            owner.readiness(),
            vk_device::required_shader_device()
                .context("missing tint device")?
                .1,
        )
    })();
    let mut errors = Vec::new();
    if let Err(e) = &code {
        errors.push(format!("shader: {e:#}"));
    }
    let mut resources = BTreeMap::new();
    let mut endpoints = Vec::new();
    let mut add = |path: ResourcePath, result: Result<(Resource, Lease)>, stride: u32| match result
    {
        Ok((r, l)) => {
            resources.insert(path.key(), (r, l, stride));
        }
        Err(e) => errors.push(format!("{}: {e:#}", path.key())),
    };
    let active = scene::active(m, tls)?;
    for (at, _, semantic) in IMAGES {
        add(
            ResourcePath::user(0, at),
            sampled(m, image, active, semantic).and_then(|n| {
                let (r, l, _) = patch::sampled(
                    &n,
                    active.then_some(match at {
                        0x7a0 | 0x900 => vk::Format::BC6H_UFLOAT_BLOCK,
                        _ => vk::Format::R16G16B16A16_SFLOAT,
                    }),
                )?;
                endpoints.push((n, false));
                Ok((r, l))
            }),
            0,
        );
    }
    // USER0[1908] reads 700h..74Bh of the CPU block. USER0[1928]
    // reads the first 32 bytes of a 48-byte rotating heightmap row.
    add(
        constant(0x1908),
        (|| {
            let mut bytes = [0u8; 0x750];
            m.read_gpu_input(m.global(0x0BE3_CE20), &mut bytes)?;
            water_ocean_resources::constants(&bytes)
        })(),
        0,
    );
    add(
        constant(0x1928),
        (|| {
            let row = water_inputs::rotating_shell(m, tls, 0x0BF6_9608)?;
            ensure!(row != 0, "missing heightmap row");
            water_ocean_resources::constants(&patch::address_prefix::<48>(m, row)?)
        })(),
        0,
    );
    let output = (|| {
        let root = m.global_ptr(0x0CDC_6A70)?;
        let record = m.global_ptr(0x0CDC_6A78)?;
        let view =
            crate::startup_prim_rawview::acquire(image, record)?.context("missing tint output")?;
        ensure!(
            root == view.root && view.shader_offset == 0 && view.range == 6144,
            "tint output changed"
        );
        Ok(NativeBinding::Buffer {
            owner: "ptx-tint",
            buffer: view.buffer,
            offset: view.offset,
            range: view.range,
            element_stride: Some(12),
            shader_offset: 0,
            format: None,
            lease: view,
        })
    })();
    for (at, n, size, stride) in [(0, bank(m, image, tls), 8192, 16), (16, output, 6144, 12)] {
        add(
            ResourcePath::user(2, at),
            n.and_then(|n| {
                endpoints.push((n.clone(), at != 0));
                patch::buffer(n, size, true)
            }),
            stride,
        );
    }
    ensure!(
        errors.is_empty(),
        "tint inputs {errors:?} resolved={:?}",
        resources.keys()
    );
    super::ptx_tint_dispatch::record(image, code?, resources, &endpoints)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_geometry::title_mem::FakeMemory;

    const TLS: usize = 0x10000;

    #[test]
    fn active_water_hashes_select_both_fields_of_each_scene_root() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u8(m.g(0x0BF6_9648), 2)?;
        m.put_u64(m.g(0x0BF6_9620), 0x20000)?;
        m.put_u64(m.g(0x0BF6_9638), 0x30000)?;
        for (hash, word, field, texture) in [
            (0x11c755b3, 0x0BF6_95F8, 0x20248, 0x40000),
            (0x47ec835d, 0x0BF6_95FC, 0x20018, 0x50000),
            (0x1c190cd1, 0x0BF6_95FA, 0x30248, 0x60000),
            (0x9e8579c5, 0x0BF6_95FE, 0x30018, 0x70000),
        ] {
            assert_eq!(water_scene_word(hash), Some(word));
            m.put_u64(field, texture)?;
            assert_eq!(water_scene_texture(&m, TLS, hash)?, texture as usize);
        }
        m.put_u64(0x30018, 0)?;
        assert!(water_scene_texture(&m, TLS, 0x9e8579c5).is_err());
        Ok(())
    }

    #[test]
    fn inactive_bank_uses_default_only_for_known_semantics() -> Result<()> {
        let mut m = FakeMemory::default();
        m.put_u8(m.g(0x0BF6_9648), 1)?;
        m.put_u32(m.g(0x0BF5_F4F4), 1)?;
        m.put_u64(m.g(0x0E76_9EF0), 0x20000)?;
        for (_, hash, _) in IMAGES {
            assert_eq!(water_scene_texture(&m, TLS, hash)?, 0x20000);
        }
        assert_eq!(water_scene_word(0), None);
        assert!(water_scene_texture(&m, TLS, 0).is_err());
        m.put_u64(m.g(0x0E76_9EF0), 0)?;
        assert!(water_scene_texture(&m, TLS, 0x11c755b3).is_err());
        Ok(())
    }
}
