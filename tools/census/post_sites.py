"""Static routing of original 03837D00 calls through the built-in post chain.

Dispositions describe selected work. Gates may suppress a row or an earlier
refusal may stop the chain. Registration alone proves no recording or GPU use.
"""
import csv
import re

import capstone


START = 0x03837D00
POST = "crates/skylinevice-arena-host/src/post/native_post"

# Reviewed selected arms in po16.rs, po20_27.rs and po25.rs. A false gate or a
# CPU shortcut does not implement a draw that the selected arm would refuse.
REFUSALS = {
    92: "phase compute programs",
    93: "embedded or main bake",
    94: "lut_bake.rs raster or compute dispatch",
    95: "footage layer draw",
    96: "turbulent displacement lookup and destination",
    **dict.fromkeys((113, 114, 115, 116, 118, 119, 120, 121), "po20_27.rs Action::Refuse"),
    167: "footage layers",
    168: "rec_postfx_ops.rs turbulent composite receives lookup=None",
    170: "blur_mode_two.rs records configs 48/49 but refuses config 50 when the vignette weight is positive (EA2C7FD4)",
    172: "lut_bake.rs raster or compute dispatch",
    173: "footage layers",
    174: "LUT layer target and turbulent lookup",
    177: "late composite lacks 96 B and 1392 B records",
    178: "rec_postfx_ops.rs turbulent pass receives lookup=None",
    179: "footage layers",
    194: "record_postfx rejects direct_scaled display scale a8/a9",
    196: "exposure dispatch",
    197: "capture footage",
}
OMISSIONS = {
    117: "IM state bind has no native consumer",
    166: "context constants have no native consumer",
    175: "overlay fields lack outer publication",
    176: "slot binds and upload have no native consumer",
}
CPU = {90, 91, 97, 98, 169}


def pass_table(rust):
    rows = {}
    pattern = (r'^\s*po!\("(PO-\d+)",\s*"[^"]+",\s*\[([^]]+)\],'
               r'.*?,\s*(Skip|RefuseOutput)\),')
    for po, spans, policy in re.findall(pattern, rust, re.MULTILINE):
        for first, last in re.findall(r"\((\d+),\s*(\d+)\)", spans):
            for seq in range(int(first), int(last) + 1):
                if seq in rows:
                    raise ValueError(f"duplicate post pass row {seq}")
                rows[seq] = po, policy
    return rows


def registrations(root):
    # chain.rs ensure_builtin_sites -> register_blur_sites and register_output_sites.
    # BlurSite::seqs also lists unregistered variants. Only the three entries
    # in REGISTERED_SITES use the single-row PoXXSeqYYY convention.
    result = {}

    def add(seq, owner):
        if seq in result:
            raise ValueError(f"duplicate post registration {seq}")
        result[seq] = owner

    for owner, name in (("po16", "ROWS"), ("po20_27", "PO20_ROWS"), ("po20_27", "PO27_ROWS")):
        source = (root / f"{owner}.rs").read_text(encoding="utf-8")
        match = re.search(rf"const {name}: \[u16; \d+\] = \[([\d, ]+)\]", source)
        if not match:
            raise ValueError(f"review post registration {name}")
        for seq in re.findall(r"\d+", match[1]):
            add(int(seq), owner)
    source = (root / "po25.rs").read_text(encoding="utf-8")
    bounds = dict(re.findall(r"const (FIRST_SEQ|LAST_SEQ): u16 = (\d+);", source))
    for seq in range(int(bounds["FIRST_SEQ"]), int(bounds["LAST_SEQ"]) + 1):
        add(seq, "po25")
    source = (root / "rec_blur.rs").read_text(encoding="utf-8")
    match = re.search(r"const REGISTERED_SITES: \[BlurSite; (\d+)\] = \[([^]]+)\]", source)
    if not match or len(seqs := re.findall(r"BlurSite::Po\d+Seq(\d+)", match[2])) != int(match[1]):
        raise ValueError("review post blur registrations")
    for seq in seqs:
        add(int(seq), "rec_blur")
    if not (REFUSALS.keys() | OMISSIONS.keys() | CPU) <= result.keys():
        raise ValueError("review post dispositions after registration change")
    return result


def disposition(seq, policy, owner):
    if not owner:
        return ("omitted" if policy == "Skip" else "refused"), f"chain.rs {policy} without recorder"
    if seq in REFUSALS:
        return "refused", f"{owner}.rs selected arm: {REFUSALS[seq]}"
    if seq in OMISSIONS:
        return "omitted", f"{owner}.rs {OMISSIONS[seq]}"
    return "registered", f"{owner}.rs " + ("CPU record" if seq in CPU else "site recorder")


def reconcile(rows, passes, owners, elf):
    if not rows or set(passes) != set(range(1, len(rows) + 1)) or not owners.keys() <= passes.keys():
        raise ValueError("post table and pass list disagree")
    decoder = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    result = {}
    previous = START - 1
    for seq, row in enumerate(rows, 1):
        first, last = (int(row[k], 16) for k in ("first_call_va", "last_call_va"))
        if int(row["seq"]) != seq or not previous < first <= last:
            raise ValueError(f"invalid post call range {seq}")
        previous = last
        elf.seek(first + 0x4000)
        code = elf.read(last + 5 - first)
        calls = [(pc, int(arg, 16)) for pc, size, op, arg in decoder.disasm_lite(code, first)
                 if size == 5 and op == "call" and arg.startswith("0x")]
        if not calls or calls[0][0] != first:
            raise ValueError(f"missing original post call {seq}")
        target = calls[0][1]
        sites = [pc for pc, dst in calls if dst == target]
        if len(sites) != int(row["repeat"]) or sites[-1] != last:
            raise ValueError(f"post call multiplicity mismatch {seq}")
        po, policy = passes[seq]
        route = disposition(seq, policy, owners.get(seq))
        for site in sites:
            result[site, target] = seq, po, *route
    return result


def post_sites(repo):
    root = repo / POST
    passes = pass_table((root / "table.rs").read_text(encoding="utf-8"))
    with (root / "passlist_post_03837D00.tsv").open(encoding="utf-8", newline="") as src:
        rows = list(csv.DictReader(src, delimiter="\t"))
    with (repo / "_decomp/ps5-retail/eboot.elf").open("rb") as elf:
        return reconcile(rows, passes, registrations(root), elf)
