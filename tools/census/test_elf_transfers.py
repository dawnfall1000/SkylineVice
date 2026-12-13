import io
import unittest

if __package__:
    from .elf_transfers import compare
    from .coverage_receipt import require_original
else:
    from elf_transfers import compare
    from coverage_receipt import require_original


class OriginalTransfers(unittest.TestCase):
    def test_silent_loss_and_substitution(self):
        # Original calls a second block. Both conversions lose that block.
        out = io.BytesIO()
        images = {k: {0: ("call", "00000009"), 5: ("return", "-"),
                      9: ("return", "-")} for k in ("stock", "staged")}
        data = compare(bytes.fromhex("e8 01000000 c3 ff d0 c3"), 0, {0}, images, out)
        self.assertEqual(data["statuses"], dict(conversion_difference=1, same=1,
                                                elf_only=2, outside_elf_walk=1))
        self.assertIn(b"00000006\tindirect_call\t-", out.getvalue())
        summary = dict(elf=data, root_sources=dict(roots=1), closure_delta=dict(union_sites=3),
                       mainview=dict(calls=1, transfers=dict(direct_calls=2, indirect_calls=1,
                                                            exits=0, listed=1, unlisted=2)),
                       report_sha256={"archive/mainview_transfers.tsv": "",
                                      "archive/elf_transfers.tsv.gz": ""})
        require_original(summary)
        with self.assertRaisesRegex(ValueError, "ELF transfer"):
            require_original(dict(summary, closure_delta=dict(union_sites=4)))
        summary["mainview"]["transfers"]["unlisted"] -= 1
        with self.assertRaisesRegex(ValueError, "main-view transfer"):
            require_original(summary)

    def test_common_indirect_is_open(self):
        entries = {0: ("indirect_jump", "-")}
        result = compare(b"\xff\xe0", 0, {0}, dict(stock=entries, staged=entries), io.BytesIO())
        self.assertEqual(result["statuses"], {"unresolved": 1})
        self.assertFalse(result["execution_verified"])

    def test_no_roots_is_invalid(self):
        with self.assertRaisesRegex(ValueError, "empty ELF"):
            compare(b"\xc3", 0, set(), {}, io.BytesIO())
