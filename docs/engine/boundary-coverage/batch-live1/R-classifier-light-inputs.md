# R: classifier light inputs (CS123 light arrays, CS124 N1, row 88 aux state)

Static design, no code changed. Worktree `G:/sv-wt/integ` (integ/live1, HEAD d26fdae3f). Paths below are relative to `crates/skylinevice-arena-host/src/post/native_lighting/` unless noted. ELF = `_decomp/ps5-retail/eboot.elf`, VAs are ELF VAs. Tags: [ELF] checked against bytes/pseudo-C/disassembly in this session, [WT] read in the worktree, [INF] inference, [OPEN] unverified.
Parent contract: `docs/engine/boundary-coverage/batch-live1/N-mv16-reveal.md` (sections 4.1, 4.2, 5.4, 6, 8).

## 0. Corrections to contract N (from this pass)

1. `0643B3A0` light records are at `ptr + 80*k` (the `+64` is the loop register bias). Fields: float4 at `+0x00`, float4 at `+0x10`, axis rows `+0x20/+0x24/+0x28`, `+0x30/+0x34/+0x38`, `+0x40/+0x44/+0x48`, mask byte at `+0x0C`. N 4.1 step 2 (`+0x20/+0x2C/+0x38/+0x44`) is wrong. [ELF 0643B3A0 loop, `[rax-0x40..rax+8]`, `[rax-52]` with rax = base+64]
2. The mask array is **one u32 per light** (`1 << byte`), uploaded as `2n` R16_UINT texels (`2*v169` bytes = `4n`). It is fully written for all `n` lights; there is **no uninitialized tail**. N 4.1 step 2 ("u16 mask, tail is uninitialized stack") is wrong. [ELF `v175[v28/2] = 1 << v84`, `v28 += 2`, `v175` is `_DWORD[704]`]
3. `ymmword_BE770E0` bank index `idx` is the **high dword of the qword at 0E6B6FE8** (`RetailUpdateThreadBufferIndex`), the same `packed >> 32` that `light_live::record` already reads (`light_live.rs:388-389`). [WT, ELF]
4. `0643AA30`'s `aux` is `*(u64*)0CC360C0` (`CascadeShadowAuxStateRecordRoot` is a pointer slot, loaded `mov r13,[rip+..]` at `643AB97`). [ELF]
5. Existing `ClassifierN1::upload` rejects the Access that `light_live` already produces (stage mismatch, section A.5). [WT]

## A. N1 / numeric upload for CS124 (design)

### A.1 What exists [WT]

- `light_live::record` (`light_live.rs:375`, MV-08 seq 86, `passes.rs:193-194` via `NativeStep::TiledFrame{parity,laser}` planned at `passes.rs:458-463`) builds the sorted `batch`, freezes `batch.consumer_manifest = proxy readers + infiniteRR` (`:526-550`), then `record::uploads::upload(&mut ring.ring, &batch, &batch.consumer_manifest, RecorderPrivate)` (`:563-568`), `ring.flush()` at `:566`, and parks `PendingLights{key,batch,_uploads}` in `LiveLighting.pending` (`:29-34, :917-927`, via `startup_output::with_lighting`, `startup_output.rs:4202`).
- `uploads::upload` checks `consumer_manifest == actual_bound_readers` and calls `preflight_numeric_readers` (`record_uploads.rs:81-107`). That preflight **already admits** `cascadeshadows_classify`, selector 2, variation 1, stages `[(5,124)]` (`stage_transform.rs:327-335`) and its PINS.
- `batch.resources[i].texture0` is `Option<ResourceLease<CpuSource>>`, aligned with sorted `batch.numeric[i]` (`record_uploads.rs:87-91` asserts equal lengths). Sampled ones carry `Access::Image{stage: COMPUTE_SHADER|FRAGMENT_SHADER, access: SHADER_SAMPLED_READ, layout: SHADER_READ_ONLY_OPTIMAL, reads_old: true}` (`light_live.rs:131-141`).
- `ClassifierN1::upload(ring, &LightUploads, &[Option<Access>])` (`record_n1.rs:21`): needs `uploads.numeric` (`:29-32`), `numeric.range == len*512` (`:34-38`), dedups textures by (generation,image,view,range) (`:67-90`), writes remap (12 B/row) and count (4 B) to the ring (`:104-108`). `prepare_balance` (`cascade_record.rs:1460`) consumes it. `prepare_cpu_with_existing` shows the intended call (`integration_cpu.rs:136-151`) but has no live caller.

### A.2 Problem and fix summary

CS124 is not in the reader set when `light_live` uploads, and the N1 slices are never made. Required changes, all in the producer, no stock CPU guarded:

1. **Decide CS124 membership at seq 86, before the upload.** CS124 is recorded iff the range-70 row 99 arm runs: `0643BEE0` at `036A7BC9`, only if `owner+0x108 == 1` (`036A7BA2`) [ELF per N §2]. That is the same predicate `select::shadow_resolve(s) == AsyncReveal || AsyncOther` for "async classifier" (`select.rs:150-163`: `scene_flags&1`, `classifier_owner != 0`, `classifier_async == 1`); note bank bit 2 only picks reveal vs directional finalizer, it does not gate CS124. Add `classifier: bool` to `NativeStep::TiledFrame` (`passes.rs:458-463`, `plan()` has `LightingSnapshot s`; compute `s.scene_flags&1 != 0 && s.classifier_owner != 0 && s.classifier_async == 1`) and thread it through `passes.rs:194` into `light_live::record(..., classifier)`. Do **not** reuse `title::LightingSnapshot{..Default::default()}` (`light_live.rs:524-527` area builds a default snapshot for `laser_arm`; it carries no classifier state).
2. **Add the CS124 reader to `batch.consumer_manifest`** right after the infiniteRR push (`light_live.rs:537-550`), when `classifier && count != 0`:
   ```rust
   // stage_transform.rs, new, next to proxy_readers (:127)
   pub(crate) fn classifier_reader(db: &EffectReadiness, publication: u64, selector: u16) -> Result<SelectedPass>
   //  effect "cascadeshadows_classify", selector, variation = ShadowProgram::Classifier(BalanceCost).spec()?.variation,
   //  stages = vec![checked_stage(db, StageId{family:5, ordinal:124})?]   (pass id from effect.pass(selector, variation) PassStages::Compute(id))
   //  then checked_pass(db, &reader)? and preflight_numeric_readers(RecorderPrivate, &[reader.clone()])?
   ```
   `db = startup_post_services::effect_readiness("cascadeshadows_classify")?` (same helper as `light_live.rs:521-525`); `mounted_publication = Arc::as_ptr(&db) as u64` (same convention as `:524, :543`). `selector` must be the live technique index that `validate_balance_selection` (`cascade_record.rs:1660-1677`) and `prepare_inner` (`:1308-1318`, technique name == `spec.technique`) check; the preflight pins selector 2 (`stage_transform.rs:329-331`). If the live selector differs, refuse by name here (log once, no CS124 reader) rather than edit the pin blindly [OPEN: confirm selector 2 in a boot log line; the preflight pin is the only evidence].
   `upload()` then accepts the longer manifest unchanged (visibility stays `RecorderPrivate`; CS124 is a private reader of `738C9838`, never published through D6FF2F0).
3. **Build the N1 in the same ring epoch, after `upload` and before `ring.flush()`** (`light_live.rs:563-566`; `ClassifierN1::upload` writes ring bytes, so it must precede the flush, and the ring must not be rewound after commands reference it, `record_uploads.rs:78-79`):
   ```rust
   let upload = uploads::upload(&mut ring.ring, &batch, &batch.consumer_manifest, RecorderPrivate);   // existing
   let n1 = match (&upload, classifier && count != 0) {
       (Ok(u), true) => {
           let tex = batch.resources.iter().map(|r| match r.texture0.as_ref().map(|t| &t.native) {
               None => Ok(None),
               Some(CpuSource::Sampled(a)) => Ok(Some(a.clone())),
               Some(CpuSource::PendingAcceleration) => bail!("CS124 texture0 is an unresolved acceleration selection"),
           }).collect::<Result<Vec<_>>>()?;
           Some(Arc::new(ClassifierN1::upload(&mut ring.ring, u, &tex)?))
       }
       _ => None,
   };
   ring.flush()?;                                     // existing
   ```
   Same `epoch`/`FrameIdentity` as `light_live.rs:~395` (`frame.publication = epoch.epoch()`), so `uploads.frame == classifier.frame`; row 99 must build every CS124 `ImageInput`/`BindingPacket` with `classifier.frame` (`prepare_balance` passes `frame` to `prepare_bindings`).
4. **Retain and publish in `PendingLights`** (`light_live.rs:29-34`): add `classifier: Option<Arc<ClassifierN1>>`; set at `:917-927`. Add
   ```rust
   impl LiveLighting { pub(crate) fn classifier(&self, key: FrameGeneration) -> Result<Arc<ClassifierN1>> }  // ensure pending.key == key; Err("CS124 N1 not produced this frame")
   ```
   Row 99 (cascade step in `cascade_live.rs`) fetches it with `startup_output::with_lighting(epoch, |o| o.classifier(epoch))`. Do not use `accept()` (`light_live.rs:43-53`): it runs at final submission, after row 99 is recorded. Also keep `pending` alive until `accept`; `_uploads` already pins the numeric `RingSlice` leases, `ClassifierN1.numeric` clones the same lease (`record_n1.rs:109`), which `validate` checks by `Arc::ptr_eq` (`:141-169`).
5. **Fix the stage check** `record_n1.rs:63`: `*stage == COMPUTE_SHADER` rejects every light texture (`light_live.rs:134-135` sets `COMPUTE|FRAGMENT`). Change to `stage.contains(COMPUTE_SHADER)`, matching `Access::covers` (`record.rs:394`). The dedup key (`:78-86`) already excludes stage.
6. **PendingAcceleration** can only occur on `resource2` (`light_live.rs:225`), never on texture0; the `bail!` above is defensive.
7. **Empty-light frames** (`count == 0`): `numeric` is `None` (`record_uploads.rs:110`) so `ClassifierN1::upload` fails at `record_n1.rs:29-32`. Stock CS124 still runs with the last published `738C9838`. Use `prepare_cpu_with_existing`'s `ExistingNumeric` path (`integration_cpu.rs:124-128`, `record_uploads.rs:14-31`): keep the previous frame's retained numeric slice in `LiveLighting` (`last_numeric`), and only if it is the same frame identity (`existing.frame == frame`); otherwise skip CS124 by named refusal (`record_n1.rs` precondition) and let the frame continue. [OPEN: the first frame of a world has no previous numeric; decide skip vs 1-light zero record after a boot log of `count`.]

### A.3 Lifetimes and order

| Step | Where | Order constraint |
|---|---|---|
| reader set frozen incl. CS124 | `light_live.rs:~537-551` | before `uploads::upload` (`record_uploads.rs:92-100` checks manifest equality) |
| numeric upload | `light_live.rs:563` | `ring.enter_frame(epoch)` first (`:562`) |
| N1 remap + count upload | after `:563`, before `ring.flush()` (`:566`) | in the same ring epoch; never after commands reference earlier pages |
| N1 retained | `PendingLights.classifier` | until `accept` at final submit (`light_live.rs:43-53`) or `discard` |
| CS124 recorded | row 99 `036A7BC9`, after CS123 (row 89) and clear | `LiveLighting::classifier(key)`; texture `Access` generations already validated (`record_n1.rs:55`) |

Each unique texture in `classifier.textures` needs a sampled `InputUse` with its real `WrittenDependency`, bound as separate array elements of the `RuntimeSampledImageArray` descriptor (`cascade_record.rs:1431-1451`, `classifier_texture_matches` `:1591`). Binding/`BindingPacket` maker for CS124 goes in `cascade_live.rs` next to the CS131 maker (`:309`) and the generic makers (`:1095, :1246`).

## B. `0643B3A0` light-array build (7DB0A16B @ owner+0xAC, 8360B569 @ owner+0xAE)

New module `shadow_light_arrays.rs` (suggested), pure function, golden-tested against a boot dump of one record (N §9.4). Called from the row-89 CS123 step before the CS123 `BindingPacket` is built.

### B.1 Inputs [ELF 0643B3A0 `0643B3A0.c:129-293`]

| Input | Read |
|---|---|
| `idx` | `hi32(*(u64*)0E6B6FE8)` |
| `count` | `u32 @ 0BE770E0 + 16*idx + 4` |
| `ptr` | `u64 @ 0BE770E0 + 16*idx + 8` (array of 80-byte records at `ptr + 80*k`) |
| view matrix rows `m0,m1,m2` (float4 each) | `0BE85980 + 13152*bank + {0x5E10, 0x5E20, 0x5E30}`, `bank = (u32)g_CascadeCameraBankParity(0BED0A50) ^ ((u32@(tls-0xF0) & 6) != 0)`. Use the job's `env.tls` (`light_live.rs:~382`). [INF: parity is a 32-bit int; `select.rs` writes the same bank as `parity ^ 1` for the render thread; use the TLS formula, log the value once] |
| camera origin | `cam = *(u64*)(tls-0x20)`; 16 bytes at `cam+0x400`; decode with existing `shadow_quads::camera_origin(packed)` (`shadow_quads.rs:65-75`): `o.x = fma(i16@12, 32, f32@0)`, `o.y = fma(i16@14, 32, f32@4)`, `o.z = f32@8`, `o.w = f32@12-lane`. Shuffle table `09AAAED0 = 00 00 0C 0D 00 00 0E 0F` x2, scale `09AABB80 = (32,32,0,0)`. [ELF bytes read] |
| constants | `0.5f = 09C7B784 (3F000000)`, abs mask `09C7DDC0 = 7FFFFFFF`. [ELF bytes read] |

### B.2 Sizes

`v18 = 2*count` (u32 wrap); `v169 = v18 < 0x578 ? v18 : 1400` (texel count, `= 2n`, `n = min(count,700)` since count ≤ 700 gives `2count ≤ 1400`; count > 700 clamps to 1400 texels = 700 lights, **loop count is `ceil(v169/2)`**, not `count`). If `v18 == 0`: no loop, `v169 = 0`.
Outputs:
- `A` (word `+0xAC`, id 7DB0A16B): `12 * v169` bytes = `24*n`, pre-zeroed to `12*v169` (only when `v18 != 0`), typed-buffer format **6** (R32G32B32, float per the arithmetic), stride 0, upload via `UploadAndBindTransientBufferViewDcb` then `ReplaceLegacyTextureSlotRefAndRelease` (`0643B3A0.c:279-282`).
- `B` (word `+0xAE`, id 8360B569): `2 * v169` bytes = `4n`, format **42** (R16_UINT), stride 0 (`:289-292`).
- `owner+0x100 = v169` (`:293`). This value must also be the `+0x100` field of the 0x50 constants (`shadow_quads::classifier_constants`, N 5.4); CS121/122 used 0.
- Words are guarded by `owner[0xAC]!=0` / `owner[0xAE]!=0` (u16 at `a1+86*2`, `a1+87*2`), i.e. native does the same only if the reflected CS123 descriptors exist.

