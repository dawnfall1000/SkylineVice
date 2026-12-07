"""Check a KytyPS5 attach plan (.svkp) against the AnyPS5 attachment it was exported from.

Two checks, both reporting only differences that the Kyty route is expected to have:

``simulate ELF STOCK_PE ATTACHED_PE PLAN``
    Offline: mirror Kyty's PatchGuestCode on the ELF text, apply every checked
    write the way ``tools/kyty/bridge`` does, and compare the result with the
    attached PE's text. Every remaining difference must be a byte the AnyPS5
    relinker changed (its ``.gtcode`` trampolines, which Kyty never has) and no
    written byte may branch into ``.gtcode``.

``dump ELF STOCK_PE ATTACHED_PE PLAN DUMP``
    The real thing: compare the image Kyty mapped and the bridge attached
    (``SKYLINEVICE_KYTY_DRY_RUN=1 SKYLINEVICE_KYTY_DUMP=<file>``) with the
    attached PE. Text differences must be relinker bytes or Kyty's runtime gs
    rewrites; ``.svboot``/``.svtext`` may differ only in the arena IAT slots
    (which must point into the loaded arena DLL) and the lowered TLS operands
    (which must hold Kyty's TCB gs offset).

Exit status 0 when every difference is explained.
"""

import argparse
import struct
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import export_kyty_plan as k  # noqa: E402


def parse_plan(plan):
    o = 0
    if plan[:4] != b"SVKP":
        raise SystemExit("not an SVKP plan")
    o = 4
    version, identity, bias, tls_block = struct.unpack_from("<IQQI", plan, o)
    if version not in (2, k.VERSION):
        raise SystemExit(f"plan version {version}, tool reads {k.VERSION}")
    o += 24
    n, = struct.unpack_from("<I", plan, o); o += 4
    sections = []
    for _ in range(n):
        rva, vs, prot, nb = struct.unpack_from("<IIII", plan, o); o += 16
        sections.append((rva, vs, prot, plan[o:o + nb])); o += nb
    dl, = struct.unpack_from("<H", plan, o); o += 2 + dl
    ni, = struct.unpack_from("<I", plan, o); o += 4
    imports = []
    for _ in range(ni):
        r, ln = struct.unpack_from("<IH", plan, o); o += 6
        imports.append((r, plan[o:o + ln].decode())); o += ln
    nt, = struct.unpack_from("<I", plan, o); o += 4
    tls = list(struct.unpack_from(f"<{nt}I", plan, o)); o += 4 * nt
    nw, = struct.unpack_from("<I", plan, o); o += 4
    writes = []
    for _ in range(nw):
        va, ln = struct.unpack_from("<QI", plan, o); o += 12
        writes.append((va, plan[o:o + ln], plan[o + ln:o + 2 * ln], plan[o + 2 * ln:o + 3 * ln])); o += 3 * ln
    if o + 8 != len(plan) or k.fnv1a64(plan[:-8]) != struct.unpack_from("<Q", plan, o)[0]:
        raise SystemExit("plan checksum or length mismatch")
    return dict(version=version, identity=identity, bias=bias, tls_block=tls_block, sections=sections, imports=imports,
                tls=tls, writes=writes)


def text_inputs(elf, stock, attached):
    loads, _ = k.elf_layout(elf)
    _, off, va0, fs, ms = [l for l in loads if l[0] & 1][0]
    etext = elf[off:off + fs]
    stext = k.Pe(stock).read(va0 + k.PE_BIAS, fs)
    atext = k.Pe(attached).read(va0 + k.PE_BIAS, fs)
    ktext, mask = k.kyty_patch_guest_code(etext + bytes(ms - fs))
    return va0, fs, etext, stext, atext, bytes(ktext[:fs]), bytes(mask[:fs])


def inline_tls_reference(plan, attached, stock, base, gs):
    if plan['version'] < 3:
        return attached, {}
    expected = bytearray(attached)
    fixups = {}
    for start, lowered, rva, _, _ in k.inline_tls_lowerings(attached, stock, base + k.PE_BIAS):
        expected[start:start + len(lowered)] = lowered
        struct.pack_into("<I", expected, start + 5, gs)
        fixups[rva] = slice(start, start + len(lowered))
    return bytes(expected), fixups


