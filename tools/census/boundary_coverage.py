"""Which game-core -> renderer boundary edges are still uncovered in the staged PE.

Static map, not a boot: joins docs/engine/renderer-boundary/boundary_edges.tsv (5,116 call sites
from game-side code into renderer entry points) with the byte diff of the staged PE against the
converted stock PE. An edge is covered when
  * its call site branches into mapped .svtext, or
  * a reviewed caller block routes the operation through its native owner, or
  * a reviewed whole-body callee entry cut is installed, or
  * a reviewed whole-body caller entry cut is installed, or
  * a reviewed covered.tsv rule proves every named inside-cut is installed, or
  * a reviewed stock-ok/stock-guard rule allows stock CPU work.
Rules with missing arm cuts or guard evidence remain UNCOVERED. This is a context-isolation
census, not proof of successful rendering or lifetime replay. Indirect sites remain unresolved in the separate root walk.

  py -3.12 tools/census/boundary_coverage.py [baseline.exe] [staged.exe] > target/census/boundary-uncovered.tsv
"""
import csv
import os
import json
import hashlib
import re
import struct
import sys
import tempfile
from dataclasses import dataclass
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SHIFT = 0x10000

# Reviewed S1 release family: callee -> (cut VA, exact stock window, CPU rejoin VA, anchor).
# docs/engine/boundary-coverage/chunks/lifecycle-{bufferroot,texbacking,other}.md
# Never infer safe storage ownership or successful stock teardown from this classification.
CONSOLE_STORAGE_CUTS = {
    0x002F0BE0: (0x002F0C1C, "4889f0482b056ae10c0e", 0x002F0C4E, "4889dfe8da190000"),
    0x0330C590: (0x0330C5BA, "4889f0482b05cc270b0b", 0x0330C5EE, "4883c4085b5de93760fefc"),
    0x00C95770: (0x00C957FA, "4889f0482b058c95720d", 0x00C9582C, "4889dfe8fccd65ff"),
    0x00C87990: (0x00C87A17, "4889f0482b056f73730d", 0x00C87A49, "488b03488d0d3daa66ff"),
    0x002F20C0: (0x002F2164, "4889f0482b0522cc0c0e", 0x002F2196, "4889dfe892040000"),
}


def sections(d):
    pe = struct.unpack_from("<I", d, 0x3C)[0]
    n = struct.unpack_from("<H", d, pe + 6)[0]
    o0 = pe + 24 + struct.unpack_from("<H", d, pe + 20)[0]
    out = []
    for i in range(n):
        o = o0 + i * 40
        vs, va, rs, ro = struct.unpack_from("<IIII", d, o + 8)
        out.append((d[o:o + 8].rstrip(b"\0"), va, max(vs, rs), ro, rs))
    return out


def reader(d):
    secs = sections(d)

    def read(rva, n):
        for _, va, _, ro, rs in secs:
            if va <= rva < va + rs and rva + n <= va + rs:
                o = ro + rva - va
                return d[o:o + n]
        return b""
    return read


def svtext_jump(site, stock, rb, rs, section_at):
    at = site + SHIFT
    jump = rs(at, len(stock))
    if rb(at, len(stock)) != stock or jump[:1] != b"\xe9" or jump[5:] != b"\x90" * (len(stock) - 5):
        return False
    if len(jump) != len(stock):
        return False
    target = at + 5 + struct.unpack_from("<i", jump, 1)[0]
    return section_at(target) == b".svtext" and bool(rs(target, 1))


def inside_console_storage_cut(callee, rb, rs, section_at):
    if callee not in CONSOLE_STORAGE_CUTS:
        return False
    if callee == 0x002F0BE0:
        # The grid observer replays the destructor. Check its actual entry
        # window and the shared backing retirement at the CPU rejoin as well.
        if not (svtext_jump(callee, bytes.fromhex("554889e541574156"), rb, rs, section_at)
                and svtext_jump(0x002F2630, bytes.fromhex("554889e54157"), rb, rs, section_at)):
            return False
    site, stock, rejoin, anchor = CONSOLE_STORAGE_CUTS[callee]
    anchor = bytes.fromhex(anchor)
    return (rb(rejoin + SHIFT, len(anchor)) == rs(rejoin + SHIFT, len(anchor)) == anchor
            and svtext_jump(site, bytes.fromhex(stock), rb, rs, section_at))


@dataclass(frozen=True)
class CoverageRule:
    classification: str
    reason: str
    evidence_site: str
    patched_sites: tuple[int, ...]
    stock_spans: tuple[tuple[int, bytes], ...]
    stock_hashes: tuple[tuple[int, int, str], ...] = ()


