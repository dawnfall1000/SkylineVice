# Pinned retail after the renderer return

The normal retail path returns from the renderer initializer at ELF `0x084E4C92`, enters the original owner setup at `0x06F65660`, runs the expected app `+0xD0` callback, and stops before the archive device's first APR/AMM command-bank constructor call at ELF `0x06F65748` (PE RVA `0x06F75748`). The executed implementation at `+0xD0` is the stock return instruction at ELF `0x000012D0`. The app preparation after that call enters the cold command-bank branch. No mounted FXDB open, app `+0xB8` dispatch, outer `+0x10` publication, or new GPU submission was observed in this run.

## Dispatches and original order

- The app checks at ELF `0x06F6567A` and `0x06F64C3C` load the holder at `0x0E76F510`, then the instance from its `+8` field. Both sites require the app vtable at ELF `0x0A3D8378`, with `+0xD0` and `+0xB8` targeting ELF `0x000012D0` and `0x06F77990`. The thunk tail-dispatches with the original receiver and selected slot. On the observed path only the first of these two sites executes. The latter follows the return of the outer owner, still beyond the command bank and database.
- The original call at ELF `0x084E4C92` is restored byte-for-byte. The subsequent outer call at ELF `0x084E4C97` checks the owner in RBX, vtable ELF `0x0A398B30`, and `+0x10` target ELF `0x03BF0220`. In that callback the stock path requests an eight-byte CPU allocation, installs the vptr at ELF `0x0A295B40` on success, and publishes the actual pointer or null to ELF `0x0E383C68` at `0x03BF023D`. The staged thunk preserves that call and the following CPU stores for when the title reaches it.
- The app and outer thunk use PE RVAs `0x0854F9D0` and `0x08554560` in verified padding from earlier replacements. Attach checks SHA-256 on all three original dispatch spans. The app refusal stops at PE RVA `0x0854FA26` and the outer refusal stops at `0x08554587`.

## First untranslated producer

At ELF `0x06F65748`, the live receiver is process VA `0x0E35FDF0` with vtable `0x0A68F7B8` and `+0x218` resolving to ELF `0x083FA0A0`. The argument registers are ESI=`0x1000`, EDX=1, ECX=2, R8D=0. The order and inputs distinguish this stage from the earlier renderer CPU/AMPR owner that already initialized during the normal boot.

The original constructor takes the archive device lock, uses the title heap for a `0x28200`-byte command storage block and a `0x90`-byte record on the selected input path, and initializes separate APR and AMM command buffers through ELF `0x04387740` and `0x04387910`. The import evidence resolves the constructor and backing setter to `libSceAmpr`. The stock caller has already allocated the CPU pointer table, but it publishes each usable lane and increments its count only after the factory returns. It caps the pool at 16 and traps at ELF `0x06F6577E` if a null factory result leaves at most one lane. The attachment traps before any console command buffer is constructed or a lane handle is stored.

The next guard at ELF `0x06542BCC` is the first identified backing request using the bank, `0x19000000` bytes in mode 1. The allocator at ELF `0x08AE8BC0` passes the bank selection and request to vtable slot `+0x270`, which resolves to ELF `0x083FA7A0` and dispatches to ELF `0x08480D40` with the AMM half of the record. The original owner then installs the returned base, capacity and cursor into the retained stage allocator at ELF `0x0E3BD400`. A native continuation needs a real reusable batch owner, bounded admission and failure, stable backing, the actual completion/retirement dependency, and translation of users that expect these console structures. Retained raw shader bytes can use owned native catalog spans once actual mounted provenance is available.

The FXDB stage import, ready store, `im` setup and auxiliary target producer remain guarded at ELF `0x085483E0`, `0x0654739F`, `0x065473D2` and `0x065473D7`. The successful loader edge alone cannot publish readiness. The locally decoded candidate identifies all five immediate semantic declarations, but mounted member identity, logical length, ordered semantic registration, and native shader ownership still need the title path. Capture ELF `0x08547FCA` and `0x085480C8` for the real mounted open and read, then capture mode and secondary selection at their actual consumers. The mode seed observed on an earlier owner-return trace does not select the later auxiliary branch. See [the FXDB producer contract](ps5-startup-effect-database.md) and [the native candidate decoder](ps5-native-effect-db.md).

## Reproduce the pinned traces

Run from the repository root in PowerShell. Use AnyPS5 `184c5100c16702818cf09639a47ff1b17024943a` with its matching providers. The stock PE must have SHA-256 `f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4`.

```powershell
$stage = Join-Path (Get-Location) 'target/ps5-boot-fxdb-app-bank-recheck'
$baseline = (Resolve-Path target/ps5-boot-retired-aggregate).Path
New-Item -ItemType Directory $stage | Out-Null
foreach ($dir in 'app0','libs') {
    New-Item -ItemType Junction -Path (Join-Path $stage $dir) -Target (Join-Path $baseline $dir) | Out-Null
}
cargo build --locked --manifest-path crates/skylinevice-arena-host/Cargo.toml --release --target-dir target/arena-host
Copy-Item target/arena-host/release/skylinevice_arena.dll $stage
py -3.12 tools/title-startup/installers/abi/attach_ps5_arena.py target/ps5-boot-current/retail.exe "$stage/retail.exe"
py -3.12 tools/title-startup/generate_ps5_cdb_guards.py target/ps5-boot-current/retail.exe "$stage/ps5-boundary-guards.cdb"
$script = (Resolve-Path tools/title-startup/ps5-native.cdb).Path
$bad = Join-Path $stage 'bad-app-vtable.cdb'
(Get-Content $script -Raw).Replace(
    'ENGINE_APP_D0_DISPATCH;dq retail+0xe77f510 L1;gc',
    'ENGINE_APP_D0_BAD_VTABLE_DIAGNOSTIC;r @$t1=poi(poi(retail+0xe77f510)+8);eq @$t1 0;gc'
) | Set-Content -Encoding ascii $bad
$cdb = 'C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe'
Push-Location $stage
& $cdb -cf $script .\retail.exe *> ../ps5-fxdb-app-bank-normal.log
& $cdb -cf $bad .\retail.exe *> ../ps5-fxdb-app-bank-bad-vtable.log
Pop-Location
```

In the normal log, look for `ENGINE_RENDERER_RETURNED`, `ENGINE_APP_D0_DISPATCH`, `ENGINE_APP_D0_RETURN`, and `ENGINE_APP_COMMAND_BANK_PRODUCER`, then the illegal instruction at PE RVA `0x06F75748`. The negative trace changes only the live app vptr at the first dispatch. It reaches the thunk's illegal instruction at PE RVA `0x0854FA26` before the app return marker or the command-bank producer. With the observed load base `0x3F0000`, the two stop addresses are `0x07365748` and `0x0893FA26`.

All 17 arena-host release tests, strict Clippy, Rust formatting, Python compilation, and the staged comparison of original ELF/PE dispatch windows and new trap sites passed. Local staged byte verification is in `target/ps5-verify-fxdb-app-bank.py`.
