//! CPU contracts only: authored reflection/handles, not a title shader or GPU witness.
use super::super::title_mem::FakeMemory;
use super::*;
use std::cell::RefCell;
use std::ptr::NonNull;
use sv_prim::bind_tables::{
    BindTables, Bound, Route, SlotClass,
    ring::{RingLimits, RingMemory, RingPage},
};
use sv_prim::startup_reader_draws::Table;
use sv_shader::{
    BindingDetail, DescKind, Descriptor, Lowered, PushField, PushLayout, ResourcePath,
};

fn descriptor(binding: u32, kind: DescKind, root: u16, chain: Vec<(u32, bool)>) -> Descriptor {
    Descriptor {
        set: 0,
        binding,
        kind,
        source: ResourcePath {
            user_sgpr: root,
            chain,
            byte: 0,
            dynamic: false,
        },
        writable: false,
        detail: BindingDetail::Single,
    }
}
fn stage(descriptors: Vec<Descriptor>) -> Lowered {
    Lowered {
        stage: sv_shader::Stage::Vertex,
        key: sv_shader::StageKey {
            family: 0,
            ordinal: 1,
        },
        spirv: vec![0x0723_0203, 0x0001_0600, 0, 8, 0],
        workgroup: None,
        wave: sv_shader::WaveModel::Subgroup,
        required_subgroup_size: None,
        descriptors,
        push: PushLayout::default(),
        vertex_inputs: vec![],
        vertex_fetches: vec![],
        inputs: vec![],
        outputs: vec![],
        uses_lds_dwords: 0,
        fingerprint: 1,
        notes: vec![],
        single_sample_contract: false,
        requires_fragment_quad_control: false,
    }
}
fn program(lowered: &Lowered, flags: vk::ShaderStageFlags) -> binder::StageProgram<'_> {
    binder::StageProgram {
        flags,
        lowered,
        vertex_tables: vec![],
        user_end: 4,
    }
}
fn key() -> SlotKey {
    SlotKey {
        stage: 0,
        table: Table::A,
        slot: 1,
        dword: 0,
    }
}
fn slot_plan() -> Result<(binder::BindPlan, binder::PlannedBinding)> {
    let lower = stage(vec![descriptor(5, DescKind::StorageBuffer, 0, vec![])]);
    let user = binder::PassUserData {
        tables: [Some(0), None, None, None],
        ..Default::default()
    };
    let p = binder::plan(
        &user,
        &[key()],
        &[program(&lower, vk::ShaderStageFlags::VERTEX)],
    )?;
    let binding = p.bindings[0].clone();
    Ok((p, binding))
}
fn fixed() -> FixedInput {
    FixedInput {
        raster: 1,
        depth: 2,
        color: 3,
        stencil_reference: 7,
        write_mask: 0x21,
        blend_constants: [0.25, 0.5, 0.75, 1.0],
    }
}
fn states() -> Result<(
    state::RasterState,
    state::DepthStencilState,
    state::ColorBlendState,
)> {
    let mut r = [0; 16];
    r[0] = 3;
    r[1] = 3;
    r[2] = 1;
    r[12] = 1;
    let mut d = [0; 24];
    d[0] = 1;
    d[1] = 1;
    d[2] = 7;
    let mut c = [0; 68];
    c[1] = 1;
    c[4..12].copy_from_slice(&[1, 5, 6, 1, 2, 1, 1, 15]);
    c[12..20].copy_from_slice(&[0, 2, 1, 1, 2, 1, 1, 15]);
    Ok((
        state::RasterState::from_key(&r)?,
        state::DepthStencilState::from_key(&d)?,
        state::ColorBlendState::from_key(&c)?,
    ))
}

