//! Census pins moved out of sv-prim by the r72 main merge: they join a
//! primitive owner's tables (sv-prim) with arena-side owners (row-180 next2
//! extra keyed callers, G5 cut sites, keyedextra, shared grid roots), which
//! sv-prim cannot name. Bodies are unchanged from integ/r62-menu.
#![cfg(test)]

// ---- w2-19 ------------------------------------------------------------------------------
// Wave-2 package w2-19 (target/census/wave2/pkg-w2-19.tsv): boundary rows that an existing,
// caller-agnostic primitive owner already serves, pinned with the owner that serves them. No
// runtime change: every row below goes through the generic path of its primitive (no return
// admission was added). Rows that stay open (Mosaic draw 062B0FD0 interior, deferred-frame sRGB
// override at 0386AE66, the 084E4DA0 teardown tail and the live-context arm of RetailFadeDraw)
// are deliberately NOT listed here; see target/wk-r62-w2-19/handoff.md. ELF VAs throughout.
#[cfg(test)]
mod w2_19_served {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Owner {
        /// reader_draws DRAW-AUTO entry cut (0006E830): pointer-identity classification only.
        DrawAutoEntry,
        /// command_span rollover entry (011F7180): authenticated live TLS ctx, caller only logged.
        RolloverEntry,
        /// keyedextra INTERN entry (08514DC0): every caller recorded in the combination registry.
        InternRegistry,
        /// G2 C21 native D32S8 root at 0386A55C, then texfamily 01BCA490 (not denied) takes the
        /// stock tag-2 queue arm (0E3D1F08); row-252 F08 lowers mode 2 / 0x14 as the stencil plane.
        G2DepthSampledQueue,
        /// G5 C20 cut at 0386A676 inside the 0386A650 wrapper, admitted by outer return 0386ABEA.
        G5C20Wrapper,
        /// Deferred-frame bank (0386B19A) prebound root + textureview STOCK queue arm (0E3D1F10)
        /// lowered by row-252 to the prebound storage view.
        DeferredFrameQueue,
        /// prim_misc structured-factory cut 014C9BB4 (caller-agnostic, seeded source record).
        StructuredFactoryCut,
        /// textureview entry -> texfamily `texture_view_of_native` on a native immediate backing.
        TextureViewNative,
        /// Keyed 01BC6540 root (stock transient node) -> textureview STOCK queue arm (0E3D1F10)
        /// -> row-252 placement drain.
        TextureViewQueue,
        /// rawview_pool placement cut 01357E72 inside 01357CF0 (caller-agnostic).
        RawviewPlaceCut,
        /// texfamily retire cut at the 002F2630 shared backing destructor entry (all routes).
        BackingRetireEntry,
    }
    use Owner::*;

