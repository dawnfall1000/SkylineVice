# Brief F2: alpha caster pairs derived from the program, not a per-effect table

## Diagnosis

Boot live1c: slice 2 list 10 method 0638A010, `standard_vehicle_2lyr_cutout pass=90` (effect ordinal 708; mesh 0-5264, pixel 1-4246; mesh geometry ready) refuses with `unknown alpha pair` (`prim/native_geometry/caster_alpha.rs:93`). The log shows the pixel layout: binding 3 `USER[0]{0x10}+0x0[]` RuntimeSampledImageArray (32-byte entries, D2), binding 4 sampler `USER[0]{0x0}+0x430`, binding 5 RuntimeSampledImageCount, plus A[150]/A[283]/A[284] blocks. That is the same structure the existing table entries serve (image bank + count at `first..first+2`, the fixed +430h sampler, one private scalar with id 1 whose first dword is the T32 heap index). `caster_alpha::verify` admits only nine hard-coded (effect, pass, mesh hash, pixel hash, scalar) rows, so every new alpha effect in the world stops here; this is the recurring per-instance class.

## Change

Replace the table in `verify`/`prepare` with structural derivation, keeping every check that protects correctness:

1. Scalar window: take `linked_scalar_window(&linked.user)`; require width 2 and `user.block_owner(2) == Some(0)` (as today), and use its start as `scalar` instead of the table value.
2. Image bank: find the pixel binding whose reflected owner is `RuntimeSampledImageArray { dim: D2 }` and its `RuntimeSampledImageCount { array_binding }`; `first` = the array's local binding. Remove the `("standard", 35) => 4`, `("grass_batch_wind", 9) => 2` special cases (they must fall out of the reflection; add tests that reproduce 4 and 2 from those programs' reflections if fixtures exist, otherwise assert in the hand-off that the derivation yields them).
3. Sampler: keep the `[(_, 67, false)]` (+430h) claim requirement.
4. Private scalar: keep `private_record` (exactly one `PendingScalar` id 1).
5. Program identity: drop the hash allow-list; keep `entry.ordinal`/`pass.ordinal`/link equality. Log once per (effect, pass, mesh, pixel, hashes) admitted so new pairs are visible.
6. Anything that does not match this structure (no D2 array, more than one array, different sampler claim, scalar window not 2 wide, no id-1 scalar) refuses by name with the reason; never a generic "unknown".

Before coding, confirm PS4246 has this structure from the boot line above (it does: bindings 3/4/5) and that no table entry depended on a value the structure does not supply. If an existing entry would derive differently from its table value, stop and report which.

Worktree: `git -C D:/SkylineVice worktree add G:/sv-wt/F2-alpha -b w/F2-alpha integ/live1`. Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`.

Verify: `cargo test --release -p skylinevice-arena-host --lib -- caster_alpha depth_lists` plus tests for the derivation and each named refusal.
