# Particle job 82 dispatch order

The shared producer is `08210420`. Both the queued worker and the inline
MainView path use [the same recorder](../../../../crates/skylinevice-arena-host/src/post/native_lighting/cascade_route.rs).
City20 stopped there after recording CS1136, CS1124 and CS1123. Its 22
entries resolved to 17 CS1125 and five CS1126 selections. The viewport plan
contained five CS1127 view-1 and five CS1128 view-0 launches. All four
pipelines built. Those counts establish neither the order of pairs nor
execution of the trail or viewport passes. City20's recorder grouped the
sprite subset, then refused the unfinished batch before the two final passes.

## Preparation and ordered walks

Addresses and field offsets below are hexadecimal. Global cells are ELF VAs.
The [mask and pair resolver](../../../../crates/skylinevice-arena-host/src/post/startup_ptx_mask.rs)
implements the two emitter registries and the system registry.

1. At `08210AAD..08210BA8`, CS1136 resets two eight-word banks through
   `0CDC69F8` and `0CDC6A08`. The [native reset](../../../../crates/skylinevice-arena-host/src/post/startup_ptx_reset.rs)
   retains both exact 32-byte views, barriers prior accesses before the
   zero fills, then orders the transfer writes before subsequent access.
2. The lane byte is at `[0E791228]+1`. Its pair list is
   `0CDC6930 + 10h*lane`, with count at +4 and entries pointer at +8.
   The CS1124 mask uses only the emitter half of each eight-byte pair.
   `08210D01` requires emitter +370h equal to one. The dword at
   +2DCh + 80h*lane selects a bit unless it is FFFFh. The 64-byte mask
   goes to CS1124 with inputs `0E77BB88` and `0E77CBA8`. At
   `08210E9B` the dispatch is 24 × 1 × 1. Its aliases `0CDC6A48`,
   `0CDC6A68`, `0CDC6A28`, `0CDC6A38` include the indirect-argument
   bank and the list outputs. Preserve the write-to-indirect dependency
   on the underlying `0CDC6A40` buffer.
3. `08210F27..08210F35` reloads the lane and snapshots the count **before**
   CS1123. The tint pass at `082110A7` writes `0CDC6A78`. It must be
   visible to the shared emitter reads. `082110E2..082110E7` tests the
   saved count as signed. A nonpositive count jumps directly to
   `08211F08`, retaining both final passes.
4. On a positive count, bind shared aliases `0CDC69F8`, `0CDC6A08`,
   `0CDC6A28`, `0CDC6A38` and order the indirect buffer at `0821121F`.
   `08211263..08211279` reloads the entries pointer for each original
   index and calls `00B7DE20` with that pair. Advance eight bytes each
   time. Interleave CS1125 and CS1126 exactly as the pairs occur. Retain
   duplicates and shared write hazards, including read-modify-write
   dependencies for counters and the temporal grid. Sorting pipelines
   for preparation is independent of dispatch order.
5. Only after the last primary pair does `08211280..082112B5` select
   the manager +29550h ring via `0021EC00`, pass its +40h indexed
   view to wrapper +2B0h, and pass `[0E774B18]+28h`'s view to +2A0h.
   The six +1B0h calls at `082112CE..0821134B` take the writable aliases
   `0CDC6988/69B8/6990/69C0/6998/69C8`, in that order. Do not clear the
   counters again. Preserve ordering from first-walk writes to later reads.
6. `08211376..08211D2D` starts again at index zero with the saved list
   base and count. Reload entries, resolve handles and select each pair
   anew. Complete that pair's enabled views in ascending index order
   before advancing. `08211E6F..08211EE1` closes the six roots
   `0CDC6970/69A0/6978/69A8/6980/69B0` via +2A8h, then joins the tail.

Both walks require nonzero matching generations, a present bit and
either a clear pending bit or worker TLS flags `[TLS-F0h] & 6`. The
system uses `0E77DFA0/0E77DFB8` and the low 16-bit index. Emitter bit
15 selects `0E77DFB0/0E77DFC8` when set or `0E77DFA8/0E77DFC0` when
clear, with a 15-bit index. Invalid pairs contribute no dispatch.
The earlier mask's state-one predicate does not apply to either walk.

## Primary pair

At `00B7DFA0`, definition is emitter +80h. The emitter vtable +58h
determines the view triple. Method `08D23070` uses the static
`0E774B18/0E774B20/0E77CC00` family. `08D22400` takes the rotating
manager +29550h and +29558h path at `00B7E849..00B7E96F`.
Other methods reach the actual indirect call at `00B83C35` with the
output triple and mode zero. Their runtime targets remain open.
The middle view is bound for kind 0 or 2 at `00B7E045..00B7E07C`.
Other nonzero kinds jump from `00B819F2` to `00B7E087` without that
bind, so the trail selector alone cannot prove this output.

At `00B7DFFF` and `08211527`, take definition flags +180h masked by
38000000h. Exactly one set bit selects the dense +188h pointer array
entry ranked by the popcount of all lower bits. Otherwise the component
argument is null. `00B7E4D1` selects `0CDC6A81` for definition byte
+411h zero (CS1125) or `0CDC6A82` otherwise (CS1126).
`00B7E4E3` calls `00B85860` for shared inputs. The
[primary CPU calculation](../../../../tools/title-startup/installers/sched/particle_constants.py)
runs from `00B7E4E8` up to the wrapper access at `00B7F7D1`, producing
a 180h-byte row. Preserve that owned row before scratch reuse.
The primary view row at `00B7FD43` uses view zero. The bank chosen
at `00B7FC75` is `0CDC6910` for direct or `0CDC6940` for indirect.
Its +60h root supplies the sampled view at +28h. `00B7FF15` selects
the +78h output and `00B7FF70` binds tint. The launch test follows
these calculations. Sentinel or zero groups still reach cleanup at
`00B80259` for the slot in `0CDC6AF0`.

