# Brief G2: implement the special member route (director decisions on G)

Contract: `G-special-member-route.md` (same folder). Implement its change list across `caster_members.rs`, `caster_proxy.rs`, `caster_batches.rs`, `caster_lists.rs`, `caster_alternate.rs` (worktree from `integ/live1`), with these decisions on its open items:

1. **128-byte instance records (`item+0x88`, `count = item+0x90`).** The records are GPU-consumed instance data published through TLS-4352 with size `count << 7`. Upload the `count * 128` bytes verbatim from title memory (frame ring, StorageBuffer) and bind them where the stock publish binds them (the semantic named in the contract); do not decode the layout. Culling and planes use the incoming pair (contract), not per-instance rows. `count == 0` is the stock no-op (no pending entry).
2. **Arms (`v22`, bit 3).** Implement both 037B0A20 and 037B1660 arms and the inlined-0032AF00 branch structure exactly as the contract gives them; choose at run time from the live values; log once which arm, method, entry count and draw callee were taken (with the item address) so the next boot records it.
3. **`qword_E383EA0`.** Read it at run time and follow the stock branch it selects; log its value once.
4. **03890E20.** If the walk reaches it, refuse that draw by name (`03890E20 unmapped`, collected as a pending entry); log once with the arguments.
5. **Kinds 21 / 84 (`sub_330650` threshold).** Refuse by name if seen (not on the live path); kinds 22–28, 48, 85 take the mapped bias gate. Extend `caster_proxy::child_block` only as far as the contract proves.
6. **037B1660 entries** (`item+0x18C` count, 24-byte entries at `*(item+0x190)`): per entry, store the view byte as the contract says (`ctx+74268` becomes the per-draw view selection natively, not a context write), bind the entry's 24-byte-record structured buffer at the `word_C62C1AA` semantic (verbatim upload of `count(+12) * 24` bytes), and draw with the entry's count. Re-chosen drawables follow the same residency rule (`caster_resident::select`).
7. Predicate `vt+0x120(item, 0)` reuses the F1 split (07D1B230 / 07D15DC0); the transform pair is the incoming pair (no `ordinary_member_pair_planes`).

Worktree: `git -C D:/SkylineVice worktree add G:/sv-wt/G-special -b w/G-special integ/live1`. Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`. Vulkan: check against `.Vulkan-Encyclopedia`.

Verify: `cargo test --release -p skylinevice-arena-host --lib -- caster depth_lists` plus focused tests: +0x90 == 0 no-op; 037B0A20 single instanced draw with count; 037B1660 per-entry draws with their counts and buffers; incoming pair kept; named refusals for 03890E20 and kinds 21/84.
