"""Recheck the nonzero key proof on both sides of the staged pair."""
import hashlib
import struct
import unittest
from collections import defaultdict

if __package__:
    from . import keyed_buffer as kb
    from .boundary_coverage import ROOT, reader, sections
else:
    import keyed_buffer as kb
    from boundary_coverage import ROOT, reader, sections


R15 = {"r15", "r15d", "r15w", "r15b"}


def predecessors(decode, read, entry):
    todo = [entry]
    seen = {}
    incoming = defaultdict(set)
    while todo:
        pc = todo.pop()
        if pc in seen:
            continue
        if len(seen) >= 50000:
            raise AssertionError(f"unbounded caller walk {entry:08X}")
        op = next(decode.disasm(read(pc + kb.SHIFT, 15), pc, 1), None)
        if op is None:
            raise AssertionError(f"undecoded {pc:08X}")
        seen[pc] = (op.mnemonic, op.op_str, op.size)
        if op.mnemonic in ("ret", "int3", "ud2", "int"):
            continue
        targets = [] if op.mnemonic == "jmp" else [pc + op.size]
        if op.mnemonic.startswith("j"):
            if not op.op_str.startswith("0x"):
                raise AssertionError(f"indirect branch at {pc:08X}")
            targets.append(int(op.op_str, 16))
        for target in targets:
            incoming[target].add(pc)
            todo.append(target)
    return seen, incoming


