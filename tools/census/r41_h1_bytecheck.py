"""r41-h1 GPU-free byte check (no title, no tests): every window/anchor of the pool-view owner and
the READ-SLOT guards against the original ELF and a staged PE, plus a dry-run of both installers
against the staged PE bytes (thunks assembled into a scratch buffer, nothing written).

Usage: py -3.12 -I tools/census/r41_h1_bytecheck.py [ELF] [PE]
"""

import mmap
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools/title-startup"))

import installers.prim.attach_ps5_prim_poolviews as pool  # noqa: E402
import installers.prim.attach_ps5_reader_chokes as chokes  # noqa: E402

ELF = Path(sys.argv[1] if len(sys.argv) > 1 else "D:/SkylineVice/_decomp/ps5-retail/eboot.elf")
PE = Path(sys.argv[2] if len(sys.argv) > 2 else "D:/SkylineVice/target/ps5-boot-current/retail.exe")


def elf_reader(data):
    phoff, = struct.unpack_from("<Q", data, 32)
    phsize, phnum = struct.unpack_from("<HH", data, 54)
    segs = [struct.unpack_from("<IIQQQQQQ", data, phoff + i * phsize) for i in range(phnum)]

    def read(va, n):
        for kind, _, off, vaddr, _, filesz, *_ in segs:
            if kind == 1 and vaddr <= va < vaddr + filesz:
                return bytes(data[off + va - vaddr: off + va - vaddr + n])
        raise ValueError(hex(va))
    return read


def pe_reader(data):
    peoff, = struct.unpack_from("<I", data, 0x3C)
    nsec, = struct.unpack_from("<H", data, peoff + 6)
    optsz, = struct.unpack_from("<H", data, peoff + 20)
    sec = peoff + 24 + optsz
    secs = [struct.unpack_from("<8sIIII", data, sec + 40 * i) for i in range(nsec)]

    def read(rva, n):
        for _, vsize, va, rawsz, rawoff in secs:
            if va <= rva < va + max(vsize, rawsz):
                return bytes(data[rawoff + rva - va: rawoff + rva - va + n])
        raise ValueError(hex(rva))
    return read


def main():
    failures = []
    checks = list(pool.WINDOWS + pool.ANCHORS + pool.OFFLINE_ANCHORS) \
        + [(va, raw) for va, raw, _, _ in chokes.SLOT_READS]
    with ELF.open("rb") as fe, mmap.mmap(fe.fileno(), 0, access=mmap.ACCESS_READ) as e, \
            PE.open("rb") as fp, mmap.mmap(fp.fileno(), 0, access=mmap.ACCESS_READ) as p:
        relf, rpe = elf_reader(e), pe_reader(p)
        for va, raw in checks:
            want = bytes.fromhex(raw)
            for name, got in (("elf", relf(va, len(want))), ("pe", rpe(va + 0x10000, len(want)))):
                if got != want:
                    failures.append(f"{name} {va:#010x}: {got.hex()} != {raw}")
        # Unique, non-overlapping windows across the two installers and the existing READS.
        spans = sorted([(va, va + len(raw) // 2) for va, raw in pool.WINDOWS]
                       + [(va, va + len(raw) // 2) for va, raw in chokes.WINDOWS])
        for (a0, a1), (b0, _) in zip(spans, spans[1:]):
            if b0 < a1:
                failures.append(f"overlapping windows {a0:#x}/{b0:#x}")
        # Dry-run both installers on the staged PE (scratch code buffer, fake IAT RVAs).
        scene, patches = bytearray(), []
        iat = {}

        def export_iat_rva(name):
            return iat.setdefault(name, 0x7000_0000 + 8 * len(iat))

        def retarget(rva, original, address, opcode):
            if rpe(rva, len(bytes.fromhex(original))) != bytes.fromhex(original):
                raise ValueError(f"retarget bytes {rva:#x}")
            patches.append((rva, address))

        n1 = pool.install_prim_poolviews(scene, 0x6000_0000, export_iat_rva, retarget, rpe)
        n2 = chokes.install_reader_chokes(scene, 0x6000_0000, export_iat_rva, retarget, rpe)
        rvas = [r for r, _ in patches]
        if len(set(rvas)) != len(rvas):
            failures.append("duplicate retarget")
    print(f"windows/anchors checked: {len(checks)} x (elf, pe); pool cuts {n1}, reader-choke cuts {n2}, "
          f"thunk bytes {len(scene)}, exports {sorted(iat)}")
    for f in failures:
        print("FAIL", f)
    print("OK" if not failures else f"{len(failures)} failures")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
