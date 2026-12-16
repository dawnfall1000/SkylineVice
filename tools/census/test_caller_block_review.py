"""Reproduce the caller-block reviews against a local converted and staged pair."""
import hashlib
from pathlib import Path
import struct
import unittest

if __package__:
    from . import boundary_coverage as census
    from . import native_rollover, scaleform_materialization
    from . import scene_targets, font_atlas, keyed_buffer, temporary_camera, first_frame_primary, frame_compute_copies, regular_prepass, terrain_feedback
else:
    import boundary_coverage as census
    import native_rollover, scaleform_materialization
    import scene_targets, font_atlas, keyed_buffer, temporary_camera, first_frame_primary, frame_compute_copies, regular_prepass, terrain_feedback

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
            0x01959330: {0x00136AE0},
            0x0354A0F0: {0x06445EB0},
            # Regular callback thunks tail-call camera, frame and resource owners.
            0x0113C130: {0x00136AE0, 0x039CED00, 0x0023F890},
        }.get(entry, set())
        todo, seen = [entry], set()
        while todo:
            pc = todo.pop()
            if pc in seen or pc in tails:
                continue
            cave = ((entry == 0x01959330 and 0x06F64E40 <= pc < 0x06F64E89)
                    or (entry == 0x032FED40 and (
                        0x08543E20 <= pc < 0x08543E31 or 0x08543E50 <= pc < 0x08543E71
                        or 0x08544240 <= pc < 0x08544277)))
            self.assertTrue(cave or entry <= pc < end or 0x0F000000 <= pc < 0x12000000, hex(pc))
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

    def test_null_viewport_branches_and_converter_tls_are_pinned(self):
        rules = census.load_rules(ROOT / "docs/engine/boundary-coverage/covered.tsv")
        for entry in (0x036DD1C0, 0x036DD280):
            rule = rules[entry]
            self.assertEqual(census.rule_status(rule, self.rb, self.rs), "callee-stock-guard")
            sites = [0x036DD333, 0x036DD38D, 0x0F863911]
            if entry == 0x036DD1C0:
                sites.extend((0x036DD1EA, 0x036DD248, 0x0F8638E3))
            for site in sites:
                def corrupt(rva, size):
                    data = bytearray(self.rs(rva, size))
                    if rva <= site + SHIFT < rva + len(data):
                        data[site + SHIFT - rva] ^= 1
                    return bytes(data)
                with self.subTest(entry=hex(entry), site=hex(site)):
                    self.assertIsNone(census.rule_status(rule, self.rb, corrupt))
                    self.assertIsNone(census.rule_status(rule, corrupt, corrupt))

    def test_configured_extent_fallbacks_require_both_branches_and_tls(self):
        rules = census.load_rules(ROOT / "docs/engine/boundary-coverage/covered.tsv")
        for entry, sites in (
            (0x06527AB0, (0x06527B37, 0x06527B4B, 0x06527BC1, 0x0F9BBA99)),
            (0x05E78140, (0x05E78239, 0x05E7825F, 0x05E78265, 0x0F972E4D)),
        ):
            rule = rules[entry]
            self.assertEqual(census.rule_status(rule, self.rb, self.rs), "callee-stock-guard")
            for site in (*sites, 0x0A3E9CC0):
                def corrupt(rva, size):
                    data = bytearray(self.rs(rva, size))
                    if rva <= site + SHIFT < rva + len(data):
                        data[site + SHIFT - rva] ^= 1
                    return bytes(data)
                with self.subTest(entry=hex(entry), site=hex(site)):
                    self.assertIsNone(census.rule_status(rule, self.rb, corrupt))
                    self.assertIsNone(census.rule_status(rule, corrupt, corrupt))

    def test_frame_publications_require_both_tls_guards_null_callbacks_and_converter(self):
        rules = census.load_rules(ROOT / "docs/engine/boundary-coverage/covered.tsv")
        for entry, sites in (
            (0x038B01D0, (0x038B0234, 0x038B025B, 0x038B0540, 0x038B055E, 0x0F878460)),
            (0x0164BE20, (0x0164BFB4, 0x0164BFDB, 0x0164C123, 0x0164C815, 0x0164C076, 0x0F761D3B)),
            (0x00136AE0, (0x00136B86, 0x001373BF, 0x00137C44, 0x00137D11, 0x00139084,
                          0x0F62F705, 0x0F630ADA, 0x0A3E9C98, 0x0A3E9CC8, 0x0A3E9FA8)),
            (0x0260C740, (0x0260C803, 0x0260C82A, 0x0260CA28, 0x0260CA67, 0x0260CDE5,
                          0x0260CE0C, 0x0260CF3C, 0x0260CF7B, 0x0F7DA878, 0x0F7DB37F)),
            (0x0164B890, (0x0164B96A, 0x0164B9B3, 0x0164BB2A, 0x0164BB73, 0x0F76177B)),
            (0x065597C0, (0x06559881, 0x065598A8, 0x065599A6, 0x06559BBB, 0x0F9C5E85)),
            (0x0395AD50, (0x0395ADB6, 0x0395ADDD, 0x0395AF72, 0x0395B199, 0x0F882535)),
            (0x02603D00, (0x02603D66, 0x02603D8D, 0x02603F1E, 0x02604125, 0x0F7D6F16)),
        ):
            rule = rules[entry]
            self.assertEqual(census.rule_status(rule, self.rb, self.rs), "callee-stock-guard")
            for site in (*sites, 0x0A3E9CC0, 0x0A3E9CD0, 0x0A3E9CD8, 0x0A3E9D68):
                def corrupt(read):
                    def mutated(rva, size):
                        data = bytearray(read(rva, size))
                        if rva <= site + SHIFT < rva + len(data):
                            data[site + SHIFT - rva] ^= 1
                        return bytes(data)
                    return mutated
                with self.subTest(site=hex(site)):
                    self.assertIsNone(census.rule_status(rule, self.rb, corrupt(self.rs)))
                    self.assertIsNone(census.rule_status(rule, corrupt(self.rb), corrupt(self.rs)))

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

    def test_keyed_buffer_review_requires_intact_routes_and_caller(self):
        def reviewed(read, stage_hash=self.stage_hash):
            return keyed_buffer.reviewed_sites(self.base_hash, stage_hash, self.rb, read, self.section)

        def changed(point):
            def read(at, size):
                data = bytearray(self.rs(at, size))
                if at <= point < at + len(data):
                    data[point - at] ^= 1
                return bytes(data)
            return read

        sites = reviewed(self.rs)
        self.assertIsInstance(sites, frozenset)
        self.assertEqual(len(sites), 102)
        self.assertEqual(sites, {site for _, site in keyed_buffer.caller_sites()})
        for group, points in (
            ({0x062C7AAC}, [0x45, 0x0A3EBC40, 0x06489446, 0x040D2E83, 0x0648960C, 0x0650DA5C, 0x062C79ED]),
            (set(keyed_buffer.SR_SITES), [0x06326C43, 0x06326D29, 0x06327819, 0x063289F2, 0x06328F62]),
            ({0x041FE703, 0x041FE8A3}, [0x041FE633, 0x041FE6C5]),
            ({0x0386E670, 0x0386E6C9}, [0x0386E5AB, 0x0386E618, 0x0386E638, 0x0386E6B0]),
            ({0x040B9A21, 0x040B9BD7}, [0x040B98BC, 0x040B9959, 0x040B9AEF,
                                        0x0647E357, 0x0647E94B, 0x0FF557CE, 0x0FF55B19]),
        ):
            self.assertTrue(group <= sites)
            for point in points:
                with self.subTest(point=hex(point)):
                    self.assertEqual(reviewed(changed(point + SHIFT)), sites - group)
        self.assertEqual(reviewed(changed(0x041FE883 + SHIFT)), sites - {0x041FE8A3})
        self.assertIn(0x02994039, sites)
        self.assertIn(0x0386C8DF, sites)
        self.assertNotIn(0x0386EB9B, sites)
        self.assertFalse(reviewed(self.rs, "other"))
        thunks = {
            0x10009A6A: b"skylinevice_prim_texfamily_free",
            0x100B53FB: b"skylinevice_prim_keyedtarget_entry",
            0x1000402C: b"skylinevice_prim_texfamily",
        }
        for call, name in thunks.items():
            op = self.rs(call, 6)
            self.assertEqual(op[:2], b"\xff\x15")
            target = call + 6 + struct.unpack("<i", op[2:])[0]
            self.assertEqual(self.imports[target], name)
        for point in (0x0386BC10 + SHIFT, 0x0386BC5A + SHIFT, 0x0386BDA3 + SHIFT,
                      0x01BCB3A0 + SHIFT, *thunks):
            with self.subTest(point=hex(point)):
                self.assertFalse(reviewed(changed(point)))
        self.assertNotIn(0x02994039, reviewed(changed(0x02994018 + SHIFT)))

    def test_camera_and_atlas_redirects(self):
        for owner, entry, end, sites, calls, resume, changes in (
            (temporary_camera, 0x01959330, 0x01959800, {0x019593C4, 0x019595D5},
             {0x01959390, 0x06F64E74, 0x06F64E88}, 0x019593C9,
             (0x01959390, 0x019593A0, 0x019595D5, 0x06F64E74, 0x06F64E88)),
            (font_atlas, 0x032FED40, 0x032FF700, {0x032FEF30}, {0x08544264, 0x0854426E},
             0x032FEF35, (0x032FEF30, 0x08544264, 0x0854426E, 0x08544273)),
        ):
            with self.subTest(owner=owner.__name__):
                self.assertEqual(owner.reviewed_sites(self.base_hash, self.stage_hash, self.rb,
                                                      self.rs, self.section), sites)
                self.assertFalse(owner.reviewed_sites(self.base_hash, "other", self.rb, self.rs, self.section))
                self.assertTrue(sites <= self.walk(self.rb, entry, end, {}))
                installed = self.walk(self.rs, entry, end, {})
                self.assertTrue(calls | {resume} <= installed)
                self.assertNotIn(0x019593C4, installed)
                for point in changes:
                    def mutate(start, size):
                        data = bytearray(self.rs(start, size))
                        offset = point + SHIFT - start
                        if 0 <= offset < size:
                            data[offset] ^= 1
                        return bytes(data)
                    self.assertFalse(owner.reviewed_sites(self.base_hash, self.stage_hash,
                                                         self.rb, mutate, self.section), hex(point))

    def test_scene_constructor_paths(self):
        sites = {0x04236D03, 0x04236D4B, 0x04237DF3, 0x04237E34}
        check = scene_targets.reviewed_sites
        self.assertEqual(check(self.base_hash, self.stage_hash, self.rb, self.rs, self.section), sites)
        self.assertFalse(check("other", self.stage_hash, self.rb, self.rs, self.section))
        stock = self.walk(self.rb, 0x04236B30, 0x0423B000, {})
        staged = self.walk(self.rs, 0x04236B30, 0x0423B000, {})
        self.assertTrue(sites <= stock)
        # -1 from the quarter target constructor stops on the old call PC.
        self.assertEqual(staged & sites, {0x04237DF3})
        self.assertEqual(self.rs(0x04237DF3 + SHIFT, 2), bytes.fromhex("0f0b"))
        self.assertTrue({0x04236CEF, 0x04236DAF, 0x04239FF1, 0x04236D50, 0x04236D57,
                         0x04237DE7, 0x04237EA9, 0x0423A00B} <= staged)
        for point in (0x04236CEF, 0x04236D12, 0x04237DE7, 0x04237DF3, 0x04237E12,
                      0x04239FFD, 0x0423A016):
            def mutated(start, size):
                data = bytearray(self.rs(start, size))
                offset = point + SHIFT - start
                if 0 <= offset < size:
                    data[offset] ^= 1
                return bytes(data)
            self.assertFalse(check(self.base_hash, self.stage_hash, self.rb, mutated, self.section), hex(point))

    def test_release_calls_inside_wider_detours(self):
        if __package__:
            from . import release_blocks
        else:
            import release_blocks

        def blocks(read, root=True):
            return release_blocks.reviewed_blocks(self.base_hash, self.stage_hash, self.rb, read, self.section, root)

        self.assertTrue(census.inside_console_storage_cut(0x00C95770, self.rb, self.rs, self.section))
        self.assertEqual(blocks(self.rs), {
            0x064DAA70: {0x064DFECD, 0x064DFF3C}, 0x03E934C0: {0x03E93566},
            0x08BBC850: {0x08BBCA1E},
        })
        worker = release_blocks.WORKER
        code = self.rs(worker, 48)
        self.assertEqual(code[:6], bytes.fromhex("8b7da84c89f6"))
        self.assertEqual(code[13:15], bytes.fromhex("ff15"))
        self.assertEqual(self.imports[worker + 19 + struct.unpack_from("<i", code, 15)[0]],
                         b"skylinevice_retire_regular_context")
        self.assertEqual(code[19:25], bytes.fromhex("84c075020f0b"))
        for pos, original in ((25, 0x08BBCA27), (32, 0x08BBCA2E)):
            old = self.rb(original + SHIFT, 7)
            self.assertEqual(code[pos:pos + 3], old[:3])
            self.assertEqual(worker + pos + struct.unpack_from("<i", code, pos + 3)[0],
                             original + SHIFT + struct.unpack_from("<i", old, 3)[0])
        self.assertEqual(code[39:44], bytes.fromhex("4983c628e9"))
        self.assertEqual(worker + 48 + struct.unpack_from("<i", code, 44)[0], 0x08BBCA6C + SHIFT)
        self.assertNotIn(0x064DAA70, blocks(self.rs, False))
        for point, owner, site in (
            (worker + 15, 0x08BBC850, 0x08BBCA1E),
            (0x08BBCA15 + SHIFT, 0x08BBC850, 0x08BBCA1E),
            (0x08BBCA6C + SHIFT, 0x08BBC850, 0x08BBCA1E),
            (0x0FFD1D8D, 0x064DAA70, 0x064DFECD),
            (0x0FFD231B, 0x064DAA70, 0x064DFF3C),
            (0x10043686, 0x03E934C0, 0x03E93566),
            (0x100EEE20, 0x03E934C0, 0x03E93566),
            (0x03E935C2 + SHIFT, 0x03E934C0, 0x03E93566),
            (0x100F24FB, 0x03E934C0, 0x03E93566),
        ):
            def changed(at, size):
                data = bytearray(self.rs(at, size))
                if at <= point < at + len(data):
                    data[point - at] ^= 1
                return bytes(data)
            self.assertNotIn(site, blocks(changed).get(owner, ()), hex(point))

    def test_color_backing_prior_storage(self):
        rule = census.load_rules(ROOT / "docs/engine/boundary-coverage/covered.tsv")[0x01BC7E10]
        self.assertEqual(census.rule_status(rule, self.rb, self.rs), "callee-covered-inside")
        call = 0x100F22AC
        self.assertEqual(self.rs(call, 2), bytes.fromhex("ff15"))
        iat = call + 6 + struct.unpack("<i", self.rs(call + 2, 4))[0]
        self.assertEqual(self.imports[iat], b"skylinevice_prim_texfamily_free")
        for point in (call, 0x100F2379, 0x100F243E, 0x100F24F9,
                      *(site + SHIFT for site in rule.patched_sites)):
            def changed(at, size):
                data = bytearray(self.rs(at, size))
                if at <= point < at + len(data):
                    data[point - at] ^= 1
                return bytes(data)
            self.assertIsNone(census.rule_status(rule, self.rb, changed), hex(point))

    def test_mainview_rt_access_owner(self):
        site = 0x0369F89D + SHIFT
        self.assertEqual(self.rb(site, 5), bytes.fromhex("e82e3fd702"))
        self.assertEqual(self.rs(site, 1), b"\xe8")
        start = site + 5 + struct.unpack("<i", self.rs(site + 1, 4))[0]
        self.assertEqual(self.section(start), b".svtext")
        iat = start + 17 + struct.unpack("<i", self.rs(start + 13, 4))[0]
        self.assertEqual(self.imports[iat], b"skylinevice_mainview_rt_access")
        self.assertEqual(self.rs(start, 13), bytes.fromhex("488d3d") +
                         struct.pack("<i", -start - 7) + bytes.fromhex("4883ec08ff15"))
        self.assertEqual(self.rs(start + 17, 12), bytes.fromhex("4883c40883f80174020f0bc3"))
        self.assertEqual(self.rs(0x0A3E9CC0 + SHIFT, 8), bytes(8))
        for other in (0x011F3BA1, 0x03163ED5):
            self.assertEqual(self.rs(other + SHIFT, 5), self.rb(other + SHIFT, 5))

    def test_weathering_access_owner(self):
        entry = 0x062FDC60
        site = entry + SHIFT
        cuts = census.load_entry_cuts(ROOT / "docs/engine/boundary-coverage/entry-cuts.tsv")
        def covered(read):
            return census.whole_entry_installed(entry, cuts, self.rb, read)
        self.assertTrue(covered(self.rs))
        start = site + 5 + struct.unpack("<i", self.rs(site + 1, 4))[0]
        self.assertEqual(self.section(start), b".svtext")
        iat = start + 26 + struct.unpack("<i", self.rs(start + 22, 4))[0]
        self.assertEqual(self.imports[iat], b"skylinevice_weathering_classifier")
        for point in (site, 0x0A3E9CC0 + SHIFT, *range(start, start + 38)):
            def changed(at, size):
                data = bytearray(self.rs(at, size))
                if at <= point < at + len(data):
                    data[point - at] ^= 1
                return bytes(data)
            self.assertFalse(covered(changed), hex(point))

    def test_row22_requires_both_callers_and_imported_publisher(self):
        cuts = census.load_entry_cuts(ROOT / "docs/engine/boundary-coverage/entry-cuts.tsv")
        def covered(rs):
            return census.whole_entry_installed(0x02349720, cuts, self.rb, rs)
        self.assertTrue(covered(self.rs))
        self.assertFalse(covered(self.rb))
        entry = 0x02349720 + SHIFT
        start = entry + 5 + struct.unpack("<i", self.rs(entry + 1, 4))[0]
        self.assertEqual(self.section(start), b".svtext")
        iat = start + 17 + struct.unpack("<i", self.rs(start + 13, 4))[0]
        self.assertEqual(self.imports[iat], b"skylinevice_bind_row22_textures")
        name = int.from_bytes(self.rs(iat, 8), "little") + 2
        for point in (0x02349709 + SHIFT, 0x02349ED2 + SHIFT, start + 3, start + 13,
                      start + 26, start + 28, name):
            def changed(at, size):
                data = bytearray(self.rs(at, size))
                if at <= point < at + len(data):
                    data[point - at] ^= 1
                return bytes(data)
            self.assertFalse(covered(changed), hex(point))

    def test_device_context_pair_requires_native_stage_and_failure_branch(self):
        sites = native_rollover.device_context_sites
        pair = self.base_hash, self.stage_hash
        self.assertEqual(sites(*pair, self.rb, self.rs, self.section), {0x0851BEBC, 0x0851BECC})
        self.assertFalse(sites("other", self.stage_hash, self.rb, self.rs, self.section))
        self.assertFalse(sites(self.base_hash, "other", self.rb, self.rs, self.section))
        end = 0x0417C103 + SHIFT + 17
        iat = end + struct.unpack("<i", self.rs(end - 4, 4))[0]
        self.assertEqual(self.imports[iat], b"skylinevice_initialize_device_stage")
        for point in (0x0854399C, 0x0417C103, 0x085439A5, 0x0851BEBC, 0x0851BECC):
            def changed(at, size):
                data = bytearray(self.rs(at, size))
                if at <= point + SHIFT < at + len(data):
                    data[point + SHIFT - at] ^= 1
                return bytes(data)
            self.assertFalse(sites(*pair, self.rb, changed, self.section), hex(point))

    def test_native_rollover_requires_command_span_and_replaced_label_writer(self):
        reviewed = native_rollover.reviewed
        self.assertTrue(reviewed(self.base_hash, self.stage_hash, self.rb, self.rs, self.section))
        self.assertFalse(reviewed("other", self.stage_hash, self.rb, self.rs, self.section))
        self.assertFalse(reviewed(self.base_hash, "other", self.rb, self.rs, self.section))

        call = 0x0FF6386D
        data = self.rs(call, 6)
        self.assertEqual(data[:2], b"\xff\x15")
        iat = call + 6 + struct.unpack("<i", data[2:])[0]
        self.assertEqual(self.imports[iat], b"skylinevice_command_span")

        # Device setup replaces the only stock GPU label writer. The review
        # covers only the native command span route, excluding discovery.
        for site in (0x011F7180 + SHIFT, 0x0854399C + SHIFT, 0x0417C103 + SHIFT,
                     0x0FF6385E, call, 0x0FF63873, 0x0FF63949, 0x0FF63A06, 0x0FF63AC1):
            def changed(at, size):
                data = bytearray(self.rs(at, size))
                if at <= site < at + len(data):
                    data[site - at] ^= 1
                return bytes(data)

            with self.subTest(rva=hex(site)):
                self.assertFalse(reviewed(self.base_hash, self.stage_hash, self.rb, changed, self.section))

        # BSS normally has no file bytes to mutate.
        label = 0x0E3BF118 + SHIFT

        def nonzero_label(at, size):
            if label <= at and at + size <= label + 8:
                return struct.pack("<Q", 1)[at - label:at - label + size]
            return self.rs(at, size)

        self.assertFalse(reviewed(self.base_hash, self.stage_hash, self.rb, nonzero_label, self.section))

    def test_scaleform_materialization_requires_device_and_all_detours(self):
        reviewed = scaleform_materialization.reviewed
        self.assertTrue(reviewed(self.base_hash, self.stage_hash, self.rb, self.rs, self.section))
        self.assertFalse(reviewed("other", self.stage_hash, self.rb, self.rs, self.section))
        self.assertFalse(reviewed(self.base_hash, "other", self.rb, self.rs, self.section))

        def branch(site, opcode):
            at = site + SHIFT
            data = self.rs(at, 5)
            self.assertEqual(data[:1], opcode)
            return at + 5 + struct.unpack("<i", data[1:])[0]

        def check_import(at, opcode, name):
            data = self.rs(at, 6)
            self.assertEqual(data[:2], opcode)
            iat = at + 6 + struct.unpack("<i", data[2:])[0]
            self.assertEqual(self.imports[iat], ("skylinevice_" + name).encode())

        detours = {
            0x01A1B2B7: "sync_site",
            0x01BC7E10: "prim_texfamily",
            0x01BCBCD8: "prim_texfamily",
            0x01BC71C0: "prim_texfamily",
            0x01A1A0F0: "ui_texture_retire",
            0x01A1BE06: "ui_texture_raw_update",
            0x01A1C5B2: "ui_texture_map",
            0x01A1C7D4: "ui_texture_abort_map",
            0x01A1C4AC: "ui_texture_abort_map",
            0x0050A590: "ui_texture_unmap",
            0x01A1C6FB: "ui_texture_plane_size",
        }
        for site, name in detours.items():
            with self.subTest(site=hex(site), name=name):
                start = branch(site, b"\xe9")
                # Decode instruction boundaries so an immediate cannot masquerade as a call.
                body = self.decoder.disasm(self.rs(start, 640), start)
                call = next((ins.address for ins in body if ins.bytes[:2] == b"\xff\x15"), None)
                self.assertIsNotNone(call)
                check_import(call, b"\xff\x15", name)

        device = 0x0854399C
        thunk = branch(device, b"\xe8")
        self.assertEqual(thunk, 0x0417C103 + SHIFT)
        check_import(thunk + 11, b"\xff\x25", "initialize_device_stage")

        for site in (*detours, device):
            def changed(at, size):
                data = bytearray(self.rs(at, size))
                if at <= site + SHIFT < at + len(data):
                    data[site + SHIFT - at] ^= 1
                return bytes(data)
            with self.subTest(mutated=hex(site)):
                self.assertFalse(reviewed(self.base_hash, self.stage_hash, self.rb, changed, self.section))

    def test_import_identity(self):
        for call, name in (
            (0x04246CEF, "create_startup_scene_color"), (0x04247DE7, "create_startup_scene_target"),
            (0x01969390, "activate_post_primary_camera"), (0x06F74E74, "activate_post_primary_camera"),
            (0x08554264, "upload_startup_font_atlas"),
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
