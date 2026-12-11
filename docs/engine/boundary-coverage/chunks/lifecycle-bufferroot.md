# lifecycle-bufferroot (single callee 00C95770 ReleaseRetailBufferRoot)

847 edges from 81 caller functions, all one callee. Verdict: **covered_inside = YES, native_action = existing-owner, no new work.**

## Findings
- Console-only half: `flags&4 && [obj+0x18]!=0` at 00C957FA. Segment arm (00C959F0..00C95A41: `--[rec+0x20]`, append rec to `[[rec+0x40]+0x12180]`, `++[..+0x12188]`) touches the renderer context; bucket arm calls RenderConfigurationBucketAllocator slot 2. Both are cut by the staged jmp at 00C957FA (free which=6 -> `console_storage_bridge`): skip for native objects (rejoin 00C9582C), stock replay for CPU-bucket storage, UD2 refusal for pool-range storage / null allocator (AGENTS rule b).
- Rest of body is CPU: vptr store 0A3DB2B0, `002F2630` (entry cut: native retire, which=1), allocator `contains` virtual (+0xD0) and free (+0x10), allocator list lock snapshot 00FE6760 (INT 41 only when no allocator owns the object: stock failure path, left as is).
- Tag-2 tail 00C959E4 -> WalkDeferredTransientQueue 08516B20: pure CPU list unlink; its tail (08516C96) is cut by transient_transition (retire r13). Virtual slot-1 override tail (00C959B?/jmp rax) hands to each subclass, own edges; `DestroyRetailTypedGridRootDefault 002F0BE0` entry cut (grid_root_retire) staged.
- TLS `mov rax,fs:[0]` reads at 00C95834/46/96/B9 are converter shims already (bytes identical in staged and stock-converted PE).
- UNCOVERED in census only because boundary_coverage compares the first 5 bytes of caller/callee/site; none of those differ.
- Reached: no caller is a skipped render job (none in job_table.rs / STOCK_JOBS). All are teardown, resize/recreate or Initialize replace paths; `gap_after_*` callers are mid-function call sites mis-attributed to the preceding function start (e.g. 081E3919, 0630E963: 91/87 edges, almost surely inlined-release blocks of ReleaseParticle/Weather families).

Top callers by edges:
- gap_after_sub_81E32C0: 91
- gap_after_sub_630E920: 87
- ShutdownRetailCRenderer: 75
- ReleaseRetailSrPassResources: 33
- ReleaseIndirectDiffuseLightingResources: 32
- sub_81D8690: 31
- ReleaseStageGridResources: 30
- sub_62D34A0: 27
- sub_4179A00: 24
- sub_62D64F0: 23
- sub_6F663F0: 22
- ReleaseParticleTablesAndSourceRowsByMode: 22
- ReleasePedSkinningWorkspacesAndRenderState: 21
- WaterSystem_ReleaseResources: 21
- RetireRetailDisplayGridBufferBanks: 16

## Worker tasks
None required. Optional, one worker, disjoint file `crates/sv-prim/src/startup_lifetime.rs`: log-once at status STOCK when `storage != 0` recording caller return address (diagnostic only).

## Open questions
1. Do any callers pass objects with flags&4 and storage inside the segment pool (would UD2)? Static fact that closes it: creators of those objects (BuildRetailImageAndTypedBufferBank 025D3930, CreateRetailRotatingSlotTableChildren 02F3FB60, 02C16D50 shared buffer owner) never write flags bit 2 with pool storage natively; check their native owners leave flags&4 clear. Only a boot observes the final answer.
2. Identity of the `gap_after_*` callers (081E3919, 0630E963, 08D2795D, 053B9ED7, 08C9C153, 08148 5B0): confirm owning function starts in IDA (xref owner); does not change the verdict.
