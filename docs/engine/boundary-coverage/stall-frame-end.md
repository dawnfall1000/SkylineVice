# Frame-end stall after ~1,400-1,600 in-world frames (integ/r267 batch 1)

Status: diagnosis in progress (director). Supersedes the audio hypotheses in
`stall-slot-sema.md` (audio was healthy at every probe-free stall read).

## Live facts (probe-free cdb reads at the stall; scripts `target/r441-*.sh`)

- Main thread waits at `064FE63D/064FE642` (PublishRetailSchedulerCallbackThird) for the outer
  credit of frame scheduler `S=[0x90C354748]` (vtable `0A1B7E90`): `S+0x48 = 0x80000001`,
  `S+0xB0` rows remaining 13 (r441n) / 38 (r441v), 133 rows. Embedded group counters
  `S+0x610`, `S+0x698` are 0.
- Audio output thread alive: epoch `audio+0x1548` advances ~210 grains/s during the stall (r441j).
  Trace-tail "last event" readings were artefacts (svtrace does not flush on kill).
- Stuck rows (r441n sample 1): state `+0xF0 == 2` (reset 08ADC6B0: has predecessors), node
  counter `row+0x70 == 0` (all predecessors released them), never admitted (no worker wrote 4).
  Rows: 84 `0627AED0`, 101-107 `0627EB40..06282030`, 108 `069A9FF0`, 110 `01914620`,
  121 `06290410`, 130 `06292D50`, 131 `06223B30` (render-phase list / view registry tasks).
- Hand-off map: `scheduler-ready-handoff.md`. At the stall (r441v): batch ring `S+0xB8` empty
  (head == tail), no stuck row pending in the bitmap, every lane priority ring empty. Lane 0
  (8 workers) has `weight = 112` = 7 x 16 and workers 0-5,7 `active = 1`; lane 3 weight 16.
  Released rows are therefore in no queue.
- The 7 active lane-0 workers (thread dump r441d) are each inside a node: LodLights
  `063CE4F8`, DeepOcean `0617289A`, particles `081D3940`, job `07D9B6F0` sit in the nested
  worker wait at `08481D3E`; thread 11 runs an audio scheduler (CB25F10) row blocked in
  sceKernelWaitSema at `06696FF1` (slot acquire, 06696F90); thread 13 runs streaming
  `00351FEB`; thread 18 runs the audio mix helper `00ADB657`.
- Staged PE vs stock: the scheduler (`007941E0`, `00796190`, `00727720`, `0079DCA0`,
  `084815F0..`, `08ABE6B0..08AC1000` except the observe-only `08ABF0A2` replay,
  `028A8EF0`, `000E7BC0..`) is byte-identical to stock.

## Later reads (r444 = batch 2a + fixes)

- Graph C is global (extent 4074 rows over all schedulers). r444g: the only in-flight row on
  lane 0 is j3503 = audio command-slot acquire (invoke 06696F70 -> sceKernelWaitSema at
  06696FEC, owner scheduler = audio CB25F10), state 4; its conflict mask gates the pending
  frame row 84 (j4010, 0627AED0). r444f: same shape with other holders (0556F100, 055AD5B0).
- Audio channel 2 (= [CB25F10+0x113C]) at the stall, r444l, three reads over 6 s: cur=1,
  slot1 pending=0 stamp 0x3375 (drained), slot0 pending=1 stamp 0x3376, epoch frozen at
  0x3378. r444k (other boot): epoch advanced 0x3241 -> 0x3476 in ~3 s. So the acquire waits on
  a slot that was already drained, i.e. its semaphore credit went elsewhere.
- Candidate (unverified): two consumers take the same slot semaphore: the scheduler row
  06696F90 and the audio update thread 0834F890 (its own wait at 0834F973 on the slot chosen
  by TLS [fs:0-0x12FC]); a stolen credit leaves the row waiting forever.
- Mix helper thread (r444i) idle in the worker wait; AJM polling hypothesis withdrawn.

- Measurement caveat (r444p): `cdb -pv` suspends the whole process while attached, so any
  "frozen epoch" read inside one cdb session (`.sleep`) is an artefact. Across separate cdb
  sessions the audio epoch and the channel-2 slot stamps advance during the frame stall
  (0x32ED -> 0x351F, stamps 0x32EA/0x32EC -> 0x351C/0x351D): audio acquire/publish/drain keep
  running. The slot semaphore read in r444o (m_count 0, one waiter) is a normal in-window state.
- Working hypothesis (unverified): row 84 is starved, not deadlocked. Its conflict-mask bit is
  held almost continuously by the audio slot-acquire rows (each blocks a lane-0 worker in
  sceKernelWaitSema for up to 3 grains), and selection only reruns on completions; next step is
  to log, over time, the holder set of row 84's bit and the selection scans (svtrace on
  000EFAC0 entry and on the 06696F90 acquire), not single snapshots.

