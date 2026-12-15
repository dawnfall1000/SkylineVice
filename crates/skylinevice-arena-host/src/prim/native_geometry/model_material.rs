//! Job 70 splits structure and layered model T32 references by view type.
//! Grass uses four or eight fragment textures and leaves the mesh stage independent of the record.
//! Job 69 uses one mesh image for SLOD, five words for LOD, and six to eight
//! or twelve words for layered prop materials.
use super::super::{depth_lists, material_bind::{ModelPayload, ProxyImage, ProxyRecord, ModelLayout, batch_mesh_word}};
#[path = "shadow_material.rs"]
pub(in crate::native_geometry) mod shadow_material;
use super::*;
use binder::{Class, Source};
use draws::{DescriptorResource, DescriptorWrite};
use sv_shader::{BindingDetail, DescKind, ImageDim};

const MESH: vk::ShaderStageFlags = vk::ShaderStageFlags::MESH_EXT;
const PIXEL: vk::ShaderStageFlags = vk::ShaderStageFlags::FRAGMENT;
const STORAGE: vk::DescriptorType = vk::DescriptorType::STORAGE_BUFFER;
const SAMPLED: vk::DescriptorType = vk::DescriptorType::SAMPLED_IMAGE;

#[derive(Debug)]
pub(super) struct Material<const N: usize = 2> {
    record: u32,
    arrays: [u32; N],
    counts: [u32; N],
}

// The original IDs belong to the shader. Descriptor writes use the joined
// bindings, which can move as the stages share other pass-table entries.
fn mapped(plan: &BindPlan, flags: vk::ShaderStageFlags, original: u32) -> Result<u32> {
    let mut ids = plan
        .stage(flags)?
        .remap
        .iter()
        .filter(|(id, _)| *id == original);
    let id = ids.next().context("missing model material remap")?.1;
    ensure!(ids.next().is_none(), "ambiguous model material remap");
    Ok(id)
}

pub(in crate::native_geometry) fn claim_bank(
    plan: &mut BindPlan,
    flags: vk::ShaderStageFlags,
    array: u32,
    count: u32,
    dim: ImageDim,
    arrayed: bool,
) -> Result<(u32, u32)> {
    let a = mapped(plan, flags, array)?;
    let c = mapped(plan, flags, count)?;
    for (original, id, detail, ty) in [
        (
            array,
            a,
            BindingDetail::RuntimeSampledImageArray {
                entry_bytes: 32,
                dim,
            },
            SAMPLED,
        ),
        (
            count,
            c,
            BindingDetail::RuntimeSampledImageCount {
                array_binding: array,
            },
            STORAGE,
        ),
    ] {
        let b = plan
            .bindings
            .iter()
            .find(|b| b.binding == id)
            .context("missing texture table binding")?;
        let Source::Owner(what) = &b.source else {
            bail!("model texture table source {b:?}")
        };
        ensure!(
            what.starts_with("USER[0]{0x10}+0x0[]: ")
                && b.ty == ty
                && b.stages == flags
                && b.slot.is_none()
                && b.immutable.is_none()
                && b.detail == detail
                && if ty == STORAGE {
                    b.kind == DescKind::StorageBuffer
                } else {
                    b.kind
                        == (DescKind::SampledImage {
                            dim,
                            arrayed,
                            ms: false,
                            comp: sv_shader::Comp::Float,
                        })
                },
            "unexpected model material descriptor {b:?}"
        );
        let claim = (flags, format!("binding {original}: {what}"));
        let i = plan
            .owner_claims
            .iter()
            .position(|v| *v == claim)
            .context("missing texture table claim")?;
        plan.owner_claims.remove(i);
    }
    Ok((a, c))
}

#[derive(Debug)]
pub(super) enum ProxyBank {
    Single { array: u32, count: u32 },
    Paired(Material),
    Batch(Material<3>),
}

// 2274/2275 and 2277/2278 assign different binding numbers to the same
// material read. The count points at the original array before stage remapping.
fn proxy_bindings(descriptors: &[sv_shader::Descriptor], view: ImageDim) -> Result<(u32, u32)> {
    typed_bindings(descriptors, view, false)
}

fn typed_bindings(descriptors: &[sv_shader::Descriptor], view: ImageDim, layered: bool) -> Result<(u32, u32)> {
    let mut arrays = descriptors.iter().filter(|d| matches!(d.detail,
        BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim } if dim == view
    ) && matches!(d.kind, DescKind::SampledImage { dim, arrayed, ms: false, comp: sv_shader::Comp::Float }
        if dim == view && arrayed == layered));
    let array = arrays.next().with_context(|| format!("missing proxy material {view:?} arrayed={layered}"))?;
    ensure!(arrays.next().is_none(), "ambiguous proxy material {view:?} bank");
    let mut counts = descriptors.iter().filter(|d| d.detail ==
        (BindingDetail::RuntimeSampledImageCount { array_binding: array.binding }));
    let count = counts.next().context("missing proxy material bank count")?;
    ensure!(counts.next().is_none(), "ambiguous proxy material bank count");
    ensure!(
        array.set == 0 && count.set == 0 && array.binding != count.binding
            && !array.writable && !count.writable
            && array.source == count.source && array.source.key() == "USER[0]{0x10}+0x0[]",
        "invalid proxy material bank {array:?} count {count:?}"
    );
    Ok((array.binding, count.binding))
}

pub(super) fn claim_proxy(plan: &mut BindPlan, pass: &mesh_draw::MeshPass, paired: bool) -> Result<ProxyBank> {
    let lowered = &pass.mesh().lowered;
    ensure!(lowered.stage == sv_shader::Stage::Mesh && lowered.key.family == 0,
        "unexpected proxy material stage {}", lowered.key);
    let (array, count) = proxy_bindings(&lowered.descriptors, ImageDim::D1)?;
    let (array, count) = claim_bank(plan, MESH, array, count, ImageDim::D1, false)?;
    if !paired {
        return Ok(ProxyBank::Single { array, count });
    }
    let pixel = &pass.stages.iter().find(|s| s.flags == PIXEL).context("missing proxy fragment")?.lowered;
    let record = proxy_bank::split_lod_record(plan, lowered, pixel)?;
    let (a, c) = proxy_bindings(&pixel.descriptors, ImageDim::D2)?;
    let (images, size) = claim_bank(plan, PIXEL, a, c, ImageDim::D2, false)?;
    if pixel.descriptors.iter().any(|d| matches!(d.detail, BindingDetail::RuntimeSampledImageArray { .. })
        && matches!(d.kind, DescKind::SampledImage { arrayed: true, .. })) {
        let (a, c) = typed_bindings(&pixel.descriptors, ImageDim::D2, true)?;
        let (layers, n) = claim_bank(plan, PIXEL, a, c, ImageDim::D2, true)?;
        return Ok(ProxyBank::Batch(Material {
            record, arrays: [array, images, layers], counts: [count, size, n],
        }));
    }
    Ok(ProxyBank::Paired(Material { record, arrays: [array, images], counts: [count, size] }))
}

impl ProxyBank {
    pub(super) fn bind(
        &self,
        image: usize,
        rec: &chokes::Recording<'_>,
        enabled: EnabledShaderFeatures,
        mem: &ImageMemory,
        plan: &mut BindPlan,
        payload: ProxyImage,
    ) -> Result<Vec<DescriptorWrite>> {
        ensure!(enabled.sampled_image_array_non_uniform_indexing(), "missing sampled array indexing");
        let limits = proxy_bank::queue_limits(rec, enabled)?;
        let (array_id, count_id) = match (self, payload.record) {
            (Self::Batch(layout), ProxyRecord::Batch { words, count, layered }) => {
                let ids = words.get(..count).context("oversized proxy material")?;
                let (record, banks) = remap_batch(ids, layered, |dest, id, ty| {
                    depth_lists::material_image(mem, image, payload.set, payload.effect, dest, id, ty)
                })?;
                return layout.writes(image, plan, &limits, &record, banks);
            }
            (Self::Paired(layout), ProxyRecord::Lod(words)) => {
                let bytes = words.map(u32::to_le_bytes);
                let (record, banks) = remap(bytes.as_flattened(), 2, |dest, id, ty| {
                    depth_lists::material_image(mem, image, payload.set, payload.effect, dest, id, ty)
                })?;
                return layout.writes(image, plan, &limits, &record, banks);
            }
            (Self::Single { array, count }, ProxyRecord::Slod) => (*array, *count),
            _ => bail!("mismatched proxy material and shader pair"),
        };
        let view = depth_lists::material_image(
            mem, image, payload.set, payload.effect, 1, payload.id, vk::ImageViewType::TYPE_1D,
        ).with_context(|| format!("proxy material dword 1 T32 {:#x}", payload.id))?;
        let count = proxy_bank::metadata(image, &1u32.to_le_bytes(), &limits)?;
        let array = plan.bindings.iter_mut().find(|b| b.binding == array_id)
            .context("missing proxy material array")?;
        array.source = Source::ModelImageBank;
        Ok(vec![
            DescriptorWrite {
                set: 0,
                binding: count_id,
                ty: STORAGE,
                resource: DescriptorResource::Buffer(count),
                sampler: vk::Sampler::null(),
            },
            DescriptorWrite {
                set: 0,
                binding: array_id,
                ty: SAMPLED,
                resource: DescriptorResource::ImageArray(vec![view].into()),
                sampler: vk::Sampler::null(),
            },
        ])
    }
}

#[derive(Debug)]
pub(super) enum ModelMaterial {
    Structure(Material),
    FourLayer(terrain::Layout),
    Grass { layout: Material<1>, fields: [(u32, draws::SlotKey); 2], words: usize },
    Layered { layout: Material<3>, words: usize, layered: usize },
    Interior { layout: Material<4>, kind: ModelLayout },
}

