"""GPU-free check of the bc-hair 03CF16F0 null-context guards on a staged PE.

usage: py -3.12 -B test_ps5_hair_transfer_cuts.py --staged <armed.exe>
"""
import argparse
import struct
import sys

CUTS = {0x03CF171D: (0x03CF1753, 0x03CF172A), 0x03CF177A: (0x03CF1781, 0x03CF1781)}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--staged", required=True)
    d = open(ap.parse_args().staged, "rb").read()
    pe = struct.unpack_from("<I", d, 0x3C)[0]
    n = struct.unpack_from("<H", d, pe + 6)[0]
    sec = pe + 24 + struct.unpack_from("<H", d, pe + 20)[0]
    secs = [struct.unpack_from("<8sIIII", d, sec + 40 * i) for i in range(n)]

    def off(rva):
        for _, vs, va, rs, ro in secs:
            if va <= rva < va + max(vs, rs):
                return ro + rva - va
        raise SystemExit(f"unmapped {rva:#x}")

    for cut, (null_target, resume) in CUTS.items():
        o = off(cut + 0x10000)
        assert d[o] == 0xE9, f"{cut:#x}: no jmp"
        t = cut + 0x10000 + 5 + struct.unpack_from("<i", d, o + 1)[0]
        c = d[off(t):off(t) + 48]
        assert c[:5] in (bytes.fromhex("4885ff0f84"), bytes.fromhex("4885c00f84")), c[:5].hex()
        r = struct.unpack_from("<i", c, 5)[0]
        assert t + 9 + r - 0x10000 == null_target, "null arm target"
        assert cut != 0x03CF171D or b"\xc6\x87\x24\x21\x01\x00\x01\x80\x7f\x0c\x01\x0f\x85" in c, "live arm replay"
        j = c.index(b"\xe9", 9)
        assert t + j + 5 + struct.unpack_from("<i", c, j + 1)[0] - 0x10000 == resume, "resume"
    print("ok")


if __name__ == "__main__":
    sys.exit(main())
