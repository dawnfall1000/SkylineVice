# PS5 retail first-boot flow selection (r54-p1)

Static walk on a private IDA copy and the ELF (sha256 8864ed04…679a). ELF VAs. Evidence classes: **static** (decompile/xref), **observed** (menu-x1 capture), **value** (needs a live read). Gate rows: `target/census/r54-gates-p1.tsv`; init-mode table: `target/census/r54-p1-init-modes.tsv`. Builds on `docs/history/ps5-lifecycle-walk.md` (r53-w3).

## Result in one paragraph

The "flow director cluster" (06565930, 06573070, 0535AD90, table 0C047B70) is the **save-game system**, not the menu selector: `SARC%04d` names, 16 slot records of 200 bytes at 0C047B70 (+8 = stage id), 312-byte slot info at 0C045470. The first-boot flow is chosen by the **game mode session** object `[0DCECDE8]` (496 bytes, created by startup row 0x2DBCCA75 → 0555DEA0). Its mode-8 init (state 13) runs `03DAEDD0`, which requests the start-content URL `americas://Story000/startContent?MODE=Current&NEWGAME#Code` (NEWGAME dropped and the load path armed when `[0A6B8188]==1` and save count `[0C31F5E8]>0`). The stage id is 1 throughout first boot: `[0A6B8188]`, `[0A6B8184]`, `[0A5F236C]`, `[0A921E64]` are all 1 in `.data` and only rewritten to 1 on this path. The UI root 01A1FFA0 is reached from the regular render callback on every frame, independent of the game state; what the main menu adds is records in the active ordered UI bank.

## Order of events (main thread)

| step | site | what happens | inputs | satisfier | evidence |
|---|---|---|---|---|---|
| 1 | 03022B50 | g_retailGameState=1, [A5F236C]=1, [AFAD5F5]=1, [AFAD5F4]=1 | — | startup job (0449DBD0) | static |
| 2 | 0449A460 st1→3 | — | — | stock | static |
| 3 | 0449A5C9 st3 | wait clock record D83BB00+0x58*idx+0x18 ≠0, then 0449B3E2 st=4 | clock record | regular-callback clock writer (r53 G-W3-09) | static / value |
| 4 | st4 | sysmodules 26/132, sceVoiceStart(0) (any result) → st5 | provider answers | AnyPS5 (w4) | static |
| 5 | st5 | ring record C043000 → [0C0430B0]=2 → st6 | — | stock | static |
| 6 | 0449AA30 st6 | while [0C0430B0]==2: usleep + 0449B9B0 | ring consumer 06574F70/065751F0 runs inside 0449B9B0 | self-pumped on main thread; handler 065901C0 state 0 writes 3 | static |
| 7 | st6 exit | [AD94DF0]=([0C0430B0]==3); [A5F236C]=[A6B8188]=1; st=13 | — | — | static |
| 8 | st13 0449BC20(1) | 08C01D50 mode 4; 03FC4EE0(1); mode 8 → 0555D160(8) → 03DAEC30 → 03DAEDD0 | [0C31F5E8] at 03DAEE38 | boot save enumeration (065901C0 → 06572760 → 0656D5B0, sceSaveData via p4) | static / value |
| 9 | 03DAEEDC | 0555D4D0(session, modeHash, NEWGAME, 0): record copied to +0x60/+0x40; +0x7C 7→0 | mode table lookup | stock | static |
| 10 | st13 waits | scheduler object 0xBAAB6434 state, clock C38C870, then while [0C0430B0]==3 (0449AF32) → 05309730(3), st=0 | job completion 4/5 | 065901C0 state 1 | static / value |
| 11 | stage-three frame | 01848C99: [+0x1B3] is 0 from the constructor (03979830 qword +0x1AC=0x01000000) → normal frame | — | — | static |
| 12 | 01848F82 kind-1 list | 0555E500 case 0 → 0449BF50(1, 0) at 0555ECBE: modes 0x10/0x20, 06565930(8) save-system reset, [AD94DB8]=2; +0x1B0=1 | — | stock | static |
| 13 | 0555D160(0x10) | +0x7C = 1 (record found, prerequisites met; 0402CAC0), 8 (pending) or 9 (missing) | record table E7C3560 | stock | static |
| 14 | 0555E500 case 1.. | launch hash, optional ring load job, 041EB4B0(13); case 2 → g_retailGameState 11; cases 3–7 transition object [0DCECDF8] and scheduler pumps | see gate row 0555E520 | stock | static / value |

First-boot init modes 0x10/0x20 come from step 12. Game states 7/8 need `[AD94DB8]==2` (only 0449BF50 sets it) and state 14 has no writer, so neither runs first.

## Keyed init dispatcher 08C01D50 (closes w3 0449C820)

- Entries: 56-byte records at `[AD94C70]` (+0 init fn, +8 shutdown fn, +0x18 mode mask, +0x1C worker mask, +0x20 shutdown mask, +0x24 hash). Registration `037D2CA0(fn, hash, worker)`, current mode mask = HIDWORD `qword_AD94C60`, group order = LODWORD.
- Per-mode lists hang off `AD94D88` (03731150). Registrars: 037D1B40 (0x10: 8 entries, 0x20: 215), 037D2DF0 (4: 37), 037D30F0 (8: 69). 037D5130 fills the separate shutdown list AD94D90.
- **Mode 2 has no registrations**: `08C01D50(&AD94C58, 2)` at 0449C820 finds no node and returns. 0555D160 and 04A30080 still contain mode-2 branches, but those branches are dead on this build.
- Direct-call console reach per entry is in the init-mode table. Bounded closures reaching AGC: mode 4/8 RenderRow181WaterCallback 0650C910, 040EC790; mode 4 InitializeRetailModeSelectedImOwner 02D60100; mode 0x20 RenderRow181TerrainCallback 0643D700, CreateRetailCameraShellsForMode 036DC7C0, 040EC790. 54 entries hit the 4000-function cap through shared helpers and need the sink-aware census.

## Edge to the UI root 01A1FFA0 (static, both routes)

`RenderRetailRegularCallback 0113C130 @0113D118 → RenderRetailOrderedUiOrMovie 031B6BA0` → if `g_menuSlideshowActiveByte != 1` → `DrawOrderedUiRecordBanks(1) @031B6DB6` → record vtable+0x30 (`OrderedRecordSlot30Wrapper 051E23C0 @051E23FC`) → `018E48C0 @018E495B` → `SubmitRetailUiMovieCaptureToRenderer 018E4A50 @018E4B7D` (only when its a3==0) → `RenderRetailTypeOneUiViewportContent 00512B40` → `@00513490/0051382D 005126D0 @005128DD → 01A1FFA0` and `@00512F1B/0051344A/00513704 ProcessRetailUiOrderedPrimitiveRing 00513D50 @00513FC3 → 01A1FFA0`. Records are drawn when +0x10==1 and +0x11==0, priority ≤9999 first, then ≥10000. The bank is published by `PublishRetailOrderedUiRecordBank 01751090`. menu-x1 observed the tail `00512B40@00513495 → 005126D0@005128E2 → 01A1FFA0`. The `0524F7B0 → 018E4A50` call passes a3=1, so it never reaches 00512B40.

## Open cut

The menu movie is identified only by hash, and the scripts or UI load it. The exact next cut is the producers of OrderedRecordSlot30Wrapper-class records that reach `01751090`, plus the first frame with a nonzero `RetailOrderedUiRecordBankCounts[[0AFAA0E4]]`, correlated with `[[0DCECDE8]+0x7C]`.
