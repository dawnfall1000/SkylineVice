// function 0386A690..0386A9F1 CreateKeyedRenderTargetAndView
// comment: rmap r63: rmap[buffer|verified] grcore.texture: Create or refresh image backing and color/depth view; not a buffer constructor (evidence: Nonzero key splits into low/high ordinal; 0386A8FE/A974→040D4180; zero key creates ordinary 01BC7E10 backing; 0386A9AE releases superseded backing; takes width/height desc) | rmap[sweep-34|inferred] unknown-renderer: CreateKeyedRenderTargetAndView (evidence: ELF FDE 0994D90C; call 01BC7E10 at 0386A783 (CreateColorTargetBacking); call 01BC71C0 at 0386A7B4 (BuildAuxiliaryColorTargetView))
// callers:
//   02522F56 in sub_2522ED0 (02522ED0)
//   025D03FF in CreateDepthOfFieldKeyedTarget (025D0370)
//   02751908 in BuildTrailMapShadowTargets (02750D50)
//   02751984 in BuildTrailMapShadowTargets (02750D50)
//   027519EC in BuildTrailMapShadowTargets (02750D50)
//   02751A58 in BuildTrailMapShadowTargets (02750D50)
//   02751B54 in BuildTrailMapShadowTargets (02750D50)
//   02751BC8 in BuildTrailMapShadowTargets (02750D50)
//   02751ED8 in BuildTrailMapShadowTargets (02750D50)
//   02751FAE in BuildTrailMapShadowTargets (02750D50)
//   029A0526 in InitializeRetailSharedTaa2Targets (029A0330)
//   029A0587 in InitializeRetailSharedTaa2Targets (029A0330)
//   029A0674 in InitializeRetailSharedTaa2Targets (029A0330)
//   029A06CD in InitializeRetailSharedTaa2Targets (029A0330)
//   029A2374 in InitTaaUtilitiesEffect (029A2040)
//   02F2DC13 in BuildCascadeShadowTargetsAndGeometry (02F2DB00)
//   02F2DCD0 in BuildCascadeShadowTargetsAndGeometry (02F2DB00)
//   02F2DD7B in BuildCascadeShadowTargetsAndGeometry (02F2DB00)
//   02F2DE35 in BuildCascadeShadowTargetsAndGeometry (02F2DB00)
//   02F2DE7E in BuildCascadeShadowTargetsAndGeometry (02F2DB00)
//   02F2DEE7 in BuildCascadeShadowTargetsAndGeometry (02F2DB00)
//   02F2F22B in BuildCascadeShadowTargetsAndGeometry (02F2DB00)
//   02F32AB8 in CreateFallenSnowRenderTarget (02F32A50)
//   0302389A in InitializeRetailQrCodeRenderResources (03023600)
//   030238D9 in InitializeRetailQrCodeRenderResources (03023600)
//   032F15E8 in CreateRow181WaterReflectionTargetPair (032F1560)
//   032F1672 in CreateRow181WaterReflectionTargetPair (032F1560)
//   03866538 in sub_38664D0 (038664D0)
//   038685E1 in initialize_deferred_lighting_child_targets (038684F0)
//   03868D90 in CreatePostFxOutputTarget (03868D10)
//   0386900A in sub_3868F70 (03868F70)
//   03869081 in sub_3868F70 (03868F70)
//   038690BD in sub_3868F70 (03868F70)
//   0386923C in CreateRetailLocalExposureLuminanceTargets (038691A0)
//   03869278 in CreateRetailLocalExposureLuminanceTargets (038691A0)
//   03869589 in sub_3869510 (03869510)
//   0386961A in sub_3869510 (03869510)
//   0386967A in sub_3869510 (03869510)
//   038696DA in sub_3869510 (03869510)
//   0386973A in sub_3869510 (03869510)
//   ...
// rmap r63: rmap[buffer|verified] grcore.texture: Create or refresh image backing and color/depth view; not a buffer constructor (evidence: Nonzero key splits into low/high ordinal; 0386A8FE/A974→040D4180; zero key creates ordinary 01BC7E10 backing; 0386A9AE releases superseded backing; takes width/height desc)
// rmap[sweep-34|inferred] unknown-renderer: CreateKeyedRenderTargetAndView (evidence: ELF FDE 0994D90C; call 01BC7E10 at 0386A783 (CreateColorTargetBacking); call 01BC71C0 at 0386A7B4 (BuildAuxiliaryColorTargetView))
__int64 __fastcall CreateKeyedRenderTargetAndView(
        __int64 inited,
        __int64 a2,
        __int64 a3,
        __int64 _RCX,
        unsigned __int8 a5,
        int a6,
        int a7,
        char a8,
        __int64 a9)
{
  _QWORD *v9; // r15
  unsigned int v11; // esi
  unsigned int v12; // esi
  __int64 result; // rax
  char v15; // al
  unsigned __int64 v16; // rax
  __int64 v17; // rcx
  __int16 v18; // cx
  __int64 v20; // r12
  __int64 ColorTargetBacking; // rax
  __int64 v22; // r14
  __int64 v23; // rax
  char v25; // al
  unsigned __int64 v26; // rax
  __int64 v27; // rcx
  __int16 v28; // cx
  __int64 v30; // rax
  __int64 v31; // rbx
  bool v32; // r8
  bool v33; // r11
  __int64 v34; // rax
  __int64 v35; // r14
  bool v36; // r8
  bool v37; // r10
  __int64 v38; // rax
  __int64 v39; // [rsp+0h] [rbp-50h] BYREF
  int v40; // [rsp+8h] [rbp-48h]
  __int16 v41; // [rsp+Ch] [rbp-44h]
  char v42; // [rsp+Eh] [rbp-42h]
  __int128 v43; // [rsp+10h] [rbp-40h] BYREF
  __int64 v44; // [rsp+28h] [rbp-28h]

  v9 = (_QWORD *)slot___stack_chk_guard_a3e9fa8;
  v44 = *(_QWORD *)slot___stack_chk_guard_a3e9fa8;
  if ( (_DWORD)inited )
  {
    v11 = inited;
    inited = (unsigned __int16)inited;
    v12 = HIWORD(v11);
    if ( (a7 & 0x40) == 0 )
    {
      __asm { vmovups xmm0, xmmword ptr [rcx] }
      result = 0;
      __asm { vmovups [rbp+var_40], xmm0 }
      if ( !*(_WORD *)a3 || !*(_WORD *)(a3 + 2) )
        goto LABEL_50;
      v15 = *(_BYTE *)(a3 + 13);
      if ( (v15 & 2) == 0 || (v15 & 1) != 0 )
        goto LABEL_35;
      v16 = *(unsigned __int8 *)(a3 + 7);
      if ( v16 <= 0x37 && (v17 = 0x80010000100000LL, _bittest64(&v17, v16)) || (_DWORD)v16 == 118 )
      {
        v18 = *(_WORD *)(a3 + 11);
        if ( (v18 & 1) != 0 )
        {
LABEL_35:
          if ( a2 )
            v34 = *(_QWORD *)(a2 + 8);
          else
            v34 = 0;
          inited = InitTransientTextureBackingNode(
                     (unsigned __int16)inited,
                     v12,
                     0,
                     a3,
                     2,
                     a7 | 0x20u,
                     (__int64)&v43,
                     a9,
                     v34);
          v35 = inited;
          v39 = 0;
          v40 = 4095;
          LOBYTE(v41) = 0;
          result = ((__int64 (__fastcall *)(__int64, __int64 *, __int64))BuildTransientColorTargetWrapper)(
                     inited,
                     &v39,
                     a2);
LABEL_46:
          if ( a2 )
            goto LABEL_50;
          inited = v35;
          v31 = result;
          goto LABEL_48;
        }
      }
      else
      {
        v18 = *(_WORD *)(a3 + 11);
      }
      v32 = (_BYTE)v16 != 20;
      v33 = (_BYTE)v16 != 118;
      result = 0;
      if ( v33 && v32 || (v18 & 0x100) == 0 )
        goto LABEL_50;
      goto LABEL_35;
    }
    __asm { vmovups xmm0, xmmword ptr [rcx] }
    result = 0;
    __asm { vmovups [rbp+var_40], xmm0 }
    if ( !*(_WORD *)a3 || !*(_WORD *)(a3 + 2) )
      goto LABEL_50;
    v25 = *(_BYTE *)(a3 + 13);
    if ( (v25 & 2) != 0 && (v25 & 1) == 0 )
    {
      v26 = *(unsigned __int8 *)(a3 + 7);
      if ( v26 <= 0x37 && (v27 = 0x80010000100000LL, _bittest64(&v27, v26)) || (_DWORD)v26 == 118 )
      {
        v28 = *(_WORD *)(a3 + 11);
        if ( (v28 & 1) != 0 )
          goto LABEL_42;
      }
      else
      {
        v28 = *(_WORD *)(a3 + 11);
      }
      v36 = (_BYTE)v26 != 20;
      v37 = (_BYTE)v26 != 118;
      result = 0;
      if ( v37 && v36 || (v28 & 0x100) == 0 )
        goto LABEL_50;
    }
LABEL_42:
    if ( a2 )
      v38 = *(_QWORD *)(a2 + 8);
    else
      v38 = 0;
    inited = InitTransientTextureBackingNode((unsigned __int16)inited, v12, 0, a3, 2, a7, (__int64)&v43, 0, v38);
    v35 = inited;
    v39 = 0;
    v40 = 4095;
    v41 = 0;
    v42 = 0;
    result = ((__int64 (__fastcall *)(__int64, __int64 *, __int64))BuildTransientDepthTargetWrapper)(inited, &v39, a2);
    goto LABEL_46;
  }
  if ( (a7 & 0x40) == 0 )
  {
    __asm { vmovups xmm0, xmmword ptr [rcx] }
    __asm { vmovups [rbp+var_40], xmm0 }
    if ( a2 )
      v20 = *(_QWORD *)(a2 + 8);
    else
      v20 = 0;
    inited = 0;
    ColorTargetBacking = CreateColorTargetBacking(0, a3, a5, 2, a6, a7 | 0x28u, a8, (__int64)&v43, a9, v20);
    if ( !ColorTargetBacking )
    {
      __asm { int     41h; (NOT a vector!) FIXED DISK PARAMS (XT,AT,XT2,XT286,PS except ESDI) }
      v31 = 0;
      goto LABEL_49;
    }
    inited = ColorTargetBacking;
    v22 = ColorTargetBacking;
    v39 = 0;
    v40 = 4095;
    LOBYTE(v41) = 0;
    v23 = BuildAuxiliaryColorTargetView(ColorTargetBacking, &v39, a2);
    goto LABEL_30;
  }
  __asm
  {
    vmovups xmm0, xmmword ptr [rcx]
    vmovups [rbp+var_40], xmm0
  }
  if ( a2 )
    v20 = *(_QWORD *)(a2 + 8);
  else
    v20 = 0;
  inited = 0;
  v30 = CreateColorTargetBacking(0, a3, a5, 2, a6, a7, a8, (__int64)&v43, 0, v20);
  if ( v30 )
  {
    inited = v30;
    v22 = v30;
    v39 = 0;
    v40 = 4095;
    v41 = 0;
    v42 = 0;
    v23 = BuildDepthTargetView(v30, &v39, a2);
LABEL_30:
    v31 = v23;
    if ( v22 == v20 )
    {
LABEL_49:
      result = v31;
      goto LABEL_50;
    }
    inited = v22;
LABEL_48:
    ReleaseTextureBackingReference((int *)inited);
    goto LABEL_49;
  }
  __asm { int     41h; (NOT a vector!) FIXED DISK PARAMS (XT,AT,XT2,XT286,PS except ESDI) }
  result = 0;
LABEL_50:
  if ( *v9 != v44 )
  {
    plt___stack_chk_fail_8f68a00(inited);
    BUG();
  }
  return result;
}
