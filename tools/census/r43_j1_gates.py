"""Write r43-j1 gate/IDA receipts; verify signatures against stock ELF and PE."""

import argparse
import csv
import hashlib
import json
from pathlib import Path
import struct

# ELF VA, original window, proposed descriptive name, repeatable comment.
IDA = (
    (0x02F334D3, 'e8e85aa100', 'LookupFireVolumeStencilEffect', 'RequireRetailRegisteredShaderEffect(fireVolumes). 02F334D8 publishes 0D82F198; 02F33501/2C/55 scan hashes 701B1A14/976FD00F/3A9950F3 for draw_stencil/checkfalse/checktrue. FXDB full member effect 66; each is VS-only. Static.'),
    (0x0260A56B, 'e8203bbdfe', 'BindFireVolumeStencilPassFirstBranch', 'Binds [0D82F198]/[0D82F1A0] and ECX=0 to 011DE090. Selector 0 -> firevolumes/draw_stencil: VS 281, no fragment stage. Branch/menu execution not observed.'),
    (0x0260AA8C, 'e8ff35bdfe', 'BindFireVolumeStencilPassSecondBranch', 'Same effect/selector and zero variation as 0260A56B; both select VS 281 only. This bind call is not a draw witness.'),
    (0x0299813D, 'e87e0efb00', 'LookupTerrainIndirectionUpdateEffect', 'Requires terrain_indirection_texture (literal 09C5E069), publishes 0C36C310; 02998160 hash 29713F23 selects indirection_update, ordinal 0, written to 0C36C318 at 0299817F.'),
    (0x0354D8CB, '488d44c230', 'SelectTerrainIndirectionRemapMipPass', 'Adds 0x30 to the 24-byte pass table at its technique base; variant 2 / CS 2693; context pass at 0354D8D0, dispatch 0354DB7B.'),
    (0x0354DA01, '488d04c2', 'SelectTerrainIndirectionClearJobPass', 'Uses the base (variation 0) of indirection_update, CS 2691; 0354DA05 stores ctx+12198, exits through 0354DDCF to dispatch at 0354DE05. Not RemapIndirectionMipZero.'),
    (0x0354DC87, '488d44c248', 'SelectTerrainIndirectionRemapMipZeroPass', 'Adds 0x48 to the 24-byte pass table at its technique base; variation 3 / CS 2694. 0354DC8C stores ctx+12198; branches at 0354DCA9/CBF/CCB lead to dispatch 0354DFAD, distinct from DE05.'),
    (0x0354E3F0, '488d44c618', 'SelectTerrainIndirectionUpdatePass', 'Adds 0x18 to the 24-byte pass table at its technique base; variation 1 / CS 2692. 0354E3F5 stores ctx+12198 and 0354E54F dispatches.'),
    (0x062E586D, 'e84e3766fd', 'LookupWaterVehicleRelatedEffect', 'Static 0650CF76 -> 062E5710 -> this mandatory lookup of water_vehicle_related (09C53B39). This is not the generic water effect; later code scans hashes CCE9533F and 5FFBC0A4.'),
    (0x05B98FA0, 'e81b00dbfd', 'LookupPedSkinningComputeEffect', 'Static ped_skinning_cs (literal 09C5C07D), published at 0B10CB10. FXDB technique hashes resolve three techniques and 16 CS stages; startup declaration is not dispatch execution.'),
    (0x02998EEF, 'e8cc00fb00', 'LookupScatteringTransmittanceEffect', 'Requires scattering_transmittance_system (09C5F08B), publishes 0BE45370. 02998F26 hash 26C64F92 -> selector 2 at 0BE45378. Consumers read both at 06424A26/A2D and set ECX=0x40; pass 128 fog-volume proxy goes to 06424C25 if taken.'),
)

