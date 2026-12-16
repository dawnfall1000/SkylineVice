//! Resolve the skinned cascade draw while the slice camera and graphics table
//! are active. A partial set remains private and cannot become a recorded draw.
#[path = "cascade_aux.rs"]
mod cascade_aux;
#[path = "cascade_frame_root.rs"]
mod cascade_frame_root;
#[path = "cascade_ped.rs"]
mod cascade_ped;
#[path = "cascade_pixel.rs"]
mod cascade_pixel;
#[path = "cascade_ripple.rs"]
pub(in crate::native_geometry::depth_lists) mod cascade_ripple;
#[path = "cascade_roots.rs"]
mod cascade_roots;
use super::super::depth_frame_rows;
use super::*;
use crate::native_geometry::mesh_route::mesh_frame_row;
use crate::native_geometry::world_raster::NativeSlots;
use crate::native_mainview::job;
use crate::startup_effect_readiness::PassStages;
use crate::startup_reader_draws::SlotView;
use crate::startup_sv_pixel_binding::binder;
use sv_frame::frame_graph::JobCtx;
use sv_prim::bind_tables::{self, Resolution};

pub(in crate::native_geometry::depth_lists) struct Inputs {
    pub(in crate::native_geometry::depth_lists) plan: BindPlan,
    frame: sv_frame::FrameGeneration,
    writes: Vec<DescriptorWrite>,
    variant: CascadeVariant,
    scalar: Option<(u16, u32)>,
    images: [Option<NativeBinding>; 2],
    strides: BTreeMap<u32, u32>,
    errors: Vec<String>,
}

impl Inputs {
    pub(in crate::native_geometry::depth_lists) fn storage(
        &self,
        packet: &Packet,
    ) -> Result<Storage> {
        ensure!(
            self.errors.is_empty()
                && if self.variant == CascadeVariant::MeshOnly {
                    self.scalar.is_none()
                } else {
                    self.scalar == Some((11, 0))
                },
            "incomplete cascade inputs"
        );
        let program = packet.program.as_ref().context("missing cascade program")?;
        ensure!(
            packet
                .mesh
                .as_ref()
                .is_some_and(|mesh| mesh.visibility == 0),
            "cascade needs direct geometry"
        );
        let mut plan = self.plan.clone();
        for b in &plan.bindings {
            let count = self
                .writes
                .iter()
                .filter(|w| w.binding == b.binding && w.ty == b.ty && w.set == 0)
                .count();
            ensure!(
                count == usize::from(b.immutable.is_none()),
                "cascade writes {count} at {}",
                b.binding
            );
        }
        if self.variant != CascadeVariant::Layered {
            ensure!(
                program.pass.required_zero_user_bits.is_empty(),
                "unexpected component selector"
            );
            use crate::native_geometry::mesh_route::caster_push;
            let push = if self.variant == CascadeVariant::PedCutout {
                caster_push::ped_cutout(&mut plan, &self.strides)?
            } else {
                caster_push::component(&mut plan, &self.strides)?
            };
            return Ok(Storage {
                plan,
                frame: self.frame,
                push,
                selector_dword: 0,
                writes: self.writes.clone(),
            });
        }
        // A150 is relative to each private descriptor. Use the same
        // direct selector and reflected stride packing as the proxy path.
        ensure!(
            program
                .pass
                .required_zero_user_bits
                .iter()
                .all(|&(i, b)| i == 10 && b == (1 << 28)),
            "unexpected selector {:?}",
            program.pass.required_zero_user_bits
        );
        let push = crate::native_geometry::mesh_route::cascade_push(&mut plan, &self.strides)?;
        Ok(Storage {
            plan,
            frame: self.frame,
            push,
            selector_dword: 10,
            writes: self.writes.clone(),
        })
    }
}

impl std::fmt::Debug for Inputs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut writes: Vec<_> = self.writes.iter().map(|w| w.binding).collect();
        writes.sort_unstable();
        let pending: Vec<_> = self
            .plan
            .bindings
            .iter()
            .filter(|b| !writes.contains(&b.binding) && b.immutable.is_none())
            .map(|b| b.binding)
            .collect();
        write!(
            f,
            "cascade frame={:?} writes={writes:?} scalar={:?} textures={:?} pending={pending:?} errors={:?}",
            self.frame,
            self.scalar,
            self.images.each_ref().map(Option::is_some),
            self.errors
        )
    }
}

