# Round 19 — offline retail integration

**Staged and verified offline; not booted.** Worktree `D:/SkylineVice-wt/r19-integ`, branch `restructure/r19`, integrated source tip `0464ef7` before this report. Base: `restructure/r18` (`5bafeade25dd46510e5b5e7eea5538f25bac7622`). No changes to the main checkout's source or to the worker branches.

| Merge order | Input tip | Merge commit | `cargo check --locked --release --workspace` |
|---|---|---|---|
| `restructure/r18-1a` | `d7b3660` | `2a84025` | pass |
| `restructure/r18-1b` | `ba2f330` | `dbc2534` | pass |
| `restructure/r19-a` | `a7e9c89` | `6895fa8` | pass |
| `restructure/r19-c` | `0c761fb` | `bf75181` | pass |
| `restructure/r19-b` | `fb75c29` | `0464ef7` | pass |

No source conflicts. The A merge kept its source and handoff, excluding 164 accidentally tracked `__pycache__/*.pyc` files from the merge result. The five handoffs were reviewed; A/C were read from their committed `target/handoff-r19-{a,c}.md` because they were not loose files in the shared target. `cargo build --locked --release -p skylinevice-arena-host` passed. Builds used `CARGO_TARGET_DIR=D:/SkylineVice/target/wk-r19-integ`, `CARGO_BUILD_JOBS=2`, `CMAKE_BUILD_PARALLEL_LEVEL=1`, `CARGO_NET_OFFLINE=true` and a temporary read-only-use junction to pinned ReScaleFrame `a387ae4a5044fe82bbb3aa776b1eb7cb0331f5b3`. The staged DLL matched the built file byte-for-byte; the private build dir and junction were removed and the artifact hashes verified again. Incumbent warnings, including conflicting `ReadProcessMemory` declarations, remain.

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| `target/wk-integ-r19/retail.exe` (armed) | 206,501,376 | `a0360f0ceff4ac542f0be94cb1d4d4f0268079f38874c6822d615c477a36adbc` |
| `target/wk-integ-r19/skylinevice_arena.dll` | 11,991,040 | `f85ead0b32493181ac7425d49125d6a3e1d6eaa5c7776ddcc7c313e3920b1d43` |
| `C:/Users/n1ght/AppData/Local/hermes/cache/scratch/r19-retail-unarmed.exe` | 206,491,648 | `d9c86c6c0b3adb7bc58f3a5694ae74638e73e475d4d6cc45dc42a8ddb6db61a5` |

## Install order and exact flags

- The existing scene producer at ELF `04237561` uses `skylinevice_create_startup_scene_target` for format `0x56`, usage `0xA8`. The bridge preserves the null failure branch and publishes the primary/companion CPU records into `0BF1A400/08`; the native image is `A1R5G5B5_UNORM_PACK16` with a writable `R16_UINT` view. C replaces A's interim null backing with a CPU backing and inline sampled view; the console descriptor/register bodies remain null. The existing reader detours, not new per-caller thunks, reach the `startup_packed_scene_reader` identity arm first, ahead of the scheduler C26/terrain and generic reader probes. It resolves attachment, sampled and storage uses; wrong fields and retired identities do not fall back to stock.
- `row180_recipe_effects → row180_passtables → row180_tail → row180_intern_alt → row180_post_weather (C11) → row180_p2_c11_cont → postgroup → postgroup_sites → postgroup_map → postgroup_p6_rows → reader_chokes … → reader_draws → row181_terrain_copy → row181_terrain_compute (clear only) → scene_retire`. The existing `install_scene_retire` appends the checked packed pair cut at ELF `064E6D05` (native rejoin `064E6DC5` and replay of the `0BF1A3A0` null store).
- The late order `prim_keyedtarget → prim_rawview → rawview_pool → row180_weathering3 → effect_registry → effect_params → P1` is unchanged. The late inline unported-reader guard pass no longer stamps the six packed-scene windows. `install_row180_passtables` retains the ColorPicker guard, adding `EB FC` after its `UD2` so the survey records a terminal stop without changing RIP. r18-1a and r19-b are fixtures/handoffs only. P3/P4 are not installed; P5 remains inactive.

The armed PE used **only `--arm-c11-aliases --arm-p2-c11-cont`**. C26, Next4, P3, P5, and optional observe flags were off; `SKYLINEVICE_ARM_G4_COLOR_PICKER_TARGET` was unset (G4 C17 admission off). P6 remains default-on. Fresh attaches from `D:/SkylineVice-wt/r19-integ` (the unarmed result was moved to the scratch path before readback):

```bash
PYTHONPATH=D:/SkylineVice-wt/r19-integ/tools/title-startup py -3.12 -B tools/title-startup/installers/abi/attach_ps5_arena.py D:/SkylineVice/target/ps5-boot-current/retail.exe D:/SkylineVice/target/wk-integ-r19/retail.exe --arm-c11-aliases --arm-p2-c11-cont
PYTHONPATH=D:/SkylineVice-wt/r19-integ/tools/title-startup py -3.12 -B tools/title-startup/installers/abi/attach_ps5_arena.py D:/SkylineVice/target/ps5-boot-current/retail.exe C:/Users/n1ght/AppData/Local/hermes/cache/scratch/r19-retail-unarmed.exe
```

