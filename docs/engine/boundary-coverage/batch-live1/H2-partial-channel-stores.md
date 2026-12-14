# Brief H2: partial-channel image stores read the image they preserve

## Diagnosis

Boot live1e: MV-08 min/max (CS131 `CS_ComputeMinMax`, key 9e7a65b714d485a1) refuses `shadow binding ResourcePath { user_sgpr: 2, byte: 96 } has no matching retained range/publication ["shadow image input/output has no real initialization/producer dependency"]`. `USER[2]+0x60` is `be85b86` (R16G16_UNORM 128x512 mip 0, `cascade_live` minmax resolve line).

ISA (`disasm` of `target/shader-cache/r380/in/40000-5-131-9e7a65b714d485a1.sga`): binding 0 (USER[2]+0x60) is used only by `image_get_resinfo` (0x44) and four `image_store` (0x150, 0x158, 0x16c, 0x194) with **dmask = 1** (R only) on an R16G16 image. On RDNA a store with a partial dmask leaves the unselected channels in memory unchanged, so the G channel of B86 is preserved. The lowering reproduces that with `OpImageRead` + `OpImageWrite` at the same coordinate (SPIR-V lines `%1167 = OpImageRead %1155 %1154` / `OpImageWrite %1155 %1154 %1172`, etc.), which is correct (Vulkan has no per-channel storage write mask). `cascade_record.rs::spirv_binding_write_only` therefore classifies it as read+write, and `overwrites_without_producer` requires a producer; nothing earlier this frame writes B86.

Stock semantics: the preserved G channel is the image's previous contents (earlier frames; at first use, allocation contents).

## Change (in `post/native_lighting/cascade_record.rs`)

1. Classify a storage binding as **channel-preserving write** when every `OpImageRead` of it feeds only the `OpImageWrite` to the same image and the same coordinate id (read-modify-write of unselected channels), besides size queries. Keep pure write-only and true reads distinct.
2. A channel-preserving output needs the image's previous contents, not a producer this frame: admit it when the image tracker holds tracked contents for the bound range (any earlier frame or pass); transition from the tracked layout (never UNDEFINED, which would discard the preserved channel). When the range has never had contents (first use), clear it once to zero with `vkCmdClearColorImage` before the dispatch (state in the hand-off that stock preserves allocation contents there), then proceed; log once per image.
3. Publish the write as today (fresh publication / `WrittenDependency`).

Worktree: `git -C D:/SkylineVice worktree add G:/sv-wt/H2-rmw -b w/H2-rmw integ/live1`. Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`. Only `cascade_record.rs` (+ its `tests.rs`); a parallel worker edits `cascade_live.rs`. Vulkan: check clear/barrier rules against `.Vulkan-Encyclopedia`.

Verify: `cargo test --release -p skylinevice-arena-host --lib -- cascade_record` plus tests: SPIR-V classification of write-only / channel-preserving / read; admission with tracked contents; first-use clear; refusal for a true read with no producer.
