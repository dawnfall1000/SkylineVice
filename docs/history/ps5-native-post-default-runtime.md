# Pinned post-default owner and outer return

Pinned retail startup reached the worker's app-settings dispatch at ELF `0x06F64C3C` / PE RVA `0x06F74C3C` after creating the native post-default roots, executing the original CPU table initialization, and returning through both original cookie checks. The outer owner ran its verified virtual callback and published the actual result of its 8-byte allocation before the worker guard. [Normal replay](../../target/ps5-native-post-default-roots-final.log)

## What ran in title order

- The original call at `0x065474D1` enters `0x03950510`. The bridge preserves the stock prologue, six `memset` calls and two overlapping zero writes. Only the four guest callback stores are suppressed. At the first root check, native validation proves the cleared CPU spans, three empty guest roots, four empty callback slots, four null weak slots and the observed cold title TLS values. The native renderer generation and its published early `im` are required. [Original table and callback contract](ps5-post-defaults-worker-rejoin.md#early-im-and-the-next-owner)
- The native renderer allocates six independent host-visible Vulkan backings in one retained owner. Each root has two slots with byte ranges `0x800`, `0x140` and `0x21C` respectively. The second root initializes both slots from the verified all-zero `0x140`-byte source. First and third return no binding before their selected slot receives its real CPU payload. The readback harness checked the two distinct zeroed slots and exact patterned writes to the other roots on the RTX 5080. Live creation and host initialization issue no GPU commands. Future bindings must carry the owner through completion, and serial parity alone cannot authorize reuse. [Native allocation and Vulkan readback](ps5-native-post-default-roots.md)
- The run rejoins stock top-level CPU transforms at `0x039506D3` and executes the original `0x03950952 → 0x03954E50` call on the guarded cold route. Its return records the initialized table at ELF `0x0C036A00`. The existing pinned Windows TLS detours remain intact. The native context retains dirty binding defaults for its own renderer generation while the four old callback pointers and the guest roots stay zero.
- The final bridge uses the merged rich metadata for class 3 key `0x0AFC9DFB`. Its packed size is `0x10`, giving one reflected vec4. A hardware write watchpoint observed the native store of 1 at the original count destination, ELF `0x0AB1FA00` / PE RVA `0x0AB2FA00`, even though the cold seed is also 1. [Count store replay](../../target/ps5-native-post-default-count-write-final.log)
- Both bridges returned AL=1. The original owner RET at `0x0395098B` reached the caller's cookie at `0x065474D6`, then the original RET at `0x065474FB` reached the outer dispatch at `0x084E4C97`. The actual receiver matched the published owner and the guarded +0x10 slot resolved to `0x03BF0220`. The stock callback requested 8 bytes, installed the stock vptr, and stored its nonnull result in `0x0E383C68`. The run observed the same pointer returned and published, and the original zeroed fields at owner `+0x18/+0x28/+0x22C`.

## Exact next cut

At `0x06F64C3C` the app receiver was live, with ELF vtable `0x0A3D8378` and +0xB8 resolving ELF `0x06F77990`. Render mode and secondary-control bytes were zero before that callback. The first unported inputs inside the callback are the native primary view extent at `0x06F780E3`, the conditional secondary extent at `0x06F780FE`, and the display-mode ratio input at `0x06F78153`. A later integration has to preserve the stock primary/secondary comparison, use the actual native output mode for the ratio and settings update, and validate any callbacks the update selects. These settings can change the values before frame begin. The pre-dispatch, first legacy primary read, first display-ratio call and first-frame ingress are guarded. [Settings input and mode contract](ps5-native-app-startup-settings.md)

The supplemental capture at that same guard verified current and requested adapter/mode ordinals `0/0`, primary dimensions 3840×2160, nominal refresh 60, disabled secondary output with zero dimensions, and a zero app color request byte at `+0xC34`. The two legacy output view banks were empty. The later app +0x50 virtual resolves ELF `0x01D2B6B0`. [App input capture](../../target/ps5-post-default-app-input-coordinator.log)

The verified legacy root update, callback registration/execution, alternate readers and release sites still trap. Their eventual typed consumers must use the true engine serial and real semantic bindings, and wait for submissions to retire before slot reuse. The post-default title replay reaches no frame recording or draw.

## Verification

Final stage `target/ps5-boot-native-post-default-roots-final` uses AnyPS5 `184c5100c16702818cf09639a47ff1b17024943a`. PE SHA-256 is `c4e0c529ecbf4b19f5b0c80689ad769a784a7f12200c79de16dd1d89c24ecb54`. The audit compares the two replaced windows against stock ELF and pinned PE, checks retained CPU writes and both epilogues, and verifies 18 later traps and 67 unchanged relinked FS detours with their return addresses. [Byte and trace audit](../../target/ps5-native-post-default-roots-final-bytes.txt)

| Replay | Confirmed behavior |
|---|---|
| Noncold weak slot at PE `0x0A3F9CC0` | AL=0, no native root owner, staged `int 41h` at PE `0x03960617`. [Trace](../../target/ps5-native-post-default-bad-weak-final.log) |
| Reflected-count seed changed at PE `0x0AB2FA00` | After the legitimate CPU table call, AL=0 before the reflected-count store or return. Staged `int 41h` at PE `0x03960968`. [Trace](../../target/ps5-native-post-default-bad-count-final.log) |
| Caller cookie changed after successful owner return | Original branch reaches PE `0x06557661` before the outer virtual callback. [Trace](../../target/ps5-native-post-default-bad-cookie-final.log) |
| Opt-in atlas capture | The atlas capture saves after its real fence and startup advances independently to the same worker guard. [Trace](../../target/ps5-boot-native-post-default-roots-final/renderdoc-post-default.log) |

### Recheck from the workspace

```powershell
$root = (Get-Location).Path
$stage = Join-Path $root 'target/ps5-boot-native-post-default-recheck'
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
    foreach ($case in 'bad-weak','bad-count','bad-cookie','count-write') {
        & $cdb -cf "$root/target/ps5-post-default-$case.cdb" .\retail.exe *> "$case.log"
    }
} finally {
    Pop-Location
}
py -3.12 target/ps5-verify-post-default-runtime.py "$stage/retail.exe" "$stage/normal.log"
```

All 33 release tests and strict Clippy passed. The separate Vulkan root readback uses the current production root module. Its workspace command is `cargo test --offline --locked --release --manifest-path target/post-default-roots-vulkan-coordinator/Cargo.toml --target-dir target/post-default-roots-vulkan-coordinator/build -- --nocapture`.
