# Pinned PS5 startup camera constants and atlas upload

Normal pinned title startup now reaches the original font atlas producer. The renderer submits the 32,768 bytes produced by the title's DDS parser to its Vulkan graphics queue, observes the fence signal, and publishes an owned R8_UNORM atlas view with the SDF technique identity. The next live stop is the resident UD2 at ELF VA `0x032FEF35` (PE RVA `0x0330EF35`). The texture and technique stores and the original font publication remain guarded. The first draw, dispatch, and sampled use remain downstream.

## Camera publication and CPU parsing

- The camera producer at `0x0853F99D` carries the flags from the stock initialized-count comparison across the sixth camera slot store. It checks all six real slot pointers against the renderer worker's prepared identities. The observed cold record is zero from its count through backing pointer. The renderer allocates one Vulkan uniform buffer with a 128-byte logical range, initializes it to zero in host-visible memory, flushes any noncoherent writes, and retains it on the live worker. This is native backing for the immutable default range. The camera semantic binding and per-context retirement remain gated.
- The existing-record branch requires an already-owned native backing for this renderer. A legacy count alone fails ahead of readiness. Only after successful native publication does execution rejoin the byte-identical title ready-byte store at `0x0853FA3B` and the stock cookie check and return. The original guest count, backing and ownership fields stay cold. Guards cover the camera update and reset entries, the direct binding sites, the legacy destructor, and the resumed legacy allocator failure edge. [Original constant binding and lifetime](ps5-startup-camera-trailing-record.md)
- At `0x08544494` the same renderer worker publishes `draw_tex` and `draw_sdf` using the pinned local vertex and two fragment payload identities. It preserves the linear-repeat sampler recipe and the point-repeat variant. These are native technique and sampler identities. Shader-module realization and the sampler choice for a live draw remain with the future consumer. The original DDS and metrics streams run through their parser calls at `0x0854450B` and `0x08544519`. Their CPU wrapper and font allocations retain title ownership. [Text technique and sampler evidence](ps5-startup-text-owner.md)
- The guarded capture at `0x032FEF30` observed RDI=0, EDX=0, ECX=2, R9D=8, the 14 bytes `00 01 80 00 01 00 01 3d ff 00 01 00 00 00` and R8 pointing to a record with byte count `0x8000` and two zero option qwords. The dumped span has SHA-256 `68745b44ee997005e05aeab1a8b59bbf1e2048bd7b8b9ec8a1dfb8fdc9ac0567`, matching the entire embedded DDS payload. Format `0x3D` maps to R8_UNORM. The SDF shader samples the red component, so the identity image view preserves that texel value.

## GPU execution and ownership

The upload bridge checks the original register mode, reads the descriptor and source records through the host's checked process-memory read, and requires exact descriptor fields, size, source option values and a byte-for-byte match against the pinned embedded source. The existing atlas uploader creates a staging buffer and optimal sampled Vulkan image. It records layout transitions and the image copy, then submits to queue 0 in the renderer's existing graphics family while holding the renderer pool lock. It retains staging and image ownership until the fence signals. Fence completion retires staging and publishes the native view and corresponding SDF identity in the renderer's text state. A backend or validation failure stops before a ready atlas can be used.

The release suite's synthetic GPU round-trip independently checks every texel. The normal title receipt instead establishes actual title input, submission and successful fence completion. No title image readback or sampled draw was used for that receipt.

| Witness | Actual result |
|---|---|
| `target/ps5-font-atlas-capture.log` and `target/ps5-atlas-title-source-capture.bin` | Original CPU parser values and full source captured at the upload call before entering the backend. |
| `target/ps5-font-atlas-runtime.log` | Normal final build publishes camera constants, executes the stock one-shot store, publishes text state, completes real Vulkan upload and traps at PE `0x0330EF35`. Three legacy text shader and font slots remain zero. |
| `target/ps5-font-atlas-native-coordinator.log` | Independent normal replay also observes title upload submission, fence completion and ready native view. |
| `target/ps5-font-atlas-changed-pixel.log` | Debugger-only changed first heap pixel. Byte comparison refuses the input before queue submission, returns AL=0 and stops at PE `0x08554270`. |
| `target/ps5-font-atlas-bad-descriptor-coordinator.log` | Independent debugger diagnostic changes format `0x3D` to `0x1C`. The bridge refuses it before submission. |
| `target/ps5-camera-unknown-constant-record.log` | Debugger diagnostic writes count 8 before the title comparison with no native owner for that record. The original condition selects the existing branch, the native bridge rejects it, and the ready byte is zero at PE `0x0854F9BB`. |

