# Pinned native archive startup

Normal pinned retail startup passed the app APR/AMM bank producer, committed the 400 MiB streaming slab, and read and decoded the actual mounted mode-zero FXDB. The run retained the catalog, closed the mounted stream, released the original CPU input buffer, then stopped at PE RVA `0x06F757EC` before semantic registration or native shader realization. This continues the [earlier app-device stop](ps5-startup-fxdb-runtime.md) using the [bank and backing contract](../engine/ps5-startup-apr-app-owner.md).

## Bank and backing

The guarded replacement at PE `[0x06F756AD,0x06F758A5)` covers the cold bank before any guest record or accounting-table store. It checks the completed stock C++ device guard, cold legacy bank, exact device and vtable, and target slots `+0x218` and `+0x270`. In the witnessed boot these are process device `0x0E35FDF0` and methods at ELF `0x083FA0A0` and `0x083FA7A0`. The bridge passes the original logical tuple `0x1000/1/2/0` and retains the native bank for that device and worker. Actual allocation admits up to 16 lanes. A shortened prefix is valid from two lanes, and fewer than two is a reported failure before publication.

The backing bridge at PE `[0x06552BCC,0x06552C5D)` receives the original size and mode registers and verifies the cold legacy slab. The same worker and bank reserve and commit pageable CPU storage through the process streaming owner. The backing receipt is created only after the actual commit, and FIFO lane retirement precedes publication of the retained native reservation. Retail requested `0x19000000` bytes in mode 1. The bank retired serial 1 with all 16 lanes available, zero in flight and zero in-flight bytes. The continuation restores the original CPU inputs EBX=0, CL=0x64 and R14 pointing to the title hash table. The legacy bank and slab bytes remain cold, with legacy allocation, scheduler flush, shader copies and slab teardown guarded. No GPU submission occurs in these two operations.

## Actual mounted input

The original mount, open, length and read used the title's archive device. The witnessed call mode was 0, basename `sga_ps5_final_init`, and the evaluated and opened paths both `platform:/shaders/v2/fxdb/sga_ps5_final_init.fxdb`. The device at process VA `0x100148AE00` used open ELF `0x084013D0` and read ELF `0x01CA5AD0`. The stock stream at process VA `0x0E35F7A0` held handle `0x0E3608D0`. Logical size, requested bytes and returned bytes were each `0x1A433C`.

The size hook at ELF `0x0854807D` records the size and verifies the resolved path, mode and mounted class. The buffered read return at ELF `0x085480CB` requires the same stream, device and handle and a complete read. It copies those exact bytes into the native catalog with the actual extended-stage selector, which was 0. The catalog found six family counts `[334,565,0,0,0,42]`, 22 effects and a parsed extent of `0x1A4337`. The local capture of the full 1,721,148-byte stream matches the raw span at `0x0E980000` in the user's `shaders.rpf` byte for byte. Its SHA-256 is `2cbabb1cee0633ca449482a635dc8c4a902b293a3dcf90f7ca4c1a9a3095e0f1`. The five bytes after the consumed records are `0100000000`. The archive offset and the capture are verification evidence. Runtime decoding consumes only the original mounted stream. [Catalog structure](ps5-native-effect-db.md)

The continuation still needs the renderer semantic registry, including the common declarations, materialized compute-family extensions, and per-effect primary and inline secondary declarations in title order. The first legacy equivalents are the common registration at ELF `0x08548274`, the first family import at `0x085483E0`, and the compute extension registration at `0x08513216`. These effects have yet to execute in this catalog cut. Renderer readiness at ELF `0x0654739F` stays cold. The `im` owner at `0x065473D2`, auxiliary producer at `0x065473D7`, app `+0xB8` and outer-owner return are still beyond the stop.

## Reproducible receipts

Use the stage procedure in the [earlier runtime report](ps5-startup-fxdb-runtime.md) with a fresh stage directory and the current `attach_ps5_arena.py` and `ps5-native.cdb`. The final stage here is `target/ps5-boot-native-fxdb-final`. All 26 arena-host release tests, strict Clippy, Rust formatting and Python syntax checks passed.

| Run | Evidence |
|---|---|
| Normal | `target/ps5-native-fxdb-final-normal.log` reaches both native publications and the complete FXDB catalog, with ready byte zero and actual UD2 at PE `0x06F757EC`. |
| Invalid backing mode | `target/ps5-native-fxdb-wrong-backing-mode.log` changes ESI to 2 at PE `0x06552BCC`. The native bridge refuses before reserve, returns AL=0, and takes the bridge's actual `int 0x41` at PE `0x06552C1D`. No mount or slab publication follows. |
| Incomplete read | `target/ps5-native-fxdb-short-read.log` changes only EAX to `0x1A433B` after the genuine read at PE `0x085580CB`. The bridge rejects the incomplete read and rejoins stock cleanup at PE `0x08558E9B`. The loader returns AL=0 and reaches stock `int 0x41` at PE `0x0655739D` with the ready byte zero. |
| Full source | `target/ps5-native-fxdb-source-capture.log` records the unmodified read and saves the CPU bytes for local comparison. |

Derive the two negative scripts from `ps5-native.cdb` with these replacements before running the staged PE.

```powershell
$source = Get-Content tools/boot/ps5-native.cdb -Raw
$source.Replace(
    'ENGINE_DATABASE_PREPARATION_BACKING;r rdi;',
    'INJECT_WRONG_BACKING_MODE;r esi=2; .echo ENGINE_DATABASE_PREPARATION_BACKING;r rdi;'
) | Set-Content -Encoding ascii target/ps5-native-fxdb-wrong-backing-mode.cdb
$source.Replace(
    'ENGINE_EFFECT_DATABASE_BUFFERED;r eax;',
    'INJECT_SHORT_FXDB_READ;r eax=1a433b; .echo ENGINE_EFFECT_DATABASE_BUFFERED;r eax;'
) | Set-Content -Encoding ascii target/ps5-native-fxdb-short-read.cdb
```

For the source check insert `.writemem ../ps5-fxdb-mounted-input.bin poi(@r15+10) L?1a433c` into the complete buffered-read breakpoint and compare the resulting file to the local archive span. The staged verifier at `target/ps5-verify-native-archive.py` checks the pinned stock input, original dispatch and hook bytes, new continuations and cleanup, and retained gates.