fn record_offset(kind: ModelLayout, mesh: u32, pixel: u32) -> Result<u32> {
    if let Some(offset) = super::super::material_bind::material_pair_offset(kind, mesh, pixel) {
        return Ok(offset);
    }
    match (kind, mesh, pixel) {
        (ModelLayout::Structure, 6257, 5996) | (ModelLayout::Grass { words: 4 }, 6304, 6063)
        | (ModelLayout::Grass { words: 8 }, 6295, 6057) => Ok(0x540),
        (ModelLayout::Structure, 6258 | 6259, 5997) | (ModelLayout::Grass { words: 4 }, 6305 | 6306, 6064)
        | (ModelLayout::Grass { words: 8 }, 6296 | 6297, 6058) => Ok(0x560),
        (ModelLayout::Layered { words: 6, layered: 3 }, 2670 | 2674, 2965 | 3119 | 4606 | 4745 | 5083)
        | (ModelLayout::Layered { words: 6, layered: 3 }, 2671 | 2675, 2966 | 3120 | 4607 | 4746 | 5084)
        | (ModelLayout::Layered { words: 6, layered: 3 }, 2670, 2996)
        | (ModelLayout::Layered { words: 6, layered: 3 }, 2671, 2997)
        | (ModelLayout::Layered { words: 6, layered: 3 }, 2840, 3129 | 3862 | 3874)
        | (ModelLayout::Layered { words: 6, layered: 3 }, 2841, 3130 | 3863 | 3875)
        | (ModelLayout::Layered { words: 7, layered: 3 }, 2670 | 2674, 5024)
        | (ModelLayout::Layered { words: 7, layered: 3 }, 2671 | 2675, 5025)
        | (ModelLayout::Layered { words: 7, layered: 3 }, 4199, 4329)
        | (ModelLayout::Layered { words: 7, layered: 3 }, 4200, 4330)
        | (ModelLayout::Layered { words: 7, layered: 4 }, 3801, 4044)
        | (ModelLayout::Layered { words: 7, layered: 4 }, 3802, 4045)
        | (ModelLayout::Layered { words: 8, layered: 4 }, 3378, 3656)
        | (ModelLayout::Layered { words: 8, layered: 4 }, 3379, 3657) => Ok(0x560),
        _ => bail!("unsupported {kind:?} material pair {mesh}/{pixel}"),
    }
}

fn record_binding(descriptors: &[sv_shader::Descriptor], offset: u32) -> Result<u32> {
    let path = sv_shader::ResourcePath::user(2, offset);
    let mut reads = descriptors.iter().filter(|d| d.source == path);
    let d = reads.next().with_context(|| format!("missing model material record {}", path.key()))?;
    ensure!(reads.next().is_none() && d.set == 0 && !d.writable
        && d.kind == DescKind::StorageBuffer && d.detail == BindingDetail::Single,
        "invalid model material record {d:?}");
    Ok(d.binding)
}

fn claim_record(
    plan: &mut BindPlan,
    record: u32,
    field: u16,
    stages: vk::ShaderStageFlags,
) -> Result<draws::SlotKey> {
    let b = plan
        .bindings
        .iter_mut()
        .find(|b| b.binding == record)
        .context("model material record")?;
    ensure!(
        b.source
            == (Source::Block {
                dword: 2,
                field,
                class: Class::Buffer16
            })
            && b.stages == stages
            && b.immutable.is_none()
            && b.ty == STORAGE
            && b.kind == DescKind::StorageBuffer
            && b.detail == BindingDetail::Single,
        "expected USER[2] field {field:#x}, got {b:?}"
    );
    let key = b.slot.context("material storage slot")?;
    ensure!(
        key.table == Table::A && key.stage == 0 && key.dword == field,
        "material slot {key:?}"
    );
    let (_, target) = plan
        .slots
        .iter_mut()
        .find(|(k, _)| *k == key)
        .context("material slot target")?;
    ensure!(
        matches!(*target,SlotTarget::Descriptor {set:0,binding,ty:STORAGE,..} if binding == record),
        "unexpected material target {target:?}"
    );
    b.slot = None;
    *target = SlotTarget::Unused;
    Ok(key)
}

// PS6063/6064 read the current count at PC C4 and the rows at PC 150.
// PS5197 uses the same fields at USER[2]+1C0h and +530h.
fn claim_ripples(
    plan: &mut BindPlan,
    descriptors: &[sv_shader::Descriptor],
    offset: u32,
) -> Result<[(u32, draws::SlotKey); 2]> {
    ensure!(matches!(offset, 0x540 | 0x560), "unsupported ripple material offset {offset:#x}");
    let mut field = |at| -> Result<_> {
        let id = mapped(plan, PIXEL, record_binding(descriptors, at)?)?;
        Ok((id, claim_record(plan, id, u16::try_from(at / 8)?, PIXEL)?))
    };
    // mesh_ripple::acquire validates both slots against the live semantic IDs.
    Ok([field(offset - 0x3A0)?, field(offset - 0x30)?])
}

pub(super) fn claim(plan: &mut BindPlan, pass: &mesh_draw::MeshPass, kind: ModelLayout) -> Result<ModelMaterial> {
    let [vertex, fragment] = pass.stages.as_slice() else { bail!("missing model material stages") };
    let mesh = &vertex.lowered;
    let pixel = &fragment.lowered;
    ensure!(vertex.flags == MESH && mesh.stage == sv_shader::Stage::Mesh && mesh.key.family == 0
        && fragment.flags == PIXEL && pixel.stage == sv_shader::Stage::Pixel && pixel.key.family == 1,
        "unexpected model material stages {} and {}", mesh.key, pixel.key);
    let offset = record_offset(kind, mesh.key.ordinal, pixel.key.ordinal)?;
    let field = u16::try_from(offset / 8)?;
    let record = mapped(plan, PIXEL, record_binding(&pixel.descriptors, offset)?)?;
    let shared = kind == ModelLayout::FourLayer
        && crate::native_geometry::terrain_pair::shared_record(mesh.key.ordinal, pixel.key.ordinal);
    let stages = match kind {
        ModelLayout::FourLayer if shared => {
            ensure!(mapped(plan, MESH, record_binding(&mesh.descriptors, offset)?)? == record,
                "tessellated material readers disagree");
            MESH | PIXEL
        }
        ModelLayout::Structure | ModelLayout::Layered { .. } | ModelLayout::Interior | ModelLayout::SingleInterior => {
            ensure!(mapped(plan, MESH, record_binding(&mesh.descriptors, offset)?)? == record,
                "material readers disagree");
            MESH | PIXEL
        }
        ModelLayout::Grass { .. } | ModelLayout::FourLayer => {
            let path = sv_shader::ResourcePath::user(2, offset);
            ensure!(!mesh.descriptors.iter().any(|d| d.source == path
                || matches!(d.detail, BindingDetail::RuntimeSampledImageArray { .. })),
                "mesh unexpectedly reads the fragment material");
            PIXEL
        }
    };
    claim_record(plan, record, field, stages)?;
    let (array, count) = typed_bindings(&pixel.descriptors, ImageDim::D2, false)?;
    let (b, bc) = claim_bank(plan, PIXEL, array, count, ImageDim::D2, false)?;
    let layout = match kind {
        ModelLayout::Structure | ModelLayout::Layered { .. } | ModelLayout::Interior | ModelLayout::SingleInterior => {
            let (array, count) = typed_bindings(&mesh.descriptors, ImageDim::D1, false)?;
            let (a, ac) = claim_bank(plan, MESH, array, count, ImageDim::D1, false)?;
            if kind == ModelLayout::Structure {
                ModelMaterial::Structure(Material { record, arrays: [a, b], counts: [ac, bc] })
            } else {
                let (array, count) = typed_bindings(&pixel.descriptors, ImageDim::D2, true)?;
                let (layers, size) = claim_bank(plan, PIXEL, array, count, ImageDim::D2, true)?;
                if let ModelLayout::Layered { words, layered } = kind {
                    ModelMaterial::Layered {
                        layout: Material { record, arrays: [a, b, layers], counts: [ac, bc, size] },
                        words, layered,
                    }
                } else {
                    let (array, count) = typed_bindings(&pixel.descriptors, ImageDim::Cube, false)?;
                    let (cubes, cube_count) = claim_bank(plan, PIXEL, array, count, ImageDim::Cube, false)?;
                    ModelMaterial::Interior {
                        layout: Material { record, arrays: [a, b, layers, cubes], counts: [ac, bc, size, cube_count] },
                        kind,
                    }
                }
            }
        }
        ModelLayout::FourLayer => ModelMaterial::FourLayer(
            terrain::claim(plan, &pixel.descriptors, record, b, bc, shared.then_some(mesh.descriptors.as_slice()))?),
        ModelLayout::Grass { words } => {
            let fields = claim_ripples(plan, &pixel.descriptors, offset)?;
            ModelMaterial::Grass {
                layout: Material { record, arrays: [b], counts: [bc] },
                fields, words,
            }
        }
    };
    // Direct models still have typed stride claims here. Their push owner
    // resolves them from the linked views and checks for remaining claims.
    Ok(layout)
}

pub(super) fn terrain_strides(plan: &BindPlan) -> Result<[u32; 2]> {
    terrain::page_strides(plan)
}

pub(super) fn push(
    plan: &BindPlan,
    word: u32,
    kind: ModelLayout,
) -> Result<Vec<(vk::ShaderStageFlags, u32, Vec<u8>)>> {
    ensure!(
        plan.owner_claims.is_empty(),
        "unserved model material claims {:?}",
        plan.owner_claims
    );
    let mesh = plan.stage(MESH)?;
    let pixel = plan.stage(PIXEL)?;
    let (base, values): (u32, &[(vk::ShaderStageFlags, u16)]) = match kind {
        ModelLayout::Structure | ModelLayout::Layered { .. } | ModelLayout::Interior | ModelLayout::SingleInterior =>
            (12, &[(MESH, 10), (MESH, 11), (PIXEL, 10), (PIXEL, 11)]),
        ModelLayout::Grass { .. } | ModelLayout::FourLayer => (11, &[(MESH, 10), (PIXEL, 10), (PIXEL, 11)]),
    };
    if kind == ModelLayout::FourLayer {
        return terrain::push(plan, word, values);
    }
    ensure!(
        mesh.meshlet_base == Some(base) && mesh.push_dwords == base + 1
            && mesh.user.len() == base as usize
            && pixel.push_dwords == 12 && pixel.user.len() == 12
            && [mesh, pixel].iter().all(|s| s.strides.is_empty() && s.user_at == 0)
            && plan.value_dwords == values,
        "unsupported material push {:?}",
        plan.value_dwords
    );
    // Both stages receive the selector. Only readers get a private record
    // offset. Grass mesh dword 11 remains the meshlet base.
    plan.push(|_, d| match d {
        10 => Some(word),
        11 => Some(0),
        _ => None,
    })
}


