# Draw/dispatch boundary — static handoff

27 callee entries, 135 edges. The TSV preserves every caller, instruction VA and call/jump kind. ELF rel32 targets agree with the chunk; all callee entry windows match ELF, converted stock PE and staged PE for the first 8 bytes. Caller/site first-five-byte comparisons also agree with the chunk. VAs are ELF; PE RVA = VA + 0x10000. Body scan used the pseudo-C header ranges (not an assertion about detached tails). No complete inside-body cut is certified. No code, DB, build, test or boot changes.

## Findings and worker split

Shared registration/build glue should be integrated centrally. Proposed worker-owned files are in the TSV; names marked proposed do not assert existing files. These are grouped contracts, not permission to install provisional cuts.

| Worker | Entries | Implementation and dependency |
|---|---|---|
| Model passes | `0009B250`, `002D7A50`, `002DD270`, `002E2040`, `002FBCF0`, `002FC2C0`, `00301320`, `00313920` | S4 MP-1: share geometry/pass selection, direct and indirect emission, and visibility ordinal. Preserve the false return on visibility bypass. Do not blanket-force mode zero without producer/consumer equivalence. Use native typed bindings and the meshlet worker's published work ranges. |
| Meshlet prep | `00312A10` | S4 MP-3: recover the selected geometry/index and tier, reserve native ranges, dispatch and preserve the TLS record handoff until all readers switch. |
| Bind publication | `002EBB00`, `00920E20` | S3 technique selection + shader-stage user-data shadows; use native stage tables and resource lifetimes rather than copying console SH register words. |
| Scheduled compute | `063EE7A0`, `062A7CD0`, `000AF2A0` | S4 DS-1: pass selector and bound resources, phase-accurate ordering and workgroup counts, native argument generation. Work remains at the engine input, not AGC packet output. |
| Decal indirect compute | `00923CB0` | S4 DS-2: stock decal job needs a typed argument slice (buffer, range, generation), current pipeline/binds, dispatch-indirect barrier and GPU retirement. No readback to implement the dispatch. |
| Rectangle + transient lifetime | `011ED3A0` | PB-D for regular, startup and stock terrain. Consume the engine stream/pass, record draw for actual outputs and release transient memory after its last use. S7 terrain is a three-MRT case, not a generic UI draw. |
| UI record/auxiliary surfaces | `051E4710`, `01A1F0B0`, `01A1F3F0`, `0647F440`, `018E4600` | Share record/target/viewport setup and native cut adapters; keep both ordered-bank sweeps and the HDR boundary. QR data producer exists, but the staged QR draw gate refuses rather than draws. |
| Prepared-batch extension | `01A1FFA0` | Keep `startup_sf_hal_draw.rs` and its stock CPU traversal; extend the existing owner for the type-2 branch at `01A22245`. The installer explicitly marks op 6 unserved. Type-0/ordinary draw windows do not certify type-2 coverage. Keep the CPU tail at `01A21290`. |
| No entry worker for listed edges | `02D73FC0`, `02DA4F70`, `0315CB80`, `03256CB0`, `00820AE0` | The first four census callers are registration thunks but the dispatch table keys on their bodies. None is in STOCK_JOBS. The fifth listed edge is below the MainView body, also not in STOCK_JOBS; this does not prove its other callers unreachable. Dispatcher ownership is not proof of draw parity. |

## Open static questions and closure criteria

- **Indirect-world ancestry:** resolve registration and staged callback target for `0032AF00`, `003324B0`, `063BFBD0`, `063A7970`/`0636E880`, `024A0070`, `06454F20` family and the noted gap/surface frontiers. A relocation or stored callback tied to a stock-run scheduler owner, plus a still-stock path to the listed call, closes reachability. Header names alone don't. For `084E0AF5`, recover the real function boundaries and caller of `084E0AB0` before treating this as teardown.
- **Visibility and prep handoff:** identify readers of lane ordinal, TLS `[-4312,-4308,-4304,-4300]` and the `0C036A30` bits, and tie each to a native or retained consumer. For `0009B250`, the pseudo-C file has headers only; close its store/virtual-arm inventory by disassembling the full CFG, including detached tails and output publications. For the other large model functions the TSV records identified stores, not an exhaustive alias analysis.
- **Post and particle reachability:** identify who schedules `03837D00` and the DOF callback on the staged path, and prove alternate live callers of `00820AE0` independently. Close `0ADB71D8` ownership by resolving its readers rather than copying a console accounting pointer.
- **UI surfaces:** resolve `08D09740`'s producer and `018E4600`'s record vtables under both output selections. Prove whether QR's saved-target record escapes its stack lifetime. For Scaleform instancing, close `01A22245` by recovering the live stream/index/instance inputs, output and exact CPU rejoin from that branch, not by replaying the ordinary indexed case.
- **Boundary verification:** no candidate requires replaying an entry TLS shim: all checked entries begin `push rbp; mov rbp,rsp; push r15; push r14` for the eight-byte window. Before merging a candidate, type its arguments and return at every still-stock caller, and establish surviving store/retirement consumers. Internal resource fixes, draw arms, and refusal gates are not whole-function coverage.
