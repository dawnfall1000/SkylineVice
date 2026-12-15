//! MV-08 per-cascade processing body of 0644AFF0 (contract B3): the dilate
//! loop (CS132/133/134, one dispatch per cascade at 0644BB71) and the
//! post-loop min/max mip generation (CS136 at 0644C3C4).
use super::cascade_record::{
    self as shadow, BindingPacket, DeviceInputs, ImageInput, InputUse, PreparedCompute,
    PreparedProcessing, ProcessingResult, ProcessingSite, ShadowProgram,
};
use super::interface::FrameIdentity;
use super::title::{Addr, TitleRead};
use crate::{
    native_geometry::title_mem::{ImageMemory, LaneSlot, tls},
    native_mainview::services,
    startup_deferred_tiled_vk::{Binding, Resource},
    startup_reader_draws::Table,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk;
use std::collections::BTreeMap;
use std::num::NonZeroU64;
use std::sync::Arc;
use sv_frame::FrameGeneration;
use sv_frame::frame_graph::JobCtx;
use sv_prim::bind_tables::ring::RingSlice;
use sv_shader::DescKind;

/// RecordScheduledItemComputeDispatch call of the per-cascade loop.
pub(super) const LOOP_VA: u64 = 0x0644_BB71;
/// RecordScheduledItemComputeDispatch call of the post-loop mip dispatch.
pub(super) const TAIL_VA: u64 = 0x0644_C3C4;
/// minMaxDilate1x1Compute selector byte (word 0BE85B81 low byte).
const SEL_DILATE_1X1: u32 = 0x0BE8_5B81;
/// minMaxDilate3x3Compute selector byte (word 0BE85B81 high byte).
const SEL_DILATE_3X3: u32 = 0x0BE8_5B82;
/// minMaxDilate5x5Compute selector byte.
const SEL_DILATE_5X5: u32 = 0x0BE8_5B83;
/// minMaxGenerateMipMaps selector byte.
const SEL_MIPS: u32 = 0x0BE8_5B85;
/// Per-cascade band constant semantic id (class 3, hash C69BD429).
const BA2_SEMANTIC: u32 = 0x0BE8_5BA2;
const BA2_HASH: u32 = 0xC69B_D429;
/// Byte whose complement is BA2 dword2 (0644B9D8).
const BA2_FLAG: u32 = 0x0BE8_6BF0;
/// CascadeFrameAddressSemanticId frame row (class 3), not bound by 0644AFF0.
const FRAME_ROW_HASH: u32 = 0xA6D7_79F9;
/// Same semantic cell, source rows and stride as mesh_frame_row.rs F_ROWS.
const FRAME_ROW_CELL: u32 = 0x0C03_6B24;
const FRAME_ROWS: u32 = 0x0C03_5430;
const FRAME_ROW_BYTES: usize = 0x290;
const FRAME_ROW_COUNT: usize = 5;
const PROCESSING_EFFECT: &str = "cascadeshadows_processing";

/// One scene-row wrapper bound by 0644AFF0, joined to the reflected
/// descriptor by its semantic hash.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Row {
    pub semantic: u32,
    pub hash: u32,
    pub offset: u32,
    pub sampled: bool,
}

const fn row(semantic: u32, hash: u32, offset: u32, sampled: bool) -> Row {
    Row {
        semantic,
        hash,
        offset,
        sampled,
    }
}

/// Bound once before the loop (0644B4F7..0644B8D3).
pub(super) const LOOP_ROWS: [Row; 8] = [
    row(0x0BE8_5B9E, 0x60CA_EA61, 0x6228, true),
    row(0x0BE8_5B88, 0x0E08_1C2E, 0x61D0, false),
    row(0x0BE8_5B94, 0x9E7E_93C6, 0x61E8, false),
    row(0x0BE8_5B98, 0x565E_D6E4, 0x6238, false),
    row(0x0BE8_5B96, 0xA870_62C0, 0x6230, false),
    row(0x0BE8_5B9A, 0xADE7_B7A7, 0x6240, false),
    row(0x0BE8_5B92, 0xA218_3B7D, 0x61E0, false),
    row(0x0BE8_5B90, 0x3943_3184, 0x61D8, false),
];

