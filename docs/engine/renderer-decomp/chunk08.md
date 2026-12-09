# chunk08: 2 functions (both layer=pass, grcore.context)

## Structure
- 002D7A50 (DrawDrawableModelPartsByLod, proposed): a1=drawable model; lod group at a1+80+8*i4 (u16 count at +8, group array at *group); part = *(*grp + 8*n - 8); part+52 pass mask, +51 index into per-thread tables (fs:-2600/-2616/-2608), +54 u16 sub-part count, +20/+53 empty-part test, +32 u16 array of catalogue indices (catalogue a1+16 -> +16 -> 8-byte entries, +60 dword mask). i4>3 returns immediately. fs:-2656 = current model, fs:-2688 = current part record, fs:-4816 pass type (bit test 0x58), fs:-4824/-4800 cursor/last-lod.
- Per part: optional camera-constant refresh (UpdateCameraConstantBinding, generation at ctx-ish +1736), world-matrix derived scalars (rsqrt, 1.0 InitialAuxiliaryClearOne, CameraProjectionOriginScaleVector) pushed through WriteComputeScalarArguments or inline SH-shadow writes (ctx+124584+4*slot then SetShRegisterRangeDirect on stage records program+360 and +376), texture slot publish (sub_92E0D0 with per-slot pointer shadow ctx+8*s+64 and dirty bit in ctx+32), constant-record publish (PublishTransientShaderConstantRecord + sub_9308D0), then draw: RunRetailPassDrawIndirectAndDispatch_2E2040(part,i) or sub_2DD270(part,i) (needs a6&1). fs:-2640 hook (bool fn(index)) vetoes a part.
- 002DD270: see tsv. Mode table E3D1D30 (VisibilityBufferResetTable1) indexed by the thread byte at fs:-324; lane table AB1FA10; ordinal g_RetailVisibilityDrawOrdinalByThread (read, ++ every draw when mode!=0). Part runtime record layout is in the tsv (all inferred names, offsets observed).
- Mode 2 indirect draw: SetBaseIndirectArgs(dcb,0,root+24) then DrawIndirect(dcb, 32*ordinal). Mode 1: scalars {ordinal, lane, count, (count|0x2E<<32 packed)} then dispatch (count+63)>>6. Mode 0 with shader class (ctx+75219)>=0xC calls sub_2E0580, else if program+32 zero calls sub_300380, else DrawRetailDirectIndexAuto(ctx,(count+31)>>5) else RendererDrawIndexed(ctx, rec[2]+8, 0,0).
- ctx layout touched (all offsets from fs:[0]-0x28 pointer): +16 current effect/program record, +32 dirty bits, +55744/+55776 index base shadow, +74008 ring semaphore state, +74112/74120 pending-release list, +74192 vertex-input record, +74200 current program (+86 first user slot,+87 slot count,+360/+376 stage user-data records, +264 compute record), +74285 prim-type shadow, +74416/+74696 slot pointer/key shadows, +74672/+74680 dirty masks, +75219 shader class, +75280 embedded DCB, +124584 SH shadow (4B per slot), +124648 per-slot-pair refcount owner ptr, +299176 index-base owner.
## Surprises
- Sibling functions with the same visibility-buffer mode logic exist (2E2040, 2F9C70, 2FBCF0, 2FE400); a shared native owner for the mode switch is cheaper than per-function.
- ProcessDrawableModelVirtualOperation 2E88C0 is the same drawable-model walker (same arg shape, a6 variant).
## Open
- Writers of E3D1D30/AB1FA10 (set by the visibility-buffer pass setup) not located in this chunk.
- Exact meaning of a3 (second matrix) and a6 values 0/1/2; whether a6<2 test selects empty parts only.
- Which stage the +360/+376 records represent (VS/PS vs CS user data).
- The 32-byte stride vs count semantic of DrawIndirect's second argument.
- Callers 32ACB0/32AF00/3236FD0/6345080/63A7970/7D11C10 not analysed beyond the call site arg shapes (not in the 217).
