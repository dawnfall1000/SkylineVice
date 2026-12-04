"""Inventory retail memory imports and candidate direct edges; never runs a PE.

Usage: py -3.12 -B tools/census/r52_u12_memory_imports.py D:/SkylineVice
Registry callSites/targetOffset identify ELF addresses, not Win32 imports.
Candidate edges need a function/instruction boundary check before attribution.
"""

import argparse
import base64
import hashlib
import json
import mmap
from pathlib import Path
import re
import struct

import pefile

SALT = bytes.fromhex('518d64a635ded8c1e6b039b1c3e55230')
MEMORY = re.compile(r'^sce(?:Ampr|Kernel(?:Apr|.*DirectMemory|.*VirtualRange|VirtualQuery|'
                    r'Mprotect|Mtypeprotect|Munmap|.*FlexibleMemory|BatchMap|GetPageTableStats))')


def nid(name):
    return base64.b64encode(hashlib.sha1(name.encode('ascii') + SALT).digest()[:8][::-1],
                            altchars=b'+-').decode('ascii').rstrip('=')


def main(root):
    stage = root / 'target/ps5-boot-current'
    registry = json.loads((stage / 'retail.registry.json').read_bytes())
    providers = root / 'external/AnyPS5/core/libs/prx'
    names = set()
    for lib in ('libkernel', 'libkernel_sys', 'libSceAmpr'):
        for source in (providers / lib).rglob('*.cpp'):
            if 'tests' in source.parts:
                continue
            names.update(n for n in re.findall(r'APS5_VABI\s+(sce\w+)\s*\(',
                                                source.read_text(encoding='utf-8-sig', errors='replace'))
                         if MEMORY.match(n))
    by_nid = {nid(name): name for name in sorted(names)}
    kyty_nids = set()
    for file in (root / '_ref/KytyPS5/src/libs').glob('*.cpp'):
        kyty_nids.update(re.findall(rb'\bLIB_FUNC\s*\(\s*"([A-Za-z0-9+\-/]{11})"', file.read_bytes()))
    wanted = {}
    with (stage / 'retail.exe').open('rb') as guest, \
         (root / '_decomp/ps5-retail/eboot.elf').open('rb') as original, \
         mmap.mmap(guest.fileno(), 0, access=mmap.ACCESS_READ) as pe_data, \
         mmap.mmap(original.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        pe = pefile.PE(data=pe_data[:0x10000], fast_load=True)
        off, = struct.unpack_from('<Q', elf, 32)
        stride, count = struct.unpack_from('<HH', elf, 54)
        exec_segments = []
        for i in range(count):
            kind, flags, file_off, va, _, size, _, _ = struct.unpack_from('<II6Q', elf, off + i * stride)
            if kind == 1 and flags & 1:
                exec_segments.append((file_off, va, size))
        for row in registry:
            name = by_nid.get(row['nid'].split('#')[0])
            if not name and row['library'] != 'libSceAmpr.prx':
                continue
            for thunk in map(lambda va: int(va, 16), row['callSites']):
                slot = int(row['targetOffset'], 16)
                for file_off, va, size in exec_segments:
                    if va <= thunk < va + size - 6:
                        at = file_off + thunk - va
                        break
                else:
                    raise ValueError(f'not executable: {thunk:#x}')
                at_pe = pe.get_offset_from_rva(thunk + 0x10000)
                if elf[at:at + 2] != b'\xff\x25' or pe_data[at_pe:at_pe + 2] != b'\xff\x25':
                    raise ValueError(f'not a RIP-indirect PLT jump: {thunk:#x}')
                elf_slot = thunk + 6 + struct.unpack_from('<i', elf, at + 2)[0]
                pe_slot = thunk + 0x10006 + struct.unpack_from('<i', pe_data, at_pe + 2)[0]
                if slot not in (elf_slot, pe_slot, pe_slot - 0x10000):
                    raise ValueError(f'{thunk:#x}: registry {slot:#x} ELF {elf_slot:#x} PE {pe_slot:#x}')
                slot = elf_slot
                wanted[thunk] = (name or '?', row['library'], row['nid'], slot, pe_slot, [])
        # Raw rel32 candidates, not a decoded-text sweep; label as such.
        rel32 = re.compile(rb'[\xe8\xe9]')
        for file_off, va, size in exec_segments:
            for m in rel32.finditer(elf, file_off, file_off + size - 4):
                at = m.start()
                site = va + at - file_off
                dest = site + 5 + struct.unpack_from('<i', elf, at + 1)[0]
                if dest in wanted:
                    wanted[dest][-1].append(site)
    print('thunk_elf\tname\tlibrary\tnid\tgot_elf\tguest_slot_pe_rva\tkyty_nid_seen\tdirect_rel32_candidates_elf')
    for thunk, (name, lib, symbol, slot, pe_slot, sites) in sorted(wanted.items()):
        print(f'{thunk:08X}\t{name}\t{lib}\t{symbol}\t{slot:08X}\t{pe_slot:08X}\t'
              f'{str(symbol.split("#")[0].encode() in kyty_nids).lower()}\t' + ','.join(f'{s:08X}' for s in sites))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('repo', type=Path)
    main(parser.parse_args().repo)
