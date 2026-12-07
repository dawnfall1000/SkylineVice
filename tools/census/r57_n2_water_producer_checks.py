"""r57-n2 offline check: CS 1409 water producer activation, bind capture and receipt cuts.

GPU-free and never runs guest code. Checks, against the retail ELF, the stock PE and a staged
baseline PE (windows must still be unpatched there):
  * every window `attach_ps5_water_readback.windows()` byte-checks;
  * each bind site's preceding `movzx esi, word [rip+X]` targets the semantic cell in the Rust
    `BIND_SITES`, and `0299A290` fills that cell from the FXDB key in its `hash` column;
  * the mounted CS 1409 resource extension (kind, size, hash) packed in order with natural
    sizes reproduces the reflected `PATHS` of each site's binding (the SRT join);
  * the generated thunks: bind sites replay `call [rax+slot]` then resume at site+6, or skip it;
    the producer entry trampoline replays the 8-byte prologue and resumes at 02846308;
  * `attach_ps5_arena` appends WATER_READBACK before CTX_INTERFACE (the last name group) and
    installs the ctx interface after the water cuts;
  * the G5 record mapping provider is wired: `startup_prim_grid_roots` registers
    `g5_record_mapping` on pooled publication and tombstones device-retired records, the
    water owner refuses them, and the ring/device retirement hooks drop the receipts.
Run: PYTHONPATH=tools/title-startup py -3.12 -B tools/census/r57_n2_water_producer_checks.py
"""

import argparse
import mmap
import re
import struct
import sys
from pathlib import Path

import sys as _dump_sys
_dump_sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from dump_path import shader_argument

from r54_p7_water_checks import ELF, INTEG, STOCK, MD, Elf, Pe
from r55_n2_ctx_checks import verify_semantics  # noqa: F401  (0299A290 cell -> key table)
from r30_w4_programs import parse  # noqa: F401

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / 'tools/title-startup'), str(ROOT / 'tools/shader')]
from extract_inventory import stage_tables  # pyright: ignore[reportMissingImports]
from installers.prim import attach_ps5_water_readback as water  # pyright: ignore[reportMissingImports]

RUST = ROOT / 'crates/skylinevice-arena-host/src/prim/startup_ctx_water_readback.rs'
ARENA = ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py'
# 0299A290 semantic cells -> FXDB key (r55_n2_ctx_checks.verify_semantics expected table).
CELL_KEYS = {
    0x0B17760C: 0xA96B9CF4, 0x0B17760E: 0xF9AF7960, 0x0B177612: 0x5CDC63C0,
    0x0B177636: 0x8E0BD7CE, 0x0B177656: 0x824E8435, 0x0B177658: 0xEE1059B3,
    0x0B17765A: 0x97AE0023, 0x0B177670: 0xFD732C1B,
}
KIND_SIZE = {0x05: 0x10, 0x02: 0x20, 0x16: 0x10}  # struct buffer V#, texture T#, RW buffer V#


def rust_tables():
    text = RUST.read_text(encoding='utf-8')
    sites = []
    for m in re.finditer(r'BindSite \{ elf: 0x([0-9a-f_]+), vslot: 0x([0-9a-f]+), cell: 0x([0-9a-f_]+), '
                         r'hash: 0x([0-9a-f_]+), binding: (\d), kind: BindKind::(\w+)', text):
        elf, vslot, cell, h = (int(m.group(i).replace('_', ''), 16) for i in range(1, 5))
        sites.append((elf, vslot, cell, h, int(m.group(5)), m.group(6)))
    paths = re.search(r'const PATHS: \[\(Option<u32>, u32\); 8\] = \[(.*?)\];', text, re.S).group(1)
    paths = [(None if a.strip() == 'None' else int(re.search(r'0x([0-9a-f]+)', a).group(1), 16), int(b, 16))
             for a, b in re.findall(r'\((None|Some\(0x[0-9a-f]+\)), (0x[0-9a-f]+|0)\)', paths)]
    return sites, paths


def verify_sites(elf, sites):
    assert len(sites) == 8 and sorted(s[4] for s in sites) == list(range(8)), sites
    by_site = {s[0]: s for s in sites}
    for site, call, load, raw in water.BIND_SITES:
        elf_site, vslot, cell, h, binding, kind = by_site[site]
        insn = next(MD.disasm(elf.read(load, 16), load))
        assert insn.bytes.hex() == raw and insn.mnemonic == 'movzx' and insn.op_str.startswith('esi, word ptr [rip')
        assert insn.address + insn.size + insn.operands[1].mem.disp == cell, f'{site:08X} cell'
        assert CELL_KEYS[cell] == h, f'{site:08X} hash'
        callinsn = next(MD.disasm(elf.read(site, 6), site))
        assert callinsn.op_str == f'qword ptr [rax + {hex(vslot)}]', (site, callinsn.op_str)
    return by_site


def verify_join(archive, sites, paths):
    with archive.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        _, key, _, end = stage_tables(data, 0x40000)[5][1409]
        assert key == 0xE64BA235C91CACE4
        size, = struct.unpack_from('<I', data, end + 0x98)
        ext = data[end + 0x9C:end + 0x9C + size]
    by_hash = {s[3]: s for s in sites}
    inline, hop = 0, 0x80
    for i in range(8):
        kind_word, _, _, csize, h, _ = struct.unpack_from('<6I', ext, 8 + 24 * i)
        kind = kind_word & 0xFF
        _, _, _, _, binding, rkind = by_hash[h]
        if kind == 0x30:  # constant block, reached through an SRT pointer
            assert rkind == 'Constants' and paths[binding] == (hop, 0), (hex(h), paths[binding])
            assert f'Constants(0x{csize:x})' in RUST.read_text(encoding='utf-8')
            hop += 8
        else:
            expect = {0x05: 'Query', 0x02: 'Texture', 0x16: 'ResultView'}[kind]
            assert rkind == expect and paths[binding] == (None, inline), (hex(h), rkind, paths[binding])
            inline += KIND_SIZE[kind]
    assert (inline, hop) == (0x80, 0x98)


