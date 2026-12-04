"""Verify r49 p2 lower_all receipts, and emit the package census (no device use)."""
import argparse
import collections
from pathlib import Path
import struct

from r49_wave32_audit import ident, read, write


def passed(r):
    return all(r[k] == "pass" for k in ("decode", "lower", "spv_check", "spirv_val"))


def spv_ops(path):
    spv = path.read_bytes()
    words = struct.unpack(f"<{len(spv) // 4}I", spv)
    assert words[0] == 0x07230203
    idx = 5
    ops = collections.Counter()
    while idx < len(words):
        n, op = divmod(words[idx], 1 << 16)
        assert n and idx + n <= len(words)
        ops[op] += 1
        idx += n
    return ops


def spv_name(r):
    return f"{r['archive_offset'][2:]}-{r['stage']}-{r['ordinal']}-{r['key']}.spv"


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--work", required=True, type=Path)
    p.add_argument("--baseline-spv", required=True, type=Path)
    p.add_argument("--evidence", required=True, type=Path)
    p.add_argument("--gates", required=True, type=Path)
    a = p.parse_args()
    w = a.work
    old = {ident(r): r for r in read(w / "base.tsv")}
    new = {ident(r): r for r in read(w / "p2-final.tsv")}
    assert set(old) == set(new) and len(new) == 273
    assert all(r["decode"] == "pass" for r in new.values())
    sites = {(r["key"], r["ordinal"]): r for r in read(w / "audit/sites.tsv")}
    assert len(sites) == len(new)
    exact = {(r["effect"], x.strip().split(":", 1)[1])
             for r in read(a.evidence) if r["basis"] == "exact-selection"
             for x in r["stages"].split(",") if x.strip().startswith("1:")}
    counts = collections.Counter()
    gates = []
    for key, r in new.items():
        note = r["lower"]
        s = sites[r["key"], r["ordinal"]]
        if "engine-proven 32-lane fragment cohort" in note:
            kind = "row-cohort"
        elif "lane read into an SGPR" in note:
            kind = "scalar-lane-read"
        elif "DPP lane exchange inside" in note:
            kind = "quad-arm"
        elif "properly nested if/else" in note:
            kind = "non-nested-cfg"
        else:
            raise AssertionError((key, note))
        counts[kind] += 1
        if kind == "row-cohort":
            ctrls = [int(x.rsplit(":", 1)[-1], 16) >> 8 & 511 for x in s["sites"].split(",")]
            assert all(c <= 0xff or c in (0x111, 0x112, 0x114, 0x118) for c in ctrls)
            assert all(c in ctrls for c in (0x111, 0x112, 0x114, 0x118))
            counts[(kind, r["effect"])] += 1
        gates.append(dict(pkg="p2", root="sv-shader r43 inventory; not an ELF gate", site_elf="-",
                          function=f"PS {r['ordinal']} {r['program']}", kind=f"shader-wave32-{kind}",
                          owner="wave32_dpp.rs + exec/wqm32.rs", condition=note,
                          stock_evidence=old[key]["lower"], observed_or_static="static (CPU-only lower_all)",
                          fix_status="open", note=f"key {r['key']}; archive {r['archive_offset']}; "
                          f"exact menu selection: {(r['effect'], r['ordinal']) in exact}; "
                          f"{len(s['sites'].split(',')) if s['sites'] else 0} decoded DPP16 sites"))
    assert counts["row-cohort"] == 240 and counts["non-nested-cfg"] == 25
    assert counts["scalar-lane-read"] == counts["quad-arm"] == 4
    assert not any((r["effect"], r["ordinal"]) in exact for r in new.values())
    write(a.gates, list(gates[0]), gates)
    controls = read(w / "controls-final.tsv")
    assert len(controls) == 108 and all(passed(r) for r in controls)
    base_controls = {ident(r): r for r in read(w / "base-controls.tsv")}
    assert set(base_controls) == {ident(r) for r in controls}
    assert all(passed(r) for r in base_controls.values())
    changed = []
    for r in controls:
        name = spv_name(r)
        baseline = (a.baseline_spv / name).read_bytes()
        assert baseline == (w / "base-controls-spv/spv" / name).read_bytes(), name
        if baseline != (w / "controls-spv/spv" / name).read_bytes():
            changed.append((r["stage"], r["ordinal"]))
    assert sorted(changed) == [("CS", "1276"), ("CS", "597"), ("CS", "747")], changed
    identical = len(controls) - len(changed)
    fixtures = {r["program"]: r for r in read(w / "fixtures-final.tsv")}
    success = {"ps_quad", "ps_narrowed_wqm", "ps_zero_live_tail", "cs_rows"}
    assert {k for k, r in fixtures.items() if passed(r)} == success
    rejects = {"ps_quad_narrow_refuse": "converged, whole-quad EXEC site",
               "ps_row_refuse": "engine-proven 32-lane fragment cohort",
               "ps_unmasked_tail_refuse": "not implied by the live mask"}
    assert set(fixtures) == success | set(rejects)
    assert all(why in fixtures[k]["lower"] for k, why in rejects.items())
    for k in success:
        ops = spv_ops(w / "fixtures-spv/spv" / spv_name(fixtures[k]))
        if k == "cs_rows":
            assert ops[339] >= 2 and ops[345] == 2  # ballot + one shuffle per row opcode
            assert fixtures[k]["workgroup"] == "32x1x1"
        else:
            assert ops[365] >= 4  # OpGroupNonUniformQuadBroadcast
            assert ops[345] == 0  # no packed/physical-lane shuffle
            assert ops[252] == 1  # final OpKill under the export's valid mask
    print(dict(counts))
    print(f"{len(controls)} r47 controls validated ({identical} byte-identical); {len(success)} synthetic validates; "
          f"{len(rejects)} expected refusals; {len(gates)} gates")


if __name__ == "__main__":
    main()
