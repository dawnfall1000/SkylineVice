"""Offline checks for the plugin UI attachment boundary (requires Capstone)."""
import mmap
from pathlib import Path
import struct
import sys
import unittest
from unittest.mock import patch

import capstone
from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_REG_RIP

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools/title-startup"))
from gen_graphics_overlay_audit import RetailElf
from installers import symbols
from installers.ui import attach_ps5_plugin_ui as plugin_ui


SYMBOLS = {
    "PluginUiAfterAttach": (0x01D512C7, "4189c741f6c6040f94c0"),
    "PluginUiAttachFailureJump": (0x01D5136A, "e95bffffff"),
    "PluginUiCreate": (0x01D4F9B0, "554889e54157415641554154534881ec78020000"),
    "PluginUiGet": (0x01D49810, "554889e54157415641554154534881ec98000000"),
    "PluginUiSet": (0x01D4C170, "554889e54157415641554154534881ec68040000"),
    "PluginUiInvoke": (0x01D516D0, "554889e54157415641554154534881ec18010000"),
    "PluginUiRelease": (0x01D513D0, "554889e55350b88f0000002347184889fb8d48f883f9037328"),
}
SITE, FAILURE = 0x01D512C7, 0x01D5136A
IAT, SCENE = 0x10000000, 0x11000000


def disassemble(code, address):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    ins = list(md.disasm(code, address))
    assert sum(i.size for i in ins) == len(code), hex(address)
    return ins


def rel32(opcode, source, target):
    return opcode + struct.pack("<i", target - source - 5)


def rip_target(ins):
    mem, = [o.mem for o in ins.operands if o.type == X86_OP_MEM]
    assert mem.base == X86_REG_RIP
    return ins.address + ins.size + mem.disp


