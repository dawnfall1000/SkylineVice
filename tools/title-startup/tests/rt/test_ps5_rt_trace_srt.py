"""Standalone host fixture for the SR recorder evidence (no DLL or title boot)."""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import mmap
import os
from pathlib import Path
import re
import struct
import subprocess
import unittest

import ps5_rt_srt_scan as scan

HERE = _SV_START
ROOT = HERE.parents[1]


class SrTraceSrt(unittest.TestCase):
    def test_host_records(self):
        target = ROOT / 'target' / 'wk-rttrace2' / 'host-fixture'
        target.mkdir(parents=True, exist_ok=True)
        executable = target / ('srt.exe' if os.name == 'nt' else 'srt')
        subprocess.run([
            'rustc', '--edition=2021', '--test',
            str(_SV_ROOT / "crates/skylinevice-arena-host/tests/startup_rt_trace_srt_fixture.rs"),
            '-o', str(executable),
        ], cwd=ROOT, check=True)
        subprocess.run([str(executable)], cwd=ROOT, check=True)

    def test_local_dump_matches_all_44_rust_stage_records(self):
        if not scan.RPF.is_file():
            self.skipTest('local retail shaders.rpf not mounted')
        source = (_SV_ROOT / "crates/skylinevice-arena-host/src/rt/startup_rt_trace_srt.rs").read_text(encoding='utf8')
        parent = (_SV_ROOT / "crates/skylinevice-arena-host/src/rt/startup_rt_trace.rs").read_text(encoding='utf8')
        catalog = {int(i): n for i, n in re.findall(
            r'SrEffect::Tracing, pass: (\d+), stage: \d+, name: "([^"]+)"', parent)}
        headers = re.findall(r'\((\d+),(\d+),(\d+),(0x[0-9a-f]+|\d+),\[(\d+),(\d+)\]\)', source)
        self.assertEqual(len(catalog), 44)
        self.assertEqual(len(headers), 44)
        with scan.open_rpf() as data:
            stages = scan.scan(data)
        self.assertEqual(set(stages), set(catalog.values()))
        groups = ([8, 8, 1], [64, 1, 1], [8, 4, 1], [32, 1, 1])
        for ordinal, (wg, srt, user, modifier, op6, op7) in enumerate(headers):
            row = stages[catalog[ordinal]]
            with self.subTest(pass_=ordinal):
                self.assertEqual(row['ordinal'], ordinal)
                self.assertEqual(row['workgroup'], groups[int(wg)])
                self.assertEqual((row['srt_dwords'], row['user_sgprs']), (int(srt), int(user)))
                self.assertEqual(row['modifier'], int(modifier, 0))
                self.assertFalse(row['modifier'] & 0x20)
                self.assertEqual([sum(op['op'] == k for op in row['bvh']) for k in (0xE6, 0xE7)],
                                 [int(op6), int(op7)])
                direct = {i: v for i, v in enumerate(row['direct_slots']) if v is not None}
                self.assertEqual(direct, {1: 0, 4: 10} if ordinal in (24, 25, 26, 27, 31) else {1: 0})

    def test_original_elf_distinguishes_indirect_offset_and_flags(self):
        elf = ROOT / '_decomp/ps5-retail/eboot.elf'
        if not elf.is_file():
            self.skipTest('local retail ELF not present')
        source = (_SV_ROOT / "crates/skylinevice-arena-host/src/rt/startup_rt_trace_srt.rs").read_text(encoding='utf8')
        sites = re.findall(r'\bsite\(0x[0-9a-f]+,(0x[0-9a-f]+),[^\n]+', source)
        self.assertEqual(len(sites), 20)
        self.assertEqual(len(set(sites)), len(sites))
        with elf.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
            self.assertEqual(data[:6], b'\x7fELF\x02\x01')
            phoff, = struct.unpack_from('<Q', data, 32)
            phsize, phnum = struct.unpack_from('<HH', data, 54)
            loads = [struct.unpack_from('<II6Q', data, phoff + i * phsize) for i in range(phnum)]

            def at(va, size):
                for kind, flags, off, base, _, length, _, _ in loads:
                    if kind == 1 and flags & 1 and base <= va and va + size <= base + length:
                        start = off + va - base
                        return data[start:start + size]
                self.fail(f'failed to map executable ELF VA {va:#x}')

            def rel32(va, opcode):
                op, imm = struct.unpack('<Bi', at(va, 5))
                self.assertEqual(op, opcode)
                return va + 5 + imm

            for site in map(lambda va: int(va, 16), sites):
                with self.subTest(site=f'{site:#x}'):
                    direct = site in {0x0632dd8b, 0x0632de46, 0x0632ea09, 0x0632fb3d,
                                      0x06330bd8, 0x06331703, 0x06331989}
                    self.assertEqual(rel32(site, 0xE8), 0x920B80 if direct else 0x923CB0)
            self.assertEqual(at(0x923d97, 7), bytes.fromhex('41 8b 96 a0 e6 01 00'))  # flags in edx
            self.assertEqual(at(0x923db5, 2), bytes.fromhex('89 de'))  # saved caller arg in esi
            self.assertEqual(rel32(0x923dc5, 0xE9), 0x08f69120)


if __name__ == '__main__':
    unittest.main()