GATES = (
    ('062F6D30', '062FCF77', '062FCD80', 'pipeline', 'startup_deferred_tiled_cpu / j2', 'TiledPixelTechnique var 1/5/7/3', 'menu-x1 stack via 062FA3B9; 9 VS, 3 PS and 15 CS in full FXDB', 'observed root, static variant selection', 'open', 'Conservative proxy NGG VS inputs v2/s6, PS 344 decode branch target. No recorder closure.'),
    ('062F6D30', '062F91B4', '062F6D30', 'pipeline', 'startup_deferred_tiled_cpu / j2', 'portal variation 8', '062F91DD selects var 8: VS 161 / PS 345', 'static', 'open', 'Shared lowerer validated PS 345 on 65f76ed; VS 161 still refuses typed V# reinterpretation.'),
    ('062F6D30', '062F8BD6/062F8E55/062F9B83/062FA67D/062FA9A4/062FB8A3', '062F6D30', 'dispatch', 'startup_deferred_tiled_cpu / j2', 'selected nonempty compute pass', 'r39-f1 exact variation ledger; 15 ComputeClassificationTechnique CS', 'static', 'open', '5 of 15 generic lowers validated. Missing typed buffers, decode/control flow, s_trap or FXDB metadata on the others, and native dispatch ownership remains separate.'),
    ('02609760', '0260A56B/0260AA8C', '02609760', 'pipeline', 'startup_reader_pipelines / j5', 'FireVolume branch enters draw_stencil', 'ELF selector hash 701B1A14; effect 66 / 0.0 -> VS 281 only', 'static', 'open', 'No authored PS for any of the three passes. VS 281 V# reformat; warmup VS 282/283 unavailable s107.'),
    ('02609760', '0260A743/0260A893/0260AA0C', '02609760', 'draw', 'startup_reader_draws / j5', 'real nonempty fire-volume draw branch', 'binds before distinct draw emitters; r39-f2', 'static', 'witness', 'Witness selected branch/count, active pass and depth/stencil/attachments; bind receipt alone does not assert execution.'),
    ('0643D700', '0643DB84', '0643D8A0', 'warmup', 'startup_row181_rest', 'terrain warmup selects draw 0.0', 'terrain_virtual_texture VS 6341 / PS 6100', 'static', 'open', 'The existing CPU warmup does not imply these stages lower: generic VS reformat, PS decoded-span failure.'),
    ('011F50A5', '0354A781/0354AB6F/0354AE19', '0354A0F0', 'dispatch', 'startup_row181_terrain_compute / j5', 'feature gate and selected feedback work', 'page_update variations 1/2/3 -> CS 2688/2689/2690', 'static', 'open', 'Generic 2688/2689 typed texel stores refuse; 2690 validated. Does not measure r39-f2 opt-in changes, which are outside base.'),
    ('011F50A5', '0354DB7B', '0354A0F0', 'dispatch', 'terrain indirection / j5', 'selected range/remap job', '0354D8CB selects variation 2 -> CS 2693', 'static', 'open', 'Dynamic T# descriptor indexing refusal. Need exact job resources and ordering.'),
    ('011F50A5', '0354D31B/0354DE05', '0354A0F0', 'dispatch', 'terrain indirection / j5', 'pending clear or selected job clear', 'base pass selected again at 0354DA01 -> DE05; both CS 2691', 'static', 'open', 'Generic lowering stops at decoded span; startup specialized pending clear does not establish this job clear.'),
    ('011F50A5', '0354DFAD', '0354A0F0', 'dispatch', 'terrain indirection / j5', 'second per-job dispatch arm', '0354DC87 selects variation 3, not retained DE05 base -> CS 2694', 'static', 'open', 'Dynamic T# descriptor indexing refusal. Witness branch and actual source view.'),
    ('011F50A5', '0354E54F', '0354A0F0', 'dispatch', 'terrain indirection / j5', 'indirection update count [0C36C324] nonzero', '0354E3F0 variation 1 -> CS 2692', 'static', 'open', 'Decode branch target is not an instruction; live count/resource ordering unknown.'),
    ('0650C910', '062E586D', '062E5710', 'effect-lookup', 'startup_effect_registry / j3', 'first water initializer', 'ELF literal water_vehicle_related at 09C53B39', 'static', 'witness', 'Matched archive declaration; witness the registry result/key and later water technique/variation at bind.'),
    ('05B98F70', '05B98FA0/02992411', '05B98F70/029923F0', 'effect-lookup', 'startup_ped_skinning / j3', 'PED declarations', 'ped_skinning_cs (16 stages) and ped_skin_processing (2)', 'static', 'witness', 'Registration not a dispatch; observe selected technique/variation and job count at first dispatch.'),
    ('032579AD/032579EF', '06424A26/06424C25', '06424640', 'pipeline', 'startup_row181_indices', 'fog-volume proxy nonempty draw', 'scattering_transmittance_system 2/64 -> VS 2595/PS 2903', 'static', 'open', 'VS NGG input and PS Wave64 unsupported; observe first attributed draw.'),
    ('regular UI', '0113CFD5', '0113C94A', 'graphics', 'startup_ui_prepass_shader', 'mode 15, pass 0x26', 'r34-b prepass and authored im CS_BLIT_COLOUR VS 4/PS 33', 'observed prepass', 'closed', 'Closed as inventory selection only; independent specialized owner lowers the pair. Generic VS refusal is not a title execution failure.'),
    ('menu UI', '01A1FFA0/0113D4BE', 'Scaleform HAL', 'graphics', 'startup_menu_providers / r42-h4', 'mounted technique selected by HAL', 'SF_Solid, SF_TexTG, SF_BatchTexTG and three menu variants inventoried', 'static and prior UI evidence', 'witness', 'Record selected HAL row/selector and actual VS/PS in a nonempty menu draw. Generic PS 103 belongs to r42; 229 PS identities in the full inventory have multiple VS partners.'),
)


