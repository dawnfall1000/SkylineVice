//! PS5197/5198/5199 share the terrain producer and four independent T32 views.
use super::*;
use crate::native_geometry::terrain_item;
use sv_shader::{Comp, Descriptor};

#[derive(Debug)]
pub(in crate::native_geometry::mesh_route) struct Layout {
    material: Material<2>,
    mesh_flat: Option<(u32, u32)>,
    ripples: [(u32, draws::SlotKey); 2],
    item: (u32, u16),
    pages: [(u32, u16); 3],
    indirection: (u32, u32),
    feedback: (u32, u32),
}

fn detach(plan: &mut BindPlan, field: u16, table: Table, stages: vk::ShaderStageFlags) -> Result<(u32, u16)> {
    let class = if table == Table::A {
        Class::Buffer16
    } else {
        Class::Address8
    };
    let mut found = plan.bindings.iter_mut().filter(|b| {
        b.source
            == (Source::Block {
                dword: 4,
                field,
                class,
            })
    });
    let b = found.next().context("missing terrain block")?;
    ensure!(
        found.next().is_none()
            && b.stages == stages
            && b.ty == STORAGE
            && b.kind == DescKind::StorageBuffer
            && b.detail == BindingDetail::Single,
        "terrain block {field}: {b:?}"
    );
    let key = b.slot.take().context("missing terrain slot")?;
    ensure!(
        key.stage == 1 && key.table == table && key.dword == field,
        "terrain field {field}: {key:?}"
    );
    let (_, target) = plan
        .slots
        .iter_mut()
        .find(|(k, _)| *k == key)
        .context("missing terrain target")?;
    ensure!(
        matches!(*target,SlotTarget::Descriptor {set:0,binding,ty:STORAGE,..} if binding == b.binding),
        "unexpected terrain target {target:?}"
    );
    *target = SlotTarget::Unused;
    Ok((b.binding, key.slot))
}

fn uint_contract(feedback: bool) -> (DescKind, BindingDetail, Source, vk::DescriptorType) {
    let dim = ImageDim::D2;
    if feedback {
        (
            DescKind::StorageImage {
                dim,
                arrayed: false,
                comp: Comp::Uint,
            },
            BindingDetail::RuntimeR32UintImageArray { entry_bytes: 32 },
            Source::TerrainFeedback,
            vk::DescriptorType::STORAGE_IMAGE,
        )
    } else {
        (
            DescKind::SampledImage {
                dim,
                arrayed: false,
                ms: false,
                comp: Comp::Uint,
            },
            BindingDetail::RuntimeSampledImageArray {
                entry_bytes: 32,
                dim,
            },
            Source::TerrainIndirection,
            SAMPLED,
        )
    }
}

fn uint_bank(
    plan: &mut BindPlan,
    descriptors: &[Descriptor],
    feedback: bool,
) -> Result<(u32, u32)> {
    let (kind, detail, _, ty) = uint_contract(feedback);
    let mut matches = descriptors
        .iter()
        .filter(|d| d.detail == detail && d.kind == kind);
    let array = matches.next().context("missing terrain uint image")?;
    ensure!(
        matches.next().is_none()
            && array.writable == feedback
            && array.source.key() == "USER[0]{0x10}+0x0[]",
        "invalid uint terrain array {array:?}"
    );
    let count_detail = if feedback {
        BindingDetail::RuntimeStorageImageCount {
            array_binding: array.binding,
        }
    } else {
        BindingDetail::RuntimeSampledImageCount {
            array_binding: array.binding,
        }
    };
    let mut counts = descriptors.iter().filter(|d| d.detail == count_detail);
    let count = counts.next().context("missing uint terrain count")?;
    ensure!(
        counts.next().is_none()
            && count.kind == DescKind::StorageBuffer && !count.writable && count.source == array.source,
        "invalid terrain count {count:?}"
    );
    let mut claim = |d: &Descriptor, expected: vk::DescriptorType| -> Result<u32> {
        let id = mapped(plan, PIXEL, d.binding)?;
        let b = plan
            .bindings
            .iter()
            .find(|b| b.binding == id)
            .context("terrain mapping")?;
        let Source::Owner(what) = &b.source else {
            bail!("terrain owner collision {b:?}")
        };
        ensure!(
            d.set == 0
                && b.stages == PIXEL
                && b.ty == expected
                && b.immutable.is_none()
                && b.kind == d.kind
                && b.detail == d.detail
                && b.slot.is_none(),
            "terrain view mismatch {b:?}"
        );
        let key = (PIXEL, format!("binding {}: {what}", d.binding));
        let at = plan
            .owner_claims
            .iter()
            .position(|k| k == &key)
            .context("terrain claim")?;
        plan.owner_claims.remove(at);
        Ok(id)
    };
    // Claim responsibility now, but keep the owner source through
    // bind_request_views, which still has automatic engine slots to resolve.
    Ok((claim(array, ty)?, claim(count, STORAGE)?))
}