### B.3 Loop (per light `k = 0..ceil(v169/2)`, `R = ptr + 80*k`) [ELF `0643B3A0.c:196-268`]

All lane arithmetic is binary32; **`mulps` rounds, `vfmadd*` is fused (single rounding)**. Use `f32::mul_add` for fused ops and keep order.

```text
// prologue (once)
C0 = (m0.x, m1.x, m2.x, 0)   C1 = (m0.y, m1.y, m2.y, 0)   C2 = (m0.z, m1.z, m2.z, 0)      // unpcklps/unpckhps transposes, w lanes zero
xf(v)  = lane-wise: fma(C2, v.z, fma(C1, v.y, C0 * v.x))                                 // mulps, then two vfmadd231ps
o      = shadow_quads::camera_origin(cam+0x400)
T      = -fma(C2, o.z, fma(C1, o.y, C0 * o.x))                                           // vfnmsub231ps: -(C2*o.z) - t, single rounding

// per light
a0 = f32x3 @ R+0x20/+0x24/+0x28;  a1 = @ R+0x30/+0x34/+0x38;  a2 = @ R+0x40/+0x44/+0x48
A0 = xf(a0)  A1 = xf(a1)  A2 = xf(a2)                                                      // 4-lane vectors
P0 = f32x4 @ R+0x00;  P1 = f32x4 @ R+0x10
c  = (P1 + P0) * 0.5          // vaddps then vmulps
h  = (P1 - P0) * 0.5          // vsubps then vmulps
Cv = fma(A2, c.z, fma(A1, c.y, c.x * A0))                                                 // xmm12
E  = fma(|A2|, h.z, fma(|A1|, h.y, h.x * |A0|))                                           // |.| = and 0x7FFFFFFF
V  = Cv + T
mn = (Cv - E) + T            // vsubps then vaddps
mx = V + E
// outputs
out[24k + 0..16]  = (mn.x, mn.y, mn.z, mx.x)       // vinsertps imm 0x30: lane3 <- mx lane0
out[24k + 16..24] = (mx.y, mx.z)                   // vshufps 0xE9 then vmovlps
mask32[k]         = 1u32 << (byte @ R+0x0C & 31)   // shl by cl, 5-bit masked [INF on masking]
```
Texel reading: array `A` texel `2k` = `mn.xyz`, texel `2k+1` = `(mx.x, mx.y, mx.z)`; array `B` u16 texel `2k` = low half of `mask32[k]`, `2k+1` = high half (mask bit position ≥16 appears in the odd texel). When `v169` is odd-clamped never occurs (always even).

### B.4 Native wiring

- Reads: `TitleRead` (`title.rs:64-110`) for globals/TLS/records (`Addr::Global(0xBE770E0)`, `Addr::Ptr(ptr)`; read `80*n` bytes in one call). A failed read is a named error, never zeros.
- Uploads: write both to the frame ring (`FrameRing::write`) as texel-buffer views; formats R32G32B32_SFLOAT (6) and R16_UINT (42). [OPEN: R32G32B32 uniform texel buffer is not a mandatory Vulkan format feature; check the device. If absent, lower the descriptor as a raw `StorageBuffer` with stride 12 through the shader hints rather than repacking to RGBA.] Barriers: host/transfer write to compute read.
- `count == 0`: `v169 = 0`; stock uploads 0 bytes. Native binds a 16-byte zero dummy slice (no read happens: CS123 indexes `< owner+0x100`). [OPEN: confirm with `owner+0x100` boot log]
- Capture at row 89 (`036A51D5`), not at reveal (N §8 step 2); per-frame, keyed by `FrameGeneration`, stored beside `Arc<QuadUpload>` in the CS123 prerequisites.
- Stock side effects of `0643B3A0` outside this contract: `0298FF80`, `064398F0`, the `0x50` constants publish at word `+0xA2`, the typed binds (N 4.1 steps 4-5).

## C. `0643AA30` (row 88, `036A51C6`) port spec

Signature `(owner = a1, ctx = rsi)`; CPU only. [ELF disassembly `643AA30..643AC8E`]

