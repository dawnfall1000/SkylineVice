# Pinned FXDB CPU interfaces and cold im startup

Normal pinned retail startup opened `platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb`, read all `0x1A433C` bytes through the mounted device, and published native CPU interfaces for 22 effects, 941 stage identities and 1,253 linked passes. The original FXDB-ready byte went from zero to one only after that publication. The title then reached the native cold `im` producer and the original auxiliary initialization prefix. The run stopped at the first default sampled texture constructor, ELF `0x01BC4461` / PE RVA `0x01BD4461`. [Normal trace](../../target/ps5-native-fxdb-ready-im-final.log)

## Publications and ownership

- The native effect owner retains the mounted member, validated stage reflection and source spans, local stage selectors, per-pass interface links and side-record identities. Ordered semantic replay and complete CPU interface construction succeed together before either is published. The original stream close, scratch destructor, cookie check, AL test and ready store remain in order. Unsupported side references preserve the original false-result path to ELF `0x0654739D`. Vulkan shader modules, pass-side payload interpretation and GPU pipeline lowering remain guarded. [FXDB contract](ps5-fxdb-stage-readiness.md)
- The same renderer key resolves effect ordinal 1 and semantic `0x0465`. The current path proves a null optional image binding and cold guest resource fields. It retains native `default_pos_cpv` and `default_pos_cpv_tex` identities at technique/pass pairs `90/91` and `91/92`, each with validated vertex and fragment interfaces. The recipe cache interns ten keys into nine identities in startup order, with slots `[0,1,2,3,4,5,6,0,7,8]`. [Semantic and recipe producers](ps5-native-effect-registry.md)
- The process startup owner keeps the real Vulkan buffer on the active renderer device. Its immutable logical position stream contains seven 8-byte records at offset zero, as `R32G32_SFLOAT`, associated with recipe `0x00000800`. This is a host-initialized GPU-readable buffer. Future recording must retain its owner through the consuming GPU submission's completion. The guest im and aggregate fields stay cold. The legacy bind, draw and teardown paths are terminal guards. [Writer probe and Vulkan readback](ps5-native-im-resources.md)
- The unchanged auxiliary call at ELF `0x065473D7` enters the stock frame prologue, then resolves the four semantic identities into the native owner. The observed values were `0469,0045,023C,0049`. The bridge restores the original cookie slot and EBX zero before the unmodified CPU parameter preparation. Neither auxiliary attachment was allocated.

## Exact next producer

At ELF `0x01BC4461 → 0x01BC7E10`, normal startup provided key `3EB2F795D1A81BC6`, a 14-byte descriptor `01 00 01 00 01 00 01 1c ff 00 01 00 00 00`, EDX=0, ECX=2 and R9D=8. R8 pointed to a source pointer and a four-byte count. The source bytes were `ff ff ff ff`, for a 1×1 RGBA8 UNORM sampled default. The original publication of its texture owner at `0x01BC4487` feeds the later warm im binding.

The sequence has thirteen sampled default constructor calls from `0x01BC4461` through `0x01BC47A0`, followed by capability work. The separate auxiliary color/depth calls are at `0x01BC4897` and `0x01BC48D6`. The next cut needs native default images with authentic descriptors, source bytes, ordering and publication lifetime. The legacy pointer lookup at ELF `0x065473E5` remains guarded after the auxiliary call. Both mode and secondary-control bytes were zero at the texture guard. Frame begin and mode/once arbitration were beyond the run. [Auxiliary attachment inputs](ps5-startup-target-resources.md)

## Pinned verification

The providers are from AnyPS5 revision `184c5100c16702818cf09639a47ff1b17024943a`. Stock PE SHA-256 is `f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4`. Final staged PE SHA-256 is `6f890ada1cbbd9ac05e918cf3a53c5034b43b973ce20e74c6d6f0c5ca3a20993`. The independent check compared sixteen stock ELF/PE windows, checked preserved bytes and resident UD2s, and decoded the staged imports, branch joins and failure instructions. The auxiliary replacement covers PE `[0x01BD4134,0x01BD4196)`. Original prologue `[0x01BD4120,0x01BD4134)` and CPU body `[0x01BD4196,0x01BD4461)` are hashed at attachment time and preserved verbatim. [Byte audit](../../target/ps5-native-fxdb-ready-im-bytes.txt)

