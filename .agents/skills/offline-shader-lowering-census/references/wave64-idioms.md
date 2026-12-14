# Wave64/Wave32 idioms in title shaders and their native lowering

Rule of the port: replace a Wave64 algorithm with native subgroup operations only when the observable
per-lane result is unchanged for any lane partition. Decide per idiom from the consumer, not from the
cross-lane instruction alone.

Check the wave size first: most fragment programs (all `tiled_lighting_*`, deferred_mirror, lod_lights)
are Wave32; probe them with `exec_probe ps32`. Fixing a Wave64 shape does nothing for them.

Expect layers: each fix exposes the next first refusal in the same programs. Report per effect after every
step and keep peeling in the census rather than declaring the class done when its own refusal disappears.

## Scalarization reduction (tiled lighting, world material PS, lod lights, water)

Wave64 shape (one VGPR chain):

```
s_orn2_saveexec_b64 SAVE, exec          ; exec := all lanes
v_cndmask_b32 T, IDENT, X [, sM]        ; lanes in the select mask get X, others the identity
v_OP T, T, T  dpp row_shr:1,2,4,8       ; ctrl 0x111..0x118, full row/bank masks
v_permlanex16_b32 U, T, -1, -1 ; v_OP T, T, U
s_mov_b64 exec, SAVE
v_readlane_b32 sA, T, 31 ; v_readlane_b32 sB, T, 63   ; may be interleaved / after restore
s_OP sR, sA, sB                          ; OP in min/max/or/and (identity per op)
```

Wave32 shape: `s_orn2_saveexec_b32`, the same row_shr chain with no permlanex16, readlanes 15 and 31. The
next idiom's saveexec can sit between one idiom's exec restore and its readlanes: match by data flow.

Select mask: often not SAVE but `exec AND live`, where live is the pre-WQM exec the shader spilled at entry
(`s_mov sN, exec; s_wqm; v_writelane vB, sN, lane`). That mask means "active non-helper invocations":
lower as Reduce over active invocations of `(!HelperInvocation ? X : identity)`.

Consumer: sR bounds a scalar loop (word range from min/max, `s_ff1` over the OR mask) whose body
predicates each lane by its OWN value (`v_and` + `v_cmpx_ne exec, 0`). Per-lane output is then
partition-independent, so one `OpGroupNonUniform<Op>` Reduce is exact; give both readlane SGPRs the result.
Refuse by name when the accumulator register (often X itself) is read after the readlanes.

## Uniform reads (`v_readfirstlane_b32`)

A first-lane read equals the invocation's own value when the read VGPR's backward slice is lane-local VALU
with scalar/constant leaves and no EXEC write, branch or label lies between the earliest slice definition
and the read (same EXEC epoch). This holds in pixel stages too, helpers included. The read must also be
outside predicated arms with EXEC proven all-ones, or stale VGPRs leak into SGPRs.

## Scalar state inside predicated arms

Title shaders are LLVM-structurized: an SGPR value live past a divergent join is uniform for every lane
that can observe it, since the arm can be skipped by `s_cbranch_execz`. So model SGPRs as per-invocation
private copies: scalar writes inside an arm update only the arm's invocations. Keep refusals for real
cross-lane ops (DPP, permlane, ds_swizzle, readlane of a variable lane, ballot/mask-word numeric use,
`s_quadmask`, WQM changes inside an arm). Mark descriptors built from per-invocation SGPRs NonUniform.

Inside loops the same model holds; prove the first-lane read per iteration (every slice definition inside
the body, same epoch, not reached over the back edge).

## Implicit-derivative samples inside predicated arms

Hardware takes quad derivatives from inactive lanes' VGPRs too, so inside an arm the derivative equals the
address values at arm entry. If no address VGPR is written between the narrowing cmpx/saveexec and the
sample and the arm is entered from the converged WQM region: take `OpDPdxFine/OpDPdyFine` at the arm entry
and sample with explicit `Grad` inside. Refuse bias, cube/MSAA, gather and nested-arm cases by name.
`image_sample_a` is plain IMAGE_SAMPLE (0x20) with the descriptor-adjust bit (0xA0).

## Access-model bugs that masquerade as wave classes

When a refusal looks semantic, check the shared register model first; several were plain bugs:
- Liveness at joins/loop headers must be per 32-bit half in Wave32: a vector op reads only the low word of
  an implicit VCC/EXEC mask operand unless the high register is an explicit operand.
- Destination width comes from the first trailing type token (`v_<op>_<dst>_<src>`): `v_cvt_f32_f16`
  writes a full dword; a suffix test on "16" misclassifies it as a partial write.
- Loop live-out checks must intersect the slots/registers written in the loop with those live after it,
  per (bank, lane), not "any written" vs "any live".
- Wave32 mask algebra is recorded in a separate table from the Wave64 `mask_ops`; exceptions written for
  Wave64 silently never fire for `*_b32` forms until both are connected.
- Any constant that encodes the lane count must follow the program's wave size: lane-private
  `ds_*_addtid` slots span lanes*4 bytes (128 in Wave32, 256 in Wave64) for both the congruence check
  and the slot index; a hard-coded 256 refused every Wave32 tiled-lighting program.

## Runtime-indexed T# tables

`USER[n]{off}+x[]` tables are the engine descriptor heap indexed per invocation. Admit a dimension when
the sample is explicit-LOD (or implicit in a pixel stage under the derivative obligations); give each
dimension the program samples through the same table its own binding (2D and cube are both common in
one tiled-lighting program), element i = the engine view of heap slot i in that view type. Keep
compare/offset/bias/clamp/gather refusals named.

Probe the retry models directly: `WAVE_REDUCE=1 WAVE_PERINV=1 exec_probe ps32 <blob>` prints the first
refusal under the reduction rewrite and the per-invocation model.

## Other classes seen

- `s_quadmask_b64` / `s_wqm_b32` numeric read of a projected mask word: the mask is used as data
  (shifted into a descriptor or compared); decide from that use, it is not a reduction.
- In `disasm` output `dpp249:` is SDWA (lane-local); DPP16 is 0xFA, DPP8 0xE9/0xEA. Decode the SDWA ext
  dword yourself when it matters: bit 23 (S0) and bit 31 (S1) mean the sources are SGPRs, which older disasm
  builds print as VGPRs.
- A `v_cmp` whose VCC is consumed only by lane-local `v_cndmask` and then overwritten by a scalar
  load into s106/s107 is lane-local; the probe's first refusal is often a later instruction, so read
  the `exec_probe` pc rather than the census text.
