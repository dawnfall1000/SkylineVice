"""Exercise the scheduler dispatch splice as x64 without launching the title."""

import ctypes as C
import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.sched import attach_ps5_scheduler_mode as cut


@unittest.skipUnless(sys.platform == "win32" and C.sizeof(C.c_void_p) == 8, "Win64 fixture")
class SchedulerModeThunk(unittest.TestCase):
    def test_exact_latched_dispatch_and_stock_replay(self):
        api = C.WinDLL("kernel32", use_last_error=True)
        api.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
        api.VirtualAlloc.restype = C.c_void_p
        api.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
        api.VirtualFree.restype = C.c_int
        api.AddVectoredExceptionHandler.argtypes = [C.c_ulong, C.c_void_p]
        api.AddVectoredExceptionHandler.restype = C.c_void_p
        api.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
        size = 0x03300000
        image = api.VirtualAlloc(None, size, 0x3000, 0x40)
        self.assertTrue(image)
        self.addCleanup(api.VirtualFree, image, 0, 0x8000)

        def put(rva, data):
            raw = bytes.fromhex(data) if isinstance(data, str) else bytes(data)
            C.memmove(image + rva, raw, len(raw))

        def rel(op, src, dst):
            return bytes([op]) + struct.pack("<i", dst - src - 5)

        site = cut._pe(cut.SITE)
        ret = cut._pe(cut.FRAME_RETURN)
        scene, iat, validate, entry, other_ret = 0x03200000, 0x8000, 0x8100, 0x8200, 0x8410
        put(site - 4, "554889e5")  # fixture prologue: stock RBP return chain
        put(site, cut.ORIGINAL)
        resume = site + len(bytes.fromhex(cut.ORIGINAL))
        put(resume, "410f94865ba208005dc3")  # capture stock ZF; pop rbp; ret
        put(ret, cut.FRAME_RETURN_BYTES)
        fragment = bytearray()

        def patch(rva, expected, target, opcode):
            old = bytes.fromhex(expected)
            self.assertEqual(C.string_at(image + rva, len(old)), old)
            put(rva, rel(opcode[0], rva, target).ljust(len(old), b"\x90"))

        cut.install(fragment, scene, iat, lambda r, n: C.string_at(image + r, n), patch)
        put(scene, fragment)
        for caller in [ret, other_ret]:
            put(caller - 5, rel(0xe8, caller - 5, site - 4) + b"\xc3")
        put(iat, struct.pack("<Q", image + validate))
        # Save Win64 r14 and supply owner, initial RAX and call target.
        put(entry, "41564989ce4889d041ffd0415ec3")
        call = C.WINFUNCTYPE(C.c_uint64, C.c_void_p, C.c_uint64, C.c_void_p)(image + entry)
        owner = C.create_string_buffer(0x8a260)
        requested = C.c_uint8.from_buffer(owner, 0x8a259)
        zf = C.c_uint8.from_buffer(owner, 0x8a25b)
        observed_image = C.c_uint64.from_address(image + 0x8020)
        observed_request = C.c_uint32.from_address(image + 0x8028)
        status = C.c_uint32.from_address(image + 0x802c)
        # SysV fixture validates register sourcing. It also simulates a writer
        # publishing a *new* requested byte while the admitted byte is latched.
        put(validate, "4889bf2080000089b72880000041c68659a20800028b872c800000c3")

        trap = image + scene + len(fragment) - 2
        self.assertEqual(C.string_at(trap, 2), b"\x0f\x0b")
        hits = []
        callback = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))

        @callback
        def handler(info):
            code = C.c_uint32.from_address(info[0]).value
            rip = C.c_uint64.from_address(info[1] + 0xf8)
            if code != 0xc000001d or rip.value != trap:
                return 0
            hits.append(rip.value)
            # Fixture only: return without executing the stock continuation.
            rip.value = image + 0x8220
            return -1

        put(0x8220, "b8face00005dc3")
        token = api.AddVectoredExceptionHandler(1, handler)
        self.assertTrue(token)
        self.addCleanup(api.RemoveVectoredExceptionHandler, token)

        sentinel = 0x1122334455667777
        status.value = 1
        requested.value = 0
        self.assertEqual(call(owner, sentinel, image + ret - 5), (sentinel & ~0xff))
        self.assertEqual((requested.value, observed_request.value, zf.value), (2, 0, 1))
        self.assertEqual(observed_image.value, image)

        requested.value = 1
        self.assertEqual(call(owner, sentinel, image + ret - 5), (sentinel & ~0xff) | 1)
        self.assertEqual((requested.value, observed_request.value, zf.value), (2, 1, 0))

        observed_image.value = 0
        requested.value = 1
        self.assertEqual(call(owner, sentinel, image + other_ret - 5), (sentinel & ~0xff) | 1)
        self.assertEqual((requested.value, observed_image.value, hits), (1, 0, []))

        status.value = 0
        zf.value = 0xff
        self.assertEqual(call(owner, sentinel, image + ret - 5), 0xcefa)
        self.assertEqual((hits, zf.value), ([trap], 0xff))

    def test_install_refuses_wrong_return_anchor(self):
        with self.assertRaisesRegex(ValueError, "Unexpected stock scheduler return"):
            cut.install(bytearray(), 0x03200000, 0x8000, lambda _, n: b"\x90" * n,
                        lambda *_: self.fail("must not patch unknown stock code"))


if __name__ == "__main__":
    unittest.main()
