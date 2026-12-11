// function 040D4180..040D494E InitTransientTextureBackingNode
// comment: rmap r63: rmap[buffer|verified] grcore.texture: Build/update transient image registration node (evidence: 0386A8FE/A974 call; 040D44A8 backing node +10h, 040D44BD/44C7 pass bounds, 040D4508 links backing and node) | rmap[gpu-memory|verified] grcore.texture: Build keyed transient texture backing and queue physical/auxiliary work. (evidence: 040D4467/44D2 load 0E3D1F00; 040D4669 accesses 0E3D1F08.) | rmap[globals|inferred] grcore.context: Writes or atomically updates RendererCommandRingSlotRecords (evidence: 040D48DE RW/pointee_indexed 0E3BED98) | rmap[sweep-3e|verified] grcore.texture: existing analyst name (evidence: anchor buffer:InitTransientTextureBackingNode; installs vtable 0A398C50 vtables:RetailTextureBackingDeferredReference; installs vtable 0A398DE0 vtables:RetailTextureSampledAuxiliary; data 0A398C50 texture:RetailTextureBa)
// callers:
//   01BC668C in CreateRetailColorTargetBacking (01BC6540)
//   032A469F in InitWindNewEffect (032A3F10)
//   0386890D in CreateKeyedSampledColorTexture (03868860)
//   0386894B in CreateKeyedSampledColorTexture (03868860)
//   0386A8FE in CreateKeyedRenderTargetAndView (0386A690)
//   0386A974 in CreateKeyedRenderTargetAndView (0386A690)
//   03DEB46A in CreateKeyedTransientSampledTexture (03DEB3A0)
//   03DEB4C4 in CreateKeyedTransientSampledTexture (03DEB3A0)
//   040D3FD1 in InitializeRetailWindDeferredVolumePair (040D3F00)
//   040D40AC in InitializeRetailWindDeferredVolumePair (040D3F00)
//   0854333D in CreateKeyedDepthPlannerTarget (08543290)
//   08543380 in CreateKeyedDepthPlannerTarget (08543290)
//   08D4E530 in CreateTransientTexturePyramidAndViews (08D4E480)
//   08D4E5A7 in CreateTransientTexturePyramidAndViews (08D4E480)
//   08D4E61B in CreateTransientTexturePyramidAndViews (08D4E480)
// rmap r63: rmap[buffer|verified] grcore.texture: Build/update transient image registration node (evidence: 0386A8FE/A974 call; 040D44A8 backing node +10h, 040D44BD/44C7 pass bounds, 040D4508 links backing and node)
// rmap[gpu-memory|verified] grcore.texture: Build keyed transient texture backing and queue physical/auxiliary work. (evidence: 040D4467/44D2 load 0E3D1F00; 040D4669 accesses 0E3D1F08.)
// rmap[globals|inferred] grcore.context: Writes or atomically updates RendererCommandRingSlotRecords (evidence: 040D48DE RW/pointee_indexed 0E3BED98)
// rmap[sweep-3e|verified] grcore.texture: existing analyst name (evidence: anchor buffer:InitTransientTextureBackingNode; installs vtable 0A398C50 vtables:RetailTextureBackingDeferredReference; installs vtable 0A398DE0 vtables:RetailTextureSampledAuxiliary; data 0A398C50 texture:RetailTextureBa)
// local variable allocation has failed, the output may be wrong!
__int64 __fastcall InitTransientTextureBackingNode(
        int a1,
        int a2,
        __int64 a3,
        __int64 a4,
        int a5,
        unsigned int a6,
        __m128 _XMM0,
        __m128 _XMM1,
        __int64 a9,
        int *a10,
        __int64 a11)
{
  _QWORD *v12; // r13
  __int64 v13; // r12
  char v15; // al
  unsigned __int64 v16; // rax
  __int64 v17; // rcx
  __int16 v18; // cx
  __int64 v19; // rsi
  __int16 v20; // cx
  int v21; // r14d
  __int64 v22; // rdi
  __int64 v24; // r15
  _BYTE *v25; // r13
  __int64 *v29; // rax
  __int64 v30; // rax
  __int64 v31; // r15
  __int64 *v32; // rax
  int *v33; // rax
  _QWORD *v34; // r15
  __int64 v35; // r14
  _QWORD *v36; // rax
  __int128 v37; // rdx OVERLAPPED
  char v38; // r14
  __int16 v39; // r15
  __int64 v40; // rdx
  _DWORD *v41; // rax
  __int64 v42; // r15
  int v43; // eax
  unsigned __int16 v44; // dx
  char v45; // al
  char v46; // cl
  unsigned __int64 v49; // rcx
  char v50; // al
  __int64 v51; // rdx
  _QWORD *v52; // rbx
  __int64 v53; // r14
  __int64 v57; // r13
  _QWORD *v60; // rcx
  __int64 v62; // rdx
  unsigned __int64 v63; // rax
  unsigned __int64 v64; // rax
  double v65; // xmm0_8
  __int64 v66; // rcx
  __int64 v67; // rdx
  __int64 v68; // rax
  __int64 v70; // rcx
  double v71; // xmm0_8
  int v77; // [rsp+3Ch] [rbp-54h]
  _BYTE v78[28]; // [rsp+40h] [rbp-50h] BYREF
  int v79; // [rsp+5Ch] [rbp-34h] BYREF
  __int64 v80; // [rsp+60h] [rbp-30h]

  v12 = (_QWORD *)slot___stack_chk_guard_a3e9fa8;
  v13 = 0;
  v80 = *(_QWORD *)slot___stack_chk_guard_a3e9fa8;
  if ( !*(_WORD *)a4 || !*(_WORD *)(a4 + 2) )
    goto LABEL_77;
  v15 = *(_BYTE *)(a4 + 13);
  if ( (v15 & 2) != 0 && (v15 & 1) == 0 )
  {
    v16 = *(unsigned __int8 *)(a4 + 7);
    if ( v16 <= 0x37 && (v17 = 0x80010000100000LL, _bittest64(&v17, v16)) || (_DWORD)v16 == 118 )
    {
      v18 = *(_WORD *)(a4 + 11);
      if ( (v18 & 1) != 0 )
        goto LABEL_13;
    }
    else
    {
      v18 = *(_WORD *)(a4 + 11);
    }
    v13 = 0;
    if ( (_BYTE)v16 != 118 && (_BYTE)v16 != 20 || (v18 & 0x100) == 0 )
      goto LABEL_77;
  }
LABEL_13:
  v13 = a11;
  if ( a11 )
  {
    if ( (*(_BYTE *)(a11 + 68) & 0x40) != 0 && *(_QWORD *)(a11 + 24) )
      __asm { int     41h; (NOT a vector!) FIXED DISK PARAMS (XT,AT,XT2,XT286,PS except ESDI) }
    v19 = *(_QWORD *)(a11 + 24);
    if ( v19 )
    {
      v20 = *(_WORD *)(a11 + 16);
      if ( (v20 & 4) != 0 )
      {
        if ( v19 - (__int64)RendererLegacyStorageBaseInput < (unsigned __int64)RendererLegacyStorageOffsetInput )
        {
          v66 = *((_QWORD *)&RendererLegacyStorageBaseInput + 1);
          v67 = 80LL
              * (unsigned int)((v19 - (__int64)RendererLegacyStorageBaseInput)
                             / (unsigned __int64)(unsigned int)CommandSegmentSize);
          v68 = *(_QWORD *)(*((_QWORD *)&RendererLegacyStorageBaseInput + 1) + v67 + 64);
          if ( (*(_DWORD *)(*((_QWORD *)&RendererLegacyStorageBaseInput + 1) + v67 + 32))-- == 1 )
          {
            v70 = v67 + v66;
            *(_QWORD *)(v70 + 64) = 0;
            **(_QWORD **)(v68 + 74112) = v70;
            *(_QWORD *)(v68 + 74112) = v70 + 56;
            ++*(_DWORD *)(v68 + 74120);
          }
        }
        else
        {
          v21 = a1;
          if ( (v20 & 2) != 0 )
            v22 = *(_QWORD *)RenderConfigurationBucketAllocator.m256_f32;
          else
            v22 = *(_QWORD *)&RenderConfigurationBucketAllocator.m256_f32[4];
          (*(void (__fastcall **)(__int64))(*(_QWORD *)v22 + 16LL))(v22);
          a1 = v21;
        }
      }
    }
    v39 = *(_WORD *)(a11 + 70);
    if ( (unsigned __int16)(*(_WORD *)(a11 + 18) - 1) < (unsigned __int16)RendererResourceRegistryCapacity )
    {
      ReleaseRendererResourceRegistryEntry(a11);
      v40 = 1;
      if ( *(_BYTE *)(a4 + 6) != 3 )
        v40 = *(unsigned __int16 *)(a4 + 4);
      AllocateRendererResourceRegistryEntry(a11, *(unsigned __int8 *)(a4 + 10), v40, a6, a4);
    }
    InitializeTargetResourceRegistryEntry(a11, a4, 1, a6, 0, a5, a9);
    *(_WORD *)(a11 + 70) = v39;
    v41 = *(_DWORD **)(a11 + 48);
    do
    {
      if ( (*v41 & 7) == 2 )
        break;
      v41 = (_DWORD *)(*(_QWORD *)v41 & 0xFFFFFFFFFFFFFFF8LL);
    }
    while ( v41 );
    v41[2] = a1;
    v38 = a6;
    v41[3] = a2;
  }
  else
  {
    if ( !*(_BYTE *)(__readfsqword(0) - 2768) )
    {
      v63 = __readfsqword(0);
      *(_BYTE *)(v63 - 2768) = 1;
      *(_DWORD *)(v63 - 2960) = 0;
    }
    v24 = 32 * ((unsigned __int8)(a6 & 8) >> 3) + 96LL;
    v25 = *(_BYTE **)(__readfsqword(0) - 320);
    if ( !v25 )
    {
      v25 = (_BYTE *)RendererTailFallbackAllocator[0];
      *(_QWORD *)(__readfsqword(0) - 320) = RendererTailFallbackAllocator[0];
    }
    _RAX = (**(__int64 (__fastcall ***)(_BYTE *, __int64, __int64))v25)(
             v25,
             32 * ((unsigned __int8)(a6 & 8) >> 3) + 96LL,
             8);
    if ( _RAX )
    {
      v13 = _RAX;
      _RCX = a6;
      __asm
      {
        vxorps  xmm0, xmm0, xmm0
        vmovups ymmword ptr [rax+1Ch], ymm0
        vmovups ymmword ptr [rax+8], ymm0
      }
      *(_WORD *)(_RAX + 60) = 1;
      *(_BYTE *)(_RAX + 66) = 1;
      *(_DWORD *)(_RAX + 62) = 16711681;
      *(_WORD *)(_RAX + 67) = 0;
      *(_BYTE *)(_RAX + 69) = 0;
      *(_QWORD *)_RAX = &RetailTextureBackingVtable;
      *(_DWORD *)(_RAX + 80) = -1;
    }
    else
    {
      if ( v25[24] == 1 )
      {
        v65 = sub_1050(&RenderConfigurationAllocatorDiagnosticLock);
        (*(void (__fastcall **)(_BYTE *, __int64, __int64, double))(*(_QWORD *)v25 + 48LL))(v25, v24, 8, v65);
        __asm { int     41h; (NOT a vector!) FIXED DISK PARAMS (XT,AT,XT2,XT286,PS except ESDI) }
        *(double *)_XMM0.m128_u64 = sub_1000(&RenderConfigurationAllocatorDiagnosticLock);
      }
      _RCX = a6;
      v13 = 0;
    }
    *(_QWORD *)(v13 + 40) = 0;
    if ( (_RCX & 8) != 0 )
    {
      *(_QWORD *)(v13 + 40) = v13 + 96;
      *(_QWORD *)(v13 + 104) = 0;
      *(_DWORD *)(v13 + 114) = -1;
      *(_WORD *)(v13 + 118) = -1;
      *(_QWORD *)(v13 + 120) = 0;
      *(_QWORD *)(v13 + 96) = &RetailTextureSampledAuxiliaryVtable;
      *(_WORD *)(v13 + 112) = 20;
    }
    if ( (_RCX & 0xE0) != 0 )
    {
      v62 = 1;
      if ( *(_BYTE *)(a4 + 6) != 3 )
        v62 = *(unsigned __int16 *)(a4 + 4);
      AllocateRendererResourceRegistryEntry(v13, *(unsigned __int8 *)(a4 + 10), v62, _RCX, a4);
      LODWORD(_RCX) = a6;
    }
    else
    {
      __asm { blsr    eax, ecx }
    }
    if ( a3 )
    {
      v29 = *(__int64 **)(v13 + 48);
      if ( v29 )
      {
        while ( 1 )
        {
          v30 = *v29;
          if ( (v30 & 7) == 5 )
            break;
          v29 = (__int64 *)(v30 & 0xFFFFFFFFFFFFFFF8LL);
          if ( !v29 )
            goto LABEL_39;
        }
      }
      else
      {
LABEL_39:
        if ( !*(_BYTE *)(__readfsqword(0) - 2768) )
        {
          v64 = __readfsqword(0);
          *(_BYTE *)(v64 - 2768) = 1;
          *(_DWORD *)(v64 - 2960) = 0;
        }
        v31 = *(_QWORD *)(__readfsqword(0) - 320);
        if ( !v31 )
        {
          v31 = RendererTailFallbackAllocator[0];
          *(_QWORD *)(__readfsqword(0) - 320) = RendererTailFallbackAllocator[0];
        }
        v32 = (__int64 *)(**(__int64 (__fastcall ***)(__int64, __int64, __int64, double))v31)(
                           v31,
                           16,
                           16,
                           *(double *)_XMM0.m128_u64);
        if ( !v32 )
        {
          v71 = sub_1050(&RenderConfigurationAllocatorDiagnosticLock);
          (*(void (__fastcall **)(__int64, __int64, __int64, double))(*(_QWORD *)v31 + 48LL))(v31, 16, 16, v71);
          __asm { int     41h; (NOT a vector!) FIXED DISK PARAMS (XT,AT,XT2,XT286,PS except ESDI) }
          sub_1000(&RenderConfigurationAllocatorDiagnosticLock);
          BUG();
        }
        *v32 = *(_QWORD *)(v13 + 48) | 5LL;
        v32[1] = a3;
        LODWORD(_RCX) = a6;
        *(_QWORD *)(v13 + 48) = v32;
      }
    }
    v33 = a10;
    v79 = 0;
    if ( !a10 )
      v33 = &v79;
    *(_DWORD *)(v13 + 72) = *v33;
    InitializeTargetResourceRegistryEntry(v13, a4, 1, _RCX, 0, a5, a9);
    v34 = (_QWORD *)RetailTransientRendererSlots;
    sub_1050(RetailTransientRendererSlots);
    v35 = v34[7];
    v34[7] = *(_QWORD *)(v35 + 8);
    *(_QWORD *)v35 = v34 + 5;
    v36 = (_QWORD *)v34[6];
    *(_QWORD *)(v35 + 8) = v36;
    *v36 = v35;
    v34[6] = v35;
    ++v34[8];
    sub_1000(v34);
    *(_QWORD *)(v35 + 16) = v13;
    *(_QWORD *)(v35 + 24) = *(_QWORD *)(v13 + 48) | 2LL;
    *(_DWORD *)(v35 + 32) = a1;
    *(_DWORD *)(v35 + 36) = a2;
    *(_WORD *)(v35 + 40) = 0;
    v12 = (_QWORD *)slot___stack_chk_guard_a3e9fa8;
    v37 = (unsigned __int64)(v35 + 16 - *(_QWORD *)(RetailTransientRendererSlots + 32));
    *(__int128 *)((char *)&v37 - 8) = 0xAAAAAAAAAAAAAAABLL;
    *(_WORD *)(v35 + 42) = (unsigned int)((v37 * (unsigned __int128)0xAAAAAAAAAAAAAAABLL) >> 64) >> 5;
    *(_DWORD *)(v35 + 44) = 0;
    v38 = a6;
    *(_QWORD *)(v13 + 48) = *((_QWORD *)&v37 + 1);
  }
  v42 = *(_QWORD *)(v13 + 40);
  v43 = *(unsigned __int8 *)(v13 + 62);
  if ( v43 == 1 )
  {
    v44 = *(_WORD *)(v13 + 60);
    v45 = 1;
    if ( *(_BYTE *)(v13 + 65) )
    {
      v46 = 112;
      if ( v44 <= 1u && *(char *)(v13 + 69) >= 0 )
        v46 = 80;
    }
    else
    {
      v46 = 96;
      if ( v44 <= 1u && *(char *)(v13 + 69) >= 0 )
        v46 = 64;
    }
  }
  else if ( *(_BYTE *)(v13 + 62) )
  {
    if ( v43 == 2 )
    {
      v45 = 2;
      v46 = -112;
      if ( *(_WORD *)(v13 + 60) <= 6u && *(char *)(v13 + 69) >= 0 )
        v46 = 0x80;
    }
    else if ( v43 == 3 )
    {
      v45 = 3;
      v46 = -96;
    }
    else
    {
      v45 = 4;
      v46 = 16;
    }
  }
  else
  {
    v46 = 48;
    if ( *(_WORD *)(v13 + 60) <= 1u && *(char *)(v13 + 69) >= 0 )
      v46 = 32;
    v45 = 0;
  }
  __asm { vmovups xmm0, cs:PrimaryCompanionViewRequestSeed; PrimaryCompanionViewRequestSeed. Four dwords seed selector 2, starting mip 0, mip count 15 and starting layer 0. The output helper adds the remaining range and format fields before normalization. }
  _RSI = v78;
  *(_QWORD *)(v42 + 8) = v13;
  *(_BYTE *)(v42 + 16) = v46 | v45;
  *(_WORD *)(v42 + 22) = -1;
  *(_DWORD *)(v42 + 18) = -1;
  __asm { vmovups xmmword ptr [rsi], xmm0 }
  *(_DWORD *)&v78[16] = 4095;
  *(_QWORD *)&v78[20] = 0;
  NormalizeTextureViewRequest(v13, v78);
  if ( (v38 & 0x40) != 0 )
  {
    v49 = *(unsigned __int8 *)(a4 + 7);
    v50 = 1;
    if ( v49 > 0x37 || (v51 = 0x80010000100000LL, !_bittest64(&v51, v49)) )
    {
      if ( (_DWORD)v49 != 118 )
        v50 = 2;
    }
    v78[24] = v50;
  }
  v52 = (_QWORD *)TransientAuxiliaryViewSlots;
  v53 = TransientAuxiliaryViewSlots + 40;
  if ( a11 )
  {
    sub_1050(TransientAuxiliaryViewSlots);
    for ( _RAX = v52[6]; _RAX != v53; _RAX = *(_QWORD *)(_RAX + 8) )
    {
      if ( *(_QWORD *)(_RAX + 16) == v42 )
      {
        __asm
        {
          vmovups xmm0, [rbp+var_50]
          vmovups xmm1, [rbp+var_50+0Ch]
          vmovups xmmword ptr [rax+24h], xmm1
          vmovups xmmword ptr [rax+18h], xmm0
        }
      }
    }
  }
  else
  {
    __asm { vmovups xmm0, [rbp+var_50] }
    v57 = *(_QWORD *)&v78[16];
    v77 = *(_DWORD *)&v78[24];
    __asm { vmovaps [rbp+var_80], xmm0 }
    sub_1050(TransientAuxiliaryViewSlots);
    _RAX = v52[7];
    __asm { vmovaps xmm0, [rbp+var_80] }
    v52[7] = *(_QWORD *)(_RAX + 8);
    *(_QWORD *)_RAX = v53;
    v60 = (_QWORD *)v52[6];
    *(_QWORD *)(_RAX + 8) = v60;
    *v60 = _RAX;
    v52[6] = _RAX;
    *(_QWORD *)(_RAX + 16) = v42;
    __asm { vmovups xmmword ptr [rax+18h], xmm0 }
    *(_QWORD *)(_RAX + 40) = v57;
    *(_DWORD *)(_RAX + 48) = v77;
    *(_QWORD *)(_RAX + 52) = 0xFFFFFFFF00000000LL;
    *(_DWORD *)(_RAX + 60) = 0;
    ++v52[8];
    v12 = (_QWORD *)slot___stack_chk_guard_a3e9fa8;
  }
  *(double *)_XMM0.m128_u64 = sub_1000(v52);
LABEL_77:
  if ( *v12 != v80 )
  {
    plt___stack_chk_fail_8f68a00(*(double *)_XMM0.m128_u64, *(double *)_XMM1.m128_u64);
    BUG();
  }
  return v13;
}
