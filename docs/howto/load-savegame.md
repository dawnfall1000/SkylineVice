# Launch the retail title with a selected save

Implementation handoff for `t_198ec132`. This adds the application/boot side; the title remains
responsible for decoding the story save, building/retaining the world, and advancing its own
state machine. It does not create a mock world or reinterpret save coordinates.

## One command

After integrating this branch and the renderer branch and exporting a matching native plan:

```powershell
pwsh -NoProfile -File tools/boot/run-kyty.ps1 `
  -Prefix saved-world `
  -Plan D:/SkylineVice/target/kyty-plan/<plan>.svkp `
  -Arena D:/SkylineVice/target/kyty-plan/<plan>-arena.dll `
  -Elf D:/SkylineVice/_decomp/ps5-retail/eboot.elf `
  -Pkg G:/PS5DumpV1-002/EP1004-PPSA38500_00-GRANDTHEFTAUTO00-A0102-V0102.pkg `
  -RunDir D:/SkylineVice/target/kyty-run `
  -SaveGame D:/SkylineVice/target/kyty-run/_SaveData/PPSA38500/SAVEDATASARC0001/SARC0001
```

Substitute the exported plan name, not a plan from an unrelated binary/build. The existing
launcher checks the ELF hash and symbol sidecar. A package/dump, its original PRXs, the unwrapped
ELF, a built Kyty executable and the matching arena/plan remain required. Follow the normal build
and boundary-coverage gates in `boot-howto.md`; this option is not a way around them.

`-TimeoutSeconds` defaults to **0**: the title stays alive until it exits or the window is closed.
For a bounded QA run, add the desired timeout explicitly. Window/input/rendering continue through
the existing runtime; the launcher does not add a separate frame loop.

Configuration alternative: set `SKYLINEVICE_SAVE_GAME` to the same path. An explicit `-SaveGame`
wins over the environment variable; explicit `-SaveGame ''` disables the environment-selected
save for that invocation. This also works through the existing `boot-only.sh` because
it calls `run-kyty.ps1` and inherits the environment. Without either option, behavior is unchanged.
Paths passed to the PowerShell launcher follow its existing repo-relative convention; absolute
paths avoid ambiguity between worktrees. Quote paths containing spaces.

### Accepted input

- An original **ASAV story container**, e.g. `SARC0001` or a separately backed-up `.asav` file.
- An installed `SAVEDATASARCxxxx` slot directory (the matching container inside is selected).
- The autosave `sce_sdmemory/1000/memory.dat` (or its original ASAV container), whose internal
  name is `SARC0015`; it stays a SaveDataMemory2 save, not a directory the title would skip.

Do not pass a decoded `JSAV`, encrypted `sdimg`, a whole title directory or a decrypted-download
folder. Use `install-decrypted-save.py` first for a chives.dat export. No new decoder is required:
the real loader is the title's own code. The loader task's header checker is reused here.

`-RunDir` identifies the existing **source** Kyty run directory containing the user's valid
`SAVEDATAPlayer` and `SAVEDATASettingsProfileSettings` profiles under `_SaveData/PPSA38500`.
Missing profiles are an error, not permission to synthesize defaults. The selected story
container may live elsewhere; the source profiles still come from `-RunDir`.

## Isolation and lifetime

Each invocation creates a unique `<repo>/target/save-launches/save-*/` working directory. It holds:

- Copies of the real Player and settings profiles, including their metadata.
- Exactly the selected story save, with its original ASAV header and body **unchanged**. For a
  manual slot, the launcher derives Kyty `param.bin` / `blocks.bin` and preserves the header's
  timestamp in host mtimes. For an autosave it pads memory to the title's 2 MiB contract.
- `save-launch.json`: schema 1, `state: prepared`, selected slot/name, original SHA-256, byte
  count, source path, private run path and save root. This is a preparation receipt, **not an
  in-game-success signal**.

Other manual slots and competing autosave memory are deliberately not copied. The selected old
slot therefore cannot lose to a newer autosave or tied install timestamps. For a manual selection,
the title may create blank autosave memory on startup; this happens only in the private copy.
The original saves, their timestamps, and previous sessions are untouched.

The private cwd is passed to the existing Kyty `Start-Process`, including debugger/survey modes.
Save-data reads/writes resolve there through Kyty's real provider. Unique sessions prevent one
launch's selection or autosaves from replacing another launch's live files. Failed preparation
removes only its own unpublished directory. Published sessions are **never automatically deleted**:
world loading is asynchronous, and the title can save again during play or shutdown. Back up any
resulting saves you want to keep outside gitignored `target/`. Only save state is copied:
cwd-relative caches and other non-save sandbox content start fresh and are retained within that
session, so cold-start timing can differ from a warmed shared run directory.

For save launches, native render-job dispatch is set to `SKYLINEVICE_NATIVE_JOBS=1`, replacing the
stock prologue that otherwise writes the absent console context at `08BD2177`. The window defaults
to windowed (an explicit window-style setting is retained) and the existing `input-advance-landing.txt`
advances Continue/intro unattended. An explicit
`SV_INPUT_SCRIPT` is honored and checked for existence; its path is made absolute before changing
cwd. These three save-launch environment overrides are restored on return/error for callers
running the script inside an existing PowerShell session. `-Stock` is not combined with this
native-input fast path. The native-jobs setting is intentionally not left in diagnostic
`0`/`observe` mode: that mode cannot serve the real-save renderer boundary. Its consumer was
verified in the renderer-integration worktree's `abi/startup_frame_graph_jobs_facade.rs`; that
code is a prerequisite of the combined runtime build, not present in the docs-only starting main.

The debugger-timeout branch now terminates only its own debugger/process tree, not every
`kyty_emulator` on the machine. Normal launches retain the existing per-process shutdown path.

## Static selection / load path (not a runtime success claim)

The following was read from the canonical bulk pseudo-C exports and read-only pooled IDA queries.
Addresses are retail ELF VAs. No title state is written by the launcher.

| Stage | Existing title path |
|---|---|
| Story startup selection | `SelectRetailStartupContentMode 03DAEDD0`: condition `A6B8188 == 1` plus nonzero `C31F5E8` sets the candidate Continue branch (`byte_C043070`), then requests the normal game mode. |
| Enumeration | `TickRetailBootSaveEnumeration 0656D5B0` submits `084057E0`; it collects count/error/receipt in `E061970`, `E061958`, `E06197C` and publishes `C31F5E8`. |
| Index normalization | `0656D5B0` explicitly rearranges the 312-byte records by `SARC%04d`, slots 0..15, moving other records outside that range. This is why a sparse set containing only SARC0001 is valid; the launcher must not rename its header to slot 0. |
| Ranking | `06572AD0` scans those sixteen indexed slots and ranks nonempty SARC records using six signed words in `C047B70` (calendar fields inferred); `06590450` calls it with capacity 1. This is more specific than the original recon's assumption that Continue simply uses the search-list order. A singleton avoids both selection mechanisms' ambiguities. |
| Load start | `06590450` formats the chosen `SARC%04d` into `C045230`, starts `C05C058=1`, sets the normal loading game state to 9, then repeatedly calls `06573070(2)`. |
| Real loader | `06573070` owns the title's read/transform/body-expansion pipeline. It calls `06573F20` for size and `06574290` to read into the engine destination; header-flag-dependent stages transform bytes and call `08477270` for body expansion. The exact crypto/codec identities were not needed or reimplemented here. `06574290` selects directory worker `08408E20` or memory worker `08408FB0` according to `SARC0015`. |
| Success/failure | Loader return 0 is success, 1 pending, 2 failure. `06590450` preserves its original failure/fallback path; on terminal failure it resets `g_retailGameState` to 0 rather than entering the world. The launcher never forces a success return or in-game state. |

For new loader work, start with [Zword](zword.md) and check the success, pending and failure paths. Reproduce the original independent Hex-Rays query from an integration checkout with the pool.

```bash
bash tools/ida/query/qpool.sh <absolute-output> d:06573070 d:06573F20 d:06574290 d:044A4F70
```

The existing read-only bulk files include `target/pseudoc/06/{0656D5B0,06572AD0,06590450}.c`
and `target/pseudoc/03/03DAEDD0.c`. Addressable additions are queued in
`../engine/save-launch-names-queue.tsv` for the single canonical writer at integration; this worker
did not edit the database. No signature, ABI, or hook change was inferred from another build.

## Renderer handoff contract

There is no `load(path) -> World` object to clone, convert or drop. The save path is an input to
launch preparation, not a renderer API. After the title loads it, its world remains owned by the
original game-core allocators and streaming lifetime. It drives the normal game loop and hands
native renderer owners the following existing records:

- Render jobs: function +8 and argument +16 in each 48-byte queue record, native dispatch at
  `08BD23B0`; MainView queued thunk `0369E580` / body `0369E590`.
- Camera: the original camera object and constant producers `0196D630` / `011E0630`; no saved
  coordinates or matrices are guessed by this launcher.
- Geometry/materials: the title's draw lists, range 67 and Job 74; title asset/placement identities
  and native streaming leases remain the existing renderer-integration boundary.

The renderer-integration task owns conversions, camera activation and drawing these records.
This task does not replace them with a JSON snapshot or feed an unrelated mock scene. See
`docs/ingame-recon.md` section 7 and the renderer branch's `renderer-world-interface.md`
(under its engine documentation).

## Errors and reproducible checks

Missing/ambiguous paths, JSAV magic, corrupt/truncated headers, unsupported slot names/indices,
empty story bodies, invalid profiles and staging I/O failures stop **before any title process**
with the relevant path/cause and corrective action. A valid header is not proof of a valid body:
body-decoding errors still run the title's original failure handling. The launcher reports a
nonzero title exit with both log paths and the retained session receipt for diagnosis. Existing
user-visible title errors are not suppressed and no game-state success is fabricated.

Headless check of the actual user's selected slot, without a package/ELF/plan or GPU:

```powershell
pwsh -NoProfile -File tools/boot/run-kyty.ps1 `
  -RunDir D:/SkylineVice/target/kyty-run `
  -SaveGame D:/SkylineVice/target/kyty-run/_SaveData/PPSA38500/SAVEDATASARC0001/SARC0001 `
  -PrepareSaveOnly
```