def load_rules(path):
    """Explicit reviewed evidence, never addresses scraped from narrative prose.

    covered-inside requires ALL named console arms to be installed E9 cuts.
    stock-guard requires exact guard spans (VA:hex, separated by semicolons)
    unchanged in both images. pending rows deliberately grant no coverage.
    """
    rules = {}
    with path.open(encoding="utf-8", newline="") as source:
        for line, row in enumerate(csv.DictReader(source, delimiter="\t"), 2):
            def address(value):
                if not re.fullmatch(r"[0-9A-Fa-f]{8}", value):
                    raise ValueError(f"{path}:{line}: invalid ELF VA {value!r}")
                return int(value, 16)

            callee = address(row["callee"])
            if callee in rules:
                raise ValueError(f"{path}:{line}: duplicate callee")
            classification = row["class"]
            if classification not in {"covered-inside", "stock-ok", "stock-guard", "pending"}:
                raise ValueError(f"{path}:{line}: unknown class {classification!r}")
            sites = tuple(address(s) for s in row["patched_sites"].split(";") if s)
            spans = []
            hashes = []
            for span in filter(None, row["stock_spans"].split(";")):
                site, expected = span.split(":", 1)
                if expected.startswith("sha256:"):
                    match = re.fullmatch(r"sha256:([1-9][0-9]{0,6}):([0-9a-f]{64})", expected)
                    if not match or int(match[1]) > 1048576:
                        raise ValueError(f"{path}:{line}: invalid stock hash span")
                    hashes.append((address(site), int(match[1]), match[2]))
                    continue
                if not re.fullmatch(r"(?:[0-9A-Fa-f]{2})+", expected):
                    raise ValueError(f"{path}:{line}: invalid stock bytes")
                spans.append((address(site), bytes.fromhex(expected)))
            if not row["reason"].strip() or not row["evidence_site"].strip():
                raise ValueError(f"{path}:{line}: missing reason/evidence")
            if classification == "covered-inside" and not sites:
                raise ValueError(f"{path}:{line}: inside-cut has no console arms")
            if classification == "stock-guard" and not spans:
                raise ValueError(f"{path}:{line}: guarded stock needs exact guard spans")
            rules[callee] = CoverageRule(classification, row["reason"], row["evidence_site"],
                                         sites, tuple(spans), tuple(hashes))
    return rules


def rule_status(rule, rb, rs):
    """Coverage is context isolation, not successful rendering/lifetime replay."""
    if rule.classification == "pending":
        return None
    for site in rule.patched_sites:
        original, staged = rb(site + SHIFT, 5), rs(site + SHIFT, 5)
        # Only reviewed console-arm sites may appear here. Never count an existing
        # converter E9 shim (even retargeted) or a staged trap as an inside-cut.
        if (len(original) != 5 or len(staged) != 5 or original == staged
                or original[0] == 0xE9 or staged[0] != 0xE9):
            return None
    if 0x01BC7EFE in rule.patched_sites:
        # Selector 14 must restore the displaced subtraction on replay, rejoin
        # at the ID test on native storage, and stop on unsupported storage.
        branch = 0x01BC7EFE + SHIFT
        if (rb(branch, 10) != bytes.fromhex("4889f0482b05886e7f0c")
                or rs(branch, 10) != bytes.fromhex("e9cea2510e9090909090")
                or hashlib.sha256(rs(0x100F21D1, 810)).hexdigest() !=
                "8698e5904754041f97380c80adb6d4f86383859f7331da11be08e0d031c4d2ea"):
            return None
    # Pin complete reviewed bodies without copying executable code into the map.
    for site, size, digest in rule.stock_hashes:
        original = rb(site + SHIFT, size)
        if (len(original) != size or original != rs(site + SHIFT, size)
                or hashlib.sha256(original).hexdigest() != digest):
            return None
    for site, expected in rule.stock_spans:
        if rb(site + SHIFT, len(expected)) != expected or rs(site + SHIFT, len(expected)) != expected:
            return None
    return {"covered-inside": "callee-covered-inside", "stock-ok": "callee-stock-ok",
            "stock-guard": "callee-stock-guard"}[rule.classification]


@dataclass(frozen=True)
class EntryCut:
    scope: str
    stock_prefix: bytes


