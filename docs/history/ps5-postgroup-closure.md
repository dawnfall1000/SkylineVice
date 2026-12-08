# r65 post-group census closure

Scope: walk root `post-group` (everything after the startup group drains, up to the first menu frame),
joined with `target/census/join-r62-189/join189.py` against the r62-integ staged PE
(`target/wk-integ-r62/retail.exe`) and the r62-integ index tree `ed847e3d`. 2782 boundary rows, 929 open
(`owner-unnamed` 332, `stock` 597). 810 are shared with the row-181/189/menu-ui lanes and stay with those
lane packages. 119 are post-group only. Per-row table: `target/wk-r65-postgroup/postgroup-join.tsv`.
Verifier: `py -3.12 -B tools/census/r65_postgroup_verify.py ELF STAGED_PE` (42 checks, static).

The join classifies by sink-entry bytes and by return constants found in owner sources. It misses owners
that cut inside the sink body (`014C9BB4`, `01BCBABA`, `0852FEF2`, `02C1F6AE`), batch publications and
tests that pin returns. Those rows read `stock`/`owner-unnamed` but are served.

| Group | Rows | Disposition |
|---|---|---|
| `03FCFED0` display bank (14 `0386A690`, 12 `01BC9780`, 6 `01BCBAB0`, 9 `08521AA0` ...) | 64 | native-served, w2-02 bank. Stock calls run as CPU records; the bank publishes native images at `03FD0CFE/0D0D/1271/1707/17E0` and views drain through `0852FEF2`. |
| `040C3AA0` seven-image bank | 11 | native-served, a9-aa batch cut `040C3EF8`, retire `040C3770`, guard `03857754`. |
| structured/count/raw/grid/color sites (`014C9990`, `02C1F370`, `01356D80`, `01357CF0`, `01BC6540`, `01BCBCD0`, `04166FA0`) | 21 | native-served by the post-group seeded bank, shared structured cut `014C9BB4`, rawview pool, w2-10/w2-12. |
| `0629EF10` retire pair | 2 | native-served, w2-14 shared retire cuts. |
| `062B7200` six `01BC9780` views | 6 | guarded: UD2 at `062B7290` and `062B7488`. |
| `084E4DA0` / `08532030` teardown | 13 | unreachable before the menu: phase 6 exit only. |
| `0411B0F0` pacing | 3 | not a renderer producer: AnyPS5 VideoOut/kernel. |
| `04236B30 -> 03E47AE0` | 1 | CPU list unlink; stock replay is correct. |

## 062B7200 guard (inferred gate, static)
`03868C30` calls `062B7200` only when `GetSelectedTemporalReconstructionMode` (`029934D0`) returns <= 1.
Inside, `cmp byte [rdi+0x28E],0` selects the first allocation call: zero runs `062B7290`, nonzero jumps to
`062B7488`. Both are `CALL 01BC7E10` in stock and `UD2` in the staged PE, and every `01BC9780` view row
follows one of them, so no view row executes. Residual: if retail mode is <= 1 this traps at that guard.
Mode values from `02993510` are 5 or 6; only the cached `SelectedTemporalReconstructionMode` (`0B3D2130`)
override path could yield <= 1, and the r64 boot log (`ps5-menu-r64-195618-menu.log`) records no trap.

## Teardown (static)
`0183A540` dispatches phase words through the table at `0183A7A8`; phase 6 is `0183A8B9 call 06F663F0`
followed by `mov eax,2`, the value that ends the application loop. `06F663F0 -> 084E4DA0` (at `06F663F0`
chain) tail-enters `08532030` at `084E5998`. This is process exit. A native renderer teardown for a clean
window close is a post-milestone item, not a menu blocker.

## Pacing
`0411B0F0` returns at once unless `RendererFrameInstrumentationEnable == 1` and the token is not -1. Mode 2
calls `sceVideoOutLatencyControlWaitBeforeInput` (AnyPS5 `Output.cpp:462`; KytyPS5 `VideoOutLatencyControlWaitBeforeInput`);
modes 1 and 4 use `sceKernelReadTsc`/`sceKernelUsleep`. No renderer resource is produced.