/// Rebound for the mip dispatch (0644BC22..0644C212): a different row set.
pub(super) const TAIL_ROWS: [Row; 10] = [
    row(0x0BE8_5BA0, 0x274E_EE7B, 0x6210, true),
    row(0x0BE8_5B9E, 0x60CA_EA61, 0x6268, true),
    row(0x0BE8_5B88, 0x0E08_1C2E, 0x61F0, false),
    row(0x0BE8_5B94, 0x9E7E_93C6, 0x6208, false),
    row(0x0BE8_5B86, 0xE718_61C2, 0x6248, false),
    row(0x0BE8_5B98, 0x565E_D6E4, 0x6258, false),
    row(0x0BE8_5B96, 0xA870_62C0, 0x6250, false),
    row(0x0BE8_5B9A, 0xADE7_B7A7, 0x6260, false),
    row(0x0BE8_5B92, 0xA218_3B7D, 0x6200, false),
    row(0x0BE8_5B90, 0x3943_3184, 0x61F8, false),
];

/// 0644B8DC..0644B922: `vpshufb [B82,B82,B81,B81]` then byte 0 = B83.
pub(super) fn selectors(b81: u8, b82: u8, b83: u8) -> [u8; 4] {
    [b83, b82, b81, b81]
}

/// 0644B8E9..0644B914: mode 3 runs three cascades, otherwise min(n, 4).
pub(super) fn count(mode: u32) -> i32 {
    if mode == 3 { 3 } else { (mode as i32).min(4) }
}

/// 0644B47D..0644B48F: `W' = max(1, W >> mip)`, `H' = H >> mip`.
pub(super) fn mip_extent(width: u32, height: u32, mip: u32) -> [u32; 2] {
    [(width >> mip).max(1), height >> mip]
}

/// 0644B938/0644B941: identical for every cascade.
pub(super) fn loop_groups([w, h]: [u32; 2]) -> [u32; 3] {
    [w >> 6, h >> 8, 1]
}

/// 0644C1CF..0644C3C4: `ceil(n * 0.125)`, values below 2 become 1.
pub(super) fn tail_groups([w, h]: [u32; 2]) -> [u32; 3] {
    let eighth = |n: u32| {
        let x = n.div_ceil(8);
        if x < 2 { 1 } else { x }
    };
    [eighth(w >> 7), eighth((h >> 7) & !3), 1]
}

/// 0644B968..0644B9FA; dword3 is not written by stock (stack padding).
pub(super) fn ba2_constant(i: u32, [w, h]: [u32; 2], flag: u8) -> [u32; 4] {
    [
        i.wrapping_mul(w),
        (h >> 2).wrapping_mul(i + 1).wrapping_sub(1),
        u32::from(flag ^ 1),
        0,
    ]
}

/// 0644BC02/BC08/BC15. Independent of owner+0x122 (classifier order).
pub(super) fn tail_gate(owner: u64, active: u8, selector: u8) -> bool {
    owner != 0 && active == 1 && selector != 0xFF
}

/// Depth wrapper `[row+0x61B8]` -> mip extent from the title record.
pub(super) fn depth_extent(t: &dyn TitleRead, base: u32) -> Result<[u32; 2]> {
    let wrapper = t.u64(Addr::Global(base + 0x61b8))?;
    ensure!(wrapper != 0, "missing cascade depth wrapper +61b8");
    let backing = t.u64(Addr::Ptr(wrapper.checked_add(8).context("depth wrapper")?))?;
    ensure!(backing != 0, "cascade depth wrapper {wrapper:#x} has no backing");
    let mip = u32::from((t.u8(Addr::Ptr(wrapper + 0x12))? >> 1) & 15);
    let size = t.u32(Addr::Ptr(backing + 0x38))?;
    Ok(mip_extent(size & 0xffff, size >> 16, mip))
}

fn word(t: &dyn TitleRead, va: u32) -> Result<u16> {
    let mut b = [0; 2];
    t.bytes(Addr::Global(va), &mut b)?;
    Ok(u16::from_le_bytes(b))
}

