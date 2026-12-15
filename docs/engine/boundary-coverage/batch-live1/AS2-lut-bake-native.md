# Brief AS2: native postfx_lut compute bakes (RecordPostFxLutBake 06492830 compute arm), PO-16 row 94 and PO-25 rows 172a/b

## Diagnosis (director, live3o)
PO-16 now refuses at row 94 every world frame. All nine `06492830` calls take the **compute arm** (T non-null). Live selections seen: `03848176 L=0x90cd51500 T=0x10171a8660 t=1 n=0 → config 19 (Blend4WithBaseLayerCompute CS952) selector 16`, and `03848194`/`038481B2` with `t=0 n=0 → config 16 (IdentityCompute CS955) selector 19`, etc. The selector rule is implemented twice: `po16.rs` (`lut_config_index` / `lut_selection` / `lut_config_stage`) and `po25.rs`. The stock work per call is in AO1 §94 "LUT" ([R]):
- CPU fill of the 2704 B record at `rbp-0xAC0` (`06492830` Hex-Rays lines 177–706, `target/pseudoc/06/06492830.c`), published to class-3 slot `u16[O+39202]` when nonzero;
- layer textures `[L+0x88+0x80*j]` (j=0..15), fallback `[O+0x20]` at edge 33, with `[L+8]` also in the bind path when `t != 0`; texture slots `u16[O+39118+2*j]`; read access 131;
- T: write access 133 on `[T+8]`, bound via slot `O+39198`;
- dispatch `5×5×33` at `06493827` with the selected technique's first pass, `(u32[effect[397]+4*selector] >> 15) & 0x1FF`, effect `[O+98B0]` (`postfx_lut`).

Reflection (AO1, from `reflect_probe` on r380): CS949/50/51 have 4/8/16 sampled D3 plus a D3 write; CS952/53/54 have 5/9/16 D3 plus a D3 write; CS955–959 have buffers plus a D3 write and no sampled image; CS960 has a sampled D2, buffers and a D3 write.

## Change (worktree `G:/sv-wt/AS2-lutbake`, branch `w/AS2-lutbake` from `integ/live1`)
1. One shared native owner `native_post/lut_bake.rs` used by PO-16 row 94 and PO-25 rows 172a/b. Dedupe the two selector copies into it. It covers:
   - a bit-exact port of the 2704 B record fill from `06492830` lines 177–706, matched to the ELF where Hex-Rays is unclear (operand order, conversions);
   - resolution of the layer textures and T through the existing native registries by record identity (`startup_reader_chokes::resolve_binding`, texfamily, keyedtarget: whatever owns 3D images);
   - the compute dispatch via `compute.rs` `ComputeProgram` with the selected CS, through the post live env (`live_env.rs`).
2. A T or layer texture without a native owner is a named refusal listing every missing one with its record address. Use zword xrefs to name the creator of `[O+97F0..9840]` / `[L+9830]` / `[L+9848]`. If no native 3D image owner exists for T, stop and report the creator site instead of inventing one.
3. The raster fallback (T null) stays a named refusal.
4. Barriers through the shared tracker. A T written here and sampled by a later pass leaves it in the sampled layout via the tracker.
5. Tests: record fill against a fixture L (`t=0/1`, special entry), selector rule unchanged, refusal list.

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md` (CARGO_TARGET_DIR=G:/sv-target-workers, cargo check only, commit named files only, no stash, stop and report if this diagnosis is wrong); Vulkan per `.Vulkan-Encyclopedia` (3D storage image writes, `VK_IMAGE_USAGE_STORAGE_BIT`).

Verify (director): `cargo test --release -p skylinevice-arena-host --lib -- native_post`; boot: PO-16 row 94 records nine dispatches, or refuses naming a missing T owner.
