"""GPU-free byte check for the UI mesh-cache page mirror taps (r23-p5).

    py -3.12 -I tools/title-startup/tests/ui/test_ps5_ui_cache_publish.py <eboot.elf> [retail.exe]

Verifies the original windows against the ELF (and optionally a baseline PE,
RVA = VA + 0x10000), that each window ends on an instruction boundary, and
that the emitted thunks restore stock and jump to the exact continuations.
"""

from pathlib import Path as _SV_Path
import struct
import sys as _SV_sys
_SV_START = next(p / "tools/title-startup" for p in _SV_Path(__file__).resolve().parents
                 if (p / "tools/title-startup/installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

import capstone
import installers.ui.attach_ps5_ui_cache_publish as pub


def elf_reader(path):
    d = _SV_Path(path).read_bytes()
    phoff, n = struct.unpack_from("<Q", d, 0x20)[0], struct.unpack_from("<H", d, 0x38)[0]
    segs = []
    for i in range(n):
        t, _, off, va, _, fs, _, _ = struct.unpack_from("<IIQQQQQQ", d, phoff + 56 * i)
        if t == 1:
            segs.append((va, off, fs))

    def read(va, length):
        for v, o, s in segs:
            if v <= va < v + s:
                return d[o + va - v:o + va - v + length]
        raise ValueError(hex(va))
    return read


def pe_reader(path):
    data = _SV_Path(path).read_bytes()
    coff = struct.unpack_from("<I", data, 0x3c)[0]
    assert data[coff:coff + 4] == b"PE\0\0"
    n = struct.unpack_from("<H", data, coff + 6)[0]
    optional_size = struct.unpack_from("<H", data, coff + 20)[0]
    sections = [struct.unpack_from("<4I", data, coff + 24 + optional_size + i * 40 + 8)
                for i in range(n)]

    def read(rva, count):
        for _, va, size, offset in sections:
            if va <= rva and rva + count <= va + size:
                start = offset + rva - va
                return data[start:start + count]
        raise ValueError(hex(rva))
    return read


def main():
    read = elf_reader(_SV_sys.argv[1])
    pe = pe_reader(_SV_sys.argv[2]) if len(_SV_sys.argv) > 2 else None
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    for va, raw, op, rcx in pub.SITES:
        data = bytes.fromhex(raw)
        assert read(va, len(data)) == data, hex(va)
        if pe:
            assert pe(va + 0x10000, len(data)) == data, hex(va)
        decoded = list(md.disasm(data, va))
        assert sum(i.size for i in decoded) == len(data) and len(data) >= 5, hex(va)
        if op == pub.OP_PUBLISH:
            assert (decoded[0].mnemonic, decoded[0].op_str) == ("add", "rsp, 0x188")
            assert read(0x02fe2468, 7) == bytes.fromhex("48899590feffff")  # saved RDX
            assert read(va - 2, 2) == bytes.fromhex("751c")  # canary failure still branches
    scene = bytearray(b"\x90" * 16)
    patched = []
    base_rva = 0x4000_0000
    n = pub.install_ui_cache_publish(
        scene, base_rva, lambda name: 0x9000, lambda *a: patched.append(a),
        lambda rva, count: read(rva - 0x10000, count))
    # read_instructions is called with a byte length in the installer (len(raw)//2).
    assert n == len(pub.SITES) == len(patched)
    for (site, raw, entry, opcode), (va, original, _, rcx) in zip(patched, pub.SITES):
        assert site == va + 0x10000 and raw == original and opcode == b"\xe9"
        start = entry - base_rva
        end = next((p[2] - base_rva for p in patched if p[2] > entry), len(scene))
        thunk = scene[start:end]
        load = bytes.fromhex("488b942400020000" + rcx)
        assert thunk.count(load) == 1
        replay = thunk.rindex(bytes.fromhex(raw) + b"\xe9")
        jmp = replay + len(raw) // 2
        assert entry + jmp + 5 + struct.unpack_from("<i", thunk, jmp + 1)[0] == site + len(raw) // 2
    print(f"ok: {n} windows match the ELF{'+PE' if pe else ''}; thunk bytes {len(scene) - 16}")


if __name__ == "__main__":
    main()
