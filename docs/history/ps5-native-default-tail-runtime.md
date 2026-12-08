# Pinned default-resource return and early im

Pinned retail startup retained all 21 completed native default textures and the 8× auxiliary pair, published their typed default-tail bindings, and returned through the original resource initializer epilogue. The caller then published early `im` on the same renderer owner and reached the guard before the callback and rotating-buffer initializer at ELF `0x065474D1` / PE RVA `0x065574D1`. [Normal trace](../../target/ps5-native-default-tail-final.log)

## Live publications

- At ELF `0x01BC4D9C` the bridge resolves each required source against the existing completed texture owner. It validates backing identity, shape, format and a live native sampled view. The seven stable view slots in original publication order are `[20,0,1,2,4,14,11]`, scoped to the current renderer generation. The guest backing, borrowed pointer and PS5 descriptor-index fields remain unpublished. [Texture ownership](ps5-native-default-textures-runtime.md) · [Alias inventory](ps5-native-default-tail.md#integration-boundary)
- The mounted `im` owner supplies mipmap passes `57/58`, semantic IDs `0481/0485/003D`, and the verified optional float4 parameter row at offset 0 in a `0x60`-byte block. The resource tail registers five vertex recipes and one typed color state in original order. Native vertex slots `[5,0,9,7,10]` reuse three prior keys by content and append two. The retained color recipe is matched by its full 68-byte key under the renderer state owner. [Recipe and metadata evidence](ps5-native-default-tail.md#vertex-and-color-registration)
- The first bridge rejoins the original cookie load and comparison at ELF `0x01BC4E60`, restores the original saved registers, and returns at `0x01BC4E81` to `0x065473DC`. The early `im` bridge at `0x065473E5` then verifies that its effect and pass IDs match the pre-existing live owner, and that the native view and recipe identities are available. It publishes techniques `90/91` with passes `91/92` and semantic IDs `04CD,0248,0240,046D,0471,0475,0479`. Both native stages returned AL=1 in ordinary startup.

These are CPU bindings and cache entries. Legacy view/index readers, mipmap and rectangle shader consumers, and texture teardown remain trapped at verified byte anchors. The runtime stopped before any of these consumers used the new state. The startup still performs the preceding real atlas and default texture transfers.

## Next owner

At the call `0x065474D1 → 0x03950510`, the four callback pointers and three guest roots were zero, and the mode and secondary-control bytes were zero. A supplemental replay verified the weak slot at ELF `0x0A3E9D68` is null, the reflected count seed at ELF `0x0AB1FA00` (PE RVA `0x0AB2FA00`) equals 1, and all 320 initializer bytes at ELF `0x0C036834` are zero. [Roots predecessor capture](../../target/ps5-default-tail-roots-coordinator.log)

The original callback/CPU memset prefix stays behind the call guard. Its callback stores at `0x03950542/50/5E/6A` expose readers before the three roots would be created. For example, the installation path at `0x08BBD2A0/2C8` publishes context callbacks and `0x0654B53A` reads the first root through `0x0C036980`. The root constructors at `0x03950629/68C/6CE` use count/stride `1×0x800,1×0x140,3×0xB4` and two independent backings per root. Only the middle producer has source bytes. The next cut needs the roots, the native callback/context dependencies at `0x03950952`, and the class-3 lookup at `0x03950961` before the outer cookie return at `0x065474D6`. The title has yet to reach the worker's later app settings callback or begin a frame.

## Pinned byte and failure verification

The final stage is `target/ps5-boot-native-default-tail-final`, from AnyPS5 `184c5100c16702818cf09639a47ff1b17024943a`. Its PE SHA-256 is `8eba62903426271bc99d5fb20adb5c0d9d862ed8816932c0850082bf86e71f23`. The replacement windows `[01BD4D9C,01BD4E60)` and `[065573E5,065574D1)` are hashed against the original. The audit compares both stock ELF/PE windows, preserved epilogues and caller code, native imports, both failure instructions, the previous texture startup sequence, and thirteen exact guard anchors. [Byte audit](../../target/ps5-native-default-tail-final-bytes.txt)

| Replay | Observed outcome |
|---|---|
| Noncold white view identity at PE data RVA `0x0E3E1CB8` | AL=0, no native default-tail publication, staged `int 41h` at PE `0x01BD4DAD`. [Trace](../../target/ps5-native-default-tail-bad-view-final.log) |
| Noncold early `im` guest owner at PE data RVA `0x0E7CB868` | The default tail returned normally first. Early `im` returns AL=0 before publication and staged `int 41h` executes at PE `0x065573F6`. [Trace](../../target/ps5-native-default-tail-bad-im-final.log) |
| Saved resource-initializer cookie made different | The stock mismatch branch reaches PE `0x01BD4E82` before the original RET or caller publication. [Trace](../../target/ps5-native-default-tail-bad-cookie-final.log) |

## Recheck from the workspace

```powershell
$root = (Get-Location).Path
$stage = Join-Path $root 'target/ps5-boot-native-default-tail-recheck'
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

$script = "$root/tools/boot/ps5-native.cdb"
$cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe'
Push-Location $stage
try {
    & $cdb -cf $script .\retail.exe *> normal.log
    foreach ($case in 'bad-view','bad-im','bad-cookie') {
        & $cdb -cf "$root/target/ps5-default-tail-$case.cdb" .\retail.exe *> "$case.log"
    }
} finally {
    Pop-Location
}
py -3.12 target/ps5-verify-default-tail-runtime.py "$stage/retail.exe" "$stage/normal.log"
```

All 33 release tests and strict Clippy passed. An opt-in RenderDoc boot independently rechecked the atlas capture hook and reached the same roots call guard after early `im`. [Atlas capture replay](../../target/ps5-boot-native-default-tail-final/renderdoc-tail.log)
