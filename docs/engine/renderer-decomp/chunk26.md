# Chunk 26 — main-view auxiliary work and FXDB stage materialization

Eight functions: one pass, seven resource functions. Evidence is static; no game execution or IDA database edits were used on the project copy. `unknown-renderer` is the input module tag; the seven FXDB routines belong to the shader subsystem in the existing rmap annotations.

## Main-view pass

- `0369EA7D` calls `06519FF0` within the main-view job. Its enqueue owner `01912260` supplies a 0x30-byte job: viewport-derived pointer at +0, callback `0369E580` at +8, phase object at +0x10, type word at +0x18 and sequence at +0x20. The assignment is referenced at `019122F0`; the callback tail-jumps to `0369E590`. The scheduler invokes the phase's +0x70 slot; rmap identifies that slot at `0A1BABF0`.
- `06519FF0` selects auxiliary work via `0BF5F4DC` and `0BF5F4DE`, binds sampled semantics and rotating constants, and records compute dispatches. Do not equate its three ReleaseMem calls with resource retirement. The calls write three different progress values to a common bank/slot address formula; marker thresholds are 2, 3 and 3. The nested marker bytes are at primary context +74125 and index at +74129. Some marker gates themselves read the absent AGC context even before emitting a packet.
- Lower resource binds and dispatches at shared context primitives; preserve CPU pass logic. Treat the marker-only path separately from required synchronization. No label reader was established for these three values, so simply removing the label writes is not yet a proven equivalent.

## Stage loaders

- `DeserializeFxdbEffect` dispatches on six family IDs (0 vertex, 1 pixel, 2/3/4 graphics families without proven Vulkan stages, 5 compute) and stores the returned pointer in a family array. It passes mode 0; `LoadMountedEffectDatabase` runs separate family loops with mode 1, then invokes the deserializer on effects. Memory lookup and initial/full archive startup converge here; none of those top-level archive routines is a reason to hook stock I/O.
- Common stage payload comes from the reader window at `[reader+0x18] + s32[reader+0x20]`, with a relative input path and inline alternative. Metadata copy is 0x90 bytes at +0x30 and extension pointer is +0xC0. Existing rmap identifies distinct per-family dedupe maps, with vptr `0A295F80` for vertex, `0A295FB0` for common graphics and `0A295E90` for compute. Do not infer stage identity from a shared vptr.
- The loaders locate `.shader_header` and `.shader_text`, with wrapped payload handling too, and check the text address low byte before calling CreateShader. Graphics writes the handle at +0xD0; vertex also hashes dwords read back from that handle into +0x110. Compute is different: ELF `08513393` loads destination `stage+0x100`, and the decompile's QWORD indices 32/33 are offsets +0x100/+0x108, not +0x20/+0x21. Its user-data helper consumes the handle; its semantic registration is a separate earlier action.
- The native mounted catalog/readiness, pass-slot interface and SPIR-V binder already cover parts of this path. They do not prove that the stock stage loaders can run with a null console handle or that each loader entry has an all-caller native materialization owner. Preserve distinct hashes, metadata, semantic publication, cache hits, and cleanup paths when moving the console half.

## Combination interner

- `08514DC0` caches a 0x218-byte combination under a mixed shader hash, with 16-byte map entries holding a hash and relative object reference. Record +8..+0x28 holds stage pointers; +0x30..+0x48 are supplied side tables, not synthesized by the interpolant helper; +0x50..+0x5B is the packed user-dword layout. The stock record's +0x60 state, +0x68 hash and +0x70 refcount remain useful on PC.
- Two alternative fuse branches use slot pairs (+8,+0x28) and (+8,+0x18) and publish inline AGC structs at +0x98/+0xF8, with backing at +0x180. Later code consumes AGC metadata for user-data and interpolants (`08515FC0`); replacing only the fuse imports would leave those readers wrong. Do not infer the translated roles of every graphics family from stock SDK half names.
- There are four direct caller families: mounted/memory FXDB pass rows, renderer default clears (11 sites), mode-two map recipes (two clears), and the console device initializer. The existing `startup_prim_keyedextra.rs` hook is a registry observer, not native fusion. Keep CPU interning and extend this owner to build equivalent pass interfaces from stage and side records, then let native pipeline creation own Vulkan objects.

## Remaining questions

1. Which auxiliary effects consume the selected records, and are any of the three progress labels waited on outside the recording job?
2. How do extended graphics families 2–4 map to native stages or linked interfaces, including AGC-dependent reflection and interpolants?
3. Which residual memory/stock startup callers can reach stage materialization after the native catalog is installed? Static entry/callsite patch evidence is not runtime admission evidence.