/// The ten four-layer setup stages read one T32 ID at s12 + 12.
/// CS2312 PC 064C..0720 selects USER2+560, sampler 64, then a 2D fetch.
/// A private copy lets s12 and word three both be rebased to zero.
pub(crate) struct CaptureMaterial {
    scalar_base: u8,
    layout: Material<1>,
    samplers: Vec<(u32, u32, bool)>,
}

pub(crate) fn claim_capture(
    user: &PassUserData, plan: &mut BindPlan, program: &binder::StageProgram<'_>, ordinal: u32,
) -> Result<CaptureMaterial> {
    let flags = vk::ShaderStageFlags::COMPUTE;
    let offset = match ordinal {
        2312 | 2320 | 2322 | 2330 => 0x560,
        2313 | 2321 | 2323 | 2331 => 0x540,
        2319 | 2329 => 0x3a0,
        _ => bail!("unknown capture record CS{ordinal}"),
    };
    ensure!(program.flags == flags && program.lowered.key.ordinal == ordinal
        && program.user_end == 13 && user.inline_element(8).is_some(),
        "capture CS{ordinal} USER layout {user:?}");
    let descriptors = &program.lowered.descriptors;
    let record = mapped(plan, flags, record_binding(descriptors, offset)?)?;
    claim_record(plan, record, (offset / 8) as u16, flags)?;
    let (a, c) = typed_bindings(descriptors, ImageDim::D2, false)?;
    let (array, count) = claim_bank(plan, flags, a, c, ImageDim::D2, false)?;
    plan.bindings.iter_mut().find(|b| b.binding == array)
        .context("missing capture image bank")?.source = Source::CaptureImageBank;
    let samplers = mesh_samplers::claim(user, plan, std::slice::from_ref(program))?;
    ensure!(matches!(samplers.as_slice(), [(_, 64, false)]), "capture sampler {samplers:?}");
    ensure!(plan.bindings.iter().filter(|b| matches!(b.source, Source::InlineBuffer { .. }))
        .map(|b| (&b.source,b.ty)).eq([(&Source::InlineBuffer { dword: 8 }, STORAGE)]),
        "capture needs one read-only USER8 vertex span");
    let (scalar_base, width) = user.value_range.context("capture scalar range")?;
    ensure!((scalar_base, width) == (10, 3), "capture scalar range {scalar_base}+{width}");
    Ok(CaptureMaterial { scalar_base, layout: Material { record, arrays: [array], counts: [count] }, samplers })
}

impl CaptureMaterial {
    // 001537C5 adds the compute program's +F6 base to the bind-list index.
    pub(crate) fn material_user(&self, index: u8) -> Result<u8> {
        ensure!(index < 3, "capture scalar index {index} outside linked range");
        Ok(self.scalar_base + index)
    }

    pub(crate) fn sampler_writes(&self, image: usize, device: &Device) -> Result<Vec<DescriptorWrite>> {
        mesh_samplers::writes(image, device, &self.samplers)
    }

    pub(crate) fn writes(
        &self, image: usize, mem: &ImageMemory, set: usize, effect: usize,
        mut bytes: Vec<u8>, plan: &mut BindPlan, limits: &vk::PhysicalDeviceLimits,
    ) -> Result<Vec<DescriptorWrite>> {
        let word = bytes.get_mut(12..16).context("short tessellation record")?;
        let id = u32::from_le_bytes((&*word).try_into()?);
        let texture = depth_lists::material_image(mem, image, set, effect, 3, id, vk::ImageViewType::TYPE_2D)
            .with_context(|| format!("tessellation T32 {id:#x}"))?;
        word.fill(0);
        let mut writes = self.layout.writes(image, plan, limits, &bytes, [vec![texture]])?;
        // A one-element descriptor array is a single Vulkan image write.
        // Keep it visible to prepare_compute_images for aliasing and barriers.
        let write = writes.iter_mut().find(|w| w.binding == self.layout.arrays[0])
            .context("missing capture image descriptor")?;
        let DescriptorResource::ImageArray(elements) = &write.resource else {
            bail!("expected a sampled compute bank");
        };
        ensure!(elements.len() == 1, "unexpected capture array length");
        write.resource = DescriptorResource::Image {
            binding: elements[0].clone(), layout_use: chokes::ImageUse::ComputeSampled,
        };
        Ok(writes)
    }
}

// Keep all three index spaces independent, including repeated T32 IDs.
// The two-layer mesh consumes word 1. Dirt variants move the array to word 4.
fn remap_batch<T>(
    words: &[u32],
    layered: usize,
    mut resolve: impl FnMut(usize, u32, vk::ImageViewType) -> Result<T>,
) -> Result<(Vec<u8>, [Vec<T>; 3])> {
    let mesh = batch_mesh_word(words.len(), layered)
        .with_context(|| format!("unsupported proxy material size {} or layered word {layered}", words.len()))?;
    let mut record = vec![0; 4 * words.len()];
    let mut banks = [Vec::with_capacity(1), Vec::with_capacity(words.len() - 2), Vec::with_capacity(1)];
    for (i, &id) in words.iter().enumerate() {
        let (bank, ty) = match i {
            _ if i == mesh => (0, vk::ImageViewType::TYPE_1D),
            _ if i == layered => (2, vk::ImageViewType::TYPE_2D_ARRAY),
            _ => (1, vk::ImageViewType::TYPE_2D),
        };
        let view = resolve(i, id, ty).with_context(|| format!("batch dword {i} T32 {id:#x} {ty:?}"))?;
        record[4*i..4*i+4].copy_from_slice(&(banks[bank].len() as u32).to_le_bytes());
        banks[bank].push(view);
    }
    Ok((record, banks))
}

// The 0009B250 model snapshot includes data after the T32 prefix. Mesh
// reads word 1 for the two-layer program and word 2 otherwise. Dirt pixel
// shaders read their array at word 4, others at 3.
fn remap_layered<T>(
    raw: &[u8],
    words: usize,
    layered: usize,
    resolve: impl FnMut(usize, u32, vk::ImageViewType) -> Result<T>,
) -> Result<(Vec<u8>, [Vec<T>; 3])> {
    ensure!(batch_mesh_word(words, layered).is_some(),
        "unsupported layered model word count {words} or array word {layered}");
    let prefix = raw.get(..4 * words).context("short layered model material")?;
    // PS3054/3055 read the final fabric texture at +0x30.
    let mut storage = [0u32; 13];
    let ids = storage.get_mut(..words).context("oversized layered model material")?;
    for (id, bytes) in ids.iter_mut().zip(prefix.chunks_exact(4)) {
        *id = u32::from_le_bytes(bytes.try_into()?);
    }
    let (mut record, banks) = remap_batch(ids, layered, resolve)?;
    record.extend_from_slice(&raw[prefix.len()..]);
    Ok((record, banks))
}

// Mesh 2982 A3C reads word 1. PS3339 1070 samples word 3 as a layered
// texture. The 2770 and 2A48 cube reads use words 4 and 11 respectively.
// Single-layer PS4814/4815 use +C, +18, +24 at 6FC, 1C3C, 1D7C
// (PS4989/4990 D4C, 2198, 22D8). Word 5 is not a referenced image.
// Both cube indices are relative to the same bank, separate from the array.
const GRADIENT_WORD: usize = 7;

pub(super) struct GradientView {
    binding: NativeBinding,
    pub(super) cube: bool,
}

/// Resolve once before program selection. Hold this same generation
/// through remapping and descriptor writes, including the ordinary D2 case.
pub(super) fn gradient_view(
    image: usize, mem: &ImageMemory, payload: &ModelPayload,
) -> Result<Option<GradientView>> {
    if payload.kind != ModelLayout::Interior { return Ok(None); }
    let start = 4 * GRADIENT_WORD;
    let id = u32::from_le_bytes(payload.bytes.get(start..start+4).context("short interior T32")?.try_into()?);
    let (binding, cube) = depth_lists::material_gradient_image(
        mem, image, payload.set, payload.effect, GRADIENT_WORD, id,
    ).context("interior gradient material view")?;
    Ok(Some(GradientView { binding, cube }))
}

fn remap_interior<T>(
    raw: &[u8], kind: ModelLayout,
    resolve: impl FnMut(usize, u32, vk::ImageViewType) -> Result<T>,
) -> Result<(Vec<u8>, [Vec<T>; 4])> {
    remap_interior_views(raw, kind, false, resolve)
}

fn remap_interior_views<T>(
    raw: &[u8],
    kind: ModelLayout,
    base_cube: bool,
    mut resolve: impl FnMut(usize, u32, vk::ImageViewType) -> Result<T>,
) -> Result<(Vec<u8>, [Vec<T>; 4])> {
    ensure!(!base_cube || kind == ModelLayout::Interior, "no base cube gradient in this material");
    let (words, mesh, cubes, flat) = match kind {
        ModelLayout::SingleInterior => (11, 2, [6, 9], 6),
        ModelLayout::Interior => (16, 1, [4, 11], 12),
        _ => bail!("unexpected interior model layout {kind:?}"),
    };
    let prefix = raw.get(..words * 4).context("short interior model material")?;
    let mut record = raw.to_vec();
    let extra = usize::from(base_cube);
    let mut banks = [1, flat - extra, 1, 2 + extra].map(Vec::with_capacity);
    for (i, bytes) in prefix.chunks_exact(4).enumerate() {
        let (bank, ty) = match i {
            5 if kind == ModelLayout::SingleInterior => continue,
            _ if i == mesh => (0, vk::ImageViewType::TYPE_1D),
            3 => (2, vk::ImageViewType::TYPE_2D_ARRAY),
            _ if cubes.contains(&i) || (base_cube && i == GRADIENT_WORD) => (3, vk::ImageViewType::CUBE),
            _ => (1, vk::ImageViewType::TYPE_2D),
        };
        let id = u32::from_le_bytes(bytes.try_into()?);
        let view = resolve(i, id, ty).with_context(|| format!("interior dword {i} T32 {id:#x} {ty:?}"))?;
        record[4*i..4*i+4].copy_from_slice(&(banks[bank].len() as u32).to_le_bytes());
        banks[bank].push(view);
    }
    Ok((record, banks))
}

