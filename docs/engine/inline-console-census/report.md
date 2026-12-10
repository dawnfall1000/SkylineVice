# Inlined console-code census: report

Tags: **[R]** read from code (decoded ELF by `scan.py`, pseudo-C, docs), **[I]** inferred. Read-only: nothing under the repo was edited; outputs are only in `target/wk-inlinecensus/`. No boots, no probes. `scan.py` runs in about 11 s (`py -3.12 -I scan.py`) and prints the self-check below.

## Self-check [R, scan.py output]

`total import sites 2445 = in matched copy 1031 + in out-of-line reference body 47 + residual 1367 (OK)`

(The three buckets are exclusive; a site inside a matched copy is counted there even when its function is a reference body.)

## Coverage of the 2,445 import sites

| family | copies | functions | import sites covered | share of 2,445 | quality |
|---|---|---|---|---|---|
| F1 DCB rollover | 106 (98 outside reference bodies, 8 inside `00090520, 00090C10, 000AF2A0 x3, 000B4DF0, 001399A0, 0013AA30`) | 35 | 631 | 25.8% | 105 exact, 1 partial (`002546E0`) |
| F1b ACB rollover | 10 | 9 | 60 | 2.5% | 10 exact |
| F3 SH range / draw packets | 200 (42 F3a pairs, 107 F3b singletons, 51 F3c groups) | 40 | 321 | 13.1% | anchor-only, region not delimited |
| F2 flush + dispatch | 11 (8 with dispatch, 3 flush-only) | 9 | 19 | 0.8% | 7 exact, 4 partial |
| **in matched copies** | | | **1,031** | **42.2%** | |
| out-of-line reference bodies (remaining sites) | | | 47 | 1.9% | |
| residual | | | 1,367 | 55.9% | |

- The six rollover imports (`DcbJump, DcbCondExec, JumpPatchSetTarget_0300, CbNopGetSize, CondExecPatchSetEnd, SetNop`) plus the ACB trio (`AcbJump, AcbCondExec, AsyncCondExecPatchSetEnd`) have 754 sites; 691 (91.6%) sit in matched F1/F1b copies [R]. The other 63 are in reference/helper bodies (`AcquireDcbCommandSegment 000AF000`, `AcquireAcbCommandSegment 000AF150`, `SubmitRendererCommandSpan`, `InitializeCommandSegmentPool`, ...) or local command buffers (F6).
- **F4 and F5 do not consume import sites**, they are reached through `memcpy`/`0023F890`, so they are not part of the 2,445: F4 = 65 bodies (52 exact; 26 F4b, 26 F4c, 11 F4a, 2 anchor-only), F5 = **3,112** call sites to `0023F890` in 317 functions, 3,106 with the `mov byte [ctx+0x12124],1` store (exact), 6 bare [R]. The figure "about 150 repo-wide" in `ps5-vehicle-2lyr-compute-c25.md` §c.4 is low by 20x [R].
- Per-function totals are in `totals.tsv`; the 168 residual functions with their site lists are in `residual_by_func.tsv`.

### Residual (1,367 sites, 169 functions) [category = I, by import name / function name]

| category | sites | examples |
|---|---|---|
| direct AGC use, PSR ray-tracing build + toolkit (`>= 08000000`) | 264 | `BuildPsrClassicBottomLevelVariantA/B`, `FinalizePsrDcbBuildHeaders`, `RecordPsrAcbBuildAndRefitBatch` |
| SH-register direct singletons not in a flush-bearing function | 364 | PSR, toolkit |
| direct AGC use, engine (`< 08000000`) | 299 | `ProcessDeferredRendererOperations 000227E0` 117 sites (the console half of the F5 records), `MainViewRenderPhase_ExecuteJob` 31 |
| resource/shader creation | 152 | `InitAgcToolkitProgramBank 00001340` 125 |
| async compute (`Acb*` writes) | 187 | `BuildPsrClassicBottomLevelVariantB`, `RecordPsrAcbBuildAndRefitBatch` |
| VideoOut | 35 | |
| local (non-ctx) command buffer close (F6) | 34 | `002F7270`, `011E1150`, `011F5120`, `01315AA0`, `002546E0` |
| segment-management helpers, out of line | 26 | `000AF000`, `000AF150`, `000B44E0`, `0851D9F0` |
| rollover-shaped but unmatched | 6 | `000227E0` (3), `0851D9F0` (2), `08BBCF30` (CbNopGetSize/JumpPatch only) |