    /// (call site, return word, sink, owner). Sorted by site.
    static SERVED: std::sync::LazyLock<Vec<(u32, u32, u32, Owner)>> =
    std::sync::LazyLock::new(|| vec![
        (0x01A1_F407, 0x01A1_F40C, (sv_core::sym!("RendererDrawAuto") as _), DrawAutoEntry),
        (0x01A1_F47A, 0x01A1_F47F, (sv_core::sym!("RolloverRendererCommandContext") as _), RolloverEntry),
        ((sv_core::sym!("reintern_ordinary_clear_stage_pair") as _), 0x0363_D860, (sv_core::sym!("InternShaderStageCombination") as _), InternRegistry),
        ((sv_core::sym!("reintern_multi4_clear_stage_pair") as _), 0x0363_D9A9, (sv_core::sym!("InternShaderStageCombination") as _), InternRegistry),
        (0x0386_A5A8, 0x0386_A5AD, (sv_core::sym!("PrimTexfamilyEntriesSite3") as _), G2DepthSampledQueue),
        ((sv_core::sym!("Row180PhG5AnchorsAnchor347") as _), 0x0386_ABEA, (sv_core::sym!("Row180PhG5AnchorsAnchor330") as _), G5C20Wrapper),
        ((sv_core::sym!("construct_motion_field_companion_view") as _), 0x0386_B0AB, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as _), DeferredFrameQueue),
        ((sv_core::sym!("PostgroupSitesSitesBySinkSite42") as _), 0x0395_0AD0, (sv_core::sym!("CreateRetailStructuredBufferWithEmbeddedView") as _), StructuredFactoryCut),
        (0x041E_A77D, 0x041E_A782, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as _), TextureViewNative),
        (0x041E_A84B, 0x041E_A850, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as _), TextureViewNative),
        (0x041E_A90C, 0x041E_A911, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as _), TextureViewNative),
        (0x041E_AA1A, 0x041E_AA1F, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as _), TextureViewNative),
        (0x041E_AB38, 0x041E_AB3D, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as _), TextureViewNative),
        (0x041E_AC09, 0x041E_AC0E, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as _), TextureViewQueue),
        (0x041E_ACA9, 0x041E_ACAE, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as _), TextureViewQueue),
        (0x041E_AD49, 0x041E_AD4E, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as _), TextureViewQueue),
        (0x041E_B121, 0x041E_B126, (sv_core::sym!("ConstructTextureViewOfExistingBacking") as _), TextureViewNative),
        // 062B0FD0 (Mosaic draw): primitive owners are caller-agnostic, but the enclosing entry
        // is the row-179 Mosaic guard; with the native Mosaic owner active it traps first.
        (0x062B_126E, 0x062B_1273, (sv_core::sym!("RendererDrawAuto") as _), DrawAutoEntry),
        (0x062B_1532, 0x062B_1537, (sv_core::sym!("RolloverRendererCommandContext") as _), RolloverEntry),
        ((sv_core::sym!("RawviewPoolAnchorsAnchor69") as _), 0x084E_329C, (sv_core::sym!("RawviewPoolBodiesSite80") as _), RawviewPlaceCut),
        (0x084E_515B, 0x084E_5160, (sv_core::sym!("PrimTexfamilyRetiresSite41") as _), BackingRetireEntry),
        (0x084E_51CC, 0x084E_51D1, (sv_core::sym!("PrimTexfamilyRetiresSite41") as _), BackingRetireEntry),
        (0x084E_5492, 0x084E_5497, (sv_core::sym!("PrimTexfamilyRetiresSite41") as _), BackingRetireEntry),
        (0x08C1_0D8A, 0x08C1_0D8F, (sv_core::sym!("RolloverRendererCommandContext") as _), RolloverEntry),
    ]);

    const IMAGE: usize = 0x1_0000_0000;
    const PE: usize = 0x10000;

    #[test]
    fn w2_19_rows_are_unique_direct_calls() {
        assert_eq!(SERVED.len(), 24, "w2-19: 24 served of 32 package rows");
        assert!(SERVED.windows(2).all(|w| w[0].0 < w[1].0), "sorted and unique by site");
        for &(site, ret, sink, _) in SERVED.iter() {
            assert_eq!(ret, site + 5, "{site:08X}: direct E8 call");
            assert_ne!(sink, 0);
        }
    }

    #[test]
    fn w2_19_texfamily_rows_are_not_denied() {
        // 01BCA490 / 01BC9780-over-native rows reach the texfamily primitive only if their
        // return word is outside EXISTING_ARM_RETURNS (the per-callsite arm deny list).
        for &(site, ret, _, owner) in SERVED.iter() {
            if matches!(owner, G2DepthSampledQueue | TextureViewNative) {
                assert!(
                    crate::startup_prim_texfamily::return_admitted(IMAGE, IMAGE + PE + ret as usize),
                    "{site:08X}: return {ret:08X} is denied by an existing texfamily arm"
                );
            }
        }
    }

    #[test]
    fn w2_19_fixed_owner_cuts_are_installed_by_their_modules() {
        // G5 C20: the wrapper cut that serves 0386ABE5 through its outer return 0386ABEA.
        assert!(crate::startup_row180_ph_g5::cut_sites().contains(&(sv_core::sym!("CallKeyedTextureFromDepthWrapper") as _)));
        // keyedextra intern entry is the sink itself and is not return-gated.
        assert_eq!(crate::startup_prim_keyedextra::INTERN_ENTRY, (sv_core::sym!("InternShaderStageCombination") as u32));
        assert!(SERVED
            .iter()
            .filter(|row| row.3 == InternRegistry)
            .all(|row| crate::startup_prim_keyedextra::SAMPLED_RETURNS.binary_search(&row.1).is_err()));
    }
}

// ---------------------------------------------------------------- w2-07 census pin (r62 wave 2)
// Package w2-07 (C08 SR/denoising builder `063263F0`, root `064D2A90 > 06325480`): its keyed
// producers are admitted here, so the 12 raw views (`0135DB40`, `RDI = 0386BC10` result) resolve
// through this owner's buffer registry (raw-view `resolve_root` -> `Deferred { materialized: false }`
// -> `STATUS_LATE` -> `publish`), and the two `0386A690` wrappers' `[+8]` backings carry native
// storage for their `01BC9780` views (stock `0E3D1F10` queue -> row-252 drain). Every key is a
// non-zero pass interval: stack stores `06326C67..06326D7C` (slots `+0/+8/+10h` of `[rbx+100h..200h]`)
// and the immediates `4B004B` (`063292F4`), so no call takes the key-0 `025D58D0` arm. No code change.
#[cfg(test)]
mod w2_07_census {
    use sv_prim::startup_prim_keyedtarget::{
        BUFFER_ENTRY, PE, TEXTURE_ENTRY, TEXTURE_RETURNS, admitted_caller, formats_shim,
    };

