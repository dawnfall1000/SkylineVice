# Chunk 25 — retail renderer, static only

Nine functions: five context helpers and four render passes. Addresses are ELF VAs. “Observed” in the TSV means read in static evidence, not executed. Source and staged coverage are distinct: the chunk's `patched_sites` counts AGC sites, while the cut census also records prologue and global-read rewrites.

## Scheduled compute

`RunScheduledComputeItemJob` is loaded at `014A7DE5` and calls `BuildScheduledComputeItemBatches`; the builder has a legitimate zero-work gate on owner `+0x196` and two paths into `0634E710`. The descriptor selects a pipeline by `+4`, has active state at `+8`, first/end at `+0xC/+0x10`, and 16-byte-record count/base at `+0x40/+0x48`. It carries the indirect triplet by pointer at `+0x58`. The first dispatch rounds the range up by 64; the indirect dispatch and direct dispatch both require ctx `+0x1E240` bit 0. Retirement is stock state, also on the early return: qword `+8 = FFFFFFFF00000000`, dword `+0x10 = 0`.

`063EE7A0` is a separate one-workgroup phase, not another name for the indirect dispatch. The batch helper calls it with the optional indirect buffer address, but the builder calls it directly too. Keep this phase in the production native resolver for both routes. The staged entry hook and generic resolver interface exist; the source scan found only test implementations of `AcbDispatchResolver`. Confirm the translated per-pipeline contract before enabling the stream.

## Graphics context and shader data

`0633FF90` tests record flags `0x800/0x1000` at byte offset `+0x123`. The split path uses records at `+0xD0/+0xD8`, and the two optional semantics at `0E3D03EA/EC` each allocate and bind an inline dword initialized to `-1`. The DCB overflow path closes the old conditional packet (or NOPs an empty block), chains spans, and reopens the condition. That packet machinery is not a native owner. The two inline dwords' producer/consumer semantics and condition polarity remain unknown; do not assume one word controls the other or that a native predicate is always appropriate.

`063EF070/063EF260` share slot computation, dirty minima, and paired command-segment release. `001AD5D0` supplies a legacy-storage-relative offset and shift for the indirect draw path; it also clears the slot on the alternative branch and following temporary use. The upward walk reaches billboard draw-record translation `063487D0` and a second record family `063509E0` through `001A8C70` and its `06348130/06348480` helpers. Lower the buffer-range/scale meaning before offset packing; neither raw register ranges nor encoded addresses should become the Vulkan API.

## Pass and sync separation

`063374A0` is shared across main/first-person phase contexts and the alternate-view subpass block. It uses SR/light gates, common RT bindings and multiple indirect compute dispatches. `0633B210` supplies the weathering driver with tracked record/alias inputs; the immediate AGC release is not the weathering compute pass. `06511AC0` similarly emits a progress-marker release ahead of target and technique work. All three marker paths use the context's `+0x12191` index and `+0x1218D` flag array, and bank labels distinct from the job objects below.

In `065153B0`, the wait and release do **not** demonstrably target the same label. The low and high job pointers of the pair at `0B3D3588` are loaded separately, then each accesses its own `+0x50` address. Wait and release list heads are ctx `+0x48BE0` and `+0x48BE8`. The staged wait owner does not prove the unpatched release's writer/consumer pairing; recover external participants before substituting a native timeline edge. This block also resolves water microgeometry and calls several SR phases; do not replace the entire view job merely to eliminate the two packet calls.

Main-view thunk `0369E580` is loaded by `01912260`; first-person thunk `03256CA0` by `01917080`. The supplied `0369E590` Hex-Rays body failed; its call edges come from IDA xrefs, not a recovered caller argument layout. No title, build, tests or canonical IDA edits were performed.
