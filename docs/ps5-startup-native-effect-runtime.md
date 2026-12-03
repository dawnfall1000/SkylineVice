# Pinned FXDB semantic publication

The pinned title boot now publishes a native numeric semantic registry and retained metadata from the actual mounted mode-zero `sga_ps5_final_init.fxdb`. The catalog, original-size check, mounted read, and guest stream cleanup remain in order. The new stop is PE RVA `0x06F75801` in the buffered-read bridge whose original engine return site is ELF `0x085480CB`. The effect-ready byte at ELF `0x0E3F2030` is still zero.

## What the title executed

- The previous [catalog cut](ps5-startup-native-archive-runtime.md) supplies the retained full `0x1A433C`-byte member. No loose-file or raw archive offset participates in runtime.
- The new call validates the original seeds before replay. The class counters, primary and fallback numeric descriptors, primary and alternate rich descriptors, and name-pool cursor are all empty at this normal cut. The title's four limits are `0730/0370/0000/0198`. The original `im` lookup name is present and the prior resource is null. The bridge checks the actual native renderer key and the same startup worker that owns the catalog. Unknown warm seeds fail through the stock loader cleanup and false result.
- Replay processes 299 common rows, 179 materialized compute-extension rows, and each effect's primary and optional inline secondary in effect order. The observed effects have 557 primary rows and zero inline-secondary rows. Class 2 rows skip insertion. Classes 0, 1 and 3 preserve primary hits, allocate IDs as `(counter << 2) | selector` for misses, and apply original same-bank alias behavior. The off-path guest fallback bank remains empty. Registry construction happens before native publication.
- The registry retains one owned name per allocated ID, the first rich metadata owner and its nested source span, the minimum scalar and accumulated low-six flags, and the actual two kind-9 payloads `0x3AD1B717` and `0x3F75C28F` keyed to their nested rows. Stable raw source spans are relative to the retained member. Consumers that need the full rich builder's name interning, normalization or packed metadata layout still require their own native lowering. The witnessed member uses neither annotated rows nor named nested rows on the registration path.
- The normal replay published counters `[373,53,0,69]`, 495 names and rich owners, 260 merges and 261 first-owner nested rows. The mounted catalog resolves `im` to ordinal 1 and class-0 semantic `0x0465`. It also resolves the four future auxiliary references as `0x0469,0x0045,0x023C,0x0049`. These are native inputs owned by the active renderer key. The later stock `im` binding and auxiliary allocation have yet to run.

[Registration order, metadata and downstream inputs](ps5-native-effect-registry.md)

## Exact remaining gate

The first required program in the mounted catalog is family 0 ordinal 0, `VS_AIFPassthrough_d86640b1_Wrapped`, type 2, with a `0x168`-byte header and `0x150`-byte code span. Its original call enters the stage importer at ELF `0x085483E0`, then reaches the shader backing call at ELF `0x0850611E`. Native compilation and realization for this input remain unimplemented. The startup branch reaches a real UD2 before those operations even though its CPU semantic state is prepared. The original common and compute registration sites also trap on this native-owned path. There is no new graphics or compute submission.

The full `im` bind and recipes at ELF `0x065473D2`, the distinct cold aggregate backing at ELF `0x02522500`, and the four-semantic auxiliary resource producer at ELF `0x065473D7` remain beyond the stop. Shader result handling, usable native context bindings, and the aggregate backing must exist before that join. Later effect technique ordinals `90/91` are data from the catalog and still need their consuming path.

## Reproduce

Build and stage the same pinned PE and providers using the [staging procedure](ps5-startup-fxdb-runtime.md) with the current attachment and CDB scripts. The final stage here is `target/ps5-boot-native-fxdb-semantic-final`. Its PE SHA-256 is `cb2333b497be2ccf269b3a4c51cd4599d8717bfe332d3a5970906b3a3b705cab`. Use the source and build flags below from the repository root.

```powershell
py -3.12 -m py_compile tools/title-startup/installers/abi/attach_ps5_arena.py
cargo fmt --manifest-path crates/skylinevice-arena-host/Cargo.toml -- --check
cargo test --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --target-dir target/arena-host
cargo clippy --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --all-targets --target-dir target/arena-host -- -D warnings
$normal = (Resolve-Path tools/title-startup/ps5-native.cdb).Path
$bad = Join-Path (Get-Location) 'target/ps5-native-fxdb-semantic-noncold.cdb'
(Get-Content $normal -Raw).Replace(
    'ENGINE_EFFECT_SEMANTIC_SEEDS;dw retail+0xe3a2ae0 L4;',
    'INJECT_NONCOLD_SEMANTIC_SEED;ew retail+0xe3a2ae0 1; .echo ENGINE_EFFECT_SEMANTIC_SEEDS;dw retail+0xe3a2ae0 L4;'
) | Set-Content -Encoding ascii $bad
$cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe'
Push-Location target/ps5-boot-native-fxdb-semantic-final
& $cdb -cf $normal .\retail.exe *> ../ps5-native-fxdb-semantic-final-normal.log
& $cdb -cf $bad .\retail.exe *> ../ps5-native-fxdb-semantic-noncold.log
Pop-Location
```

In the normal log, look for `ENGINE_EFFECT_SEMANTIC_RESULT` with AL=1 and `ENGINE_EFFECT_FIRST_NATIVE_STAGE_STOP` with ready zero and a real illegal instruction at PE `0x06F75801`. In the negative log the debugger changes one original class counter immediately before the semantic call at PE `0x06F757DF`. The bridge returns AL=0, takes the original stream cleanup and false loader result, and reaches stock `int 0x41` at PE `0x0655739D` with ready still zero. The normal stage stop and native publication are absent on that negative path.

The staged decoder in `target/ps5-verify-effect-semantics.py` compares original ELF and pinned PE hooks and checks the new import, both stock-failure transfers, original close and allocator-buffer destructor, and resident guards. All 28 arena-host release tests and strict Clippy passed.
