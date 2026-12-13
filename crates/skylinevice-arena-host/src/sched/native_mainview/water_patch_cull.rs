//! 062D9DDB selects variation one of 062CF3B0. The main and culled
//! blocks have separate counters. Never map their GPU-produced XYZ.
use super::{
    services::{self, ArenaBindTables, ArenaConstantRing},
    water_patch_record as direct, water_patch_texels as texels,
};
use crate::{
    native_geometry::title_mem::TitleMemory,
    startup_deferred_tiled_vk::{Binding, Resource, StageBindings, TiledPipeline},
    startup_effect_readiness::PassStages,
    startup_output::startup_row180_passtables::selected_pass,
    startup_reader_chokes::{self as chokes, NativeBinding},
    startup_reader_draws::{BufferSlice, Table},
    vk_device,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use sv_frame::frame_graph::{JobCtx, JobServices};
use sv_prim::bind_tables::{Bound, Route, SlotClass, publish_transient};
use sv_shader::{DescKind, ResourcePath};

pub(super) fn record(
    m: &dyn TitleMemory,
    image: usize,
    tls: usize,
    ctx: &mut JobCtx<'_>,
    receiver: usize,
    scene: usize,
    planes: [[u32; 4]; 6],
    camera: usize,
    frame: sv_frame::FrameGeneration,
) -> Result<()> {
    let main = receiver + 0x58;
    let dest = receiver + 0xa8;
    let constants = super::water_patch_constants::pack(m, camera, planes, [0, 0], scene != 0)?;
    ctx.sync_deferred();
    let command = *ctx.segment().context("missing cull command")?;
    let range = ctx.current_range().context("missing cull range")?;
    let JobServices {
        binds,
        constants: ring,
        declare,
        ..
    } = &mut ctx.services;
    let tables = &mut binds
        .as_deref_mut()
        .and_then(|b| b.as_any_mut().downcast_mut::<ArenaBindTables>())
        .context("cull tables")?
        .tables;
    let ring = &mut ring
        .as_deref_mut()
        .and_then(|r| r.as_any_mut().downcast_mut::<ArenaConstantRing>())
        .context("cull ring")?
        .ring;
    let accesses = declare.as_mut().context("cull accesses")?;
    let id = |cell| m.u16_at(m.global(cell));
    let f = id(0x0B3D_39C2)?;
    if f != 0 {
        publish_transient(
            tables,
            Route::GraphicsOnly,
            ring,
            f,
            constants.map(u32::to_le_bytes).as_flattened(),
        )?;
    }
    let ptr = |at| -> Result<usize> {
        let p = m.u64_at(at)? as usize;
        ensure!(p != 0, "missing cull pointer {at:x}");
        Ok(p)
    };
    let root = ptr(main + 8)?;
    let read = ptr(root.checked_add(0x28).context("patch root overflow")?)?;
    let cap = m.u32_at(main)?;
    let output_cap = m.u32_at(dest)?;
    ensure!(
        cap <= output_cap,
        "water cull capacity {cap} -> {output_cap}"
    );
    // Reject output overlap before recording the second reset.
    let mut handles = Vec::new();
    for base in [main, dest] {
        for off in [0x10, 0x30, 0x40] {
            let alias = sv_prim::startup_prim_rawview::acquire(image, ptr(base + off)?)?
                .context("cull raw alias")?;
            ensure!(
                alias.root == ptr(base + off - 8)? && !handles.contains(&alias.buffer),
                "overlapping cull roots {base:x}+{off:x}"
            );
            handles.push(alias.buffer);
        }
    }
    super::water_patch_reset::reset_cull(m, image, receiver, command, frame, tables, |k, r, t| {
        accesses.declare_title(1, k, r, t)
    })?;
    super::water_patch_inputs::publish_rotating(m, tls, receiver, tables, |k, r, t| {
        accesses.declare_title(0, k, r, t)
    })?;
    let limit = id(0x0E7B_BC50)?;
    let mut declare = |base: usize, off: usize, kind: u32| -> Result<()> {
        let root = ptr(base + off)?;
        if m.u16_at(root + 0x12)?.wrapping_sub(1) < limit {
            let span = {
                let v = if kind == 0x83 {
                    read
                } else {
                    ptr(base + off + 8)?
                };
                u64::from(m.u32_at(v + 0x12)?) | u64::from(m.u16_at(v + 0x16)?) << 32
            };
            accesses.declare_title(1, root as u64, span, kind)?;
        }
        Ok(())
    };
    declare(main, 8, 0x83)?;
    declare(main, 0x28, 0x85)?;
    declare(main, 0x38, 0x86)?;
    let scene = if scene != 0 {
        scene
    } else {
        super::water_patch_generation::default(m)?
    };
    for (class, cell, record) in [
        (SlotClass::C0, 0x0B3D_39A2, read),
        (SlotClass::C12, 0x0B3D_39B2, ptr(main + 0x30)?),
        (SlotClass::C0, 0x0B3D_39A6, scene),
    ] {
        tables.bind(Route::GraphicsOnly, class, id(cell)?, Bound::record(record))?;
    }
    for off in [8, 0x28, 0x38] {
        declare(dest, off, 0x85)?;
    }
    for (off, cell) in [
        (0x10, 0x0B3D_39BA),
        (0x30, 0x0B3D_39B6),
        (0x40, 0x0B3D_39B8),
    ] {
        tables.bind(
            Route::GraphicsOnly,
            SlotClass::C12,
            id(cell)?,
            Bound::record(ptr(dest + off)?),
        )?;
    }
    let name = "water_micro_geom_renderer";
    let selector = usize::from(m.u8_at(m.global(0x0B3D_3962))?);
    let (db, e, p) = selected_pass(image, m.global_ptr(0x0B3D_3958)?, selector, 1)
        .context("cull pass selection")?;
    let effect = db.effect(name).context("cull effect")?;
    let pass = effect.pass(selector, 1).context("cull variation")?;
    let PassStages::Compute(stage) = pass.stages else {
        bail!("cull not compute")
    };
    ensure!(
        e == 850
            && selector == 2
            && p == pass.ordinal
            && (stage.family, stage.ordinal) == (5, 2909),
        "unexpected cull pass {e}/{p} {stage:?}"
    );
    let link = crate::startup_native_pass_slots::link_compute_stage(
        &db,
        effect,
        name,
        stage,
        &mut |class, hash| crate::startup_native_pass_slots::engine_semantic_id(image, class, hash),
    )?;
    let (_, enabled) = vk_device::try_shader_device().context("cull device")?;
    let shader = crate::startup_sv_pixel_binding::lower_pass_stage_with_features(
        &db,
        &pass.stages,
        stage,
        enabled,
    )?;
    let mut slots = direct::Slots::new();
    let mut details = Vec::new();
    for k in link.keys() {
        let user = link.user[usize::from(k.stage)];
        let at = u32::from(k.dword) * 8;
        let class = match k.table {
            Table::A | Table::B => SlotClass::C0,
            Table::C | Table::D => SlotClass::C12,
            Table::F => SlotClass::C3,
        };
        let path = if k.table == Table::F {
            ResourcePath {
                user_sgpr: user.into(),
                chain: vec![(at, false)],
                byte: 0,
                dynamic: false,
            }
        } else {
            ResourcePath::user(user.into(), at)
        };
        if !shader.descriptors.iter().any(|d| d.source == path) {
            continue;
        }
        let slot = usize::from(k.slot);
        let value = tables.gfx.get(class, slot);
        let word = value.map_or(0, Bound::word);
        let desc = match value {
            Some(Bound::Record(_)) if k.table != Table::F => {
                format!("{:?}", chokes::resolve_binding(image, word))
            }
            Some(Bound::Transient(t)) => format!("ring {}", t.bytes),
            _ => format!("{word:x}"),
        };
        details.push(format!("{} {:?}{slot} {desc}", path.key(), k.table));
        if let Some(value) = value {
            if k.table == Table::F && matches!(value, Bound::Record(_)) {
                ensure!(
                    tables.gfx.pending_len(class, slot) == Some(0),
                    "pending cull constant {slot}"
                );
            }
            ensure!(
                slots.insert(path.key(), value.clone()).is_none(),
                "duplicate cull slot {path:?}"
            );
        }
    }
    let mut inputs = Vec::new();
    let mut images = Vec::new();
    let mut errors = Vec::new();
    let mut strides = std::collections::BTreeMap::new();
    for d in &shader.descriptors {
        if matches!(
            d.kind,
            DescKind::Sampler {
                static_words: Some(_)
            }
        ) {
            continue;
        }
        let path = d.source.key();
        let result = (|| -> Result<()> {
            let slot = slots.get(&path).context("unbound")?;
            let word = slot.word();
            let (resource, lease) = match path.as_str() {
                "USER[2]+0x0" | "USER[2]+0xd0" => {
                    let write = d.writable;
                    ensure!(
                        word == if write { ptr(dest + 0x10)? } else { read }
                            && write == (path == "USER[2]+0xd0"),
                        "wrong patch alias"
                    );
                    let endpoint = if write {
                        texels::acquire(m, image, word, output_cap, true, range)?
                    } else {
                        texels::read_patches(m, image, word, ptr(main + 0x10)?, cap, range)?
                    };
                    strides.insert(d.binding, 8u32);
                    (endpoint.resource, endpoint.lease)
                }
                "USER[0][0x10b8]+0x0" => match slot {
                    Bound::Record(p) => super::water_ocean_resources::constants(
                        &direct::address_prefix::<0x240>(m, p.get())?,
                    )?,
                    _ => direct::buffer(direct::bound(image, slot)?, 0x240, false)?,
                },
                "USER[2]+0x10" | "USER[2]+0x20" => {
                    // A1159 is the same row bank as generation. A1165 is the
                    // 496-byte secondary table (CS2909 133C reads +1E0h).
                    // Both are CPU inputs, so use generation-checked snapshots.
                    let stride = if path == "USER[2]+0x10" { 0x54 } else { 0x1f0 };
                    let snapshot = super::water_patch_bank::snapshot(m, image, word, stride)?;
                    strides.insert(d.binding, stride);
                    super::water_ocean_resources::constants(&snapshot)?
                }
                "USER[2]+0xa0" | "USER[2]+0xb0" | "USER[2]+0xc0" => {
                    let (at, size) = match path.as_str() {
                        "USER[2]+0xa0" => (dest + 0x30, 96),
                        "USER[2]+0xb0" => (main + 0x30, 96),
                        _ => (dest + 0x40, 64),
                    };
                    ensure!(word == ptr(at)?, "wrong counter {word:x} at {at:x}");
                    direct::buffer(direct::bound(image, slot)?, size, true)?
                }
                "USER[2][0xe0]+0x0" => direct::buffer(direct::bound(image, slot)?, 480, true)?,
                "USER[2][0xe8]+0x0" => direct::buffer(direct::bound(image, slot)?, 256, true)?,
                "USER[2]+0x40" | "USER[2]+0x60" | "USER[2]+0x80" => {
                    let view = direct::bound(image, slot)?;
                    let format = if path == "USER[2]+0x80" {
                        vk::Format::R32_SFLOAT
                    } else {
                        vk::Format::R32_UINT
                    };
                    let (r, l, _) = direct::sampled(&view, Some(format))?;
                    images.push((path.clone(), word, view));
                    (r, l)
                }
                _ => {
                    ensure!(
                        matches!(
                            d.kind,
                            DescKind::SampledImage {
                                dim: sv_shader::ImageDim::D2,
                                arrayed: false,
                                ms: false,
                                comp: sv_shader::Comp::Float
                            }
                        ),
                        "unsupported cull resource {:?}",
                        d.kind
                    );
                    let (view, immutable) = match slot {
                        Bound::Record(p) => {
                            match chokes::resolve_binding(image, p.get())? {
                                Some(v) => (v, false),
                                None => {
                                    // Eager TXD publications use the original view record.
                                    // Match the root, record and +18h token together.
                                    let root = m.u64_at(
                                        word.checked_add(8)
                                            .context("water texture record overflow")?,
                                    )? as usize;
                                    ensure!(
                                        root != 0
                                            && m.u64_at(
                                                root.checked_add(0x28)
                                                    .context("water texture root overflow")?
                                            )?
                                                as usize
                                                == word,
                                        "unmatched sampled record {word:x} root {root:x}"
                                    );
                                    let v=super::water_txd::acquire(m,root).with_context(||format!("water cull TXD {word:x} stream={:?}",sv_prim::startup_prim_texfamily::streamed_view_diagnostic(image,word)))?;
                                    (v, true)
                                }
                            }
                        }
                        _ => bail!("missing water cull sampled record"),
                    };
                    let NativeBinding::Image { format, .. } = &view else {
                        bail!("buffer in sampled slot")
                    };
                    let (r, l, _) = direct::sampled(&view, immutable.then_some(*format))?;
                    if !immutable {
                        images.push((path.clone(), word, view));
                    }
                    (r, l)
                }
            };
            inputs.push(Binding {
                resource,
                lease,
                binding: d.binding,
                source: d.source.clone(),
            });
            Ok(())
        })();
        if let Err(e) = result {
            errors.push(format!("{path}: {e:#}"));
        }
    }
    ensure!(errors.is_empty(), "CS2909 {errors:?} inputs={details:?}");
    let mut push = vec![0; shader.push.dwords as usize];
    for field in &shader.push.fields {
        if field.name == "user" {
            continue;
        }
        let id: u32 = field
            .name
            .strip_prefix("buffer_stride_")
            .context("unknown cull scalar")?
            .parse()?;
        ensure!(field.dwords == 1, "cull scalar size");
        push[field.at as usize] = *strides.get(&id).context("unknown cull stride")?;
    }
    let arg_root = ptr(main + 0x38)?;
    let (args, usage) = crate::startup_prim_grid_roots::dedicated_root(image, arg_root)
        .context("missing cull arguments")?;
    let alias = sv_prim::startup_prim_rawview::acquire(image, ptr(main + 0x40)?)?
        .context("cull indirect alias")?;
    ensure!(
        alias.buffer == args.buffer
            && alias.backing_generation == args.generation
            && alias.root == arg_root
            && alias.offset == 0
            && alias.shader_offset == 0
            && alias.range == 64
            && args.base == 0
            && args.size == 64,
        "invalid cull arguments"
    );
    let arguments = BufferSlice {
        buffer: args.buffer,
        offset: 0,
        range: 64,
        lease: args.lease,
    };
    let pipeline = {
        let guard = vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("missing cull pool")?;
        let limits = unsafe {
            pool.owner
                .instance
                .get_physical_device_properties(pool.physical)
        }
        .limits;
        // Each reservation is clipped to F186+0Ch (CS2906 1298..12A4).
        // Sum ceil(n_i/64) <= sum n_i <= capacity even for singletons.
        ensure!(
            cap <= limits.max_compute_work_group_count[0],
            "cull bound exceeds device limit"
        );
        TiledPipeline::build_with_features(
            &pool.owner.instance,
            pool.physical,
            &pool.device,
            &pool.core_features,
            enabled,
            &[shader],
            None,
        )?
    };
    let prepared = pipeline.prepare_bindings(&[StageBindings {
        bindings: &inputs,
        push: &push,
    }])?;
    services::with_job_recording(&mut |rec| {
        ensure!(
            rec.key == Some(frame) && rec.command == command,
            "cull segment changed"
        );
        prepared.validate_indirect(rec, &arguments, usage, 0)?;
        let mut missing = Vec::new();
        let mut checked = Vec::new();
        for (path, word, item) in &images {
            let NativeBinding::Image {
                owner,
                image: handle,
                format,
                extent,
                usage,
                clear,
                ..
            } = item
            else {
                unreachable!()
            };
            let ready = (|| -> Result<&str> {
                ensure!(
                    *owner != sv_prim::startup_prim_texfamily::PLACEHOLDER_OWNER,
                    "placeholder"
                );
                if chokes::image_tracked(image, *handle)? {
                    return Ok("tracked");
                }
                if chokes::drain_first_init_of(rec, image, *handle)? {
                    return Ok("first init");
                }
                // The resolver only sets clear for the backing's explicit
                // 0x60 flags. The compute tracker handles the view range.
                if *owner == "texfamily"
                    && clear.is_some()
                    && usage.contains(vk::ImageUsageFlags::TRANSFER_DST)
                {
                    chokes::init_clear_value(*format, *clear)?;
                    return Ok("creation clear");
                }
                bail!("no producer")
            })();
            let status = match ready {
                Ok(source) => source.to_owned(),
                Err(error) => {
                    use sv_prim::startup_prim_texfamily as tex;
                    let provenance=tex::acquire_sampled_view(image,*word,None).map(|v|{
                        let root=v.backing_key();
                        let generation=v.backing_generation();
                        let default=sv_prim::startup_default_cells::kind_of_backing(image,root);
                        let initial=tex::acquire_sampled_read(image,*word,root).map(|r|r.content().upload_dependency());
                        let lock=tex::cpu_lock_receipt(image,root,generation);
                        // 0616FBDF and 0616FF38 select these two atlas items.
                        // A matching root does not imply any mip was written.
                        use super::water_inputs::{FIRST_OWNER, SECOND_ROOT};
                        let first = m.global_ptr(FIRST_OWNER).ok();
                        let second = m.global_ptr(SECOND_ROOT).ok().filter(|&p| p != 0)
                            .and_then(|p| m.u64_at(p.checked_add(8)?).ok()).map(|p| p as usize);
                        let water = [first, second].map(|candidate| {
                            let p = candidate.filter(|&p| p != 0)?;
                            let texture = m.u64_at(p.checked_add(0x18)?).ok()?;
                            let enabled = m.u8_at(p.checked_add(0x170)?).ok();
                            let mips = m.u16_at(p.checked_add(0x240)?).ok();
                            Some((p, texture, texture == root as u64, enabled, mips))
                        });
                        format!("root={root:x} generation={generation} default={default:?} initial={initial:?} lock={lock:?} water={water:x?}")
                    });
                    missing.push(format!("{path} record={word:x} {error:#} {owner} {format:?} {extent:?} {usage:?} {provenance:?}"));
                    "missing".to_owned()
                }
            };
            checked.push(format!("{path} {handle:?} {status}"));
        }
        ensure!(
            missing.is_empty(),
            "CS2909 needs writers {missing:?} checks={checked:?} {details:?}"
        );
        for (_, _, item) in &images {
            chokes::use_image(rec, image, item, chokes::ImageUse::ComputeSampled)?;
        }
        let memory = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS | vk::PipelineStageFlags2::HOST)
            .src_access_mask(
                vk::AccessFlags2::MEMORY_WRITE
                    | vk::AccessFlags2::MEMORY_READ
                    | vk::AccessFlags2::HOST_WRITE,
            )
            .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
            .dst_access_mask(vk::AccessFlags2::SHADER_READ | vk::AccessFlags2::SHADER_WRITE)];
        // SAFETY: same primary, after the reset and generation. dispatch_indirect
        // adds its own indirect read dependency and retains argument storage.
        unsafe {
            rec.device.cmd_pipeline_barrier2(
                command,
                &vk::DependencyInfo::default().memory_barriers(&memory),
            );
            prepared.dispatch_indirect(rec, arguments.clone(), usage, 0)
        }
    })?;
    super::job::log_once("water-cull", || {
        format!("water cull CS2909 recorded {frame:?} {command:?} cap={cap} output={output_cap}")
    });
    Ok(())
}
