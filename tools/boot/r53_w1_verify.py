#!/usr/bin/env python3
"""r53 w1: prove every generated profile loads, WITHOUT running the title past the loader.

For each profile this starts cdb on the staged retail.exe (cwd = the stage directory, so its imports resolve), which
stops at the loader's initial breakpoint (ntdll!LdrpDoDebuggerBreak, before any title code). It then runs
`$$><profile` plus the five small extras, prints an own echo marker, lists the breakpoints with `bl`, and quits.
Checks per profile:
  * both markers appeared (R25W_WITNESS_ARMED, R53W1_PROFILE_ARMED name=<n> bps=<k>) and the load printed no debugger
    error ("Bad register", "Syntax error", "Couldn't resolve", "Bad", "Unable to ... expression"),
  * every manifest breakpoint ID that has a bp_id is present in `bl` (no silently dropped definition) and `bl` has no
    surprise generated IDs,
  * the R25W_NOT_ARMED lines (byte guard failed at the loader, or inside-patch at generation) are listed.
The first process event of the title (REACHED_PS5_ENTRY) can never occur: `q` follows the listing.

  py -3.12 -I tools/boot/r53_w1_verify.py --stage D:/SkylineVice/target/wk-integ-r21 \
      --profiles D:/SkylineVice/target/wk-r53-w1/profiles [--only cold1,hot] [--report <tsv>]
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import re
import subprocess
import sys
from pathlib import Path

CDB = ("C:/Program Files/WindowsApps/Microsoft.WinDbg_1.2611.4001.0_x64__8wekyb3d8bbwe/amd64/cdb.exe")
ERR = re.compile(r"(Bad register|Syntax error|Couldn't resolve|Bad (?:numeric|expression|command)|"
                 r"Unable to (?:execute|evaluate)|Operator error|Memory access error in|Command is too long|"
                 r"No such|unmatched)", re.I)
BL = re.compile(r"^\s*(\d+) [ed] ")


BPCMD = re.compile(r'bp(\d+)\s+(?:/1\s+)?retail\+0x[0-9a-fA-F]+\s+"((?:[^"\\]|\\.)*)"')
DRY_ERR = re.compile(r"(Syntax error|Bad register|Couldn't resolve|Memory access error|Operator error|"
                     r"Numeric expression missing|Bad (?:numeric|expression|command)|Unable to evaluate)", re.I)


def unescape(text: str) -> str:
    out, i = [], 0
    while i < len(text):
        if text[i] == "\\" and i + 1 < len(text) and text[i + 1] in '\\"':
            out.append(text[i + 1])
            i += 2
        else:
            out.append(text[i])
            i += 1
    return "".join(out)


def dry_run(stage: Path, outdir: Path, name: str, timeout: int):
    """Execute every breakpoint command string (minus its final `gc`) at the loader break, so a command that would
    not parse at its first hit is found now. Registers are whatever the loader thread has; the generated read guards
    ($vvalid) must keep every dereference safe, so a `Memory access error` is also a finding."""
    src = (outdir / f"{name}.cdb").read_text(encoding="ascii")
    cmds = [(int(m.group(1)), unescape(m.group(2))) for m in BPCMD.finditer(src)]
    arm = outdir / f"{name}-water-arm.cdb"
    script = []
    for bid, cmd in cmds:
        cmd = re.sub(r";\s*gc\s*$", "", cmd.strip())
        script += [f".echo R53W1_DRY {bid}", cmd]
    if arm.is_file():
        # the watch arming needs live view pointers: substitute three real addresses to test the `ba` syntax
        text, n = arm.read_text(encoding="ascii"), 0
        def sub(m):
            nonlocal n
            n += 1
            return f"retail+0x{0x1000200 + 0x100 * n:x}"
        text = re.sub(r"poi\(retail\+0xbf78[0-9a-f]+\)", sub, text)
        dry = outdir / f"{name}-water-arm.dry.cdb"
        dry.write_text(text, encoding="ascii")
        script += [".echo R53W1_DRY water-arm", f"$$><{dry.as_posix()}", "bl 4990 4991 4992"]
    drv = outdir / f"{name}.dry.cdb"
    drv.write_text("\n".join(script + [".echo R53W1_DRY_END", "q"]) + "\n", encoding="ascii")
    res = subprocess.run([CDB, "-cf", drv.as_posix(), (stage / "retail.exe").as_posix()], cwd=stage,
                         capture_output=True, timeout=timeout)
    text = res.stdout.decode("utf-8", errors="replace")
    (outdir / f"{name}.dry.log").write_text(text, encoding="utf-8")
    findings, current = [], None
    for ln in text.splitlines():
        m = re.search(r"R53W1_DRY (\S+)\s*$", ln)
        if m and not ln.lstrip().startswith("0:"):
            current = m.group(1)
        if DRY_ERR.search(ln) and "timestamp" not in ln:
            findings.append((current, ln.strip()[:200]))
    return len(cmds), "R53W1_DRY_END" in text, findings


def verify_menu_manifest(stage, outdir, manifest):
    # py -I excludes the script directory; resolve helpers exactly as the generator does.
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from r25_witness_gen import Elf, Pe, PE_DELTA
    from r51_s12_witness import row252_status_rvas

    pe_path = stage / "retail.exe"
    with pe_path.open("rb") as fh:
        sha = hashlib.file_digest(fh, "sha256").hexdigest()
    if sha != (outdir / "menu.pe.sha256").read_text(encoding="ascii").strip():
        raise ValueError("menu profile was generated for a different staged PE")
    elf = Elf(Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    linked = {
        ("s12", "0852FEF2", "row252_native_status"): None,
        ("s12", "08530BEA", "row252_finish_status"): None,
    }
    linked = dict(zip(linked, row252_status_rvas(elf, Pe(pe_path)), strict=True))
    seen_linked = set()
    definitions = []
    for row in manifest:
        key = (row["pkg"], row["site_elf"], row["tag"])
        rva = int(row["bp_rva"], 16)
        if not row["bp_id"].isdigit() or row["generation_status"] not in ("stock", "patch-start"):
            raise ValueError(f"menu probe is not armed: {key}")
        if row["role"] == "owner-return":
            if linked.get(key) != rva or row["bp_elf"] or row["generation_status"] != "patch-start":
                raise ValueError(f"menu linked return does not match the staged row-252 owner: {key}")
            seen_linked.add(key)
        elif (key in linked or int(row["bp_elf"], 16) != int(row["site_elf"], 16)
              or rva != int(row["site_elf"], 16) + PE_DELTA):
            raise ValueError(f"menu probe must use its exact ELF+0x10000 RVA: {key}")
        definitions.append((int(row["bp_id"]), rva))
    if seen_linked != set(linked) or any(len(set(col)) != len(definitions) for col in zip(*definitions)):
        raise ValueError("menu needs both row-252 returns and unique breakpoint IDs/RVAs")
    text = (outdir / "menu.cdb").read_text(encoding="ascii")
    actual = [(int(i), int(rva, 16)) for i, rva in
              re.findall(r'\bbp(\d+)\s+retail\+0x([0-9a-f]+)\s+"', text, re.I)]
    if sorted(actual) != sorted(definitions):
        raise ValueError("menu CDB breakpoint definitions do not match the manifest")


def verify(stage: Path, outdir: Path, name: str, extras: list[str], timeout: int):
    with (outdir / f"{name}.manifest.tsv").open(encoding="utf-8") as fh:
        manifest = list(csv.DictReader(fh, delimiter="\t"))
    if name == "menu":
        verify_menu_manifest(stage, outdir, manifest)
    drv = outdir / f"{name}.verify.cdb"
    drv.write_text("\n".join([f"$$><{(outdir / (name + '.cdb')).as_posix()}"]
                             + [f"$$><{e}" for e in extras]
                             + [".echo R53W1_VERIFY_LOADED", "bl", ".echo R53W1_VERIFY_END", "q"]) + "\n",
                   encoding="ascii")
    cmd = [CDB, "-cf", drv.as_posix(), (stage / "retail.exe").as_posix()]
    res = subprocess.run(cmd, cwd=stage, capture_output=True, timeout=timeout)
    text = res.stdout.decode("utf-8", errors="replace")
    (outdir / f"{name}.verify.log").write_text(text, encoding="utf-8")

    ids = {int(r["bp_id"]) for r in manifest if r["bp_id"].isdigit() and r["role"] != "native"}
    lines = text.splitlines()
    listed = {int(m.group(1)) for ln in lines if (m := BL.match(ln))}
    watch = {4990, 4991, 4992}
    errors = [ln.strip() for ln in lines if ERR.search(ln) and "timestamp" not in ln and "R25W" not in ln
              and "R53W1" not in ln and "$$><" not in ln and ".echo" not in ln]
    not_armed = [ln.strip() for ln in lines if ln.startswith("R25W_NOT_ARMED")]
    # not-armed byte guards drop their bp, so subtract their IDs from the expectation by manifest order is not
    # possible; instead report listed-vs-manifest and let the NOT_ARMED count explain the gap.
    markers = {k: any(k in ln and not ln.lstrip().startswith("0:") for ln in lines)
               for k in ("R25W_WITNESS_ARMED", "R53W1_PROFILE_ARMED", "R53W1_VERIFY_LOADED", "R53W1_VERIFY_END")}
    if name == "menu":
        for marker in ("R51_PAD_ENGINE_ARMED", "R52U6_ARMED", "SCALEFORM_STORE_LOAD_ARMED",
                       "R51_S6_SPAN_WITNESS_ARMED", "R50_R4_AUDIO_ARMED"):
            markers[marker] = any(ln.strip() == marker for ln in lines)
    missing = sorted(ids - listed)
    surprise = sorted(i for i in listed - ids if i not in watch and not (4000 <= i < 4200) and i > 99
                      and i not in (5101, 5102, 5103, 5104, 5105, 9510) and not (5170 <= i <= 5179))
    return {"profile": name, "rc": res.returncode, "markers": markers, "manifest_ids": len(ids),
            "listed": len(listed), "missing_ids": len(missing), "missing_first": missing[:6],
            "not_armed": len(not_armed), "not_armed_lines": not_armed, "errors": errors[:8],
            "surprise_ids": surprise[:6], "log_bytes": len(text)}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--stage", type=Path, required=True)
    ap.add_argument("--profiles", type=Path, required=True)
    ap.add_argument("--only", default="")
    ap.add_argument("--timeout", type=int, default=600)
    ap.add_argument("--no-dry", action="store_true", help="skip the command-string dry run")
    ap.add_argument("--report", type=Path)
    args = ap.parse_args()
    names = [n for n in (args.profiles / "profiles.txt").read_text().split() if n]
    if args.only:
        requested = set(args.only.split(","))
        if missing := requested - set(names):
            ap.error("requested profiles missing: " + ", ".join(sorted(missing)))
        names = [n for n in names if n in requested]
    if not names:
        ap.error("no profiles selected")
    extras = [e for e in (args.profiles / "extras.txt").read_text().split() if e]
    bad = 0
    rows = []
    for name in names:
        r = verify(args.stage, args.profiles, name, extras, args.timeout)
        ok = not r["rc"] and all(r["markers"].values()) and not r["errors"] and not r["surprise_ids"]
        # A byte-guard miss legitimately removes a bp; everything else must be present.
        ok = ok and r["missing_ids"] <= r["not_armed"]
        if name == "menu":
            ok = ok and not r["missing_ids"] and not r["not_armed"]
        print(f"{r['profile']}: {'OK' if ok else 'FAIL'} markers={r['markers']} listed={r['listed']}/"
              f"{r['manifest_ids']} missing={r['missing_ids']} not_armed={r['not_armed']} errors={len(r['errors'])}")
        for ln in r["errors"]:
            print("   ERR", ln[:200])
        for ln in r["not_armed_lines"][:20]:
            print("   NOT_ARMED", ln[:200])
        if not args.no_dry:
            n, ended, findings = dry_run(args.stage, args.profiles, name, args.timeout)
            print(f"   dry-run: {n} command strings, finished={ended}, findings={len(findings)}")
            for bid, ln in findings[:15]:
                print(f"   DRY {bid}: {ln}")
            ok = ok and ended and not findings
            r["dry_findings"] = len(findings)
        bad += 0 if ok else 1
        rows.append([r["profile"], "OK" if ok else "FAIL", r["listed"], r["manifest_ids"], r["missing_ids"],
                     r["not_armed"], len(r["errors"])])
    if args.report:
        with args.report.open("w", encoding="utf-8", newline="") as fh:
            w = csv.writer(fh, delimiter="\t", lineterminator="\n")
            w.writerow(["profile", "result", "listed", "manifest_ids", "missing", "not_armed", "errors"])
            w.writerows(rows)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
