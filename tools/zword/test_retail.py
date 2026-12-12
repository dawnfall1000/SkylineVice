"""Offline bridge tests, no ELF, MCP or local analysis store required."""
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import retail


class BridgeTests(unittest.TestCase):
    def test_only_eligible_symbols_are_mirrored(self):
        rows = [(1, "Owner", "function"), (2, "SideKey", "code"),
                (3, "Table", "data"), (4, "A" * 129, "function")]
        with patch.object(retail, "rows", return_value=rows):
            self.assertEqual(retail.desired(), {("function_name", 1): "Owner",
                                                ("global_name", 3): "Table"})
        with self.assertRaises(ValueError):
            retail.decompile(*rows[1])

    def test_sync_respects_other_writers_and_binary_identity(self):
        want = {("function_name", 1): "Owner"}
        entry = dict(kind="function_name", key="0x1", value="Prior", by="user")
        snapshot = dict(binary_id=retail.ID, entries=[entry])
        with self.assertRaises(ValueError):
            retail.edits(want, snapshot)
        entry.update(author=retail.AUTHOR, by="agent")
        self.assertEqual(retail.edits(want, snapshot)[0]["value"], "Owner")
        entry["value"] = "Owner"
        self.assertFalse(retail.edits(want, snapshot))
        with self.assertRaises(ValueError):
            retail.edits({}, snapshot)
        snapshot["binary_id"] = "wrong"
        with self.assertRaises(ValueError):
            retail.edits(want, snapshot)

    def test_partial_pages_are_pinned_and_incomplete_output_is_not_published(self):
        def page(offset, revision):
            return dict(binary_id=retail.ID, address="0x1", offset=offset,
                        next_offset=None if offset else 1, complete_text=bool(offset),
                        analysis_status="partial", pseudocode=f"line{offset}\n",
                        annotations=dict(revision=revision, function=dict(name="Owner")),
                        decompilation=dict(artifact_id="a", graph_artifact_id="g",
                                           coverage=dict(output_limited=False)))

        with tempfile.TemporaryDirectory() as work, patch.object(retail, "OUT", Path(work)):
            with patch.object(retail, "call", side_effect=[page(0, 1), page(1, 1)]):
                path, status, body = retail.decompile(1, "Owner", "function")
                self.assertEqual(status, "partial")
                self.assertEqual(body, "line0\nline1\n")
            previous = path.read_bytes()
            for last in [page(1, 2), dict(page(1, 1), complete_text=False)]:
                with patch.object(retail, "call", side_effect=[page(0, 1), last]):
                    with self.assertRaises(ValueError):
                        retail.decompile(1, "Owner", "function")
                self.assertEqual(path.read_bytes(), previous)


if __name__ == "__main__":
    unittest.main()
