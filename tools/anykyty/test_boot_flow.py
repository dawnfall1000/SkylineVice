import json
import unittest

if __package__:
    from .boot_flow import snapshot
else:
    from boot_flow import snapshot


def resolve(va):
    return {
        0x0417C055: {"status": "decoded-call", "site_elf": "0x0417c050", "producer_elf": "0x0417c010"},
        0x0000ABCD: {"status": "no-owner"},
    }[va]


def call(seq=41, t=9000000000000001, tid=7864321, fn="sceVideoOutOpen"):
    return {
        "seq": seq, "t": t, "tid": tid, "k": "agc.call", "fn": fn,
        "ret": {"m": 0, "va": "0417C055"},
        "chain": [{"m": 0, "va": "0417C055"}, {"m": 0, "va": "0000abcd"}],
        "args": ["private-argument", "0xDEADBEEF"],
    }


class BootFlowTests(unittest.TestCase):
    def test_outermost_first_and_unresolved_frames_preserve_return_address(self):
        data = snapshot(iter([call()]), resolve)
        self.assertEqual(data["first"], 41)
        self.assertEqual(data["events"], [0, 0])
        outer = ["0000ABCD", None, None]
        inner = ["0417C055", "0417C050", "0417C010"]
        self.assertCountEqual(data["frames"], [outer, inner])
        indexes = [data["frames"].index(outer), data["frames"].index(inner)]
        self.assertEqual(data["paths"], [[0, "sceVideoOutOpen", indexes]])

    def test_repeated_calls_keep_each_delta_and_share_paths_by_thread_function_and_stack(self):
        start = 9000000000000001
        short = call(45, start + 24)
        short["chain"] = short["chain"][:1]
        rows = [
            call(41, start), call(42, start), call(43, start + 7, tid=1234567),
            call(44, start + 19, fn="sceVideoOutClose"), short, call(46, start + 25),
        ]
        data = snapshot(iter(rows), resolve)
        self.assertEqual(data["events"], [0, 0, 0, 0, 7, 1, 12, 2, 5, 3, 1, 0])
        self.assertEqual(len(data["frames"]), 2)
        outer, inner = data["paths"][0][2]
        self.assertEqual(data["paths"], [
            [0, "sceVideoOutOpen", [outer, inner]],
            [1, "sceVideoOutOpen", [outer, inner]],
            [0, "sceVideoOutClose", [outer, inner]],
            [0, "sceVideoOutOpen", [inner]],
        ])
        public = json.dumps(data)
        for secret in ("private-argument", "0xDEADBEEF", "7864321", "1234567", '"args"', '"tid"'):
            self.assertNotIn(secret, public)

    def test_rejects_empty_or_discontinuous_input(self):
        for rows in ([], [call(), call(40)], [call(), call(41)], [call(), call(43)],
                     [call(), call(42, 9000000000000000)]):
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                snapshot(iter(rows), resolve)

    def test_identical_nested_returns_keep_each_stack_level(self):
        row = call()
        row["chain"].append({"m": 0, "va": "0000ABCD"})
        data = snapshot([row], resolve)
        self.assertEqual(len(data["frames"]), 2)
        outer, repeated, inner = data["paths"][0][2]
        self.assertEqual(outer, repeated)
        self.assertNotEqual(outer, inner)

    def test_rejects_wrong_kind_foreign_module_and_mismatched_return(self):
        for bad in ("kind", "ret_module", "inner_module", "outer_module", "ret_va"):
            row = call(42)
            if bad == "kind":
                row["k"] = "probe.hit"
            elif bad == "ret_module":
                row["ret"]["m"] = 1
            elif bad == "inner_module":
                row["chain"][0]["m"] = 1
            elif bad == "outer_module":
                row["chain"][1]["m"] = 1
            else:
                row["ret"]["va"] = row["chain"][1]["va"]
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                snapshot(iter([call(), row]), resolve)


if __name__ == "__main__":
    unittest.main()
