# Renderer default geometry

The original call at ELF `02F397CA` invokes the void initializer `02C1F840` after the calls at `02F397C0` and `02F397C5`. It returns to the original scheduler work at `02F397CF`. The initializer's copy call at `02C1FA55` resolves through `08F67840` and GOT `0A3EA9D8` to the libc `memcpy` import `Q3VBxCXhUHs`.

| Producers (ELF) | Logical Vulkan backing | Original owner slots |
|---|---|---|
| `02C1FB1A/FB69/FBBB → 014C9990` | Read-only storage, 4/9/8 elements of stride 16 | `0E77D008/10/18` |
| `02C1FBE8/FC09/FC30 → 02C1FF10 → 02C1F370` | UINT16 index templates, 96/168/192 indices | `0E77D020/28/30` |
| `02C1FE5D → 02C1F370` | 36 generated UINT16 index grids | 36 pointers starting at `0E77D040` |

The structured sources are the initialized stack span at `02C1FA5A..FAA0`, 144 bytes from `09EBD390`, and 128 bytes from `09EBD420`. The index templates retain the original vector-load order from `02C1F862..FA4C`. The generated grids run row-major over the six-by-six stock selector range. Each buffer stores as many whole patches as fit in 64 vertices. For row and column in `0..6`, a patch has `(row+2)*(column+2)` vertices. The loop emits six indices per quad with the original winding and base offsets. The two original scalar tables at `0E77D160` and `0E77D1B0` retain the counts used by the title, including at `00822E6C/2E85`.

The structured-buffer consumers converge at `00B8613C` and `00BD2270` through the selected slot address in RCX, and at `00BD36A5` through RDX. The static index selection converges at `0012B77D` with RAX holding the selected slot address. The generated index consumer reads the selected slot at `08D3AACA` and draws at `08D3AD52 → 00300190`. Translate or guard only the matching resource selection. Vulkan buffer contents, counts and strides are available through `renderer_default_geometry_buffer`. Each native draw submission retains its Arc until completion.

The startup gateway calls `skylinevice_prepare_renderer_default_geometry(image_base)` with SysV RDI. The cut is ELF `02F397CA`, PE RVA `02F497CA`, original bytes `E8 71 60 CE FF`. Return 1 rejoins `02F397CF`. Return 2 stops on invalid input or an unsupported failure. Backing allocation failure leaves that slot absent, matching the original constructor's null result, and later slots are tried. Guest resource-pointer slots stay null. Vulkan ownership is published once after the last initialized slot, before the caller resumes.

At original teardown `081E41DA`, `skylinevice_retire_renderer_default_geometry(image_base)` drops startup ownership. Return 1 replays `48 8B 3D 27 8E 59 06` and rejoins `081E41E1` for the original null-safe release loop. Return 2 stops. The byte export `skylinevice_renderer_default_geometry_is_native` tracks native owner publication and retirement.

An offline emulator ran the original CPU initializer and stubbed the import and console resource factories at the copy and publication boundaries. It verified all 42 input spans and both 36-entry scalar tables against the reconstruction. The 13,908 initialized bytes hash to SHA-256 `f1e6cc03a19d3c47602aadfda7a4bc265541dc462fc4eef0db973f619b623181` in original call order. The arena-host release check passed. The combined title boot and GPU consumers remain to be verified.
