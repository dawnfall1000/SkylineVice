// function 00256670..0025694A sub_256670
// callers:
//   0020517F in sub_1FDB60 (001FDB60)
//   00205291 in sub_1FDB60 (001FDB60)
//   0020EBE7 in sub_208620 (00208620)
//   0020ECE5 in sub_208620 (00208620)
//   00217537 in sub_208620 (00208620)
//   0021761D in sub_208620 (00208620)
//   00230822 in InterpretRendererCommandSpanBody (0022AA90)
//   00238542 in InterpretRendererCommandSpanBody (0022AA90)
//   002464DE in ApplyRendererBackingOperation (00240EF0)
//   0024746F in ApplyRendererBackingOperation (00240EF0)
//   00253341 in ProcessRetailScheduledComputeDeferredWork (00252080)
//   00B6ECC3 in sub_B6B620 (00B6B620)
//   00B7AB56 in sub_B77B70 (00B77B70)
//   0133D8B5 in MapHairKeyBankWriteSource (0133D230)
//   0133ED41 in SelectRotatingRootChildByLiveSerial (0133E600)
//   013656E0 in CreateRetailTriangleAccelerationStructureOwner (01364A80)
//   0198AB3A in PrepareSelectedRenderTargets (01989580)
//   0198BF1D in PrepareSelectedRenderTargets (01989580)
//   01BCCC9A in ConfigureRetailTextureBackingAndLayout (01BCC4E0)
//   01BCCD09 in ConfigureRetailTextureBackingAndLayout (01BCC4E0)
//   03819B64 in CalculateRetailSurfaceSpanAndAlignment (03819340)
//   03CF289C in sub_3CF2520 (03CF2520)
//   08516D21 in BuildRetailDefaultSampledTextureView (08516CB0)
//   08517ADB in BuildDepthTargetViewDescriptor (08517A80)
//   08525E5F in ResolveResourceAccessForCommand (08525430)
//   085350FA in DrawAgcToolkitPrimitivePass (08534F70)
//   08536820 in sub_8536770 (08536770)
__int64 __fastcall sub_256670(_DWORD *_RDI, __int64 _RSI, char a3, _QWORD *a4, _QWORD *a5, _QWORD *a6, __m128 _XMM0)
{
  _DWORD *v9; // r12
  int v12; // edi
  unsigned int v13; // r14d
  int v14; // edi
  int v15; // eax
  unsigned __int8 v16; // di
  char v17; // r13
  __int64 v18; // rdi
  char *v19; // rax
  unsigned __int8 v20; // r15
  __int64 v21; // rbx
  unsigned __int64 v22; // rdi
  bool v23; // zf
  int v24; // esi
  __int64 v25; // rdx
  char v26; // al
  int v27; // r13d
  __int64 v28; // rax
  unsigned __int64 v29; // rcx
  __int64 v30; // rbx
  unsigned int v31; // ecx
  __int64 v32; // rdx
  __int64 v33; // rcx
  unsigned int v38; // [rsp+24h] [rbp-43Ch]
  _DWORD v39[2]; // [rsp+28h] [rbp-438h]
  _BYTE v40[24]; // [rsp+30h] [rbp-430h] BYREF
  unsigned __int64 v41; // [rsp+48h] [rbp-418h]
  unsigned int v42; // [rsp+54h] [rbp-40Ch]
  _BYTE v43[72]; // [rsp+E0h] [rbp-380h] BYREF
  unsigned __int64 v44; // [rsp+128h] [rbp-338h]
  __int64 v45; // [rsp+158h] [rbp-308h]
  __int64 v46; // [rsp+430h] [rbp-30h]

  __asm { vxorps  xmm0, xmm0, xmm0 }
  v9 = _RDI;
  v46 = *(_QWORD *)slot___stack_chk_guard_a3e9fa8;
  __asm
  {
    vmovups ymmword ptr [rdi+20h], ymm0
    vmovups ymmword ptr [rdi+38h], ymm0
    vmovups ymmword ptr [rdi], ymm0
  }
  _RDI[13] = 1;
  _RDI[14] = 3;
  __asm
  {
    vmovd   xmm0, dword ptr [rsi]
    vpmovzxwd xmm0, xmm0
    vmovq   qword ptr [rdi+28h], xmm0
  }
  _RDI[12] = *(unsigned __int8 *)(_RSI + 10);
  v12 = *(unsigned __int16 *)(_RSI + 4);
  if ( *(_BYTE *)(_RSI + 6) == 3 )
    v12 = 1;
  v9[13] = v12;
  v13 = *(unsigned __int8 *)(_RSI + 7);
  v14 = (2 * (v13 != 118)) | 1;
  if ( v13 == 55 )
    v14 = 1;
  v15 = 0;
  v9[14] = v14;
  v16 = *(_BYTE *)(_RSI + 9) - 1;
  if ( v16 <= 0x10u )
    v15 = dword_9E8D5D4[v16];
  v9[16] = v15;
  v17 = 1;
  v9[15] = v13 == 118 || v13 == 20;
  if ( (v13 <= 0x37 && (v18 = 0x80010000100000LL, _bittest64(&v18, v13)) || v13 == 118)
    && (*(_BYTE *)(_RSI + 11) & 1) != 0 )
  {
    if ( (a3 & 0x88) != 0 && (*(_BYTE *)(_RSI + 13) & 2) != 0 )
      v19 = (char *)&loc_4000000;
    else
      v19 = (char *)&loc_FFFFFE + 2;
    v17 = 0;
  }
  else
  {
    v19 = nullptr;
  }
  *((_QWORD *)v9 + 9) = v19;
  v20 = 0;
  if ( (unsigned int)sub_1342A70(v43, v9, 0) )
  {
    v21 = 0;
    v22 = 0;
  }
  else
  {
    v21 = v45;
    v22 = v44;
  }
  if ( v13 == 118 || v13 == 20 )
  {
    v23 = (unsigned int)sub_1342A70(v43, v9, 1) == 0;
    if ( !v23 || v45 == 0 )
    {
      v24 = 0;
      v20 = 0;
    }
    else
    {
      v24 = 1;
      v25 = v21 + v44 - 1;
      v38 = v25 & -(int)v44;
      v21 = v45 + (v25 & -(__int64)v44);
      v20 = 1;
      if ( v22 <= v44 )
        v22 = v44;
    }
  }
  else
  {
    v24 = 0;
  }
  if ( v17 )
  {
    v26 = 0;
  }
  else
  {
    v27 = v24;
    if ( (unsigned int)sub_1342A70(v43, v9, 0) || (sub_133FD50(v40, v43), (v28 = v42) == 0) )
    {
      v26 = 0;
    }
    else
    {
      v29 = v41;
      ++v24;
      v30 = (v21 + v41 - 1) & -(__int64)v41;
      v39[v27 - 1] = v30;
      v21 = v28 + v30;
      v26 = 1;
      if ( v22 <= v29 )
        v22 = v29;
    }
  }
  v39[v24 - 1] = v21;
  v31 = v38;
  *a4 = v38;
  v32 = v39[0] - v31;
  v33 = 0;
  if ( !v20 )
    v32 = 0;
  *a5 = v32;
  if ( v26 )
    v33 = v39[v20] - v39[v20 - 1];
  *a6 = v33;
  if ( *(_QWORD *)slot___stack_chk_guard_a3e9fa8 != v46 )
  {
    plt___stack_chk_fail_8f68a00(v22);
    BUG();
  }
  return v21;
}
