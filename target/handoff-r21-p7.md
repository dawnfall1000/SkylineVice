# Round 21 p7: command-buffer register writers, lowered at the state flush chokes

Branch `restructure/r21-p7` (worktree `D:/SkylineVice-wt/r21-p7`, base `restructure/r21` efa73b5). Static only: ELF disassembly with capstone (`scratch/p7`, scratch only), no IDA copy opened, canonical IDA untouched, no boot. Names queued in `target/ida-queue-r21-p7.json`.

## 1. Where the 21 producer sites really sit (ELF VAs, base efa73b5)

| primitive (brief sites) | enclosing engine function | reached from | base coverage |
|---|---|---|---|
| `SetCxRegistersIndirect` 00129F30 0012A077 0012A4E5 0012A5C7 0012AB56 0012AD10 0012ADD3 0012AED8; `SetShRegistersIndirect` 0012AEF8 0012AF76; `SetUcRegistersIndirect` 0012AE03; `SetIndexSize_0600` 00129ED5 | `00129BB0` FlushRetailPendingDrawState (`rdi=ctx`, `rsi=dirty`; 8-byte prologue `554889e541574156`) | 25 direct callers (all draw/dispatch emitters: `0006E830`, `0008DF30`, `00074A50`, `0001F280`, `00300190`, 9B250 pass bodies, render-pass bodies `002Cxxxx..0031xxxx`) | colour/depth `SetCx` calls skipped by RT-COLOR `0012A4D5` / RT-DEPTH `0012A541` (reader_chokes) when the view is native. Entire flush bypassed when `0006E830` / `0008DF30` take the native reader-draw entry (status 1). **All other emitters: stock, uncovered** |
| `CbSetShRegisterRangeDirect` 00129898 001298DA; `GetDataPacketPayloadAddress_0090` 001298EB | `00129840` (SH range writer, `rdi=ctx+12610`, `sil=table kind`, `rdx=record`) | `002EC680` (bind builder), flush `0012B0A7/0012B0E1`, 11 other callers | same as above |
| `SetShRegistersIndirect` (via `0012AEF8/76`), flush tail | `002EC680` (`rdi=ctx`, `rsi=dirty`) | 14 callers + tail jump `0012B07D` from the flush (why unwound chains show `002EC680` directly under `0006E830`) | same |
| `SetNumInstances` 0006EB50, `SetUcRegisterDirect` 0006EB7B | tail of `0006E830` DRAW-AUTO | draw emitter itself | bypassed when the DRAW-AUTO entry is native; stock otherwise. Belongs to p8's draw emission, left alone |
| `CbNopGetSize` 000AF115, 00139D15 | `000AF000` (rollover nop, p9 command-context) and `001399A0` (CondExec/Jump patch emitter, p8) | pure size query | not a state writer; no owner (pure function) |
| `CbSetShRegistersDirect` 000381BB | inside the htile fixup decoder `00038166` | toolkit_ops entry window | toolkit_ops owns this decoder; **not re-verified here** |
| `CbSetShRegistersDirect` 031DD8FB 031DDC3E 08F26B58 | `031DD2E0` clear materializer | MaterializeColorTargetClear | p4/p6 territory (08F26B58 is a p6 sink); untouched |

Callers of the flush never use RAX afterwards (checked at all 25 sites; `002EC680` likewise), so both are void for the replacement.

## 2. The primitive and its owner

The register writers are the console half of one engine operation: packing `ctx` render state into DCB register lists. The engine meaning (colour/depth targets, viewport, scissor, blend, raster, stream, SH user-data tables) is in `ctx`, which the native draw owners already read directly. The cut is therefore the two flush entries, not the writers, and not one arm per writer site.

`crates/skylinevice-arena-host/src/prim/startup_state_flush.rs` (new, std-only):
- `enter_native_emitter(ctx) -> NativeEmitScope` (thread-local, LIFO, `!Send`). A native emitter (reader-draw owner now; `00074A50` and the pass bodies later, p8) opens it around its recording.
- Entry bridge `skylinevice_state_flush_choke(image, site, ctx, dirty) -> u32` (sysv64, **the one new export**), status 0 stock / 1 native / other -> focused UD2:
  - no open scope for `ctx` on this thread: **stock** (prologue replayed, stock body unchanged). With no scope opened anywhere the installed thunks behave exactly like the base.
  - scope open, `ctx+0x1E690` (pending deferred renderer ops that the flush drains through `000227E0`) = 0: **native**, console packaging skipped, `ret` to the emitter.
  - scope open and deferred ops pending, null ctx or unknown site: **stop**.
