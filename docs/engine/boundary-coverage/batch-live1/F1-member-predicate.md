# Brief F1: member predicate 07D15DC0 called directly

## Diagnosis

Boot live1c (`D:/SkylineVice/target/ps5-kyty-live1c.log.err`, line `range54 slice=2 all=...`): list d method 0638A010 leaves 1 proxy pending with five members `member predicate Some(7d15dc0) unmapped` (`caster_batches.rs:234`).

037492A0 DrawAlternateMemberWithPrimaryFallback calls the member predicate as vtable slot `+0x120` of the item with the item as its only argument (Hex-Rays `target/pseudoc/03/037492A0.c:462`: `(*(u8 (**)(i64))(*(_QWORD*)v15 + 288))(v15)`); a true return draws (`BuildAlternateMemberTransformPair` follows). Item classes install either 07D1B230 (pre-checks item+18h / +3Ch / member +8Ch eligibility, then 07D15DC0, then the F-slot publish) or 07D15DC0 itself. 07D15DC0(item) on its own: `(+5D & 0Ah) == 0Ah` with null `+78h` or zero `+90h` returns 0 (07D15DC0.c line ~83); otherwise it does the phase-mask / bit-zero stores and returns 1 (lines ~302, ~434); no F publish.

## Change

In `crates/skylinevice-arena-host/src/post/native_lighting/caster_member_state.rs` split `prepare` into `state_update(m, tls, item) -> Result<Member>` (the 07D15DC0 body: arm, visibility pending/skip, `phase_stores`, `Draw { publish: None }`) and `prepare` (07D1B230: its pre-checks, then `state_update`, then the publish). In `caster_batches.rs` accept predicate `0x07d15dc0` next to `0x07d1b230` and route it to `state_update` in `caster_lists.rs` (same call position, same member order). Any other predicate stays a named pending entry.

Worktree: `git -C D:/SkylineVice worktree add G:/sv-wt/F1-predicate -b w/F1-predicate integ/live1`. Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md`.

Verify: `cargo test --release -p skylinevice-arena-host --lib -- caster_member_state caster_batches caster_lists` plus tests: 07D15DC0 predicate skips the 07D1B230 pre-checks and never publishes; visibility arm with null +78h returns Skip.
