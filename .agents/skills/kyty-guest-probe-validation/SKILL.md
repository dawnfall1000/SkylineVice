---
name: kyty-guest-probe-validation
description: Use when testing Kyty guest probes without booting a title.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [kyty, tracing, testing]
    related_skills: [cpp-testing]
---

# Kyty guest probe validation

## When to Use

Use for title-free validation of the Windows x64 Kyty svtrace detour engine.

- Build `svtrace_probe_tests` in the same Windows x64 clang-cl/Ninja build as `kyty_emulator`; run it from the build directory to resolve the emulator DLLs and keep its fixture JSONL out of source control.
- Include one generated function in `Memory::AllocateProgramMemory` at loader placement. A plain `VirtualAlloc` fixture cannot reveal that Kyty's guest neighborhood is made of `MEM_RESERVE` placeholders, not host `MEM_FREE`; a near trampoline there must ask Kyty's allocator.
- Verify original, instrumented, and restored outputs and original bytes. Compare upper YMM6/YMM15 lanes and both boundaries of the 128-byte SysV red zone; caller-visible checks of only XMM or a scalar may miss state corruption.
- Read the real probe event log. Confirm actual amended hit values, not just patch status or the emitted hit count. Keep control calls outside the core writer lock because refusals/installs themselves emit tracer events.
