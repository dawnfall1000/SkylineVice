# Renderer batch: common worker rules (director: orchestrator session)

- Base: branch `main`. Create your worktree on G: (D: is full):
  `git -C D:/SkylineVice worktree add G:/sv-wt/<task> -b w/<task> main`; work only there.
  Never touch D:/SkylineVice's working tree. Never `git stash`. Commit named files only, on your branch.
- Your diagnosis is the brief you were given plus the documents it names (`docs/engine/boundary-coverage/live-anykyty/specs/*.md`,
  `docs/engine/boundary-coverage/world62.md` sections). Read AGENTS.md and docs/design/renderer-context.md.
  Implement exactly that. If the diagnosis is wrong or incomplete (an owner it names does not exist, a stated
  value contradicts the code, a needed fact is missing), STOP and report the exact fact; do not investigate further.
- Static reads: `py -3.12 -B tools/zword/retail.py decompile|lookup|site <VA>` (repo root), Hex-Rays `D:/SkylineVice/target/pseudoc/<AA>/<ADDR>.c`.
- Build cache: `CARGO_TARGET_DIR=G:/sv-target-workers` (shared by workers: wait on the cargo lock; touch the crates you changed).
  Never build into D:/SkylineVice/target/wk-r57.
- Allowed: `cargo check --release -p <crate> [--tests]`, GPU-free Python installer tests
  (`unset PYTHONPATH PYTHONHOME`; `py -3.12`; ELF D:/SkylineVice/_decomp/ps5-retail/eboot.elf).
  NOT allowed: cargo test, GPU/window fixtures, booting the title. The director runs tests, builds and boots once per batch.
- Vulkan code: follow the Vulkan spec and best practice (`.Vulkan-Encyclopedia`, skill vulkan-encyclopedia): correct
  synchronization2 barriers for the actual consumer, no implicit layout assumptions, validation-clean usage.
- No guards on stock CPU code (AGENTS.md "Let the game's code run"); replay title-visible stores in stock order;
  log once (`sv_core::startup_guard_log::observe_once`) instead of refusing, unless native would draw/bind/free the
  wrong thing or stock would touch the absent renderer context.
- New engine names you establish: add `docs/engine/boundary-coverage/names/<task>.tsv` (`va	name	kind	comment`).
- Hand off in your final message: branch + commit, files changed, what is now owned, cargo check output, the exact
  test commands the director must run, and every contradiction with the brief.