def verify_thunks(pe):
    section, iat0 = 0x10000000, 0x12003000
    iats = {name: iat0 + 8 * i for i, name in enumerate(water.EXPORTS)}
    scene, patches = bytearray(b'prefix'), []
    n = water.install_water_readback(scene, section, iats.__getitem__, lambda *p: patches.append(p),
                                     lambda rva, size: pe.read(rva - 0x10000, size))
    assert n == 2 + len(water.BIND_SITES) == len(patches)
    starts = [p[2] for p in patches] + [section + len(scene)]
    for (rva, original, address, opcode), end in zip(patches, starts[1:]):
        assert opcode == b'\xe9'
        site = rva - 0x10000
        code = list(MD.disasm(bytes(scene[address - section:end - section]), address))
        calls = [x for x in code if x.mnemonic == 'call' and 'rip' in x.op_str]
        assert len(calls) == 1
        target = calls[0].address + calls[0].size + calls[0].operands[0].mem.disp
        jumps = [int(x.op_str, 16) for x in code if x.mnemonic == 'jmp' and x.op_str.startswith('0x')]
        if site == water.SITE:
            assert target == iats[water.EXPORTS[0]]
        elif site == water.PRODUCER:
            assert target == iats[water.EXPORTS[1]]
            # stock replay and the callable trampoline both resume after the 8-byte prologue
            assert jumps.count(water.PRODUCER + 0x10000 + 8) == 2, [hex(j) for j in jumps]
            assert bytes.fromhex(water.PROLOGUE) in bytes(scene[address - section:end - section])
        else:
            assert target == iats[water.EXPORTS[2]]
            mov = [x for x in code if x.mnemonic == 'mov' and x.op_str == f'esi, {hex(site)}']
            assert len(mov) == 1, site
            replays = [x for x in code if x.mnemonic == 'call' and x.op_str.startswith('qword ptr [rax')]
            assert len(replays) == 1 and replays[0].bytes.hex() == original
            assert jumps.count(rva + 6) == 2, (hex(site), [hex(j) for j in jumps])  # after replay / skip
        assert code[-1].mnemonic == 'ud2'


def verify_arena():
    text = ARENA.read_text(encoding='utf-8')
    names = text[:text.index('    if observe_map_stream:')]
    tail = names[names.rindex('ACCEL_POINTER_SLOT'):]
    assert tail.index('WATER_READBACK') < tail.index('CTX_INTERFACE')
    assert re.search(r'\+ CTX_INTERFACE[^\n]*\n\s*\)', tail), 'CTX_INTERFACE is not the last IAT name group'
    # r58: the r57-menu stage installs the water cuts with the row-181 group (before ph_g2),
    # not after accel_pointer_slot; only their relative order matters.
    body = text[text.index('\ndef attach('):]
    assert body.count('install_water_readback(') == body.count('install_ctx_interface(') == 1
    assert body.index('install_water_readback(') < body.index('install_ctx_interface(')


def verify_provider():
    grid = (ROOT / 'crates/skylinevice-arena-host/src/prim/startup_prim_grid_roots.rs').read_text(encoding='utf-8')
    water = RUST.read_text(encoding='utf-8')
    g5 = (ROOT / 'crates/skylinevice-arena-host/src/sched/startup_row180_ph_g5.rs').read_text(encoding='utf-8')
    comp = (ROOT / 'crates/skylinevice-arena-host/src/abi/startup_arena_composition.rs').read_text(encoding='utf-8')
    assert 'register_record_mapping(g5_record_mapping)' in grid
    assert 'pub(crate) fn g5_record_mapping(' in grid and 'pub(crate) fn retired_g5_record(' in grid
    assert 'retired_g5_record(image, root)' in water
    assert 'water_readback::retire_ring(image, shell)' in g5
    w, r = comp.index('water_readback::retire_device()'), comp.index('startup_prim_grid_roots::retire_device()')
    assert w < r, 'ring receipts must retire before the grid roots tombstone'


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--elf', default=ELF, type=Path)
    p.add_argument('--stock', default=STOCK, type=Path)
    p.add_argument('--base-stage', default=INTEG, type=Path, help='stage without the r57 cuts')
    p.add_argument('--archive', type=Path)
    a = p.parse_args()
    a.archive = shader_argument(p, a.archive)
    elf, stock = Elf(a.elf), Pe(a.stock)
    baseline = Pe(a.base_stage) if a.base_stage.exists() else None
    for va, raw in water.windows():
        b = bytes.fromhex(raw)
        assert elf.read(va, len(b)) == stock.read(va, len(b)) == b, f'{va:08X}'
        if baseline is not None:
            assert baseline.read(va, len(b)) == b, f'baseline stage already patches {va:08X}'
    sites, paths = rust_tables()
    verify_sites(elf, sites)
    verify_join(a.archive, sites, paths)
    verify_thunks(stock)
    if baseline is not None:
        verify_thunks(baseline)
    verify_arena()
    verify_provider()
    print(f'{len(water.windows())} windows, {len(sites)} bind sites joined to SRT paths, '
          f'{2 + len(water.BIND_SITES)} thunks and arena wiring verified'
          + ('' if baseline else ' (no baseline stage)'))


if __name__ == '__main__':
    main()