## Hard cases [R unless marked]

1. **F1 is not removable on its own.** Stock continues after the rollover with the reserve idiom: `sub r15,r9; and r15,-16; mov [ctx+0x12628],r15; ... memcpy(r15, src, n)` (`000B6692..000B699D`), and the F4 body then increments the segment refcount for `(r15-RendererLegacyStorageBaseInput)/CommandSegmentSize*80`. An owner that makes the rollover "nothing" must leave a valid top-down arena (`[ctx+0x12620] <= [ctx+0x12628]`, `[ctx+0x12640]`) and a valid segment record, or the parent F4/F2 body must be replaced whole. Decision in `inline-console-code.md` §3 ("CPU state stock expects stays stock") applies exactly here.
2. **Copies are fragmented.** An F1 copy is 1,261..1,557 bytes in 3..15 contiguous runs (median 12); wait loops and the PatchSetEnd/SetNop pair are laid out at the function end (e.g. `000B89D6`, `000B8A1C` for the copy at `000B66AE`). A redirect cannot overwrite a "range"; it enters at H and the rest is dead code. Dead code is safe only if nothing else jumps into it: 0 overlapping copies and exactly 1 external branch into H in 115/115 copies [R], so no sharing found.
3. **Nesting.** Each flush+dispatch F2 copy holds exactly 2 F4 bodies and 3 F1 copies (7/7 exact F2 copies with a dispatch) and F3 range writes [R]. Outermost match must win (F2 > F4 > F1); otherwise the installer patches code inside a region another thunk already replaced.
4. **Not delimited / partial**: F3 (no entry/exit, anchors only); flush-only F2 (`0009B250` x2, `00301320`) and `002E2040` (no deferred-count read found); `002546E0` F1 without CondExec; 2 F4 anchors and 13 partial F4 (ACB twins, mostly out of line).
5. **Copies inside functions with live replaced paths** [R cutcensus]: functions that hold F1/F2/F3/F4 and also have patched sites today: `000B55E0` (2 rows, detour at `000B561C`), `000500F0` 4, `00147360` 4, `0009B250` 2, `001236D0` 1, `02E33470` 1, `00129BB0` 1, `000227E0` 1. Thunks must apply after those byte checks (AGENTS.md: "install order"), and the C25 detour in `000B55E0` sits between F5 sites and the F2 entry (`000B5D86`).
6. **Scanner dependencies.** Function ends in `pseudoc` headers are truncated for chunked functions (639 of the 3,112 F5 sites lie past the stated end, e.g. `RecordBloomPass 629EFB0..629F521` vs call at `629F792`), so `scan.py` extends each function to the next function start [R]. Anchored by import/call target; if the installer uses another function table it must do the same.
7. **ctx is null on this build** [R doc]: every F1/F2/F4/F5 copy dereferences ctx before any import call, so a copy that is entered stock faults; the F5 store (`mov byte [reg+0x12124],1`) alone faults in 3,106 places even if `0023F890` gets an owner.
8. **F6 look-alikes**: 15 `DcbJump(…,1,2,0,0)` sites on local command buffers (no `[ctx+0x12640]` store) must not be treated as rollover; `scan.py` classes them residual.

## What a redirect thunk must preserve [I unless tagged]

Common (all families): enter by `jmp`/branch retarget from inside the original frame, no `push`/`pop` of the host function's frame; keep `rbp`/`rsp` (locals live at `[rbp-0x14f0]`, `[rbp-0x1500]`, ... in 000B55E0 [R]); return by `jmp` to the exit VA, never `ret`. If the thunk must `call` native Rust, align `rsp` to 16 first (copies sit at arbitrary `rsp` parity inside large frames; compute from `rbp`), preserve the SysV caller-saved registers that are live at the exit.

