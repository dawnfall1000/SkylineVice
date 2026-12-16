use crate::display::{WindowMode, window_mode};
use crate::renderer_context::mode_zero::ModeZeroWorkerPool;
use crate::renderer_context::{Extent, Viewport, WorkerContextKey};
use crate::renderer_output::{RendererOutput, WindowStyle, create_output};
use crate::renderer_resources::{
    create_startup_frame_commands, create_zero_camera_constants, upload_startup_atlas,
};
use crate::startup_bink::{
    BinkEffect, BinkPassViews, VERTEX_RECIPE_DESTINATION, VERTEX_RECIPE_WORDS,
};
use crate::startup_default_clear::DefaultClearRecipes;
use crate::startup_default_tail::{
    DefaultTail, PublishedDefaultTextures, RecipeRegistration, TAIL_TEXTURE_SOURCES,
    TailTextureShape,
};
use crate::startup_effect_db::{MountedMember, decode_mode_zero, name_hash};
use crate::startup_effect_readiness::{EffectReadiness, PassStages};
use crate::startup_effect_semantics::{CLASS_LIMITS, SemanticId, prepare_effect_semantics};
use crate::startup_frame_commands::{FrameCommands, FrameGeneration, RecordingFrame};
use sv_frame::worker_recording::NextFrame;
use crate::startup_frame_end_timing::{NoPairTimerState, TickScale, calculate_worker_interval};
use crate::startup_frame_output::PresentResult;
use crate::startup_im_resources::{
    IM_POSITION_RECIPE, IM_PRECEDING_RECIPES, ImStartupResources, ImVertexRecipe,
};
use crate::startup_input::StartupDesktop;
use sv_input::InputOwner;
use crate::startup_post_default_roots::{PostDefaultRoot, PostDefaultRoots};
use crate::startup_regular_pass::{RegularColorClear, RegularPassSelection, SelectedRegularTarget};
use crate::startup_scene_mips::{SceneMipChain, SceneMipShape};
use crate::startup_targets::startup_regular_targets::{
    RegularTargetPreparation, RegularTargetSite, adopt_regular_target_record, prepare_regular_target,
};
use crate::startup_targets::{
    AuxiliaryTargets, PackedSceneTarget, PrimaryOutputTarget, SceneAttachment, SceneColorTarget,
    SceneTargetBatch, StartupClear, TitleAttachmentDesc,
};
use crate::vk_buffers::OwnedBuffer;
use crate::vk_device::{
    check_clear_configuration_formats, reserve_startup_ranges, with_startup_device,
};
use anyhow::{Context, Result, bail, ensure};
use ash::vk::{self, Handle};
use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::startup_archive_mount::{
    ARCHIVE_STARTUP, AnimImgFilterBindings, ArchiveStartup, AuxiliaryStartup, DefaultViewId,
    IM_POST_PRESENT_SEMANTICS, IM_POST_PRESENT_TECHNIQUES, ImPostPresentBindings,
    StartupDefaultTail, StartupEffects, StartupIm,
};
use crate::startup_archive_stream::MountedStartupMember;
use crate::startup_guard_log::{effect_bridge, effect_bridge_result, trace_renderer_frame};
use crate::startup_output_state::{
    APP_OUTPUT_READY, APP_OUTPUT_REQUEST, AppOutputFacts, AppOutputRequest, OUTPUT_READY,
    OUTPUT_REQUEST, OutputConfig, REGULAR_CONTEXT_KEY, REGULAR_CONTEXT_POOL, Request, SharedOutput,
};
use crate::startup_scene_registry::{
    PACKED_SCENE, PackedVtables, PublishedPackedScene, PublishedSceneAttachment, PublishedSceneColor,
    PublishedSceneDimensions, PublishedSceneStorage, PublishedSceneTarget, REGULAR_TARGETS, SCENE_ATTACHMENTS, SCENE_COLOR,
    SCENE_DIMENSION_BYTES, SCENE_DIMENSIONS, SCENE_MIPS, SCENE_RW_MIPS, SCENE_STORAGE,
    SCENE_TARGETS, SceneColorPublication, scene_extent,
};

#[cfg(test)]
use crate::startup_fixed_state_presets::DepthOnlyState;
use crate::startup_fixed_state_presets::{
    BlendEquation, BlendPreset, ChannelWrites, ClearConfiguration,
    RETAIL_DEPTH_ONLY_DEFAULTS, RETAIL_RASTER_DEFAULTS, SamplerPreset,
    StartupClearConfigurations, StartupColorState, StartupFixedDefaults, StartupSamplerAndBlend,
    StartupUnlitDraw, clear_color_slots, intern_startup_color,
};
use crate::startup_title_memory::{
    ReadTitleTick, SampleTitleTick, app_title_mode, read_camera_float,
    read_title_memory, regular_frame_admitted, title_path,
};
use crate::startup_worker_context::{
    AtlasState, CameraStep, FontState, PostDefaultContext, StartupCamera, StartupCameraBindings,
    StartupFirstFrame, StartupFrameConstants, StartupFrameRoots, StartupFrameTimer, StartupText,
    StartupWorkerBlend, StartupWorkerDefaults, TextTechnique, WORKER_CONTEXT,
};

#[path = "abi/startup_regular_finish_facade.rs"]
pub(crate) mod startup_regular_finish;
use startup_regular_finish::frame_end_deferred::{
    DeferredReleases, promote_render_configurations, stamp_ring_is_native,
};
// Primitive agcdirect: wrapper fence export + regular-frame rate change
// (target/handoff-prim-agcdirect.md). Child of startup_output for WORKER_CONTEXT.
#[path = "abi/startup_frame_agcdirect_shim.rs"]
mod startup_prim_agcdirect;
#[path = "abi/startup_default_cells_host.rs"]
pub(crate) mod default_cells;
#[path = "abi/startup_arena_regular_composition.rs"]
pub(crate) mod startup_arena_regular_composition;
#[path = "abi/startup_world_composition.rs"]
pub(crate) mod startup_world_composition;
#[path = "abi/startup_app_listeners.rs"]
pub(crate) mod startup_app_listeners;
#[path = "abi/startup_legacy_descriptor_pools.rs"]
pub(crate) mod startup_legacy_descriptor_pools;
#[path = "ui/startup_regular_ui.rs"]
pub(crate) mod startup_regular_ui;
// r436: alternate-output callback 05308C40 owner (S8 cuts K1..K9, selection probes).
#[path = "ui/startup_alternate_output.rs"]
pub(crate) mod startup_alternate_output;
#[path = "sched/startup_regular_camera.rs"]
pub(crate) mod startup_regular_camera;
#[path = "abi/startup_regular_context_constants_facade.rs"]
pub(crate) mod startup_regular_context_constants;
#[path = "sched/startup_row180_post_weather.rs"]
pub(crate) mod startup_row180_post_weather;
#[path = "sched/startup_row180_p2_c11_cont.rs"]
pub(crate) mod startup_row180_p2_c11_cont;
#[path = "sched/startup_row180_p4_alias_model.rs"]
pub(crate) mod startup_row180_p4_alias_model;
#[path = "post/startup_transient_transition.rs"]
pub(crate) mod startup_transient_transition;
#[allow(dead_code)] // Installed with the mixed postfx bank's native producers.
#[path = "post/startup_output/startup_transient_postfx.rs"]
pub(crate) mod startup_transient_postfx;
#[path = "post/startup_full_im_views.rs"]
pub(crate) mod startup_full_im_views;
#[path = "sched/startup_map_warmup.rs"]
mod startup_map_warmup;
#[path = "post/startup_lod_lights_effect.rs"]
pub(crate) mod startup_lod_lights_effect;
#[path = "post/startup_lod_lights_configs.rs"]
pub(crate) mod startup_lod_lights_configs;
#[path = "sched/startup_trail_intersect.rs"]
mod startup_trail_intersect;
#[path = "effects/startup_output/startup_trail_geometry.rs"]
pub(crate) mod startup_trail_geometry;
#[path = "sched/startup_output/startup_row180_geometry.rs"]
pub(crate) mod startup_row180_geometry;
#[path = "post/startup_indirect_lighting.rs"]
mod startup_indirect_lighting;
#[path = "post/startup_indirect_lighting_resources.rs"]
mod startup_indirect_lighting_resources;
#[path = "sched/startup_pending181_mirror.rs"]
mod startup_pending181_mirror;
#[path = "sched/startup_particle_effects.rs"]
mod startup_particle_effects;
pub(crate) use startup_particle_effects::skylinevice_startup_particle_effects_native;
#[allow(dead_code)] // The particle draw consumes the table on its native path.
#[path = "effects/startup_particle_ordinals.rs"]
pub(crate) mod startup_particle_ordinals;
#[path = "sched/startup_map_warmup_selection.rs"]
mod startup_map_warmup_selection;
#[path = "post/startup_qr_effect.rs"]
mod startup_qr_effect;
pub(crate) use startup_qr_effect::skylinevice_startup_qr_effect_native;
#[path = "post/startup_blur_effect.rs"]
pub(crate) mod startup_blur_effect;
#[path = "post/startup_postfx_lut.rs"]
pub(crate) mod startup_postfx_lut;
#[path = "post/startup_decoration_effect.rs"]
pub(crate) mod startup_decoration_effect;
#[path = "post/startup_decoration_configs.rs"]
mod startup_decoration_configs;
#[path = "post/startup_silhouettelayer.rs"]
mod startup_silhouettelayer;
#[path = "post/startup_postfx_lut_configs.rs"]
mod startup_postfx_lut_configs;
#[path = "post/startup_output/startup_postfx_lut_bake.rs"]
mod startup_postfx_lut_bake;
#[path = "post/startup_output/startup_job_footage.rs"]
mod startup_job_footage;
#[path = "post/startup_output/startup_alpha_resolve.rs"]
pub(crate) mod startup_alpha_resolve;
#[path = "post/startup_job_footage_sweep.rs"]
mod startup_job_footage_sweep;
#[path = "post/startup_distant_objects.rs"]
pub(crate) mod startup_distant_objects;
#[path = "post/startup_txd_im_recipes.rs"]
pub(crate) mod startup_txd_im_recipes;
#[path = "post/startup_type1_im.rs"]
pub(crate) mod startup_type1_im;
#[path = "sched/startup_row180_late_effects.rs"]
pub(crate) mod startup_row180_late_effects;
#[path = "sched/startup_row180_vehicle_effects.rs"]
mod startup_row180_vehicle_effects;
#[path = "post/startup_blur_recipes.rs"]
mod startup_blur_recipes;
#[path = "post/startup_blurred_edges_configurations.rs"]
pub(crate) mod startup_blurred_edges_configurations;
#[path = "post/startup_output/startup_telescopic_sight.rs"]
mod startup_telescopic_sight;
#[path = "post/startup_local_exposure.rs"]
pub(crate) mod startup_local_exposure;
#[path = "post/startup_bilateral_grid.rs"]
pub(crate) mod startup_bilateral_grid;
#[path = "post/startup_mosaic.rs"]
mod startup_mosaic;
#[path = "post/startup_heat_haze.rs"]
mod startup_heat_haze;
#[path = "post/startup_avg_luminance.rs"]
mod startup_avg_luminance;
#[path = "sched/startup_row180_binning.rs"]
mod startup_row180_binning;
#[path = "sched/startup_row180_rope.rs"]
mod startup_row180_rope;
#[path = "sched/startup_row180_effects.rs"]
pub(crate) mod startup_row180_effects;
#[path = "post/startup_deferred_gbuffer_fill.rs"]
pub(crate) mod startup_deferred_gbuffer_fill;
#[path = "sched/startup_row180_hair_graph.rs"]
pub(crate) mod startup_row180_hair_graph;
#[path = "sched/startup_row180_tailB.rs"]
pub(crate) mod startup_row180_tailB;
#[path = "sched/startup_row180_next.rs"]
pub(crate) mod startup_row180_next;
#[path = "sched/startup_row180_next2.rs"]
pub(crate) mod startup_row180_next2;
#[path = "sched/startup_row180_recipe_effects.rs"]
pub(crate) mod startup_row180_recipe_effects;
#[path = "sched/startup_row180_passtables.rs"]
pub(crate) mod startup_row180_passtables;
#[path = "sched/startup_technique_bootstrap.rs"]
mod startup_technique_bootstrap;
#[path = "sched/startup_row180_p3_bind.rs"]
mod startup_row180_p3_bind;
pub(crate) use sv_effects::startup_effect_registry;
#[path = "effects/startup_effect_params.rs"]
pub(crate) mod startup_effect_params;
#[path = "effects/startup_shader_instance.rs"]
pub(crate) mod startup_shader_instance;
#[path = "sched/startup_row180_tail.rs"]
pub(crate) mod startup_row180_tail;
#[path = "abi/startup_unlit_publication.rs"]
mod startup_unlit_publication;
#[path = "sched/startup_row180_weathering.rs"]
pub(crate) mod startup_row180_weathering;
#[path = "sched/startup_row180_weathering2.rs"]
pub(crate) mod startup_row180_weathering2;
#[path = "sched/startup_row180_weathering3.rs"]
pub(crate) mod startup_row180_weathering3;
#[path = "sched/startup_row180_late_im.rs"]
pub(crate) mod startup_row180_late_im;
#[path = "sched/startup_row180_intern_alt.rs"]
pub(crate) mod startup_row180_intern_alt;
#[path = "sched/startup_row180_billboard_readers.rs"]
pub(crate) mod startup_row180_billboard_readers;
#[path = "sched/startup_row180_hair_recipes.rs"]
mod startup_row180_hair_recipes;
#[path = "sched/startup_bvh_skinning.rs"]
pub(crate) mod startup_bvh_skinning;
#[path = "effects/startup_ped_effect_metadata.rs"]
mod startup_ped_effect_metadata;
#[path = "sched/startup_row180_bvh_callbacks.rs"]
mod startup_row180_bvh_callbacks;
#[path = "post/startup_lens_flares.rs"]
mod startup_lens_flares;
#[path = "post/startup_motion_blur.rs"]
pub(crate) mod startup_motion_blur;
#[path = "ui/startup_bink_script_effect.rs"]
pub(crate) mod startup_bink_script_effect;
use startup_bink_script_effect::{BinkScriptEffect, BinkScriptOutputFormats};
pub(crate) use sv_effects::startup_full_effects;
#[path = "abi/startup_full_effect_mount.rs"]
pub(crate) mod startup_full_effect_mount;
#[path = "sched/startup_effect_producers_slots.rs"]
pub(crate) mod startup_effect_producers_slots;
#[path = "abi/startup_row180_effect_hooks.rs"]
pub(crate) mod startup_row180_effect_hooks;
#[path = "post/startup_ptx_prerender.rs"]
pub(crate) mod startup_ptx_prerender;
#[path = "post/startup_taa_utilities.rs"]
mod startup_taa_utilities;
#[path = "post/startup_output/startup_transient_b2_b5.rs"]
pub(crate) mod startup_transient_b2_b5;
#[path = "post/startup_nested_display_bank.rs"]
pub(crate) mod startup_nested_display_bank;
#[path = "abi/startup_nested_display_buffers_facade.rs"]
pub(crate) mod startup_nested_display_buffers;
#[path = "abi/startup_nested_display_grid_buffers_facade.rs"]
pub(crate) mod startup_nested_display_grid_buffers;
#[path = "post/startup_nested_display_dimensions.rs"]
pub(crate) mod startup_nested_display_dimensions;
#[path = "sched/startup_row179_recipe_states.rs"]
pub(crate) mod startup_row179_recipe_states;
























pub(crate) use crate::startup_post_services::startup_color_state_from_recipe;

fn intern_vertex_recipe(entries: &mut Vec<&'static [u32]>, words: &'static [u32]) -> usize {
    if let Some(slot) = entries.iter().position(|stored| *stored == words) {
        slot
    } else {
        let slot = entries.len();
        entries.push(words);
        slot
    }
}

pub(crate) fn with_effect_owner<T>(
    work: impl FnOnce(&mut ArchiveStartup, WorkerContextKey) -> Result<T>,
) -> Result<T> {
    let key = WORKER_CONTEXT.with_borrow(|context| -> Result<_> {
        let (key, _) = context.binding.context("missing renderer context")?;
        context.slot.cpu_state(key)?;
        Ok(key)
    })?;
    let mut archive = ARCHIVE_STARTUP
        .lock()
        .map_err(|_| anyhow::anyhow!("archive owner lock poisoned"))?;
    let archive = archive.as_mut().context("missing native archive bank")?;
    ensure!(
        archive.worker == std::thread::current().id(),
        "FXDB owner changed thread"
    );
    work(archive, key)
}




/// # Safety
/// The image is the guarded title PE after its CPU context table transform.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_finish_post_default_context(image: *mut u8) -> bool {
    effect_bridge("post-default context", || {
        unsafe { PostDefaultRoots::initialize_padding(image.addr()) }?;
        with_effect_owner(|archive, owner| {
            let effects = archive
                .composition.effects
                .as_ref()
                .context("missing FXDB CPU interfaces")?;
            ensure!(
                effects.renderer == owner,
                "post-default renderer changed"
            );
            let size = effects
                .semantics
                .rich_size(3, 0x0afc_9dfb)
                .context("missing rich camera constant metadata")?;
            let count = u32::from(size >> 4);
            ensure!(
                (1..=8).contains(&count),
                "unsupported camera constant reflection size {size:#x}"
            );
            let reflected = unsafe { image.add((sv_core::sym!("OutputSkylineviceFinishPostDefaultContextImageOperand1") + 0x10000)).cast::<u32>() };
            ensure!(
                unsafe { reflected.read_unaligned() } == 1,
                "unexpected reflected-count seed"
            );
            WORKER_CONTEXT.with_borrow_mut(|context| {
                ensure!(context.post_default.is_none(), "post-default context already published");
                let state = PostDefaultContext {
                    reflected_vec4_count: count,
                    bindings_dirty: true,
                };
                // This is the original CPU vector-count publication. The camera
                // binding callback and its guest resource fields remain guarded.
                unsafe { reflected.write_unaligned(state.reflected_vec4_count) };
                eprintln!("SkylineVice finalized post-default context for {owner:?}: class-3 camera reflection {size:#x} bytes, {} vec4, bindings dirty {}",
                    state.reflected_vec4_count, state.bindings_dirty);
                context.post_default = Some(state);
                Ok(())
            })
        })
    })
}

/// # Safety
/// The image is the guarded title image on the current startup worker.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_default_tail(image: *const u8) -> bool {
    effect_bridge("default tail", || {
        // r209: the backing cells hold the title's own records (stock 01BC7E10 + stores); only
        // the tail's consumer cells, which this owner writes, must still be cold.
        for request in TAIL_TEXTURE_SOURCES {
            let consumer = image.wrapping_add(request.consumer_global as usize + 0x10000);
            let consumer = if request.shape == TailTextureShape::D1 {
                unsafe { consumer.cast::<u64>().read_unaligned() }
            } else {
                u64::from(unsafe { consumer.cast::<u32>().read_unaligned() })
            };
            ensure!(
                consumer == 0,
                "noncold default tail view identity at ELF {:#x}",
                request.consumer_global
            );
        }
        with_effect_owner(|archive, owner| {
            ensure!(
                archive.composition.default_tail.is_none(),
                "default tail already published"
            );
            let effects = archive
                .composition.effects
                .as_ref()
                .context("missing FXDB CPU interfaces")?;
            let im = archive.composition.im.as_mut().context("missing im owner")?;
            ensure!(
                effects.renderer == owner
                    && archive
                        .composition.auxiliary
                        .as_ref()
                        .is_some_and(|auxiliary| auxiliary.targets.is_some()),
                "missing completed renderer or attachment owners"
            );
            // r209: each tail view names the default kind whose engine cell holds a registry
            // record (stock 01BC7E10 through the texture-family owner).
            let textures = PublishedDefaultTextures::from_owner(|request| {
                let kind = default_cells::DefaultKind::from_cell(request.backing_global as usize)?;
                let default = default_cells::resolve_default(image as usize, kind)?;
                (default.sampled_view() != vk::ImageView::null()).then_some(DefaultViewId {
                    renderer: owner,
                    slot: kind.index(),
                })
            })?;
            let prepared = DefaultTail::prepare(&effects.readiness, &effects.semantics, textures)?;
            ensure!(
                prepared.effect_ordinal == im.ordinal,
                "default tail im owner mismatch"
            );
            im.recipes
                .try_reserve(5)
                .context("reserve default-tail vertex recipes")?;
            let mut vertex_slots = [(0, 0); 5];
            let mut count = 0;
            let color_slot = WORKER_CONTEXT.with_borrow_mut(|context| -> Result<_> {
                let cache = &mut context
                    .sampler_and_blend
                    .as_mut()
                    .context("missing renderer color cache")?
                    .default_colors;
                cache
                    .try_reserve(1)
                    .context("reserve default-tail color recipe")?;
                let mut color_slot = 0;
                for registration in prepared.registrations() {
                    match registration {
                        RecipeRegistration::Vertex { destination, key } => {
                            vertex_slots[count] = (
                                destination,
                                intern_vertex_recipe(&mut im.recipes, key.words),
                            );
                            count += 1;
                        }
                        RecipeRegistration::RetainedColor(recipe) => {
                            color_slot = intern_startup_color(cache, startup_color_state_from_recipe(recipe));
                        }
                    }
                }
                Ok(color_slot)
            })?;
            let mipmap = &prepared.mipmap;
            let view_slots = TAIL_TEXTURE_SOURCES.map(|request| {
                prepared
                    .textures
                    .view(request.consumer_global)
                    .map(|id| id.slot)
            });
            eprintln!(
                "SkylineVice published native default tail on {owner:?}: view slots {view_slots:?}, mipmap passes {:?}, semantic IDs {:04x?}, parameter span {:#x} and texel-step offset {:?}; vertex slots {vertex_slots:?}, color slot {color_slot}",
                mipmap.techniques.each_ref().map(|link| link.pass),
                mipmap.semantics.each_ref().map(|link| link.id.value()),
                mipmap.parent_value,
                mipmap.texel_step_offset
            );
            archive.composition.default_tail = Some(StartupDefaultTail {
                prepared,
                vertex_slots,
                color_slot,
                early_im_published: false,
            });
            Ok(())
        })?;
        // 01BC4671 has published the one-scalar source. Register the
        // comparison plane before either regular or early-job frame begin
        // drains first-use clears. Mesh reads only acquire this generation.
        sv_prim::startup_prim_texfamily::prepare_default_one_depth(image as usize)
            .context("publish one-scalar comparison plane")?;
        // Stock 01BC4DA3..4E50 publications from the cells' registry records.
        let pairs = TAIL_TEXTURE_SOURCES.map(|request| {
            (
                request.backing_global,
                request.consumer_global,
                request.shape == TailTextureShape::D1,
            )
        });
        let written =
            unsafe { sv_prim::startup_default_cells::publish_tail_consumers(image as usize, &pairs)? };
        eprintln!("SkylineVice published {written}/7 default tail consumer cells from the engine default records");
        Ok(())
    })
}

/// # Safety
/// The image is the guarded title image on the current startup worker.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_early_im(image: *const u8) -> bool {
    effect_bridge("early im", || {
        ensure!(
            unsafe {
                image
                    .add(sv_core::sym!("RetailEarlyImEffectOwner") + 0x10000)
                    .cast::<u64>()
                    .read_unaligned()
            } == 0,
            "noncold early im guest owner"
        );
        let (key, readiness, early) = with_effect_owner(|archive, owner| {
            let effects = archive.composition.effects.as_ref().context("missing early im readiness")?;
            ensure!(effects.renderer == owner, "early im effect owner changed");
            let im = archive.composition.im.as_ref().context("missing im owner")?;
            let tail = archive
                .composition.default_tail
                .as_ref()
                .context("missing default tail")?;
            ensure!(!tail.early_im_published, "early im already published");
            let prepared = &tail.prepared;
            let early = &prepared.early_im;
            ensure!(
                early.effect_ordinal == im.ordinal
                    && early
                        .techniques
                        .each_ref()
                        .map(|link| (link.technique, link.pass))
                        == im.techniques,
                "early im lost its existing effect/pass identities"
            );
            ensure!(
                prepared
                    .textures
                    .view(sv_core::sym!("RetailWhite2dDefaultViewIndex") as u32)
                    .is_some_and(|id| id.renderer == owner),
                "early im default view belongs to another renderer"
            );
            WORKER_CONTEXT.with_borrow(|context| -> Result<()> {
                let cache = &context
                    .sampler_and_blend
                    .as_ref()
                    .context("missing renderer color cache")?
                    .default_colors;
                ensure!(
                    cache.get(tail.color_slot).is_some()
                        && tail
                            .vertex_slots
                            .iter()
                            .all(|(_, slot)| im.recipes.get(*slot).is_some()),
                    "early im recipe identities unavailable"
                );
                Ok(())
            })?;
            Ok((owner, Arc::clone(&effects.readiness), early.clone()))
        })?;
        let output = WORKER_CONTEXT.with_borrow(|context| context.primary_output.clone());
        match output {
            // No archive, renderer-pool, or frame lock during Vulkan pipeline creation.
            Some(output) => output
                .lock()
                .ok()
                .context("early im output lock poisoned")?
                .prebuild_composition(&readiness, &early)?,
            // Stock order publishes early im before the app primary extent creates the output;
            // the prebuild runs there, before any frame records.
            None => WORKER_CONTEXT.with_borrow_mut(|context| {
                context.pending_composition = Some((Arc::clone(&readiness), early.clone()));
            }),
        }
        with_effect_owner(|archive, owner| {
            let tail = archive.composition.default_tail.as_mut().context("missing default tail")?;
            ensure!(key == owner && !tail.early_im_published && tail.prepared.early_im == early,
                "early im publication changed during prebuild");
            eprintln!(
                "SkylineVice published native early im on {owner:?}: effect {}, technique/pass {:?}, semantics {:04x?}",
                early.effect_ordinal,
                early.techniques.each_ref().map(|link| (link.technique, link.pass)),
                early.semantics.map(|id| id.map_or(0, SemanticId::value))
            );
            tail.early_im_published = true;
            Ok(())
        })
    })
}

/// # Safety
/// The image is the guarded title image on the current startup worker.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_im_startup(image: *const u8) -> bool {
    effect_bridge("im startup", || {
        ensure!(
            unsafe {
                image
                    .add(sv_core::sym!("RetailFxdbCompletionReady") + 0x10000)
                    .read()
            } == 1,
            "FXDB CPU owner is not ready"
        );
        for (rva, label) in [
            (
                sv_core::sym!("RetailImOptionalContextImage") + 0x10000,
                "optional image binding",
            ),
            (
                sv_core::sym!("StartupImEffectOwner") + 0x10000,
                "effect owner",
            ),
            (
                sv_core::sym!("StartupImPredecessorColdAggregate") + 0x10000,
                "position buffer",
            ),
            (
                sv_core::sym!("RetailImPositionRecipeIdentity") + 0x10000,
                "position recipe",
            ),
        ] {
            ensure!(
                unsafe { image.add(rva).cast::<u64>().read_unaligned() } == 0,
                "noncold im {label}"
            );
        }
        with_effect_owner(|archive, key| {
            ensure!(archive.composition.im.is_none(), "im owner already published");
            let effects = archive
                .composition.effects
                .as_ref()
                .context("missing FXDB CPU interfaces")?;
            ensure!(effects.renderer == key, "FXDB belongs to another renderer");
            let im = effects
                .readiness
                .effect("im")
                .context("missing im effect")?;
            ensure!(
                im.ordinal == effects.semantics.im.ordinal,
                "im effect identity changed"
            );
            let semantic = effects
                .semantics
                .lookup(0, 0x2124_69a4)
                .context("missing im image-binding semantic")?;
            let mut techniques = [(0, 0); 2];
            for (identity, name) in techniques
                .iter_mut()
                .zip(["default_pos_cpv", "default_pos_cpv_tex"])
            {
                let technique = effects
                    .readiness
                    .technique(im, name)
                    .with_context(|| format!("missing im technique {name}"))?;
                let pass = im
                    .pass(technique.ordinal, 0)
                    .with_context(|| format!("missing im pass for {name}"))?;
                let PassStages::Graphics {
                    vertex,
                    fragment: Some(fragment),
                    ..
                } = &pass.stages
                else {
                    anyhow::bail!("im technique {name} is missing its graphics interface");
                };
                for id in [*vertex, *fragment] {
                    ensure!(
                        effects
                            .readiness
                            .stage(id)
                            .and_then(|stage| stage.program.as_ref())
                            .is_some(),
                        "im technique {name} references an absent stage"
                    );
                }
                *identity = (technique.ordinal, pass.ordinal);
            }
            let mut recipes = Vec::new();
            let keys: [ImVertexRecipe; 10] = std::array::from_fn(|index| {
                IM_PRECEDING_RECIPES
                    .get(index)
                    .copied()
                    .unwrap_or(IM_POSITION_RECIPE)
            });
            let recipe_slots = keys.map(|key| intern_vertex_recipe(&mut recipes, key.words()));
            let resources = with_startup_device(|instance, physical, device| {
                // The startup owner is process-lived, as is the renderer device.
                unsafe { ImStartupResources::create(instance, physical, device) }
            })?;
            let stream = resources.position_stream();
            eprintln!(
                "SkylineVice published native im on {key:?}: effect {}, semantic {:04x}, cold image binding, techniques/pass {techniques:?}, recipe slots {recipe_slots:?}, {:?} [{}, +{}), {} records x {} in {:?}, key {:08x?}",
                im.ordinal,
                semantic.value(),
                stream.buffer,
                stream.offset,
                stream.size,
                stream.count,
                stream.stride,
                stream.format,
                stream.recipe.words(),
            );
            archive.composition.im = Some(StartupIm {
                ordinal: im.ordinal,
                semantic,
                techniques,
                resources,
                recipes,
                recipe_slots,
                post_present: None,
                full_views: None,
                txd_recipes: None,
                type1_recipes: None,
            });
            Ok(())
        })
    })
}

/// Replaces the worker's post-present effect registration consumer. The stock
/// draw and dispatch consumers still require native lowering using these bindings.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_bind_post_present_im() -> bool {
    effect_bridge("post-present im", || {
        with_effect_owner(|archive, key| {
            let effects = archive.composition.effects.as_ref().context("missing mounted FXDB")?;
            let startup_im = archive.composition.im.as_mut().context("missing startup im owner")?;
            ensure!(effects.renderer == key, "FXDB belongs to another renderer");
            let im = effects
                .readiness
                .effect("im")
                .context("You must register 'im'")?;
            ensure!(
                im.ordinal == startup_im.ordinal && im.ordinal == effects.semantics.im.ordinal,
                "post-present im does not match the startup effect"
            );
            ensure!(startup_im.post_present.is_none(), "post-present im already bound");

            let bytes = effects.readiness.catalog().bytes();
            let technique_hashes: Vec<_> = im
                .techniques
                .iter()
                .map(|technique| name_hash(&bytes[technique.name.clone()]))
                .collect();
            let bindings = ImPostPresentBindings {
                techniques: IM_POST_PRESENT_TECHNIQUES.map(|hash| {
                    technique_hashes.iter().position(|&candidate| candidate == hash)
                }),
                semantics: IM_POST_PRESENT_SEMANTICS
                    .map(|(class, hash)| effects.semantics.lookup(class, hash)),
            };
            ensure!(
                bindings.semantics[0] == Some(startup_im.semantic),
                "post-present im image semantic changed"
            );
            eprintln!(
                "SkylineVice bound post-present im effect {}: technique selectors {:?}, semantic IDs {:04x?}",
                im.ordinal,
                bindings.techniques.map(|index| index.map_or(0xff, |index| index as u8)),
                bindings.semantics.map(|id| id.map_or(0, SemanticId::value)),
            );
            startup_im.post_present = Some(bindings);
            Ok(())
        })
    })
}

/// # Safety
/// The image is the guarded title image on the current startup worker.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_register_post_semaphore_colors(image: *mut u8) -> bool {
    effect_bridge("post-semaphore color states", || {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let cache = &mut context
                .sampler_and_blend
                .as_mut()
                .context("missing renderer color cache")?
                .default_colors;
            cache
                .try_reserve(2)
                .context("reserve post-semaphore colors")?;
            let add = |dst| BlendEquation {
                src: vk::BlendFactor::ONE,
                dst,
                op: vk::BlendOp::ADD,
            };
            // ELF 03E0DE11 and 03E0DE31 use independent targets and write
            // RGBA only on slot zero. The first recipe uses a second export.
            let state = |color, alpha| {
                let mut blends = [None; 8];
                blends[0] = Some(BlendPreset { color, alpha });
                StartupColorState {
                    independent_targets: true,
                    blends,
                    masks: [0xf, 0, 0, 0, 0, 0, 0, 0],
                }
            };
            let first = intern_startup_color(cache, state(
                add(vk::BlendFactor::SRC1_COLOR),
                add(vk::BlendFactor::SRC1_ALPHA),
            ));
            let second = intern_startup_color(cache, state(
                add(vk::BlendFactor::ONE),
                add(vk::BlendFactor::ONE),
            ));
            let id = u16::try_from(first).context("startup color slot exceeds u16")?;
            ensure!(id != u16::MAX, "startup color slot is reserved");
            // Only the first registration publishes an ID to the engine.
            unsafe { image.add((sv_core::sym!("OutputSkylineviceRegisterPostSemaphoreColorsImageOperand2") + 0x10000)).cast::<u16>().write_unaligned(id) };
            eprintln!("SkylineVice registered post-semaphore color slots {first} and {second}");
            Ok(())
        })
    })
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_bind_startup_unlit_draw() -> bool {
    effect_bridge("startup unlit draw states", || {
        with_effect_owner(|archive, owner| {
            let effects = archive.composition.effects.as_ref().context("missing mounted FXDB")?;
            ensure!(effects.renderer == owner, "FXDB belongs to another renderer");
            let im = effects
                .readiness
                .effect("im")
                .context("You must register 'im'")?;
            let bytes = effects.readiness.catalog().bytes();
            let technique = im.techniques.iter().position(|technique| {
                name_hash(&bytes[technique.name.clone()]) == 0x8e1e_ca88
            });
            WORKER_CONTEXT.with_borrow_mut(|context| {
                let state = context
                    .sampler_and_blend
                    .as_mut()
                    .context("missing renderer color cache")?;
                ensure!(state.unlit_draw.is_none(), "startup unlit draw is already bound");
                state.default_colors.try_reserve(1).context("reserve unlit draw color state")?;
                // ELF 02F36C19, 02F36C53, 02F36CA4, and 02F36CB9.
                let color = intern_startup_color(&mut state.default_colors, StartupColorState {
                    independent_targets: false,
                    blends: [None; 8],
                    masks: [0, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf, 0xf],
                });
                let unlit = StartupUnlitDraw {
                    raster: RETAIL_RASTER_DEFAULTS[1],
                    depth: RETAIL_DEPTH_ONLY_DEFAULTS[2],
                    color,
                    technique,
                };
                eprintln!(
                    "SkylineVice bound startup unlit draw for im {}: {:?}, {:?}, color slot {}, selector {:02x}",
                    im.ordinal, unlit.raster, unlit.depth, unlit.color,
                    unlit.technique.map_or(0xff, |index| index as u8),
                );
                state.unlit_draw = Some(unlit);
                Ok(())
            })
        })
    })
}

/// # Safety
/// The object is the live startup record prepared by ELF 03866610.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_startup_record_samplers(object: *mut u8) -> bool {
    effect_bridge("startup record samplers", || {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let state = context
                .sampler_and_blend
                .as_mut()
                .context("missing renderer sampler cache")?;
            state
                .record_samplers
                .try_reserve(6)
                .context("reserve startup record samplers")?;
            let mut ids = [0; 6];
            // ELF 038667BF..03866936 publishes nearest and linear variants
            // for each address triple. All six use transparent black at the border.
            use vk::SamplerAddressMode as Address;
            let address_modes = [
                [Address::REPEAT, Address::REPEAT, Address::CLAMP_TO_BORDER],
                [Address::CLAMP_TO_BORDER; 3],
                [
                    Address::MIRRORED_REPEAT,
                    Address::MIRRORED_REPEAT,
                    Address::CLAMP_TO_BORDER,
                ],
            ];
            for (index, address) in address_modes.into_iter().enumerate() {
                for (variant, (filter, mipmap)) in [
                    (vk::Filter::NEAREST, vk::SamplerMipmapMode::NEAREST),
                    (vk::Filter::LINEAR, vk::SamplerMipmapMode::LINEAR),
                ]
                .into_iter()
                .enumerate()
                {
                    let sampler = SamplerPreset {
                        address,
                        filter,
                        mipmap,
                        ..state.sampler
                    };
                    let slot = state
                        .record_samplers
                        .iter()
                        .position(|entry| *entry == sampler)
                        .unwrap_or_else(|| {
                            let slot = state.record_samplers.len();
                            state.record_samplers.push(sampler);
                            slot
                        });
                    ids[2 * index + variant] = u32::try_from(slot).context("sampler slot exceeds u32")?;
                }
            }
            for (offset, id) in [0x1e8, 0x1f4, 0x1ec, 0x1f8, 0x1f0, 0x1fc].into_iter().zip(ids) {
                unsafe { object.add(offset).cast::<u32>().write_unaligned(id) };
            }
            eprintln!("SkylineVice published startup record sampler slots {ids:?}");
            Ok(())
        })
    })
}

fn camera_semantic_rva() -> usize {
    sv_core::sym!("CameraConstantSemanticId") + 0x10000
}

/// # Safety
/// The camera semantic cell must be writable for two bytes.
unsafe fn publish_auxiliary_camera_semantic(cell: *mut u8, ids: [u16; 4]) {
    // 01BC418F publishes the class 3 lookup for 0x0AFC9DFB to camera reset and update.
    unsafe { cell.cast::<u16>().write_unaligned(ids[3]) };
}

/// # Safety
/// The image is the guarded title image on the current startup worker with a writable camera ID.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_auxiliary_inputs(image: *const u8) -> bool {
    effect_bridge("auxiliary inputs", || {
        ensure!(
            unsafe {
                image
                    .add(sv_core::sym!("RetailFxdbCompletionReady") + 0x10000)
                    .read()
            } == 1,
            "FXDB CPU owner is not ready"
        );
        with_effect_owner(|archive, key| {
            ensure!(
                archive.composition.auxiliary.is_none(),
                "auxiliary inputs already prepared"
            );
            let effects = archive
                .composition.effects
                .as_ref()
                .context("missing FXDB CPU interfaces")?;
            let im = archive.composition.im.as_ref().context("missing im resource owner")?;
            ensure!(effects.renderer == key, "FXDB belongs to another renderer");
            ensure!(
                (im.ordinal, im.semantic)
                    == (effects.semantics.im.ordinal, effects.semantics.im.semantic),
                "im does not match the active effect"
            );
            let stream = im.resources.position_stream();
            ensure!(
                stream.buffer != vk::Buffer::null()
                    && im.recipes[im.recipe_slots[9]] == stream.recipe.words(),
                "missing im position binding"
            );
            let ids = effects.semantics.auxiliary;
            let values = ids.map(SemanticId::value);
            let camera_cell = unsafe { image.cast_mut().add(camera_semantic_rva()) };
            unsafe { publish_auxiliary_camera_semantic(camera_cell, values) };
            archive.composition.auxiliary = Some(AuxiliaryStartup {
                semantics: ids,
                sample_mode: None,
                color: None,
                targets: None,
            });
            eprintln!(
                "SkylineVice retained native auxiliary semantic inputs {:04x?} after im passes {:?}",
                values,
                im.techniques
            );
            Ok(())
        })
    })
}

/// # Safety
/// The image is the guarded title image on the current startup worker.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_select_auxiliary_samples(image: *const u8) -> u8 {
    let result = catch_unwind(|| -> Result<u8> {
        let adapter = unsafe { image.add((sv_core::sym!("RendererConfiguredAdapterIndex") + 0x10000)).cast::<u32>().read_unaligned() };
        ensure!(adapter == 0, "unmapped auxiliary adapter index {adapter}");
        for rva in [
            sv_core::sym!("RendererInitialAuxiliaryColorBacking") + 0x10000,
            sv_core::sym!("RendererInitialAuxiliaryDepthBacking") + 0x10000,
            sv_core::sym!("RendererInitialAuxiliaryColorView") + 0x10000,
            sv_core::sym!("RendererInitialAuxiliaryDepthView") + 0x10000,
        ] {
            ensure!(
                unsafe { image.add(rva).cast::<u64>().read_unaligned() } == 0,
                "noncold auxiliary attachment/view at RVA {rva:#x}"
            );
        }
        with_effect_owner(|archive, owner| {
            let effects = archive
                .composition.effects
                .as_ref()
                .context("missing FXDB CPU interfaces")?;
            let auxiliary = archive
                .composition.auxiliary
                .as_mut()
                .context("missing auxiliary semantics")?;
            ensure!(
                effects.renderer == owner && auxiliary.semantics == effects.semantics.auxiliary,
                "auxiliary semantics do not match the renderer owner"
            );
            ensure!(
                auxiliary.sample_mode.is_none(),
                "auxiliary selection requires an empty attachment owner"
            );
            let common = with_startup_device(|instance, physical, _| {
                let query = |format, usage| {
                    unsafe {
                        instance.get_physical_device_image_format_properties(
                            physical,
                            format,
                            vk::ImageType::TYPE_2D,
                            vk::ImageTiling::OPTIMAL,
                            usage,
                            vk::ImageCreateFlags::empty(),
                        )
                    }
                    .context("query auxiliary sample support")
                    .map(|properties| properties.sample_counts)
                };
                Ok(query(
                    vk::Format::R8G8B8A8_UNORM,
                    vk::ImageUsageFlags::COLOR_ATTACHMENT,
                )? & query(
                    vk::Format::D32_SFLOAT,
                    vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                )?)
            })?;
            let mode = if common.contains(vk::SampleCountFlags::TYPE_8) {
                3
            } else if common.contains(vk::SampleCountFlags::TYPE_4) {
                2
            } else {
                anyhow::bail!("renderer supports no title auxiliary sample mode: {common:?}");
            };
            auxiliary.sample_mode = Some(mode);
            eprintln!(
                "SkylineVice selected auxiliary title sample mode {mode} on native adapter {adapter} with common samples {common:?}"
            );
            Ok(mode)
        })
    });
    match result {
        Ok(Ok(mode)) => mode,
        Ok(Err(error)) => {
            eprintln!("SkylineVice auxiliary capability refused: {error:#}");
            0
        }
        Err(_) => {
            eprintln!("SkylineVice auxiliary capability panicked");
            0
        }
    }
}

const AUXILIARY_COLOR_KEY: u64 = 0xad8df9f665b4d922;
const AUXILIARY_DEPTH_KEY: u64 = 0x0521e36b36ffacf9;

unsafe fn startup_texture_clear(outgoing: *const usize) -> Result<*const u8> {
    let clear = unsafe { outgoing.add(1).read() } as *const u8;
    ensure!(
        unsafe { outgoing.cast::<u32>().read() } == 0
            && unsafe { outgoing.add(2).cast::<[usize; 2]>().read() } == [0; 2]
            && !clear.is_null(),
        "unexpected startup texture stack options"
    );
    Ok(clear)
}

unsafe fn prepare_auxiliary_attachment(
    key: u64,
    descriptor: *const u8,
    reuse: u32,
    mode: u32,
    source: *const u8,
    usage: u32,
    outgoing: *const usize,
) -> bool {
    effect_bridge("auxiliary attachment", || {
        let color = key == AUXILIARY_COLOR_KEY;
        let (format, expected_usage) = if color { (0x1c, 0x28) } else { (0x14, 0x48) };
        ensure!(
            reuse == 1 && mode == 2 && source.is_null() && usage == expected_usage,
            "unexpected auxiliary constructor options"
        );
        let clear = unsafe { startup_texture_clear(outgoing)? };
        let clear = if color {
            let rgba = unsafe { clear.cast::<[f32; 4]>().read_unaligned() };
            ensure!(
                rgba == [1.0; 4],
                "unexpected auxiliary color clear {rgba:?}"
            );
            StartupClear::Color(rgba)
        } else {
            let bits = unsafe { clear.cast::<[u32; 2]>().read_unaligned() };
            ensure!(
                bits == [0; 2],
                "unexpected auxiliary depth clear {bits:08x?}"
            );
            StartupClear::Depth(f32::from_bits(bits[0]))
        };
        with_effect_owner(|archive, owner| {
            ensure!(
                archive
                    .composition.effects
                    .as_ref()
                    .is_some_and(|effects| effects.renderer == owner),
                "missing auxiliary renderer owner"
            );
            let auxiliary = archive
                .composition.auxiliary
                .as_mut()
                .context("missing auxiliary inputs")?;
            let sample_mode = auxiliary
                .sample_mode
                .context("missing auxiliary sample selection")?;
            ensure!(
                auxiliary.targets.is_none(),
                "auxiliary attachments already published"
            );
            let expected = [1, 0, 1, 0, 1, 0, 1, format, 0xff, sample_mode, 1, 1, 0, 0];
            ensure!(!descriptor.is_null(), "missing auxiliary descriptor");
            let actual = unsafe { descriptor.cast::<[u8; 14]>().read_unaligned() };
            ensure!(
                actual == expected,
                "unexpected auxiliary descriptor for {key:016x}: {actual:02x?}"
            );
            let description = TitleAttachmentDesc {
                extent: vk::Extent2D {
                    width: 1,
                    height: 1,
                },
                layers: 1,
                kind: 1,
                format,
                layout_request: 0xff,
                sample_mode,
                mip_levels: 1,
                options: 1,
                option_byte: 0,
                usage_flags: usage,
                clear,
            };
            if color {
                ensure!(auxiliary.color.is_none(), "duplicate auxiliary color input");
                auxiliary.color = Some(description);
                return Ok(());
            }
            let color = auxiliary
                .color
                .context("auxiliary depth arrived before color")?;
            let pair = with_startup_device(|instance, physical, device| unsafe {
                AuxiliaryTargets::create(instance, physical, device, color, description)
            })?;
            let color = pair.color();
            let depth = pair.depth();
            eprintln!(
                "SkylineVice published native auxiliary pair on {owner:?}: {:?} color {:?}/{:?}, depth {:?}/{:?}",
                color.samples, color.image, color.view, depth.image, depth.view
            );
            auxiliary.targets = Some(pair);
            auxiliary.color = None;
            Ok(())
        })
    })
}

/// # Safety
/// The descriptor, source record and outgoing stack belong to the byte-guarded auxiliary
/// colour/depth constructor calls (`01BC4897` / `01BC48D6`). r209: the 21 engine defaults no
/// longer reach this bridge; their stock `01BC7E10` calls run through the texture-family owner.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_default_texture(
    key: u64,
    descriptor: *const u8,
    reuse: u32,
    mode: u32,
    source: *const u8,
    usage: u32,
    outgoing: *const usize,
    _image: *const u8,
) -> bool {
    if matches!(key, AUXILIARY_COLOR_KEY | AUXILIARY_DEPTH_KEY) {
        return unsafe {
            prepare_auxiliary_attachment(key, descriptor, reuse, mode, source, usage, outgoing)
        };
    }
    effect_bridge("auxiliary attachment", || -> Result<()> {
        anyhow::bail!("constructor key {key:016x} is not an auxiliary attachment")
    })
}

/// # Safety
/// The pinned loader supplies its live stream and two fixed-size path
/// buffers after opening the member and obtaining the device's actual size.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_capture_effect_stream(
    stream: *const usize,
    opened: *const u8,
    basename: *const u8,
    mode: u32,
    length: i32,
    vtable: usize,
) -> bool {
    let result = catch_unwind(|| -> Result<()> {
        ensure!(
            mode == 0 && length > 0,
            "unsupported FXDB mode or length {mode}/{length}"
        );
        let opened_path = unsafe { title_path(opened, 0x100) }?;
        let basename = unsafe { title_path(basename, 0x40) }?;
        let expected_path = format!("platform:/shaders/v2/fxdb/{basename}.fxdb");
        ensure!(
            opened_path == expected_path,
            "FXDB mounted path changed to {opened_path}"
        );
        let device = unsafe { stream.read() };
        let handle = unsafe { stream.add(1).read() };
        ensure!(
            device != 0 && handle != usize::MAX,
            "invalid mounted FXDB device or handle"
        );
        ensure!(
            unsafe { (device as *const usize).read() } == vtable,
            "unsupported mounted FXDB device class"
        );
        let mut archive = ARCHIVE_STARTUP
            .lock()
            .map_err(|_| anyhow::anyhow!("archive owner lock poisoned"))?;
        // r152: the stock AppApr bank and startup slab run on the base; the
        // first init-FXDB capture creates the native composition slot on the
        // startup worker that owns it.
        let archive = archive.get_or_insert_with(ArchiveStartup::for_current_worker);
        ensure!(
            archive.worker == std::thread::current().id(),
            "FXDB stream captured on a different startup worker"
        );
        ensure!(
            archive.mounted.is_none() && archive.composition.catalog.is_none(),
            "FXDB stream already captured"
        );
        eprintln!(
            "SkylineVice captured mounted FXDB {opened_path}, device {device:#x}, handle {handle:#x}, {length:#x} bytes"
        );
        archive.mounted = Some(MountedStartupMember {
            stream: stream as usize,
            device,
            handle,
            logical_len: length as usize,
            opened_path,
            expected_path,
        });
        Ok(())
    });
    match result {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            eprintln!("SkylineVice FXDB stream refused: {error:#}");
            false
        }
        Err(_) => false,
    }
}

/// # Safety
/// The pinned read return supplies the same live stream, its allocated CPU
/// destination and the exact requested and returned extent.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_decode_startup_effect_stream(
    stream: *const usize,
    returned: i32,
    requested: u32,
    extended: u32,
) -> bool {
    let result = catch_unwind(|| -> Result<()> {
        let mut archive = ARCHIVE_STARTUP
            .lock()
            .map_err(|_| anyhow::anyhow!("archive owner lock poisoned"))?;
        let archive = archive.as_mut().context("missing startup FXDB composition")?;
        ensure!(
            archive.worker == std::thread::current().id(),
            "FXDB reader changed thread"
        );
        let mounted = archive
            .mounted
            .take()
            .context("missing mounted FXDB stream receipt")?;
        ensure!(
            mounted.stream == stream as usize
                && mounted.device == unsafe { stream.read() }
                && mounted.handle == unsafe { stream.add(1).read() },
            "FXDB read used a different stream"
        );
        ensure!(
            requested as usize == mounted.logical_len
                && usize::try_from(returned).ok() == Some(mounted.logical_len),
            "incomplete FXDB read {returned:#x} of {:#x} bytes (requested {requested:#x})",
            mounted.logical_len
        );
        let destination = unsafe { stream.add(2).read() } as *const u8;
        ensure!(!destination.is_null(), "missing FXDB read destination");
        let input = unsafe { std::slice::from_raw_parts(destination, mounted.logical_len) };
        // The stock read returned into the title's buffer; copy it here (the
        // title frees that buffer after this hook) and decode the copy.
        let catalog = decode_mode_zero(
            MountedMember {
                expected_path: &mounted.expected_path,
                opened_path: &mounted.opened_path,
                logical_len: mounted.logical_len,
                extended_stages: extended != 0,
            },
            Arc::from(input),
        )?;
        eprintln!(
            "SkylineVice retained mounted FXDB {} with {:?} stage counts, {} effects and {:#x}/{:#x} parsed bytes, extended={}",
            catalog.logical_path,
            std::array::from_fn::<_, 6, _>(|family| catalog.stages[family].len()),
            catalog.effects.len(),
            catalog.parsed_len,
            catalog.bytes().len(),
            extended,
        );
        let catalog = Arc::new(catalog);
        // 0854926F -> 0851FCD6 snapshots the profile rows during member decode.
        if let Some((pe_base, _)) = sv_core::startup_core_win32::title_image() {
            startup_row180_passtables::world_profile_publication::admit_member(pe_base, &catalog);
        }
        archive.composition.catalog = Some((catalog, extended != 0));
        Ok(())
    });
    match result {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            eprintln!("SkylineVice FXDB catalog refused: {error:#}");
            false
        }
        Err(_) => false,
    }
}

/// # Safety
/// The byte-guarded startup thunk passes the loaded image base. The verified
/// RVA spans are readable at this point on the owning startup worker.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_effect_semantics(image: *const u8) -> bool {
    let result = catch_unwind(|| -> Result<()> {
        let cold_ranges = [
            (
                sv_core::sym!("RetailSemanticClassCounters") + 0x10000,
                8,
                "class counters",
            ),
            (
                sv_core::sym!("FxdbSemanticPrimaryClassTables") + 0x10000,
                0x80,
                "numeric registries",
            ),
            (
                sv_core::sym!("RetailSemanticRichPrimaryDescriptors") + 0x10000,
                0x80,
                "rich registries",
            ),
            (
                sv_core::sym!("RetailSemanticNamePoolCursor") + 0x10000,
                8,
                "name-pool cursor",
            ),
            (
                sv_core::sym!("RetailImOptionalContextImage") + 0x10000,
                8,
                "im prior resource",
            ),
            (
                sv_core::sym!("RetailFxdbCompletionReady") + 0x10000,
                1,
                "renderer effect ready byte",
            ),
        ];
        for (rva, size, name) in cold_ranges {
            let bytes = unsafe { std::slice::from_raw_parts(image.wrapping_add(rva), size) };
            ensure!(bytes.iter().all(|&byte| byte == 0), "noncold FXDB {name}");
        }
        let limits = unsafe {
            image
                .wrapping_add(sv_core::sym!("RetailSemanticClassCountLimits") + 0x10000)
                .cast::<[u16; 4]>()
                .read_unaligned()
        };
        ensure!(
            limits == CLASS_LIMITS,
            "unexpected FXDB class limits {limits:?}"
        );
        let im = unsafe { image.wrapping_add((sv_core::sym!("OutputSkylinevicePublishEffectSemanticsImageOperand4") + 0x10000)).cast::<[u8; 3]>().read() };
        ensure!(&im == b"im\0", "unexpected startup effect lookup name");
        let renderer_key = WORKER_CONTEXT.with_borrow(|context| -> Result<_> {
            let (key, _) = context.binding.context("missing renderer context")?;
            context.slot.cpu_state(key)?;
            Ok(key)
        })?;
        let mut archive = ARCHIVE_STARTUP
            .lock()
            .map_err(|_| anyhow::anyhow!("archive owner lock poisoned"))?;
        let archive = archive.as_mut().context("missing startup FXDB composition")?;
        ensure!(
            archive.worker == std::thread::current().id(),
            "FXDB semantic owner changed thread"
        );
        ensure!(
            archive.composition.effects.is_none(),
            "FXDB semantics already published"
        );
        let (catalog, extended) = archive
            .composition.catalog
            .as_ref()
            .context("missing mounted FXDB catalog")?;
        let semantics = prepare_effect_semantics(catalog, "im")?;
        let readiness = EffectReadiness::build(Arc::clone(catalog), *extended)
            .context("FXDB CPU stage/pass readiness")?;
        let pass_count = readiness
            .effects()
            .iter()
            .map(|effect| effect.passes.len())
            .sum::<usize>();
        let (owners, merges, nested, scalar_defaults) = semantics.metadata_counts();
        eprintln!(
            "SkylineVice published native FXDB semantics on {renderer_key:?}: counters {:x?}, {} names, {owners} rich owners, {merges} merges, {nested} nested rows, {scalar_defaults} scalar defaults; im ordinal {} semantic {:04x}, cold binding, auxiliary {:04x?}",
            semantics.counters(),
            semantics.name_count(),
            semantics.im.ordinal,
            semantics.im.semantic.value(),
            semantics.auxiliary.map(|id| id.value())
        );
        eprintln!(
            "SkylineVice published native FXDB CPU interfaces: {} effects, {pass_count} linked passes, stage counts {:?}",
            readiness.effects().len(),
            std::array::from_fn::<_, 6, _>(|family| catalog.stages[family].len())
        );
        let readiness = Arc::new(readiness);
        crate::startup_menu_providers::register_menu_providers(readiness.clone())?;
        crate::startup_terrain_raster::register()?;
        crate::startup_water_draws::register()?;
        crate::world_pass_provider::register()?;
        startup_regular_ui::startup_ui_context::register_restore_provider(
            startup_regular_ui::startup_ui_context::RestoreProvider {
                readiness: readiness.clone(),
                // The exact position producer and linked pass state are not lowered.
                position_rows: |_| None,
                pass_state: |_| -> Option<startup_regular_ui::startup_ui_context::RestoreState> { None },
            },
        )?;
        archive.composition.effects = Some(StartupEffects {
            renderer: renderer_key,
            semantics,
            readiness,
        });
        Ok(())
    });
    match result {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            eprintln!("SkylineVice FXDB semantics refused: {error:#}");
            false
        }
        Err(_) => false,
    }
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_lookup_full_startup_semantic(hash: u32, class: u32) -> u32 {
    effect_bridge_result("full FXDB meshlet semantic", || {
        let class = u8::try_from(class)?;
        ensure!(matches!(class, 0 | 1), "unexpected meshlet semantic class {class}");
        let full = startup_full_effect_mount::full_effects()?;
        Ok(full.semantics().lookup(class, hash).map_or(0, |id| u32::from(id.value())))
    }).unwrap_or(u32::MAX)
}

thread_local! {
    static OUTPUT: RefCell<Option<StartupOutput>> = const { RefCell::new(None) };
}



/// Begin the engine frame on its existing command owner, then take the
/// no-pair timer start at the caller's producer site. A busy bank has no tick.
fn begin_timed_recording(
    commands: &mut FrameCommands,
    timer: &mut NoPairTimerState,
    epoch: u32,
    sample_start: impl FnOnce() -> u64,
) -> Result<Option<(RecordingFrame, u64)>> {
    let Some(recording) = commands.begin(epoch)? else {
        return Ok(None);
    };
    let frame_start = sample_start();
    if let Err(timing_error) = timer.begin_frame(frame_start) {
        // The new recording has not escaped to any recorder.
        unsafe { commands.abort(recording.key()) }
            .with_context(|| format!("abort recording after rejected timer start: {timing_error}"))?;
        return Err(timing_error.into());
    }
    Ok(Some((recording, frame_start)))
}


/// r372: the regular begin adopts the recording a native render job began earlier in the same
/// frame; the timer starts here, at the stock producer site, as for a fresh recording.
fn adopt_timed_recording(
    frame: &mut StartupFirstFrame,
    timer: &mut NoPairTimerState,
    early: FrameGeneration,
    sample_start: impl FnOnce() -> u64,
) -> Result<Option<(RecordingFrame, u64)>> {
    let recording = frame.commands.active().filter(|active| active.key() == early)
        .context("adopted render-job recording is no longer active")?;
    let frame_start = sample_start();
    if let Err(timing_error) = timer.begin_frame(frame_start) {
        // The job segments are discarded with the recording (no prefix was submitted).
        frame.rt_inputs = None;
        frame.rt_build_indices = None;
        frame.lighting.discard();
        unsafe { frame.commands.abort(early) }
            .with_context(|| format!("abort adopted job recording after rejected timer start: {timing_error}"))?;
        return Err(timing_error.into());
    }
    Ok(Some((recording, frame_start)))
}

/// r372 (S5 3.2): render jobs drain on the renderer worker before its scheduler callback runs
/// `RunInitialFrameSetup` (08BD10E0: ring drained to the null marker, then `call [worker+0xC0]`
/// at 08BD1925). The first native job of a frame therefore begins the regular recording here,
/// with the predecessor checks of the regular begin, and parks its key for the regular begin to
/// adopt. Returns the active recording (begun now or earlier), or `None` when the frame owner
/// is busy or no regular frame exists yet (startup / handoff).
///
/// # Safety
/// The live title image, called on the renderer worker that owns the frame.
pub(crate) unsafe fn begin_job_frame_recording(image: *mut u8) -> Result<Option<RecordingFrame>> {
    let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
    let epoch = word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000);
    let output_slot = word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000);
    let began = WORKER_CONTEXT.with_borrow_mut(|context| -> Result<Option<(RecordingFrame, bool)>> {
        let Some((owner, _)) = context.binding else { return Ok(None) };
        context.slot.cpu_state(owner)?;
        let Some(frame) = context.first_frame.as_mut() else { return Ok(None) };
        ensure!(frame.owner == owner, "render job on a worker whose frame owner changed");
        if let Some(active) = frame.commands.active() {
            ensure!(active.key().epoch() == epoch,
                "render job found recording epoch {} while the title is at epoch {epoch}", active.key().epoch());
            return Ok(Some((active, false)));
        }
        if frame.primary.is_some() || frame.submission.is_none() {
            return Ok(None);
        }
        let Some(primary) = context.primary_output.as_ref() else { return Ok(None) };
        if frame.poll_regular_predecessor(primary, (epoch, output_slot), PredecessorPolicy::Poll)?.is_some() {
            return Ok(None);
        }
        if !primary.lock().map_err(|_| anyhow::anyhow!("regular output lock poisoned"))?.poll_abandoned_primary()? {
            return Ok(None);
        }
        let Some(recording) = frame.commands.begin(epoch)? else { return Ok(None) };
        let key = recording.key();
        frame.early_job_recording = Some(key);
        let frame_image = image as usize;
        let (tls, guest_ctx) = unsafe { crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(frame_image) };
        frame.deferred_identity = Some((frame_image, crate::startup_reader_chokes::startup_reader_deferred::FrameIdentity::new(frame_image, tls, guest_ctx, key)));
        if trace_renderer_frame(epoch) {
            eprintln!("SkylineVice began Vulkan frame {key:?} early for native render jobs (epoch {epoch}, output slot {output_slot})");
        }
        Ok(Some((recording, true)))
    })?;
    let Some((recording, fresh)) = began else { return Ok(None) };
    if fresh {
        // Same first-use clears as the regular begin, before any job opens a rendering scope.
        crate::startup_reader_chokes::with_recording(image as usize, &mut |rec| {
            crate::startup_reader_chokes::drain_pending_first_init(rec)?;
            Ok(())
        })
        .context("pending native target first initialisation at early job frame begin")?;
    }
    Ok(Some(recording))
}

const POST_HANDOFF_TRACE_FRAMES: u32 = 4;

#[derive(Clone, Copy)]
enum PredecessorPolicy {
    Poll,
    Required,
}

impl PredecessorPolicy {
    fn resolve(self, poll: Result<bool>, wait: impl FnOnce() -> Result<bool>) -> Result<bool> {
        match (self, poll?) {
            (Self::Required, false) => wait(),
            (_, complete) => Ok(complete),
        }
    }
}

impl StartupFirstFrame {
    fn trace_post_handoff_frame(&self, epoch: u32) -> bool {
        self.post_handoff_trace_start
            .is_some_and(|start| epoch.wrapping_sub(start) < POST_HANDOFF_TRACE_FRAMES)
    }

    pub(crate) fn flush_scheduler_handoff(&mut self, owner: WorkerContextKey) -> Result<()> {
        ensure!(self.owner == owner, "scheduler handoff changed renderer owner");
        ensure!(self.commands.active().is_none() && self.primary.is_none(),
            "scheduler handoff has an unfinished recording");
        let (_, receipt) = self.submission.as_ref().context("missing scheduler handoff submission")?;
        // The scheduler requests completion before acknowledging the handoff.
        // Keep the receipt and WSI output alive for the next frame and reuse.
        ensure!(self.commands.wait_complete(receipt.submitted(), u64::MAX)?,
            "scheduler handoff completion wait timed out");
        Ok(())
    }

    fn abandon_primary(&mut self) {
        self.frame_capture.take();
        if self.primary.is_some() || self.commands.active().is_none() {
            self.rt_inputs = None;
            self.rt_build_indices = None;
            self.lighting.discard();
        }
        if let Some((output, primary)) = self.primary.take() {
            if let Err(error) = output.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
                .abandon_primary(&mut self.commands, primary.lease)
            {
                self.next_frame = None;
                eprintln!("SkylineVice failed to abandon primary: {error:#}");
            }
        }
    }

    fn abort_recording(&mut self, recording: FrameGeneration) -> Result<()> {
        ensure!(self.commands.active().is_some_and(|active| active.key() == recording),
            "rollback requires the matching frame recording");
        self.frame_capture.take();
        self.rt_inputs = None;
        self.rt_build_indices = None;
        self.lighting.discard();
        let had_prefix = self.commands.has_accepted_prefix(recording);
        let result = if let Some((_, primary)) = &self.primary {
            ensure!(primary.lease.frame() == recording, "primary lease belongs to another frame");
            let (output, primary) = self.primary.take().unwrap();
            output.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
                .abandon_primary(&mut self.commands, primary.lease)
        } else {
            sv_frame::startup_sync_owner::on_primary_aborted();
            // The producer has stopped recording on this owner thread.
            unsafe { self.commands.abort(recording) }
        };
        // A recycle present is never a commit. A retry is only safe if no
        // prefix was submitted; accepted work cannot be rolled back.
        if result.is_err() || had_prefix {
            self.next_frame = None;
        }
        result
    }

    /// Returns the exact predecessor that is still in flight, if any.
    fn poll_regular_predecessor(
        &mut self, output: &SharedOutput, cursor: (u32, u32), policy: PredecessorPolicy,
    ) -> Result<Option<FrameGeneration>> {
        let (submitted_output, receipt) = self.submission.as_ref()
            .context("regular frame has no preceding submit/present receipt")?;
        ensure!(Arc::ptr_eq(submitted_output, output), "regular frame output owner changed");
        ensure!(matches!(receipt.present(), Ok(PresentResult::Presented)),
            "preceding primary output requires recovery: {:?}", receipt.present());
        let submitted = receipt.submitted();
        let next = self.next_frame.with_context(|| format!(
            "regular begin for {cursor:?} has no successor publication from frame end (abandoned or not advanced); last receipt {:?}", submitted.key()
        ))?;
        // Backing is shared across recordings even if the title advanced its
        // cursor without GPU work. Poll the same native receipt, not the
        // stock two-entry stamp ring. The WSI owner retires present resources.
        let polled = next.poll_predecessor(submitted, cursor, |predecessor| {
            let trace = |&complete: &bool| {
                crate::startup_witness_trace::regular_predecessor_poll(cursor.0, predecessor.key(), complete);
            };
            let poll = self.commands.is_complete(predecessor).inspect(trace);
            policy.resolve(poll, || {
                sv_core::startup_guard_log::observe_once("required frame predecessor wait", 0, || {
                    format!("cursor {cursor:?} waiting for submitted frame {:?}", predecessor.key())
                });
                self.commands.wait_complete(predecessor, u64::MAX).inspect(trace)
            })
        })?;
        // Both early job recordings and regular begin pass here, including frames
        // without RT. Only the frame owner's generation status can retire a scene.
        for scene in self.rt_scene.values_mut() {
            scene.poll(&mut self.commands)?;
        }
        // An adopted forward cursor becomes the frame's published cursor, so the recording
        // that begins at it is the selected one (WorkerRecording::is_selected).
        self.next_frame = Some(next.with_adopted_cursor(cursor));
        Ok(polled)
    }

    fn reset_frame_state(&mut self, output_slot: u32, scissor: vk::Rect2D, timing_indices: [i32; 3]) {
        self.output_slot = output_slot;
        self.timing_indices = timing_indices;
        self.pending_scissor = scissor;
        crate::startup_ambient_compute::clear_live();
        self.constants = None;
        self.roots = None;
        self.primary_prepare_pending = false;
        self.regular_pass = None;
        self.world_frame = None;
        self.regular_snapshot = None;
        self.regular_ui = None;
        if self.worker_defaults.is_some() {
            self.regular_inherited_defaults = self.worker_defaults.take();
        }
        self.regular_output_backing = None;
        self.camera = None;
        self.worker_defaults = None;
        self.mode = None;
        self.sample_zero_pixels = 0xf;
    }

    fn submit_selected_primary(&mut self, image: *mut u8, regular_frame: bool) -> Result<u64> {
        let active = self.commands.active().context("missing primary recording for Bink completion drain")?;
        let key = active.key();
        let device = crate::vk_device::with_startup_device(|_, _, device| Ok(device.clone()))?;
        crate::startup_bink_frames::drain(&mut crate::startup_reader_chokes::Recording {
            device: &device,
            command: active.command_buffer(),
            frame: key.generation(),
            key: Some(key),
            dynamic_rendering: false,
            retain: &mut |lease| self.commands.retain(key, lease),
        }, image.addr())?;
        let (output, primary) = self.primary.take().context("missing selected primary lease")?;
        let image_index = primary.lease.image_index();
        let output_generation = primary.lease.generation();
        let primary_image = primary.image;
        let result = unsafe {
            output.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
                .submit_and_present_primary(&mut self.commands, primary, image, regular_frame)
        };
        // Any GPU uses have their own recording leases. Unconsumed CPU inputs
        // must not cross a submit, including an abandoned primary.
        self.rt_inputs = None;
        self.rt_build_indices = None;
        if result.is_err() { self.lighting.discard(); }
        let result = result?;
        // An accepted title queue submit consumes the retry token even if
        // the WSI present failed. Only a genuine successful flip advances it.
        self.next_frame = None;
        let presented = matches!(result.present(), Ok(PresentResult::Presented));
        let submitted = result.submitted();
        if !presented
            || self.trace_post_handoff_frame(submitted.key().epoch())
            || trace_renderer_frame(submitted.key().epoch())
        {
            eprintln!("SkylineVice primary queue receipt {:?}, acquired image {image_index} ({primary_image:?}), present {:?}",
                submitted, result.present());
        }
        self.submission = Some((output, result));
        self.lighting.accept(submitted.key())?;
        // AG: the regular attachments' accesses are in the reader image tracker since record
        // time; the queue acceptance above dropped that recording's journal (nothing to publish).
        ensure!(presented, "native present requires output recovery");
        Ok(output_generation)
    }

    /// Publish the title's next epoch/slot (ELF 0x02DE7C8A..0x02DE7CB0).
    /// The caller drains and appends the deferred-release marker in stock
    /// order after leaving the frame-owner borrow.
    unsafe fn advance_presented_frame(&mut self, image: *mut u8) -> Result<DeferredReleases> {
        let (_, receipt) = self.submission.as_ref().context("missing primary receipt")?;
        ensure!(matches!(receipt.present(), Ok(PresentResult::Presented)) && self.next_frame.is_none(),
            "frame epoch requires a new successful presentation receipt");
        let submitted = receipt.submitted();
        let releases = unsafe { DeferredReleases::new(image, submitted.key().epoch())? };
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let (lock, unlock, ring_lock) = unsafe { frame_ring_lock(image) };
        unsafe { lock(ring_lock) };
        let frame_matches =
            word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000)
                == submitted.key().epoch()
                && word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000)
                    == self.output_slot
                && word(sv_core::sym!("OutputInitializeFramePublicationImageOperand17") + 0x10000)
                    == self.output_count;
        if frame_matches {
            let next_slot = (self.output_slot + 1) % self.output_count;
            let next_epoch = submitted.key().epoch().wrapping_add(1);
            unsafe {
                image.add((sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000)).cast::<u32>().write_unaligned(next_epoch);
                image.add((sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000)).cast::<u32>().write_unaligned(next_slot);
            }
            self.next_frame = Some(NextFrame::after_present(submitted, next_slot));
        }
        unsafe { unlock(ring_lock) };
        ensure!(frame_matches, "title epoch or output slot changed before frame advance");
        let epoch = submitted.key().epoch();
        let post_handoff = self.trace_post_handoff_frame(epoch);
        if self.post_handoff_trace_start.is_some_and(|start| {
            epoch.wrapping_sub(start) == POST_HANDOFF_TRACE_FRAMES - 1
        }) {
            self.post_handoff_trace_start = None;
        }
        if post_handoff || trace_renderer_frame(epoch) {
            eprintln!("SkylineVice retained native completion {submitted:?}; advanced title epoch to {} and slot to {}/{}",
                word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000), word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000), self.output_count);
        }
        Ok(releases)
    }
}

/// # Safety
/// The matched scheduler branch supplies its owner and loaded image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_flush_scheduler_handoff(
    image: *const u8,
    scheduler: usize,
    legacy_context: usize,
) -> bool {
    effect_bridge("scheduler renderer handoff", || {
        ensure!(legacy_context == 0, "scheduler still has a legacy renderer context");
        ensure!(unsafe { image.add(sv_core::sym!("g_retailBootstrapSchedulerThreadRecord") + 0x10000) }.addr() == scheduler,
            "unexpected scheduler thread record");
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context.binding.context("scheduler has no native renderer on this thread")?;
            context.slot.cpu_state(owner)?;
            let frame = context.first_frame.as_mut().context("scheduler has no recording owner")?;
            ensure!(unsafe { image.add(sv_core::sym!("WorkerContextCompleteRegularTransientHandoffImageOperand1") + 0x10000).cast::<usize>().read_unaligned() } == frame.timing_owner.get(),
                "scheduler handoff changed title timing owner");
            frame.flush_scheduler_handoff(owner)?;
            eprintln!("SkylineVice completed native scheduler renderer handoff for {owner:?}");
            Ok(())
        })
    })
}

impl Drop for StartupFirstFrame {
    fn drop(&mut self) {
        self.abandon_primary();
    }
}







impl StartupCameraBindings {
    fn new(
        step: CameraStep,
        camera: &[u8; 0x1d0],
        semantics: [SemanticId; 3],
        default: vk::Buffer,
    ) -> Self {
        let [transform_id, projection_id, default_id] = semantics;
        let (transforms, projection) = camera_constant_blocks(camera);
        let dirty_lanes = (1 << (transform_id.value() & 3))
            | (0x1000 << (projection_id.value() & 3))
            | (0x1000 << (default_id.value() & 3));
        Self {
            step,
            transforms: (transform_id, transforms),
            projection: (projection_id, projection),
            default: (default_id, vk::DescriptorBufferInfo::default().buffer(default).range(0x80)),
            dirty_lanes,
            regular_projection: None,
        }
    }
}

/// The camera transform (`0x1D970B17`, 0x80 bytes) and projection
/// (`0x07487391`, 0x1E0 bytes) constant blocks of the camera `+0x240` span.
pub(crate) fn camera_constant_blocks(camera: &[u8; 0x1d0]) -> ([u8; 0x80], [u8; 0x1e0]) {
    {
        let mut transforms = [0; 0x80];
        transforms[..0x40].copy_from_slice(&camera[..0x40]);
        transforms[0x40..].copy_from_slice(&camera[0x100..0x140]);

        let mut projection = [0; 0x1e0];
        projection[..0xc0].copy_from_slice(&camera[0x40..0x100]);
        let origin = &camera[0x1c0..0x1d0];
        let packed_x = i16::from_le_bytes(origin[12..14].try_into().unwrap());
        let packed_y = i16::from_le_bytes(origin[14..16].try_into().unwrap());
        let derived = [
            f32::from(packed_x).mul_add(-32.0, -read_camera_float(origin, 0)),
            f32::from(packed_y).mul_add(-32.0, -read_camera_float(origin, 4)),
            f32::from(packed_x).mul_add(-0.0, -read_camera_float(origin, 8)),
            1.0,
        ];
        for (out, value) in projection[0xc0..0xd0].as_chunks_mut::<4>().0.iter_mut().zip(derived) {
            out.copy_from_slice(&value.to_le_bytes());
        }
        projection[0xd0..0xe0].copy_from_slice(origin);
        projection[0xe0..0x160].copy_from_slice(&camera[0x140..0x1c0]);
        compose_camera_matrix(&camera[0x40..0xc0], &mut projection[0x160..0x1a0]);
        compose_camera_matrix(&camera[0x140..0x1c0], &mut projection[0x1a0..0x1e0]);
        (transforms, projection)
    }
}


fn compose_camera_matrix(source: &[u8], output: &mut [u8]) {
    // Retail uses a different accumulation order for the first vector.
    for (row, dst) in output.as_chunks_mut::<16>().0.iter_mut().enumerate() {
        let [first, second, third, fourth] = if row == 0 { [0, 2, 1, 3] } else { [1, 3, 0, 2] };
        for (column, scalar) in dst.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let left = |index: usize| read_camera_float(source, 16 * row + 4 * index);
            let right = |index: usize| read_camera_float(source, 0x40 + 16 * index + 4 * column);
            let mut value = left(first) * right(first);
            for index in [second, third, fourth] {
                value = left(index).mul_add(right(index), value);
            }
            scalar.copy_from_slice(&value.to_le_bytes());
        }
    }
}
































/// Intern the clear key selected by the format producer at ELF 0x02F37F00.
/// The stock effect scan retains its own return value and runs before this.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_prewarm_startup_format_pair(colors: u64, depth: u8) -> bool {
    effect_bridge("startup format-pair prewarm", || {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (key, _) = context.binding.context("missing renderer context")?;
            context.slot.cpu_state(key)?;
            let fixed = context.fixed_defaults.as_ref().context("missing clear state")?;
            let depth_defaults = context
                .depth_only_defaults
                .as_ref()
                .context("missing depth defaults")?;
            let recipes = context
                .clear_recipes
                .as_ref()
                .context("missing clear recipes")?;
            let formats = colors.to_le_bytes();
            let shader = recipes
                .select(1, &[Some(formats[0])])
                .context("missing clear pair")?;
            let mut native_colors = [None; 8];
            for (slot, format) in native_colors.iter_mut().zip(formats) {
                *slot = Some(match format {
                    0 => continue,
                    0x18 => vk::Format::A2B10G10R10_UNORM_PACK32,
                    0x1a => vk::Format::B10G11R11_UFLOAT_PACK32,
                    0x1c => vk::Format::R8G8B8A8_UNORM,
                    0x1d => vk::Format::R8G8B8A8_SRGB,
                    0x41 => vk::Format::A8_UNORM_KHR, // R8 storage routed to alpha
                    0x57 => vk::Format::B8G8R8A8_UNORM, // RGBA8 storage with R/B exchanged
                    _ => anyhow::bail!("unsupported startup clear color format {format:#x}"),
                });
            }
            let (depth, depth_state) = match depth {
                // The stock hash chooses the disabled preset when depth is absent.
                0 => (None, depth_defaults[6]),
                0x14 => (Some(vk::Format::D32_SFLOAT), depth_defaults[0]),
                _ => anyhow::bail!("unsupported startup clear depth format {depth:#x}"),
            };
            let configurations = context
                .clear_configurations
                .as_mut()
                .context("missing clear configuration cache")?;
            let slot = StartupClearConfigurations::intern(
                &mut configurations.entries,
                ClearConfiguration {
                    shader,
                    writes: fixed.color[1],
                    depth_state,
                    raster: fixed.raster[2],
                    topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                    colors: native_colors,
                    depth,
                },
            )?;
            eprintln!(
                "SkylineVice prewarmed startup clear formats {formats:02x?} depth {depth:?} at slot {slot}"
            );
            Ok(())
        })
    })
}

/// Realize the backing and views selected by the retail scene color producer.
///
/// # Safety
/// The pointers address the guarded producer's 14-byte logical image
/// description, previous publication pair at RetailSceneColorAttachment
/// (the producer thunk's RIP-relative LEA into R8), and four-float clear color.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_scene_color(
    description: *const [u8; 14],
    width: u32,
    height: u32,
    usage_flags: u32,
    previous: *const SceneColorPublication,
    clear: *const [f32; 4],
) -> SceneColorPublication {
    effect_bridge_result("startup scene color", || {
        let fields = unsafe { description.read_unaligned() };
        let word = |offset| u16::from_le_bytes([fields[offset], fields[offset + 1]]);
        ensure!(
            [u32::from(word(0)), u32::from(word(2))] == [width, height],
            "scene extent does not fit the original image description"
        );
        let extent = vk::Extent2D { width, height };
        let clear = unsafe { clear.read_unaligned() };
        let inputs = (fields, usage_flags, clear.map(f32::to_bits));
        let description = TitleAttachmentDesc {
            extent,
            layers: word(4),
            kind: fields[6],
            format: fields[7],
            layout_request: fields[8],
            sample_mode: fields[9],
            mip_levels: fields[10],
            options: word(11),
            option_byte: fields[13],
            usage_flags,
            clear: StartupClear::Color(clear),
        };
        // The scene producer runs on the initial thread after the worker
        // returns. The device and output survive that worker's TLS.
        let output_generation = OUTPUT.with_borrow(|output| -> Result<_> {
            let output = output.as_ref().context("missing initial-thread output")?;
            let output = output._output.lock().ok().context("scene output lock poisoned")?;
            Ok(output.generation())
        })?;
        let image = previous.addr()
            .checked_sub(sv_core::sym!("RetailSceneColorAttachment") + 0x10000)
            .context("invalid scene color publication address")?;
        let mut scene = SCENE_COLOR.lock().ok().context("scene owner lock poisoned")?;
        let previous = unsafe { previous.read_unaligned() };
        if let Some(owner) = scene.as_ref() {
            let publication = owner.publication();
            ensure!(
                owner.output_generation == output_generation
                    && owner.inputs == inputs
                    && previous == publication,
                "scene color rebuild requires retirement of the previous image and views"
            );
            return Ok(publication);
        }
        ensure!(
            previous == SceneColorPublication::default(),
            "unrecognized prior scene color and companion"
        );
        let targets = with_startup_device(|instance, physical, device| unsafe {
            SceneColorTarget::create(instance, physical, device, description)
        })?;
        let owner = PublishedSceneColor::new(
            output_generation, inputs, targets, &PackedVtables::from_image(image),
        )?;
        let publication = owner.publication();
        let attachment = owner.color();
        let companion = owner.companion();
        ensure!(
            attachment.image == companion.image && attachment.view != companion.view,
            "scene color and companion must be distinct views of one image"
        );
        // 04236DAA publishes the primary MV-14 attachment. Queue its creation
        // clear once, before the first LOAD can open a rendering scope.
        let lease: crate::startup_reader_chokes::Lease = owner.lease();
        crate::startup_reader_chokes::register_fresh_target(
            fresh_scene_attachment(image, "scene-color", &attachment, owner.image_usage())?,
            &lease,
        )?;
        eprintln!(
            "SkylineVice scene color {}x{} usage {usage_flags:#x}, image {:?}, attachment {:?}, companion {:?}",
            width, height, attachment.image, attachment.view, companion.view
        );
        *scene = Some(owner);
        Ok(publication)
    })
    .unwrap_or_default()
}

/// Realizes one scene producer at its original place in the startup sequence.
///
/// # Safety
/// The byte description, clear vector and PE base come from the verified
/// producer and are valid for their respective reads. Startup owns the
/// publication slots exclusively while this bridge runs.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_scene_target(
    site: usize,
    description: *const [u8; 14],
    usage_flags: u32,
    clear: *const [f32; 4],
    image: *const u8,
    producer_scalar: u32,
) -> usize {
    effect_bridge_result("startup scene target", || {
        // PE RVAs. The stock stores are emitted by the attachment at each site.
        let (index, slots, expected) = match site {
            rva if rva == sv_core::sym!("CreateRetailStartupHalfResolutionSceneTarget") + 0x10000 => (0, [sv_core::sym!("ArenaAttachGlobal687") + 0x10000, sv_core::sym!("ArenaAttachGlobal688") + 0x10000, sv_core::sym!("ArenaAttachGlobal689") + 0x10000], (0x2a, 0x88)),
            rva if rva == sv_core::sym!("CreateRetailStartupSecondHalfResolutionSceneTarget") + 0x10000 => (1, [sv_core::sym!("ArenaAttachGlobal694") + 0x10000, sv_core::sym!("ArenaAttachGlobal695") + 0x10000, sv_core::sym!("ArenaAttachGlobal696") + 0x10000], (0x2a, 0x88)),
            rva if rva == sv_core::sym!("CreateRetailStartupThirdHalfResolutionSceneTarget") + 0x10000 => (2, [sv_core::sym!("ArenaAttachGlobal701") + 0x10000, sv_core::sym!("ArenaAttachGlobal702") + 0x10000, sv_core::sym!("ArenaAttachGlobal703") + 0x10000], (0x2a, 0x88)),
            rva if rva == sv_core::sym!("CreateRetailStartupPackedColorTarget") + 0x10000 => (3, [sv_core::sym!("RetailPackedSceneColorPrimary") + 0x10000, sv_core::sym!("RetailPackedSceneColorWritableCompanion") + 0x10000, 0], (0x56, 0xa8)),
            rva if rva == sv_core::sym!("CreateRetailStartupNarrowWritableSceneColor") + 0x10000 => (4, [sv_core::sym!("g_retailStartupNarrowWritableSceneColorPrimary") + 0x10000, sv_core::sym!("ArenaAttachGlobal337") + 0x10000, 0], (0x2a, 0xa8)),
            rva if rva == sv_core::sym!("CreateRetailStartupSceneFormat10Attachment") + 0x10000 => (5, [sv_core::sym!("g_retailSceneFormat10Primary") + 0x10000, sv_core::sym!("g_retailSceneFormat10WritableView") + 0x10000, 0], (0x10, 0xa8)),
            rva if rva == sv_core::sym!("CreateRetailSceneR8UintTarget") + 0x10000 => (6, [sv_core::sym!("g_retailSceneR8UintPrimary") + 0x10000, sv_core::sym!("g_retailSceneR8UintWritableView") + 0x10000, 0], (0x3d, 0xa8)),
            rva if rva == sv_core::sym!("CreateRetailSceneRg32UintTarget") + 0x10000 => (7, [sv_core::sym!("g_retailSceneRg32UintPrimary") + 0x10000, sv_core::sym!("g_retailSceneRg32UintWritableView") + 0x10000, 0], (0x11, 0xa8)),
            rva if rva == sv_core::sym!("CreateRetailSceneHalfResolutionR32UintTarget") + 0x10000 => (8, [sv_core::sym!("g_retailSceneHalfResolutionR32UintPrimary") + 0x10000, sv_core::sym!("g_retailSceneHalfResolutionR32UintWritableView") + 0x10000, 0], (0x2a, 0xa8)),
            rva if rva == sv_core::sym!("CreateRetailSceneSecondR8UintTarget") + 0x10000 => (9, [sv_core::sym!("g_retailSceneSecondR8UintPrimary") + 0x10000, sv_core::sym!("g_retailSceneSecondR8UintWritableView") + 0x10000, 0], (0x3d, 0xa8)),
            rva if rva == sv_core::sym!("CreateRetailSceneFullResolutionR32UintTarget") + 0x10000 => (10, [sv_core::sym!("g_retailSceneFullResolutionR32UintPrimary") + 0x10000, sv_core::sym!("g_retailSceneFullResolutionR32UintWritableView") + 0x10000, 0], (0x2a, 0xa8)),
            rva if rva == sv_core::sym!("CreateRetailSceneQuarterUintBacking") + 0x10000 => (11, [sv_core::sym!("g_retailSceneQuarterUintPrimary") + 0x10000, sv_core::sym!("g_retailSceneQuarterUintWritableView") + 0x10000, 0], (0x3e, 0xa8)),
            rva if rva == sv_core::sym!("CreateRetailSceneSampledDepthTarget") + 0x10000 => (12, [sv_core::sym!("g_retailSceneSampledDepthAttachment") + 0x10000, sv_core::sym!("g_retailSceneSampledDepthShaderView") + 0x10000, 0], (0x14, 0x1c8)),
            rva if rva == sv_core::sym!("CreateRetailSceneFirstWritableFloatTarget") + 0x10000 => (13, [sv_core::sym!("g_retailSceneFirstWritableFloatBacking") + 0x10000, sv_core::sym!("g_retailSceneFirstWritableFloatView") + 0x10000, 0], (0x29, 0x88)),
            rva if rva == sv_core::sym!("CreateRetailSceneFullResolutionDepthPair") + 0x10000 => (14, [sv_core::sym!("g_retailSceneFullResolutionDepthPrimary") + 0x10000, sv_core::sym!("g_retailSceneFullResolutionDepthCompanion") + 0x10000, 0], (0x14, 0x148)),
            rva if rva == sv_core::sym!("CreateRetailSceneHalfResolutionDepthPair") + 0x10000 => (15, [sv_core::sym!("g_retailSceneHalfResolutionDepthPrimary") + 0x10000, sv_core::sym!("g_retailSceneHalfResolutionDepthCompanion") + 0x10000, 0], (0x14, 0x48)),
            rva if rva == sv_core::sym!("CreateRetailSceneSmallWritableFloatTarget") + 0x10000 => (16, [sv_core::sym!("g_retailSceneSmallWritableFloatPrimary") + 0x10000, sv_core::sym!("g_retailSceneSmallWritableFloatCompanion") + 0x10000, 0], (0x29, 0x88)),
            rva if rva == sv_core::sym!("CreateRetailSceneTailPrimaryColorTarget") + 0x10000 => (17, [sv_core::sym!("g_retailSceneTailPrimaryColorTarget") + 0x10000, sv_core::sym!("g_retailSceneTailPrimaryColorCompanion") + 0x10000, 0], (0, 0xa8)),
            rva if rva == sv_core::sym!("CreateRetailSceneTailSecondColorTarget") + 0x10000 => (18, [sv_core::sym!("g_retailSceneTailSecondColorTarget") + 0x10000, sv_core::sym!("g_retailSceneTailSecondColorCompanion") + 0x10000, 0], (0, 0xa8)),
            rva if rva == sv_core::sym!("CreateRetailSceneTileWritableTexture") + 0x10000 => (19, [sv_core::sym!("g_retailSceneTileFormat10Primary") + 0x10000, sv_core::sym!("g_retailSceneTileFormat10Companion") + 0x10000, 0], (0x10, 0x88)),
            rva if rva == sv_core::sym!("CreateRetailSceneSecondTileTarget") + 0x10000 => (20, [sv_core::sym!("g_retailSceneSecondTileTarget") + 0x10000, sv_core::sym!("g_retailSceneSecondTileTargetCompanion") + 0x10000, 0], (0x29, 0x88)),
            rva if rva == sv_core::sym!("CreateRetailSceneOptionalTileTarget") + 0x10000 => (21, [sv_core::sym!("g_retailSceneOptionalTileTargetPrimary") + 0x10000, sv_core::sym!("g_retailSceneOptionalTileTargetCompanion") + 0x10000, 0], (0x2a, 0x88)),
            rva if rva == sv_core::sym!("CreateRetailSceneTailTextureA4A0") + 0x10000 => (22, [sv_core::sym!("g_retailSceneTailTextureA4A0") + 0x10000, sv_core::sym!("g_retailSceneTailTextureA4A0Companion") + 0x10000, 0], (0x3e, 0x88)),
            rva if rva == sv_core::sym!("CreateRetailSceneTailTextureA4B0") + 0x10000 => (23, [sv_core::sym!("g_retailSceneTailTextureA4B0") + 0x10000, sv_core::sym!("g_retailSceneTailTextureA4B0Companion") + 0x10000, 0], (0x1f, 0x88)),
            rva if rva == sv_core::sym!("CreateRetailSceneTailTextureA4C0") + 0x10000 => (24, [sv_core::sym!("g_retailSceneTailTextureA4C0") + 0x10000, sv_core::sym!("g_retailSceneTailTextureA4C0Companion") + 0x10000, 0], (0x1f, 0x88)),
            rva if rva == sv_core::sym!("CreateRetailSceneTailTextureA4D0") + 0x10000 => (25, [sv_core::sym!("g_retailSceneTailTextureA4D0") + 0x10000, sv_core::sym!("g_retailSceneTailTextureA4D0Companion") + 0x10000, 0], (0x29, 0x88)),
            rva if rva == sv_core::sym!("CreateRetailSceneTailTextureA4E0") + 0x10000 => (26, [sv_core::sym!("g_retailSceneTailTextureA4E0") + 0x10000, sv_core::sym!("g_retailSceneTailTextureA4E0Companion") + 0x10000, 0], (0x3e, 0x88)),
            _ => bail!("unrecognized scene producer {site:#x}"),
        };
        let fields = unsafe { description.read_unaligned() };
        let word = |offset| u16::from_le_bytes([fields[offset], fields[offset + 1]]);
        let clear_input = if expected.0 == 0x14 {
            let [depth, stencil] = unsafe { clear.cast::<[u32; 2]>().read_unaligned() };
            let expected_stencil = if site == sv_core::sym!("CreateRetailSceneHalfResolutionDepthPair") + 0x10000 { 0 } else { 7 };
            ensure!([depth, stencil] == [0, expected_stencil], "unexpected paired depth clear at {site:#x}");
            [depth, stencil, 0, 0]
        } else {
            unsafe { clear.read_unaligned() }.map(f32::to_bits)
        };
        ensure!(
            (fields[7] == expected.0 || (expected.0 == 0 && matches!(fields[7], 0x18 | 0x1a)))
                && usage_flags == expected.1
                && producer_scalar == if index >= 3 { 0 } else { 128.0f32.to_bits() },
            "unexpected scene producer inputs at {site:#x}"
        );
        let inputs = (fields, usage_flags, clear_input, producer_scalar);
        let description = TitleAttachmentDesc {
            extent: vk::Extent2D {
                width: u32::from(word(0)),
                height: u32::from(word(2)),
            },
            layers: word(4),
            kind: fields[6],
            format: fields[7],
            layout_request: fields[8],
            sample_mode: fields[9],
            mip_levels: fields[10],
            options: word(11),
            option_byte: fields[13],
            usage_flags,
            clear: if expected.0 == 0x14 {
                StartupClear::Depth(f32::from_bits(clear_input[0]))
            } else {
                StartupClear::Color(clear_input.map(f32::from_bits))
            },
        };
        let previous = slots.map(|rva| {
            if rva == 0 {
                return 0;
            }
            unsafe { image.add(rva).cast::<usize>().read_unaligned() }
        });
        let output_generation = OUTPUT.with_borrow(|output| -> Result<_> {
            let output = output.as_ref().context("missing initial-thread output")?;
            let output = output._output.lock().ok().context("scene output lock poisoned")?;
            Ok(output.generation())
        })?;
        if site == sv_core::sym!("CreateRetailStartupPackedColorTarget") + 0x10000 {
            // Format 0x56: CPU view record + native A1R5G5B5 backing and R16_UINT
            // companion. Format, extent, usage and clear come from the engine
            // description above; no shader evidence is needed to realize it.
            return publish_packed_scene(description, inputs, previous, output_generation, image.addr());
        }
        let mut owners = SCENE_TARGETS.lock().ok().context("scene owner lock poisoned")?;
        let owner = &mut owners[index];
        if let Some(owner) = owner.as_ref() {
            ensure!(
                owner.output_generation == output_generation
                    && owner.inputs == inputs
                    && previous == owner.publication,
                "scene target at {site:#x} needs retirement before replacement"
            );
            return Ok(std::ptr::from_ref(&owner.publication).addr());
        }
        ensure!(previous == [0; 3], "foreign scene target at {site:#x}");
        let target = with_startup_device(|instance, physical, device| unsafe {
            SceneTargetBatch::create(instance, physical, device, &[description])
        });
        let target = match target {
            Ok(target) => target,
            Err(error) => {
                eprintln!("SkylineVice scene target {site:#x} failed: {error:#}");
                return Ok(0);
            }
        };
        let binding = &target.targets()[0];
        let primary = binding.primary();
        let companion = binding.companion();
        let sampled = binding.sampled_companion();
        ensure!(
            sampled.is_some() == (index < 3),
            "unexpected scene companion count at {site:#x}"
        );
        let publication = [
            primary.title,
            companion.title,
            sampled.as_ref().map_or(0, |view| view.title),
        ];
        eprintln!(
            "SkylineVice scene target {site:#x} {}x{} format {:#x} usage {usage_flags:#x}, image {:?}, primary {:?}, companion {:?}, sampled {:?}",
            description.extent.width, description.extent.height, description.format,
            primary.image, primary.view, companion.view, sampled.map(|view| view.view),
        );
        // A fresh immutable publication, including after scene13 logical retirement.
        // Never rebuild an image behind descriptors held by an old recording.
        let published = Box::new(PublishedSceneTarget::new(
            output_generation, inputs, publication, Arc::new(target),
        )?);
        if index == 10 {
            // 042382E9 publishes the second MV-14 attachment. SceneTarget::describe
            // gives its primary COLOR_ATTACHMENT | SAMPLED and adds STORAGE to
            // the shared image for the companion. Neither requires TRANSFER_DST.
            let primary = published.target.targets()[0].primary();
            let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::STORAGE;
            let lease: crate::startup_reader_chokes::Lease = published.target.clone();
            crate::startup_reader_chokes::register_fresh_target(
                fresh_scene_attachment(image.addr(), "scene-10", &primary, usage)?,
                &lease,
            )?;
        }
        let address = std::ptr::from_ref(&published.publication).addr();
        *owner = Some(published);
        Ok(address)
    })
    .unwrap_or(usize::MAX)
}


fn fresh_scene_attachment(
    image_base: usize,
    owner: &'static str,
    primary: &crate::startup_targets::AttachmentBinding<'_>,
    usage: vk::ImageUsageFlags,
) -> Result<crate::startup_reader_chokes::FreshTarget> {
    let clear = match (primary.format, primary.clear) {
        (vk::Format::R16G16B16A16_SFLOAT, StartupClear::Color(value)) => value,
        // fresh_clear_value can represent only zero on an integer attachment.
        (vk::Format::R32_UINT, StartupClear::UintColor([0, 0, 0, 0])) => [0.0; 4],
        (format, value) => bail!("{owner}: unsupported creation clear {value:?} for {format:?}"),
    };
    Ok(crate::startup_reader_chokes::FreshTarget {
        owner,
        image_base,
        image: *primary.image,
        image_type: vk::ImageType::TYPE_2D,
        format: primary.format,
        extent: vk::Extent3D { width: primary.extent.width, height: primary.extent.height, depth: 1 },
        range: primary.range,
        usage,
        clear: Some(clear),
    })
}

/// r306: the packed scene image receives no initial data. Queue its first initialisation to the
/// engine's creation clear (flags & 0x60, white for this producer) for the next frame begin, so a
/// sampled read inside an open scope never finds it UNDEFINED.
fn register_fresh_packed_scene(image: usize, published: &PublishedPackedScene) -> Result<()> {
    let primary = published.target.primary();
    let clear = match primary.clear {
        StartupClear::Color(value) if published.inputs.1 & 0x60 != 0 => Some(value),
        _ => None,
    };
    let lease: crate::startup_reader_chokes::Lease = published.target.clone();
    crate::startup_reader_chokes::register_fresh_target(
        crate::startup_reader_chokes::FreshTarget {
            owner: "packed-scene",
            image_base: image,
            image: *primary.image,
            image_type: vk::ImageType::TYPE_2D,
            format: primary.format,
            extent: vk::Extent3D { width: primary.extent.width, height: primary.extent.height, depth: 1 },
            range: primary.range,
            usage: published.target.image_usage(),
            clear,
        },
        &lease,
    )
}

/// Native owner for the engine's packed tinted-shadow target (site 0x04247561).
/// Returns the address of `[primary record, writable companion]`, or 0 for the
/// stock null route when the device cannot realize the engine's description.
/// No lock is held while Vulkan objects are created.
fn publish_packed_scene(
    description: TitleAttachmentDesc,
    inputs: ([u8; 14], u32, [u32; 4], u32),
    previous: [usize; 3],
    output_generation: u64,
    image: usize,
) -> Result<usize> {
    {
        let owner = PACKED_SCENE.lock().ok().context("packed scene owner lock poisoned")?;
        if let Some(owner) = owner.as_ref() {
            ensure!(
                owner.output_generation == output_generation
                    && owner.inputs == inputs
                    && previous[..2] == owner.publication,
                "packed scene target needs retirement before replacement"
            );
            return Ok(owner.publication_address());
        }
    }
    ensure!(previous[..2] == [0; 2], "foreign packed scene target");
    ensure!(
        PackedSceneTarget::accepts(&description),
        "unexpected packed scene description {description:?}"
    );
    let target = with_startup_device(|instance, physical, device| unsafe {
        PackedSceneTarget::create(instance, physical, device, description)
    });
    let target = match target {
        Ok(target) => target,
        Err(error) => {
            eprintln!("SkylineVice packed scene target failed: {error:#}");
            return Ok(0);
        }
    };
    let published = PublishedPackedScene::new(
        output_generation,
        inputs,
        target,
        &PackedVtables::from_image(image),
    );
    register_fresh_packed_scene(image, &published)?;
    let mut owner = PACKED_SCENE.lock().ok().context("packed scene owner lock poisoned")?;
    ensure!(owner.is_none(), "packed scene target raced a second publication");
    eprintln!(
        "SkylineVice packed scene target {}x{} format {:#x} usage {:#x}: record {:#x}, companion {:#x}",
        description.extent.width,
        description.extent.height,
        description.format,
        description.usage_flags,
        published.publication[0],
        published.publication[1],
    );
    let address = published.publication_address();
    *owner = Some(published);
    Ok(address)
}

/// Resolves the regular-renderer AnimImgFilter binding from the retained mounted
/// startup catalog. The caller must take the original stock call on false.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_bind_regular_anim_img_filter() -> bool {
    effect_bridge("regular renderer AnimImgFilter", || {
        let output_generation = initial_scene_output_generation()?;
        let mut archive = ARCHIVE_STARTUP
            .lock()
            .map_err(|_| anyhow::anyhow!("archive owner lock poisoned"))?;
        let archive = archive.as_mut().context("missing native archive bank")?;
        let effects = archive.composition.effects.as_ref().context("missing mounted FXDB")?;
        let effect = effects
            .readiness
            .effect("AnimImgFilter")
            .context("You must register 'AnimImgFilter'")?;
        let bytes = effects.readiness.catalog().bytes();
        let technique = effect
            .techniques
            .iter()
            .find(|entry| name_hash(&bytes[entry.name.clone()]) == 0x785e_039c)
            .map(|entry| entry.ordinal as u8);
        let semantics = [
            (3, 0x0a72_162c),
            (0, 0x3150_8b23),
            (0, 0xea2c_7fd4),
            (0, 0xf149_646c),
            (0, 0xb6f5_e0da),
            (0, 0x6449_55d7),
            (0, 0xf3f4_2823),
        ]
        .map(|(class, hash)| effects.semantics.lookup(class, hash));
        let bindings = AnimImgFilterBindings {
            output_generation,
            effect_ordinal: effect.ordinal,
            technique,
            semantics,
        };

        if let Some(previous) = &archive.composition.anim_img_filter {
            ensure!(
                previous.output_generation == bindings.output_generation
                    && previous.effect_ordinal == bindings.effect_ordinal
                    && previous.technique == bindings.technique
                    && previous.semantics == bindings.semantics,
                "AnimImgFilter owner changed before retirement"
            );
            return Ok(());
        }
        eprintln!(
            "SkylineVice bound regular renderer AnimImgFilter effect {}: technique {:02x}, semantic IDs {:04x?}",
            bindings.effect_ordinal,
            bindings.technique.unwrap_or(0xff),
            bindings.semantics.map(|id| id.map_or(0, SemanticId::value)),
        );
        archive.composition.anim_img_filter = Some(bindings);
        Ok(())
    })
}

/// Returns 0 for the original missing-registration path, 1 for native
/// publication, or 2 for an unsupported or failed native operation.
///
/// # Safety
/// The matched title call supplies its image base and original footage owner.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bind_regular_footage(
    owner: *const u8,
    image: *const u8,
) -> u32 {
    effect_bridge_result("regular renderer postfx_footage", || {
        ensure!(
            owner == unsafe { image.add(sv_core::sym!("g_retailPostFxFootageOwner") + 0x10000) },
            "unexpected footage owner"
        );
        let generation = initial_scene_output_generation()?;
        let mut archive = ARCHIVE_STARTUP
            .lock()
            .map_err(|_| anyhow::anyhow!("archive owner lock poisoned"))?;
        let archive = archive.as_mut().context("missing native archive bank")?;
        let effects = archive.composition.effects.as_ref().context("missing mounted FXDB")?;
        let Some(effect) = effects.readiness.effect("postfx_footage") else {
            return Ok(0);
        };
        for offset in [0, 0x60, 0x68] {
            ensure!(
                unsafe { owner.add(offset).cast::<u64>().read_unaligned() } == 0,
                "foreign footage publication at owner+{offset:#x}"
            );
        }
        if let Some(previous) = &archive.composition.footage {
            ensure!(previous.generation == generation, "footage generation changed before retirement");
            return Ok(1);
        }
        let footage = crate::startup_footage::FootageOwner::prepare(
            generation, &effects.readiness, effect, &effects.semantics,
        )?;
        footage.report();
        archive.composition.footage = Some(footage);
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 runs the stock registration (including its missing-effect assertion).
/// 1 publishes the mounted CPU effect. 2 is a terminal native failure.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_bind_startup_bink() -> u32 {
    effect_bridge_result("startup rage_bink registration", || {
        let mut archive = ARCHIVE_STARTUP
            .lock()
            .map_err(|_| anyhow::anyhow!("archive owner lock poisoned"))?;
        let archive = archive.as_mut().context("missing native archive bank")?;
        let effects = archive.composition.effects.as_ref().context("missing mounted FXDB")?;
        let Some(binding) = BinkEffect::prepare(&effects.readiness, &effects.semantics)? else {
            return Ok(0);
        };
        if let Some(previous) = &archive.composition.bink_effect {
            ensure!(*previous == binding, "rage_bink publication changed before retirement");
            return Ok(1);
        }
        eprintln!(
            "SkylineVice bound mounted rage_bink effect {}: selectors {:?}, semantic IDs {:04x?}",
            binding.ordinal,
            binding.passes.each_ref().map(|pass| pass.technique),
            binding.semantics.map(|id| id.map_or(0, SemanticId::value)),
        );
        archive.composition.bink_effect = Some(binding);
        Ok(1)
    })
    .unwrap_or(2)
}

/// 0 selects the stock cache tail. 1 publishes the four native CPU views.
/// 2 is a terminal native failure. The later video draw requires its own binding.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_prepare_startup_bink_views() -> u32 {
    effect_bridge_result("startup rage_bink pass views", || {
        let mut archive = ARCHIVE_STARTUP
            .lock()
            .map_err(|_| anyhow::anyhow!("archive owner lock poisoned"))?;
        let archive = archive.as_mut().context("missing native archive bank")?;
        let Some(effect) = archive.composition.bink_effect.as_ref() else {
            return Ok(0);
        };
        let tail = archive.composition.default_tail.as_ref().context("missing startup vertex publication")?;
        let vertex_slot = tail.vertex_slots.iter()
            .find_map(|&(destination, slot)| (destination == VERTEX_RECIPE_DESTINATION).then_some(slot))
            .context("missing Bink vertex declaration slot")?;
        ensure!(tail.prepared.registrations().iter().any(|entry| matches!(
            entry,
            RecipeRegistration::Vertex { destination, key }
                if *destination == VERTEX_RECIPE_DESTINATION && key.words == VERTEX_RECIPE_WORDS
        )), "Bink vertex declaration changed");
        let views = BinkPassViews::prepare(
            effect,
            vertex_slot,
            StartupSamplerAndBlend::new().blends[1],
            RETAIL_DEPTH_ONLY_DEFAULTS[6],
            RETAIL_RASTER_DEFAULTS[1],
        );
        if let Some(previous) = &archive.composition.bink_views {
            ensure!(*previous == views, "rage_bink views changed before retirement");
            return Ok(1);
        }
        let effects = archive.composition.effects.as_ref().context("missing rage_bink shader catalog")?;
        archive.composition.bink_draws = Some(crate::startup_bink_draw::DrawPasses::prepare(&effects.readiness, effect)?);
        eprintln!("SkylineVice published native rage_bink pass views: {views:?}");
        archive.composition.bink_views = Some(views);
        Ok(1)
    })
    .unwrap_or(2)
}

/// Guard the first admitted video-frame path before its legacy resource use.
/// 0 selects stock and either other result requires a terminal stop.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_startup_bink_native_owner() -> u32 {
    effect_bridge_result("rage_bink video frame", || {
        let archive = ARCHIVE_STARTUP
            .lock()
            .map_err(|_| anyhow::anyhow!("archive owner lock poisoned"))?;
        Ok(u32::from(archive.as_ref().is_some_and(|archive| archive.composition.bink_effect.is_some())))
    })
    .unwrap_or(2)
}

/// # Safety
/// The byte-checked initial-thread registration call supplies the mapped title image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_bink_script_effect(image: *const u8) -> u32 {
    effect_bridge_result("startup bink_script_utils registration", || {
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let byte = |rva| unsafe { image.add(rva).read() };
        let mut archive = ARCHIVE_STARTUP.lock().ok().context("archive owner lock poisoned")?;
        let archive = archive.as_mut().context("missing native archive bank")?;
        let effects = archive.composition.effects.as_ref().context("missing mounted FXDB")?;
        if effects.readiness.effect("bink_script_utils").is_none() {
            return Ok(0);
        }
        let secondary = byte(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000);
        let secondary_format = || word(sv_core::sym!("RendererConfiguredSecondaryColorFormat") + 0x10000) as u8;
        let policy_format = if secondary & byte(sv_core::sym!("RendererHdrOutputEnable") + 0x10000) != 0 {
            secondary_format()
        } else {
            let slot = word(sv_core::sym!("RetailBinkPrimaryDisplayPolicyIndex") + 0x10000) as usize;
            ensure!(slot < 4, "invalid Bink primary display policy index");
            word(sv_core::sym!("RetailOutputFormatPolicyTable") + 0x10000 + 40 * slot + 0x20) as u8
        };
        let formats = BinkScriptOutputFormats {
            policy_format,
            final_format: if secondary == 0 { 0x1c } else { secondary_format() },
        };
        let binding = BinkScriptEffect::prepare(Arc::clone(&effects.readiness), &effects.semantics, formats)?;
        ensure!(binding.recipes().iter().all(|recipe| binding.pass(*recipe).is_some()),
            "Bink script recipes do not resolve under the mounted owner");
        if let Some(previous) = &archive.composition.bink_script {
            ensure!(previous.recipes() == binding.recipes(), "Bink script output recipes changed before retirement");
            return Ok(1);
        }
        eprintln!(
            "SkylineVice published mounted bink_script_utils effect {}, technique {}, semantic {:04x}, {:?}",
            binding.effect_ordinal, binding.technique_ordinal,
            binding.input_semantic.map_or(0, SemanticId::value), formats,
        );
        archive.composition.bink_script = Some(binding);
        Ok(1)
    })
    .unwrap_or(2)
}

fn initial_scene_output_generation() -> Result<u64> {
    OUTPUT.with_borrow(|output| {
        let output = output.as_ref().context("missing initial-thread output")?;
        let output = output._output.lock().ok().context("scene output lock poisoned")?;
        Ok(output.generation())
    })
}

/// # Safety
/// The matched scheduler supplies the real slot, record address and image.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reserve_regular_context(
    ordinal: u32,
    record: usize,
    image: *const u8,
) -> u32 {
    effect_bridge_result("regular mode-zero context reserve", || {
        let bank = unsafe { image.add((sv_core::sym!("OutputSkylineviceReserveRegularContextImageOperand8") + 0x10000)) };
        let record = NonZeroUsize::new(record).context("missing title scheduler record")?;
        ensure!(ordinal < 4 && record.get() == unsafe { bank.add(ordinal as usize * 0x40) }.addr(),
            "unexpected title scheduler slot");
        let mode = unsafe { image.add((sv_core::sym!("OutputSkylineviceReserveRegularContextImageOperand9") + 0x10000)).read() };
        for offset in [0x28, 0x30] {
            ensure!(
                unsafe { (record.get() as *const u8).add(offset).cast::<usize>().read_unaligned() } == 0,
                "legacy regular renderer context already published at record+{offset:#x}"
            );
        }
        let mut pool = REGULAR_CONTEXT_POOL.lock()
            .map_err(|_| anyhow::anyhow!("regular context pool lock poisoned"))?;
        let bank = NonZeroUsize::new(bank.addr()).context("missing title context record bank")?;
        let owner = pool.get_or_insert_with(|| ModeZeroWorkerPool::new(bank));
        owner.reserve_mode(ordinal, record, mode)?;
        eprintln!("SkylineVice reserved regular renderer context {ordinal} mode {mode} for record {record:#x}");
        Ok(u32::from(mode) + 1)
    })
    .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_attach_regular_context(ordinal: u32, record: usize) -> bool {
    effect_bridge("regular mode-zero context attach", || {
        let record = NonZeroUsize::new(record).context("missing title scheduler record")?;
        REGULAR_CONTEXT_KEY.with_borrow_mut(|active| {
            ensure!(active.is_none(), "regular context already attached to this child");
            let mut pool = REGULAR_CONTEXT_POOL.lock()
                .map_err(|_| anyhow::anyhow!("regular context pool lock poisoned"))?;
            let key = pool.as_mut().context("missing reserved context pool")?.attach(ordinal, record)?;
            *active = Some(key);
            eprintln!("SkylineVice attached regular renderer context {ordinal} on {:?}", std::thread::current().id());
            Ok(())
        })
    })
}

#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_detach_regular_context() -> bool {
    effect_bridge("regular mode-zero context detach", || {
        REGULAR_CONTEXT_KEY.with_borrow_mut(|active| {
            if let Some(key) = *active {
                let mut pool = REGULAR_CONTEXT_POOL.lock()
                    .map_err(|_| anyhow::anyhow!("regular context pool lock poisoned"))?;
                pool.as_mut().context("missing reserved context pool")?.detach(key)?;
                *active = None;
            }
            Ok(())
        })
    })
}

/// 08BBCA15 follows the title's worker join. The reservation at 08BD1488
/// leaves both guest renderer lanes empty and the pool owns their commands.
///
/// # Safety
/// The shutdown owner supplies the live mapped image and the joined worker's
/// scheduler record. The record bank stays mapped through this call.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_retire_regular_context(
    ordinal: u32,
    record: usize,
    image: *const u8,
) -> bool {
    effect_bridge("regular mode-zero context retire", || {
        let record = NonZeroUsize::new(record).context("missing title scheduler record")?;
        ensure!(!image.is_null() && ordinal < 4, "unexpected title scheduler slot");
        let slot = unsafe {
            image.add(sv_core::sym!("OutputSkylineviceReserveRegularContextImageOperand8")
                + 0x10000 + ordinal as usize * 0x40)
        };
        ensure!(slot.addr() == record.get(), "unexpected title scheduler record {record:#x} for slot {ordinal}");
        for offset in [0x28, 0x30] {
            let legacy = unsafe { slot.add(offset).cast::<usize>().read_unaligned() };
            ensure!(
                legacy == 0,
                "cannot retire legacy regular renderer context {legacy:#x} at {record:#x}+{offset:#x}"
            );
        }
        let [companion, primary] = {
            let mut pool = REGULAR_CONTEXT_POOL.lock()
                .map_err(|_| anyhow::anyhow!("regular context pool lock poisoned"))?;
            pool.as_mut().context("missing reserved context pool")?
                .retire_record_after_join(ordinal, record)?
        };
        // FrameCommands can wait on real fences. Release the pool lock first.
        drop(companion);
        drop(primary);
        eprintln!("SkylineVice retired regular renderer context {ordinal} after join for record {record:#x}");
        Ok(())
    })
}

/// # Safety
/// The pinned producer supplies its live description, usage and initial
/// publication. The stage installs this call only at the checked owner sites.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_scene_mips(
    site: usize,
    description: *const [u8; 14],
    previous: usize,
    usage: u32,
) -> usize {
    effect_bridge_result("startup scene mips", || {
        let (index, levels, option, format, native_format) = match site {
            rva if rva == sv_core::sym!("CreateRetailStartupSceneMipChain") + 0x10000 => (0, 6, 0x10, 0x1a, vk::Format::B10G11R11_UFLOAT_PACK32),
            rva if rva == sv_core::sym!("CreateRetailStartupHalfResolutionMipChain") + 0x10000 => (1, 5, 0x10, 0x1a, vk::Format::B10G11R11_UFLOAT_PACK32),
            rva if rva == sv_core::sym!("CreateRetailStartupHalfResolutionMipChainSibling") + 0x10000 => (2, 5, 0, 0x1a, vk::Format::B10G11R11_UFLOAT_PACK32),
            // Engine format 0x36 maps to AGC 0x0D, also identified by the
            // pinned TextureFormat table. Each producer has its own slot.
            rva if rva == sv_core::sym!("CreateRetailStartupSmallFloatMipChain") + 0x10000 => (3, 5, 0x10, 0x36, vk::Format::R16_SFLOAT),
            rva if rva == sv_core::sym!("CreateRetailStartupSmallFloatMipChainSibling") + 0x10000 => (4, 5, 0x10, 0x36, vk::Format::R16_SFLOAT),
            _ => bail!("unrecognized scene mip producer {site:#x}"),
        };
        let fields = unsafe { description.read_unaligned() };
        ensure!(
            usage == 0x88 && fields[4..] == [1, 0, 1, format, 0xff, 0, levels, 0, 0, option],
            "unexpected scene mip inputs at {site:#x}: {fields:02x?}, usage {usage:#x}"
        );
        let extent = scene_extent(&fields);
        let generation = initial_scene_output_generation()?;
        let mut owners = SCENE_MIPS.lock().ok().context("scene mip owner lock poisoned")?;
        let owner = &mut owners[index];
        let current = owner.as_ref().map_or(0, |chain| std::ptr::from_ref(chain.sampled_chain()).addr());
        ensure!(previous == current, "foreign scene mip publication at {site:#x}");
        let chain = with_startup_device(|instance, physical, device| unsafe {
            SceneMipChain::get_or_create(owner, instance, physical, device, generation,
                SceneMipShape { extent, format: native_format, levels: levels.into() })
        })?;
        eprintln!(
            "SkylineVice scene mip chain {site:#x} {}x{} {levels} levels, image {:?}, chain {:?}, {} sampled and {} writable mip views",
            extent.width, extent.height, chain.image(), chain.sampled_chain(),
            chain.sampled_mips().len(), chain.storage_mips().len(),
        );
        Ok(std::ptr::from_ref(chain.sampled_chain()).addr())
    })
    .unwrap_or(usize::MAX)
}


/// Publishes both writable mip views used by the pass at ELF 0x0315E9B0–0x0315EA39.
///
/// # Safety
/// The pinned site supplies a readable image recipe and mapped title image base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_scene_rw_mips(
    description: *const [u8; 14],
    usage: u32,
    image: *const u8,
) -> usize {
    effect_bridge_result("startup writable scene mips", || {
        let fields = unsafe { description.read_unaligned() };
        ensure!(usage == 0x88 && fields[4..] == [1, 0, 1, 0x29, 0xff, 0, 2, 0, 0, 0x10],
            "unexpected writable scene mip description {fields:02x?}");
        let previous = [sv_core::sym!("g_retailSceneWritableFloatMipBacking") + 0x10000, sv_core::sym!("g_retailSceneWritableFloatMipZero") + 0x10000, sv_core::sym!("g_retailSceneWritableFloatMipOne") + 0x10000]
            .map(|rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() });
        let generation = initial_scene_output_generation()?;
        let mut owner = SCENE_RW_MIPS.lock().ok().context("startup writable scene mip lock poisoned")?;
        let (chain, publication) = &mut *owner;
        ensure!(previous == *publication, "foreign writable scene mip publication");
        ensure!(previous == match chain.as_ref() {
            Some(owner) => owner.writable_publication()?,
            None => [0; 3],
        }, "writable scene mip publication does not match owner");
        let extent = scene_extent(&fields);
        let shape = SceneMipShape { extent, format: vk::Format::R32_SFLOAT, levels: 2 };
        let chain = with_startup_device(|instance, physical, device| unsafe {
            SceneMipChain::get_or_create_writable(chain, instance, physical, device, generation, shape)
        })?;
        *publication = chain.writable_publication()?;
        eprintln!("SkylineVice scene writable mips {}x{} image {:?}, mip bindings {:?}",
            extent.width, extent.height, chain.image(), chain.storage_mips());
        Ok(std::ptr::from_ref(publication).addr())
    })
    .unwrap_or(usize::MAX)
}

/// The scene-tail attachment producers: (registry index, engine format, usage,
/// option byte, options word) by PE call site.
fn scene_attachment_site(site: usize) -> Result<(usize, u8, u32, u8, u8)> {
    Ok(match site {
            rva if rva == sv_core::sym!("ArenaAttachAnchor706") + 0x10000 => (0, 0x1a, 0x28, 0, 0),
            rva if rva == sv_core::sym!("CreateRetailStartupFullResolutionSceneDepth") + 0x10000 => (1, 0x14, 0x48, 2, 1),
            rva if rva == sv_core::sym!("CreateRetailStartupFloatSceneAttachment") + 0x10000 => (2, 0x29, 0x28, 3, 0),
            rva if rva == sv_core::sym!("CreateRetailSceneOptionalDisplayDepth") + 0x10000 => (3, 0x14, 0x48, 0, 0),
            rva if rva == sv_core::sym!("CreateRetailSceneRg16Attachment") + 0x10000 => (4, 0x22, 0x28, 0, 0),
            rva if rva == sv_core::sym!("construct_scene_depth_backing") + 0x10000 => (5, 0x14, 0x148, 2, 1),
            rva if rva == sv_core::sym!("CreateRetailSceneModeSelectedColorTarget") + 0x10000 => (6, 0x1a, 0xa8, 0x10, 0),
            rva if rva == sv_core::sym!("CreateRetailSceneOutputExtentColorAttachment") + 0x10000 => (7, 0x1c, 0x28, 3, 0),
            rva if rva == sv_core::sym!("CreateRetailSceneTailColorAttachmentFirst") + 0x10000 => (8, 0x1d, 0x128, 3, 0),
            rva if rva == sv_core::sym!("CreateRetailSceneTailColorAttachmentSecond") + 0x10000 => (9, 0x1c, 0x128, 3, 0),
            rva if rva == sv_core::sym!("CreateRetailSceneTailColorAttachmentThird") + 0x10000 => (10, 0x1c, 0x128, 3, 0),
            rva if rva == sv_core::sym!("CreateRetailScene256SquareFormat0AAttachment") + 0x10000 => (11, 0x0a, 0x28, 0, 0),
            rva if rva == sv_core::sym!("CreateRetailScene256SquareFormat1AAttachment") + 0x10000 => (12, 0x1a, 0x28, 0, 0),
            rva if rva == sv_core::sym!("CreateRetailScene256SquareFormat22Attachment") + 0x10000 => (13, 0x22, 0x28, 0, 0),
            rva if rva == sv_core::sym!("CreateRetailScene64By2Attachment") + 0x10000 => (14, 0x1a, 0x28, 0, 0),
            rva if rva == sv_core::sym!("CreateRetailScene127By128Attachment") + 0x10000 => (15, 0x23, 0x28, 0, 0),
            rva if rva == sv_core::sym!("CreateRetailScene64SquareAttachment") + 0x10000 => (16, 0x0a, 0x28, 0, 0),
            _ => bail!("unrecognized scene attachment producer {site:#x}"),
    })
}

/// r85 (Option 1 for the scene targets the regular selection holds in transient
/// mode 1). Stock shape (ELF, static): CreateRetailSceneOptionalDisplayDepth
/// `042384A0` (fmt 0x14, flags 0x48 -> `[0BF1A5C8]`, index 3) and
/// CreateRetailSceneOutputExtentColorAttachment `04238DFD` (fmt 0x1C, +0D = 3,
/// flags 0x28 -> `[0BF1A5C0]`, index 7) call 0386A690 with key `0x00BF0085`: the
/// transient-planner arm (`InitTransientTextureBackingNode` 040D4180, then
/// `BuildTransientDepthTargetWrapper` / `BuildTransientColorTargetWrapper`).
/// No console view exists at creation. The keyedtarget entry owner (admitted
/// return words `042384A5` / `04238E02`) publishes the native image under the
/// wrapper's backing (`[rec+8]`) in the shared transient registry. This adopts
/// that publication at the return cut: the record keys `SCENE_ATTACHMENTS[index]`,
/// the image and its attachment view come from the transient registry entry
/// (whose lease keeps them alive), and the format/extent/usage are checked against
/// the keyed recipe of that backing. A repeat call whose backing was re-published
/// (keyedtarget generation change) replaces the adopted image. A null record is
/// the stock failure path; anything else is logged and traps.
/// r290: index 5 (reconstruction depth, return cut `0423863B` after 01BCA250) is adopted from
/// the texfamily record instead (`adopt_texfamily_scene_depth`).
///
/// # Safety
/// Called from the byte-checked return cut with RAX of the stock call, the
/// pushed usage word and the mapped image base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_adopt_scene_attachment(
    site: usize,
    record: usize,
    usage: u32,
    image: *const u8,
) -> usize {
    let result = (|| -> Result<usize> {
        let (index, format, expected_usage, option, options) = scene_attachment_site(site)?;
        ensure!(matches!(index, 3 | 5 | 7), "scene producer {site:#x} (index {index}) is not adopted from engine records");
        if record == 0 {
            let factory = if index == 5 { "BuildDepthTargetView 01BCA250 (04238636)" } else { "keyed factory 0386A690" };
            eprintln!("SkylineVice scene attachment {site:#x}: stock {factory} returned null (original failure path)");
            return Ok(0);
        }
        ensure!(usage == expected_usage, "scene producer {site:#x} pushed usage {usage:#x}, expected {expected_usage:#x}");
        if index == 5 {
            return adopt_texfamily_scene_depth(site, record, usage, image, (format, option, options));
        }
        let backing = unsafe { (record as *const usize).add(1).read_unaligned() };
        let texture = startup_transient_transition::TEXTURES
            .lock()
            .ok()
            .context("transient texture owner lock poisoned")?
            .get(&(image.addr(), backing))
            .cloned()
            .with_context(|| format!(
                "scene record {record:#x} at {site:#x}: backing {backing:#x} has no keyedtarget publication (admitted return word?)"))?;
        let info = crate::startup_prim_keyedtarget::keyed_image_info(image.addr(), backing, texture.image)?
            .with_context(|| format!("scene backing {backing:#x} has no keyed recipe for image {:?}", texture.image))?;
        let view = texture.views.attachment
            .with_context(|| format!("scene backing {backing:#x} was published without an attachment view"))?;
        // r104: the attachment view is restricted (VkImageViewUsageCreateInfo) to the
        // attachment usage; every sampling descriptor gets the keyed SAMPLED view,
        // which must be the plain image format with identity mapping over the
        // attachment's aspect (no fallback to the attachment view).
        let sample_view = scene_sample_view(index, backing, texture.views.sampled, &info)?;
        let desc = scene_keyed_desc(index, format, usage, option, options, info.extent)?;
        let spec = scene_keyed_spec(desc, info.format, info.usage, info.layers, info.mips)?;
        let generation = initial_scene_output_generation()?;
        let fields = scene_keyed_fields(desc);
        let mut owners = SCENE_ATTACHMENTS.lock().ok().context("scene attachment lock poisoned")?;
        if let Some(owner) = owners[index].as_ref() {
            ensure!(owner.target.binding().title == record && owner.generation == generation,
                "scene attachment {site:#x} returned record {record:#x}, adopted {:#x}: needs retirement before replacement",
                owner.target.binding().title);
            if *owner.target.binding().image == texture.image {
                return Ok(record);
            }
            // keyedtarget re-published the backing (stock re-initialised it in place).
        }
        let handle = texture.image;
        let target = SceneAttachment::from_record(crate::startup_targets::RecordSceneAttachment {
            record, image: handle, view, sample_view, spec, keep: Arc::clone(&texture.lease),
        });
        owners[index] = Some(PublishedSceneAttachment::new(generation, fields, target));
        eprintln!("SkylineVice scene attachment {site:#x} {}x{} format {format:#x} usage {usage:#x}, keyed engine record {record:#x} (backing {backing:#x}, passes {:#x}..={:#x}), image {handle:?} {:?}, view {view:?}, sample view {sample_view:?}",
            desc.extent.width, desc.extent.height, texture.first_pass, texture.last_pass, info.format);
        Ok(record)
    })();
    result.unwrap_or_else(|error| {
        sv_core::startup_guard_log::log_now(&format!("SkylineVice scene attachment adoption refused: {error:#}"));
        usize::MAX
    })
}

/// r290 (Option 1 for scene attachment 5, the reconstruction depth `[0BF1A428]`). Stock shape
/// (ELF, static): `042385FF call 01BC7E10` CreateColorTargetBacking (desc `[rbp-0E6h]`: format
/// 0x14, +0B = 1, +0D = 2; usage `r9d = 0x148` at 042385EF; existing = `[r15+8]` of the prior view)
/// returns the 96(+32)-byte backing, `04238636 call 01BCA250` BuildDepthTargetView over it returns
/// the 168-byte depth view record that `0423866A` publishes to `[0BF1A428]`. Both calls reach the
/// texfamily owner by their arguments (native D32S8 image, embedded sampled record at
/// backing+0x60 = `[backing+0x28]`, depth attachment record). This adopts the returned view record
/// at the return cut `0423863B`: the record keys `SCENE_ATTACHMENTS[5]`; the attachment view is the
/// record's texfamily view, the sample view the backing's embedded sampled record's view, and the
/// lease is the texfamily native image. A record texfamily does not know (stock declined) is
/// logged once and stock continues without a native owner.
fn adopt_texfamily_scene_depth(
    site: usize,
    record: usize,
    usage: u32,
    image: *const u8,
    (format, option, options): (u8, u8, u8),
) -> Result<usize> {
    use crate::startup_prim_texfamily::{Role, resolve_view};
    let base = image.addr();
    let Some((role, view, native, range)) = resolve_view(base, record) else {
        sv_core::startup_guard_log::observe_once("scene depth attachment 5 record without texfamily view", record as u64, || format!(
            "SkylineVice scene attachment {site:#x}: 01BCA250 record {record:#x} has no native texfamily view; stock continues without a native owner"));
        return Ok(record);
    };
    ensure!(role == Role::DepthAttachment && range.aspect_mask.contains(vk::ImageAspectFlags::DEPTH),
        "scene depth record {record:#x}: texfamily role {role:?} range {range:?} is not a depth attachment view");
    // Engine record shape (01BCA250 / texfamily `target_view`): +8 = backing; the backing's
    // embedded sampled record is `[backing+0x28]` (01BC7E10 usage bit 8, flags word 0x0014).
    let backing = unsafe { (record as *const usize).add(1).read_unaligned() };
    let sampled = if backing == 0 { 0 } else { unsafe { ((backing + 0x28) as *const usize).read_unaligned() } };
    let (sample_role, sample_view, sample_image, sample_range) = resolve_view(base, sampled).with_context(|| format!(
        "scene depth record {record:#x}: backing {backing:#x} embedded sampled record {sampled:#x} has no native texfamily view"))?;
    ensure!(
        sample_role == Role::Sampled && sample_image.image == native.image
            && sample_range.aspect_mask == vk::ImageAspectFlags::DEPTH && identity_mapping(native.swizzle)
            && sample_view != vk::ImageView::null(),
        "scene depth record {record:#x}: sampled record {sampled:#x} role {sample_role:?} image {:?} range {sample_range:?} \
         is not the plain depth-aspect identity view of image {:?}", sample_image.image, native.image
    );
    let desc = scene_keyed_desc(5, format, usage, option, options, native.extent)?;
    let spec = scene_keyed_spec(desc, native.format, native.usage, native.layers, native.mips)?;
    let generation = initial_scene_output_generation()?;
    let fields = scene_keyed_fields(desc);
    let handle = native.image;
    let shape = (native.format, native.extent);
    let mut owners = SCENE_ATTACHMENTS.lock().ok().context("scene attachment lock poisoned")?;
    if let Some(owner) = owners[5].as_ref() {
        let adopted = owner.target.binding().title;
        if adopted == record && owner.generation == generation && *owner.target.binding().image == handle {
            return Ok(record);
        }
        if adopted != record {
            // Stock replaced the view without the 064E70D1 release (which drops the native state
            // by key); the native state follows the engine.
            sv_core::startup_guard_log::observe_once("scene depth attachment 5 re-adopted", record as u64, || format!(
                "SkylineVice scene attachment {site:#x}: engine record {record:#x} replaces adopted {adopted:#x}"));
        }
    }
    let keep: Arc<dyn Send + Sync> = native;
    let target = SceneAttachment::from_record(crate::startup_targets::RecordSceneAttachment {
        record, image: handle, view, sample_view, spec, keep,
    });
    owners[5] = Some(PublishedSceneAttachment::new(generation, fields, target));
    eprintln!("SkylineVice scene attachment {site:#x} {}x{} format {format:#x} usage {usage:#x}, texfamily engine record {record:#x} (backing {backing:#x}, sampled {sampled:#x}), image {handle:?} {:?}, view {view:?}, sample view {sample_view:?}",
        shape.1.width, shape.1.height, shape.0);
    Ok(record)
}

/// Every component IDENTITY (or the explicit R/G/B/A it denotes).
fn identity_mapping(m: vk::ComponentMapping) -> bool {
    use vk::ComponentSwizzle as C;
    [(m.r, C::R), (m.g, C::G), (m.b, C::B), (m.a, C::A)].into_iter().all(|(c, own)| c == C::IDENTITY || c == own)
}

/// r104: the sample role of an adopted keyed scene attachment. Refuses (naming
/// the values) a texture without a SAMPLED view, or one whose SAMPLED view is not
/// the plain image format with identity mapping and the attachment's aspect
/// (colour 7: COLOR; depth 3: DEPTH, the keyed sampled aspect of a depth recipe).
fn scene_sample_view(
    index: usize,
    backing: usize,
    sampled: Option<vk::ImageView>,
    info: &crate::startup_prim_keyedtarget::KeyedImageInfo,
) -> Result<vk::ImageView> {
    let view = sampled.with_context(|| format!(
        "scene attachment {index} backing {backing:#x} was published without a SAMPLED view"))?;
    let aspect = if index == 3 { vk::ImageAspectFlags::DEPTH } else { vk::ImageAspectFlags::COLOR };
    ensure!(
        identity_mapping(info.sampled_swizzle) && info.sampled_aspect == aspect,
        "scene attachment {index} backing {backing:#x}: SAMPLED view {view:?} format {:?} mapping {:?} aspect {:?} is not the plain {:?} identity view with aspect {aspect:?}",
        info.format, info.sampled_swizzle, info.sampled_aspect, info.format
    );
    ensure!(view != vk::ImageView::null(), "scene attachment {index} backing {backing:#x}: null SAMPLED view");
    Ok(view)
}

#[cfg(test)]
mod r85_scene_keyed_adoption {
    use super::*;

    const EXTENT: vk::Extent3D = vk::Extent3D { width: 1920, height: 1080, depth: 1 };
    // ELF literals: 042384A0 (fmt 0x14, +0B = 0, +0D = 0, flags 0x48) and
    // 04238DFD (fmt 0x1C, +0D = 3, flags 0x28), the r84a recipe rows 3 and 7.
    #[test]
    fn scene_depth_and_colour_contracts() {
        let depth = scene_keyed_desc(3, 0x14, 0x48, 0, 0, EXTENT).unwrap();
        assert_eq!(scene_keyed_fields(depth), [0x80, 7, 0x38, 4, 1, 0, 1, 0x14, 0xff, 0, 1, 0, 0, 0]);
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
        let spec = scene_keyed_spec(depth, vk::Format::D32_SFLOAT_S8_UINT, usage, 1, 1).unwrap();
        assert_eq!((spec.format, spec.range.aspect_mask, spec.extent),
            (vk::Format::D32_SFLOAT_S8_UINT, vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL, vk::Extent2D { width: 1920, height: 1080 }));
        // One rule for both regular-selection depths: the handoff depth contract.
        let regular = crate::startup_regular_targets::regular_target_spec(
            crate::startup_regular_targets::RegularTargetSite::Depth, 0, 0, TitleAttachmentDesc {
                extent: vk::Extent2D { width: 1920, height: 1080 }, layers: 1, kind: 1, format: 0x14,
                layout_request: 0xff, sample_mode: 0, mip_levels: 1, options: 1, option_byte: 0,
                usage_flags: 0x48, clear: StartupClear::Depth(0.0),
            }).unwrap().unwrap();
        assert_eq!((regular.format, regular.range.aspect_mask), (spec.format, spec.range.aspect_mask));
        assert!(scene_keyed_spec(depth, vk::Format::D32_SFLOAT, usage, 1, 1).is_err());
        assert!(scene_keyed_spec(depth, vk::Format::R8G8B8A8_UNORM, usage, 1, 1).is_err());
        assert!(scene_keyed_spec(depth, vk::Format::D32_SFLOAT_S8_UINT, vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT, 1, 1).is_err());
        let colour = scene_keyed_desc(7, 0x1c, 0x28, 3, 0, EXTENT).unwrap();
        assert_eq!(scene_keyed_fields(colour), [0x80, 7, 0x38, 4, 1, 0, 1, 0x1c, 0xff, 0, 1, 0, 0, 3]);
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::COLOR_ATTACHMENT;
        let spec = scene_keyed_spec(colour, vk::Format::R8G8B8A8_UNORM, usage, 1, 1).unwrap();
        assert_eq!(spec.range.aspect_mask, vk::ImageAspectFlags::COLOR);
        assert!(scene_keyed_spec(colour, vk::Format::R8G8B8A8_UNORM, usage, 1, 2).is_err());
        assert!(scene_keyed_desc(7, 0x1c, 0x28, 3, 0, vk::Extent3D { depth: 2, ..EXTENT }).is_err());
    }

    #[test]
    fn adoption_refuses_unadopted_sites_and_passes_null_through() {
        let image = std::ptr::null::<u8>();
        // Index 0 (ArenaAttachAnchor706) is not a keyed scene adoption site.
        let site = sv_core::sym!("ArenaAttachAnchor706") + 0x10000;
        assert_eq!(unsafe { skylinevice_adopt_scene_attachment(site, 0x1000, 0x28, image) }, usize::MAX);
        let depth_site = sv_core::sym!("CreateRetailSceneOptionalDisplayDepth") + 0x10000;
        assert_eq!(unsafe { skylinevice_adopt_scene_attachment(depth_site, 0, 0x48, image) }, 0);
        // A pushed usage other than the recipe's is refused before any lookup.
        assert_eq!(unsafe { skylinevice_adopt_scene_attachment(depth_site, 0x1000, 0x28, image) }, usize::MAX);
    }
}

#[cfg(test)]
mod r290_scene_depth_record {
    use super::*;

    fn depth_site() -> usize {
        sv_core::sym!("construct_scene_depth_backing") + 0x10000
    }

    /// ELF literals of the stock producer (042385D9..0423866A): `call 01BC7E10` at 042385FF with
    /// `r9d = 0x148`, `call 01BCA250` at 04238636, return cut 0423863B, publication 0423866A.
    #[test]
    fn scene_depth_site_contract() {
        assert_eq!(sv_core::sym!("construct_scene_depth_backing"), 0x0423_85FF);
        assert_eq!(sv_core::sym!("publish_scene_depth_view"), 0x0423_866A);
        assert_eq!(sv_core::sym!("TemporalReconstructionInputReference08"), 0x0BF1_A428);
        assert_eq!(scene_attachment_site(depth_site()).unwrap(), (5, 0x14, 0x148, 2, 1));
        let desc = scene_keyed_desc(5, 0x14, 0x148, 2, 1, vk::Extent3D { width: 1280, height: 720, depth: 1 }).unwrap();
        assert_eq!(scene_keyed_fields(desc), [0x00, 5, 0xd0, 2, 1, 0, 1, 0x14, 0xff, 0, 1, 1, 0, 2]);
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_SRC
            | vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
        let spec = scene_keyed_spec(desc, vk::Format::D32_SFLOAT_S8_UINT, usage, 1, 1).unwrap();
        assert_eq!(spec.range.aspect_mask, vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL);
        assert_eq!(spec.extent, vk::Extent2D { width: 1280, height: 720 });
    }

    /// The return cut's edges, GPU-free: a null record is the stock failure path, a usage other
    /// than the producer's is refused, and a record texfamily does not know is logged once and
    /// handed back to stock without a native owner.
    #[test]
    fn adoption_edges() {
        let image = 0x5_0000_0000usize as *const u8;
        assert_eq!(unsafe { skylinevice_adopt_scene_attachment(depth_site(), 0, 0x148, image) }, 0);
        assert_eq!(unsafe { skylinevice_adopt_scene_attachment(depth_site(), 0x7123_4560, 0x48, image) }, usize::MAX);
        assert_eq!(unsafe { skylinevice_adopt_scene_attachment(depth_site(), 0x7123_4560, 0x148, image) }, 0x7123_4560);
        assert_ne!(SCENE_ATTACHMENTS.lock().unwrap()[5].as_ref().map(|o| o.target.binding().title), Some(0x7123_4560));
    }

    /// Readers resolve attachment 5 by its engine record (title identity = record), never by a
    /// pointer into Rust memory. Null Vulkan handles: no device is touched.
    #[test]
    fn readers_resolve_by_engine_record() {
        let record = 0x7abc_0000usize;
        let spec = crate::startup_targets::AttachmentSpec {
            extent: vk::Extent2D { width: 1280, height: 720 },
            format: vk::Format::D32_SFLOAT_S8_UINT,
            usage: vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL)
                .level_count(1)
                .layer_count(1),
            clear: StartupClear::Depth(0.0),
        };
        let target = SceneAttachment::from_record(crate::startup_targets::RecordSceneAttachment {
            record, image: vk::Image::null(), view: vk::ImageView::null(),
            sample_view: vk::ImageView::null(), spec, keep: Arc::new(()),
        });
        assert!(target.is_engine_record());
        let previous = SCENE_ATTACHMENTS.lock().unwrap()[5].replace(PublishedSceneAttachment::new(1, [0; 14], target));
        assert_eq!(regular_tail_scene_depth(5), Some(record));
        let owner = regular_tail_depth_owner(record).unwrap().unwrap();
        assert_eq!(owner.binding().title, record);
        assert!(owner.is_engine_record());
        assert!(regular_tail_depth_owner(record + 8).is_err());
        SCENE_ATTACHMENTS.lock().unwrap()[5] = previous;
    }
}

/// The site recipe as a title description (extent from the keyed image).
fn scene_keyed_desc(index: usize, format: u8, usage: u32, option: u8, options: u8, extent: vk::Extent3D) -> Result<TitleAttachmentDesc> {
    ensure!(extent.depth == 1 && extent.width != 0 && extent.height != 0, "scene attachment {index}: keyed extent {extent:?}");
    let clear = if format == 0x14 { StartupClear::Depth(0.0) } else { StartupClear::Color([0.0; 4]) };
    Ok(TitleAttachmentDesc {
        extent: vk::Extent2D { width: extent.width, height: extent.height },
        layers: 1, kind: 1, format, layout_request: 0xff, sample_mode: 0,
        mip_levels: 1, options: options.into(), option_byte: option, usage_flags: usage, clear,
    })
}

fn scene_keyed_fields(desc: TitleAttachmentDesc) -> [u8; 14] {
    let mut fields = [0u8; 14];
    fields[0..2].copy_from_slice(&(desc.extent.width as u16).to_le_bytes());
    fields[2..4].copy_from_slice(&(desc.extent.height as u16).to_le_bytes());
    fields[4..14].copy_from_slice(&[1, 0, 1, desc.format, 0xff, 0, 1, desc.options as u8, 0, desc.option_byte]);
    fields
}

/// The attachment contract of an adopted keyed scene image. Colour must match the
/// scene-tail table exactly; the engine depth class 0x14 is `D32_SFLOAT_S8_UINT`
/// (shared vk_formats table, keyedtarget `depth_format`, row-252 placement views), so
/// its range covers both planes, as the regular depth does.
fn scene_keyed_spec(
    desc: TitleAttachmentDesc,
    format: vk::Format,
    usage: vk::ImageUsageFlags,
    layers: u32,
    mips: u32,
) -> Result<crate::startup_targets::AttachmentSpec> {
    let table = SceneAttachment::spec(desc)?;
    ensure!(layers == 1 && mips == 1, "keyed scene image has {layers} layers / {mips} mips");
    let aspect = match (desc.format, format) {
        (0x14, vk::Format::D32_SFLOAT_S8_UINT) => vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL,
        (code, f) if code != 0x14 && f == table.format => table.range.aspect_mask,
        (code, f) => bail!("keyed scene image format {f:?} does not serve engine format {code:#x} ({:?})", table.format),
    };
    ensure!(usage.contains(table.usage), "keyed scene image usage {usage:?} lacks {:?}", table.usage);
    Ok(crate::startup_targets::AttachmentSpec {
        format,
        usage,
        range: vk::ImageSubresourceRange::default().aspect_mask(aspect).level_count(1).layer_count(1),
        ..table
    })
}

/// # Safety
/// The description and clear tuple are readable at the verified title call.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_scene_attachment(
    site: usize,
    description: *const [u8; 14],
    previous: usize,
    clear: *const u32,
    usage: u32,
) -> usize {
    effect_bridge_result("startup scene attachment", || {
        let (index, format, expected_usage, option, options) = scene_attachment_site(site)?;
        let fields = unsafe { description.read_unaligned() };
        ensure!(
            usage == expected_usage
                && fields[4..] == [1, 0, 1, format, 0xff, 0, 1, options, 0, option],
            "unexpected scene attachment inputs at {site:#x}: {fields:02x?}, usage {usage:#x}"
        );
        let clear = if format == 0x14 {
            let depth = unsafe { clear.read_unaligned() };
            let expected_depth = if index == 1 { 1.0f32 } else { 0.0 };
            ensure!(depth == expected_depth.to_bits() && unsafe { clear.add(1).read_unaligned() } == 7,
                "unexpected scene depth clear tuple at {site:#x}");
            StartupClear::Depth(f32::from_bits(depth))
        } else {
            let rgba = unsafe { clear.cast::<[f32; 4]>().read_unaligned() };
            let expected = if index == 4 { [f32::NEG_INFINITY, 0.0, 0.0, 0.0] } else { [0.0; 4] };
            ensure!(rgba == expected, "unexpected scene color clear at {site:#x}");
            StartupClear::Color(rgba)
        };
        let extent = scene_extent(&fields);
        ensure!(extent.width != 0 && extent.height != 0, "empty scene attachment");
        let generation = initial_scene_output_generation()?;
        let mut owners = SCENE_ATTACHMENTS.lock().ok().context("scene attachment lock poisoned")?;
        let owner = &mut owners[index];
        if let Some(owner) = owner.as_ref() {
            let publication = owner.target.binding().title;
            ensure!(previous == publication && generation == owner.generation && fields == owner.fields,
                "scene attachment at {site:#x} needs retirement before replacement");
            return Ok(publication);
        }
        ensure!(previous == 0, "foreign scene attachment publication at {site:#x}");
        let desc = TitleAttachmentDesc {
            extent, layers: 1, kind: 1, format, layout_request: 0xff, sample_mode: 0,
            mip_levels: 1, options: options.into(), option_byte: option, usage_flags: usage, clear,
        };
        let target = with_startup_device(|instance, physical, device| unsafe {
            SceneAttachment::create(instance, physical, device, desc)
        });
        let target = match target {
            Ok(target) => target,
            Err(error) => {
                eprintln!("SkylineVice scene attachment {site:#x} failed: {error:#}");
                return Ok(0);
            }
        };
        let target = &owner.insert(PublishedSceneAttachment::new(generation, fields, target)).target;
        let binding = target.binding();
        eprintln!("SkylineVice scene attachment {site:#x} {}x{} format {format:#x} usage {usage:#x}, image {:?}, view {:?}",
            extent.width, extent.height, binding.image, binding.view);
        Ok(binding.title)
    })
    .unwrap_or(usize::MAX)
}

// r290: `skylinevice_create_startup_scene_depth_aliases` is gone. The four reconstruction depth
// alias cells (0423900C / 04239036 / 0423905B / 04239081) hold the stock texfamily records of
// 01BCA490 / 01BCA250 over the scene depth backing; no native token is published.


/// Copies the six CPU-produced extent/reciprocal/dispatch records at
/// ELF 0x042381AC. The legacy binding at 0x030741B2 is guarded.
///
/// # Safety
/// The verified caller supplies the initializer with its readable 0xC0-byte source.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_create_startup_scene_dimensions(
    count: u32,
    stride: u32,
    mode: u32,
    initializer: *const [usize; 4],
    policy: u32,
    scalar: u32,
    flags: u32,
    options: u32,
    previous: usize,
) -> usize {
    effect_bridge_result("startup scene dimensions", || {
        ensure!(
            (count, stride, mode, policy, scalar, flags, options) == (6, 0x20, 0, 8, 0, 0x2d, 0),
            "unexpected scene dimension buffer recipe"
        );
        let [source, size, offset, extra] = unsafe { initializer.read_unaligned() };
        ensure!(
            source != 0 && size == SCENE_DIMENSION_BYTES && offset == 0 && extra == 0,
            "unexpected scene dimension buffer initializer"
        );
        let bytes = unsafe { (source as *const [u8; SCENE_DIMENSION_BYTES]).read_unaligned() };
        let generation = initial_scene_output_generation()?;
        let mut owner = SCENE_DIMENSIONS.lock().ok().context("scene dimensions lock poisoned")?;
        if let Some(owner) = owner.as_ref() {
            let publication = std::ptr::from_ref(&owner.buffer).addr();
            ensure!(
                previous == publication && generation == owner.generation && bytes == owner.bytes,
                "scene dimensions need retirement before replacement"
            );
            return Ok(publication);
        }
        ensure!(previous == 0, "foreign scene dimension buffer publication");
        let buffer = with_startup_device(|instance, physical, device| unsafe {
            let memory = instance.get_physical_device_memory_properties(physical);
            let mut buffer = OwnedBuffer::allocate(
                device,
                &memory,
                SCENE_DIMENSION_BYTES as u64,
                vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
                vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?;
            buffer.write_full(&bytes)?;
            Ok(buffer)
        })?;
        eprintln!("SkylineVice scene dimension buffer {:?}, {count} records of {stride} bytes", buffer.handle());
        let owner = owner.insert(PublishedSceneDimensions { generation, bytes, buffer });
        Ok(std::ptr::from_ref(&owner.buffer).addr())
    })
    .unwrap_or(usize::MAX)
}

/// Allocate the scene bitfield consumed through the whole-range view at
/// ELF 0x011DCB9B. The engine has already calculated the word count.
///
/// # Safety
/// The caller provides the prior title slots from the pinned scene producer.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_create_startup_scene_storage(
    count: u32,
    stride: u32,
    kind: u32,
    options: u32,
    usage: u32,
    input: usize,
    flags: u32,
    extra: u32,
    previous: usize,
    previous_view: usize,
) -> usize {
    effect_bridge_result("startup scene storage", || {
        ensure!(count > 0 && (stride, kind, options, usage, input, flags, extra)
            == (4, 1, 0, 0x88, 0, 0x2d, 0), "unexpected scene bitfield recipe");
        let generation = initial_scene_output_generation()?;
        let mut owner = SCENE_STORAGE.lock().ok().context("scene storage lock poisoned")?;
        if let Some(owner) = owner.as_ref() {
            ensure!([previous, previous_view] == owner.publication
                && owner.generation == generation && owner.count == count,
                "scene storage needs retirement before replacement");
            return Ok(std::ptr::from_ref(&owner.publication).addr());
        }
        ensure!(previous == 0 && previous_view == 0, "foreign scene storage publication");
        let size = u64::from(count) * u64::from(stride);
        let buffer = with_startup_device(|instance, physical, device| unsafe {
            let limits = instance.get_physical_device_properties(physical).limits;
            ensure!(size <= u64::from(limits.max_storage_buffer_range), "scene storage exceeds device range");
            let memory = instance.get_physical_device_memory_properties(physical);
            OwnedBuffer::allocate(device, &memory, size,
                vk::BufferUsageFlags::STORAGE_BUFFER, vk::MemoryPropertyFlags::DEVICE_LOCAL)
        })?;
        let binding = vk::DescriptorBufferInfo::default().buffer(buffer.handle()).range(size);
        let owner = owner.insert(PublishedSceneStorage {
            generation, count, _buffer: std::sync::Arc::new(buffer), binding, publication: [0; 2],
        });
        owner.publication = [
            std::ptr::from_ref(&owner._buffer).addr(),
            std::ptr::from_ref(&owner.binding).addr(),
        ];
        eprintln!("SkylineVice scene storage {:?}, {count} words ({size} bytes)", owner.binding.buffer);
        Ok(std::ptr::from_ref(&owner.publication).addr())
    })
    .unwrap_or(usize::MAX)
}

/// # Safety
/// The selected handoff call supplies readable image recipe, clear tuple and
/// mapped title image. The stock caller still allocates and exchanges its wrapper.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_regular_target(
    site: usize,
    description: *const [u8; 14],
    usage: u32,
    clear: *const [u32; 4],
    image: *const u8,
) -> usize {
    effect_bridge_result("regular renderer attachment", || {
        let (index, kind) = match site {
            rva if rva == sv_core::sym!("CreateRetailRegularCallbackColorTarget") + 0x10000 => {
                (0, RegularTargetSite::Color)
            }
            rva if rva == sv_core::sym!("CreateRetailRegularCallbackDepthTarget") + 0x10000 => {
                (1, RegularTargetSite::Depth)
            }
            _ => bail!("unrecognized regular renderer attachment site {site:#x}"),
        };
        let fields = unsafe { description.read_unaligned() };
        ensure!(unsafe { clear.read_unaligned() } == [0; 4], "unexpected regular renderer clear");
        let desc = TitleAttachmentDesc {
            extent: scene_extent(&fields),
            layers: u16::from_le_bytes([fields[4], fields[5]]),
            kind: fields[6],
            format: fields[7],
            layout_request: fields[8],
            sample_mode: fields[9],
            mip_levels: fields[10],
            options: u16::from_le_bytes([fields[11], fields[12]]),
            option_byte: fields[13],
            usage_flags: usage,
            clear: if index == 0 { StartupClear::Color([0.0; 4]) } else { StartupClear::Depth(0.0) },
        };
        let secondary = unsafe { image.add((sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000)).read() };
        let alternate = unsafe { image.add((sv_core::sym!("RetailTransientRendererMode") + 0x10000)).read() };
        let mut owners = REGULAR_TARGETS.lock().ok().context("regular attachment lock poisoned")?;
        ensure!(owners[index].is_none(), "regular target needs retirement before replacement");
        match with_startup_device(|instance, physical, device| unsafe {
            prepare_regular_target(instance, physical, device, kind, secondary, alternate, desc)
        })? {
            RegularTargetPreparation::Prepared(target) => {
                let target = owners[index].insert(target);
                let binding = target.binding();
                eprintln!("SkylineVice regular target {kind:?} {}x{} image {:?}, view {:?}",
                    desc.extent.width, desc.extent.height, binding.image, binding.view);
                Ok(binding.title)
            }
            RegularTargetPreparation::AllocationFailed(error) => {
                eprintln!("SkylineVice regular target {kind:?} allocation failed: {error:#}");
                Ok(0)
            }
            RegularTargetPreparation::Skipped => bail!("regular target branch guard changed before allocation"),
        }
    })
    .unwrap_or(usize::MAX)
}

/// r78 (Option 1): the regular callback's zero-key factories run stock.
///
/// The thunk at 05307B86 / 05307ECE calls the stock `CreateKeyedRenderTargetAndView`
/// 0386A690 with the title's own arguments. The texfamily owners create the native
/// backing (01BC7E10) and view (01BC71C0 colour / 01BCA250 depth), so the record is a
/// real engine view record over a native image (stock-r7: colour class 0A398CF8,
/// depth 0A398D78, backing 0A398C50). This adopts that record: it checks the native
/// image against the site's contract and keys `REGULAR_TARGETS` by the record, which
/// is what the title publishes, selects and releases. The title keeps the record
/// (RAX is returned unchanged). A null record is the stock failure (0386A9DC); the
/// title's own null handling follows. A non-native record cannot serve the native
/// regular pass and traps after this log.
///
/// # Safety
/// Called from the byte-checked factory thunks with the stock description pointer
/// (the caller's `[rbp-0x70]`) and the title's mapped image base.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_adopt_regular_target(
    site: usize,
    record: usize,
    description: *const [u8; 14],
    image: *const u8,
) -> usize {
    let result = (|| -> Result<usize> {
        let (index, kind, usage) = match site {
            rva if rva == sv_core::sym!("CreateRetailRegularCallbackColorTarget") + 0x10000 => {
                (0, RegularTargetSite::Color, 0x28u32)
            }
            rva if rva == sv_core::sym!("CreateRetailRegularCallbackDepthTarget") + 0x10000 => {
                (1, RegularTargetSite::Depth, 0x48u32)
            }
            _ => bail!("unrecognized regular renderer attachment site {site:#x}"),
        };
        if record == 0 {
            eprintln!("SkylineVice regular target {kind:?}: stock factory 0386A690 returned null (original failure path)");
            return Ok(0);
        }
        let fields = unsafe { description.read_unaligned() };
        let desc = TitleAttachmentDesc {
            extent: scene_extent(&fields),
            layers: u16::from_le_bytes([fields[4], fields[5]]),
            kind: fields[6],
            format: fields[7],
            layout_request: fields[8],
            sample_mode: fields[9],
            mip_levels: fields[10],
            options: u16::from_le_bytes([fields[11], fields[12]]),
            option_byte: fields[13],
            usage_flags: usage,
            clear: if index == 0 { StartupClear::Color([0.0; 4]) } else { StartupClear::Depth(0.0) },
        };
        let secondary = unsafe { image.add(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000).read() };
        let alternate = unsafe { image.add(sv_core::sym!("RetailTransientRendererMode") + 0x10000).read() };
        let base = image.addr();
        let (role, view, native, _range) = crate::startup_prim_texfamily::resolve_view(base, record)
            .with_context(|| format!("regular {kind:?} record {record:#x} from 0386A690 has no native texfamily view"))?;
        let want = if index == 0 { crate::startup_prim_texfamily::Role::ColorAttachment } else { crate::startup_prim_texfamily::Role::DepthAttachment };
        ensure!(role == want, "regular {kind:?} record {record:#x} has native role {role:?}, expected {want:?}");
        let shape = (native.format, native.extent, native.mips, native.layers, native.usage);
        let handle = native.image;
        let keep: Arc<dyn Send + Sync> = native;
        let mut owners = REGULAR_TARGETS.lock().ok().context("regular attachment lock poisoned")?;
        ensure!(owners[index].is_none(), "regular target needs retirement before replacement");
        match adopt_regular_target_record(kind, secondary, alternate, desc, record, handle, view, shape, keep)? {
            RegularTargetPreparation::Prepared(target) => {
                owners[index] = Some(target);
                eprintln!("SkylineVice regular target {kind:?} {}x{} engine record {record:#x}, image {handle:?}, view {view:?}",
                    desc.extent.width, desc.extent.height);
                Ok(record)
            }
            RegularTargetPreparation::AllocationFailed(error) => Err(error),
            RegularTargetPreparation::Skipped => bail!("regular target branch guard changed before allocation"),
        }
    })();
    result.unwrap_or_else(|error| {
        sv_core::startup_guard_log::log_now(&format!("SkylineVice regular target adoption refused: {error:#}"));
        usize::MAX
    })
}

struct StartupOutput {
    _config: OutputConfig,
    input: InputOwner,
    desktop: StartupDesktop,
    _output: SharedOutput,
    _window: sdl3::video::Window,
    initial_mode: WindowMode,
    window_style: WindowStyle,
    events: sdl3::EventPump,
    _video: sdl3::VideoSubsystem,
    _sdl: sdl3::Sdl,
}

impl StartupOutput {
    fn new(config: OutputConfig) -> Result<Self> {
        let primary = PrimaryOutputTarget::new(
            config.attachment,
            config.title_target_count,
            config.secondary_enabled,
        )?;
        let sdl = sdl3::init()?;
        let mut input = InputOwner::new(&sdl).map_err(anyhow::Error::msg)?;
        let video = sdl.video()?;
        let extent = primary.extent();
        let request = crate::renderer_output::window_request();
        // The title resolves adapter/mode 0 from SDL's primary display.
        // Windows' automatic placement may choose a different monitor.
        let display = video.get_primary_display()?;
        let mut window = match request.style {
            WindowStyle::Borderless => {
                // Legacy: the swapchain images are the title-extent primaries.
                let mut window = video.window("SkylineVice", extent.width, extent.height);
                let bounds = display.get_bounds()?;
                window.position(bounds.x(), bounds.y());
                window.vulkan().borderless();
                window
            }
            WindowStyle::Windowed => {
                // Decorated and resizable; title primaries stay offscreen at
                // the title extent and are scaled into the window's pixels.
                let work = display.get_usable_bounds().or_else(|_| display.get_bounds())?;
                let work = (work.x(), work.y(), work.width(), work.height());
                let size = request
                    .size
                    .unwrap_or_else(|| crate::renderer_output::default_window_size(work.2, work.3));
                let (x, y) = crate::renderer_output::centered_position(work, size);
                let mut window = video.window("SkylineVice", size.0, size.1);
                window.position(x, y);
                window.vulkan().resizable();
                eprintln!(
                    "SkylineVice windowed output: window {}x{} at ({x}, {y}) in work area {}x{}, title primaries {}x{}",
                    size.0, size.1, work.2, work.3, extent.width, extent.height
                );
                window
            }
        };
        // The menu milestone needs a visible window with keyboard focus (sv-input samples the
        // keyboard only while the window holds input focus). Hiding is an explicit opt-out for
        // headless fixtures; SKYLINEVICE_SHOW_WINDOW is accepted and no longer required.
        let hidden = std::env::var_os("SKYLINEVICE_HIDE_WINDOW").is_some();
        if hidden {
            window.hidden();
        }
        // Windows refuses SetForegroundWindow from a process that is not foreground; SDL's
        // force-raise hint attaches to the foreground thread's input queue to make it succeed.
        sdl3::hint::set("SDL_FORCE_RAISEWINDOW", "1");
        let mut window = window.build()?;
        if !hidden {
            window.show();
            window.raise();
        }
        let initial_mode = window_mode(&window)?;
        ensure!(initial_mode.display == display.to_ll().0, "startup window is on a different display");
        let events = sdl.event_pump()?;
        input.set_window(&window);
        let output = create_output(&window, primary, request.style)?;
        let desktop = StartupDesktop::new(&window);
        Ok(Self {
            _config: config,
            input,
            desktop,
            _output: Arc::new(Mutex::new(output)),
            _window: window,
            initial_mode,
            window_style: request.style,
            events,
            _video: video,
            _sdl: sdl,
        })
    }

    fn pump_events(&mut self) {
        use sdl3::event::Event;
        let window_id = self._window.id();
        let (width, height) = self._window.size();
        let mut output = self._output.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(overlay) = output.overlay_input() {
            overlay.set_window_logical_size(width as f32, height as f32);
        }
        for event in self.events.poll_iter() {
            let mut captured = false;
            let mut open = false;
            if let Some(overlay) = output.overlay_input() {
                if event.get_window_id().is_none_or(|id| id == window_id) {
                    captured = overlay.handle_event(&event);
                }
                open = overlay.is_open();
            }
            // Capture before publishing any hotplug-triggered pad sample.
            // Lifecycle events still reach both owners when controls are captured.
            self.input.set_ui_capture(open);
            self.desktop.set_ui_capture(open);
            self.input.handle_event(&event, open || captured);
            if matches!(event, Event::Quit { .. }) {
                self.desktop.close();
            } else if !captured || matches!(event, Event::Window { .. }) {
                self.desktop.handle_event(&event);
            }
        }
        self.input.finish_window_pump(&self._window);
        if self.window_style == WindowStyle::Windowed {
            // The renderer thread recreates the window swapchain from this;
            // title primaries and title-facing facts are unaffected.
            let (width, height) = self._window.size_in_pixels();
            crate::renderer_output::publish_window_pixels(width, height, self._window.is_minimized());
        }
        let open = output.overlay_input().is_some_and(|overlay| {
            overlay.poll_controller_toggle();
            overlay.is_open()
        });
        self.input.set_ui_capture(open);
        self.desktop.set_ui_capture(open);
        self.desktop.finish_pump(&self._window);
    }

    fn app_output_facts(&self) -> Result<AppOutputFacts> {
        let output = self._output.lock().ok().context("startup output lock poisoned")?;
        // The title extent (title config +0x114/+0x118), never the window size.
        let (extent, format, color_space) = output.settings();
        let mode = if self.window_style == WindowStyle::Borderless {
            let mode = window_mode(&self._window)?;
            ensure!(
                self._window.size_in_pixels() == (extent.width, extent.height),
                "app window and committed Vulkan output extents differ"
            );
            ensure!(
                mode == self.initial_mode,
                "active SDL display mode changed during startup: {mode:?}"
            );
            mode
        } else {
            // A resizable window may be resized or moved to another display;
            // the title keeps the primary display mode it started with.
            if let Ok(mode) = window_mode(&self._window) && mode != self.initial_mode {
                eprintln!("SkylineVice window display mode {mode:?} differs from the title's startup mode {:?}", self.initial_mode);
            }
            self.initial_mode
        };
        ensure!(
            self._config.title_mode == [0, 0] && !self._config.secondary_enabled,
            "unsupported title adapter/mode mapping or secondary output"
        );
        Ok(AppOutputFacts {
            mode,
            extent,
            format,
            color_space,
            title_mode: self._config.title_mode,
            title_target_count: self._config.title_target_count,
            generation: output.generation(),
        })
    }
}

impl Drop for StartupOutput {
    fn drop(&mut self) {
        self.input.close();
        self.desktop.close();
    }
}

/// Service the initial title thread's window, input and worker requests.
/// The application event tick also has other callers, so check the SDL owner
/// before touching its window or startup requests.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_pump_startup_output() {
    if !unsafe { sdl3::sys::init::SDL_IsMainThread() } {
        return;
    }
    let _ = OUTPUT.try_with(|output| {
        let Ok(mut output) = output.try_borrow_mut() else {
            return; // Windows dispatch can reenter this pump on the same thread.
        };
        let config = OUTPUT_REQUEST.lock().ok().and_then(|mut request| {
            let Request::Pending(config) = *request else {
                return None;
            };
            *request = Request::Working;
            Some(config)
        });
        if let Some(config) = config {
            let startup = catch_unwind(AssertUnwindSafe(|| StartupOutput::new(config)))
                .unwrap_or_else(|_| Err(anyhow::anyhow!("panic during startup output creation")))
                .map_err(|error| eprintln!("SkylineVice output initialization failed: {error:#}"));
            if let Ok(mut request) = OUTPUT_REQUEST.lock() {
                if matches!(*request, Request::Working) {
                    *output = startup.ok();
                    *request =
                        Request::Complete(output.as_ref().map(|output| output._config.worker));
                    OUTPUT_READY.notify_one();
                } else if matches!(*request, Request::Cancelled) && startup.is_ok() {
                    drop(request);
                    drop(startup);
                    eprintln!("SkylineVice discarded output from a timed-out device request");
                }
            }
        }
        if let Some(output) = output.as_mut() {
            output.pump_events();
            if let Ok(mut request) = APP_OUTPUT_REQUEST.lock()
                && let AppOutputRequest::Pending(worker) = *request
            {
                let result = if worker == output._config.worker {
                    output.app_output_facts().map(|facts| (facts, Arc::clone(&output._output)))
                } else {
                    Err(anyhow::anyhow!("app output belongs to another worker"))
                };
                *request = AppOutputRequest::Complete(result);
                APP_OUTPUT_READY.notify_one();
            }
        }
    });
}

fn request_output(config: OutputConfig) -> Result<()> {
    use crate::startup_watchdog::STARTUP_WATCHDOG;
    let mut request = OUTPUT_REQUEST.lock().ok().context("output lock poisoned")?;
    ensure!(
        matches!(*request, Request::Idle),
        "output already requested"
    );
    *request = Request::Pending(config);
    // `Pending`: the SDL main thread has not picked the request up yet (it
    // only does so from its event pump). `Working`: it is inside
    // StartupOutput::new (window, Vulkan device, swapchain), which CPU load can
    // stretch arbitrarily. Neither phase has a short deadline; the watchdog
    // restarts when the phase changes so each phase gets the full allowance.
    let mut phase_start = std::time::Instant::now();
    let mut working = false;
    loop {
        let is_working = matches!(*request, Request::Working);
        if is_working != working {
            working = is_working;
            phase_start = std::time::Instant::now();
        }
        if !matches!(*request, Request::Pending(_) | Request::Working) {
            break;
        }
        let elapsed = phase_start.elapsed();
        if elapsed >= STARTUP_WATCHDOG {
            let phase = if working {
                "main thread is still inside native output creation (window/Vulkan device/swapchain)"
            } else {
                "main thread never picked up the output request (skylinevice_pump_startup_output is not being called)"
            };
            *request = Request::Cancelled;
            anyhow::bail!(
                "native output request watchdog: {phase}; no progress for {} s",
                STARTUP_WATCHDOG.as_secs()
            );
        }
        let slice = (STARTUP_WATCHDOG - elapsed).min(Duration::from_secs(1));
        request = OUTPUT_READY
            .wait_timeout(request, slice)
            .ok()
            .context("output lock poisoned during wait")?
            .0;
    }
    match *request {
        Request::Complete(Some(_)) => Ok(()),
        Request::Complete(None) => anyhow::bail!("native output creation failed"),
        _ => anyhow::bail!("native output request ended in an unexpected state"),
    }
}

fn query_app_output() -> Result<(AppOutputFacts, SharedOutput)> {
    use crate::startup_watchdog::STARTUP_WATCHDOG;
    let mut request = APP_OUTPUT_REQUEST
        .lock()
        .ok()
        .context("app output lock poisoned")?;
    ensure!(
        matches!(*request, AppOutputRequest::Idle),
        "app output already requested"
    );
    *request = AppOutputRequest::Pending(std::thread::current().id());
    // The pump answers with a cheap facts query once it runs; only a pump that
    // is not being called (or a lock held for the whole watchdog) can stall it.
    let start = std::time::Instant::now();
    while matches!(*request, AppOutputRequest::Pending(_)) {
        let elapsed = start.elapsed();
        if elapsed >= STARTUP_WATCHDOG {
            *request = AppOutputRequest::Cancelled;
            anyhow::bail!(
                "app output request watchdog: main thread never answered the facts query (skylinevice_pump_startup_output is not being called or no native output exists); no progress for {} s",
                STARTUP_WATCHDOG.as_secs()
            );
        }
        let slice = (STARTUP_WATCHDOG - elapsed).min(Duration::from_secs(1));
        request = APP_OUTPUT_READY
            .wait_timeout(request, slice)
            .ok()
            .context("app output lock poisoned during wait")?
            .0;
    }
    match std::mem::replace(&mut *request, AppOutputRequest::Cancelled) {
        AppOutputRequest::Complete(result) => result,
        _ => anyhow::bail!("app output request ended in an unexpected state"),
    }
}

fn app_output() -> Result<AppOutputFacts> {
    WORKER_CONTEXT.with_borrow(|context| {
        context
            .app_output
            .context("app output has not been verified")
    })
}


fn guarded_app_output(image: *const u8) -> Result<AppOutputFacts> {
    app_output().or_else(|error| crate::startup_quality_live::recurring_facts(image).ok_or(error))
}

/// # Safety
/// The pointer must be the current guarded title image on the renderer worker.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_app_primary_extent(image: *const u8) -> u64 {
    let result = catch_unwind(|| -> Result<u64> {
        ensure!(
            unsafe {
                image
                    .add(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000)
                    .read()
            } == 0,
            "app secondary output is unsupported"
        );
        WORKER_CONTEXT.with_borrow(|context| -> Result<()> {
            let (key, _) = context.binding.context("missing app renderer owner")?;
            context.slot.cpu_state(key)?;
            ensure!(
                context.post_default.is_some() && context.app_output.is_none(),
                "app extent is out of startup order"
            );
            Ok(())
        })?;
        let (output, primary_output) = query_app_output()?;
        ensure!(
            unsafe { app_title_mode(image) } == output.title_mode,
            "title mode changed before app extent acquisition"
        );
        eprintln!(
            "SkylineVice app native output extent {}x{} with active SDL display {} mode {}x{} at {:.3} Hz, {:?}/{:?}, title ordinals {:?}",
            output.extent.width,
            output.extent.height,
            output.mode.display,
            output.mode.width,
            output.mode.height,
            output.mode.refresh_hz,
            output.format,
            output.color_space,
            output.title_mode,
        );
        let pending = WORKER_CONTEXT.with_borrow_mut(|context| context.pending_composition.take());
        if let Some((readiness, early)) = pending {
            // No archive, renderer-pool, or frame lock during Vulkan pipeline creation.
            primary_output
                .lock()
                .ok()
                .context("app primary output lock poisoned")?
                .prebuild_composition(&readiness, &early)
                .context("deferred early im composition prebuild")?;
            eprintln!("SkylineVice prebuilt the deferred early im composition pipeline at app output creation");
        }
        WORKER_CONTEXT.with_borrow_mut(|context| {
            context.app_output = Some(output);
            context.primary_output = Some(primary_output);
        });
        Ok((u64::from(output.extent.height) << 32) | u64::from(output.extent.width))
    });
    match result {
        Ok(Ok(extent)) => extent,
        Ok(Err(error)) => {
            eprintln!("SkylineVice app primary extent refused: {error:#}");
            0
        }
        Err(_) => 0,
    }
}

/// # Safety
/// The pointer must be the current guarded title image on the renderer worker.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_app_ratio_axis(image: *const u8, axis: u32) -> u32 {
    let result = catch_unwind(|| -> Result<u32> {
        let output = guarded_app_output(image)?;
        ensure!(
            unsafe { app_title_mode(image) } == output.title_mode,
            "title display policy changed before computing app ratio"
        );
        let dimensions = unsafe { image.add((sv_core::sym!("OutputSkylineviceAppRatioAxisImageOperand12") + 0x10000)).cast::<[u32; 2]>().read_unaligned() };
        ensure!(
            dimensions == [output.extent.width, output.extent.height],
            "configured app ratio dimensions do not match the live output: {dimensions:?}"
        );
        let dimension = *dimensions
            .get(axis as usize)
            .context("invalid app ratio axis")?;
        // SDL's active mode does not carry the title's per-axis monitor fields.
        // Use the original per-axis absence fallback only after mode validation.
        let fallback = unsafe { image.add((sv_core::sym!("OutputSkylineviceAppRatioAxisImageOperand13") + 0x10000)).cast::<f32>().read_unaligned() };
        // r125: the title's own constant; stock divides by whatever it holds.
        if fallback != 96.0 {
            sv_core::startup_guard_log::observe_once("app ratio display-axis fallback", u64::from(fallback.to_bits()), || {
                format!("retail display-axis fallback {fallback} (mapped 96.0); used as stock does")
            });
        }
        Ok((dimension as f32 / fallback).to_bits())
    });
    match result {
        Ok(Ok(bits)) => bits,
        Ok(Err(error)) => {
            eprintln!("SkylineVice app ratio refused: {error:#}");
            0
        }
        Err(_) => 0,
    }
}

/// # Safety
/// The pointers come from the guarded B8 listener call frame. Its worker
/// owns the list and both settings records until the stock dispatch returns.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_validate_app_listeners(
    image: *const u8,
    list: *const usize,
    old: *const u8,
    new: *const u8,
) -> bool {
    // r125 (AGENTS.md "Let the game's code run"): the settings walk 02BADF30 is
    // stock CPU code (listeners copy settings into CPU state; no console context
    // on this path). The validator always admits; the list shape, the head rows
    // and the changed settings words are recorded once per distinct shape.
    effect_bridge("app listeners", || {
        let address = |rva| image.wrapping_add(rva) as usize;
        let nodes = [
            sv_core::sym!("RetailFirstSettingsListenerNode") + 0x10000,
            sv_core::sym!("RetailSecondSettingsListenerNode") + 0x10000,
            sv_core::sym!("RetailThirdSettingsListenerNode") + 0x10000,
            sv_core::sym!("RetailFourthSettingsListenerNode") + 0x10000,
        ]
        .map(address);
        let receivers = [
            sv_core::sym!("RetailFirstSettingsListenerReceiver") + 0x10000,
            sv_core::sym!("RetailSecondSettingsListenerReceiver") + 0x10000,
            sv_core::sym!("RetailThirdSettingsListenerReceiver") + 0x10000,
            sv_core::sym!("RetailFourthSettingsListenerReceiver") + 0x10000,
        ]
        .map(address);
        let ordinary = address(sv_core::sym!("CheckRetailSettingsListenerEnable") + 0x10000);
        let final_callback =
            address(sv_core::sym!("CheckFourthRetailSettingsListenerEnable") + 0x10000);
        let rows = [
            [receivers[0], ordinary, 0, nodes[1]],
            [receivers[1], ordinary, 0, nodes[2]],
            [receivers[2], ordinary, 0, nodes[3]],
            [receivers[3], final_callback, 0, 0],
        ];
        if list.is_null() || old.is_null() || new.is_null() {
            // Nothing for the observer to read; stock runs as it would.
            return Ok(());
        }
        let head = unsafe { list.cast::<[usize; 4]>().read_unaligned() };
        use startup_app_listeners::{ADMITTED_CALLBACKS, ListenerIds, Words, check_listener_list};
        struct Raw;
        impl Words for Raw {
            fn word(&self, address: usize) -> usize {
                // SAFETY: addresses from the live list the walker is about to follow.
                unsafe { (address as *const usize).read_unaligned() }
            }
        }
        let ids = ListenerIds {
            nodes,
            rows,
            forwarder: address(sv_core::sym!("RetailSettingsListenerForwardToSlot80") + 0x10000),
            forward_targets: [
                address(sv_core::sym!("RetailSettingsListenerSlot80Default") + 0x10000),
                address(sv_core::sym!("SettingsListenerSlot80_06989FC0") + 0x10000),
            ],
            slot80_callback: address(sv_core::sym!("SettingsListener_04023420") + 0x10000),
            slot80_required: address(sv_core::sym!("SettingsListenerSlot80_040234C0") + 0x10000),
            admitted: ADMITTED_CALLBACKS
                .iter()
                .map(|(va, _)| address(va() + 0x10000))
                .collect(),
            image: (image as usize + 0x10000, image as usize + 0x1000_0000),
        };
        let word = |settings: *const u8, at: usize| unsafe { settings.add(at).cast::<u32>().read_unaligned() };
        for at in [0x3e4usize, 0x3e8, 0x2c0, 0x2d4] {
            let (a, b) = (word(old, at), word(new, at));
            if a != b {
                sv_core::startup_guard_log::observe_once("app settings listener word change", at as u64, || {
                    format!("settings +{at:#x} {a:#x} -> {b:#x}; the listeners run stock")
                });
            }
        }
        let enabled = unsafe { (receivers[3] as *const u8).add(8).read() } == 1;
        sv_core::startup_guard_log::observe_once("app settings fourth listener enabled", u64::from(enabled), || {
            format!("fourth listener (02BADDE0) enabled byte {enabled}; runs stock")
        });
        // The shape checker never refuses here: it only describes what differs
        // from the mapped startup shape (it ignores the +3E4 / policy terms).
        if let Err(error) = check_listener_list(&Raw, &ids, head, 0, 0, 0) {
            let base = image as usize;
            let rel = |a: usize| if a >= base + 0x10000 && a < base + 0x1000_0000 { a - base - 0x10000 } else { a };
            let text = format!("{error:#}");
            let key = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
            sv_core::startup_guard_log::observe_once("app settings listener list shape", key, || {
                format!("{text}; head first {:#x} last {:#x} count {} w3 {:#x}; the walk runs stock",
                    rel(head[0]), rel(head[1]), head[2], head[3])
            });
        }
        Ok(())
    })
}

/// # Safety
/// The arguments are the guarded image and the real app after the CPU settings copy.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_app_retain_mode(
    image: *const u8,
    app: *const u8,
) -> bool {
    effect_bridge("app mode", || {
        let output = guarded_app_output(image)?;
        let word = |offset| unsafe { app.add(offset).cast::<u32>().read_unaligned() };
        let requested = [word(0xe00), word(0xe04)];
        ensure!(
            unsafe { app_title_mode(image) } == output.title_mode && requested == output.title_mode,
            "unsupported title mode request {requested:?} on active {:?}",
            output.title_mode
        );
        // r125: state shape, not a native resource: observed, not refused.
        let ready = unsafe { image.add(sv_core::sym!("RetailAppRetainModeReadyByte") + 0x10000).read() };
        if ready != 1 {
            sv_core::startup_guard_log::observe_once("app mode retain ready byte", u64::from(ready), || {
                format!("retain-mode ready byte {ready} (mapped 1)")
            });
        }
        ensure!(
            word(0xdf8) == 0 && word(0xdfc) == 0 && unsafe { app.add(0xdf4).read() } == 0,
            "unsupported app secondary settings"
        );
        ensure!(
            [word(0xe10), word(0xe14)] == [output.extent.width, output.extent.height],
            "unsupported app output extent change"
        );
        let vtable = unsafe { app.cast::<*const u8>().read_unaligned() };
        if vtable != image.wrapping_add(sv_core::sym!("ConcreteAppRendererLifecycleVtable") + 0x10000) {
            sv_core::startup_guard_log::observe_once("app settings owner class", vtable as u64, || {
                format!("app settings owner vptr {vtable:?} is not the mapped renderer lifecycle class")
            });
        }
        crate::startup_quality_live::publish_owner(image, app, output);
        eprintln!(
            "SkylineVice retained active SDL display {} and Vulkan output for the unchanged title mode {:?}",
            output.mode.display, requested
        );
        Ok(())
    })
}

/// # Safety
/// The arguments are the guarded image and its real app color-policy record.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_app_sdr_policy(
    image: *const u8,
    color: *const u8,
) -> bool {
    effect_bridge("app color policy", || {
        let output = guarded_app_output(image)?;
        ensure!(
            unsafe { color.add(0x1c).read() } == 0,
            "unsupported app HDR request"
        );
        ensure!(
            unsafe { app_title_mode(image) } == output.title_mode
                && output.format == vk::Format::R8G8B8A8_UNORM
                && output.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR,
            "app SDR policy does not match the active Vulkan surface"
        );
        ensure!(
            unsafe {
                image
                    .add(sv_core::sym!("RendererHdrOutputEnable") + 0x10000)
                    .read()
            } == 0,
            "unsupported existing app color-policy transition"
        );
        startup_postfx_lut_bake::publish_sdr_mode(
            image,
            startup_postfx_lut_bake::SdrOutputFacts {
                format: output.format,
                color_space: output.color_space,
                title_mode: output.title_mode,
                generation: output.generation,
            },
        )?;
        eprintln!("SkylineVice verified the active SDR surface for the stock app policy writes");
        Ok(())
    })
}

/// Called at the title's device producer on the renderer worker. AL denotes
/// completion of native device/output setup at the diagnostic boundary.
///
/// # Safety
/// `copied_config` must point to the title's initialized 0x1DA-byte config
/// at ELF VA 0x0E7BB970. `title_owner` identifies the engine owner saved in
/// the original renderer frame. The worker owns these inputs during startup.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_initialize_device_stage(
    copied_config: *const u8,
    title_owner: usize,
) -> bool {
    let result = catch_unwind(|| {
        let title_owner = NonZeroUsize::new(title_owner).context("missing title renderer owner")?;
        // The output extent feeds VideoOut attributes and the worker's TLS
        // defaults. The title count sizes the output target arrays.
        let word = |offset| unsafe { copied_config.add(offset).cast::<u32>().read_unaligned() };
        let byte = |offset| unsafe { copied_config.add(offset).read() };
        let width = word(0x114);
        let height = word(0x118);
        // 0x0851DEB0 builds the primary description from these logical
        // dimensions and format. The companion-view bit changes both fields.
        let companion_view = byte(0x194) & 0x80 != 0;
        let config = OutputConfig {
            worker: std::thread::current().id(),
            refresh_hz: word(0x11C),
            title_target_count: word(0x154),
            attachment: TitleAttachmentDesc {
                extent: vk::Extent2D { width, height },
                layers: 1,
                kind: 1,
                format: byte(0x124),
                layout_request: 0xff,
                sample_mode: 0,
                mip_levels: 1,
                options: 0x800,
                option_byte: if companion_view { 0x10 } else { 0 },
                usage_flags: if companion_view { 0xa8 } else { 0x28 },
                clear: StartupClear::Color([0.0; 4]),
            },
            secondary_enabled: byte(0x13c) == 1,
            title_mode: [word(0x170), word(0x174)],
        };
        ensure!(config.refresh_hz != 0, "invalid title output refresh rate");
        eprintln!(
            "SkylineVice title device request from {:?}: {}x{} at nominal {} Hz, {} title targets",
            config.worker, width, height, config.refresh_hz, config.title_target_count
        );
        request_output(config)?;
        crate::startup_reader_chokes::register_recorder(reader_recorder)?;
        crate::startup_reader_chokes::register_resolver(crate::startup_rawview_pool::reader_resolver)?;
        crate::startup_reader_chokes::startup_reader_deferred::register_recorder(deferred_recorder)?;
        crate::startup_row181_terrain_copy::register_recorder(deferred_recorder)?;
        crate::startup_row181_terrain_compute::register_recorder(deferred_recorder)?;
        crate::startup_color_picker::register_recorder(deferred_recorder)?;
        crate::startup_reader_draws::register_uploader(crate::renderer_resources::frame_upload_slice)?;
        crate::startup_transient_constants::register_slot_resolver()?;
        crate::startup_texel_views::register()?;
        crate::startup_grid_sampled::register()?;
        WORKER_CONTEXT.with_borrow_mut(|context| {
            // The replaced device path establishes the first empty deferred
            // bucket (0851C422–0851C46A) and the title slot count (0851C485).
            let image = unsafe {
                copied_config
                    .cast_mut()
                    .sub(sv_core::sym!("RendererStartupConfig") + 0x10000)
            };
            ensure!(config.title_target_count > 0, "missing title output slots");
            unsafe { initialize_frame_publication(image, config.title_target_count) }?;
            let key = context.slot.install(config.worker, title_owner)?;
            context.binding = Some((key, Extent::new(width, height)?));
            unsafe { crate::startup_cmd_recorders::initialize_engine_stamps(image) }?;
            context.primary_format = Some(config.attachment.format);
            crate::startup_frame_completion::publish_native_primary_output(config.attachment.format);
            // This stage replaces 0854399C -> 08517CA0, the only allocator of the
            // S# table [0E3BECD0] (0851A3A0/0851A3BB). Own that table natively:
            // PackSamplerDescriptorForSlot (0394D3F0) publishes into the state
            // registry and the cell stays null.
            unsafe { crate::startup_state_registry::claim_sampler_table(image.addr()) }
                .context("claim the retired sampler descriptor table")?;
            // AG2: the reader image tracker's per-recording journal follows recording abort /
            // acceptance, and (AG) it is the one access record of the regular / scene attachments.
            crate::startup_reader_chokes::register_recording_journal();
            sv_frame::startup_regular_targets::register_attachment_access(
                image.addr(), regular_attachment_access, record_regular_attachment_access);
            eprintln!(
                "SkylineVice installed native renderer context {key:?} on {:?}; native sampler table owner claimed [0E3BECD0]",
                config.worker
            );
            Ok(())
        })
    })
    .unwrap_or_else(|_| Err(anyhow::anyhow!("panic during title device handoff")));
    if let Err(error) = result {
        eprintln!("SkylineVice renderer output request failed: {error:#}");
        return false;
    }
    true
}

pub(crate) fn deferred_recorder(image: usize, ctx: usize, work: &mut dyn FnMut(&mut crate::startup_reader_chokes::Recording<'_>) -> Result<()>) -> Result<bool> {
    use crate::startup_reader_chokes::startup_reader_deferred as deferred;
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let (owner, _) = context.binding.context("deferred operation not on the renderer worker")?;
        context.slot.cpu_state(owner)?;
        let frame = context.first_frame.as_mut().context("no native deferred frame")?;
        ensure!(frame.owner == owner, "deferred worker owner changed");
        let (frame_image, identity) = frame.deferred_identity.context("unbound deferred frame")?;
        ensure!(frame_image == image, "foreign deferred image");
        // All primary render scopes are synchronous within this same exclusive
        // WORKER_CONTEXT borrow and cannot cross a guest continuation.
        let (tls, live_ctx) = unsafe { deferred::guest_thread_context(frame_image) };
        let device = crate::vk_device::with_startup_device(|_, _, d| Ok(d.clone()))?;
        deferred::record_on_frame(&mut frame.commands, &device, identity, image, ctx, tls, live_ctx, false, work)
    })
}

/// By-key GPU completion of a recording this worker's frame owner produced
/// (`FrameCommands::generation_status`, polled, never a wait). `Ok(true)` only
/// after the final submission's fence signalled. An open/queued recording is
/// `Ok(false)`. An aborted generation, a foreign/unknown key, another thread or
/// a reentrant call is an error: a CPU consumer must refuse, never publish.
pub(crate) fn frame_generation_retired(key: FrameGeneration) -> Result<bool> {
    use sv_frame::GenerationStatus as Status;
    WORKER_CONTEXT.with(|cell| {
        let mut context = cell
            .try_borrow_mut()
            .ok()
            .context("frame completion query inside a worker-context borrow")?;
        let frame = context
            .first_frame
            .as_mut()
            .context("frame completion query off the renderer frame owner")?;
        match frame.commands.generation_status(key)? {
            Status::Retired => Ok(true),
            Status::Recording | Status::Pending => Ok(false),
            Status::Aborted => anyhow::bail!("frame generation {key:?} was aborted; its GPU writes are not a receipt"),
        }
    })
}

/// Full key of the recording this worker's frame owner has open now. A
/// producer that records later in the same title call compares it with the
/// recording it is handed, so a rotated or foreign frame refuses. Error off
/// the frame owner, inside a worker-context borrow or with no open recording.
pub(crate) fn active_frame_generation() -> Result<FrameGeneration> {
    WORKER_CONTEXT.with(|cell| {
        let context = cell
            .try_borrow()
            .ok()
            .context("active frame query inside a worker-context borrow")?;
        let frame = context
            .first_frame
            .as_ref()
            .context("active frame query off the renderer frame owner")?;
        Ok(frame.commands.active().context("no open native frame recording")?.key())
    })
}

pub(crate) fn with_lighting<T>(key: FrameGeneration, work: impl FnOnce(&mut crate::native_lighting::LiveLighting) -> Result<T>) -> Result<T> {
    with_job_rt_frame(|frame| {
        let active = frame.commands.active().context("lighting requires a recording")?;
        ensure!(active.key() == key, "lighting recording changed");
        work(&mut frame.lighting)
    })
}

fn with_job_rt_frame<T>(work: impl FnOnce(&mut StartupFirstFrame) -> Result<T>) -> Result<T> {
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let (owner, _) = context.binding.context("missing RT renderer owner")?;
        context.slot.cpu_state(owner)?;
        let frame = context.first_frame.as_mut().context("missing RT frame owner")?;
        ensure!(frame.owner == owner, "RT job changed renderer owner");
        work(frame)
    })
}

/// Probe only the enabled device features. Release the pool before collecting inputs.
pub(crate) fn job_rt_capabilities() -> Result<()> {
    let guard = crate::vk_device::lock_renderer_pool()?;
    let pool = guard.as_ref().context("missing RT renderer pool")?;
    pool.enabled_shader_features.require_ray_tracing()?;
    Ok(())
}

pub(crate) fn stage_job_rt_inputs(
    key: FrameGeneration,
    input: crate::native_mainview::rt_frame::Staged,
) -> Result<()> {
    with_job_rt_frame(|frame| {
        let active = frame.commands.active().context("RT input staging needs an open recording")?;
        ensure!(active.key() == key, "RT input recording changed during collection");
        frame.rt_build_indices = None;
        frame.rt_inputs = Some((key, input));
        Ok(())
    })
}

pub(crate) fn take_job_rt_inputs() -> Result<crate::native_mainview::rt_frame::Staged> {
    with_job_rt_frame(|frame| {
        let active = frame.commands.active().context("RT input consumption needs an open recording")?;
        let (key, input) = frame.rt_inputs.take().context("missing job 78 RT inputs")?;
        ensure!(active.key() == key, "job 78 RT inputs belong to another recording");
        Ok(input)
    })
}

// The standalone path publishes trace-ready scenes. A model-only build cannot
// supply that view, including when scene zero is the only selected primary.
const STANDALONE_RT_SCENE: usize = usize::MAX;

/// Record the selected scene on the open job recording before its ray-query consumers.
pub(crate) fn record_job_rt_scene(
    key: sv_rt::startup_rt_scene::SceneKey,
    input: &sv_rt::native_rt_scene::SceneInput,
) -> Result<sv_rt::native_rt_scene::SceneLease> {
    record_job_rt(STANDALONE_RT_SCENE, |scene, commands, upload| {
        let stages = vk::PipelineStageFlags2::COMPUTE_SHADER | vk::PipelineStageFlags2::FRAGMENT_SHADER;
        unsafe { scene.record(commands, upload, key, input, stages) }
    })
}

/// Reserve a command lifetime before recording. The owner keeps every BLAS,
/// input and scratch allocation until submission retirement or recording abort.
pub(crate) fn record_job_rt_models(
    scene_index: usize, generation: FrameGeneration, key: sv_rt::startup_rt_scene::SceneKey,
    geometries: &[sv_rt::startup_rt_scene::Geometry<'_>],
) -> Result<sv_rt::startup_rt_scene::Bottoms> {
    ensure!(active_frame_generation()? == generation, "RT model recording rotated");
    ensure!(scene_index != STANDALONE_RT_SCENE, "invalid RT model scene index");
    record_job_rt(scene_index, |scene, commands, upload| {
        let token = std::sync::Arc::new(std::sync::OnceLock::new());
        commands.retain(generation, token.clone())?;
        let builds = unsafe { scene.record_models(commands, upload, key, geometries)? };
        token.set(builds.lease()).map_err(|_| anyhow::anyhow!("duplicate RT model lease"))?;
        Ok(builds)
    })
}

pub(crate) fn finish_job_rt_models(
    scene_index: usize, generation: FrameGeneration, bottoms: sv_rt::startup_rt_scene::Bottoms,
    instances: &[sv_rt::startup_rt_scene::SceneInstance],
    hits: std::sync::Arc<dyn Send + Sync>,
) -> Result<crate::native_rt_scene::BuildLease> {
    ensure!(active_frame_generation()? == generation, "RT instance recording rotated");
    ensure!(scene_index != STANDALONE_RT_SCENE, "invalid RT model scene index");
    record_job_rt(scene_index, |scene, commands, upload| {
        commands.retain(generation, hits)?;
        unsafe {
            scene.finish_models(commands, upload, bottoms, instances,
                ash::vk::PipelineStageFlags2::COMPUTE_SHADER)?;
        }
        scene.acquire_build(commands)
    })
}

fn record_job_rt<T>(scene_index: usize, record: impl FnOnce(
    &mut crate::native_rt_scene::NativeRtScene, &mut FrameCommands,
    &mut sv_vkcore::vk_upload_ring::UploadQueue,
) -> Result<T>) -> Result<T> {
    with_job_rt_frame(|frame| {
        let recording = frame.commands.active().context("RT build needs an open recording")?;
        let result = (|| -> Result<T> {
            let mut guard = crate::vk_device::lock_renderer_pool()?;
            let pool = guard.as_mut().context("missing RT renderer pool")?.services_mut();
            // 064137D0 visits separate scene records at 0BDB4720 + i * 460h.
            // Each has its own pending TLAS and three command banks' worth of leases.
            let scene = match frame.rt_scene.entry(scene_index) {
                std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::btree_map::Entry::Vacant(entry) => entry.insert(unsafe {
                    crate::native_rt_scene::NativeRtScene::new(
                        &pool.owner.instance,
                        pool.physical,
                        &pool.device,
                        pool.enabled_shader_features,
                        3,
                        scene_index,
                    )?
                }),
            };
            pool.ensure_upload_ring()?;
            let upload = pool.upload_ring.as_mut().context("missing RT upload ring")?;
            // create_startup_frame_commands and ensure_upload_ring use queue 0 of
            // this same family. Serialize uploads under the common renderer lock.
            record(scene, &mut frame.commands, upload)
        })();
        // A failed build may already have encoded commands. Release the pool lock
        // before discarding the recording and any primary lease it owns.
        if let Err(error) = &result {
            frame.abort_recording(recording.key())
                .with_context(|| format!("failed to discard RT recording after {error:#}"))?;
        }
        result
    })
}

fn selected_rt_builds(
    frame: &StartupFirstFrame, generation: FrameGeneration, indices: &[usize],
) -> Result<crate::native_rt_scene::BuildLease> {
    let active = frame.commands.active().context("RT build set needs an open recording")?;
    ensure!(active.key() == generation, "RT build set belongs to another recording");
    let builds = collect_rt_builds(indices, |index| {
        frame.rt_scene.get(&index).with_context(|| format!("missing RT scene {index}"))?
            .acquire_build(&frame.commands)
            .with_context(|| format!("RT scene {index} not recorded for {generation:?}"))
    })?;
    crate::native_rt_scene::combine_builds(builds)
}

fn collect_rt_builds<T>(indices: &[usize], mut acquire: impl FnMut(usize) -> Result<T>) -> Result<Vec<(usize, T)>> {
    ensure!(!indices.is_empty(), "empty RT build set");
    let mut seen = std::collections::BTreeSet::new();
    indices.iter().map(|&index| {
        ensure!(index != STANDALONE_RT_SCENE, "standalone RT scene in model build set");
        ensure!(seen.insert(index), "duplicate RT scene {index}");
        Ok((index, acquire(index)?))
    }).collect()
}

/// Publish only a complete range 41 dependency set. Command retention keeps
/// the actual leases alive, so later acquisitions recheck every generation.
pub(crate) fn publish_job_rt_builds(generation: FrameGeneration, indices: &[usize]) -> Result<()> {
    with_job_rt_frame(|frame| {
        selected_rt_builds(frame, generation, indices)?;
        frame.rt_build_indices = Some((generation, indices.to_vec()));
        Ok(())
    })
}

pub(crate) fn acquire_job_rt_build() -> Result<crate::native_rt_scene::BuildLease> {
    with_job_rt_frame(|frame| {
        if let Some((generation, indices)) = &frame.rt_build_indices {
            return selected_rt_builds(frame, *generation, indices);
        }
        frame.rt_scene.get(&STANDALONE_RT_SCENE).context("missing published RT build set")?.acquire_build(&frame.commands)
    })
}

pub(crate) fn acquire_job_rt_scene() -> Result<sv_rt::native_rt_scene::SceneLease> {
    with_job_rt_frame(|frame| {
        frame.rt_scene.get(&STANDALONE_RT_SCENE).context("missing standalone RT scene")?.acquire(&frame.commands)
    })
}

/// Publish an immutable C3 slice into this recording's mapped bank, without the renderer pool.
pub(crate) fn upload_c3(frame_key: FrameGeneration, bytes: &[u8]) -> Result<crate::startup_reader_draws::BufferSlice> {
    WORKER_CONTEXT.with(|cell| {
        let mut context = cell.try_borrow_mut().context("C3 publication inside a worker-context borrow")?;
        let frame = context.first_frame.as_mut().context("C3 publication off the recording owner")?;
        let slice = frame.commands.upload_c3(frame_key, bytes)?;
        Ok(crate::startup_reader_draws::BufferSlice {
            buffer: slice.buffer,
            offset: slice.offset,
            range: slice.range,
            lease: slice.lease,
        })
    })
}

/// Capture the selection before the recorder borrows the worker mutably.
/// A null or foreign guest context cannot consume another context's roots.
pub(crate) fn rotating_roots_for_draw(image: usize, ctx: usize) -> Option<StartupFrameRoots> {
    use crate::startup_reader_chokes::startup_reader_deferred as deferred;
    if ctx == 0 {
        return None;
    }
    WORKER_CONTEXT.with(|cell| {
        let worker = cell.try_borrow().ok()?;
        let frame = worker.first_frame.as_ref()?;
        let (bound_image, identity) = frame.deferred_identity?;
        let roots = frame.roots.as_ref()?;
        if image != bound_image || worker.binding?.0 != frame.owner {
            return None;
        }
        let generation = frame.commands.active()?.key();
        // SAFETY: this is the current admitted frame's mapped title image.
        let (tls, live_ctx) = unsafe { deferred::guest_thread_context(bound_image) };
        (ctx == live_ctx && generation == roots.generation && identity.matches(image, tls, ctx, generation))
            .then(|| roots.clone())
    })
}

/// Use only the calling thread's active recording; never open a new frame at
/// a declaration/projection entry or enqueue for a future frame.
pub(crate) fn try_resource_access_recording(image: usize, work: &mut dyn FnMut(&mut crate::startup_reader_chokes::Recording<'_>) -> Result<()>) -> Result<bool> {
    reader_recorder(image, work)
}

/// AG: whole-image reader-tracker state of a regular / scene attachment image. A tracked image
/// without one whole-image state (per-subresource runs) cannot serve the whole-image barriers.
fn regular_attachment_access(image: usize, vk_image: vk::Image) -> Result<Option<sv_frame::resource_access::AccessState>> {
    match crate::startup_reader_chokes::tracked_whole_access(image, vk_image)? {
        Some(state) => Ok(Some(state)),
        None => {
            ensure!(
                !crate::startup_reader_chokes::image_tracked(image, vk_image)?,
                "the reader tracker holds per-subresource states (no whole-image access)"
            );
            Ok(None)
        }
    }
}

/// AG: record-time state of a regular / scene attachment image (journaled against the
/// recording open on this thread).
fn record_regular_attachment_access(image: usize, vk_image: vk::Image, state: sv_frame::resource_access::AccessState) -> Result<()> {
    crate::startup_reader_chokes::adopt_layout(image, vk_image, state.layout, state.stage, state.access)
}

fn reader_recorder(_image: usize, work: &mut dyn FnMut(&mut crate::startup_reader_chokes::Recording<'_>) -> Result<()>) -> Result<bool> {
    WORKER_CONTEXT.with(|cell| {
        let mut context = cell.try_borrow_mut().context("native frame recorder is already borrowed")?;
        let Some(frame) = context.first_frame.as_mut() else { return Ok(false) };
        let Some(active) = frame.commands.active() else { return Ok(false) };
        let device = crate::vk_device::with_startup_device(|_, _, d| Ok(d.clone()))?;
        let key = active.key();
        let commands = &mut frame.commands;
        let mut retain = |lease| commands.retain(key, lease);
        work(&mut crate::startup_reader_chokes::Recording { device: &device, command: active.command_buffer(),
            frame: key.generation(), key: Some(key), dynamic_rendering: true, retain: &mut retain })?;
        Ok(true)
    })
}

/// Reserve native backing for the two engine renderer arenas after output is ready.
///
/// # Safety
/// `copied_config` must point to the title config passed to the device stage.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_reserve_post_device_ranges(
    copied_config: *const u8,
) -> bool {
    let result = catch_unwind(|| {
        let request = OUTPUT_REQUEST.lock().ok().context("output lock poisoned")?;
        ensure!(matches!(*request, Request::Complete(Some(worker)) if worker == std::thread::current().id()),
            "native output is unavailable for this worker");
        drop(request);
        ensure!(WORKER_CONTEXT.with_borrow(|context| context.binding.is_some()), "native renderer context is unavailable for this worker");
        // ELF 0x085439A7 and 0x085439DA read these two capacities.
        let first = unsafe { copied_config.add(0x160).cast::<u64>().read_unaligned() };
        let second = unsafe { copied_config.add(0x168).cast::<u64>().read_unaligned() };
        reserve_startup_ranges(first, second)?;
        // r145: the legacy descriptor pools stock InitializeAgcDeviceState
        // (08517CA0) creates at 0851A3B4..0851A4DB, at the same point on the same
        // worker: after the device stage (replaces the 08517CA0 call at
        // DEVICE_STAGE_CALL), before the first frame and before any streaming
        // completion is drained (the main loop starts after renderer init).
        let (pe_base, _) = sv_core::startup_core_win32::title_image().context("title image is not attached")?;
        let mut guest = startup_legacy_descriptor_pools::LiveGuest { pe_base };
        let (texture_pool, _) = startup_legacy_descriptor_pools::create_legacy_descriptor_pools(&mut guest)?;
        // r405: the texture pool is the console T32 heap; its global bindless sampled-image set
        // (element i = native view of heap slot i). Named refusal if the device lacks the
        // descriptor-indexing features or limits.
        sv_prim::startup_bindless_heap::init_on_renderer_device(texture_pool.count)?;
        // r261: the title packet-size cache (stock caller 08517CA0), once, before any frame code.
        // SAFETY: image attached, AGC imports bound, on the renderer worker.
        unsafe { startup_legacy_descriptor_pools::cache_dcb_event_packet_sizes(pe_base) };
        // SAFETY: still on the attached renderer worker, before mode-zero effects.
        unsafe { startup_technique_bootstrap::register(pe_base) };
        WORKER_CONTEXT.with_borrow_mut(|context| context.ranges_reserved = true);
        Ok(())
    })
    .unwrap_or_else(|_| Err(anyhow::anyhow!("panic during renderer range reservation")));
    if let Err(error) = result {
        eprintln!("SkylineVice post-device range reservation failed: {error:#}");
        return false;
    }
    true
}

/// Publish logical fullscreen clear combinations for the original worker.
/// The pinned image attachment checks the complete local shader-family blob.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_publish_default_clear_recipes() -> bool {
    let result = catch_unwind(|| {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (key, _) = context.binding.context("missing renderer context")?;
            ensure!(
                context.ranges_reserved,
                "renderer range reservation is incomplete"
            );
            ensure!(
                context.clear_recipes.is_none(),
                "default clear recipes already published"
            );
            let recipes = DefaultClearRecipes::from_verified_retail();
            eprintln!(
                "SkylineVice published {} logical default clear recipes for {key:?}",
                recipes.len()
            );
            context.clear_recipes = Some(recipes);
            Ok(())
        })
    })
    .unwrap_or_else(|_| Err(anyhow::anyhow!("panic during clear recipe publication")));
    if let Err(error) = result {
        eprintln!("SkylineVice clear recipe publication failed: {error:#}");
        return false;
    }
    true
}

/// Publish the depth-only presets as part of the installed renderer worker.
/// The byte-guarded startup block stops at the first stencil-enabled preset.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_publish_depth_only_defaults() -> bool {
    let result = catch_unwind(|| {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (key, _) = context.binding.context("missing renderer context")?;
            ensure!(
                context.clear_recipes.is_some(),
                "default clear recipes are unavailable"
            );
            ensure!(
                context.depth_only_defaults.is_none(),
                "depth-only defaults already published"
            );
            eprintln!(
                "SkylineVice published {} native depth-only defaults for {key:?}",
                RETAIL_DEPTH_ONLY_DEFAULTS.len()
            );
            context.depth_only_defaults = Some(RETAIL_DEPTH_ONLY_DEFAULTS);
            Ok(())
        })
    })
    .unwrap_or_else(|_| {
        Err(anyhow::anyhow!(
            "panic during depth-only default publication"
        ))
    });
    if let Err(error) = result {
        eprintln!("SkylineVice depth-only default publication failed: {error:#}");
        return false;
    }
    true
}

/// Publish the next original fixed-state groups for the same renderer worker.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_publish_startup_fixed_defaults() -> bool {
    let result = catch_unwind(|| {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (key, _) = context.binding.context("missing renderer context")?;
            ensure!(context.depth_only_defaults.is_some(), "depth-only defaults are unavailable");
            ensure!(context.fixed_defaults.is_none(), "startup fixed defaults already published");
            let presets = StartupFixedDefaults::new();
            eprintln!(
                "SkylineVice published {} stencil, {} raster, and {} color-mask defaults plus {:?} prewarm for {key:?}",
                presets.stencil.len(), presets.raster.len(),
                presets.color.len(), presets.alpha_only.shared_writes,
            );
            context.fixed_defaults = Some(presets);
            Ok(())
        })
    })
    .unwrap_or_else(|_| Err(anyhow::anyhow!("panic during startup fixed-state publication")));
    if let Err(error) = result {
        eprintln!("SkylineVice startup fixed-state publication failed: {error:#}");
        return false;
    }
    true
}

/// Publish the default sampler recipe and the following twelve blend presets.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_publish_startup_sampler_and_blend() -> bool {
    let result = catch_unwind(|| {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (key, _) = context.binding.context("missing renderer context")?;
            ensure!(
                context.fixed_defaults.is_some(),
                "startup fixed defaults are unavailable"
            );
            ensure!(
                context.sampler_and_blend.is_none(),
                "startup sampler and blend already published"
            );
            let state = StartupSamplerAndBlend::new();
            eprintln!(
                "SkylineVice published one sampler (max LOD {}) and {} blend defaults for {key:?}",
                state.sampler.max_lod,
                state.blends.len(),
            );
            context.sampler_and_blend = Some(state);
            Ok(())
        })
    })
    .unwrap_or_else(|_| {
        Err(anyhow::anyhow!(
            "panic during startup sampler and blend publication"
        ))
    });
    if let Err(error) = result {
        eprintln!("SkylineVice startup sampler and blend publication failed: {error:#}");
        return false;
    }
    true
}

/// Lower only the viewport and adjacent field. The PE bridge supplies the
/// original live-ins and continues through the title's global/guard suffix.
///
/// # Safety
/// `copied_config` must be the same title config used at device creation.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_lower_cpu_defaults(copied_config: *const u8) -> bool {
    let result = catch_unwind(|| {
        let width = unsafe { copied_config.add(0x114).cast::<u32>().read_unaligned() };
        let height = unsafe { copied_config.add(0x118).cast::<u32>().read_unaligned() };
        lower_worker_cpu_defaults(Extent::new(width, height)?)
    })
    .unwrap_or_else(|_| Err(anyhow::anyhow!("panic during worker CPU defaults")));
    if let Err(error) = result {
        eprintln!("SkylineVice CPU-default initialization failed: {error:#}");
        return false;
    }
    true
}

fn lower_worker_cpu_defaults(live_extent: Extent) -> Result<()> {
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let (key, committed_extent) = context.binding.context("missing renderer context")?;
        ensure!(
            context.sampler_and_blend.is_some(),
            "startup sampler and blend defaults are unavailable"
        );
        ensure!(
            live_extent == committed_extent,
            "title CPU-default extent changed after output creation"
        );
        let defaults = context.slot.lower_cpu_defaults(key, live_extent)?;
        eprintln!("SkylineVice worker CPU defaults {defaults:?}");
        Ok(())
    })
}

/// Prewarm the six ordered engine configuration keys after the stock AMPR stage
/// (r152: on the base's libAmpr) returned success.
///
/// # Safety
/// `resolved_format` must address the primary format in the committed title config.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_clear_configurations(
    resolved_format: *const u8,
) -> bool {
    let result = catch_unwind(|| {
        let resolved_format = unsafe { resolved_format.read() };
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (key, _) = context.binding.context("missing renderer context")?;
            context.slot.cpu_state(key)?;
            ensure!(
                context.clear_configurations.is_none(),
                "clear configurations were already published"
            );
            ensure!(
                Some(resolved_format) == context.primary_format,
                "title output format changed after device creation"
            );
            let primary = match resolved_format {
                0x1c => vk::Format::R8G8B8A8_UNORM,
                0x1d => vk::Format::R8G8B8A8_SRGB,
                _ => anyhow::bail!("unsupported resolved clear format {resolved_format:#x}"),
            };
            let colors = [
                primary,
                vk::Format::R8G8B8A8_SRGB,
                vk::Format::B10G11R11_UFLOAT_PACK32,
            ];
            let depth = vk::Format::D32_SFLOAT;
            check_clear_configuration_formats(&colors, depth)?;
            let fixed = context
                .fixed_defaults
                .as_ref()
                .context("missing fixed defaults")?;
            let depth_only = context
                .depth_only_defaults
                .as_ref()
                .context("missing depth defaults")?;
            let recipes = context
                .clear_recipes
                .as_ref()
                .context("missing clear recipes")?;
            let configurations = StartupClearConfigurations::new(
                ClearConfiguration {
                    shader: recipes.ordinary(),
                    writes: fixed.color[1],
                    depth_state: depth_only[6],
                    raster: fixed.raster[2],
                    topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                    colors: clear_color_slots(primary),
                    depth: None,
                },
                colors,
                depth,
            )?;
            eprintln!(
                "SkylineVice prewarmed native clear configurations {:?} ({} unique) for {key:?}",
                configurations.order,
                configurations.entries.len()
            );
            context.clear_configurations = Some(configurations);
            Ok(())
        })
    })
    .unwrap_or_else(|_| {
        Err(anyhow::anyhow!(
            "panic during startup clear configuration publication"
        ))
    });
    if let Err(error) = result {
        eprintln!("SkylineVice clear configuration publication failed: {error:#}");
        return false;
    }
    true
}

/// Validate the new camera's CPU inputs on the installed renderer worker.
/// The title still owns its camera object and constructs it with its allocator.
///
/// # Safety
/// The dimensions point to two consecutive title dwords. The guard points
/// to the title camera guard followed four bytes later by six aligned slots.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_camera(
    display: *const u32,
    camera: *const u32,
    guard: *const u8,
) -> bool {
    let result = catch_unwind(|| {
        let extent = |pair: *const u32| unsafe { Extent::new(pair.read(), pair.add(1).read()) };
        let display = extent(display)?;
        let dimensions = extent(camera)?;
        ensure!(
            unsafe { guard.read() } == 0,
            "title camera owner was already initialized"
        );
        let slots = unsafe { std::slice::from_raw_parts(guard.add(4).cast::<usize>(), 6) };
        ensure!(
            slots.iter().all(|&slot| slot == 0),
            "title camera slots already own an object"
        );
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (key, committed) = context.binding.context("missing camera renderer owner")?;
            context.slot.cpu_state(key)?;
            ensure!(
                context.clear_configurations.is_some(),
                "clear configurations are unavailable"
            );
            ensure!(
                context.camera_preparation.is_none(),
                "camera preparation already started"
            );
            ensure!(
                display == committed,
                "title display extent differs from the committed Vulkan output"
            );
            eprintln!("SkylineVice preparing startup camera {dimensions:?} for {key:?}");
            context.camera_preparation = Some(StartupCamera {
                viewport: Viewport::from_extent(Some(dimensions)),
                active: None,
                prepared: [None; 6],
                constants: None,
            });
            Ok(())
        })
    })
    .unwrap_or_else(|_| Err(anyhow::anyhow!("panic preparing startup camera")));
    if let Err(error) = result {
        eprintln!("SkylineVice camera preparation failed: {error:#}");
        return false;
    }
    true
}

/// Finishes a slot's CPU callback after the original matrix work.
/// The title publishes its existing heap object immediately after this call.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_finish_startup_camera_slot(
    camera: usize,
    title_active: usize,
    slot: usize,
) -> bool {
    let result = catch_unwind(|| {
        let camera = NonZeroUsize::new(camera).context("missing constructed camera")?;
        ensure!(camera.get().is_multiple_of(16), "unaligned camera object");
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (key, _) = context.binding.context("missing camera renderer owner")?;
            context.slot.cpu_state(key)?;
            let state = context
                .camera_preparation
                .as_mut()
                .context("startup camera was not prepared")?;
            let next_slot = state.prepared.iter().position(Option::is_none);
            ensure!(next_slot == Some(slot), "unexpected startup camera slot order");
            ensure!(!state.prepared.contains(&Some(camera)), "startup camera allocation was reused");
            let title_active = NonZeroUsize::new(title_active);
            ensure!(
                state.active != Some(camera) && title_active != Some(camera),
                "active camera callback requires native rollover state"
            );
            ensure!(
                state.active == title_active,
                "native and title camera activation differ"
            );
            eprintln!(
                "SkylineVice completed startup camera slot {slot} CPU callback at {camera:#x} for {key:?}"
            );
            state.prepared[slot] = Some(camera);
            Ok(())
        })
    })
    .unwrap_or_else(|_| Err(anyhow::anyhow!("panic finishing startup camera")));
    if let Err(error) = result {
        eprintln!("SkylineVice camera callback stopped: {error:#}");
        return false;
    }
    true
}

/// Publish the immutable default range before the original title guard store.
///
/// # Safety
/// `slots` points to the six title-owned addresses. `record` points to the
/// three qwords starting at the title resource's count field.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_camera_constants(
    slots: *const usize,
    existing: bool,
    record: *const [u64; 3],
) -> bool {
    let result = catch_unwind(|| {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (key, _) = context.binding.context("missing camera renderer owner")?;
            context.slot.cpu_state(key)?;
            let camera = context
                .camera_preparation
                .as_mut()
                .context("missing startup cameras")?;
            let slots = unsafe { std::slice::from_raw_parts(slots, 6) };
            ensure!(
                camera
                    .prepared
                    .iter()
                    .zip(slots)
                    .all(|(expected, &actual)| {
                        expected.is_some() && *expected == NonZeroUsize::new(actual)
                    }),
                "camera constant initialization requires six published cameras"
            );
            if existing {
                ensure!(
                    camera.constants.is_some(),
                    "unrecognized existing title camera constant record"
                );
                return Ok(());
            }
            ensure!(
                camera.constants.is_none(),
                "camera constants already allocated"
            );
            ensure!(
                unsafe { record.read() } == [0; 3],
                "title camera constant record is not cold"
            );
            let constants = create_zero_camera_constants()?;
            eprintln!(
                "SkylineVice published zeroed 128-byte camera constants {:?} for {key:?}",
                constants.handle()
            );
            camera.constants = Some(constants);
            Ok(())
        })
    })
    .unwrap_or_else(|_| Err(anyhow::anyhow!("panic publishing camera constants")));
    if let Err(error) = result {
        eprintln!("SkylineVice camera constant publication failed: {error:#}");
        return false;
    }
    true
}

/// Publish native text techniques from the byte-verified local shader family.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_publish_startup_text() -> bool {
    let result = catch_unwind(|| {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (key, _) = context.binding.context("missing text renderer owner")?;
            context.slot.cpu_state(key)?;
            let camera = context
                .camera_preparation
                .as_ref()
                .context("missing startup cameras")?;
            ensure!(
                camera.constants.is_some(),
                "startup camera constants are unavailable"
            );
            let sampler = context
                .sampler_and_blend
                .as_ref()
                .context("missing renderer sampler defaults")?
                .sampler;
            ensure!(context.text.is_none(), "startup text already published");
            let text = StartupText {
                techniques: [
                    TextTechnique {
                        vertex: (0x1a6, 0x260),
                        fragment: (0x66e, 0x2e0),
                    },
                    TextTechnique {
                        vertex: (0x1a6, 0x260),
                        fragment: (0xbbf, 0x360),
                    },
                ],
                samplers: [
                    sampler,
                    SamplerPreset {
                        filter: vk::Filter::NEAREST,
                        mipmap: vk::SamplerMipmapMode::NEAREST,
                        ..sampler
                    },
                ],
                atlas: AtlasState::Empty,
                font: FontState::Empty,
            };
            eprintln!(
                "SkylineVice published {} text techniques and {} sampler recipes for {key:?}",
                text.techniques.len(),
                text.samplers.len()
            );
            context.text = Some(text);
            Ok(())
        })
    })
    .unwrap_or_else(|_| Err(anyhow::anyhow!("panic publishing startup text")));
    if let Err(error) = result {
        eprintln!("SkylineVice startup text publication failed: {error:#}");
        return false;
    }
    true
}



/// Validate the exact CPU parser output and publish a fenced native atlas.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_upload_startup_font_atlas(
    desc: *const u8,
    source: *const u8,
    local_payload: *const u8,
    font: usize,
) -> bool {
    let result = catch_unwind(|| {
        let mut logical = [0; 14];
        ensure!(font != 0 && font.is_multiple_of(16), "invalid font CPU allocation");
        let wrapper = desc.addr().checked_sub(8).context("invalid DDS wrapper address")?;
        read_title_memory(desc, &mut logical)?;
        ensure!(logical == [0, 1, 0x80, 0, 1, 0, 1, 0x3d, 0xff, 0, 1, 0, 0, 0],
            "unexpected retail atlas descriptor {logical:02x?}");
        let mut record = [0; 32];
        read_title_memory(source, &mut record)?;
        let pixels = usize::from_le_bytes(record[..8].try_into().unwrap()) as *const u8;
        let len = usize::from_le_bytes(record[8..16].try_into().unwrap());
        ensure!(record[16..] == [0; 16], "unsupported retail atlas source options");
        ensure!(len == 0x8000, "unexpected retail atlas byte count {len:#x}");
        let mut actual = vec![0; len];
        let mut expected = vec![0; len];
        read_title_memory(pixels, &mut actual)?;
        read_title_memory(local_payload, &mut expected)?;
        ensure!(actual == expected, "retail atlas bytes differ from the verified embedded DDS");
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (key, _) = context.binding.context("missing text renderer owner")?;
            context.slot.cpu_state(key)?;
            let text = context.text.as_mut().context("missing text techniques")?;
            ensure!(matches!(text.atlas, AtlasState::Empty), "atlas already started");
            ensure!(matches!(text.font, FontState::Empty), "font already started");
            let upload = upload_startup_atlas(&actual)?;
            text.atlas = AtlasState::Uploading(Box::new(upload));
            eprintln!("SkylineVice submitted 0x8000 title atlas bytes for {key:?}");
            let AtlasState::Uploading(pending) = &mut text.atlas else {
                unreachable!();
            };
            let atlas = crate::startup_watchdog::poll_phase("title atlas upload fence", || pending.try_finish())?;
            text.atlas = AtlasState::Ready(Box::new(atlas));
            if let AtlasState::Ready(atlas) = &text.atlas {
                eprintln!("SkylineVice atlas fence signaled; published native R8_UNORM view {:?} with SDF technique {:?} for {key:?}",
                    atlas.sampled_view(), text.techniques[1]);
            }
            text.font = FontState::Parsing { cpu: font, wrapper };
            Ok(())
        })
    })
    .unwrap_or_else(|_| Err(anyhow::anyhow!("panic during title atlas upload")));
    if let Err(error) = result {
        eprintln!("SkylineVice title atlas upload failed: {error:#}");
        return false;
    }
    true
}

/// Admit the parsed font only after the original CPU parser and upload finish.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_finish_startup_font(cpu: usize, wrapper: usize) -> bool {
    let result = catch_unwind(|| {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (key, _) = context.binding.context("missing font renderer owner")?;
            context.slot.cpu_state(key)?;
            let text = context.text.as_mut().context("missing text owner")?;
            ensure!(
                matches!(text.atlas, AtlasState::Ready(_)),
                "font atlas is not ready"
            );
            let FontState::Parsing {
                cpu: expected,
                wrapper: expected_wrapper,
            } = text.font
            else {
                anyhow::bail!("font parser was not started");
            };
            ensure!(
                cpu == expected && wrapper == expected_wrapper,
                "font parser identity changed"
            );
            let mut format = [0];
            read_title_memory((wrapper + 0xf) as *const u8, &mut format)?;
            ensure!(
                format == [0x3d],
                "font parser did not select the SDF technique"
            );
            let mut fields = [0; 0x40];
            read_title_memory(cpu as *const u8, &mut fields)?;
            let word = |offset| u16::from_le_bytes(fields[offset..offset + 2].try_into().unwrap());
            let pointer =
                |offset| usize::from_le_bytes(fields[offset..offset + 8].try_into().unwrap());
            ensure!(
                word(0x2c) == 95 && word(0x34) == 112 && word(0x36) == 91,
                "unexpected parsed Helvetica metrics"
            );
            let mut glyphs = [0; 95 * 14];
            read_title_memory(pointer(8) as *const u8, &mut glyphs)?;
            ensure!(
                glyphs
                    .as_chunks::<14>()
                    .0
                    .iter()
                    .zip(32_u16..=126)
                    .all(|(glyph, id)| {
                        u16::from_le_bytes(glyph[..2].try_into().unwrap()) == id
                    }),
                "incomplete Helvetica glyph table"
            );
            let mut pairs = [0; 137 * 4];
            read_title_memory(pointer(0x10) as *const u8, &mut pairs)?;
            ensure!(
                pointer(0) == 0 && pointer(0x18) == 0,
                "legacy GPU fields were unexpectedly populated"
            );
            eprintln!(
                "SkylineVice finished 95 title glyphs for {key:?}, native SDF technique {:?}",
                text.techniques[1]
            );
            text.font = FontState::Parsed { cpu, wrapper };
            Ok(())
        })
    })
    .unwrap_or_else(|_| Err(anyhow::anyhow!("panic finishing title font")));
    if let Err(error) = result {
        eprintln!("SkylineVice title font finish failed: {error:#}");
        return false;
    }
    true
}

/// Publish the CPU parser object alongside its native atlas and SDF identity.
/// The next stock instruction releases the separate DDS wrapper.
#[unsafe(no_mangle)]
pub extern "sysv64" fn skylinevice_publish_startup_font(cpu: usize, wrapper: usize) -> bool {
    let result = catch_unwind(|| {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (key, _) = context.binding.context("missing font renderer owner")?;
            context.slot.cpu_state(key)?;
            let text = context.text.as_mut().context("missing text owner")?;
            ensure!(matches!(text.font, FontState::Parsed { cpu: parsed, wrapper: input } if parsed == cpu && input == wrapper),
                "title did not return the completed font and its DDS wrapper");
            eprintln!("SkylineVice published the native font with title CPU metadata at {cpu:#x} for {key:?}");
            text.font = FontState::Published { cpu };
            Ok(())
        })
    })
    .unwrap_or_else(|_| Err(anyhow::anyhow!("panic publishing title font")));
    if let Err(error) = result {
        eprintln!("SkylineVice title font publication failed: {error:#}");
        return false;
    }
    true
}


pub(crate) use sv_frame::startup_frame_ring_lock::frame_ring_lock;

unsafe fn initialize_frame_publication(image: *mut u8, slot_count: u32) -> Result<()> {
    let (lock, unlock, ring_lock) = unsafe { frame_ring_lock(image) };
    let initialized = unsafe {
        lock(ring_lock);
        let consumer = image.add((sv_core::sym!("OutputInitializeFramePublicationImageOperand14") + 0x10000)).cast::<u32>();
        let producer = image.add((sv_core::sym!("OutputInitializeFramePublicationImageOperand15") + 0x10000)).cast::<u32>();
        let first = image.add((sv_core::sym!("OutputInitializeFramePublicationImageOperand16") + 0x10000)).cast::<u64>();
        let count = image.add((sv_core::sym!("OutputInitializeFramePublicationImageOperand17") + 0x10000)).cast::<u32>();
        let cold = consumer.read() == 0 && producer.read() == 0 && first.read() == 0
            && count.read() == 0;
        if cold {
            producer.write(1);
            first.write(0);
            count.write(slot_count);
        }
        unlock(ring_lock);
        cold
    };
    ensure!(initialized, "unexpected deferred CPU ring or title slot count at output setup");
    Ok(())
}

/// # Safety
/// Called only from the pinned inner frame helper. The shim supplies the
/// actual timing owner and the verified stock sceKernelReadTsc import.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_begin_startup_frame(
    image: *mut u8,
    timing_owner: usize,
    tick: SampleTitleTick,
) -> bool {
    // Non-admitted RunInitialFrameSetup callers: the first frame (epoch 0) creates the native
    // recording owner; afterwards (alternate-output 05308C64, scheduler-first 06F64C55, ...) the
    // same per-frame begin as the regular callback runs, without the regular callback's
    // admission word, which only the regular callback takes (0113C915).
    let later = WORKER_CONTEXT.with_borrow(|context| context.first_frame.is_some());
    if later {
        return effect_bridge_result("non-admitted frame begin", || unsafe {
            let began = begin_owned_frame_with(image, timing_owner, tick, true, false)?;
            // U2 (S 3.2 item 3): job 62's world-frame begin (06F684EA) also acquires and clears the
            // primary lease of (output generation, frame.output_slot), so every world frame has one.
            if began && let Err(error) = startup_regular_finish::world_frame_end::begin_world_frame_primary(image) {
                crate::startup_frame_admission::finished();
                abort_unsubmitted_frame_end();
                return Err(error.context("world frame primary lease at the job-62 begin 06F684EA"));
            }
            Ok(began)
        })
        .unwrap_or(false);
    }
    effect_bridge("frame begin", || {
        ensure!(unsafe { begin_owned_frame(image, timing_owner, tick, false) }?,
            "initial recording bank is busy");
        Ok(())
    })
}

/// # Safety
/// The regular callback must hold the original admission word in state 4.
/// Pass the live title image, its timing owner and the verified stock TSC import.
/// Returns 1 for a native recording, 0 for a busy refusal, or -1 for a trap.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_begin_regular_frame(
    image: *mut u8,
    timing_owner: usize,
    tick: SampleTitleTick,
) -> i32 {
    let status = effect_bridge_result("regular frame begin", || {
        Ok(i32::from(unsafe { begin_owned_frame(image, timing_owner, tick, true) }?))
    })
    .unwrap_or(-1);
    unsafe { crate::startup_witness_trace::regular_begin(image, status) };
    status
}

/// Report each busy reason once per traced epoch. The predecessor is the
/// actual polled receipt, not the next bank.
fn log_begin_decline(
    epoch: u32,
    post_handoff: bool,
    predecessor: Option<FrameGeneration>,
    reason: &'static str,
) {
    if !post_handoff && !trace_renderer_frame(epoch) {
        return;
    }
    thread_local! {
        static SEEN: std::cell::RefCell<(Option<u32>, Vec<&'static str>)> =
            const { std::cell::RefCell::new((None, Vec::new())) };
    };
    let first = SEEN.with_borrow_mut(|(current_epoch, reasons)| {
        if *current_epoch != Some(epoch) {
            *current_epoch = Some(epoch);
            reasons.clear();
        }
        if reasons.contains(&reason) {
            false
        } else {
            reasons.push(reason);
            true
        }
    });
    if first {
        eprintln!("SkylineVice regular frame begin busy: requested epoch {epoch}: {reason}; predecessor {predecessor:?}");
    }
}

/// Stock `BeginRendererFrameRecording` 019893B6..019893FD: with transient mode 1 and
/// a nonzero active-slot count at `0E3D1F28`, lock then immediately unlock each
/// 0x50-byte physical pool header of `*0E3D1F00` (slot 0..count) using the title's
/// recursive lock (ELF 1050/1000). It only orders this thread after a planner
/// thread that holds a pool lock; it mutates nothing.
///
/// # Safety
/// `image` is the live mapped title and the caller is a title-attached thread.
unsafe fn sweep_transient_pool_locks(image: *mut u8) -> Result<()> {
    let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
    let active = qword(sv_core::sym!("RetailTransientRendererSlotCount") + 0x10000);
    if active == 0 {
        return Ok(());
    }
    ensure!(
        active <= qword(sv_core::sym!("RetailTransientRendererSlotCapacity") + 0x10000),
        "transient frame sweep: {active} active pools exceed the allocated count"
    );
    let pools = qword(sv_core::sym!("WitnessR25WitnessGenG181") + 0x10000) as *mut u8;
    ensure!(!pools.is_null(), "transient frame sweep: missing physical pool array");
    let (lock, unlock, _) = unsafe { frame_ring_lock(image) };
    for slot in 0..active {
        let pool = unsafe { pools.add(slot * 0x50) };
        unsafe {
            lock(pool);
            unlock(pool);
        }
    }
    Ok(())
}

unsafe fn begin_owned_frame(
    image: *mut u8,
    timing_owner: usize,
    tick: SampleTitleTick,
    regular: bool,
) -> Result<bool> {
    unsafe { begin_owned_frame_with(image, timing_owner, tick, regular, regular) }
}

unsafe fn begin_owned_frame_with(
    image: *mut u8,
    timing_owner: usize,
    tick: SampleTitleTick,
    regular: bool,
    admitted: bool,
) -> Result<bool> {
    let byte = |rva| unsafe { image.add(rva).read() };
    let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
    let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
    let timing_owner = NonZeroUsize::new(timing_owner).context("missing title frame timing owner")?;
    // r436: no frame is admitted on this thread until this begin produced its recording.
    crate::startup_frame_admission::begin_attempt();
    ensure!(qword(sv_core::sym!("WorkerContextCompleteRegularTransientHandoffImageOperand1") + 0x10000) == timing_owner.get(), "frame timing owner changed");
    if admitted {
        ensure!(unsafe { regular_frame_admitted(image) }, "regular callback has no title admission");
    }
    ensure!(
        byte(sv_core::sym!("StartupAuxiliaryClearSelectionMode") + 0x10000) == 0
            && byte(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000) == 0,
        "only the single-output mode-zero frame is admitted"
    );
    let profile = byte(sv_core::sym!("RetailFrameProfileEnable") + 0x10000);
    let latency = byte(sv_core::sym!("RendererFrameInstrumentationEnable") + 0x10000);
    ensure!(profile == 0 && latency == 0,
        "unported frame profiling: E758040={profile:#x}, E3BEB40={latency:#x}, tag={:#x}, mode={:#x}",
        qword(sv_core::sym!("RetailFrameProfilingTag") + 0x10000),
        byte(sv_core::sym!("PrimAgcdirectArmStockOrderAndSteadyNoopImageOperand2") + 0x10000)
    );
    let transient_mode = byte(sv_core::sym!("RetailTransientRendererMode") + 0x10000);
    ensure!(transient_mode <= 1,
        "unported frame resource lock or transient mode: E384158={transient_mode:#x}, E3D1F28={:#x}, E3D1F00={:#x}",
        qword(sv_core::sym!("RetailTransientRendererSlotCount") + 0x10000),
        qword(sv_core::sym!("WitnessR25WitnessGenG181") + 0x10000)
    );
    // Mode 1 is stored by the row 252 drain (08530BEA) after every slot was placed
    // (natively, here). The only mode-1 work in the stock begin is the pool-lock
    // sweep at 019893B6..019893FD, reproduced exactly instead of refusing.
    if transient_mode == 1 {
        unsafe { sweep_transient_pool_locks(image)? };
    }
    let accounting = word(sv_core::sym!("RendererPackedSubmissionAccounting") + 0x10000);
    ensure!(accounting & 0x00ff_ff00 == 0,
        "unported frame submission accounting: E384150={accounting:#010x}, E6B6668={:#x}",
        word(sv_core::sym!("RetiredConsoleSubmissionAccounting") + 0x10000)
    );
    ensure!(
        byte(sv_core::sym!("RendererFrameRecordingReadyByte") + 0x10000) == 0
            && (sv_core::sym!("RendererContextPublicationZeroField") + 0x10000
                ..sv_core::sym!("RetailLegacyFrameTimingRecords") + 0x10000)
                .step_by(4)
                .all(|rva| word(rva) == 0)
            && (sv_core::sym!("RetailLegacyFrameTimingRecords") + 0x10000
                ..sv_core::sym!("RetailLegacyFrameTimingRecordsEnd") + 0x10000)
                .step_by(8)
                .all(|rva| qword(rva) == 0)
            && qword(sv_core::sym!("RendererInitialFrameSetupObject") + 0x10000) == 0,
        "unexpected legacy frame publication"
    );
    let epoch = word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000);
    // r225: CPU-locked texfamily lanes (0133E600 texture arm) written since the last frame are
    // uploaded on the renderer queue before this frame's recorded work can sample them (the
    // rotating-buffer contract is stated at `flush_cpu_locked`). No renderer lock is held here.
    crate::startup_prim_texfamily::flush_cpu_locked(u64::from(epoch))
        .context("texfamily CPU-locked texture flush")?;
    let output_slot = word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000);
    let scissor = unsafe { image.add((sv_core::sym!("OutputBeginOwnedFrameImageOperand18") + 0x10000)).cast::<[u32; 4]>().read_unaligned() };
    ensure!(scissor == [0, 0, 0x3fff, 0x3fff], "unexpected frame scissor seed");
    let scissor = vk::Rect2D {
        offset: vk::Offset2D::default(),
        extent: vk::Extent2D { width: scissor[2], height: scissor[3] },
    };
    let began = WORKER_CONTEXT.with_borrow_mut(|context| {
        let (owner, _) = context.binding.context("missing native frame owner on callback thread")?;
        context.slot.cpu_state(owner)?;
        let output = context.app_output.context("missing applied app output")?;
        ensure!(
            context.post_default.is_some()
                && context.primary_format == Some(0x1c)
                && output_slot < output.title_target_count
                && word(sv_core::sym!("OutputInitializeFramePublicationImageOperand17") + 0x10000) == output.title_target_count
                && [word(sv_core::sym!("OutputSkylineviceAppRatioAxisImageOperand12") + 0x10000), word(sv_core::sym!("RendererConfiguredOutputHeight") + 0x10000)] == [output.extent.width, output.extent.height],
            "frame begin is outside the committed startup output state"
        );
        let timer = context.timer.as_mut().context("missing native frame timer")?;
        ensure!(timer.pair.is_none(), "prior native GPU timing work exists");

        let mut initial = None;
        let mut capture_output = None;
        let mut adopted: Option<FrameGeneration> = None;
        let frame = if regular {
            let frame = context.first_frame.as_mut().context("callback thread has no native recording owner")?;
            ensure!(frame.owner == owner && frame.timing_owner == timing_owner
                    && frame.output_count == output.title_target_count,
                "regular frame/callback renderer ownership changed");
            let primary = context.primary_output.as_ref().context("missing prior output owner")?;
            // r372: a native render job of this frame already began the recording (the job
            // queue drains before this callback); adopt it. The predecessor checks ran then.
            adopted = frame.early_job_recording.take()
                .filter(|early| frame.commands.active().is_some_and(|active| active.key() == *early));
            if let Some(early) = adopted {
                ensure!(frame.primary.is_none() && early.epoch() == epoch,
                    "regular begin for {epoch}/{output_slot} cannot adopt job recording {early:?}");
            } else {
                ensure!(frame.primary.is_none() && frame.commands.active().is_none(),
                    "regular begin for {epoch}/{output_slot} still has an active recording or primary lease");
                // Job 62 calls RunInitialFrameSetup at 06F684EA and continues to
                // 06F686BD without checking its return. Only admitted callbacks
                // can defer this begin while the verified predecessor is busy.
                let policy = if admitted { PredecessorPolicy::Poll } else { PredecessorPolicy::Required };
                if let Some(predecessor) = frame.poll_regular_predecessor(primary, (epoch, output_slot), policy)? {
                    log_begin_decline(epoch, frame.trace_post_handoff_frame(epoch), Some(predecessor), "previous frame fence unsignalled");
                    return Ok(false);
                }
                if !primary.lock().map_err(|_| anyhow::anyhow!("regular output lock poisoned"))?
                    .poll_abandoned_primary()?
                {
                    log_begin_decline(epoch, frame.trace_post_handoff_frame(epoch), None, "abandoned primary acquire still recycling");
                    return Ok(false);
                }
            }
            capture_output = Some(primary);
            frame
        } else {
            ensure!(context.first_frame.is_none() && epoch == 0 && output_slot == 0,
                "startup frame requires the initial epoch and output slot");
            initial.insert(StartupFirstFrame {
                deferred_identity: None,
                commands: create_startup_frame_commands()?,
                rt_scene: Default::default(),
                rt_build_indices: None,
                lighting: Default::default(),
                rt_inputs: None,
                owner,
                timing_owner,
                output_slot,
                output_count: output.title_target_count,
                timing_indices: [0, -7, -7],
                pending_scissor: scissor,
                constants: None,
                roots: None,
                primary: None,
                regular_pass: None,
                job30_ui_pass: None,
                world_frame: None,
                regular_snapshot: None,
                regular_ui: None,
                regular_inherited_defaults: None,
                regular_output_backing: None,
                frame_capture: None,
                primary_prepare_pending: false,
                camera: None,
                worker_defaults: None,
                mode: None,
                submission: None,
                next_frame: None,
                early_job_recording: None,
                post_handoff_trace_start: None,
                sample_zero_pixels: 0xf,
            })
        };

        // The short timing ring and signed selector are independent of the
        // epoch % 3 command bank. With no native timing pair there are no GPU
        // samples to fetch when the archive selector catches up.
        let [short, signed, archive] = frame.timing_indices;
        let signed = if signed == 3 { 0 } else { signed + 1 };
        let timing_indices = [(short + 1) & 3, signed, if signed < 0 { archive } else { signed }];
        let sample_start = || {
            let reciprocal =
                [1.0 / output.extent.width as f32, 1.0 / output.extent.height as f32];
            unsafe {
                image.add((sv_core::sym!("OutputBeginOwnedFrameImageOperand19") + 0x10000)).cast::<[f32; 2]>().write_unaligned(reciprocal);
                tick()
            }
        };
        let started = match adopted {
            Some(early) => adopt_timed_recording(frame, &mut timer.no_pair, early, sample_start)?,
            None => begin_timed_recording(&mut frame.commands, &mut timer.no_pair, epoch, sample_start)?,
        };
        let Some((record, frame_start)) = started
        else {
            log_begin_decline(epoch, frame.trace_post_handoff_frame(epoch), None, "recording bank still pending");
            return Ok(false);
        };
        frame.reset_frame_state(output_slot, scissor, timing_indices);
        frame.frame_capture = capture_output.and_then(|primary| RendererOutput::begin_frame_capture(primary, epoch));
        let key = record.key();
        let frame_image = image as usize;
        let (tls, guest_ctx) = unsafe { crate::startup_reader_chokes::startup_reader_deferred::guest_thread_context(frame_image) };
        frame.deferred_identity = Some((frame_image, crate::startup_reader_chokes::startup_reader_deferred::FrameIdentity::new(frame_image, tls, guest_ctx, key)));
        if frame.trace_post_handoff_frame(key.epoch()) || trace_renderer_frame(key.epoch()) {
            eprintln!(
                "SkylineVice began Vulkan frame on {:?}, timing owner {:#x}: epoch {}, recording bank {}, generation {}, command {:?}, output slot {}/{}, timing indices {:?}, first tick {:?}, pending scissor {:?}",
                frame.owner, frame.timing_owner, key.epoch(), key.slot(), key.generation(),
                record.command_buffer(), frame.output_slot, frame.output_count, frame.timing_indices,
                frame_start, frame.pending_scissor
            );
        }
        if let Some(frame) = initial {
            context.first_frame = Some(frame);
        }
        Ok(true)
    })?;
    if began {
        // r306: native targets created without initial data since the last frame begin get their
        // first-use clear now, on the frame's primary recording before any rendering scope is
        // begun (the title records nothing until this returns), after the CPU-lock upload flush
        // above (an uploaded image is tracked and its entry dropped untouched).
        let mut report = None;
        crate::startup_reader_chokes::with_recording(image as usize, &mut |rec| {
            report = Some(crate::startup_reader_chokes::drain_pending_first_init(rec)?);
            Ok(())
        })
        .context("pending native target first initialisation at frame begin")?;
        if let Some(report) = report.filter(|r| !r.initialised.is_empty() && trace_renderer_frame(epoch)) {
            eprintln!(
                "SkylineVice frame {epoch} began with {} native target first-init clears ({} dropped, {} refused)",
                report.initialised.len(), report.dropped.len(), report.failed.len()
            );
        }
        // r436: the per-frame native admission marker of the frame begun here. The initial
        // startup frame (`regular` false) carries none (owners keep the title word check).
        if regular {
            crate::startup_frame_admission::began(admitted);
        }
    }
    Ok(began)
}


mod scheduler;

/// # Safety
/// The byte-verified shims call this from the staged outer frame, before the
/// stock scheduler branch and again immediately before its second helper.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_validate_frame_scheduler(
    image: *const u8,
    clock_helper: bool,
) -> bool {
    effect_bridge("frame scheduler", || {
        let byte = |rva| unsafe { image.add(rva).read() };
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        WORKER_CONTEXT.with_borrow(|context| {
            let frame = context.first_frame.as_ref().context("missing live frame recording")?;
            let record = frame.commands.active().context("frame recording was closed")?;
            ensure!(
                context.binding.is_some_and(|(key, _)| key == frame.owner)
                    && qword(sv_core::sym!("WorkerContextCompleteRegularTransientHandoffImageOperand1") + 0x10000) == frame.timing_owner.get()
                    && word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000) == record.key().epoch(),
                "scheduler owner or epoch changed"
            );
            // r125: scheduler state below is stock CPU state: described once, never refused.
            let observe = |what: &'static str, value: u64| {
                sv_core::startup_guard_log::observe_once("frame scheduler state", value ^ (what.len() as u64) << 56, || {
                    format!("{what} ({value:#x}); the stock scheduler runs it")
                });
            };
            if !clock_helper {
                let (weak, marker) = (qword(sv_core::sym!("ThirdFinishWeakCell") + 0x10000), word(sv_core::sym!("RetailFrameProgressMarkerMagic") + 0x10000));
                if weak != 0 || marker == 0x29a5_ee15 {
                    observe("frame marker or weak callback enabled", weak as u64 ^ u64::from(marker));
                }
                // With no transition request the status bit is a stock CPU
                // publication at 0318CA8F. Even when set, D712 only mutates
                // transition state for request 4 and always rejoins CA9D.
                let pair = sv_core::sym!("WitnessR25WitnessGenG178") + 0x10000 + 0x10 * (record.key().epoch() as usize & 1);
                let pending = word(sv_core::sym!("RetailFrameSchedulerTransitionPending") + 0x10000);
                if pending != 0 || qword(pair) != 0 || qword(pair + 8) != 0 {
                    observe("scheduler transition or epoch resource pending", u64::from(pending));
                }
                return Ok(());
            }

            if byte(sv_core::sym!("RetailFrameSchedulerEnableByte") + 0x10000) != 1 {
                return Ok(());
            }
            let scheduler_state = unsafe { scheduler::read_mode(image) };
            let cleanup = qword(sv_core::sym!("RetailFrameSchedulerCleanupRoot") + 0x10000);
            if byte(sv_core::sym!("RetailFrameSchedulerOwnerOnceByte") + 0x10000) == 0
                || word(sv_core::sym!("RetailFrameSchedulerPendingRecordCount") + 0x10000) != 0
            {
                observe("enabled scheduler state outside the mapped shape", u64::from(word(sv_core::sym!("RetailFrameSchedulerPendingRecordCount") + 0x10000)));
            }
            // r78: [cleanup+0x5C] bit 0 is "HAL initialised" (base InitHAL 02F38221).
            // Its arm 0524F80F (queue drains, BeginFrame on both HALs, movie
            // captures) runs stock once the live objects are the mapped classes.
            if cleanup != 0 && unsafe { (cleanup as *const u8).add(0x5c).cast::<u32>().read_unaligned() } & 1 != 0 {
                crate::startup_sf_hal_init::begin_frame_admission(image as usize)?;
            }
            // Preflight without consuming the request. The dispatch detour
            // checks the actual byte selected after the stock exchange again.
            unsafe { scheduler::validate_mode(image, scheduler_state, false) }?;
            let source_cell = sv_core::sym!("RetailSchedulerSourceRowIndexCell") + 0x10000;
            if qword(sv_core::sym!("RetailFrameSchedulerClockSourceIndexPointer") + 0x10000) != image.wrapping_add(source_cell) as usize
                || word(sv_core::sym!("RetailSchedulerStockTscCalibration") + 0x10000) & 0x7fff_ffff == 0
            {
                observe("scheduler clock identity or calibration outside the mapped shape", 1);
            }
            let source = word(source_cell) as usize;
            let destination = word(sv_core::sym!("RetailSchedulerDestinationClockRow") + 0x10000) as usize;
            // Our own table reads stay in bounds; an out-of-range row is only described.
            let row = |index| sv_core::sym!("RetailSchedulerClockRowTable") + 0x10000 + 0x58 * index;
            if source >= 5 || destination >= 5 {
                observe("scheduler timing row index outside the table", (source as u64) << 8 | destination as u64);
            } else if word(row(source) + 0x18) != 0 || word(row(destination) + 0x18) != 0 {
                observe("scheduler timing row follow-up requested", (source as u64) << 8 | destination as u64);
            }
            if trace_renderer_frame(record.key().epoch()) {
                eprintln!("SkylineVice enabled stock scheduler timing: source row {source}, destination row {destination}");
            }
            Ok(())
        })
    })
}

/// # Safety
/// The bridge supplies the current worker's verified TLS region and the
/// pinned title image. The CPU tables remain owned by the title.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_publish_frame_constants(
    image: *mut u8,
    tls: *const u8,
) -> bool {
    effect_bridge("frame constants", || {
        let qword = |rva| unsafe { image.add(rva).cast::<u64>().read_unaligned() };
        ensure!(
            [sv_core::sym!("ThirdFinishWeakCell") + 0x10000, sv_core::sym!("RetailPostCameraFirstWeakCell") + 0x10000, sv_core::sym!("RetailPostCameraSecondWeakCell") + 0x10000, sv_core::sym!("RetailFrameConstantsWeakCell") + 0x10000]
                .into_iter().all(|rva| qword(rva) == 0),
            "unported frame binding callback is enabled"
        );
        ensure!(
            unsafe {
                tls.sub(0x144).read() == 0 && tls.sub(0x3f8).read() == 0
                    && tls.sub(0x28).cast::<u64>().read_unaligned() == 0
                    && tls.sub(0x3f0).cast::<u64>().read_unaligned() == 0
            },
            "unported frame context or binding index"
        );

        with_effect_owner(|archive, owner| {
            let effects = archive.composition.effects.as_ref().context("missing frame semantic registry")?;
            let tail = archive.composition.default_tail.as_ref().context("missing early im publication")?;
            ensure!(tail.early_im_published && effects.renderer == owner, "frame semantic owner changed");
            let early = tail.prepared.early_im.semantics;
            let root_semantic = early[1].context("missing first rotating root semantic")?;
            ensure!(effects.semantics.lookup(0, 0x6e87_25e4) == Some(root_semantic),
                "first rotating root semantic changed");
            let rows = [
                (
                    0,
                    early[3],
                    sv_core::sym!("RetailFrameBitZeroConstantSource") + 0x10000,
                    0x80,
                ),
                (
                    1,
                    early[4],
                    sv_core::sym!("RetailFrameCameraBasisConstants") + 0x10000,
                    0x44,
                ),
                (
                    2,
                    early[5],
                    sv_core::sym!("RetailFrameCameraProjectionConstants") + 0x10000,
                    0x154,
                ),
                (
                    8,
                    effects.semantics.lookup(0, 0x8e78_e380),
                    sv_core::sym!("RetailFramePostSemanticConstants") + 0x10000,
                    0x0c,
                ),
                (
                    11,
                    early[6],
                    sv_core::sym!("RetailCameraProjectionParameterRows") + 0x10000,
                    0x120,
                ),
                (
                    12,
                    effects.semantics.lookup(0, 0x6f5b_f8ab),
                    sv_core::sym!("RetailFrameLateSemanticConstantSource") + 0x10000,
                    0x44,
                ),
                (
                    3,
                    early[2],
                    sv_core::sym!("RetailFrameEarlySemanticConstants") + 0x10000,
                    0x7fc,
                ),
            ];
            ensure!([0, 1, 2, 4, 6].into_iter().all(|index| rows[index].1.is_some()),
                "missing required frame constant semantic");
            ensure!(rows[3].1.is_none() && rows[5].1.is_none(), "unported late frame semantic");

            WORKER_CONTEXT.with_borrow_mut(|context| {
                let frame = context.first_frame.as_mut().context("missing live frame recording")?;
                ensure!(
                    frame.owner == owner && frame.commands.active().is_some() && frame.constants.is_none(),
                    "frame constant publication is outside initial recording"
                );
                let mut constants = StartupFrameConstants {
                    dirty_lanes: 1 << 40,
                    bindings: Vec::new(),
                    regular_context: None,
                };
                constants.bindings.try_reserve_exact(rows.len())?;
                let masks = unsafe { image.add((sv_core::sym!("OutputSkylinevicePublishFrameConstantsImageOperand21") + 0x10000)).cast::<u32>() };
                // In the nonalternate path the thirteen stock phase bits are
                // applied to every CPU row before selecting index zero.
                for index in 0..15 {
                    let mask = unsafe { masks.add(index) };
                    unsafe { mask.write(mask.read() | 0x1fff) };
                }
                for (bit, semantic, start, size) in rows {
                    if let Some(semantic) = semantic {
                        constants.dirty_lanes |= 1 << (semantic.value() & 3);
                        let source = image.wrapping_add(start) as usize;
                        constants.bindings.push((semantic, source..source + size));
                    }
                    unsafe { masks.write(masks.read() & !(1 << bit)) };
                }
                if frame.commands.active().is_some_and(|active| trace_renderer_frame(active.key().epoch())) {
                    eprintln!(
                        "SkylineVice retained {} pending frame constant ranges with dirty lanes {:#x}; rotating root semantic {:#06x} still requires slot selection and binding (first root byte length {:#x})",
                        constants.bindings.len(), constants.dirty_lanes, root_semantic.value(),
                        PostDefaultRoot::First.layout().byte_len()
                    );
                }
                frame.constants = Some(constants);
                Ok(())
            })
        })
    })
}

/// Selector words read by the stock continuation of the frame-roots bridge.
///
/// `buffer` is the render-thread buffer index `[0E6B6FEC]` (0/1, flipped per
/// frame once the title is double buffered). The replaced window
/// 0318D557..0318D661 never reads it; the stock tail selects its own record
/// at 0318D66B..0318D680 (`0C376C20 + 0x20 + index * 0x1F48`) and the
/// per-buffer qword `[0C376C20 + 0x3EB0 + index * 8]` at 0318D812, so both
/// buffers run stock. The first nonzero index is only logged. The request
/// selector feeds `1 - selector` at 0318D8AF and stays limited to 0/1.
fn frame_root_selectors(buffer: u32, request: u32) -> Result<()> {
    if buffer != 0 {
        sv_core::startup_guard_log::observe_once("frame roots render buffer index", u64::from(buffer), || {
            format!("render-thread buffer index [0E6B6FEC] = {buffer:#x}; the stock tail at 0318D66B selects record 0C376C20+0x20+{buffer:#x}*0x1F48")
        });
    }
    ensure!(
        request <= 1,
        "unported frame copy selector: request selector [0BF02F8C] = {request:#x} (render buffer index [0E6B6FEC] = {buffer:#x})"
    );
    Ok(())
}

/// # Safety
/// The byte-verified continuation supplies the title image and the live
/// startup worker TLS, after the inline constant publication.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_bind_startup_frame_roots(
    image: *mut u8,
    tls: *const u8,
) -> bool {
    effect_bridge("frame rotating roots", || {
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        ensure!(
            [sv_core::sym!("ArenaAttachGlobal934") + 0x10000, sv_core::sym!("ThirdFinishWeakCell") + 0x10000, sv_core::sym!("RetailPostCameraFirstWeakCell") + 0x10000, sv_core::sym!("RetailPostCameraSecondWeakCell") + 0x10000]
                .into_iter().all(|rva| qword(rva) == 0),
            "unported frame root callback"
        );
        frame_root_selectors(
            word(sv_core::sym!("RetailRenderThreadBufferIndex") + 0x10000),
            word(sv_core::sym!("QrResourcesRequestSelectorRva") + 0x10000),
        )?;
        let direct_cell = sv_core::sym!("Row180PostDepthMode7FrameGlobal46") + 0x10000;
        let scheduler_cell = sv_core::sym!("g_retailApplicationSecondaryRootSerial") + 0x10000;
        let indirect = unsafe { tls.sub(0xf0).read() } & 6 != 0;
        let serial_cell = if indirect {
            let selected = qword(sv_core::sym!("g_retailApplicationRootSerialPointer") + 0x10000);
            [direct_cell, scheduler_cell].into_iter()
                .find(|&cell| image.wrapping_add(cell).addr() == selected)
                .with_context(|| format!("unverified indirect frame root serial {selected:#x}"))?
        } else {
            direct_cell
        };
        let serial = word(serial_cell);
        with_effect_owner(|archive, owner| {
            let effects = archive.composition.effects.as_ref().context("missing frame semantic registry")?;
            ensure!(effects.renderer == owner, "frame semantic owner changed");
            ensure!(effects.semantics.lookup(3, 0xa6d7_79f9).is_none(),
                "unported late class-3 frame binding");
            let specifications = [
                (PostDefaultRoot::First, 0x6e87_25e4),
                (PostDefaultRoot::Third, 0x9280_a9bf),
                (PostDefaultRoot::Second, 0x291c_28ec),
            ];
            let resolve = |(root, hash)| -> Result<_> {
                let semantic = effects.semantics.lookup(0, hash).context("missing rotating root semantic")?;
                Ok((root, semantic))
            };
            let [first, third, second] = specifications.map(resolve);
            let semantics = [first?, third?, second?];
            // 01209740 selects views, not payload. Readiness is checked only
            // if an exact lowered shader consumes a selected root.
            ensure!(semantics.iter().all(|(_, id)| id.value() & 3 == 0)
                && semantics[0].1 != semantics[1].1 && semantics[0].1 != semantics[2].1
                && semantics[1].1 != semantics[2].1, "invalid rotating root semantic slots");
            WORKER_CONTEXT.with_borrow_mut(|context| {
                let frame = context.first_frame.as_mut().context("missing live frame recording")?;
                let constants = frame.constants.as_mut().context("missing frame constants")?;
                let mask = unsafe { image.add((sv_core::sym!("OutputSkylinevicePublishFrameConstantsImageOperand21") + 0x10000)).cast::<u32>() };
                const ROOT_PHASES: u32 = (1 << 4) | (1 << 9) | (1 << 10);
                let selected = unsafe { mask.read() };
                ensure!(
                    frame.owner == owner && frame.commands.active().is_some() && frame.roots.is_none()
                        && selected & ROOT_PHASES == ROOT_PHASES,
                    "frame rotating root publication is outside initial dirty state"
                );
                let generation = frame.commands.active().context("missing root recording")?.key();
                for (_, semantic) in semantics {
                    constants.dirty_lanes |= 1 << (semantic.value() & 3);
                }
                // Bit 5 remains a genuine mounted miss. Consume the selected
                // phases after publication, not after a GPU read or host upload.
                let owner = unsafe { PostDefaultRoots::select(image.addr(), serial_cell, serial) };
                frame.roots = Some(StartupFrameRoots { owner, semantics, generation });
                if trace_renderer_frame(generation.epoch()) {
                    eprintln!(
                        "SkylineVice selected frame roots at serial {serial}, lane {} (indirect {indirect}): {semantics:?}",
                        serial & 1
                    );
                }
                unsafe { mask.write(selected & !(ROOT_PHASES | (1 << 5))) };
                Ok(())
            })
        })
    })
}

/// # Safety
/// Called at the verified regular pass transition after stock admission.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_set_regular_frame_mode(
    image: *const u8,
    legacy_context: usize,
    mode: u32,
) -> bool {
    effect_bridge("regular frame pass mode", || {
        // r436: per-frame native marker (regular admitted, or the non-admitted alternate
        // output 05308CE4 K0 cut); the title word is still required for an admitted frame.
        ensure!(legacy_context == 0 && mode == 0xbb && unsafe { crate::startup_frame_admission::output_frame_admitted(image) },
            "unexpected regular pass mode or context");
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context.binding.context("missing regular frame owner")?;
            let frame = context.first_frame.as_mut().context("missing regular frame")?;
            let recording = frame.commands.active().context("missing regular recording")?;
            ensure!(frame.owner == owner
                && frame.next_frame_cursor() == Some((recording.key().epoch(), frame.output_slot))
                && frame.mode.is_none() && frame.primary.is_none() && frame.roots.is_some()
                && frame.constants.is_some(),
                "regular mode transition has unaccounted recording work");
            frame.mode = Some(mode);
            Ok(())
        })
    })
}

/// # Safety
/// The byte-checked ordinary callback supplies its original color/depth
/// selection and image after both stock owner stamp updates.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_record_regular_attachments(
    image: *const u8,
    color: usize,
    depth: usize,
) -> bool {
    effect_bridge("regular attachment recording", || {
        // Stock 0113CCD4 clears slot 0 with the constant tuple at 09D11930 ((0,0,0,1)).
        let clear = unsafe { image.add((sv_core::sym!("OutputSkylineviceRecordRegularAttachmentsImageOperand23") + 0x10000)).cast::<[f32; 4]>().read_unaligned() };
        unsafe { record_regular_attachments_with_clear(image, color, depth, clear) }
    })
}

/// Shared owner of the selected-target bind + clear of both output callbacks: the regular
/// tail cut 0113CB41 (clear tuple 09D11930) and the alternate-output K2 cut 05308F72 (clear
/// `unpack_rgba8([AFAD5D8]) / 255`, stock 0530901F..0530908D). r436: the clear value is the
/// caller's title value (any finite RGBA), no longer required to be (0,0,0,1).
///
/// # Safety
/// `image` is the mapped title; called on the frame owner thread between begin and finish.
pub(crate) unsafe fn record_regular_attachments_with_clear(
    image: *const u8,
    color: usize,
    depth: usize,
    clear: [f32; 4],
) -> Result<()> {
    {
        ensure!(clear.iter().all(|value| value.is_finite()), "non-finite output clear {clear:?}");
        let byte = |rva| unsafe { image.add(rva).read() };
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        // r33-z1: after row 252 (`08530BEA`, mode 1) or after the handoff drain released the
        // temporary owners, the tail selects no color of its own and the fallback
        // `064AA3C0(0)` (native: `skylinevice_regular_primary_color_token`) returns the primary.
        if color == startup_arena_regular_composition::regular_primary_token() {
            return unsafe { record_primary_regular_attachments(image, color, depth, clear) };
        }
        // r40-g3: in transient mode 1 (secondary arm off) stock 0113CAE9..CAFF selects
        // `rbx = [0BF1A5C0]`, and `[0BF1A5C0]` is NOT null: 04238D43 compares `[E7BBAAC]` with the
        // `[BF1A5B8]` flag stored as 1 at 04238D3D, and 04238DFD (scene attachment 7, format 0x1C,
        // usage 0x28) creates and publishes it. The handoff factories (05317B86/05317ECE) are skipped
        // in mode 1, so this published scene color plays the role the handoff color has in mode 0.
        let mode = byte(sv_core::sym!("RetailTransientRendererMode") + 0x10000);
        let scene_color = if mode == 1 { Some(mode1_scene_color_target(image, color)?) } else { None };
        ensure!(
            mode == 0 || scene_color.is_some(),
            "regular attachments in transient mode {mode} selected an unsupported color: selected color \
             {color:#x}, depth {depth:#x}, BF1A5B8={:#x}, BF1A5C0={:#x}, BF1A5C8={:#x}, BF1A428={:#x}, E7BBBB4={:#x}",
            byte(sv_core::sym!("ArenaAttachGlobal1232") + 0x10000),
            qword(sv_core::sym!("OutputMode1SceneColorTargetImageOperand24") + 0x10000),
            qword(sv_core::sym!("g_retailSceneOptionalDisplayDepth") + 0x10000),
            qword(sv_core::sym!("TemporalReconstructionInputReference08") + 0x10000),
            byte(sv_core::sym!("RendererHdrOutputEnable") + 0x10000)
        );
        ensure!(unsafe { crate::startup_frame_admission::output_frame_admitted(image) }
            && byte(sv_core::sym!("ArenaAttachGlobal1232") + 0x10000) == 1
            && byte(sv_core::sym!("RendererHdrOutputEnable") + 0x10000) == 0
            && byte(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000) == 0
            && mode <= 1
            && qword(sv_core::sym!("WitnessR36C2WitnessG55") + 0x10000) == 0
            && qword(sv_core::sym!("ThirdFinishWeakCell") + 0x10000) == 0,
            "regular attachments are outside the ordinary output arm");
        let (color_target, depth_target) = match scene_color {
            Some(color_target) => {
                // Mode 1: the depth is the stock scene depth selection (0113CA7F..CAAF).
                let expected = unsafe { regular_tail_stock_depth(image) }?;
                ensure!(depth == expected,
                    "mode-1 regular tail depth {depth:#x} differs from the stock selection {expected:#x}");
                let depth_target = regular_tail_depth_owner(depth)?
                    .context("mode-1 regular tail selected no depth")?;
                (color_target, depth_target)
            }
            None => {
                let targets = REGULAR_TARGETS.lock().ok().context("regular attachment lock poisoned")?;
                (targets[0].as_ref().context("missing regular color")?.clone(),
                 targets[1].as_ref().context("missing regular depth")?.clone())
            }
        };
        ensure!(color_target.binding().title == color
            && depth_target.binding().title == depth,
            "stock regular target choice changed");
        // r84 (Option 1): every regular selection must hold stock engine view records
        // (the BeginDisplay default target hands them to 0050E700). Name the producer.
        let producer = |is_color: bool| -> &'static str {
            match (mode, is_color) {
                (0, true) => "regular colour factory 05307B86 (0386A690)",
                (0, false) => "regular depth factory 05307ECE (0386A690)",
                (_, true) => "scene colour [0BF1A5C0] producer 04238DFD (scene attachment 7)",
                (_, false) => if Some(depth) == regular_tail_scene_depth(3) {
                    "scene depth [0BF1A5C8] producer 042384A0 (scene attachment 3)"
                } else {
                    "scene reconstruction depth [0BF1A428] producer 042385FF (CreateColorTargetBacking + BuildDepthTargetView 04238636, scene attachment 5)"
                },
            }
        };
        ensure!(color_target.is_engine_record(),
            "regular selection colour {color:#x} is not an engine view record: producer {}", producer(true));
        ensure!(depth_target.is_engine_record(),
            "regular selection depth {depth:#x} is not an engine view record: producer {}", producer(false));
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context.binding.context("missing regular callback renderer")?;
            let facts = context.app_output.context("missing committed regular output")?;
            let output = context.primary_output.as_ref().context("missing Vulkan output owner")?;
            let frame = context.first_frame.as_mut().context("missing regular recording")?;
            let recording = frame.commands.active().context("regular recording is inactive")?;
            ensure!(frame.owner == owner
                && frame.next_frame_cursor() == Some((recording.key().epoch(), frame.output_slot))
                && word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000) == recording.key().epoch()
                && word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000) == frame.output_slot
                && frame.mode == Some(0xbb) && frame.primary.is_none() && frame.regular_pass.is_none(),
                "regular attachments do not match the admitted title frame");
            let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: facts.extent };
            ensure!(color_target.binding().extent == area.extent
                && depth_target.binding().extent == area.extent
                && frame.sample_zero_pixels == 0xf
                && frame.pending_scissor.offset == area.offset
                && frame.pending_scissor.extent.width >= area.extent.width
                && frame.pending_scissor.extent.height >= area.extent.height,
                "regular attachment clear does not cover the committed output");
            let color_previous = color_target.previous_access()?;
            let depth_previous = depth_target.previous_access()?;
            let selected_clear = RegularColorClear {
                area, range: color_target.binding().range, rgba: clear,
                coverage: crate::startup_clear::ClearCoverage::FullPixelsAndSamples,
            };
            frame.regular_pass = Some({
                let mut renderer = output.lock().ok().context("regular output lock poisoned")?;
                let primary = renderer.acquire_primary(&mut frame.commands, facts.generation, frame.output_slot)?;
                let selection = RegularPassSelection {
                    current_primary: primary.view.as_raw() as usize,
                    selected_color: color, selected_depth: depth,
                    color: Some(SelectedRegularTarget { title_view: color, target: color_target, previous: color_previous }),
                    depth: Some(SelectedRegularTarget { title_view: depth, target: depth_target, previous: depth_previous }),
                    primary_clear: Some(RegularColorClear {
                        range: primary.range, rgba: [0.0; 4], ..selected_clear
                    }),
                    selected_clear: Some(selected_clear),
                    color_mask: 0xff,
                    depth_selectors: [0; 3],
                };
                frame.primary = Some((Arc::clone(output), primary));
                let result = unsafe {
                    renderer.regular_target_view().record_regular_pass(&frame.commands, frame.primary.as_mut().map(|(_, primary)| primary), selection)
                };
                drop(renderer);
                if result.is_err() {
                    frame.abandon_primary();
                }
                result?
            });
            context.slot.set_attachment_extent(owner, Some(Extent::new(area.extent.width, area.extent.height)?), true)?;
            if trace_renderer_frame(recording.key().epoch()) {
                eprintln!("SkylineVice recorded regular primary preclear and independent color/depth selection for {:?}", recording.key());
            }
            Ok(())
        })
    }
}

/// Stock depth choice of the regular tail for the selected-primary arm.
/// Mode 1 (ELF 0x0113CA7F..CAAF / DABD): `[0BF1A428]` (reconstruction depth, scene
/// attachment 5) when the scene dimensions `[0C042D18]`/`[0CD74850]` equal the frame's
/// `[0D6FABB0]`/`[0D6FABB4]`, `[0BF1A638]==0` and `[0E7BBAAC]==0`; otherwise
/// `[0BF1A5C8]` (scene attachment 3, producer 042384A0). Mode 0 (0113D3CB..D407):
/// the temporary depth owner `[[0AFAEE10]+8]`, read only while `[0AFAEDF0]==4` and the
/// owner cell is live (the handoff drain at 0113D58D zeroes it), else none.
unsafe fn regular_tail_stock_depth(image: *const u8) -> Result<usize> {
    let byte = |rva| unsafe { image.add(rva).read() };
    let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
    let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
    Ok(match byte(sv_core::sym!("RetailTransientRendererMode") + 0x10000) {
        1 => {
            let same = word(sv_core::sym!("RetailRegularTailFirstDepthExtent") + 0x10000) == word(sv_core::sym!("TransientTransitionSkylinevicePublishSceneTransientHalfPairImageOperand1") + 0x10000) && word(sv_core::sym!("RetailRegularTailSecondDepthExtent") + 0x10000) == word(sv_core::sym!("RetailRegularTailExpectedSecondDepthExtent") + 0x10000);
            if same && word(sv_core::sym!("RetailRegularTailDepthAliasSelector") + 0x10000) == 0 && byte(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000) == 0 {
                qword(sv_core::sym!("TemporalReconstructionInputReference08") + 0x10000)
            } else {
                qword(sv_core::sym!("g_retailSceneOptionalDisplayDepth") + 0x10000)
            }
        }
        0 => {
            let owner = qword(sv_core::sym!("g_retailRegularCallbackDepthOwner") + 0x10000);
            if word(sv_core::sym!("g_retailRegularRendererAdmissionState") + 0x10000) == 4 && owner != 0 { qword(owner + 8) } else { 0 }
        }
        mode => bail!("unknown transient renderer mode {mode}"),
    })
}

/// Mode-1 regular tail color (r40-g3): the published scene color `[0BF1A5C0]` (scene attachment 7,
/// producer 04238DFD, RGBA8 sampled color). Resolved by view identity so a stale or foreign
/// selection refuses with its values.
fn mode1_scene_color_target(image: *const u8, color: usize) -> Result<crate::startup_regular_targets::RegularTarget> {
    let published = unsafe { image.add((sv_core::sym!("OutputMode1SceneColorTargetImageOperand24") + 0x10000)).cast::<usize>().read_unaligned() };
    ensure!(color != 0 && color == published,
        "mode-1 regular tail color {color:#x} is not the published scene color BF1A5C0 ({published:#x})");
    let owners = SCENE_ATTACHMENTS.lock().ok().context("scene attachment lock poisoned")?;
    let owner = owners[7].as_ref()
        .filter(|owner| owner.target.binding().title == color)
        .with_context(|| format!("mode-1 scene color {color:#x} has no native owner (producer 04238DFD, scene attachment 7)"))?;
    ensure!(owner.target.image_usage().contains(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT),
        "mode-1 scene color is not a sampled color attachment");
    Ok(owner.regular_target())
}

/// Title identity of scene attachment `index`, if published.
fn regular_tail_scene_depth(index: usize) -> Option<usize> {
    SCENE_ATTACHMENTS.lock().ok()?.get(index)?.as_ref().map(|owner| owner.target.binding().title)
}

/// Resolve the native owner of a regular-tail depth selection by identity.
fn regular_tail_depth_owner(depth: usize) -> Result<Option<crate::startup_regular_targets::RegularTarget>> {
    if depth == 0 {
        return Ok(None);
    }
    {
        let targets = REGULAR_TARGETS.lock().ok().context("regular attachment lock poisoned")?;
        if let Some(target) = targets[1].as_ref()
            .filter(|target| target.binding().title == depth)
        {
            return Ok(Some(target.clone()));
        }
    }
    let owners = SCENE_ATTACHMENTS.lock().ok().context("scene attachment lock poisoned")?;
    // Index 3 = producer 042384A0 (`[0BF1A5C8]`), 5 = 042385FF (`[0BF1A428]`).
    for index in [3, 5] {
        if let Some(owner) = owners[index].as_ref()
            .filter(|owner| owner.target.binding().title == depth)
        {
            return Ok(Some(owner.regular_target()));
        }
    }
    bail!("regular tail depth {depth:#x} has no native owner")
}

/// Selected-primary arm of the regular tail cut at ELF 0x0113CB41 (r33-z1). Stock
/// CB59 finds the selection equal to the current primary, skips the preliminary
/// primary clear (CB62..CC1F), binds primary plus the selected depth (CC76/CC88)
/// and clears slot 0 with the tuple at 09D11930 (CCD4).
unsafe fn record_primary_regular_attachments(image: *const u8, color: usize, depth: usize, clear: [f32; 4]) -> Result<()> {
    let byte = |rva| unsafe { image.add(rva).read() };
    let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
    let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
    ensure!(unsafe { crate::startup_frame_admission::output_frame_admitted(image) }
        && byte(sv_core::sym!("RendererHdrOutputEnable") + 0x10000) == 0
        && byte(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000) == 0
        && qword(sv_core::sym!("WitnessR36C2WitnessG55") + 0x10000) == 0
        && qword(sv_core::sym!("ThirdFinishWeakCell") + 0x10000) == 0,
        "selected-primary regular attachments are outside the SDR primary arm");
    let expected = unsafe { regular_tail_stock_depth(image) }?;
    ensure!(depth == expected,
        "regular tail depth {depth:#x} differs from the stock selection {expected:#x} (mode {})",
        byte(sv_core::sym!("RetailTransientRendererMode") + 0x10000)
    );
    let depth_target = regular_tail_depth_owner(depth)?;
    WORKER_CONTEXT.with_borrow_mut(|context| {
        let (owner, _) = context.binding.context("missing regular callback renderer")?;
        let facts = context.app_output.context("missing committed regular output")?;
        let output = context.primary_output.as_ref().context("missing Vulkan output owner")?;
        let frame = context.first_frame.as_mut().context("missing regular recording")?;
        let recording = frame.commands.active().context("regular recording is inactive")?;
        ensure!(frame.owner == owner
            && frame.next_frame_cursor() == Some((recording.key().epoch(), frame.output_slot))
            && word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000) == recording.key().epoch()
            && word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000) == frame.output_slot
            && frame.mode == Some(0xbb) && frame.primary.is_none() && frame.regular_pass.is_none(),
            "selected-primary attachments do not match the admitted title frame");
        let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: facts.extent };
        ensure!(depth_target.as_ref().is_none_or(|target| target.binding().extent == area.extent)
            && frame.sample_zero_pixels == 0xf
            && frame.pending_scissor.offset == area.offset
            && frame.pending_scissor.extent.width >= area.extent.width
            && frame.pending_scissor.extent.height >= area.extent.height,
            "selected-primary clear does not cover the committed output");
        let depth_selection = match depth_target {
            Some(target) => {
                let previous = target.previous_access()?;
                Some(SelectedRegularTarget { title_view: depth, target, previous })
            }
            None => None,
        };
        frame.regular_pass = Some({
            let mut renderer = output.lock().ok().context("regular output lock poisoned")?;
            let primary = renderer.acquire_primary(&mut frame.commands, facts.generation, frame.output_slot)?;
            let selection = RegularPassSelection {
                // The primary's title identity is the native token (no E7BBB58 table).
                current_primary: color,
                selected_color: color, selected_depth: depth,
                color: None,
                depth: depth_selection,
                primary_clear: None,
                selected_clear: Some(RegularColorClear {
                    area, range: primary.range, rgba: clear,
                    coverage: crate::startup_clear::ClearCoverage::FullPixelsAndSamples,
                }),
                color_mask: 0xff,
                depth_selectors: [0; 3],
            };
            frame.primary = Some((Arc::clone(output), primary));
            let result = unsafe {
                renderer.regular_target_view().record_regular_pass(&frame.commands, frame.primary.as_mut().map(|(_, primary)| primary), selection)
            };
            drop(renderer);
            if result.is_err() {
                frame.abandon_primary();
            }
            result?
        });
        context.slot.set_attachment_extent(owner, Some(Extent::new(area.extent.width, area.extent.height)?), true)?;
        if trace_renderer_frame(recording.key().epoch()) {
            eprintln!("SkylineVice recorded regular selected-primary clear with depth {depth:#x} (mode {}) for {:?}",
                byte(sv_core::sym!("RetailTransientRendererMode") + 0x10000), recording.key());
        }
        Ok(())
    })
}

/// # Safety
/// The byte-checked ordinary callback supplies the selected native tokens at
/// the engine attachment-save and rebind sites.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_regular_attachment_state(
    image: *const u8,
    color: usize,
    depth: usize,
    phase: u32,
) -> bool {
    effect_bridge("regular attachment state", || {
        ensure!(unsafe { regular_frame_admitted(image) }, "regular callback has no admission");
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context.binding.context("missing regular context")?;
            let viewport = context.slot.cpu_state(owner)?.defaults.viewport;
            let frame = context.first_frame.as_mut().context("missing regular recording")?;
            let pass = frame.regular_pass.as_ref().context("missing regular attachment record")?;
            if phase == 3 {
                // r33-z1: ELF 0x0113D4B7 rebinds no color (r13 zero after the handoff drain) and the
                // stock selected depth after a selected-primary tail.
                ensure!(color == 0, "colorless regular rebind carried a color");
                pass.validate_colorless_rebind(&frame.commands, depth)?;
            } else {
                pass.validate_rebind(&frame.commands, color, depth)?;
            }
            match phase {
                // The native color barrier and attachment lease already
                // account for the ordinary post-clear tracking record.
                0 => ensure!(frame.regular_snapshot.is_none(), "regular clear already tracked"),
                1 => {
                    ensure!(frame.regular_snapshot.is_none(), "regular attachment snapshot already saved");
                    frame.regular_snapshot = Some(viewport);
                }
                2 | 3 => {
                    ensure!(frame.regular_snapshot == Some(viewport),
                        "regular rebind lost its saved attachment viewport");
                    if trace_renderer_frame(pass.frame.epoch()) {
                        eprintln!("SkylineVice rebound regular color and depth {:?} before UI state setup", pass.frame);
                    }
                }
                _ => bail!("unknown regular attachment state phase"),
            }
            Ok(())
        })
    })
}

fn observe_primary_buffer_index(buffer: u32) {
    if buffer != 0 {
        sv_core::startup_guard_log::observe_once("primary prepare render buffer index", u64::from(buffer), || {
            format!("render-thread buffer index [0E6B6FEC] = {buffer:#x}; 06F64C5D..06F64CFC does not address it, stock continues")
        });
    }
}

/// # Safety
/// Called from the pinned worker after the genuine frame helper's AL test.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_prepare_startup_primary(image: *const u8) -> bool {
    effect_bridge("primary prepare", || {
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let byte = |rva| unsafe { image.add(rva).read() };
        // The replaced window 06F64C5D..06F64CFC never reads the render
        // buffer index [0E6B6FEC]; it was only compared with 0 here.
        observe_primary_buffer_index(word(sv_core::sym!("RetailRenderThreadBufferIndex") + 0x10000));
        ensure!(
            unsafe {
                image
                    .add(sv_core::sym!("ThirdFinishWeakCell") + 0x10000)
                    .cast::<usize>()
                    .read_unaligned()
            } == 0
                && byte(sv_core::sym!("StartupAuxiliaryClearSelectionMode") + 0x10000) == 0
                && byte(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000) == 0
                && word(sv_core::sym!("RetailStartupPrimaryPriorOutputAccess") + 0x10000) == 0,
            "unported primary hook, mode or prior output access"
        );
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context.binding.context("missing primary worker")?;
            context.slot.cpu_state(owner)?;
            let facts = context.app_output.context("missing applied app output")?;
            let output = context.primary_output.as_ref().context("missing live SDL output")?;
            let frame = context.first_frame.as_mut().context("missing first frame")?;
            let active = frame.commands.active().context("missing first recording")?;
            ensure!(
                frame.owner == owner && frame.primary.is_none() && frame.roots.is_some()
                    && active.key().epoch() == 0 && frame.output_slot == 0
                    && frame.output_count == facts.title_target_count
                    && [
                        word(
                            sv_core::sym!("OutputSkylineviceAppRatioAxisImageOperand12") + 0x10000
                        ),
                        word(sv_core::sym!("RendererConfiguredOutputHeight") + 0x10000)
                    ] == [facts.extent.width, facts.extent.height]
                    && byte(sv_core::sym!("RendererConfiguredPrimaryColorFormat") + 0x10000)
                        == 0x1c,
                "primary prepare disagrees with the committed first frame"
            );
            let fixed = context.fixed_defaults.as_ref().context("missing clear write masks")?;
            let ordinary = context.clear_recipes.as_ref().context("missing clear recipe")?.ordinary();
            let configurations = context.clear_configurations.as_ref().context("missing clear configurations")?;
            ensure!(
                fixed.color[1].requested == [
                    ChannelWrites::Rgba, ChannelWrites::None, ChannelWrites::None,
                    ChannelWrites::None, ChannelWrites::None, ChannelWrites::None,
                    ChannelWrites::None, ChannelWrites::None,
                ]
                    && configurations.entries.iter().any(|entry| {
                        entry.shader == ordinary && entry.colors == clear_color_slots(facts.format) && entry.depth.is_none()
                            && entry.writes == fixed.color[1]
                    })
                    && frame.sample_zero_pixels == 0xf
                    && frame.pending_scissor.offset == vk::Offset2D::default()
                    && frame.pending_scissor.extent.width >= facts.extent.width
                    && frame.pending_scissor.extent.height >= facts.extent.height,
                "primary component, sample or viewport coverage is incomplete"
            );
            let extent = Extent::new(facts.extent.width, facts.extent.height)?;
            let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: facts.extent };
            let lease = output.lock().ok().context("primary output lock poisoned")?
                .record_primary_clear(&mut frame.commands, facts.generation, frame.output_slot, area)?;
            frame.primary = Some((Arc::clone(output), lease));
            frame.primary_prepare_pending = true;
            context.slot.set_attachment_extent(owner, Some(extent), true)?;
            Ok(())
        })
    })
}

/// # Safety
/// The pinned post-prepare bridge supplies this worker's real guest TLS and
/// the same image that owns the six published CPU camera slots.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_select_post_primary_camera(
    image: *const u8,
    tls: *const u8,
) -> usize {
    let mut selected = 0;
    let result = catch_unwind(AssertUnwindSafe(|| -> Result<()> {
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        ensure!(
            [sv_core::sym!("ArenaAttachGlobal1411") + 0x10000, sv_core::sym!("RetailPostCameraFirstWeakCell") + 0x10000, sv_core::sym!("RetailPostCameraSecondWeakCell") + 0x10000]
                .into_iter().all(|rva| qword(rva) == 0),
            "unported post-prepare camera callback"
        );
        ensure!(unsafe { image.add(sv_core::sym!("StartupCameraSlotsInitialized") + 0x10000).read() } == 1, "camera slots are not ready");
        let old_active = NonZeroUsize::new(unsafe { tls.sub(0x20).cast::<usize>().read_unaligned() });
        let alternate = unsafe { tls.sub(0x3f8).read() };
        let local = unsafe { tls.sub(0x144).read() };
        ensure!(
            old_active.is_none() && alternate == 0 && local == 0,
            "unported post-prepare camera selector"
        );
        WORKER_CONTEXT.with_borrow(|context| {
            let (owner, _) = context.binding.context("missing camera frame owner")?;
            context.slot.cpu_state(owner)?;
            let frame = context.first_frame.as_ref().context("missing live frame")?;
            let (_, primary) = frame.primary.as_ref().context("missing recorded primary")?;
            ensure!(frame.owner == owner && frame.commands.active().is_some(), "post-prepare frame changed");
            let cameras = context.camera_preparation.as_ref().context("missing startup camera owner")?;
            let index = usize::from(local) + usize::from(alternate) + usize::from(old_active.is_some());
            let camera = cameras.prepared.get(index).copied().flatten().context("selected camera unavailable")?;
            ensure!(
                cameras.active == old_active && cameras.constants.is_some()
                    && qword(sv_core::sym!("RendererStartupContextArray") + 0x10000 + index * 8) == camera.get(),
                "selected camera disagrees with title slot"
            );
            eprintln!(
                "SkylineVice selected original post-primary camera slot {index} at {camera:#x}; active frame retains primary {:?}/{:?}, {:?}, {:?}, {:?}, first access {:?}",
                primary.image, primary.view, primary.range, primary.layout, primary.access,
                primary.first_access_stage
            );
            selected = camera.get();
            Ok(())
        })
    }));
    if let Ok(Err(error)) = result {
        eprintln!("SkylineVice post-primary camera refused: {error:#}");
    }
    if selected == 0 {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            if let Some(frame) = context.first_frame.as_mut() {
                frame.abandon_primary();
            }
        });
    }
    selected
}

/// Stock 01959330 camera index: byte tls[-0x3F8] + (active camera published) + byte tls[-0x144].
pub(crate) fn stock_camera_index(sel_3f8: u8, active: usize, sel_144: u8) -> usize {
    usize::from(sel_3f8) + usize::from(active != 0) + usize::from(sel_144)
}

/// 01959330 saves the active camera at temporary activation and passes that
/// pointer back at restore. The alternate output callback can enter on slot 0
/// even though the non-null selector now picks slot 1 for the temporary camera.
/// Return (selected slot, previous slot) without modifying either owner.
fn regular_projection_slots(
    operation: u32,
    camera: NonZeroUsize,
    title_old: Option<NonZeroUsize>,
    active: Option<NonZeroUsize>,
    prepared: &[Option<NonZeroUsize>; 6],
    title_slot: impl Fn(usize) -> usize,
) -> Result<(usize, usize)> {
    let old = title_old.context("regular projection has no prior TLS camera")?;
    ensure!(active == Some(old), "regular projection TLS camera {old:#x} disagrees with active {active:?}");
    let matches = |index: usize, ptr: NonZeroUsize| {
        prepared[index] == Some(ptr) && title_slot(index) == ptr.get()
    };
    let saved_slot = |ptr| {
        (0..prepared.len()).find(|&index| matches(index, ptr))
            .with_context(|| format!("regular projection saved camera {ptr:#x} has no matching prepared title slot"))
    };
    let previous = match operation {
        1 => saved_slot(old)?,
        2 | 3 => {
            ensure!(matches(1, old), "regular projection expected the temporary camera in slot 1, got {old:#x}");
            1
        }
        _ => anyhow::bail!("unexpected regular projection operation {operation}"),
    };
    let selected = if operation == 3 { saved_slot(camera)? } else { 1 };
    Ok((selected, previous))
}

/// # Safety
/// The byte-guarded worker call passes the same original camera selected from
/// the title slot table and the pinned TLS region of the current thread.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_activate_post_primary_camera(
    image: *const u8,
    tls: *mut u8,
    original_camera: *mut u8,
    mode: u32,
    operation: u32,
) -> usize {
    let previous = effect_bridge_result("post-primary camera activation", || {
        let (step, index, prior_index, prior_step) = match operation {
            0 => (CameraStep::First, 0, None, None),
            1 => (CameraStep::Temporary, 1, Some(0), Some(CameraStep::First)),
            2 => (CameraStep::Refreshed, 1, Some(1), Some(CameraStep::Temporary)),
            3 => (CameraStep::Restored, 0, Some(1), Some(CameraStep::Refreshed)),
            _ => anyhow::bail!("unknown camera operation"),
        };
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        // No native composite consumes camera bindings this frame: each
        // operation does what the retargeted stock instruction did.
        // The native-primary arm serves the regular UI route (its camera bindings feed the
        // native composite). A world frame (job 62 begin, U2) also holds a primary lease but
        // no native consumer of these camera bindings: it takes the stock-equivalent arm.
        let has_primary = WORKER_CONTEXT.with_borrow(|context| {
            context
                .first_frame
                .as_ref()
                .is_some_and(|frame| frame.primary.is_some() && frame.world_frame.is_none())
        });
        if !has_primary {
            let activate = unsafe {
                std::mem::transmute::<*const u8, unsafe extern "sysv64" fn(*mut u8, u32) -> usize>(
                    image.add(sv_core::sym!("ActivateCameraForRendererWorker") + 0x10000),
                )
            };
            let result = match operation {
                1 => {
                    let (sel_3f8, active, sel_144) = unsafe {
                        (
                            tls.sub(0x3f8).read(),
                            tls.sub(0x20).cast::<usize>().read_unaligned(),
                            tls.sub(0x144).read(),
                        )
                    };
                    let index = stock_camera_index(sel_3f8, active, sel_144);
                    let camera =
                        qword(sv_core::sym!("RendererStartupContextArray") + 0x10000 + index * 8);
                    sv_core::startup_guard_log::observe_once(
                        "camera activation without native primary",
                        index as u64,
                        || format!("index {index}, camera {camera:#x}, previous {active:#x}"),
                    );
                    unsafe { activate(camera as *mut u8, 1) }
                }
                0 | 3 => {
                    let result = unsafe { activate(original_camera, mode) };
                    sv_core::startup_guard_log::observe_once(
                        "camera op without native primary",
                        u64::from(operation),
                        || format!("op {operation}, camera {:#x}, result {result:#x}", original_camera.addr()),
                    );
                    result
                }
                _ => {
                    let update = unsafe {
                        std::mem::transmute::<*const u8, unsafe extern "sysv64" fn(*mut u8)>(
                            image.add(sv_core::sym!("UpdateRendererForActiveCamera") + 0x10000),
                        )
                    };
                    unsafe { update(original_camera) };
                    sv_core::startup_guard_log::observe_once(
                        "camera op without native primary",
                        u64::from(operation),
                        || format!("op {operation}, camera {:#x}, result 0", original_camera.addr()),
                    );
                    0
                }
            };
            return Ok(result);
        }
        let camera_callback =
            qword(sv_core::sym!("RetailCameraProjectionCallbackPublication") + 0x10000);
        ensure!(
            (mode == 1 || step == CameraStep::Refreshed)
                && unsafe {
                    image
                        .add(sv_core::sym!("StartupCameraSlotsInitialized") + 0x10000)
                        .read()
                } == 1
                && qword(sv_core::sym!("ArenaAttachGlobal1411") + 0x10000) == 0
                && (camera_callback == 0
                    || camera_callback
                        == image
                            .wrapping_add(
                                sv_core::sym!("RetailFullReadyCameraProjectionCallback") + 0x10000
                            )
                            .addr())
                && unsafe {
                    image
                        .add(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000)
                        .read()
                } == 0,
            "unported camera activation mode or published callback"
        );
        ensure!(
            unsafe {
                tls.sub(0x28).cast::<usize>().read_unaligned() == 0
                    && tls.sub(0x144).read() == 0
                    && tls.sub(0x3f8).read() == 0
            },
            "camera activation is outside the initial context or selector state"
        );
        let original_camera = if step == CameraStep::Temporary {
            ensure!(original_camera.is_null(), "unexpected temporary camera argument");
            // Both selector bytes were checked above. A published active
            // camera contributes the remaining +1 in the stock selector.
            ensure!(unsafe { tls.sub(0x20).cast::<usize>().read_unaligned() } != 0,
                "temporary selection requires a published active camera");
            qword(sv_core::sym!("StartupCameraSlot1") + 0x10000) as *mut u8
        } else {
            original_camera
        };
        let camera = NonZeroUsize::new(original_camera.addr()).context("no selected title camera")?;
        with_effect_owner(|archive, owner| {
            let effects = archive.composition.effects.as_ref().context("missing camera semantic registry")?;
            let auxiliary = archive.composition.auxiliary.as_ref().context("missing camera semantic publication")?;
            let semantics = [
                effects.semantics.lookup(0, 0x1d97_0b17).context("missing camera transforms semantic")?,
                effects.semantics.lookup(3, 0x0748_7391).context("missing camera projection semantic")?,
                effects.semantics.lookup(3, 0x0afc_9dfb).context("missing default camera semantic")?,
            ];
            ensure!(
                effects.renderer == owner &&
                    semantics == [auxiliary.semantics[0], auxiliary.semantics[1], auxiliary.semantics[3]],
                "camera semantic publication changed"
            );
            WORKER_CONTEXT.with_borrow_mut(|context| {
                let frame = context.first_frame.as_mut().context("missing active camera frame")?;
                let active = frame.commands.active().context("missing recording for camera")?;
                let (_, primary) = frame.primary.as_ref().context("missing recorded primary")?;
                let cameras = context.camera_preparation.as_mut().context("missing camera owner")?;
                let regular = active.key().epoch() != 0;
                ensure!(regular || camera_callback == 0, "startup camera callback is already active");
                let title_old = NonZeroUsize::new(unsafe { tls.sub(0x20).cast::<usize>().read_unaligned() });
                let title_slot = |index: usize| qword(sv_core::sym!("RendererStartupContextArray") + 0x10000 + index * 8);
                let (index, prior_index, prior_step) = if regular {
                    ensure!(frame.mode == Some(0xbb) && operation != 0,
                        "regular camera update is outside the finish prefix");
                    let (selected, previous) = regular_projection_slots(
                        operation, camera, title_old, cameras.active, &cameras.prepared, title_slot,
                    )?;
                    (selected, Some(previous), if operation == 1 { Some(CameraStep::Restored) } else { prior_step })
                } else {
                    (index, prior_index, prior_step)
                };
                let expected_old = prior_index.and_then(|i| cameras.prepared[i]);
                let slot = title_slot(index);
                let checks = [
                    frame.owner == owner,
                    frame.camera.as_ref().map(|camera| camera.step) == prior_step,
                    regular || frame.worker_defaults.is_some() == prior_step.is_some(),
                    title_old == expected_old,
                    cameras.active == expected_old,
                    cameras.prepared[index] == Some(camera),
                    slot == camera.get(),
                ];
                ensure!(
                    checks.iter().all(|&ok| ok),
                    "camera activation disagrees with title slot or frame sequence: \
                     checks [owner, step, defaults, title_old, active, prepared, slot] = {checks:?}; \
                     index {index}, regular {regular}, camera {camera:#x}, title_old {title_old:?}, \
                     expected_old {expected_old:?}, slot {slot:#x}"
                );
                let default = cameras.constants.as_ref().context("missing native camera range")?;
                let word = |offset| unsafe { original_camera.add(offset).cast::<u32>().read_unaligned() };
                let axis = unsafe { original_camera.add(0x6cc).read() };
                ensure!(
                    unsafe { original_camera.add(0x716).read() } == 1,
                    "camera projection mode requires the alternate producer"
                );
                let bind_mask = word(0x6c4) != 0 || word(0x6c0) != word(0x6c8);
                ensure!(word(0x6c8) == 0 && (bind_mask || prior_step.is_some()),
                    "camera constants require a different mask or prior binding");
                let viewport = cameras.viewport;
                let expected_viewport = [
                    viewport.origin[0], viewport.origin[1], viewport.extent[0], viewport.extent[1],
                    viewport.depth_range[0], viewport.depth_range[1],
                ].map(f32::to_bits);
                ensure!(
                    unsafe { original_camera.add(0x718).cast::<[u32; 6]>().read_unaligned() }
                        == expected_viewport,
                    "camera viewport differs from the title camera configuration"
                );
                let camera_input = unsafe { original_camera.add(0x240).cast::<[u8; 0x1d0]>().read_unaligned() };
                let mut bindings = StartupCameraBindings::new(step, &camera_input, semantics, default.handle());
                if let Some(old) = &frame.camera {
                    // Camera data used by the recorded regular compositor
                    // was copied into its own binding before this update.
                    let (old_id, old_buffer) = old.default;
                    let (new_id, new_buffer) = bindings.default;
                    ensure!(
                        old_id == new_id
                            && old_buffer.buffer == new_buffer.buffer
                            && old_buffer.offset == new_buffer.offset
                            && old_buffer.range == new_buffer.range,
                        "camera default backing changed"
                    );
                    bindings.dirty_lanes = old.dirty_lanes
                        | (u64::from(old.transforms != bindings.transforms) << (semantics[0].value() & 3))
                        | (u64::from(old.projection != bindings.projection) << (12 + (semantics[1].value() & 3)));
                }
                let previous = title_old.map_or(0, NonZeroUsize::get);
                let activate_stock = camera_callback != 0 && step != CameraStep::Refreshed;
                if activate_stock {
                    use startup_regular_camera::{NATIVE_PARAMETER_DIRTY, RegularProjectionActivation};
                    let activation = unsafe { RegularProjectionActivation::prepare(image, tls) }?
                        .context("camera callback disappeared before activation")?;
                    let activate = unsafe {
                        std::mem::transmute::<*const u8, unsafe extern "sysv64" fn(*mut u8, u32) -> usize>(
                            image.add((sv_core::sym!("ActivateCameraForRendererWorker") + 0x10000))
                        )
                    };
                    let original_previous = unsafe { activate(original_camera, mode) };
                    ensure!(
                        original_previous == previous
                            && unsafe {
                                tls.sub(0x20).cast::<usize>().read_unaligned() == camera.get()
                                    && tls.sub(0xa40).read() == axis
                            },
                        "stock camera activation selected a different owner or axis"
                    );
                    bindings.regular_projection = Some(unsafe { activation.capture(image, tls) }?);
                    bindings.dirty_lanes |= NATIVE_PARAMETER_DIRTY;
                    cameras.active = Some(camera);
                } else if step != CameraStep::Refreshed {
                    unsafe {
                        tls.sub(0x20).cast::<usize>().write_unaligned(camera.get());
                        tls.sub(0xa40).write(axis);
                    }
                    cameras.active = Some(camera);
                } else if let Some(old) = frame.camera.as_mut() {
                    bindings.regular_projection = old.regular_projection.take();
                }
                context.slot.set_camera_viewport(owner, viewport)?;
                let state = context.slot.cpu_state(owner)?;
                frame.camera = Some(bindings);
                if bind_mask && !activate_stock {
                    unsafe {
                        original_camera.add(0x6c0).cast::<u32>().write_unaligned(0);
                        original_camera.add(0x6c4).cast::<u32>().write_unaligned(0);
                    }
                }
                if trace_renderer_frame(active.key().epoch()) {
                    let bindings = frame.camera.as_ref().unwrap();
                    eprintln!(
                        "SkylineVice camera {step:?} {camera:#x} (previous {previous:#x}), frame {:?}, transform {:04x}/{} bytes, projection {:04x}/{} bytes, default {:04x}/{:?}, dirty {:#x}, viewport {:?} pending {}, retained primary {:?}/{:?}",
                        active.key(), bindings.transforms.0.value(), bindings.transforms.1.len(),
                        bindings.projection.0.value(), bindings.projection.1.len(),
                        bindings.default.0.value(), bindings.default.1, bindings.dirty_lanes,
                        viewport, state.viewport_needs_recording, primary.image, primary.view,
                    );
                }
                Ok(previous)
            })
        })
    });
    if previous.is_none() {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            if let Some(frame) = context.first_frame.as_mut() {
                frame.abandon_primary();
            }
        });
    }
    previous.unwrap_or(usize::MAX)
}

/// # Safety
/// Called only at the retained first-camera return edge with pinned image
/// tables and the current worker TLS.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_apply_post_camera_defaults(
    image: *mut u8,
    tls: *const u8,
) -> bool {
    let applied = effect_bridge("post-camera worker defaults", || {
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        ensure!(
            [sv_core::sym!("ThirdFinishWeakCell") + 0x10000, sv_core::sym!("ArenaAttachGlobal1411") + 0x10000, sv_core::sym!("RetailPostCameraFirstWeakCell") + 0x10000, sv_core::sym!("RetailPostCameraSecondWeakCell") + 0x10000, sv_core::sym!("RetailFrameConstantsWeakCell") + 0x10000]
                .into_iter().all(|rva| qword(rva) == 0),
            "unported post-camera defaults or normalization callback"
        );
        ensure!(
            unsafe {
                tls.sub(0x144).read() == 0 && tls.sub(0x3f8).read() == 0
                    && tls.sub(0x28).cast::<u64>().read_unaligned() == 0
                    && tls.sub(0x3f0).cast::<u64>().read_unaligned() == 0
            },
            "unported post-camera normalization selector"
        );
        let value = |rva| unsafe { image.add(rva).cast::<f32>().read_unaligned() };
        let one = value(
            sv_core::sym!("RegularUiSkylinevicePrepareRegularUiOutputImageOperand2") + 0x10000,
        );
        ensure!(
            one == 1.0
                && value(sv_core::sym!("RetailPostCameraOneConstant") + 0x10000) == one
                && value(sv_core::sym!("RetailPostCameraZeroConstant") + 0x10000) == 0.0,
            "post-camera normalization needs the source-changing arm"
        );
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context.binding.context("missing camera frame owner")?;
            context.slot.cpu_state(owner)?;
            let cameras = context.camera_preparation.as_ref().context("missing camera owner")?;
            let camera = cameras.active.context("missing active camera for defaults")?;
            let temporary = cameras.prepared[1].context("missing temporary camera")?;
            let frame = context.first_frame.as_mut().context("missing camera frame")?;
            let (_, primary) = frame.primary.as_ref().context("missing recorded primary")?;
            let active = frame.commands.active().context("missing camera recording")?;
            ensure!(
                frame.owner == owner && active.key().epoch() == 0 && frame.camera.is_some()
                    && frame.primary_prepare_pending && frame.worker_defaults.is_none()
                    && cameras.prepared[0] == Some(camera)
                    && qword(sv_core::sym!("StartupCameraSlot1") + 0x10000) == temporary.get()
                    && unsafe { image.add(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000).read() } == 0
                    && camera.get() == unsafe { tls.sub(0x20).cast::<usize>().read_unaligned() },
                "post-camera defaults do not match the first prepared frame"
            );
            let fixed = context.fixed_defaults.as_ref().context("missing fixed defaults")?;
            let blend = context.sampler_and_blend.as_ref().context("missing late blend defaults")?;
            let depth = context.depth_only_defaults.as_ref().context("missing depth defaults")?;
            // The first prepare only recorded attachment load/store. No
            // graphics dynamic or pipeline state has been emitted on it.
            let pending = StartupWorkerDefaults {
                blend: StartupWorkerBlend::Blend(blend.blends[1]),
                blend_constants: [one; 4],
                sample_mask: u64::MAX,
                raster: fixed.raster[0],
                depth: depth[6],
                stencil_reference: 0xff,
                dirty: (1 << 19) | (1 << 20) | (1 << 21) | (1 << 25) | (1 << 26),
            };
            frame.worker_defaults = Some(pending);
            frame.primary_prepare_pending = false;
            let pending = frame.worker_defaults.as_mut().unwrap();
            let StartupWorkerBlend::Blend(first_blend) = pending.blend else { unreachable!() };
            pending.blend = StartupWorkerBlend::ColorMask(fixed.color[255]);
            // The second stock write repeats the other pending defaults.
            // Invalidate all thirteen phases for every selector-zero slot.
            for index in 0..15 {
                let mask = unsafe { image.add(sv_core::sym!("OutputSkylinevicePublishFrameConstantsImageOperand21") + 0x10000 + index * 4).cast::<u32>() };
                unsafe { mask.write_unaligned(mask.read_unaligned() | 0x1fff) };
            }
            pending.dirty |= 1 << 40;
            let StartupWorkerBlend::ColorMask(color) = &pending.blend else { unreachable!() };
            eprintln!(
                "SkylineVice applied first worker blend {first_blend:?}, then mask-255 {:?}, constants {:?}, sample mask {:#x}, raster {:?}, depth {:?}, stencil reference {:#x}, dirty {:#x}; republished 13 phases for all 15 indices, primary {:?}",
                color.requested, pending.blend_constants, pending.sample_mask, pending.raster,
                pending.depth, pending.stencil_reference, pending.dirty, primary.image,
            );
            Ok(())
        })
    });
    if !applied {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            if let Some(frame) = context.first_frame.as_mut() {
                frame.abandon_primary();
            }
        });
    }
    applied
}

fn abort_unsubmitted_frame_end() {
    WORKER_CONTEXT.with_borrow_mut(|context| {
        if let Some(frame) = context.first_frame.as_mut()
            && let Some(recording) = frame.commands.active()
            && let Err(error) = frame.abort_recording(recording.key())
        {
            eprintln!("SkylineVice failed to roll back frame recording: {error:#}");
        }
        if let Some(timer) = context.timer.as_mut() {
            timer.no_pair.abort_frame();
        }
    });
}

/// # Safety
/// The pinned worker reaches this bridge immediately after camera restoration.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_set_first_frame_mode(image: *const u8) -> bool {
    let applied = effect_bridge("first frame mode", || {
        let qword = |rva| unsafe { image.add(rva).cast::<usize>().read_unaligned() };
        ensure!(
            qword(sv_core::sym!("ThirdFinishWeakCell") + 0x10000) == 0,
            "unported post-restore callback"
        );
        ensure!(
            unsafe {
                image
                    .add(sv_core::sym!("RetailFrameSchedulerOwnerOnceByte") + 0x10000)
                    .read()
            } == 1
                && qword(sv_core::sym!("RetailFrameSchedulerCleanupRoot") + 0x10000) == 0,
            "scheduler tail requires once initialization or cleanup work"
        );
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context.binding.context("missing first frame owner")?;
            context.slot.cpu_state(owner)?;
            let frame = context.first_frame.as_mut().context("missing first frame")?;
            let recording = frame.commands.active().context("missing active recording")?;
            let (_, primary) = frame.primary.as_ref().context("missing recorded primary")?;
            ensure!(
                frame.owner == owner && recording.key().epoch() == 0
                    && frame.mode.is_none() && !frame.primary_prepare_pending
                    && frame.worker_defaults.is_some()
                    && frame.camera.as_ref().map(|camera| camera.step) == Some(CameraStep::Restored),
                "mode transition requires the restored camera and first primary recording"
            );
            // This recording has only a closed primary clear scope. Bindings
            // are pending CPU state, with no deferred command or split dependency.
            frame.mode = Some(0xc0);
            eprintln!("SkylineVice selected first native frame mode C0 for {:?}, retaining primary {:?}",
                recording.key(), primary.image);
            Ok(())
        })
    });
    if !applied {
        abort_unsubmitted_frame_end();
    }
    applied
}

/// # Safety
/// The pinned worker supplies its real timing owner and the verified TSC import.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_finish_and_present_first_frame(
    image: *mut u8,
    timing_owner: usize,
    tick: SampleTitleTick,
) -> bool {
    let finished = effect_bridge("first frame end", || {
        let byte = |rva| unsafe { image.add(rva).read() };
        let word = |rva| unsafe { image.add(rva).cast::<u32>().read_unaligned() };
        let qword = |rva| unsafe { image.add(rva).cast::<u64>().read_unaligned() };
        let store_tick = |value| unsafe { image.add((sv_core::sym!("RetailFrameEndGlobalClockSample") + 0x10000)).cast::<u64>().write_unaligned(value) };
        ensure!(
            qword(sv_core::sym!("ThirdFinishWeakCell") + 0x10000) == 0
                && byte(sv_core::sym!("RetailFrameSchedulerOwnerOnceByte") + 0x10000) == 1
                && qword(sv_core::sym!("RetailFrameSchedulerCleanupRoot") + 0x10000) == 0
                && byte(sv_core::sym!("RetailFrameSchedulerEnableByte") + 0x10000) == 1,
            "scheduler tail or frame-end hook changed"
        );
        ensure!(
            byte(sv_core::sym!("StartupAuxiliaryClearSelectionMode") + 0x10000) == 0
                && byte(sv_core::sym!("RendererConfiguredSecondaryOutputEnable") + 0x10000) == 0
                && byte(sv_core::sym!("RendererFrameRecordingReadyByte") + 0x10000) == 0
                && word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand5") + 0x10000) == 0
                && word(sv_core::sym!("OutputAdvancePresentedFrameImageOperand6") + 0x10000) == 0,
            "first native output diverges from cold guest output state"
        );
        ensure!(
            qword(sv_core::sym!("RendererInitialFrameSetupObject") + 0x10000) == 0
                && word(sv_core::sym!("FrameSlotFreeListHead") + 0x10000) == u32::MAX
                && qword(sv_core::sym!("FrameSlotFreeListLinks") + 0x10000) == 0
                && (sv_core::sym!("RendererContextPublicationZeroField") + 0x10000
                    ..sv_core::sym!("RetailLegacyFrameTimingRecords") + 0x10000)
                    .step_by(4)
                    .all(|rva| word(rva) == 0)
                && (sv_core::sym!("RetailLegacyFrameTimingRecords") + 0x10000
                    ..sv_core::sym!("RetailLegacyFrameTimingRecordsEnd") + 0x10000)
                    .step_by(8)
                    .all(|rva| qword(rva) == 0),
            "legacy timing records require a supported GPU timing path"
        );
        let scale = TickScale::from_bits(word(
            sv_core::sym!("RetailFrameEndCalibratedTscScale") + 0x10000,
        ))?;
        // Stock 0852239A..085226CF, outside the frame-owner borrow.
        unsafe { promote_render_configurations(image)? };
        let releases = WORKER_CONTEXT.with_borrow_mut(|context| {
            let (owner, _) = context.binding.context("missing frame-end owner")?;
            context.slot.cpu_state(owner)?;
            let frame = context.first_frame.as_mut().context("missing first frame")?;
            let recording = frame.commands.active().context("missing active frame recording")?;
            let (output, primary) = frame.primary.as_ref().context("missing recorded primary")?;
            let cameras = context.camera_preparation.as_ref().context("missing final camera owner")?;
            ensure!(
                frame.owner == owner && frame.timing_owner.get() == timing_owner
                    && qword(sv_core::sym!("WorkerContextCompleteRegularTransientHandoffImageOperand1") + 0x10000) == timing_owner as u64
                    && frame.mode == Some(0xc0) && frame.output_slot == 0
                    && recording.key().epoch() == 0 && frame.submission.is_none()
                    && frame.timing_indices == [1, -6, -7]
                    && cameras.active.is_some() && cameras.active == cameras.prepared[0]
                    && frame.camera.as_ref().map(|camera| camera.step) == Some(CameraStep::Restored)
                    && primary.layout == vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
                    && primary.access == vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                "frame-end identity or primary image access changed"
            );
            ensure!(context.primary_output.as_ref().is_some_and(|known| Arc::ptr_eq(known, output)),
                "recorded primary output differs from renderer owner");
            ensure!(
                frame.output_count == word(sv_core::sym!("OutputInitializeFramePublicationImageOperand17") + 0x10000)
                    && frame.output_count == word(sv_core::sym!("RendererConfiguredTargetCount") + 0x10000) && frame.output_count > 0
                    && byte(sv_core::sym!("RendererFrameInstrumentationEnable") + 0x10000) == 0
                    && unsafe { stamp_ring_is_native(image) },
                "unported post-submit instrumentation or console completion is active"
            );
            let defaults = frame.worker_defaults.as_mut().context("missing pending defaults")?;
            ensure!(defaults.stencil_reference == 0xff, "worker stencil reference changed");
            let depth = context.depth_only_defaults.as_ref().context("missing frame-end depth recipes")?;
            let timer = context.timer.as_mut().context("missing native frame timer")?;
            ensure!(timer.pair.is_none(), "native GPU timing pair is active");
            let timing = timing_owner as *mut u8;
            let start = unsafe { timing.add(0x10).cast::<u64>().read_unaligned() };
            let interval = unsafe { timing.add(0x1c).cast::<f32>() };
            let old = unsafe { interval.read_unaligned() };
            ensure!(start != 0 && old.is_finite() && old >= 0.0, "invalid worker timing input");
            let first = unsafe { tick() };
            store_tick(first);
            let second = unsafe { tick() };
            let prefix = calculate_worker_interval(scale, start, first, second, old)?;
            unsafe { interval.write_unaligned(prefix.interval) };

            // Both stock reference updates request the already pending FF.
            // Apply the two real depth recipes in order against an unbound
            // graphics cache, so the final changed recipe remains dirty.
            for recipe in [depth[6], depth[0]] {
                if defaults.depth != recipe {
                    defaults.depth = recipe;
                    defaults.dirty |= 1 << 20;
                }
            }
            let smoothers = [sv_core::sym!("RetailFramePacingFirstPhaseSmoother") + 0x10000, sv_core::sym!("RetailFramePacingSecondPhaseSmoother") + 0x10000, sv_core::sym!("RetailFramePacingThirdPhaseSmoother") + 0x10000].map(|rva| f32::from_bits(word(rva)));
            let pending = timer.no_pair.begin_end(scale, second, unsafe { tick() }, smoothers)?;
            let early = pending.early_writes();
            store_tick(early.stamp);
            timer.gpu_intervals = early.gpu_intervals;
            let late = pending.finish(unsafe { tick() })?;
            let writes = late.writes();
            late.commit();
            for (rva, value) in [sv_core::sym!("RetailFramePacingFirstPhaseSmoother") + 0x10000, sv_core::sym!("RetailFramePacingSecondPhaseSmoother") + 0x10000, sv_core::sym!("RetailFramePacingThirdPhaseSmoother") + 0x10000].into_iter().zip(writes.phase_smoothers) {
                unsafe { image.add(rva).cast::<f32>().write_unaligned(value) };
            }
            eprintln!("SkylineVice finished no-pair timing for {:?}, worker {prefix:?}, early {early:?}, elapsed {writes:?}",
                recording.key());

            let output_generation = frame.submit_selected_primary(image, false)?;

            let period = word(sv_core::sym!("RetailAppPacingIntervalUsec") + 0x10000) as i32;
            let requested = u32::from(byte(sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand30") + 0x10000));
            ensure!(period > 0 && byte(sv_core::sym!("PrimAgcdirectArmStockOrderAndSteadyNoopImageOperand2") + 0x10000) != 2, "unsupported pacing input");
            let frequency = (1_000_000.0_f32 / period as f32) as u32;
            ensure!(frequency > 0, "invalid frame pacing frequency");
            ensure!(
                requested != word(sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand34") + 0x10000) || frequency != word(sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand31") + 0x10000),
                "steady pacing requires the post-present epoch owner"
            );
            let rate = if requested == 0xff {
                if frequency < 61 { (60 / frequency).min(4) } else { 1 }
            } else {
                requested
            };
            unsafe {
                image.add((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand29") + 0x10000)).cast::<u64>().write_unaligned(0x1_0000_003c);
                image.add((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand30") + 0x10000)).write(rate as u8);
                image.add((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand31") + 0x10000)).cast::<u32>().write_unaligned(frequency);
                image.add((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand32") + 0x10000)).cast::<i32>().write_unaligned(period);
                image.add((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand33") + 0x10000)).write(0);
            }
            let (output, _) = frame.submission.as_ref().context("missing primary receipt")?;
            output.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
                .set_flip_rate(output_generation, rate, period as u32, 60)?;
            unsafe {
                image.add((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand34") + 0x10000)).cast::<u32>().write_unaligned(rate);
                image.add((sv_core::sym!("OutputSkylineviceFinishAndPresentFirstFrameImageOperand35") + 0x10000)).cast::<u32>().write_unaligned(if rate == 0 { 2 } else { 1 });
            }
            eprintln!("SkylineVice armed native pacing after present: period {period}, frequency {frequency}, rate {rate}");

            unsafe { frame.advance_presented_frame(image) }
        })?;
        // Stock 0x02DE7CB0 deferred-release pump, outside the borrow.
        unsafe { releases.run()? };
        Ok(())
    });
    if !finished {
        abort_unsubmitted_frame_end();
    }
    finished
}

/// Initialize the CPU timer without a reservation from a retired guest cache.
///
/// # Safety
/// `tick` is the byte-verified stock timestamp helper. Both remaining
/// pointers refer to the title's timing-list globals.
#[unsafe(no_mangle)]
pub unsafe extern "sysv64" fn skylinevice_initialize_frame_timer(
    tick: ReadTitleTick,
    free_head: *const u32,
    free_list: *const usize,
) -> bool {
    let result = catch_unwind(|| {
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let (key, _) = context.binding.context("missing frame timer owner")?;
            context.slot.cpu_state(key)?;
            let text = context.text.as_ref().context("missing text owner")?;
            let FontState::Published { cpu } = text.font else {
                anyhow::bail!("font has not been published");
            };
            ensure!(context.timer.is_none(), "renderer frame timer already initialized");
            ensure!(unsafe { free_head.read() == u32::MAX && free_list.read() == 0 },
                "unsupported legacy frame timing list");
            let mut ticks = [0; 2];
            for value in &mut ticks {
                unsafe { tick(value) };
            }
            let timer = StartupFrameTimer {
                pair: None,
                no_pair: NoPairTimerState::new(ticks)?,
                gpu_intervals: [0.0; 2],
            };
            eprintln!("SkylineVice published frame timer {:?}, native pair {:?}, font {cpu:#x} for {key:?}",
                ticks, timer.pair);
            context.timer = Some(timer);
            Ok(())
        })
    })
    .unwrap_or_else(|_| Err(anyhow::anyhow!("panic initializing frame timer")));
    if let Err(error) = result {
        eprintln!("SkylineVice frame timer initialization failed: {error:#}");
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn fresh_scene_attachments_preserve_creation_clears_and_load_ranges() -> Result<()> {
        use crate::startup_reader_chokes::{InitClear, InitMethod, fresh_clear_value, init_method};
        let image = vk::Image::from_raw(101);
        let view = vk::ImageView::from_raw(102);
        let rgba = [0.25, 0.125, 0.0, 1.0];
        let mut primary = crate::startup_targets::AttachmentBinding {
            image: &image,
            view: &view,
            title: 103,
            extent: vk::Extent2D { width: 1280, height: 720 },
            format: vk::Format::R16G16B16A16_SFLOAT,
            samples: vk::SampleCountFlags::TYPE_1,
            range: vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1),
            clear: StartupClear::Color(rgba),
        };
        let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::COLOR_ATTACHMENT
            | vk::ImageUsageFlags::STORAGE;
        let color_usage = usage | vk::ImageUsageFlags::TRANSFER_SRC;
        let color = fresh_scene_attachment(104, "scene-color", &primary, color_usage)?;
        assert_eq!((color.image_base, color.image, color.usage), (104, image, color_usage));
        assert_eq!(color.extent, vk::Extent3D { width: 1280, height: 720, depth: 1 });
        assert_eq!(color.range.aspect_mask, vk::ImageAspectFlags::COLOR);
        assert_eq!((color.range.level_count, color.range.layer_count), (1, 1));
        assert_eq!(init_method(color.format, color.usage)?, InitMethod::RenderPass);
        assert_eq!(fresh_clear_value(color.format, color.clear)?, InitClear::ColorFloat(rgba));

        primary.format = vk::Format::R32_UINT;
        primary.clear = StartupClear::UintColor([0; 4]);
        let second = fresh_scene_attachment(104, "scene-10", &primary, usage)?;
        assert_eq!(init_method(second.format, second.usage)?, InitMethod::RenderPass);
        assert_eq!(fresh_clear_value(second.format, second.clear)?, InitClear::ColorZeroUint);
        primary.clear = StartupClear::UintColor([0, 0, 0, 1]);
        assert!(fresh_scene_attachment(104, "scene-10", &primary, usage).is_err());
        Ok(())
    }

    #[test]
    fn frame_predecessor_waits_only_for_a_required_pending_receipt() -> Result<()> {
        assert!(!PredecessorPolicy::Poll.resolve(Ok(false), || panic!("poll blocked"))?);
        for policy in [PredecessorPolicy::Poll, PredecessorPolicy::Required] {
            assert!(policy.resolve(Ok(true), || panic!("already complete"))?);
        }
        for result in [false, true] {
            let mut waited = false;
            let complete = PredecessorPolicy::Required.resolve(Ok(false), || {
                waited = true;
                Ok(result)
            })?;
            assert!(waited);
            assert_eq!(complete, result);
        }
        Ok(())
    }

    #[test]
    fn frame_predecessor_preserves_poll_and_wait_errors() {
        for policy in [PredecessorPolicy::Poll, PredecessorPolicy::Required] {
            let error = policy.resolve(Err(anyhow::anyhow!("poll failed")), || panic!("invalid receipt"));
            assert_eq!(error.unwrap_err().to_string(), "poll failed");
        }
        let error = PredecessorPolicy::Required.resolve(Ok(false), || bail!("wait failed"));
        assert_eq!(error.unwrap_err().to_string(), "wait failed");
    }

    #[test]
    fn rt_builds_keep_producer_order_and_require_every_scene() {
        let builds = collect_rt_builds(&[2, 0], |index| Ok(index + 10)).unwrap();
        assert_eq!(builds, [(2, 12), (0, 10)]);
        for indices in [&[][..], &[0, 0], &[STANDALONE_RT_SCENE]] {
            assert!(collect_rt_builds(indices, Ok).is_err());
        }
        assert!(collect_rt_builds(&[0, 1], |index| {
            ensure!(index == 0, "missing second scene");
            Ok(index)
        }).is_err());
    }

    #[test]
    fn stock_camera_index_formula() {
        assert_eq!(super::stock_camera_index(0, 0, 0), 0);
        assert_eq!(super::stock_camera_index(0, 0x1000, 0), 1);
        assert_eq!(super::stock_camera_index(1, 0x1000, 1), 3);
        assert_eq!(super::stock_camera_index(1, 0, 0), 1);
    }

    use super::*;

    #[test]
    fn regular_projection_restores_the_saved_camera_from_either_output_route() -> Result<()> {
        let slots = [0x1000, 0x2000, 0, 0, 0, 0];
        let prepared = slots.map(NonZeroUsize::new);
        let temporary = prepared[1].unwrap();
        for saved_slot in [0, 1] {
            let saved = prepared[saved_slot].unwrap();
            for (operation, camera, old, expected) in [
                (1, temporary, saved, (1, saved_slot)),
                (2, temporary, temporary, (1, 1)),
                (3, saved, temporary, (saved_slot, 1)),
            ] {
                assert_eq!(
                    regular_projection_slots(operation, camera, Some(old), Some(old), &prepared, |i| slots[i])?,
                    expected,
                );
            }
        }
        Ok(())
    }

    #[test]
    fn regular_projection_rejects_mismatched_camera_owners() {
        let slots = [0x1000, 0x2000, 0, 0, 0, 0];
        let prepared = slots.map(NonZeroUsize::new);
        let saved = prepared[0].unwrap();
        let temporary = prepared[1].unwrap();
        let title = |i: usize| slots[i];
        assert!(regular_projection_slots(1, temporary, Some(saved), Some(temporary), &prepared, title).is_err());
        assert!(regular_projection_slots(1, temporary, Some(saved), Some(saved), &prepared, |_| 0).is_err());
        assert!(regular_projection_slots(2, temporary, Some(saved), Some(saved), &prepared, title).is_err());
        assert!(regular_projection_slots(3, saved, Some(temporary), Some(temporary), &prepared,
            |i| if i == 0 { 0 } else { slots[i] }).is_err());
    }

    #[test]
    fn auxiliary_camera_semantic_publishes_only_the_fourth_id_as_a_word() {
        assert_eq!(camera_semantic_rva(), 0x0e3e_03e8);
        let mut bytes = [0xa5u8; 5];
        let ids = [0x0469, 0x0045, 0x023c, 0x0049];
        unsafe { publish_auxiliary_camera_semantic(bytes.as_mut_ptr().add(1), ids) };
        assert_eq!(bytes, [0xa5, 0x49, 0x00, 0xa5, 0xa5]);
    }

    #[test]
    fn render_buffer_index_symbols_name_the_same_cells() {
        assert_eq!(sv_core::sym!("RetailRenderThreadBufferIndex"), 0x0e6b_6fec);
        assert_eq!(sv_core::sym!("DeferredTiledCpuPortalIndex"), 0x0e6b_6fec);
        assert_eq!(sv_core::sym!("RetailUpdateThreadBufferIndex"), 0x0e6b_6fe8);
        assert_eq!(sv_core::sym!("RetailFrameComputeCopyRecordTable"), 0x0c37_6c20);
    }

    #[test]
    fn frame_roots_admit_both_render_buffers() {
        // r174a stop: render buffer 1 with request selector 1.
        assert!(frame_root_selectors(1, 1).is_ok());
        assert!(frame_root_selectors(1, 0).is_ok());
        assert!(frame_root_selectors(0, 1).is_ok());
        assert!(frame_root_selectors(0, 0).is_ok());
        // The stock tail computes `1 - selector`; other selectors stay refused.
        assert!(frame_root_selectors(1, 2).is_err());
        assert!(frame_root_selectors(0, 2).is_err());
    }

    #[test]
    fn clear_prewarm_preserves_format_order_and_reuses_duplicate_keys() -> Result<()> {
        let fixed = StartupFixedDefaults::new();
        let srgb = vk::Format::R8G8B8A8_SRGB;
        let packed = vk::Format::B10G11R11_UFLOAT_PACK32;
        let depth = vk::Format::D32_SFLOAT;
        let base = ClearConfiguration {
            shader: DefaultClearRecipes::from_verified_retail().ordinary(),
            writes: fixed.color[1],
            depth_state: RETAIL_DEPTH_ONLY_DEFAULTS[6],
            raster: fixed.raster[2],
            topology: vk::PrimitiveTopology::TRIANGLE_LIST,
            colors: clear_color_slots(srgb),
            depth: None,
        };
        let cache = StartupClearConfigurations::new(base, [srgb, srgb, packed], depth)?;
        assert_eq!(cache.order, [0, 0, 1, 2, 2, 3]);
        assert_eq!(cache.entries.len(), 4);
        assert_eq!(cache.entries[0], base);
        assert_eq!(cache.entries[1].colors, clear_color_slots(packed));
        assert_eq!(cache.entries[2].depth, Some(depth));
        assert_eq!(cache.entries[3].depth, Some(depth));
        assert_eq!(cache.entries[3].colors, clear_color_slots(packed));
        Ok(())
    }

    #[test]
    fn cpu_defaults_require_committed_startup_defaults() -> Result<()> {
        let extent = Extent::new(1920, 1080)?;
        WORKER_CONTEXT.with_borrow_mut(|context| {
            let key = context
                .slot
                .install(std::thread::current().id(), NonZeroUsize::MIN)?;
            context.binding = Some((key, extent));
            Ok::<(), anyhow::Error>(())
        })?;
        assert!(!skylinevice_publish_default_clear_recipes());
        assert!(!skylinevice_publish_depth_only_defaults());
        WORKER_CONTEXT.with_borrow_mut(|context| context.ranges_reserved = true);
        assert!(skylinevice_publish_default_clear_recipes());
        assert!(!skylinevice_publish_default_clear_recipes());
        assert!(!skylinevice_publish_startup_fixed_defaults());
        assert!(skylinevice_publish_depth_only_defaults());
        assert!(!skylinevice_publish_depth_only_defaults());
        assert!(!skylinevice_publish_startup_sampler_and_blend());
        assert!(skylinevice_publish_startup_fixed_defaults());
        assert!(!skylinevice_publish_startup_fixed_defaults());
        assert!(lower_worker_cpu_defaults(extent).is_err());
        assert!(skylinevice_publish_startup_sampler_and_blend());
        assert!(!skylinevice_publish_startup_sampler_and_blend());
        WORKER_CONTEXT.with_borrow(|context| {
            let presets = context.depth_only_defaults.unwrap();
            assert_eq!(
                presets[4],
                DepthOnlyState::new(true, false, vk::CompareOp::LESS)
            );
            assert_eq!(
                presets[6],
                DepthOnlyState::new(false, false, vk::CompareOp::ALWAYS)
            );
            assert_eq!(
                presets[7],
                DepthOnlyState::new(true, true, vk::CompareOp::ALWAYS)
            );
            let fixed = context.fixed_defaults.as_ref().unwrap();
            assert_eq!(fixed.stencil[1].compare, vk::CompareOp::NOT_EQUAL);
            assert_eq!(fixed.stencil[1].write_mask, 0);
            assert!(!fixed.stencil[3].depth.test);
            assert!(fixed.raster[2].depth_clamp);
            assert_eq!(fixed.raster[3].polygons, vk::PolygonMode::LINE);
            assert_eq!(fixed.alpha_only.requested, [ChannelWrites::Alpha; 8]);
            assert_eq!(fixed.alpha_only.shared_writes, ChannelWrites::Alpha);
            for (mask, preset) in fixed.color.iter().enumerate() {
                for (slot, &write) in preset.requested.iter().enumerate() {
                    assert_eq!(write == ChannelWrites::Rgba, mask & (1 << slot) != 0);
                }
                assert_eq!(preset.shared_writes == ChannelWrites::Rgba, mask & 1 != 0);
            }
        });
        assert!(lower_worker_cpu_defaults(Extent::new(1921, 1080)?).is_err());
        lower_worker_cpu_defaults(extent)?;
        assert!(lower_worker_cpu_defaults(extent).is_err());
        Ok(())
    }
}
