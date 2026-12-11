# Serialized FXDB profile service — parent integration recipe

Implementation task `t_6308c669`, prerequisite into `t_b41a619e`. Runtime base is exact `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`; source diagnosis is `1da32d59cb0568dfc97aeed306f6173daad4a7b8:docs/engine/native-world-list-contract/profile-closure.md` and `continued-hook-plan.tsv`. Research snapshot was read, not merged into this implementation commit. All numeric VAs below are original retail ELF evidence, NOT portable runtime constants.

## Delivered and deliberately not installed

- `crates/skylinevice-arena-host/src/sched/native_world_profiles.rs`: dependency-free service, real mutex, sole mutable original count/rows, SysV original-body gateway, exact first-key/append return checking and bounds, ordered bootstrap, per-effect immutable admissions, generation-aware shutdown.
- Adjacent `native_world_profiles_tests.rs`: CPU-only fixtures, including a real raw-memory/SysV callback fixture. Its callback models the registry and does not prove execution of the retail algorithm's other 19 columns.
- `tools/title-startup/fixtures/profile_registry/Cargo.toml` and lockfile: private isolated compilation harness; no host lib/mod/installer edits, no SDL/Vulkan dependencies.

The actual table remains the title's table. The service computes ONLY column0's key for preflight; it does not reimplement or cache the 20-column mutable registry. Hits still call the original gateway, including at capacity. An overflow miss returns `CapacityMiss` without calling it. Gateway result/publication violations fault future registry operations; previously admitted immutable data is unaffected until actual lifetime deactivation. There is no substituted profile ID.

## Single-hook installation requirements (parent-owned)

