# Packed tinted-shadow target

The format-`56` allocation at ELF `04237561` is the secondary tinted-shadow MRT. Its attachment and writable view share one A1R5G5B5 UNORM backing. The stock white clear is `FFFF`, with B at bits 0–4, G at 5–9, R at 10–14, and A at bit 15. The initial resource request carries a clear value. Actual initialization and later preservation depend on the selected pass. The normal scheduler-capture run records a null result at line 590 and proceeds through the original optional branch. [Earlier resource and Vulkan probe](../../target/ps5-packed-scene-target-handoff.md) · [Normal scheduler capture](../../target/ps5-menu-regular-ui-row179-scheduler-capture.log)

## Raster producer

`02F2FE64` loads mounted `cascadeshadows_rendering` (mode-one declaration 19, hash `C26949CD`). The enabled MRT builder `02F3178D..02F319C5` resolves four techniques through the effect's original selector bytes, includes format `56` in color slot 1, and caches the two depth-state variants for each. The actual attachment bindings select a second view at `0644E7A5` or `0644EC91` when `[0BE85DDC] == 1` and `[0BE869C0] & 20h`. The draw's selector and variation reach `011DE090` through `0644A9FE / 0644AA22`. The common selection point `0644A9D7` has the effect in R15, selector in R14D, and variation in EBX.

| Technique | Selector and FXDB pass range | Vertex / pixel stage ordinal |
|---|---|---|
| `ShadowRenderTintedAlpha` (`8829E60D`) | 1, 17–33 | 33 / 103–119 |
| `ShadowRenderTerrainTintedAlpha` (`D592C080`) | 5, 85–101 | 33 / 103–119 |
| `ShadowRenderFarShadowsNoTerrainTintedAlpha` (`453A0559`) | 7, 103 | 34 / 155 |
| `ShadowRenderFarShadowsTerrainTintedAlpha` (`D1881969`) | 9, 105 | 34 / 155 |

The pinned AnyPS5 decoder identifies a compressed full-mask MRT1 export in all 18 distinct pixel stages selected by these four techniques. The separate `ShadowRenderNoMiscTintedAlpha` technique adds 17 shaders with the same export shape. For example, stage 103 (key `201CC30A205542E4`) exports MRT1 at code-relative `324C`. The fixed-state producer `02F2F886..02F2F898` enables independent blending and publishes slot-1 bytes `01 02 01 01 02 01 01 07`. This is ADD with ONE/ZERO coefficients and an RGB-only write mask. The raster write therefore replaces RGB and preserves the prior alpha bit even though the shader exports four compressed components. Binding a target with a forced clear or turning this into an unrestricted full-word store would change that result.

## Sampled and writable paths

The sampled selector at `00931DBF..00931E20` binds the backing through class-0 hash `1609AB73` (mounted registry ID `07B0`). Its peer uses the default texture when the two feature gates fail. This CPU binding does not identify which subsequent shader and sampler access the texture. Packed UNORM sampling precision remains relevant. The previous RTX probe preserved every packed code but observed 5-bit values expanded to 8-bit fractions rather than exact multiples of 1/31.

The writable slot is class-1 hash `99822A87`, mounted registry value `0104`. `0299691F / 02996928` registers it on the `cascadeshadows_classify` owner at `+7A`, and `0092FE51 / 009304D9` place the companion in the active context. Mounted classification declaration 17 has simple-clear, unified-clear and classification techniques. In the unified-clear pair the Raster CS (ordinal 121, key `B9BACA2B448F0191`) has a four-component image store at code-relative `154`, and the RT CS (ordinal 122, key `C3C2B069FD979EFC`) has one at `148`. Both use opcode 8, dmask `F`, D16 clear, and both also use single-component loads/stores on other descriptors. The static check does not join any of those image instruction descriptors to the active `0104` binding. It therefore does not establish a full-word overwrite, a preserved alpha bit on that path, or a specific storage conversion.

## One observation for the next existing boot

At `retail+0x00930B80` (ELF `00920B80`, original bytes `55 48 89 E5 41 57`), record the **first** dispatch whose stack return address is one of `retail+0x0644B1C9 / 0644B309 / 0644BDF7 / 0644C557`. These are the four dispatches in the original classification helpers. Use the existing debugger without switching either feature gate or forcing a nonnull target.

- Record the return address and original RDI/ESI/EDX/ECX dispatch operands. At this entry RDI is the active context. Capture its selected pass at `[RDI+0x12198]) and the shader object at `[RDI+0x10]).
- Read the active class-1 value from `[poi(retail+0x0BE946A8)+0x7A]` if the owner exists. With the verified value `0104`, record `[RDI+0x3BC8]` (the `+39C0` table entry at index 65), compare it to `[retail+0x0BF2A408]`, and retain the pass's resolved resource remap. A null original companion confirms the optional route still provides no concrete storage descriptor to inspect.

The existing scheduler trace ends before this evidence is available. Startup wiring stays on the stock null route. The raster contract narrows the native candidate, but it does not discharge the compute descriptor association, sampled precision, or first-use guards. No title run or canonical database edit was performed.
