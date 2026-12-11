"""GPU-free save-path launch tests. No title process, window, or decoded world fixture."""
from __future__ import annotations

import contextlib
import io
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import prepare_save_launch as launch
import verify_save_set as vss
from test_verify_save_set import container, make_set, param


class LaunchTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.base = Path(self.tmp.name)
        self.run_dir = self.base / "user run"
        self.root = make_set(self.run_dir / "_SaveData" / "PPSA38500")
        for slot, kind in (("Player", 3), ("SettingsProfileSettings", 2)):
            directory = self.root / ("SAVEDATA" + slot)
            (directory / "sce_sys").mkdir(parents=True)
            (directory / slot).write_bytes(container(kind=kind, revision=1, slot=slot))
            (directory / "sce_sys" / "param.bin").write_bytes(param(slot))
            (directory / "sce_sys" / "blocks.bin").write_bytes(struct.pack("<Q", 96))
        self.selected = self.root / "SAVEDATASARC0000" / "SARC0000"

    def prepare(self, path=None):
        return launch.prepare_launch(path or self.selected, self.run_dir)

    def test_selected_old_slot_is_the_only_story_entry(self):
        original = {p.relative_to(self.root): (p.read_bytes(), p.stat().st_mtime_ns)
                    for p in self.root.rglob("*") if p.is_file()}
        result = self.prepare()
        staged = Path(result["save_root"])
        report = vss.load_save_set(staged)
        self.assertTrue(report.ok, report.errors)
        self.assertEqual([e.slot for e in report.entries], ["SARC0000"])
        self.assertEqual((staged / "SAVEDATASARC0000" / "SARC0000").read_bytes(), self.selected.read_bytes())
        self.assertFalse((staged / "sce_sdmemory").exists())
        self.assertEqual(set(report.containers), {"SAVEDATASARC0000", "SAVEDATAPlayer", "SAVEDATASettingsProfileSettings"})
        after = {p.relative_to(self.root): (p.read_bytes(), p.stat().st_mtime_ns)
                 for p in self.root.rglob("*") if p.is_file()}
        self.assertEqual(after, original)
        self.assertEqual(result["state"], "prepared")  # NOT a claim that the title loaded a world.
        self.assertEqual(json.loads(Path(result["manifest"]).read_text()), result)

    def test_installed_slot_directory_and_file_are_equivalent(self):
        one = self.prepare()
        two = self.prepare(self.selected.parent)
        self.assertNotEqual(one["run_dir"], two["run_dir"])
        self.assertEqual(one["container_sha256"], two["container_sha256"])
        self.assertEqual(one["selected_slot"], two["selected_slot"])

    def test_raw_asav_file_with_spaces_uses_embedded_slot(self):
        raw = self.base / "my save backup.asav"
        raw.write_bytes(self.selected.read_bytes())
        result = self.prepare(raw)
        self.assertEqual(result["selected_slot"], "SARC0000")
        self.assertTrue((Path(result["save_root"]) / "SAVEDATASARC0000" / "SARC0000").is_file())

    def test_autosave_keeps_memory_contract_and_has_no_competing_manual_slots(self):
        source = self.root / "sce_sdmemory" / "1000" / "memory.dat"
        result = self.prepare(source)
        staged = Path(result["save_root"])
        target = staged / "sce_sdmemory" / "1000" / "memory.dat"
        self.assertEqual(target.stat().st_size, vss.TITLE_MEMORY_SIZE)
        self.assertTrue(target.read_bytes().startswith(source.read_bytes()))
        report = vss.load_save_set(staged)
        self.assertTrue(report.ok, report.errors)
        self.assertEqual([e.slot for e in report.entries], ["SARC0015"])

    def test_missing_corrupt_jsav_or_profile_path_never_publish(self):
        invalid = self.base / "invalid.asav"
        cases = [(self.base / "absent", "not found"), (invalid, "bad magic")]
        invalid.write_bytes(b"JSAV" + b"\0" * 500)
        for path, error in cases:
            with self.subTest(path=path), self.assertRaises(launch.LaunchError) as caught:
                self.prepare(path)
            self.assertIn(error, str(caught.exception))
        with self.assertRaisesRegex(launch.LaunchError, "story save"):
            self.prepare(self.root / "SAVEDATAPlayer" / "Player")
        self.assertFalse((self.run_dir / "save-launches").exists())

    def test_embedded_path_is_never_used_as_a_path(self):
        malicious = self.base / "malicious.asav"
        malicious.write_bytes(container(slot="../../escape"))
        with self.assertRaisesRegex(launch.LaunchError, "slot name"):
            self.prepare(malicious)
        self.assertFalse((self.run_dir / "save-launches").exists())

    def test_missing_user_profiles_fails_before_staging(self):
        (self.root / "SAVEDATAPlayer" / "Player").unlink()
        with self.assertRaisesRegex(launch.LaunchError, "Player"):
            self.prepare()
        self.assertFalse((self.run_dir / "save-launches").exists())

    def test_bad_slot_timestamp_and_empty_body_are_actionable(self):
        source = self.base / "bad.asav"
        cases = ((container(slot_index=8), "slot name"),
                 (container(stamp=2**64 - 1), "timestamp"),
                 (container(body=b""), "body is empty"))
        for data, reason in cases:
            source.write_bytes(data)
            with self.subTest(reason=reason), self.assertRaisesRegex(launch.LaunchError, reason):
                self.prepare(source)

    def test_custom_output_parent_does_not_write_next_to_source(self):
        output = self.base / "private worker target"
        result = launch.prepare_launch(self.selected, self.run_dir, output)
        self.assertEqual(Path(result["run_dir"]).parent, output)
        self.assertFalse((self.run_dir / "save-launches").exists())
        nested = self.root / "SAVEDATAPlayer" / "nested-output"
        with self.assertRaisesRegex(launch.LaunchError, "inside the source save tree"):
            launch.prepare_launch(self.selected, self.run_dir, nested)
        self.assertFalse(nested.exists())

    def test_copy_failure_cleans_only_its_unpublished_sandbox(self):
        sentinel = self.run_dir / "save-launches" / "previous-session"
        sentinel.mkdir(parents=True)
        with mock.patch.object(launch.shutil, "copytree", side_effect=OSError("disk full")):
            with self.assertRaisesRegex(launch.LaunchError, "disk full"):
                self.prepare()
        self.assertTrue(sentinel.is_dir())
        self.assertEqual(list(sentinel.parent.iterdir()), [sentinel])
        self.assertTrue(self.selected.is_file())

    def test_cli_json_and_environment_option(self):
        with mock.patch.dict(launch.os.environ, {"SKYLINEVICE_SAVE_GAME": str(self.selected)}):
            with contextlib.redirect_stdout(io.StringIO()) as out:
                code = launch.main(["--run-dir", str(self.run_dir)])
        self.assertEqual(code, 0)
        self.assertEqual(json.loads(out.getvalue())["selected_slot"], "SARC0000")
        with contextlib.redirect_stderr(io.StringIO()) as err:
            code = launch.main(["--save-game", str(self.base / "missing"), "--run-dir", str(self.run_dir)])
        self.assertEqual(code, 2)
        self.assertIn("not found", err.getvalue())

    def test_powershell_prepare_only_needs_no_package_or_plan(self):
        script = Path(__file__).with_name("run-kyty.ps1")
        result = subprocess.run(["pwsh", "-NoProfile", "-File", str(script), "-SaveGame", str(self.selected),
                                 "-RunDir", str(self.run_dir), "-PrepareSaveOnly"],
                                capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
        manifest = json.loads(result.stdout)
        self.addCleanup(launch.shutil.rmtree, manifest["run_dir"])
        self.assertEqual(manifest["selected_slot"], "SARC0000")

    def test_powershell_missing_path_fails_before_asset_lookup(self):
        script = Path(__file__).with_name("run-kyty.ps1")
        result = subprocess.run(["pwsh", "-NoProfile", "-File", str(script), "-DryRun", "-SaveGame", str(self.base / "missing")],
                                capture_output=True, text=True, timeout=30)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Save path not found", result.stderr)

    def test_powershell_explicit_save_wins_over_environment(self):
        script = Path(__file__).with_name("run-kyty.ps1")
        env = dict(launch.os.environ, SKYLINEVICE_SAVE_GAME=str(self.base / "missing"))
        result = subprocess.run(["pwsh", "-NoProfile", "-File", str(script), "-PrepareSaveOnly",
                                 "-RunDir", str(self.run_dir), "-SaveGame", str(self.selected)],
                                env=env, capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
        manifest = json.loads(result.stdout)
        self.addCleanup(launch.shutil.rmtree, manifest["run_dir"])
        self.assertEqual(manifest["selected_slot"], "SARC0000")

    def test_powershell_environment_save_path(self):
        script = Path(__file__).with_name("run-kyty.ps1")
        env = dict(launch.os.environ, SKYLINEVICE_SAVE_GAME=str(self.selected))
        result = subprocess.run(["pwsh", "-NoProfile", "-File", str(script), "-PrepareSaveOnly",
                                 "-RunDir", str(self.run_dir)],
                                env=env, capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
        manifest = json.loads(result.stdout)
        self.addCleanup(launch.shutil.rmtree, manifest["run_dir"])
        self.assertEqual(manifest["selected_slot"], "SARC0000")

    def test_explicit_empty_disables_environment_save(self):
        script = Path(__file__).with_name("run-kyty.ps1")
        env = dict(launch.os.environ, SKYLINEVICE_SAVE_GAME=str(self.selected))
        result = subprocess.run(["pwsh", "-NoProfile", "-File", str(script), "-PrepareSaveOnly",
                                 "-RunDir", str(self.run_dir), "-SaveGame", ""],
                                env=env, capture_output=True, text=True, timeout=30)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("requires -SaveGame", result.stderr)


if __name__ == "__main__":
    unittest.main()
