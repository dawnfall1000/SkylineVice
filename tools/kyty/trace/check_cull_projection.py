"""Verify the three instance-culling projection uploads from enqueue snapshots.

Windows Python 3.12: py -3.12 tools/kyty/trace/check_cull_projection.py --prefix world64b
Capture proxy_cull_enqueue with probes-cull-projection.txt during the same run.
"""

import argparse
import ctypes
import json
from pathlib import Path
import re
import struct
import sys

TARGET = Path(__file__).resolve().parents[3] / "target"
PHASES = (35, 21, 22)
BANKS = (("a", 0x90BE891A0), ("b", 0x90BE8C500))
MARKER = "observed instance culling projection: "
FMA = ctypes.CDLL("ucrtbase.dll").fmaf
FMA.argtypes = [ctypes.c_float] * 3
FMA.restype = ctypes.c_float


def compose(source):
    """Match compose_camera_matrix, rounding the first product before the FMAs."""
    left = struct.unpack_from("<16f", source)
    right = struct.unpack_from("<16f", source, 64)
    result = bytearray(64)
    for row in range(4):
        first, *rest = (0, 2, 1, 3) if row == 0 else (1, 3, 0, 2)
        for column in range(4):
            value = ctypes.c_float(left[4 * row + first] * right[4 * first + column]).value
            for i in rest:
                value = FMA(left[4 * row + i], right[4 * i + column], value)
            struct.pack_into("<f", result, 16 * row + 4 * column, value)
    return result


def projection(values, prefix):
    chunks = [bytes.fromhex(values[f"{prefix}{i}"]) for i in range(4)]
    if [len(c) for c in chunks] != [128, 128, 128, 80]:
        raise ValueError(f"short camera snapshot for {prefix}")
    camera = b"".join(chunks)
    # The probe already selects camera+240h for mode 1. The other path
    # synthesizes its origin at 024A37AE..3801, preserving signed zeros.
    origin = (camera[0x1C0:] if values[prefix + "mode"] == 1
              else struct.pack("<4f", -0.0, -0.0, 0.0, 0.0))
    x, y, z, packed_x, packed_y = struct.unpack("<3fhh", origin)
    derived = struct.pack("<4f", FMA(packed_x, -32.0, -x), FMA(packed_y, -32.0, -y),
                          FMA(packed_x, -0.0, -z), 1.0)
    return b"".join((camera[0x40:0x100], derived, origin, camera[0x140:0x1C0],
                     compose(camera[0x40:0xC0]), compose(camera[0x140:0x1C0])))


def fnv1a64(data):
    value = 0xCBF29CE484222325
    for byte in data:
        value = ((value ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return value


def some(field):
    match = re.fullmatch(r"Some\((-?\d+)\)", field)
    if not match:
        raise ValueError(f"expected a logged integer, got {field!r}")
    return int(match[1])


def verify(key, fields, candidates):
    phase, table, work = key
    label = f"phase={phase} table={table:#x} work={work:#x}"
    if not candidates:
        raise ValueError(f"{label} no matching enqueue")
    camera = int(fields["camera"], 0)
    expected = int(fields["fnv1a64"], 0)
    if int(fields["uploaded"]) != 480:
        raise ValueError(f"{label} expected 480 uploaded bytes")
    if phase == 22:
        parity = some(fields["parity"])
        bank = parity ^ bool(some(fields["flags"]) & 6)
        if bank not in (0, 1):
            raise ValueError(f"{label} uncaptured camera bank {bank}")
        prefix, address = BANKS[bank]
        if fields["source"] != "bank" or camera != address:
            raise ValueError(f"{label} expected bank {bank} camera {address:#x}")
    else:
        prefix = "w"
        if fields["source"] != "work" or fields["flags"] != "None" or fields["parity"] != "None":
            raise ValueError(f"{label} expected work camera")

    digests = set()
    for seq, values in candidates:
        if prefix == "w":
            if values["camera"] != camera:
                continue
        elif values["parity"] != parity:
            continue
        if values[prefix + "mode"] != int(fields["mode"]):
            continue
        digest = fnv1a64(projection(values, prefix))
        if digest == expected:
            print(f"{label} seq={seq} camera={camera:#x} mode={fields['mode']} fnv1a64={digest:#018x} OK")
            return
        digests.add(f"{digest:#018x}")
    actual = ", ".join(sorted(digests)) or "no matching camera, parity and mode"
    raise ValueError(f"{label} expected {expected:#018x}, got {actual}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--prefix", required=True, help="capture name, e.g. world64b")
    prefix = parser.parse_args().prefix
    logs = []
    with (TARGET / f"ps5-kyty-{prefix}.log.err").open(encoding="utf-8", errors="replace") as stream:
        for line in stream:
            if MARKER not in line:
                continue
            fields = dict(re.findall(r"(\w+)=(\S+)", line.split(MARKER, 1)[1]))
            key = tuple(int(fields[name], 0) for name in ("phase", "table", "work"))
            if key[0] in PHASES:
                logs.append((key, fields))
    missing = set(PHASES) - {key[0] for key, _ in logs}
    if missing:
        raise ValueError(f"missing projection logs for phases {sorted(missing)}")

    snapshots = {key: [] for key, _ in logs}
    with (TARGET / "svtrace" / prefix / "probes.jsonl").open(encoding="utf-8-sig") as stream:
        for line in stream:
            if "proxy_cull_enqueue" not in line:
                continue
            event = json.loads(line)
            if event.get("k") != "probe" or event.get("name") != "proxy_cull_enqueue":
                continue
            values = event["vals"]
            key = tuple(values[name] for name in ("id", "table", "work"))
            if key in snapshots:
                snapshots[key].append((event["seq"], values))

    for key, fields in logs:
        verify(key, fields, snapshots[key])
    print(f"{prefix} verified {len(logs)} uploads across {len(PHASES)}/{len(PHASES)} required phases")


if __name__ == "__main__":
    try:
        main()
    except (OSError, KeyError, TypeError, ValueError, struct.error) as error:
        sys.exit(f"projection verification failed: {error}")
