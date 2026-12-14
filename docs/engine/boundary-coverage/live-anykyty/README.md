# Live renderer paths from the AnyKyty reference (2026-12-14)

Stock title code on AnyKyty ([setup](../../../../tools/anykyty/README.md)), run5: user save "Blood Sweat and Gear" (76 %, 12/08) loaded into the city, about 10 minutes from launch including loading and the first world frames, cold shader cache (0.6-30 fps). Same ELF as the canonical IDA database (`8864ed04...`); PE RVA = ELF VA + `0x10000`.

Two traces, both from the patched AnyPS5 libc call tracer:

- `.sites`: every console import call (libSceAgc, libSceAgcDriver, libSceVideoOut, libSceAmpr) counted per return address. Exact.
- `.stack`: every 5 ms all threads are suspended; the game-code rip and every stack word that points just after a call instruction in game code are counted. A rip sample is exact (the function executes); a stack word can be stale, so stack-only evidence is a lead.

## Uncovered r54 entries against the live run

[run5-uncovered-entries.tsv](run5-uncovered-entries.tsv) classifies the 416 entries behind the 2,320 uncovered sites of [r54wide-sites.tsv](../r54wide-sites.tsv); [run5-uncovered-sites.tsv](run5-uncovered-sites.tsv) lists every site.

| Evidence | Entries | Uncovered sites |
| --- | ---: | ---: |
| `executing`: the entry's own body was the sampled rip | 116 | 735 |
| `on-stack`: only a stack word inside the body or after the site | 46 | 476 |
| `not-seen` in this run | 254 | 1,109 |

`executing` entries run in the city on stock code and need native owners (or a verified stock-CPU classification) for in-game rendering. `not-seen` entries did not run in this scene: they are candidates for later, not proof of dead code (rare passes, other scenes, menus and short calls can be missed by a 5 ms sampler).

## Console calls the static census does not count

[run5-console-sites.tsv](run5-console-sites.tsv): 950 live import call sites in 248 functions. 345 of them in 128 functions are not in `target/rdecomp/agc-callsites.tsv`, because they call small wrappers that tail-jump to the PLT (for example `RetailComputeContextDispatch 002272E0` to `sceAgcCbDispatch`). The largest: `MainViewRenderPhase_ExecuteJob 0369E590` (41 such sites; it is also the caller of 538 uncovered r54 sites and executes in the city), the indirect probe and SR trace compute recorders (`0631A4D0`, `06321EC0`, `063144E0`, `0631E720`, `0632F110`, `063051F0`, `06308CA0`), `RenderFrameWithTemporalReconstruction 03837D00` (caller of 453 uncovered sites) and `DeferredTiled_FrameLighting 062F6D30`. The static census must follow these wrappers.

Reproduce: `py -3.12 -I tools/census/live_uncovered.py <run>.calls.stack <prefix>` and `py -3.12 -I tools/census/live_agc_sites.py <run>.calls.sites <out.tsv>`.

## Census follow-up

[tools/census/console_callsites.py](../../../../tools/census/console_callsites.py) rescans the ELF for console calls including functions that reach a PLT entry by a tail jump anywhere in their body (transitively). Result [console-callsites.tsv](../console-callsites.tsv): 2,457 direct sites and 505 sites through 25 tail-jump wrappers (for example `RecordScheduledItemComputeDispatch 00920B80`, whose tail at `00920C94` jumps to `sceAgcCbDispatch`). Every live console site of run5 is now in the static census.

## Full run5 (24 minutes)

The game exited cleanly after 1,467 s. The full trace ([entries](run5final-uncovered-entries.tsv), [sites](run5final-uncovered-sites.tsv)) raises the counts (the import-site file was cut short by the exit, so [run5-console-sites.tsv](run5-console-sites.tsv) stays the console reference): 155 executing entries (880 uncovered sites), 55 on-stack only, 206 not seen. The 40-chunk backwalk was dispatched on the 10-minute snapshot; entries new in the full run get a second wave.
