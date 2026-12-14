# Brief X: MV-16 inputs (director decisions on contracts Q and R)

Contracts: `Q-reveal-bindings.md`, `R-classifier-light-inputs.md`, `N-mv16-reveal.md`. Base `integ/live1`. Three Senior workers, disjoint files. The P2 wiring (CS123..CS130 at row 99) follows once these land.

## Decisions

- **Scene input admission** (`cascade_record.rs:1385-1399`): widen `SceneImage` / `SceneBuffer` admission from CS121/122 to the reveal stages CS137..154 and classifier CS123..130 under the same rule (sampled/read-only scene inputs admitted only when the image tracker already holds contents for every bound cell; never discarded). This is a policy change, approved.
- **No-owner inputs** (`64CDCF0B` TXD asset texture `0x7888071B`; `B2D1C3BC`, `124C2194`, `598EAD6B` ped-skin/hair rings and geometry free-list): TXD textures resolve through the existing native texture owners by the engine texture record (as other material textures do); the three ring/free-list ids: read the id words live; when 0 the stage does not reference them (log once); when nonzero and no native owner, refuse that stage by name.
- **0643AA30**: call the stock function from the native path (it is CPU-only on the raster arm; verify by bytes that no renderer-context access is on the taken path; the ray arm `owner[0x124]==1` is refused by name).
- **Open boot-log items** in Q/R: add the log-once lines the contracts list (selector, `owner[0x124]`, `owner+0x108`, one 80-byte `BE770E0` record, CS280 site, `AAB0CCB1` view type).

## X1 (Senior): light inputs for CS124 — `post/native_lighting/{light_live.rs, record_n1.rs}` + the CS124 pipeline builder

R §(a) and §(d): the `classifier` flag through `NativeStep::TiledFrame`, the `cascadeshadows_classify` reader in `consumer_manifest` before the numeric upload, `ClassifierN1::upload` before `ring.flush()`, `LiveLighting::classifier(key)` accessor, `record_n1.rs:63` `contains(COMPUTE_SHADER)` fix, lazy CS124 `SelectedPipeline` cached per unique-texture count. Worktree `G:/sv-wt/X1-lights` (`w/X1-lights`).

## X2 (Senior): CS123 light arrays and 0643AA30 — new `post/native_lighting/classifier_lights.rs`

R §(b) bit-exact port of `0643B3A0` (7DB0A16B 24 B/light, 8360B569 one u32 mask/light, `owner+0x100 = 2n`), R §(c) 0643AA30 stock call (decision above). Expose `fn light_arrays(title, image, owner, aux) -> Result<ClassifierLights>` and `fn prepare_row88(...)`. Worktree `G:/sv-wt/X2-classlights` (`w/X2-classlights`).

## X3 (Senior): reveal bindings, scene13 and A4A0 receipts — `cascade_reveal_live.rs`, `cascade_record.rs` (admission only), the CS280 owner in `sched/native_mainview/depth_processing.rs`

Q: extend `ROLES` with all 34 semantics mapped to the owners Q names (G-buffers 0..3 and Motion1 via `BindIndexedFrameTexture 0092A540` owners, `cascade_live::depth()`, the listed existing owners, cascade-bank images), the admission widening, and the live CS280 receipt for scene13 `BC56297B`/`0CDE1598` and A4A0 `F807710A` (one CS280 owner produces both; resolve which of `0315FDA9` / `03160092` is CS280 from the bytes and the selected technique's pass records, and state it). Worktree `G:/sv-wt/X3-reveal` (`w/X3-reveal`).

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`; Vulkan per `.Vulkan-Encyclopedia`; read the real `cargo check --release -p skylinevice-arena-host --tests` exit code; touch `crates/*/src/lib.rs` first (shared target collisions).
