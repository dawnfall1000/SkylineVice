"""No-title checks for the row-180 tail route and scheduler witnesses."""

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
import hashlib
import os
import struct
import unittest
from pathlib import Path

from tests.prim.test_ps5_prim_agcdirect import ROOT, observations
from installers.sched.attach_ps5_row180_tail import (
    ANCHORS, EXPORTS, PUBLISH, PUBLISH_END, WINDOWS, install_row180_tail,
    preflight_publication,
)

ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'


class Row180Tail(unittest.TestCase):
    def test_preflight_and_atomic_refusal(self):
        windows = {a: bytes.fromhex(h) for a, h in (WINDOWS | ANCHORS).items()}
        requests = [(a, len(b)) for a, b in windows.items()]
        for path, is_elf in ((ELF, True), (BASELINE, False)):
            self.assertEqual(observations(path, is_elf, requests), list(windows.values()))
            raw, = observations(path, is_elf, [(PUBLISH, PUBLISH_END - PUBLISH)])
            preflight_publication(lambda rva, n: raw)
            with self.assertRaises(ValueError):
                preflight_publication(lambda rva, n: b'\xcc' + raw[1:])
        for a, raw in windows.items():
            for i in {0, len(raw) - 1}:
                corrupt = windows | {a: raw[:i] + bytes([raw[i] ^ 1]) + raw[i+1:]}
                blob, writes = bytearray(), []
                with self.assertRaisesRegex(ValueError, f'{a:#010x}'):
                    install_row180_tail(blob, 0x10000000, lambda _: 0xf000000,
                                        lambda *p: writes.append(p),
                                        lambda rva, n: corrupt[rva-0x10000][:n])
                self.assertEqual((blob, writes), (bytearray(), []))

    def test_witnesses_are_distinct_original_edges(self):
        sizes = [(0x0449C706, 12), (0x01848C99, 27), (0x064E8D43, 9)]
        join, tick, leave = observations(ELF, True, sizes)
        self.assertEqual(join.hex(), 'e8350f0000488b1d8ef58309')
        self.assertEqual(0x0449C70B + struct.unpack_from('<i', join, 1)[0], 0x0449D640)
        self.assertEqual(tick.hex(), '803d54497609010f85cd000000488b053b414a0c80b8b301000001')
        self.assertEqual(leave.hex(), 'b0014883c4085b5dc3')

    @unittest.skipUnless(os.getenv('SKYLINEVICE_ROW180_TAIL_PE'), 'set scratch PE to verify attach')
    def test_scratch_attach_readback(self):
        pe = Path(os.environ['SKYLINEVICE_ROW180_TAIL_PE'])
        requests = [(a, 1) for a in WINDOWS] + [(PUBLISH, 24), (0x01848C99, 27)]
        warm, frame, publish, tick = observations(pe, False, requests)
        self.assertEqual((warm, frame), (b'\xe9', b'\xe9'))
        self.assertTrue(publish.startswith(bytes.fromhex('488d3d')))
        self.assertIn(bytes.fromhex('84c075020f0b'), publish)
        self.assertEqual(tick, observations(ELF, True, [requests[-1]])[0])

    def test_native_and_stock_thunks_execute(self):
        from installers.sched.attach_ps5_row180_tail import (
            ANCHORS, EXPORTS, FRAME_BIND, PUBLISH, PUBLISH_DIGEST, PUBLISH_END, WARM, WINDOWS,
            emit_unlit_publication, install_row180_tail,
        )
        pe = lambda elf: elf + 0x10000
        source = observations(ELF, True, [(PUBLISH, PUBLISH_END-PUBLISH)])[0]
        self.assertEqual(hashlib.sha256(source).hexdigest(), PUBLISH_DIGEST)
        k32 = c.WinDLL('kernel32', use_last_error=True)
        k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
        k32.VirtualAlloc.restype = c.c_void_p
        k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
        k32.AddVectoredExceptionHandler.argtypes = [c.c_ulong, c.c_void_p]
        k32.AddVectoredExceptionHandler.restype = c.c_void_p
        k32.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
        image = k32.VirtualAlloc(None, 0x10100000, 0x2000, 4)
        self.assertTrue(image)
        scene, iat, mock, state, entry = (0x10000000, 0xf000000, 0xf010000, 0xf020000, 0xf030000)
        iats = lambda n: iat + 8 * EXPORTS.index(n)
        blob, patches = bytearray(), []
        windows = {a: bytes.fromhex(h) for a, h in (WINDOWS | ANCHORS).items()}
        install_row180_tail(blob, scene, iats, lambda *p: patches.append(p),
                                    lambda rva, n: windows[rva-0x10000][:n])

        def emit(rva, code, protection=0x40):
            code = bytes.fromhex(code) if isinstance(code, str) else bytes(code)
            self.assertTrue(k32.VirtualAlloc(image+rva, len(code), 0x1000, protection))
            c.memmove(image+rva, code, len(code))

        def rel(op, site, dst):
            op = bytes.fromhex(op)
            return op + struct.pack('<i', dst-site-len(op)-4)

        def movabs(op, value):
            return bytes.fromhex(op) + struct.pack('<Q', value)

        def wrapper(to, r9=0):
            begin = bytes.fromhex('55575641574883ec184889e5')  # Win64 nonvolatiles + aligned stack
            parent = 0x06F653B8 if to == pe(PUBLISH) else 0x064E8D2D
            begin += movabs('48b8', image+pe(parent)) + bytes.fromhex('48894508')
            begin += movabs('48bf', 0x1122334455667788) + movabs('48be', 0x2233445566778899)
            begin += bytes.fromhex('ba5c000000b904000000') + movabs('49b8', 0x3344556677889900)
            begin += movabs('49b9', r9)
            emit(entry, begin + rel('e9', entry+len(begin), to))
            return c.WINFUNCTYPE(c.c_uint64)(image+entry)()

        end = '4883c418415f5e5f5dc3'
        trap_sentinel = 0xBAD
        traps = []
        handle = None
        try:
            emit(scene, blob)
            emit(iat, struct.pack('<3Q', image+mock, image+mock, image+mock), 4)
            emit(state, bytes(80), 4)
            cells = (c.c_uint64 * 10).from_address(image+state)
            emit(mock, movabs('48b8', image+state) + bytes.fromhex(
                '488978084889701048895018488948204c8940284c8948308b00c3'))
            for site, _, dst, _ in patches:
                emit(site, rel('e9', site, dst))
            for site, dst in ((WARM, 0x08541150), (FRAME_BIND, 0x011DE090)):
                # Record the stock callee return word and original first argument.
                emit(pe(dst), movabs('48b8', image+state)+bytes.fromhex('4c8b14244c895038488978404c894848c3'))
                emit(pe(site+5), 'b8a5000000'+end)
            emit(pe(0x064D8A8A), '4c89f8'+end)  # R15 must be zero on native cleanup
            publish = emit_unlit_publication(iats)
            emit(pe(PUBLISH), publish)
            emit(pe(PUBLISH_END), 'b877000000'+end)
            emit(entry+0x100, 'b8ad0b0000'+end)
            allowed = {image+patches[1][2]-2, image+scene+len(blob)-2,
                       image+pe(PUBLISH)+publish.index(b'\x0f\x0b')}

            @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
            def veh(info):
                rip = c.c_uint64.from_address(info[1]+0xf8)
                if c.c_uint32.from_address(info[0]).value != 0xc000001d or rip.value not in allowed:
                    return 0
                traps.append(rip.value)
                rip.value = image+entry+0x100
                return -1

            handle = k32.AddVectoredExceptionHandler(1, veh)
            self.assertTrue(handle)
            cells[0] = 1
            self.assertEqual(wrapper(pe(PUBLISH)), 0x77)
            self.assertEqual(list(cells[1:3]), [image, image+pe(0x06F653B8)])
            self.assertEqual(wrapper(pe(WARM)), 0)
            self.assertEqual(list(cells[1:7]), [image, 0x2233445566778899, 0x5c, 4,
                                              0x3344556677889900, image+pe(0x064E8D2D)])
            self.assertEqual(wrapper(pe(FRAME_BIND)), trap_sentinel)
            self.assertEqual(cells[2], 0x1122334455667788)
            cells[0] = 0
            for site in (WARM, FRAME_BIND):
                self.assertEqual(wrapper(pe(site)), 0xa5)
                self.assertEqual(list(cells[7:9]), [image+pe(site+5), 0x1122334455667788])
            self.assertEqual(wrapper(pe(WARM), r9=0xEEDD), 0xa5)
            self.assertEqual(cells[6], 0)  # invalid marker passed only to native classifier
            self.assertEqual(cells[9], 0xEEDD)  # original R9 to stock
            self.assertEqual(wrapper(pe(PUBLISH)), trap_sentinel)
            cells[0] = 2
            self.assertEqual(wrapper(pe(WARM)), trap_sentinel)
            self.assertEqual(wrapper(pe(WARM), r9=1), trap_sentinel)
            self.assertEqual(len(traps), 4)
        finally:
            if handle:
                k32.RemoveVectoredExceptionHandler(handle)
            k32.VirtualFree(image, 0, 0x8000)


if __name__ == "__main__":
    unittest.main()
