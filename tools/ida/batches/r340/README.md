# PS5 retail canonical IDA batch r340

The canonical post-reopen pin is `7428bfb4b99e081b7b44580f2e207d7eeb6d6a872edaf63ca19380e6b9e2cdcd`. The complete local receipt, applied/verified TSVs and the immutable run manifest are under `target/wk-ida-r340/` and `target/ida-queue-applied/r340/`.

1. Check canonical writer/sidecars; create and byte-compare the dated backup, then copy and byte-compare the private `target/wk-ida-r340/trial.i64`. Build the manifest with `python tools/ida/batches/r340/build_manifest.py` before archiving the queues. To replay this exact batch, use the archived manifest, not a rescan of the now-receipted worker directories.
2. Open the private backup copy with `idat -A -L<trial-log> -S<batch.py and trial> <trial.i64>`, then a fresh `idat -A` with `verify-trial`. `python tools/ida/batches/r340/publish_canonical.py` checks the writer, pins and rehearsal before applying and reopening canonical. Do not rerun it on the already-published database.
3. Run `export_with_undefined.py <stage-dir> <apply-result.json>` and `audit_prototypes.py <prototype-audit.json>` via `idat -A` on private, byte-compared post-verify copies. `publish_export.py` validates direct IDB-derived annotations before copying the export into the tracked tree. Commit just `_decomp-text/ps5-retail/`, with the pin in the message.
4. Run `refresh_pseudoc.py 8` and `refresh_pool.py` under the regular local Python interpreter. The former stages selected Hex-Rays files on private copies, leaving pooled query slots free; it can resume with the same shard count. The latter acquires each existing query-slot lock before refreshing its `.i64`.
5. `write_receipt.py` records verified outputs and archives the worker queues. Receipt counts are per distinct ELF VA unless stated otherwise.
