# RolloverRendererCommandContext replay on retail 1.00

City19 has 191 direct boundary edges to `011F7180`. Seven have a caller
entry cut and 184 remain open. The staged entry is hooked. The hook allows
device-owned replay, so the entry-cuts classification remains partial.
This is a static path audit. It does not show how often a branch executed.

## City171 native device

The generic detour remains partial. On the pinned normal native stage,
the label pointer is in the zero-filled portion of .elf5. An ELF reference
scan found one direct store at 0851A121 in 08517CA0. Its sole direct
call at 0854399C redirects through 0417C103 to the native device stage,
which does not publish stock labels. See the [five checked sites](sf171-names.tsv).
This excludes discovery configurations with synthetic labels.

The [census check](../../../../tools/census/native_rollover.py) requires
both PE hashes, that device route, the original prologue, the command-span
thunk, its site argument, status branches and exits. The import test checks
the arena symbol. A native lane-zero stamp cannot equal either reserved
sentinel. A native refusal stops before replay. The ordinary rollover
operation can submit through the primary owner described below. Closed
span submission at 000B44E0 has no such owner and gains no credit.
The proof isolates 176 additional sites. It does not establish that each
caller supplies a valid primary, child receipt or retirement list.

## Installed split

[emit_span](../../../../tools/title-startup/installers/frame/attach_ps5_cmd_recorders.py)
replaces `554889e54157` with `e904c6d50e90` at `011F7180`, reaching PE RVA
`0FF63789`. Its sibling at `000B44E0` reaches PE RVA `0FF63AC3`.
[skylinevice_command_span](../../../../crates/skylinevice-arena-host/src/abi/startup_command_span.rs)
reads the qword at `g_gpuLabelBase` (ELF `0E3BF118`, PE RVA `0E3CF118`).

* Nonzero returns `u64::MAX` before any frame lookup. Both thunks restore
  arguments and replay the prologue, continuing at `011F7186` or `000B44E6`.
* Zero selects native rollover. A closed span presented directly to
  `000B44E0` has no native owner and returns the rejection sentinel
  `u64::MAX - 1`. Errors and panics use that same exit. No stock fallback
  follows a native error.
* Success returns the lane-0 stamp directly in RAX. The live TLS receiver,
  worker, generation, primary lease and attachment layout must agree.
  Active capture, legacy arena/node/DCB state, pending retirement entries
  or a requested active child with no joined ACB receipt prevent submission.

## Replay through the original body

All addresses below are ELF VAs. Only the first six bytes differ from the
ELF through the final stack-check call at `011F7C1F`. The eight AGC call
instructions are unchanged. All six corresponding PLT entries have staged
jumps, so an intact call does not establish execution of a console provider.

| Branch | Consumer and remaining dependency |
|---|---|
| `011F71B6..71DD` | Increment ctx+12120 and mark the active node from ctx+12170 closing at node+10 **before** testing ctx+1E690. A native context without that node cannot replay even an empty group. |
| Nonzero deferred count | Calls at `011F7255/7282` enter `000227E0` with the embedded DCB. The [deferred installer](../../../../tools/title-startup/installers/prim/attach_ps5_reader_deferred.py) checks caller bytes but cuts at `00022DF0` after normalization. Native handling rejoins at `00031964`. Legacy labels permit stock only without a registered native recorder. The zero-count path bypasses this cut. |
| Node byte +B0 equals 1 at `011F72B8` | ReleaseMem at `011F7320`. Insufficient space takes the indirect callback at `011F7BD6` through ctx+12630. Its dynamic target remains open. |
| Other +B0 values | DCB base below cursor or nonzero node+68 selects DcbJump at `011F73E8`. Otherwise `011F7BB5` sets the empty flag. Nonzero dword length and ctx+12660 select JumpPatchSetTarget at `011F7BA7`. |
| Empty flag OR saved +B0 equals zero at `011F743E/746D` | The ring path includes ReleaseMem at `011F75DC`, optional CbNop at `011F7613` for a nonzero 64-byte remainder smaller than rewind plus jump size, DcbRewind at `011F7624` and DcbJump at `011F7646`. Both release sites share the conditional [PLT hook](../../../../tools/title-startup/installers/frame/attach_ps5_sync_primitives.py) at `08F68F40`. |
| `011F7771` | Closed-span submission through `000B44E0` repeats the label-base decision. The result is retained in R12 across setup of the next recording, then returned at `011F7B90`. Nonzero ctx+12670 requests DcbCondExec at `011F7A14`. |
| `011F7B52..7B77` | Only a nonzero low flag byte, non-null child at ctx+12108 and child+12124 equal to 1 call `01316EF0(child+121B0, child)`. Calls at `0131701E/702C` target guarded aggregate entries `0158DA20/012DADD0` which allow legacy ownership. Child ReleaseMem at `01317224` and JumpPatchSetTarget at `013173B2` remain calls. [AcbCondExec](../../../../tools/title-startup/installers/frame/attach_ps5_acb_sites.py) at `0131734D` is redirected. |

## Native continuation and outstanding proof

[record_rollover_ranges](../../../../crates/sv-prim/src/startup_reader_deferred.rs)
plans the 24-byte records at ctx+12690 before submission. The
[prefix owner](../../../../crates/skylinevice-arena-host/src/startup_frame_output.rs)
consumes WSI acquire only on the first onscreen prefix, retains the lease
and publishes the accepted stamp. [resume_segment](../../../../crates/sv-frame/src/startup_frame_commands.rs)
waits on the slot fence and restores GPU memory dependencies in the same
generation. The caller pumps labels and invalidates CPU caches after success.
Presentation is separate.

Follow the [producer brief](briefs/misc1.tsv) at `00312083` and `002FF5FB`.
Match each engine request to its deferred records, retained generations,
child work and release thresholds before console packing. Verify the actual
prefix stamp, child ordering and first reuse after completion. A PLT detour
cannot protect the earlier active-node write or prove these lifetimes.

Evidence comes from the City19 staged PE SHA-256
`969d58cb582633a51c286642e9ffda438bcf215149542bb60f24e9fef617f9b3`,
the original [retail ELF](../../../howto/zword.md) and Zword revision 105,
graph `2d85f5aa875a49b75bfc6644d629e6698d202ccb178650efdb1aa713986417a9`,
decompilation `2c1a4140dce38467be848fa6556da679c4ee8608469fd77284a3b21224762b96`.
Zword reports partial analysis with 27 opaque instructions. Branches above
were checked against ELF instructions and staged bytes with PE bias 0x10000.
