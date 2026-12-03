"""Exercise the candidate publication retirement windows without booting retail."""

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


import ctypes as C
import mmap
import struct
import unittest

from tests.prim.test_ps5_prim_typedgrid import ROOT, elf_bytes, pe_bytes


GRID_READERS = (
    (0x02D75983, '488b05aefb330a488b5008'),
    (0x02D75B65, '488b15ccf9330a498b074c89ffff9098000000'),
    (0x02D75BF9, '488b3538f9330a498b074c89ffba05000000ff90b0010000'),
    (0x02D75CD0, '488b0539f8330a4c89ff488b7028498b07ff90a0020000'),
    (0x02D75D72, '488b0597f7330a0fb73532f8330a4c89ff488b5028498b07ff90d8000000'),
    (0x02D75DE9, '488b0520f7330a0fb735bbf7330a4c89ff488b5028498b07ff90d8000000'),
)
# Constructor's type-0/other branch and common publication.
CONSTRUCTOR = ((0x03E95D1C, '488d0dc56854064c897808488908498904de'),
               (0x03E95D67, '488d0d5a655406'))
GRID_VTABLES = {
    0x0A3DC2C8: (0x00226C20, 0x00226090, 0x0023F290, 0x00B77B70, 0x00226E30, 0x08550420),
    0x0A3DC5E8: (0x00226C20, 0x00127670, 0x0025A160, 0x00264700, 0x002272E0, 0x08551F30),
}


