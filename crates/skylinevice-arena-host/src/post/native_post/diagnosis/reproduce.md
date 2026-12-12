# Reproduce the static evidence (no GPU/title/tests)

For current ELF analysis, start with [Zword](../../../../../../docs/howto/zword.md). Resolve the containing entry before decompiling and verify the bytes at `062B3420`. The provider failure below is historical.

Run from this coherent private worktree. Outputs containing shader bytes remain under its ignored target directory. Do not copy .sga/.spv payloads into this diagnosis directory or reuse a shared build cache.

```bash
CARGO_TARGET_DIR="$PWD/target/analysis-build" cargo build -p sv-shader --features fxdb --bin lower_all
python crates/skylinevice-arena-host/src/post/native_post/diagnosis/extract_stages.py F:/GTAVIPS5/shaders.rpf target/post-diagnosis/in-complete
python crates/skylinevice-arena-host/src/post/native_post/diagnosis/fxdb_inventory.py F:/GTAVIPS5/shaders.rpf target/post-diagnosis/fxdb-selected.json --offset 0x40000 --length 0xe900dbf
python crates/skylinevice-arena-host/src/post/native_post/diagnosis/fxdb_inventory.py F:/GTAVIPS5/shaders.rpf target/post-diagnosis/fxdb-init.json --offset 0xe980000 --length 0x1a433c
target/analysis-build/debug/lower_all.exe --manifest target/post-diagnosis/in-complete/manifest.tsv --out target/post-diagnosis/lower-complete --report target/post-diagnosis/lower-complete-report.tsv --jobs 3 --spirv-val D:/VulkanSDK/1.4.363.1/Bin/spirv-val.exe --target-env vulkan1.3
python crates/skylinevice-arena-host/src/post/native_post/diagnosis/join_metadata.py --input target/post-diagnosis --out crates/skylinevice-arena-host/src/post/native_post/diagnosis/data
python crates/skylinevice-arena-host/src/post/native_post/diagnosis/spirv_accesses.py --spv target/post-diagnosis/lower-complete/spv --out crates/skylinevice-arena-host/src/post/native_post/diagnosis/data/spirv-accesses.tsv
python crates/skylinevice-arena-host/src/post/native_post/diagnosis/recover_elf.py --out crates/skylinevice-arena-host/src/post/native_post/diagnosis/data/elf
```

The archive/SDK locations are explicit local evidence inputs, not runtime hardcodes. For another authorized dump, supply its actual local archive and validate the metadata identities before using stage ordinals. The extract helper requires private output under this worktree's target. The original ELF default is D:/SkylineVice/_decomp/ps5-retail/eboot.elf.

`lower_all` returns process success when individual stages fail. The TSV is the result:522 stages attempted,341 lower+spirv-val passes,181 explicit failures. No `--interp`, no test executable and no GPU entry point was run. The SPIR-V access inventory has343 module variants because EntityMask PS399/400 also have paired-VS271 modules; this is not343 distinct successful mounted stages. Bindings/accesses must correspond to the actual paired selection, not an arbitrary module with a similar name.

`recover_elf` verifies31 complete whole-instruction ranges, records their original-byte SHA256, and preserves both indirect blur tables. CFG successors for indirect jumps remain labelledINDIRECT; the separately decoded tables close the raw0..4 dispatch. A linear instruction inventory by itself is not semantic closure or an installer byte window.

REA IDA could identify/open the original input, SHA2568864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a. Its procedure_pseudo_code operation failed with unreadable_output/malformed producer session data; read_bytes was unsupported by that provider. No unchanged retry or database mutation was used. Missing blur pseudo-C062B3420 was recovered from original-file Capstone instructions, not invented as a decompiler result.

Tracked artifacts include numeric metadata, accesses, original CPU disassembly/CFG and source identities. Local raw shader payloads, generated SPIR-V modules and full dump binaries are excluded. Authority/table/name queues are published for the parent writer; this task did not apply canonical IDA or shared-installer changes.