fn component_matches(name: &str, pass: usize, ordinal: u32, hash: u64) -> bool {
    match (name, pass) {
        ("ped_standard_animal", 73) => ordinal == 878 && hash == 0x863c_0db3_d226_82f8,
        (_, 67) => component_hash(ordinal) == Some(hash),
        _ => false,
    }
}

#[test]
fn animal_component_requires_mounted_mesh() {
    let name = "ped_standard_animal";
    let hash = 0x863c_0db3_d226_82f8;
    assert!(component_matches(name, 73, 878, hash));
    assert!(!component_matches(name, 76, 878, hash));
    assert!(!component_matches(name, 73, 879, hash));
    assert!(!component_matches(name, 73, 878, hash ^ 1));
    assert!(!component_matches("ped_standard_lod_cutout", 73, 878, hash));
}

fn component_hash(ordinal: u32) -> Option<u64> {
    Some(match ordinal {
        1423 => 0x2bfe_595e_eb23_acb7,
        1317 => 0x5747_09bb_ec37_b858,
        1523 => 0xa125_bf6d_fdb8_5755,
        1631 => 0xa89b_52b3_945a_bec8,
        1228 => 0x9dcb_f3a8_2c53_50d6,
        _ => return None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CascadeVariant {
    MeshOnly,
    Layered,
    PedCutout,
}

fn verify(packet: &Packet) -> Result<CascadeVariant> {
    let plan = &packet.plan;
    let ready = &plan.readiness;
    let entry = ready
        .effect(plan.name)
        .context("missing mounted cascade effect")?;
    let pass = entry
        .pass(packet.selector as usize, packet.relative as usize)
        .context("missing cascade pass")?;
    ensure!(
        entry.ordinal == plan.effect_ordinal && pass.ordinal == plan.pass_ordinal,
        "cascade publication changed"
    );
    if let PassStages::Graphics {
        vertex,
        fragment: None,
        ..
    } = &pass.stages
    {
        let input = sv_shader::fxdb::pass_stage_input(ready, &pass.stages, *vertex)?;
        ensure!(
            vertex.family == 0
                && component_matches(
                    plan.name,
                    pass.ordinal,
                    vertex.ordinal,
                    sv_shader::fnv1a64(input.code)
                ),
            "unserved mesh-only component {vertex:?}"
        );
        return Ok(CascadeVariant::MeshOnly);
    }
    let PassStages::Graphics {
        vertex,
        fragment: Some(pixel),
        ..
    } = &pass.stages
    else {
        bail!("cascade needs mesh and pixel stages")
    };
    if matches!(
        (plan.name, pass.ordinal),
        ("ped_standard_lod_cutout", 54) | ("ped_standard_animal", 76)
    ) {
        // prepare_ped_cutout validates both mounted hashes and the exact
        // scalar, image and immutable sampler bindings before publication.
        return Ok(CascadeVariant::PedCutout);
    }
    for (stage, expected) in [
        (*vertex, (0, 1482, 0x4787_b9f8_8b22_8481u64)),
        (*pixel, (1, 1418, 0x06ab_3b70_f703_37bb)),
    ] {
        let input = sv_shader::fxdb::pass_stage_input(ready, &pass.stages, stage)?;
        let actual = (stage.family, stage.ordinal, sv_shader::fnv1a64(input.code));
        ensure!(actual == expected, "unserved cascade program {actual:x?}");
    }
    Ok(CascadeVariant::Layered)
}

pub(super) fn buffer(
    b: &PlannedBinding,
    slice: BufferSlice,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<DescriptorWrite> {
    ensure!(
        b.ty == vk::DescriptorType::STORAGE_BUFFER,
        "expected storage, got {:?}",
        b.ty
    );
    check(&slice, limits)?;
    Ok(DescriptorWrite {
        set: 0,
        binding: b.binding,
        ty: b.ty,
        sampler: vk::Sampler::null(),
        resource: DescriptorResource::Buffer(slice),
    })
}

pub(super) fn bound(
    mem: &dyn TitleMemory,
    frame: sv_frame::FrameGeneration,
    ctx: &mut JobCtx<'_>,
    packet: &Packet,
    proxy: usize,
    component: u32,
    b: &PlannedBinding,
    key: SlotKey,
    pair: &mut Option<crate::native_geometry::mesh_route::ShadowPair>,
    strides: &mut BTreeMap<u32, u32>,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<DescriptorWrite> {
    shared_bound(
        mem,
        frame,
        ctx,
        packet.plan.image,
        b,
        key,
        pair,
        strides,
        limits,
        Some((proxy, component, packet.plan.pass_ordinal == 67)),
        None,
        || {
            let program = packet.program.as_ref().context("missing cascade program")?;
            let programs: Vec<_> = program
                .pass
                .stages
                .iter()
                .map(|stage| stage.program())
                .collect();
            let linked = packet.linked.as_ref().context("missing cascade link")?;
            Ok(binder::read_only_storage_buffer(
                &linked.plan,
                &programs,
                key,
            ))
        },
    )
}

// Keep normal bind-table precedence. Only a selected inline entry can
// request reflection and reuse an immutable snapshot in this recording.
struct CascadeSlots<'a> {
    native: NativeSlots,
    frame: sv_frame::FrameGeneration,
    read_only: &'a dyn Fn() -> Result<bool>,
}

impl bind_tables::SlotResolver for CascadeSlots<'_> {
    fn owner_view(&self, key: SlotKey, word: usize) -> Option<SlotView> {
        self.native.owner_view(key, word)
    }

    fn record(&self, key: SlotKey, record: usize) -> Result<Option<NativeBinding>> {
        self.native.record(key, record)
    }

    fn inline(
        &self,
        key: SlotKey,
        buffer: &sv_prim::startup_ctx_inline_buffer::InlineBuffer,
    ) -> Result<Option<NativeBinding>> {
        if sv_prim::startup_reader_draws::share_inline_upload(key.table, buffer, || {
            (self.read_only)().unwrap_or(false)
        }) {
            // SAFETY: the active draw owns this frame, and the linked stages
            // prove read-only storage access for every alias of this key.
            unsafe {
                sv_prim::startup_ctx_inline_buffer::bind_cpu_read_only(
                    self.native.image,
                    buffer,
                    self.frame,
                )
                .map(Some)
            }
        } else {
            self.native.inline(key, buffer)
        }
    }
}

pub(super) fn shared_bound(
    mem: &dyn TitleMemory,
    frame: sv_frame::FrameGeneration,
    ctx: &mut JobCtx<'_>,
    image: usize,
    b: &PlannedBinding,
    key: SlotKey,
    pair: &mut Option<crate::native_geometry::mesh_route::ShadowPair>,
    strides: &mut BTreeMap<u32, u32>,
    limits: &vk::PhysicalDeviceLimits,
    ped: Option<(usize, u32, bool)>,
    carried: Option<&Packet>,
    read_only: impl Fn() -> Result<bool>,
) -> Result<DescriptorWrite> {
    let (binds, _) = job::services(ctx).context("missing cascade graphics services")?;
    let entry = binds.tables.gfx.entry(key);
    let slots = CascadeSlots {
        native: NativeSlots { image },
        frame,
        read_only: &read_only,
    };
    let native = match bind_tables::resolve(&slots, key, entry.as_ref()) {
        Resolution::Native(n) => n,
        // 00938B10 can already have published a mounted dictionary record.
        // The generic resolver does not own it. Recover its exact current
        // backing only, never replace an override with the latest global.
        Resolution::Stock if key.table == Table::B && b.ty == vk::DescriptorType::SAMPLED_IMAGE => {
            let Some(bind_tables::Bound::Record(selected)) = entry.as_ref().map(|e| &e.bound)
            else {
                bail!("graphics table Stock")
            };
            let record = selected.get();
            if matches!(key.slot, 248..=250) {
                // VS5146 reads the same fixed publications as the model path.
                // In particular B248 can point at the override, not the base.
                let Some(SlotView::Native(view)) =
                    crate::native_geometry::mesh_route::selected_sampled_image(
                        mem, image, key, &b.kind, record,
                    )?
                else {
                    bail!("graphics table Stock B{} selected={record:#x}", key.slot)
                };
                view
            } else {
                let object =
                    crate::native_mainview::selected_ripple_texture(mem, key.slot, record)?
                        .with_context(|| {
                            format!("graphics table Stock B{} selected={record:#x}", key.slot)
                        })?;
                let view = cascade_roots::ripple_image(mem, image, b, object, record)?;
                sv_core::startup_guard_log::observe_once(
                    "cascade selected ripple",
                    u64::from(key.slot),
                    || {
                        format!(
                            "B{} texture={object:#x} record={record:#x} {view:?}",
                            key.slot
                        )
                    },
                );
                view
            }
        }
        empty @ (Resolution::Null | Resolution::DefaultAddress)
            if matches!(key.table, Table::A | Table::F | Table::B) =>
        {
            // PS 1-1418 +11E4 loads the D2 image at USER2+7C0h.
            // 038E731E publishes the result of texture lookup 778EFFD4.
            // The common check_native below validates the actual view.
            if key.table == Table::B {
                ensure!(
                    b.ty == vk::DescriptorType::SAMPLED_IMAGE,
                    "no sampled image contract for {empty:?}"
                );
            } else if key.table == Table::A && key.slot == 1347 {
                ensure!(
                    b.ty == vk::DescriptorType::UNIFORM_TEXEL_BUFFER
                        && mem.u16_at(mem.global(0x0B9C_274A))? >> 2 == key.slot,
                    "missing skinned texel semantic"
                );
            } else {
                ensure!(read_only()?, "no read-only storage contract for {empty:?}");
            }
            if key.table == Table::A
                && b.ty == vk::DescriptorType::STORAGE_BUFFER
                && let Some(slice) = cascade_frame_root::resolve(mem, key)?
            {
                return buffer(b, slice, limits);
            }
            if key.table == Table::F && matches!(empty, Resolution::DefaultAddress) {
                // 0008EB28..49 selects [0E3BF158] for an unbound class-3
                // record. 0851C939..96A allocates 4000h and clears it.
                // Native startup can omit that console allocation. Preserve
                // its initialized contents, or copy the actual live block.
                let address = mem.global_ptr(0x0E3B_F158)?;
                let mut bytes = [0u8; 0x4000];
                if address != 0 {
                    mem.read_gpu_input(address, &mut bytes)?;
                }
                let uploads = job::upload_depth_material_rows(ctx, frame, &[bytes])?;
                let [receipt] = uploads.as_slice() else {
                    bail!("missing class-3 default address")
                };
                ensure!(
                    receipt.generation != 0 && receipt.range == 0x4000,
                    "invalid class-3 default address"
                );
                return buffer(b, receipt.buffer_slice(), limits);
            }
            if key.table == Table::F && key.slot == 249 {
                ensure!(
                    mem.u16_at(mem.global(0x0BF6_DD30))? >> 2 == key.slot,
                    "ped semantic changed"
                );
                let (proxy, component, _) = ped.context("missing ped row owner")?;
                let row = cascade_ped::capture(mem, proxy, component)?;
                let uploads = job::upload_depth_material_rows(ctx, frame, &[row])?;
                let [receipt] = uploads.as_slice() else {
                    bail!("missing ped row upload")
                };
                ensure!(
                    receipt.generation != 0 && receipt.range >= 48,
                    "invalid ped row upload"
                );
                return buffer(b, receipt.buffer_slice(), limits);
            }
            if key.table == Table::A && key.slot == 1347 {
                // 06379A37/0637A02E selects the state passed to 02601C90.
                // Pass 67 is the shadow route. Job 1 uses the first state.
                let (proxy, _, shadow) = ped.context("missing ped texel owner")?;
                let state = if shadow && mem.u16_at(proxy + 0xac0)? & 10 == 10 {
                    0x8f8
                } else {
                    0x220
                };
                let view = mem.u64_at(
                    proxy
                        .checked_add(state + 0x20)
                        .context("ped texel offset overflow")?,
                )? as usize;
                ensure!(view != 0, "missing ped texel view");
                let binding = crate::startup_reader_chokes::resolve_binding(image, view)?
                    .with_context(|| format!("unresolved ped texel view {view:#x}"))?;
                if matches!(&binding, NativeBinding::Buffer { owner: "misc", .. }) {
                    return misc_texel(b, image, view, &binding, strides);
                }
                binding
            } else if let Some(native) = cascade_roots::resolve(mem, image, key, carried)? {
                native
            } else if let Some(native) = cascade_roots::shadow(mem, image, key, b, pair)? {
                native
            } else if key.table == Table::A
                && key.slot == 143
                && crate::startup_native_pass_slots::engine_semantic_id(image, 0, 0x63d6_79ff) >> 2
                    == key.slot
            {
                let device = crate::vk_device::lock_renderer_pool()?
                    .as_ref()
                    .context("missing instance records device")?
                    .device
                    .handle();
                crate::startup_mode2_geometry::instance_records(image, device)?
            } else if let Some(SlotView::Cpu { ptr, len }) =
                mesh_frame_row::resolve(mem, crate::native_mainview::services::job_env()?.tls, key)?
            {
                fn upload<const N: usize>(
                    ctx: &mut JobCtx<'_>,
                    mem: &dyn TitleMemory,
                    frame: sv_frame::FrameGeneration,
                    ptr: usize,
                ) -> Result<BufferSlice> {
                    let mut row = [0; N];
                    mem.read(ptr, &mut row)?;
                    let uploaded = job::upload_depth_material_rows(ctx, frame, &[row])?;
                    let [receipt] = uploaded.as_slice() else {
                        bail!("missing cascade frame row receipt")
                    };
                    ensure!(
                        receipt.generation != 0 && receipt.range >= N as u64,
                        "invalid cascade frame row receipt"
                    );
                    Ok(receipt.buffer_slice())
                }
                let slice = match len {
                    0x80 => upload::<0x80>(ctx, mem, frame, ptr)?,
                    0x7fc => upload::<0x7fc>(ctx, mem, frame, ptr)?,
                    0x44 => upload::<0x44>(ctx, mem, frame, ptr)?,
                    0x290 => upload::<0x290>(ctx, mem, frame, ptr)?,
                    0x154 => upload::<0x154>(ctx, mem, frame, ptr)?,
                    0x120 => upload::<0x120>(ctx, mem, frame, ptr)?,
                    _ => bail!("unsupported frame row length {len:#x}"),
                };
                return buffer(b, slice, limits);
            } else {
                bail!("graphics table {empty:?}")
            }
        }
        other => bail!("graphics table {other:?}"),
    };
    native_write(b, native, strides, limits)
}

pub(super) fn misc_texel(
    b: &PlannedBinding,
    image: usize,
    view: usize,
    binding: &NativeBinding,
    strides: &mut BTreeMap<u32, u32>,
) -> Result<DescriptorWrite> {
    // mesh_route::cascade_pipeline checks component types for the draw's signature.
    binder::check_native_shape(b, binding)?;
    // The retained alias pins the object. Validate both the
    // initialized range and actual owner usage before caching.
    let alias =
        sv_prim::startup_prim_misc::with_owner(image, |owner| owner.initialized_texel_alias(view))?
            .context("missing misc texel owner")?;
    ensure!(
        matches!(binding,NativeBinding::Buffer {offset,range,shader_offset:0,..}
                        if *offset==alias.plan.byte_offset && *range==alias.plan.byte_len),
        "misc texel window changed"
    );
    strides.insert(b.binding, alias.plan.stride);
    let texel = crate::startup_texel_views::provide_owned(binding, b.ty, &alias.buffer)?;
    Ok(DescriptorWrite {
        set: 0,
        binding: b.binding,
        ty: b.ty,
        sampler: vk::Sampler::null(),
        resource: DescriptorResource::Texel(texel),
    })
}

pub(super) fn native_write(
    b: &PlannedBinding,
    native: NativeBinding,
    strides: &mut BTreeMap<u32, u32>,
    limits: &vk::PhysicalDeviceLimits,
) -> Result<DescriptorWrite> {
    // mesh_route::{cascade,depth}_pipeline check component types for the draw's signature.
    binder::check_native_shape(b, &native)?;
    if let NativeBinding::Buffer { element_stride, .. } = &native {
        if let Some(stride) =
            element_stride.or_else(|| sv_prim::startup_ctx_inline_buffer::inline_stride(&native))
        {
            strides.insert(b.binding, stride);
        }
    }
    if b.ty == vk::DescriptorType::UNIFORM_TEXEL_BUFFER {
        let view = crate::startup_reader_draws::texel_binding(&native, b.ty)
            .with_context(|| format!("cascade texel source {native:?}"))?;
        return Ok(DescriptorWrite {
            set: 0,
            binding: b.binding,
            ty: b.ty,
            sampler: vk::Sampler::null(),
            resource: DescriptorResource::Texel(view),
        });
    }
    match native {
        NativeBinding::Buffer {
            buffer: handle,
            offset,
            range,
            shader_offset,
            lease,
            ..
        } => {
            ensure!(
                shader_offset == 0,
                "binding needs byte bias {shader_offset}"
            );
            buffer(
                b,
                BufferSlice {
                    buffer: handle,
                    offset,
                    range,
                    lease,
                },
                limits,
            )
        }
        NativeBinding::Image { .. } => {
            ensure!(
                b.ty == vk::DescriptorType::SAMPLED_IMAGE,
                "unexpected cascade image usage"
            );
            Ok(DescriptorWrite {
                set: 0,
                binding: b.binding,
                ty: b.ty,
                sampler: vk::Sampler::null(),
                resource: DescriptorResource::Image {
                    binding: native,
                    layout_use: crate::startup_reader_chokes::ImageUse::Sampled,
                },
            })
        }
    }
}

pub(in crate::native_geometry::depth_lists) fn prepare(
    ctx: &mut JobCtx<'_>,
    mem: &dyn TitleMemory,
    projection: Option<&DepthProjection>,
    packet: &Packet,
    proxy: usize,
    component: u32,
    requested_lod: u8,
) -> Result<Inputs> {
    let variant = verify(packet)?;
    let component_inputs = variant == CascadeVariant::MeshOnly
        || (variant == CascadeVariant::PedCutout && packet.plan.name == "ped_standard_animal");
    let camera = projection.context("missing cascade projection")?;
    let linked = packet
        .linked
        .as_ref()
        .context("missing linked cascade program")?;
    let user = PassUserData::from_link_bytes(linked.link.user)?;
    let slots = Slots::new(linked.slot, camera.t_id, camera.p_id)?;
    let limits = crate::vk_device::with_startup_device(|instance, physical, _| {
        // SAFETY: the live device owner supplies the associated physical handle.
        Ok(unsafe { instance.get_physical_device_properties(physical) }.limits)
    })?;
    let mut out = Inputs {
        plan: linked.plan.clone(),
        frame: camera.frame,
        writes: Vec::new(),
        variant,
        scalar: None,
        images: [None, None],
        strides: BTreeMap::new(),
        errors: Vec::new(),
    };
    if !linked.link.misses.is_empty() {
        out.errors
            .push(format!("link misses {:?}", linked.link.misses));
    }
    if variant == CascadeVariant::PedCutout {
        // PS908 PC14 reads only the first T32 index at the private row origin.
        // Its sampler is immutable. No skin workspace or mesh texture bank.
        match super::caster_alpha::prepare_ped_cutout(mem, packet, &mut out.plan, &limits) {
            Ok(writes) => {
                out.writes.extend(writes);
                out.scalar = Some((11, 0));
            }
            Err(e) => out.errors.push(format!("PS908 A150: {e:#}")),
        }
    } else if variant == CascadeVariant::Layered {
        match cascade_scalar::prepare(ctx, camera.frame, packet, &mut out.plan, &limits, mem) {
            Ok(s) => {
                out.writes.push(s.write);
                match s.mesh_bank {
                    Ok(writes) => out.writes.extend(writes),
                    Err(e) => out.errors.push(format!("mesh bank: {e:#}")),
                }
                out.scalar = Some(s.user);
                for (dest, image) in s.images.into_iter().enumerate() {
                    match image {
                        Ok(n) => out.images[dest] = Some(n),
                        Err(e) => out.errors.push(format!("image {dest}: {e:#}")),
                    }
                }
            }
            Err(e) => out.errors.push(format!("A150: {e:#}")),
        }
    }
    for (label, result) in [
        ("inline", inline(packet, &mut out.plan, &user, &limits)),
        (
            "samplers",
            if variant != CascadeVariant::Layered {
                Ok(Vec::new())
            } else {
                cascade_samplers::prepare(packet, &mut out.plan)
            },
        ),
    ] {
        match result {
            Ok(writes) => out.writes.extend(writes),
            Err(e) => out.errors.push(format!("{label}: {e:#}")),
        }
    }
    let rows = depth_frame_rows::Snapshot::capture(mem).and_then(|s| s.upload(ctx, camera.frame));
    let ripple = component_inputs
        && matches!(
            packet
                .program
                .as_ref()
                .context("cascade program")?
                .pass
                .mesh()
                .lowered
                .key
                .ordinal,
            1631 | 1228 | 878 | 879
        );
    let mut pair = None;
    for b in &out.plan.bindings {
        let Some(key) = b.slot else { continue };
        if ripple && matches!(b.binding, 12 | 21) {
            continue;
        }
        if key.table == Table::A && key.slot == 150 {
            continue;
        }
        let result = (|| -> Result<_> {
            if let Ok(role) = slots.role(&user, &b.source, key) {
                if role == Role::Projection
                    && b.stages == (vk::ShaderStageFlags::FRAGMENT | vk::ShaderStageFlags::MESH_EXT)
                {
                    return buffer(b, camera.slice.buffer_slice(), &limits);
                }
                return common(packet, camera, role, b, &limits);
            }
            if key.table == Table::A && matches!(key.slot, 283 | 144) {
                let rows = rows.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
                let (_, slice) = rows
                    .iter()
                    .find(|(slot, _)| *slot == key.slot)
                    .context("missing selected frame row")?;
                return buffer(b, slice.clone(), &limits);
            }
            if component_inputs
                && key.table == Table::A
                && b.ty == vk::DescriptorType::STORAGE_BUFFER
            {
                let mut row = None;
                crate::native_mainview::services::with_job_recording(&mut |rec| {
                    ensure!(
                        rec.key == Some(camera.frame),
                        "component geometry frame mismatch"
                    );
                    row = crate::sched::startup_instance_culling::caster_row(
                        packet.plan.image,
                        rec,
                        key.slot,
                    )?;
                    Ok(())
                })?;
                if let Some((slice, stride)) = row {
                    out.strides.insert(b.binding, stride);
                    return buffer(b, slice, &limits);
                }
            }
            if component_inputs
                && matches!(
                    (key.table, key.slot),
                    (Table::A, 832 | 833) | (Table::F, 130)
                )
            {
                let (binds, _) =
                    job::services(ctx).context("missing component graphics services")?;
                let entry = binds.tables.gfx.entry(key);
                let slots = NativeSlots {
                    image: packet.plan.image,
                };
                let inherited_null = matches!(
                    bind_tables::resolve(&slots, key, entry.as_ref()),
                    Resolution::Null
                );
                if let Some(write) = cascade_aux::write(
                    ctx,
                    camera.frame,
                    &mut out.strides,
                    &limits,
                    inherited_null,
                    mem,
                    proxy,
                    component,
                    requested_lod,
                    packet,
                    b,
                    key,
                )? {
                    return Ok(write);
                }
            }
            bound(
                mem,
                camera.frame,
                ctx,
                packet,
                proxy,
                component,
                b,
                key,
                &mut pair,
                &mut out.strides,
                &limits,
            )
        })();
        match result {
            Ok(w) => out.writes.push(w),
            Err(e) => out
                .errors
                .push(format!("b{} {:?}{}: {e:#}", b.binding, key.table, key.slot)),
        }
    }
    if ripple && let Err(e) = cascade_ripple::prepare(mem, packet, &mut out, &limits) {
        out.errors.push(format!("component ripple bank: {e:#}"));
    }
    if variant == CascadeVariant::Layered
        && let Err(e) =
            cascade_pixel::prepare(ctx, mem, proxy, component, packet, &mut out, &limits)
    {
        out.errors.push(format!("pixel bank: {e:#}"));
    }
    Ok(out)
}