#[test]
fn shared_slot_and_stage_relocation_preserve_one_binding() -> Result<()> {
    let mut vs = stage(vec![descriptor(5, DescKind::StorageBuffer, 0, vec![])]);
    vs.spirv.extend([(4 << 16) | 71, 1, 33, 5]);
    vs.push = PushLayout {
        dwords: 2,
        fields: vec![PushField {
            name: "user".into(),
            at: 0,
            dwords: 2,
        }],
    };
    let mut ps = stage(vec![descriptor(9, DescKind::StorageBuffer, 0, vec![])]);
    ps.spirv.extend([
        (4 << 16) | 71,
        1,
        33,
        9,
        (4 << 16) | 32,
        2,
        9,
        3,
        (4 << 16) | 59,
        2,
        4,
        9,
        (5 << 16) | 72,
        3,
        0,
        35,
        0,
    ]);
    ps.push = vs.push.clone();
    let user = binder::PassUserData {
        tables: [Some(0), None, None, None],
        ..Default::default()
    };
    let programs = [
        program(&vs, vk::ShaderStageFlags::VERTEX),
        program(&ps, vk::ShaderStageFlags::FRAGMENT),
    ];
    let plan = binder::plan(&user, &[key()], &programs)?;
    assert_eq!(plan.bindings.len(), 1);
    assert_eq!(
        plan.bindings[0].stages,
        vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT
    );
    assert_eq!(
        descriptor_sources(&plan, &user, &programs)?,
        [ResourceSource::Slot(key())]
    );
    let relocated = binder::relocated_modules(&plan, &programs)?;
    assert_eq!(relocated[0].1[8], 0);
    assert_eq!(relocated[1].1[8], 0);
    assert_eq!(relocated[1].1.last(), Some(&8));
    assert_eq!(plan.push_ranges()[1].offset, 8);
    Ok(())
}

#[test]
fn inline_buffer_maps_only_proved_range_and_never_console_address() -> Result<()> {
    let lower = stage(vec![descriptor(
        4,
        DescKind::StorageBuffer,
        4,
        vec![(u32::MAX - 1, false)],
    )]);
    let user = binder::PassUserData {
        inline: [Some((4, 2)), Some((10, 1))],
        ..Default::default()
    };
    let programs = [program(&lower, vk::ShaderStageFlags::VERTEX)];
    let plan = binder::plan(&user, &[], &programs)?;
    assert_eq!(
        descriptor_sources(&plan, &user, &programs)?,
        [ResourceSource::Inline(0, 0)]
    );
    let ambiguous = binder::PassUserData {
        inline: [Some((4, 2)), Some((4, 1))],
        ..Default::default()
    };
    let result = binder::plan(&ambiguous, &[], &programs)
        .and_then(|p| descriptor_sources(&p, &ambiguous, &programs));
    assert!(result.is_err());
    let mut dynamic = lower;
    dynamic.descriptors[0].source.dynamic = true;
    let programs = [program(&dynamic, vk::ShaderStageFlags::VERTEX)];
    let result =
        binder::plan(&user, &[], &programs).and_then(|p| descriptor_sources(&p, &user, &programs));
    assert!(result.is_err());
    Ok(())
}

#[test]
fn bank_and_static_samplers_are_explicit_descriptor_sources() -> Result<()> {
    let mut array = descriptor(
        7,
        DescKind::Sampler { static_words: None },
        0,
        vec![(0, true)],
    );
    array.source.dynamic = true;
    array.detail = BindingDetail::RuntimeSamplerArray { entry_bytes: 16 };
    let count = Descriptor {
        binding: 8,
        kind: DescKind::StorageBuffer,
        detail: BindingDetail::RuntimeSamplerCount { array_binding: 7 },
        ..array.clone()
    };
    let lower = stage(vec![
        array,
        count,
        descriptor(
            9,
            DescKind::Sampler {
                static_words: Some([0; 4]),
            },
            0,
            vec![],
        ),
    ]);
    let user = binder::PassUserData {
        global: Some(0),
        ..Default::default()
    };
    let programs = [program(&lower, vk::ShaderStageFlags::VERTEX)];
    let plan = binder::plan(&user, &[], &programs)?;
    assert_eq!(
        descriptor_sources(&plan, &user, &programs)?,
        [
            ResourceSource::Bank,
            ResourceSource::Count,
            ResourceSource::Static([0; 4])
        ]
    );
    Ok(())
}

