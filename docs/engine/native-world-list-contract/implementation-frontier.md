# World consumer implementation — blocked, not installed

> Update for 2026-12-12. [World64r](../boundary-coverage/world62.md#world64r-technique-registration-and-admission) restores the four device registrations, serializes the original registrar and captures immutable profile keys per ordinal in both mounted catalogs. Native job 65 now selects techniques against the captured publication during normal startup. The missing admission described below reflects the earlier revision. Cold loading, world draw submission and downstream GPU work remain open.

Task `t_ecf3cb67`, coherent source `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`.
This is a partial implementation receipt, **not task completion**. No whole-job
world owner, production `NativeListSink`, mode-2/active-PathA GPU owner, or live
list→PreparedWorld→submission chain was installed. No title/GPU/test execution
was performed. Parent integration and QA remain gated.

## Code implemented

- `native_geometry/world_proxy.rs`: constructor-proved native resource identity
  and rope config row inputs. The resource gate, full-width key, u32-wrapping
  registry stride, first matching zero override, mask/type limits and absent
  record distinctions match the original instructions. An unjoined earlier
  heterogeneous node is a named input frontier, not a miss. These functions are
  compiled **without production callers**; they are not proxy render owners.
- `world_material` / `world_select` / `world_raster`: material plans now retain
  exact image/effect source identity. Selector and raster joins check those as
  well as mounted readiness, effect ordinal and pass identity. The material
  catalogue also checks the pass publication's readiness and effect ordinal.
- Existing row180 `Tables` can own frozen `AdmittedProfileKeys` and the matching
  `OwnedEffect` lease. `retain_effect_slots_at_load_with` is the explicit
  admission seam; `owned_world_profiles` returns the same captured publication
  or its frozen diagnostic. No second catalogue or draw-time refresh exists.
- **Admission is intentionally not wired to lazy `retain_effect_slots_with`.**
  Review found no proof that an arbitrary first native retain coincides with the
  original title effect materialization. Normal retain does not read the title
  profile registry, does not block unrelated effect publication, and records
  that the required admission event was absent. The new explicit source API has
  no installed live caller. A failed explicit admission also preserves ordinary
  effect publication and is not retried on later registration.
- Corrected the baseline selector's tail policy. Original `0851FD64..0851FD8D`
  fills unregistered load-time profile rows through 154 with `ff`; those remain
  legitimate selector misses and can take the permitted fallback. They must not
  join a later live row, become a synthetic hash-zero row, or fail as missing
  input. An unavailable snapshot is a separate error. Empty technique names hash
  to zero as stock rather than being newly rejected by admission.

Authored regressions cover native resource/rope inputs, original tail/fallback
policy, empty names versus absent rows, same-name/different-address material
rejection, frozen publication and nonfatal missing-admission/no-retry behavior.
Only compilation was performed. No list→GPU acceptance regression exists yet.

## Source joins recovered

All locations below are original retail ELF VAs. Raw read-only query output is
retained in this worktree's `target/world-child-*.txt` and
`target/world-lifetime-frontier.txt`. `audit.py` rechecks the constructor-joined
RELA values, key instruction bytes and original ELF hash; it regenerates the
authoritative TSV join and naming queue. Names are queued, not applied to IDA.

### Composite slot6 ABI

`000AF6F3`, `000B234D`, `000B4253` supply only RDI=self and RSI=`rec+10`.
`003E85D0`'s apparent incoming GP/vector arguments are weak-call decompiler
artifacts. `003E8C1F` supplies the EDX consumed by `003E8C23`; the ordinary arm
selects transform offset `160`/`1A0` locally at `003E86BE`/`003E8BA7`.
`01180F50` case3 calls `01493920`, stores vptr `0A34D1F0` at `011812EF`, and a
caller publishes the object at entity+28 (`0117BDDE`). This proves the slot6
layout and two-argument ABI, not live queue coverage or capture/replay lifetime.
The wider **outbound** call `003E9C0D` builds its own transform/byte/stack inputs;
its constructor-joined target is mixed `063798F0`, not a stock-safe continuation.

### Resource extension and attached config

`0672F852/5C` initializes `C1501D4=30` via a packed qword store at `C1501D0`.
`06733030@067330F2..067331BD` constructs `0A1C60E0` and prepends its payload node
at record+10. RELA `0A1C60F0→0673A640` selects the leaf type getter;
`0A1C6100→06738BD0` copies source+10 into payload+8. The lookup is precisely
`028ACBE5..028ACFDD`. Unknown earlier heterogeneous nodes remain unclassified.

`036EB7E0` publishes selected config at rope instance+260; `01182F8B..01183421`
passes the selected object into proxy+150, excluding the type1 factory arm.
`030CC420→0A34CE18` selects row0; `03820BE0→0A34CE98` selects
`1+u8[config+70]` through `0617AFC0`. Constructor zero does not pin the row.

### Alternate-scene child constructors and map

`06341410` initializes vector capacity/count/pointer at outer+840/+844/+848.
`0638CCD0` populates it through factories registered by `062ED910` at `B422ED0`.
Children are inline at group+18, count+14. Existing-group append is
`0638DB41/44`; new-group construction/transfer/publication is
`0638DF1C/22→07D0F2F0@0638E048→0638E268/6F`.

| Selector | Factory | Actual child vptr | +108 operation |
|---|---|---|---|
| 0 | 063E0F90 | 0A2603C8 | 07D09830 |
| 1 | 063E10B0 | 0A38AA80 | 07D09BA0 |
| 2 | 063E11A0 | 0A38B0A0 | 07D09BA0 |
| 3 | 063E12A0 | 0A38B220 | 07D09BA0 |
| 4 | 063E13A0 | 0A38AF20 | 00CFAB70 |
| 5 | 063E14E0 | 0A38B6A0 | 00CFAB30 |
| 6 | 063E15F0 | 0A38B820 | 00CFAB30 |
| 7/8 | 063E16F0 | 0A38AD80 | 07D09BA0 |
| 9 | 063E1870 | 0A38B3A0 | 07D09BA0 |
| 10 | 063E1C40 | 0A38B520 | 07D09BA0 |

Metadata selector11 remaps to1/0 for subtype0/1; other subtype does not allocate.
Nearby tables 70 bytes earlier were false address-point candidates: `00D53660`
is +68 on the **constructed** objects, not their +D8 predicate. Real +D8 calls
`07D12110` (selector0) or `07D151E0` (other joined children). Thus `0638AE4F`
can select the four methods above; `0638B07D` selects only the two CFAB methods
because the other two cache-hit arms are inlined. Neither callsite is proved to
select `022C3AF0` or `00011550` through this publisher.

`v229` is a stack hash map, not a SIMD result: `0638AE1A..41` sets bucket-count2,
count0, controls at+10 and+1A0 to80. Each190-byte bucket contains16 controls and
16 entries of18 bytes `{key,head,tail}`. Header+8 is not initialized there.
Trailer+330 is assigned **after** collection (`010D8130` for key9, null otherwise).
`02DC9370` rehashes into the persistent map and copies that trailer; the stack
map itself does not escape. Node chains do: child+0, outer+8, draw-mask index+10,
draw-param halfword+12, next+18. `003E77F0` invokes trailer at `003E7C5D` and
replays nodes through **outer** +188 at `003E7D4E`. `06F684C0/06F703E0` returns
marked nodes. Copying headers/nodes is not an ownership proof for child/outer.

## Exact remaining blocking source contracts

1. **Original effect admission event.** Existing `sched/effect_services.rs:35–76`
   and row180 retainers publish native objects from lazy named consumers; they
   do not establish the `0851E830` materialization-time profile prefix for a world
   binding. I could not establish an equivalent stable original load publication
   from this seam. Required input: the real title load producer and its stable
   profile snapshot/ordering, before a native object is first exposed. The code
   deliberately does not pretend first native retain supplies that evidence.
2. **Deferred child/outer ownership and replay cut.** Constructor/method closure
   is now known, but I have not established the producer/destructor happens-before
   contract that keeps the pointed-to objects live through deferred replay, nor
   the native meaning of every selected outer+188 replay body. Rebuild/destruction
   reaches `003A9F90` from `0638CCD0`, `00684800`, `01C794C0`; replay reaches
   `003E77F0` from `003E81B0`, queued `011F9F10`, and `013191B0`. Pooled xrefs show
   these independent call paths, not a common lifetime fence. Required input:
   owning scheduler/publication/retirement join or an existing equivalent title
   CPU-object lease service, plus selected +188 native-output contract. GPU
   resource leases alone do not keep these CPU source objects alive.
3. **Visibility native-output contract.** Job67 `011F9F10` is actually queued at
   `019176E6/F0` and consumes the deferred map through `003E77F0`; it is absent
   from the baseline job table. Jobs69/70/71 are not a replacement for it. Mode2
   and active meshlet PathA need their true resource/indirect-output producer and
   consumer spans/lifetimes before this chain can use `WorldRaster::prepare`.
   No mode0 pin, dropped meshlets, classic-source substitution or stock mixed
   +188 callback was introduced to get past this gap.

These are unresolved source/ownership contracts, not requests for a user UX or
architecture choice. The task must remain blocked rather than declaring the
requested implementation installed. Returning another successful handled/skip
or forwarding stock slot6 would hide the missing work.

## Verification and parent commands

Private `CARGO_TARGET_DIR=<this worktree>/target`; never shared `wk-r57`.
`cargo check -p skylinevice-arena-host --lib --tests` and the static ELF/TSV audit
passed. Existing repository warnings remain. See the accompanying JSON receipt
and `target/world-check-gated.log`. Test execution is reserved for the parent:

```text
cargo test -p skylinevice-arena-host --lib native_geometry::world_proxy::tests -- --nocapture
cargo test -p skylinevice-arena-host --lib native_geometry::world_select::tests -- --nocapture
cargo test -p skylinevice-arena-host --lib startup_output::startup_row180_passtables::tests::world_profile_admission_is_frozen_at_owner_publication -- --exact --nocapture
cargo test -p skylinevice-arena-host --lib startup_output::startup_row180_passtables::tests::profile_capture_failure_does_not_block_existing_effect_publication_or_retry -- --exact --nocapture
cargo test -p skylinevice-arena-host --lib native_geometry::world_material::tests -- --nocapture
cargo test -p skylinevice-arena-host --lib native_geometry::world_raster::tests -- --nocapture
```

The exact Rust module prefix for the two row180 tests must be confirmed from
`--list` before using `--exact`; success with zero matched tests is not acceptance.
Independent focused review found and prompted the nonfatal/explicit admission
change, original `ff` tail correction, empty-name handling, earlier vptr check
and added source-input edge regressions. There was no second independent review
of the final corrected diff. No Vulkan API changes, fixture, stage build, title
boot, gameplay, screenshot, reload/exit or soak acceptance is claimed.
