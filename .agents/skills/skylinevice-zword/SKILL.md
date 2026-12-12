---
name: skylinevice-zword
description: Trace SkylineVice PS5 engine producers, interpret Zword pseudo-C, check guest instruction bytes and prepare canonical IDA evidence. Use for static mapping, boot-stop diagnosis and analysis handoffs.
---

# SkylineVice Zword

From the repository root, resolve the guest ELF VA in the reviewed text. For a live PC, use the actual stage and module mapping first. A thunk belongs to its installer. Keep Scarlett VAs and shader offsets separate.

```powershell
py -3.12 -B tools/zword/retail.py lookup 0009D074 --chars 240
py -3.12 -B tools/zword/retail.py decompile 0009B250 --find c78 --lines 4
py -3.12 -B tools/zword/retail.py site 0009D074 --length 12
```

- Use compact MCP for interactive work. Reuse the [retail binary ID and paging recipe](../../../docs/howto/zword.md#compact-mcp). Start at an established entry. Follow one caller, branch or consumer at a time. Page with `read_decompilation` using the returned artifact ID. For partial results, read pinned diagnostics and check the exact instruction. A source may be absent on synthetic lines.
- With CLI access, `lookup` and `site` also work at interior sites. Use the containing function for `decompile`. Keep local output in `target/zword/ps5-retail`. Cross-check gaps against Hex-Rays and pooled IDA queries. Do not copy a database for each worker.
- For renderer changes trace upward from each stop to the highest practical shared operation before console preparation. Map the original decision, data origins, GPU dependencies and return path. Check for an existing Vulkan owner before writing a new adapter. Apply the [renderer development rule](../../../AGENTS.md#development-rule-for-renderer-work). Get the operation working before AGC, then optimize down the chain. Record the observed consumer result and any missing verification. Retain layout and access evidence for correctness checks now and for profiling the working path later.
- Trace the producer's engine inputs, guard, publication, consumer, lifetime and original continuation. Check the ELF against the installed cut before claiming coverage. Separate inferred arguments, static edges and runtime observations.
- Hand off the build, VA, artifact and graph IDs, analysis status, decisive bytes, unresolved edges and proposed `va name kind comment` rows. The canonical writer publishes and verifies the IDA batch, refreshes the text, affected pseudo-C and pool, then runs `py -3.12 -B tools/zword/retail.py sync` once.
