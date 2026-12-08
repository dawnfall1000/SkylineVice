# EntityMask post-effect startup

The row 179 continuation calls `0394AB20` at ELF `064B1665`. The callee enters the original thread-resource scope before its required `EntityMask` lookup at `0394ABA7`. The mounted mode-one FXDB has declaration 61 for hash `6BB06574`, with 13 techniques and 19 passes. Its `ApplyFog` technique (`C1D31681`) is selector 12. BEXTR control `0x090F` at `0394AD01` extracts first-pass index 18 from the original technique word `010900F9`. The native declaration retains the mounted vertex and fragment stage identities for that pass.

The initializer publishes selector and semantic scalars. The ordinary mounted semantic results are class 0 `DB78DDC9 → 074C`, class 0 `B806F47F → 0024`, and class 3 `64C80223 → 03A5`. It interns the color key at `0394AC5F`, the depth/stencil key at `0394AC96`, and the ApplyFog render-configuration record at `0394AD0E → 0252DC90`. The last call retains an engine cache key. It has no image extent, attachment handles, command recording or GPU submission. The native owner retains the exact fixed-state keys, including the shared raster preset from `08543EE0`, and attachment compatibility from the recipe's `1C/31/14` fields (RGBA8 UNORM, RG8 UNORM, D32 SFLOAT).

`03841D29` first loads the guest effect pointer on either ApplyFog branch. Both branches use the cached configuration through `0197A7F0`, then converge on the three-vertex draw at `03841E80 → 0006E830`. The native recipe is available there via `entity_mask(image)`. The draw producer owns attachments and shader execution. Guard the original ApplyFog edge while the native recipe owner is active. The independent semantic readers at `03841702`, `06491C07`, and `0092ADE6` consume the scalar IDs.

| Hook | Verified ELF bytes | Contract |
|---|---|---|
| `0394ABA7` / PE `0395ABA7` | `E8 14 E4 FF FF` | Call `skylinevice_prepare_startup_entity_mask` with mapped PE base in SysV RDI. On 0 replay `03948FC0` and rejoin `0394ABAC`. On 1 run the original `0394ABB3` call to `01C9CC60` and `0394ABB8` decrement of `[RAX+0xC00]`, then rejoin the stock cookie check at `0394AD1A`. On 2 trap. |
| `03841D29` / PE `03851D29` | `48 8B 1D 98 D0 B8 07` | Guard when `skylinevice_startup_entity_mask_native` is set. Otherwise replay and continue at `03841D30`. |
| `062A82C0` / PE `062B82C0` | `55 48 89 E5 0F B7 3D DB B3 65 04` | Call `skylinevice_retire_startup_entity_mask` with mapped PE base in SysV RDI. On 0 replay and rejoin `062A82CB`. On 1 return from the original entry frame. On 2 trap. |

A stock FXDB hit or absent native declaration keeps the original mandatory lookup, including its failure path. The native path leaves the guest effect and configuration pointer slots untouched. The stock destructor releases the two owned state references at `062A82CB/062A82D8`. Native retirement releases the matching recipe owner. Consumers retain their Arc across any in-flight use.

The local mode-one FXDB probe verified the declaration, pass and registry IDs. Hook bytes matched the staged LOD PE. The locked arena-host release check passed. The combined title boot and GPU draw are pending.
