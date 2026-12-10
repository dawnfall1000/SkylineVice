# Native audio migration status (t_69241f05)

## Implemented, not runtime-validated

The attach plan now imports the 24 `skylinevice_native_audio_out*` exports and calls
`install_native_audio` alongside `install_native_ampr`. New imports are appended after
all existing entries, preserving their indices. The PLT installer redirects all 24
AudioOut/AudioOut2 entries together. This covers all 58 device-output call sites in the
audit, including initialization, context and port teardown, and movie audio output.
No Kyty source was deleted or altered.

The migration changes only the Python plan generator; the native owner and DLL exports
are inherited unchanged from `1e33b8df`. Regenerate the plan and use its matching arena
DLL before expecting native output; existing plans are not changed by this patch.

## Verification performed

- `py -3.12 -B tools/title-startup/tests/av/test_ps5_native_audio.py`: passed.
  Seven boundary checks cover the carrier bytes and available retail ELF, all audited
  device call sites, SysV export declarations, emitted IAT thunks, rejection of a wrong
  GOT target, and exactly one installer call in the real attach plan.
- `git diff --check`: passed (Git reports the existing Windows LF/CRLF conversion warning).
- A source scan for `Libs::Audio`, `libs/audio`, `libs/spatialRenderer`, `InitAudio_1`,
  `InitAudio_2`, and `InitVoice_1` was rerun under `third_party/KytyPS5/src`. It is **not
  clean**: emulator.cpp includes `libs/audio.h` (line 21) and initializes its lifecycle
  (line 116); libs/libs.cpp declares and calls `InitAudio_1` (91/122) and
  `InitVoice_1` (80/170). The audio sources themselves and launcher preview also remain.
- No new Rust build, release build, device fixture or title smoke run was performed.
  Parent task build/test results are not a runtime verification of this wiring.
  Workers must not boot the shared title; the integration owner must run the boundary
  coverage gate before the focused smoke run.

## Lifecycle and ABI limits

The existing native owner initializes SDL audio lazily, before opening streams. Closing
ports/contexts releases their streams. It keeps SDL audio initialized for process
lifetime to avoid WASAPI teardown inside DLL/TLS destructors. There is no global
`SDL_QuitSubSystem` migration in this patch, and no claim that the requested full clean
shutdown was verified. Push-mode streams do not install title callbacks on SDL threads.

The installer tail-jumps into SysV Rust exports without changing the stack; stack
arguments (including the seventh legacy Open argument) are preserved. The parent's
warning about possible nonstandard guest stack alignment is still unverified. Do not
claim ABI smoke coverage from the byte-level installer tests.

## Why the task is not complete

The stated acceptance criterion is broader than the parent implementation. The audit
has **61 imports / 122 call sites**; the supplied native owner replaces **24 imports /
58 call sites**. **37 imports / 64 call sites** still use AJM, ACM, AvPlayer and Voice
on Kyty. The TSV also contains one no-call-site row for `sceVoiceStart`; it is not an
extra call site. Removing `InitAudio_1` would unregister services the title still needs.
Removing its lifecycle or declaring the layer unreferenced would not migrate those
consumers.

The audit's `PCL` interpretation is also still explicitly unconfirmed. This patch
continues the parent's interpretation (engine PCM through native SDL3), not a newly
identified PCL API.

Before the deletion child can safely run, the task owner must either explicitly narrow
the scope to device output while retaining the other services, or provide native
replacements for the remaining imported services. The broad no-Kyty-dependency goal
cannot be satisfied by deleting registrations or returning fake codec results.

## Integration-owner smoke checklist (not run)

1. Run the required renderer boundary-coverage gate and integrate the entire ready batch.
2. Build the Windows x86-64 arena DLL and regenerate the attach plan from this branch.
3. Run normal title startup windowed with unattended input; capture the actual window.
4. Check native Initialize/Create/Advance/Push logs, a real SDL playback stream, nonzero
   PCM, and audible intro/menu output. Nonzero PCM alone is not proof of audibility.
5. Exercise pause/resume, verify queues/cadence, then perform normal title audio teardown
   and verify all native streams close without callback or submit races.
6. Record output device, sample rate, settled channels, latency and underrun/stall counts.
7. Do not release deletion of the whole Kyty audio layer while any of the 37 retained
   imports or external source references above remain required.
