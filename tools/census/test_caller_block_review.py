"""Reproduce the four caller-block reviews against a local converted and staged pair."""
import hashlib
from pathlib import Path
import struct
import unittest

if __package__:
    from . import boundary_coverage as census
    from . import first_frame_primary, frame_compute_copies, regular_prepass, terrain_feedback
else:
    import boundary_coverage as census
    import first_frame_primary, frame_compute_copies, regular_prepass, terrain_feedback

ROOT = Path(__file__).resolve().parents[2]
BASE = ROOT / "target/ps5-boot-current/retail.exe"
STAGE = ROOT / "target/stage/retail.exe"
SHIFT = census.SHIFT


@unittest.skipUnless(BASE.exists() and STAGE.exists(), "local retail PE pair required")
class CallerBlockReview(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        import capstone
        import pefile

        cls.decoder = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        base, stage = BASE.read_bytes(), STAGE.read_bytes()
        cls.base_hash = hashlib.sha256(base).hexdigest()
        cls.stage_hash = hashlib.sha256(stage).hexdigest()
        cls.rb = staticmethod(census.reader(base))
        cls.rs = staticmethod(census.reader(stage))
        cls.sections = census.sections(stage)
        pe = pefile.PE(data=stage, fast_load=True)
        pe.parse_data_directories(directories=[pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_IMPORT"]])
        cls.imports = {i.address - pe.OPTIONAL_HEADER.ImageBase: i.name
                       for d in pe.DIRECTORY_ENTRY_IMPORT if d.dll == b"skylinevice_arena.dll"
                       for i in d.imports}

    def section(self, addr):
        return next((name for name, va, size, _, _ in self.sections if va <= addr < va + size), None)

    def walk(self, read, entry, end, replace):
        # Follow both outcomes of every conditional branch including cold loops.
        # Calls return to the next instruction. Only follow external jumps to
        # converter or installer code. The terrain tail also jumps to 06445EB0.
        tails = {
            0x0354A0F0: {0x06445EB0},
            # Regular callback thunks tail-call camera, frame and resource owners.
            0x0113C130: {0x00136AE0, 0x039CED00, 0x0023F890},
        }.get(entry, set())
        todo, seen = [entry], set()
        while todo:
            pc = todo.pop()
            if pc in seen or pc in tails:
                continue
            self.assertTrue(entry <= pc < end or 0x0F000000 <= pc < 0x12000000, hex(pc))
            seen.add(pc)
            if pc in replace:
                todo.append(replace[pc])
                continue
            ins = next(self.decoder.disasm(read(pc + SHIFT, 15), pc, 1), None)
            self.assertIsNotNone(ins, hex(pc))
            if ins.mnemonic in ("ret", "ud2", "int3"):
                continue
            if ins.mnemonic.startswith(("j", "loop")):
                self.assertTrue(ins.op_str.startswith("0x"), hex(pc))
                todo.append(int(ins.op_str, 16))
                if ins.mnemonic == "jmp":
                    continue
            todo.append(pc + ins.size)
        return seen

    def test_isolated_detours_and_installed_routes(self):
        for owner, entry, end, jumps in (
            (frame_compute_copies, 0x0318C870, 0x0318E000, {0x0318D69C: 0x0318D894}),
            (regular_prepass, 0x0113C130, 0x01141000, {0x0113CF44: 0x0113D10C}),
            (terrain_feedback, 0x0354A0F0, 0x0354F600, {0x0354A3AF: 0x0354B0D7}),
            (first_frame_primary, 0x06F64750, 0x06F66C00, {
                0x06F64C5D: 0x06F64CFC, 0x06F64D7D: 0x06F651DF, 0x06F651E4: 0x06F6520C,
            }),
        ):
            with self.subTest(owner=owner.__name__):
                self.assertEqual(owner.reviewed_sites(self.base_hash, self.stage_hash, self.rb,
                                                      self.rs, self.section), owner.SITES)
                self.assertFalse(owner.reviewed_sites("other", self.stage_hash, self.rb, self.rs, self.section))
                self.assertFalse(owner.reviewed_sites(self.base_hash, "other", self.rb, self.rs, self.section))
                stock = self.walk(self.rb, entry, end, {})
                isolated = self.walk(self.rb, entry, end, jumps)
                installed = self.walk(self.rs, entry, end, {})
                bypassed = owner.SITES - {0x06F64D78}
                self.assertTrue(owner.SITES <= stock)
                self.assertTrue(bypassed.isdisjoint(isolated | installed))
                self.assertTrue(set(jumps) <= installed)
                self.assertTrue(set(jumps.values()) <= installed)
                if owner is first_frame_primary:
                    self.assertIn(0x06F64D78, installed)
                    self.assertEqual(self.rs(0x06F74D78, 5), bytes.fromhex("e803ffffff"))

    def test_import_identity(self):
        for call, name in (
            (0x100336CB, "frame_compute_copies"), (0x100B2DA4, "terrain_vt_feedback"),
            (0x0FF0ECDD, "record_regular_ui_prepass"), (0x06F74C64, "prepare_startup_primary"),
            (0x06F74D1D, "select_post_primary_camera"), (0x06F74CB4, "activate_post_primary_camera"),
            (0x06F74D9E, "apply_post_camera_defaults"), (0x06F751EB, "set_first_frame_mode"),
        ):
            op = self.rs(call, 6)
            self.assertEqual(op[:2], b"\xff\x15")
            target = call + 6 + struct.unpack("<i", op[2:])[0]
            self.assertEqual(self.imports[target], ("skylinevice_" + name).encode())

    def test_primary_rejects_mutated_code_cave_and_continuations(self):
        for at in (0x06F74C64, 0x06F74CB4, 0x06F74D78, 0x06F74D9E, 0x06F751DF, 0x06F751EB, 0x06F7520C):
            def mutated(start, size):
                data = bytearray(self.rs(start, size))
                if start <= at < start + size:
                    data[at - start] ^= 1
                return bytes(data)
            self.assertFalse(first_frame_primary.reviewed_sites(
                self.base_hash, self.stage_hash, self.rb, mutated, self.section), hex(at))


if __name__ == "__main__":
    unittest.main()
