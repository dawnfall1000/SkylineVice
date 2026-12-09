# Chunk 24: probe and stochastic-reflection pass recorders

All five are engine pass recorders despite the `grcore.context` module label.
The ten direct AGC calls are all `sceAgcCbReleaseMem` at PLT `08F68F40`.
Their common addressing identifies frame-progress writes, not the actual dispatches.

## Shared layout and call paths

- The console context comes from TLS `fs:[0]-0x28`. The release target is the
  command buffer at context +75280; the marker stack is at +74125 with depth
  byte +74129. Destination is `RendererFrameRecordingBankLabels` plus 32 bytes
  per slot, indexed by `18*high32(reset_word) + context_slot` (slot at +0x1E838).
  Calls pass `40,0,1,3` before the address and `1,marker` after it. Do not copy
  packet arguments into a Vulkan timeline or assume these progress markers
  express the actual inter-pass resource hazards.
- Main-view callback `0369E580` jumps to `0369E590`; `01912260` supplies it to the
  render-job queue at `019122F0`. The corresponding red-dot callback is
  `03256CA0 -> 03256CB0`, supplied by `01917080` at `01917124`. Both enqueue
  functions appear in phase vtable slot +0x70 (`0A1BAB80` / `0A1BBAD0`).
  `065153B0` is also called inside the red-dot job at `03258012`. Thus three
  direct body callers do not imply three independent scheduler roots.
- Caller evidence: cached chunk decompiles, wrapper in
  `target/rmap/lighting/pseudo/06335820.c`, ELF call sites in
  `target/rmap/present/elf_dump`, and phase callback references in
  `target/rmap/agc-device/raw/fdrefs.tsv`. These covered the caller walk without
  running the pooled IDA script, which writes logs/locks outside the allowed dirs.

## Engine boundaries and retained CPU work

- `06321EC0`: proposed probe-compute name. Gate `0B3F2F53==1`, rotating constants
  row 43, and known indirect-light-probe object `0B3F2D08` connect the recorder
  to the probe family; individual kernels are not named. Several indirect
  dispatches use 32-byte-spaced argument offsets; preserve argument producers.
- `0632D750`: view index `a1` is published to TLS before gates; weapon job passes
  1 and nested body passes 2. Compute stages use selected resources and pass
  sizes; keep the view store even if SR is disabled.
- `06335820 -> 0632F110`: wrapper writes TLS flags before checking master and
  `0B3F3E90`, then selects constants rows 47/48/49 and one of two view-data layouts
  (selector at +0x716), before passing view-index <3 to trace. Body prep, trace,
  light variants and C08 GPU-written readback must stay ordered. The C08 reader
  UD2 is not a trace implementation.
- `06333430`: shader-technique lookup uses metadata at effect +0xC68 and
  24-byte descriptor rows at +0xC70, with variant base `(word>>15)&0x1FF`.
  The upscale label and `DrawAuto(3,0)` establish fullscreen draw after indirect
  compute arms. Do not infer the meaning of each upscale table enum yet.
- `06335980`: evaluate light mask/count eligibility before lowering the body;
  runtime only tests bit 0 here, unlike the exact-1 checks elsewhere in SR.

## Coverage and open evidence

The chunk's `patched_sites=0` does not mean all five bodies are unpatched:
`cutcensus.tsv` contains probe resource, SR trace/C08 and denoise reader cuts
inside the ranges, but no patch to any of the ten release sites. The startup
SR enable override is a gate, not evidence that these nodes record native work.
Reuse existing resource registries and matched `sv-rt` shader lowerings; add
probe-pass and shared view-scoped SR recording, not an AGC packet adapter.
Remaining gaps: exact selected SR trace stage and its producer-to-consumer
image/buffer map, denoise variant target roles, and the per-kernel probe mapping.
No runtime behavior verified.
