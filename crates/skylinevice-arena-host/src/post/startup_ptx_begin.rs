//! 08210AAD..08210EA1. Resolve independent inputs before the first dispatch.
use super::{startup_ptx_mask, startup_ptx_reset};
use crate::native_geometry::title_mem::{ImageMemory, TitleMemory};
use crate::startup_prim_rawview::{NativeRawView, acquire};
use anyhow::{Context, Result, bail};
use std::sync::Arc;

fn output(m: &dyn TitleMemory, image: usize, cell: u32) -> Result<Arc<NativeRawView>> {
    let alias = m.global_ptr(cell)?;
    let root = m.global_ptr(cell - 8)?;
    let view =
        acquire(image, alias)?.with_context(|| format!("alias {alias:#x} root {root:#x}"))?;
    anyhow::ensure!(view.root == root, "alias {alias:#x} changed root");
    Ok(view)
}

use crate::{
    startup_deferred_tiled_vk::Resource,
    startup_reader_chokes::{Lease, NativeBinding},
    startup_texel_views as tex,
};
use anyhow::ensure;
use ash::vk;
use std::collections::BTreeMap;
type Endpoint = (Resource, Lease, vk::DescriptorBufferInfo, u32);

/// Typed particle texel views (owner-created here and the dedicated typed roots).
/// The lowering's component type follows it (AA3c).
const TYPED_FORMAT: vk::Format = vk::Format::R32_UINT;

fn texel(
    info: vk::DescriptorBufferInfo,
    lease: Lease,
    storage: bool,
    allocation: Option<&sv_vkcore::vk_buffers::OwnedBuffer>,
) -> Result<Endpoint> {
    let format = TYPED_FORMAT;

    let binding = NativeBinding::Buffer {
        owner: "ptx-prerender",
        buffer: info.buffer,
        offset: info.offset,
        range: info.range,
        element_stride: Some(4),
        shader_offset: 0,
        format: Some(format),
        lease,
    };
    let v = if let Some(a) = allocation {
        tex::provide_owned(&binding, vk::DescriptorType::UNIFORM_TEXEL_BUFFER, a)?
    } else {
        tex::provide(
            &binding,
            if storage {
                vk::DescriptorType::STORAGE_TEXEL_BUFFER
            } else {
                vk::DescriptorType::UNIFORM_TEXEL_BUFFER
            },
        )?
    };
    Ok((
        Resource::Texel {
            view: v.view,
            format,
            comp: crate::startup_sv_pixel_binding::binder::format_component(format),
            components: 1,
            storage,
        },
        v.lease,
        info,
        4,
    ))
}

