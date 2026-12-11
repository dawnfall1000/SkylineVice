"""te3ff: entry cuts of 00090520 / 00090C10 / 08535B30 / 0023F890 / 0023CC20 (GPU-free).

Checks, without the title or a staged PE:
1. the five stock entries are ``push rbp; mov rbp,rsp; push r15`` in the original ELF (when present);
2. the installer cuts exactly those entries, byte-checked, each to its own thunk, in the pinned order;
3. the thunk bytes: argument save/restore, 16-byte call alignment (stack accounting), the call
   through the export's IAT, the image register of the two bookkeeping cuts, the seventh stack
   argument of 08535B30, the ``handled`` test and the stock replay (prologue + jump to entry+6);
4. every export the installer lists exists as ``extern "sysv64"`` function in the Rust sources and the
   arena attach registers the installer;
5. the thunk replays the stock prologue for a declined context (no byte of the stock body is lost).

usage: py -3.12 tools/title-startup/tests/prim/test_ps5_render_state_publish.py [--elf ELF]
"""

import argparse
import struct
import sys
import unittest
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())
sys.path.insert(0, str(ROOT / "tools/title-startup"))

from installers.prim import attach_ps5_render_state_publish as cut  # noqa: E402

DEFAULT_ELF = Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf")
ELF_SHIFT = 0x4000
PE = 0x10000
SCENE_RVA = 0x0A000000
IAT_BASE = 0x0B000000


def iat_of(name):
    return IAT_BASE + 8 * cut.EXPORTS.index(name)


def install():
    code = bytearray(b"\xcc" * 32)
    patches = []

    def retarget(site, original, target, opcode):
        patches.append((site, original, target, opcode))

    thunks = cut.install_render_state_publish(code, SCENE_RVA, iat_of, retarget)
    return code, patches, thunks


