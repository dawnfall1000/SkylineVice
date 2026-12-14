---
name: rsf-engine-vulkan-contracts
description: Use when integrating RSF with an engine-owned Vulkan host.
version: 1.0.0
author: Nous Research
license: MIT
metadata:
  hermes:
    tags: [rust, vulkan, rsf, integration]
    related_skills: [rust-patterns, vulkan-encyclopedia]
---

# RSF engine-owned Vulkan integration

## When to Use

Use for ReScaleFrame native Vulkan host integration, SDK staging, ABI/export checks and engine-to-provider ownership work.

## Workflow

- Inspect the required branch and its AGENTS.md first. ReScaleFrame's existing generic owner is `runtime/orchestrator/src/vulkan_host.rs`; use `native_vulkan_host.h` instead of inventing a parallel provider interface. Keep engine facts/producer corrections in the integration and SDK selection/history/pacing in Runtime.
- Discover the actual caller in the consuming engine. A typed evaluation wrapper and matching struct sizes are not an installed call or proved image producer. Validate every mirrored field offset against the C header, not just sizes. Godot is an existing RSF host/reference, not an automatic dependency for another renderer.
- Initialize pinned submodules before baseline builds. Plain `cargo build/test --workspace --locked` may pass while a built Runtime reports `rsf_vkhost_supported()==0`; record default-feature compile separately from corrected Streamline receipt, optional SDK feature enablement and real GPU execution.
- Native host functions may need explicit `RSF_EXPORT` directives in `native_vulkan_exports.c`. Test actual DLL exports in the existing separate-process `tests/native_vulkan_exports.rs` and a header-derived loader probe; source-level symbols alone do not prove exports.
- Distinguish `game_renderer.h.motion_to_uv` (current-minus-previous UV, Y down) from `rsf_srvk_frame` scales (previous-minus-current render pixels). The native host conversion is negative render extent times motion_to_uv; do not convert twice. Camera jitter is in render pixels.
- Check the real admission path before documenting sentinel conventions. Existing host setup derived `depth_infinite` from infinite far while native SR required finite far; treat such a mismatch as unresolved until the owning implementation and tests reconcile it, not as SDK support.
- Record submitted command segments, not only frame IDs. Keep leases through actual GPU completion, including failure-recorded work, accepted prefixes and partial creation cleanup owners. Provider WSI acquire/images/present/drain/destroy stay together.
- Use focused CPU ABI/export checks for foundation work. A full CMake all-target build can repeatedly compile large fixture feature sets and exceed tool windows; narrow to Runtime, preserve incomplete logs and never claim the whole suite passed. Run GPU/title acceptance only at the integration owner stage.
- For a nested authorized upstream clone in a Kanban workspace, deliver a verified Git delta bundle plus raw evidence archive and a tracked parent-repository handoff. Downstream workers must be able to fetch the exact commit after workspace cleanup; do not rely solely on a private clone path.