- Same contract as the native draw owner (`startup_reader_draws`): dirty bits `ctx+0x20` stay pending, caches `ctx+4905C/49060/49064/49068` and legacy-storage refcounts are untouched, so a later stock emitter re-emits them. The "work recorded" byte `ctx+0x12124` stays the emitter's responsibility.
- Lock audit: no lock. Thread-local scope stack + relaxed `AtomicU64` counters (`counters()`).
- Not done on purpose: the leaf writers (`00129840`, `001299B0`) have no thunk. Their callers outside the two entries (`00AA562C`, `0125430C`, `0129114C/129 14AC/1291 84C/129 12FC/12916 5C` family, `01524AEC`, `002E0F1C`, `002E7C8B`) are separate emitters/bind builders; they join this owner by getting their own scope, or by a third entry window at the shared leaf if p8 proves their inputs. Listed under "remains".

Installer `tools/title-startup/installers/prim/attach_ps5_state_flush.py`: `install_state_flush(...)`, `EXPORTS`, windows `00129BB0` and `002EC680` (8-byte prologues, byte-checked) plus four anchors (`00129D74`, `00129D7B`, `0012B07D`, `002EC68E`). All checks precede any retarget.

## 3. Tests (all run, passing)

- `rustc --test` of the module: 6/6 (stock without scope, native in scope, deferred stop only in scope, other ctx/thread stay stock, nested out-of-order unwind, null/unknown/counters).
- `cargo test -p skylinevice-arena-host --lib startup_state_flush` (CARGO_BUILD_JOBS=2, target `target/wk-r21-p7`): 6/6 passed.
- `py -3.12 -u tools/title-startup/tests/prim/test_ps5_state_flush.py`: ELF windows+anchors match; 3424 instructions of both functions scanned, no branch into a window interior; both staged PEs (`ps5-boot-current`, `ps5-boot-native-menu-regular-ui-smh-pe`) install 2 windows, every corrupted window/anchor byte refused with no partial patch; 13/13 x64 thunk checks against the real module in a fixture DLL (both entries: stock replay with rdi/rsi and callee-saved registers intact, native skip, other-ctx stock, pending-deferred focused UD2 with registers restored, counters 4/2/2).
- Arena DLL export list: only `skylinevice_state_flush_choke` added; row inserted in `tools/restructure/arch-exports.tsv` (the full refresh script rewrites ~290 lines, so only the row was added).

## 4. Integration lines (shared files; none applied except lib.rs/arch-exports)

1. `crates/skylinevice-arena-host/src/lib.rs` (applied): `#[path = "prim/startup_state_flush.rs"] mod startup_state_flush;` after `startup_reader_draws`.
2. `tools/title-startup/installers/abi/attach_ps5_arena.py`:
   - import: `from installers.prim.attach_ps5_state_flush import EXPORTS as STATE_FLUSH, install_state_flush`
   - export list (line ~619): append `+ STATE_FLUSH` after `+ READER_DRAWS` (last so earlier IAT ordinals are unchanged).
   - install: `install_state_flush(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)` in the "entry owners go last" block, after `install_reader_draws` and before `install_prim_keyedtarget`. Nothing else byte-checks either prologue (`test_ps5_prim_f68` only lists them as changed windows).
3. `tools/restructure/arch-exports.tsv` (applied): one row.
4. Scope opener, for the reader-draw owner (`startup_reader_draws::draw_entry`, p8 area): hold `let _scope = crate::startup_state_flush::enter_native_emitter(ctx);` around the native draw. It is currently unnecessary there (the native entries bypass `00129BB0`), so I did not touch that file. It becomes needed for any emitter that lowers its draw but still calls `00129BB0`/`002EC680` (`00074A50` rectangle pass: `00074B6C` is the call).

## 5. Remains / next cut

- p8: open a scope in the native lowering of `00074A50` (and `0001F280`, `00300190`, 9B250 pass bodies); the flush is then skipped for them without further p7 work. Their remaining console calls (`DrawIndexAuto`, `CondExec`, `Jump`) are p8's.
- Leaf writer callers outside the two entries (see section 2) need their own scope or a leaf entry window once their emitters are lowered.
- Evidence limit: the "console half only" claim rests on static reading of the flush body: its CPU effects are (a) dirty merge `ctx+0x20 -> 0x123B8 / 0x123B0`, (b) `ctx+0x12124`, (c) register caches `ctx+0x49064/49068`, (d) refcount release (`001299B0`, `002EC680`), (e) colour-target bookkeeping `0023F890` and deferred drain `000227E0`/`00250B00`. Native scope skips all of them, so a stock emitter after a native one must re-emit from the still-pending dirty bits. This is the same bargain reader_draws already makes; **not observed on a boot**. If a boot shows an engine consumer of (a)/(c)/(e) after a native emitter, the owner is the single place to add that replay.
- `0023F890` (colour target bookkeeping in the flush, `00129CA5` / `00129D68`) was not walked into; it is the next function to read if a native scope trips on target state.
- Census rows: the 21 sites above remain "uncovered" in the static census; after integration they are native-in-scope (flush) and bypassed-when-native (6E830/8DF30 tails). No census file edited.
