# Post output → callback handoff (static)

Sources: pseudoc `target/pseudoc`, `target/wk-spec-S5/post_dis.txt` (D), runtime `984c0e8f…` unchanged. No gate values inferred.

## Verdict
**No direct post writer into the no-secondary callback source `[AFAEDF8]+8` was established in the analyzed branches.** The extra outer dereference in the earlier spelling was ambiguous: AFAEDF8 holds a 40-byte owner, owner+8 holds a view, view+8 holds the backing. BF0E1D0 is an intermediate; it is never the callback source, and no selected-branch writer aliases it to v205.

## Chain
1. `05307AC0` creates `AFAEDF8` owner; `+8` = unkeyed 0x1C target (CD4E260/64) — a UI overlay target (P 05307AC0:81-129).
2. Post (`RenderFrameWithTemporalReconstruction(-1)`) is called in `0113C130` only for lifecycle mode 5, **before** `v205` is selected or bound (P 0113C130:831-840). It receives no AFAEDF8 identity.
3. Post's output target is `E7BBB58[E7BB968]` (RendererOutputColorTargetArray, companion `E7BBB60`), seeded at `+298` of the stage tuple, with `+280=[CD4E250]` (scene tail primary colour); the two halves swap at many sites (D 16361-16366, 17058-17061, 17085-17088, 20211-20215, 20694-20704, 20871-20874, 21408-21411, 21452-21455). The gated draw is skipped at 0384CA4B, but that arm still calls 0647EB10 and conditionally 062A8550 before later target handling; it is not a proved no-work/no-write arm. HDR+transient+TLS substitutes `BF1A5B0`.
4. **Correction to post-joins PO-20:** `0384BF6F–0384C07B` is not an image copy. It computes the descriptor index of `E7BBB58[idx]`'s backing and writes 4 bytes into `BF0BFB0`, the "im" effect structured buffer (`02992DC0:35`, 264 B; only other ref `064DAA70:6468`). Native: recover the consuming semantic resource identity and bind its leased native view. Do not copy the PS5 descriptor index or invent a native index ABI; no image content is written by this four-byte stock transfer.
5. Callback side: mode≠5 binds primary then clears and binds v205 (`ClearRetailBoundRenderTargets(255, 9D11930)`); mode 5 binds v205 via `BindRetailRegularCallbackTargets(…,0)` with no explicit clear in 0113C130. Direct writers into v205 established in this callback are that clear plus UI (indirect helper side effects are not exhaustive): `DrawRetailUiImLayerRecordW`, `RenderRetailOrderedUiOrMovie`, `RenderRegularUiOverlayTraversal` (P 0113C130:1011-1190).
6. `02F5F0C0` `Composite(v205,0)`: source access 131 on `[v205+8]`; destination `E7BBB58[sel]` (or BF1A5B0). So the next consumer of the post result is the same E7BBB58 image as a **destination** under blend ONE/ONE_MINUS_SRC_ALPHA, and of v205 as a **sampled source** (overlay). This is the 0113D213 call. The other call at 0113D9D4 passes v205 as the explicit destination, not the sampled source. Which prior post write supplies that destination remains branch-dependent. Then callback finish.

## Where native publication is needed
On the ordinary overlay-source arm, post must preserve the world output in the selected primary before overlay composition; on the other call arm, v205 is the explicit composition destination. Carry the branch-specific final-pass identity. Do not equate BF0E1D0 with AFAEDF8 or assert one universal post destination. v205 stays an independent overlay; composite must sample its real view/generation after UI writes.

## Exact missing recorders (not "find why")
1. Missing contract field for the native per-pass attachment recorder for `038420B4–03853xxx`: log tuple `+280/+298/+2B0` raw identity (view record, backing, generation) at each swap site listed above and at each `11EBD40` colour bind; the parity decides which of CD4E250 / E7BBB58[sel] holds the final write. The selected path is runtime data; statically enumerate the swap/indirect-write rules first, then carry them in native per-frame state. A trace of pointers alone is not an output recorder.
2. Recorder of the gate bytes at 384C3D7–384C43F (BF0E53F, BF0E544, BF0E541, BF0E388, B3D2128/2130, E3BDD41) to tell which arm (write vs 384CA4B null) executes.
3. ELF 053084E0–05308572 now resolves arg5: r8b==0 returns after target/depth selection and dirty updates; nonzero tail-calls PrepareSelectedRenderTargets(ctx,255,0,0). This does not prove a Vulkan load operation or initialized overlay contents.
4. Evidence point for the comparison at `0113CB59/0113C130:979` compare `v205 != E7BBB58[sel]` (primary vs overlay identity) with raw pointers.
5. Blur/indirect tuple writers (`03858C7F`, `03859A27`) remain as in post-joins open edges.

Do not remove `RefuseOutput` based on this. Files: `output-handoff.tsv` (14 fields).