    /// (raw-view return word = site + 5, `0386BC10` return word, engine format).
    const BUFFERS: &[(u32, u32, u8)] = &[
        (0x0632_6FAC, 0x0632_6F6D, 0x2A), (0x0632_75A5, 0x0632_7563, 0x2A), (0x0632_771B, 0x0632_76E2, 0x2A),
        (0x0632_7797, 0x0632_775C, 0x39), (0x0632_7810, 0x0632_77D3, 0x39), (0x0632_8A51, 0x0632_8A18, 0x2A),
        (0x0632_8AC7, 0x0632_8A8D, 0x2A), (0x0632_8B29, 0x0632_8AF9, 0x2A), (0x0632_8B8B, 0x0632_8B5B, 0x2A),
        (0x0632_8BED, 0x0632_8BBD, 0x2A), (0x0632_8C79, 0x0632_8C39, 0x2A), (0x0632_9323, 0x0632_92F9, 0x2A),
    ];
    /// `0386A690` return words (view sites `06326F0A`, `063273E0`), both format 0x1A.
    const TEXTURES: &[u32] = &[0x0632_6E9A, 0x0632_7370];
    /// Engine formats of the keyed `01BC6540` roots published by `root_publish_bridge`
    /// (`0632702D` 22, `0632714A` 2A, `06327252` 29, `0632749F` 2A, `06327623` 39, `06328210` 0A,
    /// `06328952` 29, `06328ECF` 2A, `0632901B` 31) and of the `0386A690` textures (1A).
    const KEYED_TEXTURE_FORMATS: &[u8] = &[0x0A, 0x1A, 0x22, 0x29, 0x2A, 0x31, 0x39];

    #[test]
    fn w2_07_keyed_producers_are_admitted() {
        let image = 0x1_0000_0000usize;
        let extra = crate::startup_output::startup_row180_next2::extra_keyed_caller;
        for &(view_ret, ret, fmt) in BUFFERS {
            assert!(view_ret > ret && matches!(fmt, 0x2A | 0x39));
            assert_eq!(unsafe { admitted_caller(image, BUFFER_ENTRY, image + PE + ret as usize, 0, extra) }, Some(ret));
        }
        for &ret in TEXTURES {
            assert_eq!(unsafe { admitted_caller(image, TEXTURE_ENTRY, image + PE + ret as usize, 0, extra) }, Some(ret));
        }
        // 06327370 is in the base table; 06326E9A only through the row-180 next2 extra hook.
        assert!(TEXTURE_RETURNS.binary_search(&0x0632_7370).is_ok());
        assert!(TEXTURE_RETURNS.binary_search(&0x0632_6E9A).is_err());
        for &fmt in KEYED_TEXTURE_FORMATS {
            assert!(formats_shim::engine_format_to_vk(fmt, 0).is_some(), "format {fmt:#x}");
        }
        assert_eq!(BUFFERS.len(), 12);
    }
}

// ---- w2-09: wave-2 census pin (served by identity, no arm) ----
// `0386C1F0` WaterGridRoots views every root it builds through `0135DB40` right after the root call:
// * returns `0x0386_C96E` / `0x0386_CD22` / `0x0386_CDCA` / `0x0386_CE28` / `0x0386_CE80` view the `025D58D0`
//   roots admitted in `startup_prim_grid_roots::ADMITTED_CALLS` (`0386C94A`, `CCF0`, `CDA6`, `CE04`, `CE5C`):
//   the typed-grid entry arm / `resolve_root` serve them;
// * return `0x0386_C916` views the `0386BC10` keyed transient buffer of `0386C8DF` (return `0386C8E4` in
//   `keyedtarget::BUFFER_RETURNS`, pinned there): `keyed_buffer_root` resolves it, the deferred arm is
//   `STATUS_LATE` and publishes after the stock `0E3D1F10` queue.
// * `0135E1A1` (return word `0x0135_E1A8`, inside `0135E150`: legacy buffer pool `0E3BEC80` pop) was reached
//   through `0852FE10 -> 0853093B`. That call lies inside `0852FEF2..08530BC3`, which the row-252 placement cut
//   replaces as a whole (`skylinevice_place_transient_slot`: 1 resumes at `08530BC3`, else UD2), so the drain
//   never calls stock `0135E150`. Its other callers are `0135DC79` (the immediate thunk, stock only for roots no
//   native owner resolves) and `0135E0BD` (stock-materialized deferred arm; a native root there is a stop).
#[cfg(test)]
mod w2_09_census {
    /// (view return, root-producer return).
    const GRID_VIEWS: [(u32, u32); 5] = [
        (0x0386_C96E, 0x0386_C94A),
        (0x0386_CD22, 0x0386_CCF0),
        (0x0386_CDCA, 0x0386_CDA6),
        (0x0386_CE28, 0x0386_CE04),
        (0x0386_CE80, 0x0386_CE5C),
    ];

    #[test]
    fn w2_09_water_raw_views_follow_admitted_roots() {
        for (view, root) in GRID_VIEWS {
            assert!(crate::startup_prim_grid_roots::ADMITTED_CALLS.contains(&root), "{view:08X}");
            assert!(view > root && view - root < 0x40, "{view:08X} is not the view of {root:08X}");
        }
    }
}
