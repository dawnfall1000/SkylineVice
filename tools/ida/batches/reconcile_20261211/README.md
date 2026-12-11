# Canonical metadata reconciliation — 2026-12-11

Task `t_772cce38` is the designated canonical writer. This batch is a **published, pin-specific** workflow; do not run its publisher on the resulting database again.

- Pre-state (r340): `7428bfb4b99e081b7b44580f2e207d7eeb6d6a872edaf63ca19380e6b9e2cdcd`.
- Original retail 1.0 ELF: `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`.
- Canonical post-reopen pin: `e19c447ab8eb8236fcfde1baf0ef00ab04c08a0e9a003ba86f37dd6c8223feb7`.
- Recoverable original: `_decomp/ps5-retail/retail.i64.bak-20261211-pre-reconcile_20261211`.
- [Reconciliation matrix and immutable source snapshots](../../../../docs/engine/metadata-reconciliation-2026-12-11/README.md).

The local run directory is `target/metadata-reconciliation-t_772cce38/`. The tracked manifest/results preserve source hashes, ELF PT_LOAD offsets, original-byte proofs and exact name/comment comparisons. No types, function definitions, relocations or runtime functionality are introduced.

## Executed workflow

1. Inventory source blobs from pinned refs; include the five newly integrated source-embedded evidence queues. `build_manifest.py` freezes snapshots, excludes wrong-build/historical/superseded requests and preserves full provenance. Reviewing explicit roles is separate from verifying bytes; unknown semantics remain qualified in comments.
2. Hash-verify a canonical backup and private `trial.i64`. Run `batch.py trial`, then fresh `batch.py verify-trial`. The batch preserves meaningful names, does not create functions or split analyst items, and checks exact comment round trips.
3. `publish_canonical.py` acquires the writer lock, checks processes/sidecars and the pre-pin, compares pre-state/results to rehearsal, saves canonical and reopens it for exact verification. Packed hashes can change during save/reopen; only `post_verify` is authoritative.
4. On byte-verified private copies, run `export_with_undefined.py <stage> <apply-result.json>` and `audit_prototypes.py <audit.json>`; `publish_export.py` compares changed rows to direct database results before publishing. The wrapper includes r340's old undefined heads as well as this batch's heads. A separate preservation check verifies all old export keys, comment prefixes and unchanged types/prototypes.
5. `refresh_pseudoc.py 4` stages the selected function/reference/header scope on four private copies. Preserve originals first. If an invocation is interrupted, prove its processes have exited and quarantine its private sidecars before resuming; never delete active IDA state or shared outputs. A full-corpus old-name dependency census identifies supplemental refreshes beyond IDA xrefs.
   For the two actual timeout cases, `restore_retained_bodies.py` retains authentic prior bodies with verified lexer-based identifier-only rebinding, marked NOT fresh decompilations; `verify_receipt.py` checks the final published output hashes.
6. `refresh_pool.py` acquires each query-slot lock and atomically replaces/verifies its packed database. Recoverable orphan sidecars in slots 0/1 were quarantined only after checking no IDA process held a slot; the recovery receipt retains hashes and paths.

IDA invocation form: `idat -A -L<log> -S"<batch.py> <mode>" <db.i64>`. Never use `-c`, and never kill IDA by image name. Full logs and interrupted-run originals remain in the task run directory; final scoped verification artifacts are tracked with the report.