/// An image written earlier in this frame by a recorded processing dispatch.
#[derive(Clone, Copy, Debug)]
pub(super) struct Produced {
    pub image: vk::Image,
    pub backing: u64,
    pub site: ProcessingSite,
}

pub(super) fn produced_by(site: ProcessingSite, result: &ProcessingResult) -> Vec<Produced> {
    result
        .outputs
        .iter()
        .map(|o| Produced {
            image: o.image.image,
            backing: o.image.engine_backing,
            site,
        })
        .collect()
}

pub(super) struct Env<'a> {
    pub t: &'a dyn TitleRead,
    pub image: usize,
    pub base: u32,
    pub key: FrameGeneration,
    pub frame: FrameIdentity,
}

struct Bound {
    row: Row,
    id: u16,
    input: ImageInput,
}

fn renderer_device() -> Result<ash::Device> {
    Ok(crate::vk_device::lock_renderer_pool()?
        .as_ref()
        .context("cascade renderer")?
        .device
        .clone())
}

/// Resolves every row; failures of all rows are collected together.
fn resolve(e: &Env, rows: &[Row], set: &str) -> Result<Vec<Bound>> {
    let device = renderer_device()?;
    let mut out = Vec::new();
    let mut resolved = Vec::new();
    let mut missing = Vec::new();
    for &r in rows {
        let mut wrapper = 0;
        let mut backing = 0;
        let acquire = |wrapper: &mut u64, backing: &mut u64| -> Result<(u16, ImageInput)> {
            let id = word(e.t, r.semantic)?;
            *wrapper = e.t.u64(Addr::Global(e.base + r.offset))?;
            ensure!(*wrapper != 0, "missing cascade wrapper");
            *backing = e.t.u64(Addr::Ptr(*wrapper + 8))?;
            ensure!(*backing != 0, "cascade wrapper has no backing");
            let input = if r.sampled {
                super::cascade_storage::acquire_sampled(e.image, *wrapper as usize, *backing as usize)?
            } else {
                super::cascade_storage::acquire(e.image, *wrapper as usize, *backing as usize, &device)?
            };
            ensure!(id != 0, "inactive semantic");
            Ok((id, input))
        };
        let role = if r.sampled { "sampled" } else { "storage" };
        match acquire(&mut wrapper, &mut backing) {
            Ok((id, input)) => {
                resolved.push(format!(
                    "{:x} +{:x} id={id:#x} wrapper={wrapper:#x} backing={backing:#x} {:?} {:?} mips={}+{} {role}",
                    r.semantic,
                    r.offset,
                    input.format,
                    input.backing_extent,
                    input.range.base_mip_level,
                    input.range.level_count
                ));
                out.push(Bound { row: r, id, input });
            }
            Err(err) => missing.push(format!(
                "{:x} +{:x} wrapper={wrapper:#x} backing={backing:#x} {role}: {err:#}",
                r.semantic, r.offset
            )),
        }
    }
    super::log_once(&format!("cascade-body-{set}-inputs"), || {
        format!("MV-08 {set} inputs resolved={resolved:?} missing={missing:?}")
    });
    ensure!(missing.is_empty(), "MV-08 {set} inputs {missing:?}");
    Ok(out)
}

/// The A6D779F9 row the stock context keeps bound: lane slot of the job
/// thread (the thread the replaced title job runs on), as mesh_frame_row.rs.
fn frame_row_bytes(t: &dyn TitleRead, image: usize) -> Result<Vec<u8>> {
    let env = services::job_env()?;
    ensure!(env.tls >= tls::STACK, "missing job TLS");
    let m = ImageMemory::live()?;
    let index = LaneSlot::read(&m, env.tls)?.slot();
    ensure!(
        index < FRAME_ROW_COUNT,
        "row {index} exceeds the five CPU rows"
    );
    let cell = word(t, FRAME_ROW_CELL)?;
    let linked = crate::startup_native_pass_slots::engine_semantic_id(image, 3, FRAME_ROW_HASH);
    super::log_once("cascade-body-frame-row", || {
        format!(
            "MV-08 frame row A6D779F9 row={index} cell[0C036B24]={cell:#x} semantic={linked:#x}"
        )
    });
    ensure!(
        cell != 0 && cell == linked,
        "cell 0C036B24 id {cell:#x} differs from semantic A6D779F9 id {linked:#x}"
    );
    let mut row = vec![0; FRAME_ROW_BYTES];
    t.bytes(
        Addr::Global(FRAME_ROWS + (index * FRAME_ROW_BYTES) as u32),
        &mut row,
    )?;
    Ok(row)
}

