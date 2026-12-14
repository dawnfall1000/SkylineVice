---
name: skylinevice-thread-dump-map
description: Use when decoding SkylineVice crash thread stack scans.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [windows, debugging, ida]
    related_skills: [skylinevice-retail-boot]
---

Start PS5 static work with Zword from the repository root (`docs/howto/zword.md`). Use `py -3.12 -B tools/zword/retail.py` with `lookup` for a site, `decompile` for a verified entry and `site` for original bytes. Map each sampled PC through its actual module. Check the original call ending at the return candidate and compare with the staged PE. Keep static callers separate from observed frames.

## When to Use

Use this workflow for a retail boot crash report containing thread stack scans.

Use a hash-checked private retail-ro.i64 copy, never `idat -c`, and set DBFL_KILL before quitting. Parse log thread records despite concurrent logging prefixes; distinguish exception/sample RIPs from stack words. Cross-check `RVA-0x10000` against `absolute-0x400000`. Accept a retail return candidate only when IDA decodes a call ending exactly at that address and its bytes match the actual boot PE, or independently decode changed PE bytes. A surviving call boundary is not an unwind: correlate adjacent caller/callee relationships, sampled syscalls, and same-boot witnesses before naming active waits. Distinguish event handle slots and last-credit producers from GPU completion labels; never infer a signal from a saved return PC. For a `KernelUsleep` stack, decode the title's dominating loop predicate: the host `WaitForSingleObjectEx` handle can belong to the sleep implementation, not the guest object being polled. Cross-check a CPU timing-store's actual source register in ELF instructions before trusting a decompiler that lost the output of `mulx`. For a controller-sensitive stall, distinguish renderer frame-ingress witnesses from actual Pad reads, the stock Pad edge latch, and UserService's independent FIFO/consumer. A CPU readiness predicate is not itself a pad wait; corroborate the event's downstream state publication before calling an input replay a title fix. See `target/wk-r65-threads/threads.py` and `ida_frames.py` for an offline example.

For counted scheduler stalls, compare the entry drain with the later caller drain before blaming a prior-epoch reset: if the same receiver got past the entry drain, track the credit claimed in that invocation. Decode worker return PCs at their exact call boundary; a return immediately after a row vcall and before its retirement is an in-flight row, not an idle worker. Resolve the row's registration receiver and any semaphore signaler before joining it to the waiting scheduler—shared worker PCs can belong to distinct scheduler singletons.

## Fault stops (Kyty fatal handler)

1. The `Unhandled host exception` summary in `target/<prefix>.out` and `.log.err` carries only registers. The Kyty fault report also prints the top 0x60 stack qwords and a `ret-candidates:` line (guest return words, already ELF VAs) to stdout: `grep -a ret-candidates target/ps5-kyty-<prefix>.log`.
2. For each candidate, find its function with `ls target/pseudoc/<AA> | awk '$0<="<ADDR>.c"' | tail -1`. Confirm a `call` ends exactly at the word with `objdump -d --start-address=<word-0x20> --stop-address=<word>`. The innermost candidate is the caller of the faulting function, so this names the call path without cdb.
3. When `rbp` is far deeper than the job-worker frame seen in earlier stops, the fault came from a different root, such as a callback inside a stock game-core job. Name the root from the outermost candidate before you diagnose.
4. `type=2 code=3221225501` (illegal instruction) at a `0x90f......` address is one of our own thunk `ud2`s, not title code. Decode it: `py -3.12 -I tools/boot/thunk-at.py <pc>` (from the repo root, reads `target/stage/retail.exe`) names the nearby export calls and title rejoins; capstone over the staged PE bytes shows whether the `ud2` follows the full register-restore epilogue (the thunk's `reject` label). The owning installer is the one whose thunk calls the nearest preceding export; read its emitter to learn which status takes `reject` (usually `test eax,eax; jne reject`). A reject with no `refused:` line in the log is a check returning 1 by design (a deliberate denial), not an error path: treat it as a guard in front of stock code and fix the missing publication instead of the guard's inputs.
5. A diagnostic re-boot of the same build can stop at a different, intermittent site before reaching the one you meant to sample. Check how the re-boot ended (`grep Unhandled target/<prefix>.out`, log line count) before reading any samples, and diagnose both stops.

## Stalled frames (watchdog 08BD3A40 / 08BD2177, heartbeat witness)

0. For a frame-end stall, follow skill `skylinevice-retail-boot` reference `hangs-and-intermittent-crashes.md` "Frame-end stall" first: probe-free live counter and row reads before any sampling or probe boot.
1. Boot with `SKYLINEVICE_HEARTBEAT_WITNESS=12` (+ `SKYLINEVICE_HEARTBEAT_DUMP_DIR=<dir>`) and act only on `unchanged for 17 s`; a 6 s threshold also fires on ordinary world-loading pauses. The log line names the thread that ended the last frame (`last native frame end ... on thread <tid>`), usually an idle render-job worker, not the culprit.
2. Prefer live sampling over the witness minidump: the dump holds the host frames of the render thread but not the guest stack pages (`dps @rsp` in it prints `????????`), so it cannot name the title wait. Poll the log for the witness line, then sample that thread 4-6 times noninvasively: `cdb -pv -p <pid> -y <dir with the build's skylinevice_arena.pdb> -c ".symopt+0x40; ~~[0x<tid>]s; k 40; q"`. `.symopt+0x40` loads the build pdb for the renamed staged `r<NNN>-arena.dll`. Script: `target/r401-sample.sh` pattern (boot in background, wait for the witness, sample); make the sampler `k 40; dps @rsp L300` so guest return words (`0x9........`) are captured too, and have it stop when the process has already exited (an empty `tasklist` result) instead of sampling nothing.
3. Name the cause only when the samples agree on a frame (for example driver free-memory under frame retirement, or a syscall in a hot validation path). Then map the guest return words above it (ELF = value - 0x900000000) to the title caller.
4. A PNG capture (`SHOT_AT`) encodes on the render thread and causes its own stall; keep `SHOT_AT` past the sampling window.
5. Windows `VirtualQuery` costs scale with region size on multi-GiB reservations; per-call guest-pointer validation in a hot command path must cache positive answers per granule and invalidate on decommit.