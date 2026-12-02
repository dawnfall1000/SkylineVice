# PS5 retail menu call-tree frontier

Baseline: `target/ps5-menu-regular-ui-scaled-targets.log` and the matching staged PE. All addresses below are retail ELF VAs; staged PE RVAs add `0x10000`. A staged hook or static edge is not a runtime witness. Rows 180, 181, 182, 183, 184, 186, 188, 189, and 252 were pending; only row 180 was claimed at the stop.

## Row 180: in callback order

Actual callback `0x064D2A90`, mode-two dispatch at `0x064E8D28`. The boot reached `0x0252C74D` (tiled child return) and stopped in the subsurface table at `0x029976C6 → 0x014CA5DB`.

| Group | Verified scope and remaining boundary |
| --- | --- |
| Subsurface | Five guarded buffer/view calls from `0x029976C6` through `0x029977DF` wired in source. Preserve stock warmup/file call `0x02997419`, reflection, original stores, and ordered retirement. |
| Nested resource bank | `0x02997845 → 0x0386E7D0 → 0x0386E854 → 0x0386E900`: owner `0x0BF1FDB0`, R16_UINT pair at `0x0386E98C/0x0386E9BD`, eight buffer pairs beginning `0x0386EA31`, then mipmapped RGBA16F. Staged mirror hooks admit row 181, not this caller. Keep the optional cold `+0x98` child at `0x0386EE38 → 0x05C7E740` as a separate geometry dependency with an explicit admission check. |
| Half-extent companion | Separate R8_UINT root/view `0x0386E8AE/0x0386E8C9`, slots `0x0BF1FE50/58`. Preserve conditional view construction and alias-before-root retirement. SSS resolve CPU metadata at `0x0299784A` is staged; it is not GPU lowering. |
| Depth | Declaration and mip-chain hooks at `0x0299789D` and `0x01BC7B33` are already staged with consumer guards. No live hit in this boot. |
| Hair and graph | Hair `0x0647CE90` has two original lookups and legacy pass-table/recipe readers, so a first-lookup bridge alone is insufficient. Compute graph `0x038701F0` needs its declaration and two native root/view sets (`0x0387155E/0x0387159D`), preserving semantic lookups and CPU owner publication. Neighbor `0x025CE740` has separate root/view pairs, with first operational use not established. |
| Tail | Existing BVH, rotating, indirect-light, alpha, studio-shot, puddle/ped/vehicle, synthesized and rope hooks cover only named operations. Remaining stock groups include weathering/geometry, late attachments (including the second `0x0386E900` caller), display `0x03863E50(2)`, and billboard `0x03507B50`. Verify real branch selection and complete each family, not a row-level success shortcut. Completion must reach `0x064E8D2D` and the original decrement/return at `0x064E8D4B`. |

## Other pending callbacks

- **181 (`0x069A1160`):** authored index pair `0x02C170EF/0x02C17169` wired in source. Nine generated mesh uploads through `0x02C19A2D`, a 20-vertex upload at `0x02C169A7`, optional mirror `+0x98` child, and river/terrain/ped backing remain separate. Existing mirror/effect metadata does not establish a draw.
- **182/183/184/186:** leave stock. Bounded static walks found a CPU pool, CPU camera list, success stub with dependencies, and CPU pointer-table clear respectively. Preserve admissions and original failure paths; these have not run in the reference boot.
- **188:** staged projected-decal declaration and downstream CPU selector. GPU use remains guarded.
- **189:** independent VFX visibility buffer at `0x025235BE` wired in source with readers and retirement, separate from staged particle paths. First GPU write and later sky/ambient lookup tails remain open. The vehicle blend-key witness is not a native replacement.
- **252:** `0x0449D8C0` can return after enqueue without running the independent planner job. Keep the nonempty guard. Capture `0x0852FEF2` actual planner inputs and do not claim the `0x0852FF57` consumer until native placement, descriptor publication and ordering are implemented.

