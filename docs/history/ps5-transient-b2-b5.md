# Transient planner records 01–09

The normal row 179 TAA extent run captured these nine type-0981 records in the mode-zero planner list. The stock list supplies the inclusive pass span. It does not show a GPU command reading each resource. See `target/ps5-menu-regular-ui-row179-taa-extents.log` under `ENGINE_TRANSIENT_PRIMARY_NODES`.

Fixed producer ELF `040A789D` passes hash `625DE99A`, geometry `03E2 × 0270`, packed passes `B300B2` and optional output false. Dynamic producer `040A78F7` and peer `0532DA00` pass hash `0D90A8D1`, dimensions from `03A2B9A0` and `03A2BA00`, packed passes `B500B4` and optional output true. The common builder at `0532D630` compares the actual current dimensions before reusing an existing primary. It creates each downstream output separately in the order below and retains original wrapper/null behavior.

| IDs | Factory call ELF | Lifetime | Publication and first established use |
| --- | --- | --- | --- |
| 01, 05 | `0532D7F5` | B2–B3, B4–B5 | Entry output +0. Particle lookup `025D28CB` supplies context +788. `025D3146` builds the first attachment binding for it. |
| 02, 06 | `0532D82A` | B3, B5 | Entry output +28 reaches context +7A0. It is color slot 0 in the two-output bind at `035AC569` and the only color in the `035AC07F` alternative. The later sampled bind at `035AD597` uses its backing's default view. |
| 07 | `0532D873` | B4–B5 | Optional entry output +8. The original factory, entry store and planner record own this independent attachment. The builder reads the slot as its prior output on rebuild. Both dynamic queries substitute another resource before returning their results, and the two-output query at `0532DB60` omits this slot. No direct GPU use was established. |
| 03, 08 | `0532D8E0` | B2–B3, B4–B5 | Entry output +18. Builder `0532D910` creates a separate view from the same backing. Particle context receives this root at +7B0 and binds its derived view at `025D3195`. |
| 04, 09 | `0532D96C` | B3, B5 | Entry output +30 reaches context +7A8. It is color slot 1 in the two-output bind at `035AC569`. The later sampled bind at `035AD60C` uses its backing's default view. |

Engine format `57` resolves to AGC `38/F2E`, the same BGRA-routing recipe decoded by the existing title texture path. The `14/48` pair has depth use with a distinct view, so a color-alias substitution would change its contract. The upper endpoint is the title planner's last-use bound for each record. The native owner may detach the descriptor on the stock retirement edge, while recording and submission leases keep the original backing alive through GPU completion.

The dynamic three-output query at `0532DB36` and particle tuple query at `025D2904` substitute the published scene-tail primary from ELF `0CD4E250`. That primary is the real native resource from ELF producer `04238B38`. Its independent owner supplies the same image and actual extent under a retained lease. This rebind does not consume, publish, or retire physical planner record 07.

The isolated fragment realizes all nine outputs after their original CPU stores. It checks the original mode, factory, identity, extent and zero clear metadata. BGRA8 backs the color attachments. IDs 02, 04, 06 and 09 also own a distinct sampled view. The D32 owners verify that the stock sampled view points at the same backing before publishing the two native views. ID 07 retains its own attachment and planner lifetime, even though the dynamic lookup returns the scene-tail primary.

The two-color arm tests the two pointers at `035ABFC5` and `035ABFD5`, copies the tuple at `035AC542`, and binds two ordered slots through `011EBD40`. It clears the bound colors at `035AC5DC` through `022EDB90` with the all-zero tuple at `09D7B210`. The later sampled uses track the separate backing IDs at `035AD465` and `035AD4C4` before binding the backing +28 views. The original semantic cells `0AF09B8A` and `0AF09B8C` gate those bindings. The Vulkan factories preserve the zero metadata and perform no constructor upload or clear, leaving the first native pass responsible for the original load or clear.

The original CPU publication and its null results remain visible. Native allocation failure stops after the checked producer. The fragment guards occupied replacement and alternate-mode rebuild before the original call because the corresponding data preservation recipe is still open. Common planner unlink at ELF `08516C96` detaches the exact retired backing after releasing the stock mutex. An acquired submission lease keeps it alive through the fence.

The shared planner still owns mode admission and the selected pass recorder. The producer receipts do not certify GPU writes, shader execution, or a frame.