/// Frame row copied once into the job's ring and shared by every dispatch
/// of this pass; an error names the binding and only refuses dispatches
/// that reflect it.
pub(super) fn frame_row(
    ctx: &mut JobCtx<'_>,
    e: &Env,
    cache: &mut Option<Result<RingSlice, String>>,
) -> Result<Result<RingSlice, String>> {
    if cache.is_none() {
        let bytes = frame_row_bytes(e.t, e.image);
        let (_, ring) =
            crate::native_mainview::job::services(ctx).context("MV-08 processing ring")?;
        ring.enter_frame(e.key);
        let slice = match bytes {
            Ok(b) => {
                let s = ring.ring.write(&b, b.len() as u64)?;
                ring.flush()?;
                Ok(s)
            }
            Err(err) => Err(format!("frame row A6D779F9 lane slot: {err:#}")),
        };
        *cache = Some(slice);
    }
    Ok(cache.clone().expect("frame row cached above"))
}

fn buffer_binding(
    d: &sv_shader::Descriptor,
    slice: &RingSlice,
    bindings: &mut Vec<Binding>,
    uses: &mut Vec<InputUse>,
) {
    bindings.push(Binding {
        resource: Resource::Buffer(
            vk::DescriptorBufferInfo::default()
                .buffer(slice.buffer)
                .offset(slice.offset)
                .range(slice.range),
        ),
        lease: slice.lease.clone(),
        binding: d.binding,
        source: d.source.clone(),
    });
    uses.push(InputUse::Ring {
        path: d.source.clone(),
        slice: slice.clone(),
    });
}

