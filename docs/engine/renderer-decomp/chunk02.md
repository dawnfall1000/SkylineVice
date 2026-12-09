# chunk02 renderer static decompilation (7 functions)

## Structure
Seven functions share one renderer-context layout (ctx = TLS fs:[0]-0x28):
- +0x20 pending-dirty qword; +0x123B0 merged dirty (= ctx+0x20 & xmm 09AB6820 | old); +0x123B8 accumulated dirty. Entry of 71980/74A50/8DF30 merges, clears +0x20, and if dirty&0xFFFFFF8FFFFF0F00 calls FlushRetailPendingDrawState 00129BB0 (full packing; native scope in startup_state_flush.rs); otherwise runs an inlined mini-flush (user-data table slots, SH range writes 130/258, per-stage span from pass record+0x158).
- +0x121D8 current pass record (+0x50..+0x5B user-dword layout, +0x56 numeric, +0x54 descriptor-bank ptr, +0x158 stage SH record), +0x1222D primitive type (0x13 quad list), +0x4905C cached instance count, +0x49060 cached first-vertex word, +0x49064 index shift, +0x49068 draw enable (&0xE0000000), +0x12124 work-recorded byte, +0x1E6A0 dispatch-enable bits, +0x1E6A8 user-dword mirror, +0x12448 bound index object (+0x18 address, +0x8 count).
- DCB cursor struct at ctx+0x12610: begin, end, cur(+0x10), limit(+0x18, constants allocate DOWN from it), overflow callback(+0x20, DcbOutOfSpaceCallback 001399A0), cb ctx(+0x28), reserve dwords(+0x30), CondExec ptr +0x40 (ctx+0x12650... via 9422/9423), last-jump +0x50. Segment record = 80 bytes in pool 0E3BEDB0: +0x10 base, +0x18 retire stamp (-2 in flight, -1 none), +0x20 refcount, +0x48 owner.
- The rollover sequence (CbNopGetSize, DcbCondExec, DcbJump, JumpPatchSetTarget_0300, CondExecPatchSetEnd, SetNop + AcquireDcbCommandSegment body) is inlined 3x in 8DF30, 5x in 71980/74A50, 16x in 9B250, 1x in 90520/90C10. It is console command-buffer management only; no engine meaning.

## Draw ops (the real boundary)
- 8DF30 DrawIndexed(ctx, count, firstIndex, baseVertex): already native (startup_reader_draws.rs, prologue thunk).
- 74A50 DrawAuto-instanced(ctx, verts, instances, firstVertex): prim 0x13 expands to DrawIndex via g_quadListIndexObject(0E3CF370)+0x18, 6*n/4 indices. Prologue patched; per-feature owners (terrain rect, water) call through it. A general native op is missing.
- 71980 DrawIndexIndirect(ctx, argsAddr): args entry 24 bytes (stride inferred from 1AD5D0). Not natively owned.
- 9B250 pass runner: DrawIndirect x3 with args base = record+0x18 and offset index*32 (arms 9D62D, A75BE, A9EFE), 1-D dispatch ((n+63)>>6,1,1) x2, DrawIndexed arm, ACB (async compute) kick arm. Hex-Rays failed (80 KB); read from disassembly. Callers pass (effect**, passKind, batchRecord); TLS fs:-0x12C0 carries geometry ordinal.

## Constants/resource primitives
- 90520 PublishTransientShaderConstantRecord (146 callers) and 90C10 UploadAndBindTransientBufferViewDcb (36 callers): copy engine CPU data into the DCB tail and publish pointer+size (90520) or a buffer-view descriptor (90C10). Both are pure-engine-input primitives => single native owner (transient ring + buffer-view registry). Neither has a thunk today; Rust consumers read their outputs.
- AF000 AcquireDcbCommandSegment: 6 callers, all DCB open/rollover; frame-layer.

## Surprising / open
- Hex-Rays cannot decompile 9B250; arm meaning of individual step-type bits is unverified (flow only).
- 90C10's per-format switch (a6 -> hardware format dwords) not decoded case by case.
- SH range literals 130 and 258 (2 dwords) in the inlined flush: inferred as the descriptor-table pointer pair for the two stage groups; not verified against register maps.
- ecx on entry to 9B250 is not passed by the callers seen (3 args); it is inherited register state, used as flags (>>24) - treat as unverified.
- DrawIndirect arm A passes esi=idx<<5 and DcbSetBaseIndirectArgs(dcb,0,rec+0x18); stride 32 matches earlier rmap note.
