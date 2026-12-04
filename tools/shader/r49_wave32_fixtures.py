"""Generate CPU-only lower_all controls for r49 Wave32. Payloads stay in --out."""
import argparse
import struct
from pathlib import Path

from r49_wave32_audit import ident, read, write


def pointer(data, offset):
    return offset + struct.unpack_from("<q", data, offset)[0]


def source(row):
    payload = Path(row["blob"]).read_bytes()
    size, _ = struct.unpack_from("<II", payload, 8)
    return bytearray(payload[16:16 + size])


def ps_wave32(h):
    ctx = pointer(h, 0x18)
    return next((value & 0x8000 != 0 for reg, value in
                 struct.iter_unpack("<II", h[ctx:ctx + 8 * h[0x5b]]) if reg == 0x1b6), False)


def sga(row, name, number, h, isa, out):
    blob = out / (name + ".sga")
    code = struct.pack(f"<{len(isa)}I", *isa)
    blob.write_bytes(b"sgaProg\0" + struct.pack("<II", len(h), len(code)) + h + code)
    fnv = 0xcbf29ce484222325
    for byte in code:
        fnv = ((fnv ^ byte) * 0x100000001B3) & ((1 << 64) - 1)
    return dict(row, blob=blob.resolve().as_posix(), ordinal=str(number), program=name,
                effect="r49_wave32_synthetic", key=f"{number:016x}", code_len=str(len(code)), code_fnv=f"{fnv:016x}")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--manifest", required=True, type=Path)
    ap.add_argument("--baseline", required=True, type=Path)
    ap.add_argument("--out", required=True, type=Path)
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    m = read(a.manifest)
    b = {ident(r): r for r in read(a.baseline)}
    controls = []
    pcs, cs = None, None
    for row in m:
        if row["family"] not in ("1", "5"):
            continue
        for key in ("blob", "vertex_blob"):
            if row[key]:
                row[key] = (a.manifest.parent / row[key]).resolve().as_posix()
        if row["family"] == "1" and row["ordinal"] == "32" and row["effect"] == "BlurFilters":
            pcs = row
        if not all(b[ident(row)][k] == "pass" for k in ("lower", "spv_check", "spirv_val")):
            continue
        h = source(row)
        if row["family"] == "1" and ps_wave32(h):
            controls.append(row)
        if row["family"] == "5":
            if cs is None:
                cs = row
            if struct.unpack_from("<I", h, pointer(h, 0x28) + 0x10)[0] & 0x8000:
                controls.append(row)
    write(a.out / "controls.tsv", list(m[0]), controls)
    assert pcs is not None and cs is not None
    ps = source(pcs)
    ctx = pointer(ps, 0x18)
    offset = next(i for i in range(ctx, ctx + 8 * ps[0x5b], 8)
                  if struct.unpack_from("<I", ps, i)[0] == 0x1b6)
    struct.pack_into("<I", ps, offset + 4, struct.unpack_from("<I", ps, offset + 4)[0] | 0x8000)
    hcs = source(cs)
    dispatch = pointer(hcs, 0x28) + 0x10
    struct.pack_into("<I", hcs, dispatch, struct.unpack_from("<I", hcs, dispatch)[0] | 0x8000)
    csregs = pointer(hcs, 0x20)
    for i in range(csregs, csregs + 8 * hcs[0x5c], 8):
        reg = struct.unpack_from("<I", hcs, i)[0]
        if reg in (0x207, 0x208, 0x209):
            struct.pack_into("<I", hcs, i + 4, 32 if reg == 0x207 else 1)

    save, expand, restore = 0xbe87_037e, 0xbefe_097e, 0xbefe_0307
    end = 0xbf81_0000
    mov = 0x7e00_02fa  # v_mov_b32 v0, DPP16 v0
    row1, row15_share = 0xff01_1100, 0xff01_5f00
    quad = 0xff08_b100
    export = [0xf800_1c0f, 0]
    seed = [save, expand, 0x7e00_0281]
    # v_cmp_lt_f32 vcc, 1, v0; s_andn2_b32 s7,s7,vcc_lo
    kill_mask = [0x7c02_00ff, 0x3f800000, 0x8a07_6a07]
    fixtures = [
        (pcs, "ps_quad", ps, seed + [mov, quad, restore] + export + [end]),
        (pcs, "ps_quad_narrow_refuse", ps, seed + [restore, mov, quad] + export + [end]),
        (pcs, "ps_row_refuse", ps, seed + [mov, row1, restore] + export + [end]),
        (pcs, "ps_narrowed_wqm", ps, seed + kill_mask + [0xbefe_0907, 0x7e00_0282, restore] + export + [end]),
        # Skip the six main-arm dwords, including its s_endpgm.
        (pcs, "ps_zero_live_tail", ps, seed + kill_mask + [0xbf84_0006, 0xbefe_0907, 0x7e00_0282, restore]
            + export + [end, 0xbefe_0380, 0xf800_1c00, 0, end]),
        (pcs, "ps_unmasked_tail_refuse", ps, seed + kill_mask + [0xbf84_0003]
            + export + [end, 0xbefe_0380, 0xf800_1c00, 0, end]),
        (cs, "cs_rows", hcs, [mov, row1, mov, row15_share, end]),
    ]
    out = [sga(row, name, 65100 + i, h, code, a.out) for i, (row, name, h, code) in enumerate(fixtures)]
    write(a.out / "fixtures.tsv", list(m[0]), out)
    print(len(out), "synthetic fixtures and", len(controls), "previously validated Wave32 controls")


if __name__ == "__main__":
    main()