fn activate_uint(plan: &mut BindPlan, id: u32, feedback: bool) -> Result<&binder::PlannedBinding> {
    let (kind, detail, source, ty) = uint_contract(feedback);
    let b = plan.bindings
        .iter_mut()
        .find(|b| b.binding == id)
        .context("terrain typed image")?;
    ensure!(
        matches!(&b.source, Source::Owner(_))
            && b.stages == PIXEL && b.ty == ty && b.kind == kind && b.detail == detail
            && b.slot.is_none() && b.immutable.is_none(),
        "terrain typed image owner mismatch {b:?}"
    );
    b.source = source;
    Ok(b)
}

pub(super) fn page_strides(plan: &BindPlan) -> Result<[u32; 2]> {
    let pixel = plan.stage(PIXEL)?;
    ensure!(pixel.strides.len() == 2, "terrain page stride count");
    let mut strides = [0; 2];
    for (name, at) in &pixel.strides {
        let descriptor = name
            .strip_prefix("buffer_stride_")
            .context("terrain stride name")?
            .parse::<u32>()?;
        let binding = mapped(plan, PIXEL, descriptor)?;
        let b = plan
            .bindings
            .iter()
            .find(|b| b.binding == binding)
            .context("terrain stride binding")?;
        let Source::Block {
            dword: 4,
            field,
            class: Class::Buffer16,
        } = b.source
        else {
            bail!("terrain stride {b:?}")
        };
        let index = at.checked_sub(12).context("overlap terrain USER")? as usize;
        *strides.get_mut(index).context("terrain stride index")? = match (descriptor, field) {
            (6 | 7, 14) | (7, 16) => 128,
            (7 | 8, 8) | (8, 10) => 4,
            _ => bail!("unknown terrain stride field {field}"),
        };
    }
    ensure!(
        strides.contains(&128) && strides.contains(&4),
        "incomplete terrain strides"
    );
    Ok(strides)
}

