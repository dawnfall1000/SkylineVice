# Independent CPU review receipt

Author family: Codex. Reviewer: Reviewer-Claude (read-only, no execution).

Initial review approved source-normalized kernel equivalence, all input/output
bounds, SysV ABI, native feature set, static Windows fixed-stack unwind and N1
field decoding. It found an inverted CMOV interpretation in newly added exceptional
bin handling. Corrected to source C62F7637/763A: inclusive end=max(far,lo), no refusal.
The early near>max(far,0) gate remains before final clamps. Updated fixtures retain
safe source NaN behavior, not a speculative invalid-range error.

Medium refinements applied: one immutable retained resource2 scene snapshot per
batch; equal BE77800 copies; same camera/env check also at prepare; private ABI
without undefined diagnostic extern; in-record frame index bounds; final assembly
.text section. Added actual original CPU helper adapters from completed input ABI.

Second targeted review approved all final deltas with no blocking findings:
bin scalar/CMOV/masked inclusive range matches attached assembly; per-batch scene
provenance and domain checks correct; retained helper ABI/source-pointer/a2/angle
transport correct and non-Send. Minor notes only: depth_bin convenience helper is
not production's early-gated range API (documented); negative bank diagnostic can
show its unsigned representation; empty batches need not capture unused scenes.

No numerical equivalence test, original helper, GPU or title was executed by either
review. Full integrated review/actual parent tests remain in the precreated graph.
