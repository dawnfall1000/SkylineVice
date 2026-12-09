# chunk18 (3 functions, all single-ReleaseMem phase bodies)

All three are large engine render-phase job bodies whose ONLY direct AGC import is one sceAgcCbReleaseMem (40-byte end-of-pipe label write into ctx+75280, the inline DCB of the TLS context at fs:[0]-0x28). They are `pass` layer: the body is engine CPU code over ctx primitives; the console part is just the label.

## Marker ReleaseMem (02BB3BA0 @ entry, 02DA4F70 @ entry)
- Gate: `RetailFrameProgressMarkerMagic (0E3F5374) == <build constant>` (-76731549 / -1806718503, differs per site) pushes `byte_E3F5378` into ring `ctx[+74125 + idx]`, idx = ctx[+74129]++ (u8). If the current slot byte is nonzero, emit ReleaseMem(ctx+75280, 40, 0, 1, 3, labelAddr, 1, imm32, 0,1,0,0).
- labelAddr = RendererFrameRecordingBankLabels(0E3BEE18) + 32*(18*hi32(RendererFrameRecordingBankResetWord)) + 32*ctx[+0x1E838]. imm32 is a per-site constant (0xFB6D2B63 for 02BB3BA0, 0x944FA9D9 for 02DA4F70). Meaning "frame-progress / debug marker" is inferred.
- Same shape appears in every phase job; this is a shared primitive family -> one native owner (no-op or timeline label) at the CbReleaseMem import level.

## End-of-phase label (02D73FC0 @ 02D7747x)
ReleaseMem(ctx+75280,40,0,1,0,*(rec+80),1,RendererFrameEpoch(0E7BB964),0,1,0,0), rec = low qword of xmmword_BEFBC60. Followed by RendererAggregateTicketRing (0E3BEEF8) handling: slot = ring+32*(ticketIdx&0x3F)+48, 128-bit CAS, KernelWaitEventFlag on event flags at ring+2096+8*n, then link rec into ring slot list (+16) and ctx+75264 chain. This CPU code waits on label retirement, so a native replacement must advance the epoch/ticket (sched owner), not just drop the write.

## Structure notes
- Deferred operation array: ctx+75408, stride 24 bytes, group key = dword>>30; ProcessDeferredRendererOperations(ctx+75280, base+24*start, count) is called per group (000227E0, already named, installer attach_ps5_reader_deferred.py).
- Phase job registration: BuildDrawList functions enqueue thunks: 019113C0->02D73FB0 (type 18, at 01911471), 01916C90->02DA4F60 (type 30, at 01916D20), 01912110->02BB3B70 (type 36, at 019121A0). 02BB3BA0 is also called directly from 0113C964 (regular callback) and 05308CA5 (alternate finish) under RetailDecorationBlendManager+1684 CAS guard.
- 02D73FC0 builds E3CF390[ctx idx] interface (vtbl 0A3DC2C8 gfx/0A3DC5E8 compute, ctx at +8); Rust planner doc covers it.

## Unknown / open
- Exact semantics of ReleaseMem arg 5 (3 vs 0) and arg 2 (40): sdk-level; inferred as cache/EOP policy, not verified.
- What reads the bank labels on console (likely debug/GPU-timing); not traced. Whether anything CPU-side polls them besides the ticket ring: unknown.
- Phase 18/30 names are rmap inferences.
