# Row 180 nested subsurface resource bank

**Status:** the source integration is applied. The 20 shared cuts moved from the row 181 installer to one caller-qualified dispatcher. The old integration patch is retained as a proposal record, not a patch to apply again. Release build and fresh-baseline PE attachment passed; all 586 arena imports resolved against the built DLL. No live boot ran for this batch. The previous staged PE has a JMP at all 20 shared cuts; do not stack detours on it. The cold `+0x98` geometry branch remains guarded.

## Stock path and publications

Addresses are ELF VAs; PE RVAs add `0x10000`. Original `eboot.elf` SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. All edges below are static, not boot witnesses.

- `02997845 → 0386E7D0`: settings provider vtable `+0x50` at `02997827` either equals `01D2B6B0` (inline `+0x808`) or is called at `0299787A`; either way the wrapper receives the selected address `+0x410`. It sets `BF1FEE1` from signed `[settings+0x74] < 2`. The width/height producers `0386D1F0/0386D140` use settings dimensions `+0x1F8/+0x1FC`, ratio selector `+0x140`, and optional provider override (`E6B6F78`). The wrapper conditionally arithmetic-shifts both axes by one and passes them in EDX/ECX, with independent R8D/R9D from `BF6DFB8/BC` clamped from zero to one. The engine's formulas and stock stores stay in place.
- `0386E854 → 0386E900`: exact relocated `BF1FDB0` owner in RBX, packed label `0x00550051`; saved parent returns `0386E859`, `0299784A`. Row 181 still uses `064AEA58`, `0699C0E3` and its own Rust registry; other owners replay stock. The separate R8_UINT companion at `0386E8AE/E8C9` is outside this batch.
- `0386E98C` publishes the `R16_UINT` root at `+0` (extent `ceil(R8D/4) × ceil(R9D/4)`, one mip, usage `0x88`, zero clear value), rejoining at `E991`. Its null branch at `E99B` skips the alias. `E9BD` cuts before a stock wrapper byte access; `E9F4` publishes the same-image writable view at `+8`.
- `0386ED5A` publishes `RGBA16F` at `+0x90`; descriptor uses the selected EDX/ECX extents from function entry (low 16 bits), format `0x0A`, four mips and usage `0x88`. `ED5F` is the original store. Native image backing begins undefined; the bridge does not submit a clear or fill.

| Buffer / alias | Owner offsets | Logical geometry |
| --- | --- | --- |
| `0386EA31/EA5D` | `+10/+18` | `max(1, ceil(R8D/4) × ceil(R9D/4) × 16)` records × 8 bytes |
| `0386EA95/EAB3` | `+20/+28` | one `R32_UINT` word |
| `0386EAE3/EB01` | `+30/+38` | same count/stride as first, independent allocation |
| `0386EB37/EB59` | `+40/+48` | one `R32_UINT` word, independent allocation |
| `0386EB9B/EBC6` | `+50/+70` | `ceil(W × H / 32)` `R32_UINT` words |
| `0386EC02/EC2D` | `+58/+78` | same after logically shifting both W/H right by 1 |
| `0386EC6B/EC99` | `+60/+80` | same after shifting by 2 |
| `0386ECDA/ED08` | `+68/+88` | same after shifting by 3 |

`W/H` are the selected EDX/ECX axes at `0386E900` entry. Formulas describe normal positive dimensions; the original preserves the exact 32-bit wrap/shift arithmetic. The live count/stride are EDI/ESI for the first four and ESI/EDX for the bitsets; previous roots are at `[rsp+0x10]` and `[rsp]`, respectively, at the pre-call JMP. Full-range aliases use offset zero; stride-8 aliases denote storage ranges, stride-4 aliases use same-backing `VkBufferView`s. All buffer cuts rejoin at site+5. Allocation exhaustion returns null; a missing root with no previous alias goes to the original alias constructor and its `0135E038` assertion. An invalid native recipe/owner/token or an unsafe replacement traps. The row 180 alias bridge passes original RDX as fourth SysV argument in RCX. The preexisting mirror alias thunk sends it to R8 instead; the proposal leaves **mirror behavior unchanged**, so row 181's separate ABI fix remains for its owner.

## Cold +0x98 admission and unresolved uses

`ED66` skips allocation when `[owner+0x98] != 0`. On the null arm the TLS handle is initialized if necessary and `-1` skips the cold path. The heap is TLS `-0x140` (falls back to `E7911A8`); `EDFE` calls its virtual allocation with `(0x40,0x10)`. `EE03` branches to the original heap failure path on null. On success stock zeroes all 64 bytes and stores the child pointer at `EE31`. Cut only at `0386EE38`: row 180 requires its exact ancestry and owner, RDI equal to the just-published child, 64 zero bytes, and `(ESI,EDX,ECX,R8D,R9D)=(0,8,16,1,4)`. Expected cold admission traps separately from a mismatched ABI; row 181 retains its existing cold trap and unselected owners run `05C7E740` with the original return word `0386EE3D`. The original `AL` test, subsequent TLS check and `int 41` are not bypassed.

`05C7E740 → 08541E80` invokes `05C7E880 → 02C16D50` up to three times (outer selector 0), writing three distinct results at child `+0/+8/+0x10`, flags at `+0x18`, and rolling back published children on failure. The exact callback recipe is `(8,16,1,null,4,1)`; `02C1F56E` computes 128 bytes per backing, with neither a source-copy recipe nor bit-3 internal alias on that arm. The wrapper at `01325D12 → 0133DEE0` checks `+0x98`, then loads `+0x90` and bitset buffer roots; subsequent CPU/GPU data production, first-use scopes and the three-slot generation/retirement contract are not lowered. The later pass frontiers at `036B68D2` and `036B697E` take the owner into `064AB0F0/064AB6C0` and `064ABF40/064ACBD0/064AD440`. The new active-owner guards fence these known readers and `064DDA53 → 064AECB0`, the legacy alias-first destructor. The destructor also releases all three child entries before freeing the `0x40` shell. No GPU consumer or queue last-use has been observed, so the bank is held for boot lifetime; reload is not supported. Do not remove the cold/consumer/teardown guards until those operations have native bindings and lifetime evidence.

## Checks and annotation queue

- `test_ps5_row180_nested_subsurface.py` compares the original ELF to the staged scaled-target PE, then executes newly emitted thunks in a synthetic Windows mapping. No retail process is launched. The scoped handler witnesses separate exact/changed/mirror cold traps and checks original stock-call return addresses and outgoing stack arguments.
- The isolated checkout copy with the proposed integration passed `cargo check --release --locked --offline`. The real-device fixture passed on an NVIDIA GeForce RTX 5080 using the production renderer pool: all 19 tokens were distinct, the RGBA16F resource retained four mip levels, and only the stride-4 aliases used `VkBufferView`. Run with `cargo test --release row180_nested_subsurface_vulkan -- --ignored --nocapture` after wiring. Neither fixture establishes title-side publication or a GPU pass.
- Annotation queue for the canonical writer: `0386E7D0 PrepareSubsurfaceNestedResources`, `0386E854 CallSubsurfaceNestedBank`, `0BF1FDB0 SubsurfaceNestedResourceOwner`, `0386E900 PrepareSharedSubsurfaceAndMirrorBank`, `0386E98C AllocateNestedR16Uint`, `0386E9BD AliasNestedR16Uint`, `0386ED5A AllocateNestedFourMipRgba16f`, `0386EE38 AdmitColdNestedGeometryBank`, `01325D12 ConsumeNestedSubsurfaceGeometryAndBitsets`, `064DDA53 RetireSubsurfaceNestedResourceOwner`. No IDA edits made.
