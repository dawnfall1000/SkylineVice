# plumbing-b-2: boundary-coverage static map (30 callees, 51 edges)

Method: byte diff stage `retail.exe` vs `ps5-boot-current/retail.exe` over each callee body and over every caller call site and caller entry (PE RVA = ELF VA + 0x10000), pseudo-C, installer symbols, S1..S8 specs, job_table.rs/jobs.rs. Read-only; nothing built or booted.

## Key static facts
- **No call site and no caller entry of the 51 edges is patched in stage** (all 5-byte `e8/e9` stock). Coverage exists only inside callees, and only as RIP-relative slot-read anchors (`mov reg,[rip+x]` -> `e9 cave; nop`) or two ud2 stamps (053085E0). Those anchors replace reads of withheld legacy cells; they do not cut the `[fs:0]-0x28` ctx loads or AGC imports. So **no callee in this chunk is fully covered inside** except 028710B0's spline-bake arm (mid-body cut at 0287118D) and the three ctx-free constructors/builders.
- Ctx absent = null: every unguarded ctx load (`[fs:0]-0x28`, then `+74020` etc.) faults if the function is reached. That makes *reached* the deciding column.
- Reached (in-world, stock-run callers): 01FED3A0, 028710B0 (0113C130 frame callback); 040A7040 (camera activation, every frame via 06F64750/03837D00); 036640F0, 06445EB0 (terrain job 011F5060 stock); 08542770 (decal trails under stock job 03180380); 03CF16F0, 082043C0, 02499A20, 025FE830 (via 06F684C0 `RunHairKeyBankTransferCallback`, called by 0113C130/05308C40/05309A50/06F64750 each frame; each call is guarded only by object-pointer != 0 such as BF69620/BF69638/BF6E040); 08541E80 (init/mode switch); 0401AE80/0401D960/040CE830 (init/teardown, no ctx); 053085E0 only on `g_retailHdrOutputEnable` branch; 085230F0 if the mode-zero worker child runs.
- NOT reached: 02E33470 (job 65), 02E51B10 (job 13) - both skipped by the native dispatcher (job_table.rs rows 65/13, not in STOCK_JOBS); 06339580 (S4 MP-2: mode table stays 0, mode-1 writers not run).
- Unresolved (callers have no direct callers - vtable/registration): 0092A440, 02003A80, 064910D0, 064914A0, 064A6FF0, 01670790/016707C0/063DFAD0 wrappers, 063BFBD0 phase job.

## Counts per native_action (30 callees)
- cpu-replay: 5
- existing-owner: 4
- new-owner: 8
- skip-logonce: 13

## Worker tasks (disjoint files)
- **T1 camera cache cuts** (implemented by bc-camera): 040A7040 log-and-return (callers ignore rax); 0366444C..03664459 preserves the active-camera test and skips only its mirror: active -> 036645E1 common K tail, not-active -> 03664600 stock tail (rdi=camera, r8=guard). 0198CBE8..0198CBEF -> 0198CD6A common K tail (rbx=camera, r12=guard). Leave TLS shims at 03664443 / 03664459 / 0198CBDF untouched. Both retain CPU stores and conditional native 0196D630 calls; do NOT force not-active or jump straight to epilogues. Director correction supersedes the original opposite branch recipes. See `../bc-camera-handoff.md`.
- **T2 post: exposure compute** (new `post/startup_exposure_adaptation.rs`, extend `attach_ps5_row179_post_effects.py`): 01FED3A0 at call site 0113CA3B (guarded by `qword_D6FF3F0`). Keep the CPU adaptation math and the stores into the owner object (`[a1+39392]=1`, `xmmword_CD260F8`), replace publish/bind/dispatch with the native compute of S5 PO-16 (range 187). 028710B0 needs nothing (already native).
- **T3 generic compute-item dispatch** (new `crates/sv-frame/src/compute_items.rs`, new `installers/sched/attach_ps5_compute_items.py`): 08542770, 082043C0, 063EE530, 02499A20 (and 028A9160 if ever reached). One contract: `(effect object / technique cell, technique idx, pass offset, groups x,y,z, optional CPU structured buffer)` -> S4 DS-1 `startup_direct_compute::DirectCompute`, technique from S2/S3 compute state. The inlined technique-select sequence (ctx+16, ctx+74136, dirty mask `|= 0x700002F0FF/...`) is the cut point; `RecordScheduledItemComputeDispatch 00920B80` is already entry-cut.
- **T4 hair frame callback ctx-free gate** (needs the guard decision, see Q3): 03CF16F0 (skip ctx block, keep InitRetailTexturePixelAccessor), 025FE830.
- **T5 terrain**: 06445EB0 per S7 `CS_ClearPageFeedback` (31x17 groups on C36BA48[0]); cut call 0354B0D2. Reuse S7 owner files.
- **T6 UI HDR arm**: 053085E0 (see Q2).
- **T7 context-cleanup skips** (new `installers/sched/attach_ps5_ctx_cleanup_skips.py`): 085230F0 entry `ret` (clzero), 016707F0 entry skip when ph_g5 status NATIVE, and defensive skips for unresolved pass-body callees (0164DB80, 01652EC0, 02003AA0, 02E379D0, 06491530, 084E1320) only if Q4 proves them reached.
- **No work**: 0401AE80, 0401D960, 040CE830, 08541E80 (stock runs, no ctx), 084E0CC0 (TLS map null -> returns 0), 02E33470/02E51B10/06339580 (not reached), 028710B0.

## Open questions, each with the static fact that closes it
- Q1 resolved by director: exact whole-instruction cuts and live registers are in T1 above and the corrected TSV. Both original force-branch variants were wrong because they lost the active K tail.
- Q2: is `g_retailHdrOutputEnable` ever 1 on PC? -> its writers/readers in IDA (xrefs to the byte read into v208 at 0113C130 line ~1022) and the value the PC settings path stores.
- Q3: are BF69620/BF69638/BF6E040/D6FF3F0 ever non-null in-world? -> writers: 064A6FF0 (tail-jmps 02499A20) and the CRenderer init that fills BF6962x; a one-line xref list closes it. If null in the menu, 02499A20/082043C0/025FE830 are unreached until hair exists; keep T3/T4 but low priority.
- Q4: callers of 0092A440, 02003A80, 064910D0, 064914A0 -> find them as vtable relocations / function-pointer table entries in `_decomp/ps5-retail` (qpool `x:` on the address plus data-xref scan); if the owner table is a render-phase job vtable they are skipped jobs.
- Q5: does 081571D0 (UpdateProjDecalTrails) really run under stock job 03180380? -> its call inside 03180380 and whether that site is in the job's 56 patches (list truncated at 40 in my diff; re-run `fdiff` for the full list); decides if 08542770 needs T3 for decals.
- Q6: 016707F0 AGC rollover at 01670E3F/F0A/F64 under `status==STOCK`: confirm the C25 cell is always NATIVE on PC (ph_g5 status function) so the stock arm never runs.
- Q7: 0401ACE0/0401D7D0 callers (045453A0 static init, 0449DED0 module init) run before/independent of our ctx design; confirm the allocation backing `a1` is real title memory (not an absent console segment) by reading 0449DED0's allocation.

## Confidence
High: 028710B0 covered, 02E33470/02E51B10 unreached, 040A7040 entry cut. Medium: 0401AE80, 0401D960, 08541E80, 085230F0, 06445EB0, 06339580, 08542770, 03CF16F0, 01FED3A0, 016707F0. Low: the rest (unresolved reach or unread bodies; the 16 KB pass bodies were classified by caller/identity, not read line by line).
