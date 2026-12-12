//! Deferred-lighting CPU selectors, fixed state and pass recipes.
use crate::startup_deferred_declarations::{
    DeferredDeclarations, DeferredEffect, deferred_declarations,
};
use sv_effects::startup_effect_readiness::{EffectReadiness, PassReadiness};
use sv_core::startup_guard_log::effect_bridge_result;
use crate::startup_scene_registry::{PublishedSceneAttachment, SCENE_ATTACHMENTS, scene_extent};
use crate::startup_targets::SceneAttachment;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use DeferredEffect::{
    Lighting, Shadowmask, Tiled, TiledGlobalGlints, TiledStandard, TiledUnderwater, TiledWetness,
};

const SHIFT: usize = 0x10000;
const LIGHTING_A: u32 = 0x3b21b8ef;
const LIGHTING_B: u32 = 0xfaffa222;
const LIGHTING_OBJECT: [u32; 5] = [0xf0e4acee, 0x41f65ccd, 0xd7d93608, 0x802e7f3f, 0x1cb69b68];
const TILED_SELECTORS: [(DeferredEffect, u32); 12] = [
    (Tiled, 0x7405de76),
    (Tiled, 0x7f773314),
    (Tiled, 0x3a3267ae),
    (TiledStandard, 0x93e87960),
    (TiledStandard, 0xea8f56de),
    (TiledWetness, 0x93e87960),
    (TiledWetness, 0xea8f56de),
    (TiledUnderwater, 0x93e87960),
    (TiledUnderwater, 0xea8f56de),
    (TiledGlobalGlints, 0x93e87960),
    (TiledGlobalGlints, 0xea8f56de),
    (Shadowmask, 0x0a1ed1cc),
];

#[derive(Clone, Debug)]
pub(crate) enum FixedDescriptor {
    DepthStencil([u8; 24]),
    Rasterizer([u8; 16]),
    Blend([u8; 68]),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PipelineState {
    /// CPU layout owner required by the original recipe.
    pub(crate) layout: usize,
    pub(crate) blend: u16,
    pub(crate) depth_stencil: u16,
    pub(crate) rasterizer: u8,
    pub(crate) formats: [u8; 11],
}

#[derive(Clone)]
pub(crate) struct DeferredRecipe {
    declarations: Arc<DeferredDeclarations>,
    pub(crate) kind: DeferredEffect,
    pub(crate) selector: Option<u8>,
    pub(crate) variation: usize,
    pub(crate) state: PipelineState,
}

impl DeferredRecipe {
    pub(crate) fn pass(&self) -> Option<(&EffectReadiness, &PassReadiness)> {
        let (readiness, effect) = self.declarations.effect(self.kind)?;
        Some((
            readiness,
            effect.pass(usize::from(self.selector?), self.variation)?,
        ))
    }
}

#[derive(Default)]
struct Bank {
    fixed: BTreeMap<usize, FixedDescriptor>,
    recipes: BTreeMap<usize, DeferredRecipe>,
}

static BANKS: Mutex<BTreeMap<usize, Bank>> = Mutex::new(BTreeMap::new());

fn banks() -> Result<std::sync::MutexGuard<'static, BTreeMap<usize, Bank>>> {
    BANKS
        .lock()
        .map_err(|_| anyhow::anyhow!("deferred CPU recipe owner lock poisoned"))
}

pub(crate) fn deferred_fixed_descriptor(
    image: usize,
    site: usize,
) -> Result<Option<FixedDescriptor>> {
    Ok(banks()?
        .get(&image)
        .and_then(|bank| bank.fixed.get(&site))
        .cloned())
}

pub(crate) fn deferred_recipe(image: usize, slot: usize) -> Result<Option<DeferredRecipe>> {
    Ok(banks()?
        .get(&image)
        .and_then(|bank| bank.recipes.get(&slot))
        .cloned())
}

