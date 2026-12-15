from pathlib import Path
import tempfile
import unittest

if __package__:
    from .job_omissions import matches
else:
    from job_omissions import matches


class JobOmissionsTest(unittest.TestCase):
    def test_exact_entries_and_indirect_leads(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "stderr"
            joined = Path(tmp) / "joined.tsv"
            skip = "unowned render job skipped (logged once): type 65 fn 02E33470 arg 0x0\n"
            log.write_text("SkylineVice frame graph: " + skip + skip +
                           "recorded type 90 fn 02083D80\n" + skip.replace("02E33470", "02E334701"),
                           encoding="utf-8")
            joined.write_text(
                "entry\tname\texecuting_samples\tstack_samples\tevidence\tproducer_leads\n"
                "02083D80\tother\t5\t6\texecuting\tvia 02E33470\n"
                "02E33470\tjob\t4\t8\texecuting\t02E33470\n"
                "00000010\tleaf\t2\t3\texecuting\tunknown | 02e33470\n"
                "00000020\tstale\t0\t5\ton-stack\t02E33470\n", encoding="utf-8")
            self.assertEqual(list(matches(log, joined)), [
                (65, "02E33470", "entry", "02E33470", "job", "4", "8"),
                (65, "02E33470", "producer-lead", "00000010", "leaf", "2", "3"),
            ])


if __name__ == "__main__":
    unittest.main()
