# Diagnosing frame-end stalls (title watchdog 0847C55A)

Rules learned 2026-12-11 (r440-r445):

- `cdb -pv` suspends the whole process while attached. Any "before/after" read inside ONE cdb
  session (`.sleep`) sees frozen state; compare values only across separate attaches.
- svtrace probe jsonl loses its tail when the process is killed: never read "the last event"
  of a killed run as the stall point. Heavy probes on hot paths (audio, heap) change timing.
- Prefer Kyty-side instrumentation (Kyty is ours to change). The `hle` svtrace channel
  (branch k/kyty-hle, `third_party/KytyPS5/src/trace/svtraceHle.cpp`) wraps every HLE import:
  per-thread rings + in-flight calls. Enable: TRACE_DIR=<dir> TRACE_CHANNELS=hle with
  tools/boot/boot-only.sh; request dumps by writing `hle-dump <tag>` to `<dir>/control-hle`
  (polled every 250 ms, works while frames are stalled); fatal path dumps automatically.
  Read: `py -3.12 -I tools/kyty/trace/svtrace_hle.py <dir> [--thread MainThread --last 80]`.
  `KYTY_SVTRACE_HLE_EVERY_MS` did not reach Kyty through run-kyty in r445c; write control-hle
  from the boot script every few seconds instead (target/r445-hle.sh, HLE_EVERY=1).
- Diff per-thread call sites between a pre-stall dump and a stall dump (counts per
  (import, guest return)) to find the per-frame step that disappears.
- Shell pitfalls: `$t0` inside double-quoted cdb `-c` strings is eaten by bash -> use `-cf`
  command files; write_file refuses to overwrite unread files -> new file name.

State of the r445 stall: main loop keeps running (~8 ms) but skips the scene-content kick
(signal at 01F51B37) and no frame reaches the native regular finish; hold flag [0DCEC758]=1,
mode [C05D4B8]=1 (set by 0656A2D0) should clear after 5000 ms
((TSC-[C05D4B0]) * RetailFrameEndCalibratedTscScale [0E758098]); suspect the scale.
Details: docs/engine/boundary-coverage/stall-frame-end.md (integ/r267).
