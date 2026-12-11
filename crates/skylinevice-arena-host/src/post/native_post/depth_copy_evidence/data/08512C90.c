// function 08512C90..08513E50 LoadEffectStageFamily5ComputeProgram
// comment: rmap r63: rmap[shader|verified] grcore.shader: family-5 (compute) stage loader, dedupe map E3840E8, vptr A295E90, registers materialised compute extension (RegisterClassedFxdbSemanticTable) and builds user-data layout 0850A5D0 (evidence: called from DeserializeFxdbEffect 0851E830 switch on family and LoadMountedEffectDatabase 08547EE0; parses ".shader_header"/".shader_text", hashes code (0135ACD0), dedupes in per-family map, sceAgcCreateShader into stage) | rmap[modules|verified] grcore.shader: reads .shader_header/.shader_text sections of a shader binary (evidence: string xrefs .shader_header,.shader_text) | rmap[agc-device|inferred] grcore.shader: per-stage fxdb shader object creation (.shader_header/.shader_text sections -> sceAgcCreateShader) (evidence: strings .shader_header/.shader_text; one sceAgcCreateShader call; callers DeserializeFxdbEffect(0851E830) and LoadMountedEffectDatabase(08547EE0); direct AGC caller: CreateShader:1; 2 callers; outer unique-caller top 085) | rmap[sweep-70|verified] grcore.shader: FXDB compute-stage reader; creates AGC shader and registers materialized compute extension (evidence: callers DeserializeFxdbEffect@0851E830, LoadMountedEffectDatabase@08547EE0; interior 085133A0 call_sceAgcCreateShader, 08513216 RegisterRetailMaterializedComputeExtension; string '.shader_text'; calls sceAgcCreateShader;) | rmap alt names: CreateFxdbStageShader_8512C90, MaterializeFxdbComputeShaderStage | r340 [renderer-decomp/names-queue.tsv] | FXDB family 5 compute stage; 08513393 loads CreateShader destination +0x100; user-data layout result at +0x108; prior semantic registration at 08513216. [rdecomp chunk26]
// callers:
//   0851EAE7 in DeserializeFxdbEffect (0851E830)
//   08548B97 in LoadMountedEffectDatabase (08547EE0)
// rmap r63: rmap[shader|verified] grcore.shader: family-5 (compute) stage loader, dedupe map E3840E8, vptr A295E90, registers materialised compute extension (RegisterClassedFxdbSemanticTable) and builds user-data layout 0850A5D0 (evidence: called from DeserializeFxdbEffect 0851E830 switch on family and LoadMountedEffectDatabase 08547EE0; parses ".shader_header"/".shader_text", hashes code (0135ACD0), dedupes in per-family map, sceAgcCreateShader into stage)
// rmap[modules|verified] grcore.shader: reads .shader_header/.shader_text sections of a shader binary (evidence: string xrefs .shader_header,.shader_text)
// rmap[agc-device|inferred] grcore.shader: per-stage fxdb shader object creation (.shader_header/.shader_text sections -> sceAgcCreateShader) (evidence: strings .shader_header/.shader_text; one sceAgcCreateShader call; callers DeserializeFxdbEffect(0851E830) and LoadMountedEffectDatabase(08547EE0); direct AGC caller: CreateShader:1; 2 callers; outer unique-caller top 085)
// rmap[sweep-70|verified] grcore.shader: FXDB compute-stage reader; creates AGC shader and registers materialized compute extension (evidence: callers DeserializeFxdbEffect@0851E830, LoadMountedEffectDatabase@08547EE0; interior 085133A0 call_sceAgcCreateShader, 08513216 RegisterRetailMaterializedComputeExtension; string '.shader_text'; calls sceAgcCreateShader;)
// rmap alt names: CreateFxdbStageShader_8512C90, MaterializeFxdbComputeShaderStage
// r340 [renderer-decomp/names-queue.tsv] | FXDB family 5 compute stage; 08513393 loads CreateShader destination +0x100; user-data layout result at +0x108; prior semantic registration at 08513216. [rdecomp chunk26]
_QWORD *__fastcall LoadEffectStageFamily5ComputeProgram(
        unsigned __int64 a1,
        __int64 a2,
        unsigned int a3,
        char a4,
        char a5,
        __m128 _XMM0,
        double a7,
        double a8,
        double a9,
        double a10,
        double a11,
        __m128 _XMM6)
{
  __int64 v15; // rsi
  __int64 v16; // rax
  __int64 v17; // r15
  unsigned __int64 v18; // rsi
  __int64 v19; // rdx
  __int64 v20; // r14
  _QWORD *v21; // rax
  char v25; // r14
  __int64 v26; // r15
  __int64 v27; // r12
  __int64 v28; // rax
  __int64 v29; // r14
  __int64 v30; // rax
  __int64 v31; // r13
  __int64 v32; // rcx
  unsigned __int64 v33; // r15
  unsigned __int64 v34; // rsi
  _QWORD *v35; // rdx
  bool v36; // r9
  __int64 v37; // r10
  _BYTE *v43; // r14
  char *v48; // rsi
  double v53; // xmm0_8
  __int64 v54; // r15
  __int64 v55; // rcx
  __int64 v56; // r13
  __int64 v57; // r12
  __int64 v58; // r14
  __int64 v59; // rsi
  __int64 v60; // r12
  _BYTE *v61; // r15
  __int64 v62; // r14
  __int64 v63; // rsi
  _BYTE *v64; // r12
  __int64 v65; // r13
  __int64 v66; // rax
  __int64 v67; // rdx
  __int64 v68; // r15
  double v69; // xmm0_8
  __int64 v70; // rdi
  __int64 v71; // rdi
  unsigned int v73; // r15d
  int v74; // eax
  unsigned int v77; // r15d
  __int64 v78; // rax
  __int64 v79; // r14
  unsigned int v80; // edx
  __int64 v81; // rcx
  unsigned __int64 *v82; // rcx
  int v83; // edx
  unsigned __int64 v84; // rcx
  __int64 v85; // rax
  _BYTE *v86; // rdi
  _QWORD *v91; // rsi
  __int64 v115; // rdi
  unsigned int v116; // edx
  unsigned __int64 v117; // r8
  unsigned __int64 i; // r9
  __int64 v119; // r10
  unsigned __int64 v120; // rax
  unsigned __int64 v122; // rcx
  unsigned __int16 *v123; // rax
  int v124; // ecx
  __int64 v125; // rcx
  int v126; // r9d
  __int64 v127; // r13
  __int64 v128; // r12
  __int64 v129; // r14
  __int64 v130; // r13
  __int64 v131; // r12
  __int64 v132; // r14
  __int64 v133; // r12
  __int64 v134; // r14
  __int64 v135; // r13
  __int64 v136; // r15
  unsigned __int64 v137; // rax
  unsigned __int64 v138; // rdx
  _DWORD *v139; // rax
  __int64 v140; // rbx
  __int64 v147; // rax
  __int64 v149; // [rsp+10h] [rbp-158h]
  __int64 v150; // [rsp+10h] [rbp-158h]
  __int64 v151; // [rsp+18h] [rbp-150h]
  __int64 v152; // [rsp+18h] [rbp-150h]
  __int64 v153; // [rsp+18h] [rbp-150h]
  __int64 v154; // [rsp+18h] [rbp-150h]
  unsigned int v155; // [rsp+20h] [rbp-148h]
  __int64 v156; // [rsp+20h] [rbp-148h]
  __int64 v157; // [rsp+20h] [rbp-148h]
  __int64 v159; // [rsp+38h] [rbp-130h]
  __int64 v160; // [rsp+40h] [rbp-128h]
  __int64 v161; // [rsp+40h] [rbp-128h]
  __int64 v162; // [rsp+40h] [rbp-128h]
  __int64 v164; // [rsp+40h] [rbp-128h]
  __int64 v165; // [rsp+40h] [rbp-128h]
  unsigned int v166; // [rsp+7Ch] [rbp-ECh] BYREF
  unsigned __int64 v167; // [rsp+80h] [rbp-E8h] BYREF
  unsigned int v168; // [rsp+8Ch] [rbp-DCh] BYREF
  char v169[8]; // [rsp+90h] [rbp-D8h] BYREF
  __int64 v170; // [rsp+98h] [rbp-D0h]
  char v171[72]; // [rsp+D8h] [rbp-90h] BYREF
  __int64 v172; // [rsp+120h] [rbp-48h]

  v172 = *(_QWORD *)slot___stack_chk_guard_a3e9fa8;
  v155 = a3;
  v15 = *(_QWORD *)(a1 + 24) + *(int *)(a1 + 32);
  v168 = 0;
  if ( a2 )
  {
    v16 = 0;
    v17 = a2 + v15;
    if ( !a4 )
      v16 = a2 + v15;
    v160 = v16;
    sub_1F41D20(a1);
    v167 = 0;
    if ( a5 )
      goto LABEL_5;
    if ( a4 )
    {
      v160 = 0;
      goto LABEL_24;
    }
    goto LABEL_23;
  }
  if ( a4 )
  {
    v18 = a3 + v15;
    if ( sub_1F41D20(a1) != v18 )
    {
LABEL_105:
      _RBX = nullptr;
reference___stack_chk_guard_851344e:
      v21 = (_QWORD *)slot___stack_chk_guard_a3e9fa8;
      goto LABEL_107;
    }
    v167 = 0;
    v160 = 0;
    if ( a5 )
      goto LABEL_5;
LABEL_24:
    _RSI = v169;
    __asm
    {
      vpxor   xmm0, xmm0, xmm0
      vmovdqu ymmword ptr [rsi+70h], ymm0
      vmovdqu ymmword ptr [rsi+60h], ymm0
      vmovdqu ymmword ptr [rsi+40h], ymm0
      vmovdqu ymmword ptr [rsi+20h], ymm0
      vmovdqu ymmword ptr [rsi], ymm0
    }
    v166 = 0;
    sub_1C9F9D0(a1, v169, 144);
    sub_1C9F9D0(a1, &v166, 4);
    v25 = a4;
    if ( a4 )
    {
      sub_1F41D20(a1);
      v26 = 0;
      goto LABEL_36;
    }
    if ( a2 )
    {
      v26 = a2 + *(_QWORD *)(a1 + 24) + *(int *)(a1 + 32);
      sub_1F41D20(a1);
      goto LABEL_34;
    }
    v27 = v166;
    _InterlockedIncrement(&AppAprStreamingSlabOutstandingReferences);
    if ( v166 )
    {
      v26 = (*(__int64 (__fastcall **)(__int64 *, _QWORD, __int64, double))qword_E3BD400)(
              &qword_E3BD400,
              v166,
              16,
              *(double *)&_XMM0);
      if ( v26 )
      {
LABEL_33:
        sub_1C9F9D0(a1, v26, v166);
        a2 = 0;
LABEL_34:
        if ( !a5 )
        {
          v28 = sub_11284E0(v169, 68, v167, *(double *)&_XMM0);
          v25 = a4;
          v167 = sub_11284E0(v171, 68, v28, *(double *)&_XMM0);
          v167 = sub_11284E0(v26, v166, v167, *(double *)&_XMM0);
        }
LABEL_36:
        v151 = v26;
        if ( a2 || (v170 & 0x300000000000000LL) != 0x200000000000000LL )
        {
          v31 = 0;
          goto LABEL_42;
        }
        sub_1C9F9D0(a1, &v168, 4);
        v25 = a4;
        if ( a4 )
        {
          v29 = *(_QWORD *)(a1 + 24) + *(int *)(a1 + 32);
          v18 = v29 + v168;
          v30 = sub_1F41D20(a1);
          _RBX = nullptr;
          v31 = 0;
          v32 = v29 + v168;
          v25 = a4;
          if ( v30 != v32 )
            goto reference___stack_chk_guard_851344e;
          goto LABEL_42;
        }
        _InterlockedIncrement(&AppAprStreamingSlabOutstandingReferences);
        v73 = v168 + 1;
        if ( v168 != -1 )
        {
          v31 = (*(__int64 (__fastcall **)(__int64 *, _QWORD, __int64, double))qword_E3BD400)(
                  &qword_E3BD400,
                  v73,
                  16,
                  *(double *)&_XMM0);
          if ( v31 )
            goto LABEL_114;
          if ( byte_E3BD418 == 1 )
          {
            PedSamplerStockReplayCall(&RenderConfigurationAllocatorDiagnosticLock);
            (*(void (__fastcall **)(__int64 *, _QWORD, __int64))(qword_E3BD400 + 48))(&qword_E3BD400, v73, 16);
            __asm { int     41h; (NOT a vector!) FIXED DISK PARAMS (XT,AT,XT2,XT286,PS except ESDI) }
            v25 = a4;
            *(double *)&_XMM0 = FrameEndDeferredMutationUnlock(&RenderConfigurationAllocatorDiagnosticLock);
          }
        }
        v31 = 0;
LABEL_114:
        v18 = v31;
        v74 = sub_1C9F9D0(a1, v31, v168);
        if ( v74 != v168 )
        {
          if ( v31 )
            _InterlockedDecrement(&AppAprStreamingSlabOutstandingReferences);
          goto LABEL_105;
        }
LABEL_42:
        v33 = v167;
        if ( !v167 || !(_DWORD)ShaderFamily5ComputeProgramHashMap )
          goto LABEL_50;
        a1 = (unsigned int)(ShaderFamily5ComputeProgramHashMap - 1);
        v34 = (unsigned int)a1
            & ((444984403
              * ((-313160499 * ((unsigned int)v167 ^ (v167 >> 33)))
               ^ ((unsigned int)((0xFF51AFD7ED558CCDLL * (v167 ^ (v167 >> 33))) >> 32) >> 1)))
             ^ ((unsigned int)((0xC4CEB9FE1A85EC53LL
                              * ((0xFF51AFD7ED558CCDLL * (v167 ^ (v167 >> 33)))
                               ^ ((0xFF51AFD7ED558CCDLL * (v167 ^ (v167 >> 33))) >> 33))) >> 32) >> 1));
        v35 = (_QWORD *)(*((_QWORD *)&ShaderFamily5ComputeProgramHashMap + 1) + 16 * v34);
        v36 = *v35 != 0;
        if ( *v35 && *v35 != v167 )
        {
          a1 = (unsigned int)a1;
          do
          {
            v34 = (unsigned int)a1
                & (unsigned int)((*((_QWORD *)&ShaderFamily5ComputeProgramHashMap + 1)
                                + 16LL
                                + 16 * v34
                                - *((_QWORD *)&ShaderFamily5ComputeProgramHashMap + 1)) >> 4);
            v37 = *(_QWORD *)(*((_QWORD *)&ShaderFamily5ComputeProgramHashMap + 1) + 16 * v34);
            v36 = v37 != 0;
          }
          while ( v37 != v167 && v37 != 0 );
          v35 = (_QWORD *)(*((_QWORD *)&ShaderFamily5ComputeProgramHashMap + 1) + 16 * v34);
        }
        if ( !v36 )
          goto LABEL_50;
        v138 = ((unsigned __int64)v35 - *((_QWORD *)&ShaderFamily5ComputeProgramHashMap + 1)) >> 4;
        if ( (_DWORD)ShaderFamily5ComputeProgramHashMap == (_DWORD)v138 )
          goto LABEL_50;
        v25 = a4;
        while ( 1 )
        {
          v18 = 16LL * (unsigned int)v138;
          if ( *(_QWORD *)(*((_QWORD *)&ShaderFamily5ComputeProgramHashMap + 1) + v18) )
            break;
          LODWORD(v138) = v138 + 1;
          if ( (_DWORD)ShaderFamily5ComputeProgramHashMap == (_DWORD)v138 )
            goto LABEL_50;
        }
        v25 = a4;
        if ( (_DWORD)v138 != (_DWORD)ShaderFamily5ComputeProgramHashMap )
        {
          if ( !a4 )
          {
            v139 = (_DWORD *)(*((_QWORD *)&ShaderFamily5ComputeProgramHashMap + 1) + v18 + 8);
            v140 = EffectRegistryRelativeBase;
            __asm { vpbroadcastd xmm1, cs:dword_9C7C770 }
            __asm { vpinsrd xmm1, xmm1, dword ptr [rsp+168h+var_148], 1 }
            v19 = EffectRegistryRelativeBase + (unsigned int)*v139;
            if ( !*v139 )
              v19 = (unsigned int)*v139;
            ++*(_DWORD *)(v19 + 36);
            __asm
            {
              vmovq   xmm0, cs:qword_E384078
              vpaddd  xmm0, xmm0, xmm1
              vmovq   cs:qword_E384078, xmm0
              vmovq   xmm0, cs:ShaderAllFamiliesLoadStats; rmap r63: rmap[shader|verified] grcore.shader: aggregate load counters (evidence: written by all six loaders)
              vpaddd  xmm0, xmm0, xmm1
              vmovq   cs:ShaderAllFamiliesLoadStats, xmm0; rmap r63: rmap[shader|verified] grcore.shader: aggregate load counters (evidence: written by all six loaders)
            }
            if ( !a2 )
            {
              if ( v151 )
                _InterlockedDecrement(&AppAprStreamingSlabOutstandingReferences);
              if ( v160 )
                _InterlockedDecrement(&AppAprStreamingSlabOutstandingReferences);
            }
            v147 = (unsigned int)*v139;
            _RBX = (_QWORD *)(v147 + v140);
            if ( !v147 )
              _RBX = nullptr;
            goto reference___stack_chk_guard_851344e;
          }
        }
        else
        {
LABEL_50:
          if ( !v25 )
          {
            __asm
            {
              vpbroadcastd xmm1, cs:dword_9C7C770
              vmovq   xmm0, cs:qword_E384080
              vpinsrd xmm1, xmm1, dword ptr [rsp+168h+var_148], 1
              vpaddd  xmm0, xmm0, xmm1
              vmovq   cs:qword_E384080, xmm0
              vmovq   xmm0, cs:qword_E384098
              vpaddd  xmm0, xmm0, xmm1
              vmovq   cs:qword_E384098, xmm0
            }
          }
        }
        if ( !*(_BYTE *)(__readfsqword(0) - 2768) )
        {
          v137 = __readfsqword(0);
          *(_BYTE *)(v137 - 2768) = 1;
          *(_DWORD *)(v137 - 2960) = 0;
        }
        v43 = *(_BYTE **)(__readfsqword(0) - 320);
        if ( !v43 )
        {
          v43 = (_BYTE *)RendererTailFallbackAllocator[0];
          *(_QWORD *)(__readfsqword(0) - 320) = RendererTailFallbackAllocator[0];
        }
        _RAX = (_QWORD *)(**(__int64 (__fastcall ***)(_BYTE *, __int64, __int64, double))v43)(
                           v43,
                           312,
                           16,
                           *(double *)&_XMM0);
        if ( _RAX )
        {
          _RBX = _RAX;
          __asm
          {
            vpxor   xmm0, xmm0, xmm0
            vmovdqu ymmword ptr [rax+0A0h], ymm0
            vmovdqu ymmword ptr [rax+90h], ymm0
            vmovdqu ymmword ptr [rax+70h], ymm0
            vmovdqu ymmword ptr [rax+50h], ymm0
            vmovdqu ymmword ptr [rax+30h], ymm0
          }
          *_RAX = &ComputeShaderStageProgramVtable;
          __asm { vmovdqu ymmword ptr [rbx+110h], ymm0 }
        }
        else
        {
          if ( v43[24] == 1 )
          {
            PedSamplerStockReplayCall(&RenderConfigurationAllocatorDiagnosticLock);
            (*(void (__fastcall **)(_BYTE *, __int64, __int64))(*(_QWORD *)v43 + 48LL))(v43, 312, 16);
            __asm { int     41h; (NOT a vector!) FIXED DISK PARAMS (XT,AT,XT2,XT286,PS except ESDI) }
            FrameEndDeferredMutationUnlock(&RenderConfigurationAllocatorDiagnosticLock);
          }
          _RBX = nullptr;
        }
        __asm { vmovd   xmm1, dword ptr [rsp+168h+var_148] }
        _EAX = 1;
        v48 = v169;
        __asm { vmovd   xmm0, eax }
        _RBX[1] = v160;
        _RBX[3] = v33;
        _RBX[2] = v31;
        __asm
        {
          vmovss  xmm2, [rsp+168h+var_DC]
          vpunpckldq xmm0, xmm1, xmm0
          vinsertps xmm0, xmm0, xmm2, 34h ; '4'
          vmovups xmmword ptr [rbx+20h], xmm0
        }
        *((_BYTE *)_RBX + 200) = a2 == 0;
        *((_BYTE *)_RBX + 201) = a2 == 0;
        v53 = plt_memcpy_8f67840(_RBX + 6, v169, 144);
        _RBX[24] = v151;
        if ( a4 )
          goto LABEL_91;
        if ( v151 || (ParseShaderBinaryMetadataReflection(5, v160, _RBX + 6, _RBX + 24, v53), _RBX[24]) )
          RegisterClassedFxdbSemanticTable(v53);
        v54 = _RBX[1];
        if ( !v54
          || *(_BYTE *)v54 != 127
          || *(_BYTE *)(v54 + 1) != 69
          || *(_BYTE *)(v54 + 2) != 76
          || *(_BYTE *)(v54 + 3) != 70 )
        {
          v59 = *(unsigned int *)(v54 + 8);
          v60 = *(unsigned int *)(v54 + 12);
          v149 = v54 + 16;
          v157 = v54 + v59 + 16;
          goto LABEL_76;
        }
        v55 = *(unsigned __int16 *)(v54 + 62);
        if ( *(_WORD *)(v54 + 62) )
        {
          v56 = *(unsigned __int16 *)(v54 + 60);
          v159 = *(unsigned __int16 *)(v54 + 62);
          if ( !*(_WORD *)(v54 + 60) )
          {
            v149 = 0;
LABEL_180:
            v127 = *(unsigned __int16 *)(v54 + 60);
            if ( !*(_WORD *)(v54 + 60) )
            {
              v157 = 0;
              goto LABEL_188;
            }
            v157 = 0;
            v128 = 0;
            v152 = *(unsigned __int16 *)(v54 + 58);
            v164 = v54 + *(_QWORD *)(v54 + 40);
            v129 = v54 + *(_QWORD *)(v164 + v55 * v152 + 24);
            while ( (unsigned int)plt_strcmp_8f66560(v129 + *(unsigned int *)(v164 + v128), ".shader_text", v53) )
            {
              v128 += v152;
              if ( !--v127 )
                goto LABEL_187;
            }
            v157 = v54 + *(_QWORD *)(v164 + v128 + 24);
LABEL_187:
            v55 = v159;
            if ( v159 )
            {
LABEL_188:
              v130 = *(unsigned __int16 *)(v54 + 60);
              if ( *(_WORD *)(v54 + 60) )
              {
                v131 = 0;
                v153 = *(unsigned __int16 *)(v54 + 58);
                v165 = v54 + *(_QWORD *)(v54 + 40);
                v132 = v54 + *(_QWORD *)(v165 + v55 * v153 + 24);
                while ( (unsigned int)plt_strcmp_8f66560(v132 + *(unsigned int *)(v165 + v131), ".shader_header", v53) )
                {
                  v131 += v153;
                  if ( !--v130 )
                  {
                    v59 = 0;
                    goto LABEL_198;
                  }
                }
                v59 = *(_QWORD *)(v165 + v131 + 32);
LABEL_198:
                v55 = v159;
                if ( !v159 )
                  goto LABEL_203;
              }
              else
              {
                v59 = 0;
              }
              v133 = *(unsigned __int16 *)(v54 + 60);
              if ( *(_WORD *)(v54 + 60) )
              {
                v134 = 0;
                v154 = *(unsigned __int16 *)(v54 + 58);
                v135 = v54 + *(_QWORD *)(v54 + 40);
                v136 = *(_QWORD *)(v135 + v154 * v55 + 24) + v54;
                while ( (unsigned int)plt_strcmp_8f66560(v136 + *(unsigned int *)(v135 + v134), ".shader_text", v53) )
                {
                  v134 += v154;
                  if ( !--v133 )
                    goto LABEL_203;
                }
                v60 = *(_QWORD *)(v135 + v134 + 32);
LABEL_76:
                v162 = v59;
                if ( v59 )
                {
                  v61 = *(_BYTE **)RenderConfigurationBucketAllocator.m256_f32;
                  v62 = (***(__int64 (__fastcall ****)(_QWORD, __int64, __int64))RenderConfigurationBucketAllocator.m256_f32)(
                          *(_QWORD *)RenderConfigurationBucketAllocator.m256_f32,
                          v59,
                          8);
                  if ( v62 )
                  {
LABEL_81:
                    v63 = v60;
                    if ( !v60 )
                    {
                      v67 = v162;
                      v68 = 0;
                      v65 = 0;
                      goto LABEL_87;
                    }
                    v64 = *(_BYTE **)&RenderConfigurationBucketAllocator.m256_f32[4];
                    v65 = v63;
                    v66 = (***(__int64 (__fastcall ****)(_QWORD, __int64, __int64))&RenderConfigurationBucketAllocator.m256_f32[4])(
                            *(_QWORD *)&RenderConfigurationBucketAllocator.m256_f32[4],
                            v63,
                            256);
                    if ( v66 )
                    {
                      v67 = v162;
                      v68 = v66;
LABEL_87:
                      plt_memcpy_8f67840(v62, v149, v67);
                      v48 = (char *)v157;
                      v69 = plt_memcpy_8f67840(v68, v157, v65);
                      if ( v62 )
                      {
                        if ( v68 )
                        {
                          if ( !(_BYTE)v68 )
                          {
                            v48 = (char *)v62;
                            if ( !(unsigned int)plt_sceAgcCreateShader_8f68ee0(_RBX + 32, v62, v68, v69) )
                            {
                              _RBX[33] = BuildStageUserDataLayout(_RBX[24], _RBX[32]);
                              if ( *((_BYTE *)_RBX + 200) == 1 )
                              {
                                if ( _RBX[1] )
                                  _InterlockedDecrement(&AppAprStreamingSlabOutstandingReferences);
                                _RBX[1] = 0;
                                if ( _RBX[2] && *((_DWORD *)_RBX + 11) )
                                {
                                  _InterlockedDecrement(&AppAprStreamingSlabOutstandingReferences);
                                  _RBX[2] = 0;
                                }
                              }
                              __asm
                              {
                                vpbroadcastq xmm5, cs:qword_9C95028
                                vpbroadcastq ymm7, cs:qword_9C95028
                              }
                              v77 = ShaderFamily5ComputeProgramHashMap;
                              v78 = *((_QWORD *)&ShaderFamily5ComputeProgramHashMap + 1);
                              while ( 1 )
                              {
                                v79 = v78;
                                if ( v77 )
                                  break;
LABEL_131:
                                v84 = __readfsqword(0);
                                v85 = 2 * v77;
                                if ( (unsigned int)v85 < 0x21 )
                                  v85 = 32;
                                v150 = v85;
                                if ( !*(_BYTE *)(v84 - 2768) )
                                {
                                  v120 = __readfsqword(0);
                                  *(_BYTE *)(v120 - 2768) = 1;
                                  *(_DWORD *)(v120 - 2960) = 0;
                                }
                                __asm
                                {
                                  vmovdqa [rsp+168h+var_128], ymm7
                                  vmovdqa xmmword ptr [rsp+168h+var_148], xmm5
                                }
                                v86 = *(_BYTE **)(__readfsqword(0) - 320);
                                if ( !v86 )
                                {
                                  v86 = (_BYTE *)RendererTailFallbackAllocator[0];
                                  *(_QWORD *)(__readfsqword(0) - 320) = RendererTailFallbackAllocator[0];
                                }
                                v78 = (**(__int64 (__fastcall ***)(_BYTE *, __int64, __int64, unsigned __int64, __int64))v86)(
                                        v86,
                                        16 * v150,
                                        8,
                                        v84,
                                        32);
                                __asm
                                {
                                  vpmovsxbq ymm4, cs:dword_9C7CBB4
                                  vmovdqa xmm5, xmmword ptr [rsp+168h+var_148]
                                  vmovdqa ymm7, [rsp+168h+var_128]
                                  vpcmpeqd xmm6, xmm6, xmm6
                                }
                                if ( !v78 )
                                {
                                  if ( v86[24] == 1 )
                                  {
                                    PedSamplerStockReplayCall(&RenderConfigurationAllocatorDiagnosticLock);
                                    (*(void (__fastcall **)(_BYTE *, __int64, __int64))(*(_QWORD *)v86 + 48LL))(
                                      v86,
                                      16 * v150,
                                      8);
                                    __asm { int     41h; (NOT a vector!) FIXED DISK PARAMS (XT,AT,XT2,XT286,PS except ESDI) }
                                    FrameEndDeferredMutationUnlock(&RenderConfigurationAllocatorDiagnosticLock);
                                    __asm
                                    {
                                      vmovdqa ymm7, [rsp+168h+var_128]
                                      vmovdqa xmm5, xmmword ptr [rsp+168h+var_148]
                                      vpmovsxbq ymm4, cs:dword_9C7CBB4
                                      vpcmpeqd xmm6, xmm6, xmm6
                                    }
                                  }
                                  v78 = 0;
                                }
                                *((_QWORD *)&ShaderFamily5ComputeProgramHashMap + 1) = v78;
                                _RDI = 0;
                                LODWORD(ShaderFamily5ComputeProgramHashMap) = v150;
                                _RSI = v150 - 1;
                                __asm { vmovq   xmm0, rsi }
                                v91 = (_QWORD *)(v78 + 48);
                                __asm
                                {
                                  vpbroadcastq ymm1, xmm0
                                  vpxor   xmm0, xmm1, xmm5
                                  vpxor   ymm1, ymm1, ymm7
                                }
                                do
                                {
                                  __asm
                                  {
                                    vmovq   xmm2, rdi
                                    vpbroadcastq ymm2, xmm2
                                    vpxor   xmm3, xmm2, xmm5
                                    vpcmpgtq xmm3, xmm3, xmm0
                                    vmovd   r8d, xmm3
                                  }
                                  if ( (_R8D & 1) == 0 )
                                    *(v91 - 6) = 0;
                                  __asm
                                  {
                                    vpor    ymm2, ymm2, ymm4
                                    vpxor   xmm3, xmm2, xmm5
                                    vpcmpgtq xmm3, xmm3, xmm0
                                    vpshufd xmm3, xmm3, 0AAh
                                    vpxor   xmm3, xmm3, xmm6
                                    vpextrb r8d, xmm3, 4
                                  }
                                  if ( (_R8D & 1) != 0 )
                                    *(v91 - 4) = 0;
                                  __asm
                                  {
                                    vpxor   ymm2, ymm2, ymm7
                                    vpcmpgtq ymm2, ymm2, ymm1
                                    vextracti128 xmm2, ymm2, 1
                                    vpbroadcastq xmm3, xmm2
                                    vpxor   xmm3, xmm3, xmm6
                                    vpextrb r8d, xmm3, 8
                                  }
                                  if ( (_R8D & 1) != 0 )
                                    *(v91 - 2) = 0;
                                  __asm
                                  {
                                    vpshufd xmm2, xmm2, 0AAh
                                    vpxor   xmm2, xmm2, xmm6
                                    vpextrb r8d, xmm2, 0Ch
                                  }
                                  if ( (_R8D & 1) != 0 )
                                    *v91 = 0;
                                  _RDI += 4;
                                  v91 += 8;
                                }
                                while ( ((v150 + 3) & 0xFFFFFFFFFFFFFFFCLL) != _RDI );
                                if ( v77 )
                                {
                                  v91 = (_QWORD *)(v78 + 16);
                                  v115 = v79;
                                  v116 = v150 - 1;
                                  do
                                  {
                                    v117 = *(_QWORD *)v115;
                                    if ( *(_QWORD *)v115 )
                                    {
                                      for ( i = ((444984403
                                                * ((-313160499 * ((unsigned int)v117 ^ (v117 >> 33)))
                                                 ^ ((unsigned int)((0xFF51AFD7ED558CCDLL * (v117 ^ (v117 >> 33))) >> 32) >> 1)))
                                               ^ ((unsigned int)((0xC4CEB9FE1A85EC53LL
                                                                * ((0xFF51AFD7ED558CCDLL * (v117 ^ (v117 >> 33)))
                                                                 ^ ((0xFF51AFD7ED558CCDLL * (v117 ^ (v117 >> 33))) >> 33))) >> 32) >> 1))
                                              & v116;
                                            *(_QWORD *)(v78 + 16 * i);
                                            i = v116 & (unsigned int)((16 * i + 16) >> 4) )
                                      {
                                        ;
                                      }
                                      v119 = v78 + 16 * i;
                                      *(_QWORD *)v119 = v117;
                                      *(_DWORD *)(v119 + 8) = *(_DWORD *)(v115 + 8);
                                      *(_QWORD *)v115 = 0;
                                    }
                                    v115 += 16;
                                  }
                                  while ( v115 != v79 + 16LL * v77 );
                                }
                                v77 = v150;
                                if ( v79 )
                                {
                                  RetailTlsAllocatorFree(v79, v91);
                                  __asm
                                  {
                                    vmovdqa ymm7, [rsp+168h+var_128]
                                    vmovdqa xmm5, xmmword ptr [rsp+168h+var_148]
                                  }
                                  v77 = ShaderFamily5ComputeProgramHashMap;
                                  v78 = *((_QWORD *)&ShaderFamily5ComputeProgramHashMap + 1);
                                }
                              }
                              v18 = v77 - 1;
                              v80 = v18
                                  & ((444984403
                                    * ((-313160499 * (v167 ^ (v167 >> 33)))
                                     ^ ((unsigned int)((0xFF51AFD7ED558CCDLL * (v167 ^ (v167 >> 33))) >> 32) >> 1)))
                                   ^ ((unsigned int)((0xC4CEB9FE1A85EC53LL
                                                    * ((0xFF51AFD7ED558CCDLL * (v167 ^ (v167 >> 33)))
                                                     ^ ((0xFF51AFD7ED558CCDLL * (v167 ^ (v167 >> 33))) >> 33))) >> 32) >> 1));
                              v81 = 16LL * v80;
                              a1 = *(_QWORD *)(v78 + v81);
                              if ( a1 == v167 )
                                goto LABEL_209;
                              v82 = (unsigned __int64 *)(v78 + v81);
                              v18 = (unsigned int)v18;
                              while ( a1 )
                              {
                                v80 = v18 & (((unsigned __int64)v82 - v78 + 16) >> 4);
                                v82 = (unsigned __int64 *)(v78 + 16LL * v80);
                                a1 = *v82;
                                if ( *v82 == v167 )
                                {
LABEL_209:
                                  while ( v77 != v80 )
                                  {
                                    if ( *(_QWORD *)(v78 + 16LL * v80) )
                                    {
                                      v77 = v80;
                                      goto LABEL_166;
                                    }
                                    ++v80;
                                  }
                                  goto LABEL_166;
                                }
                              }
                              v83 = DWORD1(ShaderFamily5ComputeProgramHashMap);
                              v18 = 75 * v77 / 0x64uLL;
                              if ( DWORD1(ShaderFamily5ComputeProgramHashMap) == (_DWORD)v18 )
                                goto LABEL_131;
                              *v82 = v167;
                              v122 = ((unsigned __int64)v82 - v78) >> 4;
                              DWORD1(ShaderFamily5ComputeProgramHashMap) = v83 + 1;
                              while ( v77 != (_DWORD)v122 )
                              {
                                if ( *(_QWORD *)(v78 + 16LL * (unsigned int)v122) )
                                {
                                  v77 = v122;
                                  break;
                                }
                                LODWORD(v122) = v122 + 1;
                              }
LABEL_166:
                              v19 = (unsigned int)((_DWORD)_RBX - EffectRegistryRelativeBase);
                              *(_DWORD *)(v78 + 16LL * v77 + 8) = v19;
                              v123 = (unsigned __int16 *)_RBX[24];
                              if ( v123 )
                              {
                                v124 = v123[3];
                                dword_E38408C += v124;
                                dword_E3840A4 += v124;
                                if ( *v123 )
                                {
                                  v18 = 516;
                                  v19 = 0;
                                  v125 = 24LL * (unsigned int)*v123;
                                  while ( 2 )
                                  {
                                    switch ( (*((unsigned __int8 *)v123 + v19 + 8) >> 4) & 3 )
                                    {
                                      case 0:
                                        v126 = 1;
                                        goto LABEL_173;
                                      case 1:
                                        v126 = 16;
                                        goto LABEL_173;
                                      case 2:
                                        goto LABEL_174;
                                      case 3:
                                        v126 = 4096;
LABEL_173:
                                        *((_DWORD *)_RBX + 10) |= v126 << (*((_BYTE *)v123 + v19 + 13) >> 6);
LABEL_174:
                                        v19 += 24;
                                        if ( v125 == v19 )
                                          goto reference___stack_chk_guard_851344e;
                                        continue;
                                    }
                                  }
                                }
                              }
                              goto reference___stack_chk_guard_851344e;
                            }
                          }
                        }
                      }
LABEL_91:
                      *_RBX = &ComputeShaderStageProgramVtable;
                      *((_DWORD *)_RBX + 73) = 0;
                      v70 = _RBX[37];
                      if ( v70 )
                        RetailTlsAllocatorFree(v70, v48);
                      *((_DWORD *)_RBX + 72) = 0;
                      _RBX[37] = 0;
                      *((_DWORD *)_RBX + 69) = 0;
                      v71 = _RBX[35];
                      if ( v71 )
                        RetailTlsAllocatorFree(v71, v48);
                      if ( *((_BYTE *)_RBX + 200) == 1 )
                      {
                        if ( _RBX[1] )
                          _InterlockedDecrement(&AppAprStreamingSlabOutstandingReferences);
                        if ( _RBX[2] && *((_DWORD *)_RBX + 11) )
                          _InterlockedDecrement(&AppAprStreamingSlabOutstandingReferences);
                      }
                      if ( *((_BYTE *)_RBX + 201) == 1 && _RBX[24] )
                        _InterlockedDecrement(&AppAprStreamingSlabOutstandingReferences);
                      v18 = 312;
                      a1 = (unsigned __int64)_RBX;
                      RetailTlsAllocatorFree(_RBX, 312);
                      goto LABEL_105;
                    }
                    v67 = v162;
                    if ( v64[24] == 1 )
                    {
                      PedSamplerStockReplayCall(&RenderConfigurationAllocatorDiagnosticLock);
                      (*(void (__fastcall **)(_BYTE *, __int64, __int64))(*(_QWORD *)v64 + 48LL))(v64, v63, 256);
                      __asm { int     41h; (NOT a vector!) FIXED DISK PARAMS (XT,AT,XT2,XT286,PS except ESDI) }
                      FrameEndDeferredMutationUnlock(&RenderConfigurationAllocatorDiagnosticLock);
                      v67 = v162;
                    }
LABEL_86:
                    v68 = 0;
                    goto LABEL_87;
                  }
                  if ( v61[24] == 1 )
                  {
                    PedSamplerStockReplayCall(&RenderConfigurationAllocatorDiagnosticLock);
                    (*(void (__fastcall **)(_BYTE *, __int64, __int64))(*(_QWORD *)v61 + 48LL))(v61, v59, 8);
                    __asm { int     41h; (NOT a vector!) FIXED DISK PARAMS (XT,AT,XT2,XT286,PS except ESDI) }
                    FrameEndDeferredMutationUnlock(&RenderConfigurationAllocatorDiagnosticLock);
                  }
                }
                v62 = 0;
                goto LABEL_81;
              }
LABEL_203:
              v60 = 0;
              goto LABEL_76;
            }
            v62 = 0;
            v67 = 0;
LABEL_195:
            v65 = 0;
            goto LABEL_86;
          }
          v149 = 0;
          v57 = 0;
          v161 = *(unsigned __int16 *)(v54 + 58);
          v156 = v54 + *(_QWORD *)(v54 + 40);
          v58 = v54 + *(_QWORD *)(v156 + v55 * v161 + 24);
          while ( (unsigned int)plt_strcmp_8f66560(v58 + *(unsigned int *)(v156 + v57), ".shader_header", v53) )
          {
            v57 += v161;
            if ( !--v56 )
              goto LABEL_179;
          }
          v149 = v54 + *(_QWORD *)(v156 + v57 + 24);
LABEL_179:
          v55 = v159;
          if ( v159 )
            goto LABEL_180;
          v62 = 0;
          v67 = 0;
        }
        else
        {
          v62 = 0;
          v67 = 0;
          v149 = 0;
        }
        v157 = 0;
        goto LABEL_195;
      }
      if ( byte_E3BD418 == 1 )
      {
        PedSamplerStockReplayCall(&RenderConfigurationAllocatorDiagnosticLock);
        (*(void (__fastcall **)(__int64 *, __int64, __int64))(qword_E3BD400 + 48))(&qword_E3BD400, v27, 16);
        __asm { int     41h; (NOT a vector!) FIXED DISK PARAMS (XT,AT,XT2,XT286,PS except ESDI) }
        v25 = a4;
        *(double *)&_XMM0 = FrameEndDeferredMutationUnlock(&RenderConfigurationAllocatorDiagnosticLock);
      }
    }
    v26 = 0;
    goto LABEL_33;
  }
  _InterlockedIncrement(&AppAprStreamingSlabOutstandingReferences);
  v20 = a3 + 1;
  if ( a3 != -1 )
  {
    v17 = (*(__int64 (__fastcall **)(__int64 *, __int64, __int64))qword_E3BD400)(&qword_E3BD400, v20, 16);
    if ( v17 )
      goto LABEL_17;
    if ( byte_E3BD418 == 1 )
    {
      PedSamplerStockReplayCall(&RenderConfigurationAllocatorDiagnosticLock);
      (*(void (__fastcall **)(__int64 *, __int64, __int64))(qword_E3BD400 + 48))(&qword_E3BD400, v20, 16);
      __asm { int     41h; (NOT a vector!) FIXED DISK PARAMS (XT,AT,XT2,XT286,PS except ESDI) }
      *(double *)_XMM0.m128_u64 = FrameEndDeferredMutationUnlock(&RenderConfigurationAllocatorDiagnosticLock);
    }
  }
  v17 = 0;
LABEL_17:
  v18 = v17;
  if ( (unsigned int)sub_1C9F9D0(a1, v17, v155) == v155 )
  {
    v167 = 0;
    if ( a5 )
    {
      v160 = v17;
LABEL_5:
      sub_1C9F9D0(a1, &v167, 8);
      goto LABEL_24;
    }
LABEL_23:
    v167 = sub_135ACD0(v17);
    v160 = v17;
    goto LABEL_24;
  }
  v21 = (_QWORD *)slot___stack_chk_guard_a3e9fa8;
  if ( v17 )
    _InterlockedDecrement(&AppAprStreamingSlabOutstandingReferences);
  _RBX = nullptr;
LABEL_107:
  if ( *v21 != v172 )
  {
    plt___stack_chk_fail_8f68a00(a1, v18, v19);
    BUG();
  }
  return _RBX;
}
