# Typed native image formats and physical-channel masked stores

Base: `1add05e67745fab3d7fce232fd291bfa557e05bb`. Implementation is opt-in in the shared transformer, not a temporal/post adapter or resource owner. No renderer-context mirror, API/io/post_mask, runtime recorder, compositor or installer changes.

## Consumer API (exact names)

```rust
use sv_shader::{Comp, Options};
use sv_shader::reflect::{ReflectOptions, StorageImageFormat};

let mut r = ReflectOptions::default();
// CS935's proved recorder-local R32_SFLOAT storage view (NOT existing D32).
r.storage_formats.insert("USER[2]+0x20".into(), StorageImageFormat::R32Float);
// Float is already the default; this explicit matching hint is also valid.
r.comp_hints.insert("USER[2]+0x20".into(), Comp::Float);
let lowered = sv_shader::lower_with_reflection(&input, &Options::default(), &r)?;
```

The Rust variant is **`Comp::Uint`**, not `Comp::Unsigned`. For CS2641's proved static integer storage outputs:

```rust
for (path, format) in [
    ("USER[2]+0x40", StorageImageFormat::R16Uint),
    ("USER[2]+0x60", StorageImageFormat::R8Uint),
] {
    r.comp_hints.insert(path.into(), Comp::Uint);
    r.storage_formats.insert(path.into(), format);
}
```

Use a **fresh** ReflectOptions per stage/variant. For CS2642's packed *sampled* image_load inputs, insert only `comp_hints["USER[2]+0x0"] = Comp::Uint` and `comp_hints["USER[2]+0x20"] = Comp::Uint`. Do not insert storage_formats for a sampled view: explicit storage format selects a STORAGE declaration even for load-only descriptors. `image_load_mip` through storage still fails normally. A sampled UINT declaration emits integer OpImageFetch, not a float load/conversion. A typed storage declaration emits integer OpImageRead where the original actually loads.

For source-proved main2640/2646 contracts, the same interface supports `R32Uint` at +0x250 and `R8Unorm`/`Rg8Unorm` at the separately proved output paths, and Uint comp_hints at packed-history input paths. Those stages' branch/reset transformations are **separate ownership**; this change does not invent their specialization. Never mark primary +0x1b0 UINT merely because it aliases R32_UINT backing: its proved RGB9E5 sampled view is Float.

Available formats and helper results:

| StorageImageFormat | Comp | physical_component_mask | SPIR-V format | ExtendedFormats |
|---|---|---|---|---|
| R32Float | Float | 1 | R32f=3 | no |
| R32Uint | Uint | 1 | R32ui=33 | no |
| R16Uint | Uint | 1 | R16ui=38 | yes |
| R8Uint | Uint | 1 | R8ui=39 | yes |
| R8Unorm | Float | 1 | R8=15 | yes |
| Rg8Unorm | Float | 3 | Rg8=13 | yes |
| Rg32Uint | Uint | 3 | Rg32ui=35 | yes |

`StorageImageFormat::{comp(), physical_component_mask()}` are public const helpers. `ReflectedBinding.storage_format: Option<StorageImageFormat>` carries the explicit proof through reflection/declaration; unknown/default retains physical mask F. No new numeric override field is introduced. Normalized formats are Float, not packed-bit UINT views.

Static integer formats require matching comp_hints. The existing dynamic R16_UINT array alone retains legacy automatic Uint inference, R-only/single-mip/access-index/count/live contracts. An explicit wrong hint is rejected even when atomics/the legacy array would otherwise force Uint. Typed atomics are admitted only with R32Uint; R32Float is static, non-MS, non-array D2 and non-atomic. Typed sampling, incompatible component classes and unsupported dynamic typed formats fail rather than falling back to untyped output.

### Semantics and caller obligations

A store reads the old texel **iff** `physical_mask & !dmask != 0`. Physical channels omitted by dmask are extracted from that real prior texel. Absent channels are typed zero; source data advances for every selected original channel, including absent ones. Thus dmaskY cannot slide into X, and RG partial-X/Y preserves the other real channel. No write-only decoration substitutes for this rule. EXEC/live/OOB/coordinates/mip checks remain in their original code path.

The caller must prove exact view identity, component mapping, native format, supported usage/features and lifetime/synchronization. Include the **full exact-path format and comp_hints contract** in immutable shader/pipeline identity (along with source/adapter version and ordinary options); do not reuse a default module for a typed contract. This API does not allocate/clear images, establish image-content initialization or prove engine resource binding. R32Float does not authorize R32 storage access to D32. CS935's native intermediate/depth-only FragDepth publication remains with the output recorder owner, as diagnosed in `3e63b08d` section5 of output_initialization_evidence/CONTRACT.md.

