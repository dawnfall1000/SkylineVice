# Round 21 p3 handoff: descriptor/alias pool sinks 0E3BEC30, 0E3D1F08, 0E3D1F18

Branch restructure/r21-p3 (worktree D:/SkylineVice-wt/r21-p3), base restructure/r21 efa73b5. No boot, no GPU/window tests run by me.

## Finding: most listed sites are already covered by an owner at the callee (static, ELF)
The 40 menu-path-tree rows for the three sinks are call sites of four callees. Pool writes happen inside the callee, so the cut is the callee, not each site.

| sink | callee (sites) | state on base |
|---|---|---|
| 0E3BEC30 (texture-alias descriptor pool, popped by 01BCADB0) | 01BCBCD0 (0184DDFE, 01A1B2F9, 01BC3EC4, 033E5672, 03C58479, 03FB04DA, 0408F836, 064EF629/65F/695/6CF, 081A2498, 08D4E9F8) | texfamily owner hooks the entry (+8). Native when the cfg arg (rcx) is null/zeroed and the desc/format are mapped. Static arg decode (tools/census/p3_pool_site_args.py): rcx zero/zeroed struct at 0184DDFE, 01A1B2F9, 01BC3EC4, 033E5672 (native admit); rcx = populated initial-data/layout cfg at 0408F836, 064EF629/65F/695/6CF, 03C58479 (replays stock; stock calls 01BCC4E0 + 01BCADB0 pool pop). 03FB04DA, 081A2498, 08D4E9F8: rcx comes from a caller structure / arg ([rbp+0x18]), not decidable statically. The cfg arm is 01BCC4E0 ConfigureRetailTextureBackingAndLayout = p4 scope; no p3 code there. |
| 0E3D1F08 (deferred sampled-view list) | 01BCA490 (08D4EACE, 025D3195), 040D4180 (0386A8FE, 01BC668C), 02993F90 (02994039/CD/150), drain 0853028F/08530402 | Queue pushes are CPU bookkeeping kept stock by design (transient tag-2 arms); row252 placement drains them natively. 040D4180 / 0386A690 are keyedtarget (p5). 0853028F (01BCADB0 texture views) is lowered by row252. |
| 0E3D1F18 (final-view list) | 01BC6540 (03F70A87, 062E998B..062E9E20, 025D3D62), 08516FE0 (0386A926) | Same: stock queue, native drain in row252 (color/depth rebuild). 029A23FB..029A2642 already `native`. |

## Real gap found and closed: 08530402 `call 014CA270` in the row252 drain
Sampled (0E3D1F08) view over a transient buffer whose kind is not 0x1600 hit `bail!("buffer view 014CA270 is not lowered")`, i.e. the whole slot placement rejected and stock drain replayed (console V# pop from 0E3BEC80).
Owner API (new file crates/skylinevice-arena-host/src/sched/startup_row252_bufview.rs, module `sched::row252_bufview`):
- `lower_sampled_buffer_view(&BufferDesc{elements,stride,kind_word}, first, count, typed, &Tables) -> Result<(first,count,stride)>` byte range, stride 1.
- Keeps the drain clamp (085302C0..08530306), runs the shared validation port `startup_prim_misc::plan_buffer_view` with a synthetic 64 KiB-aligned base (planner already published backing+0x18 in stock), lowers Structured and Raw layouts. Rejects (Err, nothing published, stock replays) on: typed-format override (`typed != 0`), texel-format lane, validation failure (stock INT 41 path), zero stride, >32-bit ranges.
- `decode_views` in startup_row252_placement.rs calls it for `role == Sampled && !typed_kind` and emits the existing `ViewRecipe::Buffer`. No guest write, no pool slot, no new lock (runs under the existing list lock held by decode_views), no new exports.
Evidence: stock drain disassembly 08530137..0853073E (Capstone on eboot.elf), 014CA270 body, prim_misc plan_buffer_view tests. Not witnessed in a boot (08530402 had 6 hits in menu-x1); which layout those 6 hits use is unknown.

## Files
- new: crates/skylinevice-arena-host/src/sched/startup_row252_bufview.rs (4 unit tests, pure, no GPU)
- edit: sched/startup_row252_placement.rs (decode_views arm), prim/startup_prim_misc.rs (`with_guest_tables` made pub(crate)), sched/mod.rs (module line)
- new tools: tools/census/p3_pool_site_args.py (site arg decoder), tools/census/p3_dis.py (ELF disassembler); need `pip install capstone` and `python -I`.
- queue: target/ida-queue-r21-p3.json

## Integration lines (shared files)
- sched/mod.rs: `#[path = "startup_row252_bufview.rs"] pub(crate) mod row252_bufview;`
- startup_prim_misc.rs: `pub(crate) unsafe fn with_guest_tables`
- Arena DLL export list unchanged (no new no_mangle). Installers unchanged (byte checks untouched).

## Tests for the PARENT to run (I did not run them after the stop order)
- `CARGO_BUILD_JOBS=2 cargo test -p skylinevice-arena-host --lib row252_bufview` -> 4 tests; they passed once (2m52s build) before the stop order.
- Full `cargo test -p skylinevice-arena-host --lib`: one failure seen, `startup_prim_misc::tests::format_table_matches_the_census` (exit 1). I did not check whether it is pre-existing on efa73b5 (it reads census data, no change of mine touches the format table). Parent: run it on the base to compare. The lib test binary opens WSI probe windows, so run it at integration only.
- Existing x64 fixtures for row252 placement unaffected by contract (only a previously rejecting arm now publishes); run the row252 python/x64 fixtures at integration.

## Remaining / next cut
1. cfg-bearing 01BCBCD0 (initial data: 0408F836 easing curves, 064EF* , 03C58479): native image + staged upload at 01BCC4E0 (coordinate with p4, which lists 01BCC4E0/01BCBCD0).
2. Typed-format override (`typed != 0`) and texel-format buffer views in the row252 drain: need a VkBufferView-capable PlacedView.
3. 08D4E9F8 / 03FB04DA / 081A2498 cfg args: confirm at runtime with one coverage boot.
4. Row252 `final rebuild over a buffer backing` still bails (no known stock producer).