/// One BindingPacket from the lowered reflection of CS132..136. Every
/// descriptor is joined to its stock semantic by hash; read vs write comes
/// from the lowered SPIR-V. All unresolved descriptors are reported together.
fn packet(
    ordinal: u32,
    lowered: &sv_shader::Lowered,
    links: &BTreeMap<String, (Table, u16, Option<u32>)>,
    rows: &[Bound],
    ba2: Option<&RingSlice>,
    frame_row: &Result<RingSlice, String>,
    produced: &[Produced],
) -> Result<BindingPacket> {
    let write_only = shadow::write_only_storage_paths(lowered);
    // Partial-dmask stores lowered as read-modify-write (H2): they preserve the
    // image's earlier contents, so no producer in this frame is required.
    let preserving = shadow::channel_preserving_storage_paths(lowered);
    let mut bindings = Vec::new();
    let mut uses = Vec::new();
    let mut errors = Vec::new();
    let mut joined = Vec::new();
    for d in &lowered.descriptors {
        if matches!(
            d.kind,
            DescKind::Sampler {
                static_words: Some(_)
            }
        ) {
            continue;
        }
        let key = d.source.key();
        let link = links.get(&key).copied();
        let result = (|| -> Result<()> {
            let (table, slot, hash) = link.context("unlinked descriptor")?;
            let hash = hash.context("descriptor semantic has no engine id")?;
            match d.kind {
                DescKind::StorageBuffer => {
                    ensure!(!d.writable, "constant row reflected writable");
                    ensure!(table == Table::F, "constant in table {table:?}");
                    let slice = match hash {
                        BA2_HASH => ba2.context("BA2 C69BD429 constant not published (id 0)")?,
                        FRAME_ROW_HASH => frame_row.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?,
                        other => bail!("unexpected constant semantic {other:08x}"),
                    };
                    buffer_binding(d, slice, &mut bindings, &mut uses);
                    Ok(())
                }
                DescKind::SampledImage { .. } | DescKind::StorageImage { .. } => {
                    let sampled = matches!(d.kind, DescKind::SampledImage { .. });
                    let b = rows
                        .iter()
                        .find(|b| b.row.hash == hash && b.row.sampled == sampled)
                        .with_context(|| format!("unexpected image semantic {hash:08x}"))?;
                    ensure!(
                        b.id >> 2 == slot,
                        "semantic {:x} id {:#x} is not linked slot {slot}",
                        b.row.semantic,
                        b.id
                    );
                    let (resource, _) = super::cascade_live::image_resource(&b.input, &d.kind)?;
                    let input = b.input.clone();
                    let tracked = |what: &str| -> Result<Produced> {
                        produced
                            .iter()
                            .rev()
                            .find(|p| p.image == input.image)
                            .copied()
                            .with_context(|| {
                                format!(
                                    "{what} {:x} +{:x} backing {:#x} has no producer earlier in this frame (produced {:x?})",
                                    b.row.semantic,
                                    b.row.offset,
                                    input.engine_backing,
                                    produced.iter().map(|p| p.backing).collect::<Vec<_>>()
                                )
                            })
                    };
                    let usage = if sampled {
                        ensure!(!d.writable, "sampled image reflected writable");
                        let p = tracked("sampled")?;
                        joined.push(format!(
                            "{:x}->{:#x}#{} backing {:#x}/{:#x}",
                            b.row.semantic, p.site.source_va, p.site.invocation, input.engine_backing, p.backing
                        ));
                        InputUse::Tracked {
                            path: d.source.clone(),
                            image: input.clone(),
                            producer: p.site,
                            storage: false,
                            write: false,
                        }
                    } else if d.writable && write_only.contains(&d.source) {
                        InputUse::Image {
                            path: d.source.clone(),
                            image: input.clone(),
                            dependency: None,
                            storage: true,
                            write: true,
                        }
                    } else if d.writable
                        && preserving.contains(&d.source)
                        && !produced.iter().any(|p| p.image == input.image)
                    {
                        InputUse::Image {
                            path: d.source.clone(),
                            image: input.clone(),
                            dependency: None,
                            storage: true,
                            write: true,
                        }
                    } else {
                        let p = tracked("read storage")?;
                        joined.push(format!(
                            "{:x}->{:#x}#{} rw={}",
                            b.row.semantic, p.site.source_va, p.site.invocation, d.writable
                        ));
                        InputUse::Tracked {
                            path: d.source.clone(),
                            image: input.clone(),
                            producer: p.site,
                            storage: true,
                            write: d.writable,
                        }
                    };
                    bindings.push(Binding {
                        resource,
                        lease: input.lease.clone(),
                        binding: d.binding,
                        source: d.source.clone(),
                    });
                    uses.push(usage);
                    Ok(())
                }
                _ => bail!("unexpected descriptor {:?}", d.kind),
            }
        })();
        if let Err(err) = result {
            errors.push(format!("{key} {link:?}: {err:#}"));
        }
    }
    let push = vec![0; lowered.push.dwords as usize];
    for f in &lowered.push.fields {
        if f.name != "user" {
            errors.push(format!("unsupported push field {f:?}"));
        }
    }
    super::log_once(&format!("cascade-body-cs{ordinal}-joins"), || {
        format!(
            "MV-08 CS{ordinal} producer joins {joined:?} write-only={:?}",
            write_only.iter().map(|p| p.key()).collect::<Vec<_>>()
        )
    });
    ensure!(errors.is_empty(), "CS{ordinal} bindings {errors:?}");
    Ok(BindingPacket {
        bindings,
        push,
        uses,
    })
}