## Byte, overlap and loader audit

The instrumented attach exactly reconstructed r18 armed (`cfe7dbbc02f5fbdb61f3222ee05aef53f6b866e9d3e1929358499bc18dc350c1`), r19 armed and r19 default. Against the r18 armed PE, **80,443 changed bytes in 6,290 ranges** were accounted for: new stock cut, removed guards, emitted code and induced relocation attributed to the respective installer, plus the attach writer for PE metadata/padding. `.svboot` and the IAT are byte-identical. `.svtext` grows by 807 virtual bytes: 2 from `install_row180_passtables`, 805 from `install_scene_retire`. Of the 3,404 incumbent retargets, 3,251 did not move, 82 moved by 2, and 71 moved by 807 bytes; there were no incumbent window/opcode/owner removals. The single new retarget brings armed r19 to 3,405 (default 3,391; r18's same 14 C11 opt-in cuts).

| Owner | Changed windows/sites (PE RVA, exclusive end) |
|---|---|
| `install_scene_retire` | `064F6D05..064F6D0C` → `100DEA76` armed |
| `attach_ps5_arena` unported-reader guards, A | `00941DBF..00941DC6`, `02F418E5..02F418EC`, `02F41979..02F41980`, `036C3F34..036C3F3B` restored to stock |
| `attach_ps5_arena` unported-reader guards, C | `0093FE51..0093FE58`, `009404D9..009404E0` restored to stock |
| `install_row180_passtables` | PE entry `02F41FDF` still jumps to `100D0A52` armed; trap at `100D0CA6` now `0F 0B EB FC`; SR-bind thunk shifted `100D0CA8 → 100D0CAA` |

All original/new instruction checks passed. **No new window overlaps**: the same three exact row-189/G5 retarget overlaps at `025E3426`, `025E3458`, `025E3483`, and the same 26 overlap pairs in the broader file-write trace (including stock/metadata writes). C26 stock windows were checked in the separate default/opt-in fixture; Next4, P3 and P5 windows were verified stock. The PE-range TSV, installer emission and patch window inventories, and `window-audit.log` are under `target/wk-integ-r19/`.

Loader readback: **807 → 807** armed arena PE imports, same order, 32 other PE imports unchanged, **zero unresolved arena imports** (also checked the default PE's 805). DLL exports **840 → 840**, same named set, **no additions or removals**. DLL imports unchanged as exact case-sensitive library/symbol multiplicities (**23 descriptors / 473 entries**); `KERNEL32.dll` and `api-ms-win-crt-math-l1-1-0.dll` ordering/hints differed. Complete COFF import/export inventories, empty `new-dll-exports.txt` and `loader-check.txt` are beside the binaries.

## Serial test matrix

`cargo test --locked --release -p PACKAGE --lib FILTER -- --test-threads=1` on RTX 5080 (counts are per invocation; overlapping filters are not summed):

| Package/filter | Passed | Ignored by filter run | Additional selected ignored/device fixtures passed |
|---|---:|---:|---:|
| `sv-frame packed_` | 2 | 0 | — |
| `sv-frame scene_retire` | 2 | 0 | — |
| arena `reader` | 17 | 0 | — |
| arena `startup_packed` | 1 | 0 | — |
| arena `passtables` | 4 | 0 | — |
| arena `smh` | 14 | 0 | — |
| arena `c08` | 19 | 2 | 2 |
| arena `row180` | 164 | 15 | 1 P2 C11 continuation, 1 C11 post-weather, 1 G4 C17 device fixture; G5's two device tests also ran in its Python runner |
| arena `startup_postgroup_p6_rows` | 6 | 0 | — |

The `sv-effects --test color_picker -- --ignored --test-threads=1` mounted FXDB test passed. All **38** serial command receipts in `test-status.tsv` are successful. This includes the 20 r18 Python fixtures and full C26 modes check (48 scratch-only windows), plus two r19 Python fixtures and the Node test. Carried-forward Python list: `row180_ph_g5`, `row180_p2_c11_cont`, `row180_post_weather`, `postgroup_p6_rows`, `row180_weathering3`, `effect_params`, `row180_smh_draw_entry`, `row180_weathering`, `row180_weathering2`, `row180_passtables`, `row180_intern_alt`, `effect_registry`, `row180_c26`, `row180_c26_planner`, `row180_c26_readers3`, `prim_rawview`, `row180_p1_settings`, `row180_p3`, `row180_p4_census`, `row180_p5_shadowzcm`. The G5 runner passed 14 Rust tests including both device cases. The new scene-retire fixture passed all seven stock spans, stock replays and native rejoins, with seven intentional `0xC000001D` reject subprocess exits (a scratch wrapper handled the ctypes/Windows exit behavior). The ColorPicker ELF fixture passed three tests; the Node fixture verified terminal UD2 does not set RIP and normal UD2 still skips. No synthetic fixture or device test is title execution.

## Lock audit, left out and residual risks

- `PACKED_SCENE` stays at the leaf of the publish/resolve paths: the `OUTPUT` generation guard ends first, creation runs through `with_startup_device` with no `PACKED_SCENE` guard held, and the final lock checks for a raced insert. The early reader clones an `Arc` by identity before the choke takes `STATE`. `lookup_packed` drops `PACKED_SCENE` before looking at `PACKED_RETIRED`; retirement alone nests `PACKED_SCENE → PACKED_RETIRED` to install tombstones. No guest call or resolver re-entry is made while either is held. `STATE` lease retirement can drop the last Vulkan `Arc`, not re-enter either registry. The new retire arm checks both cells, unpublishes companion before primary, bypasses the stock free/vcall and `+0x46` backing refcount decrements, and does not require exclusive ownership of the Vulkan target. Recording leases retain the target through completion; `STATE.targets` may keep a Color binding per image/context until a later emit or `retire_image`. The CPU shells are intentionally retained on retirement so stale identities cannot alias freed memory; repeated rebuilds accumulate those shells/tombstones.
- r18-1a/r19-b fixtures do not take pass-table `OWNER`; incumbent `OWNER → host effect registry` insertion ordering is unchanged. r18-1b only changes the ColorPicker reject tail and the default-off G4 predicate before the existing owner path; it adds no lock or reentrant callback. The r18 lock caveats (exact-root TLS `STAGED` escape, unproved unrelated nested-root re-entry, P6 observation not serialization) are unchanged; this is not a blanket audit.
- **Tinted-shadow passes not lowered.** The target is created, resolvable and eligible for the first attachment clear, but the writable `0104` shader association, RGB-only write mask preserving alpha and packed sampling precision remain open; the first real companion storage binding could stop at a pipeline-table gap. GPU consumption in the title is unverified.
- **CPU object fields remain partly inferred.** From r19-c: backing `+0x08` linear element count, `+0x0C` BPE 2, `+0x10` 2432, `+0x46` refcount 3, companion type word `0x0241` and range fields copied from the sampled view. The AVX array-base loops and long tail of identity-only readers were not walked individually. **ELF `2278A2` still dereferences `[[companion+8]+0x12]` without a null check**: native backing makes the walked path valid and registry ID 0 skips the follow-on work, but reachability and CPU field use remain static evidence. An allocation/format-capability failure still takes the original null publication path; the restored unconditional stock loads may fault instead of taking the old guards.
- **ColorPicker guard stays at ELF `02F31FDF`.** The earlier survey reached it after skips, not via a clean r19 path. CPU shell construction uses the stage as a Boolean (r19-b correction), but the dispatch/bind stages and output view are not lowered. Even zero compute counts do not remove the callback tail's view transition or its later independent graphics-context reader. Do not publish host stage pointers as console stage objects or arm the diagnostic G4 C17 path before the color/depth, alias, bind, dispatch and retire users are owned. C16 multi-mip G4 coverage is still not widened.
- Left out as in r18: C26 probe/fullscreen LUT pass plus recording/fence owner, Next4 readers/leases, P3 work beyond its detached module, P4 check-only model, P5 shadowZCM parameter wrapper/mode-1 interner, separate r17-1b raw-view arm, provider/overlay/IDA work, stash, skill edits and boot. Still open from r18: C11 null bind slots and no caller of its acquire path, C16 shell lifetime/operational reader evidence, and the possible stage-3 handshake wait. No retail menu, A/V or input claim.

## Witness-free 900-second survey — exact command, not executed

Use PowerShell 7 from `D:/SkylineVice`. The forwarding shim and runner parsed; parameters, provider paths, staged pair and unused batch name were verified offline. No extra witnesses, startup-site breakpoints, startup-join tracing or overlays.

```powershell
Remove-Item Env:SKYLINEVICE_ROW189_VEHICLE_CUTS -ErrorAction SilentlyContinue
Remove-Item Env:SKYLINEVICE_ARM_G4_COLOR_PICKER_TARGET -ErrorAction SilentlyContinue
$env:APS5_TRACE_AUDIOOUT = '1'
$env:APS5_TRACE_AUDIOOUT2 = '1'
& ./target/run-menu-batch.ps1 -Batch r19-arena-survey1 -Survey -MinRunSeconds 900 -MaxRunSeconds 900 -PrebuiltPe ./target/wk-integ-r19/retail.exe -PrebuiltDll ./target/wk-integ-r19/skylinevice_arena.dll -KernelProvider ./target/ps5-boot-native-menu-prim-boot2/libs/libkernel.prx -LibcProvider ./target/ps5-boot-native-menu-prim-boot2/libs/libc.prx -TraceAudio
```
