"""GPU-free contract check; reads title bytes, never executes them."""

import argparse
import mmap
import struct
import sys
from pathlib import Path

import capstone
import pefile
from capstone import x86

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'title-startup'))
from installers.effects.attach_ps5_effect_params import PROBES, WINDOWS, install_effect_params

SHIFT = 0x10000
# Complete instruction anchors, indexed by ELF VA. These tie the publisher's
# guards to the actual stock reader and keep the stock continuation untouched.
READS = {
    0x00226724: '488bbed0000000',    # neither interface may bind a Rust stage pointer
    0x00226EE2: 'e84920d408',        # graphics interface goes to sceAgcCbDispatch
    0x002272F9: 'e882986f00',        # compute interface records via 00920B80
    0x0195CDA8: 'ff9090000000',      # orthographic record consumer
    0x02530357: '488b94d660010000',  # ShallowWaterSim +C78, v44
    0x028463A0: '498b4cdd00',        # selects an interface out of E3CF390
    0x0284668A: 'ff90b0010000',      # prepare output alias
    0x0284671D: 'ff9098000000',      # bind output alias
    0x02846811: 'ff9018010000',      # bind the selected 32-byte input records
    0x02846832: 'ff90b8000000',      # bind the record count
    0x0284686D: '0fb684c855010000',  # ShallowWaterSim +C70, v14 byte 5
    0x02846875: '488b34c2',          # effect +C60 stage array, one-based row selector
    0x0284687C: 'ff5068',            # both candidate interfaces share the setter
    0x02846894: 'ff9068010000',      # dispatch vslot, 1x1x1 set by preceding instructions
    0x0299A27B: '813c965a5b6cf2',    # shallowWaterSim technique
    0x0299A73F: '813c8ac8196250',    # WMG_RasterizeOrthographic technique
    0x0299A7A8: '488b7cf260',        # WMG +C78, v12
    0x0299A7EA: '488b44f268',        # v13
    0x0299A82D: '488b44c270',        # v14
    0x0299A890: '488b84c8d8000000',  # ShallowWaterSim +C78, v27
    0x0299A8F7: '488b84c838010000',  # v39
    0x02997AA8: '813c86885a9d52',    # WaterShadingTechnique
    0x03949E5E: '813c9027521bd9',    # RenderFaces
    0x03949E79: '813c907f66d383',    # RenderFaces_SingleRender
    0x0650E7EB: '0fb61d7151ec04',    # WMG_RasterizeHW selector publication read
    0x0650E99F: '488b44c230',        # RasterizeHW v6
    0x0650EADA: '488b44c208',        # water volume front depth v1
    0x0650EBC8: '488b44c208',        # water volume back depth v1
    0x0650ECB5: '488b44c208',        # exposed surface v1
    0x0650ED70: '488b04c2',          # Resolve v0
    0x0650F1E6: '488b84c2e0000000',  # WaterShadingTechnique v28
    0x0650F4E0: '488b44c208',        # RenderFaces_SingleRender v1
    0x041D9E43: '813c86323e0286',    # draw technique
    0x041DA048: '488b04c8',          # water_shading_surface_detail +C78, v0
    0x041DA087: '488b08',            # water_micro_geom effect+0
    0x041DA08A: '0fb64104',          # required parameter layout dereference
    0x0615616E: 'e8cd4084fc',        # actual call to 0299A240
    0x06156C3D: 'e88e3126ff',        # ring destructor, before sized free
}


# The renderer interface object comes from a context-indexed table. These RELA
# entries establish both candidate targets, not which object the ring selects.
INDIRECT_TARGETS = {
    0x0A3DC2C8: {0x68: 0x002266F0, 0x98: 0x00226C20, 0xB8: 0x000E70B0,
                 0x118: 0x0135F430, 0x168: 0x00226E30, 0x1B0: 0x0023F290},
    0x0A3DC5E8: {0x68: 0x002266F0, 0x98: 0x00226C20, 0xB8: 0x000B4DF0,
                 0x118: 0x0135EBB0, 0x168: 0x002272E0, 0x1B0: 0x0025A160},
    0x0A3DB2F0: {0x08: 0x002F0BE0},  # water grid root destructor
}


def verify_relocations(elf, headers):
    expected = {base + slot: target for base, slots in INDIRECT_TARGETS.items()
                for slot, target in slots.items()}
    dyn, = [h for h in headers if h[0] == 2]
    tags = dict(struct.iter_unpack('<QQ', elf[dyn[2]:dyn[2] + dyn[5]]))
    rela_va, rela_sz = tags[7], tags[8]
    assert tags[9] == 24 and not rela_sz % 24
    off, = [fo + rela_va - va for typ, _, fo, va, _, size, _, _ in headers
            if typ == 1 and va <= rela_va <= va + size - rela_sz]
    got = {va: dest for va, info, dest in struct.iter_unpack('<QQq', elf[off:off + rela_sz])
           if info == 8 and va in expected}
    assert got == expected, (got, expected)
    return len(expected)


