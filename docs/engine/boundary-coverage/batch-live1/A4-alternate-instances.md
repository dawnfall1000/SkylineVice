# Brief A, round 3: instance-array composition (TLS-0xA28 / TLS-0xA38)

## Boot evidence (live1a, integ/live1 88db3813d)

Slices 0, 1, 3 complete. Slice 2 list D method 0638A010: the new alternate path selects every child/member correctly (`observed alternate model ranges` lines with spans and transforms), but all 6 proxies stay pending with `unsupported alternate selection ... selector=3 profile=10 pass=0 instances=1 bounds=Plain spans=1/1`: the only failing admission term in `caster_alternate.rs::record` is `instances == 0` (TLS-0xA28 = 1). Log: `D:/SkylineVice/target/ps5-kyty-live1a.log.err` lines 19630-19647.

## Change

Implement the populated instance array instead of refusing it. Stock 00316860 reads the count at `[TLS-0xA28]` (Hex-Rays `target/pseudoc/00/00316860.c` line ~1143, `v332`) and the base at `[TLS-0xA38]` (line ~1149, `_RBX`); the second copy is at lines ~4724-4727. Decode the composition from those two sites (ELF bytes via `tools/zword/retail.py site`, Zword `decompile 0x00316860 --start N`): A3 states the current matrix is composed with `[TLS-0xA38] + idx*0x30` per geometry, for both the bounds planes and the draw transform. Reproduce exactly that composition (operand order, the 0x30-byte row layout, the sector/origin decode the surrounding SIMD applies, iteration over `idx < count`), per instance: planes from the composed current matrix, draw transform pair from the composed current/previous. Count 0 keeps today's path. If the decode shows the instance array is not a per-instance transform (for example a single parent row), implement what the code does and state it in the hand-off. Stop and report only if the two sites disagree.

Branch: continue on `w/A-alternate` (G:/sv-wt/A-alternate), rebase onto `integ/live1` first (`git -C G:/sv-wt/A-alternate rebase integ/live1`).

Verify: `cargo test --release -p skylinevice-arena-host depth_lists::caster_alternate native_lighting::caster` plus a focused test of the composition against hand-computed values. Rules: WORKER-COMMON.md.
