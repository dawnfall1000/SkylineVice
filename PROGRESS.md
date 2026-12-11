# SkylineVice progress

> **Audio provenance note (December 10, 2026):** the dated r188 “with audio” observations below predate removal of the Kyty audio layer; they do not certify playback through the current native `sv-audio` / SDL3 owner. The dated status/patch counts are historical. See [current audio architecture](docs/engine/audio-native/README.md) and [consolidated verification](docs/engine/audio-native/verification.md) for measured coverage and unresolved acceptance gates.

Format: status header (at most 15 lines), open items, then a dated log, newest first, one entry of at most 6 lines. Long write-ups go to a handoff or a doc and are linked. Evidence that exists only under `target/` is named as such; nothing may live only there (see [AGENTS.md](AGENTS.md)). Older log: [docs/history/progress-until-2026-12-06.md](docs/history/progress-until-2026-12-06.md).

## Status (2026-12-11)

- **Goal:** in-game 3D rendering through normal title startup in a visible Windows window, native Rust/Vulkan renderer at the engine boundary, title audio, SDL3 input.
- **Base:** KytyPS5 (`third_party/KytyPS5`, pinned `d3e3251`, patches `tools/kyty/patches/`). All work merged to `main` on 2026-12-11 (integration branch `integ/final`); worktrees and merged branches removed.
- **Last boot:** r452a: landing, 450-frame intro, loading, world loading; the world frame now begins (job 62 `06F684C0` stock) and ends (job 64 `06F705E0` stock). Stop: UD2 stamp at `0131FDAA` (post-default root map inside job 62).
- **Root cause of the old frame-end stall:** the native frame-graph dispatcher skipped the world frame begin/end jobs 62/64. See [stall-frame-end.md](docs/engine/boundary-coverage/stall-frame-end.md).
- **Next:** [batch2-open-findings.md](docs/engine/boundary-coverage/batch2-open-findings.md): post-default roots migration to the shared bank-ring owners, type-62 body null-context reads, review findings of the batch-2 branches, Scaleform mask owner at `022ED9F0`.
- **Kanban:** board `native-renderer`; director comments on each card hold the diagnoses.

## Open items

- No draw samples a streamed texture yet (pixels unverified); engine format `0x0B` is unmapped.
- The frame runs at about 27 fps on the loading screen.
- Stock Kyty itself dies on the title watchdog after the loading artwork, so there is no stock reference beyond it.
- Streaming-thread RPF9 mount vptr corruption seen once, not reproduced in r77a-g (`target/wk-r77-stream/handoff.md`; [notes](docs/history/ps5-kyty-r77-stream-faults.md)).
- Two Storage-role `0x76` depth-plane requests are lowered as read-only views (unproven).
- Stock PE regeneration still needs AnyPS5 (`target/ps5-boot-current/retail.exe` is the attach input); a Kyty-native ELF-to-plan path does not exist yet.
- AnyPS5-era witness/cdb tooling is still in the tree until the deletion pass.

## Log

### 2026-12-11 (r440-r452)
- Frame-end stall root-caused: world frames are the job list 62 (begin, `RunInitialFrameSetup` at `06F684EA`) ... 64 (end); the native dispatcher skipped both. Fixed in steps: type 64 head cuts, null-context `RendererCopyRegion` on the active recording, grid-root copies via the root front, stock camera ops without a native primary, type 62 stock with the non-admitted begin.
- Kyty HLE import tracer (`tools/kyty/trace/svtrace_hle.py`, Kyty `src/trace`) used for the diagnosis; cdb snapshots retired for stalls.
- Batch 2 (compute-item scope handoff, constants by return VA, slot-ref continuations, hair/decal regions, Scaleform mask) implemented and independently reviewed; open findings in [batch2-open-findings.md](docs/engine/boundary-coverage/batch2-open-findings.md).
- Contracts: [null-ctx constants/release](docs/engine/boundary-coverage/contracts/null-ctx-constants-and-release.md), [hair 025FE830 + Scaleform mask](docs/engine/boundary-coverage/contracts/hair-025FE830-and-scaleform-mask-gaps.md).

### 2026-12-08 (r205 and later)
- Cut rework decided; phase 1 merged: `025D58D0` grid buffer, `0135DB40`/`014CCAA0` buffer views, `0386A690`/`01BC6540`/`0386BC10` keyed targets, `01BCBCD0` family texture admit by engine arguments for every caller. Census: 4276 patched sites before the rework. [Design](docs/design/renderer-cut-rework.md).
- Docs restructured into `docs/design`, `docs/howto`, `docs/engine`, `docs/history`; index in [docs/README.md](docs/README.md).

### 2026-12-08 (r188, integ/r77)
- Boot r188: landing screen, intro movie with audio, loading screen drawn natively. Then the title loads world content: streamed textures (native owner `0133FEE0`, resident mips only, tile modes 0/5/9 checked against a Kyty tiler oracle), first world model, fragments and particle assets (1141 native textures in one asset), about 140 shader effects.
- Changes of the day: legacy descriptor pools created natively at the device stage; most state-shape guards removed ("Let the game's code run"); render-buffer index `0E6B6FEC` honoured; frame cursor adoption; Timeline scheduler and the queued Scaleform route (`00507400` -> `00512B40`) run; engine sampler state used as published; effect name pointer at `+0xD08`; pipeline warm-up primitives (`08541150`, `025280D0`, `025242C0`) return empty for native effects.
- Stop: row-180 u16 lanes (see status).

### 2026-12-08 (r152): stock streaming allocator over a native libSceAmpr provider
- Native streaming owner, AppApr bank, scratch admission and the header/payload/TXD/FXDB read lanes retired. The title's AMPR stage `08544375..085443CE`, buddy allocator, AppApr bank `06F65748` and every streamed read run as stock title code.
- The title's 23 libSceAmpr / libkernel APR PLT entries go to `sv_stream_bridge::ampr_provider` (one reserved `0x617000000` window, commit/decommit residency, APR reads on a bounded IOCP). Traps `002EDA8A`, `002EDB0A`, `0219A830`, `08AE8BC0` gone.
- [AMPR memory](docs/engine/ps5-ampr-memory.md#native-ampr-provider-r152); `target/wk-r152-stockstream/handoff.md`.

### 2026-12-07 (r77g, Kyty base switch landed)
- Normal boot r77g with the 1.002 package (eboot equals ELF `8864ed04...` apart from the SELF magic): startup group drained, lifecycle stage 3 published, row 252 placed the first post-group transient slot natively (493 resources, 1357 views, 10 aliased). Sampler table `[0E3BECD0]` became a native registry.
- Stop then: regular frame begin refused because the title epoch (390) skipped past the last native receipt (387) (`startup_output.rs:2231`); worker `r77/frameseq` owned it.
- KytyPS5 vendored at `third_party/KytyPS5`; AnyPS5 is no longer the executing base.
