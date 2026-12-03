# Pinned PS5 font publication and renderer initializer return

Normal title startup completes the Vulkan atlas fence, finishes the original CPU font parser, publishes the native font, releases the temporary DDS wrapper with the stock destructor, and returns through the original renderer initializer cookie check. The next actual stop is ELF `0x084E4C92` (PE RVA `0x084F4C92`), at the caller's first instruction after the return. The atlas upload is a transfer. Draw, dispatch, frame recording, and sampled use remain downstream.

## Font owner and lifetime

- The upload fence publishes the existing native atlas and records the CPU font allocation and DDS wrapper identities for that renderer worker. The original constructor runs from `0x032FEF35` with its real glyph and kerning parsing, allocations, and parser failure flows. The small replacement at `0x032FEF4D` clears the CPU object's retired texture field and restores both overwritten arithmetic instructions. The selected native atlas stays in the renderer's text owner.
- At `0x032FF585` the replacement prevents the guest technique lookup and store. It checks the original CPU and wrapper identities, the wrapper's `0x3D` selection, the fenced atlas, line height 112, base 91, and all 95 ordered glyph IDs. It verifies readable CPU backing for the 137 kerning records. The live CPU object also carries UV scale reciprocals 1/1024 and 1/512. The mapped SDF technique and atlas are kept by the typed owner. Both legacy GPU fields in the CPU record are zero.
- At the original font publication site `0x0854451E`, the native text owner retains the returned CPU metadata only after the parser, technique selection, and original font cookie check are complete. No Vulkan view or shader identity is placed in a guest pointer field. The next stock instructions at `0x08544525..0x0854452E` release the real DDS wrapper. In the normal witness this is `0x0854452B` through PE vtable target `0x03891240`. The published font retains no reference to that temporary wrapper. Actual title font CPU storage and its arrays stay allocated throughout this bounded diagnostic. The original font teardown remains guarded until allocator-matched native release and draw-reader quiescence are wired. [Font producer and owner contract](ps5-startup-text-owner.md) · [Atlas submission and ready ownership](ps5-startup-font-atlas-integration.md)

## Timer, nested object, and completion

- The runtime reaches the initializer tail at ELF `0x0854452E` after the original wrapper release. The native timer calls the original CPU timestamp helper `0x02916CC0` twice, retaining the stock provider's frequency initialization and calibrated timestamp reads. It stores both real ticks in the renderer worker's native timer state. The live legacy head is `0xFFFFFFFF` with a null list. The native pair is absent because no native frame owner has allocated timing slots. The bridge guards unexpected live console-list state and publishes no guest timer object or synthetic pair.
- The timer bridge rejoins the original relinked TLS detour at `0x0854458B`. The nested tail owner preserves actual allocations of `0x58`, `0x4`, and `0x160` bytes via the validated title CPU heap vtable. The pinned small allocations use the stock small-class dispatcher. The `0x160` allocation uses its general-size route. The two owned child pointers are initialized before the original parent store at `0x085446E5`. Nonnull and alignment gates precede all writes. The original allocation reporter still runs when selected. The unreported-null continuations trap before dereference or publication. The nested parent and children retain title heap ownership, with original teardown gated alongside the unported guest render readers.
- At `0x085446EC`, the completion count is genuinely zero and the event handle exists. The original zero test and branch execute in place. The normal replay goes directly to `0x0854472C`, passes the original stack cookie, executes the stock RET at `0x08544751`, and fetches the caller's guarded instruction at `0x084E4C92`.
- For a nonzero count the stock protocol atomically adds `0x80000000`, checks the old count again, waits indefinitely for event pattern bit 0 if work remained, and clears the counter. The pinned provider decodes mode `0x21` as AND match with matched bits cleared. The event is created with multiple waiters enabled and initial bits zero. The same wait pattern appears in the effect database loader. The bounded direct reference scan found initialization and both wait/reset sequences, with no verified signaler. The native image fence remains separate from this title event. Unexpected nonzero count stops at `0x085446F6` before the high bit, wait, or reset, leaving the actual pending count intact. [Initializer tail and event anchors](ps5-after-atlas-render-producer.md)

## Verified execution and failures

