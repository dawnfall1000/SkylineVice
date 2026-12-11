// function 01BCC370..01BCC4DB InitializeTargetResourceRegistryEntry
// comment: rmap r63: rmap[texture|verified] grcore.texture: computes surface span/alignment (03819340), element stride from RetailEngineSelectorStrideBits, copies 16-byte image desc to backing +56, refcount +70=1 (evidence: callers 01BC7E10, 01BCBCD0, 040D4180) | rmap[gpu-memory|verified] grcore.texture: Initialize target resource geometry and registry clear data. (evidence: Calls 03819340 at 01BCC3B0; 01BCC475 resolves 0E7BBC58, 01BCC498 writes clear tuple in entry.) | rmap[sweep-18|verified] grcore.memory: existing name kept (evidence: existing name InitializeTargetResourceRegistryEntry; called by 01BC7E10 CreateColorTargetBacking; called by 01BCBCD0 CreateRetailTextureBacking)
// callers:
//   01BC8103 in CreateColorTargetBacking (01BC7E10)
//   01BC8178 in CreateColorTargetBacking (01BC7E10)
//   01BCBF42 in CreateRetailTextureBacking (01BCBCD0)
//   01BCC02F in CreateRetailTextureBacking (01BCBCD0)
//   040D4462 in InitTransientTextureBackingNode (040D4180)
//   040D4583 in InitTransientTextureBackingNode (040D4180)
// rmap r63: rmap[texture|verified] grcore.texture: computes surface span/alignment (03819340), element stride from RetailEngineSelectorStrideBits, copies 16-byte image desc to backing +56, refcount +70=1 (evidence: callers 01BC7E10, 01BCBCD0, 040D4180)
// rmap[gpu-memory|verified] grcore.texture: Initialize target resource geometry and registry clear data. (evidence: Calls 03819340 at 01BCC3B0; 01BCC475 resolves 0E7BBC58, 01BCC498 writes clear tuple in entry.)
// rmap[sweep-18|verified] grcore.memory: existing name kept (evidence: existing name InitializeTargetResourceRegistryEntry; called by 01BC7E10 CreateColorTargetBacking; called by 01BCBCD0 CreateRetailTextureBacking)
__int64 __fastcall InitializeTargetResourceRegistryEntry(
        __int64 a1,
        __int64 *a2,
        char a3,
        unsigned int a4,
        char a5,
        __int16 a6,
        __int64 a7)
{
  __int16 v7; // r14
  char v13; // cl
  unsigned __int8 v14; // al
  unsigned int v15; // edx
  int v16; // esi
  unsigned int v17; // esi
  __int64 v18; // rax
  __int64 result; // rax
  _BYTE v25[4]; // [rsp+8h] [rbp-38h] BYREF
  unsigned int v26; // [rsp+Ch] [rbp-34h] BYREF
  __int64 v27; // [rsp+10h] [rbp-30h]

  v7 = a4;
  v27 = *(_QWORD *)slot___stack_chk_guard_a3e9fa8;
  v13 = CalculateRetailSurfaceSpanAndAlignment(a2, a4, &v26, v25);
  v14 = *((_BYTE *)a2 + 7);
  if ( (unsigned __int8)(v14 - 70) < 0xFu || (v15 = v14 - 94, v15 <= 0x1E) && (v16 = 2013265983, _bittest(&v16, v15)) )
    v17 = 2 * RetailEngineSelectorStrideBits[(unsigned __int8)(v14 - 1)];
  else
    v17 = RetailEngineSelectorStrideBits[(unsigned __int8)(v14 - 1)] >> 3;
  *(_DWORD *)(a1 + 8) = v26 / v17;
  *(_WORD *)(a1 + 12) = v17 | *(_WORD *)(a1 + 12) & 0xF000;
  *(_WORD *)(a1 + 14) = v7;
  *(_WORD *)(a1 + 16) = (*(_WORD *)(a1 + 16) & 0x8040) + (a3 & 3 | (8 * a5) & 0x18) + 2432;
  *(_DWORD *)(a1 + 20) = 0;
  *(_WORD *)(a1 + 76) = a6;
  v18 = *a2;
  *(_QWORD *)(a1 + 62) = *(__int64 *)((char *)a2 + 6);
  *(_QWORD *)(a1 + 56) = v18;
  *(_BYTE *)(a1 + 64) = v13;
  *(_WORD *)(a1 + 70) = 1;
  *(_BYTE *)(a1 + 79) = ((a5 & 2) != 0) | *(_BYTE *)(a1 + 79) & 0xF0;
  if ( (v7 & 0x60) != 0 )
  {
    _RAX = a7;
    _RCX = *(_QWORD *)(RendererResourceRegistry + 8LL * *(unsigned __int16 *)(a1 + 18) - 8);
    __asm { vmovups xmm0, xmmword ptr [rax] }
    _RDX = 80 * (unsigned int)*(unsigned __int16 *)(_RCX + 104);
    __asm { vmovups xmmword ptr [rcx+rdx+6Ch], xmm0; resource_registry_store_logical_color. Conditional on resource flags intersecting 0x60. Stores four binary32 channels to entry +0x6C + 0x50*u16(entry+0x68), indexed by u16(resource+0x12)-1. }
  }
  result = *(_QWORD *)slot___stack_chk_guard_a3e9fa8;
  if ( *(_QWORD *)slot___stack_chk_guard_a3e9fa8 != v27 )
  {
    plt___stack_chk_fail_8f68a00(a2);
    BUG();
  }
  return result;
}
