# Brief AL: live recording environment for the post recorders (rec_postfx / rec_postfx_ops / rec_blur / ordered_hdr)

## Evidence
AI2 (`w/AI2-hdrcomposite` 060145e53) wired the in-game ordered-UI HDR composite (018E4F80 body, `native_post/ordered_hdr.rs`) to the recorders, but every pass refuses: `rec_postfx::postfx_pass` / `prepare` and the AI1 ops have no live caller, `rec_blur`'s `BlurRaster` backend is not installed, and nothing supplies `PrepareEnv` (readiness, mount, frame key, device, frame ring, semantic lookup, scalar), the owner readiness proofs, the IM position stream, the black default slot TargetRef, or a TargetRef for `NestedDisplayFullSizeSlot` `0BF0E1D0` (`PostFrame.state.working`, "no owner publishes it yet").

The live post path that already draws, `temporal_record.rs` (TAA blit via `temporal_blit::PreparedBlit::record`, ~line 1189), obtains all of these: the mount (`compute.rs:3009 temporal_mount`), the `ComputeDevice`, the `FrameRing`, the semantic lookup and the `BlitReadiness` proofs.

## Change (worktree `G:/sv-wt/AL-postenv`, branch `w/AL-postenv` from `w/AI2-hdrcomposite`)
1. A shared `PostRecordEnv` constructor in `native_post` that builds `PrepareEnv` and the readiness proofs from the same objects `temporal_record` uses (one code path; temporal_record keeps working, ideally switched to it).
2. Live backends: `ordered_hdr` live backend calls `postfx_pass` / AI1 ops with it; install the `BlurRaster` backend on the `rec_postfx` raster core (AB3/AD2 note).
3. Inputs: the IM position stream from the existing `ImPositionStream` owner (AD1 notes), the black default slot from the default-textures owner (`RetailDefaultBlackOpaque2dSlot`), and `0BF0E1D0`: resolve its record through the existing native target registries by record identity (keyed target / texfamily / scene attachments); if no native owner exists, refuse by name with the cell, record and where it is created (`zword` xrefs of 0BF0E1D0 writers) and report that, do not invent one.
4. Tests: env construction and the per-step refusal list on missing inputs.

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md` (CARGO_TARGET_DIR=G:/sv-target-workers, cargo check only, commit named files only); Vulkan per `.Vulkan-Encyclopedia`; touch `crates/*/src/lib.rs` first.

Verify (director): `cargo test --release -p skylinevice-arena-host --lib -- native_post`; boot: `018E4F80 native body` records its tail copy (relative 25) into the primary; temporal blit unchanged.
