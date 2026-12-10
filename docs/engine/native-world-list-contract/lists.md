# Jobs 69/70/71 and the list iterator

Evidence: original shared `target/pseudoc/<AA>/<VA>.c`; line numbers below are that file's physical lines. Decoder-only E1 is pinned to `ed3e0a2b`. `verification.json` pins the direct evidence files and confirms original ELF instructions/constants. This contract replaces the whole renderer consumer, not individual instructions. Historical `Compute` labels do not establish that these are compute-only jobs.

## Phase input and exact job order

The queued argument is a title phase/job object with u32 slot index at `+0x0C`. Let `b=i32[RetailUpdateThreadBufferIndex+4]`, `p=u32[arg+0x0C]`, and `R=qword[D4B61A8 + 0x548*b + 0x210 + 24*p]`. Both multiplication terms and the pointer load occur in each caller, independently of job ID. Queue view value is `u32[qword[qword[RenderJobQueue]+0x520]+0x8C]`. Do not replace the record pointer with a Rust token or choose a list by native pass ordinal.

| Job | Entry/end | Lane when visibility enabled | List | Runner callsite | Source |
|---|---|---:|---|---|---|
| 69 | `011FD3C0..011FDA0B` | 8 | `R+280` | `011FD5F4` | `011FD3C0.c:79–153` |
| 70 | `01200FF0..0120163B` | 4 | `R+320` | `01201224` | `01200FF0.c:66–140` |
| 71 | `011FC350..011FC9A0` | 6 | `R+360` | `011FC589` | `011FC350.c:70–145` |

Before common begin, the jobs conditionally emit a progress-marker label via `sceAgcCbReleaseMem` at old command context +75280; magic values are job-specific (`265BD524`, `47D250E2`, `6E1D6E96`) and the marker stack byte gates emission (`011FD3C0.c:87–114` and siblings). Native progress/label ownership must preserve the observable marker obligation rather than replay the console packet; the matching marker-stack decrement is after end-job. No command scratch is implied.

Common sequence: if `byte[B3F4EB0]==0`, publish selected lane and enter phase-two visibility; begin effect render job `(arg,job,0)`; gate=1; CPU input preparation; list-selector=`4-u8[fs0-4899]`; fixed/default state and rotating constants; construct run record; run list; finish frame scalar with 1.0; restore raster preset and visibility lane/mode/previous list-selector when visibility was enabled; flush native constants; gate=0; fixed/default state restoration; phase-profile restore; clear active camera identity; reset frame scalar/camera basis/dirty bits; conditional default-scissor reset; clear phase flag; end job.

Job 71 additionally calls `011FC9A0` before rotating constants and `01200E10`; jobs 69/70 call `01200E10` before rotating constants. `011FC9A0.c:24–58` conditionally declares three sampled inputs selected from `BF69200/BF69210/BF69550` with default black fallback. Do not lose those dependencies or call its stock ctx bookkeeping. `01200E10.c:29–89` installs depth/raster/color/stencil/default fixed values and all-ones vector: replace as native fixed/constant state, not CPU preparation.

`BeginRetailVisibilityPhaseTwo` (`011FE0F0.c:37–69`) binds lane resources, declares input access, sets visibility mode 2, clears draw ordinal, saves previous list-selector at legacy `-4588`, and installs selector 4. Native mode/ordering must be explicit; do not zero the visibility mode to force the classic geometry arm. The CPU list/LOD/material choices do not establish that mode-2 output is optional. Mode-2 resource bindings and resulting draw/compute work require the native visibility owner.

`PrepareRenderPhaseComputeInputs` (`011FEB10.c:67–216`) is misleadingly named: lock `B5C6F40`; once per `B536590` generation walk `u16` indices from `B536720+768*b`, count `B536D20[b]`, 976-byte records rooted at `A918C50`; calculate camera distance/size and light/shadow index, append 24-byte CPU rows to `B5C2720` partitions with counts `B5C4B28/B5C6F30`; mark generation prepared; unlock. Selected leaf `00E414F0.c:29–275` has only CPU reads/arithmetic/loops, returns an index or -1. Preserve these CPU data publications. Its lock helpers `00001050/00001000` use the executing-base pthread/contended-lock path, not renderer state; retaining the full helper requires the existing lock-owner/import proof (this report does not re-audit those providers). No renderer mirror is needed for its numerical work. Weak-cell `call 0` instrumentation is not a native callback.

`FinishRenderPhaseComputePass` and `01203FF0` contain both CPU frame-constant/basis writes and optional renderer dirty writes. Reproduce the CPU delta semantics via existing native state services, not by resuming their stock mixed bodies. `EndRenderPhaseJob` has deferred command processing and rollover; it is not a stock continuation. The profile entry/exit branch and signed sentinel are in `profile-writers.md` §World jobs; never set list profiles from the exit default before traversing.

## Run record and entry decoding

All three jobs pass `(list, kind=0, view=1, queue_view, input=1, slice=-1, rec, extra=0)` to `000AF2A0`. `rec` is at least 0x4D bytes; cb0 at +0 is null; cb1 at +8 is `0648E750`. Params pointer is `rec+0x10`, **not +0x16**. Run record defaults: +0x18=ff, +0x19 low6=8 (upper2 preserved by stock), +0x1A=ffff, +0x38=0, +0x39=1, +0x3A=1, masks/+0x4C=0. Assembly store `u16[+0x38]=0x100` must not be mistaken for required pass mask at +0x48.

List header: capacity u32 +24, count **i32** +28, entries pointer +32; stride40 between headers. Count<=0 does not dereference entries. 32-byte entry:

