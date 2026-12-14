"""Boot gate: refuse to boot unless the menu-path gate map is complete.

Reads target/census/<round>-gates-master.tsv (merged from every worker's
<round>-gates-<pkg>.tsv; columns pkg, root, site_elf, function, kind, owner,
condition, stock_evidence, observed_or_static, fix_status, note).
Boot is allowed only when every row has fix_status 'closed', 'witness' or 'offmenu', and
every 'witness' row names the live value it needs in 'note'.
Usage: map_gate.py [MASTER_TSV]. Exit 0 = boot allowed, 1 = refused.
"""
import csv
import pathlib
import sys

DEFAULT = r"D:/SkylineVice/target/census/r24-gates-master.tsv"


def main() -> int:
    master = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else DEFAULT)
    if not master.exists():
        print(f"MAP GATE: {master} missing; walk and classify the menu path before booting")
        return 1
    rows = list(csv.DictReader(master.open(encoding="utf-8"), delimiter="\t"))
    if not rows:
        print("MAP GATE: master gate table is empty")
        return 1
    status = lambda r: (r.get("fix_status") or "").strip()
    # 'offmenu' rows (reached_on_menu=no: the site or its cut never ran in the stock menu run)
    # stay in the master for audit but do not block the boot.
    open_rows = [r for r in rows if status(r) not in ("closed", "witness", "offmenu")]
    bad_witness = [r for r in rows if status(r) == "witness" and not (r.get("note") or "").strip()]
    witness = [r for r in rows if status(r) == "witness"]
    print(f"MAP GATE: {len(rows)} gates, {len(open_rows)} open, {len(witness)} witness-only")
    for r in (open_rows + bad_witness)[:40]:
        print("  OPEN", r.get("pkg"), r.get("site_elf"), r.get("kind"), (r.get("condition") or "")[:100])
    if open_rows or bad_witness:
        print("MAP GATE: boot refused; close these gates or record the exact witness each needs")
        return 1
    for r in witness[:40]:
        print("  WITNESS", r.get("pkg"), r.get("site_elf"), (r.get("note") or "")[:100])
    return 0


if __name__ == "__main__":
    sys.exit(main())