def load_entry_cuts(path):
    """Unknown entries fail closed. E9 alone proves no stock-body exclusion."""
    cuts = {}
    with path.open(encoding="utf-8", newline="") as source:
        for line, row in enumerate(csv.DictReader(source, delimiter="\t"), 2):
            if not re.fullmatch(r"[0-9A-Fa-f]{8}", row["entry"]):
                raise ValueError(f"{path}:{line}: invalid entry")
            entry = int(row["entry"], 16)
            if entry in cuts or row["scope"] not in {"whole", "partial", "observer"}:
                raise ValueError(f"{path}:{line}: duplicate entry or invalid scope")
            prefix = row["stock_prefix"]
            if not re.fullmatch(r"(?:[0-9A-Fa-f]{2}){5,}", prefix):
                raise ValueError(f"{path}:{line}: missing exact stock prefix")
            if not row["reason"].strip() or not row["evidence"].strip():
                raise ValueError(f"{path}:{line}: missing reason/evidence")
            cuts[entry] = EntryCut(row["scope"], bytes.fromhex(prefix))
    return cuts


def resource_access_chain(entry_rva, rs):
    """The state-block observer alone can still replay the unsafe stock body."""
    def destination(at):
        op = rs(at, 5)
        if len(op) != 5 or op[0] != 0xE9:
            return None
        return at + 5 + struct.unpack_from("<i", op, 1)[0]

    block = destination(entry_rva)
    if block is None:
        return False
    # Saved argument registers, image in r9, IAT call, handled return or
    # restored registers and a tail jump. Only the IAT displacement varies.
    head = bytes.fromhex("57565251415041514883ec084c8d0d")
    tail = bytes.fromhex("4883c4084885d20f84050000004883c430c341594158595a5e5f")
    if (rs(block, 15) != head or rs(block + 15, 4) != struct.pack("<I", (-block - 19) & 0xFFFFFFFF)
            or rs(block + 19, 2) != b"\xff\x15" or rs(block + 25, len(tail)) != tail):
        return False
    access = destination(block + 25 + len(tail))
    if access is None:
        return False
    # S1 emit() loads the image into rdi and returns or traps on native error.
    start = b"\x48\x8d\x3d" + struct.pack("<I", (-access - 7) & 0xFFFFFFFF)
    return (rs(access, 13) == start + bytes.fromhex("4883ec08ff15")
            and rs(access + 17, 11) == bytes.fromhex("4883c40885c07501c30f0b"))


def row22_textures_installed(site, jump, rb, rs):
    """Check both callers and require a successful native publication before return."""
    for caller, raw in ((0x02349709, "e812000000"), (0x02349ED2, "e849f8ffff")):
        if not rb(caller + SHIFT, 5) == rs(caller + SHIFT, 5) == bytes.fromhex(raw):
            return False
    start = site + 5 + struct.unpack_from("<i", jump, 1)[0]
    iat = 0x0FF03E78
    name = b"skylinevice_bind_row22_textures\0"
    hint = int.from_bytes(rs(iat, 8), "little")
    if not 0 < hint < 0x80000000 or rs(hint + 2, len(name)) != name:
        return False
    expected = (bytes.fromhex("488d3d") + struct.pack("<i", -(start + 7))
                + bytes.fromhex("4883ec08ff15") + struct.pack("<i", iat - start - 17)
                + bytes.fromhex("4883c40883f80174020f0bc3"))
    return start > 0 and rs(start, len(expected)) == expected


def weathering_tile_access_installed(site, jump, rb, rs):
    """Both callers discard RAX. Only status 1 may return to the title."""
    weak = 0x0A3E9CC0 + SHIFT
    if rb(weak, 8) != bytes(8) or rs(weak, 8) != bytes(8):
        return False
    start = site + 5 + struct.unpack_from("<i", jump, 1)[0]
    # Reviewed classifier IAT on this build. The paired test resolves the name.
    iat = 0x0FF03658
    rel = lambda n: struct.pack("<I", n & 0xFFFFFFFF)
    expected = (bytes.fromhex("488d3d") + rel(-start - 7)
                + bytes.fromhex("488d35") + rel(site - start - 14)
                + bytes.fromhex("31d24883ec08ff15") + rel(iat - start - 26)
                + bytes.fromhex("4883c40883f80174020f0bc3"))
    return start > 0 and rs(start, len(expected)) == expected