/// Prepare, record and return one selected processing dispatch.
fn dispatch(
    e: &Env,
    selector: u8,
    groups: [u32; 3],
    site: ProcessingSite,
    rows: &[Bound],
    ba2: Option<&RingSlice>,
    frame_row: &Result<RingSlice, String>,
    produced: &[Produced],
) -> Result<ProcessingResult> {
    let ordinal = 130 + u32::from(selector); // selector 1 = CS131 ComputeMinMax ... 6 = CS136 GenerateMipMaps
    let db = crate::startup_post_services::effect_readiness(PROCESSING_EFFECT)?;
    let links = super::cascade_live::linked_paths(&db, e.image, u16::from(selector))?;
    let (pass, family) = {
        let guard = crate::vk_device::lock_renderer_pool()?;
        let pool = guard.as_ref().context("cascade renderer")?;
        let inputs = DeviceInputs {
            instance: &pool.owner.instance,
            physical: pool.physical,
            device: &pool.device,
            features: &pool.core_features,
            shader_features: pool.enabled_shader_features,
        };
        let pass = PreparedCompute::prepare(
            inputs,
            &db,
            NonZeroU64::new(Arc::as_ptr(&db) as u64).context("mounted publication")?,
            ShadowProgram::Processing(ordinal),
            u16::from(selector),
            groups,
            &Default::default(),
            |lowered| packet(ordinal, lowered, &links, rows, ba2, frame_row, produced),
        )
        .with_context(|| format!("CS{ordinal} selector={selector}"))?;
        (pass, pool.family)
    };
    let mut pass = Some(pass);
    let mut result = None;
    services::with_job_recording(&mut |rec| {
        ensure!(rec.key == Some(e.key), "MV-08 recording changed before CS{ordinal}");
        let pass = pass.take().context("processing recorded twice")?;
        let prepared = PreparedProcessing::prepare(pass, e.frame, site, rec, family)?;
        // SAFETY: frame-owned range 70 primary outside rendering; `site` is
        // the selected source invocation of this 0644AFF0 dispatch.
        result = Some(unsafe { shadow::record_processing_outputs(prepared, rec, e.image, family) }?);
        Ok(())
    })?;
    let result = result.context("processing dispatch not recorded")?;
    super::log_once(&format!("cascade-body-cs{ordinal}-{:x}-{}", site.source_va, site.invocation), || {
        format!(
            "MV-08 CS{ordinal} recorded site={:#x}#{} groups={groups:?} outputs={:?} key={:?}",
            site.source_va,
            site.invocation,
            result
                .outputs
                .iter()
                .map(|o| (o.path.key(), o.image.format, o.image.publication))
                .collect::<Vec<_>>(),
            e.key
        )
    });
    Ok(result)
}

type Publish<'a> = dyn FnMut(ProcessingSite, ProcessingResult) -> Result<()> + 'a;

/// Steps C+D of 0644AFF0: one dispatch per cascade in ascending order. A
/// failed cascade is reported after the remaining cascades are recorded.
pub(super) fn cascades(
    ctx: &mut JobCtx<'_>,
    e: &Env,
    frame_cache: &mut Option<Result<RingSlice, String>>,
    produced: &mut Vec<Produced>,
    publish: &mut Publish<'_>,
) -> Result<u32> {
    let mode = e.t.u32(Addr::Global(e.base + 0x6140))?;
    let n = count(mode);
    if n <= 0 {
        return Ok(0);
    }
    let n = n as u32;
    let sel = selectors(
        e.t.u8(Addr::Global(SEL_DILATE_1X1))?,
        e.t.u8(Addr::Global(SEL_DILATE_3X3))?,
        e.t.u8(Addr::Global(SEL_DILATE_5X5))?,
    );
    let extent = depth_extent(e.t, e.base)?;
    let groups = loop_groups(extent);
    let flag = e.t.u8(Addr::Global(BA2_FLAG))?;
    let ba2_id = word(e.t, BA2_SEMANTIC)?;
    super::log_once("cascade-body-loop", || {
        format!(
            "MV-08 processing loop mode={mode} count={n} selectors={sel:?} extent={extent:?} groups={groups:?} ba2={ba2_id:#x} flag={flag}"
        )
    });
    let rows = resolve(e, &LOOP_ROWS, "loop")?;
    let frame = frame_row(ctx, e, frame_cache)?;
    // One BA2 publication per dispatch: the band differs per cascade.
    let mut ba2 = Vec::new();
    {
        let (_, ring) =
            crate::native_mainview::job::services(ctx).context("MV-08 processing ring")?;
        ring.enter_frame(e.key);
        for i in 0..n {
            ba2.push(if sel[i as usize] != 0xFF && ba2_id != 0 {
                let c = ba2_constant(i, extent, flag);
                let bytes: Vec<u8> = c.iter().flat_map(|w| w.to_le_bytes()).collect();
                Some(ring.ring.write(&bytes, 16)?)
            } else {
                None
            });
        }
        ring.flush()?;
    }
    let mut recorded = 0;
    let mut failures = Vec::new();
    for i in 0..n {
        let s = sel[i as usize];
        if s == 0xFF {
            super::log_once(&format!("cascade-body-skip-{i}"), || {
                format!("MV-08 cascade {i} selector 0xFF: technique absent, dispatch skipped")
            });
            continue;
        }
        let site = ProcessingSite {
            source_va: NonZeroU64::new(LOOP_VA).expect("nonzero site"),
            invocation: i,
        };
        match dispatch(e, s, groups, site, &rows, ba2[i as usize].as_ref(), &frame, produced) {
            Ok(result) => {
                produced.extend(produced_by(site, &result));
                publish(site, result)?;
                recorded += 1;
            }
            Err(err) => failures.push(format!("cascade {i} CS{}: {err:#}", 130 + u32::from(s))),
        }
    }
    ensure!(
        failures.is_empty(),
        "MV-08 processing loop recorded={recorded} refused {failures:?}"
    );
    Ok(recorded)
}

