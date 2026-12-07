#!/usr/bin/env python3
"""r53 w1: build the smallest set of non-colliding witness profiles for ONE reading pass on an exact staged PE.

Why: the broad r25 generator is at capacity (763 of 799 breakpoint IDs, no pseudo-register left) and r51-s3/s11/s12 and
the r36-c2 profile collide with it (same IDs, same registers, same addresses). cdb keeps ONE plain breakpoint per
address (`bp` at an occupied address *redefines* it; verified against the integrated stage), so two probes on one PE
address can never share a boot. This tool gathers every probe source, drops exact duplicates, and places each probe
into the first profile where it fits (breakpoint IDs, pseudo-registers, address, reserved addresses). Hot probes (a
`change` detector or a condition evaluated on every call) go to their own `hot` profile.

Sources (all through the unchanged r25 `Emitter`, so the output lines stay `R25W pkg=.. site=.. tag=..`):
  r25 `spec()` (763 bp), r51-s11 specs, r51-s12 exact rows (+ row-252 status), r51-s3, r36-c2 (+ row-252 status),
  r52-u7 scheduler row call, and the new r53-w1 probes (r53_w1_new_probes.py).
Fixed extras loaded in EVERY profile (copied into the output dir, their plain-bp addresses are reserved):
  r50-r4 audio, r51-s6 command span, r52-u6 UI textures + scaleform store load, r51-s10 pad.

Resource model per profile (the generator's, corrected): breakpoint IDs 4200-4989 (4990-4998 reserved for the water
hardware watches), pseudo-registers $t0-$t13 and $t15-$t18 (the title profile uses $t14, the survey $t19; there is no
$t20 and no $uN: `$u0` is a cdb *alias*, so the r51-s11 `$u0-$u4` counters never loaded), 8 packed 8-bit counters per
register.

  py -3.12 -I tools/boot/r53_w1_profiles.py --pe D:/SkylineVice/target/wk-integ-r21/retail.exe \
      --outdir D:/SkylineVice/target/wk-r53-w1/profiles [--native-hot] [--row252-js <ps5-row252-placement-witness.js>]
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import re
import shutil
import sys
from dataclasses import dataclass, field
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "title-startup"))
from installers.symbols import select_cli, sym  # noqa: E402
if __name__ == "__main__":
    select_cli()

import r25_witness_gen as g  # noqa: E402
import r36_c2_witness as c2  # noqa: E402
import r51_s11_probes  # noqa: E402
import r51_s12_witness as s12  # noqa: E402
import r51_s3_witness as s3  # noqa: E402
import r52_u7_witness as u7  # noqa: E402
import r53_w1_new_probes as w1  # noqa: E402
import r56_menu_fragments as menu_fragments  # noqa: E402
import r56_menu_probes as menu  # noqa: E402

SENTINEL = "@@R53COND@@"
ID_FIRST, ID_LAST = 4200, 4989
WATCH_IDS = (4990, 4991, 4992)
REGS = ["t18", "t17", "t16", "t15", "t13", "t12", "t11", "t10", "t9", "t8", "t7", "t6", "t5", "t4", "t3", "t2", "t1", "t0"]
BASE_PLAIN_FILES = [
    Path("D:/SkylineVice/tools/boot/ps5-menu.cdb"),
    Path("D:/SkylineVice/target/ps5-boot-native-startup-regular-companion/ps5-boundary-guards.cdb"),
]
BP_RE = re.compile(r"\bbp\d*\s+(/\d+\s+)?retail\+0x([0-9a-fA-F]+)", re.I)
EXTRAS = [  # name, source, plain-bp file to scan for reserved addresses
    ("r50-r4-audio.cdb", "D:/SkylineVice/target/wk-r50-r4/r50-r4-audio.cdb"),
    ("r51-s6-command-span.cdb", str(HERE.parent / "census/r51-s6-command-span.cdb")),
    ("r52-u6-witness.cdb", "D:/SkylineVice/target/census/r52-u6-witness.cdb"),
    ("ps5-scaleform-store-load.cdb", str(HERE / "ps5-scaleform-store-load.cdb")),
    ("r51-s10-pad-engine-witness.cdb", str(HERE / "r51-s10-pad-engine-witness.cdb")),
]


@dataclass
class Item:
    src: str
    pkg: str
    site: int
    tag: str
    hot: bool
    fn: object                     # fn(em) -> None
    preamble: tuple = ()
    note: str = ""


class ProfEmitter(g.Emitter):
    def __init__(self, elf, pe, name, outdir):
        super().__init__(elf, pe)
        self.name, self.outdir = name, Path(outdir)
        self.next_id = ID_FIRST
        self.regs = list(REGS)
        self.addrs: set[int] = set()   # PE RVAs of every plain/one-shot bp in this profile
        self.files: dict[str, str] = {}
        self.preamble: list[str] = []

    def bp_id(self):
        n = self.next_id
        self.next_id += 1
        if n > ID_LAST:
            raise OverflowError("breakpoint IDs exhausted")
        return n

    def reg(self, what):
        if not self.regs:
            raise OverflowError(f"no pseudo-register left for {what}")
        return self.regs.pop()

    def emit_bp(self, w, va, tag, fields, budget, cond, ins, role):
        # Check each ordered stage before computing addresses in the next.
        # MASM `and` does not short-circuit; rejected predicates don't spend a hit.
        lead = menu.leading_predicate(tag) if self.name == "menu" else None
        if self.name == "menu" and tag == "sf_batch_precut":
            fields = fields + menu.scope_fields()
        if not lead and not (cond and g.guard_levels([cond])):
            return super().emit_bp(w, va, tag, fields, budget, cond, ins, role)
        start = len(self.lines)
        super().emit_bp(w, va, tag, fields, budget, SENTINEL, ins, role)
        gates = []
        for predicate in (lead, cond):
            if predicate:
                gates.extend(' and '.join(level) for level in g.guard_levels([predicate]))
                gates.append(predicate)
        pre = ''.join(f'.if ({gate}) {{ ' for gate in gates).rstrip()
        for i in range(start, len(self.lines)):
            ln = self.lines[i]
            if f".if ({SENTINEL}) {{" in ln:
                ln = ln.replace(f".if ({SENTINEL}) {{", pre, 1)
                k = ln.rindex('}; gc"')
                self.lines[i] = ln[:k] + '}' * len(gates) + '; gc"' + ln[k + len('}; gc"'):]

    def guarded(self, head, fields):
        cmd = super().guarded(head, fields)
        if self.name == "menu":
            tag = re.search(r'\btag=([^ ]+)', head).group(1)
            if scope := menu.scope_command(tag):
                cmd += "; " + scope
        if head.endswith("tag=water_views_after_derive") or " tag=water_views_after_derive " in head:
            cmd += "; " + self.water_arm()
        return cmd

    def water_arm(self) -> str:
        """Hardware write watches on three CPU views. One quoting level, so the `ba` lines live in their own file."""
        hits = self.reg("water view write counter")
        path = (self.outdir / f"{self.name}-water-arm.cdb").as_posix()
        lines = [f"$$ r53-w1 water view write watches - generated, included by the 0386F249 probe. Counter ${hits}.",
                 f"r @${hits}=0"]
        for slot_id, k in zip(WATCH_IDS, (0, 5, 9)):
            view = f"poi({g.G(w1.view_slot(k))})"
            head = f"pkg=w1 site=0386F249 tag=water_view_cpu_write which=view{k}"
            body = self.printf(head, [g.q("rip", "@rip-retail"), g.q("ret0", "poi(@rsp)-retail"),
                                      g.q("ret1", "poi(@rsp+8)-retail"), g.q("ret2", "poi(@rsp+0x10)-retail")])
            lines.append(f".if ($vvalid({view},4)) {{ ba{slot_id} w4 {view} \"{body}; r @${hits}=@${hits}+1; "
                         f".if (@${hits} >= 6) {{ bc {WATCH_IDS[0]}-{WATCH_IDS[-1]} }}; gc\" }}")
        lines.append(".echo R25W_WATER_WATCH_ARMED")
        self.files[path] = "\n".join(lines) + "\n"
        return f"$$><{path}"


def snapshot(em):
    return (len(em.lines), len(em.manifest), len(em.errors), dict(em.used), em.next_id, list(em.regs), em.slot_reg,
            em.slot_k, dict(em.files), set(em.addrs), list(em.preamble))


def restore(em, s):
    del em.lines[s[0]:]
    del em.manifest[s[1]:]
    del em.errors[s[2]:]
    em.used, em.next_id, em.regs, em.slot_reg, em.slot_k, em.files, em.addrs, em.preamble = (
        s[3], s[4], s[5], s[6], s[7], s[8], s[9], s[10])


def plain_addresses(path: Path, *, include_one_shot=False) -> set[int]:
    if not path.is_file():
        return set()
    text = path.read_text(encoding="utf-8", errors="replace")
    return {int(m.group(2), 16) for m in BP_RE.finditer(text) if include_one_shot or not m.group(1)}


# ------------------------------------------------------------------------------------------------ items
def w_item(src, w, native=None, pe=None):
    hot = w.kind == "change" or w.cond is not None or w.post_cond is not None

    def fn(em, w=w):
        em.add(w)
    return Item(src, w.pkg, w.site, w.tag, hot, fn, note=w.note)


def collect_items(elf, pe, use_native_hot: bool, row252_js: Path | None):
    items: list[Item] = []
    items += [w_item("w1", w) for w in w1.new_specs(g.W, g.q, g.d, g.dump, g.cells, g.G)]
    items += [w_item("s11", w) for w in r51_s11_probes.s11_specs(g.W, g.q, g.d, g.dump, g.cells, g.G)]
    items += [w_item("u7", w) for w in u7.witnesses()]

    # r36 c2: drifted sites are NOT_ARMED rather than relocated (their own rule); row 252 status comes with s12.
    for w in c2.witnesses():
        def fn(em, w=w):
            ins = g.decode(em.elf, w.site)
            status, _ = em.classify(w.site, ins.size)
            if status != "stock" and (w.site not in c2.PATCH_START or status != "patch-start"):
                head = f"pkg=c2 site={w.site:08X} tag={w.tag}"
                em.lines.append(f".echo R25W_NOT_ARMED {head} reason=staged-site-drift")
                em.manifest.append(["c2", f"{w.site:08X}", w.tag, "", "", "", "site", str(w.budget), "inside-patch", "",
                                    ";".join(n for n, _, _ in w.fields), "no input relocation"])
            else:
                em.add(w)
        items.append(Item("c2", "c2", w.site, w.tag, w.cond is not None, fn, note=w.note))

    items += [w_item("s3", w) for w in s3.witnesses(elf)]

    # r25 spec(); optionally the five migrated native-hot sites become manifest rows without a breakpoint.
    for w in g.spec():
        nat = g.native_hot(w, pe) if use_native_hot else None
        if nat is not None:
            fields, budget = nat

            def fn(em, w=w, fields=fields, budget=budget):
                em.manifest.append([w.pkg, f"{w.site:08X}", w.tag, "", "", "", "native", str(budget), "native", "", fields,
                                    w.note])
            items.append(Item("r25", w.pkg, w.site, w.tag, False, fn, note="native-hot"))
        else:
            items.append(w_item("r25", w))

    # r51-s12 exact rows
    for row in s12.load_specs():
        site = int(row["site_elf"], 16)
        extra = "dx @$row252Input()" if row252_js is not None and row["site_elf"] == "0852FEF2" else None

        def fn(em, row=row, extra=extra):
            s12.add_exact(em, row, extra)
        pre = (f".scriptload {row252_js.as_posix()}", "dx @$row252Check()") if extra else ()
        items.append(Item("s12", "s12", site, row["tag"], bool(row["condition"]), fn, preamble=pre,
                          note=row["instruction"]))

    def status_fn(em):
        s12.add_row252_status(em)
    items.append(Item("s12", "s12", 0x0852FEF2, "row252_status_probes", False, status_fn))
    return items


def run_item(em: ProfEmitter, it: Item, reserved: set[int]):
    """Try to add one item; return None on success or a reason string (state restored)."""
    snap = snapshot(em)
    before_lines = len(em.lines)
    try:
        it.fn(em)
    except (OverflowError, ValueError, SystemExit) as exc:
        restore(em, snap)
        return f"resource:{exc}"
    new_lines = em.lines[before_lines:]
    addrs = set()
    for ln in new_lines:
        for m in BP_RE.finditer(ln):
            addrs.add(int(m.group(2), 16))
    if len(em.errors) > snap[2]:
        reason = "error:" + "; ".join(em.errors[snap[2]:])
        restore(em, snap)
        return reason
    if any(r[8].startswith("shared-address") for r in em.manifest[snap[1]:]) or (addrs & em.addrs):
        restore(em, snap)
        return "collision"
    if addrs & reserved:
        restore(em, snap)
        return "reserved"
    em.addrs |= addrs
    if it.preamble:
        for ln in it.preamble:
            if ln not in em.preamble:
                em.preamble.append(ln)
    return None


def write_profile(em: ProfEmitter, outdir: Path, specs_count: int):
    bps = sum(1 for r in em.manifest if r[8] in ("unchecked", "stock", "patch-start", "patch-start-of-site") and r[5])
    header = [
        f"$$ r53 w1 witness profile '{em.name}' (generated by tools/boot/r53_w1_profiles.py, do not edit by hand).",
        "$$ Diagnostic only. Sites are ELF VA + 0x10000 (retail+RVA); each is armed only if the staged PE holds the",
        "$$ bytes seen at generation. Output lines: R25W pkg=.. site=<ELF VA> tag=.. tid=.. k=v (r25_witness_parse.py).",
        f"$$ BP IDs {ID_FIRST}-{ID_LAST} (watch ids {WATCH_IDS[0]}-{WATCH_IDS[-1]}), counters t0-t13 and t15-t18. Not combinable with",
        "$$ r25-witness.cdb, r51-s11-witness.cdb or the r36 c2 / r51 s3 / r52 u7 generated profiles.",
        f"$$ {specs_count} probes placed, {bps} breakpoints.", ""]
    body = header + list(em.preamble) + em.lines + ["", ".echo R25W_WITNESS_ARMED",
                                                     f".echo R53W1_PROFILE_ARMED name={em.name} bps={bps}"]
    body = [ln.replace(";", ",") if ln.lstrip().startswith("$$") else ln for ln in body]
    (outdir / f"{em.name}.cdb").write_text("\n".join(body) + "\n", encoding="ascii")
    cols = ["pkg", "site_elf", "tag", "bp_elf", "bp_rva", "bp_id", "role", "budget", "generation_status", "counter",
            "fields", "note"]
    (outdir / f"{em.name}.manifest.tsv").write_text(
        "\n".join("\t".join(r) for r in [cols] + em.manifest) + "\n", encoding="utf-8")
    for path, text in em.files.items():
        Path(path).write_text(text, encoding="ascii")
    return bps


def write_menu(elf, pe, args, outdir, reserved, extras_out):
    specs = w1.new_specs(g.W, g.q, g.d, g.dump, g.cells, g.G)
    specs += r51_s11_probes.s11_specs(g.W, g.q, g.d, g.dump, g.cells, g.G)
    base = list(menu.probes(specs))
    more, ledger = menu_fragments.read_fragments(args.menu_fragment, base, sym)
    em = ProfEmitter(elf, pe, "menu", outdir)
    for reg in menu.SCOPE_REGS:
        em.regs.remove(reg)
        em.preamble.append(f'r @${reg}=0')
    for w in [*base, *more]:
        key = f"{w.pkg}/{w.site:08X}/{w.tag}"
        ins = g.decode(elf, w.site)
        if ins is None:
            raise ValueError(f"{key}: no stock instruction")
        status, _ = em.classify(w.site, ins.size)
        # Only the existing group-return observation JMP has a documented replay
        # of this precise input. Never relocate a requested menu read by heuristic.
        if status != "stock" and (w.tag, w.site, status) != (
            "startup_group_main_return", 0x0449C70B, "patch-start"
        ):
            raise ValueError(f"{key}: {status}; owner must reconcile exact staged instruction")
        reason = run_item(em, w_item(w.pkg, w), reserved)
        if reason:
            raise ValueError(f"{key}: {reason}; use explicit reuse or reconcile with the existing address owner")
    before = len(em.manifest)
    s12.add_row252_status(em)
    seen = {va + g.PE_DELTA for va in em.used} | reserved
    for row in em.manifest[before:]:
        if not row[4]:
            raise ValueError(f"{row[2]}: required linked row-252 owner signature not found")
        rva = int(row[4], 16)
        if rva in seen:
            raise ValueError(f"{row[2]}: linked row-252 owner-return collision at RVA {rva:08X}")
        seen.add(rva)
    n = write_profile(em, outdir, len(base) + len(more) + len(em.manifest) - before)
    with (outdir / "menu.sources.tsv").open("w", encoding="utf-8", newline="") as fh:
        writer = csv.writer(fh, delimiter="\t", lineterminator="\n")
        writer.writerow(["owner", "fragment", "evidence", "mode", "read", "note"])
        writer.writerows(ledger)
    (outdir / "menu.pe.sha256").write_text(hashlib.sha256(pe.b).hexdigest() + "\n", encoding="ascii")
    (outdir / "extras.txt").write_text("\n".join(extras_out) + "\n", encoding="ascii")
    (outdir / "profiles.txt").write_text("menu\n", encoding="ascii")
    print(f"profile menu: {n} breakpoints; reviewed sibling dispositions in menu.sources.tsv")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--elf", type=Path, default=Path("D:/SkylineVice/_decomp/ps5-retail/eboot.elf"))
    ap.add_argument("--pe", type=Path, required=True, help="the exact staged retail.exe that will boot")
    ap.add_argument("--symbols", type=Path, help="resolved ELF symbols (default: retail 1.0 carrier)")
    ap.add_argument("--symbols-dir", type=Path, help="search this directory for <eboot SHA-256>.tsv")
    ap.add_argument("--outdir", type=Path, required=True)
    ap.add_argument("--native-hot", action="store_true", help="migrated owners print the 5 r25 hot sites natively")
    ap.add_argument("--row252-js", type=Path, help="row-252 decoder script (debugger-safe path, no spaces)")
    ap.add_argument("--max-profiles", type=int, default=12)
    ap.add_argument("--menu", action="store_true", help="compose only the named menu profile")
    ap.add_argument("--menu-fragment", action="append", type=Path, default=[], help="reviewed owner JSON (repeat)")
    args = ap.parse_args()
    if args.menu and not args.menu_fragment:
        args.menu_fragment = sorted(HERE.glob("r56-menu-*.json"))
    outdir = args.outdir.resolve()
    outdir.mkdir(parents=True, exist_ok=True)
    row252_js = None
    if args.menu_fragment and not args.menu:
        ap.error("--menu-fragment requires --menu")
    if args.menu and any(ch.isspace() or ch in ';"' for ch in outdir.as_posix()):
        ap.error("menu profile directory must be debugger-safe (no spaces, quotes or semicolons)")
    if args.row252_js and not args.menu:
        row252_js = outdir / args.row252_js.name
        shutil.copyfile(args.row252_js, row252_js)
        if any(ch.isspace() or ch in ';"' for ch in row252_js.as_posix()):
            ap.error("row252 decoder needs a debugger-safe path with no spaces")

    elf, pe = g.Elf(args.elf), g.Pe(args.pe)
    # extras + reserved addresses
    reserved: set[int] = set()
    for f in BASE_PLAIN_FILES:
        if args.menu and not f.is_file():
            ap.error(f"active base profile missing: {f}")
        reserved |= plain_addresses(f, include_one_shot=args.menu)
    extras_out = []
    for name, src in EXTRAS:
        sp = Path(src)
        if not sp.is_file():
            ap.error(f"extra profile missing: {src}")
        dst = outdir / name
        shutil.copyfile(sp, dst)
        extras_out.append(dst.as_posix())
        reserved |= plain_addresses(dst, include_one_shot=args.menu)

    if args.menu:
        try:
            return write_menu(elf, pe, args, outdir, reserved, extras_out)
        except ValueError as exc:
            ap.error(str(exc))

    items = collect_items(elf, pe, args.native_hot, row252_js)
    # exact duplicates (same pkg/site/tag) are dropped, first source wins
    seen, uniq, dup = set(), [], []
    for it in items:
        key = (it.pkg, f"{it.site:08X}", it.tag)
        if key in seen:
            dup.append(it)
            continue
        seen.add(key)
        uniq.append(it)

    profiles: dict[str, list[ProfEmitter]] = {"hot": [], "cold": []}
    plan, unplaced = [], []

    def new_profile(kind):
        n = len(profiles[kind]) + 1
        name = "hot" if kind == "hot" else f"cold{n}"
        if kind == "hot" and n > 1:
            name = f"hot{n}"
        if sum(len(v) for v in profiles.values()) >= args.max_profiles:
            raise SystemExit("profile cap reached")
        em = ProfEmitter(elf, pe, name, outdir)
        profiles[kind].append(em)
        return em

    counts: dict[str, int] = {}
    for it in uniq:
        kind = "hot" if it.hot else "cold"
        if not profiles[kind]:
            new_profile(kind)
        placed, reason = None, ""
        for em in profiles[kind]:
            r = run_item(em, it, reserved)
            if r is None:
                placed = em
                break
            reason = r
            if r.startswith(("error:", "reserved")):
                break
        if placed is None and kind == "hot" and not reason.startswith(("error:", "reserved")):
            # A second hot profile would cost the parent a whole extra boot: a colliding hot probe may ride in the last
            # cold profile instead (its condition then runs on every call of that site in that one boot).
            for em in reversed(profiles["cold"]):
                if run_item(em, it, reserved) is None:
                    placed = em
                    break
        if placed is None and not reason.startswith(("error:", "reserved")):
            try:
                em = new_profile(kind)
            except SystemExit:
                em = None
            if em is not None:
                r = run_item(em, it, reserved)
                if r is None:
                    placed = em
                else:
                    reason = r
        if placed is None:
            unplaced.append((it, reason))
            continue
        counts[placed.name] = counts.get(placed.name, 0) + 1
        plan.append((it, placed.name))

    # drop empty profiles, write files
    summary = []
    for kind in ("cold", "hot"):
        for em in profiles[kind]:
            if not em.manifest and not em.lines:
                continue
            bps = write_profile(em, outdir, counts.get(em.name, 0))
            summary.append((em.name, counts.get(em.name, 0), bps, len(REGS) - len(em.regs), em.next_id - ID_FIRST))
    with (outdir / "plan.tsv").open("w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh, delimiter="\t", lineterminator="\n")
        w.writerow(["pkg", "site_elf", "tag", "source", "profile", "hot", "note"])
        for it, name in plan:
            w.writerow([it.pkg, f"{it.site:08X}", it.tag, it.src, name, int(it.hot), it.note[:200].replace("\t", " ")])
    with (outdir / "unplaced.tsv").open("w", encoding="utf-8", newline="") as fh:
        w = csv.writer(fh, delimiter="\t", lineterminator="\n")
        w.writerow(["pkg", "site_elf", "tag", "source", "reason"])
        for it, reason in unplaced:
            w.writerow([it.pkg, f"{it.site:08X}", it.tag, it.src, reason[:400]])
        for it in dup:
            w.writerow([it.pkg, f"{it.site:08X}", it.tag, it.src, "duplicate of an earlier source"])
    (outdir / "profiles.txt").write_text(
        "\n".join(p for p in [f"{n}" for n, *_ in summary]) + "\n", encoding="ascii")
    (outdir / "extras.txt").write_text("\n".join(extras_out) + "\n", encoding="ascii")
    print(f"items {len(items)} unique {len(uniq)} duplicates {len(dup)} placed {len(plan)} unplaced {len(unplaced)}")
    for name, n, bps, regs, ids in summary:
        print(f"  profile {name}: {n} probes, {bps} breakpoints, {regs} counter regs, {ids} ids")
    kinds: dict[str, int] = {}
    for _, reason in unplaced:
        kinds[reason.split(":")[0]] = kinds.get(reason.split(":")[0], 0) + 1
    print(f"  unplaced by reason: {kinds}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