def whole_entry_installed(entry, cuts, rb, rs):
    cut = cuts.get(entry)
    if cut is None or cut.scope != "whole":
        return False
    n = len(cut.stock_prefix)
    original, staged = rb(entry + SHIFT, n), rs(entry + SHIFT, n)
    return (original == cut.stock_prefix and len(staged) == n and staged != original
            and original[0] != 0xE9 and staged[0] == 0xE9
            and (entry != 0x02349720 or row22_textures_installed(entry + SHIFT, staged, rb, rs))
            and (entry != 0x062FDC60 or weathering_tile_access_installed(entry + SHIFT, staged, rb, rs))
            and (entry != 0x0023F890 or resource_access_chain(entry + SHIFT, rs)))


def enforce_native_prerequisites(coverage, cuts, rb, rs):
    """Withdraw stock rule credit when a retained call can still reach console code."""
    for producers, dependencies in (
        # The state-block observer can replay stock without the S1 bridge.
        ((0x013444E0, 0x00219B00, 0x0131FD30), (0x0023F890,)),
        # Camera selection keeps the binding update at 001379DD and cache
        # touch at 00139084. Both callees must have native whole-entry cuts.
        ((0x00136AE0,), (0x0196D630, 0x040A7040)),
    ):
        active = [producer for producer in producers if coverage.get(producer)]
        if active and not all(whole_entry_installed(entry, cuts, rb, rs) for entry in dependencies):
            for producer in active:
                coverage[producer] = None


def validate_edges(edges, rb):
    seen = set()
    for e in edges:
        site, callee = (int(e[k], 16) for k in ("call_site", "callee"))
        op = {"call": b"\xe8", "jmp": b"\xe9"}.get(e["kind"])
        code = rb(site + SHIFT, 5)
        if (site in seen or len(code) != 5 or code[:1] != op
                or site + 5 + struct.unpack_from("<i", code, 1)[0] != callee):
            raise ValueError(f"duplicate or stale boundary site {site:08X}")
        seen.add(site)


def edge_status(caller, site, callee, rb, rs, cuts, coverage, section_at=None):
    # Dispatcher interception alone says nothing about an individual producer.
    if whole_entry_installed(caller, cuts, rb, rs):
        return "caller-entry-cut"
    # Entry observers/partial cuts cannot masquerade as site arms either.
    a, b = rb(site + SHIFT, 5), rs(site + SHIFT, 5)
    if site not in {caller, callee} and len(a) == len(b) == 5 and a != b:
        if b[0] in (0xE8, 0xE9) and section_at:
            target = site + SHIFT + 5 + struct.unpack_from("<i", b, 1)[0]
            if section_at(target) == b".svtext" and rs(target, 1):
                return "site-arm"
        return "UNCOVERED"
    if whole_entry_installed(callee, cuts, rb, rs):
        return "callee-entry-cut"
    return coverage.get(callee) or "UNCOVERED"


BRANCH_LENGTH = {"call": 5, "jmp": 5, "jmp_short": 2, "jcc_short": 2,
                 "loop": 2, "jrcxz": 2, "jcc_near": 6}
BRANCH_KIND = {0xe8: "call", 0xe9: "jmp", 0xeb: "jmp_short", 0x0f: "jcc_near",
               0xe0: "loop", 0xe1: "loop", 0xe2: "loop", 0xe3: "jrcxz",
               **dict.fromkeys(range(0x70, 0x80), "jcc_short")}


def candidate_sites(code, start, targets):
    """Scan every possible rel8/rel32 start, including data and instruction interiors."""
    # Match only the first byte to preserve overlaps, even in a displacement.
    for match in re.finditer(rb"[\x0f\x70-\x7f\xe0-\xe3\xe8\xe9\xeb]", code):
        offset = match.start()
        kind = BRANCH_KIND[code[offset]]
        size = BRANCH_LENGTH[kind]
        end = offset + size
        if end > len(code):
            continue  # A shorter branch may still fit inside this suffix.
        if size == 6 and not 0x80 <= code[offset + 1] <= 0x8f:
            continue
        site = start + offset
        delta = (struct.unpack_from("<b", code, end - 1)[0] if size == 2
                 else struct.unpack_from("<i", code, end - 4)[0])
        target = start + end + delta
        if target in targets:
            yield site, target, kind


def address_candidates(data, start, targets, preferred, executable):
    """Unverified address materialization. A pointer need not ever be called."""
    if executable:
        for m in re.finditer(rb"(?=[\x48-\x4f]\x8d[\x05\x0d\x15\x1d\x25\x2d\x35\x3d]....)", data, re.S):
            pos = m.start()
            target = start + pos + 7 + struct.unpack_from("<i", data, pos + 3)[0]
            if target in targets:
                yield pos, target, "rip_lea", 7
    # Look for both pre-relocation ELF values and preferred PE pointers.
    # Do not assume a dynamic base, promote hits or reject overlapping interpretations.
    for pos in range((-start) % 8, len(data)-7, 8):
        value = struct.unpack_from("<Q", data, pos)[0]
        if value in targets:
            yield pos, value, "elf_word", 8
        target = value - preferred - SHIFT
        if target in targets:
            yield pos, target, "preferred_pointer", 8