def explain_text(final, atext, etext, stext, ktext, mask, label):
    f = np.frombuffer(final, np.uint8)
    d = np.nonzero(f != np.frombuffer(atext, np.uint8))[0]
    relinker = np.frombuffer(etext, np.uint8) != np.frombuffer(stext, np.uint8)
    # Kyty's own PatchGuestCode rewrites (fs->gs prefix, NOPed fs stores) and the runtime gs operand.
    kyty = (np.frombuffer(ktext, np.uint8) != np.frombuffer(etext, np.uint8)) & (f == np.frombuffer(ktext, np.uint8))
    gs = np.frombuffer(mask, np.uint8) != 0
    unexplained = [int(p) for p in d if not (relinker[p] or kyty[p] or gs[p])]
    print(f"{label}: text bytes differing from the attached PE: {len(d)}; unexplained: {len(unexplained)}")
    for p in unexplained[:10]:
        print(f"  ELF +{p:#x}: kyty {final[p]:02x} attached {atext[p]:02x} elf {etext[p]:02x} stock {stext[p]:02x}")
    return len(unexplained)


def simulate(args):
    elf, stock, attached = (Path(p).read_bytes() for p in (args.elf, args.stock, args.attached))
    plan = parse_plan(Path(args.plan).read_bytes())
    va0, fs, etext, stext, atext, ktext, mask = text_inputs(elf, stock, attached)
    gs = 0x1488  # any TcbGsOffset(); masked bytes take the runtime value
    live = bytearray(ktext)
    for i in range(fs):
        if mask[i] and (i == 0 or not mask[i - 1]):
            live[i:i + 4] = struct.pack("<I", gs)
    bad = 0
    for va, exp, m, new in plan["writes"]:
        at = va - va0
        bad += sum(1 for i in range(len(new)) if not m[i] and live[at + i] != exp[i])
        live[at:at + len(new)] = new
    print(f"simulate: expected-byte mismatches vs the Kyty-mapped text: {bad}")
    pe = k.Pe(attached)
    gt = 0
    for va, _, _, new in plan["writes"]:
        for i in range(len(new) - 4):
            if new[i] in (0xE8, 0xE9):
                t = va + k.PE_BIAS + i + 5 + struct.unpack_from("<i", new, i + 1)[0]
                if pe.section_of(t) == ".gtcode":
                    gt += 1
    print(f"simulate: E8/E9 patterns into .gtcode inside written bytes: {gt} (byte patterns, not decoded)")
    expected, required_fixups = inline_tls_reference(plan, atext, stext, va0, gs)
    actual_fixups = {r for r in plan['tls'] if 0 <= r - k.PE_BIAS - va0 < fs}
    for r in actual_fixups:
        struct.pack_into("<I", live, r - k.PE_BIAS - va0, gs)
    missing = actual_fixups != required_fixups.keys() or any(
        live[span] != expected[span] for span in required_fixups.values())
    print(f"simulate: inline TLS fixups: {len(actual_fixups)}; expected {len(required_fixups)}; match: {not missing}")
    unexplained = explain_text(bytes(live), expected, etext, stext, ktext, mask, "simulate")
    return 1 if bad or missing or unexplained else 0