fn remap<T>(
    raw: &[u8],
    mesh_word: usize,
    mut resolve: impl FnMut(usize, u32, vk::ImageViewType) -> Result<T>,
) -> Result<(Vec<u8>, [Vec<T>; 2])> {
    ensure!(
        raw.len() >= 20 && raw.len() % 4 == 0,
        "short material payload {}",
        raw.len()
    );
    let mut record = raw.to_vec();
    let mut banks = [Vec::with_capacity(1), Vec::with_capacity(4)];
    // VS6257 PC418, PS5996 PC1CC/620/7DC. Duplicates may use distinct
    // slots. Never edit the original prebuilt bytes or the global heap.
    for (i, word) in record[..20].chunks_exact_mut(4).enumerate() {
        let id = u32::from_le_bytes((&*word).try_into()?);
        let (bank, ty) = if i == mesh_word {
            (0, vk::ImageViewType::TYPE_1D)
        } else {
            (1, vk::ImageViewType::TYPE_2D)
        };
        let view =
            resolve(i, id, ty).with_context(|| format!("material dword {i} T32 {id:#x} {ty:?}"))?;
        word.copy_from_slice(&(banks[bank].len() as u32).to_le_bytes());
        banks[bank].push(view);
    }
    Ok((record, banks))
}

// PS6064 reads dword pairs at +8 and +0. PS6057/6058 also read +10h
// through +1Ch (last reads at F5C/10C8). Keep distinct destination leases
// even if the T32 IDs in the source are identical.
fn remap_grass<T>(
    raw: &[u8],
    words: usize,
    mut resolve: impl FnMut(usize, u32, vk::ImageViewType) -> Result<T>,
) -> Result<(Vec<u8>, [Vec<T>; 1])> {
    ensure!(matches!(words, 4 | 8), "unsupported grass material width {words}");
    ensure!(raw.len() >= words * 4 && raw.len() % 4 == 0, "short grass material payload {}", raw.len());
    let mut record = raw.to_vec();
    let mut views = Vec::with_capacity(words);
    for (i, word) in record[..words * 4].chunks_exact_mut(4).enumerate() {
        let id = u32::from_le_bytes((&*word).try_into()?);
        views.push(resolve(i, id, vk::ImageViewType::TYPE_2D)
            .with_context(|| format!("grass material dword {i} T32 {id:#x}"))?);
        word.copy_from_slice(&(i as u32).to_le_bytes());
    }
    Ok((record, [views]))
}

// PS6064 PC19C and PS5197 PC5D1C index the material's D2 bank. Change only
// the last word of each active private row. A zero count leaves the one
// engine row backing the descriptor untouched, including its inactive ID.
fn append_ripples<T>(
    bank: &mut Vec<T>,
    capacity: u32,
    records: &mut [u8],
    textures: &[usize],
    mut resolve: impl FnMut(usize, u32) -> Result<T>,
) -> Result<()> {
    ensure!(!bank.is_empty() && records.len() % 0x90 == 0
        && records.len() / 0x90 == textures.len().max(1), "invalid material ripple spans");
    let count = bank.len().checked_add(textures.len()).context("material image count overflow")?;
    ensure!(count <= capacity as usize, "material image count {count} exceeds descriptor capacity {capacity}");
    bank.try_reserve_exact(textures.len())?;
    for (row, &owner) in records.chunks_exact_mut(0x90).zip(textures) {
        let id = u32::from_le_bytes(row[0x8c..].try_into()?);
        let index = u32::try_from(bank.len())?;
        bank.push(resolve(owner, id)
            .with_context(|| format!("ripple index {index} owner={owner:#x} T32={id:#x}"))?);
        row[0x8c..].copy_from_slice(&index.to_le_bytes());
    }
    Ok(())
}

pub(in crate::native_geometry) fn bind_ripples(
    image: usize,
    mem: &dyn TitleMemory,
    limits: &vk::PhysicalDeviceLimits,
    fields: &[(u32, draws::SlotKey); 2],
    bank: &mut Vec<NativeBinding>,
) -> Result<Vec<DescriptorWrite>> {
    let tls = super::super::title_mem::guest_tls().context("missing ripple TLS")?;
    let slots = fields.map(|(_, key)| key.slot);
    let mut snapshot = super::mesh_ripple::acquire(mem, tls, slots)?;
    let capacity = limits.max_per_stage_descriptor_sampled_images.min(limits.max_descriptor_set_sampled_images);
    append_ripples(bank, capacity, &mut snapshot.records, &snapshot.textures,
        |texture, id| ripple_view(mem, image, texture, id))?;
    let mut writes = Vec::with_capacity(2);
    for (&(binding, _), bytes) in fields.iter().zip([&snapshot.constants, &snapshot.records]) {
        writes.push(DescriptorWrite {
            set: 0,
            binding,
            ty: STORAGE,
            resource: DescriptorResource::Buffer(proxy_bank::metadata(image, bytes, limits)?),
            sampler: vk::Sampler::null(),
        });
    }
    sv_core::startup_guard_log::observe_once("material ripple bindings", snapshot.textures.len() as u64,
        || format!("slots={slots:?} constants={} records={} textures={:x?}",
            snapshot.constants.len(), snapshot.records.len(), snapshot.textures));
    Ok(writes)
}

fn ripple_view(mem: &dyn TitleMemory, image: usize, texture: usize, id: u32) -> Result<NativeBinding> {
    use sv_prim::startup_default_cells::{HEAP_BASE, stock_heap_index};
    use sv_core::startup_title_memory::read_title_memory;
    let pointer = |base: usize, offset| -> Result<usize> {
        ensure!(base != 0, "missing ripple texture or record");
        let at = base.checked_add(offset).context("ripple pointer overflow")?;
        let mut bytes = [0; 8];
        read_title_memory(at as *const u8, &mut bytes)?;
        Ok(usize::from_le_bytes(bytes))
    };
    let record = pointer(texture, 0x28)?;
    let token = pointer(record, 0x18)?;
    let actual = stock_heap_index(token, mem.global_ptr(HEAP_BASE as u32)?);
    ensure!(token != 0 && actual == id, "ripple record {record:#x} token {token:#x} index {actual:#x}");
    depth_lists::fixed_sampled_as(mem, image, texture, record, vk::ImageViewType::TYPE_2D)
}

// 00938B10 selects each shell independently.
pub(super) fn ripple_lane(flags: u32, stamp: u64, serial: u32) -> usize {
    let count = if flags & 2 == 0 { 2 } else { 3 };
    let index = if flags & 1 == 0 {
        serial
    } else {
        let late = (stamp >> 32) as u32 > serial;
        (stamp as u32).wrapping_add(if late { count - 1 } else { 0 })
    };
    (index % count) as usize
}