## Acceptance: one correlated chain

1. Observe the actual main-thread return at `0x0449C70B`, not a stack address or scheduler notification. Correlate lifecycle word 3 at `0x01848C99` and any selected indirect phase callback.
2. Join real menu asset/widget identity and capture generation to the first nonempty draw. Ordered traversal from `0x0113D118`, movie control at `0x031B6E75`, and prepared draw input at `0x01A20123` are candidate witnesses. The previously seen `input_icons.gfx` and startup movie are not the menu.
3. Match the draw to the same epoch and output in the native finish path `0x01A1E599`, submit/present receipt, and recognizable window capture. Physical focus and title audio each require separate end-to-end evidence.

## Latest normal boot and post-depth frontier

`target/ps5-menu-regular-ui-call-tree.log:1434–1518` witnesses all five subsurface buffer/view calls, the original cold geometry return at `0x0386EE3D`, the half-extent R8_UINT publication and subsurface return, and the 512×256 depth pyramid with nine mip levels. The original hair and compute-graph positions were not reached in this run; their new hooks are built and attached, not live-verified.

The next live stop is the stock view-descriptor pool assertion `0x014CA5DB` in `0x064D3D98 → 0x025CF020 → 0x025CED50`. The first lane already has backing. The dedicated engine cut is `0x025CEE5D → 0x025CEE62` rather than a second patch of the shared `0x02F3FC79` hook. Keep the two CPU queues, title shell and original failure/return behavior. The native owner needs three `0x280000`-byte lanes, original mode-7 frame/cursor arithmetic, validated mapped byte ranges, and generation retention through GPU last use. Do not initialize the legacy descriptor pool or let stock code misread a missing native alias. The indirect callback behind the selected alias and its actual submission boundary remain unresolved.

Batch adjacent producers only with their consumer checks: the exact 80-byte semantic seed at `0x029945E4`, and the three UINT16 lanes rooted at `0x025D1E02` with immediate binds beginning at `0x025D3E87`. The two `0x025CE740` raw buffer pairs still lack a proven operational consumer. See `target/row180-post-depth-owner-handoff.md` for the verified ownership and selector details.

## Hair frontier after the post-depth boot

`target/ps5-menu-regular-ui-post-depth.log:1452–1512` witnesses the mode-7 owner’s return and the 80-byte fallback before the null write at `0x02F38EB9`. The hair shell and first slot claim already exist at the fault. The missing backing is a 128-slot GPU completion pool, not ordinary CPU memory. Restore neither the console-device initializer nor a zero-filled stand-in. Pair wait/release with native recording and submission receipts, and keep a slot generation alive through actual last use before recycling. Preserve the stock reset of both bytes at `0x0BF00080/81` and all five shell constructor continuations.

`0x0647E19C → 0x03947E20` is a separate SMH effect/instance registry with generation-tagged handles. The hair recipe guard does not implement it. Keep dispatch/migration guarded until the mounted selectors, stage requirements and pool consumers are verified. The following two resource tails, including the tail-jump recreation path, are described in [Hair resource tails](ps5-row180-hair-resource-tails.md). No later hair continuation has been witnessed.

**Menu scope:** Retail has a stock empty-frame route, not a verified startup opt-out. With zero active instances, `0x0628A6C2` branches to zero mask publication; the render admission at `0x030F299B/0x030F29A9` exits on a zero mask or disabled flag. Keep this route so an empty scene need not execute hair GPU work. It does not remove startup's unconditional call at `0x064D3DA2`, nor maintenance at `0x0626E6C1–0x0626E6F1`, which reads the instance pool even after zeroing the count. The completion pool is also shared: LOD16 uses the same constructor at `0x02533686/0x025336A1`. Prioritize genuine empty-registry maintenance and completion ownership; defer shader and draw lowering until a nonempty frame proves demand. Do not equate an empty frame with an absent pool or a forced successful startup return.
