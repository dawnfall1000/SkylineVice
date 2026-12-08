# Pinned app settings continuation

Normal PS5 retail startup returned from the original app +B8 at ELF 0x06F64C50. The worker then reached and executed the deliberate UD2 at ELF 0x0318C899 (PE RVA 0x0319C899), before the call into frame setup. No command buffer was begun or submitted by this stage. [Full normal CDB trace](../../target/ps5-native-app-settings-final.log)

## Live behavior

- The guarded holder supplied app 0x10040A8010. Vtable ELF 0x0A3D8378 resolves +B8 to 0x06F77990, +D0 to 0x000012D0 and +0x50 to 0x01D2B6B0. The earlier EDX=1 shared updater and its original color helper remain stock for return site 0x03F72D3C. The late EDX=0 updater authenticates return site 0x06F7818D.
- The existing SDL video thread queried the display of its actual window. The window pixel size, current display mode and Vulkan output each measured 3840×2160. SDL display 3 reported 143.990 Hz. The retained title nominal setting was 60 and the original app pacing input was 30, producing 0x8235 microseconds. The bridge admitted only the unchanged native mapping for copied and live adapter/mode 0/0, using the initialized renderer path. The Vulkan output was RGBA8 UNORM with SRGB_NONLINEAR and FIFO. The existing output and Vulkan device stayed in use.
- Flags 0x297 survived the primary extent cut and the original branch remained in control. The original settings copy received both effective extent pairs and original EDX=0. The secondary pair and flag were zero. Each ratio pair used the title's 96.0f axis fallback because the validated SDL mode has no equivalent physical-axis values. Both original ratio results were 0x3FE38E39. The original extent comparisons/stores and resize notification branch remain installed. The unchanged extent kept that branch cold.
- The original listener traversal dispatched the four real nodes in order through ELF 0x02BADFA1. The first three reached 0x02BAE030 with old/new +0x3E4 both 1, taking the stock early exit. The fourth reached 0x02BADDE0 with receiver +8 zero, taking its immediate return. The native guard checks the rebased list header, complete links, exact receivers, target encodings and those branch conditions before tail-jumping to the stock traversal with all three original SysV arguments. [Original branch inputs](../../target/ps5-app-listener-values.log)
- The stock color consumer used the validated SDR output with request zero and unchanged enable zero. The resulting title format was 0x1C and selector 2. At the late suffix, app +0xC68 was 2 and process status 0x0B3D212C was already 0x20, so the lazy initializer call was cold. The alternate branch at the following scalar helper was cold with byte 0x0D0B5190 zero. The preserved app cleanup at ELF 0x06F7819A and original return both executed.
- At the frame stop, RDI was the published outer owner 0x10041DDA50. Mode and secondary were zero. The independent capture confirmed cold guest renderer TLS and zero frame publication/epoch/index. The scheduler-enable byte ELF 0x0AF08870 was 1, once byte 0x0AFA9500 was 1 and cleanup root 0x0AF8D9F8 was zero. That enabled path still requires its verified native owner and a live recording before continuing into frame setup. [Independent frame input](../../target/ps5-native-first-frame-input-coordinator.log) · [Scheduler inputs](../../target/ps5-native-first-frame-scheduler-coordinator.log)

## Binary cuts and refusals

The stock image is pinned to AnyPS5 184c5100c16702818cf09639a47ff1b17024943a. The ELF and stock PE hashes and original instruction windows are in the producer report. The staged PE SHA-256 is fe2d60e020854b39f445af292ca7755d677610f49272afdb79d509504accef08 and the staged DLL SHA-256 is 2b52be8ce96c3c776513ab9d1c13467c1ccc69344864dfa8b5be8957c3fb8cf3. [Original anchors](ps5-native-app-startup-settings.md) · [Byte and trace audit](../../target/ps5-verify-app-settings-runtime.py)

| Original ELF site | Staged route (PE RVA) |
|---|---|
| 0x06F64C3C | Guarded original +B8 dispatch via 0x0854F9D8 |
| 0x06F780E3..0x06F780FB | Extent bridge 0x03960628 preserves flags and stack alignment, writes [RBP-0xC8], rejoins 0x06F880FC |
| 0x06F78153/60 and 0x03F73DF6/E03 | Axis thunks 0x06557408/0C return scalar bits in XMM0 to stock division and stores |
| 0x03F73CF2 | Listener check 0x03960658 restores RDI/RSI/RDX before stock traversal |
| 0x03F73CF7 | Mode check 0x06557470 rejoins 0x03F83DB4 on late success, preserving saved app RBX and the early route |
| 0x03F7126C | Predicate bridge 0x01BD4DF0 preserves the original late SDR consumer and early stock predicate |
| 0x0318C899 | Original frame call held at 0x0319C899 |

Each debugger-only negative started the same pinned image, changed one normal-path value and reached the generated int 41h before B8 returned.

| Input change | Trap PE RVA | Receipt |
|---|---|---|
| Secondary enable 0→1 before extent | 0x03960650 | [Secondary refusal](../../target/ps5-app-settings-bad-secondary.log) |
| Listener new settings +0x3E4 1→2 | 0x0396069B | [Listener refusal](../../target/ps5-app-settings-bad-listener.log) |
| Late copied mode 0→1 after listeners | 0x065574B6 | [Mode refusal](../../target/ps5-app-settings-bad-mode.log) |
| Color request 0→1 before policy | 0x01BD4E3E | [HDR refusal](../../target/ps5-app-settings-bad-color.log) |

## Reproduce

From the repository root, with the local dump and pinned stage providers:

~~~powershell
$stage = (Resolve-Path target/ps5-boot-native-app-settings-final).Path
$cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe'
$normal = (Resolve-Path tools/boot/ps5-native.cdb).Path
$negative = Get-ChildItem target/ps5-app-settings-bad-*.cdb
Push-Location $stage
& $cdb -cf $normal .\retail.exe *> ../ps5-native-app-settings-final.log
foreach ($probe in $negative) {
    & $cdb -cf $probe.FullName .\retail.exe *> "../$($probe.BaseName).log"
}
Pop-Location
py -3.12 target/ps5-verify-app-settings-runtime.py
$manifest = 'crates/skylinevice-arena-host/Cargo.toml'
cargo test --locked --release --manifest-path $manifest --target-dir target/arena-host
cargo clippy --locked --release --all-targets --manifest-path $manifest --target-dir target/arena-host -- -D warnings
~~~

All 33 release tests, strict Clippy and the byte/trace audit passed. The staged executable and debugger artifacts stay under target with title content local. The original ELF addresses above are suitable for the coordinator's IDA handoff.

