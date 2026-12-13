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

fn texel(
    info: vk::DescriptorBufferInfo,
    lease: Lease,
    allocation: Option<&sv_vkcore::vk_buffers::OwnedBuffer>,
) -> Result<Endpoint> {
    let format = vk::Format::R32_UINT;
    let storage = allocation.is_none();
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
        tex::provide(&binding, vk::DescriptorType::STORAGE_TEXEL_BUFFER)?
    };
    Ok((
        Resource::Texel {
            view: v.view,
            format,
            comp: sv_shader::Comp::Uint,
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
    texel(info, allocation.clone(), Some(&allocation))
}

fn endpoint(
    m: &dyn TitleMemory,
    image: usize,
    cell: u32,
    bytes: u64,
    stride: u32,
    typed: bool,
) -> Result<Endpoint> {
    let v = output(m, image, cell)?;
    ensure!(
        v.shader_offset == 0 && v.range == bytes,
        "unexpected window {:?} size {}",
        v.shape,
        v.range
    );
    let info = v.descriptor();
    if typed {
        let (root, usage) = crate::startup_prim_grid_roots::dedicated_root(image, v.root)
            .context("missing typed particle root")?;
        ensure!(
            root.buffer == v.buffer
                && root.generation == v.backing_generation
                && usage.contains(vk::BufferUsageFlags::STORAGE_TEXEL_BUFFER)
                && matches!(
                    v.shape.class,
                    crate::startup_prim_rawview::ViewClass::Typed {
                        format: vk::Format::R32_UINT,
                        stride: 4,
                        ..
                    }
                ),
            "CS1124 typed root changed"
        );
        tex::mark_texel_capable(v.buffer, Arc::downgrade(&root.lease));
        return texel(info, v, None);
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
    let e = db
        .effect(super::EFFECT_NAME)
        .context("missing particle declarations")?;
    let link = crate::startup_native_pass_slots::link_compute_stage(
        db,
        e,
        super::EFFECT_NAME,
        crate::startup_effect_readiness::StageId {
            family: 5,
            ordinal: 1124,
        },
        &mut |class, hash| {
            names
                .iter()
                .position(|v| *v == (class, hash))
                .map_or(0, |i| ((i + 1) as u16) << 2)
        },
    )?;
    let mut paths = [u32::MAX; 7];
    for key in link.keys() {
        ensure!(
            link.user[usize::from(key.stage)] == 0 && (1..=7).contains(&key.slot),
            "unresolved CS1124 slot {key:?}"
        );
        let at = &mut paths[usize::from(key.slot) - 1];
        ensure!(*at == u32::MAX, "duplicate CS1124 slot {key:?}");
        *at = u32::from(key.dword) * 8;
    }
    ensure!(
        !paths.contains(&u32::MAX),
        "incomplete CS1124 links {paths:x?}"
    );
    Ok(paths)
}

pub(crate) fn record(image: usize, tls: usize) -> Result<()> {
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
        match endpoint(&m, image, cell, bytes, stride, i == 5) {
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
        let (_, enabled) =
            crate::vk_device::try_shader_device().context("missing particle device")?;
        let offsets = paths(owner.readiness())?;
        Ok((offsets, lower_begin(owner.readiness(), enabled, &offsets)?))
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
    let (paths, code) = code?;
    let resources = resources
        .into_iter()
        .map(|(i, v)| (sv_shader::ResourcePath::user(0, paths[i]).key(), v))
        .collect();
    super::startup_ptx_dispatch::record(code, resources)
        .context("CS1136 recorded, CS1124 dispatch")?;
    bail!(
        "08210420 CS1136 and CS1124 recorded, pending rotating water tint input and frame rows at 08210F05"
    )
}

fn lower_begin(
    db: &crate::startup_effect_readiness::EffectReadiness,
    enabled: crate::vk_device::EnabledShaderFeatures,
    offsets: &[u32; 7],
) -> Result<sv_shader::Lowered> {
    use crate::startup_effect_readiness::{PassStages, StageId};
    let e = db
        .effect(super::EFFECT_NAME)
        .context("missing ptx_prerender")?;
    let id = StageId {
        family: 5,
        ordinal: 1124,
    };
    let pass = e
        .passes
        .iter()
        .find(|p| matches!(p.stages,PassStages::Compute(s) if s==id))
        .context("missing PreRenderBegin")?;
    let stage = db.stage(id).context("missing CS1124")?;
    anyhow::ensure!(
        stage.key == 0x3f72_9027_35ae_299b,
        "CS1124 identity changed"
    );
    let input = sv_shader::fxdb::pass_stage_input(db, &pass.stages, id)?;
    let mut hints = sv_shader::reflect::ReflectOptions::default();
    for offset in [offsets[2], offsets[5]] {
        hints.comp_hints.insert(
            sv_shader::ResourcePath::user(0, offset).key(),
            sv_shader::Comp::Uint,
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