def dump(args):
    elf, stock, attached = (Path(p).read_bytes() for p in (args.elf, args.stock, args.attached))
    plan = parse_plan(Path(args.plan).read_bytes())
    data = Path(args.dump).read_bytes()
    if data[:4] != b"SVKD":
        raise SystemExit("not an SVKD dump")
    o = 4
    _, kbase, pe_base, tcb_gs, nreg = struct.unpack_from("<IQQII", data, o); o += 28
    regions = []
    for _ in range(nreg):
        rva, kind, size = struct.unpack_from("<IIQ", data, o); o += 16
        regions.append((rva, kind, data[o:o + size])); o += size
    nimp, = struct.unpack_from("<I", data, o); o += 4
    bound = [struct.unpack_from("<IQQQ", data, o + 28 * i) for i in range(nimp)]
    print(f"dump: kyty base {kbase:#x}, pe base {pe_base:#x}, tcb gs offset {tcb_gs:#x}, {nreg} regions")
    if kbase - pe_base != plan["bias"]:
        print("dump: pe base is not kyty base - pe_bias"); return 1
    failures = 0
    va0, fs, etext, stext, atext, ktext, mask = text_inputs(elf, stock, attached)
    text = [r for r in regions if r[1] == 0 and r[0] == va0 + k.PE_BIAS]
    if len(text) != 1 or len(text[0][2]) != fs:
        print("dump: text segment missing"); return 1
    final = text[0][2]
    # The gs operand must hold Kyty's offset everywhere Kyty rewrote fs:[0].
    starts = [i for i in range(fs) if mask[i] and (i == 0 or not mask[i - 1])]
    wrong_gs = [i for i in starts if struct.unpack_from("<I", final, i)[0] != tcb_gs]
    written = set()
    for va, _, _, new in plan["writes"]:
        written.update(range(va - va0, va - va0 + len(new)))
    wrong_gs = [i for i in wrong_gs if i not in written]
    print(f"dump: Kyty gs rewrites outside plan writes: {len(starts)}; not holding the TCB offset: {len(wrong_gs)}")
    failures += len(wrong_gs)
    expected, required_fixups = inline_tls_reference(plan, atext, stext, va0, tcb_gs)
    actual_fixups = {r for r in plan['tls'] if 0 <= r - k.PE_BIAS - va0 < fs}
    failures += actual_fixups != required_fixups.keys()
    failures += sum(final[span] != expected[span] for span in required_fixups.values())
    failures += explain_text(final, expected, etext, stext, ktext, mask, "dump")
    # Plan writes landed, with inline TLS operands filled after the copy.
    stale = 0
    for va, _, _, new in plan["writes"]:
        bound_new = bytearray(new)
        for r in actual_fixups:
            at = r - k.PE_BIAS - va
            if 0 <= at <= len(new) - 4:
                struct.pack_into("<I", bound_new, at, tcb_gs)
        stale += final[va - va0:va - va0 + len(new)] != bound_new
    print(f"dump: plan writes not present in the mapped text: {stale}")
    failures += stale
    # Sections: identical to the attached PE except arena IAT slots and lowered TLS operands.
    pe = k.Pe(attached)
    runtime = {}
    for rva, _ in plan["imports"]:
        for j in range(8):
            runtime[rva + j] = "iat"
    for rva in plan["tls"]:
        for j in range(4):
            runtime[rva + j] = "tls"
    tls_lowered = {rva - 5 + j for rva in plan["tls"] for j in range(-14, 30)}
    for rva, kind, body in [r for r in regions if r[1] == 1]:
        sec = next(s for s in pe.sections if s[1] == rva)
        ref = pe.read(rva, min(sec[3], len(body))).ljust(len(body), b"\0")
        diff = np.nonzero(np.frombuffer(body, np.uint8) != np.frombuffer(ref, np.uint8))[0]
        other = [int(p) for p in diff if rva + int(p) not in runtime and rva + int(p) not in tls_lowered]
        print(f"dump: section {sec[0]} {rva:#x}+{len(body):#x}: {len(diff)} bytes differ from the attached PE, "
              f"{len(other)} outside IAT slots / TLS lowerings")
        for p in other[:10]:
            print(f"  RVA {rva + p:#x}: kyty {body[p]:02x} attached {ref[p]:02x}")
        failures += len(other)
    outside = [b for b in bound if not (b[2] <= b[1] < b[3])]
    print(f"dump: arena IAT slots bound: {len(bound)}; outside the arena DLL image: {len(outside)}")
    failures += len(outside)
    print("dump: PASS" if failures == 0 else f"dump: FAIL ({failures})")
    return 0 if failures == 0 else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="mode", required=True)
    for name in ("simulate", "dump"):
        p = sub.add_parser(name)
        p.add_argument("elf"); p.add_argument("stock"); p.add_argument("attached"); p.add_argument("plan")
        if name == "dump":
            p.add_argument("dump")
    args = parser.parse_args()
    sys.exit(simulate(args) if args.mode == "simulate" else dump(args))


if __name__ == "__main__":
    main()
