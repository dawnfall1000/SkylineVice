# integ-worktree

## Integrating from a separate worktree

Use when `git status` in `D:/SkylineVice` shows edits that are not yours (the boot script builds the
tree it runs in, and a merge refuses on their modified files).

1. `git -C D:/SkylineVice worktree add <wt> -b integ/<round> main`. `<wt>` may live on another
   volume when D: is short of space (e.g. `G:/sv-wt/integ`, with `CARGO_TARGET_DIR` on the same
   volume); junctions work across local volumes.
2. The worktree checks out a real `target/` (a few tracked files). Remove that directory first
   (mklink refuses an existing path and the shell line keeps going), then junction the shared
   build/evidence dirs in. Either works: from git-bash
   `cmd.exe /c 'mklink /J <wt>\target D:\SkylineVice\target'` (prints "Verbindung erstellt"), or
   PowerShell `New-Item -ItemType Junction -Path <wt>\target -Target D:\SkylineVice\target`; same
   for `_decomp`. Verify with `ls <wt>/target/stage`. After that `target` is a junction: never
   `rm -rf` it again, it would empty the real one.
3. Merge the worker branches there, verify each with `git merge-base --is-ancestor`, and run
   `bash tools/boot/integrate-boot.sh <prefix> "" "<crate:filter ...>"` from the worktree (ROOT is
   derived from the script path; plans, logs and the build cache land in the shared `target/`).
   `TRACE_DIR`/`TRACE_PROBES` pass through to the boot.
   Unattended cadence after each merge: run the touched crates' test filters, then
   `BOOT_SECS=300 SHOT_AT=280 timeout 590 bash tools/boot/integrate-boot.sh <prefix> "" ""` and
   triage from `target/ps5-kyty-<prefix>.log.err`: the last `failed:` line names the stopping
   pass, row and every collected refusal; compress it with
   `grep -a 'failed:' $L | tail -1 | sed 's/links={[^}]*}/links={..}/g'` (descriptor link maps
   are kilobytes per refusal). No `failed:` line and a short log means a process abort (Rust
   panic/OOM text in the last lines), not a refusal.
4. Re-boot the same build with other probes via `tools/boot/boot-only.sh <prefix> <plan>`; the probe
   file is read at each boot, so it can be extended between boots of a running series.
5. `main` moves only after the boot is clean and the other session's work is committed; say so in
   the report.