pub(super) fn claim(
    plan: &mut BindPlan,
    descriptors: &[Descriptor],
    record: u32,
    flat: u32,
    flat_count: u32,
    mesh: Option<&[Descriptor]>,
) -> Result<Layout> {
    // MS5142 and MS5160 use the same material words and page constants
    // as the fragment program. Arrays have stage-local binding numbers.
    let mesh_flat = mesh.map(|descriptors| {
        let (a, c) = typed_bindings(descriptors, ImageDim::D2, false)?;
        claim_bank(plan, MESH, a, c, ImageDim::D2, false)
    }).transpose()?;
    let (a, c) = typed_bindings(descriptors, ImageDim::D2, true)?;
    let (array, count) = claim_bank(plan, PIXEL, a, c, ImageDim::D2, true)?;
    // Only the two linked structured sections supply these trailing words.
    // bind snapshots and validates both data ranges before recording.
    page_strides(plan)?;
    for (name, at) in plan.stage(PIXEL)?.strides.clone() {
        let claim = (
            PIXEL,
            format!(
                "push stride {name} (1 dword at {at}): only its typed buffer owner supplies it"
            ),
        );
        let i = plan
            .owner_claims
            .iter()
            .position(|v| *v == claim)
            .context("missing terrain stride claim")?;
        plan.owner_claims.remove(i);
    }
    // Ordinary MS5137/5138 share the material and texture bank, but
    // only tessellated programs insert the extra 16-byte USER4 entry.
    let tessellated = mesh_flat.is_some() && plan.bindings.iter().any(|b|
        b.source == (Source::Block { dword: 4, field: 20, class: Class::Address8 })
            && b.stages == PIXEL);
    let (item, pages) = if tessellated {
        (detach(plan, 20, Table::F, PIXEL)?, [
            detach(plan, 4, Table::A, MESH | PIXEL)?,
            detach(plan, 16, Table::A, PIXEL)?,
            detach(plan, 10, Table::A, PIXEL)?,
        ])
    } else {
        (detach(plan, 18, Table::F, PIXEL)?, [
            detach(plan, 2, Table::A, PIXEL)?,
            detach(plan, 14, Table::A, PIXEL)?,
            detach(plan, 8, Table::A, PIXEL)?,
        ])
    };
    Ok(Layout {
        mesh_flat,
        material: Material {
            record,
            arrays: [flat, array],
            counts: [flat_count, count],
        },
        // USER2+1C0 and +530 in PS5197/5198/5199. These two
        // engine rings address the same flat bank as the page rows.
        ripples: claim_ripples(plan, descriptors, 0x560)?,
        item,
        pages,
        indirection: uint_bank(plan, descriptors, false)?,
        feedback: uint_bank(plan, descriptors, true)?,
    })
}

pub(super) fn push(
    plan: &BindPlan,
    word: u32,
    values: &[(vk::ShaderStageFlags, u16)],
) -> Result<Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>> {
    let mesh = plan.stage(MESH)?;
    let pixel = plan.stage(PIXEL)?;
    // MS5137/5138 copy USER[11] to s61 at PC 0x14 and use the same
    // record offset as the pixel stage. The meshlet base follows it.
    let shared = mesh.user.len() == 12;
    let (base, expected): (u32, &[(vk::ShaderStageFlags, u16)]) = if shared {
        (12, &[(MESH, 10), (MESH, 11), (PIXEL, 10), (PIXEL, 11)])
    } else {
        (11, values)
    };
    ensure!(
        mesh.meshlet_base == Some(base)
            && mesh.push_dwords == base + 1
            && mesh.user.len() == base as usize
            && mesh.strides.is_empty()
            && mesh.user_at == 0
            && pixel.user_at == 0
            && pixel.user.len() == 12
            && pixel.push_dwords == 14
            && pixel.strides.len() == 2
            && plan.value_dwords == expected,
        "unexpected terrain push"
    );
    let strides = page_strides(plan)?;
    plan.push(|stage, d| match d {
        10 => Some(word),
        11 if stage == PIXEL || (shared && stage == MESH) => Some(0),
        12 | 13 if stage == PIXEL => Some(strides[(d - 12) as usize]),
        _ => None,
    })
}

