# AJ: wind-tree shadow caster GPU hang (evidence so far, diagnosis open)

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