class KeyedBufferPaths(unittest.TestCase):
    def check_redirect(self, decode, read, site, original, incoming, section):
        # Both outcomes preserve SysV R15. The native arm jumps to the
        # fallthrough. The stock arm pushes its address then tail-jumps.
        pc = next(decode.disasm(read(site + kb.SHIFT, 5), site, 1))
        self.assertEqual((pc.mnemonic, pc.size), ("jmp", 5))
        target = int(pc.op_str, 16)
        work, visited, exits = [target], set(), {}
        while work:
            at = work.pop()
            if at in visited:
                continue
            visited.add(at)
            self.assertLess(len(visited), 512)
            self.assertEqual(section(at + kb.SHIFT), b".svtext")
            op = next(decode.disasm(read(at + kb.SHIFT, 15), at, 1))
            self.assertFalse({op.reg_name(r) for r in op.regs_access()[1]} & R15)
            if op.mnemonic == "ud2":
                continue
            self.assertNotIn(op.mnemonic, ("ret", "int3", "int"))
            if op.mnemonic.startswith("j"):
                dst = int(op.op_str, 16)
                if dst in (site + 5, original):
                    self.assertEqual(op.mnemonic, "jmp")
                    self.assertNotIn(dst, exits)
                    exits[dst] = at
                else:
                    work.append(dst)
            if op.mnemonic != "jmp":
                work.append(at + op.size)
        self.assertEqual(set(exits), {site + 5, original})
        self.assertEqual(incoming[site + 5], {exits[site + 5]})
        tail = exits[original]
        # push rax / lea rax,[rip+return] / xchg [rsp],rax
        self.assertEqual(read(tail + kb.SHIFT - 12, 12),
                         bytes.fromhex("50488d05") + struct.pack("<i", site + 5 - (tail - 4))
                         + bytes.fromhex("48870424"))

    def test_computed_key_survives_both_row180_calls(self):
        images = [ROOT / "target" / folder / "retail.exe" for folder in ("ps5-boot-current", "stage")]
        if not all(path.exists() for path in images):
            self.skipTest("local retail PE pair required")
        import capstone
        from capstone.x86_const import X86_REG_R15, X86_REG_RDI, X86_OP_MEM

        decode = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        decode.detail = True
        base, stage = (path.read_bytes() for path in images)
        rb, rs = reader(base), reader(stage)
        ranges = sections(stage)

        def section(at):
            return next((name for name, va, size, _, _ in ranges if va <= at < va + size), None)

        hashes = hashlib.sha256(base).hexdigest(), hashlib.sha256(stage).hexdigest()
        reviewed = kb.reviewed_sites(*hashes, rb, rs, section)
        self.assertIn(kb.COMPUTED_SITE, reviewed)
        for read in (rb, rs):
            seen, incoming = predecessors(decode, read, 0x041FD000)
            self.assertEqual(seen[0x041FD018], ("mov", "rbx, rsp", 3))
            self.assertEqual(seen[0x041FE6E3], ("mov", "qword ptr [rbx + 0x10], rdi", 4))
            self.assertEqual(seen[0x041FE883], ("mov", "rdi, qword ptr [rbx + 0x10]", 4))
            self.assertEqual(seen[0x041FE8A3], ("call", "0x386bc10", 5))
            for start, end in [(0x041FE6E3, 0x041FE883), (0x041FE883, 0x041FE8A3)]:
                pending, visited = [end], set()
                while pending:
                    addr = pending.pop()
                    if addr == start or addr in visited:
                        continue
                    visited.add(addr)
                    self.assertTrue(incoming[addr], hex(addr))
                    if addr != end:
                        self.assertNotIn("[rbx + 0x10]", seen[addr][1])
                    pending.extend(incoming[addr])
            if read is rs:
                for redirect in (0x041FE7C6, 0x041FE7EC, 0x041FE84A, 0x041FE873):
                    self.check_redirect(decode, rs, redirect, int(
                        next(decode.disasm(rb(redirect + kb.SHIFT, 5), redirect, 1)).op_str, 16
                    ), incoming, section)
            self.assertEqual(seen[kb.COMPUTED_START], ("xor", "r15d, r15d", 3))
            self.assertEqual(seen[0x041FE633], ("sete", "r15b", 4))
            self.assertEqual(seen[0x041FE6C5][0], "lea")
            self.assertEqual(seen[kb.COMPUTED_SITE], ("call", "0x386bc10", 5))
            pc = kb.COMPUTED_START
            while pc < kb.COMPUTED_SITE:
                op = next(decode.disasm(read(pc + kb.SHIFT, 15), pc, 1))
                if pc in (0x041FE676, 0x041FE6AB):
                    stock = next(decode.disasm(rb(pc + kb.SHIFT, 5), pc, 1))
                    self.assertEqual((stock.mnemonic, stock.size), ("call", 5))
                    if read is rs:
                        self.check_redirect(decode, rs, pc, int(stock.op_str, 16), incoming, section)
                        pc += 5
                        continue
                else:
                    self.assertFalse(op.mnemonic.startswith(("j", "call", "loop", "ret")))
                if pc == 0x041FE6C5:
                    dst, src = op.operands
                    self.assertEqual((op.mnemonic, dst.reg, src.type), ("lea", X86_REG_RDI, X86_OP_MEM))
                    mem = src.mem
                    self.assertEqual((mem.base, mem.index, mem.scale, mem.disp),
                                     (X86_REG_R15, X86_REG_R15, 8, 0x004F0046))
                    self.assertEqual({mem.disp + flag * (1 + mem.scale) for flag in (0, 1)},
                                     {0x004F0046, 0x004F004F})
                elif pc not in (kb.COMPUTED_START, 0x041FE633):
                    live = R15 if pc < 0x041FE6C5 else {"rdi", "edi", "di", "dil"}
                    self.assertFalse({op.reg_name(r) for r in op.regs_access()[1]} & live, hex(pc))
                self.assertEqual(incoming[pc + op.size], {pc})
                pc += op.size
            self.assertEqual(pc, kb.COMPUTED_SITE)

        def changed(read):
            def window(at, size):
                data = bytearray(read(at, size))
                offset = 0x041FE6C5 + kb.SHIFT - at
                if 0 <= offset < len(data):
                    data[offset] ^= 1
                return bytes(data)
            return window

        for left, right in ((changed(rb), rs), (rb, changed(rs))):
            self.assertEqual(kb.reviewed_sites(*hashes, left, right, section), reviewed - {kb.COMPUTED_SITE, 0x041FE8A3})

    def test_literal_dominates_each_call(self):
        images = [ROOT / "target" / folder / "retail.exe" for folder in ("ps5-boot-current", "stage")]
        if not all(path.exists() for path in images):
            self.skipTest("local retail PE pair required")
        import capstone
        decode = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        decode.detail = True
        by_entry = defaultdict(list)
        for entry, site, start, key in kb.WINDOWS:
            by_entry[entry].append((site, start, key))
        for path in images:
            read = reader(path.read_bytes())
            for entry, windows in by_entry.items():
                seen, incoming = predecessors(decode, read, entry)
                for site, start, key in windows:
                    with self.subTest(path=path, site=hex(site)):
                        self.assertNotEqual(key, 0)
                        self.assertEqual(seen[start], ("mov", f"edi, {key:#x}", 5))
                        self.assertEqual(seen[site], ("call", "0x386bc10", 5))
                        pc = start
                        while pc < site:
                            op = next(decode.disasm(read(pc + kb.SHIFT, 15), pc, 1))
                            if pc != start:
                                self.assertFalse(op.mnemonic.startswith(("j", "call", "loop")))
                                written = {op.reg_name(reg) for reg in op.regs_access()[1]}
                                self.assertFalse(written & {"rdi", "edi", "di", "dil"})
                            self.assertEqual(incoming[pc + op.size], {pc})
                            pc += op.size
                        self.assertEqual(pc, site)