## Executed CPU receipt

Private absolute target: `D:/SkylineVice/.worktrees/shared-image-formats/target/typed-build`. No shared caches, tests, interpreter, GPU, Vulkan device/window or title executed. `cargo check -p sv-shader --all-targets` and the same with `--features fxdb` both pass; production lower_all and the exclusive CPU example build successfully. The seven integration regressions in `tests/typed_image_formats.rs` are **authored and typechecked, not run** (R fullX/absent selections; RG partial/fullXY; no Y->X slide; typed load classes; bad Comp/shape/atomic; legacy R16 dynamic array/wrong-hint rejection; default RGBA preservation). Parent may run `cargo test -p sv-shader --test typed_image_formats` in its integration lane.

`receipt.json`, `default-per-key.tsv` and `reproduce.py` retain the actual CPU result and exact commands:

- Default checkpoint and modified build: **522 same keys,354 pass,168 pre-existing failures; zero status changes and zero pass->fail. All356 emitted base variants byte-identical**. This includes modules emitted for rows whose external validation fails; it is not356 successful rows. Default and opt-in results are not merged.
- Actual CS935 `db0928cbb39a1194`: source gather@7c/storeX@94 unchanged. Proved typed module emits **0 OpImageRead,1 OpImageWrite,1 OpImageGather**. QuerySize1, LogicalAnd4, ULessThan8, SelectionMerge6, BranchConditional6 and source GLSL extended operations3 remain equal to baseline. `spirv-val --target-env vulkan1.3` passes. These are static structural/guard checks, not a GPU equivalence proof.
- CS935 original default SHA256 `b5b47994eb1a47132d16cc39911f20fa38f44752fd413acac51c24a8c4207026` was actually reproduced from the base. New production typed module SHA256 **`638e87b8ab1327ece6abee5432e492a41b79e6d26ffb9941048d8e47e1e60614`**,11464 bytes. It is not the earlier diagnostic-only `0bb0fe...` candidate; no claim that candidate came from this implementation. The example uses default debug-name options; lower_all's named baseline explains an unrelated OpName difference in this cross-tool comparison.
- Actual CS2641 `45ddedddccb53749`: R16ui/R8ui UInt outputs lower and pass spirv-val;2 writes/0 storage reads; source sampled Float inputs unchanged.
- Actual CS2642 `89ea2e65da829983`: packed UINT sampled inputs lower and pass spirv-val. Its remaining output partial-RG preservation read remains because **no output format proof was supplied in that run**. This intentionally does not claim the separate temporal adapter is complete.

Raw SGAs/modules stay private in target. Source header/code/SGA SHA256 identities are recorded in receipt.json. Before-run default build was made at the exact base before editing reflect/mem files, using the same private target, `cargo build -p sv-shader --features fxdb --bin lower_all --bin reflect_probe`; the original default report/module directory is target/default-before{.tsv,/spv}. Run the committed reproduction script with those baseline paths, the manifest and a fresh output directory to repeat comparison. An independently rebuilt baseline from the exact base is interchangeable.

Independent read-only other-family review found no lowering-logic defect; its evidence-example feature-gating bug and atomic-test gap were corrected. Review did not run tests/builds or approve runtime integration.

## Primary specification sources consulted

Official source copies cached locally under ignored `.Vulkan-Encyclopedia/docs/`; no shipped title payload is included here.

- Khronos Vulkan-Docs `main/chapters/formats.adoc`: native component counts/classes. SHA256 `a57a5e7d399dd518f6b771faa95d24d08ec2137cc52603ac1fbb1658951d9cec`.
- Khronos SPIRV-Headers `main/include/spirv/unified1/spirv.core.grammar.json`: ImageFormat enumerants and StorageImageExtendedFormats requirements. SHA256 `efd18038957f4f2feccc7363022bc83f429a45eacd7502fffee980c4d50846d4`.
- Khronos SPIRV-Docs `main/latest/SPIRV.html`, OpImageWrite: Sampled=0/2 image, matching texel sampled component type, explicit format or matching formatless capability. SHA256 `d618aabeb5d00ba19bb377a97c243f7baf1e77ad900af5e0ace4252e1ef4df5f`.

These are retrieved primary source revisions pinned by content hash, not a claim that today's upstream stays immutable. Registry HTML was blocked403; the official GitHub source mirror was used instead. Renderer/resource/feature enablement and visible output remain the integrating owner's responsibility.
