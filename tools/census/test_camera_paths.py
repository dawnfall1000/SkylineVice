"""Check the original camera CFGs with and without the installed cache continuations."""
import hashlib
from pathlib import Path
import sys
import unittest

import capstone as cs
from capstone.x86_const import X86_INS_JMP, X86_INS_UD2, X86_OP_IMM


ROOT = Path(__file__).resolve().parents[2]
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
SHA256 = "8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a"
CONTINUATIONS = {
    0x002EB38C: (0x002EB510,),
    0x0366444C: (0x036645E1, 0x03664600),
    0x0198CBE8: (0x0198CD6A,),
}
# Entry, exclusive end, reachable instruction heads including the cut, direct calls.
PATHS = (
    (0x002EB080, 0x002EBAF8, 169, {
        0x002EB928: 0x0196D630, 0x002EB938: 0x08F68A00, 0x002EBAE8: 0,
    }),
    (0x036640F0, 0x03664809, 181, {
        0x0366476B: 0x08F68A00, 0x036647E3: 0x0196D630, 0x036647F9: 0,
    }),
    (0x0198C9D0, 0x0198D33D, 112, {
        0x0198CD88: 0x0196D630, 0x0198D16B: 0x08F68A00, 0x0198D2A8: 0, 0x0198D31D: 0,
    }),
)


def walk(code, start, end, cuts):
    """Calls return locally. Only branch edges and fallthrough enter the worklist."""
    decoder = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64)
    decoder.detail = True
    work = [start]
    seen = set()
    calls = {}
    while work:
        pc = work.pop()
        if pc in seen:
            continue
        if not start <= pc < end:
            raise AssertionError(f"{start:08X}: escaped to {pc:08X}")
        seen.add(pc)
        offset = pc - start
        insn = next(decoder.disasm(code[offset:offset + 15], pc, count=1), None)
        if insn is None:
            raise AssertionError(f"{pc:08X}: invalid or truncated instruction")
        if pc in cuts:
            work.extend(cuts[pc])
            continue
        if insn.group(cs.CS_GRP_RET) or insn.id == X86_INS_UD2:
            continue
        if insn.group(cs.CS_GRP_CALL) or insn.group(cs.CS_GRP_JUMP):
            if len(insn.operands) != 1 or insn.operands[0].type != X86_OP_IMM:
                raise AssertionError(f"{pc:08X}: unresolved {insn.mnemonic} {insn.op_str}")
            target = insn.operands[0].imm
            if insn.group(cs.CS_GRP_CALL):
                calls[pc] = target
            else:
                work.append(target)
                if insn.id == X86_INS_JMP:
                    continue
        work.append(pc + insn.size)
    return seen, calls


@unittest.skipUnless(ELF.is_file(), "requires local PS5 retail eboot.elf")
class CameraPaths(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, str(ROOT / "tools/title-startup"))
        try:
            from installers.frame import attach_ps5_camera_cache_cuts as camera
        finally:
            del sys.path[0]
        cls.cuts = {
            site: (tail, camera.INACTIVE) if site == 0x0366444C else (tail,)
            for site, _, tail, _ in camera.CUTS if tail is not None
        }
        cls.code = {}
        with ELF.open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != SHA256:
                raise AssertionError(f"{ELF}: unexpected retail SHA256")
            for start, end, _, _ in PATHS:
                stream.seek(start + 0x4000)
                cls.code[start] = stream.read(end - start)

    def test_native_continuations_keep_exact_camera_calls(self):
        self.assertEqual(self.cuts, CONTINUATIONS)
        for start, end, count, expected in PATHS:
            with self.subTest(entry=f"{start:08X}"):
                seen, calls = walk(self.code[start], start, end, self.cuts)
                self.assertEqual(seen.intersection(self.cuts), {p for p in self.cuts if start <= p < end})
                self.assertEqual(len(seen), count)
                self.assertEqual(calls, expected)

    def test_uncut_paths_reach_renderer_calls(self):
        targets = set()
        for start, end, _, _ in PATHS:
            _, calls = walk(self.code[start], start, end, {})
            targets.update(calls.values())
        self.assertTrue({0x011F7180, 0x009308D0} <= targets)


if __name__ == "__main__":
    unittest.main()
