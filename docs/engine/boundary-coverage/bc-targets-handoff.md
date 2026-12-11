# bc-targets W1 handoff

Base: `11f6beb19bb13d8b9397e976859f7cf88149ce74` (`integ/r267`).
Private branch/worktree: `k/t_e8cfeccb`, `D:/SkylineVice-wt/t_e8cfeccb`.

## Installed owner

Four byte-checked primitive entry cuts, after the existing UI-composite installer:

| ELF entry | Native export | Census edges |
|---|---|---:|
| `011EBD40` | `skylinevice_select_render_phase_color_targets` | 18 |
| `011EB9D0` | `skylinevice_select_render_phase_depth_target` | 17 |
| `0648E6C0` | `skylinevice_push_renderer_state_stack` | 3 |
| `011DA9C0` | `skylinevice_pop_renderer_state_stack` | 2 |

Total: 40 census edges, including the supplied 27 reached-uncovered edges. This is entry coverage,
not a claim that the enclosing callbacks or their other renderer callees are complete.

`renderer_context.rs` reexports the shared owner from `renderer_target_state.rs`. Both entry exports
and the retained UI call-site arms use its single host-TLS lane state. It preserves sparse color
slots, trims trailing nulls before enforcing the native eight-slot capacity, keeps depth flags,
tracks title epoch/optional recording generation, and snapshots/restores the selected target state
and dirty marker. Selection changes, not repeated reset flags, drive viewport recalculation.
Metrics preserve the stock clamped stored dimensions versus raw shifted height used by reciprocal
and viewport calculations. UI arms retain their existing identity-only bind path without additional
resource reads; existing UI recorders continue owning their attachment/viewport leases.

Entry exports read the CPU view/resource prefix only. Selection does not acquire or transfer GPU
ownership. Prepare/draw must still resolve the current backing generation and retain resource leases;
this card does not implement prepare, clear, raster or dispatch emission.

## Director correction: BF18A50

The director's task comment supersedes the original card/TSV mirror requirement. `BF18A50` and its
648-byte context-indexed lanes belong to the removed renderer. The native stack writes **nothing**
to that array, guest TLS or a guest context. No bounded title-lane mapping or dummy context exists.
Surviving context-reading bodies belong to other entry owners / replaced jobs, not a coexistence
mirror. No new engine identity/name was established in this implementation.

## Verification actually performed

- `cargo check --release -p skylinevice-arena-host --tests`: exit 0. Final output explicitly checks
  this worktree's sv-frame and arena-host, finishing in 45.77s (423 existing arena-host lib-test warnings).
- `cargo check --release -p sv-frame --tests`: exit 0, 3.56s (22 existing warnings).
- The final checks touched the crate roots as well as edited modules to force rebuilding this
  worktree through the shared cache. Earlier `Fresh` artifacts were not accepted as verification.
- Full armed attach of `D:/SkylineVice/target/ps5-boot-current/retail.exe` succeeded with
  `--arm-c11-aliases --arm-p2-c11-cont`.
- `test_ps5_target_state_cuts.py --staged <attached.exe>` passed: all four original ELF/baseline
  windows, whole-instruction entry jumps, image-argument registers, aligned SysV calls, import slots,
  checked refusal/RET sequences and four existing UI pop arms retaining precedence.
- Full `stage_audit.py <attached.exe> t_e8cfeccb armed`: 2,906 retarget rows; zero ELF stock-byte
  mismatches, unmapped ELF windows, non-overlapping staged patch mismatches or window overlaps.
  Exact reconstruction SHA-256: `374a37671623d78a8978ac8711b4d1eb72ddcb37eab311f501de99c637efd94c`.
- `git diff --check` passes.

Local receipts and PE: `target/wk-bc-targets/` in the private worktree (not runtime deliverables).
Senior-Claude (`claude-opus-5-5[1m]`) performed the operator-requested finalization: corrected the
export's trim-before-capacity ordering, reviewed against the supplied contract and ran compile-only
checks; the parent independently forced and verified the final checks afterward.

**Not run:** Rust tests, test executables, GPU/window fixtures or the title. No rendered-frame witness.

## Director commands after integration

```sh
export CARGO_TARGET_DIR=D:/SkylineVice-wt/r197-u16lanes/target
cargo test --release -p sv-frame renderer_context::target_state::tests
cargo test --release -p skylinevice-arena-host --lib native_renderer_targets::tests
cargo test --release -p skylinevice-arena-host --lib push_pop_restores_binding_and_flag
cargo test --release -p skylinevice-arena-host --lib effective_binding_follows_the_regular_selection_until_rebound
cargo test --release -p skylinevice-arena-host --lib take_dirty_matches_inline_flag_clear
unset PYTHONPATH PYTHONHOME
py -3.12 -B tools/title-startup/tests/sched/test_ps5_target_state_cuts.py --staged <merged-armed.exe>
```

Then rerun the merged stage audit and boundary census before the director-owned boot. The callbacks
and hair cards consume this family by the four export names; they must not implement it again.

## Merge hotspots

- `tools/title-startup/installers/abi/attach_ps5_arena.py`: one import, **end-appended** export group,
  and one installer call after renderer-context cuts; preserve sibling additions.
- `crates/skylinevice-arena-host/src/lib.rs`: three-line guarded module registration.
- `tools/title-startup/installers/retail-1.0-symbols.tsv`: three entry-symbol append rows; pop uses
  the existing `PopRendererStateStack` symbol.

The pre-created director integration child `t_7b974592` owns review/test execution/boot. Complete
this implementation card to release it and dependent callback/hair work, rather than same-card review.
