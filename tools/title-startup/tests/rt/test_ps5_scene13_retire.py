"""Parent-run GPU-free scene13 installer fixtures. Not run by implementation worker.

Set SKYLINEVICE_ORIGINAL_ELF to the original pinned retail eboot. These inspect
original bytes and emitted x64, and do not load a DLL or run a title/window/GPU.
"""
from pathlib import Path
import hashlib
import os
import struct
import sys
import unittest

ROOT = Path(__file__).resolve().parents[4]
START = ROOT / "tools/title-startup"
sys.path.insert(0, str(START))
from installers.rt.attach_ps5_scene_retire import CUTS, _SPAN_DIGESTS, install_scene_retire
from installers.symbols import sym


class Scene13RetireInstaller(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        import capstone
        cls.md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        cls.md.detail = True
        elf = Path(os.environ.get("SKYLINEVICE_ORIGINAL_ELF", str(ROOT / "_decomp/ps5-retail/eboot.elf")))
        with elf.open("rb") as inp:
            header = inp.read(64)
            phoff = struct.unpack_from("<Q", header, 32)[0]
            entsz, count = struct.unpack_from("<HH", header, 54)
            headers = []
            for i in range(count):
                inp.seek(phoff + i * entsz)
                headers.append(struct.unpack("<IIQQQQQQ", inp.read(56)))
            cls.original = {}
            for site, _, join, *_ in CUTS:
                ph = next(p for p in headers if p[0] == 1 and p[3] <= site and join <= p[3] + p[5])
                inp.seek(ph[2] + site - ph[3])
                cls.original[site + 0x10000] = inp.read(join - site)
        cls.cut = next(cut for cut in CUTS if cut[0] == sym("SceneRetireCutsSite12"))

    def install(self, spans=None):
        spans = self.original if spans is None else spans
        code, patches = bytearray(), []
        install_scene_retire(code, 0x1000, lambda _: 0x4000,
            lambda *patch: patches.append(patch), lambda site, n: spans[site][:n])
        return code, patches

    def test_scene13_complete_span_and_instruction_boundary(self):
        site, overwrite, join, neighbors, registers = self.cut
        span = self.original[site + 0x10000]
        index = CUTS.index(self.cut)
        self.assertEqual(len(span), 122)
        self.assertEqual(hashlib.sha256(span).hexdigest(), _SPAN_DIGESTS[index])
        instructions = list(self.md.disasm(span, site))
        self.assertEqual(instructions[-1].address + instructions[-1].size, join)
        self.assertEqual(bytes(instructions[0].bytes), bytes.fromhex(overwrite))
        self.assertEqual(instructions[0].size, 7)  # independently decoded, NOT fingerprint width16
        self.assertEqual(instructions[1].size, 11)
        self.assertEqual(instructions[1].address, site + 7)
        self.assertEqual(instructions[1].mnemonic, "mov")
        mem = instructions[1].operands[0].mem
        self.assertEqual(site + 7 + 11 + mem.disp, sym("TemporalReconstructionInputReference08"))
        self.assertEqual(instructions[1].operands[1].imm, 0)
        self.assertEqual(join, sym("SceneRetireCutsAnchor3"))
        self.assertEqual(neighbors, ())  # service replays depth clear BEFORE its pair, not after
        self.assertEqual(registers, "bb00000000")

    def test_scene13_every_span_byte_is_checked_before_any_patch(self):
        site = self.cut[0] + 0x10000
        for offset in range(len(self.original[site])):
            spans = dict(self.original)
            changed = bytearray(spans[site])
            changed[offset] ^= 1
            spans[site] = bytes(changed)
            patches = []
            with self.subTest(offset=offset), self.assertRaisesRegex(ValueError, "Scene retirement span mismatch"):
                install_scene_retire(bytearray(), 0x1000, lambda _: 0x4000,
                    lambda *patch: patches.append(patch), lambda at, n: spans[at][:n])
            self.assertEqual(patches, [])

    def test_scene13_cold_replay_and_native_rejoin(self):
        code, patches = self.install()
        site, overwrite, join, *_ = self.cut
        patch = next(p for p in patches if p[0] == site + 0x10000)
        self.assertEqual(patch[1], overwrite)
        self.assertEqual(patch[3], b"\xe9")
        base = patch[2]
        # Last cut is last in the fragment. Decode its actual emitted thunk.
        instructions = list(self.md.disasm(bytes(code[base - 0x1000:]), base))
        jumps = [i for i in instructions if i.mnemonic == "jmp"]
        self.assertIn(site + 0x10000 + 7, [i.operands[0].imm for i in jumps])
        self.assertIn(join + 0x10000, [i.operands[0].imm for i in jumps])
        cold = next(i for i in instructions if i.mnemonic == "mov" and i.op_str.startswith("rbx, qword ptr [rip"))
        self.assertEqual(cold.address + cold.size + cold.operands[1].mem.disp,
                         sym("g_retailSceneFirstWritableFloatView") + 0x10000)
        self.assertTrue(any(i.mnemonic == "mov" and i.op_str == "ebx, 0" for i in instructions))
        self.assertTrue(any(i.mnemonic == "ud2" for i in instructions))


if __name__ == "__main__":
    unittest.main()
