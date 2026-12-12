"""te3ff: entry cut of 002EBB00 ApplyEffectTechniqueBindingsToContext (GPU-free).

Checks, without the title or a staged PE:
1. the stock entry is ``push rbp; mov rbp,rsp; push r15`` in the original ELF (when present), and the
   body reads no xmm/ymm and no rcx/r8/r9 before writing them on the non-hook path;
2. the installer checks that entry and both three-step inline model families;
3. the thunk bytes: argument save/restore, 16-byte call alignment, image in rcx and title TLS in r8
   after the three stock arguments, the IAT call, the ``handled`` test and the stock replay;
4. the export exists as ``extern "sysv64"`` in material_bind.rs.

usage: py -3.12 tools/title-startup/tests/prim/test_ps5_world_material.py [--elf ELF]
"""

import argparse
import struct
import sys
import unittest
from pathlib import Path

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "tools/title-startup/installers").is_dir())
sys.path.insert(0, str(ROOT / "tools/title-startup"))

from installers.prim import attach_ps5_world_material as cut  # noqa: E402

DEFAULT_ELF = Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf")
ELF_SHIFT = 0x4000
PE = 0x10000
SCENE_RVA = 0x0A000000
IAT = 0x0B000000
TLS_INDEX = 0x0F621028


def install():
    code = bytearray(b"\xcc" * 32)
    patches = []

    def retarget(site, original, target, opcode):
        patches.append((site, original, target, opcode))

    base = cut.install_world_material(code, SCENE_RVA, {cut.APPLY_BINDINGS: IAT, cut.MODEL_STEP: IAT + 8}.__getitem__, retarget)
    return code, patches, base


class Thunk(unittest.TestCase):
    def test_byte_checked_material_and_model_cuts(self):
        code, patches, base = install()
        self.assertEqual(base, SCENE_RVA + 32)
        self.assertEqual(cut.EXPORTS, (
            b"skylinevice_apply_effect_technique_bindings", b"skylinevice_model_material_step",
        ))
        self.assertEqual([site - PE for site, *_ in patches], [
            0x002EBB00, 0x0009B44A, 0x0009BB48, 0x000A4CDF,
            0x00301545, 0x00301C5F, 0x00305A50,
        ])
        self.assertEqual(patches[0], (0x002EBB00 + PE, "554889e54157", base, b"\xe9"))
        expected = bytearray(cut.build_thunk(base, 0x002EBB00 + PE, IAT))
        for phase, (va, original, _) in enumerate(cut.MODEL_STEPS):
            target = base + len(expected)
            self.assertEqual(patches[phase + 1], (va + PE, original, target, b"\xe9"))
            expected.extend(cut.model_step_thunk(target, phase, IAT + 8))
        self.assertEqual(code[32:], expected)

    def test_thunk_shape(self):
        base = 0x1000
        t = cut.build_thunk(base, 0x002EBB00 + PE, IAT, TLS_INDEX)
        at = 0
        self.assertEqual(t[at:at + 8].hex(), "57" "56" "52" "51" "4150" "4151")
        at += 8
        depth = 8 + 48
        self.assertEqual(t[at:at + 4].hex(), "4883ec08")
        at += 4
        depth += 8
        self.assertEqual(depth % 16, 0, "call site must be 16-byte aligned")
        # lea rcx,[PE base]
        self.assertEqual(t[at:at + 3].hex(), "488d0d")
        rel, = struct.unpack_from("<i", t, at + 3)
        at += 7
        self.assertEqual(base + at + rel, 0)
        # tls = [gs:58h][index] + 1340h in r8
        self.assertEqual(t[at:at + 9].hex(), "65488b042558000000")
        at += 9
        self.assertEqual(t[at:at + 3].hex(), "448b05")
        rel, = struct.unpack_from("<i", t, at + 3)
        at += 7
        self.assertEqual(base + at + rel, TLS_INDEX)
        self.assertEqual(t[at:at + 4].hex(), "4e8b04c0")
        at += 4
        self.assertEqual(t[at:at + 7].hex(), "4981c040130000")
        at += 7
        self.assertEqual(t[at:at + 2].hex(), "ff15")
        rel, = struct.unpack_from("<i", t, at + 2)
        at += 6
        self.assertEqual(base + at + rel, IAT)
        self.assertEqual(t[at:at + 4].hex(), "4883c408")
        at += 4
        self.assertEqual(t[at:at + 3].hex(), "4885d2")
        at += 3
        self.assertEqual(t[at:at + 2].hex(), "0f84")
        jz, = struct.unpack_from("<i", t, at + 2)
        at += 6
        stock = at + jz
        self.assertEqual(t[at:at + 5].hex(), "4883c430c3")
        self.assertEqual(at + 5, stock)
        self.assertEqual(t[stock:stock + 8].hex(), "4159" "4158" "59" "5a" "5e" "5f")
        self.assertEqual(t[stock + 8:stock + 14].hex(), "554889e54157")
        self.assertEqual(t[stock + 14], 0xE9)
        rel, = struct.unpack_from("<i", t, stock + 15)
        self.assertEqual(base + stock + 19 + rel, 0x002EBB00 + PE + 6)
        self.assertEqual(len(t), stock + 19)

    def test_stock_argument_registers_untouched_before_the_save(self):
        t = cut.build_thunk(0x1000, 0x002EBB00 + PE, IAT)
        # rdi/rsi/rdx are the export's first three arguments as they arrived: nothing before the
        # call writes them (rax, rcx, r8 are the only scratch/extra registers).
        body = t[:t.index(bytes.fromhex("ff15"))]
        for forbidden in ("4889c7", "4889c6", "4889c2", "488d3d", "488d35", "488d15"):
            self.assertNotIn(bytes.fromhex(forbidden), body)


