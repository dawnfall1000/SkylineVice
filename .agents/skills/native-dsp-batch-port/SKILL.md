---
name: native-dsp-batch-port
description: Use when porting a guest DSP batch ABI. Separate evidence.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [rust, ffi, audio, dsp]
    related_skills: [rust-patterns, rust-testing]
---

## When to Use

Port a guest-facing batched DSP service to a native host implementation.

## Workflow

- Cross-check the executing base's guest signatures and error paths against checked-in encoder evidence from the pinned alternate base. A no-op builder can establish call ABI, but not payload format, byte consumption, or DSP semantics.
- Treat the builder, submit, wait, and shared lifecycle as one ownership group. Copy transient pointer-table entries during build, keep sample storage guest-owned until completion, honor command/descriptor extents, and issue receipts only after real work completes. Do not mix private host command records with foreign builders or submitters.
- Distinguish verified guest field offsets and extents from inferred sample packing, gain, overlap, and metadata semantics. Qualify or reject unsupported variants rather than returning success without DSP. Verify title format and consumers before registering an inferred implementation.
- Add device-free tests using analytic FFT bins, an impulse spanning a block boundary, malformed commands, and receipt ownership. When project roles reserve execution for the integrator, hand off the tests and exact verification commands without running them.