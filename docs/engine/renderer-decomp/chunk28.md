# Chunk 28 — renderer static decompilation

## Context methods and resources

- The two 96-entry wrapper vtables (`0A3DC2C8` ACB, `0A3DC5E8` DCB) carry the context at wrapper `+8`; actual command buffers are context `+0x121B0` and `+0x12610`. Use the RELA-backed `target/rmap/cmdctx/vtables.tsv`; the private IDA qword dump does not materialize those relocations.
- User data writes are not just register emitters. They update a shadow, invalidate one tracked backing pair (or two for a pair starting at an odd slot), decrement ring-segment refs and queue the last ref for retirement. ACB shadow/tracker are `+0x1E248/+0x1E288`; DCB `+0x1E6A8/+0x1E6E8`. Current bind record is `ctx+0x10`, slot `record+0xF6`, shader mapping `record+0x108`. Keep logical constants and backing leases distinct. Guarded method-address references tie the ACB pair/indirect methods to reconstruction and row-pass builders, not to all virtual clients.
- `08535B30` combines a dynamic typed-view allocation/bind with command-span rollover. A nonzero request takes 16-byte-aligned space from the upper cursor and checks it against the command cursor plus reserved words; zero size clears the tracked binding if occupied. Keep the CPU writer and dirty/shadow semantics, replace storage/view and publication, not jump/NOP/conditional packet serialization. Only the four wrapper paths and two concrete non-wrapper direct callers were proved.
- `08535A00` and `08550420` are not interchangeable import adapters. DCB merges pending state, sets indirect base and emits an offset; ACB receives a buffer record plus byte offset, flushes conditional state and can trigger ticket/rollover handling. `01319F00` aggregates work for shadow, color-picker and indirect-draw families; `024A0420` is the scheduled work branch. Existing ACB raw-call patch does not prove typed indirect coverage.
- `08534F70` performs a toolkit triangle pass after deferred drain; patch symbol `ReaderDeferredClear` locates the native depth-clear reader window at `08535088`, distinct from the copy-region producer hook. `0026A900` exceeded the 30-site fanout limit (post, terrain, hair, lighting and reconstruction callers). Type 43 has its own registered callback at `06459850`; do not infer whole-phase coverage from a depth-clear or TXD reader intercept.

## RT

- `032325E0` calls `063F4480`, which reads the engine pending build list (16-byte entries; flag byte `+8` used for one selection) and assembles separate batches. It calls slot `+0x2E8` at `063F5873` and `063F58CC` with opposite final flag values; between them `063F5894` calls `+0x2F8` on the same wrapper. Vtable maps: ACB `0286E8C0`/`02B90360`; DCB `08553540`/`08553600`. `+0x2F0` is a different method. Preserve the staged CPU publication and consumers rather than interpreting PSR addresses as native geometry.
- The DCB build wrapper emits an event/acquire prefix only when `RetailFxdbExtendedStageGate == 1`. Its recorder uses BLAS/TLAS builders and dispatch chains; DCB header finalization separately decodes headers and selects IDs 509–513 in one path. ACB BLAS switches classic/Trinity and uses scratch `0E3BF160`; ten patched ACB event/acquire sites do not own any BLAS.
- `startup_rt_build_seam.rs` is an opt-in observer, not integrated build ownership. Reuse engine geometry/instance representation in `startup_rt_scene.rs`; the missing integration is one build/update/finalization owner with native AS scratch and producer-to-consumer dependencies. SR register helper `0853D5F0` is a binding step, not a dispatch; use existing SR lowering for proved variants only.

## Frame and worker

- `08536C80` groups 24-byte deferred records by the top two bits of their first word and emits the epoch release after processing; the empty list does not suppress release. `085526D0` has **both** a DCB epoch wait and a CPU aggregate-ticket event wait, then links the receipt. Keep these separate from recording-bank labels, which are 18 slots x 32 bytes per bank. ACB lazily reserves slots 2–17; DCB consumes a preassigned slot.
- `08BBCF30` is a worker entry selected by address, not a direct call from the selector. The worker starts from a 64-byte ordinal record (active flag `+0x38`), publishes owner and primary/alternate contexts in TLS, and clears primary after the job. Keep stock scheduling and receipt handling; separate native submission from console span patching. Attach/detach and submit/completion patches are staged but do not cover every EOP path.

## Open

- Recover the remaining virtual callers and labelled completion consumers, the complete transient-view parameter contract and Type 43 target variants.
- Recover live engine geometry/instance layout and ordering across the AS build/header/refit sequence; the large PSR Hex-Rays bodies warn about local-variable allocation, so packed record ABI is not asserted.
- Static only; no runtime branch, test, title, cargo or canonical IDA edits. Coverage means presence in `cutcensus.tsv`, not execution or native claim.
