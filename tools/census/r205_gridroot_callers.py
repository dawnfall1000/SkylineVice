"""r205: static argument census of every direct `call 025D58D0` in the retail ELF.

For each call site, decode the last register/stack writes before the call
(count RDI, stride RSI, kind RDX, source RCX, flags R8, mode R9, stack tag/alt/prior)
and classify it against the shared grid-root owner's admission by arguments
(`startup_prim_grid_roots::admit`): immediates that decline (zero extent, wrap,
over the 64 MiB host budget), a non-null source span (borrowed-ness is a runtime
value: copied spans are served, borrowed spans replay stock), and whether the
site is already a callsite arm of another module (cut census TSV) or a post-shell
precedence return. GPU-free; reads only the ELF and the census TSV.

usage: py -3.12 -I tools/census/r205_gridroot_callers.py <eboot.elf> <cutcensus.tsv> <out.tsv>
"""

import struct
import sys

import capstone

TARGET = 0x025D58D0
MAX_BYTES = 64 << 20
# startup_prim_grid_roots::post_shell_precedence (prerender_shape, 025D56A2/56FD/574B,
# row189::shape(ret, None), row189::uses_outer) -- return words, kept in sync by hand.
POST_SHELL_DIRECT = {
    0x029A2C50, 0x029A2CB6, 0x029A2D0E, 0x029A2D66, 0x029A2DC4, 0x029A2E1C, 0x029A2EAE,
    0x029A2F06, 0x029A2F5E, 0x03C55AFE, 0x03C55C0C, 0x03C55C7F, 0x03C55CE9, 0x03C55D52,
    0x03C55DBC, 0x03C55E25, 0x03C55E8E, 0x03C55EF7, 0x03C55F5C, 0x03C55FBB, 0x03C5601E,
    0x03C56087, 0x03C560F0, 0x03C56153, 0x0394CC22, 0x025D56A2, 0x025D56FD, 0x025D574B,
    0x0386B845, 0x0386BB61, 0x0411EE39, 0x0411EEC4, 0x0411EF8A, 0x025D2609, 0x025D6DB3,
    0x025D6E61, 0x025D6FD1, 0x025D7163, 0x025D720B, 0x025D725F, 0x025D73DE, 0x025D742F,
}


def load(path):
    data = open(path, "rb").read()
    phoff, = struct.unpack_from("<Q", data, 0x20)
    phentsize, phnum = struct.unpack_from("<HH", data, 0x36)
    segs = []
    for i in range(phnum):
        kind, flags, off, va, _pa, filesz, _memsz, _al = struct.unpack_from("<IIQQQQQQ", data, phoff + i * phentsize)
        if kind == 1:
            segs.append((va, off, filesz, flags))
    return data, segs


def read(data, segs, va, n):
    for base, off, size, _ in segs:
        if base <= va and va + n <= base + size:
            return data[off + va - base: off + va - base + n]
    return None


REGS = {
    "count": ("rdi", "edi"), "stride": ("rsi", "esi"), "kind": ("rdx", "edx", "dl"),
    "source": ("rcx", "ecx"), "flags": ("r8", "r8d", "r8b"), "mode": ("r9", "r9d", "r9b"),
}


def decode(md, data, segs, site):
    """Linear-disassemble a window that lands exactly on `site`; return the last writers."""
    for back in range(0x90, 0x10, -1):
        code = read(data, segs, site - back, back + 5)
        if code is None:
            continue
        insns = list(md.disasm(code, site - back))
        if not insns or insns[-1].address != site or insns[-1].mnemonic != "call":
            continue
        found = {}
        stack = {}
        for ins in reversed(insns[:-1]):
            if ins.mnemonic in ("call", "ret", "jmp") or ins.mnemonic.startswith("j"):
                break
            ops = ins.op_str.split(", ", 1)
            dst = ops[0]
            for name, regs in REGS.items():
                if name not in found and dst in regs:
                    found[name] = f"{ins.mnemonic} {ins.op_str}"
            if ins.mnemonic in ("mov", "push") and dst.startswith(("qword ptr [rsp", "dword ptr [rsp", "byte ptr [rsp")):
                stack.setdefault(dst, f"{ins.mnemonic} {ins.op_str}")
            if ins.mnemonic == "push":
                stack.setdefault(f"push#{len(stack)}", f"push {ins.op_str}")
        return found, stack
    return None, None


def imm(text):
    if text is None:
        return None
    mnemonic, _, ops = text.partition(" ")
    if mnemonic == "xor":
        a, _, b = ops.partition(", ")
        return 0 if a == b else None
    if mnemonic == "mov":
        _, _, b = ops.partition(", ")
        try:
            return int(b, 0)
        except ValueError:
            return None
    return None


def main():
    elf, census, out = sys.argv[1:4]
    data, segs = load(elf)
    arms = set()
    for line in open(census, encoding="utf-8", errors="replace"):
        cols = line.rstrip("\r\n").split("\t")
        if len(cols) >= 3 and cols[2].upper() == f"{TARGET:08X}" and cols[1] == "call":
            arms.add(int(cols[0], 16))
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    rows = []
    for base, off, size, flags in segs:
        if not flags & 1:
            continue
        blob = data[off: off + size]
        pos = blob.find(b"\xe8")
        while pos != -1:
            if pos + 5 <= len(blob):
                rel, = struct.unpack_from("<i", blob, pos + 1)
                site = base + pos
                if site + 5 + rel == TARGET:
                    rows.append(site)
            pos = blob.find(b"\xe8", pos + 1)
    with open(out, "w", encoding="utf-8", newline="\n") as handle:
        handle.write("site\treturn\tarm\tpost_shell\tcount\tstride\tsource\tflags\tdisposition\n")
        counts = {}
        for site in rows:
            ret = site + 5
            found, _stack = decode(md, data, segs, site)
            found = found or {}
            count, stride = imm(found.get("count")), imm(found.get("stride"))
            source = found.get("source")
            src_null = imm(source) == 0
            reasons = []
            if count is not None and stride is not None:
                extent = count * (stride & 0xFFF)
                if extent == 0:
                    reasons.append("zero extent")
                elif extent > 0xFFFFFFFF:
                    reasons.append("wrapped extent")
                elif extent > MAX_BYTES:
                    reasons.append("over budget")
            elif count == 0 or (stride is not None and stride & 0xFFF == 0):
                reasons.append("zero extent")
            if not src_null:
                reasons.append("runtime source span (stock if borrowed)")
            if site in arms:
                disp = "arm (other module)"
            elif ret in POST_SHELL_DIRECT:
                disp = "post-shell precedence"
            elif any(r != "runtime source span (stock if borrowed)" for r in reasons):
                disp = "stock+observe: " + "; ".join(reasons)
            elif reasons:
                disp = "native unless borrowed span"
            else:
                disp = "native"
            counts[disp.split(":")[0]] = counts.get(disp.split(":")[0], 0) + 1
            handle.write(
                f"{site:08X}\t{ret:08X}\t{int(site in arms)}\t{int(ret in POST_SHELL_DIRECT)}\t"
                f"{found.get('count', '?')}\t{found.get('stride', '?')}\t{source or '?'}\t"
                f"{found.get('flags', '?')}\t{disp}\n"
            )
    print(f"{len(rows)} direct call sites; census arms {len(arms)}")
    for key, value in sorted(counts.items()):
        print(f"  {key}: {value}")


if __name__ == "__main__":
    main()
