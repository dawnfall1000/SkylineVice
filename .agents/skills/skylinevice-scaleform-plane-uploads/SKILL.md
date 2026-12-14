---
name: skylinevice-scaleform-plane-uploads
description: Use when authoring or debugging retail Scaleform UI.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [skylinevice, scaleform, vulkan]
    related_skills: [skylinevice-retail-boot, vulkan-encyclopedia]
---

Start PS5 static work with Zword from the repository root (`docs/howto/zword.md`). Use `py -3.12 -B tools/zword/retail.py` with `lookup` for a site, `decompile` for a verified entry and `site` for original bytes. Trace plane selection, pitch, dimensions, upload and retirement at the title producer. Verify the loads and stores behind inferred field names.

# Retail Scaleform UI

## When to Use

Use for custom in-game display lists, missing glyphs, incorrect Scaleform colors, or CPU texture upload refusals.

## Choose the boundary and the acceptance test

- For custom UI, start at a stock movie that creates a named display object; for incorrect pixels from an existing object, start at its material, texture or glyph producer. A movie capture is renderer input, not a mutable display-list parent.
- When the user asks for working UI, carry the task from static mapping through a compiled plugin, normal title startup and inspection of a presented frame. Do not stop at a decompilation report, a passing fixture or an accepted ticket while the next integration check is available. If the frame is wrong, compare placement, fill and legibility separately before declaring success. Verify updates and removal across movie changes before claiming lifecycle support.
- For plugin authoring and the live witness, follow [Display-list authoring](references/display-list-authoring.md). For CPU texture uploads, use the workflow below.

## CPU texture workflow

- Read `docs/engine/ps5-r94-scaleform-cpu-uploads.md` for the pinned retail producer and atlas map. In logs distinguish the Scaleform software kind, the engine selector and the actual Vulkan format; a logged row in bytes is not a texel width.
- Walk the manager constructor's descriptor loop to the actual terminator, resolving ELF RELA. Distinguish adjacent fallback rows from registered descriptors; the runtime probe must join row → allocated descriptor → shell → actual draw. Follow both the row callback and the separate source decoder. Preserve CPU conversion and stock cleanup; use only `sv_vkcore::vk_formats` for Vulkan format, lane order and block geometry.
- Share synthetic fixture memory/guard setup with GPU-free cases so they exercise the GPU fixture's Python setup. Check `#[cfg]` on Rust test modules before handing off an exact test filter; a passed compile check or zero matched tests is not execution.
- Trace mapped row pitch, software span and source allocation independently. The grcore mapper uses its aligned mip record, while `ImagePlane+0x10` may be recomputed by a software helper. For native mapping publish the owned staging pitch and span; for CPU records validate the accessed byte span and repack used rows rather than passing byte pitch to a texel field.
- Separate full-plane transactions from glyph rect writes. An unmap after a partial producer is not evidence that a full mip was initialized. Preserve written neighboring texels and use the active recorder for ordered rewrites, not an eager retry after a recording error.
- Prepared batches outlive their texture's descriptor slot. A batch can name a record whose slot the game has already pushed back to the T32 pool; the release at 01BCBAB0 zeroes the 32-byte T#. Stock then samples a zero T# and reads 0 in every channel. Natively, resolve the record's live word at draw time. If its slot is released, sample the engine's transparent-black 2D default and log once; do not refuse. To diagnose an intermittent "sampled record is retired" refusal, first make the refusal print the record, the published and live words, each word's owner and the backing's live records, then boot twice.
- Check new thunk windows against both retail ELF and unpatched PE, and look at the installed layout before requesting probe sites. Compare actual selector, width, row pitch and written bytes, then authored draw output. A compile check or probe admission does not prove a boot fix. Keep worker verification to the requested limits.