def verify_thunks(stock, installed=None):
    m = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    m.detail = True
    rva = 0x10000000
    iat = 0x1000E000
    code, patches = bytearray(), []
    install_effect_params(code, rva, lambda _: iat, lambda *p: patches.append(p), stock.get_data)

    def check(code, start, resume, which, expected_iat=None):
        by_pc = {i.address: i for i in m.disasm(bytes(code), start)}
        instructions = list(by_pc.values())
        jcc = [i for i in instructions if i.mnemonic in ('je', 'jne')]
        assert [i.mnemonic for i in jcc] == ['jne', 'jne', 'je']
        hit, not_ready, zero = [i.operands[0].imm for i in jcc]
        assert hit == not_ready
        reject = next(i.address for i in instructions if i.mnemonic == 'ud2')
        if which in (2, 3):
            assert zero > not_ready and zero < reject
            failure = [i for i in instructions if zero <= i.address <= reject]
            assert not any(i.group(capstone.CS_GRP_JUMP) for i in failure)
            assert not any(i.mnemonic == 'mov' and i.operands[0].type == x86.X86_OP_MEM
                           for i in failure)
        else:
            assert zero == not_ready
        resumes = [i.operands[0].imm for i in instructions if i.mnemonic == 'jmp']
        assert resumes == [resume, resume]
        call, = [i for i in instructions if i.mnemonic == 'call']
        assert call.address < jcc[-1].address
        assert call.operands[0].mem.base == x86.X86_REG_RIP
        if expected_iat is not None:
            assert call.address + call.size + call.operands[0].mem.disp == expected_iat
        # First stock branch lands after the native result is put in the spill.
        assert jcc[-1].address < not_ready
        assert by_pc[hit].mnemonic != 'ud2'

    real_starts = []
    for (site, raw, *_), patch in zip(PROBES, patches, strict=True):
        assert patch[0] == site + SHIFT and patch[1] == raw and patch[3] == b'\xe9'
        if installed is not None:
            jmp, = list(m.disasm(installed.get_data(site + SHIFT, 5), site + SHIFT))
            assert jmp.mnemonic == 'jmp'
            real_starts.append(jmp.operands[0].imm)
    for i, ((site, raw, which, *_), patch) in enumerate(zip(PROBES, patches, strict=True)):
        start = patch[2]
        end = patches[i + 1][2] if i + 1 < len(patches) else rva + len(code)
        resume = site + SHIFT + len(bytes.fromhex(raw))
        check(code[start - rva:end - rva], start, resume, which, iat)
        if installed is not None:
            live = real_starts[i]
            assert bytes(installed.get_data(resume, 7)) == stock.get_data(resume, 7)
            check(installed.get_data(live, end - start), live, resume, which)


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument('--elf', type=Path, required=True)
    args.add_argument('--stock', type=Path, required=True)
    args.add_argument('--staged', type=Path)
    a = args.parse_args()
    pe = pefile.PE(str(a.stock), fast_load=True)
    staged = pefile.PE(str(a.staged), fast_load=True) if a.staged else None
    pins = dict(WINDOWS) | READS
    with a.elf.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        assert elf[:6] == b'\x7fELF\x02\x01'
        phoff, = struct.unpack_from('<Q', elf, 0x20)
        phsize, phnum = struct.unpack_from('<HH', elf, 0x36)
        headers = [struct.unpack_from('<IIQQQQQQ', elf, phoff + i * phsize)
                   for i in range(phnum)]
        for site, hexbytes in pins.items():
            raw = bytes.fromhex(hexbytes)
            off, = [fo + site - va for typ, flags, fo, va, _, size, _, _ in headers
                    if typ == 1 and flags & 1 and va <= site <= va + size - len(raw)]
            assert elf[off:off + len(raw)] == raw, f'ELF {site:08X}'
            assert pe.get_data(site + SHIFT, len(raw)) == raw, f'PE {site:08X}'
        slots = verify_relocations(elf, headers)
    verify_thunks(pe, staged)
    print(f'{len(pins)} ELF/stock PE anchors, {slots} ELF relocation slots, '
          f'{len(PROBES)} generated probe CFGs' +
          (f' and {len(PROBES)} staged probe CFGs' if staged else '') + ' passed')


if __name__ == '__main__':
    main()
