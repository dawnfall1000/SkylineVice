# Retired Kyty audio layer removal — t_f4f902a9

> Implementation-phase snapshot. Current architecture: [native PCL / SDL3](README.md). Current executed results and outstanding gates: [QA verification](verification.md). Historical NOT RUN statements below describe that phase, not later QA.

## Implementation handoff

The deletion branch includes migration commit `17617bd12ed46ddf79d8f2112f386dffee8db638`; all 61 title audio imports remain redirected to `sv-audio`. This is the **removal/build phase**, not certification of audible playback or cross-platform parity. The pre-created QA task `t_03397fcb` owns those gates.

Removed **36 tracked files**: 28 production source/header files and eight old-layer internal test sources. The inventory includes output/input, spatial rendering, AJM decoder headers, ACM, AvPlayer, Voice, NGS2, DualSense audio transport/haptics and the retired test directory. Removed nine CMake targets (the spatial library plus eight test executables), their links, CTest entries, aggregate-test dependencies and Windows/macOS/Linux workflow target/filter references.

Removed audio-only **OpenAL Soft, LibAtrac9 and C Opus** configuration, fetches, install rules, include/link settings and compiler workarounds. The two vendored submodule pins and declarations were removed. The native Rust Opus decoder is a different, live dependency and is retained.

**Keep SDL3 and FFmpeg.** SDL3 still serves base window/input, the system trophy sound and launcher preview; FFmpeg still serves base video/font and launcher preview, while native AvPlayer separately loads FFmpeg 7.x shared DLLs. No dependency checkout belonging to another worktree was deleted. Vendoring comparison ignores nested dependency Git checkouts left behind by old builds instead of treating ignored caches as vendored source.

Removed the old microphone/output/3D CLI options, config fields/getters, persistence and launcher widgets, plus the dead base underrun metric. Native audio settings remain in `sv-audio`. Shared controller color, vibration, volume and keyboard assignments remain intact. The controller fixture now observes SDL rumble instead of the deleted audio-haptics helper, including 16-bit motor scaling and original observation-window resets. Its standalone no-trace-session sink permits linking against the existing common assertion code; assertion failures still abort.

`tools/kyty/patches/0012-remove-retired-audio.patch` records the deletions and edits **after** migration patch 0011. Earlier patches are intentionally retained: they reproduce the pinned upstream tree before its migrated layer is deleted. Historical audit pages are explicitly marked as snapshots. README and current migration documentation describe native ownership.

## Verification actually performed

| Check | Result |
|---|---|
| Fresh Windows x64 Release configure/dependency acquisition and `kyty_emulator` compile/link, private `target/audio-clean/kyty`, initially `-NoPkgFs` | PASS; no reused Kyty objects/build directory |
| Enable default package support, freshly build `sv-pkgfs` in private `target/audio-clean/cargo`, rebuild/link the same Kyty configuration | PASS |
| Compile/link `controller_settings_tests` against the removed-layer tree | PASS; binary **not executed** |
| `py -3.12 -B tools/kyty/check-native-audio-removal.py --build target/audio-clean/kyty` | PASS; retired paths/targets/dependencies absent from source and generated Ninja graph, including hidden CI sources |
| `py -3.12 -B tools/title-startup/tests/av/check_native_audio_migration.py` | PASS; 61 imports, exact bridge preflight, zero old-layer source references; scanner now includes `src/libs` too |
| `py -3.12 -B tools/kyty/vendor_kyty.py check` | PASS after regenerating patch 0012: pristine d3e3251 + all 12 patches equals vendored sources |
| Launcher `.ui` XML parse | PASS |
| `git -c core.whitespace=cr-at-eol diff HEAD --check` | PASS |
| Independent read-only deletion review | Identified launcher/controller/checker issues; corrected before handoff |

The first standalone controller link exposed an existing `common` assertion dependency on `SvTrace::Flush`; the fixture's absent trace sink was made explicit, and the final link passed. Compile logs contain existing codecvt/getenv, stack-address and enum-switch warnings outside this removal. No removed-file/dependency warning was observed; this is **not** a warning-free whole-project claim.

Logs and machine-readable evidence are under `target/audio-clean/`; the handoff attaches the verification JSON and this report. Builds were private, with no overwrite of the integration boot DLL.

## Remaining QA / operator work

- **Not run:** runtime/device/title tests, complete Rust test execution, full C++ test execution, Debug matrix, optional Qt launcher compilation, Linux/macOS builds or hosted CI. The upstream workflow lists were updated, but this Windows worker cannot claim those platforms pass. Existing runtime risks in [migration status](migration-status.md) remain in force.
- QA must compile the optional Qt launcher and exercise retained controller preferences/preview, then run `controller_settings_tests` and native audio tests. Review checked the launcher edits statically; XML validity is not Qt compilation.
- Rebuild matching arena/bridge/plan, stage FFmpeg and run the existing audible playback/pause/resume/shutdown/reinitialize checklist. No audio parity result is claimed here.
- `AGENTS.md` still contains its pre-migration statement that audio uses the executing base. Its correction hit the protected-instruction approval gate and was **not applied**; the worker did not bypass the gate. An operator-approved correction is needed. The current README and audio migration pages give the actual ownership.
- Retired identifiers remain intentionally only in historical audit/migration records, the reproducible patch series and negative regression-check inventories. The native boundary still uses console import names because those are the title's ABI, not retained Kyty implementations.

## Reproduction

```powershell
pwsh tools/kyty/build-kyty.ps1 -Build target/audio-clean/kyty -Deps target/audio-clean/deps -CargoTarget target/audio-clean/cargo -SubmoduleCache D:/SkylineVice/third_party/KytyPS5 -Glslang <glslang.exe>
py -3.12 -B tools/kyty/check-native-audio-removal.py --build target/audio-clean/kyty
py -3.12 -B tools/title-startup/tests/av/check_native_audio_migration.py
py -3.12 -B tools/kyty/vendor_kyty.py check
```

The local source-cache path is only a build acceleration option; omit it to fetch pinned dependencies. Do not copy old audio dependency directories back into the build configuration. Run the downstream QA matrix before making the final all-target or playback claim.
