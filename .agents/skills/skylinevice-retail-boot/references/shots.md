# Boot evidence: judge every boot by pictures

The user treats a boot read from logs alone as running blind. For every boot:

- While the process is alive, capture the real window:
  `computer_use(action="capture", app="kyty_emulator", mode="vision")` (load the tool with
  `tool_describe`). It shows the title image and the user's overlay (FPS, frame-time graph), so it is
  also the check for pacing work. Take one during the intro video and one during loading. A capture
  after the process died is black and proves nothing: time captures from the log (wait for the
  process, then N seconds), and say so when a capture was taken too late.
- The title-frame PNG (`SHOT_AT` in `tools/boot/boot-only.sh`) is the frame before the window copy,
  so it does not prove what the window displayed. After the first boot of a session grep the log
  for `title PNG disabled`: a wrong trigger variable name disables capture silently (the runtime
  wants `SKYLINEVICE_CAPTURE_TITLE_PNG` plus `SKYLINEVICE_CAPTURE_TITLE_TRIGGER_FILE`, both fresh
  absolute paths).
- A capture by app name can return 0x0 while the process is alive: take `list_windows`, then
  capture with `pid` + `window_id`. Never call `list_apps` (200 KB result).
- A freeze that starts at the `recorded one-shot title PNG` line with no `saved title PNG` after it
  is the capture itself (readback on the frame thread; fixed on integ b8e25a5d). In older logs a
  watchdog stop (`0847C55A` / `08ADAB70`) about 30 s after a capture is that defect, not a title bug.
- `tools/boot/flow-check.sh <prefix> <plan>` gives intro frames and audio peak per second plus a
  thread dump on a stalled log; `audio-peak.ps1` writes decimal commas (convert before awk). Other
  kanban workers build at the same time: a slow intro (15-20 fps) next to a running rustc is load.
- `tools/boot/capture-window.ps1` (PrintWindow) returns black for the Vulkan surface: not evidence.
- When the user reports what the window shows (black screen, no audio, uneven frame times), that is
  the fact. Find what differs in the boots they watched (a hot-path probe, a merged branch) before
  answering from logs; a probe on every heap free stalls loading and looks exactly like a black,
  silent loading screen.
- A thick frame-time band with FPS just under target means present pacing is quantised to the
  display refresh. Read the display mode before the code
  (`Get-CimInstance Win32_VideoController` CurrentRefreshRate): a vsync-locked interval only works
  when the refresh divides the frame period; otherwise pace on the CPU with absolute deadlines and a
  non-blocking present mode.
- Report a boot as: what the captures show, how far the log got (lines, effects served), how it
  ended, and which of today's fixes the log proves were exercised. A fix whose path the boot never
  reached is "merged, not exercised".
