"""Reproduce the two C08 lane-key proofs against the local converted PE pair."""
import unittest

if __package__:
    from .boundary_coverage import ROOT, SHIFT, reader
    from .test_keyed_buffer_paths import predecessors
else:
    from boundary_coverage import ROOT, SHIFT, reader
    from test_keyed_buffer_paths import predecessors


ENTRY, END = 0x063263F0, 0x06328F68
IMAGES = [ROOT / "target" / folder / "retail.exe" for folder in ("ps5-boot-current", "stage")]
FIRST = (
    # Column, indexed load, optional R14 -> RDI, call.
    (0x200, 0x06326F28, None, 0x06326F68),
    (0x100, 0x06327520, None, 0x0632755E),
    (0x1C0, 0x063276A0, None, 0x063276DD),
    (0x120, 0x06327720, 0x06327737, 0x06327757),
    (0x120, 0x06327720, 0x063277B0, 0x063277CE),
)
RELOADS = (
    # RBX+20 -> R13, R13 -> RDI, call.
    (0x06328A62, 0x06328A7F, 0x06328A88),
    (0x06328A62, 0x06328AD2, 0x06328AF4),
    (0x06328A62, 0x06328B34, 0x06328B56),
    (0x06328A62, 0x06328B96, 0x06328BB8),
    (0x06328C09, 0x06328C2D, 0x06328C34),
)
ALIASES = {
    "edi": {"rdi", "edi", "di", "dil"},
    "esi": {"rsi", "esi", "si", "sil"},
    "edx": {"rdx", "edx", "dx", "dl", "dh"},
    "r8d": {"r8", "r8d", "r8w", "r8b"},
}


