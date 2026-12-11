// function 03949ED0..0394A392 InitializeDefaultClearPrograms
// comment: rmap r63: rmap[effects|inferred] grcore.shader: Effect owner/init: RequireRetailRegisteredShaderEffect(?@03949F1E, ?@0394A096, ?@0394A29F, ?@0394A328) (evidence: call 03948FC0 at 03949F1E with memory:$ embedded default clear / adjacent compute / copy-subresource programs; call 03948FC0 at 0394A096 with memory:$ embedded default clear / adjacent compute / copy-subresource programs) | rmap[sweep-34|inferred] grcore.shader: InitializeDefaultClearPrograms (evidence: ELF FDE 09949A70; analyst label InitializeDefaultClearPrograms at function entry 03949ED0)
// callers:
//   0851C8D5 in InitializeAgcDeviceState (08517CA0)
// rmap r63: rmap[effects|inferred] grcore.shader: Effect owner/init: RequireRetailRegisteredShaderEffect(?@03949F1E, ?@0394A096, ?@0394A29F, ?@0394A328) (evidence: call 03948FC0 at 03949F1E with memory:$ embedded default clear / adjacent compute / copy-subresource programs; call 03948FC0 at 0394A096 with memory:$ embedded default clear / adjacent compute / copy-subresource programs)
// rmap[sweep-34|inferred] grcore.shader: InitializeDefaultClearPrograms (evidence: ELF FDE 09949A70; analyst label InitializeDefaultClearPrograms at function entry 03949ED0)
__int64 __fastcall InitializeDefaultClearPrograms(double a1, double a2)
{
  __int64 *v2; // r15
  _QWORD *v3; // rax
  _DWORD *v4; // rdx
  __int64 v5; // rcx
  __int64 v6; // rdi
  __int64 v7; // rax
  __int64 v8; // rbx
  __int64 v9; // rcx
  __int64 v10; // rcx
  __int64 v11; // rcx
  __int64 v12; // rcx
  __int64 v13; // rcx
  __int64 v14; // rcx
  _QWORD *v15; // rbx
  __int64 i; // r14
  __int64 v17; // rax
  __int64 v18; // rbx
  __int64 v19; // rcx
  __int64 result; // rax
  _BYTE v21[64]; // [rsp+0h] [rbp-70h] BYREF
  __int64 v22; // [rsp+40h] [rbp-30h]

  v2 = (__int64 *)slot___stack_chk_guard_a3e9fa8;
  v22 = *(_QWORD *)slot___stack_chk_guard_a3e9fa8;
  FormatEmbeddedEffectMemoryPath(v21, 64, &EmbeddedDefaultClearGraphics, 10878, &unk_9C57501);
  v3 = (_QWORD *)RequireRetailRegisteredShaderEffect(v21, 1);
  v4 = (_DWORD *)v3[397];
  v5 = v3[398];
  v6 = 3LL * ((*v4 >> 15) & 0x1FF);
  DefaultClearVertexProgram = *(_QWORD *)(v3[391] + 8LL * *(unsigned __int8 *)(v5 + 24LL * ((*v4 >> 15) & 0x1FF)));
  v7 = v3[392];
  DefaultPS_ClearInt32 = *(_QWORD *)(v7 + 8LL * *(unsigned __int8 *)(v5 + 8 * v6 + 1));
  DefaultPS_ClearUint32 = *(_QWORD *)(v7 + 8LL * *(unsigned __int8 *)(v5 + 24LL * ((v4[1] >> 15) & 0x1FF) + 1));
  DefaultPS_ClearUint64 = *(_QWORD *)(v7 + 8LL * *(unsigned __int8 *)(v5 + 24LL * ((v4[2] >> 15) & 0x1FF) + 1));
  DefaultPS_Clear16Unorm = *(_QWORD *)(v7 + 8LL * *(unsigned __int8 *)(v5 + 24LL * ((v4[3] >> 15) & 0x1FF) + 1));
  DefaultPS_Clear16Snorm = *(_QWORD *)(v7 + 8LL * *(unsigned __int8 *)(v5 + 24LL * ((v4[4] >> 15) & 0x1FF) + 1));
  DefaultPS_Clear = *(_QWORD *)(v7 + 8LL * *(unsigned __int8 *)(v5 + 24LL * ((v4[5] >> 15) & 0x1FF) + 1));
  DefaultPS_ClearMulti4 = *(_QWORD *)(v7 + 8LL * *(unsigned __int8 *)(v5 + 24LL * ((v4[6] >> 15) & 0x1FF) + 1));
  DefaultPS_ClearMulti2_F16_Uint16 = *(_QWORD *)(v7 + 8LL
                                                    * *(unsigned __int8 *)(v5 + 24LL * ((v4[7] >> 15) & 0x1FF) + 1));
  DefaultPS_ClearF32 = *(_QWORD *)(v7 + 8LL * *(unsigned __int8 *)(v5 + 24LL * ((v4[8] >> 15) & 0x1FF) + 1));
  DefaultPS_ClearF64 = *(_QWORD *)(v7 + 8LL * *(unsigned __int8 *)(v5 + 24LL * ((v4[9] >> 15) & 0x1FF) + 1));
  DefaultPS_ClearF128 = *(_QWORD *)(v7 + 8LL * *(unsigned __int8 *)(v5 + 24LL * ((v4[10] >> 15) & 0x1FF) + 1));
  FormatEmbeddedEffectMemoryPath(v21, 64, &EmbeddedAdjacentComputePrograms, 8732, &unk_9C57501);
  v8 = RequireRetailRegisteredShaderEffect(v21, 1);
  do
  {
    plt_sceKernelUsleep_8f670e0(1000);
    v9 = *(_QWORD *)(v8 + 3168);
  }
  while ( !*(_QWORD *)(v9
                     + 8LL
                     * *(unsigned __int8 *)(*(_QWORD *)(v8 + 3184)
                                          + 24LL * ((**(_DWORD **)(v8 + 3176) >> 15) & 0x1FF)
                                          + 5)) );
  AdjacentComputeFirstProgram = *(_QWORD *)(v9
                                          + 8LL
                                          * *(unsigned __int8 *)(*(_QWORD *)(v8 + 3184)
                                                               + 24LL * ((**(_DWORD **)(v8 + 3176) >> 15) & 0x1FF)
                                                               + 5));
  do
  {
    plt_sceKernelUsleep_8f670e0(1000);
    v10 = *(_QWORD *)(v8 + 3168);
  }
  while ( !*(_QWORD *)(v10
                     + 8LL
                     * *(unsigned __int8 *)(*(_QWORD *)(v8 + 3184)
                                          + 24LL * ((*(_DWORD *)(*(_QWORD *)(v8 + 3176) + 4LL) >> 15) & 0x1FF)
                                          + 5)) );
  qword_E3BDDF8 = *(_QWORD *)(v10
                            + 8LL
                            * *(unsigned __int8 *)(*(_QWORD *)(v8 + 3184)
                                                 + 24LL * ((*(_DWORD *)(*(_QWORD *)(v8 + 3176) + 4LL) >> 15) & 0x1FF)
                                                 + 5));
  do
  {
    plt_sceKernelUsleep_8f670e0(1000);
    v11 = *(_QWORD *)(v8 + 3168);
  }
  while ( !*(_QWORD *)(v11
                     + 8LL
                     * *(unsigned __int8 *)(*(_QWORD *)(v8 + 3184)
                                          + 24LL * ((*(_DWORD *)(*(_QWORD *)(v8 + 3176) + 8LL) >> 15) & 0x1FF)
                                          + 5)) );
  qword_E3BDE00 = *(_QWORD *)(v11
                            + 8LL
                            * *(unsigned __int8 *)(*(_QWORD *)(v8 + 3184)
                                                 + 24LL * ((*(_DWORD *)(*(_QWORD *)(v8 + 3176) + 8LL) >> 15) & 0x1FF)
                                                 + 5));
  do
  {
    plt_sceKernelUsleep_8f670e0(1000);
    v12 = *(_QWORD *)(v8 + 3168);
  }
  while ( !*(_QWORD *)(v12
                     + 8LL
                     * *(unsigned __int8 *)(*(_QWORD *)(v8 + 3184)
                                          + 24LL * ((*(_DWORD *)(*(_QWORD *)(v8 + 3176) + 12LL) >> 15) & 0x1FF)
                                          + 5)) );
  qword_E3BDE08 = *(_QWORD *)(v12
                            + 8LL
                            * *(unsigned __int8 *)(*(_QWORD *)(v8 + 3184)
                                                 + 24LL * ((*(_DWORD *)(*(_QWORD *)(v8 + 3176) + 12LL) >> 15) & 0x1FF)
                                                 + 5));
  do
  {
    plt_sceKernelUsleep_8f670e0(1000);
    v13 = *(_QWORD *)(v8 + 3168);
  }
  while ( !*(_QWORD *)(v13
                     + 8LL
                     * *(unsigned __int8 *)(*(_QWORD *)(v8 + 3184)
                                          + 24LL * ((*(_DWORD *)(*(_QWORD *)(v8 + 3176) + 16LL) >> 15) & 0x1FF)
                                          + 5)) );
  qword_E3BDE10 = *(_QWORD *)(v13
                            + 8LL
                            * *(unsigned __int8 *)(*(_QWORD *)(v8 + 3184)
                                                 + 24LL * ((*(_DWORD *)(*(_QWORD *)(v8 + 3176) + 16LL) >> 15) & 0x1FF)
                                                 + 5));
  do
  {
    plt_sceKernelUsleep_8f670e0(1000);
    v14 = *(_QWORD *)(v8 + 3168);
  }
  while ( !*(_QWORD *)(v14
                     + 8LL
                     * *(unsigned __int8 *)(*(_QWORD *)(v8 + 3184)
                                          + 24LL * ((*(_DWORD *)(*(_QWORD *)(v8 + 3176) + 20LL) >> 15) & 0x1FF)
                                          + 5)) );
  qword_E3BDE18 = *(_QWORD *)(v14
                            + 8LL
                            * *(unsigned __int8 *)(*(_QWORD *)(v8 + 3184)
                                                 + 24LL * ((*(_DWORD *)(*(_QWORD *)(v8 + 3176) + 20LL) >> 15) & 0x1FF)
                                                 + 5));
  do
    plt_sceKernelUsleep_8f670e0(1000);
  while ( !*(_QWORD *)(*(_QWORD *)(v8 + 3168)
                     + 8LL
                     * *(unsigned __int8 *)(*(_QWORD *)(v8 + 3184)
                                          + 24LL * ((*(_DWORD *)(*(_QWORD *)(v8 + 3176) + 24LL) >> 15) & 0x1FF)
                                          + 5)) );
  qword_E3BDE20 = *(_QWORD *)(*(_QWORD *)(v8 + 3168)
                            + 8LL
                            * *(unsigned __int8 *)(*(_QWORD *)(v8 + 3184)
                                                 + 24LL * ((*(_DWORD *)(*(_QWORD *)(v8 + 3176) + 24LL) >> 15) & 0x1FF)
                                                 + 5));
  FormatEmbeddedEffectMemoryPath(v21, 64, &unk_AAFC0E0, 144517, &unk_9C57501);
  v15 = (_QWORD *)RequireRetailRegisteredShaderEffect(v21, 1);
  for ( i = 0; i != 125; ++i )
  {
    do
    {
      plt_sceKernelUsleep_8f670e0(1000);
      v17 = *(_QWORD *)(v15[396]
                      + 8LL
                      * *(unsigned __int8 *)(v15[398] + 24LL * ((*(_DWORD *)(v15[397] + 4 * i) >> 15) & 0x1FF) + 5));
    }
    while ( !v17 );
    g_copySubresourceTexturePrograms[i] = v17;
  }
  FormatEmbeddedEffectMemoryPath(v21, 64, &unk_AB1F570, 1164, &unk_9C57501);
  v18 = RequireRetailRegisteredShaderEffect(v21, 1);
  do
  {
    plt_sceKernelUsleep_8f670e0(1000);
    v19 = *(_QWORD *)(v18 + 3168);
  }
  while ( !*(_QWORD *)(v19
                     + 8LL
                     * *(unsigned __int8 *)(*(_QWORD *)(v18 + 3184)
                                          + 24LL * ((**(_DWORD **)(v18 + 3176) >> 15) & 0x1FF)
                                          + 5)) );
  qword_E3BE218 = *(_QWORD *)(v19
                            + 8LL
                            * *(unsigned __int8 *)(*(_QWORD *)(v18 + 3184)
                                                 + 24LL * ((**(_DWORD **)(v18 + 3176) >> 15) & 0x1FF)
                                                 + 5));
  result = *v2;
  if ( *v2 != v22 )
  {
    plt___stack_chk_fail_8f68a00(a1, a2);
    BUG();
  }
  return result;
}
