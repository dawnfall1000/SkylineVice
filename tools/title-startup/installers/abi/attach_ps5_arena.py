"""Attach the native startup services to the pinned AnyPS5 diagnostic PE."""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


from installers.symbols import ANYPS5_TLS_INDEX_RVA, SIDECAR, pe_sym, select_cli, sym, table, write_runtime
if __name__ == "__main__":
    select_cli()

import argparse
import hashlib
import struct
from pathlib import Path

from installers.quality import attach_ps5_quality_live as quality_live
from installers.abi import attach_ps5_return_words as return_words
from installers.ui import attach_ps5_bink_frames as bink_frames
from installers.sched.attach_ps5_row180_gpu_scratch import EXPORTS as ROW180_GPU_SCRATCH, install_row180_gpu_scratch
from installers.stream.attach_ps5_txd_scatter import EXPORT as TXD_SCATTER, install_txd_scatter
from installers.prim.attach_ps5_txd_views import EXPORT as TXD_VIEW_EDGE, install_txd_view_edges
from installers.sched.attach_ps5_row180_default_buffer import EXPORTS as ROW180_DEFAULT_BUFFER, install_row180_default_buffer
from installers.sched.attach_ps5_row180_arena_consumers import EXPORTS as ROW180_ARENA_CONSUMERS, install_row180_arena_consumers
from installers.effects.attach_ps5_mode2_geometry import EXPORTS as MODE2_GEOMETRY, install_mode2_geometry
from installers.effects.attach_ps5_geometry_rotation import EXPORTS as GEOMETRY_ROTATION, install_geometry_rotation
from installers.sched.attach_ps5_row180_binning import EXPORTS as ROW180_BINNING, install_row180_binning
from installers.rt.attach_ps5_row180_bvh import EXPORTS as ROW180_BVH, install_row180_bvh
from installers.sched.attach_ps5_row180_bvh_markers import EXPORTS as ROW180_BVH_MARKERS, install_row180_bvh_markers
from installers.sched.attach_ps5_row180_effects import GROUP_EXPORTS as ROW180_EFFECT_EXPORTS, install_row180_effects
from installers.sched.attach_ps5_row180_geometry import EXPORTS as ROW180_GEOMETRY, install_row180_geometry
from installers.sched.attach_ps5_row180_mode2_buffers import EXPORTS as ROW180_MODE2_BUFFERS, install_row180_mode2_buffers
from installers.sched.attach_ps5_row180_synthesized_buffers import EXPORTS as ROW180_SYNTHESIZED_BUFFERS, install_row180_synthesized_buffers
from installers.effects.attach_ps5_row180_ped_metadata import EXPORTS as ROW180_PED_METADATA, install_row180_ped_metadata
from installers.effects.attach_ps5_row180_ped_sampler_readers import EXPORTS as ROW180_PED_SAMPLER_READERS, install_row180_ped_sampler_readers
from installers.effects.attach_ps5_row180_ped_samplers import EXPORTS as ROW180_PED_SAMPLERS, install_row180_ped_samplers
from installers.sched.attach_ps5_row180_render_family import EXPORTS as ROW180_RENDER_FAMILY, install_row180_render_family
from installers.sched.attach_ps5_row180_rotating_banks import EXPORTS as ROW180_ROTATING_BANKS, install_row180_rotating_banks
from installers.sched.attach_ps5_row180_stride_two import EXPORTS as ROW180_STRIDE_TWO, install_row180_stride_two
from installers.sched.attach_ps5_row180_late_effects import EXPORTS as ROW180_LATE_EFFECTS, install_row180_late_effects
from installers.sched.attach_ps5_row180_late_im import EXPORTS as ROW180_LATE_IM, install_row180_late_im
from installers.sched.attach_ps5_row180_intern_alt import EXPORTS as ROW180_INTERN_ALT, install_row180_intern_alt, intern_alt_passtables_iat, loads_only_retarget, readers_only_retarget
from installers.sched.attach_ps5_row180_vehicle_effects import EXPORTS as ROW180_VEHICLE_EFFECTS, install_row180_vehicle_effects
from installers.sched.attach_ps5_row180_rope import EXPORTS as ROW180_ROPE, install_row180_rope
from installers.post.attach_ps5_indirect_lighting import EXPORTS as INDIRECT_LIGHTING, install_indirect_lighting
from installers.sched.attach_ps5_row180_ph_g2 import EXPORTS as ROW180_PH_G2, install_row180_ph_g2
from installers.effects.attach_ps5_effect_registry import EXPORTS as EFFECT_REGISTRY, install_effect_registry
from installers.effects.attach_ps5_effect_params import EXPORTS as EFFECT_PARAMS, install_effect_params
from installers.effects.attach_ps5_effect_probe import EXPORTS as EFFECT_PROBE, install_effect_probe
from installers.effects.attach_ps5_shader_instance import EXPORTS as SHADER_INSTANCE, install_shader_instance
from installers.effects.attach_ps5_shadow_blit_readers import (
    BLIT_EXPORT as SHADOW_BLIT_DRAW, EXPORTS as SHADOW_BLIT_READERS,
    install_shadow_blit_draw, install_shadow_blit_readers,
)
from installers.sched.attach_ps5_row180_p1_settings import install_row180_p1_settings
from installers.sched.attach_ps5_row180_tailB import EXPORTS as ROW180_TAILB, install_row180_tailB
from installers.sched.attach_ps5_row180_weathering3 import EXPORTS as ROW180_WEATHERING3, install_row180_weathering3
from installers.sched.attach_ps5_row180_billboard_readers import EXPORTS as ROW180_BB_READERS, install_row180_billboard_readers
from installers.sched.attach_ps5_row180_tailA import EXPORTS as ROW180_TAIL_A, install_row180_tail_a
from installers.sched.attach_ps5_row180_ph_g3 import EXPORTS as ROW180_PH_G3, install_row180_ph_g3
from installers.sched.attach_ps5_row180_c08fix import install_row180_c08fix
from installers.sched.attach_ps5_row180_ph_g5 import EXPORTS as ROW180_PH_G5, install_row180_ph_g5
from installers.sched.attach_ps5_c25_post_admission import EXPORTS as C25_POST_ADMISSION, install_c25_post_admission
from installers.sched.attach_ps5_row252_placement import EXPORTS as ROW252_PLACEMENT, install_row252_placement
from installers.sched.attach_ps5_regular_owner_retire import EXPORTS as REGULAR_OWNER_RETIRE, install_regular_owner_retire
from installers.sched.attach_ps5_regular_mode1 import EXPORTS as REGULAR_MODE1, install_regular_mode1
from installers.frame.attach_ps5_regular_alias_camera import EXPORTS as REGULAR_ALIAS_CAMERA, install_regular_alias_camera
from installers.abi.attach_ps5_heap_slab import EXPORTS as HEAP_SLAB, install_heap_slab
from installers.abi.attach_ps5_heap_slab_retire import EXPORTS as HEAP_SLAB_RETIRE, install_heap_slab_retire
from installers.input.attach_ps5_input import EXPORTS as INPUT_EXPORTS, install_input
from installers.vkcore.attach_ps5_depth_pyramid_companion import EXPORTS as DEPTH_PYRAMID_COMPANION, install_depth_pyramid_companion
from installers.post.attach_ps5_deferred_frame_targets import EXPORTS as DEFERRED_FRAME_TARGETS, install_deferred_frame_targets
from installers.post.attach_ps5_deferred_cpu_recipes import EXPORTS as DEFERRED_CPU_RECIPES, install_deferred_cpu_recipes
from installers.post.attach_ps5_deferred_tiled import EXPORTS as DEFERRED_TILED, install_deferred_tiled
from installers.post.attach_ps5_deferred_tiled_cpu import (
    BASE_EXPORTS as DEFERRED_TILED_CPU, NEW_EXPORTS as TILED_MASK_PORTAL, install_deferred_tiled_cpu,
    MASK_FENCE_SITE, MASK_RANGE_EXPORTS, install_tiled_mask_ranges,
    LASER_EXPORTS, LASER_FALLBACK_SITE, install_tiled_laser_fallback,
)
from installers.post.attach_ps5_deferred_tiled_bounds import EXPORTS as DEFERRED_TILED_BOUNDS, SITES as DEFERRED_TILED_BOUNDS_SITES, install_tiled_screen_bounds
from installers.sched.attach_ps5_row180_completion import EXPORTS as ROW180_COMPLETION, install_row180_completion
from installers.post.attach_ps5_deferred_gbuffer_fill import EXPORTS as DEFERRED_GBUFFER_FILL, install_deferred_gbuffer_fill
from installers.post.attach_ps5_deferred_lighting_targets import EXPORTS as DEFERRED_LIGHTING_TARGETS, install_deferred_lighting_targets
from installers.post.attach_ps5_deferred_lighting_runtime import EXPORTS as DEFERRED_LIGHTING_RUNTIME, install_deferred_lighting_runtime
from installers.sched.attach_ps5_row180_descriptor_banks import EXPORTS as ROW180_DESCRIPTOR_BANKS, install_row180_descriptor_banks
from installers.post.attach_ps5_deferred_lighting_buffers import EXPORTS as DEFERRED_LIGHTING_BUFFERS, install_deferred_lighting_buffers
from installers.sched.attach_ps5_row180_tiled_buffers import EXPORTS as ROW180_TILED_BUFFERS, install_row180_tiled_buffers
from installers.sched.attach_ps5_row180_tiled_raw_buffers import EXPORTS as ROW180_TILED_RAW_BUFFERS, install_row180_tiled_raw_buffers
from installers.sched.attach_ps5_row180_ph_g1 import EXPORTS as ROW180_PH_G1, install_row180_ph_g1
from installers.sched.attach_ps5_row180_c26 import EXPORTS as ROW180_C26, install_row180_c26
from installers.sched.attach_ps5_row180_c26_planner import EXPORTS as ROW180_C26_PLANNER, install_row180_c26_planner
from installers.sched.attach_ps5_row180_c26_readers3 import EXPORTS as ROW180_C26_READERS3, install_row180_c26_readers3
from installers.sched.attach_ps5_row180_post_weather import EXPORTS as ROW180_POST_WEATHER, install_row180_post_weather
from installers.sched.attach_ps5_row180_p2_c11_cont import EXPORTS as ROW180_P2_C11_CONT, install_row180_p2_c11_cont
from installers.sched.attach_ps5_row180_p5_shadowzcm import EXPORTS as ROW180_P5_SHADOWZCM, install_row180_p5_shadowzcm
from installers.sched.attach_ps5_row180_shadowzcm_recipes import EXPORTS as ROW180_SHADOWZCM_RECIPES, install_row180_shadowzcm_recipes
from installers.prim.attach_ps5_toolkit_ops import EXPORTS as TOOLKIT_OPS, install_toolkit_ops
from installers.sched.attach_ps5_row180_c07c08 import EXPORTS_C09 as ROW180_C09, install_row180_c09_bind
from installers.sched.attach_ps5_row180_next import EXPORTS as ROW180_NEXT, install_row180_next
from installers.sched.attach_ps5_row180_next2 import EXPORTS as ROW180_NEXT2, install_row180_next2
from installers.sched.attach_ps5_row180_recipe_effects import EXPORTS as ROW180_RECIPE_EFFECTS, install_row180_recipe_effects
from installers.sched.attach_ps5_row180_next4 import EXPORTS as ROW180_NEXT4, install_row180_next4
from installers.sched.attach_ps5_row180_passtables import EXPORTS as ROW180_PASSTABLES, install_row180_passtables, passtables_recipe_iat
from installers.sched.attach_ps5_row180_tail import (
    EXPORTS as ROW180_TAIL, install_row180_tail, preflight_publication, replace_row180_tail_unlit,
)
from installers.sched.attach_ps5_row180_hair_global_buffers import EXPORTS as ROW180_HAIR_GLOBAL_BUFFERS, install_row180_hair_global_buffers
from installers.sched.attach_ps5_row180_hair_key_banks import EXPORTS as ROW180_HAIR_KEY_BANKS, install_row180_hair_key_banks
from installers.sched.attach_ps5_row180_scaled_targets import EXPORTS as ROW180_SCALED_TARGETS, install_row180_scaled_targets
from installers.sched.attach_ps5_row180_subsurface_buffers import EXPORTS as ROW180_SUBSURFACE_BUFFERS, install_row180_subsurface_buffers
from installers.sched.attach_ps5_row181_indices import EXPORTS as ROW181_INDICES, install_row181_indices
from installers.sched.attach_ps5_row181_vertices import EXPORTS as ROW181_VERTICES, install_row181_vertices
from installers.sched.attach_ps5_row181_terrain_ped import EXPORTS as ROW181_TERRAIN_PED, install_row181_terrain_ped
from installers.sched.attach_ps5_row181_rest import EXPORTS as ROW181_REST, install_row181_rest
from installers.sched.attach_ps5_row181_grid_readback import EXPORTS as ROW181_GRID_READBACK, install_row181_grid_readback
from installers.sched.attach_ps5_row181_terrain_consumers import EXPORTS as ROW181_TERRAIN_CONSUMERS, install_row181_terrain_consumers
from installers.sched.attach_ps5_row181_river import EXPORTS as ROW181_RIVER, install_row181_river
from installers.sched.attach_ps5_row189_vfx_vbuffer import EXPORTS as ROW189_VFX_VBUFFER, install_row189_vfx_vbuffer
from installers.sched.attach_ps5_row189_rest import EXPORTS as ROW189_REST, install_row189_rest
from installers.sched.attach_ps5_row189_readers import EXPORTS as ROW189_READERS, install_row189_readers
from installers.sched.attach_ps5_row189_visibility_attachment import (
    EXPORTS as ROW189_VISIBILITY_ATTACHMENT, install_row189_visibility_attachment,
)
from installers.post.attach_ps5_deferred_graph_records import EXPORTS as DEFERRED_GRAPH_RECORDS, install_deferred_graph_records
from installers.vkcore.attach_ps5_row181_mirror import EXPORTS as ROW181_MIRROR, install_row181_mirror
from installers.sched.attach_ps5_row180_nested_subsurface import EXPORTS as ROW180_NESTED_SUBSURFACE, install_row180_nested_subsurface
from installers.sched.attach_ps5_row180_ph_g4 import EXPORTS as ROW180_PH_G4, install_row180_ph_g4
from installers.sched.attach_ps5_row180_subsurface_half_target import EXPORTS as ROW180_SUBSURFACE_HALF, install_row180_subsurface_half_target
from installers.sched.attach_ps5_row180_compute_graph import EXPORTS as ROW180_COMPUTE_GRAPH, install_row180_compute_graph
from installers.sched.attach_ps5_row180_hair_recipes import EXPORTS as ROW180_HAIR_RECIPES, install_row180_hair_recipes
from installers.sched.attach_ps5_row180_semantic_fallback import EXPORTS as ROW180_SEMANTIC_FALLBACK, install_row180_semantic_fallback
from installers.sched.attach_ps5_row180_uint16_three_lane import EXPORTS as ROW180_UINT16_THREE_LANE, install_row180_uint16_three_lane
from installers.sched.attach_ps5_row180_post_depth_mode7 import EXPORTS as ROW180_POST_DEPTH_MODE7, install_row180_post_depth_mode7
from installers.sched.attach_ps5_row180_named_scopes import EXPORTS as ROW180_NAMED_SCOPES, install_row180_named_scopes
from installers.sched.attach_ps5_row180_smh import EXPORTS as ROW180_SMH, install_row180_smh
from installers.sched.attach_ps5_row180_smh_draw_entry import EXPORTS as ROW180_SMH_DRAW, install_row180_smh_draw_entry
from installers.sched.attach_ps5_row180_hair_extent_bank import EXPORTS as ROW180_HAIR_EXTENT, install_row180_hair_extent_bank
from installers.effects.attach_ps5_row181_effects import EXPORTS as ROW181_EFFECTS, install_row181_effects
from installers.frame.attach_ps5_row181_frame_record import EXPORTS as ROW181_RECORDS, install_row181_frame_records
from installers.post.attach_ps5_row179_avg_luminance import EXPORTS as ROW179_AVG_LUMINANCE, install_row179_avg_luminance
from installers.post.attach_ps5_row179_blurred_heat import EXPORTS as ROW179_BLURRED_HEAT, install_row179_blurred_heat
from installers.sched.attach_ps5_row179_depth_of_field import EXPORTS as ROW179_DEPTH_OF_FIELD, install_row179_depth_of_field
from installers.av.attach_ps5_row179_display_context import EXPORTS as ROW179_DISPLAY_CONTEXT, install_row179_display_context
from installers.av.attach_ps5_row179_display_direct import EXPORTS as ROW179_DISPLAY_DIRECT, install_row179_display_direct
from installers.av.attach_ps5_row179_display_direct_suffix import EXPORTS as ROW179_DISPLAY_DIRECT_SUFFIX, install_row179_display_direct_suffix
from installers.post.attach_ps5_row179_lens_flares import EXPORTS as ROW179_LENS_FLARES, install_row179_lens_flares
from installers.sched.attach_ps5_row179_lens_recipes import EXPORTS as ROW179_LENS_RECIPES, install_row179_lens_recipes
from installers.post.attach_ps5_row179_luminance_pyramid import EXPORTS as ROW179_LUMINANCE_PYRAMID, install_row179_luminance_pyramid
from installers.post.attach_ps5_row179_luminance_resources import EXPORTS as ROW179_LUMINANCE_RESOURCES, install_row179_luminance_resources
from installers.frame.attach_ps5_nested_display_attachments import EXPORTS as NESTED_DISPLAY_ATTACHMENTS, install_nested_display_attachments
from installers.frame.attach_ps5_nested_display_buffers import EXPORTS as NESTED_DISPLAY_BUFFERS, install_nested_display_buffers
from installers.frame.attach_ps5_nested_display_dimensions import EXPORTS as NESTED_DISPLAY_DIMENSIONS, install_nested_display_dimensions
from installers.frame.attach_ps5_nested_display_grid_buffers import EXPORTS as NESTED_DISPLAY_GRID_BUFFERS, install_nested_display_grid_buffers
from installers.post.attach_ps5_row179_post_effects import EXPORTS as ROW179_POST_EFFECTS, install_row179_post_effects
from installers.sched.attach_ps5_skin_flush import EXPORTS as SKIN_FLUSH, install_skin_flush
from installers.post.attach_ps5_row179_postfx_history import EXPORTS as ROW179_POSTFX_HISTORY, install_row179_postfx_history
from installers.post.attach_ps5_row179_sweep import GROUP_EXPORTS as ROW179_SWEEP_EXPORTS, install_row179_sweep
from installers.post.attach_ps5_row179_taa import EXPORTS as ROW179_TAA, install_row179_taa
from installers.sched.attach_ps5_row188_189 import EXPORTS as ROW188_189, _Thunk, install_row188_189
from installers.sched import attach_ps5_scheduler_mode as scheduler_mode
from installers.sched.attach_ps5_row189_resources import EXPORTS as ROW189_RESOURCES, install_row189_resources
from installers.effects.attach_ps5_trail_geometry import EXPORTS as TRAIL_GEOMETRY, install_trail_intersect_geometry
from installers.post.attach_ps5_regular_decoration import install_regular_decoration_frontiers
from installers.frame.attach_ps5_regular_decoration_mode import EXPORTS as DECORATION_MODE, install_regular_decoration_mode
from installers.post.attach_ps5_transient_b2_b5 import EXPORTS as TRANSIENT_B2_B5, install_transient_b2_b5
from installers.post.attach_ps5_transient_postfx import EXPORTS as TRANSIENT_POSTFX, install_transient_postfx
# Primitive owners (target/integ-prim-report.md). Install order matters; see below.
from installers.prim.attach_ps5_prim_viewlists import EXPORTS as PRIM_VIEWLISTS, install_prim_viewlists
from installers.ui.attach_ps5_ui_shader_fuse import EXPORTS as UI_SHADER_FUSE, install_ui_shader_fuse
from installers.prim.attach_ps5_prim_textureview import EXPORTS as PRIM_TEXTUREVIEW, install_prim_textureview
from installers.prim.attach_ps5_prim_typedgrid import EXPORTS as PRIM_TYPEDGRID, install_prim_typedgrid
from installers.prim.attach_ps5_prim_rawview import EXPORTS as PRIM_RAWVIEW, install_prim_rawview
from installers.prim.attach_ps5_prim_bindreaders import EXPORTS as PRIM_BINDREADERS, install_prim_bindreaders
from installers.prim.attach_ps5_reader_chokes import EXPORTS as READER_CHOKES, install_reader_chokes
from installers.prim.attach_ps5_reader_depth_arm import EXPORTS as READER_DEPTH_ARM, install_reader_depth_arm
from installers.prim.attach_ps5_reader_deferred import EXPORTS as READER_DEFERRED, install_reader_deferred
from installers.sched.attach_ps5_row181_terrain_copy import EXPORTS as TERRAIN_COPY, install_row181_terrain_copy
from installers.sched.attach_ps5_row181_terrain_compute import EXPORTS as TERRAIN_COMPUTE, install_row181_terrain_compute
from installers.sched.attach_ps5_color_picker import EXPORTS as COLOR_PICKER, install_color_picker
from installers.prim.attach_ps5_reader_draws import EXPORTS as READER_DRAWS, install_reader_draws
from installers.prim.attach_ps5_state_registry import SAMPLER_OBSERVER_EXPORTS, SAMPLER_OWNER_EXPORTS, install_sampler_owner
from installers.prim.attach_ps5_terrain_cpu_binds import EXPORTS as TERRAIN_CPU_BINDS, install_terrain_cpu_binds
from installers.sched.attach_ps5_weathering_tiled_draw import EXPORTS as WEATHERING_TILED_DRAW, install_weathering_tiled_draw
from installers.prim.attach_ps5_menu_emitters import EXPORTS as MENU_EMITTERS, install_menu_emitters
from installers.prim.attach_ps5_state_flush import EXPORTS as STATE_FLUSH, install_state_flush
from installers.frame.attach_ps5_agc_cells import install_agc_cells
from installers.frame.attach_ps5_sync_primitives import EXPORTS as SYNC_PRIMS, install_sync_primitives
from installers.frame.attach_ps5_third_finish import install_third_finish
from installers.post.attach_ps5_ambient_compute import EXPORTS as AMBIENT_COMPUTE, install_ambient_compute
from installers.rt.attach_ps5_scene_retire import EXPORTS as SCENE_RETIRE, install_scene_retire
from installers.sched.attach_ps5_postgroup import EXPORTS as POSTGROUP, install_postgroup
from installers.sched.attach_ps5_postgroup_sites import EXPORTS as POSTGROUP_SITES, install_postgroup_sites
from installers.sched.attach_ps5_postgroup_map import EXPORTS as POSTGROUP_MAP, install_postgroup_map
from installers.sched.attach_ps5_postgroup_p6_rows import EXPORTS as POSTGROUP_P6, install_postgroup_p6_rows
from installers.prim.attach_ps5_prim_keyedtarget import EXPORTS as PRIM_KEYEDTARGET, install_prim_keyedtarget
from installers.prim.attach_ps5_prim_keyedextra import EXPORTS as PRIM_KEYEDEXTRA, install_prim_keyedextra
from installers.prim.attach_ps5_prim_keyedroot import EXPORTS as PRIM_KEYEDROOT, install_prim_keyedroot
from installers.prim.attach_ps5_prim_texfamily import EXPORTS as PRIM_TEXFAMILY, install_prim_texfamily
from installers.sched.attach_ps5_row180_c06c09 import install_row180_c06c09
from installers.sched.attach_ps5_row180_c06c09_readers import install_row180_c06c09_readers
from installers.sched.attach_ps5_row180_c08_readers import install_row180_c08_readers
from installers.sched.attach_ps5_row180_c08_triple import EXPORTS as ROW180_C08_TRIPLE, install_row180_c08_triple
from installers.sched.attach_ps5_row180_c08_post import EXPORTS as ROW180_C08_POST, install_row180_c08_post
from installers.sched.attach_ps5_row180_c08_lanes import EXPORTS as ROW180_C08_LANES, install_row180_c08_lanes
from installers.ui.attach_ps5_ui_texture import EXPORTS as UI_TEXTURE, install_ui_texture
from installers.prim.attach_ps5_prim_misc import (
    COUNT_STORE_EXPORT, ROW189_SHELL_WRITE_EXPORT, EXPORTS as PRIM_MISC, install_prim_misc,
)
from installers.prim.attach_ps5_seeded_uniform import EXPORTS as SEEDED_UNIFORM, install_seeded_uniform
from installers.prim.attach_ps5_seeded_uniform_guards import install_seeded_uniform_guards
from installers.prim.attach_ps5_grid_roots import EXPORTS as GRID_ROOTS, install_grid_roots
from installers.prim.attach_ps5_rawview_pool import EXPORTS as RAWVIEW_POOL, install_rawview_pool
from installers.prim.attach_ps5_prim_poolviews import EXPORTS as PRIM_POOLVIEWS, install_prim_poolviews
from installers.prim.attach_ps5_accel_pointer_slot import EXPORTS as ACCEL_POINTER_SLOT, install_accel_pointer_slot
from installers.prim.attach_ps5_water_readback import (
    RECEIPT_EXPORTS as WATER_READBACK, PRODUCER_EXPORTS as WATER_PRODUCER, install_water_readback,
)
from installers.prim.attach_ps5_ctx_interface import EXPORTS as CTX_INTERFACE, install_ctx_interface
from installers.prim.attach_ps5_default_readers import EXPORTS as DEFAULT_READERS, install_default_readers
from installers.prim.attach_ps5_prim_agcdirect import EXPORTS as PRIM_AGCDIRECT, install_prim_agcdirect
from installers.abi.attach_ps5_crenderer_init import EXPORTS as CRENDERER_INIT, install_crenderer_init
from installers.frame.attach_ps5_frame_completion import EXPORTS as FRAME_COMPLETION, install_frame_completion
from installers.frame.attach_ps5_cmd_recorders import EXPORTS as CMD_RECORDERS, install_cmd_recorders
# Available to fixtures; not added to names or run in the retail attach.
from installers.frame.attach_ps5_lane_tickets import install_lane_tickets
from installers.ui.attach_ps5_prim_menugaps import install_ordered_viewport_guard
from installers.ui.attach_ps5_ui_context import BASE_EXPORTS as UI_CONTEXT, CHILD_BEGIN, CHILD_VIEWPORT, END_DRAW, install_ui_context
from installers.ui.attach_ps5_ui_batches import verify_ui_batch_windows
from installers.ui.attach_ps5_sf_publish import install_sf_publish
from installers.ui.attach_ps5_sf_material import SF_CHILD_MATERIAL, install_sf_material
from installers.ui.attach_ps5_sf_surface_fill import SF_SURFACE_FILL, install_sf_surface_fill
from installers.ui.attach_ps5_ui_cache_publish import EXPORT as UI_CACHE_PUBLISH_EXPORT, install_ui_cache_publish
from installers.ui.attach_ps5_sf_hal_init import EXPORT as SF_HAL_INIT_EXPORT, install_sf_hal_init
from installers.ui.attach_ps5_sf_hal_draw import EXPORTS as SF_HAL_DRAW_EXPORTS, install_sf_hal_draw
from installers.post.attach_ps5_transient_transition import (
    A9_AA_EXPORTS as TRANSIENT_A9_AA,
    EXPORTS as TRANSIENT_TRANSITION,
    install_transient_a9_aa,
    install_transient_transition,
)


ANYPS5_REVISION = "184c5100c16702818cf09639a47ff1b17024943a"
EXPECTED_PE = "f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4"
START = pe_sym("call_sceKernelReserveVirtualRange_655b019")
CONTINUE = pe_sym("startup_arena_continue_with_host_backing")
APP_PARAMETER_CALL = pe_sym("call_sceAppContentAppParamGetInt_6f65b18")
APP_PARAMETER_TRAMPOLINE = CONTINUE - 6
DISPLAY_PROBE = pe_sym("ArenaDisplayProbe")
DISPLAY_CONTINUE = pe_sym("display_probe_enumerate_engine_modes")
DISPLAY_CLOSE = pe_sym("ArenaDisplayClose")
DISPLAY_RESTORE_GUARD = pe_sym("ArenaDisplayRestoreGuard")
DISPLAY_EPILOGUE = pe_sym("ArenaDisplayEpilogue")
RENDERER_POOL_ALLOCATE = pe_sym("renderer_begin_selected_pool_allocation")
RENDERER_POOL_CONTINUE = pe_sym("reference___stack_chk_guard_3e0fbc0")
LEGACY_TRANSIENT_PLANNER = pe_sym("PlanAndMapTransientRendererResources")
DEVICE_STAGE_CALL = pe_sym("renderer_call_agc_device_setup")
DEVICE_STAGE_CONFIG = pe_sym("RendererStartupConfig")
DEVICE_STAGE_CONFIG_COPY = pe_sym("ArenaDeviceStageConfigCopy")
RENDERER_OWNER_CALL = pe_sym("ArenaRendererOwnerCall")
RENDERER_INITIALIZER = pe_sym("RendererInitialize_Candidate")
POST_DEVICE_RESERVE = DEVICE_STAGE_CALL + 11
POST_DEVICE_DESCRIPTOR = pe_sym("renderer_read_legacy_descriptor_index")
POST_DEVICE_SHADER_PAIR = pe_sym("renderer_call_first_shader_associated_constructor")
POST_DEVICE_STATE_DEFAULTS = pe_sym("BeginRendererStartupStateDefaults")
POST_DEVICE_STENCIL_DEFAULTS = pe_sym("begin_first_stencil_enabled_startup_recipe")
POST_DEVICE_SAMPLER_DEFAULT = pe_sym("startup_sampler_boundary_after_fixed_state_publication")
CPU_DEFAULTS = pe_sym("renderer_begin_cpu_defaults_candidate")
CPU_DEFAULTS_SUFFIX = pe_sym("ArenaCpuDefaultsSuffix")
AMPR_STAGE = pe_sym("renderer_check_ampr_owner")
AMPR_OWNER_CALL = pe_sym("original_ampr_setup_before_native_import_bridge")
AMPR_STATUS = pe_sym("check_real_native_ampr_owner_result")
POST_AMPR_DEFAULT_CACHE = pe_sym("streaming_stage_success_continuation")
POST_AMPR_CAMERA_OWNER = pe_sym("renderer_call_create_initial_context_objects")
CAMERA_ALLOCATOR_CALL = pe_sym("ArenaCameraAllocatorCall")
CAMERA_ALLOCATOR_THUNK = pe_sym("ArenaCameraAllocatorThunk")
CAMERA_CALLBACK_TAIL_THUNK = pe_sym("ArenaCameraCallbackTailThunk")
CAMERA_CALLBACK_RETURN = pe_sym("publish_startup_camera_slot_0")
CAMERA_SLOT_STRIDE = 0x24D
CAMERA_CONSTANTS = pe_sym("guard_camera_trailing_record_after_six_publications")
CAMERA_GUARD_STORE = pe_sym("mark_startup_camera_slots_initialized")
TEXT_OWNER = POST_AMPR_CAMERA_OWNER + 5
TEXT_THUNK = pe_sym("ArenaTextThunk")
ATLAS_CALL = pe_sym("create_texture_from_startup_atlas_pixels")
ATLAS_THUNK = pe_sym("ArenaAtlasThunk")
FONT_TEXTURE_THUNK = pe_sym("ArenaFontTextureThunk")
FONT_TECHNIQUE_THUNK = pe_sym("ArenaFontTechniqueThunk")
FONT_PUBLICATION_THUNK = pe_sym("ArenaFontPublicationThunk")
INITIALIZER_TAIL = pe_sym("renderer_begin_tail_allocator_selection")
NESTED_TAIL_OWNER = pe_sym("begin_allocate_nested_renderer_tail_owner")
APP_THUNK = pe_sym("ArenaAppThunk")
OUTER_OWNER_THUNK = pe_sym("ArenaOuterOwnerThunk")
APP_COMMAND_BANK = pe_sym("CheckAppAprBank")
APP_COMMAND_BANK_CONTINUE = pe_sym("ResumeAppSetupAfterNativeArchiveBank")
ARCHIVE_DEVICE = pe_sym("AppAprArchiveDevice")
ARCHIVE_BACKING = pe_sym("RequestFirstAppAprStreamingSlab")
ARCHIVE_BACKING_CONTINUE = pe_sym("ArenaArchiveBackingContinue")
FXDB_STREAM_SIZE = pe_sym("CaptureLiveMountedFxdbLogicalSize")
FXDB_BUFFERED_READ = pe_sym("HandOffLiveMountedFxdbReadResult")
FXDB_SIZE_THUNK = pe_sym("ArenaFxdbSizeThunk")
FXDB_READ_THUNK = pe_sym("ArenaFxdbReadThunk")
IM_STARTUP_THUNK = pe_sym("ArenaImStartupThunk")
DEFAULT_TEXTURE_THUNK = pe_sym("ArenaDefaultTextureThunk")
AUXILIARY_INPUTS = pe_sym("ArenaAuxiliaryInputs")
# The aggregate console allocation has no native binding. Independently guard
# its verified readers so no alternate caller can consume the unpublished index.
LEGACY_AGGREGATE_READERS = (
    (pe_sym("indirect_compute_read_first_aggregate_scalar"), bytes.fromhex("8b0df394060d")),
    (pe_sym("indirect_compute_read_second_aggregate_scalar"), bytes.fromhex("8b05e393060d")),
    (pe_sym("scheduled_compute_item_read_fallback_aggregate_index"), bytes.fromhex("8b156d29ee0b")),
)
LEGACY_AGGREGATE_WORK = (
    (pe_sym("RecordDoubleBufferedAggregateComputeBatch"), bytes.fromhex("554889e5")),
    # InstanceCulling: keep the original owner+0x196 zero-count return at
    # ELF 024A044F..024A05C7. Trap only the nonempty fallthrough, before TLS,
    # work-list reservations, or any aggregate allocation reads.
    (pe_sym("scheduledCullingNonemptyFrontier"), bytes.fromhex("48833d6398f40700")),
)
DEVICE_STAGE_TRAMPOLINE = DISPLAY_CONTINUE - 17
SYSTEM_EVENT_PUMP = pe_sym("PumpRetailSystemServiceEvents")
SYSTEM_EVENT_PROLOGUE = "554889e54157"
ORIGINAL = bytes.fromhex(
    "e8c2b9a00285c07402cd41e8d7b9a0024c8d4dd8ba00004001b9000001004889c6"
    "41b80b00000031ffe8a9b9a00285c07402cd414c8b45d8488d7de0be00004001"
    "41b900000100ba02000000b910004000e8a1b9a00285c07402cd41"
)


def align_up(value, alignment):
    return (value + alignment - 1) & -alignment


def attach(data, *, observe_txd_descriptors=False, observe_map_stream=False,
           arm_c11_aliases=False, arm_c26=False, arm_p2_c11_cont=False, arm_p5_shadowzcm=False, arm_input=True,
           arm_heap_slab=True, arm_startup_arena=False, arm_tiled_bounds=True, stock_pe_sha256=EXPECTED_PE):
    actual = hashlib.sha256(data).hexdigest()
    if actual != stock_pe_sha256:
        raise ValueError(f"Stock PE SHA-256 {actual} != expected {stock_pe_sha256} (AnyPS5 {ANYPS5_REVISION})")
    # Unpatched image: the relocated-call pass below checks original call sites against it.
    stock_image = bytes(data)

    pe, = struct.unpack_from("<I", data, 0x3C)
    header = pe + 24
    count, = struct.unpack_from("<H", data, pe + 6)
    optional_size, = struct.unpack_from("<H", data, pe + 20)
    section_align, file_align = struct.unpack_from("<II", data, header + 32)
    sections = header + optional_size
    section_end = sections + count * 40
    section_info = [
        struct.unpack_from("<IIII", data, offset + 8)
        for offset in range(sections, section_end, 40)
    ]

    def file_offset(rva, size):
        for _, va, raw_size, raw in section_info:
            if va <= rva and rva + size <= va + raw_size:
                return raw + rva - va
        raise ValueError(f"No file-backed section for {rva:#x}")

    def read_instructions(rva, size):
        at = file_offset(rva, size)
        return bytes(data[at:at + size])

    def replace_instructions(start, end, expected_digest, code):
        size = end - start
        at = file_offset(start, size)
        if hashlib.sha256(data[at:at + size]).hexdigest() != expected_digest:
            raise ValueError(f"Unexpected instructions at PE RVA {start:#x}")
        if len(code) > size:
            raise ValueError(f"Replacement exceeds the span at PE RVA {start:#x}")
        data[at:at + size] = code.ljust(size, b"\x90")

    if section_end + 80 > min(raw for _, _, size, raw in section_info if size):
        raise ValueError("No space for the new section headers")
    if any(data[section_end:section_end + 80]):
        raise ValueError("The new section headers would overwrite existing bytes")
    old_dir = header + 112 + 8
    imports, imports_size = struct.unpack_from("<II", data, old_dir)
    at = file_offset(imports, imports_size)
    old_descriptors = data[at:at + imports_size - 20]
    if not old_descriptors or data[at + imports_size - 20:at + imports_size] != bytes(20):
        raise ValueError("Unexpected import directory")

    va = align_up(max(addr + max(virt, size) for virt, addr, size, _ in section_info), section_align)
    raw = align_up(len(data), file_align)
    descriptors_size = len(old_descriptors) + 40
    lookup = align_up(descriptors_size, 8)
    row179_sweep_groups = (
        "heat_haze", "main_postfx", "blurred_edges", "telescopic_sight", "display", "job_footage",
    )
    row180_effect_groups = ("sss_depth", "alpha_resolve", "deferred_lighting")
    names = (
        b"skylinevice_startup_arena_backing",
        b"skylinevice_read_app_parameter",
        b"skylinevice_query_startup_display",
        b"skylinevice_initialize_renderer_pool",
        b"skylinevice_initialize_device_stage",
        b"skylinevice_pump_startup_output",
        b"skylinevice_reserve_post_device_ranges",
        b"skylinevice_publish_default_clear_recipes",
        b"skylinevice_lower_cpu_defaults",
        b"skylinevice_initialize_streaming_memory",
        b"skylinevice_publish_depth_only_defaults",
        b"skylinevice_publish_startup_fixed_defaults",
        b"skylinevice_publish_startup_sampler_and_blend",
        b"skylinevice_publish_clear_configurations",
        b"skylinevice_prepare_startup_camera",
        b"skylinevice_finish_startup_camera_slot",
        b"skylinevice_publish_camera_constants",
        b"skylinevice_publish_startup_text",
        b"skylinevice_upload_startup_font_atlas",
        b"skylinevice_finish_startup_font",
        b"skylinevice_publish_startup_font",
        b"skylinevice_initialize_frame_timer",
        b"skylinevice_initialize_archive_bank",
        b"skylinevice_publish_archive_backing",
        b"skylinevice_capture_effect_stream",
        b"skylinevice_decode_startup_effect_stream",
        b"skylinevice_publish_effect_semantics",
        b"skylinevice_publish_im_startup",
        b"skylinevice_prepare_auxiliary_inputs",
        b"skylinevice_publish_default_texture",
        b"skylinevice_select_auxiliary_samples",
        b"skylinevice_publish_default_tail",
        b"skylinevice_publish_early_im",
        b"skylinevice_create_post_default_roots",
        b"skylinevice_finish_post_default_context",
        b"skylinevice_app_primary_extent",
        b"skylinevice_app_ratio_axis",
        b"skylinevice_app_retain_mode",
        b"skylinevice_app_sdr_policy",
        b"skylinevice_validate_app_listeners",
        b"skylinevice_begin_startup_frame",
        b"skylinevice_validate_frame_scheduler",
        b"skylinevice_publish_frame_constants",
        b"skylinevice_bind_startup_frame_roots",
        b"skylinevice_prepare_startup_primary",
        b"skylinevice_select_post_primary_camera",
        b"skylinevice_activate_post_primary_camera",
        b"skylinevice_apply_post_camera_defaults",
        b"skylinevice_set_first_frame_mode",
        b"skylinevice_finish_and_present_first_frame",
        b"skylinevice_bind_post_present_im",
        b"skylinevice_register_post_semaphore_colors",
        b"skylinevice_bind_startup_unlit_draw",
        b"skylinevice_publish_startup_record_samplers",
        b"skylinevice_prewarm_startup_format_pair",
        b"skylinevice_create_startup_scene_color",
        b"skylinevice_create_startup_scene_target",
        b"skylinevice_create_startup_scene_mips",
        b"skylinevice_create_startup_scene_attachment",
        b"skylinevice_create_startup_scene_dimensions",
        b"skylinevice_create_startup_scene_rw_mips",
        b"skylinevice_create_startup_scene_storage",
        b"skylinevice_create_startup_scene_depth_aliases",
        b"skylinevice_prepare_regular_target",
        b"skylinevice_bind_regular_anim_img_filter",
        b"skylinevice_bind_regular_footage",
        b"skylinevice_reserve_regular_context",
        b"skylinevice_attach_regular_context",
        b"skylinevice_detach_regular_context",
        b"skylinevice_flush_scheduler_handoff",
        b"skylinevice_read_mounted_startup_effect",
        b"skylinevice_begin_regular_frame",
        b"skylinevice_set_regular_frame_mode",
        b"skylinevice_record_regular_attachments",
        b"skylinevice_regular_attachment_state",
        b"skylinevice_record_regular_ui_prepass",
        b"skylinevice_prepare_regular_ui_output",
        b"skylinevice_restore_regular_ui_attachments",
        b"skylinevice_compose_regular_ui",
        b"skylinevice_set_regular_finish_mode",
        b"skylinevice_finish_and_present_regular_frame",
        b"skylinevice_bind_startup_bink",
        b"skylinevice_prepare_startup_bink_views",
        b"skylinevice_startup_bink_native_owner",
        b"skylinevice_prepare_bink_script_effect",
        b"skylinevice_prepare_job_im",
        b"skylinevice_job_im_is_native",
        b"skylinevice_prepare_startup_slot_buffer",
        b"skylinevice_startup_slot_buffer_is_native",
        b"skylinevice_publish_startup_curve",
        b"skylinevice_release_startup_curves",
        b"skylinevice_startup_curve_ready_mask",
        b"skylinevice_load_full_effect_member",
        b"skylinevice_prepare_startup_postfx_aces",
        b"skylinevice_startup_postfx_aces_requires_native_compute",
        b"skylinevice_retire_startup_postfx_aces",
        b"skylinevice_prepare_scene_default_colors",
        b"skylinevice_scene_default_colors_ready",
        b"skylinevice_retire_scene_default_colors",
        b"skylinevice_retire_archive_backing",
        b"skylinevice_prepare_full_rotating_buffer",
        b"skylinevice_full_rotating_buffer_shell",
        b"skylinevice_retire_full_rotating_buffer",
        b"skylinevice_prepare_full_fxdb_standard_rdp",
        b"skylinevice_publish_full_fxdb_standard_rdp_semantics",
        b"skylinevice_full_fxdb_standard_rdp_native",
        b"skylinevice_publish_post_rdp_semantics",
        b"skylinevice_prepare_startup_meshlet_tessellation",
        b"skylinevice_prepare_startup_meshlet_culling",
        b"skylinevice_prepare_startup_visibility_buffer",
        b"skylinevice_startup_visibility_buffer_native",
        b"skylinevice_lookup_full_startup_semantic",
        b"skylinevice_create_startup_meshlet_resources",
        b"skylinevice_release_startup_meshlet_resources",
        b"skylinevice_startup_meshlet_resource_mask",
        b"skylinevice_startup_preset_row",
        b"skylinevice_startup_preset_name",
        b"skylinevice_startup_presets_clear",
        b"skylinevice_prepare_full_im_views",
        b"skylinevice_full_im_views_native",
        b"skylinevice_prepare_startup_txd_im_recipe",
        b"skylinevice_startup_resource_arena_backing",
        b"skylinevice_release_startup_resource_arena_backing",
        b"skylinevice_prepare_startup_map_effects",
        b"skylinevice_prepare_startup_map_states",
        b"skylinevice_prepare_startup_map_warmup",
        b"skylinevice_prepare_startup_map_fow",
        b"skylinevice_prepare_startup_map_fow_recipes",
        b"skylinevice_prepare_startup_map_bank",
        b"skylinevice_startup_map_bank_ready_mask",
        b"skylinevice_startup_map_fow_native",
        b"skylinevice_prepare_startup_map_diagnostic",
        b"skylinevice_prepare_startup_claim_uimap",
        b"skylinevice_prepare_claim_uimap_states",
        b"skylinevice_prepare_claim_uimap_recipes",
        b"skylinevice_startup_claim_uimap_native",
        b"skylinevice_full_zero_constant_semantic",
        b"skylinevice_prepare_full_zero_constant",
        b"skylinevice_full_zero_constant_native",
        b"skylinevice_retire_full_zero_constant",
        b"skylinevice_publish_regular_context_constants",
        b"skylinevice_prepare_startup_texture_compression",
        b"skylinevice_startup_texture_compression_native",
        b"skylinevice_begin_startup_header_reads",
        b"skylinevice_append_startup_header_read",
        b"skylinevice_finish_startup_header_reads",
        b"skylinevice_begin_startup_mount_payloads",
        b"skylinevice_append_startup_mount_payload",
        b"skylinevice_finish_startup_mount_payloads",
        b"skylinevice_startup_mount_payload_device",
        b"skylinevice_begin_startup_stream_scratch",
        b"skylinevice_alloc_startup_stream_scratch",
        b"skylinevice_release_startup_stream_scratch",
        b"skylinevice_finish_startup_stream_scratch",
        b"skylinevice_startup_scratch_stage_seven",
        b"skylinevice_startup_scratch_promote_small_row",
        b"skylinevice_prepare_startup_qr_effect",
        b"skylinevice_startup_qr_effect_native",
        b"skylinevice_prepare_startup_qr_data",
        b"skylinevice_prepare_startup_qr_target",
        b"skylinevice_link_startup_qr_dictionary",
        b"skylinevice_publish_startup_qr_dictionary",
        b"skylinevice_promote_startup_qr_dictionary",
        b"skylinevice_retire_startup_qr_dictionary",
        b"skylinevice_prepare_startup_blur_effect",
        b"skylinevice_startup_blur_effect_native",
        b"skylinevice_prepare_startup_blur_color",
        b"skylinevice_prepare_startup_blur_recipes",
        b"skylinevice_startup_blur_recipes_native",
        b"skylinevice_prepare_startup_blur_buffers",
        b"skylinevice_retire_startup_blur_buffers",
        b"skylinevice_retire_startup_blur_effect",
        b"skylinevice_startup_blur_buffers_native",
        b"skylinevice_prepare_startup_job_blob",
        b"skylinevice_retire_startup_job_blob",
        b"skylinevice_startup_job_blob_native",
        b"skylinevice_prepare_startup_postfx_lut",
        b"skylinevice_prepare_postfx_lut_colors",
        b"skylinevice_prepare_postfx_lut_graphics",
        b"skylinevice_prepare_postfx_lut_bake",
        b"skylinevice_retire_postfx_lut_bake",
        b"skylinevice_retire_postfx_lut_configs",
        b"skylinevice_retire_startup_postfx_lut",
        b"skylinevice_startup_postfx_lut_native",
        b"skylinevice_prepare_startup_lod_lights_effect",
        b"skylinevice_prepare_startup_lod_lights_configs",
        b"skylinevice_prepare_startup_distant_objects",
        b"skylinevice_prepare_distant_objects_raster",
        b"skylinevice_prepare_distant_objects_recipes",
        b"skylinevice_prepare_distant_horizon_recipes",
        b"skylinevice_prepare_startup_lod_buffer",
        b"skylinevice_retire_startup_lod_buffers",
        b"skylinevice_startup_lod_buffer_mask",
        b"skylinevice_prepare_startup_lod_marker",
        b"skylinevice_retire_startup_lod_markers",
        b"skylinevice_startup_lod_marker_mask",
        b"skylinevice_prepare_startup_deadeye_targets",
        b"skylinevice_startup_deadeye_targets_native",
        b"skylinevice_prepare_startup_weathering",
        b"skylinevice_prepare_weathering_volume",
        b"skylinevice_startup_weathering_native",
        b"skylinevice_retire_startup_weathering",
        b"skylinevice_prepare_job_footage",
        b"skylinevice_probe_job_footage",
        b"skylinevice_retire_job_footage",
        b"skylinevice_prepare_startup_local_exposure",
        b"skylinevice_configure_startup_local_exposure",
        b"skylinevice_prepare_startup_local_exposure_grid",
        b"skylinevice_prepare_startup_local_exposure_luminance",
        b"skylinevice_startup_local_exposure_image_status",
        b"skylinevice_retire_startup_local_exposure_images",
        b"skylinevice_retire_startup_local_exposure",
        b"skylinevice_startup_local_exposure_owns_declaration",
        b"skylinevice_publish_ordered_ui_viewport",
        *UI_CONTEXT,
        b"skylinevice_prepare_startup_type1_im",
        b"skylinevice_startup_type1_im_native",
        b"skylinevice_prepare_startup_trail_intersect_warmup",
        b"skylinevice_prepare_startup_bilateral_grid",
        b"skylinevice_retire_startup_bilateral_grid",
        b"skylinevice_startup_bilateral_grid_native",
        b"skylinevice_prepare_startup_turbulent_displace",
        b"skylinevice_prepare_startup_turbulent_buffer",
        b"skylinevice_prepare_startup_turbulent_recipes",
        b"skylinevice_retire_startup_turbulent_displace",
        b"skylinevice_startup_turbulent_requires_native_draw",
        b"skylinevice_prepare_startup_decoration_effect",
        b"skylinevice_retire_startup_decoration_effect",
        b"skylinevice_startup_decoration_effect_active",
        b"skylinevice_prepare_startup_decoration_configs",
        b"skylinevice_decoration_deferred_providers",
        b"skylinevice_retire_startup_decoration_configs",
        b"skylinevice_prepare_decoration_constants",
        b"skylinevice_prepare_decoration_colors",
        b"skylinevice_prepare_decoration_depth",
        b"skylinevice_decoration_resources_owner",
        b"skylinevice_retire_decoration_resources",
        b"skylinevice_begin_startup_scratch_exchange",
        b"skylinevice_finish_startup_scratch_exchange",
        b"skylinevice_startup_resource_staging",
        b"skylinevice_begin_startup_txd_views",
        b"skylinevice_finish_startup_txd_views",
        b"skylinevice_check_startup_txd_backing",
        b"skylinevice_create_startup_txd_view",
        TXD_VIEW_EDGE,
        TXD_SCATTER,
    ) + (
        ROW179_TAA + ROW179_POST_EFFECTS + ROW179_DEPTH_OF_FIELD + ROW179_BLURRED_HEAT + SKIN_FLUSH
        + ROW179_POSTFX_HISTORY + ROW179_DISPLAY_DIRECT + ROW179_DISPLAY_DIRECT_SUFFIX
        + ROW179_DISPLAY_CONTEXT + ROW179_LENS_FLARES + TRAIL_GEOMETRY
        + ROW179_LENS_RECIPES
        + tuple(name for group in row179_sweep_groups for name in ROW179_SWEEP_EXPORTS[group]
                if name not in ROW179_POST_EFFECTS)
        + NESTED_DISPLAY_DIMENSIONS + NESTED_DISPLAY_BUFFERS + NESTED_DISPLAY_GRID_BUFFERS
        + ROW179_AVG_LUMINANCE
        + NESTED_DISPLAY_ATTACHMENTS + ROW179_LUMINANCE_PYRAMID + ROW179_LUMINANCE_RESOURCES
        + ROW180_DEFAULT_BUFFER + ROW180_BINNING + ROW180_BVH + ROW180_BVH_MARKERS + ROW180_GEOMETRY
        + ROW180_MODE2_BUFFERS + ROW180_SYNTHESIZED_BUFFERS + ROW180_PED_METADATA + ROW180_ARENA_CONSUMERS
        + MODE2_GEOMETRY + GEOMETRY_ROTATION + ROW180_STRIDE_TWO + DEPTH_PYRAMID_COMPANION
        + ROW180_PED_SAMPLERS + ROW180_PED_SAMPLER_READERS + ROW180_RENDER_FAMILY + ROW180_ROTATING_BANKS
        + ROW180_LATE_EFFECTS + ROW180_LATE_IM + ROW180_INTERN_ALT + ROW180_NEXT4 + ROW180_VEHICLE_EFFECTS + ROW180_ROPE + INDIRECT_LIGHTING
        + tuple(name for group in row180_effect_groups for name in ROW180_EFFECT_EXPORTS[group])
        + DEFERRED_FRAME_TARGETS + DEFERRED_CPU_RECIPES + DEFERRED_TILED + DEFERRED_TILED_CPU
        + (DEFERRED_TILED_BOUNDS if arm_tiled_bounds else ())
        + DEFERRED_GRAPH_RECORDS + ROW180_COMPLETION + DEFERRED_GBUFFER_FILL + DEFERRED_LIGHTING_TARGETS
        + DEFERRED_LIGHTING_RUNTIME + ROW180_DESCRIPTOR_BANKS + DEFERRED_LIGHTING_BUFFERS
        + ROW180_TILED_BUFFERS + ROW180_TILED_RAW_BUFFERS + ROW180_PH_G1 + ROW180_SCALED_TARGETS
        + ROW180_HAIR_GLOBAL_BUFFERS + ROW180_HAIR_KEY_BANKS
        + ROW180_SUBSURFACE_BUFFERS + ROW181_INDICES + ROW181_VERTICES + ROW181_TERRAIN_PED + ROW181_REST + ROW181_GRID_READBACK + ROW181_TERRAIN_CONSUMERS + ROW181_RIVER
        + ROW189_VFX_VBUFFER + ROW189_VISIBILITY_ATTACHMENT + ROW189_REST + ROW189_READERS
        + ROW180_NESTED_SUBSURFACE + ROW180_PH_G4 + ROW180_SUBSURFACE_HALF + ROW180_PH_G3 + ROW180_PH_G5 + ROW180_PH_G2 + ROW180_TAILB + ROW180_BB_READERS
        + ROW180_COMPUTE_GRAPH + ROW180_HAIR_RECIPES
        + ROW180_SEMANTIC_FALLBACK + ROW180_UINT16_THREE_LANE
        + ROW180_POST_DEPTH_MODE7
        + ROW180_NAMED_SCOPES + ROW180_SMH + ROW180_SMH_DRAW + ROW180_HAIR_EXTENT
        + ROW181_MIRROR + ROW181_EFFECTS + ROW181_RECORDS + ROW188_189 + ROW189_RESOURCES
        + TRANSIENT_TRANSITION + ROW252_PLACEMENT + TRANSIENT_A9_AA + TRANSIENT_B2_B5 + TRANSIENT_POSTFX + DECORATION_MODE
        # Primitive owners: appended last so earlier IAT ordinals are unchanged.
        + PRIM_VIEWLISTS + UI_SHADER_FUSE + PRIM_TEXTUREVIEW + PRIM_TYPEDGRID + PRIM_RAWVIEW + PRIM_KEYEDTARGET + PRIM_KEYEDEXTRA + PRIM_KEYEDROOT + POSTGROUP
        + PRIM_TEXFAMILY + UI_TEXTURE + PRIM_MISC + RAWVIEW_POOL + PRIM_POOLVIEWS + PRIM_AGCDIRECT + ROW180_GPU_SCRATCH + DEFAULT_READERS + CRENDERER_INIT
        + FRAME_COMPLETION + CMD_RECORDERS + ROW180_TAIL_A + ROW180_C26 + ROW180_C26_PLANNER + ROW180_C09 + ROW180_NEXT + ROW180_NEXT2 + ROW180_RECIPE_EFFECTS + ROW180_PASSTABLES
        + PRIM_BINDREADERS + READER_CHOKES + READER_DEFERRED + TOOLKIT_OPS + POSTGROUP_SITES + POSTGROUP_MAP + POSTGROUP_P6 + AMBIENT_COMPUTE + READER_DRAWS + WEATHERING_TILED_DRAW + SCENE_RETIRE + TERRAIN_COPY + TERRAIN_COMPUTE + COLOR_PICKER + ROW180_TAIL + ROW180_C08_LANES + ROW180_C08_TRIPLE + ROW180_C08_POST + ROW180_WEATHERING3 + EFFECT_REGISTRY + EFFECT_PARAMS
        + MENU_EMITTERS
        + REGULAR_ALIAS_CAMERA  # r54-q1; append; keep existing IAT ordinals
        + (ROW180_C26_READERS3 if arm_c26 else ())
        + (ROW180_POST_WEATHER if arm_c11_aliases else ())
        + (ROW180_P2_C11_CONT if arm_p2_c11_cont else ())
        + (ROW180_P5_SHADOWZCM if arm_p5_shadowzcm else ())
        + ROW180_SHADOWZCM_RECIPES
        + SEEDED_UNIFORM
        + STATE_FLUSH
        + SYNC_PRIMS
        + EFFECT_PROBE
        + SHADOW_BLIT_READERS + (SHADOW_BLIT_DRAW,)
        + (UI_CACHE_PUBLISH_EXPORT,)
        + (INPUT_EXPORTS if arm_input else ())
        + (quality_live.EXPORT,)
        + GRID_ROOTS
        + (HEAP_SLAB if arm_heap_slab else ())  # append; keep existing IAT ordinals
        + C25_POST_ADMISSION  # append; keep existing IAT ordinals
        + REGULAR_OWNER_RETIRE  # r32-y4; append; keep existing IAT ordinals
        + REGULAR_MODE1  # r33-z1; append; keep existing IAT ordinals
        + (HEAP_SLAB_RETIRE if arm_heap_slab else ())  # r52-u12; append; keep existing IAT ordinals
        + ACCEL_POINTER_SLOT  # r54-p11; append; keep existing IAT ordinals
        + WATER_READBACK  # r56-n2 receipt; keep sampler observer at its original ordinal
        + SAMPLER_OBSERVER_EXPORTS  # r56-n6; append; keep existing IAT ordinals
        # Append new bridge names; do not extend any legacy group in-place.
        + WATER_PRODUCER + CTX_INTERFACE + TILED_MASK_PORTAL + (CHILD_VIEWPORT,)
        + TERRAIN_CPU_BINDS  # r57 terrain; append; keep existing IAT ordinals
        + (MASK_RANGE_EXPORTS if arm_tiled_bounds else ())  # r59; append only
        + (CHILD_BEGIN, END_DRAW)
        + (SF_CHILD_MATERIAL,)  # r60 material owner; append only
        + (COUNT_STORE_EXPORT,)  # s686 shared count/stride backing; append only
        + (ROW189_SHELL_WRITE_EXPORT,)
        + READER_DEPTH_ARM  # r63-toolkit 01989CBF depth/stencil clear arm; append only
        + (LASER_EXPORTS if arm_tiled_bounds else ())  # r66 CS 5-282 laser fallback; append only
        + (b"skylinevice_upload_startup_qr_data",)
        + (SF_SURFACE_FILL,)  # r66 solid surface fill 08D05150; append only
        + SAMPLER_OWNER_EXPORTS  # r77 claiming 0394D3F0 owner; append only
        + SHADER_INSTANCE  # r77 drawable shader-instance effect + view guard; append only
        + (scheduler_mode.EXPORT,)
        + bink_frames.EXPORTS  # r77 stock codec completion and native movie passes; append only
        + (SF_HAL_INIT_EXPORT,)  # r78 Scaleform HAL init + ring frontier log; append only
        + SF_HAL_DRAW_EXPORTS  # r78 Scaleform prepared-batch draw (null console context); append only
        + (b"skylinevice_adopt_regular_target",)  # r78 stock 0386A690 records adopted as regular targets; append only
        + (b"skylinevice_adopt_scene_attachment",)  # r84 stock 0386A690 records adopted as scene attachments 3/7; append only
        + (b"skylinevice_sf_texture_plane",)  # r124 null-context Scaleform texture plane (01A22D20 guards B/C); append only
    )
    if observe_map_stream:
        names = tuple(name for name in names if name != b"skylinevice_prepare_startup_map_warmup")
    table_size = (len(names) + 1) * 8
    iat = lookup + table_size
    dll_name = iat + table_size
    dll = b"skylinevice_arena.dll\0"
    payload = bytearray(dll_name + len(dll))
    payload[:len(old_descriptors)] = old_descriptors
    struct.pack_into(
        "<IIIII", payload, len(old_descriptors), va + lookup, 0, 0, va + dll_name, va + iat
    )
    payload[dll_name:dll_name + len(dll)] = dll
    for index, name in enumerate(names):
        hint = align_up(len(payload), 2)
        payload.extend(bytes(hint - len(payload) + 2))
        payload.extend(name + b"\0")
        struct.pack_into("<Q", payload, lookup + index * 8, va + hint)
        struct.pack_into("<Q", payload, iat + index * 8, va + hint)
    scene_code_rva = align_up(va + align_up(len(payload), file_align), section_align)
    scene_code = bytearray()

    offset = file_offset(START, CONTINUE - START)
    if data[offset:offset + len(ORIGINAL)] != ORIGINAL or len(ORIGINAL) != CONTINUE - START:
        raise ValueError("Unexpected startup arena instructions")
    # Sole 0655AFE0 owner (START is already the PE RVA for ELF 0655B019).
    # The legacy arm_startup_arena argument is accepted for CLI/API compatibility.
    # SysV call. Publish its pointer via the original stack local and fall
    # through to the engine's existing metadata and registration sequence.
    code = bytearray(b"\xff\x15" + struct.pack("<i", va + iat - (START + 6)))
    code += bytes.fromhex("4885c07504cd410f0b488945e0")
    code += b"\xe9" + struct.pack("<i", CONTINUE - (START + len(code) + 5))
    code = code.ljust(APP_PARAMETER_TRAMPOLINE - START, b"\x90")
    code += b"\xff\x25" + struct.pack("<i", va + iat + 8 - CONTINUE)
    data[offset:offset + len(ORIGINAL)] = code

    call = file_offset(APP_PARAMETER_CALL, 5)
    if data[call:call + 5] != bytes.fromhex("e8b3190002"):
        raise ValueError("Unexpected application parameter call")
    struct.pack_into("<i", data, call + 1, APP_PARAMETER_TRAMPOLINE - (APP_PARAMETER_CALL + 5))

    # Keep the engine's frame and saved canary. The SDL3 call supplies dimensions
    # directly for mode enumeration, so the owner needs no console output handle.
    code = bytearray(bytes.fromhex("4989fe488b03488945d0"))
    code += b"\xff\x15" + struct.pack("<i", va + iat + 16 - (DISPLAY_PROBE + len(code) + 6))
    code += bytes.fromhex("4885c0")
    code += b"\x0f\x84" + struct.pack("<i", DISPLAY_EPILOGUE - (DISPLAY_PROBE + len(code) + 6))
    code += bytes.fromhex(
        "4989c249c1ea20"          # r10d = height
        "4c89b550ffffff"        # save display owner at [rbp-0xb0]
        "498dbe58010000"        # mode array at owner+0x158
        "4889bd48ffffff"        # save array at [rbp-0xb8]
        "41c7865401000001000000"  # one display at owner+0x154
        "4189c6"                # r14d = width
        "31c0b928000000f348ab"  # zero the 0x140-byte mode block
    )
    code += b"\xe9" + struct.pack("<i", DISPLAY_CONTINUE - (DISPLAY_PROBE + len(code) + 5))
    code = code.ljust(DEVICE_STAGE_TRAMPOLINE - DISPLAY_PROBE, b"\x90")
    # Tail-enter the SysV host function on the original device call's return
    # address and stack alignment. Pass the copied config and the owner saved
    # as incoming RBX by the verified original initializer frame.
    code += b"\x48\x8d\x3d" + struct.pack("<i", DEVICE_STAGE_CONFIG - (DEVICE_STAGE_TRAMPOLINE + 7))
    code += bytes.fromhex("488b75d8")  # mov rsi, [rbp-0x28]
    code += b"\xff\x25" + struct.pack("<i", va + iat + 32 - DISPLAY_CONTINUE)
    replace_instructions(
        DISPLAY_PROBE, DISPLAY_CONTINUE,
        "874747f33221eec902b3e146a1964f8f7b6e8cdb22795b0f84455ccd317f4abc", code,
    )
    replace_instructions(
        DISPLAY_CLOSE, DISPLAY_RESTORE_GUARD,
        "8653aacdd71b8c2f5820e15ec26cbf16a1c455c4243d5e891e002fdfa865759a", b"",
    )

    # RBX holds the title-selected capacity. The original continuation
    # validates the canary, returns the count, and publishes it to the owner.
    code = bytearray(bytes.fromhex("4889df"))  # mov rdi, rbx
    code += b"\xff\x15" + struct.pack(
        "<i", va + iat + 24 - (RENDERER_POOL_ALLOCATE + len(code) + 6)
    )
    code += bytes.fromhex("84c07504cd410f0b")
    code += b"\xe9" + struct.pack(
        "<i", RENDERER_POOL_CONTINUE - (RENDERER_POOL_ALLOCATE + len(code) + 5)
    )
    replace_instructions(
        RENDERER_POOL_ALLOCATE, RENDERER_POOL_CONTINUE,
        "d29e815129b395299f44be02bdb0bb0c5a80a157df6da24b290c8bc633ed7f81", code,
    )
    # The legacy planner still expects console physical offsets. Keep that
    # route from running until the native resource planner owns the mappings.
    replace_instructions(
        LEGACY_TRANSIENT_PLANNER, LEGACY_TRANSIENT_PLANNER + 8,
        "7b0ee15eefc1a05b62e6f045652528eabfa22ad97196c772a91bf6c99caee291",
        b"\x0f\x0b",
    )
    # Preserve the title's AL test and int 0x41 failure route.
    for rva, expected in (
        (RENDERER_OWNER_CALL, bytes.fromhex("4889fb4883c730e81ee80500")),
        (RENDERER_INITIALIZER, bytes.fromhex("554889e54157415641554154534881ec38020000")),
    ):
        at = file_offset(rva, len(expected))
        if data[at:at + len(expected)] != expected:
            raise ValueError(f"Unexpected renderer owner ABI instructions at RVA {rva:#x}")
    config_copy = bytes.fromhex("488d3d9b842706bada010000")
    at = file_offset(DEVICE_STAGE_CONFIG_COPY, len(config_copy))
    if data[at:at + len(config_copy)] != config_copy:
        raise ValueError("Unexpected renderer config copy destination or size")
    expected = bytes.fromhex("e8ff42fdff84c07502cd41488b0d22812706")
    at = file_offset(DEVICE_STAGE_CALL, len(expected))
    if data[at:at + len(expected)] != expected:
        raise ValueError("Unexpected engine device stage instructions")
    struct.pack_into("<i", data, at + 1, DEVICE_STAGE_TRAMPOLINE - (DEVICE_STAGE_CALL + 5))

    # Reserve the two backed native ranges using copied title capacities.
    # Continue only on a real reservation. The console descriptor and range
    # globals have been retired for this bounded startup interval.
    code = bytearray(b"\x48\x8d\x3d" + struct.pack("<i", DEVICE_STAGE_CONFIG - (POST_DEVICE_RESERVE + 7)))
    code += b"\xff\x15" + struct.pack("<i", va + iat + 48 - (POST_DEVICE_RESERVE + 13))
    code += bytes.fromhex("84c07504cd410f0b")
    code += b"\xe9" + struct.pack("<i", POST_DEVICE_DESCRIPTOR - (POST_DEVICE_RESERVE + len(code) + 5))
    # Guard the full original span, including the interleaved aggregate
    # copies and mode-byte write. Leave the mode at its preceding value.
    replace_instructions(
        POST_DEVICE_RESERVE, POST_DEVICE_SHADER_PAIR,
        "a36fa99f11c72c617f2e28565b2c111927326cb2978f0ce3182c4b4fe9b7c057", code,
    )

    # Verify the local embedded family which supplies the semantic mapping.
    # No program payload is added to the PE or sent to the native host.
    blob = file_offset(pe_sym("EmbeddedDefaultClearGraphics"), 0x2A7E)
    if hashlib.sha256(data[blob:blob + 0x2A7E]).hexdigest() != "47f44d4ea6a79784f499fa5b3e080a8a325e6f8d50b42dabd3f922230b8d1fe1":
        raise ValueError("Unexpected embedded default clear shader family")
    code = bytearray(b"\xff\x15" + struct.pack("<i", va + iat + 56 - (POST_DEVICE_SHADER_PAIR + 6)))
    code += bytes.fromhex("84c07504cd410f0b")
    code += b"\xe9" + struct.pack("<i", POST_DEVICE_STATE_DEFAULTS - (POST_DEVICE_SHADER_PAIR + len(code) + 5))
    replace_instructions(
        POST_DEVICE_SHADER_PAIR, POST_DEVICE_STATE_DEFAULTS,
        "9990f84589d63faff0163711a51cedb4160ff9c63b589878e7dd61d21165b386", code,
    )

    # Verify the entire state interval before translating the depth-only prefix.
    size = CPU_DEFAULTS - POST_DEVICE_STATE_DEFAULTS
    at = file_offset(POST_DEVICE_STATE_DEFAULTS, size)
    if hashlib.sha256(data[at:at + size]).hexdigest() != (
        "53e28fc79f022ab04c06ad25d9161d114387b0b37fc4875125a78365c5b767e6"
    ):
        raise ValueError("Unexpected renderer state defaults interval")
    code = bytearray(b"\xff\x15" + struct.pack(
        "<i", va + iat + 80 - (POST_DEVICE_STATE_DEFAULTS + 6)
    ))
    code += bytes.fromhex("84c07504cd410f0b")
    code += b"\xe9" + struct.pack(
        "<i", POST_DEVICE_STENCIL_DEFAULTS - (POST_DEVICE_STATE_DEFAULTS + len(code) + 5)
    )
    replace_instructions(
        POST_DEVICE_STATE_DEFAULTS, POST_DEVICE_STENCIL_DEFAULTS,
        "c399c5f1f1ddc0a0928e09278d48793e1c0bc4a3729d58bb5625cb5d90c8d7d1",
        code,
    )
    code = bytearray(b"\xff\x15" + struct.pack(
        "<i", va + iat + 88 - (POST_DEVICE_STENCIL_DEFAULTS + 6)
    ))
    code += bytes.fromhex("84c07504cd410f0b")
    code += b"\xe9" + struct.pack(
        "<i", POST_DEVICE_SAMPLER_DEFAULT - (POST_DEVICE_STENCIL_DEFAULTS + len(code) + 5)
    )
    replace_instructions(
        POST_DEVICE_STENCIL_DEFAULTS, POST_DEVICE_SAMPLER_DEFAULT,
        "16d0e800c51ad33d6d88b62d10e33d8ec6885f058eefa792f508c9fb8e614304",
        code,
    )
    code = bytearray(b"\xff\x15" + struct.pack(
        "<i", va + iat + 96 - (POST_DEVICE_SAMPLER_DEFAULT + 6)
    ))
    code += bytes.fromhex("84c07504cd410f0b")
    code += b"\xe9" + struct.pack(
        "<i", CPU_DEFAULTS - (POST_DEVICE_SAMPLER_DEFAULT + len(code) + 5)
    )
    replace_instructions(
        POST_DEVICE_SAMPLER_DEFAULT, CPU_DEFAULTS,
        "8b1aedc4c65781357fb44c05211f7a50bb6a32ccf3e8d20db8aba544e39ee1c8",
        code,
    )

    # CPU-only preparation is staged beyond the separate state defaults stop.
    # Restore the original live-ins before the stock global/C++ guard suffix.
    code = bytearray(b"\x48\x8d\x3d" + struct.pack("<i", DEVICE_STAGE_CONFIG - (CPU_DEFAULTS + 7)))
    code += b"\xff\x15" + struct.pack("<i", va + iat + 64 - (CPU_DEFAULTS + 13))
    code += bytes.fromhex("84c07504cd410f0b31c9")
    for opcode, target in ((b"\xc5\xfc\x10\x0d", pe_sym("ArenaAttachTable552")), (b"\xc5\xfc\x10\x15", pe_sym("ArenaAttachTable553"))):
        code += opcode + struct.pack("<i", target - (CPU_DEFAULTS + len(code) + 8))
    code += b"\xe9" + struct.pack("<i", CPU_DEFAULTS_SUFFIX - (CPU_DEFAULTS + len(code) + 5))
    replace_instructions(
        CPU_DEFAULTS, CPU_DEFAULTS_SUFFIX,
        "e2f3d5003330c282ac2746da9b04d8f456095e420d2888957c9334bffb455fe0", code,
    )
    for start, end, digest in (
        (CPU_DEFAULTS_SUFFIX, AMPR_STAGE, "016b1c42394abcae7bcd0dad3a8e842b95e97ab40726755d7f45e9e75dbc3ec9"),
        (pe_sym("renderer_initialize_streaming_defaults_guard"), pe_sym("ArenaAttachSite555"), "357732ccb8481f73ddb1b5c88de00b03f228fd24e6488cece47bbc0c0b055681"),
        (AMPR_STAGE, AMPR_OWNER_CALL, "e93b460af48e030e3d4367dbea15a5539a9e4b5514789cde1d6c4f2754145e4e"),
        (AMPR_STATUS, POST_AMPR_DEFAULT_CACHE, "1884f045550cf6603303580644aa0824a2f075d5b833d66c4c73120a67df83f3"),
    ):
        at = file_offset(start, end - start)
        if hashlib.sha256(data[at:at + end - start]).hexdigest() != digest:
            raise ValueError(f"Unexpected preserved CPU/AMPR instructions at PE RVA {start:#x}")

    # Keep the original AMPR duplicate check, full EAX test, and int 0x41.
    code = bytearray(b"\x48\x8d\x3d" + struct.pack("<i", pe_sym("RendererCpuDefaultsGuard") - (AMPR_OWNER_CALL + 7)))
    code += b"\xff\x15" + struct.pack("<i", va + iat + 72 - (AMPR_OWNER_CALL + 13))
    code += b"\xe9" + struct.pack("<i", AMPR_STATUS - (AMPR_OWNER_CALL + len(code) + 5))
    replace_instructions(
        AMPR_OWNER_CALL, AMPR_STATUS,
        "a04fb022e1321f6b84c3e4091f0a9802a0cebf4579d577c1d9f6159479322451", code,
    )

    # A resumed AMPR failure also falls through here with nonzero EAX.
    # Reject it before the native configuration producer can publish.
    code = bytearray(bytes.fromhex("85c074020f0b"))
    code += b"\x48\x8d\x3d" + struct.pack(
        "<i", DEVICE_STAGE_CONFIG + 0x124 - (POST_AMPR_DEFAULT_CACHE + 13)
    )
    code += b"\xff\x15" + struct.pack(
        "<i", va + iat + 104 - (POST_AMPR_DEFAULT_CACHE + 19)
    )
    code += bytes.fromhex("84c07504cd410f0b")
    for opcode, target in (
        (b"\x48\x8d\x3d", DEVICE_STAGE_CONFIG + 0x114),
        (b"\x48\x8d\x35", DEVICE_STAGE_CONFIG + 0x134),
        (b"\x48\x8d\x15", pe_sym("StartupCameraSlotsInitialized")),
    ):
        code += opcode + struct.pack("<i", target - (POST_AMPR_DEFAULT_CACHE + len(code) + 7))
    code += b"\xff\x15" + struct.pack("<i", va + iat + 112 - (POST_AMPR_DEFAULT_CACHE + len(code) + 6))
    code += bytes.fromhex("84c07504cd410f0b")
    code += b"\xe9" + struct.pack(
        "<i", POST_AMPR_CAMERA_OWNER - (POST_AMPR_DEFAULT_CACHE + len(code) + 5)
    )
    code = code.ljust(CAMERA_ALLOCATOR_THUNK - POST_AMPR_DEFAULT_CACHE, b"\x90")
    thunk = bytearray()
    mismatch_branches = []
    for target, comparison in (
        (pe_sym("MainHeapAllocateSlot"), bytes.fromhex("4c39d8")),
        (pe_sym("AllocateFromConfiguredMainHeap"), bytes.fromhex("4c3918")),
    ):
        thunk += b"\x4c\x8d\x1d" + struct.pack("<i", target - (CAMERA_ALLOCATOR_THUNK + len(thunk) + 7))
        thunk += comparison + b"\x75\x00"
        mismatch_branches.append(len(thunk) - 1)
    # Call the verified CPU allocator and preserve its null result for the
    # original diagnostics. An unexpected unaligned result must stop.
    thunk += bytes.fromhex("4c89f74883ec0841ffd34883c408a80f7501c30f0b")
    for displacement in mismatch_branches:
        thunk[displacement] = (len(thunk) - 2) - (displacement + 1)
    code += thunk
    replace_instructions(
        POST_AMPR_DEFAULT_CACHE, POST_AMPR_CAMERA_OWNER,
        "e394eb84d6645a17a0cba5dac05453f82bcce1d122c756cf88f4a9d60db4eb38",
        code,
    )

    for start, end, digest in (
        (pe_sym("InitializeRendererContextObjects"), pe_sym("guard_camera_trailing_record_after_six_publications"), "d0082f4e6fda14060bcd308731cad641b064d999775b8a2d8f46ccc172c9725d"),
        (pe_sym("UpdatePreparedCamera"), pe_sym("ArenaAttachSite562"), "08201a8bfb0f1cab520b1b23049fb22ca785cb330c34ee99be4089696af10209"),
        (pe_sym("ComputeDerivedCameraMatrices"), pe_sym("UpdateRendererForActiveCamera"), "1ac7a18460ced87fd0996f62d226e889b713183b255f18fe2800decab174d848"),
    ):
        at = file_offset(start, end - start)
        if hashlib.sha256(data[at:at + end - start]).hexdigest() != digest:
            raise ValueError(f"Unexpected camera CPU prefix at PE RVA {start:#x}")
    for slot in range(6):
        site = CAMERA_ALLOCATOR_CALL + slot * CAMERA_SLOT_STRIDE
        at = file_offset(site, 5)
        if data[at:at + 5] != bytes.fromhex("4c89f7ff10"):
            raise ValueError(f"Unexpected camera allocation call at PE RVA {site:#x}")
        data[at:at + 5] = b"\xe8" + struct.pack("<i", CAMERA_ALLOCATOR_THUNK - (site + 5))

    callback = bytearray(b"\x4c\x8d\x1d" + struct.pack(
        "<i", CAMERA_CALLBACK_RETURN - (CAMERA_CALLBACK_TAIL_THUNK + 7)
    ))
    # Scope the tail to the six equally spaced original return sites. The
    # quotient is the slot index. Other callers rejoin the shared entry.
    callback += bytes.fromhex("488b04244c29d8483d") + struct.pack("<I", 5 * CAMERA_SLOT_STRIDE)
    callback += b"\x77\x00"
    other_calls = [len(callback) - 1]
    callback += bytes.fromhex("31d241bb") + struct.pack("<I", CAMERA_SLOT_STRIDE)
    callback += bytes.fromhex("49f7f385d27500")
    other_calls.append(len(callback) - 1)
    callback += bytes.fromhex("4189c0")
    callback += b"\x48\x83\x3d" + struct.pack(
        "<i", pe_sym("ArenaAttachGlobal1411") - (CAMERA_CALLBACK_TAIL_THUNK + len(callback) + 8)
    ) + b"\x00\x75\x00"
    override_branch = len(callback) - 1
    # The pinned PE TLS vector and relinker index locate the current title
    # active-camera member at guest TLS +0x1340-0x20.
    callback += bytes.fromhex("65488b042558000000")
    callback += b"\x8b\x15" + struct.pack(
        "<i", ANYPS5_TLS_INDEX_RVA - (CAMERA_CALLBACK_TAIL_THUNK + len(callback) + 6)
    )
    callback += bytes.fromhex("488b04d0488bb0201300004489c250")
    callback += b"\xff\x15" + struct.pack(
        "<i", va + iat + 120 - (CAMERA_CALLBACK_TAIL_THUNK + len(callback) + 6)
    )
    callback += bytes.fromhex("5984c07400c3")
    callback_failure = len(callback) - 2
    for displacement in other_calls:
        callback[displacement] = len(callback) - (displacement + 1)
    callback += b"\xe9" + struct.pack(
        "<i", pe_sym("UpdateRendererForActiveCamera") - (CAMERA_CALLBACK_TAIL_THUNK + len(callback) + 5)
    )
    for displacement in (override_branch, callback_failure):
        callback[displacement] = len(callback) - (displacement + 1)
    callback += b"\x0f\x0b"
    at = file_offset(CAMERA_CALLBACK_TAIL_THUNK, len(callback))
    if data[at:at + len(callback)] != b"\x90" * len(callback):
        raise ValueError("Camera callback exceeds the available startup code padding")
    data[at:at + len(callback)] = callback
    tail = pe_sym("tail_update_renderer_from_prepared_camera")
    at = file_offset(tail, 5)
    data[at:at + 5] = b"\xe9" + struct.pack("<i", CAMERA_CALLBACK_TAIL_THUNK - (tail + 5))

    # Preserve the flags from the stock initialized-size comparison across
    # the sixth slot store. The native producer owns new constant backing.
    code = bytearray(bytes.fromhex("0f95c00fb6f0"))
    code += b"\x48\x8d\x3d" + struct.pack("<i", pe_sym("RendererStartupContextArray") - (CAMERA_CONSTANTS + 13))
    code += b"\x48\x8d\x15" + struct.pack("<i", pe_sym("CameraTrailingRecordInitializationCount") - (CAMERA_CONSTANTS + 20))
    code += b"\xff\x15" + struct.pack("<i", va + iat + 128 - (CAMERA_CONSTANTS + 26))
    code += bytes.fromhex("84c07504cd410f0b")
    code += b"\xe9" + struct.pack("<i", CAMERA_GUARD_STORE - (CAMERA_CONSTANTS + len(code) + 5))
    replace_instructions(
        CAMERA_CONSTANTS, CAMERA_GUARD_STORE,
        "0a3aa42a9c7dd50d7dbc42fb4f7c026d7f8ddb4212a4010d02c30e930a08eb9a", code,
    )
    at = file_offset(CAMERA_GUARD_STORE, 0x1F)
    if hashlib.sha256(data[at:at + 0x1F]).hexdigest() != (
        "8e25c0d47c473f80524375fd9ce8847e7c1fd4356829199df3723a52a84cbec8"
    ):
        raise ValueError("Unexpected camera guard store or return")

    for rva, size, digest in (
        (TEXT_OWNER, 154, "0e6fa5e21abbc99d1758e33b916e332587a3115103922030363698db582e40c3"),
        (pe_sym("EmbeddedStartupTextShaderArchive"), 0x113B, "6759c9d5b4232f215e52fa4da2684d82bed89cb4441bb560f36960196a34226d"),
        (pe_sym("EmbeddedHelveticaAtlasR8Pixels"), 0x8000, "68745b44ee997005e05aeab1a8b59bbf1e2048bd7b8b9ec8a1dfb8fdc9ac0567"),
        (pe_sym("ArenaAttachSite567"), 128, "b9f6df1626977a3ae8722fe166d2b64fbcd448deba6a5e05d64aff308a0b4be5"),
    ):
        at = file_offset(rva, size)
        if hashlib.sha256(data[at:at + size]).hexdigest() != digest:
            raise ValueError(f"Unexpected text startup bytes at PE RVA {rva:#x}")
    code = bytearray(b"\xff\x15" + struct.pack("<i", va + iat + 136 - (TEXT_THUNK + 6)))
    code += bytes.fromhex("84c07504cd410f0b")
    code += b"\xe9" + struct.pack("<i", TEXT_OWNER + 5 - (TEXT_THUNK + len(code) + 5))
    at = file_offset(TEXT_THUNK, len(code))
    if data[at:at + len(code)] != b"\x90" * len(code):
        raise ValueError("Text owner exceeds the available startup code padding")
    data[at:at + len(code)] = code
    at = file_offset(TEXT_OWNER, 5)
    data[at:at + 5] = b"\xe9" + struct.pack("<i", TEXT_THUNK - (TEXT_OWNER + 5))

    atlas = bytearray()
    failure_branches = []
    for comparison in ("4885ff", "85d2", "83f902", "4183f908"):
        atlas += bytes.fromhex(comparison) + b"\x75\x00"
        failure_branches.append(len(atlas) - 1)
    atlas += bytes.fromhex("4889f74c89c64c89f1")  # descriptor, source, and CPU font (RCX)
    atlas += b"\x48\x8d\x15" + struct.pack("<i", pe_sym("EmbeddedHelveticaAtlasR8Pixels") - (ATLAS_THUNK + len(atlas) + 7))
    atlas += b"\xff\x15" + struct.pack("<i", va + iat + 144 - (ATLAS_THUNK + len(atlas) + 6))
    atlas += bytes.fromhex("84c07400")
    failure_branches.append(len(atlas) - 1)
    atlas += b"\xe9" + struct.pack("<i", ATLAS_CALL + 5 - (ATLAS_THUNK + len(atlas) + 5))
    for displacement in failure_branches:
        atlas[displacement] = len(atlas) - (displacement + 1)
    atlas += bytes.fromhex("cd410f0b")
    at = file_offset(ATLAS_THUNK, len(atlas))
    if data[at:at + len(atlas)] != b"\x90" * len(atlas):
        raise ValueError("Atlas producer exceeds the available startup code padding")
    data[at:at + len(atlas)] = atlas
    at = file_offset(ATLAS_CALL, 5)
    data[at:at + 5] = b"\xe9" + struct.pack("<i", ATLAS_THUNK - (ATLAS_CALL + 5))

    # The CPU companion retains its own real title allocations. Its two
    # legacy resource fields are cleared, with native state kept separately.
    for start, end, digest, thunk, code, bridge in (
        (pe_sym("store_startup_atlas_texture_in_font"), pe_sym("ArenaAttachSite569"),
         "13af6b8322a1765cb38139d92845c97d6af18197f61d49b2b968e376083ecae9",
         FONT_TEXTURE_THUNK, "49c706000000004489e031d2", None),
        (pe_sym("SelectAtlasTextTechnique"), pe_sym("ArenaAttachSite571"),
         "45c98138e03d8fef1a4d1f9969b93dd4db5456fb52350ff0cf5314023fd81f6a",
         FONT_TECHNIQUE_THUNK, "48c74318000000004889df4889c6", 152),
        (pe_sym("publish_startup_helvetica_font"), pe_sym("ArenaAttachSite573"),
         "5974d46b14f98e6d822c695316448acf746bd8fca5a3ed524d8a506329fe0710",
         FONT_PUBLICATION_THUNK, "4889c74889de", 160),
    ):
        payload_code = bytearray.fromhex(code)
        if bridge is not None:
            payload_code += b"\xff\x15" + struct.pack("<i", va + iat + bridge - (thunk + len(payload_code) + 6))
            payload_code += bytes.fromhex("84c07504cd410f0b")
        payload_code += b"\xe9" + struct.pack("<i", end - (thunk + len(payload_code) + 5))
        at = file_offset(thunk, len(payload_code))
        if data[at:at + len(payload_code)] != b"\x90" * len(payload_code):
            raise ValueError(f"Font bridge exceeds available padding at {thunk:#x}")
        data[at:at + len(payload_code)] = payload_code
        replace_instructions(start, end, digest, b"\xe9" + struct.pack("<i", thunk - (start + 5)))

    for start, end, digest in (
        (pe_sym("ArenaAttachSite574"), pe_sym("ArenaAttachSite575"), "2a34f3edc2ad9584e802c63d86cb9579310160ab4bfb78c6c0101dca6dc2d759"),
        (NESTED_TAIL_OWNER, pe_sym("reference___stack_chk_guard_854472c"), "0aa5b4af36fcf34c8ba2a2b3a671efeb26ded991ae7f75eab4cbec832e5119a3"),
        (pe_sym("reference___stack_chk_guard_854472c"), pe_sym("ArenaAttachSite578"), "80a8137b8b2f144356dd73a42a1052b520dd9c7ebd21da4c8a80a21e0b2d78bc"),
    ):
        at = file_offset(start, end - start)
        if hashlib.sha256(data[at:at + end - start]).hexdigest() != digest:
            raise ValueError(f"Unexpected timer/helper or initializer tail bytes at {start:#x}")
    code = bytearray()
    for opcode, target in (
        (b"\x48\x8d\x3d", pe_sym("ArenaAttachSite574")),  # original CPU TSC helper
        (b"\x48\x8d\x35", pe_sym("FrameSlotFreeListHead")),  # legacy list guard
        (b"\x48\x8d\x15", pe_sym("FrameSlotFreeListLinks")),
    ):
        code += opcode + struct.pack("<i", target - (INITIALIZER_TAIL + len(code) + 7))
    code += b"\xff\x15" + struct.pack("<i", va + iat + 168 - (INITIALIZER_TAIL + len(code) + 6))
    code += bytes.fromhex("84c07504cd410f0b")
    code += b"\xe9" + struct.pack("<i", NESTED_TAIL_OWNER - (INITIALIZER_TAIL + len(code) + 5))
    replace_instructions(
        INITIALIZER_TAIL, NESTED_TAIL_OWNER,
        "99a29a380ccf640c4be59de6837d611267a58dd0d4d6aeabb38489c0e1c089ac", code,
    )
    for site in (pe_sym("ArenaAttachSite224"), pe_sym("ArenaAttachSite225"), pe_sym("ArenaAttachSite226")):
        at = file_offset(site, 5)
        if data[at:at + 5] != bytes.fromhex("4c89f7ff10"):
            raise ValueError(f"Unexpected nested tail allocation at {site:#x}")
        data[at:at + 5] = b"\xe8" + struct.pack("<i", CAMERA_ALLOCATOR_THUNK - (site + 5))

    # Check the holder and exact pinned app class immediately before either
    # virtual dispatch. Both slots stay genuine, including the stock RET.
    code = bytearray(bytes.fromhex("41bad0000000eb0641bab8000000"))
    code += b"\x48\x8b\x05" + struct.pack("<i", pe_sym("RendererPostOwnerDispatchSource") - (APP_THUNK + len(code) + 7))
    code += bytes.fromhex("4885c07400488b78084885ff7400488b07")
    failure = [len(code) - 13, len(code) - 4]
    for rva, comparison in (
        (pe_sym("ConcreteAppRendererLifecycleVtable"), "4c39d8"),
        (pe_sym("NullVirtual_ret"), "4c3998d0000000"),
        (pe_sym("ProcessConcreteAppPostSetupSettings"), "4c3998b8000000"),
    ):
        code += b"\x4c\x8d\x1d" + struct.pack("<i", rva - (APP_THUNK + len(code) + 7))
        code += bytes.fromhex(comparison) + b"\x75\x00"
        failure.append(len(code) - 1)
    code += bytes.fromhex("42ff2410")
    for displacement in failure:
        code[displacement] = len(code) - (displacement + 1)
    code += b"\x0f\x0b"
    at = file_offset(APP_THUNK, len(code))
    if data[at:at + len(code)] != b"\x90" * len(code):
        raise ValueError("App dispatch exceeds the available startup padding")
    data[at:at + len(code)] = code

    code = bytearray(bytes.fromhex("4889df4885db7400488b03"))
    failure = [7]
    for target, comparison in (
        (pe_sym("ArenaAttachAnchor584"), "4c39d8"),
        (pe_sym("OuterOwnerPostInitializerVirtualTarget"), "4c395810"),
    ):
        code += b"\x4c\x8d\x1d" + struct.pack("<i", target - (OUTER_OWNER_THUNK + len(code) + 7))
        code += bytes.fromhex(comparison + "7500")
        failure.append(len(code) - 1)
    code += bytes.fromhex("41ffe3")
    for displacement in failure:
        code[displacement] = len(code) - (displacement + 1)
    code += b"\x0f\x0b"
    at = file_offset(OUTER_OWNER_THUNK, len(code))
    if data[at:at + len(code)] != b"\x90" * len(code):
        raise ValueError("Outer owner dispatch exceeds the available startup padding")
    data[at:at + len(code)] = code

    for start, end, digest, thunk in (
        (pe_sym("LoadAppHolderForPreSetup"), pe_sym("ArenaAttachSite587"), "f0e246e0ca4bb4b5a3f52fcb081b48b7900a2b0857d9d108dbc5b50df60e0a24", APP_THUNK),
        (pe_sym("load_app_holder_before_worker_post_setup"), pe_sym("startup_worker_initialize_target_state"), "7fa0b74d38b4c1b2d28f0444a367b92d5158913c6dd921abbeff54dd07a3905b", APP_THUNK + 8),
        (pe_sym("DispatchLiveRetailOuterOwnerPlusTen"), pe_sym("ResetRetailOuterOwnerAfterLiveCallback"), "88bee2a2d8daf2c3f936c6d6e117ce40caa9245fbec26f099518110136f03286", OUTER_OWNER_THUNK),
    ):
        replace_instructions(start, end, digest, b"\xe8" + struct.pack("<i", thunk - (start + 5)))

    # Replace the cold bank before the first guest table store. The stock
    # virtual bindings are checked even though the console methods are retired.
    code = bytearray()
    app_failures = []

    def emit_rip(base, opcode, target, immediate=b"", *, buffer=None):
        destination = code if buffer is None else buffer
        end = base + len(destination) + len(opcode) + 4 + len(immediate)
        destination.extend(opcode + struct.pack("<i", target - end) + immediate)

    def reject_if(opcode):
        code.extend(bytes((opcode, 0)))
        app_failures.append(len(code) - 1)

    def finish_archive_bridge(base, continuation):
        code.extend(b"\xe9" + struct.pack("<i", continuation - (base + len(code) + 5)))
        for offset in app_failures:
            code[offset] = len(code) - offset - 1
        code.extend(bytes.fromhex("cd410f0b"))

    emit_rip(APP_COMMAND_BANK, b"\x80\x3d", pe_sym("ArenaAttachGlobal227"), b"\x01")
    reject_if(0x75)
    emit_rip(APP_COMMAND_BANK, b"\x48\x83\x3d", pe_sym("AppAprBankPointerTable"), b"\x00")
    reject_if(0x75)
    emit_rip(APP_COMMAND_BANK, b"\x48\x8d\x3d", ARCHIVE_DEVICE)
    code.extend(bytes.fromhex("488b07"))
    emit_rip(APP_COMMAND_BANK, b"\x4c\x8d\x15", pe_sym("ArenaAttachGlobal229"))
    code.extend(bytes.fromhex("4c39d0"))
    reject_if(0x75)
    for slot, target in ((0x218, pe_sym("ConstructAppAprLane")), (0x270, pe_sym("ReserveStreamingRangeThroughAppAprLane"))):
        emit_rip(APP_COMMAND_BANK, b"\x4c\x8d\x15", target)
        code.extend(b"\x4c\x39\x90" + struct.pack("<I", slot))
        reject_if(0x75)
    code.extend(bytes.fromhex("be00100000ba01000000b9020000004531c0"))
    emit_rip(APP_COMMAND_BANK, b"\xff\x15", va + iat + 176)
    code.extend(bytes.fromhex("84c0"))
    reject_if(0x74)
    finish_archive_bridge(APP_COMMAND_BANK, APP_COMMAND_BANK_CONTINUE)
    replace_instructions(
        APP_COMMAND_BANK, APP_COMMAND_BANK_CONTINUE,
        "d4f7a83866352629a9f42ef76a2f2c8d16baddf5336decf627bdaa3eb189cd81", code,
    )

    # Keep EDI/ESI from the real allocation producer. Only the cold slab is
    # supported. Its sole native publication owns the completed CPU backing.
    code = bytearray()
    app_failures = []
    for opcode, target in (
        (b"\x48\x83\x3d", pe_sym("AppAprStreamingSlabBase")),
        (b"\x48\x83\x3d", pe_sym("ArenaAttachGlobal595")),
        (b"\x48\x83\x3d", pe_sym("AppAprStreamingSlabCursor")),
        (b"\x80\x3d", pe_sym("AppAprStreamingSlabOwnershipFlags")),
        (b"\x83\x3d", pe_sym("AppAprStreamingSlabOutstandingReferences")),
    ):
        emit_rip(ARCHIVE_BACKING, opcode, target, b"\x00")
        reject_if(0x75)
    emit_rip(ARCHIVE_BACKING, b"\x48\x8d\x15", ARCHIVE_DEVICE)
    emit_rip(ARCHIVE_BACKING, b"\xff\x15", va + iat + 184)
    code.extend(bytes.fromhex("84c0"))
    reject_if(0x74)
    code.extend(bytes.fromhex("31dbb164"))
    emit_rip(ARCHIVE_BACKING, b"\x4c\x8d\x35", pe_sym("ArenaAttachTable230"))
    finish_archive_bridge(ARCHIVE_BACKING, ARCHIVE_BACKING_CONTINUE)
    replace_instructions(
        ARCHIVE_BACKING, ARCHIVE_BACKING_CONTINUE,
        "5533d9b5a529d8c83f917033f70dc18d168cb51b0ba99cc70a2b56ef9ea6bc3a", code,
    )

    def jump(base, target, opcode=b"\xe9"):
        code.extend(opcode + struct.pack("<i", target - (base + len(code) + len(opcode) + 4)))

    def emit_ymm_stack_moves(opcode, offset=0):
        for reg in range(16):
            code.extend(bytes((0xc4, 0xe1 if reg < 8 else 0x61, 0x7e, opcode, 0x84 + 8 * (reg % 8), 0x24)))
            code.extend(struct.pack("<I", offset + 32 * reg))

    def insert_fxdb_bridge(hook, original_bytes, thunk):
        size = len(original_bytes)
        patch = file_offset(hook, size)
        at = file_offset(thunk, len(code))
        if data[patch:patch + size] != original_bytes:
            raise ValueError(f"Unexpected FXDB loader at {hook:#x}")
        if data[at:at + len(code)] != b"\x90" * len(code):
            raise ValueError(f"No FXDB bridge space at {thunk:#x}")
        data[at:at + len(code)] = code
        data[patch:patch + size] = (
            b"\xe9" + struct.pack("<i", thunk - (hook + 5))
        ).ljust(size, b"\x90")

    # Preserve the actual file size and stream after the ordinary size method.
    # All named pointers are original loader locals or a checked retail class.
    full_effect = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4c89fe488d95d0feffff488b8d20feffff4189c0")
    emit_rip(full_effect, b"\x48\x8d\x3d", 0)
    emit_rip(full_effect, b"\x4c\x8d\x0d", pe_sym("ArenaAttachGlobal231"))
    emit_rip(full_effect, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_load_full_effect_member"))
    code.extend(bytes.fromhex("0fb6d84c89ff"))
    jump(full_effect, pe_sym("ArenaAttachSite232"), b"\xe8")  # both results close the original stream exactly once
    code.extend(bytes.fromhex("84db"))
    jump(full_effect, pe_sym("reference___stack_chk_guard_8548045"), b"\x0f\x84")
    code.extend(bytes.fromhex("31ffbe64000000"))
    emit_rip(full_effect, b"\xff\x15", pe_sym("EffectDatabaseLoadProgressCallback"))  # original terminal progress callback
    jump(full_effect, pe_sym("reference___stack_chk_guard_8548045"))
    scene_code.extend(code)

    size_suffix = bytes.fromhex("8b9d14feffff4863f0")
    code = bytearray.fromhex("83bd14feffff01")
    jump(FXDB_SIZE_THUNK, full_effect, b"\x0f\x84")
    code.extend(bytes.fromhex("504883ec084c89ff488db5d0feffff488b9520feffff8b8d14feffff4189c0"))
    emit_rip(FXDB_SIZE_THUNK, b"\x4c\x8d\x0d", pe_sym("ArenaAttachGlobal231"))
    emit_rip(FXDB_SIZE_THUNK, b"\xff\x15", va + iat + 192)
    code.extend(bytes.fromhex("4883c4085a84c07400"))
    size_failure = len(code) - 1
    code.extend(b"\x89\xd0" + size_suffix)
    jump(FXDB_SIZE_THUNK, FXDB_STREAM_SIZE + len(size_suffix))
    code[size_failure] = len(code) - size_failure - 1
    code.extend(bytes.fromhex("4c89ff"))
    jump(FXDB_SIZE_THUNK, pe_sym("ArenaAttachSite232"), b"\xe8")  # close open stream, no buffer allocated yet
    code.extend(b"\x31\xdb")
    jump(FXDB_SIZE_THUNK, pe_sym("reference___stack_chk_guard_8548045"))  # original cookie/false return
    insert_fxdb_bridge(FXDB_STREAM_SIZE, size_suffix, FXDB_SIZE_THUNK)

    # Retain exactly the bytes returned by the existing mounted-device read.
    # On error use the original stream cleanup and false result. On success
    # close the same stream and release its scratch buffer before the next gate.
    read_suffix = bytes.fromhex("4189472841894724")
    code = bytearray(read_suffix + bytes.fromhex("4c89ff89c68b9558feffff"))
    emit_rip(FXDB_READ_THUNK, b"\x0f\xb6\x0d", pe_sym("RetailFxdbExtendedStageGate"))
    emit_rip(FXDB_READ_THUNK, b"\xff\x15", va + iat + 200)
    code.extend(b"\x84\xc0")
    jump(FXDB_READ_THUNK, pe_sym("ArenaAttachSite240"), b"\x0f\x84")  # original buffer cleanup/false return
    emit_rip(FXDB_READ_THUNK, b"\x48\x8d\x3d", 0)  # relocated image base for the original seeds
    emit_rip(FXDB_READ_THUNK, b"\xff\x15", va + iat + 208)
    code.extend(b"\x84\xc0")
    jump(FXDB_READ_THUNK, pe_sym("ArenaAttachSite240"), b"\x0f\x84")
    code.extend(bytes.fromhex("4c89ff"))
    jump(FXDB_READ_THUNK, pe_sym("ArenaAttachSite232"), b"\xe8")
    code.extend(bytes.fromhex("488dbd50feffff"))
    jump(FXDB_READ_THUNK, pe_sym("ArenaAttachSite243"), b"\xe8")
    code.extend(bytes.fromhex("bb01000000"))  # complete CPU publication succeeded
    jump(FXDB_READ_THUNK, pe_sym("reference___stack_chk_guard_8548045"))  # original cookie and status return
    insert_fxdb_bridge(FXDB_BUFFERED_READ, read_suffix, FXDB_READ_THUNK)

    code = bytearray()
    emit_rip(IM_STARTUP_THUNK, b"\x48\x8d\x3d", 0)
    emit_rip(IM_STARTUP_THUNK, b"\xff\x15", va + iat + 216)
    code.extend(bytes.fromhex("84c07504cd410f0b"))
    jump(IM_STARTUP_THUNK, pe_sym("post_renderer_call_construct_auxiliary_targets"))
    insert_fxdb_bridge(pe_sym("initialize_auxiliary_shader_resource_and_state"), bytes.fromhex("e8093bfefb"), IM_STARTUP_THUNK)

    # Keep the original frame and parameter preparation. Transfer the four
    # semantic identities into the native owner instead of the guest slots.
    for start, end, digest in (
        (pe_sym("ConstructInitialAuxiliaryTargetViews"), AUXILIARY_INPUTS, "300962ebecdafa012ec26c7f8132ebf6006f1de20ef80c4579525026107e5528"),
        (pe_sym("ArenaAttachSite248"), pe_sym("StopBeforeLiveFirstAuxiliaryDefaultTextureProducer"), "f6422bca6ebd2b72120416ceaafad41770d737660157085866f896c876f0c135"),
    ):
        at = file_offset(start, end - start)
        if hashlib.sha256(data[at:at + end - start]).hexdigest() != digest:
            raise ValueError(f"Unexpected auxiliary CPU window at RVA {start:#x}")
    code = bytearray()
    emit_rip(AUXILIARY_INPUTS, b"\x48\x8b\x05", pe_sym("PrimTextureviewGuardSlot"))
    code.extend(bytes.fromhex("488b00488945d0"))
    emit_rip(AUXILIARY_INPUTS, b"\x48\x8d\x3d", 0)
    emit_rip(AUXILIARY_INPUTS, b"\xff\x15", va + iat + 224)
    code.extend(bytes.fromhex("84c07504cd410f0b31db"))
    jump(AUXILIARY_INPUTS, pe_sym("ArenaAttachSite248"))
    replace_instructions(
        AUXILIARY_INPUTS, pe_sym("ArenaAttachSite248"),
        "4ee7626ddb8675172b0eaa98efd6b22829efab417e6b590889e1ca534117f5b0", code,
    )

    # Keep the original argument construction and return address. The seventh
    # bridge argument points at the original stack args and the eighth is
    # the current image base. The native owner replaces each guest store.
    code = bytearray(bytes.fromhex("4883ec18488d44242048890424"))
    emit_rip(DEFAULT_TEXTURE_THUNK, b"\x48\x8d\x05", 0)
    code.extend(bytes.fromhex("4889442408"))
    emit_rip(DEFAULT_TEXTURE_THUNK, b"\xff\x15", va + iat + 232)
    code.extend(bytes.fromhex("4883c41884c07504cd410f0bc3"))
    at = file_offset(DEFAULT_TEXTURE_THUNK, len(code))
    if data[at:at + len(code)] != b"\x90" * len(code):
        raise ValueError("No guarded default texture bridge space")
    data[at:at + len(code)] = code
    for call, call_bytes, store, store_bytes in (
        (pe_sym("StopBeforeLiveFirstAuxiliaryDefaultTextureProducer"), "e8aa390000", pe_sym("PublishRetailOptionalImImageFromAuxiliaryProducer"), "4889055a5aba0c"),
        (pe_sym("UploadLiveRetailDefaultWhiteZeroAlpha2d"), "e86a390000", pe_sym("StoreOriginalRetailDefaultWhiteZeroAlpha2d"), "488905255aba0c"),
        (pe_sym("UploadLiveRetailDefaultBlackOpaque2d"), "e820390000", pe_sym("StoreOriginalRetailDefaultBlackOpaque2d"), "488905d859ba0c"),
        (pe_sym("UploadLiveRetailDefaultBlackOpaqueUint2d"), "e8e0380000", pe_sym("StoreOriginalRetailDefaultBlackOpaqueUint2d"), "488905e6d6800c"),
        (pe_sym("UploadLiveRetailDefaultTransparentBlack2d"), "e899380000", pe_sym("StoreOriginalRetailDefaultTransparentBlack2d"), "488905558cbb0c"),
        (pe_sym("UploadLiveRetailDefaultGrayOpaque2d"), "e855380000", pe_sym("StoreOriginalRetailDefaultGrayOpaque2d"), "4889056fd6800c"),
        (pe_sym("UploadLiveRetailDefaultZeroScalar2d"), "e80a380000", pe_sym("StoreOriginalRetailDefaultZeroScalar2d"), "488905fed5800c"),
        (pe_sym("UploadLiveRetailDefaultOneScalar2d"), "e8c6370000", pe_sym("StoreOriginalRetailDefaultOneScalar2d"), "488905c0d5800c"),
        (pe_sym("UploadLiveRetailDefaultWhite3d"), "e87b370000", pe_sym("StoreOriginalRetailDefaultWhite3d"), "4889050fb6970c"),
        (pe_sym("UploadLiveRetailDefaultBlackOpaque3d"), "e837370000", pe_sym("StoreOriginalRetailDefaultBlackOpaque3d"), "48890547d5800c"),
        (pe_sym("UploadLiveRetailDefaultTransparentBlack3d"), "e8f7360000", pe_sym("StoreOriginalRetailDefaultTransparentBlack3d"), "48890507d5800c"),
        (pe_sym("UploadLiveRetailDefaultMidRedGreenBlueOne2d"), "e8af360000", pe_sym("StoreOriginalRetailDefaultMidRedGreenBlueOne2d"), "48890553ba970c"),
        (pe_sym("UploadLiveRetailDefaultAllOnesScalar2d"), "e86b360000", pe_sym("StoreOriginalRetailDefaultAllOnesScalar2d"), "488905f5d4800c"),
        (pe_sym("ReachFirstRetailSampledCubeInputAfterAuxiliaryPair"), "e8a0330000", pe_sym("StoreOriginalRetailDefaultBlackCube"), "488905c6d1800c"),
        (pe_sym("UploadLiveRetailDefaultBlackArray6"), "e824330000", pe_sym("StoreOriginalRetailDefaultBlackArray6"), "48890552d1800c"),
        (pe_sym("UploadLiveRetailDefaultWhiteCube"), "e8d9320000", pe_sym("StoreOriginalRetailDefaultWhiteCube"), "4889050fd1800c"),
        (pe_sym("UploadLiveRetailDefaultWhiteArray6"), "e85d320000", pe_sym("StoreOriginalRetailDefaultWhiteArray6"), "48890591d0800c"),
        (pe_sym("UploadLiveRetailDefaultWhiteCubeArray"), "e8ea310000", pe_sym("StoreOriginalRetailDefaultWhiteCubeArray"), "4889052fd0800c"),
        (pe_sym("UploadLiveRetailDefaultBlackCubeArray"), "e880310000", pe_sym("StoreOriginalRetailDefaultBlackCubeArray"), "488905cccf800c"),
        (pe_sym("UploadLiveRetailDefaultBlueArray2"), "e813310000", pe_sym("StoreOriginalRetailDefaultBlueArray2"), "4889057fcf800c"),
        (pe_sym("UploadLiveRetailDefaultWhiteSrgb1d"), "e87b300000", pe_sym("StoreOriginalRetailDefaultWhiteSrgb1d"), "48890514cf800c"),
    ):
        for rva, original in ((call, call_bytes), (store, store_bytes)):
            expected = bytes.fromhex(original)
            at = file_offset(rva, len(expected))
            if data[at:at + len(expected)] != expected:
                raise ValueError(f"Unexpected default texture operation at {rva:#x}")
        at = file_offset(call + 1, 4)
        struct.pack_into("<i", data, at, DEFAULT_TEXTURE_THUNK - call - 5)
        if store != pe_sym("StoreOriginalRetailDefaultAllOnesScalar2d"):  # last store is removed with the capability lookup below
            at = file_offset(store, 7)
            data[at:at + 7] = b"\x90" * 7

    # Query the selected native adapter, then retain retail construction of
    # both descriptors and their clear values. The native mode in AL replaces
    # the retired comparison input. No guest capability object is synthesized.
    sample_producer = pe_sym("StopBeforeAuxiliaryAdapterCapabilityRead")
    code = bytearray()
    emit_rip(sample_producer, b"\x48\x8d\x3d", 0)
    emit_rip(sample_producer, b"\xff\x15", va + iat + 240)
    code.extend(bytes.fromhex("84c07504cd410f0b"))
    jump(sample_producer, pe_sym("ResumeRetailAttachmentDescriptorAssemblyWithNativeMode"))
    # This span includes the last default's guest store, still stock here.
    replace_instructions(
        sample_producer, pe_sym("ResumeRetailAttachmentDescriptorAssemblyWithNativeMode"),
        "83da07ff95eaeede4ed3398cc882c6894836d3a224052fcbdea6333ed22954c6", code,
    )
    at = file_offset(pe_sym("auxiliary_target_compare_sample_capability"), 7)
    if data[at:at + 7] != bytes.fromhex("83b9c404000008"):
        raise ValueError("Unexpected auxiliary capability comparison")
    data[at:at + 7] = bytes.fromhex("3c039090909090")
    for rva, original in ((pe_sym("create_initial_auxiliary_color_backing"), "e874350000"), (pe_sym("create_initial_auxiliary_depth_backing"), "e835350000")):
        at = file_offset(rva, 5)
        if data[at:at + 5] != bytes.fromhex(original):
            raise ValueError(f"Unexpected auxiliary attachment call at {rva:#x}")
        struct.pack_into("<i", data, at + 1, DEFAULT_TEXTURE_THUNK - rva - 5)
    for rva, original in ((pe_sym("StoreRetailAuxiliaryColorBacking"), "488905d5d3800c"), (pe_sym("publish_initial_auxiliary_depth_view"), "4889055cd3800c")):
        at = file_offset(rva, 7)
        if data[at:at + 7] != bytes.fromhex(original):
            raise ValueError(f"Unexpected auxiliary attachment store at {rva:#x}")
        data[at:at + 7] = b"\x90" * 7
    code = bytearray()
    jump(pe_sym("ArenaAttachSite253"), pe_sym("RejoinRetailCpuTexturePrepAfterNativeAuxiliaryPair"))
    replace_instructions(
        pe_sym("ArenaAttachSite253"), pe_sym("RejoinRetailCpuTexturePrepAfterNativeAuxiliaryPair"),
        "24d778c0bf25f483f6b3736582afdd4f6de5fe33230c1a6a31ddee85c6634e08", code,
    )

    # Keep both real stack frames. The first call publishes the resource tail,
    # then the stock cookie and RET run before the caller publishes early im.
    for start, end, import_slot, digest in (
        (pe_sym("StopBeforeRetailDefaultViewConsumersAfterLiveUploads"), pe_sym("reference___stack_chk_guard_1bc4e60"), 248, "3477263994521b92587b27c0dce1abad477c38b8abd7eb6b7dcdce4c3e5b6dec"),
        (pe_sym("resolve_im_effect_again_after_auxiliary_owner"), pe_sym("GuardNextRetailPostTailInitializer"), 256, "779e27890d3f1f436c831a1edee77075ffdc40eccd496f4d6749567a30f60ce3"),
    ):
        code = bytearray()
        emit_rip(start, b"\x48\x8d\x3d", 0)
        emit_rip(start, b"\xff\x15", va + iat + import_slot)
        code.extend(bytes.fromhex("84c07504cd410f0b"))
        jump(start, end)
        replace_instructions(start, end, digest, code)
    at = file_offset(pe_sym("reference___stack_chk_guard_1bc4e60"), 0x27)
    if hashlib.sha256(data[at:at + 0x27]).hexdigest() != (
        "0635139d42cff59968700f027ae9d368b2aaff1775d01de4b8600179d0078917"
    ):
        raise ValueError("Unexpected original default-resource epilogue")

    # Keep the original root-owner call and frame. The guarded stock CPU
    # memset and table transforms stay live. The guest callbacks stay cold.
    for lo, hi, digest in (
        (pe_sym("InitializeRetailPostTailCallbacksAndCpuState"), pe_sym("CreateLiveNativeSixPostDefaultRootBackings"), "2790da4855b80d5ba957f264b7e9005711756e575948a7d1e1577ef845ed5156"),
        (pe_sym("ResumeLivePostDefaultCpuTableTransform"), pe_sym("FinalizeLivePostDefaultReflectionAtNativeBridge"), "d12cfac09a572573c9d7119f47117bda7c080d662614244ef086c58a6cbaed77"),
        (pe_sym("CheckRetailRootsOwnerCookieAfterReflection"), pe_sym("ArenaAttachSite658"), "b68986efe15c1ace2c1bea61ee12f04d976f969fd9ddcc5996f7d28cb0a3cd5e"),
        (pe_sym("GuardNextRetailPostTailInitializer"), pe_sym("ArenaAttachAnchor1364"), "7b6b85f7ff62c345ce8d00604a63344d56e2a79401cad70c5381f0e1ffc4f90c"),
        (pe_sym("TransformRetailPostDefaultContextCpuTables"), pe_sym("ArenaAttachSite662"), "70ceb6ab5a2bd252fa79d1106078d7626fcfe236bfcf97667cbe4e89a18a0501"),
        (pe_sym("ArenaAttachSite663"), pe_sym("ArenaAttachSite664"), "8d7fb62219c8e4205d7aa962d26c5e3d686c05b669310f787ddd2106d130ee85"),
        (pe_sym("ArenaAttachSite665"), pe_sym("ArenaAttachSite666"), "bf269517a3e31414d93d7cd71542f86df3f1a6791ce870347628ed0165075534"),
        (pe_sym("ArenaAttachSite667"), pe_sym("ArenaAttachSite668"), "51a467eeb989e958a0c4b6efaa178cfe3a23ec639d2a08519912078cdee29da1"),
    ):
        at = file_offset(lo, hi - lo)
        if hashlib.sha256(data[at:at + hi - lo]).hexdigest() != digest:
            raise ValueError(f"Unexpected post-default CPU sequence at RVA {lo:#x}")
    for rva in (pe_sym("PublishRetailPostDefaultFirstCallback"), pe_sym("PublishRetailPostDefaultSecondCallback"), pe_sym("PublishRetailPostDefaultThirdCallback"), pe_sym("PublishRetailPostDefaultFourthCallback")):
        at = file_offset(rva, 7)
        data[at:at + 7] = b"\x90" * 7

    root_cut = pe_sym("CreateLiveNativeSixPostDefaultRootBackings")
    code = bytearray(bytes.fromhex("65488b042558000000"))
    emit_rip(root_cut, b"\x8b\x0d", ANYPS5_TLS_INDEX_RVA)
    code.extend(bytes.fromhex("488b34c84881c640130000"))
    emit_rip(root_cut, b"\x48\x8d\x3d", 0)
    emit_rip(root_cut, b"\xff\x15", va + iat + 264)
    code.extend(bytes.fromhex("84c07504cd410f0b"))
    jump(root_cut, pe_sym("ResumeLivePostDefaultCpuTableTransform"))
    replace_instructions(
        root_cut, pe_sym("ResumeLivePostDefaultCpuTableTransform"),
        "986291340d30fee9cda472386738015d071d6636335f586286284081b4722717", code,
    )
    reflected_cut = pe_sym("FinalizeLivePostDefaultReflectionAtNativeBridge")
    code = bytearray()
    emit_rip(reflected_cut, b"\x48\x8d\x3d", 0)
    emit_rip(reflected_cut, b"\xff\x15", va + iat + 272)
    code.extend(bytes.fromhex("84c07504cd410f0b"))
    jump(reflected_cut, pe_sym("CheckRetailRootsOwnerCookieAfterReflection"))
    replace_instructions(
        reflected_cut, pe_sym("CheckRetailRootsOwnerCookieAfterReflection"),
        "bf2b60a2f0c6caa264ab5f9c87ae843b385d7606772d2eb2f4135dbe1f0966a5", code,
    )

    def app_code_cave(start, end, buffer=None):
        replacement = code if buffer is None else buffer
        at = file_offset(start, len(replacement))
        if start + len(replacement) > end or data[at:at + len(replacement)] != b"\x90" * len(replacement):
            raise ValueError(f"No guarded app state bridge space at {start:#x}")
        data[at:at + len(replacement)] = replacement

    def app_retarget(site, original, target, opcode):
        expected = bytes.fromhex(original)
        at = file_offset(site, len(expected))
        if data[at:at + len(expected)] != expected:
            raise ValueError(f"Unexpected app instructions at {site:#x}")
        data[at:at + len(expected)] = (
            opcode + struct.pack("<i", target - site - 5)
        ).ljust(len(expected), b"\x90")

    # The preceding CMP at ELF 06F78057 feeds the original secondary branch.
    # Preserve its flags across the native query as well as SysV alignment.
    extent_thunk = pe_sym("ArenaExtentThunk")
    code = bytearray(bytes.fromhex("9c4883ec08"))
    emit_rip(extent_thunk, b"\x48\x8d\x3d", 0)
    emit_rip(extent_thunk, b"\xff\x15", va + iat + 280)
    code.extend(bytes.fromhex("4883c4084885c0740d48898538ffffff9d"))
    jump(extent_thunk, pe_sym("BranchRetailAppSettingsSecondaryExtentPath"))
    code.extend(bytes.fromhex("cd410f0b"))
    app_code_cave(extent_thunk, pe_sym("ArenaAttachSite268"))
    app_retarget(pe_sym("ReadRetailPrimaryExtentInsideAppSettings"), "488b01488b4008c5f96e4038c4e27933c0c5f9d68538ffffff",
                 extent_thunk, b"\xe9")

    early_settings_return = pe_sym("ArenaEarlySettingsReturn")
    app_settings_return = pe_sym("ArenaAppSettingsReturn")
    app_callback_return = pe_sym("ArenaAppCallbackReturn")

    def app_parent(base, target, indirect=False):
        emit_rip(base, b"\x4c\x8d\x15", target)
        code.extend(bytes.fromhex("4d395308" if indirect else "4c395508"))

    quality_live.install(scene_code, scene_code_rva,
                         va + iat + 8 * names.index(quality_live.EXPORT),
                         read_instructions, app_retarget)

    def recurring_or_b8(base, *, indirect=False, color=False):
        app_parent(base, app_settings_return, indirect=indirect)
        code.extend(b"\x74\x00")
        native = len(code) - 1
        app_parent(base, quality_live.UPDATE_RETURN, indirect=indirect)
        reject_if(0x75)
        quality_live.owner_guard(base, code, emit_rip, reject_if, color=color)
        code[native] = len(code) - native - 1

    # Each scoped thunk retains the verified early updater's stock path.
    # A guest callback reaches the native branches only from the actual B8 frame.
    ratio_thunk = scene_code_rva + len(scene_code)
    code = bytearray(bytes.fromhex("31f6eb05be01000000"))
    app_failures = []
    native_ratio = []
    for parent in (app_settings_return, app_callback_return):
        app_parent(ratio_thunk, parent)
        code.extend(b"\x74\x00")
        native_ratio.append(len(code) - 1)
    app_parent(ratio_thunk, early_settings_return)
    code.extend(b"\x75\x00")
    ratio_recurring = len(code) - 1
    code.extend(bytes.fromhex("85f6"))
    jump(ratio_thunk, pe_sym("GetRetailDisplayHeightRatioInput"), b"\x0f\x85")
    jump(ratio_thunk, pe_sym("GetRetailDisplayWidthRatioInput"))
    code[ratio_recurring] = len(code) - ratio_recurring - 1
    app_parent(ratio_thunk, quality_live.UPDATE_RETURN)
    reject_if(0x75)
    quality_live.owner_guard(ratio_thunk, code, emit_rip, reject_if)
    for offset in native_ratio:
        code[offset] = len(code) - offset - 1
    code.extend(bytes.fromhex("4883ec08"))
    emit_rip(ratio_thunk, b"\x48\x8d\x3d", 0)
    emit_rip(ratio_thunk, b"\xff\x15", va + iat + 288)
    code.extend(bytes.fromhex("4883c40885c0"))
    reject_if(0x74)
    code.extend(bytes.fromhex("c5f96ec0c3"))
    for offset in app_failures:
        code[offset] = len(code) - offset - 1
    code.extend(bytes.fromhex("cd410f0b"))
    scene_code.extend(code)
    for rva, original, axis_entry in (
        (pe_sym("ResolveRetailAppDisplayPolicyInputs"), "e88899acfc", 0), (pe_sym("GetAppB8EffectiveHeightMetric"), "e8db9aacfc", 4),
        (pe_sym("GetSecondRetailAppWidthRatioInput"), "e8e5dcacff", 0), (pe_sym("GetSecondRetailAppHeightRatioInput"), "e838deacff", 4),
    ):
        app_retarget(rva, original, ratio_thunk + axis_entry, b"\xe8")

    # Keep the stock traversal and original arguments after checking the B8
    # listener chain and the branch inputs of its four real callbacks.
    listener_thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    app_failures = []
    app_parent(listener_thunk, early_settings_return)
    jump(listener_thunk, pe_sym("WalkRetailAppSettingsListeners"), b"\x0f\x84")
    recurring_or_b8(listener_thunk)
    code.extend(bytes.fromhex("5756524889d14889f24889fe"))
    emit_rip(listener_thunk, b"\x48\x8d\x3d", 0)
    emit_rip(listener_thunk, b"\xff\x15", va + iat + 312)
    code.extend(bytes.fromhex("5a5e5f84c0"))
    reject_if(0x74)
    jump(listener_thunk, pe_sym("WalkRetailAppSettingsListeners"))
    for offset in app_failures:
        code[offset] = len(code) - offset - 1
    code.extend(bytes.fromhex("cd410f0b"))
    scene_code.extend(code)
    app_retarget(pe_sym("NotifyLiveRetailAppSettingsListeners"), "e839a2c3fe", listener_thunk, b"\xe8")

    mode_cut = scene_code_rva + len(scene_code)
    code = bytearray()
    app_failures = []
    app_parent(mode_cut, early_settings_return)
    code.extend(b"\x75\x00")
    b8_mode = len(code) - 1
    code.extend(bytes.fromhex("4584f6"))
    jump(mode_cut, pe_sym("ResolveRetailB8RequestedDisplayMode"), b"\x0f\x84")
    jump(mode_cut, pe_sym("ReselectAdapterOnEarlyAppSettingsRoute"))
    code[b8_mode] = len(code) - b8_mode - 1
    recurring_or_b8(mode_cut)
    code.extend(bytes.fromhex("4584f6"))
    reject_if(0x75)
    code.extend(bytes.fromhex("4889de"))
    emit_rip(mode_cut, b"\x48\x8d\x3d", 0)
    emit_rip(mode_cut, b"\xff\x15", va + iat + 296)
    code.extend(bytes.fromhex("84c0"))
    reject_if(0x74)
    finish_archive_bridge(mode_cut, pe_sym("RejoinRetailAppExtentPublicationAfterModePolicy"))
    scene_code.extend(code)
    app_retarget(pe_sym("ContinueRetailSettingsFromScopedListenerWalk"), "4584f67460", mode_cut, b"\xe9")
    at = file_offset(pe_sym("ResolveRetailB8RequestedDisplayMode"), 0x58)
    if hashlib.sha256(data[at:at + 0x58]).hexdigest() != (
        "427ad55e16d56a3fe1a42b718ac88cb8f5fbf379b66268d0117772c745345ff5"
    ):
        raise ValueError("Unexpected original app mode validation window")

    policy_thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    app_failures = []
    app_parent(policy_thunk, pe_sym("ArenaAttachSite280"))
    reject_if(0x75)
    code.extend(bytes.fromhex("4c8b5d00"))
    app_parent(policy_thunk, early_settings_return, indirect=True)
    jump(policy_thunk, pe_sym("ArenaAttachSite281"), b"\x0f\x84")
    recurring_or_b8(policy_thunk, indirect=True, color=True)
    code.extend(bytes.fromhex("4889de4883ec08"))
    emit_rip(policy_thunk, b"\x48\x8d\x3d", 0)
    emit_rip(policy_thunk, b"\xff\x15", va + iat + 304)
    code.extend(bytes.fromhex("4883c40884c0"))
    reject_if(0x74)
    code.extend(bytes.fromhex("31c0c3"))
    for offset in app_failures:
        code[offset] = len(code) - offset - 1
    code.extend(bytes.fromhex("cd410f0b"))
    scene_code.extend(code)
    app_retarget(pe_sym("QueryNativeSurfacePolicyFromRetailAppSettings"), "e8ef000000", policy_thunk, b"\xe8")

    # The stock outer helper remains on the stack for both callers; identify
    # the admitted regular call by its own original return address.
    frame_begin = pe_sym("begin_frame_recording_and_prior_timing_block")
    regular_begin = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4889de")
    emit_rip(regular_begin, b"\x48\x8d\x3d", 0)
    emit_rip(regular_begin, b"\x48\x8d\x15", pe_sym("ThirdFinishTickRva"))
    emit_rip(regular_begin, b"\xff\x15",
             va + iat + 8 * names.index(b"skylinevice_begin_regular_frame"))
    code.extend(bytes.fromhex("83f801"))  # only status 1 begins recording
    jump(regular_begin, pe_sym("test_startup_render_mode_for_auxiliary_branch"), b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))  # -1 is a diagnostic stop
    # Busy preserves the inner cookie and the stock outer AL-false edge.
    code.extend(bytes.fromhex("498b0424483b45d8"))
    jump(regular_begin, pe_sym("ArenaAttachSite285"), b"\x0f\x85")
    code.extend(bytes.fromhex("31c0"))
    jump(regular_begin, pe_sym("ArenaAttachSite286"))
    scene_code.extend(code)

    inner_dispatch = scene_code_rva + len(scene_code)
    code = bytearray()
    app_failures = []
    app_parent(inner_dispatch, pe_sym("test_first_frame_preparation_result"))
    reject_if(0x75)
    code.extend(bytes.fromhex("4c8b5d00"))
    app_parent(inner_dispatch, pe_sym("CheckAdmittedRetailRegularFrameBeginResult"), indirect=True)
    jump(inner_dispatch, regular_begin, b"\x0f\x84")
    app_parent(inner_dispatch, pe_sym("test_frame_setup_result_before_primary_target_preparation"), indirect=True)
    reject_if(0x75)
    code.extend(bytes.fromhex("4889de"))
    emit_rip(inner_dispatch, b"\x48\x8d\x3d", 0)
    emit_rip(inner_dispatch, b"\x48\x8d\x15", pe_sym("ThirdFinishTickRva"))
    emit_rip(inner_dispatch, b"\xff\x15", va + iat + 320)
    code.extend(bytes.fromhex("84c0"))
    jump(inner_dispatch, pe_sym("test_startup_render_mode_for_auxiliary_branch"), b"\x0f\x85")
    code.extend(bytes.fromhex("498b0424483b45d8"))
    jump(inner_dispatch, pe_sym("ArenaAttachSite285"), b"\x0f\x85")
    code.extend(bytes.fromhex("31c0"))
    jump(inner_dispatch, pe_sym("ArenaAttachSite286"))
    for offset in app_failures:
        code[offset] = len(code) - offset - 1
    code.extend(b"\x0f\x0b")
    scene_code.extend(code)
    code = bytearray()
    jump(frame_begin, inner_dispatch)
    replace_instructions(
        frame_begin, pe_sym("test_startup_render_mode_for_auxiliary_branch"),
        "27fcb80d3bd74da2bbaa8eff3a21aa125daaadc341b188beee375c6998bf7eaf", code,
    )
    for site, expected in (
        (pe_sym("enter_first_frame_recording_and_attachment_preparation"), "e8e2bd7ffe"),
        (pe_sym("ThirdFinishTickRva"), "ff25d23a4801"),
        (pe_sym("AcquireRetailRegularFrameAdmission"), "f00fb10dd324e709"),
        (pe_sym("BeginAdmittedRetailRegularFrame"), "e848ff040284c00f8429090000"),
        (pe_sym("ReleaseRetailRegularFrameAdmissionAfterFailure"), "f00fb11d881be709"),
    ):
        anchor = bytes.fromhex(expected)
        at = file_offset(site, len(anchor))
        if data[at:at + len(anchor)] != anchor:
            raise ValueError(f"Unexpected frame admission anchor at {site:#x}")

    # Translate only the initial marker-free native frame. Keep the actual
    # stock scheduler route, and authenticate its enabled clock path again
    # after the epoch-pair helper returns.
    marker_cut = pe_sym("GuardContextImmediatelyAfterRetailBeginSuccess")
    clock_thunk = pe_sym("ArenaClockThunk")
    code = bytearray(bytes.fromhex("88854fffffff31f6"))
    emit_rip(marker_cut, b"\x48\x8d\x3d", 0)
    emit_rip(marker_cut, b"\xff\x15", va + iat + 328)
    code.extend(bytes.fromhex("84c07504cd410f0b31db"))
    jump(marker_cut, pe_sym("RejoinRetailSchedulerAfterValidatedAbsentMarker"))
    # RBX is only the private stock context scratch in the scheduler. No
    # guest context exists here; the binding half remains guarded.
    code.extend(b"\x90" * (clock_thunk - marker_cut - len(code)))
    code.extend(bytes.fromhex("4883ec08be01000000"))
    emit_rip(marker_cut, b"\x48\x8d\x3d", 0)
    emit_rip(marker_cut, b"\xff\x15", va + iat + 328)
    code.extend(bytes.fromhex("4883c40884c07504cd410f0b"))
    jump(marker_cut, pe_sym("ArenaAttachSite296"))
    replace_instructions(
        marker_cut, pe_sym("RejoinRetailSchedulerAfterValidatedAbsentMarker"),
        "114d80f4a7e3fd0527ea37e27283ec56c6ca728736ef63a707f711ecb326d42e", code,
    )
    app_retarget(pe_sym("GuardEnabledRetailSchedulerBeforeOriginalCall"), "e8eb2c0c02", clock_thunk, b"\xe8")

    # Lower the cold-hook CPU table and constant publication up to the
    # independent rotating-root bind. Read the actual worker's relinked TLS.
    frame_constants = pe_sym("GuardRetailFrameContextBeforeDirtyUpdates")
    code = bytearray(bytes.fromhex("65488b042558000000"))
    emit_rip(frame_constants, b"\x8b\x0d", ANYPS5_TLS_INDEX_RVA)
    code.extend(bytes.fromhex("488b34c84881c640130000"))
    emit_rip(frame_constants, b"\x48\x8d\x3d", 0)
    emit_rip(frame_constants, b"\xff\x15", va + iat + 336)
    code.extend(bytes.fromhex("84c07504cd410f0b"))
    jump(frame_constants, pe_sym("GuardRetailFrameRootBindingBeforeDereference"))
    replace_instructions(
        frame_constants, pe_sym("GuardRetailFrameRootBindingBeforeDereference"),
        "fc6a937a06c54e46d07b5e9c0dc04baadda364141fc1bf7a3eb24c273b7a64e0", code,
    )

    # Bind the three owner-scoped rotating ranges and consume a genuine
    # semantic miss before the stock compute/copy selection and cookie.
    frame_roots = pe_sym("GuardRetailFrameRootBindingBeforeDereference")
    code = bytearray(bytes.fromhex("65488b042558000000"))
    emit_rip(frame_roots, b"\x8b\x0d", ANYPS5_TLS_INDEX_RVA)
    code.extend(bytes.fromhex("488b34c84881c640130000"))
    emit_rip(frame_roots, b"\x48\x8d\x3d", 0)
    emit_rip(frame_roots, b"\xff\x15", va + iat + 344)
    code.extend(bytes.fromhex("84c07504cd410f0b"))
    jump(frame_roots, pe_sym("GuardRetailFrameOptionalComputeHook"))
    replace_instructions(
        frame_roots, pe_sym("GuardRetailFrameOptionalComputeHook"),
        "7b9d0e09007e2dfb9a6ee5377f903da7db713eabf3b5a1d2459be84612bcecef", code,
    )

    # The stock AL test stays above selection of the actual primary backend.
    primary = pe_sym("GuardRetailPrimaryViewBeforeSelection")
    code = bytearray()
    emit_rip(primary, b"\x48\x8d\x3d", 0)
    emit_rip(primary, b"\xff\x15", va + iat + 352)
    code.extend(bytes.fromhex("84c07504cd410f0b"))
    jump(primary, pe_sym("GuardRetailHookAfterPrimaryPrepare"))
    replace_instructions(
        primary, pe_sym("GuardRetailHookAfterPrimaryPrepare"),
        "b5c3dff2f3b9b5ee314bfc2453988dca1ba33f2c8c86dca80a08842bd335d7e6", code,
    )

    # Keep the actual CPU camera selector and the original call/return edge.
    camera_select = pe_sym("GuardRetailHookAfterPrimaryPrepare")
    code = bytearray(bytes.fromhex("65488b042558000000"))
    emit_rip(camera_select, b"\x8b\x0d", ANYPS5_TLS_INDEX_RVA)
    code.extend(bytes.fromhex("488b34c84881c640130000"))
    emit_rip(camera_select, b"\x48\x8d\x3d", 0)
    emit_rip(camera_select, b"\xff\x15", va + iat + 360)
    code.extend(bytes.fromhex("4885c07504cd410f0b4889c7be0100000031db4531f6"))
    jump(camera_select, pe_sym("activate_indexed_startup_camera_for_worker"))
    replace_instructions(
        camera_select, pe_sym("activate_indexed_startup_camera_for_worker"),
        "39919162d28264e6e9359716319ae1b43c13e55ba4d14c9046f4dcfe036e5a3d", code,
    )

    def camera_bridge(start, operation):
        code = bytearray(bytes.fromhex("4889fa4189f065488b042558000000"))
        emit_rip(start, b"\x8b\x0d", ANYPS5_TLS_INDEX_RVA, buffer=code)
        code.extend(bytes.fromhex("488b34c84881c6401300004489c1"))
        code.extend(b"\x41\xb8" + struct.pack("<I", operation))
        emit_rip(start, b"\x48\x8d\x3d", 0, buffer=code)
        emit_rip(start, b"\xff\x15", va + iat + 368, buffer=code)
        code.extend(bytes.fromhex("4883f8ff7504cd410f0b"))
        return code

    def camera_thunk(start, end, operation):
        bridge = camera_bridge(start + 4, operation)
        code = bytearray(bytes.fromhex("4883ec08")) + bridge
        code.extend(bytes.fromhex("4883c408c3"))
        app_code_cave(start, end, code)

    camera_activate = pe_sym("ArenaCameraActivate")
    camera_thunk(camera_activate, pe_sym("GuardRetailHookAfterPrimaryPrepare"), 0)
    app_retarget(pe_sym("activate_indexed_startup_camera_for_worker"), "e8631d1df9", camera_activate, b"\xe8")

    worker_defaults = pe_sym("GuardAfterActualCameraActivationBeforeState")
    code = bytearray(bytes.fromhex("65488b042558000000"))
    emit_rip(worker_defaults, b"\x8b\x0d", ANYPS5_TLS_INDEX_RVA)
    code.extend(bytes.fromhex("488b34c84881c640130000"))
    emit_rip(worker_defaults, b"\x48\x8d\x3d", 0)
    emit_rip(worker_defaults, b"\xff\x15", va + iat + 376)
    code.extend(bytes.fromhex("84c07504cd410f0b"))
    jump(worker_defaults, pe_sym("SelectSecondCameraAfterFirstPublication"))
    replace_instructions(
        worker_defaults, pe_sym("SelectSecondCameraAfterFirstPublication"),
        "d4b17e397b59ecdd6d9cda45f177587f813bd591cadd916214b8b8f8da98e901", code,
    )

    # Keep the second helper's CPU projection body, cookie and restoration
    # epilogue. Resolve the bounded selector before its original indexed load.
    temporary_camera = pe_sym("ArenaTemporaryCamera")
    code = bytearray(bytes.fromhex("31ffbe01000000"))
    code.extend(camera_bridge(temporary_camera + len(code), 1))
    jump(temporary_camera, pe_sym("ArenaAttachSite315"))
    replace_instructions(
        temporary_camera, pe_sym("ArenaAttachSite315"),
        "698ccc953e4a4939a078a7d5f3b422403d54d320e29cf05778ed038134a2d6c6", code,
    )
    camera_refresh = pe_sym("ArenaCameraRefresh")
    camera_restore = pe_sym("ArenaCameraRestore")
    camera_thunk(camera_refresh, camera_restore, 2)
    camera_thunk(camera_restore, pe_sym("ArenaFrameFinish"), 3)
    app_retarget(pe_sym("ArenaAttachAnchor318"), "e8160e0000", camera_refresh, b"\xe8")
    app_retarget(pe_sym("RestorePreviousRetailCameraThroughOriginalTailCall"), "e906d57dfe", camera_restore, b"\xe9")

    frame_mode = pe_sym("GuardAfterSecondCameraRestoration")
    code = bytearray()
    emit_rip(frame_mode, b"\x48\x8d\x3d", 0)
    emit_rip(frame_mode, b"\xff\x15", va + iat + 384)
    code.extend(bytes.fromhex("84c07504cd410f0b"))
    jump(frame_mode, pe_sym("GuardWarmRetailSchedulerTailAfterModeChange"))
    replace_instructions(
        frame_mode, pe_sym("GuardWarmRetailSchedulerTailAfterModeChange"),
        "9b00b2862d2049cbf59bb1e4fbbef13352c20470e58dc5f4f8d10b57943469c3", code,
    )

    frame_finish = pe_sym("ArenaFrameFinish")
    code = bytearray(bytes.fromhex("4883ec084889fe"))
    emit_rip(frame_finish, b"\x48\x8d\x3d", 0)
    emit_rip(frame_finish, b"\x48\x8d\x15", pe_sym("ThirdFinishTickRva"))
    emit_rip(frame_finish, b"\xff\x15", va + iat + 392)
    code.extend(bytes.fromhex("84c075040f0b90904883c408c3"))
    post_present_im = pe_sym("ArenaPostPresentIm")
    app_code_cave(frame_finish, post_present_im)
    app_retarget(pe_sym("EnterRetailSuccessfulWorkerFrameTail"), "e89885abfa", frame_finish, b"\xe8")

    # Replace the worker's im producer as a unit. Keep its missing-effect
    # startup failure and the original successor, including semaphore setup.
    code = bytearray(bytes.fromhex("4883ec08"))
    emit_rip(post_present_im, b"\xff\x15", va + iat + 8 * names.index(
        b"skylinevice_bind_post_present_im"
    ))
    code.extend(bytes.fromhex("84c07504cd410f0b4883c408c3"))
    app_code_cave(post_present_im, pe_sym("ArenaPostSemaphoreColors"))
    app_retarget(pe_sym("InitializeRetailPostFrameEffectSemantics"), "e8ac109efc", post_present_im, b"\xe8")

    # Keep the CPU pool allocations and record writes surrounding this call.
    post_semaphore_colors = pe_sym("ArenaPostSemaphoreColors")
    code = bytearray(bytes.fromhex("4883ec08"))
    emit_rip(post_semaphore_colors, b"\x48\x8d\x3d", 0)
    emit_rip(post_semaphore_colors, b"\xff\x15", va + iat + 8 * names.index(
        b"skylinevice_register_post_semaphore_colors"
    ))
    code.extend(bytes.fromhex("84c075020f0b4883c408c3"))
    app_code_cave(post_semaphore_colors, pe_sym("ArenaAttachSite326"))
    app_retarget(pe_sym("CreateRetailPostSemaphoreBlendState"), "e8fb82b1fd", post_semaphore_colors, b"\xe8")

    # Keep CPU pool/free-list setup; the exact unlit owner also publishes im.
    preflight_publication(read_instructions)
    replace_row180_tail_unlit(replace_instructions, lambda n: va + iat + 8 * names.index(n))

    # Keep the stock CPU record and its allocation, including the preceding
    # save of RBX. Replace the six authored sampler registrations and ID stores.
    record_samplers = pe_sym("ArenaRecordSamplers")
    record_suffix = pe_sym("ResumeRetailStartupRecordAfterSamplers")
    code = bytearray(bytes.fromhex("4c89f7"))
    emit_rip(record_samplers, b"\xff\x15", va + iat + 8 * names.index(
        b"skylinevice_publish_startup_record_samplers"
    ))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(record_samplers, record_suffix)
    replace_instructions(
        record_samplers, record_suffix,
        "386eb761c845b1107745e20a23a08cebd6f7f8ba40971236c486fd4b56e02a45", code,
    )

    # The format producer at ELF 02F37F00 passes packed color slots and depth
    # through three calls to the shared effect/cache helper. Keep its format
    # loop, effect work, bool result and cleanup. Redirect the clear operation
    # before it packs the console key, and only for those three producer edges.
    format_clear = pe_sym("load_depth_preset_for_clear_configuration")
    format_selector = pe_sym("select_config_pair_Clear")
    for site, original in (
        (pe_sym("ArenaAttachAnchor679"), "e810485fff"),
        (pe_sym("ArenaAttachAnchor680"), "e8f5475fff"),
        (pe_sym("ArenaAttachAnchor681"), "e8cc475fff"),
    ):
        at = file_offset(site, 5)
        if data[at:at + 5] != bytes.fromhex(original):
            raise ValueError(f"Unexpected startup format producer call at {site:#x}")
    expected = bytes.fromhex(
        "0fb70d1894180c48c745b800000000c4e37914ca0066894dc2488b8d48ffffff"
        "66c745c50004894dc7488b8d08ffffff894dcb8b8d54ffffff884dcf"
    )
    at = file_offset(format_clear, len(expected))
    if data[at:at + len(expected)] != expected:
        raise ValueError("Unexpected startup format clear key preparation")
    code = bytearray()
    emit_rip(format_clear, b"\x48\x8d\x05", pe_sym("ArenaAttachSite328"))
    code.extend(bytes.fromhex("482b4508740e4883f82974084883f84474020f0b"))
    code.extend(bytes.fromhex("488bbd48ffffff0fb6b554ffffff"))
    emit_rip(format_clear, b"\xff\x15", va + iat + 8 * names.index(
        b"skylinevice_prewarm_startup_format_pair"
    ))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(format_clear, pe_sym("ArenaAttachSite329"))
    if len(code) > format_selector - format_clear:
        raise ValueError("Startup format clear bridge overlaps the legacy guard")
    data[at:at + len(expected)] = code.ljust(len(expected), b"\x90")

    # Keep the engine's live extent, logical image description, and previous
    # publication. Replace the backing and both view constructors together.
    # The stock suffix publishes the returned companion from RAX.
    scene_color = pe_sym("ArenaSceneColor")
    code = bytearray(bytes.fromhex(
        "899d60feffff"  # preserve the full-width local
        "488dbda8feffff"  # logical description at rbp-0x158
        "89de4489ea"  # full live width and height in ESI / EDX
        "b9a8010000"  # logical usage from the original constructor
    ))
    emit_rip(scene_color, b"\x4c\x8d\x05", pe_sym("RetailSceneColorAttachment"))
    code.extend(bytes.fromhex("4c8d8d70ffffff"))  # logical clear color
    emit_rip(scene_color, b"\xff\x15", va + iat + 8 * names.index(
        b"skylinevice_create_startup_scene_color"
    ))
    code.extend(bytes.fromhex("4885c0"))
    jump(scene_color, pe_sym("ArenaAttachSite331"), b"\x0f\x84")  # stock allocation failure
    code.extend(bytes.fromhex("4c8bad38feffff4989c6"))
    emit_rip(scene_color, b"\x4c\x89\x35", pe_sym("RetailSceneColorAttachment"))
    code.extend(bytes.fromhex("4889d0"))
    jump(scene_color, pe_sym("ArenaAttachSite333"))
    code = code.ljust(pe_sym("ArenaCodeSite682") - scene_color, b"\x90")
    # A resumed stock INT 41 reaches this join with a null color target.
    # Preserve the null publication and stop before using a failed resource.
    emit_rip(scene_color, b"\x4c\x89\x35", pe_sym("RetailSceneColorAttachment"))
    code.extend(b"\x0f\x0b")
    replace_instructions(
        scene_color, pe_sym("ArenaAttachSite333"),
        "9461b946a64a19c7e9e9aa55a92d4365213e47f30b1062d835f58a105fa1c323", code,
    )

    # Keep the engine's resolution calculations and optional overrides between
    # the three half-size producers. Their stock failure blocks clear only the
    # primary slot. On success the storage record precedes the primary record
    # and then the extra sampled record.
    scene_target_iat = va + iat + 8 * names.index(b"skylinevice_create_startup_scene_target")
    for site, failure, success, end, primary, storage, sampled, digest in (
        (pe_sym("CreateRetailStartupHalfResolutionSceneTarget"), pe_sym("ArenaAttachSite684"), pe_sym("ArenaAttachSite685"), pe_sym("ArenaAttachSite686"),
         pe_sym("ArenaAttachGlobal687"), pe_sym("ArenaAttachGlobal688"), pe_sym("ArenaAttachGlobal689"),
         "7c6e3af6d89cc3f2d91c28890ac76e8dbb1e856dda88298fb01c7d9874f6d0eb"),
        (pe_sym("CreateRetailStartupSecondHalfResolutionSceneTarget"), pe_sym("ArenaAttachSite691"), pe_sym("ArenaAttachSite692"), pe_sym("ArenaAttachSite693"),
         pe_sym("ArenaAttachGlobal694"), pe_sym("ArenaAttachGlobal695"), pe_sym("ArenaAttachGlobal696"),
         "b4be3f644b7c3ce3af67f04a09f9ebdda07789a14e897e66c764a11a0198e686"),
        (pe_sym("CreateRetailStartupThirdHalfResolutionSceneTarget"), pe_sym("ArenaAttachSite698"), pe_sym("ArenaAttachSite699"), pe_sym("ArenaAttachSite700"),
         pe_sym("ArenaAttachGlobal701"), pe_sym("ArenaAttachGlobal702"), pe_sym("ArenaAttachGlobal703"),
         "6042dd8f240a0f0d36ae24a191b83dc07bc8ad5558746a689048129274a7b565"),
    ):
        code = bytearray()
        jump(site, success)
        code = code.ljust(failure - site, b"\x90")
        at = file_offset(failure, success - failure)
        code.extend(data[at:at + success - failure])
        code.extend(b"\xbf" + struct.pack("<I", site))
        code.extend(bytes.fromhex(
            "4889ce"        # description
            "8b1424"        # usage
            "488b442408448b08"  # live scalar from the second stack argument
            "4c89c1"        # clear vector
            "4883c410"
        ))
        emit_rip(site, b"\x4c\x8d\x05", 0)
        emit_rip(site, b"\xff\x15", scene_target_iat)
        code.extend(bytes.fromhex("4883f8ff75020f0b4885c0"))
        jump(site, failure, b"\x0f\x84")
        code.extend(bytes.fromhex("488b18488b5008"))
        emit_rip(site, b"\x48\x89\x15", storage)
        emit_rip(site, b"\x48\x89\x1d", primary)
        code.extend(bytes.fromhex("488b4010"))
        emit_rip(site, b"\x48\x89\x05", sampled)
        jump(site, end)
        replace_instructions(site, end, digest, code)

    # The fourth producer has two views, a live white clear vector and a
    # different null edge. The original suffix publishes R14 even on failure.
    site = pe_sym("CreateRetailStartupPackedColorTarget")
    end = pe_sym("ArenaEnd")
    code = bytearray(b"\xbf" + struct.pack("<I", site))
    code.extend(bytes.fromhex("4889d68b14244883c4204531c9"))
    emit_rip(site, b"\x4c\x8d\x05", 0)
    emit_rip(site, b"\xff\x15", scene_target_iat)
    code.extend(bytes.fromhex("4883f8ff75020f0b4531f64885c0"))
    jump(site, end, b"\x0f\x84")
    code.extend(bytes.fromhex("4c8b30488b4008"))
    emit_rip(site, b"\x48\x89\x05", pe_sym("RetailPackedSceneColorWritableCompanion"))
    jump(site, end)
    replace_instructions(
        site, end, "e80bc1634d5e7b8d78db9575bc64861395ac602e18b40230ea0308c78e33cdac", code,
    )

    # Keep the original calls' input-side calculations and output-side stores.
    # The jump-entered thunks keep the stock SysV stack alignment, including
    # the attachment factories' original three stack arguments.
    for site, original, shuffle, bridge in (
        (pe_sym("CreateRetailStartupSceneMipChain"), "e8793dbbff", "4889ce4489c1", b"skylinevice_create_startup_scene_mips"),
        (pe_sym("CreateRetailStartupHalfResolutionMipChain"), "e8f23cbbff", "4889ce4489c1", b"skylinevice_create_startup_scene_mips"),
        (pe_sym("ArenaAttachAnchor706"), "e8562f63ff", "4887f2448b0424", b"skylinevice_create_startup_scene_attachment"),
        (pe_sym("CreateRetailStartupHalfResolutionMipChainSibling"), "e8c439bbff", "4889fa", b"skylinevice_create_startup_scene_mips"),
        (pe_sym("CreateRetailStartupFullResolutionSceneDepth"), "e88f2e63ff", "4887f2448b0424", b"skylinevice_create_startup_scene_attachment"),
        (pe_sym("CreateRetailStartupFloatSceneAttachment"), "e84f2d63ff", "4887f2448b0424", b"skylinevice_create_startup_scene_attachment"),
        (pe_sym("CreateRetailStartupSmallFloatMipChain"), "e8e439bbff", "4889ce4489c1", b"skylinevice_create_startup_scene_mips"),
        (pe_sym("CreateRetailStartupSmallFloatMipChainSibling"), "e8be39bbff", "4889ce4489c1", b"skylinevice_create_startup_scene_mips"),
        (pe_sym("CreateRetailSceneDimensionConstants"), "e8df1729fd", None, b"skylinevice_create_startup_scene_dimensions"),
        (pe_sym("CreateRetailSceneRg16Attachment"), "e80a2163ff", "4887f2448b0424", b"skylinevice_create_startup_scene_attachment"),
        (pe_sym("CreateRetailSceneModeSelectedColorTarget"), "e85e1963ff", "4887f2448b0424", b"skylinevice_create_startup_scene_attachment"),
        (pe_sym("CreateRetailSceneTailColorAttachmentFirst"), "e8801763ff", "4887f2448b0424", b"skylinevice_create_startup_scene_attachment"),
        (pe_sym("CreateRetailSceneTailColorAttachmentSecond"), "e83a1763ff", "4887f2448b0424", b"skylinevice_create_startup_scene_attachment"),
        (pe_sym("CreateRetailSceneTailColorAttachmentThird"), "e8f61663ff", "4887f2448b0424", b"skylinevice_create_startup_scene_attachment"),
        (pe_sym("CreateRetailScene256SquareFormat0AAttachment"), "e8a11563ff", "4887f2448b0424", b"skylinevice_create_startup_scene_attachment"),
        (pe_sym("CreateRetailScene256SquareFormat1AAttachment"), "e8311563ff", "4887f2448b0424", b"skylinevice_create_startup_scene_attachment"),
        (pe_sym("CreateRetailScene256SquareFormat22Attachment"), "e8cd1463ff", "4887f2448b0424", b"skylinevice_create_startup_scene_attachment"),
        (pe_sym("CreateRetailScene64By2Attachment"), "e8671463ff", "4887f2448b0424", b"skylinevice_create_startup_scene_attachment"),
        (pe_sym("CreateRetailScene127By128Attachment"), "e8fb1363ff", "4887f2448b0424", b"skylinevice_create_startup_scene_attachment"),
        (pe_sym("CreateRetailScene64SquareAttachment"), "e8981363ff", "4887f2448b0424", b"skylinevice_create_startup_scene_attachment"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray()
        if shuffle is not None:
            code.extend(bytes.fromhex(shuffle))
            code.extend(b"\xbf" + struct.pack("<I", site))
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(bridge))
        code.extend(bytes.fromhex("4883f8ff75020f0b"))
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # r85 (Option 1, keyed transients): 042384A0 (scene depth [0BF1A5C8], flags 0x48)
    # and 04238DFD (scene colour [0BF1A5C0], flags 0x28) call 0386A690 with key
    # 0x00BF0085: the transient-planner arm (InitTransientTextureBackingNode +
    # BuildTransientDepth/ColorTargetWrapper). The calls stay stock so the keyedtarget
    # entry owner sees their real return words (admitted) and publishes the native
    # image under the backing. The return cuts adopt the returned wrapper record into
    # the scene registry: (site, record = RAX, pushed usage [rsp], image), then replay
    # the original instructions. RAX is the only live caller-saved register here.
    for site, ret, original, stored in (
        (pe_sym("CreateRetailSceneOptionalDisplayDepth"), pe_sym("PrimKeyedtargetAddress042384A5"),
         "4883c420488905" "1821ce07", pe_sym("g_retailSceneOptionalDisplayDepth")),
        (pe_sym("CreateRetailSceneOutputExtentColorAttachment"), pe_sym("PrimKeyedtargetAddress04238E02"),
         "4883c4208b9d64feffff", None),
    ):
        if read_instructions(site, 5)[0] != 0xE8 or site + 5 + struct.unpack("<i", read_instructions(site, 5)[1:])[0] != pe_sym("PrimKeyedtargetTexture"):
            raise ValueError(f"scene producer {site:#x} no longer calls 0386A690")
        thunk = scene_code_rva + len(scene_code)
        code = bytearray(b"\xbf" + struct.pack("<I", site))  # mov edi, call site
        code.extend(bytes.fromhex("4889c68b1424"))           # mov rsi,rax; mov edx,[rsp] (usage)
        emit_rip(thunk, b"\x48\x8d\x0d", 0)                  # lea rcx,[image]
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_adopt_scene_attachment"))
        code.extend(bytes.fromhex("4883f8ff75020f0b"))       # refusal: trap after the log
        code.extend(bytes.fromhex("4883c420"))               # add rsp,20h (original)
        if stored is not None:
            emit_rip(thunk, b"\x48\x89\x05", stored)        # mov [g_retailSceneOptionalDisplayDepth],rax
            jump(thunk, ret + 11)
        else:
            code.extend(bytes.fromhex("8b9d64feffff"))       # mov ebx,[rbp-19Ch]
            jump(thunk, ret + 10)
        scene_code.extend(code)
        app_retarget(ret, original, thunk, b"\xe9")

    # This producer publishes its writable view only when the primary
    # allocation succeeds. Keep the primary store and suffix at their join.
    site = pe_sym("CreateRetailStartupNarrowWritableSceneColor")
    end = pe_sym("ArenaEnd2")
    code = bytearray(b"\xbf" + struct.pack("<I", site))
    code.extend(bytes.fromhex("4889d68b14244883c4204531c9"))
    emit_rip(site, b"\x4c\x8d\x05", 0)
    emit_rip(site, b"\xff\x15", scene_target_iat)
    code.extend(bytes.fromhex("4883f8ff75020f0b4531f64885c0"))
    jump(site, end, b"\x0f\x84")
    code.extend(bytes.fromhex("4c8b30488b4008"))
    emit_rip(site, b"\x48\x89\x05", pe_sym("ArenaAttachGlobal337"))
    jump(site, end)
    replace_instructions(
        site, end, "e076c39ad010b8a5707385cbcf8c8201c75b8fe388ba963e0beea1bcc4ea2800", code,
    )

    # Each call consumes a logical attachment recipe and creates a writable
    # companion only on success. Keep the stock primary stores at the joins.
    for site, end, sibling, owner_reg, digest in (
        (pe_sym("CreateRetailStartupSceneFormat10Attachment"), pe_sym("ArenaAttachSite727"), pe_sym("g_retailSceneFormat10WritableView"), 14, "e9329db95dbe9ca912c76e3833a19a7996b64b61a9a7d510c683723a57f74d82"),
        (pe_sym("CreateRetailSceneR8UintTarget"), pe_sym("ArenaAttachSite730"), pe_sym("g_retailSceneR8UintWritableView"), 14, "f37e9f968e08ba092f5c6fd3c1b4270dce3e737d9b1c1c8c1451a843c9039d7f"),
        (pe_sym("CreateRetailSceneRg32UintTarget"), pe_sym("ArenaAttachSite733"), pe_sym("g_retailSceneRg32UintWritableView"), 14, "298e057b6a0b5e6a6128cf71a5f5301c54bb07780f1e92413acc597d87003a32"),
        (pe_sym("CreateRetailSceneHalfResolutionR32UintTarget"), pe_sym("ArenaAttachSite736"), pe_sym("g_retailSceneHalfResolutionR32UintWritableView"), 15, "4e09816db6938937bde02c055f899d2a858a070716ee1410cfa72234bd75d076"),
        (pe_sym("CreateRetailSceneSecondR8UintTarget"), pe_sym("ArenaAttachSite739"), pe_sym("g_retailSceneSecondR8UintWritableView"), 14, "443448b1c8ba4276d173c7cb2440106f1a664db616a4090c747835546dceb62b"),
        (pe_sym("CreateRetailSceneFullResolutionR32UintTarget"), pe_sym("ArenaAttachSite742"), pe_sym("g_retailSceneFullResolutionR32UintWritableView"), 14, "0d11268e0a0c76f726dab7dc99666f1d567e85612d9cbf4599b2bf918bee8bf4"),
    ):
        code = bytearray(b"\xbf" + struct.pack("<I", site))
        code.extend(bytes.fromhex("4889d68b14244883c4204531c9"))
        emit_rip(site, b"\x4c\x8d\x05", 0)
        emit_rip(site, b"\xff\x15", scene_target_iat)
        code.extend(bytes.fromhex("4883f8ff75020f0b"))
        code.extend(b"\x45\x31" + bytes([0xf6 if owner_reg == 14 else 0xff]))
        code.extend(bytes.fromhex("4885c0"))
        jump(site, end, b"\x0f\x84")
        code.extend(b"\x4c\x8b" + bytes([0x30 if owner_reg == 14 else 0x38]))
        code.extend(bytes.fromhex("488b4008"))
        emit_rip(site, b"\x48\x89\x05", sibling)
        jump(site, end)
        replace_instructions(site, end, digest, code)

    # Quarter-size integer target. Route the warm branch through the same
    # owner validation before it can dereference the old console wrapper.
    site = pe_sym("SelectRetailSceneQuarterTargetBacking")
    code = bytearray(b"\xbf" + struct.pack("<I", pe_sym("CreateRetailSceneQuarterUintBacking")))
    code.extend(bytes.fromhex("488db5c4feffffbaa8000000488d8d70ffffff4531c9"))
    emit_rip(site, b"\x4c\x8d\x05", 0)
    emit_rip(site, b"\xff\x15", scene_target_iat)
    code.extend(bytes.fromhex("4883f8ff75020f0b4885c0"))
    jump(site, pe_sym("ArenaAttachSite338"), b"\x0f\x84")
    code.extend(bytes.fromhex("4c8b30488b4008"))
    emit_rip(site, b"\x48\x89\x05", pe_sym("g_retailSceneQuarterUintWritableView"))
    code.extend(bytes.fromhex("8b9d64feffff"))  # stock extent restored in EBX
    jump(site, pe_sym("ArenaAttachSite340"))
    replace_instructions(
        site, pe_sym("ArenaAttachSite340"), "b6a536bd7521640c6f2d2f4fd6e1e3ce5691a0c403c711ab083ed21ee890d9b4", code,
    )

    # The depth attachment and the texture view use one native depth image.
    site = pe_sym("CreateRetailSceneSampledDepthTarget")
    code = bytearray(b"\xbf" + struct.pack("<I", site))
    code.extend(bytes.fromhex("4889d68b14244883c4204531c9"))
    emit_rip(site, b"\x4c\x8d\x05", 0)
    emit_rip(site, b"\xff\x15", scene_target_iat)
    code.extend(bytes.fromhex("4883f8ff75020f0b4885c0"))
    jump(site, pe_sym("ArenaAttachSite342"), b"\x0f\x84")
    code.extend(bytes.fromhex("488b10488b4008"))
    emit_rip(site, b"\x48\x89\x15", pe_sym("g_retailSceneSampledDepthAttachment"))
    emit_rip(site, b"\x48\x89\x05", pe_sym("g_retailSceneSampledDepthShaderView"))
    jump(site, pe_sym("ArenaAttachSite345"))
    replace_instructions(
        site, pe_sym("ArenaAttachSite345"), "393a135adc78ef07e65f4ada838e4fb4b961784df7fe8c618587cdff60029a54", code,
    )
    # Retain this branch's diagnostic interrupt and stop before its null dereference.
    replace_instructions(
        pe_sym("ArenaAttachSite347"), pe_sym("ArenaAttachSite348"),
        "8b5fafb7e323952f38932a8e7963b59ca38ed4a95ba6e2f61aaa7875ef185d22", b"\x0f\x0b",
    )

    # Create the reconstruction depth view from the title extent and
    # attachment recipe. Validate the old slot before any legacy reuse.
    site = pe_sym("SelectRetailSceneReconstructionDepthBacking")
    code = bytearray(b"\xbf" + struct.pack("<I", pe_sym("construct_scene_depth_backing")))
    code.extend(bytes.fromhex("488db51affffff4c89fa488d4d9041b848010000"))
    emit_rip(site, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_create_startup_scene_attachment"))
    code.extend(bytes.fromhex("4883f8ff75020f0b4885c0"))
    jump(site, pe_sym("ArenaAttachSite349"), b"\x0f\x84")
    code.extend(bytes.fromhex("4989c7"))
    jump(site, pe_sym("ArenaAttachSite350"))
    replace_instructions(
        site, pe_sym("ArenaAttachSite350"), "d55bc2f5950f6aa894f2e02a424050a30b8c4869d311a174924028e5b0927131", code,
    )

    site = pe_sym("CreateRetailSceneFirstWritableFloatTarget")
    code = bytearray(b"\xbf" + struct.pack("<I", site))
    code.extend(bytes.fromhex("4889ce4c89c18b14244883c4104531c9"))
    emit_rip(site, b"\x4c\x8d\x05", 0)
    emit_rip(site, b"\xff\x15", scene_target_iat)
    code.extend(bytes.fromhex("4883f8ff75020f0b4531f64885c0"))
    jump(site, pe_sym("ArenaAttachSite352"), b"\x0f\x84")
    code.extend(bytes.fromhex("4c8b30488b4008"))
    emit_rip(site, b"\x48\x89\x05", pe_sym("g_retailSceneFirstWritableFloatView"))
    jump(site, pe_sym("ArenaAttachSite352"))
    replace_instructions(
        site, pe_sym("ArenaAttachSite352"), "7e435a5988b20c0c3b7cc8d9a2dcbb2bf062ae9960ecacf3df9d936b9f0987a1", code,
    )

    site = pe_sym("CreateRetailSceneSecondWritableFloatTarget")
    code = bytearray.fromhex("4889cf8b34244883c410")
    emit_rip(site, b"\x48\x8d\x15", 0)
    emit_rip(site, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_create_startup_scene_rw_mips"))
    code.extend(bytes.fromhex("4883f8ff75020f0b"))
    for offset, slot in enumerate((pe_sym("g_retailSceneWritableFloatMipBacking"), pe_sym("g_retailSceneWritableFloatMipZero"), pe_sym("g_retailSceneWritableFloatMipOne"))):
        code.extend(bytes.fromhex("488b50") + bytes([offset * 8]))
        emit_rip(site, b"\x48\x89\x15", slot)
    jump(site, pe_sym("ArenaAttachSite356"))
    replace_instructions(
        site, pe_sym("ArenaAttachSite356"), "b2f879dba838efa5d7e7760c4b8b68339561866f0590661d92fd4c9de6cf17bd", code,
    )

    for site, end, primary, companion, shuffle, suffix, digest in (
        (pe_sym("CreateRetailSceneFullResolutionDepthPair"), pe_sym("ArenaAttachSite748"), pe_sym("g_retailSceneFullResolutionDepthPrimary"), pe_sym("g_retailSceneFullResolutionDepthCompanion"), "4889d68b14244883c420", "4c8d65a0",
         "801f7cc6b144734e0f7b69010de7bb65ffb4304ddc7a32826a76175985f97fdb"),
        (pe_sym("CreateRetailSceneHalfResolutionDepthPair"), pe_sym("ArenaAttachSite752"), pe_sym("g_retailSceneHalfResolutionDepthPrimary"), 0, "4889d68b14244883c420", "bbff0f0000",
         "99078bb76f911e91a352cfd5548f0f7c6043fd339b4decb880fddcc17854451e"),
        (pe_sym("CreateRetailSceneSmallWritableFloatTarget"), pe_sym("ArenaAttachSite755"), pe_sym("g_retailSceneSmallWritableFloatPrimary"), 0, "4889ce4c89c18b14244883c410", "",
         "518420778efe3d69042f507766588474a9961a65afc3e46226e253ddf8316f00"),
        (pe_sym("CreateRetailSceneTailPrimaryColorTarget"), pe_sym("ArenaAttachSite758"), pe_sym("g_retailSceneTailPrimaryColorTarget"), pe_sym("g_retailSceneTailPrimaryColorCompanion"), "4889d68b14244883c420", "",
         "974b5eea485a147fd53f125e4d04dad17e75e14d733bf652979b9edc6cc21405"),
        (pe_sym("CreateRetailSceneTailSecondColorTarget"), pe_sym("ArenaAttachSite762"), pe_sym("g_retailSceneTailSecondColorTarget"), pe_sym("g_retailSceneTailSecondColorCompanion"), "4889d68b14244883c420", "",
         "49386973aa2978425153632f5a572979a94e8883551eb74f8051ae02dbb62a87"),
        (pe_sym("CreateRetailSceneTileWritableTexture"), pe_sym("ArenaAttachSite766"), pe_sym("g_retailSceneTileFormat10Primary"), 0, "4889ce4c89c18b14244883c410", "",
         "ae29d54bafc91bdd9b898ab1662895022063e974815188cc5db95cafc2333f59"),
        (pe_sym("CreateRetailSceneSecondTileTarget"), pe_sym("ArenaAttachSite769"), pe_sym("g_retailSceneSecondTileTarget"), 0, "4889ce4c89c18b14244883c410", "",
         "14f49af890d1724396f5934384266bbfa21aa39e7a74589e782a01a87dc97a3b"),
        (pe_sym("CreateRetailSceneTailTextureA4A0"), pe_sym("ArenaAttachSite772"), pe_sym("g_retailSceneTailTextureA4A0"), pe_sym("g_retailSceneTailTextureA4A0Companion"), "4889ce4c89c18b14244883c410", "",
         "7934802be92b9cbcacb842388d32022a36fabd9e3982401a41839fdfb70c33a9"),
        (pe_sym("CreateRetailSceneTailTextureA4B0"), pe_sym("ArenaAttachSite776"), pe_sym("g_retailSceneTailTextureA4B0"), pe_sym("g_retailSceneTailTextureA4B0Companion"), "4889ce4c89c18b14244883c410", "",
         "e4becbed73927ab83db9cdeb6f15814c61c42718f6e25b2f5e9611a5611dcc21"),
        (pe_sym("CreateRetailSceneTailTextureA4C0"), pe_sym("ArenaAttachSite780"), pe_sym("g_retailSceneTailTextureA4C0"), 0, "4889ce4c89c18b14244883c410", "",
         "1487c96d86d82e7620863f776a08794895a2220755bdc560c90b9e04ddd3e0b1"),
        (pe_sym("CreateRetailSceneTailTextureA4D0"), pe_sym("ArenaAttachSite783"), pe_sym("g_retailSceneTailTextureA4D0"), pe_sym("g_retailSceneTailTextureA4D0Companion"), "4889ce4c89c18b14244883c410", "",
         "5cc3ef72d4e3253793530fbb91dcf757ea8128f4e68f3dfe529ba038492f16ae"),
        (pe_sym("CreateRetailSceneTailTextureA4E0"), pe_sym("ArenaAttachSite787"), pe_sym("g_retailSceneTailTextureA4E0"), 0, "4889ce4c89c18b14244883c410", "",
         "64f1f3340347fb35de80b8e50c1aac4ebcba4fafaf7e307955035fb60fc2841e"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray(b"\xbf" + struct.pack("<I", site))
        code.extend(bytes.fromhex(shuffle + "4531c9"))
        emit_rip(thunk, b"\x4c\x8d\x05", 0)
        emit_rip(thunk, b"\xff\x15", scene_target_iat)
        code.extend(bytes.fromhex("4883f8ff74054885c075020f0b"))
        code.extend(bytes.fromhex("488b10"))
        emit_rip(thunk, b"\x48\x89\x15", primary)
        code.extend(bytes.fromhex("488b4008" + suffix))
        if companion:
            emit_rip(thunk, b"\x48\x89\x05", companion)
        jump(thunk, end)
        scene_code.extend(code)
        code = bytearray()
        jump(site, thunk)
        replace_instructions(site, end, digest, code)

    # This tile target's null result follows the original optional companion edge.
    site = pe_sym("CreateRetailSceneOptionalTileTarget")
    code = bytearray(b"\xbf" + struct.pack("<I", site))
    code.extend(bytes.fromhex("4889ce4c89c18b14244883c4104531c9"))
    emit_rip(site, b"\x4c\x8d\x05", 0)
    emit_rip(site, b"\xff\x15", scene_target_iat)
    code.extend(bytes.fromhex("4883f8ff75020f0b4531f64885c0"))
    jump(site, pe_sym("PublishRetailSceneOptionalTileTargetPrimary"), b"\x0f\x84")
    code.extend(bytes.fromhex("4c8b30488b4008"))
    emit_rip(site, b"\x48\x89\x05", pe_sym("g_retailSceneOptionalTileTargetCompanion"))
    jump(site, pe_sym("PublishRetailSceneOptionalTileTargetPrimary"))
    replace_instructions(
        site, pe_sym("PublishRetailSceneOptionalTileTargetPrimary"), "af60f8d17d96519879349830b5bf943edc4269e8e8f9806c9c802087ef5124f1", code,
    )

    site = pe_sym("CreateRetailSceneTailBuffer")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8b\x05", pe_sym("g_retailSceneTailBufferCompanion"))
    code.extend(bytes.fromhex("4889442418"))  # former alignment slot carries prior view
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_create_startup_scene_storage"))
    code.extend(bytes.fromhex("4883f8ff75020f0b4883c420488b10"))
    emit_rip(thunk, b"\x48\x89\x15", pe_sym("g_retailSceneTailBuffer"))
    code.extend(bytes.fromhex("488b4008"))
    emit_rip(thunk, b"\x48\x89\x05", pe_sym("g_retailSceneTailBufferCompanion"))
    jump(thunk, pe_sym("ArenaAttachSite365"))
    scene_code.extend(code)
    code = bytearray()
    jump(site, thunk)
    replace_instructions(
        site, pe_sym("ArenaAttachSite365"), "3dd5163f945d9c0a124540c252081015f259204380949dcbfb9b9168ececa527", code,
    )

    # Guard the original null branch and lower the four views of the
    # positively identified depth image as one alias publication.
    site = pe_sym("ReadRetailSceneReconstructionDepthBackingForLaterViews")
    code = bytearray.fromhex("4889c7")
    emit_rip(site, b"\x48\x8d\x35", 0)
    emit_rip(site, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_create_startup_scene_depth_aliases"))
    code.extend(bytes.fromhex("4883f8ff75020f0b"))
    for offset, slot in enumerate((pe_sym("g_retailSceneReconstructionDepthSampledAlias"), pe_sym("g_retailSceneReconstructionDepth11Alias"), pe_sym("g_retailSceneReconstructionDepth10Alias"), pe_sym("g_retailSceneReconstructionDepth01Alias"))):
        code.extend(bytes.fromhex("488b50") + bytes([offset * 8]))
        emit_rip(site, b"\x48\x89\x15", slot)
    code.extend(bytes.fromhex("4c8d7da0"))  # retain the stock clear-tuple temporary
    jump(site, pe_sym("ArenaAttachSite367"))
    replace_instructions(
        site, pe_sym("ArenaAttachSite367"), "f168891154541784bb3b67b287f449ba3204d4a1745898b50596411db6145848", code,
    )

    # Bound untranslated producers before the stock factory can run.
    for start, end, digest in (
        (pe_sym("ReadRetailSceneModeSelectedColorBacking"), pe_sym("ArenaAttachSite794"), "441ed2e10f803bdbb139b56ae0d0bc6fb66bdbf304d4afd7785094f69ca2acb7"),
        (pe_sym("ReleaseRetailSceneOptionalDisplayDepthOwner"), pe_sym("ArenaAttachSite796"), "8ce334cd5fb2c270447499f7c7b013e058d296b04ac57236cd964252c6e6e129"),
        (pe_sym("CreateRetailRegularCallbackLookupSelectedColorTarget"), pe_sym("ArenaAttachSite798"), "9715291b540342f2e1212b2e0c0b35b159a489eb70b00e609dd2e445d26e7cc4"),
        (pe_sym("ResolveRetailRegularCallbackConditionalTarget"), pe_sym("ArenaAttachSite800"), "0ef26400926dc1ef9d6320f680f56d901eeeec5458e0ee6991234a49cf1ff1d5"),
        (pe_sym("ArenaAttachSite801"), pe_sym("ArenaAttachSite802"), "a8c6ebc2737af03fa1161e28849a17215d8c3ff87b704382786242027b816ffa"),
        (pe_sym("GuardRetailSceneDependentCall"), pe_sym("ArenaAttachSite804"), "a35b96308042c404629c36addcd8350854e1c0c9881e9805e940cbf1e7557298"),
        (pe_sym("GuardRetailSceneDependentRecordRead"), pe_sym("ArenaAttachSite806"), "7c6e4a063091ff295ac95d29d652a6154e553e3255cf2fd5d919bf959cc7577b"),
        (pe_sym("GuardRetailSceneDependentLoad"), pe_sym("ArenaAttachSite808"), "da404b0d55b9d7667c83241cab1d1b027ec8c85af86fda0f3925fa05480693bf"),
        (pe_sym("GuardRetailSceneDependentRetirement"), pe_sym("ArenaAttachSite810"), "2864ae37a3551d2e2a9eaefbe1f2448abc63f3db58d7375ce2889ef2757b8a77"),
        (pe_sym("GuardRetailSceneAlternateDependentRetirement"), pe_sym("ArenaAttachSite812"), "ca71cff73dedf9a00832f3f082a25be3ac3260d287973a2659896fae620ba90e"),
    ):
        replace_instructions(start, end, digest, b"\x0f\x0b")

    # Keep both original conditional arms and CPU owner allocation/exchange.
    # r78 (Option 1): the stock zero-key factory 0386A690 runs with the title's own
    # arguments (texfamily owns its backing and view), then the native regular
    # target adopts the engine record it returned. RBX is zero at both sites
    # (05307B71 / 05307EB9 `xor ebx, ebx`) and carries the description pointer
    # across the factory (callee-saved) before being restored to zero.
    for site, original in ((pe_sym("CreateRetailRegularCallbackColorTarget"), "e8052b56fe"), (pe_sym("CreateRetailRegularCallbackDepthTarget"), "e8bd2756fe")):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray(bytes.fromhex("4889d3"))  # mov rbx, rdx (description)
        emit_rip(thunk, b"\xe8", pe_sym("PrimKeyedtargetTexture"))  # stock 0386A690
        code.extend(b"\xbf" + struct.pack("<I", site))  # mov edi, site
        code.extend(bytes.fromhex("4889c64889da"))  # mov rsi, rax; mov rdx, rbx
        emit_rip(thunk, b"\x48\x8d\x0d", 0)  # lea rcx, [image]
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_adopt_regular_target"))
        code.extend(bytes.fromhex("4883f8ff75020f0b31db"))  # trap on refusal; xor ebx, ebx
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # Keep the caller's setup and original stock lookup on native refusal.
    # The replaced helper takes no arguments. Save RAX and align the native call.
    site = pe_sym("BindRetailRegularAnimImgFilter")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray(b"\x50")
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_bind_regular_anim_img_filter"))
    code.extend(bytes.fromhex("84c0587505"))  # test al, al; pop rax; jnz ret
    jump(thunk, pe_sym("InitializeStockRetailAnimImgFilterLookup"))
    code.extend(b"\xc3")
    scene_code.extend(code)
    app_retarget(site, "e812000000", thunk, b"\xe8")

    # Keep the original argument and return address on a mounted effect miss.
    site = pe_sym("InitializeRetailPostFxFootageOwner")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray(b"\x57")  # push rdi and align the native call
    emit_rip(thunk, b"\x48\x8d\x35", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_bind_regular_footage"))
    code.extend(bytes.fromhex("5f83f8017501c385c074020f0b"))
    jump(thunk, pe_sym("InitializeStockRetailPostFxFootageOwner"))
    scene_code.extend(code)
    app_retarget(site, "e8a6220000", thunk, b"\xe8")

    # Native reservation is keyed by the stock scheduler's ordinal and record.
    # Rejoin the original event and child-launch path with an empty guest context.
    site = pe_sym("worker_call_construct_sibling_renderer_context")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4489e7488d73e8")  # mov edi,r12d; lea rsi,[rbx-18h]
    emit_rip(thunk, b"\x48\x8d\x15", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_reserve_regular_context"))
    code.extend(bytes.fromhex("85c075020f0b83f802740931c031c9"))
    jump(thunk, pe_sym("ClearRetailModeZeroUnselectedCompanion"))
    code.extend(bytes.fromhex("4c8d73e8b90100000031c0"))  # r14 = record, ecx = mode one
    jump(thunk, pe_sym("ResumeRetailModeZeroWorkerLaunchWithCompanion"))
    scene_code.extend(code)
    app_retarget(site, "e8b391f5fa", thunk, b"\xe9")
    for site, original in ((pe_sym("ClearRetailModeZeroUnselectedCompanion"), "488d157e50ae05"),
                           (pe_sym("ResumeRetailModeZeroWorkerLaunchWithCompanion"), "4c897da04c8d3ddec65105")):
        resume = bytes.fromhex(original)
        start = file_offset(site, len(resume))
        if data[start:start + len(resume)] != resume:
            raise ValueError(f"Unexpected regular context scheduler continuation at {site:#x}")

    # After the child publishes its role and ordinal, keep the stock inactive
    # branch and bind the reserved native owner only on the active path.
    site = pe_sym("AttachRetailModeZeroWorkerChild")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("418a47383c01")
    jump(thunk, pe_sym("reference___stack_chk_guard_8bc4117"), b"\x0f\x85")
    code.extend(bytes.fromhex("89df4c89fe"))  # mov edi,ebx; mov rsi,r15
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_attach_regular_context"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, pe_sym("ArenaAttachSite374"))
    scene_code.extend(code)
    app_retarget(site, "418a47383c010f8558710000", thunk, b"\xe9")

    site = pe_sym("reference___stack_chk_guard_8bc4117")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_detach_regular_context"))
    code.extend(bytes.fromhex("84c075020f0b"))
    emit_rip(thunk, b"\x48\x8b\x05", pe_sym("PrimTextureviewGuardSlot"))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "488b058a5e8201", thunk, b"\xe9")

    # The stock scheduler has already consumed its handoff request. Complete
    # the bootstrap renderer receipt before the original acknowledgement CAS.
    site = pe_sym("CompleteRetailSchedulerRendererHandoff")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4889fa4c89e6")  # legacy context, scheduler receiver
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_flush_scheduler_handoff"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, pe_sym("ResumeRetailSchedulerRendererHandoffAcknowledgment"))
    scene_code.extend(code)
    app_retarget(site, "c6872421010001e8dd2496ff", thunk, b"\xe9")

    site = pe_sym("SetRetailRegularFrameModeBeforeTargetSelection")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("89f24889fe")  # mode and original context
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_set_regular_frame_mode"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e831870b00", thunk, b"\xe9")

    site = pe_sym("ReadRetailRegularPrimarySlotBeforeAttachmentOperations")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("488bb560ffffff4c89f2")  # selected color [rbp-0A0h] (incl. D77B fallback) and depth
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_record_regular_attachments"))
    code.extend(bytes.fromhex("84c075020f0b448aad6fffffff"))
    jump(thunk, pe_sym("RegularAliasCameraAnchorsAnchor5"))
    scene_code.extend(code)
    app_retarget(site, "8b0521ee670d", thunk, b"\xe9")

    for phase, site, original, resume in (
        (0, pe_sym("ArenaAttachSite817"), "80b82c22010001", pe_sym("ArenaAttachSite818")),
        (1, pe_sym("SaveRegularAttachmentSelection"), "488d358cbcdd0a", pe_sym("ArenaAttachSite820")),
        (2, pe_sym("RebindRetailRegularSelectedColor"), "e81dee0a00", pe_sym("BeginRegularUiPrepassState")),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("4c89ee" if phase == 2 else "488bb560ffffff")
        code.extend(bytes.fromhex("4c89f2b9") + struct.pack("<I", phase))
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_regular_attachment_state"))
        code.extend(bytes.fromhex("84c075020f0b"))
        if phase == 1:
            emit_rip(thunk, b"\x80\x3d", pe_sym("ArenaAttachGlobal1232"), b"\x01")
        if phase == 2:
            code.extend(bytes.fromhex("448aad6fffffff"))
        jump(thunk, resume)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # Keep D10C's stack-address calculation and D118's original UI call.
    site = pe_sym("BeginRegularUiPrepassState")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("488db570ffffff488b9560ffffff4c89f14d89f8")
    # rsi = original CPU local, rdx = saved color, rcx = rebound depth,
    # R13B has already been reused for the original secondary-output flag.
    # r8 = the stock legacy context (must be absent on the native arm).
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_record_regular_ui_prepass"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, pe_sym("PrepareRegularUiOutputLocalsAfterPrepass"))
    scene_code.extend(code)
    app_retarget(site, "48833d74cd2a0900", thunk, b"\xe9")

    site = pe_sym("PrepareRetailRegularUiOutputState")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4889fe")  # rsi = original output local from D10C
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_regular_ui_output"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, pe_sym("RenderRetailRegularUiPass"))
    scene_code.extend(code)
    app_retarget(site, "e818040b00", thunk, b"\xe9")
    for site, original in ((pe_sym("PrepareRegularUiOutputLocalsAfterPrepass"), "488dbd70ffffff"), (pe_sym("RenderRetailRegularUiPass"), "e8839a0702")):
        expected = bytes.fromhex(original)
        at = file_offset(site, len(expected))
        if data[at:at + len(expected)] != expected:
            raise ValueError(f"Unexpected regular UI continuation at {site:#x}")

    site = pe_sym("RestoreRetailRegularUiAttachmentSnapshot")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("65488b042558000000")
    emit_rip(thunk, b"\x8b\x0d", ANYPS5_TLS_INDEX_RVA)
    code.extend(bytes.fromhex("488b34c84881c640130000"))
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_restore_regular_ui_attachments"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, pe_sym("ContinueRetailRegularAfterUiRestore"))
    scene_code.extend(code)
    app_retarget(site, "48833d96cb2a0900", thunk, b"\xe9")

    site = pe_sym("CompositeRetailRegularColorToCurrentPrimary")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4889f24889fe65488b042558000000")
    emit_rip(thunk, b"\x8b\x0d", ANYPS5_TLS_INDEX_RVA)
    code.extend(bytes.fromhex("488b0cc84881c140130000"))
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_compose_regular_ui"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e8a81ee201", thunk, b"\xe9")

    # Keep both original frame-end CPU helpers, the scheduler branch and
    # the stock tail. Only lower the mode and terminal recording operations.
    for site, original, stock, export in (
        (pe_sym("SelectRetailRegularFrameEndModeC0"), "e8ca6b7dff", pe_sym("SwitchRetailLegacyCommandRange"), b"skylinevice_set_regular_finish_mode"),
        (pe_sym("FinishRetailRegularFrameOnPublishedTimingOwner"), "e852f2ffff", pe_sym("ThirdFinishFinishStock"), b"skylinevice_finish_and_present_regular_frame"),
    ):
        thunk = scene_code_rva + len(scene_code)
        if site == pe_sym("SelectRetailRegularFrameEndModeC0"):
            code = bytearray.fromhex("4885ff")
        else:
            code = bytearray.fromhex("65488b042558000000")
            emit_rip(thunk, b"\x8b\x0d", ANYPS5_TLS_INDEX_RVA)
            code.extend(bytes.fromhex("488b04c84883b81813000000"))
        code.extend(bytes.fromhex("740a"))
        jump(thunk, stock, b"\xe8")
        jump(thunk, site + 5)
        if site == pe_sym("FinishRetailRegularFrameOnPublishedTimingOwner"):
            code.extend(bytes.fromhex("4889fe"))
            emit_rip(thunk, b"\x48\x8d\x15", pe_sym("ThirdFinishTickRva"))
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(export))
        code.extend(bytes.fromhex("84c075020f0b"))
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # Keep the initial-thread lifecycle around the Bink effect registration
    # and its four CPU pass views. Result 0 requests the original producer.
    bink_sites = (
        (pe_sym("CallRetailRageBinkEffectOwner"), "e8479a5300", pe_sym("ResolveRetailRageBinkEffectOwner"), b"skylinevice_bind_startup_bink"),
        (pe_sym("RegisterRetailRageBinkPassViews"), "e95a480c00", pe_sym("RegisterStockRetailRageBinkPassViews"), b"skylinevice_prepare_startup_bink_views"),
        (pe_sym("PrepareRetailBinkScriptEffectCall"), "e8c8980c00", pe_sym("PrepareStockRetailBinkScriptEffect"), b"skylinevice_prepare_bink_script_effect"),
    )
    for site, original, stock, export in bink_sites:
        thunk = scene_code_rva + len(scene_code)
        tail = site == pe_sym("RegisterRetailRageBinkPassViews")
        code = bytearray.fromhex("4883ec08" if tail else "")
        if site == pe_sym("PrepareRetailBinkScriptEffectCall"):
            emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(export))
        if tail:
            code.extend(bytes.fromhex("4883c408"))
        code.extend(bytes.fromhex("85c0"))
        if tail:
            jump(thunk, stock, b"\x0f\x84")
            code.extend(bytes.fromhex("83f8017501c30f0b"))
        else:
            code.extend(bytes.fromhex("750a"))
            jump(thunk, stock, b"\xe8")
            jump(thunk, site + 5)
            code.extend(bytes.fromhex("83f80174020f0b"))
            jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    bink_frames.install(scene_code, scene_code_rva,
                        tuple(va + iat + 8 * names.index(name) for name in bink_frames.EXPORTS),
                        ANYPS5_TLS_INDEX_RVA, read_instructions, app_retarget)

    # ArenaSite110 (081A8AFC) is no longer guarded: every 081A8A40 call enters
    # the native owner at its entry (attach_ps5_bink_ui_frame.py), which serves
    # the null-context UI video quad, replays stock only with a live context and
    # a guest effect, and otherwise refuses before the stock body.

    # Keep the mode-2 CPU setup and rejoin at the original callback list.
    site = pe_sym("LookupRetailModeTwoOwnerImEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("488b7508")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_job_im"))
    code.extend(bytes.fromhex("85c07513"))
    emit_rip(thunk, b"\x48\x8d\x3d", pe_sym("ArenaAttachTable385"))
    code.extend(bytes.fromhex("31f6"))
    jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
    jump(thunk, site + 5)
    code.extend(bytes.fromhex("83f801"))
    jump(thunk, pe_sym("ResumeRetailModeTwoImCpuCallbackRegistration"), b"\x0f\x84")
    code.extend(bytes.fromhex("83f8037502cd410f0b"))
    scene_code.extend(code)
    app_retarget(site, "e8c48dbe00", thunk, b"\xe9")
    original = bytes.fromhex("488d3d7faf50ff")
    at = file_offset(pe_sym("ResumeRetailModeTwoImCpuCallbackRegistration"), len(original))
    if data[at:at + len(original)] != original:
        raise ValueError("Unexpected mode-2 im callback registration continuation")

    # Preserve stock consumers when a real legacy shell exists. No native
    # Vulkan handle is published through either of these title globals.
    for site, original, load, target in (
        (pe_sym("SelectRetailModeTwoImWritableResources"), "488d05edd87605", b"\x48\x8d\x05", pe_sym("g_retailModeTwoImFirstLegacyMipShell")),
        (pe_sym("ReadRetailModeTwoImFirstMipForShaderBind"), "488b1d804b090b", b"\x48\x8b\x1d", pe_sym("g_retailModeTwoImFirstLegacyMipShell")),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray()
        targets = (target, target + 8) if site == pe_sym("SelectRetailModeTwoImWritableResources") else (target,)
        for shell in targets:
            emit_rip(thunk, b"\x48\x83\x3d", shell, b"\x00")
            code.extend(bytes.fromhex("75020f0b"))
        emit_rip(thunk, load, target)
        jump(thunk, site + 7)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("ReadRetailModeTwoImFirstMipForRetirement")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_job_im_is_native"))
    code.extend(bytes.fromhex("84c074020f0b"))
    emit_rip(thunk, b"\x48\x8b\x1d", pe_sym("g_retailModeTwoImFirstLegacyMipShell"))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "488b1d32e15d05", thunk, b"\xe9")

    # Keep the canonical CPU payload and lock. Resume the stock failure test
    # or unlock only after the native three-child resource factory returns.
    site = pe_sym("CreateRetailStartupSlotTableBackings")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4c89fe4489f24889d9")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_slot_buffer"))
    code.extend(bytes.fromhex("85c0"))
    jump(thunk, pe_sym("CheckRetailStartupSlotBufferAllocationFailure"), b"\x0f\x84")
    code.extend(bytes.fromhex("83f801"))
    jump(thunk, pe_sym("UnlockRetailStartupSlotTableAfterFactory"), b"\x0f\x84")
    code.extend(bytes.fromhex("0f0b"))
    scene_code.extend(code)
    app_retarget(site, "bf40000000", thunk, b"\xe9")
    for rva, original in ((pe_sym("CheckRetailStartupSlotBufferAllocationFailure"), "e9d3bdd00990909090"),
                          (pe_sym("UnlockRetailStartupSlotTableAfterFactory"), "488d3d0b154b05")):
        expected = bytes.fromhex(original)
        at = file_offset(rva, len(expected))
        if data[at:at + len(expected)] != expected:
            raise ValueError(f"Unexpected startup slot-buffer continuation at {rva:#x}")

    for site, original, load in (
        (pe_sym("ReadRetailStartupSlotTableForSemanticBind"), "488b1d07147e0a", b"\x48\x8b\x1d"),
        (pe_sym("ReadRetailStartupSlotTableForTrackedView"), "488b1dbeaff209", b"\x48\x8b\x1d"),
        (pe_sym("ReadRetailStartupSlotTableForAlternateBind"), "4c8b353070d004", b"\x4c\x8b\x35"),
        (pe_sym("ReadRetailStartupSlotTableShellForRefresh"), "488b3dcb7f4905", b"\x48\x8b\x3d"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray()
        emit_rip(thunk, b"\x48\x83\x3d", pe_sym("g_retailStartupSlotTableLegacyRotatingShell"), b"\x00")
        code.extend(bytes.fromhex("75020f0b"))
        emit_rip(thunk, load, pe_sym("g_retailStartupSlotTableLegacyRotatingShell"))
        jump(thunk, site + 7)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("RetireRetailStartupSlotTableUnderMutex")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_startup_slot_buffer_is_native"))
    code.extend(bytes.fromhex("84c074020f0b"))
    emit_rip(thunk, b"\x48\x8b\x1d", pe_sym("g_retailStartupSlotTableLegacyRotatingShell"))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "488b1d16450d05", thunk, b"\xe9")

    # Keep each title-generated sample row and substitute only its image.
    site = pe_sym("PrepareRetailEasingCurveTextureReplacement")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex(
        "4889df4c89e6488d950affffff488d8d18ffffff4c8d8540ffffff4e8b8ce308020000"
    )
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_publish_startup_curve"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, pe_sym("ArenaAttachSite393"))
    scene_code.extend(code)
    app_retarget(
        site, "42ffb4e308020000488d8540ffffff50e895c4b3fd4883c4104a8984e308020000", thunk, b"\xe9"
    )

    # The three stock readers may see an absent curve. Preserve that branch
    # unless this exact owner and slot have a fence-complete native image.
    for site, original, owner_cmp, index_cmp, test_bit in (
        (pe_sym("ReadRetailStartupEasingCurveForFirstConsumer"), "4a8b8cf908020000", "483b0d", "4983ff1a", "450fa33b"),
        (pe_sym("ReadRetailStartupEasingCurveForSecondConsumer"), "488b84c808020000", "483b05", "4883f91a", "410fa30b"),
        (pe_sym("ReadRetailStartupEasingCurveForThirdConsumer"), "488b84c808020000", "483b05", "4883f91a", "410fa30b"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c4153")
        emit_rip(thunk, bytes.fromhex(owner_cmp), pe_sym("g_retailStartupEasingCurveOwner"))
        code.extend(bytes.fromhex("7515" + index_cmp + "730f"))
        emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_startup_curve_ready_mask"))
        code.extend(bytes.fromhex(test_bit + "73020f0b415b9d" + original))
        jump(thunk, site + 8)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("RetireRetailStartupEasingCurveOwner")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8b\x1d", pe_sym("g_retailStartupEasingCurveOwner"))
    code.extend(bytes.fromhex("4889df4885db740c"))
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_release_startup_curves"))
    code.extend(bytes.fromhex("84c075020f0b4531f6"))
    jump(thunk, pe_sym("ArenaAttachSite395"))
    scene_code.extend(code)
    app_retarget(site, "488b1d32e03809", thunk, b"\xe9")

    # All four original source texels are live before the first factory.
    # Leave the following CPU table initialization and original return.
    site = pe_sym("ArenaSite96")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4c89f6488d55b0")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_scene_default_colors"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, pe_sym("ArenaAttachSite396"))
    scene_code.extend(code)
    app_retarget(site, "415553e8a2c66dfb", thunk, b"\xe9")

    site = pe_sym("ArenaSite97")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_scene_default_colors"))
    code.extend(bytes.fromhex("84c075020f0b"))
    emit_rip(thunk, b"\x48\x8b\x3d", pe_sym("ArenaAttachGlobal1069"))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "488b3d358fa205", thunk, b"\xe9")

    # Keep the loader's outstanding-count assertion and guest slab clears.
    # A stock backing keeps its original release. The native backing has
    # never published a guest address, so it reaches this call with RDI=0.
    site = pe_sym("ReleaseRetailStartupSlabByRegisteredBase")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4885ff")
    jump(thunk, pe_sym("ArenaAttachSite398"), b"\x0f\x85")
    code.extend(bytes.fromhex("4883ec08"))
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_archive_backing"))
    code.extend(bytes.fromhex("4883c40884c07504cd410f0bc3"))
    scene_code.extend(code)
    app_retarget(site, "e8ea1f38fa", thunk, b"\xe8")
    for rva, original in ((pe_sym("CheckStreamingSlabRetirement"), "8b05abfbe60785c0"), (pe_sym("ResumeRetailStartupAfterSlabRetirement"), "e8851d40fd")):
        expected = bytes.fromhex(original)
        at = file_offset(rva, len(expected))
        if data[at:at + len(expected)] != expected:
            raise ValueError(f"Unexpected startup slab lifecycle at {rva:#x}")

    # The cold title shell stays allocated. Only its two GPU children move
    # to the native owner. Allocation refusal retains the stock TLS sentinel.
    site = pe_sym("CreateRetailFullReadyRotatingBufferChildren")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x05", 0)
    code.extend(bytes.fromhex("50"))  # seventh SysV argument and stack alignment
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_full_rotating_buffer"))
    code.extend(bytes.fromhex("4883c40883f8017501c385c074020f0b554889e5"))
    jump(thunk, pe_sym("ArenaAttachAnchor857"))
    scene_code.extend(code)
    app_retarget(site, "e9ab070000", thunk, b"\xe9")
    for rva, original in ((pe_sym("ArenaAttachAnchor857"), "e9ffd1f20b90909090"),
                          (pe_sym("ArenaAttachAnchor858"), "5dc3"),
                          (pe_sym("ResumeRetailFullReadyAfterRotatingBuffer"), "c5f81005391f8d03")):
        expected = bytes.fromhex(original)
        at = file_offset(rva, len(expected))
        if data[at:at + len(expected)] != expected:
            raise ValueError(f"Unexpected full FXDB rotating buffer continuation at {rva:#x}")

    for site, original in ((pe_sym("CallRetailRotatingConstantUploadBranchOne"), "e8d16c0c00"), (pe_sym("CallRetailRotatingConstantUploadBranchTwo"), "e8946c0c00")):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c41534885d2740e")
        emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_full_rotating_buffer_shell"))
        code.extend(bytes.fromhex("493b1375020f0b"))
        code.extend(bytes.fromhex("415b9d"))
        jump(thunk, pe_sym("UploadRetailRotatingFrameConstantRows"))
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe8")
    site = pe_sym("ReleaseRetailFullReadyRotatingBufferArm")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4889df")
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_full_rotating_buffer"))
    code.extend(bytes.fromhex("84c075020f0b488b3b4885ff"))
    jump(thunk, site + 6)
    scene_code.extend(code)
    app_retarget(site, "488b3b4885ff", thunk, b"\xe9")

    # Keep the loader's original interleaved CPU operation between the two
    # semantic blocks and its final AX store. A catalog miss runs stock lookup.
    site = pe_sym("ResolveRetailFullReadyStandardRdpBaseEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_full_fxdb_standard_rdp"))
    code.extend(bytes.fromhex("83f801"))
    jump(thunk, pe_sym("ArenaAttachSite400"), b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))
    emit_rip(thunk, b"\x48\x8d\x3d", pe_sym("ArenaAttachTable401"))
    code.extend(bytes.fromhex("31f6"))
    jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
    jump(thunk, pe_sym("ArenaAttachSite403"))
    scene_code.extend(code)
    app_retarget(site, "e81ab43ffd", thunk, b"\xe9")

    site = pe_sym("PublishRetailFullReadyStandardRdpSemantics")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_publish_full_fxdb_standard_rdp_semantics"))
    code.extend(bytes.fromhex("3d00000100"))
    jump(thunk, pe_sym("ArenaAttachSite404"), b"\x0f\x82")
    code.extend(bytes.fromhex("74020f0bbfcbae00fe"))
    jump(thunk, pe_sym("ArenaAttachSite405"))
    scene_code.extend(code)
    app_retarget(site, "bfcbae00fe", thunk, b"\xe9")

    # 0854A69A (default-effect fallback of the drawable shader-instance placement) is owned by
    # installers/effects/attach_ps5_shader_instance.py (r77-shaderinst), installed with the
    # effect probe below.

    site = pe_sym("PublishRetailPostRdpContextConstantSemantics")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_publish_post_rdp_semantics"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e8d8b944fc", thunk, b"\xe9")

    site = pe_sym("ResolveRetailStartupMeshletTessellationEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("574883ec08488b7508")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_meshlet_tessellation"))
    code.extend(bytes.fromhex("4883c4085f83f801750b41b5ff4531ff"))
    jump(thunk, pe_sym("CreateRetailMeshletFirstTessellationBuffer"))
    code.extend(bytes.fromhex("85c074020f0b"))
    jump(thunk, pe_sym("LookupPublishedEffectByKey"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e827c1c3ff", thunk, b"\xe9")

    site = pe_sym("RegisterRetailFullReadyMeshletCullingEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("488b7508")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_meshlet_culling"))
    code.extend(bytes.fromhex("83f80175084531ed"))
    jump(thunk, pe_sym("CreateRetailMeshletCullingBufferGroup"))
    code.extend(bytes.fromhex("85c074020f0b"))
    emit_rip(thunk, b"\x48\x8d\x3d", pe_sym("ArenaAttachTable410"))
    code.extend(bytes.fromhex("31f6"))
    jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e8ad4dfb00", thunk, b"\xe9")

    site = pe_sym("ResumeRetailAfterMeshletAndInitializeVisibility")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_visibility_buffer"))
    code.extend(bytes.fromhex("83f801"))
    jump(thunk, site + 5, b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))
    jump(thunk, pe_sym("ArenaAttachSite412"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e864d6bcfd", thunk, b"\xe9")

    for site in (
        pe_sym("ArenaAttachSite413"), pe_sym("ArenaAttachSite414"), pe_sym("ArenaAttachSite415"), pe_sym("ArenaAttachSite416"), pe_sym("ArenaAttachSite417"), pe_sym("ArenaAttachSite418"),
        pe_sym("ArenaAttachSite419"), pe_sym("ArenaAttachSite420"), pe_sym("ArenaAttachSite421"), pe_sym("ArenaAttachSite422"), pe_sym("ArenaAttachSite423"), pe_sym("ArenaAttachSite424"),
        pe_sym("ArenaAttachSite425"), pe_sym("ArenaAttachSite426"),
    ):
        stock = pe_sym("LookupClassedFxdbSemanticId")
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("5756")
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_lookup_full_startup_semantic"))
        code.extend(bytes.fromhex("5e5f83f8ff"))
        jump(thunk, site + 5, b"\x0f\x85")
        jump(thunk, stock, b"\xe8")
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, (b"\xe8" + struct.pack("<i", stock - site - 5)).hex(), thunk, b"\xe9")

    for site, rejoin, original in (
        (pe_sym("CreateRetailMeshletFirstTessellationBuffer"), pe_sym("ArenaAttachSite864"), "4883ec0841be2a000000"),
        (pe_sym("CreateRetailMeshletSecondTessellationBuffer"), pe_sym("ArenaAttachSite866"), "4883ec08b92a000000"),
        (pe_sym("CreateRetailMeshletThirdTessellationBuffer"), pe_sym("ArenaAttachSite868"), "4883ec08b92a000000"),
        (pe_sym("CreateRetailMeshletTessellationIndirectBuffer"), pe_sym("ArenaAttachSite870"), "4883ec0831c9"),
        (pe_sym("CreateRetailMeshletCullingBufferGroup"), pe_sym("ArenaAttachSite872"), "4883ec08bf00000800"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("488b7508")
        code.extend(b"\xba" + struct.pack("<I", site - 0x10000))
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_create_startup_meshlet_resources"))
        code.extend(bytes.fromhex("83f801"))
        live_out = "488d5dc449bc00000000ffffffff41be2a000000" if site == pe_sym("CreateRetailMeshletFirstTessellationBuffer") else ""
        code.extend(bytes((0x75, 7 + len(bytes.fromhex(live_out)))))
        code.extend(bytes.fromhex(live_out + "31c0"))
        jump(thunk, rejoin)
        code.extend(bytes.fromhex("85c074020f0b" + original))
        jump(thunk, site + len(bytes.fromhex(original)))
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    for site, original, load, target, mask in (
        (pe_sym("ReadRetailMeshletFirstTessellationView"), "488b0dce12470b", "488b0d", pe_sym("RetailMeshletTessellationUint1Binding"), 0x001),
        (pe_sym("ArenaAttachAnchor875"), "488b0d8512470b", "488b0d", pe_sym("RetailMeshletTessellationUint2Root"), 0x002),
        (pe_sym("ArenaAttachAnchor877"), "488b153b12470b", "488b15", pe_sym("RetailMeshletTessellationUint3Binding"), 0x004),
        (pe_sym("ArenaAttachAnchor879"), "488b359d45d10b", "488b35", pe_sym("RetailMeshletTessellationIndirect4Root"), 0x008),
        (pe_sym("ArenaAttachAnchor881"), "488b15a965a90a", "488b15", pe_sym("RetailMeshletCullingIndirect7Root"), 0x060),
        (pe_sym("ArenaAttachAnchor883"), "488b0d5265a90a", "488b0d", pe_sym("RetailMeshletCullingIndirect7Binding"), 0x080),
        (pe_sym("ReadRetailMeshletCullingDispatchEffect"), "488b1d5464a90a", "488b1d", pe_sym("AggregateComputePassObjectFamily"), 0x1FF),
        (pe_sym("ArenaAttachAnchor887"), "488d15c6f7aa0b", "488d15", pe_sym("RetailMeshletCullingUint5Root"), 0x030),
        (pe_sym("ArenaAttachAnchor889"), "488d0dd4f6aa0b", "488d0d", pe_sym("RetailMeshletCullingIndirect7Root"), 0x1C0),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c4153")
        emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_startup_meshlet_resource_mask"))
        code.extend(bytes.fromhex("41f703") + struct.pack("<I", mask) + bytes.fromhex("74020f0b415b9d"))
        emit_rip(thunk, bytes.fromhex(load), target)
        jump(thunk, site + 7)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    for site, load in (
        (pe_sym("ArenaAttachAnchor891"), "488b05"), (pe_sym("ArenaAttachAnchor892"), "488b05"), (pe_sym("ArenaAttachAnchor893"), "488b05"),
        (pe_sym("ArenaAttachAnchor894"), "488b05"), (pe_sym("ArenaAttachAnchor895"), "488b1d"), (pe_sym("ArenaAttachAnchor896"), "488b05"),
        (pe_sym("ArenaAttachAnchor897"), "488b0d"), (pe_sym("ArenaAttachAnchor898"), "488b05"), (pe_sym("ArenaAttachAnchor899"), "488b0d"),
        (pe_sym("ArenaAttachAnchor900"), "488b05"), (pe_sym("ArenaAttachAnchor901"), "488b05"), (pe_sym("ArenaAttachAnchor902"), "4c8b35"),
        (pe_sym("ArenaAttachAnchor903"), "4c8b35"), (pe_sym("ArenaAttachAnchor904"), "4c8b35"),
    ):
        target = pe_sym("AggregateComputePassObjectFamily")
        prefix = bytes.fromhex(load)
        original = (prefix + struct.pack("<i", target - site - 7)).hex()
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c4153")
        emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_startup_meshlet_resource_mask"))
        code.extend(bytes.fromhex("41833b0074020f0b415b9d"))
        emit_rip(thunk, prefix, target)
        jump(thunk, site + 7)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("ReleaseRetailMeshletResourceBank")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_release_startup_meshlet_resources"))
    code.extend(bytes.fromhex("84c075020f0b"))
    emit_rip(thunk, b"\x48\x8b\x1d", pe_sym("RetailMeshletCullingUint5Binding"))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "488b1d2f99e404", thunk, b"\xe9")

    # Keep the mounted SPS1 stream, row override and both stock CPU maps.
    # The native row sidecar owns the linked effect instead of +0x38.
    site = pe_sym("ResolveRetailMountedPresetRowEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4c89ff488db580feffff0fb69500feffff")
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_startup_preset_row"))
    code.extend(bytes.fromhex("83f801"))
    jump(thunk, pe_sym("ApplyRetailMountedPresetRowOverride"), b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b488dbd80feffff31f6"))
    jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e8c9a83ffd", thunk, b"\xe9")

    site = pe_sym("ResolveRetailPresetCanonicalNameForMaskUnion")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4c89ff")
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_startup_preset_name"))
    code.extend(bytes.fromhex("4885c0740a450fb77f42"))
    jump(thunk, pe_sym("ArenaAttachSite432"))
    code.extend(bytes.fromhex("498b47384885c075020f0b450fb77f42"))
    jump(thunk, pe_sym("ArenaAttachSite433"))
    scene_code.extend(code)
    app_retarget(site, "498b4738450fb77f42", thunk, b"\xe9")

    site = pe_sym("ArenaSite115")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_startup_presets_clear"))
    code.extend(bytes.fromhex("84c075020f0b"))
    emit_rip(thunk, b"\x48\x8b\x1d", pe_sym("ArenaAttachGlobal434"))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "488b1d7e03f105", thunk, b"\xe9")

    site = pe_sym("PrepareRetailFullReadyImmediateViews")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_full_im_views"))
    code.extend(bytes.fromhex("83f801"))
    jump(thunk, site + 5, b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))
    jump(thunk, pe_sym("ResolveRetailFullReadyImmediateViewEffect"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e87783fdfb", thunk, b"\xe9")

    # Keep the original fixed-state, format and selector producers for both
    # mode-two immediate recipes, including the original success suffix.
    for site, original in (
        (pe_sym("BuildRetailStartupImRecipeSelectorOne"), "e88243f9fb"),
        (pe_sym("BuildRetailStartupImRecipeSelectorNine"), "e86043f9fb"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("5756525141504151415241534883ec10f30f7f0424")
        emit_rip(thunk, b"\x4c\x8d\x05", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_txd_im_recipe"))
        code.extend(bytes.fromhex("f30f6f04244883c410415b415a41594158595a5e5f83f801"))
        jump(thunk, site + 5, b"\x0f\x84")
        code.extend(bytes.fromhex("85c074020f0b"))
        jump(thunk, pe_sym("BuildRetailStartupImSelectorRecipe"), b"\xe8")
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # The corresponding native frame operation is still guarded. Both
    # instrumentation arms share this CPU setup before their first TLS write.
    site = pe_sym("GuardRetailStartupImRecipeDrawConsumer")
    original = "c784240c15000000000000"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray(b"\x9c")
    emit_rip(thunk, b"\x48\x83\x3d", pe_sym("RetailLateImRecipeEffect"), b"\0")
    code.extend(bytes.fromhex("75020f0b9d" + original))
    jump(thunk, site + len(bytes.fromhex(original)))
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    for site, original, replay in (
        (pe_sym("ArenaAttachAnchor908"), "488b1def5dae05", b"\x48\x8b\x1d"),
        (pe_sym("ArenaAttachAnchor909"), "4c8b358639ae05", b"\x4c\x8b\x35"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c4153")
        emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_startup_claim_uimap_native"))
        code.extend(bytes.fromhex("41803b00415b74020f0b9d"))
        emit_rip(thunk, replay, pe_sym("ArenaAttachGlobal910"))
        jump(thunk, site + 7)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # Guard the real draw and hierarchical-depth readers for this owner.
    for site, original, compare, root in (
        (pe_sym("ProcessRetailDecorationSceneLists"), "554889e54157", "493b3b", None),
        (pe_sym("ArenaAttachAnchor912"), "4c8b054714ad05", "4d3b03", pe_sym("RetailDecorationBlendManager")),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray()
        if root is not None:
            emit_rip(thunk, b"\x4c\x8b\x05", root)
        code.extend(bytes.fromhex("9c4153"))
        regular_return = None
        if site == pe_sym("ProcessRetailDecorationSceneLists"):
            emit_rip(thunk, b"\x4c\x8d\x1d", pe_sym("UnlockRetailDecorationBlendManager"))
            code.extend(bytes.fromhex("4c395c24107400"))
            regular_return = len(code) - 1
        emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_decoration_resources_owner"))
        code.extend(bytes.fromhex("49833b007407" + compare + "75020f0b"))
        if regular_return is not None:
            code[regular_return] = len(code) - regular_return - 1
        code.extend(bytes.fromhex("415b9d"))
        if root is None:
            code.extend(bytes.fromhex(original))
        jump(thunk, site + len(bytes.fromhex(original)))
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # Both instruction-site hooks retain the prepared stock constructor
    # inputs and original vector state for the legacy arm.
    for site, original, rejoin, symbol in (
        (pe_sym("CreateRetailDecorationColorMipFamilies"), "8a93d0000000", pe_sym("CreateRetailDecorationDepthHiZFamilies"), b"skylinevice_prepare_decoration_colors"),
        (pe_sym("CreateRetailDecorationDepthHiZFamilies"), "41beb0050000", pe_sym("ArenaAttachSite918"), b"skylinevice_prepare_decoration_depth"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c505756525141504151415241534881ec00040000480fae0424")
        emit_ymm_stack_moves(0x7f, 0x200)
        code.extend(bytes.fromhex("4889de"))
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(symbol))
        code.extend(bytes.fromhex("83f801760983f8037502cd410f0b"))
        emit_ymm_stack_moves(0x6f, 0x200)
        code.extend(bytes.fromhex("480fae0c244881c40004000085c0415b415a41594158595a5e5f5874069d"))
        jump(thunk, rejoin)
        code.extend(bytes.fromhex("9d" + original))
        jump(thunk, site + 6)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # Replace the three console mapping calls as one owned CPU reservation.
    # The title still publishes the base and builds its page tables and slices.
    site = pe_sym("call_sceKernelReserveVirtualRange_8aaf3b5")
    original = (
        "e826764b0085c07402cd41e83b764b004c8d4dc0b9000001004889c64c89fa"
        "41b80b00000031ffe80f764b0085c07402cd414c8b45c0488d7dc841b900000100"
        "4c89feba02000000b910004000e809764b0085c07402cd41"
    )
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4c89ff4c89e6")
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_startup_resource_arena_backing"))
    code.extend(bytes.fromhex("4885c07504cd410f0b488945c8"))
    jump(thunk, pe_sym("ResumeRetailFixedCpuArenaPageSetup"))
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("call_sceKernelMunmap_6e324db")
    original = "e84045130285c07402cd414c89f74c89fee8bf44130285c07402cd41"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4c89f74c89fe")
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_release_startup_resource_arena_backing"))
    code.extend(bytes.fromhex("83f8017404cd410f0b"))
    jump(thunk, pe_sym("ClearRetailFixedCpuArenaTeardownState"))
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    # Resolve the original map declarations in order. A genuine catalog
    # miss reports the original missing effect through the title's lookup.
    site = pe_sym("RequireRetailUiMapEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_map_effects"))
    code.extend(bytes.fromhex("83f801750b"))
    emit_rip(thunk, b"\x8a\x15", pe_sym("ArenaAttachGlobal439"))
    jump(thunk, pe_sym("PrepareRetailMapFixedStateRecipes"))
    code.extend(bytes.fromhex("85c07513"))
    emit_rip(thunk, b"\x48\x8d\x3d", pe_sym("ArenaAttachTable441"))
    code.extend(bytes.fromhex("31f6"))
    jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
    jump(thunk, site + 5)
    for status, literal in ((3, pe_sym("ArenaAttachTable919")), (4, pe_sym("ArenaAttachTable920"))):
        code.extend(bytes((0x83, 0xf8, status, 0x75, 0x10)))
        emit_rip(thunk, b"\x48\x8d\x3d", literal)
        code.extend(bytes.fromhex("31f6"))
        jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
        code.extend(b"\x0f\x0b")
    code.extend(b"\x0f\x0b")
    scene_code.extend(code)
    app_retarget(site, "e8b4c93000", thunk, b"\xe9")

    site = pe_sym("PrepareRetailMapFixedStateRecipes")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("575652514150415141524153")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_map_states"))
    code.extend(bytes.fromhex("415b415a41594158595a5e5f83f801"))
    jump(thunk, pe_sym("ArenaAttachSite443"), b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))
    emit_rip(thunk, b"\xc5\xfb\x12\x05", pe_sym("ArenaAttachTable444"))
    jump(thunk, site + 8)
    scene_code.extend(code)
    app_retarget(site, "c5fb1205908a6506", thunk, b"\xe9")

    # The stock streaming reference at D1F0 precedes the CPU warmup.
    site = pe_sym("WarmRetailMapPipelineCacheRecipes")
    original = "bf0a000000be01000000"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    if not observe_map_stream:
        code.extend(bytes.fromhex("575652514150415141524153"))
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_map_warmup"))
        code.extend(bytes.fromhex("415b415a41594158595a5e5f83f801"))
        jump(thunk, pe_sym("reference___stack_chk_guard_363e0c4"), b"\x0f\x84")
        code.extend(bytes.fromhex("85c0750f" + original))
        jump(thunk, site + len(bytes.fromhex(original)))
        code.extend(bytes.fromhex("83f803750e"))
        emit_rip(thunk, b"\x48\x8d\x3d", pe_sym("ArenaAttachTable923"))
        code.extend(bytes.fromhex("31f6"))
        jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
    code.extend(b"\x0f\x0b")
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    # Fog-of-war setup shares the mounted map effect but owns its own
    # selectors, raster keys, resource banks and CPU warmup.
    site = pe_sym("RequireRetailFogUiMapEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("5756")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_map_fow"))
    code.extend(bytes.fromhex("5e5f83f801"))
    jump(thunk, pe_sym("ArenaAttachSite445"), b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))
    jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e853cf3000", thunk, b"\xe9")

    # Keep both stock shell allocations, counts, flags and failure branches.
    for site, original in (
        (pe_sym("InitializeRetailFogGpsVertexBank"), "e8aa246402"),
        (pe_sym("InitializeRetailFogGpsIndexBank"), "e845246402"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("4883ec10")
        emit_rip(thunk, b"\x48\x8d\x05", 0)
        code.extend(bytes.fromhex("48890424"))
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_map_bank"))
        code.extend(bytes.fromhex("4883c41083f80176020f0b"))
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("WarmRetailMapFogOfWarPipelineRecipes")
    original = "48b80003000007880170"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_map_fow_recipes"))
    code.extend(bytes.fromhex("83f801"))
    jump(thunk, pe_sym("ArenaAttachSite447"), b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b" + original))
    jump(thunk, site + len(bytes.fromhex(original)))
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    # Keep stock allocation and cleanup of the two diagnostic warmup rows.
    # The native interner leaves the temporary stock program list empty.
    site = pe_sym("ExpandRetailMapDiagnosticRectangleStages")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("5756525141504151")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_map_diagnostic"))
    code.extend(bytes.fromhex("41594158595a5e5f83f801"))
    jump(thunk, site + 5, b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))
    jump(thunk, pe_sym("AppendRetailGraphicsRecipeStageRows"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e85e5cf004", thunk, b"\xe9")

    # This independent scheduler callback runs its own uiMap publication.
    site = pe_sym("RequireRetailAreaUiMapEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("5756")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_claim_uimap"))
    code.extend(bytes.fromhex("5e5f83f801"))
    jump(thunk, pe_sym("PrepareRetailAreaUiMapFixedStates"), b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))
    jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e89263a100", thunk, b"\xe9")

    site = pe_sym("PrepareRetailAreaUiMapFixedStates")
    original = "c4e27d1905e134d606"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_claim_uimap_states"))
    code.extend(bytes.fromhex("83f801"))
    jump(thunk, pe_sym("ArenaAttachSite451"), b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))
    emit_rip(thunk, b"\xc4\xe2\x7d\x19\x05", pe_sym("ArenaAttachTable452"))
    jump(thunk, site + 9)
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    # Keep the original tail-call return to the marker and worker epilogue.
    site = pe_sym("WarmRetailAreaUiMapGraphicsConfigurations")
    original = "554889e5415741564155415453"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4883ec08")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_claim_uimap_recipes"))
    code.extend(bytes.fromhex("4883c40883f8017501c385c074020f0b" + original))
    jump(thunk, site + len(bytes.fromhex(original)))
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    # QR startup keeps its original TLS balance and resource constructors.
    site = pe_sym("RequireRetailQrCodeEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("5756")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_qr_effect"))
    code.extend(bytes.fromhex("5e5f85c0750a"))
    jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
    jump(thunk, site + 5)
    code.extend(bytes.fromhex("83f80174020f0b"))
    jump(thunk, pe_sym("ArenaAttachSite1238"), b"\xe8")
    code.extend(bytes.fromhex("ff88000c00004531e4bf40000000"))
    jump(thunk, pe_sym("ArenaAttachSite455"))
    scene_code.extend(code)
    app_retarget(site, "e823599200", thunk, b"\xe9")

    site = pe_sym("SelectRetailQrDrawTarget")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("9c41 53")
    emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_startup_qr_effect_native"))
    code.extend(bytes.fromhex("41803b00415b74020f0b9d"))
    emit_rip(thunk, b"\x4c\x8b\x25", pe_sym("RetailQrAnonymousColorTargetShell"))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "4c8b251639a805", thunk, b"\xe9")

    # Keep the title shell, original allocation-failure branches and the
    # mounted request. The Vulkan objects have separate native ownership.
    for site, original, stock_target, native_export, args, result in (
        (pe_sym("CreateRetailQrDataBufferBank"), "e85fc3f1ff", pe_sym("CreateRetailRotatingSlotTableChildren"), b"skylinevice_prepare_startup_qr_data", "", ""),
        (pe_sym("CreateRetailNamedQrColorTarget"), "e8f16d8400", pe_sym("PrimKeyedtargetTexture"), b"skylinevice_prepare_startup_qr_target", "448b0c244989c84889d14889f289fe", "31c0"),
        (pe_sym("CreateRetailAnonymousQrColorTarget"), "e8b26d8400", pe_sym("PrimKeyedtargetTexture"), b"skylinevice_prepare_startup_qr_target", "448b0c244989c84889d14889f289fe", "31c0"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("4153")
        emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_startup_qr_effect_native"))
        code.extend(bytes.fromhex("41803b00415b750a"))
        jump(thunk, stock_target, b"\xe8")
        jump(thunk, site + 5)
        code.extend(bytes.fromhex(args))
        emit_rip(thunk, b"\x48\x8d\x35" if site == pe_sym("CreateRetailQrDataBufferBank") else b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(native_export))
        code.extend(bytes.fromhex("83f80176020f0b" + result))
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # QR payload upload, after the selected-record byte == 1 test and before
    # 0133E600 selects a legacy child. Keep the queue consumption/epilogue.
    site = pe_sym("GuardRetailFrameActiveLateCopy")
    original = "4901c648833dadc3250700"
    thunk = scene_code_rva + len(scene_code)
    t = _Thunk(thunk, site, original, {
        "owner": va + iat + 8 * names.index(b"skylinevice_startup_qr_effect_native"),
        "upload": va + iat + 8 * names.index(b"skylinevice_upload_startup_qr_data"),
    })
    t.test_mask("owner")
    t.rel("0f84", "stock")
    # The profiling/locking callbacks are not part of this native arm.
    t.rel("48833d", pe_sym("ThirdFinishWeakCell") - 1)
    t.emit("00")
    t.rel("0f85", "reject")
    t.rel("48833d", pe_sym("ArenaAttachGlobal934") - 1)
    t.emit("00")
    t.rel("0f85", "reject")
    t.emit("4c8b9c2400020000498b4340498d3406")
    t.image()
    # Resolve the title's PE TLS index, not Windows TLS slot zero.
    t.emit("8b473c8b8407d000000085c0")
    t.rel("0f84", "reject")
    t.emit("488b4407108b00654c8b1425580000004d85d2")
    t.rel("0f84", "reject")
    t.emit("498b04c24885c0")
    t.rel("0f84", "reject")
    t.emit("0fb69050120000")  # edx = u8[TLS + 1340h - F0h]
    t.call("upload")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume(sym("ArenaAttachSite457"))
    t.at("stock")
    t.restore()
    # add r14, rax followed by cmp qword [rip+disp32], 0.
    t.replay(6, 11)
    scene_code.extend(t.finish())
    app_retarget(site, original, thunk, b"\xe9")

    # Bind the procedural texture before stock publishes the dictionary.
    site = pe_sym("LinkRetailAnonymousQrTargetToProceduralDictionary")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("575652514150415141524153")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_link_startup_qr_dictionary"))
    code.extend(bytes.fromhex("415b415a41594158595a5e5f85c0750c"))
    emit_rip(thunk, b"\x48\x8b\x05", pe_sym("RetailQrAnonymousColorTargetShell"))
    jump(thunk, site + 7)
    code.extend(bytes.fromhex("83f80174020f0b"))
    emit_rip(thunk, b"\x4c\x8b\x35", pe_sym("RetailQrProceduralDictionary"))
    emit_rip(thunk, b"\x48\x8d\x3d", pe_sym("RetailTxdStore"))
    jump(thunk, pe_sym("ResumeRetailAfterQrProceduralDictionaryLink"))
    scene_code.extend(code)
    app_retarget(site, "488b053cf5ed08", thunk, b"\xe9")

    site = pe_sym("PublishRetailQrProceduralDictionaryRegistration")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4c8930505756525141504151415241534883ec084889c689da")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_publish_startup_qr_dictionary"))
    code.extend(bytes.fromhex("83f80176020f0b4883c408415b415a41594158595a5e5f58"))
    emit_rip(thunk, b"\x03\x35", pe_sym("ArenaAttachGlobal462"))
    jump(thunk, pe_sym("ArenaAttachSite463"))
    scene_code.extend(code)
    app_retarget(site, "4c8930033518e9760b", thunk, b"\xe9")

    # Preserve the original caller's promotion predicate and CPU teardown.
    site = pe_sym("PromoteRetailNamedQrTargetToProceduralDictionary")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4883ec08")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_promote_startup_qr_dictionary"))
    code.extend(bytes.fromhex("4883c40885c0750c"))
    emit_rip(thunk, b"\x48\x8b\x05", pe_sym("RetailQrProceduralDictionary"))
    jump(thunk, site + 7)
    code.extend(bytes.fromhex("83f80174020f0bc3"))
    scene_code.extend(code)
    app_retarget(site, "488b05c9415308", thunk, b"\xe9")

    site = pe_sym("ArenaSite95")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("575652514150415141524153")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_startup_qr_dictionary"))
    code.extend(bytes.fromhex("415b415a41594158595a5e5f83f80176020f0b"))
    emit_rip(thunk, b"\x4c\x8b\x35", pe_sym("RetailQrProceduralDictionary"))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "4c8b35f948a205", thunk, b"\xe9")

    site = pe_sym("RequireRetailBlurFiltersEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("57564c89f6")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_blur_effect"))
    code.extend(bytes.fromhex("5e5f85c0750a"))
    jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
    jump(thunk, site + 5)
    code.extend(bytes.fromhex("83f80174020f0b"))
    jump(thunk, pe_sym("ArenaAttachSite1238"), b"\xe8")
    code.extend(bytes.fromhex("ff88000c0000"))
    jump(thunk, pe_sym("CreateRetailBlurFiltersSourceBuffers"))
    scene_code.extend(code)
    app_retarget(site, "e859430000", thunk, b"\xe9")

    site = pe_sym("RequireRetailPostFxLutEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("57564889de")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_postfx_lut"))
    code.extend(bytes.fromhex("5e5f85c0750a"))
    jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
    jump(thunk, site + 5)
    code.extend(bytes.fromhex("83f80174020f0b"))
    jump(thunk, pe_sym("ArenaAttachSite1238"), b"\xe8")
    code.extend(bytes.fromhex("ff88000c0000"))
    jump(thunk, pe_sym("ArenaAttachSite471"))
    scene_code.extend(code)
    app_retarget(site, "e83788fa00", thunk, b"\xe9")

    site = pe_sym("RequireRetailLodLightsEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("5756")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_lod_lights_effect"))
    code.extend(bytes.fromhex("5e5f85c0750a"))
    jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
    jump(thunk, site + 5)
    code.extend(bytes.fromhex("83f80174020f0b"))
    emit_rip(thunk, b"\x0f\xb6\x15", pe_sym("ArenaAttachGlobal473"))
    jump(thunk, pe_sym("PrepareRetailLodLightsFixedStates"))
    scene_code.extend(code)
    app_retarget(site, "e8886d4101", thunk, b"\xe9")

    site = pe_sym("DeclareRetailDeadEyeTargetsEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_deadeye_targets"))
    code.extend(bytes.fromhex("83f801"))
    jump(thunk, pe_sym("ArenaAttachSite475"), b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))
    emit_rip(thunk, b"\x48\x8d\x3d", pe_sym("ArenaAttachTable476"))
    code.extend(bytes.fromhex("31f6"))
    jump(thunk, pe_sym("RequireRetailLegacyDeadEyeTargetsEffect"))
    scene_code.extend(code)
    app_retarget(site, "488d3dd6352b0731f6", thunk, b"\xe9")

    site = pe_sym("RequireRetailWeatheringEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("5756")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_weathering"))
    code.extend(bytes.fromhex("5e5f83f801"))
    jump(thunk, pe_sym("ArenaSite94"), b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))
    jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e8aa6447fd", thunk, b"\xe9")

    site = pe_sym("ArenaSite94")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("575689de")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_weathering_volume"))
    code.extend(bytes.fromhex("5e5f83f801"))
    jump(thunk, site + 5, b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))
    jump(thunk, pe_sym("ArenaAttachSite480"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e8fb4b74fc", thunk, b"\xe9")

    site = pe_sym("ArenaSite56")
    original = "48c7050f7a330800000000"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("9c5057565251415041514152415341544989e44883e4f04881ec00040000480fae0424")
    emit_ymm_stack_moves(0x7f, 0x200)
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_startup_weathering"))
    code.extend(bytes.fromhex("83f80174020f0b"))
    emit_ymm_stack_moves(0x6f, 0x200)
    code.extend(bytes.fromhex("480fae0c244c89e4415c415b415a41594158595a5e5f589d"))
    emit_rip(thunk, b"\x48\xc7\x05", pe_sym("ArenaAttachGlobal481"), b"\0" * 4)
    jump(thunk, site + 11)
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    for site, original, symbol in (
        (pe_sym("LookupRetailPostFxFootageEffect"), "e86677fa00", b"skylinevice_prepare_job_footage"),
        (pe_sym("CheckRetailExistingEmbeddedFootageEffect"), "488b0f4885c9", b"skylinevice_probe_job_footage"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("4153")
        emit_rip(thunk, b"\x4c\x8d\x1d", pe_sym("ResumeRetailAfterRow179FootageParent"))
        code.extend(bytes.fromhex("4c395d08415b"))
        branch = len(code)
        code.extend(b"\x0f\x85\0\0\0\0")
        code.extend(bytes.fromhex("57564889de"))
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(symbol))
        code.extend(bytes.fromhex("5e5f85c0"))
        stock = len(code)
        code.extend(b"\x0f\x84\0\0\0\0")
        code.extend(bytes.fromhex("83f80174020f0b"))
        if site == pe_sym("LookupRetailPostFxFootageEffect"):
            jump(thunk, pe_sym("ArenaAttachSite1238"), b"\xe8")
            code.extend(bytes.fromhex("ff88000c0000"))
        jump(thunk, pe_sym("ArenaAttachSite939"))
        for offset in (branch, stock):
            struct.pack_into("<i", code, offset + 2, len(code) - offset - 6)
        if site == pe_sym("LookupRetailPostFxFootageEffect"):
            jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
        else:
            code.extend(bytes.fromhex(original))
        jump(thunk, site + len(bytes.fromhex(original)))
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("ReleaseRetailRow179FootageBacking")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    jump(thunk, pe_sym("ArenaAttachSite482"), b"\xe8")
    code.extend(bytes.fromhex("4c89f6"))
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_job_footage"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e8b92a7efa", thunk, b"\xe9")

    site = pe_sym("DeclareRetailLocalExposureEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_local_exposure"))
    code.extend(bytes.fromhex("85c0750a"))
    jump(thunk, pe_sym("ArenaAttachSite483"), b"\xe8")
    jump(thunk, site + 5)
    code.extend(bytes.fromhex("83f801740783f80374020f0b"))
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e863396efc", thunk, b"\xe9")

    site = pe_sym("CreateRetailLocalExposureLuminanceGrid")
    original = "c4e279580d4f234106"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4889fe")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_local_exposure_grid"))
    code.extend(bytes.fromhex("83f80176020f0b89c3"))
    jump(thunk, pe_sym("ArenaAttachSite484"))
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("CreateRetailLocalExposureLuminanceTargets")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4883ec0889f289fe")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_local_exposure_luminance"))
    code.extend(bytes.fromhex("4883c40883f80176020f0bc3"))
    scene_code.extend(code)
    app_retarget(site, "554889e541574156", thunk, b"\xe9")

    site = pe_sym("ArenaSite42")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_startup_local_exposure_image_status"))
    code.extend(bytes.fromhex("83f801"))
    jump(thunk, pe_sym("ArenaAttachSite485"), b"\x0f\x86")
    code.extend(bytes.fromhex("83f80374020f0b"))
    emit_rip(thunk, b"\x48\x83\x3d", pe_sym("ArenaAttachGlobal486"), b"\0")
    jump(thunk, site + 8)
    scene_code.extend(code)
    app_retarget(site, "48833d8d67b60700", thunk, b"\xe9")

    for site, original, scope, replay in (
        (pe_sym("ArenaAttachAnchor941"), "4c8b3de6eaf104", 1, b"\x4c\x8b\x3d"),
        (pe_sym("ArenaAttachAnchor942"), "488b1d5cbdf104", 1, b"\x48\x8b\x1d"),
        (pe_sym("ArenaAttachAnchor943"), "554889e55350", 0, None),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray()
        if replay is None:
            code.extend(bytes.fromhex(original))
        code.extend(b"\xbe" + struct.pack("<I", scope))
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_startup_local_exposure_images"))
        code.extend(bytes.fromhex("83f80176020f0b"))
        if replay is not None:
            emit_rip(thunk, replay, pe_sym("ArenaAttachGlobal1240"))
        jump(thunk, site + len(bytes.fromhex(original)))
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("ArenaSite92")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    jump(thunk, pe_sym("ArenaAttachSite1223"), b"\xe8")
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_startup_local_exposure"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e802b970fc", thunk, b"\xe9")

    site = pe_sym("DeclareRetailTurbulentDisplaceEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_turbulent_displace"))
    code.extend(bytes.fromhex("85c0750c"))
    emit_rip(thunk, b"\x48\x8d\x3d", pe_sym("ArenaAttachTable488"))
    jump(thunk, site + 7)
    code.extend(bytes.fromhex("83f80174020f0b"))
    jump(thunk, pe_sym("ArenaAttachSite1238"), b"\xe8")
    code.extend(bytes.fromhex("ff88000c0000"))
    jump(thunk, pe_sym("ArenaAttachSite490"))
    scene_code.extend(code)
    app_retarget(site, "488d3d3e2f3206", thunk, b"\xe9")

    for site, original, stock_target, symbol, args, success in (
        (pe_sym("ConfigureRetailLocalExposureRecipes"), "e8de3727fc", pe_sym("ArenaAttachSite945"), b"skylinevice_configure_startup_local_exposure", "", ""),
        (pe_sym("AllocateRetailTurbulentDisplaceLookupBuffer"), "e8a03cb8fd", pe_sym("CreateRetailStructuredBufferWithEmbeddedView"), b"skylinevice_prepare_startup_turbulent_buffer", "89f189fa4889ce", "31c0"),
        (pe_sym("WarmRetailTurbulentDisplaceGraphicsConfigurations"), "e8e02abefe", pe_sym("ArenaAttachSite949"), b"skylinevice_prepare_startup_turbulent_recipes", "", ""),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("5756525141504151")
        if args:
            code.extend(bytes.fromhex("4889ce89fa8b4c2420"))
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(symbol))
        code.extend(bytes.fromhex("41594158595a5e5f85c0750a"))
        jump(thunk, stock_target, b"\xe8")
        jump(thunk, site + 5)
        code.extend(bytes.fromhex("83f80174020f0b" + success))
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("ArenaSite91")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_startup_turbulent_displace"))
    code.extend(bytes.fromhex("83f80174020f0b"))
    emit_rip(thunk, b"\x48\x8b\x3d", pe_sym("RetailTurbulentDisplaceLegacyLookupBuffer"))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "488b3db3508706", thunk, b"\xe9")

    for site, original, symbol, rip_relative in (
        (pe_sym("ArenaAttachAnchor950"), "488b842410030000", b"skylinevice_startup_local_exposure_owns_declaration", False),
        (pe_sym("GuardRetailTurbulentDisplaceDraw"), "488b3d42daa606", b"skylinevice_startup_turbulent_requires_native_draw", True),
        (pe_sym("ArenaAttachAnchor952"), "488b3dc4d2a606", b"skylinevice_startup_turbulent_requires_native_draw", True),
        (pe_sym("ArenaAttachAnchor953"), "488b0de7d4a606", b"skylinevice_startup_turbulent_requires_native_draw", True),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c5057565251415041514152415341544989e44883e4f04881ec00040000480fae0424")
        emit_ymm_stack_moves(0x7f, 0x200)
        if rip_relative:
            emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(symbol))
        code.extend(bytes.fromhex("85c074020f0b"))
        emit_ymm_stack_moves(0x6f, 0x200)
        code.extend(bytes.fromhex("480fae0c244c89e4415c415b415a41594158595a5e5f589d"))
        stock = bytes.fromhex(original)
        if rip_relative:
            target = site + len(stock) + struct.unpack("<i", stock[-4:])[0]
            emit_rip(thunk, stock[:-4], target)
        else:
            code.extend(stock)
        jump(thunk, site + len(stock))
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    for site, original, flag in (
        (pe_sym("GuardRetailDeadEyeTargetsSemanticConsumer"), "0fb7354724f809", b"skylinevice_startup_deadeye_targets_native"),
        (pe_sym("ArenaAttachAnchor955"), "0fb7350c88130b", b"skylinevice_startup_weathering_native"),
        (pe_sym("ArenaAttachAnchor956"), "488d0d382d7309", b"skylinevice_startup_weathering_native"),
        (pe_sym("ArenaAttachAnchor957"), "40488b1db981130b", b"skylinevice_startup_weathering_native"),
    ):
        stock = bytes.fromhex(original)
        target = site + len(stock) + struct.unpack("<i", stock[-4:])[0]
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c4153")
        emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(flag))
        code.extend(bytes.fromhex("41803b00415b74020f0b9d"))
        emit_rip(thunk, stock[:-4], target)
        jump(thunk, site + len(stock))
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("PrepareRetailLodLightsFixedStates")
    original = "488d5c2458"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("5752")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_lod_lights_configs"))
    code.extend(bytes.fromhex("5a5f83f801"))
    jump(thunk, pe_sym("ArenaAttachSite492"), b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b" + original))
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("EnsureRetailDistantObjectsMountedEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_distant_objects"))
    code.extend(bytes.fromhex("85c0750a"))
    jump(thunk, pe_sym("ArenaAttachSite493"), b"\xe8")
    jump(thunk, site + 5)
    code.extend(bytes.fromhex("83f80174020f0b488d7b10"))
    jump(thunk, pe_sym("ArenaAttachAnchor958"))
    scene_code.extend(code)
    app_retarget(site, "e8d63f4600", thunk, b"\xe9")

    # Keep the independent file and buffer operations between recipe owners.
    for site, original, rejoin, symbol, success in (
        (pe_sym("ArenaAttachAnchor958"), "48b80000803f01010000", pe_sym("ArenaAttachSite959"), b"skylinevice_prepare_distant_objects_raster", "bf88f45a27"),
        (pe_sym("ArenaAttachAnchor960"), "4c8d733841bc0f090000", pe_sym("ArenaAttachSite961"), b"skylinevice_prepare_distant_objects_recipes", ""),
        (pe_sym("ArenaAttachAnchor962"), "48833d09617f0a00", pe_sym("ArenaAttachSite963"), b"skylinevice_prepare_distant_horizon_recipes", ""),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray()
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(symbol))
        # Both replay encodings occupy their original number of bytes.
        code.extend(bytes.fromhex("85c075") + bytes((len(bytes.fromhex(original)) + 5,)))
        if site == pe_sym("ArenaAttachAnchor962"):
            emit_rip(thunk, b"\x48\x83\x3d", pe_sym("RetailDistantObjectsLegacyEffect"), b"\0")
        else:
            code.extend(bytes.fromhex(original))
        jump(thunk, site + len(bytes.fromhex(original)))
        code.extend(bytes.fromhex("83f80174020f0b" + success))
        if site == pe_sym("ArenaAttachAnchor962"):
            emit_rip(thunk, b"\x80\x3d", pe_sym("ArenaAttachGlobal1242"), b"\0")
        jump(thunk, rejoin)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # Keep the generated source records and the title's slot publications.
    for site, original, previous, owner in (
        (pe_sym("ArenaAttachAnchor966"), "e816e1ffff", pe_sym("IndexBuffer_Create"), None),
        (pe_sym("ArenaAttachAnchor968"), "e8d8e0ffff", pe_sym("IndexBuffer_Create"), None),
        (pe_sym("ArenaAttachAnchor970"), "e890376e00", pe_sym("IndexBuffer_Create"), pe_sym("ArenaAttachGlobal972")),
        (pe_sym("ArenaAttachAnchor973"), "e80c376e00", pe_sym("IndexBuffer_Create"), pe_sym("ArenaAttachGlobal975")),
        (pe_sym("ArenaAttachAnchor976"), "e881c84101", pe_sym("ArenaAttachSite977"), None),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("5756525141504151")
        if site == pe_sym("ArenaAttachAnchor976"):
            code.extend(bytes.fromhex("4189ca4c89c14889fa4189f04589d1"))
        else:
            code.extend(bytes.fromhex("4189f84189f1"))
            if owner is None:
                code.extend(bytes.fromhex("4c89fa"))
            else:
                emit_rip(thunk, b"\x48\x8d\x15", owner)
        code.extend(b"\xbe" + struct.pack("<I", site - 0x10000))
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_lod_buffer"))
        code.extend(bytes.fromhex("41594158595a5e5f83f803750a"))
        jump(thunk, previous, b"\xe8")
        jump(thunk, site + 5)
        if site == pe_sym("ArenaAttachAnchor976"):
            code.extend(bytes.fromhex("83f80176020f0bc747180200000085c07504cd410f0b"))
        else:
            code.extend(bytes.fromhex("83f80176020f0b"))
        code.extend(bytes.fromhex("31c0"))
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("ArenaSite82")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_startup_lod_buffers"))
    code.extend(bytes.fromhex("83f80176020f0b"))
    emit_rip(thunk, b"\xc6\x05", pe_sym("ArenaAttachGlobal495"), b"\0")
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "c605bde05d0500", thunk, b"\xe9")

    # Register the two procedural render completion labels on their real
    # stock pointer-pair owner. Their legacy descriptor entries remain cold.
    for site, original in (
        (pe_sym("RegisterRetailLod16NamedRegistryRecord"), "e83557a000"),
        (pe_sym("RegisterRetailSecondLod16CompletionLabel"), "e81a57a000"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("4189c889d189f24889fe")
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_lod_marker"))
        code.extend(bytes.fromhex("83f80174020f0b"))
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("RetireRetailLod16CompletionLabels")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_startup_lod_markers"))
    code.extend(bytes.fromhex("83f80176020f0b"))
    emit_rip(thunk, b"\x48\x8b\x1d", pe_sym("ArenaAttachGlobal496"))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "488b1d55e65d05", thunk, b"\xe9")

    for site, original, mask, tail in (
        (pe_sym("ArenaAttachAnchor982"), "4d8b2e488d842480030000", 1, None),
        (pe_sym("ArenaAttachAnchor983"), "4c8b38488d8550ffffff", 1, None),
        (pe_sym("ArenaAttachAnchor984"), "498b7e08488d0dbbc0d102", 2, pe_sym("ArenaAttachSite985")),
        (pe_sym("ArenaAttachAnchor986"), "4c8b7808488d8550ffffff", 2, None),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c4153")
        emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_startup_lod_marker_mask"))
        code.extend(bytes.fromhex("41f703") + struct.pack("<I", mask) + bytes.fromhex("415b74020f0b9d"))
        if tail is None:
            code.extend(bytes.fromhex(original))
        else:
            code.extend(bytes.fromhex(original[:8]))
            emit_rip(thunk, b"\x48\x8d\x0d", tail)
        jump(thunk, site + len(bytes.fromhex(original)))
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    for site, original, mask, replay in (
        (pe_sym("ArenaAttachAnchor987"), "498b442418", 0x0FFF, None),
        (pe_sym("ArenaAttachAnchor988"), "488b00483983c8240100", 0x3000, None),
        (pe_sym("ArenaAttachAnchor989"), "488b05a4ce2e08", 0x1000, pe_sym("ArenaAttachGlobal972")),
        (pe_sym("ArenaAttachAnchor991"), "498b14c64885d2", 0x4000, None),
        (pe_sym("ArenaAttachAnchor992"), "498b34c64885ff", 0x4000, None),
        (pe_sym("ArenaAttachAnchor993"), "498b34c64885ff", 0x4000, None),
        (pe_sym("ArenaAttachAnchor994"), "e8ffb70cfb", 0x4000, pe_sym("ArenaAttachSite995")),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c4153")
        emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_startup_lod_buffer_mask"))
        code.extend(bytes.fromhex("41f703") + struct.pack("<I", mask) + bytes.fromhex("415b74020f0b9d"))
        if site == pe_sym("ArenaAttachAnchor994"):
            jump(thunk, replay, b"\xe8")
        elif replay is not None:
            emit_rip(thunk, b"\x48\x8b\x05", replay)
        else:
            code.extend(bytes.fromhex(original))
        jump(thunk, site + len(bytes.fromhex(original)))
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("RequireRetailDecorationBlendEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("57564889de")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_decoration_effect"))
    code.extend(bytes.fromhex("5e5f85c0750a"))
    jump(thunk, pe_sym("RequireRetailRegisteredShaderEffect"), b"\xe8")
    jump(thunk, site + 5)
    code.extend(bytes.fromhex("83f80174020f0b0fb6935a060000"))
    jump(thunk, pe_sym("ArenaAttachSite498"))
    scene_code.extend(code)
    app_retarget(site, "e821b6ffff", thunk, b"\xe9")

    # Stock retains the original constant-buffer shell on either AL result.
    site = pe_sym("CreateRetailDecorationConstantsBacking")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4c89c14c89fa4889de")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_decoration_constants"))
    code.extend(bytes.fromhex("83f80176020f0b"))
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e898182dff", thunk, b"\xe9")

    site = pe_sym("PrepareRetailDecorationPipelineConfigurations")
    original = "41c7450801011500"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("9c505756525141504151415241534881ec00040000480fae0424")
    emit_ymm_stack_moves(0x7f, 0x200)
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_decoration_deferred_providers"))
    code.extend(bytes.fromhex("89c24889de"))
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_decoration_configs"))
    code.extend(bytes.fromhex("83f80176020f0b"))
    emit_ymm_stack_moves(0x6f, 0x200)
    code.extend(bytes.fromhex("480fae0c244881c40004000085c0415b415a41594158595a5e5f5874069d"))
    jump(thunk, pe_sym("ArenaAttachSite499"))
    code.extend(bytes.fromhex("9d" + original))
    jump(thunk, site + 8)
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("ArenaSite86")
    original = "554889e54157"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("574889fe")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_startup_decoration_configs"))
    code.extend(bytes.fromhex("84c075020f0b488b3424"))
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_startup_decoration_effect"))
    code.extend(bytes.fromhex("5f84c075020f0b" + original))
    jump(thunk, site + 6)
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    for site, original, owner in (
        (pe_sym("ArenaAttachAnchor997"), "488b8350060000", "4889df"),
        (pe_sym("ArenaAttachAnchor998"), "488b9650060000", "4889f7"),
        (pe_sym("ArenaAttachAnchor999"), "488b8150060000", "4889cf"),
    ):
        thunk = scene_code_rva + len(scene_code)
        # R12 retains the pre-alignment stack through the SysV call.
        code = bytearray.fromhex("9c5057565251415041514152415341544989e44883e4f04881ec00040000480fae0424")
        emit_ymm_stack_moves(0x7f, 0x200)
        code.extend(bytes.fromhex(owner))
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_startup_decoration_effect_active"))
        code.extend(bytes.fromhex("85c074020f0b"))
        emit_ymm_stack_moves(0x6f, 0x200)
        code.extend(bytes.fromhex("480fae0c244c89e4415c415b415a41594158595a5e5f589d" + original))
        jump(thunk, site + 7)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("ArenaSite87")
    original = "4d8bb778060000"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("5756525141504151415241534c89fe")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_decoration_resources"))
    code.extend(bytes.fromhex("415b415a41594158595a5e5f84c075020f0b" + original))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    # These are the parent's CPU color recipes and graphics warmup. Keep
    # the intervening bake context and the live first-cube format separate.
    for site, original, stock_target, symbol, args in (
        (pe_sym("ArenaAttachAnchor1000"), "e8c70a4a01", pe_sym("ArenaAttachSite1001"), b"skylinevice_prepare_postfx_lut_colors", ""),
        (pe_sym("CallRetailPostFxLutBakeContext"), "e8df248201", pe_sym("InitializeRetailPostFxLutBakeContext"), b"skylinevice_prepare_postfx_lut_bake", ""),
        (pe_sym("ArenaAttachAnchor1004"), "e8376dddff", pe_sym("WarmRetailPostFxLutGraphicsConfigurations"), b"skylinevice_prepare_postfx_lut_graphics", "ba00010000488b87889700004885c074040fb65013"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("5756" + args + "4889fe")
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(symbol))
        code.extend(bytes.fromhex("5e5f83f801"))
        jump(thunk, site + 5, b"\x0f\x84")
        code.extend(bytes.fromhex("85c074020f0b"))
        jump(thunk, stock_target, b"\xe8")
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # Detach native bake and effect ownership at the original call sites.
    for site, original, stock_target, symbol, owner in (
        (pe_sym("ArenaAttachAnchor1006"), "e85d6fdfff", pe_sym("ArenaAttachSite1007"), b"skylinevice_retire_postfx_lut_bake", "4c89e6"),
        (pe_sym("ArenaAttachAnchor1008"), "e8a222eff9", pe_sym("DeferredGraphRecordsDeferredGraphRecordsAnchor6"), b"skylinevice_retire_startup_postfx_lut", "4889de"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("5756" + owner)
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(symbol))
        code.extend(bytes.fromhex("5e5f84c075020f0b"))
        jump(thunk, stock_target, b"\xe8")
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # Native color recipes never acquire stock color table IDs.
    site = pe_sym("ArenaSite89")
    original = "410fb7bc249a980000"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4153")
    emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_startup_postfx_lut_native"))
    code.extend(bytes.fromhex("41803b00415b750e" + original))
    jump(thunk, site + 9)
    code.extend(bytes.fromhex("4c89e6"))
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_postfx_lut_configs"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, pe_sym("ArenaAttachSite500"))
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    # These readers need actual LUT bake or graphics recording inputs.
    for site, original in (
        (pe_sym("ArenaAttachAnchor1010"), "498b86c89e0000"),
        (pe_sym("ArenaAttachAnchor1011"), "0fb78998980000"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c4153")
        emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_startup_postfx_lut_native"))
        code.extend(bytes.fromhex("41803b00415b74020f0b9d" + original))
        jump(thunk, site + 7)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("InternRetailBlurFiltersParentColorState")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("57564889fa4889de")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_blur_color"))
    code.extend(bytes.fromhex("5e5f83f801"))
    jump(thunk, pe_sym("ResumeRetailBlurFiltersColorCanary"), b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))
    jump(thunk, pe_sym("Row189VehicleDepthStateInterner"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e8cb88a1fd", thunk, b"\xe9")

    # Keep both exact CPU sources and the stock owner's canary and teardown.
    site = pe_sym("CreateRetailBlurFiltersSourceBuffers")
    original = "498b86d0010000"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4c89f6")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_blur_buffers"))
    code.extend(bytes.fromhex("83f801"))
    jump(thunk, pe_sym("ResumeRetailAfterBlurFiltersSourceBuffers"), b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b" + original))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("WarmRetailBlurFiltersWorkerRecipes")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_blur_recipes"))
    code.extend(bytes.fromhex("83f801"))
    jump(thunk, site + 5, b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))
    jump(thunk, pe_sym("ArenaAttachSite504"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e872a108fe", thunk, b"\xe9")

    # Other callers must not warm stock passes for this native Blur receiver.
    site = pe_sym("ArenaSite11")
    original = "554889e54157"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray(b"\x9c")
    emit_rip(thunk, b"\x48\x3b\x3d", pe_sym("RetailBlurFiltersOwner"))
    code.extend(bytes.fromhex("75134153"))
    emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_startup_blur_effect_native"))
    code.extend(bytes.fromhex("41803b00415b74020f0b9d" + original))
    jump(thunk, site + 6)
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("CreateRetailBlurWorkerMountedBlobStorage")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("89fa4889ce")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_job_blob"))
    code.extend(bytes.fromhex("83f80174020f0b31c0"))
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e88bae4bfd", thunk, b"\xe9")

    for site, original, symbol, owner, root in (
        (pe_sym("RetireRetailBlurFiltersSourceChildren"), "488bbbc0010000", b"skylinevice_retire_startup_blur_buffers", "4889de", None),
        (pe_sym("ArenaAttachAnchor1013"), "488b3d9b99e404", b"skylinevice_retire_startup_job_blob", "", pe_sym("RetailBlurWorkerMountedBlobLegacyRoot")),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("575652514150415141524153" + owner)
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(symbol))
        code.extend(bytes.fromhex("84c075020f0b"))
        code.extend(bytes.fromhex("415b415a41594158595a5e5f"))
        if root is None:
            code.extend(bytes.fromhex(original))
        else:
            emit_rip(thunk, b"\x48\x8b\x3d", root)
        jump(thunk, site + 7)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # The fresh receiver's color ID is uninitialized until the stock interner.
    # Retire the native owner at that ID's release, before the stock shell free.
    site = pe_sym("ReadRetailBlurFiltersColorIdentityForRelease")
    original = "0fb77b08e8542ab2ff"
    thunk = _Thunk(scene_code_rva + len(scene_code), site, original, {
        "retire": va + iat + 8 * names.index(b"skylinevice_retire_startup_blur_effect"),
    })
    thunk.emit("4889de")
    thunk.image()
    thunk.call("retire")
    thunk.emit("83f801")
    thunk.rel("0f87", "reject")
    thunk.rel("0f82", "stock")
    thunk.restore()
    thunk.resume()
    thunk.at("stock")
    thunk.restore()
    thunk.emit("0fb77b08")
    thunk.rel("e8", pe_sym("ArenaAttachSite506"))
    thunk.resume()
    scene_code.extend(thunk.finish())
    app_retarget(site, original, thunk.base, b"\xe9")

    for site, original, symbol, replay, root in (
        (pe_sym("GuardRetailBlurFiltersDrawBindings"), "0fb781b6010000", b"skylinevice_startup_blur_buffers_native", None, None),
        (pe_sym("ArenaAttachAnchor1016"), "488b0d3414470b", b"skylinevice_startup_job_blob_native", b"\x48\x8b\x0d", pe_sym("RetailBlurWorkerMountedBlobLegacyRoot")),
        (pe_sym("ArenaAttachAnchor1018"), "488d0da15a1105", b"skylinevice_startup_blur_recipes_native", b"\x48\x8d\x0d", pe_sym("ArenaAttachGlobal1019")),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c4153")
        emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(symbol))
        code.extend(bytes.fromhex("41803b00415b74020f0b9d"))
        if replay is None:
            code.extend(bytes.fromhex(original))
        else:
            emit_rip(thunk, replay, root)
        jump(thunk, site + 7)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("ArenaSite131")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray(b"\x9c")
    emit_rip(thunk, b"\x48\x83\x3d", pe_sym("RetailEarlyImEffectOwner"), b"\0")
    code.extend(bytes.fromhex("75020f0b9d"))
    emit_rip(thunk, b"\x0f\xb7\x0d", pe_sym("ArenaAttachGlobal508"))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "0fb70dbbac2f02", thunk, b"\xe9")

    # These are actual draw producers. Once native initialization is ready,
    # guard the first legacy context use or stock effect-pointer reader.
    for site, original, effect_load in (
        (pe_sym("SelectRetailImRectangleFallback"), "554889e5415741564155415453", False),
        (pe_sym("ArenaAttachAnchor1021"), "554889e5415741565350", False),
        (pe_sym("ArenaAttachAnchor1022"), "4c8b35c9e02802", True),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray(b"\x9c")
        emit_rip(thunk, b"\x80\x3d", pe_sym("RetailModeTwoMapReadyByte"), b"\0")
        code.extend(bytes.fromhex("740c"))
        emit_rip(thunk, b"\x48\x83\x3d", pe_sym("RetailUiMapEffect"), b"\0")
        code.extend(bytes.fromhex("75020f0b9d"))
        if effect_load:
            emit_rip(thunk, b"\x4c\x8b\x35", pe_sym("RetailUiMapEffect"))
        else:
            code.extend(bytes.fromhex(original))
        jump(thunk, site + len(bytes.fromhex(original)))
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    for site, original, load, target, flag in (
        (pe_sym("ArenaAttachAnchor1025"), "488b1d8284cc05", b"\x48\x8b\x1d", pe_sym("RetailFogGpsVertexBankShell"), b"skylinevice_startup_map_bank_ready_mask"),
        (pe_sym("ArenaAttachAnchor1027"), "4c8b35a0c19507", b"\x4c\x8b\x35", pe_sym("RetailMapFogLegacyUiMapEffect"), b"skylinevice_startup_map_fow_native"),
        (pe_sym("ArenaAttachAnchor1029"), "4c8b35e59c2802", b"\x4c\x8b\x35", pe_sym("RetailMapFogLegacyUiMapEffect"), b"skylinevice_startup_map_fow_native"),
        (pe_sym("ArenaAttachAnchor1031"), "4c8b2dbb40ce0a", b"\x4c\x8b\x2d", pe_sym("ArenaAttachGlobal1032"), b"skylinevice_full_im_views_native"),
        (pe_sym("ArenaAttachAnchor1033"), "488b15e92c1a0d", b"\x48\x8b\x15", pe_sym("ArenaAttachGlobal1034"), b"skylinevice_full_zero_constant_native"),
        (pe_sym("ArenaAttachAnchor1035"), "488b15eadd180d", b"\x48\x8b\x15", pe_sym("ArenaAttachGlobal1034"), b"skylinevice_full_zero_constant_native"),
        (pe_sym("ArenaAttachAnchor1037"), "488b150496120b", b"\x48\x8b\x15", pe_sym("ArenaAttachGlobal1034"), b"skylinevice_full_zero_constant_native"),
        (pe_sym("ArenaAttachAnchor1039"), "488b1574f1f207", b"\x48\x8b\x15", pe_sym("ArenaAttachGlobal1034"), b"skylinevice_full_zero_constant_native"),
        (pe_sym("ReadRetailVisibilityBufferForGraphics"), "488b05b7ca320e", b"\x48\x8b\x05", pe_sym("RetailVisibilityBufferLegacyEffect"), b"skylinevice_startup_visibility_buffer_native"),
        (pe_sym("ReadRetailVisibilityBufferForScene"), "488b052b860908", b"\x48\x8b\x05", pe_sym("RetailVisibilityBufferLegacyEffect"), b"skylinevice_startup_visibility_buffer_native"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c4153")
        emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(flag))
        code.extend(bytes.fromhex("41803b0074020f0b415b9d"))
        emit_rip(thunk, load, target)
        jump(thunk, site + 7)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("ArenaSite54")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_full_zero_constant_semantic"))
    code.extend(bytes.fromhex("83f8ff75020f0b"))
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e8da40aefe", thunk, b"\xe9")

    site = pe_sym("CreateRetailFullReadyZeroConstantBuffer")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x83\x3d", pe_sym("ArenaAttachGlobal1034"), b"\x00")
    code.extend(bytes.fromhex("75174889cf"))
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_full_zero_constant"))
    code.extend(bytes.fromhex("83f80176020f0b31c0"))
    jump(thunk, site + 5)
    jump(thunk, pe_sym("CreateRetailStructuredBufferWithEmbeddedView"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e8192c61fd", thunk, b"\xe9")

    site = pe_sym("ArenaSite108")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_full_zero_constant"))
    code.extend(bytes.fromhex("84c075020f0b"))
    emit_rip(thunk, b"\x48\x8b\x3d", pe_sym("ArenaAttachGlobal1034"))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "488b3d6dce4107", thunk, b"\xe9")

    # Keep the overlay's CPU math and its stock semantic-zero return. The
    # regular null-context arm reaches this sink with both CPU blocks ready.
    site = pe_sym("PublishRetailRegularContextConstantPayloads")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4885db")
    jump(thunk, pe_sym("PublishRetailRegularContextConstantPayloads"), b"\x0f\x85")  # patched to the stock replay below
    fallback = len(code) - 4
    emit_rip(thunk, b"\x4c\x8d\x1d", pe_sym("ResumeRetailRegularAfterContextConstants"))
    code.extend(bytes.fromhex("4c395d0874020f0b488d9540ffffff4c8d85d0feffff"))
    emit_rip(thunk, b"\x0f\xb7\x0d", pe_sym("RetailOrdinaryContextConstantSemantic"))
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_publish_regular_context_constants"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, pe_sym("ReturnRetailRegularContextConstantsThroughCookie"))
    struct.pack_into("<i", code, fallback, len(code) - fallback - 4)
    code.extend(bytes.fromhex("4885f6"))
    jump(thunk, pe_sym("ArenaAttachSite516"), b"\x0f\x84")
    code.extend(bytes.fromhex("4189f6"))
    jump(thunk, site + 8)
    scene_code.extend(code)
    app_retarget(site, "4885f674344189f6", thunk, b"\xe9")

    site = pe_sym("CallRetailStartupTextureCompressionCache")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_texture_compression"))
    code.extend(bytes.fromhex("83f801"))
    jump(thunk, site + 5, b"\x0f\x84")
    code.extend(bytes.fromhex("85c074020f0b"))
    jump(thunk, pe_sym("PrepareRetailStartupTextureCompressionCache"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e8e71c13fe", thunk, b"\xe9")
    if data[file_offset(site + 5, 4):file_offset(site + 5, 4) + 4] != bytes.fromhex("b0015dc3"):
        raise ValueError("Unexpected texture-compression startup job return")

    site = pe_sym("EnterRetailTextureCompressionWorkConsumer")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("9c4153")
    emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_startup_texture_compression_native"))
    code.extend(bytes.fromhex("41803b0074020f0b415b9d4d8b6608418b7e12"))
    jump(thunk, site + 8)
    scene_code.extend(code)
    app_retarget(site, "4d8b6608418b7e12", thunk, b"\xe9")

    # Keep the mounted lookup and stock 0x20-byte metadata rows. The
    # admitted header reads use actual native scope completion at the sink.
    site = pe_sym("ReserveRetailStartupMountedHeaderBatch")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("85f6741a89f789d689ca4489c1")
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_begin_startup_header_reads"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, site + 5)
    jump(thunk, pe_sym("ReserveRetailStartupAprScope"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e81bbceef7", thunk, b"\xe9")

    site = pe_sym("AppendRetailStartupMountedHeaderRead")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4885c974020f0b4889d14889f24889fe")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_append_startup_header_read"))
    code.extend(bytes.fromhex("84c07504cd410f0b"))
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e8a1d34df8", thunk, b"\xe9")

    site = pe_sym("FinishRetailStartupMountedHeaderBatch")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_finish_startup_header_reads"))
    code.extend(bytes.fromhex("83f801"))
    jump(thunk, pe_sym("ReturnRetailStartupMountedHeaderCount"), b"\x0f\x84")
    code.extend(bytes.fromhex("83f8ff7404cd410f0b807dcc01"))
    jump(thunk, pe_sym("ReturnRetailStartupMountedHeaderCount"), b"\x0f\x85")
    jump(thunk, site + 6)
    scene_code.extend(code)
    app_retarget(site, "807dcc017512", thunk, b"\xe9")

    # Keep the stock batching selection, the real child mount construction
    # and its assigned destinations. Native scopes own the credits and wait.
    site = pe_sym("ReserveRetailStartupPayloadRegistrationScope")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("89f789d689ca4489c1")
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_begin_startup_mount_payloads"))
    code.extend(bytes.fromhex("84c075020f0b"))
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e80a252bfc", thunk, b"\xe9")

    site = pe_sym("ResolveRetailStartupPayloadAppDevice")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8b\x3d", pe_sym("ArenaAttachGlobal521"))
    code.extend(bytes.fromhex("4885ff"))
    jump(thunk, site + 7, b"\x0f\x85")
    code.extend(bytes.fromhex("504883ec08"))
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_startup_mount_payload_device"))
    code.extend(bytes.fromhex("4889c74883c408584885ff75020f0b"))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "488b3dad7c680a", thunk, b"\xe9")

    site = pe_sym("AppendRetailMountedStartupPayloadPhysicalRead")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("57565251415041514d89c14989c84889d14889f24889fe")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_append_startup_mount_payload"))
    code.extend(bytes.fromhex("41594158595a5e5f85c0"))
    jump(thunk, site + 5, b"\x0f\x8f")
    code.extend(bytes.fromhex("7804cd410f0b"))
    jump(thunk, pe_sym("ArenaAttachSite522"), b"\xe8")
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e891010000", thunk, b"\xe9")

    for site, rejoin, original in (
        (pe_sym("DrainRetailMountedStartupPayloadBatch"), pe_sym("ResumeRetailStartupMountedPayloadParser"), "80bdc4fbffff01"),
        (pe_sym("DrainRetailStartupNonBatchPayloadArm"), pe_sym("ArenaAttachSite1048"), "488b8578fbffff"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("bf01000000")
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_finish_startup_mount_payloads"))
        code.extend(bytes.fromhex("83f801750cc685c4fbffff00"))
        jump(thunk, rejoin)
        code.extend(bytes.fromhex("83f8ff7404cd410f0b" + original))
        jump(thunk, site + 7)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # The alternate streaming worker owns these CPU staging slices until
    # its original cleanup. Preserve the indirect allocator on stock routes.
    site = pe_sym("GateRetailAlternateStreamingStageSevenPromotion")
    original = "4983be8000000000"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex(original)
    jump(thunk, pe_sym("CheckRetailStageSevenNonzeroLegacyReceipt"), b"\x0f\x85")
    # This is an instruction-site hook. Save the guest's volatile registers
    # and keep the original stack aligned for the SysV call.
    code.extend(bytes.fromhex("505756525141504151415241534881ec08020000480fae04244c89f6"))
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_startup_scratch_stage_seven"))
    code.extend(bytes.fromhex("83f80276020f0b480fae0c244881c40802000083f801415b415a41594158595a5e5f58"))
    jump(thunk, pe_sym("ArenaAttachSite524"), b"\x0f\x82")
    jump(thunk, pe_sym("PromoteRetailAlternateStreamingStageSevenList"), b"\x0f\x84")
    jump(thunk, pe_sym("DeferRetailAlternateStreamingStageSevenPromotion"))
    scene_code.extend(code)
    app_retarget(site, original + "0f8429030000", thunk, b"\xe9")

    # Native small spans have owned backing and no legacy page-map entry.
    # Keep the original iteration and stage clear for both kinds of span.
    site = pe_sym("ValidateRetailSmallScratchPagePromotion")
    original = "488b74d708"
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("9c505756525141504151415241534881ec00040000480fae0424")
    for reg in range(16):
        code.extend(bytes((0xc4, 0xe1 if reg < 8 else 0x61, 0x7e, 0x7f, 0x84 + 8 * (reg % 8), 0x24)))
        code.extend(struct.pack("<I", 0x200 + 32 * reg))
    code.extend(bytes.fromhex("4c89de4c89ea"))  # RSI = node, RDX = descriptor index
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_startup_scratch_promote_small_row"))
    code.extend(bytes.fromhex("83f80176020f0b"))
    for reg in range(16):
        code.extend(bytes((0xc4, 0xe1 if reg < 8 else 0x61, 0x7e, 0x6f, 0x84 + 8 * (reg % 8), 0x24)))
        code.extend(struct.pack("<I", 0x200 + 32 * reg))
    code.extend(bytes.fromhex("480fae0c244881c40004000085c0415b415a41594158595a5e5f5874069d"))
    jump(thunk, pe_sym("AdvanceRetailStageSevenDescriptor"))
    code.extend(bytes.fromhex("9d" + original))
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    # Keep the stock payload exchange and publish the resulting native
    # ownership before stock queues the displaced payload for retirement.
    site = pe_sym("ExchangeRetailAlternateStreamingScratchNodePayloads")
    original = (
        "c4c17c104708c4c17c104f28c4c17c105748c4c17c105f58"
        "c5fc119d10feffffc5fc119500feffffc5fc118de0fdffffc5fc1185c0fdffff"
        "c5fc104108c5fc104928c5fc105148c5fc105958"
        "c4c17c115f58c4c17c115748c4c17c114f28c4c17c114708"
        "c5fe6f85c0fdffffc5fe6f8de0fdffffc5fe6f9500feffffc5fc109d10feffff"
        "c5fc115958c5fe7f5148c5fe7f4928c5fe7f4108"
    )
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()

    def scratch_exchange_call(symbol):
        code.extend(bytes.fromhex("9c505756525141504151415241534881ec00020000"))
        # vmovdqu [rsp + displacement], ymm0..15, then reverse after the call.
        for reg in range(16):
            code.extend(bytes((0xc4, 0xe1 if reg < 8 else 0x61, 0x7e, 0x7f, 0x84 + 8 * (reg % 8), 0x24)))
            code.extend(struct.pack("<I", 32 * reg))
        code.extend(bytes.fromhex("4889ca4c89fe"))
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(symbol))
        code.extend(bytes.fromhex("83f801740783f8ff74020f0b"))
        for reg in range(16):
            code.extend(bytes((0xc4, 0xe1 if reg < 8 else 0x61, 0x7e, 0x6f, 0x84 + 8 * (reg % 8), 0x24)))
            code.extend(struct.pack("<I", 32 * reg))
        code.extend(bytes.fromhex("4881c400020000415b415a41594158595a5e5f589d"))

    scratch_exchange_call(b"skylinevice_begin_startup_scratch_exchange")
    code.extend(bytes.fromhex(original))
    scratch_exchange_call(b"skylinevice_finish_startup_scratch_exchange")
    jump(thunk, pe_sym("ResumeRetailAfterWholeScratchExchange"))
    scene_code.extend(code)
    app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("ReserveRetailAlternateStreamingScratchScope")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("575652514150415189f2488bb5b8fdffff")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_begin_startup_stream_scratch"))
    code.extend(bytes.fromhex("41594158595a5e5f83f801751a"))
    code.extend(bytes.fromhex("48c785c0fdffff00000000c78580fdffff00000000"))
    jump(thunk, pe_sym("ArenaAttachSite529"))
    code.extend(bytes.fromhex("85c0750731db"))
    jump(thunk, pe_sym("reference___stack_chk_guard_8ae1bf4"))
    code.extend(bytes.fromhex("83f8ff7404cd410f0b"))
    jump(thunk, pe_sym("ReserveRetailStartupAprScope"), b"\xe8")
    jump(thunk, pe_sym("ArenaAttachSite532"))
    scene_code.extend(code)
    app_retarget(site, "e818da80f7", thunk, b"\xe9")

    for site, original, resume, size_to_edx, native_epilogue, stock_load in (
        (pe_sym("AllocateRetailAlternateStreamingLargeScratchFirstArm"), "3b0d4834be05", pe_sym("ArenaAttachSite1050"), "4889c2", "4531c0", b"\x3b\x0d"),
        (pe_sym("AllocateRetailAlternateStreamingLargeScratchSecondArm"), "8b0dea31be05", pe_sym("PublishRetailAlternateStreamingScratchAddressSecondArm"), "4889ca", "", b"\x8b\x0d"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("505756525141504151415241534883ec08" + size_to_edx + "4889d9")
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\x48\x8b\x35", pe_sym("RetailAlternateStreamingRequestBank"))
        code.extend(bytes.fromhex("488db6e8bb0000"))
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_alloc_startup_stream_scratch"))
        code.extend(bytes.fromhex("4883c408415b415a41594158595a5e5f4883f8ff"))
        code.extend(bytes((0x74, 9 + len(bytes.fromhex(native_epilogue)))))
        code.extend(bytes.fromhex("4883c408" + native_epilogue))
        jump(thunk, resume)
        code.extend(b"\x58")
        emit_rip(thunk, stock_load, pe_sym("AppAprBatchMemoryOperationLimit") if site == pe_sym("AllocateRetailAlternateStreamingLargeScratchFirstArm") else pe_sym("ArenaAttachGlobal1245"))
        jump(thunk, site + 6)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("ArenaSite122")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("57565251415041514889d94889f24889fe")
    emit_rip(thunk, b"\x48\x8d\x3d", 0)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_alloc_startup_stream_scratch"))
    code.extend(bytes.fromhex("41594158595a5e5f4883f8ff"))
    jump(thunk, pe_sym("ResumeRetailSmallAlternateScratchAllocation"), b"\x0f\x85")
    code.extend(bytes.fromhex("488b07ff10"))
    jump(thunk, pe_sym("ResumeRetailSmallAlternateScratchAllocation"))
    scene_code.extend(code)
    app_retarget(site, "488b07ff10", thunk, b"\xe9")

    for site, original, resume in (
        (pe_sym("RetireRetailAlternateAllLargeTransferScratch"), "8b0dc926be05", pe_sym("ResumeRetailAlternateAfterAllLargeScratchRelease")),
        (pe_sym("SelectRetailAlternateStreamingLargeScratchRelease"), "483d01080000", pe_sym("ResumeRetailAlternateScratchAfterLastUseRelease")),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray()
        mixed = site == pe_sym("SelectRetailAlternateStreamingLargeScratchRelease")
        if mixed:
            code.extend(bytes.fromhex(original))
            jump(thunk, site + 6, b"\x0f\x82")
        code.extend(bytes.fromhex("505756525141504151415241534883ec08"))
        if mixed:
            code.extend(bytes.fromhex("4c89ff4889c2"))
        else:
            emit_rip(thunk, b"\x48\x8b\x3d", pe_sym("RetailAlternateStreamingRequestBank"))
            code.extend(bytes.fromhex("488dbfe8bb00004889c64889ca"))
        code.extend(bytes.fromhex("488d4bf8"))
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_release_startup_stream_scratch"))
        code.extend(bytes.fromhex("4883c408415b415a41594158595a5e5f83f80175094883c408"))
        jump(thunk, resume)
        code.extend(bytes.fromhex("83f8ff7404cd410f0b58"))
        if mixed:
            code.extend(bytes.fromhex(original))
        else:
            emit_rip(thunk, b"\x8b\x0d", pe_sym("ArenaAttachGlobal1245"))
        jump(thunk, site + 6)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("ArenaSite124")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("57565251415041514889ca488d4bf8")
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_release_startup_stream_scratch"))
    code.extend(bytes.fromhex("41594158595a5e5f83f801"))
    jump(thunk, pe_sym("ResumeRetailAlternateScratchAfterLastUseRelease"), b"\x0f\x84")
    code.extend(bytes.fromhex("83f8ff7404cd410f0b498b86e8bb0000ff5010"))
    jump(thunk, pe_sym("ResumeRetailAlternateScratchAfterLastUseRelease"))
    scene_code.extend(code)
    app_retarget(site, "498b86e8bb0000ff5010", thunk, b"\xe9")

    site = pe_sym("reference___stack_chk_guard_8ae1bf4")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_finish_startup_stream_scratch"))
    code.extend(bytes.fromhex("83f8ff740288c3"))
    emit_rip(thunk, b"\x48\x8b\x05", pe_sym("PrimTextureviewGuardSlot"))
    jump(thunk, pe_sym("ArenaAttachSite538"))
    scene_code.extend(code)
    app_retarget(site, "488b05ad839001", thunk, b"\xe9")

    # Use one begin/stock-callback/finish scope for class-6 stores. TXD needs
    # native default views; the plain allocation module only pins its exact
    # staging generation across the no-op callback. All publish stock.
    site = pe_sym("DispatchRetailTxdStoreMixedSourceRelocation")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("5756525141504151")
    if observe_txd_descriptors:
        code.extend(bytes.fromhex("4c89ff"))
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_startup_resource_staging"))
        code.extend(bytes.fromhex("41594158595a5e5f85c0"))
        code.extend(bytes.fromhex("741383f801750c"))
        emit_rip(thunk, b"\x48\x8d\x05", pe_sym("RetailTxdStore"))
        code.extend(bytes.fromhex("4839c774020f0b488b07ff5020"))
    else:
        code.extend(bytes.fromhex("4889d14c89fa4889fe"))
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_begin_startup_txd_views"))
        code.extend(bytes.fromhex("41594158595a5e5f85c079020f0b4883ec10890424488b07ff5020"))
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_finish_startup_txd_views"))
        code.extend(bytes.fromhex("3b0424488d64241074020f0b"))
    jump(thunk, pe_sym("ResumeRetailAfterStreamingStoreLoader"))
    scene_code.extend(code)
    app_retarget(site, "488b07ff5020", thunk, b"\xe9")

    unlowered_txd_calls = [(pe_sym("AllocateMountedTxdSubresourceState"), "e878791001")]
    if observe_txd_descriptors:
        unlowered_txd_calls.append((pe_sym("PrepareRetailTxdTextureRendererBacking"), "e8f7821001"))
    for site, original in unlowered_txd_calls:
        at = file_offset(site, 5)
        if data[at:at + 5] != bytes.fromhex(original):
            raise ValueError(f"Unexpected texture renderer call at PE RVA {site:#x}")
        data[at:at + 5] = b"\x0f\x0b\x90\x90\x90"

    if not observe_txd_descriptors:
        site = pe_sym("PrepareRetailTxdTextureRendererBacking")
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("57565251415041514889f24889fe")
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_check_startup_txd_backing"))
        code.extend(bytes.fromhex("41594158595a5e5f85c079020f0b"))
        jump(thunk, pe_sym("ConfigureRetailTextureBackingAndLayout"), b"\xe8")
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, "e8f7821001", thunk, b"\xe9")

        site = pe_sym("CreateRetailMountedTxdEagerSampledView")
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("57565251415041514889f24889fe")
        emit_rip(thunk, b"\x48\x8d\x3d", 0)
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_create_startup_txd_view"))
        code.extend(bytes.fromhex("41594158595a5e5f4883f8ff"))
        jump(thunk, site + 5, b"\x0f\x85")
        jump(thunk, pe_sym("CreateRetailNormalizedTextureView"), b"\xe8")
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, "e8206b1001", thunk, b"\xe9")

        install_txd_view_edges(scene_code, scene_code_rva, va + iat + 8 * names.index(TXD_VIEW_EDGE), app_retarget)

    install_txd_scatter(scene_code, scene_code_rva, va + iat + 8 * names.index(TXD_SCATTER),
                        app_retarget, read_instructions)

    def export_iat_rva(name):
        return va + iat + 8 * names.index(name)

    scheduler_mode.install(scene_code, scene_code_rva, export_iat_rva(scheduler_mode.EXPORT),
                           read_instructions, app_retarget)

    # The ordered UI renderer has an actual viewport descriptor and no legacy
    # GPU context. Keep the CPU clipping setup and its later stock predicates.
    # Widened ordered-UI viewport guard (prim menugaps, handoff-prim-menugaps.md §1);
    # same Rust export skylinevice_publish_ordered_ui_viewport.
    install_ordered_viewport_guard(scene_code, scene_code_rva, export_iat_rva, app_retarget, ui_context=True)

    # This one stock sentinel returns before touching the ring when bit 3 is
    # clear. Require the exact ordered caller and pair before running it.
    site = pe_sym("ProcessRetailUiOrderedPrimitiveRing")
    original = "554889e541574156"
    thunk = _Thunk(scene_code_rva + len(scene_code), site, original, {})
    thunk.emit("4883bf5802000000")
    thunk.rel("0f85", "stock")
    thunk.emit("4c8b9c2400020000")  # The guest RSP is the saved spill plus 0xd0.
    thunk.rel("488d05", pe_sym("ResumeRetailAfterEmptyOrderedUiRing"))
    thunk.emit("493983d0000000")
    thunk.rel("0f85", "reject")
    thunk.rel("488d05", pe_sym("ArenaAttachGlobal543"))
    thunk.emit("483906")
    thunk.rel("0f85", "reject")
    thunk.emit("48837e0800")
    thunk.rel("0f85", "reject")
    thunk.emit("f6475c08")
    thunk.rel("0f85", "reject")
    thunk.at("stock")
    thunk.restore()
    thunk.replay()
    scene_code.extend(thunk.finish())
    app_retarget(site, original, thunk.base, b"\xe9")

    bilateral_iats = {
        key: export_iat_rva(f"skylinevice_{key}_startup_bilateral_grid".encode())
        for key in ("prepare", "retire")
    }
    bilateral_iats["native"] = export_iat_rva(b"skylinevice_startup_bilateral_grid_native")
    site = pe_sym("ArenaSite19")
    original = "e83437fb00"
    thunk = _Thunk(scene_code_rva + len(scene_code), site, original, bilateral_iats)
    thunk.image()
    thunk.call("prepare")
    thunk.emit("85c0")
    thunk.rel("0f84", "stock")
    thunk.emit("83f801")
    thunk.rel("0f84", "ready")
    thunk.emit("83f803")
    thunk.rel("0f85", "reject")
    thunk.emit("31c0")
    thunk.at("ready")
    thunk.keep_result(low_byte=True)
    thunk.restore()
    thunk.resume(pe_sym("ArenaAttachSite544"))
    thunk.at("stock")
    thunk.restore()
    thunk.replay(1, 5)
    scene_code.extend(thunk.finish())
    app_retarget(site, original, thunk.base, b"\xe9")

    site = pe_sym("ArenaSite77")
    original = "e8809f92fc"
    thunk = _Thunk(scene_code_rva + len(scene_code), site, original, bilateral_iats)
    thunk.image()
    thunk.call("retire")
    thunk.emit("83f801")
    thunk.rel("0f87", "reject")
    thunk.restore()
    thunk.replay(1, 5)
    scene_code.extend(thunk.finish())
    app_retarget(site, original, thunk.base, b"\xe9")

    site = pe_sym("ArenaSite40")
    original = "833df766b80702"
    thunk = _Thunk(scene_code_rva + len(scene_code), site, original, bilateral_iats)
    thunk.rel("833d", pe_sym("ArenaAttachGlobal1063") - 1)
    thunk.emit("02")
    thunk.rel("0f85", "stock")
    thunk.test_mask("native")
    thunk.rel("0f85", "reject")
    thunk.at("stock")
    thunk.restore()
    thunk.replay(2, 7)
    scene_code.extend(thunk.finish())
    app_retarget(site, original, thunk.base, b"\xe9")

    install_row179_taa(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row179_post_effects(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_skin_flush(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row179_depth_of_field(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row179_blurred_heat(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row179_postfx_history(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row179_display_direct(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row179_display_direct_suffix(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row179_display_context(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row179_avg_luminance(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row179_lens_flares(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row179_lens_recipes(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row179_sweep(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                         groups=row179_sweep_groups, avg_luminance_entry=False)
    install_nested_display_dimensions(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_nested_display_attachments(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                                       read_instructions)
    install_nested_display_buffers(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                                   read_instructions)
    install_nested_display_grid_buffers(scene_code, scene_code_rva, export_iat_rva,
                                        app_retarget, read_instructions)
    install_row179_luminance_pyramid(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row179_luminance_resources(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_trail_intersect_geometry(scene_code, scene_code_rva, export_iat_rva,
                                     app_retarget, read_instructions)

    site = pe_sym("ArenaSite80")
    original = "488b47684885c0"
    thunk = _Thunk(scene_code_rva + len(scene_code), site, original, {
        "prepare": export_iat_rva(b"skylinevice_prepare_startup_trail_intersect_warmup"),
    })
    thunk.emit("4889fe")
    thunk.image()
    thunk.call("prepare")
    thunk.emit("83f801")
    thunk.rel("0f87", "reject")
    thunk.rel("0f82", "stock")
    thunk.restore()
    thunk.resume(pe_sym("ArenaAttachSite545"))
    thunk.at("stock")
    thunk.restore()
    thunk.replay()
    scene_code.extend(thunk.finish())
    app_retarget(site, original, thunk.base, b"\xe9")

    site = pe_sym("RequireRetailRow179IndependentImRecipeEffect")
    original = "e8f0fc4101"
    thunk = _Thunk(scene_code_rva + len(scene_code), site, original, {
        "prepare": export_iat_rva(b"skylinevice_prepare_startup_type1_im"),
    })
    thunk.image()
    thunk.call("prepare")
    thunk.emit("83f801")
    thunk.rel("0f87", "reject")
    thunk.rel("0f82", "stock")
    thunk.restore()
    thunk.rel("488b0d", pe_sym("PrimTextureviewGuardSlot"))
    thunk.resume(pe_sym("ArenaAttachSite547"))
    thunk.at("stock")
    thunk.restore()
    thunk.replay(1, 5)
    scene_code.extend(thunk.finish())
    app_retarget(site, original, thunk.base, b"\xe9")

    site = pe_sym("ArenaSite78")
    original = "48833d930b140400"
    thunk = _Thunk(scene_code_rva + len(scene_code), site, original, {
        "native": export_iat_rva(b"skylinevice_startup_type1_im_native"),
    })
    thunk.image()
    thunk.call("native")
    thunk.emit("85c0")
    thunk.rel("0f85", "reject")
    thunk.restore()
    thunk.replay(3, 8)
    scene_code.extend(thunk.finish())
    app_retarget(site, original, thunk.base, b"\xe9")

    install_row181_mirror(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row180_nested_subsurface(scene_code, scene_code_rva, export_iat_rva,
                                     app_retarget, read_instructions)
    install_row180_ph_g4(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_subsurface_half_target(scene_code, scene_code_rva, export_iat_rva,
                                         app_retarget, read_instructions)
    install_row180_compute_graph(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_hair_recipes(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_semantic_fallback(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_uint16_three_lane(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_post_depth_mode7(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_named_scopes(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # misc + agcdirect: after the named-scope arms (handoff-prim-misc/agcdirect).
    install_prim_misc(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_crenderer_init(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_prim_agcdirect(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # r21-p15: third copy of the regular frame-finish tail (06F705E0), existing exports only.
    install_third_finish(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_frame_completion(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_cmd_recorders(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_default_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_smh(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_smh_draw_entry(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_hair_extent_bank(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_default_buffer(scene_code, scene_code_rva, export_iat_rva,
                                  app_retarget, read_instructions)
    install_row180_binning(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row180_bvh(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row180_bvh_markers(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                               read_instructions)
    install_row180_effects(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                           groups=row180_effect_groups)
    install_row180_geometry(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                            read_instructions)
    # Check the stock mask publications before the bounds owner takes the
    # 062F89AD window. Replace the old AB00/08/10 fence only with this batch.
    install_tiled_mask_ranges(scene_code, scene_code_rva, export_iat_rva,
                              app_retarget, read_instructions, enable=arm_tiled_bounds)
    # CS 5-282 laser fallback at 062FB8A3 plus the AB88 alias ranges at
    # 062F8B36/062F944C; replaces the 062FB8A3 consumer guard below.
    install_tiled_laser_fallback(scene_code, scene_code_rva, export_iat_rva,
                                 app_retarget, read_instructions, enable=arm_tiled_bounds)
    # The deferred_tiled screen bounds owner takes the 062F89AD publication
    # and the 062F9B83 consumer guard; it must patch before both installers.
    bounds_sites = DEFERRED_TILED_BOUNDS_SITES if arm_tiled_bounds else ()
    install_tiled_screen_bounds(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                                read_instructions, enable=arm_tiled_bounds)
    install_row180_mode2_buffers(scene_code, scene_code_rva, export_iat_rva,
                                  app_retarget, read_instructions, exclude=bounds_sites)
    install_row180_synthesized_buffers(scene_code, scene_code_rva, export_iat_rva,
                                       app_retarget, read_instructions)
    install_row180_ped_metadata(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row180_ped_samplers(scene_code, scene_code_rva, export_iat_rva,
                                app_retarget, read_instructions)
    install_row180_ped_sampler_readers(scene_code, scene_code_rva, export_iat_rva,
                                       app_retarget, read_instructions)
    install_row180_render_family(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                                 read_instructions)
    install_row180_rotating_banks(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                                  read_instructions)
    install_row180_gpu_scratch(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                               read_instructions)
    install_row180_arena_consumers(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                                   read_instructions)
    install_mode2_geometry(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_geometry_rotation(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                              read_instructions)
    install_row180_stride_two(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                             read_instructions)
    install_depth_pyramid_companion(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row180_late_effects(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row180_late_im(scene_code, scene_code_rva, export_iat_rva, loads_only_retarget(app_retarget), read_instructions)
    install_row180_vehicle_effects(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                                   read_instructions)
    install_row180_rope(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_indirect_lighting(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                              read_instructions)
    install_row180_ph_g3(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_c08fix(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)  # byte checks only
    install_row180_c09_bind(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_deferred_frame_targets(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_deferred_cpu_recipes(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_deferred_tiled(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                            read_instructions)
    laser_sites = (LASER_FALLBACK_SITE,) if arm_tiled_bounds else ()
    install_deferred_tiled_cpu(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                               exclude=tuple(bounds_sites) + laser_sites,
                               read_bytes=read_instructions)
    install_row180_completion(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_deferred_gbuffer_fill(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_deferred_lighting_targets(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_deferred_lighting_runtime(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row180_descriptor_banks(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                                    read_instructions)
    install_deferred_lighting_buffers(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_row180_tiled_buffers(scene_code, scene_code_rva, export_iat_rva,
                                  app_retarget, read_instructions,
                                  exclude=(MASK_FENCE_SITE,) if arm_tiled_bounds else ())
    install_row180_tiled_raw_buffers(scene_code, scene_code_rva, export_iat_rva,
                                     app_retarget, read_instructions)
    install_row180_ph_g1(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                         read_instructions, groups=("C01", "C23"))
    install_row180_c26(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions, enable=arm_c26)
    install_row180_c26_planner(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions, enable=arm_c26)
    install_row180_c26_readers3(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions, enable=arm_c26)
    install_row180_hair_global_buffers(scene_code, scene_code_rva, export_iat_rva,
                                       app_retarget, read_instructions)
    install_row180_hair_key_banks(scene_code, scene_code_rva, export_iat_rva,
                                  app_retarget, read_instructions)
    install_row180_scaled_targets(scene_code, scene_code_rva, export_iat_rva,
                                  app_retarget, read_instructions)
    install_row180_subsurface_buffers(scene_code, scene_code_rva, export_iat_rva,
                                      app_retarget, read_instructions)
    install_row181_indices(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row181_vertices(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row181_terrain_ped(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row181_rest(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row181_grid_readback(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # r56-n2/r57-n2: CS 1409 producer entry 02846300, its eight bind call sites and the
    # result-ring read receipt 028465B4 (nobody anchors those windows). Checks only the
    # unpatched 0133CD19 store, so it is order-independent of ph_g2's 0133CD12 inline cut.
    install_water_readback(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # r57-n2: ctx-interface +68/+90/+168 entries (002266F0, 0195D440, 0195D300, 00226E30, 002272E0).
    install_ctx_interface(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row181_terrain_consumers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row181_river(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row189_vfx_vbuffer(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # texfamily: after vfx_vbuffer; 01BCBCD0 is hooked at entry+8 (ph_g5 anchors its first 8 bytes).
    install_prim_texfamily(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_c06c09(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)  # byte checks only
    install_row180_c06c09_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)  # byte checks only
    install_ui_texture(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row189_visibility_attachment(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # Vehicle paths replay stock unless the Rust opt-in and reader gate both admit.
    install_row189_rest(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row189_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_deferred_graph_records(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                                   read_instructions)
    install_row181_effects(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row181_frame_records(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row188_189(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row189_resources(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_ph_g5(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # Regular post-admission owner at 000B561C (replaces the generic guard there).
    install_c25_post_admission(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_c08_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_c08_triple(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_c08_post(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_c08_lanes(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # typed grid: after ph_g5, which byte-checks the 025D58D0/014CCAA0 prologues.
    install_prim_typedgrid(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_ph_g2(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions, row181_grid=True)
    install_row180_tailB(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_billboard_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_regular_decoration_frontiers(scene_code, scene_code_rva, app_retarget)
    install_regular_decoration_mode(scene_code, scene_code_rva, export_iat_rva, app_retarget)
    install_transient_transition(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row252_placement(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_regular_owner_retire(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_regular_mode1(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # r54-q1: 0114CCEE alternate post-clear camera (replaces the guard stamp below).
    install_regular_alias_camera(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    if arm_heap_slab:
        install_heap_slab(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
        install_heap_slab_retire(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_prim_viewlists(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_ui_shader_fuse(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_prim_textureview(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_transient_a9_aa(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_transient_b2_b5(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_transient_postfx(scene_code, scene_code_rva, export_iat_rva, app_retarget)

    for site, original, owner in (
        (pe_sym("ArenaAttachAnchor1064"), "498b34c6488b3b", "4c89f7"),
        (pe_sym("ArenaAttachAnchor1065"), "488b04d348833dc02aac0900", "4889df"),
        (pe_sym("ArenaAttachAnchor1066"), "498b14c64885d2", "4c89f7"),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c5057565251415041514152415341544989e44883e4f04881ec00040000480fae0424")
        emit_ymm_stack_moves(0x7f, 0x200)
        code.extend(bytes.fromhex(owner))
        emit_rip(thunk, b"\xff\x15", export_iat_rva(b"skylinevice_startup_frame_records_native"))
        code.extend(bytes.fromhex("85c074020f0b"))
        emit_ymm_stack_moves(0x6f, 0x200)
        code.extend(bytes.fromhex("480fae0c244c89e4415c415b415a41594158595a5e5f589d"))
        if site == pe_sym("ArenaAttachAnchor1065"):
            code.extend(bytes.fromhex(original[:8]))
            emit_rip(thunk, b"\x48\x83\x3d", pe_sym("ThirdFinishWeakCell"), b"\0")
        else:
            code.extend(bytes.fromhex(original))
        jump(thunk, site + len(bytes.fromhex(original)))
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # These direct loads or addresses of the stock roots are valid on the
    # cold branch. On the native branch they must use the sampled owner.
    for site, original, target in (
        (pe_sym("ArenaAttachAnchor1068"), "488b35f2e3280b", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1070"), "488d05dbd8280b", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1072"), "488d05bed8280b", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1074"), "488b15e0d4280b", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1076"), "488b15dfd4280b", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1078"), "488b0d3ad4280b", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1080"), "488b0d07d4280b", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1082"), "488b0d03d4280b", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1084"), "488d05d7d2280b", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1086"), "488b0da5d2280b", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1088"), "488d0547d1280b", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1090"), "488d0514d0280b", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1092"), "488d05ffcf280b", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1094"), "488b0d6ac3a60a", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1096"), "488b155bc3a60a", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1098"), "488b1dc1c1a60a", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1100"), "4c8b158ec1a60a", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1102"), "4c8b1d66bda60a", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1104"), "4c8b1533bda60a", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1106"), "488b154bb9a60a", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1108"), "488b353cb9a60a", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1110"), "488b3570b4a60a", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1112"), "488b3d50b4a60a", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1114"), "4c8b05ff806c0a", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1116"), "4c8b0500806c0a", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1118"), "488b05a97d6c0a", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1120"), "488b05fe7b6c0a", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1122"), "488b05c77b6c0a", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1124"), "488b05987b6c0a", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1126"), "488b0d646cd309", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1128"), "488b0df36bd309", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1130"), "488b05b96bd309", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1132"), "488b05b86bd309", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1134"), "488b1575871d07", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1136"), "488b1574871d07", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1138"), "488b0de5861d07", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1140"), "488b0de4861d07", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1142"), "488b0d8f551d07", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1144"), "488b0d8e551d07", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1146"), "488b15eff0d306", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1148"), "488b15eef0d306", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1150"), "488b05bb82bc05", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1152"), "488b056382bc05", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1154"), "488b050882bc05", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1156"), "488b05ad81bc05", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1158"), "488b055281bc05", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1160"), "488b05f780bc05", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1162"), "488b059c80bc05", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1164"), "488b053780bc05", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1166"), "488b059f72b805", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1168"), "488b054672b805", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1170"), "488b05df71b805", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1172"), "488b058071b805", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1174"), "488b051571b805", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1176"), "488b05b670b805", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1178"), "488b054470b805", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1180"), "488b05df6fb805", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1182"), "488b0d8048a805", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1184"), "488b0d7f48a805", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1186"), "488b05b832a705", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1188"), "488b05b532a705", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1190"), "4c8b25cb31a705", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1192"), "4c8b25ca31a705", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1194"), "488b05a3d3a105", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1196"), "488b059fd3a105", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1198"), "488b150ee90d05", pe_sym("ArenaAttachGlobal1071")),
        (pe_sym("ArenaAttachAnchor1200"), "488b155ee40d05", pe_sym("ArenaAttachGlobal1073")),
        (pe_sym("ArenaAttachAnchor1202"), "488b1542e40d05", pe_sym("ArenaAttachGlobal1203")),
        (pe_sym("ArenaAttachAnchor1204"), "488b0541482004", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1206"), "488b05e4472004", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1208"), "488b055a472004", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1210"), "488b05f4462004", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1212"), "488b057f462004", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1214"), "488b0512462004", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1216"), "488b0596452004", pe_sym("ArenaAttachGlobal1069")),
        (pe_sym("ArenaAttachAnchor1218"), "488b052c452004", pe_sym("ArenaAttachGlobal1069")),
    ):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("9c4153")
        emit_rip(thunk, b"\x4c\x8b\x1d", va + iat + 8 * names.index(b"skylinevice_scene_default_colors_ready"))
        code.extend(bytes.fromhex("41833b0074020f0b415b9d"))
        emit_rip(thunk, bytes.fromhex(original[:6]), target)
        jump(thunk, site + 7)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    site = pe_sym("RegisterRetailRow179PostFxAcesEffect")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_prepare_startup_postfx_aces"))
    code.extend(bytes.fromhex("85c0750a"))
    jump(thunk, pe_sym("ArenaAttachSite548"), b"\xe8")
    jump(thunk, site + 5)
    code.extend(bytes.fromhex("83f80174020f0b"))
    jump(thunk, site + 5)
    scene_code.extend(code)
    app_retarget(site, "e858364efc", thunk, b"\xe9")

    site = pe_sym("ArenaSite39")
    original = "803d647ab90701"
    thunk = _Thunk(scene_code_rva + len(scene_code), site, original, {
        "volume": export_iat_rva(b"skylinevice_startup_aces_volume_status"),
        "compute": export_iat_rva(b"skylinevice_startup_postfx_aces_requires_native_compute"),
    })
    thunk.rel("48833d", pe_sym("ArenaAttachGlobal1220") - 1)
    thunk.emit("00")
    thunk.rel("0f85", "check_compute")
    thunk.test_mask("volume", 2)
    thunk.rel("0f84", "stock")
    thunk.at("check_compute")
    thunk.call("compute")
    thunk.emit("85c0")
    thunk.rel("0f85", "reject")
    thunk.at("stock")
    thunk.restore()
    thunk.replay(2, 7)
    scene_code.extend(thunk.finish())
    app_retarget(site, original, thunk.base, b"\xe9")

    for site, original in ((pe_sym("ArenaAttachAnchor1221"), "e866bf70fc"), (pe_sym("ArenaAttachAnchor1222"), "e89b9892fc")):
        thunk = scene_code_rva + len(scene_code)
        code = bytearray.fromhex("574883ec08")
        emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_retire_startup_postfx_aces"))
        code.extend(bytes.fromhex("4883c4085f"))
        jump(thunk, pe_sym("ArenaAttachSite1223"), b"\xe8")
        jump(thunk, site + 5)
        scene_code.extend(code)
        app_retarget(site, original, thunk, b"\xe9")

    # Preserve the shared renderer's early no-op gates. Stop an admitted
    # footage pass before any legacy fields on this native-owned record are read.
    site = pe_sym("AdmittedPostFxFootageConsumerBoundary")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray()
    emit_rip(thunk, b"\x48\x8d\x05", pe_sym("g_retailPostFxFootageOwner"))
    code.extend(bytes.fromhex("48398568fdffff75020f0b"))
    emit_rip(thunk, b"\x48\x8b\x05", pe_sym("ArenaAttachGlobal550"))
    jump(thunk, site + 7)
    scene_code.extend(code)
    app_retarget(site, "488b0508b62607", thunk, b"\xe9")

    # Raw app-device read after the mounted parser resolves its physical offset.
    # Preserve the selected original helper and its inputs on native refusal.
    site = pe_sym("ReadMountedShaderFxdbPhysicalRange")
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("575652514883ec084989c0")  # save args, align, mov r8,rax (backing size)
    emit_rip(thunk, b"\xff\x15", va + iat + 8 * names.index(b"skylinevice_read_mounted_startup_effect"))
    code.extend(bytes.fromhex("4883c408595a5e5f85c07801c3"))
    jump(thunk, pe_sym("ReadLegacyAppAprRangeFallback"))
    scene_code.extend(code)
    app_retarget(site, "e81bf2ffff", thunk, b"\xe8")

    # Independent late windows precede the entry owners so rawview stays last.
    install_row180_tail_a(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_next(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_next2(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # Indirect-lighting has already checked the original SR declaration span.
    install_row180_recipe_effects(scene_code, scene_code_rva, passtables_recipe_iat(export_iat_rva), app_retarget, read_instructions)
    install_row180_next4(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions, enable=False)
    install_row180_passtables(scene_code, scene_code_rva, intern_alt_passtables_iat(export_iat_rva), readers_only_retarget(app_retarget), read_instructions)
    install_row180_tail(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_intern_alt(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_post_weather(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions, enable=arm_c11_aliases)
    install_row180_p2_c11_cont(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions, enable=arm_p2_c11_cont)
    install_postgroup(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_postgroup_sites(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_postgroup_map(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_postgroup_p6_rows(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_reader_chokes(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # r63-toolkit: PrepareSelectedRenderTargets depth/stencil clear arm (01989CBF), before the
    # lazy Toolkit bank call 01989CDA. Independent window; no other installer byte-checks it.
    install_reader_depth_arm(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_reader_deferred(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # r21-p9 sync call sites: after reader_deferred (it byte-checks 00023127) and frame_completion.
    install_sync_primitives(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_toolkit_ops(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_prim_bindreaders(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_ambient_compute(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    verify_ui_batch_windows(read_instructions)
    install_ui_cache_publish(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # SF publication checks the stock 005128DD and 00513FC3 draw calls before UI context retargets them.
    install_sf_publish(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_ui_context(scene_code, scene_code_rva, export_iat_rva, app_retarget,
                       live_ring=True, read_bytes=read_instructions, frontier_log=SF_HAL_INIT_EXPORT)
    # r78: InitHAL step 6 (02C16B29) and mesh re-configuration (08CF8E0C); no other installer
    # byte-checks either window.
    install_sf_hal_init(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # r60: 01A23A60 material cut, after every installer that byte-checks 01A23A3B.
    install_sf_material(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # r66: 08D05150 solid surface fill (clip scratch 08D05372, draw window 08D054C8..08D0551D);
    # its material owner is the 01A23A60 cut above.
    install_sf_surface_fill(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_reader_draws(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # r78: the null-context windows of 01A1FFA0 (after reader_deferred byte-checks 01A21269).
    install_sf_hal_draw(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # r57 terrain page pass: 0091F1A0's six 00933580 calls publish rows/constants (ptr, size, stride).
    install_terrain_cpu_binds(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_weathering_tiled_draw(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # r22-p2: the stage-3 uniform owner is enabled together with guards on every
    # stock F-table reader clone, and with the shared 025D58D0 grid-root owner
    # (producer = typed-grid entry result 3, retirement = 002F0BE0 + 0330C590).
    install_seeded_uniform(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions, enable=True)
    install_seeded_uniform_guards(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_grid_roots(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_menu_emitters(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # r21-p7 state-flush entries 00129BB0/002EC680: after reader_draws, before keyedtarget.
    install_state_flush(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_agc_cells(scene_code, scene_code_rva, app_retarget, read_instructions)
    install_row181_terrain_copy(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # Terrain feedback setup and pending indirection clear share a recorder.
    install_row181_terrain_compute(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # ColorPicker native owner: console halves of the CS_Reduction / CS_SetPickedColors blocks.
    # The pass-table guard at 02F31FDF asks the same owner (see attach_ps5_row180_passtables).
    install_color_picker(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # SF typed publication can qualify native draw work; leave its taps detached.
    install_scene_retire(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)

    # Entry owners go last: earlier installers byte-check these prologues as
    # anchors. keyedtarget after the last app_retarget; rawview LAST because
    # ph_g5/typed-grid check the 0135DB40 prologue through read_instructions.
    install_prim_keyedtarget(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_prim_keyedextra(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_prim_keyedroot(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_prim_rawview(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_rawview_pool(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # r41-h1: legacy-pool buffer-view encoders 025D1FC0/025D21D0 (entry cuts, nobody anchors them).
    install_prim_poolviews(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_accel_pointer_slot(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_weathering3(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_effect_registry(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_effect_params(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # r77: claiming owner of 0394D3F0 (replaces the r56-n6 observer on the same window;
    # the native device stage claims [0E3BECD0], so stock never writes a legacy S# table).
    install_sampler_owner(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # Direct effect-set probe 025D00E0: one miss-tail owner for the enrolled unguarded callers.
    install_effect_probe(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # Drawable shader-instance placement 0854A590: native effect at the 0854A69A default-effect
    # fallback and the 01404490 reinterpreted-view guard (replaces the ArenaSite116 trap).
    install_shader_instance(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    # shadowSmartBlit draw-time readers (0BE49930): gate on the owned effect, stock otherwise.
    install_shadow_blit_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_shadow_blit_draw(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    install_row180_p1_settings(scene_code, scene_code_rva, app_retarget, read_instructions, enable=True)
    install_row180_p5_shadowzcm(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions, enable=arm_p5_shadowzcm)
    # shadowZCM recipe walks after the 00329E30 lookups: native CPU recipes, stock 08540FA0 sees count 0.
    install_row180_shadowzcm_recipes(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)
    if arm_input:
        install_input(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)

    camera_guards = []
    for slot in range(6):
        offset = slot * CAMERA_SLOT_STRIDE
        camera_guards.extend((
            (pe_sym("ArenaAttachSite1414") + offset, b"\x31\xdb"),
            (pe_sym("ArenaAttachSite1415") + offset, b"\x48\x83\x3d" + struct.pack("<i", 0x01EAAFC5 - offset) + b"\x00"),
            (pe_sym("initialize_guest_camera_allocator_tls_cold_branch") + slot * 0x1F, b"\xe9" + struct.pack("<i", 0x07566AEA + slot * 0xF) + b"\x90" * 4),
            (pe_sym("select_fallback_camera_heap") + slot * 0x1C, b"\x4c\x8b\x35" + struct.pack("<i", 0x0625168D - slot * 0x1C)),
        ))
    for rva, expected in LEGACY_AGGREGATE_READERS + LEGACY_AGGREGATE_WORK + tuple(camera_guards) + (
        (pe_sym("ArenaAttachAnchor1250"), bytes.fromhex("488b0df7f4e808")),  # scene mip backing extent
        (pe_sym("ArenaAttachAnchor1251"), bytes.fromhex("4c8b2d33eae808")),  # half-resolution mip wrapper
        (pe_sym("ArenaAttachAnchor1252"), bytes.fromhex("488b051deae808")),  # full-resolution mip wrapper
        (pe_sym("ArenaAttachAnchor1253"), bytes.fromhex("488b0d788bcf0a")),  # scene-tail writable view bind
        (pe_sym("ArenaAttachAnchor1254"), bytes.fromhex("488b0d228bcf0a")),  # scene-tail primary backing bind
        (pe_sym("ReadRetailSceneFormat10WritableBinding"), bytes.fromhex("488b159488cf0a")),  # RG32F writable view bind
        (pe_sym("ReadRetailSceneFormat10PrimaryAttachment"), bytes.fromhex("488b05d972cf0a")),  # RG32F attachment consumer
        (pe_sym("ReadRetailSceneFormat10AlternatePrimaryAttachment"), bytes.fromhex("488b059572cf0a")),
        (pe_sym("ReadRetailSceneR8UintAttachment"), bytes.fromhex("488b0d8f9bd20a")),  # R8 attachment consumer
        (pe_sym("ReadRetailSceneAlternateR8UintAttachment"), bytes.fromhex("488b0dfc8dd20a")),
        (pe_sym("ReadRetailSceneRg32UintWritableBinding"), bytes.fromhex("488b0d448ccf0a")),  # RG32UI writable view
        (pe_sym("ReadRetailSceneHalfR32UintWritableBinding"), bytes.fromhex("488b0dae8ccf0a")),  # R32UI writable view
        (pe_sym("ReadRetailSceneQuarterUintWritableBinding"), bytes.fromhex("488b0d0a8ccf0a")),  # R8UI writable view
        (pe_sym("ReadRetailSceneSecondR8WritableView"), bytes.fromhex("488b05d522af05")),  # second R8 backing
        (pe_sym("ArenaAttachAnchor1264"), bytes.fromhex("e87b0b91fb")),  # low-quality display bank attachment
        (pe_sym("ArenaAttachAnchor1265"), bytes.fromhex("e8830991fb")),  # alternate low-quality display bank attachment
        (pe_sym("ReadRetailSceneFullResolutionR32UintWritableBinding"), bytes.fromhex("488b0581888708")),  # second R32UI writable view
        (pe_sym("BindRetailSceneDimensionConstants"), bytes.fromhex("488b0d9ff3e808")),  # dimension constant binding
        (pe_sym("ReadRetailSceneDimensionConstantsForRetirement"), bytes.fromhex("488b3da431a205")),  # dimension constant retirement
        (pe_sym("ReadRetailSceneSampledDepthAttachment"), bytes.fromhex("488b3d3bdfd30a")),  # sampled depth attachment consumer
        (pe_sym("ReadRetailSceneSampledDepthAttachmentAlternate"), bytes.fromhex("4c8b3d2cdfd30a")),
        (pe_sym("ArenaAttachAnchor1271"), bytes.fromhex("4c8b3d9d84d30a")),  # reconstruction depth bind
        (pe_sym("ArenaAttachAnchor1272"), bytes.fromhex("488b053e1fd10b")),  # R32F range record
        (pe_sym("ArenaAttachAnchor1273"), bytes.fromhex("488b1589badb08")),  # mip 0 writable binding
        (pe_sym("ArenaAttachAnchor1274"), bytes.fromhex("488b1537badb08")),  # mip 1 writable binding
        (pe_sym("ReadRetailSceneTailBufferCompanionForRange"), bytes.fromhex("488b1dc6d8d30a")),  # whole bitfield view consumer
        (pe_sym("ArenaAttachAnchor1276"), bytes.fromhex("488b15e66dd20a")),  # bitfield backing consumer
        (pe_sym("ArenaAttachAnchor1277"), bytes.fromhex("488b15b5b5d10a")),
        (pe_sym("ArenaAttachAnchor1278"), bytes.fromhex("488b0db5b2be05")),
        (pe_sym("ArenaAttachAnchor1279"), bytes.fromhex("488b1559d8ac05")),
        (pe_sym("ArenaAttachAnchor1280"), bytes.fromhex("488b15ea03aa05")),
        (pe_sym("ArenaAttachAnchor1281"), bytes.fromhex("488b1da0c5a105")),
        (pe_sym("ArenaAttachAnchor1282"), bytes.fromhex("488b055721d10b")),  # small R32F range record
        (pe_sym("ArenaAttachAnchor1283"), bytes.fromhex("488b057abbd30a")),  # RGBA8 scene attachment bind
        (pe_sym("ArenaAttachAnchor1284"), bytes.fromhex("488b1d5d36dd0c")),  # scene depth sampled alias
        (pe_sym("ArenaAttachAnchor1285"), bytes.fromhex("4c8b3580ca480c")),  # read-only depth variant
        (pe_sym("ArenaAttachAnchor1286"), bytes.fromhex("488b0523d94f0d")),  # depth-only read-only variant
        (pe_sym("SelectRetailSceneReconstructionDepth01Alias"), bytes.fromhex("488d055fedd20a")),  # stencil-only read-only variant
        (pe_sym("ArenaAttachAnchor1288"), bytes.fromhex("488b1dd0c09c04")),  # sampled depth/backing pair
        (pe_sym("ArenaAttachAnchor1289"), bytes.fromhex("488b057f20d10b")),  # tile resource ranges
        (pe_sym("ArenaAttachAnchor1290"), bytes.fromhex("488b055f20d10b")),
        (pe_sym("ArenaAttachAnchor1291"), bytes.fromhex("488b054f20d10b")),
        (pe_sym("ArenaAttachAnchor1292"), bytes.fromhex("488b05df1fd10b")),
        (pe_sym("ArenaAttachAnchor1293"), bytes.fromhex("488b15ddbcdb08")),  # tile writable binding
        (pe_sym("ArenaAttachAnchor1294"), bytes.fromhex("488b1593bcdb08")),
        (pe_sym("ArenaAttachAnchor1295"), bytes.fromhex("488b0557000e09")),  # additional tile backing
        (pe_sym("ArenaAttachAnchor1296"), bytes.fromhex("488b05c4ff0d09")),
        # r78: 0524F80F (HAL-initialised scheduler arm) is admitted by the scheduler
        # validator (begin_frame_admission, ui/startup_sf_hal_init.rs) and runs stock.
        (pe_sym("BindRetailRegularSelectedColor"), bytes.fromhex("e8c5f00a00")),  # regular renderer legacy binding
        (pe_sym("FinishRetailRegularFrameAfterNullTarget"), bytes.fromhex("e8840d8e00")),  # same finish on null selected target
        (pe_sym("ReadRetailAnimImgFilterFirstSemanticForBind"), bytes.fromhex("0fb70d4b571105")),  # legacy AnimImgFilter semantic binding
        (pe_sym("GuardRetailModeZeroWorkerJobBeforeContextUse"), bytes.fromhex("803dfee9bf0501")),  # dequeued mode-zero job
        (pe_sym("ReadRetailModeZeroPrimaryForPartialCleanup"), bytes.fromhex("498b5e28488bb3d8900400")),  # legacy partial-start cleanup
        (pe_sym("ReadRetailModeZeroPrimaryForRetirement"), bytes.fromhex("498b5e28")),  # legacy post-join context teardown
        # r54-q1: 0114CCEE (alternate post-clear camera) is a native thunk in
        # installers/frame/attach_ps5_regular_alias_camera.py.
        (pe_sym("CompositeRetailAlternateRegularSource"), bytes.fromhex("e8e716e201")),  # alternate regular compositor
        (pe_sym("SelectRetailAlternateRegularPrimaryProducer"), bytes.fromhex("e8eeff3b05")),  # alternate regular terminal output
        # r33-z1: 0114D4BE (colorless rebind) and 0114D77D (selected-color fallback)
        # are native thunks in attach_ps5_regular_mode1.py.
        (pe_sym("ArenaAttachAnchor1306"), bytes.fromhex("488b050e66ca05")),
        (pe_sym("ArenaAttachAnchor1307"), bytes.fromhex("488b059565ca05")),
        (pe_sym("ArenaAttachAnchor1308"), bytes.fromhex("488b05ea61ca05")),
        (pe_sym("ArenaAttachAnchor1309"), bytes.fromhex("488b052f5fca05")),
        (pe_sym("ReadRetailSceneFormat10TargetForRetirement"), bytes.fromhex("4c8b350635a205")),  # legacy retirement of the tail group
        (pe_sym("ArenaAttachAnchor1311"), bytes.fromhex("4c8b35ae32a205")),  # legacy scene mip retirement
        # The packed primary readers 2F318E5, 2F31979, 36B3F34 and 931DBF and the
        # writable-companion readers 92FE51 / 9304D9 (PE 0093FE51 / 009404D9) are
        # served by the native CPU objects (PackedSceneRecord, PackedSceneBacking,
        # companion record). The companion readers only copy the pointer into the
        # ctx+0x39C0 slot table; the slot consumers resolve it through the reader
        # choke (startup_packed_scene_reader).
        (pe_sym("ArenaAttachAnchor1312"), bytes.fromhex("488b05fa086e08")),  # half-size primary layout reader
        (pe_sym("ArenaAttachAnchor1313"), bytes.fromhex("488b0558ff6d08")),  # half-size primary extent reader
        (pe_sym("ArenaAttachAnchor1314"), bytes.fromhex("4c8d25c1056e08")),  # half-size sampled records
        (pe_sym("ArenaAttachAnchor1315"), bytes.fromhex("488d1d11046e08")),  # first two writable records
        (pe_sym("ArenaAttachAnchor1316"), bytes.fromhex("488b0533026e08")),  # third writable record
        (pe_sym("ArenaAttachAnchor1317"), bytes.fromhex("488d1582956d08")),  # half-size primary records
        (pe_sym("ArenaAttachAnchor1318"), bytes.fromhex("488d3d64956d08")),  # third sampled record
        (pe_sym("ArenaAttachAnchor1319"), bytes.fromhex("488d158504af05")),  # half-size primary record binding
        (pe_sym("ArenaAttachAnchor1320"), bytes.fromhex("e9d928560790909090")),  # nested allocator TLS initialization
        (pe_sym("ArenaAttachAnchor1321"), bytes.fromhex("e9e828560790909090")),
        (pe_sym("ArenaAttachAnchor1322"), bytes.fromhex("e9f728560790909090")),
        (pe_sym("ArenaAttachAnchor1323"), bytes.fromhex("4c8b35a4c92406")),  # nested fallback allocator
        (pe_sym("ArenaAttachAnchor1324"), bytes.fromhex("4c8b3557c92406")),
        (pe_sym("ArenaAttachAnchor1325"), bytes.fromhex("4c8b353bc92406")),
        (pe_sym("ArenaAttachAnchor1326"), bytes.fromhex("31c0")),  # null nested child
        (pe_sym("ArenaAttachAnchor1327"), bytes.fromhex("31c0")),
        (pe_sym("ArenaAttachAnchor1328"), bytes.fromhex("31db")),  # null nested parent
        (pe_sym("ArenaAttachAnchor1329"), bytes.fromhex("b800000080")),  # wait signaler unresolved for nonzero count
        (pe_sym("ArenaAttachAnchor1330"), bytes.fromhex("554889e541574156")),  # legacy streaming allocation
        (pe_sym("FlushRetailLegacyAprScopeLane"), bytes.fromhex("554889e55350488b")),  # legacy scheduler flush
        (pe_sym("ArenaAttachAnchor1332"), bytes.fromhex("ff104989c44885c0")),  # legacy slab shader copy
        (pe_sym("ArenaAttachAnchor1333"), bytes.fromhex("ff104885c0750f80")),
        (pe_sym("ArenaAttachAnchor1334"), bytes.fromhex("4c8db54cfeffff")),  # unported unbuffered FXDB route
        (pe_sym("RegisterFxdbCommonSemantics"), bytes.fromhex("e807b9a5f8")),  # legacy common semantic registration
        (pe_sym("read_first_nonempty_effect_database_vertex_family"), bytes.fromhex("e8bbd4fbff")),  # first FXDB shader family
        (pe_sym("allocate_console_effect_stage_code_backing"), bytes.fromhex("ff104885c0")),  # first original shader code backing
        (pe_sym("RegisterRetailMaterializedComputeExtension"), bytes.fromhex("e86509a9f8")),  # legacy compute extension registration
        (pe_sym("SizeRetailMipmapParameterScratchFromParent"), bytes.fromhex("8b0d3119e905")),  # legacy mipmap parameter owner
        (pe_sym("BindRetailMipmapEffectAndSemanticSources"), bytes.fromhex("488b3d5d17e905")),  # legacy mipmap pass bind
        (pe_sym("BindRetailImTransientRectangleLayout"), bytes.fromhex("488b05c572b305")),  # legacy im rectangle recipe
        (pe_sym("ArenaAttachAnchor1342"), bytes.fromhex("8b0d1589280e")),  # legacy 2D array descriptor index
        (pe_sym("ArenaAttachAnchor1343"), bytes.fromhex("8b0d0a89280e")),
        (pe_sym("ArenaAttachAnchor1344"), bytes.fromhex("8b0dff88280e")),
        (pe_sym("ArenaAttachAnchor1345"), bytes.fromhex("8b0d4db9070e")),  # legacy sampled descriptor indices
        (pe_sym("ArenaAttachAnchor1346"), bytes.fromhex("8b0d89b7070e")),
        (pe_sym("ArenaAttachAnchor1347"), bytes.fromhex("8b0d72b7070e")),
        (pe_sym("ArenaAttachAnchor1348"), bytes.fromhex("488d0d866fe805")),  # legacy borrowed 1D view
        (pe_sym("ArenaAttachAnchor1349"), bytes.fromhex("488b352482aa0d")),  # legacy volume/default binds
        (pe_sym("ArenaAttachAnchor1350"), bytes.fromhex("488b35c33ee40d")),  # original white default bind
        (pe_sym("ArenaAttachAnchor1351"), bytes.fromhex("488b3d04c7ee05")),  # legacy default texture teardown
        (pe_sym("GuardUnsupportedSecondaryExtentForAppSettings"), bytes.fromhex("488b05633a8407")),  # unported secondary extent branch
        (pe_sym("ArenaAttachAnchor1353"), bytes.fromhex("e9b82c6a0c90909090")),  # queued frame compute
        (pe_sym("ArenaAttachAnchor1354"), bytes.fromhex("e84029e7fc")),  # weak queue-selection callback
        (pe_sym("ArenaAttachAnchor1355"), bytes.fromhex("488b8d28ffffff")),  # unported marker completion
        (pe_sym("ArenaAttachAnchor1356"), bytes.fromhex("8b05a0de620b")),  # unported scheduler status arm
        (pe_sym("ArenaAttachAnchor1357"), bytes.fromhex("83f8030f8546")),  # unported scheduler request arm
        (pe_sym("GuardNonNullRetailWorkerCleanupRoot"), bytes.fromhex("8b405ca801")),  # unsupported scheduler cleanup root
        (pe_sym("ArenaAttachAnchor1359"), bytes.fromhex("807d8400")),  # nonempty deferred work root
        (pe_sym("ArenaAttachAnchor1360"), bytes.fromhex("488d3d9f2cc70d")),  # nonempty second deferred root
        (pe_sym("ArenaAttachAnchor1361"), bytes.fromhex("554889e5415653")),  # retired im binding producer
        (pe_sym("FinalizeRetailPrimaryOutputFrame"), bytes.fromhex("554889e5")),  # legacy flip owner
        (pe_sym("call_sceVideoOutSetFlipRate_852232e"), bytes.fromhex("e8cd56a400")),  # unreachable console rate change
        (pe_sym("ArenaAttachAnchor1364"), bytes.fromhex("41b7ffe933ffffff")),  # retired empty-im branch
        (pe_sym("ArenaAttachAnchor1365"), bytes.fromhex("4885ff")),  # legacy callback registration
        (pe_sym("ArenaAttachAnchor1366"), bytes.fromhex("4885ff")),
        (pe_sym("ArenaAttachAnchor1367"), bytes.fromhex("554889e5")),  # legacy callback execution
        (pe_sym("ArenaAttachAnchor1368"), bytes.fromhex("4885ff")),
        (pe_sym("ArenaAttachAnchor1369"), bytes.fromhex("4885ff")),
        (pe_sym("DemandSelectedFirstRootForLaterCpuWrite"), bytes.fromhex("e851e80100")),  # untranslated root update producers
        (pe_sym("MapRetailSecondRootBeforeLaterSourceCopy"), bytes.fromhex("e8d3a90000")),
        (pe_sym("MapRetailThirdRootBeforeLaterCpuWrites"), bytes.fromhex("e862a50000")),
        (pe_sym("ArenaAttachAnchor1373"), bytes.fromhex("488b1de4e6e20a")),  # alternate legacy root readers
        (pe_sym("ArenaAttachAnchor1374"), bytes.fromhex("488b1ddbe4e20a")),
        (pe_sym("ArenaAttachAnchor1375"), bytes.fromhex("488b1d68e3e20a")),
        (pe_sym("ReleaseRetailFirstRootChildrenAtTeardown"), bytes.fromhex("488b3b")),  # legacy root release
        (pe_sym("ReleaseRetailSecondRootChildrenAtTeardown"), bytes.fromhex("488b3b")),
        (pe_sym("ReleaseRetailThirdRootChildrenAtTeardown"), bytes.fromhex("488b3b")),
        (pe_sym("BuildRetailImPredecessorAndNativeHandoff"), bytes.fromhex("554889e5415653")),  # legacy im lookup and binding
        (pe_sym("CreateRetailImColdBufferAggregate"), bytes.fromhex("e87bdc6f00")),  # legacy im aggregate backing
        (pe_sym("ConsumeColdRetailImPositionRecipeAndAggregate"), bytes.fromhex("554889e5415741565350")),  # legacy im position draw
        (pe_sym("ArenaAttachAnchor1382"), bytes.fromhex("0fb61597cc200b")),  # untranslated im technique draw
        (pe_sym("ArenaAttachAnchor1383"), bytes.fromhex("488b3d4fb41b0b")),  # legacy white default sampler input
        (pe_sym("LoadRetailImAggregateForFirstTeardown"), bytes.fromhex("488b3de8cb4107")),  # first legacy im aggregate teardown
        (pe_sym("LoadRetailImAggregateForSecondTeardown"), bytes.fromhex("488b3d61bc4107")),  # second legacy im aggregate teardown
        (pe_sym("call_sceAgcCreateInterpolantMapping_10000_8516025"), bytes.fromhex("e8e62ea500")),  # console pass interpolant mapping
        (pe_sym("call_sceAgcCreatePrimState_851604f"), bytes.fromhex("e8cc2ea500")),  # console pass primitive state
        (pe_sym("load_nested_renderer_tail_state_for_teardown"), bytes.fromhex("488b1d0ccbf005")),  # unported nested owner teardown
        (pe_sym("ArenaAttachAnchor1389"), bytes.fromhex("e83c7667fe")),  # untranslated weak context hook
        (pe_sym("BeginRendererFrameRecording"), bytes.fromhex("554889e54157")),  # legacy GPU frame begin
        (pe_sym("begin_auxiliary_startup_target_preparation"), bytes.fromhex("e9018edf0d90909090")),  # legacy auxiliary bind
        (pe_sym("GuardRetailSecondaryFrameContextFetch"), bytes.fromhex("e9558ddf0d90909090")),  # legacy secondary bind
        (pe_sym("test_active_context_before_prior_timing_event"), bytes.fromhex("41807f0c01")),  # legacy prior timer events
        (pe_sym("ArenaAttachAnchor1394"), bytes.fromhex("488b15a500ca0c")),
        (pe_sym("ReadSeparateFrameEndTimerOwner"), bytes.fromhex("4c8b353a459d0c")),
        (pe_sym("ArenaAttachAnchor1396"), bytes.fromhex("488b05b8429d0c")),
        (pe_sym("ArenaAttachAnchor1397"), bytes.fromhex("488b3d6bc7f005")),  # retired guest timer teardown
        (pe_sym("load_startup_font_for_teardown"), bytes.fromhex("488b1df2c6ee05")),  # legacy font teardown
        (pe_sym("load_camera_trailing_record_for_context_constants"), bytes.fromhex("488d0d072da60c")),  # zero camera-mask constant binding
        (pe_sym("select_zero_camera_constant_record_for_reset"), bytes.fromhex("488d0d6af71e0d")),  # reset default camera binding
        (pe_sym("UpdateCameraConstantBinding"), bytes.fromhex("554889e5")),  # camera context update entry
        (pe_sym("ResetCameraAndDefaultConstantBinding"), bytes.fromhex("554889e5")),  # renderer context reset entry
        (pe_sym("release_camera_trailing_record_on_teardown"), bytes.fromhex("e82d6de2fa")),  # legacy constant teardown
        (pe_sym("ArenaAttachAnchor1404"), bytes.fromhex("e928fdffff")),  # resumed legacy allocation failure
        (pe_sym("call_camera_owner_from_separate_site"), bytes.fromhex("e8cc21e103")),  # other camera initializer caller
        (pe_sym("ArenaAttachAnchor1406"), bytes.fromhex("48c745d000000000")),  # constructor renderer branch
        # The Toolkit owner verifies both stock callers (0x0199A2C7,
        # 0x022FDDAE) and owns the shared entry at 0x022FDE80.
        (pe_sym("select_config_pair_Clear"), bytes.fromhex("488d0d707fe80b")),
        (pe_sym("ArenaAttachAnchor1408"), bytes.fromhex("488b3d7cb9120b")),
        (pe_sym("ArenaAttachAnchor1409"), bytes.fromhex("488b3d45b8120b")),
    ):
        at = file_offset(rva, len(expected))
        if data[at:at + len(expected)] != expected:
            raise ValueError(f"Unexpected legacy renderer instruction at PE RVA {rva:#x}")
        data[at:at + len(expected)] = b"\x0f\x0b".ljust(len(expected), b"\x90")

    # r46-m1: after every installer, give each relocated stock `call D; jmp R` its original
    # ELF return word R, so return-word admission tables see the original site.
    def stock_read(rva, size):
        try:
            at = file_offset(rva, size)
        except ValueError:
            return None
        return stock_image[at:at + size]

    text_va, text_size = next((addr, max(virt, size)) for virt, addr, size, _ in section_info
                              if addr <= 0x10000 < addr + max(virt, size))
    restored, kept = return_words.restore_original_return_words(
        scene_code, scene_code_rva, stock_read, text_va, text_va + text_size)
    attach.relocated_calls_restored = restored
    attach.relocated_calls_kept = kept

    # The renderer startup wait and the regular tick were only two callers
    # of this no-argument system-event routine. The application scheduler also
    # calls it between waits (e.g. ELF 08BD42AC/42DC). Service SDL for all such
    # callers on the SDL main thread, without changing their stock branches.
    # Call before the stock routine allocates its large stack frame.
    thunk = scene_code_rva + len(scene_code)
    code = bytearray.fromhex("4883ec08")
    pump_iat = va + iat + 8 * names.index(b"skylinevice_pump_startup_output")
    emit_rip(thunk, b"\xff\x15", pump_iat, buffer=code)
    code.extend(bytes.fromhex("4883c408"))
    prologue = bytes.fromhex(SYSTEM_EVENT_PROLOGUE)
    code.extend(prologue)
    jump(thunk, SYSTEM_EVENT_PUMP + len(prologue))
    scene_code.extend(code)
    app_retarget(SYSTEM_EVENT_PUMP, SYSTEM_EVENT_PROLOGUE, thunk, b"\xe9")

    raw_size = align_up(len(payload), file_align)
    data.extend(bytes(raw - len(data)))
    data.extend(payload.ljust(raw_size, b"\0"))
    scene_code_raw = raw + raw_size
    scene_code_size = align_up(len(scene_code), file_align)
    data.extend(scene_code.ljust(scene_code_size, b"\0"))
    struct.pack_into("<8sIIIIIIHHI", data, section_end,
                     b".svboot", len(payload), va, raw_size, raw, 0, 0, 0, 0, 0xC0000040)
    struct.pack_into("<8sIIIIIIHHI", data, section_end + 40,
                     b".svtext", len(scene_code), scene_code_rva, scene_code_size,
                     scene_code_raw, 0, 0, 0, 0, 0x60000020)
    struct.pack_into("<H", data, pe + 6, count + 2)
    code_size, = struct.unpack_from("<I", data, header + 4)
    struct.pack_into("<I", data, header + 4, code_size + scene_code_size)
    initialized, = struct.unpack_from("<I", data, header + 8)
    struct.pack_into("<I", data, header + 8, initialized + raw_size)
    struct.pack_into("<I", data, header + 56, align_up(scene_code_rva + len(scene_code), section_align))
    struct.pack_into("<I", data, header + 64, 0)
    struct.pack_into("<II", data, old_dir, va, descriptors_size)
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--symbols", type=Path, help="resolved ELF symbols (default: retail 1.0 carrier)")
    parser.add_argument("--elf", type=Path, help="unwrapped eboot; verify --symbols or select it by SHA-256")
    parser.add_argument("--symbols-dir", type=Path, help="search this directory for <eboot SHA-256>.tsv")
    parser.add_argument("--stock-pe-sha256", default=EXPECTED_PE, help="verified stock conversion digest (requires --elf for an alternate PE)")
    parser.add_argument("--observe-txd-descriptors", action="store_true")
    parser.add_argument("--observe-map-stream", action="store_true")
    parser.add_argument("--arm-c11-aliases", action="store_true", help="enable the four C11 alias routes")
    parser.add_argument("--arm-p2-c11-cont", action="store_true", help="skip the readerless C11 continuation alias at 0386980E (needs the matching DLL)")
    parser.add_argument("--arm-p5-shadowzcm", action="store_true", help="diagnose the row-local shadowZCM warmup frontier; no native success arm")
    parser.add_argument("--arm-input", action=argparse.BooleanOptionalAction, default=True,
                        help="route the engine pad layer and its user feed to the sv_input_* exports (ABI v2; default on: input goes through native sv-input, never stock libScePad). Disable only for DLL-less diagnostic attaches")
    parser.add_argument("--arm-heap-slab", action=argparse.BooleanOptionalAction, default=True,
                        help="native host slabs for 0847EC30 (default; requires the matching fixed host mapper). Disable only for stock-path diagnostics")
    parser.add_argument("--arm-startup-arena", action="store_true",
                        help="compatibility flag; the 20 MiB startup arena is always native")
    parser.add_argument("--arm-c26", action="store_true", help="offline C26 planner + reader fixture; do not boot without the pass provider")
    args = parser.parse_args()
    stock_sha = args.stock_pe_sha256.lower()
    if len(stock_sha) != 64 or any(c not in "0123456789abcdef" for c in stock_sha):
        parser.error("--stock-pe-sha256 requires an exact SHA-256 digest")
    if stock_sha != EXPECTED_PE and args.elf is None:
        parser.error("an alternate stock PE digest requires --elf and its resolved table")
    result = attach(
        bytearray(args.input.read_bytes()),
        observe_txd_descriptors=args.observe_txd_descriptors,
        observe_map_stream=args.observe_map_stream,
        arm_c11_aliases=args.arm_c11_aliases, arm_c26=args.arm_c26, arm_p2_c11_cont=args.arm_p2_c11_cont,
        arm_p5_shadowzcm=args.arm_p5_shadowzcm, arm_input=args.arm_input,
        arm_heap_slab=args.arm_heap_slab, arm_startup_arena=args.arm_startup_arena,
        stock_pe_sha256=stock_sha,
    )
    with args.output.open("xb") as out:
        out.write(result)
    write_runtime(args.output.with_name(SIDECAR), table())


if __name__ == "__main__":
    main()
