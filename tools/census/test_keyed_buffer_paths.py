"""Recheck the nonzero key proof on both sides of the staged pair."""
import unittest
from collections import defaultdict

if __package__:
    from . import keyed_buffer as kb
    from .boundary_coverage import ROOT, reader
else:
    import keyed_buffer as kb
    from boundary_coverage import ROOT, reader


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