fn emitter_mask(words: [u32; 16]) -> Result<Endpoint> {
    let bytes = words.map(u32::to_le_bytes);
    let allocation = crate::vk_device::with_startup_device(|instance, physical, device| {
        // SAFETY: private coherent allocation on this device until publication.
        unsafe {
            let mut buf = sv_vkcore::vk_buffers::OwnedBuffer::allocate(
                device,
                &instance.get_physical_device_memory_properties(physical),
                64,
                vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            buf.write_full(bytes.as_flattened())?;
            Ok(Arc::new(buf))
        }
    })?;
    let info = vk::DescriptorBufferInfo::default()
        .buffer(allocation.handle())
        .range(64);
    texel(info, allocation.clone(), false, Some(&allocation))
}

fn endpoint(
    m: &dyn TitleMemory,
    image: usize,
    cell: u32,
    bytes: u64,
    stride: u32,
    typed: Option<bool>,
) -> Result<Endpoint> {
    let v = output(m, image, cell)?;
    ensure!(
        v.shader_offset == 0 && v.range == bytes,
        "unexpected window {:?} size {}",
        v.shape,
        v.range
    );
    let info = v.descriptor();
    if let Some(storage) = typed {
        let (root, usage) = crate::startup_prim_grid_roots::dedicated_root(image, v.root)
            .context("missing typed particle root")?;
        ensure!(
            root.buffer == v.buffer
                && root.generation == v.backing_generation
                && usage.contains(if storage {
                    vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER
                } else {
                    vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER
                })
                && matches!(
                    v.shape.class,
                    crate::startup_prim_rawview::ViewClass::Typed {
                        format: TYPED_FORMAT,
                        stride: 4,
                        ..
                    }
                ),
            "particle typed root changed at {cell:08X}"
        );
        tex::mark_texel_capable(v.buffer, Arc::downgrade(&root.lease));
        return texel(info, v, storage, None);
    }
    Ok((Resource::Buffer(info), v, info, stride))
}

// Identity of each engine publication, in local endpoint order. Resolve
// the descriptor byte positions from the actual mounted side records.
fn paths(db: &crate::startup_effect_readiness::EffectReadiness) -> Result<[u32; 7]> {
    use super::{MAIN_RESOURCES as R, MAIN_SAMPLERS as S, SHARED_RESOURCES as SH};
    let names = [
        (0, SH[5]),
        (0, R[2]),
        (0, R[1]),
        (1, S[8]),
        (1, S[10]),
        (1, S[12]),
        (1, S[13]),
    ];
    linked_paths(db, 1124, names)
}

fn linked_paths<const N: usize>(
    db: &crate::startup_effect_readiness::EffectReadiness,
    ordinal: u32,
    names: [(u8, u32); N],
) -> Result<[u32; N]> {
    let e = db
        .effect(super::EFFECT_NAME)
        .context("missing particle declarations")?;
    let link = crate::startup_native_pass_slots::link_compute_stage(
        db,
        e,
        super::EFFECT_NAME,
        crate::startup_effect_readiness::StageId { family: 5, ordinal },
        &mut |class, hash| {
            names
                .iter()
                .position(|v| *v == (class, hash))
                .map_or(0, |i| ((i + 1) as u16) << 2)
        },
    )?;
    let mut paths = [u32::MAX; N];
    for key in link.keys() {
        ensure!(
            link.user[usize::from(key.stage)] == 0 && (1..=N).contains(&usize::from(key.slot)),
            "unresolved CS{ordinal} slot {key:?}"
        );
        let at = &mut paths[usize::from(key.slot) - 1];
        ensure!(*at == u32::MAX, "duplicate CS{ordinal} slot {key:?}");
        *at = u32::from(key.dword) * 8;
    }
    ensure!(
        !paths.contains(&u32::MAX),
        "incomplete CS{ordinal} links {paths:x?}"
    );
    Ok(paths)
}

pub(crate) fn record(image: usize, tls: usize, phase: usize) -> Result<()> {
    let m = ImageMemory::live()?;
    let mut resources = BTreeMap::new();
    let mut errors = Vec::new();
    let mask = startup_ptx_mask::select(&m, tls).and_then(emitter_mask);
    match mask {
        Ok(v) => {
            resources.insert(2, v);
        }
        Err(e) => errors.push(format!("mask {e:#}")),
    }
    // Two structured inputs, the mask at index 2 and the four aliases
    // selected at 08210DD4..08210E40. Descriptor order comes from paths().
    for (i, cell, bytes, stride) in [
        (0, 0x0E77_BB88, 4096, 8),
        (1, 0x0E77_CBA8, 4, 4),
        (3, 0x0CDC_6A48, 16384, 4),
        (4, 0x0CDC_6A68, 32, 4),
        (5, 0x0CDC_6A28, 6144, 4),
        (6, 0x0CDC_6A38, 12288, 8),
    ] {
        match endpoint(&m, image, cell, bytes, stride, (i == 5).then_some(true)) {
            Ok(v) => {
                resources.insert(i, v);
            }
            Err(e) => errors.push(format!("{cell:08X}: {e:#}")),
        }
    }
    let code = (|| -> Result<_> {
        let owner = super::ptx_prerender(m.global(0))?.context("missing ptx_prerender")?;
        ensure!(
            matches!(owner.pass(0,0).map(|p|&p.stages), Some(crate::startup_effect_readiness::PassStages::Compute(id)) if (id.family,id.ordinal)==(5,1124)),
            "unexpected begin selector"
        );
        let (device, enabled) =
            crate::vk_device::required_shader_device().context("missing particle device")?;
        let offsets = paths(owner.readiness())?;
        Ok((device, offsets, lower_begin(owner.readiness(), enabled, &offsets)?))
    })();
    if let Err(e) = &code {
        errors.push(format!("shader: {e:#}"));
    }
    startup_ptx_reset::record_job_reset(image)
        .with_context(|| format!("08210AAD reset, CS1124 inputs {errors:?}"))?;
    ensure!(
        errors.is_empty(),
        "CS1136 recorded, CS1124 inputs {errors:?}"
    );
    let (device, paths, code) = code?;
    let resources = resources
        .into_iter()
        .map(|(i, v)| (sv_shader::ResourcePath::user(0, paths[i]).key(), v))
        .collect();
    super::startup_ptx_dispatch::record(super::startup_ptx_dispatch::Pass::Begin, device, code, resources)
        .context("CS1136 recorded, CS1124 dispatch")?;
    let count = startup_ptx_mask::loop_count(&m)?;
    crate::native_mainview::ptx_tint::record(&m, image, tls)
        .context("CS1136 and CS1124 recorded, CS1123 water tint")?;
    if count > 0 {
        use crate::native_mainview::{ptx_sprite, ptx_view};
        let owner = super::ptx_prerender(m.global(0))?.context("missing particle selectors")?;
        let table = ptx_view::table(&m);
        let mut programs = BTreeMap::new();
        let mut primary = BTreeMap::new();
        let mut stages = BTreeMap::new();
        let mut failures = Vec::new();
        // Keep list order even when adjacent pairs alternate between sprite and trail.
        // Cache only pipelines. Bindings and CPU rows belong to one emitter.
        for (system, emitter) in startup_ptx_mask::pairs(&m, tls, count)? {
            let result = (|| -> Result<()> {
                let def = ptx_view::definition(&m, emitter)?;
                let slot = if m.u8_at(def.checked_add(0x411).context("particle kind")?)? == 0 {
                    1
                } else {
                    2
                };
                let pass = owner.pass(slot, 0).context("missing particle selector")?;
                let crate::startup_effect_readiness::PassStages::Compute(id) = pass.stages else {
                    bail!("particle selector not compute")
                };
                ensure!(
                    (id.family, id.ordinal) == (5, 1124 + slot as u32),
                    "unexpected primary particle selector"
                );
                let bytes =
                    ptx_sprite::build_row(phase, &m, tls, system, emitter, def, owner.build_row);
                let program = programs
                    .entry(id.ordinal)
                    .or_insert_with(|| prewarm(owner.readiness(), id.ordinal));
                let (code, pipeline) = program.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
                let sprite = ptx_sprite::Sprite {
                    m: &m,
                    image,
                    tls,
                    phase,
                    code,
                    pipeline,
                    table: table.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?,
                };
                sprite.record(
                    emitter,
                    def,
                    bytes.as_ref().map_err(|e| anyhow::anyhow!("{e:#}")),
                )?;
                *primary.entry(id.ordinal).or_insert(0usize) += 1;
                Ok(())
            })();
            if let Err(e) = result {
                failures.push(format!("primary {emitter:x}: {e:#}"));
            }
        }
        ensure!(
            failures.is_empty(),
            "00B7DE20 completed {primary:?}, errors {failures:?}"
        );
        // 082113xx rereads handles after all primary writes. Build each light
        // row once, even if the group test suppresses all its dispatches.
        for (system, emitter, selector, force) in startup_ptx_mask::selected(&m, tls, count)? {
            let def = ptx_view::definition(&m, emitter)?;
            let base = ptx_view::build_row(&m, tls, system, emitter, owner.build_view_row)?;
            let pass = owner
                .pass(usize::from(selector), 0)
                .context("missing viewport selector")?;
            let crate::startup_effect_readiness::PassStages::Compute(id) = pass.stages else {
                bail!("particle viewport not compute")
            };
            ensure!(
                (id.family, id.ordinal) == (5, 1124 + u32::from(selector)),
                "unexpected viewport selector"
            );
            let indirect = m.u32_at(emitter.checked_add(0x370).context("particle state")?)? != 0;
            for (index, enabled) in startup_ptx_mask::enabled_views(&m, emitter, selector)?
                .into_iter()
                .enumerate()
            {
                if !enabled {
                    continue;
                }
                let Some(groups) = startup_ptx_mask::groups(&m, emitter, indirect, force)? else {
                    continue;
                };
                let viewport = index as u8;
                let result = (|| -> Result<()> {
                    let program = programs
                        .entry(id.ordinal)
                        .or_insert_with(|| prewarm(owner.readiness(), id.ordinal));
                    let (code, pipeline) =
                        program.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
                    let view = ptx_view::View {
                        m: &m,
                        image,
                        phase,
                        tls,
                        code,
                        pipeline,
                        table: table.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?,
                    };
                    view.record(emitter, def, &base, viewport, groups)?;
                    *stages.entry((id.ordinal, viewport)).or_insert(0usize) += 1;
                    Ok(())
                })();
                if let Err(e) = result {
                    failures.push(format!(
                        "CS{} {emitter:x} view {viewport}: {e:#}",
                        id.ordinal
                    ));
                }
            }
        }
        ensure!(
            failures.is_empty(),
            "08211626 primary={primary:?} viewport={stages:?} errors={failures:?}"
        );
        let tag = if stages.is_empty() {
            "particle-primary"
        } else {
            "particle-viewport"
        };
        crate::native_mainview::job::log_once(tag, || {
            format!("job82 particle primary recorded {primary:?} viewport={stages:?}")
        });
    }
    finish(&m, image).context("particle emitter loop complete")?;
    crate::native_mainview::job::log_once("particle-finish", || {
        "particle CS1137 and CS1138 recorded".into()
    });
    Ok(())
}

// Use the renderer device cache. Never retain a descriptor or a view from a
// different emitter. This step builds the pipeline without recording commands.
fn prewarm(
    db: &crate::startup_effect_readiness::EffectReadiness,
    ordinal: u32,
) -> Result<(
    sv_shader::Lowered,
    Arc<crate::startup_deferred_tiled_vk::TiledPipeline>,
)> {
    use crate::{startup_deferred_tiled_vk::TiledPipeline, vk_device};
    let (device, enabled) = vk_device::required_shader_device().context("missing emitter device")?;
    let code = lower_emitter(db, enabled, ordinal)?;
    let guard = vk_device::lock_renderer_pool()?;
    let pool = guard.as_ref().context("missing emitter pool")?;
    ensure!(pool.device.handle() == device, "CS{ordinal} emitter device changed during lowering");
    let pipeline = TiledPipeline::build_with_features(
        &pool.owner.instance,
        pool.physical,
        &pool.device,
        &pool.core_features,
        enabled,
        std::slice::from_ref(&code),
        None,
    )?;
    Ok((code, pipeline))
}

fn lower_emitter(
    db: &crate::startup_effect_readiness::EffectReadiness,
    enabled: crate::vk_device::EnabledShaderFeatures,
    ordinal: u32,
) -> Result<sv_shader::Lowered> {
    use sv_shader::ResourcePath as Path;
    let key = match ordinal {
        1125 => 0xf673771cd03879dd,
        1126 => 0xe900b137ae7fc188,
        1127 => 0x5374bf25f9298d63,
        1128 => 0x6d80dff40115bd7a,
        1129 => 0x3b9576f6f52bc966,
        _ => bail!("unknown emitter CS{ordinal}"),
    };
    // Mounted table A 8338771C uses the same R8_UINT temporal grid as
    // CS280. Both local counter writes use storage-buffer addressing.
    let mut hints = Vec::new();
    if matches!(ordinal, 1125 | 1126) {
        hints.push(Path::user(0, 0x17b0));
    }
    lower_typed(db, enabled, ordinal, key, &hints)
}

// 08211F08..08212188. The first dispatch consumes the eight reset counters
// and produces both the second bank and the counts used by the final pass.
fn finish(m: &dyn TitleMemory, image: usize) -> Result<()> {
    use super::{
        MAIN_RESOURCES as R, MAIN_SAMPLERS as S,
        startup_ptx_dispatch::{Pass, record},
    };
    let owner = super::ptx_prerender(m.global(0))?.context("missing ptx_prerender")?;
    let db = owner.readiness();
    let (device, enabled) = crate::vk_device::required_shader_device()
        .context("missing particle device")?;
    let end = linked_paths(db, 1137, [(0, R[3]), (1, S[6]), (1, S[7])])?;
    let finalize = linked_paths(db, 1138, [(0, R[5]), (0, R[8]), (1, S[13]), (1, S[9])])?;
    let mut errors = Vec::new();
    let mut gather = |inputs: &[(u32, u32, u64, u32, Option<bool>)]| {
        let mut map = BTreeMap::new();
        for &(at, cell, size, stride, typed) in inputs {
            match endpoint(m, image, cell, size, stride, typed) {
                Ok(v) => {
                    map.insert(sv_shader::ResourcePath::user(0, at).key(), v);
                }
                Err(e) => errors.push(format!("{cell:08X}: {e:#}")),
            }
        }
        map
    };
    let a = gather(&[
        (end[0], 0x0cdc69f8, 32, 4, Some(false)),
        (end[1], 0x0cdc6a08, 32, 4, Some(true)),
        (end[2], 0x0cdc6a18, 32, 4, Some(true)),
    ]);
    let b = gather(&[
        (finalize[0], 0x0cdc6a18, 32, 4, Some(false)),
        (finalize[1], 0x0cdc6a28, 6144, 4, Some(false)),
        (finalize[2], 0x0cdc6a38, 12288, 8, None),
        (finalize[3], 0x0cdc6a58, 49152, 4, None),
    ]);
    ensure!(errors.is_empty(), "particle end inputs {errors:?}");
    for (selector, ordinal) in [(13, 1137), (14, 1138)] {
        ensure!(
            matches!(owner.pass(selector,0).map(|p|&p.stages), Some(crate::startup_effect_readiness::PassStages::Compute(id)) if (id.family,id.ordinal)==(5,ordinal)),
            "unexpected CS{ordinal} selector"
        );
    }
    let first = lower_buffer_pass(db, enabled, 1137, 0xebfa4bf933ac2340, &end)?;
    let last = lower_buffer_pass(db, enabled, 1138, 0xd5d2f068fe5cf64c, &finalize[..2])?;
    record(Pass::End, device, first, a)?;
    record(Pass::Finalize, device, last, b).context("CS1137 recorded")
}

fn lower_begin(
    db: &crate::startup_effect_readiness::EffectReadiness,
    enabled: crate::vk_device::EnabledShaderFeatures,
    offsets: &[u32; 7],
) -> Result<sv_shader::Lowered> {
    lower_buffer_pass(
        db,
        enabled,
        1124,
        0x3f72_9027_35ae_299b,
        &[offsets[2], offsets[5]],
    )
}

fn lower_buffer_pass(
    db: &crate::startup_effect_readiness::EffectReadiness,
    enabled: crate::vk_device::EnabledShaderFeatures,
    ordinal: u32,
    key: u64,
    typed: &[u32],
) -> Result<sv_shader::Lowered> {
    let hints: Vec<_> = typed
        .iter()
        .map(|&at| sv_shader::ResourcePath::user(0, at))
        .collect();
    lower_typed(db, enabled, ordinal, key, &hints)
}

fn lower_typed(
    db: &crate::startup_effect_readiness::EffectReadiness,
    enabled: crate::vk_device::EnabledShaderFeatures,
    ordinal: u32,
    key: u64,
    typed: &[sv_shader::ResourcePath],
) -> Result<sv_shader::Lowered> {
    use crate::startup_effect_readiness::{PassStages, StageId};
    let e = db
        .effect(super::EFFECT_NAME)
        .context("missing ptx_prerender")?;
    let id = StageId { family: 5, ordinal };
    let pass = e
        .passes
        .iter()
        .find(|p| matches!(p.stages,PassStages::Compute(s) if s==id))
        .context("missing particle pass")?;
    let stage = db.stage(id).context("missing particle stage")?;
    anyhow::ensure!(stage.key == key, "CS{ordinal} identity changed");
    let input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
    let mut hints = sv_shader::reflect::ReflectOptions::default();
    for path in typed {
        hints.comp_hints.insert(
            path.key(),
            crate::startup_sv_pixel_binding::binder::format_component(TYPED_FORMAT),
        );
    }
    crate::startup_sv_pixel_binding::lower_stage_with_reflection(
        &input,
        &sv_shader::Options::default(),
        &hints,
        enabled,
    )
}

#[test]
fn mounted_begin() -> Result<()> {
    use crate::startup_effect_readiness::EffectReadiness;

    use crate::startup_effect_db::{MountedMember, decode_mode_one};
    use std::io::{Read, Seek, SeekFrom};

    let Some(mut file) = sv_core::dump::open_shaders_rpf_for_test() else {
        return Ok(());
    };
    file.seek(SeekFrom::Start(0x40000))?;
    let mut bytes = vec![0; 0x0E90_0DBF];
    file.read_exact(&mut bytes)?;
    let member = "platform:/shaders/v2/fxdb/sga_ps5.fxdb";
    let catalog = decode_mode_one(
        MountedMember {
            expected_path: member,
            opened_path: member,
            logical_len: bytes.len(),
            extended_stages: false,
        },
        bytes,
    )?;
    let db = EffectReadiness::build_for_effect(Arc::new(catalog), false, super::EFFECT_NAME)?;

    for (ordinal, count) in [(1125, 21), (1126, 18), (1127, 8), (1128, 8), (1129, 8)] {
        let cs = lower_emitter(&db, Default::default(), ordinal)?;
        assert_eq!(cs.descriptors.len(), count);
        let mut typed = 0;
        for d in &cs.descriptors {
            if let sv_shader::DescKind::TexelBuffer { storage, comp } = d.kind {
                assert!(storage && d.writable && comp == sv_shader::Comp::Uint);
                typed += 1;
            }
        }
        assert_eq!(typed, if ordinal <= 1126 { 1 } else { 0 });
    }
    let tint = crate::native_mainview::ptx_tint::lower(
        &db,
        crate::vk_device::EnabledShaderFeatures::default(),
    )?;
    assert_eq!(tint.descriptors.len(), 9);
    assert_eq!(
        tint.descriptors
            .iter()
            .filter(|d| d.writable)
            .map(|d| d.source.key())
            .collect::<Vec<_>>(),
        [sv_shader::ResourcePath::user(2, 0x10).key()]
    );
    use super::{MAIN_RESOURCES as R, MAIN_SAMPLERS as S};
    let end = linked_paths(&db, 1137, [(0, R[3]), (1, S[6]), (1, S[7])])?;
    let finalize = linked_paths(&db, 1138, [(0, R[5]), (0, R[8]), (1, S[13]), (1, S[9])])?;
    assert_eq!(end, [0, 16, 32]);
    assert_eq!(finalize, [0, 16, 32, 48]);
    for (ordinal, key, typed, outputs) in [
        (1137, 0xebfa4bf933ac2340, &end[..], [16, 32]),
        (1138, 0xd5d2f068fe5cf64c, &finalize[..2], [32, 48]),
    ] {
        let cs = lower_buffer_pass(&db, Default::default(), ordinal, key, typed)?;
        assert_eq!(cs.descriptors.len(), if ordinal == 1137 { 3 } else { 4 });
        for d in &cs.descriptors {
            assert_eq!(d.writable, outputs.contains(&d.source.byte));
            if typed.contains(&d.source.byte) {
                assert!(
                    matches!(d.kind, sv_shader::DescKind::TexelBuffer {comp: sv_shader::Comp::Uint,storage} if storage == d.writable)
                );
            }
        }
    }
    let paths = paths(&db)?;
    assert_eq!(paths, [0, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60]);
    let cs = lower_begin(
        &db,
        crate::vk_device::EnabledShaderFeatures::default(),
        &paths,
    )?;
    assert_eq!(cs.descriptors.len(), 7);
    for (i, offset) in paths.into_iter().enumerate() {
        use sv_shader::{Comp, DescKind, ResourcePath};
        let d = cs
            .descriptors
            .iter()
            .find(|d| d.source == ResourcePath::user(0, offset))
            .context("missing mounted CS1124 endpoint")?;
        assert_eq!(d.writable, i >= 3);
        if matches!(i, 2 | 5) {
            assert!(
                matches!(d.kind,DescKind::TexelBuffer{storage,comp:Comp::Uint} if storage==(i==5))
            );
        } else {
            assert!(matches!(d.kind, DescKind::StorageBuffer));
        }
    }
    Ok(())
}
