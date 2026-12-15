# AJ: wind-tree shadow caster GPU hang (evidence so far, diagnosis open)

## Per-draw checks for 0-6682

Use the normal staged boot with `SKYLINEVICE_GPU_BREADCRUMBS=1`.
Set `SKYLINEVICE_DIAG_TREE_PACKETS=all` for the buffer copies,
`SKYLINEVICE_DIAG_TRUNK_MARKERS=1` for a completion marker after
each issued trunk draw and `SKYLINEVICE_DIAG_WIND_LANES=1` for the
shader probe. Keep the 1-6423 omission only for comparisons with City97.

The marker mode ends dynamic rendering before the next issued draw,
stores the D16 atlas and waits for earlier commands before the marker
fill. The next draw waits for the fill and reloads the same atlas.
This changes timing. The original batched path remains the default.
The probe samples X groups 0 through 5 at Y=Z=0, using 128 lanes and
four words per lane. Its 12 KiB allocation belongs to one draw.

Run `py -3.12 -B tools/boot/caster_readbacks.py <log>` for marker IDs
and `py -3.12 -B tools/boot/wind_groups.py <log>` for each draw and
group. Match the material, frame, draw and pipeline before comparing.
Legacy headers omit groups_cap and cover only two groups. An untouched
sixth group is expected for a five-group draw. Progress 2 records a
wave exit at 1F6Ch, before the later loops at 2A9Ch and 2C38h.

### City98 retirement and paired selection

The four generic reports all sampled draw 0 at generation 450. All
2,496 changed lanes showed exit, 1,923 had both the word and its low
byte, and the maximum observed bound was 1. This covers the sixth group
but misses the second draw in the City97 pair.

The next recorder keeps the generic budget and separately samples the
first two-packet trunk batch whose copied rows are [5,1,1] and [6,1,1]
in order and whose two individual completion words match at retirement.
Look for `pair=5+6 markers=both` on both headers. The retained leases
cover the indirect copies, markers and lane buffers. This sample proves
the counts and completions in that recording. Cross-run identity still
requires the program, drawable and material comparison.

The header lists (relocated binding, pushed byte stride, bound byte
range). For this 0-6682 link, wind_groups.py checks the largest sampled
v73 at 19B0h using the four-dword fetch end v73 × stride + 16 at
binding 17. Missing or ambiguous stride information gives an unknown
extent. The check cannot validate accesses at other instructions.

## City100 paired completion

All four 00938B10 texture records resolved through mounted views for
B228 through B231. No missing shared plane was reported. At generation
422 both marker words reached C0576682h for the two trunk_wind pass-37
draws with five and six groups. The drawable was 10904EA9F50, model
10904EAF400, materials 10904EAF2C0 and 10904EAF300. Binding 17 had
stride 80 and range 16,400 bytes in both. All probe rows stayed at
the sentinel, leaving v73 and the fetch extent unknown. The four generic
reports from generation 423 did contain lane observations. These are
different draws. The split rendering scopes, GPU markers and modified
shader change execution, so the City97 loss remains open.

The separate standard_uber_4lyr_dpm_dfm_dm_hbb pass 23 refused VS5146
binding 11 at USER[2]+4E0h, semantic BC851C9B. Its live B199 image was
R16_UINT while reflection declared Float. Bindings 17 and 19 selected
records for B248 and B249 which the generic resolver left as Stock.
The follow-up uses an unsigned component hint for the pinned 0-5146
direct shadow variant and requires that type in the scene reader. The
fixed texture reader follows the engine override at 0094054F and the
selected texture at 009406B1. It must match the worker's existing view
before looking up the mounted backing. Mounted pass validation confirmed
the relocated unsigned descriptor. Runtime draw verification is pending.

## City99 selected ripple records

The 140 s comparison reached generations 386 through 393. There were
no retired wind observations. Six log lines contained both 0-6682 and
a Stock graphics table result. Those lines can describe the same
omission. The selected trunk_wind pass 37 reported these four failures
before the image array and count claims could be consumed.

| Graphics slot | Binding | USER[2] byte offset | Dword | Role |
|---|---|---|---|---|
| B230 | 25 | AE0h | 348 | sampled 2D |
| B229 | 26 | 860h | 268 | sampled 2D |
| B231 | 28 | AA0h | 340 | sampled 2D |
| B228 | 29 | 800h | 256 | first image of the ripple bank |

The mounted main archive rows for effect 822, pass 37 confirm these
four read-only float images. Binding 17 is USER[4]+0, a storage buffer.
The failed plan reported stride 80 for that binding. Since the draw was
omitted, the plan alone cannot establish what a completed draw used.

