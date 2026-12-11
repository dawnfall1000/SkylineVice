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

## Open question

Where the 13 released nodes went between release (`00796190` zero-count collection into
`list+1112+528*lane`, then `EnqueueRetailSchedulerLaneEntry 00727720`) and the rings, given
that the main-thread pump publishes the current batch only after the outer credit of the
previous one (stall-c354748.md row 31). Next read: the pump's local list and the
`list+1112` per-lane collections of the retiring worker, and the predecessor of row 84.
