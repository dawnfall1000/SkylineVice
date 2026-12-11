// function 01BCC4E0..01BCDEE3 ConfigureRetailTextureBackingAndLayout
// comment: rmap r63: rmap[texture|verified] grcore.texture: derives tile mode, dimension, sample mode (09E8DEB8), AGC format (09E8DF00) and layout words for a backing; computes mip/plane offsets (evidence: callers 00AC3900, 01BC7E10, 01BCBCD0, 03004DA0, 08530C20 PlanAndMapTransientRendererResources) | rmap[gpu-memory|verified] grcore.texture: Publish backing address when transient texture placement has mapped it. (evidence: 085311BE calls with assigned backing memory after the page-mapping loop.) | rmap[sweep-18|verified] grcore.texture: existing name kept (evidence: existing name ConfigureRetailTextureBackingAndLayout; calls 00219770 BuildRetailTextureFormatAndTileDescription; called by 01BC7E10 CreateColorTargetBacking) | r340 [renderer-decomp/names-queue.tsv] | CPU layout: tile mode/format/offsets [rdecomp top-resources]
// callers:
//   00AC41E4 in PlaceRetailResourceTexture (00AC3900)
//   01BC818F in CreateColorTargetBacking (01BC7E10)
//   01BCC043 in CreateRetailTextureBacking (01BCBCD0)
//   0300625E in CreateRetailStreamingTextureBacking (03004DA0)
//   085311BE in PlanAndMapTransientRendererResources (08530C20)
// rmap r63: rmap[texture|verified] grcore.texture: derives tile mode, dimension, sample mode (09E8DEB8), AGC format (09E8DF00) and layout words for a backing; computes mip/plane offsets (evidence: callers 00AC3900, 01BC7E10, 01BCBCD0, 03004DA0, 08530C20 PlanAndMapTransientRendererResources)
// rmap[gpu-memory|verified] grcore.texture: Publish backing address when transient texture placement has mapped it. (evidence: 085311BE calls with assigned backing memory after the page-mapping loop.)
// rmap[sweep-18|verified] grcore.texture: existing name kept (evidence: existing name ConfigureRetailTextureBackingAndLayout; calls 00219770 BuildRetailTextureFormatAndTileDescription; called by 01BC7E10 CreateColorTargetBacking)
// r340 [renderer-decomp/names-queue.tsv] | CPU layout: tile mode/format/offsets [rdecomp top-resources]
char __fastcall ConfigureRetailTextureBackingAndLayout(__int64 *_RDI, _QWORD *a2, __m128 _XMM0)
{
  int v4; // r12d
  unsigned int v5; // r14d
  unsigned int v6; // r15d
  int v7; // edx
  unsigned __int8 v8; // r8
  unsigned __int16 v9; // cx
  char v10; // r11
  unsigned __int8 v11; // r9
  unsigned int v12; // eax
  unsigned __int8 v13; // r10
  int v14; // ecx
  unsigned int v15; // r13d
  unsigned int v16; // r11d
  unsigned int v17; // ebx
  __int64 v18; // r9
  unsigned int v19; // r10d
  unsigned __int64 v29; // r12
  __int64 v30; // rax
  __int64 *v33; // r14
  __int64 v34; // rax
  char result; // al
  bool v36; // cf
  char v37; // dl
  unsigned int v38; // ecx
  char v43; // al
  char v44; // r12
  __int64 v47; // rdx
  unsigned int v48; // edx
  unsigned int v50; // edx
  void *v51; // rcx
  unsigned __int64 v52; // rbx
  unsigned int v53; // r15d
  unsigned __int64 v54; // rax
  unsigned __int64 v55; // rdx
  unsigned int v56; // ebx
  unsigned int v57; // ebx
  unsigned __int64 v58; // rax
  unsigned __int64 v59; // rdx
  unsigned int v60; // esi
  void *v61; // rax
  char *v65; // rcx
  __int64 v66; // r12
  unsigned int v70; // edx
  char v71; // al
  unsigned __int64 v72; // r10
  char *v73; // r11
  unsigned __int64 v74; // rbx
  __int64 v75; // rcx
  unsigned int v76; // r8d
  unsigned int v77; // edi
  int v78; // edx
  unsigned int v79; // edi
  __int64 v80; // rdx
  int v81; // eax
  unsigned int v82; // edi
  __int64 v83; // rdi
  __int64 v84; // rdi
  __int64 v85; // rcx
  unsigned __int64 v86; // rax
  __int64 v87; // r11
  unsigned __int64 v88; // r14
  unsigned int v89; // r8d
  int v90; // eax
  unsigned int v91; // edi
  unsigned int v92; // edx
  unsigned int v93; // eax
  unsigned int v94; // edx
  unsigned int v95; // edx
  __int64 v96; // rdx
  unsigned int v97; // eax
  unsigned int v98; // eax
  __int64 v99; // rax
  __int64 v100; // rax
  __int16 v101; // dx
  bool v102; // cl
  char *v103; // rdx
  char *v104; // rdi
  bool v105; // dl
  unsigned int v106; // esi
  unsigned int v107; // ecx
  __int64 *v108; // rcx
  __int64 v109; // rsi
  char v110; // di
  __int64 v111; // rdx
  char *v112; // rdi
  char *v113; // r9
  char *v114; // r10
  unsigned __int64 v115; // r12
  unsigned int v116; // ecx
  unsigned int v117; // ebx
  unsigned int v118; // r11d
  unsigned int v119; // r8d
  unsigned int v120; // eax
  unsigned int v121; // edi
  int v122; // edx
  __int64 v123; // rbx
  __int64 v124; // r11
  __int64 v125; // rax
  unsigned __int64 v126; // rax
  __int64 v127; // rdx
  __int64 v128; // r8
  unsigned int *v129; // r9
  unsigned int v130; // esi
  unsigned int v131; // eax
  unsigned int v132; // ecx
  __int64 v133; // rdx
  char *v134; // rsi
  char *v135; // rcx
  char v136; // al
  unsigned __int64 v137; // r13
  __int64 v138; // r12
  __int64 *v139; // r15
  __int64 v140; // r13
  __int64 v141; // r12
  __int64 v142; // r9
  int v144; // eax
  int v148; // edx
  int v149; // ecx
  int v150; // edi
  __int64 v151; // r8
  __int64 v153; // rcx
  bool v154; // zf
  __int64 v155; // rdx
  char v157; // al
  unsigned __int16 v158; // dx
  unsigned __int64 v159; // rcx
  unsigned int *v160; // rbx
  unsigned __int64 v161; // r15
  unsigned int v162; // eax
  __int64 v163; // rcx
  char v164; // si
  int v165; // r8d
  int v166; // edx
  int v167; // r9d
  int v168; // esi
  __int64 v169; // r10
  int v170; // esi
  __int64 v171; // rax
  int v172; // ecx
  char v173; // [rsp+8h] [rbp-528h]
  unsigned int v175; // [rsp+10h] [rbp-520h]
  unsigned int v176; // [rsp+40h] [rbp-4F0h]
  unsigned int v177; // [rsp+44h] [rbp-4ECh]
  int v178; // [rsp+48h] [rbp-4E8h]
  int v180; // [rsp+50h] [rbp-4E0h]
  unsigned __int64 v181; // [rsp+68h] [rbp-4C8h]
  int v183; // [rsp+70h] [rbp-4C0h]
  unsigned int v184; // [rsp+70h] [rbp-4C0h]
  unsigned int v185; // [rsp+80h] [rbp-4B0h]
  unsigned int v186; // [rsp+88h] [rbp-4A8h]
  unsigned int v187; // [rsp+88h] [rbp-4A8h]
  unsigned int v188; // [rsp+90h] [rbp-4A0h]
  unsigned int v189; // [rsp+90h] [rbp-4A0h]
  unsigned int v190; // [rsp+90h] [rbp-4A0h]
  unsigned __int8 v191; // [rsp+98h] [rbp-498h]
  __int64 v192; // [rsp+98h] [rbp-498h]
  unsigned int v193; // [rsp+A0h] [rbp-490h]
  unsigned int v194; // [rsp+A8h] [rbp-488h]
  unsigned int v195; // [rsp+B0h] [rbp-480h]
  unsigned int v196; // [rsp+B8h] [rbp-478h]
  unsigned int v197; // [rsp+BCh] [rbp-474h]
  unsigned int v198; // [rsp+C0h] [rbp-470h]
  signed int v199; // [rsp+C0h] [rbp-470h]
  int v200; // [rsp+C0h] [rbp-470h]
  char v201; // [rsp+C8h] [rbp-468h]
  unsigned int v202; // [rsp+C8h] [rbp-468h]
  int v203; // [rsp+C8h] [rbp-468h]
  unsigned __int64 v204; // [rsp+D0h] [rbp-460h]
  unsigned int v205; // [rsp+D0h] [rbp-460h]
  __int64 v206; // [rsp+D0h] [rbp-460h]
  int v207; // [rsp+D8h] [rbp-458h]
  unsigned int v208; // [rsp+D8h] [rbp-458h]
  __int64 v209; // [rsp+D8h] [rbp-458h]
  unsigned __int64 v210; // [rsp+E0h] [rbp-450h]
  _QWORD *v211; // [rsp+E8h] [rbp-448h]
  _QWORD *v212; // [rsp+E8h] [rbp-448h]
  unsigned int v213; // [rsp+F0h] [rbp-440h]
  char v214; // [rsp+F0h] [rbp-440h]
  unsigned __int64 v215; // [rsp+F0h] [rbp-440h]
  unsigned int v216; // [rsp+F8h] [rbp-438h]
  char *v217; // [rsp+F8h] [rbp-438h]
  __int16 v218; // [rsp+104h] [rbp-42Ch]
  unsigned int v219; // [rsp+104h] [rbp-42Ch]
  __int64 *v220; // [rsp+108h] [rbp-428h]
  __int64 *v221; // [rsp+108h] [rbp-428h]
  __int64 *v222; // [rsp+108h] [rbp-428h]
  unsigned int v223; // [rsp+114h] [rbp-41Ch]
  unsigned int v224; // [rsp+114h] [rbp-41Ch]
  _DWORD v225[4]; // [rsp+118h] [rbp-418h] BYREF
  int v226; // [rsp+128h] [rbp-408h]
  __int64 v227; // [rsp+12Ch] [rbp-404h]
  int v228; // [rsp+134h] [rbp-3FCh]
  __int64 v229; // [rsp+138h] [rbp-3F8h]
  unsigned int v230; // [rsp+140h] [rbp-3F0h]
  int v231; // [rsp+148h] [rbp-3E8h]
  int v232; // [rsp+14Ch] [rbp-3E4h]
  __int64 v233; // [rsp+150h] [rbp-3E0h]
  int v234; // [rsp+160h] [rbp-3D0h] BYREF
  int v235; // [rsp+168h] [rbp-3C8h] BYREF
  _BYTE v236[52]; // [rsp+170h] [rbp-3C0h] BYREF
  _DWORD v237[12]; // [rsp+1B0h] [rbp-380h] BYREF
  _DWORD v238[2]; // [rsp+1E0h] [rbp-350h] BYREF
  unsigned int v239; // [rsp+1E8h] [rbp-348h]
  int v240; // [rsp+1ECh] [rbp-344h]
  int v241; // [rsp+1F0h] [rbp-340h]
  __int64 v242; // [rsp+1F8h] [rbp-338h]
  unsigned int v243; // [rsp+200h] [rbp-330h]
  __int64 v244; // [rsp+204h] [rbp-32Ch]
  int v245; // [rsp+20Ch] [rbp-324h]
  int v246; // [rsp+210h] [rbp-320h]
  int v247; // [rsp+214h] [rbp-31Ch]
  int v248; // [rsp+218h] [rbp-318h]
  unsigned int v249; // [rsp+21Ch] [rbp-314h]
  unsigned __int64 v250; // [rsp+220h] [rbp-310h]
  unsigned __int64 v251; // [rsp+228h] [rbp-308h]
  unsigned int v252; // [rsp+230h] [rbp-300h]
  unsigned int v253; // [rsp+234h] [rbp-2FCh]
  unsigned int v254; // [rsp+238h] [rbp-2F8h] BYREF
  unsigned int v255; // [rsp+23Ch] [rbp-2F4h]
  unsigned int v256; // [rsp+240h] [rbp-2F0h]
  _DWORD v257[3]; // [rsp+244h] [rbp-2ECh]
  unsigned __int64 v258; // [rsp+250h] [rbp-2E0h]
  _QWORD v259[85]; // [rsp+258h] [rbp-2D8h] BYREF
  __int64 v260; // [rsp+500h] [rbp-30h]

  v4 = 1;
  v5 = 1;
  v6 = 0;
  v260 = *(_QWORD *)slot___stack_chk_guard_a3e9fa8;
  v7 = *((unsigned __int8 *)_RDI + 62);
  v8 = *((_BYTE *)_RDI + 65);
  v9 = *((_WORD *)_RDI + 30);
  v10 = *((_BYTE *)_RDI + 63);
  v11 = v8 - 1;
  if ( v7 == 3 )
    v5 = *((unsigned __int16 *)_RDI + 30);
  else
    v4 = *((unsigned __int16 *)_RDI + 30);
  v12 = 0;
  if ( v11 <= 0x10u )
    v6 = RetailTextureLayoutSampleModeTable[v11];
  if ( v10 >= 2 )
    v12 = RenderConfigurationFormatMap[2 * (unsigned __int8)(v10 - 2)];
  v191 = *((_BYTE *)_RDI + 63);
  v13 = 1;
  if ( v9 >= 2u && (unsigned __int8)v7 < 2u )
    goto LABEL_9;
  v36 = v9 < 7u;
  v14 = 11;
  if ( v36 || v7 != 2 )
  {
    v13 = *((_BYTE *)_RDI + 69) >> 7;
LABEL_9:
    switch ( *((_BYTE *)_RDI + 62) )
    {
      case 0:
      case 4:
      case 5:
        v14 = 4 * v13 + 8;
        break;
      case 1:
        v14 = 4 * v13 + 9;
        if ( ((unsigned __int8)(0x3FB9Eu >> v8) & (v8 < 0x12u)) != 0 )
          v14 = v13 | 0xE;
        break;
      case 2:
        v14 = 11;
        break;
      case 3:
        v14 = 10;
        break;
    }
  }
  v15 = *(unsigned __int16 *)((char *)_RDI + 67);
  v16 = *((unsigned __int16 *)_RDI + 7);
  v17 = 9;
  if ( (v15 & 0x1000) == 0 )
  {
    v17 = *((unsigned __int8 *)_RDI + 64);
    if ( v17 == 255 )
    {
      if ( *((_BYTE *)_RDI + 62) )
      {
        v17 = 24;
        if ( (v16 & 0x40) == 0 )
        {
          v17 = 5;
          v37 = ((unsigned __int8)(v16 & 0x20) >> 5) | ((v15 & 0x800) != 0) | ((_BYTE)v7 == 3);
          if ( ((unsigned __int8)(v16 & 0x20) >> 5) | (v15 >> 11) & 1 )
            v17 = 27;
          if ( !v37 )
            v17 = 4 * ((v16 & 0x80u) == 0) + 1;
        }
      }
      else
      {
        v17 = 0;
      }
    }
  }
  v18 = 0;
  if ( !v12 )
    goto LABEL_24;
  v19 = *((unsigned __int8 *)_RDI + 66);
  if ( !(_BYTE)v19 )
    goto LABEL_24;
  __asm
  {
    vmovd   xmm0, dword ptr [rdi+38h]
    vpbroadcastd xmm2, cs:dword_9C79EF4
    vpmovzxwd xmm3, xmm0
    vpcmpeqd xmm0, xmm0, xmm0
    vpaddd  xmm1, xmm3, xmm0
    vpmaxud xmm2, xmm1, xmm2
    vpcmpeqd xmm1, xmm1, xmm2
    vpxor   xmm0, xmm1, xmm0
    vpmovsxdq xmm0, xmm0
    vmovmskpd edx, xmm0
  }
  if ( (_EDX & 1) == 0 )
    goto LABEL_24;
  v198 = v4;
  LODWORD(v29) = 0;
  if ( !((unsigned __int8)_EDX >> 1) )
    goto LABEL_25;
  v18 = 0;
  if ( v5 - 1 > 0x1FFF || v198 - 1 > 0x1FFF )
    goto LABEL_24;
  LODWORD(v29) = 0;
  v196 = v5 - 1;
  if ( v12 > 0xB6 )
    goto LABEL_25;
  v30 = ClearFormatNumericConversionTable[v12];
  if ( (unsigned int)v30 > 0x3C )
    goto LABEL_23;
  _RDX = ClearAliasFormatTable;
  _RAX = 5 * (v30 & 0x3F);
  __asm { vpmovzxbd xmm0, dword ptr [rdx+rax*2] }
  if ( v14 == 11 )
  {
    if ( __ROR4__(-1431655765 * v198, 1) >= 0x2AAAAAABu )
      goto LABEL_23;
    v38 = 3;
  }
  else
  {
    v38 = v14 - 8;
  }
  __asm { vmovd   edx, xmm0 }
  v18 = 0;
  if ( v6 - 1 >= 3 )
    v6 = 0;
  if ( _EDX > 4 )
    goto LABEL_24;
  if ( v17 == 24 )
  {
    v18 = 0;
    if ( __PAIR64__(_EDX, v6) >= 0x200000001LL && _EDX != (v6 == 0) + 2 )
      goto LABEL_24;
  }
  v207 = dword_9C8BFC0[v38];
  __asm { vpextrd r8d, xmm0, 3 }
  v204 = v38;
  v216 = v6;
  if ( _R8D == 1 )
    goto LABEL_57;
  v18 = 0;
  if ( v17 || _EDX != 2 )
    goto LABEL_24;
  LODWORD(v29) = 0;
  if ( _R8D == 3 )
  {
LABEL_57:
    __asm
    {
      vpextrd r15d, xmm0, 1
      vpextrd r9d, xmm0, 2
    }
    if ( _R9D == 4 )
    {
      v43 = 0;
      if ( _R15D != 4 )
        goto LABEL_23;
    }
    else
    {
      if ( _R9D != 1 )
        goto LABEL_23;
      v43 = 0;
      if ( _R15D == 1 )
      {
        v44 = 0;
        goto LABEL_72;
      }
      if ( _R15D != 2 )
      {
        if ( _R15D != 8 )
          goto LABEL_23;
        v43 = 1;
      }
    }
    v44 = 1;
    if ( _R8D != 1 )
      goto LABEL_23;
LABEL_72:
    v213 = _EDX;
    __asm { vmovd   edx, xmm3 }
    v193 = _EDX;
    if ( _EDX - 16385 < 0xFFFFC000 )
      goto LABEL_23;
    __asm { vpextrd rcx, xmm3, 1 }
    if ( (unsigned int)(_RCX - 16385) < 0xFFFFC000 )
      goto LABEL_23;
    v197 = _R8D;
    v185 = _R9D;
    v194 = _RCX;
    v18 = 0;
    if ( (v204 & 3) == 0 && (_DWORD)_RCX != 1 )
      goto LABEL_24;
    v201 = v44;
    v195 = _R15D;
    if ( v5 != 1 && (_DWORD)v204 != 2 )
    {
LABEL_23:
      v18 = 0;
LABEL_24:
      LODWORD(v29) = 0;
      goto LABEL_25;
    }
    if ( v216 )
    {
      if ( v17 != 27 && v17 != 24 )
        goto LABEL_23;
      v47 = 234;
      v18 = 0;
      if ( !_bittest64(&v47, v204) )
        goto LABEL_24;
    }
    v48 = v5;
    if ( (unsigned int)_RCX > v5 )
      v48 = _RCX;
    if ( v193 > v48 )
      v48 = v193;
    if ( 32 - __lzcnt(v48 | 1) < v19 )
      goto LABEL_23;
    v18 = 0;
    if ( v19 != 1 && v216 != 0 )
      goto LABEL_24;
    v211 = a2;
    v220 = _RDI;
    __asm { vmovdqa [rbp+var_4C0], xmm3 }
    v210 = *((unsigned __int8 *)_RDI + 66);
    v223 = *((unsigned __int16 *)_RDI + 7);
    if ( (_DWORD)v204 == 2 && v198 != 1 )
      goto LABEL_125;
    LODWORD(v29) = 0;
    v18 = 0;
    if ( ((unsigned __int8)v201 & (v17 == 24)) != 0 )
      goto LABEL_25;
    if ( v207 == 2 )
    {
      if ( v17 > 0x1B )
        goto LABEL_125;
      v51 = &unk_9020221;
    }
    else if ( v207 == 1 )
    {
      if ( v17 > 0x1B )
        goto LABEL_125;
      v51 = &unk_9020227;
    }
    else
    {
      _ECX = *((unsigned __int8 *)_RDI + 66);
      v50 = v213;
      if ( v207 )
      {
LABEL_114:
        if ( !v43 )
          goto LABEL_119;
        if ( _ECX != 1 || (v50 | v216) != 0 )
          goto LABEL_23;
        _ECX = *((unsigned __int8 *)_RDI + 66);
        if ( (_DWORD)v204 != 2 )
          goto LABEL_119;
        if ( v17 <= 0x1B )
        {
          _ECX = *((unsigned __int8 *)_RDI + 66);
          v61 = &unk_9000001;
          LODWORD(v29) = 0;
          v18 = 0;
          if ( !_bittest((const int *)&v61, v17) )
            goto LABEL_25;
LABEL_119:
          __asm
          {
            vmovd   xmm1, ecx
            vpinsrd xmm1, xmm1, dword ptr [rbp+var_470], 1
            vpshufd xmm0, xmm0, 9Ch
          }
          __asm
          {
            vmovdqa xmmword ptr [rbp+var_4E0], xmm0
            vmovdqa xmmword ptr [rbp+var_520], xmm1
          }
          if ( v17 )
          {
            if ( v216 )
            {
              v65 = (char *)&unk_9EC6840 + 60 * v216 + 12 * v213;
            }
            else
            {
              v101 = word_9EC6AB0[v17];
              v102 = (_DWORD)v204 == 2 && (v101 & 0x30) != 0;
              if ( (v101 & 2) != 0 )
              {
                v112 = (char *)&unk_9EC6970;
                if ( v102 )
                  v112 = (char *)&unk_9EC6930;
                v65 = &v112[12 * v213];
              }
              else
              {
                if ( (v101 & 4) != 0 )
                {
                  v103 = (char *)&unk_9EC69B0;
                  v104 = (char *)&unk_9EC69F0;
                }
                else
                {
                  v103 = (char *)&unk_9EC6A30;
                  v104 = (char *)&unk_9EC6A70;
                }
                if ( v102 )
                  v104 = v103;
                v65 = &v104[12 * v213];
              }
            }
          }
          else
          {
            v65 = (char *)&unk_9EC6800 + 12 * v213;
          }
          v66 = *(_QWORD *)v65;
          _R15 = v238;
          v202 = 0;
          v178 = *((_DWORD *)v65 + 2);
          v218 = word_9EC6AB0[v17];
          v188 = 1 << (2 * (v218 & 6) + 8);
          plt_memset_8f67830(v238, 0, 800);
          __asm
          {
            vmovapd xmm0, xmmword ptr [rbp+var_4E0]
            vmovdqa xmm2, [rbp+var_4C0]
            vmovdqa xmm1, xmmword ptr [rbp+var_520]
          }
          v237[0] = v17;
          v237[1] = v207;
          __asm
          {
            vmovupd xmmword ptr [r15-28h], xmm0
            vmovq   qword ptr [r15-18h], xmm2
          }
          v237[8] = v5;
          v237[9] = v216;
          __asm { vmovq   qword ptr [r15-8], xmm1 }
          v238[0] = 0;
          if ( v17 == 27 )
          {
            v202 = v216;
          }
          else if ( v17 == 24 )
          {
            v238[1] = v216;
          }
          v70 = v198;
          v239 = v202;
          v240 = 2 * (v218 & 6) + 8;
          v183 = 1 << v178;
          if ( (_DWORD)v204 == 2 )
            v70 = ((1 << v178) + v5 - 1) >> v178;
          v241 = 1 << (2 * (v218 & 6) + 8);
          v209 = v188;
          v242 = v188;
          v199 = v70;
          v243 = v210;
          v244 = v66;
          v245 = v178;
          v246 = 1 << v66;
          v247 = 1 << SBYTE4(v66);
          v248 = 1 << v178;
          v203 = 1 << v66;
          v180 = 1 << SBYTE4(v66);
          v249 = v70;
          if ( !v17 )
          {
            v73 = (char *)v259 + 4;
            v74 = 0;
            v214 = v216 + v213;
            v184 = v185 - 1;
            v75 = 0;
            do
            {
              v76 = (v184 + (v194 >> v75)) / v185;
              v77 = (v195 - 1 + v197 * (v193 >> v75)) / v195 - (v195 - 1 + v197 * (v193 >> v75)) / v195 % v197;
              v78 = 1 << v75;
              if ( !v77 )
                v77 = 1;
              *((_DWORD *)v73 - 11) = v77;
              if ( v185 > v184 + (v194 >> v75) )
                v76 = 1;
              *((_DWORD *)v73 - 10) = v76;
              *((_DWORD *)v73 - 9) = (v5 >> v75 == 0) + (v5 >> v75);
              v79 = (v78 + (v193 * v197 + v195 - 1) / v195 - 1) >> v75;
              v80 = (((v185 + v194 - 1) / v185 - 1 + v78) >> v75 == 0) + (((v185 + v194 - 1) / v185 - 1 + v78) >> v75);
              v81 = (v196 >> v75) + 1;
              v36 = v79 == 0;
              v82 = v79 - 1;
              if ( v36 )
                v82 = 0;
              ++v75;
              v83 = -v203 & (v203 + v82);
              *((_DWORD *)v73 - 8) = v83;
              *((_DWORD *)v73 - 7) = v80;
              v84 = v80 * v83;
              *((_DWORD *)v73 - 6) = v81;
              *(_QWORD *)(v73 - 12) = v84 << v214;
              *(_QWORD *)(v73 - 4) = 0;
              v74 += v84 << v214;
              v73 += 48;
            }
            while ( v210 != v75 );
            v250 = v74;
            v85 = 0;
            LODWORD(v29) = v74 * v199;
            v86 = 48LL * (unsigned int)(v210 - 1);
            do
            {
              *(_QWORD *)&v257[v86 / 4 + 1] = v85;
              v85 += v259[v86 / 8 - 1];
              v86 -= 48LL;
            }
            while ( v86 != -48 );
            goto LABEL_156;
          }
          if ( (v218 & 1) != 0 )
          {
            v72 = 0;
            v87 = (unsigned int)(v210 - 1);
            v205 = v185 - 1;
            v88 = 48 * v87;
            do
            {
              v89 = (v205 + (v194 >> v87)) / v185;
              v90 = 1 << v87;
              v91 = (v195 - 1 + v197 * (v193 >> v87)) / v195 - (v195 - 1 + v197 * (v193 >> v87)) / v195 % v197;
              if ( !v91 )
                v91 = 1;
              if ( v185 > v205 + (v194 >> v87) )
                v89 = 1;
              *(unsigned int *)((char *)&v252 + v88) = v91;
              *(unsigned int *)((char *)&v253 + v88) = v89;
              *(unsigned int *)((char *)&v254 + v88) = 1;
              v92 = v90 + (v193 * v197 + v195 - 1) / v195 - 1;
              v93 = (v185 + v194 - 1) / v185 - 1 + v90;
              v94 = v92 >> v87;
              v36 = v94 == 0;
              v95 = v94 - 1;
              if ( v36 )
                v95 = 0;
              v96 = -v203 & (v203 + v95);
              v97 = v93 >> v87;
              v36 = v97 == 0;
              v98 = v97 - 1;
              if ( v36 )
                v98 = 0;
              LOBYTE(v87) = v87 - 1;
              v99 = -(1 << SBYTE4(v66)) & (v180 + v98);
              *(unsigned int *)((char *)&v255 + v88) = v96;
              v257[v88 / 4 - 1] = v99;
              v257[v88 / 4] = 1;
              *(_QWORD *)&v257[v88 / 4 + 1] = v72;
              v100 = (v96 * v99) << v213;
              v259[v88 / 8 - 1] = v100;
              v72 += v100;
              v88 -= 48LL;
            }
            while ( v88 != -48 );
            goto LABEL_155;
          }
          v186 = (v193 * v197 + v195 - 1) / v195;
          v189 = (v185 + v194 - 1) / v185;
          v71 = v216 + v213;
          if ( (_DWORD)v210 == 1 )
          {
            v252 = (v193 * v197 + v195 - 1) / v195;
            v253 = (v185 + v194 - 1) / v185;
            v254 = v5;
            v255 = (v203 + v186 - 1) & -v203;
            v256 = (v180 + v189 - 1) & -v180;
            v72 = (v256 * ((unsigned __int64)v255 << v178)) << v71;
            v257[0] = (v183 + v5 - 1) & -v183;
            v258 = v72;
            v259[0] = 0;
LABEL_155:
            v250 = v72;
            LODWORD(v29) = v72 * v199;
LABEL_156:
            _RDI = v220;
            a2 = v211;
            v16 = v223;
            v18 = v209;
            goto LABEL_25;
          }
          v105 = (_DWORD)v204 == 2 && (v218 & 0x30) != 0;
          v106 = 1 << SBYTE4(v66);
          v107 = 1 << v66;
          if ( (v218 & 8) != 0 )
          {
            v106 = 1 << SBYTE4(v66);
            v107 = 1 << v66;
            if ( v213 <= 1 )
            {
              if ( v216 )
              {
                v108 = (__int64 *)((char *)&unk_9EC6840 + 60 * v216 + 24);
              }
              else
              {
                if ( (v218 & 2) != 0 )
                {
                  v134 = (char *)&unk_9EC6930;
                  v135 = (char *)&unk_9EC6970;
                }
                else if ( (v218 & 4) != 0 )
                {
                  v134 = (char *)&unk_9EC69B0;
                  v135 = (char *)&unk_9EC69F0;
                }
                else
                {
                  v134 = (char *)&unk_9EC6A30;
                  v135 = (char *)&unk_9EC6A70;
                }
                if ( v105 )
                  v135 = v134;
                v108 = (__int64 *)(v135 + 24);
              }
              v109 = *v108;
              v107 = 1 << *v108;
              v106 = 1 << SBYTE4(v109);
            }
          }
          v110 = v105 && (v218 & 4) == 0;
          if ( v105 )
          {
            if ( (v218 & 4) == 0 )
            {
              v217 = (char *)&unk_9EC6C90 + 40 * v213;
              v111 = 5;
              goto LABEL_181;
            }
            v113 = (char *)&unk_9EC6B00 + 80 * v213;
            v111 = 10;
          }
          else
          {
            if ( (v218 & 4) == 0 )
            {
              v217 = (char *)&unk_9EC6F40 + 64 * v213;
              v111 = 8;
              goto LABEL_181;
            }
            v113 = (char *)&unk_9EC6D60 + 96 * v213;
            v111 = 12;
          }
          v217 = v113;
LABEL_181:
          v181 = v111;
          v114 = (char *)v259 + 4;
          v206 = 0;
          v115 = 0;
          v176 = v107 >> !v110;
          v173 = v71;
          v215 = v210;
          v219 = v195 - 1;
          v187 = v186 - 1;
          v175 = v185 - 1;
          v190 = v189 - 1;
          v177 = v106 >> v110;
          v116 = 0;
          while ( 1 )
          {
            v117 = (((1 << v116) + v187) >> v116 == 0) + (((1 << v116) + v187) >> v116);
            v118 = ((v190 + (1 << v116)) >> v116 == 0) + ((v190 + (1 << v116)) >> v116);
            if ( v215 <= v181 && v117 <= v176 && v118 <= v177 )
              break;
            v119 = (v175 + (v194 >> v116)) / v185;
            v120 = v5 >> v116;
            v121 = (v219 + v197 * (v193 >> v116)) / v195 - (v219 + v197 * (v193 >> v116)) / v195 % v197;
            if ( !v121 )
              v121 = 1;
            if ( v185 > v175 + (v194 >> v116) )
              v119 = 1;
            *((_DWORD *)v114 - 11) = v121;
            v122 = v183 + (v196 >> v116);
            *((_DWORD *)v114 - 10) = v119;
            ++v116;
            v123 = -v203 & (v203 - 1 + v117);
            v124 = -v180 & (v180 - 1 + v118);
            *((_DWORD *)v114 - 9) = (v120 == 0) + v120;
            *((_DWORD *)v114 - 8) = v123;
            *((_DWORD *)v114 - 7) = v124;
            *((_DWORD *)v114 - 6) = -v183 & v122;
            v125 = (v124 * (v123 << v178)) << v173;
            *(_QWORD *)(v114 - 12) = v125;
            *(_QWORD *)(v114 - 4) = 0;
            v115 += v125;
            v114 += 48;
            if ( !--v215 )
            {
              v116 = v210;
              goto LABEL_192;
            }
          }
          v115 += v209;
          v206 = v209;
LABEL_192:
          v250 = v115;
          v29 = v115 * v199;
          v251 = v29;
          v243 = v116;
          if ( (int)(v116 - 1) >= 0 )
          {
            v126 = 48LL * (v116 - 1);
            do
            {
              *(_QWORD *)&v257[v126 / 4 + 1] = v206;
              v127 = v259[v126 / 8 - 1] + v206;
              v126 -= 48LL;
              v206 = v127;
            }
            while ( v126 != -48 );
          }
          if ( v116 < (unsigned int)v210 )
          {
            v128 = v116;
            v129 = &v237[12 * v116 + 32];
            do
            {
              v130 = (v219 + v197 * (v193 >> v128)) / v195;
              v131 = (v175 + (v194 >> v128)) / v185;
              v132 = v5 >> v128;
              if ( v195 > v219 + v197 * (v193 >> v128) )
                v130 = 1;
              *v129 = v130;
              if ( v185 > v175 + (v194 >> v128) )
                v131 = 1;
              v129[1] = v131;
              ++v128;
              v129[2] = (v132 == 0) + v132;
              v129[3] = v203;
              v129[4] = v180;
              v129[5] = v183;
              *((_QWORD *)v129 + 3) = 0;
              *((_QWORD *)v129 + 4) = v209;
              v133 = *(_QWORD *)v217;
              v217 += 8;
              *((_QWORD *)v129 + 5) = v133;
              v129 += 12;
            }
            while ( v210 != v128 );
          }
          goto LABEL_156;
        }
LABEL_125:
        LODWORD(v29) = 0;
        v18 = 0;
        goto LABEL_25;
      }
      if ( v17 > 0x1B )
        goto LABEL_125;
      v51 = &unk_9000001;
    }
    v36 = _bittest((const int *)&v51, v17);
    _ECX = *((unsigned __int8 *)_RDI + 66);
    v50 = v213;
    LODWORD(v29) = 0;
    v18 = 0;
    if ( !v36 )
      goto LABEL_25;
    goto LABEL_114;
  }
LABEL_25:
  v33 = _RDI + 7;
  if ( (v16 & 0x20) != 0 )
  {
    v52 = v18;
    v212 = a2;
    v221 = _RDI;
    v53 = v16;
    v54 = sub_256950(
            (unsigned int)v237,
            (_DWORD)v33,
            v191,
            v16,
            (unsigned int)v225,
            (unsigned int)v236,
            (__int64)&v235,
            (__int64)&v234);
    if ( v55 > v52 )
      LODWORD(v52) = v55;
    v16 = v53;
    v208 = v52;
    if ( v54 > (unsigned int)v29 )
      LODWORD(v29) = v54;
    if ( (v53 & 0x40) == 0 )
    {
      _RDI[11] = 0;
      *((_DWORD *)_RDI + 21) = v29;
      goto LABEL_100;
    }
LABEL_103:
    v57 = v16;
    v58 = sub_256670(v237, v33, v16, v225, v236, &v235);
    v60 = v208;
    if ( v59 > v208 )
      v60 = v59;
    v16 = v57;
    v208 = v60;
    if ( v58 > (unsigned int)v29 )
      LODWORD(v29) = v58;
    v221[11] = 0;
    *((_DWORD *)v221 + 21) = v29;
    if ( (v57 & 0x20) == 0 )
    {
      sub_256670(v237, v33, v57, v225, v236, &v235);
      _RDI = v221;
      v16 = v57;
      *((_DWORD *)v221 + 21) = v225[0] | v29 & 0xF0000000;
      *(_DWORD *)((char *)v221 + 87) = *(_DWORD *)((_BYTE *)v221 + 87) & 0xE000000F | (16 * *(_DWORD *)v236);
      *(_DWORD *)((char *)v221 + 90) = *(_DWORD *)((_BYTE *)v221 + 90) & 0xC000001F | (32 * v235);
      goto LABEL_101;
    }
LABEL_100:
    v56 = v16;
    sub_256950(
      (unsigned int)v237,
      (_DWORD)v33,
      v191,
      v16,
      (unsigned int)v225,
      (unsigned int)v236,
      (__int64)&v235,
      (__int64)&v234);
    v16 = v56;
    _RDI = v221;
    *((_DWORD *)v221 + 21) = v225[0] | v29 & 0xF0000000;
    *(_DWORD *)((char *)v221 + 87) = *(_DWORD *)((_BYTE *)v221 + 87) & 0xF000000F | (16 * *(_DWORD *)v236);
    *(_DWORD *)((char *)v221 + 90) = *(_DWORD *)((_BYTE *)v221 + 90) & 0xFC00000F | (16 * v235);
    *((_DWORD *)v221 + 23) = *((_DWORD *)v221 + 23) & 0x3FF | (v234 << 10);
LABEL_101:
    a2 = v212;
    LODWORD(v18) = v208;
    goto LABEL_28;
  }
  if ( (v16 & 0x40) != 0 )
  {
    v208 = v18;
    v212 = a2;
    v221 = _RDI;
    goto LABEL_103;
  }
  _RDI[11] = 0;
  *((_DWORD *)_RDI + 21) = v29;
LABEL_28:
  if ( a2 )
    v34 = a2[2];
  else
    v34 = 0;
  if ( ((unsigned __int8)(v15 >> 14) & (v34 == 0)) == 1 )
  {
    __asm { int     41h; (NOT a vector!) FIXED DISK PARAMS (XT,AT,XT2,XT286,PS except ESDI) }
  }
  else if ( v34 )
  {
LABEL_32:
    _RDI[3] = v34;
    result = 1;
    goto reference___stack_chk_guard_1bcc711;
  }
  if ( (_DWORD)v29 )
  {
    v136 = *((_BYTE *)_RDI + 16);
    v137 = (unsigned int)v29;
    v138 = (unsigned int)v18;
    v200 = v137;
    if ( (v136 & 8) != 0 )
    {
      v137 = (v137 + 127) & 0xFFFFFFFFFFFFFF80LL;
      if ( (unsigned int)v18 < 0x81uLL )
        v138 = 128;
    }
    v224 = v16;
    v222 = _RDI;
    if ( v137 )
    {
      v139 = (__int64 *)RendererTailFallbackAllocator[(v136 & 2 ^ 2u) + 1];
      _RDI = v139;
      v34 = (*(__int64 (__fastcall **)(__int64 *, unsigned __int64, __int64))*v139)(v139, v137, v138);
      if ( !v34 )
      {
        if ( *((_BYTE *)v139 + 24) == 1 )
        {
          PedSamplerStockReplayCall(&RenderConfigurationAllocatorDiagnosticLock);
          (*(void (__fastcall **)(__int64 *, unsigned __int64, __int64))(*v139 + 48))(v139, v137, v138);
          __asm { int     41h; (NOT a vector!) FIXED DISK PARAMS (XT,AT,XT2,XT286,PS except ESDI) }
          _RDI = &RenderConfigurationAllocatorDiagnosticLock;
          FrameEndDeferredMutationUnlock(&RenderConfigurationAllocatorDiagnosticLock);
        }
        goto LABEL_232;
      }
      _RDI = v222;
      *((_BYTE *)v222 + 16) |= 4u;
      if ( !a2 )
        goto LABEL_32;
      v140 = *a2;
      if ( !*a2 )
        goto LABEL_32;
      v141 = v34;
      _RDI = (__int64 *)v225;
      *(double *)_XMM0.m128_u64 = BuildRetailTextureFormatAndTileDescription(
                                    v225,
                                    v33,
                                    *((unsigned __int8 *)v222 + 63),
                                    v224,
                                    2);
      __asm
      {
        vxorpd  xmm0, xmm0, xmm0
        vmovupd [rbp+var_3C0+14h], ymm0
        vmovupd [rbp+var_3C0], ymm0
      }
      if ( v230 )
      {
        if ( (_DWORD)v229 )
        {
          if ( (unsigned int)(v227 - 1) <= 0x3FFF && (unsigned int)(HIDWORD(v227) - 1) <= 0x3FFF )
          {
            v144 = v228;
            if ( (unsigned int)(v228 - 1) <= 0x1FFF )
            {
              LOBYTE(_RDI) = (unsigned int)(HIDWORD(v229) - 1) >= 0x2000 || v230 >= 0xB7;
              if ( !(_BYTE)_RDI && (unsigned int)ClearFormatNumericConversionTable[v230] <= 0x3C )
              {
                _RSI = ClearAliasFormatTable;
                _RCX = 5 * (ClearFormatNumericConversionTable[v230] & 0x3FLL);
                __asm { vpmovzxbd xmm0, dword ptr [rsi+rcx*2] }
                if ( v226 == 11 )
                {
                  if ( __ROR4__(-1431655765 * HIDWORD(v229), 1) > 0x2AAAAAAAu )
                    goto LABEL_232;
                  v148 = v232;
                  *(_DWORD *)v236 = v231;
                  v149 = 3;
                }
                else
                {
                  v148 = v232;
                  v149 = v226 - 8;
                  *(_DWORD *)v236 = v231;
                  if ( (unsigned int)(v226 - 8) >= 8 )
                    goto LABEL_232;
                }
                v150 = 0;
                v151 = v227;
                __asm { vpshufd xmm0, xmm0, 9Ch }
                if ( (unsigned int)(v148 - 1) < 3 )
                  v150 = v148;
                v153 = (unsigned int)dword_9C8BFC0[v149];
                v154 = v233 == 0;
                v155 = v229;
                _RSI = v236;
                *(_DWORD *)&v236[4] = v153;
                __asm { vmovdqu xmmword ptr [rsi+8], xmm0 }
                *(_QWORD *)&v236[24] = v151;
                *(_DWORD *)&v236[32] = v144;
                *(_DWORD *)&v236[36] = v150;
                _RDI = (__int64 *)v237;
                *(_QWORD *)&v236[40] = v155;
                v236[48] = !v154;
                if ( !(unsigned int)ApplyDeferredResourceBindingRecords(v237, v236, v155, v153, v151, v142) )
                {
                  v157 = *((_BYTE *)v222 + 62);
                  v158 = *((_WORD *)v222 + 30);
                  if ( v158 == 0 && v157 != 3 )
                  {
LABEL_254:
                    _RDI = v222;
                    v34 = v141;
                    goto LABEL_32;
                  }
                  v192 = 0;
                  LOBYTE(v159) = *((_BYTE *)v222 + 66);
                  while ( !(_BYTE)v159 )
                  {
                    LOBYTE(v159) = 0;
LABEL_252:
                    if ( v157 != 3 )
                    {
                      v192 = (unsigned int)(v192 + 1);
                      if ( (unsigned int)v192 < v158 )
                        continue;
                    }
                    goto LABEL_254;
                  }
                  v160 = &v254;
                  v161 = 0;
                  while ( 1 )
                  {
                    v162 = sub_2253D90(v33, (unsigned int)v161, v192);
                    v163 = 1;
                    if ( *((_BYTE *)v222 + 62) == 3 )
                      v163 = (*((unsigned __int16 *)v222 + 30) >> v161 == 0)
                           + (*((unsigned __int16 *)v222 + 30) >> v161);
                    v164 = *((_BYTE *)v222 + 63);
                    v165 = 3
                         * ((unsigned __int8)(v164 - 70) < 0xFu
                         || (unsigned __int8)(v164 - 94) < 6u
                         || (unsigned __int8)(v164 - 121) < 4u);
                    v166 = v165
                         + (*((unsigned __int16 *)v222 + 29) >> v161 == 0)
                         + (*((unsigned __int16 *)v222 + 29) >> v161);
                    v167 = (*((unsigned __int16 *)v222 + 28) >> v161 == 0) + (*((unsigned __int16 *)v222 + 28) >> v161);
                    v168 = v164 <= 0 ? 0 : RetailEngineSelectorStrideBits[(unsigned __int8)(v164 - 1)];
                    v169 = *(v160 - 1);
                    *(_DWORD *)&v236[8] = 0;
                    *(_QWORD *)v236 = 0;
                    _RDI = (__int64 *)(v140 + v162);
                    v170 = ((v166 & (unsigned int)~v165)
                          * v163
                          * (unsigned __int64)(v168 * ((v165 + v167) & (unsigned int)~v165))) >> 3;
                    v171 = *(v160 - 2);
                    *(_DWORD *)&v236[12] = *(v160 - 2);
                    *(_DWORD *)&v236[16] = v169;
                    v172 = v239 ? 1 << v239 : *v160;
                    *(_DWORD *)&v236[20] = v172;
                    if ( (unsigned int)sub_3CF2B20(
                                         (_DWORD)_RDI,
                                         v170,
                                         v141,
                                         v200,
                                         (unsigned int)v237,
                                         (unsigned int)v236,
                                         v161,
                                         v192,
                                         v171,
                                         v171 * v169,
                                         1) )
                      break;
                    ++v161;
                    v160 += 12;
                    v159 = *((unsigned __int8 *)v222 + 66);
                    if ( v161 >= v159 )
                    {
                      v157 = *((_BYTE *)v222 + 62);
                      v158 = *((_WORD *)v222 + 30);
                      goto LABEL_252;
                    }
                  }
                }
              }
            }
          }
        }
      }
    }
  }
LABEL_232:
  result = 0;
reference___stack_chk_guard_1bcc711:
  if ( *(_QWORD *)slot___stack_chk_guard_a3e9fa8 != v260 )
  {
    plt___stack_chk_fail_8f68a00(_RDI);
    BUG();
  }
  return result;
}