The shadow reader already recovers an empty table from the 00938B10
publication. A populated record can remain Stock when the generic
resolver has no native view. In that case the reader now matches the
live semantic against the four direct publications, verifies the exact
selected +28h view, and asks the fixed texture owner for the backing
and lease. A stale record, token, ambiguous semantic or incompatible
image cannot fall back to another texture. The real array and count
remain mandatory. The binding table is unchanged.

## City97

With the diagnostic 1-6423 omission still active, generation 467 reached
caster marker #173 for mesh 0-6682. Readback #174 has indirect groups
[5,1,1] and [6,1,1] for trunk_wind effect 0x336, technique 37, variation 0,
mesh 0-6682 only. The two materials 108D1C3F2C0 and 108D1C3F300 share
drawable 108D1C39F50 and model 108D1C3F400. Packet copies #175 through
#220 contain data. Marker #221 remained FFFFFFFF. The report had zero
queue checkpoints. This bounds the next comparison to a two-draw batch
without identifying a failing draw or proving a stage-wide failure.
Local source in target/ps5-kyty-city97.log.err.

City90, generation 438, has the same technique, stage and group counts
between reached marker #161 and unreached #186. Its #163 through #185
cover only the first material. Match by binding and role across runs,
since the allocation addresses changed. Of 23 first-material records, 13
match across runs in both description and sampled words. Binding 1
(dword 2, field 116) changed range from 7120h to 7218h.

Within City97 the two draws have 21 matching records out of 23. Binding 0
(dword 4, field 8) has ranges E60h and 1150h, starting with 80000005h
and 80000006h respectively. Binding 2 (inline dword 8) has ranges 3880h
and 4BA4h. Follow these two resources separately when checking the
mesh shader's per-draw reads. Equal sampled words cannot establish equal
contents outside the copied prefix.

Binding 17 (USER[4] field 0) spans 4010h in both City97 draws.
The 550h span belongs to binding 18 in these packets. The historical
stride-16 check in wind_lanes.py uses the City10 range and cannot
establish a City97 out-of-range fetch.

## Facts
- Device loss (nvlddmkm event 153, GPU timeout) right after the first world present in most boots. GPU breadcrumbs (opt-in `SKYLINEVICE_GPU_BREADCRUMBS=1`, per caster batch indirect-row readback) put the stop inside the draws of one shadow caster batch: `trees_standard_wind` (effect 0x326, mesh stage 0-6471) / `trees_camera_facing_wind` (0x31e, 0-6401), pixel 1-6423 (live2l, live2n, live2r, same drawable/batch). Task counts sane (7, 1).
- `SKYLINEVICE_DIAG_SKIP_CASTER_STAGES=1-6423` (diagnostic bisect) removes the loss: live2s, live2u, live2w present 1..20 world frames without device loss.
- Buffers bound to the first tree packet (live2v readback): binding 18 (USER[2]+0x110) offset 0 = 2, offset 0x11c = 2; binding 0 (USER[4]+0x40) dword0 = 0x80000001 (counts 2 x 1); binding 17 (USER[4]+0x0) float rows (dword0 low bytes mostly 0, arbitrary for float data).
- Static analysis (Explorer, `scratch/shader6423/`): lowered 0-6471 SPIR-V has no barrier in non-uniform control flow and every loop terminates. 0-6471 adds over 0-6442 (non-hanging) a waterfall (ISA 0xcac..0xce0, up to 64 iterations x 8 barriers per wave) and loop 71 (ISA 0x1bec..0x2170, `v_cmpx exec, s88 < v80`, v80 = low byte of binding-17 dword0 at element `cvt_u32(255*v32+0.5)`, up to 255 iterations of a ~5.7k-line, 8-barrier state-machine body), module 2.4x the size.

## Working hypothesis (unconfirmed)
Not an infinite loop: a timeout from the emulated wave64 state machine running the long loops (loop 71 bounded by 255 per lane, depending on `v32`, a vertex attribute) over many workgroups. If `v32` is mis-decoded, `v80` reads arbitrary float low bytes (up to 255).

