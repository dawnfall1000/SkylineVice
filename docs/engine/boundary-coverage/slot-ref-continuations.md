# Null-context slot-ref continuations (t_38861195)

Review batch 1, Critical 2; contract [null-ctx constants and release](contracts/null-ctx-constants-and-release.md)
section 2 (director decision on t_38861195, board comment of 2026-12-11 20:24). Base `k/t_44dcb2dd`
`bc2e7a99` (scope handoff). Retail ELF VAs; PE RVA = VA + 0x10000.

## Stock shape

| publisher | class | leaf (old ref read first) | pending word |
|---|---|---|---|
| `00090520` CN-A | C3 | `009308D0` `[rdi+8*rsi+DAC0]` at `009308DE` | `[ctx+2*slot+7080]` |
| `00090C10` CN-G | C0 | `0092E0D0` `[rdi+8*rsi+E780]` at `0092E0DE` | `[ctx+2*slot+6200]` |

With a null context the publisher entry cuts return 0, but the leaf (or its inlined copy) reads
the old ref through the context and the caller then clears the pending word through it.

## Inventory

`tools/census/slot_ref_continuations.py` scans every direct `E8 rel32` call of both publishers
in the executable segment and decodes forward from each return (window safety: no direct branch
of the containing IDA function targets a window interior). Output
[`slot-ref-continuations.tsv`](slot-ref-continuations.tsv): **331** rows, matching the contract
inventory exactly.

| class | `call` (leaf called) | `inline` (leaf inlined) |
|---|---:|---:|
| C3 (`00090520`, 268 calls) | 253 | 15 |
| C0 (`00090C10`, 63 calls) | 59 | 4 |

Per row: window (bytes), context/slot registers, live replay, null-path replay (register-only
instructions of the stock "no legacy ref" path, with rip-relative/rel32 fixups), resume, rejoin
(instruction after the pending-word store) and the pending store. Special shapes covered by the
generator: the backward rejoin `0196DB02 -> JMP 0196D6FD -> 0196D708`, register work between
leaf and clear (`062AFA63..062AFA89`, flags carried into `adc` at the rejoin), context reloads
from the frame (`0134E826`, `062AB5C2`, ...), and inline variants with moves around the old-ref
test (`02BB4FF3`, `02BB5CDA`, ...).

## Lowering (`installers/prim/attach_ps5_slot_ref_continuations.py`)

* `call` rows: the 5-byte leaf call. `rdi != 0` -> the original call, back after it. `rdi == 0`
  -> `skylinevice_slot_ref_continuation(image, publisher_return, class, slot=rsi, legacy=rdx)`,
  `rax = 0` (what the stock leaf leaves), the null-path replays, jump to the rejoin. The leaf and
  the pending store are not executed.
* `inline` rows: publisher return through the inlined old-ref load (full register save).
  Context register nonzero -> original instructions, back after the load. Null -> the same
  export, then the stock path with `rax = 0` minus its old-ref store, refcount block and pending
  store (`026003C9` legacy retirement never runs from the null arm).
* Leaf entry cuts `009308D0` / `0092E0D0` (`push rbp; mov rbp,rsp; push r15`): live context
  replays the stock leaf (release, counts, rollover). Null context ->
  `skylinevice_slot_ref_leaf_null(image, class, slot, legacy, return)`: only an unlowered caller
  can get here; the owner stops by name (the caller would store through the null context next)
  except at an individually proved standalone release (`STANDALONE_RELEASES`, none proved), where
  the native equivalent is a no-op that keeps any replacement binding the caller installed.
* Installed after every other installer; a window already changed upstream would be skipped and
  reported. In the armed stage **none** is (333 windows: 331 continuations + 2 leaf entries).
  Runtime exclusion by upstream replacement: 111 of the C3 rows are `unreached-native-job` in the
  [routing census](contracts/transient-constants-routing.md) (their job bodies are skipped); the
  hair region `0249A05D` replaces the stock path around `0249A356`. Their windows are lowered but
  not executed.

## Receipts and finalize (`prim/startup_slot_ref_release.rs`)

Each null-context publication records a host-only `SlotRefReceipt` on the thread: `{scope
(producer invocation, recording, owner worker, image), bind owner (registry tables key + route,
or the running job's ArenaBindTables), domain, class, slot, publication (generation or cleared),
expected publisher return}`. The continuation consumes the receipt that matches class, slot,
site and the current scope, and applies `sv_prim::bind_tables::finalize_slot_ref` on exactly that
owner:

* pending CPU metadata only; the new binding survives (the slot swap of the publication already
  dropped the previous binding's lease; recorded work keeps its own clones);
* a `Bound::PendingCpu` binding (current CN-A null path) is kept: its pending length is how the
  consumer reads the CPU bytes (contract: migrate to the owned ring first, t_2055c4e1);
* job-services receipts are queued as a deferred job op after the publication (FIFO);
* no receipt, a foreign one (other invocation/site/class/slot) or retired tables: nothing is
  mutated (logged once per site); never a search over or broadcast to other banks;
* a nonzero legacy ref with a null context is unowned: named stop.

Publishers wired here: CN-A null arm (`startup_transient_constants.rs`, compute-item tables,
`publisher_return = None` until t_2055c4e1 forwards the return VA), CN-G
(`startup_boundary_constant_upload.rs`): the entry thunk now forwards the guest return address as
the seventh argument; callers inside decal hit detection `03180380` (`03182B50` and its five
siblings) publish into the decal compute item's scoped tables
(`startup_compute_item::publish_typed_view`: owned copy in the item record, C0 CPU buffer view,
`Route::ComputeOnly`) instead of the hardcoded graphics job route; other callers keep the job
route, now with a receipt.

## Verification (GPU-free)

```sh
unset PYTHONPATH PYTHONHOME
py -3.12 -B -I tools/census/slot_ref_continuations.py                       # regenerates the TSV
py -3.12 -B tools/title-startup/tests/prim/test_ps5_slot_ref_continuations.py
py -3.12 -B tools/title-startup/tests/frame/test_ps5_boundary_constants.py
py -3.12 -B tools/title-startup/installers/abi/attach_ps5_arena.py D:/SkylineVice/target/ps5-boot-current/retail.exe <out> --arm-c11-aliases --arm-p2-c11-cont
py -3.12 -B -P tools/boot/stage_audit.py <out> t_38861195 armed
```

The Unicorn test runs all 331 windows from the window start **through the caller's rejoin**:
stock reference (original code, live context), live arm (registers and non-stack writes equal
the reference), null arm (null page unmapped: any context access faults; export arguments and
16-byte alignment; callee-saved and replay-written registers equal the reference, flags where
the path sets them). Named windows: decal `03182B5E`, mixed C3 `002EC63A`, inline C0
`02600392`, inline C3 `0249A356`, backward rejoin `0196DB02`, flags `062AFA63`. Mutations
(pending store kept in the null arm, replays dropped) fail it. Leaf entries: live stock store,
null status 1 returns `rax = 0`, status 2 is the UD2.

### Past the rejoin (t_e36e5291, review of 1d09536c finding 1)

The test now continues every run past the rejoin: the reference runs at least 32 instructions
and through its first context access (callees included, capped at 160, ending early where the
code leaves the text, reaches a foreign cut named in the row note, or Unicorn cannot run an
instruction). The TLS block is modelled (`fs:[0]` = TLS, `[TLS-0x28]` = the context, 0 in the
null run). The live arm must end at the same instruction with the same non-stack writes; the
null arm must end there without touching the null page (low-page reads the reference also makes
through null globals of the ELF view are allowed at the same instruction and address only).

* Row 81 (`02601B76`): after the rejoin `02601B94` the weak-cell call and the converter TLS
  shim (`02601BA3`, never cut) run stock; a second window `02601BAF..02601BC3`
  (`mov rax,[rax-28h]`, `mov byte [rax+125D1h],0`, `mov [rax+125D2h],cl`) tests the reloaded
  context: live replays the two stores, null skips exactly them; both continue at
  `02601BC3 mov al,1` (flags dead: `test r13b,1` follows; the function returns `al`). Mutation:
  without this window the test reports the null store at `02601BB6`.
* Row 116 (`03186FBC`): rejoin unchanged; the note `continues into t_4d7717fa cut 03187017`
  ends the post phase at the decal stage selection that card owns.
* **Open:** 223 further rows reach a null-context access past the rejoin. Inventory
  [`slot-ref-post-rejoin.tsv`](slot-ref-post-rejoin.tsv) (written by the test with
  `--inventory <tsv> --armed <armed.exe>`): route class from the routing census, first null-page
  instruction and context offset, steps past the rejoin, and whether the armed PE patches a byte
  on the null arm's path before it. Most touch the stage-state shadow
  (`ctx+0x12198` 72, `+0x121E0` 22, `+0x1251C` 20, `+0x121D8` 19, `+0x12620` 18); `02BB44B6` (C0)
  has the row-81 shape (`[ctx+0x125D1]` 4 instructions past `02BB44DF`). Default mode fails on
  them; `--known-open` reports exactly the listed (site, kind, instruction) as OPEN and fails on
  anything else.

Rust unit tests (director runs): `sv-prim bind_tables::tests::slot_ref_finalize_*`,
`skylinevice-arena-host startup_slot_ref_release::tests`, `startup_compute_item::tests::typed_view_*`,
`startup_boundary_constant_upload::tests`, `startup_transient_constants::tests`.

## Direct C0 clears on the native thread block

The City13 uncovered set contained 256 direct calls to 0092E0D0 from 11 functions. These are separate from the null-context publisher receipts above. 244 have a zero incoming reference and an immediate 11-byte store of zero to the matching pending length. The other 12 require a different continuation. Six in 0318C870 publish the view after the call, four in 0369E590 reload stack values and two in 03837D00 broadcast shader constants.

At 0092E0DE the original leaf reads the old reference at +E780h plus eight times the slot. An empty cell branches to 0092E117, which stores the incoming reference and returns zero. There is no retirement chain or rollover on that path. The direct installer checks the original call target and decodes the pending store's base and index independently. It changes only the call. A branch to the original pending store still executes it.

The Rust owner combines the two writes only for the current thread's native state block, with matching address operands, a C0 slot below 1840 and both legacy references zero. The new view and dirty lanes stay intact. All other cases replay the release leaf and its original pending store. The replay call originates in the thunk, so its return PC is synthetic. No publisher receipt is consumed on this path. An original nonzero reference still takes the existing refcount, retirement and rollover logic.

The census counts direct branches to these continuations. It does not mark the shared entry as a whole-body replacement. A staged branch does not establish a live call. Look for `SkylineVice native C0 slot finalized` in the verification log. The Unicorn test exercises both control paths and register arguments, skipping unsupported AVX save/restore instructions. Rust tests check the writes and rejection cases separately.

### City15 split continuations

The staged City14 PE still contained direct calls at 036AB296, 036AB2FC, 036AB466, 036B4BDA, 03846A90 and 0385207F. After native finalization the first four replay the original loads from the restored guest stack. The last two relocate the RIP-relative VBROADCASTSS displacement to read the same original float. Stock replay resumes at the first unmodified instruction after the call. The original store remains available for that route.

The other six calls in 0318C870 are inside the existing frame-begin replacement. The staged code at each call and its following publication is NOP padding. The installer leaves those locations alone. The coverage scanner conservatively retains them as uncovered.
