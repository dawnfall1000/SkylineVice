"""No-boot row 180 unlit publication/consumer regression."""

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
import struct
import unittest
from importlib.util import find_spec
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
R6 = ROOT / 'target/ps5-boot-current/retail.exe'


class UnlitWarmup(unittest.TestCase):
    def test_removed_writer_and_exact_handoff(self):
        writer, load, fault = observations(ELF, True, [(0x02F36CBE, 7), (0x064D8A38, 7), (0x08541184, 7)])
        self.assertEqual(0x02F36CBE + 7 + int.from_bytes(writer[3:], 'little', signed=True), 0x0BDAF828)
        self.assertEqual(0x064D8A38 + 7 + int.from_bytes(load[3:], 'little', signed=True), 0x0BDAF828)
        self.assertEqual(fault.hex(), '488bbe980c0000')
        self.assertEqual(observations(R6, False, [(0x02F36CBE, 7)])[0], b'\x90' * 7)
        self.assertIsNotNone(find_spec('installers.sched.attach_ps5_row180_unlit_warmup'), 'round-6 writer has no native publication installer')
        from installers.sched.attach_ps5_row180_unlit_warmup import ANCHORS, WINDOWS, install_row180_unlit_warmup
        for path, is_elf in ((ELF, True), (R6, False)):
            checked = WINDOWS | ANCHORS
            self.assertEqual(observations(path, is_elf, [(a, len(bytes.fromhex(b))) for a, b in checked.items()]),
                             [bytes.fromhex(b) for b in checked.values()])
        blob, patches = bytearray(), []
        data = {a: bytes.fromhex(h) for a, h in (WINDOWS | ANCHORS).items()}
        install_row180_unlit_warmup(blob, 0x10000000, lambda _: 0xf000000,
                                    lambda *p: patches.append(p), lambda a, n: data[a-0x10000][:n])
        self.assertEqual([x[0] for x in patches], [0x064E8A69, 0x036C7DE5])
        self.assertTrue(blob)
        for a, original in data.items():
            for i in {0, len(original) - 1}:
                corrupt = bytearray(original)
                corrupt[i] ^= 1
                out, writes = bytearray(), []
                inputs = data.copy()
                inputs[a] = bytes(corrupt)
                with self.assertRaises(ValueError):
                    install_row180_unlit_warmup(out, 0x10000000, lambda _: 0xf000000,
                                                lambda *p: writes.append(p),
                                                lambda x, n: inputs[x-0x10000][:n])
                self.assertEqual((out, writes), (bytearray(), []))

    def test_suffix_reachable_edges_and_stock_continuations(self):
        from capstone import Cs, CS_ARCH_X86, CS_MODE_64
        md = Cs(CS_ARCH_X86, CS_MODE_64)
        blocks = [(0x064D8A69, 0x4a), (0x064D3092, 0x1f), (0x064D8FB4, 7), (0x064E8D2D, 0x1f)]
        binary = observations(ELF, True, blocks)
        self.assertEqual(binary, observations(R6, False, blocks))
        decoded = {i.address: i for (a, _), raw in zip(blocks, binary, strict=True) for i in md.disasm(raw, a)}
        pending, seen, calls, exits = [0x064D8A69, 0x064E8D2D], set(), {}, set()
        while pending:
            pos = pending.pop()
            if pos in seen:
                continue
            seen.add(pos)
            i = decoded[pos]  # No edge may enter unrelated address-ordered cold blocks.
            if i.mnemonic in ('ud2', 'ret'):
                exits.add(pos)
                continue
            if i.mnemonic.startswith('j'):
                pending.append(int(i.op_str, 16))
                if i.mnemonic == 'jmp':
                    continue
            if i.mnemonic == 'call':
                calls[pos] = int(i.op_str, 16)
            pending.append(pos + i.size)
        self.assertEqual(calls, {
            0x064D8A69: 0x08541150, 0x064D8A85: 0x08540FA0,
            0x064D8A92: 0x003A4CA0, 0x064D8A9A: 0x003A4CA0, 0x064D8AA2: 0x003A4CA0,
            0x064D8FB4: 0x08F68A00, 0x064E8D30: 0x1050, 0x064E8D3E: 0x1000,
        })
        self.assertEqual(exits, {0x064D30B0, 0x064D8FB9, 0x064E8D4B})

    def test_native_and_stock_thunks_execute(self):
        from installers.sched.attach_ps5_row180_unlit_warmup import (
            ANCHORS, EXPORTS, FRAME_BIND, PUBLISH, PUBLISH_DIGEST, PUBLISH_END, WARM, WINDOWS,
            emit_unlit_publication, install_row180_unlit_warmup,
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
        install_row180_unlit_warmup(blob, scene, iats, lambda *p: patches.append(p),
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
                emit(pe(dst), movabs('48b8', image+state)+bytes.fromhex('4c8b14244c89503848897840c3'))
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
            self.assertEqual(wrapper(pe(PUBLISH)), trap_sentinel)
            cells[0] = 2
            self.assertEqual(wrapper(pe(WARM)), trap_sentinel)
            self.assertEqual(wrapper(pe(WARM), r9=1), trap_sentinel)
            self.assertEqual(len(traps), 4)
        finally:
            if handle:
                k32.RemoveVectoredExceptionHandler(handle)
            k32.VirtualFree(image, 0, 0x8000)


if __name__ == '__main__':
    unittest.main()