| Witness | Observation |
|---|---|
| `target/ps5-font-publication.log` and `target/ps5-font-publication-coordinator.log` | Intermediate cut finished atlas, parsed and published CPU font metadata, performed the DDS wrapper release, and trapped before the tail at ELF `0x0854452E`. |
| `target/ps5-renderer-tail-runtime.log` | Normal final build publishes both real timer ticks with no pair, the original fully initialized nested owner, and returns through the cookie to actual resident UD2 at ELF `0x084E4C92`. |
| `target/ps5-renderer-return-coordinator.log` | Independent normal replay confirms the full return. |
| `target/ps5-renderer-tail-wrong-glyph-count.log` | Debugger-only count change from 95 to 94 stops at PE `0x08553E68` on the terminal font validation edge, before publication. |
| `target/ps5-renderer-tail-pending-counter.log` | Debugger-only count 1 takes the original nonzero branch, then stops at PE `0x085546F6` before any state change or wait. |
| `target/ps5-renderer-tail-null-child.log` | Debugger-only null for the returned array child routes through the original title failure reporter, taking `int 0x41` before nested publication. |

The next target at the normal return is the owner setup call and its real app virtual dispatch. The live capture identified the app class and a current boot mode of zero. Later application work can change that mode before the first-frame arbitration. The FXDB producer and native frame begin remain guarded before attachment preparation and first rendering. [Frame-begin producer and retirement contract](ps5-startup-first-frame-recording.md)

## Recheck

AnyPS5 pin `184c5100c16702818cf09639a47ff1b17024943a`. Stock PE SHA-256 `f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4`. Final attached PE SHA-256 `d1b7c2864ae563ad0bf830231aa7499a7f61d93e1b7b14f45928a898101fdc1a`. The verifier checks the relocated font, timer and nested allocator calls, the original CPU parser and DDS release bytes, the original zero-count branch and cookie/RET, and the resident guards. All 17 release tests, formatting and strict Clippy passed.

```powershell
git -C external/AnyPS5 rev-parse HEAD
cargo fmt --manifest-path crates/skylinevice-arena-host/Cargo.toml --check
cargo test --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --target-dir target/arena-host
cargo clippy --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --target-dir target/arena-host --all-targets -- -D warnings
cargo build --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --target-dir target/arena-host
$stage = Join-Path (Get-Location) 'target/ps5-boot-renderer-tail-runtime-recheck'
$baseline = (Resolve-Path target/ps5-boot-retired-aggregate).Path
New-Item -ItemType Directory $stage | Out-Null
foreach ($dir in 'app0','libs') {
    New-Item -ItemType Junction -Path (Join-Path $stage $dir) -Target (Join-Path $baseline $dir) | Out-Null
}
Copy-Item target/arena-host/release/skylinevice_arena.dll $stage
py -3.12 tools/title-startup/installers/abi/attach_ps5_arena.py target/ps5-boot-current/retail.exe (Join-Path $stage 'retail.exe')
py -3.12 target/ps5-verify-renderer-tail.py target/ps5-boot-current/retail.exe (Join-Path $stage 'retail.exe')
py -3.12 tools/title-startup/generate_ps5_cdb_guards.py target/ps5-boot-current/retail.exe (Join-Path $stage 'ps5-boundary-guards.cdb')
$normal = (Resolve-Path tools/title-startup/ps5-native.cdb).Path
$font = (Resolve-Path target/ps5-renderer-tail-wrong-glyph-count.cdb).Path
$count = (Resolve-Path target/ps5-renderer-tail-pending-counter.cdb).Path
$child = (Resolve-Path target/ps5-renderer-tail-null-child.cdb).Path
$cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe'
Push-Location $stage
& $cdb -cf $normal .\retail.exe *> ../ps5-renderer-tail-runtime-recheck.log
& $cdb -cf $font .\retail.exe *> ../ps5-renderer-tail-wrong-glyph-count-recheck.log
& $cdb -cf $count .\retail.exe *> ../ps5-renderer-tail-pending-counter-recheck.log
& $cdb -cf $child .\retail.exe *> ../ps5-renderer-tail-null-child-recheck.log
Pop-Location
```
