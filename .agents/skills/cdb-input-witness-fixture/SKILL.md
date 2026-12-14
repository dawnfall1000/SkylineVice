---
name: cdb-input-witness-fixture
description: Use when testing CDB input witnesses without the title.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [windows, debugging, input]
    related_skills: [skylinevice-retail-boot, verification-loop]
---

## When to Use

Use when a debugger witness must be validated before a real title run.

## Workflow

Verify the staged PE's original continuation, import slot, and companion export RVAs offline before building a disposable Windows fixture. Load the exact staged provider and dependencies by native absolute path with `LoadLibraryExA`, then call Win64 publishers and guest SysV reads with distinct signatures. Link against the existing SDL build and include the actual adapter when possible; exercise every D-pad mask, release, disconnect, owner thread, focus/background policy, and small stick motion. Virtual joystick descriptors need both button/axis masks and nonzero counts.

Expose fixture symbols for the equivalent return and publication instructions, replace only their module/address expressions in a scratch copy of the witness, and run it with CDB at a programmatic `DebugBreak`. Keep `$$><` comment lines free of embedded semicolons because the command file is flattened into a semicolon-delimited list. Assert the ordered markers and a fixture success marker; debugger exit code alone is insufficient. Exercise disabled-source and guard-failure paths also: CDB MASM `and` does not short-circuit `$vvalid`, and a zero length makes `$vvalid` abort the command list before `gc`. Validate positive lengths in a nested `.if` or supply a nonzero probe length while separately rejecting zero-size payloads.

Do not call this physical acceptance. Require one real controller with script/virtual sources disabled, the title window foreground, and visible before/after menu focus in the same capture. A provider read and original engine store alone prove no visual change.
