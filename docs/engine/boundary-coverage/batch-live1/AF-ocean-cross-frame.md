# Brief AF: ocean inputs written by an earlier frame (cross-frame content provenance)

## Evidence

Boot live2h (`target/ps5-kyty-live2h.log.err`, last lines): frame 1 records the type-17 ocean in full (outer grids 4 dispatches, compute 12, keyframes 60, interpolation 3); frame 2 stops: `type 17 masked ocean failed: CS726 0xff2ed36cd0: ocean input needs a prior spectrum, transform or keyframe writer`.

`water_ocean_record.rs::validate_access` (lines ~24-55) accepts a non-immutable read only when an earlier step **of the same record** wrote that image (`prior` = this job's writers). In frame 2 the stock schedule does not re-run every producer (spectra / keyframes are reused from earlier frames: the grid step list differs per frame), so CS726 reads a transform whose writer ran in frame 1. The image tracker already orders it (same queue, tracker barriers from the last state), but nothing records that its contents are a valid ocean output.

## Change (worktree `G:/sv-wt/AF-ocean`, branch `w/AF-ocean` from `integ/live1`; files `sched/native_mainview/water_ocean_record.rs` and a small provenance module next to `water_writes.rs`)

1. **Content provenance** for ocean storage images: `CONTENT: Mutex<HashMap<(usize image_base, vk::Image), Content { generation, writer: Writer (CS number), frame: FrameGeneration }>>`, updated when each ocean storage write is recorded (every step in `water_ocean_record` and the interpolation/keyframe/masked owners that write ocean images), superseding the previous entry of that image; removed when the image's lease generation changes or the image retires (key also checks `generation`). Unlike `water_writes::Index` it is **not** dropped at frame retirement (it is a content fact, not a same-recording proof).
2. `validate_access`: a read with no writer in this record is accepted when `CONTENT` holds an entry for that image with the same `generation`, `format` and alias flag, from an **earlier** recording (not this one), written by one of the ocean writers (spectrum / transform / keyframe CS numbers that the existing validator lists); its barrier comes from the existing `transition` (image tracker). Otherwise keep today's refusal text and add the provenance found (none / other generation / other writer).
3. A discarded alias (`access.alias`) never has provenance across frames (aliases are discarded at first write).

Rules: `docs/engine/boundary-coverage/WORKER-COMMON.md` (CARGO_TARGET_DIR=G:/sv-target-workers, cargo check only, commit named files only); add unit tests for accept / generation change / alias / same-record cases.

Verify (director): `cargo test --release -p skylinevice-arena-host --lib -- water`; boot: frame 2 type-17 ocean recorded.
