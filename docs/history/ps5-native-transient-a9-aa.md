# A9–AA transient image bank

The normal row-179 trace reports seven distinct type-`0981` backings, IDs `0C..12`, with inclusive first pass `A9` and last pass `AA`. ELF `040C3600` derives the bank extent through `040C3670`, retires the previous bank via `040C363B → 040C3770`, and supplies the packed range `AA00A9` at `040C3650` before tail-entering `040C3AA0`. The latter allocates the bank's original wrapper and backing records in order. Other callers use the same functions, so the bridge qualifies the actual bank at ELF `0C064600` (PE RVA `0C074600`). [Normal boot trace](../../target/ps5-menu-regular-ui-row179-taa-extents.log)

| ID | Stock factory call | Bank offsets | Extent |
|---|---|---|---|
| `0C` | `040C3B2F` | attachment `08` | Full |
| `0D` | `040C3B6C` | attachment `10` | Full |
| `0E` | `040C3BCD` | attachment `18`, sampled `40` | Full shifted right by 1 |
| `0F` | `040C3C82` | attachment `20`, sampled `48` | Full shifted right by 2 |
| `10` | `040C3D37` | attachment `28`, sampled `50` | Full shifted right by 3 |
| `11` | `040C3DEC` | attachment `30`, sampled `58` | Full shifted right by 4 |
| `12` | `040C3E9E` | attachment `38`, sampled `60` | Full shifted right by 5 |

Each backing registers through `0386A690 → 040D4180`. ELF `040D44A8` publishes the backing at node `+10`, `040D44BD/44C7` write first and last pass, and `040D4508` connects the backing to node `+18`. The bridge checks both directions, the exact pass pair, ID, original single-level geometry and sampled-view ownership. The stock format is `1A` for all seven. Full-size attributes are option `00`, usage `28`. Pyramid attributes are option `10`, usage `A8`. The bank uses the shared keyedtarget image builder and engine format table, retaining separate sampled and attachment bindings for each root, a storage binding for each pyramid root, and independent allocation and lease identities for all seven records. The seven call returns intentionally stay outside the generic entry admission table: this exact bank owns batch publication and retirement at its existing cut.

The first known engine consumer calls `062BBE30` at `03857754` with this bank. Depending on the real predicates, one full-size attachment enters through `062BC9C8`; the other is selected at `062BC090` or `062BC776` and reused at `062BC104/1CA`. The pyramid path copies the five attachment and sampled wrappers at `062BC88A..8AF` and passes them to `062B3420` at `062BC8C5`. The normal planner trace supplies the inclusive last pass `AA` for every backing. Which conditional shader operation runs last inside that pass remains unverified. Shutdown follows `06597A71 → 040C3770`; resize goes through the same retire routine before re-creation.

The native publication allocates image/view backing before first use in the verified mode-zero creation path. It leaves contents undefined until the original writer is translated, and it exposes sampled and attachment bindings through the shared planner. It uses no implicit clears, copies, shared memory aliases, or data transfers between these records. The GPU uses and any storage descriptors still need producer translation. Guard the selected `03857754` path and keep mode-one admission guarded. The stock bank retains its pointers and destructor. Each planner registration is removed before the stock pointers are freed, with recorded native work retaining its own lease through completion.

| ELF cut | Original bytes | SysV arguments and continuation |
|---|---|---|
| `040C3EF8` | `48 8B 05 A9 60 32 06` | `skylinevice_publish_transient_a9_aa` takes mapped base in RDI and original RBX bank in RSI. On 0 (unrelated) or 1 replay the cookie load and rejoin `040C3EFF`. On 2 guard. |
| `040C3770` | `55 48 89 E5 53 50` | `skylinevice_retire_transient_a9_aa` takes mapped base in RDI and original RDI bank in RSI. On 0 or 1 restore original RDI, replay prologue and rejoin `040C3776`. On 2 guard. |
| `03857754` | `E8 D7 46 A6 02` | Guard when `skylinevice_transient_a9_aa_native` is set. Otherwise replay original call and rejoin `03857759`. |

The hook windows matched the extents-stage PE at ELF VA plus `0x10000`. The locked release check passed. The focused CPU decoder test passed in isolation and rejects changed lifetimes, mismatched sampled owners, and rounded-up extents. The combined normal boot and actual GPU consumer remain to be verified.