- **F1/F1b** (`jl/je` retarget at the reserve test, exit M): at M the stock code reads `[ctx+0x12628]` (updated cursor), `[ctx+0x12620]`, `[ctx+0x12640]`, `r8`/`r9` reloaded from the stack, and the live set `{rcx,rsi,r8}+{r12..r15,rdi,rbx}` printed per copy in `copies.tsv` (`regs_at_entry`); callee-saved `r12..r15, rbx` are rewritten inside the region in 87..92 of 106 copies, so the thunk must restore their entry values (stock does not re-derive `r12/r13`, see the `mov r12,r13; mov r13,r9` swaps at `000B62C4`/`000B62EF`). Flags are dead at H [R: first instructions overwrite them]. The live-in set of M itself was not computed [I]: do that before enabling.
- **F4b/F4c** (entry = first `[ctx+0x12628]` load, exit = after the header store or `or [ctx+0x20]`): inputs are slot id, source pointer and byte size in registers/stack slots that differ by copy (the memcpy call's `rsi`/`rdx` assignments are visible in the decoded call window); the owner must write the CPU words stock reads: `[ctx+8*id+0x5540]`/`[ctx+8*slot+0x40]` pointer, record `+8,+0xC (0x30005004 or word|0x10),+0x18`, `[ctx+0xDAC0+8*slot]`, `[ctx+0x20] |= 0x1000<<(slot&3)` and the refcount of the segment record.
- **F2** (entry = defer-count block, exit = after `CbDispatch`): `[ctx+0x20]=0`, `[ctx+0x123B0]|=`, `[ctx+0x123B8]=0`, `[ctx+0x18]=[ctx+0x10]`, `[ctx+0x1E6A0]` (read by the next dispatch), `[ctx+0x1E690]=0`, `[ctx+0x1E698]=0`, slot tables `[ctx+0x1E6A8..]`, `[ctx+0x1E6E8..]`, `[ctx+0x1E728]` (ymm) and `[ctx+0x1E748]`, and the callee-saved registers of the host function (each F2 spans 6..14 KB and rewrites all of them).
- **F5**: no thunk is needed for the call: one owner at the callee entry `0023F890` serves all 3,112 sites; per site the scanner supplies the store VA (`entry` in `copies.tsv`) and the call VA (`anchor`, `exits`), and the installer only has to remove the ctx dereference (`mov byte [reg+0x12124],1`, 7..8 bytes) and keep the argument set-up (`rdi=ctx slot, rsi=0, rdx=record, rcx=0xFFFFFFFFFFFF, r8d=class`, `args=` column). The stored byte has one reader found (`000E759C`) [R].

## Recommended order (largest safe first)

1. **F5** (3,112 sites, 99.8% one skeleton, 5..24 B windows, engine meaning at the call, no nesting problem): shared owner at `0023F890` plus a store-skip per site. It is the biggest by count and the one that currently stops every copy on the null ctx; it matches step 1 of `inline-console-code.md`.
2. **F4a at function entries**: the 11 F4a bodies are the out-of-line functions themselves (`00090520, 00090C10, 000B4DF0, 0135EBB0` and ACB twins `000E70B0, 003EDA30, 00820AE0, 00B724D0, 00B7DE20, 00BD5FD0, 0135F430`) [R]. They are hooked at entry (engine meaning: slot, src, bytes, ctx); no inlined F4a copy exists in the other 200+ functions [R scan], which narrows the "constant publish inlined everywhere" item in the decision doc to F4b/F4c.
3. **F2 flush + dispatch** (8 copies in 7 functions, exact entry/exit, each subsumes 2 F4 + 3 F1 + F3 writes): replace the whole copy by the dispatch owner (`00920B80` admitted by engine args) and leave the stock CPU words as listed. This removes 6.1..7.7 KB per copy and 7 of the 11 F2 anchors at once.
4. **F4b/F4c + F1** for the remaining copies not nested in an F2 (the draw-function flushes: `000115B0, 00014620, 0001F280, 0006B7D0, 0006E830, 00071980, 00074A50, 0008DF30, 001279C0, 0012B530, 0009B250`): 52 F4 bodies, each with its F1 (single entry) removed together. F1 on its own comes last; it is the largest import-site family (25.8% + 2.5%) but it cannot be cut standalone (hard case 1).
5. **F3 draw-packet tails** after delimiting them (they are located at the head of the draw functions, separate from the flush) and F2 flush-only copies.
6. Residual functions (`ProcessDeferredRendererOperations`, toolkit/PSR) are separate owners, not copies.

## Files

- `families.md` signatures; `copies.tsv` 3,505 rows (family, function, entry, exits, bytes, runs, imports with VAs, register assignment, clobbers, quality, already patched, notes); `totals.tsv`; `residual.tsv`; `residual_by_func.tsv`; `scan.py`; `funcs.tsv` (function ranges, rebuilt with `scan.py --rebuild-funcs`); `stats.py`/`stats.txt`; `scratch/` (disassembly excerpts and one-off probes).
