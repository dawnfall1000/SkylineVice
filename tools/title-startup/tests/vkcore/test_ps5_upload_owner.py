"""PR4 attachment preflight and emitted Windows x64 bridge fixture."""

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

import ctypes as c
import pathlib
import struct
import unittest

from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes

ROOT = _SV_ROOT
try:
    import installers.vkcore.attach_ps5_upload_owner as owner
except ModuleNotFoundError as e:
    if e.name != 'attach_ps5_upload_owner':
        raise
    owner = None


class UploadOwnerTests(unittest.TestCase):
    def setUp(self):
        self.assertIsNotNone(owner, 'PR4 installer not implemented')

    def test_preflight(self):
        pe = (ROOT / 'target/ps5-boot-current/retail.exe').read_bytes()
        elf = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
        windows = owner.ANCHORS
        for va, text in windows:
            expected = bytes.fromhex(text)
            self.assertEqual(elf_bytes(elf, va, len(expected)), expected, hex(va))
            self.assertEqual(pe_bytes(pe, va + 0x10000, len(expected)), expected, hex(va))
        for bad_va, _ in windows:
            def read(rva, length):
                data = pe_bytes(pe, rva, length)
                return bytes([data[0] ^ 1]) + data[1:] if rva == bad_va + 0x10000 else data
            with self.assertRaises(ValueError):
                owner.preflight(read)

    def test_x64_copy_dispatch(self):
        # Execute precisely the reader-copy thunk the integrated installer emits.
        from installers.prim.attach_ps5_reader_draws import OP_COPY, entry_thunk
        k = c.WinDLL('kernel32', use_last_error=True)
        k.VirtualAlloc.restype = c.c_void_p
        k.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
        k.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
        size = 0x280000
        addr = k.VirtualAlloc(None, size, 0x3000, 0x40)
        self.assertTrue(addr)
        seen = []
        status = 1
        # Win64 host callback; the stock caller supplies SysV context/dst/src.
        @c.WINFUNCTYPE(c.c_uint32, c.c_size_t, c.c_uint32, c.c_size_t, c.c_size_t, c.c_size_t, c.c_size_t)
        def upload(image, op, ctx, dst, src, unused):
            seen.append((image, op, ctx, dst, src))
            return status
        try:
            c.memmove(addr + 0x20, struct.pack('<Q', c.cast(upload, c.c_void_p).value), 8)
            # IAT target is SysV in production; adapt to ctypes' Win64 callback.
            adapter = bytes.fromhex('4883ec384c894424204c894c24284989c94989d04889f24889f9')
            adapter += b'\xff\x15' + struct.pack('<i', 0x20 - (0x900 + len(adapter) + 6))
            adapter += bytes.fromhex('4883c438c3')
            c.memmove(addr + 0x900, adapter, len(adapter))
            c.memmove(addr + 0x28, struct.pack('<Q', addr + 0x900), 8)
            code = entry_thunk(0x100, OP_COPY, {'draw': 0x28})
            c.memmove(addr + 0x100, bytes(code), len(code))
            # Preserve Windows callee-saved rdi/rsi; set SysV registers and tail into the thunk via call.
            caller = bytes.fromhex('57564883ec084889cf4889d64c89c2')
            caller += b'\xe8' + struct.pack('<i', 0x100 - (0x40 + len(caller) + 5))
            caller += bytes.fromhex('4883c4085e5fc3')
            c.memmove(addr + 0x40, caller, len(caller))
            run = c.WINFUNCTYPE(c.c_size_t, c.c_size_t, c.c_size_t, c.c_size_t)(addr + 0x40)
            run(0x12, 0x34, 0x56)
            self.assertEqual(seen, [(addr, OP_COPY, 0x12, 0x34, 0x56)])
            # The stock replay restores the original registers and prologue.
            continuation = bytes.fromhex('4889f848c1e01048c1e6084809f04809d0415e415f5dc3')
            c.memmove(addr + OP_COPY + 0x10000 + 8, continuation, len(continuation))
            status = 0
            self.assertEqual(run(0x12, 0x34, 0x56), 0x123456)
            self.assertEqual(seen[-1], (addr, OP_COPY, 0x12, 0x34, 0x56))
        finally:
            k.VirtualFree(addr, 0, 0x8000)


if __name__ == '__main__':
    unittest.main()
