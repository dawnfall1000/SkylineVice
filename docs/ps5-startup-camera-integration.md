# Pinned PS5 startup camera integration

Normal pinned retail allocated, constructed, and published all six camera objects on the existing renderer worker. The original matrix callback completed for each camera. Execution then hit the resident UD2 at ELF VA `0x0853F99D` (PE RVA `0x0854F99D`), before the trailing renderer-memory record. The one-shot camera guard and trailing record remained zero. The normal run and independent replay confirm that the original branch would select the empty-record producer. [Camera contract](ps5-startup-camera-continuation.md)

## Ownership and boundary

- The camera entry bridge validates the installed renderer worker, its typed CPU defaults and clear configuration cache, the two title dimension pairs, and the fresh camera guard and slots before calling the original owner. The observed dimension pairs are both 3840×2160. The allocator thunk accepts only the observed main-heap vtable and allocation entry. Cold TLS initialization and fallback allocation paths terminate before they can select an unverified owner.
- All six requests run the title CPU allocator with 0x730 bytes and 0x10 alignment. The first request enters the existing-bin search through `0x0078B340 → 0x000F1E00`. Bin 0x11E contained the predicted free block at `0x10042730D0`, and the real return was `0x10042730E0`, its aligned payload. The remaining five callbacks receive distinct heap pointers at a stride of 0x740. The allocator updates the existing free node and has no backing growth call in this path. The guarded null route retains the stock reporter and `int 0x41` when selected and traps before the constructor otherwise.
- The six constructors and viewport writes run original title CPU code. The relinked TLS reads remain in place. The nonnull constructor and viewport renderer branches trap before the legacy context is used. At the shared callback tail, the original return site identifies which of the six startup calls is active. The native worker revalidates the live context generation, the next slot, and camera identity, and confirms that the title's active selection agrees with the native startup selection and differs from the new camera. Legacy renderer TLS is never used to conclude that the callback has no renderer effect. The original matrix computations and title slot stores remain in order. Other callback callers rejoin the original shared tail target, and the alternate camera initializer call and indexed legacy worker reader are separately guarded for this diagnostic.
- The pointers in the guest slots own actual title CPU heap objects. The Rust worker tracks their identities after each matrix callback and owns no guest allocation. The diagnostic terminates before any camera activation, shutdown or retry of the partial owner. Future integration must preserve the engine heap's matching free route and retire native identity references before teardown. The six-slot proof does not set the title camera initializer's one-shot guard or make an incomplete owner available as initialized.

## Live receipts

| Receipt | Observation |
|---|---|
| `target/ps5-camera-cpu.log`, `target/ps5-camera-cpu-coordinator.log` | Intermediate cut reached the exact expected first allocator result, initialized the 3840×2160 camera and stopped before the first callback. |
| `target/ps5-camera-first-publication.log`, `target/ps5-camera-first-publication-coordinator.log` | Intermediate cut ran the CPU matrix callback and published slot zero before the second allocation guard. |
| `target/ps5-camera-six-slots.log`, `target/ps5-camera-six-slots-coordinator.log` | Normal run published `0x10042730E0, 0x1004273820, 0x1004273F60, 0x10042746A0, 0x1004274DE0, 0x1004275520`, then took the actual illegal-instruction stop before the trailing record. No text owner or GPU submission was reached. |
| `target/ps5-camera-six-slots-active-match.log` | Debugger-only diagnostic injects the actual constructed camera into the guest active-camera slot after construction, immediately before the first callback. The CPU matrix prefix runs, the native callback refuses the active match, and the resident `UD2` at PE RVA `0x08554171` prevents the first slot store. |
| `target/ps5-camera-preparation-mismatched-extent-coordinator.log` | Earlier bounded build separately rejects camera width 1280 against committed 3840 before entering the title owner. |

The next exact producer is the trailing record at ELF `0x0853F99D`. The branch would initialize CPU fields at `0x0E3D03A8..0x0E3D03B8` and call a separate renderer allocator for a 0x80-byte block at `0x0853FA03`. The live allocator pointer `0x0E4F0DF0` is distinct from the camera heap. Its backing, constant-data consumer at `0x0196D692`, retirement, and failure handling must be translated together before setting the camera initialization guard. The original next text call at `0x08544494` remains trapped, so the atlas has no live descriptor/source receipt. [Trailing record and teardown](ps5-startup-camera-continuation.md) · [Text owner](ps5-startup-text-owner.md)

## Recheck

AnyPS5 pin `184c5100c16702818cf09639a47ff1b17024943a`. Stock PE SHA-256 `f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4`. Staged final PE SHA-256 `2747ef9f6b3a637125691690b0d01a85d0b2a2503f1456225838b29d20c40291`. The staged verifier resolves the patched calls and compares the preserved matrix implementation, stock CPU suffix and AMPR status bytes. All 15 release tests, formatting and strict Clippy passed.

```powershell
git -C external/AnyPS5 rev-parse HEAD
cargo test --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --target-dir target/arena-host
cargo clippy --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --target-dir target/arena-host --all-targets -- -D warnings
cargo build --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --target-dir target/arena-host
$stage = Join-Path (Get-Location) 'target/ps5-boot-camera-six-slots-recheck'
$baseline = (Resolve-Path target/ps5-boot-retired-aggregate).Path
New-Item -ItemType Directory $stage | Out-Null
foreach ($dir in 'app0','libs') {
    New-Item -ItemType Junction -Path (Join-Path $stage $dir) -Target (Join-Path $baseline $dir) | Out-Null
}
Copy-Item target/arena-host/release/skylinevice_arena.dll $stage
py -3.12 tools/title-startup/installers/abi/attach_ps5_arena.py target/ps5-boot-current/retail.exe (Join-Path $stage 'retail.exe')
py -3.12 target/ps5-verify-camera-six-slots.py target/ps5-boot-current/retail.exe (Join-Path $stage 'retail.exe')
py -3.12 tools/title-startup/generate_ps5_cdb_guards.py target/ps5-boot-current/retail.exe (Join-Path $stage 'ps5-boundary-guards.cdb')
$positive = (Resolve-Path tools/title-startup/ps5-native.cdb).Path
$negative = (Resolve-Path target/ps5-camera-six-slots-active-match.cdb).Path
$cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe'
Push-Location $stage
& $cdb -cf $positive .\retail.exe *> ../ps5-camera-six-slots-recheck.log
& $cdb -cf $negative .\retail.exe *> ../ps5-camera-six-slots-active-match-recheck.log
Pop-Location
```
