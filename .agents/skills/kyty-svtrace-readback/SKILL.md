---
name: kyty-svtrace-readback
description: Use for Kyty per-draw PNG capture and its GPU fixture.
version: 1.0.0
author: Nous Research
license: MIT
metadata:
  hermes:
    tags: [kyty, vulkan, graphics]
    related_skills: [vulkan-encyclopedia, cpp-testing]
---

## When to Use

Inspect or change the Kyty GPU tracer or run its title-free fixture.

## Workflow

- Take draw snapshots after the compiled pipeline key, dynamic state and `PreparedBindings` are resolved, before recording the draw. Carry PM4 attribution in a scoped fetch context; don't reconstruct the current operation from a guessed raw register dump.
- Record `Image::Download` after ending any draw's occlusion query. While the renderer mutex is held, wait via `CommandScheduler::Wait(CurrentTick())`, not `Finish()`: `Finish()` drains CPU-side deferred operations, including operations that can need presentation and renderer locks. Invalidate mapped noncoherent staging before reading. Let the next actual binding restore the layout and reload the stored target.
- In a configured Windows Ninja build run `python tools/kyty/test-svtrace-gpu.py <build>` to exercise the packet-name table, synthetic target JSON, and the production PNG encoder without a title. See `.Vulkan-Encyclopedia/notes/components/svtrace-readback.md` for spec references and validation cut.