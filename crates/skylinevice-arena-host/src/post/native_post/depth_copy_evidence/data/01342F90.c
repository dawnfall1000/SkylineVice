// function 01342F90..01343389 MapRetailBufferViewFormat
// comment: rmap r63: rmap[buffer|verified] grcore.buffer: Map engine selector to console buffer format and routing (evidence: Callers 0135E293 and 014CA553 use returned format/routing; structured tag 2D may select default in caller) | rmap[sweep-10|verified] grcore.buffer: Maps engine buffer-view format; sampled R16 and unsigned 32-bit cases are labeled at 01342FBD/01343306. (evidence: in 0012B2B3 from 00129BB0 FlushRetailPendingDrawState; in 0021981D from 00219770 BuildRetailTextureFormatAndTileDescription; FDE 09948F48 end 01343389)
// callers:
//   0012B2B3 in FlushRetailPendingDrawState (00129BB0)
//   0021981D in BuildRetailTextureFormatAndTileDescription (00219770)
//   002569ED in sub_256950 (00256950)
//   0026AE29 in RendererCopyRegion (0026A900)
//   0026B18B in RendererCopyRegion (0026A900)
//   013419AA in RebuildRetailStreamedTextureView (0133FEE0)
//   01342EB2 in sub_1342DE0 (01342DE0)
//   0135824B in sub_1357CF0 (01357CF0)
//   0135E293 in EncodeRetailRawBufferViewSlot (0135E150)
//   0137534F in UploadAndBindTransientTypedBufferViewAcb (01374F10)
//   014CA553 in CreateRetailBufferViewDescriptor (014CA270)
//   06408561 in RegisterRetailRtGeometrySet (064060F0)
//   08516E8C in BuildRetailDefaultSampledTextureView (08516CB0)
//   0851763E in BuildColorTargetViewDescriptor (08517340)
//   08517C50 in BuildDepthTargetViewDescriptor (08517A80)
//   0854F144 in sub_854F070 (0854F070)
//   0854FE2D in sub_854FDC0 (0854FDC0)
// rmap r63: rmap[buffer|verified] grcore.buffer: Map engine selector to console buffer format and routing (evidence: Callers 0135E293 and 014CA553 use returned format/routing; structured tag 2D may select default in caller)
// rmap[sweep-10|verified] grcore.buffer: Maps engine buffer-view format; sampled R16 and unsigned 32-bit cases are labeled at 01342FBD/01343306. (evidence: in 0012B2B3 from 00129BB0 FlushRetailPendingDrawState; in 0021981D from 00219770 BuildRetailTextureFormatAndTileDescription; FDE 09948F48 end 01343389)
__int64 __fastcall MapRetailBufferViewFormat(int a1, unsigned int a2)
{
  __int64 result; // rax
  __int64 v3; // rax
  __int64 v4; // rax
  __int64 v5; // rax
  __int64 v6; // rax
  __int64 v7; // rax
  __int64 v8; // rax
  __int64 v9; // rax
  __int64 v10; // rax
  __int64 v11; // rax

  result = 0;
  switch ( a1 )
  {
    case 2:
      return 0xFAC0000004DLL;
    case 3:
      return 0xFAC0000004BLL;
    case 4:
      return 0xFAC0000004CLL;
    case 6:
      return 0x3AC0000004ALL;
    case 7:
      return 0x3AC00000048LL;
    case 8:
      return 0x3AC00000049LL;
    case 10:
      return 0xFAC00000047LL;
    case 11:
      v9 = 0xFAC00000032LL;
      return v9 + 15;
    case 12:
      v8 = 0xFAC00000032LL;
      return v8 + 19;
    case 13:
      return 0xFAC00000042LL;
    case 14:
      return 0xFAC00000046LL;
    case 16:
      return 0x22C00000040LL;
    case 17:
      return 0x22C0000003ELL;
    case 18:
      return 0x22C0000003FLL;
    case 20:
    case 40:
    case 41:
      return 0x20400000016LL;
    case 21:
      return 0xF2E00000032LL;
    case 22:
      v5 = 0xFAC00000032LL;
      goto LABEL_40;
    case 24:
      return 0xFAC00000032LL;
    case 25:
      v11 = 0xFAC00000032LL;
      goto LABEL_55;
    case 26:
      return 0x3AC00000024LL;
    case 28:
      v3 = 0xFAC00000032LL;
      goto LABEL_61;
    case 29:
      v7 = 0xFAC00000032LL;
      goto LABEL_19;
    case 30:
      v6 = 0xFAC00000032LL;
      return v6 + 10;
    case 31:
      return 0xFAC00000039LL;
    case 32:
      v4 = 0xFAC00000032LL;
      return v4 + 11;
    case 34:
      v9 = 0x22C0000000ELL;
      return v9 + 15;
    case 35:
      return 0x22C00000017LL;
    case 36:
      return 0x22C0000001BLL;
    case 37:
      v6 = 0x22C0000000ELL;
      return v6 + 10;
    case 38:
      return 0x22C0000001CLL;
    case 42:
      return 0x20400000014LL;
    case 43:
      v8 = 0x20400000002LL;
      return v8 + 19;
    case 49:
      return 0x22C0000000ELL;
    case 50:
      return 0x22C00000012LL;
    case 51:
      v5 = 0x22C0000000ELL;
      goto LABEL_40;
    case 52:
      return 0x22C00000013LL;
    case 54:
      v4 = 0x20400000002LL;
      return v4 + 11;
    case 55:
    case 56:
    case 118:
      return 0x20400000007LL;
    case 57:
      return 0x2040000000BLL;
    case 58:
      v3 = 0x20400000002LL;
      goto LABEL_61;
    case 59:
      v6 = 0x20400000002LL;
      return v6 + 10;
    case 61:
      v10 = 516;
      if ( a2 != 2 )
        v10 = a2;
      v5 = v10 << 32;
LABEL_40:
      result = v5 + 1;
      break;
    case 62:
      result = 0x20400000005LL;
      break;
    case 63:
      result = 0x20400000002LL;
      break;
    case 64:
      v11 = 0x20400000002LL;
LABEL_55:
      result = v11 | 4;
      break;
    case 65:
      result = 0x80000000001LL;
      break;
    case 67:
      result = 0x3AC00000084LL;
      break;
    case 71:
      result = 0xFAC000000A9LL;
      break;
    case 72:
      result = 0xFAC000000AALL;
      break;
    case 74:
      result = 0xFAC000000ABLL;
      break;
    case 75:
      result = 0xFAC000000ACLL;
      break;
    case 77:
      result = 0xFAC000000ADLL;
      break;
    case 78:
      result = 0xFAC000000AELL;
      break;
    case 80:
      result = 0x204000000AFLL;
      break;
    case 81:
      result = 0x204000000B0LL;
      break;
    case 83:
      result = 0x22C000000B1LL;
      break;
    case 84:
      result = 0x22C000000B2LL;
      break;
    case 85:
      result = 0x32E00000085LL;
      break;
    case 86:
      result = 0xF2E00000086LL;
      break;
    case 87:
      v3 = 0xF2E00000032LL;
LABEL_61:
      result = v3 + 6;
      break;
    case 91:
      v7 = 0xF2E00000032LL;
LABEL_19:
      result = v7 + 80;
      break;
    case 95:
      result = 0x3AC000000B3LL;
      break;
    case 96:
      result = 0x3AC000000B4LL;
      break;
    case 98:
      result = 0xFAC000000B5LL;
      break;
    case 99:
      result = 0xFAC000000B6LL;
      break;
    case 115:
      result = 0xF2E00000088LL;
      break;
    case 127:
      result = 0xB2400000089LL;
      break;
    default:
      return result;
  }
  return result;
}