@unittest.skipUnless(all(p.is_file() for p in IMAGES), "local retail PE pair required")
class DenoisingKeys(unittest.TestCase):
    def between(self, definition, use):
        """Walk all paths back to the definition, rejecting any bypass from entry."""
        self.assertIn(definition, self.seen)
        self.assertIn(use, self.seen)
        work, visited = [use], set()
        while work:
            pc = work.pop()
            if pc == definition or pc in visited:
                continue
            self.assertNotEqual(pc, ENTRY, f"{definition:08X} does not dominate {use:08X}")
            self.assertTrue(self.incoming[pc], f"missing predecessor at {pc:08X}")
            visited.add(pc)
            work.extend(self.incoming[pc])
        visited.remove(use)
        return visited

    def preserved(self, definition, use, reg):
        aliases = {
            "rdi": ALIASES["edi"],
            "rbx": {"rbx", "ebx", "bx", "bl", "bh"},
        }.get(reg, {reg, reg + "d", reg + "w", reg + "b"})
        for pc in self.between(definition, use):
            self.assertFalse(self.writes[pc] & aliases, f"{reg} overwritten at {pc:08X}")
            if reg == "rdi":
                self.assertNotEqual(self.seen[pc][0], "call", f"volatile RDI at {pc:08X}")

    def unchanged_stack(self, definition, use, offsets):
        self.preserved(definition, use, "rbx")
        for pc in self.between(definition, use):
            for start, end in self.stores.get(pc, ()):
                self.assertFalse(any(start < off + 4 and off < end for off in offsets),
                                 f"stack key overwritten at {pc:08X}")

    def initializers(self):
        # Only the low dword of each eight-byte lane supplies the planner key.
        # The first +200 key is 004C0046 or 00540046 depending on SETG.
        values = {}
        columns = {base + lane for base in (0x200, 0x100, 0x1C0, 0x120, 0x140)
                   for lane in (0, 8, 16)}
        pc = 0x06326C43
        while pc < 0x06326D83:
            mnemonic, operands, size = self.seen[pc]
            self.assertFalse(self.writes[pc] & {"rbx", "ebx", "bx", "bl", "bh"})
            self.assertEqual(self.incoming[pc + size], {pc})
            self.assertFalse(mnemonic.startswith(("call", "j", "ret", "loop")))
            dst, _, src = operands.partition(", ")
            if pc == 0x06326CFD:
                self.assertEqual((mnemonic, operands), ("xor", "edi, edi"))
                values["edi"] = {0}
            elif pc == 0x06326D15:
                self.assertEqual((mnemonic, operands), ("setg", "dil"))
                self.assertEqual(values["edi"], {0})
                values["edi"] = {0, 1}
            elif pc == 0x06326D19:
                self.assertEqual((mnemonic, operands), ("shl", "edi, 0x13"))
                values["edi"] = {v << 19 for v in values["edi"]}
            elif pc == 0x06326D1C:
                self.assertEqual((mnemonic, operands), ("add", "edi, 0x4c0046"))
                values["edi"] = {v + 0x4C0046 for v in values["edi"]}
            else:
                for reg, names in ALIASES.items():
                    if self.writes[pc] & names:
                        values.pop(reg, None)
                if mnemonic == "mov" and dst in ALIASES and src.startswith("0x"):
                    values[dst] = {int(src, 16)}
                for start, end in self.stores.get(pc, ()):
                    if start in columns:
                        self.assertEqual((mnemonic, dst, end - start),
                                         ("mov", f"dword ptr [rbx + {start:#x}]", 4))
                        keys = {int(src, 16)} if src.startswith("0x") else values[src]
                        self.assertNotIn(0, keys)
                        self.assertNotIn(start, values)
                        values[start] = keys
            pc += size
        self.assertEqual(pc, 0x06326D83)
        self.assertEqual({offset for offset in values if isinstance(offset, int)}, columns)
        self.assertEqual(values[0x200], {0x4C0046, 0x540046})
        return columns

    def loop(self, reg, zero, head, step, compare, branch, loads):
        self.assertEqual(self.seen[zero][:2], ("xor", f"{reg}d, {reg}d"))
        self.assertEqual(self.seen[step][:2], ("add", f"{reg}, 8"))
        self.assertEqual(self.seen[compare][:2], ("cmp", f"{reg}, 0x18"))
        self.assertEqual(self.seen[branch][:2], ("jne", hex(head)))
        self.assertEqual(self.incoming[branch], {compare})
        first = max(pc for pc in self.seen if pc < head)
        self.assertEqual(first + self.seen[first][2], head)
        self.assertEqual(self.incoming[head], {branch, first})
        self.between(0x06326D83, zero)
        self.between(zero, head)
        self.preserved(zero, first, reg)
        self.preserved(head, step, reg)
        self.preserved(step, compare, reg)
        for pc in loads:
            self.preserved(head, pc, reg)
        # Every incoming path to the header is either the initial zero
        # or the post-increment branch. Neither predecessor changes the index.
        for pc in (head, *self.incoming[head]):
            self.assertFalse(self.writes[pc] & {reg, reg + "d", reg + "w", reg + "b"})

    def keyed_call(self, load, call):
        self.assertEqual(self.seen[call], ("call", "0x386bc10", 5))
        self.preserved(load, call, "rdi")

    def check_paths(self, decode, read):
        import capstone as cs
        from capstone.x86_const import X86_REG_RBX, X86_OP_MEM

        self.seen, self.incoming = predecessors(decode, read, ENTRY)
        self.writes, self.stores = {}, {}
        for pc in self.seen:
            op = next(decode.disasm(read(pc + SHIFT, 15), pc, 1))
            self.writes[pc] = {op.reg_name(reg) for reg in op.regs_access()[1]}
            for arg in op.operands:
                if arg.type == X86_OP_MEM and arg.access & cs.CS_AC_WRITE and arg.mem.base == X86_REG_RBX:
                    self.stores.setdefault(pc, []).append((arg.mem.disp, arg.mem.disp + arg.size))

        offsets = self.initializers()
        self.loop("r13", 0x06326DBB, 0x06326DEC, 0x06327819, 0x06327828, 0x0632782C,
                  {load for _, load, _, _ in FIRST})
        for column, load, transfer, call in FIRST:
            dst = "r14" if transfer else "rdi"
            self.assertEqual(self.seen[load][:2], ("mov", f"{dst}, qword ptr [rbx + r13 + {column:#x}]"))
            self.unchanged_stack(0x06326D7C, load, offsets)
            if transfer:
                self.assertEqual(self.seen[transfer][:2], ("mov", "rdi, r14"))
                self.preserved(load, transfer, "r14")
            self.keyed_call(transfer or load, call)

        load, spill = 0x063289DF, 0x063289F2
        self.loop("r15", 0x06328174, 0x0632818B, 0x06328F4F, 0x06328F5E, 0x06328F62, [load])
        self.assertEqual(self.seen[load][:2], ("mov", "rdi, qword ptr [rbx + r15 + 0x140]"))
        self.unchanged_stack(0x06326D7C, load, offsets)
        self.assertEqual(self.seen[spill][:2], ("mov", "qword ptr [rbx + 0x20], rdi"))
        self.preserved(load, spill, "rdi")
        self.keyed_call(spill, 0x06328A13)
        for reload, transfer, call in RELOADS:
            self.assertEqual(self.seen[reload][:2], ("mov", "r13, qword ptr [rbx + 0x20]"))
            self.unchanged_stack(spill, reload, {0x20, 0x24})
            self.assertEqual(self.seen[transfer][:2], ("mov", "rdi, r13"))
            self.preserved(reload, transfer, "r13")
            self.keyed_call(transfer, call)

    def test_nonzero_lane_keys_reach_eleven_calls(self):
        import capstone as cs
        decode = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64)
        decode.detail = True
        baseline = None
        for path in IMAGES:
            with self.subTest(path=path):
                read = reader(path.read_bytes())
                body = read(ENTRY + SHIFT, END - ENTRY)
                self.assertEqual(len(body), END - ENTRY)
                if baseline is None:
                    baseline = body
                self.assertEqual(body, baseline)
                self.check_paths(decode, read)


if __name__ == "__main__":
    unittest.main()
