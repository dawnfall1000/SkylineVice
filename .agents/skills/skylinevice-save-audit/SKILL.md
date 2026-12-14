---
name: skylinevice-save-audit
description: Use when auditing SkylineVice saves against world draws.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [skylinevice, saves, audit]
    related_skills: [skylinevice-static-decomp-map, computer-use]
---

Start PS5 static work with Zword from the repository root (`docs/howto/zword.md`). Use `py -3.12 -B tools/zword/retail.py` with `lookup` for a site, `decompile` for a verified entry and `site` for original bytes. Walk the loader and each pending, success and failure continuation. Verify state writes at their ELF VAs before interpreting a runtime return.

# Save-to-world audit

## When to Use

Use for read-only comparison of user saves, loader expectations and title-driven world rendering, especially when generated cards assume a standalone world loader.

## Procedure

- Read the actual recon, save checker and integration handoffs before trusting generated task descriptions. SkylineVice's retail title owns save parsing and world/camera state; a header checker is not a loader returning entity records. Identify each inspected worktree/commit separately from the staged/booted plan.
- Inspect the live Kyty save root and preserved comparison set read-only. Hash whole files and compare ASAV timestamps/lengths; normal title execution can rewrite autosave while retaining its mission label. Never assume a previously documented slot order or original world position still applies. Never restore or fix mtimes during a read-only audit.
- Use `tools/diagnostics/audit_savegame_readonly.py LIVE_ROOT REFERENCE_ROOT` when present. Its reference set is a comparison source, not authenticated original provenance. ASAV header checks do not decode body semantics. A failed zlib probe at one boundary does not prove encryption or exclude another codec.
- Treat unavailable map bounds, typed population totals and player XYZ as unknown/null, never zero or values guessed from mission names, header floats/lengths, texture/effect/job counts, or loading artwork. Establish their verified body schema or title-state producers and compare the same hash-pinned save/run.
- Trace evaluated model inputs, material constants, camera T/P/K publication, native resource leases, list/mask selection, actual command emission and output independently. A registered owner or log/skip submit is not a draw. An additive affine helper is not proof of title transform publication.
- Try a background title-window capture; if no matching window, inspect existing captures as historical evidence with explicit provenance. Loading artwork and landing UI are not a saved 3D world. Do not start a parallel boot or seize another worker's input to obtain a picture.
- Separate confirmed byte/code defects, confirmed pixel defects, intentional fallbacks and untested suspicions. Re-check later asset branches before repeating historical texture failures as current. Shape-matched fallback availability does not prove it was sampled.
- Deliver a report and reproducible read-only evidence; propagate save-set drift promptly to the runtime/save integration cards. Complete an evidence audit with explicit unavailable checks without signing off the parent world milestone.