class Image:
    """Sparse PE fixture with the same checked branch write interface."""

    def __init__(self, *, remapped=False):
        self.rvas = {
            name: va + symbols.PE_BIAS + (0x800 + i * 0x100 if remapped else 0)
            for i, (name, (va, _)) in enumerate(SYMBOLS.items())
        }
        self.site = self.rvas["PluginUiAfterAttach"]
        self.failure = self.rvas["PluginUiAttachFailureJump"]
        self.data = {}
        self.writes = []
        self.scene = bytearray(b"\xcc")
        for name, (_, raw) in SYMBOLS.items():
            self.write(self.rvas[name], bytes.fromhex(raw))
        self.write(self.site - 5, rel32(b"\xe8", self.site - 5, self.rvas["PluginUiInvoke"]))
        self.write(self.failure - 3, bytes.fromhex("4531ff"))
        self.write(self.failure, rel32(b"\xe9", self.failure, self.site + 3))

    def write(self, rva, data):
        self.data.update((rva + i, byte) for i, byte in enumerate(data))

    def read(self, rva, size):
        return bytes(self.data[rva + i] for i in range(size))

    def retarget(self, site, original, target, opcode):
        assert self.read(site, len(original) // 2).hex() == original
        self.writes.append(site)
        self.write(site, rel32(opcode, site, target).ljust(len(original) // 2, b"\x90"))

    def install(self):
        def resolve(name):
            if name not in self.rvas:
                raise ValueError(f"unresolved ELF symbol {name}")
            return self.rvas[name]

        with patch.object(plugin_ui, "pe_sym", side_effect=resolve):
            plugin_ui.install(self.scene, SCENE, IAT, self.read, self.retarget)


class PluginUiOffline(unittest.TestCase):
    def test_pinned_elf_windows_and_interior_edge(self):
        path = ROOT / "_decomp/ps5-retail/eboot.elf"
        if not path.is_file():
            self.skipTest(f"pinned retail ELF absent: {path}")
        self.assertEqual(symbols.sha256_file(path), symbols.CARRIER_SHA256)
        _, rows = symbols.read_rows(symbols.CARRIER)
        carrier = {row["name"]: row for row in rows if row["name"] in SYMBOLS}
        self.assertEqual(len([r for r in rows if r["name"] in SYMBOLS]), len(SYMBOLS))
        with path.open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
            elf = RetailElf(data)

            def read(va, size):
                at = elf.file_offset(va, size, flags=1)
                return data[at:at + size]

            for name, (va, raw) in SYMBOLS.items():
                row = carrier[name]
                self.assertEqual(int(row["va"], 16), va)
                self.assertEqual(int(row["size"]), len(raw) // 2)
                self.assertEqual(row["stock_bytes"], raw)
                self.assertEqual(read(va, len(raw) // 2).hex(), raw)
            self.assertEqual(read(SITE - 5, 15).hex(), "e8090400004189c741f6c6040f94c0")
            self.assertEqual(read(FAILURE - 3, 8).hex(), "4531ffe95bffffff")

            start, end = 0x01D51120, 0x01D513CD  # whole function, excluding INT3 padding
            instructions = disassemble(read(start, end - start), start)
            interior_edges = [
                (i.address, i.operands[0].imm)
                for i in instructions
                if (i.group(capstone.CS_GRP_JUMP) or i.group(capstone.CS_GRP_CALL))
                and i.operands[0].type == X86_OP_IMM
                and SITE < i.operands[0].imm < SITE + 7
            ]
            self.assertEqual(interior_edges, [(FAILURE, SITE + 3)])

            with patch.object(plugin_ui, "pe_sym", side_effect=lambda n: SYMBOLS[n][0] + symbols.PE_BIAS):
                writes = []
                plugin_ui.install(bytearray(), SCENE, IAT,
                                  lambda rva, size: read(rva - symbols.PE_BIAS, size),
                                  lambda *args: writes.append(args))
            self.assertEqual({w[0] for w in writes}, {SITE + symbols.PE_BIAS, FAILURE + symbols.PE_BIAS})

    def test_branch_replay_and_sysv_abi_at_resolved_addresses(self):
        for remapped in (False, True):
            with self.subTest(remapped=remapped):
                image = Image(remapped=remapped)
                call = image.read(image.site - 5, 5)
                image.install()
                self.assertEqual(len(image.writes), 2)
                self.assertEqual(set(image.writes), {image.site, image.failure})
                self.assertEqual(image.read(image.site - 5, 5), call)
                self.assertEqual(image.read(image.failure - 3, 3).hex(), "4531ff")
                self.assertEqual(image.read(image.site + 5, 5).hex(), "90900f94c0")

                enter, = disassemble(image.read(image.site, 5), image.site)
                fail, = disassemble(image.read(image.failure, 5), image.failure)
                self.assertEqual((enter.mnemonic, fail.mnemonic), ("jmp", "jmp"))
                self.assertEqual(enter.operands[0].imm, SCENE + 1)
                ins = disassemble(image.scene[1:], SCENE + 1)
                self.assertEqual([i.mnemonic for i in ins], [
                    "mov", "test", "je", "push", "sub", "lea", "mov", "mov", "call",
                    "add", "pop", "test", "jmp",
                ])
                self.assertEqual(ins[0].op_str, "r15d, eax")
                self.assertEqual(ins[1].op_str, "al, al")
                self.assertEqual(ins[2].operands[0].imm, ins[-2].address)
                self.assertEqual(fail.operands[0].imm, ins[-2].address)
                self.assertEqual(ins[3].op_str, "rax")
                self.assertEqual(ins[4].op_str, "rsp, 8")  # entry rsp%16=0; push+sub realign
                self.assertEqual(ins[5].operands[0].reg, capstone.x86.X86_REG_RDI)
                self.assertEqual(rip_target(ins[5]), 0)
                self.assertEqual([i.op_str for i in ins[6:8]], ["rsi, r12", "rdx, rbx"])
                self.assertEqual(rip_target(ins[8]), IAT)
                self.assertEqual([i.op_str for i in ins[9:12]], ["rsp, 8", "rax", "r14b, 4"])
                self.assertEqual(ins[-1].operands[0].imm, image.site + 7)

    def test_attestation_refuses_before_writing_either_branch(self):
        for anchor, delta in (
            ("PluginUiAfterAttach", -4),  # call destination
            ("PluginUiAfterAttach", 6),   # replay
            ("PluginUiAfterAttach", 7),   # flag consumer
            ("PluginUiAttachFailureJump", -3),  # xor r15d,r15d
            ("PluginUiAttachFailureJump", 1),   # interior edge
            *((name, 0) for name in SYMBOLS if name not in (
                "PluginUiAfterAttach", "PluginUiAttachFailureJump")),
        ):
            with self.subTest(anchor=anchor, delta=delta):
                image = Image()
                at = image.rvas[anchor] + delta
                image.data[at] ^= 1
                with self.assertRaises(ValueError):
                    image.install()
                self.assertEqual(image.writes, [])
                self.assertEqual(image.scene, b"\xcc")

    def test_missing_remap_refuses_without_falling_back(self):
        for name in SYMBOLS:
            with self.subTest(name=name):
                image = Image()
                del image.rvas[name]  # leave stock bytes at their old coordinates
                with self.assertRaisesRegex(ValueError, name):
                    image.install()
                self.assertEqual(image.writes, [])
                self.assertEqual(image.scene, b"\xcc")


if __name__ == "__main__":
    unittest.main()
