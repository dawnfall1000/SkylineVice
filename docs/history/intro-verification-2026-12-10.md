# Intro sequence verification, 2026-12-10 (kanban t_35948333)

No code change was needed: the intro already plays on `integ/r267`. This run added the two checks
the diagnosis report (`docs/history/boot-state-2026-12-10.md`, branch `wt/t_c5d819b3`) left open,
audio and skipping, using the existing plan `r435b` (nothing rebuilt).

| Check | Result | Evidence (gitignored `target/`) |
|---|---|---|
| Movie plays start to finish | 450 of 450 frames in both boots, no refusal, no fault during playback | `ps5-kyty-intro-3594.log.err`, `ps5-kyty-intro-3594s.log.err` |
| Picture | correct colours and orientation, 3840x2160 title frame | `intro-3594s-frame.png`, `diag-c5d8-shots/2-intro.png` |
| Sound is produced | session peak meter 0 on the landing screen, 0.03-0.30 for about 13.5 s, fades to 0, then loading music rises | `intro-3594-audio.tsv` |
| Hand-over at the end | loading artwork follows without a stall (window capture ~5 s after the last movie frame) | window capture, boot summary `intro-3594.out` |
| Skipping | not supported by the title: cross, circle, options, triangle and square pressed every 2 s during playback, all 450 frames still decoded | `intro-3594-skip-input.txt`, `ps5-kyty-intro-3594s.log.err` |

Limits: the peak meter proves the process renders sound for the length of the movie; nobody
listened, so it does not prove the sound is the right track or in sync. Touchpad, shoulder buttons
and sticks were not tried as skip inputs.

Commands (from `D:/SkylineVice-wt/integ`):

```bash
pwsh tools/boot/audio-peak.ps1 -Seconds 75 -IntervalMs 250 -Out target/<prefix>-audio.tsv &   # starts sampling when kyty_emulator appears
SKYLINEVICE_NATIVE_JOBS=1 BOOT_SECS=80 SHOT_AT=20 bash tools/boot/boot-only.sh <prefix> r435b
```

The boot still ends after the intro at ELF `05308D8F` (general boot, blocker 1 of the report).
