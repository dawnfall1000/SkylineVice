// function 00219770..00219989 BuildRetailTextureFormatAndTileDescription
// comment: rmap r63: rmap[cmdctx|inferred] not-renderer: Build Retail Texture Format And Tile Description (evidence: Named sites 00219782 reference___stack_chk_guard_219782, 0021981D SelectRetailTextureSampledFormatAndChannels, 002198D1 PreserveRetailExplicitTextureTileMode, 00219982 call___stack_chk_fail_219982; 0021981D->01342F90 Map) | rmap[sweep-00|verified] grcore.texture: existing analyst name kept (evidence: existing name BuildRetailTextureFormatAndTileDescription; refs RetailTextureLayoutSampleModeTable@09E8DEB8 | called by PrepareSelectedRenderTargets@01989580; called by ConfigureRetailTextureBackingAndLayout@01BCC4E0 | gr)
// callers:
//   00203236 in sub_1FDB60 (001FDB60)
//   0020395A in sub_1FDB60 (001FDB60)
//   0020CDAB in sub_208620 (00208620)
//   0020D4A4 in sub_208620 (00208620)
//   00215C08 in sub_208620 (00208620)
//   00216349 in sub_208620 (00208620)
//   0022FB33 in InterpretRendererCommandSpanBody (0022AA90)
//   0026AB27 in RendererCopyRegion (0026A900)
//   0026B904 in RendererCopyRegion (0026A900)
//   0026BA9E in RendererCopyRegion (0026A900)
//   00B6E572 in sub_B6B620 (00B6B620)
//   00B7A40E in sub_B77B70 (00B77B70)
//   0198A7A6 in PrepareSelectedRenderTargets (01989580)
//   0198BBD5 in PrepareSelectedRenderTargets (01989580)
//   01BCDB1C in ConfigureRetailTextureBackingAndLayout (01BCC4E0)
//   03818861 in ParseRetailMountedTtpfCpuData (03817A40)
//   03CF2579 in sub_3CF2520 (03CF2520)
//   08516D8D in BuildRetailDefaultSampledTextureView (08516CB0)
//   085259BB in ResolveResourceAccessForCommand (08525430)
//   08536649 in CopyRetailTextureSampledViewDescriptor (085365E0)
// rmap r63: rmap[cmdctx|inferred] not-renderer: Build Retail Texture Format And Tile Description (evidence: Named sites 00219782 reference___stack_chk_guard_219782, 0021981D SelectRetailTextureSampledFormatAndChannels, 002198D1 PreserveRetailExplicitTextureTileMode, 00219982 call___stack_chk_fail_219982; 0021981D->01342F90 Map)
// rmap[sweep-00|verified] grcore.texture: existing analyst name kept (evidence: existing name BuildRetailTextureFormatAndTileDescription; refs RetailTextureLayoutSampleModeTable@09E8DEB8 | called by PrepareSelectedRenderTargets@01989580; called by ConfigureRetailTextureBackingAndLayout@01BCC4E0 | gr)
__int64 __fastcall BuildRetailTextureFormatAndTileDescription(
        __int64 _RDI,
        __int64 _RSI,
        unsigned __int8 a3,
        char a4,
        unsigned int a5,
        __m128 _XMM0)
{
  __int64 *v7; // r12
  __int64 v10; // r15
  __int64 v11; // rbx
  bool v15; // zf
  int v16; // eax
  int v17; // eax
  int v18; // ecx
  unsigned __int8 v19; // al
  unsigned __int8 v20; // si
  unsigned int v21; // eax
  unsigned __int16 v22; // di
  int v23; // esi
  int v24; // edx
  int v25; // edx
  int v26; // ecx
  unsigned int v27; // edx
  _BYTE *v29; // rsi
  __int64 v31; // rdx
  __int64 v32; // rcx
  __int64 v33; // r8
  __int64 result; // rax
  _BYTE v35[56]; // [rsp+0h] [rbp-3B0h] BYREF
  _BYTE v36[848]; // [rsp+38h] [rbp-378h] BYREF
  __int64 v37; // [rsp+388h] [rbp-28h]

  v7 = (__int64 *)slot___stack_chk_guard_a3e9fa8;
  __asm { vxorps  xmm0, xmm0, xmm0 }
  v10 = _RSI;
  v11 = _RDI;
  v37 = *(_QWORD *)slot___stack_chk_guard_a3e9fa8;
  __asm
  {
    vmovups ymmword ptr [rdi], ymm0
    vmovups ymmword ptr [rdi+20h], ymm0
    vmovups xmm0, cs:xmmword_9AC14F0
  }
  *(_QWORD *)(_RDI + 64) = 0;
  __asm { vmovups xmmword ptr [rdi+10h], xmm0 }
  *(_QWORD *)(_RDI + 32) = 0x100000001LL;
  __asm
  {
    vmovd   xmm0, dword ptr [rsi]
    vpmovzxwd xmm0, xmm0
    vmovq   qword ptr [rdi+14h], xmm0
  }
  v15 = *(_BYTE *)(_RSI + 6) == 3;
  v16 = *(unsigned __int16 *)(_RSI + 4);
  if ( *(_BYTE *)(_RSI + 6) != 3 )
    v16 = 1;
  *(_DWORD *)(_RDI + 28) = v16;
  v17 = *(unsigned __int16 *)(_RSI + 4);
  if ( v15 )
    v17 = 1;
  v18 = 0;
  *(_DWORD *)(_RDI + 36) = v17;
  *(_DWORD *)(_RDI + 32) = *(unsigned __int8 *)(_RSI + 10);
  v19 = *(_BYTE *)(_RSI + 9) - 1;
  if ( v19 <= 0x10u )
    v18 = RetailTextureLayoutSampleModeTable[v19];
  *(_DWORD *)(_RDI + 52) = v18;
  *(_QWORD *)(_RDI + 40) = MapRetailBufferViewFormat(a3, a5);
  v20 = 1;
  v21 = *(unsigned __int8 *)(v10 + 6);
  v22 = *(_WORD *)(v10 + 4);
  if ( v22 < 2u || v21 >= 2 )
  {
    v23 = 11;
    if ( v22 >= 7u && v21 == 2 )
      goto LABEL_17;
    v20 = *(_BYTE *)(v10 + 13) >> 7;
  }
  switch ( *(_BYTE *)(v10 + 6) )
  {
    case 0:
    case 4:
    case 5:
      v23 = 4 * v20 + 8;
      break;
    case 1:
      v24 = v20;
      v23 = 4 * v20 + 9;
      v25 = v24 | 0xE;
      if ( ((unsigned __int8)(0x3FB9Eu >> *(_BYTE *)(v10 + 9)) & (*(_BYTE *)(v10 + 9) < 0x12u)) != 0 )
        v23 = v25;
      break;
    case 2:
      v23 = 11;
      break;
    case 3:
      v23 = 10;
      break;
  }
LABEL_17:
  *(_DWORD *)(v11 + 16) = v23;
  v26 = 9;
  v27 = *(unsigned __int16 *)(v10 + 11);
  if ( (v27 & 0x1000) == 0 )
  {
    v26 = *(unsigned __int8 *)(v10 + 8);
    if ( v26 == 255 )
    {
      if ( v21 )
      {
        v26 = 24;
        if ( (a4 & 0x40) == 0 )
        {
          v26 = 27;
          if ( !(((unsigned __int8)(a4 & 0x20) >> 5) | (v27 >> 11) & 1) )
          {
            v26 = 5;
            if ( v21 != 3 )
              v26 = 4 * (a4 >= 0) + 1;
          }
        }
      }
      else
      {
        v26 = 0;
      }
    }
  }
  _RDI = v35;
  v29 = (_BYTE *)v11;
  *(_DWORD *)(v11 + 48) = v26;
  __asm
  {
    vpxor   xmm0, xmm0, xmm0
    vmovdqu ymmword ptr [rdi+14h], ymm0
    vmovdqu ymmword ptr [rdi], ymm0
  }
  if ( !(unsigned int)sub_8F25CC0(v35, v11, *(double *)&_XMM0) )
  {
    _RDI = v36;
    v29 = v35;
    ApplyDeferredResourceBindingRecords(v36, v35);
  }
  result = *v7;
  if ( *v7 != v37 )
  {
    plt___stack_chk_fail_8f68a00(_RDI, v29, v31, v32, v33);
    BUG();
  }
  return result;
}
