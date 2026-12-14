---
name: skylinevice-native-compute-cut
description: Use when implementing a checked native compute cut.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [skylinevice, compute, vulkan]
    related_skills: [skylinevice-retail-boot, vulkan-encyclopedia]
---

Start PS5 static work with Zword from the repository root (`docs/howto/zword.md`). Use `py -3.12 -B tools/zword/retail.py` with `lookup` for a site, `decompile` for a verified entry and `site` for original bytes. Trace dispatch inputs, group dimensions, outputs and the next GPU consumer. Keep shader offsets distinct from ELF VAs.

# Checked native compute cut

## When to Use

Use for a byte-checked engine producer replaced by an ordered Vulkan dispatch.

## Workflow

- For a null-legacy transfer, keep the legacy deferred recorder's non-null identity checks intact. Share transfer preparation and recording with the context-free active-frame owner, preserving legacy validation order. `Recording.dynamic_rendering` denotes capability, not open scope; at approved guest cuts use the frame owner's no-scope-across-guest invariant. Copy guest bytes into retained staging before running release callbacks.

- For typed views over upload-ring storage, retain the view-owning `Arc` through descriptor-set retirement, not only the ring page that keeps its `VkBuffer` alive. Pinning bytes does not pin a separately destroyed `VkBufferView`.
- Treat a producer receipt as `(native resource/backing, content epoch, command segment, queue family)`, not a ready flag or frame number. Mint fresh monotonic output epochs, keep allocation writes one-shot while in flight, and refuse a foreign-family receipt without a real ownership-transfer owner even if its fence retired. Source-selected sequential stages are not interchangeable alternatives merely because names mention raster/RT.
- Retain each buffer before recording a barrier that names it, not only inside the subsequent dispatch: descriptor binding/validation can fail after that barrier, and an error does not automatically discard the frame command buffer. Preflight compound recordings before their first command; do not bundle separated initialization steps across intervening title-selected work or issue a completion receipt for a partial prefix.
- Require the complete original post-dispatch continuation, not just the first basic block. Do not drop legacy dirty/rollover effects without an explicit regime boundary. For a null-legacy-only replacement, pass the translated guest TLS pointer from the installer, preserve genuine stock replay for unclaimed callers, and synchronously log every refusal before trapping.
- When all indexed sampled fetches are statically proved to select one engine image, replace only their pinned descriptor-fetch/dead-index slices with a native-only direct ResourcePath and re-reflect; do not build a fake heap or count table. Pin original header/code and transformed-code digests, preserve numeric indexed reads and branches, and keep the path out of ordinary title BindTables slot resolution. Carry the coherent source-selection lease separately from allocation/content/writer completion, and join its consuming frame to the actual argument-producer receipt rather than comparing the source frame to itself.
- Close the full selected shader resource footprint, including scalar buffer loads and indirect constant pointers, before calling an image-access census complete. Join every reflected source to its actual producer, byte/range initialization and leased source generation; never let pass-specific USER2 resources escape through a generic USER0/common bucket. An image-only ISA table cannot prove a complete compute recorder.
- Canonicalize CPU binding obligations by actual selected liveness: an entity-disabled temporal specialization with packed reads genuinely removed uses `PackedHistoryBinding::Unused`, even if the persistent semantic owner still remembers a real/black binder. When reads remain, prove the actual last binder instead of deriving its route from constant bits alone. Reset-sampled defaults may differ in format from their history bank; keep sampled source-role proof separate from exact storage format.
- Join uploaded constants to the final relocated descriptor by buffer, offset, exact byte extent, immutable ring-generation lease and bytes. A detached A208 hash is not proof that A, rather than B208, is actually bound. `NotMain` means no A specialization, not absence of real A/B constant reads. Preserve noncoherent flush and actual command-segment dependency obligations.
- Build the compute descriptor and push plan from the mounted stage linker tables plus reflection. Match semantic class and slot ID, and supply reflected stride only from the typed producer. Retain the output and all per-dispatch resources on the active recording; leave the last write in the image tracker for the real next reader.
- Execute synthetic x64 cases against the actual thunk, including every SysV operand, the stack argument, alignment, refusal branches and register/flag restore. Use short jump stubs at nearby stock continuations so one marker does not overwrite another.
- Run stage and plan export from the worker worktree. If pre-existing accepted unmapped references move, match both instruction and original installer/callsite before updating their exact export options. Verify the new TLS idiom is explicitly lowered in the exported receipt.
