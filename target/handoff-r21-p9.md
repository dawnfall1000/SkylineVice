# Handoff r21-p9 — synchronisation and submission on timelines/barriers

Worktree D:/SkylineVice-wt/r21-p9, branch restructure/r21-p9 (base efa73b5). **No test was run** (user order); `cargo check` of sv-frame (--tests) passed, arena-host check see bottom. Offline byte test passed.

## Finding (the retire wait)
`RetireRetailFrameResultAndAdvance 0852235D -> 02DE7C10(20) -> 00255CC0` waits the oldest of 2 in-flight lane stamps (rdi=stamp, -1 = none). The ledger readers (frame_completion) already answered it natively, but with `vkWaitSemaphores(u64::MAX)`: a stalled GPU = silent hang -> engine 30 s watchdog kill with no diagnostic. The engine's own protection is the pump pause guard `[E0E75CC]` (`lock inc dword`; watchdog 0847C4B1 `jne` reloads the countdown when nonzero), already bracketed by the engine around its long ops.

## Delivered
1. `crates/sv-frame/src/startup_sync_owner.rs` (new): one owner for AcquireMem / EventWrite / ReleaseMem / WaitRegMem / Stall / WaitUntilSafe / AcquireMemSetEngine / EOP patch address+data.
   - One lowering table: acquire + cache-flush events (0x14,0x16,0x2B..0x2E,0x31) + release-with-GCR -> `vkCmdPipelineBarrier2` ALL_COMMANDS memory barrier; partial flush (0x07,0x0F,0x10) -> execution barrier; 0x38/0x39 and unknown events refused.
   - ReleaseMem labels (select 1/2/3) -> `LabelBoard`; host writes the guest label only after the carrying lane-0 timeline value completes (pump thread `sv-label-pump`, 1 ms while pending). Timestamp = 100 MHz stand-in (inference). GDS and interrupt releases refused.
   - WaitRegMem (PM4 compare 0..6) satisfied only by a label this owner recorded whose value satisfies the compare (recording order = queue order); otherwise focused stop (CPU/other-queue labels need a host-signalled timeline wait: not claimed).
   - Phantom packet pool: engine keeps the returned packet pointer and patches it later (23739 SetEngine, B4759/B4764 EOP). Calls return pool pointers; patch calls on foreign pointers replay stock. Branch structure of the engine is unchanged.
   - Wait/Stall/WaitUntilSafe: no-op (no parser to stall; slot reuse = native swapchain acquire).
   - `PauseGuard` + bounded wait: `frame_completion_wait` (edited in place, `startup_frame_completion.rs`) now waits in 200 ms slices, engages the engine pause guard for <=20 s, logs at 2 s/5 s steps (stamp lane/counter, paused or not), then releases so a real hang still ends in the engine kill with a log line. Device-lost errors propagate to the focused stop.
2. `crates/skylinevice-arena-host/src/abi/startup_sync_owner_facade.rs` (new): exports `skylinevice_sync_site(image, spill, kind, site)` and `skylinevice_sync_primary_submitted(image)`. **Documented export additions: these two.** Records through `startup_reader_chokes::with_recording` (no active recording => focused stop, never silent).
3. `tools/title-startup/installers/frame/attach_ps5_sync_primitives.py` (new): 20 byte-checked `call rel32` sites -> thunk -> one export; 0 stock replay / 1 native / else UD2. Test `tests/frame/test_ps5_sync_primitives.py` (byte checks vs ELF + stock PE, import targets, thunk decode; ran OK, CPU-only).
4. `target/census/p9-sync-sites.tsv` (all 27 brief sites with state), `target/ida-queue-r21-p9.json`.

## Site state
Installed (20): 23127 2358A 31959 19893AD 1A1B2B7 22F50 22F93 22FD5 2331B 254F79 019892A0 8521D23 8521DD3 22FFD 23343 22F2F 23FDF 23739 B4759 B4764 (see tsv). Not installed: 0318CA69 (armed PE already patched elsewhere), 01A1ABCF (local call to 01A1AFD0, belongs to p4/p5), 00001F76 (row180_drain), ACB 253BA5/253BC0 (need native async-compute recording), 000B4911/08BC0FF7 (console-encoded spans stay behind the cmd_recorders guard; an empty span is the outcome once emitters are lowered, since AnyPS5 emitters no longer advance the cursor).

## Integration lines (shared files; I made only the two `mod` lines needed to compile)
- sv-frame/src/lib.rs: `pub mod startup_sync_owner;` (done). arena-host/src/lib.rs: `mod startup_sync_owner;` with `#[path = "abi/startup_sync_owner_facade.rs"]` (done).
- attach_ps5_arena.py: `from installers.frame.attach_ps5_sync_primitives import EXPORTS as SYNC_PRIMS, install_sync_primitives`; append `+ SYNC_PRIMS` last in `names`; call `install_sync_primitives(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)` **after install_reader_deferred** (it byte-checks 00023127) and after install_frame_completion.
- Primary submit (startup_frame_output.rs ~463, after `submit_engine_lane` returns Ok): call `crate::startup_sync_owner::skylinevice_sync_primary_submitted(image)`; on the abort path `sv_frame::startup_sync_owner::on_primary_aborted()`. Without it label entries stay unbound (never written, never early).
- Merge conflict note: p7/p8 may also record into the same recording; none of my code touches their files.

## Parent must run (not run by me)
```
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=D:/SkylineVice/target/wk-r21-p9 cargo test --locked --release -p sv-frame startup_sync_owner -- --test-threads=1
CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=D:/SkylineVice/target/wk-r21-p9 cargo test --locked --release -p sv-frame startup_frame_completion -- --test-threads=1   # vulkan_timeline_ledger uses the edited bounded wait (needs the RTX)
py -3.12 -I tools/title-startup/tests/frame/test_ps5_sync_primitives.py
```
The sync_owner tests are pure CPU (no Vulkan, no window); vulkan_timeline_ledger is the GPU one.

## Not done / next cut
- No Vulkan test of `BarrierPlan::record` or of label retire against a real timeline (would need GPU).
- Lock audit: STATE (sync owner) and LEDGER are never held together except `pump_labels` (STATE -> ledger via query_completion); nothing takes ledger -> STATE. Wait holds neither during vkWaitSemaphores.
- Off-thread contexts (job workers run 000227E0 on their own DCBs) have no native recording: they stop at focus (message names site). Next cut: per-context SyncLog replayed by p8's typed recorder at submit.
- Host-signalled timeline waits for CPU/async-compute labels (log showed WAIT_REG_MEM func 5 on 0x1160/0x1161).
- Labels are written at submission completion, later than the stock EOP position; safe for GPU waits (lowered statically), could stall a CPU spinner that expects a mid-frame label.
- Frame-end empty-span arm: stamp issue for lane 0 when the engine span is empty stays with the existing native frame submit (`submit_engine_lane`).