class Thunks(unittest.TestCase):
    def test_every_entry_is_cut_once_in_order(self):
        code, patches, thunks = install()
        self.assertEqual([p[0] for p in patches], [va + PE for va, *_ in cut.CUTS])
        self.assertEqual([va for va, *_ in cut.CUTS], [0x00090520, 0x00090C10, 0x08535B30, 0x0023F890, 0x0023CC20])
        for site, original, target, opcode in patches:
            self.assertEqual(original, "554889e54157")
            self.assertEqual(opcode, b"\xe9")
        self.assertEqual([p[2] for p in patches], list(thunks))
        # Thunks are laid out back to back after the existing scene code.
        self.assertEqual(thunks[0], SCENE_RVA + 32)
        for a, b in zip(thunks, thunks[1:]):
            self.assertGreater(b, a)
        self.assertEqual(len(code), 32 + (thunks[-1] - thunks[0]) + len(self.thunk(len(cut.CUTS) - 1)))

    def thunk(self, index):
        va, export, lea, stack = cut.CUTS[index]
        return cut.build_thunk(0x1000, va + PE, iat_of(export), lea, stack)

    def test_thunk_shape_and_stack_accounting(self):
        for index, (va, export, lea, stack) in enumerate(cut.CUTS):
            base = 0x1000
            t = cut.build_thunk(base, va + PE, iat_of(export), lea, stack)
            at = 0
            # Six argument registers saved.
            self.assertEqual(t[at:at + 8].hex(), "57" "56" "52" "51" "4150" "4151")
            at += 8
            depth = 8 + 48  # entry rsp = 8 mod 16, plus the six pushes
            if stack:
                self.assertEqual(t[at:at + 4].hex(), "4883ec10")
                at += 4
                depth += 16
                # push qword [rsp+72]: entry rsp + 8 = (entry-48-16) + 72
                self.assertEqual(t[at:at + 4].hex(), "ff742448")
                at += 4
                depth += 8
            else:
                self.assertEqual(t[at:at + 4].hex(), "4883ec08")
                at += 4
                depth += 8
            if lea is not None:
                self.assertEqual(t[at:at + len(lea) // 2].hex(), lea)
                at += len(lea) // 2
                rel, = struct.unpack_from("<i", t, at)
                at += 4
                # lea target = PE base (rva 0)
                self.assertEqual(base + at + rel, 0)
            self.assertEqual(depth % 16, 0, f"{va:#x}: call site must be 16-byte aligned")
            self.assertEqual(t[at:at + 2].hex(), "ff15")
            at += 2
            rel, = struct.unpack_from("<i", t, at)
            at += 4
            self.assertEqual(base + at + rel, iat_of(export))
            self.assertEqual(t[at:at + 4].hex(), "4883c418" if stack else "4883c408")
            at += 4
            self.assertEqual(t[at:at + 3].hex(), "4885d2")  # test rdx,rdx
            at += 3
            self.assertEqual(t[at:at + 2].hex(), "0f84")
            at += 2
            jz, = struct.unpack_from("<i", t, at)
            at += 4
            stock = at + jz
            self.assertEqual(t[at:at + 5].hex(), "4883c430c3")  # add rsp,48 ; ret
            self.assertEqual(at + 5, stock, "the stock arm follows the ret directly")
            self.assertEqual(t[stock:stock + 8].hex(), "4159" "4158" "59" "5a" "5e" "5f")
            self.assertEqual(t[stock + 8:stock + 14].hex(), "554889e54157")
            self.assertEqual(t[stock + 14], 0xE9)
            rel, = struct.unpack_from("<i", t, stock + 15)
            self.assertEqual(base + stock + 19 + rel, va + PE + 6)
            self.assertEqual(len(t), stock + 19)

    def test_chains_in_front_of_an_existing_entry_owner(self):
        owner = 0x0C000000
        cut_site = 0x00090520 + PE
        patched = {cut_site: b"\xe9" + struct.pack("<i", owner - cut_site - 5) + b"\x90"}
        stock = bytes.fromhex(cut.ENTRY_BYTES)
        code = bytearray()
        patches = []
        thunks = cut.install_render_state_publish(
            code, SCENE_RVA, iat_of, lambda *a: patches.append(a), lambda site, n: patched.get(site, stock)[:n])
        self.assertEqual(patches[0][1], patched[cut_site].hex())
        self.assertTrue(all(p[1] == cut.ENTRY_BYTES for p in patches[1:]))
        t = code[:thunks[1] - thunks[0]]
        restore = bytes.fromhex("4159" "4158" "59" "5a" "5e" "5f")
        at = t.rindex(restore) + len(restore)
        self.assertEqual(t[at], 0xE9)
        rel, = struct.unpack_from("<i", t, at + 1)
        self.assertEqual(thunks[0] + at + 5 + rel, owner)
        self.assertEqual(len(t), at + 5)
        with self.assertRaises(ValueError):
            cut.install_render_state_publish(bytearray(), SCENE_RVA, iat_of, lambda *a: None,
                                             lambda site, n: b"\x0f\x0b\x90\x90\x90\x90")

    def test_only_the_typed_publisher_forwards_a_stack_argument(self):
        self.assertEqual([c[3] for c in cut.CUTS], [False, False, True, False, False])

    def test_bookkeeping_cuts_pass_the_image_after_the_stock_arguments(self):
        by_va = {va: lea for va, _, lea, _ in cut.CUTS}
        self.assertEqual(by_va[0x0023F890], "4c8d0d")  # r9: 5 stock arguments
        self.assertEqual(by_va[0x0023CC20], "488d15")  # rdx: 2 stock arguments
        for va in (0x00090520, 0x00090C10, 0x08535B30):
            self.assertIsNone(by_va[va])


class Sources(unittest.TestCase):
    def test_exports_exist_in_rust(self):
        src = "\n".join(
            (ROOT / "crates/skylinevice-arena-host/src/prim/native_geometry" / name).read_text(encoding="utf-8")
            for name in ("transient_publish.rs", "resource_access_entry.rs")
        )
        for name in cut.EXPORTS:
            decl = f'pub unsafe extern "sysv64" fn {name.decode()}('
            self.assertIn(decl, src)
            self.assertIn("#[unsafe(no_mangle)]\n" + decl, src.replace("\r\n", "\n"))

    def test_registered_in_the_arena_attach(self):
        attach = (ROOT / "tools/title-startup/installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8")
        self.assertIn("install_render_state_publish(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)", attach)
        # Chained in front of the integ entry owners: must be installed after them.
        at = attach.index("    install_render_state_publish(")
        for earlier in ("    install_transient_constants(", "    install_boundary_constant_upload(", "    install_resource_access("):
            self.assertLess(attach.index(earlier), at, earlier)
        self.assertIn("+ RENDER_STATE_PUBLISH", attach)


class Elf(unittest.TestCase):
    elf_path = DEFAULT_ELF

    def test_stock_entries(self):
        if not self.elf_path.is_file():
            self.skipTest(f"{self.elf_path} not present")
        with open(self.elf_path, "rb") as f:
            for va, *_ in cut.CUTS:
                f.seek(va + ELF_SHIFT)
                self.assertEqual(f.read(6).hex(), "554889e54157", f"{va:#010x}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--elf", default=str(DEFAULT_ELF))
    args, rest = parser.parse_known_args()
    Elf.elf_path = Path(args.elf)
    unittest.main(argv=[sys.argv[0], *rest])
