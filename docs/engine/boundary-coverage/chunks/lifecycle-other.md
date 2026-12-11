# lifecycle-other: findings (read-only static map)

Chunk: 89 edges, 8 callees. Output TSV: `target/census/out/lifecycle-other.tsv`.

## Result per callee
| callee | edges | status | native_action |
|---|---|---|---|
| 01BCBCD0 CreateRetailTextureBacking | 44 | covered at entry+8 (texfamily which=5, 01BCBCD8). Census false positive: it only compares the first 5 bytes of the entry | existing-owner texfamily |
| 002F20C0 DestroyRetailBufferWithOwnedVertexLayout | 28 | partial: 002F2630 retire cut covers registry/view; inline console-storage arm at 002F2164 is NOT cut | existing-owner startup_lifetime::console_storage_bridge (new site) |
| 040D4180 InitTransientTextureBackingNode | 10 | nothing to cut (CPU bookkeeping, no ctx/AGC) | cpu-replay |
| 01A1AFD0 MaterializeRetailScaleformTextureBacking | 2 | covered by callee cuts + sync site 01A1B2B7 | existing-owner texfamily/ui |
| 08536B80 DestroyRetailModeZeroDerivedCompanion | 1 | not reached (record+0x30 stays 0 after the 08BD1488 thunk) | skip-logonce |
| 08532030 StopAndReleaseLegacyAgcOutputs | 1 | exit-only (phase 6) | new-owner LC1 shutdown (post-milestone) |
| 03B2A820 ConfigureRendererContextAndCommandBacking | 1 | caller 03B2A640 cut at 08BD1488; other caller 08517CA0 never runs | skip-logonce |
| 03B2A590 AllocateAndConstructRendererContext | 1 | only caller 08517CA0 never runs | skip-logonce |

Counts by native_action: existing-owner 3 (+1 cpu-replay hybrid for 002F20C0), cpu-replay 1, skip-logonce 3, new-owner 1.

## Key finding (only real gap)
`002F20C0` (28 edges) contains an inline copy of the console storage branch already cut in `00C95770` (which 6) and `00C87990` (which 7). The window is at ELF 002F2164 (`mov rax,rsi; sub rax,[0E3BED90]`). The segment arm (002F2430..2481) writes `[[rec+64]+0x12180]` and the bucket arm calls `RenderConfigurationBucketAllocator` vslot 2. Both need console state that is absent on our build. S1 1.3.5 says native objects must have `flags&4==0` or `+0x18==0` so neither runs. Nothing verifies that for buffers handled by the vertex-layout destructor, so an equivalent named cut should be added. The same inline arm exists in `01BCBCD0` (01BCBD6D, existing-object arm) and `040D4180` (040D425A, existing-object arm). These are reached only when the existing-object argument is nonzero.

## Worker tasks (disjoint files)
1. **W1 console-storage cuts for the three inline copies.** Files: `tools/title-startup/installers/prim/attach_ps5_prim_texfamily.py` (CONSOLE_STORAGE_BRANCHES/ANCHORS rows), `retail-1.0-symbols.tsv` (new site and rejoin symbols), `crates/sv-prim/src/startup_lifetime.rs` (ConsoleSite variants + unit test), `crates/sv-prim/src/startup_prim_texfamily.rs` (free() which 8..10).
   - 002F2164: window `4889f0482b0522cc0c0e`, ptr move `4889d9` (rbx), rejoin 002F2196.
   - 01BCBD6D: window `4889f0482b0519307f0c`, object rbx, rejoin 01BCBFD3.
   - 040D425A: window `4889f0482b052cab2e0a`, object **r12**, so ptr move is `4c89e1`, rejoin 040D4522.
   The 002F2164 window carries a disp32 that is relocated on replay (as in the existing rows).
2. **W2 census correctness (separate file).** `tools/census/boundary_coverage.py`: add an allowlist of "covered inside" callees: 01BCBCD0 (entry+8), 01A1AFD0, 040D4180 (no console half), 03B2A590/03B2A820/08536B80 (unreachable by caller cut). They are false UNCOVERED because only the first 5 bytes are compared.
3. **W3 (deferred) LC1 shutdown.** `startup_output.rs` device-stage shutdown for 08532030. Not a menu blocker.

## Open questions, each with the static fact that closes it
- Q1 Do native-created buffer roots reaching 002F20C0 carry `flags&4` with `+0x18 != 0`? Closes by: all `u16 +0x10` and `+0x18` stores in sv-prim typedgrid/misc owners and CreateRetailBufferWithCopiedVertexLayout 02C1ED50 / CreateRetailImmediateModePositionStream 02C20180 (the two creators that install vtable 0A3DB230).
- Q2 Which of the 28 `002F20C0` callers are job-body-only? Closes by: confirming the 9B250/2E2040/301320 pass bodies are only called from jobs absent from `STOCK_JOBS` (callers of those three functions).
- Q3 Does anything else write `[record+0x30]` of the mode-zero worker record array (0E6B6530, stride 64, +0x18 base)? Closes by: xrefs to 0E6B6548 across the ELF. If a nonzero ever appears, 08536B80 runs stock on a guest context.
- Q4 Is `[fs:0]-40` (the ctx pointer) zero on the UI thread when 01A1AFD0 runs? Closes by: no installer writes TLS[-40] outside ModeZero attach (`attach_regular_context`), checked against which thread owns the Scaleform queue.
- Q5 Does the 9th stack argument (existing object) of 01BCBCD0/040D4180 callers ever take a nonzero value? Closes by: the push before each call site (the 54 edges), particularly 0184DDFE and the keyed transient creators.

Notes: the converted PE leaves `mov rax,fs:[0]` unchanged inside these bodies (allocator TLS) and the same pattern runs in stock-run code elsewhere, so no TLS shim sits at any proposed cut. [I]