| Replay | Result |
|---|---|
| Normal | CPU owner published, original ready store executed, im buffer and auxiliary semantic inputs published, real UD2 at PE `0x01BD4461`. [Trace](../../target/ps5-native-fxdb-ready-im-final.log) |
| Invalid pass side link | A debugger-only edit to mounted byte `+0x17D271` after read set the side link to `0xFE`. Catalog framing still passed. CPU readiness returned AL=0, ready stayed zero, and original `int 41h` executed at PE `0x0655739D`. [Trace](../../target/ps5-native-fxdb-bad-pass-final.log) |
| Warm im image | A debugger-only nonzero marker at PE data RVA `0x0E779EE8` was rejected before dereference, allocation, or entry into the auxiliary call. Ready already represented the successfully published CPU catalog. The im bridge returned AL=0 and executed its staged `int 41h` at PE `0x06F75831`. [Trace](../../target/ps5-native-fxdb-warm-im-final.log) |
| Opt-in atlas capture | The final stage saved the RenderDoc capture after the real atlas fence, then reached the same texture guard. The capture records `vkCmdCopyBufferToImage`, `vkQueueSubmit` and `vkWaitForFences`. This is the earlier title-driven transfer. The new im/auxiliary stages issue no GPU commands. [Launch trace](../../target/ps5-boot-native-fxdb-ready-im-final/renderdoc-fxdb-ready.log) |

### Recheck from the workspace

```powershell
$root = (Get-Location).Path
$stage = Join-Path $root "target/ps5-boot-native-fxdb-ready-im-recheck"
$assets = (Resolve-Path target/ps5-boot-retired-aggregate).Path
New-Item -ItemType Directory -Path $stage | Out-Null
foreach ($dir in 'app0','libs') {
    New-Item -ItemType Junction -Path "$stage/$dir" -Target "$assets/$dir" | Out-Null
}
$manifest = 'crates/skylinevice-arena-host/Cargo.toml'
cargo test --locked --release --manifest-path $manifest --target-dir target/arena-host
cargo clippy --locked --release --all-targets --manifest-path $manifest --target-dir target/arena-host -- -D warnings
cargo build --locked --release --manifest-path $manifest --target-dir target/arena-host
Copy-Item target/arena-host/release/skylinevice_arena.dll $stage
py -3.12 tools/title-startup/installers/abi/attach_ps5_arena.py target/ps5-boot-current/retail.exe "$stage/retail.exe"
py -3.12 tools/census/generate_ps5_cdb_guards.py target/ps5-boot-current/retail.exe "$stage/ps5-boundary-guards.cdb"
py -3.12 target/ps5-verify-fxdb-im-runtime.py "$stage/retail.exe"

$script = "$root/tools/boot/ps5-native.cdb"
$cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe'
$negative = (Get-Content $script -Raw).Replace('sxe -c ".echo ILLEGAL_INSTRUCTION_STOP', 'sxd -c2 ".echo TITLE_ASSERT_EXECUTED;r rip;u @rip L1;q" av' + [Environment]::NewLine + 'sxe -c ".echo ILLEGAL_INSTRUCTION_STOP')
$negative.Replace('.echo ENGINE_EFFECT_DATABASE_BUFFERED;', '.echo INJECT_BAD_IM_PASS_SIDE_RECORD;eb poi(@r15+10)+17d271 fe;.echo ENGINE_EFFECT_DATABASE_BUFFERED;') | Set-Content "$stage/bad-pass.cdb"
$negative.Replace('.echo ENGINE_IM_STARTUP;', '.echo INJECT_WARM_IM_BINDING;eq retail+0xe779ee8 1;.echo ENGINE_IM_STARTUP;') | Set-Content "$stage/warm-im.cdb"

Push-Location $stage
try {
    & $cdb -cf $script .\retail.exe *> normal.log
    & $cdb -cf bad-pass.cdb .\retail.exe *> bad-pass.log
    & $cdb -cf warm-im.cdb .\retail.exe *> warm-im.log
} finally {
    Pop-Location
}
```

The final crate passed 30 release tests, including the Vulkan position-buffer readback, and strict Clippy. To rerun the opt-in capture, use the same staged image with a fresh template and the launcher in the atlas report. [Capture commands](ps5-vulkan-atlas-capture.md#reproduce-locally)