impl Layout {
    pub(super) fn bind(
        &self,
        image: usize,
        ctx: usize,
        device: &Device,
        mem: &ImageMemory,
        plan: &mut BindPlan,
        payload: &ModelPayload,
        limits: &vk::PhysicalDeviceLimits,
    ) -> Result<Vec<DescriptorWrite>> {
        let item = four_layer::item(mem, ctx, self.item.1);
        let pages = terrain_item::page_blocks(mem, ctx, self.pages.map(|(_, slot)| slot));
        // SAFETY: this is the current title image inside the engine recording callback.
        let views = unsafe { crate::startup_row181_terrain_consumers::model_views(image) };
        if item.is_err() || pages.is_err() || views.is_err() {
            let status = |r: Option<&anyhow::Error>| {
                r.map_or_else(|| "ready".to_owned(), |e| format!("{e:#}"))
            };
            bail!(
                "terrain F161={} pages={} VT={}",
                status(item.as_ref().err()),
                status(pages.as_ref().err()),
                status(views.as_ref().err())
            );
        }
        let [constants, rows, indices] = pages?;
        let [a, b, c, paged, feedback] = views?;
        let feedback = terrain_feedback_view::storage(device, feedback)?;
        let mut textures = depth_lists::TerrainTextures::default();
        let (record, item, pages, mut banks) = four_layer::prepare(
            &payload.bytes,
            item?,
            [constants, rows],
            [a, b, c],
            |dest, id, ty| {
                depth_lists::material_image(mem, image, payload.set, payload.effect, dest, id, ty)
            },
            |id, ty| textures.resolve(mem, image, id, ty, || {
                terrain_item::page_owner(mem, ctx, self.pages[0].1)
            }),
        )?;
        let ripples = bind_ripples(image, mem, limits, &self.ripples, &mut banks[0])?;
        for (i, &id) in self.material.arrays.iter().enumerate() {
            let b = plan
                .bindings
                .iter_mut()
                .find(|b| b.binding == id)
                .context("terrain bank")?;
            b.source = Source::FourLayerImageBank {
                arrayed: i == 1,
                count: u32::try_from(banks[i].len())?,
            };
        }
        let mesh_bank = self.mesh_flat.map(|ids| (ids, banks[0].clone()));
        let mut writes = self.material.writes(image, plan, limits, &record, banks)?;
        let buffer = |binding, bytes: &[u8]| -> Result<DescriptorWrite> {
            Ok(DescriptorWrite {
                set: 0,
                binding,
                ty: STORAGE,
                resource: DescriptorResource::Buffer(proxy_bank::metadata(image, bytes, limits)?),
                sampler: vk::Sampler::null(),
            })
        };
        if let Some(((array, count), elements)) = mesh_bank {
            let n = u32::try_from(elements.len())?;
            plan.bindings.iter_mut().find(|b| b.binding == array)
                .context("missing tessellated mesh flat bank")?.source =
                Source::FourLayerImageBank { count: n, arrayed: false };
            writes.push(buffer(count, &n.to_le_bytes())?);
            writes.push(DescriptorWrite {
                set: 0,
                binding: array,
                ty: SAMPLED,
                resource: DescriptorResource::ImageArray(elements.into()),
                sampler: vk::Sampler::null(),
            });
        }
        writes.extend(ripples);
        writes.push(buffer(self.item.0, &item)?);
        for ((binding, _), bytes) in self
            .pages
            .into_iter()
            .zip(pages.into_iter().chain([indices]))
        {
            writes.push(buffer(binding, &bytes)?);
        }
        for ((id, count), binding, layout_use, is_feedback) in [
            (self.indirection, paged, chokes::ImageUse::Sampled, false),
            (self.feedback, feedback, chokes::ImageUse::Storage, true),
        ] {
            let b = activate_uint(plan, id, is_feedback)?;
            binder::check_native(b, &binding)?;
            writes.push(buffer(count, &1u32.to_le_bytes())?);
            writes.push(DescriptorWrite {
                set: 0,
                binding: id,
                ty: b.ty,
                resource: DescriptorResource::Image {
                    binding,
                    layout_use,
                },
                sampler: vk::Sampler::null(),
            });
        }
        Ok(writes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage() -> sv_shader::Lowered {
        let mut descriptors = Vec::new();
        for (binding, feedback) in [(8, false), (12, true)] {
            let (kind, detail, _, _) = uint_contract(feedback);
            let image = Descriptor {
                set: 0, binding, kind, detail, writable: feedback,
                source: sv_shader::ResourcePath {
                    user_sgpr: 0, chain: vec![(0x10, true)], byte: 0, dynamic: true,
                },
            };
            let count = Descriptor {
                binding: binding + 1,
                kind: DescKind::StorageBuffer,
                writable: false,
                detail: if feedback {
                    BindingDetail::RuntimeStorageImageCount { array_binding: binding }
                } else {
                    BindingDetail::RuntimeSampledImageCount { array_binding: binding }
                },
                ..image.clone()
            };
            descriptors.extend([image, count]);
        }
        sv_shader::Lowered {
            stage: sv_shader::Stage::Pixel,
            key: sv_shader::StageKey { family: 1, ordinal: 5197 },
            spirv: vec![], workgroup: None, wave: sv_shader::WaveModel::Subgroup,
            required_subgroup_size: None, descriptors, push: Default::default(),
            vertex_inputs: vec![], vertex_fetches: vec![], inputs: vec![], outputs: vec![],
            uses_lds_dwords: 0, fingerprint: 0, notes: vec![], single_sample_contract: false,
            requires_fragment_quad_control: false,
        }
    }

    fn fixture(stage: &sv_shader::Lowered) -> Result<BindPlan> {
        let user = PassUserData { global: Some(0), ..Default::default() };
        binder::plan(&user, &[], &[binder::StageProgram {
            flags: PIXEL, lowered: stage, vertex_tables: vec![], user_end: 2,
        }])
    }

    #[test]
    fn both_uint_claims_allow_automatic_views_until_the_explicit_writes() -> Result<()> {
        let ps = stage();
        let mut plan = fixture(&ps)?;
        let images = uint_bank(&mut plan, &ps.descriptors, false)?;
        let stores = uint_bank(&mut plan, &ps.descriptors, true)?;
        assert_eq!((images, stores), ((0, 1), (2, 3)));
        assert!(plan.owner_claims.is_empty());
        assert!(plan.bindings.iter().all(|b| matches!(b.source, Source::Owner(_))));
        let request = PipelineRequest {
            image: 1, ctx: 0, pass: 0, recipe: 0, primitive: 4,
            call: DrawCall::Auto { vertex_count: 3, first_vertex: 0, instances: 1 },
            index_type: None, color_formats: &[], depth_format: vk::Format::UNDEFINED,
            extent: vk::Extent2D::default(), slots: &[],
        };
        let mut plan = binder::bind_request_views(&request, &[], plan)?;
        assert!(activate_uint(&mut plan, stores.0, false).is_err());
        assert_eq!(activate_uint(&mut plan, images.0, false)?.source, Source::TerrainIndirection);
        assert_eq!(activate_uint(&mut plan, stores.0, true)?.source, Source::TerrainFeedback);
        assert!(activate_uint(&mut plan, images.0, false).is_err());
        for count in [images.1, stores.1] {
            assert!(matches!(plan.bindings[count as usize].source, Source::Owner(_)));
        }
        assert!(binder::bind_request_views(&request, &[], plan).is_err());
        Ok(())
    }

    #[test]
    fn typed_claims_still_require_the_exact_owner_access_and_unique_count() -> Result<()> {
        let ps = stage();
        let plan = fixture(&ps)?;
        for (index, feedback) in [(0, false), (2, true)] {
            let claim = |d: &[Descriptor]| uint_bank(&mut plan.clone(), d, feedback);
            let mut wrong = ps.descriptors.clone();
            wrong[index].kind = DescKind::StorageBuffer;
            assert!(claim(&wrong).is_err());
            let mut wrong = ps.descriptors.clone();
            wrong[index].writable = !feedback;
            assert!(claim(&wrong).is_err());
            let mut duplicate = ps.descriptors.clone();
            duplicate.push(duplicate[index + 1].clone());
            assert!(claim(&duplicate).is_err());
            let mut collision = plan.clone();
            collision.bindings[index].source = Source::ModelImageBank;
            assert!(uint_bank(&mut collision, &ps.descriptors, feedback).is_err());
            let mut changed = plan.clone();
            let (id, _) = uint_bank(&mut changed, &ps.descriptors, feedback)?;
            changed.bindings[index].source = Source::ModelImageBank;
            assert!(activate_uint(&mut changed, id, feedback).is_err());
        }
        Ok(())
    }
}
