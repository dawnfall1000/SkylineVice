# Canonical IDA batch `live1names` (2026-12-15)

Pin-specific publication record. Do not rerun the publisher against the resulting database.

- **Source:** `docs/engine/boundary-coverage/live1-names.tsv`, 134 rows merged from the batch-live1 worker tables `docs/engine/boundary-coverage/names/{AD1,AD2,AD5,AI1,AI2,AL,AN,AP1,AP2,AP3,AR,AS2,P1,P2c,P3,U2,W0,X2,X3}*.tsv`.
  - The four `0BF0D454..460` duplicates from AP2 were dropped in favour of AD2.
  - Four names with IDA dummy prefixes (`byte_`, `qword_`, `xmmword_`, `ymmword_`) were rewritten as `<Role>_<VA>`.
- **Pins:**
  - pre `a67dc8c78d1facdd389de748613ff461c950eef59b806f7707e3750bf903e009` (r54wide post-verify);
  - post-apply `a0af6e8a…`;
  - **post-verify `cc64d0933a47b474fd19e49741c9c5c3aff7e4276cb281a6389350e2980756a8`**, the next batch's pin.
  - Backup: `C:/Users/n1ght/AppData/Local/Temp/SkylineVice-live1names/retail.i64.bak-20261215-pre-live1names`.
- **Verification:**
  - rehearsal on a private copy: 134/134 exact;
  - canonical reopen: 134/134 exact name / repeatable / regular comments (`verify.tsv`);
  - text export: 112 renames, 133 comments verified (`export-check.json`);
  - query pool: 8 slots refreshed to the pin (`pool-done.json`);
  - pseudo-C refresh: 2249 functions in scope (`target/ida-live1names/pseudo-run.log`).
- **Run in place:** the scripts were run from `target/ida-live1names/tooling/live1names_local/`, where `parents[4]` is the repository root. This copy is the record; the paths inside it assume that location.