class Retirement(unittest.TestCase):
    def test_grid_frontiers_and_constructor_vtables(self):
        slots = {base + s: dest for base, methods in GRID_VTABLES.items()
                 for s, dest in zip((0x98, 0xD8, 0x1B0, 0x2A0, 0x168, 0x170), methods, strict=True)}
        with (ROOT / '_decomp/ps5-retail/eboot.elf').open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
            for va, hex_bytes in GRID_READERS + CONSTRUCTOR:
                self.assertEqual(elf_bytes(data, va, len(hex_bytes)//2), bytes.fromhex(hex_bytes), hex(va))
            phoff, = struct.unpack_from('<Q', data, 32)
            phsize, phnum = struct.unpack_from('<HH', data, 54)
            dynamic = next((off, n) for typ, _, off, _, _, n, *_ in (
                struct.unpack_from('<IIQQQQQQ', data, phoff + i*phsize) for i in range(phnum)) if typ == 2)
            tags = dict(struct.iter_unpack('<QQ', data[dynamic[0]:sum(dynamic)]))
            self.assertEqual(tags[9], 24)
            rela = elf_bytes(data, tags[7], tags[8])
            self.assertEqual({a: (kind, addend) for a, kind, addend in struct.iter_unpack('<QQq', rela) if a in slots},
                             {a: (8, dest) for a, dest in slots.items()})
        for stage in ('ps5-boot-current', 'ps5-boot-native-menu-regular-ui-smh-pe'):
            with (ROOT / 'target' / stage / 'retail.exe').open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
                peoff, = struct.unpack_from('<I', data, 0x3c)
                base, = struct.unpack_from('<Q', data, peoff + 24 + 24)
                for va, hex_bytes in GRID_READERS + CONSTRUCTOR:
                    self.assertEqual(pe_bytes(data, va + 0x10000, len(hex_bytes)//2), bytes.fromhex(hex_bytes), hex(va))
                for va, dest in slots.items():
                    self.assertEqual(struct.unpack('<Q', pe_bytes(data, va + 0x10000, 8))[0], base + 0x10000 + dest, hex(va))

    def test_windows(self):
        import installers.prim.attach_ps5_prim_bindreaders as mod

        elf = ROOT / '_decomp/ps5-retail/eboot.elf'
        pes = [ROOT / 'target' / stage / 'retail.exe' for stage in (
            'ps5-boot-current', 'ps5-boot-native-menu-regular-ui-smh-pe',
        )]
        for path, get, shift in [(elf, elf_bytes, 0), *[(pe, pe_bytes, 0x10000) for pe in pes]]:
            with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
                for va, hex_bytes in mod.WINDOWS:
                    expected = bytes.fromhex(hex_bytes)
                    self.assertEqual(get(data, va + shift, len(expected)), expected, (path, hex(va)))
                if shift:
                    patches, code = [], bytearray()
                    read = lambda r, n: pe_bytes(data, r, n)
                    self.assertEqual(mod.install_prim_bindreaders(code, 0x10000000,
                                     lambda _: 0x11000000, lambda *p: patches.append(p), read), len(mod.WINDOWS))
                    self.assertEqual([p[0] for p in patches], [va + shift for va, _ in mod.WINDOWS])
                    for va, _ in mod.WINDOWS:
                        bad = lambda r, n: b'\xcc' * n if r == va + shift else read(r, n)
                        with self.assertRaises(ValueError):
                            mod.install_prim_bindreaders(bytearray(), 0x10000000, lambda _: 0x11000000,
                                                        lambda *_: self.fail('partial patch'), bad)

    def test_x64_replay_after_native_or_stock_retire(self):
        import installers.prim.attach_ps5_prim_bindreaders as mod

        k32 = C.WinDLL('kernel32', use_last_error=True)
        k32.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
        k32.VirtualAlloc.restype = C.c_void_p
        k32.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
        image = k32.VirtualAlloc(None, 0xC100000, 0x2000, 0x01)
        self.assertTrue(image)
        committed = set()

        def put(rva, data):
            page = rva & ~0xfff
            if page not in committed:
                self.assertEqual(k32.VirtualAlloc(image + page, 0x1000, 0x1000, 0x40), image + page)
                committed.add(page)
            C.memmove(image + rva, bytes(data), len(data))

        calls = []
        replacement = [False]

        @C.WINFUNCTYPE(C.c_uint32, C.c_size_t, C.c_uint32, C.c_size_t)
        def retire(base, va, owner):
            cell_addr = owner + 8 if va == mod.HAIR else image + mod.NEAR_CELL + 0x10000
            cell = C.c_uint64.from_address(cell_addr)
            calls.append((base, va, owner, cell.value))
            if replacement[0]:
                cell.value = 0
            return 0

        try:
            owner_rva = 0x7000
            owner = image + owner_rva
            # SysV callback -> Win64 callback, leaving shadow space and aligning RSP.
            put(0x1800, bytes.fromhex('4883ec284989d089f24889f948b8') +
                struct.pack('<Q', C.cast(retire, C.c_void_p).value) + bytes.fromhex('ffd04883c428c3'))
            put(0x2800, struct.pack('<Q', image + 0x1800))
            call = C.WINFUNCTYPE(C.c_size_t)(image + 0x1100)
            for i, (va, original) in enumerate(mod.WINDOWS):
                rva = va + 0x10000
                site = 0x3000 + 0x1000 * i
                put(site, mod.retire_thunk(site, va, 0x2800, original))
                # Preserve Win64 nonvolatiles clobbered by mock stock continuation.
                caller = bytes.fromhex('5753415648bf') + struct.pack('<Q', owner) + b'\xe8'
                caller += struct.pack('<i', site - (0x1100 + len(caller) + 4)) + bytes.fromhex('415e5b5fc3')
                put(0x1100, caller)
                put(rva + len(bytes.fromhex(original)), bytes.fromhex('4c89f0c3' if va == mod.HAIR else '4889d8c3'))
                cell = owner_rva + 8 if va == mod.HAIR else mod.NEAR_CELL + 0x10000
                for native in (False, True):
                    replacement[0] = native
                    put(cell, struct.pack('<Q', 0x1234))
                    self.assertEqual(call(), 0 if native else 0x1234)
                    self.assertEqual(calls[-1], (image, va, owner, 0x1234))
            self.assertEqual(len(calls), 4)
        finally:
            k32.VirtualFree(image, 0, 0x8000)


if __name__ == '__main__':
    unittest.main()
