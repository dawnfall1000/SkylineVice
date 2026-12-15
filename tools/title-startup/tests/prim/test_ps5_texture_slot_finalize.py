"""Exercise the C0 finalizer through its original pending store or native rejoin."""

import itertools
from pathlib import Path
import struct
import sys
import unittest

import capstone
from capstone.x86_const import X86_REG_RIP
from unicorn import Uc, UC_ARCH_X86, UC_MODE_64, UC_HOOK_CODE
import unicorn.x86_const as x

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.prim.attach_ps5_texture_slot_finalize import emit_finalize, pending_registers


IMAGE = 0x1_0000_0000
PE = IMAGE + 0x10000
SITE = 0x009335A8
LEAF = PE + 0x0092E0D0
BASE, IAT = 0xA000000, 0xB000000
EXPORT, STACK, CTX = 0x4_0000_0000, 0x5_0000_0000, 0x6_0000_0000
SAVED = {"rbx": 3, "rbp": 5, "r12": 12, "r13": 13, "r14": 14, "r15": 15}


def reg(name):
    return getattr(x, "UC_X86_REG_" + name.upper())


def pending_store(ctx, slot):
    # mov word ptr [ctx + slot*2 + 6200h],0
    base, index = SAVED[ctx], SAVED[slot]
    rex = 0x40 | (index >> 3) << 1 | (base >> 3)
    sib = 0x40 | (index & 7) << 3 | (base & 7)
    prefix = bytes([rex]) if rex != 0x40 else b""
    return b"\x66" + prefix + struct.pack("<BBBIH", 0xC7, 0x84, sib, 0x6200, 0)


