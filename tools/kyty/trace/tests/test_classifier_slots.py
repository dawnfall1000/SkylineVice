"""Synthetic CS123 and CS124 slot observations for the svtrace reader."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from classifier_slots import summarize  # noqa: E402


SITES = {"tile123": "0643BDD9", "tile124": "0643C53D"}


def hit(name, seq, **changes):
    values = {
        "ctx": 4096,
        "B619": 0,
        "D124": 0,
        "D125": 0,
        "D122": 0,
        "A623": 0,
        "A624": 0,
        "B627": 0,
        "owner": 8192,
        "gate": 0,
        "id619": 619 * 4,
        "id125": 125 * 4,
        "id623": 623 * 4,
        "id624": 624 * 4,
        "id627": 627 * 4,
        "id122": 122 * 4,
        "tail": None,
    }
    values.update(changes)
    return {
        "k": "probe",
        "seq": seq,
        "name": name,
        "at": {"m": 0, "va": SITES[name]},
        "vals": values,
    }


def capture():
    installs = [
        {"k": "probe.status", "seq": seq, "name": name, "status": "installed"}
        for seq, name in enumerate(SITES, start=1)
    ]
    return installs + [hit("tile123", 3), hit("tile124", 4)]


class ClassifierSlotsTest(unittest.TestCase):
    def test_slot_counts_distinguish_null_unreadable_bound_and_wrong_id(self):
        events = capture()
        events.extend([
            hit("tile123", 5, B619=None),
            hit("tile123", 6, B619=0x12340000),
            hit("tile123", 7, B619=0, id619=620 * 4),
            hit("tile124", 8, B619=0x56780000, id619=618 * 4),
        ])
        counts = summarize(events)
        self.assertEqual(counts["tile123"]["B619"], {
            "null": 1, "unreadable": 1, "bound": 1, "id_mismatch": 1,
        })
        self.assertEqual(counts["tile124"]["B619"], {
            "null": 1, "unreadable": 0, "bound": 0, "id_mismatch": 1,
        })
        self.assertEqual(counts["tile123"]["D122"], {
            "null": 4, "unreadable": 0, "bound": 0, "id_mismatch": 0,
        })

    def test_spec_matches_dispatches_and_physical_tables(self):
        spec = Path(__file__).resolve().parents[1] / "probes-classifier-slots.txt"
        names = []
        for line in spec.read_text(encoding="utf-8").splitlines():
            if not line or line.startswith("#"):
                continue
            name, address, limit, when, *reads = line.split()
            names.append(name)
            self.assertEqual(address, "main:" + SITES[name])
            self.assertEqual((limit, when), ("limit=32", "when=always"))
            fields = dict(item.split("=", 1) for item in reads)
            self.assertLessEqual(len(fields), 24)
            self.assertEqual(len(fields), len(reads))
            self.assertEqual(set(fields), set(hit(name, 1)["vals"]))
            self.assertEqual(fields["ctx"], "rbx")
            for slot in ("A623", "A624", "B619", "B627", "D122", "D124", "D125"):
                base = 0x39c0 if slot.startswith("D") else 0x40
                offset = base + 8 * int(slot[1:])
                self.assertEqual(fields[slot], f"u64[rbx+{offset:#x}]")
        self.assertEqual(names, list(SITES))

    def test_unreadable_id_does_not_count_as_null(self):
        events = capture()
        events[2]["vals"]["id619"] = None
        self.assertEqual(summarize(events)["tile123"]["B619"]["unreadable"], 1)

    def test_wrong_va(self):
        events = capture()
        events[2]["at"]["va"] = SITES["tile124"]
        with self.assertRaises(ValueError):
            summarize(events)

    def test_missing_installation(self):
        for name in SITES:
            with self.subTest(name=name):
                events = [e for e in capture() if e["k"] != "probe.status" or e["name"] != name]
                with self.assertRaises(ValueError):
                    summarize(events)

    def test_missing_probe_hits(self):
        for name in SITES:
            with self.subTest(name=name):
                events = [e for e in capture() if e["k"] != "probe" or e["name"] != name]
                with self.assertRaises(ValueError):
                    summarize(events)

    def test_duplicate_sequence_across_probes(self):
        events = capture()
        events[-1]["seq"] = events[-2]["seq"]
        with self.assertRaises(ValueError):
            summarize(events)


if __name__ == "__main__":
    unittest.main()