## Next producers

The genuine font constructor is paused at `0x032FEF35`, before its texture store at `0x032FEF4D`. The remaining glyph and kerning CPU work, technique assignment at `0x032FF59B`, complete-font publication at `0x0854451E`, and temporary DDS wrapper release at `0x0854452B` need an allocator-matched CPU/native lifetime handoff. The atlas owner must outlive the resulting font and any GPU reader. The original font destructor is guarded.

The next separate renderer producer recovered statically is the frame-begin call `0x019886BF → 0x019889D0`. It precedes the guard for the auxiliary attachment branch and records legacy jump, release and acquire operations even when the previous-frame-slot condition is cold. It cannot be resumed as a CPU-only prelude. Before that branch can be reached normally, finish the font lifetime and capture the later timer, event and application-virtual prerequisites. The current reproducible runtime stop remains the post-upload guard. [Verified post-atlas and frame-begin boundaries](ps5-after-atlas-render-producer.md)

## Recheck

AnyPS5 pin `184c5100c16702818cf09639a47ff1b17024943a`. Stock PE SHA-256 `f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4`. Final attached PE SHA-256 `2e881b2f92619c49caef0b619c01f813b09b2aa43c1da6e4a7f1d9a6b49a4825`. The byte verifier resolves each new import and handoff, compares the preserved camera guard/cookie and original parser paths, and verifies the local pixel span and resident guards. All 17 release tests, formatting and strict Clippy passed.

```powershell
git -C external/AnyPS5 rev-parse HEAD
cargo fmt --manifest-path crates/skylinevice-arena-host/Cargo.toml --check
cargo test --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --target-dir target/arena-host
cargo clippy --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --target-dir target/arena-host --all-targets -- -D warnings
cargo build --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --target-dir target/arena-host
$stage = Join-Path (Get-Location) 'target/ps5-boot-font-atlas-runtime-recheck'
$baseline = (Resolve-Path target/ps5-boot-retired-aggregate).Path
New-Item -ItemType Directory $stage | Out-Null
foreach ($dir in 'app0','libs') {
    New-Item -ItemType Junction -Path (Join-Path $stage $dir) -Target (Join-Path $baseline $dir) | Out-Null
}
Copy-Item target/arena-host/release/skylinevice_arena.dll $stage
py -3.12 tools/title-startup/installers/abi/attach_ps5_arena.py target/ps5-boot-current/retail.exe (Join-Path $stage 'retail.exe')
py -3.12 target/ps5-verify-font-atlas-native.py target/ps5-boot-current/retail.exe (Join-Path $stage 'retail.exe')
py -3.12 tools/title-startup/generate_ps5_cdb_guards.py target/ps5-boot-current/retail.exe (Join-Path $stage 'ps5-boundary-guards.cdb')
$normal = (Resolve-Path tools/title-startup/ps5-native.cdb).Path
$pixel = (Resolve-Path target/ps5-font-atlas-changed-pixel.cdb).Path
$constant = (Resolve-Path target/ps5-camera-unknown-constant-record.cdb).Path
$cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe'
Push-Location $stage
& $cdb -cf $normal .\retail.exe *> ../ps5-font-atlas-runtime-recheck.log
& $cdb -cf $pixel .\retail.exe *> ../ps5-font-atlas-changed-pixel-recheck.log
& $cdb -cf $constant .\retail.exe *> ../ps5-camera-unknown-constant-record-recheck.log
Pop-Location
```