## Viewport pair

| Definition and emitter gate | Selector | Views to visit |
|---|---|---|
| +411h zero, +413h bit 1 clear and emitter +374h zero | Skip pair | None |
| Other +411h zero | 3, CS1127 | Start at 1 |
| +411h nonzero | 4, CS1128 by default | Start at 0 |
| +411h nonzero, flags bit 28 set, ranked component non-null and its +54h dword is one | 5 | Start at 0, force one **direct** group |

Selector 5 uses its own dense rank `popcount(flags & 0FFFFFFFh)` at
`082115A2..082115CB`. City20 did not select this arm. Keep its mounted
pass lookup separate. `0821160E` calls `00B85860` once per selected
pair, then `08211626` calls `00820AE0` with wrapper, system, emitter,
component and the dword at `0CDC6AF0`. It constructs the viewport
light/view block before switching cameras. This is a separate producer
from the primary CPU slice. Preserve its CPU work even if no view launches.

The actual compare at `082118E3` requires a byte equal to **one**.
View 0 is enabled for trails. View 1 requires emitter byte +374h
exactly one. View 2 requires definition byte +413h bit 1. Thus +374h
equal to two can enter pair setup yet skip view 1.

* View 0 keeps the current camera. View 1 selects `0CDC7290` at
  `082118FC`. View 2 selects `[0BED1C70]` on a nonworker or
  `[0BED1C68]+7A0h+730h*byte[TLS-144h]` on a worker. For 1 and 2,
  `00136AE0` activates the camera and `01360850` updates wrapper
  state before assembling the view row.
* `08211933..082119D7` writes the view number and lookup result to
  the first two dwords of a 16-byte row. The [lookup](../../../../crates/skylinevice-arena-host/src/sched/native_mainview/ptx_sprite_view.rs)
  uses the first matching definition key and returns FFFFFFFFh on a miss.
  At `0821110B..0821114C`, aligned scratch `rsp+3C0h` is saved in
  `[rsp+38h]`. `08211683..082116CB` copies the camera cleanup pair
  through this pointer, leaving the wrapper in the upper qword of the
  later view row. Treat those bytes as scratch until verified against
  mounted reads. Do not infer the primary row's tail or the mask here.
* `08211A20` binds the writable view at bank +78h + 8*view before
  testing groups. After the last view `08211BC9` releases the
  `0CDC6AF0` slot. `08211CF3` invokes the saved `082103D0` callback,
  which restores the previous TLS -20h camera via `00136AE0` and
  `01360850` before advancing to the next pair.

## Launch and consumption

Both `00B80126` and `08211A6E` use **any nonzero** emitter +370h
for indirect. Read the current lane's +2DCh slot. FFFFh skips the
launch. Otherwise use the CS1124-produced `0CDC6A40` at byte offset
`slot << 5`, preserving compute-write to indirect-command-read visibility.
The 16 KiB buffer holds 512 slots. Direct uses the dword at emitter
+380h + 4*sign_extend32([0ABC77F8]) and wrapping 32-bit
`(count + 63) >> 6`. Selector 5 replaces this result with one before
the zero test at `08211ADE`. Other zero counts skip the launch.

At `08211F08` both branches converge. CS1137 at `0821201C` consumes
`0CDC69F8` and writes `0CDC6A08` and `0CDC6A18` in one group.
CS1138 at `08212150` reads `0CDC6A18` and `0CDC6A28`, then writes
`0CDC6A38` and `0CDC6A58` in 24 groups. Preserve both producer barriers
and retain all participating resources through the recording fence.
The positive-count path repeats ring and static-view ordering before
the shared slot cleanup at `082121CF..08212205`.

Context byte +12192h values 1 and 2 skip the queued signal at
`0821221F`. Otherwise the producer loads `[0CDC79D0]+8`'s ticket,
enumerates the three banks through `0021A680`, `001FD130`, `001FD620`
and signals wrapper +220h at `082122D8`. The consumer `08212500`
either enumerates directly or calls `011F3230` at `082125A9` with
callback `08212660`. Native [cascade access](../../../../crates/skylinevice-arena-host/src/post/native_lighting/cascade_access.rs)
requires the matching marker and inserts the visibility barrier on
the shared primary. Publish only after all selected launches and both
final passes succeed. Marker publication alone cannot prove GPU completion.

## Evidence

PS5 ELF SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`.
Zword revision 105 returned partial IR for both functions. Checked
the branches against the original ELF at VA + 4000h file offset.
The primary loop at `0821126D` is `e8aecb96f84883c30849ffce75e8`.
The view-loop tail at `08211AF3` is `ff906801000049ffc74983ff030f85ddfdff`.
Local runtime evidence is the final type-82 message in
`target/ps5-kyty-city20.log.err`. Camera choices, virtual method
identities and consumer results need a live per-pair trace.

| Entry | Graph | Decompilation |
|---|---|---|
| 08210420 | `5ef4018f9aa326f9a69d098fb66ba99f31b09f9ac7c1a6fb0b8041af25cdc6fd` | `a9be94c209aaa62d62803c17e26f4c5a71ae21ef669ad63235f37810cc482167` |
| 00B7DE20 | `7443c017440e950e1eca6c3bf8e055bbe869f09474783ab9b4e04b6b5643078d` | `ef90131fcc32a797204c1546d3e5782a46b04851065424936fcd486177aba435` |
