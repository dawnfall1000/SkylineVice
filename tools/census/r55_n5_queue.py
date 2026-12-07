"""Write target/ida-queue-r55-n5.json with ELF-verified expected bytes (r55-n5, static only).

Usage: py -3.12 tools/census/r55_n5_queue.py <eboot.elf> <out.json>
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from r55_n5_bytes import elf_reader  # noqa: E402

N = 'r55-n5 static (private IDA copy + ELF RELA relocations).'
ENTRIES = [
    (0x03828040, 'InsertRetailOrderedUiLayer', 'function', 6,
     'Inserts a UI layer into the ordered layer list [0AFAA0B0] (count +4, array +8) under lock 0AFAA090, sets layer+0x48 order (from +0x58 or last+1), +0x50 visible flag (esi), +0x51 = vtable+0x28 result, +0x4C 1.0, then qsorts by 051DAEC0. Callers are the layer activate methods 051D8530 (video), 051DD240 (im Y), 051E4270 (im W) and the message handler 01C86AA0 (hash 0x7B6BB44F). ' + N),
    (0x02752AF0, 'RemoveRetailOrderedUiLayer', 'function', 6,
     'Removes a layer from the ordered layer list [0AFAA0B0] (memmove). Callers 01C86AA0, 02752C00, 051D8BA0, 051DD640, 051E4610. ' + N),
    (0x03828160, 'GrowRetailOrderedUiLayerList', 'function', 6,
     'Reallocates the ordered layer pointer array [0AFAA0B8] to a1 entries. ' + N),
    (0x0527B8A0, 'ResortRetailOrderedUiLayerAt', 'function', 6,
     'Recomputes layer+0x48 order for list index a1 and re-sorts [0AFAA0B0]; called from 02F9EDC0 when owner order +0x1C8 changes. ' + N),
    (0x0AFAA0B0, 'RetailOrderedUiLayerList', 'data', 8,
     'Ordered UI layer list: dword capacity, dword count (+4), qword layer array (+8). PublishRetailOrderedUiRecordBank 01751090 walks it each frame and calls layer vtable +0xC8 to emit one record per layer into the next bank. ' + N),
    (0x051DB0B0, 'BuildRetailUiMovieLayerRecord', 'function', 6,
     'Default layer vtable +0xC8 (base movie layer, vt 0A318638): writes a 48-byte record vptr 0A31D7A8 (draw +0x30 = 018E48C0): +0x18 = movie instance [[layer+0x78]+0xC0] (addref), +0x20 = [ctrl+0xE8] or layer+0xC0 when layer+0xCF, +0x28 = layer+0xC8, +0x2C flag. Inlined copy in 01751090. ' + N),
    (0x02F9E9A0, 'ConstructRetailUiMovieLayerBase', 'function', 6,
     'Movie layer base constructor (208 bytes, parser type hash 0xB66DD46B at 0A725DA0): vptr 0A318638, +0x58 = -1 requested order, +0x60 movie handle block (02F9EAF0), +0xB8 movie name string (null), +0xC0 TSC. ' + N),
    (0x0A318638, 'RetailUiMovieLayerBaseVtable', 'data', 8,
     'Vtable of the base UI movie layer: +0x60 = 01C86AA0 message handler, +0xA8 = 01C90A10 activate, +0xC8 = 051DB0B0 record builder. Subclass vtables 0A318878 (M, +0xC8 051E2B80) and 0A3189D8 (N). Bytes are unrelocated zeros in the file (R_X86_64_RELATIVE). ' + N),
    (0x01C8E250, 'UpdateRetailUiMovieLayerCreateMovie', 'function', 6,
     'Movie layer state machine on layer+0xC8: state 0 with no controller builds the create request (hash of the name at layer+0xB8 via 021FBD60 at 01C8E512, root context vfunc +0x1C0) and calls 02637F90(layer+0x60, req) at 01C8E5AB; state 1 when [ctrl+0xD0]==1 -> state 2. Called by 051E27C0 (M activate), 01C8ABC0, 0387F940. ' + N),
    (0x01C8E4DF, 'LoadRetailUiMovieLayerName', 'instruction', 8,
     'mov rsi,[r12+0xB8]: the UI movie name string of the layer being created; hashed by 021FBD60 at 01C8E512 into the Scaleform store key. Witness bp5550 (target/census/r55-n5-witness.cdb). ' + N),
    (0x02637F90, 'CreateRetailUiMovieController', 'function', 6,
     'Creates the 0x1100-byte UI movie controller (vptr 0A2CAFB0) for a layer movie handle a1 (=layer+0x60), resolves the definition request through 02638450 (sorted hash table keyed by req+0x20 = name hash) and stores the controller at a1+0x18 (= layer+0x78). Controller +0xC0 later holds the movie instance (01C8EDC1), +0xD0 state. ' + N),
    (0x02F9EDC0, 'AttachRetailUiMovieLayerToOwner', 'function', 6,
     'Owner component attach: finds or creates a 208-byte movie layer in owner+0x78 components, copies owner+0x1C0 movie name string to layer+0xB8 (021FE9B0), owner+0x1C8 order to layer+0x58 (re-sort via 0527B8A0), owner+0x1CC..0x1CE to layer+0xCD..0xCF. Called by owner vtable methods 02F9ED20 (sets context +0x1344 = 9) and 02F9ED70 (= 8); owners are parser types (03B09EB0 / 03B09E40). ' + N),
    (0x051E2B80, 'BuildRetailUiMovieLayerWrappedRecord', 'function', 6,
     'Layer vtable +0xC8 for movie layer classes M/N (vt 0A318878, 0A3189D8): emits records with vptr 0A31D808 / 0A31D8E8 whose draw +0x30 is OrderedRecordSlot30Wrapper 051E23C0 -> 018E48C0. ' + N),
    (0x02F9E8B0, 'ConstructRetailUiMovieLayerM', 'function', 6,
     'Constructor of movie layer class M (vt 0A318878, activate 051E27C0 -> 01C8E250); base 02F9E9A0. Subclass N ctor 02F9E840 (vt 0A3189D8, activate 03937F20 which derives the movie name from a hash via 01AA5B10). Parser registration 03B11ED0. ' + N),
    (0x051D80E0, 'BuildRetailUiVideoLayerRecord', 'function', 6,
     'Video layer vtable +0xC8 (vt 0A318338 / 0A318438): emits a record with vptr 0A31D888, draw +0x30 = 05210900. ' + N),
    (0x051BCF90, 'ConstructRetailUiVideoLayer', 'function', 6,
     'UI video layer constructor (vt 0A318338; derived 0A318438 via 051BCEB0/051BCF20, parser hashes 0xC6CD0B56 / 0x3333105F). Layer +0x5C video id in registry [0AFAD550], +0x68 movie object. ' + N),
    (0x05210900, 'DrawRetailUiVideoLayerRecord', 'function', 6,
     'Ordered-record draw of the video layer: when the movie (record movie +0x1C4 == 11) has a decoded frame it calls 089E0AB0 (Bink frame draw with RetailImRectangleVertexRecipeOwner, primitive 0x11); otherwise draws the fallback rectangle 051D8D30 -> 02D20AC0 -> 00074A50. The menu-x1 stock capture sampled 018E4698 -> 05210900 145 times (loading_state_pump_selector). ' + N),
    (0x051D8D30, 'DrawRetailUiVideoLayerFallbackRect', 'function', 6,
     'Video layer fallback/backdrop rectangle for id a1 (table 0CD2B490, 2376-byte rows keyed at +0x4C8, flag +0x500 bit 1): raster preset 2, blend preset 2, depth disabled, then 02D20AC0 -> ApplyRetailRectanglePassAndDrawState 00074A50 (stock capture sink sceAgcGetDataPacketPayloadAddress). ' + N),
    (0x089E0AB0, 'DrawRetailBinkDecodedFrame', 'function', 6,
     'Bink decoded-frame draw: requires movie +0x1C4 == 11, +0x1B5 == 1, +0x1B6 == 0; ExtractRetailBinkDecodedFrameRecord 089E10A0, ClearRetailBoundRenderTargets, plane semantics via 0092E0D0, PublishTransientShaderConstantRecord, then technique slot select 089E1031..089E108A and BindRenderConfigurationToContext at 089E108F. No native owner (startup_bink.rs BinkTechniques::slot is dead code). ' + N),
    (0x051D8670, 'UpdateRetailUiVideoLayerMovie', 'function', 6,
     'Video layer vtable +0x48: looks up layer+0x5C in the movie registry [0AFAD550] (0531D040, 0531CC60), binds layer+0x68 when movie +0x1C4 == 11, drives movie request slots 0246D000 / 0246BDB0. ' + N),
    (0x051DD760, 'DrawRetailUiImLayerRecordY', 'function', 6,
     'Draw +0x30 of record vptr 0A31D968 (built by 051DD060 for layer vt 0A318538): im path SetRetailImDrawModeAndInputs, ReserveRetailTransientVertexStream, 011ED3A0 rect, PrepareSelectedRenderTargets. ' + N),
    (0x051E4710, 'DrawRetailUiImLayerRecordW', 'function', 6,
     'Draw +0x30 of record vptr 0A31D9C8 (built by 051E40B0 for layer vt 0A318B38). Also called directly by RenderRetailRegularCallback at 0113D987 (layer at 0AFB15C0); stock capture reached 00074A50 through it. ' + N),
    (0x01A1B580, 'UpdateScaleformTextureFromImage', 'function', 6,
     'Scaleform texture vtable +0xA0 (Update) for vtables 0A3E5C50 / 0A3E5D30; called directly by 01A1A740, 01A1AFD0 (01A1B475), 036E4BF0, 08EE2AF0 and indirectly through 11 [reg+0xA0] sites in 08D0..08EE (glyph-cache candidates, unproven). Contains the CPU ImageData fallback 01A1BE06. ' + N),
    (0x03937F20, 'ActivateRetailUiMovieLayerFromHash', 'function', 6,
     'Movie layer N activate (vtable +0xA8 of 0A3189D8): name hash from 039380E0([0AFAB600], ctx+0x14C) -> string 01AA5B10(1,hash) -> layer+0xB8. ' + N),
]


def main():
    read = elf_reader(sys.argv[1])
    out = []
    for va, name, kind, n, comment in ENTRIES:
        b = read(va, n)
        if b is None:  # .bss: no file bytes; the apply step checks the segment instead
            if kind != 'data':
                raise SystemExit(f'{va:#x} not file backed')
            b = b''
            comment += ' No file bytes (.bss); expected_bytes is empty.'
        out.append({'va': f'0x{va:08X}', 'name': name, 'kind': kind, 'expected_bytes': b.hex(), 'comment': comment})
    Path(sys.argv[2]).write_text(json.dumps(out, indent=1) + '\n', encoding='utf-8')
    print(len(out), 'entries')


if __name__ == '__main__':
    main()
