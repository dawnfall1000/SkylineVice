# Chunk 23: main-view indirect-probe compute passes

Nine engine pass bodies share one main-view scheduled job. The only AGC import directly present in these bodies is `sceAgcCbReleaseMem` (14 calls). The actual compute is recorded through direct and indirect context helpers, after inlined binding and effect selection. The import census alone substantially undercounts the GPU work here.

## Caller walk

- `SchedulerRegistryLoop_View_68_70_78_80@0627DFA0` calls the phase vslot `+0x70` at `0627E283`; the main-view vtable relocation `0A1BABF0` targets `ViewObject_Slot70_EnqueueFrameJob@01912260`. See pooled decompiles and `target/census/r33-gates-z3.tsv` for the registry/vtable join.
- `01912260` writes the queued 48-byte record: `+0` optional viewport, `+8` callback `0369E580`, `+0x10` view, `+0x18` type word `0x100000000`, `+0x20` sequence, `+0x28` zero. Queue ring is at queue object `+0x50`.
- `0369E580` jumps to `MainViewRenderPhase_ExecuteJob@0369E590` (itself one of the 217). That job owns the inter-pass order. The enqueue method handles CPU scheduling, not GPU encoding, and is not the replacement site.
- `036AC915..036AC933` and `036AC97C..036AC99A` repeat the same ordered calls on either side of the optional hook path: RT-scene prep, other stages, `0x2C0` dispatch, scene dispatch pair, laser-indirect pass, then `0631DBA0`. Several pass calls do not set up fresh argument registers; the apparent Hex-Rays `a1..a7` signatures are not sufficient evidence for engine ABI.

## Shared layout and edges

- `0B3F2F53` must equal 1 on active paths of all nine. `063195A0` and `0631D1A0` additionally inspect the laser-manager candidate at `0BED1BF8`: manager/list validity and work at `+0x9C`, `+0xAC` or the nested `+0xD8 -> +0x114` record. `0631D1A0` computes 3D groups from globals `0B3F06E0/06E8`, followed by a singleton dispatch.
- `0B3F0700` indexes arrays of qword resource records. `0B3F2360` selects a technique: a dword from effect `+0xC68` gives the base pass index in bits 15..23; `+0xC70` holds 24-byte pass records. Pass selection and engine-resource pointers appear before console binding; the exact kernel names and descriptor semantic map are still open.
- Typical binding selector `0B3F2D48`: nonzero u16, row `>>2`, lane `&3`. The body writes the associated record address `0B3F2D08` to `ctx+0x5540+8*row`, sets `ctx+0x20` dirty bits, then clears a word at `ctx+0x7080+2*row`. This is inlined console-context state, not just a call that can be swapped underneath untouched CPU code.
- Indirect choke point `00923CB0` consumes context, argument resource and byte offset; the `0x280` call is at `0631876F`. `0B3F2368` also supplies the `0x2C0` launch. Some other slots recur in one chain (`0x1E0`, `0x240`); distinct visits may have different producers and must not be collapsed.
- Direct compute choke point `00920B80` has a menu-emitter hook, but that is not proof it serves these effects. No chunk pass entry, incoming call or release site is patched in `cutcensus.tsv`; five internal RIP-load patches are reader fences, not pass owners.
- ReleaseMem runs against `ctx+0x12610`, with event `0x28`, common mode arguments `0/1/3`, and a 32-byte-stride label indexed by `18*bank + ctx recording index`. The label data is a pass-specific progress ID. The level selectors at `ctx+0x1218D` and `ctx+0x12191`, and `RetailFrameProgressMarkerMagic`, gate instrumentation. No resource address is freed by these sites. Exact host polling/ordering requirements for the progress labels were not re-derived.
- Context is loaded from `fs:[0]-0x28`; access bookkeeping and rollover interleave with dispatches. Native bindings should look up engine records in the shared registries, not consume the legacy encoded slots or emulate the DCB.

## Native worklist and limits

- Keep sequencing and stock CPU preparation. Add a shared indirect compute lane taking engine argument-buffer identity, byte offset, selected pipeline and bound resources, with storage-write to indirect-command-read synchronization. Keep direct compute in the shared emitter once these shader recipes are available.
- Recover the RT-scene prep/auxiliary inputs and output dependencies once; share their native implementation across the general and laser-gated pass variants. Existing deferred/tiled/indirect buffer owners supply candidate resources, not ownership of these dispatch chains.
- Separate progress instrumentation from real workload dependencies. Use native markers or ordered native publication as the actual reader contract requires, not a ReleaseMem shim; do not infer that an instrumentation write is the data dependency for a shader pass.
- Biggest unknown: mapping selected pass rows to actual kernels and tracking producer/consumer ranges for the GPU-written argument slots and bound resources. No runtime, builds, tests or canonical IDA edits were performed.
