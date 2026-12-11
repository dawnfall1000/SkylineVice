# Independent review and correction receipt

Independent Reviewer-Claude (`sa-0-6075571a`, synchronous read-only review) checked CPU RIP targets/branches, original shader dmask/registers/no-destination-load, baked sampler, lowerer preservation instruction, native destination format/usage and the proposed Vulkan publication path. It reported no illegal Vulkan usage and no original CPU/ISA mismatches.

It requested two P1 and four P2 corrections. All are addressed in this artifact:

| Finding | Disposition |
|---|---|
| P1: cited metadata/logs/spans/names not yet packaged | `data/receipt.json`, seven CPU spans, build/run logs, spec source receipt and eight-row `names-queue.tsv` are now tracked. Original review happened before packaging. File manifest seals actual bytes. |
| P1: closure wording too broad for equal extent | Disposition is explicitly selected CS935/unequal extent only; equal copy remains RefuseOutput. Real prerequisite t_40b5380a was created and linked to consumer t_82a5ac51, with original call/record/format evidence and precise missing proof. Parent must choose actual branch, never change extents to avoid it. |
| P2: missing depth-format side branch | Added original `03FD1862..186B` span, verified seed `[2,0,15,0]` and request byte+18h=1 branch/rejoin. |
| P2: candidate ABI not in baseline | Contract pins candidate59d68f38 / blob a9b7845ac9fccf05f647c491c4ed367e026d8d3c and consumer duplicate3e1c0f11; explicitly not a compiled ABI or implemented baseline safeguard. |
| P2: omitted post-dispatch scheduling branch | Added full B542..B602 and B99A..B9C8 original spans; documented flush/rejoin, not prior image writer/fence. |
| P2: min-extent one unproved | Added03838AB2..AC4 producer and resolved literal u16=1 assertion; no inferred constant. |

Reproduction was rerun after these corrections: all eleven external tool commands exited0; original CS935 lower+spirv-val, byte identity to prior diagnostic, no-read R32f diagnostic module, and both native helper stages passed their stated static checks. No test, GPU, window or title was executed; no canonical DB was modified. A diagnostic SPIR-V surgery is not a production shared-lowerer implementation or a numerical GPU-equivalence test.