def addresses(base, targets, rs, output):
    pe = struct.unpack_from("<I", base, 0x3C)[0]
    if struct.unpack_from("<H", base, pe + 24)[0] != 0x20B:
        raise ValueError("expected PE32+")
    preferred = struct.unpack_from("<Q", base, pe + 48)[0]
    counts = defaultdict(int)
    reached = set()
    with output.open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow(["section","site","target","kind","staged_changed","status"])
        for section, va, _, raw, size in sections(base):
            if not section.startswith(b".elf") or not size:
                continue
            data = memoryview(base)[raw:raw+size]
            for pos, target, kind, n in address_candidates(data, va-SHIFT, targets, preferred, section == b".elf0"):
                staged = rs(va+pos, n)
                if len(staged) != n:
                    raise ValueError(f"unreadable staged address reference at {va+pos:#x}")
                writer.writerow([section.decode(),f"{va+pos-SHIFT:08X}",f"{target:08X}",kind,
                                 int(staged != data[pos:pos+n]),"candidate"])
                counts[kind] += 1
                reached.add(target)
    return dict(address_candidates=dict(counts), referenced_targets=len(reached))


def frontier(base, edges, rs, output, address_output=None, extra_targets=()):
    path = ROOT / "docs/engine/renderer-boundary/boundary.tsv"
    with path.open(encoding="utf-8", newline="") as src:
        targets = {int(row["va"], 16) for row in csv.DictReader(src, delimiter="\t")
                   if row["side"] in {"RENDERER", "MIXED"}}
    known = {int(row["call_site"], 16): int(row["callee"], 16) for row in edges}
    targets.update(known.values())
    targets.update(extra_targets)
    _, va, _, raw, size = next(s for s in sections(base) if s[0] == b".elf0")
    code = memoryview(base)[raw:raw+size]
    counts = dict.fromkeys(BRANCH_LENGTH, 0)
    with output.open("w", encoding="utf-8", newline="") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow(["site", "target", "kind", "staged_changed", "status"])
        for site, target, kind in candidate_sites(code, va - SHIFT, targets):
            n = BRANCH_LENGTH[kind]
            if site in known and known[site] != target:
                raise ValueError(f"boundary site {site:08X} targets {target:08X}, expected {known[site]:08X}")
            staged = rs(site + SHIFT, n)
            if len(staged) != n:
                raise ValueError(f"unreadable staged branch at {site:08X}, expected {n} bytes")
            if site in known:
                del known[site]
                continue
            offset = site + SHIFT - va
            changed = staged != code[offset:offset+n]
            writer.writerow([f"{site:08X}", f"{target:08X}", kind, int(changed), "candidate"])
            counts[kind] += 1
    if known:
        raise ValueError(f"{len(known)} known sites absent from independent scan")
    extra = addresses(base, targets, rs, address_output) if address_output else {}
    return dict(**extra, targets=len(targets), additional_candidates=sum(counts.values()),
                branch_candidates=counts,
                target_map_sha256=hashlib.sha256(path.read_bytes()).hexdigest())


def walk_root(decoder, start, end, root, roots):
    """Follow both branch arms, ending at sibling entries and unknown jumps.

    Each root owns its own visit set. A callback reached by several producers
    must remain visible for each. Calls keep their return path. Unexpanded
    direct callees are queued as leads, never treated as proven CPU work.
    """
    from iced_x86 import FlowControl as fc
    todo, seen = [root], set()
    while todo:
        ip = todo.pop()
        while ip not in seen:
            seen.add(ip)
            if ip != root and ip in roots:
                yield ip, "sibling", f"{ip:08X}", "-"
                break
            if not start <= ip < end:
                yield ip, "outside", "-", "-"
                break
            decoder.position = ip - start
            decoder.ip = ip
            ins = decoder.decode()
            flow = ins.flow_control
            if ins.is_invalid:
                yield ip, "invalid", "-", "-"
                break
            if flow == fc.RETURN:
                yield ip, "return", "-", str(ins)
                break
            if flow in (fc.INDIRECT_CALL, fc.INDIRECT_BRANCH):
                kind = "indirect_call" if flow == fc.INDIRECT_CALL else "indirect_jump"
                yield ip, kind, "-", str(ins)
                if flow == fc.INDIRECT_BRANCH:
                    break
            elif flow in (fc.CALL, fc.CONDITIONAL_BRANCH, fc.UNCONDITIONAL_BRANCH):
                target = ins.near_branch_target
                if flow == fc.CALL:
                    kind = "root_call" if target in roots else "unexpanded_call"
                elif flow == fc.CONDITIONAL_BRANCH:
                    kind = "conditional"
                    todo.append(target)
                else:
                    kind = "jump"
                    todo.append(target)
                yield ip, kind, f"{target:08X}", str(ins)
                if flow == fc.UNCONDITIONAL_BRANCH:
                    break
            elif flow != fc.NEXT:
                yield ip, "special", "-", str(ins)
                break
            ip = ins.next_ip