class Sources(unittest.TestCase):
    def test_export_exists_in_rust(self):
        src = (ROOT / "crates/skylinevice-arena-host/src/prim/native_geometry/material_bind.rs").read_text(encoding="utf-8")
        src = src.replace("\r\n", "\n")
        decl = 'pub unsafe extern "sysv64" fn skylinevice_apply_effect_technique_bindings('
        self.assertIn("#[unsafe(no_mangle)]\n" + decl, src)
        # Five arguments: three stock ones, then image and tls in the thunk's order.
        tail = src[src.index(decl):].split(")", 1)[0]
        names = [part.split(":")[0].strip() for part in tail[len(decl):].split(",") if part.strip()]
        self.assertEqual(names, ["set", "ctx", "pass_index", "image", "tls"])


class Elf(unittest.TestCase):
    elf_path = DEFAULT_ELF

    def read(self, va, n):
        with open(self.elf_path, "rb") as f:
            f.seek(va + ELF_SHIFT)
            return f.read(n)

    def test_stock_entry(self):
        if not self.elf_path.is_file():
            self.skipTest(f"{self.elf_path} not present")
        self.assertEqual(self.read(0x002EBB00, 6).hex(), "554889e54157")

    def test_inputs_are_rdi_rsi_edx_only(self):
        if not self.elf_path.is_file():
            self.skipTest(f"{self.elf_path} not present")
        try:
            import capstone
        except ImportError:
            self.skipTest("capstone not installed")
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        md.detail = True
        body = self.read(0x002EBB00, 0x002EBB4F - 0x002EBB00)
        # Entry block up to the first ecx write (002EBB4A mov ecx,0x90F) on the non-hook path
        # (002EBB34 jne is the qword_A3E9DF0 profile hook): no read of rcx/r8/r9 or any vector reg.
        extra = {"rcx", "ecx", "cx", "cl", "ch", "r8", "r8d", "r8w", "r8b", "r9", "r9d", "r9w", "r9b"}
        last = None
        for insn in md.disasm(body, 0x002EBB00):
            last = insn
            regs_read, _ = insn.regs_access()
            for name in (insn.reg_name(r) for r in regs_read):
                if insn.address == 0x002EBB4A:
                    continue
                self.assertNotIn(name, extra, f"{insn.address:#x} {insn.mnemonic} {insn.op_str} reads {name}")
                self.assertNotIn("mm", name, f"{insn.address:#x} reads {name}")
        self.assertEqual((last.address, last.mnemonic, last.op_str), (0x002EBB4A, "mov", "ecx, 0x90f"))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--elf", default=str(DEFAULT_ELF))
    args, rest = parser.parse_known_args()
    Elf.elf_path = Path(args.elf)
    unittest.main(argv=[sys.argv[0], *rest])
