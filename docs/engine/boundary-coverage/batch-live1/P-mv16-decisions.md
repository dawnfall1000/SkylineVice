# Brief P: MV-16 shadow reveal, director decisions on contract N

Contract: `N-mv16-reveal.md` (same folder). Three Senior workers, disjoint files; all from `integ/live1`.

## Decisions on N's open items

- **F937ECB3** (CS123 `USER[2]+0xF0`): CS123's only use is one `image_store` dmask 7 at 0xBC (write-only; `disasm` of key 281722f7365b2c4f). Resolve its D-table slot `engine_semantic_id(image, D, 0xF937ECB3)` through the native graphics/compute bind tables (as `cascade_inputs::shared_bound`); if a native image is bound, use it (write-only, UNDEFINED -> GENERAL). If no binder published it this frame, refuse CS123 by name ("F937ECB3 has no binder") — no scratch image. Log the slot id and table state once so the next boot names the binder.
- **Ray-only paths** (`063D3C80`, `owner+0xB0` triple, CS130 RT variants): refuse by name when taken; log `owner[0x124]` and `aux+8` once.
- **064398F0 camera side effects**: port the whole function bit-exactly (its camera stores and the 560-byte block), not a subset; transcribe from the ELF bytes (`tools/zword/retail.py site` / objdump), the Hex-Rays text only as a guide. Unresolved vector rows in N §5.3 are resolved from the asm by the worker; if a row cannot be decoded, stop and report that row.
- **Light record fields** (`0643B3A0`): port the arithmetic exactly; field names are informational.
- **CS123 timing**: record CS123 at row 89 (stock 036A51D5) and CS124..CS130 at row 99 (stock 036A7BC9), in range 70 after the CS121/122 clear.

## P1 — `064398F0` and `0298FF80` CPU payloads (new `post/native_lighting/shadow_payload.rs`)

Build natively, per frame, bit-exact: the 560-byte `37F2F968` block (`word_BE85DC4`, owner word `+0x9E`), the `BE846A0` and `CascadeShadowRevealCpuPayload` `0BE7EF20` fields written by `0298FF80` (reuse `shadow_quads.rs` `build_quads` / `classifier_constants`), and the camera stores of `064398F0`. Expose `fn payloads(title, image, owner, aux) -> Result<ShadowPayloads>` with the byte blocks for ring upload.

## P2 — classifier CS123..CS130 in range 70 (`post/native_lighting/cascade_live.rs`)

Wire `PreparedClassification` (and `QuadUpload::prepare`) at rows 89/99 per N §3: CS123 (20,15,1), CS124 (20,15,1), CS125/CS128 (15,1,1), CS127/CS130 (1,1,1) at the live 2560x1440 raster geometry (derive from the stock formulas, not constants); bindings by semantic hash; the 37F2F968 block from P1 (call `shadow_payload::payloads`; agree on the signature above); outputs published through `WrittenDependency` for the reveal (owner `+0x10` 800-byte args buffer = `ClassifierOwner::field(0x10)`).

## P3 — range 82 three-way arm and reveal (new `post/native_lighting/cascade_reveal_live.rs`, `passes.rs` `ShadowRevealTiles` / `select.rs` `ShadowResolve`)

Per N §1-4: gate on bank flag `+0x61B0` bit 0; `owner+0x108 != 1` -> stock composite path at 036ABC5A (map to the existing MV-09 composite owner or named refusal); `== 1` and bit 2 set -> `0643D350`: 18 indirect dispatches CS137..154 from `owner+0x10` at `32*i` (`vkCmdDispatchIndirect`, GPU-written args, barrier DRAW_INDIRECT/INDIRECT_COMMAND_READ after the classifier writes), bindings by hash incl. `[0BF1A4A0]` scene tail texture A4A0 (sampled, native owner) and the P1 payloads, outputs (D21DC24E / BE85BF0 shared `ImageInput` with the CS121 clear, per B4 §3.3) published for consumers; bit 2 clear -> the inline directional finalizer 036BA9B9 + `06439800`: implement per N or refuse by name if N does not map it fully. `00227890` declares accesses only.

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`; worktrees `G:/sv-wt/P1-payload` (`w/P1-payload`), `G:/sv-wt/P2-classify` (`w/P2-classify`), `G:/sv-wt/P3-reveal` (`w/P3-reveal`). Vulkan per `.Vulkan-Encyclopedia`. Read the real `cargo check --release -p skylinevice-arena-host --tests` exit code. P2/P3 call P1's entry; if P1's module is absent on your branch, add a clearly named one-function stub file `shadow_payload.rs` only if you are P1, otherwise code against the signature and note the integration point.

Verify: `cargo test --release -p skylinevice-arena-host --lib -- native_lighting cascade shadow_payload` plus focused tests (bit-exact payload bytes against hand-computed values from the ELF constants; dispatch dimensions; arm selection).