unsafe fn read<T: Copy>(pointer: usize, offset: usize) -> T {
    unsafe {
        (pointer as *const u8)
            .add(offset)
            .cast::<T>()
            .read_unaligned()
    }
}

unsafe fn write<T>(pointer: usize, offset: usize, value: T) {
    unsafe {
        (pointer as *mut u8)
            .add(offset)
            .cast::<T>()
            .write_unaligned(value)
    }
}

unsafe fn global<T: Copy>(image: usize, elf: usize) -> T {
    unsafe { read(image, elf + SHIFT) }
}

fn lookup(declarations: &DeferredDeclarations, effect: DeferredEffect, hash: u32) -> u8 {
    declarations.technique(effect, hash).unwrap_or(0xff)
}

// Only the CPU interning calls in the checked deferred startup paths call this
// bridge. Their stock interning still supplies the original renderer IDs.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_capture_deferred_fixed_state(
    image: usize,
    site: usize,
    descriptor: usize,
    class: u32,
) -> u32 {
    effect_bridge_result("capture deferred fixed state", || {
        ensure!(descriptor != 0, "missing deferred fixed state descriptor");
        let value = match class {
            0 => FixedDescriptor::DepthStencil(unsafe { read(descriptor, 0) }),
            1 => FixedDescriptor::Rasterizer(unsafe { read(descriptor, 0) }),
            2 => FixedDescriptor::Blend(unsafe { read(descriptor, 0) }),
            _ => anyhow::bail!("unknown deferred fixed state class {class}"),
        };
        banks()?.entry(image).or_default().fixed.insert(site, value);
        Ok(1)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_deferred_cpu_selectors(
    image: usize,
    stage: u32,
    receiver: usize,
) -> u32 {
    effect_bridge_result("select deferred CPU techniques", || {
        let Some(declarations) = deferred_declarations(image)? else {
            return Ok(0);
        };
        let lighting = |hash| lookup(&declarations, Lighting, hash);
        match stage {
            0 => {} // Preserve the entry predicate for a mounted Lighting declaration.
            1 => unsafe {
                write(
                    image,
                    sv_core::sym!("DeferredCpuRecipesDeferredLightingSelectorA0B3EFA50") + SHIFT,
                    lighting(LIGHTING_A),
                );
                write(
                    image,
                    sv_core::sym!("DeferredCpuRecipesDeferredLightingSelectorB0B3EFA51") + SHIFT,
                    lighting(LIGHTING_B),
                );
            },
            2 => unsafe {
                write(
                    image,
                    sv_core::sym!("DeferredCpuRecipesDeferredCpuRecipesGlobal57") + SHIFT,
                    lighting(0x0ac75b06),
                )
            },
            3 => {
                ensure!(receiver != 0, "missing deferred lighting volume owner");
                unsafe { write(receiver, 6, lighting(0x6dca94ac)) };
            }
            4 => {
                ensure!(receiver != 0, "missing deferred lighting draw owner");
                unsafe { write(receiver, 0x7ff4, LIGHTING_OBJECT.map(lighting)) };
            }
            5 => unsafe {
                // 0252BD49..0252BD96 (skipped by this arm's rejoin at 0252BFC8): the six effect
                // pointer cells 0B9AAA10..0B9AAA38 are copied from the published declarations
                // 0B3EF9E0..0B3EFA08 (tiled_lighting .. shadowmask). Consumers (job 74 012059F0,
                // MainView 0369E590, DeferredTiled_FrameLighting 062F6D30) read them.
                for i in 0..6usize {
                    let effect: u64 = global(image, 0x0B3E_F9E0 + 8 * i);
                    write(image, 0x0B9A_AA10 + 8 * i + SHIFT, effect);
                }
                let selectors =
                    TILED_SELECTORS.map(|(kind, hash)| lookup(&declarations, kind, hash));
                write(
                    image,
                    sv_core::sym!("DeferredCpuRecipesDeferredShadowmaskSelectors0B9AAAF2") + SHIFT,
                    selectors,
                );
            },
            _ => anyhow::bail!("unexpected deferred selector stage {stage}"),
        }
        Ok(1)
    })
    .unwrap_or(2)
}

unsafe fn pipeline(packet: usize) -> PipelineState {
    unsafe {
        PipelineState {
            layout: read(packet, 8),
            blend: read(packet, 0x10),
            depth_stencil: read(packet, 0x12),
            rasterizer: read(packet, 0x14),
            formats: read(packet, 0x15),
        }
    }
}

/// At 02530892 the title has filled the layout, fixed state IDs and the
/// first two format bytes. Its writes to +17 and +18 have not run yet.
unsafe fn lighting_pipeline(packet: usize) -> PipelineState {
    let mut formats = [0; 11];
    let prefix: [u8; 2] = unsafe { read(packet, 0x15) };
    formats[..2].copy_from_slice(&prefix);
    unsafe {
        PipelineState {
            layout: read(packet, 8),
            blend: read(packet, 0x10),
            depth_stencil: read(packet, 0x12),
            rasterizer: read(packet, 0x14),
            formats,
        }
    }
}

fn checked_attachment(
    index: usize,
    title: usize,
    owner: Option<&PublishedSceneAttachment>,
) -> Result<(Arc<SceneAttachment>, [u8; 14])> {
    let owner = owner.with_context(|| format!("missing deferred scene attachment {index}"))?;
    let binding = owner.target.binding();
    ensure!(title != 0 && binding.title == title,
        "deferred attachment {index} title {title:#x} differs from publication {:#x}", binding.title);
    let extent = scene_extent(&owner.fields);
    ensure!(extent.width != 0 && extent.height != 0 && extent == binding.extent,
        "deferred attachment {index} extent {extent:?} differs from binding {:?}", binding.extent);
    Ok((Arc::clone(&owner.target), owner.fields))
}

/// Resolve the engine publication by identity. The title value can point to
/// Vulkan view storage and is never dereferenced as a texture wrapper.
pub(crate) fn deferred_scene_attachment(
    index: usize,
    title: usize,
) -> Result<(Arc<SceneAttachment>, [u8; 14])> {
    let owners = SCENE_ATTACHMENTS.lock().ok().context("scene attachment lock poisoned")?;
    checked_attachment(index, title, owners.get(index).and_then(Option::as_ref))
}

// Recipe slot, title global, scene_attachment_site index, technique, variation.
// The 64x64 target precedes 127x128 in the recipe loop, unlike creation order.
fn lighting_outputs() -> [(usize, usize, usize, u32, usize); 6] {
    [
        (
            sv_core::sym!("DeferredCpuRecipesDeferredLightingRecipeAndRoot0B3EFA20"),
            sv_core::sym!("g_retailScene256SquareFormat0AAttachment"),
            11,
            LIGHTING_A,
            0,
        ),
        (
            sv_core::sym!("DeferredCpuRecipesDeferredLightingRecipeAndRoot0B3EFA28"),
            sv_core::sym!("g_retailScene256SquareFormat1AAttachment"),
            12,
            LIGHTING_A,
            1,
        ),
        (
            sv_core::sym!("DeferredCpuRecipesDeferredLightingRecipeAndRoot0B3EFA30"),
            sv_core::sym!("g_retailScene256SquareFormat22Attachment"),
            13,
            LIGHTING_A,
            2,
        ),
        (
            sv_core::sym!("DeferredCpuRecipesDeferredLightingRecipeAndRoot0B3EFA38"),
            sv_core::sym!("g_retailScene64By2Attachment"),
            14,
            LIGHTING_A,
            3,
        ),
        (
            sv_core::sym!("DeferredCpuRecipesDeferredLightingRecipeAndRoot0B3EFA48"),
            sv_core::sym!("g_retailScene64SquareAttachment"),
            16,
            LIGHTING_A,
            4,
        ),
        (
            sv_core::sym!("DeferredCpuRecipesDeferredLightingRecipeAndRoot0B3EFA40"),
            sv_core::sym!("g_retailScene127By128Attachment"),
            15,
            LIGHTING_B,
            0,
        ),
    ]
}

#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_deferred_cpu_recipes(
    image: usize,
    stage: u32,
    receiver: usize,
    packet: usize,
    blend: u16,
    format: u8,
) -> u32 {
    effect_bridge_result("prepare deferred CPU recipes", || {
        let Some(declarations) = deferred_declarations(image)? else {
            return Ok(0);
        };
        ensure!(packet != 0, "missing original deferred recipe frame");
        let mut recipes = Vec::new();
        let mut add = |slot, kind, hash, variation, state| {
            recipes.push((
                slot,
                DeferredRecipe {
                    declarations: declarations.clone(),
                    kind,
                    selector: declarations.technique(kind, hash),
                    variation,
                    state,
                },
            ));
        };
        match stage {
            // 02530892 replaces the first wrapper read as well as the six
            // interners. Resolve authored formats from the producer records.
            0 => {
                let mut state = unsafe { lighting_pipeline(packet) };
                let mut formats = [0u8; 6];
                for (out, (slot, root, index, hash, variant)) in
                    formats.iter_mut().zip(lighting_outputs())
                {
                    let title = unsafe { global::<usize>(image, root) };
                    let (_, fields) = deferred_scene_attachment(index, title)?;
                    *out = fields[7];
                    state.formats[2] = *out;
                    add(image + SHIFT + slot, Lighting, hash, variant, state);
                }
                static FIRST_LIGHTING: std::sync::Once = std::sync::Once::new();
                FIRST_LIGHTING.call_once(|| {
                    eprintln!(
                        "[arena] deferred lighting 02530892 formats={formats:02x?} layout={:#x} blend={:#x} depth_stencil={:#x} rasterizer={:#x}",
                        state.layout, state.blend, state.depth_stencil, state.rasterizer
                    );
                });
            }
            // 0252987F. Finish the same CPU recipe using the state IDs and
            // output format already selected by the stock caller.
            1 => {
                ensure!(receiver != 0, "missing deferred volume recipe owner");
                let state = PipelineState {
                    layout: unsafe {
                        global(
                            image,
                            sv_core::sym!("DeferredCpuRecipesDeferredObjectLightingLayout0E3D1ED0"),
                        )
                    },
                    blend,
                    depth_stencil: unsafe { read(receiver, 0x8a) },
                    rasterizer: unsafe {
                        global(
                            image,
                            sv_core::sym!(
                                "AvgLuminanceSkylinevicePublishStartupAvgLuminanceImageOperand1"
                            ),
                        )
                    },
                    formats: [0, 4, 0x0a, 0, 0, 0, 0, 0, 0, 0, format],
                };
                add(receiver + 8, Lighting, 0x6dca94ac, 0, state);
            }
            // 02529B57. Capture the selected caller's two blend states,
            // authored formats and nullable layout arguments.
            2 => {
                ensure!(
                    receiver != 0 && packet > 2,
                    "missing deferred draw recipe owner"
                );
                let mut state = unsafe { pipeline(packet) };
                add(receiver + 0x8000, Lighting, LIGHTING_OBJECT[1], 0, state);
                state.formats[2] = format;
                add(receiver + 0x8008, Lighting, LIGHTING_OBJECT[2], 0, state);
                state.formats[2] = unsafe { read(packet - 1, 0) };
                state.blend = unsafe { read(receiver, 0x7ffc) };
                add(receiver + 0x8010, Lighting, LIGHTING_OBJECT[3], 0, state);
                state.formats[2] = format;
                state.formats[1] = 0x11;
                state.blend = unsafe { global(image, sv_core::sym!("StartupColorMaskAllStateId")) };
                state.layout =
                    unsafe { global(image, sv_core::sym!("RetailImRectangleVertexRecipeOwner")) };
                add(receiver + 0x8018, Lighting, LIGHTING_OBJECT[4], 0, state);
                state.formats[2] = unsafe { read(packet - 2, 0) };
                state.formats[1] = 4;
                state.layout = 0;
                add(receiver + 0x8020, Lighting, LIGHTING_OBJECT[0], 0, state);
            }
            // 0252C542. The original loop interleaves eight selected methods
            // for each of thirty variations. Keep the original table ordering.
            3 => {
                let state = unsafe { pipeline(packet) };
                for variation in 0..30 {
                    for (group, &(kind, hash)) in TILED_SELECTORS[3..11].iter().enumerate() {
                        add(
                            image
                                + SHIFT
                                + sv_core::sym!(
                                    "DeferredCpuRecipesDeferredShadowmaskRecipeBank0B9AAED8"
                                )
                                + group * 0xf0
                                + variation * 8,
                            kind,
                            hash,
                            variation,
                            state,
                        );
                    }
                }
            }
            _ => anyhow::bail!("unexpected deferred recipe stage {stage}"),
        }
        banks()?.entry(image).or_default().recipes.extend(recipes);
        Ok(1)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_guard_deferred_cpu_recipe(image: usize, site: usize) -> u32 {
    effect_bridge_result("guard deferred CPU recipe consumer", || {
        if deferred_declarations(image)?.is_some() {
            anyhow::bail!("deferred recipe at ELF {site:#x} still requires native frame binding");
        }
        Ok(0)
    })
    .unwrap_or(2)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_retire_deferred_cpu_recipes(image: usize) -> u32 {
    effect_bridge_result("retire deferred CPU recipes", || {
        banks()?.remove(&image);
        Ok(1)
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk;
    use crate::startup_targets::{AttachmentSpec, RecordSceneAttachment, StartupClear};

    fn attachment(title: usize, format: u8, width: u16, height: u16) -> PublishedSceneAttachment {
        let mut fields = [0; 14];
        fields[..2].copy_from_slice(&width.to_le_bytes());
        fields[2..4].copy_from_slice(&height.to_le_bytes());
        fields[7] = format;
        let target = SceneAttachment::from_record(RecordSceneAttachment {
            record: title,
            image: vk::Image::null(),
            view: vk::ImageView::null(),
            sample_view: vk::ImageView::null(),
            keep: Arc::new(()),
            spec: AttachmentSpec {
                extent: scene_extent(&fields),
                format: vk::Format::UNDEFINED,
                usage: vk::ImageUsageFlags::COLOR_ATTACHMENT,
                samples: vk::SampleCountFlags::TYPE_1,
                range: vk::ImageSubresourceRange::default(),
                clear: StartupClear::Color([0.0; 4]),
            },
        });
        PublishedSceneAttachment::new(1, fields, target)
    }

    #[test]
    fn deferred_lighting_formats_follow_producer_indices() {
        let descriptions = [
            (0x0a, 256, 256), (0x1a, 256, 256), (0x22, 256, 256),
            (0x1a, 64, 2), (0x23, 127, 128), (0x0a, 64, 64),
        ];
        // Exactly the initialized prefix at the earlier cut.
        let mut packet = [0u8; 0x17];
        packet[0x10..].copy_from_slice(&[0x12, 0x34, 0x56, 0x78, 0x90, 0, 4]);
        let mut state = unsafe { lighting_pipeline(packet.as_ptr().expose_provenance()) };
        assert_eq!((state.layout, state.blend, state.depth_stencil, state.rasterizer),
                   (0, 0x3412, 0x7856, 0x90));
        assert_eq!(state.formats, [0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let outputs = lighting_outputs();
        assert_eq!(outputs.map(|row| row.2), [11, 12, 13, 14, 16, 15]);
        let formats = outputs.map(|(_, _, index, _, _)| {
            let (format, width, height) = descriptions[index - 11];
            let title = 0x5000 + index;
            let owner = attachment(title, format, width, height);
            let (lease, fields) = checked_attachment(index, title, Some(&owner)).unwrap();
            assert!(Arc::ptr_eq(&lease, &owner.target));
            state.formats[2] = fields[7];
            state.formats[2]
        });
        assert_eq!(formats, [0x0a, 0x1a, 0x22, 0x1a, 0x0a, 0x23]);
    }

    #[test]
    fn deferred_lighting_rejects_missing_stale_or_wrong_sized_targets() {
        let mut owner = attachment(0x5000, 0x0a, 256, 256);
        assert!(checked_attachment(11, 0x5000, None).is_err());
        assert!(checked_attachment(11, 0, Some(&owner)).is_err());
        assert!(checked_attachment(11, 0x5008, Some(&owner)).is_err());
        owner.fields[0] = 1;
        assert!(checked_attachment(11, 0x5000, Some(&owner)).is_err());
    }
}

struct LookupPhase {
    address: usize,
    previous: u32,
}

impl LookupPhase {
    /// The caller owns this guest TLS phase word until the guard drops.
    unsafe fn enter(tls: usize) -> Self {
        let address = tls - 0xa3c;
        let previous = unsafe { read(address, 0) };
        unsafe { write(address, 0, 1u32) };
        Self { address, previous }
    }
}

impl Drop for LookupPhase {
    fn drop(&mut self) {
        unsafe { write(self.address, 0, self.previous) };
    }
}

// 06F6A648..06F6B7C6. The final two draws reverse the recipe loop's order.
fn lookup_positions(group: u32) -> Result<&'static [usize]> {
    match group {
        0 => Ok(&[0, 1, 2]),
        1 => Ok(&[3]),
        2 => Ok(&[5]),
        3 => Ok(&[4]),
        _ => anyhow::bail!("unknown deferred lookup group {group}"),
    }
}

fn lookup_camera_offset(view: u8, worker: u8) -> Result<usize> {
    let row = usize::from(view) + usize::from(worker);
    ensure!(row < 5, "deferred lookup camera row {row} has no projection parameters");
    Ok(row * 0x120)
}

#[repr(align(16))]
struct LookupConstants([f32; 4]);

/// # Safety
/// The installer supplies the running retail image and current guest TLS after
/// the rotating-row bind. The group-zero guest helper consumes its aligned
/// argument synchronously. Stock owns the later flush and readiness store.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_draw_deferred_lookup_group(image: usize, group: u32, tls: usize) -> u32 {
    effect_bridge_result("deferred lighting lookup group", || {
        ensure!(image != 0 && tls > 0xa3c, "missing deferred lookup image or guest TLS");
        let positions = lookup_positions(group)?;
        let _phase = unsafe { LookupPhase::enter(tls) };
        if group == 0 {
            let divisor = unsafe { global::<f32>(image, sv_core::sym!("DeferredLookupProjectionDivisor")) };
            let constants = LookupConstants([1.0 / divisor, 8.0, 0.0, 0.0]);
            let update: unsafe extern "sysv64" fn(*const f32) =
                unsafe { std::mem::transmute(image + SHIFT + sv_core::sym!("SetFrameProjectionVectorC0")) };
            unsafe { update(constants.0.as_ptr()) };
        }

        let declarations = deferred_declarations(image)?.context("missing deferred lookup declarations")?;
        let camera_id = declarations.semantic(0, 0x314b_8c17).context("missing deferred lookup camera semantic")?.value();
        let bound = unsafe { global::<u16>(image, sv_core::sym!("StandardRdpGlobal0C036A9E")) };
        ensure!(camera_id == bound, "deferred camera semantic {camera_id:#x} differs from bound {bound:#x}");
        let offset = unsafe { lookup_camera_offset(read(tls - 0x144, 0), read(tls - 0x3f8, 0))? };
        // VS 151 reads dwords 4..12, independent of the four-float update above.
        let camera: [u8; 52] = unsafe { global(image, sv_core::sym!("RetailCameraProjectionParameterRows") + offset) };
        let blend = unsafe { global::<u16>(image, sv_core::sym!("StartupColorMaskAllStateId")) };
        let depth_stencil = unsafe { global::<u16>(image, sv_core::sym!("ClearDisabledDepthStencilStateId")) };
        let rasterizer = unsafe { global::<u8>(image, sv_core::sym!("StartupRasterPreset2StateId")) };
        let outputs = lighting_outputs();
        let mut draws = Vec::with_capacity(positions.len());
        for &position in positions {
            let (slot, root, index, _, variation) = outputs[position];
            let title = unsafe { global::<usize>(image, root) };
            let (target, fields) = deferred_scene_attachment(index, title)?;
            let recipe = deferred_recipe(image, image + SHIFT + slot)?
                .with_context(|| format!("missing deferred lookup recipe {slot:#x}"))?;
            let selector = if index == 15 { 8 } else { 7 };
            let pixel = if index == 15 { 307 } else { 302 + variation as u32 };
            ensure!(
                recipe.kind == Lighting && recipe.selector == Some(selector) && recipe.variation == variation,
                "deferred lookup {index} needs lighting selector {selector} variation {variation}"
            );
            let state = recipe.state;
            ensure!(
                state.layout == 0 && state.formats[2] == fields[7] && state.blend == blend
                    && state.depth_stencil == depth_stencil && state.rasterizer == rasterizer,
                "deferred lookup {index} incompatible recipe {state:?}, expected format {:#x} blend {blend} depth {depth_stencil} raster {rasterizer}",
                fields[7]
            );
            draws.push((recipe, pixel, target));
        }
        let recorded = crate::startup_resource_access_bridge::try_record(image, |rec| {
            for (recipe, pixel, target) in &draws {
                crate::deferred_lookup_vk::draw(image, rec, recipe, *pixel, Arc::clone(target), &camera)?;
            }
            Ok(())
        })?;
        ensure!(recorded, "deferred lookup group {group} has no active native recording");
        sv_core::startup_guard_log::observe_once("deferred lookup draws", u64::from(group), || {
            format!("job 62 deferred lookup group {group} recorded {} draws, camera {camera_id:#x} row {}", draws.len(), offset / 0x120)
        });
        Ok(1)
    })
    .unwrap_or(2)
}

#[cfg(test)]
mod lookup_tests {
    use super::*;

    #[test]
    fn deferred_lookup_groups_follow_draw_order() {
        let outputs = lighting_outputs();
        let rows: Vec<_> = (0..4).flat_map(|group| lookup_positions(group).unwrap()).map(|&i| {
            let (_, _, index, hash, variation) = outputs[i];
            (index, hash, variation)
        }).collect();
        assert_eq!(rows, [
            (11, LIGHTING_A, 0), (12, LIGHTING_A, 1), (13, LIGHTING_A, 2),
            (14, LIGHTING_A, 3), (15, LIGHTING_B, 0), (16, LIGHTING_A, 4),
        ]);
        assert!(lookup_positions(4).is_err());
    }

    #[test]
    fn deferred_lookup_phase_restores_on_camera_error() {
        let mut words = [0x1234_5678u32; 0xa3c / 4 + 1];
        let tls = words.as_mut_ptr() as usize + 0xa3c;
        let result = (|| -> Result<()> {
            let _guard = unsafe { LookupPhase::enter(tls) };
            assert_eq!(words[0], 1);
            lookup_camera_offset(4, 1)?;
            Ok(())
        })();
        assert!(result.is_err());
        assert_eq!(words[0], 0x1234_5678);
        assert_eq!(lookup_camera_offset(1, 3).unwrap(), 4 * 0x120);
        assert!(lookup_camera_offset(255, 1).is_err());
        assert_eq!(std::mem::align_of::<LookupConstants>(), 16);
    }
}
