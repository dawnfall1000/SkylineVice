# Round 19 fix A: native packed scene color target (ELF 0BF1A400)

Branch `restructure/r19-a` (from `restructure/r18-1a` d7b3660). IDA: private headless copy of `retail.i64` (`DBFL_KILL`, scripts q1..q5 in `scratch/ida-ro/r19-a/`), canonical untouched. No boot.

## 1. What "title shader evidence" waited for, and why it is not needed
The bail at `startup_targets.rs:608` was a policy gate, not a missing input. The open evidence in `docs/ps5-packed-scene-shadow-contract.md` (RGB-only write mask preserving alpha, packed sampling precision, `0104` writable association) concerns how later *shaders* use the target. Creation needs only what the producer already passes:
- Producer `04237500..4237561` builds the description on the stack: `[+0]=w, [+2]=h, [+4]=1 layer, [+6]=0x01, [+7]=0x56 (format), [+8]=0xFF, [+A]=1 mip, usage 0xA8, white clear`. The bridge decodes exactly this (2560x1440 in the r18 log).
- Format 0x56 -> `A1R5G5B5_UNORM_PACK16` through the shared `vk_formats` table (`vk_formats.rs:93`, `0x56 => A1R5G5B5_UNORM_PACK16`); `PackedSceneTarget` already encoded the same with an R16_UINT storage view and format-list checks.
So format, extent, usage and clear all come from the engine record; no shader fact selects any of them.

## 2. Change
- `sv-vkcore/startup_targets.rs`: `PackedSceneTarget` is live (dead_code removed), `accepts(desc)`, `storage_identity()`; `SceneTarget::describe` still rejects 0x56 (message now says it belongs to `PackedSceneTarget`).
- `sv-frame/startup_scene_registry.rs`: `PackedSceneRecord` (0x40-byte CPU record), `PublishedPackedScene`, `PACKED_SCENE` registry (keyed by the record address = the value stored to `0BF1A400`).
- `skylinevice-arena-host/startup_output.rs`: `skylinevice_create_startup_scene_target` site `0x04247561` now calls `publish_packed_scene`: validate description, create device-local `PackedSceneTarget` (no lock held), publish `[record, companion identity]`. Failure returns 0 = original null branch (unchanged).
- `sv-frame/startup_scene_retire.rs` + `installers/rt/attach_ps5_scene_retire.py`: new retire cut at ELF `064E6D05` (companion+primary), native rejoin `064E6DC5` (existing cut), replays the skipped `RetailSceneColorAttachment (0BF1A3A0) = 0`. Needed: stock retire passes the record to engine free (`sub_3A4CA0`) and the virtual dtor at `[vptr+8]`, and reads `[[rec+8]+0x10]` without a null check (`64E6D7A`).
- `installers/abi/attach_ps5_arena.py`: removed the four primary-reader guards (PE `02F418E5`, `02F41979`, `036C3F34`, `00941DBF`).

## 3. Correction to the brief: field offsets (verified from readers)
Primary is an engine texture-view *record*; `+0x28` is **not** on it:
| field | reader evidence | published value |
|---|---|---|
| `+0x13` u8 format | `2F318EF/2F31983 movzx ecx,[rcx+13h]`; `sub_11EBD40` line `*(v16+19)` -> ctx+74400; stock `4237595` | `0x56` |
| `+0x08` backing ptr | `931DCD`, `36B3F3B`, `36B6449/48C`, `64E6D7A` | **null** (console slot; see below) |
| `+0x18/+0x1C` range | `36B3F5C/6C`, only behind non-null backing | 0 |
| backing `+0x28` | `931DF9 mov rcx,[rcx+28h]` (console slot stored to ctx table `+40h`), reached only with non-null backing | unreachable |
| backing `+0x10/+0x12/+0x30/+0x3C..` | retire `64E6D7E`, bookkeeping `RecordResourceAccessBookkeeping(23F890)` (`RendererResourceRegistry[id-1]`) | unreachable |
Leaving `+8` null is the contract in AGENTS (CPU object stock, console slots null, native registry keyed by the engine object). Each backing-dereferencing reader has a stock null-backing branch: `931DF3 jz 932406` (`xor ecx,ecx; jmp 931DFD` -> null slot), `36B3F42`, `36B6450`, `36B6493`.

