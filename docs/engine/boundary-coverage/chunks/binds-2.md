# binds-2 boundary-coverage findings (read-only static map)

Chunk: 52 uncovered edges, 19 callees. TSV: `target/census/out/binds-2.tsv`. Tags [R] read, [I] inferred.
Staged PE vs stock diff: no callee has an entry cut. Every patched byte inside these bodies is a
5-byte *reader anchor* (a `mov/lea` of a title table replaced by `jmp`+nops by the row180/row189
reader installers). None cuts a ctx read or an AGC call, so none of the callees is `covered_inside`.

## Key finding: 10 of the 19 callees are not entered on the title side today
The census marks them UNCOVERED only because their callers are 16-byte thunks reached through
`qword_9ED2AE0[phase]` (RELA slots 0x9ED2AE0..0x9ED2CB0). They are the per-phase frame-constant
producer callbacks (CN-D, S3 Q11). `native_rotating_rows.rs` already owns the three consumers
`01208090`, `0120ACB0`, `0249F9E0`: their entries are cut by `attach_ps5_rotating_rows_cut.py`
and the callback is never called (`Callback::Skipped`, only `00011550` runs). So these edges are
not reached via the covered wrappers. The census cannot see that because the table call is indirect.

Phase idx -> thunk -> callee [R from RELA scan, idx=(slot-0x9ED2AE0)/8]:
0 2080EA0/8 2080E80/58 93C170 -> 2080EC0; 9 164B670/10 164B690 -> 164B6B0; 13 648FAC0/14 648FAD0 -> 6491C80;
17/18 648FAF0/648FB00 -> 6491940 [I]; 22 2349700/23 648FB40 -> 2349940; 24 648FB50 -> 616FA20;
27 23FD830/28 23FD800/29 23FD7D0/30 23FD7A0 -> 23FD850; 33 64910A0 -> (not in this chunk's callees);
35 2077E60/36 2077E40/37 64912F0 -> 2077E80; 38,39 1CD5850 -> 1CD5860; 47/48/49 1888D80/50/20 -> 1888DB0.

**Remaining live consumer: `sub_1209E40`** (entry stock, no patched byte). It calls the table at two sites
(`lea 9ED2AE0` at 01209ECB and 0120A20C; `.c` lines 114, 233) and first writes `[ctx+0x1218C]`
through `[fs:0]-0x28` (null ctx -> fault before any callback), so it is itself uncut renderer code.
ELF immediates passed as phase to `sub_1209E40` [R scan of target/pseudoc]: 0,10,11,12,22,24,25,26,27,51,55,57,59.
Of those, 0, 10, 22, 24, 27 hit callees in this chunk. 03180380 (stock job, REACHED) passes 55 only (`sub_9389A0`, not in this chunk) but its
`1208090(...)` calls are native. So the edge becomes reached only if another stock-run caller of 1209E40 appears.
Decision: give 1209E40 the same callback policy as the three wrappers (cut its two `call [rax+8*r]` sites) or cut 1209E40 itself in its own chunk. One task, same files.

## Per-callee decision
| callee | action | reach | note |
|---|---|---|---|
| 2080EC0, 164B6B0, 1888DB0, 1CD5860, 2077E80, 2349940, 23FD850, 6491C80, 6491940, 616FA20 | existing-owner native_rotating_rows (callback skipped) | via table only | title stores listed per row; wrapper cache (`g_RetailContextInterfaceWrappers`, `qword_E3CF3E0`, TLS -2768/-2960/-320) is renderer-owned |
| 38B01D0 | cpu-replay | **REACHED** (DrawSceneCarriedModelCandidates 0031E420, game-core scene draw; sub_3236FD0; sub_38B0000) | frame-constant-source writer, no console op except `ctx[+0x20]|=1<<40` |
| 6556C10 | cpu-replay | unknown (unlabelled fn after 063B1930) | same family, phase bit 2, 0x44-byte record copy into `unk_C032590` |
| 085425C0 | new-owner BN-B/BN-A bind | **REACHED** (UpdateProjDecalTrails 081571D0 under stock job 03180380; hair key bank cb 06F684C0) | all effects are ctx binds + bookkeeping, no title store |
| 012DE6D0 | new-owner BN-A2 + 1 title store (`*(a2+0x40)`) | only via unlabelled 064AFF40; 3 other callers already covered | |
| 011FE0F0 | skip-logonce now; cpu-replay + BN-A bind if reached | callers are unowned job bodies -> skipped [I] | 3 TLS/array stores |
| 026044D0 | new-owner BN-B site table | via 18E9340 vtable only [I] | |
| 07D12840 | new-owner BN-B site patch | unknown | body mixes game decisions |
| 0323F010, 059AB4B0 | none (not renderer) | stock | fs reads are -64/-320/-2768 allocator TLS, `tls_ctx_loads=0`: census false positives |

Counts by `native_action`: existing-owner 10, cpu-replay 2, new-owner 4, skip-logonce 1, none/not-renderer 2.
By edges (52): existing-owner 24+? see TSV `edges` column (2080EC0 4, 164B6B0 2, 1888DB0 3, 1CD5860 1, 2077E80 3, 2349940 2, 23FD850 4, 6491C80 2, 6491940 2, 616FA20 1 = 24).

## Worker tasks (disjoint files)
1. **W-A callback policy (small).** Extend `attach_ps5_rotating_rows_cut.py` + `native_rotating_rows.rs`: skip the two table calls inside `sub_1209E40`
   (eax=1 continuation, same as `Callback::Skipped`). Verify: installer test that no byte in the 10 callees is entered from a covered wrapper.
   Independent of everything else. Depends on the decision for 1209E40's own ctx writes (`+0x1218C`, its chunk).
2. **W-B frame-constant-source writers (cpu-replay).** One new module `sched/native_frame_const_sources.rs` + one installer: entry cuts for `038B01D0` and `06556C10`.
   Replay the title stores in the TSV rows exactly (masks, `unk_C032590`, `RetailFrameBitZeroConstantSource`, `C036A20/30/38`), TLS mode `[fs:-1016]`,
   tid `[fs:-324]` read as native_rotating_rows already does. Reuse `thread_index`. Tests: mode==1 and mode!=1 paths, store lists.
3. **W-C native bind for `085425C0`** inside the S3 BN-A/BN-B owner (sv-prim `bind_tables`): three binds + `resource_access::declare(133)` + entry cut.
   Same owner serves `026044D0` (site table, low confidence) and `07D12840` (site-patch, low). One owner file, so one worker.
4. **W-D `012DE6D0` BN-A2** (S3, Q2 decides the hash->id source) + the `a2+0x40` store. Needs the BN-A2 module of W-C; sequence after W-C or give both to one worker.
5. Exclusion edit in `tools/census/boundary_coverage.py`/boundary map for `0323F010`, `059AB4B0` (not renderer) — no title change.

## Open questions, each with the static fact that closes it
- **Q1** Title stores of `1CD5860` callees 35A8B10/35E2600/351903/25FF4E0: read those four bodies (CPU vs ctx).
- **Q2** Reader of `dword_C161A40` (written by 2349940): xrefs of C161A40 in non-renderer code. If none, drop the store.
- **Q3** Reader of `qword_CDC68D0[tid+547]` (23FD850:1082). Same method.
- **Q4** Readers of `qword_DC90B98`, `ymmword_DC90B78` (616FA20:393).
- **Q5** Does the 40-byte table `unk_9ED2950` fn pointer (06454820:122-125) land in a job record `rec+8` consumed by the job consumer cut? If yes, 011FE0F0's five callers are `Route::Unowned` (skipped). Read 06454820 lines 150-200 and the record store.
- **Q6** Who reaches `064AFF40` (no direct caller/RELA). Scan data for its VA as a non-relocated pointer or tail-call from the 64AFF00 region.
- **Q7** Effects of `sub_12DE850`/`sub_12DE9B0` (tail/head of 012DE6D0): read both; they decide whether the entry cut needs a second thunk.
- **Q8** Is vtable slot of `sub_18E9340` live on menu/world: find its RELA slot owner.
- **Q9** Callers of `sub_7D14890` (no direct/RELA found): scan data refs.
- **Q10** Callers of `085425C0` using rax (UpdateProjDecalTrails, RunHairKeyBankTransferCallback): inspect the 9 call-site continuations for `rax` use.
- **Q11** Callers of `sub_38B0000` that read the returned pointer (tail-jmp passes rax).
- **Q12** Callers of the unlabelled function around 063B1B60 (call site 063B1C25).
- **Q13** (shared, not closed) Idx 17/18 attribution of `6491940` is inferred: caller addresses 0648FAE2 lie inside the 648FAD0..648FB00 thunk pair; disassemble 0648FAD0..0648FB10 to confirm which slot owns the call.

## Limits
- All "reached" statements for table callbacks assume the three wrapper cuts are active in the staged build (diff confirms 6-byte entry patches on 0120ACB0/0249F9E0, 41 on 01208090).
- No boot, build or IDA write; IDA xrefs returned only self (no data refs in the DB), so vtable/table membership came from the ELF RELA table (621,613 R_X86_64_RELATIVE) [R].
- Title-store lists for the BN-B composites come from regex over pseudo-C and cover global/TLS lhs only; inlined-asm stores (ymm) were read only in 38B01D0 and 06556C10.