Then use the returned `save_root` with `verify_save_set.py`. This really stages/validates files;
it does not launch Kyty or declare the world loaded.

GPU-free tests:

```bash
py -3.12 -B -m unittest tools/boot/test_prepare_save_launch.py tools/boot/test_verify_save_set.py
```

Verified in this task: **25 tests passed**, including PowerShell argument/preparation/missing-path
cases, single-entry selection, older-slot and autosave selection, byte preservation, untouched
source timestamps, independent repeated sessions and transactional I/O failure cleanup. A real
preparation of the user's `Blood Sweat and Gear` SARC0001 succeeded: **645008 bytes**, SHA-256
`6c9429c841b8afd4e4eddc35b54523f7c8eb3da1c49c39d3da3c36c86add01bf`; read-back preflight reported
one story entry and valid Player/settings profiles. No user's save is committed.

The inherited installed-set test no longer assumes the manual slot stays newest forever: a live
autosave had become newer since the original import. It checks the current timestamp order and
retains deterministic synthetic ordering tests instead of mutating the user's set back in time.

**Integration/runtime validation belongs to `t_0824abed` after both implementation branches land:**
use the documented command with the combined renderer plan, observe the selected save read/load
receipt and normal in-world job/camera activity, capture the real window, move the camera and run
for several minutes. This task did not boot an incomplete renderer batch or claim a rendered world
from a preparation receipt. Known renderer frontier work remains on its assigned branch.