## 3b. Reader sites (9 loads of `0BF1A400`, not 8; the 8 in the brief omit one or count the store)
| ELF site | reads | class | status |
|---|---|---|---|
| `4237509` | pointer only, `rsi` overwritten by the thunk | none | unchanged |
| `2F318E5`, `2F31979` | `+0x13` | CPU-only | guard removed |
| `931DBF` | `+8` -> null -> null slot, `+0x28` skipped | CPU, null slot | guard removed |
| `36B3F34`, `36B6442` | `+8` null -> skip bookkeeping | CPU, null-safe | (36B3F34 guard removed; 36B6442 never guarded) |
| `644E7A5`, `644EC91` | pointer identity; `sub_11EBD40` (color-target set) reads `+0x13` and **caches the pointer at ctx+0x124D0+8i** (`74960`) | CPU here; the cached pointer is a console-slot choke point | no guard; downstream consumer of ctx+74960 not walked (see risk) |
| `64E6D63` | `+8` deref without null check, vcall | needs owner | new retire cut `064E6D05` |
Companion `0BF1A408` is now non-null: its readers `92FE51`, `9304D9` (PE `0093FE51`, `009404D9`) dereference it and **keep their guards** (they trap unconditionally, as before). `2278A2`, `423757A` not re-examined (companion). The old guards were unconditional UD2; removing them means a failed publication (device lacks the format) now faults at the null deref instead of UD2.

## 4. Fixture (passing)
`cargo test -p sv-frame --lib packed_` -> 2 passed (`record_layout_matches_reader_offsets`, `packed_scene_publishes_and_serves_stock_readers_rtx`, real RTX 5080): creates the 2560x1440 0x56 target, checks `A1R5G5B5_UNORM_PACK16` + extent, publishes through `PublishedPackedScene`, emulates the thunk cell stores, replays over cell bytes: `+0x13`==0x56 (2F318EF, sub_11EBD40), `+8`==0 (931DCD, 36B3F3B, 36B6449), 4237595 set test, 644E7A5 count==2; then retire at `064E6D05`: mixed cells -> 2 (UD2 route), matched -> 1 and registry/cells cleared, cold -> 0. The bridge itself needs the title OUTPUT/device and was not run; it is a thin wrapper over the tested pieces.
Also: `scene_retire` tests pass (2); `cargo check -p skylinevice-arena-host` ok; Python `test_ps5_scene_retire` (scratch copy pointed at this worktree): preflight matches the 7th span (ELF == baseline PE); replay + native-rejoin routes pass for all 7 cuts (the `--reject` subprocesses die with 0xC000001D = the UD2 itself, same for pre-existing idx 0; ctypes here does not surface it as OSError). Full `attach_ps5_arena.py` on `ps5-boot-current/retail.exe`: 4 reader sites original, `0093FE51/009404D9` still `0f0b`, `064F6D05` is a jmp thunk.

## Lock audit
- `PACKED_SCENE`: leaf lock. Taken in the bridge only after `OUTPUT`/generation read has dropped its guards, and never while calling `with_startup_device` (target is created first, lock taken to insert; raced second publication is refused). Retire takes only `PACKED_SCENE`, then `Drop` of the Vulkan objects runs under it (same as the other retire arms; no engine call, no resolver re-entry).
- No std lock held across an engine call in the touched owners.

## Risks / not done
1. Downstream consumers of the color-target cache (ctx+74960 entries, bind builders / render-pass begin) were not walked; they will see the record address as a console slot and must resolve it through `PACKED_SCENE` (record address -> `PackedSceneTarget`). Not integrated: `target()` is registry-resident but no GPU pass uses it yet, so the target is created but not rendered to.
2. 4237595 reads after the thunk are skipped (the thunk replaces 4237561..42375D1), so the stock companion construction `42375C5` is intentionally not run.
3. Cascade classify readers of the companion (92FE51/9304D9) will still trap; that is the next stop after this one, with the ColorPicker `COLOR` guard (stop B in the r18 handoff) also still pending.
4. No IDA canonical names added (read-only); suggested names: `PackedSceneRecord` fields above at `0BF1A400`'s type, `StartupPackedSceneRetire` at `064E6D05`.
5. Not booted.
