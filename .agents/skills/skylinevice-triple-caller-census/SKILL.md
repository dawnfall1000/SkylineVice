---
name: skylinevice-triple-caller-census
description: Use when a stop hits 025D3360. Census, add G5 rows.
---

Start PS5 static work with Zword from the repository root (`docs/howto/zword.md`). Use `py -3.12 -B tools/zword/retail.py` with `lookup` for a site, `decompile` for a verified entry and `site` for original bytes. Walk each outer caller through the shared dispatcher to the actual reader. Check indirect targets against registration tables and retain unresolved candidates separately.

# SkylineVice triple / grid-root caller census

Use this for an INT41 `014CA5DB` stop whose frames are `025D5AF2 <- 025D342B/345D/3488 <- <caller ret>`. That chain is the aux descriptor-pool pop of grid primitive `025D58D0`, reached through triple builder `025D3360`.

## Steps
1. Start with Zword `xrefs` to `025D3360` and `025D58D0`. Check the caller set against pooled IDA, then inspect the preceding 45 and 14 instructions respectively. The earlier IDA census template `target/wk-r66-triple/ida1.py` illustrates the windows. Use a dedicated verified replica only for a custom census requiring it.
2. Decode the call. Stack args are pushed in reverse, so the last push is the first stack arg. For `025D3360(rdi shell, esi flags, edx count, ecx stride, r8d kind, r9 desc; s0 mode, s1 tag, s2 alt, s3 extraOpts)`, the inner `025D58D0` sees `(count, stride, kind, desc, s3|0x88, mode; tag, alt, prior=[shell+8*slot])`. Use the decompile to resolve register-held pushes (r12/r13/r15).
3. Classify each caller against the existing owners before adding anything:
   - G5 ROWS (`sched/startup_row180_ph_g5.rs`, keyed by `[rbp+8]` = the triple return word)
   - row189_resources TEMPLATE callers (025D4A0B, 025D66FE)
   - ph_g2 C28 billboard (025D33DE/34E9 with ancestry)
   - row181 terrain ring (0643DB32)
   - row179 Autofocus entry cut 04025313, which gates 025D3930
   - visibility_buffer owner, which forces selector FF and gates 0411BCC4..BEC7
4. Serve each uncovered caller with `triple(0x025D_3426/3458/3483, RET, slot, SHAPE)` rows, using `record: true`. This publishes an engine record through `publish_g5_record` and keeps the stock shell and raw views. No installer change is needed because the cut sites are shared and `cut_sites()` stays 39. Update the `ROWS.len()` assert and add a per-parent test.
5. For direct `025D58D0` callers, check them against ADMITTED_CALLS, `prerender_shape`, `row189::shape` and `water_grid_shape` in `prim/startup_prim_grid_roots.rs` and `startup_prim_grid_row189.rs`. Only flags with bit 3 (`& 8`) reach the pool pop.

## Pitfalls
- `git -C` needs native paths (`D:/...`), not `/d/...`.
- rustfmt diffs reported by the patch tool are pre-existing noise in this repo. Judge the change by `cargo check`.
- A text-mention scan of return words is only a proxy for coverage. Confirm the admitting arm for anything that is on the stop path.
