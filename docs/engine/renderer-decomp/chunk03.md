# chunk03 narrative (5 functions, all large)
Only 5 functions in chunk03; 4 are grcore.context primitives, 1 a pass owner.

## Structure
- ctx = thread-local ptr at fs:[-0x28] (`__readfsqword(0)-40`). Offsets seen: +0x20 dirty-slot mask, +0x10 current shader/pass object, +0x121B0 (74160) ACB state, +0x12610 (75280) DCB state {begin,end,cur(+16),tail(+24),callback(+32),cbarg,reserve dword(+48)}, +0x1E5xx (124560..124712) deferred-op array (24-byte records at +75408, count at +124560), +0x1E7A8 (124584) SH user-data reg shadow.
- Command segments: global doubly-linked CommandSegmentFreeList (head sentinel CommandSegmentFreeListHead, lock CommandSegmentPoolLock). Node: +0 prev,+8 next,+0x10 base,+0x18 retire stamp (-1 free now, -2 pending, else GPU label), +0x20/0x24 counters, +0x28 epoch word,+0x38 chain, +0x40 owner ctx, +0x48 epoch dword, +0x4C flag byte(bit0 = 'GPU-stamped'). Segment size CommandSegmentSize. Reserved tail = Nop+event-write+acquire-mem packets, 128-aligned.
- GPU label scheme: g_gpuLabelLastIssued (56-bit seq | epoch byte), g_gpuLabelBase; SubmitRendererCommandSpan stamps segments with seq+1; IsRendererStampComplete compares against it. This is console fence logic; maps to a timeline semaphore.
- Pass entry (32 bytes) in technique at +0x20, count at +0x1C: +8 pass object, +0x10 u16 (low5 slotA, >>5 slotB, all-ones=-1), +0x12 u16 variant mask, +0x14 u32 mode mask, +0x1C u16 flags (0xC,0x400,0x800 tested), +0x1E u16.
- Pass-run state block (a8): +0 pre callback, +8 post callback, +0x10..: mode/args; run through pass->vtbl+0x30(pass, a8+16).
- Slot table: ctx+29632+64*idx records (+8 size>>4, +12 flags, +24 ptr); ctx+21824+8*idx pointers; ctx+56000+8*idx last-bound DCB payload ptr (segment refcount at node+0x20, 80-byte nodes in RendererLegacyStorageBaseInput table).

## Findings
- AF2A0 imports contain NO draw packet. Only CbDispatch(1,1,1) (conditional on ctx+0x1E720 bit0) and sync/state packets, so name 'ComputeDispatchStateFlush' is misleading: draws/dispatches are emitted by the pass objects through vtbl+0x30. It is the generic 'run technique pass list' primitive (20+ callers in phase-job family 011E5B70..011FE4A0, ~46 sites, >30 => primitive).
- B55E0's decompile contains an inlined copy of the same state-flush scaffolding as AF2A0 (deferred-op sort/drain by class>>30, SetShRegistersIndirect, CbDispatch(1,1,1), rollover check).
- B55E0 active arm uploads 100/228/0x1434-byte emitter records through RendererCopyRegion; existing Rust module lowers only cold + zero-emitter arms.
- B4DF0 is reached via vtable 0A3DC5E8+0xB8 (RELA), so static callers are incomplete; true callers = virtual users of DCB-interface slot 23.
- SubmitRendererCommandSpan recurses via pending bootstrap-context work (byte E3BEB78 / ctx+12 flag).

## Open questions
- Full caller list of AF2A0 is truncated in header ('...'); family only characterised.
- Meaning of a2 mode enum (0..7) and which pass objects implement vtbl+0x30 (need vtable census of pass object classes).
- B4DF0 consumers of slot table at the draw-time flush not read here.
- B55E0 active arm never observed in stock menu boot.
Raw decompile dumps left in out/_af.c,_b5.c,_sb.c (scratch).
