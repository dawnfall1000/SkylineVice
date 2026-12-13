#!/usr/bin/env bash
# Build the test executable once. Run the mounted archive and route censuses and owner
# tests while stage-gate builds the DLL. Never start the title from here.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
label=${1:-}
symbols=${2:-}
if [[ ! "$label" =~ ^[a-zA-Z0-9_-]+$ || ! -f "$symbols" ]]; then
    echo 'usage: world-batch.sh <new-label> <previous-stage/skylinevice_arena.svsym> [prior.log.err ...]' >&2
    exit 2
fi
root=$(pwd -W 2>/dev/null || pwd)
out="$root/target/$label"
stage="$root/target/$label-stage"
if [[ -e "$stage" || -e "$out/integrated.log" || -e "$out/proxy.tsv" || -e "$out/model.tsv" ]]; then
    echo "Use a fresh batch label. Existing outputs for $label" >&2
    exit 2
fi
mkdir -p "$out"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target/wk-r57}"
export SV_ARCHIVE_CENSUS="$out/archive"
export SKYLINEVICE_RUNTIME_SYMBOLS="$symbols" SV_MODEL_CENSUS="$out/model.tsv" SV_PROXY_CENSUS="$out/proxy.tsv"
if ! cargo test --locked --release -p skylinevice-arena-host --lib --no-run \
    --message-format=json-render-diagnostics >"$out/artifacts.jsonl" 2>"$out/compile.log"; then
    grep -A8 '^error' "$out/compile.log" | head -60 || tail -12 "$out/compile.log"
    exit 1
fi
exe=$(py -3.12 -B -c '
import json, sys
with open(sys.argv[1], encoding="utf-8") as src:
    [test] = [r["executable"] for r in map(json.loads, src)
              if r.get("executable") and r["profile"]["test"]]
print(test.replace(chr(92), "/"), end="")
' "$out/artifacts.jsonl")
[[ -f "$exe" ]] || { echo "Missing test executable $exe" >&2; exit 1; }
tests=(
    mounted_archive_coverage instance_records_ rotating_root_lifetime_ startup_mode2_geometry::tests mounted_model_family
    mounted_model_shared_fields startup_crenderer_init::tests model_row_zero model_extra
    native_geometry::mesh_route::tests first_world_preserves_both_selection_paths proxy_contract::tests first_frame_root_follows mesh_shared_texture::top_down::tests
    mesh_shared_buffer::tests mesh_shared_texture::tests depth_first_root::tests startup_terrain_pass::tests
    world_raster::tests border_sampling_checks_pairs_in_mixed_stages static_sampler_ auxiliary_camera_semantic native_renderer_context::tests
    four_layer:: four_layer_terrain:: terrain_feedback_view:: terrain_single_image_roles_ four_layer_image_banks_ storage_image_indexing_and_pixel_writes_ model_requires_bc terrain_indirection_ mesh_frame_row::tests model_material::tests model_material::terrain:: mesh_ripple::tests depth_images::tests depth_bank::tests terrain_textures::
    mounted_proxy_family proxy_bank::tests mesh_samplers::tests terrain_item::
    mounted_meshlet_tessellation_family meshlet_capture:: meshlet_inputs:: meshlet_constants:: meshlet_slots:: list_run:: native_render_phase:: top_down:: tessellation_flush:: startup_meshlet_resources:: startup_meshlet_tessellation::
    world_profile_admission_is_frozen_at_owner_publication profile_capture_failure_does_not_block world_profile_publication:: native_mainview:: startup_deferred_lighting_targets::tests
    native_rotating_rows:: startup_boundary_frame_flush:: frame_root_target material_bind::tests
    model_pass::tests terrain_banks::tests mesh_tasks_export_is_specific_to_mounted_cs674 proxy_rows:: proxy_primary:: mesh_lists::
    world_select::tests item_entry::tests startup_compute_item_entries::tests depth_setup::tests model_image_bank_layout
    proxy_image_bank_layout
)
# Device-backed lowering sets process-wide float controls. Keep the offline
# census deterministic even when the device uses a different denormal mode.
water_gpu=native_mainview::water_wetupdate::tests::mounted_water_wetupdate_pipelines
(
    status=0
    "$exe" --include-ignored --skip "$water_gpu" "${tests[@]}" || status=1
    "$exe" --ignored --exact "$water_gpu" || status=1
    exit "$status"
) >"$out/integrated.log" 2>&1 &
check=$!
ret=0
bash tools/boot/stage-gate.sh --stage "$stage" --label "$label" || ret=$?
wait "$check" || ret=1
for family in model proxy; do
    if ! grep -Fq "::mounted_${family}_family ... ok" "$out/integrated.log" ||
       [[ ! -s "$out/$family.tsv" ]] || [[ $(wc -l < "$out/$family.tsv") -lt 2 ]]; then
        echo "Missing successful mounted $family census" >&2
        ret=1
    fi
done
tail -10 "$out/integrated.log"
if [[ "$ret" == 0 ]]; then
    py -3.12 -B tools/census/test_root_sources.py || ret=1
    py -3.12 -B tools/census/test_closure_delta.py || ret=1
    py -3.12 -B tools/census/test_refusal_impact.py || ret=1
    py -3.12 -B tools/census/test_shader_integrity.py || ret=1
    py -3.12 -B tools/census/test_direct_closure.py || ret=1
    py -3.12 -B tools/census/test_boundary_coverage.py || ret=1
    py -3.12 -B tools/census/test_job_coverage.py || ret=1
    py -3.12 -B tools/census/test_coverage_receipt.py || ret=1
    py -3.12 -B tools/census/test_binding_coverage.py || ret=1
    py -3.12 -B tools/census/test_operation_gaps.py || ret=1
    py -3.12 -B tools/census/test_runtime_gaps.py || ret=1
    py -3.12 -B tools/census/test_water_receipts.py || ret=1
    py -3.12 -B tools/census/test_archive_coverage.py || ret=1
    py -3.12 -B tools/census/test_shallow_coverage.py || ret=1
    py -3.12 -B tools/census/test_isa_ranges.py || ret=1
    py -3.12 -B tools/census/test_coverage_matrix.py || ret=1
    py -3.12 -B tools/census/test_pass_evidence.py || ret=1
    py -3.12 -B tools/census/boundary_coverage.py "${STOCK_PE:-target/ps5-boot-current/retail.exe}" "$stage/retail.exe" "$out" >"$out/uncovered.tsv" 2>"$out/boundary.log" || ret=1
    py -3.12 -B tools/census/archive_coverage.py "$out" "${@:3}" --require-boundary || ret=1
    py -3.12 -B tools/census/world_families.py "$out" "${@:3}" || ret=1
fi
exit "$ret"