fn ripple_diagnostic(mem: &ImageMemory) -> String {
    use super::super::title_mem::{TitleMemory, guest_tls, tls};
    use sv_core::startup_title_memory::read_title_memory;
    let read = |ptr: usize, offset: usize| -> Result<u64> {
        let at = ptr.checked_add(offset).context("ring field overflow")?;
        let mut bytes = [0; 8];
        read_title_memory(at as *const u8, &mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    };
    let probe = |root: u32, semantic: u32| -> Result<String> {
        let id = mem.u16_at(mem.global(semantic))?;
        let shell = mem.global_ptr(root)?;
        if shell == 0 { return Ok(format!("id={id:#x} absent")); }
        let thread = guest_tls().and_then(|base| base.checked_sub(tls::THREAD_FLAGS))
            .context("missing worker flags")?;
        let mut flags = [0u8];
        read_title_memory(thread as *const u8, &mut flags)?;
        let cell = if flags[0] & 6 == 0 { mem.global(0x0E7C_53BC) }
            else { mem.global_ptr(0x0E7C_53C8)? };
        let mut bytes = [0; 4];
        read_title_memory(cell as *const u8, &mut bytes)?;
        let serial = u32::from_le_bytes(bytes);
        let mode = read(shell, 0x18)? as u32;
        let stamp = if mode & 1 != 0 { read(shell, 0x20)? } else { 0 };
        let lane = ripple_lane(mode, stamp, serial);
        let child = read(shell, lane * 8)? as usize;
        let record = if child == 0 { 0 } else { read(child, 0x28)? };
        Ok(format!("id={id:#x} shell={shell:#x} mode={mode:#x} serial={serial} lane={lane} child={child:#x} record={record:#x}"))
    };
    format!("ripple constants={:?} records={:?} count={:?}",
        probe(0x0D06_8620, 0x0D06_8658), probe(0x0D06_8628, 0x0D06_865A),
        mem.u32_at(mem.global(0x0D03_D98C)))
}

/// Only on an unsuccessful recording. Report all independent texture
/// owners even if an earlier fixed slot prevented binding the material.
pub(super) fn diagnostic(image: usize, payload: &ModelPayload) -> String {
    let Ok(mem) = ImageMemory::live() else {
        return "missing title image".into();
    };
    let mut report = format!("material={:#x} {:?} bytes={}", payload.set, payload.kind, payload.bytes.len());
    if matches!(payload.kind, ModelLayout::Grass { .. } | ModelLayout::FourLayer) {
        report.push(' ');
        report.push_str(&ripple_diagnostic(&mem));
    }
    let resolve = |dest, id, ty| {
        use std::fmt::Write;
        let result =
            depth_lists::material_image(&mem, image, payload.set, payload.effect, dest, id, ty);
        let _ = write!(report, " [{dest} id={id:#x} {ty:?} ");
        match result {
            Ok(NativeBinding::Image {
                owner,
                view,
                format,
                extent,
                ..
            }) => {
                let _ = write!(report, "{owner} {view:?} {format:?} {extent:?}]");
            }
            Ok(_) => report.push_str("unexpected buffer]"),
            Err(e) => {
                let _ = write!(report, "{e:#}]");
            }
        }
        Ok(())
    };
    match payload.kind {
        ModelLayout::FourLayer => { let _ = four_layer::remap(&payload.bytes, resolve); }
        ModelLayout::Structure => { let _ = remap(&payload.bytes, 3, resolve); }
        ModelLayout::Grass { words } => { let _ = remap_grass(&payload.bytes, words, resolve); }
        ModelLayout::Interior | ModelLayout::SingleInterior => {
            let _ = remap_interior(&payload.bytes, payload.kind, resolve);
        }
        ModelLayout::Layered { words, layered } => { let _ = remap_layered(&payload.bytes, words, layered, resolve); }
    }
    report
}

#[path = "model_terrain.rs"]
mod terrain;

impl ModelMaterial {
    pub(super) fn bind(
        &self,
        image: usize,
        ctx: usize,
        rec: &chokes::Recording<'_>,
        enabled: EnabledShaderFeatures,
        mem: &ImageMemory,
        plan: &mut BindPlan,
        payload: &ModelPayload,
        gradient: Option<&GradientView>,
    ) -> Result<Vec<DescriptorWrite>> {
        ensure!(
            enabled.sampled_image_array_non_uniform_indexing(),
            "missing sampled array indexing"
        );
        let limits = proxy_bank::queue_limits(rec, enabled)?;
        let resolve = |dest, id, ty| {
            depth_lists::material_image(mem, image, payload.set, payload.effect, dest, id, ty)
        };
        match (self, payload.kind) {
            (Self::FourLayer(layout), ModelLayout::FourLayer) =>
                layout.bind(image, ctx, rec.device, mem, plan, payload, &limits),
            (Self::Structure(layout), ModelLayout::Structure) => {
                let (record, banks) = remap(&payload.bytes, 3, resolve)?;
                layout.writes(image, plan, &limits, &record, banks)
            }
            (Self::Interior { layout, kind }, actual) if *kind == actual => {
                ensure!(gradient.is_some() == (actual == ModelLayout::Interior), "missing or unexpected gradient view");
                let cube = gradient.is_some_and(|view| view.cube);
                let (record, banks) = remap_interior_views(&payload.bytes, actual, cube, |i, id, ty| {
                    if i == GRADIENT_WORD && let Some(view) = gradient {
                        return Ok(view.binding.clone());
                    }
                    resolve(i, id, ty)
                })?;
                layout.writes(image, plan, &limits, &record, banks)
            }
            (Self::Grass { layout, fields, words }, ModelLayout::Grass { words: count }) if *words == count => {
                let (record, [mut bank]) = remap_grass(&payload.bytes, count, resolve)?;
                let ripples = bind_ripples(image, mem, &limits, fields, &mut bank)?;
                let mut writes = layout.writes(image, plan, &limits, &record, [bank])?;
                writes.extend(ripples);
                Ok(writes)
            }
            (Self::Layered { layout, words, layered }, ModelLayout::Layered { words: count, layered: layer })
                if (*words, *layered) == (count, layer) => {
                let (record, banks) = remap_layered(&payload.bytes, count, layer, resolve)?;
                layout.writes(image, plan, &limits, &record, banks)
            }
            _ => bail!("mismatched model material payload and shader layout"),
        }
    }

}

impl<const N: usize> Material<N> {
    fn bank_source(source: &Source, i: usize, len: usize) -> Result<Source> {
        Ok(match (i, len) {
            (0, 6) if N == 1 && source == &Source::ShadowMeshImages => Source::ShadowMeshImages,
            _ if source == &Source::ShadowMeshImages => bail!("invalid VS5146 image bank"),
            (_, n) if matches!(source, Source::FourLayerImageBank { .. }) =>
                Source::FourLayerImageBank { count: u32::try_from(n)?, arrayed: i == 1 },
            (0, 1) if N == 1 && source == &Source::CaptureImageBank => Source::CaptureImageBank,
            (0, n) if N == 1 && n >= 4 => Source::GrassImageBank(u32::try_from(n)?),
            (0, 1) | (1, 4) if N >= 2 => Source::ModelImageBank,
            (1, n @ (5 | 6 | 10)) => Source::ProxyFlatImageBank(n as u32),
            (1, n @ (7 | 11)) if N == 3 => Source::ProxyFlatImageBank(n as u32),
            (1, n @ (11 | 12)) if N == 4 => Source::ProxyFlatImageBank(n as u32),
            (2, 1) => Source::ProxyImageBank,
            (3, n @ (2 | 3)) if N == 4 => Source::ModelCubeImageBank(n as u32),
            (_, n) => bail!("invalid material bank {i} length {n}"),
        })
    }

    fn writes(
        &self,
        image: usize,
        plan: &mut BindPlan,
        limits: &vk::PhysicalDeviceLimits,
        record: &[u8],
        banks: [Vec<NativeBinding>; N],
    ) -> Result<Vec<DescriptorWrite>> {
        let mut writes = Vec::with_capacity(1 + 2 * N);
        let buffer = |binding, bytes: &[u8]| -> Result<DescriptorWrite> {
            let resource = DescriptorResource::Buffer(proxy_bank::metadata(image, bytes, limits)?);
            Ok(DescriptorWrite {
                set: 0,
                binding,
                ty: STORAGE,
                resource,
                sampler: vk::Sampler::null(),
            })
        };
        writes.push(buffer(self.record, record)?);
        for (i, elements) in banks.into_iter().enumerate() {
            let binding = self.arrays[i];
            let b = plan
                .bindings
                .iter_mut()
                .find(|b| b.binding == binding)
                .context("model material array")?;
            b.source = Self::bank_source(&b.source, i, elements.len())?;
            writes.push(buffer(
                self.counts[i],
                &(elements.len() as u32).to_le_bytes(),
            )?);
            writes.push(DescriptorWrite {
                set: 0,
                binding,
                ty: SAMPLED,
                resource: DescriptorResource::ImageArray(elements.into()),
                sampler: vk::Sampler::null(),
            });
        }
        Ok(writes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grass_and_ripples_share_only_the_texture_indices() -> Result<()> {
        let mut rows = vec![0x55; 0x120];
        let mut bank = vec![1, 2, 3, 4];
        append_ripples(&mut bank, 6, &mut rows, &[71, 71], |owner, id| {
            assert_eq!(id, 0x55555555);
            Ok(owner)
        })?;
        assert_eq!(bank, [1, 2, 3, 4, 71, 71]);
        for (i, row) in rows.chunks_exact(0x90).enumerate() {
            assert_eq!(row[..0x8c], [0x55; 0x8c]);
            assert_eq!(row[0x8c..], (4 + i as u32).to_le_bytes());
        }
        bank.truncate(4);
        assert!(append_ripples(&mut bank, 6, &mut rows, &[71], |_, _| unreachable!()).is_err());
        assert!(append_ripples(&mut bank, 6, &mut rows, &[71, 71], |_, _| bail!("stale")).is_err());
        Ok(())
    }

    #[test]
    fn terrain_ripples_follow_the_complete_flat_bank() -> Result<()> {
        let mut bank: Vec<_> = (0usize..74).collect();
        let mut rows = [0xA5; 0x120];
        let mut expected = rows;
        expected[0x8c..0x90].copy_from_slice(&74u32.to_le_bytes());
        expected[0x11c..].copy_from_slice(&75u32.to_le_bytes());
        assert!(append_ripples(&mut bank, 75, &mut rows, &[81, 82], |_, _| unreachable!()).is_err());
        append_ripples(&mut bank, 76, &mut rows, &[81, 82], |owner, id| {
            assert_eq!(id, 0xA5A5_A5A5);
            Ok(owner)
        })?;
        assert_eq!(rows, expected);
        assert_eq!(&bank[74..], &[81, 82]);
        assert!(bank[..74].iter().copied().eq(0..74));
        Ok(())
    }

    #[test]
    fn inactive_ripple_row_is_preserved_without_resolving_its_texture() -> Result<()> {
        let mut bank = vec![19u32];
        let mut row = [0xCE; 0x90];
        append_ripples(&mut bank, 1, &mut row, &[], |_, _| unreachable!())?;
        assert_eq!(row, [0xCE; 0x90]);
        assert_eq!(bank, [19]);
        for bytes in [0, 0x8f, 0x120] {
            assert!(append_ripples(&mut bank, 1, &mut vec![0; bytes], &[], |_, _| unreachable!()).is_err());
        }
        bank.clear();
        assert!(append_ripples(&mut bank, 1, &mut row, &[], |_, _| unreachable!()).is_err());
        Ok(())
    }

    #[test]
    fn ripple_serial_and_stamped_replicas_follow_both_engine_counts() {
        assert_eq!(ripple_lane(0, 0, 5), 1);
        assert_eq!(ripple_lane(2, 0, 5), 2);
        let stamp = (6u64 << 32) | 2;
        assert_eq!(ripple_lane(1, stamp, 5), 1);
        assert_eq!(ripple_lane(3, stamp, 5), 1);
        assert_eq!(ripple_lane(3, stamp, 6), 2);
        assert_eq!(ripple_lane(1, u64::MAX, 0), 0);
        assert_eq!(ripple_lane(3, u64::MAX, 0), 1);
    }

    #[test]
    fn proxy_material_pairs_count_with_original_mesh_array() -> Result<()> {
        let array = sv_shader::Descriptor {
            set: 0,
            binding: 9,
            kind: DescKind::SampledImage {
                dim: ImageDim::D1, arrayed: false, ms: false, comp: sv_shader::Comp::Float,
            },
            source: sv_shader::ResourcePath {
                user_sgpr: 0, chain: vec![(0x10, true)], byte: 0, dynamic: true,
            },
            writable: false,
            detail: BindingDetail::RuntimeSampledImageArray { entry_bytes: 32, dim: ImageDim::D1 },
        };
        let mut count = sv_shader::Descriptor {
            binding: 14,
            kind: DescKind::StorageBuffer,
            detail: BindingDetail::RuntimeSampledImageCount { array_binding: 9 },
            ..array.clone()
        };
        let pair = [count.clone(), array.clone()];
        assert_eq!(proxy_bindings(&pair, ImageDim::D1)?, (9, 14));
        for duplicate in &pair {
            let mut ambiguous = pair.to_vec();
            ambiguous.push(duplicate.clone());
            assert!(proxy_bindings(&ambiguous, ImageDim::D1).is_err());
        }
        count.source.byte = 4;
        assert!(proxy_bindings(&[array.clone(), count.clone()], ImageDim::D1).is_err());
        count.source.byte = 0;
        count.detail = BindingDetail::RuntimeSampledImageCount { array_binding: 8 };
        assert!(proxy_bindings(&[array, count], ImageDim::D1).is_err());
        Ok(())
    }

    #[test]
    fn proxy_batch_separates_layered_and_flat_image_indices() -> Result<()> {
        let ids = [12, 14, 17, 81, 11, 12];
        let (record, [mesh, pixel, layers]) = remap_batch(&ids, 3, |i,id,ty| Ok((i,id,ty)))?;
        assert_eq!(record.as_slice(), [0u32,1,0,0,2,3].map(u32::to_le_bytes).as_flattened());
        assert_eq!(mesh, [(2,17,vk::ImageViewType::TYPE_1D)]);
        assert_eq!(layers, [(3,81,vk::ImageViewType::TYPE_2D_ARRAY)]);
        assert_eq!(pixel, [(0,12),(1,14),(4,11),(5,12)].map(|(i,id)| (i,id,vk::ImageViewType::TYPE_2D)));
        assert!(remap_batch(&ids, 3, |_,_,ty| {
            ensure!(ty != vk::ImageViewType::TYPE_2D_ARRAY, "unpublished array view");
            Ok(())
        }).is_err());
        Ok(())
    }

    #[test]
    fn proxy_batch_layout_keeps_original_destinations_and_dense_indices() -> Result<()> {
        let ids = [13, 11, 12, 14, 14, 15, 16, 11];
        for (size, layer) in [(7, 3), (7, 4), (8, 4)] {
            let (record, [mesh, pixel, layers]) =
                remap_batch(&ids[..size], layer, |i, id, ty| Ok((i, id, ty)))?;
            assert_eq!(record.len(), size * 4);
            assert_eq!(mesh, [(2, 12, vk::ImageViewType::TYPE_1D)]);
            assert_eq!(layers, [(layer, 14, vk::ImageViewType::TYPE_2D_ARRAY)]);
            assert_eq!(pixel.len(), size - 2);
            for (i, bytes) in record.chunks_exact(4).enumerate() {
                let index = u32::from_le_bytes(bytes.try_into()?) as usize;
                if i == 2 || i == layer {
                    assert_eq!(index, 0);
                } else {
                    assert_eq!(pixel[index], (i, ids[i], vk::ImageViewType::TYPE_2D));
                }
            }
        }
        for (size, layer) in [(5, 3), (6, 4), (7, 2), (8, 3)] {
            assert!(remap_batch(&ids[..size], layer, |_,_,_| Ok(())).is_err());
        }
        Ok(())
    }

    #[test]
    fn proxy_batch_two_layer_preserves_all_twelve_leases_and_indices() -> Result<()> {
        use std::sync::Arc;
        // A shared numeric ID across view types still needs each distinct
        // rank and lease. The final pixel load addresses byte 0x2c.
        let ids = [12, 12, 14, 12, 16, 17, 18, 19, 20, 21, 22, 12];
        let mut leases = Vec::new();
        let (record, [mesh, pixel, layers]) = remap_batch(&ids, 3, |i, id, ty| {
            let view = Arc::new((i, id, ty));
            leases.push(Arc::downgrade(&view));
            Ok(view)
        })?;
        assert_eq!(record.as_slice(), [0u32, 0, 1, 0, 2, 3, 4, 5, 6, 7, 8, 9].map(u32::to_le_bytes).as_flattened());
        assert_eq!((mesh.len(), pixel.len(), layers.len()), (1, 10, 1));
        assert_eq!(*mesh[0], (1, ids[1], vk::ImageViewType::TYPE_1D));
        assert_eq!(*layers[0], (3, ids[3], vk::ImageViewType::TYPE_2D_ARRAY));
        for (index, i) in [0, 2, 4, 5, 6, 7, 8, 9, 10, 11].into_iter().enumerate() {
            assert_eq!(*pixel[index], (i, ids[i], vk::ImageViewType::TYPE_2D));
        }
        assert!(leases.iter().all(|l| l.strong_count() == 1));
        drop(pixel);
        for (i, lease) in leases.iter().enumerate() {
            assert_eq!(lease.upgrade().is_some(), matches!(i, 1 | 3));
        }
        drop((mesh, layers));
        assert!(leases.iter().all(|l| l.upgrade().is_none()));
        for (size, layered) in [(11, 3), (12, 4), (12, 1)] {
            assert!(remap_batch::<()>(&ids[..size], layered, |_, _, _| unreachable!()).is_err());
        }
        Ok(())
    }

    #[test]
    fn proxy_lod_remaps_all_words_without_reordering_the_source() -> Result<()> {
        let raw = [8u32, 3, 5, 8, 2].map(u32::to_le_bytes);
        let (record, [mesh, pixel]) = remap(raw.as_flattened(), 2, |i, id, ty| Ok((i, id, ty)))?;
        assert_eq!(record, [0u32, 1, 0, 2, 3].map(u32::to_le_bytes).as_flattened());
        assert_eq!(mesh, [(2, 5, vk::ImageViewType::TYPE_1D)]);
        assert_eq!(pixel, [(0, 8), (1, 3), (3, 8), (4, 2)].map(|(i,id)| (i,id,vk::ImageViewType::TYPE_2D)));
        Ok(())
    }

    #[test]
    fn fabric_pxm_and_emissive_dirt_offsets_match_only_the_declared_layout() -> Result<()> {
        for (mesh, pixel, words, layered) in [
            (2801, 3091, 7, 4), (3968, 4185, 7, 4), (4572, 4586, 7, 4), (4319, 4408, 8, 4),
            (4486, 4519, 6, 3), (4554, 4574, 6, 3), (4982, 4949, 6, 3), (4982, 5002, 6, 3),
        ] {
            for i in 0..=1 {
                let kind = ModelLayout::Layered { words, layered };
                assert_eq!(record_offset(kind, mesh + i, pixel + i)?, 0x560);
                assert!(record_offset(kind, mesh + i, pixel + 1 - i).is_err());
                let wrong = ModelLayout::Layered { words: words + 1, layered };
                assert!(record_offset(wrong, mesh + i, pixel + i).is_err());
            }
        }
        Ok(())
    }

    #[test]
    fn layered_model_pairs_use_the_shared_record_with_the_right_word_count() -> Result<()> {
        let aniso = ModelLayout::Layered { words: 7, layered: 3 };
        let dirt_normal = ModelLayout::Layered { words: 9, layered: 4 };
        for i in 0..=1 {
            for (mesh, pixel) in [(3331 + i, 3633 + i), (3441 + i, 3690 + i)] {
                assert_eq!(record_offset(aniso, mesh, pixel)?, 0x560);
                assert!(record_offset(dirt_normal, mesh, pixel).is_err());
                assert!(record_offset(aniso, mesh, pixel + 1).is_err());
            }
            assert_eq!(record_offset(dirt_normal, 3422 + i, 3679 + i)?, 0x560);
            assert!(record_offset(aniso, 3422 + i, 3679 + i).is_err());
            assert!(record_offset(dirt_normal, 3422 + i, 3680 - i).is_err());
        }
        let two_layer = ModelLayout::Layered { words: 12, layered: 3 };
        for (mesh, pixel, offset) in [
            (2966, 3302, 0x560), (2967, 3303, 0x560), (2972, 3309, 0x540),
            (2848, 3134, 0x560), (2849, 3135, 0x560), (2854, 3140, 0x540),
        ] {
            assert_eq!(record_offset(two_layer, mesh, pixel)?, offset);
            assert!(record_offset(two_layer, mesh, pixel + 1).is_err());
            assert!(record_offset(ModelLayout::Interior, mesh, pixel).is_err());
            assert!(record_offset(ModelLayout::Layered { words: 12, layered: 4 }, mesh, pixel).is_err());
            assert!(record_offset(ModelLayout::Layered { words: 6, layered: 3 }, mesh, pixel).is_err());
        }
        for (first, words) in [(2965, 6), (2996, 6), (3119, 6), (4606, 6), (4745, 6), (5024, 7), (5083, 6)] {
            for variation in 0..=1 {
                let kind = ModelLayout::Layered { words, layered: 3 };
                let mesh = 2670 + variation;
                let pixel = first + variation;
                assert_eq!(record_offset(kind, mesh, pixel)?, 0x560);
                assert!(record_offset(kind, 2671 - variation, pixel).is_err());
                if first == 2996 {
                    assert!(record_offset(kind, mesh + 4, pixel).is_err());
                } else {
                    assert_eq!(record_offset(kind, mesh + 4, pixel)?, 0x560);
                    assert!(record_offset(kind, 2675 - variation, pixel).is_err());
                    assert!(record_offset(ModelLayout::Layered { words: 13 - words, layered: 3 }, mesh + 4, pixel).is_err());
                }
                assert!(record_offset(ModelLayout::Layered { words: 13 - words, layered: 3 }, mesh, pixel).is_err());
                assert!(record_offset(ModelLayout::Layered { words, layered: 4 }, mesh, pixel).is_err());
            }
        }
        assert!(record_offset(ModelLayout::Layered { words: 6, layered: 3 }, 2670, 2968).is_err());
        let ground = ModelLayout::Layered { words: 6, layered: 3 };
        for first in [3129, 3862, 3874] {
            for variation in 0..=1 {
                let mesh = 2840 + variation;
                let pixel = first + variation;
                assert_eq!(record_offset(ground, mesh, pixel)?, 0x560);
                assert!(record_offset(ground, 2841 - variation, pixel).is_err());
                assert!(record_offset(ModelLayout::Layered { words: 7, layered: 3 }, mesh, pixel).is_err());
                assert!(record_offset(ModelLayout::Layered { words: 6, layered: 4 }, mesh, pixel).is_err());
            }
        }
        let emissive = ModelLayout::Layered { words: 7, layered: 3 };
        for (mesh, pixel) in [(4199, 4329), (4200, 4330)] {
            assert_eq!(record_offset(emissive, mesh, pixel)?, 0x560);
            assert!(record_offset(ModelLayout::Layered { words: 7, layered: 4 }, mesh, pixel).is_err());
        }
        for (mesh, pixel, words) in [(3801, 4044, 7), (3378, 3656, 8)] {
            for variation in 0..=1 {
                let kind = ModelLayout::Layered { words, layered: 4 };
                let pair = (mesh + variation, pixel + variation);
                assert_eq!(record_offset(kind, pair.0, pair.1)?, 0x560);
                assert!(record_offset(kind, pair.0, pixel + 1 - variation).is_err());
                assert!(record_offset(ModelLayout::Layered { words, layered: 3 }, pair.0, pair.1).is_err());
                assert!(record_offset(ModelLayout::Layered { words: 15 - words, layered: 4 }, pair.0, pair.1).is_err());
            }
        }
        Ok(())
    }

    #[test]
    fn layered_model_keeps_the_snapshot_tail_and_each_destination_lease() -> Result<()> {
        let raw = [7u32, 7, 7, 7, 7, 7, 7, 7, 7, 0xdead_beef].map(u32::to_le_bytes);
        let bytes = raw.as_flattened();
        for (words, layered) in [(6, 3), (7, 3), (7, 4), (8, 4), (9, 4)] {
            let mut retained = Vec::new();
            let (record, [mesh, pixel, layers]) = remap_layered(bytes, words, layered, |i, id, ty| {
                assert_eq!(id, 7);
                assert_eq!(ty, match i {
                    2 => vk::ImageViewType::TYPE_1D,
                    _ if i == layered => vk::ImageViewType::TYPE_2D_ARRAY,
                    _ => vk::ImageViewType::TYPE_2D,
                });
                let lease = Arc::new(i);
                retained.push(Arc::downgrade(&lease));
                Ok(lease)
            })?;
            let (indices, flat) = if layered == 3 {
                ([0u32, 1, 0, 0, 2, 3, 4, 5, 6], [0usize, 1, 4, 5, 6, 7, 8])
            } else {
                ([0u32, 1, 0, 2, 0, 3, 4, 5, 6], [0usize, 1, 3, 5, 6, 7, 8])
            };
            let expected = indices.map(u32::to_le_bytes);
            assert_eq!(record[..4 * words], expected.as_flattened()[..4 * words]);
            assert_eq!(record[4 * words..], bytes[4 * words..]);
            assert_eq!((*mesh[0], *layers[0]), (2, layered));
            assert_eq!(pixel.iter().map(|value| **value).collect::<Vec<_>>(), flat[..words - 2]);
            assert_eq!(retained.len(), words);
            assert!(retained.iter().all(|v| v.strong_count() == 1));
            drop((mesh, pixel, layers));
            assert!(retained.iter().all(|v| v.strong_count() == 0));
            assert!(remap_layered::<()>(&bytes[..4 * words - 1], words, layered, |_, _, _| unreachable!()).is_err());
        }
        for (words, layered) in [(5, 3), (6, 4), (7, 2), (8, 3), (8, 5), (9, 3), (11, 3), (12, 4)] {
            assert!(remap_layered::<()>(&[0; 48], words, layered, |_, _, _| unreachable!()).is_err());
        }
        Ok(())
    }

    #[test]
    fn two_layer_fabric_anisotropy_requires_matched_stage_pairs() -> Result<()> {
        let fabric = ModelLayout::Layered { words: 13, layered: 3 };
        for (mesh, pixel, swapped) in [(2752, 3054, 3055), (2753, 3055, 3054)] {
            assert_eq!(record_offset(fabric, mesh, pixel)?, 0x560);
            assert!(record_offset(fabric, mesh, swapped).is_err());
            assert!(record_offset(ModelLayout::Layered { words: 12, layered: 3 }, mesh, pixel).is_err());
            assert!(record_offset(ModelLayout::Layered { words: 13, layered: 4 }, mesh, pixel).is_err());
        }
        Ok(())
    }

    #[test]
    fn two_layer_fabric_anisotropy_remaps_word_twelve_and_keeps_tail() -> Result<()> {
        let raw = [11u32, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 0xdead_beef]
            .map(u32::to_le_bytes);
        let bytes = raw.as_flattened();
        let (record, [mesh, pixel, layers]) = remap_layered(bytes, 13, 3, |i, id, ty| {
            assert_eq!(ty, match i {
                1 => vk::ImageViewType::TYPE_1D,
                3 => vk::ImageViewType::TYPE_2D_ARRAY,
                _ => vk::ImageViewType::TYPE_2D,
            });
            Ok(id)
        })?;
        assert_eq!(mesh, [12]);
        assert_eq!(layers, [14]);
        assert_eq!(pixel, [11, 13, 15, 16, 17, 18, 19, 20, 21, 22, 23]);
        let bank = |i, len| Material::<3>::bank_source(&Source::ModelImageBank, i, len);
        assert_eq!(bank(0, mesh.len())?, Source::ModelImageBank);
        assert_eq!(bank(1, pixel.len())?, Source::ProxyFlatImageBank(11));
        assert_eq!(bank(2, layers.len())?, Source::ProxyImageBank);
        assert!(bank(1, 12).is_err());
        assert!(bank(0, pixel.len()).is_err());
        assert!(bank(2, pixel.len()).is_err());
        let expected = [0u32, 0, 1, 0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0xdead_beef].map(u32::to_le_bytes);
        assert_eq!(record, expected.as_flattened());
        assert!(remap_layered::<()>(&bytes[..51], 13, 3, |_, _, _| unreachable!()).is_err());
        assert!(remap_layered::<()>(bytes, 14, 3, |_, _, _| unreachable!()).is_err());
        Ok(())
    }

    #[test]
    fn layered_model_two_layer_pxm_preserves_the_full_snapshot() -> Result<()> {
        let raw = [11u32, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 0xdead_beef].map(u32::to_le_bytes);
        let bytes = raw.as_flattened();
        let (record, [mesh, pixel, layers]) = remap_layered(bytes, 12, 3, |i, id, ty| {
            assert_eq!(ty, match i {
                1 => vk::ImageViewType::TYPE_1D,
                3 => vk::ImageViewType::TYPE_2D_ARRAY,
                _ => vk::ImageViewType::TYPE_2D,
            });
            Ok(id)
        })?;
        assert_eq!(mesh, [12]);
        assert_eq!(pixel, [11, 13, 15, 16, 17, 18, 19, 20, 21, 22]);
        assert_eq!(layers, [14]);
        let expected = [0u32, 0, 1, 0, 2, 3, 4, 5, 6, 7, 8, 9, 0xdead_beef].map(u32::to_le_bytes);
        assert_eq!(record, expected.as_flattened());
        assert!(remap_layered::<()>(&bytes[..47], 12, 3, |_, _, _| unreachable!()).is_err());
        Ok(())
    }

    #[test]
    fn interior_model_resolves_separate_cubes_and_keeps_snapshot_tail() -> Result<()> {
        let raw = [11u32, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 0xdead_beef]
            .map(u32::to_le_bytes);
        let bytes = raw.as_flattened();
        let (record, [mesh, pixel, layers, cubes]) = remap_interior(bytes, ModelLayout::Interior, |i, id, ty| {
            assert_eq!(ty, match i {
                1 => vk::ImageViewType::TYPE_1D,
                3 => vk::ImageViewType::TYPE_2D_ARRAY,
                4 | 11 => vk::ImageViewType::CUBE,
                _ => vk::ImageViewType::TYPE_2D,
            });
            Ok(id)
        })?;
        assert_eq!(mesh, [12]);
        assert_eq!(pixel, [11, 13, 16, 17, 18, 19, 20, 21, 23, 24, 25, 26]);
        assert_eq!(layers, [14]);
        assert_eq!(cubes, [15, 22]);
        let (mixed, [one, flat, array, faces]) = remap_interior_views(bytes, ModelLayout::Interior, true, |i, id, ty| {
            assert_eq!(ty == vk::ImageViewType::CUBE, matches!(i, 4 | 7 | 11));
            Ok(id)
        })?;
        assert_eq!((one, array), (mesh, layers));
        assert_eq!(flat, [11, 13, 16, 17, 19, 20, 21, 23, 24, 25, 26]);
        assert_eq!(faces, [15, 18, 22]);
        let expected = [0u32, 0, 1, 0, 0, 2, 3, 1, 4, 5, 6, 2, 7, 8, 9, 10, 0xdead_beef]
            .map(u32::to_le_bytes);
        assert_eq!(mixed, expected.as_flattened());
        let expected = [0u32, 0, 1, 0, 0, 2, 3, 4, 5, 6, 7, 1, 8, 9, 10, 11, 0xdead_beef]
            .map(u32::to_le_bytes);
        assert_eq!(record, expected.as_flattened());
        assert!(remap_interior::<()>(&bytes[..63], ModelLayout::Interior, |_, _, _| unreachable!()).is_err());
        let lease = Arc::new(());
        let failed = remap_interior(bytes, ModelLayout::Interior, |dest, _, _| {
            ensure!(dest != 11, "missing second cube");
            Ok(lease.clone())
        });
        assert!(failed.unwrap_err().to_string().contains("interior dword 11"));
        assert_eq!(Arc::strong_count(&lease), 1);
        Ok(())
    }

    #[test]
    fn single_interior_keeps_word_five_and_tail_out_of_image_banks() -> Result<()> {
        let kind = ModelLayout::SingleInterior;
        let raw = [11u32, 12, 13, 14, 15, 0xfeed_beef, 17, 18, 19, 20, 21, 0x1234_5678].map(u32::to_le_bytes);
        let bytes = raw.as_flattened();
        let (record, [mesh, pixel, layers, cubes]) = remap_interior(bytes, kind, |i, id, ty| {
            assert_eq!(ty, match i {
                2 => vk::ImageViewType::TYPE_1D,
                3 => vk::ImageViewType::TYPE_2D_ARRAY,
                6 | 9 => vk::ImageViewType::CUBE,
                0 | 1 | 4 | 7 | 8 | 10 => vk::ImageViewType::TYPE_2D,
                _ => panic!("unexpected image at word {i}"),
            });
            Ok(id)
        })?;
        assert_eq!(mesh, [13]);
        assert_eq!(pixel, [11, 12, 15, 18, 19, 21]);
        assert_eq!(layers, [14]);
        assert_eq!(cubes, [17, 20]);
        let expected = [0u32, 1, 0, 0, 2, 0xfeed_beef, 0, 3, 4, 1, 5, 0x1234_5678].map(u32::to_le_bytes);
        assert_eq!(record, expected.as_flattened());
        assert!(remap_interior::<()>(&bytes[..43], kind, |_, _, _| unreachable!()).is_err());
        assert!(remap_interior(&bytes[..44], kind, |_, _, _| Ok(())).is_ok());
        for (mesh, pixel) in [(4843, 4814), (4844, 4815), (5026, 4989), (5027, 4990)] {
            assert_eq!(record_offset(kind, mesh, pixel)?, 0x560);
            assert!(record_offset(kind, mesh, pixel + 1).is_err());
            assert!(record_offset(ModelLayout::Interior, mesh, pixel).is_err());
        }
        Ok(())
    }

    #[test]
    fn layered_model_uses_the_structure_selector_and_record_offset() -> Result<()> {
        let mut user = vec![Some("pointer"); 10];
        user.extend([None, None]);
        let mesh = binder::StagePlan {
            flags: MESH, remap: vec![], push_offset: 0, push_dwords: 13, user,
            user_at: 0, strides: vec![], meshlet_base: Some(12),
        };
        let mut pixel = mesh.clone();
        pixel.flags = PIXEL;
        pixel.push_offset = 52;
        pixel.push_dwords = 12;
        pixel.meshlet_base = None;
        let plan = BindPlan::fixture(vec![], vec![], vec![mesh, pixel], vec![],
            vec![(MESH, 10), (MESH, 11), (PIXEL, 10), (PIXEL, 11)]);
        let selector = 0x1000_0035;
        let expected = push(&plan, selector, ModelLayout::Structure)?;
        assert_eq!(push(&plan, selector, ModelLayout::Interior)?, expected);
        assert_eq!(push(&plan, selector, ModelLayout::SingleInterior)?, expected);
        for (mesh, pixel, offset) in [
            (2982, 3339, 0x560), (2983, 3340, 0x560), (2988, 3345, 0x540),
            (2938, 3265, 0x560), (2939, 3266, 0x560), (2944, 3271, 0x540),
            (2731, 3019, 0x560), (2732, 3020, 0x560), (2738, 3025, 0x540),
        ] {
            assert_eq!(record_offset(ModelLayout::Interior, mesh, pixel)?, offset);
            assert!(record_offset(ModelLayout::Interior, mesh, pixel + 1).is_err());
            assert!(record_offset(ModelLayout::Layered { words: 12, layered: 3 }, mesh, pixel).is_err());
        }
        for (words, layered) in [(6, 3), (7, 3), (7, 4), (8, 4), (12, 3)] {
            assert_eq!(push(&plan, selector, ModelLayout::Layered { words, layered })?, expected);
        }
        Ok(())
    }

    #[test]
    fn wetness_record_follows_pair_and_reflected_resource_path() -> Result<()> {
        for (kind, mesh, pixel, offset) in [
            (ModelLayout::Structure, 6257, 5996, 0x540),
            (ModelLayout::Structure, 6258, 5997, 0x560),
            (ModelLayout::Structure, 6259, 5997, 0x560),
            (ModelLayout::Grass { words: 4 }, 6304, 6063, 0x540),
            (ModelLayout::Grass { words: 4 }, 6305, 6064, 0x560),
            (ModelLayout::Grass { words: 4 }, 6306, 6064, 0x560),
            (ModelLayout::Grass { words: 8 }, 6295, 6057, 0x540),
            (ModelLayout::Grass { words: 8 }, 6296, 6058, 0x560),
            (ModelLayout::Grass { words: 8 }, 6297, 6058, 0x560),
        ] {
            assert_eq!(record_offset(kind, mesh, pixel)?, offset);
        }
        assert!(record_offset(ModelLayout::Grass { words: 4 }, 6304, 6064).is_err());
        assert!(record_offset(ModelLayout::Grass { words: 8 }, 6304, 6063).is_err());
        assert!(record_offset(ModelLayout::Grass { words: 4 }, 6295, 6057).is_err());
        assert!(record_offset(ModelLayout::Structure, 6305, 6064).is_err());
        let mut d = sv_shader::Descriptor {
            set: 0, binding: 6, kind: DescKind::StorageBuffer,
            source: sv_shader::ResourcePath::user(2, 0x560),
            detail: BindingDetail::Single, writable: false,
        };
        assert_eq!(record_binding(std::slice::from_ref(&d), 0x560)?, 6);
        assert!(record_binding(std::slice::from_ref(&d), 0x540).is_err());
        assert!(record_binding(&[d.clone(), d.clone()], 0x560).is_err());
        d.writable = true;
        assert!(record_binding(&[d], 0x560).is_err());
        Ok(())
    }

    #[test]
    fn wetness_grass_push_reserves_mesh_base_and_zeroes_only_pixel_offset() -> Result<()> {
        let mut user = vec![Some("pointer"); 10];
        user.push(None);
        let mesh = binder::StagePlan {
            flags: MESH, remap: vec![], push_offset: 0, push_dwords: 12, user,
            user_at: 0, strides: vec![], meshlet_base: Some(11),
        };
        let mut pixel = mesh.clone();
        pixel.flags = PIXEL;
        pixel.push_offset = 48;
        pixel.meshlet_base = None;
        pixel.user.push(None);
        let mut plan = BindPlan::fixture(vec![], vec![], vec![mesh, pixel], vec![],
            vec![(MESH, 10), (PIXEL, 10), (PIXEL, 11)]);
        let selector = 0x1000_0035;
        let pushed = push(&plan, selector, ModelLayout::Grass { words: 4 })?;
        assert_eq!(pushed, push(&plan, selector, ModelLayout::Grass { words: 8 })?);
        assert_eq!(pushed.len(), 2);
        for (_, _, bytes) in pushed {
            assert_eq!(bytes[40..44], selector.to_le_bytes());
            assert_eq!(bytes[44..], [0; 4]);
        }
        assert!(push(&plan, selector, ModelLayout::Structure).is_err());
        plan.value_dwords.remove(2);
        assert!(push(&plan, selector, ModelLayout::Grass { words: 4 }).is_err());
        assert!(push(&plan, selector, ModelLayout::Grass { words: 8 }).is_err());
        Ok(())
    }

    #[test]
    fn wetness_grass_remaps_four_independent_fragment_views_and_preserves_tail() -> Result<()> {
        let raw = [23u32, 8, 23, 8, 0xdead_beef].map(u32::to_le_bytes);
        let (record, [pixel]) = remap_grass(raw.as_flattened(), 4, |i, id, ty| {
            assert_eq!(ty, vk::ImageViewType::TYPE_2D);
            Ok((i, id))
        })?;
        assert_eq!(pixel, [(0, 23), (1, 8), (2, 23), (3, 8)]);
        assert_eq!(record, [0u32, 1, 2, 3, 0xdead_beef].map(u32::to_le_bytes).as_flattened());
        assert_eq!(raw[0], 23u32.to_le_bytes());
        assert!(remap_grass(&raw.as_flattened()[..12], 4, |_, _, _| Ok(())).is_err());
        assert!(remap_grass(&raw.as_flattened()[..16], 4, |i, _, _| {
            ensure!(i != 3, "missing final grass view");
            Ok(())
        }).is_err());
        Ok(())
    }

    #[test]
    fn two_layer_grass_keeps_tail_and_appends_ripples_after_eight_views() -> Result<()> {
        let raw = [23u32, 8, 23, 8, 31, 44, 8, 12, 0xdead_beef].map(u32::to_le_bytes);
        let (record, [mut bank]) = remap_grass(raw.as_flattened(), 8, |i, id, ty| {
            assert_eq!(ty, vk::ImageViewType::TYPE_2D);
            assert_eq!(id.to_le_bytes(), raw[i]);
            Ok(id as usize)
        })?;
        assert_eq!(record, [0u32, 1, 2, 3, 4, 5, 6, 7, 0xdead_beef].map(u32::to_le_bytes).as_flattened());
        assert!(remap_grass(&raw.as_flattened()[..28], 8, |_, _, _| Ok(())).is_err());
        assert!(remap_grass(raw.as_flattened(), 6, |_, _, _| Ok(())).is_err());
        let mut rows = vec![0x55; 0x120];
        assert!(append_ripples(&mut bank, 9, &mut rows, &[71, 72], |_, _| unreachable!()).is_err());
        assert_eq!(bank.len(), 8);
        assert_eq!(rows, vec![0x55; 0x120]);
        append_ripples(&mut bank, 10, &mut rows, &[71, 72], |owner, _| Ok(owner))?;
        assert_eq!(bank, [23, 8, 23, 8, 31, 44, 8, 12, 71, 72]);
        assert_eq!(rows[0x8c..0x90], 8u32.to_le_bytes());
        assert_eq!(rows[0x11c..], 9u32.to_le_bytes());
        Ok(())
    }

    #[test]
    fn wetness_remaps_separate_views_and_preserves_tail() {
        let raw: Vec<_> = [31u32, 8, 31, 77, 11, 0xdeadbeef]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        let (record, [mesh, pixel]) = remap(&raw, 3, |i, id, ty| {
            assert_eq!(
                ty,
                if i == 3 {
                    vk::ImageViewType::TYPE_1D
                } else {
                    vk::ImageViewType::TYPE_2D
                }
            );
            Ok(id)
        })
        .unwrap();
        assert_eq!(mesh, [77]);
        assert_eq!(pixel, [31, 8, 31, 11]);
        assert_eq!(
            record,
            [0u32, 1, 2, 0, 3, 0xdeadbeef]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect::<Vec<_>>()
        );
        assert_eq!(raw[0], 31);
        assert!(remap(&raw[..16], 3, |_, _, _| Ok(())).is_err());
        assert!(
            remap(&raw, 3, |i, _, _| {
                ensure!(i != 3, "missing view");
                Ok(())
            })
            .is_err()
        );
    }
}