def interior_targets(rb, rs, transfers):
    """Flag alternate entries into newly installed rel32 displacements.

    A displacement may itself decode successfully. Do not rely on invalid
    instructions to discover an overwritten secondary entry.
    """
    for root, site, target in transfers:
        for delta in range(1, 5):
            start = target - delta
            staged = rs(start + SHIFT, 5)
            if (len(staged) == 5 and staged[0] in (0xE8, 0xE9)
                    and staged != rb(start + SHIFT, 5)):
                yield root, site, target, start, staged.hex()


def walk_images(base, stage, roots, path):
    from iced_x86 import Decoder
    counts = {}
    transfers = []
    decoded = set()
    with path.open("w", encoding="utf-8", newline="") as out:
        w = csv.writer(out, delimiter="\t", lineterminator="\n")
        w.writerow("image root site kind target instruction".split())
        for label, image in (("stock", base), ("staged", stage)):
            _, va, _, offset, size = next(s for s in sections(image) if s[0] == b".elf0")
            if offset + size > len(image):
                raise ValueError(f"short {label} code section")
            start = va - SHIFT
            decoder = Decoder(64, image[offset:offset+size])
            totals = defaultdict(int)
            for root in sorted(roots):
                for site, kind, target, ins in walk_root(decoder, start, start + size, root, roots):
                    w.writerow([label, f"{root:08X}", f"{site:08X}", kind, target, ins])
                    totals[kind] += 1
                    if label == "staged" and target != "-" and kind != "sibling":
                        transfers.append((root, site, int(target, 16)))
                        decoded.add(site)
            counts[label] = dict(totals)
    with path.with_name("patch_interiors.tsv").open("w", encoding="utf-8", newline="") as out:
        w = csv.writer(out, delimiter="\t", lineterminator="\n")
        w.writerow("root site target possible_patch staged_bytes decoded_patch".split())
        hits = anchored = 0
        for root, site, target, start, data in interior_targets(reader(base), reader(stage), transfers):
            w.writerow([f"{v:08X}" for v in (root, site, target, start)] + [data, int(start in decoded)])
            anchored += start in decoded
            hits += 1
    return dict(roots=len(roots), images=counts, possible_patch_interiors=hits, decoded_patch_interiors=anchored)


def publish_receipt(report, result):
    tables = ["edges.tsv", "frontier.tsv", "addresses.tsv"]
    if "walk" in result:
        tables.extend(["walk.tsv", "patch_interiors.tsv"])
    if "direct_closure" in result.get("walk", {}):
        tables.append("direct_closure.tsv.gz")
    hashes = {name: hashlib.sha256((report / name).read_bytes()).hexdigest()
              for name in tables}
    payload = json.dumps({**result, "report_sha256": hashes}, indent=2) + "\n"
    out = tempfile.NamedTemporaryFile(dir=report, prefix="boundary-", suffix=".tmp", delete=False)
    tmp = Path(out.name)
    try:
        with out:
            out.write(payload.encode("utf-8"))
        tmp.replace(report / "boundary.json")
    finally:
        tmp.unlink(missing_ok=True)


