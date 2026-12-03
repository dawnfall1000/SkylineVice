"""Byte-check attach_ps5_bvh_stream windows against the ELF and a staged PE, and
run the standalone Rust tests of startup_bvh_stream.rs.

py -3.12 tools/title-startup/test_ps5_bvh_stream.py [--rust OUT_DIR]
"""
import mmap
import os
import struct
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import attach_ps5_bvh_stream as A  # noqa: E402

ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
ELF = os.path.join(ROOT, "_decomp", "ps5-retail", "eboot.elf")
PE = os.path.join(ROOT, "target", "ps5-boot-current", "retail.exe")
RS = os.path.join(HERE, "arena-host", "src", "startup_bvh_stream.rs")


def elf_reader(path):
    f = open(path, "rb")
    m = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)
    h = struct.unpack_from("<16sHHIQQQIHHHHHH", m)
    loads = [p for p in (struct.unpack_from("<IIQQQQQQ", m, h[5] + i * h[9]) for i in range(h[10])) if p[0] == 1]

    def read(rva, n):
        va = rva - A.VA_TO_RVA
        for _, _, off, v, _, fs, _, _ in loads:
            if v <= va < v + fs:
                return bytes(m[off + va - v: off + va - v + n])
        raise ValueError(hex(va))
    return read


def pe_reader(path):
    pe = open(path, "rb").read()
    e = struct.unpack_from("<I", pe, 0x3C)[0]
    n = struct.unpack_from("<H", pe, e + 6)[0]
    osz = struct.unpack_from("<H", pe, e + 20)[0]
    secs = [struct.unpack_from("<8sIIII", pe, e + 24 + osz + i * 40) for i in range(n)]

    def read(rva, k):
        for _, vs, va, rs, rp in secs:
            if va <= rva < va + max(vs, rs):
                return pe[rp + rva - va: rp + rva - va + k]
        raise ValueError(hex(rva))
    return read


def main():
    A.preflight(elf_reader(ELF))
    print(f"ELF ok: {len(A.STOCK)} windows")
    if os.path.exists(PE):
        A.preflight(pe_reader(PE))
        print(f"PE ok: {PE}")
    # corruption must be refused
    bad = elf_reader(ELF)
    try:
        A.preflight(lambda r, n: bytes(b ^ 1 for b in bad(r, n)))
    except ValueError:
        print("corruption refused")
    else:
        raise SystemExit("corruption not refused")
    assert A.install() == ()
    if "--rust" in sys.argv:
        out = sys.argv[sys.argv.index("--rust") + 1]
        os.makedirs(out, exist_ok=True)
        exe = os.path.join(out, "bvh_stream_tests.exe")
        subprocess.run(["rustc", "--test", "--edition=2024", RS, "-o", exe], check=True)
        subprocess.run([exe], check=True)


if __name__ == "__main__":
    main()
