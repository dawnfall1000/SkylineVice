// function 08516CB0..08516EBF BuildRetailDefaultSampledTextureView
// comment: rmap r63: rmap[agc-device|verified] grcore.texture: existing analyst name (evidence: in AGC device cluster run 08502F30-08556A80; callers 0026A900, 01BCADB0; callees BuildRetailTextureFormatAndTil, sub_256670, sub_256950, MapRetailBufferViewFormat) | rmap[shader|verified] grcore.texture: existing analyst name kept (evidence: existing name) | rmap[sweep-70|verified] grcore.texture: grcore.texture code (evidence: calls MapRetailBufferViewFormat@01342F90; existing name BuildRetailDefaultSampledTextureView; called by CreateRetailNormalizedTextureView@01BCADB0; calls BuildRetailTextureFormatAndTileDescription@00219770; [08516CB0,085)
// callers:
//   0026BA13 in RendererCopyRegion (0026A900)
//   0026BB97 in RendererCopyRegion (0026A900)
//   01BCAE27 in CreateRetailNormalizedTextureView (01BCADB0)
// rmap r63: rmap[agc-device|verified] grcore.texture: existing analyst name (evidence: in AGC device cluster run 08502F30-08556A80; callers 0026A900, 01BCADB0; callees BuildRetailTextureFormatAndTil, sub_256670, sub_256950, MapRetailBufferViewFormat)
// rmap[shader|verified] grcore.texture: existing analyst name kept (evidence: existing name)
// rmap[sweep-70|verified] grcore.texture: grcore.texture code (evidence: calls MapRetailBufferViewFormat@01342F90; existing name BuildRetailDefaultSampledTextureView; called by CreateRetailNormalizedTextureView@01BCADB0; calls BuildRetailTextureFormatAndTileDescription@00219770; [08516CB0,085)
__int64 __fastcall BuildRetailDefaultSampledTextureView(__int64 a1, __int64 a2, _BYTE *a3, double a4)
{
  __int64 *v4; // r12
  const char *v6; // rsi
  __int64 v7; // rcx
  __int64 v8; // r13
  unsigned __int8 v9; // bl
  unsigned __int8 v10; // al
  unsigned __int8 v12; // al
  __int64 v13; // rax
  __int64 result; // rax
  __int64 v15; // [rsp+8h] [rbp-B8h]
  __int64 v16; // [rsp+10h] [rbp-B0h] BYREF
  __int64 v17; // [rsp+18h] [rbp-A8h] BYREF
  __int64 v18; // [rsp+20h] [rbp-A0h] BYREF
  __int64 v19; // [rsp+28h] [rbp-98h] BYREF
  _QWORD v20[3]; // [rsp+30h] [rbp-90h] BYREF
  __int64 v21; // [rsp+48h] [rbp-78h]
  __int64 v22; // [rsp+50h] [rbp-70h]
  __int64 v23; // [rsp+78h] [rbp-48h]
  __int64 v24; // [rsp+80h] [rbp-40h]
  __int64 v25; // [rsp+90h] [rbp-30h]

  v4 = (__int64 *)slot___stack_chk_guard_a3e9fa8;
  v15 = a1;
  v6 = (const char *)(a2 + 56);
  v25 = *(_QWORD *)slot___stack_chk_guard_a3e9fa8;
  v7 = *(unsigned __int16 *)(a2 + 14);
  v8 = *(_QWORD *)(a2 + 24);
  v9 = a3[24];
  if ( v9 )
  {
    if ( v9 <= 2u )
    {
      sub_256670(v20, v6, *(unsigned __int16 *)(a2 + 14), &v19, &v18, &v17);
      v20[0] = v8;
      v20[1] = v8;
      if ( v18 )
      {
        v20[2] = v8 + v19;
        v21 = v8 + v19;
      }
      if ( v17 && (*(_BYTE *)(a2 + 69) & 2) != 0 )
        v22 = v18 + v19 + v8;
      else
        v23 = 0;
      v4 = (__int64 *)slot___stack_chk_guard_a3e9fa8;
      v6 = (const char *)v20;
      BuildRetailDepthOrStencilSampledPlane(a1, v20, v9 != 1, 0);
      if ( *(_BYTE *)(a2 + 62) == 2 )
        *(_DWORD *)(a1 + 16) = 11;
    }
  }
  else
  {
    v10 = a3[26];
    if ( !v10 )
      v10 = *(_BYTE *)(a2 + 63);
    if ( (v7 & 0x20) != 0 )
    {
      sub_256950(
        (unsigned int)v20,
        (_DWORD)v6,
        v10,
        v7,
        (unsigned int)&v19,
        (unsigned int)&v18,
        (__int64)&v17,
        (__int64)&v16);
      v20[0] = v8;
      if ( v16 && (*(_BYTE *)(a2 + 69) & 2) != 0 )
        v21 = v17 + v18 + v19 + v8;
      else
        v24 = 0;
      v6 = (const char *)v20;
      sub_40DA720(a1, v20, 0, 0);
      v4 = (__int64 *)slot___stack_chk_guard_a3e9fa8;
      if ( *(_BYTE *)(a2 + 62) == 2 )
        *(_DWORD *)(a1 + 16) = 11;
    }
    else
    {
      a4 = BuildRetailTextureFormatAndTileDescription(a1, v6, v10, v7, *(unsigned int *)a3);
      *(_QWORD *)a1 = v8;
    }
    if ( a3[27] == 1 )
    {
      v12 = *(_BYTE *)(a2 + 75);
      if ( v12 )
      {
        v6 = (const char *)*(unsigned int *)a3;
        a1 = v12;
        v13 = MapRetailBufferViewFormat(v12, v6, a4);
        v7 = v15;
        *(_QWORD *)(v15 + 40) = v13;
      }
    }
  }
  result = *v4;
  if ( *v4 != v25 )
  {
    plt___stack_chk_fail_8f68a00(a1, v6, a3, v7);
    BUG();
  }
  return result;
}