1. Resolve named `LookupOrRegisterRetailTechniqueGroup` (original VA `00329E30`), `g_RetailTechniqueGroupCount` (`0E3F2080`), and `g_RetailTechniqueGroupRows` (`0E3F2090`) against the selected eboot. Original ELF SHA-256: `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. Check byte/version identity using the existing symbol/version machinery; do not carry these VAs into a different version.
2. Verify and relocate the complete 10-byte window `55 41 57 41 56 41 55 41 54 53`. Build ONE callable SysV trampoline which **replays those pushes**, then jumps to original entry+10. `OriginalGateway = unsafe extern "sysv64" fn(u32)->u32`. Neither the patched entry nor naked entry+10 satisfies this ABI. Preserve callee-saved registers, stack alignment and the original RIP-relative table references. The gateway must not escape to any other caller.
3. In a quiescent installation epoch, create one process/installation-owned `static PROFILES: ProfileRegistry = ProfileRegistry::new()`. Use `ForeignRegistry::new(NonNull<u32>, NonNull<[u32;20]>, gateway)` and `PROFILES.install(ImageIdentity{base,generation}, memory)`. All raw cells must remain mapped until successful `deactivate`; generation is a strictly increasing owner-assigned lifetime number, never a pointer hash/frame counter.
4. Redirect the primitive ENTRY once to the parent's SysV bridge. On success return `u32::from(id.0)` in EAX. On error take the named native failure path which does not return a fabricated ID or execute stock append. Audit the 207 calls + one tail jump and any staged aliases/bypasses; do NOT patch individual callers. No guest slot6, renderer TLS/context, mixed renderer-body continuation, or console device body is used.
5. On the existing native device-success path replacing `0854399C -> 08517CA0`, call `PROFILES.bootstrap(image_identity)` BEFORE allowing mode0. It holds the same mutex for seeds `F3136C1C,74CE311E,FD37C39E,BA24D58E` in order and requires IDs0,1,2,3. Later `draw` repeats seed `FD37C39E` and returns2. First bootstrap requires an empty table; it will not silently renumber a prepopulated native path. Native dynamic profile scopes call `PROFILES.intern(image_identity, unfinished_seed)` at their original logical call position.
6. Shutdown excludes guest/raw access first, then calls `PROFILES.deactivate(exact_image_identity)`, then unmaps/resets. Deactivate waits on the actual service mutex and invalidates outstanding transfers; it recovers lock poison solely for cleanup. Install cannot replace an active lifetime. A failed/mismatched deactivate does NOT authorize unmap. Immutable copies are not leases for image memory, source effects, shader programs or world resources.

The mutex is the foreign-memory proof only after **all** accesses are covered/excluded. Volatile loads are for foreign cells, not synchronization. There is no acquire-fence/count-double-read argument. Native serialized order is chosen; no stock thread interleaving is claimed recovered.

## Concrete admission ABI for the source/effect owner

```rust
EffectSource {
    image: ImageIdentity { base: usize, generation: u64 },
    catalogue: u64,       // actual catalogue publication identity
    member: u64,          // actual mounted archive/member identity
    source_ordinal: u32,  // ordered source effect ordinal, not shader ordinal
}
PROFILES.admit_effect(source) -> ProfileAdmission
// No Result to propagate out of unrelated effect publication:
ProfileAdmission::Available(AdmittedPrefix)
ProfileAdmission::Unavailable { source, reason: ProfileError }
admission.require(exact_source) -> Result<&AdmittedPrefix, ProfileError>
admission.rows(exact_source) -> Result<&[[u32; 20]], ProfileError>
admission.selector(exact_source, ProfileId(u8), column, ordered_hashes) -> Result<u8, ProfileError>
```

Only `ProfileAdmission` exposes row/selector reads to other modules, forcing an exact source/lifecycle check. `AdmittedPrefix` has no externally usable raw-row accessor. Valid rows beyond the committed count through154 select `FF`, not unavailable. First equal technique ordinal wins; empty names/techniques give FF. The helper deliberately diagnoses an ordinal >=255 instead of silently truncating stock's low byte; the parent must retain its source representability policy and cannot call this a proof that such malformed/unsupported source is equivalent. Suffix rewriting, ordered hash materialization, pass counts, FXDB readiness, same-column fallback and material identity remain with the existing selector owner. Do not copy unnormalized raw names into this helper.

The returned copy retains an immutable `Arc<[ProfileRow]>` plus an invalidation token. No mutex guard escapes. A rows reference already acquired is historical immutable data; lifecycle checks are not a resource lease and do not promise a freeze through unrelated work. Existing readiness/source resource lifetimes remain independently required.

## Exact parent insertion recipe (reserved files NOT edited here)

### 1. Add metadata on the EXISTING source effect, avoiding a host→effects→host cycle

`sv-effects` cannot import a host module. Extend existing `startup_effect_db::Effect` with:

```rust
pub profile_admission: Option<std::sync::Arc<dyn std::any::Any + Send + Sync>>,
```

Initialize to `None` in the raw parser's `Effect` constructor. This is immutable metadata on the existing source object, not another registry/catalogue. A host load callback stores an `Arc<ProfileAdmission>` erased to that slot. It can later be recovered with `downcast_ref::<ProfileAdmission>()`. Do not add a name/address-keyed parallel map. If making a typed shared metadata contract instead, hoist only the immutable payload types into a lower shared crate and keep the service/mutable owner here; do not instantiate the service twice.

Extend the existing shared decoder entry plumbing with a load-producer callback, e.g. `FnMut(u32, &mut Effect, &[u8])`, threaded from both mode wrappers to the stream loop. Keep existing decoder callers with an explicit no-admission path for offline decoding; production installed mounts require the callback.

At `7cefa165:crates/sv-effects/src/startup_effect_db.rs:568..575`, change `let effect` to `let mut effect`; after duplicate/reserved key validation and BEFORE `effects.push(effect)`, materialize that effect's ordered names/CPU pass inputs and call the callback with `u32::try_from(effects.len())`. In the host callback:

```rust
// producer has already materialized/validated this effect's ordered CPU input;
// no I/O, shader lowering or archive lock is held inside admit_effect.
let source = EffectSource { image, catalogue, member, source_ordinal: ordinal };
effect.profile_admission = Some(Arc::new(PROFILES.admit_effect(source)));
```

Do NOT call admission once per whole catalog, after constructing readiness, or at first retain. The current raw parser retains spans, not a fully lowered material; merely inserting a sample without completing ordered CPU materialization is not closure of the original `0851FCD6` event. The load callback is the concrete producer seam where the parent supplies that operation order. Release between effects; never hold a mount-wide profile lock. A later per-effect event can see registrations the first does not.

### 2. Mode0 mount: release the archive lock across decode/materialization

At `startup_output.rs:1375..1429`, the current function holds `ARCHIVE_STARTUP` while copying and decoding. Extract/validate the existing mounted receipt, copy the returned input, capture actual image/catalogue/member identities and archive publication identity, then **drop the archive guard before decoding/callbacks**. Invoke the callback-enabled `decode_mode_zero`; afterward reacquire the archive lock, verify the same publication and absence of another published catalog, and assign `composition.catalog`. No registry lock can overlap the reacquired publication.

At `startup_output.rs:1446..1555`, eager readiness must retain the SAME source `Arc<EffectCatalog>` carrying the admissions. Do not resample while `prepare_effect_semantics`, `EffectReadiness::build`, menu provider registration, or `composition.effects` publication runs. Existing shader/provider work is outside the profile lock. Parent must move any long work outside its archive lock according to its established ownership contract; this service does not justify new lock nesting.

### 3. Mode1 mount: admission during source parse, before owner/readiness publication

At `abi/startup_full_effect_mount.rs:178..204`, the initial seed archive lock is already released before `catalog::read_and_decode`. Thread the production callback and exact full-catalog/member identity into that read/decode path. Admission occurs at each source effect event, not at `FullEffectCatalog::prepare(:207)` or the later optional `ambient_map`/weathering readiness builds (:220..230). `composition.full_effects = ...` at :260 publishes the catalog with its already immutable metadata.

### 4. Lazy transfer and row180 consumer

`sv-effects/src/startup_full_effects.rs:127..139`: preserve the existing init-hit branch returning the ORIGINAL init readiness Arc. The full lazy build must retain the full catalog and record each readiness entry's **source_effect_ordinal** from its original enumeration. Resolve metadata through that source record, not a later name-only lookup. Cloning the source `Arc<ProfileAdmission>` is transfer, not a new admit operation.

Exclusive row180 owner `t_98395d52` extends its existing `Tables` at `startup_row180_passtables.rs:74..83,175..204,482..536,660..695`. Bind the exact source identity + admission to the exact readiness Arc and title effect publication/address; reject reuse of an old transfer with another generation/catalog/member/ordinal or readiness identity. Convert service IDs to existing `world_select::ProfileId` without renumbering. Feed `admission.rows(exact_source)?` to that owner's immutable selector constructor (or use checked selector helper). Missing/downcast-unavailable metadata is a local unavailable selector input; it must not prevent unrelated source effects from being published. Selection still refuses when that particular unavailable input is actually required. Never call `ProfileKeys::capture` on live foreign cells as a fallback.

## Retained readers and cold loader — installer gates, not omitted work

Migrate/cover/exclude these exact known readers before claiming the unsafe installation contract:

- `sched/startup_row180_rope.rs:215..235`
- `sched/startup_row180_p5_shadowzcm.rs:230..242`
- `sched/startup_map_warmup_selection.rs:60..103`
- `post/startup_decoration_configs.rs:261..277`
- staged aliases and the original deserializer count/rows references `0851FCD6/0851FD01`.

If the original consumer reads a materialized effect selector, consume that effect's admitted value, not a live rejoin. If a truly live numeric registry read is required, add a narrowly typed method on this same service under its mutex; never expose raw pointers or a callback holding the lock across arbitrary consumer work.

Residual cold path `03948FC0 -> 03949206 -> 0851E320 -> 0851E830` is NOT covered by the mounted callbacks or a lazy named hit. Parent must either own the complete cold source materializer, admitting before publication, or prove that cold branch excluded for the installed scope. Until then this is an **explicit installer gate**. Do not fall through to console materialization to acquire selector bytes. The service is delivered; whole-chain installation acceptance remains false until this and the bypass audit close.

## Verification receipt and commands for integrator

Executed in this private worktree only, using `rustc 1.98.1 (48a229cea 2026-09-01)`:

```bash
rustfmt --edition 2021 crates/skylinevice-arena-host/src/sched/native_world_profiles{,_tests}.rs
CARGO_TARGET_DIR="$HERMES_KANBAN_WORKSPACE/target/profile-registry-check" RUSTFLAGS='-D warnings' cargo check --manifest-path tools/title-startup/fixtures/profile_registry/Cargo.toml --all-targets
CARGO_TARGET_DIR="$HERMES_KANBAN_WORKSPACE/target/profile-registry-check" RUSTFLAGS='-D warnings' cargo build --manifest-path tools/title-startup/fixtures/profile_registry/Cargo.toml --all-targets
```

Both check and build completed successfully (including compilation of all 13 authored test functions). After the review fixes, both commands were rerun with `CARGO_INCREMENTAL=0` and finished in 0.11s and 0.41s respectively, without warnings. Windows incremental cache had emitted a hard-link/copy fallback warning on one earlier check; no Rust code diagnostics. No test binaries, title, boot, GPU or window fixture were executed. Independent read-only Reviewer-Claude identified a safe-callable backend boundary and lifecycle edge cases; the backend trait was sealed, gateway faults separated from image retirement, post-gateway count checked as publication failure, opaque prefix reads moved behind checked admission, and poisoned cleanup hardened. Focused regression source covers these changes too.

Integrator-only commands, NOT executed by this worker:

```bash
CARGO_TARGET_DIR=target/profile-registry-check cargo test --manifest-path tools/title-startup/fixtures/profile_registry/Cargo.toml -- --nocapture
# After parent mod/mount/row180/installer wiring: compile/run the host-filtered
# native_world_profiles tests in its approved cache; then actual installation
# byte/bypass audit, cold-route gate, bootstrap/load-event receipts and downstream
# whole-chain acceptance. A standalone harness cannot prove module wiring.
```
