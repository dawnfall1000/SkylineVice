# Boundary-coverage batch: common worker rules (director: orchestrator session)

- Base: branch `integ/r267` (pushed to kpc; contains main up to 2026-12-11). Create your worktree:
  `git -C D:/SkylineVice worktree add D:/SkylineVice-wt/<card-id> -b k/<card-id> integ/r267`; work only there.
  Never touch D:/SkylineVice's working tree (another session has uncommitted edits there). Never `git stash`.
- Your diagnosis is the census row(s) named in your card: `docs/engine/boundary-coverage/chunks/<chunk>.tsv`
  (callee, covered_inside, reached, stock_effect, title_stores, native_action, cut, files_to_touch,
  evidence) and the matching worker task in `<chunk>.md`. Read AGENTS.md and docs/design/renderer-context.md.
  Implement exactly that. If a row is wrong or incomplete (cut site has a TLS shim, a store is missing,
  the owner it names does not exist), STOP and `kanban_block` with the exact fact; do not investigate further.
- Build cache: `CARGO_TARGET_DIR=D:/SkylineVice-wt/r197-u16lanes/target` (touch changed crates; wait on lock).
  Never build into D:/SkylineVice/target/wk-r57.
- Allowed: `cargo check --release -p <crate> [--tests]`, GPU-free Python installer tests
  (`unset PYTHONPATH PYTHONHOME`; `py -3.12`; ELF D:/SkylineVice/_decomp/ps5-retail/eboot.elf;
  baseline PE D:/SkylineVice/target/ps5-boot-current/retail.exe), unicorn thunk emulation, and the stage audit:
  `py -3.12 -B tools/title-startup/installers/abi/attach_ps5_arena.py D:/SkylineVice/target/ps5-boot-current/retail.exe <out> --arm-c11-aliases --arm-p2-c11-cont`
  then `py -3.12 -B tools/boot/stage_audit.py <out> <card> armed` (0 ELF stock-byte mismatches; never cut on a
  converter TLS shim `mov reg, fs:[0]`).
  NOT allowed: cargo test, GPU/window fixtures, booting the title. The director runs tests, builds and boots once per batch.
- No guards on stock CPU code (AGENTS.md "Let the game's code run"); replay title-visible stores in stock order;
  log once (`sv_core::startup_guard_log::observe_once`) instead of refusing, unless native would draw/bind/free the
  wrong thing or stock would touch the absent renderer context.
- New exports: append to the export list in `attach_ps5_arena.py`; new symbols go into `retail-1.0-symbols.tsv`.
  Keep to your files; overlapping list lines are merged by the director.
- New engine names you establish: add a queue file `docs/engine/boundary-coverage/names/<card-id>.tsv`
  (`va	name	kind	comment`) for the next canonical IDA batch.
- Hand off with `kanban_request_review` (summary: branch + commit, files, which census edges are now owned,
  cargo check / installer test / stage audit output, test commands the director must run, contradictions).
  Commit named files only.
