"""Write target/census/r55-gates-n5.tsv (r55-n5 main-menu content ledger rows, master columns)."""
import csv
import sys

COLS = ['pkg', 'root', 'site_elf', 'function', 'kind', 'owner', 'condition', 'stock_evidence',
        'observed_or_static', 'fix_status', 'note']
R = 'main-menu content (ordered UI 01751090)'
ROWS = [
    ['n5', R, '01751090', 'PublishRetailOrderedUiRecordBank', 'record-publish', 'stock CPU (no native owner needed)',
     'walks layer list [0AFAA0B0] and calls layer vtable +0xC8 per layer',
     'direct-call closure 67 functions, no AGC/VideoOut/Ampr import; record builders 051DB0B0, 051E2B80, 051D80E0, 051DD060, 051E40B0 enumerated; inserters 03828040 (4 callers) and remover 02752AF0 (5 callers) complete',
     'static', 'closed', 'Producer map of the ordered UI bank is complete: 5 layer families (movie base 0A318638, movie M/N 0A318878/0A3189D8, video 0A318338/0A318438, im Y 0A318538, im W 0A318B38) and 6 record vtables (0A31D7A8, 0A31D808, 0A31D888, 0A31D8E8, 0A31D968, 0A31D9C8). CPU-only copy; console work is in the record draws below. Inserter 03828040 is also CPU-only (closure 12 functions): sorted insert under lock 0AFAA090, record order = layer+0x48 (<=9999 drawn before, >=10000 after the HDR composite in 018E4600); a record draws only with +0x10 == 1 and +0x11 == 0. docs/engine/ps5-main-menu-content.md.'],
    ['n5', R, '01C8E512', 'UpdateRetailUiMovieLayerCreateMovie (01C8E250)', 'identity', 'witness bp5550',
     'state 0 with no controller: name = [layer+0xB8] hashed by 021FBD60',
     'name pointer loaded at 01C8E4DF (mov rsi,[r12+0xB8]); bytes match ELF, stock and integrated PE', 'static', 'witness',
     'Exact live value: string at RSI at ELF 01C8E512 (PE 01C9E512) and vptr [R12] on each movie layer creation; the one created when the menu becomes active is the main-menu movie. Profile target/census/r55-n5-witness.cdb.'],
    ['n5', R, '02F9EDC0', 'AttachRetailUiMovieLayerToOwner', 'identity', 'witness bp5552',
     'owner+0x1C0 C string copied to layer+0xB8; owner+0x1C8 order',
     'owners are parser types (registrations 03B09EB0, 03B09E40; ctors 02F976A0, 02F98130) loaded from platform:/data/ui data; RPF9 TOCs are encrypted on disk (data.rpf, common.rpf), so the owner record cannot be read statically', 'static', 'witness',
     'Exact live value: string at [RDI+0x1C0] and dword [RDI+0x1C8] at ELF 02F9EDC0 (PE 02FAEDC0). Activators 02F9ED20/02F9ED70 set the UI context mode +0x1344 to 9/8.'],
    ['n5', R, '03828040', 'InsertRetailOrderedUiLayer (menu layer set)', 'identity', 'witness bp5551',
     'which layers are active when the menu shows',
     'layer vptr, visible flag, order, movie name (movie layers) or video id (video layers)', 'static', 'witness',
     'Exact live value: per activation at ELF 03828040 (PE 03838040): poi(RDI), ESI, dwo(RDI+0x48), and for movie vptrs the string poi(RDI+0xB8), for video vptrs dwo(RDI+0x5C). Cold site (activations, not per frame).'],
    ['n5', R, '02637F90', 'CreateRetailUiMovieController', 'cpu-load', 'stock CPU (keep)',
     'definition resolved by name hash through 02638450 / ScaleformStore 0E76B108',
     'no console import in the first 4,000 direct-call functions (closure capped); definition load 08CF3FF0 closure 215 functions, instance 02635DB0 closure 1,023, both no console import', 'static', 'closed',
     'Movie definition and instance are CPU transactions (r52-u6). Keep stock; the native work is textures, fonts and draws.'],
    ['n5', R, '01A1B580', 'UpdateScaleformTextureFromImage (01A1BE06 fallback)', 'texture-upload', 'D3 cut 1 (r52-u6), no owner',
     'Scaleform texture vtable +0xA0 Update with CPU ImageData',
     'direct callers 01A1A740, 01A1AFD0, 036E4BF0, 08EE2AF0; 11 indirect [reg+0xA0] sites in 08D0..08EE', 'static', 'open',
     'Every movie bitmap and glyph-cache update converges here (glyph-cache caller among the 11 indirect sites is an inference). Next cut: native upload from engine ImageData at 01A1BE06 keyed by the shell (01A1AFD0) backing, as r52-u6 cut 1 states.'],
    ['n5', R, '089E0AB0', 'DrawRetailBinkDecodedFrame', 'draw', 'none (startup_bink.rs slot() is dead code)',
     'video layer record draw 05210900 with movie +0x1C4 == 11',
     'Bink technique slot 089E1031..089E108A then BindRenderConfigurationToContext 089E108F; im rectangle recipe RetailImRectangleVertexRecipeOwner, primitive 0x11', 'static', 'open',
     'Landing-page background video (common:/movies/landingPage/bigValley01_crop, sound BigValley01_Mountain, plaintext LandingPageVideos XML in common.rpf at file offset 0x600688) is drawn by a UI video layer if the menu uses one (inference). Next cut: menu provider for rage_bink techniques 0..3 through startup_bink.rs plus decoded-plane views; owner of startup_menu_providers.rs (n6) or a new Bink draw owner.'],
    ['n5', R, '051D8D30', 'DrawRetailUiVideoLayerFallbackRect', 'draw', 'menu_emitters RECTANGLE entry + reader draw provider',
     'video record with no ready movie (record +0x2C == -1 or record +0x68 null)',
     'menu-x1 stock capture: 031B6BA0 -> 018E4600@018E469B -> 05210900@05210B4D -> 051D8D30@051D918F -> 02D20AC0 -> 00074A50 -> sceAgcGetDataPacketPayloadAddress (145 samples of 018E4698 -> 05210900)', 'observed', 'open',
     'Observed in the stock reference run. Needs the provider for the pass selected in 02D20AC0 (raster preset 2, blend preset 2, depth off). Next cut: name the 02D20AC0 technique and register it with the reader draw provider.'],
    ['n5', R, '051E4710', 'DrawRetailUiImLayerRecordW', 'draw', 'menu_emitters RECTANGLE entry + reader draw provider',
     'im layer W record or direct call from 0113D987',
     'menu-x1 stock capture: 0113C130@0113D98C -> 051E4710@051E4ED2 -> 011ED3A0 -> 00074A50 -> AGC', 'observed', 'open',
     'Second observed non-movie UI draw. Same next cut as 051D8D30 for its pass.'],
    ['n5', R, '051DD760', 'DrawRetailUiImLayerRecordY', 'draw', 'menu_emitters RECTANGLE entry + reader draw provider',
     'im layer Y active', 'not sampled in menu-x1', 'static', 'witness',
     'Exact live value: bp5551 reports vptr 0A318538 activations; if none, the row is offmenu.'],
    ['n5', R, '018E48C0', 'movie record draw (0A31D7A8 / wrapper 051E23C0)', 'draw', 'existing: menugaps admission, ui_context, sf_publish, ui_mesh, menu_providers',
     'movie record with instance', 'path 018E48C0 -> 018E4A50 -> 00512B40 -> 00513D50 -> 01A1FFA0 (r54-p1); 01A21276 sampled 131,863 times in menu-x1', 'observed', 'closed',
     'No new owner from n5: the Scaleform draw path is owned by existing installers; pass routing is n6 (SfVertex, SfBatch, SF_Solid, SF_TexTG) and shader lowering is r50-q1 / g7 (quad control).'],
]


def main():
    with open(sys.argv[1], 'w', newline='', encoding='utf-8') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(COLS)
        for r in ROWS:
            assert len(r) == len(COLS), r[2]
            w.writerow(r)
    print(len(ROWS), 'rows')


if __name__ == '__main__':
    main()
