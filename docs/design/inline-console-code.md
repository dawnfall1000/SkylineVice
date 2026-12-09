# Inlined console code: decision (2026-12-09)

## Problem

The title's compiler inlined three pieces of console command encoding into hundreds of engine
functions: the command-segment rollover (about 130 copies), the state flush before a draw or dispatch
(clones of `000AF2A0` / `002E08E0`), and the transient constant-record publish (`000B4DF0` / `00090520`
bodies). They write through the per-thread console context (`[fs:0]-0x28`, null on this build) and call
AGC imports. A shared owner at the out-of-line primitive does not cover the inlined copies:
`RunRetailRegularPostAdmissionOwner 000B55E0` calls none of the three primitives and still contains
26 context stores, three rollover copies and about 24 import call sites
(`docs/engine/ps5-vehicle-2lyr-compute-c25.md`).

## Options

- **A. A CPU-shaped console context.** Give each thread a dummy context and no-op imports so every
  inlined copy runs stock and writes command words nobody reads.
- **B. Cut at engine meaning.** Replace each inlined copy with a jump to the one native owner of that
  primitive.

## Decision: B

A keeps the console command encoder running on every draw and dispatch. That is the CPU work this port
exists to remove, and it would have to be kept consistent with a native recording made beside it. It is
also the one thing the project rules exclude: console command buffers are replaced at their producers,
not ported or emulated.

B is done once per primitive, not once per function:

1. **Signature scan.** Each inlined copy has a recognisable shape (its import-call cluster and context
   offsets). A scanner in the installer finds every copy, its entry and exit and the registers that hold
   the engine arguments there, and checks the bytes. Copies it cannot match exactly are listed, not
   guessed.
2. **One owner per primitive.** Every matched copy jumps to the same native owner that already serves
   (or will serve) the out-of-line function: rollover becomes nothing (native recording has no
   segments), the state flush becomes the native bind resolve, the dispatch or draw is recorded natively,
   the constant publish records the bytes for the slot.
3. **CPU state stock expects stays stock.** Dirty masks, shadow tables and slot-valid words that later
   stock code reads are still written, by the owner, exactly as the inlined copy would have.

Per-function thunks over a whole arm (one thunk for `b5b30..b7645`) are not the plan: that is the
per-callsite pattern the cut rework removed.

## Order of work

1. `RecordResourceAccessBookkeeping 0023F890` gets a shared owner (the engine's own statement of which
   resource a pass reads or writes: the source for native barriers). About 45 context-interface slots and
   14 sites in `000B55E0` end there.
2. Producers still cut by old dedicated owners store real engine objects (first: the eight
   `startup_row180_ph_g5` producer cuts in front of `064D2A90`).
3. Scanner and owner for the rollover copies (largest family, no engine meaning).
4. Scanner and owner for the flush-and-dispatch copies; the `00920B80` dispatch owner admits by engine
   arguments, never by caller.
5. Constant-record publish owner (`000B4DF0`, `00090520` and inlined bodies).
6. Delete the dedicated owners these make redundant (`startup_c25_post_admission.rs` first).
