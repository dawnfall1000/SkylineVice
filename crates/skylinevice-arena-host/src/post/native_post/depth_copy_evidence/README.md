# Equal-extent PO20 depth copy evidence

Read `CONTRACT.md` first; `review.md` records independent static review and corrected gate omissions. Scope is diagnosis only. All newly committed files are below this directory; no shared renderer/shader/installer source is changed.

## Result

Selected0384AFE4 ->0026A900 chooses embedded scalar2D copy table120, not combined DS124. It copies depth **bits**, no stencil or old destination content. +18=-1 is buffer byte count; texture selector+38=0 restricts the copy to full mip0/layer0. Dispatch modifier21h enables the original dispatch. The selected keyed destination has zero metadata size, so the conditional toolkit suffix does not run.

Native route: sample actual initialized `SCENE_ATTACHMENTS[5]` DEPTH into existing `DisplaySuffixRoot` D32 attachment using the unmodified sibling full-screen helper, DONT_CARE/STORE and ALWAYS+depthWrite. No CS935, scratch, clear, illegal R32 view or invented transfer/storage usage. Exact domain for this helper is positive normal depth<=1 or+0; finite[0,1] alone does not establish arbitrary-bit equivalence. Actual source receipts and implementation remain the output consumer/parent's work.

## Reproduction (private static work only)

From this private worktree, preserving original local ELF `_decomp/ps5-retail/eboot.elf` at the pinned hash:

```bash
E=crates/skylinevice-arena-host/src/post/native_post/depth_copy_evidence
python "$E/recover.py" > target/depth-copy-recover.log
python "$E/parse_embedded.py"
CARGO_TARGET_DIR='D:/SkylineVice/.worktrees/t_40b5380a/target/static-build' cargo build -p sv-shader --features fxdb --bin disasm > target/static-build.log 2>&1
target/static-build/debug/disasm.exe target/depth-copy/stage120.sga > "$E/data/selected-isa.txt"
target/static-build/debug/disasm.exe target/depth-copy/stage124.sga > "$E/data/unselected-ds-isa.txt"
```

The shared disassembler deliberately produces an incomplete listing at PC44 for missing image_store_mip; that limitation is part of the proof, not suppressed. `finalize.py` independently decodes the missing exact store/EOP tail, pins source/native ABI, validates the stage header and freshly compiles/spirv-val checks both unmodified sibling helper stages. It runs **no** test binaries/interpreter/GPU/title. Native SDK tools are taken from `D:/VulkanSDK/1.4.363.1/Bin`.

For a fully fresh evidence refresh, first obtain the two pooled read-only query files (from the main repository's existing pool, never canonical DB):

```bash
bash D:/SkylineVice/tools/ida/query/qpool.sh D:/SkylineVice/.worktrees/t_40b5380a/target/query-copy.txt d:0851E320 d:085365E0 x:0AAFC0E0
bash D:/SkylineVice/tools/ida/query/qpool.sh D:/SkylineVice/.worktrees/t_40b5380a/target/query-deserialize.txt d:0851E830
```

`finalize.py` also needs original pooled pseudoc copies in `D:/SkylineVice/target/pseudoc` (published with hashes in data), and seven local official source files in target/spec: images/formats/copies/renderpass/textures/fragops.adoc from `KhronosGroup/Vulkan-Docs` chapters plus appendices/spirvenv.adoc, all at commit `5adf3d5f0c06dabf6c532aa263d2dcade334341a`. Exact official raw source URLs/hashes are in `data/sources.json`. docs.vulkan.org returned403; the checked fallback is the official Khronos GitHub source, not a third-party mirror. The extraction tool itself was search-only and unable to fetch page content; direct pinned-source retrieval succeeded. Full source docs and shader payloads stay local target files.

Then run `python "$E/finalize.py"`. Immutable outputs: eight original ELF instruction spans, typed numeric table receipts,125-row program join, original/pool pseudocode, native owner/ABI hashes, helper SPIR-V text+validator command receipts, nine instruction-boundary-checked queued names and per-file manifest. No DB mutation or runtime integration is performed.

Consumer `t_82a5ac51` receives this diagnosis via its existing dependency edge. Consume unequal sibling `3e63b08d` separately; this worktree only imported prior diagnostic55a2471e (local7fc9c7f4), and the actual new evidence is the final commit at this branch tip. Do not duplicate-import the diagnostic if already present.