class FinalizeTest(unittest.TestCase):
    def run_window(self, ctx, slot, handled, *, site=SITE, prefix=b""):
        u = Uc(UC_ARCH_X86, UC_MODE_64)
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        md.detail = True
        start = PE + site
        store = pending_store(ctx, slot)
        tail = prefix + store
        thunk = emit_finalize(BASE, site, ctx, slot, len(store), IAT, prefix=prefix)
        rejoin = start + 5 + len(tail)
        for addr in (start, LEAF, IMAGE + BASE, IMAGE + IAT, EXPORT):
            u.mem_map(addr & ~0xFFF, 0x1000)
        u.mem_map(STACK, 0x10000)
        u.mem_map(CTX, 0x10000)
        u.mem_write(start, b"\xe9" + struct.pack("<i", IMAGE + BASE - start - 5) + tail)
        u.mem_write(IMAGE + BASE, thunk)
        u.mem_write(IMAGE + IAT, struct.pack("<Q", EXPORT))
        u.mem_write(EXPORT, b"\xc3")
        u.mem_write(LEAF, b"\xc3")

        rsp = STACK + 0x8010
        stack_words = {0x20: 0x1122334455667788, 0x58: 0x5566778899AABBCC, 0x60: 0xAB}
        for offset, word in stack_words.items():
            u.mem_write(rsp + offset, struct.pack("<Q", word))
        slot_id = 1839
        pending = CTX + 0x6200 + 2 * slot_id
        u.mem_write(pending, b"\x35\x12")
        saved = {name: 0xCCCC0000 + n for name, n in SAVED.items()}
        saved.update({ctx: CTX, slot: slot_id, "rsp": rsp})
        # Distinguish the caller's store operands from the original leaf inputs.
        original = (CTX, slot_id, 0) if handled else (CTX + 0x80, 31, 0x3_1234_5678)
        args = ("rdi", "rsi", "rdx", "rcx", "r8")
        for name, value in [*saved.items(), *zip(args, original)]:
            u.reg_write(reg(name), value)
        calls = []
        broadcast_targets = []

        def hook(uc, pc, _size, _data):
            if pc in (EXPORT, LEAF):
                values = tuple(uc.reg_read(reg(name)) for name in args)
                calls.append((pc, uc.reg_read(reg("rsp")) % 16, values if pc == EXPORT else values[:3]))
                for name in (*args, "r9", "r10", "r11"):
                    uc.reg_write(reg(name), 0xFEEDFACE)
                uc.reg_write(reg("rax"), int(handled) if pc == EXPORT else 0xCAFE)
            else:
                if pc == start + 5:
                    calls.append("original continuation")
                # Unicorn lacks the AVX saves used by _SAVE and _RESTORE.
                data = bytes(uc.mem_read(pc, 15))
                if data[0] in (0xC4, 0xC5):
                    ins = next(md.disasm(data, pc, 1))
                    if ins.mnemonic == "vbroadcastss":
                        self.assertEqual(ins.operands[1].mem.base, X86_REG_RIP)
                        broadcast_targets.append(pc + ins.size + ins.disp)
                    else:
                        self.assertIn(ins.mnemonic, ("vmovdqu", "vzeroupper"))
                    uc.reg_write(reg("rip"), pc + ins.size)

        u.hook_add(UC_HOOK_CODE, hook)
        u.emu_start(start, rejoin, count=500)
        self.assertEqual(u.reg_read(reg("rip")), rejoin)
        expected = [(EXPORT, 8, original + (CTX, slot_id))]
        if not handled:
            expected.extend([(LEAF, 8, original), "original continuation"])
        self.assertEqual(calls, expected)
        # The export stub returns a status only. The pending cell changes only
        # if the thunk actually executes the original caller's store.
        self.assertEqual(u.mem_read(pending, 2), b"\x35\x12" if handled else bytes(2))
        self.assertEqual(u.reg_read(reg("rax")), 0 if handled else 0xCAFE)
        if b"\x48\x8b\x74\x24\x20" in prefix:
            self.assertEqual(u.reg_read(reg("rsi")), stack_words[0x20])
        if prefix.startswith(b"\x48\x8b\x54"):
            self.assertEqual(u.reg_read(reg("rdx")), stack_words[0x58])
        if prefix.startswith(b"\x8a"):
            self.assertEqual(u.reg_read(reg("rdx")) & 255, stack_words[0x60])
        if prefix.startswith(b"\xc4"):
            disp, = struct.unpack_from("<i", prefix, 5)
            self.assertEqual(broadcast_targets, [start + 5 + len(prefix) + disp])
        self.assertEqual({name: u.reg_read(reg(name)) for name in saved}, saved)

    def test_exact_pending_store(self):
        word = bytes.fromhex("6642c78473006200000000")
        self.assertEqual(pending_registers(word), ("rbx", "r14"))
        self.assertEqual(pending_registers(bytes.fromhex("6641c7845f006200000000")), ("r15", "rbx"))
        for index in (0, 2, 3, 5, 6, 7, 8, 9, 10):
            changed = bytearray(word)
            changed[index] ^= 1
            self.assertIsNone(pending_registers(changed))
        self.assertIsNone(pending_registers(word[:-1]))
        self.assertIsNone(pending_registers(bytes.fromhex("6642c784b3006200000000")))

    def test_native_and_stock_continuations(self):
        for ctx, slot in itertools.permutations(SAVED, 2):
            for handled in (False, True):
                with self.subTest(ctx=ctx, slot=slot, handled=handled):
                    self.run_window(ctx, slot, handled)

    def test_stack_and_rip_relative_prefixes(self):
        for site, ctx, slot, prefix in (
            (0x036AB296, "r12", "r14", "488b542458488b742420"),
            (0x036AB2FC, "r12", "r14", "488b542458488b742420"),
            (0x036AB466, "r12", "r14", "488b742420"),
            (0x036B4BDA, "rbx", "r14", "8a542460"),
            (0x03846A90, "r12", "rbx", "c4e27918053e384306"),
            (0x0385207F, "rbx", "r12", "c4e27918054f824206"),
        ):
            for handled in (False, True):
                with self.subTest(site=hex(site), handled=handled):
                    self.run_window(ctx, slot, handled, site=site, prefix=bytes.fromhex(prefix))


if __name__ == "__main__":
    unittest.main()