| Offset | Type | Meaning |
|---|---|---|
| +0 | u64 | source CPU object identity; runner does not read it |
| +8 | ptr | proxy; null skips |
| +16 | u16 | keys: low5, high11; sentinels31/2047 become -1 |
| +18 | u16 | pass mask |
| +20 | u32 | class mask |
| +24 | f32 | depth/sort scalar forwarded to predicate |
| +28 | u16 | batch key; bit0 ignored for key transitions |
| +30 | u16 | lanes, lane value and flag bits |

Exact masks (`000AF2A0.c:709–740,764–844`): require all bits `required_class | kind_bit`, reject any forbidden class; require all required pass bits and no forbidden pass. Kind bits: 0→4; 1→80000000 for job 21..28,48,84,85 else8; 2→10h; 3→20h; 6→40h; 7→80h; otherwise0. Conditional LOD gate reads proxy byte +0x121, writes that same byte to params+8, and skips below4. Without that gate, preserve the caller-initialized LOD byte. cb0 receives `(kind,input,slice,extra,tzcnt(u32(lanes&31)),proxy,depth,passmask)`; zero lanes yields32, not16.

For each passing entry: predicate before key callback; rejection preserves previous key. cb1 only when `(entry.batch&fffe)!=previous`; fill params; native typed proxy route; only after that set previous to current key. At end emit `previous→0` iff previous!=0 and cb1 exists. Empty/rejected entries do not cause spurious scissor changes. Each traversal has its own previous key initialized0.

Params offsets (relative to `rec+0x10`): +0 job u32, +4 slice, +8 LOD u8, +9 flags `(old&C0)|(lanes&1F)|((lanes>>9)&20)`, +A lane u16 (`ffff` unless bit13, then `(lanes>>5)&ff`), +C input, +10 kind, +14 view, +18 `((view&ff)<<8)|((1<<(kind&31))&ff)`, +1C queue_view, +20/+24 signed entry keys, +28/29/2A preserved caller bytes 0/1/1, +2C batch bit10, +2D batch bit11, +2E `(batch&C)!=0`. No native draw may read uninitialized reserved fields as an invented engine decision.

## Two-pass list selectors (not technique profile IDs)

`000AF2A0@AF2FC–AF313`: selector in {2,3,6} selects S1 then S2; all others select one N traversal. World jobs compute4 only when their phase flag is0; there is no universal hardcoded4. S1: save required-pass mask, OR8, set capture/preparation state, traverse, restore mask. Resolve native resource/deferred preparation before S2 where stock latches require it. S2: original mask, independent traversal/key closure, execution mode enabled; combine deferred accounting then close scope. Entries visited in S1 can be visited again in S2. Never de-duplicate them. Preserve the documented callback parameter/gate state and stock CPU-visible mutations; do not copy old TLS command counters as a fake command context. `proxies.md` details the precise legacy gates and nested predicate producers.

## Batch scissor: `0648E750 → 064245E0`

ABI correction from original ELF: prev/new keys are R8W/R9W. Only change when bit3 differs. New bit3 clear selects exact `{0,0,0x3fff,0x3fff}`. New bit3 set reads float4 at `E6F9C20` and signed i32 width/height `D6FABB0/B4`. Do not treat source as already-pixel bounds or replace it with viewport dimensions. The helper delivers **x,y,width,height**, not x0,y0,x1,y1 (`vunpcklpd` at `0648E882`).

Exact binary32 calculation, preserving operand order/FMA/truncation:

```text
c = minps(maxps(source, [-1]*4), [1]*4)
t = fma(c, [0.5,-0.5,0.5,-0.5], [0.5]*4)
lo = [t[0],t[3]]
lo = bitand(lo, ordered_compare(0 <= lo + [C09AB7570[0],C09AB7570[1]]))
start = cvttps2dq(lo * float([width,height]))
z = [t[1],t[2]]
z = blend(z, [1,1], ordered_compare(0 <= z + [C09AB4E10[0],C09AB4E10[1]]))
z = [z[1],z[0]]
end = min_signed(cvttps2dq(float([width,height])),
                 cvttps2dq(fma(z,float([width,height]),[1,1])))
extent = max_signed(end-start,[0,0])
rect = [start.x,start.y,extent.x,extent.y]
```

Constant bit patterns, original ELF data: `9AB7570=[BC0CCCCD,BC088889,0,0]`, `9AB4E10=[BF7DDDDE,BF7DCCCD,0,0]`, default `9ABF440=[0,0,3FFF,3FFF]`. Use these bit patterns rather than decimal approximations. MAXPS/MINPS operand-dependent NaN behavior and CVTT exceptional conversion must not be replaced with silently different Rust clamp/casts if malformed/nonfinite input is admitted; otherwise report that as invalid native scissor input. The ordered comparison above correctly selects1 at the upper-edge threshold; it is **not** `z<=threshold` (a common reversal when reading `vcmpleps`).

`064245E0.c:13–35` stores pending rect only when changed and sets/clears dirty bit28 by comparing pending with committed. Replace with the existing native pending raster/scissor service. Do not call it with a fake RDI context. Final `prev→0` restores default only when prev bit3 was set; otherwise it leaves incoming pending scissor unchanged. Never reset scissor unconditionally at list start/end. Separately, each of jobs69/70/71 resets default scissor after `01203FF0` only when `!byte[BF6DF00] && u16[BF6DF04+12]==511` (`011FD3C0.c:264–295` and sibling bodies). Preserve that gate; do not reset unconditionally between items.
