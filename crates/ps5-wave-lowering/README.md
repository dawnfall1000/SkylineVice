# Paired Wave32 mask lowering

`wave64.glsl` is a source fragment for a runtime shader specializer. Include or splice it after the compute shader's GLSL version declaration. It represents a logical Wave64 mask as `uvec2(low, high)`. It supplies a paired ballot, AND-and-save EXEC with SCC, population count, seeded low/high masked counts, and exclusive rank for ordered compaction.

Use a 1,024 × 1 × 1 local size and require full 32-lane subgroups at pipeline creation. Check compute basic and ballot support, subgroup size control and full-subgroup features, required subgroup size support for compute, and workgroup limits including at least 32 subgroups. The fragment uses 128 bytes of workgroup shared memory.

Use `wave64LocalIndex()` consistently for modeled title local IDs and work-item indexing. Consecutive subgroup IDs form a logical wave and native lane order defines its lower and upper halves. Vulkan permits a separate ordering for `gl_LocalInvocationIndex`. A specialization that depends on local IDs must remap those uses together. [Vulkan subgroup invocation ID](https://docs.vulkan.org/refpages/latest/refpages/source/SubgroupLocalInvocationId.html)

Every invocation in the workgroup must reach each ballot in the same dynamic order, including lanes with a clear logical EXEC bit. Pass a predicate gated by incoming EXEC when the source operation requires that gating. Keep side effects predicated and restore EXEC from the saved words where required. The first workgroup barrier publishes both halves. The second protects the slots from reuse by another ballot. Ballot operands and masked-count seeds are independent. The high count passes the seed through in lanes 0–31, and the low count includes all set low-half bits in lanes 32–63. Exclusive ranks preserve lane order within each logical wave. Reservation and ordering among logical waves belong to the calling pass. [AMD RDNA 2 ISA, masked bit counts](https://gpuopen.com/download/rdna2-shader-instruction-set-architecture.pdf)

## Synthetic GPU probe

From this directory, with Rust, the Vulkan loader, and `glslangValidator` available, run:

```powershell
cargo build --locked
glslangValidator -V --target-env vulkan1.2 -o target/probe.spv probe.comp
cargo run --locked -- target/probe.spv
```

The probe uses Vulkan 1.3 and coherent host-visible storage. Two workgroups execute two ballots apiece with different masks in each round and across neighboring waves. It compares all 4,096 lane records against a CPU oracle that enumerates active lanes, then checks all 64 ordered compacted spans, including untouched trailing slots. The vectors include empty EXEC, empty ballot, full masks, lanes 31/32, either half empty, lane 63, a 37-lane tail, sparse intersections, and seeds that wrap at 32 bits. The probe passed on a GeForce RTX 5080 with driver 621.40. Three separately compiled mutations failed as expected when they discarded the partner ballot, the high count, or the low-half contribution to upper-lane ranks.

## Retail evidence

The local retail ELF, `_decomp/ps5-retail/eboot.elf`, has GNU build ID `8d2338629621776ae3ca83c425327f4900000000`, entry VA `0x4366790`, and SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. These identify the ELF. The shader-record locations below belong to the archive address space, and the ELF caller and consumer for these records remain unresolved here.

The read-only census reproduced SHA-256 `c580dff0b45d139e147196f571cb6c103cc824c9320b5f154a774d14e7f0e788` for `Z:/Games/GTAVIPS5/shaders.rpf` and reproduced both record locations, payload hashes, modifier `0x0001`, and local size 1,024 × 1 × 1. Instruction offsets come from the decoder evidence in the shader census notes. [Census and decoder evidence](../../docs/engine/ps5-shaders.md)

| Record | Marker file offset | Payload file offset | AND-save EXEC PC | Mask popcount PC | High masked-count PC | Low masked-count PC |
|---|---:|---:|---:|---:|---:|---:|
| `vfx_triangleClip:CS_CollectTriangles_1b1466d3_Wrapped` | `0xdbd1420` | `0xdbd1560` | `+0x1250` | `+0x125c` | `+0x1290` | `+0x12b4` |
| `vfx_triangleClip:CS_CollectTriangles_Meshlets_1b1466d3_Wrapped` | `0xdbd2dfa` | `0xdbd2f3a` | `+0x1574` | `+0x1580` | `+0x15b0` | `+0x15e4` |

PCs are byte offsets from payload start. The respective payload SHA-256 values are `5721ba81c38a42caf720583070dcf39cda72e55310906a19d656ffdf6571b499` and `0aeeb380dafed2fc0deee4963edc1f94eec8aef63d01cd05ed2006bc48e24682`.

The existing collector fixture starts after classification and ranks each native subgroup independently. The paired probe measures mask and rank behavior on synthetic data. Full shader specialization still requires recovering each instruction's operands and control flow, verifying the title's lane mapping, and joining the pass to the engine's inputs, allocator, dispatch, and consumers. [Existing probe shader](../../shaders/collector.comp) · [Existing host verification](../../src/collector.rs) · [Scarlett comparison evidence](../../docs/history/producer-evidence.md#wave32--trianglecollection-pass-0)
