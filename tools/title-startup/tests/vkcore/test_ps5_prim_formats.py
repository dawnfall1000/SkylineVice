"""Verify retail format-table bytes and run the shared native format fixture."""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


import argparse
import csv
import mmap
import os
from pathlib import Path
import struct
import subprocess

ROOT = _SV_ROOT
CENSUS = ROOT / "target/census/row252-formats.tsv"
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
PES = [ROOT / f"target/{name}/retail.exe" for name in (
    "ps5-boot-current", "ps5-boot-native-menu-regular-ui-smh-pe",
)]
WINDOWS = [(0x09E8DF00, 126 * 8), (0x09E8DC40, 127 * 4),
           (0x09EC51A0, 0xB7 * 8), (0x09EC5760, 58 * 10)]


def elf_offset(data, va, size):
    assert data[:6] == b"\x7fELF\x02\x01"
    phoff, = struct.unpack_from("<Q", data, 32)
    width, count = struct.unpack_from("<HH", data, 54)
    for i in range(count):
        kind, _, offset, addr, _, filesz = struct.unpack_from("<IIQQQQ", data, phoff + width * i)
        if kind == 1 and addr <= va and va + size <= addr + filesz:
            return offset + va - addr
    raise ValueError(f"ELF VA not file-backed: {va:#x}")


def pe_offset(data, rva, size):
    assert data[:2] == b"MZ"
    pe, = struct.unpack_from("<I", data, 0x3C)
    assert data[pe:pe + 4] == b"PE\0\0"
    count, = struct.unpack_from("<H", data, pe + 6)
    opt_size, = struct.unpack_from("<H", data, pe + 20)
    for i in range(count):
        _, addr, raw_size, fileoff = struct.unpack_from("<IIII", data, pe + 24 + opt_size + 40 * i + 8)
        if addr <= rva and rva + size <= addr + raw_size:
            return fileoff + rva - addr
    raise ValueError(f"PE RVA not file-backed: {rva:#x}")


def windows(path, *, pe=False):
    with path.open("rb") as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as img:
        result = []
        for va, size in WINDOWS:
            start = pe_offset(img, va + 0x10000, size) if pe else elf_offset(img, va, size)
            result.append(img[start:start + size])
        return result


def verify_census():
    baseline = windows(ELF)
    for pe in PES:
        assert windows(pe, pe=True) == baseline, pe
    base, stride, format_records, layouts = baseline
    with CENSUS.open(newline="", encoding="utf-8") as file:
        rows = list(csv.DictReader(file, delimiter="\t"))
    codes = [row for row in rows if row["type"] == "engine-format"]
    assert [int(r["code"], 16) for r in codes] == list(range(128))
    assert len(rows) - len(codes) == 28
    for code, row in enumerate(codes):
        if code:
            assert struct.unpack_from("<I", stride, 4 * (code - 1))[0] == int(row["stride_bits"]), row
        if code >= 2:
            hw, route = struct.unpack_from("<II", base, 8 * (code - 2))
            assert (hw, route) == tuple(int(x, 16) for x in row["base_agc_route"].split("/")), row
            if hw:
                rec, layout = row["layout_class_and_layout_record"].split(";")
                rec_addr, rec_values = rec.split(":")
                layout_addr, layout_hex = layout.split(":")
                idx, numeric = tuple(map(int, rec_values.split("/")))
                assert int(rec_addr, 16) == 0x09EC51A0 + hw * 8, row
                assert struct.unpack_from("<II", format_records, hw * 8) == (idx, numeric), row
                assert int(layout_addr, 16) == 0x09EC5760 + idx * 10, row
                assert layouts[idx * 10:(idx + 1) * 10] == bytes.fromhex(layout_hex), row
    print(f"128 census selectors; 28 view/shape/role cases inventoried; {len(WINDOWS)} table windows match ELF and both PEs.", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--vulkan", action="store_true", help="also run on RTX 5080")
    options = parser.parse_args()
    verify_census()
    out = ROOT / "target/wk-prim-formats"
    out.mkdir(parents=True, exist_ok=True)
    deps = ROOT / "target/arena-host/release/deps"
    exe = out / "formats-test.exe"
    test = ROOT / "crates/skylinevice-arena-host/tests/startup_prim_formats.rs"
    subprocess.run(["rustc", "--edition", "2024", "--test", "-O", test,
                    "-L", f"dependency={deps}", "--extern",
                    f"ash={deps / 'libash-1a73d902eb6b27d5.rlib'}", "-o", exe], check=True, cwd=ROOT)
    args = [exe, "--nocapture", "--test-threads=1"]
    if options.vulkan:
        args.append("--include-ignored")
    env = dict(os.environ, SKYLINEVICE_FORMAT_CENSUS=str(CENSUS))
    run = subprocess.run(args, text=True, capture_output=True, cwd=ROOT, env=env, check=False)
    if options.vulkan:
        lines = run.stdout.splitlines()
        start = next((i for i, line in enumerate(lines) if "device\t" in line), None)
        end = next((i for i, line in enumerate(lines) if line.startswith("created=")), None)
        if start is not None and end is not None:
            lines[start] = "device\t" + lines[start].split("device\t", 1)[1]
            (ROOT / "target/prim-formats-rtx5080.tsv").write_text("\n".join(lines[start:end]) + "\n", encoding="utf-8")
    print(run.stdout, end="")
    if run.stderr:
        print(run.stderr, end="")
    run.check_returncode()


if __name__ == "__main__":
    main()