def main():
    report = Path(sys.argv[3]) if len(sys.argv) > 3 else None
    if report:
        report.mkdir(parents=True, exist_ok=True)
        (report / "boundary.json").unlink(missing_ok=True)
    base = Path(sys.argv[1] if len(sys.argv) > 1 else "D:/SkylineVice/target/ps5-boot-current/retail.exe").read_bytes()
    stage = Path(sys.argv[2] if len(sys.argv) > 2 else "D:/SkylineVice/target/stage/retail.exe").read_bytes()
    rb, rs = reader(base), reader(stage)
    base_hash = hashlib.sha256(base).hexdigest()
    stage_hash = hashlib.sha256(stage).hexdigest()
    print(f"baseline_sha256={base_hash}", file=sys.stderr)
    print(f"staged_sha256={stage_hash}", file=sys.stderr)
    stage_sections = sections(stage)

    def section_at(rva):
        return next((name for name, va, size, _, _ in stage_sections if va <= rva < va + size), None)

    cuts = load_entry_cuts(ROOT / "docs/engine/boundary-coverage/entry-cuts.tsv")

    rules = load_rules(ROOT / "docs/engine/boundary-coverage/covered.tsv")
    coverage = {callee: rule_status(rule, rb, rs) for callee, rule in rules.items()}
    enforce_native_prerequisites(coverage, cuts, rb, rs)
    # Release-family rows additionally need the exact stock window, an .svtext detour and an
    # intact CPU rejoin anchor (CONSOLE_STORAGE_CUTS); a covered.tsv rule alone is not enough.
    for callee in CONSOLE_STORAGE_CUTS:
        if coverage.get(callee) and not inside_console_storage_cut(callee, rb, rs, section_at):
            coverage[callee] = None
    if __package__:
        from . import native_rollover, scaleform_materialization
    else:
        import native_rollover, scaleform_materialization
    # The generic entry stays partial. Only the pinned native device excludes
    # the stock span branch. Closed spans have no corresponding native owner.
    if native_rollover.reviewed(base_hash, stage_hash, rb, rs, section_at):
        coverage[0x011F7180] = "callee-covered-inside"
    if not (coverage.get(0x01BC7E10) and coverage.get(0x01BCBCD0)
            and scaleform_materialization.reviewed(base_hash, stage_hash, rb, rs, section_at)):
        coverage[0x01A1AFD0] = None
    for callee, rule in rules.items():
        if coverage[callee] is None:
            print(f"allowlist not satisfied: {callee:08X} ({rule.classification}): {rule.reason}", file=sys.stderr)

    path = ROOT / "docs/engine/renderer-boundary/boundary_edges.tsv"
    digest = hashlib.sha256(path.read_bytes().replace(b"\r\n", b"\n")).hexdigest()
    if digest != "5bec649d1dca7a84aeccc064de728ab2e0df06d5a0a97a358e52cd6f3e69b00b":
        raise ValueError(f"review changed boundary inventory before updating pin: {digest}")
    with path.open(encoding="utf-8", newline="") as src:
        edges = list(csv.DictReader(src, delimiter="\t"))
    validate_edges(edges, rb)
    print(f"inventory_sha256={digest} direct_sites={len(edges)}", file=sys.stderr)
    w = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    w.writerow(["caller", "caller_name", "call_site", "kind", "callee", "callee_name", "callee_subsystem", "status"])
    if __package__:
        from . import (camera_transform, first_frame_primary, frame_compute_copies, frame_publication, hair_pairs,
                       regular_access, regular_prepass, startup_curve, terrain_feedback, terrain_indirection,
                       temporary_camera, font_atlas, scene_targets, keyed_buffer, release_blocks)
    else:
        import camera_transform, first_frame_primary, frame_compute_copies, frame_publication, hair_pairs
        import regular_access, regular_prepass, startup_curve, terrain_feedback, terrain_indirection
        import temporary_camera, font_atlas, scene_targets, keyed_buffer, release_blocks
    pair = base_hash, stage_hash, rb, rs, section_at
    k_installed = whole_entry_installed(camera_transform.K_ENTRY, cuts, rb, rs)
    for entry in camera_transform.reviewed_entries(*pair, k_installed):
        coverage[entry] = "callee-covered-inside"
    block_sites = {
        0x08517CA0: native_rollover.device_context_sites(*pair),
        0x0113C130: (regular_access.reviewed_sites(*pair, whole_entry_installed(0x0023F890, cuts, rb, rs))
                     | regular_access.colorless_rebind(*pair) | regular_prepass.reviewed_sites(*pair)),
        0x04236B30: scene_targets.reviewed_sites(*pair),
        0x01959330: temporary_camera.reviewed_sites(*pair),
        0x032FED40: font_atlas.reviewed_sites(*pair),
        0x06F64750: first_frame_primary.reviewed_sites(*pair),
        0x0408F720: startup_curve.reviewed_sites(*pair),
        0x0354A0F0: terrain_indirection.reviewed_sites(*pair) | terrain_feedback.reviewed_sites(*pair),
        0x0318C870: frame_publication.reviewed_sites(*pair) | frame_compute_copies.reviewed_sites(*pair),
        0x06F684C0: hair_pairs.reviewed_sites(*pair, cuts),
    }
    block_sites.update(release_blocks.reviewed_blocks(
        *pair, inside_console_storage_cut(0x00C95770, rb, rs, section_at)))
    keyed_sites = keyed_buffer.reviewed_sites(*pair)
    for caller, site in keyed_buffer.caller_sites():
        if site in keyed_sites:
            block_sites[caller] = block_sites.get(caller, frozenset()) | {site}
    classified = []
    by_status = defaultdict(int)
    uncovered_callees = defaultdict(int)
    for e in edges:
        caller, site, callee = (int(e[k], 16) for k in ("caller", "call_site", "callee"))
        status = edge_status(caller, site, callee, rb, rs, cuts, coverage, section_at)
        if status == "UNCOVERED" and site in block_sites.get(caller, ()):
            status = "caller-block-cut"
        if status == "UNCOVERED":
            uncovered_callees[(e["callee"], e["callee_name"], e["callee_subsystem"])] += 1
        by_status[status] += 1
        classified.append((e["caller"], e["call_site"], e["callee"], e["kind"], status))
        if status == "UNCOVERED":
            w.writerow([e["caller"], e["caller_name"], e["call_site"], e["kind"], e["callee"], e["callee_name"], e["callee_subsystem"], status])
    overlay = os.environ.get("SV_DISPATCH_TSV")
    if overlay:
        if __package__:
            from .dispatcher_sites import write_dispatch
        else:
            from dispatcher_sites import write_dispatch
        print("static dispatcher routes", write_dispatch(Path(overlay), ROOT, classified), file=sys.stderr)
    if report:
        with (report / "edges.tsv").open("w", encoding="utf-8", newline="") as out:
            writer = csv.writer(out, delimiter="\t", lineterminator="\n")
            writer.writerow(["caller", "site", "target", "kind", "status"])
            writer.writerows(classified)
        if __package__:
            from .job_coverage import job_entries
        else:
            from job_coverage import job_entries
        jobs = job_entries(ROOT)
        bodies = {body for _, _, body in jobs}
        result = frontier(base, edges, rs, report / "frontier.tsv", report / "addresses.tsv", bodies)
        result.update(statuses=dict(by_status), inventory_sha256=digest,
                      baseline_sha256=base_hash,
                      staged_sha256=stage_hash)
        with (ROOT / "docs/engine/renderer-boundary/boundary.tsv").open(encoding="utf-8") as src:
            roots = {int(r["va"], 16) for r in csv.DictReader(src, delimiter="\t")
                     if r["side"] in {"RENDERER", "MIXED"}}
        roots.update(int(e[field], 16) for e in edges for field in ("caller", "callee"))
        # A registered job may point to a tail thunk rather than its mapped body.
        # These are speculative roots, including possible instruction interiors.
        with (report / "frontier.tsv").open(encoding="utf-8") as src:
            roots.update(int(r["site"], 16) for r in csv.DictReader(src, delimiter="\t")
                         if r["kind"] in {"jmp", "jmp_short"} and int(r["target"], 16) in bodies)
        roots.update(int(e["call_site"], 16) for e in edges
                     if e["kind"] in {"jmp", "jmp_short"} and int(e["callee"], 16) in bodies)
        roots.update(addr for _, enqueue, body in jobs for addr in (enqueue, body))
        result["walk"] = walk_images(base, stage, roots, report / "walk.tsv")
        if __package__:
            from .direct_closure import write_graph
        else:
            from direct_closure import write_graph
        def images():
            for label, image in (("stock", base), ("staged", stage)):
                _, va, _, offset, size = next(s for s in sections(image) if s[0] == b".elf0")
                yield label, image[offset:offset+size], va - SHIFT
        result["walk"]["direct_closure"] = write_graph(report / "direct_closure.tsv.gz", images(), roots)
        publish_receipt(report, result)
    print(dict(by_status), file=sys.stderr)
    print(f"{len(uncovered_callees)} uncovered renderer entry points; top by game-side sites:", file=sys.stderr)
    for (va, name, sub), n in sorted(uncovered_callees.items(), key=lambda kv: -kv[1])[:60]:
        print(f"  {n:5d}  {va} {name} [{sub}]", file=sys.stderr)


if __name__ == "__main__":
    main()
