# Pinned title sampled defaults and auxiliary attachments

Normal pinned retail startup executed all 21 sampled default constructors through their native Vulkan replacements. Each title call supplied its original descriptor and source bytes, then published a distinct sampled view after its transfer fence. Between the two sampled groups, the same renderer device created the original logical 1×1 auxiliary color/depth pair at 8× MSAA. The run stopped before the first legacy descriptor-identity load at ELF `0x01BC4D9C` / PE RVA `0x01BD4D9C`. [Normal trace](../../target/ps5-native-default-aux-final.log)

## Title inputs and native publication

- The 21 sites still use the original CPU argument construction and their original return addresses. A shared SysV thunk forwards the original six arguments and the caller stack arguments. Native validation checks the current renderer worker, key and call order, exact 14-byte descriptor, original options, clear input, source length and every texel. The first call uses key `3EB2F795D1A81BC6`, 1×1 RGBA8 UNORM and four bytes of white. The R32 all-one payload at `0x01BC47A0` survives as bytes, preserving its NaN representation. [Retail call and output inventory](ps5-startup-default-textures.md)
- The first group creates 13 independent textures in original call order. The second group follows the attachment pair and creates two six-face cubes, two six-layer 2D arrays, two 12-face cube arrays, a two-layer 2D array, and a 256×1 1D RGBA8 sRGB image. The active renderer enables `imageCubeArray` only when queried support exists and passes the enabled state to the uploader. The two cube-array views each cover 12 layers. [Vulkan uploader and readback tests](ps5-native-default-texture-upload.md)
- Each call submits a real staged Vulkan transfer to the renderer's graphics queue. The uploader records image layout transitions and the copy, and retires staging only after the actual fence. The archive startup owner keeps the completed images and native views in title order under the renderer key. The 21 legacy backing stores are removed. Success and publication stay per-call because a later failure can occur after earlier defaults completed. No command submission is attributed to the auxiliary allocations themselves.
- The title's adapter selection is still index 0. The Vulkan device reported common color/depth sample counts 1/2/4/8 for RGBA8 UNORM color-attachment and D32 float depth-attachment usage. The port selects title mode 3 when both support 8× or mode 2 when both support 4×. Stock adapter source `0x0417BFD2` seeds `object+0x4CC=0xF` before the VideoOut probe, which statically predicts mode 3 for the ordinary stock entry. The normal native replay directly observed the Vulkan capability result and the stock downstream descriptor writes, with no synthetic guest capability object. [Attachment contract](ps5-startup-target-resources.md#auxiliary-pair)
- Color/depth inputs at ELF `0x01BC4897/48D6` retain their actual keys, descriptors, and white/positive-zero clear values. The native owner collects the two checked descriptions and publishes the pair only after both backing images and whole-subresource views exist. The bridge rejoins the original CPU code at `0x01BC493F`. At rejoin the four guest backing/view slots are still zero. The first application of the clear values belongs to a later verified title pass.

## Guards and failure receipts

Stock ELF and pinned PE matched at all 23 constructor call/store pairs. The staged audit also checks preserved CPU code between the replacements, the shared thunk and import, redirection to the native sample selector, skipped legacy view code, and the remaining consumers. The pinned AnyPS5 revision is `184c5100c16702818cf09639a47ff1b17024943a`. The final stage is `target/ps5-boot-native-default-aux-final`, PE SHA-256 `dd5020e52d09c73804e78c29e700914945495c94a266b388cb0686264202c422`. [Byte audit and receipt](../../target/ps5-native-default-aux-final-bytes.txt)

| Diagnostic | Observed outcome |
|---|---|
| First sampled format changed to sRGB | Original resource key with mismatched descriptor rejected before first upload. AL=0, staged `int 41h` at PE `0x06F7586F`. [Trace](../../target/ps5-native-defaults-bad-format-final.log) |
| Configured adapter changed to 1 after the first group | No native mapping for that title index. The capability result is zero and staged `int 41h` executes at PE `0x01BD47B6` before the pair. [Trace](../../target/ps5-native-defaults-bad-adapter-final.log) |
| Depth descriptor changed from mode 3 to mode 2 | All 13 prior sampled defaults complete. The inconsistent depth input returns AL=0 and reaches PE `0x06F7586F` before pair publication. [Trace](../../target/ps5-native-defaults-bad-depth-final.log) |
| First cube-array source texel changed at `0x01BC4C21` | First 17 sampled defaults and the pair are retained. The corrupt source rejects before the 18th sampled publication and reaches PE `0x06F7586F`. [Trace](../../target/ps5-native-defaults-bad-cube-source-final.log) |

The next operation at ELF `0x01BC4D9C` begins legacy publication of one borrowed 1D view and six shader-visible identities. It must take the retained completed textures from the native owner, followed by the independent CPU mipmap/recipe producers at `0x01BC4E56/4E5B`. Those calls, the next legacy effect use at `0x065473E5`, and the verified legacy bind and teardown paths are guarded. Native images must survive the final submitted consumer before a later owner may retire them. Render mode and secondary-control bytes were zero at the texture publication guard. Native frame begin, attachment clearing and presentation were beyond this run. [Default tail contract](ps5-startup-default-textures.md#backing-use-and-tail-state)

## Reproduce from the workspace

```powershell
$root = (Get-Location).Path
$stage = Join-Path $root 'target/ps5-boot-native-default-aux-recheck'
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
    foreach ($case in 'bad-format','bad-adapter','bad-depth','bad-cube-source') {
        & $cdb -cf "$root/target/ps5-defaults-$case.cdb" .\retail.exe *> "$case.log"
    }
} finally {
    Pop-Location
}
py -3.12 target/ps5-verify-default-aux-all.py "$stage/retail.exe" "$stage/normal.log"
```

The paired debugger scripts change values only in diagnostic processes. The final crate passed 33 release tests and strict Clippy. The live audit matched all 21 identities, shapes, format and texel bits to the original inventory and verified distinct fence-complete views in both groups. An opt-in RenderDoc replay of the final stage also saved the earlier title atlas transfer after its fence and reached the same default-view guard. [Capture replay](../../target/ps5-boot-native-default-aux-final/renderdoc-defaults.log)
