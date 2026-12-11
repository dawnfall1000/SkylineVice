# RSF foundation handoff

Task `t_0283161f`, 11 December 2026. Target host source inspected at SkylineVice
`47c2cad8f4d7f5a73a63eb4de8249c09a6532774`.

## Exact upstream source and deliverable

- Repository: `https://github.com/KillerPixelCrew/ReScaleFrame`
- Required source branch: `rust/orchestrator-anomaly`
- Inspected base: `a387ae4a5044fe82bbb3aa776b1eb7cb0331f5b3`
- Foundation commit: `571cc97d33b15e3a8be037a9e110029f285c03aa`
- Local RSF branch: `integration/skylinevice-foundation`
- RSF checkout for this run: `D:/SkylineVice/.worktrees/t_0283161f/ReScaleFrame`
- Portable delta: local `rsf-foundation.bundle`, SHA256
  `a8ce2966f2dbbe0165bcd313365245854405d659a7871fae564971f3911083a5`.
- Raw verification output: local `rsf-foundation-evidence.zip` and its JSON manifest.

Work is paused by the operator's 11 December STOP direction pending task `t_2c1ac814`
merging `integ/r267` into main. Nothing here is merged or booted. The local bundle and
logs are in `D:/SkylineVice/.worktrees/t_0283161f/`; they have not been published or attached.
Do not release the dependent RSF phases before rebasing this handoff onto the required base.
The nested RSF commit is preserved locally, not pushed to the remote source branch. This
SkylineVice commit is documentation only, not an embedded clone or submodule pin pretending
the runtime is already integrated.

From a clean RSF checkout containing the exact source base:

```text
git fetch <absolute-path-to-rsf-foundation.bundle> refs/heads/integration/skylinevice-foundation
git switch -c integration/skylinevice-foundation FETCH_HEAD
git rev-parse HEAD
# Must be 571cc97d33b15e3a8be037a9e110029f285c03aa
git submodule update --init --depth 1
```

Read RSF `AGENTS.md`, `docs/integration/engine-vulkan.md` and
`docs/integration/baseline-2026-12-11.md`. Do not invent another public provider ABI.

## Established boundary

Actual target: SkylineVice's existing native Vulkan renderer. The mode-6 TAA2U seam is
`crates/skylinevice-arena-host/src/post/startup_upscale.rs:1019-1307`, including
`reconstruction::{CoreSession,VerifiedInputs,evaluate_mode6}`. It has a typed RSF callback
but no installed caller found in the inspected host source. Full mirror-field parity and
same-frame GPU inputs remain implementation requirements; equal sizes do not prove integration.
RSF already has a generic engine-owned host (`native_vulkan_host.h` ABI3), plus real Godot and
Unity integrations. Godot is reference evidence, not a new SkylineVice dependency.

Foundation changes in RSF expose all 26 native-host C functions through the actual Runtime
DLL, pin C/Rust record sizes and key offsets, clarify the motion conversion, add CPU metadata
checks and reproducible ABI/export checks. No SDK context, synthetic provider success, dummy
GPU resource or title hook was substituted for a real operation.

## Real verification

- Original Rust workspace build succeeded; original tests: 1,070 passed, zero failed, three ignored.
- Modified workspace tests: 1,076 passed, zero failed, three ignored; modified build/fmt passed.
- Focused review-correction tests: six passed; SDK clippy with warnings denied passed.
- VS2026/MSVC native Runtime target built. C ABI CTest passed 1/1.
- All 26 host exports loaded from that DLL; separate-process Rust export fixture passed.
- Combined PowerShell verification script actually ran successfully.
- Full native all-target build exceeded a 600-second tool timeout, not claimed passed.
- Actual Runtime probe: SR compiled false, booted false, GPU executed false. No GPU or title
  boot occurred. Provider-enabled staging is not proved by default Cargo compilation.

## Downstream ownership and prerequisites

| Card | Deliverable |
| --- | --- |
| `t_87753ac9` | pinned SDK/runtime staging, corrected Streamline receipt, provider-enabled native Runtime build |
| `t_e7c4bf52` | actual engine mode-6 producer snapshot with depth/motion/jitter/exposure/reset and leases |
| `t_c38a7938` | engine-facing bridge and installation of the existing mode-6 seam; depends on input prerequisite |
| `t_273f044d` | Vulkan creation/queues/submission/lifetime/WSI; owns generic `vulkan_host.rs` edits |
| `t_b80dc47d` | reuse/complete existing SR providers and capability/fallback paths |
| `t_497e4bd3` | real FG providers and exact source/presentation scheduling, independent of SR |
| `t_960f0b36` | integrated validation with actual output pictures, resets, fallback and teardown |

The three Vulkan/provider/FG implementation cards depend on SDK staging. They can otherwise
work independently using the documented module ownership. Provider/FG edits needed in
`vulkan_host.rs` go to its one backend owner, not parallel changes to the root file.

Existing source mismatch handed to the backend owner: `vulkan_host.rs:1294` derives infinite
depth from nonfinite far, while `vulkan_sr.rs::valid_frame_record:194` rejects it. The foundation
helper conservatively requires finite far and documents its stricter nonzero-generation
profile. Do not silently clamp a real infinite projection or call that path accepted.

The code/build checkpoint is preserved, but this card is not being completed or releasing
its dependent tasks under the STOP direction. Rebase onto the integrated renderer first.
Actual in-engine temporal SR, vendor execution, generated images, UI composition, performance
and scanout remain explicit downstream work, not claims of this handoff.
