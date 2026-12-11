// function 0026A900..0026C218 RendererCopyRegion
// comment: rmap r63: rmap[agc-device|verified] grcore.context: caller of CbDispatch:4 CbSetShRegisterRangeDirect:4 DcbSetShRegistersIndirect:3 DcbDmaData:1 (evidence: direct AGC caller: CbDispatch:4 CbSetShRegisterRangeDirect:4 DcbSetShRegistersIndirect:3 DcbDmaData:1; 40 callers; outer unique-caller top 0026A900 RendererCopyRegion (+0 hops); nearest indirect frontier 011F5EA0:sub_11F) | rmap[cmdctx|verified] grcore.texture: Texture copy preparation selects DMA or shape-dependent compute; may first drain deferred renderer operations. (evidence: 0026A945 reads pending count; 0026AF83->08F690B0 DcbDmaData; 0026B0F6->08F68F30 CbDispatch; 0026B794 selects copy program from shape pair.) | rmap[globals|inferred] grcore.context: Writes or atomically updates RendererCommandRingSlotRecords (evidence: 0026AC0B RW/pointee_indexed 0E3BED98) | rmap[sweep-00|verified] grcore.texture: existing analyst name kept (evidence: calls sceAgcDcbSetShRegistersIndirect; calls sceAgcCbSetShRegisterRangeDirect; calls sceAgcCbDispatch; calls sceAgcDcbDmaData | calls EncodeConsoleImageDescriptor@08F251D0; calls CopyRetailTextureSampledViewDescriptor@08) | r108 [symtab] Role/alias: CrendererInitTransferTarget. symtab: abi/attach_ps5_crenderer_init.py:42 (0x0026A900 ELF VA)
// callers:
//   000B77A9 in RunRetailRegularPostAdmissionOwner (000B55E0)
//   000B7A92 in RunRetailRegularPostAdmissionOwner (000B55E0)
//   000B7B3C in RunRetailRegularPostAdmissionOwner (000B55E0)
//   000B7BF3 in RunRetailRegularPostAdmissionOwner (000B55E0)
//   000B7C91 in RunRetailRegularPostAdmissionOwner (000B55E0)
//   000B7D31 in RunRetailRegularPostAdmissionOwner (000B55E0)
//   000B7DFA in RunRetailRegularPostAdmissionOwner (000B55E0)
//   000B7EAE in RunRetailRegularPostAdmissionOwner (000B55E0)
//   000B7F72 in RunRetailRegularPostAdmissionOwner (000B55E0)
//   000B8037 in RunRetailRegularPostAdmissionOwner (000B55E0)
//   000B83A3 in RunRetailRegularPostAdmissionOwner (000B55E0)
//   0014D961 in EmitRetailComputeDispatchStateFlush_14D220 (0014D220)
//   00267BE7 in sub_267740 (00267740)
//   00267CDD in sub_267740 (00267740)
//   00267DCE in sub_267740 (00267740)
//   00267EBE in sub_267740 (00267740)
//   00267FD7 in sub_267740 (00267740)
//   0026809D in sub_267740 (00267740)
//   00268153 in sub_267740 (00267740)
//   0026A5D7 in sub_26A4F0 (0026A4F0)
//   0026A743 in RecordHairKeyBankUpload (0026A660)
//   0026A8C7 in sub_26A7A0 (0026A7A0)
//   011F5FAF in CopyRegionRenderPhase_ExecuteJob (011F5EA0)
//   0133D1CD in sub_133D0E0 (0133D0E0)
//   01345209 in sub_13444E0 (013444E0)
//   01373F41 in sub_1367FE0 (01367FE0)
//   01374087 in sub_1367FE0 (01367FE0)
//   01976576 in sub_1972560 (01972560)
//   019766F9 in sub_1972560 (01972560)
//   0197677B in sub_1972560 (01972560)
//   02547E9D in UnlockRetailScaleformMeshBuffer (02547DA0)
//   02BB5B71 in ProcessRetailDecorationSceneLists (02BB3BA0)
//   02BB7B4E in ProcessRetailDecorationSceneLists (02BB3BA0)
//   02DA9972 in sub_2DA9560 (02DA9560)
//   02DAA9EA in sub_2DA9560 (02DA9560)
//   02DAAB45 in sub_2DA9560 (02DA9560)
//   0315D438 in RenderFrameLightingAndWeatheringTail (0315CB80)
//   03160A1F in RenderFrameLightingAndWeatheringTail (0315CB80)
//   031813BA in ProcessDecalHitDetectionPass_Candidate (03180380)
//   03184BFE in ProcessDecalHitDetectionPass_Candidate (03180380)
//   ...
// rmap r63: rmap[agc-device|verified] grcore.context: caller of CbDispatch:4 CbSetShRegisterRangeDirect:4 DcbSetShRegistersIndirect:3 DcbDmaData:1 (evidence: direct AGC caller: CbDispatch:4 CbSetShRegisterRangeDirect:4 DcbSetShRegistersIndirect:3 DcbDmaData:1; 40 callers; outer unique-caller top 0026A900 RendererCopyRegion (+0 hops); nearest indirect frontier 011F5EA0:sub_11F)
// rmap[cmdctx|verified] grcore.texture: Texture copy preparation selects DMA or shape-dependent compute; may first drain deferred renderer operations. (evidence: 0026A945 reads pending count; 0026AF83->08F690B0 DcbDmaData; 0026B0F6->08F68F30 CbDispatch; 0026B794 selects copy program from shape pair.)
// rmap[globals|inferred] grcore.context: Writes or atomically updates RendererCommandRingSlotRecords (evidence: 0026AC0B RW/pointee_indexed 0E3BED98)
// rmap[sweep-00|verified] grcore.texture: existing analyst name kept (evidence: calls sceAgcDcbSetShRegistersIndirect; calls sceAgcCbSetShRegisterRangeDirect; calls sceAgcCbDispatch; calls sceAgcDcbDmaData | calls EncodeConsoleImageDescriptor@08F251D0; calls CopyRetailTextureSampledViewDescriptor@08)
// r108 [symtab] Role/alias: CrendererInitTransferTarget. symtab: abi/attach_ps5_crenderer_init.py:42 (0x0026A900 ELF VA)
__int64 __fastcall RendererCopyRegion(
        unsigned __int64 a1,
        __int64 a2,
        unsigned __int64 a3,
        __m128 _XMM0,
        double a5,
        double a6,
        double a7,
        double a8,
        double a9,
        double a10,
        __int64 a11,
        __int64 a12)
{
  unsigned __int64 v12; // r15
  __int64 v13; // rbx
  unsigned __int64 v14; // r13
  _DWORD *v15; // r14
  __int64 v16; // r12
  unsigned int v17; // eax
  int v18; // ecx
  int v19; // r15d
  unsigned __int64 v20; // rcx
  __int64 v21; // r12
  int v24; // ebx
  __int64 v25; // r14
  __int64 v26; // rax
  __int64 v27; // rax
  __int64 v28; // rcx
  __int64 v29; // rbx
  signed __int64 v30; // rsi
  __int64 v31; // rax
  __int64 v32; // r15
  int v33; // r14d
  signed __int64 v34; // rbx
  unsigned __int64 v35; // rcx
  __int64 v36; // rax
  bool v37; // zf
  unsigned __int64 v38; // rcx
  __int16 v39; // ax
  __int64 v40; // r13
  char v41; // bl
  unsigned __int8 v42; // cl
  unsigned __int8 v43; // al
  int v44; // eax
  unsigned __int8 v45; // cf
  char v46; // r12
  unsigned __int8 v47; // r14
  __int64 v48; // rax
  char v49; // dl
  unsigned int v50; // ecx
  unsigned int v51; // edx
  __int64 v52; // r14
  unsigned __int64 v53; // r12
  signed __int64 v54; // rbx
  __int64 v55; // rax
  __int64 v56; // rax
  unsigned __int64 v57; // rbx
  __int64 v58; // rax
  unsigned __int64 v59; // rcx
  __int64 v60; // r13
  __int64 v61; // rax
  __int64 v62; // rbx
  __int64 v63; // r14
  unsigned __int64 v64; // rcx
  unsigned __int8 v65; // cl
  __int64 v66; // r13
  unsigned __int8 v67; // al
  int v68; // eax
  __int64 v69; // rax
  unsigned int v70; // eax
  int v71; // edx
  int v72; // r9d
  unsigned int v73; // edx
  unsigned int v74; // et2
  int v75; // r10d
  int v76; // r13d
  char v77; // al
  int v78; // r13d
  int v79; // edx
  int v80; // edx
  int v81; // r11d
  unsigned int v82; // r10d
  unsigned __int8 v83; // r12
  unsigned int v84; // eax
  unsigned __int16 v85; // r9
  unsigned int v86; // r14d
  unsigned int v87; // edx
  unsigned int v88; // r12d
  unsigned int v89; // edx
  __int16 v90; // ax
  int v91; // eax
  int v92; // r11d
  int v93; // r14d
  bool v94; // al
  __int64 v95; // r14
  int v96; // esi
  int v97; // edx
  int v98; // r9d
  unsigned int v99; // r9d
  unsigned int v100; // eax
  unsigned int v101; // edx
  unsigned int v102; // r11d
  unsigned int v103; // eax
  int v104; // edx
  int v105; // eax
  unsigned int v106; // eax
  unsigned int v107; // edx
  int v108; // eax
  int v109; // eax
  __int64 v110; // r13
  char v111; // r12
  __int64 v112; // r14
  int v113; // ecx
  int v114; // ecx
  int v115; // edx
  unsigned __int64 v116; // rdi
  __int64 v117; // rax
  __int64 v118; // rsi
  __int64 v120; // rax
  unsigned __int64 v121; // rdi
  unsigned __int64 v124; // r12
  unsigned __int64 v125; // rdx
  __int64 v126; // rax
  unsigned __int64 v127; // rcx
  unsigned int v128; // edi
  __int64 v129; // r8
  __int64 v132; // rcx
  __int64 v133; // r8
  __int64 v134; // r9
  __int64 v136; // rax
  unsigned __int64 v137; // rsi
  unsigned __int64 v140; // rdx
  __int64 v141; // rax
  unsigned __int64 v142; // rcx
  unsigned int v143; // esi
  __int64 v145; // rcx
  unsigned int v146; // edi
  int v147; // r10d
  unsigned int v148; // eax
  unsigned int v149; // ecx
  unsigned int v150; // edx
  unsigned int v151; // ebx
  unsigned int v152; // ecx
  unsigned int v153; // esi
  unsigned int v154; // r14d
  unsigned int v155; // edx
  __int64 v156; // rsi
  unsigned int v157; // eax
  int v158; // r15d
  unsigned int v159; // edi
  unsigned int v160; // r9d
  unsigned int v161; // ecx
  unsigned int v162; // r12d
  unsigned int v163; // r13d
  unsigned int v164; // ebx
  unsigned int v165; // eax
  int v166; // r14d
  unsigned int v167; // eax
  unsigned int v168; // eax
  unsigned int v169; // ecx
  unsigned int v170; // r9d
  unsigned int v171; // r8d
  unsigned int v172; // eax
  unsigned int v173; // ecx
  __int64 v174; // rax
  int v175; // eax
  __int64 result; // rax
  __int64 v177; // [rsp+0h] [rbp-1F0h]
  __int16 v178; // [rsp+24h] [rbp-1CCh]
  unsigned int v179; // [rsp+28h] [rbp-1C8h]
  int v180; // [rsp+28h] [rbp-1C8h]
  __int64 v181; // [rsp+30h] [rbp-1C0h]
  unsigned int v182; // [rsp+38h] [rbp-1B8h]
  unsigned int v183; // [rsp+40h] [rbp-1B0h]
  int v184; // [rsp+48h] [rbp-1A8h]
  unsigned int v185; // [rsp+50h] [rbp-1A0h]
  unsigned int v186; // [rsp+50h] [rbp-1A0h]
  unsigned int v187; // [rsp+5Ch] [rbp-194h]
  unsigned int v188; // [rsp+60h] [rbp-190h]
  int v189; // [rsp+64h] [rbp-18Ch]
  unsigned int v190; // [rsp+68h] [rbp-188h]
  unsigned int v191; // [rsp+6Ch] [rbp-184h]
  unsigned int v192; // [rsp+70h] [rbp-180h]
  unsigned int v193; // [rsp+74h] [rbp-17Ch]
  unsigned __int64 v194; // [rsp+78h] [rbp-178h]
  char v195; // [rsp+78h] [rbp-178h]
  unsigned int v196; // [rsp+80h] [rbp-170h]
  unsigned int v197; // [rsp+80h] [rbp-170h]
  int v198; // [rsp+88h] [rbp-168h]
  unsigned int v199; // [rsp+94h] [rbp-15Ch]
  unsigned int v200; // [rsp+98h] [rbp-158h]
  int v201; // [rsp+9Ch] [rbp-154h]
  unsigned __int64 v202; // [rsp+A0h] [rbp-150h]
  unsigned __int64 v203; // [rsp+A8h] [rbp-148h]
  unsigned int v204; // [rsp+A8h] [rbp-148h]
  int v205; // [rsp+B0h] [rbp-140h]
  __int64 v206; // [rsp+B0h] [rbp-140h]
  unsigned int v207; // [rsp+B0h] [rbp-140h]
  unsigned int v208; // [rsp+B0h] [rbp-140h]
  unsigned int v209; // [rsp+BCh] [rbp-134h]
  char v210; // [rsp+BCh] [rbp-134h]
  __int64 v211; // [rsp+C0h] [rbp-130h]
  __int64 v212; // [rsp+C0h] [rbp-130h]
  unsigned __int64 v213; // [rsp+C0h] [rbp-130h]
  unsigned int v214; // [rsp+C0h] [rbp-130h]
  signed __int64 v215; // [rsp+C8h] [rbp-128h]
  unsigned int v216; // [rsp+C8h] [rbp-128h]
  unsigned int v217; // [rsp+C8h] [rbp-128h]
  int v218; // [rsp+D4h] [rbp-11Ch]
  unsigned __int64 v219; // [rsp+D8h] [rbp-118h]
  unsigned int v220; // [rsp+D8h] [rbp-118h]
  char v221; // [rsp+E0h] [rbp-110h]
  unsigned __int8 v222; // [rsp+E0h] [rbp-110h]
  unsigned int v223; // [rsp+ECh] [rbp-104h]
  unsigned int v224; // [rsp+ECh] [rbp-104h]
  unsigned int v225; // [rsp+ECh] [rbp-104h]
  __int64 v226; // [rsp+F0h] [rbp-100h]
  int v227; // [rsp+F0h] [rbp-100h]
  unsigned int v228; // [rsp+F0h] [rbp-100h]
  int v229; // [rsp+F0h] [rbp-100h]
  unsigned __int64 v230; // [rsp+F8h] [rbp-F8h]
  unsigned int v231; // [rsp+100h] [rbp-F0h]
  __int64 v232; // [rsp+100h] [rbp-F0h]
  unsigned __int64 v233; // [rsp+108h] [rbp-E8h]
  int v234; // [rsp+110h] [rbp-E0h]
  unsigned int v235; // [rsp+110h] [rbp-E0h]
  unsigned int v236; // [rsp+110h] [rbp-E0h]
  int v237; // [rsp+114h] [rbp-DCh]
  char v238; // [rsp+114h] [rbp-DCh]
  unsigned int v239; // [rsp+118h] [rbp-D8h]
  unsigned int v240; // [rsp+118h] [rbp-D8h]
  char v241; // [rsp+11Eh] [rbp-D2h]
  char v242; // [rsp+11Fh] [rbp-D1h]
  _BYTE v243[14]; // [rsp+120h] [rbp-D0h] BYREF
  unsigned __int64 v244; // [rsp+130h] [rbp-C0h] BYREF
  char v245[8]; // [rsp+138h] [rbp-B8h] BYREF
  int v246; // [rsp+140h] [rbp-B0h]
  __int64 v247; // [rsp+144h] [rbp-ACh]
  unsigned int v248; // [rsp+158h] [rbp-98h]
  int v249; // [rsp+15Ch] [rbp-94h]
  unsigned int v250; // [rsp+160h] [rbp-90h]
  int v251; // [rsp+164h] [rbp-8Ch]
  unsigned __int64 v252; // [rsp+170h] [rbp-80h] BYREF
  unsigned __int64 v253; // [rsp+178h] [rbp-78h] BYREF
  unsigned int v254; // [rsp+180h] [rbp-70h]
  __int64 v255; // [rsp+1C0h] [rbp-30h]

  v12 = a1 + 75280;
  v255 = *(_QWORD *)slot___stack_chk_guard_a3e9fa8;
  v233 = a1;
  v202 = a1 + 75280;
  v219 = a3;
  v226 = a2;
  v13 = *(unsigned int *)(a1 + 124560);
  if ( *(_DWORD *)(a1 + 124560) )
  {
    v14 = a1 + 75408;
    SortRetailDeferredOperationRecords(a1 + 75408, a1 + 24 * v13 + 75408, *(unsigned int *)(a1 + 124560));
    if ( v13 == 1 )
    {
      v17 = 0;
    }
    else
    {
      v15 = (_DWORD *)(a1 + 75432);
      v16 = 1;
      v17 = 0;
      v18 = *(_DWORD *)(a1 + 75408) >> 30;
      do
      {
        v19 = *v15 >> 30;
        if ( v18 != v19 )
        {
          ProcessDeferredRendererOperations(v202, v14 + 24LL * v17, (unsigned int)v16 - v17);
          v17 = v16;
          v18 = v19;
        }
        ++v16;
        v15 += 6;
      }
      while ( v13 != v16 );
    }
    v12 = a1 + 75280;
    ProcessDeferredRendererOperations(v202, v14 + 24LL * v17, (unsigned int)v13 - v17);
    a3 = v219;
    *(_DWORD *)(a1 + 124560) = 0;
    *(_QWORD *)(a1 + 124568) = 0;
  }
  v20 = *(_QWORD *)(a2 + 8);
  v230 = v20;
  if ( *(_DWORD *)a3 == 1 )
  {
    if ( (*(_WORD *)(v20 + 16) & 0x1F80) == 0x980 )
    {
      v21 = *(_QWORD *)(a2 + 8);
      _R13D = *(_WORD *)(v20 + 12) & 0xFFF;
      v227 = *(_DWORD *)(a2 + 36);
      v234 = *(_DWORD *)(a2 + 32);
      v237 = *(_DWORD *)(a2 + 48);
      __asm { blsi    eax, r13d }
      v24 = _R13D * (*(_DWORD *)(a2 + 44) - v234);
      v25 = 31 - __lzcnt(_EAX);
      v26 = *(_QWORD *)(AdjacentComputeFirstProgram[v25] + 256);
      v211 = v26;
      plt_sceAgcDcbSetShRegistersIndirect_8f690d0(v12, *(_QWORD *)(v26 + 32), *(unsigned __int8 *)(v26 + 92));
      v27 = *(_QWORD *)(v21 + 56);
      *(_QWORD *)&v243[6] = *(_QWORD *)(v21 + 62);
      v28 = 4;
      *(_QWORD *)v243 = v27;
      if ( (unsigned int)v25 < 4 )
        v28 = (unsigned int)v25;
      v221 = v28;
      v243[7] = byte_9E80900[v28];
      *(_WORD *)v243 = (_R13D * (unsigned int)*(unsigned __int16 *)(v21 + 56)) >> v28;
      *(_WORD *)&v243[2] = *(_WORD *)(v21 + 58);
      BuildRetailTextureFormatAndTileDescription(&v252, v243, v243[7], *(unsigned __int16 *)(v21 + 14), 2);
      v252 = *(_QWORD *)(v21 + 24);
      EncodeConsoleImageDescriptor(v245, &v252);
      v231 = v24;
      v29 = (unsigned int)((v237 - v227) * v24);
      v30 = (*(_QWORD *)(a1 + 75304) - v29) & 0xFFFFFFFFFFFFFFF0LL;
      if ( v30 < *(_QWORD *)(a1 + 75296) + 4LL * *(unsigned int *)(a1 + 75328) || (*(_QWORD *)(a1 + 75304) = v30) == 0 )
      {
        DcbOutOfSpaceCallback(v245, v30, a1);
        v30 = (*(_QWORD *)(a1 + 75304) - v29) & 0xFFFFFFFFFFFFFFF0LL;
        if ( v30 < *(_QWORD *)(a1 + 75296) + 4LL * *(unsigned int *)(a1 + 75328) )
          v30 = 0;
        else
          *(_QWORD *)(a1 + 75304) = v30;
      }
      v215 = v30;
      v31 = 80LL
          * (unsigned int)((v30 - (__int64)RendererLegacyStorageBaseInput)
                         / (unsigned __int64)(unsigned int)CommandSegmentSize);
      ++*(_DWORD *)(*((_QWORD *)&RendererLegacyStorageBaseInput + 1) + v31 + 32);
      v244 = ((unsigned __int64)v30 >> 4) | ((unsigned __int64)((unsigned int)(v29 + 15) >> 4) << 44);
      if ( v237 != v227 )
      {
        v32 = *(_QWORD *)(v219 + 8);
        v33 = v237 - v227;
        v34 = v30;
        do
        {
          plt_memcpy_8f67840(v34, v32, v231);
          v34 += v231;
          v32 += *(unsigned int *)(v219 + 24);
          --v33;
        }
        while ( v33 );
      }
      a1 += 75280LL;
      v248 = (unsigned int)(_R13D * v234) >> v221;
      v249 = v227;
      v250 = v231;
      v251 = v237 - v227;
      a2 = (unsigned int)(unsigned __int8)(*(_BYTE *)(*(_QWORD *)(v211 + 40) + 20LL)
                                         + *(_WORD *)(**(_QWORD **)(v211 + 8) + 2LL))
         + 576;
      plt_sceAgcCbSetShRegisterRangeDirect_8f68f60(v202, a2, &v244, 14);
      *(_DWORD *)(v233 + 124712) = 0;
      a12 = *(unsigned int *)(*(_QWORD *)(v211 + 40) + 16LL);
      if ( (a12 & 1) != 0 )
      {
        a1 = v202;
        a2 = 1;
        plt_sceAgcCbDispatch_8f68f30(v202, 1, 1, 1);
      }
      v35 = *((_QWORD *)&RendererLegacyStorageBaseInput + 1);
      a3 = v233;
      v36 = 80LL
          * (unsigned int)((v215 - (__int64)RendererLegacyStorageBaseInput)
                         / (unsigned __int64)(unsigned int)CommandSegmentSize);
      v37 = (*(_DWORD *)(*((_QWORD *)&RendererLegacyStorageBaseInput + 1) + v36 + 32))-- == 1;
      if ( v37 )
      {
        v38 = v36 + v35;
        *(_QWORD *)(v38 + 64) = 0;
        **(_QWORD **)(v233 + 74112) = v38;
        v35 = v38 + 56;
        *(_QWORD *)(v233 + 74112) = v35;
        ++*(_DWORD *)(v233 + 74120);
      }
      *(_QWORD *)(v233 + 74680) |= 0x700002F0FFuLL;
      *(_QWORD *)(v233 + 24) = 0;
    }
    else
    {
      v52 = *(_QWORD *)(a3 + 16);
      v53 = a3;
      v54 = (*(_QWORD *)(a1 + 75304) - (unsigned int)v52) & 0xFFFFFFFFFFFFFFF0LL;
      if ( v54 < *(_QWORD *)(a1 + 75296) + 4LL * *(unsigned int *)(a1 + 75328) || (*(_QWORD *)(a1 + 75304) = v54) == 0 )
      {
        DcbOutOfSpaceCallback(a1, a2, a1);
        v54 = (*(_QWORD *)(a1 + 75304) - (unsigned int)v52) & 0xFFFFFFFFFFFFFFF0LL;
        if ( v54 < *(_QWORD *)(a1 + 75296) + 4LL * *(unsigned int *)(a1 + 75328) )
          v54 = 0;
        else
          *(_QWORD *)(a1 + 75304) = v54;
      }
      v55 = 80LL
          * (unsigned int)((v54 - (__int64)RendererLegacyStorageBaseInput)
                         / (unsigned __int64)(unsigned int)CommandSegmentSize);
      ++*(_DWORD *)(*((_QWORD *)&RendererLegacyStorageBaseInput + 1) + v55 + 32);
      plt_memcpy_8f67840(v54, *(_QWORD *)(v53 + 8), (unsigned int)v52);
      v56 = sub_8536770(*(_QWORD *)(a2 + 8), *(unsigned int *)(a2 + 56), &v252);
      a1 = v12;
      a2 = (*(_WORD *)(v230 + 14) & 0x12) != 0;
      plt_sceAgcDcbDmaData_8f690b0(v12, a2, 3, 0, *(_QWORD *)(v226 + 16) + v56, 3, 1, v54, v52, 1, 0, 1);
      v57 = v54 - RendererLegacyStorageBaseInput;
      a3 = v57 % (unsigned int)CommandSegmentSize;
      v35 = *((_QWORD *)&RendererLegacyStorageBaseInput + 1);
      v58 = 80LL * (unsigned int)(v57 / (unsigned int)CommandSegmentSize);
      v37 = (*(_DWORD *)(*((_QWORD *)&RendererLegacyStorageBaseInput + 1) + v58 + 32))-- == 1;
      if ( v37 )
      {
        a3 = v233;
        v59 = v58 + v35;
        *(_QWORD *)(v59 + 64) = 0;
        **(_QWORD **)(v233 + 74112) = v59;
        v35 = v59 + 56;
        *(_QWORD *)(v233 + 74112) = v35;
        ++*(_DWORD *)(v233 + 74120);
      }
    }
    goto reference___stack_chk_guard_26c1b5;
  }
  v232 = *(_QWORD *)(a3 + 8);
  v35 = *(_WORD *)(v20 + 16) & 0x1F80;
  v39 = *(_WORD *)(v232 + 16) & 0x1F80;
  if ( (_WORD)v35 == 2432 )
  {
    if ( v39 == 2432 )
    {
      LODWORD(v40) = 0;
      v239 = 0;
      v41 = *(_BYTE *)(v230 + 63);
      v42 = v41 - 70;
      v43 = v41;
      if ( (unsigned __int8)(v41 - 70) <= 0x1Du )
      {
        v44 = 1056997375;
        v239 = 0;
        v45 = _bittest(&v44, v42);
        v43 = *(_BYTE *)(v230 + 63);
        if ( v45 )
        {
          v239 = 2;
          v43 = byte_9E8D514[v42];
        }
      }
      v46 = 0;
      v47 = *(_BYTE *)(v232 + 63);
      v48 = MapRetailBufferViewFormat(v43, 2);
      v49 = 0;
      if ( (unsigned int)v48 <= 0xB6
        && (v40 = ClearFormatNumericConversionTable[(unsigned __int8)v48], v49 = v40, (unsigned int)v40 > 0x3C) )
      {
        v51 = v48;
      }
      else
      {
        v50 = ClearFormatEncodingLookupTable[(v49 & 0x3F) + 244];
        v51 = v48;
        if ( v50 )
          v51 = v50;
        if ( !(_DWORD)v40 )
          v51 = v50;
      }
      v194 = v48;
      v65 = v47 - 70;
      LODWORD(v66) = 0;
      v216 = 0;
      v212 = v51;
      v67 = v47;
      if ( (unsigned __int8)(v47 - 70) <= 0x1Du )
      {
        v68 = 1056997375;
        v216 = 0;
        v45 = _bittest(&v68, v65);
        v67 = v47;
        if ( v45 )
        {
          v216 = 2;
          v67 = byte_9E8D514[v65];
        }
      }
      a1 = v67;
      a2 = 2;
      v69 = MapRetailBufferViewFormat(v67, 2);
      v203 = v69;
      if ( (unsigned int)v69 <= 0xB6
        && (a3 = (unsigned __int8)v69,
            v66 = ClearFormatNumericConversionTable[(unsigned __int8)v69],
            v46 = v66,
            (unsigned int)v66 > 0x3C) )
      {
        v35 = (unsigned int)v69;
      }
      else
      {
        a3 = ClearFormatEncodingLookupTable[(v46 & 0x3F) + 244];
        v35 = (unsigned int)v69;
        if ( (_DWORD)a3 )
          v35 = (unsigned int)a3;
        if ( !(_DWORD)v66 )
          v35 = (unsigned int)a3;
      }
      if ( (_DWORD)v212 == (_DWORD)v35 )
      {
        v70 = *(_DWORD *)(v226 + 56);
        a12 = *(unsigned __int16 *)(v230 + 60);
        v71 = 1;
        v222 = *(_BYTE *)(v230 + 62);
        if ( v222 != 3 )
          v71 = *(unsigned __int16 *)(v230 + 60);
        v201 = v71;
        if ( v41 == 55 || v41 == 20 || v41 == 40 || (v72 = 0x100000, v41 == 118) )
        {
          v72 = 0x200000;
          if ( v41 != 20 )
            v72 = ((v41 == 118) << 20) + 0x100000;
        }
        a1 = v47;
        v73 = *(unsigned __int8 *)(v230 + 66);
        v178 = *(unsigned __int8 *)(v230 + 66);
        if ( v70 == -1 )
        {
          v75 = v201;
          v77 = *(_BYTE *)(v230 + 66);
          v78 = 0;
          v79 = v72;
        }
        else
        {
          v74 = v70 % (v73 * v201) % v73;
          v75 = 1;
          v76 = (unsigned __int16)(32 * (v70 % (v73 * v201) / v73))
              | (16 * (unsigned __int8)(v70 / (v73 * v201))) & 0x10;
          v77 = 1;
          v78 = v74 & 0xF | v76;
          v79 = 0x100000;
        }
        v80 = v79 & 0x100000;
        v81 = 1;
        v82 = v78 | ((v77 & 0xF) << 16) | (v75 << 21);
        v83 = *(_BYTE *)(v232 + 62);
        v84 = *(_DWORD *)(v219 + 56);
        v85 = *(_WORD *)(v232 + 60);
        if ( v83 != 3 )
          v81 = *(unsigned __int16 *)(v232 + 60);
        v86 = *(unsigned __int8 *)(v232 + 66);
        v87 = v82 | v80;
        v238 = *(_BYTE *)(v232 + 62);
        v205 = a1;
        if ( v84 == -1 )
        {
          v196 = 0;
        }
        else
        {
          v88 = v87;
          v89 = v84 % (v86 * v81);
          LOWORD(v81) = 1;
          v90 = v89 / v86;
          LOBYTE(v89) = v89 % v86;
          LOBYTE(v86) = 1;
          v91 = v89 & 0xF | (unsigned __int16)(32 * v90);
          v87 = v88;
          v83 = *(_BYTE *)(v232 + 62);
          v196 = v91;
        }
        v92 = v81 & 0x7FF;
        v193 = v87;
        a3 = v87 >> 21;
        v93 = v86 & 0xF;
        v189 = a3;
        v218 = HIWORD(v82) & 0xF;
        a2 = (unsigned int)(v93 * v92);
        if ( (_DWORD)a3 * v218 == (_DWORD)a2 )
        {
          v94 = (_DWORD)a3 * v218 == 1;
          LOBYTE(a3) = v222 == v83;
          if ( v189 == v92 && v218 == v93 )
          {
            LOBYTE(a3) = v94 | a3;
            if ( (_BYTE)a3 )
            {
              v241 = 1;
              v242 = 1;
              if ( (unsigned __int16)a12 < 2u || v222 >= 2u )
              {
                v242 = 1;
                if ( (unsigned __int16)a12 < 7u || v222 != 2 )
                  v242 = *(_BYTE *)(v230 + 69) >> 7;
              }
              if ( v85 >= 2u && v83 < 2u )
              {
                v95 = v232;
              }
              else
              {
                v95 = v232;
                if ( v85 < 7u || v83 != 2 )
                  v241 = *(_BYTE *)(v232 + 69) >> 7;
              }
              a1 = *(unsigned int *)(v226 + 36);
              v96 = *(_DWORD *)(v226 + 40);
              v198 = v78 & 0xF;
              v235 = *(_DWORD *)(v226 + 32);
              v97 = *(_DWORD *)(v226 + 48);
              v98 = *(_DWORD *)(v226 + 52);
              if ( *(_QWORD *)(v226 + 44) == __PAIR64__(a1, v235) && (v97 = *(_DWORD *)(v226 + 36), v98 == v96) )
              {
                v99 = 1;
                v228 = 0;
                v100 = (*(unsigned __int16 *)(v230 + 56) >> v198 == 0) + (*(unsigned __int16 *)(v230 + 56) >> v198);
                v101 = (*(unsigned __int16 *)(v230 + 58) >> v198 == 0) + (*(unsigned __int16 *)(v230 + 58) >> v198);
                if ( v222 == 3 )
                  v99 = ((unsigned int)a12 >> v198 == 0) + ((unsigned int)a12 >> v198);
                a1 = 0;
                v235 = 0;
              }
              else
              {
                v100 = *(_DWORD *)(v226 + 44) - v235;
                v101 = v97 - a1;
                v228 = *(_DWORD *)(v226 + 40);
                v99 = v98 - v96;
              }
              v102 = *(_DWORD *)(v219 + 32);
              a2 = *(unsigned int *)(v219 + 36);
              v200 = (v100 >> v239 == 0) + (v100 >> v239);
              v103 = v101 >> v239;
              v104 = *(_DWORD *)(v219 + 48);
              v199 = (v103 == 0) + v103;
              v192 = (v99 >> v239 == 0) + (v99 >> v239);
              v184 = v196 & 0xF;
              v105 = *(_DWORD *)(v219 + 44);
              a12 = *(unsigned int *)(v219 + 40);
              if ( *(_QWORD *)(v219 + 44) != __PAIR64__(a2, v102) )
                goto LABEL_95;
              v104 = *(_DWORD *)(v219 + 36);
              if ( (_DWORD)a12 == *(_DWORD *)(v219 + 52) )
              {
                a12 = v196 & 0xF;
                v223 = 0;
                v220 = 0;
                v106 = (*(unsigned __int16 *)(v95 + 56) >> v184 == 0) + (*(unsigned __int16 *)(v95 + 56) >> v184);
                v107 = (*(unsigned __int16 *)(v95 + 58) >> v184 == 0) + (*(unsigned __int16 *)(v95 + 58) >> v184);
                a2 = 0;
              }
              else
              {
LABEL_95:
                v223 = *(_DWORD *)(v219 + 40);
                v220 = *(_DWORD *)(v219 + 32);
                v106 = v105 - v102;
                v107 = v104 - a2;
              }
              LOBYTE(a12) = v222 == 2;
              v108 = (v106 >> v216 == 0) + (v106 >> v216);
              a3 = (v107 >> v216 == 0) + (v107 >> v216);
              if ( (v218 == 1 || v222 != 2) && (v184 == 0 || v83 != 2) )
              {
                LOBYTE(a12) = (v198 != 0) & a12;
                if ( !(_BYTE)a12 && v199 == (_DWORD)a3 && v200 == v108 )
                {
                  v185 = v78;
                  v179 = a1;
                  v209 = a2;
                  if ( v41 == 118 || v41 == 20 )
                  {
                    v109 = 4;
                    v110 = 128;
                    v111 = 1;
                    if ( v205 == 20 )
                    {
                      v112 = v232;
LABEL_115:
                      v206 = (unsigned int)v35;
                      v113 = (v238 != 3) + 3;
                      if ( v238 == 2 )
                        v113 = 2;
                      if ( v241 )
                        v113 = v238 == 2;
                      v114 = 5 * v113;
                      v115 = (v222 != 3) + 3;
                      if ( v222 == 2 )
                        v115 = 2;
                      if ( v242 )
                        v115 = v222 == 2;
                      v116 = v12;
                      v177 = g_copySubresourceTexturePrograms[25 * v115 + v109 + v114];
                      v117 = *(_QWORD *)(v177 + 256);
                      v118 = *(_QWORD *)(v117 + 32);
                      v181 = v117;
                      plt_sceAgcDcbSetShRegistersIndirect_8f690d0(v12, v118, *(unsigned __int8 *)(v117 + 92));
                      _R15 = (*(_QWORD *)(v233 + 75304) - v110) & 0xFFFFFFFFFFFFFFFCLL;
                      if ( _R15 < *(_QWORD *)(v233 + 75296) + 4LL * *(unsigned int *)(v233 + 75328)
                        || (*(_QWORD *)(v233 + 75304) = _R15) == 0 )
                      {
                        DcbOutOfSpaceCallback(v116, v118, v233);
                        _R15 = (*(_QWORD *)(v233 + 75304) - v110) & 0xFFFFFFFFFFFFFFFCLL;
                        if ( _R15 < *(_QWORD *)(v233 + 75296) + 4LL * *(unsigned int *)(v233 + 75328) )
                          _R15 = 0;
                        else
                          *(_QWORD *)(v233 + 75304) = _R15;
                      }
                      if ( v111 )
                      {
                        v120 = *(_QWORD *)(v230 + 40);
                        v121 = HIDWORD(v194);
                        if ( v120 )
                        {
                          _RAX = *(_QWORD *)(v120 + 24);
                          __asm
                          {
                            vmovups ymm0, ymmword ptr [rax]
                            vmovups ymmword ptr [r15], ymm0
                          }
                        }
                        else
                        {
                          v124 = *(_QWORD *)(v230 + 24);
                          BuildRetailTextureFormatAndTileDescription(
                            &v252,
                            v230 + 56,
                            *(unsigned __int8 *)(v230 + 63),
                            *(unsigned __int16 *)(v230 + 14),
                            *(unsigned __int16 *)(v230 + 76));
                          v252 = v124;
                          EncodeConsoleImageDescriptor(_R15, &v252);
                          LOWORD(v121) = WORD2(v194);
                        }
                        v125 = *(_QWORD *)(_R15 + 4);
                        v126 = *(_QWORD *)(_R15 + 12);
                        v127 = v121 & 0xFFF | v126 & 0xFFFFFFFFFFFFF000LL;
                        *(_QWORD *)(_R15 + 12) = v127;
                        v128 = ((unsigned int)v125 >> 30) + ((v125 >> 30) & 0x3FFC);
                        if ( v128 == -1 )
                          v128 = 0;
                        v129 = v128 << 30;
                        *(_QWORD *)(_R15 + 4) = (v129 | ((unsigned __int64)(v128 >> 2) << 32))
                                              + (((_DWORD)v212 << 20) & 0x1FF00000 | v125 & 0xF0003000200FFFFFLL)
                                              + (v125 & 0xFFFC00000000000LL);
                        if ( (v126 & 0xF0000000) == 0xA0000000 )
                        {
                          v127 = v126 & 0x1FFF00000000LL | v127 & 0xFFFFE000AFFFFFFFLL;
                          *(_QWORD *)(_R15 + 12) = v127;
                        }
                        __asm { vmovups xmm0, cs:PrimaryCompanionViewRequestSeed; PrimaryCompanionViewRequestSeed. Four dwords seed selector 2, starting mip 0, mip count 15 and starting layer 0. The output helper adds the remaining range and format fields before normalization. }
                        _RDX = &v244;
                        __asm { vmovups xmmword ptr [rdx], xmm0 }
                        v246 = 4095;
                        v247 = 0x200000000LL;
                        BuildRetailDefaultSampledTextureView(&v252, v230, &v244, v127, v129, 2684354560LL);
                        v132 = *(_DWORD *)(v230 + 84) & 0xFFFFFFF;
                        if ( (*(_DWORD *)(v230 + 87) & 0x1FFFFFF0) == 0 )
                          v132 = 0;
                        v252 = *(_QWORD *)(v230 + 24) + v132;
                        EncodeConsoleImageDescriptor(_R15 + 32, &v252);
                        _RBX = _R15 + 64;
                        v136 = *(_QWORD *)(v232 + 40);
                        v137 = HIDWORD(v203);
                        if ( v136 )
                        {
                          _RAX = *(_QWORD *)(v136 + 24);
                          __asm
                          {
                            vmovups ymm0, ymmword ptr [rax]
                            vmovups ymmword ptr [rbx], ymm0
                          }
                        }
                        else
                        {
                          v213 = *(_QWORD *)(v232 + 24);
                          BuildRetailTextureFormatAndTileDescription(
                            &v252,
                            v112 + 56,
                            *(unsigned __int8 *)(v232 + 63),
                            *(unsigned __int16 *)(v232 + 14),
                            *(unsigned __int16 *)(v232 + 76));
                          v252 = v213;
                          EncodeConsoleImageDescriptor(_R15 + 64, &v252);
                          v137 = HIDWORD(v203);
                        }
                        v140 = *(_QWORD *)(_R15 + 68);
                        v141 = *(_QWORD *)(_R15 + 76);
                        v142 = v137 & 0xFFF | v141 & 0xFFFFFFFFFFFFF000LL;
                        *(_QWORD *)(_R15 + 76) = v142;
                        v143 = ((unsigned int)v140 >> 30) + ((v140 >> 30) & 0x3FFC);
                        if ( v143 == -1 )
                          v143 = 0;
                        *(_QWORD *)(_R15 + 68) = ((v143 << 30) | ((unsigned __int64)(v143 >> 2) << 32))
                                               + (((_DWORD)v206 << 20) & 0x1FF00000 | v140 & 0xF0003000200FFFFFLL)
                                               + (v140 & 0xFFFC00000000000LL);
                        if ( (v141 & 0xF0000000) == 0xA0000000 )
                        {
                          v142 = v141 & 0x1FFF00000000LL | v142 & 0xFFFFE000AFFFFFFFLL;
                          *(_QWORD *)(_R15 + 76) = v142;
                        }
                        __asm { vmovups xmm0, cs:PrimaryCompanionViewRequestSeed; PrimaryCompanionViewRequestSeed. Four dwords seed selector 2, starting mip 0, mip count 15 and starting layer 0. The output helper adds the remaining range and format fields before normalization. }
                        _RDX = &v244;
                        __asm { vmovups xmmword ptr [rdx], xmm0 }
                        v246 = 4095;
                        v247 = 0x200000000LL;
                        BuildRetailDefaultSampledTextureView(&v252, v232, &v244, v142, v133, v134);
                        v145 = *(_DWORD *)(v232 + 84) & 0xFFFFFFF;
                        if ( (*(_DWORD *)(v232 + 87) & 0x1FFFFFF0) == 0 )
                          v145 = 0;
                        v252 = *(_QWORD *)(v232 + 24) + v145;
                        EncodeConsoleImageDescriptor(_R15 + 96, &v252);
                      }
                      else
                      {
                        CopyRetailTextureSampledViewDescriptor(
                          _R15,
                          v230,
                          v230 + 56,
                          v212 | v194 & 0xFFFFFFFF00000000LL,
                          v239);
                        CopyRetailTextureSampledViewDescriptor(
                          _R15 + 32,
                          v112,
                          v112 + 56,
                          v206 | v203 & 0xFFFFFFFF00000000LL,
                          v216);
                      }
                      LOBYTE(a12) = v238;
                      a3 = v209;
                      a2 = v220;
                      v252 = _R15;
                      if ( v193 >= 0x200000 && v218 )
                      {
                        v146 = v185 >> 5;
                        v186 = v185 >> 5;
                        v197 = v196 >> 5;
                        v182 = v235 >> v239;
                        v190 = v228 >> v239;
                        v183 = v179 >> v239;
                        v187 = v220 >> v216;
                        v188 = v209 >> v216;
                        v191 = v223 >> v216;
                        v147 = 0;
                        v210 = v242 | (v222 == 2);
                        v195 = v241 | (v238 == 2);
                        v148 = 0;
                        do
                        {
                          v253 = __PAIR64__(v183, v182);
                          v149 = 4;
                          if ( v222 == 3 )
                          {
                            v254 = v190;
                            v149 = 5;
                          }
                          v150 = v149 | 2;
                          *((_DWORD *)&v252 + v149) = v187;
                          *((_DWORD *)&v252 + v149 + 1) = v188;
                          if ( (_BYTE)a12 == 3 )
                          {
                            *((_DWORD *)&v252 + v150) = v191;
                            v150 = v149 + 3;
                          }
                          v151 = v147 + v146;
                          *((_DWORD *)&v252 + v150) = v198;
                          v152 = v150 + 2;
                          *((_DWORD *)&v252 + v150 + 1) = v184;
                          v207 = v147 + v146 + 2 * ((v147 + v146) / 6);
                          if ( v210 )
                          {
                            v153 = v147 + v146 + 2 * ((v147 + v146) / 6);
                            if ( v242 )
                              v153 = v147 + v146;
                            *((_DWORD *)&v252 + v152) = v153;
                            v152 = v150 + 3;
                          }
                          v180 = v147;
                          v154 = v147 + v197;
                          if ( v195 )
                          {
                            v155 = v147 + v197 + 2 * ((v147 + v197) / 6);
                            v156 = v152;
                            if ( v241 )
                              v155 = v147 + v197;
                            ++v152;
                            *((_DWORD *)&v252 + v156) = v155;
                          }
                          v224 = v147 + v197 + 2 * ((v147 + v197) / 6);
                          a2 = v148 | 0x240;
                          plt_sceAgcCbSetShRegisterRangeDirect_8f68f60(v202, a2, (char *)&v252 + 4 * v148, v152 - v148);
                          a12 = *(unsigned int *)(*(_QWORD *)(v181 + 40) + 16LL);
                          if ( (a12 & 1) != 0 )
                          {
                            a2 = v200;
                            plt_sceAgcCbDispatch_8f68f30(v202, v200, v199, v192);
                          }
                          if ( v218 != 1 )
                          {
                            v157 = v207;
                            LODWORD(a2) = v198 + 1;
                            v158 = 1 - v218;
                            v159 = v191;
                            LODWORD(a12) = v188;
                            v160 = v187;
                            v161 = v183;
                            LODWORD(a3) = v182;
                            v162 = v192 - (v192 >> 1);
                            v163 = v199 - (v199 >> 1);
                            if ( v242 )
                              v157 = v151;
                            v164 = v200 - (v200 >> 1);
                            v208 = v157;
                            v165 = v224;
                            if ( v241 )
                              v165 = v154;
                            v166 = v184 + 1;
                            v225 = v165;
                            v167 = v190;
                            do
                            {
                              v168 = v167 >> 1;
                              v229 = v158;
                              LODWORD(v253) = (unsigned int)a3 >> 1;
                              v204 = v161 >> 1;
                              HIDWORD(v253) = v161 >> 1;
                              v169 = 4;
                              v236 = (unsigned int)a3 >> 1;
                              if ( v222 == 3 )
                              {
                                v169 = 5;
                                v254 = v168;
                              }
                              v214 = v168;
                              v170 = v160 >> 1;
                              v171 = (unsigned int)a12 >> 1;
                              v159 >>= 1;
                              v172 = v169 | 2;
                              *((_DWORD *)&v252 + v169) = v170;
                              *((_DWORD *)&v252 + v169 + 1) = v171;
                              if ( v238 == 3 )
                              {
                                *((_DWORD *)&v252 + v172) = v159;
                                v172 = v169 + 3;
                              }
                              v173 = v172 + 2;
                              *((_DWORD *)&v252 + v172) = a2;
                              *((_DWORD *)&v252 + v172 + 1) = v166;
                              if ( v210 )
                              {
                                *((_DWORD *)&v252 + v173) = v208;
                                v173 = v172 + 3;
                              }
                              v240 = v171;
                              v217 = v170;
                              if ( v195 )
                              {
                                v174 = v173++;
                                *((_DWORD *)&v252 + v174) = v225;
                              }
                              plt_sceAgcCbSetShRegisterRangeDirect_8f68f60(v202, 578, &v253, v173 - 2);
                              if ( (*(_DWORD *)(*(_QWORD *)(v181 + 40) + 16LL) & 1) != 0 )
                                plt_sceAgcCbDispatch_8f68f30(v202, v164, v163, v162);
                              a12 = v240;
                              v160 = v217;
                              v161 = v204;
                              a3 = v236;
                              ++v166;
                              v164 = (v164 >> 1) + (v164 & 1);
                              v163 = (v163 >> 1) + (v163 & 1);
                              a2 = (unsigned int)(a2 + 1);
                              v162 = (v162 >> 1) + (v162 & 1);
                              v167 = v214;
                              ++v158;
                            }
                            while ( v229 != -1 );
                          }
                          v146 = v186;
                          LOBYTE(a12) = v238;
                          v148 = 2;
                          v147 = v180 + 1;
                        }
                        while ( v180 + 1 != v189 );
                      }
                      a1 = v233;
                      *(_QWORD *)(v233 + 74680) |= 0x700002F0FFuLL;
                      *(_QWORD *)(v233 + 24) = v177;
                      v35 = v230;
                      *(_DWORD *)(v233 + 124712) = 0;
                      if ( (*(_BYTE *)(v230 + 14) & 0x40) != 0 && (*(_DWORD *)(v230 + 90) & 0x3FFFFFE0) != 0 )
                      {
                        v175 = *(_DWORD *)(v230 + 84) & 0xFFFFFFF;
                        a3 = v230;
                        v35 = v175 | (*(_DWORD *)(v230 + 87) >> 4) & 0x1FFFFFFu;
                        if ( v175 | (*(_DWORD *)(v230 + 87) >> 4) & 0x1FFFFFF )
                        {
                          if ( (unsigned __int16)(*(_WORD *)(v230 + 18) - 1) < (unsigned __int16)RendererResourceRegistryCapacity )
                          {
                            *(_BYTE *)(v233 + 74020) = 1;
                            RecordResourceAccessBookkeeping(
                              v233,
                              0,
                              v230,
                              ((unsigned __int64)(unsigned __int16)((v178 << 12) | v201 & 0xFFF) << 32)
                            | v193 ^ 0x100000,
                              143);
                            a3 = v230;
                            a1 = v233;
                          }
                          a2 = a3;
                          DrawAgcToolkitPrimitivePass(a1, a3, v193 ^ 0x100000);
                          a3 = v230;
                          if ( (unsigned __int16)(*(_WORD *)(v230 + 18) - 1) < (unsigned __int16)RendererResourceRegistryCapacity )
                          {
                            a2 = 0;
                            *(_BYTE *)(a1 + 74020) = 1;
                            RecordResourceAccessBookkeeping(
                              a1,
                              0,
                              v230,
                              ((unsigned __int64)(unsigned __int16)((v178 << 12) | v201 & 0xFFF) << 32)
                            | v193 ^ 0x100000,
                              153);
                          }
                          *(_QWORD *)(a1 + 124716) = 0;
                        }
                      }
                      goto reference___stack_chk_guard_26c1b5;
                    }
                    v112 = v232;
                    if ( v205 == 118 )
                      goto LABEL_115;
                  }
                  else
                  {
                    v112 = v232;
                    if ( v41 <= 0 )
                    {
                      v109 = -1;
                      goto LABEL_114;
                    }
                  }
                  v109 = engine_format_components_table[(unsigned __int8)(v41 - 1)] - 1;
LABEL_114:
                  v110 = 64;
                  v111 = 0;
                  goto LABEL_115;
                }
              }
            }
          }
        }
      }
    }
  }
  else if ( v39 != 2432 )
  {
    v60 = sub_8536770(v230, *(unsigned int *)(a2 + 56), &v244);
    v61 = sub_8536770(v232, *(unsigned int *)(v219 + 56), v243);
    v62 = *(_QWORD *)(v219 + 24);
    if ( v62 == -1 )
    {
      LODWORD(v62) = *(_DWORD *)v243;
      if ( (unsigned int)v244 < *(_DWORD *)v243 )
        LODWORD(v62) = v244;
    }
    v63 = *(_QWORD *)(qword_E3BE218 + 256);
    v64 = (unsigned __int64)(((unsigned int)&loc_FFFFEB + 5) & (unsigned int)v62) << 40;
    v252 = v64 | ((unsigned __int64)(*(_QWORD *)(v219 + 16) + v61) >> 4);
    v253 = v64 | ((unsigned __int64)(*(_QWORD *)(a2 + 16) + v60) >> 4);
    plt_sceAgcDcbSetShRegistersIndirect_8f690d0(v12, *(_QWORD *)(v63 + 32), *(unsigned __int8 *)(v63 + 92));
    a1 = v12;
    a2 = (unsigned int)(unsigned __int8)(*(_BYTE *)(*(_QWORD *)(v63 + 40) + 20LL)
                                       + *(_WORD *)(**(_QWORD **)(v63 + 8) + 2LL))
       + 576;
    plt_sceAgcCbSetShRegisterRangeDirect_8f68f60(v12, a2, &v252, 4);
    a12 = *(unsigned int *)(*(_QWORD *)(v63 + 40) + 16LL);
    if ( (a12 & 1) != 0 )
    {
      a1 = v12;
      a2 = (((unsigned int)(v62 + 15) >> 4) + 63) >> 6;
      plt_sceAgcCbDispatch_8f68f30(v12, a2, 1, 1);
    }
    v35 = v233;
    *(_QWORD *)(v233 + 74680) |= 0x700002F0FFuLL;
    *(_QWORD *)(v233 + 24) = 0;
    *(_DWORD *)(v233 + 124712) = 0;
  }
reference___stack_chk_guard_26c1b5:
  result = *(_QWORD *)slot___stack_chk_guard_a3e9fa8;
  if ( *(_QWORD *)slot___stack_chk_guard_a3e9fa8 != v255 )
  {
    plt___stack_chk_fail_8f68a00(a1, a2, a3, v35, a12, *(double *)_XMM0.m128_u64, a5, a6, a7, a8, a9, a10);
    BUG();
  }
  return result;
}
