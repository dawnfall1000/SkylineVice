# binds-1 — static boundary coverage

20 callees, 39 edges. Native-action classifications: 8 existing-owner, 12 new-owner, no cpu-replay-only or skip-logonce. A native-action classification describes what to run **if admitted**, not an instruction to install every cut now. No full interior cut was established. Seven entries have partial interior patches (including one `ud2`, not an owner); 13 have none.

## Staging and reachability

- **Rotating rows:** the ELF RELA records identify the exact table cells for the small wrappers. `01208090`, `0120ACB0`, and `0249F9E0` redirect to `native_rotating_rows.rs`, which explicitly skips the renderer-touching callbacks. Those edges are not live merely because their bytes are stock. Several larger helpers also have other callers; the TSV does not infer a global dead-code proof from the rotating-row cut. `064595F0` is Type43 vslot 9, distinct from the skipped Type43 execution body `06459850`. MainView stock body is also not a valid reachability root.
- **Terrain:** stock `011F5060` reaches CPU side of `0354A0F0`. The staged P+C block redirect at `0354BC2E` calls `skylinevice_terrain_vt_pages_refused` then rejoins at `0354D2F4` on success; the page binder at `0354C631` is bypassed. Six older structured-buffer redirects are narrower and do not cut the F-slot/companion work. This classification does not claim that staged terrain rasterization works.
- **Decal:** root `03180380` is explicitly stock and has an unchanged direct call at `03185239` to `010D8140`. The chunk's tail-JMP wrapper is a separate edge; the same entry owner covers both.
- **Scheduled compute:** the `014A7D20` enqueue and downstream `024A0070 -> 024A0420 -> 003ECF30` are statically intact. `024A0070` is absent from the job table, so neither stock admission nor native skip can be inferred from that table alone.
- **Census split corrections:** `0648E8DB/F6/906` are in `0648E8D0`, not `0648E8A0`; `06491434` is in `06491310`, `06491471` in `06491460`, not padding at `06491304`. Input edge IDs are preserved verbatim in the TSV for joining. PE comparisons use ELF VA + `0x10000`; patch addresses are instruction starts, not first changed byte.

## Disjoint worker scopes

1. **Semantic binds / decal (ready for known stock route):** `prim/native_semantic_binds.rs` and a dedicated `installers/prim/attach_ps5_semantic_binds.py`. Start with `010D8140`: preserve the nonzero semantic gate, translate backing through `bind_backing`, retain the DIL+registry-range access declaration and native lifetime, and keep both existing call paths. Stage the other seven BN-A adapters only where admitted. No shadow console context.
2. **VT pages:** `sched/native_terrain_vt.rs` and `installers/sched/attach_ps5_terrain_vt_cut.py`. Replace the existing P+C refusal only with a real S7 page-render owner; reuse the CPU block layout, not the legacy TLS bind body. This is a dependency on page residency/render and copy completion, not a stand-alone entry-hook task.
3. **Rotating phase recipes:** `sched/native_phase_binders.rs` (new). Build BN-B recipes from the title roots and stock selectors, invoked by the rotating-row owner only where consumers need them. Keep shared registration/export edits with the integrator. Do not patch unused stock callbacks as a substitute for wiring the recipes.
4. **Camera rows:** `sched/native_camera_rows.rs` (new) owns `0093C190`/`0093F120` publication and the meshlet semantic payloads; keep distinct from the **scheduled camera** `sched/native_scheduled_camera.rs` (new), whose 128 B and 480 B blocks follow the scheduled batch producer. Neither is ready to cut from name similarity alone.

## Static facts still needed

- Prove paths to Type43 vslot 9, address-taken decal wrapper, and direct non-table callers (`02080EC0`, `001236D0`, `028AC9A0`): resolve the relevant vtable/callback loads and dominating staged routes; the job table alone cannot close them.
- Resolve the `014A7D20` queue-record type and drain dispatch/default branch against the installed dispatcher before classifying scheduled-camera admission.
- Close complex transitive CPU stores: trace callees of `00926570`, `009296F0`, `0092B890`, `0092C0E0`, and `00931B10`, identify stock consumers of wrapper/interface registries, and prove any required mirror from those reads. Direct visible stores in the TSV are not a transitive proof.
- For `0093C190` enumerate the earlier constant-pool indexed stores and their branch predicates; for `0093F120` prove the consumer of the +2040 tessellation selector before translating the console descriptor index. For `003ECF30`, close the addresses and consumers of all vector store destinations by register def-use.
- Resolve each admitted composite leaf's native view/storage identity and publication order (not a copied console record). Existing BN-A/BN-C building blocks do not by themselves establish complete BN-B coverage.

Read-only: no code or database edits, build, tests, or boot.
