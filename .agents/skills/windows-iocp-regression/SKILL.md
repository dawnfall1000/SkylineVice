---
name: windows-iocp-regression
description: Use when testing Windows IOCP offsets and ownership.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [windows, iocp, testing]
    related_skills: [rust-testing]
---

## When to Use

Use for native Windows asynchronous archive-read regression tests, without starting the title.

## Procedure

- Use a non-title local fixture and real overlapped file handles. Mark the file sparse before seeking past 4 GiB; if the filesystem reports the operation unsupported, skip only the sparse case. Write different bytes at the low-bit alias so dropping `OffsetHigh` produces a recognizable regression. To verify the test catches that fault, zero `OffsetHigh` only in a scratch copy of the crate and rerun the focused test.
- Check raw receipts by request ID, not submission order. Verify FIFO order at the engine publication boundary instead. For cancellation, accept a valid completion if I/O wins the race; verify the original destination returns exactly once and admission stays charged until the receipt is collected. Use a bounded completion wait.
