#!/usr/bin/env python3
"""Byte-check the retail stinger/AWC decision sites and emit cold CDB probes.

ELF VAs below are not PE RVAs. This script reads images, never runs them.
Keep the stinger and audio-wave-container identities separate.
"""

import argparse
import mmap
import struct
from pathlib import Path


# The probe PC is the flag/return consumer, not the preceding call when the
# result is needed. A /1 sample of a false result is not proof of a stall.
PROBES = {
    0x081A1C38: ("4180bf3d02000001", "movie_metadata_transfer", ("movie=@r15", "receipt=by(@r15+0x23d)", "metadata_only=by(@r15+0x23e)"), ("@r15+0x23d,2",)),
    0x081A1C72: ("e8f9bda7fa", "movie_range_request", ("request=@rdi", "source=@rsi", "store=@ecx"), ()),
    0x081A1F42: ("418687c4010000", "movie_state_publish", ("movie=@r15", "old_state=by(@r15+0x1c4)", "new_state=@al"), ("@r15+0x1c4,1",)),
    0x081A1FBD: ("84c0", "movie_preflight_range_status", ("slot=@r12", "ready=@al", "request=dwo(@r12+0x5a0)", "source=poi(@r12+0x938)"), ("@r12+0x5a0,4", "@r12+0x938,8")),
    0x081A1FC1: ("4983bc243809000000", "movie_preflight_range_ready", ("slot=@r12", "request=dwo(@r12+0x5a0)", "source=poi(@r12+0x938)"), ("@r12+0x5a0,4", "@r12+0x938,8")),
    0x081A204F: ("3c08", "movie_wait_post_preflight_state8", ("slot=@r12", "state=@al", "suppress_open=by(@r12+0x8b6)"), ("@r12+0x8b6,1",)),
    0x089E04C0: ("554889e541574156", "bink_real_open_entry", ("movie=@rdi", "cfg=@rsi", "trylock=@dl", "caller_elf=poi(@rsp)-retail-0x10000", "name0=poi(@rsi)", "name8=poi(@rsi+8)", "name10=poi(@rsi+0x10)", "name18=poi(@rsi+0x18)", "name20=poi(@rsi+0x20)", "name28=poi(@rsi+0x28)"), ("@rsp,8", "@rsi,0x30")),
    0x0837CF40: ("4885c0", "awc_header_null_gate", ("stream=@rbx", "header=@rax", "source=poi(@rbx+8)"), ("@rbx+8,8",)),
    0x0837CF5D: ("0fb7b3bc000000", "awc_accepted_header", ("stream=@rbx", "magic=@eax", "source=poi(@rbx+8)", "stream_index=wo(@rbx+0xbc)"), ("@rbx+8,8", "@rbx+0xbc,2")),
}

# Extra windows pin the cross-tree calls, decisions and continuation even
# where the existing g13 capture already owns the breakpoint.
WINDOWS = {
    0x0113C2C3: "e8d8abb501", 0x02C98030: "e85b925005", 0x02C980BA: "e8d1915005",
    0x0246646F: "e83cfe0002", 0x0246A48F: "e8fc765706", 0x0246ADBD: "c6839c06000001",
    0x081A1B41: "84c0", 0x081A1C1E: "e8fd21e6f9", 0x081A1F7B: "4180bc24f8050000",
    0x081A2036: "e8e51de6f9", 0x081A2070: "e84be48300", 0x081A208E: "e8fdfa8300",
    0x081A20D9: "e8421de6f9", 0x081A26AF: "e80cde8300",
    0x089E06F0: "48894350", 0x089E14CB: "e8f0efffff", 0x089E17C5: "e88667a9fb",
    0x089E1844: "4180bc243e02000001", 0x089E1854: "49c744245000000000",
    0x0834FA5C: "e84f7f0200", 0x01C3D570: "554889e5e8270000", 0x0837CF49: "8b00",
    **{pc: probe[0] for pc, probe in PROBES.items()},
}


def elf_bytes(image, va, size):
    if image[:6] != b"\x7fELF\x02\x01":
        raise ValueError("expected 64-bit little-endian ELF")
    phoff = struct.unpack_from("<Q", image, 32)[0]
    entsize, count = struct.unpack_from("<HH", image, 54)
    for i in range(count):
        kind, flags, offset, start, _, filesz = struct.unpack_from("<IIQQQQ", image, phoff + entsize * i)
        if kind == 1 and flags & 1 and start <= va and va + size <= start + filesz:
            index = offset + va - start
            return image[index:index + size]
    raise ValueError(f"ELF VA not file-backed executable: {va:08X}")


def cdb_lines():
    yield ".echo R50_R4_AUDIO_ARMED"
    for pc, (_, label, fields, guards) in PROBES.items():
        addr = f"retail+0x{pc + 0x10000:x}"
        condition = " and ".join(f"$vvalid({guard})" for guard in guards)
        pairs = [field.split("=", 1) for field in fields]
        fmt = " ".join(f"{name}=%p" for name, _ in pairs)
        args = ", ".join(expr for _, expr in pairs)
        msg = f'.printf "R50R4 site={pc:08X} {label} {fmt}\\n", {args}'
        cmd = f".if ({condition}) {{ {msg} }}" if condition else msg
        quoted = cmd.replace('"', r'\"')
        yield f'bp /1 {addr} "{quoted}; gc"'


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--elf", type=Path, required=True)
    p.add_argument("--pe", type=Path, action="append", required=True)
    p.add_argument("--cdb", type=Path, required=True)
    args = p.parse_args()
    import pefile

    images = [pefile.PE(str(path), fast_load=True) for path in args.pe]
    try:
        with args.elf.open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
            for pc, hex_bytes in WINDOWS.items():
                expected = bytes.fromhex(hex_bytes)
                for path, actual in [(args.elf, elf_bytes(elf, pc, len(expected))), *(
                    (path, pe.get_data(pc + 0x10000, len(expected))) for path, pe in zip(args.pe, images)
                )]:
                    if actual != expected:
                        raise ValueError(f"{path}: ELF {pc:08X} expected {expected.hex()}, got {actual.hex()}")
    finally:
        for pe in images:
            pe.close()
    with args.cdb.open("w", encoding="ascii", newline="\n") as out:
        out.write("\n".join(cdb_lines()) + "\n")
    print(f"Verified {len(WINDOWS)} windows across ELF and {len(args.pe)} PE(s); wrote {len(PROBES)} one-shot probes")


if __name__ == "__main__":
    main()
