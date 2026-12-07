"""r52-u4 outputs: census/r52-gates-u4.tsv and ida-queue-r52-u4.json (byte-pinned).

Run: py -3.12 -B tools/census/r52_u4/gen.py   (after sf_decl.py exits 0)
"""
import json
import sys

sys.path.insert(0, __file__.rsplit('r52_u4', 1)[0])
from r52_u4.elf import read  # noqa: E402

T = 'D:/SkylineVice/target/'
ROOT = '0113D118 RenderRetailRegularUiPass'
HDR = 'pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note'.split()

# (site, function, kind, owner, condition, stock_evidence, obs, status, note)
ROWS = [
    ('0x01A20E72', 'ctx+121D0 vertex binding of every Scaleform draw', 'reader', 'ui/startup_menu_vertex_decl.rs read_declaration (via startup_menu_providers key_from_spec)',
     'always on a Scaleform draw (VertexFormat change)', '01A20E4C..01A20E72 store [[[HAL+2578h]+10h]+10h]; 01A24083/01A240A4 -> 0252B410 -> 0252B590 (0252B51E); flush 0012A198 reads record+120h',
     'static', 'closed', 'ctx+121D0 is the 0252B590 declaration record (vtable 0A295D80, +54 count, +55 flags, +118 words -> +20F0), not a stride/[offset,code] recipe. Provider read_recipe misread every Scaleform and im draw (stride = vtable low dword); replaced by semantic resolution through sv_shader authored_attributes + vk_formats.'),
    ('0x01A21276', '0x1005 colour (loc1) and factor (loc2) vertex fields', 'reader', 'startup_menu_vertex_decl.rs kind_inputs/vertex_inputs',
     'selector 0x1005 -> 1A27FA0 index 1E5 -> VS#29 desc 09EDD3C8', 'VS desc attrs acolor(6,0,1C,@0) afactor(6,1,1C,@4) pos(0,0,10,@8); words 60000E06/64008E0E/00010800; MapVertexFormat stride 16',
     'static', 'closed', 'Loc1 = semantic 24 RGBA8 UNORM @0, loc2 = semantic 25 RGBA8 UNORM @4, loc0 = semantic 0 RG32F @8, stride 16 (tools/census/r52_u4/sf_decl.py). Supersedes the witness request.'),
    ('0x01A21276', '0x100e colour (loc1) and factor (loc2) vertex fields', 'reader', 'startup_menu_vertex_decl.rs kind_inputs/vertex_inputs',
     'selector 0x100e -> index 1EE -> VS#181 desc 09EE3C48 (flags 8 batch)', 'same words as 0x1005; batch format inserts 10421h at factor+2 (00515DB4), stride 16',
     'static', 'closed', 'factor.z = UNORM8 batch-index byte (factor offset+2). check_batch_rows now decodes the UNORM8 byte (was float32x4-only) and refuses a byte whose neighbouring f32 values select another row.'),
    ('0x01A21276', '0x40006 factor vertex field (loc1)', 'reader', 'startup_menu_vertex_decl.rs kind_inputs/vertex_inputs',
     'selector 0x40006 -> index 67C -> VS#10 desc 09EDC6B8 (desc type 40002)', 'attrs afactor(6,0,1C,@0) pos(0,0,10,@4); words 60000E06/00008800; stride 12',
     'static', 'closed', 'Factor is semantic 24 (index 0) here, not 25. Position @4.'),
    ('0x01A20E72', 'Scaleform engine recipe -> variant pipeline key', 'reader', 'startup_menu_providers key_from_spec',
     'variant passes', 'see 01A20E72 row', 'static', 'closed', 'Semantic join on the bound declaration words replaces the empty VARIANT_ATTR_CODES gate; compact Scaleform codes no longer read. Unproved formats/semantics still refuse with the word dump.'),
    ('0x01A20E72', 'Scaleform VS54 VVertexEAlpha', 'reader', 'startup_menu_providers key_from_spec', 'selector 0x1005', 'VS desc 09EDD3C8', 'static', 'closed', 'Locations 0/1/2 = semantics 0/24/25.'),
    ('0x01A20E72', 'Scaleform VS106 VBatchVertexCxformEAlpha', 'reader', 'startup_menu_providers key_from_spec', 'selector 0x100e', 'VS desc 09EE3C48', 'static', 'closed', 'Locations 0/1/2 = semantics 0/24/25; z of loc2 is the batch byte.'),
    ('0x01A20E72', 'Scaleform VS48 VTexTGCxformDither', 'reader', 'startup_menu_providers key_from_spec', 'selector 0x40006', 'VS desc 09EDC6B8', 'static', 'closed', 'Locations 0/1 = semantics 0/24.'),
    ('0x01A21276', 'SF_Solid / SF_TexTG position input', 'reader', 'startup_menu_providers key_from_spec + startup_reader_pipelines vertex_input',
     'types 0x800000 / 2 (VS desc 09EEE988 / 09EDC608)', 'word 00000800 = semantic 0 RG32F @0, stride 8', 'static', 'closed',
     'Same misread fixed on both providers (reader_pipelines edit is a separate shared-file commit). The 0x132 R16G16_SSCALED arm was unreachable: MapVertexFormat 0051580C forces position to F32 (0x162) and every VS desc declares fmt 0x10.'),
    ('0x01A21276', 'im (default_pos_cpv) vertex input', 'reader', 'startup_menu_providers key_from_spec + startup_reader_pipelines vertex_input',
     'im passes', 'record words {00000300, 60018E06, ..}: pos3 @0, RGBA8 @12, stride 24', 'static', 'closed', 'Declaration-derived; stride from the bound stream (must be 24).'),
    ('0x01A21276', '0x100e batch row table slot -> set0 binding0 STORAGE_BUFFER', 'producer', 'startup_menu_providers variant_inputs (A/C/F row slot)',
     'VS106 s[10:11]', 'SetUniform staging HAL+12B0h (01A206D7.., index = var+9 * batch item) uploaded at 01A20D9C..01A20DCA: 00090520(ctx, staging+min*4, (max-min)*16) -> 009308D0(ctx, slot=word[[HAL+2580h]+0Ah]>>2, buffer) which stores ctx+DAC0h[slot] and clears pending F size ctx+7080h[slot]',
     'static', 'witness', 'Producer identified (Scaleform uniform staging -> ring upload -> slot bind). Remaining: confirm which reader_draws table/slot that bind surfaces as at 0008DF30 (ctx+DAC0h is outside the A/F word tables the classifier reads) and the row count; witness ctx+DAC0h[slot] and word[[HAL+2580h]+0Ah] at 01A20DC5 on the first 0x100e draw.'),
    ('0x01A21276', '0x40006 typed draw inputs (clip rows, UV rows, cxform add/mul, dither layer, fill sampler)', 'producer', 'none (no VariantDraw publisher for 0x40006)',
     'selector 0x40006', 'same SetUniform staging/upload path as 0x100e (01A206D7 position rows; further SetUniform writes through the VS var table [[HAL+2568h]+18h] at 01A207B0.. and 01A20BC4)', 'static', 'open',
     'Publisher still missing: the rows live in HAL+12B0h staging at the VS/FS var offsets of desc 09EDC6B8/FS#17 09EF3388; a typed publisher at 01A20D9C can copy them from the staging by var descriptor instead of capturing console slots. Not implemented this round.'),
    ('0x01A21276', '0x40006 dither array slot -> set0 binding1 SAMPLED_IMAGE', 'producer', 'none', 'selector 0x40006', 'Table B 64x64 array', 'static', 'open', 'Unchanged: dither array producer not identified.'),
    ('0x0051544A', 'ScaleformMapVertexFormat (005157A0) single/batch formats', 'stock-safe', 'stock (kept)', 'per (fill, source format), cached in HAL+1228h',
     '005157EB..00515836 copy+convert pos to F32; 00515B1D.. desc-order layout; 00515DB4/0051605E batch index; 00516180 intern by content', 'static', 'closed', 'CPU-only engine format mapping; produces the VertexFormat whose Size is the stream stride. No console write.'),
    ('0x02FE28F3', 'ConvertVertices 0222A6F0 into mesh cache', 'stock-safe', 'stock (kept); destination owned by ui cache mirror', 'cache miss',
     '0222A6F0 per element: converter table 09F10E50 by usage, else byte copy of comps*size', 'static', 'closed', 'Pure CPU conversion into the mapped layout (source of the bytes the declaration describes).'),
    ('0x01A23A2F', 'pSysFormat lazy creation', 'stock-safe', 'stock (kept)', 'VertexFormat+10h == 0',
     '01A24083: alloc 30h, 0252B410(obj, VS desc), store at VertexFormat+10h', 'static', 'closed', 'CPU interner; first VS seeing a VertexFormat fixes its declaration (VertexFormats are interned by element content, so the mapped layouts above are distinct per variant).'),
]

