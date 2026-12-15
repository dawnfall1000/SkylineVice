"""Boot ledger: one row per boot, so drift into boot-stop-fix is visible. Never blocks.
Usage: boot_ledger.py <prefix> <uncovered-sites-or-?> <BOOT_FOR text>
Ledger: target/boot-ledger.tsv (local state). Prints a REMINDER when the boot names no work-list
item or when the uncovered-site count has not moved for 2 or more boots.
"""
import sys, time
from pathlib import Path

LEDGER = Path(__file__).resolve().parents[2] / "target/boot-ledger.tsv"


def streak(rows):
    """Number of trailing boots with the same uncovered count as the last row."""
    n = 0
    for r in reversed(rows):
        if r[2] != rows[-1][2]:
            break
        n += 1
    return n


def main():
    prefix, uncovered, purpose = sys.argv[1], sys.argv[2], " ".join(sys.argv[3:]).strip()
    rows = []
    if LEDGER.exists():
        rows = [l.split("\t") for l in LEDGER.read_text(encoding="utf-8").splitlines()[1:] if l.count("\t") >= 3]
    rows.append([time.strftime("%Y-%m-%d %H:%M"), prefix, uncovered, purpose or "-"])
    LEDGER.parent.mkdir(exist_ok=True)
    LEDGER.write_text("when\tprefix\tuncovered_sites\tboot_for\n" + "".join("\t".join(r) + "\n" for r in rows), encoding="utf-8")
    n = streak(rows)
    print(f"boot ledger: {prefix} uncovered_sites={uncovered} boots_without_coverage_change={n - 1} for={purpose or '-'}")
    if not purpose:
        print("[REMINDER] BOOT_FOR is empty: name the work-list item (live-anykyty entry / spec F01-F16 / PROGRESS task) this boot verifies. "
              "A boot that verifies nothing on the list is discovery by crash.")
    if n >= 3:
        print(f"[REMINDER] {n - 1} boots since the uncovered-site count last moved ({uncovered}). Stop booting: go back to the work list in PROGRESS.md "
              "and docs/engine/boundary-coverage/live-anykyty, batch owners statically, then boot once.")


if __name__ == "__main__":
    main()