#[test]
fn missing_scalar_refuses_but_explicit_zero_and_pointer_zero_are_distinct() -> Result<()> {
    let mut lower = stage(vec![]);
    lower.push = PushLayout {
        dwords: 4,
        fields: vec![PushField {
            name: "user".into(),
            at: 0,
            dwords: 4,
        }],
    };
    let user = binder::PassUserData {
        tables: [Some(0), None, None, None],
        ..Default::default()
    };
    let plan = binder::plan(&user, &[], &[program(&lower, vk::ShaderStageFlags::VERTEX)])?;
    let mut scalars = UserDataShadow::default();
    scalars.set_scalars(2, &[17], 16)?;
    assert!(push_constants(&plan, &scalars, &[]).is_err());
    scalars.set_scalars(3, &[0], 16)?;
    let push = push_constants(&plan, &scalars, &[])?;
    assert_eq!(&push[0].bytes[..8], &[0; 8]);
    assert_eq!(&push[0].bytes[8..12], &17u32.to_le_bytes());
    assert_eq!(&push[0].bytes[12..], &[0; 4]);
    Ok(())
}

#[test]
fn typed_stride_is_not_a_scalar_fallback_and_duplicates_refuse() -> Result<()> {
    let mut lower = stage(vec![]);
    lower.push = PushLayout {
        dwords: 2,
        fields: vec![
            PushField {
                name: "user".into(),
                at: 0,
                dwords: 1,
            },
            PushField {
                name: "buffer_stride_0".into(),
                at: 1,
                dwords: 1,
            },
        ],
    };
    let plan = binder::plan(
        &binder::PassUserData::default(),
        &[],
        &[program(&lower, vk::ShaderStageFlags::VERTEX)],
    )?;
    let mut scalars = UserDataShadow::default();
    scalars.set_scalars(0, &[9, 123], 16)?;
    assert!(push_constants(&plan, &scalars, &[]).is_err());
    let stride = (vk::ShaderStageFlags::VERTEX, 1, 32);
    assert_eq!(
        &push_constants(&plan, &scalars, &[stride])?[0].bytes[4..],
        &32u32.to_le_bytes()
    );
    assert!(push_constants(&plan, &scalars, &[stride, stride]).is_err());
    assert!(push_constants(&plan, &scalars, &[(vk::ShaderStageFlags::VERTEX, 1, 0)]).is_err());
    Ok(())
}

#[test]
fn unknown_owner_and_non_user_push_field_are_named_failures() -> Result<()> {
    let mut lower = stage(vec![descriptor(
        4,
        DescKind::StorageBuffer,
        0,
        vec![(u32::MAX, false)],
    )]);
    let programs = [program(&lower, vk::ShaderStageFlags::VERTEX)];
    let user = binder::PassUserData::default();
    assert!(
        binder::plan(&user, &[], &programs)
            .and_then(|p| descriptor_sources(&p, &user, &programs))
            .is_err()
    );
    lower.descriptors.clear();
    lower.push = PushLayout {
        dwords: 1,
        fields: vec![PushField {
            name: "unproved_model".into(),
            at: 0,
            dwords: 1,
        }],
    };
    let programs = [program(&lower, vk::ShaderStageFlags::VERTEX)];
    assert!(
        binder::plan(&user, &[], &programs)
            .and_then(|p| descriptor_sources(&p, &user, &programs))
            .is_err()
    );
    Ok(())
}