## Next measurements
1. Read back per-lane `v32` / `v80` for a tree packet (or the vertex attribute feeding `v32`: binding 2 inline vertex buffer, element format from the stage's fetch) and compare with stock semantics (bone/influence count expected small).
2. GPU timestamps of one tree draw (`SKYLINEVICE_GPU_TIMESTAMPS`) on a frame where the draw completes, to confirm the duration class.

## City8 and City9 update, December 15

Both boots still lost the device with the existing diagnostic omission of 1-6423. The last registered caster group copy with non-sentinel data in both reports is trunk_wind pass 37 (main effect 822, mesh stage 0-6682, two groups). City8 frame 529 reported row #71 and City9 frame 425 row #67. Registration order alone cannot establish GPU execution order. Both reports have zero queue checkpoints. Use `py -3.12 -B tools/boot/caster_readbacks.py target/ps5-kyty-city9.log.err` to separate caster triplets from the opaque tree packet words. The largest observed indirect group count was 1514 in X and 1 in Y and Z. The old summary counted packet words as group counts.

The mounted mesh stage SHA-256 is `c36964034cfaac847b41c5b9573e726f4a4b41e3f2d6deb44e601b830413de5c`. PC B2C loads the buffer descriptor at +110h. The loop at 1274h consumes the +11Ch count read at 1198h with 60-byte stride. The 1428h loop consumes the count at +0 read at 13B8h with 90h-byte stride. At 19BCh the lane bound is the low byte of v15, compared at 19D8h against s98. These bounds describe the shader code and need live values.

With GPU breadcrumbs enabled the driver records packet inputs and writes a marker after rendering batches containing issued 0-6682 draws. The marker uses an all-commands dependency and a coherent host-visible destination. An unchanged sentinel only means the marker was not observed. It does not locate a fault by itself.

### City10 result

With the same diagnostic skip, generation 1344 reached the sampled presentation route. The device was lost at frame generation 447 with zero queue checkpoints. Of 6,445 readback batches, 71 indirect group rows and 488 packet rows showed GPU copies. The last registered group copy was #71, 0-6682 with [2,1,1]. Its packet inputs were copied before the pending marker #95. None of the 103 post-render markers was observed. This narrows the failure window without excluding other in-flight work.

Binding 18 had range 550h. The words at offsets 0 and 11Ch were both 2. Binding 30 had 120h bytes for two 90h records. Binding 39 held 3. Large ripple counts cannot explain this packet. The remaining variable bound at PC 19BCh comes from a buffer load at 19B0h, not directly from the float multiply-add at 1998h. Follow USER[4]+0 through the descriptor loaded into s72 at B14h, the index in v73 and the low byte of the fetched v15. Binding 17 had range 550h. Capture its actual stride, per-lane indices and fetched words before attributing the timeout to this loop. The old diagnostic only captured the first 200h bytes.

### Wind lane probe

Set `SKYLINEVICE_DIAG_WIND_LANES=1` with `SKYLINEVICE_GPU_BREADCRUMBS=1` at process startup. This adds a private 4 KiB storage buffer to each instrumented caster draw of mesh 0-6682 (FNV-1a64 bfb652553ec23787). The shader records the first two X workgroups at Y=Z=0. At PC 19C4h, active lanes store v73, v15, v71 and progress 1. At PC 1F6Ch the wave stores progress 2, including lanes inactive at the bound. A wave exit does not establish completion of a draw. The probe leaves the loop and the title descriptors unchanged.

Run `py -3.12 -B tools/boot/wind_lanes.py target/ps5-kyty-city11.log.err` after device loss. Inspect the preceding wind probe header to identify a specific draw. The summary combines observations across draws. A word of FFFFFFFFh is indistinguishable from an untouched sentinel. Missing writes on device loss cannot establish which instruction failed. The index check assumes a 16-byte stride and the observed City10 range, pending verification of the live stride.

### Retired draw evidence

City11 advanced past generation 427 without the earlier immediate loss. The loss-only dump therefore gave no lane data at this checkpoint. The next build also prints the first four changed buffers when their recording leases retire. Capture uses the same decoder. An abandoned recording with unchanged words consumes no report budget. A retirement line by itself does not prove a specific draw reached the display. Compare its frame key with the submitted and acquired output. The bounded readback registry now evicts from a deque without shifting 8,191 retained records per insertion.

### City12 retired probe results

The first four changed buffers came from trunk_wind pass 37 at frame generation 427. Group zero recorded 512 bounds and group one recorded 168. All 680 low-byte checks passed. The highest bounds were 1 and 2 respectively. All 832 changed rows showed exit, including 152 rows without observed bound data. This sample gives no evidence of a long loop at PC 19C8h. It cannot exclude a different workload or another shader. Fifteen group-one indices were at least 85. The 550h range came from City10 and the 16-byte stride remains hypothetical. Neither proves an out-of-range fetch on these City12 draws.

The run kept the 1-6423 diagnostic omission. Do not attribute the lack of an early device loss to the probe. The intervening build changed shader code, scheduling and the draw mix.
