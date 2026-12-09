# chunk12 narrative (7 functions, read-only)

## Context layout (renderer ctx = fs:[-0x28]/fs:[-0x28-..] object; all offsets observed in these 7 decompiles)
- +0x10 current shader/technique record ptr; +0x20 u64 dirty mask. Slot id u16 s: group g=s>>2, lane=s&3; dirty bit `1<<lane` (resource ptr), `16<<lane` (second set at +14784+8g), `4096<<lane` (constant record).
- +0x40+8g bound resource ptr (resource+0x28 = descriptor storage ptr); +25088/+28800 per-group u16 clear words; +21824+8g -> record desc at +29632+(g<<6) {+8 size/16, +12 u16 flags (|0x10), +24 data ptr}; +56000+8g, +59264+8g previously-bound page pointers (80-byte page entries at RendererLegacyStorageBaseInput/CommandSegmentSize, refcount at page+32; zero -> returned to free list at ctx+74104..74120).
- +74008 ptr to submission accounting dword (bits: low 8 pending, byte1, 0x0C000000/0x0E000000 flags, 0x4000000 in-flight counter); +74020 byte 'dirty/pending' flag; +74125..+74129 frame-progress marker flag ring; +74136 current technique record; +74144/+74152 compute state callback/arg (ctx+0x121A0/A8); +74160 ACB CbContext (begin,end=+74168,cur=+74176,constant arena top +74184 (descending), overflow cb +74192, owner +74200, reserved dwords +74208, segment rec +74224, jump patch state +74232..74264); +75280 DCB CbContext (all DCB imports take ctx+75280).
- SH user-data shadows: ACB +123464 (segment page ptrs +123528), DCB +124584 (page ptrs +124648, min index +124744, +0x1E728); stage tables hang off shader: shader+360/+376 (DCB 2 stages), shader+264 (ACB compute), each {+6 u8 reg, +7 u8 count, +8 u32 base}; shader+246 / +86 user-data base byte.
- Effect object (e.g. g_SrDenoisingEffect@0B3F4650, RetailVisibilityBufferLegacyEffect): +3168 shader table, +3176 selector array (u32 >>15 &0x1FF = technique index), +3184 technique records stride 24 (byte +5 = shader index). Dirty-merge on shader change: compare shader+208/216/224/232 tables and +240..243 stage bytes -> masks 0x1011/0x2022/0x4044/0x8088 | 0x20000 (0x700002F0FF if unequal).

## Findings
- 003EDA30 = ACB twin of PublishTransientShaderConstantRecord(00090520). The console half is only the ACB segment arena + rollover (CbNopGetSize/AcbCondExec/AcbJump/patch). The engine datum is (slot, bytes). 820AE0 contains 7 inlined copies of the same rollover/record sequence plus the DCB path via DcbIf_PublishTransientConstantRecord; 820AE0 itself is engine math (0x180-byte per-view/light block).
- 920B80 and 920E20 are primitives (122 and 45 callers). 920B80 prologue is already hooked per caller. 920E20 is called by water, UI stage and many pass functions; IDA name WaterScalarRangeWriter misleads.
- 855100 (ACB SH user-data) is reached only through the compute-item path (024A0420 build, 0634E710 dispatch, interface slots 14/17) and has no native owner (no cutcensus site).
- 313920: three-way TLS visibility mode; mode 2 is the only place using DcbSetBaseIndirectArgs+DcbDrawIndirect (GPU-written args VA at g_RetailVisibilityIndirectRootsByLane[lane]+0x18, count*32 bytes).
- 921860: two ReleaseMem calls write dword_9E1AD10[8*parity+4] to RendererFrameRecordingBankLabels+... only when the marker flag ring byte is set: frame-progress label, not a draw dependency (inferred).

## Open questions
- qpool d:3292E0 returned a decompile only on second batch; 3292E0 callers/args not walked. DrawSceneBatchBeforeModelGeometryRun@00309B60 was not decompiled; args a1..a6 of 313920 inferred from field uses only.
- 820AE0: meaning of view_record+0x1C (8-way type) and a3/a4 layouts unrecovered; ptx_prerender attribution is from caller-side globals.
- sub_0() calls in decompiles are hooked/unknown indirect calls through qword_A3E9CC0/CC8/C98 slots (not resolved here).
- 'SR' expansion unknown.