```text
if owner[0x124] != 1 { v24 = 4; v23 = true }                                  // LABEL_14, 643AB8E
else {
  S = *(u64*)(owner+0xB0)                         // typed-buffer shell state
  v9 = *(i32*)(S+80); e = 16 * RendererFrameEpoch (0E7BB964)
  if v9 < 0 && ((v9 ^ e) & 0x7FFFFFF0) != 0 {
      d = if (*(u32*)(S+84) & 8) == 0 { 3 } else { 1 }
      n = (((v9 + 1) & 0xF) as u8) % d        // 643AC0A..643AC21: d = 2*((flags&8)==0)+1
      CAS(S+80, expected v9, new n); v9 = n   // result ignored
  }
  s = v9 & 0xF
  *(u32*)(S+80) = s | e | 0x80000000
  serial = if (u32@(tls-0xF0) & 6) != 0 { *(i32*)g_retailApplicationRootSerialPointer } else { RetailApplicationFrameSerial }
  *(u32*)(S + 4*s + 64) = 2*serial + 1
  if *(u8*)(S+84) & 8 { *(u8*)(ctx+74020)=1; WaitRendererStampOrContextArm(ctx) }
  req = zeroed 0x3D bytes, req[0x3C] = 1
  if LockRetailDynamicRingSlotForCpu(S, &req) {                                // 0133CA50
      f = *(f32*)req.ptr
      aux = *(u64*)0CC360C0
      owner+0x12C = f
      d = f - *(f32*)(aux + 0x1B4 + 4*aux[0x18F])
      m = min(1.0 /*InitialAuxiliaryClearOne*/, d)                             // vminss(1.0, d)
      cond = !((d < 0) || (m == 0))
      v24 = 3*cond + 1                                                         // 1 or 4
      v23 = 0.25 /*09C7B2D8*/ > f                                              // seta
  } else { v24 = 4; v23 = true }
}
aux = *(u64*)0CC360C0
aux[0x18C] = 0
s = dword 0ADB07DC
ok = if s != 0 { if sub_C1CD10(s) {  h = sub_16675A0(s, 0); if h != 0 { true } else { sub_143690(dword 0ADB07E4) } } else { sub_143690(dword 0ADB07E4) } }
     else { sub_143690(dword 0ADB07E4) }                                       // 643AB97..643AC5F, ok is the "al" tested at 643ABBF
if !ok || *(u32*)(aux + 0x188) == 5 {
    *(u32*)(aux + 0x180) = v24
    aux[0x18C] = aux[0x1C1] & v23 as u8
}
```
(Pseudo-C's `v23 = !(v15|v16)` is a decompiler artifact; the instruction is `seta r14b` after `vucomiss xmm1(0.25), xmm3(f)` at `643AB7C`.)

### C.1 Port decision

- `sub_C1CD10`, `sub_16675A0`, `sub_143690` are large engine handle/state queries (callers across the whole title). **Do not port them.** Call the original `0643AA30` through the ELF image from the native step exactly as `light_live` calls `062FBA30` (`light_live.rs:~460`: `transmute(m.global(0x62fba30))` through `ProducerBorrow`). Arguments: `rdi = owner` (`[0BE846A8]`), `rsi = ctx`. It is CPU only on the raster arm (`owner[0x124] != 1`), which needs no renderer context at all.
- **Live arm is raster** (N §9.2): the only values written are `aux+0x180 = 4` and `aux+0x18C = aux[0x1C1] & 1`, guarded by the handle predicate above. A native-only fallback if the stock call cannot be hosted: perform exactly that raster-arm write only after reading the same three predicates through the stock functions; do not guess the predicate.
- **Ray arm (`owner[0x124] == 1`)** reads a GPU-written float via `LockRetailDynamicRingSlotForCpu` and rotates the `owner+0xB0` shell with `WaitRendererStampOrContextArm`. This needs the `CreateRetailTypedBufferTripleShell` owner and a timeline wait, neither of which exists natively. Refuse by name (log once: `0643AA30 ray arm owner[0x124]==1 has no native typed-buffer shell`), do not run the stock call on that arm, and let the frame continue with aux unchanged.
- Place the step before row 89 (`036A51D5`) and after the range-70 classification step (seq 87, `036A518B`), as `NativeStep::ClassifierAuxState` in `passes.rs` (after `CascadeTiles`, `passes.rs:197`). Log once the pair `(owner[0x124], aux+0x188, aux+0x180 before/after, aux+0x18C)`.
- `aux+0x180 / +0x18C` readers: the `owner[0x124]` consumers (`0643BEE0` ray flag `aux+8 >= 5` uses `+0x248`, not these) [OPEN: first reader of `+0x180` not located in this pass].

## D. Where the CS124 `SelectedPipeline` is built

Not at seq 86 (the texture count is known there, but the pipeline is only needed at row 99, and the reflection binding is needed first). Build it in the row-99 cascade step in `cascade_live.rs`, lazily, from the N1 retained by section A:

```text
fn balance_pipeline(image, db: &Arc<EffectReadiness>, n1: &ClassifierN1, sel: &Arc<SelectedPass>) -> Result<Arc<SelectedPipeline>>
 1. hints = ReflectOptions::default(); hints.comp_hints.insert(ResourcePath::user(2,0x620).key(), Comp::Uint)   // cascade_record.rs:1352-1357, required by prepare_balance :1479-1491
 2. arrays = BTreeMap::new();
    if !n1.textures.is_empty() {
        let probe = stage_transform::lower_selected_variant(db, sel, &hints, features, false /*textureless*/, false)?;   // stage_transform.rs:434
        let binding = probe[0].descriptors.iter().find(RuntimeSampledImageArray).binding;
        arrays.insert((0, binding), n1.textures.len() as u32);                                                         // record.rs:35, :86-100
    }                                                                              // empty textures: arrays stays empty -> textureless variant (record.rs:64-68)
 3. SelectedPipeline::build(db, sel.clone(), &hints, &arrays, None, false)                                            // record.rs:31
```
- `sel` is the same `SelectedPass` that was added to `consumer_manifest` in A.2.2, taken from `LiveLighting.pending.batch.consumer_manifest` (or returned with the N1) so `prepare_balance` sees an identical selection (`cascade_record.rs:1469, :1660-1677`) and `numeric_identity[0].source == selection.stages[0]` (`:1473-1476`).
- Cache by `(mounted_publication, selector, variation, textures.len(), hints digest)` in a `static Mutex<HashMap<..>>` next to `FRAME` (`cascade_live.rs:1634`). `SelectedPipeline::build` embeds the capacity in `numeric_identity` (`record.rs:86-114`) and `ClassifierN1::validate` requires `sampled_array_capacity == textures.len()` (`record_n1.rs:233-241`), so there is one pipeline per distinct unique-texture count (≤ 384). [OPEN: first-frame compile hitch per new count; a prewarm in `mesh_prewarm.rs` style or capacity padding would need `validate` and the remap domain (`cs124_n1.rs:141-147`) changed; keep exact-capacity until measured.]
- Failure policy: if the pipeline cannot be built (shader transform pin mismatch, device feature missing), log once with the pass identity and skip CS124..130 by named refusal; independent CS125..CS130 inputs and the reveal prerequisites are still checked and reported together (AGENTS.md "collect independent failures").
- `groups` for `prepare_balance` = `classifier_groups(owner.layout, BalanceCost)` (`cascade_record.rs:2402-2404`); the `BindingPacket` supplies `packet.uses` for every array element plus numeric/remap/count slices and all other reflected inputs.
- `PreparedClassification::prepare` takes `passes: Vec<PreparedCompute>` in sequence order and uses `passes[1].frame` (`cascade_record.rs:2208-2210`), which comes from `prepare_balance` (it sets `frame`). Build CS123 (row 89 inputs, section B) with `PreparedCompute::prepare`, CS124 with `prepare_balance`, and so on, then `PreparedClassification::prepare(owner, passes, selection, quads)`. Split record at row 89 / row 99 as N §8 step 1 (needs a CS123-only prefix with the same `ArgumentsProduced` generation).

## E. Files that change

| File | Change |
|---|---|
| `passes.rs` | `NativeStep::TiledFrame` gains `classifier: bool` (`:458-463`, `:193-194`); new `NativeStep::ClassifierAuxState` (row 88) and `ClassifierLightArrays` (row 89 prefix) |
| `light_live.rs` | pass `classifier`; push CS124 reader (`:537-550`); N1 upload before flush (`:563-566`); `PendingLights.classifier` (`:29-34`, `:917-927`); `LiveLighting::classifier` |
| `stage_transform.rs` | `classifier_reader(db, publication, selector)` |
| `record_n1.rs` | `:63` stage check -> `contains(COMPUTE_SHADER)` |
| `shadow_light_arrays.rs` (new) + `mod.rs` | section B + golden test |
| `cascade_live.rs` | `balance_pipeline`, CS124 `BindingPacket` maker, CS123 light-array bindings, rows 88/89/99 steps |
| `shadow_quads.rs` | `classifier_constants` caller must set `+0x100 = v169` for CS123/CS124 |
| `cascade_record.rs` | none required (`prepare_balance` is complete); optionally expose a CS123-only prefix |

## F. Open items

1. Confirm live technique selector (2) and `owner[0x124]` / `owner+0x108` in one boot log line each; both choose between the designs above.
2. Dump one `BE770E0` record (80 B) and compare the golden output of B.3; confirm the mask byte range and `bank` value.
3. R32G32B32 typed-buffer feature on the device (B.4).
4. Empty-light first frame for CS124 (A.2.7).
5. Rows 90-98 may write CS123 inputs (N §8 step 1 risk); B's capture at row 89 stays as stock.
6. First reader of `aux+0x180/+0x18C`.

## Native scalar ring acquisition

This updates the earlier ray-arm assessment. The classifier owns a shell
at +B0h. The [constructor sites](../live-anykyty/feedbackviews-names.tsv)
are inside 02996430. At 02996A1B the initial value is 1.0. At 02996A45
the owner receives a 120-byte shell. At 02996A72 the engine calls 025D3360
with count 1 and stride 4. The three 025D58D0 calls build roots and the
0135DB40 calls publish raw views at +58h, +60h and +68h. Do not use the
separate terrain ring at 0C36BA50.

City105 observed flags 2, read cursor 2 and write lane 0. The proposed
writer stamp was 9D5h. This was a selection trace only.
[The owner](../../../../crates/skylinevice-arena-host/src/post/native_lighting/classifier_feedback.rs)
checks each selected root, disjoint ranges and the raw view identity,
generation and byte extent. Row 88 carries these leases to row 99 while
other classifier inputs are checked. Slot age is not a GPU fence.

CS130 must still publish a completed write for the same shell, lane, root
and generation. The CPU read requires host visibility for that exact range.
Until then the path leaves the ring counters, owner +12Ch and auxiliary
state unchanged. A missing completion cannot be treated as a failed retail
lock or as a sample of the initial value.

### City106 live acquisition

The first classifier selection in `target/ps5-kyty-city106.log.err`
returned both leases. The shell at 10185B9180 had flags 2, proposed write
word 80004C00h and stamp 8B9h. The following identifiers are hexadecimal
and apply to this process only.

| Selection | Root | Vulkan buffer | Base | Generation |
|---|---|---|---:|---|
| CPU cursor 2 | 101859B1C0 | FF30821450 | 0 | 95 |
| GPU lane 0 | 101859B100 | FF30821150 | 0 | 93 |

Raw view 10185A5C20 had generation F5h and zero descriptor and shader
offsets. Its backing generation matched the writer. Each root covered
one four-byte element. No CPU sample was read. The previously reported
missing shell is now ruled out for this observation.

Three classifier stages prepared. CS123, CS124 and CS130 reported missing
inputs. For CS130, USER2+10h maps to C126 (11654DA0). It needs a writable
binding with a host visibility barrier and a retirement check for this
record generation. Reusing the generic read-only scene input would lose
that dependency. CS130 also needs B182 (7C60DB1D), A153 (BD93BF83) and
B154 (136D4AF8), all shared with CS124. A153 has a native grid owner in
MV-14, but the CS130 descriptor path uses its own binding plan.

### City107 shared classifier inputs

The mounted selector 2 descriptors now resolve three publications from
0164DB80. The classifier checks the reflected path and class before looking
up the current title semantic word and the selected view.

| Semantic | City107 slot | CS124 | CS130 | Source |
|---|---|---|---|---|
| BD93BF83 | A153 | USER2+0xC0 | USER0+0xC0 | 0164DD13 reads the particle grid. Retain its full 384-byte view or the registered row 189 alias when the guest root is absent. |
| 136D4AF8 | B154 | USER2+0x560 | USER0+0x560 | 0164DE7F reads the particle wrapper at 0D51BC18. Follow +8 and use the +28h view of that 1D texture. |
| 7C60DB1D | B182 | USER2+0x300 | USER0+0x300 | 0164EA66 selects 0BF0E718 and its +8 child. A null wrapper or child selects opaque black at 0164FCF8. Both paths use the selected texture's +28h view at 0164EA93. |

The grid keeps its native lease. Registered images use scene access tracking.
Immutable mounted views carry the mounted sample and frame identity. A
missing view on a selected texture remains an error.

In `target/ps5-kyty-city107.log.err`, CS124 and CS130 each joined all three
paths and reported no binding failures for them. CS130 still refused C126
at USER2+0x10. Row 88 still needs a completed writer. CS123 and CS124
reported other missing inputs. Three stages prepared and the classifier
did not dispatch. The separate MV-14 comparison against City106 retained
30 missing inputs across the same 145 draws with binding diagnostics.

### City108 feedback and constants

The [lock sites](../live-anykyty/classifierlock-names.tsv) refine the
earlier ray-arm restriction. 0643AAC9 stamps the selected writer before
the stock CPU lock chooses a reader. At 0643AACE bit 3 selects the wait
that dereferences the renderer context at 0643AC7D. The three-lane path
skips it. In 0133D230, the ordinary mapped class reads root+18h directly.
Packed values 0980h and 1600h under mask 1F80h select different paths
and remain unsupported here.

Row 88 checks the coherent mappings of all three lanes because the
title reads the thread serial again during the lock. A lane requires
either the actual 1.0 constructor seed before its first native write or
a retired recording for that allocation. This conservative policy can
delay the row when another lane is busy. Stock 0643AA30 performs the
rotation, lock, owner+12Ch store and handle queries. A pending GPU
result cannot select the stock failed-lock branch.

City108 expected a writable storage buffer at USER2+10h, class C,
semantic 11654DA0. Mounted reflection instead showed a writable float
storage texel buffer. The leased raw view covers four bytes.
Recording orders prior uses before compute and issues a compute-write
to host-read barrier after dispatch. The receipt names the image, shell,
lane, engine root, backing generation and recording key. Completion is
polled through the frame owner. Losing a receipt after dispatch blocks
further reads. Allocation histories remain until process exit.

CS123 inherits the 3BA9CBF7 class-3 pointer at USER0[6C8h]+0. The
classifier reads the current word at resource root+33Ch and snapshots
the 240 bytes at +370h into the frame ring after row 89. This is the
resource root at 0C167830, distinct from the state root at 0CC360C0.

City108 verified the stock lock at cursor 2 and the initial float 1.0 at
owner+12Ch. CS123 accepted the constants. The C126 descriptor mismatch
prevented CS130 preparation. No GPU-written sample was consumed.

### City109 storage texel and light grid

The CS130 descriptor now uses a one-component R32_SFLOAT storage texel
view. Its lease owns the Vulkan view and the underlying raw view. The
packet checks the handle, format, component count, storage role and
lease. A plain buffer descriptor cannot pass.

For CS124 USER2+D0h the [indexed grid load](../live-anykyty/lightgrid-names.tsv)
at 00929407 selects one of two 384 by 16 byte structured buffers created
by 02522950. The current graphics publication for 8B4F7D5F must match
one root's +28h record. Matching the native buffer, range, base and stride
prevents a stale row 22 selection from silently overriding a later bind.

City109 selector 2 prepared four of six stages. CS130 accepted C126 and
CS124 accepted A178 including its stride. The first CS123/124 preparation
still reported the following unresolved slots. The two A slots also
lack strides. Both stages are required before the sequence can record.

| Stage | Remaining binding failures |
|---|---|
| CS123 | D124, B529, B619, B499, B484, D122 |
| CS124 | B619, B529, B628, B625, B626, A623, A624, B627, D125 |

The common B619 gate was false, so stock keeps its prior slot. B529 is
1A24A439. The first D124 lookup returned an empty binding. No substitute
image was installed. Row 88 read the constructor seed again. A retired
CS130 write remains unverified.

## City110 shared classifier samples

The [six verified sites](../live-anykyty/waterfeedback-names.tsv) include
two CS123 selections. At USER[0]+3C0h the mounted semantic 814466D0 uses
B499. The opposite bank uses signed BED0A50 XOR 1 times 0x3360 from BE85980.
Both low bits at +61B0h select the wrapper at +61C8h. An absent child or
disabled bank selects E3D1C30. Missing active wrappers remain errors.
At USER[0]+5A0h CC183BB5 uses B484. The engine reads C161A38 directly.
Both routes retain the selected texture, +28h record and native lease.

City110 generation 413 accepted B484, leaving five CS123 inputs
(D124, B529, B619, B499 and D122). B499 selected wrapper 0x10185b2060,
child 0x10185fce80 and record 0x10185fcee0. Its +18h field was null and
the resolver found no native owner. Follow that backing through placement
and publication. CS124 still lacked nine inputs. Four stages prepared,
with no complete classifier dispatch.

## City111 classifier volume and cascade dependency

B95E05A2 is entry 32 of the class-zero table at 09E1B0D0.
02E3A31C, 036B5EBB and 063D4175 all load B9AAB60. The tiled and
classifier readers verify the semantic word at B9AAA80 and use the same
leased volume resolver. City111 selected wrapper 0x10173af420, backing 0x101747fb80
and record 0x101747fbe0. No native owner was registered for that record.
CS124 still lacked nine inputs.

In City110 the selected B499 backing 0x10185fce80 also appears in +61D0
as storage and +6210 as a four-mip sampled view. The cascade processing
pass had no earlier producer. CS131 refused the atlas with slice mask 7.
Slice 3 recorded 141 draws but lists 0xe and 0x12 skipped the same carried
object 0x1033a626a0. List 0xe reports trunk_wind pass 33 (VS6680) with
two prepared mesh candidates and unavailable ordinary resources. A144 is
a 0x7fc-byte ambient row already recognized in depth_frame_rows.rs. The
cascade_inputs.rs upload match lacks this size. Additional missing tables,
runtime arrays and indirect samplers still need their own owners. List
0x12 reports kind 3. Preserve the four-slice check.

## City114 and City115 frame watchdog

The heartbeat at 0E0E75D0 is published by the world finish path before
present. Its last value alone cannot identify a graphics wait. The
[stall witness](../../../howto/boot-howto.md#reading-a-stalled-world-frame)
also samples CPU epochs, command acceptance, fence retirement and the
cached completion ledger without waiting for a renderer lock.

* City114 began epoch 1228. Epoch 1227 passed the present receipt and CPU
  release tail. Generation 408 was accepted, signaled and released. The
  ledger reported lane zero issued and completed 1224. No segment pending
  was observed. The frame thread had a register context in the dump but
  the guest stack descriptor had zero length.
* City115 used the same staged DLL. Its first three live samples caught
  the frame thread joining tile workers or in the NVIDIA compiler. Each
  was followed by another completed frame. The fourth sample on thread
  0x4e8c showed WaitOnAddress, lock_renderer_pool, the MountedSample
  constructor and mounted_source. Epoch 1225 had begun. Epoch 1224 passed
  the CPU tail, generation 409 had been released and the cached lane had
  no pending GPU counters. Those observations repeated through 26 seconds.
  The original watchdog at 08BD3A40 fired. The 64-second screenshot showed
  fading loading artwork.

During row 99 the non-balance classifier path holds the renderer pool
guard while PreparedCompute::prepare calls the descriptor packer. An
immutable mounted TXD read called mounted_source, which called
MountedSample::from_classifier_access and tried to acquire that same
mutex to read the queue family. The classifier owner already captures the
family at allocation. Both its sample paths now forward that family.
Reveal captures the family during source gathering before preparation.
The constructor still validates the publication, immutable read and image
lease, rejects QUEUE_FAMILY_IGNORED, and recording checks family equality.
No timeout, watchdog or submission policy changed.

## City116 sustained frame progress

The 170-second normal startup check retained the caster stage 1-6423
diagnostic skip. The witness saw epoch 1225 present and finish CPU release.
Lighting recorded 38 times from epoch 1218 through 1255. The process reached
the time limit without another watchdog fatal or reported device loss.
This verifies progress across the previous stall. There is no per-sample
trace establishing which mounted reads ran on every frame.

The submitted frame captures for epochs 1220 and 1233 had identical SHA-256
digests and showed loading artwork. The first MV-14 batch still omitted all
180 draws. Its repeated group of 145 draws reported 1,461 missing bindings
across 24 slots. Follow the B628 volume producer and inspect the scene output
through the post chain before attributing the artwork to a fade.

## City117 tiled light volume

The [canonical queue](../live-anykyty/tilevolume-names.tsv) matches the
041FD97D call to 01BC6540 with the 041FD982 return, key 00500046,
dimension 3, 13 slices, format 2A (R32_UINT), one mip and flags 88h.
The planner registers a bare backing before 041FD9F9 publishes the
wrapper at B9AAB60. The two readers verify the slot, wrapper +8 and
child +28. The keyed owner requires the primary record at child +60,
the creating site, key, actual 3D view and live generation. A null
token at record +18 is valid on this path. Acquisition retains the
lease and requires tracked contents for mip zero and layer zero.

The separate writable view from 041FD9ED goes to B9AAB68. The main
view declares access 85h at 036A72AE and updates the +39C0 table at
036A7459 before 036A7605. The auxiliary path binds at 0091C95D before
0091CB2D. Both dispatch grids round X and Y up in groups of eight
with Z equal to one. Teardown releases the writable view first.
A tracked layout can also follow first initialization. These static
sites and the live sample resolution do not prove a dispatch wrote
this frame's volume.

Tiled fragment USER[4]+100h and CS124 USER[4]+150h both need unsigned
components. CS124 uses light_live::balance_hints version 2 on its
selected pipeline, including the textureless variant. The mounted
graphics check verified the fragment route in all 199 linked pairs.
The other 41 pairs still failed shader lowering.

City117 reached MV-14 at epoch 1236. Comparing its first complete
report to City116 with tools/census/tile_binding_delta.py matched
145 draw occurrences. All 145 explicitly resolved B628, with no new
or increased misses. The remaining 1,316 misses span 23 slots. The
full first batch omitted 180 draws. CS124 no longer reported the B628
failure but still rejected streamed light textures on the immutable
sample route. The submitted capture at 1247 showed loading artwork.

## City118 tiled lighting

The [tilebank evidence](../live-anykyty/tilebank-names.tsv) ties two MV-14 inputs to earlier engine publications.

- B780 at 036B6069 uses ID B9AAA8E, populated by table entry 39 at 0252BFE3 (A11AE320). Fragment USER4+0xe0 selects the primary black float view at E769EF0+28 when B3F0020 is zero or the selected B3F0030[B3EFE5C] child is null. The immediate bank at 06300961 supplies R16_UINT otherwise. The pipeline cache separates both sampled types for each recipe. Each mounted variant linked 199 of 240 recipes. All 199 consume B780.
- A1588 at 036B612F..036B6179 reads 3697FF0A via ID B9AAA90 at table 1+20. The one-element 16-byte read at 031140A6 uses CC56960. The full writable alias CC56948 is selected at 031140D7. MV-08 publishes the leased slice after CS273 or the transition clear and barrier, with frame and alias identities. Two zero counts publish nothing. Twelve linked recipes use the read-only input.

City118 recorded CS273 21 times. Comparing the same 145 draws with City117 using tools/census/tile_binding_delta.py resolves B780 145 times and A1588 eight times, with no new misses. Missing slots fell from 23 to 21 and occurrences from 1,316 to 1,163. All 180 first-batch draws were still omitted. Recording and descriptor resolution do not establish completed lighting or presentation.

CS124 now retains the streamed image generation, lease and uploaded mip range. The run rejected a CUBE during N1 upload. The shader queries at 22B4 and samples at 2330..235C require 2D views. The follow-up carries the view type through deduplication to descriptor validation so errors name the element and other inputs can be checked. It does not choose a cube face. Verify the selected light and remap against stock before changing this sampling contract. The follow-up has yet to run in the title.

## City119 history reads

The [C07 map](../live-anykyty/tilehistory-names.tsv) records the paired setup and the selection sites. The [mounted relocation correction](../live-anykyty/tileuser-names.tsv) supersedes the first two USER labels in that queue. Fragment table 0 starts at USER2 in these draws. The table index and the stage user-data register are separate coordinates.

| Input | Selection | Native contract |
| --- | --- | --- |
| B423, 812844E6, USER2+CE0 | 0092D11C, 009372B2 and 036B5B22 read B3EFE0C and B3EFEC0. Unless both bytes equal one, read E769EF0 primary. | Fixed 2D float view on the disabled path. When enabled the shader needs an unsigned view. |
| B423 enabled | Index B3EFF10 by one minus B3EFE5C. A present wrapper selects B3EFF30 at the same index, created at 063002AF on its child. | Lease the exact R32_UINT view from the texture bank with the current backing generation. Never substitute the primary for a missing explicit view. |
| B423 enabled with empty previous bank | 0092E0A1 and 036B8F25 use B3EFEE8 child +28. | C07 return 063018AD, key 004A004A, sampled R32_UINT. |
| B427, 90E25369, USER2+DE0 | Only when the low bit of B3EFE0C is set, 0092D241 and 009373D7 use the B3EFFF0 child primary, or E769EE8 direct if the wrapper is null. | C07 return 062FF19D, key 00510046, sampled A2B10G10R10_UNORM_PACK32, or a fixed float view. |
| B426, FC3BDE55, USER2+360 | The same low bit gates this update. 0092D2FA selects B3EFF80 at the opposite index if both mode bytes equal one. A null record or inactive mode selects E769EF0 primary. | 063003E4 creates the R32_UINT sample from the B3EFF60 child. B426 tests the record itself. B423 tests a wrapper. |
| B425, 28F6C2DF, USER2+440 | 0092AE99 and 0092D656 require B3F3DD4 equal to one. Zero B3F3E90 selects E769EF0. Nonzero mode indexes B3F45A0 by signed B3F3E60. | 06328498 and 063287A9 create R32_UINT views for the matching B3F4540 children. |

For a keyed primary the caller checks wrapper +8 and backing +28. The registry checks the bare root, primary record at backing +60, creation format, extent and generation lease. This proves which view is selected. Writer completion must still be established by the actual producer and tracked image accesses. The [adjacent publications](../live-anykyty/tileadjacent-names.tsv) preserve inherited state when a bind is skipped. The tiled pipeline cache and warmup distinguish B423, B425, B426 and B780 component choices for each recipe.

The first mounted test rejected the float reflection at binding 57 of tiled_lighting_standard variant 0 tile 0. Its source block starts at dword 2 with field 412. Moving the hint to USER2+CE0 targets the actual fragment resource.

### City119 verification

Six mounted combinations each linked 199 of 240 recipes. The 41 lowering refusals remain. B423 and B425 occur in all 199, B426 in 98 and B427 in 191. The component-hint unit test covers all 16 bit combinations. The staged build resolved all 994 imports against 1,071 exports.

The 110-second run used the same diagnostic caster skip as City118. The first MV-14 row 234 at epoch 1281 omitted all 180 draws. Comparing the 145 matching draw reports using tools/census/tile_binding_delta.py proves 507 new resolutions with no regression or unproved disappearance. B423 and B425 account for 145 each, B426 for 78 and B427 for 139. This reduces 1,163 missing bindings across 21 slots to 656 across 17 slots. B202, B495 and B496 account for 435 of those remaining. Active water at 009327F0 also affects B469, and B492 reports an unplaced water backing.

CS124 entered element validation and reported incompatible cube views at native indices 8, 9, 11 and 13 alongside independent missing slots. Four classifier steps prepared. MV-08 recorded 22 times through epoch 1302. CS2707 still lacks the shadow reveal and PO-16 row 97 still lacks a guest view record for the working tuple at +F0. The submitted frame at epoch 1292 shows loading artwork. These observations establish binding selection only. They leave draw submission, producer completion and world presentation open.

## City120 water and packed shadows

The [phase map](../live-anykyty/tilephase-names.tsv) follows the MainView calls at 0648E8AB and 0648E8DB. Both pass the pointer in BF04DF8. At 00932114 the publisher tests dword +8 for phase 43. The boolean argument at 0093211C means only bit zero of BF5F4DE and BF5F4DC can survive 0093280D, and phase 43 always selects E769EF0. Other callers can supply their own phase. This reconstruction only fills absent tiled samples.

| Slot | Active input | Validation |
| --- | --- | --- |
| B202 | BF63DB8, 0386D77C | D32_SFLOAT depth primary |
| B203 | BF63DC0, 0386D803 | D16_UNORM depth primary, only with nonzero wrapping sum of both indexed counts |
| B469 | BF63DD0, 0386D905 | R8_UNORM color primary |
| B492 | BF1A400, 00931DBF | A1R5G5B5 sampled primary of the packed shadow target. The storage companion exposes R16_UINT on the same image. |
| B495 and B496 | B9AACF0 and B9AACA0 | R32_UINT and R8_UINT at USER2+9E0 and USER2+D60. 00928B6A requires C16711A equal to one and bit zero of BE7780C before either new publication. Preserve inherited records when disabled. |

The packed-scene Vulkan fixture verifies wrapper, backing, sampled address, image, view and retained target identity. It rejects the companion and stale addresses after retirement. The host test needs SKYLINEVICE_RUNTIME_SYMBOLS pointing to the staged skylinevice_arena.svsym. The initial test process could not find this file beside its test binary. With the staged symbol path all 275 selected tests passed. Three mounted combinations linked 199 of 240 recipes each. All 199 use the two integer scene slots.

### City120 verification

City120 used the same 110-second startup and diagnostic caster skip as City119. On the first MV-14 row 234 the comparison retained all 145 diagnosed draws. The binding delta proves B202 145 times, B469 52 times and B492 73 times. It reports no regression or unproved disappearance. Missing bindings fell from 656 across 17 slots to 386 across 14 slots. This does not distinguish an active water view from the default for an individual draw.

B495 and B496 still reported null 145 times each. The two gates were zero in the eight historical passlist samples. Those samples do not establish the values or the inherited slot state at epoch 1258. Check the original context initialization, skipped publications and actual shader reads before mapping these to Vulkan null descriptors. All 180 first-batch draws were omitted. The submitted frame at epoch 1269 still showed loading artwork and MV-08 recorded through epoch 1279.

### Next buffer evidence

The mounted F9 read is class 3 E1931323 at offset 1270h. 02C20C13 initializes BDAF880 from the 2,048-byte span at BDAF8C0 and 02C20C27 publishes the semantic at BDB00C0. Both 009321D2 and 036A0990 select the shell. The update loop at 04016BBD scatters fields from 64-byte inputs into indexed 32-byte rows and 04016CD6 requests a full copy. Check the update and its payload semantics before reusing the initial allocation for the live fragment read.

## City121 tiled constants and optional water inputs

The [canonical map](../live-anykyty/tileconstants-names.tsv) connects the
two MainView branches to the same persistent lighting block. Both 036A096B
and 036A0A62 call 04016B60. The companion update runs before 036A0990 or
036A0A82 rebinds BDAF880. The deferred path also uses it at 009321D2.

032F266C clears the clean flag after the list changes. When dirty, read the
u16 count at BDAF878 and the row pointer at BDAF870. For each 64-byte row,
the dword at +4 selects a 32-byte cell in BDAF8C0. Copy eight bytes each
from +16 and +32, four from +48, then widen the byte at +52 to a dword.
Later rows overwrite earlier fields at the same index. Preserve the final
eight bytes and every untouched cell. The full copy at 04016CD6 precedes
the clean flag store at 04016D2B. A clean block still needs a current
binding. The native MV-08 handoff snapshots all 2048 bytes into the frame
ring and checks E1931323 against BDB00C0 for the F9 read at USER2+1270h.
Failed refreshes invalidate the previous publication.

00928B6A leaves both integer water slots unchanged unless C16711A equals
one and bit zero of BE7780C is set. A live wrapper alone does not establish
a bind. When a class zero pointer at context+40h+8×slot is null, 08526958
branches through 08526967 to 08526977. The VEX zero at 08526945 supplies
all 32 bytes. This evidence is specific to sampled images. The native
consumer requires an idle publication, matching semantic hash and word,
the reflected unsigned 2D type and Vulkan nullDescriptor support for a
disabled, empty B495 or B496. Active slots still require the primary view.
An inherited record must match the current view or pass the ordinary
record resolver. The comparison tool counts explicit empties by slot so
they can be distinguished from image allocations.

### City121 and City122 verification

Both staged PE checks used baseline f0936493 and staged 276761eb.
The 3,272 isolated sites and 1,844 open sites did not change.
City121 refreshed F9 with id 24h at epoch 1311. The render thread joined
tile warmup workers. A noninvasive CDB sample caught the in-process
MiniDumpWriteDump inside a heap reallocation with suspended workers in
the allocator and a zero-byte dump. The sample cannot identify the lock
owner. City122 used the same staged build with the heartbeat witness off.
The separate report-only switch was added and unit tested after this run.

City122 used the same 110-second startup and diagnostic caster skip 1–6423.
The first MV-14 report at epoch 1330 matches all 145 previously diagnosed
draw identities in City120. The table comparison can be reproduced with
`py -3.12 -B tools/census/tile_binding_delta.py target/ps5-kyty-city120.log.err target/ps5-kyty-city122.log.err`.

| First batch | City120 | City122 |
| --- | ---: | ---: |
| Complete incoming pixel tables | 0 | 122 |
| Draws with incomplete tables | 145 | 23 |
| Missing binding occurrences | 386 | 66 |
| Distinct missing slots | 14 | 11 |
| Recorded indirect draws | 0 | 0 |

All 23 incomplete reports identify B495 and B496 as deliberate empties.
The 122 successful table reports list Vulkan binding numbers without slot
keys. Their complete tables are observable, but the tool cannot prove
individual B495, B496 and F9 resolutions for all occurrences. The first
F9 refresh logged slot 9, ID 24h, generation 443. A446 accounts for 11
remaining misses and F8 for eight. The mounted F8 read uses 124C2194 at
USER2+1268h.

All 145 inspected draws lacked the CS2708 mask. Projection and lights
succeeded. The old diagnostic printed the error option for each, so None
meant success. Of these draws, 73 also lacked the CS2707 shadow reveal sample.
The other 35 draws still have an unverified light reader. No complete
pass receipt was published. Ten MV-08 groups recorded through epoch 1339.
The epoch 1332 capture showed loading art. No device loss was logged.
The release suite passed 283 tests with seven ignored. Eleven diagnostic
parser tests passed.

## City123 classifier input order

The [class zero table and publication map](../live-anykyty/tilebalance-names.tsv)
connects two more CS124 inputs to their earlier writers. City122 reached
the row 99 checks before the material dispatches. On the retail path,
036A51C6 and 036A51D5 capture the light rows and publish the constants
before the material work. The native job now keeps these inputs in its own
bind tables, consumes them once after CS2706 in range 70 and checks the
frame generation before using them. Reset drops any abandoned capture.
CS123 and CS124 still share one classification recording and one clear
receipt. The CPU inputs for CS123 are captured early. Its GPU dispatch
remains grouped with CS124, so the intervening work must not rely on its
outputs. Preparation failure leaves the classification unpublished.
Recording errors propagate to the job.

| Read | Engine choice | Native lifetime |
| --- | --- | --- |
| CS124 USER4+90, C98A8B9B | 036A7729 selects B9AAA4C and 036A7735 reads BF6DFC0. The full R32_UINT mask passes from CS2705 to CS2706. The graphics rebind at 036B6339 uses a different, reduced image. | The material batch checks the writer and sampled image, extent, format and subresource, then returns the selected view and lease only after both dispatches and receipt publication. |
| CS124 USER4+D0, 512C3DD2 | 062F7FD1 selects B9AAA48 and 062F7FDD reads BF1A470 for CS2712. Scene 19 uses R32G32_SFLOAT. | Pending lighting keeps the exact cluster input. Row 99 checks the same frame and compares the current scene primary image and view. |

Both paths check the engine ID, mounted semantic, stage, class, descriptor
shape and component type. The CS124 reflection cache version is three.

02F46AF0 also publishes 1138CD9D, 6F7DC6B0 and 8C2628F3 from the
opposite bank. The direct calls at 0091B9D9 and 063D390A alone cannot
prove what the earlier classifier inherits. A current row 180 buffer
cannot be substituted for an opposite-bank input on this evidence.

### City123 runtime check

The two release selections passed 284 and 18 distinct tests, including the
material storage and sampled subresource comparison and CS124 path tests.
Eight tests were ignored. The stage gate resolved all 994 PE imports.
A fresh census measured 3,272 of 5,116 isolated sites, unchanged.

City123 ran for 110 seconds with the caster diagnostic skip 1–6423.
The six-second witness logged the warmup stall without writing a dump
(`SKYLINEVICE_HEARTBEAT_DUMP=0`). Epoch 1300 recorded CS2712, CS2705
and CS2706 before checking the classifier. Both City122 and City123
reported 23 CS124 semantic joins, including C98A8B9B at USER4+90 and
512C3DD2 at USER4+D0. The complete binding error list shrank from 14 to
12. Neither of those paths failed its binding checks in City123. This
proves descriptor preparation only. Four classifier steps prepared and
the incomplete sequence did not record.

The remaining CS124 errors comprise six unresolved static bindings, two
missing buffer strides and four cube views at indices 9, 10, 12 and 14.
These indices changed from City122. Compare the selected light identities
and remap with stock before changing texture handling. CS123 also still
lacks the 1A24A439 input. Row 212 reported no projection or F11 error.
It failed because CS2707 requires the missing 754943FC shadow reveal.
Without that dispatch CS2708 cannot reduce its result. The first MV-14
batch still had 122 complete incoming tables on 145 matching draw IDs,
66 missing bindings and zero of 180 draws recorded. MV-08 recorded ten
lighting groups through epoch 1309. The submitted epoch 1303 capture
showed loading art. No device loss was logged.

## City124 classifier samples

The [instruction map](../live-anykyty/tilecascade-names.tsv) follows three slots from their engine producers into the CS123 and CS124 binding tables.

* B529 uses the class-zero ID for 1A24A439 stored at owner+8A. Both arms of 0092F9B0 test BED0A60 and follow BF1A470 through +8 and +28. When the classifier owner and gate agree, CS123 USER0+3A0 and CS124 USER2+3A0 share the scene 19 lease already held for cluster depth. A zero semantic preserves the prior slot and cannot establish this binding.
* B499 reads 814466D0 at CS123 USER0+3C0. The active branch at 00931024 reads the opposite scene's +61C8. The 216-byte bank copy at 06452826 carries both the primary wrapper and the four-level alias at +6210. Only the former matches the observed inline record 10185FC7E0 on backing 10185FC780. The native lookup checks the eight-level R16G16_UNORM factory request, pass 70 placement, generation, image and range. The image tracker must still establish readable contents.
* D122 at CS123 USER2+110 is a single float 2D sample. The class-one binder at 0643AE48 can publish a null auxiliary pointer from +270, which packs to 32 zero bytes at 08526A19. The clear captures the exact nonzero owner word for B6B5539D and passes it through the same job. Only a matching word, path, shader and enabled Vulkan nullDescriptor can consume that explicit clear. Skipped publication, lookup failure and non-null records do not authorize a null view. This carries no image transition or producer receipt.

City124 passed 322 host tests (eight ignored), 40 keyed-target tests and the staging gates. The 110-second comparison used normal startup, native post, the City123 diagnostic caster skip 1-6423 and a report-only heartbeat. The staged PE hash remained 276761eb6ac83eec645df480f2be9cc7dc5a83185c7ec341d1cecffe30e787c9. The DLL changes removed four binding errors without changing PE isolation.

In the first selector 2 packet CS123 reported two failures instead of five. B529, B499 and D122 cleared their binding checks. D124 still lacks F937ECB3 and B619 retains a previous value. CS124 reported eleven failures instead of twelve. B529 cleared, leaving B619, D125, A623/A624 and their strides, B627 and four cube views at indices 8, 9, 11 and 14. The cube indices moved since City123. Trace the selected remap before assigning any view. Four classifier stages prepared in both runs. Neither incomplete classifier reached dispatch, so Vulkan consumption of the new bindings remains unverified.

The first MV-14 batch still omitted all 180 draws. The same 145 draw identities had 122 complete pixel tables and 66 unresolved references across 11 slots. MV-08 recorded through epoch 1228 after heartbeat warnings. The submitted capture at epoch 1221 showed loading art. No device loss was reported. Local evidence lives in target/ps5-kyty-city124.log.err, target/city124-frame.png and target/city124-bindings.json.

## City125 scene tail order

The [canonical queue](../live-anykyty/tiletail-names.tsv) traces a second publication of B619. Entry 35 of the class-zero table at 09E1B0D0 contains CCDE6F6C. Its ID at B9AAA86 selects the same slot as owner+9A. At 063D365B the tiled binder loads BF1A4C0. On the declaration path it reloads the backing after 0023F890. At 063D36C7 it writes the changed sample from backing+28 into the rendering context. At 063D390A it calls 02F46AF0 for the opposite bank, including A623, A624 and B627.

* Both late MainView calls at 036B50F0 and 036B5142 enter 0091B310. Calls at 0091B330 and 0091CC1D pass different modes into 02E39BA0. The path through 02E3A49D calls 063D34F0. The direct branch walk from the late calls found no return to the row 89 or 99 call sites. One indirect jump remains unresolved. This route cannot establish a current publication for the earlier classifier.
* The other direct entry is the tail at 063D453D. Before CS123 and CS124, calls at 0643BDC4 and 0643C527 require a populated auxiliary+248 and a signed count of at least five. City124 selected UnifiedClearRaster with count two. An inherited record, a cleared slot and a missing native publication still need to be distinguished.

For a separate **stock Kyty** capture, pass `-Stock -Trace target/svtrace/tiles -TraceProbes tools/kyty/trace/probes-classifier-slots.txt` to `tools/boot/run-kyty.ps1`. The two probes start at 0643BDD9 and 0643C53D on the same seven-byte store to context+12124h, immediately before dispatch setup completes. They read the original RBX context and sample up to 32 hits each. Use `py -3.12 -B tools/kyty/trace/classifier_slots.py target/svtrace/tiles/probes.jsonl`. A bound pointer alone does not establish a valid view or generation. D124 is the physical slot observed for F937ECB3 in City124. Its semantic ID was not independently recovered in stock. No stock hits have been claimed. This spec targets the vendored svtrace runner, separate from the AnyKyTy import tracer.

City125-stock used the packaged title through the vendored stock Kyty runner. Both probes installed with five-byte near jumps. The 100-second timeout stopped the process without a hit at either site. The last logged AGC event was sceVideoOutSetFlipRate at return VA 08522333, sequence 111756. That is an observation point, not a diagnosis of the stall. The reader rejected the capture for missing hits. Local evidence is in target/svtrace/city125-stock/probes.jsonl and session.jsonl. Use the in-game AnyKyTy path for the next comparison. Do not treat either missing hit as a null descriptor.

### City127 paired classifier captures

City126 reached a visible balcony scene in AnyKyTy. A late debugger attach
interrupted the wait path, so City127 launched under CDB using the
[paired reader](../../../../tools/anykyty/README.md#paired-classifier-capture).
At 0643BDD9 and 0643C53D the current context in RBX still precedes each
dispatch. Read four hits per stage across three distinct contexts, with
owner byte 270 bit 0 set on every hit. All 56 record pointers were zero.
These are dispatch snapshots, not evidence that the bank is always empty.

| Hash | Native label | AnyKyTy index | Consumer |
| --- | --- | ---: | --- |
| CCDE6F6C | B619 | 644 | CS123 USER2+70 and CS124 USER4+B0 |
| 8C2628F3 | A623 | 648 | CS124 USER4+20 |
| 6F7DC6B0 | A624 | 649 | CS124 USER4+30 |
| 1138CD9D | B627 | 652 | CS124 USER4+130 |
| B6B5539D | D122 | 147 | CS123 USER2+110, explicit clear |
| F937ECB3 | D124 | 149 | CS123 USER2+F0 |
| 7FE58838 | D125 | 150 | CS124 USER4+220 |

Offsets are hexadecimal. Index by the running semantic ID shifted right
two bits. Resolve the hash via 0299ADE0's class tables and compare the
owner or global word where present. Read class zero at context+40 and
class one at context+39C0 with eight bytes per entry. Hardcoding the native
index would have read a different record for every hash here.

The native path keeps D122's original clear requirement. For the other
six hashes it verifies the slot, pending state, resolution and exact
reflected path. The A4C0 pair additionally requires the enabled owner bit
and absent scene pointer. Live F937ECB3 images keep their normal owner.
Zero buffer descriptors carry zero stride. Null stores have no backing
resource to publish or retire. A live opposite-bank value still needs a
verified lease. The capture does not identify that producer.

### City128 native comparison

The staged pair retained the City125 hashes. With the diagnostic caster
skip and report-only heartbeat, CS2705/6 recorded at epoch 1390. Five
classifier programs prepared, including CS123. CS124 selector 2 had 81
lights, 14 distinct textures and a 972-byte remap. Elements 8, 9, 11 and
13 were cube views for a reflected 2D array. City124 had element 14
instead of 13. Follow each sorted light and its sampling instruction.
A fixed ordinal rule would select different resources between runs.

The sequence did not record or publish a receipt. The first MV-14 batch
omitted all 180 draws. The same 145 draw identities as City124 contained
122 complete pixel tables and 66 unresolved occurrences over 11 slots.
The submitted frame at epoch 1398 still showed loading art. Caster
breadcrumbs advanced through frame 469 before the 110-second cutoff.

The census now verifies camera activation at 019593C4, restoration at
019595D5 and the embedded font upload at 032FEF30. Each check pins both
images, validates the replacement and follows the original continuation
or return. These three existing redirects explain the isolation increase.
No credit was added for preparation of the classifier programs.

### City130 classification and volume bank

The pinned CS124 program uses v74 for both the numeric load at 1684 and
the sidecar lookup replacing the mixed word at 1B60. At 16A4 the top two
bits of v21 (numeric +18) become v28. Only type 1 reaches the texture
query and five samples after 1BD4. Both transformed variants preserve the
branch to 23FC. Keep the sorted rows and full resources for other readers.

In City130 selector 2 saw 99 lights. Texture-bearing rows by type were
11, 51, 2 and 0. All 13 cube rows were types 0 and 2. Ten distinct active
views remained and the remap occupied 1,188 bytes. The AAB0CCB1 resolver
also returned the Uint stencil sibling. Six classifier stages prepared
with no failures. MainView stopped before recording during the tracked
contents check for CS123 USER[0]+380 C6F8AAEE mip 1 layer 0. No classifier
publication, new image capture, or completed reveal is established.

The sampled wrapper at BE45AE0 is published at 06419385. CS123 loads the
descriptor at 2F4, queries extent at 318 and samples with explicit LOD
at 6EC and 7C4 using v62 converted from v36. CS124 uses USER[2]+380 at
294, queries at 2B8 and samples at 644 and 71C using v68 converted from
v5. A base-only view cannot stand in for these consumers.

Job 36 was logged as unowned and skipped. Its stock calls at 031826DF
and 03187B3D reach 064252B0. The producer uses the texture dimensions at
+38 and +3A after the wrapper's mip shift from byte +12. The dispatches
at 064261B6, 064262AF and 064263A6 use the active extent, quarter and
half respectively, in groups of eight with Z equal to one. The latter
two use the pass selection at +215. The first uses +1CD. Map the exact
views created at 06419544 through 06419733, selected stages, conditions
and earlier producers before implementing the batch. The static dispatch
sites are [queued for canonical review](../live-anykyty/ambient-bank-names.tsv).

## City131 density shadow mips

City131 logged the type 36 thunk `03180370 → 03180380`. The dispatcher
resolved it on a private copy of the job. The facade still saw the
original address and matched only the body, so it skipped the density
batch. MainView again stopped at the CS123 contents check for C6F8AAEE
mip 1, layer 0. Commit `3b00934fb` accepts both addresses and keeps the
rest of job 36 marked unowned. City131 predates that fix.

The [static site map](../live-anykyty/ambient-bank-names.tsv) connects
the graphics call at 031826DF and async call at 03187B3D to 064252B0.
02998F39 stores the selector for hash 26C64F92 at BE45378. In mounted
effect 317, `scattering_transmittance_system`, technique 2 supplies the
following operations on the BE45AE0 density shadow image.

| Dispatch site | Variation and stage | Sampled input | Storage output |
|---|---|---|---|
| 06425F2F | 21, CS1290 horizontal blur | BE45AF8 | BE45B10, mip 0 |
| 064261B6 | 19, CS1288 mip generation | BE45B40, mip 0 | BE45B18 through BE45B30, mips 1–4 |
| 064262AF | 22, CS1291 quarter extent | BE45B58, mip 3 | BE45B20, mip 2 |
| 064263A6 | 22, CS1291 half extent | BE45B50, mip 2 | BE45B18, mip 1 |

**The CS1290 base writer is still unported.** The range 26 batch starts
at CS1288 and requires valid mip 0 contents. `ambient_bank.rs` preserves
the semantic IDs, dispatch order and shifted extents. `density_views.rs`
checks each sampled or storage view against its mip, layer and generation.
`density_dispatch.rs` preserves reflected binding numbers, including
CS1288's output order of +20, +80, +40 and +60. `density.rs` validates
and retains the batch before recording, then prepares access per dispatch
so the final pass reads the rewritten mip 2. A preparation failure logs
the omission. The routing change alone establishes neither GPU completion
nor usable explicit LOD samples in CS123 and CS124.

City132 reached the preparation path through 03180370. Both CS1291
passes prepared. The only program error was CS1288 at 064261B6,
`unadmitted tiled SPIR-V capability 5350`. The original sample at PC
007C uses implicit LOD. The lowered module requests linear groups for
derivatives. The local adapter advertises both KHR and NV compute shader
derivatives with computeDerivativeGroupLinear true. The old logical
device enabled neither. The whole batch stayed unrecorded and CS123
stopped at the same mip. See the [verified names](../../../../tools/ida/batches/densitybank/README.md).

City133 negotiated linear derivative groups on the logical device. Tiled
compute checks the enabled feature before admitting capability 5350.
Job 36 recorded three range 26 dispatches at epoch 1156, slot 1,
generation 385. All six classifier stages prepared. MainView advanced
past C6F8AAEE to 814466D0 at USER[0]+3C0, mip 1 layer 0. Its semantic
ID 07CC selects B499. Follow the active cascade wrapper at +61C8 and
the E3D1C30 default in classifier_shared.rs. The failing log does not
distinguish those routes. The named stop precedes proof of submission,
GPU completion or correct base contents. Caster stages 1-6423 stayed
disabled for this diagnostic boot.

## City134 carried casters

City133 recorded 104 draws on slice 3. Two requests on the same carried
object kept the atlas incomplete (mask 7). The kind 0 draw selected
trunk_wind pass 33. Its direct VS6680 has USER[10] bit 28 clear, no
queue descriptors, samplers 30/31/32/34, ripple fields 14/26, plane 25,
and image bank/count 9/35. The [direct binder](../../../../crates/skylinevice-arena-host/src/prim/native_geometry/ordinary_storage.rs)
keeps the existing model transform and resolves wind resources with the
original proxy key. The indirect variant keeps its separate relocations.

On kind 3 the same object's 0x152310851850 has bit 18 set. At 06344139
the +E8 selector 01914620 takes the nonzero arm. The [state pair](../../../../tools/ida/batches/casterscope/README.md)
selected by 011E66E0 provides row 15 during the fourth slice draw at
06344466 and row 14 after it, including on an omitted draw. The stencil
reference is separate. This applies to input 1, jobs 23 through 26 with
no pass override. The input 64 path stays separate.

City134 reached a different list population at epoch 1424. Kind 3 went
through to trees_standard_wind technique 18, variation zero, pass 22,
VS6470 and PS6422. Its missing direct wind resources and proxy 063540A0
on slices 0 and 3 left a mask of 6. The slice counts cannot be compared
as a speed measurement. The test did not establish a completed trunk
draw. CS131 still requires all four depth slices. Both the CS132 loop
and CS136 mip tail depend on earlier writes.

The aggregate preflight identified only one missing external scene
input. CS123 USER[0]+3C0 selected the active +61C8 wrapper 10185A9CC0
with backing 10185BD800, record 10185BD860, R16G16_UNORM, eight levels.
Its mips 1 through 7 lacked tracked contents. The same backing appears
in the cascade processing views. At PC 1A50 CS123 queries dimensions,
then computes a footprint LOD at 1A70..1AA8. The four explicit samples
at 1AD4..1AF4 consume it. Preserve all levels and require the complete
producer before dispatching.

## City135 compound and direct tree routes

The A38C768 vtable at +30 routes to 063540A0. In 063424C0, jobs
23 through 26 select 06342505 for all counts via mask 100001FE40000h.
R12 stays zero and the 06342640 member loop is inactive. The supported
path runs the title's 02603D00 invalidation and uses the existing
06344070 carried renderer. The +148 callback 063DFAD0 returns immediately
when bit 2 of +126 is clear. The native route refuses the active technique
case, the +318 child at 06343260 and the +374 bit 6 route at 063433C0.
The +80 and +88 methods are the same as the existing carried path.
Their full stock effects have not been independently verified here.

In the mounted main member, effect 806 technique 18 variation zero pairs
VS6470 (code 22514ee097c57391) with PS6422 (b04382281719a5fa). City134
showed the same direct sampler and ripple relocations as VS6680. B612
moves to field 16 in the texture variant. The mesh and fragment selector
use word 10. The fragment also reads word 11 for its private material.
Keep the direct selection separate from queue variants and validate the
stage identities before claiming the sampler array.

City135 recorded 137, 52, 250 and 225 draws in the four slices. No lists
were pending. CS131 recorded [32,128,1] and CS136 [1,4,1] at epoch 1258,
slot 1, generation 419. The active +61C8 backing 101862c900 passed scene
preflight. A subsequent selected image read failed at mip 1, layer 0.
The log did not identify that image. Recording alone gives no submission
or completion evidence.

City136 projects a whole upload across the leased mip and layer counts
before a first ranged barrier. Missing and partial state stay distinct.
A failed read now includes the owner, image, range and tracked layouts.
This boot stopped earlier at epoch 1340. Slices 0 and 3 had pending
views 201 and 208 of object 10347fe5b0. +374 was D2. At 0634252F bit 6
selects 063433C0 with object+1A8 instead of 06344070. Bit 5 is clear,
so the +1D0 second block is inactive. The first block checks the +100
handle against the occupancy bitmap and entry before resolving its model.
Preserve the early exit at 06343F9C. Never count the default body as
the embedded draw. CS131 lacked a complete depth receipt and 814466D0
lacked mips 1 through 7. The earlier selected image read remains unverified.
Both runs used the diagnostic 1-6423 caster skip and report-only heartbeat.

## City137 embedded blocks

The [canonical inputs](../../../../tools/ida/batches/embedded137/README.md)
connect 0634254B and 06342571 to 00324390. Select the occupied +100
resource and +58 owner. Preserve the skinned lane split for 32/64 and
the alternate material tag scan. Input 1 jobs 23 through 26 use the
raw pair or the model's 48-byte pose row, with the same offset in the
previous table when its pointer, count and ID are valid. 06555F40
brackets the second draw with 1 and 0, including native error returns.
Indexed LOD selection without a forced lane, child traversal, state-only
and unsupported pass variants stay pending.

City137 recorded 144, 53, 252 and 226 draws without pending entries.
All six selected CS123..130 dispatches recorded at epoch 1287. The
sampled world route reported present for 1287. Private proxy work
advanced through epoch 1311 before timeout. No embedded draw marker
appeared, so the two blocks have fixture coverage only. The title PNG
still showed loading art. This diagnostic run skipped caster 1-6423.
CS137..154 reported nine unresolved inputs, which prevented the
CS2707 reads. PO-13 observed colour, depth, motion and camera but no
provider call. A frame receipt does not prove a visible world.

## City138 reveal inputs

City137 reached all six classifier dispatches. Reveal still lacked nine inputs. The [canonical evidence](../live-anykyty/reveal138-names.tsv) and [verified export](../../../../tools/ida/batches/reveal138/README.md) identify their producers.

| Semantic | Source and consumer |
| --- | --- |
| 78262FB4 and 814466D0 | 00930E30 selects the opposite parity depth bank at +61B8 and current primary mask at +61C8. Preserve the keyed view and the full mip and layer dimensions during image tracking. |
| 36D8D85F | The optional wrapper falls back to the title's E769EE8 texture. |
| 42B234AF and 0165AF8A | C167830 supplies words at +30E and +31E. The inactive arm publishes the default only for the indexed texture. A missing child of an active wrapper remains unresolved. |
| B2D1C3BC | The rotating C37C600 table provides the sampled skin buffer through child+28. |
| 124C2194 and ADEDFF3F | Read 128 hair bytes from the selected C37AB18 row and 48 heightmap bytes from BF69608. F8 is also inherited by tiled lighting. |
| 72161051 | Job 74 clears BF6DFA0 flags via BF6DF98 before reveal reads USER2+50 as a single-component R32_UINT texel buffer. Require matching frame, root, Vulkan buffer and allocation lease. |

Mounted tiled_lighting CS2702 computes group*64+lane, compares against s2 and stores zero for each selected word. The equivalent Vulkan fill spans exactly count*4 bytes. The recording retains the allocation and writer, orders prior uses before transfer and exposes transfer writes to shader use. The weak receipt alone cannot establish completion. The deferred G-buffer pass 2 and AF2A0 lists remain separate.

City138 stopped at the first job 74 identity check. The census key 349bd8bfbfd3d872 identifies the program. The independently hashed 272 code bytes give dc58ddd3c7230a6b. City139 checks length and code hash and tests rejection of the program key.

## City140 and City141 transform order

City139 recorded 115,200 eye flags and reached the reveal descriptor checks. The two remaining lookup failures were distinct. 0299A98D stores 78262FB4 into C0369E8 and 00931162 loads it for B261. The adjacent C0369EA selects B498 for another texture. The sampled skin record is the child+28 alias, separate from the direct writer registry. Use the sampled binding's suballocation offset, range and lease.

City140 stopped earlier. Object 10350a31e0 in slices 0 and 3 had +374 flags 9452. Missing embedded draws for views 201 and 208 prevented the CS131 receipt. The classifier then found 814466D0 mips 1 through 7 unwritten. The [callback sites](../live-anykyty/pose141-names.tsv) select proxy vtable+B8 and +C0 with bit 7 clear. A38C768 resolves 028A9980 and 0634FF60. Both decode the packed XY and Z scales before composing the model pose. Bit 7 set keeps the inline matrices. A rotated-pose fixture distinguishes the orders.

City141 recorded 139, 52, 259 and 229 caster draws. The first +1A8 witness used the inline path with 32 poses and two draws. It does not prove a live virtual pair. At epoch 1323 all six classifier dispatches recorded and the reveal audit reported no missing inputs. The first CS137 packet still failed. USER2+50 defaulted to Float for the R32_UINT flags and push fields 7 and 8 lacked their byte strides. Seed Uint only for A-table 72161051 at that path. The validated flag and skin allocations supply strides 4 and 32. The sampled presentation still showed loading art. Caster exclusions 1-6423 remained enabled.

## City142 classifier image arm

The CS137 packet now seeds an unsigned component hint before first lowering when USER2+50 is linked to table A and 72161051. The descriptor must still be a read-only uniform texel buffer. The flag and skin stride entries are 4 and 32 bytes. Tests reject a mismatched table or semantic.

The normal diagnostic boot recorded the 115,200-flag clear at epoch 1321 and 139, 55, 252 and 226 caster draws. Five of six classifier stages prepared. CS123 USER2+D0 selected D9865C25 at B622 with a null BF00018 wrapper. 0643BB14..22 intersects E676600 and C2FD0A0. 0643BB28..51 selects BF00018+8 with BF032F6 bit 0 and a nonzero mask, otherwise E77D1F8 (RetailDefaultTransparentBlack2dSlot). The active branch requires a real publication. Do not silently substitute the inactive texture. The classifier withheld its range-70 output and CS137 did not run. CS2707 and PO-13 stayed omitted.

The sampled presentation receipt was for 1321. Private proxy work reached 1346 before timeout. Local evidence is target/ps5-kyty-city142.log.err and target/city142-frame.png. The image shows loading art. No completed world image or provider evaluation is established.

## City143 hair tile publication

Row 180 owns the R8_UNORM coverage plane at shell+30 (key 00940020, ceil of each dimension divided by 16). 040B9AB3 creates it and 040B9B23 stores it. The +38 alias shares the allocation. The native bank keeps the guest wrapper null. Job 79 at 011E9820 selects range 43 through 011EA170. The value 57 selects a rotating bank. A recorded clear holds the allocation and publishes its generation for a matching classifier frame.

011E9A5E and 011E9A83 feed the two ordered lists to 02AB5370. The selector checks visibility, pass bits, exclusions and draw counts. Nonempty lists still need the coverage draws and tiled resolve. 03142D58 prepares the indirect data, 03142D7A binds the alias and 03142F90 dispatches variation 7 at offset E0 on shell+20. Publication stays withheld for incomplete work. See the [canonical sites](../live-anykyty/hair143-names.tsv).

At 1206 bank 1 recorded an empty clear. The classifier selected Default(TransparentBlack2d), so the active BF00018 read remains unverified. Four caster slices recorded 130, 45, 191 and 192 draws. The reveal audit had no missing inputs. CS137 selector 11 stopped at the tiled comparison sampler check. CS2707 and PO-13 remained omitted. Local evidence in target/ps5-kyty-city143.log.err and target/city143-frame.png shows loading art fading toward black. The diagnostic caster exclusion remained enabled.

## City144 comparison samplers

The tiled pipeline follows SPIR-V Dref sample and gather operands back to their actual sampler and image bindings before set relocation. The immutable sampler uses the decoded comparison operation, including NEVER. Descriptor preparation requires a float sampled depth view and device support for comparison. Ambiguous pairs and conflicting sampler uses remain rejected.

At 1306 the decoded +1A8 path recorded three draws for 32 poses. Six classifier stages recorded. The reveal loop reached CS144 selector 11, binding 27, USER[2]+460. The mounted side table for each of the 18 variants maps this to 36D8D85F. The view failed the comparison check. CS2707 lacked the shadow result. The frame watchdog ended the run before the requested capture. Local evidence in target/ps5-kyty-city144.log and its .err companion.

## City146 tiled inputs

0092F9B0 selects BE85BB8+8 when the auxiliary cascade wrapper exists and E769EE8 otherwise. The reveal path represents the latter White2d constant as a D32 image cleared to 1.0, with its own allocation lease and transfer to shader read tracking. The ordinary classifier view stays unchanged. City146 observed R8G8B8A8_UNORM on this branch. There is no live proof of the separate 00470036 wrapper on this run.

Mounted standard, wetness and underwater VS6348 pairs share the following fields. [The canonical table](../live-anykyty/tile146-names.tsv) records the selectors. Runtime slot IDs must still agree. Null table entries alone do not authorize a default.

| Table and dword | Semantic | Producer and selection |
| --- | --- | --- |
| A 62 | B2D1C3BC | The same worker-selected 2047 by 32 sampled alias used in reveal, validated by root and backlink. |
| A 90 | CE94CDE4 | 00932736 reads BF1FEA0+28. Row 180 owns 128 records of 48 bytes and exposes the allocation only after the full 0406A3F5 copy records. |
| B 336, 144, 208, 220 | 89725666, 97BCF2FB, 4E50E024, 17C3730A | 0092B060 selects records at backing+28 from BDB0460..78. Missing backings select transparent black 3D except dword 208 which selects 2D. |
| A 30 | 8311FF80 | 00933BFE reads C37AD70+28 or null. 02BC008A calls the structured factory. Payload role unresolved. |
| B 464 | A8B3F448 | 00932788 reads BF1FEB8+28 or null. The 02997806 lookup uses 438270DE. |

At epoch 1264 the four slices recorded 137, 53, 261 and 230 draws. All six classifier stages recorded. The last logged variant was reveal slot 14. The heartbeat reported 31 seconds without a frame end and the sampled lane had zero pending GPU work. 08BD3A40 fired before submission of this epoch. These logs do not establish which individual operation consumed the interval. The test build, IDA refresh and site build overlapped parts of this diagnostic run. No completed reveal, tiled draws or gameplay frame established by City146. Local evidence in target/ps5-kyty-city146.log and its .err companion.

## City147 reveal and mask dispatches

The render thread snapshots engine inputs, shader links and scalar ring slices. Up to six workers prepare independent stage variants and immutable descriptor packets. Dispatch order, publication and recording remain on the renderer thread. Preparation returned all 18 packets in 8.7462757 seconds, with zero quads. Range 70 published BF0 1313 and companion 1314. CS2707/2708 recorded and the first tiled consumer resolved the R8_UNORM mask. Neither the dispatch log nor the sampled presentation proves useful shadow pixels.

At 1272 MV-14 omitted 131 draws at the R32_UINT blend check, 35 for unverified light readers and 14 for missing inputs. A209 and A446 appeared in the resolved list. The four texture-bank fields no longer appeared in missing reports. A213, A472, A747 and B439 remained unresolved. The light mask alone cannot complete the lighting pass. PO-13 remained observation only.

The capture at target/city147-frame.png shows loading art. The final proxy witness reached epoch 1304 before the timer. See target/ps5-kyty-city147.log.err. Both deployed community bundles matched the build, with 14,811 anchored entries, 265 reviewed and 1,620 documented installed hooks.

## City150 cold graphics

City149 preserves integer output bits and write masks in scene 10 while retaining the floating-point surface blend equation. The A213 and B439 readers validate both semantic IDs and the selected backing before use. At epoch 1231 the classifier, reveal and mask dispatches recorded. Lowering 144 shader pairs took 5.44 seconds. The game watchdog at 08BD3A40 ended the process before the draw report.

City150 captures immutable graphics state on the renderer thread and creates cold Vulkan pipelines across six scoped workers. The first resolved draw supplied a descriptor capacity of 86 at epoch 1324. The 18 reveal packets prepared in 299 ms. The graphics queue had 145 candidates. Pipeline 32 completed after 7.40 seconds and 64 after 14.36 seconds. The last sampled heartbeat was 26 seconds after the previous frame end, with no pending GPU work on the sampled lane. The game watchdog fired before the batch joined. Local logs are target/ps5-kyty-city149.log, target/ps5-kyty-city150.log and their .err companions.

The [diffuse selector map](../live-anykyty/grid150-names.tsv) links A472 to A929D9EC and A747 to 4538D68E. The latter can select B3F0310 or B3F0300, force B3F0300 or use a bank of B3F02E0. An allocation alone cannot prove the selected writer or content. The native MV-10 group still skips the screen probe sequence.

## City151 sustained loading

The staged build used a 16-pipeline cold creation budget per batch. The diagnostic run kept the 1–6423 caster skip and report-only heartbeat. It presented world generation 1358. MV-09 prepared all 18 passes in 298 ms. CS2707 and CS2708 recorded. The first MV-14 batch recorded 0/180 indirect draws. Its omissions included 118 deferred cold pipelines, 35 unsupported shaders and six missing inputs. Later failures included the unsigned empty scene binding B495 and A490 texel strides.

The five submitted 3840×2160 PNGs under `target/city151-frame*.png` show why a short timeout is misleading. Epochs 1370, 1377, 1388 and 1463 were byte-identical loading artwork (SHA-256 prefix C67DC87F3A7A). Only seven epochs elapsed between the first two captures in 162 seconds. Epoch 1927 at about 863 seconds showed a black screen with a small spinner (661F3F81576B). MV-08 reached 2007 before the runner stopped Kyty at 900 seconds. The captures establish a loading transition. The world scene and fade remain unverified.

At epoch 1476 CS2705 USER0+3A0 binding 7 failed sampled reflection. CS2706 reported no independent failure. The absent mask receipt prevented 145 MV-14 draws in affected frames. At 00932153–0093218B the shared flag test selects the scene 26 primary or E769EF0 opaque black and reads the selected +28 record. The existing unsigned hint covers R8_UINT scene 26. The black selection needs float reflection. Verify the actual acquired variant and downstream recording in the next run. See `target/ps5-kyty-city151.log.err` and `target/city151-run.txt`.

## City152 first tiled attachment use

The CS2705 component now comes from the held USER0+3A0 image. Only the float selection needs another lowering. Every other descriptor must match before the existing inputs are used. The mounted test verified both variants. This run ended before the late scene gate could be observed again.

The normal boot with diagnostic caster exclusion and report-only heartbeat exited 321 at epoch 1279, before any timed capture. Row 234 tile 0 group 0 variant 0 reached the first PS6175 LOAD check. The mask producer was ready for a 20×12 grid with multiplier 3. The audit showed 99 rows and 91 textures in the fixed 128-element bank. No indirect draw recorded. Native scene color FF2E6E3CD0 from 04236DAA lacked first-use state. Scene 10 FF2E6EAED0 from 042382E9 uses the same publication pattern. Both 2560×1440 images need the original creation clears registered with their leases. See `target/ps5-kyty-city152.log.err`, `target/city152b-test.log`, `target/city152-material.log` and `target/city152-census.txt`. The PE pair is unchanged.

## City153 scene initialization

Register scene color and the scene 10 R32_UINT target with the shared first-init queue at fresh publication. The original owner supplies the clear and lease. Scene 10 mirrors the shared backing usage in SceneTarget::describe. Reusing an existing publication does not enqueue a new clear. Neither the draw nor the consumer can overwrite an earlier producer to repair an absent LOAD.

At frame 1279 PS6175 passed attachment checks and stopped on image FF361400D0, mip 3 count 5, layer 0 count 1. The light precheck required general tracker coverage before View::transition could use the upload owner. The streamed path already validates the suffix and retains its exact snapshot through use_image. Route only those views and mounted dictionary views through their upload owners. Preserve all frame, layout, feedback and other producer checks. No indirect draw recorded before exit 321. Logs in `target/ps5-kyty-city153.log.err` and `target/city153-test.log`.

## City154 streamed light textures

City154 passed the preliminary light checks at frame 1256 and collected one input error in the transition loop. PS6175 sampled FF2FBEE4D0 R16G16B16A16_SFLOAT mip 0 layers 0–6. No indirect draw recorded before exit 321. See `target/ps5-kyty-city154.log.err` and `target/city154-test.log`.

The half-resolution ambient array at 0D0B54F8 matches this shape. At 01BC50D3–01BC5129 the title halves the width, supplies seven layers, one mip, flags 88 and format byte 0A, then calls the generic texture constructor at 01BC5120. Its storage alias is built at the 01BC5203 return and 01651AEE reads the sampled record at +28. The generic empty path misses the initial clear already used by the sibling GPU targets. Verify this inference by registering the fresh allocation and checking the consumer. Initial state cannot prove that the ambient compute dispatch ran.

## City155 late loading and first tiled draws

The 1800-second boot ran for 1472 seconds before exit 321. The caster exclusion and report-only heartbeat remained enabled. Registering the fresh half-resolution ambient array at 01BC5125 passed the seven-layer dependency check. This proves first use only. The first 16 indirect draws at 1346 reached the sampled presentation route. At 1355 the warmed batch recorded 139/180. There were 35 unsupported shaders and six draws requiring A472 and A747.

The engine skipped shadow reveal at 1385 (036ABBAD bit 0 clear). The earlier BE85BE8 write belonged to another frame. CS2707 lost semantic 754943FC, the CS2708 mask was unavailable, and all 180 draws were omitted. The earlier draw count cannot be assumed for this state. Preserve the frame check. The diagnostic log reached 872 MB because successful handles changed the omission key. The subsequent patch retains resolved slot identities and errors without formatting successful resource handles. Its regression passed, live volume remains unmeasured.

Epochs 1374 and 1451 show the same artwork. Epochs 1917, 2277, 2597, 2927, 3269 and 3639 show identical black spinner frames (SHA-256 prefix A0D4B4F368AB). The CPU receipt reached 3805 and the GPU ledger showed 3802 issued and completed with zero pending. At 3806 model phase 0 at 0009B250 refused prebuilt[2] scalar ID 1 from 002EBB00, standard_uber_4lyr_spx_dm_hbb_uv3 pass 1. This explains the exit. It does not establish why the spinner persisted. Local evidence in `target/ps5-kyty-city155.log.err`, `target/city155-frame*.png` and `target/city155-run.txt`. The PE hash pair and coverage remained unchanged.

### UV3 material verification

The mounted UV3 passes use 11 mesh and 12 pixel user SGPRs. The pixel shader reads the material table at USER2+560 and the record through USER11+40 hex, matching the existing 17-word four-layer encoding for prebuilt[2]. Pass 1 uses MS5175/PS5192 (mip loads 1E2C, 1F58 and store 3628). Passes 2 and 4 use MS5176/PS5193 and pass 3 uses MS5175/PS5194 (mip loads 1E28, 1F58 and store 35DC). All site offsets are hexadecimal relative to the pixel body. Keep these hashes and pass numbers separate from the original four-layer material. The mounted census planned all four and checked both ripple inputs. 71 focused and four mounted tests passed. See `target/city156-model.tsv` and `target/city156-model.log`.

## City156 optional water strip

City156 captured loading artwork at 1303 and a black spinner at 1564, 1937 and 2306. The UV3 effect was served. The recorded model at 2400 was standard_dirt_pxm pass 20. The wet update recorded four records, 12 dispatches and 59 barriers. These commands do not prove GPU completion. The subsequent secondary list stopped at 062DA4E7. See `target/ps5-kyty-city156.log.err`. The two diagnostic log samples compare equal counts of recorded lighting frames. Loading times differed.

The scene callback receives BF63DF8 at 065143D6. When the saved enable, +44 count and queue length permit, 062DA4C1 selects state entry six. The independent secondary variation is two, technique four, pass 13. VS6765 adds the first row in vertex USER6 to the instance ID. PS6827 reads 314B8C17 at USER4+20 and shares the 07487391 camera block at USER4+50 with the vertex shader. The last camera load ends at byte 1DF. Keep absolute seed and neighbor indices, the two scene colors and D32 depth. Draw four vertices per instance, then release the original bindings. The 115 focused checks included the mounted raster export and row 127 selection.

## City157 water descriptor layout

City157 exited 321 at the binder. The general water shader export checks had passed but did not exercise this pair in water_bank_plan. The mounted pass 13 VS6765 hash 772A4E0E580A3466 has seven user words including the first row at 6, then buffer stride 0 at word 7. PS6827 hash 774EEC6DF9F0F4E6 has strides for local bindings 2 and 4 at words 6 and 7. Fragment binding 11 counts the sampled D2 float bank at local binding 3. Preserve local references when relocating the layout. Logs in `target/ps5-kyty-city157.log.err` and `target/city157-water.log`. Both files published by the community build, index-DIQqQOTV.js and RendererPage-D-VwyWSE.js, matched the public host by SHA-256.

## City158 water strip

City158 used the City157 diagnostic options and the water binder from eef579e37.
The focused suite passed 116 tests. The staged PE hash begins 276761eb6ac83eec.
At frame 2380 the 062CFC70 owner recorded the secondary strip at 2560×1440
with first 122 and count 1. This clears the earlier binder stop. It does
not establish a visible water contribution or the individual UV3 draw.

The tiled lighting pass recorded 139 draws and omitted 41 at 1267, then
recorded none and omitted 180 at 1297. Neither had a complete pass receipt.
The first two captures matched. The next eight from 1858 to 3753 had
SHA-256 prefix 269BA629CB80. The 1,800 s timeout stopped Kyty after lighting recorded frame 3796.
Local evidence is in target/ps5-kyty-city158.log.err, target/city158-run.txt
and target/city158-frame*.png.

City159 and City160 reused the staged pair. The two scans verified 27 camera
and 11 frame constant calls. State & targets reached 299/371 and Render jobs
121/370. The two outstanding Resource access calls remain visible at 745/747.
Both site builds and 282 census tests passed. No runtime change was made
for these reviews.

## City161 weathering access

The shared 062FDC60 entry declares flags and sample access through S1. It
preserves the two ID checks, per-lane dirty bits and changed-slot release.
The weak callback is zero in both images. Both callers discard RAX.
The existing classifier export distinguishes the shared entry by its mapped
site address. A nonzero legacy slot reference cannot be released through
the absent console queue at +12180. The owner stops before clearing it.

City161 used the City158 diagnostic options. The original PE hash is
f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4.
The staged PE hash is 1f4e66f488db752079961bd0dc5f3c4978ac6d30821aca468ee9c9d230abfdd1.
The only changes from City160 are the six-byte entry, the appended 38-byte
thunk and .svtext virtual size. Import, attach and loader checks passed.

In target/ps5-kyty-city161.log.err the native MV-06 route recorded CS3145
and CS3146 and published the CS3147 indirect arguments. The guest entry
itself was not observed. Range 54 recorded 123 draws in slice 0 but left
list 3 proxy 10341D78D0 pending. Its +1A8 draw had input 64, kind 0, view
201h and pass 1017472800. The separate MV-07 prepass omitted proxy
114FD12850 item 14, ped_standard_lod_muv_alpha pass 57 with program
present and pipeline and storage absent. CS131 saw mask E at frame 1332 and withheld the min/max
chain. CS123 rejected missing mips 1–7 for 814466D0. Exit 321 was a
named refusal before the first capture.

## City163 mainview rt access

City162 used the City161 PE with the embedded override in the rebuilt host. The first four range 54 slices recorded 123, 39, 231 and 215 draws, with no pending lists or errors. The embedded view 201 observation alone does not establish its input index. CS131 and the shadow reveals proceeded. Tiled lighting reached 139 of 180 at epoch 1277. The CS131 receipt was absent at 1288 and all 180 draws were omitted at 1306. The first two captures show loading artwork and the third shows a black spinner. This is diagnostic startup with caster stages 1–6423 skipped.

City163 retargets the stock MainView call only. The native range 41 route continues to use the same Rust scene consumer directly. The guest route checks BDB7AB2 before requiring TLS or a current recording, retains the marker and scene leases and declares the registered sides and scratch in order. The new stage retains 994 import addresses, the complete previous thunk prefix and the other two calls to 064137D0. Only the displacement at 0369F89D changed in title code. Staged SHA-256 b8d397b2dfea03bf53ffe7121da258da1db41e687a26c176eb8a683a492b9efe passed the loader gate, two installer tests, 16 focused host tests and 284 census tests. This establishes routing only.

## City165 prior color storage and fade

The last lighting epoch in target/ps5-kyty-city162.log.err is 2990. Captures 1 and 2 showed artwork and 3 through 6 showed the spinner. At about 19 minutes the title selected job 15 range 135 with previous fade positive and K true. PO-25 row 170 stopped at 03852F7F with live layers [(0, 1)]. The original call sets R8D=2 at 03852F43. The decrement at 062B343F precedes the comparison at 062B347D, so this takes the private route at 062B35CA with copy 062B3627, raw 062B3912 and final HDR copy 062B3542. No visible world transition was established.

City165 protects the existing allocation branch of 01BC7E10 at 01BC7EFE. Selector 14 retains the original guest bucket release, skips native storage and refuses absent legacy segment ownership. Registration resumes at 01BC811E. All 995 imports and the earlier thunk prefix match City163. The only modified title bytes were the ten at the storage branch. The loader gate, ELF installer checks, 48 focused primitive tests and 287 census tests passed. The paired census also requires inline release, state allocation and normalized view detours. The trap calls 062B7290 and 062B7488 remain open. No execution of the new arm has been observed.

## City167 private blur

The City162 stop selected a positive first layer with selector one. At 03852F7F the engine passes rsp+280. The 03849114 save dominates the G publication at 0384C3AB. See [AT](AT-post-outer-records.md), [AB3](AB3-blur-contract.md) and [AO2](AO2-po25-calls.md). The direct suffix checks D/E against the active transient plan, with B taken from the storage companion of scene 17. Missing optional resize views remain absent.

City167 uses a 1,800 second diagnostic boot with the caster skip and capture triggers. The staged executable hash remains 20748a117c3e9201e86edcc9e99fbc362f65916733cc2216e7379b60d72127a0. The boot predates the test-only missing-job diagnostic correction. Configuration 50, later raw parameters and unrecorded post rows remain open. No completed fade is claimed.

## City167 forwarded pass keys

The first census read only literal keys even after the helper could prove computed keys. The boundary loop now reads the complete caller list. See [forwarded pass keys](../live-anykyty/buffer-replay.md#city167-forwarded-keys). The revised count is 3,516/5,116 on the same City167 image. The first public refresh used index-DI4U1FdB and RendererPage-C-XsdnpL. The subsequent IDA text refresh adds the ten pass-key comments.

## City168 lifetime

City167 reached 062B3627 with an active first layer. The service resolved the private targets, source and shader selection. The first draw refused before recording because thread_render_state::current() supplied no live block. The title image progressed from artwork to a black spinner. The saved City167 PE matched the boot plan and thunk 90FF54844 identified the named dispatcher stop at 08BD23B0. No row 170 submission or visible fade is claimed.

City168 stage SHA-256 e135fca06af4e2626c09813e19804a2d6666f077d08e16fc6efd2db591c5df9f differs from City167 only at the five-byte calls 062B7290, 062B7488 and 084E585E. The first two now follow 01BC7E10 like their sibling calls, including the 01BC7EFE storage bridge. The last reaches 0330C590 and its ownership split at 0330C5BA before the shared 002F2630 tail. The camera publisher at 0853F99D retains the native allocation on the worker, leaving the guest backing cold. Attach checks caller bytes and every installed target. All 995 arena imports resolved. These three calls have not been observed live.

## City169 job 15 state

The dispatcher exposes the worker TLS via the frame-graph facade. Job 15 enters thread_render_state only when native post is selected and no block is installed. It keeps any existing block so pass selection and cached state survive. This implements the missing job-local state for the 062B3627 copy. Camera activation, viewport and other omitted hooks remain separate. The 1,800 second boot keeps the diagnostic caster exclusions and ten requested capture times.

## City170 worker retirement

The job 15 state scope now reaches the raster preparation step. City169 recorded the BlurFilters registration at startup with 49 techniques and passes, but the live lookup at the private seed requests a different owner. No first-copy recording was returned.

City170 stage SHA-256 63266225c98ac2550907093e897a50105c55b0508a42e8878634eaef19b89bb7 resolves all 996 imports. The first 995 imports and old thunk prefix are unchanged. Only the seven-byte detour at 08BBCA15 and restoration of the obsolete trap at 08BBCA23 changed in the title text. The 48-byte bridge receives [RBP-58h] and R14, retires only the matching detached worker, restores the loop bases, increments R14 by 28h and rejoins 08BBCA6C. The original slot clear and count check remain. The native owner drops the companion before the primary outside the lock. Shutdown has not been observed in a live boot.

## City171 scaleform lifetime

See [F16 section 1.4](../live-anykyty/specs/F16-ui-scaleform.md) for the conditional acquire and device route. The staged PE retains the City170 hash. The two additional sites count static isolation only. Job 15 now reads the retained BlurFilters publication from its receiver with a shared catalog generation. The normal boot uses the existing diagnostic caster exclusion and an 1800 second window.

## City171 native rollover

The [rollover review](../live-anykyty/rollover-replay.md) separates native-device eligibility from a successful prefix submission. 184 of 191 calls now use the shared proof, including eight previously isolated at the caller block. Seven remain covered by a caller entry cut. Closed spans stay separate.

## City172 particle device contention

Primary CS1125 and CS1126 reached 12 and 5 selections. The viewport stage cached missing-device errors for CS1127 and CS1128 over ten views. The old optional probe returned None on contention. Required particle work snapshots the handle and feature set under a short lock, lowers outside the lock and checks device identity before pipeline build. Density, tint, ripple and infinite RR also wait for required features. Optional prewarming still uses try_lock. The diagnostic caster exclusion remains active. City172 passed staging with 996 imports and the same retail PE hash.

## City172 ui blend mode

00513754 and 08ED75E1 call 08ED15A0. The mode and flags at HAL offsets 20C, 210, 211 and 214 are CPU state. The 9BA0 pointer test at 08ED160E returns to 08ED15B8 before the optional writes to 12228 and 123B2. All 194 bytes matched the original ELF and both PEs. The coverage rule pins the body digest and the guard window. Native UI derives blend state from HAL inputs in startup_ui_restore.rs. This accounts for a stock guard only.

## City172 long loading verification

City172 used the City171 PE, the updated host and the diagnostic caster exclusion 1-6423. Its preboot census had 1,405 open sites. The later guarded blend review brought this to 1,403 on the same PE. target/city172-run.txt records the 1800 s timeout. target/ps5-kyty-city172.log.err records primary CS1125 x12 and CS1126 x5 followed by CS1127 view 1 x5 and CS1128 view 0 x5. The last lighting record had 11 commands. The last sampled ledger had 3,575 issued and completed with zero pending. This does not certify the last recorded frame.

At epoch 1258 view 15 had 2560x1440 color, depth and motion with camera data. The trace did not certify their producer writes or output history. PO-13 had no recorder and PO-27 row 194 omitted the 3840x2160 output for missing temporal resolve at 03856085. The initial row 170 gate had no positive layer. No evidence yet that the private copy succeeded or that the omission explains the whole loading interval. target/city172-frame.png and .2 showed loading artwork. Captures .3 through .10 showed a black screen with the spinner.

## City173 fade blur and rsf source draws

The later City172 omission at 03853104 selected a general pyramid. The guarded stock path with a zero fade never exercises this branch. 03FD0E6D creates T via key AD00AD and 03FD0E85 stores its wrapper. 03853074 loads T, and 03853098 loads U. The unmasked steps source the initial wrapper and then T levels in ascending order and synthesize back down to the wrapper. The owner checks range 173 for each used T backing. Only configurations 15, 19, 25 and 26 are admitted for this pyramid path. Masked, vignette and other selected variants still report their missing inputs.

The [five canonical sites](../live-anykyty/blur173-names.tsv) cover the bank and both level records. Analysis divides 2 by each effective source dimension and synthesis divides 1. The 64-byte record holds the level index, limit 5, end and scalar before parameters E4..FB, widened E3 and FC..107. Synthesis keeps the 40-byte tail. Both uploads use 39C1323B.

With SKYLINEVICE_DIAG_RSF_INPUTS=1, City173 recorded color from MV-15 im record, depth from job 65 and motion from water scene indirect on command 0xff258570d0 at epoch 1248, slot 0, generation 415. Scissors were 2560x1440. The bounded diagnostic matches the recording generation and VkImage. The sampled depth and motion views differ from the attachment views. Neither the scissor nor the shared handle proves full coverage, subresource agreement, visible depth, motion convention or completion. The provider has not consumed these images.

## City174 fade write back copy

At 062A2EE0 the write-back arm copies the tuple color to D before analysis. Config 5 selects PassthroughCopy PS32, which reads CA9160AC without either constant record. Analysis still begins from the original wrapper and writes T. Synthesis finishes on D. Only then does the caller swap the tuple. The two-level regression checks the complete route and rejects a different tonemap selection. Live recording and the downstream fade remain to be checked.

## City173 late fade read

With native post and the diagnostic 1-6423 caster skip, the 1800 s run ended early on a named failure after roughly 25 minutes. The ledger showed 3438 issued and completed before the failure. No visible world. The first two omissions were the missing 2560×1440 to 3840×2160 temporal resolve at 03856085 and the five-config row 171 pass at 03853104. The latter used 5, 15, 15, 19, 19. Config 5 now uses the source-only copy.

A separate row 170 path selected the 062B3627 copy. The failed sampled read 0xff2e7bead0 matches the primary scene 17 target created at PE RVA 04248B38, format 18h. ELF 038490F8 loads [0CD4E250] and 03849114 saves it to [rsp+A0]. The staging tuple retains it in G. The successful pre-PO13 scene color was a different image. Keep the missing producer open. Neither a layout change nor an invented clear proves initialized content. Local logs are target/ps5-kyty-city173.log.err and target/city173-verify.log.

## City174 weathering and slice 2

Stage city174d passed with 996 imports. The staged PE hash remained 63266225c98ac2550907093e897a50105c55b0508a42e8878634eaef19b89bb7. The census preceded the normal boot with native post and the diagnostic 1-6423 caster skip. The weathering generator recorded. The [bank selector](../../../../tools/ida/batches/tile175/README.md) selected 64 upper-bank pairs. Graphics attachment and state ownership remain open. No weathering indirect draw is claimed.

At epoch 1204, range 54 slice 2 list 10 recorded 468 draws and skipped proxy 10a0041bdb0. A150 at USER[2]+3A0 was shared by mesh and fragment. The missing slice left mask 0xB. CS131 refused, then CS123 rejected mips 1–7 of 814466D0 at USER[0]+3C0. Exit 321. See target/ps5-kyty-city174.log.err. Both dirt passes select meshes through USER10 and use the private pixel scalar offset at USER11. PS2313 and PS2240 load that record at PC04/10 and use sampler +430h. The mounted pairs are VS1955/PS2313 and VS2076/PS2240. Only the latter needs the ripple row at PC10D4/10F4, with constants, records, plane, array and count at bindings 9, 17, 16, 18 and 25.

## City175 dirt shadow

City175 tested 180 cases with one ignored and passed the mounted alpha check separately. The staged census saw 996 imports. Both pass 39 dirt variants selected the recovered pairs (banks 3/5 and 4/6). At epoch 1208 CS131 recorded. The model and water motion writes matched the RSF command and view. History and provider dispatch remain unverified. At 1214 slice 2 omitted list 10 pedestrian pass 54. The loading artwork remained visible. Reaching epoch 1226 took about six minutes.

Exit 321 came from job 15, PO25 row 171 config 5 PS32 at 03853104. AttachmentLoad 0xff2dc3f0d0 mapped to scene 18 (PE RVA 04248C19), SampledRead 0xff2dc3ead0 to scene 17 (04248B38). Both lacked initialization. See target/ps5-kyty-city175.log.err. No substitute clears were issued.

## City176 pedestrian cutout

City176 tested 402 cases with three ignored and passed the separate mounted alpha test. The 996-import staged PE retained SHA-256 63266225c98ac2550907093e897a50105c55b0508a42e8878634eaef19b89bb7. Selection of the pedestrian pair preceded exit 321 at 011EEE70. Range 54 slice 2 omitted animal passes 73/76 and encountered billboard A733 with a native null descriptor and a rejected zero stride. List 7 CS2319 at 003133A2 failed on binding 5 A1028. See target/ps5-kyty-city176.log.err.

The [composite map](../live-anykyty/scene176-names.tsv) follows scene 17 from 038490F8 to the candidate writer 0384AD23. The index at 038499B0 looks up 09E1ED40 and selects a 16-byte row at 0B3D1540. The 96 and 1392 byte records go to 012DE850, with target selection through 012DE8C5 before 0197AF70. Execution and output still need verification. The live site matched both generated bundle hashes and validated 1,631 installed hook entries. This adds five anchors and six reviews without changing direct boundary coverage.

## City177 terrain capture

The paired census and the pre-boot census both found 1,401 uncovered sites. The live site matched index-DLzbnmAm and RendererPage-FIZcXH03. The 16 caller review tests passed. The alternate branches at 0113D82A and 0113D95D mean the 0113CB41 attachment detour alone cannot cover all the regular callback target calls.

Commit 5e68b5932 adds animal VS878 pass 73 and VS879/PS908 pass 76 with the array count at binding 30, and permits a zero vertex stride only for the matching null billboard storage write. CS2319 requests the current section 1 structured owner for semantic 5CA7CB60. The release suite passed 469 cases with five ignored and the mounted alpha test passed separately. The stage resolved all 996 imports.

Normal startup with the diagnostic caster skip and an 1800-second allowance ran 450 Bink frames and recorded 18 model and 12 proxy pass pairs. CS673 logged 16 bins at epoch 1273. Exit 321 came from 011EEE70 slice 2 list 7, CS2319 pass 24 bin 0, nine groups. Binding 5 A1028 lacked a current terrain item. The other 12 slot bindings resolved. No section 1 publication was observed in target/ps5-kyty-city177.log.err. That alone cannot distinguish a skipped producer from a different worker or a lost publication. Compare the item, context, slot word and source with r54binsc before changing the binding. No animal or billboard completion or visible world established. See target/city177-verify.log and target/city177-coverage.

## City178 terrain and scene color

Compared r54binsc and City175 with City177. The former two logs have all three selected terrain publications immediately before CS673. The latter has none. 00920CA0 may miss at both stock callers. 028ACE3E and 009203EF then call 0091F1A0 with a null item, and 0091F338 binds [0C36F588] through 00933580. 00936597 writes the structured record at ctx+1E840+32*slot. Commit 8b400a128 uses the worker's existing CPU bind registry and requires the active slot word, handle, pointer and one 372-byte row. Both CS2319 and VS5146 use the same validated bytes. A missing bind still fails.

195 release tests passed and six were ignored. The 996-import stage retained 1,401 uncovered sites. City178 selected item 1035d332e0 with 42 rows, constants 10aeb8508e0 and 64 indices. CS2319 recorded seven groups at bin zero. CS674 flushed two bins. Multiple VS5146 tails recorded in job 25. This execution did not exercise the default path. At epoch 1384 job 15 failed at 03853104 on attachment 0xff2e81f0d0 (04248C19) and sample 0xff2e81ead0 (04248B38). Both targets were 2560 by 1440. PO19 was omitted. The log does not establish a completed visible frame. See target/ps5-kyty-city178.log.err and target/city178-verify.log. Both public bundle hashes matched the 378 reviewed entries build.

## City179 water texture bindings

The [row 22 review](../../../design/renderer-coverage.md#city179-row-22-textures) covers both callers and the ordered worker publication. The 997-import stage added one native export reference. 50 release tests, two installer tests, 17 paired coverage tests and six native entry tests passed. All 1,632 installed hooks have contracts and both public bundles matched the build. The direct entry log did not fire in City179. Keep installed coverage separate from execution and GPU completion.

Normal startup with the wind-tree diagnostic skip selected the terrain item, recorded CS2319 and VS5146, and reached 139 of 180 MV-14 indirect draws at epoch 1254. The pass withheld its receipt. Job 15 returned exit 321 at 03853104. Scene 18 attachment 0xff2e80f0d0 and scene 17 sampled input 0xff2e80ead0 matched the same creator RVAs as City178. See target/ps5-kyty-city179.log.err, target/city179-verify.log and target/city179-coverage. The process exited before the first requested title PNG.

## City180 scene composite

City180 used the 997-import stage with SHA-256 ec056a3b969431b54783150d712af79b913e47b38313d5cd3e9d58475a7aaaae. The release native_post filter passed 325 tests with one ignored. The normal startup used the diagnostic caster-stage exclusion 1-6423. The census remained at 3,729 covered edges.

At epoch 1344 the wet batch recorded 22 dispatches. PO19 at 0384AD23 selected flags 0, relative pass 0, null configuration, zero offset and unit scale. Scene 17 was present at 0xff2e7fead0. The row 180 registry had no postfx readiness publication. The 96 and 1392 byte records and image bindings remain open. No composite output or GPU completion was established.

The terminal job was 011EEE70 slice 2, list 7, 003133A2 selector 20 pass 24 CS2319. Slot 5/A1028 was empty on worker 0x10df244a100 despite a global default at 0x10aec313130. The pointer alone cannot prove a worker publication. The first screenshot showed loading art.

The map audit found 1,651 orange edges without complete owner documentation. The build now checks the role, inputs and outputs on all 3,729 covered edges and their 112 distinct original targets. The 414 caller pages group addresses by operation. For 369 callers the documented scope is the individual calls, without inferring the whole function signature. Eight site tests passed.

## City182 terrain page and composite mount

The original and staged functions agree at the three proxy callback sites 0634FD8B, 0634FFE0 and 063540D3. For the 028AC9A0 method, bit 48 of proxy+123h enables the lookup. The native worker preserves 00920CA0 and the hit and miss sources at 0091EADD and 0091F31F. City182 selected and consumed key DB73C1F9, item 1034D73B40 on worker 10D4E40B100 in A1028. The hit bypasses reliance on a prior worker slot. No miss was observed.

The 997-import stage retained City180's PE hash. The Rust host changed. 357 focused tests passed with one ignored and all 32 boundary checks passed. The staged census verified all 34 original call windows and the complete 012DE4A0 guard body. Normal startup retained the caster-stage diagnostic exclusion. The main effect mount selected relative pass 0, VS1814 and PS1889 with no link misses. It did not issue the draw. Job 15 stopped on the 03853104 sampled scene 17 and attachment scene 18 reads. The full 2560 by 1440 viewport and RGBA mask still require initialized contents because blending is enabled. Both captures were dark.

The community Flow Map is a separate stock capture. The trace has 111,754 ordered calls on three threads, nine imports and 122 distinct paths. All 136 distinct return addresses decoded against the original executable. The last event is sequence 111756. The display excludes arguments and raw thread IDs.