IDA = [
    (0x005157A0, 'ScaleformMapVertexFormat', 'func', 'r52-u4: HAL MapVertexFormat(hal, fill, srcFormat, &single, &batch, &instanced). Copies source elements converting Pos to F32 (0051580C), lays shader-desc attributes out in desc order (afactor -> 2211h@+0, 1211h@+3, batch byte +2), batch format inserts 10421h (00515DB4/0051605E), interns via 00516180. Cache HAL+1228h.'),
    (0x00516180, 'InternScaleformVertexFormat', 'func', 'r52-u4: dedups by element content in pool HAL+11C8h; new entry via 03E2DF30, VertexFormat {Size@0 (aligned), pElements@8, pSysFormat@10h=0}.'),
    (0x0252B410, 'BuildScaleformSysVertexFormatFromVsDesc', 'func', 'r52-u4: ctor of the 30h system format. Packs each VS-desc attribute (+0Ch usage&7, +10h index&F, +14h fmt&3F, +18h offset&7F) into usage|index<<3|fmt<<7|off<<13|(usage*4+index)<<26 and stores 0252B590(words,n,0,0) at +10h (0252B51E). That record is what 01A20E72 binds at ctx+121D0.'),
    (0x01A27FA0, 'ScaleformShaderTypeToDescIndex', 'func', 'r52-u4: shader type -> index into 09EAAFD0 (u32 vs#, u32 fs#). 0x1005->1E5, 0x100E->1EE, 0x40006->67C, 2->2, 0x800000->6E1.'),
    (0x09EDAFC0, 'k_scaleformVertexShaderDescs', 'data', 'r52-u4: VS desc pointer table (index = 09EAAFD0[i].vs). Desc: +0 type, +8 flags, +10h/+18h binaries, +20h attr count (byte), +28h attrs[] 20h each {name, Attr, usage, index, fmt, offset}.'),
    (0x09ED9C60, 'k_scaleformFragmentShaderDescs', 'data', 'r52-u4: FS desc pointer table (index = 09EAAFD0[i].fs).'),
    (0x09EDD3C8, 'k_sfVsDesc_VertexEAlpha_1005', 'data', 'r52-u4: VS#29; acolor(6,0,1C,@0) afactor(6,1,1C,@4) pos(0,0,10,@8) -> words 60000E06 64008E0E 00010800, stride 16.'),
    (0x09EE3C48, 'k_sfVsDesc_BatchVertexCxformEAlpha_100E', 'data', 'r52-u4: VS#181 (flags 8); same words as 0x1005; batch byte at factor+2.'),
    (0x09EDC6B8, 'k_sfVsDesc_TexTGFactor_40002', 'data', 'r52-u4: VS#10 used by selector 0x40006; afactor(6,0,1C,@0) pos(0,0,10,@4) -> words 60000E06 00008800, stride 12.'),
    (0x01A20E72, None, 'comment', 'r52-u4: ctx+121D0 = [[[HAL+2578h]+10h]+10h] = 0252B590 declaration record (not a stride/pairs recipe).'),
    (0x01A24083, None, 'comment', 'r52-u4: VertexFormat.pSysFormat == 0: build system format from the current VS desc (0252B410) and cache it on the VertexFormat.'),
    (0x01A20D9C, None, 'comment', 'r52-u4: uniform upload of the VS register range [min,max) from staging HAL+12B0h: 00090520 ring copy, 009308D0 bind slot word[[HAL+2580h]+0Ah]>>2 (ctx+DAC0h[slot]). 0x100e batch rows come from here.'),
]


def main():
    with open(T + 'census/r52-gates-u4.tsv', 'w', encoding='utf-8', newline='\n') as f:
        f.write('\t'.join(HDR) + '\n')
        for r in ROWS:
            f.write('\t'.join(('u4', ROOT) + r) + '\n')
    items = []
    for va, name, kind, comment in IDA:
        b = read(va, 8)
        assert len(b) == 8, hex(va)
        items.append({'va': '0x%08X' % va, 'name': name, 'kind': kind, 'expected_bytes': b.hex(), 'comment': comment})
    with open(T + 'ida-queue-r52-u4.json', 'w', encoding='utf-8') as f:
        json.dump({'package': 'r52-u4', 'note': 'ELF VA; expected_bytes = original ELF bytes at va. Preserve existing names (00513D50 ProcessRetailUiOrderedPrimitiveRing, 0222A6F0 ConvertRetailUiVertexRecipe, 0252B590 InternRetailImBufferRecipeWords, 09EAAFD0 k_retailUiMaterialStageRecipePairs): add roles as repeatable comments only.', 'items': items}, f, indent=1)
    from collections import Counter
    print(len(ROWS), 'rows', Counter(r[7] for r in ROWS), len(items), 'ida items')


if __name__ == '__main__':
    main()