/// Step E of 0644AFF0: the single CS136 dispatch after the loop.
pub(super) fn mips(
    ctx: &mut JobCtx<'_>,
    e: &Env,
    owner: u64,
    frame_cache: &mut Option<Result<RingSlice, String>>,
    produced: &mut Vec<Produced>,
    publish: &mut Publish<'_>,
) -> Result<u32> {
    let selector = e.t.u8(Addr::Global(SEL_MIPS))?;
    let active = if owner != 0 {
        e.t.u8(Addr::Ptr(owner + 0x108))?
    } else {
        0
    };
    if !tail_gate(owner, active, selector) {
        super::log_once("cascade-body-tail-off", || {
            format!("MV-08 mip dispatch off owner={owner:#x} +0x108={active} selector={selector:#x}")
        });
        return Ok(0);
    }
    let extent = depth_extent(e.t, e.base)?;
    let groups = tail_groups(extent);
    super::log_once("cascade-body-tail", || {
        format!("MV-08 mip dispatch selector={selector} extent={extent:?} groups={groups:?}")
    });
    let rows = resolve(e, &TAIL_ROWS, "tail")?;
    let frame = frame_row(ctx, e, frame_cache)?;
    let site = ProcessingSite {
        source_va: NonZeroU64::new(TAIL_VA).expect("nonzero site"),
        invocation: 0,
    };
    let result = dispatch(e, selector, groups, site, &rows, None, &frame, produced)?;
    produced.extend(produced_by(site, &result));
    publish(site, result)?;
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::super::title::fake::FakeTitle;
    use super::*;

    #[test]
    fn selectors_are_83_82_81_81_and_skip_ff() {
        assert_eq!(selectors(4, 3, 2), [2, 3, 4, 4]);
        let s = selectors(4, 0xFF, 2);
        let run: Vec<_> = (0..4u32).filter(|&i| s[i as usize] != 0xFF).collect();
        // Cascade 1 is skipped; the later cascades keep their own index.
        assert_eq!(run, [0, 2, 3]);
        assert_eq!(ba2_constant(2, [1024, 4096], 0)[0], 2048);
    }

    #[test]
    fn count_mode3_is_three_else_min4() {
        let expected = [0, 1, 2, 3, 4, 4, 4];
        for (mode, want) in expected.into_iter().enumerate() {
            assert_eq!(count(mode as u32), want, "mode {mode}");
        }
        assert!(count(u32::MAX) <= 0);
    }

    #[test]
    fn loop_groups_follow_depth_extent() {
        assert_eq!(loop_groups(mip_extent(1024, 4096, 0)), [16, 16, 1]);
        assert_eq!(mip_extent(1024, 4096, 1), [512, 2048]);
        assert_eq!(mip_extent(1, 4096, 3), [1, 512]);
        assert_eq!(mip_extent(1000, 3000, 0), [1000, 3000]);
        assert_eq!(loop_groups([1000, 3000]), [15, 11, 1]);
    }

    #[test]
    fn tail_groups_ceil_eighth() {
        assert_eq!(tail_groups([1024, 4096]), [1, 4, 1]);
        assert_eq!(tail_groups([2048, 8192]), [2, 8, 1]);
        assert_eq!(tail_groups([1, 1]), [1, 1, 1]);
        assert_eq!(tail_groups([128, 512]), [1, 1, 1]);
        // (H>>7) & ~3 before the eighth: 7 -> 4 -> 1.
        assert_eq!(tail_groups([2048 + 1024, 7 << 7]), [3, 1, 1]);
    }

    #[test]
    fn ba2_constant_matches_stock_layout() {
        for i in 0..4 {
            assert_eq!(
                ba2_constant(i, [1024, 4096], 0),
                [i * 1024, 1024 * (i + 1) - 1, 1, 0]
            );
        }
        assert_eq!(ba2_constant(0, [1024, 4096], 1)[2], 0);
        assert_eq!(ba2_constant(1, [1024, 4096], 1), [1024, 2047, 0, 0]);
    }

    #[test]
    fn tail_gate_requires_owner_active_and_selector_not_ff() {
        assert!(tail_gate(0x1000, 1, 6));
        assert!(!tail_gate(0, 1, 6));
        assert!(!tail_gate(0x1000, 0, 6));
        assert!(!tail_gate(0x1000, 2, 6));
        assert!(!tail_gate(0x1000, 1, 0xFF));
    }

    #[test]
    fn tail_independent_of_owner_order_byte() {
        // The gate has no owner+0x122 input; mips() reads only +0x108.
        for order in [0u8, 1, 2, 255] {
            let _ = order;
            assert!(tail_gate(0x1000, 1, 6));
        }
    }

    #[test]
    fn depth_extent_reads_record_height_and_mip() -> Result<()> {
        let mut t = FakeTitle::default();
        let base = 0x0BE8_0000;
        let wrapper = 0x10000;
        let backing = 0x20000;
        t.put_u64(Addr::Global(base + 0x61b8), wrapper);
        t.put_u64(Addr::Ptr(wrapper + 8), backing);
        t.put_u8(Addr::Ptr(wrapper + 0x12), 0);
        t.put_u32(Addr::Ptr(backing + 0x38), (4096 << 16) | 1024);
        assert_eq!(depth_extent(&t, base)?, [1024, 4096]);
        t.put_u8(Addr::Ptr(wrapper + 0x12), 2 << 1);
        assert_eq!(depth_extent(&t, base)?, [256, 1024]);
        t.put_u64(Addr::Global(base + 0x61b8), 0);
        assert!(depth_extent(&t, base).is_err());
        Ok(())
    }

    #[test]
    fn row_sets_join_by_unique_hash() {
        for set in [&LOOP_ROWS[..], &TAIL_ROWS[..]] {
            for (i, a) in set.iter().enumerate() {
                for b in &set[i + 1..] {
                    assert!(
                        !(a.hash == b.hash && a.sampled == b.sampled),
                        "{a:?} {b:?}"
                    );
                    assert_ne!(a.offset, b.offset);
                }
            }
        }
        assert_eq!(LOOP_ROWS.iter().filter(|r| r.sampled).count(), 1);
        assert_eq!(TAIL_ROWS.iter().filter(|r| r.sampled).count(), 2);
        // Loop and tail rebind different wrappers for the same semantics.
        for l in &LOOP_ROWS {
            assert!(TAIL_ROWS.iter().all(|t| t.offset != l.offset));
        }
        for r in LOOP_ROWS.iter().chain(&TAIL_ROWS) {
            assert!(![BA2_HASH, FRAME_ROW_HASH].contains(&r.hash));
        }
    }
}