## Job 62 and 64 evidence (r445h through r452a)

The scheduler and audio observations above do not establish causality. The Kyty HLE trace and probes show a separate dispatcher defect:

- In loading/menu mode each frame begins in the regular callback `0113C130` (admission word
  `0AFAEDF0` CAS 0->4, `RunInitialFrameSetup 0318C870` at `0113C923`) and ends in the regular
  wrapper `FinishRetailRegularFrameAndRunCpuTail 01A1E520` (1,372 calls in r451a, word = 4).
- r450b saw admission word 0 at the third callback's mode site, on the same thread as the regular callbacks. A callback-entry sample does not show whether it later acquired admission. r451a saw no native admission marker at finish. The proposed pairing is:
  - **job type 62 = `RunHairKeyBankTransferCallback 06F684C0`** calls `RunInitialFrameSetup` at `06F684EA` (candidate world frame begin);
  - **job type 64 = `RunRetailSchedulerFrameCallbackThird 06F705E0`** is last and is the world
    frame END (Row189 template rotation + copy `06F70870`, `SelectAndActivateIndexedCamera
    01959330` at `06F70ACD`, finish mode `011F5120`, `RunSchedulerFrameCleanupTarget 01A1E5E0` x2,
    `FinishRetailFrameEnd 01A1D7F0` at `06F70B41`, `ProcessRetailDeferredStreamingReleases 002EDA50`).
- The native frame-graph dispatcher (`SKYLINEVICE_NATIVE_JOBS=1`) logged both as "unowned render
  job skipped". Re-enabling both has not yet shown a complete frame. r452a entered job 62 but stopped at `0131FDAA` before job 64. `064FE420` drains the scheduler before enqueuing job 64, so that invocation cannot supply the preceding drain credit. Whether earlier skipped jobs contributed to the watchdog at `0847C55A` remains open.

Fixes (all native, no guards in front of stock CPU code):

| Step | Change | Commit / branch |
|---|---|---|
| type 64 runs stock | head cuts for the null-context sites (`[ctx+0x12124]` stores, `08534EA0` -> `08534EE1` arm), `attach_ps5_third_head.py` | `b0f61189` |
| copy `06F70870` | `RendererCopyRegion 0026A900` with a null context records on the thread's active native recording; buffer roots resolve through the single root front (`startup_prim_rawview::resolve_root`) | `b0f61189`, integ/r267 |
| camera `01959330` | `skylinevice_activate_post_primary_camera`: with no native primary, ops 0-3 do the exact stock selection/activation (index = tls[-0x3F8] + (tls[-0x20]!=0) + tls[-0x144]) | `k/cam64` b7139305, f706ee2f |
| finish mode | refusal now names marker + title word (r451a: marker None, word false) | integ/r267 |
| type 62 + world begin | job 62 stock; `06F684EA` cut to the non-admitted native begin; hair stage selection on a compute-state shadow in the recording scope | `t_4d7717fa` a16e1fba (review open, see below) |

Open (review of a16e1fba, deleg_87d50a15): the type-62 body still has unported null-context
reads: `06F6A442/06F6A47C` `[ctx+0x12200]` (16-byte viewport default compared against a constant;
native value = `sv_frame::renderer_context::CpuDefaults`), the inline C3 old-ref compares
`[rdi+8*slot+0x39C0]` at `06F6E539/06F6E828/06F6E881` (same class as the `009308D0` continuations),
decal stage cuts `03187017/0318702D/03187144-48/03187160/0318718D`, declaration store `03182D66`,
live-context replay of `08542A00`, and the key-bank binding `E639D48/E639E04` publication.
Also open: `0131FDAA DemandSelectedFirstRootForLaterCpuWrite` (inside `sub_131FD30`, called from
type 62 at `06F68538`) hits the blanket UD2 stamp "untranslated root update producers": the three
post-default roots `C036980/88/90` are created by the dedicated native owner
`skylinevice_create_post_default_roots` (cut `039505EC..039506D3`) instead of stock
`CreateRetailStructuredBankRingWrapper 0394FF90 -> 02F3FB60`. Root fix = the recurring migration
pattern: delete the dedicated owner, let `0394FF90` run on the shared bank-ring owners, unstamp the
root map/reader/teardown sites (`0131FDAA`, `01333C28`, `01334099`, `01208295/84AE/8619`,
`06F67EBF` + second/third teardown) and point the native consumers
(`startup_output.rs` ~5442-5598, `native_rotating_rows.rs`) at the shared registry.

## Earlier scheduler question (unresolved)

Where the 13 released nodes went between release (`00796190` zero-count collection into
`list+1112+528*lane`, then `EnqueueRetailSchedulerLaneEntry 00727720`) and the rings, given
that the main-thread pump publishes the current batch only after the outer credit of the
previous one (stall-c354748.md row 31). Next read: the pump's local list and the
`list+1112` per-lane collections of the retiring worker, and the predecessor of row 84.