def elf_offset(data, va, length):
    phoff, = struct.unpack_from('<Q', data, 32)
    width, count = struct.unpack_from('<HH', data, 54)
    for i in range(count):
        kind, _, file_off, start, _, size = struct.unpack_from('<IIQQQQ', data, phoff + width * i)
        if kind == 1 and start <= va and va + length <= start + size:
            return file_off + va - start
    raise ValueError(f'not file-backed in ELF: {va:08X}')


def pe_offset(data, rva, length):
    header, = struct.unpack_from('<I', data, 0x3c)
    if data[header:header + 4] != b'PE\0\0':
        raise ValueError('not PE')
    count, = struct.unpack_from('<H', data, header + 6)
    size, = struct.unpack_from('<H', data, header + 20)
    for i in range(count):
        at = header + 24 + size + 40 * i
        _, vaddr, raw_size, ptr = struct.unpack_from('<IIII', data, at + 8)
        if vaddr <= rva and rva + length <= vaddr + raw_size:
            return ptr + rva - vaddr
    raise ValueError(f'not file-backed in PE: {rva:08X}')


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--elf', required=True, type=Path)
    ap.add_argument('--pe', required=True, type=Path)
    ap.add_argument('--out', required=True, type=Path, help='shared target directory')
    args = ap.parse_args()
    elf, pe = args.elf.read_bytes(), args.pe.read_bytes()
    for p, image, digest in (
        (args.elf, elf, '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'),
        (args.pe, pe, 'f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4'),
    ):
        if hashlib.sha256(image).hexdigest() != digest:
            raise ValueError(f'stock identity changed: {p}')

    records = []
    for va, hex_bytes, name, comment in IDA:
        expected = bytes.fromhex(hex_bytes)
        n = len(expected)
        eo = elf_offset(elf, va, n)
        po = pe_offset(pe, va + 0x10000, n)
        if elf[eo:eo + n] != expected or pe[po:po + n] != expected:
            raise ValueError(f'{va:08X}: expected {expected.hex()}, ELF {elf[eo:eo+n].hex()}, PE {pe[po:po+n].hex()}')
        records.append(dict(va=f'0x{va:08X}', name=name, kind='site', expected_bytes=hex_bytes, comment=comment))
    (args.out / 'ida-queue-r43-j1.json').write_text(json.dumps(records, indent=2) + '\n', encoding='utf-8')
    with (args.out / 'census/r43-gates-j1.tsv').open('w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow('pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note'.split())
        w.writerows(('j1', *row) for row in GATES)
    print(f'{len(records)} ELF/PE byte-verified IDA sites, {len(GATES)} gates')


if __name__ == '__main__':
    main()