#[test]
fn fixed_ids_must_be_committed_and_missing_reference_is_not_zero() -> Result<()> {
    let mut material = MaterialState::default();
    assert!(check_fixed_selection(&material, fixed()).is_err());
    material.fixed = super::super::world_material::FixedState {
        raster: Some(1),
        depth: Some(2),
        color: Some(3),
        stencil: Some(7),
    };
    check_fixed_selection(&material, fixed())?;
    material.fixed.stencil = None;
    assert!(
        check_fixed_selection(
            &material,
            FixedInput {
                stencil_reference: 0,
                ..fixed()
            }
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn shared_state_decoders_preserve_independent_masks_and_depth() -> Result<()> {
    let (r, d, c) = states()?;
    let (blend, depth, raster) = decode_fixed(
        r,
        d,
        c,
        fixed(),
        &[vk::Format::R8G8B8A8_UNORM; 2],
        Some(vk::Format::D32_SFLOAT),
    )?;
    assert_eq!(blend[0].color_write_mask.as_raw(), 1);
    assert_eq!(blend[1].color_write_mask.as_raw(), 2);
    assert_eq!(blend[0].src_color_blend_factor, vk::BlendFactor::SRC_ALPHA);
    assert_eq!(blend[1].blend_enable, vk::FALSE);
    assert_eq!(
        depth.expect("depth attachment").depth_compare,
        vk::CompareOp::GREATER_OR_EQUAL
    );
    assert_eq!(raster.cull, vk::CullModeFlags::BACK);
    assert!(decode_fixed(r, d, c, fixed(), &[], None).is_err());
    assert!(
        decode_fixed(
            state::RasterState {
                conservative: true,
                ..r
            },
            d,
            c,
            fixed(),
            &[],
            Some(vk::Format::D32_SFLOAT)
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn unsupported_vertex_formats_and_static_comparison_do_not_approximate() -> Result<()> {
    assert!(check_engine_format(0x16).is_err());
    assert!(check_engine_format(0x1A).is_err());
    check_engine_format(0x0C)?;
    let mut code = vec![0x0723_0203, 0x0001_0600, 0, 1, 0];
    check_static_compare(&code)?;
    code.extend([(1 << 16) | 89]);
    assert!(check_static_compare(&code).is_err());
    Ok(())
}

struct HeapRing;
impl RingMemory for HeapRing {
    fn allocate(&mut self, size: u64) -> Result<RingPage> {
        let mut bytes = vec![0u8; size as usize].into_boxed_slice();
        let mapped = NonNull::new(bytes.as_mut_ptr()).context("empty heap ring")?;
        Ok(RingPage {
            buffer: vk::Buffer::from_raw(mapped.as_ptr() as u64),
            memory: vk::DeviceMemory::null(),
            memory_offset: 0,
            mapped,
            size,
            coherent: true,
            lease: Arc::new(bytes),
        })
    }
}
fn ring() -> FrameRing {
    FrameRing::new(
        Box::new(HeapRing),
        RingLimits {
            min_storage_buffer_offset_alignment: 16,
            min_uniform_buffer_offset_alignment: 16,
            min_texel_buffer_offset_alignment: 16,
            non_coherent_atom_size: 16,
        },
        256,
    )
}
struct Resolver(RefCell<Option<NativeBinding>>);
impl SlotResolver for Resolver {
    fn owner_view(&self, _: SlotKey, _: usize) -> Option<SlotView> {
        None
    }
    fn record(&self, _: SlotKey, _: usize) -> Result<Option<NativeBinding>> {
        Ok(self.0.borrow().clone())
    }
    fn inline(
        &self,
        _: SlotKey,
        _: &sv_prim::startup_ctx_inline_buffer::InlineBuffer,
    ) -> Result<Option<NativeBinding>> {
        bail!("unexpected inline lookup")
    }
}
fn buffer(owner: Lease, handle: u64) -> NativeBinding {
    NativeBinding::Buffer {
        owner: "fixture",
        buffer: vk::Buffer::from_raw(handle),
        offset: 16,
        range: 64,
        element_stride: None,
        shader_offset: 0,
        format: None,
        lease: owner,
    }
}
fn buffer_resource(resource: DescriptorResource) -> BufferSlice {
    match resource {
        DescriptorResource::Buffer(b) => b,
        _ => panic!("expected buffer"),
    }
}

#[test]
fn pending_cpu_is_copied_into_existing_ring_and_pins_old_bytes() -> Result<()> {
    let (_, binding) = slot_plan()?;
    let mut mem = FakeMemory::default();
    mem.write(0x10000, &[1, 2, 3, 4])?;
    let mut tables = BindTables::new(false);
    tables.gfx.bind_pending_cpu(SlotClass::C0, 4, 0x10000, 4)?;
    let snapshot = tables.gfx.snapshot(&[key()]);
    let resolver = Resolver(RefCell::new(None));
    let mut ring = ring();
    let resource = buffer_resource(slot_resource(
        &binding,
        key(),
        &snapshot,
        &resolver,
        &mem,
        &mut ring,
    )?);
    mem.write(0x10000, &[9; 4])?;
    ring.end_frame(1);
    ring.retire(1);
    let next = ring.write(&[7; 256], 256)?;
    // SAFETY: the CPU-only HeapRing handles encode their owned mapped pointer;
    // resource keeps its page pinned and no writer is concurrent in this test.
    let old = unsafe {
        std::slice::from_raw_parts((resource.buffer.as_raw() + resource.offset) as *const u8, 4)
    };
    assert_eq!(old, &[1, 2, 3, 4]);
    assert_ne!(resource.buffer, next.buffer);
    Ok(())
}

#[test]
fn snapshot_missing_duplicate_null_and_stock_never_guess_a_resource() -> Result<()> {
    let (_, binding) = slot_plan()?;
    let mut ring = ring();
    let mem = FakeMemory::default();
    let resolver = Resolver(RefCell::new(None));
    let mut tables = BindTables::new(false);
    let missing = tables.gfx.snapshot(&[]);
    assert!(slot_resource(&binding, key(), &missing, &resolver, &mem, &mut ring).is_err());
    let mut snapshot = tables.gfx.snapshot(&[key()]);
    assert!(slot_resource(&binding, key(), &snapshot, &resolver, &mem, &mut ring).is_err());
    snapshot.entries.push(snapshot.entries[0].clone());
    assert!(slot_resource(&binding, key(), &snapshot, &resolver, &mem, &mut ring).is_err());
    tables.bind(
        Route::GraphicsOnly,
        SlotClass::C0,
        4,
        Bound::record(0x10000),
    )?;
    assert!(
        slot_resource(
            &binding,
            key(),
            &tables.gfx.snapshot(&[key()]),
            &resolver,
            &mem,
            &mut ring
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn same_address_replacement_keeps_exact_old_native_generation_lease() -> Result<()> {
    let (_, binding) = slot_plan()?;
    let mut ring = ring();
    let mem = FakeMemory::default();
    let mut tables = BindTables::new(false);
    tables.bind(
        Route::GraphicsOnly,
        SlotClass::C0,
        4,
        Bound::record(0x10000),
    )?;
    let snapshot = tables.gfx.snapshot(&[key()]);
    let old = Arc::new(1u64);
    let weak = Arc::downgrade(&old);
    let resolver = Resolver(RefCell::new(Some(buffer(old.clone(), 10))));
    let first = buffer_resource(slot_resource(
        &binding,
        key(),
        &snapshot,
        &resolver,
        &mem,
        &mut ring,
    )?);
    drop(old);
    *resolver.0.borrow_mut() = Some(buffer(Arc::new(2u64), 20));
    let second = buffer_resource(slot_resource(
        &binding,
        key(),
        &snapshot,
        &resolver,
        &mem,
        &mut ring,
    )?);
    assert_eq!(first.buffer.as_raw(), 10);
    assert_eq!(second.buffer.as_raw(), 20);
    assert!(weak.upgrade().is_some());
    drop(first);
    assert!(weak.upgrade().is_none());
    Ok(())
}

#[test]
fn inline_claims_match_original_binding_and_stage_after_relocation() -> Result<()> {
    let vs = stage(vec![descriptor(
        4,
        DescKind::StorageBuffer,
        4,
        vec![(u32::MAX - 1, false)],
    )]);
    let ps = stage(vec![descriptor(
        19,
        DescKind::StorageBuffer,
        6,
        vec![(u32::MAX - 1, false)],
    )]);
    let user = binder::PassUserData {
        inline: [Some((4, 2)), None],
        ..Default::default()
    };
    let programs = [
        program(&vs, vk::ShaderStageFlags::VERTEX),
        program(&ps, vk::ShaderStageFlags::FRAGMENT),
    ];
    let mut plan = binder::plan(&user, &[], &programs)?;
    assert_eq!(
        descriptor_sources(&plan, &user, &programs)?,
        [ResourceSource::Inline(0, 0), ResourceSource::Inline(0, 1)]
    );
    // An identically numbered claim in another stage is not authorized.
    plan.owner_claims
        .push((vk::ShaderStageFlags::FRAGMENT, "binding 4: unowned".into()));
    assert!(descriptor_sources(&plan, &user, &programs).is_err());
    Ok(())
}

#[test]
fn attachment_format_features_are_required_and_absent_slots_do_not_blend() -> Result<()> {
    let (r, d, c) = states()?;
    let (blends, _, _) = decode_fixed(
        r,
        d,
        c,
        fixed(),
        &[vk::Format::R8G8B8A8_UNORM, vk::Format::UNDEFINED],
        Some(vk::Format::D32_SFLOAT),
    )?;
    assert_eq!(blends[1].blend_enable, vk::FALSE);
    let formats = [vk::Format::R8G8B8A8_UNORM, vk::Format::UNDEFINED];
    assert!(
        check_attachment_features(&formats, None, &blends, |_| {
            vk::FormatFeatureFlags::COLOR_ATTACHMENT
        })
        .is_err()
    );
    check_attachment_features(&formats, Some(vk::Format::D32_SFLOAT), &blends, |f| {
        if f == vk::Format::D32_SFLOAT {
            vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT
        } else {
            vk::FormatFeatureFlags::COLOR_ATTACHMENT
                | vk::FormatFeatureFlags::COLOR_ATTACHMENT_BLEND
        }
    })?;
    assert!(
        check_attachment_features(&formats, Some(vk::Format::D32_SFLOAT), &blends, |_| {
            vk::FormatFeatureFlags::COLOR_ATTACHMENT
                | vk::FormatFeatureFlags::COLOR_ATTACHMENT_BLEND
        })
        .is_err()
    );
    Ok(())
}

#[test]
fn allocation_generation_is_a_join_token_not_pipeline_shape() -> Result<()> {
    use super::super::world_item::{VertexBinding, VertexSource};
    let source = VertexSource {
        root: 1,
        generation: 1,
        declaration: 2,
        layout: 3,
        count: 4,
        stride: 16,
    };
    let bindings = [VertexBinding {
        description: vk::VertexInputBindingDescription::default()
            .binding(0)
            .stride(16),
        root_offset: 0,
        range: 64,
    }];
    let attrs = [vk::VertexInputAttributeDescription::default()
        .location(0)
        .binding(0)
        .format(vk::Format::R32G32B32_SFLOAT)];
    let first = ClassicVertexInput {
        source,
        bindings: &bindings,
        attributes: &attrs,
    };
    let second = ClassicVertexInput {
        source: VertexSource {
            generation: 2,
            ..source
        },
        bindings: &bindings,
        attributes: &attrs,
    };
    assert_ne!(first.source, second.source);
    assert_eq!(vertex_signature(&first), vertex_signature(&second));
    check_vertex_span(&first)?;
    let too_short = [VertexBinding {
        range: 63,
        ..bindings[0]
    }];
    assert!(
        check_vertex_span(&ClassicVertexInput {
            source,
            bindings: &too_short,
            attributes: &attrs
        })
        .is_err()
    );
    Ok(())
}

#[test]
fn shader_relative_offset_is_not_guessed_or_silently_discarded() -> Result<()> {
    let (_, binding) = slot_plan()?;
    let mut native = buffer(Arc::new(()), 10);
    if let NativeBinding::Buffer { shader_offset, .. } = &mut native {
        *shader_offset = 8;
    }
    assert!(native_resource(&binding, &native).is_err());
    Ok(())
}
